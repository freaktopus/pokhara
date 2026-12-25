// The city's people (content/characters.json): who stands where, what each says and when. The lines are rendered with
// Ampixa's Nepali TTS by pipeline/voices/characters.py. This module only decides; voices.ts plays and shows the line,
// so a character and a passer-by never talk over each other.

import data from '../../content/characters.json';
import { random } from './audio';
import type { SocialEngine } from './social';

export type When = 'morning' | 'evening' | 'night';
/** What sets a line off. The games being played call `game:…`, `win` and `lose`; the rest is described in the content file. */
export type Tag = 'hello' | 'first' | 'next' | 'hint' | 'secret' | 'tease' | 'idle' | 'fast' | 'land' | 'wave' | 'win' | 'lose' | 'game:momo' | 'game:baghchal' | 'game:kite';
export interface Said {
  id: string;
  who: string;
  tag: Tag;
  when?: When;
  ne: string;
  en: string;
  /** Words only: no take of it was clear enough to be heard. */
  silent?: true;
}
export interface Character {
  id: string;
  name: { en: string; ne: string };
  /** [longitude, latitude] of their place, and the compass bearing they face, degrees. */
  at: [number, number];
  facing: number;
  /** Which of the street's people they look like (engine/game/src/figure.rs `dress`). */
  look: number;
}

export const CAST = data.characters as unknown as readonly Character[];
export const SAID = data.lines as readonly Said[];

/** The part of the day a greeting is for, from the hour (0-24); undefined in the middle of the day. */
export function partOfDay(hour: number): When | undefined {
  if (hour < 4 || hour >= 19.5) return 'night';
  if (hour < 10) return 'morning';
  return hour >= 16.5 ? 'evening' : undefined;
}

export const AGAIN = 120; // seconds before anyone may repeat a line, even if it's the only one that fits

/** Who can be heard. The others speak in words only; these never do, or they would go silent in the middle of a talk. */
const VOICED = new Set(SAID.filter((l) => !l.silent).map((l) => l.who));

/** Which line of a kind a character says: the ones said least come first, in a seeded order, none twice within `AGAIN` seconds. */
export function createPicker(seed: number, lines: readonly Said[] = SAID) {
  const rng = random(seed);
  const times = new Map<Said, [count: number, last: number]>();
  return (who: string, tag: Tag, now: number, when?: When): Said | undefined => {
    let pool = lines.filter((l) => l.who === who && l.tag === tag && !(l.silent && VOICED.has(who)) && (!l.when || l.when === when) && now - (times.get(l)?.[1] ?? -Infinity) >= AGAIN);
    const count = (l: Said) => times.get(l)?.[0] ?? 0;
    const least = Math.min(...pool.map(count));
    pool = pool.filter((l) => count(l) === least);
    const timely = pool.filter((l) => l.when); // "up this early?" before a plain hello
    if (timely.length) pool = timely;
    const line = pool[Math.floor(rng() * pool.length)];
    if (line) times.set(line, [least + 1, now]);
    return line;
  };
}

export const EARSHOT = 40; // m: farther than this from a character, they aren't heard
export const NAMES = 30; // m: close enough to read who they are
export const GREET = 16; // m: close enough to be greeted and talked to
export const PASS = 18; // m: close enough to shout after a fast rider
export const FAST = 9; // m/s
export const PAUSE: readonly [number, number] = [12, 24]; // seconds between a character's remarks to someone who stays
export const REMARKS = 3; // then they let the player be, until the next visit
export const BACK = 240; // seconds away before a character greets again
export const NEWCOMER = 300; // seconds: the first minutes, with their own lines
const SHOUT = 45; // seconds between a character's shouts at fast riders
const CHAT: readonly Tag[] = ['hint', 'tease', 'idle', 'hint', 'secret'];

/**
 * What the character nearest to the player says of their own accord: a greeting on walking up, a few remarks if the
 * player stays, a shout at a fast rider. Call `take` every frame with the time in seconds; -1 for `who` when nobody is
 * near. `riding`: on the scooter or in the car.
 */
export function createChatter(seed: number, newcomer = false) {
  const rng = random(seed);
  const last = new Map<number, { seen: number; shout: number; said: number; next: number }>();
  const welcomed = new Set<number>();
  return {
    take(now: number, who: number, distance: number, speed: number, riding: boolean): Tag | undefined {
      if (who < 0 || distance > PASS) return;
      let c = last.get(who);
      if (!c) last.set(who, (c = { seen: -Infinity, shout: -Infinity, said: 0, next: 0 }));
      if (riding && speed > FAST) {
        if (now - c.shout < SHOUT) return;
        c.shout = now;
        return 'fast';
      }
      if (distance > GREET || speed > 3) return;
      const back = now - c.seen > BACK;
      c.seen = now;
      const wait = () => now + PAUSE[0] + rng() * (PAUSE[1] - PAUSE[0]);
      if (back) {
        c.said = 0;
        c.next = wait();
        return 'hello';
      }
      if (now < c.next || c.said >= REMARKS) return;
      c.said++;
      c.next = wait();
      if (newcomer && now < NEWCOMER && !welcomed.has(who)) {
        welcomed.add(who);
        return 'first';
      }
      if (newcomer && now < NEWCOMER && c.said === 2) return 'next'; // whom to meet after them
      return CHAT[Math.floor(rng() * CHAT.length)];
    },
  };
}

/** The engine's ids for them among the other players it draws (avatars.rs `NAMED`): above any player's and the games' people (games/host.ts `FOLK`); the last two digits are their look. */
export const NAMED = 10_000_000;
/** The engine's id of the character at `i`. */
export const idOf = (i: number): number => NAMED + i * 100 + CAST[i].look;
const TURN_MS = 100; // a new pose at most this often, as the other players' come
export const WAVE = 1, NAMASTE = 2, CHEER = 4; // social.ts's emotes
export const TALK = 5; // the engine's, for the city's people alone: a hand goes with the words
export const TALK_MS = 4000; // then they listen

/** What someone does with their hands while saying a line. */
export function gesture(line: Pick<Said, 'tag' | 'ne'>): number {
  if (line.ne.includes('नमस्ते')) return NAMASTE;
  return line.tag === 'hello' || line.tag === 'wave' || line.tag === 'fast' ? WAVE : line.tag === 'win' ? CHEER : 0;
}

/**
 * The cast as figures standing at their places (`at`, in the city's metres), among the other players: give `engine` to
 * whoever draws those (social.ts), so both show. Someone spoken to turns to the player and moves their hands.
 */
export function createFigures<E extends SocialEngine>(m: E, at: readonly [number, number][]) {
  const rows = new Float32Array(CAST.length * 8); // [id, x, y, z, heading, vehicle, speed, emote] each, as avatars.rs reads them
  const home = CAST.map((c) => (-c.facing * Math.PI) / 180);
  CAST.forEach((_, i) => rows.set([idOf(i), at[i][0], 0, at[i][1], home[i], 3, 0, 0], i * 8));
  const heads = new Float64Array(CAST.length * 3); // where each one's head is on screen, and whether it is
  let players: Float32Array = new Float32Array(0), sent = 0;
  const send = () => {
    const all = new Float32Array(players.length + rows.length);
    all.set(players);
    all.set(rows, players.length);
    m.set_others(all);
  };
  send();
  const mine = {
    set_others(r: Float32Array) {
      players = r;
      send();
    },
    others_on_screen() {
      const on = m.others_on_screen();
      for (let k = 0; k + 3 < on.length; k += 4) {
        if (on[k] < NAMED) continue;
        const i = Math.floor((on[k] - NAMED) / 100) * 3;
        for (let j = 0; j < 3; j++) heads[i + j] = on[k + 1 + j];
        on[k + 3] = 0; // not a player: no player's name tag
      }
      return on;
    },
  };
  return {
    heads,
    engine: Object.create(m, Object.getOwnPropertyDescriptors(mine)) as E, // the rest is the engine's own
    /** Every frame: `who` (or nobody, -1) looks at the player at (x, z) and does `emote`; the others go back to how they stood. */
    turn(now: number, who: number, x: number, z: number, emote: number): void {
      if (now - sent < TURN_MS) return;
      let moved = false;
      for (let i = 0; i < CAST.length; i++) {
        const k = i * 8, to = i === who ? Math.atan2(rows[k + 1] - x, rows[k + 3] - z) : home[i];
        const by = Math.atan2(Math.sin(to - rows[k + 4]), Math.cos(to - rows[k + 4])); // the short way round
        const hands = i === who ? emote : 0;
        if (Math.abs(by) < 0.02 && rows[k + 7] === hands) continue;
        rows[k + 4] += Math.max(-0.16, Math.min(0.16, by * 0.5)); // about a quarter turn a second
        rows[k + 7] = hands;
        moved = true;
      }
      if (!moved) return;
      sent = now;
      send();
    },
  };
}
