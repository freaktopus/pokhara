// Changa's rules (docs/specs/place-games.md): one kite of yours, four of the neighbours', 75 seconds. Where two lines
// cross they rub, and the line whose kite moves faster lasts longer. engine/server/src/changa.rs is the same flight
// for the server, which flies a finished round again from its record to count it: every sum below is written in the
// same order there, and only with + - * / and sqrt, so both come to the same bits.

/** Ticks a second; the hand is read every HOLD ticks, so a round's record is READS pairs of characters. */
export const RATE = 60;
export const HOLD = 3;
export const READS = 1500;
export const ROUND = READS * HOLD;
/** The hand's steps across and up the sky. */
export const STEPS = 64;
/** The sky, metres from the eye's level straight ahead: half its width, its lowest and its highest. */
export const [WIDE, LOW, HIGH] = [34, 3, 31];
/** Where the player's own line starts: their hands. */
export const HANDS = [-9, -14] as const;
/** Rupees for each kite cut, and the most a round pays. */
export const PER_CUT = 2;
export const MOST = 30;

const DT = 1 / RATE;
/** Where the neighbours stand, when their first kites go up, and how much of its line is worn when it does. */
const NEIGHBOURS = [
  [22, 0, 0.35],
  [-31, 420, 0.1],
  [33, 900, 0],
  [-24, 1560, 0],
] as const;

export interface Kite {
  x: number;
  y: number;
  vx: number;
  vy: number;
  /** Where it is headed. */
  gx: number;
  gy: number;
  /** Where its line starts. */
  hx: number;
  hy: number;
  /** How worn its line is: at 1 it parts. */
  wear: number;
  /** Ticks until it is up again; 0 in the air. */
  out: number;
  /** The tick it next makes up its mind, whether it is after the player, and how briskly it flies. */
  turn: number;
  hunts: boolean;
  pace: number;
  /** Whether its line lies across the player's. */
  rubs: boolean;
}
export interface Flight {
  tick: number;
  seed: number;
  wind: number;
  gust: number;
  me: Kite;
  them: Kite[];
  cuts: number;
  losses: number;
}
/** What a tick brought: the neighbour whose kite was cut, or ME. */
export const ME = -1;

export const kite = (hx: number, hy: number): Kite => ({ x: hx, y: LOW, vx: 0, vy: 0, gx: 0, gy: 0, hx, hy, wear: 0, out: 0, turn: 0, hunts: false, pace: 3, rubs: false });

export function newFlight(seed: number): Flight {
  const me = kite(HANDS[0], HANDS[1]);
  [me.x, me.y] = [2, 13];
  const them = NEIGHBOURS.map(([hx, out, wear]) => ({ ...kite(hx, -2), out, wear }));
  // The first is already up, and drifts across the player's line by itself: something happens before anyone has read a word.
  Object.assign(them[0], { x: 14, y: 21, gx: 12, gy: 21, turn: 150 });
  return { tick: 0, seed: seed >>> 0 || 1, wind: 0, gust: 0, me, them, cuts: 0, losses: 0 };
}

/** The next of the round's chances: 0 to n − 1. */
function chance(f: Flight, n: number): number {
  let s = f.seed;
  s ^= s << 13;
  s ^= s >>> 17;
  s ^= s << 5;
  f.seed = s >>> 0;
  return f.seed % n;
}

function fly(k: Kite, pull: number, drag: number, reach: number, wind: number): void {
  let dx = k.gx - k.x, dy = k.gy - k.y;
  const d = Math.sqrt(dx * dx + dy * dy);
  if (d > reach) {
    dx = (dx * reach) / d;
    dy = (dy * reach) / d;
  }
  k.vx += (dx * pull - k.vx * drag + wind) * DT;
  k.vy += (dy * pull - k.vy * drag) * DT;
  k.x += k.vx * DT;
  k.y += k.vy * DT;
}
export const speed = (k: Kite) => Math.sqrt(k.vx * k.vx + k.vy * k.vy);

const turn = (ax: number, ay: number, bx: number, by: number, cx: number, cy: number) => (bx - ax) * (cy - ay) - (by - ay) * (cx - ax);
/** Whether two lines cross. */
export const cross = (a: Kite, b: Kite) =>
  turn(a.hx, a.hy, a.x, a.y, b.hx, b.hy) > 0 !== turn(a.hx, a.hy, a.x, a.y, b.x, b.y) > 0 && turn(b.hx, b.hy, b.x, b.y, a.hx, a.hy) > 0 !== turn(b.hx, b.hy, b.x, b.y, a.x, a.y) > 0;

/** Another player's line has parted the player's own; false if there was none up. */
export function part(f: Flight): boolean {
  if (f.me.out) return false;
  f.losses++;
  f.me.out = 120;
  return true;
}

/** One tick with the hand at step (hx, hy) of the sky. Calls `cut` for each line that parts. */
export function step(f: Flight, hx: number, hy: number, cut?: (who: number) => void): void {
  const { me, them } = f;
  if (f.tick % 120 === 0) f.gust = chance(f, 201) / 100 - 1;
  f.wind += (f.gust - f.wind) * 0.02;
  if (me.out > 0) {
    if (--me.out === 0) Object.assign(me, { x: 0, y: LOW, vx: 0, vy: 12, wear: 0 });
  } else {
    me.gx = (hx / (STEPS - 1)) * 2 * WIDE - WIDE;
    me.gy = LOW + (hy / (STEPS - 1)) * (HIGH - LOW);
    fly(me, 15, 4.4, 12, f.wind * 8);
  }
  for (const k of them) {
    if (k.out > 0) {
      if (--k.out === 0) Object.assign(k, { x: k.hx * 0.8, y: LOW, vx: 0, vy: 8, turn: f.tick });
      continue;
    }
    if (f.tick >= k.turn) {
      k.hunts = chance(f, 100) < Math.min(20 + f.cuts * 6, 75);
      k.gx = chance(f, 57) - 28;
      k.gy = 8 + chance(f, 21);
      k.pace = Math.min(3 + f.cuts * 0.35, 7);
      k.turn = f.tick + 90 + chance(f, 150);
    }
    if (k.hunts && me.out === 0) {
      // Over the player's kite and to the far side of it, so the lines cross.
      k.gx = me.x + (k.hx > 0 ? -7 : 7);
      k.gy = Math.min(me.y + 3, HIGH);
    }
    fly(k, k.pace, 3, 7, f.wind * 5);
  }
  let rubbed = false;
  for (let i = 0; i < them.length; i++) {
    const k = them[i];
    k.rubs = k.out === 0 && me.out === 0 && cross(me, k);
    if (!k.rubs) continue;
    rubbed = true;
    k.wear += (0.02 + Math.max(Math.min(speed(me), 22) - 5, 0) * 0.033) * DT;
    me.wear += (0.03 + Math.min(speed(k), 24) * 0.02) * DT;
    if (k.wear >= 1) {
      f.cuts++;
      Object.assign(k, { out: 240 + chance(f, 180), wear: 0, rubs: false });
      cut?.(i);
    } else if (me.wear >= 1) {
      f.losses++;
      me.out = 120;
      cut?.(ME);
    }
  }
  if (!rubbed) me.wear = Math.max(0, me.wear - 0.2 * DT);
  f.tick++;
}

// A round's record: where the hand was at each reading, a character across and a character up.
const CODE = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_';
export const write = (hx: number, hy: number) => CODE[hx] + CODE[hy];

/** Flies a finished round again from its record; null if it isn't one. `lost`: the ticks at which another player cut the kite. */
export function replay(seed: number, log: string, lost: readonly number[] = []): Flight | null {
  if (log.length !== READS * 2) return null;
  const f = newFlight(seed);
  for (let i = 0; i < READS; i++) {
    const hx = CODE.indexOf(log[i * 2]), hy = CODE.indexOf(log[i * 2 + 1]);
    if (hx < 0 || hy < 0) return null;
    for (let k = 0; k < HOLD; k++) {
      if (lost.includes(f.tick)) part(f);
      step(f, hx, hy);
    }
  }
  return f;
}
