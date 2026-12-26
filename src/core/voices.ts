// Voices of the street (spec S10): while the player walks or rides slowly past the shops, now and then a shopkeeper
// calls out or a passer-by says something, in Nepali. The lines are content/voices.json, pre-rendered with the Ampixa
// Nepali TTS by pipeline/voices/characters.py into public/voices/<id>.mp3; each plays from where its speaker stands
// (a Web Audio panner, quieter with distance) at the landing page's effects level. The named characters at their places
// (characters.ts) speak through the same single voice, with their words shown over them.

import data from '../../content/voices.json';
import { random } from './audio';
import { CAST, EARSHOT, GREET, NAMES, NEWCOMER, SAID, createChatter, createFigures, createPicker, gesture, idOf, partOfDay, type Said, type Tag } from './characters';
import type { SocialEngine } from './social';
import './characters.css';

export type { Tag } from './characters';

/** Shopkeepers stand at a shopfront; passers-by are anywhere in town. */
export type Where = 'shop' | 'street';
export interface Line {
  id: string;
  who: string;
  ne: string;
  en: string;
  where: Where;
}

const ROLES = data.voices as Record<string, { where: string }>;
export const LINES: readonly Line[] = data.lines.map((l) => ({ ...l, where: ROLES[l.who].where as Where }));

export const SLOW = 3; // m/s: faster than this, nobody gets a word in
export const GAP: readonly [number, number] = [8, 20]; // seconds from one line to the next
export const SETTLE: readonly [number, number] = [2, 5]; // seconds after slowing down before the first
const RECENT = 4; // a line doesn't come back until this many others have been said
const SHOP_RANGE = 14; // m to the nearest shopfront
const MET = 'saptara-met-people'; // set once a player's first minutes are over
const TOWN_RANGE = 40; // m to the nearest house: passers-by only in town

/**
 * When a line is said and which: on a seeded clock, `GAP` apart, a moment after the player slows down, never one
 * of the last few again. Call `take` every frame with the time in seconds; frames apart don't matter, so a slow
 * computer hears the same.
 */
export function createVoiceScheduler(seed: number, lines: readonly { where: Where }[] = LINES) {
  const rng = random(seed);
  const recent: number[] = [];
  let next = 0, away = true;
  return {
    /**
     * The index of the line to say now, or -1. `slow`: the player walks or rides slowly enough to be spoken to.
     * `near(where)` says whether such a speaker is close; it's only asked when a line is due.
     */
    take(now: number, slow: boolean, near: (where: Where) => boolean): number {
      if (!slow) {
        away = true;
        return -1;
      }
      if (away) next = Math.max(next, now + SETTLE[0] + rng() * (SETTLE[1] - SETTLE[0])); // just slowed down: a moment first
      away = false;
      if (now < next) return -1;
      const shop = near('shop'), street = near('street');
      const fits = (i: number) => (lines[i].where === 'shop' ? shop : street);
      let pool = lines.map((_, i) => i).filter((i) => fits(i) && !recent.includes(i));
      if (!pool.length) pool = lines.map((_, i) => i).filter((i) => fits(i) && i !== recent[recent.length - 1]);
      if (!pool.length) {
        next = now + 1; // nobody near: look again in a second
        return -1;
      }
      const pick = pool[Math.floor(rng() * pool.length)];
      recent.push(pick);
      if (recent.length > RECENT) recent.shift();
      next = now + GAP[0] + rng() * (GAP[1] - GAP[0]);
      return pick;
    },
  };
}

/**
 * The point on the house outlines (closed x, z rings) nearest to (x, z) within `range` metres, into `out` as
 * [x, z]; returns its distance, or Infinity if none is that close.
 */
export function nearestWall(outlines: ArrayLike<number>[], x: number, z: number, range: number, out: Float64Array): number {
  let best = range * range;
  let found = false;
  for (const o of outlines) {
    const ox = o[0] - x, oz = o[1] - z;
    if (ox * ox + oz * oz > (range + 80) ** 2) continue; // a far house: no wall of it can be in range
    const n = o.length >> 1;
    for (let i = 0, j = n - 1; i < n; j = i++) {
      const ax = o[2 * j], az = o[2 * j + 1], dx = o[2 * i] - ax, dz = o[2 * i + 1] - az;
      const t = Math.min(1, Math.max(0, ((x - ax) * dx + (z - az) * dz) / (dx * dx + dz * dz || 1)));
      const px = ax + t * dx, pz = az + t * dz, d = (px - x) ** 2 + (pz - z) ** 2;
      if (d < best) {
        best = d;
        out[0] = px;
        out[1] = pz;
        found = true;
      }
    }
  }
  return found ? Math.sqrt(best) : Infinity;
}

export interface Voices {
  /** The houses' outlines (x, z rings in the state's metres): where the shops are. */
  buildings(outlines: ArrayLike<number>[]): void;
  /** Called every frame with the engine's state (x, y, z, speed, heading, vehicle). */
  update(state: ArrayLike<number>): void;
  /** Silent while the map is open or the landing page shows; `resume` reads the settings again. */
  pause(): void;
  resume(output: AudioNode | null): void;
  /**
   * A character (an id from content/characters.json, or null for whoever is nearest) says a line of this kind. False if
   * they don't: too far away, someone is already talking, or everything that fits was said a moment ago. Safe to call as
   * often as things happen.
   */
  speak(character: string | null, tag: Tag): boolean;
  /**
   * Stands the characters in the city, `place` turning [longitude, latitude] into its metres. Returns the element their
   * words show in, and the engine for whoever draws the other players (createFigures).
   */
  cast<E extends SocialEngine>(lang: 'en' | 'ne', place: (at: [number, number]) => [number, number], m: E): { el: HTMLElement; engine: E };
  /** The hour of the day (0-24) for greetings; midday until set. */
  hour: number;
  readonly speaking: boolean;
  /** Set while someone else has the floor (host.ts): nobody starts a line. */
  hushed: boolean;
}

export function createVoices(seed = 20261127): Voices {
  const schedule = createVoiceScheduler(seed);
  const rng = random(seed ^ 0x5eed);
  const buffers = new Map<string, Promise<AudioBuffer | null>>();
  const wall = new Float64Array(2), at = new Float64Array(3); // the nearest wall; the speaker's place (x, y, z)
  let ctx: BaseAudioContext | null = null, panner: PannerNode | null = null;
  let houses: ArrayLike<number>[] = [], speaking: AudioBufferSourceNode | null = null;
  let busy = false; // a line is loading or playing: one at a time, even when a download is slow
  let hushed = false;
  let paused = true, muted = false, visit = 0, frame = 0, scanned = -1, wallAt = Infinity;
  let px = 0, py = 0, pz = 0, heading = 0;

  const pick = createPicker(seed ^ 0xca57);
  const newcomer = !recall();
  const chatter = createChatter(seed ^ 0xc4a7, newcomer);
  const subtitle = document.createElement('p'), name = document.createElement('b'), words = document.createElement('span'), meaning = document.createElement('span');
  subtitle.className = 'said gloss';
  subtitle.hidden = true;
  words.lang = 'ne';
  meaning.lang = 'en';
  subtitle.append(name, words, meaning);
  let places: [number, number][] = [], figures: ReturnType<typeof createFigures> | null = null, lang: 'en' | 'ne' = 'en', hour = 12;
  let who = -1, away = Infinity; // the nearest character and their distance, metres
  let talker = -1, hands = 0; // the character whose words are shown (or just their name), and their gesture
  let company = -1; // the character whose lines are loaded
  let played = 0, last = 0; // seconds of play, for the newcomer's lines
  let quiet = 0, hiding = 0; // timers: the end of a line without sound; the subtitle's last moment

  function recall(): boolean {
    try {
      return !!localStorage.getItem(MET);
    } catch {
      return true; // no storage: don't treat every visit as the first
    }
  }

  /** Finds the character nearest to the player. */
  function look(): void {
    who = -1;
    away = Infinity;
    for (let i = 0; i < places.length; i++) {
      const d = Math.hypot(places[i][0] - px, places[i][1] - pz);
      if (d < away) {
        away = d;
        who = i;
      }
    }
  }

  /** The plate over character `i`: their name, with what they say if they are talking. */
  function show(i: number, line?: Said): void {
    clearTimeout(hiding);
    talker = i;
    hands = line ? gesture(line) : 0;
    name.textContent = CAST[i].name[lang];
    words.textContent = line?.ne ?? ''; // what is heard, in its own words, and for an English player what it means
    meaning.textContent = (lang === 'en' && line?.en) || '';
  }
  function hide(after: number): void {
    clearTimeout(hiding);
    hiding = window.setTimeout(() => {
      talker = -1;
      hands = 0;
    }, after);
  }

  /** Keeps the plate over its character's head, inside the screen; someone off it speaks from the edge on their side. */
  function follow(): void {
    const i = talker >= 0 ? talker : away < NAMES ? who : -1;
    const talking = talker >= 0;
    let on = i >= 0 && !!figures!.heads[3 * i + 2], x = 0, y = 0;
    if (on) {
      x = figures!.heads[3 * i];
      y = figures!.heads[3 * i + 1];
      if (!talking) on = x > 0 && x < innerWidth && y > 0 && y < innerHeight;
    } else if (talking) {
      x = (places[i][0] - px) * Math.cos(heading) - (places[i][1] - pz) * Math.sin(heading) < 0 ? 0 : innerWidth;
      y = innerHeight * 0.6;
    }
    subtitle.hidden = !on && !talking;
    if (subtitle.hidden) return;
    if (!talking && name.textContent !== CAST[i].name[lang]) name.textContent = CAST[i].name[lang];
    if (!talking && words.textContent) words.textContent = meaning.textContent = '';
    if (talking) {
      const edge = Math.min(innerWidth / 2, subtitle.offsetWidth / 2 + 12); // the whole plate stays on the screen
      x = Math.min(innerWidth - edge, Math.max(edge, x));
      y = Math.min(innerHeight * 0.72, Math.max(110, y));
    }
    subtitle.style.transform = `translate(${x.toFixed(1)}px, ${y.toFixed(1)}px) translate(-50%, -100%)`;
  }

  /** Whoever is talking stops, mid-word. */
  function hush(): void {
    visit++;
    speaking?.stop();
    speaking = null;
    busy = false;
    clearTimeout(quiet);
    clearTimeout(hiding);
    talker = -1;
    hands = 0;
    subtitle.hidden = true;
  }

  function speak(character: string | null, tag: Tag): boolean {
    if (paused || busy || hushed) return false;
    const i = character === null ? who : CAST.findIndex((c) => c.id === character);
    const place = places[i];
    if (i < 0 || !place || Math.hypot(place[0] - px, place[1] - pz) > EARSHOT) return false;
    const line = pick(CAST[i].id, tag, performance.now() / 1000, partOfDay(hour));
    if (!line) return false;
    at[0] = place[0];
    at[1] = py + 1.6;
    at[2] = place[1];
    busy = true;
    void say(line, i, line);
    return true;
  }

  /** How long the words of a line take to read, ms. */
  const reading = (line: Said) => 1200 + 60 * (line.ne.length + (lang === 'en' ? line.en.length : 0));

  /** Fetches what the character close by may say, so they answer at once; the last one's lines are let go. */
  function meet(who: number): void {
    if (who === company) return;
    company = who;
    for (const l of SAID) {
      if (l.who !== CAST[who].id) buffers.delete(l.id);
      else if (!l.silent) void load(l.id);
    }
  }

  function load(id: string): Promise<AudioBuffer | null> {
    let b = buffers.get(id);
    if (!b) {
      b = fetch(`${import.meta.env.BASE_URL}voices/${id}.mp3`)
        .then((r) => (r.ok ? r.arrayBuffer() : Promise.reject(new Error(`${id}: HTTP ${r.status}`))))
        .then((bytes) => ctx!.decodeAudioData(bytes))
        .catch(() => null); // a missing line just isn't said
      buffers.set(id, b);
    }
    return b;
  }

  /** Points the panner at the speaker from where the player is now (the listener stays at the origin, facing -z). */
  function aim(when: number): void {
    const dx = at[0] - px, dz = at[2] - pz, c = Math.cos(heading), s = Math.sin(heading);
    panner!.positionX.setTargetAtTime(dx * c - dz * s, when, 0.05);
    panner!.positionY.setTargetAtTime(at[1] - py - 1.6, when, 0.05);
    panner!.positionZ.setTargetAtTime(dx * s + dz * c, when, 0.05);
  }

  async function say(line: { id: string }, i = -1, shown?: Said): Promise<void> {
    const current = visit;
    const buffer = muted || !ctx || shown?.silent ? null : await load(line.id);
    if (current !== visit) return;
    if (shown) show(i, shown);
    if (!buffer || !ctx) {
      // Sound off, a line without a recording, or a file that didn't come: a character's words still show, long enough to read.
      if (!shown) busy = false;
      else quiet = window.setTimeout(() => ((busy = false), hide(0)), reading(shown));
      return;
    }
    const src = new AudioBufferSourceNode(ctx, { buffer });
    src.connect(panner!);
    src.onended = () => {
      src.disconnect();
      if (speaking !== src) return; // stopped by a pause: that already freed the voice
      speaking = null;
      busy = false;
      if (shown) hide(Math.max(700, reading(shown) - buffer.duration * 1000)); // the eye takes a little longer than the ear
    };
    speaking = src;
    panner!.refDistance = shown ? 12 : 4; // a named person speaks up for whoever they greet from across the street
    aim(ctx.currentTime);
    src.start();
  }

  // Whether a speaker of each kind is close; the houses are searched at most once per frame.
  const near = (where: Where): boolean => {
    if (scanned !== frame) {
      scanned = frame;
      wallAt = nearestWall(houses, px, pz, TOWN_RANGE, wall);
    }
    return where === 'shop' ? wallAt <= SHOP_RANGE : wallAt <= TOWN_RANGE;
  };

  return {
    buildings(o) {
      houses = o;
    },
    update(st) {
      if (paused) return;
      frame++;
      px = st[0];
      py = st[1];
      pz = st[2];
      heading = st[4];
      const now = performance.now() / 1000;
      const before = played;
      played += Math.min(1, now - last);
      last = now;
      if (newcomer && before < NEWCOMER && played >= NEWCOMER) {
        try {
          localStorage.setItem(MET, '1');
        } catch {} // no storage: `recall` already said so
      }
      look();
      if (talker >= 0 && Math.hypot(at[0] - px, at[2] - pz) > EARSHOT) hush(); // the player rode off, or jumped across town
      if (figures) {
        follow();
        figures.turn(now * 1000, talker >= 0 ? talker : away < GREET ? who : -1, px, pz, hands);
      }
      if (away < EARSHOT && ctx && !muted) meet(who);
      if (speaking) return aim(ctx!.currentTime);
      if (busy || hushed) return;
      const tag = chatter.take(played, who, away, st[5] === 2 ? Infinity : Math.abs(st[3]), st[5] < 2);
      if (tag && speak(CAST[who].id, tag)) return;
      if (away < GREET || muted || !ctx) return; // in a character's company nobody else calls out
      const slow = Math.abs(st[3]) < SLOW && st[5] !== 2 && st[5] !== 4; // not riding fast, nor in the sky
      const i = schedule.take(now, slow, near);
      if (i < 0) return;
      const line = LINES[i];
      if (line.where === 'shop') {
        at[0] = wall[0]; // the shopkeeper at the shopfront
        at[2] = wall[1];
      } else {
        // A passer-by a few steps away, off to one side.
        const side = (rng() < 0.5 ? -1 : 1) * (0.5 + rng() * 1.4), d = 3 + rng() * 4, h = heading + side;
        at[0] = px - Math.sin(h) * d;
        at[2] = pz - Math.cos(h) * d;
      }
      at[1] = py + 1.5;
      busy = true;
      void say(line);
    },
    pause() {
      if (paused) return;
      paused = true;
      hush();
    },
    resume(output) {
      paused = false;
      last = performance.now() / 1000;
      muted = !output;
      if (!output) return;
      if (!panner) {
        ctx = output.context;
        panner = new PannerNode(ctx, { panningModel: 'HRTF', distanceModel: 'inverse', refDistance: 4, rolloffFactor: 1, maxDistance: 60 });
        panner.connect(output);
      }
    },
    speak,
    cast(l, place, m) {
      lang = l;
      places = CAST.map((c) => place(c.at));
      const f = (figures = createFigures(m, places));
      return { el: subtitle, engine: f.engine };
    },
    get hour() {
      return hour;
    },
    set hour(h) {
      hour = h;
    },
    get hushed() {
      return hushed;
    },
    set hushed(on) {
      hushed = on;
    },
    get speaking() {
      return !!speaking;
    },
  };
}
