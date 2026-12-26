import '@fontsource/barlow-condensed/700.css';
import '@fontsource/barlow-condensed/800.css';
import './game.css';
import './map.css';
import { ASSETS, readPixels, withRetries, type RegionAsset, type TerrainManifest } from '../ui/landing/files';
import { project } from '../ui/landing/projection';
import { boatPlaces, paintBoatNames } from './boats';
import { PROVINCES } from '../ui/landing/data';
import { fetchFont } from '../ui/landing/fonts';
import airportData from '../../content/airports.json';
import courseData from '../../content/courses.json';
import gameData from '../../content/games.json';
import passportData from '../../content/passport.json';
import soundscape from '../../content/soundscape.json';
import LANDMARKS from '../../content/landmarks.json';
import { createJumper, createMapPanel, findJump, loadAreas, mapAreas, type Jump, type MapPanel } from './areas';
import { engineCode, follow, gameFiles, load } from './load';
import { GLIDER, LAUNCH_SPOT, createGlide, glidePlaces, type Glide, type GlideEngine } from './paraglide';
import { createTeacher, typing, type Hint } from './keys';
import { createMenu, keycap, type Menu } from './menu';
import { createMap, type CityMap, type Friend, type MapData } from './map';
import { mapPlaces } from './places';
import { paintSigns } from './signs';
import { createGarage } from './garage';
import { createWardrobe, type Wardrobe } from './wardrobe';
import { createGames, type Games } from './games/host';
import { startPassport } from './book';
import { createGaze } from './gaze';
import { createPicture, quality } from './quality';
import { createSlowNote } from './quality-ui';
import { createSky, type SkyControl, type SkyEngine } from './sky';
import { createSocial, sharedNet, type Social } from './social';
import { unpackBuildings } from './streets';
import { createGameSound, type Place } from './sound';
import { createRadio } from './radio';
import { createTouch, type Touch } from './touch';
import { createHost } from './host';
import { createVoices } from './voices';
import { warmShaders } from './warm';

export { chooseWorld, rejoin } from './social'; // the page offers the worlds; Play itself never asks
export { chooseStart } from './areas'; // from the map: where to start

// The game entry point. The landing page loads this chunk only after a city is chosen (spec R19). The game itself
// is a Rust engine compiled to WebAssembly (decision 0016); this file downloads it, gives it a canvas and the
// city's ground, and draws the small HTML layer on top (speed, controls, the way back).

type Lang = 'en' | 'ne';

export interface CityStart {
  /** Built behind the page: silent, and out of reach, until `begin`. */
  behind?: boolean;
  id: string;
  name: Readonly<Record<Lang, string>>;
  lang: Lang;
  /** Where the ride starts, [longitude, latitude], facing north; unless `start` names an area or spot (areas.ts). */
  at: [number, number];
  start?: string;
}

/** Of `take_events()`: the player's car is now another, which sounds like the page's car `a`; the camera is under the lake (`a` 1) or out of it. */
const CAR_TAKEN = 33, UNDER = 34;

/** The engine's exports (engine/game/src/lib.rs), as wasm-bindgen writes them. */
interface Engine extends GlideEngine, SkyEngine {
  look(view: Float32Array): void;
  load_glide(data: Float32Array): void;
  default: (from?: { module_or_path: Response }) => Promise<unknown>;
  boot(canvas: string): void;
  load_city(metres: Float32Array, columns: number, rows: number, sizeX: number, sizeZ: number, x: number, z: number, heading: number): void;
  load_scene(buildings: Float32Array, roads: Float32Array, water: Float32Array, sky: Float32Array, columns: number, rows: number, sizeX: number, sizeZ: number, x: number, z: number, detail: number): void;
  load_cover(rgba: Uint8Array, width: number, height: number): void;
  load_signs(rgba: Uint8Array, width: number, height: number): void;
  load_boats(stands: Float32Array, names: Uint8Array, width: number, height: number): void;
  load_airports(airports: Float32Array, course: Float32Array, sights: Float32Array): void;
  set_quality(level: number): void;
  load_landmarks(ids: string, data: Float32Array): void;
  load_picture(name: string, rgba: Uint8Array, width: number, height: number): void;
  load_people(data: Uint8Array, atlas: Uint8Array, width: number, height: number, relief: Uint8Array, faces: Uint8Array): void;
  pause(): void;
  resume(): void;
  set_calm(on: boolean): void;
  /** The camera on its way in from the page: 1 high over the lake, 0 behind the player. */
  set_approach(left: number): void;
  state(): Float32Array;
  set_others(records: Float32Array): void;
  set_rides(records: Float32Array): void;
  others_on_screen(): Float32Array;
  set_emote(id: number): void;
  take_events(): Float32Array;
  look_round(left: number, up: number): void;
  sounds_near?(): Float32Array; // an older engine has none
  choose_flight(kind: number): void;
  choose_ride(bike: number, car: number): void;
  wear(outfit: number, face: number, skin: number, hair: number, colour: number): void;
  set_looks(records: Float32Array): void;
  player_on_screen(): Float32Array;
  respawn(x: number, z: number, heading: number, vehicle: number): void;
}

interface Grid {
  metres: Float32Array;
  columns: number;
  rows: number;
  origin: [number, number]; // the grid's north-west corner in map km
  size: [number, number]; // metres
}

/** Everything the engine builds a city from, fetched while the landing camera flies in. */
interface Ground extends Grid {
  skyline: Grid | null;
  cover: ImageData | null;
  /** Photographed surfaces and leaves (pipeline/textures), RGBA ready for the engine; none on a CPU renderer. */
  pictures: Picture[];
  /** OpenStreetMap layers from pipeline/landing-map/build-cities.ts, in metres around `centre`. */
  osm: { centre: [number, number]; buildings: number[][]; roads: number[][]; water: number[][] };
}

export const TEXT: Record<Lang, Record<'back' | 'speed' | 'noWebgl' | 'noMemory' | 'stopped' | 'again' | 'roadmap' | 'credit' | 'map' | 'mapKeys' | 'mapShut' | 'zoomIn' | 'zoomOut' | 'home' | 'lake' | 'north' | 'metres' | 'km', string>> = {
  en: {
    back: 'Back to map',
    speed: 'km/h',
    noWebgl: 'This browser can’t run the game: it needs WebGL 2. Try a recent Chrome, Edge, Firefox or Safari.',
    noMemory: 'This device couldn’t start the game: it ran out of memory. Close other tabs and choose Low graphics, or try a computer.',
    stopped: 'The graphics stopped. This can happen when the device sleeps or runs low on memory.',
    again: 'Start again',
    roadmap: 'Follow the progress on the roadmap',
    credit: '© OpenStreetMap contributors',
    map: 'City map',
    mapKeys: 'Arrow keys move, plus and minus zoom, Enter picks what is in the middle.',
    mapShut: 'Close',
    zoomIn: 'Zoom in',
    zoomOut: 'Zoom out',
    home: 'Where am I?',
    lake: 'Phewa',
    north: 'N',
    metres: 'm',
    km: 'km',
  },
  ne: {
    back: 'नक्सामा फर्कनुहोस्',
    speed: 'कि.मि./घण्टा',
    noWebgl: 'यो ब्राउजरमा खेल चल्दैन: WebGL 2 चाहिन्छ। नयाँ Chrome, Edge, Firefox वा Safari प्रयोग गर्नुहोस्।',
    noMemory: 'यो यन्त्रमा खेल सुरु हुन सकेन: मेमोरी पुगेन। अरू ट्याब बन्द गरेर न्यून ग्राफिक्स छान्नुहोस्, वा कम्प्युटरमा प्रयास गर्नुहोस्।',
    stopped: 'ग्राफिक्स रोकियो। यन्त्र निदाउँदा वा मेमोरी कम हुँदा यस्तो हुन सक्छ।',
    again: 'फेरि सुरु गर्नुहोस्',
    roadmap: 'प्रगति रोडम्यापमा हेर्नुहोस्',
    credit: '© OpenStreetMap योगदानकर्ता',
    map: 'सहरको नक्सा',
    mapKeys: 'तीरले सार्छ, + र − ले जुम गर्छ, Enter ले बीचको ठाउँ छान्छ।',
    mapShut: 'बन्द',
    zoomIn: 'नजिक',
    zoomOut: 'टाढा',
    home: 'म कहाँ छु?',
    lake: 'फेवा',
    north: 'उ',
    metres: 'मि.',
    km: 'कि.मि.',
  },
};

let engine: Promise<Engine> | null = null;
const grounds = new Map<string, Promise<Ground>>();

function loadEngine(): Promise<Engine> {
  engine ??= (async () => {
    const wasm = engineCode();
    // Resolved against the page: a bare relative import would resolve against this chunk's own folder.
    const url = new URL(`${import.meta.env.BASE_URL}engine/saptara.js`, document.baseURI).href;
    // Asked of the server even if the browser has it (the import then finds this one): from before an update, it wouldn't fit the engine.
    await fetchOk(url, { cache: 'no-cache' });
    const people = loadPeople();
    const m = (await import(/* @vite-ignore */ url)) as Engine;
    await m.default(wasm && { module_or_path: wasm });
    const p = await people;
    if (p) m.load_people(...p);
    return m;
  })().catch((err) => {
    engine = null; // let a retry download it again
    throw err;
  });
  return engine;
}

/** The people (pipeline/people/build-people.ts), for the engine before it starts; without them it still runs. */
async function loadPeople(): Promise<Parameters<Engine['load_people']> | null> {
  try {
    const [data, atlas, relief, faces] = await Promise.all([
      load('people/people.bin').then((b) => new Response(b.stream().pipeThrough(new DecompressionStream('gzip'))).arrayBuffer()),
      load('people/people.webp').then(readPixels),
      load('people/relief.webp').then(readPixels),
      load('people/faces.webp').then(readPixels),
    ]);
    return [new Uint8Array(data), new Uint8Array(atlas.data.buffer), atlas.width, atlas.height, new Uint8Array(relief.data.buffer), new Uint8Array(faces.data.buffer)];
  } catch (err) {
    console.warn('people:', err);
    return null;
  }
}

async function fetchOk(url: string, how?: RequestInit): Promise<Blob> {
  return withRetries(async () => {
    const res = await fetch(url, how);
    if (!res.ok) throw new Error(`${url}: HTTP ${res.status}`);
    return res.blob();
  });
}

interface Picture {
  name: string;
  rgba: Uint8Array;
  width: number;
  height: number;
}

/**
 * The street surfaces, their relief and the leaves (engine/game/src/textures.rs `load_picture`). Relief and leaves
 * ship as grey planes side by side, which WebP keeps sharp; here they become the engine's RGBA.
 */
async function loadPictures(): Promise<Picture[]> {
  const read = (file: string) => load(`textures/${file}`).then(readPixels);
  const [surfaces, relief, foliage, rooms, peaks] = await Promise.all(['surfaces.webp', 'relief.webp', 'foliage.webp', 'shops.webp', 'range.webp'].map(read));
  // The snow range: three grey planes, one under another.
  const third = peaks.height / 3, range = new Uint8Array(peaks.width * third * 4).fill(255);
  for (let i = 0; i < peaks.width * third; i++) for (let k = 0; k < 3; k++) range[i * 4 + k] = peaks.data[(k * peaks.width * third + i) * 4];
  // Planes of `src` side by side, `planes` wide, into one RGBA image: plane k into channel k, the rest from `fill`.
  const weave = (src: ImageData, planes: number, fill: (out: Uint8Array, i: number) => void) => {
    const w = src.width / planes;
    const out = new Uint8Array(w * src.height * 4);
    for (let y = 0; y < src.height; y++)
      for (let x = 0; x < w; x++) {
        const i = (y * w + x) * 4;
        fill(out, i);
        for (let k = 0; k < planes; k++) out[i + (planes === 3 ? k : 3)] = src.data[(y * src.width + k * w + x) * 4];
      }
    return { rgba: out, width: w, height: src.height };
  };
  const leaves = weave(foliage, 2, () => {});
  // The leaves' colour is the left plane; the right one became alpha above.
  for (let y = 0; y < foliage.height; y++)
    for (let x = 0; x < leaves.width; x++) for (let c = 0; c < 3; c++) leaves.rgba[(y * leaves.width + x) * 4 + c] = foliage.data[(y * foliage.width + x) * 4 + c];
  // Shops: the walls and the goods at the opening, then the goods' cover as the last plane.
  const [w, goods] = [(rooms.width * 8) / 11, (rooms.width * 5) / 11];
  const shops = new Uint8Array(w * rooms.height * 4);
  for (let y = 0; y < rooms.height; y++) {
    shops.set(rooms.data.subarray(y * rooms.width * 4, (y * rooms.width + w) * 4), y * w * 4);
    for (let x = goods; x < w; x++) shops[(y * w + x) * 4 + 3] = rooms.data[(y * rooms.width + x + w - goods) * 4];
  }
  return [
    { name: 'shops', rgba: shops, width: w, height: rooms.height },
    { name: 'surfaces', rgba: new Uint8Array(surfaces.data.buffer, surfaces.data.byteOffset, surfaces.data.byteLength), width: surfaces.width, height: surfaces.height },
    { name: 'relief', ...weave(relief, 3, (out, i) => (out[i + 3] = 255)) },
    { name: 'foliage', ...leaves },
    { name: 'range', rgba: range, width: peaks.width, height: third },
  ];
}

/** An elevation PNG (R * 256 + G metres) and where it lies. */
async function loadGrid(region: RegionAsset): Promise<Grid> {
  const pixels = await readPixels(await load(`landing/${region.height}`));
  const metres = new Float32Array(pixels.width * pixels.height);
  for (let k = 0; k < metres.length; k++) metres[k] = pixels.data[k * 4] * 256 + pixels.data[k * 4 + 1];
  const [x0, z0] = project(region.lon[0], region.lat[1]);
  const [x1, z1] = project(region.lon[1], region.lat[0]);
  return { metres, columns: pixels.width, rows: pixels.height, origin: [x0, z0], size: [(x1 - x0) * 1000, (z1 - z0) * 1000] };
}

function loadGround(id: string): Promise<Ground> {
  let g = grounds.get(id);
  if (!g) {
    g = (async () => {
      const manifest = JSON.parse(await (await fetchOk(`${ASSETS}terrain.json`)).text()) as TerrainManifest;
      const region = manifest.cities[id];
      if (!region) throw new Error(`No terrain for ${id}`);
      const [ground, skyline, cover, osm, pictures] = await Promise.all([
        loadGrid(region),
        region.skyline ? loadGrid(region.skyline) : null,
        id === 'pokhara' && !softwareGl() ? load('landing/pokhara-cover.webp').then(readPixels).catch(() => null) : null,
        load(`landing/${id}-osm.json`)
          .then((b) => b.text())
          .then((text) => JSON.parse(text) as Ground['osm'])
          .then((osm) => ({ ...osm, buildings: unpackBuildings(osm.buildings) })),
        softwareGl() ? [] : loadPictures().catch(() => []),
      ]);
      return { ...ground, skyline, cover, osm, pictures };
    })();
    g.catch(() => grounds.delete(id));
    grounds.set(id, g);
  }
  return g;
}

/**
 * Before `startCity`: the ride's first frame is seen from high over the lake (`on`), or from behind the player.
 * False when there is nothing to fly in to: `startCity` then explains why the game can't run here.
 */
export async function hover(on: boolean): Promise<boolean> {
  const m = hasWebgl2() ? await loadEngine().catch(() => null) : null;
  m?.set_approach(on ? 1 : 0);
  return on && !!m;
}

/** Whether there is something to see: the city and the streets round the player are up (or the game can't run here). */
export function standing(): boolean {
  const st = window.__saptaraGame?.state();
  return !st || (st[1] !== 0 && st[6] === 0);
}

/** Brings the camera down from there to the player, in one move; quickly for someone already at the controls. */
export async function land(): Promise<void> {
  const m = await loadEngine();
  let quick = 1, left = 1;
  const hurry = () => void (quick = 3);
  window.addEventListener('keydown', hurry);
  window.addEventListener('pointerdown', hurry);
  await new Promise<void>((done) => {
    let last = performance.now();
    const step = (now: number) => {
      left = Math.max(0, left - (Math.min(100, Math.max(0, now - last)) / 4200) * quick);
      last = now;
      m.set_approach(left * left * (3 - 2 * left));
      if (left > 0) requestAnimationFrame(step);
      else done();
    };
    requestAnimationFrame(step);
  });
  window.removeEventListener('keydown', hurry);
  window.removeEventListener('pointerdown', hurry);
}

/** Fetches the engine and a city's ground, from when the landing page's camera sets off (spec R16); `progress` hears how much (0..1) has arrived. */
export async function preloadCity(id: string, progress?: (share: number) => void): Promise<void> {
  if (!hasWebgl2()) return; // nothing to fetch: startCity explains why the game can't run
  if (progress) follow(gameFiles(id), progress);
  const files = Promise.all([loadEngine(), loadGround(id)]);
  await files.catch((err) => {
    if (!cannotRun(err)) throw err; // startCity tries once more and says what to do
  });
}

/** Has the graphics chip make the ride's shaders. Whatever is on screen stutters meanwhile, so not while something moves. */
export const warm = (): Promise<void> => (softwareGl() ? Promise.resolve() : warmShaders(`${import.meta.env.BASE_URL}engine/shaders.json`));

/** What draws WebGL 2 here: a GPU, the CPU (SwiftShader, llvmpipe: no GPU, or one the browser has blocked), or nothing. Asked once. */
let gl: 'gpu' | 'software' | 'none' | undefined;
const softwareGl = () => (gl ??= probeGl()) === 'software';
const hasWebgl2 = () => (gl ??= probeGl()) !== 'none';
function probeGl(): 'gpu' | 'software' | 'none' {
  try {
    const c = document.createElement('canvas').getContext('webgl2');
    if (!c) return 'none';
    // Firefox names the GPU in RENDERER itself and warns about the extension.
    const info = c.getExtension('WEBGL_debug_renderer_info');
    const name = String(c.getParameter(info ? info.UNMASKED_RENDERER_WEBGL : c.RENDERER));
    c.getExtension('WEBGL_lose_context')?.loseContext(); // don't hold a second context for the whole visit
    return /swiftshader|llvmpipe|softpipe|software/i.test(name) ? 'software' : 'gpu';
  } catch {
    return 'none';
  }
}

/** Whether an error means this device can't hold or run the engine, rather than a download that failed. */
const cannotRun = (err: unknown) => err instanceof RangeError || err instanceof WebAssembly.CompileError || err instanceof WebAssembly.LinkError || err instanceof WebAssembly.RuntimeError;

// The game's screen lives for the whole visit: the engine owns its canvas once booted and can't start twice.
let screen: HTMLElement | null = null;
let hud = 0;
let onKey: ((e: KeyboardEvent) => void) | null = null; // the current city's keys (the map), set by startCity
let gameSound: ReturnType<typeof createGameSound> | null = null; // one audio graph for the whole visit
let glide: Glide | null = null; // paragliding's panel and instrument (paraglide.ts)
let social: Social | null = null; // the shared world over the ride (social.ts)
let games: Games | null = null; // the games found in places (games/host.ts)
let passport: ReturnType<typeof startPassport> | null = null; // the book of stamps (book.ts)
let wardrobe: Wardrobe | null = null; // what the player wears (wardrobe.ts)
let radio: ReturnType<typeof createRadio> | null = null; // the car radio (radio.ts)
let voices: ReturnType<typeof createVoices> | null = null; // shopkeepers and passers-by (voices.ts)
let greeter: ReturnType<typeof createHost> | null = null; // who welcomes the player (host.ts)
let sky: SkyControl | null = null; // the hour and the weather (sky.ts)
let panel: MapPanel | null = null; // the full map's areas (areas.ts), one per visit
let picture: ReturnType<typeof createPicture> | null = null; // the engine's canvas on screen (quality.ts)
let say = (_lang: Lang) => {}; // the words of the graphics setting and the slow note
let broken: (() => void) | null = null; // the engine stopped for good: says so, once
let menu: Menu | null = null; // the gear and its sheet (menu.ts)
let touch: Touch | null = null; // the controls on a touch screen (touch.ts)
let offFriends: (() => void) | null = null; // where the others are, for the map
let onMap: CityMap | null = null; // the map of the ride on screen
let onResize = () => {}; // a phone turned with the full map open

/** Hands the screen to the city. Resolves once the ride is on screen. */
let hold: ((on: boolean) => void) | null = null; // the ride under way, standing still or going on
/** The city built behind the page, silent and still, until `begin`. */
export function standBy(): void {
  hold?.(true);
}
/** From `standBy` into the ride, at once. */
export function begin(): void {
  screen!.inert = false;
  hold?.(false);
}

export async function startCity(city: CityStart, host: HTMLElement, onExit: () => void): Promise<void> {
  const text = TEXT[city.lang];
  if (!hasWebgl2()) {
    showUnsupported(city, host, text.noWebgl, 'noWebgl', { label: text.back, act: onExit });
    return;
  }
  let loaded: [Engine, Ground];
  try {
    void fetchFont(); // names and numerals, on the HUD and drawn on the map
    loaded = await Promise.all([loadEngine(), loadGround(city.id)]);
  } catch (err) {
    if (!cannotRun(err)) throw err;
    showUnsupported(city, host, text.noMemory, 'noMemory', { label: text.back, act: onExit });
    return;
  }
  enter(...loaded, city, host, onExit);
}

/** Puts the ride's screen up in the city's language; `again` when only the language changed, and the ride goes on. */
function enter(m: Engine, ground: Ground, city: CityStart, host: HTMLElement, onExit: () => void, again = false): void {
  const text = TEXT[city.lang];
  cancelAnimationFrame(hud);
  const fresh = !screen;
  if (!screen) {
    screen = document.createElement('section');
    screen.className = 'game';
    screen.innerHTML = `
      <div class="game-view"><canvas id="saptara-game" tabindex="0"></canvas></div>
      <div class="game-hud gloss" aria-live="off"><span class="game-speed">0</span> <span class="game-unit"></span></div>
      <p class="game-hint gloss" role="status" hidden></p>
      <p class="game-credit"></p>
      <canvas class="game-radar" aria-hidden="true"></canvas>
      <p class="game-radio gloss" aria-live="polite" hidden></p>
      <div class="game-map" role="dialog" aria-modal="true" hidden><div class="map-chart"><canvas role="application"></canvas></div></div>
      <div class="areas-fade" aria-hidden="true"></div>`;
    screen.addEventListener('keydown', (e) => onKey?.(e));
    window.addEventListener('resize', () => onResize());
    host.append(screen);
    // Whatever is pressed or switched on this screen answers under the finger; the driving pads and the games have their own.
    screen.addEventListener('click', (e) => {
      const on = (e.target as Element).closest('button, a[href], summary, [role="button"]');
      if (on && !on.closest('.touch, .pg-game')) gameSound?.cue('tap');
    });
    screen.addEventListener('change', () => gameSound?.cue('toggle'));
    const note = createSlowNote(() => menu?.open('settings'), () => screen!.querySelector<HTMLElement>('#saptara-game')!.focus());
    screen.querySelector('.game-credit')!.after(note.el);
    say = note.words;
    picture = createPicture(screen.querySelector('.game-view')!, note.slow);
    screen.dataset.quality = quality.level;
    quality.onChange(() => {
      screen!.dataset.quality = quality.level;
      m.set_quality(quality.engine);
    });
  }
  const s = screen;
  s.lang = city.lang;
  say(city.lang);
  // The engine can't pick up a lost graphics context, or carry on after it has run out of memory: a fresh page can.
  broken = () => {
    broken = null;
    leave();
    showUnsupported(city, host, text.stopped, 'stopped', { label: text.again, act: () => location.reload() });
  };
  s.setAttribute('aria-label', city.name[city.lang]);
  s.querySelector('.game-unit')!.textContent = text.speed;
  s.querySelector('.game-credit')!.textContent = text.credit; // ODbL: in view beside the radar; the others' are in the menu (credits.ts)
  const dialog = s.querySelector<HTMLElement>('.game-map')!;
  dialog.setAttribute('aria-label', text.map);
  dialog.hidden = true;
  const layers = mapData(ground);
  const areas = loadAreas(city.id, (p) => groundAt(ground, p));
  const sound = (gameSound ??= createGameSound());
  sound.water(layers.water, layers.roads.filter((r) => r.kind <= 2).map((r) => r.line), soundPlaces(ground, city));
  const note = s.querySelector<HTMLElement>('.game-radio')!;
  let noteTimer = 0;
  const tuner = (radio ??= createRadio((t) => {
    note.textContent = t;
    note.hidden = false;
    clearTimeout(noteTimer);
    noteTimer = window.setTimeout(() => (note.hidden = true), 3500);
  }));
  const street = (voices ??= createVoices());
  street.buildings(layers.buildings);
  const people = street.cast(city.lang, (at) => groundAt(ground, at), onScreen(m));
  dialog.before(people.el);
  const guide = (greeter ??= createHost());
  guide.start(city.lang);
  dialog.before(guide.el);
  // The city stands still behind the full map and behind a place's game.
  const wake = () => {
    const to = sound.resume();
    street.resume(to);
    guide.resume(to);
  };
  const rest = (on: boolean) => {
    if (on) {
      m.pause();
      sound.pause();
      tuner.pause();
      street.pause();
      guide.pause();
    } else {
      m.resume();
      wake();
      tuner.resume();
      s.querySelector<HTMLCanvasElement>('#saptara-game')!.focus(); // a click on the layer took the keys
    }
  };
  // The full map pauses the ride, like a pause menu. It opens out of the radar, and goes back into it.
  let mapOpen = false;
  const lens = () => {
    const r = s.querySelector('.game-radar')!.getBoundingClientRect();
    return [r.width / 2, r.left + r.width / 2, r.top + r.height / 2].map((v) => `${Math.round(v)}px`);
  };
  const showMap = (open: boolean) => {
    if (open === mapOpen) return;
    mapOpen = open;
    rest(open);
    sound.cue(open ? 'open' : 'close');
    const calm = matchMedia('(prefers-reduced-motion: reduce)').matches;
    const [r, x, y] = lens();
    const [small, whole] = [`circle(${r} at ${x} ${y})`, `circle(150vmax at ${x} ${y})`];
    if (!open) {
      dialog.inert = true;
      const shut = () => {
        if (mapOpen) return;
        dialog.hidden = true;
        dialog.inert = false;
      };
      if (calm) shut();
      else void dialog.animate([{ clipPath: whole }, { clipPath: small }], { duration: 200, easing: 'cubic-bezier(0.5, 0, 0.8, 0.4)', fill: 'forwards' }).finished.then((a) => (shut(), a.cancel()), () => {});
      return;
    }
    dialog.hidden = dialog.inert = false;
    if (!calm) dialog.animate([{ clipPath: small }, { clipPath: whole }], { duration: 320, easing: 'cubic-bezier(0.2, 0.7, 0.2, 1)' });
    if (passport && passport.stamps.size !== stamps) {
      stamps = passport.stamps.size; // a place found since: its sign and name
      places.splice(0, places.length, ...placesNow());
      makePanel();
    }
    const st = m.state();
    map.full(st[0], st[2], st[4]);
    panel?.goal(map.left);
    panel?.opened(st[0], st[2]);
    dialog.querySelector<HTMLElement>('.map-chart canvas')!.focus({ preventScroll: true }); // M closes it again
  };
  // Spawning anywhere: the jump fades the screen out and back in around the engine's respawn. A GPU-less browser
  // keeps only the houses round where its city was built (city.rs SOFT_CITY), so there the city is built afresh.
  const fadeEl = s.querySelector<HTMLElement>('.areas-fade')!;
  const fade = (dark: boolean) =>
    new Promise<void>((done) => {
      fadeEl.classList.toggle('is-dark', dark);
      setTimeout(done, matchMedia('(prefers-reduced-motion: reduce)').matches ? 0 : 240);
    });
  const jumper = createJumper(m, fade, () => new Promise((done) => requestAnimationFrame(() => done())));
  const rebuild = (j: Jump) => {
    sendGround(m, ground, city.id, j.x, j.z, j.heading);
    if (j.vehicle) m.respawn(j.x, j.z, j.heading, j.vehicle);
  };
  const jump = (j: Jump) => {
    showMap(false);
    return jumper.go(j, softwareGl() ? rebuild : undefined);
  };
  menu?.els.forEach((el) => el.remove());
  social?.stop(again);
  games?.stop();
  games = createGames(people.engine, city.id, city.lang, (p) => groundAt(ground, p), sharedNet(), rest);
  passport?.stop();
  // The passport listens to the same engine calls as the shared world, and stops the ride while it is open. Behind
  // both stand the games' people, whom neither of them takes for players.
  passport = createPassportFor(city, ground, layers, {
    engine: games.engine,
    cue: sound.cue,
    waypoint: (x, z) => map.waypoint(x, z),
    hold: (on) => {
      if (on) return m.pause();
      m.resume();
      s.querySelector<HTMLCanvasElement>('#saptara-game')!.focus();
    },
  });
  social = createSocial(passport?.engine ?? games.engine, city.lang, s.querySelector<HTMLCanvasElement>('#saptara-game')!, sound.cue, (ev) => {
    glide?.events(ev);
    sound.events(ev);
    guide.events(ev);
    for (let i = 0; i + 2 < ev.length; i += 3) {
      if (ev[i] === CAR_TAKEN) sound.car(ev[i + 1]);
      else if (ev[i] === UNDER) s.querySelector('.game-view')!.classList.toggle('is-under', ev[i + 1] === 1);
    }
    for (let k = 0; k + 2 < ev.length; k += 3) if (ev[k] === 30 && (ev[k + 2] === 1 || ev[k + 2] === 2)) bumped = 0;
  });
  if (passport) social.el.querySelector('.social-bar')!.append(passport.button);
  dialog.before(...(passport ? [passport.el] : []), social.el); // under the full map; the stamp's hand passes behind the buttons
  glide?.el.remove();
  glide = createGlide(m, city.lang, {
    game: s.querySelector<HTMLCanvasElement>('#saptara-game')!,
    toast: social.toast,
    send: social.send,
    relaunch: () => {
      const j = findJump(areas, LAUNCH_SPOT);
      if (j) void jump(j);
    },
    fade: (dark) => void fade(dark),
    sound: sound.glide,
  });
  social.el.before(glide.el); // the toasts stay on top
  sky?.el.remove();
  sky = createSky(m, city.lang, s.querySelector<HTMLCanvasElement>('#saptara-game')!);
  dialog.before(sky.el);
  touch?.stop();
  touch = createTouch(city.lang, s, s.querySelector<HTMLCanvasElement>('#saptara-game')!, dialog);
  social.el.before(touch.el); // under the panels
  dialog.before(games.el);
  wardrobe?.stop();
  wardrobe = createWardrobe(m, city.lang, s.querySelector<HTMLCanvasElement>('#saptara-game')!, sharedNet(), () => picture?.stretch ?? 1);
  dialog.before(wardrobe.el);
  onResize = () => {
    const st = m.state();
    if (mapOpen) map.full(st[0], st[2], st[4]);
  };
  // The map knows the stamps in the book, so it is drawn after it; its canvas is new each time, to hear only one map.
  panel?.el.remove();
  const chart = dialog.querySelector<HTMLElement>('.map-chart')!;
  const sheet = document.createElement('canvas');
  sheet.setAttribute('role', 'application');
  sheet.setAttribute('aria-label', `${text.map}. ${text.mapKeys}`);
  const friends = new Map<number, Friend>();
  offFriends?.();
  offFriends = sharedNet().on('snap', (msg) => {
    friends.clear();
    for (const p of msg.players) if (Array.isArray(p) && p.length === 8 && p[0] !== sharedNet().me?.id) friends.set(p[0], { name: sharedNet().players.get(p[0]) ?? '', x: p[1], z: p[3] });
    if (mapOpen) map.refresh();
  });
  s.querySelector<HTMLElement>('.game-radar')!.onclick = () => showMap(true); // by touch its button lies over it (touch.ts)
  /** A click anywhere on the map as somewhere to go: a boat on the lake, the scooter by a road, elsewhere on foot. */
  const lakes = layers.water.filter((w) => inside(w, ...groundAt(ground, [83.95, 28.212])));
  const landing = (x: number, z: number): Jump => {
    const at = { key: 'point', kind: 'point', name: city.name, x, z, heading: 0 } as const;
    if (lakes.some((w) => inside(w, x, z))) return { ...at, vehicle: 4 };
    const road = map.road(x, z);
    return road && Math.hypot(road.x - x, road.z - z) < 40 ? { ...at, ...road, vehicle: 0 } : { ...at, vehicle: 3 };
  };
  const placesNow = () => mapPlaces(city.id, city.lang, areas, (p) => groundAt(ground, p), passport?.stamps ?? new Set());
  const places = placesNow();
  let stamps = passport?.stamps.size;
  const map: CityMap = createMap(layers, s.querySelector<HTMLCanvasElement>('.game-radar')!, sheet, text, places, mapAreas(areas, city.lang), () => friends.values(), {
    pick: (found, x, z) => panel?.show(found, [x, z], landing(x, z)),
    goal: (left) => panel?.goal(left),
  });
  void document.fonts?.ready.then(() => mapOpen && map.refresh());
  const tools = document.createElement('div');
  tools.className = 'map-tools';
  for (const [name, className, act] of [
    [text.zoomIn, 'is-in', () => map.zoom(1.6)],
    [text.zoomOut, 'is-out', () => map.zoom(1 / 1.6)],
    [text.home, 'is-home', () => map.home()],
  ] as const) {
    const b = Object.assign(document.createElement('button'), { type: 'button', className: `${className} gloss`, title: name, onclick: act });
    b.setAttribute('aria-label', name);
    tools.append(b);
  }
  const shut = Object.assign(document.createElement('button'), { type: 'button', className: 'map-shut gloss', onclick: () => showMap(false) });
  shut.append(text.mapShut, ' ', keycap('KeyM'));
  chart.replaceChildren(sheet, tools, shut);
  const makePanel = () => {
    panel?.el.remove();
    panel = areas.length ? createMapPanel(areas, places, city.lang, { select: (f) => map.select(f, true), spawn: (j) => void jump(j), waypoint: map.waypoint, clear: map.clear }) : null;
    if (panel) dialog.append(panel.el);
  };
  makePanel();
  menu = createMenu(city.lang, {
    vehicle: () => m.state()[5],
    hold: (on) => {
      if (on) showMap(false); // the gear over the full map: one thing at a time
      rest(on);
      sound.cue(on ? 'open' : 'close');
    },
    map: () => showMap(true),
    passport: passport ? () => passport?.show() : undefined,
    leave: () => leave(),
    extra: createGarage(city.lang, (bike, car) => {
      m.choose_ride(bike, car);
      sound.car(car);
    }),
  });
  s.append(...menu.els);
  onMap = map;
  const teacher = createTeacher(storage());
  const hintEl = s.querySelector<HTMLElement>('.game-hint')!;
  hintEl.hidden = true;
  const canvas = s.querySelector<HTMLElement>('#saptara-game')!;
  const gaze = createGaze(
    canvas,
    (left, up) => {
      m.look_round(left, up);
      teacher.used('Mouse', m.state()[5]);
    },
    () => menu?.open('pause'),
  );
  let hint: Hint | null = null;
  let night = s.classList.contains('is-night');
  let since = 0, bumped = Infinity, riding = -1, was = performance.now();
  onKey = (e) => {
    if (typing(e.target) && e.key !== 'Escape' && e.key !== 'F1') return; // the letters are for what is being written
    teacher.used(e.code, m.state()[5]);
    if (menu?.page) return void menu.key(e);
    if (e.key === 'F1' || e.key === '?') showMap(false);
    if (!mapOpen && ((!passport?.open && !wardrobe?.open && games?.key(e)) || passport?.key(e) || (!passport?.open && !games?.playing && wardrobe?.key(e)))) return;
    if (!mapOpen && social?.key(e)) {
      if (/^(Digit|Numpad)[12]$/.test(e.code)) street.speak(null, 'wave'); // a wave or a namaste
      return;
    }
    if (e.code === 'KeyM' || (e.code === 'Escape' && mapOpen)) {
      e.preventDefault();
      showMap(!mapOpen);
    } else if (mapOpen && e.key === '/') {
      e.preventDefault();
      dialog.querySelector<HTMLElement>('.areas-search input')?.focus();
    } else if (menu?.key(e)) return;
    else if (e.code === 'KeyH' && !mapOpen) {
      sound.horn();
    } else if (e.code === 'KeyR' && !mapOpen && !e.repeat && m.state()[5] === 1) {
      tuner.next(city.lang); // the radio is in the car only
    }
  };
  const leave = () => {
    mapOpen = false;
    dialog.hidden = true;
    offFriends?.();
    offFriends = null;
    games?.stop();
    games = null;
    social?.stop();
    social = null;
    passport?.stop();
    passport = null;
    wardrobe?.stop();
    wardrobe = null;
    touch?.stop();
    touch = null;
    sound.pause();
    tuner.off();
    street.pause();
    guide.pause();
    m.pause();
    cancelAnimationFrame(hud);
    gaze.stop();
    s.classList.remove('is-on');
    onExit();
  };
  s.classList.add('is-on');
  if (fresh) {
    m.set_quality(quality.engine);
    s.querySelector('#saptara-game')!.addEventListener('webglcontextlost', () => broken?.());
    window.addEventListener('error', (e) => e.error instanceof WebAssembly.RuntimeError && broken?.());
    m.boot('#saptara-game');
    const calm = matchMedia('(prefers-reduced-motion: reduce)');
    m.set_calm(calm.matches); // the camera then only follows: no kicks, tipping or widening
    calm.addEventListener('change', () => m.set_calm(calm.matches));
  }
  if (again) return ride();
  // Where the player chose to start (an area's road on the scooter, or a spot on foot), else the city's own start.
  const first = city.start ? findJump(areas, city.start) : undefined;
  const [x, z] = first ? [first.x, first.z] : groundAt(ground, city.at);
  sendGround(m, ground, city.id, x, z, first?.heading ?? 0);
  grounds.delete(city.id); // coming back later reads it again from the browser's cache
  if (first?.vehicle) m.respawn(first.x, first.z, first.heading, first.vehicle); // once the city is in
  hold = rest;
  s.inert = !!city.behind; // it takes no key and makes no sound yet
  m.resume();
  if (!city.behind) wake();
  s.querySelector<HTMLCanvasElement>('#saptara-game')!.focus();
  ride();

  function ride(): void {
  const speed = s.querySelector('.game-speed')!;
  let heard = 0;
  const tick = (now: number) => {
    picture?.frame(now);
    const st = m.state();
    if (passport?.open) st[3] = 0; // standing still to read: no engine drone
    speed.textContent = String(Math.round(Math.abs(st[3]) * 3.6));
    games?.update(st);
    const busy = mapOpen || !!menu?.page || !!passport?.open || !!games?.playing || !!wardrobe?.open;
    gaze.frame(busy);
    glide?.frame(st);
    if (!games?.playing) map.radar(st[0], st[2], st[4]);
    if (now - heard > 100) {
      heard = now;
      sound.near((!passport?.open && m.sounds_near?.()) || []); // nothing goes by while the book stops the world
    }
    const air = sky?.frame();
    const dark = !!air && air.night > 0.5;
    if (dark !== night) s.classList.toggle('is-night', (night = dark));
    sound.update(st, tuner.playing, street.speaking || guide.speaking, air);
    social?.frame(st);
    passport?.frame(st, !mapOpen && !games?.playing && !document.documentElement.classList.contains('is-arriving')); // the stamp waits until you are there
    touch?.frame(st[5]);
    wardrobe?.frame(st);
    guide.frame(st, air, street.speaking || busy);
    street.hushed = guide.busy;
    street.update(st);
    if (st[5] !== 1) tuner.off(); // out of the car: the radio stays in it
    const dt = Math.min(0.1, (now - was) / 1000);
    was = now;
    since = st[5] === riding ? since + dt : 0;
    riding = st[5];
    bumped += dt;
    if (!busy && !games?.asking) {
      const next = teacher.next({ state: st, since, bumped, glide: st[5] === GLIDER ? m.glide_state() : undefined }, dt);
      if (next !== hint) {
        hint = next;
        hintEl.hidden = !next;
        if (next) hintEl.replaceChildren(...next.keys.map(keycap), ` ${next.says[city.lang]}`);
      }
    }
    hud = requestAnimationFrame(tick);
  };
  tick(performance.now());
  window.__saptaraGame = {
    state: () => Array.from(m.state()),
    near: () => Array.from(m.sounds_near?.() ?? []),
    sky: (hour, weather) => {
      if (hour !== undefined) sky?.pin(hour, weather ?? 1);
      return Array.from(m.sky_state());
    },
    jump: (key) => {
      const j = findJump(areas, key);
      return j ? jump(j) : Promise.resolve(false);
    },
  };
  }
}

/** The browser's store, or null where it is blocked. */
function storage(): Storage | null {
  try {
    return localStorage;
  } catch {
    return null;
  }
}

/** The passport, in the city it is about (content/passport.json). */
function createPassportFor(city: CityStart, ground: Ground, layers: MapData, o: Pick<Parameters<typeof startPassport>[0], 'engine' | 'cue' | 'waypoint' | 'hold'>): ReturnType<typeof startPassport> | null {
  if (city.id !== passportData.city) return null;
  const at = (p: [number, number]) => groundAt(ground, p);
  const [lx, lz] = at([83.95, 28.212]); // the middle of Phewa
  const lake = layers.water.find((w) => inside(w, lx, lz));
  return startPassport({
    ...o,
    lang: city.lang,
    net: sharedNet(),
    world: {
      stands: boatPlaces(city.id, at),
      height: (x, z) => heightAt(ground, x, z),
      onLake: (x, z) => !!lake && inside(lake, x, z),
    },
  });
}

/** The ground's height at `x`, `z`, metres, as the engine reads it (terrain.rs `height_at`): each sample is the middle of its cell. */
export function heightAt({ metres, columns, rows, size }: Pick<Ground, 'metres' | 'columns' | 'rows' | 'size'>, x: number, z: number): number {
  const c = Math.max(0, Math.min(columns - 1.001, (x / size[0]) * columns - 0.5));
  const r = Math.max(0, Math.min(rows - 1.001, (z / size[1]) * rows - 0.5));
  const k = Math.floor(r) * columns + Math.floor(c), u = c % 1, v = r % 1;
  return (metres[k] * (1 - u) + metres[k + 1] * u) * (1 - v) + (metres[k + columns] * (1 - u) + metres[k + columns + 1] * u) * v;
}

/** Whether `x`, `z` lies inside a closed outline of x, z pairs. */
function inside(w: ArrayLike<number>, x: number, z: number): boolean {
  let odd = false;
  for (let k = 0, j = w.length - 2; k + 1 < w.length; j = k, k += 2)
    if (w[k + 1] > z !== w[j + 1] > z && x < ((w[j] - w[k]) * (z - w[k + 1])) / (w[j + 1] - w[k + 1]) + w[k]) odd = !odd;
  return odd;
}

/** Hands the engine a city's ground, houses, boats and airports, with the player starting at `x`, `z` facing `heading`. */
function sendGround(m: Engine, ground: Ground, id: string, x: number, z: number, heading: number): void {
  sendCity(m, ground);
  const stands = boatPlaces(id, (at) => groundAt(ground, at));
  const names = stands.length ? paintBoatNames() : null;
  m.load_boats(stands, names?.rgba ?? new Uint8Array(0), names?.width ?? 0, names?.height ?? 0);
  sendAirports(m, ground);
  m.load_glide(glidePlaces(id, (at) => groundAt(ground, at)));
  m.load_city(ground.metres, ground.columns, ground.rows, ground.size[0], ground.size[1], x, z, heading);
}

/** How far the OpenStreetMap layers' centre lies from the ground's north-west corner, in metres. */
function osmOffset(ground: Ground): [number, number] {
  const [cx, cz] = project(...ground.osm.centre);
  return [(cx - ground.origin[0]) * 1000, (cz - ground.origin[1]) * 1000];
}

/** The OpenStreetMap layers in the ground's metres, for the map (map.ts). */
function mapData(ground: Ground): MapData {
  const [dx, dz] = osmOffset(ground);
  const shift = (r: number[], from: number) => {
    const line = new Float32Array(r.length - from);
    for (let k = from; k < r.length; k += 2) {
      line[k - from] = r[k] + dx;
      line[k - from + 1] = r[k + 1] + dz;
    }
    return line;
  };
  return {
    buildings: ground.osm.buildings.map((b) => shift(b, 1)),
    roads: ground.osm.roads.map((r) => ({ kind: r[0], line: shift(r, 1) })),
    water: ground.osm.water.map((w) => shift(w, 0)),
    ground,
  };
}

/** A [longitude, latitude] in the ground's metres. */
function groundAt(ground: Ground, [lon, lat]: [number, number]): [number, number] {
  const [x, z] = project(lon, lat);
  return [(x - ground.origin[0]) * 1000, (z - ground.origin[1]) * 1000];
}

/** The city's places with a sound of their own (content/soundscape.json). */
function soundPlaces(ground: Ground, city: CityStart): Place[] {
  if (soundscape.city !== city.id) return [];
  return soundscape.places.map(({ sound, at, radius }) => {
    const [x, z] = groundAt(ground, at as [number, number]);
    return { sound: sound as Place['sound'], x, z, radius };
  });
}

/**
 * Hands the engine the airports on this city's ground (content/airports.json), the ring course from one of them
 * and the scenic flight's sights (content/courses.json), in the ground's metres (engine/game/src/airport.rs).
 */
function sendAirports(m: Engine, ground: Ground): void {
  const at = (p: number[]) => groundAt(ground, [p[0], p[1]]);
  const onGround = ([x, z]: [number, number]) => x >= 0 && z >= 0 && x <= ground.size[0] && z <= ground.size[1];
  const here = airportData.airports.filter((a) => onGround(at(a.runways[0].ends[0])));
  // Per airport: its longest runway's ends and width, then its grounds' outline.
  const airports = here.flatMap((a) => [a.area.length, ...at(a.runways[0].ends[0]), ...at(a.runways[0].ends[1]), a.runways[0].width, ...a.area.flatMap(at)]);
  const course = courseData.courses.find((c) => here.some((a) => a.id === c.airport));
  const rings = course ? [here.findIndex((a) => a.id === course.airport), course.radius, ...course.rings.flatMap((r) => [...at(r), r[2]])] : [];
  const sights = here.length ? courseData.tour.flatMap((r) => [...at(r), r[2]]) : [];
  m.load_airports(new Float32Array(airports), new Float32Array(rings), new Float32Array(sights));
}

/** Hands the engine the city's houses, roads and water, in the ground's metres, and the mountain grid (engine/game/src/city.rs). */
function sendCity(m: Engine, ground: Ground): void {
  const [dx, dz] = osmOffset(ground);
  // Records become [point count, ...extra, x, z, x, z, ...]. Write straight
  // into the upload buffer: the city has nearly a million building values.
  const pack = (records: number[][], extra: number) => {
    const out = new Float32Array(records.reduce((n, r) => n + r.length + 1, 0));
    let i = 0;
    for (const r of records) {
      out[i++] = (r.length - extra) / 2;
      for (let k = 0; k < extra; k++) out[i++] = r[k];
      for (let k = extra; k < r.length; k += 2) {
        out[i++] = r[k] + dx;
        out[i++] = r[k + 1] + dz;
      }
    }
    return out;
  };
  const sky = ground.skyline;
  const [sx, sz] = sky ? [(sky.origin[0] - ground.origin[0]) * 1000, (sky.origin[1] - ground.origin[1]) * 1000] : [0, 0];
  // A GPU-less browser draws on the CPU: give it a small city it can still ride in.
  const detail = softwareGl() ? 0.25 : 1;
  // Shop signs with invented names, painted with the system's fonts (signs.ts); a CPU renderer gets plain boards.
  const signs = detail === 1 ? paintSigns() : null;
  if (signs) m.load_signs(signs.rgba, signs.width, signs.height);
  // The engine keeps the pictures for every later city; the page needn't hold their 50 MB.
  for (const p of ground.pictures.splice(0)) m.load_picture(p.name, p.rgba, p.width, p.height);
  // The landmarks standing on this ground (content/landmarks.json), each [x, z, facing, n, outline…] in its metres.
  // With them what is built at the places' games (content/games.json).
  const marks = [...LANDMARKS.landmarks, ...gameData.places.map((p) => ({ id: p.built, at: p.at, facing: p.facing }))]
    .map((l) => ({ l, at: groundAt(ground, l.at as [number, number]) }))
    .filter(({ at: [x, z] }) => x >= 0 && z >= 0 && x <= ground.size[0] && z <= ground.size[1]);
  const outline = (l: (typeof marks)[number]['l']) => ('outline' in l ? (l.outline as [number, number][]) : []);
  m.load_landmarks(
    marks.map(({ l }) => l.id).join(' '),
    new Float32Array(marks.flatMap(({ l, at }) => [...at, (l.facing * Math.PI) / 180, outline(l).length, ...outline(l).flatMap((p) => groundAt(ground, p))])),
  );
  m.load_scene(pack(ground.osm.buildings, 1), pack(ground.osm.roads, 1), pack(ground.osm.water, 0), sky?.metres ?? new Float32Array(0), sky?.columns ?? 0, sky?.rows ?? 0, sky?.size[0] ?? 0, sky?.size[1] ?? 0, sx, sz, detail);
  const cover = ground.cover;
  if (cover && detail === 1) m.load_cover(new Uint8Array(cover.data.buffer), cover.width, cover.height);
  ground.cover = null; // 16 MB, and the engine has it now
}

/** The engine as the shared world reads it: where players show, on the screen rather than the engine's canvas, which can be smaller (quality.ts). */
function onScreen(m: Engine): Engine {
  return {
    ...m,
    others_on_screen() {
      const at = m.others_on_screen();
      const k = picture?.stretch ?? 1;
      if (k !== 1) for (let i = 0; i + 3 < at.length; i += 4) (at[i + 1] *= k), (at[i + 2] *= k);
      return at;
    },
  };
}

/** The game can't run (or go on) here: why, in both languages, the city's famous places to look at, and what to do. */
function showUnsupported(city: CityStart, host: HTMLElement, why: string, key: 'noWebgl' | 'noMemory' | 'stopped', button: { label: string; act: () => void }): void {
  const text = TEXT[city.lang];
  const other: Lang = city.lang === 'en' ? 'ne' : 'en';
  const box = document.createElement('section');
  box.className = 'game-stub';
  box.lang = city.lang;
  box.innerHTML = `
    <p class="game-stub-city"></p>
    <h2 role="alert"></h2>
    <p class="game-stub-other" lang="${other}"></p>
    <ul class="game-stub-photos"></ul>
    <p><a href="https://github.com/freaktopus/pokhara/blob/main/ROADMAP.md" target="_blank" rel="noopener"></a></p>
    <button type="button" class="gloss is-main"></button>`;
  box.querySelector('.game-stub-city')!.textContent = city.name[city.lang];
  box.querySelector('h2')!.textContent = why;
  box.querySelector('.game-stub-other')!.textContent = TEXT[other][key];
  box.querySelector('a')!.textContent = text.roadmap;
  const places = PROVINCES.find((p) => p.city?.id === city.id)?.landmarks ?? [];
  void fetch(`${ASSETS}places.json`)
    .then((r) => r.json() as Promise<{ places: Record<string, { photo: string; credit: string }> }>)
    .then(({ places: photos }) =>
      box.querySelector('.game-stub-photos')!.append(
        ...places
          .filter((l) => photos[l.id])
          .slice(0, 4)
          .map((l) => {
            const li = document.createElement('li');
            const img = Object.assign(new Image(), { src: ASSETS + photos[l.id].photo, alt: '' });
            const name = document.createElement('span');
            name.textContent = l.name[city.lang];
            const credit = document.createElement('small');
            credit.textContent = photos[l.id].credit; // the licences ask for it by the photo
            li.append(img, name, credit);
            return li;
          }),
      ),
    )
    .catch(() => {}); // the words are enough
  const go = box.querySelector('button')!;
  go.textContent = button.label;
  go.addEventListener('click', () => {
    box.remove();
    button.act();
  });
  host.append(box);
  go.focus();
}

declare global {
  interface Window {
    /**
     * Test hook: the player's x, y, z (m), speed (m/s), heading (rad) and vehicle; the sky on screen (weather.rs
     * `sky_state`), first pinned to an hour and a weather if given; and a jump to an area or spot (areas.ts).
     */
    __saptaraGame?: { state(): number[]; near(): number[]; sky(hour?: number, weather?: number): number[]; jump(key: string): Promise<boolean> };
  }
}
