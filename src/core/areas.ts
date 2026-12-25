// Spawning anywhere: the city's areas (content/areas.json, pipeline/landing-map/build-areas.ts) on the full map,
// the panel beside it (search, the chosen place's card, the list and quick jumps), the jump itself (a short fade
// over the engine's `respawn`), and the start picker before a ride. In multiplayer a jump is
// just the next pose, somewhere else; the others' engines snap a teleport rather than slide it.
import './areas.css';
import data from '../../content/areas.json';
import { drawSign, type Sign } from './chart';
import { formatDistance, type Found, type MapArea } from './map';
import { findNames, type Place } from './places';
import { keyless } from './touch';

export type Lang = 'en' | 'ne';
type Name = Readonly<Record<Lang, string>>;

/** A place to jump to, in the ground's metres, with the engine's heading (radians, 0 north, growing to the left). */
export interface Jump {
  /** "area", or "area:spot" (content/areas.json's `quick` uses the same keys). */
  key: string;
  kind: 'area' | 'airport' | 'boats' | 'landmark' | 'glide' | 'point';
  name: Name;
  x: number;
  z: number;
  heading: number;
  /** The engine's vehicle there: spots put the player on foot (3), an area's spawn on the scooter (0), the lake in a boat (4). */
  vehicle: 0 | 3 | 4;
}

export interface Area {
  id: string;
  name: Name;
  also: Name[];
  /** The outline [x, z, …] and where its name goes, in the ground's metres. */
  ring: Float32Array;
  label: [number, number];
  spawn: Jump;
  spots: Jump[];
}

/** The city's areas in the ground's metres (`at` turns [longitude, latitude] into them); none for other cities. */
export function loadAreas(city: string, at: (p: [number, number]) => [number, number]): Area[] {
  if (city !== data.city) return [];
  return data.areas.map((a) => {
    const jump = (s: { at: number[]; facing: number }, key: string, kind: Jump['kind'], name: Name): Jump => {
      const [x, z] = at(s.at as [number, number]);
      return { key, kind, name, x, z, heading: (-s.facing * Math.PI) / 180, vehicle: kind === 'area' ? 0 : 3 };
    };
    const spots = a.spots.map((s) => jump(s, `${a.id}:${s.id}`, s.kind as Jump['kind'], s.name));
    return {
      id: a.id,
      name: a.name,
      also: a.also,
      ring: Float32Array.from(a.outline.flatMap((p) => at(p as [number, number]))),
      label: at(a.label as [number, number]),
      // An airport's grounds have no road of their own: "Spawn here" is its airport spot, at the very same place.
      spawn: spots[a.spots.findIndex((s) => s.at[0] === a.spawn.at[0] && s.at[1] === a.spawn.at[1])] ?? jump(a.spawn, a.id, 'area', a.name),
      spots,
    };
  });
}

/** The jump a key names ("area" or "area:spot"), if there is one. */
export function findJump(areas: readonly Area[], key: string): Jump | undefined {
  return areas.find((a) => a.id === key)?.spawn ?? areas.flatMap((a) => a.spots).find((j) => j.key === key);
}

/** The map's quick spots, one click each (content/areas.json `quick`). */
export function quickJumps(areas: readonly Area[]): Jump[] {
  return data.quick.map((k) => findJump(areas, k)).filter((j): j is Jump => !!j);
}

/** For the full map: outlines and names in the player's language. */
export function mapAreas(areas: readonly Area[], lang: Lang): MapArea[] {
  return areas.map((a) => ({ ring: a.ring, name: a.name[lang], label: a.label, first: a.spawn.kind === 'airport' }));
}

/** What the jump needs from the engine (engine/game/src/lib.rs). */
export interface JumpEngine {
  respawn(x: number, z: number, heading: number, vehicle: number): void;
  state(): Float32Array;
}

export interface Jumper {
  /** Fades out, moves the player (`move`, the engine's respawn by default), waits for them to arrive, fades in.
   *  False when a jump is already under way. */
  go(j: Jump, move?: (j: Jump) => void): Promise<boolean>;
}

/** Jumps, one at a time. `fade` dims the screen (true) or brings it back; `frame` waits a frame. */
export function createJumper(m: JumpEngine, fade: (dark: boolean) => Promise<void>, frame: () => Promise<void>): Jumper {
  let busy = false;
  return {
    async go(j, move = (j) => m.respawn(j.x, j.z, j.heading, j.vehicle)) {
      if (busy) return false;
      busy = true;
      try {
        await fade(true);
        move(j);
        // The engine puts the player down on its next frame (a loading city takes a few more), then builds the
        // streets round them over a few frames (`state()[6]` is 1 meanwhile): wait for both, then one more frame
        // for them to show. Five seconds at most at 60 fps.
        for (let k = 0; k < 300; k++) {
          await frame();
          const s = m.state();
          if (Math.hypot(s[0] - j.x, s[2] - j.z) < 40 && !s[6]) break;
        }
        await frame();
      } finally {
        await fade(false); // whatever happened, never leave the player in the dark
        busy = false;
      }
      return true;
    },
  };
}

// ---- The words ---------------------------------------------------------------------------------------------------

const EN = {
  city: 'Pokhara',
  search: 'Find a place',
  none: 'No place by that name here.',
  go: 'Go there now',
  goal: 'Waypoint: {far} to go',
  clear: 'Remove',
  quick: 'Go straight to',
  signs: { temple: 'Temple', stupa: 'Stupa', view: 'View', airport: 'Airport', boat: 'Boats', wing: 'Paragliding', game: 'Game', stamp: 'Stamp you have', hidden: 'Still to find' },
  metres: 'm',
  km: 'km',
  all: 'All areas',
  here: 'This spot',
  at: 'Start at {place}',
  airport: 'the airport',
  boats: 'the boat stand',
  airportShort: 'Airport',
  boatsShort: 'Boats',
  waypoint: 'Set waypoint',
  also: 'Also: {list}',
  startTitle: 'Where do you start?',
  startNote: 'Later, open the map (M) to jump anywhere.',
  back: 'Back',
};

/** The same words in Nepali: the type makes sure none is missing. */
const TEXT: Record<Lang, typeof EN> = {
  en: EN,
  ne: {
    city: 'पोखरा',
    search: 'ठाउँ खोज्नुहोस्',
    none: 'यो नामको ठाउँ यहाँ छैन।',
    go: 'अहिले नै जाऔँ',
    goal: 'गन्तव्य: {far} बाँकी',
    clear: 'हटाउनुहोस्',
    quick: 'सिधै जाऔँ',
    signs: { temple: 'मन्दिर', stupa: 'स्तूप', view: 'दृश्य', airport: 'विमानस्थल', boat: 'डुङ्गा', wing: 'प्याराग्लाइडिङ', game: 'खेल', stamp: 'पाएको छाप', hidden: 'भेट्टाउन बाँकी' },
    metres: 'मि.',
    km: 'कि.मि.',
    all: 'सबै क्षेत्र',
    here: 'यो ठाउँ',
    at: '{place}मा पुग्नुहोस्',
    airport: 'विमानस्थल',
    boats: 'डुङ्गा घाट',
    airportShort: 'विमानस्थल',
    boatsShort: 'डुङ्गा',
    waypoint: 'गन्तव्य राख्नुहोस्',
    also: 'यो पनि: {list}',
    startTitle: 'कहाँबाट सुरु गर्ने?',
    startNote: 'पछि नक्सा (M) खोलेर जहाँ पनि जान सकिन्छ।',
    back: 'पछाडि',
  },
};

const fill = (s: string, vars: Record<string, string | number>) => s.replace(/\{(\w+)\}/g, (_, k: string) => String(vars[k] ?? ''));

/** A short name for a quick jump: "Airport", "Boats", or the place's own. */
function shortName(j: Jump, lang: Lang): string {
  return j.kind === 'airport' ? TEXT[lang].airportShort : j.kind === 'boats' ? TEXT[lang].boatsShort : j.name[lang];
}

/** Where a start is, in words. */
function spawnText(j: Jump, lang: Lang): string {
  const t = TEXT[lang];
  return j.kind === 'area' ? j.name[lang] : fill(t.at, { place: j.kind === 'airport' ? t.airport : j.kind === 'boats' ? t.boats : j.name[lang] });
}

/** Arrow keys move between `items` (and Home, End). True when used. */
function arrows(e: KeyboardEvent, items: HTMLElement[]): boolean {
  const i = items.indexOf(document.activeElement as HTMLElement);
  const step = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[e.key];
  const to = e.key === 'Home' ? 0 : e.key === 'End' ? items.length - 1 : step && i >= 0 ? (i + step + items.length) % items.length : -1;
  if (to < 0) return false;
  e.preventDefault();
  items[to].focus();
  return true;
}

function button(className: string, text: string, onClick: () => void): HTMLButtonElement {
  const b = document.createElement('button');
  b.type = 'button';
  b.className = className;
  b.textContent = text;
  b.onclick = onClick;
  return b;
}

// ---- The panel beside the full map -------------------------------------------------------------------------------

export interface MapPanel {
  el: HTMLElement;
  /** Shows what was picked on the map (at ground point `at`, where `there` leads) or in the list; null puts the card away. */
  show(found: Found, at?: [number, number], there?: Jump): void;
  /** The waypoint as the map tells it: metres to go, or null for none. */
  goal(left: number | null): void;
  /** The map opened with the player at `x`, `z`: the list says how far everything is. */
  opened(x: number, z: number): void;
}

export interface PanelEvents {
  select(found: Found): void;
  spawn(j: Jump): void;
  waypoint(x: number, z: number): void;
  clear(): void;
}

/**
 * The full map's side panel: the search, places to go straight to, the chosen place's card (go there, or a waypoint)
 * and the list of everything with a name, nearest first. The search narrows the list as it is typed, in either script.
 */
export function createMapPanel(areas: readonly Area[], places: readonly Place[], lang: Lang, on: PanelEvents): MapPanel {
  const t = TEXT[lang];
  const other: Lang = lang === 'en' ? 'ne' : 'en';
  const el = document.createElement('aside');
  el.className = 'areas gloss';
  el.lang = lang;
  el.innerHTML = `<h2 class="areas-title"></h2>
    <label class="areas-search"><span class="sr-only"></span><input type="search" autocomplete="off" spellcheck="false" enterkeyhint="go"><kbd class="cap">/</kbd></label>
    <p class="areas-goal" hidden><span></span></p>
    <section class="areas-card" aria-live="polite"></section>
    <div class="areas-quick" role="group"></div>
    <p class="areas-none" role="status"></p><ul class="areas-list"></ul>`;
  const $ = <T extends HTMLElement = HTMLElement>(s: string) => el.querySelector<T>(s)!;
  const card = $('.areas-card'), quick = $('.areas-quick'), list = $('.areas-list'), none = $('.areas-none'), goalLine = $('.areas-goal');
  const search = $<HTMLInputElement>('.areas-search input');
  $('.areas-title').textContent = t.city;
  $('.areas-search span').textContent = search.placeholder = t.search;
  quick.setAttribute('aria-label', t.quick);
  quick.append(Object.assign(document.createElement('p'), { className: 'areas-label', textContent: t.quick }));
  goalLine.append(button('areas-clear', t.clear, on.clear));

  for (const j of quickJumps(areas)) quick.append(button(`areas-chip is-${j.kind}`, shortName(j, lang), () => on.spawn(j)));
  quick.onkeydown = (e) => void arrows(e, [...quick.querySelectorAll<HTMLElement>('button')]); // void: a handler returning false would cancel Enter

  // Everything with a name; the places still to be found have none to look for.
  const entries = [
    ...areas.map((a, area) => ({ found: { area } as Found, name: a.name[lang], names: [a.name.en, a.name.ne, ...a.also.flatMap((n) => [n.en, n.ne])], sign: 'area' as Sign, at: [a.spawn.x, a.spawn.z] as [number, number] })),
    ...places.flatMap((p, place) => (p.sign === 'hidden' ? [] : [{ found: { place } as Found, name: p.name, names: [p.name, p.alt], sign: p.sign, at: p.at }])),
  ].map((e) => {
    const li = document.createElement('li');
    const b = button('areas-item', '', () => {
      on.select(e.found);
      show(e.found);
      card.querySelector<HTMLElement>('button')?.focus();
    });
    const far = document.createElement('small');
    b.append(signIcon(e.sign), Object.assign(document.createElement('span'), { textContent: e.name }), far);
    li.append(b);
    return { ...e, li, far };
  });
  let me: [number, number] = [0, 0];
  const away = (at: readonly number[]) => Math.hypot(at[0] - me[0], at[1] - me[1]);
  const distance = (m: number) => formatDistance(m, t.metres, t.km);
  const list_ = () => {
    const hits = findNames(search.value, [...entries].sort((a, b) => away(a.at) - away(b.at)));
    list.replaceChildren(...hits.map((e) => e.li));
    quick.hidden = !!search.value;
    none.textContent = hits.length ? '' : t.none;
  };
  search.oninput = list_;
  search.onkeydown = (e) => {
    const first = list.querySelector<HTMLElement>('button');
    if (e.key === 'Escape' && search.value) {
      search.value = '';
      list_();
      e.stopPropagation(); // the first Esc empties it, the next closes the map
    } else if (e.key === 'Enter' && search.value) first?.click();
    else if (e.key === 'ArrowDown') first?.focus();
    else return;
    e.preventDefault();
  };
  list.onkeydown = (e) => {
    const items = [...list.querySelectorAll<HTMLElement>('button')];
    if (e.key === 'ArrowUp' && document.activeElement === items[0]) {
      e.preventDefault();
      search.focus();
    } else arrows(e, items);
  };

  let shown: Found = null;
  function show(found: Found, at?: [number, number], there?: Jump): void {
    shown = found;
    el.scrollTop = 0;
    card.replaceChildren();
    el.classList.toggle('is-picked', !!found || !!at);
    if (!found && !at) return void card.append(legend(lang));
    const p = found && 'place' in found ? places[found.place] : null;
    const a = found && 'area' in found ? areas[found.area] : null;
    const line = (className: string, text: string, tag = 'p') => {
      const e = Object.assign(document.createElement(tag), { className, textContent: text });
      card.append(e);
      return e;
    };
    line('areas-name', p?.name ?? a?.name[lang] ?? t.here, 'h3');
    const spot = at ?? p?.at ?? (a ? [a.spawn.x, a.spawn.z] : me);
    const alt = p && p.sign !== 'hidden' ? p.alt : a?.name[other];
    const under = line('areas-alt', '');
    if (alt) under.append(Object.assign(document.createElement('span'), { lang: other, textContent: alt }), ' · ');
    under.append(distance(away(p?.at ?? spot)));
    if (p?.about) line('areas-note', p.about);
    if (a?.also.length) line('areas-note', fill(t.also, { list: a.also.map((n) => n[lang]).join(' · ') }));
    const actions = document.createElement('div');
    actions.className = 'areas-actions';
    const jump = p?.jump ?? there ?? a?.spawn;
    if (jump) actions.append(button(`areas-go is-${jump.kind} is-main gloss`, t.go, () => on.spawn(jump)));
    const [wx, wz] = p?.at ?? spot;
    actions.append(button('areas-way', t.waypoint, () => on.waypoint(wx, wz)));
    card.append(actions);
  }
  show(null);
  return {
    el,
    show,
    goal(left) {
      goalLine.hidden = left === null;
      if (left !== null) goalLine.firstElementChild!.textContent = fill(t.goal, { far: distance(left) });
    },
    opened(x, z) {
      me = [x, z];
      el.scrollTop = 0;
      search.value = '';
      for (const e of entries) e.far.textContent = distance(away(e.at));
      list_();
      if (shown) show(null);
    },
  };
}

/** A sign as it is on the map, for the list and the legend. */
function signIcon(sign: Sign): HTMLCanvasElement {
  const c = document.createElement('canvas');
  c.width = c.height = 48;
  c.setAttribute('aria-hidden', 'true');
  const ctx = c.getContext('2d')!;
  if (sign === 'area') {
    // A piece of town: its dashed edge.
    ctx.setLineDash([7, 5]);
    ctx.lineWidth = 3;
    ctx.strokeStyle = '#c3b2b9';
    ctx.beginPath();
    ctx.moveTo(9, 14);
    ctx.lineTo(34, 8);
    ctx.lineTo(41, 31);
    ctx.lineTo(18, 41);
    ctx.closePath();
    ctx.stroke();
  } else drawSign(ctx, sign, 24, 24, 34);
  return c;
}

/** What the signs mean, until something is picked: most carry their names on the map itself. */
function legend(lang: Lang): HTMLElement {
  const ul = document.createElement('ul');
  ul.className = 'areas-legend';
  for (const [sign, word] of Object.entries(TEXT[lang].signs)) {
    const li = document.createElement('li');
    li.append(signIcon(sign as Sign), word);
    ul.append(li);
  }
  return ul;
}

// ---- Before a ride -------------------------------------------------------------------------------------------------

/**
 * Before a ride in a city with areas: where to start, over the page. Resolves with the start's key ("area" or
 * "area:spot", Lakeside first and focused, so Enter starts there), "" at once for a city without areas, and null
 * when the player backs out.
 */
export function chooseStart(lang: Lang, city: string, host: HTMLElement): Promise<string | null> {
  const areas = loadAreas(city, (p) => p);
  if (!areas.length) return Promise.resolve('');
  const t = TEXT[lang];
  const sheet = document.createElement('div');
  sheet.className = 'social-sheet areas-start';
  sheet.lang = lang;
  sheet.innerHTML = `<section class="social-card gloss" role="dialog" aria-modal="true" aria-labelledby="areas-start-title">
      <h2 class="social-card-title" id="areas-start-title"></h2><p class="social-note"></p>
      <p class="areas-label"></p><ul class="areas-starts"></ul>
      <p class="areas-label"></p><ul class="areas-starts"></ul>
      <div class="social-actions"><button type="button" class="social-secondary"></button></div></section>`;
  sheet.querySelector('h2')!.textContent = t.startTitle;
  sheet.querySelector('.social-note')!.textContent = keyless(t.startNote);
  const [quickLabel, allLabel] = sheet.querySelectorAll<HTMLElement>('.areas-label');
  quickLabel.textContent = t.quick;
  allLabel.textContent = t.all;
  const [quick, all] = sheet.querySelectorAll<HTMLElement>('.areas-starts');
  const behind = [...host.children].filter((c): c is HTMLElement => c instanceof HTMLElement && !c.inert);
  for (const c of behind) c.inert = true;
  host.append(sheet);
  return new Promise((done) => {
    const finish = (key: string | null) => {
      sheet.remove();
      for (const c of behind) c.inert = false;
      done(key);
    };
    // The quick spots first (Lakeside's spawn leading, marked as the usual start), then every other area by name.
    const first = quickJumps(areas).sort((a, b) => Number(b.key === 'lakeside') - Number(a.key === 'lakeside'));
    const areaOf = (j: Jump) => areas.find((a) => a.spawn === j)!;
    const rest = areas.map((a) => a.spawn).filter((j) => !first.includes(j)).sort((a, b) => areaOf(a).name[lang].localeCompare(areaOf(b).name[lang], lang));
    for (const [list, jumps] of [
      [quick, first],
      [all, rest],
    ] as const) {
      for (const j of jumps) {
        const li = document.createElement('li');
        // Under all areas, an airport goes by its own name.
        const b = button(`areas-chip is-${j.kind}${j.key === 'lakeside' ? ' is-usual' : ''}`, list === all ? areaOf(j).name[lang] : shortName(j, lang), () => finish(j.key));
        b.title = j.kind === 'area' ? j.name[lang] : spawnText(j, lang);
        li.append(b);
        list.append(li);
      }
    }
    const buttons = [...sheet.querySelectorAll<HTMLElement>('.areas-starts button')];
    for (const list of [quick, all]) list.onkeydown = (e) => void arrows(e, buttons);
    const back = sheet.querySelector<HTMLButtonElement>('.social-secondary')!;
    back.textContent = t.back;
    back.onclick = () => finish(null);
    sheet.addEventListener('keydown', (e) => {
      if (e.key !== 'Escape') return;
      e.preventDefault();
      e.stopPropagation(); // the landing page would fly back to Nepal too
      finish(null);
    });
    buttons[0].focus();
  });
}
