// The old man against himself: how strong each level is, and how even the sides are.
// Usage: node tests/perf/baghchal.mjs [games per pairing] [node budget scale]
import { newGame, make } from '../../src/core/games/baghchal/rules.ts';
import { LEVELS, think } from '../../src/core/games/baghchal/search.ts';
import { random } from '../../src/core/audio.ts';
const n = Number(process.argv[2] ?? 10), scale = Number(process.argv[3] ?? 1);
function match(goat, tiger, seed) {
  const rng = random(seed), g = newGame();
  let slow = 0, deep = 0, thinks = 0;
  while (!g.result) {
    const level = g.at.turn === 'goat' ? goat : tiger;
    const l = level && LEVELS[level][g.at.turn], s = l ? { ...l, nodes: l.nodes * scale } : { depth: 1, nodes: 1000, slack: 1e6, whim: 0, spare: 0 }; // 0: any move
    const t = performance.now(), m = think(g.at, g.seen, s, rng, 60_000);
    slow = Math.max(slow, performance.now() - t);
    if (level === 3) (deep += m.depth), thinks++;
    make(g, m.move.from, m.move.to);
  }
  return { result: g.result, plies: g.log.length, taken: g.at.taken, slow, deep: thinks ? deep / thinks : 0 };
}
const pairs = process.argv[4] ? [process.argv[4].split('v').map(Number)] : [[1, 0], [0, 1], [1, 1], [2, 1], [1, 2], [2, 2], [3, 1], [1, 3], [3, 2], [2, 3], [3, 3]];
for (const [goat, tiger] of pairs) {
  const r = Array.from({ length: n }, (_, k) => match(goat, tiger, 1000 + k * 7919 + goat * 31 + tiger));
  const c = (x) => r.filter((g) => g.result === x).length, mean = (f) => (r.reduce((a, g) => a + f(g), 0) / n).toFixed(1);
  console.log(`goats L${goat} v tigers L${tiger}: goats ${c('goat')}, tigers ${c('tiger')}, even ${c('draw')} · ${mean((g) => g.plies)} moves · ${mean((g) => g.taken)} taken · slowest move ${Math.round(Math.max(...r.map((g) => g.slow)))} ms${goat === 3 || tiger === 3 ? ` · L3 looks ${mean((g) => g.deep)} deep` : ''}`);
}
