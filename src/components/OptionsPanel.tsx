import React from "react";
import { Sliders, Sparkles } from "lucide-react";
import type { ConversionOptions, ConversionPreset, FileCategory } from "../types";

interface Props {
  activeCategory: FileCategory | "all";
  options: ConversionOptions;
  onChange: (patch: Partial<ConversionOptions>) => void;
  presets: ConversionPreset[];
  onApplyPreset: (preset: ConversionPreset) => void;
}

export const OptionsPanel: React.FC<Props> = ({
  activeCategory,
  options,
  onChange,
  presets,
  onApplyPreset,
}) => {
  const visiblePresets =
    activeCategory === "all"
      ? presets
      : presets.filter((p) => p.category === activeCategory);

  const showImage = activeCategory === "all" || activeCategory === "image";
  const showVideo = activeCategory === "all" || activeCategory === "video";
  const showAudio = activeCategory === "all" || activeCategory === "audio" || activeCategory === "video";
  const showDoc = activeCategory === "all" || activeCategory === "document";

  return (
    <div className="rounded-2xl border border-slate-200/80 dark:border-slate-800 bg-white dark:bg-slate-900/70 p-4 space-y-4 shadow-xs">
      {/* 快捷预设 */}
      <div>
        <div className="flex items-center gap-1.5 text-xs font-semibold text-slate-500 dark:text-slate-400 mb-2">
          <Sparkles className="w-3.5 h-3.5 text-blue-500" />
          <span>转换参数预设</span>
        </div>
        <div className="flex flex-wrap gap-1.5">
          {visiblePresets.map((preset) => (
            <button
              key={preset.id}
              type="button"
              onClick={() => onApplyPreset(preset)}
              title={preset.description}
              className="px-2.5 py-1 text-xs rounded-lg border border-slate-200 dark:border-slate-700/80 bg-slate-50 hover:bg-blue-50 hover:border-blue-300 dark:bg-slate-800/70 dark:hover:bg-blue-950/50 dark:hover:border-blue-700 text-slate-700 dark:text-slate-200 transition-colors cursor-pointer"
            >
              {preset.name}
            </button>
          ))}
        </div>
      </div>

      {/* 详细参数 */}
      <div className="border-t border-slate-100 dark:border-slate-800 pt-3">
        <div className="flex items-center gap-1.5 text-xs font-semibold text-slate-500 dark:text-slate-400 mb-3">
          <Sliders className="w-3.5 h-3.5 text-cyan-500" />
          <span>详细参数配置</span>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-3 text-xs">
          {showImage && (
            <>
              <div className="p-2.5 rounded-xl bg-slate-50 dark:bg-slate-800/50 space-y-1.5">
                <div className="flex justify-between text-slate-600 dark:text-slate-300">
                  <span>图片质量 / 压缩</span>
                  <span className="font-mono font-semibold text-blue-600 dark:text-blue-400">
                    {options.imageQuality}%
                  </span>
                </div>
                <input
                  type="range"
                  min={10}
                  max={100}
                  value={options.imageQuality}
                  onChange={(e) => onChange({ imageQuality: Number(e.target.value) })}
                  className="w-full accent-blue-600"
                />
              </div>

              <div className="p-2.5 rounded-xl bg-slate-50 dark:bg-slate-800/50 space-y-1.5">
                <label className="block text-slate-600 dark:text-slate-300">图片缩放模式</label>
                <div className="flex items-center gap-1.5">
                  <select
                    value={options.resizeMode}
                    onChange={(e) =>
                      onChange({ resizeMode: e.target.value as ConversionOptions["resizeMode"] })
                    }
                    className="flex-1 rounded-lg border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 px-2 py-1 text-slate-700 dark:text-slate-200"
                  >
                    <option value="none">保持原尺寸</option>
                    <option value="percent">按百分比缩放</option>
                    <option value="max_width">限制最大宽度</option>
                    <option value="max_height">限制最大高度</option>
                    <option value="exact">指定宽高</option>
                  </select>
                  {options.resizeMode === "percent" && (
                    <input
                      type="number"
                      min={5}
                      max={400}
                      value={options.resizePercent}
                      onChange={(e) => onChange({ resizePercent: Number(e.target.value) || 100 })}
                      className="w-16 rounded-lg border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 px-2 py-1"
                    />
                  )}
                  {(options.resizeMode === "max_width" || options.resizeMode === "exact") && (
                    <input
                      type="number"
                      min={16}
                      placeholder="宽"
                      value={options.resizeWidth ?? ""}
                      onChange={(e) => onChange({ resizeWidth: Number(e.target.value) || null })}
                      className="w-16 rounded-lg border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 px-2 py-1"
                    />
                  )}
                  {(options.resizeMode === "max_height" || options.resizeMode === "exact") && (
                    <input
                      type="number"
                      min={16}
                      placeholder="高"
                      value={options.resizeHeight ?? ""}
                      onChange={(e) => onChange({ resizeHeight: Number(e.target.value) || null })}
                      className="w-16 rounded-lg border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 px-2 py-1"
                    />
                  )}
                </div>
              </div>
            </>
          )}

          {showVideo && (
            <>
              <div className="p-2.5 rounded-xl bg-slate-50 dark:bg-slate-800/50 space-y-1.5">
                <label className="block text-slate-600 dark:text-slate-300">视频分辨率</label>
                <div className="flex items-center gap-1.5">
                  <select
                    value={options.videoResolution}
                    onChange={(e) =>
                      onChange({
                        videoResolution: e.target.value as ConversionOptions["videoResolution"],
                      })
                    }
                    className="flex-1 rounded-lg border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 px-2 py-1 text-slate-700 dark:text-slate-200"
                  >
                    <option value="original">保持原分辨率</option>
                    <option value="1080p">1080p (FHD)</option>
                    <option value="720p">720p (HD)</option>
                    <option value="480p">480p (SD)</option>
                    <option value="custom">自定义</option>
                  </select>
                  {options.videoResolution === "custom" && (
                    <>
                      <input
                        type="number"
                        placeholder="宽"
                        value={options.videoWidth ?? ""}
                        onChange={(e) => onChange({ videoWidth: Number(e.target.value) || null })}
                        className="w-14 rounded-lg border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 px-1.5 py-1"
                      />
                      <input
                        type="number"
                        placeholder="高"
                        value={options.videoHeight ?? ""}
                        onChange={(e) => onChange({ videoHeight: Number(e.target.value) || null })}
                        className="w-14 rounded-lg border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 px-1.5 py-1"
                      />
                    </>
                  )}
                </div>
              </div>

              <div className="p-2.5 rounded-xl bg-slate-50 dark:bg-slate-800/50 space-y-1.5">
                <div className="flex justify-between text-slate-600 dark:text-slate-300">
                  <span>视频压缩 CRF（越小画质越高）</span>
                  <span className="font-mono font-semibold text-blue-600 dark:text-blue-400">
                    {options.videoCrf}
                  </span>
                </div>
                <input
                  type="range"
                  min={18}
                  max={36}
                  value={options.videoCrf}
                  onChange={(e) => onChange({ videoCrf: Number(e.target.value) })}
                  className="w-full accent-blue-600"
                />
              </div>
            </>
          )}

          {showAudio && (
            <div className="p-2.5 rounded-xl bg-slate-50 dark:bg-slate-800/50 space-y-1.5">
              <label className="block text-slate-600 dark:text-slate-300">音频码率</label>
              <select
                value={options.audioBitrateKbps}
                onChange={(e) => onChange({ audioBitrateKbps: Number(e.target.value) })}
                className="w-full rounded-lg border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 px-2 py-1 text-slate-700 dark:text-slate-200"
              >
                <option value={64}>64 kbps (高压缩语音)</option>
                <option value={128}>128 kbps (标准)</option>
                <option value={192}>192 kbps (高品质)</option>
                <option value={256}>256 kbps (高保真)</option>
                <option value={320}>320 kbps (极高)</option>
              </select>
            </div>
          )}

          {showDoc && (
            <>
              <div className="p-2.5 rounded-xl bg-slate-50 dark:bg-slate-800/50 space-y-1.5">
                <label className="block text-slate-600 dark:text-slate-300">PDF 转图片设置</label>
                <div className="flex items-center gap-1.5">
                  <select
                    value={options.pdfImageFormat}
                    onChange={(e) =>
                      onChange({
                        pdfImageFormat: e.target.value as ConversionOptions["pdfImageFormat"],
                      })
                    }
                    className="rounded-lg border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 px-2 py-1 text-slate-700 dark:text-slate-200"
                  >
                    <option value="png">PNG</option>
                    <option value="jpeg">JPEG</option>
                    <option value="webp">WebP</option>
                  </select>
                  <select
                    value={options.pdfDpi}
                    onChange={(e) => onChange({ pdfDpi: Number(e.target.value) })}
                    className="flex-1 rounded-lg border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 px-2 py-1 text-slate-700 dark:text-slate-200"
                  >
                    <option value={96}>96 DPI (预览)</option>
                    <option value={150}>150 DPI (标准)</option>
                    <option value={200}>200 DPI (高清)</option>
                    <option value={300}>300 DPI (印刷级)</option>
                  </select>
                </div>
              </div>

              <div className="p-2.5 rounded-xl bg-slate-50 dark:bg-slate-800/50 space-y-1.5">
                <label className="block text-slate-600 dark:text-slate-300">
                  PDF 拆分页码（留空则逐页拆分）
                </label>
                <input
                  type="text"
                  placeholder="例如: 1-2, 3, 4-5"
                  value={options.pdfSplitRanges ?? ""}
                  onChange={(e) => onChange({ pdfSplitRanges: e.target.value })}
                  className="w-full rounded-lg border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 px-2 py-1 text-slate-700 dark:text-slate-200"
                />
              </div>
            </>
          )}
        </div>
      </div>
    </div>
  );
};
