// Everyone else, where they are: the street's scooters, motorbikes, cars and buses, other players' rides and the
// boats on the lake, from the engine's `sounds_near()` (docs/specs/shared-world.md). Each is its own engine and tyres,
// placed to the left or right, duller with distance and from behind, and pitched by how fast it comes or goes, so it
// passes by as it would. A driver held up by the player, or about to overtake, gives a short polite double horn.
// A vehicle's sound is made when it comes near and thrown away when it has gone: an empty road costs nothing.
import { playLoop, random } from './audio';
import { EngineVoice, type Take } from './engine-voice';

/** The engine's records: id, kind, x, y, z, speed (m/s), heading (rad), and in a boat the stroke (0..1). */
export const FIELDS = 8;
const BOAT = 5;
interface Kind {
  /** Its engine's loop, none for a silent one; its rate standing still, and more for each m/s; its level. */
  loop: string;
  idle: number;
  perMs: number;
  engine: number;
  /** Its tyres' level and rate, and its horn. */
  tyres: number;
  roll: number;
  horn: string;
}
const KINDS: Readonly<Record<number, Kind>> = {
  0: { loop: 'scooter', idle: 0.42, perMs: 0.06, engine: 0.8, tyres: 0.3, roll: 1.1, horn: 'bike-horn' },
  1: { loop: 'pass-bike', idle: 0.6, perMs: 0.075, engine: 1.1, tyres: 0.35, roll: 1.05, horn: 'bike-horn' },
  2: { loop: 'pass-car', idle: 0.4, perMs: 0.05, engine: 0.55, tyres: 0.75, roll: 0.95, horn: 'car-horn' },
  3: { loop: '', idle: 1, perMs: 0, engine: 0, tyres: 0.8, roll: 0.92, horn: 'car-horn' },
  4: { loop: 'pass-diesel', idle: 1, perMs: 0.06, engine: 1.1, tyres: 1, roll: 0.82, horn: 'car-horn' },
  // 5 is a boat. The city bus and the tipper, a lorry's engine; and the two fast cars.
  6: { loop: 'pass-truck', idle: 0.85, perMs: 0.05, engine: 1.4, tyres: 1.15, roll: 0.72, horn: 'car-horn' },
  7: { loop: 'v8-pull', idle: 0.45, perMs: 0.045, engine: 0.9, tyres: 0.85, roll: 0.9, horn: 'car-horn' },
};
export const PASS_CLIPS = ['pass-bike', 'pass-car', 'pass-diesel', 'pass-truck', 'v8-pull', 'paddle-1', 'paddle-2'];

const SOUND = 343; // m/s
const NEAR = 3; // metres: as loud as it gets
const FAR = 135; // the engine reports no farther than 140
const clamp = (v: number, lo = 0, hi = 1) => Math.min(hi, Math.max(lo, v));

/** How a source `right`, `up` and `ahead` of the player (m), moving away at `away` m/s, reaches them, into `out`. */
export function reach(right: number, up: number, ahead: number, away: number, out: Heard): Heard {
  const d = Math.sqrt(right * right + up * up + ahead * ahead + 2.25); // never quite inside the head
  out.level = (NEAR / Math.max(NEAR, d)) * clamp((FAR - d) / 40);
  out.pan = (0.85 * right) / d;
  out.pitch = SOUND / (SOUND + clamp(away, -60, 60));
  out.cutoff = (15000 / (1 + d / 30)) * (ahead < 0 ? 1 + (0.35 * ahead) / d : 1);
  return out;
}
export interface Heard {
  level: number;
  pan: number;
  pitch: number;
  cutoff: number;
}

/** What a driver at (`right`, `ahead`) as they see the player, both speeds along their own way, would honk about. */
export function impatient(right: number, ahead: number, speed: number, player: number): 'held' | 'passing' | null {
  if (ahead < 0 || Math.abs(right) > 3.5) return null;
  if (speed < 0.4 && ahead < 9 && Math.abs(player) < 1) return 'held';
  return speed > player + 1.5 && player > 1 && ahead < 22 ? 'passing' : null;
}

/** A scooter ridden steadily, from its recording: seconds of it as a loop with `playLoop`'s pads. */
function steady(ctx: BaseAudioContext, recording: AudioBuffer, take: Take): AudioBuffer {
  const hz = ctx.sampleRate, loop = 2.5 * hz, pad = Math.round(0.1 * hz), b = ctx.createBuffer(1, loop + 2 * pad, hz), x = b.getChannelData(0);
  new EngineVoice(recording.getChannelData(0), hz, take, random(7)).process(x, 4800, 0.4); // 100 whole cycles
  for (let i = loop; i < x.length; i++) {
    const t = clamp((i - loop) / pad);
    x[i] += (x[i - loop] - x[i]) * t; // the end turns into the start
  }
  return b;
}

interface Kit {
  ctx: BaseAudioContext;
  clip(name: string): AudioBuffer | null;
  when(name: string, use: (b: AudioBuffer) => void): void;
  shot(name: string, at: number, level: number, rate: number, pan: number, cutoff: number, offset?: number, length?: number, to?: AudioNode): unknown;
  /** One press of a horn, `length` seconds. */
  beep(name: string, at: number, level: number, rate: number, length: number, to: AudioNode): void;
  to: AudioNode;
  take: Take;
}

export function createPassing({ ctx, clip, when, shot, beep, to, take }: Kit) {
  const make = (id: number, kind: number, wet: boolean) => {
    const own = random(id * 7919 + 13), node = <T extends AudioNode>(n: T, next: AudioNode) => (n.connect(next), n);
    const pan = node(ctx.createStereoPanner(), to), tone = node(ctx.createBiquadFilter(), pan);
    const engine = node(ctx.createGain(), tone), tyres = node(ctx.createGain(), tone), spec = KINDS[kind];
    tone.type = 'lowpass';
    tone.Q.value = 0.4;
    engine.gain.value = tyres.gain.value = 0;
    for (const p of [pan.pan, tone.frequency, engine.gain, tyres.gain]) p.automationRate = 'k-rate';
    const motor = spec?.loop ? playLoop(ctx, spec.loop === 'scooter' ? scooter : clip(spec.loop), engine, own() * 10) : null;
    const road = spec ? playLoop(ctx, clip(wet ? 'roll-wet' : 'roll-asphalt'), tyres, own() * 10) : null;
    return {
      id, kind, pan, tone, engine, tyres, motor, road, own: 0.93 + 0.14 * own(), polite: own() < 0.6,
      x: 0, z: 0, y: 0, tx: 0, tz: 0, speed: 0, heading: 0, stroke: 0, push: 0, here: true, held: 0, quiet: 0, set: false,
    };
  };
  type Voice = ReturnType<typeof make>;
  let scooter: AudioBuffer | null = null;
  when('scooter', (b) => (scooter = steady(ctx, b, take)));
  const voices: Voice[] = [], heard: Heard = { level: 0, pan: 0, pitch: 1, cutoff: 0 };
  let last = -1, hush = 0, side = 0, wet = false, px = 0, py = 0, pz = 0, lastHeading = 0; // the player, a moment ago

  const drop = (i: number, at: number) => {
    const v = voices[i];
    voices.splice(i, 1);
    for (const g of [v.engine, v.tyres]) g.gain.setTargetAtTime(0, at, 0.08);
    v.motor?.stop(at + 0.6);
    v.road?.stop(at + 0.6);
    if (v.road) v.road.onended = () => v.pan.disconnect();
  };
  // Whoever came by before their recording had arrived starts again with it.
  for (const name of PASS_CLIPS) when(name, () => { while (voices.length) drop(0, ctx.currentTime); });

  return {
    /** The engine's latest records, about ten times a second. */
    near(records: ArrayLike<number>, at: number): void {
      for (const v of voices) v.here = false;
      for (let i = 0; i + FIELDS <= records.length; i += FIELDS) {
        const id = records[i], kind = records[i + 1], x = records[i + 2], z = records[i + 4], speed = records[i + 5];
        if (!KINDS[kind] && kind !== BOAT) continue; // from a newer engine
        let v = voices.find((o) => o.id === id && o.kind === kind);
        if (v && Math.hypot(x - v.tx, z - v.tz) > 25) {
          drop(voices.indexOf(v), at); // put down on another road
          v = undefined;
        }
        if (!v) {
          voices.push((v = make(id, kind, wet)));
          v.x = x;
          v.z = z;
          v.speed = speed;
          v.stroke = records[i + 7];
        }
        v.push += (clamp(4 * (speed - v.speed)) - v.push) * 0.2; // pulling away is louder
        v.here = true;
        v.tx = x;
        v.y = records[i + 3];
        v.tz = z;
        v.speed = speed;
        v.heading = records[i + 6];
        const stroke = records[i + 7];
        if (kind === BOAT && (stroke < v.stroke - 0.2 || (stroke > 0 && v.stroke === 0))) {
          const s = Math.sin(lastHeading), c = Math.cos(lastHeading), dx = x - px, dz = z - pz;
          reach(dx * c - dz * s, v.y - py, -dx * s - dz * c, 0, heard);
          shot((side = 1 - side) ? 'paddle-1' : 'paddle-2', at, 0.5 * heard.level, v.own * 0.95, heard.pan, heard.cutoff * 0.7);
        }
        v.stroke = stroke;
      }
      for (let i = voices.length - 1; i >= 0; i--) if (!voices[i].here) drop(i, at);
    },

    /** Moves them all on, some 30 times a second; `ground` whether the player is on it, in the traffic's way. */
    update(at: number, x: number, y: number, z: number, speed: number, heading: number, wetness: number, ground: boolean): void {
      const dt = last < 0 ? 0 : clamp(at - last, 0, 0.2), s = Math.sin(heading), c = Math.cos(heading);
      last = at;
      wet = wetness > 0.4;
      px = x;
      py = y;
      pz = z;
      lastHeading = heading;
      for (const v of voices) {
        const fx = -Math.sin(v.heading), fz = -Math.cos(v.heading), spec = KINDS[v.kind];
        v.tx += fx * v.speed * dt;
        v.tz += fz * v.speed * dt;
        const ease = 1 - Math.exp(-dt / 0.12);
        v.x += fx * v.speed * dt + (v.tx - v.x) * ease;
        v.z += fz * v.speed * dt + (v.tz - v.z) * ease;
        if (!spec) continue; // a boat: only its strokes
        const dx = v.x - x, dy = v.y - y, dz = v.z - z, d = Math.sqrt(dx * dx + dy * dy + dz * dz + 2.25);
        const away = (dx * (fx * v.speed + s * speed) + dz * (fz * v.speed + c * speed)) / d;
        reach(dx * c - dz * s, dy, -dx * s - dz * c, away, heard);
        const pace = Math.abs(v.speed), tau = v.set ? 0.05 : 0.001;
        v.pan.pan.setTargetAtTime(heard.pan, at, tau);
        v.tone.frequency.setTargetAtTime(heard.cutoff, at, tau);
        v.engine.gain.setTargetAtTime(heard.level * spec.engine * (0.5 + 0.3 * clamp(pace / 10) + 0.3 * v.push), at, v.set ? 0.06 : 0.25);
        v.tyres.gain.setTargetAtTime(heard.level * spec.tyres * clamp(pace / 12, 0, 1.5) ** 1.4, at, v.set ? 0.06 : 0.25);
        v.motor?.playbackRate.setTargetAtTime(heard.pitch * v.own * Math.min(1.8, spec.idle + spec.perMs * pace + 0.12 * v.push), at, v.set ? 0.08 : 0.001);
        v.road?.playbackRate.setTargetAtTime(heard.pitch * spec.roll * (0.8 + 0.02 * pace), at, tau);
        v.set = true;
        // Seen from the driver's seat: is the player in the way?
        const why = ground ? impatient(-dx * -fz + -dz * fx, -dx * fx - dz * fz, v.speed, speed * (-s * fx - c * fz)) : null;
        v.held = why === 'held' ? v.held + dt : 0;
        if (at > hush && at > v.quiet && (v.held > 2.5 || (why === 'passing' && v.polite))) {
          hush = at + 4;
          v.quiet = at + 12;
          for (const [late, length] of [[0, 0.09], [0.17, 0.12]]) beep(spec.horn, at + late, 0.4 * heard.level, v.own, length, v.tone);
        }
      }
    },
  };
}
