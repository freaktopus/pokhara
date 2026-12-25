// The place games' surfaces and light (docs/specs/place-games.md): node pipeline/games/build-textures.ts
//
// Fetches CC0 photo-scanned textures and light probes from Poly Haven into pipeline/.cache/games and writes the sizes
// we ship to public/games: colour, normal and "arm" (occlusion, roughness, metalness) as WebP, and each light probe
// as a flat RGBE file. Prints the CREDITS.md rows.
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import sharp from 'sharp';

const CACHE = new URL('../.cache/games/', import.meta.url).pathname;
const OUT = new URL('../../public/games/', import.meta.url).pathname;
mkdirSync(CACHE, { recursive: true });
mkdirSync(OUT, { recursive: true });

/** our name: [Poly Haven asset, width] */
const TEXTURES: Record<string, [string, number]> = {
  slab: ['gravel_concrete_03', 1024], // the board's dark, fine-grained stone
};
const PROBES: Record<string, string> = { shade: 'sunny_vondelpark' };
const PROBE_WIDTH = 512;

/** Seen once, not repeated: a piece cut from the 4k scan. The chautari's cut granite, 22 x 17 board squares of it. */
const CUTS: Record<string, { asset: string; at: [number, number, number, number]; width: number }> = {
  paving: { asset: 'rock_tile_floor', at: [180, 600, 3696, 2856], width: 2048 },
};

async function get(url: string): Promise<Buffer> {
  const file = CACHE + url.split('/').pop();
  if (!existsSync(file)) {
    const res = await fetch(url);
    if (!res.ok) throw new Error(`${url}: HTTP ${res.status}`);
    writeFileSync(file, Buffer.from(await res.arrayBuffer()));
  }
  return readFileSync(file);
}

/** A Radiance file's pixels as linear RGB floats. */
function readHdr(b: Buffer): { w: number; h: number; rgb: Float32Array } {
  const start = b.indexOf('\n\n') + 2, end = b.indexOf('\n', start);
  const [, h, w] = /-Y (\d+) \+X (\d+)/.exec(b.toString('latin1', start, end))!.map(Number);
  const rgb = new Float32Array(w * h * 3), line = new Uint8Array(w * 4);
  let p = end + 1;
  for (let y = 0; y < h; y++) {
    p += 4; // the new run-length marker: 2, 2, width
    for (let c = 0; c < 4; c++) {
      for (let x = 0; x < w; ) {
        let n = b[p++];
        if (n > 128) for (const v = b[p++]; n > 128; n--) line[x++ * 4 + c] = v;
        else for (; n > 0; n--) line[x++ * 4 + c] = b[p++];
      }
    }
    for (let x = 0; x < w; x++) {
      const f = line[x * 4 + 3] ? 2 ** (line[x * 4 + 3] - 136) : 0;
      for (let c = 0; c < 3; c++) rgb[(y * w + x) * 3 + c] = line[x * 4 + c] * f;
    }
  }
  return { w, h, rgb };
}

for (const [name, [asset, width]] of Object.entries(TEXTURES)) {
  for (const [map, kind, quality] of [['diff', 'color', 82], ['nor_gl', 'normal', 88], ['arm', 'arm', 80]] as const) {
    const jpg = await get(`https://dl.polyhaven.org/file/ph-assets/Textures/jpg/1k/${asset}/${asset}_${map}_1k.jpg`);
    const info = await sharp(jpg).resize(width).webp({ quality }).toFile(`${OUT}${name}-${kind}.webp`);
    console.log(`${name}-${kind}.webp ${Math.round(info.size / 1024)} kB`);
  }
  console.log(`| \`public/games/${name}-*.webp\` | [${asset}](https://polyhaven.com/a/${asset}) from Poly Haven | CC0 1.0 |`);
}
for (const [name, { asset, at, width }] of Object.entries(CUTS)) {
  for (const [map, kind, quality] of [['diff', 'color', 56], ['nor_gl', 'normal', 58], ['arm', 'arm', 70]] as const) {
    const jpg = await get(`https://dl.polyhaven.org/file/ph-assets/Textures/jpg/4k/${asset}/${asset}_${map}_4k.jpg`);
    const [left, top, w, h] = at;
    // A touch softer than the board standing on it, as a lens would leave it.
    const info = await sharp(jpg).extract({ left, top, width: w, height: h }).resize(kind === 'arm' ? width / 2 : width).blur(0.5).webp({ quality }).toFile(`${OUT}${name}-${kind}.webp`);
    console.log(`${name}-${kind}.webp ${info.width}x${info.height} ${Math.round(info.size / 1024)} kB`);
  }
  console.log(`| \`public/games/${name}-*.webp\` | [${asset}](https://polyhaven.com/a/${asset}) from Poly Haven | CC0 1.0 |`);
}
for (const [name, asset] of Object.entries(PROBES)) {
  const { w, h, rgb } = readHdr(await get(`https://dl.polyhaven.org/file/ph-assets/HDRIs/hdr/1k/${asset}_1k.hdr`));
  const k = w / PROBE_WIDTH, W = PROBE_WIDTH, H = h / k;
  const out = Buffer.alloc(W * H * 4);
  for (let y = 0; y < H; y++) {
    for (let x = 0; x < W; x++) {
      const sum = [0, 0, 0];
      for (let j = 0; j < k; j++) for (let i = 0; i < k; i++) for (let c = 0; c < 3; c++) sum[c] += rgb[((y * k + j) * w + x * k + i) * 3 + c] / (k * k);
      const top = Math.max(...sum);
      if (top < 1e-32) continue;
      const e = Math.ceil(Math.log2(top + 1e-32)), f = 256 / 2 ** e;
      for (let c = 0; c < 3; c++) out[(y * W + x) * 4 + c] = Math.min(255, sum[c] * f);
      out[(y * W + x) * 4 + 3] = e + 128;
    }
  }
  writeFileSync(`${OUT}${name}.hdr`, Buffer.concat([Buffer.from(`#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y ${H} +X ${W}\n`), out]));
  console.log(`| \`public/games/${name}.hdr\` | [${asset}](https://polyhaven.com/a/${asset}) from Poly Haven | CC0 1.0 |`);
}

// The bagh-chal board: its lines and points let into the slab in brass, and a border of lotus petals cut in the stone.
// The board is BOARD squares across with the outer line 2 squares from the middle.
const SIZE = 2048, BOARD = 5.5;
const raw = async (file: string) => (await sharp(OUT + file).resize(SIZE / 2).removeAlpha().raw().toBuffer()) as Buffer; // the stone repeats twice each way
const [stone, bump, arm] = await Promise.all(['slab-color.webp', 'slab-normal.webp', 'slab-arm.webp'].map(raw));
const at = (b: Buffer, x: number, y: number, c: number) => b[((y % (SIZE / 2)) * (SIZE / 2) + (x % (SIZE / 2))) * 3 + c];
/** Smooth value noise, for wear. */
const hash = (x: number, y: number) => {
  const h = Math.imul(x * 374761393 + y * 668265263, 1274126177);
  return ((h ^ (h >>> 16)) >>> 0) / 2 ** 32;
};
const noise = (x: number, y: number) => {
  const i = Math.floor(x), j = Math.floor(y), u = (x - i) ** 2 * (3 - 2 * (x - i)), v = (y - j) ** 2 * (3 - 2 * (y - j));
  return (hash(i, j) * (1 - u) + hash(i + 1, j) * u) * (1 - v) + (hash(i, j + 1) * (1 - u) + hash(i + 1, j + 1) * u) * v;
};
const step = (a: number, b: number, v: number) => {
  const t = Math.min(1, Math.max(0, (v - a) / (b - a)));
  return t * t * (3 - 2 * t);
};
/** How far (x, y) lies from the nearest line of the game. */
function line(x: number, y: number): number {
  if (Math.abs(x) > 2.05 || Math.abs(y) > 2.05) return 9;
  const grid = Math.min(Math.abs(x - Math.round(x)), Math.abs(y - Math.round(y)));
  const s = x + y, d = x - y, even = (v: number) => Math.abs(v - 2 * Math.round(v / 2)) / Math.SQRT2;
  return Math.min(grid, even(s), even(d));
}
const petal = (u: number, v: number, half: number) => {
  // Signed distance-like: negative inside a pointed petal standing on v = 0, its tip at v = 1.
  const w = half * Math.sqrt(Math.max(0, 1 - v)) * (0.72 + 0.55 * v);
  return Math.abs(u) - w;
};
/** The stone's height in the carving, in squares. */
function relief(x: number, y: number): number {
  const ax = Math.abs(x), ay = Math.abs(y), out = Math.max(ax, ay), along = ax > ay ? y : x;
  let h = 0;
  for (const r of [2.24, 2.62]) h -= 0.011 * (1 - step(0.008, 0.02, Math.abs(out - r)));
  if (out > 2.26 && out < 2.6) {
    const v = (out - 2.28) / 0.3, half = 2.26 / 17, u = ((((along + 2.26) / (half * 2)) % 1) + 1) % 1 * 2 * half - half;
    if (Math.min(ax, ay) < 2.26) {
      const p = petal(u, v, half * 0.92), inner = petal(u, v * 1.5, half * 0.55);
      h -= 0.016 * step(-0.004, 0.012, p); // the ground cut back round each petal
      h -= 0.007 * (1 - step(0.002, 0.011, Math.abs(inner)));
    } else {
      // Corners: a quarter lotus opening inwards.
      const cx = ax - 2.44, cy = ay - 2.44, r = Math.hypot(cx, cy), a = Math.atan2(cy, cx);
      h -= 0.016 * step(-0.004, 0.012, r - 0.055 - 0.085 * Math.abs(Math.cos(a * 2)));
      h -= 0.01 * (1 - step(0.004, 0.012, Math.abs(r - 0.04)));
    }
  }
  return h;
}
const color = Buffer.alloc(SIZE * SIZE * 3), normal = Buffer.alloc(SIZE * SIZE * 3), surface = Buffer.alloc(SIZE * SIZE * 3);
const px = BOARD / SIZE, heights = new Float32Array(SIZE * SIZE), brass = new Float32Array(SIZE * SIZE);
for (let j = 0; j < SIZE; j++) {
  for (let i = 0; i < SIZE; i++) {
    const x = (i + 0.5) * px - BOARD / 2, y = (j + 0.5) * px - BOARD / 2, k = j * SIZE + i;
    const wear = noise(x * 9, y * 9) * 0.6 + noise(x * 31, y * 31) * 0.4;
    const d = line(x, y), node = Math.hypot(x - Math.round(x), y - Math.round(y)), onBoard = Math.max(Math.abs(x), Math.abs(y)) < 2.12;
    const inlay = Math.max(1 - step(0.0135, 0.0175, d + (wear - 0.5) * 0.004), onBoard ? 1 - step(0.066, 0.071, node) : 0);
    brass[k] = inlay;
    const lip = Math.max(1 - step(0.018, 0.027, d), onBoard ? 1 - step(0.072, 0.082, node) : 0) - inlay; // the hair of a gap round the brass
    const ring = onBoard ? 1 - step(0.003, 0.008, Math.abs(node - 0.045)) : 0; // a turned ring on each point
    heights[k] = relief(x, y) - 0.006 * Math.max(0, lip) + 0.002 * inlay - 0.004 * ring;
  }
}
for (let j = 0; j < SIZE; j++) {
  for (let i = 0; i < SIZE; i++) {
    const k = j * SIZE + i, x = (i + 0.5) * px, y = (j + 0.5) * px, b = brass[k];
    const h = (di: number, dj: number) => heights[Math.min(SIZE - 1, Math.max(0, j + dj)) * SIZE + Math.min(SIZE - 1, Math.max(0, i + di))];
    const nx = -(h(1, 0) - h(-1, 0)) / (2 * px) + (at(bump, i, j, 0) / 127.5 - 1) * 0.6 * (1 - b), ny = (h(0, 1) - h(0, -1)) / (2 * px) + (at(bump, i, j, 1) / 127.5 - 1) * 0.6 * (1 - b);
    const l = Math.hypot(nx, ny, 1);
    [nx / l, ny / l, 1 / l].forEach((v, c) => (normal[k * 3 + c] = Math.round(v * 127.5 + 127.5)));
    // Dust and old oil lie in what was cut; hands have polished the middle.
    const cutIn = Math.min(1, Math.max(0, -heights[k]) / 0.016), wear = noise(x * 5, y * 5) * 0.5 + noise(x * 23, y * 23) * 0.5;
    const tarnish = 0.72 + 0.28 * step(0.25, 0.7, wear), metal = [214, 160, 82];
    for (let c = 0; c < 3; c++) {
      const s = at(stone, i, j, c) * (0.62 + 0.14 * wear) * [0.96, 1, 1.02][c], dust = [118, 106, 88][c];
      color[k * 3 + c] = Math.round((s + (dust - s) * cutIn * 0.55) * (1 - b) + metal[c] * tarnish * b);
    }
    const polished = 1 - step(1.2, 2.3, Math.max(Math.abs(x - BOARD / 2), Math.abs(y - BOARD / 2)));
    surface[k * 3] = Math.round(255 * (1 - 0.45 * cutIn));
    surface[k * 3 + 1] = Math.round(255 * ((0.68 - 0.2 * polished - 0.12 * wear + 0.2 * cutIn) * (1 - b) + (0.3 + 0.3 * (1 - tarnish) + 0.12 * wear) * b));
    surface[k * 3 + 2] = Math.round(255 * b);
  }
}
for (const [kind, data, quality] of [['color', color, 84], ['normal', normal, 90], ['arm', surface, 86]] as const) {
  const info = await sharp(data, { raw: { width: SIZE, height: SIZE, channels: 3 } }).webp({ quality }).toFile(`${OUT}board-${kind}.webp`);
  console.log(`board-${kind}.webp ${Math.round(info.size / 1024)} kB`);
}
