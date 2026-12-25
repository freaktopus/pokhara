// Leaves, grass and flowers for the game (docs/decisions/0021): run with
//   node pipeline/textures/build-foliage.ts
// Poses photographed plant models (Poly Haven, CC0) into clusters of leaves, adds banana, bamboo and chir pine drawn here,
// and writes public/textures/foliage.webp: COLS × ROWS cells of colour, and beside them the same cells' outlines in
// grey (a canvas would spoil colours under a clear pixel). The engine names the cells in the same order
// (engine/game/src/textures.rs, `Leaf`).
import { mkdirSync } from 'node:fs';
import sharp from 'sharp';
import { studio, type Thing } from './render.ts';

const CELL = 512;
const COLS = 4;
const ROWS = 4;
const OUT = new URL('../../public/textures/', import.meta.url).pathname;

let seed = 7;
const rnd = () => ((seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0) / 2 ** 32);
const between = (a: number, b: number) => a + (b - a) * rnd();

/** `n` copies of `id`, each turned about its own `pivot` (a point of the model, in its metres), scattered over a disc
 * `r` across its radius and leaning outward, overlapping like the leaves of a bough. */
function spray(id: string, pivot: [number, number, number], n: number, r: number, scale: number, only?: string, cut?: number): Thing[] {
  return Array.from({ length: n }, (_, k) => {
    const a = k * 137.5 + between(-20, 20);
    const ring = Math.sqrt((k + 0.3) / n) * r;
    const rad = (a * Math.PI) / 180;
    return { id, only, pivot, cut, scale: scale * between(0.8, 1.15), at: [-Math.sin(rad) * ring, Math.cos(rad) * ring, between(-0.5, 0.5)], turn: [between(-30, 30), between(0, 360), a + between(-35, 35)] } satisfies Thing;
  });
}

/** `n` boughs, each what grows within `ball` metres of a spot between `lo` and `hi` in the crown of `id`, laid over a
 * disc `r` across its radius: every leaf at its true size, with sky between the boughs. */
function boughs(id: string, lo: number[], hi: number[], n: number, ball: number, r: number, extra: Partial<Thing>): Thing[] {
  return Array.from({ length: n }, (_, k) => {
    const [ring, rad] = [Math.sqrt((k + 0.3) / n) * r, (k * 137.5 * Math.PI) / 180];
    const pivot = lo.map((v, j) => between(v, hi[j])) as [number, number, number];
    return { id, ball, pivot, at: [-Math.sin(rad) * ring, Math.cos(rad) * ring, between(-0.3, 0.3)], turn: [between(-25, 25), between(0, 360), between(-25, 25)], ...extra } satisfies Thing;
  });
}

const svg = (body: string) => Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="${CELL * 2}" height="${CELL * 2}" viewBox="0 0 512 512">${body}</svg>`);
const rgb = (r: number, g: number, b: number) => `rgb(${r | 0},${g | 0},${b | 0})`;

/** A banana leaf: a long paddle with a pale midrib, fine veins and wind-torn edges, its stalk at the bottom. */
function banana(): string {
  let out = '';
  const half = (t: number) => 88 * Math.sin(Math.PI * Math.min(1, t * 0.94 + 0.05)) ** 0.6;
  const [y0, y1] = [452, 18];
  const bend = (t: number) => 256 + Math.sin(t * 2.2) * 26;
  for (const side of [-1, 1]) {
    let t = 0;
    while (t < 1) {
      const step = between(0.03, 0.13);
      const t1 = Math.min(1, t + step);
      const y = (u: number) => y0 + (y1 - y0) * u;
      const g = between(0.85, 1.12) * (side > 0 ? 1 : 0.86);
      const droop = between(6, 22);
      const gap = rnd() < 0.45 ? between(0.004, 0.014) : 0;
      out += `<path d="M${bend(t)} ${y(t)} Q${bend(t) + side * half(t) * 0.6} ${y(t) - 14} ${bend(t) + side * half(t)} ${y(t) + droop} L${bend(t1) + side * half(t1)} ${y(t1 - gap) + droop} Q${bend(t1) + side * half(t1) * 0.6} ${y(t1 - gap) - 14} ${bend(t1)} ${y(t1)} Z" fill="${rgb(92 * g, 128 * g, 48 * g)}"/>`;
      for (let v = t; v < t1; v += 0.011) out += `<path d="M${bend(v)} ${y(v)} Q${bend(v) + side * half(v) * 0.6} ${y(v) - 14} ${bend(v) + side * half(v) * 0.97} ${y(v) + droop - 2}" stroke="rgba(40,62,20,0.35)" stroke-width="0.9" fill="none"/>`;
      if (rnd() < 0.4) out += `<path d="M${bend(t) + side * half(t) * 0.88} ${y(t) + droop * 0.6} L${bend(t) + side * half(t)} ${y(t) + droop} L${bend(t1) + side * half(t1)} ${y(t1) + droop}" stroke="rgb(142,112,52)" stroke-width="3" fill="none"/>`;
      t = t1;
    }
  }
  const rib = Array.from({ length: 24 }, (_, k) => `${bend(k / 23)},${y0 + (y1 - y0) * (k / 23)}`).join(' ');
  return `${out}<polyline points="${bend(0)},512 ${rib}" stroke="rgb(168,178,104)" stroke-width="7" fill="none"/><polyline points="${rib}" stroke="rgb(120,138,66)" stroke-width="2" fill="none"/>`;
}

/** A spray of bamboo: thin arching twigs with narrow pointed leaves hanging from them. */
function bamboo(): string {
  let out = '';
  for (let k = 0; k < 26; k++) {
    const a = between(-Math.PI, Math.PI);
    const len = between(110, 225);
    const p = (t: number) => [256 + Math.sin(a) * len * t, 256 - Math.cos(a) * len * t + 60 * t * t];
    out += `<path d="M256 256 Q${p(0.5).join(' ')} ${p(1).join(' ')}" stroke="rgb(138,138,70)" stroke-width="2.2" fill="none"/>`;
    for (let j = 0; j < 15; j++) {
      const t = between(0.15, 1);
      const [x, y] = p(t);
      const turn = 180 + between(-70, 70);
      const l = between(34, 62);
      const g = between(0.7, 1.25) * (0.75 + 0.25 * t);
      out += `<path d="M0 0 Q${l * 0.1} ${-l * 0.35} 0 ${-l} Q${-l * 0.1} ${-l * 0.35} 0 0Z" transform="translate(${x} ${y}) rotate(${turn})" fill="${rgb(106 * g, 128 * g, 54 * g)}"/>`;
    }
  }
  return out;
}

/** The end of a pine twig at `x`, `y` growing toward `way` (radians, 0 up): `n` needles `len` long, fanned out and hanging a little. */
function needles(x: number, y: number, way: number, n: number, len: number, wide: number, light: number): string {
  return Array.from({ length: n }, (_, k) => {
    const a = way + between(-1, 1) * between(0.4, 2.6);
    const l = len * between(0.7, 1.1);
    const [dx, dy] = [Math.sin(a) * l, -Math.cos(a) * l];
    const g = light * between(0.5, 1.3) * (0.55 + (0.65 * k) / n);
    return `<path d="M${x} ${y} Q${x + dx * 0.55} ${y + dy * 0.55 - len * 0.05} ${x + dx} ${y + dy + len * 0.12}" stroke="${rgb(96 * g, 114 * g, 70 * g)}" stroke-width="${wide}" stroke-linecap="round" fill="none"/>`;
  }).join('');
}

/** A bough of chir pine from its end: shoots every way, each a plume of needles swept toward its tip. Small on the
 * screen it must stay feathery, so light and dark differ from needle to needle and never from plume to plume. */
function chir(): string {
  let out = '';
  for (let k = 0; k < 30; k++) {
    const a = k * 2.4 + between(-0.3, 0.3);
    const from = 105 * (1 - k / 30); // the outer shoots first, the inner ones over them
    const r = between(60, 125);
    for (let i = 0; i < 60; i++) {
      const t = Math.sqrt(i / 60);
      const [x, y] = [256 + Math.sin(a) * (from + r * t), 256 - Math.cos(a) * (from + r * t)];
      const way = a + between(-1, 1) * (1.25 - 0.45 * t);
      const l = between(24, 50);
      const g = between(0.5, 1.3) * (0.55 + 0.6 * t);
      out += `<path d="M${x} ${y} l${Math.sin(way) * l} ${-Math.cos(way) * l + 4}" stroke="${rgb(94 * g, 112 * g, 72 * g)}" stroke-width="1.6" stroke-linecap="round"/>`;
    }
  }
  return out;
}

/** A whole chir pine from afar, 0.62 as wide as it is tall: a bare trunk, then upswept boughs under a round, open top. */
function chirTree(): string {
  let out = '<path d="M151 512 L154 250 L153 60 L156 60 L161 250 L166 512Z" fill="rgb(92,74,60)"/>';
  for (let k = 0; k < 44; k++) {
    const t = (k + between(0, 0.8)) / 44;
    const side = rnd() < 0.5 ? 1 : -1;
    const reach = 140 * Math.sqrt(Math.max(0.02, 1 - ((t - 0.2) / 0.81) ** 2)) * (1 - 0.45 * t) * between(0.22, 1.05);
    const y = 325 - 275 * t + between(-12, 12);
    const at = (s: number) => [158 + side * reach * s, y - reach * (0.1 * s + (0.25 + 0.4 * t) * s * s)];
    out += `<path d="M158 ${y} Q${at(0.5).join(' ')} ${at(1).join(' ')}" stroke="rgb(92,72,56)" stroke-width="${3.4 - 2 * t}" fill="none"/>`;
    for (const s of [0.3, 0.5, 0.68, 0.85, 1]) {
      const [x, v] = at(s);
      out += needles(x + between(-7, 7), v + between(-6, 6), side * 0.7, 26, 15, 1.7, (0.72 + 0.35 * s) * (0.8 + 0.35 * t));
    }
  }
  return `<g transform="scale(${1 / 0.62} 1)">${out}${needles(155, 58, 0, 40, 20, 1.7, 1.15)}</g>`;
}

/** `draw`, leaving the run of chance for the cells after it as it was, but for `used` steps. */
function apart(draw: () => string, used: number): string {
  const was = seed;
  const out = draw();
  seed = was;
  for (let k = 0; k < used; k++) rnd();
  return out;
}

const s = await studio();
const draw = (body: string) => sharp(svg(body)).resize(CELL, CELL).ensureAlpha().png().toBuffer();
/** A cell filled by `box`, whatever its shape: the engine stretches it back over a card of the box's proportions. */
const shot = (things: Thing[], box: [number, number, number, number] | undefined, extra: object = {}) => s.shoot({ things, box, width: CELL, height: CELL, contrast: 0.55, ...extra });
/** Copies of one plant side by side along the ground, each put back on its own root. */
async function row(id: string, parts: string[], n: number, width: number, scale: number): Promise<Thing[]> {
  const info = (await s.page.evaluate((i) => (window as unknown as { sizes(id: string): Promise<{ parts: [string, number[], number[]][] }> }).sizes(i), id)).parts;
  return Array.from({ length: n }, (_, k) => {
    const [name, lo, hi] = info.filter(([p]) => parts.some((q) => p.includes(q)))[k % parts.length];
    const sc = scale * between(0.8, 1.2);
    const x = ((k + 0.5) / n - 0.5) * width + between(-0.04, 0.04) * width;
    const flip = rnd() < 0.5 ? 180 : 0;
    const cx = ((lo[0] + hi[0]) / 2) * (flip ? -1 : 1);
    return { id, only: `^${name}$`, scale: sc, at: [x - cx * sc, 0, between(-0.2, 0.2)] as [number, number, number], turn: [0, flip, 0] as [number, number, number] };
  });
}
const { model } = await import('./polyhaven.ts');
for (const id of ['grass_medium_01', 'grass_medium_02', 'nettle_plant', 'fern_02', 'anthurium_botany_01', 'shrub_01', 'periwinkle_plant', 'potted_plant_02', 'jacaranda_tree', 'island_tree_02', 'tree_small_02']) await model(id);

/** All that isn't leaves, by its material's name. */
const BARK = '^(?!.*leaves)';
/** A cell's picture, the average light its leaves are brought to (0..255) and how much of their colour is kept. */
type Cell = [Buffer, number, number?];
const cells: Cell[] = [
  /* Wide     */ [await shot([{ id: 'jacaranda_tree' }], [-12.7, 11.9, 1.5, 19.6]), 74, 0.85],
  /* Round    */ [await shot([{ id: 'island_tree_02', pivot: [0, 1.1, 0.9] }], [-2.15, 2.25, 0, 2.4]), 74, 0.8],
  /* Tall     */ [await shot([{ id: 'tree_small_02', pivot: [0.15, 1.7, 0.7] }], [-1.6, 1.6, 0, 2.9]), 76, 0.7],
  /* PineTree */ [await draw(apart(chirTree, 0)), 78, 0.95],
  /* Broad    */ [await shot(boughs('island_tree_02', [-1.3, 2.1, 0], [1.4, 2.9, 2], 20, 0.62, 0.72, { bare: BARK }), [-1.15, 1.15, -1.15, 1.15], { contrast: 0.8 }), 80, 0.8],
  /* Airy     */ [await shot(boughs('jacaranda_tree', [-7, 11, -5], [7, 16, 5], 22, 0.8, 0.8, { bare: BARK }), [-1.35, 1.35, -1.35, 1.35], { contrast: 0.8 }), 80, 0.8],
  /* Dense    */ [await shot(boughs('tree_small_02', [-0.6, 2.8, 0], [1, 4, 1.6], 18, 0.6, 0.72, { bare: BARK }), [-1.15, 1.15, -1.15, 1.15], { contrast: 0.8 }), 80, 0.7],
  /* Pine     */ [await draw(apart(chir, 30)), 84, 0.95],
  /* Bamboo   */ [await draw(bamboo()), 100, 0.9],
  /* Banana   */ [await draw(banana()), 100, 0.85],
  /* Grass    */ [await shot(await row('grass_medium_01', ['large_', 'small_'], 20, 0.5, 1.5), [-0.3, 0.3, -0.005, 0.22]), 92, 1],
  /* DryGrass */ [await shot(await row('grass_medium_02', ['_b', '_c', '_d', '_e'], 12, 0.8, 1.25), [-0.5, 0.5, -0.005, 0.5]), 112, 0.9],
  /* Weeds    */ [await shot([...(await row('nettle_plant', ['tall', 'medium'], 12, 0.4, 1.4)), ...(await row('shrub_01', ['_a'], 1, 0.4, 0.2))], [-0.28, 0.28, -0.005, 0.28]), 84, 0.95],
  /* Fern     */ [await shot([...(await row('fern_02', ['_b', '_c'], 3, 0.5, 0.9)), ...(await row('anthurium_botany_01', ['01_b', '01_c'], 2, 0.5, 0.9))], [-0.65, 0.65, -0.01, 0.65]), 84, 0.95],
  /* Flowers  */ [await shot(spray('periwinkle_plant', [0.25, 0.28, 0], 44, 0.36, 0.85, 'plant_02'), [-0.6, 0.6, -0.6, 0.6]), 100, 1.15],
  /* Potted   */ [await shot([{ id: 'potted_plant_02', only: 'leaves', pivot: [-0.04, 0.3, -0.1] }, { id: 'potted_plant_02', only: 'leaves', pivot: [-0.04, 0.3, -0.1], turn: [0, 130, 0] }], [-0.42, 0.42, 0, 0.56]), 90, 0.9],
];
await s.close();

const W = CELL * COLS;
const H = CELL * ROWS;
const out = Buffer.alloc(W * 2 * H * 3);
for (const [k, [png, light, sat = 1]] of cells.entries()) {
  const px = await sharp(png).raw().toBuffer();
  // Colour under clear pixels: spread from the nearest leaf, so that the mip chain doesn't darken the edges.
  const c = new Float32Array(CELL * CELL * 3);
  const a = new Float32Array(CELL * CELL);
  for (let i = 0; i < CELL * CELL; i++) {
    a[i] = px[i * 4 + 3] / 255;
    for (let j = 0; j < 3; j++) c[i * 3 + j] = px[i * 4 + j];
  }
  let known = Float32Array.from(a, (v) => (v > 0.3 ? 1 : 0));
  for (let pass = 0; pass < 24; pass++) {
    const next = known.slice();
    for (let y = 0; y < CELL; y++)
      for (let x = 0; x < CELL; x++) {
        const i = y * CELL + x;
        if (known[i]) continue;
        const sum = [0, 0, 0];
        let n = 0;
        for (const [dx, dy] of [[-1, 0], [1, 0], [0, -1], [0, 1]]) {
          const [u, v] = [x + dx, y + dy];
          if (u < 0 || v < 0 || u >= CELL || v >= CELL || !known[v * CELL + u]) continue;
          n++;
          for (let j = 0; j < 3; j++) sum[j] += c[(v * CELL + u) * 3 + j];
        }
        if (n) {
          for (let j = 0; j < 3; j++) c[i * 3 + j] = sum[j] / n;
          next[i] = 1;
        }
      }
    known = next;
  }
  const grey = (i: number) => 0.2126 * c[i] + 0.7152 * c[i + 1] + 0.0722 * c[i + 2];
  let [sum, n] = [0, 0];
  for (let i = 0; i < CELL * CELL; i++) if (a[i] > 0.5) [sum, n] = [sum + grey(i * 3), n + 1];
  const gain = light / (sum / n);
  const mean = [0, 0, 0];
  let area = 0;
  for (let i = 0; i < CELL * CELL; i++) {
    const g = grey(i * 3);
    for (let j = 0; j < 3; j++) c[i * 3 + j] = Math.max(0, (g + (c[i * 3 + j] - g) * sat) * gain);
    if (known[i]) for (let j = 0; j < 3; j++) mean[j] += c[i * 3 + j];
  }
  const total = known.reduce((p, v) => p + v, 0);
  for (let i = 0; i < CELL * CELL; i++) {
    area += a[i];
    const [x, y] = [(k % COLS) * CELL + (i % CELL), Math.floor(k / COLS) * CELL + Math.floor(i / CELL)];
    const at = (y * W * 2 + x) * 3;
    for (let j = 0; j < 3; j++) {
      out[at + j] = Math.min(255, known[i] ? c[i * 3 + j] : mean[j] / total);
      out[at + W * 3 + j] = Math.round(a[i] * 255);
    }
  }
  console.log(`cell ${k}: average ${mean.map((v) => (v / total).toFixed(0)).join(' ')}, covers ${((area / (CELL * CELL)) * 100).toFixed(0)}%`);
}
mkdirSync(OUT, { recursive: true });
const f = await sharp(out, { raw: { width: W * 2, height: H, channels: 3 } }).resize(W, H / 2, { kernel: 'cubic' }).webp({ quality: 74, smartSubsample: true, effort: 6 }).toFile(`${OUT}foliage.webp`);
console.log(`foliage.webp ${(f.size / 1024).toFixed(0)} kB`);
