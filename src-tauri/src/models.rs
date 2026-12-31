use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileCategory {
    Image,
    Document,
    Video,
    Audio,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictPolicy {
    AutoRename,
    Skip,
}

impl Default for ConflictPolicy {
    fn default() -> Self {
        Self::AutoRename
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    Pending,
    Running,
    Paused,
    Completed,
    Failed,
    Cancelled,
    Skipped,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversionOptions {
    // 图片参数
    #[serde(default = "default_image_quality")]
    pub image_quality: u8,
    #[serde(default = "default_resize_mode")]
    pub resize_mode: String, // none | percent | max_width | max_height | exact
    #[serde(default = "default_resize_percent")]
    pub resize_percent: u32,
    pub resize_width: Option<u32>,
    pub resize_height: Option<u32>,

    // 视频参数
    #[serde(default = "default_video_resolution")]
    pub video_resolution: String, // original | 1080p | 720p | 480p | custom
    pub video_width: Option<u32>,
    pub video_height: Option<u32>,
    #[serde(default = "default_video_crf")]
    pub video_crf: u8,
    #[serde(default = "default_video_preset")]
    pub video_preset: String,

    // 音频参数
    #[serde(default = "default_audio_bitrate")]
    pub audio_bitrate_kbps: u32,
    pub audio_sample_rate: Option<u32>,

    // 文档 / PDF 参数
    #[serde(default = "default_pdf_dpi")]
    pub pdf_dpi: u32,
    #[serde(default = "default_pdf_image_format")]
    pub pdf_image_format: String, // png | jpeg | webp
    pub pdf_split_ranges: Option<String>,
    #[serde(default)]
    pub pdf_merge_inputs: Vec<String>,
}

fn default_image_quality() -> u8 {
    85
}
fn default_resize_mode() -> String {
    "none".to_string()
}
fn default_resize_percent() -> u32 {
    100
}
fn default_video_resolution() -> String {
    "original".to_string()
}
fn default_video_crf() -> u8 {
    23
}
fn default_video_preset() -> String {
    "medium".to_string()
}
fn default_audio_bitrate() -> u32 {
    192
}
fn default_pdf_dpi() -> u32 {
    150
}
fn default_pdf_image_format() -> String {
    "png".to_string()
}

impl Default for ConversionOptions {
    fn default() -> Self {
        Self {
            image_quality: default_image_quality(),
            resize_mode: default_resize_mode(),
            resize_percent: default_resize_percent(),
            resize_width: None,
            resize_height: None,
            video_resolution: default_video_resolution(),
            video_width: None,
            video_height: None,
            video_crf: default_video_crf(),
            video_preset: default_video_preset(),
            audio_bitrate_kbps: default_audio_bitrate(),
            audio_sample_rate: None,
            pdf_dpi: default_pdf_dpi(),
            pdf_image_format: default_pdf_image_format(),
            pdf_split_ranges: None,
            pdf_merge_inputs: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversionTask {
    pub id: String,
    pub input_path: String,
    pub input_name: String,
    pub input_size: u64,
    pub category: FileCategory,
    pub source_ext: String,
    pub target_format: String, // e.g. "png", "jpeg", "webp", "pdf", "pdf_merge", "pdf_split", "pdf_to_images", "mp4", "mp3"
    pub output_dir: String,
    pub output_paths: Vec<String>,
    pub conflict_policy: ConflictPolicy,
    pub options: ConversionOptions,
    pub status: TaskStatus,
    pub progress: f32,
    pub message: String,
    pub error: Option<String>,
    pub duration_ms: Option<u64>,
    pub created_at: String,
    pub completed_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddTaskRequest {
    pub input_path: String,
    pub target_format: String,
    pub output_dir: String,
    #[serde(default)]
    pub conflict_policy: ConflictPolicy,
    #[serde(default)]
    pub options: ConversionOptions,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineCapability {
    pub available: bool,
    pub engine_kind: String,
    pub path: Option<String>,
    pub version: Option<String>,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineStatus {
    pub image_native: EngineCapability,
    pub ffmpeg: EngineCapability,
    pub ffprobe: EngineCapability,
    pub office_converter: EngineCapability,
    pub pdf_ops: EngineCapability,
    pub pdf_render: EngineCapability,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub output_dir: String,
    pub conflict_policy: ConflictPolicy,
    pub max_concurrency: usize,
    pub custom_ffmpeg_path: Option<String>,
    pub custom_soffice_path: Option<String>,
    pub custom_pdfium_path: Option<String>,
    pub theme: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        let default_out = std::env::var("USERPROFILE")
            .map(|p| format!("{}\\Documents\\FormatFlow_Output", p))
            .unwrap_or_else(|_| "D:\\FormatFlow_Output".to_string());
        Self {
            output_dir: default_out,
            conflict_policy: ConflictPolicy::AutoRename,
            max_concurrency: 2,
            custom_ffmpeg_path: None,
            custom_soffice_path: None,
            custom_pdfium_path: None,
            theme: "system".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueSnapshot {
    pub paused: bool,
    pub max_concurrency: usize,
    pub running_count: usize,
    pub tasks: Vec<ConversionTask>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScannedFileInfo {
    pub path: String,
    pub name: String,
    pub size: u64,
    pub ext: String,
    pub category: FileCategory,
    pub supported_targets: Vec<String>,
}
