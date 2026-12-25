/**
 * Satellite imagery for the landing map: a tile pyramid cut from the ESA WorldCover 2021 Sentinel-2 cloud-free
 * composite (10 m, CC BY 4.0, credited in CREDITS.md), with a height tile beside each detailed one, so the map gets
 * sharper, imagery and terrain alike, as it zooms.
 *
 * The pyramid lives in the map's own projection (km, see src/ui/landing/projection.ts): a 2048 km square centred on
 * Nepal, 512 px tiles, level L covering 2048 / 2^L km per tile.
 *   L0–L3  the whole square (context: India, Tibet, Bhutan, the Bay of Bengal), from the composite's 150 m overview
 *   L4–L6  tiles touching Nepal (province views), from its 74 and 37 m overviews (L6 ≈ 62 m per pixel)
 *   L7–L9  only around Pokhara and Kathmandu (the city views), from the 18 m overview and the full 10 m data
 * Nothing finer is made where the page can't take you. The composite leaves snow and glaciers empty (they look like
 * cloud to its mask), and the sea: empty pixels become snow in the north and sea in the south.
 * From L4 down, `{i}_{j}.h.png` holds the tile's 65 × 65 elevation grid (metres as R × 256 + G), from Terrain Tiles.
 *
 * Reads only what it needs over HTTP (overviews, or windows of the full data), decoded once into pipeline/.cache.
 * Incremental: tiles already on disk are kept; pass --force to redo them all.
 * Output: public/landing/tiles/{L}/{i}_{j}.webp (+ .h.png) and public/landing/tiles.json (the index the page loads).
 * Run: node pipeline/landing-map/build-imagery.ts [--force]
 */
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';
import { fromUrl } from 'geotiff';
import sharp from 'sharp';
import { project, unproject } from '../../src/ui/landing/projection.ts';

const OUT = new URL('../../public/landing/', import.meta.url).pathname;
const CACHE = new URL('../.cache/', import.meta.url).pathname;
const FORCE = process.argv.includes('--force');
const TILE = 512;
const GRID = 65; // height samples per tile side
const SPAN = 2048; // km, the root tile
const [CX, CZ] = project(84.15, 28.35);
const X0 = CX - SPAN / 2, Z0 = CZ - SPAN / 2;
const CONTEXT = { lon: [73, 96], lat: [18, 39] }; // where source tiles are read: the whole root square
const NEPAL = { lon: [80, 89], lat: [26, 31] }; // where the finer overviews are read
const CITIES = { pokhara: [83.985, 28.215], kathmandu: [85.33, 27.7] };
// km around a city that each fine level covers (a city view looks across the city to the mountains behind it)
const CITY_REACH = [0, 0, 0, 0, 0, 0, 0, 45, 22, 12];
const LEVELS = 9;
// Composite overview per level (4 ≈ 150 m, 3 ≈ 74 m, 2 ≈ 37 m, 1 ≈ 18 m, 0 = full 10 m), and its pixel size in km.
const OVERVIEW = [4, 4, 4, 4, 3, 2, 2, 1, 1, 0];
const SOURCE_KM = [0.15, 0.15, 0.15, 0.15, 0.074, 0.037, 0.037, 0.018, 0.018, 0.009];
// Terrain Tiles zoom for each level's height grid (z10 ≈ 135 m, z12 ≈ 34 m at Nepal's latitude).
const DEM_ZOOM = [0, 0, 0, 0, 10, 10, 10, 10, 10, 12];
const SNOW: [number, number, number] = [236, 240, 246];
const SEA: [number, number, number] = [22, 50, 76];
const MEMORY_BUDGET = 1.4e9; // bytes of decoded imagery kept in memory

const s2url = (lat: number, lon: number) =>
  `https://esa-worldcover-s2.s3.eu-central-1.amazonaws.com/rgbnir/2021/N${lat}/ESA_WorldCover_10m_2021_v200_N${lat}E${String(lon).padStart(3, '0')}_S2RGBNIR.tif`;

/** Reflectance (0–10000+) to display colour: a gentle lift, gamma and saturation, tuned by eye over Nepal. */
function tone(r: number, g: number, b: number, lat: number): [number, number, number] {
  if (r === 0 && g === 0 && b === 0) return lat >= 26.5 ? SNOW : SEA; // no data: the Himalaya's snow, or the sea
  let c = [r, g, b].map((v) => Math.min(1, (v / 10000) * 3) ** (1 / 1.6));
  const l = 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2];
  c = c.map((v) => Math.min(1, Math.max(0, l + (v - l) * 1.15)));
  return [c[0] * 255, c[1] * 255, c[2] * 255];
}

/** Network reads fail now and then over a long build: try again a few times before giving up. */
async function retry<T>(read: () => Promise<T>, tries = 8): Promise<T> {
  for (let k = 1; ; k++) {
    try {
      return await read();
    } catch (err) {
      if (k >= tries || /\b404\b/.test(String(err))) throw err;
      await new Promise((r) => setTimeout(r, Math.min(20000, 2000 * k)));
    }
  }
}

/** Decoded imagery covering a lon/lat box: RGB, `ppd` pixels per degree, top-left at (lon0, latTop). */
interface Source {
  data: Uint8Array;
  width: number;
  height: number;
  lon0: number;
  latTop: number;
  ppd: number;
}
const memory = new Map<string, Source | null>();
let held = 0;
function remember(key: string, src: Source | null): Source | null {
  memory.set(key, src);
  held += src?.data.length ?? 0;
  for (const [k, s] of memory) {
    if (held <= MEMORY_BUDGET) break;
    if (k === key) continue;
    held -= s?.data.length ?? 0;
    memory.delete(k);
  }
  return src;
}

/**
 * One composite tile (1° × 1°) at an overview, or with `window` a box of the full data inside it (pixels of the
 * full-resolution image: x0, y0, x1, y1). Cached as JPEG; a tile the composite doesn't have (404) as empty.
 */
async function source(lat: number, lon: number, overview: number, window?: [number, number, number, number]): Promise<Source | null> {
  const key = `N${lat}E${lon}-o${overview}${window ? `-w${window.join('_')}` : ''}`;
  if (memory.has(key)) {
    const s = memory.get(key)!;
    memory.delete(key); // most recently used goes last
    memory.set(key, s);
    return s;
  }
  const dir = `${CACHE}s2/`, file = `${dir}${key}.jpg`, none = `${dir}${key}.none`;
  if (existsSync(none)) return remember(key, null);
  const place = (data: Uint8Array, width: number, height: number, full: number): Source => {
    const ppd = window ? full : width;
    return { data, width, height, lon0: lon + (window ? window[0] / full : 0), latTop: lat + 1 - (window ? window[1] / full : 0), ppd };
  };
  if (existsSync(file)) {
    const { data, info } = await sharp(file).raw().toBuffer({ resolveWithObject: true });
    return remember(key, place(new Uint8Array(data), info.width, info.height, 12000));
  }
  mkdirSync(dir, { recursive: true });
  // Ask first whether the composite has this tile at all (the sea doesn't); the GeoTIFF reader can't tell a
  // missing file from a dropped connection.
  const head = await retry(() => fetch(s2url(lat, lon), { method: 'HEAD' }));
  if (head.status === 404 || head.status === 403) {
    writeFileSync(none, `HTTP ${head.status}`);
    return remember(key, null);
  }
  try {
    const image = await retry(async () => (await fromUrl(s2url(lat, lon))).getImage(overview));
    const [r, g, b] = (await retry(() => image.readRasters({ samples: [0, 1, 2], window }))) as unknown as Uint16Array[];
    const width = window ? window[2] - window[0] : image.getWidth(), height = window ? window[3] - window[1] : image.getHeight();
    const data = new Uint8Array(width * height * 3);
    for (let i = 0; i < width * height; i++) data.set(tone(r[i], g[i], b[i], lat), i * 3);
    await sharp(data, { raw: { width, height, channels: 3 } }).jpeg({ quality: 94 }).toFile(file);
    console.log(`  S2 ${key} (${width}×${height})`);
    return remember(key, place(data, width, height, image.getWidth()));
  } catch (err) {
    // Only a missing tile (404: sea, or outside the composite) is cached as empty; anything else stops the build.
    if (!/\b404\b/.test(String(err))) throw err;
    writeFileSync(none, String(err));
    return remember(key, null);
  }
}

/** Full-resolution windows around the cities (one per composite tile a city's area touches), for L9. */
async function cityWindows(): Promise<Source[]> {
  const out: Source[] = [];
  for (const [lon, lat] of Object.values(CITIES)) {
    const dLon = (CITY_REACH[LEVELS] + 4) / (111.32 * Math.cos((lat * Math.PI) / 180)), dLat = (CITY_REACH[LEVELS] + 4) / 110.57;
    const box = [lon - dLon, lat - dLat, lon + dLon, lat + dLat];
    for (let la = Math.floor(box[1]); la <= Math.floor(box[3]); la++) {
      for (let lo = Math.floor(box[0]); lo <= Math.floor(box[2]); lo++) {
        const px = (v: number) => Math.max(0, Math.min(12000, Math.round(v * 12000)));
        const w: [number, number, number, number] = [px(box[0] - lo), px(la + 1 - box[3]), px(box[2] - lo), px(la + 1 - box[1])];
        if (w[2] <= w[0] || w[3] <= w[1]) continue;
        const s = await source(la, lo, 0, w);
        if (s) out.push(s);
      }
    }
  }
  return out;
}

/**
 * A synchronous colour lookup for one output tile: fetches every source it touches first, then answers from
 * memory (nearest source pixel). Outside the context region, or where nothing was read: null.
 */
async function lookup(level: number, x0: number, z0: number, size: number) {
  const corners = [unproject(x0, z0), unproject(x0 + size, z0 + size)];
  const lons = [Math.floor(Math.min(corners[0][0], corners[1][0])), Math.floor(Math.max(corners[0][0], corners[1][0]))];
  const lats = [Math.floor(Math.min(corners[0][1], corners[1][1])), Math.floor(Math.max(corners[0][1], corners[1][1]))];
  const sources: Source[] = level === LEVELS ? await cityWindows() : [];
  for (let lat = lats[0]; lat <= lats[1]; lat++) {
    for (let lon = lons[0]; lon <= lons[1]; lon++) {
      if (lon < CONTEXT.lon[0] || lon >= CONTEXT.lon[1] || lat < CONTEXT.lat[0] || lat >= CONTEXT.lat[1]) continue;
      const fine = lon >= NEPAL.lon[0] && lon < NEPAL.lon[1] && lat >= NEPAL.lat[0] && lat < NEPAL.lat[1];
      // L9 falls back to the 18 m overview outside the city windows.
      const s = await source(lat, lon, fine ? Math.max(1, OVERVIEW[level]) : 4);
      if (s) sources.push(s);
    }
  }
  return (lon: number, lat: number): Uint8Array | null => {
    for (const s of sources) {
      const px = Math.floor((lon - s.lon0) * s.ppd), py = Math.floor((s.latTop - lat) * s.ppd);
      if (px < 0 || py < 0 || px >= s.width || py >= s.height) continue;
      const k = (py * s.width + px) * 3;
      return s.data.subarray(k, k + 3);
    }
    return null;
  };
}

// Elevation from Terrain Tiles (terrarium PNGs, Web Mercator), sharing build-terrain.ts's cache.
const demMemory = new Map<string, Uint8Array>();
async function demTile(z: number, x: number, y: number): Promise<Uint8Array> {
  const key = `${z}/${x}/${y}`;
  const hit = demMemory.get(key);
  if (hit) return hit;
  const path = `${CACHE}tiles/dem/${key}`;
  if (!existsSync(path)) {
    const buf = await retry(async () => {
      const res = await fetch(`https://s3.amazonaws.com/elevation-tiles-prod/terrarium/${key}.png`, { headers: { 'User-Agent': 'saptara-map-pipeline' } });
      if (!res.ok) throw new Error(`dem ${key}: HTTP ${res.status}`);
      return Buffer.from(await res.arrayBuffer());
    });
    mkdirSync(dirname(path), { recursive: true });
    writeFileSync(path, buf);
  }
  const data = new Uint8Array(await sharp(readFileSync(path)).removeAlpha().raw().toBuffer());
  demMemory.set(key, data);
  if (demMemory.size > 1500) demMemory.delete(demMemory.keys().next().value!);
  return data;
}
/** A synchronous bilinear elevation lookup (metres) over a lon/lat box: fetches the DEM tiles it needs first. */
async function elevations(z: number, lonMin: number, latMin: number, lonMax: number, latMax: number) {
  const n = 2 ** z;
  const fx = (lon: number) => ((lon + 180) / 360) * n * 256;
  const fy = (lat: number) => ((1 - Math.asinh(Math.tan((lat * Math.PI) / 180)) / Math.PI) / 2) * n * 256;
  const tiles = new Map<string, Uint8Array>();
  for (let ty = Math.floor((fy(latMax) - 1) / 256); ty <= Math.floor((fy(latMin) + 1) / 256); ty++) {
    for (let tx = Math.floor((fx(lonMin) - 1) / 256); tx <= Math.floor((fx(lonMax) + 1) / 256); tx++) tiles.set(`${tx},${ty}`, await demTile(z, tx, ty));
  }
  const at = (px: number, py: number) => {
    const tx = Math.floor(px / 256), ty = Math.floor(py / 256);
    const d = tiles.get(`${tx},${ty}`)!;
    const k = ((py - ty * 256) * 256 + (px - tx * 256)) * 3;
    return d[k] * 256 + d[k + 1] + d[k + 2] / 256 - 32768;
  };
  return (lon: number, lat: number) => {
    const x = fx(lon) - 0.5, y = fy(lat) - 0.5, i = Math.floor(x), j = Math.floor(y), u = x - i, v = y - j;
    return (at(i, j) * (1 - u) + at(i + 1, j) * u) * (1 - v) + (at(i, j + 1) * (1 - u) + at(i + 1, j + 1) * u) * v;
  };
}

/** The tile's elevation grid, metres, as an RGB PNG (R × 256 + G, like the page's other height files). */
async function heights(level: number, i: number, j: number): Promise<Buffer> {
  const [x0, z0, size] = tileRect(level, i, j);
  const [lonMin, latMax] = unproject(x0, z0), [lonMax, latMin] = unproject(x0 + size, z0 + size);
  const elevation = await elevations(DEM_ZOOM[level], lonMin, latMin, lonMax, latMax);
  const px = Buffer.alloc(GRID * GRID * 3);
  for (let b = 0; b < GRID; b++) {
    for (let a = 0; a < GRID; a++) {
      const [lon, lat] = unproject(x0 + (a / (GRID - 1)) * size, z0 + (b / (GRID - 1)) * size);
      const m = Math.max(0, Math.min(65535, Math.round(elevation(lon, lat))));
      px.set([m >> 8, m & 255, 0], (b * GRID + a) * 3);
    }
  }
  return sharp(px, { raw: { width: GRID, height: GRID, channels: 3 } }).png({ compressionLevel: 9 }).toBuffer();
}

// Which tiles exist: everything down to L3, then only near Nepal, then only near the cities.
const outline: [number, number][][] = JSON.parse(readFileSync(new URL('../../src/ui/landing/provinces.geo.json', import.meta.url), 'utf8')).country;
const rings = outline.map((ring) => ring.map(([lon, lat]) => project(lon, lat)));
function inNepal(x: number, z: number): boolean {
  let inside = false;
  for (const ring of rings) {
    for (let i = 0, j = ring.length - 1; i < ring.length; j = i++) {
      const [xi, zi] = ring[i], [xj, zj] = ring[j];
      if (zi > z !== zj > z && x < ((xj - xi) * (z - zi)) / (zj - zi) + xi) inside = !inside;
    }
  }
  return inside;
}
function tileRect(level: number, i: number, j: number) {
  const size = SPAN / 2 ** level;
  return [X0 + i * size, Z0 + j * size, size] as const;
}
function wanted(level: number, i: number, j: number): boolean {
  if (level <= 3) return true;
  const [x, z, size] = tileRect(level, i, j);
  if (CITY_REACH[level]) {
    const r = CITY_REACH[level];
    return Object.values(CITIES).some(([lon, lat]) => {
      const [cx, cz] = project(lon, lat);
      // The view looks north from the city's south, so reach further north than south.
      return cx + r > x && cx - r < x + size && cz + r * 0.5 > z && cz - r * 1.5 < z + size;
    });
  }
  const margin = Math.max(4, size * 0.25); // tiles just over the border stay sharp under the dimming
  for (let a = 0; a <= 6; a++) {
    for (let b = 0; b <= 6; b++) {
      if (inNepal(x - margin + ((size + 2 * margin) * a) / 6, z - margin + ((size + 2 * margin) * b) / 6)) return true;
    }
  }
  return false;
}

async function render(level: number, i: number, j: number): Promise<Buffer> {
  const [x0, z0, size] = tileRect(level, i, j);
  const k = Math.max(1, Math.min(6, Math.round(size / TILE / SOURCE_KM[level]))); // supersampling per pixel and axis
  const colour = await lookup(level, x0, z0, size);
  const out = Buffer.alloc(TILE * TILE * 3);
  for (let py = 0; py < TILE; py++) {
    for (let px = 0; px < TILE; px++) {
      let r = 0, g = 0, b = 0, n = 0;
      for (let sy = 0; sy < k; sy++) {
        for (let sx = 0; sx < k; sx++) {
          const [lon, lat] = unproject(x0 + ((px + (sx + 0.5) / k) / TILE) * size, z0 + ((py + (sy + 0.5) / k) / TILE) * size);
          const c = colour(lon, lat);
          if (!c) continue;
          r += c[0];
          g += c[1];
          b += c[2];
          n++;
        }
      }
      const o = (py * TILE + px) * 3;
      // No source tile at all: the open sea.
      if (n === 0) out.set(SEA, o);
      else out.set([r / n, g / n, b / n], o);
    }
  }
  return sharp(out, { raw: { width: TILE, height: TILE, channels: 3 } }).webp({ quality: 74, effort: 5 }).toBuffer();
}

if (FORCE) rmSync(`${OUT}tiles`, { recursive: true, force: true });
const index: Record<string, string[]> = {};
for (let level = 0; level <= LEVELS; level++) {
  const n = 2 ** level;
  const todo: [number, number][] = [];
  for (let j = 0; j < n; j++) {
    for (let i = 0; i < n; i++) {
      // A tile exists only under an existing parent, so the page can always fall back to the parent.
      if (wanted(level, i, j) && (level === 0 || index[level - 1].includes(`${i >> 1}_${j >> 1}`))) todo.push([i, j]);
    }
  }
  // Work through the tiles one composite tile at a time, so the decoded sources in memory get reused.
  const cell = ([i, j]: [number, number]) => {
    const [x, z, size] = tileRect(level, i, j);
    const [lon, lat] = unproject(x + size / 2, z + size / 2);
    return Math.floor(lat) * 1000 + Math.floor(lon);
  };
  todo.sort((a, b) => cell(a) - cell(b));
  let made = 0;
  for (const [i, j] of todo) {
    const base = `${OUT}tiles/${level}/${i}_${j}`;
    mkdirSync(dirname(base), { recursive: true });
    if (FORCE || !existsSync(`${base}.webp`)) {
      writeFileSync(`${base}.webp`, await render(level, i, j));
      made++;
    }
    if (level >= 4 && (FORCE || !existsSync(`${base}.h.png`))) writeFileSync(`${base}.h.png`, await heights(level, i, j));
  }
  index[level] = todo.map(([i, j]) => `${i}_${j}`).sort();
  console.log(`L${level}: ${todo.length} tiles (${made} new)`);
}
// Drop tiles left over from earlier builds that the index no longer lists, so they're never shipped.
for (const level of readdirSync(`${OUT}tiles`)) {
  const keep = new Set(index[level] ?? []);
  for (const f of readdirSync(`${OUT}tiles/${level}`)) if (!keep.has(f.split('.')[0])) rmSync(`${OUT}tiles/${level}/${f}`);
}
writeFileSync(
  `${OUT}tiles.json`,
  `${JSON.stringify({
    _about: 'Generated by pipeline/landing-map/build-imagery.ts. Do not edit by hand.',
    attribution: 'Imagery: ESA WorldCover 2021 Sentinel-2 composite, © ESA WorldCover project / Contains modified Copernicus Sentinel data (2021) processed by ESA WorldCover consortium (CC BY 4.0)',
    origin: [X0, Z0],
    span: SPAN,
    tile: TILE,
    grid: GRID,
    heightsFrom: 4,
    levels: index,
  })}\n`,
);
console.log(`Wrote ${OUT}tiles.json`);
