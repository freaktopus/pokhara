import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { expect, test } from 'vitest';
import { HANDS, HIGH, HOLD, LOW, READS, STEPS, WIDE, newFlight, part, replay, speed, step, write, type Flight } from '../../src/core/games/changa/rules';

// Rounds flown by these rules, which the server's (engine/server/src/changa.rs) must agree with to the last kite.
// Delete the file and run this test to write it afresh.
const FIXTURE = new URL('../../engine/server/tests/changa-flights.json', import.meta.url);

type Hand = (f: Flight, i: number) => [number, number];
const at = (x: number, y: number): [number, number] => [
  Math.max(0, Math.min(STEPS - 1, Math.round(((x + WIDE) / (2 * WIDE)) * (STEPS - 1)))),
  Math.max(0, Math.min(STEPS - 1, Math.round(((y - LOW) / (HIGH - LOW)) * (STEPS - 1)))),
];
/** Never touches it. */
const idle: Hand = () => at(2, 13);
/** A small child: big circles, wherever. */
const circles: Hand = (_, i) => at(12 * Math.sin(i / 16), 17 + 8 * Math.cos(i / 16));
/** Goes over the most worn line to its far side and saws up and down. */
const saws: Hand = (f, i) => {
  const k = f.them.filter((k) => !k.out).sort((a, b) => b.wear - a.wear)[0];
  return k ? at(k.x + (k.hx > HANDS[0] ? -7 : 7), k.y + (i % 16 < 8 ? 9 : -6)) : at(0, 15);
};
function round(seed: number, hand: Hand, lost: number[] = []): { seed: number; log: string; cuts: number; losses: number; first: number } {
  const f = newFlight(seed);
  let log = '', first = 0;
  for (let i = 0; i < READS; i++) {
    const [x, y] = hand(f, i);
    log += write(x, y);
    for (let k = 0; k < HOLD; k++) {
      if (lost.includes(f.tick)) part(f);
      step(f, x, y, (who) => (first ||= who >= 0 ? f.tick / 60 : 0));
    }
  }
  return { seed, log, cuts: f.cuts, losses: f.losses, first };
}
const CUT = [700, 1501, 3002]; // ticks at which another player cuts the kite
const seeds = [1, 7, 99, 2026, 123456789, 4294967295];
const mean = (r: number[]) => r.reduce((a, b) => a + b, 0) / r.length;

test('a round flown again from its record is the same round', () => {
  if (!existsSync(FIXTURE)) writeFileSync(FIXTURE, JSON.stringify(seeds.slice(0, 6).map((s, i) => { const { first: _, ...r } = round(s, [idle, circles, saws][i % 3], i > 2 ? CUT : []); return { ...r, ...(i > 2 && { lost: CUT }) }; })) + '\n');
  for (const r of JSON.parse(readFileSync(FIXTURE, 'utf8')) as { seed: number; log: string; cuts: number; losses: number; lost?: number[] }[]) {
    const f = replay(r.seed, r.log, r.lost)!;
    expect([f.cuts, f.losses]).toEqual([r.cuts, r.losses]);
  }
  expect(replay(1, 'AA')).toBeNull();
  expect(replay(1, 'A!'.repeat(READS))).toBeNull();
});

test('a child waving the kite about cuts some, skill cuts more, and idling earns little', () => {
  const [none, some, many] = [idle, circles, saws].map((h) => seeds.map((s) => round(s, h)));
  const cuts = (r: typeof none) => mean(r.map((x) => x.cuts));
  console.log('cuts', [none, some, many].map(cuts), 'losses', [none, some, many].map((r) => mean(r.map((x) => x.losses))), 'first cut s', [some, many].map((r) => r.map((x) => +x.first.toFixed(1))));
  expect(cuts(none)).toBeLessThan(2);
  expect(cuts(some)).toBeGreaterThan(3);
  expect(cuts(many)).toBeGreaterThan(cuts(some) + 2);
  expect(Math.max(...some.map((r) => r.first))).toBeLessThan(12);
});

test('nothing leaves the sky or runs away', () => {
  const f = newFlight(5);
  for (let i = 0; i < READS * HOLD; i++) {
    step(f, i % 90 < 45 ? 0 : 63, i % 70 < 35 ? 0 : 63);
    for (const k of [f.me, ...f.them]) if (!k.out) {
      expect(Math.abs(k.x)).toBeLessThan(WIDE + 12);
      expect(speed(k)).toBeLessThan(60);
    }
  }
});
