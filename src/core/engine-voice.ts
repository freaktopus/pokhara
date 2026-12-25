// An engine played from a real recording of it revving up and down, cycle by cycle (two turns of the crank each).
//
// The recording is never looped or pitched far: the voice follows it from one cycle to the next for as long as its
// revs suit, and joins it somewhere else, between two knocks, when they don't. So each knock is one that was
// recorded at those revs, no two seconds are the same, and the exhaust keeps its own ring at any speed. The pulls and
// the overruns are two such voices that knock together; the throttle blends them. The cycles were found by
// pipeline/audio/cycles.ts. This file runs in the audio thread (engine-voice.worklet.ts): nothing here allocates.

/** A recorded engine's cycles, in samples at 48 kHz: each run is where its first cycle starts, then every cycle's length. */
export interface Take {
  pull: readonly (readonly number[])[];
  lift: readonly (readonly number[])[];
}

const NEAR = 0.035; // how far a cycle may be stretched to the revs asked for: under a semitone's half, unheard

class Layer {
  readonly at: Float64Array;
  readonly len: Float64Array;
  /** Whether the next cycle carries straight on from this one. */
  private readonly on: Uint8Array;
  private readonly order: Int32Array;
  private readonly random: () => number;
  now = 0;
  next = 0;

  constructor(runs: readonly (readonly number[])[], scale: number, random: () => number) {
    this.random = random;
    const n = runs.reduce((s, r) => s + r.length - 1, 0);
    this.at = new Float64Array(n);
    this.len = new Float64Array(n);
    this.on = new Uint8Array(n);
    let k = 0;
    for (const [first, ...lengths] of runs) {
      let at = first * scale;
      lengths.forEach((len, i) => {
        this.at[k] = at;
        this.len[k] = len * scale;
        this.on[k++] = i < lengths.length - 1 ? 1 : 0;
        at += len * scale;
      });
    }
    this.order = Int32Array.from({ length: n }, (_, i) => i).sort((a, b) => this.len[a] - this.len[b]);
  }

  /** Goes on to the next cycle, and picks the one after it for a cycle `len` samples long. */
  step(len: number): void {
    this.now = this.next;
    const n = this.now + 1;
    if (this.on[this.now] && Math.abs(this.len[n] / len - 1) < NEAR) this.next = n;
    else this.join(len);
  }

  /** Any of the cycles with nearly these revs, but not one just heard. */
  join(len: number): void {
    const { order } = this, n = order.length;
    let lo = 0, hi = n;
    while (lo < hi) {
      const mid = (lo + hi) >> 1;
      if (this.len[order[mid]] < len) lo = mid + 1;
      else hi = mid;
    }
    const off = (i: number) => (i < 0 || i >= n ? Infinity : Math.abs(this.len[order[i]] / len - 1));
    for (lo = hi; hi - lo < 24; ) {
      const below = off(lo - 1), above = off(hi);
      if (Math.min(below, above) > (hi - lo < 5 ? 1e9 : NEAR * 0.6)) break;
      if (below < above) lo--;
      else hi++;
    }
    for (let tries = 0; tries < 4; tries++) {
      this.next = order[lo + Math.floor(this.random() * (hi - lo))];
      if (Math.abs(this.next - this.now) > 3) return;
    }
  }
}

export class EngineVoice {
  private readonly x: Float32Array;
  private readonly hz: number;
  private readonly pull: Layer;
  private readonly lift: Layer;
  private readonly random: () => number;
  private phase = 1; // through the cycle now playing
  private beat = 1; // and how much quicker than the revs it goes

  /** `x` is the recording at `hz` samples a second. */
  constructor(x: Float32Array, hz: number, take: Take, random: () => number) {
    this.x = x;
    this.hz = hz;
    this.random = random;
    this.pull = new Layer(take.pull, hz / 48000, random);
    this.lift = new Layer(take.lift, hz / 48000, random);
  }

  /** Fills `out` at `rpm`, with the throttle's `load` (0 shut, 1 open); silence for an engine that doesn't turn. */
  process(out: Float32Array, rpm: number, load: number): void {
    if (rpm < 200) {
      out.fill(0);
      this.phase = 1;
      return;
    }
    const { x, pull, lift } = this, len = (120 * this.hz) / rpm, uneven = 0.09 * Math.min(1, Math.max(0, (3000 - rpm) / 1200));
    let p = this.phase;
    for (let i = 0; i < out.length; i++) {
      if (p >= 1) {
        p %= 1;
        pull.step(len);
        lift.step(len);
        this.beat = 1 + uneven * (this.random() - 0.5); // no small engine idles like a clock
      }
      const w = p * p * (3 - 2 * p);
      let v = 0;
      if (load > 0.001) v += load * this.read(x, pull, p, w);
      if (load < 0.999) v += (1 - load) * this.read(x, lift, p, w);
      out[i] = v;
      p += this.beat / len;
    }
    this.phase = p;
  }

  private read(x: Float32Array, l: Layer, p: number, w: number): number {
    const a = l.at[l.now] + p * l.len[l.now], i = Math.floor(a), now = x[i] + (x[i + 1] - x[i]) * (a - i);
    if (l.next === l.now + 1) return now; // the recording simply goes on
    const b = l.at[l.next] - (1 - p) * l.len[l.next], j = Math.floor(b);
    return now * (1 - w) + (x[j] + (x[j + 1] - x[j]) * (b - j)) * w;
  }
}
