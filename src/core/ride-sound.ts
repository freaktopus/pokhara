// What is under the player, from real recordings: an engine at its true revs and throttle, the tyres by surface and
// speed, their squeal by slip, the knocks of a rough road, and each footstep by the ground it falls on. It listens to
// the engine's `state()` 7 to 15 and to events 30 and 31 (docs/specs/shared-world.md, Engine ↔ page).
import { playLoop, random } from './audio';
import { EngineVoice, type Take } from './engine-voice';
import worklet from './engine-voice.worklet.ts?worker&url';

/** `state()[11]`. */
export const ASPHALT = 0, PAVING = 1, DIRT = 2, GRASS = 3, WOOD = 4, WATER = 5, AIR = 6, STONE = 7;
/** The knocks among `take_events()`, `[kind, a, b]`: speed lost to what, and wheels thrown up or dropped on what. */
export const HIT = 30, BUMP = 31;
const PERSON = 2, LOOSE = 3, KERB = 4, LANDING = 5, IN_WATER = 6; // a hit's `b`; 0 a wall, 1 a vehicle

const SLOT = 0.5; // seconds from one take to the next in the files that hold several (pipeline/audio/build-audio.ts)
const BUMPS = 4;
const ROLLS = ['roll-asphalt', 'roll-gravel', 'roll-stone', 'roll-wood'] as const;
/** By surface: how much of each of those loops it sounds of, and how bright (Hz). */
const ROAD: readonly (readonly [number, number, number, number, number])[] = [
  [1, 0, 0, 0, 9000],
  [0.7, 0, 0.55, 0, 7000],
  [0.2, 1, 0, 0, 8000],
  [0, 0.45, 0, 0, 1300],
  [0, 0, 0, 1.1, 8000],
  [0, 0, 0, 0, 1000],
  [0, 0, 0, 0, 1000],
  [0.35, 0, 1, 0, 7000],
];
/** Where rubber squeals; elsewhere it ploughs. */
const HARD = [1, 1, 0, 0, 0.6, 0, 0, 1];
/** By surface: the steps' file and how many takes it holds. */
const STEPS: readonly (readonly [string, number])[] = [
  ['steps-asphalt', 5], ['steps-paving', 8], ['steps-dirt', 8], ['steps-grass', 8], ['steps-wood', 6], ['steps-grass', 8], ['steps-asphalt', 5], ['steps-stone', 8],
];
export const RIDE_CLIPS = [...ROLLS, 'roll-wet', 'squeal', 'skid', 'bumps', 'crash', 'stand', 'splash'];
export const STEP_CLIPS = [...new Set(STEPS.map(([f]) => f))];

const clamp = (v: number, lo = 0, hi = 1) => Math.min(hi, Math.max(lo, v));
const glide = (p: AudioParam, v: number, at: number, tau: number) => p.setTargetAtTime(v, at, tau);

/** Fetches the audio thread's half of the engine voices, once per context; without it they run in the page (`createEngine`). */
export const loadEngines = (ctx: BaseAudioContext): Promise<unknown> => ctx.audioWorklet?.addModule(worklet).catch(() => null) ?? Promise.resolve();

/** An engine from its recording into `to`; returns its reins: revs a minute (0 stops it) and throttle. */
export function createEngine(ctx: BaseAudioContext, recording: AudioBuffer, take: Take, seed: number, to: AudioNode): (rpm: number, load: number, at: number) => void {
  try {
    const node = new AudioWorkletNode(ctx, 'engine-voice', { numberOfInputs: 0, outputChannelCount: [1], processorOptions: { recording: recording.getChannelData(0), take, seed } });
    node.connect(to);
    const rpm = node.parameters.get('rpm')!, load = node.parameters.get('load')!;
    return (r, l, at) => {
      glide(rpm, r, at, 0.02);
      glide(load, l, at, 0.03);
    };
  } catch {
    // No audio thread of our own: an old browser, or a page served without https.
    const voice = new EngineVoice(recording.getChannelData(0), ctx.sampleRate, take, random(seed)), node = ctx.createScriptProcessor(1024, 1, 1);
    let rpm = 0, load = 0;
    node.onaudioprocess = (e) => voice.process(e.outputBuffer.getChannelData(0), rpm, load);
    node.connect(to);
    return (r, l) => {
      rpm = r;
      load = l;
    };
  }
}

/** How loud an engine is at `rpm` (between `idle` and `top`) under `load`: a small single from its rider's seat, 12 dB from idle to flat out. */
export function engineLevel(rpm: number, load: number, idle: number, top: number): number {
  return 10 ** ((-12 + 8 * clamp((rpm - idle) / (top - idle)) + 4 * load) / 20);
}

interface Kit {
  ctx: BaseAudioContext;
  /** Calls back with a recording now, or once it has arrived. */
  when(name: string, use: (b: AudioBuffer) => void): void;
  /** One recording once: name, time, level, rate, pan, lowpass (Hz), and the part of it to play. */
  shot(name: string, at: number, level: number, rate: number, pan: number, cutoff: number, offset?: number, length?: number): unknown;
  to: AudioNode;
  random(): number;
}

/** The tyres, the road and the feet. */
export function createGround({ ctx, when, shot, to, random }: Kit) {
  const gain = (to: AudioNode) => {
    const g = ctx.createGain();
    g.gain.value = 0;
    g.gain.automationRate = 'k-rate';
    g.connect(to);
    return g;
  };
  const bright = ctx.createBiquadFilter();
  bright.type = 'lowpass';
  bright.Q.value = 0.4;
  bright.connect(to);
  const layer = (name: string, to: AudioNode) => {
    const l = { gain: gain(to), rate: null as AudioParam | null };
    when(name, (b) => (l.rate = playLoop(ctx, b, l.gain, random() * 10)!.playbackRate));
    return l;
  };
  const rolls = ROLLS.map((name) => layer(name, bright));
  const wet = layer('roll-wet', to), squeal = layer('squeal', to), skid = layer('skid', to);
  const all = [...rolls, wet, squeal, skid];

  let last = -1, side = 1; // the take and the foot before this one
  const take = (n: number) => (last = (last + 1 + Math.floor(random() * (n - 1))) % n);
  const about = (v: number, spread: number) => v * (1 + spread * (random() - 0.5));

  return {
    /**
     * The tyres now, 30 times a second: `big` 0 for a scooter's to 1 for a car's, `on` how much of the ride is on
     * wheels at all; speed m/s, then the surface, slip, suspension speed and wetness as `state()` has them.
     */
    roll(at: number, on: number, big: number, speed: number, surface: number, slip: number, suspension: number, wetness: number): void {
      const road = ROAD[surface] ?? ROAD[ASPHALT], v = Math.abs(speed), pace = clamp(v / 17, 0, 1.4), rate = (0.72 + 0.42 * pace) * (1.12 - 0.22 * big);
      const loud = on * (0.36 + 0.14 * big) * pace ** 1.25;
      for (let i = 0; i < rolls.length; i++) {
        // Loose panels and the stand chatter along with the springs: the cobbles' own rattle, a little of it.
        const rattle = i === 2 ? 0.35 * on * clamp(suspension / 1.2) * clamp(v / 3) : 0;
        glide(rolls[i].gain.gain, loud * road[i] + rattle, at, 0.05);
      }
      const hard = HARD[surface] ?? 1, slide = clamp((slip - 0.08) / 0.92) * clamp(v / 2);
      glide(bright.frequency, road[4], at, 0.08);
      glide(wet.gain.gain, loud * 0.9 * hard * wetness, at, 0.1);
      glide(squeal.gain.gain, on * 1.2 * hard * slide ** 1.2 * (1 - 0.75 * wetness), at, 0.04);
      glide(skid.gain.gain, on * 0.9 * (surface === AIR || surface === WATER ? 0 : 1 - hard) * slide, at, 0.05);
      for (const l of all) {
        if (l.rate) glide(l.rate, l === squeal ? (1.2 - 0.25 * big) * (0.92 + 0.16 * slide) : rate, at, 0.1);
      }
    },

    /** A knock among the engine's events; `big` as in `roll`, `surface` what is under the wheels. */
    knock(kind: number, a: number, b: number, at: number, big: number): void {
      if (kind === BUMP || (kind === HIT && (b === KERB || b === LANDING))) {
        const hard = clamp(a / 3.5), soft = kind === BUMP && (b === DIRT || b === GRASS);
        shot('bumps', at, 0.3 + 0.9 * hard, about(1.2 - 0.3 * big, 0.12), 0, soft ? 1500 : 2500 + 6000 * hard, take(BUMPS) * SLOT, SLOT);
        if (hard > 0.3) shot('thump', at, 0.55 * hard, 0.7, 0, 900);
      } else if (kind === HIT && b === IN_WATER) {
        shot('splash', at, clamp(a / 9, 0.3, 0.9), about(1, 0.1), 0, 12000);
      } else if (kind === HIT) {
        // Something soft gives first; then, but never for a person, the ride's own panels, brighter the harder it was.
        const hard = clamp(a / 8);
        shot('thump', at, 0.4 + 0.5 * hard, about(0.75, 0.1), 0, 700 + 2500 * hard);
        if (b !== PERSON) shot('crash', at, (b === LOOSE ? 0.5 : 1) * (0.12 + 0.7 * hard), about(b === LOOSE ? 1.3 : 1, 0.1), 0, 1200 + 10000 * hard ** 1.5);
      }
    },

    /** One footfall, `effort` 0 strolling to 1 running flat out. */
    step(at: number, surface: number, effort: number): void {
      const [name, takes] = STEPS[surface] ?? STEPS[ASPHALT];
      side = -side;
      shot(name, at, about(0.62 + 0.5 * effort, 0.18), about(0.97 + 0.07 * effort, 0.08), 0.1 * side, 6000 + 6000 * effort, take(takes) * SLOT, SLOT);
      if (surface === WATER) shot('paddle-1', at, 0.25 + 0.2 * effort, about(1.15, 0.2), 0.1 * side, 7000);
    },

    /** Both feet down again after a jump. */
    land(at: number, surface: number): void {
      const [name, takes] = STEPS[surface] ?? STEPS[ASPHALT];
      for (const late of [0, 0.035]) shot(name, at + late, 1.15, about(0.86, 0.06), 0, 7000, take(takes) * SLOT, SLOT);
      shot('thump', at, 0.22, 0.8, 0, 500);
    },
  };
}
