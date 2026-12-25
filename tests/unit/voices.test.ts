import { existsSync, statSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import data from '../../content/voices.json';
import { GAP, LINES, SETTLE, createVoiceScheduler, nearestWall, type Where } from '../../src/core/voices';

/** Ten minutes of frames at 30 fps with the player always slow; every line said, as [time, index]. */
function run(seed: number, near: (w: Where) => boolean = () => true, minutes = 10): [number, number][] {
  const s = createVoiceScheduler(seed);
  const said: [number, number][] = [];
  for (let t = 0; t < minutes * 60; t += 1 / 30) {
    const i = s.take(t, true, near);
    if (i >= 0) said.push([t, i]);
  }
  return said;
}

describe('when shopkeepers and passers-by speak', () => {
  it('is the same every time for a seed, and different for another', () => {
    expect(run(7)).toEqual(run(7));
    expect(run(7)).not.toEqual(run(8));
  });

  it('waits a moment after the player slows down, then leaves a gap between lines', () => {
    const said = run(3);
    expect(said[0][0]).toBeGreaterThanOrEqual(SETTLE[0]);
    expect(said[0][0]).toBeLessThanOrEqual(SETTLE[1] + 0.1);
    for (let k = 1; k < said.length; k++) {
      const gap = said[k][0] - said[k - 1][0];
      expect(gap).toBeGreaterThanOrEqual(GAP[0]);
      expect(gap).toBeLessThanOrEqual(GAP[1] + 0.1);
    }
    expect(said.length).toBeGreaterThan(20); // ~10 min / ~14 s
    expect(said.length).toBeLessThan(80); // occasional, not spammy
  });

  it('never says a line again until four others have been said', () => {
    const said = run(11).map(([, i]) => i);
    for (let k = 1; k < said.length; k++) expect(said.slice(Math.max(0, k - 4), k)).not.toContain(said[k]);
  });

  it('says only what fits: passers-by away from shops, nobody out of town', () => {
    const street = run(5, (w) => w === 'street');
    expect(street.length).toBeGreaterThan(0);
    for (const [, i] of street) expect(LINES[i].where).toBe('street');
    expect(run(5, () => false)).toEqual([]);
  });

  it('only looks for speakers when a line is due', () => {
    const s = createVoiceScheduler(1);
    let asked = 0;
    for (let t = 0; t < SETTLE[0]; t += 1 / 30) s.take(t, true, () => (asked++, true));
    expect(asked).toBe(0);
  });

  it('keeps to the same clock on a slow computer', () => {
    const s = createVoiceScheduler(3);
    const said: number[] = [];
    for (let t = 0; t < 600; t += 1.5) if (s.take(t, true, () => true) >= 0) said.push(t); // 0.7 frames a second
    expect(said.length).toBeGreaterThan(20);
    expect(said[0]).toBeLessThanOrEqual(SETTLE[1] + 1.5);
  });

  it('waits again after the player has been riding fast', () => {
    const s = createVoiceScheduler(2);
    let t = 0;
    for (; s.take(t, true, () => true) < 0; t += 1 / 30);
    // Fast for a minute, then slow again: no line straight away.
    for (const end = t + 60; t < end; t += 1 / 30) expect(s.take(t, false, () => true)).toBe(-1);
    expect(s.take(t, true, () => true)).toBe(-1);
    let next = t;
    for (; s.take(next, true, () => true) < 0; next += 1 / 30);
    expect(next - t).toBeGreaterThanOrEqual(SETTLE[0]);
  });
});

describe('the nearest shopfront', () => {
  const house = Float32Array.from([0, 0, 10, 0, 10, 10, 0, 10]); // a 10 m square

  it('finds the point on the nearest wall', () => {
    const at = new Float64Array(2);
    expect(nearestWall([house], 5, -4, 14, at)).toBeCloseTo(4);
    expect([at[0], at[1]]).toEqual([5, 0]);
  });

  it('finds nothing beyond the range', () => {
    expect(nearestWall([house], 5, -30, 14, new Float64Array(2))).toBe(Infinity);
  });
});

describe('content/voices.json', () => {
  it('has short, unique lines, each with a role and a rendered file of a few KB', () => {
    expect(LINES.length).toBeGreaterThanOrEqual(25);
    expect(new Set(LINES.map((l) => l.id)).size).toBe(LINES.length);
    const roles = data.voices as Record<string, unknown>;
    for (const l of LINES) {
      expect(roles[l.who]).toBeDefined();
      expect(l.ne.length).toBeLessThan(40);
      expect(l.en).toBeTruthy();
      const file = `public/voices/${l.id}.mp3`;
      expect(existsSync(file), file).toBe(true);
      expect(statSync(file).size).toBeLessThan(16 * 1024);
    }
    expect(LINES.some((l) => l.where === 'shop') && LINES.some((l) => l.where === 'street')).toBe(true);
  });
});
