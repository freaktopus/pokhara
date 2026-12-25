// Photographed surfaces for the game's streets (docs/decisions/0021): run with
//   node pipeline/textures/build-surfaces.ts
// Writes public/textures/surfaces.webp (one 512 px tile per layer, top to bottom) and relief.webp (per layer, side by
// side in grey so the codec keeps full detail: the normal's x, its y, and roughness). The engine reads the layers in
// this order (engine/game/src/textures.rs, `Skin`).
import { mkdirSync } from 'node:fs';
import sharp from 'sharp';
import { map } from './polyhaven.ts';

const N = 512;
const OUT = new URL('../../public/textures/', import.meta.url).pathname;

interface Layer {
  /** Poly Haven texture id. */
  src: string;
  /** Paint over it: grey, its average light 0.5, so a vertex colour sets the colour; otherwise as photographed. */
  paint?: boolean;
  /** For photographs: how much of the colour to keep (1 all) and the brightness the average is brought to (linear). */
  sat?: number;
  mean?: number;
  tint?: [number, number, number];
  /** How strong the normals are. */
  bump?: number;
  /** How much of the broad light and dark patches to take out, so that repeats don't show. */
  even?: number;
  contrast?: number;
}

const LAYERS: Layer[] = [
  { src: 'painted_plaster_wall', paint: true, bump: 1.4, even: 0.9 },
  { src: 'worn_mossy_plasterwall', paint: true, bump: 1.2, even: 0.7, contrast: 0.55 },
  { src: 'concrete_wall_007', paint: true, bump: 1.5, even: 0.7, contrast: 1.3 },
  { src: 'red_brick', sat: 0.8, mean: 0.2, bump: 1.2, even: 0.8 },
  { src: 'corrugated_iron_02', paint: true, bump: 1.2, even: 0.6 },
  { src: 'painted_metal_shutter', paint: true, bump: 1.2, even: 0.6 },
  { src: 'asphalt_01', sat: 0.3, mean: 0.13, bump: 1.3, even: 0.9 },
  { src: 'concrete_pavement', sat: 0.35, mean: 0.3, bump: 1.4, even: 0.7 },
  { src: 'leafy_grass', sat: 0.75, mean: 0.12, tint: [1, 1.04, 0.72], bump: 1, even: 0.9 },
  { src: 'grass_path_3', sat: 0.7, mean: 0.2, bump: 1.2, even: 0.9 },
  { src: 'rocky_trail', sat: 0.7, mean: 0.2, bump: 1.2, even: 0.8 },
  { src: 'leaves_forest_ground', sat: 0.6, mean: 0.09, bump: 1, even: 0.8 },
  { src: 'weathered_planks', paint: true, bump: 1.2, even: 0.6 },
  { src: 'japanese_camphor_bark', paint: true, bump: 1.4, even: 0.7 },
  { src: 'stone_wall', sat: 0.6, mean: 0.24, bump: 1.2, even: 0.6 },
  { src: 'roof_slates_02', sat: 0.5, mean: 0.16, bump: 1.2, even: 0.7 },
];

const toLinear = (b: number) => (b <= 10 ? b / 255 / 12.92 : ((b / 255 + 0.055) / 1.055) ** 2.4);
const toByte = (l: number) => Math.round(255 * Math.min(1, l <= 0.0031308 ? Math.max(0, l) * 12.92 : 1.055 * l ** (1 / 2.4) - 0.055));
const pixels = (file: string, channels: 1 | 3) => {
  const s = sharp(file).resize(N, N, { kernel: 'lanczos3' }).removeAlpha().toColourspace(channels === 1 ? 'b-w' : 'srgb');
  return s.raw().toBuffer();
};
const lum = (r: number, g: number, b: number) => 0.2126 * r + 0.7152 * g + 0.0722 * b;

/** The light in `l` blurred over about a quarter of the tile, wrapping round its edges. */
function broad(l: Float32Array): Float32Array {
  const M = 8;
  const cell = N / M;
  const grid = new Float32Array(M * M);
  for (let y = 0; y < N; y++) for (let x = 0; x < N; x++) grid[Math.floor(y / cell) * M + Math.floor(x / cell)] += l[y * N + x] / (cell * cell);
  const at = (i: number, j: number) => grid[((j + M) % M) * M + ((i + M) % M)];
  const out = new Float32Array(N * N);
  const ease = (t: number) => t * t * (3 - 2 * t);
  for (let y = 0; y < N; y++)
    for (let x = 0; x < N; x++) {
      const [u, v] = [(x + 0.5) / cell - 0.5, (y + 0.5) / cell - 0.5];
      const [i, j] = [Math.floor(u), Math.floor(v)];
      const [a, b] = [ease(u - i), ease(v - j)];
      out[y * N + x] = (at(i, j) * (1 - a) + at(i + 1, j) * a) * (1 - b) + (at(i, j + 1) * (1 - a) + at(i + 1, j + 1) * a) * b;
    }
  return out;
}

const colour = Buffer.alloc(N * N * LAYERS.length * 3);
const relief = Buffer.alloc(N * 3 * N * LAYERS.length);
for (const [k, layer] of LAYERS.entries()) {
  const [rgb, ao, nor, rough] = await Promise.all([pixels(await map(layer.src, 'Diffuse'), 3), pixels(await map(layer.src, 'AO'), 1), pixels(await map(layer.src, 'nor_gl'), 3), pixels(await map(layer.src, 'Rough'), 1)]);
  const px = new Float32Array(N * N * 3);
  const l = new Float32Array(N * N);
  for (let i = 0; i < N * N; i++) {
    const shade = 0.35 + 0.65 * (ao[i] / 255);
    for (let c = 0; c < 3; c++) px[i * 3 + c] = toLinear(rgb[i * 3 + c]) * shade * (layer.tint?.[c] ?? 1);
    l[i] = lum(px[i * 3], px[i * 3 + 1], px[i * 3 + 2]);
  }
  const mean = l.reduce((a, b) => a + b, 0) / l.length;
  const wide = broad(l);
  const target = layer.paint ? 0.5 : (layer.mean ?? mean);
  const sat = layer.paint ? 0 : (layer.sat ?? 1);
  const sum = [0, 0, 0];
  for (let i = 0; i < N * N; i++) {
    const flat = (mean / wide[i]) ** (layer.even ?? 0);
    for (let c = 0; c < 3; c++) {
      let v = ((l[i] + (px[i * 3 + c] - l[i]) * sat) * flat) / mean;
      v = v ** (layer.contrast ?? 1) * target;
      sum[c] += v / (N * N);
      colour[(k * N * N + i) * 3 + c] = toByte(v);
    }
    const bump = layer.bump ?? 1;
    const n = [(nor[i * 3] / 127.5 - 1) * bump, (nor[i * 3 + 1] / 127.5 - 1) * bump, Math.max(0.1, nor[i * 3 + 2] / 127.5 - 1)];
    const len = Math.hypot(...n);
    const [x, y] = [i % N, Math.floor(i / N)];
    const at = (k * N + y) * N * 3 + x;
    relief[at] = Math.round((n[0] / len) * 127.5 + 127.5);
    relief[at + N] = Math.round((n[1] / len) * 127.5 + 127.5);
    relief[at + 2 * N] = rough[i];
  }
  console.log(`${String(k).padStart(2)} ${layer.src.padEnd(24)} average ${sum.map((v) => v.toFixed(3)).join(' ')}`);
}
mkdirSync(OUT, { recursive: true });
const a = await sharp(colour, { raw: { width: N, height: N * LAYERS.length, channels: 3 } }).webp({ quality: 72, smartSubsample: true, effort: 6 }).toFile(`${OUT}surfaces.webp`);
const b = await sharp(relief, { raw: { width: N * 3, height: N * LAYERS.length, channels: 1 } }).webp({ quality: 62, effort: 6 }).toFile(`${OUT}relief.webp`);
console.log(`surfaces.webp ${(a.size / 1024).toFixed(0)} kB, relief.webp ${(b.size / 1024).toFixed(0)} kB`);
