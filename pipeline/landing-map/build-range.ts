// Builds the snow range the game shows behind Pokhara: node pipeline/landing-map/build-range.ts (after map:terrain; about a minute)
//   public/landing/pokhara-skyline-height.webp  heights from Dhaulagiri's foot to Lamjung Himal, about 120 m a sample
//   public/textures/range.webp                  the peaks at 48 m: three grey planes, one under another: the way the
//                                               ground faces (east, then south) and what it is made of, dark forest to snow
// What nobody in the valley, or in the air over it, can see is left smooth, which makes both files half as large.
//
// Sources, as in build-dawn.ts (its cache is used too): Copernicus DEM GLO-30, holes filled from SRTM; Sentinel-2's red
// band of 10 March 2024. See CREDITS.md.
import { existsSync, mkdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import { fromUrl } from 'geotiff';
import sharp from 'sharp';
import { KM_PER_DEG_LAT, KM_PER_DEG_LON } from '../../src/ui/landing/projection.ts';

const CACHE = new URL('../.cache/dem/', import.meta.url).pathname;
const ROOT = new URL('../../public/', import.meta.url).pathname;
const NAME = 'pokhara-skyline-height.webp';
const WIDE = { lon: [83.5, 84.4], lat: [28.0, 28.75], w: 720 };
/** Within `WIDE` as engine/game/src/textures.rs `peaks` has it. */
const PEAKS = { lon: [83.6, 84.35], lat: [28.3, 28.66], w: 1536, h: 832 }; // whole mips down to 24 × 13

async function cached(name: string, get: () => Promise<Uint8Array>): Promise<Buffer> {
  if (!existsSync(CACHE + name)) {
    mkdirSync(CACHE, { recursive: true });
    writeFileSync(CACHE + name, await get());
  }
  return readFileSync(CACHE + name);
}
const floats = (b: Buffer) => new Float32Array(b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength));

// ---- Heights: one arc second, 83° to 85° east, 28.95° to 28° north -------------------------------------------------
const TOP = 180, CUT = 3168, rows = 3600 - TOP, cols = 7200; // build-dawn.ts keeps rows 180 to 3168 of each tile
const dem = new Float32Array(cols * rows);
for (const [k, lon] of [83, 84].entries()) {
  const name = `Copernicus_DSM_COG_10_N28_00_E0${lon}_00_DEM`;
  const read = (from: number, to: number) => async () => {
    const image = await (await fromUrl(`https://copernicus-dem-30m.s3.amazonaws.com/${name}/${name}.tif`)).getImage();
    const [band] = (await image.readRasters({ window: [0, from, 3600, to] })) as unknown as [Float32Array];
    return new Uint8Array(band.buffer, band.byteOffset, band.byteLength);
  };
  const parts: [number, Float32Array][] = [[TOP, floats(await cached(`${name}.f32`, read(TOP, CUT)))], [CUT, floats(await cached(`${name}-south.f32`, read(CUT, 3600)))]];
  for (const [from, a] of parts) for (let r = 0; r * 3600 < a.length; r++) dem.set(a.subarray(r * 3600, (r + 1) * 3600), (from - TOP + r) * cols + k * 3600);
  // Its holes near the peaks were filled from a far coarser map: where the heights have no texture at all, take SRTM's.
  const hgt = gunzipSync(await cached(`N28E0${lon}.hgt.gz`, async () => new Uint8Array(await (await fetch(`https://s3.amazonaws.com/elevation-tiles-prod/skadi/N28/N28E0${lon}.hgt.gz`)).arrayBuffer())));
  const N = 24, w = Math.ceil(3600 / N), smooth = new Float32Array(w * Math.ceil(rows / N));
  const at = (r: number, c: number) => dem[r * cols + k * 3600 + c];
  for (let r = 1; r < rows - 1; r++) for (let c = 1; c < 3599; c++) {
    if (at(r, c) > 2600 && Math.abs(4 * at(r, c) - at(r, c - 1) - at(r, c + 1) - at(r - 1, c) - at(r + 1, c)) < 0.05) smooth[Math.floor(r / N) * w + Math.floor(c / N)] += 1 / (N * N);
  }
  const hole = (r: number, c: number) => {
    const y = Math.min(smooth.length / w - 1.001, Math.max(0, r / N - 0.5)), x = Math.min(w - 1.001, Math.max(0, c / N - 0.5));
    const j = Math.floor(y), i = Math.floor(x), t = y - j, s = x - i, v = (a: number, b: number) => Math.min(1, smooth[b * w + a] * 3);
    return (v(i, j) * (1 - s) + v(i + 1, j) * s) * (1 - t) + (v(i, j + 1) * (1 - s) + v(i + 1, j + 1) * s) * t;
  };
  for (let r = 0; r < rows; r++) for (let c = 0; c < 3600; c++) {
    const h = hole(r, c);
    if (h <= 0.05) continue;
    // Averaged: on these faces SRTM is all spikes and pits.
    let sum = 0;
    for (let b = -3; b < 4; b++) for (let a = -3; a < 4; a++) sum += hgt.readInt16BE((Math.max(0, r + TOP + b) * 3601 + Math.max(0, c + a)) * 2);
    dem[r * cols + k * 3600 + c] += (sum / 49 - at(r, c)) * Math.min(1, h);
  }
}
const row = (lat: number) => (29 - lat) * 3600 - TOP - 0.5, col = (lon: number) => (lon - 83) * 3600 - 0.5;
function height(lon: number, lat: number): number {
  const u = Math.min(cols - 1.001, Math.max(0, col(lon))), v = Math.min(rows - 1.001, Math.max(0, row(lat)));
  const i = Math.floor(u), j = Math.floor(v), s = u - i, t = v - j, o = j * cols + i;
  return (dem[o] * (1 - s) + dem[o + 1] * s) * (1 - t) + (dem[o + cols] * (1 - s) + dem[o + cols + 1] * s) * t;
}

/** A grid over a box, as wide as tall in metres, and where its samples lie. */
function grid({ lon, lat, w, h: tall }: { lon: number[]; lat: number[]; w: number; h?: number }) {
  const cell = ((lon[1] - lon[0]) * KM_PER_DEG_LON * 1000) / w, h = tall ?? Math.round(((lat[1] - lat[0]) * KM_PER_DEG_LAT * 1000) / cell);
  return { w, h, cell, lon: (i: number) => lon[0] + ((i + 0.5) / w) * (lon[1] - lon[0]), lat: (j: number) => lat[1] - ((j + 0.5) / h) * (lat[1] - lat[0]) };
}

// ---- The wide grid: each cell's highest point, so that peaks keep their shape --------------------------------------
const g = grid(WIDE), high = new Float32Array(g.w * g.h);
for (let j = 0; j < g.h; j++) for (let i = 0; i < g.w; i++) {
  let top = 0;
  for (const y of [-0.33, 0, 0.33]) for (const x of [-0.33, 0, 0.33]) top = Math.max(top, height(g.lon(i + x), g.lat(j + y)));
  high[j * g.w + i] = top;
}
// What can be seen from the valley and the air over it.
const seen = new Uint8Array(g.w * g.h);
for (const lon of [83.88, 83.95, 84.02, 84.08]) for (const lat of [28.14, 28.2, 28.25, 28.31]) for (const up of [3, 700, 2200]) {
  const x = ((lon - WIDE.lon[0]) / (WIDE.lon[1] - WIDE.lon[0])) * g.w, y = ((WIDE.lat[1] - lat) / (WIDE.lat[1] - WIDE.lat[0])) * g.h, eye = height(lon, lat) + up;
  for (let a = 0; a < 4096; a++) {
    const dx = Math.cos((a / 2048) * Math.PI), dy = Math.sin((a / 2048) * Math.PI);
    let best = -9;
    for (let d = 1; ; d += 0.7) {
      const i = Math.round(x + dx * d - 0.5), j = Math.round(y + dy * d - 0.5);
      if (i < 0 || j < 0 || i >= g.w || j >= g.h) break;
      const o = j * g.w + i, slope = (high[o] - eye) / (d * g.cell);
      if (slope > best - 0.002) seen[o] = 1;
      best = Math.max(best, slope);
    }
  }
}
const near = (i: number, j: number, n: number) => {
  for (let b = Math.max(0, j - n); b <= Math.min(g.h - 1, j + n); b++) for (let a = Math.max(0, i - n); a <= Math.min(g.w - 1, i + n); a++) if (seen[b * g.w + a]) return true;
  return false;
};
const kept = seen.map((_, o) => +near(o % g.w, Math.floor(o / g.w), 2));
console.log(`${((100 * kept.reduce((s, v) => s + v, 0)) / kept.length).toFixed(0)}% of the land is ever seen`);
{
  // The rest slopes evenly between points eight cells apart, never above the land itself.
  const px = new Uint8Array(g.w * g.h * 3), B = 8, low = (i: number, j: number) => high[Math.min(g.h - 1, j) * g.w + Math.min(g.w - 1, i)];
  for (let j = 0; j < g.h; j++) for (let i = 0; i < g.w; i++) {
    const o = j * g.w + i, a = Math.floor(i / B) * B, b = Math.floor(j / B) * B, s = (i - a) / B, t = (j - b) / B;
    const even = (low(a, b) * (1 - s) + low(a + B, b) * s) * (1 - t) + (low(a, b + B) * (1 - s) + low(a + B, b + B) * s) * t;
    const m = Math.round((kept[o] ? high[o] : even - 20) / 8) * 8;
    (px[o * 3] = m >> 8), (px[o * 3 + 1] = m & 255);
  }
  await sharp(px, { raw: { width: g.w, height: g.h, channels: 3 } }).webp({ lossless: true, effort: 6 }).toFile(`${ROOT}landing/${NAME}`);
}

// ---- The peaks up close --------------------------------------------------------------------------------------------
const SCENE = 'https://sentinel-cogs.s3.us-west-2.amazonaws.com/sentinel-s2-l2a-cogs/44/R/QS/2024/3/S2B_44RQS_20240310_0_L2A/B04.tif';
/** UTM zone 44 north, metres. */
function utm(lon: number, lat: number): [number, number] {
  const a = 6378137, f = 1 / 298.257223563, k0 = 0.9996, e2 = f * (2 - f), n = e2 / (1 - e2), rad = Math.PI / 180, p = lat * rad, l = (lon - 81) * rad;
  const N = a / Math.sqrt(1 - e2 * Math.sin(p) ** 2), T = Math.tan(p) ** 2, C = n * Math.cos(p) ** 2, A = Math.cos(p) * l;
  const M = a * ((1 - e2 / 4 - (3 * e2 ** 2) / 64) * p - ((3 * e2) / 8 + (3 * e2 ** 2) / 32) * Math.sin(2 * p) + ((15 * e2 ** 2) / 256) * Math.sin(4 * p));
  return [500000 + k0 * N * (A + ((1 - T + C) * A ** 3) / 6 + ((5 - 18 * T + T * T + 72 * C - 58 * n) * A ** 5) / 120), k0 * (M + N * Math.tan(p) * ((A * A) / 2 + ((5 - T + 9 * C + 4 * C * C) * A ** 4) / 24))];
}
const ORIGIN = [699960, 3200040];
const [x0, y1] = utm(83.76, 28.37), [x1, y0] = utm(84.15, 28.63);
const box = [x0 - ORIGIN[0], ORIGIN[1] - y0, x1 - ORIGIN[0], ORIGIN[1] - y1].map((v) => Math.round(v / 10));
const sw = box[2] - box[0], sh = box[3] - box[1];
const red = floats(await cached('s2-20240310-b04.f32', async () => {
  const [band] = (await (await (await fromUrl(SCENE)).getImage()).readRasters({ window: box })) as unknown as [Uint16Array];
  return new Uint8Array(Float32Array.from(band, (v) => Math.max(0, v - 1000) / 10000).buffer);
}));
/** The red light a spot sends back, over a cell of the picture; null outside the scene. */
function satellite(lon: number, lat: number): [number, number] {
  const [e, n] = utm(lon, lat), u = (e - ORIGIN[0]) / 10 - box[0], v = (ORIGIN[1] - n) / 10 - box[1];
  const inside = Math.min(1, Math.max(0, Math.min(u, v, sw - u, sh - v) / 150 - 0.05));
  if (inside <= 0) return [0, 0];
  let sum = 0;
  for (let b = -2; b < 3; b++) for (let a = -2; a < 3; a++) sum += red[Math.min(sh - 1, Math.max(0, Math.round(v + b))) * sw + Math.min(sw - 1, Math.max(0, Math.round(u + a)))];
  return [sum / 25, inside];
}
const hash = (i: number, j: number) => {
  let h = Math.imul(i, 374761393) + Math.imul(j, 668265263);
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  return ((h ^ (h >>> 16)) >>> 0) / 4294967296;
};
const ease = (a: number, b: number, x: number) => { const t = Math.min(1, Math.max(0, (x - a) / (b - a))); return t * t * (3 - 2 * t); };
const p = grid(PEAKS), h = new Float32Array(p.w * p.h);
for (let j = 0; j < p.h; j++) for (let i = 0; i < p.w; i++) h[j * p.w + i] = height(p.lon(i), p.lat(j));
/** Heights averaged over 2n + 1 cells each way, for hollows and ribs. */
const wide = (() => {
  const n = 7, t = new Float32Array(h.length), out = new Float32Array(h.length);
  for (const [src, dst, step] of [[h, t, 1], [t, out, p.w]] as const) for (let j = 0; j < p.h; j++) for (let i = 0; i < p.w; i++) {
    let sum = 0;
    const [at, end] = step === 1 ? [i, p.w] : [j, p.h];
    for (let k = -n; k <= n; k++) sum += src[j * p.w + i + (Math.min(end - 1, Math.max(0, at + k)) - at) * step];
    dst[j * p.w + i] = sum / (2 * n + 1);
  }
  return out;
})();
const planes = new Uint8Array(p.w * p.h * 3).fill(128);
const SUN = [(144.3 * Math.PI) / 180, (51.8 * Math.PI) / 180];
for (let j = 1; j < p.h - 1; j++) for (let i = 1; i < p.w - 1; i++) {
  const o = j * p.w + i, lon = p.lon(i), lat = p.lat(j);
  const a = Math.round(((lon - WIDE.lon[0]) / (WIDE.lon[1] - WIDE.lon[0])) * g.w - 0.5), b = Math.round(((WIDE.lat[1] - lat) / (WIDE.lat[1] - WIDE.lat[0])) * g.h - 0.5);
  if (!near(a, b, 3)) continue;
  const sx = (h[o + 1] - h[o - 1]) / (2 * p.cell), sz = (h[o + p.w] - h[o - p.w]) / (2 * p.cell), len = Math.hypot(sx, sz, 1), steep = Math.hypot(sx, sz);
  // Snow by rule (it slides off what is steep, less so higher up), then what the satellite saw, its own sun taken out.
  const holds = 1.05 + 0.5 * ease(4800, 7000, h[o]), snow = ease(4200, 5000, h[o] + (hash(i >> 1, j >> 1) - 0.5) * 300) * (1 - 0.85 * ease(holds - 0.2, holds + 0.35, steep));
  let made = 0.05 + 0.09 * ease(2700, 4000, h[o]) + 0.75 * snow;
  const [light, inside] = satellite(lon, lat);
  if (inside > 0) {
    const cos = (-sx * Math.sin(SUN[0]) * Math.cos(SUN[1]) + sz * Math.cos(SUN[0]) * Math.cos(SUN[1]) + Math.sin(SUN[1])) / len;
    made += (Math.min(0.96, Math.max(0.04, light / (0.16 + 0.92 * Math.max(0.12, cos)))) - made) * inside * ease(2900, 3500, h[o]); // clouds and spring haze lay lower down
  }
  const hollow = Math.min(1.12, Math.max(0.6, 1 + (h[o] - wide[o]) / 260));
  [-sx / len / 2 + 0.5, -sz / len / 2 + 0.5, Math.sqrt(Math.min(1, Math.max(0.01, made * hollow)))].forEach((v, k) => (planes[k * p.w * p.h + o] = Math.round(v * 255)));
}
const grey = sharp(planes, { raw: { width: p.w, height: p.h * 3, channels: 1 } });
await grey.clone().webp({ quality: 52, effort: 6 }).toFile(`${ROOT}textures/range.webp`);
if (process.argv[2]) await grey.png().toFile(process.argv[2]);
const manifest = JSON.parse(readFileSync(`${ROOT}landing/terrain.json`, 'utf8'));
manifest.cities.pokhara.skyline = { lon: WIDE.lon, lat: WIDE.lat, height: NAME, heightSize: [g.w, g.h], bytes: statSync(`${ROOT}landing/${NAME}`).size };
writeFileSync(`${ROOT}landing/terrain.json`, JSON.stringify(manifest, null, 2) + '\n');
console.log(`heights ${g.w} × ${g.h}, ${(manifest.cities.pokhara.skyline.bytes / 1024).toFixed(0)} kB; peaks ${p.w} × ${p.h}, ${(statSync(`${ROOT}textures/range.webp`).size / 1024).toFixed(0)} kB`);
