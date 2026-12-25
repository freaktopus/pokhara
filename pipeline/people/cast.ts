// Who walks Pokhara's streets: the bodies, clothes and hair build-people.ts makes its people from. Colours are
// chosen in the game (engine/game/src/figure.rs), so one entry here is many people there.
import type { Shape } from './makehuman.ts';

/** What colours a piece of a person in the game. `KEEP` pieces keep their own. */
export const SLOTS = ['skin', 'keep', 'hair', 'top', 'shirt', 'legs', 'shoes', 'wrap', 'pack', 'helmet', 'vest'] as const;
export type Slot = (typeof SLOTS)[number];
/** Pieces that come and go together: a helmet goes on instead of the hair (or hat). `close` is the strands and lashes of someone seen from close by. */
export const GROUPS = ['body', 'hair', 'helmet', 'vest', 'pack', 'close'] as const;

/** A patch of a garment's texture: its average colour (0..255) and its height on the body (metres). */
export interface Patch {
  rgb: [number, number, number];
  y: number;
}

export interface Wear {
  /** Folder in the unpacked packs. */
  from: string;
  /** Or none, to leave a patch out. */
  slot: Slot | ((p: Patch) => Slot | null);
  triangles: number;
  group?: (typeof GROUPS)[number];
  /** Only where this is positive, metres on the body (x right, y up, z back). */
  where?: (x: number, y: number, z: number) => number;
  /** Pushed out from the body, metres, over what is worn under it. */
  out?: number;
  /** Metres its 'shirt' lies under the rest of it. */
  under?: number;
  /** Texture for cloth whose own has a print on it. */
  plain?: boolean;
  /** Texels a metre in the atlas, when not the usual 300. */
  fine?: number;
  /** A skirt's middle hangs from the hips by so much (0 to 1), so that it sinks between the knees of someone seated. */
  sag?: number;
}

export interface Person {
  name: string;
  shape: Shape;
  /** Height standing, metres, in shoes. */
  tall: number;
  skin: string;
  brows: string;
  moustache?: boolean;
  grey?: boolean;
  /** Outermost first. */
  wear: Wear[];
  /** Cloth and kit made in build-people.ts. */
  made: ('topi' | 'cap' | 'sari' | 'shawl' | 'dupatta' | 'daura' | 'trek pack' | 'satchel' | 'vest' | 'skirt'
    | 'cholo' | 'bhoto' | 'haku blouse' | 'lungi' | 'haku patasi' | 'kachhad' | 'tikis' | 'istakot' | 'patuka' | 'bhangra' | 'ghalek' | 'gaa' | 'pachhyauri' | 'jewels' | 'black topi'
    | 'banded gunyu' | 'floral' | 'tharu skirt' | 'patchwork' | 'chuba' | 'pangden' | 'dhoti' | 'gamcha' | 'robe' | 'zen' | 'wool istakot' | 'tagi' | 'labeda')[];
  helmet?: boolean;
  /** Someone the story shows from close by: a finer face and eyes, lashes, and so many strands of hair over the cap. */
  close?: number;
}

const SYS = 'system/clothes/';
const jeans = (p: Patch) => p.rgb[2] > p.rgb[0] + 18;
/**
 * A face: `east` to `south`, how much of MakeHuman's asian shape against its caucasian one, a little african (the
 * three it has) for the fuller lips and broader nose of the hills. No one of these belongs to a community: every
 * community has all of them.
 */
const mix = (east: number, broad = 0.1) => ({ asian: east, african: broad, caucasian: 1 - east - broad });
/** Details by short name: each `eyes/l-…`, `cheek/l-…` on both sides. */
const face = (d: Record<string, number>): Record<string, number> =>
  Object.fromEntries(Object.entries(d).flatMap(([k, v]) => (k.includes('/') ? [[k, v]] : /^(eye|cheek)-/.test(k) ? ['l', 'r'].map((s) => [`${k.startsWith('eye') ? 'eyes' : 'cheek'}/${s}-${k}`, v]) : [[`${k.split('-')[0]}/${k}`, v]])));

const shoes = (n: string, triangles = 260): Wear => ({ from: `${SYS}${n}`, slot: 'shoes', triangles });
const hair = (from: string, triangles: number): Wear => ({ from, slot: 'hair', triangles, group: 'hair' });

export const CAST: Person[] = [
  {
    name: 'jacket', // also the player
    shape: { gender: 'male', age: { young: 1 }, race: mix(0.72, 0.13), muscle: 0.15, weight: -0.1, detail: face({ 'nose-scale-horiz-incr': 0.3, 'nose-width1-incr': 0.2, 'nose-point-down': 0.15, 'cheek-bones-incr': 0.35, 'eye-epicanthus-in': 0.2, 'mouth-lowerlip-volume-incr': 0.2, 'head-oval': 0.4, 'chin-width-incr': 0.1 }) },
    tall: 1.74, skin: 'young_asian_male', brows: 'eyebrow008', helmet: true, close: 1950,
    wear: [{ from: `${SYS}male_casualsuit05`, slot: (p) => (jeans(p) ? 'legs' : p.rgb[0] > p.rgb[1] + 15 ? 'shirt' : 'top'), triangles: 3000, fine: 640 }, shoes('shoes05', 420), hair('hair01_cc0/hair/culturalibre_hair_02', 1500)],
    made: ['vest'],
  },
  {
    name: 'shirt',
    shape: { gender: 'male', age: { young: 0.85, old: 0.15 }, race: mix(0.85, 0.08), muscle: 0.1, weight: 0.1, detail: face({ 'head-round': 0.5, 'nose-scale-horiz-incr': 0.35, 'nose-hump-decr': 0.2, 'cheek-bones-incr': 0.5, 'eye-scale-decr': 0.2 }) },
    tall: 1.69, skin: 'young_asian_male', brows: 'eyebrow012', helmet: true,
    wear: [{ from: `${SYS}male_casualsuit03`, slot: (p) => (jeans(p) ? 'legs' : 'top'), triangles: 1500 }, shoes('shoes04'), hair('system/hair/short01', 600)],
    made: ['vest'],
  },
  {
    name: 'work shirt',
    shape: { gender: 'male', age: { young: 0.55, old: 0.45 }, race: mix(0.5, 0.15), muscle: 0.0, weight: 0.35, detail: face({ 'nose-hump-incr': 0.4, 'nose-scale-vert-incr': 0.2, 'nose-scale-horiz-incr': 0.2, 'head-rectangular': 0.4, 'eye-bag-incr': 0.3 }) },
    tall: 1.68, skin: 'middleage_asian_male', brows: 'eyebrow001', moustache: true, helmet: true, close: 1600,
    wear: [{ from: `${SYS}male_casualsuit01`, slot: (p) => (p.rgb[0] > p.rgb[2] + 8 || p.y < 0.12 ? 'keep' : p.y > 0.95 ? 'top' : 'legs'), triangles: 1700 }, shoes('shoes02'), hair('hair01_cc0/hair/culturalibre_hair_02', 1000)],
    made: ['vest'],
  },
  {
    name: 'daura', // daura suruwal, a coat and the dhaka topi
    shape: { gender: 'male', age: { young: 0.2, old: 0.8 }, race: mix(0.5, 0.12), muscle: -0.3, weight: -0.1, detail: face({ 'nose-hump-incr': 0.4, 'cheek-volume-decr': 0.4, 'cheek-bones-incr': 0.3 }) },
    tall: 1.64, skin: 'old_asian_male', brows: 'eyebrow012', helmet: true, moustache: true, grey: true, close: 700,
    // The daura: a knee-length tunic, crossed over, under a dark waistcoat; the suruwal below. The suit's tie and pocket square stay off.
    wear: [
      { from: 'suits01_cc0/clothes/toigo_male_suit_3', slot: (p) => (p.rgb[0] > p.rgb[2] + 90 || (p.rgb[0] > 90 && Math.abs(p.y - 1.22) < 0.03) ? null : p.rgb[0] > 90 ? 'shirt' : 'top'), triangles: 2100, where: (_x, y) => y - 0.86, out: 0.012, under: 0.007 },
      { from: 'dress01_cc0/clothes/wdg_mycenaean_tunic', slot: 'shirt', triangles: 420, where: (_x, y) => 0.96 - y, out: 0.003, plain: true, sag: 0.4 },
      { from: 'pants01_cc0/clothes/toigo_wool_pants', slot: 'legs', triangles: 420, where: (_x, y) => 0.62 - y },
      shoes('shoes04'), hair('system/hair/short02', 600),
    ],
    made: ['topi'],
  },
  {
    name: 'sweater',
    shape: { gender: 'male', age: { young: 0.5, old: 0.5 }, race: mix(0.7, 0.1), muscle: 0.1, weight: 0.55, detail: face({ 'head-round': 0.6, 'head-fat-incr': 0.3, 'nose-volume-incr': 0.3, 'nose-scale-horiz-incr': 0.3 }) },
    tall: 1.66, skin: 'middleage_asian_male', brows: 'eyebrow001', moustache: true, helmet: true,
    wear: [{ from: 'shirts01_cc0/clothes/toigo_fisherman_sweater', slot: 'top', triangles: 900 }, { from: 'pants01_cc0/clothes/toigo_wool_pants', slot: 'legs', triangles: 600 }, shoes('shoes01'), hair('system/hair/short02', 600)],
    made: [],
  },
  {
    name: 'polo',
    shape: { gender: 'male', age: { child: 0.2, young: 0.8 }, race: mix(0.78, 0.15), muscle: 0.1, weight: -0.35, detail: face({ 'head-oval': 0.5, 'nose-scale-horiz-incr': 0.2, 'mouth-scale-horiz-incr': 0.2, 'eye-epicanthus-in': 0.3, 'chin-prominent-decr': 0.2 }) },
    tall: 1.68, skin: 'young_asian_male', brows: 'eyebrow012', helmet: true, close: 1450,
    wear: [{ from: 'shirts01_cc0/clothes/namuhekam_male_polo_shirt', slot: 'top', triangles: 1250, out: 0.004, plain: true }, { from: `${SYS}male_casualsuit05`, slot: (p) => (jeans(p) ? 'legs' : null), triangles: 900, fine: 640, where: (x, y) => Math.min(0.97 - y, 0.27 - Math.abs(x)) }, shoes('shoes06'), hair('system/hair/short01', 600)],
    made: ['satchel'],
  },
  {
    name: 'trekker',
    shape: { gender: 'male', age: { young: 0.9, old: 0.1 }, race: { caucasian: 1 }, muscle: 0.3, weight: 0, detail: { 'head/head-rectangular': 0.3 } },
    tall: 1.82, skin: 'young_caucasian_male', brows: 'eyebrow009', helmet: true,
    wear: [{ from: 'pants01_cc0/clothes/toigo_wool_pants', slot: 'legs', triangles: 420, where: (_x, y) => y - 0.44, out: 0.01 }, { from: 'shirts01_cc0/clothes/toigo_basic_tucked_t-shirt', slot: 'top', triangles: 700, out: 0.004 }, { from: 'shoes01_cc0/clothes/toigo_ankle_boots_male', slot: 'shoes', triangles: 300 }, hair('system/hair/short03', 400)],
    made: ['trek pack', 'cap'],
  },
  {
    name: 'schoolboy',
    shape: { gender: 'male', age: { child: 0.85, young: 0.15 }, race: mix(0.82, 0.1), muscle: -0.1, weight: -0.2, detail: face({ 'head-round': 0.3, 'nose-scale-horiz-incr': 0.2, 'ears/l-ear-scale-incr': 0.2, 'ears/r-ear-scale-incr': 0.2 }) },
    tall: 1.42, skin: 'young_asian_male', brows: 'eyebrow012',
    wear: [{ from: `${SYS}male_elegantsuit01`, slot: (p) => (p.rgb[0] > 60 ? 'keep' : p.y > 0.72 ? 'top' : 'legs'), triangles: 1700 }, shoes('shoes04'), hair('system/hair/short01', 600)],
    made: ['satchel'],
  },
  {
    name: 'kurta', // kurta suruwal and a dupatta
    shape: { gender: 'female', age: { young: 1 }, race: mix(0.55, 0.12), muscle: -0.1, weight: -0.1, detail: face({ 'head-oval': 0.5, 'nose-hump-incr': 0.15, 'eye-scale-incr': 0.2 }) },
    tall: 1.59, skin: 'young_asian_female', brows: 'eyebrow010', helmet: true,
    wear: [{ from: 'dress01_cc0/clothes/wdg_mycenaean_tunic', slot: 'top', triangles: 900, out: 0.004 }, { from: 'pants01_cc0/clothes/toigo_harem_pants', slot: 'legs', triangles: 600, where: (_x, y) => 0.66 - y, plain: true }, { from: 'shoes01_cc0/clothes/toigo_mj_cloth_shoes', slot: 'shoes', triangles: 200 }, hair('system/hair/braid01', 1000)],
    made: ['dupatta'],
  },
  {
    name: 'kurta shawl',
    shape: { gender: 'female', age: { young: 0.5, old: 0.5 }, race: mix(0.85, 0.08), muscle: -0.1, weight: 0.45, detail: face({ 'head-round': 0.6, 'cheek-bones-incr': 0.5, 'nose-scale-horiz-incr': 0.3 }) },
    tall: 1.55, skin: 'middleage_asian_female', brows: 'eyebrow010', helmet: true,
    wear: [{ from: 'dress01_cc0/clothes/wdg_mycenaean_tunic', slot: 'top', triangles: 800, out: 0.004 }, { from: 'pants01_cc0/clothes/toigo_harem_pants', slot: 'legs', triangles: 600, where: (_x, y) => 0.64 - y, plain: true }, { from: 'shoes01_cc0/clothes/toigo_mj_cloth_shoes', slot: 'shoes', triangles: 200 }, hair('hair01_cc0/hair/rehmanpolanski_hair_bun_brown', 600)],
    made: ['dupatta'],
  },
  {
    name: 'sari',
    shape: { gender: 'female', age: { young: 0.75, old: 0.25 }, race: mix(0.45, 0.17), muscle: -0.1, weight: 0.25, detail: face({ 'head-oval': 0.3, 'nose-scale-horiz-incr': 0.15, 'mouth-lowerlip-volume-incr': 0.2, 'eye-scale-incr': 0.15 }) },
    tall: 1.57, skin: 'middleage_asian_female', brows: 'eyebrow010', helmet: true,
    wear: [{ from: 'shirts01_cc0/clothes/toigo_basic_tucked_t-shirt', slot: 'shirt', triangles: 500, out: 0.002 }, { from: 'shoes01_cc0/clothes/toigo_mj_cloth_shoes', slot: 'shoes', triangles: 160 }, hair('hair01_cc0/hair/rehmanpolanski_hair_bun_brown', 600)],
    made: ['sari'],
  },
  {
    name: 'elder sari',
    shape: { gender: 'female', age: { young: 0.1, old: 0.9 }, race: mix(0.8, 0.1), muscle: -0.3, weight: 0.1, detail: face({ 'head-round': 0.3, 'cheek-volume-decr': 0.3, 'cheek-bones-incr': 0.4 }) },
    tall: 1.5, skin: 'old_asian_female', brows: 'eyebrow010', grey: true,
    wear: [{ from: 'shirts01_cc0/clothes/toigo_basic_tucked_t-shirt', slot: 'shirt', triangles: 300, out: 0.002 }, { from: 'shoes01_cc0/clothes/toigo_mj_cloth_shoes', slot: 'shoes', triangles: 160 }, hair('hair01_cc0/hair/rehmanpolanski_hair_bun_brown', 600)],
    made: ['sari'],
  },
  {
    name: 'jeans',
    shape: { gender: 'female', age: { young: 1 }, race: mix(0.7, 0.08), muscle: 0, weight: -0.25, detail: face({ 'head-oval': 0.4, 'nose-point-up': 0.15, 'cheek-volume-incr': 0.2 }) },
    tall: 1.61, skin: 'young_asian_female', brows: 'eyebrow010', helmet: true,
    wear: [{ from: `${SYS}female_elegantsuit01`, slot: 'top', triangles: 800, where: (_x, y) => y - 0.86, out: 0.006 }, { from: `${SYS}female_casualsuit01`, slot: 'legs', triangles: 650, where: (_x, y) => 0.95 - y }, shoes('shoes05'), hair('system/hair/ponytail01', 900)],
    made: ['satchel'],
  },
  {
    name: 'schoolgirl',
    shape: { gender: 'female', age: { child: 0.8, young: 0.2 }, race: mix(0.6, 0.12), muscle: -0.1, weight: -0.2, detail: face({ 'head-oval': 0.3, 'eye-scale-incr': 0.15 }) },
    tall: 1.42, skin: 'young_asian_female', brows: 'eyebrow010',
    wear: [{ from: 'shirts01_cc0/clothes/toigo_fisherman_sweater', slot: 'top', triangles: 700 }, shoes('shoes04'), { from: `${SYS}female_sportsuit01`, slot: 'keep', triangles: 400, where: (_x, y) => 0.62 - y, plain: true }, hair('hair01_cc0/hair/elvs_double_mh_braid', 1500)],
    made: ['skirt', 'satchel'],
  },
  {
    name: 'trekker woman',
    shape: { gender: 'female', age: { young: 1 }, race: { caucasian: 1 }, muscle: 0.2, weight: -0.1, detail: { 'head/head-oval': 0.4 } },
    tall: 1.7, skin: 'young_caucasian_female', brows: 'eyebrow010', helmet: true,
    wear: [{ from: 'shirts01_cc0/clothes/toigo_fisherman_sweater', slot: 'top', triangles: 700 }, { from: 'shoes01_cc0/clothes/toigo_ankle_boots_female', slot: 'shoes', triangles: 280 }, { from: `${SYS}female_sportsuit01`, slot: 'legs', triangles: 450, where: (_x, y) => 0.98 - y }, hair('system/hair/ponytail01', 900)],
    made: ['trek pack'],
  },
  // Dress of the hills' and valley's own peoples, from the photos and sources in docs/specs/shared-world.md.
  {
    name: 'gurung woman', // velvet cholo, checked gunyu, patuki, tikis and ghalek
    shape: { gender: 'female', age: { young: 0.9, old: 0.1 }, race: mix(0.78, 0.1), muscle: -0.1, weight: 0.1, detail: face({ 'head-oval': 0.3, 'cheek-bones-incr': 0.3, 'nose-scale-horiz-incr': 0.2 }) },
    tall: 1.56, skin: 'young_asian_female', brows: 'eyebrow010', helmet: true,
    wear: [{ from: 'shoes01_cc0/clothes/toigo_mj_cloth_shoes', slot: 'shoes', triangles: 160 }, hair('hair01_cc0/hair/rehmanpolanski_hair_bun_brown', 600)],
    made: ['cholo', 'lungi', 'tikis', 'patuka', 'ghalek', 'jewels'],
  },
  {
    name: 'gurung man', // bhoto, kachhad and bhangra
    shape: { gender: 'male', age: { young: 0.6, old: 0.4 }, race: mix(0.75, 0.12), muscle: 0.25, weight: -0.05, detail: face({ 'head-square': 0.3, 'cheek-bones-incr': 0.4, 'nose-scale-horiz-incr': 0.25, 'nose-hump-incr': 0.15 }) },
    tall: 1.65, skin: 'middleage_asian_male', brows: 'eyebrow001', helmet: true,
    wear: [shoes('shoes04'), hair('system/hair/short02', 600)],
    made: ['bhoto', 'kachhad', 'istakot', 'patuka', 'bhangra', 'topi'],
  },
  {
    name: 'magar woman', // dark cholo and lungi, yellow patuka, striped ghalek, a white pachhyauri on the shoulder
    shape: { gender: 'female', age: { young: 1 }, race: mix(0.66, 0.16), muscle: 0, weight: -0.05, detail: face({ 'head-round': 0.4, 'mouth-lowerlip-volume-incr': 0.3, 'nose-scale-horiz-incr': 0.3, 'eye-scale-incr': 0.1 }) },
    tall: 1.54, skin: 'young_asian_female', brows: 'eyebrow010', helmet: true,
    wear: [{ from: 'shoes01_cc0/clothes/toigo_mj_cloth_shoes', slot: 'shoes', triangles: 160 }, hair('system/hair/ponytail01', 900)],
    made: ['cholo', 'lungi', 'patuka', 'ghalek', 'pachhyauri', 'jewels'],
  },
  {
    name: 'magar man', // bhoto and kachhad in white, black istakot and black topi
    shape: { gender: 'male', age: { young: 0.95, old: 0.05 }, race: mix(0.8, 0.12), muscle: 0.2, weight: -0.1, detail: face({ 'head-oval': 0.2, 'nose-width1-incr': 0.2, 'mouth-scale-horiz-incr': 0.2, 'chin-width-incr': 0.2 }) },
    tall: 1.67, skin: 'young_asian_male', brows: 'eyebrow012', helmet: true,
    wear: [shoes('shoes04'), hair('system/hair/short01', 600)],
    made: ['bhoto', 'kachhad', 'istakot', 'patuka', 'pachhyauri', 'black topi'],
  },
  {
    name: 'newar woman', // haku patasi, white patuka, the ga across the chest
    shape: { gender: 'female', age: { young: 0.55, old: 0.45 }, race: mix(0.55, 0.12), muscle: -0.1, weight: 0.25, detail: face({ 'head-oval': 0.3, 'nose-hump-incr': 0.2, 'cheek-volume-incr': 0.2 }) },
    tall: 1.54, skin: 'middleage_asian_female', brows: 'eyebrow010', helmet: true,
    wear: [{ from: 'shoes01_cc0/clothes/toigo_mj_cloth_shoes', slot: 'shoes', triangles: 160 }, hair('hair01_cc0/hair/rehmanpolanski_hair_bun_brown', 600)],
    made: ['haku blouse', 'haku patasi', 'patuka', 'gaa'],
  },
  {
    name: 'newar man', // tapalan and suruwal, patuka, black istakot and topi
    shape: { gender: 'male', age: { young: 0.45, old: 0.55 }, race: mix(0.62, 0.1), muscle: 0, weight: 0.25, detail: face({ 'head-rectangular': 0.2, 'nose-volume-incr': 0.2, 'nose-hump-incr': 0.25, 'eye-bag-incr': 0.2 }) },
    tall: 1.64, skin: 'middleage_asian_male', brows: 'eyebrow001', helmet: true, moustache: true,
    wear: [{ from: 'pants01_cc0/clothes/toigo_wool_pants', slot: 'legs', triangles: 420, where: (_x, y) => 0.62 - y }, shoes('shoes04'), hair('system/hair/short02', 600)],
    made: ['bhoto', 'labeda', 'istakot', 'patuka', 'black topi'],
  },
  {
    name: 'lungi', // every day in the bazaar and the villages: blouse, printed lungi, patuka and a shawl
    shape: { gender: 'female', age: { young: 0.3, old: 0.7 }, race: mix(0.72, 0.12), muscle: 0, weight: 0.3, detail: face({ 'head-square': 0.2, 'cheek-bones-incr': 0.5, 'nose-scale-horiz-incr': 0.3 }) },
    tall: 1.52, skin: 'old_asian_female', brows: 'eyebrow010', helmet: true,
    wear: [{ from: 'shoes01_cc0/clothes/toigo_mj_cloth_shoes', slot: 'shoes', triangles: 160 }, hair('hair01_cc0/hair/rehmanpolanski_hair_bun_brown', 600)],
    made: ['cholo', 'lungi', 'patuka', 'shawl'],
  },
  {
    name: 'tamang woman', // blue or black cholo, a gunyu in woven bands, yellow patuka and the round felt hat
    shape: { gender: 'female', age: { young: 0.7, old: 0.3 }, race: mix(0.82, 0.1), muscle: 0, weight: 0.05, detail: face({ 'head-oval': 0.2, 'cheek-bones-incr': 0.4, 'nose-scale-horiz-incr': 0.15, 'nose-point-up': 0.1 }) },
    tall: 1.55, skin: 'middleage_asian_female', brows: 'eyebrow010', helmet: true,
    wear: [{ from: 'shoes01_cc0/clothes/toigo_mj_cloth_shoes', slot: 'shoes', triangles: 160 }, hair('hair01_cc0/hair/rehmanpolanski_hair_bun_brown', 600)],
    made: ['cholo', 'banded gunyu', 'patuka', 'jewels', 'tagi'],
  },
  {
    name: 'tamang man', // a long shirt, waistcoat of undyed wool and the round felt hat
    shape: { gender: 'male', age: { young: 0.7, old: 0.3 }, race: mix(0.7, 0.1), muscle: 0.1, weight: 0.2, detail: face({ 'head-round': 0.4, 'nose-scale-horiz-incr': 0.2, 'mouth-scale-horiz-incr': 0.15, 'chin-width-incr': 0.3 }) },
    tall: 1.66, skin: 'young_asian_male', brows: 'eyebrow001', helmet: true,
    wear: [{ from: 'pants01_cc0/clothes/toigo_wool_pants', slot: 'legs', triangles: 420, where: (_x, y) => 0.62 - y }, shoes('shoes04'), hair('system/hair/short01', 600)],
    made: ['bhoto', 'labeda', 'wool istakot', 'tagi'],
  },
  {
    name: 'chuba woman', // Tibetan and Sherpa: blouse, sleeveless chuba, sash and the married woman's pangden
    shape: { gender: 'female', age: { young: 0.6, old: 0.4 }, race: mix(0.86, 0.06), muscle: 0, weight: 0.15, detail: face({ 'head-square': 0.15, 'cheek-bones-incr': 0.35, 'cheek-volume-incr': 0.2, 'nose-hump-incr': 0.1 }) },
    tall: 1.58, skin: 'middleage_asian_female', brows: 'eyebrow010', helmet: true,
    wear: [{ from: 'shoes01_cc0/clothes/toigo_mj_cloth_shoes', slot: 'shoes', triangles: 160 }, hair('hair01_cc0/hair/elvs_double_mh_braid', 1300)],
    made: ['cholo', 'chuba', 'patuka', 'pangden'],
  },
  {
    name: 'gunyu cholo', // piped cholo, a full flowered gunyu and patuka: Bahun, Chhetri and Dalit women's, and shared by many
    shape: { gender: 'female', age: { young: 1 }, race: mix(0.38, 0.16), muscle: -0.05, weight: 0, detail: face({ 'head-oval': 0.5, 'nose-hump-incr': 0.2, 'eye-scale-incr': 0.2, 'mouth-lowerlip-volume-incr': 0.15 }) },
    tall: 1.57, skin: 'young_asian_female', brows: 'eyebrow010', helmet: true,
    wear: [{ from: 'shoes01_cc0/clothes/toigo_mj_cloth_shoes', slot: 'shoes', triangles: 160 }, hair('system/hair/braid01', 900)],
    made: ['cholo', 'floral', 'patuka', 'jewels'],
  },
  {
    name: 'tharu woman', // patchwork blouse, banded skirt and a shawl
    shape: { gender: 'female', age: { young: 0.75, old: 0.25 }, race: mix(0.6, 0.22), muscle: 0.1, weight: -0.1, detail: face({ 'head-oval': 0.3, 'cheek-bones-incr': 0.2, 'nose-scale-horiz-incr': 0.2, 'mouth-lowerlip-volume-incr': 0.2 }) },
    tall: 1.55, skin: 'middleage_asian_female', brows: 'eyebrow010', helmet: true,
    wear: [{ from: 'shoes01_cc0/clothes/toigo_mj_cloth_shoes', slot: 'shoes', triangles: 160 }, hair('hair01_cc0/hair/rehmanpolanski_hair_bun_brown', 600)],
    made: ['patchwork', 'tharu skirt', 'patuka', 'shawl'],
  },
  {
    name: 'dhoti', // Tharu and Madhesi men: shirt, white dhoti and a gamcha
    shape: { gender: 'male', age: { young: 0.5, old: 0.5 }, race: mix(0.42, 0.22), muscle: 0.05, weight: -0.15, detail: face({ 'head-oval': 0.3, 'nose-scale-vert-incr': 0.15, 'cheek-volume-decr': 0.2 }) },
    tall: 1.67, skin: 'middleage_asian_male', brows: 'eyebrow001', helmet: true, moustache: true,
    wear: [{ from: 'shirts01_cc0/clothes/namuhekam_male_polo_shirt', slot: 'top', triangles: 850, out: 0.004 }, shoes('shoes04'), hair('system/hair/short02', 600)],
    made: ['dhoti', 'gamcha'],
  },
  {
    name: 'monk', // of the valley's monasteries: maroon robe, vest and shawl
    shape: { gender: 'male', age: { young: 0.8, old: 0.2 }, race: mix(0.76, 0.1), muscle: 0, weight: 0.15, detail: face({ 'head-round': 0.4, 'cheek-bones-incr': 0.2, 'nose-scale-horiz-incr': 0.2 }) },
    tall: 1.67, skin: 'young_asian_male', brows: 'eyebrow012',
    wear: [shoes('shoes04')],
    made: ['robe', 'zen'],
  },
];
// MakeHuman's face at rest frowns: brows a little up at the nose, the corners of the mouth up.
for (const p of CAST) p.shape.detail = { 'eyebrows/eyebrows-angle-up': 0.55, 'eyebrows/eyebrows-trans-up': 0.3, 'mouth/mouth-angles-up': 0.45, ...p.shape.detail };
// Its lips stand a millimetre apart, which shows close by.
for (const p of CAST) if (p.close) Object.assign(p.shape.detail!, { 'mouth/mouth-lowerlip-middle-up': 0.35, 'mouth/mouth-lowerlip-ext-up': 0.2 });
