use crate::models::{ConflictPolicy, ConversionOptions, EngineStatus};
use crate::naming::{resolve_output_path, ResolvedOutput};
use crate::process_mgr::{ProcessRegistry, CREATE_NO_WINDOW};
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

pub struct MediaConvertResult {
    pub output_paths: Vec<String>,
    pub skipped: bool,
    pub message: String,
}

fn probe_duration_secs(ffprobe_path: Option<&str>, input_path: &Path) -> Option<f64> {
    let bin = ffprobe_path?;
    let mut cmd = Command::new(bin);
    cmd.args([
        "-v",
        "error",
        "-show_entries",
        "format=duration",
        "-of",
        "default=noprint_wrappers=1:nokey=1",
        &input_path.to_string_lossy(),
    ]);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|&d| d > 0.0)
}

fn video_scale_filter(options: &ConversionOptions) -> Option<String> {
    match options.video_resolution.as_str() {
        "1080p" => Some("scale=-2:1080".into()),
        "720p" => Some("scale=-2:720".into()),
        "480p" => Some("scale=-2:480".into()),
        "custom" => {
            let w = options.video_width.unwrap_or(0);
            let h = options.video_height.unwrap_or(0);
            if w > 0 && h > 0 {
                let ew = (w / 2) * 2;
                let eh = (h / 2) * 2;
                Some(format!("scale={}:{}", ew.max(2), eh.max(2)))
            } else if w > 0 {
                let ew = (w / 2) * 2;
                Some(format!("scale={}:-2", ew.max(2)))
            } else if h > 0 {
                let eh = (h / 2) * 2;
                Some(format!("scale=-2:{}", eh.max(2)))
            } else {
                None
            }
        }
        _ => None,
    }
}

pub fn convert_media<F>(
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
) -> Result<MediaConvertResult, String>
where
    F: FnMut(f32, &str),
{
    let ffmpeg_bin = engines
        .ffmpeg
        .path
        .as_deref()
        .ok_or_else(|| "未检测到可用的 FFmpeg，请在设置中配置路径".to_string())?;

    if cancel_flag.load(Ordering::Relaxed) {
        return Err("任务已取消".into());
    }

    let target = target_format.to_lowercase();
    let (out_ext, is_video) = match target.as_str() {
        "mp4" => ("mp4", true),
        "mkv" => ("mkv", true),
        "mov" => ("mov", true),
        "webm" => ("webm", true),
        "mp3" => ("mp3", false),
        "wav" => ("wav", false),
        "flac" => ("flac", false),
        "aac" | "m4a" => ("m4a", false),
        "ogg" => ("ogg", false),
        other => return Err(format!("不支持的音视频目标格式: {}", other)),
    };

    let out_path = match resolve_output_path(input_path, output_dir, out_ext, None, policy)? {
        ResolvedOutput::Skip(p) => {
            return Ok(MediaConvertResult {
                output_paths: vec![p.to_string_lossy().to_string()],
                skipped: true,
                message: "目标文件已存在，已按策略跳过".into(),
            });
        }
        ResolvedOutput::Write(p) => p,
    };

    on_progress(2.0, "正在分析媒体信息...");
    let total_secs = probe_duration_secs(engines.ffprobe.path.as_deref(), input_path);

    let mut args: Vec<String> = vec![
        "-hide_banner".into(),
        "-loglevel".into(),
        "error".into(),
        "-y".into(),
        "-i".into(),
        input_path.to_string_lossy().to_string(),
    ];

    let bitrate = format!("{}k", options.audio_bitrate_kbps.clamp(32, 512));

    if is_video {
        let crf = options.video_crf.clamp(16, 40).to_string();
        if let Some(vf) = video_scale_filter(options) {
            args.extend(["-vf".into(), vf]);
        }
        match target.as_str() {
            "mp4" => {
                args.extend([
                    "-c:v".into(),
                    "libx264".into(),
                    "-crf".into(),
                    crf,
                    "-preset".into(),
                    options.video_preset.clone(),
                    "-pix_fmt".into(),
                    "yuv420p".into(),
                    "-c:a".into(),
                    "aac".into(),
                    "-b:a".into(),
                    bitrate,
                    "-movflags".into(),
                    "+faststart".into(),
                ]);
            }
            "mov" => {
                args.extend([
                    "-c:v".into(),
                    "libx264".into(),
                    "-crf".into(),
                    crf,
                    "-preset".into(),
                    options.video_preset.clone(),
                    "-pix_fmt".into(),
                    "yuv420p".into(),
                    "-c:a".into(),
                    "aac".into(),
                    "-b:a".into(),
                    bitrate,
                ]);
            }
            "mkv" => {
                args.extend([
                    "-c:v".into(),
                    "libx264".into(),
                    "-crf".into(),
                    crf,
                    "-preset".into(),
                    options.video_preset.clone(),
                    "-c:a".into(),
                    "aac".into(),
                    "-b:a".into(),
                    bitrate,
                ]);
            }
            "webm" => {
                args.extend([
                    "-c:v".into(),
                    "libvpx-vp9".into(),
                    "-crf".into(),
                    crf,
                    "-b:v".into(),
                    "0".into(),
                    "-deadline".into(),
                    "good".into(),
                    "-cpu-used".into(),
                    "4".into(),
                    "-c:a".into(),
                    "libopus".into(),
                    "-b:a".into(),
                    bitrate,
                ]);
            }
            _ => unreachable!(),
        }
    } else {
        args.push("-vn".into());
        if let Some(sr) = options.audio_sample_rate.filter(|&v| v >= 8000) {
            args.extend(["-ar".into(), sr.to_string()]);
        }
        match target.as_str() {
            "mp3" => {
                args.extend(["-c:a".into(), "libmp3lame".into(), "-b:a".into(), bitrate]);
            }
            "wav" => {
                args.extend(["-c:a".into(), "pcm_s16le".into()]);
            }
            "flac" => {
                args.extend(["-c:a".into(), "flac".into()]);
            }
            "aac" | "m4a" => {
                args.extend(["-c:a".into(), "aac".into(), "-b:a".into(), bitrate]);
            }
            "ogg" => {
                args.extend(["-c:a".into(), "libvorbis".into(), "-b:a".into(), bitrate]);
            }
            _ => unreachable!(),
        }
    }

    args.extend([
        "-progress".into(),
        "pipe:1".into(),
        "-nostats".into(),
        out_path.to_string_lossy().to_string(),
    ]);

    let mut cmd = Command::new(ffmpeg_bin);
    cmd.args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("启动 FFmpeg 失败: {}", e))?;
    let pid = child.id();
    registry.register(task_id, pid);

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();

    // 后台收集 stderr，避免管道阻塞
    let stderr_handle = std::thread::spawn(move || {
        let mut buf = String::new();
        if let Some(se) = stderr {
            use std::io::Read;
            let mut reader = BufReader::new(se);
            let _ = reader.read_to_string(&mut buf);
        }
        buf
    });

    if let Some(so) = stdout {
        let reader = BufReader::new(so);
        for line in reader.lines().map_while(Result::ok) {
            if cancel_flag.load(Ordering::Relaxed) {
                registry.kill_task(task_id);
                let _ = child.wait();
                let _ = std::fs::remove_file(&out_path);
                return Err("任务已取消".into());
            }
            if let Some(val) = line.strip_prefix("out_time_us=") {
                if let (Ok(us), Some(total)) = (val.trim().parse::<f64>(), total_secs) {
                    let pct = ((us / 1_000_000.0) / total * 100.0).clamp(2.0, 99.0) as f32;
                    on_progress(pct, &format!("正在转码 {:.0}%", pct));
                }
            } else if line.trim() == "progress=end" {
                on_progress(99.0, "正在封装输出文件...");
            }
        }
    }

    let status = child
        .wait()
        .map_err(|e| format!("等待 FFmpeg 退出失败: {}", e))?;
    registry.unregister(task_id, pid);
    let stderr_text = stderr_handle.join().unwrap_or_default();

    if cancel_flag.load(Ordering::Relaxed) {
        let _ = std::fs::remove_file(&out_path);
        return Err("任务已取消".into());
    }

    if !status.success() {
        let _ = std::fs::remove_file(&out_path);
        let msg = stderr_text.trim();
        return Err(if msg.is_empty() {
            format!("FFmpeg 转码失败，退出码 {:?}", status.code())
        } else {
            format!("FFmpeg 转码失败: {}", msg)
        });
    }

    on_progress(100.0, "音视频转换完成");
    Ok(MediaConvertResult {
        output_paths: vec![out_path.to_string_lossy().to_string()],
        skipped: false,
        message: format!("已输出 {}", out_ext.to_uppercase()),
    })
}
