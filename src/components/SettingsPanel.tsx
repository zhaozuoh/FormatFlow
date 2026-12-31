import React from "react";
import {
  CheckCircle2,
  FolderOpen,
  RefreshCw,
  ShieldCheck,
  XCircle,
} from "lucide-react";
import { api } from "../lib/tauri";
import type { AppSettings, EngineCapability, EngineStatus } from "../types";

interface Props {
  settings: AppSettings;
  engines: EngineStatus | null;
  onSaveSettings: (next: AppSettings) => void;
  onRefreshEngines: () => void;
}

function EngineCard({ title, cap }: { title: string; cap: EngineCapability }) {
  return (
    <div className="p-3.5 rounded-xl border border-slate-200/80 dark:border-slate-800 bg-slate-50/70 dark:bg-slate-800/40 flex items-start justify-between gap-3">
      <div className="min-w-0">
        <div className="flex items-center gap-2">
          <span className="text-xs font-semibold text-slate-800 dark:text-slate-100">{title}</span>
          {cap.available ? (
            <span className="inline-flex items-center gap-1 text-[11px] px-1.5 py-0.5 rounded-full bg-emerald-100 text-emerald-700 dark:bg-emerald-950/70 dark:text-emerald-300">
              <CheckCircle2 className="w-3 h-3" /> 就绪
            </span>
          ) : (
            <span className="inline-flex items-center gap-1 text-[11px] px-1.5 py-0.5 rounded-full bg-rose-100 text-rose-700 dark:bg-rose-950/70 dark:text-rose-300">
              <XCircle className="w-3 h-3" /> 未就绪
            </span>
          )}
        </div>
        <p className="text-[11px] text-slate-500 dark:text-slate-400 mt-1">{cap.note}</p>
        {cap.version && (
          <p className="text-[11px] text-slate-400 dark:text-slate-500 mt-0.5 truncate">
            版本：{cap.version}
          </p>
        )}
        {cap.path && (
          <p className="text-[11px] font-mono text-slate-400 dark:text-slate-500 mt-0.5 truncate">
            路径：{cap.path}
          </p>
        )}
      </div>
    </div>
  );
}

export const SettingsPanel: React.FC<Props> = ({
  settings,
  engines,
  onSaveSettings,
  onRefreshEngines,
}) => {
  const update = (patch: Partial<AppSettings>) => {
    onSaveSettings({ ...settings, ...patch });
  };

  return (
    <div className="space-y-5">
      {/* 本地隐私与安全声明 */}
      <div className="p-4 rounded-2xl border border-emerald-200/80 dark:border-emerald-900/60 bg-emerald-50/60 dark:bg-emerald-950/20 flex items-start gap-3">
        <ShieldCheck className="w-5 h-5 text-emerald-600 dark:text-emerald-400 shrink-0 mt-0.5" />
        <div className="text-xs text-emerald-900 dark:text-emerald-200 space-y-1">
          <p className="font-semibold">100% 本地离线转换 · 原文件零风险保护</p>
          <p className="text-emerald-700 dark:text-emerald-300/80">
            所有转换均在本机完成，绝不上传任何文件，不需要 API Key。原文件始终保留，禁止静默覆盖，应用退出时自动清理全部临时转换进程。
          </p>
        </div>
      </div>

      {/* 基础与并发设置 */}
      <div className="p-5 rounded-2xl border border-slate-200/80 dark:border-slate-800 bg-white dark:bg-slate-900/70 space-y-4">
        <h3 className="text-sm font-semibold text-slate-800 dark:text-slate-100">输出与队列策略</h3>

        <div className="grid grid-cols-1 md:grid-cols-2 gap-4 text-xs">
          <div className="space-y-1.5">
            <label className="block font-medium text-slate-600 dark:text-slate-300">
              默认输出目录
            </label>
            <div className="flex gap-2">
              <input
                type="text"
                value={settings.outputDir}
                onChange={(e) => update({ outputDir: e.target.value })}
                className="flex-1 rounded-xl border border-slate-200 dark:border-slate-700 bg-slate-50 dark:bg-slate-800 px-3 py-2 text-slate-800 dark:text-slate-100 font-mono text-[11px]"
              />
              <button
                type="button"
                onClick={async () => {
                  const dir = await api.pickFolder("选择默认输出目录");
                  if (dir) update({ outputDir: dir });
                }}
                className="px-3 py-2 rounded-xl border border-slate-200 dark:border-slate-700 hover:bg-slate-100 dark:hover:bg-slate-800 text-slate-700 dark:text-slate-200 inline-flex items-center gap-1 cursor-pointer"
              >
                <FolderOpen className="w-3.5 h-3.5" /> 选择
              </button>
            </div>
          </div>

          <div className="space-y-1.5">
            <label className="block font-medium text-slate-600 dark:text-slate-300">
              重名文件处理（禁止静默覆盖）
            </label>
            <select
              value={settings.conflictPolicy}
              onChange={(e) =>
                update({ conflictPolicy: e.target.value as AppSettings["conflictPolicy"] })
              }
              className="w-full rounded-xl border border-slate-200 dark:border-slate-700 bg-slate-50 dark:bg-slate-800 px-3 py-2 text-slate-800 dark:text-slate-100"
            >
              <option value="auto_rename">自动重命名，例如 file (1).png（推荐）</option>
              <option value="skip">跳过已存在文件，保持已有输出不变</option>
            </select>
          </div>

          <div className="space-y-1.5">
            <label className="block font-medium text-slate-600 dark:text-slate-300">
              最大并发任务数：{settings.maxConcurrency}（低内存保护上限 4）
            </label>
            <input
              type="range"
              min={1}
              max={4}
              value={settings.maxConcurrency}
              onChange={(e) => update({ maxConcurrency: Number(e.target.value) })}
              className="w-full accent-blue-600"
            />
          </div>

          <div className="space-y-1.5">
            <label className="block font-medium text-slate-600 dark:text-slate-300">外观主题</label>
            <select
              value={settings.theme}
              onChange={(e) => update({ theme: e.target.value as AppSettings["theme"] })}
              className="w-full rounded-xl border border-slate-200 dark:border-slate-700 bg-slate-50 dark:bg-slate-800 px-3 py-2 text-slate-800 dark:text-slate-100"
            >
              <option value="system">跟随系统</option>
              <option value="light">浅色模式</option>
              <option value="dark">深色模式</option>
            </select>
          </div>
        </div>
      </div>

      {/* 引擎实时状态与自定义路径 */}
      <div className="p-5 rounded-2xl border border-slate-200/80 dark:border-slate-800 bg-white dark:bg-slate-900/70 space-y-4">
        <div className="flex items-center justify-between">
          <div>
            <h3 className="text-sm font-semibold text-slate-800 dark:text-slate-100">
              本地转换引擎状态（真实探测）
            </h3>
            <p className="text-[11px] text-slate-500 dark:text-slate-400">
              优先复用本机已安装工具；未就绪引擎对应的格式会自动禁用，不伪造转换能力。
            </p>
          </div>
          <button
            type="button"
            onClick={onRefreshEngines}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl text-xs font-medium border border-slate-200 dark:border-slate-700 hover:bg-slate-100 dark:hover:bg-slate-800 text-slate-700 dark:text-slate-200 cursor-pointer"
          >
            <RefreshCw className="w-3.5 h-3.5" /> 重新探测
          </button>
        </div>

        {engines && (
          <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
            <EngineCard title="图像处理引擎" cap={engines.imageNative} />
            <EngineCard title="FFmpeg 音视频引擎" cap={engines.ffmpeg} />
            <EngineCard title="Office 文档转 PDF 引擎" cap={engines.officeConverter} />
            <EngineCard title="PDF 合并与拆分引擎" cap={engines.pdfOps} />
            <EngineCard title="PDF 页面渲染引擎" cap={engines.pdfRender} />
            <EngineCard title="FFprobe 媒体探测" cap={engines.ffprobe} />
          </div>
        )}

        <div className="pt-3 border-t border-slate-100 dark:border-slate-800 grid grid-cols-1 md:grid-cols-3 gap-3 text-xs">
          <div className="space-y-1">
            <label className="text-slate-500 dark:text-slate-400">自定义 ffmpeg.exe（可选）</label>
            <div className="flex gap-1.5">
              <input
                type="text"
                placeholder="留空自动探测"
                value={settings.customFfmpegPath ?? ""}
                onChange={(e) => update({ customFfmpegPath: e.target.value || null })}
                className="flex-1 min-w-0 rounded-lg border border-slate-200 dark:border-slate-700 bg-slate-50 dark:bg-slate-800 px-2.5 py-1.5 font-mono text-[11px]"
              />
              <button
                type="button"
                onClick={async () => {
                  const p = await api.pickExecutable("选择 ffmpeg.exe", "exe");
                  if (p) update({ customFfmpegPath: p });
                }}
                className="px-2 py-1.5 rounded-lg border border-slate-200 dark:border-slate-700 hover:bg-slate-100 dark:hover:bg-slate-800 cursor-pointer"
              >
                浏览
              </button>
            </div>
          </div>

          <div className="space-y-1">
            <label className="text-slate-500 dark:text-slate-400">自定义 soffice.exe（可选）</label>
            <div className="flex gap-1.5">
              <input
                type="text"
                placeholder="留空自动探测"
                value={settings.customSofficePath ?? ""}
                onChange={(e) => update({ customSofficePath: e.target.value || null })}
                className="flex-1 min-w-0 rounded-lg border border-slate-200 dark:border-slate-700 bg-slate-50 dark:bg-slate-800 px-2.5 py-1.5 font-mono text-[11px]"
              />
              <button
                type="button"
                onClick={async () => {
                  const p = await api.pickExecutable("选择 soffice.exe", "exe");
                  if (p) update({ customSofficePath: p });
                }}
                className="px-2 py-1.5 rounded-lg border border-slate-200 dark:border-slate-700 hover:bg-slate-100 dark:hover:bg-slate-800 cursor-pointer"
              >
                浏览
              </button>
            </div>
          </div>

          <div className="space-y-1">
            <label className="text-slate-500 dark:text-slate-400">自定义 pdfium.dll（可选）</label>
            <div className="flex gap-1.5">
              <input
                type="text"
                placeholder="留空自动探测"
                value={settings.customPdfiumPath ?? ""}
                onChange={(e) => update({ customPdfiumPath: e.target.value || null })}
                className="flex-1 min-w-0 rounded-lg border border-slate-200 dark:border-slate-700 bg-slate-50 dark:bg-slate-800 px-2.5 py-1.5 font-mono text-[11px]"
              />
              <button
                type="button"
                onClick={async () => {
                  const p = await api.pickExecutable("选择 pdfium.dll", "dll");
                  if (p) update({ customPdfiumPath: p });
                }}
                className="px-2 py-1.5 rounded-lg border border-slate-200 dark:border-slate-700 hover:bg-slate-100 dark:hover:bg-slate-800 cursor-pointer"
              >
                浏览
              </button>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
};
