import './social.css';
import type { Cue } from './sound';
import phrasesJson from '../../content/phrases.json';
import worldsJson from '../../content/worlds.json';
import { GLIDE_GAME } from './paraglide';
import { rideCode } from './garage';
import { createNet, poseFrom, serverUrl, SESSION_KEY, type Net, type WorldInfo } from './net';
import { keyless } from './touch';

// The page side of the shared world (docs/specs/shared-world.md): signing in and picking a world before a ride, then
// in the game the other players' name tags, safe-chat phrases and emotes, rupees, the ring flight's board and HUD,
// and the airport's choices. No typed text ever: everything said comes from content/phrases.json (S4).

type Lang = 'en' | 'ne';

const TEXT = {
  en: {
    connecting: 'Connecting…',
    signTitle: 'Sign in to play together',
    newTitle: 'Make your player',
    name: 'Player name',
    nameHint: '3–16 letters (a–z), numbers or _',
    password: 'Password',
    passwordHint: '8 or more characters',
    privacy: 'Everyone in your world sees this name. Pick a fun one, not your real name.',
    signIn: 'Sign in',
    create: 'Make player',
    newHere: 'New here? Make a player',
    haveOne: 'I already have a player',
    back: 'Back',
    worldsTitle: 'Choose a world',
    worldsNote: 'Everyone in the same world meets in {city}.',
    playing: '{n} playing',
    nobody: 'Nobody yet',
    full: 'Full',
    lastTime: 'Last time',
    signedInAs: 'Playing as {name}',
    signOut: 'Not you? Sign out',
    offline: 'Offline · playing alone',
    inWorld: '{world} · {n} here',
    rupees: 'Rupees',
    talk: 'Talk',
    scores: 'Scores',
    say: 'Say something',
    emotes: 'Moves',
    wave: 'Wave',
    namaste: 'Namaste',
    dance: 'Dance',
    cheer: 'Cheer',
    menuHint: 'Number or arrows to choose · Esc to go back',
    boardTitle: 'Phewa ring flight',
    glideTitle: 'Paragliding',
    otherBoard: 'Show {name}',
    points: 'Points',
    glideEmpty: 'No flights yet. Take off from Sarangkot and be the first!',
    boardSub: 'Best in {world}',
    boardWait: 'Loading…',
    boardEmpty: 'No times yet. Fly the rings from the airport and be the first!',
    boardOffline: 'Sign in and join a world to see the best players.',
    player: 'Player',
    time: 'Time',
    rings: 'Rings',
    close: 'Close',
    airportTitle: 'Welcome to the airport',
    fly: 'Fly your own plane',
    flyAbout: 'Take off and fly anywhere',
    ride: 'Ride as a passenger',
    rideAbout: 'A calm flight over Phewa toward the Annapurnas',
    ringFlight: 'Ring flight',
    ringAbout: 'Fly through the rings over the lake, fast!',
    airportHint: 'P to choose · Esc to close',
    ring: 'Rings {n} / {total}',
    finished: 'Ring flight done: {rings} of {total} rings in {time}',
    crash: 'Back at the airport',
    noAirport: 'Planes fly from the airport. It’s on your map (M)',
    earned: '+रु {n}',
    best: 'New best time!',
    joinedWorld: '{name} joined',
    leftWorld: '{name} left',
    said: '{name} says: {phrase}',
    errors: {
      name_taken: 'Someone already has that name. Try another one.',
      bad_login: 'That name and password don’t match.',
      bad_name: 'Use 3–16 letters (a–z), numbers or _, and a friendly name.',
      bad_password: 'The password needs 8 or more characters.',
      world_full: 'That world is full. Pick another one.',
      offline: 'Can’t reach the server. Try again in a moment.',
      rate: 'Slow down a little!',
      other: 'Something went wrong. Try again.',
    },
  },
  // Nepali strings: please have a native speaker review changes.
  ne: {
    connecting: 'जोडिँदै…',
    signTitle: 'सँगै खेल्न साइन इन गर्नुहोस्',
    newTitle: 'आफ्नो खेलाडी बनाउनुहोस्',
    name: 'खेलाडीको नाम',
    nameHint: '३–१६ अङ्ग्रेजी अक्षर (a–z), अङ्क वा _',
    password: 'पासवर्ड',
    passwordHint: '८ वा बढी अक्षर',
    privacy: 'तपाईंको संसारमा सबैले यो नाम देख्छन्। आफ्नो साँचो नाम होइन, रमाइलो नाम राख्नुहोस्।',
    signIn: 'साइन इन',
    create: 'खेलाडी बनाउनुहोस्',
    newHere: 'नयाँ हो? खेलाडी बनाउनुहोस्',
    haveOne: 'मेरो खेलाडी पहिल्यै छ',
    back: 'फर्कनुहोस्',
    worldsTitle: 'संसार छान्नुहोस्',
    worldsNote: 'एउटै संसारमा भएका सबै {city}मा भेटिन्छन्।',
    playing: '{n} जना खेल्दै',
    nobody: 'अहिले कोही छैन',
    full: 'भरिएको',
    lastTime: 'पछिल्लो पटक',
    signedInAs: '{name} भएर खेल्दै',
    signOut: 'तपाईं होइन? साइन आउट',
    offline: 'अफलाइन · एक्लै खेल्दै',
    inWorld: '{world} · {n} जना यहाँ',
    rupees: 'रुपैयाँ',
    talk: 'बोल्नुहोस्',
    scores: 'स्कोर',
    say: 'केही भन्नुहोस्',
    emotes: 'हाउभाउ',
    wave: 'हात हल्लाउने',
    namaste: 'नमस्ते',
    dance: 'नाच्ने',
    cheer: 'खुसी मनाउने',
    menuHint: 'छान्न अङ्क वा तीर · फर्कन Esc',
    boardTitle: 'फेवा रिङ उडान',
    glideTitle: 'प्याराग्लाइडिङ',
    otherBoard: '{name} हेर्नुहोस्',
    points: 'अङ्क',
    glideEmpty: 'अहिलेसम्म कोही उडेको छैन। सराङकोटबाट उडेर पहिलो बन्नुहोस्!',
    boardSub: '{world}का उत्कृष्ट',
    boardWait: 'लोड हुँदै…',
    boardEmpty: 'अहिलेसम्म कसैको समय छैन। विमानस्थलबाट रिङ उडान खेलेर पहिलो बन्नुहोस्!',
    boardOffline: 'उत्कृष्ट खेलाडी हेर्न साइन इन गरेर संसारमा जानुहोस्।',
    player: 'खेलाडी',
    time: 'समय',
    rings: 'रिङ',
    close: 'बन्द गर्नुहोस्',
    airportTitle: 'विमानस्थलमा स्वागत छ',
    fly: 'आफ्नै विमान उडाउनुहोस्',
    flyAbout: 'उडेर जहाँ मन लाग्छ त्यहाँ जानुहोस्',
    ride: 'यात्री भएर जानुहोस्',
    rideAbout: 'फेवा माथि अन्नपूर्णतिर शान्त उडान',
    ringFlight: 'रिङ उडान',
    ringAbout: 'तालमाथिका रिङभित्रबाट छिटो उड्नुहोस्!',
    airportHint: 'छान्न P · बन्द गर्न Esc',
    ring: 'रिङ {n} / {total}',
    finished: 'रिङ उडान सकियो: {time} मा {total} मध्ये {rings} रिङ',
    crash: 'विमानस्थलमा फर्कनुभयो',
    noAirport: 'विमान विमानस्थलबाट मात्र उड्छन्। नक्सामा हेर्नुहोस् (M)',
    earned: '+रु {n}',
    best: 'नयाँ उत्कृष्ट समय!',
    joinedWorld: '{name} आउनुभयो',
    leftWorld: '{name} जानुभयो',
    said: '{name}: {phrase}',
    errors: {
      name_taken: 'यो नाम अरू कसैले लिइसक्नुभयो। अर्को नाम राख्नुहोस्।',
      bad_login: 'नाम र पासवर्ड मिलेनन्।',
      bad_name: '३–१६ अङ्ग्रेजी अक्षर (a–z), अङ्क वा _ भएको राम्रो नाम राख्नुहोस्।',
      bad_password: 'पासवर्डमा कम्तीमा ८ अक्षर चाहिन्छ।',
      world_full: 'यो संसार भरिएको छ। अर्को छान्नुहोस्।',
      offline: 'सर्भरसँग जोडिन सकिएन। एकछिनपछि फेरि प्रयास गर्नुहोस्।',
      rate: 'अलि बिस्तारै!',
      other: 'केही गडबड भयो। फेरि प्रयास गर्नुहोस्।',
    },
  },
} satisfies Record<Lang, Record<string, string | Record<string, string>>>;

type Text = (typeof TEXT)['en'];
export type ToastKey = 'finished' | 'crash' | 'noAirport';

/** Puts values into a string's `{name}` slots. */
export const fill = (s: string, vars: Record<string, string | number> = {}) => s.replace(/\{(\w+)\}/g, (_, k: string) => String(vars[k] ?? ''));

/** An error code from the server (or `offline`, `timeout`) in the player's words. */
export function errorText(code: string, lang: Lang): string {
  const e: Record<string, string> = TEXT[lang].errors;
  return Object.hasOwn(e, code) ? e[code] : code === 'timeout' ? e.offline : e.other;
}

// Safe chat and worlds come from content/ (rule 4).
interface Phrase {
  id: number;
  en: string;
  ne: string;
}
const GROUPS: { id: string; name: Record<Lang, string>; phrases: Phrase[] }[] = phrasesJson.groups;
const PHRASES = new Map(GROUPS.flatMap((g) => g.phrases.map((p) => [p.id, p] as const)));
const WORLDS = new Map(worldsJson.worlds.map((w) => [w.id, w.name as Record<Lang, string>]));

/** A phrase in the reader's language; undefined for an id that isn't in content/phrases.json. */
export const phraseText = (id: number, lang: Lang): string | undefined => PHRASES.get(id)?.[lang];

export const worldName = (id: string, lang: Lang): string => WORLDS.get(id)?.[lang] ?? id;

/** The world to offer first: the last one if it has room, else the emptiest that isn't empty, else the first open one. */
export function defaultWorld(list: readonly WorldInfo[], last: string | null): string | undefined {
  const open = list.filter((w) => WORLDS.has(w.id) && w.players < w.cap);
  if (last && open.some((w) => w.id === last)) return last;
  const lively = open.filter((w) => w.players > 0).sort((a, b) => a.players - b.players);
  return (lively[0] ?? open[0])?.id;
}

/** "रु 1,250": rupees grouped the South Asian way, as on a price tag. */
export const formatRupees = (n: number) => `रु ${Math.round(n).toLocaleString('en-IN')}`;

/** Seconds as m:ss.s. */
export function clock(seconds: number): string {
  const tenths = Math.max(0, Math.round(seconds * 10));
  const s = (tenths % 600) / 10;
  return `${Math.floor(tenths / 600)}:${s < 10 ? '0' : ''}${s.toFixed(1)}`;
}

export const RING_GAME = 'ring_flight';
/** The boards the scores panel turns through. */
const GAMES = [RING_GAME, GLIDE_GAME];

/** The ring flight in progress, for its HUD. */
export interface RingRun {
  on: boolean;
  total: number;
  passed: number;
  /** When it started, in performance.now() ms. */
  start: number;
  /** The last finished run (s, rings), until the board after its score says whether it was a best; 0 when none. */
  lastTime: number;
  lastRings: number;
}

export interface EventUi {
  ring(): void;
  toast(key: ToastKey, vars?: Record<string, string | number>): void;
  airport(open: boolean): void;
}

/** Acts on the engine's `take_events()` records, `[kind, a, b]` each (see the spec's engine ↔ page list). */
export function onEvents(ev: ArrayLike<number>, run: RingRun, net: Pick<Net, 'send'>, ui: EventUi, now: number): void {
  for (let k = 0; k + 2 < ev.length; k += 3) {
    const a = ev[k + 1];
    const b = ev[k + 2];
    switch (ev[k]) {
      case 1: // ring flight finished: a seconds, b rings
        run.lastTime = Math.round(a * 1000) / 1000;
        run.lastRings = b;
        net.send({ t: 'score', game: RING_GAME, time: run.lastTime, rings: b, ...(run.total ? { total: run.total } : {}) });
        ui.toast('finished', { time: clock(a), rings: b, total: run.total || b });
        run.on = false;
        run.total = 0;
        break;
      case 2: // a crash: put back at the airport
        run.on = false;
        ui.toast('crash');
        break;
      case 3:
        ui.airport(true);
        break;
      case 4:
        ui.airport(false);
        break;
      case 5: // ring flight started: a rings in the course
        run.on = true;
        run.total = a;
        run.passed = 0;
        run.start = now;
        ui.airport(false);
        break;
      case 6: // a ring passed: a so far, b seconds since the start
        ui.ring();
        run.passed = a;
        run.start = now - b * 1000;
        break;
      case 7:
        ui.toast('noAirport');
        break;
      case 8: // a ring flight left before its last ring: a rings passed
        run.on = false;
        run.total = 0;
        break;
    }
  }
}

let shared: Net | null = null;
/** The one connection for the whole visit. */
export const sharedNet = () => (shared ??= createNet(server()));
const server = () => serverUrl(import.meta.env.VITE_SAPTARA_SERVER, location);

const LAST_WORLD = 'saptara.world';
function lastWorld(): string | null {
  try {
    return localStorage.getItem(LAST_WORLD);
  } catch {
    return null;
  }
}
function rememberWorld(id: string): void {
  try {
    localStorage.setItem(LAST_WORLD, id);
  } catch {
    // blocked storage: the default world is offered next time
  }
}

/** Moves focus up or down a list of buttons with the arrow keys, wrapping around. */
function arrows(e: KeyboardEvent, items: HTMLElement[]): boolean {
  const step = e.key === 'ArrowDown' || e.key === 'ArrowRight' ? 1 : e.key === 'ArrowUp' || e.key === 'ArrowLeft' ? -1 : 0;
  if (!step || !items.length) return false;
  e.preventDefault();
  const at = items.indexOf(document.activeElement as HTMLElement);
  items[(at + step + items.length) % items.length].focus();
  return true;
}

const enabled = (root: Element, selector: string) => [...root.querySelectorAll<HTMLButtonElement>(selector)].filter((b) => !b.disabled);

/**
 * Before a ride: sign in (or make a player) and choose a world, over the page. Resolves true to start the city (in a
 * world, or alone when the server can't be reached) and false when the player backs out.
 */
export async function chooseWorld(lang: Lang, city: string, host: HTMLElement): Promise<boolean> {
  if (!server()) return true; // no world server for this site: ride alone, without a wait
  const t = TEXT[lang];
  const net = sharedNet();
  const sheet = document.createElement('div');
  sheet.className = 'social-sheet';
  sheet.lang = lang;
  sheet.innerHTML = `<section class="social-card is-wait gloss" role="dialog" aria-modal="true" aria-labelledby="social-card-title">
      <h2 class="social-card-title" id="social-card-title"></h2><div class="social-card-body"></div></section>`;
  const card = sheet.querySelector<HTMLElement>('.social-card')!;
  const title = sheet.querySelector('h2')!;
  const body = sheet.querySelector<HTMLElement>('.social-card-body')!;
  title.textContent = t.connecting;
  // The page behind is out of reach while the panel is up (aria-modal alone doesn't stop Tab).
  const behind = [...host.children].filter((c): c is HTMLElement => c instanceof HTMLElement && !c.inert);
  for (const c of behind) c.inert = true;
  host.append(sheet);
  card.tabIndex = -1;
  card.focus();
  let back: () => void = () => {};
  sheet.addEventListener('keydown', (e) => {
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation(); // the landing page would fly back to Nepal too
      back();
    }
  });

  // Each step resolves with what the player did.
  const signIn = () =>
    new Promise<boolean>((done) => {
      card.classList.remove('is-wait');
      body.innerHTML = `<form class="social-form" novalidate>
          <label class="social-field"><span></span><input name="name" autocomplete="username" autocapitalize="off" spellcheck="false" maxlength="16" aria-describedby="social-name-hint" /><small id="social-name-hint"></small></label>
          <label class="social-field"><span></span><input name="password" type="password" aria-describedby="social-password-hint" /><small id="social-password-hint"></small></label>
          <p class="social-note"></p>
          <p class="social-error" role="alert"></p>
          <div class="social-actions"><button type="button" class="social-secondary"></button><button type="submit" class="social-primary gloss is-main"></button></div>
          <button type="button" class="social-switch"></button>
        </form>`;
      const form = body.querySelector('form')!;
      const [nameIn, passIn] = form.querySelectorAll('input');
      const [nameLabel, passLabel] = form.querySelectorAll('.social-field > span');
      const error = form.querySelector('.social-error')!;
      const submit = form.querySelector<HTMLButtonElement>('.social-primary')!;
      const toggle = form.querySelector<HTMLButtonElement>('.social-switch')!;
      nameLabel.textContent = t.name;
      passLabel.textContent = t.password;
      form.querySelector('#social-name-hint')!.textContent = t.nameHint;
      form.querySelector('#social-password-hint')!.textContent = t.passwordHint;
      form.querySelector('.social-note')!.textContent = t.privacy;
      form.querySelector('.social-secondary')!.textContent = t.back;
      let fresh = false; // making a new player rather than signing in
      const mode = () => {
        title.textContent = fresh ? t.newTitle : t.signTitle;
        submit.textContent = fresh ? t.create : t.signIn;
        toggle.textContent = fresh ? t.haveOne : t.newHere;
        passIn.autocomplete = fresh ? 'new-password' : 'current-password';
        error.textContent = '';
      };
      mode();
      toggle.onclick = () => {
        fresh = !fresh;
        mode();
        nameIn.focus();
      };
      back = () => done(false);
      form.querySelector<HTMLButtonElement>('.social-secondary')!.onclick = back;
      const fail = (code: string, field: HTMLInputElement | null) => {
        error.textContent = errorText(code, lang);
        nameIn.toggleAttribute('aria-invalid', field === nameIn);
        passIn.toggleAttribute('aria-invalid', field === passIn);
        field?.focus();
      };
      form.onsubmit = async (e) => {
        e.preventDefault();
        const name = nameIn.value.trim();
        // The server checks again (and runs the word filter); this only answers sooner.
        if (!/^[A-Za-z0-9_]{3,16}$/.test(name)) return fail('bad_name', nameIn);
        if (passIn.value.length < 8) return fail('bad_password', passIn);
        submit.disabled = true;
        try {
          await (fresh ? net.register(name, passIn.value) : net.login(name, passIn.value));
          done(true);
        } catch (err) {
          const code = (err as Error).message;
          fail(code, code === 'bad_password' || code === 'bad_login' ? passIn : nameIn);
        } finally {
          submit.disabled = false;
        }
      };
      nameIn.focus();
    });

  const pickWorld = () =>
    new Promise<'joined' | 'back' | 'signOut' | 'offline'>((done) => {
      card.classList.remove('is-wait');
      title.textContent = t.worldsTitle;
      body.innerHTML = `<p class="social-note"></p><ul class="social-worlds" aria-labelledby="social-card-title"></ul>
        <p class="social-error" role="alert"></p>
        <div class="social-actions"><button type="button" class="social-secondary"></button><p class="social-who"></p></div>
        <button type="button" class="social-switch"></button>`;
      body.querySelector('.social-note')!.textContent = fill(t.worldsNote, { city });
      const list = body.querySelector<HTMLElement>('.social-worlds')!;
      const error = body.querySelector('.social-error')!;
      body.querySelector('.social-who')!.textContent = fill(t.signedInAs, { name: net.me?.name ?? '' });
      back = () => done('back');
      const backButton = body.querySelector<HTMLButtonElement>('.social-secondary')!;
      backButton.textContent = t.back;
      backButton.onclick = back;
      const out = body.querySelector<HTMLButtonElement>('.social-switch')!;
      out.textContent = t.signOut;
      out.onclick = () => done('signOut');
      list.onkeydown = (e) => void arrows(e, enabled(list, 'button')); // void: returning false would cancel Enter
      const show = async () => {
        let worlds: WorldInfo[];
        try {
          worlds = await net.worlds();
        } catch {
          return done('offline');
        }
        const last = lastWorld();
        const pick = defaultWorld(worlds, last);
        list.replaceChildren();
        for (const w of worlds) {
          const names = WORLDS.get(w.id);
          if (!names) continue; // only the worlds this page knows the names of
          const li = document.createElement('li');
          li.innerHTML = `<button type="button" class="social-world"><span class="social-world-name"></span><span class="social-world-alt"></span><span class="social-world-count"></span></button>`;
          const b = li.querySelector('button')!;
          const other: Lang = lang === 'en' ? 'ne' : 'en';
          b.querySelector('.social-world-name')!.textContent = names[lang];
          const alt = b.querySelector<HTMLElement>('.social-world-alt')!;
          alt.textContent = names[other];
          alt.lang = other;
          const full = w.players >= w.cap;
          b.disabled = full;
          b.classList.toggle('is-lively', w.players > 0 && !full);
          b.querySelector('.social-world-count')!.textContent = full ? t.full : w.players ? fill(t.playing, { n: w.players }) : t.nobody;
          if (w.id === last && !full) b.dataset.tag = t.lastTime;
          b.onclick = async () => {
            for (const x of list.querySelectorAll('button')) x.disabled = true;
            try {
              await net.join(w.id);
              rememberWorld(w.id);
              done('joined');
            } catch (err) {
              const code = (err as Error).message;
              if (code === 'offline' || code === 'timeout') return done('offline');
              error.textContent = errorText(code, lang);
              void show(); // fresh counts
            }
          };
          list.append(li);
          if (w.id === pick) b.focus();
        }
      };
      void show();
    });

  try {
    if (!(await net.connect())) {
      net.close();
      return true; // no server: ride alone
    }
    for (;;) {
      if (!net.me && !(await signIn())) {
        net.close();
        return false;
      }
      const did = await pickWorld();
      if (did === 'joined') return true;
      if (did === 'back') {
        net.close();
        return false;
      }
      if (did === 'offline') {
        net.close();
        return true;
      }
      net.signOut();
      card.classList.add('is-wait');
      title.textContent = t.connecting;
      body.replaceChildren();
      if (!(await net.connect())) {
        net.close();
        return true;
      }
    }
  } finally {
    sheet.remove();
    for (const c of behind) c.inert = false;
  }
}

/**
 * Play asks nobody to sign in. Whoever has signed in before is back among the others without being asked, in the
 * world they were in last; the ride has begun meanwhile. Everyone else rides alone until they sign in.
 */
export async function rejoin(): Promise<void> {
  const net = server() ? sharedNet() : null;
  if (!net || net.world || !hasSession()) return;
  try {
    // Nobody waits for this, and a refused connection answers at once: a busy page may take its time.
    if (!(await net.connect(20_000)) || !net.me) return net.close();
    const id = defaultWorld(await net.worlds(), lastWorld());
    if (id) await net.join(id);
  } catch {
    net.close(); // full, or gone: ride alone
  }
}
const hasSession = () => {
  try {
    return localStorage.getItem(SESSION_KEY) !== null;
  } catch {
    return false;
  }
};

/** The engine's shared-world hooks (engine/game/src/lib.rs). */
export interface SocialEngine {
  set_others(records: Float32Array): void;
  set_rides(records: Float32Array): void;
  others_on_screen(): Float32Array;
  set_emote(id: number): void;
  take_events(): Float32Array;
  choose_flight(kind: number): void;
}

export interface Social {
  /** The layer over the game: name tags, bubbles, HUD and panels. */
  el: HTMLElement;
  /** Once a frame with the engine's `state()`. */
  frame(state: Float32Array): void;
  toast(text: string, sound?: Cue, kind?: string): void;
  send: Net['send'];
  /** The game's keys (T, Enter, L, P, 1–4); true when used. */
  key(e: KeyboardEvent): boolean;
  /** Back to the map: leaves the world. */
  /** `stay` keeps the world joined (only the words change). */
  stop(stay?: boolean): void;
}

const BUBBLE_MS = 5000;
const EMOTE_MS = 4000;
const TOAST_MS = 4000;
const POSE_MS = 100; // 10 Hz (S3)
const EMOTE_KEYS = ['Digit1', 'Digit2', 'Digit3', 'Digit4'];
const NUMPAD_KEYS = ['Numpad1', 'Numpad2', 'Numpad3', 'Numpad4'];

interface Tag {
  el: HTMLElement;
  name: HTMLElement;
  bubble: HTMLElement;
  label: string;
  stamps: number;
  until: number;
  seen: number;
  /** How far its bubble is lifted to clear another's, px. */
  lift: number;
  /** The bubble's size (px), measured once per phrase; 0 until then. */
  w: number;
  h: number;
}

/** The shared world in the game, over the engine's canvas (`game`, which gets the keys back when a panel closes). */
export function createSocial(m: SocialEngine, lang: Lang, game: HTMLElement, cue: (kind: Cue) => void, more: (ev: Float32Array) => void = () => {}): Social {
  const t: Text = TEXT[lang];
  const net = sharedNet();
  const el = document.createElement('div');
  el.className = 'social';
  el.innerHTML = `
    <div class="social-tags" aria-hidden="true"></div>
    <p class="social-bubble social-mine" hidden></p>
    <div class="social-state">
      <p class="social-badge gloss"></p>
      <p class="social-rupees gloss" hidden></p>
    </div>
    <div class="social-bar">
      <button type="button" class="social-key social-talk gloss"><span></span> <kbd>T</kbd></button>
      <button type="button" class="social-key social-scores gloss"><span></span> <kbd>L</kbd></button>
    </div>
    <p class="social-ring gloss" hidden><span></span> <b></b></p>
    <div class="social-toasts" role="status"></div>
    <section class="social-panel social-menu gloss" role="dialog" aria-labelledby="social-menu-title" hidden>
      <h2 id="social-menu-title"></h2><div class="social-list"></div><p class="social-hint"></p>
    </section>
    <section class="social-panel social-board gloss" role="dialog" aria-labelledby="social-board-title" hidden>
      <h2 id="social-board-title"></h2><p class="social-board-sub"></p>
      <table><thead><tr><th scope="col">#</th><th scope="col"></th><th scope="col"></th><th scope="col"></th></tr></thead><tbody></tbody></table>
      <p class="social-board-note"></p>
      <button type="button" class="social-close"></button>
      <button type="button" class="social-switch social-other"></button>
    </section>
    <section class="social-panel social-airport gloss" role="dialog" aria-labelledby="social-airport-title" hidden>
      <h2 id="social-airport-title"></h2>
      <div class="social-list">
        <button type="button" class="social-item" data-k="1"><kbd>1</kbd><span><b></b><small></small></span></button>
        <button type="button" class="social-item" data-k="2"><kbd>2</kbd><span><b></b><small></small></span></button>
        <button type="button" class="social-item" data-k="3"><kbd>3</kbd><span><b></b><small></small></span></button>
      </div>
      <p class="social-hint"></p>
    </section>
    <p class="sr-only" aria-live="polite"></p>`;
  const $ = <T extends HTMLElement = HTMLElement>(s: string) => el.querySelector<T>(s)!;
  const tagLayer = $('.social-tags');
  const mine = $('.social-mine');
  const badge = $('.social-badge');
  const rupees = $('.social-rupees');
  const ring = $('.social-ring');
  const toasts = $('.social-toasts');
  const menu = $('.social-menu');
  const menuList = menu.querySelector<HTMLElement>('.social-list')!;
  const board = $('.social-board');
  const airport = $('.social-airport');
  const live = $('[aria-live]');
  $('.social-talk span').textContent = t.talk;
  $('.social-scores span').textContent = t.scores;
  $('#social-menu-title').textContent = t.say;
  menu.querySelector('.social-hint')!.textContent = t.menuHint;
  $('.social-close').textContent = t.close;
  $('#social-airport-title').textContent = t.airportTitle;
  airport.querySelector('.social-hint')!.textContent = t.airportHint;
  airport.querySelectorAll('.social-item').forEach((b, k) => {
    b.querySelector('b')!.textContent = [t.fly, t.ride, t.ringFlight][k];
    b.querySelector('small')!.textContent = [t.flyAbout, t.rideAbout, t.ringAbout][k];
  });
  rupees.setAttribute('aria-label', t.rupees);

  const tags = new Map<number, Tag>();
  const run: RingRun = { on: false, total: 0, passed: 0, start: 0, lastTime: 0, lastRings: 0 };
  let stamp = 0;
  let emote = 0;
  let emoteUntil = 0;
  let mineUntil = 0;
  let lastPose = -Infinity;
  let inAirport = false;
  const shown = { tenths: -1, passed: -1 }; // what the ring HUD shows, redrawn only when it changes
  const bubbles = new Float32Array(4 * 40); // this frame's bubbles (x, bottom, width, height), for keeping them apart

  const say = (s: string) => (live.textContent = s); // read out by screen readers
  // Toasts stack (a ring flight's result, then its rupees), the oldest going first.
  function toast(text: string, sound: Cue = 'toast', kind: string = sound): void {
    for (const shown of toasts.children) if (shown.textContent === text) return; // once is enough ("slow down" comes in bursts)
    cue(sound);
    const p = document.createElement('p');
    p.className = 'social-toast gloss';
    p.dataset.kind = kind; // its icon and accent (social.css)
    p.textContent = text;
    toasts.append(p);
    if (toasts.children.length > 3) toasts.firstElementChild!.remove();
    setTimeout(() => p.remove(), TOAST_MS);
  }
  function showRupees(total: number): void {
    rupees.textContent = formatRupees(total);
    rupees.hidden = false;
  }
  function refreshBadge(): void {
    const world = net.status === 'online' ? net.world : null;
    badge.textContent = world ? fill(t.inWorld, { world: worldName(world, lang), n: net.players.size + 1 }) : t.offline;
    badge.classList.toggle('is-off', !world);
  }
  function tagFor(id: number): Tag {
    let tag = tags.get(id);
    if (!tag) {
      const box = document.createElement('div');
      box.className = 'social-tag';
      box.hidden = true;
      box.innerHTML = '<p class="social-bubble" hidden></p><span class="social-name gloss"></span>';
      tag = { el: box, bubble: box.firstElementChild as HTMLElement, name: box.lastElementChild as HTMLElement, label: '', stamps: 0, until: 0, seen: 0, lift: 0, w: 0, h: 0 };
      tagLayer.append(box);
      tags.set(id, tag);
    }
    return tag;
  }
  function forget(id: number): void {
    tags.get(id)?.el.remove();
    tags.delete(id);
  }
  function clearOthers(): void {
    for (const id of [...tags.keys()]) forget(id);
    m.set_others(new Float32Array(0));
  }

  // Closing a panel gives the keys back to the game unless the player moved on elsewhere.
  function closePanel(panel: HTMLElement, refocus = true): void {
    if (panel.hidden) return;
    panel.hidden = true;
    if (refocus) game.focus();
  }
  for (const panel of [menu, board, airport]) {
    panel.addEventListener('focusout', () => {
      // Deferred: re-rendering the menu moves focus inside it first.
      setTimeout(() => {
        if (!panel.hidden && !panel.contains(document.activeElement) && (panel !== airport || document.activeElement !== game)) closePanel(panel, false);
      });
    });
  }

  // The phrase menu (S4): groups, then a group's phrases; the last group is the emotes (S5).
  let group = -1;
  const emoteItems = () => [t.wave, t.namaste, t.dance, t.cheer].map((label, k) => ({ label, pick: () => startEmote(k + 1) }));
  function renderMenu(): void {
    const items =
      group < 0
        ? [...GROUPS.map((g, k) => ({ label: g.name[lang], pick: () => openGroup(k) })), { label: t.emotes, pick: () => openGroup(GROUPS.length) }]
        : group < GROUPS.length
          ? GROUPS[group].phrases.map((p) => ({ label: p[lang], pick: () => speak(p.id) }))
          : emoteItems();
    menuList.replaceChildren(
      ...items.map(({ label, pick }, k) => {
        const b = document.createElement('button');
        b.type = 'button';
        b.className = 'social-item';
        b.innerHTML = `<kbd>${k + 1}</kbd><span></span>`;
        b.lastElementChild!.textContent = label;
        b.onclick = pick;
        if (group < 0) b.setAttribute('aria-haspopup', 'true');
        return b;
      }),
    );
    if (group >= 0) {
      const b = document.createElement('button');
      b.type = 'button';
      b.className = 'social-item social-back';
      b.innerHTML = '<kbd>Esc</kbd><span></span>';
      b.lastElementChild!.textContent = t.back;
      b.onclick = () => openGroup(-1);
      menuList.append(b);
    }
    $('#social-menu-title').textContent = group < 0 ? t.say : group < GROUPS.length ? GROUPS[group].name[lang] : t.emotes;
    menuList.querySelector<HTMLElement>('button')!.focus();
  }
  function openGroup(k: number): void {
    group = k;
    renderMenu();
  }
  function openMenu(): void {
    closePanel(board, false);
    closePanel(airport, false); // P brings it back
    menu.hidden = false;
    openGroup(-1);
  }
  function speak(id: number): void {
    cue('chat');
    net.send({ t: 'say', phrase: id });
    mine.textContent = phraseText(id, lang) ?? '';
    mine.hidden = false;
    mineUntil = performance.now() + BUBBLE_MS;
    closePanel(menu);
  }
  function startEmote(n: number): void {
    emote = n;
    emoteUntil = performance.now() + EMOTE_MS;
    m.set_emote(n);
    closePanel(menu);
  }
  menu.addEventListener('keydown', (e) => {
    e.stopPropagation(); // the menu has the keys, not the game (M, H …)
    const items = [...menuList.querySelectorAll<HTMLElement>('button:not(.social-back)')];
    const n = /^(Digit|Numpad)([1-9])$/.exec(e.code);
    if (n && items[+n[2] - 1]) {
      e.preventDefault();
      items[+n[2] - 1].click();
    } else if (e.key === 'Escape' || e.key === 'Backspace' || (e.key === 'ArrowLeft' && group >= 0)) {
      e.preventDefault();
      if (group >= 0) openGroup(-1);
      else closePanel(menu);
    } else if (e.code === 'KeyT') {
      e.preventDefault();
      closePanel(menu);
    } else if (e.key === 'ArrowRight' && group < 0) {
      e.preventDefault();
      (document.activeElement as HTMLElement).click();
    } else if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      arrows(e, [...menuList.querySelectorAll<HTMLElement>('button')]);
    }
  });

  // The ring flight's board (S8), for this world.
  let shownGame = RING_GAME;
  function renderBoard(top: [string, number, number][] | null): void {
    const glide = shownGame === GLIDE_GAME;
    $('#social-board-title').textContent = glide ? t.glideTitle : t.boardTitle;
    $('.social-other').textContent = fill(t.otherBoard, { name: glide ? t.boardTitle : t.glideTitle });
    board.querySelectorAll('th').forEach((th, k) => k && (th.textContent = [t.player, t.time, glide ? t.points : t.rings][k - 1]));
    const body = board.querySelector('tbody')!;
    const note = board.querySelector('.social-board-note')!;
    body.replaceChildren();
    const world = net.status === 'online' ? net.world : null;
    board.querySelector('.social-board-sub')!.textContent = world ? fill(t.boardSub, { world: worldName(world, lang) }) : '';
    if (!world) note.textContent = t.boardOffline;
    else if (!top) note.textContent = t.boardWait;
    else note.textContent = top.length ? '' : glide ? t.glideEmpty : t.boardEmpty;
    for (const [k, [name, time, rings]] of (top ?? []).entries()) {
      const tr = document.createElement('tr');
      for (const v of [String(k + 1), String(name), clock(time), String(rings)]) tr.insertCell().textContent = v;
      if (name === net.me?.name) tr.className = 'is-me';
      body.append(tr);
    }
  }
  function openBoard(): void {
    closePanel(menu, false);
    board.hidden = false;
    renderBoard(null);
    net.send({ t: 'board', game: shownGame });
    $('.social-close').focus();
  }
  $('.social-other').onclick = () => {
    shownGame = GAMES[(GAMES.indexOf(shownGame) + 1) % GAMES.length];
    openBoard();
  };
  $('.social-close').onclick = () => closePanel(board);
  board.addEventListener('keydown', (e) => {
    e.stopPropagation();
    if (e.key === 'Escape' || e.code === 'KeyL') {
      e.preventDefault();
      closePanel(board);
    }
  });
  $('.social-talk').onclick = openMenu;
  $('.social-scores').onclick = openBoard;

  // The airport's choices (S7): shown on arriving, chosen by click, or P then arrows or 1–3.
  function showAirport(open: boolean): void {
    inAirport = open;
    if (!open) closePanel(airport, airport.contains(document.activeElement));
    else airport.hidden = false;
  }
  airport.querySelectorAll<HTMLButtonElement>('.social-item').forEach((b) => {
    b.onclick = () => {
      cue('airport');
      m.choose_flight(Number(b.dataset.k));
      closePanel(airport);
    };
  });
  airport.addEventListener('keydown', (e) => {
    e.stopPropagation();
    const items = [...airport.querySelectorAll<HTMLElement>('.social-item')];
    const n = /^(Digit|Numpad)([1-3])$/.exec(e.code);
    if (n) {
      e.preventDefault();
      items[+n[2] - 1].click();
    } else if (e.key === 'Escape' || e.code === 'KeyP') {
      e.preventDefault();
      closePanel(airport);
    } else arrows(e, items);
  });

  const ui: EventUi = {
    ring: () => cue('ring'),
    toast: (key, vars) => toast(keyless(fill(t[key], vars)), key === 'finished' ? 'finish' : 'toast'),
    airport: showAirport,
  };

  const tellRides = () => m.set_rides(new Float32Array([...net.rides].flat()));
  const off = [
    net.on('ride', tellRides),
    net.on('status', () => {
      if (net.status !== 'online') clearOthers();
      refreshBadge();
    }),
    net.on('welcome', (msg) => showRupees(msg.rupees)),
    net.on('joined', () => {
      clearOthers();
      tellRides();
      refreshBadge();
    }),
    net.on('enter', (msg) => {
      tellRides();
      say(fill(t.joinedWorld, { name: msg.name }));
      refreshBadge();
    }),
    net.on('leave', (msg) => {
      forget(msg.id);
      if (msg.name) say(fill(t.leftWorld, { name: msg.name }));
      refreshBadge();
    }),
    net.on('snap', (msg) => {
      // Everyone else, as received; the engine interpolates (S3). A malformed record is dropped, not misaligned.
      const rows = msg.players.filter((p) => Array.isArray(p) && p.length === 8);
      const records = new Float32Array(rows.length * 8);
      rows.forEach((p, k) => records.set(p, k * 8));
      m.set_others(records);
    }),
    net.on('said', (msg) => {
      const text = phraseText(msg.phrase, lang);
      if (!text || msg.id === net.me?.id) return; // our own bubble is already up
      cue('chat');
      const tag = tagFor(msg.id);
      tag.bubble.textContent = text;
      tag.bubble.hidden = false;
      tag.until = performance.now() + BUBBLE_MS;
      tag.h = 0; // measured on its next frame on screen
      tagLayer.append(tag.el); // the newest speaker in front
      say(fill(t.said, { name: net.players.get(msg.id) ?? '', phrase: text }));
    }),
    net.on('rupees', (msg) => {
      showRupees(msg.total);
      if (msg.delta > 0 && msg.why !== 'stamp') toast(fill(t.earned, { n: Math.round(msg.delta).toLocaleString('en-IN') }) + (msg.why === RING_GAME ? ` — ${t.ringFlight}` : msg.why === GLIDE_GAME ? ` — ${t.glideTitle}` : ''), 'rupees');
    }),
    net.on('board', (msg) => {
      const top = msg.top.filter((r) => Array.isArray(r) && r.length === 3);
      if (!board.hidden && msg.game === shownGame) renderBoard(top);
      if (msg.game !== RING_GAME) return;
      // The board that follows a score shows each player's best: if ours is the run just sent, it's a new best.
      if (run.lastTime && top.some(([name, time, rings]) => name === net.me?.name && rings === run.lastRings && Math.abs(time - run.lastTime) < 0.001)) toast(t.best, 'toast', 'best');
      run.lastTime = 0;
    }),
    net.on('error', (msg) => {
      if (msg.code === 'rate') toast(errorText('rate', lang), 'error', 'toast'); // phrases too fast: say so rather than drop them silently
    }),
  ];
  if (net.me) showRupees(net.me.rupees);
  tellRides();
  refreshBadge();

  return {
    el,
    toast,
    send: net.send,
    frame(state) {
      const now = performance.now();
      const ev = m.take_events();
      if (ev.length) {
        onEvents(ev, run, net, ui, now);
        more(ev); // the other games' own
      }
      if (net.world && now - lastPose >= POSE_MS) {
        lastPose = now;
        net.send(poseFrom(state, emote, rideCode()));
      }
      if (emote && now > emoteUntil) {
        emote = 0;
        m.set_emote(0);
      }
      // Name tags over everyone on screen, with their bubbles.
      stamp++;
      let spots = 0;
      const on = m.others_on_screen();
      for (let k = 0; k + 3 < on.length; k += 4) {
        if (!(on[k + 3] > 0)) continue;
        const tag = tagFor(on[k]);
        const label = net.players.get(on[k]) ?? '';
        if (tag.label !== label) tag.name.textContent = tag.label = label;
        const stamps = net.stamps.get(on[k]) ?? 0;
        if (tag.stamps !== stamps) tag.name.dataset.stamps = String((tag.stamps = stamps)); // passport.css shows it after the name
        tag.seen = stamp;
        const x = on[k + 1];
        const y = on[k + 2];
        tag.el.style.transform = `translate(${x.toFixed(1)}px, ${y.toFixed(1)}px)`;
        if (tag.el.hidden) tag.el.hidden = false;
        if (!tag.until || spots === bubbles.length / 4) continue;
        if (!tag.h) {
          tag.w = tag.bubble.offsetWidth;
          tag.h = tag.bubble.offsetHeight + 9; // with its tail
        }
        // Players standing together: lift this bubble over the ones already placed, so every line stays readable.
        let lift = 0;
        for (let j = 0; j < spots * 4; j += 4) {
          const by = bubbles[j + 1]; // that bubble's bottom; it spans by - bubbles[j + 3] … by
          const overlaps = Math.abs(bubbles[j] - x) < (bubbles[j + 2] + tag.w) / 2 + 6 && y - lift > by - bubbles[j + 3] && y - lift - tag.h < by;
          if (overlaps) lift = y - by + bubbles[j + 3] + 4;
        }
        const at = spots++ * 4;
        bubbles[at] = x;
        bubbles[at + 1] = y - lift;
        bubbles[at + 2] = tag.w;
        bubbles[at + 3] = tag.h;
        if (tag.lift !== lift) tag.bubble.style.translate = `0 ${-(tag.lift = lift)}px`;
      }
      for (const tag of tags.values()) {
        const hide = tag.seen !== stamp;
        if (tag.el.hidden !== hide) tag.el.hidden = hide;
        if (tag.until && now > tag.until) {
          tag.until = 0;
          tag.bubble.hidden = true;
        }
      }
      if (mineUntil && now > mineUntil) {
        mineUntil = 0;
        mine.hidden = true;
      }
      if (ring.hidden === run.on) ring.hidden = !run.on;
      const tenths = Math.floor((now - run.start) / 100);
      if (run.on && (tenths !== shown.tenths || run.passed !== shown.passed)) {
        shown.tenths = tenths;
        shown.passed = run.passed;
        ring.firstElementChild!.textContent = fill(t.ring, { n: run.passed, total: run.total });
        ring.lastElementChild!.textContent = clock(tenths / 10);
        ring.style.setProperty('--done', String(run.total ? run.passed / run.total : 0)); // the bar along its foot
      }
    },
    key(e) {
      if (e.repeat || e.ctrlKey || e.metaKey || e.altKey) return false;
      if ((e.code === 'Enter' || e.code === 'NumpadEnter') && e.target !== game) return false; // Enter on a button presses it
      const emoteKey = Math.max(EMOTE_KEYS.indexOf(e.code), NUMPAD_KEYS.indexOf(e.code));
      if (e.code === 'KeyT' || e.code === 'Enter' || e.code === 'NumpadEnter') openMenu();
      else if (e.code === 'KeyL') openBoard();
      else if (emoteKey >= 0) startEmote(emoteKey + 1);
      else {
        if (e.code === 'KeyP' && inAirport) {
          airport.hidden = false;
          airport.querySelector<HTMLElement>('.social-item')!.focus();
        }
        return false; // the engine reads P as well
      }
      e.preventDefault();
      return true;
    },
    stop(stay = false) {
      for (const f of off) f();
      if (emote) m.set_emote(0);
      clearOthers();
      if (!stay) net.close();
      el.remove();
    },
  };
}
