// The host: the voice that welcomes the player after Play and has a word at the big moments, in Nepali, with the words
// on screen. The lines are content/host.json, spoken by Ampixa's Nepali TTS (pipeline/voices/characters.py --who host).
// One host serves the landing page and another the ride; neither ever stops the player from playing.

import data from '../../content/host.json';
import { random } from './audio';
import type { SkyNow } from './sky';
import './host.css';

export type Moment = 'welcome' | 'back' | 'map' | 'gandaki' | 'province' | 'car' | 'bike' | 'boat' | 'swim' | 'dive' | 'crash' | 'plane' | 'glider' | 'night' | 'rain';
interface Line {
  id: string;
  on: string;
  ne: string;
  en: string;
}
export const HOST: readonly Line[] = data.lines;

const WELCOMED = 'saptara-welcomed'; // set once a player has heard the whole welcome
const GAP = 12; // seconds of quiet between two moments
const FRESH = 4; // a moment is spoken of within this many seconds, or not at all
const AGAIN = 90; // seconds before the same moment is spoken of again; only crashes are
const HARD = 3; // m/s lost in a crash worth a word
const WATER = 5; // `state()[11]`

/** What the ride is doing, as the guide needs it. */
export interface Scene {
  vehicle: number;
  swimming: boolean;
  night: boolean;
  rain: boolean;
}

/** Decides what is worth a word, and when: something the player just did, once a visit, with quiet in between. */
export function createGuide() {
  const said = new Map<Moment, number>();
  let was: Scene | null = null, due: Moment | null = null, until = 0, next = 0;
  const RIDES: Record<number, Moment> = { 0: 'bike', 1: 'car', 2: 'plane', 4: 'boat', 5: 'glider', 7: 'plane' };
  return {
    /** Something happened: it is said at the next chance. */
    note(m: Moment, now: number): void {
      const last = said.get(m);
      if (last !== undefined && (m !== 'crash' || now - last < AGAIN)) return;
      due = m;
      until = now + FRESH;
    },
    /** Every frame: the moment to speak of now, or null. `free`: nobody is talking and the player is in the ride. */
    take(now: number, s: Scene, free: boolean): Moment | null {
      if (was) {
        if (s.vehicle !== was.vehicle && RIDES[s.vehicle]) this.note(RIDES[s.vehicle], now);
        if (s.swimming && !was.swimming) this.note('swim', now);
        if (s.night && !was.night) this.note('night', now);
        if (s.rain && !was.rain) this.note('rain', now);
      }
      was = { ...s };
      if (due && now > until) due = null;
      if (!due || !free || now < next) return null;
      const m = due;
      due = null;
      said.set(m, now);
      return m;
    },
    /** Someone finished talking. */
    rest(now: number): void {
      next = now + GAP;
    },
  };
}

/** `duck` hears when the host starts and stops, to turn the music down meanwhile. */
export function createHost(duck: (on: boolean) => void = () => {}) {
  const rng = random(20261226);
  const el = document.createElement('p'), words = document.createElement('span'), meaning = document.createElement('span'), by = document.createElement('small');
  el.className = 'host gloss';
  el.hidden = true;
  words.lang = 'ne';
  meaning.lang = 'en';
  by.lang = 'en';
  by.textContent = 'Voice by Ampixa';
  el.append(words, meaning, by);
  const guide = createGuide();
  const scene: Scene = { vehicle: 0, swimming: false, night: false, rain: false };
  const buffers = new Map<string, Promise<AudioBuffer | null>>();
  let lang: 'en' | 'ne' = 'en', out: AudioNode | null = null, paused = true;
  let queue: Line[] = [], busy = false, visit = 0, source: AudioBufferSourceNode | null = null, timer = 0;
  let welcome = false; // still to be said in this ride
  let wasBusy = false;

  const seconds = () => performance.now() / 1000;
  const of = (m: Moment) => HOST.filter((l) => l.on === m);

  function load(id: string): Promise<AudioBuffer | null> {
    let b = buffers.get(id);
    if (!b) {
      const ctx = out!.context;
      b = fetch(`${import.meta.env.BASE_URL}voices/${id}.mp3`)
        .then((r) => (r.ok ? r.arrayBuffer() : Promise.reject(new Error(`${id}: HTTP ${r.status}`))))
        .then((bytes) => ctx.decodeAudioData(bytes))
        .catch(() => (buffers.delete(id), null)); // its words still show
      buffers.set(id, b);
    }
    return b;
  }

  function finish(): void {
    busy = false;
    el.hidden = true;
    guide.rest(seconds());
    duck(false);
  }

  async function next(): Promise<void> {
    const line = queue.shift(), current = visit;
    if (!line) return finish();
    if (queue[0] && out) void load(queue[0].id); // no wait between two lines
    const buffer = out && (await load(line.id));
    if (current !== visit) return;
    words.textContent = line.ne;
    meaning.textContent = lang === 'en' ? line.en : '';
    el.hidden = false;
    const read = 900 + 45 * (line.ne.length + (lang === 'en' ? line.en.length : 0)); // ms, without a voice
    const then = (ms: number) => (timer = window.setTimeout(() => void next(), ms));
    if (!buffer || !out) return void then(read);
    const s = (source = new AudioBufferSourceNode(out.context, { buffer }));
    s.connect(out);
    s.onended = () => {
      s.disconnect();
      if (source !== s) return; // cut off by `pause`
      source = null;
      if (line.on === 'welcome' && !queue.length) remember();
      then(queue.length ? 250 : 900); // a breath, or time for the eye
    };
    s.start();
  }

  function remember(): void {
    try {
      localStorage.setItem(WELCOMED, '1');
    } catch {} // no storage: welcomed anew next time
  }
  function known(): boolean {
    try {
      return !!localStorage.getItem(WELCOMED);
    } catch {
      return false;
    }
  }

  function tell(m: Moment): void {
    if (paused) return;
    hush();
    const lines = of(m);
    queue = m === 'welcome' ? lines : [lines[Math.floor(rng() * lines.length)]];
    busy = true;
    duck(true);
    void next();
  }

  /** Stops mid-word. */
  function hush(): void {
    visit++;
    clearTimeout(timer);
    queue = [];
    const s = source;
    source = null;
    s?.stop();
    if (busy) finish();
  }

  return {
    el,
    /** A ride (or a page) begins: its language, and a welcome once `frame` finds the player there. */
    start(l: 'en' | 'ne'): void {
      lang = l;
      welcome = true;
    },
    resume(to: AudioNode | null): void {
      if (to && out && to.context !== out.context) buffers.clear();
      out = to;
      paused = false;
    },
    pause(): void {
      paused = true;
      hush();
    },
    tell,
    /** The engine's `take_events()` records. */
    events(ev: ArrayLike<number>): void {
      for (let k = 0; k + 2 < ev.length; k += 3) {
        if (ev[k] === 34 && ev[k + 1] === 1) guide.note('dive', seconds());
        if (ev[k] === 30 && ev[k + 2] < 2 && ev[k + 1] > HARD) guide.note('crash', seconds()); // a wall or a vehicle
      }
    },
    /** Every frame, with the engine's state and the sky. `taken`: someone else is talking, or something lies over the ride. */
    frame(st: ArrayLike<number>, air: SkyNow | null | undefined, taken: boolean): void {
      if (paused) return;
      if (welcome && !taken) {
        welcome = false;
        tell(known() ? 'back' : 'welcome');
      }
      scene.vehicle = st[5];
      scene.swimming = st[5] === 3 && st[11] === WATER;
      scene.night = !!air && air.night > 0.5;
      scene.rain = !!air && air.rain > 0.5;
      const m = guide.take(seconds(), scene, !busy && !taken);
      if (m) tell(m);
    },
    get speaking(): boolean {
      return !!source;
    },
    /** Between the first word and the last. */
    get busy(): boolean {
      return busy;
    },
  };
}
