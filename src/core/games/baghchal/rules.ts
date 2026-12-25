// Bagh-chal's rules (docs/specs/place-games.md): four tigers from the corners, twenty goats placed one a turn, tigers
// moving and jumping from the first turn. Five goats taken: the tigers win. No tiger able to move: the goats win.
// Once every goat is down a move may not bring back a position that has already been.
// engine/server/src/baghchal.rs is the same rules for the server; tests/unit/baghchal.test.ts and its Rust twin play
// the games in content-free fixtures through both.

/** Points 0–24, row by row. A set of points is a 25-bit number. */
export type Side = 'goat' | 'tiger';
export type Result = Side | 'draw';

export interface Position {
  goats: number;
  tigers: number;
  /** Goats still to be placed. */
  hand: number;
  taken: number;
  turn: Side;
}

/** `from` is HAND for a goat being placed; `over` is the goat a tiger jumps, or -1. */
export interface Move {
  from: number;
  to: number;
  over: number;
}

export const HAND = 25;
export const GOATS = 20;
export const TO_WIN = 5;
/** Moves in a row without a goat placed or taken before the game is called even. */
export const QUIET = 80;

export const START: Readonly<Position> = { goats: 0, tigers: (1 << 0) | (1 << 4) | (1 << 20) | (1 << 24), hand: GOATS, taken: 0, turn: 'goat' };

/** The points one step along a line from each point, and the jumps from it as [over, to] pairs. */
export const STEPS: readonly (readonly number[])[] = Array.from({ length: 25 }, (_, p) => around(p).map(([x, y]) => p + x + y * 5));
export const JUMPS: readonly (readonly (readonly [number, number])[])[] = Array.from({ length: 25 }, (_, p) =>
  around(p).filter(([x, y]) => inside((p % 5) + 2 * x, Math.floor(p / 5) + 2 * y)).map(([x, y]) => [p + x + y * 5, p + 2 * (x + y * 5)] as const),
);

function inside(x: number, y: number): boolean {
  return x >= 0 && x < 5 && y >= 0 && y < 5;
}
function around(p: number): [number, number][] {
  const out: [number, number][] = [];
  for (let y = -1; y <= 1; y++) {
    for (let x = -1; x <= 1; x++) {
      // Every point has its row and column; every other one has the diagonals too.
      if ((x || y) && (!x || !y || p % 2 === 0) && inside((p % 5) + x, Math.floor(p / 5) + y)) out.push([x, y]);
    }
  }
  return out;
}

export const has = (set: number, p: number) => ((set >> p) & 1) === 1;

export function moves(at: Readonly<Position>): Move[] {
  const out: Move[] = [];
  const full = at.goats | at.tigers;
  if (at.turn === 'goat' && at.hand) {
    for (let p = 0; p < 25; p++) if (!has(full, p)) out.push({ from: HAND, to: p, over: -1 });
    return out;
  }
  const mine = at.turn === 'goat' ? at.goats : at.tigers;
  for (let p = 0; p < 25; p++) {
    if (!has(mine, p)) continue;
    if (at.turn === 'tiger') for (const [over, to] of JUMPS[p]) if (has(at.goats, over) && !has(full, to)) out.push({ from: p, to, over });
    for (const to of STEPS[p]) if (!has(full, to)) out.push({ from: p, to, over: -1 });
  }
  return out;
}

export function play(at: Readonly<Position>, m: Move): Position {
  const next: Position = { ...at, turn: at.turn === 'goat' ? 'tiger' : 'goat' };
  if (m.from === HAND) {
    next.goats |= 1 << m.to;
    next.hand--;
  } else if (at.turn === 'goat') {
    next.goats ^= (1 << m.from) | (1 << m.to);
  } else {
    next.tigers ^= (1 << m.from) | (1 << m.to);
    if (m.over >= 0) {
      next.goats ^= 1 << m.over;
      next.taken++;
    }
  }
  return next;
}

/** One number for a position with every goat placed; it can't recur across a capture, so `taken` isn't in it. */
export const key = (at: Readonly<Position>) => (at.goats * 2 ** 26 + at.tigers * 2) + (at.turn === 'tiger' ? 1 : 0);

export const trapped = (at: Readonly<Position>, tiger: number): boolean => {
  const full = at.goats | at.tigers;
  return STEPS[tiger].every((p) => has(full, p)) && JUMPS[tiger].every(([over, to]) => !has(at.goats, over) || has(full, to));
};

export interface Game {
  at: Position;
  /** Positions already seen since the last goat was placed or taken. */
  seen: Set<number>;
  quiet: number;
  log: Move[];
  result: Result | null;
}

export const newGame = (): Game => ({ at: { ...START }, seen: new Set(), quiet: 0, log: [], result: null });

/** The moves the player to move may make: the board's, less those that bring back an earlier position. */
export function legal(g: Game): Move[] {
  if (g.result) return [];
  const all = moves(g.at);
  return g.at.hand ? all : all.filter((m) => !g.seen.has(key(play(g.at, m))));
}

/** Plays `from` → `to`; false (and nothing changed) when that isn't a legal move. */
export function make(g: Game, from: number, to: number): boolean {
  const m = legal(g).find((x) => x.from === from && x.to === to);
  if (!m) return false;
  g.at = play(g.at, m);
  g.log.push(m);
  if (m.from === HAND || m.over >= 0) {
    g.seen.clear();
    g.quiet = 0;
  } else g.quiet++;
  if (!g.at.hand) g.seen.add(key(g.at));
  if (g.at.taken >= TO_WIN) g.result = 'tiger';
  else if (g.at.turn === 'tiger' && !moves(g.at).length) g.result = 'goat';
  else if (g.quiet >= QUIET || !legal(g).length) g.result = 'draw';
  return true;
}

/** The same game with its last `n` moves taken back. */
export function undo(g: Game, n: number): Game {
  const back = newGame();
  for (const m of g.log.slice(0, Math.max(0, g.log.length - n))) make(back, m.from, m.to);
  return back;
}
