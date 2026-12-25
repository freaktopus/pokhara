// The map while playing: a round radar in the corner that turns with the rider, and the whole city on M, north up. Both
// are the same chart (chart.ts), drawn from the OpenStreetMap layers the engine builds the city from, in the ground's
// metres (x east, z south), so they match the streets exactly. On the full map a click picks a place's sign or the
// area under it, whose card (areas.ts) offers to go there or to set a waypoint; a right click or a long press sets the
// waypoint at once. It gets a route along the roads (A* over a graph built from the road lines) on both maps.

import { FRIEND, INK, NAME, PAPER, QUIET, ROUTE, WATER_INK, YOU, createChart, drawSign, halo, type MapData, type Sign } from './chart';
import { capture } from './touch';

export type { MapData } from './chart';

/** A named place on the map, in the ground's metres. */
export interface MapPlace {
  name: string;
  at: [number, number];
  sign: Sign;
  /** Named before the others where names would overlap. */
  first?: boolean;
}

/** Another player in this world, in the ground's metres. */
export interface Friend {
  name: string;
  x: number;
  z: number;
}

/** An area of the city for the full map, in the ground's metres: its outline [x, z, …], name and label's place;
 *  `first` names it before the others (an airport's small grounds). */
export interface MapArea {
  ring: Float32Array;
  name: string;
  label: [number, number];
  first?: boolean;
}

/** The map's words, in the player's language. */
export interface MapText {
  north: string;
  lake: string;
  credit: string;
  metres: string;
  km: string;
}

const TILE_M = 384; // metres per cached radar tile
const TILE_PX = 320;
const RADAR_M = 220; // metres from the rider to the radar's rim
const CACHE = 24; // tiles kept, about 10 MB
const SNAP_M = 2; // road points this close are one junction
const OFF_ROUTE_M = 30; // straying this far from the route finds a new one
const ARRIVED_M = 20; // this close to the waypoint, it's reached

/**
 * Where a point `dx`, `dz` metres from the rider lands on a radar turned so the rider's heading points up, in
 * radar pixels from its centre. Heading 0 faces north (-z) and grows turning left, as in the engine. This is the
 * same turn as `ctx.rotate(heading)`.
 */
export function radarPoint(dx: number, dz: number, heading: number, pxPerM: number): [number, number] {
  const c = Math.cos(heading), s = Math.sin(heading);
  return [(dx * c - dz * s) * pxPerM, (dx * s + dz * c) * pxPerM];
}

/** A distance the way a satnav reads it: "850 m", "1.2 km", "12 km". */
export function formatDistance(m: number, metres = 'm', km = 'km'): string {
  if (Math.round(m / 10) * 10 < 1000) return `${Math.round(m / 10) * 10} ${metres}`;
  return `${m < 9950 ? (m / 1000).toFixed(1) : Math.round(m / 1000)} ${km}`;
}

/** The roads as a graph: nodes where roads meet or bend, linked along the roads. */
export interface RoadGraph {
  /** Node positions, [x, z, x, z, …]. */
  at: number[];
  /** Each node's neighbours. */
  links: number[][];
}

/** How far along the segment a→b (0–1) the point nearest to `x`, `z` lies. */
function along(ax: number, az: number, bx: number, bz: number, x: number, z: number): number {
  const dx = bx - ax, dz = bz - az, l = dx * dx + dz * dz;
  return l ? Math.min(1, Math.max(0, ((x - ax) * dx + (z - az) * dz) / l)) : 0;
}

const cellKey = (cx: number, cz: number) => cx * 1e6 + cz; // unique while |cz| < 500 000 cells

/**
 * Builds the road graph from road polylines ([x, z, …] each). Points within `snap` metres become one node. The map
 * pipeline simplifies lines, which drops the shared point where one road meets another's middle, so a road that
 * ends on, passes within `snap` of, or crosses another road's segment joins it there too.
 */
// shortcut: crossing lines always join, so a bridge meets the road under it; fine for Pokhara's flat streets, upgrade with OSM bridge/layer tags.
export function buildGraph(lines: ArrayLike<number>[], snap = SNAP_M): RoadGraph {
  const CELL = 32;
  // Every segment as (line, first coordinate), filed under each grid cell its box (grown by `snap`) touches.
  const segLine: number[] = [], segAt: number[] = [];
  const cells = new Map<number, number[]>();
  const eachCell = (s: number, fn: (key: number) => void) => {
    const p = lines[segLine[s]], k = segAt[s];
    const x0 = Math.floor((Math.min(p[k], p[k + 2]) - snap) / CELL), x1 = Math.floor((Math.max(p[k], p[k + 2]) + snap) / CELL);
    const z0 = Math.floor((Math.min(p[k + 1], p[k + 3]) - snap) / CELL), z1 = Math.floor((Math.max(p[k + 1], p[k + 3]) + snap) / CELL);
    for (let cx = x0; cx <= x1; cx++) for (let cz = z0; cz <= z1; cz++) fn(cellKey(cx, cz));
  };
  lines.forEach((p, l) => {
    for (let k = 0; k + 3 < p.length; k += 2) {
      segLine.push(l);
      segAt.push(k);
      const s = segLine.length - 1;
      eachCell(s, (key) => (cells.get(key) ?? cells.set(key, []).get(key)!).push(s));
    }
  });
  // Where each segment meets another road between its ends, as fractions along it.
  const cuts: number[][] = segLine.map(() => []);
  const seen = new Int32Array(segLine.length).fill(-1);
  for (let s = 0; s < segLine.length; s++) {
    const p = lines[segLine[s]], k = segAt[s];
    const ax = p[k], az = p[k + 1], dx = p[k + 2] - ax, dz = p[k + 3] - az;
    if (!dx && !dz) continue;
    eachCell(s, (key) => {
      for (const c of cells.get(key)!) {
        if (seen[c] === s || segLine[c] === segLine[s]) continue;
        seen[c] = s;
        const q = lines[segLine[c]], j = segAt[c];
        for (let e = j; e <= j + 2; e += 2) {
          const t = along(ax, az, ax + dx, az + dz, q[e], q[e + 1]);
          if (t > 0 && t < 1 && Math.hypot(ax + t * dx - q[e], az + t * dz - q[e + 1]) <= snap) cuts[s].push(t);
        }
        const ex = q[j + 2] - q[j], ez = q[j + 3] - q[j + 1], den = dx * ez - dz * ex;
        if (!den) continue;
        const wx = q[j] - ax, wz = q[j + 1] - az;
        const t = (wx * ez - wz * ex) / den, u = (wx * dz - wz * dx) / den;
        if (t > 0 && t < 1 && u > 0 && u < 1) cuts[s].push(t);
      }
    });
  }
  // Walk every line through its points and cuts, merging points within `snap` into one node.
  const at: number[] = [], links: number[][] = [];
  const near = new Map<number, number[]>(); // nodes by `snap`-sized cell
  const node = (x: number, z: number) => {
    const cx = Math.floor(x / snap), cz = Math.floor(z / snap);
    for (let i = cx - 1; i <= cx + 1; i++) {
      for (let j = cz - 1; j <= cz + 1; j++) {
        for (const n of near.get(cellKey(i, j)) ?? []) if (Math.hypot(at[n * 2] - x, at[n * 2 + 1] - z) <= snap) return n;
      }
    }
    at.push(x, z);
    links.push([]);
    (near.get(cellKey(cx, cz)) ?? near.set(cellKey(cx, cz), []).get(cellKey(cx, cz))!).push(links.length - 1);
    return links.length - 1;
  };
  let s = 0;
  for (const p of lines) {
    if (p.length < 4) continue;
    let prev = -1;
    const visit = (x: number, z: number) => {
      const n = node(x, z);
      if (prev >= 0 && n !== prev && !links[n].includes(prev)) {
        links[n].push(prev);
        links[prev].push(n);
      }
      prev = n;
    };
    for (let k = 0; k + 3 < p.length; k += 2, s++) {
      visit(p[k], p[k + 1]);
      for (const t of cuts[s].sort((a, b) => a - b)) visit(p[k] + t * (p[k + 2] - p[k]), p[k + 1] + t * (p[k + 3] - p[k + 1]));
    }
    visit(p[p.length - 2], p[p.length - 1]);
  }
  return { at, links };
}

/** The point on `g`'s roads nearest to `x`, `z`, with the two nodes of its link; null for a graph without links. */
export function nearestRoad(g: RoadGraph, x: number, z: number): { a: number; b: number; x: number; z: number } | null {
  let best = Infinity, out: { a: number; b: number; x: number; z: number } | null = null;
  const p = g.at;
  g.links.forEach((next, a) => {
    for (const b of next) {
      if (b < a) continue;
      const t = along(p[a * 2], p[a * 2 + 1], p[b * 2], p[b * 2 + 1], x, z);
      const px = p[a * 2] + t * (p[b * 2] - p[a * 2]), pz = p[a * 2 + 1] + t * (p[b * 2 + 1] - p[a * 2 + 1]);
      const d = (px - x) ** 2 + (pz - z) ** 2;
      if (d < best) [best, out] = [d, { a, b, x: px, z: pz }];
    }
  });
  return out;
}

/**
 * The shortest way along the roads (A*) from the road point nearest `fx`, `fz` to the one nearest `tx`, `tz`, as
 * [x, z, …] from the one to the other; null if no road joins them.
 */
export function findRoute(g: RoadGraph, fx: number, fz: number, tx: number, tz: number): Float64Array | null {
  const s = nearestRoad(g, fx, fz), e = nearestRoad(g, tx, tz);
  if (!s || !e) return null;
  if ((s.a === e.a && s.b === e.b) || (s.a === e.b && s.b === e.a)) return Float64Array.of(s.x, s.z, e.x, e.z);
  const p = g.at, goal = g.links.length; // the goal is one more node, joined to its link's two ends
  const cost = new Float64Array(goal + 1).fill(Infinity), from = new Int32Array(goal + 1).fill(-1), done = new Uint8Array(goal + 1);
  const dist = (n: number, x: number, z: number) => Math.hypot(p[n * 2] - x, p[n * 2 + 1] - z);
  // A binary heap of nodes by cost so far plus the straight line still to go.
  const hf: number[] = [], hn: number[] = [];
  const reach = (n: number, c: number, prev: number) => {
    if (c >= cost[n]) return;
    cost[n] = c;
    from[n] = prev;
    const f = c + (n === goal ? 0 : dist(n, e.x, e.z));
    let i = hf.length;
    for (; i > 0 && hf[(i - 1) >> 1] > f; i = (i - 1) >> 1) [hf[i], hn[i]] = [hf[(i - 1) >> 1], hn[(i - 1) >> 1]];
    [hf[i], hn[i]] = [f, n];
  };
  const pop = () => {
    const top = hn[0], f = hf.pop()!, n = hn.pop()!;
    let i = 0;
    for (let c = 1; c < hf.length; i = c, c = 2 * c + 1) {
      if (c + 1 < hf.length && hf[c + 1] < hf[c]) c++;
      if (hf[c] >= f) break;
      [hf[i], hn[i]] = [hf[c], hn[c]];
    }
    if (hf.length) [hf[i], hn[i]] = [f, n];
    return top;
  };
  reach(s.a, dist(s.a, s.x, s.z), -1);
  reach(s.b, dist(s.b, s.x, s.z), -1);
  while (hf.length) {
    const n = pop();
    if (n === goal) {
      const nodes: number[] = [];
      for (let k = from[goal]; k >= 0; k = from[k]) nodes.push(k);
      const out = new Float64Array(nodes.length * 2 + 4);
      out.set([s.x, s.z]);
      nodes.reverse().forEach((k, i) => out.set([p[k * 2], p[k * 2 + 1]], i * 2 + 2));
      out.set([e.x, e.z], out.length - 2);
      return out;
    }
    if (done[n]) continue;
    done[n] = 1;
    if (n === e.a || n === e.b) reach(goal, cost[n] + dist(n, e.x, e.z), n);
    for (const m of g.links[n]) reach(m, cost[n] + dist(m, p[n * 2], p[n * 2 + 1]), n);
  }
  return null;
}

/** Whether the ring [x, z, …] holds the point (even-odd). */
function holds(r: Float32Array, x: number, z: number): boolean {
  let hit = false;
  for (let i = 0, j = r.length - 2; i < r.length; j = i, i += 2) {
    if (r[i + 1] > z !== r[j + 1] > z && x < ((r[j] - r[i]) * (z - r[i + 1])) / (r[j + 1] - r[i + 1]) + r[i]) hit = !hit;
  }
  return hit;
}

/** The ring's area, square metres. */
function size(r: Float32Array): number {
  let s = 0;
  for (let i = 0, j = r.length - 2; i < r.length; j = i, i += 2) s += r[j] * r[i + 1] - r[i] * r[j + 1];
  return Math.abs(s) / 2;
}

/** Which area the point is in: the smallest holding it (an airport's grounds over its ward), -1 for none. */
export function areaAt(areas: readonly MapArea[], x: number, z: number): number {
  let best = -1, least = Infinity;
  areas.forEach((a, i) => {
    if (!holds(a.ring, x, z)) return;
    const s = size(a.ring);
    if (s < least) [best, least] = [i, s];
  });
  return best;
}

/** The rider, an arrow pointing up, centred on the origin. */
function arrow(ctx: CanvasRenderingContext2D, size: number) {
  ctx.beginPath();
  ctx.moveTo(0, -size);
  ctx.lineTo(size * 0.72, size * 0.78);
  ctx.lineTo(0, size * 0.36);
  ctx.lineTo(-size * 0.72, size * 0.78);
  ctx.closePath();
  ctx.lineJoin = 'round';
  ctx.strokeStyle = '#fffaf0';
  ctx.lineWidth = Math.max(4, size * 0.5);
  ctx.stroke();
  ctx.strokeStyle = INK;
  ctx.lineWidth = Math.max(2, size * 0.2);
  ctx.stroke();
  ctx.fillStyle = YOU;
  ctx.fill();
}

/** The waypoint, `size` tall: a flag on a pole like the ones on the passes, its foot at the origin. */
function flag(ctx: CanvasRenderingContext2D, size: number) {
  const w = Math.max(2, size * 0.09);
  ctx.lineCap = ctx.lineJoin = 'round';
  const pole = () => (ctx.beginPath(), ctx.moveTo(0, 0), ctx.lineTo(0, -size));
  const cloth = () => {
    ctx.beginPath();
    ctx.moveTo(0, -size);
    ctx.lineTo(size * 0.68, -size * 0.78);
    ctx.lineTo(0, -size * 0.46);
    ctx.closePath();
  };
  ctx.strokeStyle = '#fffaf0';
  ctx.lineWidth = w * 3;
  pole();
  ctx.stroke();
  cloth();
  ctx.stroke();
  ctx.beginPath();
  ctx.arc(0, 0, size * 0.13, 0, Math.PI * 2);
  ctx.stroke();
  ctx.fillStyle = INK;
  ctx.fill();
  ctx.strokeStyle = INK;
  ctx.lineWidth = w;
  pole();
  ctx.stroke();
  cloth();
  ctx.fillStyle = ROUTE;
  ctx.fill();
}

/** Strokes the current path as the way to go: on a white edge, so it reads on any road. */
function routeStroke(ctx: CanvasRenderingContext2D, width: number) {
  ctx.lineCap = ctx.lineJoin = 'round';
  ctx.strokeStyle = '#fffaf0';
  ctx.lineWidth = width * 1.9;
  ctx.stroke();
  ctx.strokeStyle = ROUTE;
  ctx.lineWidth = width;
  ctx.stroke();
}

/** A friend, or the spot picked: a ringed dot. */
function dot(ctx: CanvasRenderingContext2D, x: number, y: number, r: number, colour = FRIEND) {
  ctx.beginPath();
  ctx.arc(x, y, r, 0, Math.PI * 2);
  ctx.fillStyle = colour;
  ctx.strokeStyle = '#fffaf0';
  ctx.lineWidth = r * 0.5;
  ctx.fill();
  ctx.stroke();
}

/** The chart is drawn by the processor, like its relief (chart.ts): with either on the graphics card beside the 3D city, Chrome's GPU process went down. */
const ON_CPU: CanvasRenderingContext2DSettings = { willReadFrequently: true };

/** Where the full map looks: its centre in ground metres and canvas pixels per metre. */
export interface View {
  x: number;
  z: number;
  metre: number;
}

/**
 * The view `v` after the fingers at `from` ([x, y] or [x, y, x, y], canvas pixels from its middle) have moved to
 * `to`: the ground under them moves with them, and two also zoom, between `min` and `max` pixels per metre.
 */
export function dragView(v: View, from: readonly number[], to: readonly number[], min: number, max: number): View {
  const two = from.length > 2;
  const apart = (p: readonly number[]) => Math.max(1, Math.hypot(p[2] - p[0], p[3] - p[1]));
  const middle = (p: readonly number[], k: number) => (two ? (p[k] + p[k + 2]) / 2 : p[k]);
  const metre = two ? Math.min(max, Math.max(min, (v.metre * apart(to)) / apart(from))) : v.metre;
  return { x: v.x + middle(from, 0) / v.metre - middle(to, 0) / metre, z: v.z + middle(from, 1) / v.metre - middle(to, 1) / metre, metre };
}

/** What a click on the map found: a place's sign, an area, or open country. */
export type Found = { place: number } | { area: number } | null;

export interface MapEvents {
  /** A click at `x`, `z` found something, or nothing. */
  pick(found: Found, x: number, z: number): void;
  /** The waypoint was set, with the metres to go, or taken away. */
  goal?(left: number | null): void;
}

export interface CityMap {
  /** Redraws the radar for the rider at `x`, `z` (ground metres) facing `heading`, and follows the route. Every frame. */
  radar(x: number, z: number, heading: number): void;
  /** Draws the full map, north up, with the rider at `x`, `z` facing `heading` on it. Call it when the map opens. */
  full(x: number, z: number, heading: number): void;
  /** Draws the full map again: a friend moved, or the font came. */
  refresh(): void;
  /** Lights the sign or the area, as its card shows; with `go` the map moves there. */
  select(found: Found, go?: boolean): void;
  /** Zooms in (more than 1) or out round the middle. */
  zoom(by: number): void;
  /** Brings the rider to the middle. */
  home(): void;
  /** Sets the waypoint on the road nearest `x`, `z`. */
  waypoint(x: number, z: number): void;
  clear(): void;
  /** The road point nearest `x`, `z`, and the heading along it. */
  road(x: number, z: number): { x: number; z: number; heading: number } | null;
  /** Where the waypoint is, in the ground's metres. */
  readonly goal: [number, number] | null;
  /** Metres still to go to it, or null without one. */
  readonly left: number | null;
}

const calm = () => matchMedia('(prefers-reduced-motion: reduce)').matches;
const LONG_PRESS_MS = 550;

/**
 * The radar on `radar` and the full map on `canvas`, which this takes over. By mouse: a click picks, a right click sets
 * the waypoint, the wheel zooms round the pointer and a drag pans. By touch: a tap, a long press, two fingers and one.
 * By keyboard: arrows pan, + and − zoom, Enter picks what is under the cross in the middle.
 */
export function createMap(d: MapData, radar: HTMLCanvasElement, canvas: HTMLCanvasElement, text: MapText, places: readonly MapPlace[], areas: readonly MapArea[], friends: () => Iterable<Friend>, on: MapEvents): CityMap {
  const chart = createChart(d);
  const { boxes } = chart;
  let graph: RoadGraph | null = null;
  const roads = () => (graph ??= buildGraph(boxes.lines)); // built on the first waypoint, not on the way into the city
  const tiles = new Map<string, HTMLCanvasElement>();
  const tile = (tx: number, tz: number) => {
    const key = `${tx},${tz}`;
    let t = tiles.get(key);
    if (t) {
      tiles.delete(key); // re-insert: the Map's order is the least recently used first
    } else {
      t = document.createElement('canvas');
      t.width = t.height = TILE_PX;
      const ctx = t.getContext('2d', ON_CPU)!;
      const metre = TILE_PX / TILE_M;
      ctx.setTransform(metre, 0, 0, metre, -tx * TILE_M * metre, -tz * TILE_M * metre);
      chart.paint(ctx, [tx * TILE_M, tz * TILE_M, (tx + 1) * TILE_M, (tz + 1) * TILE_M], metre, 1);
      if (tiles.size >= CACHE) tiles.delete(tiles.keys().next().value!);
    }
    tiles.set(key, t);
    return t;
  };
  const last = [NaN, NaN, NaN]; // where the radar was last drawn
  const rider = [0, 0, 0]; // where the full map last saw the rider

  // The waypoint and the route to it, with how far along it the rider is.
  let goal: [number, number] | null = null;
  let path: Float64Array | null = null;
  let rest = new Float64Array(0); // metres from each route point to the end
  let seg = 0; // the route segment the rider is nearest
  let onX = 0, onZ = 0; // the nearest point on it
  let left = 0; // metres still to go
  let routedAt = -Infinity;
  let distText = '', distFor = NaN; // the radar's distance label, and the tens of metres it was made for

  const reroute = (x: number, z: number) => {
    routedAt = performance.now();
    path = goal && findRoute(roads(), x, z, goal[0], goal[1]);
    if (!path) return;
    rest = new Float64Array(path.length / 2);
    for (let k = rest.length - 2; k >= 0; k--) rest[k] = rest[k + 1] + Math.hypot(path[k * 2 + 2] - path[k * 2], path[k * 2 + 3] - path[k * 2 + 1]);
  };
  /** Finds the rider's place on the route; returns the squared distance to it. */
  const progress = (x: number, z: number) => {
    let best = Infinity;
    if (path) {
      for (let k = 0; k + 3 < path.length; k += 2) {
        const t = along(path[k], path[k + 1], path[k + 2], path[k + 3], x, z);
        const px = path[k] + t * (path[k + 2] - path[k]), pz = path[k + 1] + t * (path[k + 3] - path[k + 1]);
        const dd = (px - x) ** 2 + (pz - z) ** 2;
        if (dd < best) {
          best = dd;
          seg = k / 2;
          onX = px;
          onZ = pz;
        }
      }
      left = Math.sqrt(best) + Math.hypot(path[seg * 2 + 2] - onX, path[seg * 2 + 3] - onZ) + rest[seg + 1]; // the gap to the route counts too
    } else if (goal) {
      left = Math.hypot(goal[0] - x, goal[1] - z); // no road leads there: as the crow flies
    }
    return best;
  };
  /** Sets the waypoint; the same one again clears it. */
  const setGoal = (g: [number, number] | null) => {
    goal = g;
    path = null;
    last[0] = NaN; // the radar shows it as soon as the ride goes on
    if (g) {
      reroute(rider[0], rider[1]);
      progress(rider[0], rider[1]);
    }
    on.goal?.(goal ? left : null);
  };
  /** Arrival, straying and what's left, as the rider moves. */
  const track = (x: number, z: number) => {
    if (!goal) return;
    if (Math.hypot(goal[0] - x, goal[1] - z) < ARRIVED_M) return setGoal(null);
    if (progress(x, z) > OFF_ROUTE_M ** 2 && performance.now() - routedAt > 1000) {
      reroute(x, z);
      progress(x, z);
    }
  };

  // The full map's view: its centre in ground metres and canvas pixels per metre. Kept between openings.
  const view: View = { x: NaN, z: NaN, metre: NaN };
  const shot = { x: NaN, z: NaN, metre: NaN }; // the view `base` was painted for
  const base = document.createElement('canvas'); // the painted city, redrawn only when the view changes
  let busy = false; // moving: slide the painted city instead of painting it again
  let selected: Found = null, hovered: Found = null;
  let picked: [number, number] | null = null; // the spot clicked, off any sign
  const same = (a: Found, b: Found) => a === b || (!!a && !!b && ('place' in a ? 'place' in b && a.place === b.place : 'area' in b && a.area === b.area));
  // Names go in this order, and one that would overlap a name already there is left out: `taken` holds those boxes
  // [x0, y0, x1, y1, …], reused.
  const naming = [...areas.keys()].sort((a, b) => Number(!!areas[b].first) - Number(!!areas[a].first) || size(areas[b].ring) - size(areas[a].ring));
  const taken: number[] = [];
  let settle = 0, frame = 0, press = 0, flight = 0; // timers
  let cross = false; // the keyboard has the map: a cross marks what Enter picks
  // The built-up area: every house, with a margin.
  let [x0, z0, x1, z1] = [Infinity, Infinity, -Infinity, -Infinity];
  for (let k = 0; k < boxes.buildings.length; k += 4) {
    x0 = Math.min(x0, boxes.buildings[k]);
    z0 = Math.min(z0, boxes.buildings[k + 1]);
    x1 = Math.max(x1, boxes.buildings[k + 2]);
    z1 = Math.max(z1, boxes.buildings[k + 3]);
  }
  // The map goes as far as the ground does: the hills beyond the houses too.
  const [gx0, gz0, gx1, gz1] = d.ground ? [0, 0, ...d.ground.size] : [x0, z0, x1, z1];
  const fit = () => Math.max(canvas.width / (x1 - x0), canvas.height / (z1 - z0)); // the city fills its frame
  const sx = (x: number) => (x - view.x) * view.metre + canvas.width / 2;
  const sy = (z: number) => (z - view.z) * view.metre + canvas.height / 2;

  const drawFull = () => {
    const w = canvas.width, h = canvas.height, u = devicePixelRatio;
    if (!w || !h) return;
    const ctx = canvas.getContext('2d')!;
    if (!busy && (shot.x !== view.x || shot.z !== view.z || shot.metre !== view.metre || base.width !== w || base.height !== h)) {
      base.width = w;
      base.height = h;
      const b = base.getContext('2d', ON_CPU)!;
      b.setTransform(view.metre, 0, 0, view.metre, w / 2 - view.x * view.metre, h / 2 - view.z * view.metre);
      const hw = w / 2 / view.metre, hh = h / 2 / view.metre;
      chart.paint(b, [view.x - hw, view.z - hh, view.x + hw, view.z + hh], view.metre, u);
      Object.assign(shot, view);
    }
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.fillStyle = PAPER;
    ctx.fillRect(0, 0, w, h);
    const k = view.metre / shot.metre;
    ctx.drawImage(base, sx(shot.x) - (w / 2) * k, sy(shot.z) - (h / 2) * k, w * k, h * k);
    for (const f of [hovered, selected]) {
      if (!f || !('area' in f)) continue;
      const r = areas[f.area].ring;
      ctx.beginPath();
      for (let i = 0; i < r.length; i += 2) ctx.lineTo(sx(r[i]), sy(r[i + 1]));
      ctx.closePath();
      ctx.fillStyle = f === selected ? 'rgba(43, 34, 48, 0.1)' : 'rgba(43, 34, 48, 0.05)';
      ctx.fill();
      ctx.lineJoin = 'round';
      ctx.setLineDash(f === selected ? [] : [6 * u, 5 * u]);
      ctx.strokeStyle = INK;
      ctx.lineWidth = (f === selected ? 2.4 : 1.4) * u;
      ctx.stroke();
      ctx.setLineDash([]);
    }
    if (path) {
      ctx.beginPath();
      ctx.moveTo(sx(onX), sy(onZ));
      for (let i = seg * 2 + 2; i < path.length; i += 2) ctx.lineTo(sx(path[i]), sy(path[i + 1]));
      routeStroke(ctx, 4.5 * u);
    }
    drawPlaces(ctx, w, h, u);
    ctx.font = `600 ${Math.round(14 * u)}px ${NAME}`;
    ctx.textAlign = 'left';
    for (const f of friends()) {
      dot(ctx, sx(f.x), sy(f.z), 6 * u);
      halo(ctx, f.name, sx(f.x) + 11 * u, sy(f.z), 4 * u, FRIEND);
    }
    if (picked) dot(ctx, sx(picked[0]), sy(picked[1]), 7 * u, YOU);
    if (goal) {
      ctx.setTransform(1, 0, 0, 1, sx(goal[0]), sy(goal[1]));
      flag(ctx, 34 * u);
    }
    ctx.setTransform(1, 0, 0, 1, sx(rider[0]), sy(rider[1]));
    ctx.rotate(-rider[2]); // north up: the arrow turns with the rider instead
    arrow(ctx, 13 * u);
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    if (cross) {
      ctx.strokeStyle = INK;
      ctx.lineWidth = 2 * u;
      ctx.beginPath();
      for (const [ax, ay] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) (ctx.moveTo(w / 2 + ax * 6 * u, h / 2 + ay * 6 * u), ctx.lineTo(w / 2 + ax * 18 * u, h / 2 + ay * 18 * u));
      ctx.stroke();
    }
    margin(ctx, w, h, u);
  };

  const free = (l: number, t: number, r: number, b: number) => {
    for (let k = 0; k < taken.length; k += 4) if (l < taken[k + 2] && r > taken[k] && t < taken[k + 3] && b > taken[k + 1]) return false;
    return true;
  };

  /** The signs, then as many names as fit: the chosen one, the well-known places, the areas, and the rest. */
  const drawPlaces = (ctx: CanvasRenderingContext2D, w: number, h: number, u: number) => {
    taken.length = 0;
    ctx.textBaseline = 'middle';
    const near = Math.min(1, Math.max(0, Math.log2((view.metre / fit()) * 1.02) / 3)); // 0 the whole city, 1 its streets
    const sign = (20 + 7 * near) * u;
    const seen = (x: number, y: number) => x > -sign && x < w + sign && y > -sign && y < h + sign;
    const lit = (i: number) => (!!selected && 'place' in selected && selected.place === i) || (!!hovered && 'place' in hovered && hovered.place === i);
    // Signs first take their room, so no name runs over one. The last drawn is the chosen one.
    for (const pass of [false, true]) {
      places.forEach((p, i) => {
        const x = sx(p.at[0]), y = sy(p.at[1]);
        if (lit(i) !== pass || !seen(x, y)) return;
        if (!pass && !p.first && near < 0.12 && !free(x - sign / 2, y - sign / 2, x + sign / 2, y + sign / 2)) return; // far off, one stands for its neighbours
        drawSign(ctx, p.sign, x, y, pass ? sign * 1.25 : sign, pass);
        const half = p.sign === 'hidden' ? sign * 0.3 : sign * 0.68;
        taken.push(x - half, y - half, x + half, y + half);
      });
    }
    const write = (name: string, x: number, y: number, px: number, colour: string, left: boolean, always = false) => {
      ctx.font = `400 ${Math.round(px * u)}px ${NAME}`;
      ctx.textAlign = left ? 'left' : 'center';
      const wide = ctx.measureText(name).width, tall = px * 0.62 * u, l = left ? x : x - wide / 2;
      if (!always && !free(l, y - tall, l + wide, y + tall)) return;
      if (l + wide < 0 || l > w || y < 0 || y > h) return;
      taken.push(l - 3 * u, y - tall, l + wide + 3 * u, y + tall);
      halo(ctx, name, x, y, 4.5 * u, colour);
    };
    const place = (i: number, always = false) => {
      const p = places[i], x = sx(p.at[0]), y = sy(p.at[1]);
      if (seen(x, y) && p.sign !== 'hidden' && (p.sign !== 'boat' || p.first || always)) write(p.name, x + sign * (always ? 1 : 0.85), y, 15 + 3 * near, INK, true, always);
    };
    places.forEach((_, i) => lit(i) && place(i, true));
    if (d.water.length) {
      const [lx, lz] = lakeName;
      write(text.lake, sx(lx), sy(lz), 19 + 8 * near, WATER_INK, false);
    }
    places.forEach((p, i) => p.first && !lit(i) && place(i));
    for (const i of naming) {
      const f = [selected, hovered].some((s) => s && 'area' in s && s.area === i);
      write(areas[i].name, sx(areas[i].label[0]), sy(areas[i].label[1]), 16 + 5 * near, f ? INK : QUIET, false, f);
    }
    places.forEach((p, i) => !p.first && !lit(i) && near > 0.2 && place(i));
  };
  // The biggest water is the lake; its name goes where it is widest from shore to shore, east to west.
  const lakeName: [number, number] = [0, 0];
  if (d.water.length) {
    const lake = d.water.reduce((a, b) => (size(b) > size(a) ? b : a));
    const [, top, , foot] = [0, 1, 2, 3].map((k) => boxes.water[d.water.indexOf(lake) * 4 + k]);
    let widest = 0;
    for (let k = 1; k < 24; k++) {
      const z = top + ((foot - top) * k) / 24;
      const at: number[] = [];
      for (let i = 0, j = lake.length - 2; i < lake.length; j = i, i += 2) if (lake[i + 1] > z !== lake[j + 1] > z) at.push(lake[i] + ((lake[j] - lake[i]) * (z - lake[i + 1])) / (lake[j + 1] - lake[i + 1]));
      at.sort((a, b) => a - b);
      for (let i = 0; i + 1 < at.length; i += 2) if (at[i + 1] - at[i] > widest) [widest, lakeName[0], lakeName[1]] = [at[i + 1] - at[i], (at[i] + at[i + 1]) / 2, z];
    }
  }

  /** The chart's frame, its north, its scale and whose data it is, along the foot. */
  const margin = (ctx: CanvasRenderingContext2D, w: number, h: number, u: number) => {
    ctx.strokeStyle = INK;
    ctx.lineWidth = 2 * u;
    ctx.strokeRect(6 * u, 6 * u, w - 12 * u, h - 12 * u);
    ctx.lineWidth = u;
    ctx.strokeRect(10 * u, 10 * u, w - 20 * u, h - 20 * u);
    // OpenStreetMap's credit (ODbL): this map covers the ride's own line.
    ctx.font = `500 ${Math.round(11 * u)}px system-ui, sans-serif`;
    ctx.textAlign = 'left';
    ctx.textBaseline = 'middle';
    const m = 18 * u, strip = ctx.measureText(text.credit).width + 12 * u, high = 20 * u;
    ctx.fillStyle = PAPER; // clear of the names under it
    ctx.fillRect(12 * u, h - 11 * u - high, strip, high);
    halo(ctx, text.credit, m, h - 20 * u, 4 * u, QUIET);
    // The scale: the roundest length near 120 px, in two halves like a surveyor's rod.
    let len = 20;
    for (const s of [50, 100, 200, 500, 1000, 2000, 5000]) if (s * view.metre <= 130 * u) len = s;
    const bar = len * view.metre, y = h - 40 * u;
    ctx.fillStyle = '#fffaf0';
    ctx.fillRect(m, y, bar, 6 * u);
    ctx.fillStyle = INK;
    ctx.fillRect(m, y, bar / 2, 6 * u);
    ctx.strokeStyle = INK;
    ctx.lineWidth = u;
    ctx.strokeRect(m, y, bar, 6 * u);
    ctx.font = `400 ${Math.round(15 * u)}px ${NAME}`;
    halo(ctx, len >= 1000 ? `${len / 1000} ${text.km}` : `${len} ${text.metres}`, m + bar + 9 * u, y + 3 * u, 4 * u);
    // North: the needle, half in the light.
    const nx = m + 12 * u, ny = y - 32 * u;
    for (const [side, colour] of [[-1, INK], [1, '#fffaf0']] as const) {
      ctx.beginPath();
      ctx.moveTo(nx, ny - 18 * u);
      ctx.lineTo(nx + side * 8 * u, ny + 14 * u);
      ctx.lineTo(nx, ny + 8 * u);
      ctx.closePath();
      ctx.fillStyle = colour;
      ctx.fill();
      ctx.stroke();
    }
    ctx.textAlign = 'center';
    ctx.font = `400 ${Math.round(17 * u)}px ${NAME}`;
    halo(ctx, text.north, nx, ny - 29 * u, 4 * u);
  };

  const redraw = () => (frame ||= requestAnimationFrame(() => ((frame = 0), drawFull())));
  /** Paints the city afresh once zooming or dragging has stopped for `ms`. */
  const settleIn = (ms: number) => {
    busy = true;
    clearTimeout(settle);
    settle = window.setTimeout(() => ((busy = false), redraw()), ms);
  };
  const zoomed = () => [Math.max(canvas.width / (gx1 - gx0), canvas.height / (gz1 - gz0)), 4 * devicePixelRatio] as const; // the least and the most
  const clamp = () => {
    const [min, max] = zoomed();
    view.metre = Math.min(max, Math.max(min, view.metre));
    // The frame never shows a place off the chart.
    const hw = canvas.width / 2 / view.metre, hh = canvas.height / 2 / view.metre;
    view.x = Math.min(Math.max(gx1 - hw, (gx0 + gx1) / 2), Math.max(Math.min(gx0 + hw, (gx0 + gx1) / 2), view.x));
    view.z = Math.min(Math.max(gz1 - hh, (gz0 + gz1) / 2), Math.max(Math.min(gz0 + hh, (gz0 + gz1) / 2), view.z));
  };
  /** Moves the view there, quickly and softly. */
  const flyTo = (x: number, z: number, metre = view.metre) => {
    cancelAnimationFrame(flight);
    const from = { ...view }, t0 = performance.now(), ms = calm() ? 0 : 320;
    const step = (now: number) => {
      const t = ms ? Math.min(1, Math.max(0, (now - t0) / ms)) : 1, e = 1 - (1 - t) ** 3;
      view.metre = from.metre * (metre / from.metre) ** e;
      view.x = from.x + (x - from.x) * e;
      view.z = from.z + (z - from.z) * e;
      clamp();
      busy = t < 1;
      if (busy) flight = requestAnimationFrame(step);
      drawFull();
    };
    step(t0);
  };

  canvas.tabIndex = 0;
  canvas.style.touchAction = 'none';
  const toGround = (px: number, py: number): [number, number] => [view.x + (px - canvas.width / 2) / view.metre, view.z + (py - canvas.height / 2) / view.metre];
  /** What is at a point of the canvas (its pixels): the nearest sign within a fingertip, else the area. */
  const at = (px: number, py: number): Found => {
    let best = -1, least = (22 * devicePixelRatio) ** 2;
    places.forEach((p, i) => {
      const dd = (sx(p.at[0]) - px) ** 2 + (sy(p.at[1]) - py) ** 2;
      if (dd < least) [best, least] = [i, dd];
    });
    if (best >= 0) return { place: best };
    const area = areaAt(areas, ...toGround(px, py));
    return area >= 0 ? { area } : null;
  };
  const choose = (px: number, py: number) => {
    // A click on the waypoint's flag takes it away.
    const u = devicePixelRatio;
    if (goal && Math.abs(px - sx(goal[0]) - 8 * u) < 20 * u && Math.abs(py - sy(goal[1]) + 17 * u) < 22 * u) setGoal(null);
    else {
      selected = at(px, py);
      picked = selected && 'place' in selected ? null : toGround(px, py);
      on.pick(selected, ...toGround(px, py));
    }
    redraw();
  };
  const setWay = (px: number, py: number) => {
    const r = nearestRoad(roads(), ...toGround(px, py));
    if (r) setGoal([r.x, r.z]);
    redraw();
  };
  canvas.onwheel = (e) => {
    e.preventDefault();
    cancelAnimationFrame(flight);
    const u = devicePixelRatio, mx = e.offsetX * u - canvas.width / 2, my = e.offsetY * u - canvas.height / 2;
    const wx = view.x + mx / view.metre, wz = view.z + my / view.metre; // stays under the cursor
    view.metre *= Math.exp(-e.deltaY * (e.deltaMode ? 0.05 : 0.0015));
    clamp();
    view.x = wx - mx / view.metre;
    view.z = wz - my / view.metre;
    clamp();
    regrab(); // a drag under way goes on from here
    settleIn(180);
    redraw();
  };
  canvas.oncontextmenu = (e) => {
    e.preventDefault();
    if (!fingers.size) setWay(e.offsetX * devicePixelRatio, e.offsetY * devicePixelRatio); // a long press has set it already
  };
  const byKeys = (yes: boolean) => {
    if (cross === yes) return;
    cross = yes;
    redraw();
  };
  canvas.onblur = () => byKeys(false);
  canvas.onkeydown = (e) => {
    const way = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key];
    const by = { '+': 1.5, '=': 1.5, '-': 1 / 1.5, _: 1 / 1.5 }[e.key];
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    if (way) flyTo(view.x + (way[0] * canvas.width * 0.18) / view.metre, view.z + (way[1] * canvas.height * 0.18) / view.metre);
    else if (by) flyTo(view.x, view.z, view.metre * by);
    else if (e.key === 'Enter' && cross) choose(canvas.width / 2, canvas.height / 2);
    else return;
    if (e.key !== 'Enter') byKeys(true);
    e.preventDefault();
    e.stopPropagation();
  };
  const fingers = new Map<number, [number, number]>(); // the pointers down on the map (a mouse is one), CSS px
  let grab = { view: { ...view }, from: [] as number[] }; // the view, and where the pointers were, when the last one came or went
  let start: [number, number] = [0, 0], moved = false; // where the first came down, and whether it has moved since
  /** The pointers (two at most), in canvas pixels from its middle. */
  const spots = () => [...fingers.values()].slice(0, 2).flatMap(([x, y]) => [x * devicePixelRatio - canvas.width / 2, y * devicePixelRatio - canvas.height / 2]);
  const regrab = () => (grab = { view: { ...view }, from: spots() });
  canvas.onpointerdown = (e) => {
    if (e.button !== 0) return;
    cancelAnimationFrame(flight);
    byKeys(false);
    moved = fingers.size > 0; // a second finger: not a click
    if (!moved) start = [e.offsetX, e.offsetY];
    fingers.set(e.pointerId, [e.offsetX, e.offsetY]);
    capture(canvas, e.pointerId);
    regrab();
    clearTimeout(press);
    if (e.pointerType === 'touch' && !moved)
      press = window.setTimeout(() => {
        moved = true; // it was a press, not a tap
        setWay(start[0] * devicePixelRatio, start[1] * devicePixelRatio);
      }, LONG_PRESS_MS);
  };
  canvas.onpointermove = (e) => {
    if (!fingers.size) {
      const now = at(e.offsetX * devicePixelRatio, e.offsetY * devicePixelRatio);
      if (same(now, hovered)) return;
      hovered = now;
      canvas.style.cursor = now ? 'pointer' : 'grab';
      redraw();
      return;
    }
    if (!fingers.has(e.pointerId)) return;
    fingers.set(e.pointerId, [e.offsetX, e.offsetY]);
    if (!moved && Math.hypot(e.offsetX - start[0], e.offsetY - start[1]) < (e.pointerType === 'touch' ? 12 : 5)) return; // a click that wobbled
    clearTimeout(press);
    moved = busy = true;
    canvas.style.cursor = 'grabbing';
    Object.assign(view, dragView(grab.view, grab.from, spots(), ...zoomed()));
    clamp();
    redraw();
  };
  canvas.onpointerup = (e) => {
    clearTimeout(press);
    if (!fingers.delete(e.pointerId)) return;
    if (fingers.size) return void regrab(); // one finger left of two goes on panning
    canvas.style.cursor = hovered ? 'pointer' : 'grab';
    if (moved) return settleIn(0);
    choose(e.offsetX * devicePixelRatio, e.offsetY * devicePixelRatio);
  };
  canvas.onpointerleave = () => {
    if (!hovered) return;
    hovered = null;
    redraw();
  };
  canvas.onpointercancel = (e) => {
    clearTimeout(press);
    if (!fingers.delete(e.pointerId)) return;
    if (fingers.size) return void regrab();
    settleIn(0);
  };

  let radarFriends = 0;
  return {
    get goal() {
      return goal;
    },
    get left() {
      return goal && left;
    },
    radar(x, z, heading) {
      let n = 0;
      for (const f of friends()) n += Math.hypot(f.x - x, f.z - z) < RADAR_M ? 1 : 0;
      if (!n && !radarFriends && Math.abs(x - last[0]) + Math.abs(z - last[1]) < 0.05 && Math.abs(heading - last[2]) < 0.002) return; // nothing moved
      radarFriends = n;
      last[0] = x;
      last[1] = z;
      last[2] = heading;
      track(x, z);
      const px = Math.round(radar.clientWidth * devicePixelRatio);
      if (radar.width !== px) radar.width = radar.height = px;
      const ctx = radar.getContext('2d')!;
      const half = px / 2;
      const metre = half / RADAR_M;
      ctx.save();
      ctx.clearRect(0, 0, px, px);
      ctx.beginPath();
      ctx.arc(half, half, half - 1, 0, Math.PI * 2);
      ctx.clip();
      ctx.fillStyle = PAPER;
      ctx.fillRect(0, 0, px, px);
      ctx.translate(half, half);
      ctx.rotate(heading);
      // Every tile the turning circle can touch.
      for (let tx = Math.floor((x - RADAR_M) / TILE_M); tx <= Math.floor((x + RADAR_M) / TILE_M); tx++) {
        for (let tz = Math.floor((z - RADAR_M) / TILE_M); tz <= Math.floor((z + RADAR_M) / TILE_M); tz++) {
          ctx.drawImage(tile(tx, tz), (tx * TILE_M - x) * metre, (tz * TILE_M - z) * metre, TILE_M * metre + 0.6, TILE_M * metre + 0.6); // no seam between two
        }
      }
      if (path) {
        ctx.beginPath();
        ctx.moveTo((onX - x) * metre, (onZ - z) * metre);
        for (let k = seg * 2 + 2; k < path.length; k += 2) ctx.lineTo((path[k] - x) * metre, (path[k + 1] - z) * metre);
        routeStroke(ctx, half * 0.055);
      }
      // What stands near, upright, and who is.
      ctx.setTransform(1, 0, 0, 1, half, half);
      const c = Math.cos(heading), s = Math.sin(heading);
      for (const p of places) {
        const dx = p.at[0] - x, dz = p.at[1] - z;
        if (dx * dx + dz * dz < (RADAR_M * 0.93) ** 2) drawSign(ctx, p.sign, (dx * c - dz * s) * metre, (dx * s + dz * c) * metre, half * 0.23);
      }
      for (const f of friends()) {
        const dx = f.x - x, dz = f.z - z;
        if (dx * dx + dz * dz < RADAR_M ** 2) dot(ctx, (dx * c - dz * s) * metre, (dx * s + dz * c) * metre, half * 0.06);
      }
      ctx.restore();
      // The waypoint: its flag when it's on the radar, else an arrowhead on the rim pointing to it.
      if (goal) {
        const dx = goal[0] - x, dz = goal[1] - z;
        const gx = (dx * c - dz * s) * metre, gy = (dx * s + dz * c) * metre, r = Math.hypot(gx, gy);
        ctx.save();
        if (r < half * 0.7) {
          ctx.translate(half + gx, half + gy);
          flag(ctx, half * 0.3);
        } else {
          ctx.translate(half + (gx / r) * half * 0.66, half + (gy / r) * half * 0.66); // inside the north mark's ring
          ctx.rotate(Math.atan2(gy, gx));
          ctx.beginPath();
          ctx.moveTo(half * 0.12, 0);
          ctx.lineTo(-half * 0.07, -half * 0.1);
          ctx.lineTo(-half * 0.07, half * 0.1);
          ctx.closePath();
          ctx.strokeStyle = '#fffaf0';
          ctx.lineWidth = half * 0.06;
          ctx.stroke();
          ctx.fillStyle = ROUTE;
          ctx.fill();
        }
        ctx.restore();
      }
      ctx.save();
      ctx.translate(half, half);
      arrow(ctx, half * 0.12);
      ctx.restore();
      // North, on the rim.
      ctx.font = `400 ${Math.round(half * 0.2)}px ${NAME}`;
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      halo(ctx, text.north, half + s * (half * 0.86), half - c * (half * 0.86), half * 0.07); // radarPoint(0, -1, …)
      // What's left to ride, at the bottom.
      if (goal) {
        if (Math.round(left / 10) !== distFor) {
          distFor = Math.round(left / 10);
          distText = formatDistance(left, text.metres, text.km);
        }
        ctx.font = `400 ${Math.round(half * 0.21)}px ${NAME}`;
        const tw = ctx.measureText(distText).width + half * 0.2, ty = half * 1.68;
        ctx.fillStyle = INK;
        ctx.fillRect(half - tw / 2, ty - half * 0.14, tw, half * 0.28);
        ctx.fillStyle = '#fffaf0';
        ctx.fillText(distText, half, ty + half * 0.015);
      }
    },

    full(x, z, heading) {
      [rider[0], rider[1], rider[2]] = [x, z, heading];
      picked = null;
      fingers.clear(); // one that was down as the map closed never came up
      cancelAnimationFrame(flight);
      const w = Math.round(canvas.clientWidth * devicePixelRatio), h = Math.round(canvas.clientHeight * devicePixelRatio);
      if (canvas.width !== w || canvas.height !== h) [canvas.width, canvas.height] = [w, h];
      if (!Number.isFinite(x0)) [x0, z0, x1, z1] = [x - 1000, z - 1000, x + 1000, z + 1000];
      // The first opening shows the whole city; later ones centre on the rider, at the zoom the player left.
      if (Number.isNaN(view.metre)) Object.assign(view, { x: (x0 + x1) / 2, z: (z0 + z1) / 2, metre: fit() });
      else [view.x, view.z] = [x, z];
      busy = false;
      clamp();
      progress(x, z);
      drawFull();
    },

    refresh: redraw,

    select(found, go) {
      selected = found;
      picked = null;
      const p = found && ('place' in found ? places[found.place].at : areas[found.area].label);
      if (p && go) flyTo(p[0], p[1], Math.max(view.metre, fit() * 2.2));
      else redraw();
    },

    zoom: (by) => flyTo(view.x, view.z, view.metre * by),
    home: () => flyTo(rider[0], rider[1], Math.max(view.metre, fit() * 3)),

    waypoint(x, z) {
      const r = nearestRoad(roads(), x, z);
      if (r) setGoal([r.x, r.z]);
      redraw();
    },
    road(x, z) {
      const g = roads(), r = nearestRoad(g, x, z);
      return r && { x: r.x, z: r.z, heading: Math.atan2(g.at[r.a * 2] - g.at[r.b * 2], g.at[r.a * 2 + 1] - g.at[r.b * 2 + 1]) };
    },
    clear() {
      setGoal(null);
      redraw();
    },
  };
}
