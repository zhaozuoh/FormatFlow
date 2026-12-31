pub mod commands;
pub mod engine;
pub mod models;
pub mod naming;
pub mod process_mgr;
pub mod queue;

use commands::AppState;
use std::path::PathBuf;
use tauri::Manager;

fn resolve_settings_path() -> PathBuf {
    // 便携优先：若 exe 同目录存在 data 目录则存入 data/settings.json，否则存 AppData
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let portable_data = dir.join("data");
            if portable_data.is_dir() {
                return portable_data.join("settings.json");
            }
        }
    }
    std::env::var("APPDATA")
        .map(|a| PathBuf::from(a).join("FormatFlow").join("settings.json"))
        .unwrap_or_else(|_| PathBuf::from("settings.json"))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let settings_path = resolve_settings_path();
    let app_state = AppState::load_or_default(settings_path);
    let queue_for_exit = app_state.queue.clone();

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(app_state)
        .setup(|app| {
            let state = app.state::<AppState>();
            state.queue.bind_app(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_engine_status,
            commands::refresh_engines,
            commands::get_settings,
            commands::update_settings,
            commands::scan_files,
            commands::add_tasks,
            commands::get_queue_snapshot,
            commands::pause_queue,
            commands::resume_queue,
            commands::cancel_task,
            commands::cancel_all_tasks,
            commands::retry_task,
            commands::retry_all_failed,
            commands::remove_task,
            commands::clear_finished_tasks,
            commands::open_path_in_explorer,
        ])
        .build(tauri::generate_context!())
        .expect("构建 FormatFlow Tauri 应用失败");

    app.run(move |_app_handle, event| {
        if let tauri::RunEvent::Exit = event {
            queue_for_exit.shutdown();
        }
    });
}
