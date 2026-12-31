use crate::engine::detect::scan_path_info;
use crate::models::{AddTaskRequest, AppSettings, ConversionTask, EngineStatus, QueueSnapshot, ScannedFileInfo};
use crate::queue::QueueManager;
use std::path::{Path, PathBuf};
use std::process::Command;
use tauri::State;

pub struct AppState {
    pub queue: QueueManager,
    pub settings_path: PathBuf,
}

impl AppState {
    pub fn load_or_default(settings_path: PathBuf) -> Self {
        let settings = std::fs::read_to_string(&settings_path)
            .ok()
            .and_then(|s| serde_json::from_str::<AppSettings>(&s).ok())
            .unwrap_or_default();
        Self {
            queue: QueueManager::new(settings),
            settings_path,
        }
    }

    pub fn save_settings(&self, settings: &AppSettings) {
        if let Some(parent) = self.settings_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(settings) {
            let _ = std::fs::write(&self.settings_path, json);
        }
    }
}

#[tauri::command]
pub fn get_engine_status(state: State<AppState>) -> EngineStatus {
    state.queue.get_engines()
}

#[tauri::command]
pub fn refresh_engines(state: State<AppState>) -> EngineStatus {
    state.queue.refresh_engines()
}

#[tauri::command]
pub fn get_settings(state: State<AppState>) -> AppSettings {
    state.queue.get_settings()
}

#[tauri::command]
pub fn update_settings(state: State<AppState>, settings: AppSettings) -> EngineStatus {
    state.save_settings(&settings);
    state.queue.update_settings(settings)
}

fn collect_files_recursive(path: &Path, depth: u8, out: &mut Vec<PathBuf>) {
    if path.is_file() {
        out.push(path.to_path_buf());
        return;
    }
    if depth == 0 || !path.is_dir() {
        return;
    }
    if let Ok(entries) = std::fs::read_dir(path) {
        for entry in entries.flatten() {
            collect_files_recursive(&entry.path(), depth - 1, out);
        }
    }
}

#[tauri::command]
pub fn scan_files(state: State<AppState>, paths: Vec<String>) -> Vec<ScannedFileInfo> {
    let engines = state.queue.get_engines();
    let mut files = Vec::new();
    for raw in paths {
        collect_files_recursive(Path::new(&raw), 2, &mut files);
    }
    files
        .iter()
        .filter_map(|p| scan_path_info(p, &engines))
        .collect()
}

#[tauri::command]
pub fn add_tasks(
    state: State<AppState>,
    requests: Vec<AddTaskRequest>,
) -> Result<Vec<ConversionTask>, String> {
    state.queue.add_tasks(requests)
}

#[tauri::command]
pub fn get_queue_snapshot(state: State<AppState>) -> QueueSnapshot {
    state.queue.snapshot()
}

#[tauri::command]
pub fn pause_queue(state: State<AppState>) {
    state.queue.pause();
}

#[tauri::command]
pub fn resume_queue(state: State<AppState>) {
    state.queue.resume();
}

#[tauri::command]
pub fn cancel_task(state: State<AppState>, task_id: String) {
    state.queue.cancel_task(&task_id);
}

#[tauri::command]
pub fn cancel_all_tasks(state: State<AppState>) {
    state.queue.cancel_all();
}

#[tauri::command]
pub fn retry_task(state: State<AppState>, task_id: String) {
    state.queue.retry_task(&task_id);
}

#[tauri::command]
pub fn retry_all_failed(state: State<AppState>) {
    state.queue.retry_all_failed();
}

#[tauri::command]
pub fn remove_task(state: State<AppState>, task_id: String) {
    state.queue.remove_task(&task_id);
}

#[tauri::command]
pub fn clear_finished_tasks(state: State<AppState>) {
    state.queue.clear_finished();
}

#[tauri::command]
pub fn open_path_in_explorer(path: String) -> Result<(), String> {
    let p = Path::new(&path);
    if !p.exists() {
        return Err(format!("路径不存在: {}", path));
    }
    #[cfg(windows)]
    {
        if p.is_file() {
            Command::new("explorer")
                .arg(format!("/select,{}", p.to_string_lossy()))
                .spawn()
                .map_err(|e| e.to_string())?;
        } else {
            Command::new("explorer")
                .arg(p)
                .spawn()
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}
