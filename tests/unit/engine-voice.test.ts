import { describe, expect, it } from 'vitest';
import { rms, trackFreq } from '../../pipeline/audio/dsp';
import { findCycles, firingRate } from '../../pipeline/audio/cycles';
import { random } from '../../src/core/audio';
import takes from '../../src/core/engine-takes.json';
import { EngineVoice, type Take } from '../../src/core/engine-voice';
import { engineLevel } from '../../src/core/ride-sound';

const SR = 48000;
/** A thumper from `lo` to `hi` firings a second and back, and where each knock falls. */
function thumper(seconds: number, lo: number, hi: number) {
  const x = new Float32Array(seconds * SR), knocks: number[] = [];
  let phase = 0;
  for (let i = 0; i < x.length; i++) {
    const t = i / SR, f = lo + (hi - lo) * (1 - Math.abs(1 - (2 * t) / seconds));
    if ((phase += f / SR) >= 1) {
      phase -= 1;
      knocks.push(i);
    }
    const since = phase / f;
    x[i] = Math.exp(-since * 60) * (Math.sin(2 * Math.PI * 130 * since) + 0.5 * Math.sin(2 * Math.PI * 370 * since));
  }
  return { x, knocks };
}

describe('the engine voice', () => {
  const { x } = thumper(6, 14, 50);
  const runs = findCycles(x, SR, firingRate(x, SR, 11, 60), 1, [[0.3, 2.9, true], [3.1, 5.6, false]]);
  const lines = (open: boolean) => runs.filter((r) => r.open === open).map(({ at }) => [at[0], ...at.slice(1).map((b, i) => b - at[i])]);
  const take: Take = { pull: lines(true), lift: lines(false) };

  it('finds every cycle of a recording that revs up and down', () => {
    for (const run of [...take.pull, ...take.lift]) {
      expect(run.length).toBeGreaterThan(60);
      for (let i = 2; i < run.length; i++) expect(Math.abs(run[i] / run[i - 1] - 1)).toBeLessThan(0.1); // none skipped or halved
    }
  });

  it('turns at the revs it is told, evenly loud, and stops', () => {
    const voice = new EngineVoice(x, SR, take, random(1)), out = new Float32Array(2 * SR);
    for (const [rpm, load] of [[3600, 1], [4800, 0], [4800, 0.5]]) {
      for (let i = 0; i + 128 <= out.length; i += 128) voice.process(out.subarray(i, i + 128), rpm, load);
      const f = trackFreq(out.subarray(SR / 2), SR, rpm / 120 - 6, rpm / 120 + 6, 0.1, 0.5);
      for (const v of f) expect(Math.abs(v - rpm / 120)).toBeLessThan(0.7);
      const parts = [0.5, 0.9, 1.3, 1.7].map((t) => rms(out.subarray(t * SR, (t + 0.25) * SR)));
      expect(Math.max(...parts) / Math.min(...parts)).toBeLessThan(1.4);
    }
    voice.process(out, 0, 0);
    expect(rms(out)).toBe(0);
  });

  it('has real cycles from idle to flat out, pulling and running down', () => {
    for (const runs of [takes.scooter.pull, takes.scooter.lift]) {
      const rpm = runs.flatMap((r) => r.slice(1)).map((n) => (120 * SR) / n).sort((a, b) => a - b);
      expect(rpm[0]).toBeLessThan(1800);
      expect(rpm[rpm.length - 1]).toBeGreaterThan(7050);
      for (let i = 1; i < rpm.length; i++) expect(rpm[i] / rpm[i - 1]).toBeLessThan(1.25); // the widest gap is where the clutch bites
    }
  });

  it('is louder with revs and with load', () => {
    expect(engineLevel(7050, 1, 1650, 7050)).toBeCloseTo(1);
    expect(engineLevel(1650, 0, 1650, 7050)).toBeCloseTo(0.25, 1);
    expect(engineLevel(5000, 1, 1650, 7050)).toBeGreaterThan(engineLevel(5000, 0, 1650, 7050));
  });
});
