// The sample maths behind build-audio.ts: find an engine's pitch, hold it steady, and cut seamless loops.
// Pure functions on Float32Arrays, so tests/unit/sound-loop.test.ts can check them without any audio files.

/** In-place radix-2 FFT (length a power of two). */
export function fft(re: Float64Array, im: Float64Array): void {
  const n = re.length;
  for (let i = 1, j = 0; i < n; i++) {
    let bit = n >> 1;
    for (; j & bit; bit >>= 1) j ^= bit;
    j ^= bit;
    if (i < j) {
      [re[i], re[j]] = [re[j], re[i]];
      [im[i], im[j]] = [im[j], im[i]];
    }
  }
  for (let len = 2; len <= n; len <<= 1) {
    const a = (-2 * Math.PI) / len, wr = Math.cos(a), wi = Math.sin(a);
    for (let i = 0; i < n; i += len) {
      let cr = 1, ci = 0;
      for (let k = 0; k < len / 2; k++) {
        const p = i + k, q = p + len / 2;
        const tr = re[q] * cr - im[q] * ci, ti = re[q] * ci + im[q] * cr;
        re[q] = re[p] - tr;
        im[q] = im[p] - ti;
        re[p] += tr;
        im[p] += ti;
        [cr, ci] = [cr * wr - ci * wi, cr * wi + ci * wr];
      }
    }
  }
}

/**
 * The frequency (Hz) of the strongest line between `lo` and `hi`, every `hop` seconds, each from a `win`-second
 * Hann window: an engine order or a propeller's blade tone. `envelope` tracks the beat of the loudness instead,
 * which suits a big single whose bangs are clearer than any one harmonic.
 */
export function trackFreq(x: Float32Array, sr: number, lo: number, hi: number, hop = 0.05, win = 0.5, envelope = false): Float64Array {
  let src = x, rate = sr;
  if (envelope) {
    // Rectify, smooth over 5 ms and keep 1000 values a second.
    const step = Math.round(sr / 1000), out = new Float32Array(Math.floor(x.length / step));
    for (let i = 0; i < out.length; i++) {
      let s = 0;
      for (let k = 0; k < step; k++) s += Math.abs(x[i * step + k]);
      out[i] = s / step;
    }
    src = out;
    rate = sr / step;
  }
  const w = Math.round(win * rate), h = hop * rate, frames = Math.max(1, Math.floor((src.length - w) / h) + 1);
  let n = 1;
  while (n < w * 8) n <<= 1; // zero-padded: finer bins
  const f = new Float64Array(frames), re = new Float64Array(n), im = new Float64Array(n);
  for (let t = 0; t < frames; t++) {
    const at = Math.round(t * h);
    let mean = 0;
    for (let i = 0; i < w; i++) mean += src[at + i] ?? 0;
    mean /= w;
    re.fill(0);
    im.fill(0);
    for (let i = 0; i < w; i++) re[i] = ((src[at + i] ?? 0) - mean) * (0.5 - 0.5 * Math.cos((2 * Math.PI * i) / (w - 1)));
    fft(re, im);
    const a = Math.max(1, Math.floor((lo * n) / rate)), b = Math.min(n / 2 - 2, Math.ceil((hi * n) / rate));
    let k = a;
    const mag = (i: number) => Math.hypot(re[i], im[i]);
    for (let i = a; i <= b; i++) if (mag(i) > mag(k)) k = i;
    const [l, c, r] = [mag(k - 1), mag(k), mag(k + 1)];
    const d = l - 2 * c + r === 0 ? 0 : (0.5 * (l - r)) / (l - 2 * c + r); // parabolic peak
    f[t] = ((k + d) * rate) / n;
  }
  return f;
}

/** A centred moving median of `n` values: drops the odd octave slip in a track. */
export function median(f: Float64Array, n: number): Float64Array {
  const out = new Float64Array(f.length), half = n >> 1;
  for (let i = 0; i < f.length; i++) {
    const s = Array.from(f.subarray(Math.max(0, i - half), Math.min(f.length, i + half + 1))).sort((a, b) => a - b);
    out[i] = s[s.length >> 1];
  }
  return out;
}

/**
 * Resamples `channels` so the tracked line holds at `f0`: a recording whose revs drift or climb becomes one steady
 * engine speed, ready to loop. `track` gives the line's frequency every `hop` seconds, each value centred `offset`
 * seconds into its stretch (half `trackFreq`'s window).
 */
export function flatten(channels: Float32Array[], sr: number, track: Float64Array, hop: number, offset: number, f0: number): Float32Array[] {
  const len = channels[0].length;
  const freq = (t: number) => {
    const p = Math.min(track.length - 1, Math.max(0, (t - offset) / hop)), i = Math.floor(p), k = p - i;
    return track[i] * (1 - k) + track[Math.min(track.length - 1, i + 1)] * k;
  };
  const pos: number[] = [];
  // Read faster where the line is low and slower where it's high: each output sample moves the input on by
  // f0 / freq samples, so the line comes out at f0 throughout.
  for (let t = 0; t < len - 1; t += f0 / freq(t / sr)) pos.push(t);
  return channels.map((x) => {
    const y = new Float32Array(pos.length);
    for (let i = 0; i < pos.length; i++) {
      const p = pos[i], j = Math.floor(p), k = p - j;
      y[i] = x[j] * (1 - k) + (x[j + 1] ?? x[j]) * k;
    }
    return y;
  });
}

/**
 * A seamless loop `len` samples long from `x` (at least `len + fade` samples): the last `fade` samples blend into
 * the ones just before the loop's start, so playing the end straight into the start is continuous. Linear blend
 * for sounds that repeat in step (an engine cut to whole cycles), equal power for noise-like beds.
 */
export function seamless(x: Float32Array, len: number, fade: number, power = false): Float32Array {
  if (x.length < len + fade) throw new Error(`seamless: need ${len + fade} samples, have ${x.length}`);
  const y = x.slice(fade, fade + len);
  for (let j = 0; j < fade; j++) {
    const i = len - fade + j, w = (j + 0.5) / fade;
    const [a, b] = power ? [Math.cos((w * Math.PI) / 2), Math.sin((w * Math.PI) / 2)] : [1 - w, w];
    y[i] = x[i + fade] * a + x[j] * b;
  }
  return y;
}

/** The biggest jump between neighbouring samples, and the same across the wrap from the end to the start. */
export function seam(y: Float32Array): { inside: number; wrap: number } {
  let inside = 0;
  for (let i = 1; i < y.length; i++) inside = Math.max(inside, Math.abs(y[i] - y[i - 1]));
  return { inside, wrap: Math.abs(y[0] - y[y.length - 1]) };
}

export const rms = (x: Float32Array) => Math.sqrt(x.reduce((s, v) => s + v * v, 0) / Math.max(1, x.length));
export const peak = (x: Float32Array) => x.reduce((m, v) => Math.max(m, Math.abs(v)), 0);
