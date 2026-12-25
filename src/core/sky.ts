import './sky.css';

/** The sky on screen, for anything on the page that needs it (docs/specs/shared-world.md, "Sky and weather"). */
export interface SkyNow {
  /** The hour in Nepal, 0..24. */
  hour: number;
  /** The sun's height, degrees. */
  sun: number;
  /** Each 0..1: how dark it is, cloud, haze, rain, how wet the ground is, how far cloud hides the snow range, thunder. */
  night: number;
  cloud: number;
  haze: number;
  rain: number;
  wet: number;
  veil: number;
  storm: number;
  /** The wind at the player, m/s: toward the east and toward the south. */
  windX: number;
  windZ: number;
  /** The last lightning: a new number is a new stroke, 0 none in the last 40 s. */
  strike: number;
  /** Seconds since its flash; its thunder arrives after `strikeDistance / 340`. */
  strikeAge: number;
  /** How far off it struck, m, and where: radians clockwise from north. */
  strikeDistance: number;
  strikeBearing: number;
}

/** Reads the engine's `sky_state()` into `now`, without making anything new: it runs every frame. */
export function readSky(s: ArrayLike<number>, now: SkyNow): SkyNow {
  [now.hour, now.sun, now.night, now.cloud, now.haze, now.rain, now.wet, now.veil, now.storm, now.windX, now.windZ, now.strike, now.strikeAge] = s as number[];
  now.strikeDistance = Math.hypot(s[13], s[14]);
  now.strikeBearing = Math.atan2(s[13], -s[14]);
  return now;
}

// The hour and the weather over the city: a pill beside the way back that opens two short lists. "Live" is the real
// sky over Pokhara now, the same for every player; the others are for this player only: an hour to start from, whose
// clock then runs on (a little faster than ours), or a weather that stays.
// The engine draws it (engine/game/src/weather.rs); this file sends it the clock and the choice, and remembers that.

type Lang = 'en' | 'ne';

/** The engine's sky exports (weather.rs). */
export interface SkyEngine {
  set_clock(unix: number): void;
  set_sky(hour: number, weather: number, pace: number): void;
  sky_state(): Float32Array;
}

/** Hours in Nepal, or -1 for the real time. */
export const HOURS = { live: -1, sunrise: 6.95, day: 11.6, golden: 15.3, night: 20.1 } as const;
/** How many times as fast as ours a chosen hour's clock runs: from low sun to lamplight in about half an hour. */
const PACE = 4;
/** As the engine counts them. */
export const WEATHERS = { live: 0, clear: 1, hazy: 2, rain: 3 } as const;
export type Hour = keyof typeof HOURS;
export type Kind = keyof typeof WEATHERS;
export interface SkyChoice {
  hour: Hour;
  air: Kind;
}

/** The weather there is, in a word: what the plate says, whoever chose it. */
export type Seen = 'clear' | 'hazy' | 'cloudy' | 'drizzle' | 'rain' | 'storm';
export function weatherSeen({ rain, storm, cloud, haze }: SkyNow): Seen {
  if (rain > 0.5) return storm > 0.5 ? 'storm' : 'rain';
  return rain > 0.06 ? 'drizzle' : cloud > 0.7 ? 'cloudy' : haze > 0.45 ? 'hazy' : 'clear';
}

const TEXT: Record<Lang, { sky: string; time: string; weather: string; hours: Record<Hour, string>; airs: Record<Kind, string>; seen: Record<Seen, string> }> = {
  en: {
    sky: 'Time and weather',
    time: 'Time',
    weather: 'Weather',
    hours: { live: 'Live', sunrise: 'Sunrise', day: 'Day', golden: 'Golden hour', night: 'Night' },
    airs: { live: 'Live', clear: 'Clear', hazy: 'Hazy', rain: 'Monsoon rain' },
    seen: { clear: 'Clear', hazy: 'Hazy', cloudy: 'Cloudy', drizzle: 'Light rain', rain: 'Rain', storm: 'Thunderstorm' },
  },
  ne: {
    sky: 'समय र मौसम',
    time: 'समय',
    weather: 'मौसम',
    hours: { live: 'अहिलेको', sunrise: 'सूर्योदय', day: 'दिउँसो', golden: 'साँझको घाम', night: 'राति' },
    airs: { live: 'अहिलेको', clear: 'खुला', hazy: 'तुवाँलो', rain: 'झरी' },
    seen: { clear: 'खुला', hazy: 'तुवाँलो', cloudy: 'बादल', drizzle: 'सिमसिम पानी', rain: 'पानी', storm: 'मेघगर्जन' },
  },
};

const KEY = 'saptara.sky';

/** The remembered choice (`stored`), or for a first visit the best light: the sun low over the lake, the mountains clear. */
export function firstSky(stored: string | null): SkyChoice {
  try {
    const c = JSON.parse(stored ?? '') as Partial<SkyChoice> | null;
    if (c && Object.hasOwn(HOURS, c.hour ?? '') && Object.hasOwn(WEATHERS, c.air ?? '')) return { hour: c.hour!, air: c.air! };
  } catch {
    // nothing remembered, or not by us
  }
  return { hour: 'golden', air: 'clear' };
}

/** Which of the hours to choose from it is by now: what the list marks once a chosen clock has run on. */
export function partOfDay(hour: number): Hour {
  return hour < 5.5 || hour >= 17.75 ? 'night' : hour < 8.5 ? 'sunrise' : hour < 15 ? 'day' : 'golden';
}

function recall(): string | null {
  try {
    return localStorage.getItem(KEY);
  } catch {
    return null; // storage is blocked: every visit is a first one
  }
}

export interface SkyControl {
  el: HTMLElement;
  /** For the story, tests and screenshots: any hour and weather (`set_sky`), held still or running `pace` times as fast as ours, leaving the remembered choice alone. */
  pin(hour: number, weather: number, pace?: number): void;
  /** After `pin`: the player's own sky again, at the hour it was. */
  release(): void;
  /** Every frame: keeps the engine's clock right, and returns the sky on screen (always the same object). */
  frame(): SkyNow;
}

export function createSky(m: SkyEngine, lang: Lang, game: HTMLElement): SkyControl {
  const t = TEXT[lang];
  const now = () => Date.now() / 1000;
  const choice = firstSky(recall());
  const sky = {} as SkyNow;
  let from: number = HOURS[choice.hour]; // where the clock started, or below 0 for the real one
  let minute = -1; // on the pill
  let seen: Seen = 'clear';
  let own: number | null = null; // the player's hour while another is pinned
  const el = document.createElement('details');
  el.className = 'sky';
  const summary = document.createElement('summary');
  summary.className = 'gloss';
  summary.setAttribute('aria-label', t.sky);
  const label = document.createElement('span');
  summary.append(label);
  const card = document.createElement('div');
  card.className = 'sky-card gloss';
  el.append(summary, card);

  // The time and the weather on screen; in the lists, what is showing now.
  const show = () => {
    minute = Math.floor(sky.hour * 60);
    const clock = `${Math.floor(minute / 60)}:${String(minute % 60).padStart(2, '0')}`;
    label.textContent = (from < 0 ? `${t.hours.live} ` : '') + (lang === 'ne' ? clock.replace(/\d/g, (d) => '०१२३४५६७८९'[+d]) : clock) + ` · ${t.seen[seen]}`;
    el.dataset.hour = sky.night > 0.5 ? 'night' : 'day';
    summary.setAttribute('aria-label', `${t.sky}: ${label.textContent}`);
    const on = { hour: from < 0 ? 'live' : partOfDay(sky.hour), air: choice.air };
    for (const b of card.querySelectorAll('button')) b.setAttribute('aria-pressed', String(on[b.dataset.of as keyof SkyChoice] === b.value));
  };
  const close = () => {
    el.open = false;
    game.focus(); // the keys go back to the ride
  };
  const list = (title: string, of: keyof SkyChoice, names: Record<string, string>) => {
    const group = document.createElement('div');
    group.setAttribute('role', 'group');
    group.setAttribute('aria-label', title);
    group.append(Object.assign(document.createElement('p'), { textContent: title }));
    for (const [value, name] of Object.entries(names)) {
      const b = Object.assign(document.createElement('button'), { type: 'button', value, textContent: name });
      b.dataset.of = of;
      b.onclick = (e) => {
        Object.assign(choice, { [of]: value });
        own = null; // the player's own wish, whatever was pinned
        // Another weather comes over the hour it is by now; another hour starts where its name says.
        from = of === 'hour' ? HOURS[choice.hour] : from < 0 ? from : sky.hour;
        m.set_sky(from, WEATHERS[choice.air], PACE);
        show();
        try {
          localStorage.setItem(KEY, JSON.stringify(choice));
        } catch {
          // storage is blocked: the choice lasts for this visit
        }
        if (e.detail) close(); // a click; the keyboard stays in the list
      };
      group.append(b);
    }
    card.append(group);
  };
  list(t.time, 'hour', t.hours);
  list(t.weather, 'air', t.airs);
  el.addEventListener('keydown', (e) => {
    if (e.key === 'Escape' && el.open) close();
    e.stopPropagation(); // the game's keys are not for here
  });
  el.addEventListener('focusout', (e) => {
    if (el.open && e.relatedTarget && !el.contains(e.relatedTarget as Node)) el.open = false;
  });
  m.set_clock(now());
  m.set_sky(from, WEATHERS[choice.air], PACE);
  return {
    el,
    pin(hour, weather, pace = 0) {
      own ??= from < 0 ? from : (sky.hour ?? from);
      from = hour;
      m.set_sky(hour, weather, pace);
    },
    release() {
      if (own === null) return;
      from = own;
      own = null;
      m.set_sky(from, WEATHERS[choice.air], PACE);
    },
    frame() {
      m.set_clock(now());
      readSky(m.sky_state(), sky);
      const air = weatherSeen(sky);
      if (Math.floor(sky.hour * 60) !== minute || air !== seen) {
        seen = air;
        show();
      }
      return sky;
    },
  };
}
