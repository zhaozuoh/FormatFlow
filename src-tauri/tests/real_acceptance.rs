use formatflow_lib::engine::detect::detect_all_engines;
use formatflow_lib::engine::{doc_conv, image_conv, media_conv};
use formatflow_lib::models::{AppSettings, ConflictPolicy, ConversionOptions};
use formatflow_lib::process_mgr::ProcessRegistry;
use image::{Rgba, RgbaImage};
use lopdf::Document;
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Instant;

#[derive(Serialize)]
struct CaseRecord {
    module: String,
    case_name: String,
    source_format: String,
    target_format: String,
    passed: bool,
    duration_ms: u64,
    input_bytes: u64,
    output_bytes: u64,
    verification: String,
    error: Option<String>,
}

fn file_size(p: &Path) -> u64 {
    fs::metadata(p).map(|m| m.len()).unwrap_or(0)
}

fn ffprobe_summary(ffprobe: &str, path: &Path) -> String {
    let out = Command::new(ffprobe)
        .args([
            "-v",
            "error",
            "-show_entries",
            "stream=codec_type,codec_name,width,height,bit_rate:format=duration",
            "-of",
            "compact=p=0:nk=1",
            &path.to_string_lossy(),
        ])
        .output();
    match out {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout)
            .lines()
            .map(|l| l.trim())
            .filter(|l| !l.is_empty())
            .collect::<Vec<_>>()
            .join(" | "),
        _ => "ffprobe unavailable".into(),
    }
}

#[test]
#[ignore] // 由 scripts/run-acceptance.ps1 显式触发
fn run_full_real_acceptance() {
    let work_dir = PathBuf::from(
        std::env::var("FF_ACCEPT_DIR").expect("请通过 FF_ACCEPT_DIR 指定验收样本目录"),
    );
    let in_dir = work_dir.join("inputs");
    let out_dir = work_dir.join("outputs");
    fs::create_dir_all(&in_dir).unwrap();
    fs::create_dir_all(&out_dir).unwrap();

    let settings = AppSettings::default();
    let engines = detect_all_engines(&settings);
    let registry = ProcessRegistry::new();
    let cancel = Arc::new(AtomicBool::new(false));
    let mut records: Vec<CaseRecord> = Vec::new();

    // 1. 生成源测试图片 (320x240 RGBA)
    let src_png = in_dir.join("sample.png");
    let mut rgba = RgbaImage::new(320, 240);
    for (x, y, px) in rgba.enumerate_pixels_mut() {
        let alpha = if x < 40 && y < 40 { 0 } else { 255 };
        *px = Rgba([(x % 256) as u8, (y % 256) as u8, 180, alpha]);
    }
    rgba.save(&src_png).unwrap();
    let src_png_bytes = fs::read(&src_png).unwrap();

    // 图片转换测试集合
    let img_cases: Vec<(&str, &str, ConversionOptions)> = vec![
        ("PNG 转 JPEG (质量 80 + 透明白底)", "jpeg", ConversionOptions { image_quality: 80, ..Default::default() }),
        ("PNG 转 WebP (质量 80 有损压缩)", "webp", ConversionOptions { image_quality: 80, ..Default::default() }),
        ("PNG 转 BMP", "bmp", ConversionOptions::default()),
        ("PNG 转 TIFF", "tiff", ConversionOptions::default()),
        ("PNG 转 ICO (自动 <=256px)", "ico", ConversionOptions::default()),
    ];

    let mut generated_jpg: Option<PathBuf> = None;
    for (name, target, opts) in img_cases {
        let t0 = Instant::now();
        let res = image_conv::convert_image(
            "acc-img",
            &src_png,
            &out_dir,
            target,
            ConflictPolicy::AutoRename,
            &opts,
            &engines,
            &registry,
            &cancel,
            |_, _| {},
        );
        let dur = t0.elapsed().as_millis() as u64;
        match res {
            Ok(r) => {
                let p = PathBuf::from(&r.output_paths[0]);
                let decoded = image::open(&p).expect("输出图片应可正常解码");
                if target == "jpeg" {
                    generated_jpg = Some(p.clone());
                }
                if target == "ico" {
                    assert!(decoded.width() <= 256 && decoded.height() <= 256);
                }
                records.push(CaseRecord {
                    module: "图片".into(),
                    case_name: name.into(),
                    source_format: "PNG".into(),
                    target_format: target.to_uppercase(),
                    passed: true,
                    duration_ms: dur,
                    input_bytes: file_size(&src_png),
                    output_bytes: file_size(&p),
                    verification: format!("解码校验通过 {}x{}", decoded.width(), decoded.height()),
                    error: None,
                });
            }
            Err(e) => records.push(CaseRecord {
                module: "图片".into(),
                case_name: name.into(),
                source_format: "PNG".into(),
                target_format: target.to_uppercase(),
                passed: false,
                duration_ms: dur,
                input_bytes: file_size(&src_png),
                output_bytes: 0,
                verification: "失败".into(),
                error: Some(e),
            }),
        }
    }

    // 图片缩放测试: JPEG -> PNG (50% 缩放)
    if let Some(ref jpg_path) = generated_jpg {
        let t0 = Instant::now();
        let opts = ConversionOptions {
            resize_mode: "percent".into(),
            resize_percent: 50,
            ..Default::default()
        };
        let res = image_conv::convert_image(
            "acc-img-scale",
            jpg_path,
            &out_dir,
            "png",
            ConflictPolicy::AutoRename,
            &opts,
            &engines,
            &registry,
            &cancel,
            |_, _| {},
        );
        let dur = t0.elapsed().as_millis() as u64;
        let r = res.expect("JPEG 缩放转 PNG 应成功");
        let p = PathBuf::from(&r.output_paths[0]);
        let decoded = image::open(&p).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (160, 120));
        records.push(CaseRecord {
            module: "图片".into(),
            case_name: "JPEG 50% 缩放转 PNG".into(),
            source_format: "JPEG".into(),
            target_format: "PNG".into(),
            passed: true,
            duration_ms: dur,
            input_bytes: file_size(jpg_path),
            output_bytes: file_size(&p),
            verification: format!("精确缩放校验 {}x{} -> {}x{}", 320, 240, decoded.width(), decoded.height()),
            error: None,
        });
    }

    // 校验原文件字节未被修改
    assert_eq!(fs::read(&src_png).unwrap(), src_png_bytes, "原文件不应被修改");

    // 校验重名处理（AutoRename 与 Skip）
    {
        let dup1 = image_conv::convert_image(
            "acc-dup1",
            &src_png,
            &out_dir,
            "bmp",
            ConflictPolicy::AutoRename,
            &ConversionOptions::default(),
            &engines,
            &registry,
            &cancel,
            |_, _| {},
        )
        .unwrap();
        assert!(dup1.output_paths[0].contains("(1)"));
        let dup2 = image_conv::convert_image(
            "acc-dup2",
            &src_png,
            &out_dir,
            "bmp",
            ConflictPolicy::Skip,
            &ConversionOptions::default(),
            &engines,
            &registry,
            &cancel,
            |_, _| {},
        )
        .unwrap();
        assert!(dup2.skipped);
        records.push(CaseRecord {
            module: "安全机制".into(),
            case_name: "原文件保留 + 禁止静默覆盖 (AutoRename / Skip)".into(),
            source_format: "PNG".into(),
            target_format: "BMP".into(),
            passed: true,
            duration_ms: 0,
            input_bytes: file_size(&src_png),
            output_bytes: file_size(Path::new(&dup1.output_paths[0])),
            verification: format!("原文件字节一致；重名生成 {}；Skip 策略跳过成功", Path::new(&dup1.output_paths[0]).file_name().unwrap().to_string_lossy()),
            error: None,
        });
    }

    // 2. 文档 / PDF 转换验收（若样本目录存在由脚本准备的 docx/pptx/xlsx）
    let mut generated_pdfs: Vec<PathBuf> = Vec::new();
    for (fname, label) in [
        ("sample.docx", "Word (.docx) 转 PDF"),
        ("sample.pptx", "PowerPoint (.pptx) 转 PDF"),
        ("sample.xlsx", "Excel (.xlsx) 转 PDF"),
    ] {
        let p = in_dir.join(fname);
        if p.exists() && engines.office_converter.available {
            let t0 = Instant::now();
            let res = doc_conv::convert_office_to_pdf(
                "acc-doc",
                &p,
                &out_dir,
                ConflictPolicy::AutoRename,
                &engines,
                &registry,
                &cancel,
                |_, _| {},
            );
            let dur = t0.elapsed().as_millis() as u64;
            match res {
                Ok(r) => {
                    let out_pdf = PathBuf::from(&r.output_paths[0]);
                    let doc = Document::load(&out_pdf).expect("导出的 PDF 应可被 lopdf 正常读取");
                    let pages = doc.get_pages().len();
                    assert!(pages >= 1);
                    generated_pdfs.push(out_pdf.clone());
                    records.push(CaseRecord {
                        module: "文档".into(),
                        case_name: label.into(),
                        source_format: p.extension().unwrap().to_string_lossy().to_uppercase(),
                        target_format: "PDF".into(),
                        passed: true,
                        duration_ms: dur,
                        input_bytes: file_size(&p),
                        output_bytes: file_size(&out_pdf),
                        verification: format!("lopdf 校验合法 PDF，页数={} ({})", pages, engines.office_converter.engine_kind),
                        error: None,
                    });
                }
                Err(e) => records.push(CaseRecord {
                    module: "文档".into(),
                    case_name: label.into(),
                    source_format: p.extension().unwrap().to_string_lossy().to_uppercase(),
                    target_format: "PDF".into(),
                    passed: false,
                    duration_ms: dur,
                    input_bytes: file_size(&p),
                    output_bytes: 0,
                    verification: "失败".into(),
                    error: Some(e),
                }),
            }
        }
    }

    // PDF 合并 -> 拆分 -> 转图片
    if generated_pdfs.len() >= 2 {
        let t0 = Instant::now();
        let merge_res = doc_conv::merge_pdfs(
            &generated_pdfs,
            &out_dir,
            ConflictPolicy::AutoRename,
            &cancel,
            |_, _| {},
        )
        .expect("PDF 合并应成功");
        let merged_pdf = PathBuf::from(&merge_res.output_paths[0]);
        let merged_pages = Document::load(&merged_pdf).unwrap().get_pages().len();
        assert!(merged_pages >= generated_pdfs.len());
        records.push(CaseRecord {
            module: "文档".into(),
            case_name: format!("PDF 合并 ({} 份文档)", generated_pdfs.len()),
            source_format: format!("PDF×{}", generated_pdfs.len()),
            target_format: "PDF".into(),
            passed: true,
            duration_ms: t0.elapsed().as_millis() as u64,
            input_bytes: generated_pdfs.iter().map(|p| file_size(p)).sum(),
            output_bytes: file_size(&merged_pdf),
            verification: format!("合并后总页数={}", merged_pages),
            error: None,
        });

        // 拆分
        let t1 = Instant::now();
        let split_opts = ConversionOptions {
            pdf_split_ranges: Some(format!("1-2,{}", merged_pages)),
            ..Default::default()
        };
        let split_res = doc_conv::split_pdf(
            &merged_pdf,
            &out_dir,
            ConflictPolicy::AutoRename,
            &split_opts,
            &cancel,
            |_, _| {},
        )
        .expect("PDF 拆分应成功");
        let p1_pages = Document::load(&split_res.output_paths[0]).unwrap().get_pages().len();
        let p2_pages = Document::load(&split_res.output_paths[1]).unwrap().get_pages().len();
        assert_eq!(p1_pages, 2);
        assert_eq!(p2_pages, 1);
        records.push(CaseRecord {
            module: "文档".into(),
            case_name: "PDF 按页码区间拆分 (1-2 & 末页)".into(),
            source_format: "PDF".into(),
            target_format: "PDF×2".into(),
            passed: true,
            duration_ms: t1.elapsed().as_millis() as u64,
            input_bytes: file_size(&merged_pdf),
            output_bytes: split_res.output_paths.iter().map(|p| file_size(Path::new(p))).sum(),
            verification: format!("拆分输出 2 份：页数分别={} / {}", p1_pages, p2_pages),
            error: None,
        });

        // PDF 页面转图片
        if engines.pdf_render.available {
            let t2 = Instant::now();
            let img_opts = ConversionOptions {
                pdf_dpi: 150,
                pdf_image_format: "png".into(),
                ..Default::default()
            };
            let render_res = doc_conv::pdf_to_images(
                "acc-pdf-img",
                &merged_pdf,
                &out_dir,
                ConflictPolicy::AutoRename,
                &img_opts,
                &engines,
                &registry,
                &cancel,
                |_, _| {},
            )
            .expect("PDF 页面转图片应成功");
            assert_eq!(render_res.output_paths.len(), merged_pages);
            let first_img = image::open(&render_res.output_paths[0]).unwrap();
            records.push(CaseRecord {
                module: "文档".into(),
                case_name: "PDF 页面转 PNG (150 DPI)".into(),
                source_format: "PDF".into(),
                target_format: "PNG".into(),
                passed: true,
                duration_ms: t2.elapsed().as_millis() as u64,
                input_bytes: file_size(&merged_pdf),
                output_bytes: render_res.output_paths.iter().map(|p| file_size(Path::new(p))).sum(),
                verification: format!(
                    "输出 {} 张 PNG，首页尺寸 {}x{} ({})",
                    render_res.output_paths.len(),
                    first_img.width(),
                    first_img.height(),
                    engines.pdf_render.engine_kind
                ),
                error: None,
            });
        }
    }

    // 3. 视频 & 音频验收（复用本机 FFmpeg）
    if let Some(ref ffmpeg) = engines.ffmpeg.path {
        let ffprobe = engines.ffprobe.path.as_deref().unwrap_or("");
        let src_mp4 = in_dir.join("sample.mp4");
        let st = Command::new(ffmpeg)
            .args([
                "-y", "-f", "lavfi", "-i", "testsrc=duration=2:size=1280x720:rate=24",
                "-f", "lavfi", "-i", "sine=frequency=440:duration=2",
                "-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "aac",
                &src_mp4.to_string_lossy(),
            ])
            .status()
            .unwrap();
        assert!(st.success());

        let video_cases: Vec<(&str, &str, ConversionOptions)> = vec![
            ("MP4 转 MKV (原分辨率)", "mkv", ConversionOptions::default()),
            ("MP4 转 MOV (缩放到 480p)", "mov", ConversionOptions { video_resolution: "480p".into(), ..Default::default() }),
            ("MP4 转 WebM (VP9 CRF 30 压缩)", "webm", ConversionOptions { video_crf: 30, ..Default::default() }),
        ];

        let mut generated_mkv: Option<PathBuf> = None;
        for (name, target, opts) in video_cases {
            let t0 = Instant::now();
            let res = media_conv::convert_media(
                "acc-vid",
                &src_mp4,
                &out_dir,
                target,
                ConflictPolicy::AutoRename,
                &opts,
                &engines,
                &registry,
                &cancel,
                |_, _| {},
            );
            let dur = t0.elapsed().as_millis() as u64;
            let r = res.expect("视频转换应成功");
            let p = PathBuf::from(&r.output_paths[0]);
            if target == "mkv" {
                generated_mkv = Some(p.clone());
            }
            let summary = ffprobe_summary(ffprobe, &p);
            records.push(CaseRecord {
                module: "视频".into(),
                case_name: name.into(),
                source_format: "MP4".into(),
                target_format: target.to_uppercase(),
                passed: true,
                duration_ms: dur,
                input_bytes: file_size(&src_mp4),
                output_bytes: file_size(&p),
                verification: format!("FFprobe: {}", summary),
                error: None,
            });
        }

        if let Some(ref mkv_p) = generated_mkv {
            let t0 = Instant::now();
            let r = media_conv::convert_media(
                "acc-mkv-mp4",
                mkv_p,
                &out_dir,
                "mp4",
                ConflictPolicy::AutoRename,
                &ConversionOptions { video_crf: 26, ..Default::default() },
                &engines,
                &registry,
                &cancel,
                |_, _| {},
            )
            .expect("MKV 转 MP4 应成功");
            let p = PathBuf::from(&r.output_paths[0]);
            records.push(CaseRecord {
                module: "视频".into(),
                case_name: "MKV 转 MP4 (CRF 26 压缩)".into(),
                source_format: "MKV".into(),
                target_format: "MP4".into(),
                passed: true,
                duration_ms: t0.elapsed().as_millis() as u64,
                input_bytes: file_size(mkv_p),
                output_bytes: file_size(&p),
                verification: format!("FFprobe: {}", ffprobe_summary(ffprobe, &p)),
                error: None,
            });
        }

        // 视频提取音频 MP4 -> MP3
        {
            let t0 = Instant::now();
            let r = media_conv::convert_media(
                "acc-extract-mp3",
                &src_mp4,
                &out_dir,
                "mp3",
                ConflictPolicy::AutoRename,
                &ConversionOptions { audio_bitrate_kbps: 192, ..Default::default() },
                &engines,
                &registry,
                &cancel,
                |_, _| {},
            )
            .expect("视频提取 MP3 应成功");
            let p = PathBuf::from(&r.output_paths[0]);
            records.push(CaseRecord {
                module: "音频".into(),
                case_name: "MP4 视频提取 MP3 (192 kbps)".into(),
                source_format: "MP4".into(),
                target_format: "MP3".into(),
                passed: true,
                duration_ms: t0.elapsed().as_millis() as u64,
                input_bytes: file_size(&src_mp4),
                output_bytes: file_size(&p),
                verification: format!("FFprobe: {}", ffprobe_summary(ffprobe, &p)),
                error: None,
            });
        }

        // 生成源 WAV 并覆盖全音频格式互转 + 码率调整
        let src_wav = in_dir.join("sample.wav");
        let st_wav = Command::new(ffmpeg)
            .args([
                "-y", "-f", "lavfi", "-i", "sine=frequency=523.25:duration=2",
                "-c:a", "pcm_s16le",
                &src_wav.to_string_lossy(),
            ])
            .status()
            .unwrap();
        assert!(st_wav.success());

        let audio_cases = vec![
            ("WAV 转 MP3 (128 kbps)", "mp3", 128u32),
            ("WAV 转 FLAC (无损)", "flac", 192u32),
            ("WAV 转 AAC (.m4a, 256 kbps)", "aac", 256u32),
            ("WAV 转 OGG (128 kbps)", "ogg", 128u32),
        ];
        let mut generated_flac: Option<PathBuf> = None;
        for (name, target, kbps) in audio_cases {
            let t0 = Instant::now();
            let r = media_conv::convert_media(
                "acc-aud",
                &src_wav,
                &out_dir,
                target,
                ConflictPolicy::AutoRename,
                &ConversionOptions { audio_bitrate_kbps: kbps, ..Default::default() },
                &engines,
                &registry,
                &cancel,
                |_, _| {},
            )
            .expect("音频转换应成功");
            let p = PathBuf::from(&r.output_paths[0]);
            if target == "flac" {
                generated_flac = Some(p.clone());
            }
            records.push(CaseRecord {
                module: "音频".into(),
                case_name: name.into(),
                source_format: "WAV".into(),
                target_format: target.to_uppercase(),
                passed: true,
                duration_ms: t0.elapsed().as_millis() as u64,
                input_bytes: file_size(&src_wav),
                output_bytes: file_size(&p),
                verification: format!("FFprobe: {}", ffprobe_summary(ffprobe, &p)),
                error: None,
            });
        }

        if let Some(ref flac_p) = generated_flac {
            let t0 = Instant::now();
            let r = media_conv::convert_media(
                "acc-flac-wav",
                flac_p,
                &out_dir,
                "wav",
                ConflictPolicy::AutoRename,
                &ConversionOptions::default(),
                &engines,
                &registry,
                &cancel,
                |_, _| {},
            )
            .expect("FLAC 转 WAV 应成功");
            let p = PathBuf::from(&r.output_paths[0]);
            records.push(CaseRecord {
                module: "音频".into(),
                case_name: "FLAC 还原 WAV".into(),
                source_format: "FLAC".into(),
                target_format: "WAV".into(),
                passed: true,
                duration_ms: t0.elapsed().as_millis() as u64,
                input_bytes: file_size(flac_p),
                output_bytes: file_size(&p),
                verification: format!("FFprobe: {}", ffprobe_summary(ffprobe, &p)),
                error: None,
            });
        }
    }

    let report_json = work_dir.join("acceptance-results.json");
    fs::write(&report_json, serde_json::to_string_pretty(&records).unwrap()).unwrap();
    let failed: Vec<_> = records.iter().filter(|r| !r.passed).collect();
    assert!(failed.is_empty(), "存在失败的验收用例: {}", failed.len());
}
