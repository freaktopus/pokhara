// Builds the landing map's province outlines: node pipeline/landing-map/build-provinces.ts
//
// Source: nepali-geo-pro-max, a simplified copy of OCHA HDX cod-ab-npl (Survey Department of Nepal, CC BY-IGO),
// which follows the official 2020 map. It stores each province as its districts. Here they are merged into one
// outline per province, so the map has no hairline cracks between districts and the browser does no merging.
import { writeFileSync } from 'node:fs';
import { NEPAL_PROVINCES_GEO } from 'nepali-geo-pro-max/geo/provinces';

type Pt = readonly [number, number];
interface Edge {
  a: Pt;
  b: Pt;
  used: boolean;
}

const OUT = new URL('../../src/ui/landing/provinces.geo.json', import.meta.url);
const T_JUNCTION_TOL = 0.0002; // degrees, about 20 m: a district vertex this close to a neighbour's edge is on it
const MIN_RING_KM2 = 20; // drop slivers left by gaps or overlaps between districts

const k = (p: Pt) => `${p[0]},${p[1]}`;
const undirected = (a: Pt, b: Pt) => (k(a) < k(b) ? `${k(a)}|${k(b)}` : `${k(b)}|${k(a)}`);

function signedArea(ring: readonly Pt[]): number {
  let s = 0;
  for (let i = 0; i < ring.length; i++) {
    const [x0, y0] = ring[i];
    const [x1, y1] = ring[(i + 1) % ring.length];
    s += x0 * y1 - x1 * y0;
  }
  return s / 2;
}

/** Approximate km² of a lon/lat ring. */
function km2(ring: readonly Pt[]): number {
  const lat = ring.reduce((s, p) => s + p[1], 0) / ring.length;
  return signedArea(ring) * 111.32 * Math.cos((lat * Math.PI) / 180) * 110.57;
}

function segmentsCross(a: Pt, b: Pt, c: Pt, d: Pt): boolean {
  const side = (p: Pt, q: Pt, r: Pt) => Math.sign((q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]));
  return side(a, b, c) * side(a, b, d) < 0 && side(c, d, a) * side(c, d, b) < 0;
}

/** The simplified source has a few bow-tie twists (edge i crossing edge i+2). Cut each one out. */
function removeTinyLoops(ring: Pt[]): Pt[] {
  for (let changed = true; changed; ) {
    changed = false;
    const n = ring.length;
    for (let i = 0; i < n && n > 4; i++) {
      if (!segmentsCross(ring[i], ring[(i + 1) % n], ring[(i + 2) % n], ring[(i + 3) % n])) continue;
      const drop = new Set([(i + 1) % n, (i + 2) % n]);
      ring = ring.filter((_, j) => !drop.has(j));
      changed = true;
      break;
    }
  }
  return ring;
}

function mergeDistricts(polygons: readonly (readonly (readonly Pt[])[])[]): Pt[][] {
  // 1. Every district ring counter-clockwise, so an edge two districts share runs opposite ways in each.
  const directed: [Pt, Pt][] = [];
  for (const polygon of polygons) {
    for (const raw of polygon) {
      let ring = raw.slice(0, -1); // GeoJSON repeats the first point at the end
      if (signedArea(ring) < 0) ring = ring.reverse();
      for (let i = 0; i < ring.length; i++) directed.push([ring[i], ring[(i + 1) % ring.length]]);
    }
  }
  const count = (edges: [Pt, Pt][]) => {
    const m = new Map<string, number>();
    for (const [a, b] of edges) m.set(undirected(a, b), (m.get(undirected(a, b)) ?? 0) + 1);
    return m;
  };

  // 2. Split edges at T-junctions (a neighbour's vertex lying on the edge), so shared borders match exactly.
  const firstCount = count(directed);
  const once = directed.filter(([a, b]) => firstCount.get(undirected(a, b)) === 1);
  const vertices = new Map<string, Pt>();
  for (const [a, b] of once) vertices.set(k(a), a).set(k(b), b);
  const split: [Pt, Pt][] = [];
  for (const [a, b] of once) {
    const dx = b[0] - a[0], dy = b[1] - a[1], len2 = dx * dx + dy * dy;
    const on: [number, Pt][] = [];
    for (const v of vertices.values()) {
      const t = ((v[0] - a[0]) * dx + (v[1] - a[1]) * dy) / len2;
      if (t <= 1e-6 || t >= 1 - 1e-6) continue;
      const ex = a[0] + t * dx - v[0], ey = a[1] + t * dy - v[1];
      if (ex * ex + ey * ey < T_JUNCTION_TOL ** 2) on.push([t, v]);
    }
    on.sort((p, q) => p[0] - q[0]);
    let prev = a;
    for (const [, v] of on) {
      split.push([prev, v]);
      prev = v;
    }
    split.push([prev, b]);
  }

  // 3. Edges still seen once are the province border. Walk them head to tail, taking the leftmost turn where
  //    loops touch, so each loop comes out as a simple ring.
  const secondCount = count(split);
  const from = new Map<string, Edge[]>();
  for (const [a, b] of split) {
    if (secondCount.get(undirected(a, b)) !== 1) continue;
    const list = from.get(k(a)) ?? [];
    list.push({ a, b, used: false });
    from.set(k(a), list);
  }
  const rings: Pt[][] = [];
  for (const list of from.values()) {
    for (const first of list) {
      if (first.used) continue;
      const ring: Pt[] = [];
      for (let e: Edge | undefined = first; e && !e.used; ) {
        e.used = true;
        ring.push(e.a);
        if (k(e.b) === k(first.a)) break;
        const inX = e.b[0] - e.a[0], inY = e.b[1] - e.a[1];
        let best: Edge | undefined;
        let bestTurn = -Infinity;
        for (const c of from.get(k(e.b)) ?? []) {
          if (c.used) continue;
          const outX = c.b[0] - c.a[0], outY = c.b[1] - c.a[1];
          const turn = Math.atan2(inX * outY - inY * outX, inX * outX + inY * outY);
          if (turn > bestTurn) {
            bestTurn = turn;
            best = c;
          }
        }
        e = best;
      }
      // Keep real outlines; drop clockwise holes and slivers from gaps or overlaps between districts.
      const clean = removeTinyLoops(ring);
      if (clean.length >= 3 && km2(clean) > MIN_RING_KM2) rings.push(clean);
    }
  }
  return rings;
}

const provinces: Record<string, Pt[][]> = {};
const everyDistrict: (readonly (readonly Pt[])[])[] = [];
for (const feature of NEPAL_PROVINCES_GEO.features) {
  const g = feature.geometry;
  const polygons = g.type === 'Polygon' ? [g.coordinates] : g.coordinates;
  everyDistrict.push(...polygons);
  const rings = mergeDistricts(polygons);
  provinces[feature.properties.id] = rings;
  const area = rings.reduce((s, r) => s + km2(r), 0);
  console.log(`${feature.properties.id}: ${rings.length} ring(s), ${rings.reduce((s, r) => s + r.length, 0)} points, ${Math.round(area)} km²`);
}
// The whole country's outline: the same merge over every district at once.
const country = mergeDistricts(everyDistrict);
console.log(`country: ${country.length} ring(s), ${country.reduce((s, r) => s + r.length, 0)} points, ${Math.round(country.reduce((s, r) => s + km2(r), 0))} km²`);

writeFileSync(
  OUT,
  `${JSON.stringify({
    _about: 'Generated by pipeline/landing-map/build-provinces.ts from nepali-geo-pro-max (OCHA HDX cod-ab-npl, Survey Department of Nepal, CC BY-IGO). Do not edit by hand. Rings are [longitude, latitude], counter-clockwise.',
    provinces,
    country,
  })}\n`,
);
console.log(`Wrote ${OUT.pathname}`);
