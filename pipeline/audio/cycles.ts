// Finds every working cycle (two turns of the crank) in a recording of an engine that revs up and down, so the game
// can follow the real recording cycle by cycle at any revs (src/core/engine-voice.ts) instead of looping a short
// piece at the wrong pitch. Pure functions on Float32Arrays, checked by tests/unit/engine-voice.test.ts.
import { fft } from './dsp.ts';

const HOP = 0.025; // seconds between two readings of the rate
const WIN = 0.35; // and the stretch each one looks at

/** `x` low-passed and thinned to about `rate` samples a second. */
function thin(x: Float32Array, sr: number, rate: number): { y: Float32Array; hz: number } {
  const step = Math.max(1, Math.round(sr / rate)), half = step * 3, y = new Float32Array(Math.floor(x.length / step));
  const w = Float64Array.from({ length: 2 * half + 1 }, (_, i) => {
    const k = (i - half) / step;
    return (k === 0 ? 1 : Math.sin(Math.PI * k) / (Math.PI * k)) * (0.5 + 0.5 * Math.cos((Math.PI * (i - half)) / half));
  });
  const sum = w.reduce((a, b) => a + b, 0);
  for (let i = 0; i < y.length; i++) for (let j = 0; j < w.length; j++) y[i] += ((x[i * step + j - half] ?? 0) * w[j]) / sum;
  return { y, hz: sr / step };
}

/**
 * How often the engine fires (Hz) through the recording: the rate whose harmonics stand out most from the gaps between
 * them, followed without leaps. Returns the rate at any second.
 */
export function firingRate(x: Float32Array, sr: number, lo: number, hi: number): (t: number) => number {
  const { y, hz } = thin(x, sr, 6000), w = Math.round(WIN * hz), step = Math.round(HOP * hz);
  let n = 1;
  while (n < w * 8) n <<= 1;
  const rates: number[] = [];
  for (let f = lo; f <= hi; f *= 1.004) rates.push(f);
  const frames = Math.max(1, Math.floor((y.length - w) / step) + 1), m = rates.length, reach = 14;
  const re = new Float64Array(n), im = new Float64Array(n), back: Int16Array[] = [];
  let best = new Float64Array(m);
  for (let t = 0; t < frames; t++) {
    re.fill(0);
    im.fill(0);
    for (let i = 0; i < w; i++) re[i] = (y[t * step + i] ?? 0) * (0.5 - 0.5 * Math.cos((2 * Math.PI * i) / (w - 1)));
    fft(re, im);
    const level = Float64Array.from({ length: n / 2 }, (_, i) => 0.5 * Math.log(re[i] ** 2 + im[i] ** 2 + 1e-18));
    const floor = level.slice(Math.round((15 * n) / hz), Math.round((1200 * n) / hz)).sort();
    const usual = floor[floor.length >> 1];
    const at = (f: number) => {
      const p = Math.min(n / 2 - 2, (f * n) / hz), i = Math.floor(p);
      return level[i] + (level[i + 1] - level[i]) * (p - i) - usual;
    };
    const from = new Int16Array(m), next = new Float64Array(m);
    for (let i = 0; i < m; i++) {
      let score = 0;
      for (let k = 1; k <= 14; k++) score += (at(rates[i] * k) - (k < 14 ? 0.55 * at(rates[i] * (k + 0.5)) : 0)) * 0.9 ** (k - 1);
      let top = -Infinity;
      for (let d = -reach; d <= reach; d++) {
        const v = (best[i + d] ?? -Infinity) - (t ? 0.3 * Math.abs(d) : 0);
        if (v > top) [top, from[i]] = [v, i + d];
      }
      next[i] = top + score;
    }
    back.push(from);
    best = next;
  }
  const path = new Float64Array(frames);
  let i = best.indexOf(Math.max(...best));
  for (let t = frames - 1; t >= 0; t--) {
    path[t] = rates[i];
    i = back[t][i];
  }
  return (t) => {
    const p = Math.min(frames - 1, Math.max(0, (t - WIN / 2) / HOP)), j = Math.floor(p);
    return path[j] + ((path[j + 1] ?? path[j]) - path[j]) * (p - j);
  };
}

export interface Run {
  /** The throttle is open (pulling), or shut (the engine holding back). */
  open: boolean;
  /** Where each cycle starts, samples; the last one is where the run ends. */
  at: number[];
}

const POINTS = 96; // a cycle's shape, for comparing one with another

/**
 * The cycles inside each stretch (seconds) of the recording, `beats` firings to a cycle. They start at the same moment
 * of the engine's turn in every stretch, just before its loudest knock, so any cycle can follow any other.
 */
export function findCycles(x: Float32Array, sr: number, rate: (t: number) => number, beats: number, stretches: readonly (readonly [number, number, boolean])[]): Run[] {
  const { y, hz } = thin(x, sr, 3000);
  /** The low part of the sound from `at` over `len` (samples of y), as POINTS values of unit size. */
  const shape = (at: number, len: number) => {
    const s = new Float64Array(POINTS);
    let mean = 0, power = 0;
    for (let i = 0; i < POINTS; i++) {
      const p = at + ((i + 0.5) / POINTS) * len, j = Math.floor(p);
      mean += s[i] = ((y[j] ?? 0) * (1 - p + j) + (y[j + 1] ?? 0) * (p - j)) / POINTS;
      s[i] *= POINTS;
    }
    for (let i = 0; i < POINTS; i++) power += (s[i] -= mean) ** 2;
    const k = 1 / Math.sqrt(power + 1e-20);
    return s.map((v) => v * k);
  };
  const like = (a: Float64Array, b: Float64Array) => a.reduce((s, v, i) => s + v * b[i], 0);
  const period = (at: number) => (beats * hz) / rate(at / hz);
  /** The nudge within ±`reach` of a cycle that makes the shape there most like `ref`; big nudges have to earn it. */
  const nudge = (at: number, len: number, ref: Float64Array, reach: number) => {
    let top = -Infinity, best = 0;
    for (let d = -reach; d <= reach; d += 0.01) {
      const v = like(shape(at + d * len, len), ref) - 0.6 * (d / Math.max(reach, 0.05)) ** 2 * 0.2;
      if (v > top) [top, best] = [v, d];
    }
    return best * len;
  };
  // Each stretch on its own first: every cycle looks like the few before it.
  const runs = stretches.map(([from, to, open]) => {
    const at = [from * hz];
    let ref = shape(at[0], period(at[0]));
    while (true) {
      const last = at[at.length - 1], len = period(last), next = last + len;
      if (next + period(next) > to * hz) break;
      const found = next + nudge(next, period(next), ref, 0.08), now = shape(found, period(found));
      at.push(found);
      ref = ref.map((v, i) => 0.7 * v + 0.3 * now[i]);
    }
    return { open, at };
  });
  // Then all of them together: a stretch turns until it agrees with the others at the same revs, and every cycle
  // settles on what its neighbours in revs look like.
  const all = () => runs.flatMap((r, run) => r.at.map((at, i) => ({ run, i, at, len: period(at), s: shape(at, period(at)) })));
  const near = (set: ReturnType<typeof all>, len: number, not: (c: { run: number; i: number }) => boolean) => {
    const ref = new Float64Array(POINTS);
    let n = 0;
    for (const c of set) {
      if (Math.abs(Math.log(c.len / len)) > 0.05 || not(c)) continue;
      c.s.forEach((v, i) => (ref[i] += v));
      n++;
    }
    return n ? ref.map((v) => v / Math.sqrt(like(ref, ref) + 1e-20)) : null;
  };
  const order = runs.map((_, i) => i).sort((a, b) => runs[b].at.length - runs[a].at.length), done = [order[0]];
  for (const k of order.slice(1)) {
    const set = all(), score = new Float64Array(POINTS);
    for (const c of set) {
      if (c.run !== k) continue;
      const ref = near(set, c.len, (o) => !done.includes(o.run));
      if (ref) for (let d = 0; d < POINTS; d++) for (let i = 0; i < POINTS; i++) score[d] += c.s[(i + d) % POINTS] * ref[i];
    }
    let d = score.indexOf(Math.max(...score)) / POINTS;
    if (d > 0.5) d -= 1;
    runs[k].at = runs[k].at.map((at) => at + d * period(at));
    done.push(k);
  }
  for (let pass = 0; pass < 3; pass++) {
    const set = all();
    for (const c of set) {
      const ref = near(set, c.len, (o) => o.run === c.run && o.i === c.i);
      if (ref) runs[c.run].at[c.i] = c.at + nudge(c.at, c.len, ref, 0.04);
    }
  }
  // The start goes to the quietest moment before the knock, where a join is heard least.
  const loud = new Float64Array(POINTS);
  for (const c of all()) c.s.forEach((v, i) => (loud[i] += v * v));
  const calm = Float64Array.from(loud, (_, i) => Array.from({ length: 9 }, (_, j) => loud[(i + j - 4 + POINTS) % POINTS]).reduce((a, b) => a + b, 0));
  let start = calm.indexOf(Math.min(...calm)) / POINTS;
  if (start > 0.5) start -= 1;
  return runs.map((r) => ({ open: r.open, at: r.at.map((at) => Math.round((at + start * period(at)) * (sr / hz))).filter((at) => at > 0) }));
}
