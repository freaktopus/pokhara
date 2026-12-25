// Everything with a name on the city's map, gathered from the content files: landmarks, airports, boat stands, the
// hill people fly from, games, and the passport's places (a found one by name, the others only by their riddle).
import boats from '../../content/boats.json';
import gameData from '../../content/games.json';
import gliding from '../../content/paragliding.json';
import type { Area, Jump, Lang } from './areas';
import type { Sign } from './chart';
import type { MapPlace } from './map';
import { PLACES } from './passport';

export interface Place extends MapPlace {
  /** The name in the other language, and other names people use, for the card and the search. */
  alt: string;
  about?: string;
  /** Where travelling there puts the player, when it can. */
  jump?: Jump;
}

const SIGNS: Record<string, Sign> = { bindhyabasini: 'temple', 'peace-pagoda': 'stupa', sarangkot: 'view', baghchal: 'game', changa: 'game' };
const NEAR_M = 160; // closer than this, a passport place is the place already on the map

// Nepali strings: please have a native speaker review changes.
const TEXT = {
  boats: { en: 'Boats for hire', ne: 'डुङ्गा घाट' },
  landing: { en: 'Landing field', ne: 'प्याराग्लाइडर ओर्लने चौर' },
  hidden: { en: 'Somewhere to find', ne: 'भेट्टाउन बाँकी ठाउँ' },
  barahi: { en: 'Tal Barahi', ne: 'ताल बाराही' },
};

type At = [number, number];

/** The places of `city` in the ground's metres; `found` are the stamps in the passport. */
export function mapPlaces(city: string, lang: Lang, areas: readonly Area[], at: (p: At) => At, found: ReadonlySet<string>): Place[] {
  if (!areas.length) return [];
  const other: Lang = lang === 'en' ? 'ne' : 'en';
  const out: Place[] = [];
  const add = (name: Record<Lang, string>, spot: At, sign: Sign, more: Partial<Place> = {}) => out.push({ name: name[lang], alt: name[other], at: spot, sign, ...more });
  const known = (id: string) => PLACES.find((p) => p.id === id);
  const fact = (id: string) => (found.has(id) ? known(id)?.fact[lang] : undefined);
  for (const jump of areas.flatMap((a) => a.spots)) {
    const id = jump.key.split(':')[1];
    const sign = jump.kind === 'airport' ? 'airport' : jump.kind === 'boats' ? 'boat' : jump.kind === 'glide' ? 'wing' : (SIGNS[id] ?? 'view');
    add(jump.kind === 'boats' ? TEXT.boats : jump.name, [jump.x, jump.z], sign, { jump, first: true, about: fact(id) });
  }
  const barahi = known('tal-barahi');
  if (barahi) add(TEXT.barahi, at(barahi.at as At), 'temple', { first: true, about: fact('tal-barahi') });
  const near = (p: At, all = out) => all.some((q) => Math.hypot(q.at[0] - p[0], q.at[1] - p[1]) < NEAR_M);
  for (const s of (boats.cities as unknown as Record<string, { stands: At[] } | undefined>)[city]?.stands ?? []) if (!near(at(s))) add(TEXT.boats, at(s), 'boat');
  if (gliding.city === city) add(TEXT.landing, at(gliding.landing.at as At), 'wing');
  if (gameData.city === city) for (const g of gameData.places) if (!near(at(g.at as At))) add(g.name, at(g.at as At), 'game', { first: true });
  const landmarks = out.slice(); // two of the book's places may stand side by side
  for (const p of PLACES) {
    const spot = at(p.at as At);
    if (p.vehicle !== undefined || near(spot, landmarks)) continue;
    if (found.has(p.id)) add(p.name, spot, 'stamp', { about: p.fact[lang] });
    else add(TEXT.hidden, spot, 'hidden', { about: p.lure[lang] });
  }
  return out;
}

/** A name as somebody might spell it: no case, marks or spaces, and the ways Nepali is written in Latin letters made one
 *  ("Sarangkot", "sarankot"; "Phewa", "Fewa"; "Damside", "dam side"). */
export function fold(s: string): string {
  return s
    .toLowerCase()
    .normalize('NFD')
    .replace(/[^\p{Script=Devanagari}a-z0-9]/gu, '')
    .replace(/ph/g, 'f')
    .replace(/h/g, '')
    .replace(/w/g, 'v')
    .replace(/ng/g, 'n')
    .replace(/ee|y/g, 'i')
    .replace(/oo/g, 'u')
    .replace(/([a-z])\1/g, '$1');
}

/** The entries whose names hold `query`, the ones that start with it first. */
export function findNames<T extends { names: readonly string[] }>(query: string, all: readonly T[]): T[] {
  const q = fold(query);
  if (!q) return [...all];
  const rank = (e: T) => Math.min(...e.names.map((n) => { const at = fold(n).indexOf(q); return at < 0 ? 9 : at ? 1 : 0; }));
  return all.map((e) => ({ e, r: rank(e) })).filter((x) => x.r < 9).sort((a, b) => a.r - b.r).map((x) => x.e);
}
