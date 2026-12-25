// The whole city's buildings (spec realistic-lakeside, ADR 0020): OpenStreetMap outlines merged with satellite
// footprints, kept off the roads, given believable heights, and gaps along busy roads filled with row houses where
// the satellite data says houses stand. Pure functions in local metres (x east, z south), used by build-cities.ts.
import { area, inside, type Pt } from './osm.ts';

export interface Footprint {
  ring: Pt[];
  /** Storeys or metres from tags, when OpenStreetMap has plausible ones. */
  levels?: number;
  height?: number;
  /** Where it came from: OpenStreetMap, a satellite footprint (Overture), or invented infill. */
  source: 'osm' | 'satellite' | 'infill';
  /** A stable number for seeded choices. */
  id: number;
  /** A small kind of building (shed, garage, kiosk): one storey. */
  small?: boolean;
}

/** A road as the engine draws it: kind (1 main, 2 secondary, 3 local) and centre line. */
export interface Road {
  kind: number;
  line: Pt[];
}

/** Half the asphalt's width (engine/game/src/city.rs `road_width`), plus the raised footpath on main roads. */
export function roadReach(kind: number): number {
  const half = kind <= 1 ? 4.5 : kind === 2 ? 3.5 : 2.5;
  return kind <= 2 ? half + 2.1 : half;
}

/** How far a wall stays from the road's surface: the gap, plus up to half a metre lost rounding to whole metres. */
export const ROAD_GAP = 0.4 + 0.5;

/** Seeded number in 0..1 from an integer, the same every run. */
export function seeded(id: number): number {
  const x = Math.sin(id * 12.9898) * 43758.5453;
  return x - Math.floor(x);
}

export const centroid = (ring: Pt[]): Pt => {
  let x = 0, z = 0;
  for (const p of ring) (x += p[0]), (z += p[1]);
  return [x / ring.length, z / ring.length];
};

export function bounds(ring: Pt[]): [number, number, number, number] {
  let x0 = Infinity, z0 = Infinity, x1 = -Infinity, z1 = -Infinity;
  for (const [x, z] of ring) (x0 = Math.min(x0, x)), (z0 = Math.min(z0, z)), (x1 = Math.max(x1, x)), (z1 = Math.max(z1, z));
  return [x0, z0, x1, z1];
}

export function segmentDistance([px, pz]: Pt, [ax, az]: Pt, [bx, bz]: Pt): number {
  const dx = bx - ax, dz = bz - az;
  const t = Math.max(0, Math.min(1, ((px - ax) * dx + (pz - az) * dz) / (dx * dx + dz * dz || 1)));
  return Math.hypot(px - ax - dx * t, pz - az - dz * t);
}

/** A uniform grid of items by their bounds, for "what is near here". */
export class Grid<T> {
  private cells = new Map<number, T[]>();
  private cell: number;
  constructor(cell: number) {
    this.cell = cell;
  }
  private key = (i: number, j: number) => (i + 32768) * 65536 + (j + 32768);
  add(b: [number, number, number, number], item: T): void {
    const c = this.cell;
    for (let i = Math.floor(b[0] / c); i <= Math.floor(b[2] / c); i++)
      for (let j = Math.floor(b[1] / c); j <= Math.floor(b[3] / c); j++) {
        const k = this.key(i, j);
        const list = this.cells.get(k);
        if (list) list.push(item);
        else this.cells.set(k, [item]);
      }
  }
  /** Every item in the cells the box touches (an item may repeat). */
  near(b: [number, number, number, number], out: T[] = []): T[] {
    out.length = 0;
    const c = this.cell;
    for (let i = Math.floor(b[0] / c); i <= Math.floor(b[2] / c); i++)
      for (let j = Math.floor(b[1] / c); j <= Math.floor(b[3] / c); j++) for (const t of this.cells.get(this.key(i, j)) ?? []) out.push(t);
    return out;
  }
}

/** Points on a grid about `step` metres apart inside `ring` (its centroid at least), for overlap tests. */
export function samples(ring: Pt[], step = 1): Pt[] {
  const [x0, z0, x1, z1] = bounds(ring);
  const nx = Math.max(1, Math.round((x1 - x0) / step)), nz = Math.max(1, Math.round((z1 - z0) / step));
  const out: Pt[] = [];
  for (let i = 0; i < nx; i++)
    for (let j = 0; j < nz; j++) {
      const p: Pt = [x0 + ((i + 0.5) * (x1 - x0)) / nx, z0 + ((j + 0.5) * (z1 - z0)) / nz];
      if (inside([ring], p)) out.push(p);
    }
  if (!out.length) out.push(centroid(ring));
  return out;
}

/**
 * Satellite footprints that don't repeat a mapped building: one with more than `limit` of its area inside
 * OpenStreetMap outlines (or another satellite footprint already kept) is dropped.
 */
export function dedupe(osm: Footprint[], satellite: Footprint[], limit = 0.15): Footprint[] {
  const grid = new Grid<Pt[]>(50);
  for (const b of osm) grid.add(bounds(b.ring), b.ring);
  const kept: Footprint[] = [];
  const near: Pt[][] = [];
  for (const b of satellite) {
    const box = bounds(b.ring);
    grid.near(box, near);
    const candidates = near.filter((r) => {
      const o = bounds(r);
      return o[0] <= box[2] && o[2] >= box[0] && o[1] <= box[3] && o[3] >= box[1];
    });
    if (candidates.length) {
      const pts = samples(b.ring);
      const covered = pts.filter((p) => candidates.some((r) => inside([r], p))).length;
      if (covered > pts.length * limit) continue;
    }
    kept.push(b);
    grid.add(box, b.ring);
  }
  return kept;
}

/** `ring` with the part on the far side of the line through `a` and `b`, offset `d` toward `keep`, cut away. */
export function clipHalfPlane(ring: Pt[], a: Pt, b: Pt, d: number, keep: Pt): Pt[] {
  const len = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1;
  let nx = -(b[1] - a[1]) / len, nz = (b[0] - a[0]) / len; // a unit normal of the line
  if ((keep[0] - a[0]) * nx + (keep[1] - a[1]) * nz < 0) (nx = -nx), (nz = -nz);
  const side = (p: Pt) => (p[0] - a[0]) * nx + (p[1] - a[1]) * nz - d; // ≥ 0 is kept
  const out: Pt[] = [];
  for (let i = 0; i < ring.length; i++) {
    const p = ring[i], q = ring[(i + 1) % ring.length];
    const sp = side(p), sq = side(q);
    if (sp >= 0) out.push(p);
    if ((sp >= 0) !== (sq >= 0)) {
      const t = sp / (sp - sq);
      out.push([p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]);
    }
  }
  return out;
}

/**
 * Road segments in a grid, each with how far buildings stay from its centre line (`roadReach` plus `ROAD_GAP`).
 */
export function roadGrid(roads: Road[]): Grid<[Pt, Pt, number]> {
  const grid = new Grid<[Pt, Pt, number]>(40);
  for (const r of roads) {
    const reach = roadReach(r.kind) + ROAD_GAP;
    for (let k = 0; k + 1 < r.line.length; k++) {
      const [a, b] = [r.line[k], r.line[k + 1]];
      grid.add([Math.min(a[0], b[0]) - reach, Math.min(a[1], b[1]) - reach, Math.max(a[0], b[0]) + reach, Math.max(a[1], b[1]) + reach], [a, b, reach]);
    }
  }
  return grid;
}

/**
 * A footprint kept off the road surfaces: each road it reaches into cuts it back to `reach` from the centre line.
 * Null when the road runs through it, or when trimming leaves less than half of it (or under 15 m²).
 */
export function trimOffRoads(ring: Pt[], roads: Grid<[Pt, Pt, number]>): Pt[] | null {
  const before = area(ring);
  let out = ring;
  const near: [Pt, Pt, number][] = [];
  roads.near(bounds(ring), near);
  for (const [a, b, reach] of near) {
    if (!out.some((p) => segmentDistance(p, a, b) < reach)) continue;
    const c = centroid(out);
    if (segmentDistance(c, a, b) < reach) return null;
    out = clipHalfPlane(out, a, b, reach, c);
    if (out.length < 3) return null;
  }
  return area(out) >= Math.max(15, before * 0.5) ? out : null;
}

/** Built-up share of the ground within `radius` of each footprint (0..1), from a coarse grid of footprint areas. */
export function density(rings: Pt[][], radius = 150): number[] {
  const cell = 25;
  const sums = new Map<number, number>();
  const key = (i: number, j: number) => (i + 32768) * 65536 + (j + 32768);
  const cents = rings.map(centroid);
  rings.forEach((r, k) => {
    const [x, z] = cents[k];
    const kk = key(Math.floor(x / cell), Math.floor(z / cell));
    sums.set(kk, (sums.get(kk) ?? 0) + area(r));
  });
  const reach = Math.ceil(radius / cell);
  const disc = Math.PI * radius * radius;
  return cents.map(([x, z]) => {
    const ci = Math.floor(x / cell), cj = Math.floor(z / cell);
    let sum = 0;
    for (let i = -reach; i <= reach; i++)
      for (let j = -reach; j <= reach; j++) if ((i * i + j * j) * cell * cell <= radius * radius) sum += sums.get(key(ci + i, cj + j)) ?? 0;
    return Math.min(1, sum / disc);
  });
}

/** What a footprint's height is decided from. */
export interface Setting {
  /** Built-up share within 150 m (see `density`). */
  density: number;
  /** Faces a main or secondary road (within 20 m of its centre line). */
  frontage: boolean;
  /** Metres to the nearest river bank or water's edge. */
  river: number;
  /** A named area's storey range, such as Lakeside's hotels. */
  zone?: [number, number];
  /** Satellite-measured height in metres (median over the footprint), when there is one. */
  measured?: number;
  area: number;
}

/**
 * A footprint's height in metres. Plausible tags win; then the satellite height; otherwise a guess from where it
 * stands: dense cores 3–6 storeys, main-road frontage 2–6, outskirts 1–3, with a stable seed for variety. Houses
 * beside rivers stay low (1 storey within 6 m, 2 within 14 m), whatever the guess or the measurement says.
 */
export function heightOf(b: Footprint, s: Setting): number {
  if (b.height !== undefined && b.height >= 2.5 && b.height <= 40) return b.height; // Pokhara's tallest are about 12 storeys
  if (b.levels !== undefined && b.levels >= 1 && b.levels <= 12) return Math.round(b.levels) * 3 + 0.5;
  let [lo, hi] = s.density >= 0.4 ? [3, 6] : s.density >= 0.28 ? [2, 5] : s.density >= 0.15 ? [2, 4] : [1, 3];
  if (s.frontage) [lo, hi] = [Math.max(lo, 2), Math.min(6, hi + 1)];
  if (s.zone) [lo, hi] = [Math.max(lo, s.zone[0]), Math.max(hi, s.zone[1])];
  if (b.small || s.area < 25) [lo, hi] = [1, 1];
  else if (s.area < 40) [lo, hi] = [Math.min(lo, 2), Math.min(hi, 2)];
  // A measurement wins, but no lower than a storey under the guess: blurred 4 m cells read small houses low.
  let storeys =
    s.measured !== undefined && s.measured >= 2
      ? Math.max(lo - 1, 1, Math.min(12, Math.round((s.measured - 0.5) / 2.9)))
      : lo + Math.floor(seeded(b.id + 3) ** 1.2 * (hi - lo + 1));
  if (b.small) storeys = 1;
  if (s.river < 6) storeys = 1;
  else if (s.river < 14) storeys = Math.min(storeys, 2);
  return storeys * 3 + 0.5;
}

/**
 * Row houses along main and secondary roads where a real gap would read as fake: one after another along each
 * side of each straight stretch (keeping clear of junctions at its ends), 4–7 m wide and 8–12 m deep, each
 * placed only where `fits(ring)` (off roads, other houses, water, parks, fields and temple grounds) and
 * `wanted(ring)` (the satellite data shows buildings there). `place` hears each one as it goes, so they don't
 * overlap each other.
 */
export function infill(roads: Road[], fits: (ring: Pt[]) => boolean, wanted: (ring: Pt[]) => boolean, place: (ring: Pt[]) => void, firstId: number): Footprint[] {
  const out: Footprint[] = [];
  let id = firstId;
  for (const r of roads) {
    if (r.kind > 2) continue;
    const setback = roadReach(r.kind) + ROAD_GAP + 0.05;
    for (let k = 0; k + 1 < r.line.length; k++) {
      const [a, b] = [r.line[k], r.line[k + 1]];
      const len = Math.hypot(b[0] - a[0], b[1] - a[1]);
      const [dx, dz] = [(b[0] - a[0]) / len, (b[1] - a[1]) / len];
      for (const side of [1, -1]) {
        const [nx, nz] = [-dz * side, dx * side];
        const at = (s: number, o: number): Pt => [a[0] + dx * s + nx * o, a[1] + dz * s + nz * o];
        for (let s = 8; s + 4 < len - 8; ) {
          const w = 4 + seeded(id * 3 + 1) * 3;
          let placed = false;
          if (s + w <= len - 8) {
            for (const depth of [12, 10, 8].map((d) => d - Math.floor(seeded(id * 3 + 2) * 2))) {
              const ring: Pt[] = [at(s, setback), at(s + w, setback), at(s + w, setback + depth), at(s, setback + depth)];
              if (fits(ring) && wanted(ring)) {
                out.push({ ring, source: 'infill', id });
                place(ring);
                placed = true;
                break;
              }
            }
          }
          s += placed ? w : 1.5;
          id++;
        }
      }
    }
  }
  return out;
}
