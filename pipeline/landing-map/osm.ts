// Shared helpers for the pipeline's OpenStreetMap steps. Data © OpenStreetMap contributors, ODbL 1.0.
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';

export type Pt = [number, number];

export interface OsmWay {
  type: 'way';
  id: number;
  tags?: Record<string, string>;
  geometry?: { lat: number; lon: number }[];
}
export interface OsmRelation {
  type: 'relation';
  id: number;
  tags?: Record<string, string>;
  members: { type: string; role: string; geometry?: { lat: number; lon: number }[] }[];
}

const CACHE = new URL('../.cache/osm/', import.meta.url).pathname;

/** Runs an Overpass query once and caches the answer in pipeline/.cache/osm/<name>.json. */
export async function overpass(name: string, query: string): Promise<(OsmWay | OsmRelation)[]> {
  const path = `${CACHE}${name}.json`;
  if (existsSync(path)) return JSON.parse(readFileSync(path, 'utf8')).elements;
  for (let attempt = 1; ; attempt++) {
    let problem: string;
    try {
      const res = await fetch('https://overpass-api.de/api/interpreter', {
        method: 'POST',
        headers: { 'Content-Type': 'application/x-www-form-urlencoded', 'User-Agent': 'saptara-map-pipeline' },
        body: new URLSearchParams({ data: query }),
      });
      if (res.ok) {
        const text = await res.text();
        mkdirSync(CACHE, { recursive: true });
        writeFileSync(path, text);
        return JSON.parse(text).elements;
      }
      problem = `HTTP ${res.status}`; // 429 and 504 mean the public server is busy
    } catch (err) {
      problem = String(err);
    }
    if (attempt >= 6) throw new Error(`Overpass ${name}: ${problem}`);
    console.log(`  Overpass busy (${problem}), retrying…`);
    await new Promise((r) => setTimeout(r, 20000 * attempt));
  }
}

/** Douglas–Peucker simplification of an open line. */
export function simplify(pts: Pt[], tolerance: number): Pt[] {
  if (pts.length <= 2) return pts;
  const keep = new Uint8Array(pts.length);
  keep[0] = keep[pts.length - 1] = 1;
  const stack: [number, number][] = [[0, pts.length - 1]];
  while (stack.length) {
    const [a, b] = stack.pop() as [number, number];
    const [ax, az] = pts[a], [bx, bz] = pts[b];
    const len = Math.hypot(bx - ax, bz - az) || 1;
    let worst = -1, index = -1;
    for (let i = a + 1; i < b; i++) {
      const d = Math.abs((bx - ax) * (az - pts[i][1]) - (ax - pts[i][0]) * (bz - az)) / len;
      if (d > worst) {
        worst = d;
        index = i;
      }
    }
    if (worst > tolerance) {
      keep[index] = 1;
      stack.push([a, index], [index, b]);
    }
  }
  return pts.filter((_, i) => keep[i]);
}

/** Drops a closed ring's repeated end point, so simplification treats it as one open line around the ring. */
export const openRing = (ring: Pt[]) =>
  ring.length > 1 && ring[0][0] === ring[ring.length - 1][0] && ring[0][1] === ring[ring.length - 1][1] ? ring.slice(0, -1) : ring;

export const area = (ring: Pt[]) =>
  Math.abs(ring.reduce((s, [x, z], i) => s + x * ring[(i + 1) % ring.length][1] - ring[(i + 1) % ring.length][0] * z, 0)) / 2;

/** Joins relation member ways into closed rings by matching their end points. */
export function joinRings(parts: Pt[][]): Pt[][] {
  const rings: Pt[][] = [];
  const pool = parts.map((p) => [...p]);
  while (pool.length) {
    let ring = pool.pop() as Pt[];
    for (let grown = true; grown && (ring[0][0] !== ring[ring.length - 1][0] || ring[0][1] !== ring[ring.length - 1][1]); ) {
      grown = false;
      const end = ring[ring.length - 1];
      for (let i = 0; i < pool.length; i++) {
        const p = pool[i];
        if (p[0][0] === end[0] && p[0][1] === end[1]) ring = ring.concat(p.slice(1));
        else if (p[p.length - 1][0] === end[0] && p[p.length - 1][1] === end[1]) ring = ring.concat(p.slice(0, -1).reverse());
        else continue;
        pool.splice(i, 1);
        grown = true;
        break;
      }
    }
    rings.push(ring);
  }
  return rings;
}

/** Joins open lines that share end points into longer lines (for roads split into many short ways). */
export function joinLines(parts: Pt[][]): Pt[][] {
  const key = (p: Pt) => `${p[0]},${p[1]}`;
  const ends = new Map<string, Set<number>>();
  const add = (k: string, i: number) => ends.set(k, (ends.get(k) ?? new Set()).add(i));
  parts.forEach((p, i) => {
    add(key(p[0]), i);
    add(key(p[p.length - 1]), i);
  });
  const used = new Uint8Array(parts.length);
  const take = (k: string, not: number) => {
    for (const j of ends.get(k) ?? []) if (!used[j] && j !== not) return j;
    return -1;
  };
  const lines: Pt[][] = [];
  parts.forEach((start, i) => {
    if (used[i]) return;
    used[i] = 1;
    let line = [...start];
    for (let j = take(key(line[line.length - 1]), i); j >= 0; j = take(key(line[line.length - 1]), i)) {
      used[j] = 1;
      const p = parts[j];
      line = line.concat(key(p[0]) === key(line[line.length - 1]) ? p.slice(1) : [...p].reverse().slice(1));
    }
    for (let j = take(key(line[0]), i); j >= 0; j = take(key(line[0]), i)) {
      used[j] = 1;
      const p = parts[j];
      line = (key(p[p.length - 1]) === key(line[0]) ? p.slice(0, -1) : [...p].reverse().slice(0, -1)).concat(line);
    }
    lines.push(line);
  });
  return lines;
}

/** Even-odd point-in-polygon. */
export function inside(rings: Pt[][], [x, z]: Pt): boolean {
  let hit = false;
  for (const r of rings) {
    for (let i = 0, j = r.length - 1; i < r.length; j = i++) {
      if (r[i][1] > z !== r[j][1] > z && x < ((r[j][0] - r[i][0]) * (z - r[i][1])) / (r[j][1] - r[i][1]) + r[i][0]) hit = !hit;
    }
  }
  return hit;
}
