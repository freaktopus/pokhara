// The old man's bagh-chal: iterative-deepening alpha-beta over bitboards with a transposition table. The levels differ
// in how far he looks, how often he plays the second-best move and how many goats he spares, never by cheating.
import { GOATS, HAND, JUMPS, STEPS, TO_WIN, key, play, moves, type Move, type Position, type Side } from './rules.ts';

export type Level = 1 | 2 | 3;
export interface Strength {
  /** Moves he looks ahead at most, and positions he looks at before he must decide. */
  depth: number;
  nodes: number;
  /** He picks at random among moves within this much of the best (a goat is worth 1000). */
  slack: number;
  /** How often he plays without thinking: any move that isn't plainly losing a goat or missing one. */
  whim: number;
  /** How often his tiger lets a goat go that it could take, as one does with a beginner. */
  spare: number;
}
/** How he plays each side: the goats are much the harder one to play, so his tigers are the gentler. */
export const LEVELS: Record<Level, Record<Side, Strength>> = {
  1: { goat: { depth: 2, nodes: 20_000, slack: 120, whim: 0.3, spare: 0 }, tiger: { depth: 1, nodes: 20_000, slack: 300, whim: 0.5, spare: 0.85 } },
  2: { goat: { depth: 4, nodes: 120_000, slack: 25, whim: 0.05, spare: 0 }, tiger: { depth: 4, nodes: 120_000, slack: 25, whim: 0.05, spare: 0.3 } },
  3: { goat: { depth: 24, nodes: 1_500_000, slack: 0, whim: 0, spare: 0 }, tiger: { depth: 24, nodes: 1_500_000, slack: 0, whim: 0, spare: 0 } },
};

const WIN = 100_000;
const FULL = (1 << 25) - 1;
const BITS = 19;
const SIZE = 1 << BITS;
const keyA = new Int32Array(SIZE), keyB = new Int32Array(SIZE), value = new Int32Array(SIZE), info = new Int32Array(SIZE); // info: depth, bound, best move
const STEP_MASK = STEPS.map((s) => s.reduce((m, p) => m | (1 << p), 0));
const PLY = 64;
const stack = Array.from({ length: PLY }, () => new Int32Array(200)), order = Array.from({ length: PLY }, () => new Int32Array(200));
const history = new Int32Array(2 * 26 * 25);

function bits(n: number): number {
  n -= (n >> 1) & 0x55555555;
  n = (n & 0x33333333) + ((n >> 2) & 0x33333333);
  return (((n + (n >> 4)) & 0x0f0f0f0f) * 0x01010101) >> 24;
}

/** How good a position is for the tigers. */
export function judge(goats: number, tigers: number, hand: number, taken: number): number {
  const full = goats | tigers;
  const free = FULL & ~full;
  let score = taken * 1000;
  let threats = 0;
  let stuck = 0;
  let room = 0;
  for (let t = tigers; t; t &= t - 1) {
    const p = 31 - Math.clz32(t & -t);
    const steps = bits(STEP_MASK[p] & free);
    let jumps = 0;
    for (const [over, to] of JUMPS[p]) if ((goats >> over) & 1 && (free >> to) & 1) jumps++;
    threats += jumps;
    room += steps;
    if (!steps && !jumps) stuck++;
  }
  // Points no tiger can walk to: a goat there is safe for good, and shutting them off is how the goats win.
  let reach = tigers;
  for (let grow = tigers; grow; ) {
    let next = 0;
    for (let t = grow; t; t &= t - 1) next |= STEP_MASK[31 - Math.clz32(t & -t)];
    grow = next & free & ~reach;
    reach |= grow;
  }
  const shut = bits(free & ~reach);
  score += threats * 60 + room * 9 - stuck * 260 - shut * 90;
  // Goats on the rim can't be jumped from most sides.
  score -= bits(goats & 0x1f8c63f) * 14;
  if (hand) score += (hand - GOATS / 2) * 3;
  return score;
}

let nodes = 0;
let limit = 0;
let deadline = Infinity;
let banned: ReadonlySet<number> = new Set();
const OUT = Symbol('out of time');

function negamax(goats: number, tigers: number, hand: number, taken: number, tiger: number, depth: number, alpha: number, beta: number, ply: number): number {
  if (++nodes > limit || ((nodes & 4095) === 0 && performance.now() > deadline)) throw OUT;
  if (taken >= TO_WIN) return tiger ? WIN - ply : ply - WIN;
  if (depth <= 0) {
    // Never stop in the middle of an exchange: a tiger to move with a goat to take is worth that goat.
    const v = judge(goats, tigers, hand, taken);
    if (tiger) {
      if (blocked(goats, tigers)) return ply - WIN;
      return v + (canTake(goats, tigers) ? 700 : 0);
    }
    return -v;
  }
  const a = goats | (tiger << 25) | ((taken & 7) << 26), b = tigers | (hand << 25);
  let slot = Math.imul(a, 0x9e3779b1) ^ Math.imul(b, 0x85ebca6b);
  slot = (slot ^ (slot >>> 15)) & (SIZE - 1);
  let first = -1;
  if (keyA[slot] === a && keyB[slot] === b) {
    const i = info[slot];
    first = i >>> 12;
    if ((i & 0xff) >= depth) {
      const v = value[slot], bound = (i >> 8) & 3;
      if (bound === 0 || (bound === 1 && v >= beta) || (bound === 2 && v <= alpha)) return v;
    }
  }
  const list = stack[ply];
  const rank = order[ply];
  const n = generate(goats, tigers, hand, tiger, list);
  if (!n) return tiger ? ply - WIN : 0;
  for (let k = 0; k < n; k++) {
    const m = list[k];
    rank[k] = m === first ? 1 << 30 : (m >= 1 << 12 ? 1 << 29 : 0) + history[tiger * 650 + (m & 0xfff)];
  }
  let best = -Infinity;
  let bestMove = -1;
  const low = alpha;
  for (let k = 0; k < n; k++) {
    let j = k;
    for (let i = k + 1; i < n; i++) if (rank[i] > rank[j]) j = i;
    const m = list[j];
    list[j] = list[k];
    rank[j] = rank[k];
    const over = (m >> 12) - 1, from = Math.floor((m & 0xfff) / 25), to = (m & 0xfff) % 25;
    let g = goats, t = tigers;
    if (tiger) {
      t ^= (1 << from) | (1 << to);
      if (over >= 0) g ^= 1 << over;
    } else g ^= from === HAND ? 1 << to : (1 << from) | (1 << to);
    if (ply === 0 && !hand && banned.has(g * 2 ** 26 + t * 2 + (tiger ? 0 : 1))) continue;
    const h = from === HAND ? hand - 1 : hand, c = over >= 0 ? taken + 1 : taken;
    // Later moves are first looked at shallower and with a closed window.
    let v: number;
    if (k > 4 && depth > 2 && over < 0) {
      v = -negamax(g, t, h, c, tiger ^ 1, depth - 2, -alpha - 1, -alpha, ply + 1);
      if (v > alpha) v = -negamax(g, t, h, c, tiger ^ 1, depth - 1, -beta, -alpha, ply + 1);
    } else v = -negamax(g, t, h, c, tiger ^ 1, depth - 1, -beta, -alpha, ply + 1);
    if (v > best) {
      best = v;
      bestMove = m;
      if (v > alpha) alpha = v;
      if (alpha >= beta) {
        history[tiger * 650 + (m & 0xfff)] += depth * depth;
        break;
      }
    }
  }
  if (bestMove < 0) return 0; // every move brings back an earlier position: even
  if (Math.abs(best) < WIN - 200) {
    keyA[slot] = a;
    keyB[slot] = b;
    value[slot] = best;
    info[slot] = (bestMove << 12) | ((best >= beta ? 1 : best <= low ? 2 : 0) << 8) | Math.min(depth, 255);
  }
  return best;
}

/** Moves as from * 25 + to, plus (over + 1) << 12 for a jump. */
function generate(goats: number, tigers: number, hand: number, tiger: number, out: Int32Array): number {
  let n = 0;
  const free = FULL & ~(goats | tigers);
  if (!tiger && hand) {
    for (let f = free; f; f &= f - 1) out[n++] = HAND * 25 + 31 - Math.clz32(f & -f);
    return n;
  }
  for (let s = tiger ? tigers : goats; s; s &= s - 1) {
    const p = 31 - Math.clz32(s & -s);
    if (tiger) for (const [over, to] of JUMPS[p]) if ((goats >> over) & 1 && (free >> to) & 1) out[n++] = (p * 25 + to) | ((over + 1) << 12);
    for (let f = STEP_MASK[p] & free; f; f &= f - 1) out[n++] = p * 25 + 31 - Math.clz32(f & -f);
  }
  return n;
}

function canTake(goats: number, tigers: number): boolean {
  const free = FULL & ~(goats | tigers);
  for (let t = tigers; t; t &= t - 1) for (const [over, to] of JUMPS[31 - Math.clz32(t & -t)]) if ((goats >> over) & 1 && (free >> to) & 1) return true;
  return false;
}

function blocked(goats: number, tigers: number): boolean {
  const free = FULL & ~(goats | tigers);
  for (let t = tigers; t; t &= t - 1) if (STEP_MASK[31 - Math.clz32(t & -t)] & free) return false;
  return !canTake(goats, tigers);
}

const inner = (at: Readonly<Position>, depth: number, alpha: number, beta: number) =>
  negamax(at.goats, at.tigers, at.hand, at.taken, at.turn === 'tiger' ? 1 : 0, depth, alpha, beta, 1);

export interface Thought {
  move: Move;
  /** For the player to move; ±WIN near a forced end. */
  score: number;
  depth: number;
  nodes: number;
}

/**
 * The move to play. `seen` are the positions that may not come back; `rng` gives 0–1; `ms` caps the thinking on a
 * slow machine.
 */
export function think(at: Readonly<Position>, seen: ReadonlySet<number>, s: Strength, rng: () => number, ms = 2500): Thought | null {
  let options = moves(at).filter((m) => at.hand > 0 || !seen.has(key(play(at, m))));
  if (!options.length) return null;
  const calm = options.filter((m) => m.over < 0);
  if (calm.length && calm.length < options.length && rng() < s.spare) options = calm;
  banned = seen;
  nodes = 0;
  limit = s.nodes;
  deadline = performance.now() + ms;
  history.fill(0);
  keyA.fill(0);
  keyB.fill(0);
  let scored = options.map((move) => ({ move, v: 0 }));
  let depth = 0;
  try {
    for (let d = 1; d <= s.depth; d++) {
      const next: typeof scored = [];
      let alpha = -Infinity;
      for (const { move } of scored) {
        // With slack every near-best move needs its true worth, so the window stays open by that much.
        const v = -inner(play(at, move), d - 1, -WIN * 2, -(alpha - s.slack - 1));
        next.push({ move, v });
        alpha = Math.max(alpha, v);
      }
      scored = next.sort((x, y) => y.v - x.v);
      depth = d;
      if (Math.abs(scored[0].v) > WIN - 200) break; // the end is in sight
    }
  } catch (e) {
    if (e !== OUT) throw e;
  }
  const best = scored[0].v;
  let pool = scored.filter((x) => x.v >= best - s.slack);
  if (s.whim && rng() < s.whim) pool = scored.filter((x) => x.v >= best - 600); // careless, but no goat for free
  // Among equals the openings vary.
  const pick = pool[Math.floor(rng() * pool.length)] ?? scored[0];
  return { move: pick.move, score: pick.v, depth, nodes };
}

