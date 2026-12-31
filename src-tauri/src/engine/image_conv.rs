use crate::models::{ConflictPolicy, ConversionOptions, EngineStatus};
use crate::naming::{resolve_output_path, ResolvedOutput};
use crate::process_mgr::{ProcessRegistry, CREATE_NO_WINDOW};
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::{CompressionType, FilterType as PngFilter, PngEncoder};
use image::imageops::FilterType;
use image::{DynamicImage, GenericImageView, ImageEncoder, ImageFormat, RgbImage};
use std::fs::File;
use std::io::BufWriter;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

pub struct ImageConvertResult {
    pub output_paths: Vec<String>,
    pub skipped: bool,
    pub message: String,
}

fn flatten_alpha_on_white(img: &DynamicImage) -> RgbImage {
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let mut rgb = RgbImage::new(w, h);
    for (x, y, px) in rgba.enumerate_pixels() {
        let a = px[3] as f32 / 255.0;
        let inv = 1.0 - a;
        let r = (px[0] as f32 * a + 255.0 * inv).round().clamp(0.0, 255.0) as u8;
        let g = (px[1] as f32 * a + 255.0 * inv).round().clamp(0.0, 255.0) as u8;
        let b = (px[2] as f32 * a + 255.0 * inv).round().clamp(0.0, 255.0) as u8;
        rgb.put_pixel(x, y, image::Rgb([r, g, b]));
    }
    rgb
}

fn apply_resize(img: DynamicImage, opts: &ConversionOptions) -> DynamicImage {
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return img;
    }
    match opts.resize_mode.as_str() {
        "percent" => {
            let pct = opts.resize_percent.clamp(5, 400);
            if pct == 100 {
                return img;
            }
            let nw = ((w as u64 * pct as u64) / 100).max(1) as u32;
            let nh = ((h as u64 * pct as u64) / 100).max(1) as u32;
            img.resize_exact(nw, nh, FilterType::Lanczos3)
        }
        "max_width" => {
            if let Some(mw) = opts.resize_width.filter(|&v| v > 0 && w > v) {
                let nh = ((h as f64 * mw as f64) / w as f64).round().max(1.0) as u32;
                img.resize_exact(mw, nh, FilterType::Lanczos3)
            } else {
                img
            }
        }
        "max_height" => {
            if let Some(mh) = opts.resize_height.filter(|&v| v > 0 && h > v) {
                let nw = ((w as f64 * mh as f64) / h as f64).round().max(1.0) as u32;
                img.resize_exact(nw, mh, FilterType::Lanczos3)
            } else {
                img
            }
        }
        "exact" => {
            let nw = opts.resize_width.unwrap_or(w).max(1);
            let nh = opts.resize_height.unwrap_or(h).max(1);
            if nw == w && nh == h {
                img
            } else {
                img.resize_exact(nw, nh, FilterType::Lanczos3)
            }
        }
        _ => img,
    }
}

pub fn convert_image<F>(
    task_id: &str,
    input_path: &Path,
    output_dir: &Path,
    target_format: &str,
    policy: ConflictPolicy,
    options: &ConversionOptions,
    engines: &EngineStatus,
    registry: &ProcessRegistry,
    cancel_flag: &Arc<AtomicBool>,
    mut on_progress: F,
) -> Result<ImageConvertResult, String>
where
    F: FnMut(f32, &str),
{
    if cancel_flag.load(Ordering::Relaxed) {
        return Err("任务已取消".into());
    }

    let target = target_format.to_lowercase();
    let ext = match target.as_str() {
        "jpg" | "jpeg" => "jpg",
        "png" => "png",
        "webp" => "webp",
        "bmp" => "bmp",
        "tif" | "tiff" => "tiff",
        "ico" => "ico",
        other => return Err(format!("不支持的图片目标格式: {}", other)),
    };

    let out_path = match resolve_output_path(input_path, output_dir, ext, None, policy)? {
        ResolvedOutput::Skip(p) => {
            return Ok(ImageConvertResult {
                output_paths: vec![p.to_string_lossy().to_string()],
                skipped: true,
                message: "目标文件已存在，已按策略跳过".into(),
            });
        }
        ResolvedOutput::Write(p) => p,
    };

    on_progress(15.0, "正在解码源图片...");
    let img = image::open(input_path)
        .map_err(|e| format!("读取图片失败 ({}): {}", input_path.display(), e))?;

    if cancel_flag.load(Ordering::Relaxed) {
        return Err("任务已取消".into());
    }

    on_progress(45.0, "正在处理缩放与色彩空间...");
    let mut processed = apply_resize(img, options);

    if ext == "ico" {
        let (w, h) = processed.dimensions();
        if w > 256 || h > 256 {
            processed = processed.resize(256, 256, FilterType::Lanczos3);
        }
    }

    if cancel_flag.load(Ordering::Relaxed) {
        return Err("任务已取消".into());
    }

    on_progress(75.0, "正在编码输出图片...");
    let quality = options.image_quality.clamp(10, 100);

    match ext {
        "jpg" => {
            let rgb = flatten_alpha_on_white(&processed);
            let file = File::create(&out_path)
                .map_err(|e| format!("无法创建输出文件: {}", e))?;
            let mut writer = BufWriter::new(file);
            let mut encoder = JpegEncoder::new_with_quality(&mut writer, quality);
            encoder
                .encode_image(&rgb)
                .map_err(|e| format!("JPEG 编码失败: {}", e))?;
        }
        "png" => {
            let rgba = processed.to_rgba8();
            let (w, h) = rgba.dimensions();
            let file = File::create(&out_path)
                .map_err(|e| format!("无法创建输出文件: {}", e))?;
            let writer = BufWriter::new(file);
            let comp = if quality <= 60 {
                CompressionType::Best
            } else if quality >= 95 {
                CompressionType::Fast
            } else {
                CompressionType::Default
            };
            let encoder = PngEncoder::new_with_quality(writer, comp, PngFilter::Adaptive);
            encoder
                .write_image(&rgba, w, h, image::ExtendedColorType::Rgba8)
                .map_err(|e| format!("PNG 编码失败: {}", e))?;
        }
        "webp" => {
            // 当 quality < 100 且本机 FFmpeg 可用时，优先使用 libwebp 实现有损质量压缩；
            // 否则无缝使用 Rust 原生无损 WebP 编码。
            let mut encoded_lossy = false;
            if quality < 100 {
                if let Some(ref ffmpeg_bin) = engines.ffmpeg.path {
                    let tmp_png = std::env::temp_dir()
                        .join(format!("ff_webp_{}_{}.png", task_id, uuid::Uuid::new_v4()));
                    if processed.save_with_format(&tmp_png, ImageFormat::Png).is_ok() {
                        let mut cmd = Command::new(ffmpeg_bin);
                        cmd.args([
                            "-y",
                            "-i",
                            &tmp_png.to_string_lossy(),
                            "-c:v",
                            "libwebp",
                            "-quality",
                            &quality.to_string(),
                            &out_path.to_string_lossy(),
                        ]);
                        #[cfg(windows)]
                        cmd.creation_flags(CREATE_NO_WINDOW);
                        if let Ok(mut child) = cmd.spawn() {
                            let pid = child.id();
                            registry.register(task_id, pid);
                            let status = child.wait();
                            registry.unregister(task_id, pid);
                            if let Ok(st) = status {
                                if st.success() && out_path.exists() {
                                    encoded_lossy = true;
                                }
                            }
                        }
                        let _ = std::fs::remove_file(&tmp_png);
                    }
                }
            }
            if !encoded_lossy {
                processed
                    .save_with_format(&out_path, ImageFormat::WebP)
                    .map_err(|e| format!("WebP 编码失败: {}", e))?;
            }
        }
        "bmp" => {
            let rgb = flatten_alpha_on_white(&processed);
            rgb.save_with_format(&out_path, ImageFormat::Bmp)
                .map_err(|e| format!("BMP 编码失败: {}", e))?;
        }
        "tiff" => {
            processed
                .save_with_format(&out_path, ImageFormat::Tiff)
                .map_err(|e| format!("TIFF 编码失败: {}", e))?;
        }
        "ico" => {
            processed
                .to_rgba8()
                .save_with_format(&out_path, ImageFormat::Ico)
                .map_err(|e| format!("ICO 编码失败: {}", e))?;
        }
        _ => unreachable!(),
    }

    on_progress(100.0, "图片转换完成");
    Ok(ImageConvertResult {
        output_paths: vec![out_path.to_string_lossy().to_string()],
        skipped: false,
        message: format!(
            "已输出 {} ({}x{})",
            ext.to_uppercase(),
            processed.width(),
            processed.height()
        ),
    })
}
