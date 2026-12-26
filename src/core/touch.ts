import './touch.css';

// Playing by touch: a thumb stick on the left and the vehicle's buttons on the right, the radar as the map's button,
// and a "more" menu. Every control holds the keyboard's own keys down on the game's canvas, so the engine and the
// page (game.ts, social.ts) hear a phone as they hear a keyboard. Shown on touch screens, or after the first touch.

type Lang = 'en' | 'ne';

const EN = {
  steer: 'Steer',
  walk: 'Walk, push far to run',
  fly: 'Fly',
  down: 'Down',
  up: 'Up',
  speedBar: 'Speed bar',
  flare: 'Flare',
  go: 'Go',
  brake: 'Brake',
  horn: 'Horn',
  radio: 'Radio',
  off: 'Get off',
  out: 'Get out',
  on: 'Get on',
  jump: 'Jump',
  faster: 'Faster',
  slower: 'Slower',
  paddle: 'Paddle',
  run: 'Run, speed bar',
  view: 'View',
  back: 'Back',
  map: 'Map',
  close: 'Close',
  more: 'More',
  planes: 'Take a plane',
  harness: 'Put on the harness',
  talk: 'Talk',
  clothes: 'Clothes',
  scores: 'Scores',
  passport: 'Passport',
  wave: 'Wave',
  namaste: 'Namaste',
  dance: 'Dance',
  cheer: 'Cheer',
  scooter: 'Scooter',
  car: 'Car',
  plane: 'Plane',
  look: 'Drag the view',
};
type Word = keyof typeof EN;

// Nepali strings: please have a native speaker review changes.
export const TEXT: Record<Lang, Record<Word, string>> = {
  en: EN,
  ne: {
    steer: 'मोड्ने',
    walk: 'हिँड्ने, टाढा धकेले दौडने',
    fly: 'उडाउने',
    down: 'तल',
    up: 'माथि',
    speedBar: 'स्पिड बार',
    flare: 'दुवै ब्रेक',
    go: 'चलाउने',
    brake: 'ब्रेक',
    horn: 'हर्न',
    radio: 'रेडियो',
    off: 'ओर्लने',
    out: 'ओर्लने',
    on: 'चढ्ने',
    jump: 'उफ्रने',
    faster: 'छिटो',
    slower: 'ढिलो',
    paddle: 'खियाउने',
    run: 'दौडने, स्पिड बार',
    view: 'दृश्य',
    back: 'पछाडि',
    map: 'नक्सा',
    close: 'बन्द गर्ने',
    more: 'थप',
    planes: 'विमान चढ्ने',
    harness: 'हार्नेस लगाउने',
    talk: 'बोल्ने',
    clothes: 'पहिरन',
    scores: 'स्कोर',
    passport: 'राहदानी',
    wave: 'हात हल्लाउने',
    namaste: 'नमस्ते',
    dance: 'नाच्ने',
    cheer: 'खुसी मनाउने',
    scooter: 'स्कुटर',
    car: 'कार',
    plane: 'विमान',
    look: 'दृश्यमा औँला तान्ने',
  },
};

// The engine's vehicles (`state()[5]`): 0 scooter, 1 car, 2 plane, 3 on foot, 4 boat, 5 paraglider,
// 7 helicopter (only through the story's rings); and the page's own 6, a passenger on the scenic flight, who only watches.
const PLANE = 2, FOOT = 3, BOAT = 4, GLIDER = 5, PASSENGER = 6, HELICOPTER = 7;

/** A button: the key it holds down and its word, which also names its icon (touch.css). */
type Action = readonly [code: string, word: Word];

/** Each vehicle's buttons, by its number: the main one first, under the thumb. */
export const ACTIONS: readonly (readonly Action[])[] = [
  [['KeyW', 'go'], ['KeyS', 'brake'], ['KeyH', 'horn'], ['KeyF', 'off']],
  [['KeyW', 'go'], ['KeyS', 'brake'], ['KeyH', 'horn'], ['KeyR', 'radio'], ['KeyF', 'out']],
  [['KeyW', 'faster'], ['KeyS', 'slower'], ['KeyF', 'out']],
  [['Space', 'jump'], ['KeyF', 'on']],
  [['KeyW', 'paddle'], ['KeyS', 'back'], ['KeyF', 'off']],
  // The paraglider: running (then the speed bar) and flaring have buttons beside the stick, for a two-thumbed landing.
  [['KeyW', 'run'], ['KeyS', 'flare'], ['KeyV', 'view'], ['KeyF', 'off']],
  [['KeyF', 'out']],
];

/** The "more" menu. */
export const MORE: readonly Action[] = [
  ['KeyT', 'talk'], ['KeyL', 'scores'], ['KeyJ', 'passport'], ['KeyO', 'clothes'],
  ['Digit1', 'wave'], ['Digit2', 'namaste'], ['Digit3', 'dance'], ['Digit4', 'cheer'],
  ['KeyB', 'scooter'], ['KeyC', 'car'], ['KeyP', 'plane'],
];

const DEAD = 0.28; // of the stick's reach: closer to the middle than this is at rest
const RUN = 0.92; // pushed this far, walking turns into running
const SLANT = 0.38; // sin 22.5°: eight even directions, so a slightly crooked push still goes straight

/** The keys the stick holds for `vehicle`, pushed to `x` (right) and `y` (down), 1 being its full reach. */
export function stickKeys(vehicle: number, x: number, y: number): string[] {
  const r = Math.hypot(x, y);
  if (r < DEAD || vehicle === PASSENGER) return [];
  const keys: string[] = [];
  if (vehicle === FOOT || vehicle === PLANE || vehicle === GLIDER || vehicle === HELICOPTER) {
    // On foot every way, as the camera sees it; in a plane the nose down and up; under a wing the speed bar and both brakes (a flare).
    const [up, down] = vehicle === PLANE || vehicle === HELICOPTER ? ['ArrowUp', 'ArrowDown'] : ['KeyW', 'KeyS'];
    if (y < -SLANT * r) keys.push(up);
    if (y > SLANT * r) keys.push(down);
    if (Math.abs(x) > SLANT * r) keys.push(x < 0 ? 'KeyA' : 'KeyD');
    if (vehicle === FOOT && r >= RUN) keys.push('ShiftLeft');
  } else if (Math.abs(x) > DEAD) keys.push(x < 0 ? 'KeyA' : 'KeyD');
  return keys;
}

/** The keys held by each finger. `send` hears a key go down with the first finger on it and up with the last. */
export function createKeys(send: (type: 'keydown' | 'keyup', code: string) => void) {
  const fingers = new Map<number, readonly string[]>();
  const held = new Set<string>();
  const sync = () => {
    const want = new Set([...fingers.values()].flat());
    for (const code of [...held]) if (!want.has(code) && held.delete(code)) send('keyup', code);
    for (const code of want) if (!held.has(code) && held.add(code)) send('keydown', code);
  };
  return {
    hold(finger: number, codes: readonly string[]) {
      fingers.set(finger, codes);
      sync();
    },
    drop(finger: number) {
      if (fingers.delete(finger)) sync();
    },
    /** Lets everything go, whatever is still touched. */
    clear() {
      fingers.clear();
      sync();
    },
  };
}

/** Keeps a pointer's events on `el` until it comes up. A finger is held there anyway; one the browser didn't make (a
 *  test's) can't be. */
export function capture(el: Element, pointer: number): void {
  try {
    el.setPointerCapture(pointer);
  } catch {
    // not a pointer the browser knows: nothing to keep
  }
}

// ---- Is this a touch screen? -------------------------------------------------------------------------------------

const coarse = () => matchMedia('(pointer: coarse)').matches;
const mark = (on: boolean) => document.documentElement.classList.toggle('is-touch', on);
/** Whether the player plays by touch (the page's `is-touch` class, which touch.css reads). */
export const touching = () => document.documentElement.classList.contains('is-touch');
/** A line without its key hint, "(M)", for someone with no keys. */
export const keyless = (s: string) => (touching() ? s.replace(/ \([A-Z]\)/, '') : s);

// Not in the unit tests, which have no page.
if (typeof document !== 'undefined') {
  if (coarse()) mark(true);
  window.addEventListener('pointerdown', (e) => e.pointerType === 'touch' && mark(true), true);
  // A laptop with a touch screen: typing in the game puts the keyboard's hints back.
  window.addEventListener('keydown', (e) => e.isTrusted && touching() && !coarse() && mark(false), true);
}

// ---- The layer ---------------------------------------------------------------------------------------------------

export interface Touch {
  el: HTMLElement;
  /** Once a frame with the engine's vehicle (`state()[5]`): shows its controls. */
  frame(vehicle: number): void;
  /** Back to the map of Nepal. */
  stop(): void;
}

/** The touch controls over `game` (the engine's canvas) in `screen`; `map` is the full map's dialog. */
export function createTouch(lang: Lang, screen: HTMLElement, game: HTMLElement, map: HTMLElement): Touch {
  const t = TEXT[lang];
  const off = new AbortController();
  const { signal } = off;

  const send = (type: 'keydown' | 'keyup', code: string) => {
    const key = ({ Space: ' ', ShiftLeft: 'Shift' } as Record<string, string>)[code] ?? /^(?:Key|Digit)(.)$/.exec(code)?.[1].toLowerCase() ?? code;
    game.dispatchEvent(new KeyboardEvent(type, { code, key, bubbles: true, cancelable: true }));
  };
  const press = (code: string) => (send('keydown', code), send('keyup', code));
  const keys = createKeys(send);

  const el = document.createElement('div');
  el.className = 'touch';
  el.innerHTML = `
    <button type="button" class="touch-map"></button>
    <button type="button" class="touch-btn touch-dots gloss" aria-expanded="false" aria-controls="touch-more"></button>
    <div class="touch-more gloss" id="touch-more" role="group" hidden></div>
    <button type="button" class="touch-fly gloss" hidden></button>
    <div class="touch-stick" role="group"><div class="touch-base gloss"><i></i><i></i><i></i><i></i><b></b></div></div>
    <div class="touch-actions"></div>`;
  const $ = <T extends HTMLElement = HTMLElement>(s: string) => el.querySelector<T>(s)!;
  const named = (b: HTMLElement, word: Word) => {
    b.dataset.word = word;
    b.append(Object.assign(document.createElement('span'), { textContent: t[word] }));
    return b;
  };
  const button = (className: string, word: Word, code = '') => {
    const b = document.createElement('button');
    b.type = 'button';
    b.className = className;
    if (code) b.dataset.code = code;
    return named(b, word);
  };

  // A tap by any finger: while another is down, on the stick say, a browser makes no click of it.
  const onTap = (node: HTMLElement, fn: (on: Element) => void) => {
    node.onpointerup = (e) => {
      const on = e.pointerType === 'touch' && document.elementFromPoint(e.clientX, e.clientY);
      if (on && node.contains(on)) fn(on);
    };
    node.addEventListener('touchend', (e) => e.cancelable && e.preventDefault()); // and no click as well
    node.onclick = (e) => fn(e.target as Element); // a mouse or a screen reader
  };

  // The map: the radar opens it.
  named($('.touch-map'), 'map');
  onTap($('.touch-map'), () => press('KeyM'));
  // The panels the keyboard closes with Esc: they close as the focus goes back to the game (social.ts).
  for (const panel of screen.querySelectorAll('.social-menu, .social-airport')) {
    const b = button('touch-shut', 'close');
    b.onclick = () => game.focus();
    panel.append(b);
  }

  // The airport's choices open from a button here, rather than by themselves over the controls (touch.css).
  const fly = $('.touch-fly');
  named(fly, 'planes');
  onTap(fly, () => (fly.dataset.word === 'harness' ? screen.querySelector<HTMLElement>('.glide-panel [data-k]')?.focus() : press('KeyP')));

  // Everything else there is a key for.
  const dots = $('.touch-dots');
  const more = $('.touch-more');
  named(dots, 'more');
  more.setAttribute('aria-label', t.more);
  more.append(...MORE.map(([code, word]) => button('touch-tile gloss', word, code)));
  const showMore = (open: boolean) => {
    more.hidden = !open;
    el.classList.toggle('is-more', open); // the buttons it covers step back
    dots.setAttribute('aria-expanded', String(open));
  };
  onTap(dots, () => showMore(more.hidden !== false)); // `hidden` can also be "until-found"
  onTap(more, (on) => {
    const b = on.closest<HTMLButtonElement>('button');
    if (!b || b.disabled) return;
    showMore(false);
    press(b.dataset.code!);
  });

  // The vehicle's buttons: each holds its key for as long as a finger is on it.
  const actions = $('.touch-actions');
  const at = (e: Event) => (e.target as Element).closest<HTMLElement>('[data-code]');
  actions.onpointerdown = (e) => {
    const b = at(e);
    if (!b) return;
    capture(b, e.pointerId); // a mouse or pen too
    b.classList.add('is-down');
    keys.hold(e.pointerId, [b.dataset.code!]);
  };
  // A screen reader's double tap is a click without a finger: a short press.
  actions.onclick = (e) => {
    const code = !e.detail && at(e)?.dataset.code;
    if (!code) return;
    keys.hold(-1, [code]);
    setTimeout(() => keys.drop(-1), 300);
  };

  // The stick, centred on its base, or wherever beside it the thumb comes down.
  const stick = $('.touch-stick');
  const base = $('.touch-base');
  const knob = $('.touch-base b');
  let thumb = -1; // the pointer on the stick
  let cx = 0, cy = 0, reach = 1;
  const push = (e: PointerEvent) => {
    const x = (e.clientX - cx) / reach, y = (e.clientY - cy) / reach, r = Math.max(1, Math.hypot(x, y));
    knob.style.transform = `translate(${((x / r) * reach).toFixed(1)}px, ${((y / r) * reach).toFixed(1)}px)`;
    keys.hold(e.pointerId, stickKeys(shown, x, y));
  };
  stick.onpointerdown = (e) => {
    if (thumb !== -1) return;
    thumb = e.pointerId;
    capture(stick, thumb);
    const r = base.getBoundingClientRect();
    reach = r.width * 0.36; // the knob stays inside the base
    cx = r.left + r.width / 2;
    cy = r.top + r.height / 2;
    const dx = e.clientX - cx, dy = e.clientY - cy;
    if (Math.hypot(dx, dy) > r.width * 0.6) {
      base.style.transform = `translate(${dx}px, ${dy}px)`;
      cx = e.clientX;
      cy = e.clientY;
    }
    base.classList.add('is-down');
    push(e);
  };
  stick.onpointermove = (e) => e.pointerId === thumb && push(e);
  const rest = () => {
    thumb = -1;
    base.style.transform = knob.style.transform = '';
    base.classList.remove('is-down');
  };
  const lift = (e: PointerEvent) => {
    keys.drop(e.pointerId);
    if (e.pointerId === thumb) rest();
    else at(e)?.classList.remove('is-down');
  };
  for (const pad of [stick, actions]) pad.onpointerup = pad.onpointercancel = lift;

  /** Lets go of everything: a panel or the map opened, the player left the page, or the vehicle changed. */
  const release = () => {
    keys.clear();
    rest();
    for (const b of actions.querySelectorAll('.is-down')) b.classList.remove('is-down');
  };
  game.addEventListener('blur', release, { signal });
  window.addEventListener('blur', release, { signal });
  document.addEventListener('visibilitychange', release, { signal });

  // Taps leave the focus in the game (a blur would let go of the keys), and one outside an open panel closes it.
  screen.addEventListener('mousedown', (e) => touching() && !map.contains(e.target as Node) && e.preventDefault(), { signal });
  screen.addEventListener(
    'pointerdown',
    (e) => {
      const on = e.target as Element;
      if (!touching() || map.contains(on)) return;
      if (!on.closest('.touch-more, .touch-dots')) showMore(false);
      if (!on.closest('.social-panel')) game.focus();
    },
    { signal, capture: true },
  );
  screen.addEventListener('contextmenu', (e) => touching() && e.preventDefault(), { signal });
  // The scenic flight (the airport's second choice) is for watching: no stick, no throttle.
  let passenger = false;
  screen.addEventListener(
    'click',
    (e) => {
      const k = (e.target as Element).closest<HTMLElement>('.social-airport [data-k]')?.dataset.k;
      if (k) passenger = k === '2';
    },
    { signal, capture: true },
  );

  const choices = [...screen.querySelectorAll<HTMLElement>('.social-airport')]; // the airport's, and the paragliders'
  let shown = -1;
  return {
    el,
    frame(vehicle) {
      // An open panel has the screen; the airport's waits behind its button until the player asks for it.
      const focus = document.activeElement;
      const panel = !!focus?.closest('.social-panel');
      if (screen.classList.contains('is-panel') !== panel) screen.classList.toggle('is-panel', panel);
      const waiting = choices.find((c) => !c.hidden);
      const peek = !!waiting && !waiting.contains(focus) && more.hidden === true;
      if (fly.hidden === peek) {
        fly.hidden = !peek;
        const word = waiting?.classList.contains('glide-panel') ? 'harness' : 'planes';
        if (peek && fly.dataset.word !== word) fly.replaceChildren(), named(fly, word);
      }
      const want = vehicle === PLANE && passenger ? PASSENGER : vehicle;
      if (want === shown) return;
      if (shown === PASSENGER) passenger = false; // out of the plane
      shown = want;
      release();
      if (actions.contains(document.activeElement)) game.focus(); // its button is about to go
      el.dataset.vehicle = String(want);
      actions.replaceChildren(...(ACTIONS[want] ?? []).map(([code, word], k) => button(`touch-btn gloss${k ? '' : ' is-main'}`, word, code)));
      stick.setAttribute('aria-label', want === PLANE || want === GLIDER || want === HELICOPTER ? t.fly : want === FOOT ? t.walk : t.steer);
      const [up, down] = base.children as unknown as HTMLElement[];
      [up.textContent, down.textContent] = want === PLANE ? [t.down, t.up] : want === GLIDER ? [t.speedBar, t.flare] : ['', ''];
      // Out on the lake nothing can be called: the boat comes back to land first.
      for (const b of more.querySelectorAll<HTMLButtonElement>('[data-code="KeyB"], [data-code="KeyC"], [data-code="KeyP"]')) b.disabled = want === BOAT || want === PASSENGER;
      more.querySelector<HTMLButtonElement>('[data-code="KeyO"]')!.disabled = want !== FOOT;
    },
    stop() {
      release();
      off.abort();
      el.remove();
    },
  };
}
