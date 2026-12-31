import React, { useCallback, useEffect, useMemo, useState } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import {
  FileAudio,
  FileImage,
  FileText,
  FileVideo,
  FolderInput,
  FolderOpen,
  Layers,
  Merge,
  Moon,
  Play,
  Plus,
  Settings,
  Sun,
  Trash2,
  UploadCloud,
  X,
} from "lucide-react";
import { OptionsPanel } from "./components/OptionsPanel";
import { QueueList } from "./components/QueueList";
import { SettingsPanel } from "./components/SettingsPanel";
import { api } from "./lib/tauri";
import {
  BUILTIN_PRESETS,
  categoryLabel,
  DEFAULT_OPTIONS,
  formatBytes,
  TARGET_LABELS,
  type AddTaskRequest,
  type AppSettings,
  type ConversionOptions,
  type ConversionPreset,
  type EngineStatus,
  type NavTab,
  type QueueSnapshot,
  type StagedFile,
} from "./types";

function pickDefaultTarget(ext: string, supported: string[]): string {
  if (supported.length === 0) return "";
  const lower = ext.toLowerCase();
  // 默认选一个不同于源扩展名的常用目标格式
  const preferred: Record<string, string[]> = {
    png: ["webp", "jpeg", "ico"],
    jpg: ["webp", "png"],
    jpeg: ["webp", "png"],
    webp: ["png", "jpeg"],
    bmp: ["png", "jpeg"],
    tiff: ["png", "jpeg"],
    tif: ["png", "jpeg"],
    ico: ["png", "webp"],
    pdf: ["pdf_to_images", "pdf_split"],
    mp4: ["mkv", "webm", "mp3"],
    mkv: ["mp4", "mp3"],
    mov: ["mp4", "mp3"],
    webm: ["mp4", "mp3"],
    mp3: ["wav", "flac", "ogg"],
    wav: ["mp3", "flac"],
    flac: ["mp3", "wav"],
    aac: ["mp3", "wav"],
    m4a: ["mp3", "wav"],
    ogg: ["mp3", "wav"],
  };
  for (const cand of preferred[lower] ?? []) {
    if (supported.includes(cand)) return cand;
  }
  return supported.find((t) => t !== lower) ?? supported[0];
}

export default function App() {
  const [activeTab, setActiveTab] = useState<NavTab>("all");
  const [engines, setEngines] = useState<EngineStatus | null>(null);
  const [settings, setSettings] = useState<AppSettings>({
    outputDir: "",
    conflictPolicy: "auto_rename",
    maxConcurrency: 2,
    customFfmpegPath: null,
    customSofficePath: null,
    customPdfiumPath: null,
    theme: "system",
  });
  const [queue, setQueue] = useState<QueueSnapshot>({
    paused: false,
    maxConcurrency: 2,
    runningCount: 0,
    tasks: [],
  });
  const [staged, setStaged] = useState<StagedFile[]>([]);
  const [options, setOptions] = useState<ConversionOptions>(DEFAULT_OPTIONS);
  const [dragging, setDragging] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);

  // 初始化数据与事件监听
  useEffect(() => {
    let unlistenQueue: (() => void) | null = null;
    let unlistenDrop: (() => void) | null = null;

    (async () => {
      try {
        const [eng, cfg, snap] = await Promise.all([
          api.getEngineStatus(),
          api.getSettings(),
          api.getQueueSnapshot(),
        ]);
        setEngines(eng);
        setSettings(cfg);
        setQueue(snap);
        unlistenQueue = await api.onQueueUpdated((nextSnap) => setQueue(nextSnap));
      } catch (e) {
        console.error("初始化失败", e);
      }

      try {
        unlistenDrop = await getCurrentWebview().onDragDropEvent((event) => {
          if (event.payload.type === "over" || event.payload.type === "enter") {
            setDragging(true);
          } else if (event.payload.type === "leave") {
            setDragging(false);
          } else if (event.payload.type === "drop") {
            setDragging(false);
            if (event.payload.paths.length > 0) {
              handleImportPaths(event.payload.paths);
            }
          }
        });
      } catch {
        // 非 Tauri 环境忽略
      }
    })();

    return () => {
      unlistenQueue?.();
      unlistenDrop?.();
    };
  }, []);

  // 应用深浅色主题
  useEffect(() => {
    const root = document.documentElement;
    const apply = () => {
      const dark =
        settings.theme === "dark" ||
        (settings.theme === "system" &&
          window.matchMedia("(prefers-color-scheme: dark)").matches);
      root.classList.toggle("dark", dark);
    };
    apply();
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    mq.addEventListener("change", apply);
    return () => mq.removeEventListener("change", apply);
  }, [settings.theme]);

  const showToast = useCallback((msg: string) => {
    setNotice(msg);
    setTimeout(() => setNotice((prev) => (prev === msg ? null : prev)), 3500);
  }, []);

  const handleImportPaths = useCallback(
    async (paths: string[]) => {
      if (paths.length === 0) return;
      try {
        const scanned = await api.scanFiles(paths);
        if (scanned.length === 0) {
          showToast("未识别到可处理的文件");
          return;
        }
        setStaged((prev) => {
          const existing = new Set(prev.map((f) => f.path));
          const additions: StagedFile[] = [];
          for (const f of scanned) {
            if (existing.has(f.path)) continue;
            additions.push({
              ...f,
              targetFormat: pickDefaultTarget(f.ext, f.supportedTargets),
            });
          }
          return [...prev, ...additions];
        });
      } catch (e) {
        showToast(`扫描文件失败: ${String(e)}`);
      }
    },
    [showToast]
  );

  const visibleStaged = useMemo(() => {
    if (activeTab === "all" || activeTab === "settings") return staged;
    return staged.filter((f) => f.category === activeTab);
  }, [staged, activeTab]);

  const stagedPdfs = useMemo(
    () => staged.filter((f) => f.ext.toLowerCase() === "pdf"),
    [staged]
  );

  const handleApplyPreset = (preset: ConversionPreset) => {
    setOptions((prev) => ({ ...prev, ...preset.options }));
    setStaged((prev) =>
      prev.map((f) => {
        if (f.category === preset.category && f.supportedTargets.includes(preset.targetFormat)) {
          return { ...f, targetFormat: preset.targetFormat };
        }
        return f;
      })
    );
    showToast(`已应用预设：${preset.name}`);
  };

  const handleStartBatch = async () => {
    const runnable = visibleStaged.filter(
      (f) => f.targetFormat && f.supportedTargets.includes(f.targetFormat)
    );
    if (runnable.length === 0) {
      showToast("当前没有可转换的有效文件（请检查目标格式或引擎状态）");
      return;
    }
    if (!settings.outputDir.trim()) {
      showToast("请先指定输出目录");
      return;
    }

    const reqs: AddTaskRequest[] = runnable.map((f) => ({
      inputPath: f.path,
      targetFormat: f.targetFormat,
      outputDir: settings.outputDir,
      conflictPolicy: settings.conflictPolicy,
      options,
    }));

    try {
      await api.addTasks(reqs);
      const startedSet = new Set(runnable.map((r) => r.path));
      setStaged((prev) => prev.filter((f) => !startedSet.has(f.path)));
      showToast(`已提交 ${reqs.length} 个转换任务到队列`);
    } catch (e) {
      showToast(`提交任务失败: ${String(e)}`);
    }
  };

  const handleMergePdfs = async () => {
    if (stagedPdfs.length < 2) {
      showToast("合并 PDF 至少需要在列表中准备 2 个 PDF 文件");
      return;
    }
    const [first, ...rest] = stagedPdfs;
    const req: AddTaskRequest = {
      inputPath: first.path,
      targetFormat: "pdf_merge",
      outputDir: settings.outputDir,
      conflictPolicy: settings.conflictPolicy,
      options: {
        ...options,
        pdfMergeInputs: rest.map((r) => r.path),
      },
    };
    try {
      await api.addTasks([req]);
      const mergedSet = new Set(stagedPdfs.map((p) => p.path));
      setStaged((prev) => prev.filter((f) => !mergedSet.has(f.path)));
      showToast(`已提交 PDF 合并任务（共 ${stagedPdfs.length} 个文件）`);
    } catch (e) {
      showToast(`提交合并任务失败: ${String(e)}`);
    }
  };

  const handleSaveSettings = async (next: AppSettings) => {
    setSettings(next);
    try {
      const updatedEngines = await api.updateSettings(next);
      setEngines(updatedEngines);
    } catch (e) {
      showToast(`保存设置失败: ${String(e)}`);
    }
  };

  const cycleTheme = () => {
    const nextTheme =
      settings.theme === "light" ? "dark" : settings.theme === "dark" ? "system" : "light";
    handleSaveSettings({ ...settings, theme: nextTheme });
  };

  const navItems: { id: NavTab; label: string; icon: React.ReactNode; count?: number }[] = [
    { id: "all", label: "全部转换", icon: <Layers className="w-4 h-4" />, count: staged.length },
    {
      id: "image",
      label: "图片转换",
      icon: <FileImage className="w-4 h-4" />,
      count: staged.filter((f) => f.category === "image").length,
    },
    {
      id: "document",
      label: "文档 / PDF",
      icon: <FileText className="w-4 h-4" />,
      count: staged.filter((f) => f.category === "document").length,
    },
    {
      id: "video",
      label: "视频转码",
      icon: <FileVideo className="w-4 h-4" />,
      count: staged.filter((f) => f.category === "video").length,
    },
    {
      id: "audio",
      label: "音频处理",
      icon: <FileAudio className="w-4 h-4" />,
      count: staged.filter((f) => f.category === "audio").length,
    },
    { id: "settings", label: "引擎与设置", icon: <Settings className="w-4 h-4" /> },
  ];

  return (
    <div className="h-screen flex bg-slate-50 dark:bg-slate-950 text-slate-900 dark:text-slate-100 select-none overflow-hidden">
      {/* 拖拽全局高亮遮罩 */}
      {dragging && (
        <div className="fixed inset-0 z-50 bg-blue-600/15 backdrop-blur-[2px] border-4 border-dashed border-blue-500 flex items-center justify-center pointer-events-none">
          <div className="bg-white dark:bg-slate-900 px-8 py-6 rounded-2xl shadow-2xl text-center">
            <UploadCloud className="w-12 h-12 text-blue-600 mx-auto mb-2" />
            <p className="text-base font-semibold">松开鼠标即可导入文件或文件夹</p>
            <p className="text-xs text-slate-500 mt-1">自动识别格式，纯本地处理，原文件绝对保留</p>
          </div>
        </div>
      )}

      {/* 左侧导航栏 */}
      <aside className="w-56 shrink-0 border-r border-slate-200/80 dark:border-slate-800/90 bg-white dark:bg-slate-900/90 flex flex-col">
        <div className="px-4 py-4 flex items-center gap-2.5 border-b border-slate-100 dark:border-slate-800/80">
          <div className="w-8 h-8 rounded-xl bg-gradient-to-br from-blue-600 to-cyan-500 flex items-center justify-center text-white font-bold text-sm shadow-sm">
            FF
          </div>
          <div>
            <div className="text-sm font-bold tracking-tight">FormatFlow</div>
            <div className="text-[10px] text-slate-400">纯本地批量格式转换</div>
          </div>
        </div>

        <nav className="flex-1 p-2.5 space-y-1">
          {navItems.map((item) => {
            const active = activeTab === item.id;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => setActiveTab(item.id)}
                className={`w-full flex items-center justify-between px-3 py-2 rounded-xl text-xs font-medium transition-colors cursor-pointer ${
                  active
                    ? "bg-blue-50 text-blue-700 dark:bg-blue-950/60 dark:text-blue-300"
                    : "text-slate-600 dark:text-slate-400 hover:bg-slate-100 dark:hover:bg-slate-800/70"
                }`}
              >
                <span className="flex items-center gap-2.5">
                  {item.icon}
                  {item.label}
                </span>
                {typeof item.count === "number" && item.count > 0 && (
                  <span className="px-1.5 py-0.5 text-[10px] rounded-full bg-blue-100 dark:bg-blue-900/60 text-blue-700 dark:text-blue-300">
                    {item.count}
                  </span>
                )}
              </button>
            );
          })}
        </nav>

        {/* 底部引擎精简状态与主题切换 */}
        <div className="p-3 border-t border-slate-100 dark:border-slate-800/80 space-y-2.5">
          {engines && (
            <div className="grid grid-cols-2 gap-1.5 text-[10px]">
              {[
                { label: "图片", ok: engines.imageNative.available },
                { label: "FFmpeg", ok: engines.ffmpeg.available },
                { label: "Office", ok: engines.officeConverter.available },
                { label: "PDF渲染", ok: engines.pdfRender.available },
              ].map((e) => (
                <div
                  key={e.label}
                  className="flex items-center gap-1.5 px-2 py-1 rounded-lg bg-slate-50 dark:bg-slate-800/60 text-slate-600 dark:text-slate-300"
                >
                  <span
                    className={`w-1.5 h-1.5 rounded-full ${
                      e.ok ? "bg-emerald-500" : "bg-rose-500"
                    }`}
                  />
                  <span>{e.label}</span>
                </div>
              ))}
            </div>
          )}

          <button
            type="button"
            onClick={cycleTheme}
            className="w-full flex items-center justify-center gap-1.5 px-3 py-1.5 rounded-xl border border-slate-200 dark:border-slate-700/80 text-xs text-slate-600 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-slate-800 cursor-pointer"
          >
            {settings.theme === "dark" ? (
              <>
                <Moon className="w-3.5 h-3.5" /> 深色模式
              </>
            ) : settings.theme === "light" ? (
              <>
                <Sun className="w-3.5 h-3.5" /> 浅色模式
              </>
            ) : (
              <>
                <Sun className="w-3.5 h-3.5" /> 跟随系统
              </>
            )}
          </button>
        </div>
      </aside>

      {/* 右侧主内容区 */}
      <main className="flex-1 flex flex-col min-w-0 overflow-hidden">
        {/* 顶栏输出目录 & 状态通知 */}
        <header className="px-6 py-3 border-b border-slate-200/80 dark:border-slate-800/90 bg-white/80 dark:bg-slate-900/60 backdrop-blur-sm flex items-center justify-between gap-4 shrink-0">
          <div className="flex items-center gap-2 min-w-0 flex-1">
            <span className="text-xs text-slate-500 dark:text-slate-400 shrink-0">输出目录:</span>
            <span
              title={settings.outputDir}
              className="text-xs font-mono px-2.5 py-1 rounded-lg bg-slate-100 dark:bg-slate-800 text-slate-700 dark:text-slate-200 truncate max-w-md"
            >
              {settings.outputDir || "未设置"}
            </span>
            <button
              type="button"
              onClick={async () => {
                const dir = await api.pickFolder("选择输出目录");
                if (dir) handleSaveSettings({ ...settings, outputDir: dir });
              }}
              className="px-2.5 py-1 rounded-lg text-xs border border-slate-200 dark:border-slate-700 hover:bg-slate-100 dark:hover:bg-slate-800 text-slate-700 dark:text-slate-200 shrink-0 cursor-pointer"
            >
              更改
            </button>
            {settings.outputDir && (
              <button
                type="button"
                onClick={() => api.openPathInExplorer(settings.outputDir).catch(() => {})}
                title="打开输出目录"
                className="p-1.5 rounded-lg text-slate-500 hover:text-blue-600 hover:bg-blue-50 dark:hover:bg-blue-950/50 cursor-pointer"
              >
                <FolderOpen className="w-4 h-4" />
              </button>
            )}
          </div>

          <div className="flex items-center gap-2 shrink-0 text-[11px] text-slate-500 dark:text-slate-400">
            <span className="px-2 py-1 rounded-lg bg-slate-100 dark:bg-slate-800">
              重名：{settings.conflictPolicy === "auto_rename" ? "自动重命名" : "跳过"}
            </span>
            <span className="px-2 py-1 rounded-lg bg-slate-100 dark:bg-slate-800">
              并发上限：{settings.maxConcurrency}
            </span>
          </div>
        </header>

        {notice && (
          <div className="mx-6 mt-3 px-3.5 py-2 rounded-xl bg-blue-600 text-white text-xs font-medium shadow-sm flex items-center justify-between">
            <span>{notice}</span>
            <button type="button" onClick={() => setNotice(null)} className="cursor-pointer">
              <X className="w-3.5 h-3.5" />
            </button>
          </div>
        )}

        <div className="flex-1 overflow-y-auto p-6 space-y-5">
          {activeTab === "settings" ? (
            <SettingsPanel
              settings={settings}
              engines={engines}
              onSaveSettings={handleSaveSettings}
              onRefreshEngines={async () => {
                const eng = await api.refreshEngines();
                setEngines(eng);
                showToast("已完成本地引擎重新探测");
              }}
            />
          ) : (
            <>
              {/* 拖拽与导入区 */}
              <div className="rounded-2xl border-2 border-dashed border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900/50 p-5 flex flex-wrap items-center justify-between gap-4">
                <div className="flex items-center gap-3.5">
                  <div className="w-11 h-11 rounded-2xl bg-blue-50 dark:bg-blue-950/60 flex items-center justify-center text-blue-600 dark:text-blue-400">
                    <UploadCloud className="w-6 h-6" />
                  </div>
                  <div>
                    <p className="text-sm font-semibold text-slate-800 dark:text-slate-100">
                      拖拽文件或文件夹到窗口任意位置
                    </p>
                    <p className="text-xs text-slate-500 dark:text-slate-400 mt-0.5">
                      支持图片 (PNG/JPEG/WebP/BMP/TIFF/ICO)、文档 (Word/PPT/Excel/PDF)、视频 (MP4/MKV/MOV/WebM)、音频 (MP3/WAV/FLAC/AAC/OGG)
                    </p>
                  </div>
                </div>
                <div className="flex items-center gap-2">
                  <button
                    type="button"
                    onClick={async () => {
                      const files = await api.pickFiles();
                      handleImportPaths(files);
                    }}
                    className="inline-flex items-center gap-1.5 px-3.5 py-2 rounded-xl text-xs font-medium bg-blue-600 hover:bg-blue-700 text-white shadow-xs transition-colors cursor-pointer"
                  >
                    <Plus className="w-4 h-4" /> 添加文件
                  </button>
                  <button
                    type="button"
                    onClick={async () => {
                      const dir = await api.pickFolder("选择要导入的文件夹");
                      if (dir) handleImportPaths([dir]);
                    }}
                    className="inline-flex items-center gap-1.5 px-3.5 py-2 rounded-xl text-xs font-medium border border-slate-200 dark:border-slate-700 hover:bg-slate-100 dark:hover:bg-slate-800 text-slate-700 dark:text-slate-200 transition-colors cursor-pointer"
                  >
                    <FolderInput className="w-4 h-4" /> 导入文件夹
                  </button>
                </div>
              </div>

              {/* 待转换列表 */}
              {visibleStaged.length > 0 && (
                <div className="rounded-2xl border border-slate-200/80 dark:border-slate-800 bg-white dark:bg-slate-900/70 overflow-hidden shadow-xs">
                  <div className="px-4 py-3 border-b border-slate-100 dark:border-slate-800 flex flex-wrap items-center justify-between gap-2">
                    <span className="text-xs font-semibold text-slate-700 dark:text-slate-200">
                      待转换文件（{visibleStaged.length} 项）
                    </span>
                    <div className="flex items-center gap-2">
                      {stagedPdfs.length >= 2 && (
                        <button
                          type="button"
                          onClick={handleMergePdfs}
                          className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl text-xs font-medium bg-indigo-600 hover:bg-indigo-700 text-white cursor-pointer"
                        >
                          <Merge className="w-3.5 h-3.5" /> 合并全部 PDF ({stagedPdfs.length})
                        </button>
                      )}
                      <button
                        type="button"
                        onClick={() => setStaged([])}
                        className="inline-flex items-center gap-1 px-2.5 py-1.5 rounded-xl text-xs text-slate-500 hover:text-rose-600 hover:bg-rose-50 dark:hover:bg-rose-950/40 cursor-pointer"
                      >
                        <Trash2 className="w-3.5 h-3.5" /> 清空列表
                      </button>
                      <button
                        type="button"
                        onClick={handleStartBatch}
                        className="inline-flex items-center gap-1.5 px-4 py-1.5 rounded-xl text-xs font-semibold bg-gradient-to-r from-blue-600 to-cyan-500 hover:from-blue-700 hover:to-cyan-600 text-white shadow-xs cursor-pointer"
                      >
                        <Play className="w-3.5 h-3.5" /> 开始批量转换
                      </button>
                    </div>
                  </div>

                  <div className="divide-y divide-slate-100 dark:divide-slate-800/80 max-h-56 overflow-y-auto">
                    {visibleStaged.map((file) => (
                      <div
                        key={file.path}
                        className="px-4 py-2.5 flex items-center justify-between gap-3 text-xs"
                      >
                        <div className="min-w-0 flex-1">
                          <div className="flex items-center gap-2">
                            <span className="font-medium text-slate-800 dark:text-slate-100 truncate">
                              {file.name}
                            </span>
                            <span className="px-1.5 py-0.5 text-[10px] rounded bg-slate-100 dark:bg-slate-800 text-slate-500 shrink-0">
                              {categoryLabel(file.category)} · {file.ext.toUpperCase()} ·{" "}
                              {formatBytes(file.size)}
                            </span>
                          </div>
                        </div>

                        <div className="flex items-center gap-2 shrink-0">
                          {file.supportedTargets.length > 0 ? (
                            <select
                              value={file.targetFormat}
                              onChange={(e) => {
                                const val = e.target.value;
                                setStaged((prev) =>
                                  prev.map((item) =>
                                    item.path === file.path
                                      ? { ...item, targetFormat: val }
                                      : item
                                  )
                                );
                              }}
                              className="rounded-lg border border-slate-200 dark:border-slate-700 bg-slate-50 dark:bg-slate-800 px-2.5 py-1 text-xs text-slate-700 dark:text-slate-200"
                            >
                              {file.supportedTargets.map((t) => (
                                <option key={t} value={t}>
                                  {TARGET_LABELS[t] ?? t.toUpperCase()}
                                </option>
                              ))}
                            </select>
                          ) : (
                            <span className="text-[11px] text-rose-500">
                              当前无可用引擎或不支持该格式
                            </span>
                          )}
                          <button
                            type="button"
                            onClick={() =>
                              setStaged((prev) => prev.filter((item) => item.path !== file.path))
                            }
                            className="p-1 rounded-lg text-slate-400 hover:text-rose-500 hover:bg-slate-100 dark:hover:bg-slate-800 cursor-pointer"
                          >
                            <X className="w-3.5 h-3.5" />
                          </button>
                        </div>
                      </div>
                    ))}
                  </div>
                </div>
              )}

              {/* 参数与预设配置 */}
              <OptionsPanel
                activeCategory={activeTab}
                options={options}
                onChange={(patch) => setOptions((prev) => ({ ...prev, ...patch }))}
                presets={BUILTIN_PRESETS}
                onApplyPreset={handleApplyPreset}
              />

              {/* 实时批量任务队列 */}
              <QueueList
                queue={queue}
                onPause={() => api.pauseQueue()}
                onResume={() => api.resumeQueue()}
                onCancelAll={() => api.cancelAllTasks()}
                onRetryAllFailed={() => api.retryAllFailed()}
                onClearFinished={() => api.clearFinishedTasks()}
                onCancelTask={(id) => api.cancelTask(id)}
                onRetryTask={(id) => api.retryTask(id)}
                onRemoveTask={(id) => api.removeTask(id)}
                onOpenOutput={(p) => api.openPathInExplorer(p).catch(() => {})}
              />
            </>
          )}
        </div>
      </main>
    </div>
  );
}
