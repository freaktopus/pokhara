/**
 * The landing page's sound: a bansuri (bamboo flute), phrase by phrase with rests between, over birds in the hills and
 * small waves on the shore, from the lake through the map. A madal answers clicks, wind carries the
 * flights, a ghantee rings when a city is ready (real recordings, credits in CREDITS.md).
 *
 * Most browsers only start audio after a click or key press, so nothing is fetched or played until they allow it. The
 * settings (on/off, music and effects volume) are remembered.
 */

import { loadAudio, outputBus, playLoop, random } from '../../core/audio';

export interface SoundSettings {
  on: boolean;
  music: number; // 0..1
  effects: number; // 0..1
}

const KEY = 'saptara.sound';
const MASTER = 0.6;
export function saved(): SoundSettings {
  const fallback = { on: true, music: 0.6, effects: 0.7 };
  try {
    const raw = localStorage.getItem(KEY);
    if (!raw) return fallback;
    const s = JSON.parse(raw) as Partial<SoundSettings>;
    const unit = (v: unknown, d: number) => (typeof v === 'number' && v >= 0 && v <= 1 ? v : d);
    return { on: s.on !== false, music: unit(s.music, fallback.music), effects: unit(s.effects, fallback.effects) };
  } catch {
    return fallback; // older 'off'/'on' strings, private mode
  }
}

const SONG = 0.34, HILLS = 0.2, SHORE = 0.05; // their levels
// Now and then one bird close by: which, how loud, and seconds to the next, from and to.
const CALLS = ['bulbul-1', 'bulbul-2', 'cuckoo', 'myna'], CALL = 0.12, CALL_S = [11, 26];
const CUES = ['madal-dhin', 'madal-taang', 'ghantee', 'wind'];
export const LANDING_CLIPS = [...CUES, 'bansuri', 'hills', 'lake', ...CALLS];

export function createSound() {
  const rng = random(20261212);
  const settings = saved();
  let ctx: AudioContext | null = null;
  let master: GainNode, music: GainNode, effects: GainNode;
  let wanted = false; // the song and the birds
  let bed: { out: GainNode; stop: () => void } | null = null;
  let lastHover = 0;
  const cues = new Map<string, AudioBuffer | null>(); // the short ones, ready to play at once

  function init(): boolean {
    if (ctx) return true;
    const AC = window.AudioContext ?? (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
    if (!AC) return false;
    const c = (ctx = new AC());
    const limiter = outputBus(c);
    master = gain(settings.on ? MASTER : 0);
    master.connect(limiter);
    music = gain(settings.music);
    effects = gain(settings.effects);
    music.connect(master);
    effects.connect(master);
    for (const name of CUES) void loadAudio(c, name).then((b) => cues.set(name, b));
    document.addEventListener('visibilitychange', () => void (document.hidden || !settings.on ? c.suspend() : c.resume()));
    return true;
  }

  const now = () => ctx!.currentTime;
  function gain(v: number): GainNode {
    const g = ctx!.createGain();
    g.gain.value = v;
    return g;
  }
  /** One recording, once: at `level`, `rate` times its speed, panned. */
  function play(buffer: AudioBuffer | null | undefined, to: AudioNode, level: number, rate = 1, pan = 0): AudioBufferSourceNode | null {
    if (!buffer) return null;
    const s = ctx!.createBufferSource(), g = gain(level), p = ctx!.createStereoPanner();
    s.buffer = buffer;
    s.playbackRate.value = rate;
    p.pan.value = pan;
    s.connect(g).connect(p).connect(to);
    s.start();
    return s;
  }

  /** The flute, the birds and the shore. */
  function makeBed() {
    const c = ctx!, out = gain(0), playing: AudioScheduledSourceNode[] = [];
    out.connect(music);
    let alive = true, timer = 0;
    const loop = (name: string, level: number, from?: number) =>
      void loadAudio(c, name).then((b) => {
        if (!alive || !b) return;
        const g = gain(level);
        g.connect(out);
        const src = playLoop(c, b, g, from ?? rng() * b.duration);
        if (src) playing.push(src);
      });
    loop('hills', HILLS);
    loop('lake', SHORE);
    loop('bansuri', SONG, 0);
    const call = () => {
      timer = window.setTimeout(() => {
        const name = CALLS[Math.floor(rng() * CALLS.length)];
        if (c.state === 'running') void loadAudio(c, name).then((b) => alive && play(b, out, CALL * (0.6 + 0.4 * rng()), 1, rng() * 1.4 - 0.7));
        call();
      }, 1000 * (CALL_S[0] + rng() * (CALL_S[1] - CALL_S[0])));
    };
    call();
    return {
      out,
      stop() {
        alive = false;
        clearTimeout(timer);
        for (const s of playing) s.stop();
        out.disconnect();
      },
    };
  }

  /** The music on, from the first page through the map, or off as a ride takes over. */
  function setMusic(on: boolean): void {
    if (on === wanted && (bed || !on || !ctx)) return;
    wanted = on;
    if (!ctx) return;
    const old = bed, t = now();
    if (old) {
      old.out.gain.cancelScheduledValues(t);
      old.out.gain.setValueAtTime(old.out.gain.value, t);
      old.out.gain.linearRampToValueAtTime(0, t + 2);
      window.setTimeout(() => old.stop(), 2200);
    }
    bed = null;
    if (!on) return;
    bed = makeBed();
    bed.out.gain.setValueAtTime(0, t);
    bed.out.gain.linearRampToValueAtTime(1, t + 4);
  }

  const ready = () => !!ctx && settings.on && ctx.state === 'running';
  function save(): void {
    try {
      localStorage.setItem(KEY, JSON.stringify(settings));
    } catch {
      /* private mode: just this visit */
    }
  }

  const api = {
    get settings(): Readonly<SoundSettings> {
      return settings;
    },
    get running(): boolean {
      return ctx?.state === 'running';
    },
    /** Starts at once where the browser lets this page play by itself; `resume` settles only if it does. */
    early(): void {
      const AC = window.AudioContext;
      if (!settings.on || !AC) return;
      const probe = new AC();
      void probe.resume().then(() => (void probe.close(), api.unlock()), () => {});
    },
    /** Starts audio on a gesture, when browsers allow it. */
    unlock(): void {
      if (!settings.on || (ctx && ctx.state === 'running')) return;
      if (!init()) return;
      void ctx!.resume();
      if (!bed && wanted) setMusic(true);
    },
    set(change: Partial<SoundSettings>): void {
      Object.assign(settings, change);
      save();
      if (settings.on) this.unlock();
      if (!ctx) return;
      const t = now();
      master.gain.setTargetAtTime(settings.on ? MASTER : 0, t, 0.1);
      music.gain.setTargetAtTime(settings.music, t, 0.05);
      effects.gain.setTargetAtTime(settings.effects, t, 0.05);
      if (!settings.on) window.setTimeout(() => !settings.on && void ctx!.suspend(), 500); // muted: stop the work too
    },
    playMusic: setMusic,
    /** A light madal tap as the pointer finds something it can click. */
    hover(): void {
      if (!ready() || performance.now() - lastHover < 135) return;
      lastHover = performance.now();
      play(cues.get('madal-taang'), effects, 0.075, 1.03 + rng() * 0.05);
    },
    /** A madal stroke for a click. */
    click(): void {
      if (ready()) play(cues.get('madal-dhin'), effects, 0.22, 0.97 + rng() * 0.06);
    },
    /** A flight: a gust of wind that swells and passes, rising (or falling) as it goes; longer for a city. */
    swell(seconds: number, down = false): void {
      if (!ready()) return;
      const t = now(), g = gain(0), s = playLoop(ctx!, cues.get('wind') ?? null, g);
      if (!s) return;
      g.connect(effects);
      s.playbackRate.setValueAtTime(down ? 1.25 : 0.8, t);
      s.playbackRate.linearRampToValueAtTime(down ? 0.8 : 1.25, t + seconds);
      g.gain.setValueAtTime(0, t);
      g.gain.linearRampToValueAtTime(0.14, t + seconds * 0.45);
      g.gain.linearRampToValueAtTime(0, t + seconds);
      s.stop(t + seconds + 0.05);
    },
    /** A ghantee when something lands: a city ready, Play. */
    chime(): void {
      if (ready()) play(cues.get('ghantee'), effects, 0.21);
    },
  };
  window.addEventListener('saptara-sound', () => api.set(saved())); // changed from the ride's settings (menu.ts), where the ride's own sound answers
  return api;
}
