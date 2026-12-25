// Mesh work for build-people.ts: cutting cloth along a curve, finding what can be seen and how much sky reaches it,
// and simplifying without opening seams.

/** One piece of a person (their skin, a shirt, a shoe) cut from one source texture. */
export interface Part {
  source: string;
  /** Which outfits it shows in (see GROUPS in build-people.ts). */
  group: number;
  pos: Float64Array; // 3 per point
  nrm: Float64Array;
  ao: Float64Array;
  joints: Float32Array; // `J` per point
  /** Corners: a point with a place in the texture. Points on a texture seam have several. */
  point: Int32Array;
  uv: Float64Array; // 2 per corner
  tri: Int32Array; // 3 corners per triangle
  /** Per triangle: its colour slot, and its number in the source mesh (to share texture space between people). */
  slot: Uint8Array;
  face: Int32Array;
}

const sub = (p: Float64Array, a: number, b: number) => [p[a * 3] - p[b * 3], p[a * 3 + 1] - p[b * 3 + 1], p[a * 3 + 2] - p[b * 3 + 2]];
const cross = (a: number[], b: number[]) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const dot = (a: number[], b: number[]) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const unit = (a: number[]) => {
  const l = Math.hypot(a[0], a[1], a[2]) || 1;
  return [a[0] / l, a[1] / l, a[2] / l];
};

export function normals(p: Part): void {
  p.nrm = new Float64Array(p.pos.length);
  for (let t = 0; t < p.tri.length; t += 3) {
    const [a, b, c] = [p.point[p.tri[t]], p.point[p.tri[t + 1]], p.point[p.tri[t + 2]]];
    const n = cross(sub(p.pos, b, a), sub(p.pos, c, a));
    for (const v of [a, b, c]) for (let k = 0; k < 3; k++) p.nrm[v * 3 + k] += n[k];
  }
  for (let v = 0; v < p.nrm.length; v += 3) p.nrm.set(unit([p.nrm[v], p.nrm[v + 1], p.nrm[v + 2]]), v);
}

/** Keeps the triangles `keep` says yes to, dropping points and corners nothing uses. */
export function filter(p: Part, keep: (t: number) => boolean): Part {
  const tris: number[] = [];
  for (let t = 0; t < p.slot.length; t++) if (keep(t)) tris.push(t);
  const corner = new Map<number, number>();
  const point = new Map<number, number>();
  const tri = tris.flatMap((t) =>
    [0, 1, 2].map((k) => {
      const c = p.tri[t * 3 + k];
      if (!corner.has(c)) corner.set(c, corner.size);
      if (!point.has(p.point[c])) point.set(p.point[c], point.size);
      return corner.get(c)!;
    }),
  );
  const J = p.joints.length / (p.pos.length / 3);
  const gather = <T extends Float64Array | Float32Array>(a: T, n: number, ids: Iterable<number>, count: number): T => {
    const out = new (a.constructor as new (n: number) => T)(count * n);
    let i = 0;
    for (const v of ids) {
      out.set(a.subarray(v * n, v * n + n), i);
      i += n;
    }
    return out;
  };
  const [ps, cs] = [[...point.keys()], [...corner.keys()]];
  return {
    ...p,
    pos: gather(p.pos, 3, ps, ps.length),
    nrm: gather(p.nrm, 3, ps, ps.length),
    ao: gather(p.ao, 1, ps, ps.length),
    joints: gather(p.joints, J, ps, ps.length),
    point: new Int32Array(cs.map((c) => point.get(p.point[c])!)),
    uv: gather(p.uv, 2, cs, cs.length),
    tri: new Int32Array(tri),
    slot: new Uint8Array(tris.map((t) => p.slot[t])),
    face: new Int32Array(tris.map((t) => p.face[t])),
  };
}

/** Cuts a part along the curve where `f` (of a position) crosses zero, keeping where it is positive. */
export function clip(p: Part, f: (x: number, y: number, z: number) => number): Part {
  const J = p.joints.length / (p.pos.length / 3);
  const value = Array.from({ length: p.pos.length / 3 }, (_, v) => f(p.pos[v * 3], p.pos[v * 3 + 1], p.pos[v * 3 + 2]));
  const pos = [...p.pos], nrm = [...p.nrm], ao = [...p.ao], joints = [...p.joints], point = [...p.point], uv = [...p.uv];
  const tri: number[] = [], slot: number[] = [], face: number[] = [];
  const cutPoint = new Map<string, number>(), cutCorner = new Map<string, number>();
  const cut = (a: number, b: number): number => {
    const [pa, pb] = [p.point[a], p.point[b]];
    const flip = pa > pb;
    const [lo, hi] = flip ? [pb, pa] : [pa, pb];
    const t = value[lo] / (value[lo] - value[hi]);
    const mix = (from: ArrayLike<number>, n: number, i: number, j: number, s: number) => Array.from({ length: n }, (_, k) => from[i * n + k] * (1 - s) + from[j * n + k] * s);
    const key = `${lo},${hi}`;
    if (!cutPoint.has(key)) {
      cutPoint.set(key, pos.length / 3);
      pos.push(...mix(p.pos, 3, lo, hi, t));
      nrm.push(...unit(mix(p.nrm, 3, lo, hi, t)));
      ao.push(...mix(p.ao, 1, lo, hi, t));
      joints.push(...mix(p.joints, J, lo, hi, t));
    }
    const [ca, cb] = flip ? [b, a] : [a, b];
    const ck = `${ca},${cb}`;
    if (!cutCorner.has(ck)) {
      cutCorner.set(ck, point.length);
      point.push(cutPoint.get(key)!);
      uv.push(...mix(p.uv, 2, ca, cb, t));
    }
    return cutCorner.get(ck)!;
  };
  for (let t = 0; t < p.slot.length; t++) {
    const c = [0, 1, 2].map((k) => p.tri[t * 3 + k]);
    const inside = c.map((x) => value[p.point[x]] > 0);
    const poly: number[] = [];
    for (let k = 0; k < 3; k++) {
      const n = (k + 1) % 3;
      if (inside[k]) poly.push(c[k]);
      if (inside[k] !== inside[n]) poly.push(cut(c[k], c[n]));
    }
    for (let k = 2; k < poly.length; k++) {
      tri.push(poly[0], poly[k - 1], poly[k]);
      slot.push(p.slot[t]);
      face.push(p.face[t]);
    }
  }
  return filter(
    { ...p, pos: new Float64Array(pos), nrm: new Float64Array(nrm), ao: new Float64Array(ao), joints: new Float32Array(joints), point: new Int32Array(point), uv: new Float64Array(uv), tri: new Int32Array(tri), slot: new Uint8Array(slot), face: new Int32Array(face) },
    () => true,
  );
}

/** Splits every triangle into four, `times` over: a coarse cloth needs points to fold. */
export function subdivide(p: Part, times = 1): Part {
  for (; times > 0; times--) {
    const J = p.joints.length / (p.pos.length / 3);
    const pos = [...p.pos], nrm = [...p.nrm], ao = [...p.ao], joints = [...p.joints], point = [...p.point], uv = [...p.uv];
    const mids = new Map<string, number>(), corners = new Map<string, number>();
    const half = (from: ArrayLike<number>, n: number, i: number, j: number) => Array.from({ length: n }, (_, k) => (from[i * n + k] + from[j * n + k]) / 2);
    const mid = (a: number, b: number) => {
      const key = [a, b].sort((x, y) => x - y).join();
      if (!corners.has(key)) {
        const [pa, pb] = [p.point[a], p.point[b]].sort((x, y) => x - y);
        if (!mids.has(`${pa},${pb}`)) {
          mids.set(`${pa},${pb}`, pos.length / 3);
          pos.push(...half(p.pos, 3, pa, pb));
          nrm.push(...unit(half(p.nrm, 3, pa, pb)));
          ao.push(...half(p.ao, 1, pa, pb));
          joints.push(...half(p.joints, J, pa, pb));
        }
        corners.set(key, point.length);
        point.push(mids.get(`${pa},${pb}`)!);
        uv.push(...half(p.uv, 2, a, b));
      }
      return corners.get(key)!;
    };
    const tri: number[] = [];
    for (let t = 0; t < p.tri.length; t += 3) {
      const [a, b, c] = [p.tri[t], p.tri[t + 1], p.tri[t + 2]];
      const [d, e, f] = [mid(a, b), mid(b, c), mid(c, a)];
      tri.push(a, d, f, d, b, e, f, e, c, d, e, f);
    }
    const four = <T extends number>(a: ArrayLike<T>) => Array.from({ length: a.length * 4 }, (_, k) => a[k >> 2]);
    p = { ...p, pos: new Float64Array(pos), nrm: new Float64Array(nrm), ao: new Float64Array(ao), joints: new Float32Array(joints), point: new Int32Array(point), uv: new Float64Array(uv), tri: new Int32Array(tri), slot: new Uint8Array(four(p.slot)), face: new Int32Array(four(p.face)) };
  }
  return p;
}

/**
 * Looks at the parts from all round (orthographic depth pictures): writes each point's `ao`, the share of the
 * light from the sky and the ground that reaches it, and returns, per part, which triangles show at all.
 */
export function light(parts: Part[], size = 420, views = 110): boolean[][] {
  let reach = 0;
  for (const p of parts) for (let v = 0; v < p.pos.length; v += 3) reach = Math.max(reach, Math.hypot(p.pos[v], p.pos[v + 1] - 0.85, p.pos[v + 2]));
  const depth = new Float32Array(size * size);
  const lit = parts.map((p) => new Float64Array(p.pos.length / 3));
  const all = parts.map((p) => new Float64Array(p.pos.length / 3));
  const seen = parts.map((p) => new Uint8Array(p.pos.length / 3));
  const k = size / 2 / reach;
  for (let i = 0; i < views; i++) {
    const y = 1 - (2 * i + 1) / views;
    const a = i * 2.399963;
    const d = [Math.sqrt(1 - y * y) * Math.cos(a), y, Math.sqrt(1 - y * y) * Math.sin(a)];
    const right = unit(cross(Math.abs(d[1]) > 0.9 ? [1, 0, 0] : [0, 1, 0], d));
    const up = cross(d, right);
    const see = parts.map((p) => {
      const out = new Float32Array(p.pos.length);
      for (let v = 0; v < p.pos.length; v += 3) {
        const q = [p.pos[v], p.pos[v + 1] - 0.85, p.pos[v + 2]];
        out[v] = dot(q, right) * k + size / 2;
        out[v + 1] = dot(q, up) * k + size / 2;
        out[v + 2] = dot(q, d);
      }
      return out;
    });
    depth.fill(-Infinity);
    parts.forEach((p, n) => {
      const s = see[n];
      for (let t = 0; t < p.tri.length; t += 3) {
        const [A, B, C] = [p.point[p.tri[t]] * 3, p.point[p.tri[t + 1]] * 3, p.point[p.tri[t + 2]] * 3];
        const area = (s[B] - s[A]) * (s[C + 1] - s[A + 1]) - (s[C] - s[A]) * (s[B + 1] - s[A + 1]);
        if (Math.abs(area) < 1e-9) continue;
        const x1 = Math.min(size - 1, Math.floor(Math.max(s[A], s[B], s[C])));
        const y1 = Math.min(size - 1, Math.floor(Math.max(s[A + 1], s[B + 1], s[C + 1])));
        for (let py = Math.max(0, Math.ceil(Math.min(s[A + 1], s[B + 1], s[C + 1]))); py <= y1; py++) {
          for (let px = Math.max(0, Math.ceil(Math.min(s[A], s[B], s[C]))); px <= x1; px++) {
            const u = ((s[B] - px) * (s[C + 1] - py) - (s[C] - px) * (s[B + 1] - py)) / area;
            const v = ((s[C] - px) * (s[A + 1] - py) - (s[A] - px) * (s[C + 1] - py)) / area;
            if (u < 0 || v < 0 || u + v > 1) continue;
            const z = u * s[A + 2] + v * s[B + 2] + (1 - u - v) * s[C + 2];
            if (z > depth[py * size + px]) depth[py * size + px] = z;
          }
        }
      }
    });
    // Open sky above, light off the street below.
    const sky = d[1] > 0 ? 0.55 + 0.45 * d[1] : 0.3;
    parts.forEach((p, n) => {
      for (let v = 0; v < p.ao.length; v++) {
        const facing = p.nrm[v * 3] * d[0] + p.nrm[v * 3 + 1] * d[1] + p.nrm[v * 3 + 2] * d[2];
        if (facing <= 0.02) continue;
        const s = see[n];
        const [x, yy] = [Math.round(s[v * 3] + (p.nrm[v * 3] * right[0] + p.nrm[v * 3 + 1] * right[1] + p.nrm[v * 3 + 2] * right[2]) * 1.2), Math.round(s[v * 3 + 1] + (p.nrm[v * 3] * up[0] + p.nrm[v * 3 + 1] * up[1] + p.nrm[v * 3 + 2] * up[2]) * 1.2)];
        all[n][v] += facing * sky;
        if (x < 0 || yy < 0 || x >= size || yy >= size || s[v * 3 + 2] + 0.011 >= depth[yy * size + x]) {
          lit[n][v] += facing * sky;
          if (facing > 0.1) seen[n][v] = 1;
        }
      }
    });
  }
  return parts.map((p, n) => {
    for (let v = 0; v < p.ao.length; v++) p.ao[v] = all[n][v] ? lit[n][v] / all[n][v] : 1;
    let shown = Array.from(p.slot, (_, t) => [0, 1, 2].some((c) => seen[n][p.point[p.tri[t * 3 + c]]]));
    // A margin round what shows, for limbs that move.
    for (let grow = 0; grow < 2; grow++) {
      const near = new Uint8Array(p.ao.length);
      shown.forEach((s, t) => s && [0, 1, 2].forEach((c) => (near[p.point[p.tri[t * 3 + c]]] = 1)));
      shown = shown.map((s, t) => s || [0, 1, 2].some((c) => near[p.point[p.tri[t * 3 + c]]]));
    }
    return shown;
  });
}

/**
 * Sinks what `outer` covers at least `under` metres below it, so a coarser mesh, a bent knee or a turned shoulder
 * doesn't bring it out through the cloth, nor what already stands out by up to `INSIDE`. Returns which points are covered.
 */
export function tuck(p: Part, outer: Part[], under: number, INSIDE = 0.012): Uint8Array {
  const covered = new Uint8Array(p.ao.length);
  const [REACH, CELL] = [0.045, 0.03];
  const grid = new Map<number, number[][]>();
  const id = (x: number, y: number, z: number) => (x + 100) * 65536 + (y + 100) * 256 + z + 100;
  const cells = (lo: number[], hi: number[], see: (key: number) => void) => {
    const [a, b] = [lo, hi].map((q) => q.map((x) => Math.floor(x / CELL)));
    for (let x = a[0]; x <= b[0]; x++) for (let y = a[1]; y <= b[1]; y++) for (let z = a[2]; z <= b[2]; z++) see(id(x, y, z));
  };
  for (const o of outer) {
    for (let t = 0; t < o.slot.length; t++) {
      const c = [0, 1, 2].map((k) => o.point[o.tri[t * 3 + k]] * 3);
      const box = [Math.min, Math.max].map((f) => [0, 1, 2].map((a) => f(o.pos[c[0] + a], o.pos[c[1] + a], o.pos[c[2] + a])));
      const one = c.flatMap((v) => [o.pos[v], o.pos[v + 1], o.pos[v + 2]]);
      cells(box[0], box[1], (key) => (grid.get(key) ?? grid.set(key, []).get(key)!).push(one));
    }
  }
  const moved = p.pos.slice();
  for (let v = 0; v < covered.length; v++) {
    const n = [p.nrm[v * 3], p.nrm[v * 3 + 1], p.nrm[v * 3 + 2]];
    const from = [0, 1, 2].map((a) => p.pos[v * 3 + a] - n[a] * INSIDE);
    const to = [0, 1, 2].map((a) => p.pos[v * 3 + a] + n[a] * REACH);
    let near = Infinity;
    cells(from.map((x, a) => Math.min(x, to[a])), from.map((x, a) => Math.max(x, to[a])), (key) => {
      for (const q of grid.get(key) ?? []) {
        const e1 = [q[3] - q[0], q[4] - q[1], q[5] - q[2]], e2 = [q[6] - q[0], q[7] - q[1], q[8] - q[2]];
        const h = cross(n, e2);
        const det = dot(e1, h);
        if (det > -1e-12) continue; // only cloth facing the same way: not the far side of a thin limb
        const s = [from[0] - q[0], from[1] - q[1], from[2] - q[2]];
        const a = dot(s, h) / det;
        const k = cross(s, e1);
        const b = dot(n, k) / det;
        const t = dot(e2, k) / det;
        if (a >= -0.01 && b >= -0.01 && a + b <= 1.01 && t >= 0 && t <= INSIDE + REACH) near = Math.min(near, t - INSIDE);
      }
    });
    if (near === Infinity) continue;
    covered[v] = 1;
    if (near < under) for (let a = 0; a < 3; a++) moved[v * 3 + a] -= n[a] * (under - near);
  }
  p.pos.set(moved);
  return covered;
}

/**
 * Simplifies a part to about `target` triangles by collapsing points onto their neighbours, least change first
 * (quadric error). A collapse keeps the neighbour's own place, skin weights and texture coordinates, so nothing is
 * blended; texture seams and open edges only shorten along themselves. `matter` weighs how much a place matters.
 */
export function simplify(p: Part, target: number, matter: (v: number) => number = () => 1): Part {
  const n = p.pos.length / 3;
  const quad = new Float64Array(n * 10);
  const plane = (v: number, nx: number, ny: number, nz: number, d: number, w: number) => {
    const q = v * 10;
    quad[q] += w * nx * nx; quad[q + 1] += w * nx * ny; quad[q + 2] += w * nx * nz; quad[q + 3] += w * nx * d;
    quad[q + 4] += w * ny * ny; quad[q + 5] += w * ny * nz; quad[q + 6] += w * ny * d;
    quad[q + 7] += w * nz * nz; quad[q + 8] += w * nz * d; quad[q + 9] += w * d * d;
  };
  const error = (q: number, v: number) => {
    const [x, y, z] = [p.pos[v * 3], p.pos[v * 3 + 1], p.pos[v * 3 + 2]];
    return quad[q] * x * x + 2 * quad[q + 1] * x * y + 2 * quad[q + 2] * x * z + 2 * quad[q + 3] * x + quad[q + 4] * y * y + 2 * quad[q + 5] * y * z + 2 * quad[q + 6] * y + quad[q + 7] * z * z + 2 * quad[q + 8] * z + quad[q + 9];
  };
  const tri = p.tri.slice();
  const alive = new Uint8Array(p.slot.length).fill(1);
  const of: Set<number>[] = Array.from({ length: n }, () => new Set());
  const at = (t: number, k: number) => p.point[tri[t * 3 + k]];
  const edges = new Map<string, number[]>(); // the triangles on each edge, and whether its corners agree
  for (let t = 0; t < alive.length; t++) {
    const [a, b, c] = [at(t, 0), at(t, 1), at(t, 2)];
    if (a === b || b === c || a === c) {
      alive[t] = 0;
      continue;
    }
    const raw = cross(sub(p.pos, b, a), sub(p.pos, c, a));
    const area = Math.hypot(...(raw as [number, number, number])) / 2;
    const m = unit(raw);
    const d = -(m[0] * p.pos[a * 3] + m[1] * p.pos[a * 3 + 1] + m[2] * p.pos[a * 3 + 2]);
    for (const v of [a, b, c]) {
      plane(v, m[0], m[1], m[2], d, area * matter(v) + 1e-9);
      of[v].add(t);
    }
    for (let k = 0; k < 3; k++) {
      const [u, w] = [at(t, k), at(t, (k + 1) % 3)];
      const key = u < w ? `${u},${w}` : `${w},${u}`;
      (edges.get(key) ?? edges.set(key, []).get(key)!).push(t);
    }
  }
  // Open edges and seams hold their line: a wall stands on each, across its triangle.
  const rim = new Uint8Array(n);
  for (const [key, ts] of edges) {
    const [u, w] = key.split(',').map(Number);
    const corner = (t: number, v: number) => [0, 1, 2].map((k) => tri[t * 3 + k]).find((c) => p.point[c] === v);
    const open = ts.length === 1;
    const seam = !open && ts.some((t) => corner(t, u) !== corner(ts[0], u) || corner(t, w) !== corner(ts[0], w));
    if (open) rim[u] = rim[w] = 1;
    if (!open && !seam) continue;
    const t = ts[0];
    const e = sub(p.pos, w, u);
    const wall = unit(cross(e, cross(sub(p.pos, at(t, 1), at(t, 0)), sub(p.pos, at(t, 2), at(t, 0)))));
    const d = -(wall[0] * p.pos[u * 3] + wall[1] * p.pos[u * 3 + 1] + wall[2] * p.pos[u * 3 + 2]);
    for (const v of [u, w]) plane(v, wall[0], wall[1], wall[2], d, dot(e, e) * (open ? 3 : 0.3) * matter(v));
  }
  const isOpen = (u: number, v: number) => [...of[u]].filter((t) => [0, 1, 2].some((k) => at(t, k) === v)).length === 1;

  // A heap of collapses (from, onto, cost), re-checked when they come up.
  const version = new Uint32Array(n);
  type Move = [number, number, number, number, number]; // cost, u, v, version of u, version of v
  const heap: Move[] = [];
  const push = (m: Move) => {
    let i = heap.push(m) - 1;
    for (; i > 0; ) {
      const up = (i - 1) >> 1;
      if (heap[up][0] <= m[0]) break;
      heap[i] = heap[up];
      i = up;
    }
    heap[i] = m;
  };
  const pop = (): Move | undefined => {
    const top = heap[0];
    const last = heap.pop();
    if (!last || !heap.length) return top;
    let i = 0;
    for (;;) {
      let c = 2 * i + 1;
      if (c >= heap.length) break;
      if (c + 1 < heap.length && heap[c + 1][0] < heap[c][0]) c++;
      if (heap[c][0] >= last[0]) break;
      heap[i] = heap[c];
      i = c;
    }
    heap[i] = last;
    return top;
  };
  const offer = (u: number, v: number) => {
    const e = sub(p.pos, u, v);
    push([Math.max(0, error(u * 10, v) + error(v * 10, v)) + dot(e, e) * 1e-6 * matter(u), u, v, version[u], version[v]]);
  };
  const round = (u: number) => new Set([...of[u]].flatMap((t) => [at(t, 0), at(t, 1), at(t, 2)]).filter((v) => v !== u));
  for (let u = 0; u < n; u++) for (const v of round(u)) offer(u, v);
  let left = alive.reduce((a, b) => a + b, 0);
  while (left > target) {
    const m = pop();
    if (!m) break;
    const [, u, v, vu, vv] = m;
    if (version[u] !== vu || version[v] !== vv || !of[u].size) continue;
    const going = [...of[u]].filter((t) => [0, 1, 2].some((k) => at(t, k) === v));
    if (!going.length) continue;
    if (rim[u] && !isOpen(u, v)) continue;
    const rv = round(v);
    if ([...round(u)].filter((x) => rv.has(x)).length !== going.length) continue; // would fold the surface onto itself
    const to = new Map<number, number>();
    let clean = true;
    for (const t of going) {
      const c = [0, 1, 2].map((k) => tri[t * 3 + k]);
      const [cu, cv] = [c.find((x) => p.point[x] === u)!, c.find((x) => p.point[x] === v)!];
      if (to.has(cu) && to.get(cu) !== cv) clean = false;
      to.set(cu, cv);
    }
    for (const t of of[u]) {
      if (going.includes(t)) continue;
      const k = [0, 1, 2].find((x) => at(t, x) === u)!;
      if (!to.has(tri[t * 3 + k])) clean = false; // a texture seam would tear
      const pts = [0, 1, 2].map((x) => at(t, x));
      const before = unit(cross(sub(p.pos, pts[1], pts[0]), sub(p.pos, pts[2], pts[0])));
      pts[k] = v;
      const now = cross(sub(p.pos, pts[1], pts[0]), sub(p.pos, pts[2], pts[0]));
      if (dot(before, unit(now)) < 0.25) clean = false; // a face would flip
      if (!clean) break;
    }
    if (!clean) continue;
    for (const t of going) {
      alive[t] = 0;
      left--;
      for (let k = 0; k < 3; k++) of[at(t, k)].delete(t);
    }
    for (const t of of[u]) {
      const k = [0, 1, 2].find((x) => at(t, x) === u)!;
      tri[t * 3 + k] = to.get(tri[t * 3 + k])!;
      of[v].add(t);
    }
    of[u].clear();
    if (rim[u]) rim[v] = 1;
    for (let k = 0; k < 10; k++) quad[v * 10 + k] += quad[u * 10 + k];
    version[v]++;
    for (const w of round(v)) {
      offer(v, w);
      offer(w, v);
    }
  }
  return filter({ ...p, tri }, (t) => !!alive[t]);
}
