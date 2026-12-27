import tips from '../../../content/tips.json';
import { qualityRow } from '../../core/quality-ui';
import { fetchFont } from './fonts';
import type { Lang } from './data';
import { digits, t } from './i18n';
import type { Nepal } from './nepal';
import { createHost } from '../../core/host';
import { createSound } from './sound';
import { paintVeil } from './veil';

const BRAND = `${import.meta.env.BASE_URL}brand/`;
/** Play starts here: one press, no questions. The map and the ride itself lead anywhere else. */
const FIRST = { city: 'pokhara', start: 'lakeside' };
const query = new URLSearchParams(location.search);
// An automated test sees everything at rest, and nothing downloads until it asks, unless it opens the page with ?show.
const TESTED = navigator.webdriver && !query.has('show');

declare global {
  interface Window {
    /** Read-only hooks for Playwright and the debug overlay. */
    __saptara?: {
      landing: {
        /** What draws the map: '3d', or '2d' without WebGL. */
        view: '3d' | '2d';
        mode: () => Mode;
        /** True when no frame is pending: camera moves and animations have settled. */
        idle: () => boolean;
        /** Per-province hover amounts, 0 rest … 1 hovered. */
        hover: () => number[];
        distance: () => number;
        at: (lon: number, lat: number) => { x: number; y: number };
        stats: () => { calls: number; triangles: number };
        /** The famous place lit in a city view, if its show is running. */
        showing: () => string;
      };
    };
  }
}

export type Mode = 'title' | 'map' | 'province' | 'city';

const read = (key: string) => {
  try {
    return localStorage.getItem(key);
  } catch {
    return null; // storage blocked (private mode)
  }
};
/**
 * The page before the ride: a film of the game while the ride downloads; one press on Play goes to Lakeside. The map
 * of Nepal is one quiet link away (nepal.ts), and only then is it downloaded.
 */
export function startLanding(root: HTMLElement): void {
  const lang: Lang = 'en'; // every button is in English
  const motion = matchMedia('(prefers-reduced-motion: reduce)');
  const still = () => motion.matches || TESTED;
  const upright = matchMedia('(max-aspect-ratio: 3/2)'); // phones and tablets have their own cut of the film, where the letters fit
  const film = (file: string) => `${import.meta.env.BASE_URL}landing/film${upright.matches ? '-tall' : ''}-${file}`;

  root.innerHTML = `
    <main class="landing is-title">
      <video class="opening" muted loop playsinline preload="none" poster="${film(still() ? 'title.webp' : 'dawn.webp')}" aria-hidden="true">
        <source src="${film('av1.mp4')}" type='video/mp4; codecs="av01.0.08M.10"'>
        <source src="${film('h264.mp4')}" type="video/mp4">
      </video>
      <section class="stage" hidden>
        <canvas class="map3d" aria-hidden="true"></canvas>
        <div class="labels"></div>
      </section>
      <h1 class="logo"><button type="button" class="logo-home"><img alt="" /></button></h1>
      <div class="choices">
        <button class="to-map" type="button"></button>
        <a class="repo" href="https://github.com/freaktopus/pokhara" target="_blank" rel="noopener"><i></i>GitHub</a>
        <div class="settings">
          <button class="settings-toggle" type="button" aria-expanded="false" aria-controls="settings-panel"><i></i><span></span></button>
          <div class="settings-panel gloss" id="settings-panel" role="group" hidden>
            <label class="setting"><span class="set-sound"></span><input class="sound-on" type="checkbox" role="switch" /></label>
            <label class="setting"><span class="set-music"></span><input class="music" type="range" min="0" max="100" step="5" /></label>
            <label class="setting"><span class="set-effects"></span><input class="effects" type="range" min="0" max="100" step="5" /></label>
          </div>
        </div>
      </div>
      <button class="enter-play" type="button"><span class="gloss is-main"></span></button>
      <div class="foot">
        <button class="meet" type="button" hidden><span class="gloss"></span></button>
        <p class="where gloss" role="progressbar" aria-valuemin="0" aria-valuemax="100"></p>
        <div class="credits">
          <button class="credits-icon" type="button" aria-describedby="credits-text"><span class="gloss"></span></button>
          <p class="credits-text gloss" id="credits-text" role="tooltip"><a href="https://github.com/freaktopus/pokhara/blob/main/CREDITS.md" target="_blank" rel="noopener"></a></p>
        </div>
        <button class="hear" type="button" hidden><span class="gloss"></span></button>
      </div>
      <p class="sr-only" aria-live="polite"></p>
      <div class="toast gloss" hidden>
        <p class="toast-msg" role="alert"></p>
        <button type="button" class="toast-retry"></button>
        <button type="button" class="toast-close"></button>
      </div>
    </main>
    <div class="veil" aria-hidden="true"><div class="veil-scene"></div><p class="veil-name"></p><p class="veil-tip gloss"></p></div>`;
  const $ = <T extends HTMLElement>(selector: string) => root.querySelector(selector) as T;
  const main = $('.landing');
  const playButton = $<HTMLButtonElement>('.enter-play');
  const where = $('.where');
  const veil = $('.veil');
  const toast = $('.toast');
  const announce = (message: string) => void ($('[aria-live]').textContent = message);

  // ---- Sound: from the start where the browser allows it, otherwise from the first click or key press.
  const sound = createSound();
  sound.playMusic(true);
  const guide = createHost(sound.duck);
  main.append(guide.el);
  /** The host says something about where the page is now: only where it can be heard. */
  const tell = (on: 'map' | 'gandaki' | 'province') => {
    const to = sound.voice();
    if (!to) return;
    guide.start(lang);
    guide.resume(to);
    guide.tell(on);
  };
  const unlock = () => sound.unlock();
  sound.early();
  // A browser that keeps the page silent until it is touched: say so. Any press will do (`unlock`), this one too.
  const hear = $('.hear');
  const silent = window.setTimeout(() => (hear.hidden = !sound.settings.on), 1200);
  sound.heard(() => {
    window.clearTimeout(silent);
    hear.hidden = true;
  });
  window.addEventListener('pointerdown', unlock, true);
  window.addEventListener('pointerup', unlock, true); // a finger counts only once it lifts
  window.addEventListener('keydown', unlock, true);
  let hovered: Element | null = null;
  root.addEventListener('pointerover', (e) => {
    const b = (e.target as Element).closest('button, .setting');
    if (b && b !== hovered && e.pointerType === 'mouse') sound.hover();
    hovered = b;
  });
  root.addEventListener('click', (e) => (e.target as Element).closest('button') && sound.click(), true);

  // ---- Settings
  const gear = $<HTMLButtonElement>('.settings-toggle');
  const panel = $('.settings-panel');
  const soundOn = $<HTMLInputElement>('.sound-on'), musicVol = $<HTMLInputElement>('.music'), fxVol = $<HTMLInputElement>('.effects');
  function syncSettings(): void {
    const s = sound.settings;
    if (!s.on) hear.hidden = true;
    soundOn.checked = s.on;
    musicVol.value = String(Math.round(s.music * 100));
    fxVol.value = String(Math.round(s.effects * 100));
    musicVol.disabled = fxVol.disabled = !s.on;
  }
  function openSettings(open: boolean): void {
    panel.hidden = !open;
    gear.setAttribute('aria-expanded', String(open));
    if (open) soundOn.focus({ preventScroll: true });
  }
  gear.addEventListener('click', () => openSettings(panel.hidden === true));
  soundOn.addEventListener('change', () => {
    sound.set({ on: soundOn.checked });
    syncSettings();
    sound.click();
  });
  musicVol.addEventListener('input', () => sound.set({ music: Number(musicVol.value) / 100 }));
  fxVol.addEventListener('input', () => sound.set({ effects: Number(fxVol.value) / 100 }));
  fxVol.addEventListener('change', () => sound.click()); // hear the new level
  document.addEventListener('pointerdown', (e) => {
    if (!panel.hidden && !(e.target as Element).closest('.settings')) openSettings(false);
  });
  syncSettings();
  window.addEventListener('saptara-sound', syncSettings); // changed from the ride's settings (menu.ts)
  const graphics = qualityRow(); // here as well as in the game, so a slow device can choose before Play
  panel.append(graphics.el);

  // ---- Errors: said where the eye is, with the way out focused.
  function showToast(message: string, retry: () => void): void {
    toast.hidden = false;
    $('.toast-msg').textContent = message;
    const button = $<HTMLButtonElement>('.toast-retry');
    button.onclick = () => {
      toast.hidden = true;
      retry();
    };
    button.focus();
  }
  $('.toast-close').addEventListener('click', () => {
    toast.hidden = true;
    playButton.focus();
  });

  // ---- The scene: the game itself, filmed. The browser plays it apart from the page's own thread, so it stays smooth while the ride is built.
  // POKHARA rises gold from behind the range as it opens; the other scenes have no letters over them.
  const reel = $<HTMLVideoElement>('.opening');
  let rolling = false;
  const rest = () => {
    rolling = false;
    reel.poster = film('title.webp');
  };
  reel.addEventListener('error', () => {
    reel.replaceChildren(); // a decoder gave up: the title's picture
    reel.load();
    rest();
  });
  reel.querySelector('source:last-of-type')!.addEventListener('error', rest); // no film to be had: only its last source says so
  const roll = (on: boolean) => {
    if (!on) return reel.pause();
    if (thrifty || still()) return rest();
    rolling = true;
    reel.play().catch((e: Error) => e.name === 'NotAllowedError' && rest()); // a phone saving power
  };

  // ---- The ride's download, which is the sunrise
  type Game = typeof import('../../core/game');
  const connection = (navigator as Navigator & { connection?: { saveData?: boolean } }).connection;
  const thrifty = TESTED || !!connection?.saveData; // someone counting their data downloads the ride only when they press Play
  roll(true);
  upright.addEventListener('change', () => { // a phone turned: the other cut
    const sources = reel.querySelectorAll('source');
    if (sources.length) [sources[0].src, sources[1].src] = [film('av1.mp4'), film('h264.mp4')];
    reel.poster = film(rolling ? 'dawn.webp' : 'title.webp');
    reel.load();
    roll(mode === 'title');
  });
  let game: Promise<Game> | null = null;
  const share = new Map<string, number>();
  let held = false; // Play was pressed before everything had arrived
  let asked = false; // Play was pressed while the ride was being built: it starts by itself
  let stands: 'no' | 'soon' | 'yes' = 'no'; // the first ride, standing built behind the page
  function ride(city: string): Promise<Game> {
    game ??= import('../../core/game');
    game.catch(() => (game = null)); // so that a retry downloads it again
    return game.then(async (m) => {
      await m.preloadCity(city, (s) => {
        share.set(city, Math.max(share.get(city) ?? 0, s));
        fillWhere();
      });
      share.set(city, 1);
      fillWhere();
      return m;
    });
  }

  let mode: Mode = 'title';
  /** Where Play goes: Lakeside, or the city chosen on the map. */
  let target: { city: string; start?: string } = FIRST;
  function fillWhere(): void {
    const s = share.get(target.city) ?? 0;
    const percent = Math.round(s * 100);
    const city = nepal?.cityName(target.city) ?? t(lang, 'pokhara');
    const idle = thrifty && !s && !held;
    where.setAttribute('aria-valuenow', String(idle ? 100 : percent));
    where.textContent = idle || percent >= 100 ? t(lang, 'place', { city }) : t(lang, held ? 'held' : 'daybreak', { city, percent: digits(lang, percent) });
    main.classList.toggle('is-held', held);
    if (percent >= 100 && !main.classList.contains('is-dawn')) {
      main.classList.add('is-dawn');
      sound.chime();
    }
    nepal?.progress(s);
    if (stands === 'soon') namePlay();
  }

  // ---- Play: one press, and the camera is on its way down to Lakeside. Until it can be, Play says how far things are.
  const frame = () => new Promise((done) => requestAnimationFrame(done));
  /** Whether the ride is built behind the page before anyone asks: not in a test, nor for someone counting their data, nor on the way to another city. */
  const ahead = () => !thrifty && target === FIRST;
  /** The first frames build the city and the ride's shaders: until there is a street, and it moves. */
  async function built(m: Game): Promise<void> {
    let until = performance.now() + 60_000;
    for (let calm = 0, last = performance.now(); calm < 6 && performance.now() < until; last = performance.now()) {
      await frame();
      if (m.standing()) until = Math.min(until, performance.now() + 8000); // a slow computer may never draw calmly
      calm = m.standing() && performance.now() - last < 120 ? calm + 1 : 0;
    }
  }
  async function prepare(): Promise<void> {
    if (stands !== 'no' || !ahead()) return;
    stands = 'soon';
    namePlay();
    const page = document.documentElement.classList;
    try {
      const m = await ride(FIRST.city);
      await m.warm();
      page.add('is-behind', 'is-arriving');
      await m.hover(!still());
      await m.startCity({ ...cityStart(FIRST.city, t(lang, 'pokhara')), start: FIRST.start, behind: true }, document.body, back);
      await built(m);
      m.standBy();
      stands = 'yes';
    } catch (err) {
      console.error('Could not make the ride ready', err);
      page.remove('is-behind', 'is-arriving');
      stands = 'no'; // Play tries again, and says what is wrong
    }
    namePlay();
    if (asked) {
      asked = false;
      void play();
    }
  }
  /** From the lake into the sky over it, with nothing in between. */
  async function go(m: Game): Promise<void> {
    const page = document.documentElement.classList;
    held = true;
    stands = 'no';
    sound.swell(2.6);
    page.add('is-riding');
    m.begin();
    guide.pause();
    sound.playMusic(false);
    await main.animate([{ opacity: 1 }, { opacity: 0 }], { duration: still() ? 1 : 900, easing: 'ease-in-out' }).finished.catch(() => {});
    main.classList.add('is-away');
    roll(false);
    nepal?.rest(); // its graphics memory goes to the ride
    page.remove('is-behind');
    await m.land();
    if (page.replace('is-arriving', 'is-landed')) setTimeout(() => page.remove('is-landed'), 800);
    held = false;
    void m.rejoin();
  }
  async function play(): Promise<void> {
    if (held) return;
    if (stands === 'soon') {
      asked = true;
      return namePlay();
    }
    if (stands === 'yes' && target === FIRST) return go(await game!);
    const { city, start } = target;
    toast.hidden = true;
    held = true;
    fillWhere();
    const name = nepal?.cityName(city) ?? t(lang, 'pokhara');
    try {
      const m = await ride(city);
      held = false;
      fillWhere();
      $('.veil-name').textContent = start === FIRST.start ? t(lang, 'lakeside') : name;
      const known = [...tips.all, ...((tips as unknown as Record<string, typeof tips.all>)[city] ?? [])];
      $('.veil-tip').textContent = known[Math.floor(Math.random() * known.length)][lang]; // shows only if the wait is long enough to read it
      sound.swell(2.6);
      // Up into daylight over the valley; the ride then comes down out of that sky.
      guide.pause();
      main.classList.add('is-leaving');
      paintVeil($('.veil-scene'));
      veil.classList.add('is-on');
      await new Promise((done) => setTimeout(done, still() ? 60 : 1200));
      roll(false);
      nepal?.rest(); // its graphics memory goes to the ride
      main.classList.add('is-away');
      main.classList.remove('is-leaving');
      document.documentElement.classList.add('is-riding');
      await frame();
      const flies = await m.hover(!still());
      document.documentElement.classList.add('is-arriving');
      await m.startCity({ ...cityStart(city, name), start }, document.body, back);
      await built(m); // then the mist parts
      // Not earlier: while the city is built the page is too busy to answer the server in time.
      if (document.documentElement.classList.contains('is-riding')) void m.rejoin();
      sound.playMusic(false); // the lake sounds on until the ride's own is there to take over
      veil.classList.remove('is-on');
      if (flies) await m.land(); // the picture parts over the same lake, and the camera flies on down to the street
      const page = document.documentElement.classList;
      if (page.replace('is-arriving', 'is-landed')) setTimeout(() => page.remove('is-landed'), 800);
    } catch (err) {
      console.error(`Could not start ${city}`, err);
      held = false;
      back();
      showToast(t(lang, 'error', { city: name }), () => void play());
    }
  }
  const cityStart = (id: string, name: string) => ({ id, name: nepal?.city(id)?.name ?? { en: name, ne: name }, lang, at: nepal?.city(id)?.spawn ?? ([83.95714, 28.2106] as [number, number]) });
  /** The page comes back as it was left. */
  function back(): void {
    main.classList.remove('is-leaving');
    veil.classList.remove('is-on');
    main.classList.remove('is-away');
    document.documentElement.classList.remove('is-riding', 'is-arriving', 'is-behind');
    sound.playMusic(true); // one music, from the first page through the map
    roll(mode === 'title');
    namePlay();
    fillWhere();
    playButton.focus({ preventScroll: true });
    nepal?.wake();
    void prepare(); // for the next time
  }
  playButton.addEventListener('click', () => void play());
  // Enter plays from anywhere on the title, so Play needn't take the focus (and show it) before anyone has asked.
  window.addEventListener('keydown', (e) => {
    if (e.key === 'Enter' && !e.repeat && mode === 'title' && document.activeElement === document.body && !main.matches('.is-away')) void play();
  });

  // The water answers while the ride starts, whenever the page's thread is free: each ring is the compositor's.
  let rung = 0;
  const ripple = (e: PointerEvent) => {
    if (still() || e.timeStamp - rung < (e.type === 'pointerdown' ? 0 : 140) || e.clientY < innerHeight * 0.66) return;
    rung = e.timeStamp;
    const ring = document.createElement('i');
    ring.className = 'veil-ring';
    ring.style.translate = `${e.clientX}px ${e.clientY}px`;
    ring.addEventListener('animationend', () => ring.remove());
    $('.veil-scene').append(ring);
  };
  veil.addEventListener('pointerdown', ripple);
  veil.addEventListener('pointermove', ripple);

  // ---- Riding with others: Play never asks, so the way to sign in is here, for whoever wants company.
  const meet = $<HTMLButtonElement>('.meet');
  void import('../../core/net').then(({ serverUrl }) => {
    meet.hidden = !serverUrl(import.meta.env.VITE_SAPTARA_SERVER, location);
  });
  meet.addEventListener('click', async () => {
    try {
      const m = await (game ??= import('../../core/game'));
      if (await m.chooseWorld(lang, t(lang, 'pokhara'), document.body)) void play();
      else meet.focus();
    } catch (err) {
      console.error('Could not open the worlds', err);
      game = null;
      showToast(t(lang, 'error', { city: t(lang, 'pokhara') }), () => meet.click());
    }
  });

  // ---- The map of Nepal
  let nepal: Nepal | null = null;
  let opened: Promise<Nepal> | null = null;
  const toMap = $<HTMLButtonElement>('.to-map');
  const home = $<HTMLButtonElement>('.logo-home');
  /** What depends on whether the lake or the map is in view. */
  function place(): void {
    const title = mode === 'title';
    main.classList.toggle('is-title', title);
    home.disabled = title; // the word is the heading there, not a way back
    toMap.textContent = t(lang, title ? 'toMap' : 'toLake');
  }
  function loadNepal(): Promise<Nepal> {
    opened ??= import('./nepal')
      .then(({ createNepal }) =>
        createNepal({
          main,
          stage: $('.stage'),
          still,
          tested: TESTED,
          sound,
          lang: () => lang,
          announce,
          progress: (s) => main.style.setProperty('--unrolled', s.toFixed(3)),
          changed(next, city, province) {
            if (next === 'map' && mode === 'title') tell('map');
            else if (next === 'province' && mode !== 'city') tell(province === 'gandaki' ? 'gandaki' : 'province');
            else if (next === 'title') guide.pause();
            mode = next;
            target = city && city !== FIRST.city ? { city } : FIRST;
            held = false;
            if (next === 'city' && city) void ride(city).catch(() => {}); // a failed download is told when Play is pressed
            place();
            namePlay();
            fillWhere();
          },
          chooseStart: async (city) => {
            const start = await (await ride(city)).chooseStart(lang, city, document.body);
            if (start) target = { city, start };
            return start;
          },
          fail: (message, retry) => showToast(message, retry),
        }),
      )
      .then((n) => (nepal = n));
    opened.catch(() => (opened = null));
    return opened;
  }
  async function openMap(): Promise<void> {
    if (mode !== 'title' || main.classList.contains('is-unrolling')) return;
    main.classList.add('is-unrolling');
    asked = false;
    namePlay();
    toast.hidden = true;
    announce(t(lang, 'loadingMap'));
    where.textContent = t(lang, 'loadingMap');
    sound.swell(1.6);
    try {
      const n = await loadNepal();
      $('.stage').hidden = false;
      n.show();
      sound.playMusic(true);
      window.setTimeout(() => roll(mode === 'title'), 900); // under the map, once it has faded in
    } catch (err) {
      console.error('Could not load the map', err);
      showToast(t(lang, 'mapError'), () => void openMap());
    } finally {
      main.classList.remove('is-unrolling');
      fillWhere();
    }
  }
  function closeMap(): void {
    if (mode === 'title') return;
    roll(true);
    nepal?.hide();
    sound.playMusic(true);
    toMap.focus({ preventScroll: true });
  }
  toMap.addEventListener('click', () => (mode === 'title' ? void openMap() : closeMap()));
  toMap.addEventListener('pointerenter', () => !thrifty && void loadNepal().catch(() => {}), { once: true });
  home.addEventListener('click', closeMap);
  window.addEventListener('keydown', (e) => {
    if (e.key !== 'Escape' || main.classList.contains('is-away')) return;
    if (!panel.hidden) {
      openSettings(false);
      gear.focus();
    } else if (!nepal?.back()) closeMap();
  });

  // ---- The words of the page
  function namePlay(): void {
    const waits = asked && stands === 'soon';
    playButton.disabled = waits;
    playButton.firstElementChild!.textContent = waits ? ((share.get(FIRST.city) ?? 0) < 1 ? t(lang, 'loading', { percent: String(Math.round((share.get(FIRST.city) ?? 0) * 100)) }) : t(lang, 'almost')) : t(lang, 'play');
  }
  function applyLang(): void {
    document.documentElement.lang = lang;
    document.title = t(lang, 'title');
    const logo = root.querySelector<HTMLImageElement>('.logo img')!;
    logo.src = `${BRAND}pokhara-logo.svg`;
    logo.alt = t(lang, 'name');
    namePlay();
    gear.querySelector('span')!.textContent = t(lang, 'settings');
    panel.setAttribute('aria-label', t(lang, 'settings'));
    $('.set-sound').textContent = t(lang, 'sound');
    $('.set-music').textContent = t(lang, 'music');
    $('.set-effects').textContent = t(lang, 'effects');
    graphics.words(lang);
    hear.firstElementChild!.textContent = t(lang, 'hear');
    meet.firstElementChild!.textContent = t(lang, 'meet');
    $('.credits-icon span').textContent = t(lang, 'creditsLabel');
    $('.credits a').textContent = t(lang, 'credits');
    $('.toast-retry').textContent = t(lang, 'retry');
    $('.toast-close').textContent = t(lang, 'close');
    place();
    nepal?.applyLang();
    fillWhere();
  }
  applyLang();
  void fetchFont();
  if (ahead()) void prepare(); // a failed download is told when Play is pressed
  else if (!thrifty) void ride(FIRST.city).catch(() => {});

  window.__saptara = {
    landing: {
      get view() {
        return nepal?.view ?? '3d';
      },
      mode: () => mode,
      idle: () => mode === 'title' || (nepal?.idle() ?? false),
      hover: () => nepal?.hover() ?? [],
      distance: () => nepal?.distance() ?? 0,
      at: (lon, lat) => nepal?.at(lon, lat) ?? { x: 0, y: 0 },
      stats: () => nepal?.stats() ?? { calls: 0, triangles: 0 },
      showing: () => nepal?.showing() ?? '',
    },
  };
}
