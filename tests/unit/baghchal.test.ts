import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { random } from '../../src/core/audio';
import { GOATS, HAND, JUMPS, QUIET, START, STEPS, has, legal, make, moves, newGame, trapped, undo, type Game } from '../../src/core/games/baghchal/rules';
import { LEVELS, think } from '../../src/core/games/baghchal/search';

// Random games played by these rules, which the server's (engine/server/src/baghchal.rs) must agree with move by move:
// per game its moves [from, to], how many moves were legal before each, and the result. Delete the file to remake it.
const FIXTURE = new URL('../../engine/server/tests/baghchal-games.json', import.meta.url);
interface Played {
  moves: [number, number][];
  legal: number[];
  result: string;
}
function randomGame(seed: number): Played {
  const rng = random(seed), g = newGame(), out: Played = { moves: [], legal: [], result: '' };
  while (!g.result) {
    const all = legal(g), takes = all.filter((m) => m.over >= 0);
    // Goats of different care: some games end by five taken, some by a trap, some even.
    const pool = takes.length && rng() < (seed % 4) / 4 ? takes : all.filter((m) => m.over < 0 || seed % 4 > 0);
    const m = (pool.length ? pool : all)[Math.floor(rng() * (pool.length || all.length))];
    out.legal.push(all.length);
    out.moves.push([m.from, m.to]);
    make(g, m.from, m.to);
  }
  out.result = g.result;
  return out;
}

const at = (goats: number[], tigers: number[], turn: 'goat' | 'tiger', hand = 0, taken = 0): Game => ({
  ...newGame(),
  at: { goats: goats.reduce((s, p) => s | (1 << p), 0), tigers: tigers.reduce((s, p) => s | (1 << p), 0), hand, taken, turn },
});

describe('bagh-chal', () => {
  it('has the board’s lines: 8 ways from the middle, 3 from a corner, 4 from a point without diagonals', () => {
    expect(STEPS[12]).toHaveLength(8);
    expect(STEPS[0]).toHaveLength(3);
    expect(STEPS[7]).toHaveLength(4);
    expect(STEPS[1]).toHaveLength(3);
    expect(JUMPS[0].map(([o, t]) => [o, t])).toEqual([[1, 2], [5, 10], [6, 12]]);
    for (let p = 0; p < 25; p++) for (const q of STEPS[p]) expect(STEPS[q]).toContain(p);
  });

  it('starts with tigers in the corners and a goat to place on any of 21 points', () => {
    const g = newGame();
    expect([0, 4, 20, 24].every((p) => has(g.at.tigers, p))).toBe(true);
    expect(legal(g)).toHaveLength(21);
    expect(make(g, HAND, 0)).toBe(false); // a tiger stands there
    expect(make(g, HAND, 12)).toBe(true);
    expect(g.at.turn).toBe('tiger');
  });

  it('lets a tiger jump a goat while goats are still being placed, one at a time, and never two in a row', () => {
    const g = newGame();
    make(g, HAND, 1);
    expect(legal(g).some((m) => m.from === 0 && m.to === 2 && m.over === 1)).toBe(true);
    make(g, 0, 2);
    expect(g.at.taken).toBe(1);
    expect(g.at.turn).toBe('goat');
    expect(legal(at([1, 2], [0], 'tiger')).some((m) => m.over >= 0)).toBe(false); // no jumping two goats
    expect(legal(at([], [0, 1], 'tiger')).some((m) => m.over >= 0)).toBe(false); // nor a tiger
  });

  it('keeps placed goats still until the last is down', () => {
    expect(legal(at([12], [0, 4, 20, 24], 'goat', 3)).every((m) => m.from === HAND)).toBe(true);
    expect(legal(at([12], [0, 4, 20, 24], 'goat')).every((m) => m.from === 12)).toBe(true);
  });

  it('gives the tigers the game at five goats, and the goats the game when no tiger can move', () => {
    const five = at([1, 7], [0], 'tiger', 0, 4);
    expect(make(five, 0, 2)).toBe(true);
    expect(five.result).toBe('tiger');
    // One tiger in the corner: its three ways and the three jumps behind them shut.
    const shut = at([1, 5, 6, 2, 10, 13], [0], 'goat');
    expect(trapped(shut.at, 0)).toBe(false); // 6 can still be jumped, to 12
    expect(make(shut, 13, 12)).toBe(true);
    expect(shut.result).toBe('goat');
  });

  it('refuses a move that brings back an earlier position once every goat is down', () => {
    const g = at([12], [0, 24], 'goat');
    g.seen.add(-1); // (the position before the first move isn't recorded for a hand-made board)
    make(g, 12, 13);
    make(g, 0, 1);
    make(g, 13, 12);
    make(g, 1, 0);
    expect(legal(g).some((m) => m.from === 12 && m.to === 13)).toBe(false);
    expect(make(g, 12, 13)).toBe(false);
    expect(make(g, 12, 7)).toBe(true);
  });

  it('takes moves back exactly', () => {
    const g = newGame();
    for (const [a, b] of [[HAND, 1], [0, 2], [HAND, 12]]) make(g, a, b);
    const back = undo(g, 2);
    expect(back.log).toHaveLength(1);
    expect(back.at).toEqual({ ...START, goats: 2, hand: GOATS - 1, turn: 'tiger' });
  });

  it('always ends, with the same result as the server’s fixture', () => {
    if (!existsSync(FIXTURE)) writeFileSync(FIXTURE, JSON.stringify(Array.from({ length: 24 }, (_, k) => randomGame(k + 1))));
    const games = JSON.parse(readFileSync(FIXTURE, 'utf8')) as Played[];
    expect(new Set(games.map((g) => g.result))).toContain('tiger');
    for (const played of games) {
      const g = newGame();
      played.moves.forEach(([a, b], i) => {
        expect(legal(g)).toHaveLength(played.legal[i]);
        expect(make(g, a, b)).toBe(true);
      });
      expect(g.result).toBe(played.result);
      expect(g.quiet).toBeLessThanOrEqual(QUIET);
    }
  });
});

describe('the old man', () => {
  it('takes a goat left hanging and saves one of his own', () => {
    const tiger = think(at([1, 12, 13], [0, 24], 'tiger', 10).at, new Set(), LEVELS[3].tiger, random(1))!;
    expect(tiger.move.over).toBeGreaterThanOrEqual(0);
    // The tiger in the corner threatens 6 over to 12: he fills the point behind it.
    const g = at([6], [0, 4, 20, 24], 'goat', 19);
    const m = think(g.at, g.seen, LEVELS[2].goat, () => 0.5, 60_000)!.move;
    make(g, m.from, m.to);
    expect(moves(g.at).some((x) => x.over === 6 && x.from === 0)).toBe(false);
  });

  it('spares a goat when he is asked to, but never when nothing else can move', () => {
    const g = at([1, 12, 13], [0, 24], 'tiger', 10), kind = { ...LEVELS[1].tiger, spare: 1 };
    for (let k = 0; k < 20; k++) expect(think(g.at, new Set(), kind, random(k))!.move.over).toBe(-1);
    // Shut in but for one jump: 0 over 1 to 2.
    const only = at([1, 5, 6, 10, 12], [0], 'tiger', 3);
    expect(think(only.at, new Set(), kind, random(1))!.move).toMatchObject({ from: 0, over: 1, to: 2 });
  });

  it('sees the last goat that wins, and never offers a repeated position', () => {
    const shut = at([1, 5, 6, 2, 10, 13], [0], 'goat');
    expect(think(shut.at, shut.seen, LEVELS[1].goat, () => 0.99)!.move).toMatchObject({ from: 13, to: 12 });
    const g = at([12], [0, 24], 'goat');
    for (const m of moves(g.at).slice(1)) g.seen.add(playKey(g, m.from, m.to));
    const only = legal(g);
    expect(only).toHaveLength(1);
    expect(think(g.at, g.seen, LEVELS[2].goat, random(3))!.move).toEqual(only[0]);
  });

  it('gets stronger with each level', () => {
    // Quick games on a tenth of the nodes: tests/perf/baghchal.mjs plays them at full strength.
    const wins = (goat: 1 | 2 | 3, tiger: 1 | 2 | 3) => {
      let n = 0;
      for (let k = 0; k < 4; k++) {
        const g = newGame(), rng = random(50 + k);
        while (!g.result) {
          const s = LEVELS[g.at.turn === 'goat' ? goat : tiger][g.at.turn], m = think(g.at, g.seen, { ...s, nodes: s.nodes / 30 }, rng, 60_000)!.move;
          make(g, m.from, m.to);
        }
        if (g.result === 'goat') n++;
      }
      return n;
    };
    expect(wins(3, 1)).toBe(4);
    expect(wins(1, 3)).toBe(0);
  }, 60_000);
});

function playKey(g: Game, from: number, to: number): number {
  const copy: Game = { ...g, at: { ...g.at }, seen: new Set(), log: [] };
  make(copy, from, to);
  return [...copy.seen][0];
}
