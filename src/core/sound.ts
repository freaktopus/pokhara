// The game's sound, from real recordings (public/audio; sources and licences in CREDITS.md, cut by
// pipeline/audio/build-audio.ts): a small scooter, a hatchback, a light plane, real horns, the road and the ground
// under them (ride-sound.ts), and Pokhara around them: a Nepali street, small waves on the lake shore, birdsong in the
// hills, far-off honks, crows, bulbuls and temple bells.
//
// The scooter follows a real one's recording cycle by cycle (engine-voice.ts). The car and the plane are a few loops
// each, recorded at steady revs, pitched to the engine's revs and crossfaded between the two recorded nearest
// (`loopMix`). The throttle opens a filter and the level. The graph is built once (`buildSound`) and steered with
// AudioParams every frame; only the short sounds (a far honk, a bird, a footstep) start a source of their own.
// `buildSound` takes any BaseAudioContext and the decoded clips, so an OfflineAudioContext can render it for checks. The
// settings (on/off, music for the ambience, effects for engines and horn) are the landing page's.

import { saved, type SoundSettings } from '../ui/landing/sound';
import { loadAudio, loopBounds, outputBus, playLoop, random } from './audio';
import takes from './engine-takes.json';
import { createVario } from './paraglide';
import { createPassing, PASS_CLIPS } from './passing';
import { ASPHALT, createEngine, createGround, engineLevel, loadEngines, RIDE_CLIPS, STEP_CLIPS } from './ride-sound';

/**
 * The engine's `state()`: x, y, z, speed (m/s), heading (rad), vehicle (0 scooter, 1 car, 2 plane, 3 on foot, 4 boat,
 * 5 paraglider, 7 helicopter), then from 7 on throttle, revs, gear, slip, surface, suspension, brake, wetness and wind
 * (docs/specs/shared-world.md). An older engine's is shorter: then the throttle and the revs are guessed.
 */
export type State = ArrayLike<number>;

// A single tap stays clear of speech; only the end of the flight gets a two-stroke reply.
const CUES = {
  chat: ['madal-taang', 0.15, 1.09, 1700],
  toast: ['madal-dhin', 0.16, 0.96, 1900],
  airport: ['madal-dhin', 0.23, 1.02, 4600],
  ring: ['madal-taang', 0.32, 1, 6800],
  finish: ['madal-dhin', 0.35, 1, 8000],
  rupees: ['coin', 0.29, 1, 7500],
  stamp: ['stamp', 0.6, 1, 9000],
  press: ['stamp', 0.22, 0.86, 2600], // at a temple the same stamp comes down softly
  page: ['page', 0.3, 1, 9000],
} as const;
/**
 * The interface under the fingers, one small family of things from the place: wood for a press, brass for a switch,
 * paper for what opens and closes, a bell for what is earned. All quiet and short, and heard over the paused map too.
 */
const TOUCHES = {
  tap: ['tap', 0.2, 1.05, 5000],
  toggle: ['latch', 0.16, 1.1, 6000],
  open: ['page', 0.26, 1.06, 8000],
  close: ['page', 0.2, 0.88, 5000],
  error: ['tap', 0.3, 0.6, 1400],
  bell: ['chime', 0.16, 1, 9000],
} as const;
const TAPS = 4; // takes in tap.ogg, half a second apart
export type Touch = keyof typeof TOUCHES;
export type Cue = keyof typeof CUES | Touch;

/** The sky's part in it (sky.ts `SkyNow`): how dark it is and how hard it rains, each 0..1; the rest when known. */
export interface Air {
  night: number;
  rain: number;
  hour?: number;
  windX?: number;
  windZ?: number;
  strike?: number;
  strikeAge?: number;
  strikeDistance?: number;
  strikeBearing?: number;
}

/** A place with a sound of its own (content/soundscape.json), in the state's x,z metres. */
export interface Place {
  sound: keyof typeof HOURS;
  x: number;
  z: number;
  radius: number;
}

export interface GameSound {
  cue(kind: Cue): void;
  /** The engine's `take_events()` records: its knocks are heard, the rest left alone. */
  events(records: ArrayLike<number>): void;
  /** The engine's `sounds_near()`, about ten times a second: who passes by, and where. */
  near(records: ArrayLike<number>): void;
  /** Called every frame with the player's state. */
  update(state: State, radio: boolean, speaking: boolean, air?: Air): void;
  /** The player's car, by its place on the garage's list: an electric one is only its tyres, the two fast ones a big eight-cylinder. */
  car(which: number): void;
  /** The horn of whatever the player rides. */
  horn(): void;
  /** In a paraglider's harness, every frame before `update`: the climb the variometer sings (m/s), and whether still on the feet. */
  glide(climb: number, grounded: boolean): void;
  /** Silence while the map is open or the landing page shows; `resume` brings it back. */
  pause(): void;
  /** The street voices plug into the same compressor, pause fader and effects slider. */
  resume(): AudioNode | null;
  /** Closed water outlines and open through-roads, in the state's x,z metres, and the places with a sound of their own. */
  water(outlines: ArrayLike<number>[], roads: ArrayLike<number>[], places?: readonly Place[]): void;
}

export const SCOOTER = 0;
export const CAR = 1;
export const PLANE = 2;
export const FOOT = 3;
export const BOAT = 4;
export const GLIDER = 5;
export const HELICOPTER = 7;
/** The big car's engine, after those the vehicles come with. */
const BIG = 3;
const MASTER = 0.8;

const clamp = (v: number, lo = 0, hi = 1) => Math.min(hi, Math.max(lo, v));
const smoothstep = (a: number, b: number, v: number) => {
  const x = clamp((v - a) / (b - a));
  return x * x * (3 - 2 * x);
};

// --- How the engines turn, for an engine that only reports speed: the throttle is read from the acceleration. ---

/** How hard the engine pulls (0..1) from the acceleration (m/s²): speeding up is throttle, holding speed part throttle, slowing none. */
export function throttleFrom(accel: number): number {
  return smoothstep(-0.3, 0.2, accel);
}

/** A gearbox: engine revs per m/s in each gear, and when the rider shifts. */
export interface Box {
  idle: number;
  redline: number;
  gears: readonly number[]; // overall ratio in each gear
  perMs: number; // wheel rpm per m/s
  up: number; // shift up above this many rpm…
  upLoad: number; // …plus this much more at full throttle
  down: number; // shift down below this
  launch: number; // in first the clutch slips, holding the revs up to idle + this at full throttle
  shift: number; // seconds a shift takes
}
/** A small hatchback's 1.2 L four: a 5-speed box and a 4.1 final drive on 0.29 m wheels. */
export const CAR_BOX: Box = {
  idle: 850, redline: 6200, gears: [3.55, 1.9, 1.28, 0.97, 0.78], perMs: (4.1 * 60) / (2 * Math.PI * 0.29),
  up: 2400, upLoad: 2200, down: 1200, launch: 1600, shift: 0.6,
};
/** A 110 cc scooter's belt drive on 0.255 m wheels, as a box of one gear: the throttle sets the revs until the belt runs out. */
export const BELT: Box = {
  idle: 1650, redline: 8600, gears: [8.6], perMs: 60 / (2 * Math.PI * 0.255), up: Infinity, upLoad: 0, down: 0, launch: 5400, shift: 0,
};

export interface Gearbox {
  gear: number; // 0 is first
  since: number; // seconds since the last shift
}
/** The gear for this frame: up past `up` (later the harder it pulls), down below `down`, one shift at a time. */
export function shiftGear(box: Gearbox, speed: number, throttle: number, dt: number, spec: Box = CAR_BOX): void {
  box.since += dt;
  if (box.since < spec.shift) return; // a shift takes a moment
  const rpm = Math.abs(speed) * spec.gears[box.gear] * spec.perMs;
  if (box.gear < spec.gears.length - 1 && rpm > spec.up + spec.upLoad * throttle) box.gear++;
  else if (box.gear > 0 && rpm < spec.down) box.gear--;
  else return;
  box.since = 0;
}
/** The engine speed (rpm) in a gear; in first the clutch slips, holding the revs up, until the gear catches up. */
export function revs(speed: number, gear: number, throttle: number, spec: Box = CAR_BOX): number {
  const launch = gear === 0 ? spec.idle + spec.launch * throttle : 0;
  return clamp(Math.max(Math.abs(speed) * spec.gears[gear] * spec.perMs, launch), spec.idle, spec.redline);
}

/** The plane's propeller speed (rpm): a fixed-pitch prop that winds up with airspeed and throttle. */
export function propRpm(speed: number, throttle: number): number {
  return clamp(1100 + 1300 * clamp(Math.abs(speed) / 50) + 300 * throttle, 1100, 2700);
}

/** Moves the engines' weights toward the one being ridden over `seconds`, keeping their sum at 1 (0 on foot or afloat). */
export function crossfade(weights: number[], vehicle: number, dt: number, seconds = 0.8): void {
  let rest = 0;
  for (let i = 0; i < weights.length; i++) {
    if (i === vehicle) continue;
    weights[i] = Math.max(0, weights[i] - dt / seconds);
    rest += weights[i];
  }
  if (vehicle >= 0 && vehicle < weights.length) weights[vehicle] = 1 - rest;
}

/**
 * Each engine loop's gain at `rpm`, into `gains`: the loops recorded just below and above it (`rpms`, rising) cross
 * by equal power, judged by the ratio of the revs; outside the recorded range the end loop plays alone.
 */
export function loopMix(rpms: readonly number[], rpm: number, gains: number[]): void {
  const n = rpms.length;
  gains.fill(0, 0, n);
  if (rpm <= rpms[0]) gains[0] = 1;
  else if (rpm >= rpms[n - 1]) gains[n - 1] = 1;
  else {
    let i = 0;
    while (rpm > rpms[i + 1]) i++;
    const t = Math.log(rpm / rpms[i]) / Math.log(rpms[i + 1] / rpms[i]);
    gains[i] = Math.cos((t * Math.PI) / 2);
    gains[i + 1] = Math.sin((t * Math.PI) / 2);
  }
}

/** How much of the town still reaches the player at `height` metres above the ground: all of it below 20 m, little at 300 m. */
export function altitudeFade(height: number): number {
  return 1 / (1 + (Math.max(0, height - 20) / 120) ** 2);
}

/** A stretch of the day: 0 outside `from`..`to` (hours), 1 inside, easing over `ease` hours at both ends. */
export function during(hour: number, from: number, to: number, ease: number): number {
  return smoothstep(from - ease, from, hour) * (1 - smoothstep(to, to + ease, hour));
}
/** How much of itself each place is at an hour. */
export const HOURS = {
  aarti: (h: number) => Math.max(during(h, 5.2, 6.3, 0.3), during(h, 18, 19.3, 0.3)), // before sunrise and at dusk
  cafes: (h: number) => 0.35 * during(h, 8, 22, 1) + 0.65 * during(h, 17.5, 21.5, 1.5),
  bazaar: (h: number) => during(h, 8, 19, 1.5),
} as const;
/** The streets' traffic: thin before dawn and late at night. */
export const bustle = (h: number) => 0.3 + 0.7 * during(h, 6.5, 20, 2);
/** Birdsong: loudest at dawn, sparse in the midday heat, a little more before dusk. */
export const chorus = (h: number) => 0.6 + 0.5 * during(h, 5, 7.5, 1.5) + 0.25 * during(h, 16.5, 18, 1);

// --- The far-off sounds: when each comes, from a seed. ---

export type Ambient = 'honk' | 'bird' | 'cuckoo' | 'crow' | 'bell' | 'dog';
/** Seconds between two of each, shortest and longest. Honks also come in answering pairs (see `createScheduler`). */
export const GAPS: Record<Ambient, readonly [number, number]> = {
  honk: [2.5, 9],
  bird: [1.5, 6],
  cuckoo: [20, 60],
  crow: [9, 30],
  bell: [40, 100],
  dog: [9, 40],
};
/** Pokhara's streets answer a honk with another, 0.4–1.6 s later, this often. */
export const ANSWER = 0.3;
export interface AmbientEvent {
  at: number;
  kind: Ambient;
  seed: number; // the event's own seed: its clip, pitch, length and place
}

/** The ambience's timetable from `start` (seconds): every kind of sound on its own irregular clock, all from one seed. */
export function createScheduler(seed: number, start = 0) {
  const rng = random(seed);
  const kinds = Object.keys(GAPS) as Ambient[];
  const next = kinds.map((k) => start + rng() * GAPS[k][1]);
  return {
    /** Every sound due before `until`, in time order, into `out` (emptied first). The same seed gives the same list however it's sliced. */
    take(until: number, out: AmbientEvent[]): AmbientEvent[] {
      out.length = 0;
      for (;;) {
        let k = 0;
        for (let i = 1; i < kinds.length; i++) if (next[i] < next[k]) k = i;
        if (next[k] >= until) return out;
        const kind = kinds[k];
        out.push({ at: next[k], kind, seed: (rng() * 4294967296) >>> 0 });
        const [lo, hi] = GAPS[kind];
        next[k] += kind === 'honk' && rng() < ANSWER ? 0.4 + rng() * 1.2 : lo + rng() * (hi - lo);
      }
    },
  };
}

/** How far (x, z) lies from the nearest edge of the water outlines (closed x, z rings), in metres. */
export function waterDistance(outlines: ArrayLike<number>[], x: number, z: number, closed = true): number {
  let best = Infinity;
  for (const o of outlines) {
    const n = o.length >> 1;
    for (let i = closed ? 0 : 1, j = closed ? n - 1 : 0; i < n; j = i++) {
      const ax = o[2 * j], az = o[2 * j + 1], dx = o[2 * i] - ax, dz = o[2 * i + 1] - az;
      const t = clamp(((x - ax) * dx + (z - az) * dz) / (dx * dx + dz * dz || 1));
      best = Math.min(best, (ax + t * dx - x) ** 2 + (az + t * dz - z) ** 2);
    }
  }
  return Math.sqrt(best);
}

/** Steps/s from the figure's stride (people.rs Stride::new), or a slower paddle as the boat moves. */
export function cadence(vehicle: number, speed: number): number {
  const v = Math.abs(speed);
  if (v < 0.12) return 0;
  if (vehicle === BOAT) return 0.38 + 0.42 * clamp(v / 3);
  if (vehicle !== FOOT) return 0;
  const run = smoothstep(2.3, 3.4, v);
  return 2 * v / (1.25 * Math.sqrt(v / 1.4) * (1 - run) + 2 * v / (2.1 + v / 6) * run);
}

/** Watches a walker's height: true at the moment both feet are down again after a jump, which goes up quicker than any slope. */
export function createJump() {
  let height = NaN, rise = 0, state: 'down' | 'up' | 'falling' = 'down';
  const watch = (y: number, dt: number): boolean => {
    if (dt > 0) rise += (clamp((y - height) / dt || 0, -20, 20) - rise) * Math.min(1, dt / 0.03);
    height = y;
    if (state === 'down' && rise > 2.2) state = 'up';
    else if (state === 'up' && rise < -1) state = 'falling';
    else if (state === 'falling' && rise > -0.6) {
      state = 'down';
      return true;
    }
    return false;
  };
  return Object.assign(watch, { aloft: () => state !== 'down' });
}

// --- The recordings. Loop revs and horn loop points are measured by pipeline/audio/build-audio.ts. ---

/** Each engine's loops, slowest first: [file, the revs it was recorded at]. The scooter has none (`takes`), car, plane (propeller rpm). */
const ENGINES: readonly (readonly [string, number])[][] = [
  [],
  [['car-idle', 866], ['car-low', 2384], ['car-mid', 3225], ['car-high', 3743]],
  [['plane-cruise', 2099], ['plane-climb', 2414]],
  // Recorded at 944 and 2126; its long gears turn it at seven tenths of the revs the engine reports for every car.
  [['v8-idle', 944 / 0.7], ['v8-pull', 2126 / 0.7]],
];
const TRAIL: readonly [string, number][] = [['', 1], ['car-coast', 3216], ['plane-outside', 2391], ['v8-coast', 1977 / 0.7]];
/** Horns: [file, attack length (s)]: the attack plays once, the steady tone loops while the key is held. */
const HORNS: Partial<Record<number, readonly [string, number]>> = {
  [SCOOTER]: ['bike-horn', 0.2],
  [CAR]: ['car-horn', 0.14],
};
/** Per engine: lowpass (Hz) off and on the throttle, level off the throttle, and its level in the mix. */
const TONE: readonly (readonly [number, number, number, number])[] = [
  [3200, 5500, 1, 1.1], // its level follows its revs too (`engineLevel`)
  [1950, 6000, 0.75, 1.02],
  [2500, 7000, 0.85, 1],
  [2200, 8000, 0.7, 1.1],
];
const PADDLES = ['paddle-1', 'paddle-2'];
const BIRDS = ['bulbul-1', 'bulbul-2', 'myna'];
/** What a ride out of the start needs; the rest follows while the player is already on their way, a vehicle's own when it is first taken. */
const FIRST = ['scooter', 'scooter-start', 'roll-asphalt', 'bumps', 'thump', 'bike-horn', 'wind', 'town', 'lake'];
const LATER = [
  ...RIDE_CLIPS, ...STEP_CLIPS, ...PASS_CLIPS, 'madal-taang', 'madal-dhin', 'coin', 'stamp', 'page', 'tap', 'latch', 'chime', 'car-horn', 'hills', 'rain', 'crow-1', 'crow-2', ...BIRDS, 'cuckoo', 'bell',
];
const OWN: Partial<Record<number, readonly string[]>> = {
  [CAR]: [...ENGINES[CAR].map(([f]) => f), TRAIL[CAR][0]],
  [PLANE]: [...ENGINES[PLANE].map(([f]) => f), TRAIL[PLANE][0]],
  [BOAT]: PADDLES,
  [HELICOPTER]: ['helicopter'],
};
/** Fetched the first time the place, the hour or the weather asks for them. */
const LAZY = [...(Object.keys(HOURS) as (keyof typeof HOURS)[]), 'night', 'frogs', 'thunder', 'dog-1', 'dog-2', ...ENGINES[BIG].map(([f]) => f), TRAIL[BIG][0]];
/** Every file the game plays. */
export const CLIPS = [...new Set([...FIRST, ...LATER, ...LAZY, ...Object.values(OWN).flatMap((o) => o ?? [])])];

// --- The audio graph. ---

/**
 * Builds the whole sound on `ctx` (live or offline) from the decoded `clips` and returns its controls; times are
 * `ctx.currentTime` seconds. It starts silent: `levels` and `fade(true)` bring it in. A clip that isn't there yet stays
 * silent until `arrived` says it is; `need` is told, once each, of those only a place, an hour or a storm calls for.
 */
export function buildSound(ctx: BaseAudioContext, clips: ReadonlyMap<string, AudioBuffer | null>, seed = 20261126, need: (name: string) => void = () => {}) {
  const rng = random(seed);
  const clip = (name: string) => clips.get(name) ?? null;
  const waiting = new Map<string, ((b: AudioBuffer) => void)[]>();
  /** Uses a clip now, or as soon as it has arrived. */
  const when = (name: string, use: (b: AudioBuffer) => void) => {
    const b = clip(name);
    if (b) use(b);
    else waiting.set(name, [...(waiting.get(name) ?? []), use]);
  };
  const gain = (v: number, to?: AudioNode) => {
    const g = ctx.createGain();
    g.gain.value = v;
    if (to) g.connect(to);
    return g;
  };
  const filter = (type: BiquadFilterType, freq: number, q: number, to: AudioNode) => {
    const f = ctx.createBiquadFilter();
    f.type = type;
    f.frequency.value = freq;
    f.Q.value = q;
    f.connect(to);
    return f;
  };
  const glide = (p: AudioParam, v: number, at: number, tau: number) => p.setTargetAtTime(v, at, tau);
  const panned = (pan: number, to: AudioNode) => {
    const p = ctx.createStereoPanner();
    p.pan.value = pan;
    p.connect(to);
    return p;
  };

  // Output, like the landing page's: master → pause fader → limiter → speakers.
  const limiter = outputBus(ctx);
  const fader = gain(0, limiter);
  const master = gain(MASTER, fader);
  const effects = gain(0.7, master);
  const music = gain(0.6, master);
  const touches = gain(0.7, limiter); // past the fader: a pause has its buttons too
  const speech = gain(1.5, effects);
  const vario = createVario(ctx, effects);

  // --- Engines: per vehicle, its voice or its loops (each pitched to the revs, crossfaded by `loopMix`) through a
  // lowpass that the throttle opens, into the vehicle's level (the crossfade between vehicles).
  const engines = gain(1, effects);
  const voices = ENGINES.map((loops, v) => {
    const out = gain(0, engines);
    // A small single held flat out drones like a drill round here: that much comes down as the revs go up.
    const buzz = filter('peaking', 1700, 0.6, out);
    // The open-window take has subsonic wind buffeting; leave the firing harmonics alone.
    const tone = filter('lowpass', 4000, 0.5, v === CAR ? filter('highpass', 36, -3, out) : v === SCOOTER ? buzz : out);
    const level = gain(1, tone);
    const layer = (file: string) => {
      const part = { g: gain(0, level), src: null as AudioBufferSourceNode | null };
      when(file, (b) => (part.src = playLoop(ctx, b, part.g, rng() * 10)));
      return part;
    };
    const parts = loops.map(([file]) => layer(file)), trail = layer(TRAIL[v][0]);
    const voice = { out, tone, buzz, level, parts, trail, rpms: loops.map(([, rpm]) => rpm), gains: loops.map(() => 0), v, turn: null as ReturnType<typeof createEngine> | null };
    if (v === SCOOTER) when('scooter', (b) => (voice.turn = createEngine(ctx, b, takes.scooter, seed, level)));
    return voice;
  });
  // Wind past the rider: a recording of rushing air, opened up and turned up with speed.
  const wind = gain(0, engines);
  const windTone = filter('lowpass', 600, 0.5, wind);
  when('wind', (b) => playLoop(ctx, b, windTone, rng() * 8));

  // The helicopter's rotor: one recording, a little faster and brighter when it pulls.
  const rotor = gain(0, engines), rotorTone = filter('lowpass', 3000, 0.5, rotor);
  let beating: AudioBufferSourceNode | null = null;
  when('helicopter', (b) => (beating = playLoop(ctx, b, rotorTone, rng() * 5)));

  // --- Places: the street, the lake shore and the hills, each a recorded bed; far-off sounds come and go over them.
  const ambience = gain(0.45, music); // a background, under the voices
  const bed = (file: string, to: AudioNode = ambience) => {
    const g = gain(0, to);
    when(file, (b) => playLoop(ctx, b, g, rng() * 30));
    return g;
  };
  const town = bed('town'), lake = bed('lake'), hills = bed('hills');
  const rainTone = filter('lowpass', 9000, 0.5, ambience), rain = bed('rain', rainTone);
  // The wind over open ground, a slower and darker one than the ride's own.
  const breezeTone = filter('lowpass', 420, 0.5, ambience), breeze = bed('wind', breezeTone);
  const asked = new Set<string>();
  const want = (name: string) => {
    if (asked.has(name)) return;
    asked.add(name);
    need(name);
  };
  /** A bed that is only fetched when it is first to be heard. */
  const rare = (file: string) => {
    const g = bed(file);
    return (level: number, at: number) => {
      if (level > 0.01) want(file);
      if (asked.has(file)) glide(g.gain, level, at, 0.8);
    };
  };
  const special = Object.entries(HOURS).map(([name, hours]) => ({ name, hours, near: 0, play: rare(name) }));
  const crickets = rare('night'), frogs = rare('frogs');
  const events = gain(1, ambience);

  // Everything steered frame by frame glides slowly, so it's worked out once per 128-sample block (k-rate).
  for (const p of [master.gain, music.gain, effects.gain, fader.gain, wind.gain, windTone.frequency, town.gain, lake.gain, hills.gain, breeze.gain, rain.gain, rainTone.frequency, breezeTone.frequency, ...voices.flatMap((v) => [v.out.gain, v.buzz.gain, v.tone.frequency, v.level.gain, ...v.parts.map((q) => q.g.gain)])]) {
    p.automationRate = 'k-rate';
  }

  /** One recording once, from `offset` for `length` seconds (all of it if omitted), panned and muffled by distance. */
  const shot = (name: string, at: number, level: number, rate: number, pan: number, cutoff: number, offset = 0, length?: number, to: AudioNode = events) => {
    const b = clip(name);
    if (!b || level < 0.005) return null;
    const s = ctx.createBufferSource(), g = gain(level, filter('lowpass', cutoff, 0.7, panned(pan, to)));
    s.buffer = b;
    s.playbackRate.value = rate;
    s.connect(g);
    s.start(at, offset, length);
    return g;
  };
  const ground = createGround({ ctx, when, random: rng, to: engines, shot: (name, at, level, rate, pan, cutoff, offset, length) => shot(name, at, level, rate, pan, cutoff, offset, length, effects) });
  /** One press of a horn, stopping short, not clipped. */
  const beep = (name: string, at: number, level: number, rate: number, length: number, to?: AudioNode, pan = 0, cutoff = 16000) => {
    const g = shot(name, at, level, rate, pan, cutoff, 0, length + 0.03, to);
    g?.gain.setValueAtTime(level, at + length);
    g?.gain.linearRampToValueAtTime(0, at + length + 0.03);
  };
  const glass = filter('lowpass', 16000, 0.5, engines); // the car's, wound up
  glass.frequency.automationRate = 'k-rate';
  const passing = createPassing({ ctx, clip, when, shot, beep, to: glass, take: takes.scooter });
  const pick = <T>(r: () => number, xs: readonly T[]) => xs[Math.floor(r() * xs.length)];
  const far = {
    honk(at: number, r: () => number, level: number, pan: number) {
      // A scooter's peep or a car's horn somewhere down the road: one beep, a few short ones, or a long one.
      const car = r() < 0.4, name = car ? 'car-horn' : 'bike-horn', rate = 0.85 + r() * 0.3;
      const cutoff = 1200 + r() * 2000, n = r() < 0.4 ? 1 : 2 + Math.floor(r() * 2), v = level * (0.25 + r() * 0.5);
      let t = at;
      for (let i = 0; i < n; i++) {
        const len = n === 1 ? 0.2 + r() * 0.3 : 0.08 + r() * 0.12;
        beep(name, t, v, rate, len, undefined, pan, cutoff);
        t += len + 0.1 + r() * 0.1;
      }
    },
    bird(at: number, r: () => number, level: number, pan: number) {
      shot(pick(r, BIRDS), at, level * (0.3 + r() * 0.4), 0.94 + r() * 0.12, pan, 5000 + r() * 7000);
    },
    cuckoo(at: number, r: () => number, level: number, pan: number) {
      shot('cuckoo', at, level * (0.3 + r() * 0.3), 0.97 + r() * 0.06, pan, 8000);
    },
    crow(at: number, r: () => number, level: number, pan: number) {
      shot(r() < 0.5 ? 'crow-1' : 'crow-2', at, level * (0.2 + r() * 0.3), 0.95 + r() * 0.1, pan, 4000 + r() * 6000);
    },
    bell(at: number, r: () => number, level: number, pan: number) {
      // A far-off temple bell, rung by someone passing; bells differ, so the pitch does too.
      shot('bell', at, level * (0.15 + r() * 0.15), 0.85 + r() * 0.3, pan, 2500 + r() * 3000);
    },
    dog(at: number, r: () => number, level: number, pan: number) {
      // Down in the valley, and now and then another answers from the far side.
      const one = (t: number, pan: number, v: number) => shot(r() < 0.5 ? 'dog-1' : 'dog-2', t, v, 0.85 + r() * 0.3, pan, 1500 + r() * 2000);
      one(at, pan, level * (0.25 + r() * 0.3));
      if (r() < 0.4) one(at + 1 + r() * 2, -pan, level * 0.2);
    },
  };

  // --- The horn: started when pressed, held while the key is down (at least a short peep), then let go.
  let horning: { g: GainNode; src: AudioBufferSourceNode; from: number; held: boolean } | null = null;
  const hornStart = (at: number, kind: number) => {
    const h = HORNS[kind], b = h && clip(h[0]);
    if (!h || !b) return;
    const g = gain(0.54, effects), src = ctx.createBufferSource();
    src.buffer = b;
    src.loop = true;
    [src.loopStart, src.loopEnd] = loopBounds(b, h[1]);
    src.connect(g);
    src.start(at);
    horning = { g, src, from: at, held: true };
  };
  const hornStop = (at: number) => {
    if (!horning) return;
    horning.g.gain.setTargetAtTime(0, at, 0.015);
    horning.src.stop(at + 0.15);
    horning = null;
  };

  // --- What drives it all, frame by frame.
  const weights = [0, 0, 0];
  const belt: Gearbox = { gear: 0, since: 1 }, carBox: Gearbox = { gear: 0, since: 1 };
  const due: AmbientEvent[] = [];
  let schedule: ReturnType<typeof createScheduler> | null = null;
  let vehicle = SCOOTER, was = -1, lastSpeed = 0, accel = 0, pull = 0, floor = NaN, base = Infinity;
  let outlines: ArrayLike<number>[] = [], near = 0, nextWater = 0, lastSet = -1, carGear = 0, upshift = false;
  let roads: ArrayLike<number>[] = [], street = 1, phase = 0.65, side = 1, step = 0;
  let garage = 0, surface = ASPHALT, started = -1, places: readonly Place[] = [], struck = -1;
  const jump = createJump();
  const place = { town: 1, lake: 0, hills: 0 };
  const rpm = [0, 0, 0, 0], load = [0, 0, 0, 0];

  const lastCue: Partial<Record<Cue, number>> = {};
  let answered = -1;

  let running = false; // a paraglider's feet on the launch
  return {
    speech,
    glide(climb: number, grounded: boolean, at: number): void {
      running = grounded;
      vario(climb, at);
    },
    /** A clip has been added to `clips`: whatever waited for it starts. */
    arrived(name: string): void {
      const b = clip(name), uses = waiting.get(name);
      waiting.delete(name);
      if (b) uses?.forEach((use) => use(b));
    },
    /** One of the engine's events; only knocks make a sound here. */
    event(kind: number, a: number, b: number, at: number): void {
      ground.knock(kind, a, b, at, vehicle === CAR ? 1 : 0);
    },
    car(which: number): void {
      garage = which;
    },
    near(records: ArrayLike<number>, at: number): void {
      passing.near(records, at);
    },
    cue(kind: Cue, at: number): void {
      if (at - (lastCue[kind] ?? -1) < (kind in TOUCHES ? 0.05 : 0.22)) return; // bursts of messages or scores
      if (kind in TOUCHES && at - answered < 0.06) return; // one press, one answer: what the button did, not its tap as well
      lastCue[kind] = answered = at;
      if (kind in TOUCHES) {
        const [file, level, rate, cutoff] = TOUCHES[kind as Touch], many = file === 'tap';
        shot(file, at, level, rate * (0.97 + 0.06 * rng()), 0, cutoff, many ? 0.5 * Math.floor(rng() * TAPS) : 0, many ? 0.3 : undefined, touches);
        if (kind === 'error') shot(file, at + 0.11, level * 0.8, rate * 0.9, 0, cutoff, 0, 0.3, touches);
        return;
      }
      const [file, level, rate, cutoff] = CUES[kind as keyof typeof CUES];
      shot(file, at, level, rate, 0, cutoff, 0, undefined, effects);
      if (kind === 'stamp') shot('thump', at, 0.5, 1, 0, 9000, 0, undefined, effects); // the desk under it
      if (kind === 'finish' || kind === 'stamp') shot('chime', at + 0.3, 0.12, 1, 0, 9000, 0, undefined, effects); // earned
      if (kind === 'finish') shot('madal-taang', at + 0.19, 0.28, 1, 0, 8000, 0, undefined, effects);
    },
    /** The landing page's settings: on/off, music (ambience) and effects (engines, horn). */
    levels(s: SoundSettings, at: number): void {
      glide(master.gain, s.on ? MASTER : 0, at, 0.05);
      glide(music.gain, s.music, at, 0.05);
      glide(effects.gain, s.effects, at, 0.05);
      glide(touches.gain, s.on ? MASTER * s.effects : 0, at, 0.05);
    },
    /** Fades everything in or out quickly (pause, resume). */
    fade(on: boolean, at: number, over = on ? 0.12 : 0.05): void {
      glide(fader.gain, on ? 1 : 0, at, over);
      if (!on) hornStop(at);
    },
    water(o: ArrayLike<number>[], lines: ArrayLike<number>[] = [], known: readonly Place[] = []): void {
      places = known;
      outlines = o;
      roads = lines;
      base = Infinity;
      floor = NaN;
      was = -1;
      weights.fill(0);
      nextWater = 0;
    },
    horn(at: number): void {
      if (horning) horning.held = true; // a held key repeats: keep sounding
      else hornStart(at, vehicle); // nothing on foot, afloat or in the sky
    },
    /** The horn key came up: the horn stops once it has peeped. */
    hornUp(): void {
      if (horning) horning.held = false;
    },
    update(state: State, at: number, dt: number, radio = false, speaking = false, outside: Air = { night: 0, rain: 0 }): void {
      const x = state[0], y = state[1], z = state[2], speed = state[3], told = state.length > 15;
      surface = told ? state[11] : ASPHALT;
      vehicle = state.length > 5 ? (state[5] === HELICOPTER ? HELICOPTER : clamp(Math.round(state[5]), 0, GLIDER)) : SCOOTER; // on foot or afloat every engine fades out
      // The throttle, read from the acceleration (smoothed: frame times wobble).
      if (was === -1 && vehicle < weights.length) weights[vehicle] = 1;
      if (vehicle !== was) {
        lastSpeed = speed;
        accel = pull = 0;
        phase = 0.65;
        hornStop(at);
      }
      if (dt > 0) {
        accel += ((Math.abs(speed) - Math.abs(lastSpeed)) / dt - accel) * Math.min(1, dt / 0.25);
        const want = Math.abs(speed) < 0.3 && accel < 0.3 ? 0 : throttleFrom(accel); // standing still is idling
        pull += (want - pull) * Math.min(1, dt / 0.15);
      }
      lastSpeed = speed;
      // Only the ridden vehicle's box shifts; the others wait in first.
      if (vehicle === CAR) shiftGear(carBox, speed, pull, dt);
      else { carBox.gear = 0; carBox.since = 1; }
      if (carBox.gear !== carGear) upshift = carBox.gear > carGear;
      carGear = carBox.gear;
      crossfade(weights, vehicle, dt);
      if (vehicle === SCOOTER && was !== SCOOTER && Math.abs(speed) < 1) {
        shot('scooter-start', at, 0.5, 1, 0, 12000, 0, undefined, engines);
        started = at;
      }
      if (was === SCOOTER && vehicle === FOOT) shot('stand', at + 0.25, 0.4, 1, 0, 9000, 0, undefined, effects);
      was = vehicle;
      const beats = cadence(vehicle === GLIDER && running ? FOOT : vehicle, speed);
      if (!beats) phase = 0.65;
      else if (!(vehicle === FOOT && jump.aloft()) && (phase += dt * beats) >= 1) {
        phase %= 1;
        if (vehicle === BOAT) {
          side = -side;
          step = 1 - step;
          shot(PADDLES[step], at, 0.45, 0.93 + rng() * 0.12, 0.5 * side, 8500, 0, undefined, effects);
        } else ground.step(at, surface, clamp((Math.abs(speed) - 1.2) / 3));
      }
      if (vehicle === FOOT && jump(y, dt)) ground.land(at, surface);
      // The ground, for the height while flying: wherever the wheels last were (or the lowest seen). The lowest
      // ground ever seen is the lake shore: the higher above it, the more the hills take over from the town.
      if (Number.isNaN(floor) || (vehicle !== PLANE && vehicle !== HELICOPTER && (vehicle !== GLIDER || running)) || y < floor) floor = y;
      base = Math.min(base, floor);
      if (horning && !horning.held && at >= horning.from + 0.16) hornStop(at);
      if (at >= nextWater) {
        street = roads.length ? 1 - smoothstep(18, 180, waterDistance(roads, x, z, false)) : 1;
        near = 1 - smoothstep(10, 120, waterDistance(outlines, x, z));
        for (const s of special) {
          s.near = 0;
          for (const p of places) if (p.sound === s.name) s.near = Math.max(s.near, 1 - smoothstep(0.25 * p.radius, p.radius, Math.hypot(p.x - x, p.z - z)));
        }
        nextWater = at + 0.5;
      }
      const hour = outside.hour ?? 12;
      const air = altitudeFade(y - floor), up = smoothstep(60, 300, floor - base), shore = vehicle === BOAT ? 1 : near;
      place.town = air * street * (1 - up) * (1 - 0.65 * shore);
      place.lake = air * shore;
      place.hills = air * Math.max(up, (1 - street) * (1 - 0.8 * shore));
      // Far-off sounds due in the next moment, each from its own seed, as loud as the place makes them.
      const calm = (1 - outside.night) * (1 - outside.rain), song = calm * chorus(hour); // birds sit out the night and the rain
      const strike = outside.strike ?? 0;
      if (outside.rain > 0.5 || strike) want('thunder');
      if (outside.night > 0.5) (want('dog-1'), want('dog-2'));
      if (struck < 0 || !strike) struck = strike; // one from before we came
      else if (strike !== struck) {
        // Its thunder comes as late as it is far, and duller.
        const away = outside.strikeDistance ?? 3000, late = away / 340 - (outside.strikeAge ?? 0);
        struck = strike;
        if (late > -1) shot('thunder', at + Math.max(0, late), 1.3 / (1 + away / 2500), 0.9 + rng() * 0.2, 0.6 * Math.sin((outside.strikeBearing ?? 0) + (state[4] ?? 0)), 6000 / (1 + away / 1500));
      }
      schedule ??= createScheduler(seed ^ 0x5bd1e995, at);
      schedule.take(at + 0.25, due);
      for (let i = 0; i < due.length; i++) {
        const e = due[i];
        if (e.at < at - 1) continue; // missed while asleep: let it go
        const level =
          e.kind === 'bird' ? air * (0.5 + 0.5 * Math.max(shore, up)) * song
          : e.kind === 'cuckoo' ? air * (0.2 + 0.4 * shore + 0.8 * up) * song
          : e.kind === 'dog' ? air * outside.night * (1 - 0.7 * outside.rain)
          : e.kind === 'crow' ? air * (1 - 0.5 * up) * calm
          : place.town * bustle(hour) * (1 - 0.5 * outside.night); // honks and bells
        if (level > 0.05) {
          const r = random(e.seed), distance = 10 + 65 * r();
          const pan = 0.85 * Math.sin(r() * 2 * Math.PI - (state[4] ?? 0));
          far[e.kind](Math.max(at, e.at), r, level * 26 / (16 + distance), pan);
        }
      }
      if (at - lastSet < 0.03) return; // the parameters glide anyway: 30 updates a second are plenty
      lastSet = at;
      glide(engines.gain, speaking ? 0.4 : radio ? 0.7 : 1, at, speaking ? 0.08 : 0.35); // whoever speaks is understood over the engine and the rain
      glide(ambience.gain, speaking ? 0.35 : 1, at, speaking ? 0.06 : 0.35);

      const big = garage > 2, silent = garage === 1 || garage === 2; // garage.ts CARS
      if (vehicle === CAR && big) for (const f of [...ENGINES[BIG], TRAIL[BIG]]) want(f[0]);
      const v = Math.abs(speed), road = clamp(v / 17), drive = clamp(v / 33), sky = clamp(v / 60);
      // The revs and the throttle, as the engine has them, or guessed. An engine left behind idles as it fades.
      const cPull = upshift ? pull * smoothstep(0.1, 0.4, carBox.since) : pull; // the car lifts for the clutch
      for (let k = 0; k < voices.length; k++) {
        const car = k === CAR || k === BIG, ridden = (car ? CAR : k) === vehicle;
        load[k] = !ridden ? 0 : told ? state[7] : car ? cPull : pull;
        rpm[k] = !ridden ? (k === SCOOTER ? (weights[k] > 0 ? BELT.idle : 0) : car ? CAR_BOX.idle : 1100)
          : told ? state[8]
          : k === SCOOTER ? revs(speed, belt.gear, pull, BELT)
          : car ? revs(speed, carBox.gear, cPull)
          : propRpm(speed, pull);
      }
      if (at < started + 0.7) rpm[SCOOTER] = 0; // still on the starter
      for (const voice of voices) {
        const k = voice.v, [shut, wide, quiet, level] = TONE[k];
        glide(voice.tone.frequency, shut + (wide - shut) * load[k] ** 1.5, at, 0.06);
        const heard = k === CAR ? (big || silent ? 0 : weights[CAR]) : k === BIG ? (big ? weights[CAR] : 0) : weights[k];
        glide(voice.out.gain, level * Math.sin((heard * Math.PI) / 2), at, 0.03);
        if (k === SCOOTER) {
          // A hand is never quite still on the throttle and the belt creeps: the revs wander. Once the speed holds the
          // engine settles, for all the throttle is open.
          const top = 0.82 * BELT.redline, strain = load[k] * (0.6 + 0.4 * pull);
          voice.turn?.(rpm[k] * (1 + 0.012 * (0.4 * Math.sin(at * 1.7) + 0.3 * Math.sin(at * 4.1 + 1) + 0.5 * Math.sin(at * 0.63 + 2))), strain, at);
          glide(voice.buzz.gain, -11 * smoothstep(3500, top, rpm[k]), at, 0.1);
          glide(voice.level.gain, engineLevel(rpm[k], strain, BELT.idle, top), at, 0.04);
          continue;
        }
        loopMix(voice.rpms, rpm[k], voice.gains);
        // Overrun takes over on lift, but not at idle. The exterior prop is audible even under power.
        const mix = !voice.trail.src ? 0 : k === PLANE ? 0.78 - 0.25 * load[k] : 0.85 * (1 - load[k]) * smoothstep(900, 1750, rpm[k]);
        const main = Math.cos(mix * Math.PI / 2);
        glide(voice.trail.g.gain, Math.sin(mix * Math.PI / 2), at, 0.07);
        if (voice.trail.src) glide(voice.trail.src.playbackRate, rpm[k] / TRAIL[k][1], at, 0.06);
        for (let i = 0; i < voice.parts.length; i++) {
          const part = voice.parts[i];
          glide(part.g.gain, main * voice.gains[i], at, 0.07);
          if (part.src) glide(part.src.playbackRate, rpm[k] / voice.rpms[i], at, 0.05);
        }
        glide(voice.level.gain, quiet + (1 - quiet) * load[k], at, 0.05);
      }
      // An older engine doesn't say what is under the plane's wheels: it flies.
      const wheels = weights[SCOOTER] + weights[CAR] + (told ? weights[PLANE] : 0);
      ground.roll(at, wheels, weights[SCOOTER] > 0.5 ? 0 : 1, speed, surface, told ? state[10] : 0, told ? state[12] : 0, told ? state[14] : 0);
      passing.update(at, x, y, z, speed, state[4] ?? 0, told ? state[14] : 0, vehicle === SCOOTER || vehicle === CAR || vehicle === FOOT);
      glide(glass.frequency, 16000 - 12500 * weights[CAR], at, 0.2);
      const lifting = vehicle === HELICOPTER ? 1 : 0, pulls = lifting && told ? state[7] : 0;
      glide(rotor.gain, lifting * (0.6 + 0.3 * pulls), at, 0.3);
      glide(rotorTone.frequency, 1600 + 4200 * pulls, at, 0.2);
      if (beating) glide(beating.playbackRate, 1.08 + 0.06 * pulls, at, 0.3); // a light machine's three blades
      // Wind: open on the bike, hushed in the car, loud and bright in the sky.
      const rush = vehicle === GLIDER && !running ? clamp(v / 15) : 0; // nothing between a paraglider's ears and the wind
      glide(wind.gain, 0.5 * rush + weights[SCOOTER] * 0.7 * road ** 2 + weights[CAR] * 0.1 * drive ** 2 + (weights[PLANE] + 0.7 * lifting) * 0.6 * sky ** 2, at, 0.1);
      glide(windTone.frequency, 400 + 1600 * weights[SCOOTER] * road + 5000 * weights[PLANE] * sky + 1500 * rush, at, 0.1);
      // The places fade as the plane climbs.
      // Where a place has its own sound the street gives way to it; the vehicles close by are not in the bed (passing.ts).
      let own = 0;
      for (const s of special) {
        const level = air * s.near * s.hours(hour) * (s.name === 'aarti' ? 1 : 1 - 0.6 * outside.rain);
        s.play(level, at);
        own = Math.max(own, level);
      }
      glide(town.gain, 0.95 * place.town * bustle(hour) * (1 - 0.5 * own), at, 0.4);
      const dark = air * outside.night * (1 - 0.8 * outside.rain);
      crickets(0.7 * dark * (1 - 0.65 * place.town), at);
      frogs(0.6 * air * outside.night * shore * (0.35 + 0.65 * (told ? state[14] : 0)), at);
      const blow = Math.hypot(outside.windX ?? 0, outside.windZ ?? 0);
      glide(breeze.gain, 0.7 * clamp(blow / 12) * (0.25 + 0.75 * Math.max(up, 1 - air)), at, 0.8);
      glide(breezeTone.frequency, 260 + 60 * blow, at, 0.8);
      glide(lake.gain, 1.2 * place.lake, at, 0.4);
      glide(hills.gain, 0.74 * place.hills * (0.12 + 0.88 * song), at, 0.4);
      // Rain: all round in the open, a drumming overhead in the car.
      glide(rain.gain, 1.5 * Math.sqrt(outside.rain) * (0.3 + 0.7 * air), at, 0.4);
      glide(rainTone.frequency, 9000 - 7600 * weights[CAR], at, 0.3);
    },
  };
}

// --- The live sound: one AudioContext for the whole visit, started on the first Play.

export function createGameSound(seed = 20261126): GameSound {
  let ctx: AudioContext | null = null;
  let sound: ReturnType<typeof buildSound> | null = null;
  let paused = true, last = 0, sleep = 0;
  let outlines: ArrayLike<number>[] = [], roads: ArrayLike<number>[] = [], places: readonly Place[] = [];
  let speech: GainNode | null = null;

  function start(): boolean {
    if (ctx) return true;
    const AC = window.AudioContext ?? (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
    if (!AC) return false;
    const c = (ctx = new AC({ latencyHint: 'balanced' })); // bigger buffers: less work on a weak laptop
    speech = c.createGain();
    // The start's recordings download now, after Play, and the sound comes in with them; the rest follow quietly.
    void Promise.all([loadEngines(c), fetchClips(FIRST)]).then(() => {
      const s = buildSound(c, clips, seed, (name) => void fetchClips([name]));
      speech!.connect(s.speech);
      s.water(outlines, roads, places);
      s.car(garage);
      // Browsers only start audio after a gesture: any key or click while riding wakes it (Play usually already has).
      const wake = () => !paused && !document.hidden && c.state !== 'running' && void c.resume();
      window.addEventListener('keydown', wake, true);
      window.addEventListener('pointerdown', wake, true);
      window.addEventListener('keyup', (e) => e.code === 'KeyH' && s.hornUp()); // game.ts honks on KeyH
      window.addEventListener('blur', () => s.hornUp());
      window.addEventListener('saptara-sound', () => s.levels(saved(), c.currentTime)); // the settings, changed on the menu (menu.ts)
      document.addEventListener('visibilitychange', () => (document.hidden ? void c.suspend() : wake()));
      sound = s;
      if (!paused) {
        s.levels(saved(), c.currentTime);
        s.fade(true, c.currentTime, 0.6); // out of the front page's own lake
      }
      void fetchClips(LATER);
    });
    return true;
  }
  const doze = (ms: number) => {
    window.clearTimeout(sleep);
    sleep = window.setTimeout(() => paused && void ctx?.suspend(), ms);
  };
  const clips = new Map<string, AudioBuffer | null>();
  const fetchClips = (names: readonly string[]) => Promise.all(names.map(async (name) => {
    if (clips.has(name)) return;
    clips.set(name, null); // asked for
    clips.set(name, await loadAudio(ctx!, name));
    sound?.arrived(name);
  }));
  let garage = 0, taken = -1; // the vehicle whose own recordings were last asked for

  return {
    update(state, radio, speaking, air) {
      if (!ctx || !sound || paused) return;
      const now = performance.now(), dt = Math.min(0.1, (now - last) / 1000);
      last = now;
      if (state[5] !== taken) void fetchClips(OWN[(taken = state[5])] ?? []);
      sound.update(state, ctx.currentTime, dt, radio, speaking, air);
    },
    cue(kind) {
      if (!ctx || !sound || (paused && !(kind in TOUCHES))) return;
      if (paused) {
        if (!saved().on) return;
        void ctx.resume(); // for as long as it takes
        doze(900);
      }
      sound.cue(kind, ctx.currentTime);
    },
    events(records) {
      if (!ctx || !sound || paused) return;
      for (let i = 0; i + 2 < records.length; i += 3) sound.event(records[i], records[i + 1], records[i + 2], ctx.currentTime);
    },
    car(which) {
      garage = which;
      sound?.car(which);
    },
    near(records) {
      if (ctx && sound && !paused) sound.near(records, ctx.currentTime);
    },
    glide(climb, grounded) {
      if (ctx && sound && !paused) sound.glide(climb, grounded, ctx.currentTime);
    },
    horn() {
      if (ctx && sound && !paused) sound.horn(ctx.currentTime);
    },
    pause() {
      if (!ctx || paused) return;
      paused = true;
      sound?.fade(false, ctx.currentTime);
      doze(400); // faded: stop the work too
    },
    resume() {
      const settings = saved(); // the landing page may have changed them since
      if (!settings.on || !start()) return null;
      const c = ctx!;
      paused = false;
      last = performance.now();
      window.clearTimeout(sleep);
      if (!document.hidden) void c.resume();
      sound?.levels(settings, c.currentTime);
      sound?.fade(true, c.currentTime);
      return speech;
    },
    water(o, lines, known = []) {
      outlines = o;
      roads = lines;
      places = known;
      sound?.water(o, lines, known);
    },
  };
}
