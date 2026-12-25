import { describe, expect, it } from 'vitest';
import { flatten, seam, seamless, trackFreq } from '../../pipeline/audio/dsp';

const SR = 8000;
/** A tone whose frequency follows `f(t)` (Hz), with a few harmonics like an engine's. */
const sweep = (seconds: number, f: (t: number) => number) => {
  const x = new Float32Array(Math.round(seconds * SR));
  let phase = 0;
  for (let i = 0; i < x.length; i++) {
    phase += (2 * Math.PI * f(i / SR)) / SR;
    x[i] = 0.5 * Math.sin(phase) + 0.25 * Math.sin(2 * phase) + 0.1 * Math.sin(3 * phase);
  }
  return x;
};

describe('engine loops from recordings', () => {
  it('tracks a line and a loudness beat', () => {
    const f = trackFreq(sweep(2, () => 110), SR, 90, 130);
    for (const v of f) expect(v).toBeCloseTo(110, 0);
    // A single's bangs: short bursts 7 times a second.
    const bangs = new Float32Array(2 * SR);
    for (let i = 0; i < bangs.length; i++) bangs[i] = ((i / SR) * 7) % 1 < 0.15 ? Math.sin(i * 0.7) : 0;
    for (const v of trackFreq(bangs, SR, 5, 9, 0.05, 0.6, true)) expect(v).toBeCloseTo(7, 0);
  });

  it('holds a climbing engine at one pitch', () => {
    const rising = sweep(2, (t) => 100 + 20 * t); // 100 → 140 Hz
    const track = trackFreq(rising, SR, 80, 160, 0.05, 0.25);
    const [steady] = flatten([rising], SR, track, 0.05, 0.125, 120);
    const after = trackFreq(steady.subarray(SR * 0.2, steady.length - SR * 0.2), SR, 80, 160, 0.05, 0.25);
    for (const v of after) expect(Math.abs(v - 120)).toBeLessThan(2);
  });

  it('cuts a loop whose end runs into its start without a click', () => {
    const x = sweep(1.5, () => 100);
    const raw = x.slice(0, 1020); // 12.75 cycles: a plain cut clicks
    expect(seam(raw).wrap).toBeGreaterThan(seam(raw).inside * 2);
    const y = seamless(x, 1020, 200);
    expect(y.length).toBe(1020);
    expect(seam(y).wrap).toBeLessThanOrEqual(seam(y).inside);
    // Noise-like beds blend by equal power: the seam neither dips nor bumps.
    let s = 1;
    const noise = Float32Array.from({ length: 4000 }, () => ((s = (s * 16807) % 2147483647) / 2147483647) * 2 - 1);
    const bed = seamless(noise, 3000, 800, true);
    const level = (a: Float32Array) => Math.sqrt(a.reduce((m, v) => m + v * v, 0) / a.length);
    expect(level(bed.subarray(2200, 3000)) / level(bed.subarray(0, 2200))).toBeGreaterThan(0.85);
    expect(level(bed.subarray(2200, 3000)) / level(bed.subarray(0, 2200))).toBeLessThan(1.15);
    expect(() => seamless(x, x.length, 10)).toThrow();
  });
});
