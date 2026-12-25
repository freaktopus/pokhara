// Builds the people of Saptara (public/people/): real human bodies dressed for Pokhara, from MakeHuman's CC0 base
// mesh, body shapes, skins, hair and clothes, with the topi, sari, shawls, daura, packs and life vest made here.
//
//   node pipeline/people/build-people.ts          (needs `unzip`, `tar` and, the first time, about 800 MB of downloads)
//
// For each person in cast.ts: shape the body, fit the clothes, drop what nobody can see, work out how much sky
// reaches each point, and simplify to a near mesh and a far one. All share one texture atlas, its cloth in greys
// so the game can dye it, with the folds of the clothes' normal maps shaded in. engine/game/src/figure.rs reads it.
import { execFile, execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { basename, join } from 'node:path';
import { promisify } from 'node:util';
import { deserialize, serialize } from 'node:v8';
import { gzipSync } from 'node:zlib';
import sharp from 'sharp';
import { CAST, GROUPS, SLOTS, type Patch, type Person, type Slot, type Wear } from './cast.ts';
import { JOINTS, fit, readFitted, readObj, readRig, shape, type Fitted } from './makehuman.ts';
import { clip, filter, light, normals, simplify, subdivide, tuck, type Part } from './mesh.ts';

const ROOT = new URL('../../', import.meta.url).pathname;
const CACHE = join(ROOT, 'pipeline/.cache/makehuman');
const OUT = process.env.OUT ?? join(ROOT, 'public/people');
const J = JOINTS.length;
const FAR = 850; // triangles, about, without the helmet, vest and pack
const ATLAS = 2048; // wide
const TALL = 1024;

// ---- The sources: every one CC0 1.0 (see CREDITS.md) ----------------------------------------------------------

const PACKS = 'https://files.makehumancommunity.org/asset_packs';
const SOURCES: Record<string, string> = {
  core: 'https://codeload.github.com/makehumancommunity/makehuman/tar.gz/refs/heads/master',
  system: `${PACKS}/makehuman_system_assets/makehuman_system_assets_cc0.zip`,
  ...Object.fromEntries(['shirts01', 'pants01', 'hats02', 'suits01', 'shoes01', 'dress01', 'hair01'].map((p) => [`${p}_cc0`, `${PACKS}/${p}/${p}_cc0.zip`])),
};

async function sources(): Promise<void> {
  for (const [name, url] of Object.entries(SOURCES)) {
    const dir = join(CACHE, name);
    if (existsSync(dir)) continue;
    const archive = join(CACHE, 'packs', name + (url.endsWith('.zip') ? '.zip' : '.tar.gz'));
    mkdirSync(join(CACHE, 'packs'), { recursive: true });
    if (!existsSync(archive)) {
      console.log(`fetching ${url}`);
      const res = await fetch(url);
      if (!res.ok) throw new Error(`${url}: HTTP ${res.status}`);
      writeFileSync(archive, new Uint8Array(await res.arrayBuffer()));
    }
    mkdirSync(dir);
    if (name === 'core') execFileSync('tar', ['xzf', archive, '-C', dir, '--strip-components=3', '--wildcards', '*/makehuman/data/3dobjs/*', '*/makehuman/data/rigs/*', '*/makehuman/data/targets/*.target', '*/makehuman/data/eyes/*']);
    else execFileSync('unzip', ['-q', '-o', archive, '-d', dir]);
  }
}
await sources();

const CORE = join(CACHE, 'core');
const base = readObj(join(CORE, '3dobjs/base.obj'));
const rig = readRig(CORE, base.pos.length / 3);
const fitted = new Map<string, Fitted>();
const wardrobe = (dir: string) => fitted.get(dir) ?? fitted.set(dir, readFitted(join(CACHE, dir))).get(dir)!;

// ---- Textures -------------------------------------------------------------------------------------------------

interface Picture {
  w: number;
  h: number;
  px: Uint8Array; // RGBA
}
const pictures = new Map<string, Promise<Picture>>();
const picture = (path: string): Promise<Picture> =>
  pictures.get(path) ??
  pictures
    .set(path, sharp(path, { limitInputPixels: false }).ensureAlpha().raw().toBuffer({ resolveWithObject: true }).then(({ data, info }) => ({ w: info.width, h: info.height, px: new Uint8Array(data) })))
    .get(path)!;
/** The colour at a texture coordinate (v up). */
const look = (p: Picture, u: number, v: number): number[] => {
  const x = Math.min(p.w - 1, Math.max(0, Math.floor((u - Math.floor(u)) * p.w)));
  const y = Math.min(p.h - 1, Math.max(0, Math.floor((1 - (v - Math.floor(v))) * p.h)));
  return [0, 1, 2, 3].map((k) => p.px[(y * p.w + x) * 4 + k]);
};
const linear = (c: number) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
const encoded = (c: number) => (c <= 0.0031308 ? c * 12.92 : 1.055 * c ** (1 / 2.4) - 0.055);
const LINEAR = Float32Array.from({ length: 256 }, (_, k) => linear(k / 255));

/** A garment's texture files, as its material names them. */
function cloth(dir: string): { diffuse: string; normal?: string; ao?: string } {
  const at = join(CACHE, dir);
  const mat = readdirSync(at).find((f) => f.endsWith('.mhmat'));
  const text = mat ? readFileSync(join(at, mat), 'utf8') : '';
  const of = (key: string) => {
    const f = new RegExp(`^${key}\\s+(\\S.*)$`, 'm').exec(text)?.[1].trim();
    return f && existsSync(join(at, basename(f))) ? join(at, basename(f)) : undefined;
  };
  const diffuse = of('diffuseTexture') ?? join(at, readdirSync(at).find((f) => /\.(png|jpg)$/.test(f)) ?? '');
  return { diffuse, normal: of('normalmapTexture'), ao: of('aomapTexture') };
}

/** How one source's texels become the atlas's. `grey` cloth is dyed in the game; `size` is texels per metre. */
interface Source {
  size: number;
  grey: boolean;
  rough: number;
  diffuse?: string;
  normal?: string;
  ao?: string;
  /** For cloth made here: colour (0..1, sRGB) at u, v. */
  make?: (u: number, v: number) => number[];
  /** Marks painted over the skin: brows, a moustache. */
  over?: Float32Array; // RGBA per texel of `diffuse`, premultiplied
  flat?: boolean;
}
const SOURCE = new Map<string, Source>();

// ---- Cloth made here ------------------------------------------------------------------------------------------

const fract = (x: number) => x - Math.floor(x);
const hash = (x: number, y: number, s = 0) => fract(Math.sin(x * 127.1 + y * 311.7 + s * 74.7) * 43758.5453);
const noise = (x: number, y: number, s = 0) => {
  const [i, j] = [Math.floor(x), Math.floor(y)];
  const [f, g] = [x - i, y - j].map((t) => t * t * (3 - 2 * t));
  return (hash(i, j, s) * (1 - f) + hash(i + 1, j, s) * f) * (1 - g) + (hash(i, j + 1, s) * (1 - f) + hash(i + 1, j + 1, s) * f) * g;
};
const smooth = (a: number, b: number, x: number) => {
  const t = Math.min(1, Math.max(0, (x - a) / (b - a)));
  return t * t * (3 - 2 * t);
};
const weave = (u: number, v: number, n: number) => 0.94 + 0.06 * Math.sin(u * n * 6.283) * Math.sin(v * n * 6.283);

/** Dhaka weave: rows of stepped diamonds and zigzags in red, black, white and a little green and gold. */
function dhaka(u: number, v: number): number[] {
  const colours = [[0.62, 0.07, 0.09], [0.06, 0.05, 0.07], [0.92, 0.9, 0.84], [0.82, 0.52, 0.12], [0.1, 0.36, 0.2]];
  const [x, y] = [Math.floor(fract(u * 12) * 16), Math.floor(fract(v * 5) * 16)];
  const row = Math.floor(v * 5) % 2;
  const d = Math.abs(x - 7.5) + Math.abs(y - 7.5);
  const k = row ? (d < 3 ? 2 : d < 5 ? 0 : d < 8 ? 1 : Math.abs(((x + y) % 8) - 4) < 2 ? 3 : 0) : Math.abs(((x + (y % 8)) % 8) - 3.5) < 1.5 ? 2 : y % 8 < 2 ? 1 : d < 4 ? 4 : 0;
  return colours[k].map((c) => c * weave(u, v, 160));
}

const MADE: Record<string, Source> = {
  topi: { size: 0, grey: false, rough: 0.9, make: dhaka },
  cap: { size: 0, grey: true, rough: 0.9, make: (u, v) => Array(3).fill(0.75 * weave(u, v, 120)) },
  // A sari: soft folds gathered at the front, a patterned field and a woven border at the hem.
  sari: {
    size: 0, grey: true, rough: 0.72,
    make: (u, v) => {
      const pleat = Math.abs(u - 0.52) < 0.16 ? 0.16 * Math.sin((u - 0.52) * 210) : 0.07 * Math.sin(u * 46 + 3 * noise(u * 5, v * 3));
      const buti = Math.hypot(fract(u * 14 + (Math.floor(v * 22) % 2) / 2) - 0.5, fract(v * 22) - 0.5) < 0.13 ? 0.2 : 0;
      const edge = v < 0.055 ? (v < 0.01 || v > 0.047 ? 0.28 : 0.3 * (Math.abs(fract(u * 40) - 0.5) < 0.28 - Math.abs(v - 0.028) * 10 ? 1 : 0.35)) : 0;
      return Array(3).fill(Math.min(1, (0.58 + pleat + buti * (edge ? 0 : 1) + edge) * weave(u, v, 260)));
    },
  },
  // The end of the sari over the shoulder: the border runs along both edges.
  pallu: {
    size: 0, grey: true, rough: 0.72,
    make: (u, v) => {
      const fold = 0.12 * Math.sin(u * 38 + 2 * noise(v * 5, u * 3));
      const edge = u < 0.09 || u > 0.91 ? 0.28 : 0;
      const buti = Math.hypot(fract(u * 5) - 0.5, fract(v * 12) - 0.5) < 0.14 ? 0.18 : 0;
      return Array(3).fill(Math.min(1, (0.58 + fold + edge + (edge ? 0 : buti)) * weave(u, v, 200)));
    },
  },
  shawl: {
    size: 0, grey: true, rough: 0.95,
    make: (u, v) => {
      const check = (Math.abs(fract(u * 7) - 0.5) < 0.06 ? -0.14 : 0) + (Math.abs(fract(v * 10) - 0.5) < 0.06 ? -0.14 : 0);
      return Array(3).fill((0.72 + check + 0.1 * Math.sin(v * 60 + 5 * noise(u * 6, v * 4)) * 0.6) * weave(u, v, 190));
    },
  },
  dupatta: { size: 0, grey: true, rough: 0.8, make: (u, v) => Array(3).fill((0.7 + 0.15 * Math.sin(u * 60 + 4 * noise(u * 4, v * 8)) + (Math.hypot(fract(u * 12) - 0.5, fract(v * 30) - 0.5) < 0.16 ? 0.15 : 0)) * weave(u, v, 220)) },
  daura: { size: 0, grey: true, rough: 0.9, make: (u, v) => Array(3).fill((0.72 + 0.1 * Math.sin(u * 34 + 3 * noise(u * 6, v * 2)) - (Math.abs(u - 0.47) < 0.004 ? 0.25 : 0)) * weave(u, v, 220)) },
  skirt: { size: 0, grey: true, rough: 0.9, make: (u, v) => Array(3).fill((0.62 + 0.22 * (fract(u * 16) - 0.5)) * weave(u, v, 240)) }, // knife pleats
  pack: {
    size: 0, grey: true, rough: 0.75,
    make: (u, v) => {
      const seam = [0.18, 0.82].some((s) => Math.abs(u - s) < 0.012) || [0.34, 0.7].some((s) => Math.abs(v - s) < 0.01);
      const strap = Math.abs(u - 0.32) < 0.03 || Math.abs(u - 0.68) < 0.03;
      return Array(3).fill((strap ? 0.16 : seam ? 0.35 : 0.72 + 0.12 * noise(u * 14, v * 14)) * weave(u, v, 150));
    },
  },
  'black topi': { size: 0, grey: false, rough: 0.95, make: (u, v) => Array(3).fill(0.13 * weave(u, v, 160)) },
  // Checked cotton, light lines on dark: a lungi, a festival gunyu.
  lungi: {
    size: 0, grey: true, rough: 0.9,
    make: (u, v) => {
      const line = (x: number) => (Math.abs(fract(x) - 0.5) < 0.07 ? 0.34 : Math.abs(fract(x) - 0.28) < 0.025 ? 0.18 : 0);
      return Array(3).fill((0.42 + Math.max(line(u * 13), line(v * 16)) + (v < 0.06 ? 0.1 : 0) + 0.07 * Math.sin(u * 60 + 3 * noise(u * 5, v * 3))) * weave(u, v, 260));
    },
  },
  // Haku patasi: black cotton, a red band edged in yellow at the hem and slanting up where the cloth's end crosses.
  'haku patasi': {
    size: 0, grey: false, rough: 0.92,
    make: (u, v) => {
      const d = Math.min(Math.abs(v - 0.2), Math.abs(v - 0.36 - (u - 0.5) * 0.45));
      const c = d < 0.03 ? [0.62, 0.05, 0.07] : d < 0.034 ? [0.75, 0.55, 0.15] : [0.075, 0.07, 0.08].map((x) => x * (1 + 0.5 * Math.sin(u * 50)));
      return c.map((x) => x * weave(u, v, 260));
    },
  },
  // A blouse crossing over the chest to its ties: plain, or a Newar one in fine stripes.
  cholo: { size: 0, grey: true, rough: 0.85, make: (u, v) => Array(3).fill((0.62 - (u > 0.42 && u < 0.68 && Math.abs(v - 0.98 + (u - 0.42) * 1.5) < 0.012 ? 0.3 : 0) + 0.05 * noise(u * 20, v * 20)) * weave(u, v, 220)) },
  'haku blouse': { size: 0, grey: false, rough: 0.92, make: (u, v) => (fract(v * 26) < 0.16 ? (Math.floor(v * 26) % 3 ? [0.55, 0.5, 0.45] : [0.55, 0.1, 0.1]) : [0.085, 0.075, 0.085]).map((x) => x * weave(u, v, 220)) },
  patuka: { size: 0, grey: true, rough: 0.95, make: (u, v) => Array(3).fill((0.62 + 0.13 * Math.sin(v * 44 + 2 * noise(u * 9, 1))) * weave(u, v, 160)) },
  // A length of cloth worn over a shoulder, a woven border along its edges.
  sash: { size: 0, grey: true, rough: 0.9, make: (u, v) => Array(3).fill(Math.min(1, (0.52 + 0.09 * Math.sin(u * 40 + 3 * noise(v * 5, u * 3)) + (Math.abs(u - 0.5) > 0.36 ? 0.24 : 0)) * weave(u, v, 200))) },
  pachhyauri: { size: 0, grey: false, rough: 0.92, make: (u, v) => (Math.hypot(fract(u * 3) - 0.5, fract(v * 9) - 0.5) < 0.13 && v > 0.02 ? [0.65, 0.12, 0.25] : [0.86, 0.85, 0.82].map((x) => x * (0.94 + 0.06 * Math.sin(u * 30)))).map((x) => x * weave(u, v, 160)) },
  istakot: { size: 0, grey: false, rough: 0.92, make: (u, v) => [0.13, 0.125, 0.135].map((x) => x * weave(u, v, 160) * (0.9 + 0.2 * noise(u * 12, v * 12))) },
  tikis: { size: 0, grey: false, rough: 0.95, make: (u, v) => (Math.abs(fract(u * 9) - 0.5) + Math.abs(fract(v * 12) - 0.5) < 0.2 ? [0.6, 0.42, 0.14] : [0.1, 0.06, 0.08]).map((x) => x * weave(u, v, 160)) },
  coral: { size: 0, grey: false, rough: 0.45, make: (u) => { const b = fract(u * 26); const k = 0.45 + 0.55 * Math.sin(b * Math.PI); return (Math.floor(u * 26) % 4 === 3 ? [0.78, 0.55, 0.16] : [0.68, 0.1, 0.07]).map((x) => x * k); } },
  pote: { size: 0, grey: false, rough: 0.4, make: (u, v) => [0.06, 0.42, 0.16].map((x) => x * (0.7 + 0.5 * hash(Math.floor(u * 60), Math.floor(v * 8)))) },
  // Ten to a row, a little darker between them and toward the gum (the top of the picture).
  teeth: { size: 0, grey: false, rough: 0.75, make: (u, v) => [0.5, 0.44, 0.38].map((x) => x * (1 - 0.35 * Math.abs(Math.cos(u * 10 * Math.PI)) ** 14) * (0.72 + 0.28 * Math.min(1, v * 2))) },
  gold: { size: 0, grey: false, rough: 0.3, make: (u, v) => [0.83, 0.6, 0.2].map((x) => x * (0.8 + 0.2 * Math.sin(u * 80) * Math.sin(v * 40))) },
  // Tamang gunyu: dark red with rows of woven bands running round it.
  'banded gunyu': {
    size: 0, grey: false, rough: 0.9,
    make: (u, v) => {
      const y = fract(v * 9);
      const c = y < 0.1 ? [0.1, 0.16, 0.42] : y < 0.14 ? [0.8, 0.62, 0.2] : y > 0.5 && y < 0.6 && fract(u * 40) < 0.5 ? [0.78, 0.6, 0.28] : [0.4, 0.05, 0.08];
      return c.map((x) => x * (0.92 + 0.08 * Math.sin(u * 60)) * weave(u, v, 240));
    },
  },
  // Printed cotton for a full gunyu: red and pink flowers with green leaves on near black.
  floral: {
    size: 0, grey: false, rough: 0.88,
    make: (u, v) => {
      const [a, b] = [u * 8, v * 10];
      const [i, j] = [Math.floor(a), Math.floor(b)];
      const [x, y] = [fract(a) - 0.3 - 0.4 * hash(i, j, 1), fract(b) - 0.3 - 0.4 * hash(i, j, 2)];
      const [d, t] = [Math.hypot(x, y), Math.atan2(y, x)];
      const petal = 0.2 + 0.07 * Math.cos(t * 5 + 6 * hash(i, j, 3));
      const c = d < 0.06 ? [0.85, 0.65, 0.2] : d < petal ? (hash(i, j, 4) < 0.6 ? [0.68, 0.07, 0.12] : [0.82, 0.42, 0.5]) : d < petal + 0.12 && Math.cos(t * 2 + 6 * hash(i, j, 5)) > 0.72 ? [0.12, 0.36, 0.16] : [0.07, 0.055, 0.07];
      return c.map((q) => q * (0.9 + 0.1 * Math.sin(u * 70)) * weave(u, v, 260));
    },
  },
  // Pangden: fine stripes of every colour in three strips of cloth, the stripes not quite meeting at the seams.
  pangden: {
    size: 0, grey: false, rough: 0.9,
    make: (u, v) => {
      const strip = Math.min(2, Math.floor(u * 3));
      const colours = [[0.62, 0.08, 0.12], [0.88, 0.84, 0.74], [0.1, 0.2, 0.48], [0.85, 0.58, 0.16], [0.1, 0.38, 0.26], [0.14, 0.1, 0.14], [0.74, 0.3, 0.42], [0.35, 0.55, 0.68]];
      const c = colours[Math.floor(hash(Math.floor((v + strip * 0.013) * 34), 7) * colours.length)];
      return (Math.abs(fract(u * 3) - 0.5) > 0.485 ? [0.12, 0.08, 0.1] : c).map((x) => x * weave(u, v, 200));
    },
  },
  // Tharu skirt: broad bands of navy, white, yellow and green cotton sewn together aslant.
  'tharu skirt': {
    size: 0, grey: false, rough: 0.9,
    make: (u, v) => {
      const y = v + 0.12 * (u - 0.5);
      const c = y < 0.2 ? [0.1, 0.14, 0.32] : y < 0.27 ? [0.9, 0.88, 0.82] : y < 0.38 ? [0.88, 0.74, 0.16] : y < 0.42 ? [0.12, 0.42, 0.24] : y < 0.5 ? [0.9, 0.88, 0.82] : [0.1, 0.14, 0.32];
      return c.map((x) => x * (0.9 + 0.1 * Math.sin(u * 64 + 2 * noise(u * 8, v * 3))) * weave(u, v, 220));
    },
  },
  // A Tharu blouse: white, rows of coloured patchwork over the chest and at the hem of the sleeves.
  patchwork: {
    size: 0, grey: false, rough: 0.9,
    make: (u, v) => {
      const row = Math.floor(v * 24);
      const across = Math.abs(fract(u * 26 + (row % 2) / 2) - 0.5) * 2;
      const c = v > 0.62 && v < 0.88 ? (row % 3 === 0 ? [0.68, 0.08, 0.1] : across > fract(v * 24) ? [[0.1, 0.18, 0.44], [0.12, 0.42, 0.24]][row % 2] : [0.9, 0.88, 0.82]) : [0.9, 0.88, 0.82];
      return c.map((x) => x * weave(u, v, 200));
    },
  },
  // A Tamang waistcoat of undyed wool, bound in brown; and the round felt hat with its woven band.
  'wool istakot': { size: 0, grey: false, rough: 0.97, make: (u, v) => (Math.abs(Math.abs(u - 0.5) - 0.075) < 0.012 || v < 0.03 ? [0.26, 0.12, 0.09] : [0.84, 0.8, 0.7]).map((x) => x * weave(u, v, 90) * (0.93 + 0.07 * noise(u * 30, v * 30))) },
  tagi: { size: 0, grey: false, rough: 0.95, make: (u, v) => (v > 0.1 && v < 0.3 ? (Math.abs(fract(u * 14) - 0.5) + Math.abs(v - 0.2) * 3 < 0.34 ? [0.86, 0.66, 0.2] : [0.1, 0.14, 0.36]) : [0.6, 0.06, 0.09]).map((x) => x * weave(u, v, 120)) },
  lash: { size: 0, grey: false, rough: 0.6, make: () => [0.09, 0.07, 0.06] },
  strap: { size: 0, grey: false, rough: 0.8, make: (u, v) => Array(3).fill(0.2 * weave(u, v, 60)) },
  vest: {
    size: 0, grey: false, rough: 0.7,
    make: (u, v) => {
      const belt = [0.64, 0.74].some((s) => Math.abs(v - s) < 0.011);
      const panel = Math.abs(fract(v * 9) - 0.5) > 0.47 || Math.abs(u - 0.5) < 0.006;
      const c = belt ? [0.07, 0.07, 0.08] : [0.96, 0.36, 0.06].map((x) => x * (panel ? 0.62 : 0.9 + 0.1 * noise(u * 20, v * 20)));
      return c.map((x) => x * weave(u, v, 150));
    },
  },
};
for (const [k, s] of Object.entries(MADE)) SOURCE.set(k, s);
/** Texels across each made cloth's square in the atlas. */
const MADE_SIZE: Record<string, number> = { topi: 340, cap: 48, sari: 300, pallu: 170, shawl: 190, dupatta: 170, daura: 170, skirt: 150, pack: 150, strap: 16, lash: 32, vest: 190, 'black topi': 32, lungi: 260, 'haku patasi': 200, cholo: 200, 'haku blouse': 170, patuka: 64, sash: 150, pachhyauri: 110, istakot: 64, tikis: 64, teeth: 64, coral: 128, pote: 48, gold: 32, 'banded gunyu': 170, floral: 300, pangden: 170, 'tharu skirt': 150, patchwork: 200, 'wool istakot': 80, tagi: 110 };

// ---- One person -----------------------------------------------------------------------------------------------

type V3 = [number, number, number];
const sub = (a: V3, b: V3): V3 => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const add = (a: V3, b: V3): V3 => [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
const mul = (a: V3, k: number): V3 => [a[0] * k, a[1] * k, a[2] * k];
const dot = (a: V3, b: V3) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const cross = (a: V3, b: V3): V3 => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const unit = (a: V3): V3 => mul(a, 1 / (Math.hypot(...a) || 1));
const mean = (...v: V3[]): V3 => mul(v.reduce(add), 1 / v.length);

interface Skeleton {
  /** Where each joint is as modelled (arms out), and the turn that brings its part to hang straight in the game. */
  bind: V3[];
  align: number[][]; // quaternions, xyzw
}

function slerp(a: number[], b: number[], t: number): number[] {
  const d = a.reduce((s, x, k) => s + x * b[k], 0);
  const c = d < 0 ? b.map((x) => -x) : b;
  const q = a.map((x, k) => x * (1 - t) + c[k] * t);
  const l = Math.hypot(...q);
  return q.map((x) => x / l);
}

/** The quaternion turning the frame (x, y) onto the world's axes. */
function frame(x: V3, y: V3): number[] {
  const Y = unit(y);
  const X = unit(sub(x, mul(Y, dot(x, Y))));
  const Z = cross(X, Y);
  const m = [X, Y, Z]; // rows: world from frame, inverted
  const tr = m[0][0] + m[1][1] + m[2][2];
  let q: number[];
  if (tr > 0) {
    const s = Math.sqrt(tr + 1) * 2;
    q = [(m[2][1] - m[1][2]) / s, (m[0][2] - m[2][0]) / s, (m[1][0] - m[0][1]) / s, s / 4];
  } else {
    const i = m[0][0] > m[1][1] && m[0][0] > m[2][2] ? 0 : m[1][1] > m[2][2] ? 1 : 2;
    const [j, k] = [(i + 1) % 3, (i + 2) % 3];
    const s = Math.sqrt(1 + m[i][i] - m[j][j] - m[k][k]) * 2;
    q = [0, 0, 0, (m[k][j] - m[j][k]) / s];
    q[i] = s / 4;
    q[j] = (m[j][i] + m[i][j]) / s;
    q[k] = (m[k][i] + m[i][k]) / s;
  }
  return q;
}

function skeleton(at: (landmark: string) => V3): Skeleton {
  const bind: V3[] = [];
  const align: number[][] = [];
  const put = (name: string, p: V3, q = [0, 0, 0, 1]) => {
    bind[JOINTS.indexOf(name)] = p;
    align[JOINTS.indexOf(name)] = q;
  };
  put('pelvis', mean(at('upperleg01.L____head'), at('upperleg01.R____head')));
  put('spine', at('spine04____head'));
  put('chest', at('spine02____head'));
  put('neck', at('neck01____head'));
  put('head', at('head____head'));
  put('eye.l', at('eye.L____head'));
  put('eye.r', at('eye.R____head'));
  put('lids', mean(at('eye.L____head'), at('eye.R____head')));
  put('jaw', at('jaw____head'));
  put('brow', mean(at('oculi01.L____head'), at('oculi01.R____head')));
  for (const [s, S] of [['l', 'L'], ['r', 'R']]) {
    const of = (b: string) => at(`${b}.${S}____head`);
    const [shoulder, elbow, half, wrist] = [of('upperarm01'), of('lowerarm01'), of('lowerarm02'), of('wrist')];
    const knuckles = [2, 3, 4, 5].map((k) => of(`finger${k}-1`));
    const middles = [2, 3, 4, 5].map((k) => of(`finger${k}-2`));
    const [upper, fore] = [sub(elbow, shoulder), sub(wrist, elbow)];
    // Frames alike on both sides, so the game's angles mirror with a sign: the elbow's hinge across the arm and
    // the body's forward, and the hand's across the knuckles (the index finger forward when the arm hangs).
    const hinge = unit(cross(upper, [0, 0, -1]));
    const up = sub(wrist, mean(...knuckles));
    const hand = frame(cross(up, sub(knuckles[3], knuckles[0])), up);
    const foreFrame = frame(hinge, mul(fore, -1));
    put(`clavicle.${s}`, of('clavicle'));
    put(`upper.${s}`, shoulder, frame(unit(cross(fore, [0, 0, -1])), mul(upper, -1)));
    put(`fore.${s}`, elbow, foreFrame);
    put(`twist.${s}`, half, slerp(foreFrame, hand, 0.5)); // the forearm turns half as much as the hand
    put(`hand.${s}`, wrist, hand);
    put(`knuckle.${s}`, mean(...knuckles), hand);
    put(`finger.${s}`, mean(...middles), hand);
    const [hip, knee, ankle] = [of('upperleg01'), of('lowerleg01'), of('foot')];
    put(`thigh.${s}`, hip, frame([1, 0, 0], sub(hip, knee)));
    put(`shin.${s}`, knee, frame([1, 0, 0], sub(knee, ankle)));
    const toe = of('toe2-1');
    const out = sub(toe, ankle);
    const yaw = Math.atan2(out[0], -out[2]) - (s === 'l' ? -0.12 : 0.12); // toes a little out
    const turn = [0, Math.sin(yaw / 2), 0, Math.cos(yaw / 2)];
    put(`foot.${s}`, ankle, turn);
    put(`toes.${s}`, toe, turn);
  }
  return { bind, align };
}

/** Superellipsoids and such for packs: a part's worth of points hung on one joint. */
function solid(source: string, slot: Slot, group: number, joint: (p: V3) => [number, number][], grid: V3[][], closed = true): Part {
  const [rows, cols] = [grid.length, grid[0].length];
  const pos: number[] = [], uv: number[] = [], tri: number[] = [], joints: number[] = [];
  grid.forEach((row, i) =>
    row.forEach((p, j) => {
      pos.push(...p);
      uv.push(j / (cols - 1), i / (rows - 1));
      const w = Array(J).fill(0);
      for (const [k, s] of joint(p)) w[k] += s;
      joints.push(...w);
    }),
  );
  for (let i = 0; i + 1 < rows; i++) for (let j = 0; j + 1 < cols; j++) tri.push(i * cols + j, i * cols + j + 1, (i + 1) * cols + j, i * cols + j + 1, (i + 1) * cols + j + 1, (i + 1) * cols + j);
  // The first and last columns are one line of points, with a texture seam between them.
  const point = pos.length / 3;
  const p: Part = {
    source, group, pos: new Float64Array(pos), nrm: new Float64Array(0), ao: new Float64Array(point).fill(1), joints: new Float32Array(joints),
    point: Int32Array.from({ length: point }, (_, k) => (closed && k % cols === cols - 1 ? k - cols + 1 : k)),
    uv: new Float64Array(uv), tri: new Int32Array(tri), slot: new Uint8Array(tri.length / 3).fill(SLOTS.indexOf(slot)), face: Int32Array.from({ length: tri.length / 3 }, (_, k) => k),
  };
  // Outward, whichever way the grid ran: the normals point away from the middle on average.
  normals(p);
  const mid = [0, 1, 2].map((a) => p.pos.reduce((s, x, k) => (k % 3 === a ? s + x : s), 0) / point);
  let out = 0;
  for (let v = 0; v < point; v++) out += [0, 1, 2].reduce((s, a) => s + p.nrm[v * 3 + a] * (p.pos[v * 3 + a] - mid[a]), 0);
  if (out < 0) {
    for (let t = 0; t < p.tri.length; t += 3) [p.tri[t + 1], p.tri[t + 2]] = [p.tri[t + 2], p.tri[t + 1]];
    normals(p);
  }
  return p;
}

const G = (g: (typeof GROUPS)[number]) => GROUPS.indexOf(g);
const S = (s: Slot) => SLOTS.indexOf(s);

interface Built {
  person: Person;
  skeleton: Skeleton;
  foot: number[]; // the ankle's height over the sole, the heel's reach behind it and the ball's ahead, metres
  crown: number[]; // top of the head
  near: Part[];
  far: Part[];
}

async function build(person: Person): Promise<Built> {
  const t0 = Date.now();
  const lap = (what: string) => process.env.TIMING && console.log(`  ${person.name} ${what} ${((Date.now() - t0) / 1000).toFixed(1)} s`);
  const raw = shape(CORE, base, person.shape);
  rig.relax(raw);
  // Into the game's space: metres, facing -z, soles on the ground, as tall as the cast says.
  const bodyPoints = new Set<number>();
  base.g.forEach((g, t) => base.groups[g] === 'body' && [0, 1, 2].forEach((k) => bodyPoints.add(base.v[t * 3 + k])));
  const ys = [...bodyPoints].map((v) => raw[v * 3 + 1]);
  const [low, high] = [Math.min(...ys), Math.max(...ys)];
  const SOLE = 0.022; // a shoe's, under the bare foot
  const k = (person.tall - SOLE) / (high - low);
  const game = (p: ArrayLike<number>): Float64Array => Float64Array.from(p, (x, i) => (i % 3 === 1 ? (x - low) * k + SOLE : -x * k));
  const body = game(raw);
  const bones = skeleton((l) => [...game(rig.at(raw, l))] as V3);
  const jointsAt = (v: number) => rig.weights.subarray(v * J, v * J + J);

  const part = (source: string, group: number, pos: Float64Array, obj: { uv: Float64Array; v: Int32Array; t: Int32Array }, joints: Float32Array, use: (t: number) => Slot | null): Part => {
    // A corner is a point and a texture coordinate together.
    const corner = new Map<number, number>();
    const point: number[] = [], uv: number[] = [], tri: number[] = [], slot: number[] = [], face: number[] = [];
    for (let t = 0; t < obj.v.length / 3; t++) {
      const s = use(t);
      if (s === null) continue;
      for (let c = 0; c < 3; c++) {
        const [v, vt] = [obj.v[t * 3 + c], obj.t[t * 3 + c]];
        const key = v * 1e6 + vt;
        if (!corner.has(key)) {
          corner.set(key, point.length);
          point.push(v);
          uv.push(obj.uv[vt * 2], obj.uv[vt * 2 + 1]);
        }
        tri.push(corner.get(key)!);
      }
      slot.push(S(s));
      face.push(t);
    }
    const p: Part = { source, group, pos, nrm: new Float64Array(0), ao: new Float64Array(pos.length / 3).fill(1), joints, point: new Int32Array(point), uv: new Float64Array(uv), tri: new Int32Array(tri), slot: new Uint8Array(slot), face: new Int32Array(face) };
    normals(p);
    return filter(p, () => true);
  };

  const parts: { part: Part; triangles: number; matter?: (p: Part) => (v: number) => number }[] = [];
  const crown = person.made.some((m) => m === 'topi' || m === 'black topi' || m === 'cap' || m === 'tagi') ? person.tall - (person.made.includes('cap') ? 0.1 : 0.087) * (person.tall / 1.7) : Infinity; // a hat's rim

  // The clothes, and what of the body they hide.
  const hidden = new Set<number>();
  for (const w of person.wear) {
    const f = wardrobe(w.from);
    const pos = game(fit(f, raw));
    const joints = new Float32Array((pos.length / 3) * J);
    for (let v = 0; v < pos.length / 3; v++) for (let c = 0; c < 3; c++) if (f.share[v * 3 + c]) for (let j = 0; j < J; j++) joints[v * J + j] += jointsAt(f.on[v * 3 + c])[j] * f.share[v * 3 + c];
    if (w.sag) for (let v = 0; v < pos.length / 3; v++) {
      // Between the thighs the hips carry some of it, so that it sinks there when they sit.
      const own = Math.max(0, 1 - Math.abs(pos[v * 3]) / 0.09) * w.sag;
      for (let j = 0; j < J; j++) joints[v * J + j] = joints[v * J + j] * (1 - own) + (j === 0 ? own : 0);
    }
    const files = cloth(w.from);
    const source = w.plain ? `${w.from}#plain` : w.from;
    if (!SOURCE.has(source)) {
      const isHair = w.slot === 'hair';
      const isShoe = w.slot === 'shoes';
      SOURCE.set(source, { ...files, size: isHair ? 520 : isShoe ? 420 : (w.fine ?? 300), grey: true, rough: isHair ? 0.85 : isShoe ? 0.6 : 0.9, flat: w.plain });
    }
    const slots = typeof w.slot === 'string' ? null : await patches(f, files.diffuse, pos, w.slot);
    let p = part(source, G(w.group ?? 'body'), pos, f.obj, joints, (t) => (slots ? slots[t] : (w.slot as Slot)));
    if (w.out) for (let v = 0; v < p.pos.length; v++) p.pos[v] += p.nrm[v] * w.out;
    if (w.under) {
      // A shirt sewn into its coat's own mesh: deeper, or it comes through the lapels.
      const [coat, shirt] = [new Set<number>(), new Set<number>()];
      p.slot.forEach((slot, t) => { for (let k = 0; k < 3; k++) (slot === S('shirt') ? shirt : coat).add(p.point[p.tri[t * 3 + k]]); });
      for (const v of shirt) if (!coat.has(v)) for (let a = 0; a < 3; a++) p.pos[v * 3 + a] -= p.nrm[v * 3 + a] * w.under;
    }
    if (w.where) p = clip(p, w.where);
    if (w.slot === 'hair' && crown < Infinity) p = clip(p, (_x, y) => crown - y);
    parts.push({ part: p, triangles: w.triangles });
    if (w.group !== 'hair') for (const v of f.hides) if (!w.where || w.where(body[v * 3], body[v * 3 + 1], body[v * 3 + 2]) > 0.03) hidden.add(v);
  }

  // The body itself, its head the finest thing in the mesh.
  lap('clothes');
  lap('skin');
  const skinPart = part(person.skin, 0, body, base, rig.weights, (t) => (base.groups[base.g[t]] === 'body' && ![0, 1, 2].every((c) => hidden.has(base.v[t * 3 + c])) ? 'skin' : null));
  const s = person.tall / 1.7;
  const [lips, lids] = ['oris05____tail', 'eye.L____head'].map((l) => [...game(rig.at(raw, l))] as V3);
  const [headY, chinZ] = [bones.bind[4][1], bones.bind[4][2]];
  parts.push({
    part: skinPart, triangles: person.close ? 2700 : 2500,
    matter: (p) => (v) => {
      const [x, y, z] = [p.pos[v * 3], p.pos[v * 3 + 1], p.pos[v * 3 + 2]];
      const face = y > headY - (person.close ? 0.075 : 0.03) && z < chinZ - 0.02 && Math.abs(x) < 0.07;
      const hand = [9, 10, 11, 16, 17, 18].reduce((s, j) => s + p.joints[v * J + j], 0) > 0.5;
      // The lips and eyelids are what a face is read by.
      const fine = Math.hypot(x, (y - lips[1]) * 1.3, (z - lips[2]) * 0.7) < 0.036 * s || [lids, [-lids[0], lids[1], lids[2]]].some((e) => Math.hypot(x - e[0], y - e[1], (z - e[2]) * 0.7) < 0.024 * s);
      return fine ? 1500 : face ? 150 : y > headY ? 3 : hand ? 6 : 1;
    },
  });
  const eyes = wardrobe('system/eyes/low-poly');
  if (!SOURCE.has('eyes')) SOURCE.set('eyes', { diffuse: join(CORE, 'eyes/materials/brown_eye.png'), size: 1500, grey: false, rough: 0.25 });
  const eyePos = game(fit(eyes, raw));
  const eyeJoints = new Float32Array((eyePos.length / 3) * J);
  for (let v = 0; v < eyePos.length / 3; v++) eyeJoints[v * J + JOINTS.indexOf(eyePos[v * 3] * bones.bind[JOINTS.indexOf('eye.l')][0] > 0 ? 'eye.l' : 'eye.r')] = 1;
  parts.push({ part: part('eyes', 0, eyePos, eyes.obj, eyeJoints, () => 'keep'), triangles: person.close ? 400 : 90 });

  for (const thing of make(person, body, bones, jointsAt)) parts.push(thing);
  if (person.helmet) parts.push(...helmet(raw, game));

  const headZ = bones.bind[4][2];
  // Each layer goes under the ones over it: `wear` lists the outermost first, cloth made here goes over it all.
  const layers = parts.filter((p) => p.part.group === G('body') && p.part.source !== 'eyes').map((p) => p.part);
  const worn0 = layers.slice(0, layers.indexOf(skinPart)), over = layers.slice(layers.indexOf(skinPart) + 1);
  worn0.forEach((p, i) => (tuck(p, [...worn0.slice(0, i), ...over], 0.01, 0.04), normals(p)));
  over.forEach((p, i) => i + 1 < over.length && (tuck(p, over.slice(i + 1), 0.008), normals(p)));
  const hairs = parts.filter((p) => p.part.group === G('hair')).map((p) => p.part);
  tuck(skinPart, [...worn0, ...over], 0.014);
  // The scalp takes the hair's colour, so no skin shines through a parting.
  const skull = skinPart.pos.slice();
  const scalp = tuck(skinPart, hairs, 0.01);
  for (let v = 0; v < scalp.length; v++) {
    // Not the ears, nor the eyelids under a fringe: they'd turn inside out.
    const [x, y, z] = [skull[v * 3], skull[v * 3 + 1], skull[v * 3 + 2]];
    if (y > headY + 0.065 * s || (y > headY - 0.03 && z > headZ - 0.03 && Math.abs(x) < 0.062 * s)) continue;
    skinPart.pos.set(skull.subarray(v * 3, v * 3 + 3), v * 3);
    scalp[v] = 0;
  }
  for (let ring = 0; ring < 2; ring++) {
    const edge = new Set<number>(); // well inside the hair only, or its triangles would edge the brow
    for (let t = 0; t < skinPart.slot.length; t++) {
      const c = [0, 1, 2].map((k) => skinPart.point[skinPart.tri[t * 3 + k]]);
      if (c.some((v) => !scalp[v])) c.forEach((v) => edge.add(v));
    }
    for (const v of edge) {
      scalp[v] = 0;
      skinPart.pos.set(skull.subarray(v * 3, v * 3 + 3), v * 3); // no dent in the temples
    }
  }
  for (let t = 0; t < skinPart.slot.length; t++) if ([0, 1, 2].every((k) => scalp[skinPart.point[skinPart.tri[t * 3 + k]]] && skinPart.pos[skinPart.point[skinPart.tri[t * 3 + k]] * 3 + 1] > headY)) skinPart.slot[t] = S('hair');
  normals(skinPart);
  lap('layers');

  for (const p of parts) if (p.part.pos.some(Number.isNaN)) console.log('NaN in', person.name, p.part.source, p.part.pos.length);
  // What shows, and how the sky lights it: with the hair on, then with the helmet.
  const worn = (skip: number[]) => parts.filter((p) => !skip.includes(p.part.group));
  const main = worn([G('helmet'), G('vest'), G('pack')]);
  const shown = new Map(light(main.map((p) => p.part)).map((s, i) => [main[i], s]));
  for (const g of ['helmet', 'vest', 'pack'] as const) {
    const set = parts.filter((p) => p.part.group === G(g));
    if (!set.length) continue;
    const others = worn([G('hair'), G('helmet'), G('vest'), G('pack')]).map((p) => ({ ...p.part, ao: p.part.ao.slice() }));
    light([...others, ...set.map((p) => p.part)]).slice(others.length).forEach((s, i) => shown.set(set[i], s));
  }
  lap('light');
  const near: Part[] = [];
  for (const p of parts) {
    // Nothing sees into a shut mouth, but someone met face to face opens it.
    const mouth = (t: number) => !!person.close && p.part === skinPart && [0, 1, 2].every((k) => inMouth(skinPart.uv[skinPart.tri[t * 3 + k] * 2], skinPart.uv[skinPart.tri[t * 3 + k] * 2 + 1]) && skinPart.pos[skinPart.point[skinPart.tri[t * 3 + k]] * 3 + 2] < lips[2] + 0.045);
    const visible = filter(p.part, (t) => shown.get(p)![t] || mouth(t));
    near.push(simplify(visible, p.triangles, p.matter?.(visible)));
  }
  lap('simplify');
  const total = near.filter((p) => [0, 1].includes(p.group)).reduce((n, p) => n + p.slot.length, 0);
  // Far off, the face is a few pixels: everything shrinks alike, the small things less. A coarse layer strays
  // further, so what is worn under it goes deeper, or altogether.
  const order = [...worn0, ...over, ...hairs, skinPart];
  const layer = (p: Part) => near[parts.findIndex((q) => q.part === p)];
  const far = near.map((p, i) => {
    const at = order.indexOf(parts[i].part);
    if (at < 0) return simplify(p, Math.max(8, Math.round((p.slot.length * FAR) / total)));
    const outer = (parts[i].part === skinPart ? order.slice(0, -1) : at < worn0.length ? [...worn0.slice(0, at), ...over] : over.slice(at - worn0.length + 1)).filter((q) => !over.includes(parts[i].part) || over.includes(q));
    const q = { ...p, pos: p.pos.slice() };
    const under = tuck(q, outer.map(layer), 0.03, 0.03);
    const head = parts[i].part === skinPart;
    const left = filter(q, (t) => ![0, 1, 2].every((k) => under[q.point[q.tri[t * 3 + k]]]));
    return simplify(left, Math.max(8, Math.round((p.slot.length * FAR) / total)), (v) => (head && left.pos[v * 3 + 1] > headY ? 25 : 1));
  });

  if (person.close) {
    const cap = parts.findIndex((p) => p.part.slot[0] === S('hair') && SOURCE.get(p.part.source)?.diffuse);
    if (cap >= 0) near.push(await strands(near[cap], near[parts.findIndex((p) => p.part === skinPart)], person.close, bones, crown));
    near.push(await lashes(raw, game, bones), ...teeth(raw, game));
  }

  const ankle = bones.bind[JOINTS.indexOf('foot.l')];
  let heel = 0;
  for (const p of near) for (let v = 0; v < p.ao.length; v++) if (p.pos[v * 3 + 1] < 0.06) heel = Math.max(heel, p.pos[v * 3 + 2] - ankle[2]);
  const ball = ankle[2] - bones.bind[JOINTS.indexOf('toes.l')][2];
  console.log(`${person.name.padEnd(14)} ${near.map((p) => `${basename(p.source)}:${p.slot.length}`).join(' ')}`);
  return { person, skeleton: bones, foot: [ankle[1], heel - 0.02, ball], crown: [0, person.tall, 0], near, far };
}

/** Tapering blades (`fine` ones at both ends), each a row of points with a width and a normal: hair as geometry, which stays smooth where a cut-out texture can't. */
function blades(like: { source: string; group: number; slot: number }, list: { path: V3[]; wide: number; side: V3; nrm: V3; ao: number; uv: [number, number]; face: number; joints: ArrayLike<number>; fine?: boolean }[]): Part {
  const pos: number[] = [], nrm: number[] = [], ao: number[] = [], joints: number[] = [], uv: number[] = [], tri: number[] = [], face: number[] = [];
  for (const b of list) {
    const from = ao.length, last = b.path.length - 1;
    b.path.forEach((p, i) => {
      const w = (b.wide / 2) * (b.fine ? Math.sin(Math.PI * Math.min(1, 0.12 + (0.88 * i) / last)) ** 0.7 : 1 - (i / last) ** 1.6);
      for (const s of i === last ? [0] : [-1, 1]) {
        pos.push(...add(p, mul(b.side, s * w)));
        nrm.push(...unit(add(b.nrm, mul(b.side, s * 0.45)))); // rounded across
        ao.push(b.ao * (0.62 + 0.38 * (i / last))); // darker at the roots
        joints.push(...Array.from(b.joints));
        uv.push(...b.uv);
      }
    });
    for (let i = 0; i < last; i++) {
      const [a, c] = [from + i * 2, from + i * 2 + 2];
      tri.push(a, a + 1, c), face.push(b.face);
      if (i + 1 < last) tri.push(a + 1, c + 1, c), face.push(b.face);
    }
  }
  return {
    source: like.source, group: like.group, pos: new Float64Array(pos), nrm: new Float64Array(nrm), ao: new Float64Array(ao), joints: new Float32Array(joints),
    point: Int32Array.from(ao, (_, k) => k), uv: new Float64Array(uv), tri: new Int32Array(tri), slot: new Uint8Array(face.length).fill(like.slot), face: new Int32Array(face),
  };
}

/** Locks lying on a head of hair the way its picture's hairs run, more of them along its edge, where they break the line. */
async function strands(cap: Part, head: Part, count: number, bones: Skeleton, crown: number): Promise<Part> {
  const img = await picture(SOURCE.get(cap.source)!.diffuse!);
  const grey = (x: number, y: number) => img.px[(Math.min(img.h - 1, Math.max(0, y)) * img.w + Math.min(img.w - 1, Math.max(0, x))) * 4 + 1];
  const cover = (x: number, y: number) => img.px[(Math.min(img.h - 1, Math.max(0, y)) * img.w + Math.min(img.w - 1, Math.max(0, x))) * 4 + 3];
  const n = cap.slot.length;
  const P = (t: number, k: number) => [...cap.pos.subarray(cap.point[cap.tri[t * 3 + k]] * 3, cap.point[cap.tri[t * 3 + k]] * 3 + 3)] as V3;
  const sums = new Float64Array(n + 1);
  for (let t = 0; t < n; t++) sums[t + 1] = sums[t] + Math.hypot(...cross(sub(P(t, 1), P(t, 0)), sub(P(t, 2), P(t, 0))));
  const whorl: V3 = [0.01, Math.max(...cap.pos.filter((_, k) => k % 3 === 1)), bones.bind[4][2] + 0.045]; // where hair turns from, up at the back
  // The cap's surface as points, to lay the locks along.
  const cells = new Map<string, number[]>(), at3 = (p: V3) => p.map((x) => Math.floor(x / 0.012));
  const dots: { p: V3; n: V3 }[] = [];
  // Past the cap's edge a lock lies on the skin.
  for (const on of [cap, head]) for (let t = 0; t < on.slot.length; t++) {
    if (on === head && on.pos[on.point[on.tri[t * 3]] * 3 + 1] < bones.bind[4][1]) continue;
    for (let i = 0; i <= 5; i++) for (let j = 0; j <= 5 - i; j++) {
      const w = [i / 5, j / 5, 1 - (i + j) / 5], q = [0, 1, 2].map((k) => on.point[on.tri[t * 3 + k]]);
      const mix = (a: Float64Array) => [0, 1, 2].map((x) => w.reduce((s, v, k) => s + v * a[q[k] * 3 + x], 0)) as V3;
      const d = { p: mix(on.pos), n: unit(mix(on.nrm)) }, key = at3(d.p).join();
      (cells.get(key) ?? cells.set(key, []).get(key)!).push(dots.push(d) - 1);
    }
  }
  /** The point moved in or out to stand `off` over the cap, if that is near; loose ends past its edge stay as they are. */
  const onto = (p: V3, off: number): V3 => {
    let [best, far] = [-1, 0.012 ** 2];
    const c = at3(p);
    for (let i = -1; i <= 1; i++) for (let j = -1; j <= 1; j++) for (let k = -1; k <= 1; k++) for (const d of cells.get(`${c[0] + i},${c[1] + j},${c[2] + k}`) ?? []) {
      const e = sub(dots[d].p, p), l = dot(e, e);
      if (l < far) (far = l), (best = d);
    }
    if (best < 0) return p;
    const { p: q, n: up } = dots[best];
    return add(p, mul(up, Math.max(0.0002, off) - dot(sub(p, q), up)));
  };
  const list: Parameters<typeof blades>[1] = [];
  for (let k = 0; list.length < count && k < count * 40; k++) {
    const r = [0, 1, 2, 3, 4, 5, 6, 7].map((s) => hash(k * 1.37, s * 3.1, 51));
    const at = r[0] * sums[n];
    let [lo, hi] = [0, n - 1];
    while (lo < hi) { const m = (lo + hi) >> 1; if (sums[m + 1] < at) lo = m + 1; else hi = m; }
    const [a, b] = r[1] + r[2] > 1 ? [1 - r[1], 1 - r[2]] : [r[1], r[2]];
    const w = [1 - a - b, a, b], c = [0, 1, 2].map((q) => cap.tri[lo * 3 + q]);
    const mix = (f: (q: number) => number) => w[0] * f(0) + w[1] * f(1) + w[2] * f(2);
    const [u, v] = [0, 1].map((x) => mix((q) => cap.uv[c[q] * 2 + x]));
    const [x, y] = [Math.round(u * img.w), Math.round((1 - v) * img.h)];
    if (cover(x, y) < 200) continue;
    const edge = [0, 1, 2, 3, 4, 5, 6, 7].some((q) => cover(Math.round(x + 34 * Math.cos(q * 0.785)), Math.round(y + 34 * Math.sin(q * 0.785))) < 100);
    if (!edge && r[3] > 0.28) continue;
    // Which way the hairs run here: along the least change in brightness.
    let [xx, xy, yy] = [0, 0, 0];
    for (let j = -14; j <= 14; j += 2) for (let i = -14; i <= 14; i += 2) {
      if (cover(x + i, y + j) < 200) continue;
      const [gx, gy] = [grey(x + i + 1, y + j) - grey(x + i - 1, y + j), grey(x + i, y + j + 1) - grey(x + i, y + j - 1)];
      (xx += gx * gx), (xy += gx * gy), (yy += gy * gy);
    }
    const turn = 0.5 * Math.atan2(2 * xy, xx - yy) + Math.PI / 2 + (r[4] - 0.5) * 0.5;
    const [du, dv] = [Math.cos(turn), -Math.sin(turn)];
    const [e1, e2] = [sub(P(lo, 1), P(lo, 0)), sub(P(lo, 2), P(lo, 0))];
    const [u1, v1, u2, v2] = [cap.uv[c[1] * 2] - cap.uv[c[0] * 2], cap.uv[c[1] * 2 + 1] - cap.uv[c[0] * 2 + 1], cap.uv[c[2] * 2] - cap.uv[c[0] * 2], cap.uv[c[2] * 2 + 1] - cap.uv[c[0] * 2 + 1]];
    const det = u1 * v2 - u2 * v1;
    if (Math.abs(det) < 1e-9) continue;
    const root = [0, 1, 2].map((x) => mix((q) => P(lo, q)[x])) as V3;
    const nrm = unit([0, 1, 2].map((x) => mix((q) => cap.nrm[cap.point[c[q]] * 3 + x])) as V3);
    let way = unit(add(mul(e1, (du * v2 - dv * u2) / det), mul(e2, (dv * u1 - du * v1) / det)));
    const out = sub(root, whorl), away = unit(sub(out, mul(nrm, dot(out, nrm))));
    if (dot(way, away) < 0) way = mul(way, -1);
    way = unit(add(way, mul(away, 0.35)));
    const side = unit(cross(way, nrm));
    const long = (edge ? 0.008 + 0.014 * r[5] : 0.018 + 0.020 * r[5]) * (edge && root[2] > bones.bind[4][2] ? 0.7 : 1);
    const lift = 0.0004 + 0.0016 * r[6] ** 3;
    const back = edge ? 0.45 : 0.5; // so much of it before the root, so that a lock starts among the others
    const path = [0, 0.32, 0.68, 1].map((s) => {
      const d = (s - back) * long;
      return onto(add(add(root, mul(way, d)), add(mul(nrm, -(d * d) / 0.16), mul(side, (r[7] - 0.5) * 0.005 * s * s))), lift * s * 1.4 + 0.0005 * Math.sin(s * 2.6) - 0.0004);
    });
    if (path.some((p) => p[1] > crown - 0.001)) continue; // under a hat's rim
    const lean = unit(add(nrm, add(mul(side, (r[4] - 0.5) * 0.8), mul(way, 0.25 * (r[6] - 0.5)))));
    list.push({ path, wide: edge ? 0.0011 + 0.0012 * r[2] : 0.0008 + 0.0012 * r[2], side, nrm: lean, ao: mix((q) => cap.ao[cap.point[c[q]]]), uv: [u, v], fine: true, face: cap.face[lo], joints: cap.joints.subarray(cap.point[c[0]] * J, cap.point[c[0]] * J + J) });
  }
  return blades({ source: cap.source, group: G('close'), slot: S('hair') }, list);
}

/** Whether a skin's picture shows the inside of the mouth there. */
function inMouth(u: number, v: number): boolean {
  return v < 0.145 && u > 0.753;
}

/** The front of the teeth as one smooth row above and one below, the lower on the jaw: at 2 m that is all of them there is to see. */
function teeth(raw: Float64Array, game: (p: ArrayLike<number>) => Float64Array): Part[] {
  const f = wardrobe('system/teeth/teeth_base'), pos = game(fit(f, raw)), jaw = JOINTS.indexOf('jaw'), head = JOINTS.indexOf('head');
  const points = Array.from({ length: pos.length / 3 }, (_, v) => ({ p: [...pos.subarray(v * 3, v * 3 + 3)] as V3, low: rig.weights[f.on[v * 3] * J + jaw] > 0.5 }));
  return [false, true].map((low) => {
    const mine = points.filter((q) => q.low === low).map((q) => q.p), wide = Math.max(...mine.map((p) => p[0])) * 0.94;
    const front = Math.min(...mine.map((p) => p[2]));
    const middle = mine.filter((p) => Math.abs(p[0]) < 0.006 && p[2] < front + 0.008).map((p) => p[1]), edge = low ? Math.max(...middle) : Math.min(...middle);
    const deep = Math.min(...mine.filter((p) => Math.abs(p[0]) > wide * 0.85).map((p) => p[2])) - front;
    const row = (y: number) => Array.from({ length: 13 }, (_, k): V3 => { const x = k / 6 - 1; return [x * wide, y, front + 0.0008 + deep * x * x]; });
    const p = solid('teeth', 'keep', G('close'), () => [[low ? jaw : head, 1]], [row(edge + (low ? -0.011 : 0.007)), row(edge - (low ? 0.003 : 0.002))], false);
    p.ao.fill(low ? 0.1 : 0.3); // behind the lips
    return p;
  });
}

/** Lashes, one by one, from the roots to the tips that MakeHuman's lash cards draw. */
async function lashes(raw: Float64Array, game: (p: ArrayLike<number>) => Float64Array, bones: Skeleton): Promise<Part> {
  const dir = 'system/eyelashes/eyelashes01', card = wardrobe(dir), pos = game(fit(card, raw)), img = await picture(cloth(dir).diffuse), o = card.obj;
  const list: Parameters<typeof blades>[1] = [];
  // The cards of the upper lids share one half of the picture: the half that lies higher on the face.
  const half = (t: number) => (o.uv[o.t[t * 3] * 2 + 1] > 0.5 ? 1 : 0), high = [0, 0], seen = [0, 0];
  for (let t = 0; t < o.v.length / 3; t++) (high[half(t)] += pos[o.v[t * 3] * 3 + 1]), seen[half(t)]++;
  const upperHalf = high[1] / seen[1] > high[0] / seen[0] ? 1 : 0;
  for (const name of ['eye.l', 'eye.r']) {
    const eye = bones.bind[JOINTS.indexOf(name)];
    // Points of the drawn hairs of this eye, by how far round the eye they are and which lid they are on.
    const rows = new Map<string, { p: V3; far: number }[]>();
    for (let t = 0; t < o.v.length / 3; t++) for (let i = 0; i <= 24; i++) for (let j = 0; j <= 24 - i; j++) {
      const w = [i / 24, j / 24, 1 - (i + j) / 24];
      const [u, v] = [0, 1].map((a) => w.reduce((s, x, k) => s + x * o.uv[o.t[t * 3 + k] * 2 + a], 0));
      if (look(img, u, v)[3] < 90) continue;
      const p = [0, 1, 2].map((a) => w.reduce((s, x, k) => s + x * pos[o.v[t * 3 + k] * 3 + a], 0)) as V3;
      if (p[0] * eye[0] < 0) continue;
      const key = `${Math.floor(((p[0] - eye[0]) / 0.018 + 1) * 17)},${half(t) === upperHalf ? 1 : 0}`;
      (rows.get(key) ?? rows.set(key, []).get(key)!).push({ p, far: Math.hypot(...sub(p, eye)) });
    }
    for (const [key, points] of rows) {
      const upper = key.endsWith('1');
      const sorted = points.sort((a, b) => a.far - b.far), [root, tip] = [sorted[0], sorted[sorted.length - 1]];
      if (tip.far - root.far < 0.0015) continue;
      const joints = Array(J).fill(0);
      joints[upper ? JOINTS.indexOf('lids') : 4] = 1;
      for (let k = 0; k < (upper ? 2 : 1); k++) {
        const r = [hash(root.p[0] * 900, k, 61), hash(root.p[0] * 900, k, 62)];
        const from = add(root.p, [(r[0] - 0.5) * 0.0006, 0, 0]);
        const to = add(add(from, mul(sub(tip.p, root.p), (upper ? 0.75 : 0.55) + 0.3 * r[1])), [(r[0] - 0.5) * 0.0012, 0, 0]);
        const bend: V3 = [0, upper ? -0.0008 : 0.0004, -0.0006];
        list.push({ path: [from, add(mean(from, to), bend), to], wide: upper ? 0.00034 : 0.0002, side: [1, 0, 0], nrm: [0, 0.3, -0.95], ao: 0.5, uv: [0, 0], face: -1, joints });
      }
    }
  }
  return blades({ source: 'lash', group: G('close'), slot: S('keep') }, list);
}

/** The colour slot of each triangle of a garment, patch by patch of its texture. */
async function patches(f: Fitted, diffuse: string, pos: Float64Array, slot: (p: Patch) => Slot | null): Promise<(Slot | null)[]> {
  const img = await picture(diffuse);
  const n = f.obj.v.length / 3;
  const root = Int32Array.from({ length: f.obj.uv.length / 2 }, (_, k) => k);
  const find = (a: number): number => (root[a] === a ? a : (root[a] = find(root[a])));
  for (let t = 0; t < n; t++) for (const k of [1, 2]) root[find(f.obj.t[t * 3 + k])] = find(f.obj.t[t * 3]);
  const sums = new Map<number, number[]>();
  for (let t = 0; t < n; t++) {
    const s = sums.get(find(f.obj.t[t * 3])) ?? sums.set(find(f.obj.t[t * 3]), [0, 0, 0, 0, 0]).get(find(f.obj.t[t * 3]))!;
    const [u, v] = [0, 1].map((a) => [0, 1, 2].reduce((x, k) => x + f.obj.uv[f.obj.t[t * 3 + k] * 2 + a] / 3, 0));
    const c = look(img, u, v);
    for (let k = 0; k < 3; k++) s[k] += c[k];
    s[3] += [0, 1, 2].reduce((x, k) => x + pos[f.obj.v[t * 3 + k] * 3 + 1] / 3, 0);
    s[4]++;
  }
  if (process.env.PATCHES) for (const s of sums.values()) console.log(basename(f.dir), s.slice(0, 3).map((x) => Math.round(x / s[4])).join(), (s[3] / s[4]).toFixed(2), s[4]);
  const of = new Map([...sums].map(([r, s]) => [r, slot({ rgb: [s[0] / s[4], s[1] / s[4], s[2] / s[4]], y: s[3] / s[4] })]));
  return Array.from({ length: n }, (_, t) => of.get(find(f.obj.t[t * 3]))!);
}

/** The scooter rider's helmet: a full-face one, its visor dark, sized to the head. */
function helmet(raw: Float64Array, game: (p: ArrayLike<number>) => Float64Array): { part: Part; triangles: number }[] {
  const dir = 'hats02_cc0/clothes/culturalibre_motorcycle_helmet';
  const f = wardrobe(dir);
  if (!SOURCE.has(dir)) SOURCE.set(dir, { ...cloth(dir), size: 240, grey: false, rough: 0.22 });
  const pos = game(fit(f, raw));
  const joints = new Float32Array((pos.length / 3) * J);
  for (let v = 0; v < pos.length / 3; v++) joints[v * J + 4] = 1;
  const p: Part = {
    source: dir, group: G('helmet'), pos, nrm: new Float64Array(0), ao: new Float64Array(pos.length / 3).fill(1), joints,
    point: f.obj.v.slice(), uv: new Float64Array([...f.obj.t].flatMap((t) => [f.obj.uv[t * 2], f.obj.uv[t * 2 + 1]])), tri: Int32Array.from(f.obj.v, (_, k) => k),
    slot: new Uint8Array(f.obj.v.length / 3), face: Int32Array.from({ length: f.obj.v.length / 3 }, (_, k) => k),
  };
  // The visor's patch of the texture is the lower left one.
  for (let t = 0; t < p.slot.length; t++) p.slot[t] = p.uv[t * 6] < 0.57 && p.uv[t * 6 + 1] < 0.4 ? S('keep') : S('helmet');
  return [{ part: weld(p), triangles: 620 }];
}

/** Shares corners that are the same point and texture coordinate. */
function weld(p: Part): Part {
  const ids = new Map<string, number>();
  const point: number[] = [], uv: number[] = [];
  const tri = p.tri.map((c) => {
    const key = `${p.point[c]},${p.uv[c * 2].toFixed(5)},${p.uv[c * 2 + 1].toFixed(5)}`;
    if (!ids.has(key)) {
      ids.set(key, point.length);
      point.push(p.point[c]);
      uv.push(p.uv[c * 2], p.uv[c * 2 + 1]);
    }
    return ids.get(key)!;
  });
  const out = { ...p, tri, point: new Int32Array(point), uv: new Float64Array(uv) };
  normals(out);
  return out;
}

// ---- The topi, sari, shawls, daura, packs and vest --------------------------------------------------------------

function make(person: Person, body: Float64Array, bones: Skeleton, jointsAt: (v: number) => Float32Array): { part: Part; triangles: number }[] {
  const out: { part: Part; triangles: number }[] = [];
  const at = (j: string) => bones.bind[JOINTS.indexOf(j)];
  const [hipY, chestY, neckY, shoulder] = [at('pelvis')[1], at('chest')[1], at('neck')[1], at('upper.r')];
  const s = person.tall / 1.7;

  /** Cloth lying over MakeHuman's own cloth guides (a body stocking, a long skirt), cut by `where`, pushed `lift` out. */
  const drape = (guide: 'helper-tights' | 'helper-skirt', source: string, slot: Slot, group: (typeof GROUPS)[number], uv: (x: number, y: number, z: number) => [number, number], where: (x: number, y: number, z: number, arm: number) => number, lift: (x: number, y: number, z: number) => number, fine = 1): Part => {
    const g = base.groups.indexOf(guide);
    const point = new Map<number, number>();
    const tri: number[] = [], face: number[] = [];
    base.g.forEach((x, t) => {
      if (x !== g) return;
      for (let c = 0; c < 3; c++) {
        const v = base.v[t * 3 + c];
        if (!point.has(v)) point.set(v, point.size);
        tri.push(point.get(v)!);
      }
      face.push(t);
    });
    const ids = [...point.keys()];
    let p: Part = {
      source, group: G(group), pos: new Float64Array(ids.flatMap((v) => [...body.subarray(v * 3, v * 3 + 3)])), nrm: new Float64Array(0), ao: new Float64Array(ids.length).fill(1),
      joints: new Float32Array(ids.flatMap((v) => [...jointsAt(v)])), point: Int32Array.from(ids, (_, k) => k), uv: new Float64Array(ids.length * 2), tri: new Int32Array(tri), slot: new Uint8Array(face.length).fill(S(slot)), face: new Int32Array(face),
    };
    normals(p);
    p = subdivide(p, fine);
    const arm = new Float64Array(p.ao.length);
    for (let v = 0; v < arm.length; v++) for (const j of [6, 7, 8, 9, 10, 11, 13, 14, 15, 16, 17, 18]) arm[v] += p.joints[v * J + j];
    const value = new Map<string, number>();
    const key = (x: number, y: number, z: number) => `${x},${y},${z}`;
    for (let v = 0; v < arm.length; v++) value.set(key(p.pos[v * 3], p.pos[v * 3 + 1], p.pos[v * 3 + 2]), where(p.pos[v * 3], p.pos[v * 3 + 1], p.pos[v * 3 + 2], arm[v]));
    p = clip(p, (x, y, z) => value.get(key(x, y, z)) ?? -1);
    for (let v = 0; v < p.ao.length; v++) {
      const [x, y, z] = [p.pos[v * 3], p.pos[v * 3 + 1], p.pos[v * 3 + 2]];
      const l = lift(x, y, z);
      for (let a = 0; a < 3; a++) p.pos[v * 3 + a] += p.nrm[v * 3 + a] * l;
    }
    for (let c = 0; c < p.point.length; c++) {
      const v = p.point[c];
      p.uv.set(uv(p.pos[v * 3], p.pos[v * 3 + 1], p.pos[v * 3 + 2]).map((q) => Math.min(0.999, Math.max(0.001, q))), c * 2);
    }
    normals(p);
    return p;
  };
  const front = (w: number, y0: number, y1: number) => (x: number, y: number): [number, number] => [0.5 + x / w, (y - y0) / (y1 - y0)];
  const skirtUv = front(0.75 * s, 0.03 * s, 1.05 * s);
  const folds = (x: number, z: number, depth: number, n: number) => depth * Math.sin(Math.atan2(x, -z) * n + 2 * noise(x * 8, z * 8));

  if (person.made.includes('sari')) {
    const ankle = 0.07 * s;
    out.push({
      part: drape('helper-skirt', 'sari', 'wrap', 'body', skirtUv, (_x, y) => y - ankle, (x, y, z) => {
        const low = smooth(hipY, ankle, y);
        // Pleats gathered at the front, gentle folds elsewhere.
        return 0.006 + (z < 0 && Math.abs(x - 0.02) < 0.11 ? 0.011 * Math.sin((x - 0.02) * 250) * low : 0) + folds(x, z, 0.007, 11) * low;
      }, 2),
      triangles: 620,
    });
    // The pallu: up across the front from the right hip, over the left shoulder, hanging down the back.
    const [a, b] = [[0.17 * s, hipY + 0.02], [shoulder[0] * -0.72, shoulder[1] + 0.06]];
    const len = Math.hypot(b[0] - a[0], b[1] - a[1]);
    const dir = [(b[0] - a[0]) / len, (b[1] - a[1]) / len];
    const across = (x: number, y: number) => (x - a[0]) * -dir[1] + (y - a[1]) * dir[0]; // up and to the left of the line is negative
    const inFront = (x: number, y: number) => Math.min(across(x, y) + 0.085 * s + 0.05 * smooth(a[1], b[1], y), 0.1 * s - across(x, y));
    const behind = (x: number, y: number) => Math.min(x + shoulder[0] * 1.08, -0.015 * s - x, y - (hipY - 0.12 * s));
    out.push({
      part: drape('helper-tights', 'pallu', 'wrap', 'body', (x, y, z) => (z < -0.02 ? [0.5 + across(x, y) / (0.24 * s), (y - hipY) / (0.75 * s)] : [(-0.015 * s - x) / (shoulder[0] * 1.08), (y - hipY + 0.2) / (0.9 * s)]),
        (x, y, z, arm) => Math.min(0.35 - arm, neckY + 0.03 * s - y, y > hipY - 0.14 * s ? 1 : -1, z < 0 ? inFront(x, y) : behind(x, y)),
        (x, y, z) => 0.02 + (z > 0 ? 0.012 + 0.03 * smooth(chestY, hipY, y) : 0) + 0.005 * Math.sin((z < 0 ? across(x, y) : x) * 130), 2),
      triangles: 380,
    });
  }
  const waistY = hipY + 0.12 * s;
  const wears = (m: Person['made'][number]) => person.made.includes(m);
  const blouse = wears('haku blouse') ? 'haku blouse' : wears('patchwork') ? 'patchwork' : wears('cholo') || wears('bhoto') ? 'cholo' : null;
  if (blouse) {
    // To the wrists and just past the waist, crossed over at the neck; a man's bhoto looser and longer.
    const [upper, hand] = [at('upper.r'), at('hand.r')];
    const reach = sub(hand, upper);
    const along = (x: number, y: number, z: number) => dot(sub([Math.abs(x), y, z], upper), reach) / dot(reach, reach);
    const loose = wears('bhoto');
    out.push({
      part: drape('helper-tights', blouse, blouse === 'cholo' ? 'top' : 'keep', 'body', front(1.3 * s, hipY, neckY + 0.06),
        (x, y, z, arm) => (arm > 0.5 ? 0.93 - along(x, y, z) : Math.min(y - (loose ? hipY - 0.02 * s : waistY - 0.05 * s), neckY + 0.02 * s - y, z < 0 ? Math.hypot(x, (y - neckY) * 0.6) - 0.045 * s : 1)),
        (x, y) => (loose ? 0.012 : 0.007) + 0.003 * Math.sin(y * 90 + x * 40), 1),
      triangles: 900,
    });
  }
  const skirt = (['lungi', 'haku patasi', 'banded gunyu', 'floral', 'tharu skirt', 'chuba', 'dhoti', 'robe'] as const).find(wears);
  if (skirt) {
    const plain = skirt === 'chuba' || skirt === 'dhoti' || skirt === 'robe';
    const hem = ({ 'haku patasi': 0.2, 'tharu skirt': 0.2, dhoti: 0.24, chuba: 0.06, robe: 0.11 } as Record<string, number>)[skirt] ?? 0.085;
    out.push({
      part: drape('helper-skirt', plain ? 'daura' : skirt, plain || skirt === 'lungi' ? 'legs' : 'keep', 'body', skirtUv, (_x, y) => y - hem * s, (x, y, z) => {
        const low = smooth(waistY, hem * s, y);
        return (skirt === 'dhoti' ? 0.02 : 0.007) + (z < 0 && Math.abs(x) < 0.12 ? 0.01 * Math.sin(x * 190) * low : 0) + folds(x, z, 0.007, 12) * low;
      }, 2),
      triangles: 620,
    });
  }
  if (wears('chuba') || wears('robe')) {
    // The sleeveless top of a chuba, crossed over to the right under the arm; a monk's vest.
    const chuba = wears('chuba');
    out.push({
      part: drape('helper-tights', 'daura', chuba ? 'legs' : 'top', 'body', front(1.3 * s, hipY, neckY + 0.06),
        (x, y, z, arm) => Math.min(0.32 - arm, y - waistY + 0.05 * s, neckY + (z < 0 ? -0.01 : 0.01) * s - y, z < 0 && chuba ? Math.hypot(x, (y - neckY) * 0.42) - 0.05 * s : 1, shoulder[0] * 1.02 - Math.abs(x)),
        () => 0.018, 1),
      triangles: 420,
    });
  }
  if (wears('pangden')) {
    // The married woman's striped apron, tied over the sash and falling to the shins.
    out.push({ part: drape('helper-skirt', 'pangden', 'keep', 'body', front(0.32 * s, 0.2 * s, waistY), (x, y, z) => Math.min(-0.02 - z, waistY - 0.03 * s - y, y - 0.2 * s, 0.15 * s - Math.abs(x)), (x) => 0.03 + 0.003 * Math.sin(x * 90), 2), triangles: 220 });
  }
  if (wears('gamcha')) {
    // A checked cotton cloth round the neck, its ends down the chest.
    out.push({
      part: drape('helper-tights', 'lungi', 'wrap', 'body', front(0.6 * s, hipY, neckY + 0.06), (x, y, z, arm) => Math.min(0.3 - arm, neckY + 0.035 * s - y, z < 0 ? Math.min(0.03 * s - Math.abs(Math.abs(x) - 0.075 * s), y - waistY - 0.06 * s) : Math.min(y - neckY + 0.05 * s, 0.105 * s - Math.abs(x))), (_x, y) => 0.026 + 0.003 * Math.sin(y * 110), 2),
      triangles: 200,
    });
  }
  if (wears('kachhad') || wears('labeda')) {
    // A man's knee-length wrap, or the skirts of his long shirt.
    out.push({ part: drape('helper-skirt', 'daura', wears('labeda') ? 'top' : 'legs', 'body', skirtUv, (_x, y) => y - 0.5 * s, (x, y, z) => 0.012 + folds(x, z, 0.008, 9) * smooth(hipY, 0.5 * s, y)), triangles: 300 });
  }
  if (wears('tikis')) {
    // A dark triangle of velvet down the back of the gunyu, its top under the patuka.
    out.push({ part: drape('helper-skirt', 'tikis', 'keep', 'body', front(0.5 * s, 0.4 * s, waistY), (x, y, z) => Math.min(z - 0.02, waistY - y, (y - 0.5 * s) * 0.55 - Math.abs(x)), () => 0.024, 1), triangles: 120 });
  }
  if (wears('istakot') || wears('wool istakot')) {
    out.push({
      part: drape('helper-tights', wears('istakot') ? 'istakot' : 'wool istakot', 'keep', 'body', (x, y, z) => (z < 0 ? front(0.62 * s, hipY, neckY + 0.06)(x, y) : [0.8, 0.5]),
        (x, y, z, arm) => Math.min(0.3 - arm, y - hipY - 0.01 * s, neckY - 0.012 * s - y, z < 0 ? Math.abs(x) - 0.02 * s - 0.06 * s * smooth(chestY, neckY, y) : 1, shoulder[0] * 0.98 - Math.abs(x)), () => 0.024, 1),
      triangles: 380,
    });
  }
  if (wears('patuka')) {
    out.push({ part: drape('helper-tights', 'patuka', 'shirt', 'body', front(0.5 * s, waistY - 0.055 * s, waistY + 0.055 * s), (_x, y, _z, arm) => Math.min(0.3 - arm, 0.05 * s - Math.abs(y - waistY)), (_x, y) => 0.034 + 0.003 * Math.sin(y * 260), 2), triangles: 200 });
  }
  /** A cloth from the hip on one side (1 right) over the other shoulder and back round behind, so wide each side of its line. */
  const sash = (side: number, wide: number, behind: number, bag: number, triangles: number) => {
    const [ax, ay] = [0.17 * s * side, waistY - 0.03 * s];
    const [bx, by] = [-0.72 * shoulder[0] * side, shoulder[1] + 0.06];
    const len = Math.hypot(bx - ax, by - ay);
    const across = (x: number, y: number) => ((x - ax) * (by - ay) - (y - ay) * (bx - ax)) / len;
    out.push({
      part: drape('helper-tights', 'sash', 'wrap', 'body', (x, y, z) => [0.5 + across(x, y) / (2 * (z < 0 ? wide : behind)), (y - hipY) / (0.6 * s)],
        (x, y, z, arm) => Math.min(0.35 - arm, neckY + 0.03 * s - y, y - waistY + 0.06 * s, (z < 0 ? wide : behind) - Math.abs(across(x, y))),
        (x, y, z) => 0.034 + 0.004 * Math.sin(across(x, y) * 150) + (z > 0 ? bag * smooth(chestY + 0.12, waistY + 0.05, y) : 0), 2),
      triangles,
    });
  };
  if (wears('bhangra')) (sash(1, 0.045 * s, 0.11 * s, 0.05, 260), sash(-1, 0.045 * s, 0.11 * s, 0.05, 260));
  if (wears('ghalek')) sash(1, 0.075 * s, 0.11 * s, 0.04, 380);
  if (wears('zen')) sash(1, 0.13 * s, 0.15 * s, 0, 420); // a monk's shawl, the right arm bare
  if (wears('gaa')) sash(1, 0.095 * s, 0.1 * s, 0, 380);
  if (wears('pachhyauri')) {
    // A white cloth hung over the left shoulder, front and back.
    out.push({
      part: drape('helper-tights', 'pachhyauri', 'keep', 'body', (x, y) => [0.5 + (x + 0.115 * s) / (0.11 * s), (y - hipY) / (0.55 * s)], (x, y, _z, arm) => Math.min(0.5 - arm, 0.05 * s - Math.abs(x + 0.115 * s), y - hipY + 0.03 * s, neckY + 0.03 * s - y), (_x, y) => 0.046 + 0.01 * smooth(chestY, hipY, y), 2),
      triangles: 200,
    });
  }
  if (wears('jewels')) {
    // Strings of coral with gold, and of green glass beads.
    const string = (source: string, deep: number, wide: number, lift: number) => {
      const low = (x: number) => neckY - deep * s + (x * x) / (0.045 * s) * (0.16 / deep);
      out.push({
        part: drape('helper-tights', source, 'keep', 'body', (x, y) => [0.5 + (Math.sign(x) * Math.hypot(x, y - neckY + deep * s)) / (0.5 * s), 0.5 + (y - low(x)) / (2 * wide * s)], (x, y, z, arm) => Math.min(0.3 - arm, -0.01 - z, neckY + 0.03 * s - y, wide * s * (1 + Math.abs(x) / (0.05 * s)) - Math.abs(y - low(x))), (_x, y) => lift * (1 - 0.75 * smooth(neckY - 0.07 * s, neckY + 0.02 * s, y)), 2),
        triangles: 150,
      });
    };
    string('pote', 0.2, 0.008, 0.043);
    string('coral', 0.14, 0.01, 0.046);
  }
  if (wears('daura')) {
    out.push({ part: drape('helper-skirt', 'daura', 'legs', 'body', skirtUv, (_x, y) => Math.min(y - 0.56 * s, hipY + 0.06 - y), (x, y, z) => -0.012 * smooth(0.5 * s, hipY, y) + folds(x, z, 0.006, 9)), triangles: 260 });
  }
  if (person.made.includes('skirt')) {
    out.push({ part: drape('helper-skirt', 'skirt', 'legs', 'body', skirtUv, (_x, y) => Math.min(y - 0.5 * s, hipY + 0.1 - y), (x, y, z) => 0.014 + folds(x, z, 0.007, 18) * smooth(hipY, 0.6 * s, y), 2), triangles: 340 });
  }
  if (person.made.includes('shawl')) {
    // Round both shoulders and the upper arms, open at the front, its ends hanging to the waist.
    const along = (x: number) => Math.abs(x) - shoulder[0];
    out.push({
      part: drape('helper-tights', 'shawl', 'wrap', 'body', front(0.85 * s, hipY, neckY + 0.1),
        (x, y, z, arm) => Math.min(
          neckY + 0.035 * s - y,
          0.17 * s - along(x) * 1.0,
          arm > 0.5 ? 0.2 * s - along(x) * 1.1 : 1,
          z < -0.02 ? Math.min(Math.abs(x) - 0.028 * s - 0.05 * s * smooth(chestY, neckY, y) * 0.4, y - hipY - 0.02 * s) : y - hipY - 0.1 * s + 0.2 * s * Math.abs(x)),
        (x, y, z) => 0.03 + 0.007 * Math.sin(y * 85 + x * 22) + 0.012 * smooth(chestY, hipY, y) + (z < 0 ? 0.004 * Math.sin(x * 120) : 0), 1),
      triangles: 620,
    });
  }
  if (person.made.includes('dupatta')) {
    // A long scarf looped across the chest, both ends thrown back over the shoulders.
    const loop = (x: number) => chestY + 0.035 * s + (x * x) / (0.16 * s);
    out.push({
      part: drape('helper-tights', 'dupatta', 'wrap', 'body', (x, y, z) => (z < 0 ? [(y - loop(x)) / (0.2 * s) + 0.5, 0.5 + x / (0.6 * s)] : [(Math.abs(x) - 0.035 * s) / (0.13 * s), (y - hipY + 0.1) / (0.75 * s)]),
        (x, y, z, arm) => Math.min(0.45 - arm, neckY + 0.02 * s - y, z < -0.01 ? Math.min(y - loop(x) + 0.055 * s, loop(x) + 0.1 * s + 0.1 * s * smooth(0.05, 0.12, Math.abs(x)) - y) : Math.min(Math.abs(x) - 0.035 * s, 0.155 * s - Math.abs(x), y - hipY + 0.06 * s)),
        (x, y, z) => 0.02 + (z > 0 ? 0.01 : 0) + 0.006 * Math.sin((z < 0 ? y - loop(x) : x) * 190), 2),
      triangles: 420,
    });
  }
  if (person.made.includes('vest')) {
    out.push({
      part: drape('helper-tights', 'vest', 'keep', 'vest', front(0.62 * s, hipY, neckY + 0.06),
        (x, y, z, arm) => Math.min(0.3 - arm, y - hipY - 0.06 * s, neckY - 0.005 * s - y, Math.hypot(x, (y - neckY) * 0.6) - 0.062 * s - (z < 0 ? 0.012 : 0), shoulder[0] * 0.98 - Math.abs(x)),
        (x, y) => 0.045 - 0.012 * smooth(chestY + 0.1, neckY, y) + 0.006 * Math.sin(y * 70) * (Math.abs(x) < 0.15 ? 1 : 0), 1),
      triangles: 420,
    });
  }

  // The crown of the head: the widest ring above the brow.
  const ring = (y: number) => {
    const box = [Infinity, -Infinity, Infinity, -Infinity];
    for (let v = 0; v < 13380; v++) {
      if (Math.abs(body[v * 3 + 1] - y) > 0.012 || jointsAt(v)[4] < 0.7) continue;
      box[0] = Math.min(box[0], body[v * 3]); box[1] = Math.max(box[1], body[v * 3]);
      box[2] = Math.min(box[2], body[v * 3 + 2]); box[3] = Math.max(box[3], body[v * 3 + 2]);
    }
    return { x: (box[0] + box[1]) / 2, z: (box[2] + box[3]) / 2, a: (box[1] - box[0]) / 2, b: (box[3] - box[2]) / 2 };
  };
  const onHead = (): [number, number][] => [[4, 1]];
  const crownY = person.tall;
  if (wears('jewels')) {
    // Gold discs at the ears, and the sirbandi round the brow with its drop.
    let ear: V3 = [0, 0, 0];
    for (let v = 0; v < 13380; v++) if (jointsAt(v)[4] > 0.7 && body[v * 3] > ear[0]) ear = [body[v * 3], body[v * 3 + 1], body[v * 3 + 2]];
    const disc = (c: V3, r: number, turn: number): V3[][] => [0, 1].map((k) => Array.from({ length: 13 }, (_, j) => {
      const a = (j / 12) * 2 * Math.PI;
      return add(c, [Math.cos(a) * r * k * Math.cos(turn), Math.sin(a) * r * k, Math.cos(a) * r * k * Math.sin(turn)]);
    }));
    for (const side of [1, -1]) for (const turn of [0.5, 0.5 + Math.PI]) out.push({ part: solid('gold', 'keep', G('hair'), onHead, disc([side * (ear[0] - 0.004), ear[1] - 0.04 * s, ear[2] - 0.004], 0.017 * s, side * turn), false), triangles: 12 });
    const y0 = crownY - 0.068 * s;
    const r = ring(y0);
    const brow = (k: number, dy: number, reach: number): V3[] => Array.from({ length: 13 }, (_, j) => {
      const a = ((j / 12) * 2 - 1) * reach;
      return [r.x + Math.sin(a) * r.a * k, y0 + dy + 0.02 * a * a * s, r.z - Math.cos(a) * r.b * k];
    });
    out.push({ part: solid('gold', 'keep', G('hair'), onHead, [brow(1.07, -0.006, 1.5), brow(1.075, 0.007, 1.5)], false), triangles: 40 });
    out.push({ part: solid('gold', 'keep', G('hair'), onHead, disc([r.x, y0 - 0.014 * s, r.z - r.b * 1.08], 0.013 * s, 0), false), triangles: 12 });
  }
  if (wears('tagi')) {
    const y0 = crownY - 0.075 * s;
    const r = ring(y0);
    // Straight sides and a flat top over a narrow brim turned up all round.
    const rows = [[0, 1.1], [-0.006, 1.2], [0.03, 1.27], [0.034, 1.24], [0.008, 1.14], [0.04, 1.12], [0.07, 1.08], [0.08, 0.98], [0.084, 0.5], [0.085, 0]];
    out.push({ part: solid('tagi', 'keep', G('hair'), onHead, rows.map(([y, w]) => Array.from({ length: 25 }, (_, j) => {
      const a = -(j / 24) * 2 * Math.PI;
      return [r.x + Math.sin(a) * r.a * w, y0 + y * s, r.z + Math.cos(a) * r.b * w] as V3;
    }))), triangles: 300 });
  }
  const hat = wears('topi') || wears('black topi');
  if (hat || wears('cap')) {
    const topi = hat;
    const y0 = crownY - 0.088 * s;
    const r = ring(y0);
    const rows = topi ? [[0, 1.12, 0], [0.035, 1.12, 0], [0.07, 1.06, 0], [0.098, 0.97, 0], [0.108, 0.8, 0], [0.1, 0.42, 0], [0.092, 0, 0]] : [[0, 1.13, 0], [0.04, 1.12, 0], [0.075, 0.95, 0], [0.1, 0.65, 0], [0.112, 0.3, 0], [0.114, 0, 0]];
    out.push({
      part: solid(wears('black topi') ? 'black topi' : topi ? 'topi' : 'cap', topi ? 'keep' : 'pack', G('hair'), onHead, rows.map(([y, w]) =>
        Array.from({ length: 25 }, (_, j) => {
          const a = (j / 24) * 2 * Math.PI;
          const [sx, sz] = [Math.sin(a), Math.cos(a)];
          // A topi stands higher on one side, with a dent along its top.
          const tilt = topi ? 0.012 * sx * (y / 0.1) - 0.012 * sz * (y / 0.1) : 0;
          return [r.x + sx * r.a * w, y0 + y * s + tilt + (topi ? 0 : 0.012 * sz), r.z + sz * r.b * w * 1.02] as V3;
        }).reverse(),
      )),
      triangles: topi ? 230 : 160,
    });
    if (!topi) {
      const brim = [0, 0.35, 0.7, 1, 1, 0.7, 0.35, 0].map((d, i) => Array.from({ length: 11 }, (_, j) => {
        const a = ((j / 10) * 2 - 1) * 1.15;
        const reach = d * 0.075 * Math.cos(a * 0.9);
        return [r.x + Math.sin(a) * r.a * 1.12, y0 + 0.004 - d * 0.014 - (i > 3 ? 0.004 : 0) - 0.02 * Math.abs(Math.sin(a)) * d, r.z - Math.cos(a) * r.b * 1.14 - reach] as V3;
      }));
      out.push({ part: solid('cap', 'pack', G('hair'), onHead, brim, false), triangles: 70 });
    }
  }
  if (person.made.includes('trek pack') || person.made.includes('satchel')) {
    const big = person.made.includes('trek pack');
    let back = 0; // the back's furthest, between the shoulder blades
    for (let v = 0; v < 13380; v++) if (Math.abs(body[v * 3]) < 0.1 && Math.abs(body[v * 3 + 1] - chestY - 0.08 * s) < 0.1 * s) back = Math.max(back, body[v * 3 + 2]);
    const onBack = (p: V3): [number, number][] => [[2, 0.5 + 0.5 * smooth(hipY, chestY, p[1])], [1, 0.5 - 0.5 * smooth(hipY, chestY, p[1])]];
    const box = (c: V3, h: V3, round: number, n = 20, m = 9): V3[][] =>
      Array.from({ length: m }, (_, i) => Array.from({ length: n + 1 }, (_, j) => {
        const pow = (x: number, e: number) => Math.sign(x) * Math.abs(x) ** e;
        const [e, a] = [-Math.PI / 2 + (Math.PI * i) / (m - 1), -(2 * Math.PI * j) / n];
        return add(c, [pow(Math.cos(e), round) * pow(Math.sin(a), round) * h[0], pow(Math.sin(e), round) * h[1], pow(Math.cos(e), round) * pow(Math.cos(a), round) * h[2]]);
      }));
    const kit: [string, Slot, V3, V3, number, number][] = big
      ? [['pack', 'pack', [0, chestY - 0.02, back + 0.15], [0.16, 0.27, 0.13], 0.5, 260], ['pack', 'pack', [0, chestY + 0.29, back + 0.14], [0.145, 0.07, 0.125], 0.6, 120], ['pack', 'pack', [0, chestY - 0.1, back + 0.29], [0.11, 0.13, 0.04], 0.5, 100], ['strap', 'keep', [0, chestY - 0.33, back + 0.15], [0.2, 0.055, 0.055], 0.9, 70]]
      : [['pack', 'pack', [0, chestY + 0.02 * s, back + 0.085 * s], [0.14 * s, 0.19 * s, 0.07 * s], 0.5, 200], ['pack', 'pack', [0, chestY - 0.05 * s, back + 0.16 * s], [0.11 * s, 0.09 * s, 0.025 * s], 0.5, 80]];
    for (const [source, slot, c, h, round, triangles] of kit) out.push({ part: solid(source, slot, G('pack'), onBack, box(c, h, round)), triangles });
    out.push({
      part: drape('helper-tights', 'strap', 'keep', 'pack', (x, y) => [0.5 + x, y * 0.5], (x, y, z, arm) => Math.min(0.6 - arm, 0.017 * s - Math.abs(Math.abs(x) - shoulder[0] * 0.62 - (z < 0 ? 0.55 * Math.max(0, chestY + 0.08 * s - y) : 0)), neckY + 0.05 - y, z < 0.03 ? y - chestY + 0.05 * s : 1, y - chestY + 0.05 * s), () => (big ? 0.044 : 0.034), 2),
      triangles: 170,
    });
  }
  return out;
}

// ---- The atlas ------------------------------------------------------------------------------------------------

/**
 * The faces the story shows from close by, on a page of their own: how light each point is against the atlas's softer
 * colour, and how high it stands. Where each goes, left, top, width and height; the player's gets the most.
 */
const PAGE_SIZE = 1024;
const PAGE: Record<string, [number, number, number, number]> = { young_asian_male: [0, 0, 1024, 512], middleage_asian_male: [0, 512, 512, 512], old_asian_male: [512, 512, 512, 512] };

/** A skin's texture, its brows (and moustache) painted on where the brow cards lie over the face. */
async function skin(person: Person, raw: Float64Array): Promise<void> {
  const dir = join(CACHE, 'system/skins', person.skin);
  const file = join(dir, readdirSync(dir).find((f) => f.endsWith('.png'))!);
  const img = await picture(file);
  const over = new Float32Array(img.w * img.h * 4);
  // The face's triangles, to find what each bit of brow lies over.
  const front: number[] = [];
  base.g.forEach((g, t) => {
    const v = base.v[t * 3];
    if (base.groups[g] === 'body' && raw[v * 3 + 1] > rig.at(raw, 'head____head')[1] - 0.4 && raw[v * 3 + 2] > rig.at(raw, 'head____head')[2]) front.push(t);
  });
  // The face's triangles in a grid over (x, y), so each bit of brow looks at a few.
  const CELL = 0.25;
  const grid = new Map<string, number[]>();
  for (const t of front) {
    const xs = [0, 1, 2].map((k) => raw[base.v[t * 3 + k] * 3]), ys = [0, 1, 2].map((k) => raw[base.v[t * 3 + k] * 3 + 1]);
    for (let i = Math.floor(Math.min(...xs) / CELL); i <= Math.floor(Math.max(...xs) / CELL); i++) for (let j = Math.floor(Math.min(...ys) / CELL); j <= Math.floor(Math.max(...ys) / CELL); j++) (grid.get(`${i},${j}`) ?? grid.set(`${i},${j}`, []).get(`${i},${j}`)!).push(t);
  }
  const corners = new Map(front.map((t) => [t, [0, 1, 2].map((k) => [...raw.subarray(base.v[t * 3 + k] * 3, base.v[t * 3 + k] * 3 + 3)] as V3)]));
  const onFace = (p: V3, reach = Infinity): [number, number] => {
    let best = reach;
    let at: [number, number] = [-1, -1]; // off the picture
    for (const t of grid.get(`${Math.floor(p[0] / CELL)},${Math.floor(p[1] / CELL)}`) ?? []) {
      const [a, b, c] = corners.get(t)!;
      // Straight back onto the face: where (x, y) falls inside the triangle.
      const area = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
      const u = ((b[0] - p[0]) * (c[1] - p[1]) - (c[0] - p[0]) * (b[1] - p[1])) / area;
      const v = ((c[0] - p[0]) * (a[1] - p[1]) - (a[0] - p[0]) * (c[1] - p[1])) / area;
      if (u < -1e-3 || v < -1e-3 || u + v > 1.001) continue;
      const d = Math.abs(u * a[2] + v * b[2] + (1 - u - v) * c[2] - p[2]);
      if (d < best) {
        best = d;
        at = [0, 1].map((k) => u * base.uv[base.t[t * 3] * 2 + k] + v * base.uv[base.t[t * 3 + 1] * 2 + k] + (1 - u - v) * base.uv[base.t[t * 3 + 2] * 2 + k]) as [number, number];
      }
    }
    return at;
  };
  const paint = (at: [number, number], rgb: number[], alpha: number) => {
    const [cx, cy] = [at[0] * img.w, (1 - at[1]) * img.h];
    for (let dy = -2; dy <= 2; dy++) {
      for (let dx = -2; dx <= 2; dx++) {
        const i = ((Math.round(cy) + dy) * img.w + Math.round(cx) + dx) * 4;
        const a = alpha * Math.exp(-(dx * dx + dy * dy) / 2.2);
        if (i < 0 || i >= over.length || a <= over[i + 3]) continue;
        over.set([rgb[0] * a, rgb[1] * a, rgb[2] * a, a], i);
      }
    }
  };
  const ink = person.grey ? [0.42, 0.4, 0.38] : [0.05, 0.035, 0.03];
  // Brows, then the roots of the lashes: the dark line that makes an eye.
  // A close face's brows and moustache are drawn hair by hair on its page.
  for (const [dir, strong, N, reach] of [[`system/eyebrows/${person.brows}`, 1.25, 26, Infinity], ['system/eyelashes/eyelashes01', 0.7, 9, 0.025]].slice(person.skin in PAGE ? 1 : 0) as [string, number, number, number][]) {
   const card = wardrobe(dir), o = card.obj, pos = fit(card, raw), hairs = await picture(cloth(dir).diffuse);
   for (let t = 0; t < o.v.length / 3; t++) {
    for (let i = 0; i <= N; i++) {
      for (let j = 0; j <= N - i; j++) {
        const w = [i / N, j / N, 1 - (i + j) / N];
        const [u, v] = [0, 1].map((a) => w.reduce((s, x, k) => s + x * o.uv[o.t[t * 3 + k] * 2 + a], 0));
        const alpha = look(hairs, u, v)[3] / 255;
        if (alpha < 0.1) continue;
        const p = [0, 1, 2].map((a) => w.reduce((s, x, k) => s + x * pos[o.v[t * 3 + k] * 3 + a], 0)) as V3;
        paint(onFace(p, reach), ink, Math.min(0.92, alpha * strong));
      }
    }
   }
  }
  await hairline(person, raw, img, over, ink);
  if (person.moustache && !(person.skin in PAGE)) {
    // Short hairs fanning out from under the nose, along the upper lip.
    const [nose, lip] = [rig.at(raw, 'levator05.L____tail'), rig.at(raw, 'oris05____tail')];
    void nose;
    for (let n = 0; n < 5200; n++) {
      const u = hash(n, 1) * 2 - 1;
      const v = hash(n, 2);
      const x = u * 0.3;
      const y = lip[1] + 0.035 + v * (0.115 - 0.05 * Math.abs(u)) - 0.075 * u * u;
      paint(onFace([x, y, lip[2] + 0.3]), ink, (person.grey ? 0.55 : 0.75) * (0.4 + 0.6 * hash(n, 3)) * smooth(1, 0.8, Math.abs(u)) * smooth(0, 0.2, Math.abs(u) + 0.06));
    }
  }
  SOURCE.set(person.skin, { diffuse: file, size: 620, grey: false, rough: 0.58, over });
}

/** Short hairs on the skin where the hair begins, thinning out over a centimetre, so that it grows from the head and isn't a cap on it. */
async function hairline(person: Person, raw: Float64Array, img: Picture, over: Float32Array, ink: number[]): Promise<void> {
  const worn = person.wear.find((w) => w.slot === 'hair');
  if (!worn || person.skin.includes('caucasian')) return; // fair hair has no such edge
  const f = wardrobe(worn.from), pos = fit(f, raw), pic = await picture(cloth(worn.from).diffuse);
  const REACH = person.skin in PAGE ? 0.2 : 0.13; // decimetres
  const cells = new Map<number, V3[]>(), seen = new Set<string>();
  const cell = (i: number, j: number, k: number) => ((i + 512) * 1024 + j + 512) * 1024 + k + 512;
  for (let t = 0; t < f.obj.v.length / 3; t++) for (let i = 0; i <= 8; i++) for (let j = 0; j <= 8 - i; j++) {
    const w = [i / 8, j / 8, 1 - (i + j) / 8];
    const [u, v] = [0, 1].map((a) => w.reduce((s, x, k) => s + x * f.obj.uv[f.obj.t[t * 3 + k] * 2 + a], 0));
    if (look(pic, u, v)[3] < 128) continue;
    const p = [0, 1, 2].map((a) => w.reduce((s, x, k) => s + x * pos[f.obj.v[t * 3 + k] * 3 + a], 0)) as V3;
    const spot = p.map((c) => Math.round(c / 0.025)).join(); // one point every 2.5 mm is plenty
    if (seen.has(spot)) continue;
    seen.add(spot);
    const c = cell(...(p.map((x) => Math.floor(x / REACH)) as V3));
    (cells.get(c) ?? cells.set(c, []).get(c)!).push(p);
  }
  const lowest = rig.at(raw, 'oris05____tail')[1]; // long hair on a neck leaves no stubble
  for (let t = 0; t < base.v.length / 3; t++) {
    if (base.groups[base.g[t]] !== 'body') continue;
    const at = [0, 1, 2].map((k) => raw.subarray(base.v[t * 3 + k] * 3, base.v[t * 3 + k] * 3 + 3));
    if (at.some((p) => p[1] < lowest)) continue;
    const q = [0, 1, 2].map((k) => [base.uv[base.t[t * 3 + k] * 2] * img.w, (1 - base.uv[base.t[t * 3 + k] * 2 + 1]) * img.h]);
    const area = (q[1][0] - q[0][0]) * (q[2][1] - q[0][1]) - (q[2][0] - q[0][0]) * (q[1][1] - q[0][1]);
    if (!area) continue;
    // The hair within reach of this triangle.
    const [lo, hi] = [Math.min, Math.max].map((f, s) => [0, 1, 2].map((a) => Math.floor((f(at[0][a], at[1][a], at[2][a]) + (s ? REACH : -REACH)) / REACH)));
    const hairs: V3[] = [];
    for (let i = lo[0]; i <= hi[0]; i++) for (let j = lo[1]; j <= hi[1]; j++) for (let k = lo[2]; k <= hi[2]; k++) hairs.push(...(cells.get(cell(i, j, k)) ?? []));
    if (!hairs.length) continue;
    const [x0, y0, x1, y1] = [Math.min(q[0][0], q[1][0], q[2][0]), Math.min(q[0][1], q[1][1], q[2][1]), Math.max(q[0][0], q[1][0], q[2][0]), Math.max(q[0][1], q[1][1], q[2][1])];
    for (let y = Math.floor(y0); y <= y1; y++) for (let x = Math.floor(x0); x <= x1; x++) {
      const b = ((x - q[0][0]) * (q[2][1] - q[0][1]) - (q[2][0] - q[0][0]) * (y - q[0][1])) / area;
      const c = ((q[1][0] - q[0][0]) * (y - q[0][1]) - (x - q[0][0]) * (q[1][1] - q[0][1])) / area;
      if (b < 0 || c < 0 || b + c > 1) continue;
      const p = [0, 1, 2].map((a) => (1 - b - c) * at[0][a] + b * at[1][a] + c * at[2][a]);
      let near = REACH * REACH;
      for (const h of hairs) near = Math.min(near, (h[0] - p[0]) ** 2 + (h[1] - p[1]) ** 2 + (h[2] - p[2]) ** 2);
      // Over the brow, what has hair below it too is no forehead but a hole in the cap.
      if (person.skin in PAGE && Math.abs(p[0]) < 0.5 && hairs.some((h) => h[1] < p[1] - 0.03 && Math.abs(h[0] - p[0]) < 0.06)) near = 0;
      // The head lies on its side in its picture, so hairs run along x.
      const off = person.skin in PAGE ? 0.06 : 0; // the cap stands off the head by so much
      const a = 0.95 * (1 - Math.max(0, Math.sqrt(near) - off) / (REACH - off)) ** 0.9 * (1 - 0.65 * (person.skin in PAGE ? smooth(off, REACH * 0.8, Math.sqrt(near)) : 1) * (1 - noise(x / 7, y / 1.3, 9))), o = (y * img.w + x) * 4;
      if (a > over[o + 3]) over.set([ink[0] * a, ink[1] * a, ink[2] * a, a], o);
    }
  }
}

interface Chart {
  source: string;
  faces: Set<number>;
  box: [number, number, number, number]; // u0, v0, u1, v1
  w: number;
  h: number;
  x: number;
  y: number;
}

// Shaping one person takes about a minute, so each is kept by what they are made of: cast.ts's entry and the code that
// shapes it. `WORKERS` (3) processes make the missing ones; `FILL` is one of those.
const SHAPING = [readFileSync(import.meta.filename, 'utf8').split('// ---- One person')[1].split('// ---- The atlas')[0], ...['makehuman.ts', 'mesh.ts'].map((f) => readFileSync(join(import.meta.dirname, f), 'utf8'))].join();
const kept = (p: Person) => join(CACHE, 'built', createHash('sha256').update(JSON.stringify(p, (_k, v) => (typeof v === 'function' ? String(v) : v)) + SHAPING).digest('hex').slice(0, 20));
const cast = CAST.filter((p) => !process.env.ONLY || process.env.ONLY.split(',').includes(p.name));
mkdirSync(join(CACHE, 'built'), { recursive: true });
if (process.env.FILL) {
  for (const p of cast) {
    const built = await build(p);
    const from = [...new Set(built.near.map((q) => q.source))].filter((n) => n !== p.skin && !SOURCE.get(n)!.make).map((n) => [n, SOURCE.get(n)!]);
    writeFileSync(kept(p), serialize({ ...built, person: null, from }));
  }
  process.exit(0);
}
{
  const missing = cast.filter((p) => !existsSync(kept(p))).map((p) => p.name);
  await Promise.all(Array.from({ length: Number(process.env.WORKERS ?? 3) }, async () => {
    for (let name = missing.shift(); name; name = missing.shift()) console.log((await promisify(execFile)(process.execPath, [import.meta.filename], { env: { ...process.env, ONLY: name, FILL: '1' } })).stdout.trim());
  }));
}
const people: Built[] = [];
for (const person of cast) {
  const { from, ...b } = deserialize(readFileSync(kept(person))) as Built & { from: [string, Source][] };
  for (const [name, src] of from) if (!SOURCE.has(name)) SOURCE.set(name, src);
  if (!SOURCE.has(person.skin)) await skin(person, shape(CORE, base, person.shape));
  people.push({ ...b, person });
}

const closeHair = new Set(people.flatMap((b) => b.near.filter((p) => p.group === G('close') && p.source.includes('hair')).map((p) => p.source)));

/** Where each source's used texture goes: its patches, packed at its own density. */
const charts: Chart[] = [];
const chartOf = new Map<string, Map<number, Chart>>();
{
  // Every triangle any person uses, by source.
  const used = new Map<string, Map<number, { uv: number[]; area: number }>>();
  for (const b of people) {
    for (const p of b.near) {
      const m = used.get(p.source) ?? used.set(p.source, new Map()).get(p.source)!;
      for (let t = 0; t < p.slot.length; t++) {
        const c = [0, 1, 2].map((k) => p.tri[t * 3 + k]);
        const e = [1, 2].map((k) => [0, 1, 2].map((a) => p.pos[p.point[c[k]] * 3 + a] - p.pos[p.point[c[0]] * 3 + a]) as V3);
        const was = m.get(p.face[t]);
        const uv = c.flatMap((x) => [p.uv[x * 2], p.uv[x * 2 + 1]]);
        if (was) was.uv.push(...uv);
        else m.set(p.face[t], { uv, area: Math.hypot(...cross(e[0], e[1])) / 2 });
      }
    }
  }
  for (const [source, faces] of used) {
    const map = new Map<number, Chart>();
    chartOf.set(source, map);
    const src = SOURCE.get(source)!;
    if (src.make) {
      const c: Chart = { source, faces: new Set(faces.keys()), box: [0, 0, 1, 1], w: MADE_SIZE[source], h: MADE_SIZE[source], x: 0, y: 0 };
      charts.push(c);
      for (const f of faces.keys()) map.set(f, c);
      continue;
    }
    // Patches: triangles whose texture boxes touch go together.
    const img = await picture(src.diffuse!);
    const cell = 64;
    const grid = new Map<number, number[]>();
    const list = [...faces.entries()].map(([f, x]) => {
      const us = x.uv.filter((_, k) => k % 2 === 0), vs = x.uv.filter((_, k) => k % 2 === 1);
      return { f, box: [Math.min(...us), Math.min(...vs), Math.max(...us), Math.max(...vs)], area: x.area, uv: x.uv };
    });
    // A skin's face and neck, its hands and feet, and the rest that hair and clothes mostly hide, which can do with little.
    const region = (box: number[]) => {
      if (!src.over) return 1;
      const [u, v] = [(box[0] + box[2]) / 2, (box[1] + box[3]) / 2];
      if (u > 0.752 && v > 0.18 && v < 0.86) return u < 0.96 && v > 0.33 && v < 0.645 ? (source in PAGE ? 1.9 : 3) : 0.8; // the face, ear to ear (the close ones only need their colour from here); the head behind it
      return v < 0.18 ? 1 : 0.35;
    };
    const root = list.map((_, i) => i);
    const find = (i: number): number => (root[i] === i ? i : (root[i] = find(root[i])));
    list.forEach((x, i) => {
      for (let a = Math.floor(x.box[0] * cell); a <= Math.floor(x.box[2] * cell); a++) for (let b = Math.floor(x.box[1] * cell); b <= Math.floor(x.box[3] * cell); b++) (grid.get(a * 4096 + b) ?? grid.set(a * 4096 + b, []).get(a * 4096 + b)!).push(i);
    });
    const gap = 2 / img.w;
    for (const near of grid.values()) {
      for (let i = 1; i < near.length; i++) {
        for (let j = 0; j < i; j++) {
          const [a, b] = [list[near[i]].box, list[near[j]].box];
          if (find(near[i]) !== find(near[j]) && region(a) === region(b) && a[0] <= b[2] + gap && b[0] <= a[2] + gap && a[1] <= b[3] + gap && b[1] <= a[3] + gap) root[find(near[i])] = find(near[j]);
        }
      }
    }
    const sets = new Map<number, typeof list>();
    list.forEach((x, i) => (sets.get(find(i)) ?? sets.set(find(i), []).get(find(i))!).push(x));
    // Texels per metre the source has, for the density asked of it.
    let [texels, metres] = [0, 0];
    for (const x of list) {
      texels += (Math.abs((x.uv[2] - x.uv[0]) * (x.uv[5] - x.uv[1]) - (x.uv[4] - x.uv[0]) * (x.uv[3] - x.uv[1])) / 2) * img.w * img.h;
      metres += x.area;
    }
    for (const set of sets.values()) {
      const scale = Math.min(1, (src.size * (closeHair.has(source) ? 1.7 : 1) * region(set[0].box)) / Math.sqrt(texels / metres));
      const box = [Math.min(...set.map((x) => x.box[0])), Math.min(...set.map((x) => x.box[1])), Math.max(...set.map((x) => x.box[2])), Math.max(...set.map((x) => x.box[3]))] as Chart['box'];
      const c: Chart = { source, faces: new Set(set.map((x) => x.f)), box, w: Math.ceil((box[2] - box[0]) * img.w * scale) + 1, h: Math.ceil((box[3] - box[1]) * img.h * scale) + 1, x: 0, y: 0 };
      charts.push(c);
      for (const x of set) map.set(x.f, c);
    }
  }
}
/**
 * How far worn cloth stands out (metres) at a point of a dressed body: rings where elbows, knees and ankles bend it,
 * pulls that fan out from the armpits and the crotch, and slack over the waist.
 */
function creases({ bind }: Skeleton): (p: V3) => number {
  const at = (j: string) => bind[JOINTS.indexOf(j)] as V3;
  const bell = (x: number, wide: number) => Math.exp(-((x / wide) ** 2));
  const fold = (turns: number) => (0.5 + 0.5 * Math.cos(turns * 2 * Math.PI)) ** 1.7 - 0.36;
  const limbs = ['.l', '.r'].map((s) => ({ out: Math.sign(at(`upper${s}`)[0]), shoulder: at(`upper${s}`), elbow: at(`fore${s}`), wrist: at(`hand${s}`), hip: at(`thigh${s}`), knee: at(`shin${s}`), ankle: at(`foot${s}`) }));
  const along = (p: V3, a: V3, b: V3) => { const d = sub(b, a), l = Math.hypot(...d); const s = dot(sub(p, a), d) / l; return { s, l, off: Math.hypot(...sub(sub(p, a), mul(d, s / l))) }; };
  return (p) => {
    const m = limbs[0].out * p[0] > 0 ? limbs[0] : limbs[1];
    // Folds wander, fork and fade out.
    const wander = 1.5 * noise(p[0] * 17 + p[2] * 9, p[1] * 11 - p[2] * 13, 31) + 0.5 * noise(p[0] * 41 - p[2] * 27, p[1] * 37 + p[2] * 19, 32);
    const some = smooth(0.18, 0.62, noise(p[0] * 13 - p[2] * 17 + 5, p[1] * 21 + p[2] * 8, 33));
    const upper = along(p, m.shoulder, m.elbow), fore = along(p, m.elbow, m.wrist);
    const arm = smooth(0.12, 0.085, Math.min(upper.s > -0.02 ? upper.off : 1, fore.s > 0 ? fore.off : 1));
    const s = fore.s > 0 ? fore.s : upper.s - upper.l; // from the elbow, down the arm
    const sleeve = fold(s / 0.034 + wander + p[2] * 9) * (0.0024 * bell(s, 0.085) + 0.0013 * bell(s - fore.l * 0.9, 0.06) + 0.0005);
    const [px, py] = [m.out * (p[0] - m.shoulder[0]) - 0.02, p[1] - m.shoulder[1] + 0.1]; // from the armpit, where the lines would meet off the cloth
    const pull = fold(Math.atan2(py, px) / 0.42 + wander * 0.6) * 0.0022 * bell(Math.hypot(px, py) - 0.1, 0.09) * smooth(0.03, 0.09, Math.hypot(px, py));
    const waist = m.hip[1] + 0.13;
    const slack = fold((p[1] + 0.25 * Math.abs(p[0])) / 0.05 + wander) * 0.0022 * bell(p[1] - waist, 0.09);
    const drape = fold((p[0] + 0.12 * p[1]) / 0.075 + wander) * 0.0009;
    const [k, a] = [p[1] - m.knee[1], p[1] - m.ankle[1]];
    const [cx, cy] = [m.out * p[0], p[1] - m.hip[1] + 0.07]; // from the crotch
    const legs = fold(p[1] / 0.04 + wander + p[2] * 6) * (0.0019 * bell(k, 0.09) + 0.0028 * bell(a - 0.05, 0.07) + 0.0004) + fold(Math.atan2(cy, cx) / 0.4 + wander * 0.6) * 0.0022 * bell(Math.hypot(cx, cy), 0.13) * smooth(0.02, 0.07, Math.hypot(cx, cy));
    const torso = smooth(m.hip[1] - 0.12, m.hip[1] + 0.02, p[1]);
    return some * (arm * sleeve + (1 - arm) * (torso * (pull + slack + drape) + (1 - torso) * legs));
  };
}
const way = (p: ArrayLike<number>, mid: V3) => Math.floor(((Math.atan2(p[0] - mid[0], p[2] - mid[2]) / Math.PI + 1) / 2) * 36) % 36;
/** Where someone's hair ends, all round the head: its lowest point in each of 36 directions. */
function ends(p: Part, img: Picture, mid: V3): number[] {
  const low = Array<number>(36).fill(9);
  for (let t = 0; t < p.slot.length; t++) for (let i = 0; i <= 4; i++) for (let j = 0; j <= 4 - i; j++) {
    const w = [i / 4, j / 4, 1 - (i + j) / 4], q = [0, 1, 2].map((k) => p.tri[t * 3 + k]);
    const [u, v] = [0, 1].map((a) => w.reduce((s, x, k) => s + x * p.uv[q[k] * 2 + a], 0));
    if (look(img, u, v)[3] < 128) continue;
    const at = [0, 1, 2].map((a) => w.reduce((s, x, k) => s + x * p.pos[p.point[q[k]] * 3 + a], 0));
    low[way(at, mid)] = Math.min(low[way(at, mid)], at[1]);
  }
  return low;
}

const PAD = 3;
/** Shelves of charts, tallest first. Whether they all fit. */
function pack(k: number): boolean {
  const sized = charts.map((c) => ({ c, w: Math.max(2, Math.round(c.w * k)), h: Math.max(2, Math.round(c.h * k)) })).sort((a, b) => b.h - a.h);
  const shelves: { y: number; h: number; x: number }[] = [];
  let y = 0;
  for (const s of sized) {
    const [w, h] = [s.w + 2 * PAD, s.h + 2 * PAD];
    let shelf = shelves.find((q) => q.h >= h && q.x + w <= ATLAS);
    if (!shelf) {
      if (y + h > TALL) return false;
      shelves.push((shelf = { y, h, x: 0 }));
      y += h;
    }
    s.c.x = shelf.x + PAD;
    s.c.y = shelf.y + PAD;
    shelf.x += w;
  }
  for (const s of sized) [s.c.w, s.c.h] = [s.w, s.h];
  return true;
}
let density = 1.6;
while (!pack(density)) density *= 0.98;
console.log(`atlas: ${charts.length} patches at ${density.toFixed(2)} of the density asked`);

const atlas = new Float32Array(ATLAS * TALL * 4); // linear light
const rough = new Uint8Array(128 * 128).fill(230);
const relief = new Float32Array(ATLAS * TALL * 2); // which way the surface leans: right and up in its texture
const toAtlas = (c: Chart, u: number, v: number): [number, number] => [c.x + ((u - c.box[0]) / (c.box[2] - c.box[0] || 1)) * c.w, c.y + ((c.box[3] - v) / (c.box[3] - c.box[1] || 1)) * c.h];

for (const c of charts) {
  const src = SOURCE.get(c.source)!;
  const img = src.diffuse ? await picture(src.diffuse) : null;
  const bump = src.normal ? await picture(src.normal) : null;
  const shade = src.ao ? await picture(src.ao) : null;
  // The jacket's shirt is printed in broad stripes that show no cloth: plain cotton instead.
  const printed = c.source.includes('casualsuit05') && people.some((b) => b.near.some((p) => p.source === c.source && p.face.some((f, t) => p.slot[t] === S('shirt') && c.faces.has(f))));
  const tall = new Float32Array(c.w * c.h); // where there is no normal map, what is bright stands out
  // Which texels a triangle covers, and how each lies on the body, to shade the cloth's folds as the sky would.
  const covered = new Uint8Array(c.w * c.h);
  const isHair = c.source.includes('hair');
  const isCloth = !!src.diffuse && src.grey && !isHair && !c.source.includes('shoe');
  const lie = bump || isCloth ? new Float32Array(c.w * c.h * 9) : null;
  const place = lie || isHair ? new Float32Array(c.w * c.h * 3) : null; // on the first body that wears it
  let wearer: Built | null = null, low: number[] = [], mid: V3 = [0, 0, 0];
  const first = new Set<number>();
  for (const b of people) {
    for (const p of b.near) {
      if (p.source !== c.source) continue;
      for (let t = 0; t < p.slot.length; t++) {
        if (!c.faces.has(p.face[t]) || chartOf.get(c.source)!.get(p.face[t]) !== c) continue;
        first.add(p.face[t]);
        const q = [0, 1, 2].map((k) => p.tri[t * 3 + k]);
        const uv = q.map((x) => toAtlas(c, p.uv[x * 2], p.uv[x * 2 + 1]).map((a, k) => a - (k ? c.y : c.x)));
        const area = (uv[1][0] - uv[0][0]) * (uv[2][1] - uv[0][1]) - (uv[2][0] - uv[0][0]) * (uv[1][1] - uv[0][1]);
        if (place && !wearer) {
          wearer = b;
          mid = b.skeleton.bind[4] as V3;
          if (isHair) low = ends(p, img!, mid);
        }
        let basis: number[] | null = null;
        if (lie) {
          const P = q.map((x) => [...p.pos.subarray(p.point[x] * 3, p.point[x] * 3 + 3)] as V3);
          const [e1, e2] = [sub(P[1], P[0]), sub(P[2], P[0])];
          const [du1, dv1, du2, dv2] = [p.uv[q[1] * 2] - p.uv[q[0] * 2], p.uv[q[1] * 2 + 1] - p.uv[q[0] * 2 + 1], p.uv[q[2] * 2] - p.uv[q[0] * 2], p.uv[q[2] * 2 + 1] - p.uv[q[0] * 2 + 1]];
          const r = du1 * dv2 - du2 * dv1 || 1e-9;
          basis = [...unit(mul(sub(mul(e1, dv2), mul(e2, dv1)), Math.sign(r))), ...unit(mul(sub(mul(e2, du1), mul(e1, du2)), Math.sign(r))), ...unit(cross(e1, e2))];
        }
        const x1 = Math.min(c.w - 1, Math.ceil(Math.max(...uv.map((a) => a[0]))));
        const y1 = Math.min(c.h - 1, Math.ceil(Math.max(...uv.map((a) => a[1]))));
        for (let y = Math.max(0, Math.floor(Math.min(...uv.map((a) => a[1])))); y <= y1; y++) {
          for (let x = Math.max(0, Math.floor(Math.min(...uv.map((a) => a[0])))); x <= x1; x++) {
            const [px, py] = [x + 0.5, y + 0.5];
            const a = ((uv[1][0] - px) * (uv[2][1] - py) - (uv[2][0] - px) * (uv[1][1] - py)) / area;
            const e = ((uv[2][0] - px) * (uv[0][1] - py) - (uv[0][0] - px) * (uv[2][1] - py)) / area;
            if (!(a >= -0.02 && e >= -0.02 && a + e <= 1.02)) continue;
            covered[y * c.w + x] = 1;
            if (place && wearer === b) for (let k = 0; k < 3; k++) place[(y * c.w + x) * 3 + k] = a * p.pos[p.point[q[0]] * 3 + k] + e * p.pos[p.point[q[1]] * 3 + k] + (1 - a - e) * p.pos[p.point[q[2]] * 3 + k];
            if (basis) lie!.set(basis, (y * c.w + x) * 9);
          }
        }
      }
    }
  }
  const crease = isCloth && wearer ? creases((wearer as Built).skeleton) : null;
  for (let y = 0; y < c.h; y++) {
    for (let x = 0; x < c.w; x++) {
      const [u, v] = [c.box[0] + ((x + 0.5) / c.w) * (c.box[2] - c.box[0]), c.box[3] - ((y + 0.5) / c.h) * (c.box[3] - c.box[1])];
      const rgba = [0, 0, 0, 0];
      let light = 1;
      if (src.make) {
        const n = 3;
        for (let k = 0; k < n * n; k++) {
          const m = src.make(u + ((k % n) / n - 0.33) / c.w, v + (Math.floor(k / n) / n - 0.33) / c.h);
          for (let a = 0; a < 3; a++) rgba[a] += linear(Math.max(0, m[a])) / (n * n);
        }
        rgba[3] = 1;
      } else {
        // The average of the source texels under this one, hair's colour weighted by its cover.
        const [sw, sh] = [((c.box[2] - c.box[0]) * img!.w) / c.w, ((c.box[3] - c.box[1]) * img!.h) / c.h];
        const [sx, sy] = [u * img!.w, (1 - v) * img!.h];
        const [nx, ny] = [Math.max(1, Math.round(sw)), Math.max(1, Math.round(sh))];
        let cover = 0;
        for (let j = 0; j < ny; j++) {
          for (let i = 0; i < nx; i++) {
            const tx = Math.min(img!.w - 1, Math.max(0, Math.floor(sx + ((i + 0.5) / nx - 0.5) * sw)));
            const ty = Math.min(img!.h - 1, Math.max(0, Math.floor(sy + ((j + 0.5) / ny - 0.5) * sh)));
            const o = (ty * img!.w + tx) * 4;
            const al = img!.px[o + 3] / 255;
            cover += al;
            for (let a = 0; a < 3; a++) {
              let s = LINEAR[img!.px[o + a]];
              if (src.over) s = s * (1 - src.over[o + 3]) + linear(src.over[o + 3] ? src.over[o + a] / src.over[o + 3] : 0) * src.over[o + 3];
              rgba[a] += s * al;
            }
          }
        }
        for (let a = 0; a < 3; a++) rgba[a] /= cover || 1;
        rgba[3] = cover / (nx * ny);
        if (closeHair.has(c.source)) rgba[3] = Math.min(1, rgba[3] * 1.7); // holes a pixel wide only flicker; the locks over it break its edge
        if (isHair && covered[y * c.w + x]) {
          // Cut hair thins out strand by strand, more at the nape than over the brow.
          const p = place!.subarray((y * c.w + x) * 3, (y * c.w + x) * 3 + 3), turn = Math.atan2(p[0] - mid[0], p[2] - mid[2]);
          const over = (p[1] - low[way(p, mid)]) / (Math.abs(turn) < 1.7 && !closeHair.has(c.source) ? 0.024 : closeHair.has(c.source) ? 0.016 : 0.008);
          if (over < 1) rgba[3] *= Math.min(1, Math.max(0, 0.5 + 2.5 * (over * 1.25 - noise(turn * (closeHair.has(c.source) ? 70 : 34), p[1] * 40, 41))));
        }
      }
      // The old man's daura under his coat: its front crosses over to his right, with a stitched edge.
      if (place && c.source.includes('male_suit_3') && rgba[0] > 0.1) {
        const [px, py] = [place[(y * c.w + x) * 3], place[(y * c.w + x) * 3 + 1]], off = (px + 0.035 - (1.38 - py) * 0.5) * 0.9;
        const line = (d: number, wide: number) => Math.exp(-((d / wide) ** 2));
        light *= 1 - 0.4 * line(off, 0.004) - 0.14 * line(off - 0.013, 0.003) - 0.2 * smooth(-0.03, 0, off) * smooth(0.002, 0, off);
      }
      if (lie && covered[y * c.w + x]) {
        const b = lie.subarray((y * c.w + x) * 9, (y * c.w + x) * 9 + 9);
        const n = [0, 0, 0];
        const r = bump ? Math.max(0, Math.round((((c.box[2] - c.box[0]) * bump.w) / c.w - 1) / 2)) : 0;
        if (!bump) n[2] = 1;
        else for (let j = -r; j <= r; j += Math.max(1, r)) for (let i = -r; i <= r; i += Math.max(1, r)) look(bump, u + i / bump.w, v + j / bump.h).slice(0, 3).forEach((s, a) => (n[a] += s / 127.5 - 1));
        const m = unit(n as V3);
        const fold = unit([m[0] * 1.6, m[1] * 1.6, m[2]]);
        const p = [...place!.subarray((y * c.w + x) * 3, (y * c.w + x) * 3 + 3)] as V3;
        if (crease && p[1] > 0) {
          const h = crease(p), d = [0, 1, 2].map((a) => (crease(p.map((q, k) => q + (k === a ? 0.003 : 0)) as V3) - h) / 0.003);
          for (let a = 0; a < 2; a++) fold[a] -= 2 * (d[0] * b[a * 3] + d[1] * b[a * 3 + 1] + d[2] * b[a * 3 + 2]);
          light *= 1 + Math.min(0.12, Math.max(-0.25, h * 160)); // a fold's bottom sees less sky, its worn ridge is paler
        }
        const at = ((c.y + y) * ATLAS + c.x + x) * 2;
        const lean = unit(fold);
        relief.set(lean.slice(0, 2), at);
        // What turns up to the sky is lighter: people stay upright, and in the shade the relief alone hardly shows.
        if (crease) light *= Math.min(1.35, Math.max(0.6, 1 + 0.8 * (lean[0] * b[1] + lean[1] * b[4] + (lean[2] - 1) * b[7])));
        light *= Math.min(1, Math.max(0.62, 1 - 1.8 * (1 - m[2]))); // creases darken, from no direction in particular
      }
      if (bump && src.grey) light *= 0.93 + 0.14 * hash(x * 1.7 + c.x, y * 2.3 + c.y); // the cloth's tooth
      if (shade) light *= 0.5 + 0.5 * linear(look(shade, u, v)[0] / 255);
      if (src.over && u > 0.7 && v > 0.18 && rgba[0] > 0.12) {
        // The photo's red nose and cheeks, halfway back to the skin's own colour; its light and dark stay.
        const l = 0.2126 * rgba[0] + 0.7152 * rgba[1] + 0.0722 * rgba[2];
        [1.57, 0.87, 0.58].forEach((q, a) => (rgba[a] += (l * q - rgba[a]) * (c.source in PAGE ? 0.25 : 0.5))); // close by, lips and cheeks need theirs
      }
      if (c.source in PAGE) {
        // Cropped hair where the hairline is: black over skin, not the brown of the picture's own.
        const o = src.over![(Math.min(img!.h - 1, Math.floor((1 - v) * img!.h)) * img!.w + Math.min(img!.w - 1, Math.floor(u * img!.w))) * 4 + 3], m = Math.min(1, o * 1.4);
        const l = 0.2126 * rgba[0] + 0.7152 * rgba[1] + 0.0722 * rgba[2];
        [1.1, 0.98, 0.88].forEach((q, a) => (rgba[a] = (rgba[a] + (l * q - rgba[a]) * m) * (1 - 0.6 * m)));
      }
      if (src.over && inMouth(u, v)) rgba.splice(0, 3, 0.07, 0.015, 0.012); // inside the mouth: its pale rim read as teeth
      if (c.source === 'eyes' && rgba[0] > 1.6 * rgba[2]) [0.3, 0.42, 0.6].forEach((q, a) => (rgba[a] *= q)); // dark brown
      tall[y * c.w + x] = printed ? 0.5 : Math.sqrt(0.2126 * rgba[0] + 0.7152 * rgba[1] + 0.0722 * rgba[2]);
      if (src.grey) {
        const g = src.flat || printed ? 0.38 + 0.24 * noise(u * 34, v * 9, 5) : // plain cotton, in soft folds
           0.2126 * rgba[0] + 0.7152 * rgba[1] + 0.0722 * rgba[2];
        rgba[0] = rgba[1] = rgba[2] = g;
      }
      atlas.set([rgba[0] * light, rgba[1] * light, rgba[2] * light, rgba[3]], ((c.y + y) * ATLAS + c.x + x) * 4);
    }
  }
  if (!bump && c.source !== 'eyes') {
    const strong = /hair/.test(c.source) ? 5 : src.make ? 1.2 : src.grey ? 2 : 1; // skin least
    const h = (x: number, y: number) => tall[Math.min(c.h - 1, Math.max(0, y)) * c.w + Math.min(c.w - 1, Math.max(0, x))];
    for (let y = 0; y < c.h; y++) for (let x = 0; x < c.w; x++) {
      const m = unit([(h(x - 1, y) - h(x + 1, y)) * strong, (h(x, y + 1) - h(x, y - 1)) * strong, 1]);
      const at = ((c.y + y) * ATLAS + c.x + x) * 2;
      relief.set(unit([m[0] + relief[at], m[1] + relief[at + 1], m[2]]).slice(0, 2), at); // over the folds, if it has any
    }
  }
  if (isHair) {
    // Strands apart, but one colour all over: some layers of the picture are far darker, and grey hair showed them as black.
    const px = (x: number, y: number) => ((c.y + y) * ATLAS + c.x + x) * 4, R = 10, even = new Float32Array(c.w * c.h);
    for (let y = 0; y < c.h; y++) for (let x = 0; x < c.w; x++) {
      let [sum, n] = [0, 1e-6];
      for (let j = Math.max(0, y - R); j <= Math.min(c.h - 1, y + R); j += 2) for (let i = Math.max(0, x - R); i <= Math.min(c.w - 1, x + R); i += 2) {
        const w = atlas[px(i, j) + 3];
        (sum += w * atlas[px(i, j)]), (n += w);
      }
      even[y * c.w + x] = 0.22 * Math.min(2.2, atlas[px(x, y)] / Math.max(0.004, sum / n)) ** 1.5;
    }
    for (let y = 0; y < c.h; y++) for (let x = 0; x < c.w; x++) atlas.fill(even[y * c.w + x], px(x, y), px(x, y) + 3);
  }
  // Spread each patch's colour out past its edge, so the smaller mipmaps don't pull the background in.
  const [X0, Y0, W, H] = [c.x - PAD, c.y - PAD, c.w + 2 * PAD, c.h + 2 * PAD];
  const solidAlpha = !(c.source.includes('hair') || c.source.includes('brow'));
  let done = new Uint8Array(W * H);
  for (let y = 0; y < c.h; y++) for (let x = 0; x < c.w; x++) if (src.make || covered[y * c.w + x] || !solidAlpha) done[(y + PAD) * W + x + PAD] = 1;
  for (let round = 0; round < 12; round++) {
    const next = done.slice();
    for (let y = 0; y < H; y++) {
      for (let x = 0; x < W; x++) {
        if (done[y * W + x]) continue;
        const sum = [0, 0, 0, 0];
        let n = 0;
        for (const [dx, dy] of [[1, 0], [-1, 0], [0, 1], [0, -1], [1, 1], [-1, -1], [1, -1], [-1, 1]]) {
          const [a, b] = [x + dx, y + dy];
          if (a < 0 || b < 0 || a >= W || b >= H || !done[b * W + a]) continue;
          const o = ((Y0 + b) * ATLAS + X0 + a) * 4;
          for (let k = 0; k < 4; k++) sum[k] += atlas[o + k];
          n++;
        }
        if (!n) continue;
        atlas.set(sum.map((q) => q / n), ((Y0 + y) * ATLAS + X0 + x) * 4);
        next[y * W + x] = 1;
      }
    }
    done = next;
  }
  if (solidAlpha) for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) atlas[((Y0 + y) * ATLAS + X0 + x) * 4 + 3] = 1;
  const [q, r] = [ATLAS / 128, TALL / 128];
  for (let y = Math.floor(Y0 / r); y <= Math.floor((Y0 + H - 1) / r); y++) for (let x = Math.floor(X0 / q); x <= Math.floor((X0 + W - 1) / q); x++) rough[Math.min(127, y) * 128 + Math.min(127, x)] = Math.round((isHair ? 0.55 : src.rough) * 255);
}

// Grey cloth is scaled so its brightest use keeps within a byte; the game divides its dyes by each slot's average.
const means = people.map(() => SLOTS.map(() => [1, 1, 1]));
for (const [source, map] of chartOf) {
  if (!SOURCE.get(source)!.grey) continue;
  const mine = new Set(map.values());
  let [sum, n] = [0, 0];
  for (const c of mine) for (let y = 0; y < c.h; y++) for (let x = 0; x < c.w; x++) {
    const o = ((c.y + y) * ATLAS + c.x + x) * 4;
    if (atlas[o + 3] > 0.5) (sum += atlas[o]), n++;
  }
  // Worn denim's pale thighs would be cut off at white.
  const lit: number[] = [];
  for (const c of mine) for (let y = 0; y < c.h; y += 3) for (let x = 0; x < c.w; x += 3) if (atlas[((c.y + y) * ATLAS + c.x + x) * 4 + 3] > 0.5) lit.push(atlas[((c.y + y) * ATLAS + c.x + x) * 4]);
  const pale = lit.sort((a, b) => a - b)[Math.floor(lit.length * 0.98)] ?? 1;
  const k = Math.min(0.42 / (sum / Math.max(1, n)), 1 / pale);
  for (const c of mine) for (let y = -PAD; y < c.h + PAD; y++) for (let x = -PAD; x < c.w + PAD; x++) {
    const o = ((c.y + y) * ATLAS + c.x + x) * 4;
    for (let a = 0; a < 3; a++) atlas[o + a] = Math.min(1, atlas[o + a] * k);
  }
}
const sampleAtlas = (x: number, y: number) => {
  const o = (Math.min(TALL - 1, Math.max(0, Math.floor(y))) * ATLAS + Math.min(ATLAS - 1, Math.max(0, Math.floor(x)))) * 4;
  return [atlas[o], atlas[o + 1], atlas[o + 2], atlas[o + 3]];
};
people.forEach((b, i) => {
  const sums = SLOTS.map(() => [0, 0, 0, 0]);
  for (const p of b.near) {
    for (let t = 0; t < p.slot.length; t++) {
      const c = chartOf.get(p.source)!.get(p.face[t])!;
      const q = [0, 1, 2].map((k) => p.tri[t * 3 + k]);
      const P = q.map((x) => [...p.pos.subarray(p.point[x] * 3, p.point[x] * 3 + 3)] as V3);
      const area = Math.hypot(...cross(sub(P[1], P[0]), sub(P[2], P[0])));
      const [u, v] = [0, 1].map((a) => q.reduce((s, x) => s + p.uv[x * 2 + a] / 3, 0));
      const rgba = sampleAtlas(...toAtlas(c, u, v));
      if (rgba[3] < 0.4 || (p.slot[t] === S('hair') && p.source === b.person.skin)) continue;
      for (let k = 0; k < 3; k++) sums[p.slot[t]][k] += rgba[k] * area;
      sums[p.slot[t]][3] += area;
    }
  }
  sums.forEach((s, k) => s[3] && (means[i][k] = [s[0] / s[3], s[1] / s[3], s[2] / s[3]]));
  means[i][S('keep')] = [1, 1, 1];
});

// ---- The close faces ---------------------------------------------------------------------------------------------

/** What `page` holds: a face's lightness against the atlas (its square root, 1 at 180), and its height. */
const page = new Uint8Array(PAGE_SIZE * PAGE_SIZE * 2).fill(180);
for (let k = 1; k < page.length; k += 2) page[k] = 128;
/** The patch with the nose in it. */
const faceOf = (source: string) => [...new Set(chartOf.get(source)?.values() ?? [])].filter(({ box }) => box[0] < 0.88 && box[2] > 0.88 && box[1] < 0.486 && box[3] > 0.486).sort((a, b) => b.w * b.h - a.w * a.h)[0];
const LUMA = [0.2126, 0.7152, 0.0722];
for (const [source, [X, Y, W, H]] of Object.entries(PAGE)) {
  const c = faceOf(source), who = people.find((b) => b.person.skin === source)?.person;
  if (!c || !who) continue;
  const src = SOURCE.get(source)!, img = await picture(src.diffuse!), raw = shape(CORE, base, who.shape);
  const uvAt = (x: number, y: number) => [c.box[0] + ((x + 0.5) / W) * (c.box[2] - c.box[0]), c.box[3] - ((y + 0.5) / H) * (c.box[3] - c.box[1])];
  // Each texel's place on the face, decimetres.
  const place = new Float32Array(W * H * 3).fill(NaN);
  for (let t = 0; t < base.v.length / 3; t++) {
    if (base.groups[base.g[t]] !== 'body') continue;
    const q = [0, 1, 2].map((k) => [((base.uv[base.t[t * 3 + k] * 2] - c.box[0]) / (c.box[2] - c.box[0])) * W, ((c.box[3] - base.uv[base.t[t * 3 + k] * 2 + 1]) / (c.box[3] - c.box[1])) * H]);
    const [x0, x1] = [Math.max(0, Math.floor(Math.min(q[0][0], q[1][0], q[2][0]))), Math.min(W - 1, Math.ceil(Math.max(q[0][0], q[1][0], q[2][0])))];
    const [y0, y1] = [Math.max(0, Math.floor(Math.min(q[0][1], q[1][1], q[2][1]))), Math.min(H - 1, Math.ceil(Math.max(q[0][1], q[1][1], q[2][1])))];
    const area = (q[1][0] - q[0][0]) * (q[2][1] - q[0][1]) - (q[2][0] - q[0][0]) * (q[1][1] - q[0][1]);
    if (!area) continue;
    for (let y = y0; y <= y1; y++) for (let x = x0; x <= x1; x++) {
      const a = ((q[1][0] - x - 0.5) * (q[2][1] - y - 0.5) - (q[2][0] - x - 0.5) * (q[1][1] - y - 0.5)) / area;
      const b = ((q[2][0] - x - 0.5) * (q[0][1] - y - 0.5) - (q[0][0] - x - 0.5) * (q[2][1] - y - 0.5)) / area;
      if (a < -0.02 || b < -0.02 || a + b > 1.02) continue;
      for (let k = 0; k < 3; k++) place[(y * W + x) * 3 + k] = a * raw[base.v[t * 3] * 3 + k] + b * raw[base.v[t * 3 + 1] * 3 + k] + (1 - a - b) * raw[base.v[t * 3 + 2] * 3 + k];
    }
  }
  const on = (x: number, y: number) => !Number.isNaN(place[(y * W + x) * 3]);
  // The skin's lightness at the page's own fineness, smoothly between the picture's texels.
  const texel = (x: number, y: number) => {
    const o = (Math.min(img.h - 1, Math.max(0, y)) * img.w + Math.min(img.w - 1, Math.max(0, x))) * 4;
    return LUMA.reduce((s, l, a) => s + l * LINEAR[img.px[o + a]], 0);
  };
  const cubic = (t: number) => { const a = Math.abs(t); return a < 1 ? 1.5 * a ** 3 - 2.5 * a * a + 1 : a < 2 ? -0.5 * a ** 3 + 2.5 * a * a - 4 * a + 2 : 0; };
  const light = new Float32Array(W * H), ink = new Float32Array(W * H), tall = new Float32Array(W * H);
  for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
    const [u, v] = uvAt(x, y), sx = u * img.w - 0.5, sy = (1 - v) * img.h - 0.5;
    let sum = 0;
    for (let j = -1; j <= 2; j++) for (let i = -1; i <= 2; i++) sum += texel(Math.floor(sx) + i, Math.floor(sy) + j) * cubic(Math.floor(sx) + i - sx) * cubic(Math.floor(sy) + j - sy);
    light[y * W + x] = Math.max(0.001, sum);
    // Short hairs where the hair begins, and the lids' dark rims, from the skin's own overlay.
    const o = (Math.min(img.h - 1, Math.round(sy)) * img.w + Math.min(img.w - 1, Math.round(sx))) * 4;
    ink[y * W + x] = Math.min(1, src.over![o + 3] * 1.45);
  }
  // Which texel shows a point seen from the front, so that hairs can be drawn one by one where they grow.
  const front = new Map<number, number>();
  const eye = rig.at(raw, 'eye.L____head'), lip = rig.at(raw, 'oris05____tail');
  const FINE = 0.004;
  const key = (x: number, y: number) => Math.round(x / FINE) * 8192 + Math.round((y - lip[1]) / FINE);
  for (let k = 0; k < W * H; k++) {
    const [x, y, z] = place.subarray(k * 3, k * 3 + 3);
    if (Number.isNaN(x) || Math.abs(x) > 0.8 || z < eye[2] - 0.35) continue;
    const was = front.get(key(x, y));
    if (was === undefined || place[was * 3 + 2] < z) front.set(key(x, y), k);
  }
  const texelAt = (x: number, y: number) => {
    for (const [dx, dy] of [[0, 0], [1, 0], [-1, 0], [0, 1], [0, -1], [1, 1], [-1, -1], [1, -1], [-1, 1], [2, 0], [-2, 0], [0, 2], [0, -2]]) {
      const k = front.get(key(x + dx * FINE, y + dy * FINE));
      if (k !== undefined) return k;
    }
    return -1;
  };
  /** One hair on the skin, from its root on, tapering. */
  const hair = (x: number, y: number, way: number, long: number, bend: number, dark: number) => {
    const n = Math.ceil(long / 0.0035);
    for (let i = 0; i <= n; i++) {
      const a = way + bend * (i / n), k = texelAt(x, y), d = dark * (1 - 0.75 * (i / n) ** 2);
      if (k >= 0) {
        ink[k] = Math.max(ink[k], d);
        tall[k] = Math.max(tall[k], 0.28 * d);
        // Its soft sides.
        for (const o of [1, -1, W, -W]) if (k + o >= 0 && k + o < W * H) ink[k + o] = Math.max(ink[k + o], d * 0.5);
      }
      x += Math.cos(a) * 0.0035;
      y += Math.sin(a) * 0.0035;
    }
  };
  // Brows: rooted where MakeHuman's brow card is drawn, upright by the nose and lying down toward the temple.
  {
    const dir = `system/eyebrows/${who.brows}`, card = wardrobe(dir), o = card.obj, pos = fit(card, raw), hairs = await picture(cloth(dir).diffuse);
    const roots: [number, number][] = [];
    for (let t = 0; t < o.v.length / 3; t++) for (let i = 0; i <= 26; i++) for (let j = 0; j <= 26 - i; j++) {
      const w = [i / 26, j / 26, 1 - (i + j) / 26];
      const [u, v] = [0, 1].map((a) => w.reduce((s, x, k) => s + x * o.uv[o.t[t * 3 + k] * 2 + a], 0));
      if (look(hairs, u, v)[3] < 110) continue;
      roots.push([0, 1].map((a) => w.reduce((s, x, k) => s + x * pos[o.v[t * 3 + k] * 3 + a], 0)) as [number, number]);
    }
    const [inner, outer] = [Math.min(...roots.map((p) => Math.abs(p[0]))), Math.max(...roots.map((p) => Math.abs(p[0])))];
    for (let n = 0; n < (W > 512 ? 2400 : 1000); n++) {
      const [x, y] = roots[Math.floor(hash(n, 1, 71) * roots.length)], side = Math.sign(x), along = (Math.abs(x) - inner) / (outer - inner);
      const up = 1.25 - 1.45 * smooth(0, 0.55, along) - 0.25 * along + (hash(n, 2, 71) - 0.5) * 0.5; // from upright to a little downward
      hair(x + (hash(n, 3, 71) - 0.5) * 0.012, y + (hash(n, 4, 71) - 0.5) * 0.012, side > 0 ? up : Math.PI - up, 0.05 + 0.05 * hash(n, 5, 71), side * -0.35, (who.grey ? 0.7 : 0.9) * (0.6 + 0.3 * hash(n, 6, 71)) * (0.4 + 0.6 * smooth(0, 0.3, along)));
    }
  }
  if (who.moustache) for (let n = 0; n < 2600; n++) {
    const u = hash(n, 1, 72) * 2 - 1, x = u * 0.3, y = lip[1] + 0.055 + hash(n, 2, 72) * (0.1 - 0.05 * Math.abs(u)) - 0.075 * u * u;
    hair(x, y, -Math.PI / 2 + u * 0.95 + (hash(n, 3, 72) - 0.5) * 0.5, 0.045 + 0.045 * hash(n, 4, 72), u * 0.3, (who.grey ? 0.45 : 0.68) * (0.5 + 0.5 * hash(n, 5, 72)) * smooth(1, 0.85, Math.abs(u)));
  }
  // A close shave's shadow: hairs too short to have a direction.
  const cheek = (p: ArrayLike<number>) => smooth(eye[1] - 0.42, eye[1] - 0.75, p[1]) * smooth(lip[1] - 1.0, lip[1] - 0.6, p[1]);
  // Pores, a hair's breadth deep and three or four to the millimetre's square on the nose and cheeks.
  const pore = (x: number, y: number, cell: number, s: number) => {
    const [i, j] = [Math.floor(x / cell), Math.floor(y / cell)];
    let near = 9;
    for (let a = -1; a <= 1; a++) for (let b = -1; b <= 1; b++) near = Math.min(near, Math.hypot(i + a + 0.2 + 0.6 * hash(i + a, j + b, s) - x / cell, j + b + 0.2 + 0.6 * hash(i + a, j + b, s + 1) - y / cell) + 0.12 * hash(i + a, j + b, s + 2));
    return smooth(0.34, 0.1, near);
  };
  const soft = (from: Float32Array, R: number) => {
    // Two box blurs each way, near enough a bell.
    let a = from;
    for (let pass = 0; pass < 4; pass++) {
      const b = new Float32Array(W * H), [dx, dy, n, m] = pass % 2 ? [0, 1, H, W] : [1, 0, W, H];
      for (let l = 0; l < m; l++) {
        let sum = 0;
        const at = (i: number) => a[pass % 2 ? Math.min(n - 1, Math.max(0, i)) * W + l : l * W + Math.min(n - 1, Math.max(0, i))];
        for (let i = -R; i <= R; i++) sum += at(i);
        for (let i = 0; i < n; i++) {
          b[(l * dx + i * dy) * W + (i * dx + l * dy)] = sum / (2 * R + 1);
          sum += at(i + R + 1) - at(i - R);
        }
      }
      a = b;
    }
    return a;
  };
  const px = W / ((c.box[3] - c.box[1]) * 930) || 2; // about how many texels a millimetre has, across
  const smoothed = soft(light, Math.max(2, Math.round(1.1 * px)));
  let lost = 0;
  const edge = soft(Float32Array.from({ length: W * H }, (_, k) => (Number.isNaN(place[k * 3]) ? 0 : 1)), 9);
  const out = new Float32Array(W * H);
  for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
    const k = y * W + x, p = place.subarray(k * 3, k * 3 + 3), here = on(x, y);
    const mm = [p[0] * 100 + p[2] * 37, p[1] * 100 + p[2] * 53];
    const oily = here ? Math.max(smooth(0.75, 0.2, Math.hypot(p[0], (p[1] - eye[1] + 0.35) * 0.9)), 0.35) : 0;
    const dots = here ? oily * (0.7 * pore(mm[0], mm[1], 0.75, 81) + 0.5 * pore(mm[0] + 7, mm[1], 1.3, 82)) : 0;
    const beard = here && !who.grey ? cheek(p) * 0.2 * smooth(0.62, 0.8, noise(mm[0] * 2.1, mm[1] * 2.1, 83)) : 0;
    let l = light[k] * (1 - 0.16 * dots) * (1 - beard);
    const dark = who.grey ? 0.05 : 0.012;
    l = l * (1 - ink[k]) + dark * ink[k];
    out[k] = l;
    const line = Math.max(-1, Math.min(1, ((light[k] - smoothed[k]) / smoothed[k]) * (who.grey ? 8 : 5))); // the picture's own lines and pores
    const grain = here ? noise(mm[0] * 1.7, mm[1] * 1.7, 84) - 0.5 : 0;
    tall[k] += 0.5 + 0.3 * line - 0.24 * dots + 0.05 * grain;
  }
  // Against what the atlas shows here, so that the two together are this face.
  for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
    const k = y * W + x, ax = c.x + ((x + 0.5) / W) * c.w - 0.5, ay = c.y + ((y + 0.5) / H) * c.h - 0.5;
    let under = 0;
    for (const [i, j] of [[0, 0], [1, 0], [0, 1], [1, 1]]) {
      const [fx, fy] = [ax - Math.floor(ax), ay - Math.floor(ay)], o = ((Math.floor(ay) + j) * ATLAS + Math.floor(ax) + i) * 4;
      under += (i ? fx : 1 - fx) * (j ? fy : 1 - fy) * LUMA.reduce((s, q, a) => s + q * atlas[o + a], 0);
    }
    const fade = smooth(0.55, 0.98, edge[k]) * smooth(0, 0.03, Math.min(x / W, 1 - x / W, y / H, 1 - y / H)), ratio = 1 + (out[k] / Math.max(0.004, under) - 1) * fade;
    if (ratio > 2) lost++;
    page[((Y + y) * PAGE_SIZE + X + x) * 2] = Math.round(Math.min(1, Math.sqrt(Math.max(0, ratio) / 2)) * 255);
    page[((Y + y) * PAGE_SIZE + X + x) * 2 + 1] = Math.round(Math.min(1, Math.max(0, 0.5 + (tall[k] - 0.5) * fade)) * 255);
  }
  console.log(`${source}: a face of ${W} x ${H} for ${c.box.map((x) => x.toFixed(2)).join(' ')} at ${c.w} x ${c.h}, ${px.toFixed(1)} texels a millimetre, ${lost} too light to show`);
}

// ---- Writing --------------------------------------------------------------------------------------------------

mkdirSync(OUT, { recursive: true });
const bytes = new Uint8Array(ATLAS * TALL * 4);
for (let k = 0; k < bytes.length; k += 4) {
  for (let a = 0; a < 3; a++) bytes[k + a] = Math.round(encoded(Math.min(1, atlas[k + a])) * 255);
  bytes[k + 3] = Math.round(Math.min(1, atlas[k + 3]) * 255);
}
await sharp(bytes, { raw: { width: ATLAS, height: TALL, channels: 4 } }).webp({ quality: 80, alphaQuality: 70, effort: 6 }).toFile(join(OUT, 'people.webp'));

// The relief at half the size, one lean over the other in grey: a picture's colours are kept at half its detail.
const HALF = ATLAS / 2;
const lean = new Uint8Array(HALF * TALL);
for (let k = 0; k < 2; k++) for (let y = 0; y < TALL / 2; y++) for (let x = 0; x < HALF; x++) {
  const sum = [0, 1, ATLAS, ATLAS + 1].reduce((s, o) => s + relief[((y * 2) * ATLAS + x * 2 + o) * 2 + k], 0);
  lean[(k * TALL / 2 + y) * HALF + x] = Math.round((sum / 8 + 0.5) * 255);
}
const pages = new Uint8Array(PAGE_SIZE * PAGE_SIZE * 2);
for (let k = 0; k < PAGE_SIZE * PAGE_SIZE; k++) (pages[k] = page[k * 2]), (pages[PAGE_SIZE * PAGE_SIZE + k] = page[k * 2 + 1]);
await sharp(pages, { raw: { width: PAGE_SIZE, height: PAGE_SIZE * 2, channels: 1 } }).resize(PAGE_SIZE / 2, PAGE_SIZE).webp({ quality: 88, effort: 6 }).toFile(join(OUT, 'faces.webp')); // drawn fine, kept at half: nobody is seen from nearer than 2 m
await sharp(lean, { raw: { width: HALF, height: TALL, channels: 1 } }).webp({ quality: 78, effort: 6 }).toFile(join(OUT, 'relief.webp'));

const chunks: Uint8Array[] = [];
const write = (a: ArrayBufferView) => {
  const b = new Uint8Array(a.buffer, a.byteOffset, a.byteLength);
  chunks.push(b.slice());
  if (b.length % 4) chunks.push(new Uint8Array(4 - (b.length % 4))); // everything starts on four bytes
};
write(new Uint32Array([0x50505332, people.length, J, SLOTS.length, GROUPS.length, 128])); // '2SPP'
write(rough);
// The middles of the irises and how wide they are, then each close face: where it is in the atlas and on its page (0..1).
{
  const eyes = [...new Set(chartOf.get('eyes')!.values())], iris: number[] = [];
  for (const [u, v] of [[0.29, 0.29], [0.7046, 0.7034]]) {
    const c = eyes.find((q) => u > q.box[0] && u < q.box[2] && v > q.box[1] && v < q.box[3])!, [x, y] = toAtlas(c, u, v), [x1, y1] = toAtlas(c, u + 0.114, v - 0.114);
    iris.push(x / ATLAS, y / TALL, (x1 - x) / ATLAS, (y1 - y) / TALL);
  }
  const rects = Object.entries(PAGE).flatMap(([source, [x, y, w, h]]) => {
    const c = faceOf(source);
    return c ? [c.x / ATLAS, c.y / TALL, (c.x + c.w) / ATLAS, (c.y + c.h) / TALL, x / PAGE_SIZE, y / PAGE_SIZE, (x + w) / PAGE_SIZE, (y + h) / PAGE_SIZE] : [2, 2, 3, 3, 0, 0, 1, 1];
  });
  write(new Float32Array([...iris, ...rects]));
}

/** Numbers as differences from the one before, low bytes then high: they pack to about two thirds. */
function packed(values: number[], stride: number): Uint8Array {
  const n = values.length / stride;
  const out = new Uint8Array(values.length * 2);
  for (let k = 0; k < stride; k++) {
    let last = 0;
    for (let i = 0; i < n; i++) {
      const d = (values[i * stride + k] - last) & 0xffff;
      last = values[i * stride + k];
      const z = d & 0x8000 ? ((~d & 0x7fff) << 1) | 1 : d << 1; // small either way round
      out[k * n + i] = z & 255;
      out[values.length + k * n + i] = z >> 8;
    }
  }
  return out;
}

const stats: string[] = [];
people.forEach((b, i) => {
  write(new Float32Array([...b.foot, b.person.tall]));
  write(new Float32Array(b.skeleton.bind.flat()));
  write(new Float32Array(b.skeleton.align.flat()));
  write(new Float32Array(means[i].flat()));
  const counts: number[] = [];
  for (const parts of [b.near, b.far]) {
    // One mesh, its triangles in order of group.
    const seen = new Map<string, number>();
    const vert: { p: Part; c: number; chart: Chart; slot: number }[] = [];
    const index: number[] = [];
    const groups: number[] = [];
    for (let g = 0; g < GROUPS.length; g++) {
      for (const [n, p] of parts.entries()) {
        if (p.group !== g) continue;
        for (let t = 0; t < p.slot.length; t++) {
          const chart = chartOf.get(p.source)!.get(p.face[t])!;
          for (let k = 0; k < 3; k++) {
            const key = `${n},${p.tri[t * 3 + k]},${p.slot[t]},${chart.x},${chart.y}`;
            if (!seen.has(key)) {
              seen.set(key, vert.length);
              vert.push({ p, c: p.tri[t * 3 + k], chart, slot: p.slot[t] });
            }
            index.push(seen.get(key)!);
          }
        }
      }
      groups.push(index.length);
    }
    const LO = [-1, -0.05, -0.6], SPAN = [2, 2.05, 1.2];
    const quant: number[] = [], rest: number[] = [], uv: number[] = [];
    for (const { p, c, chart, slot } of vert) {
      const v = p.point[c];
      for (let a = 0; a < 3; a++) quant.push(Math.round(Math.min(1, Math.max(0, (p.pos[v * 3 + a] - LO[a]) / SPAN[a])) * 16383));
      const [x, y] = toAtlas(chart, p.uv[c * 2], p.uv[c * 2 + 1]);
      uv.push(Math.round((x / ATLAS) * 16383), Math.round((y / TALL) * 16383));
      const w = Array.from(p.joints.subarray(v * J, v * J + J), (q, j) => [q, j]).sort((a, z) => z[0] - a[0]).slice(0, 4);
      const sum = w.reduce((s, q) => s + q[0], 0);
      const share = w.map((q) => Math.round((q[0] / sum) * 255));
      share[0] += 255 - share.reduce((s, q) => s + q, 0);
      rest.push(...[0, 1, 2].map((a) => Math.round(p.nrm[v * 3 + a] * 127) & 255), Math.round(p.ao[v] * 255), slot, ...w.map((q, k) => (share[k] ? q[1] : 0)), ...share.slice(0, 3));
    }
    counts.push(vert.length, index.length / 3);
    write(new Uint32Array([vert.length, ...groups]));
    write(packed(quant, 3));
    write(packed(uv, 2));
    const R = 12;
    const planes = new Uint8Array(rest.length);
    rest.forEach((x, k) => (planes[(k % R) * vert.length + Math.floor(k / R)] = x));
    write(planes);
    write(packed(index, 1));
  }
  stats.push(`${b.person.name}: near ${counts[1]} triangles, ${counts[0]} points; far ${counts[3]}, ${counts[2]}`);
});
const all = new Uint8Array(chunks.reduce((n, c) => n + c.length, 0));
let offset = 0;
for (const c of chunks) {
  all.set(c, offset);
  offset += c.length;
}
const zipped = gzipSync(all, { level: 9 });
zipped[9] = 255; // the same file from any system
writeFileSync(join(OUT, 'people.bin'), zipped);
console.log(stats.join('\n'));
console.log(`people.bin ${(zipped.length / 1024).toFixed(0)} kB (${(all.length / 1024).toFixed(0)} unpacked), people.webp ${(readFileSync(join(OUT, 'people.webp')).length / 1024).toFixed(0)} kB, ${createHash('sha256').update(all).digest('hex').slice(0, 12)}`);
