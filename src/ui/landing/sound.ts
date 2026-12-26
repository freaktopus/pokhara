/**
 * The landing page's sound: the song of the film (a street sarangi, then a village band), and small cues.
 *
 * Most browsers only start audio after a click or key press. The song streams, so it plays from its first piece, however
 * much the film and the ride still have to download; the cues are fetched once sound is allowed. The settings (on/off, music and effects volume) are remembered.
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

const SONG = 0.9; // as mastered for the film
const CUES = ['madal-dhin', 'madal-taang', 'ghantee', 'wind'];
export const LANDING_CLIPS = [...CUES, 'pokhara-song.m4a'];

export function createSound() {
  const rng = random(20261212);
  const settings = saved();
  let ctx: AudioContext | null = null;
  let master: GainNode, music: GainNode, effects: GainNode;
  let wanted = false; // the song
  let bed: GainNode; // the song's own level, for its fades
  let ending = 0;
  const saving = (navigator as Navigator & { connection?: { saveData?: boolean } }).connection?.saveData;
  const song = new Audio();
  song.loop = true;
  song.preload = settings.on && !saving ? 'auto' : 'none';
  song.src = `${import.meta.env.BASE_URL}audio/pokhara-song.m4a`;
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
    bed = gain(0);
    c.createMediaElementSource(song).connect(bed).connect(music);
    for (const name of CUES) void loadAudio(c, name).then((b) => cues.set(name, b));
    document.addEventListener('visibilitychange', () => {
      void (document.hidden || !settings.on ? c.suspend() : c.resume());
      sing();
    });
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

  /** The song plays while it is wanted and may be heard. A browser that refuses is asked again at the next press. */
  function sing(): void {
    if (ctx && wanted && settings.on && !document.hidden) void song.play().catch(() => {});
    else if (!ending) song.pause();
  }

  /** The music on, from the first page through the map, or off as a ride takes over. */
  function setMusic(on: boolean): void {
    wanted = on;
    if (!ctx) return;
    const t = now(), level = bed.gain.value;
    window.clearTimeout(ending);
    ending = on ? 0 : window.setTimeout(() => {
      ending = 0;
      song.pause();
      song.currentTime = 0; // from its first note when it comes back
    }, 2200);
    bed.gain.cancelScheduledValues(t);
    bed.gain.setValueAtTime(level, t);
    bed.gain.linearRampToValueAtTime(on ? SONG : 0, t + (on ? 0.15 : 2));
    sing();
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
    /** Calls back once the song first sounds. */
    heard(then: () => void): void {
      song.addEventListener('playing', then, { once: true });
    },
    /** Starts audio on a gesture, when browsers allow it. */
    unlock(): void {
      if (!settings.on || (ctx?.state === 'running' && !(wanted && song.paused))) return;
      const first = !ctx;
      if (!init()) return;
      void ctx!.resume();
      if (first) setMusic(wanted);
      else sing();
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
      if (!settings.on) window.setTimeout(() => !settings.on && (sing(), void ctx!.suspend()), 500); // muted: stop the work too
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
    /** Where the host speaks (core/host.ts), and the music out of the way while they do; null while no sound may play. */
    voice(): AudioNode | null {
      return ready() ? effects : null;
    },
    duck(on: boolean): void {
      if (ctx) music.gain.setTargetAtTime(settings.music * (on ? 0.35 : 1), now(), on ? 0.12 : 0.5);
    },
    /** A ghantee when something lands: a city ready, Play. */
    chime(): void {
      if (ready()) play(cues.get('ghantee'), effects, 0.21);
    },
  };
  window.addEventListener('saptara-sound', () => api.set(saved())); // changed from the ride's settings (menu.ts), where the ride's own sound answers
  return api;
}
