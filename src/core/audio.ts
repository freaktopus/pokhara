// Shared by the landing map, street voices and in-game mix.
/** A small seeded random generator (mulberry32): the same seed always gives the same sounds. */
export function random(seed: number): () => number {
  let s = seed >>> 0;
  return () => {
    s = (s + 0x6d2b79f5) >>> 0;
    let t = s;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** Seconds of each loop's own wrap at both ends of its file (pipeline/audio/build-audio.ts). */
export const PAD = 0.1;

const decoded = new WeakMap<BaseAudioContext, Map<string, Promise<AudioBuffer | null>>>();
/** public/audio/<name>.ogg, fetched and decoded once per context; null if it can't be (offline, an old browser). */
export function loadAudio(ctx: BaseAudioContext, name: string): Promise<AudioBuffer | null> {
  let cache = decoded.get(ctx);
  if (!cache) decoded.set(ctx, (cache = new Map()));
  let p = cache.get(name);
  if (!p) {
    p = fetch(`${import.meta.env.BASE_URL}audio/${name}.ogg`)
      .then((res) => (res.ok ? res.arrayBuffer() : Promise.reject(new Error(`${name}: HTTP ${res.status}`))))
      .then((data) => ctx.decodeAudioData(data))
      .catch(() => null); // that sound stays silent
    cache.set(name, p);
  }
  return p;
}

// Opus doesn't reproduce the two copies of the blended seam identically. Slide both points together
// into the wrap padding, preferring a quiet zero crossing with a matching slope in both channels.
export function loopBounds(buffer: AudioBuffer, start = PAD): [number, number] {
  const hz = buffer.sampleRate, a = Math.round(start * hz), b = buffer.length - Math.round(PAD * hz);
  const channels = Array.from({ length: buffer.numberOfChannels }, (_, i) => buffer.getChannelData(i));
  let best = Infinity, offset = 0;
  for (let k = 0; k < PAD * hz / 2; k++) {
    let cost = 0;
    for (const x of channels) {
      const i = a + k, j = b + k;
      cost += Math.abs(x[i] - x[j - 1]) + Math.abs(x[i] - x[j]) + Math.abs(x[i - 1] - x[j - 1]) + 0.1 * Math.abs(x[i]);
    }
    if (cost < best) {
      best = cost;
      offset = k;
    }
  }
  return [(a + offset) / hz, (b + offset) / hz];
}

/** A recording looped between its pads into `to`, from a point of its own; null without the buffer. */
export function playLoop(ctx: BaseAudioContext, buffer: AudioBuffer | null, to: AudioNode, at = 0): AudioBufferSourceNode | null {
  if (!buffer) return null;
  const s = ctx.createBufferSource();
  s.buffer = buffer;
  s.loop = true;
  [s.loopStart, s.loopEnd] = loopBounds(buffer);
  s.connect(to);
  s.start(0, s.loopStart + (at % (s.loopEnd - s.loopStart)));
  return s;
}

export function outputBus(ctx: BaseAudioContext): DynamicsCompressorNode {
  const limiter = ctx.createDynamicsCompressor();
  limiter.threshold.value = -12;
  limiter.knee.value = 9;
  limiter.ratio.value = 3;
  limiter.attack.value = 0.001;
  limiter.release.value = 0.18;
  limiter.connect(ctx.destination);
  return limiter;
}
