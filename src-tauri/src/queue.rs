use crate::engine::detect::{classify_extension, detect_all_engines, supported_targets_for};
use crate::engine::{doc_conv, image_conv, media_conv};
use crate::models::{
    AddTaskRequest, AppSettings, ConversionTask, EngineStatus, FileCategory, QueueSnapshot,
    TaskStatus,
};
use crate::process_mgr::ProcessRegistry;
use chrono::Utc;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tauri::{AppHandle, Emitter};

struct QueueInner {
    paused: bool,
    running_count: usize,
    tasks: Vec<ConversionTask>,
    cancel_flags: HashMap<String, Arc<AtomicBool>>,
}

#[derive(Clone)]
pub struct QueueManager {
    inner: Arc<Mutex<QueueInner>>,
    settings: Arc<Mutex<AppSettings>>,
    engines: Arc<Mutex<EngineStatus>>,
    registry: ProcessRegistry,
    office_lock: Arc<Mutex<()>>,
    app_handle: Arc<Mutex<Option<AppHandle>>>,
}

impl QueueManager {
    pub fn new(settings: AppSettings) -> Self {
        let engines = detect_all_engines(&settings);
        Self {
            inner: Arc::new(Mutex::new(QueueInner {
                paused: false,
                running_count: 0,
                tasks: Vec::new(),
                cancel_flags: HashMap::new(),
            })),
            settings: Arc::new(Mutex::new(settings)),
            engines: Arc::new(Mutex::new(engines)),
            registry: ProcessRegistry::new(),
            office_lock: Arc::new(Mutex::new(())),
            app_handle: Arc::new(Mutex::new(None)),
        }
    }

    pub fn bind_app(&self, app: AppHandle) {
        if let Ok(mut g) = self.app_handle.lock() {
            *g = Some(app);
        }
    }

    pub fn get_settings(&self) -> AppSettings {
        self.settings.lock().map(|g| g.clone()).unwrap_or_default()
    }

    pub fn update_settings(&self, new_settings: AppSettings) -> EngineStatus {
        let mut s = new_settings;
        s.max_concurrency = s.max_concurrency.clamp(1, 4);
        if let Ok(mut g) = self.settings.lock() {
            *g = s.clone();
        }
        let detected = detect_all_engines(&s);
        if let Ok(mut eg) = self.engines.lock() {
            *eg = detected.clone();
        }
        self.schedule_next();
        self.emit_snapshot();
        detected
    }

    pub fn get_engines(&self) -> EngineStatus {
        self.engines.lock().map(|g| g.clone()).unwrap_or_else(|_| {
            detect_all_engines(&AppSettings::default())
        })
    }

    pub fn refresh_engines(&self) -> EngineStatus {
        let s = self.get_settings();
        let detected = detect_all_engines(&s);
        if let Ok(mut eg) = self.engines.lock() {
            *eg = detected.clone();
        }
        detected
    }

    pub fn snapshot(&self) -> QueueSnapshot {
        let max_c = self.get_settings().max_concurrency;
        if let Ok(g) = self.inner.lock() {
            QueueSnapshot {
                paused: g.paused,
                max_concurrency: max_c,
                running_count: g.running_count,
                tasks: g.tasks.clone(),
            }
        } else {
            QueueSnapshot {
                paused: false,
                max_concurrency: max_c,
                running_count: 0,
                tasks: Vec::new(),
            }
        }
    }

    fn emit_snapshot(&self) {
        let snap = self.snapshot();
        if let Ok(g) = self.app_handle.lock() {
            if let Some(ref app) = *g {
                let _ = app.emit("queue-updated", &snap);
            }
        }
    }

    pub fn add_tasks(&self, reqs: Vec<AddTaskRequest>) -> Result<Vec<ConversionTask>, String> {
        let engines = self.get_engines();
        let mut added = Vec::new();

        for req in reqs {
            let p = Path::new(&req.input_path);
            if !p.exists() {
                continue;
            }
            let meta = std::fs::metadata(p).ok();
            let size = meta.map(|m| m.len()).unwrap_or(0);
            let name = p
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("file")
                .to_string();
            let ext = p
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_lowercase();
            let category = classify_extension(&ext);
            let supported = supported_targets_for(&ext, &engines);
            let target = req.target_format.to_lowercase();

            let (status, error, message) = if !supported.contains(&target) {
                (
                    TaskStatus::Failed,
                    Some(format!(
                        "当前环境不支持将 .{} 转换为 {}（引擎未就绪或格式不兼容）",
                        ext, target
                    )),
                    "格式或引擎不支持".to_string(),
                )
            } else {
                (TaskStatus::Pending, None, "等待队列调度...".to_string())
            };

            let task = ConversionTask {
                id: uuid::Uuid::new_v4().to_string(),
                input_path: req.input_path,
                input_name: name,
                input_size: size,
                category,
                source_ext: ext,
                target_format: target,
                output_dir: req.output_dir,
                output_paths: Vec::new(),
                conflict_policy: req.conflict_policy,
                options: req.options,
                status,
                progress: 0.0,
                message,
                error,
                duration_ms: None,
                created_at: Utc::now().to_rfc3339(),
                completed_at: None,
            };
            added.push(task);
        }

        if let Ok(mut g) = self.inner.lock() {
            g.tasks.extend(added.clone());
        }
        self.emit_snapshot();
        self.schedule_next();
        Ok(added)
    }

    pub fn pause(&self) {
        if let Ok(mut g) = self.inner.lock() {
            g.paused = true;
            for t in &mut g.tasks {
                if t.status == TaskStatus::Pending {
                    t.status = TaskStatus::Paused;
                    t.message = "队列已暂停".into();
                }
            }
        }
        self.emit_snapshot();
    }

    pub fn resume(&self) {
        if let Ok(mut g) = self.inner.lock() {
            g.paused = false;
            for t in &mut g.tasks {
                if t.status == TaskStatus::Paused {
                    t.status = TaskStatus::Pending;
                    t.message = "等待队列调度...".into();
                }
            }
        }
        self.emit_snapshot();
        self.schedule_next();
    }

    pub fn cancel_task(&self, task_id: &str) {
        if let Ok(mut g) = self.inner.lock() {
            if let Some(flag) = g.cancel_flags.get(task_id) {
                flag.store(true, Ordering::Relaxed);
            }
            if let Some(t) = g.tasks.iter_mut().find(|t| t.id == task_id) {
                match t.status {
                    TaskStatus::Pending | TaskStatus::Paused => {
                        t.status = TaskStatus::Cancelled;
                        t.message = "已取消".into();
                    }
                    TaskStatus::Running => {
                        t.message = "正在终止转换进程...".into();
                    }
                    _ => {}
                }
            }
        }
        self.registry.kill_task(task_id);
        self.emit_snapshot();
    }

    pub fn cancel_all(&self) {
        let running_ids: Vec<String> = {
            if let Ok(mut g) = self.inner.lock() {
                let mut ids = Vec::new();
                for t in &mut g.tasks {
                    match t.status {
                        TaskStatus::Pending | TaskStatus::Paused => {
                            t.status = TaskStatus::Cancelled;
                            t.message = "已取消".into();
                        }
                        TaskStatus::Running => {
                            ids.push(t.id.clone());
                            t.message = "正在终止转换进程...".into();
                        }
                        _ => {}
                    }
                }
                for id in &ids {
                    if let Some(flag) = g.cancel_flags.get(id) {
                        flag.store(true, Ordering::Relaxed);
                    }
                }
                ids
            } else {
                Vec::new()
            }
        };
        for id in running_ids {
            self.registry.kill_task(&id);
        }
        self.emit_snapshot();
    }

    pub fn retry_task(&self, task_id: &str) {
        if let Ok(mut g) = self.inner.lock() {
            let paused = g.paused;
            if let Some(t) = g.tasks.iter_mut().find(|t| t.id == task_id) {
                if matches!(t.status, TaskStatus::Failed | TaskStatus::Cancelled) {
                    t.status = if paused {
                        TaskStatus::Paused
                    } else {
                        TaskStatus::Pending
                    };
                    t.progress = 0.0;
                    t.error = None;
                    t.output_paths.clear();
                    t.duration_ms = None;
                    t.completed_at = None;
                    t.message = if paused {
                        "队列已暂停（等待恢复后重试）".into()
                    } else {
                        "等待重试...".into()
                    };
                }
            }
        }
        self.emit_snapshot();
        self.schedule_next();
    }

    pub fn retry_all_failed(&self) {
        if let Ok(mut g) = self.inner.lock() {
            let paused = g.paused;
            for t in &mut g.tasks {
                if matches!(t.status, TaskStatus::Failed | TaskStatus::Cancelled) {
                    t.status = if paused {
                        TaskStatus::Paused
                    } else {
                        TaskStatus::Pending
                    };
                    t.progress = 0.0;
                    t.error = None;
                    t.output_paths.clear();
                    t.duration_ms = None;
                    t.completed_at = None;
                    t.message = if paused {
                        "队列已暂停（等待恢复后重试）".into()
                    } else {
                        "等待重试...".into()
                    };
                }
            }
        }
        self.emit_snapshot();
        self.schedule_next();
    }

    pub fn remove_task(&self, task_id: &str) {
        self.cancel_task(task_id);
        if let Ok(mut g) = self.inner.lock() {
            g.tasks.retain(|t| t.id != task_id);
            g.cancel_flags.remove(task_id);
        }
        self.emit_snapshot();
    }

    pub fn clear_finished(&self) {
        if let Ok(mut g) = self.inner.lock() {
            g.tasks.retain(|t| {
                matches!(
                    t.status,
                    TaskStatus::Pending | TaskStatus::Running | TaskStatus::Paused
                )
            });
        }
        self.emit_snapshot();
    }

    pub fn shutdown(&self) {
        self.cancel_all();
        self.registry.kill_all();
    }

    fn schedule_next(&self) {
        let max_c = self.get_settings().max_concurrency.clamp(1, 4);
        let to_spawn: Vec<(ConversionTask, Arc<AtomicBool>)> = {
            let Ok(mut g) = self.inner.lock() else {
                return;
            };
            if g.paused {
                return;
            }
            let mut list = Vec::new();
            while g.running_count < max_c {
                let next_idx = g.tasks.iter().position(|t| t.status == TaskStatus::Pending);
                let Some(idx) = next_idx else {
                    break;
                };
                g.tasks[idx].status = TaskStatus::Running;
                g.tasks[idx].progress = 1.0;
                g.tasks[idx].message = "准备执行...".into();
                g.tasks[idx].error = None;
                g.running_count += 1;

                let flag = Arc::new(AtomicBool::new(false));
                let task_clone = g.tasks[idx].clone();
                g.cancel_flags.insert(task_clone.id.clone(), flag.clone());
                list.push((task_clone, flag));
            }
            list
        };

        if !to_spawn.is_empty() {
            self.emit_snapshot();
        }

        for (task, cancel_flag) in to_spawn {
            let mgr = self.clone();
            std::thread::spawn(move || {
                mgr.execute_task(task, cancel_flag);
            });
        }
    }

    fn update_progress(&self, task_id: &str, progress: f32, msg: &str) {
        let mut changed = false;
        if let Ok(mut g) = self.inner.lock() {
            if let Some(t) = g.tasks.iter_mut().find(|t| t.id == task_id) {
                if (t.progress - progress).abs() >= 1.0 || t.message != msg {
                    t.progress = progress;
                    t.message = msg.to_string();
                    changed = true;
                }
            }
        }
        if changed {
            self.emit_snapshot();
        }
    }

    fn execute_task(&self, task: ConversionTask, cancel_flag: Arc<AtomicBool>) {
        let started = Instant::now();
        let engines = self.get_engines();
        let input_path = PathBuf::from(&task.input_path);
        let output_dir = PathBuf::from(&task.output_dir);
        let task_id = task.id.clone();

        let mgr_prog = self.clone();
        let tid_prog = task_id.clone();
        let mut on_progress = move |pct: f32, msg: &str| {
            mgr_prog.update_progress(&tid_prog, pct, msg);
        };

        let result: Result<(Vec<String>, bool, String), String> = match task.category {
            FileCategory::Image => image_conv::convert_image(
                &task_id,
                &input_path,
                &output_dir,
                &task.target_format,
                task.conflict_policy,
                &task.options,
                &engines,
                &self.registry,
                &cancel_flag,
                &mut on_progress,
            )
            .map(|r| (r.output_paths, r.skipped, r.message)),

            FileCategory::Video | FileCategory::Audio => media_conv::convert_media(
                &task_id,
                &input_path,
                &output_dir,
                &task.target_format,
                task.conflict_policy,
                &task.options,
                &engines,
                &self.registry,
                &cancel_flag,
                &mut on_progress,
            )
            .map(|r| (r.output_paths, r.skipped, r.message)),

            FileCategory::Document => match task.target_format.as_str() {
                "pdf" => {
                    // Office COM 串行保护，避免多实例并发冲突
                    let _guard = self.office_lock.lock().ok();
                    doc_conv::convert_office_to_pdf(
                        &task_id,
                        &input_path,
                        &output_dir,
                        task.conflict_policy,
                        &engines,
                        &self.registry,
                        &cancel_flag,
                        &mut on_progress,
                    )
                    .map(|r| (r.output_paths, r.skipped, r.message))
                }
                "pdf_merge" => {
                    let mut all_inputs = vec![input_path.clone()];
                    for extra in &task.options.pdf_merge_inputs {
                        let ep = PathBuf::from(extra);
                        if ep != input_path {
                            all_inputs.push(ep);
                        }
                    }
                    doc_conv::merge_pdfs(
                        &all_inputs,
                        &output_dir,
                        task.conflict_policy,
                        &cancel_flag,
                        &mut on_progress,
                    )
                    .map(|r| (r.output_paths, r.skipped, r.message))
                }
                "pdf_split" => doc_conv::split_pdf(
                    &input_path,
                    &output_dir,
                    task.conflict_policy,
                    &task.options,
                    &cancel_flag,
                    &mut on_progress,
                )
                .map(|r| (r.output_paths, r.skipped, r.message)),
                "pdf_to_images" => doc_conv::pdf_to_images(
                    &task_id,
                    &input_path,
                    &output_dir,
                    task.conflict_policy,
                    &task.options,
                    &engines,
                    &self.registry,
                    &cancel_flag,
                    &mut on_progress,
                )
                .map(|r| (r.output_paths, r.skipped, r.message)),
                other => Err(format!("不支持的文档操作: {}", other)),
            },
            FileCategory::Unknown => Err("不支持的文件类型".into()),
        };

        let elapsed = started.elapsed().as_millis() as u64;
        let cancelled = cancel_flag.load(Ordering::Relaxed);

        if let Ok(mut g) = self.inner.lock() {
            g.running_count = g.running_count.saturating_sub(1);
            g.cancel_flags.remove(&task_id);
            if let Some(t) = g.tasks.iter_mut().find(|t| t.id == task_id) {
                t.duration_ms = Some(elapsed);
                t.completed_at = Some(Utc::now().to_rfc3339());
                if cancelled {
                    t.status = TaskStatus::Cancelled;
                    t.message = "已取消".into();
                    t.error = None;
                } else {
                    match result {
                        Ok((outputs, skipped, msg)) => {
                            t.output_paths = outputs;
                            t.progress = 100.0;
                            t.status = if skipped {
                                TaskStatus::Skipped
                            } else {
                                TaskStatus::Completed
                            };
                            t.message = msg;
                            t.error = None;
                        }
                        Err(e) => {
                            t.status = TaskStatus::Failed;
                            t.message = "转换失败".into();
                            t.error = Some(e);
                        }
                    }
                }
            }
        }

        self.emit_snapshot();
        self.schedule_next();
    }
}
