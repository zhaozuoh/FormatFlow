export type FileCategory = "image" | "document" | "video" | "audio" | "unknown";
export type ConflictPolicy = "auto_rename" | "skip";
export type TaskStatus =
  | "pending"
  | "running"
  | "paused"
  | "completed"
  | "failed"
  | "cancelled"
  | "skipped";

export type NavTab = "all" | "image" | "document" | "video" | "audio" | "settings";

export interface ConversionOptions {
  imageQuality: number;
  resizeMode: "none" | "percent" | "max_width" | "max_height" | "exact";
  resizePercent: number;
  resizeWidth: number | null;
  resizeHeight: number | null;

  videoResolution: "original" | "1080p" | "720p" | "480p" | "custom";
  videoWidth: number | null;
  videoHeight: number | null;
  videoCrf: number;
  videoPreset: "ultrafast" | "veryfast" | "fast" | "medium" | "slow";

  audioBitrateKbps: number;
  audioSampleRate: number | null;

  pdfDpi: number;
  pdfImageFormat: "png" | "jpeg" | "webp";
  pdfSplitRanges: string | null;
  pdfMergeInputs: string[];
}

export interface ConversionTask {
  id: string;
  inputPath: string;
  inputName: string;
  inputSize: number;
  category: FileCategory;
  sourceExt: string;
  targetFormat: string;
  outputDir: string;
  outputPaths: string[];
  conflictPolicy: ConflictPolicy;
  options: ConversionOptions;
  status: TaskStatus;
  progress: number;
  message: string;
  error: string | null;
  durationMs: number | null;
  createdAt: string;
  completedAt: string | null;
}

export interface AddTaskRequest {
  inputPath: string;
  targetFormat: string;
  outputDir: string;
  conflictPolicy: ConflictPolicy;
  options: ConversionOptions;
}

export interface EngineCapability {
  available: boolean;
  engineKind: string;
  path: string | null;
  version: string | null;
  note: string;
}

export interface EngineStatus {
  imageNative: EngineCapability;
  ffmpeg: EngineCapability;
  ffprobe: EngineCapability;
  officeConverter: EngineCapability;
  pdfOps: EngineCapability;
  pdfRender: EngineCapability;
}

export interface AppSettings {
  outputDir: string;
  conflictPolicy: ConflictPolicy;
  maxConcurrency: number;
  customFfmpegPath: string | null;
  customSofficePath: string | null;
  customPdfiumPath: string | null;
  theme: "system" | "light" | "dark";
}

export interface QueueSnapshot {
  paused: boolean;
  maxConcurrency: number;
  runningCount: number;
  tasks: ConversionTask[];
}

export interface ScannedFileInfo {
  path: string;
  name: string;
  size: number;
  ext: string;
  category: FileCategory;
  supportedTargets: string[];
}

export interface StagedFile extends ScannedFileInfo {
  targetFormat: string;
}

export interface ConversionPreset {
  id: string;
  name: string;
  category: FileCategory;
  targetFormat: string;
  description: string;
  options: Partial<ConversionOptions>;
}

export const DEFAULT_OPTIONS: ConversionOptions = {
  imageQuality: 85,
  resizeMode: "none",
  resizePercent: 100,
  resizeWidth: 1920,
  resizeHeight: 1080,
  videoResolution: "original",
  videoWidth: 1280,
  videoHeight: 720,
  videoCrf: 23,
  videoPreset: "medium",
  audioBitrateKbps: 192,
  audioSampleRate: null,
  pdfDpi: 150,
  pdfImageFormat: "png",
  pdfSplitRanges: "",
  pdfMergeInputs: [],
};

export const BUILTIN_PRESETS: ConversionPreset[] = [
  {
    id: "img-web-webp",
    name: "网页轻量 WebP",
    category: "image",
    targetFormat: "webp",
    description: "质量 80，最大宽 1920px，体积显著减小",
    options: { imageQuality: 80, resizeMode: "max_width", resizeWidth: 1920 },
  },
  {
    id: "img-share-jpg",
    name: "通用压缩 JPEG",
    category: "image",
    targetFormat: "jpeg",
    description: "质量 82，自动白底填充透明通道",
    options: { imageQuality: 82, resizeMode: "none" },
  },
  {
    id: "img-icon-ico",
    name: "桌面图标 ICO",
    category: "image",
    targetFormat: "ico",
    description: "自动适配 <=256px 标准图标尺寸",
    options: { resizeMode: "none" },
  },
  {
    id: "doc-office-pdf",
    name: "办公文档转 PDF",
    category: "document",
    targetFormat: "pdf",
    description: "Word / PPT / Excel 导出高保真 PDF",
    options: {},
  },
  {
    id: "doc-pdf-img-hd",
    name: "PDF 转高清 PNG",
    category: "document",
    targetFormat: "pdf_to_images",
    description: "200 DPI 清晰渲染逐页 PNG",
    options: { pdfDpi: 200, pdfImageFormat: "png" },
  },
  {
    id: "vid-1080p-mp4",
    name: "通用 1080p MP4",
    category: "video",
    targetFormat: "mp4",
    description: "H.264 CRF 23 + AAC 192k，兼容性最佳",
    options: { videoResolution: "1080p", videoCrf: 23, videoPreset: "medium", audioBitrateKbps: 192 },
  },
  {
    id: "vid-720p-compact",
    name: "高压缩 720p MP4",
    category: "video",
    targetFormat: "mp4",
    description: "720p + CRF 28，适合快速分享",
    options: { videoResolution: "720p", videoCrf: 28, videoPreset: "fast", audioBitrateKbps: 128 },
  },
  {
    id: "vid-extract-mp3",
    name: "视频提取 MP3",
    category: "video",
    targetFormat: "mp3",
    description: "直接剥离视频轨并输出 192k MP3",
    options: { audioBitrateKbps: 192 },
  },
  {
    id: "aud-hifi-flac",
    name: "无损归档 FLAC",
    category: "audio",
    targetFormat: "flac",
    description: "无损音频压缩存档",
    options: {},
  },
  {
    id: "aud-voice-mp3",
    name: "轻量语音 MP3",
    category: "audio",
    targetFormat: "mp3",
    description: "128 kbps 码率，体积小巧",
    options: { audioBitrateKbps: 128 },
  },
];

export const TARGET_LABELS: Record<string, string> = {
  png: "PNG 图片",
  jpeg: "JPEG 图片",
  webp: "WebP 图片",
  bmp: "BMP 位图",
  tiff: "TIFF 图像",
  ico: "ICO 图标",
  pdf: "PDF 文档",
  pdf_merge: "合并为单个 PDF",
  pdf_split: "拆分 PDF 页面",
  pdf_to_images: "PDF 页面转图片",
  mp4: "MP4 视频 (H.264)",
  mkv: "MKV 视频 (H.264)",
  mov: "MOV 视频 (H.264)",
  webm: "WebM 视频 (VP9)",
  mp3: "MP3 音频",
  wav: "WAV 无损音频",
  flac: "FLAC 无损音频",
  aac: "AAC (.m4a) 音频",
  ogg: "OGG Vorbis 音频",
};

export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

export function categoryLabel(cat: FileCategory): string {
  switch (cat) {
    case "image":
      return "图片";
    case "document":
      return "文档";
    case "video":
      return "视频";
    case "audio":
      return "音频";
    default:
      return "未支持";
  }
}
