import React from "react";
import {
  CheckCircle2,
  FolderOpen,
  Pause,
  Play,
  RotateCcw,
  SkipForward,
  Square,
  Trash2,
  X,
  XCircle,
  Loader2,
  Clock,
} from "lucide-react";
import {
  categoryLabel,
  formatBytes,
  TARGET_LABELS,
  type ConversionTask,
  type QueueSnapshot,
} from "../types";

interface Props {
  queue: QueueSnapshot;
  onPause: () => void;
  onResume: () => void;
  onCancelAll: () => void;
  onRetryAllFailed: () => void;
  onClearFinished: () => void;
  onCancelTask: (id: string) => void;
  onRetryTask: (id: string) => void;
  onRemoveTask: (id: string) => void;
  onOpenOutput: (path: string) => void;
}

function StatusBadge({ status }: { status: ConversionTask["status"] }) {
  switch (status) {
    case "running":
      return (
        <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[11px] font-medium bg-blue-100 text-blue-700 dark:bg-blue-950/70 dark:text-blue-300">
          <Loader2 className="w-3 h-3 animate-spin" /> 转换中
        </span>
      );
    case "completed":
      return (
        <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[11px] font-medium bg-emerald-100 text-emerald-700 dark:bg-emerald-950/70 dark:text-emerald-300">
          <CheckCircle2 className="w-3 h-3" /> 已完成
        </span>
      );
    case "failed":
      return (
        <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[11px] font-medium bg-rose-100 text-rose-700 dark:bg-rose-950/70 dark:text-rose-300">
          <XCircle className="w-3 h-3" /> 失败
        </span>
      );
    case "cancelled":
      return (
        <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[11px] font-medium bg-slate-200 text-slate-600 dark:bg-slate-800 dark:text-slate-400">
          <Square className="w-3 h-3" /> 已取消
        </span>
      );
    case "paused":
      return (
        <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[11px] font-medium bg-amber-100 text-amber-700 dark:bg-amber-950/70 dark:text-amber-300">
          <Pause className="w-3 h-3" /> 已暂停
        </span>
      );
    case "skipped":
      return (
        <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[11px] font-medium bg-slate-100 text-slate-600 dark:bg-slate-800 dark:text-slate-300">
          <SkipForward className="w-3 h-3" /> 已跳过
        </span>
      );
    default:
      return (
        <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[11px] font-medium bg-slate-100 text-slate-600 dark:bg-slate-800 dark:text-slate-300">
          <Clock className="w-3 h-3" /> 排队中
        </span>
      );
  }
}

export const QueueList: React.FC<Props> = ({
  queue,
  onPause,
  onResume,
  onCancelAll,
  onRetryAllFailed,
  onClearFinished,
  onCancelTask,
  onRetryTask,
  onRemoveTask,
  onOpenOutput,
}) => {
  const hasFailed = queue.tasks.some((t) => t.status === "failed" || t.status === "cancelled");
  const hasActive = queue.tasks.some(
    (t) => t.status === "running" || t.status === "pending" || t.status === "paused"
  );
  const completedCount = queue.tasks.filter(
    (t) => t.status === "completed" || t.status === "skipped"
  ).length;

  return (
    <div className="rounded-2xl border border-slate-200/80 dark:border-slate-800 bg-white dark:bg-slate-900/70 overflow-hidden shadow-xs">
      <div className="px-4 py-3 border-b border-slate-100 dark:border-slate-800 flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-3">
          <h3 className="text-sm font-semibold text-slate-800 dark:text-slate-100">
            任务队列
          </h3>
          <span className="text-xs text-slate-500 dark:text-slate-400">
            共 {queue.tasks.length} 项 · 完成 {completedCount} · 运行中 {queue.runningCount}/
            {queue.maxConcurrency}
          </span>
        </div>

        <div className="flex items-center gap-1.5">
          {queue.paused ? (
            <button
              type="button"
              onClick={onResume}
              className="inline-flex items-center gap-1 px-2.5 py-1.5 rounded-lg text-xs font-medium bg-blue-600 hover:bg-blue-700 text-white transition-colors cursor-pointer"
            >
              <Play className="w-3.5 h-3.5" /> 恢复队列
            </button>
          ) : (
            <button
              type="button"
              disabled={!hasActive}
              onClick={onPause}
              className="inline-flex items-center gap-1 px-2.5 py-1.5 rounded-lg text-xs font-medium border border-slate-200 dark:border-slate-700 text-slate-700 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-800 disabled:opacity-40 cursor-pointer"
            >
              <Pause className="w-3.5 h-3.5" /> 暂停队列
            </button>
          )}

          {hasActive && (
            <button
              type="button"
              onClick={onCancelAll}
              className="inline-flex items-center gap-1 px-2.5 py-1.5 rounded-lg text-xs font-medium border border-rose-200 dark:border-rose-900/70 text-rose-600 dark:text-rose-400 hover:bg-rose-50 dark:hover:bg-rose-950/40 cursor-pointer"
            >
              <Square className="w-3.5 h-3.5" /> 全部取消
            </button>
          )}

          {hasFailed && (
            <button
              type="button"
              onClick={onRetryAllFailed}
              className="inline-flex items-center gap-1 px-2.5 py-1.5 rounded-lg text-xs font-medium border border-amber-200 dark:border-amber-900/70 text-amber-700 dark:text-amber-300 hover:bg-amber-50 dark:hover:bg-amber-950/40 cursor-pointer"
            >
              <RotateCcw className="w-3.5 h-3.5" /> 重试失败
            </button>
          )}

          {queue.tasks.length > 0 && (
            <button
              type="button"
              onClick={onClearFinished}
              className="inline-flex items-center gap-1 px-2.5 py-1.5 rounded-lg text-xs font-medium text-slate-500 hover:text-slate-800 dark:text-slate-400 dark:hover:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-800 cursor-pointer"
            >
              <Trash2 className="w-3.5 h-3.5" /> 清理已完成
            </button>
          )}
        </div>
      </div>

      {queue.tasks.length === 0 ? (
        <div className="py-10 text-center text-xs text-slate-400 dark:text-slate-500">
          暂无转换任务。拖入或选择文件并点击「开始批量转换」即可启动本地队列。
        </div>
      ) : (
        <div className="divide-y divide-slate-100 dark:divide-slate-800/80 max-h-[340px] overflow-y-auto">
          {[...queue.tasks].reverse().map((task) => (
            <div
              key={task.id}
              className="px-4 py-3 flex flex-col gap-1.5 hover:bg-slate-50/70 dark:hover:bg-slate-800/30 transition-colors"
            >
              <div className="flex items-center justify-between gap-3">
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-2">
                    <span className="text-xs font-medium text-slate-800 dark:text-slate-100 truncate">
                      {task.inputName}
                    </span>
                    <span className="text-[11px] px-1.5 py-0.5 rounded bg-slate-100 dark:bg-slate-800 text-slate-500 dark:text-slate-400 shrink-0">
                      {categoryLabel(task.category)} · {task.sourceExt.toUpperCase()} →{" "}
                      {TARGET_LABELS[task.targetFormat] ?? task.targetFormat.toUpperCase()}
                    </span>
                    <span className="text-[11px] text-slate-400 shrink-0">
                      {formatBytes(task.inputSize)}
                    </span>
                  </div>
                  <div className="text-[11px] text-slate-500 dark:text-slate-400 mt-0.5 truncate">
                    {task.error ? (
                      <span className="text-rose-600 dark:text-rose-400">{task.error}</span>
                    ) : (
                      <span>
                        {task.message}
                        {task.durationMs != null && ` · 耗时 ${(task.durationMs / 1000).toFixed(2)}s`}
                      </span>
                    )}
                  </div>
                </div>

                <div className="flex items-center gap-1.5 shrink-0">
                  <StatusBadge status={task.status} />

                  {(task.status === "completed" || task.status === "skipped") &&
                    task.outputPaths.length > 0 && (
                      <button
                        type="button"
                        onClick={() => onOpenOutput(task.outputPaths[0])}
                        title="在资源管理器中定位输出文件"
                        className="p-1.5 rounded-lg text-slate-500 hover:text-blue-600 hover:bg-blue-50 dark:hover:bg-blue-950/50 cursor-pointer"
                      >
                        <FolderOpen className="w-3.5 h-3.5" />
                      </button>
                    )}

                  {(task.status === "running" ||
                    task.status === "pending" ||
                    task.status === "paused") && (
                    <button
                      type="button"
                      onClick={() => onCancelTask(task.id)}
                      title="取消任务"
                      className="p-1.5 rounded-lg text-slate-500 hover:text-rose-600 hover:bg-rose-50 dark:hover:bg-rose-950/50 cursor-pointer"
                    >
                      <Square className="w-3.5 h-3.5" />
                    </button>
                  )}

                  {(task.status === "failed" || task.status === "cancelled") && (
                    <button
                      type="button"
                      onClick={() => onRetryTask(task.id)}
                      title="重试任务"
                      className="p-1.5 rounded-lg text-slate-500 hover:text-amber-600 hover:bg-amber-50 dark:hover:bg-amber-950/50 cursor-pointer"
                    >
                      <RotateCcw className="w-3.5 h-3.5" />
                    </button>
                  )}

                  <button
                    type="button"
                    onClick={() => onRemoveTask(task.id)}
                    title="移除记录"
                    className="p-1.5 rounded-lg text-slate-400 hover:text-slate-700 dark:hover:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-800 cursor-pointer"
                  >
                    <X className="w-3.5 h-3.5" />
                  </button>
                </div>
              </div>

              {(task.status === "running" || task.status === "pending") && (
                <div className="h-1.5 w-full rounded-full bg-slate-100 dark:bg-slate-800 overflow-hidden">
                  <div
                    className="h-full rounded-full bg-gradient-to-r from-blue-500 to-cyan-400 transition-all duration-200"
                    style={{ width: `${Math.max(2, Math.min(100, task.progress))}%` }}
                  />
                </div>
              )}
            </div>
          ))}
        </div>
      )}
    </div>
  );
};
