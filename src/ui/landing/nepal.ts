// The map of Nepal (docs/design/seven-stars.md): the land as lit relief at dusk, and over it seven stars, one to a
// province, joined west to east. Gandaki's is lit. A star brings its province closer; its city is a fall out of the
// sky, to a view from which Play starts the ride. Downloaded only when someone asks for the map.
import tips from '../../../content/tips.json';
import { ASSETS, fetchWithProgress, withRetries, type TerrainManifest } from './assets';
import { PROVINCES as ALL, provinceShapes, type City, type Lang } from './data';
import { createFlag } from './flag';
import { t } from './i18n';
import type { Mode } from './landing';
import { createMap2D } from './map2d';
import { project } from './projection';
import type { createSound } from './sound';
import { stepSpring, type Spring } from './spring';
import { createTerrainView } from './terrain';
import type { TileIndex } from './tiles';
import type { MapView } from './view';

/** Every province can be looked at; the ride is Pokhara's. */
const PROVINCES = ALL.map((p) => (p.city?.id === 'pokhara' ? p : { ...p, city: undefined }));
const CITIES = PROVINCES.flatMap((p) => (p.city ? [{ province: p, city: p.city }] : []));
const HOME = PROVINCES.findIndex((p) => p.city?.id === 'pokhara'); // the star that is lit
const TIP_SECONDS = 7;
// The flag stands on Nepal's north-western tip, where Lipulekh, Kalapani and Limpiyadhura meet (the 2020 map).
const FLAG_AT: [number, number] = [80.6066, 30.4715];
// Peaks get a shorter beam: they're high already.
const PEAKS = new Set(['machhapuchhre', 'annapurna', 'sagarmatha']);
/** How high the stars stand over the land, km. */
const STAR_LIFT = 62;
/** Where the camera stops over a city: south of it, looking north across it to the Himalaya (km and radians). */
const CITY_VIEW = { ahead: 3, distance: 17, polar: 1.25, azimuth: 0 };

export interface NepalHost {
  main: HTMLElement;
  stage: HTMLElement;
  still(): boolean;
  /** Under an automated test: no city show (it never lets the page go idle) and no fetching ahead. */
  tested: boolean;
  sound: ReturnType<typeof createSound>;
  lang(): Lang;
  announce(message: string): void;
  progress(share: number): void;
  /** The page is somewhere else now; `city` is where Play would go, `province` the one chosen. */
  changed(mode: Mode, city: string | null, province: string | null): void;
  chooseStart(city: string): Promise<string | null>;
  fail(message: string, retry: () => void): void;
}

export interface Nepal {
  readonly view: MapView['kind'];
  show(): void;
  hide(): void;
  /** One step back (a city, a province); false when there is nothing to step back from. */
  back(): boolean;
  progress(share: number): void;
  applyLang(): void;
  /** Gives back the map's graphics memory while the ride runs; `wake` takes it again and draws. */
  rest(): void;
  wake(): void;
  city(id: string): City | undefined;
  cityName(id: string): string | undefined;
  idle(): boolean;
  hover(): number[];
  distance(): number;
  at(lon: number, lat: number): { x: number; y: number };
  stats(): { calls: number; triangles: number };
  showing(): string;
}

export async function createNepal(host: NepalHost): Promise<Nepal> {
  const { main, stage, sound } = host;
  const labels = stage.querySelector<HTMLElement>('.labels')!;
  const text = document.createElement('div');
  text.className = 'nepal';
  text.innerHTML = `
    <aside class="region" aria-labelledby="region-title">
      <h2 class="region-title" id="region-title"></h2>
      <p class="region-status"></p>
      <div class="region-actions">
        <button class="region-ride" type="button"></button>
        <button class="region-back" type="button"></button>
      </div>
    </aside>
    <section class="enter" hidden aria-labelledby="enter-title">
      <h2 class="enter-title" id="enter-title"></h2>
      <p class="enter-tip-text"></p>
      <div class="enter-actions">
        <button class="enter-start" type="button"></button>
        <button class="enter-back" type="button"></button>
      </div>
    </section>
    <div class="place-card" aria-hidden="true">
      <img class="place-photo" alt="" width="120" height="80" />
      <div class="place-text"><p class="place-name"></p><p class="place-about"></p><p class="place-credit"></p></div>
    </div>`;
  const $ = <T extends HTMLElement>(s: string) => text.querySelector<T>(s)!;
  const region = $('.region'), enter = $('.enter');

  // ---- The seven stars, in the order they are read: west to east.
  const NS = 'http://www.w3.org/2000/svg';
  const lines = document.createElementNS(NS, 'svg');
  lines.setAttribute('class', 'star-lines');
  lines.setAttribute('aria-hidden', 'true');
  const line = document.createElementNS(NS, 'path');
  lines.append(line);
  const list = document.createElement('ol');
  list.className = 'stars';
  const stars = PROVINCES.map((p, i) => {
    const li = document.createElement('li');
    const b = document.createElement('button');
    b.type = 'button';
    b.className = 'star';
    b.dataset.province = p.id;
    b.classList.toggle('is-lit', i === HOME);
    b.classList.toggle('is-open', i === HOME);
    b.innerHTML = '<i></i><span></span><b class="star-go" aria-hidden="true"></b>';
    // The plate with the city's name goes straight there; the star shows its province first.
    b.addEventListener('click', (e) => (p.city && (e.target as Element).closest('.star-go') ? void enterCity(CITIES.findIndex((c) => c.province === p)) : selectProvince(i)));
    b.addEventListener('focus', () => setHot(i));
    b.addEventListener('blur', () => setHot(-1));
    b.addEventListener('pointerenter', () => setHot(i));
    b.addEventListener('pointerleave', () => setHot(-1));
    li.append(b);
    list.append(li);
    return b;
  });
  const pins = CITIES.map(({ city }, k) => {
    const pin = document.createElement('button');
    pin.type = 'button';
    pin.tabIndex = -1; // the keyboard goes through the stars
    pin.className = 'pin';
    pin.dataset.city = city.id;
    pin.setAttribute('aria-hidden', 'true');
    pin.innerHTML = '<span class="pin-dot"></span><span class="pin-name"></span>';
    pin.addEventListener('click', () => void enterCity(k));
    labels.append(pin);
    return pin;
  });
  labels.prepend(lines, list);
  const flag = createFlag(labels, matchMedia('(prefers-reduced-motion: reduce)').matches);

  let mode: Mode = 'title';
  let chosen = -1; // the province in view
  let current = -1; // the city in view
  let hot = -1;
  const springs: Spring[] = PROVINCES.map(() => ({ x: 0, v: 0, target: 0 }));
  const hover = new Float32Array(PROVINCES.length);

  // ---- Loading
  const manifest = await withRetries(async () => {
    const res = await fetch(`${ASSETS}terrain.json`);
    if (!res.ok) throw new Error(`terrain.json: HTTP ${res.status}`);
    return res.json() as Promise<TerrainManifest>;
  });
  let loaded = 0;
  const count = (n: number) => host.progress(((loaded += n) / manifest.country.bytes) * 0.4);
  const [[height, mask, features, context], tiles] = await Promise.all([
    Promise.all([manifest.country.height, manifest.country.mask, manifest.country.features, manifest.context.height].map((f) => fetchWithProgress(ASSETS + f, count))),
    withRetries(async () => {
      const r = await fetch(`${ASSETS}tiles.json`);
      if (!r.ok) throw new Error(`tiles.json: HTTP ${r.status}`);
      return r.json() as Promise<TileIndex>;
    }),
  ]);
  const shapes = provinceShapes();
  let view: MapView;
  const hiddenStage = stage.hidden;
  stage.hidden = false; // it needs its size
  stage.classList.add('is-waiting');
  try {
    view = await createTerrainView(stage.querySelector<HTMLCanvasElement>('.map3d')!, manifest, { height, mask, features, context, tiles }, PROVINCES, (s) => host.progress(0.4 + s * 0.6));
  } catch (err) {
    console.warn('WebGL is unavailable, showing the flat map instead.', err);
    stage.querySelector('.map3d')?.remove();
    view = createMap2D(stage, PROVINCES, shapes);
  }
  stage.hidden = hiddenStage;
  view.onUpdate = () => wake();
  stage.classList.add(`has-${view.kind}`);
  stage.after(text);

  // ---- Provinces
  function provinceBox(i: number): [number, number, number, number] {
    let x0 = Infinity, z0 = Infinity, x1 = -Infinity, z1 = -Infinity;
    for (const ring of shapes[i].rings) {
      for (let k = 0; k < ring.length; k += 2) {
        x0 = Math.min(x0, ring[k]);
        x1 = Math.max(x1, ring[k]);
        z0 = Math.min(z0, ring[k + 1]);
        z1 = Math.max(z1, ring[k + 1]);
      }
    }
    return [x0, z0, x1, z1];
  }
  function setMode(next: Mode): void {
    mode = next;
    main.classList.toggle('in-map', next === 'map');
    main.classList.toggle('in-province', next === 'province');
    main.classList.toggle('in-city', next === 'city');
    enter.hidden = next !== 'city';
    region.hidden = next === 'city' || next === 'title';
    host.changed(next, next === 'city' ? CITIES[current].city.id : null, PROVINCES[chosen]?.id ?? null);
  }
  // The province under the pointer glows, and so does the selected one.
  function relight(): void {
    springs.forEach((s, k) => (s.target = k === hot || k === chosen ? 1 : 0));
    fillRegion();
    wake();
  }
  function setHot(i: number): void {
    if (i === hot) return;
    if (i >= 0 && i !== chosen) sound.hover();
    hot = i;
    stage.classList.toggle('is-pointer', i >= 0 && i !== chosen);
    stars.forEach((s, k) => s.classList.toggle('is-hot', k === i || k === chosen));
    relight();
  }
  function selectProvince(i: number): void {
    const p = PROVINCES[i];
    if (!p || mode === 'title') return;
    chosen = i;
    setMode('province');
    stars.forEach((s, k) => s.classList.toggle('is-hot', k === i));
    relight();
    $<HTMLButtonElement>(p.city ? '.region-ride' : '.region-back').focus({ preventScroll: true });
    if (!host.still()) sound.swell(1.8);
    void view.frameArea(...provinceBox(i), host.still());
    wake();
  }
  /** The words at the foot of the map: the province chosen or pointed at, else the one that is lit. */
  function fillRegion(): void {
    const lang = host.lang();
    const p = PROVINCES[mode === 'province' ? chosen : hot >= 0 ? hot : HOME];
    $('.region-title').textContent = (p.city ?? p).name[lang]; // the star above already says the province
    // A province without a ride: what it is known for.
    $('.region-status').textContent = p.city ? t(lang, 'inProvince', { province: p.name[lang], about: p.city.about[lang] }) : p.landmarks.map((l) => l.name[lang]).join(' · ');
    const ride = $<HTMLButtonElement>('.region-ride');
    ride.hidden = !p.city;
    if (p.city) ride.textContent = t(lang, 'rideIn', { city: p.city.name[lang] });
    const back = $<HTMLButtonElement>('.region-back');
    back.hidden = mode !== 'province';
    back.textContent = t(lang, 'back');
  }
  function backToNepal(): void {
    const from = chosen >= 0 ? chosen : PROVINCES.indexOf(CITIES[current]?.province);
    chosen = current = -1;
    window.clearInterval(tipTimer);
    setMode('map');
    relight();
    for (const star of stars) star.classList.remove('is-off'); // hidden over a city, and what is hidden can't take the focus
    stars[from]?.focus({ preventScroll: true });
    setHot(-1); // the focus stays there, the words go back to the lit star
    if (!host.still()) sound.swell(2.4, true);
    sound.playMusic(true);
    void view.home(host.still());
    wake();
  }
  $('.region-back').addEventListener('click', backToNepal);
  $('.enter-back').addEventListener('click', backToNepal);
  $('.region-ride').addEventListener('click', () => {
    const i = mode === 'province' ? chosen : hot >= 0 && PROVINCES[hot].city ? hot : HOME;
    void enterCity(CITIES.findIndex((c) => c.province === PROVINCES[i]));
  });

  // ---- A city: the fall out of the sky, then its famous places lit one by one while its streets load
  let tip = 0, tipTimer = 0;
  const cityTips = () => [...tips.all, ...((tips as unknown as Record<string, { en: string; ne: string }[]>)[CITIES[current]?.city.id] ?? [])];
  const cityLandmarks = (k: number) => {
    const { province, city } = CITIES[k];
    return province.landmarks.filter((l) => Math.hypot(l.at[0] - city.at[0], l.at[1] - city.at[1]) < 0.5);
  };
  const cityPlaces = (k: number) =>
    cityLandmarks(k).map((l) => {
      const [x, z] = project(...l.at);
      return { x, z, name: l.name[host.lang()], peak: PEAKS.has(l.id) };
    });
  function fillEnter(): void {
    const entry = CITIES[current];
    if (!entry) return;
    const lang = host.lang();
    $('.enter-title').textContent = entry.city.name[lang];
    const all = cityTips();
    $('.enter-tip-text').textContent = all[tip % all.length][lang];
    $('.enter-start').textContent = t(lang, 'startElsewhere');
    $('.enter-back').textContent = t(lang, 'back');
  }
  function nextTip(): void {
    const el = $('.enter-tip-text');
    el.classList.add('is-changing'); // out, swap, in
    window.setTimeout(() => {
      tip++;
      fillEnter();
      el.classList.remove('is-changing');
    }, host.still() ? 0 : 350);
  }
  $('.enter-start').addEventListener('click', async () => {
    const id = CITIES[current]?.city.id;
    if (!id) return;
    try {
      if (await host.chooseStart(id)) main.querySelector<HTMLButtonElement>('.enter-play')!.click();
      else $('.enter-start').focus();
    } catch (err) {
      console.error('Could not open the start places', err);
      host.fail(t(host.lang(), 'error', { city: CITIES[current].city.name[host.lang()] }), () => $('.enter-start').click());
    }
  });
  async function enterCity(k: number): Promise<void> {
    const entry = CITIES[k];
    if (!entry) return;
    current = k;
    chosen = hot = -1;
    setMode('city');
    relight();
    tip = Math.floor(Math.random() * cityTips().length);
    fillEnter();
    window.clearInterval(tipTimer);
    tipTimer = window.setInterval(nextTip, TIP_SECONDS * 1000);
    main.querySelector<HTMLButtonElement>('.enter-play')!.focus({ preventScroll: true });
    host.announce(entry.city.name[host.lang()]);
    if (!host.still()) sound.swell(3.2);
    sound.playMusic(true);
    const [x, z] = project(...entry.city.at);
    const { ahead, ...angle } = CITY_VIEW;
    const arrive = view.flyTo({ x, z: z - ahead, ...angle }, host.still()); // aim a little north of the city
    wake();
    try {
      await Promise.all([view.loadCity(entry.city.id), arrive]);
      if (current === k && !host.tested && !host.still()) view.startShow?.(entry.city.id, cityPlaces(k), { x, z });
      wake();
    } catch (err) {
      console.error(`Could not load ${entry.city.id}`, err);
      backToNepal();
      host.fail(t(host.lang(), 'error', { city: entry.city.name[host.lang()] }), () => void enterCity(k));
    }
  }

  // The card for the place lit in a city view: photo, name, a line about it, and the photo's credit.
  const card = $('.place-card');
  let photos: Record<string, { photo: string; credit: string }> = {};
  void fetch(`${ASSETS}places.json`)
    .then((r) => (r.ok ? r.json() : { places: {} }))
    .then((j: { places: typeof photos }) => (photos = j.places))
    .catch(() => {});
  let shown = '';
  const focus = { x: 0, y: 0 };
  function placeCard(): void {
    const f = mode === 'city' ? view.showFocus?.(focus) : null;
    card.classList.toggle('is-on', !!f && f.reveal > 0);
    if (!f) return;
    const l = cityLandmarks(current)[f.index];
    if (!l) return;
    const lang = host.lang(), key = `${l.id}:${lang}`;
    if (key !== shown) {
      shown = key;
      const ph = photos[l.id];
      const img = card.querySelector('img')!;
      img.hidden = !ph;
      if (ph) img.src = ASSETS + ph.photo;
      card.querySelector('.place-name')!.textContent = l.name[lang];
      card.querySelector('.place-about')!.textContent = l.about[lang];
      card.querySelector('.place-credit')!.textContent = ph ? `${t(lang, 'photo')}: ${ph.credit}` : ''; // CC BY-SA asks for it by the photo
    }
    // On whichever side has room, and on screen even when the place itself is near an edge.
    const box = stage.getBoundingClientRect(), w = card.offsetWidth, h = card.offsetHeight, gap = 18;
    const ax = f.ahead ? focus.x : box.width / 2, ay = f.ahead ? focus.y : 80;
    const right = ax + gap + w < box.width - 16;
    const left = Math.max(16, Math.min(box.width - w - 16, right ? ax + gap : ax - gap - w));
    const name = enter.getBoundingClientRect();
    const floor = left < name.right - box.left + 8 ? name.top - box.top : Infinity; // over the city's name: stay above it
    const top = Math.max(84, Math.min(floor - h, box.height * 0.56 - h, ay - h / 2));
    card.style.opacity = f.reveal.toFixed(2);
    card.style.transform = `translate(${left.toFixed(1)}px, ${(top + (1 - f.reveal) * 6).toFixed(1)}px)`;
  }

  // ---- Frames run only while something moves; the rest of the time the picture stands.
  let raf = 0, last = 0;
  const pt = { x: 0, y: 0 }, foot = { x: 0, y: 0 };
  function wake(): void {
    if (raf || mode === 'title' || main.classList.contains('is-away')) return;
    last = performance.now();
    raf = requestAnimationFrame(frame);
  }
  function frame(now: number): void {
    raf = 0;
    const dt = Math.min(0.25, Math.max(0, (now - last) / 1000));
    last = now;
    let busy = false;
    springs.forEach((s, i) => {
      busy = stepSpring(s, dt, host.still()) || busy;
      hover[i] = s.x;
    });
    busy = view.draw(hover, dt) || busy;
    placeCard();
    placeStars();
    if (busy && mode !== 'title') raf = requestAnimationFrame(frame);
  }
  function placeStars(): void {
    let d = '';
    PROVINCES.forEach((p, i) => {
      const [x, z] = project(...p.label);
      const up = view.toScreen(x, z, pt, view.kind === '3d' ? STAR_LIFT : 0), down = view.toScreen(x, z, foot);
      const seen = mode !== 'city' && (up || down);
      stars[i].classList.toggle('is-off', !seen);
      stars[i].style.transform = `translate(${pt.x.toFixed(1)}px, ${pt.y.toFixed(1)}px)`;
      stars[i].style.setProperty('--drop', `${Math.max(0, foot.y - pt.y).toFixed(1)}px`);
      d += `${d ? 'L' : 'M'}${pt.x.toFixed(1)} ${pt.y.toFixed(1)}`;
    });
    line.setAttribute('d', mode === 'city' ? '' : d);
    CITIES.forEach(({ province, city }, k) => {
      const [x, z] = project(...city.at);
      const visible = mode === 'province' && PROVINCES[chosen] === province && view.toScreen(x, z, pt);
      pins[k].classList.toggle('is-off', !visible);
      if (visible) pins[k].style.transform = `translate(${pt.x.toFixed(1)}px, ${pt.y.toFixed(1)}px)`;
    });
    const [fx, fz] = project(...FLAG_AT);
    const flagged = mode !== 'city' && view.kind === '3d' && view.toScreen(fx, fz, pt);
    flag.show(flagged);
    if (flagged) flag.place(pt.x, pt.y);
  }

  // ---- Pointer: drag and scroll move the map; a click that wasn't a drag chooses a province.
  const local = (e: PointerEvent) => {
    const r = stage.getBoundingClientRect();
    return [e.clientX - r.left, e.clientY - r.top] as const;
  };
  let pressed: [number, number] | null = null;
  stage.addEventListener('pointerdown', (e) => {
    pressed = [e.clientX, e.clientY];
    wake();
  });
  stage.addEventListener('pointermove', (e) => {
    if (mode === 'city' || (e.target as Element).closest('.star, .pin')) return;
    if (e.buttons) {
      setHot(-1);
      wake();
      return;
    }
    if (e.pointerType === 'mouse') setHot(view.pick(...local(e)));
  });
  stage.addEventListener('pointerleave', () => setHot(-1));
  stage.addEventListener('pointerup', (e) => {
    wake();
    const moved = pressed ? Math.hypot(e.clientX - pressed[0], e.clientY - pressed[1]) : 99;
    pressed = null;
    if (mode === 'city' || moved > 5 || (e.target as Element).closest('.star, .pin')) return;
    const i = view.pick(...local(e));
    if (i >= 0 && i !== chosen) {
      sound.click();
      selectProvince(i);
    }
  });
  stage.addEventListener('wheel', () => mode === 'map' && wake(), { passive: true });
  // Scrolling over a star still zooms the map.
  labels.addEventListener('wheel', (e) => {
    e.preventDefault();
    stage.querySelector('canvas')?.dispatchEvent(new WheelEvent('wheel', e));
  }, { passive: false });

  /** Frames Nepal in what the words leave free: above them on every screen. */
  function fit(): void {
    const box = stage.getBoundingClientRect();
    if (box.width < 1 || box.height < 1) return;
    const low = box.height < 480;
    view.resize(box.width, box.height, {
      left: box.width * (low ? 0.3 : 0.03), // on a low screen the words stand beside the map
      right: box.width * 0.03,
      top: Math.max(56, box.height * (box.width < 720 ? 0.2 : 0.2)),
      bottom: low ? box.height * 0.14 : box.width < 720 ? box.height * 0.34 : box.height * 0.13,
    });
    wake();
  }
  new ResizeObserver(fit).observe(stage);

  function applyLang(): void {
    const lang = host.lang();
    list.setAttribute('aria-label', t(lang, 'mapLabel'));
    PROVINCES.forEach((p, i) => {
      stars[i].querySelector('span')!.textContent = p.name[lang];
      stars[i].querySelector('.star-go')!.textContent = i === HOME ? p.city!.name[lang] : '';
      stars[i].setAttribute('aria-label', i === HOME ? `${p.name[lang]}. ${t(lang, 'openHere', { city: p.city!.name[lang] })}` : p.name[lang]);
    });
    CITIES.forEach(({ city }, k) => (pins[k].querySelector('.pin-name')!.textContent = city.name[lang]));
    fillRegion();
    fillEnter();
    if (mode === 'city' && view.showing) {
      const [x, z] = project(...CITIES[current].city.at);
      view.startShow?.(CITIES[current].city.id, cityPlaces(current), { x, z }); // relabels the running show
    }
    wake();
  }
  applyLang();

  /** In quiet moments, what every province and city view will show, so each flight lands on imagery that's here. */
  function fetchAhead(): void {
    const connection = (navigator as Navigator & { connection?: { saveData?: boolean } }).connection;
    if (!view.prefetch || host.tested || connection?.saveData) return;
    const cities = CITIES.map(({ city }) => {
      const [x, z] = project(...city.at);
      const { ahead, ...angle } = CITY_VIEW;
      return { x, z: z - ahead, ...angle, kind: 'city' as const };
    });
    window.setTimeout(() => {
      void view.prefetch!([...cities, ...PROVINCES.map((_, i) => ({ area: provinceBox(i) }))]).then(() => {
        for (const { city } of CITIES) void view.loadCity(city.id).catch(() => {});
        for (const p of Object.values(photos)) new Image().src = ASSETS + p.photo;
      });
    }, 1500);
  }

  let first = true;
  return {
    view: view.kind,
    show() {
      setMode('map');
      fit();
      relight();
      stage.classList.remove('is-waiting');
      stars[HOME].focus({ preventScroll: true });
      if (first) fetchAhead();
      first = false;
    },
    hide() {
      stage.classList.add('is-waiting');
      window.clearInterval(tipTimer);
      chosen = current = hot = -1;
      setMode('title');
      void view.home(true);
      cancelAnimationFrame(raf);
      raf = 0;
    },
    back() {
      if (mode !== 'city' && mode !== 'province') return false;
      backToNepal();
      return true;
    },
    progress: () => fillEnter(),
    applyLang,
    rest: () => view.rest?.(),
    wake() {
      view.wake?.();
      wake();
    },
    city: (id) => CITIES.find((c) => c.city.id === id)?.city,
    cityName: (id) => CITIES.find((c) => c.city.id === id)?.city.name[host.lang()],
    idle: () => raf === 0,
    hover: () => Array.from(hover),
    distance: () => view.distance(),
    at(lon, lat) {
      const [x, z] = project(lon, lat);
      view.toScreen(x, z, pt);
      const r = stage.getBoundingClientRect();
      return { x: r.left + pt.x, y: r.top + pt.y };
    },
    stats: () => view.stats(),
    showing: () => view.showing ?? '',
  };
}
