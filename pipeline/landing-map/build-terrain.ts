// Builds the landing map's terrain: node pipeline/landing-map/build-terrain.ts
//
// Downloads (and caches in pipeline/.cache) elevation tiles, reprojects them to the landing map's projection,
// and writes compact files to public/landing/:
//   <region>-height.png   elevation in metres, packed as R * 256 + G
//   nepal-mask.png        R: province id * 32, G: distance to the nearest border, B: 255 inside Nepal
//   terrain.json          bounds, sizes and attribution, read by the browser
// The map's imagery comes from build-imagery.ts; these files give its terrain, borders and names.
//
// Source (free to use with credit, see CREDITS.md): Terrain Tiles on AWS Open Data (Mapzen/Tilezen):
// SRTM and GMTED2010 courtesy of the U.S. Geological Survey, ETOPO1 by NOAA.
import { existsSync, mkdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';
import sharp from 'sharp';
import { project } from '../../src/ui/landing/projection.ts';

interface Region {
  name: string;
  lon: [number, number];
  lat: [number, number];
  demZoom: number;
  demWidth: number;
  /** Elevation rounding in metres. Coarse steps vanish at country scale and shrink the file a lot. */
  heightStep?: number;
  /** Keep each cell's highest sample instead of the average, so distant peaks stay sharp (the game's skyline). */
  peaks?: boolean;
  /** A wider, coarser grid around a city for the game's mountain skyline (ADR 0004, 0017). */
  skyline?: Region;
}

const COUNTRY: Region = { name: 'nepal', lon: [79.4, 88.85], lat: [25.8, 31.0], demZoom: 10, demWidth: 768, heightStep: 8 };
// Coarse terrain for the region around Nepal (India, Tibet, Bhutan), under the satellite imagery's context tiles.
const CONTEXT: Region = { name: 'context', lon: [76, 93], lat: [22, 34], demZoom: 7, demWidth: 512, heightStep: 16 };
// Sharper terrain for the playable cities, loaded when the camera flies in.
const CITIES: Region[] = [
  {
    name: 'pokhara',
    lon: [83.9, 84.05],
    lat: [28.16, 28.29],
    demZoom: 13,
    demWidth: 256,
    // Dhaulagiri to Lamjung Himal, about 190 m a sample.
    skyline: { name: 'pokhara-skyline', lon: [83.4, 84.4], lat: [27.95, 28.8], demZoom: 11, demWidth: 512, peaks: true },
  },
  { name: 'kathmandu', lon: [85.26, 85.4], lat: [27.64, 27.76], demZoom: 13, demWidth: 256 },
];

const SOURCES = {
  dem: (z: number, x: number, y: number) => `https://s3.amazonaws.com/elevation-tiles-prod/terrarium/${z}/${x}/${y}.png`,
};
type Kind = keyof typeof SOURCES;

const CACHE = new URL('../.cache/tiles/', import.meta.url).pathname;
const OUT = new URL('../../public/landing/', import.meta.url).pathname;

// Web Mercator tile coordinates (fractional) for longitude/latitude.
const tileX = (lon: number, z: number) => ((lon + 180) / 360) * 2 ** z;
const tileY = (lat: number, z: number) => ((1 - Math.asinh(Math.tan((lat * Math.PI) / 180)) / Math.PI) / 2) * 2 ** z;

async function fetchTile(kind: Kind, z: number, x: number, y: number): Promise<Buffer> {
  const path = `${CACHE}${kind}/${z}/${x}/${y}`;
  if (existsSync(path)) return readFileSync(path);
  for (let attempt = 1; ; attempt++) {
    let problem: string;
    try {
      const res = await fetch(SOURCES[kind](z, x, y), { headers: { 'User-Agent': 'saptara-map-pipeline' } });
      if (res.ok) {
        const buf = Buffer.from(await res.arrayBuffer());
        mkdirSync(dirname(path), { recursive: true });
        writeFileSync(path, buf);
        return buf;
      }
      problem = `HTTP ${res.status}`;
    } catch (err) {
      problem = String(err); // dropped connections happen on long runs; retry them like server errors
    }
    if (attempt >= 5) throw new Error(`${kind} tile ${z}/${x}/${y}: ${problem}`);
    await new Promise((r) => setTimeout(r, 1000 * attempt));
  }
}

interface Mosaic {
  data: Uint8Array; // RGB
  width: number;
  height: number;
  originX: number; // global pixel coordinates of the mosaic's top-left corner
  originY: number;
}

/** Downloads and stitches the tiles covering a region. */
async function mosaic(kind: Kind, region: Region, z: number): Promise<Mosaic> {
  const x0 = Math.floor(tileX(region.lon[0], z)), x1 = Math.floor(tileX(region.lon[1], z));
  const y0 = Math.floor(tileY(region.lat[1], z)), y1 = Math.floor(tileY(region.lat[0], z));
  const cols = x1 - x0 + 1, rows = y1 - y0 + 1;
  const width = cols * 256, height = rows * 256;
  const data = new Uint8Array(width * height * 3);
  const jobs: [number, number][] = [];
  for (let y = y0; y <= y1; y++) for (let x = x0; x <= x1; x++) jobs.push([x, y]);
  let done = 0;
  const worker = async () => {
    for (let job = jobs.pop(); job; job = jobs.pop()) {
      const [x, y] = job;
      const { data: px, info } = await sharp(await fetchTile(kind, z, x, y)).removeAlpha().raw().toBuffer({ resolveWithObject: true });
      if (info.width !== 256 || info.height !== 256) throw new Error(`unexpected tile size ${info.width}x${info.height}`);
      const ox = (x - x0) * 256, oy = (y - y0) * 256;
      for (let r = 0; r < 256; r++) data.set(px.subarray(r * 768, r * 768 + 768), ((oy + r) * width + ox) * 3);
      if (++done % 50 === 0) process.stdout.write(`  ${kind} z${z}: ${done}/${cols * rows}\r`);
    }
  };
  await Promise.all(Array.from({ length: 6 }, worker));
  console.log(`  ${kind} z${z}: ${cols * rows} tiles`);
  return { data, width, height, originX: x0 * 256, originY: y0 * 256 };
}

const sizeOf = (region: Region, width: number) => {
  const [ax, az] = project(region.lon[0], region.lat[1]);
  const [bx, bz] = project(region.lon[1], region.lat[0]);
  return Math.round((width * (bz - az)) / (bx - ax));
};

/** Bilinear resample of a mosaic onto the region's equirectangular grid. `channels` picks bytes 0..n-1 of each pixel. */
function reproject(m: Mosaic, region: Region, z: number, width: number, height: number, fn: (rgb: [number, number, number]) => number[]): Float32Array[] {
  const sample: [number, number, number] = [0, 0, 0];
  let out: Float32Array[] = [];
  for (let j = 0; j < height; j++) {
    const lat = region.lat[1] - ((j + 0.5) / height) * (region.lat[1] - region.lat[0]);
    const py = tileY(lat, z) * 256 - m.originY - 0.5;
    for (let i = 0; i < width; i++) {
      const lon = region.lon[0] + ((i + 0.5) / width) * (region.lon[1] - region.lon[0]);
      const px = tileX(lon, z) * 256 - m.originX - 0.5;
      const xi = Math.max(0, Math.min(m.width - 2, Math.floor(px))), yi = Math.max(0, Math.min(m.height - 2, Math.floor(py)));
      const fx = Math.min(1, Math.max(0, px - xi)), fy = Math.min(1, Math.max(0, py - yi));
      const corners = [[0, 0, (1 - fx) * (1 - fy)], [1, 0, fx * (1 - fy)], [0, 1, (1 - fx) * fy], [1, 1, fx * fy]] as const;
      // Values are decoded per corner first (elevation packs across channels, so it can't be blended raw).
      let acc: number[] | null = null;
      for (const [dx, dy, w] of corners) {
        const o = ((yi + dy) * m.width + xi + dx) * 3;
        sample[0] = m.data[o];
        sample[1] = m.data[o + 1];
        sample[2] = m.data[o + 2];
        const v = fn(sample);
        if (!acc) acc = v.map((n) => n * w);
        else for (let c = 0; c < v.length; c++) acc[c] += v[c] * w;
      }
      if (out.length === 0) out = (acc as number[]).map(() => new Float32Array(width * height));
      (acc as number[]).forEach((n, c) => (out[c][j * width + i] = n));
    }
  }
  return out;
}

/** Area-average downsample of a single-channel grid. */
function downsample(src: Float32Array, sw: number, sh: number, dw: number, dh: number, peaks = false): Float32Array {
  const out = new Float32Array(dw * dh);
  for (let j = 0; j < dh; j++) {
    const y0 = Math.floor((j * sh) / dh), y1 = Math.max(y0 + 1, Math.floor(((j + 1) * sh) / dh));
    for (let i = 0; i < dw; i++) {
      const x0 = Math.floor((i * sw) / dw), x1 = Math.max(x0 + 1, Math.floor(((i + 1) * sw) / dw));
      let sum = 0, top = -Infinity;
      for (let y = y0; y < y1; y++) for (let x = x0; x < x1; x++) (sum += src[y * sw + x]), (top = Math.max(top, src[y * sw + x]));
      out[j * dw + i] = peaks ? top : sum / ((y1 - y0) * (x1 - x0));
    }
  }
  return out;
}



const terrarium = (p: [number, number, number]) => [p[0] * 256 + p[1] + p[2] / 256 - 32768];

/** Elevation (m) packed into an opaque RGB PNG: R * 256 + G. Browsers decode it losslessly. */
async function writeHeight(path: string, dem: Float32Array, w: number, h: number, step = 1) {
  const px = new Uint8Array(w * h * 3);
  for (let k = 0; k < w * h; k++) {
    const m = Math.max(0, Math.min(65535, Math.round(dem[k] / step) * step));
    px[k * 3] = m >> 8;
    px[k * 3 + 1] = m & 255;
  }
  await sharp(px, { raw: { width: w, height: h, channels: 3 } }).png({ compressionLevel: 9 }).toFile(path);
}

async function buildRegion(region: Region) {
  console.log(`${region.name}:`);
  const demHeight = sizeOf(region, region.demWidth);
  // Reproject at about the source resolution, then area-average down to the mesh grid.
  const demMosaic = await mosaic('dem', region, region.demZoom);
  const nativeW = Math.round((tileX(region.lon[1], region.demZoom) - tileX(region.lon[0], region.demZoom)) * 256);
  const nativeH = sizeOf(region, nativeW);
  const [demNative] = reproject(demMosaic, region, region.demZoom, nativeW, nativeH, terrarium);
  const demMesh = downsample(demNative, nativeW, nativeH, region.demWidth, demHeight, region.peaks);
  await writeHeight(`${OUT}${region.name}-height.png`, demMesh, region.demWidth, demHeight, region.heightStep);
  return { lon: region.lon, lat: region.lat, height: `${region.name}-height.png`, heightSize: [region.demWidth, demHeight] };
}

/** Province ids, borders and the country's inside, rasterized from the merged outlines. */
async function buildMask(region: Region, width: number) {
  const outlines = JSON.parse(readFileSync(new URL('../../src/ui/landing/provinces.geo.json', import.meta.url), 'utf8'));
  const content = JSON.parse(readFileSync(new URL('../../content/provinces.json', import.meta.url), 'utf8'));
  const height = sizeOf(region, width);
  const id = new Uint8Array(width * height);
  content.provinces.forEach((p: { geoId: string }, index: number) => {
    const rings: [number, number][][] = outlines.provinces[p.geoId];
    for (let j = 0; j < height; j++) {
      const lat = region.lat[1] - ((j + 0.5) / height) * (region.lat[1] - region.lat[0]);
      const xs: number[] = [];
      for (const ring of rings) {
        for (let k = 0; k < ring.length; k++) {
          const [lon0, lat0] = ring[k], [lon1, lat1] = ring[(k + 1) % ring.length];
          if (lat0 > lat === lat1 > lat) continue;
          xs.push(lon0 + ((lat - lat0) / (lat1 - lat0)) * (lon1 - lon0));
        }
      }
      xs.sort((a, b) => a - b);
      for (let k = 0; k + 1 < xs.length; k += 2) {
        const i0 = Math.ceil(((xs[k] - region.lon[0]) / (region.lon[1] - region.lon[0])) * width - 0.5);
        const i1 = Math.floor(((xs[k + 1] - region.lon[0]) / (region.lon[1] - region.lon[0])) * width - 0.5);
        for (let i = Math.max(0, i0); i <= Math.min(width - 1, i1); i++) id[j * width + i] = index + 1;
      }
    }
  });
  // Distance to the nearest border pixel (chamfer 3-4), in pixels.
  const far = 1e9;
  const dist = new Float32Array(width * height).fill(far);
  for (let j = 0; j < height; j++) {
    for (let i = 0; i < width; i++) {
      const k = j * width + i, v = id[k];
      if ((i + 1 < width && id[k + 1] !== v) || (j + 1 < height && id[k + width] !== v) || (i > 0 && id[k - 1] !== v) || (j > 0 && id[k - width] !== v)) {
        dist[k] = 0;
      }
    }
  }
  const pass = (k: number, nk: number, cost: number) => {
    if (dist[nk] + cost < dist[k]) dist[k] = dist[nk] + cost;
  };
  for (let j = 0; j < height; j++) {
    for (let i = 0; i < width; i++) {
      const k = j * width + i;
      if (i > 0) pass(k, k - 1, 3);
      if (j > 0) pass(k, k - width, 3);
      if (i > 0 && j > 0) pass(k, k - width - 1, 4);
      if (i + 1 < width && j > 0) pass(k, k - width + 1, 4);
    }
  }
  for (let j = height - 1; j >= 0; j--) {
    for (let i = width - 1; i >= 0; i--) {
      const k = j * width + i;
      if (i + 1 < width) pass(k, k + 1, 3);
      if (j + 1 < height) pass(k, k + width, 3);
      if (i + 1 < width && j + 1 < height) pass(k, k + width + 1, 4);
      if (i > 0 && j + 1 < height) pass(k, k + width - 1, 4);
    }
  }
  const px = new Uint8Array(width * height * 3);
  for (let k = 0; k < width * height; k++) {
    px[k * 3] = id[k] * 32;
    px[k * 3 + 1] = Math.min(255, Math.round((dist[k] / 3) * 32)); // 32 per pixel, so 255 ≈ 8 pixels
    px[k * 3 + 2] = id[k] ? 255 : 0;
  }
  await sharp(px, { raw: { width, height, channels: 3 } }).png({ compressionLevel: 9 }).toFile(`${OUT}nepal-mask.png`);
  return { mask: 'nepal-mask.png', maskSize: [width, height] };
}

mkdirSync(OUT, { recursive: true });
const bytes = (...files: string[]) => files.reduce((sum, f) => sum + (existsSync(OUT + f) ? statSync(OUT + f).size : 0), 0);
const countryFiles = { ...(await buildRegion(COUNTRY)), ...(await buildMask(COUNTRY, 2048)) };
const features = 'nepal-features.json'; // from build-features.ts
const context = await buildRegion(CONTEXT);
const country = { ...countryFiles, features, bytes: bytes(countryFiles.height, countryFiles.mask, features, context.height) };
const cities: Record<string, unknown> = {};
for (const city of CITIES) {
  const files = await buildRegion(city);
  const skyline = city.skyline && (await buildRegion(city.skyline));
  cities[city.name] = { ...files, bytes: bytes(files.height), ...(skyline && { skyline: { ...skyline, bytes: bytes(skyline.height) } }) };
}
writeFileSync(
  `${OUT}terrain.json`,
  `${JSON.stringify(
    {
      _about: 'Generated by pipeline/landing-map/build-terrain.ts. Do not edit by hand.',
      attribution: [
        'Elevation: Terrain Tiles (Mapzen) on AWS Open Data; SRTM and GMTED2010 courtesy of the U.S. Geological Survey; ETOPO1 by NOAA',
      ],
      country,
      context,
      cities,
    },
    null,
    2,
  )}\n`,
);
console.log(`Wrote ${OUT}`);
