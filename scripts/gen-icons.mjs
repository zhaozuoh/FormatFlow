// 生成 FormatFlow 应用图标 (PNG + ICO)，零外部依赖
import fs from "node:fs";
import path from "node:path";
import zlib from "node:zlib";

const iconsDir = path.resolve("src-tauri", "icons");
fs.mkdirSync(iconsDir, { recursive: true });

function crc32(buf) {
  let c = 0xffffffff;
  for (let i = 0; i < buf.length; i++) {
    c ^= buf[i];
    for (let k = 0; k < 8; k++) {
      c = (c >>> 1) ^ (0xedb88320 & -(c & 1));
    }
  }
  return (c ^ 0xffffffff) >>> 0;
}

function pngChunk(type, data) {
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length, 0);
  const t = Buffer.from(type, "ascii");
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(Buffer.concat([t, data])), 0);
  return Buffer.concat([len, t, data, crc]);
}

function renderIconRGBA(size) {
  const buf = Buffer.alloc(size * size * 4);
  const rCorner = size * 0.22;

  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const idx = (y * size + x) * 4;
      // 圆角矩形距离场
      const nx = x + 0.5;
      const ny = y + 0.5;
      const cx = Math.max(rCorner, Math.min(size - rCorner, nx));
      const cy = Math.max(rCorner, Math.min(size - rCorner, ny));
      const dist = Math.hypot(nx - cx, ny - cy);
      if (dist > rCorner) {
        buf[idx + 3] = 0;
        continue;
      }
      const aa = Math.max(0, Math.min(1, rCorner - dist + 0.5));

      // 蓝青渐变背景 (#2563EB -> #06B6D4)
      const t = (x / size) * 0.65 + (y / size) * 0.35;
      let r = Math.round(37 * (1 - t) + 6 * t);
      let g = Math.round(99 * (1 - t) + 182 * t);
      let b = Math.round(235 * (1 - t) + 212 * t);

      // 居中绘制两条交错的流动箭头/转换符号（白色）
      const u = (nx / size) * 2 - 1; // -1..1
      const v = (ny / size) * 2 - 1;

      // 上方右向条 + 箭头
      const topBar = v > -0.34 && v < -0.14 && u > -0.46 && u < 0.30;
      const topHead = u >= 0.14 && u <= 0.52 && Math.abs(v + 0.24) <= (0.52 - u) * 0.68;

      // 下方左向条 + 箭头
      const botBar = v > 0.14 && v < 0.34 && u > -0.30 && u < 0.46;
      const botHead = u <= -0.14 && u >= -0.52 && Math.abs(v - 0.24) <= (u + 0.52) * 0.68;

      if (topBar || topHead || botBar || botHead) {
        r = 255;
        g = 255;
        b = 255;
      }

      buf[idx] = r;
      buf[idx + 1] = g;
      buf[idx + 2] = b;
      buf[idx + 3] = Math.round(255 * aa);
    }
  }
  return buf;
}

function encodePng(size, rgba) {
  const sig = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(size, 0);
  ihdr.writeUInt32BE(size, 4);
  ihdr[8] = 8; // bit depth
  ihdr[9] = 6; // RGBA
  ihdr[10] = 0;
  ihdr[11] = 0;
  ihdr[12] = 0;

  const raw = Buffer.alloc(size * (1 + size * 4));
  for (let y = 0; y < size; y++) {
    raw[y * (1 + size * 4)] = 0;
    rgba.copy(raw, y * (1 + size * 4) + 1, y * size * 4, (y + 1) * size * 4);
  }
  const compressed = zlib.deflateSync(raw, { level: 9 });
  return Buffer.concat([
    sig,
    pngChunk("IHDR", ihdr),
    pngChunk("IDAT", compressed),
    pngChunk("IEND", Buffer.alloc(0)),
  ]);
}

function encodeIco(pngEntries) {
  const header = Buffer.alloc(6);
  header.writeUInt16LE(0, 0);
  header.writeUInt16LE(1, 2); // ICO
  header.writeUInt16LE(pngEntries.length, 4);

  const dirEntries = [];
  let offset = 6 + pngEntries.length * 16;
  for (const { size, png } of pngEntries) {
    const entry = Buffer.alloc(16);
    entry[0] = size >= 256 ? 0 : size;
    entry[1] = size >= 256 ? 0 : size;
    entry[2] = 0;
    entry[3] = 0;
    entry.writeUInt16LE(1, 4);
    entry.writeUInt16LE(32, 6);
    entry.writeUInt32LE(png.length, 8);
    entry.writeUInt32LE(offset, 12);
    dirEntries.push(entry);
    offset += png.length;
  }
  return Buffer.concat([header, ...dirEntries, ...pngEntries.map((e) => e.png)]);
}

const p32 = encodePng(32, renderIconRGBA(32));
const p128 = encodePng(128, renderIconRGBA(128));
const p256 = encodePng(256, renderIconRGBA(256));

fs.writeFileSync(path.join(iconsDir, "32x32.png"), p32);
fs.writeFileSync(path.join(iconsDir, "128x128.png"), p128);
fs.writeFileSync(path.join(iconsDir, "icon.ico"), encodeIco([
  { size: 32, png: p32 },
  { size: 128, png: p128 },
  { size: 256, png: p256 },
]));
console.log("Icons generated in", iconsDir);
