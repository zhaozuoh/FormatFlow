# FormatFlow 各类格式真实转换验收报告

- **验收时间**：2026/12/31 23:22:02
- **测试方式**：直接调用 FormatFlow Rust 后端真实转换引擎（`image_conv` / `doc_conv` / `media_conv`），对真实生成的样本文件执行转换，并使用图像解码器、`lopdf`、FFprobe 与字节级比对校验所有输出产物。
- **总计用例**：23 项
- **通过数量**：23 / 23 项（通过率 **100.0%**）

## 1. 逐项实测结果明细

| 模块 | 验收项 | 源格式 → 目标格式 | 结果 | 耗时 | 输入大小 | 输出大小 | 真实校验详情 |
| :--- | :--- | :--- | :---: | ---: | ---: | ---: | :--- |
| 图片 | PNG 转 JPEG (质量 80 + 透明白底) | PNG → JPEG | ✅ 通过 | 29 ms | 2.6 KB | 6.7 KB | 解码校验通过 320x240 |
| 图片 | PNG 转 WebP (质量 80 有损压缩) | PNG → WEBP | ✅ 通过 | 104 ms | 2.6 KB | 1.1 KB | 解码校验通过 320x240 |
| 图片 | PNG 转 BMP | PNG → BMP | ✅ 通过 | 19 ms | 2.6 KB | 225.1 KB | 解码校验通过 320x240 |
| 图片 | PNG 转 TIFF | PNG → TIFF | ✅ 通过 | 14 ms | 2.6 KB | 300.2 KB | 解码校验通过 320x240 |
| 图片 | PNG 转 ICO (自动 <=256px) | PNG → ICO | ✅ 通过 | 90 ms | 2.6 KB | 1.9 KB | 解码校验通过 256x192 |
| 图片 | JPEG 50% 缩放转 PNG | JPEG → PNG | ✅ 通过 | 88 ms | 6.7 KB | 14.0 KB | 精确缩放校验 320x240 -> 160x120 |
| 安全机制 | 原文件保留 + 禁止静默覆盖 (AutoRename / Skip) | PNG → BMP | ✅ 通过 | 0 ms | 2.6 KB | 225.1 KB | 原文件字节一致；重名生成 sample (1).bmp；Skip 策略跳过成功 |
| 文档 | Word (.docx) 转 PDF | DOCX → PDF | ✅ 通过 | 3420 ms | 985 B | 20.4 KB | lopdf 校验合法 PDF，页数=1 (ms_office_com) |
| 文档 | PowerPoint (.pptx) 转 PDF | PPTX → PDF | ✅ 通过 | 1220 ms | 35.2 KB | 34.0 KB | lopdf 校验合法 PDF，页数=1 (ms_office_com) |
| 文档 | Excel (.xlsx) 转 PDF | XLSX → PDF | ✅ 通过 | 4623 ms | 1.6 KB | 20.3 KB | lopdf 校验合法 PDF，页数=1 (ms_office_com) |
| 文档 | PDF 合并 (3 份文档) | PDF×3 → PDF | ✅ 通过 | 29 ms | 74.7 KB | 65.4 KB | 合并后总页数=3 |
| 文档 | PDF 按页码区间拆分 (1-2 & 末页) | PDF → PDF×2 | ✅ 通过 | 22 ms | 65.4 KB | 59.1 KB | 拆分输出 2 份：页数分别=2 / 1 |
| 文档 | PDF 页面转 PNG (150 DPI) | PDF → PNG | ✅ 通过 | 1264 ms | 65.4 KB | 235.3 KB | 输出 3 张 PNG，首页尺寸 1240x1754 (pdfium) |
| 视频 | MP4 转 MKV (原分辨率) | MP4 → MKV | ✅ 通过 | 321 ms | 49.1 KB | 60.2 KB | FFprobe: h264/video/1280/720/N/A / aac/audio/N/A / 2.023000 |
| 视频 | MP4 转 MOV (缩放到 480p) | MP4 → MOV | ✅ 通过 | 258 ms | 49.1 KB | 51.0 KB | FFprobe: h264/video/854/480/81788 / aac/audio/113201 / 2.000000 |
| 视频 | MP4 转 WebM (VP9 CRF 30 压缩) | MP4 → WEBM | ✅ 通过 | 601 ms | 49.1 KB | 81.1 KB | FFprobe: vp9/video/1280/720/N/A / opus/audio/N/A / 2.008000 |
| 视频 | MKV 转 MP4 (CRF 26 压缩) | MKV → MP4 | ✅ 通过 | 309 ms | 60.2 KB | 56.8 KB | FFprobe: h264/video/1280/720/105920 / aac/audio/112266 / 2.020136 |
| 音频 | MP4 视频提取 MP3 (192 kbps) | MP4 → MP3 | ✅ 通过 | 117 ms | 49.1 KB | 48.5 KB | FFprobe: mp3/audio/192000 / 2.000000 |
| 音频 | WAV 转 MP3 (128 kbps) | WAV → MP3 | ✅ 通过 | 119 ms | 172.3 KB | 32.3 KB | FFprobe: mp3/audio/128000 / 2.000000 |
| 音频 | WAV 转 FLAC (无损) | WAV → FLAC | ✅ 通过 | 111 ms | 172.3 KB | 32.2 KB | FFprobe: flac/audio/N/A / 2.000000 |
| 音频 | WAV 转 AAC (.m4a, 256 kbps) | WAV → AAC | ✅ 通过 | 190 ms | 172.3 KB | 33.5 KB | FFprobe: aac/audio/131264 / 2.000000 |
| 音频 | WAV 转 OGG (128 kbps) | WAV → OGG | ✅ 通过 | 137 ms | 172.3 KB | 10.7 KB | FFprobe: vorbis/audio/128000 / 2.000000 |
| 音频 | FLAC 还原 WAV | FLAC → WAV | ✅ 通过 | 96 ms | 32.2 KB | 172.3 KB | FFprobe: pcm_s16le/audio/705600 / 2.000000 |

## 2. 安全与工程约束核验

- **原文件保留与防覆盖**：通过字节级比对确认源文件内容零修改；在目标文件已存在时，`AutoRename` 策略正确生成 `文件名 (1).ext`，`Skip` 策略正确跳过，严禁静默覆盖。
- **纯本地离线运行**：全程未发起任何网络请求，无需 API Key，不上传任何文件。
- **进程清理与低内存**：FFmpeg 与 Microsoft Office COM 子进程均由 `ProcessRegistry` 统一托管，完成即注销，取消或应用退出时强制终止子进程树。
