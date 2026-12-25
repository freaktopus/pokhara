// Reads MakeHuman's CC0 data: the base mesh, its body-shape targets, the clothes fitted to it and its skeleton.
// Everything here works in MakeHuman's own space: decimetres, y up, the body facing +z.
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';

/** A mesh as triangles: corner k of triangle t is position `v[3t+k]` and texture coordinate `t[3t+k]`. */
export interface Obj {
  pos: Float64Array;
  uv: Float64Array;
  v: Int32Array;
  t: Int32Array;
  /** Each triangle's group, an index into `groups`. */
  g: Int32Array;
  groups: string[];
}

export function readObj(path: string): Obj {
  const pos: number[] = [];
  const uv: number[] = [];
  const v: number[] = [];
  const t: number[] = [];
  const g: number[] = [];
  const groups: string[] = [''];
  let group = 0;
  for (const line of readFileSync(path, 'utf8').split('\n')) {
    const w = line.trim().split(/\s+/);
    if (w[0] === 'v') pos.push(+w[1], +w[2], +w[3]);
    else if (w[0] === 'vt') uv.push(+w[1], +w[2]);
    else if (w[0] === 'g') {
      group = groups.indexOf(w[1]);
      if (group < 0) group = groups.push(w[1]) - 1;
    } else if (w[0] === 'f') {
      const c = w.slice(1).map((s) => s.split('/').map((n) => +n - 1));
      for (let k = 2; k < c.length; k++) {
        for (const [a, b] of [c[0], c[k - 1], c[k]]) {
          v.push(a);
          t.push(b ?? 0);
        }
        g.push(group);
      }
    }
  }
  if (!uv.length) uv.push(0, 0);
  return { pos: new Float64Array(pos), uv: new Float64Array(uv), v: new Int32Array(v), t: new Int32Array(t), g: new Int32Array(g), groups };
}

const targets = new Map<string, Float64Array>(); // index, dx, dy, dz

function target(file: string): Float64Array | null {
  let d = targets.get(file);
  if (!d) {
    let text: string;
    try {
      text = readFileSync(file, 'utf8');
    } catch {
      return null; // MakeHuman leaves out targets that change nothing
    }
    d = new Float64Array(text.split('\n').filter((l) => /^\d/.test(l)).flatMap((l) => l.trim().split(/\s+/).map(Number)));
    targets.set(file, d);
  }
  return d;
}

export interface Shape {
  gender: 'male' | 'female';
  /** Shares of MakeHuman's age bodies: child (about 12), young (25), old (90). */
  age: Partial<Record<'child' | 'young' | 'old', number>>;
  race: Partial<Record<'asian' | 'caucasian' | 'african', number>>;
  /** -1 (least) to 1 (most), 0 average. */
  muscle?: number;
  weight?: number;
  height?: number;
  /** Detail targets (a file under targets/, without .target) and how much of each. */
  detail?: Record<string, number>;
}

/** The base mesh's positions shaped into one person. */
export function shape(core: string, base: Obj, s: Shape): Float64Array {
  const out = base.pos.slice();
  const add = (file: string, k: number) => {
    const d = k ? target(join(core, 'targets', `${file}.target`)) : null;
    if (d) for (let i = 0; i < d.length; i += 4) for (let a = 0; a < 3; a++) out[d[i] * 3 + a] += d[i + 1 + a] * k;
    return !!d;
  };
  const split = (x: number, kind: string): [string, number][] => [
    [`average${kind}`, 1 - Math.abs(x)],
    [`${x < 0 ? 'min' : 'max'}${kind}`, Math.abs(x)],
  ];
  for (const [age, a] of Object.entries(s.age)) {
    for (const [race, r] of Object.entries(s.race)) add(`macrodetails/${race}-${s.gender}-${age}`, a * r);
    for (const [m, mk] of split(s.muscle ?? 0, 'muscle')) {
      for (const [w, wk] of split(s.weight ?? 0, 'weight')) {
        add(`macrodetails/universal-${s.gender}-${age}-${m}-${w}`, a * mk * wk);
        const h = s.height ?? 0;
        add(`macrodetails/height/${s.gender}-${age}-${m}-${w}-${h < 0 ? 'min' : 'max'}height`, a * mk * wk * Math.abs(h));
      }
    }
  }
  for (const [file, k] of Object.entries(s.detail ?? {})) if (!add(file, k)) throw new Error(`No target ${file}`);
  return out;
}

/** A garment, eye or head of hair made for the base mesh: each of its points hangs on up to three of the body's. */
export interface Fitted {
  obj: Obj;
  on: Int32Array; // 3 per point
  share: Float64Array;
  offset: Float64Array;
  scale: ({ a: number; b: number; size: number } | null)[]; // per axis
  hides: Set<number>; // the body's points it covers
  dir: string;
}

export function readFitted(dir: string): Fitted {
  const file = readdirSync(dir).find((f) => f.endsWith('.mhclo'));
  if (!file) throw new Error(`No .mhclo in ${dir}`);
  const scale: Fitted['scale'] = [null, null, null];
  const hides = new Set<number>();
  const on: number[] = [];
  const share: number[] = [];
  const offset: number[] = [];
  let obj = '';
  let section = '';
  for (const line of readFileSync(join(dir, file), 'utf8').split('\n')) {
    const w = line.trim().split(/\s+/);
    if (!w[0] || w[0].startsWith('#')) continue;
    if (/^[xyz]_scale$/.test(w[0])) scale['xyz'.indexOf(w[0][0])] = { a: +w[1], b: +w[2], size: +w[3] };
    else if (w[0] === 'obj_file') obj = w[1];
    else if (w[0] === 'verts') section = 'verts';
    else if (w[0] === 'delete_verts') section = 'delete';
    else if (/^[a-z]/i.test(w[0])) continue; // other keywords come between `verts` and its rows in some files
    else if (section === 'verts') {
      if (w.length < 9) {
        on.push(+w[0], +w[0], +w[0]);
        share.push(1, 0, 0);
        offset.push(0, 0, 0);
      } else {
        on.push(+w[0], +w[1], +w[2]);
        share.push(+w[3], +w[4], +w[5]);
        offset.push(+w[6], +w[7], +w[8]);
      }
    } else if (section === 'delete') {
      for (let i = 0; i < w.length; i++) {
        if (w[i + 1] === '-') {
          for (let k = +w[i]; k <= +w[i + 2]; k++) hides.add(k);
          i += 2;
        } else hides.add(+w[i]);
      }
    }
  }
  return { obj: readObj(join(dir, obj)), on: new Int32Array(on), share: new Float64Array(share), offset: new Float64Array(offset), scale, hides, dir };
}

/** A fitted mesh's points on a shaped body. */
export function fit(f: Fitted, body: Float64Array): Float64Array {
  const s = f.scale.map((x, a) => (x ? Math.abs(body[x.a * 3 + a] - body[x.b * 3 + a]) / x.size : 1));
  const out = new Float64Array(f.obj.pos.length);
  for (let i = 0; i < out.length / 3; i++) {
    for (let a = 0; a < 3; a++) {
      let p = f.offset[i * 3 + a] * s[a];
      for (let k = 0; k < 3; k++) p += f.share[i * 3 + k] * body[f.on[i * 3 + k] * 3 + a];
      out[i * 3 + a] = p;
    }
  }
  return out;
}

/** The game's joints, in the order engine/game/src/figure.rs poses them: trunk, left arm, right arm, left leg, right leg. */
export const JOINTS = [
  'pelvis', 'spine', 'chest', 'neck', 'head',
  ...['l', 'r'].flatMap((s) => ['clavicle', 'upper', 'fore', 'twist', 'hand', 'knuckle', 'finger'].map((j) => `${j}.${s}`)),
  ...['l', 'r'].flatMap((s) => ['thigh', 'shin', 'foot', 'toes'].map((j) => `${j}.${s}`)),
  'lids', 'eye.l', 'eye.r', // both upper eyelids, and the eyes, turned by the game itself
  'jaw', 'brow', // the lower jaw with its lip and teeth, and both brows, moved by a voice
];

/** Which of the game's joints a MakeHuman bone moves with. */
function jointOf(bone: string, parent: (b: string) => string | null): number {
  const side = bone.endsWith('.L') ? '.l' : bone.endsWith('.R') ? '.r' : '';
  const name = bone.replace(/\.[LR]$/, '');
  const at = (j: string) => JOINTS.indexOf(j);
  if (name === 'root' || name === 'pelvis') return at('pelvis');
  if (/^spine0[45]$/.test(name)) return at('spine');
  if (/^spine|^breast/.test(name)) return at('chest');
  if (/^neck/.test(name)) return at('neck');
  if (name === 'head') return at('head');
  if (name === 'clavicle' || name === 'shoulder01') return at(`clavicle${side}`);
  if (/^upperarm/.test(name)) return at(`upper${side}`);
  if (name === 'lowerarm01') return at(`fore${side}`);
  if (name === 'lowerarm02') return at(`twist${side}`);
  if (/^wrist|^metacarpal|^finger1-/.test(name)) return at(`hand${side}`);
  if (/^finger[2-5]-1/.test(name)) return at(`knuckle${side}`);
  if (/^finger/.test(name)) return at(`finger${side}`);
  if (/^upperleg/.test(name)) return at(`thigh${side}`);
  if (/^lowerleg/.test(name)) return at(`shin${side}`);
  if (name === 'foot') return at(`foot${side}`);
  if (/^toe/.test(name)) return at(`toes${side}`);
  if (name === 'orbicularis03') return at('lids');
  if (name === 'jaw') return at('jaw');
  if (name === 'oculi01') return at('brow');
  const p = parent(bone); // the face's bones
  if (!p) throw new Error(`Bone ${bone} has no joint`);
  return jointOf(p, parent);
}

export interface Rig {
  /** Each base point's share of each joint, `JOINTS.length` per point. */
  weights: Float32Array;
  /** Where a skeleton landmark ('upperarm01.L____head') is on a shaped body. */
  at(body: Float64Array, landmark: string): [number, number, number];
  /** Brings the fingers, spread wide on the base mesh, and the thumb in beside each other, as a hand hangs. */
  relax(body: Float64Array): void;
}

type V3 = [number, number, number];
const minus = (a: V3, b: V3): V3 => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const cross = (a: V3, b: V3): V3 => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const dot = (a: V3, b: V3) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const unit = (a: V3): V3 => { const l = Math.hypot(...a); return [a[0] / l, a[1] / l, a[2] / l]; };

export function readRig(core: string, points: number): Rig {
  const rig = JSON.parse(readFileSync(join(core, 'rigs/default.mhskel'), 'utf8')) as { bones: Record<string, { parent: string | null }>; joints: Record<string, number[]> };
  const { weights: raw } = JSON.parse(readFileSync(join(core, 'rigs/default_weights.mhw'), 'utf8')) as { weights: Record<string, [number, number][]> };
  const J = JOINTS.length;
  const weights = new Float32Array(points * J);
  for (const [bone, list] of Object.entries(raw)) {
    const j = jointOf(bone, (b) => rig.bones[b].parent);
    for (const [v, w] of list) weights[v * J + j] += w;
  }
  for (let v = 0; v < points; v++) {
    let sum = 0;
    for (let j = 0; j < J; j++) sum += weights[v * J + j];
    if (sum > 0) for (let j = 0; j < J; j++) weights[v * J + j] /= sum;
    else weights[v * J] = 1;
  }
  const at: Rig['at'] = (body, landmark) => {
    const ring = rig.joints[landmark];
    if (!ring) throw new Error(`No landmark ${landmark}`);
    const p: V3 = [0, 0, 0];
    for (const v of ring) for (let a = 0; a < 3; a++) p[a] += body[v * 3 + a] / ring.length;
    return p;
  };
  // Each finger's share of every point, and the helper points its joints are measured by.
  const fingers = ['L', 'R'].flatMap((S) => [1, 2, 3, 4, 5].map((f) => {
    const share = new Map<number, number>();
    for (const k of [1, 2, 3]) for (const [v, w] of raw[`finger${f}-${k}.${S}`] ?? []) share.set(v, Math.min(1, (share.get(v) ?? 0) + w));
    for (const j of [`finger${f}-2.${S}____head`, `finger${f}-3.${S}____head`, `finger${f}-3.${S}____tail`]) for (const v of rig.joints[j]) share.set(v, 1);
    return { S, f, share };
  }));
  return {
    weights,
    at,
    relax(body) {
      const from = body.slice();
      for (const { S, f, share } of fingers) {
        const bone = (n: number, end = 'head') => at(from, `finger${n}-${end === 'tail' ? 3 : 1}.${S}____${end}`);
        const along = (n: number) => unit(minus(bone(n, 'tail'), bone(n)));
        const middle = along(3);
        // Out of the back of the hand or the palm: square to the middle finger and the knuckles.
        const across = minus(bone(5), bone(2));
        const flat = unit(cross(middle, across));
        const inPlane = (v: V3): V3 => { const d = dot(v, flat); return unit([v[0] - d * flat[0], v[1] - d * flat[1], v[2] - d * flat[2]]); };
        const mine = inPlane(along(f));
        const angle = Math.atan2(dot(cross(mine, middle), flat), dot(mine, middle)) * (f === 1 ? 0.55 : 0.85);
        const [c, s] = [Math.cos(angle), Math.sin(angle)];
        const o = bone(f);
        for (const [v, w] of share) {
          const p = minus([from[v * 3], from[v * 3 + 1], from[v * 3 + 2]], o);
          const [q, d] = [cross(flat, p), dot(flat, p)];
          for (let a = 0; a < 3; a++) body[v * 3 + a] += w * (p[a] * c + q[a] * s + flat[a] * d * (1 - c) - p[a]);
        }
      }
    },
  };
}
