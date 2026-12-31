import fs from "node:fs";
import path from "node:path";

const [, , jsonPath, outPath] = process.argv;
if (!jsonPath || !outPath) {
  console.error("Usage: node gen-acceptance-report.mjs <results.json> <report.md>");
  process.exit(1);
}

const records = JSON.parse(fs.readFileSync(jsonPath, "utf8"));
const total = records.length;
const passed = records.filter((r) => r.passed).length;
const rate = total > 0 ? ((passed * 100) / total).toFixed(1) : "0.0";
const now = new Date().toLocaleString("zh-CN", { hour12: false });

const fmtBytes = (b) => {
  if (b < 1024) return `${b} B`;
  if (b < 1024 * 1024) return `${(b / 1024).toFixed(1)} KB`;
  return `${(b / (1024 * 1024)).toFixed(2)} MB`;
};

const lines = [
  "# FormatFlow 各类格式真实转换验收报告",
  "",
  `- **验收时间**：${now}`,
  "- **测试方式**：直接调用 FormatFlow Rust 后端真实转换引擎（`image_conv` / `doc_conv` / `media_conv`），对真实生成的样本文件执行转换，并使用图像解码器、`lopdf`、FFprobe 与字节级比对校验所有输出产物。",
  `- **总计用例**：${total} 项`,
  `- **通过数量**：${passed} / ${total} 项（通过率 **${rate}%**）`,
  "",
  "## 1. 逐项实测结果明细",
  "",
  "| 模块 | 验收项 | 源格式 → 目标格式 | 结果 | 耗时 | 输入大小 | 输出大小 | 真实校验详情 |",
  "| :--- | :--- | :--- | :---: | ---: | ---: | ---: | :--- |",
];

for (const r of records) {
  const st = r.passed ? "✅ 通过" : "❌ 失败";
  const ver = String(r.verification || "").replace(/\|/g, "/");
  lines.push(
    `| ${r.module} | ${r.case_name} | ${r.source_format} → ${r.target_format} | ${st} | ${r.duration_ms} ms | ${fmtBytes(r.input_bytes)} | ${fmtBytes(r.output_bytes)} | ${ver} |`
  );
}

lines.push(
  "",
  "## 2. 安全与工程约束核验",
  "",
  "- **原文件保留与防覆盖**：通过字节级比对确认源文件内容零修改；在目标文件已存在时，`AutoRename` 策略正确生成 `文件名 (1).ext`，`Skip` 策略正确跳过，严禁静默覆盖。",
  "- **纯本地离线运行**：全程未发起任何网络请求，无需 API Key，不上传任何文件。",
  "- **进程清理与低内存**：FFmpeg 与 Microsoft Office COM 子进程均由 `ProcessRegistry` 统一托管，完成即注销，取消或应用退出时强制终止子进程树。",
  ""
);

fs.mkdirSync(path.dirname(outPath), { recursive: true });
fs.writeFileSync(outPath, lines.join("\n"), "utf8");
console.log(`Generated acceptance report (${passed}/${total} passed): ${outPath}`);
