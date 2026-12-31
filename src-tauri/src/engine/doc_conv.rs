use crate::models::{ConflictPolicy, ConversionOptions, EngineStatus};
use crate::naming::{resolve_output_path, ResolvedOutput};
use crate::process_mgr::{ProcessRegistry, CREATE_NO_WINDOW};
use image::codecs::jpeg::JpegEncoder;
use image::ImageFormat;
use lopdf::{Bookmark, Dictionary, Document, Object, ObjectId};
use pdfium_render::prelude::*;
use std::collections::{BTreeMap, HashSet};
use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

pub struct DocConvertResult {
    pub output_paths: Vec<String>,
    pub skipped: bool,
    pub message: String,
}

fn escape_ps_single_quoted(s: &str) -> String {
    s.replace('\'', "''")
}

/// 将 Word / PPT / Excel 转换为 PDF（自动适配 LibreOffice 或 Microsoft Office COM）
pub fn convert_office_to_pdf<F>(
    task_id: &str,
    input_path: &Path,
    output_dir: &Path,
    policy: ConflictPolicy,
    engines: &EngineStatus,
    registry: &ProcessRegistry,
    cancel_flag: &Arc<AtomicBool>,
    mut on_progress: F,
) -> Result<DocConvertResult, String>
where
    F: FnMut(f32, &str),
{
    if !engines.office_converter.available {
        return Err("未检测到可用的 LibreOffice 或 Microsoft Office，无法转换 Office 文档".into());
    }
    if cancel_flag.load(Ordering::Relaxed) {
        return Err("任务已取消".into());
    }

    let out_path = match resolve_output_path(input_path, output_dir, "pdf", None, policy)? {
        ResolvedOutput::Skip(p) => {
            return Ok(DocConvertResult {
                output_paths: vec![p.to_string_lossy().to_string()],
                skipped: true,
                message: "目标 PDF 已存在，已按策略跳过".into(),
            });
        }
        ResolvedOutput::Write(p) => p,
    };

    let abs_input = std::fs::canonicalize(input_path)
        .map(|p| {
            let s = p.to_string_lossy().to_string();
            PathBuf::from(s.trim_start_matches(r"\\?\"))
        })
        .unwrap_or_else(|_| input_path.to_path_buf());

    if engines.office_converter.engine_kind == "libreoffice" {
        let soffice = engines
            .office_converter
            .path
            .as_deref()
            .ok_or("LibreOffice 路径缺失")?;
        on_progress(20.0, "正在调用 LibreOffice 转换 PDF...");
        let tmp_dir = std::env::temp_dir().join(format!("ff_lo_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&tmp_dir).map_err(|e| format!("创建临时目录失败: {}", e))?;

        let mut cmd = Command::new(soffice);
        cmd.args([
            "--headless",
            "--nologo",
            "--nofirststartwizard",
            "--convert-to",
            "pdf",
            "--outdir",
            &tmp_dir.to_string_lossy(),
            &abs_input.to_string_lossy(),
        ]);
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("启动 LibreOffice 失败: {}", e))?;
        let pid = child.id();
        registry.register(task_id, pid);
        let status = child.wait();
        registry.unregister(task_id, pid);

        if cancel_flag.load(Ordering::Relaxed) {
            let _ = std::fs::remove_dir_all(&tmp_dir);
            return Err("任务已取消".into());
        }

        let st = status.map_err(|e| format!("等待 LibreOffice 失败: {}", e))?;
        if !st.success() {
            let _ = std::fs::remove_dir_all(&tmp_dir);
            return Err(format!("LibreOffice 转换失败，退出码 {:?}", st.code()));
        }

        let stem = abs_input
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("output");
        let generated = tmp_dir.join(format!("{}.pdf", stem));
        if !generated.exists() {
            let _ = std::fs::remove_dir_all(&tmp_dir);
            return Err("LibreOffice 未生成预期 PDF 文件".into());
        }
        std::fs::copy(&generated, &out_path).map_err(|e| format!("保存 PDF 失败: {}", e))?;
        let _ = std::fs::remove_dir_all(&tmp_dir);

        on_progress(100.0, "Office 转 PDF 完成");
        return Ok(DocConvertResult {
            output_paths: vec![out_path.to_string_lossy().to_string()],
            skipped: false,
            message: "已通过 LibreOffice 导出 PDF".into(),
        });
    }

    // Microsoft Office COM 自动化（独立受控子进程）
    let ext = abs_input
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();

    let in_esc = escape_ps_single_quoted(&abs_input.to_string_lossy());
    let out_esc = escape_ps_single_quoted(&out_path.to_string_lossy());

    let ps_script = match ext.as_str() {
        "doc" | "docx" => format!(
            r#"$ErrorActionPreference = 'Stop'
$app = $null; $doc = $null
try {{
  $app = New-Object -ComObject Word.Application
  $app.Visible = $false
  $app.DisplayAlerts = 0
  $doc = $app.Documents.Open('{in_esc}', $false, $true)
  $doc.ExportAsFixedFormat('{out_esc}', 17)
}} finally {{
  if ($doc) {{ $doc.Close($false); [void][System.Runtime.InteropServices.Marshal]::ReleaseComObject($doc) }}
  if ($app) {{ $app.Quit(); [void][System.Runtime.InteropServices.Marshal]::ReleaseComObject($app) }}
  [GC]::Collect(); [GC]::WaitForPendingFinalizers()
}}"#
        ),
        "ppt" | "pptx" => format!(
            r#"$ErrorActionPreference = 'Stop'
$app = $null; $pres = $null
try {{
  $app = New-Object -ComObject PowerPoint.Application
  $pres = $app.Presentations.Open('{in_esc}', -1, 0, 0)
  $pres.SaveAs('{out_esc}', 32)
}} finally {{
  if ($pres) {{ $pres.Close(); [void][System.Runtime.InteropServices.Marshal]::ReleaseComObject($pres) }}
  if ($app) {{ $app.Quit(); [void][System.Runtime.InteropServices.Marshal]::ReleaseComObject($app) }}
  [GC]::Collect(); [GC]::WaitForPendingFinalizers()
}}"#
        ),
        "xls" | "xlsx" => format!(
            r#"$ErrorActionPreference = 'Stop'
$app = $null; $wb = $null
try {{
  $app = New-Object -ComObject Excel.Application
  $app.Visible = $false
  $app.DisplayAlerts = $false
  $wb = $app.Workbooks.Open('{in_esc}', 0, $true)
  $wb.ExportAsFixedFormat(0, '{out_esc}')
}} finally {{
  if ($wb) {{ $wb.Close($false); [void][System.Runtime.InteropServices.Marshal]::ReleaseComObject($wb) }}
  if ($app) {{ $app.Quit(); [void][System.Runtime.InteropServices.Marshal]::ReleaseComObject($app) }}
  [GC]::Collect(); [GC]::WaitForPendingFinalizers()
}}"#
        ),
        other => return Err(format!("不支持的 Office 文档扩展名: .{}", other)),
    };

    on_progress(25.0, "正在调用 Microsoft Office COM 导出 PDF...");
    let mut cmd = Command::new("powershell.exe");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-ExecutionPolicy",
        "Bypass",
        "-Command",
        &ps_script,
    ]);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let mut child = cmd
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("启动 Office COM 子进程失败: {}", e))?;
    let pid = child.id();
    registry.register(task_id, pid);

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    let mut timed_out = false;
    loop {
        if cancel_flag.load(Ordering::Relaxed) {
            registry.kill_task(task_id);
            let _ = child.wait();
            let _ = std::fs::remove_file(&out_path);
            return Err("任务已取消".into());
        }
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {
                if std::time::Instant::now() >= deadline {
                    timed_out = true;
                    registry.kill_task(task_id);
                    let _ = child.wait();
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
            Err(e) => {
                registry.unregister(task_id, pid);
                return Err(format!("等待 Office COM 子进程失败: {}", e));
            }
        }
    }
    registry.unregister(task_id, pid);

    if timed_out {
        let _ = std::fs::remove_file(&out_path);
        return Err("Microsoft Office 导出超时（60s，可能存在弹窗或未激活），建议在设置中配置 LibreOffice".into());
    }

    let out = child
        .wait_with_output()
        .map_err(|e| format!("读取 Office COM 输出失败: {}", e))?;
    if !out.status.success() || !out_path.exists() {
        let _ = std::fs::remove_file(&out_path);
        let err_msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if err_msg.is_empty() {
            "Microsoft Office 导出 PDF 失败".into()
        } else {
            format!("Microsoft Office 导出 PDF 失败: {}", err_msg)
        });
    }

    on_progress(100.0, "Office 转 PDF 完成");
    Ok(DocConvertResult {
        output_paths: vec![out_path.to_string_lossy().to_string()],
        skipped: false,
        message: "已通过 Microsoft Office COM 导出 PDF".into(),
    })
}

/// 纯 Rust PDF 合并（lopdf）
pub fn merge_pdfs<F>(
    input_paths: &[PathBuf],
    output_dir: &Path,
    policy: ConflictPolicy,
    cancel_flag: &Arc<AtomicBool>,
    mut on_progress: F,
) -> Result<DocConvertResult, String>
where
    F: FnMut(f32, &str),
{
    if input_paths.len() < 2 {
        return Err("PDF 合并至少需要 2 个 PDF 文件".into());
    }
    let first = &input_paths[0];
    let out_path = match resolve_output_path(first, output_dir, "pdf", Some("_merged"), policy)? {
        ResolvedOutput::Skip(p) => {
            return Ok(DocConvertResult {
                output_paths: vec![p.to_string_lossy().to_string()],
                skipped: true,
                message: "合并目标文件已存在，已按策略跳过".into(),
            });
        }
        ResolvedOutput::Write(p) => p,
    };

    let mut max_id = 1u32;
    let mut documents_pages: BTreeMap<ObjectId, Object> = BTreeMap::new();
    let mut documents_objects: BTreeMap<ObjectId, Object> = BTreeMap::new();
    let mut document = Document::with_version("1.5");
    let mut total_pages = 0usize;

    for (idx, p) in input_paths.iter().enumerate() {
        if cancel_flag.load(Ordering::Relaxed) {
            return Err("任务已取消".into());
        }
        let pct = ((idx as f32 / input_paths.len() as f32) * 80.0).max(5.0);
        on_progress(pct, &format!("正在读取第 {}/{} 个 PDF...", idx + 1, input_paths.len()));

        let mut doc = Document::load(p)
            .map_err(|e| format!("无法打开 PDF ({}): {}", p.display(), e))?;
        doc.renumber_objects_with(max_id);
        max_id = doc.max_id + 1;

        let pages = doc.get_pages();
        total_pages += pages.len();
        let mut first_page_id: Option<ObjectId> = None;

        for (_, object_id) in pages {
            if first_page_id.is_none() {
                first_page_id = Some(object_id);
            }
            if let Ok(obj) = doc.get_object(object_id) {
                documents_pages.insert(object_id, obj.to_owned());
            }
        }

        if let Some(fp) = first_page_id {
            let title = p
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Document")
                .to_string();
            document.add_bookmark(Bookmark::new(title, [0.0, 0.0, 1.0], 0, fp), None);
        }

        for (object_id, object) in doc.objects {
            match object.type_name().unwrap_or("") {
                "Catalog" | "Pages" | "Page" | "Outlines" | "Outline" => {}
                _ => {
                    documents_objects.insert(object_id, object);
                }
            }
        }
    }

    on_progress(85.0, "正在重建 PDF 页面树...");
    let catalog_id = document.new_object_id();
    let pages_id = document.new_object_id();

    let mut page_kids: Vec<Object> = Vec::new();
    for (object_id, mut object) in documents_pages {
        if let Ok(dict) = object.as_dict_mut() {
            dict.set("Parent", pages_id);
        }
        document.objects.insert(object_id, object);
        page_kids.push(Object::Reference(object_id));
    }

    for (object_id, object) in documents_objects {
        document.objects.insert(object_id, object);
    }

    let mut pages_dict = Dictionary::new();
    pages_dict.set("Type", "Pages");
    pages_dict.set("Kids", page_kids);
    pages_dict.set("Count", total_pages as i64);
    document.objects.insert(pages_id, Object::Dictionary(pages_dict));

    let mut catalog_dict = Dictionary::new();
    catalog_dict.set("Type", "Catalog");
    catalog_dict.set("Pages", pages_id);
    document
        .objects
        .insert(catalog_id, Object::Dictionary(catalog_dict));
    document.trailer.set("Root", catalog_id);
    document.max_id = document.objects.keys().map(|(id, _)| *id).max().unwrap_or(1);
    document.compress();

    document
        .save(&out_path)
        .map_err(|e| format!("保存合并后的 PDF 失败: {}", e))?;

    on_progress(100.0, "PDF 合并完成");
    Ok(DocConvertResult {
        output_paths: vec![out_path.to_string_lossy().to_string()],
        skipped: false,
        message: format!("已合并 {} 个 PDF（共 {} 页）", input_paths.len(), total_pages),
    })
}

/// 解析类似 "1-2, 4, 6-8" 的页码区间；若为空则返回每页单独区间
fn parse_split_ranges(spec: Option<&str>, total_pages: u32) -> Result<Vec<(String, Vec<u32>)>, String> {
    let trimmed = spec.unwrap_or("").trim();
    if trimmed.is_empty() {
        return Ok((1..=total_pages)
            .map(|p| (format!("_page_{}", p), vec![p]))
            .collect());
    }

    let mut groups = Vec::new();
    for raw_part in trimmed.split([',', '，', ';']) {
        let part = raw_part.trim();
        if part.is_empty() {
            continue;
        }
        if let Some((a, b)) = part.split_once('-') {
            let start: u32 = a
                .trim()
                .parse()
                .map_err(|_| format!("无效页码区间: {}", part))?;
            let end: u32 = b
                .trim()
                .parse()
                .map_err(|_| format!("无效页码区间: {}", part))?;
            if start == 0 || end < start || end > total_pages {
                return Err(format!(
                    "页码区间 {} 超出文档总页数 (1-{})",
                    part, total_pages
                ));
            }
            groups.push((format!("_p{}-{}", start, end), (start..=end).collect()));
        } else {
            let p: u32 = part
                .parse()
                .map_err(|_| format!("无效页码: {}", part))?;
            if p == 0 || p > total_pages {
                return Err(format!("页码 {} 超出文档总页数 (1-{})", p, total_pages));
            }
            groups.push((format!("_p{}", p), vec![p]));
        }
    }

    if groups.is_empty() {
        return Err("页码区间格式为空或无效".into());
    }
    Ok(groups)
}

/// 纯 Rust PDF 拆分（lopdf）
pub fn split_pdf<F>(
    input_path: &Path,
    output_dir: &Path,
    policy: ConflictPolicy,
    options: &ConversionOptions,
    cancel_flag: &Arc<AtomicBool>,
    mut on_progress: F,
) -> Result<DocConvertResult, String>
where
    F: FnMut(f32, &str),
{
    on_progress(10.0, "正在解析 PDF 页数...");
    let source = Document::load(input_path)
        .map_err(|e| format!("无法打开 PDF: {}", e))?;
    let total_pages = source.get_pages().len() as u32;
    if total_pages == 0 {
        return Err("该 PDF 不包含任何页面".into());
    }

    let groups = parse_split_ranges(options.pdf_split_ranges.as_deref(), total_pages)?;
    let mut outputs = Vec::new();
    let mut skipped_count = 0usize;

    for (idx, (suffix, keep_pages)) in groups.iter().enumerate() {
        if cancel_flag.load(Ordering::Relaxed) {
            return Err("任务已取消".into());
        }
        let pct = 15.0 + (idx as f32 / groups.len() as f32) * 80.0;
        on_progress(pct, &format!("正在拆分第 {}/{} 份...", idx + 1, groups.len()));

        let out_path = match resolve_output_path(input_path, output_dir, "pdf", Some(suffix), policy)? {
            ResolvedOutput::Skip(p) => {
                skipped_count += 1;
                outputs.push(p.to_string_lossy().to_string());
                continue;
            }
            ResolvedOutput::Write(p) => p,
        };

        let mut cloned = source.clone();
        let keep_set: HashSet<u32> = keep_pages.iter().copied().collect();
        let to_delete: Vec<u32> = (1..=total_pages)
            .filter(|p| !keep_set.contains(p))
            .collect();
        if !to_delete.is_empty() {
            cloned.delete_pages(&to_delete);
        }
        cloned.prune_objects();
        cloned.compress();
        cloned
            .save(&out_path)
            .map_err(|e| format!("保存拆分 PDF 失败: {}", e))?;
        outputs.push(out_path.to_string_lossy().to_string());
    }

    on_progress(100.0, "PDF 拆分完成");
    let all_skipped = skipped_count == groups.len();
    Ok(DocConvertResult {
        output_paths: outputs,
        skipped: all_skipped,
        message: if all_skipped {
            "所有拆分目标均已存在，已跳过".into()
        } else {
            format!("已拆分为 {} 个 PDF 文件", groups.len() - skipped_count)
        },
    })
}

/// PDF 页面转图片（优先 PDFium 原生渲染，其次 pdftoppm / mutool）
pub fn pdf_to_images<F>(
    task_id: &str,
    input_path: &Path,
    output_dir: &Path,
    policy: ConflictPolicy,
    options: &ConversionOptions,
    engines: &EngineStatus,
    registry: &ProcessRegistry,
    cancel_flag: &Arc<AtomicBool>,
    mut on_progress: F,
) -> Result<DocConvertResult, String>
where
    F: FnMut(f32, &str),
{
    if !engines.pdf_render.available {
        return Err("未检测到可用的 PDF 渲染引擎 (pdfium.dll / pdftoppm / mutool)".into());
    }

    let img_ext = match options.pdf_image_format.to_lowercase().as_str() {
        "jpg" | "jpeg" => "jpg",
        "webp" => "webp",
        _ => "png",
    };
    let dpi = options.pdf_dpi.clamp(72, 300);

    if engines.pdf_render.engine_kind == "pdfium" {
        let dll_path = engines
            .pdf_render
            .path
            .as_deref()
            .ok_or("pdfium.dll 路径缺失")?;
        on_progress(8.0, "正在加载 PDFium 渲染引擎...");
        let bindings = Pdfium::bind_to_library(dll_path)
            .map_err(|e| format!("加载 pdfium.dll 失败 ({}): {:?}", dll_path, e))?;
        let pdfium = Pdfium::new(bindings);
        let doc = pdfium
            .load_pdf_from_file(input_path, None)
            .map_err(|e| format!("PDFium 打开文档失败: {:?}", e))?;

        let total = doc.pages().len() as usize;
        if total == 0 {
            return Err("PDF 文档没有可渲染页面".into());
        }

        let mut outputs = Vec::new();
        let mut skipped_count = 0usize;
        let scale = dpi as f32 / 72.0;

        for (idx, page) in doc.pages().iter().enumerate() {
            if cancel_flag.load(Ordering::Relaxed) {
                return Err("任务已取消".into());
            }
            let pct = 12.0 + (idx as f32 / total as f32) * 85.0;
            on_progress(pct, &format!("正在渲染第 {}/{} 页 ({} DPI)...", idx + 1, total, dpi));

            let suffix = format!("_page_{:03}", idx + 1);
            let out_path =
                match resolve_output_path(input_path, output_dir, img_ext, Some(&suffix), policy)? {
                    ResolvedOutput::Skip(p) => {
                        skipped_count += 1;
                        outputs.push(p.to_string_lossy().to_string());
                        continue;
                    }
                    ResolvedOutput::Write(p) => p,
                };

            let target_w = (page.width().value * scale).round().max(1.0) as i32;
            let render_cfg = PdfRenderConfig::new()
                .set_target_width(target_w)
                .render_form_data(true)
                .render_annotations(true);
            let bitmap = page
                .render_with_config(&render_cfg)
                .map_err(|e| format!("渲染第 {} 页失败: {:?}", idx + 1, e))?;
            let dyn_img = bitmap.as_image();

            match img_ext {
                "jpg" => {
                    let rgb = dyn_img.to_rgb8();
                    let file = File::create(&out_path)
                        .map_err(|e| format!("创建图片文件失败: {}", e))?;
                    let mut writer = BufWriter::new(file);
                    let mut enc =
                        JpegEncoder::new_with_quality(&mut writer, options.image_quality.clamp(10, 100));
                    enc.encode_image(&rgb)
                        .map_err(|e| format!("JPEG 编码失败: {}", e))?;
                }
                "webp" => {
                    dyn_img
                        .save_with_format(&out_path, ImageFormat::WebP)
                        .map_err(|e| format!("WebP 编码失败: {}", e))?;
                }
                _ => {
                    dyn_img
                        .save_with_format(&out_path, ImageFormat::Png)
                        .map_err(|e| format!("PNG 编码失败: {}", e))?;
                }
            }
            outputs.push(out_path.to_string_lossy().to_string());
        }

        on_progress(100.0, "PDF 转图片完成");
        return Ok(DocConvertResult {
            output_paths: outputs,
            skipped: skipped_count == total,
            message: format!("已渲染 {} 页为 {} ({} DPI)", total - skipped_count, img_ext.to_uppercase(), dpi),
        });
    }

    // 回退：pdftoppm / mutool
    let bin = engines
        .pdf_render
        .path
        .as_deref()
        .ok_or("PDF 渲染工具路径缺失")?;
    let tmp_dir = std::env::temp_dir().join(format!("ff_pdfimg_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&tmp_dir).map_err(|e| format!("创建临时目录失败: {}", e))?;

    on_progress(20.0, "正在调用外部渲染工具转换 PDF...");
    let mut cmd = Command::new(bin);
    if engines.pdf_render.engine_kind == "pdftoppm" {
        let fmt_flag = if img_ext == "jpg" { "-jpeg" } else { "-png" };
        cmd.args([
            fmt_flag,
            "-r",
            &dpi.to_string(),
            &input_path.to_string_lossy(),
            &tmp_dir.join("page").to_string_lossy(),
        ]);
    } else {
        cmd.args([
            "draw",
            "-r",
            &dpi.to_string(),
            "-o",
            &tmp_dir.join("page-%03d.png").to_string_lossy(),
            &input_path.to_string_lossy(),
        ]);
    }
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let mut child = cmd.spawn().map_err(|e| format!("启动 PDF 渲染工具失败: {}", e))?;
    let pid = child.id();
    registry.register(task_id, pid);
    let status = child.wait();
    registry.unregister(task_id, pid);

    if cancel_flag.load(Ordering::Relaxed) {
        let _ = std::fs::remove_dir_all(&tmp_dir);
        return Err("任务已取消".into());
    }
    let st = status.map_err(|e| format!("等待 PDF 渲染工具失败: {}", e))?;
    if !st.success() {
        let _ = std::fs::remove_dir_all(&tmp_dir);
        return Err("PDF 渲染工具执行失败".into());
    }

    let mut rendered: Vec<PathBuf> = std::fs::read_dir(&tmp_dir)
        .map_err(|e| e.to_string())?
        .filter_map(|e| e.ok().map(|x| x.path()))
        .filter(|p| p.is_file())
        .collect();
    rendered.sort();

    let mut outputs = Vec::new();
    for (idx, src_img) in rendered.iter().enumerate() {
        let suffix = format!("_page_{:03}", idx + 1);
        match resolve_output_path(input_path, output_dir, img_ext, Some(&suffix), policy)? {
            ResolvedOutput::Skip(p) => outputs.push(p.to_string_lossy().to_string()),
            ResolvedOutput::Write(dst) => {
                if img_ext == "webp" {
                    let im = image::open(src_img).map_err(|e| e.to_string())?;
                    im.save_with_format(&dst, ImageFormat::WebP)
                        .map_err(|e| e.to_string())?;
                } else {
                    std::fs::copy(src_img, &dst).map_err(|e| e.to_string())?;
                }
                outputs.push(dst.to_string_lossy().to_string());
            }
        }
    }
    let _ = std::fs::remove_dir_all(&tmp_dir);
    on_progress(100.0, "PDF 转图片完成");
    Ok(DocConvertResult {
        output_paths: outputs.clone(),
        skipped: false,
        message: format!("已渲染 {} 页为 {}", outputs.len(), img_ext.to_uppercase()),
    })
}
