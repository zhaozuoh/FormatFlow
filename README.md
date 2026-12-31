# FormatFlow

**FormatFlow** 是一款现代化、纯本地运行的批量文件格式转换桌面工具，基于 **Tauri 2 + Rust + React + TypeScript** 构建，内存占用极低，支持深浅色模式。

## 核心特性

- **100% 纯本地运行**：无需联网、不上传文件、不需要 API Key。
- **原文件安全保护**：始终保留原文件，强制输出到用户指定目录，**严禁静默覆盖**，支持 `自动重命名 (1)(2)...` 与 `跳过已存在文件`。
- **四大转换模块（真实能力透明标注）**：
  - **图片**：PNG、JPEG、WebP、BMP、TIFF、ICO 互转、质量压缩与尺寸缩放（内置 Rust 原生引擎，零外部依赖）。
  - **文档 / PDF**：Word (`.doc`/`.docx`)、PPT (`.ppt`/`.pptx`)、Excel (`.xls`/`.xlsx`) 转 PDF（自动复用 LibreOffice 或本机 Microsoft Office COM）；PDF 合并、按页码区间拆分（内置 Rust `lopdf`）；PDF 页面转 PNG/JPEG/WebP 图片（自动复用 `pdfium.dll` / `pdftoppm` / `mutool`）。
  - **视频**：MP4、MKV、MOV、WebM 转码、分辨率调整（原分辨率 / 1080p / 720p / 480p / 自定义）与 CRF 压缩（复用本机 FFmpeg）。
  - **音频**：MP3、WAV、FLAC、AAC (`.m4a`)、OGG 互转、视频直接提取音频与码率调整（复用本机 FFmpeg）。
- **批量任务队列**：拖拽文件/文件夹自动识别格式、内置参数预设、可控并发上限（1–4）、实时进度、暂停/恢复、取消、失败重试；退出应用时自动终止所有临时转换子进程。

## 快速使用

- **安装版**：运行 `dist-release/FormatFlow_1.0.0_x64-setup.exe` 安装后启动。
- **便携版**：解压 `dist-release/FormatFlow-1.0.0-portable-x64.zip` 后直接双击 `FormatFlow.exe`（配置自动保存在同目录 `data/settings.json`）。
- 详细操作指南请见 [docs/USER_GUIDE.md](docs/USER_GUIDE.md)，各类格式实测结果请见 [docs/ACCEPTANCE_REPORT.md](docs/ACCEPTANCE_REPORT.md)。
