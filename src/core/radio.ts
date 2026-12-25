// The car radio (spec S9): real Nepali stations from content/radio.json, each played straight from the station's own
// public stream in a plain <audio> element, so no stream needs CORS and nothing passes through our servers. R in the car
// turns the dial: off, each station in turn, off again. A station that won't play is skipped for a while with a note.

import data from '../../content/radio.json';
import { saved } from '../ui/landing/sound';

type Lang = 'en' | 'ne';

export interface Station {
  id: string;
  name: Readonly<Record<Lang, string>>;
  city: string;
  frequency: string;
  homepage: string;
  stream: string;
}

export const STATIONS: readonly Station[] = data.stations;
const MASTER = 0.55; // an already mastered broadcast sits just above the ducked engine
const TUNE_TIMEOUT = 15000; // ms for a stream to start before it counts as offline (slow mobile data needs a while)
const OFFLINE_FOR = 120000; // ms a failed station is skipped before it's tried again

/** The dial after one press of R from `at` (-1 is off): the next station `skip` allows, or off after the last. */
export function nextStation(at: number, count: number, skip: (i: number) => boolean = () => false): number {
  for (let i = at + 1; i < count; i++) if (!skip(i)) return i;
  return -1;
}

const TEXT: Record<Lang, { off: string; offline: (name: string) => string; muted: string }> = {
  en: { off: 'Radio off', offline: (name) => `${name}: station offline`, muted: 'Sound is off in the settings' },
  ne: { off: 'रेडियो बन्द', offline: (name) => `${name}: प्रसारण आइरहेको छैन`, muted: 'सेटिङमा आवाज बन्द छ' },
};

export interface Radio {
  /** R in the car: the next station, or off after the last. `lang` is the language of the notes it shows. */
  next(lang: Lang): void;
  /** Off: the player left the car or the game. */
  off(): void;
  /** Quiet while the map is open; `resume` tunes back in to the same station. */
  pause(): void;
  resume(): void;
  /** Whether a station is on the dial (playing, tuning or paused). */
  readonly on: boolean;
  readonly playing: boolean;
}

/** The radio; `show` puts a short note on screen (a station's name, "Radio off", "station offline"). */
export function createRadio(show: (text: string) => void, stations: readonly Station[] = STATIONS): Radio {
  let audio: HTMLAudioElement | null = null;
  let playing = false;
  let at = -1, lang: Lang = 'en', paused = false, timer = 0;
  const offlineUntil = new Float64Array(stations.length);

  const hls = (s: Station) => s.stream.includes('.m3u8');
  // Not every browser plays HLS without a library (we add none): skip those stations there.
  const playable = (i: number) => !hls(stations[i]) || !!audio?.canPlayType('application/vnd.apple.mpegurl');
  const skip = (i: number) => !playable(i) || offlineUntil[i] > performance.now();

  function element(): HTMLAudioElement {
    if (audio) return audio;
    const a = new Audio();
    a.preload = 'none';
    a.addEventListener('playing', () => {
      window.clearTimeout(timer);
      playing = at >= 0 && !paused && a.volume > 0;
    });
    a.addEventListener('waiting', () => { playing = false; });
    a.addEventListener('error', () => at >= 0 && a.getAttribute('src') && fail(at));
    document.addEventListener('visibilitychange', () => (document.hidden ? silence() : at >= 0 && !paused && tune(at)));
    return (audio = a);
  }

  function silence(): void {
    playing = false;
    window.clearTimeout(timer);
    if (!audio) return;
    audio.pause();
    audio.removeAttribute('src'); // a live stream keeps downloading until its source goes
    audio.load();
  }

  function tune(i: number): void {
    playing = false;
    const a = element(), s = stations[i];
    a.volume = MASTER * saved().music;
    a.src = s.stream; // a fresh load joins the broadcast live
    window.clearTimeout(timer);
    timer = window.setTimeout(() => fail(i), TUNE_TIMEOUT);
    a.play().catch(() => fail(i));
  }

  function fail(i: number): void {
    if (i !== at) return; // the dial has moved on already
    offlineUntil[i] = performance.now() + OFFLINE_FOR;
    const name = stations[i].name[lang];
    at = nextStation(at, stations.length, skip);
    if (at < 0) {
      silence();
      show(TEXT[lang].offline(name));
    } else {
      show(`${TEXT[lang].offline(name)} · ${label(stations[at])}`);
      tune(at);
    }
  }

  const label = (s: Station) => `${s.name[lang]} ${s.frequency}`;

  return {
    next(l) {
      lang = l;
      element();
      if (at < 0 && !saved().on) return show(TEXT[lang].muted);
      at = nextStation(at, stations.length, skip);
      if (at < 0) {
        silence();
        show(TEXT[lang].off);
        return;
      }
      show(label(stations[at]));
      if (!paused) tune(at);
    },
    off() {
      if (at < 0) return;
      at = -1;
      silence();
    },
    pause() {
      paused = true;
      silence();
    },
    resume() {
      paused = false;
      if (at >= 0 && !saved().on) at = -1; // sound was switched off on the landing page meanwhile
      if (at >= 0 && !document.hidden) tune(at);
    },
    get playing() {
      return playing;
    },
    get on() {
      return at >= 0;
    },
  };
}
