// Sculpts bagh-chal's tiger and goat (docs/specs/place-games.md): node pipeline/games/build-pieces.ts
//
// Each piece is a solid of blended ellipsoids and tapered limbs, like the lost-wax castings sold in Patan, meshed with
// surface nets and written to public/games/<name>.mesh: uint32 vertex and triangle counts, then per vertex int16 x y z
// (1/16384 of a board square), int8 normal x y z and uint8 patina (how deep in a groove or fold it lies), then uint16
// indices. x is forward, y up; the foot stands on y = 0.
import { mkdirSync, writeFileSync } from 'node:fs';

type V = readonly [number, number, number];
type Solid = (x: number, y: number, z: number) => number;
const OUT = new URL('../../public/games/', import.meta.url).pathname;
mkdirSync(OUT, { recursive: true });
const { hypot, min, max, abs, sin, cos, exp } = Math;

/** An ellipsoid, optionally pitched by `a` radians about z (nose up). */
const egg = ([cx, cy, cz]: V, [rx, ry, rz]: V, a = 0): Solid => {
  const c = cos(a), s = sin(a);
  return (x, y, z) => {
    const dx = x - cx, dy = y - cy, px = (dx * c + dy * s) / rx, py = (dy * c - dx * s) / ry, pz = (z - cz) / rz;
    const k = hypot(px, py, pz), g = hypot(px / rx, py / ry, pz / rz);
    return g < 1e-6 ? -min(rx, ry, rz) : (k * (k - 1)) / g;
  };
};
/** A limb: a chain of points with a radius at each, tapering between them. */
const limb = (...p: (readonly [number, number, number, number])[]): Solid => (x, y, z) => {
  let d = Infinity;
  for (let i = 1; i < p.length; i++) {
    const [ax, ay, az, ar] = p[i - 1], [bx, by, bz, br] = p[i];
    const ux = bx - ax, uy = by - ay, uz = bz - az;
    const t = min(1, max(0, ((x - ax) * ux + (y - ay) * uy + (z - az) * uz) / (ux * ux + uy * uy + uz * uz)));
    d = min(d, hypot(x - ax - ux * t, y - ay - uy * t, z - az - uz * t) - ar - (br - ar) * t);
  }
  return d;
};
/** A smooth curve through points, as a limb. */
const curve = (pts: (readonly [number, number, number, number])[], n = 7): Solid => {
  const out: [number, number, number, number][] = [];
  for (let i = 0; i < pts.length - 1; i++) {
    const [a, b, c, d] = [pts[max(0, i - 1)], pts[i], pts[i + 1], pts[min(pts.length - 1, i + 2)]];
    for (let k = 0; k < n; k++) {
      const t = k / n;
      out.push([0, 1, 2, 3].map((j) => 0.5 * (2 * b[j] + (c[j] - a[j]) * t + (2 * a[j] - 5 * b[j] + 4 * c[j] - d[j]) * t * t + (3 * b[j] - a[j] - 3 * c[j] + d[j]) * t ** 3)) as [number, number, number, number]);
    }
  }
  return limb(...out, pts[pts.length - 1]);
};
const both = (f: (side: 1 | -1) => Solid): Solid => {
  const a = f(1), b = f(-1);
  return (x, y, z) => (z >= 0 ? min(a(x, y, z), z < 0.12 ? b(x, y, z) : Infinity) : min(b(x, y, z), z > -0.12 ? a(x, y, z) : Infinity));
};
/** Melts solids together over `k`. */
const melt = (k: number, ...s: Solid[]): Solid => (x, y, z) => {
  let d = s[0](x, y, z);
  for (let i = 1; i < s.length; i++) {
    const e = s[i](x, y, z), h = max(k - abs(d - e), 0) / k;
    d = min(d, e) - h * h * k * 0.25;
  }
  return d;
};
const cut = (k: number, a: Solid, b: Solid): Solid => (x, y, z) => {
  const d = a(x, y, z), e = -b(x, y, z), h = max(k - abs(d - e), 0) / k;
  return max(d, e) + h * h * k * 0.25;
};
/** A round foot with a softened edge and a turned groove. */
const foot = (r: number, h: number): Solid => (x, y, z) => {
  const q = hypot(x, z), e = 0.018, dx = q - r + e + 0.012 * exp(-(((y - h * 0.5) / 0.012) ** 2)), dy = abs(y - h / 2) - h / 2 + e;
  return min(max(dx, dy), 0) + hypot(max(dx, 0), max(dy, 0)) - e;
};
const box = (v: number, a: number, b: number) => min(1, max(0, (v - a) / (b - a)));

function tiger(): { solid: Solid; groove: Solid } {
  const trunk = melt(
    0.12,
    egg([-0.2, 0.36, 0], [0.18, 0.17, 0.15]), // haunches
    egg([-0.02, 0.36, 0], [0.24, 0.135, 0.125]),
    egg([0.15, 0.39, 0], [0.16, 0.175, 0.15]), // chest and shoulders
    limb([0.2, 0.46, 0, 0.12], [0.29, 0.55, 0, 0.115]), // neck
    both((s) => egg([-0.21, 0.29, s * 0.1], [0.12, 0.135, 0.06], -0.3)), // thighs
  );
  const legs = both((s) =>
    melt(
      0.05,
      limb([0.17, 0.33, s * 0.1, 0.075], [s > 0 ? 0.25 : 0.15, 0.2, s * 0.115, 0.055], [s > 0 ? 0.27 : 0.13, 0.12, s * 0.115, 0.05]),
      egg([(s > 0 ? 0.27 : 0.13) + 0.03, 0.105, s * 0.115], [0.078, 0.045, 0.06]),
      limb([-0.2, 0.26, s * 0.115, 0.08], [s > 0 ? -0.27 : -0.17, 0.19, s * 0.125, 0.052], [s > 0 ? -0.24 : -0.14, 0.12, s * 0.125, 0.05]),
      egg([(s > 0 ? -0.24 : -0.14) + 0.035, 0.105, s * 0.125], [0.08, 0.045, 0.058]),
    ),
  );
  const skull = melt(
    0.06,
    egg([0.35, 0.62, 0], [0.145, 0.135, 0.15]),
    both((s) => egg([0.38, 0.57, s * 0.085], [0.09, 0.085, 0.075])), // cheeks
    egg([0.475, 0.565, 0], [0.075, 0.058, 0.075]), // muzzle
    egg([0.45, 0.525, 0], [0.065, 0.045, 0.055]), // jaw
    limb([0.41, 0.66, 0, 0.045], [0.525, 0.6, 0, 0.026]), // bridge of the nose
  );
  const ears = both((s) => cut(0.02, egg([0.3, 0.755, s * 0.105], [0.035, 0.062, 0.052]), egg([0.34, 0.765, s * 0.108], [0.03, 0.04, 0.03])));
  const eyes = both((s) => egg([0.468, 0.645, s * 0.062], [0.022, 0.024, 0.026]));
  const tail = curve([[-0.33, 0.42, 0, 0.045], [-0.45, 0.42, 0.02, 0.04], [-0.5, 0.56, 0.05, 0.036], [-0.4, 0.68, 0.06, 0.035], [-0.26, 0.68, 0.03, 0.036], [-0.18, 0.76, 0, 0.042], [-0.22, 0.83, -0.02, 0.028]]);
  const body = melt(0.035, melt(0.045, trunk, legs), skull, ears, tail);
  const mouth = limb([0.56, 0.542, 0, 0.012], [0.5, 0.535, 0.06, 0.012], [0.45, 0.545, 0.095, 0.01]);
  const mouth2 = limb([0.56, 0.542, 0, 0.012], [0.5, 0.535, -0.06, 0.012], [0.45, 0.545, -0.095, 0.01]);
  const face: Solid = (x, y, z) => min(mouth(x, y, z), mouth2(x, y, z));
  const sockets = both((s) => egg([0.475, 0.648, s * 0.066], [0.036, 0.033, 0.036]));
  // Chiselled stripes: bands that lean and taper from the spine down the flanks, over the legs, tail and brow.
  const groove: Solid = (x, y, z) => {
    const side = abs(z);
    let g = 0;
    if (x < 0.3) {
      const wave = sin((x + 0.18 * side + 0.05 * sin(y * 19 + x * 5)) * 46);
      g = box(wave, 0.45, 0.85) * box(y, 0.2, 0.3) * (1 - box(x, 0.2, 0.28));
      if (x < -0.33) g = box(sin((hypot(x + 0.36, y - 0.58) * 0.2 + Math.atan2(y - 0.58, x + 0.36) * 0.16) * 46 * 1.6), 0.3, 0.8);
    }
    if (x > 0.24 && y > 0.6) g = max(g, box(sin(abs(z) * 95 + 1.4), 0.4, 0.8) * box(y, 0.66, 0.7) * (1 - box(x, 0.41, 0.45)) * (1 - box(side, 0.1, 0.13)));
    if (x > 0.3 && side > 0.1 && y < 0.66) g = max(g, box(sin((x + y * 0.4) * 80), 0.35, 0.8) * box(side, 0.105, 0.125) * box(y, 0.49, 0.53));
    return y < 0.09 ? 0 : g;
  };
  const carved: Solid = (x, y, z) => body(x, y, z) + 0.011 * groove(x, y, z);
  const head = cut(0.012, cut(0.02, carved, sockets), face);
  return { solid: melt(0.02, foot(0.345, 0.07), (x, y, z) => min(head(x, y, z), eyes(x, y, z))), groove };
}

function goat(): { solid: Solid; groove: Solid } {
  const trunk = melt(
    0.09,
    egg([-0.13, 0.34, 0], [0.13, 0.125, 0.115]),
    egg([0.0, 0.33, 0], [0.18, 0.125, 0.12]),
    egg([0.1, 0.35, 0], [0.12, 0.13, 0.105]),
    limb([0.12, 0.38, 0, 0.09], [0.185, 0.5, 0, 0.068], [0.21, 0.58, 0, 0.058]),
  );
  const legs = both((s) =>
    melt(
      0.03,
      limb([0.12, 0.3, s * 0.06, 0.055], [0.135, 0.18, s * 0.068, 0.034], [0.13, 0.09, s * 0.07, 0.032]),
      limb([-0.15, 0.3, s * 0.065, 0.065], [-0.19, 0.19, s * 0.072, 0.036], [-0.16, 0.09, s * 0.075, 0.032]),
      egg([0.14, 0.085, s * 0.07], [0.042, 0.032, 0.036]),
      egg([-0.15, 0.085, s * 0.075], [0.042, 0.032, 0.036]),
    ),
  );
  const head = melt(
    0.045,
    egg([0.225, 0.615, 0], [0.085, 0.072, 0.066]),
    limb([0.25, 0.605, 0, 0.055], [0.355, 0.545, 0, 0.036]),
    egg([0.36, 0.538, 0], [0.04, 0.034, 0.034]),
    limb([0.315, 0.51, 0, 0.022], [0.3, 0.44, 0, 0.007]), // beard
  );
  const ears = both((s) => limb([0.19, 0.625, s * 0.055, 0.02], [0.175, 0.6, s * 0.115, 0.026], [0.18, 0.55, s * 0.15, 0.011]));
  const horns = both((s) => curve([[0.215, 0.665, s * 0.028, 0.03], [0.19, 0.76, s * 0.045, 0.027], [0.11, 0.82, s * 0.072, 0.022], [0.02, 0.8, s * 0.1, 0.015], [-0.02, 0.74, s * 0.115, 0.009]]));
  const tail = curve([[-0.24, 0.4, 0, 0.03], [-0.29, 0.45, 0, 0.028], [-0.285, 0.51, 0, 0.014]]);
  const eyes = both((s) => egg([0.272, 0.625, s * 0.052], [0.016, 0.015, 0.014]));
  const body = melt(0.03, melt(0.04, trunk, legs), head, tail);
  const mouth = both((s) => limb([0.4, 0.527, 0, 0.006], [0.345, 0.523, s * 0.036, 0.006]));
  // Rings round the horns and a combed coat along the belly.
  const groove: Solid = (x, y, z) => {
    if (y > 0.665 || (y > 0.7 && x < 0.2)) return box(sin(Math.atan2(y - 0.66, x - 0.06) * 34), 0.1, 0.7);
    if (x < 0.14 && y > 0.2 && y < 0.36) return 0.75 * box(sin((x * 1 + 0.25 * y + 0.012 * sin(y * 60)) * 95), 0.1, 0.8) * (1 - box(y, 0.31, 0.36)) * box(y, 0.2, 0.24);
    return 0;
  };
  const all = melt(0.014, body, horns, ears);
  const carved: Solid = (x, y, z) => all(x, y, z) + 0.007 * groove(x, y, z);
  const cutFace = cut(0.008, carved, mouth);
  return { solid: melt(0.018, foot(0.27, 0.06), (x, y, z) => min(cutFace(x, y, z), eyes(x, y, z))), groove };
}

/** Naive surface nets over a box, `step` apart. */
function mesh(solid: Solid, groove: Solid, lo: V, hi: V, step: number) {
  const n = lo.map((l, i) => Math.ceil((hi[i] - l) / step) + 1);
  const [nx, ny, nz] = n, at = (i: number, j: number, k: number) => i + nx * (j + ny * k);
  const d = new Float32Array(nx * ny * nz);
  for (let k = 0; k < nz; k++) for (let j = 0; j < ny; j++) for (let i = 0; i < nx; i++) d[at(i, j, k)] = solid(lo[0] + i * step, lo[1] + j * step, lo[2] + k * step);
  const id = new Int32Array(d.length).fill(-1), pos: number[] = [], tri: number[] = [];
  for (let k = 0; k < nz - 1; k++) {
    for (let j = 0; j < ny - 1; j++) {
      for (let i = 0; i < nx - 1; i++) {
        let c = 0, sx = 0, sy = 0, sz = 0;
        for (let e = 0; e < 12; e++) {
          const axis = e >> 2, u = e & 1, v = (e >> 1) & 1;
          const a = axis === 0 ? [0, u, v] : axis === 1 ? [u, 0, v] : [u, v, 0], b = a.slice();
          b[axis] = 1;
          const p = d[at(i + a[0], j + a[1], k + a[2])], q = d[at(i + b[0], j + b[1], k + b[2])];
          if (p < 0 === q < 0) continue;
          const t = p / (p - q);
          sx += a[0] + (b[0] - a[0]) * t;
          sy += a[1] + (b[1] - a[1]) * t;
          sz += a[2] + (b[2] - a[2]) * t;
          c++;
        }
        if (!c) continue;
        id[at(i, j, k)] = pos.length / 3;
        pos.push(lo[0] + (i + sx / c) * step, lo[1] + (j + sy / c) * step, lo[2] + (k + sz / c) * step);
      }
    }
  }
  const quad = (a: number, b: number, c: number, e: number, flip: boolean) => tri.push(...(flip ? [a, c, b, a, e, c] : [a, b, c, a, c, e]));
  for (let k = 1; k < nz - 1; k++) {
    for (let j = 1; j < ny - 1; j++) {
      for (let i = 1; i < nx - 1; i++) {
        const s = d[at(i, j, k)] < 0;
        if (s !== d[at(i + 1, j, k)] < 0) quad(id[at(i, j - 1, k - 1)], id[at(i, j, k - 1)], id[at(i, j, k)], id[at(i, j - 1, k)], !s);
        if (s !== d[at(i, j + 1, k)] < 0) quad(id[at(i - 1, j, k - 1)], id[at(i - 1, j, k)], id[at(i, j, k)], id[at(i, j, k - 1)], !s);
        if (s !== d[at(i, j, k + 1)] < 0) quad(id[at(i - 1, j - 1, k)], id[at(i, j - 1, k)], id[at(i, j, k)], id[at(i - 1, j, k)], !s);
      }
    }
  }
  const count = pos.length / 3, vert = Buffer.alloc(count * 10), e = step * 0.6;
  for (let v = 0; v < count; v++) {
    let [x, y, z] = [pos[v * 3], pos[v * 3 + 1], pos[v * 3 + 2]];
    const grad = (): V => {
      const g = [solid(x + e, y, z) - solid(x - e, y, z), solid(x, y + e, z) - solid(x, y - e, z), solid(x, y, z + e) - solid(x, y, z - e)], l = hypot(...g) || 1;
      return [g[0] / l, g[1] / l, g[2] / l];
    };
    let g = grad();
    for (let r = 0; r < 2; r++) {
      const s = max(-step, min(step, solid(x, y, z))) * 0.8; // onto the true surface: surface nets sit a little inside
      [x, y, z] = [x - g[0] * s, max(0, y - g[1] * s), z - g[2] * s];
      g = grad();
    }
    // Patina gathers where the surface around closes in, and in the chiselling.
    let open = 0;
    for (const r of [0.03, 0.07, 0.13]) open += min(1, max(0, solid(x + g[0] * r, y + g[1] * r, z + g[2] * r) / r)) / 3;
    const dark = min(1, max(1 - open, 0) * 1.1 + 0.75 * groove(x, y, z));
    vert.writeInt16LE(Math.round(x * 16384), v * 10);
    vert.writeInt16LE(Math.round(y * 16384), v * 10 + 2);
    vert.writeInt16LE(Math.round(z * 16384), v * 10 + 4);
    g.forEach((c, i) => vert.writeInt8(Math.round(c * 127), v * 10 + 6 + i));
    vert.writeUInt8(Math.round(dark * 255), v * 10 + 9);
  }
  if (count > 65535) throw new Error(`${count} vertices: too many for 16-bit indices`);
  return Buffer.concat([Buffer.from(new Uint32Array([count, tri.length / 3]).buffer), vert, Buffer.from(new Uint16Array(tri).buffer)]);
}

for (const [name, piece, lo, hi, step] of [
  ['tiger', tiger(), [-0.6, -0.03, -0.4], [0.62, 0.92, 0.4], 0.0165],
  ['goat', goat(), [-0.35, -0.03, -0.32], [0.45, 0.9, 0.32], 0.015],
] as const) {
  const data = mesh(piece.solid, piece.groove, lo, hi, step);
  writeFileSync(`${OUT}${name}.mesh`, data);
  console.log(`${name}: ${data.readUInt32LE(0)} vertices, ${data.readUInt32LE(4)} triangles, ${Math.round(data.length / 1024)} kB`);
}
