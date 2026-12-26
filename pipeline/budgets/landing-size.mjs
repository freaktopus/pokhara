// Checks the landing page download budgets (spec R20): node pipeline/budgets/landing-size.mjs
//   first view: the page, the code it runs at once, its display face and the film's first picture, gzipped (the film itself streams)
//   the map:    everything the map of Nepal adds when someone asks for it (its code, terrain and coarsest satellite tiles)
//   each city:  the sharper imagery, terrain and OpenStreetMap detail fetched when the camera flies in
// The game chunk and engine are left out of the first view: they arrive behind the opening (R19).
//   a place:    the shapes, surfaces and light of a game found in the city, fetched when the player walks up to it
//   the game:   the game chunk, the Rust engine's WASM (decision 0016) and each city's game data, against "download before first playable"
import { readdirSync, readFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import { gzipSync } from 'node:zlib';

const FIRST_VIEW = 1024 * 1024; // spec R20
const MAP = 2 * 1024 * 1024;
const PER_CITY = 1024 * 1024;
const SONG_MAX = 1536 * 1024;
const PLACE = 5 * 1024 * 1024;
const GAME = 20 * 1024 * 1024; // README: download before first playable
const dist = new URL('../../dist/', import.meta.url).pathname;
const manifest = JSON.parse(readFileSync(join(dist, 'landing/terrain.json'), 'utf8'));
const gz = (path) => gzipSync(readFileSync(join(dist, path))).length;
const kb = (n) => `${(n / 1024).toFixed(1).padStart(8)} kB`;

const files = readdirSync(dist, { recursive: true, withFileTypes: true })
  .filter((f) => f.isFile())
  .map((f) => relative(dist, join(f.parentPath, f.name)));
// No audio before a gesture. Charge the entire library, including landing cues and on-demand speech, to each game,
// the people (their meshes and atlas) and the surfaces' textures, fetched with the engine.
const SONG = 'audio/pokhara-song.m4a'; // the first page's own, never the ride's
const gameplay = (path) => path !== SONG && /^(engine|audio|voices|people|textures)\//.test(path) || /(^|\/)game-[\w-]+\.(js|css)$/.test(path);
const game = files.filter(gameplay);
const code = files.filter((path) => !path.startsWith('landing/') && !path.startsWith('games/') && path !== SONG && !gameplay(path))
  // Fonts: browsers fetch only the WOFF2 subsets their text needs; the page's text is Latin (Nepali uses system fonts).
  .filter((path) => !/\.woff$/.test(path) && !/-(latin-ext|vietnamese)-[\w-]+\.woff2$/.test(path));
const country = manifest.country;
// What the page runs at once: its entry and everything that entry imports statically. The rest of the code is the map's.
const eager = new Set(['index.html', ...readFileSync(join(dist, 'index.html'), 'utf8').matchAll(/(?:src|href)="\.\/([^"]+)"/g)].map((m) => (typeof m === 'string' ? m : m[1])));
for (const file of eager) {
  if (!file.endsWith('.js')) continue;
  for (const [, name] of readFileSync(join(dist, file), 'utf8').matchAll(/(?:from|import)\s*["']\.\/([\w.-]+\.js)["']/g)) eager.add(`assets/${name}`);
}
const face = code.filter((path) => /yatra-one/.test(path));
const firstView = [...new Set([...eager, ...face, 'landing/film-dawn.webp', 'brand/pokhara-logo.svg'])];
// The satellite tiles the map loads before the map shows: the coarse levels (see tiles.ts preload).
const index = JSON.parse(readFileSync(join(dist, 'landing/tiles.json'), 'utf8'));
const firstTiles = [0, 1, 2].flatMap((l) => index.levels[l].map((t) => `landing/tiles/${l}/${t}.webp`));
const map = [...code.filter((path) => !firstView.includes(path) && !/^brand\//.test(path)), 'landing/terrain.json', 'landing/tiles.json', ...firstTiles, ...[country.height, country.mask, country.features, manifest.context.height].map((f) => `landing/${f}`)];

let failed = false;
const check = (name, files, budget) => {
  const total = files.reduce((sum, f) => sum + gz(f), 0);
  console.log(`${name}`);
  for (const f of files) console.log(`${kb(gz(f))}  ${f}`);
  console.log(`${kb(total)}  total (budget ${kb(budget).trim()})\n`);
  if (total > budget) failed = true;
};
check('First view', firstView, FIRST_VIEW);
check('The song, after the first click', [SONG], SONG_MAX);
check('The map of Nepal', map, MAP);
// A city view adds its sharper terrain; its imagery tiles stream in like the rest.
for (const [id, c] of Object.entries(manifest.cities)) check(`City: ${id}`, [`landing/${c.height}`], PER_CITY);
check('The games in places', files.filter((path) => path.startsWith('games/')), PLACE);
if (!game.some((path) => path.endsWith('.wasm'))) {
  console.error('The engine is missing from dist/: run npm run engine:build before npm run build.');
  process.exit(1);
}
// Play also fetches the city's streets and, where it has one, its mountain grid (spec realistic-lakeside).
for (const [id, c] of Object.entries(manifest.cities)) {
  const city = [`landing/${id}-osm.json`, ...(id === 'pokhara' ? ['landing/pokhara-cover.webp'] : []), ...(c.skyline ? [`landing/${c.skyline.height}`] : [])];
  check(`The game in ${id} (engine, its chunk, audio, voices, streets, ground cover and mountains)`, [...game, ...city], GAME);
}
if (failed) {
  console.error('Over budget.');
  process.exit(1);
}
