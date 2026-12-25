// The insides of the game's shops (docs/decisions/0021): run with
//   node pipeline/textures/build-shops.ts [picture.png shop ...]     (named: only a look at those shops)
// Renders the rooms of shop-scenes.js and writes public/textures/shops.webp, one row a shop in the engine's order
// (engine/game/src/textures.rs, `Shop`): back wall, side wall, the goods at the opening, and their cover in grey.
import { mkdirSync, readFileSync } from 'node:fs';
import sharp, { type OverlayOptions } from 'sharp';
import { studio } from './render.ts';
import { model } from './polyhaven.ts';

/** The parts of a row: width in pixels, and what they span in metres (the street shader's room is as wide and deep). */
const PARTS: [number, number][] = [[384, 2.8], [256, 2.6], [384, 2.8]];
const ROW = 256;
const OUT = new URL('../../public/textures/', import.meta.url).pathname;

const code = readFileSync(new URL('./shop-scenes.js', import.meta.url), 'utf8');
for (const id of new Set([...code.matchAll(/(?:stand|crate)\(\w+, '(\w+)'|, '([a-z]\w+_\d\d)'|\['([a-z_]+)', 0\./g)].flatMap((m) => m.slice(1).filter(Boolean)))) await model(id);
const s = await studio();
type Page = { shops: string[]; shop(name: string, part: number, metres: number, w: number, h: number): Promise<string[]> };
await s.page.addScriptTag({ type: 'module', content: code });
await s.page.waitForFunction(() => (window as unknown as Page).shops);
const [look, ...wanted] = process.argv.slice(2);
const names = look ? wanted : await s.page.evaluate(() => (window as unknown as Page).shops);
const width = PARTS.reduce((sum, [w]) => sum + w, 0) + PARTS[2][0];
const layers: OverlayOptions[] = [];
for (const [row, name] of names.entries()) {
  let left = 0;
  for (const [part, [w, metres]] of PARTS.entries()) {
    const shots = await s.page.evaluate((a) => (window as unknown as Page).shop(...a), [name, part, metres, w, ROW] as [string, number, number, number, number]);
    for (const [k, url] of shots.entries()) {
      if (k && part < 2) continue; // walls have no clear part
      const input = await sharp(Buffer.from(url.slice(url.indexOf(',') + 1), 'base64')).removeAlpha().resize(w, ROW, { kernel: 'lanczos3', fit: 'fill' }).png().toBuffer();
      layers.push({ input, left: left + k * w, top: row * ROW });
    }
    left += w;
  }
  console.log(name);
}
await s.close();
mkdirSync(OUT, { recursive: true });
const sheet = sharp({ create: { width, height: ROW * names.length, channels: 3, background: '#000' } }).composite(layers);
const f = await (look ? sheet.png().toFile(look) : sheet.webp({ quality: 78, smartSubsample: true, effort: 6 }).toFile(`${OUT}shops.webp`));
console.log(`${look ?? 'shops.webp'} ${(f.size / 1024).toFixed(0)} kB`);
