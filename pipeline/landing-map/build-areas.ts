// Builds content/areas.json, Pokhara's areas for the map's "spawn anywhere": node pipeline/landing-map/build-areas.ts
//
// The areas are Pokhara Metropolitan City's wards (OpenStreetMap boundary=administrative, admin_level=9, through the
// Overpass API, cached in pipeline/.cache/osm), clipped to the built city's box and named after the best-known
// locality inside each (OSM place nodes and named streets), plus each airport's grounds (content/airports.json) as
// an area of its own on top. Wards on the box's rim, where the city thins out, are left out. Per area: where
// "Spawn here" puts the player (on a road the game builds, public/landing/pokhara-osm.json, facing along it), and
// the spots inside it: the airport's apron, a boat stand (content/boats.json), landmarks (content/landmarks.json), the
// places' games (content/games.json), the paragliders' launch (content/paragliding.json).
// Everything in [longitude, latitude]; facing is a compass bearing in degrees.
// Data © OpenStreetMap contributors, ODbL 1.0.
import { readFileSync, writeFileSync } from 'node:fs';
import { unpackBuildings } from '../../src/core/streets.ts';
import { project, unproject } from '../../src/ui/landing/projection.ts';
import { area, inside, joinRings, openRing, overpass, simplify, type Pt } from './osm.ts';

const ROOT = new URL('../../', import.meta.url).pathname;
const OUT = `${ROOT}content/areas.json`;
const BOX = [28.175, 83.935, 28.275, 84.035]; // south, west, north, east: the built city, as build-cities.ts
type Name = { en: string; ne: string };
type Place = Name & { at: Pt };

/** The wards kept, by number: id, name, and `near`, the locality (an OSM node or street) "Spawn here" goes to. */
const WARDS: Record<number, { id: string; name: Name; near: Pt; also?: Place[] }> = {
  1: { id: 'bagar', name: { en: 'Bagar', ne: 'बगर' }, near: [83.9874, 28.2404], also: [{ en: 'Taxi Chowk', ne: 'ट्याक्सी चोक', at: [83.9882, 28.24] }] },
  2: { id: 'bindhyabasini', name: { en: 'Bindhyabasini', ne: 'विन्ध्यवासिनी' }, near: [83.9834, 28.2376], also: [{ en: 'Miruwa', ne: 'मिरुवा', at: [83.9822, 28.2404] }] },
  3: { id: 'old-bazaar', name: { en: 'Old Bazaar', ne: 'पुरानो बजार' }, near: [83.985, 28.2312], also: [{ en: 'Nadipur', ne: 'नदीपुर', at: [83.9905, 28.2336] }] },
  4: { id: 'gairapatan', name: { en: 'Gairapatan', ne: 'गैरापाटन' }, near: [83.9877, 28.2267], also: [{ en: 'Siddhartha Chowk', ne: 'सिद्धार्थ चोक', at: [83.9847, 28.2244] }] },
  5: { id: 'malepatan', name: { en: 'Malepatan', ne: 'मालेपाटन' }, near: [83.9755, 28.2129], also: [{ en: 'Zero Kilometer', ne: 'जिरो किलोमिटर', at: [83.9755, 28.2129] }] },
  6: { id: 'lakeside', name: { en: 'Lakeside', ne: 'लेकसाइड' }, near: [83.95714, 28.2106], also: [{ en: 'Baidam', ne: 'बैदाम', at: [83.9631, 28.2087] }, { en: 'Hallan Chowk', ne: 'हल्लन चोक', at: [83.9578, 28.214] }] },
  7: { id: 'pardi', name: { en: 'Pardi', ne: 'पार्दी' }, near: [83.9756, 28.1984] },
  8: { id: 'srijana-chowk', name: { en: 'Srijana Chowk', ne: 'सृजना चोक' }, near: [83.9813, 28.2115] },
  9: {
    id: 'chipledhunga',
    name: { en: 'Chipledhunga', ne: 'चिप्लेढुंगा' },
    near: [83.9879, 28.2238],
    also: [{ en: 'New Road', ne: 'न्युरोड', at: [83.9868, 28.2205] }, { en: 'Mahendrapul', ne: 'महेन्द्रपुल', at: [83.9911, 28.2232] }, { en: 'Prithvi Chowk', ne: 'पृथ्वी चोक', at: [83.9856, 28.2096] }],
  },
  10: { id: 'buddha-chowk', name: { en: 'Buddha Chowk', ne: 'बुद्ध चोक' }, near: [83.9946, 28.2062] },
  11: { id: 'matepani', name: { en: 'Matepani', ne: 'माटेपानी' }, near: [84.0065, 28.2159], also: [{ en: 'Kahun', ne: 'काहुँ', at: [84.0148, 28.238] }] },
  12: { id: 'amarsingh-chowk', name: { en: 'Amarsingh Chowk', ne: 'अमरसिंह चोक' }, near: [84.001, 28.205], also: [{ en: 'Hospital Chowk', ne: 'अस्पताल चोक', at: [83.9995, 28.2125] }] },
  13: { id: 'kundahar', name: { en: 'Kundahar', ne: 'कुँडहर' }, near: [84.0116, 28.2103] },
  14: { id: 'sagarmatha-chowk', name: { en: 'Sagarmatha Chowk', ne: 'सगरमाथा चोक' }, near: [84.008, 28.1988] },
  15: { id: 'ram-bazaar', name: { en: 'Ram Bazaar', ne: 'रामबजार' }, near: [83.9972, 28.2007], also: [{ en: 'Phulbari', ne: 'फुलबारी', at: [83.9968, 28.1822] }] },
  16: { id: 'lamachaur', name: { en: 'Lamachaur', ne: 'लामाचौर' }, near: [83.9723, 28.2615] },
  17: { id: 'damside', name: { en: 'Damside', ne: 'ड्याम साइड' }, near: [83.9704, 28.1953], also: [{ en: 'Birauta', ne: 'बिरौटा', at: [83.9715, 28.1922] }, { en: 'Chhorepatan', ne: 'छोरेपाटन', at: [83.9532, 28.1915] }] },
  18: { id: 'sarangkot', name: { en: 'Sarangkot', ne: 'सराङकोट' }, near: [83.9477, 28.2445] },
  22: { id: 'pumdi-bhumdi', name: { en: 'Pumdi Bhumdi', ne: 'पुम्दीभुम्दी' }, near: [83.9455, 28.1961] },
  25: { id: 'hemja', name: { en: 'Hemja', ne: 'हेम्जा' }, near: [83.9569, 28.263] },
};
/** Landmarks' names in Nepali (content/landmarks.json names them in English). */
const LANDMARK_NE: Record<string, string> = { 'peace-pagoda': 'विश्व शान्ति स्तूप', bindhyabasini: 'विन्ध्यवासिनी मन्दिर', sarangkot: 'सराङकोट भ्युपोइन्ट' };
/** Tal Barahi stands on its island: reached by boat, not spawned on. */
const NOT_SPOTS = new Set(['tal-barahi']);
/** The map's one-click jumps: an area, or an area's spot. */
const QUICK = ['airport-vnpk:airport', 'lakeside:boats', 'lakeside:baghchal', 'lakeside:changa', 'lakeside', 'sarangkot:paragliding', 'sarangkot:sarangkot', 'pumdi-bhumdi:peace-pagoda'];

// The city's own layers, in metres from its centre (x east, z south), as the game builds them.
const osm = JSON.parse(readFileSync(`${ROOT}public/landing/pokhara-osm.json`, 'utf8')) as { centre: Pt; buildings: number[]; roads: number[][]; water: number[][] };
const [cx, cz] = project(...osm.centre);
const local = ([lon, lat]: Pt): Pt => {
  const [x, z] = project(lon, lat);
  return [(x - cx) * 1000, (z - cz) * 1000];
};
const lonLat = ([x, z]: Pt): Pt => unproject(cx + x / 1000, cz + z / 1000).map((v) => Math.round(v * 1e6) / 1e6) as Pt;
const pairs = (r: number[], from: number): Pt[] => Array.from({ length: (r.length - from) >> 1 }, (_, k) => [r[from + 2 * k], r[from + 2 * k + 1]]);
const houses = unpackBuildings(osm.buildings).map((b) => pairs(b, 1));
const roads = osm.roads.map((r) => ({ kind: r[0], line: pairs(r, 1) }));
const water = osm.water.map((w) => pairs(w, 0));
const lake = water.reduce((a, b) => (area(b) > area(a) ? b : a));
const bearing = ([dx, dz]: Pt) => Math.round(((Math.atan2(dx, -dz) * 180) / Math.PI + 360) % 360);

// Houses in 50 m cells, to ask quickly whether a spot is clear of them.
const CELL = 50;
const cells = new Map<string, Pt[][]>();
for (const h of houses) {
  const [x, z] = h[0];
  const key = `${Math.floor(x / CELL)},${Math.floor(z / CELL)}`;
  (cells.get(key) ?? cells.set(key, []).get(key)!).push(h);
}
/** Clear of every house by `pad` metres and out of the water. */
function clear(p: Pt, pad = 4): boolean {
  if (water.some((w) => inside([w], p))) return false;
  const [i, j] = [Math.floor(p[0] / CELL), Math.floor(p[1] / CELL)];
  for (let a = i - 2; a <= i + 2; a++) {
    for (let b = j - 2; b <= j + 2; b++) {
      for (const h of cells.get(`${a},${b}`) ?? []) if (inside([h], p) || edgeDistance(h, p) < pad) return false;
    }
  }
  return true;
}
function edgeDistance(ring: Pt[], [x, z]: Pt): number {
  let best = Infinity;
  for (let i = 0, j = ring.length - 1; i < ring.length; j = i++) {
    const [ax, az] = ring[j], [bx, bz] = ring[i];
    const len = (bx - ax) ** 2 + (bz - az) ** 2 || 1;
    const t = Math.max(0, Math.min(1, ((x - ax) * (bx - ax) + (z - az) * (bz - az)) / len));
    best = Math.min(best, Math.hypot(ax + t * (bx - ax) - x, az + t * (bz - az) - z));
  }
  return best;
}

/** Sutherland–Hodgman: `ring` cut to the axis-aligned box [x0, z0, x1, z1]. */
function clipToBox(ring: Pt[], [x0, z0, x1, z1]: number[]): Pt[] {
  const edges: [(p: Pt) => boolean, (a: Pt, b: Pt) => Pt][] = [
    [(p) => p[0] >= x0, (a, b) => [x0, a[1] + ((b[1] - a[1]) * (x0 - a[0])) / (b[0] - a[0])]],
    [(p) => p[0] <= x1, (a, b) => [x1, a[1] + ((b[1] - a[1]) * (x1 - a[0])) / (b[0] - a[0])]],
    [(p) => p[1] >= z0, (a, b) => [a[0] + ((b[0] - a[0]) * (z0 - a[1])) / (b[1] - a[1]), z0]],
    [(p) => p[1] <= z1, (a, b) => [a[0] + ((b[0] - a[0]) * (z1 - a[1])) / (b[1] - a[1]), z1]],
  ];
  let out = ring;
  for (const [keep, cut] of edges) {
    const next: Pt[] = [];
    out.forEach((b, k) => {
      const a = out[(k + out.length - 1) % out.length];
      if (keep(b)) {
        if (!keep(a)) next.push(cut(a, b));
        next.push(b);
      } else if (keep(a)) next.push(cut(a, b));
    });
    out = next;
  }
  return out;
}

/** The road point nearest `near` inside `outline` (and in no area on top of it) that is clear, with the road's bearing. */
function spawnNear(near: Pt, outline: Pt[], over: Pt[][]): { at: Pt; facing: number } | null {
  const ok = (p: Pt) => inside([outline], p) && !over.some((o) => inside([o], p));
  // Main and secondary roads first, unless only a lane is anywhere near.
  for (const kinds of [[1, 2], [1, 2, 3]]) {
    let best: { at: Pt; facing: number; d: number } | null = null;
    for (const r of roads) {
      if (!kinds.includes(r.kind)) continue;
      for (let k = 0; k + 1 < r.line.length; k++) {
        const [a, b] = [r.line[k], r.line[k + 1]];
        const len = Math.hypot(b[0] - a[0], b[1] - a[1]);
        for (let s = 0; s <= len; s += 5) {
          const p: Pt = [a[0] + ((b[0] - a[0]) * s) / len, a[1] + ((b[1] - a[1]) * s) / len];
          const d = Math.hypot(p[0] - near[0], p[1] - near[1]);
          if ((!best || d < best.d) && ok(p) && clear(p, 2.5)) best = { at: p, facing: bearing([b[0] - a[0], b[1] - a[1]]), d };
        }
      }
    }
    if (best && (best.d < 400 || kinds.length === 3)) return { at: best.at, facing: best.facing };
  }
  return null;
}

/** The nearest clear spot to `at`, out from it along `facing` first, then all round; facing back toward `at`. */
function standBy(at: Pt, facing: number, from: number, ok: (p: Pt) => boolean): { at: Pt; facing: number } | null {
  for (let d = from; d <= from + 60; d += 5) {
    for (const turn of [0, 30, -30, 60, -60, 90, -90, 135, -135, 180]) {
      const a = ((facing + turn) * Math.PI) / 180;
      const p: Pt = [at[0] + Math.sin(a) * d, at[1] - Math.cos(a) * d];
      if (ok(p) && clear(p)) return { at: p, facing: bearing([at[0] - p[0], at[1] - p[1]]) };
    }
  }
  return null;
}

// ---- Wards and airports ----------------------------------------------------------------------------------------

const elements = await overpass(
  'pokhara-wards',
  `[out:json][timeout:180];
(
  relation["boundary"="administrative"]["admin_level"="9"](${BOX.join(',')});
);
out geom;`,
);
const [bx0, bz0] = local([BOX[1], BOX[2]]), [bx1, bz1] = local([BOX[3], BOX[0]]);
const outlines = new Map<number, Pt[]>();
for (const e of elements) {
  const n = Number(/(\d+)$/.exec(e.tags?.name ?? '')?.[1]);
  if (e.type !== 'relation' || !WARDS[n]) continue;
  const rings = joinRings(e.members.filter((m) => m.role === 'outer' && m.geometry).map((m) => (m.geometry ?? []).map(({ lon, lat }) => local([lon, lat]))));
  const ring = openRing(rings.reduce((a, b) => (area(b) > area(a) ? b : a)));
  outlines.set(n, simplify(clipToBox(ring, [bx0, bz0, bx1, bz1]), 6));
}
const missing = Object.keys(WARDS).filter((n) => !outlines.has(Number(n)));
if (missing.length) throw new Error(`No boundary for ward(s) ${missing.join(', ')}`);

const airportData = JSON.parse(readFileSync(`${ROOT}content/airports.json`, 'utf8')) as {
  airports: { id: string; name: Name; area: Pt[]; runways: { width: number; ends: Pt[] }[] }[];
};
const airports = airportData.airports.map((a) => {
  const ring = a.area.map(local);
  // On the apron, beside the runway on the terminal's side (engine/game/src/airport.rs lays them out the same
  // way), facing the runway.
  const [p, q] = a.runways[0].ends.map(local);
  const mid: Pt = [(p[0] + q[0]) / 2, (p[1] + q[1]) / 2];
  const len = Math.hypot(q[0] - p[0], q[1] - p[1]);
  let side: Pt = [-(q[1] - p[1]) / len, (q[0] - p[0]) / len];
  const c = ring.reduce((s, r) => [s[0] + r[0] / ring.length, s[1] + r[1] / ring.length], [0, 0]);
  if ((c[0] - mid[0]) * side[0] + (c[1] - mid[1]) * side[1] < 0) side = [-side[0], -side[1]];
  let apron: Pt | null = null;
  for (let d = a.runways[0].width / 2 + 55; d < 400 && !apron; d += 10) {
    const s: Pt = [mid[0] + side[0] * d, mid[1] + side[1] * d];
    if (inside([ring], s) && clear(s)) apron = s;
  }
  if (!apron) throw new Error(`${a.id}: no clear apron spot`);
  const spot = { kind: 'airport', id: 'airport', name: a.name, at: apron, facing: bearing([-side[0], -side[1]]) };
  return { id: `airport-${a.id}`, name: a.name, ring, spot };
});

// ---- Spots ---------------------------------------------------------------------------------------------------------

const boats = (JSON.parse(readFileSync(`${ROOT}content/boats.json`, 'utf8')) as { cities: Record<string, { stands: Pt[] }> }).cities.pokhara.stands.map(local);
/** The compass bearing from `p` to the nearest water of the lake, by rays every 5°. */
const towardLake = (p: Pt) => {
  let best = { d: Infinity, b: 0 };
  for (let b = 0; b < 360; b += 5) {
    const a = (b * Math.PI) / 180;
    for (let d = 1; d < Math.min(best.d, 150); d++) {
      if (inside([lake], [p[0] + Math.sin(a) * d, p[1] - Math.cos(a) * d])) {
        best = { d, b };
        break;
      }
    }
  }
  return best.b;
};
/** The paragliders' launch. */
const GLIDE = JSON.parse(readFileSync(`${ROOT}content/paragliding.json`, 'utf8')) as { launch: { at: Pt; facing: number } };
/** The places' games: STANDOFF metres in front of one, whoever waits there asks you to sit down (its `near`). */
const GAMES = (JSON.parse(readFileSync(`${ROOT}content/games.json`, 'utf8')) as { places: { id: string; at: Pt; facing: number; open?: boolean; short: { en: string; ne: string } }[] }).places;
const STANDOFF = 6.5;
const landmarks = (
  JSON.parse(readFileSync(`${ROOT}content/landmarks.json`, 'utf8')) as { landmarks: { id: string; city: string; name: string; at: Pt; facing: number; outline?: Pt[] }[] }
).landmarks
  .filter((l) => l.city === 'pokhara' && !NOT_SPOTS.has(l.id))
  .map((l) => {
    const at = local(l.at);
    const outline = l.outline?.map(local);
    const reach = outline ? Math.max(...outline.map((p) => Math.hypot(p[0] - at[0], p[1] - at[1]))) : 18;
    if (!LANDMARK_NE[l.id]) throw new Error(`${l.id}: no Nepali name in LANDMARK_NE`);
    return { id: l.id, name: { en: l.name, ne: LANDMARK_NE[l.id] }, at, facing: l.facing, reach };
  });

// ---- The areas -----------------------------------------------------------------------------------------------------

const round = (s: { at: Pt; facing: number }) => ({ at: lonLat(s.at), facing: s.facing });
const out = [];
for (const a of airports) {
  out.push({ id: a.id, ward: null, name: a.name, also: [], outline: a.ring.map(lonLat), label: lonLat(a.spot.at), spawn: round(a.spot), spots: [{ kind: 'airport', id: 'airport', name: a.name, ...round(a.spot) }] });
}
for (const [n, w] of Object.entries(WARDS)) {
  const outline = outlines.get(Number(n))!;
  const over = airports.map((a) => a.ring).filter((r) => r.some((p) => inside([outline], p)));
  const here = (p: Pt) => inside([outline], p) && !over.some((o) => inside([o], p));
  const near = local(w.near);
  const spawn = spawnNear(near, outline, over);
  if (!spawn) throw new Error(`${w.id}: no road to spawn on`);
  const spots = [];
  const stand = boats.filter(here).sort((a, b) => Math.hypot(a[0] - spawn.at[0], a[1] - spawn.at[1]) - Math.hypot(b[0] - spawn.at[0], b[1] - spawn.at[1]))[0];
  if (stand) {
    // Beside the rental booth (engine/game/src/boats.rs builds it on the stand), not in it: a few steps along the
    // bank, facing the water and well within reach of the boats (BOARD_REACH, 15 m).
    const f = (towardLake(stand) * Math.PI) / 180;
    const at = [4, -4].map((d): Pt => [stand[0] + Math.cos(f) * d, stand[1] + Math.sin(f) * d]).find((p) => clear(p)) ?? stand;
    spots.push({ kind: 'boats', id: 'boats', name: { en: 'Boat stand', ne: 'डुङ्गा घाट' }, at: lonLat(at), facing: towardLake(at) });
  }
  for (const l of landmarks.filter((l) => here(l.at))) {
    const s = standBy(l.at, l.facing, l.reach + 8, here);
    if (!s) throw new Error(`${l.id}: no clear spot in front`);
    spots.push({ kind: 'landmark', id: l.id, name: l.name, ...round(s) });
  }
  for (const g of GAMES.filter((g) => here(local(g.at)))) {
    const [x, z] = local(g.at), f = (g.facing * Math.PI) / 180;
    // In front of what is built there, looking at it; or behind an open game's spot, looking the way it does.
    const off = g.open ? -4 : STANDOFF;
    spots.push({ kind: 'landmark', id: g.id, name: g.short, at: lonLat([x + Math.sin(f) * off, z - Math.cos(f) * off]), facing: (g.facing + (g.open ? 0 : 180)) % 360 });
  }
  const launch = GLIDE.launch.at.map((v, k) => v - 0.00003 * [Math.sin, Math.cos][k]((GLIDE.launch.facing * Math.PI) / 180)) as Pt; // behind the mat
  if (here(local(launch))) spots.push({ kind: 'glide', id: 'paragliding', name: { en: 'Paragliding', ne: 'प्याराग्लाइडिङ' }, at: lonLat(local(launch)), facing: GLIDE.launch.facing });
  // The label sits at the outline's centre of mass, or at the spawn if that falls outside (a crescent-shaped ward).
  const c = outline.reduce((s, p) => [s[0] + p[0] / outline.length, s[1] + p[1] / outline.length], [0, 0] as Pt);
  const also = (w.also ?? []).filter((p) => {
    const ok = inside([outline], local(p.at));
    if (!ok) console.warn(`  ${p.en} is outside ward ${n} (${w.name.en}): left out`);
    return ok;
  });
  out.push({
    id: w.id,
    ward: Number(n),
    name: w.name,
    also: also.map(({ en, ne }) => ({ en, ne })),
    outline: outline.map(lonLat),
    label: lonLat(here(c) ? c : spawn.at),
    spawn: round(spawn),
    spots,
  });
  console.log(`${w.name.en}: ward ${n}, ${outline.length} outline points, ${spots.map((s) => s.id).join(', ') || 'no spots'}`);
}
for (const q of QUICK) {
  const [id, spot] = q.split(':');
  const a = out.find((x) => x.id === id);
  if (!a || (spot && !a.spots.some((s) => s.id === spot))) throw new Error(`Quick spot ${q} doesn't exist`);
}

writeFileSync(
  OUT,
  JSON.stringify(
    {
      _about:
        'Generated by pipeline/landing-map/build-areas.ts: Pokhara\'s areas for the map\'s "spawn anywhere". Wards of Pokhara Metropolitan City (OpenStreetMap admin_level 9) clipped to the built city and named after their best-known locality, and the airports\' grounds on top. outline, label and at are [longitude, latitude]; facing is a compass bearing, degrees. spawn: on a road, on the scooter; spots: on foot. quick: the map\'s one-click jumps, "area" or "area:spot". Data © OpenStreetMap contributors, ODbL 1.0.',
      city: 'pokhara',
      quick: QUICK,
      areas: out,
    },
    null,
    1,
  ).replace(/\[\s+(-?[\d.]+),\s+(-?[\d.]+)\s+\]/g, '[$1, $2]') + '\n',
);
console.log(`${out.length} areas → ${OUT}`);
