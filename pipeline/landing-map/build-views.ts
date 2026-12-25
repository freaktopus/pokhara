// Builds the picture shown while a ride loads, Pokhara from the air: node pipeline/landing-map/build-views.ts (some minutes)
//
// The real place, seen from where an aeroplane could be: true heights with a true-colour satellite picture laid over them,
// its own sunlight and shadows kept, and the air between added. Nothing in it is made up but the sky.
//   public/landing/views/<id>.webp
//
// Sources: Copernicus DEM GLO-30, © DLR e.V. 2010-2014 and © Airbus Defence and Space GmbH 2014-2018, provided under
// COPERNICUS by the European Union and ESA. Modified Copernicus Sentinel-2 data (2024, 2025). See CREDITS.md.
import { existsSync, mkdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { fromUrl } from 'geotiff';
import sharp from 'sharp';

interface View {
  id: string;
  /** Where the camera hangs, metres above the sea, and the point it has in the middle of the picture. */
  eye: [number, number, number];
  to: [number, number];
  /** Degrees across; the slope (rise over run) at the picture's top edge. */
  fov: number;
  top: number;
  /** The colder half of the year, when the air is clear. */
  days: string;
  /** Times the picture's own brightness, and how far one sees before the air has taken half, km. */
  light?: number;
  clear?: number;
}
const VIEWS: View[] = [
  { id: 'pokhara', eye: [83.928, 28.128, 2750], to: [83.955, 28.35], fov: 52, top: 0.27, days: '2025-10-15/2025-12-20', clear: 95 },
];
const W = 1920, H = 1080, SS = 2;
const FAR = 95_000, R = 6371000 / 0.87; // Earth's radius, allowing for refraction
const CACHE = new URL('../.cache/views/', import.meta.url).pathname, OUT = new URL('../../public/landing/views/', import.meta.url).pathname;
mkdirSync(CACHE, { recursive: true });
mkdirSync(OUT, { recursive: true });
const ROUND = [2, 5, 8].flatMap((r) => Array.from({ length: 8 }, (_, k) => [Math.cos(k * 0.785 + r) * r, Math.sin(k * 0.785 + r) * r])); // 40 m each
const RAD = Math.PI / 180;
const clamp = (v: number, a = 0, b = 1) => Math.min(b, Math.max(a, v));
const smooth = (a: number, b: number, v: number) => { const k = clamp((v - a) / (b - a)); return k * k * (3 - 2 * k); };

async function kept(name: string, get: () => Promise<Uint8Array>): Promise<Buffer> {
  const path = CACHE + name;
  for (let tries = 0; !existsSync(path); tries++) {
    try {
      writeFileSync(path, await get());
    } catch (err) {
      if (tries > 12) throw err; // a slow line: once more
    }
  }
  return readFileSync(path);
}

/** Heights: one arc second, a file a degree. */
const tiles = new Map<string, Float32Array | null>();
async function heights(lon: number, lat: number): Promise<void> {
  const key = `${lat},${lon}`;
  if (tiles.has(key)) return;
  const name = `Copernicus_DSM_COG_10_N${String(lat).padStart(2, '0')}_00_E${String(lon).padStart(3, '0')}_00_DEM`;
  const b = await kept(`${name}.i16`, async () => {
    const image = await (await fromUrl(`https://copernicus-dem-30m.s3.amazonaws.com/${name}/${name}.tif`)).getImage();
    const [band] = (await image.readRasters()) as unknown as [Float32Array];
    return new Uint8Array(Uint16Array.from(band, (v) => Math.round(Math.max(0, v) * 7)).buffer);
  });
  tiles.set(key, Float32Array.from(new Uint16Array(b.buffer, b.byteOffset, b.byteLength / 2), (v) => v / 7));
}
let lastLon = -1, lastSouth = -1, here: Float32Array | null = null;
function at(col: number, row: number): number { // arc seconds east of 0°, south of 90°
  const lon = Math.floor(col / 3600), south = Math.floor(row / 3600);
  if (lon !== lastLon || south !== lastSouth) here = tiles.get(`${89 - (lastSouth = south)},${(lastLon = lon)}`) ?? null; // nearly always the one before
  return here ? here[(row - south * 3600) * 3600 + col - lon * 3600] : 0;
}
const cub = (a: number, b: number, c: number, d: number, t: number) => b + 0.5 * t * (c - a + t * (2 * a - 5 * b + 4 * c - d + t * (3 * (b - c) + d - a)));
function height(lon: number, lat: number): number {
  const u = lon * 3600 - 0.5, v = (90 - lat) * 3600 - 0.5, i = Math.floor(u), j = Math.floor(v), s = u - i, t = v - j;
  const r = (k: number) => cub(at(i - 1, k), at(i, k), at(i + 1, k), at(i + 2, k), s);
  return cub(r(j - 1), r(j), r(j + 1), r(j + 2), t);
}

/** UTM in the zone of `middle` degrees, metres. */
function utm(lon: number, lat: number, middle: number): [number, number] {
  const a = 6378137, f = 1 / 298.257223563, k0 = 0.9996, e2 = f * (2 - f), n = e2 / (1 - e2), p = lat * RAD, l = (lon - middle) * RAD;
  const N = a / Math.sqrt(1 - e2 * Math.sin(p) ** 2), T = Math.tan(p) ** 2, C = n * Math.cos(p) ** 2, A = Math.cos(p) * l;
  const M = a * ((1 - e2 / 4 - (3 * e2 ** 2) / 64) * p - ((3 * e2) / 8 + (3 * e2 ** 2) / 32) * Math.sin(2 * p) + ((15 * e2 ** 2) / 256) * Math.sin(4 * p));
  return [500000 + k0 * N * (A + ((1 - T + C) * A ** 3) / 6 + ((5 - 18 * T + T * T + 72 * C - 58 * n) * A ** 5) / 120), k0 * (M + N * Math.tan(p) * ((A * A) / 2 + ((5 - T + 9 * C + 4 * C * C) * A ** 4) / 24))];
}

/** One satellite picture: whole at 40 m, and at its full 10 m near the camera. */
interface Scene { middle: number; x: number; y: number; wide: Buffer; near: Buffer; n: [number, number, number, number] }
async function scene(id: string, href: string, zone: number, eye: [number, number], ahead: [number, number]): Promise<Scene> {
  const middle = zone * 6 - 183, tiff = await fromUrl(href, { blockSize: 1 << 20 } as object), full = await tiff.getImage();
  const [x, y] = full.getOrigin();
  // The near window: from the camera to 29 km ahead of it, with room at the sides.
  const [ex, ey] = utm(...eye, middle), c = [ex + ahead[0] * 14000 - x, y - (ey + ahead[1] * 14000)].map((v) => v / 10);
  const n = [c[0] - 1500, c[1] - 1500, c[0] + 1500, c[1] + 1500].map((v) => Math.round(clamp(v, 0, 10980))) as Scene['n'];
  // The three bands as measured: the ready-made colour picture burns snow and cloud out to one white.
  const bands = [tiff, ...(await Promise.all(['B03', 'B02'].map((b) => fromUrl(href.replace('B04', b), { blockSize: 1 << 20 } as object))))];
  const rgb = async (level: number, window?: number[]) => {
    let out = new Uint8Array(0);
    for (const [k, t] of bands.entries()) {
      const [v] = (await (await t.getImage(level)).readRasters({ window })) as unknown as [Uint16Array];
      if (!k) out = new Uint8Array(v.length * 3);
      for (let i = 0; i < v.length; i++) out[i * 3 + k] = v[i] ? Math.max(1, Math.round(255 * Math.min(1, v[i] / 12000) ** (1 / 2.2))) : 0;
    }
    return out;
  };
  const wide = await kept(`${id}-wide.b8`, () => rgb(2));
  const near = n[2] - n[0] > 50 && n[3] - n[1] > 50 ? await kept(`${id}-${n.join('-')}.b8`, () => rgb(0, n)) : Buffer.alloc(0);
  return { middle, x, y, wide, near, n };
}
const WIDE = 2745;
function pick(b: Buffer, w: number, h: number, u: number, v: number, out: Float32Array): boolean {
  const i = Math.floor(u), j = Math.floor(v);
  if (i < 0 || j < 0 || i >= w - 1 || j >= h - 1) return false;
  const s = u - i, t = v - j, o = (j * w + i) * 3;
  if (!b[o] && !b[o + 1] && !b[o + 2]) return false; // outside the swath
  for (let k = 0; k < 3; k++) out[k] = (b[o + k] * (1 - s) + b[o + 3 + k] * s) * (1 - t) + (b[o + w * 3 + k] * (1 - s) + b[o + w * 3 + 3 + k] * s) * t;
  return true;
}

const hash = (i: number, j: number) => { let h = Math.imul(i, 374761393) + Math.imul(j, 668265263); h = Math.imul(h ^ (h >>> 13), 1274126177); return ((h ^ (h >>> 16)) >>> 0) / 4294967296; };
function noise(x: number, y: number): number {
  const i = Math.floor(x), j = Math.floor(y), s = x - i, t = y - j, a = s * s * (3 - 2 * s), b = t * t * (3 - 2 * t);
  return (hash(i, j) * (1 - a) + hash(i + 1, j) * a) * (1 - b) + (hash(i, j + 1) * (1 - a) + hash(i + 1, j + 1) * a) * b;
}
const fbm = (x: number, y: number) => noise(x, y) * 0.5 + noise(x * 2.03 + 7, y * 2.03) * 0.25 + noise(x * 4.1, y * 4.1 + 3) * 0.125 + noise(x * 8.3 + 1, y * 8.3) * 0.0625;

/** Light from the kept byte: what the ground reflects, with a touch more contrast than it has. */
const line = (v: number) => ((v / 255) ** 2.2 * 1.2) ** 1.13;
async function build(v: View): Promise<void> {
  const [lon0, lat0, up0] = v.eye, mx = 111320 * Math.cos(lat0 * RAD), my = 110900;
  const az = Math.atan2((v.to[0] - lon0) * mx, (v.to[1] - lat0) * my), ahead: [number, number] = [Math.sin(az), Math.cos(az)];
  const spread = 2 * Math.tan((v.fov * RAD) / 2), tall = (spread * H) / W;
  for (const d of [0, 25, 50, 75, 95]) for (const a of [-v.fov / 2 - 2, 0, v.fov / 2 + 2]) {
    const b = az + a * RAD;
    await heights(Math.floor(lon0 + (Math.sin(b) * d * 1000) / mx), Math.floor(lat0 + (Math.cos(b) * d * 1000) / my)).catch(() => {});
  }
  // The clearest day over the middle of the picture, and one for each neighbouring sheet.
  const mid = [lon0 + (ahead[0] * 22000) / mx, lat0 + (ahead[1] * 22000) / my], [from, till] = v.days.split('/');
  const found = JSON.parse((await kept(`${v.id}-found.json`, async () => new Uint8Array(await (await fetch('https://earth-search.aws.element84.com/v1/search', {
    method: 'POST', headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ collections: ['sentinel-2-l2a'], bbox: [mid[0] - 0.45, mid[1] - 0.4, mid[0] + 0.45, mid[1] + 0.45], datetime: `${from}T00:00:00Z/${till}T00:00:00Z`, query: { 'eo:cloud_cover': { lt: 12 } }, limit: 100 }),
  })).arrayBuffer()))).toString()) as { features: { id: string; bbox: number[]; properties: Record<string, number>; assets: { visual: { href: string } } }[] };
  const best = new Map<string, (typeof found.features)[number]>();
  for (const f of found.features) {
    const sheet = f.id.split('_')[1], had = best.get(sheet), score = (g: typeof f) => g.properties['eo:cloud_cover'] + (g.properties['s2:nodata_pixel_percentage'] ?? 0);
    if (!had || score(f) < score(had)) best.set(sheet, f);
  }
  // And the next clearest days of the middle sheet, for what a cloud hides on the first.
  const scenes: Scene[] = [];
  const holds = (f: (typeof found.features)[number]) => (f.bbox[0] < mid[0] && f.bbox[2] > mid[0] && f.bbox[1] < mid[1] && f.bbox[3] > mid[1] ? 0 : 1);
  for (const f of [...best.values()].sort((a, b) => holds(a) - holds(b) || a.properties['eo:cloud_cover'] - b.properties['eo:cloud_cover']).slice(0, 6).flatMap((f, i) => (i ? [f] : [f, ...found.features.filter((g) => g !== f && g.id.split('_')[1] === f.id.split('_')[1] && (g.properties['s2:nodata_pixel_percentage'] ?? 0) < 20).sort((a, b) => a.properties['eo:cloud_cover'] - b.properties['eo:cloud_cover']).slice(0, 2)]))) {
    console.log(`  ${f.id}, ${f.properties['eo:cloud_cover'].toFixed(1)}% cloud`);
    scenes.push(await scene(f.id, f.assets.visual.href.replace('TCI', 'B04'), Number(f.id.split('_')[1].slice(0, 2)), [lon0, lat0], ahead));
  }
  const w = W * SS, h = H * SS, pic = new Float32Array(w * h * 3), rgb = new Float32Array(3), best3 = new Float32Array(3), first = new Float32Array(3), sunny = v.light ?? 1.25, clear = (v.clear ?? 80) * 1000;
  const slope = (r: number) => v.top - (r / h) * tall;
  for (let c = 0; c < w; c++) {
    const px = ((c + 0.5) / w - 0.5) * spread, dx = ahead[0] + px * ahead[1], dy = ahead[1] - px * ahead[0], len = Math.hypot(dx, dy);
    let filled = h, pd = 400, ps = -9;
    for (let d = 400; d < FAR && filled > 0; d += Math.max(5, d * 0.0005)) {
      const g = height(lon0 + (dx * d) / mx, lat0 + (dy * d) / my), s = (g - (d * len) ** 2 / (2 * R) - up0) / d;
      if (s > slope(filled)) {
        let row = filled;
        while (row > 0 && slope(row - 1) < s) row--;
        for (let r = filled - 1; r >= row; r--) {
          const k = clamp((slope(r + 0.5) - ps) / (s - ps || 1)), hd = pd + (d - pd) * k, x = dx * hd, y = dy * hd, lon = lon0 + x / mx, lat = lat0 + y / my;
          let seen = false, cloud = 0;
          for (const z of scenes) {
            const [e, n] = utm(lon, lat, z.middle), u = (e - z.x) / 10 - 0.5, q = (z.y - n) / 10 - 0.5;
            if (!(z.near.length > 0 && pick(z.near, z.n[2] - z.n[0], z.n[3] - z.n[1], u - z.n[0], q - z.n[1], rgb)) && !pick(z.wide, WIDE, WIDE, u / 4 - 0.375, q / 4 - 0.375, rgb)) continue;
            // A cloud, where there is no snow: another day's picture, or the least white of them.
            const white = Math.min(rgb[0], rgb[1], rgb[2]);
            if (!seen) {
              first.set(rgb);
              best3.set(rgb);
              // A cloud's thin edge isn't white, but there is white close by.
              let near = smooth(100, 140, white) * 2;
              if (g < 4000) for (const [a, b] of ROUND) if (pick(z.wide, WIDE, WIDE, u / 4 + a, q / 4 + b, rgb)) near += smooth(110, 150, Math.min(rgb[0], rgb[1], rgb[2])) / 4;
              cloud = clamp(near) * (1 - smooth(3600, 4000, g));
              rgb.set(first);
            }
            else if (white < Math.min(best3[0], best3[1], best3[2])) best3.set(rgb);
            seen = true;
            if (!cloud) break;
          }
          const e = 35, hx = (height(lon + e / mx, lat) - height(lon - e / mx, lat)) / (2 * e), hy = (height(lon, lat + e / my) - height(lon, lat - e / my)) / (2 * e), steep = Math.hypot(hx, hy);
          for (let k = 0; k < 3; k++) rgb[k] = first[k] + (best3[k] - first[k]) * cloud; // softly, so no cloud leaves its outline
          let [cr, cg, cb] = seen ? [line(rgb[0]), line(rgb[1]), line(rgb[2])] : g > 5200 ? [0.55, 0.60, 0.68] : [0.06, 0.075, 0.05];
          // Finer than the satellite sees: crowns, stones and drifts, by how near they are.
          const near = 1 - smooth(9000, 26000, hd), bright = (cr + cg + cb) / 3;
          const grain = (noise(x / 9, y / 9) * 0.5 + noise(x / 4.1, y / 4.1) * 0.3 + noise(x / 21, y / 21) * 0.2 - 0.5) * near * (bright > 0.35 ? 0.16 : 0.45);
          const lit = sunny * (1 + grain);
          const water = steep < 0.012 && cb >= cr * 0.95 && bright < 0.085 ? 1 : 0;
          const more = 1.06; // the satellite looks through all the air there is, which greys it
          cr = Math.max(0, bright + (cr - bright) * more) * lit; cg = Math.max(0, bright + (cg - bright) * more) * lit; cb = Math.max(0, bright + (cb - bright) * more) * lit;
          if (water) {
            const f = 0.1 + 0.55 * (1 - clamp(-s / 0.5)) ** 3; // the lower one looks across it, the more sky it holds
            cr = cr * (1 - f) + 0.20 * f; cg = cg * (1 - f) + 0.40 * f; cb = cb * (1 - f) + 0.62 * f;
          }
          // The air: thin high up, thick in the valleys, and bluer than it is bright.
          const low = Math.exp(-Math.max(0, (g + up0) / 2 - 1500) / 4200), gone = 1 - Math.exp((-hd * len * 0.69 * (0.45 + 0.9 * low)) / clear);
          const o = (r * w + c) * 3;
          pic[o] = cr * (1 - gone * 1.0) + 0.30 * gone; pic[o + 1] = cg * (1 - gone * 0.97) + 0.45 * gone; pic[o + 2] = cb * (1 - gone * 0.92) + 0.68 * gone;
        }
        filled = row;
      }
      pd = d;
      ps = s;
    }
    for (let r = 0; r < filled; r++) {
      const s = slope(r + 0.5), y = clamp((s + 0.03) / 0.34), o = (r * w + c) * 3, k = y ** 0.62;
      let sr = 0.50 + (0.045 - 0.50) * k, sg = 0.66 + (0.17 - 0.66) * k, sb = 0.84 + (0.50 - 0.84) * k;
      // High, thin cloud, drawn out along the horizon.
      const a = px / (s + 0.14), b = 1 / (s + 0.14), n = fbm(a * 2.2 + 40 + fbm(a * 5, b * 9) * 1.4, b * 3.4 + v.fov), cover = smooth(0.5, 0.86, n) * 0.42 * smooth(0, 0.05, s);
      sr += (0.92 - sr) * cover; sg += (0.94 - sg) * cover; sb += (0.97 - sb) * cover;
      pic[o] = sr; pic[o + 1] = sg; pic[o + 2] = sb;
    }
    if (c % 384 === 0) process.stdout.write(`  ${Math.round((c / w) * 100)}%\r`);
  }
  const out = Buffer.alloc(W * H * 3), tone = (x: number) => { const y = clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14)); return Math.round(255 * y ** (1 / 2.2)); };
  for (let r = 0; r < H; r++) for (let c = 0; c < W; c++) for (let k = 0; k < 3; k++) {
    let sum = 0;
    for (let a = 0; a < SS; a++) for (let b = 0; b < SS; b++) sum += pic[((r * SS + a) * w + c * SS + b) * 3 + k];
    const x = tone((sum / SS / SS) * 1.08) / 255;
    out[(r * W + c) * 3 + k] = Math.round(255 * (x + 0.24 * x * (1 - x) * (2 * x - 1) * 1.6)); // a little more depth
  }
  const path = `${OUT}${v.id}.webp`;
  await sharp(out, { raw: { width: W, height: H, channels: 3 } }).sharpen({ sigma: 0.7 }).webp({ quality: 80, effort: 6 }).toFile(path);
  console.log(`${v.id}.webp ${(statSync(path).size / 1024).toFixed(0)} kB`);
}
const only = process.argv.slice(2);
for (const v of VIEWS) if (!only.length || only.includes(v.id)) await build(v);
