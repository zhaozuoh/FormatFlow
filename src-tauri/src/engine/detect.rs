use crate::models::{AppSettings, EngineCapability, EngineStatus, FileCategory, ScannedFileInfo};
use crate::process_mgr::CREATE_NO_WINDOW;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

pub fn classify_extension(ext: &str) -> FileCategory {
    match ext.to_lowercase().as_str() {
        "png" | "jpg" | "jpeg" | "webp" | "bmp" | "tif" | "tiff" | "ico" => FileCategory::Image,
        "doc" | "docx" | "ppt" | "pptx" | "xls" | "xlsx" | "pdf" => FileCategory::Document,
        "mp4" | "mkv" | "mov" | "webm" => FileCategory::Video,
        "mp3" | "wav" | "flac" | "aac" | "m4a" | "ogg" => FileCategory::Audio,
        _ => FileCategory::Unknown,
    }
}

pub fn supported_targets_for(ext: &str, engines: &EngineStatus) -> Vec<String> {
    let lower = ext.to_lowercase();
    match classify_extension(&lower) {
        FileCategory::Image => vec![
            "png".into(),
            "jpeg".into(),
            "webp".into(),
            "bmp".into(),
            "tiff".into(),
            "ico".into(),
        ],
        FileCategory::Document => {
            if lower == "pdf" {
                let mut targets = vec!["pdf_split".into(), "pdf_merge".into()];
                if engines.pdf_render.available {
                    targets.push("pdf_to_images".into());
                }
                targets
            } else if engines.office_converter.available {
                vec!["pdf".into()]
            } else {
                vec![]
            }
        }
        FileCategory::Video => {
            if engines.ffmpeg.available {
                vec![
                    "mp4".into(),
                    "mkv".into(),
                    "mov".into(),
                    "webm".into(),
                    "mp3".into(),
                    "wav".into(),
                    "flac".into(),
                    "aac".into(),
                    "ogg".into(),
                ]
            } else {
                vec![]
            }
        }
        FileCategory::Audio => {
            if engines.ffmpeg.available {
                vec![
                    "mp3".into(),
                    "wav".into(),
                    "flac".into(),
                    "aac".into(),
                    "ogg".into(),
                ]
            } else {
                vec![]
            }
        }
        FileCategory::Unknown => vec![],
    }
}

pub fn scan_path_info(path: &Path, engines: &EngineStatus) -> Option<ScannedFileInfo> {
    if !path.is_file() {
        return None;
    }
    let meta = std::fs::metadata(path).ok()?;
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();
    let category = classify_extension(&ext);
    let supported_targets = supported_targets_for(&ext, engines);
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("unknown")
        .to_string();
    Some(ScannedFileInfo {
        path: path.to_string_lossy().to_string(),
        name,
        size: meta.len(),
        ext,
        category,
        supported_targets,
    })
}

fn run_version_cmd(bin: &Path, args: &[&str]) -> Option<String> {
    let mut cmd = Command::new(bin);
    cmd.args(args);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let first = stdout.lines().next().unwrap_or("").trim().to_string();
    if first.is_empty() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        Some(stderr.lines().next().unwrap_or("").trim().to_string())
    } else {
        Some(first)
    }
}

fn which_in_path(name: &str) -> Option<PathBuf> {
    let mut cmd = Command::new("where");
    cmd.arg(name);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    let first = String::from_utf8_lossy(&out.stdout)
        .lines()
        .next()?
        .trim()
        .to_string();
    if first.is_empty() {
        None
    } else {
        Some(PathBuf::from(first))
    }
}

fn exe_dir() -> Option<PathBuf> {
    std::env::current_exe().ok()?.parent().map(|p| p.to_path_buf())
}

fn detect_ffmpeg_pair(custom: &Option<String>) -> (EngineCapability, EngineCapability) {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(c) = custom.as_ref().filter(|s| !s.trim().is_empty()) {
        candidates.push(PathBuf::from(c.trim()));
    }
    if let Some(dir) = exe_dir() {
        candidates.push(dir.join("ffmpeg.exe"));
        candidates.push(dir.join("tools").join("ffmpeg.exe"));
    }
    if let Some(p) = which_in_path("ffmpeg") {
        candidates.push(p);
    }
    candidates.push(PathBuf::from(r"D:\dev\ffmpeg\bin\ffmpeg.exe"));
    candidates.push(PathBuf::from(r"D:\Tools\ffmpeg\bin\ffmpeg.exe"));

    let mut found_ffmpeg: Option<(PathBuf, String)> = None;
    for c in candidates {
        if c.is_file() {
            if let Some(ver) = run_version_cmd(&c, &["-version"]) {
                found_ffmpeg = Some((c, ver));
                break;
            }
        }
    }

    let ffmpeg_cap = if let Some((ref p, ref ver)) = found_ffmpeg {
        EngineCapability {
            available: true,
            engine_kind: "ffmpeg".into(),
            path: Some(p.to_string_lossy().to_string()),
            version: Some(ver.clone()),
            note: "支持 MP4/MKV/MOV/WebM 视频转码压缩与 MP3/WAV/FLAC/AAC/OGG 音频转换及提取".into(),
        }
    } else {
        EngineCapability {
            available: false,
            engine_kind: "none".into(),
            path: None,
            version: None,
            note: "未检测到 FFmpeg，请在设置中指定 ffmpeg.exe 路径".into(),
        }
    };

    // 探测 ffprobe
    let mut probe_candidates: Vec<PathBuf> = Vec::new();
    if let Some((ref p, _)) = found_ffmpeg {
        if let Some(parent) = p.parent() {
            probe_candidates.push(parent.join("ffprobe.exe"));
        }
    }
    if let Some(p) = which_in_path("ffprobe") {
        probe_candidates.push(p);
    }
    let mut found_probe: Option<(PathBuf, String)> = None;
    for c in probe_candidates {
        if c.is_file() {
            if let Some(ver) = run_version_cmd(&c, &["-version"]) {
                found_probe = Some((c, ver));
                break;
            }
        }
    }

    let ffprobe_cap = if let Some((p, ver)) = found_probe {
        EngineCapability {
            available: true,
            engine_kind: "ffprobe".into(),
            path: Some(p.to_string_lossy().to_string()),
            version: Some(ver),
            note: "用于精确读取媒体时长以计算实时进度".into(),
        }
    } else {
        EngineCapability {
            available: false,
            engine_kind: "none".into(),
            path: None,
            version: None,
            note: "未检测到 ffprobe（仍可转换，但进度条将为估算状态）".into(),
        }
    };

    (ffmpeg_cap, ffprobe_cap)
}

fn check_ms_office_com() -> Vec<&'static str> {
    let mut apps = Vec::new();
    for (prog_id, label) in [
        ("Word.Application", "Word"),
        ("PowerPoint.Application", "PowerPoint"),
        ("Excel.Application", "Excel"),
    ] {
        let mut cmd = Command::new("reg");
        cmd.args(["query", &format!(r"HKCR\{}\CLSID", prog_id)]);
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
        if let Ok(out) = cmd.output() {
            if out.status.success() {
                apps.push(label);
            }
        }
    }
    apps
}

fn detect_office_converter(custom_soffice: &Option<String>) -> EngineCapability {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(c) = custom_soffice.as_ref().filter(|s| !s.trim().is_empty()) {
        candidates.push(PathBuf::from(c.trim()));
    }
    if let Some(p) = which_in_path("soffice") {
        candidates.push(p);
    }
    candidates.push(PathBuf::from(r"D:\LibreOffice\program\soffice.exe"));
    candidates.push(PathBuf::from(r"D:\dev\LibreOffice\program\soffice.exe"));
    candidates.push(PathBuf::from(r"C:\Program Files\LibreOffice\program\soffice.exe"));

    for c in candidates {
        if c.is_file() {
            let ver = run_version_cmd(&c, &["--version"]).unwrap_or_else(|| "LibreOffice".into());
            return EngineCapability {
                available: true,
                engine_kind: "libreoffice".into(),
                path: Some(c.to_string_lossy().to_string()),
                version: Some(ver),
                note: "通过 LibreOffice 无头模式转换 Word/PPT/Excel 为 PDF".into(),
            };
        }
    }

    let com_apps = check_ms_office_com();
    if !com_apps.is_empty() {
        return EngineCapability {
            available: true,
            engine_kind: "ms_office_com".into(),
            path: Some("Windows COM Automation".into()),
            version: Some(format!("Microsoft Office ({})", com_apps.join("/"))),
            note: "复用本机已安装的 Microsoft Office COM 导出 PDF（独立子进程托管，退出自动清理）".into(),
        };
    }

    EngineCapability {
        available: false,
        engine_kind: "none".into(),
        path: None,
        version: None,
        note: "未检测到 LibreOffice 或 Microsoft Office，Word/PPT/Excel 转 PDF 已禁用".into(),
    }
}

fn detect_pdf_render(custom_pdfium: &Option<String>) -> EngineCapability {
    let mut dll_candidates: Vec<PathBuf> = Vec::new();
    if let Some(c) = custom_pdfium.as_ref().filter(|s| !s.trim().is_empty()) {
        let p = PathBuf::from(c.trim());
        if p.is_dir() {
            dll_candidates.push(p.join("pdfium.dll"));
        } else {
            dll_candidates.push(p);
        }
    }
    if let Some(dir) = exe_dir() {
        dll_candidates.push(dir.join("pdfium.dll"));
        dll_candidates.push(dir.join("resources").join("pdfium.dll"));
        dll_candidates.push(dir.join("tools").join("pdfium.dll"));
    }
    // 复用本机常见 Python pypdfium2_raw 目录中的 pdfium.dll
    for py_dir in [
        r"C:\Python315\Lib\site-packages\pypdfium2_raw\pdfium.dll",
        r"C:\Python313\Lib\site-packages\pypdfium2_raw\pdfium.dll",
        r"C:\Python312\Lib\site-packages\pypdfium2_raw\pdfium.dll",
        r"D:\dev\pdfium\pdfium.dll",
    ] {
        dll_candidates.push(PathBuf::from(py_dir));
    }

    for dll in dll_candidates {
        if dll.is_file() {
            return EngineCapability {
                available: true,
                engine_kind: "pdfium".into(),
                path: Some(dll.to_string_lossy().to_string()),
                version: Some("PDFium Native DLL".into()),
                note: "通过原生 PDFium 动态库高速渲染 PDF 页面为 PNG/JPEG/WebP".into(),
            };
        }
    }

    if let Some(p) = which_in_path("pdftoppm") {
        return EngineCapability {
            available: true,
            engine_kind: "pdftoppm".into(),
            path: Some(p.to_string_lossy().to_string()),
            version: Some("Poppler pdftoppm".into()),
            note: "通过 Poppler pdftoppm 渲染 PDF 页面为图片".into(),
        };
    }

    if let Some(p) = which_in_path("mutool") {
        return EngineCapability {
            available: true,
            engine_kind: "mutool".into(),
            path: Some(p.to_string_lossy().to_string()),
            version: Some("MuPDF mutool".into()),
            note: "通过 MuPDF mutool 渲染 PDF 页面为图片".into(),
        };
    }

    EngineCapability {
        available: false,
        engine_kind: "none".into(),
        path: None,
        version: None,
        note: "未检测到 pdfium.dll / pdftoppm / mutool，PDF 转图片已禁用".into(),
    }
}

pub fn detect_all_engines(settings: &AppSettings) -> EngineStatus {
    let (ffmpeg, ffprobe) = detect_ffmpeg_pair(&settings.custom_ffmpeg_path);
    let office_converter = detect_office_converter(&settings.custom_soffice_path);
    let pdf_render = detect_pdf_render(&settings.custom_pdfium_path);

    EngineStatus {
        image_native: EngineCapability {
            available: true,
            engine_kind: "rust_image".into(),
            path: Some("Built-in".into()),
            version: Some("image 0.25 (Rust Native)".into()),
            note: "内置支持 PNG/JPEG/WebP/BMP/TIFF/ICO 互转、缩放与压缩".into(),
        },
        ffmpeg,
        ffprobe,
        office_converter,
        pdf_ops: EngineCapability {
            available: true,
            engine_kind: "rust_lopdf".into(),
            path: Some("Built-in".into()),
            version: Some("lopdf 0.34 (Rust Native)".into()),
            note: "内置支持 PDF 合并与按页码区间拆分，零外部依赖".into(),
        },
        pdf_render,
    }
}
