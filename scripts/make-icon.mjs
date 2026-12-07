// 生成应用图标（PNG + ICO），纯 Node 内置模块，无第三方依赖。
// 用法：node scripts/make-icon.mjs
import { deflateSync, crc32 } from 'node:zlib';
import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const OUT_DIR = resolve(dirname(fileURLToPath(import.meta.url)), '../src-tauri/icons');
const SIZE = 256;
const SS = 4; // 超采样倍数，用于抗锯齿

const BLUE = [22, 119, 255, 255];
const BLUE_DARK = [9, 88, 217, 255];
const WHITE = [255, 255, 255, 255];
const LINE = [191, 219, 254, 255];
const GREEN = [82, 196, 26, 255];
const CLEAR = [0, 0, 0, 0];

function insideRoundRect(x, y, x0, y0, x1, y1, r) {
  if (x < x0 || x > x1 || y < y0 || y > y1) return false;
  const cx = Math.min(Math.max(x, x0 + r), x1 - r);
  const cy = Math.min(Math.max(y, y0 + r), y1 - r);
  const dx = x - cx;
  const dy = y - cy;
  return dx * dx + dy * dy <= r * r;
}

function insideCircle(x, y, cx, cy, r) {
  const dx = x - cx;
  const dy = y - cy;
  return dx * dx + dy * dy <= r * r;
}

// 在 256 坐标系里描述图形，返回 [r,g,b,a]
function sample(x, y) {
  // 背景圆角方块
  if (!insideRoundRect(x, y, 8, 8, 248, 248, 52)) return CLEAR;
  let color = y > 150 ? BLUE_DARK : BLUE;

  // 纸张
  const px0 = 66, py0 = 40, px1 = 190, py1 = 216;
  if (insideRoundRect(x, y, px0, py0, px1, py1, 12)) {
    color = WHITE;
    // 折角
    const fold = 34;
    if (x > px1 - fold && y < py0 + fold && x - (px1 - fold) > y - py0) {
      color = LINE;
    }
    // 文本行
    const rows = [
      [84, 84, 152, 10],
      [84, 108, 172, 10],
      [84, 132, 172, 10],
      [84, 156, 140, 10],
      [84, 180, 120, 10],
    ];
    for (const [lx, ly, lw, lh] of rows) {
      if (insideRoundRect(x, y, lx, ly, lx + lw, ly + lh, lh / 2)) {
        color = LINE;
        break;
      }
    }
  }

  // 右下角对勾徽标
  if (insideCircle(x, y, 186, 190, 44)) {
    color = WHITE;
    if (insideCircle(x, y, 186, 190, 37)) {
      color = GREEN;
      // 对勾：两条粗线段
      const d1 = distToSegment(x, y, 168, 191, 181, 204);
      const d2 = distToSegment(x, y, 181, 204, 205, 176);
      if (d1 <= 5.5 || d2 <= 5.5) color = WHITE;
    }
  }
  return color;
}

function distToSegment(x, y, ax, ay, bx, by) {
  const vx = bx - ax;
  const vy = by - ay;
  const t = Math.max(0, Math.min(1, ((x - ax) * vx + (y - ay) * vy) / (vx * vx + vy * vy)));
  const dx = x - (ax + t * vx);
  const dy = y - (ay + t * vy);
  return Math.sqrt(dx * dx + dy * dy);
}

function render(size) {
  const step = SIZE / (size * SS);
  const data = Buffer.alloc(size * size * 4);
  for (let j = 0; j < size; j++) {
    for (let i = 0; i < size; i++) {
      let r = 0, g = 0, b = 0, a = 0, n = 0;
      for (let sy = 0; sy < SS; sy++) {
        for (let sx = 0; sx < SS; sx++) {
          const x = (i * SS + sx + 0.5) * step;
          const y = (j * SS + sy + 0.5) * step;
          const c = sample(x, y);
          // 以 alpha 加权，避免透明像素把边缘颜色拉黑
          r += c[0] * c[3];
          g += c[1] * c[3];
          b += c[2] * c[3];
          a += c[3];
          n++;
        }
      }
      const off = (j * size + i) * 4;
      if (a === 0) {
        data[off] = data[off + 1] = data[off + 2] = data[off + 3] = 0;
      } else {
        data[off] = Math.round(r / a);
        data[off + 1] = Math.round(g / a);
        data[off + 2] = Math.round(b / a);
        data[off + 3] = Math.round(a / n);
      }
    }
  }
  return data;
}

function chunk(type, payload) {
  const len = Buffer.alloc(4);
  len.writeUInt32BE(payload.length);
  const typeBuf = Buffer.from(type, 'ascii');
  const crcBuf = Buffer.alloc(4);
  crcBuf.writeUInt32BE(crc32(Buffer.concat([typeBuf, payload])) >>> 0);
  return Buffer.concat([len, typeBuf, payload, crcBuf]);
}

function encodePng(size, rgba) {
  const signature = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(size, 0);
  ihdr.writeUInt32BE(size, 4);
  ihdr[8] = 8; // bit depth
  ihdr[9] = 6; // RGBA
  ihdr[10] = 0;
  ihdr[11] = 0;
  ihdr[12] = 0;
  const raw = Buffer.alloc((size * 4 + 1) * size);
  for (let j = 0; j < size; j++) {
    raw[j * (size * 4 + 1)] = 0; // filter: none
    rgba.copy(raw, j * (size * 4 + 1) + 1, j * size * 4, (j + 1) * size * 4);
  }
  return Buffer.concat([
    signature,
    chunk('IHDR', ihdr),
    chunk('IDAT', deflateSync(raw, { level: 9 })),
    chunk('IEND', Buffer.alloc(0)),
  ]);
}

function encodeIco(pngBuffers) {
  const count = pngBuffers.length;
  const header = Buffer.alloc(6);
  header.writeUInt16LE(0, 0);
  header.writeUInt16LE(1, 2);
  header.writeUInt16LE(count, 4);
  const entries = [];
  let offset = 6 + count * 16;
  for (const { size, png } of pngBuffers) {
    const entry = Buffer.alloc(16);
    entry[0] = size >= 256 ? 0 : size;
    entry[1] = size >= 256 ? 0 : size;
    entry[2] = 0;
    entry[3] = 0;
    entry.writeUInt16LE(1, 4);
    entry.writeUInt16LE(32, 6);
    entry.writeUInt32LE(png.length, 8);
    entry.writeUInt32LE(offset, 12);
    entries.push(entry);
    offset += png.length;
  }
  return Buffer.concat([header, ...entries, ...pngBuffers.map((p) => p.png)]);
}

mkdirSync(OUT_DIR, { recursive: true });
const sizes = [16, 32, 48, 64, 128, 256];
const pngs = sizes.map((size) => ({ size, png: encodePng(size, render(size)) }));
writeFileSync(resolve(OUT_DIR, 'icon.png'), pngs[pngs.length - 1].png);
writeFileSync(resolve(OUT_DIR, 'icon.ico'), encodeIco(pngs));
console.log('icons written to', OUT_DIR);
