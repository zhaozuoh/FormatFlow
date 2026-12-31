import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import type {
  AddTaskRequest,
  AppSettings,
  ConversionTask,
  EngineStatus,
  QueueSnapshot,
  ScannedFileInfo,
} from "../types";

export const api = {
  getEngineStatus: () => invoke<EngineStatus>("get_engine_status"),
  refreshEngines: () => invoke<EngineStatus>("refresh_engines"),
  getSettings: () => invoke<AppSettings>("get_settings"),
  updateSettings: (settings: AppSettings) =>
    invoke<EngineStatus>("update_settings", { settings }),
  scanFiles: (paths: string[]) => invoke<ScannedFileInfo[]>("scan_files", { paths }),
  addTasks: (requests: AddTaskRequest[]) =>
    invoke<ConversionTask[]>("add_tasks", { requests }),
  getQueueSnapshot: () => invoke<QueueSnapshot>("get_queue_snapshot"),
  pauseQueue: () => invoke<void>("pause_queue"),
  resumeQueue: () => invoke<void>("resume_queue"),
  cancelTask: (taskId: string) => invoke<void>("cancel_task", { taskId }),
  cancelAllTasks: () => invoke<void>("cancel_all_tasks"),
  retryTask: (taskId: string) => invoke<void>("retry_task", { taskId }),
  retryAllFailed: () => invoke<void>("retry_all_failed"),
  removeTask: (taskId: string) => invoke<void>("remove_task", { taskId }),
  clearFinishedTasks: () => invoke<void>("clear_finished_tasks"),
  openPathInExplorer: (path: string) => invoke<void>("open_path_in_explorer", { path }),

  onQueueUpdated: (cb: (snap: QueueSnapshot) => void): Promise<UnlistenFn> =>
    listen<QueueSnapshot>("queue-updated", (event) => cb(event.payload)),

  pickFiles: async (): Promise<string[]> => {
    const res = await open({
      multiple: true,
      directory: false,
      title: "选择要转换的文件",
      filters: [
        {
          name: "所有支持格式",
          extensions: [
            "png", "jpg", "jpeg", "webp", "bmp", "tif", "tiff", "ico",
            "doc", "docx", "ppt", "pptx", "xls", "xlsx", "pdf",
            "mp4", "mkv", "mov", "webm",
            "mp3", "wav", "flac", "aac", "m4a", "ogg",
          ],
        },
      ],
    });
    if (!res) return [];
    return Array.isArray(res) ? res : [res];
  },

  pickFolder: async (title = "选择文件夹"): Promise<string | null> => {
    const res = await open({
      multiple: false,
      directory: true,
      title,
    });
    if (!res || Array.isArray(res)) return null;
    return res;
  },

  pickExecutable: async (title: string, ext: string): Promise<string | null> => {
    const res = await open({
      multiple: false,
      directory: false,
      title,
      filters: [{ name: ext.toUpperCase(), extensions: [ext] }],
    });
    if (!res || Array.isArray(res)) return null;
    return res;
  },
};
