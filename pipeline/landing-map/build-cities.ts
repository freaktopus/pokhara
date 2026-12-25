// Builds each playable city's streets for the game: node pipeline/landing-map/build-cities.ts [city…] [--buildings DIR]
//
// For each city's box, fetches buildings, roads, water and the land that stays open (parks, fields, temple grounds,
// the airfield) through the Overpass API (cached in pipeline/.cache/osm), simplifies them, and writes
// public/landing/<city>-osm.json with integer metres relative to the city centre: x east, z south, in the same
// projection as the map. Where a city has them (ADR 0020), satellite footprints from Overture Maps and heights from
// Google Open Buildings 2.5D Temporal, fetched by fetch-buildings.py into DIR (default pipeline/.cache/buildings),
// fill in what OpenStreetMap is missing (buildings.ts).
// Data © OpenStreetMap contributors, ODbL 1.0; Overture Maps Foundation, ODbL 1.0; Google Open Buildings, ODbL 1.0.
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { packBuildings } from '../../src/core/streets.ts';
import { project } from '../../src/ui/landing/projection.ts';
import { area, inside, joinRings, openRing as open, overpass, simplify, type Pt } from './osm.ts';
import { bounds, centroid, dedupe, density, Grid, heightOf, infill, roadGrid, samples, seeded, segmentDistance, trimOffRoads, type Footprint, type Road } from './buildings.ts';

interface City {
  name: string;
  centre: [number, number]; // lon, lat
  box: [number, number, number, number]; // south, west, north, east
  /** The Overpass cache's name (pipeline/.cache/osm/<cache>.json). */
  cache: string;
  /** Satellite footprints and heights to merge, and areas with their own storey range (lon/lat boxes). */
  satellite?: { zones: { box: [number, number, number, number]; floors: [number, number] }[] };
}

const CITIES: City[] = [
  {
    name: 'pokhara',
    centre: [83.9601, 28.2096],
    // The valley floor's continuous city: Lakeside and Damside, the bazaars, Bagar to the north, the east bank.
    box: [28.175, 83.935, 28.275, 84.035],
    cache: 'pokhara-city',
    // Lakeside's hotel strip between the lake and the Lakeside road: 3–6 storeys.
    satellite: { zones: [{ box: [28.198, 83.952, 28.226, 83.972], floors: [3, 6] }] },
  },
  { name: 'kathmandu', centre: [85.3121, 27.7005], box: [27.693, 85.289, 27.72, 85.33], cache: 'kathmandu' },
];
const OUT = new URL('../../public/landing/', import.meta.url).pathname;
const ROAD_KIND: Record<string, number> = {
  motorway: 1, trunk: 1, primary: 1,
  secondary: 2, tertiary: 2,
  unclassified: 3, residential: 3, living_street: 3,
};
/** Open land where no row house is invented: parks, pitches, fields, woods, temple and school grounds, the airfield. */
const OPEN: Record<string, RegExp> = {
  landuse: /^(farmland|meadow|grass|forest|cemetery|religious|recreation_ground|orchard|military|village_green|allotments|plant_nursery|greenfield)$/,
  leisure: /^(park|pitch|stadium|garden|playground|golf_course|sports_centre|nature_reserve|track)$/,
  amenity: /^(place_of_worship|school|college|university|hospital|grave_yard|parking|marketplace|monastery)$/,
  aeroway: /^(aerodrome|runway|apron|taxiway)$/,
  natural: /^(wood|scrub|wetland|beach|grassland|heath|sand|bare_rock)$/,
};
const SMALL = /^(shed|garage|garages|hut|kiosk|roof|carport|toilets|cabin|greenhouse|shelter|container|service|transformer_tower|bunker)$/;

/** Satellite heights and presence on a grid in map metres (fetch-buildings.py). */
interface Raster {
  x0: number;
  z0: number;
  step: number;
  columns: number;
  rows: number;
  height: Uint8Array; // 0.25 m units
  presence: Uint8Array; // 0..255
}

function readRaster(path: string): Raster {
  const bytes = readFileSync(path);
  const nl = bytes.indexOf(10);
  const head = JSON.parse(bytes.subarray(0, nl).toString('utf8')) as Omit<Raster, 'height' | 'presence'>;
  const n = head.columns * head.rows;
  if (!(n > 0) || bytes.length !== nl + 1 + 2 * n) throw new Error(`${path}: unexpected size`);
  return { ...head, height: bytes.subarray(nl + 1, nl + 1 + n), presence: bytes.subarray(nl + 1 + n) };
}

/** Overture footprints (lon/lat outer rings) that aren't OpenStreetMap's own, from fetch-buildings.py. */
function readOverture(path: string): { ring: [number, number][]; id: number }[] {
  const feats = JSON.parse(readFileSync(path, 'utf8')) as { geometry?: { type?: string; coordinates?: unknown }; sources?: unknown }[];
  const out: { ring: [number, number][]; id: number }[] = [];
  const isRing = (r: unknown): r is [number, number][] => Array.isArray(r) && r.length >= 4 && r.every((p) => Array.isArray(p) && Number.isFinite(p[0]) && Number.isFinite(p[1]));
  feats.forEach((f, k) => {
    if (!Array.isArray(f.sources) || f.sources.includes('OpenStreetMap')) return; // we read OpenStreetMap itself
    const g = f.geometry;
    const polys = g?.type === 'Polygon' ? [g.coordinates] : g?.type === 'MultiPolygon' && Array.isArray(g.coordinates) ? g.coordinates : [];
    for (const p of polys) if (Array.isArray(p) && isRing(p[0])) out.push({ ring: p[0], id: 1_000_000_000 + k });
  });
  return out;
}

async function buildCity(city: City, dir: string) {
  console.log(`${city.name}:`);
  const [cx, cz] = project(...city.centre);
  // The detail area is a rounded rectangle inside the box whose buildings thin out toward its rim, so the city
  // fades into the country around it instead of ending in a hard line.
  const [south, west, north, east] = city.box;
  const [ex0, ez0] = project(west, north), [ex1, ez1] = project(east, south);
  const ecx = ((ex0 + ex1) / 2 - cx) * 1000, ecz = ((ez0 + ez1) / 2 - cz) * 1000;
  const erx = ((ex1 - ex0) / 2) * 1000, erz = ((ez1 - ez0) / 2) * 1000;
  const rim = ([x, z]: Pt) => (((x - ecx) / erx) ** 4 + ((z - ecz) / erz) ** 4) ** 0.25;
  const keepNear = (t: number, id: number) => t < 0.85 || (t < 1 && seeded(id + 7) > ((t - 0.85) / 0.15) ** 1.4);
  const toLocal = (lon: number, lat: number): Pt => {
    const [x, z] = project(lon, lat);
    return [(x - cx) * 1000, (z - cz) * 1000];
  };
  const local = (g: { lat: number; lon: number }[]): Pt[] => g.map(({ lon, lat }) => toLocal(lon, lat));
  const whole = (pts: Pt[]): Pt[] => pts.map(([x, z]) => [Math.round(x), Math.round(z)]);
  const bbox = city.box.join(',');
  const openLand = (key: string) => `way["${key}"~"${OPEN[key].source}"](${bbox});\n  relation["${key}"~"${OPEN[key].source}"](${bbox});`;
  const elements = await overpass(city.cache, `[out:json][timeout:600][maxsize:2000000000];
(
  way["building"](${bbox});
  way["highway"~"^(${Object.keys(ROAD_KIND).join('|')})$"](${bbox});
  way["natural"="water"](${bbox});
  relation["natural"="water"](${bbox});
  way["waterway"="riverbank"](${bbox});
  way["waterway"~"^(river|stream|canal)$"](${bbox});
  ${Object.keys(OPEN).map(openLand).join('\n  ')}
);
out geom;`);
  const mapped: Footprint[] = [], roads: Road[] = [], water: Pt[][] = [], rivers: Pt[][] = [], blocked: Pt[][] = [];
  const isOpen = (tags: Record<string, string>) => Object.entries(OPEN).some(([k, re]) => tags[k] !== undefined && re.test(tags[k]));

  for (const el of elements) {
    const tags = el.tags ?? {};
    if (el.type === 'relation') {
      const outer = joinRings(el.members.filter((m) => m.role === 'outer' && m.geometry).map((m) => local(m.geometry ?? []))).map(open);
      if (tags.natural === 'water') for (const ring of outer) if (ring.length > 2 && area(ring) > 500) water.push(whole(simplify(ring, 2)));
      if (isOpen(tags)) for (const ring of outer) if (ring.length > 2) blocked.push(ring);
      continue;
    }
    if (!el.geometry || el.geometry.length < 2) continue;
    const pts = local(el.geometry);
    if (tags.building) {
      if (tags.building === 'no' || tags.location === 'underground') continue;
      const ring = simplify(open(pts), 0.7);
      if (ring.length < 3 || area(ring) < 20 || !keepNear(rim(ring[0]), el.id)) continue;
      const levels = Number.parseFloat(tags['building:levels'] ?? '');
      const height = Number.parseFloat(tags.height ?? '');
      mapped.push({ ring, source: 'osm', id: el.id, levels: Number.isFinite(levels) ? levels : undefined, height: Number.isFinite(height) ? height : undefined, small: SMALL.test(tags.building) });
    } else if (tags.highway) {
      // Roads stop at the rim; a road that leaves and re-enters becomes separate pieces.
      let piece: Pt[] = [];
      const kind = ROAD_KIND[tags.highway] ?? 3;
      const done = () => piece.length > 1 && roads.push({ kind, line: whole(piece) });
      for (const p of simplify(pts, 1.5)) {
        if (rim(p) < 1) piece.push(p);
        else {
          done();
          piece = [];
        }
      }
      done();
    } else if (tags.waterway && tags.waterway !== 'riverbank') {
      rivers.push(pts);
    } else if (tags.natural === 'water' || tags.waterway === 'riverbank') {
      if (open(pts).length > 2 && area(open(pts)) > 500) water.push(whole(simplify(open(pts), 2)));
    } else if (isOpen(tags) && open(pts).length > 2) {
      blocked.push(open(pts));
    }
  }

  let all = mapped;
  let counts = `${mapped.length} mapped`;
  const overturePath = `${dir}/${city.name}-overture.json`, rasterPath = `${dir}/${city.name}-heights.bin`;
  const satellite = city.satellite && existsSync(overturePath) && existsSync(rasterPath);
  if (city.satellite && !satellite) console.log(`  no satellite data in ${dir}: run fetch-buildings.py (ADR 0020); OpenStreetMap only`);
  const raster = satellite ? readRaster(rasterPath) : null;
  if (satellite) {
    const found: Footprint[] = [];
    for (const f of readOverture(overturePath)) {
      const ring = simplify(open(f.ring.map(([lon, lat]) => toLocal(lon, lat))), 0.7);
      if (ring.length >= 3 && area(ring) >= 20 && keepNear(rim(centroid(ring)), f.id)) found.push({ ring, source: 'satellite', id: f.id });
    }
    const added = dedupe(mapped, found);
    counts += `, ${added.length} of ${found.length} satellite footprints added`;
    all = [...mapped, ...added];
  }

  // Off the roads and out of the water.
  const lanes = roadGrid(roads);
  const wet = new Grid<Pt[]>(200);
  for (const w of water) wet.add(bounds(w), w);
  const hits: Pt[][] = [];
  const inWater = (p: Pt) => wet.near([p[0], p[1], p[0], p[1]], hits).some((w) => inside([w], p));
  const before = all.length;
  all = all.flatMap((b) => {
    const ring = trimOffRoads(b.ring, lanes);
    return ring && !inWater(centroid(ring)) ? [{ ...b, ring }] : [];
  });
  counts += `, ${before - all.length} dropped on roads or water`;

  // Heights.
  const shore = new Grid<[Pt, Pt]>(50);
  for (const line of [...rivers, ...water.map((w) => [...w, w[0]])])
    for (let k = 0; k + 1 < line.length; k++) shore.add(bounds([line[k], line[k + 1]]).map((v, i) => v + (i < 2 ? -20 : 20)) as [number, number, number, number], [line[k], line[k + 1]]);
  const mains = roadGrid(roads.filter((r) => r.kind <= 2));
  const segs: [Pt, Pt][] = [], ways: [Pt, Pt, number][] = [];
  const zones = (city.satellite?.zones ?? []).map(({ box: [s, w, n, e], floors }) => ({ lo: toLocal(w, n), hi: toLocal(e, s), floors }));
  const cell = (p: Pt) => {
    if (!raster) return -1;
    const [x, z] = [(p[0] / 1000 + cx) * 1000 - raster.x0, (p[1] / 1000 + cz) * 1000 - raster.z0];
    const [i, j] = [Math.floor(x / raster.step), Math.floor(z / raster.step)];
    return i >= 0 && j >= 0 && i < raster.columns && j < raster.rows ? j * raster.columns + i : -1;
  };
  /** The satellite's height where it sees a building inside `ring`, and its mean presence there (0..1). */
  const measure = (ring: Pt[]): { height?: number; presence: number } => {
    const pts = samples(ring, raster?.step ?? 2);
    const heights: number[] = [];
    let presence = 0;
    for (const p of pts) {
      const k = cell(p);
      if (k < 0 || !raster) continue;
      presence += raster.presence[k] / 255;
      if (raster.presence[k] >= 128 && raster.height[k] > 0) heights.push(raster.height[k] / 4);
    }
    heights.sort((a, b) => a - b);
    // The upper quartile: 4 m cells blur a house into the lower ground and lanes around it.
    return { height: heights.length >= 3 ? heights[Math.floor(heights.length * 0.75)] : undefined, presence: presence / pts.length };
  };
  const dens = density(all.map((b) => b.ring));
  let seen = 0;
  const heights = all.map((b, k) => {
    const c = centroid(b.ring);
    const river = Math.min(30, ...b.ring.flatMap((p) => shore.near([p[0], p[1], p[0], p[1]], segs).map(([a, q]) => segmentDistance(p, a, q))));
    const frontage = mains.near([c[0] - 20, c[1] - 20, c[0] + 20, c[1] + 20], ways).some(([a, q]) => segmentDistance(c, a, q) < 20);
    const zone = zones.find((z) => c[0] >= z.lo[0] && c[0] <= z.hi[0] && c[1] >= z.lo[1] && c[1] <= z.hi[1])?.floors;
    const a = area(b.ring);
    const measured = a >= 40 ? measure(b.ring).height : undefined;
    if (measured !== undefined) seen++;
    return heightOf(b, { density: dens[k], frontage, river, zone, measured, area: a });
  });
  const storeys = new Map<number, number>();
  for (const h of heights) storeys.set(Math.round((h - 0.5) / 3), (storeys.get(Math.round((h - 0.5) / 3)) ?? 0) + 1);
  console.log(`  ${seen} heights measured; storeys ${[...storeys].sort((a, b) => a[0] - b[0]).map(([n, c]) => `${n}: ${c}`).join(', ')}`);

  // Row houses in the gaps along busy roads, only where the satellite sees buildings.
  let rows: Footprint[] = [];
  if (raster) {
    const houses = new Grid<Pt[]>(40);
    for (const b of all) houses.add(bounds(b.ring), b.ring);
    const shut = new Grid<Pt[]>(100);
    for (const r of [...blocked, ...water]) shut.add(bounds(r), r);
    const near: Pt[][] = [];
    const lane: [Pt, Pt, number][] = [];
    const fits = (ring: Pt[]) => {
      const box = bounds(ring);
      const pts = samples(ring, 1);
      if (houses.near(box, near).some((h) => h.some((p) => inside([ring], p)) || pts.some((p) => inside([h], p)))) return false;
      if (lanes.near(box, lane).some(([a, q, reach]) => [...ring, ...pts].some((p) => segmentDistance(p, a, q) < reach - 0.1))) return false;
      return !shut.near(box, near).some((r) => pts.some((p) => inside([r], p)));
    };
    const all2 = all.map((b) => b.ring);
    const around = new Grid<number>(25);
    all2.forEach((r, k) => around.add(bounds(r), k));
    const idx: number[] = [];
    const wanted = (ring: Pt[]) => {
      const c = centroid(ring);
      const neighbours = around.near([c[0] - 60, c[1] - 60, c[0] + 60, c[1] + 60], idx);
      return measure(ring).presence >= 0.4 && new Set(neighbours).size >= 12 && rim(c) < 0.85;
    };
    rows = infill(roads, fits, wanted, (ring) => houses.add(bounds(ring), ring), 2_000_000_000);
    counts += `, ${rows.length} row houses filled in`;
  }
  const rowDensity = density([...all, ...rows].map((b) => b.ring)).slice(all.length);
  const rowHeights = rows.map((b, k) => heightOf(b, { density: rowDensity[k], frontage: true, river: 30, area: area(b.ring) }));

  // Neighbours next to each other, 200 m squares row by row, so the packed steps stay small (src/core/streets.ts).
  const square = (b: number[]) => Math.floor(b[2] / 200) * 1e5 + Math.floor(b[1] / 200);
  const buildings = [...all.map((b, k) => [Math.round(heights[k]), ...whole(b.ring).flat()]), ...rows.map((b, k) => [Math.round(rowHeights[k]), ...whole(b.ring).flat()])].sort((a, b) => square(a) - square(b) || a[1] - b[1] || a[2] - b[2]);
  const credit = satellite
    ? 'Data © OpenStreetMap contributors, ODbL 1.0; buildings also from Overture Maps Foundation (ODbL 1.0) and heights from Google Open Buildings 2.5D Temporal (ODbL 1.0).'
    : 'Data © OpenStreetMap contributors, ODbL 1.0.';
  const out = { _about: `Generated by pipeline/landing-map/build-cities.ts. ${credit}`, centre: city.centre, buildings: packBuildings(buildings), roads: roads.map((r) => [r.kind, ...r.line.flat()]), water: water.map((w) => w.flat()) };
  writeFileSync(`${OUT}${city.name}-osm.json`, `${JSON.stringify(out)}\n`);
  console.log(`  ${buildings.length} buildings (${counts}), ${roads.length} roads, ${water.length} water areas`);
}

const args = process.argv.slice(2);
const flag = args.indexOf('--buildings');
const dir = flag >= 0 ? args.splice(flag, 2)[1] : new URL('../.cache/buildings', import.meta.url).pathname;
mkdirSync(OUT, { recursive: true });
for (const city of CITIES) if (!args.length || args.includes(city.name)) await buildCity(city, dir);
