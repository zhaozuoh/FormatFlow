use std::collections::HashMap;
use std::process::Command;
use std::sync::{Arc, Mutex};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
pub const CREATE_NO_WINDOW: u32 = 0x08000000;

/// 统一托管所有外部转换子进程（FFmpeg、LibreOffice、Office COM 导出脚本等），
/// 保证任务取消或应用退出时彻底清理整棵进程树，不留僵尸进程。
#[derive(Clone, Default)]
pub struct ProcessRegistry {
    pids: Arc<Mutex<HashMap<String, Vec<u32>>>>,
}

impl ProcessRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&self, task_id: &str, pid: u32) {
        if let Ok(mut guard) = self.pids.lock() {
            guard.entry(task_id.to_string()).or_default().push(pid);
        }
    }

    pub fn unregister(&self, task_id: &str, pid: u32) {
        if let Ok(mut guard) = self.pids.lock() {
            if let Some(list) = guard.get_mut(task_id) {
                list.retain(|&p| p != pid);
                if list.is_empty() {
                    guard.remove(task_id);
                }
            }
        }
    }

    pub fn kill_task(&self, task_id: &str) {
        let to_kill = {
            if let Ok(mut guard) = self.pids.lock() {
                guard.remove(task_id).unwrap_or_default()
            } else {
                Vec::new()
            }
        };
        for pid in to_kill {
            kill_pid_tree(pid);
        }
    }

    pub fn kill_all(&self) {
        let all: Vec<u32> = {
            if let Ok(mut guard) = self.pids.lock() {
                let collected = guard.values().flat_map(|v| v.iter().copied()).collect();
                guard.clear();
                collected
            } else {
                Vec::new()
            }
        };
        for pid in all {
            kill_pid_tree(pid);
        }
    }
}

pub fn kill_pid_tree(pid: u32) {
    #[cfg(windows)]
    {
        let _ = Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    }
    #[cfg(not(windows))]
    {
        let _ = Command::new("kill").args(["-9", &pid.to_string()]).output();
    }
}
