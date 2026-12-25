// The wardrobe: who the player is in the street. It opens from the person themselves (a tap or click on them, or O),
// turns the camera to face them, and keeps the choice between visits. Everyone in the same world sees it.
import './wardrobe.css';
import data from '../../content/wardrobe.json';
import type { ClientMsg, Net } from './net';

type Lang = 'en' | 'ne';
/** Outfit, face, skin, hair, colour: indexes into content/wardrobe.json. */
export type Look = [number, number, number, number, number];

const KEY = 'saptara.look';
const LISTS = [data.outfits.length, data.faces, data.skins.length, data.hairs.length, data.colours.length];
const FOOT = 3; // the engine's vehicle number

const TEXT = {
  en: {
    title: 'What you wear', everyday: 'Every day', dress: 'Dress of the communities', face: 'Face', skin: 'Skin', hair: 'Hair', colour: 'Colour', own: 'As it is worn', done: 'Done', left: 'Turn left', right: 'Turn right',
    hairs: ['Black', 'Dark brown', 'Grey'],
    colours: ['As it is worn', 'Forest green', 'Black', 'Navy', 'Maroon', 'Red', 'Marigold', 'Teal', 'Cream'],
  },
  ne: {
    title: 'तपाईंको पहिरन', everyday: 'दैनिक', dress: 'समुदायका पोसाक', face: 'अनुहार', skin: 'छाला', hair: 'कपाल', colour: 'रङ', own: 'चलनअनुसार', done: 'भयो', left: 'बायाँ घुमाउने', right: 'दायाँ घुमाउने',
    hairs: ['कालो', 'गाढा खैरो', 'फुलेको'],
    colours: ['चलनअनुसार', 'गाढा हरियो', 'कालो', 'गाढा नीलो', 'कलेजी', 'रातो', 'सयपत्री', 'फिरोजा', 'क्रिम'],
  },
};

/** A saved or received look, or null if it isn't one of ours. */
export function parseLook(v: unknown): Look | null {
  return Array.isArray(v) && v.length === LISTS.length && v.every((n, k) => Number.isInteger(n) && n >= 0 && n < LISTS[k]) ? (v as Look) : null;
}

/** Everyone's looks as the engine's `set_looks` takes them: `[id, …look]` each. */
export const packLooks = (looks: ReadonlyMap<number, number[]>): Float32Array =>
  new Float32Array([...looks].flatMap(([id, l]) => (parseLook(l) ? [id, ...l] : [])));

interface WardrobeEngine {
  wear(outfit: number, face: number, skin: number, hair: number, colour: number): void;
  set_looks(records: Float32Array): void;
  player_on_screen(): Float32Array;
  look(view: Float32Array): void;
}

export interface Wardrobe {
  el: HTMLElement;
  readonly open: boolean;
  /** Once a frame with the engine's `state()`. */
  frame(state: ArrayLike<number>): void;
  /** O, on foot; true when used. */
  key(e: KeyboardEvent): boolean;
  stop(): void;
}

/** `stretch`: how much larger than the engine's canvas the picture is on screen. */
export function createWardrobe(m: WardrobeEngine, lang: Lang, game: HTMLElement, net: Pick<Net, 'on' | 'send' | 'looks'>, stretch: () => number): Wardrobe {
  const t = TEXT[lang];
  let saved: Look | null = null;
  try {
    saved = parseLook(JSON.parse(localStorage.getItem(KEY) ?? 'null'));
  } catch {
    // nothing saved, or storage is off: the choice lasts this visit
  }
  const look: Look = saved ?? [0, 0, 0, 0, 0];
  let chosen = !!saved; // until they choose, others see them in one of the street's looks
  if (saved) m.wear(...look);

  const el = document.createElement('section');
  el.className = 'wardrobe gloss';
  el.hidden = true;
  el.setAttribute('role', 'dialog');
  el.setAttribute('aria-label', t.title);
  const group = (k: number, legend: string, items: { i: number; label: string; swatch?: string }[], cls: string) =>
    `<fieldset class="${cls}" data-k="${k}"><legend>${legend}</legend><div>${items
      .map(({ i, label, swatch }) => `<label${swatch === undefined ? '' : ` class="is-swatch${swatch ? '' : ' is-own'}" style="--c:${swatch || 'none'}" title="${label}"`}><input type="radio" name="wardrobe-${k}" value="${i}"${swatch === undefined ? '' : ` aria-label="${label}"`}>${swatch === undefined ? `<span>${label}</span>` : ''}</label>`)
      .join('')}</div></fieldset>`;
  const outfits = data.outfits.map((o, i) => ({ i, of: o.of?.[lang], label: o.of ? `<b>${o.of[lang]}</b> ${o[lang]}` : o[lang] }));
  const digit = new Intl.NumberFormat(lang === 'ne' ? 'ne-NP-u-nu-deva' : 'en');
  el.innerHTML = `
    <header><h2>${t.title}</h2><button type="button" class="wardrobe-done gloss is-main">${t.done}</button></header>
    <div class="wardrobe-turn"><button type="button" data-turn="-1" aria-label="${t.left}">↶</button><button type="button" data-turn="1" aria-label="${t.right}">↷</button></div>
    <div class="wardrobe-lists">
      ${group(1, t.face, Array.from({ length: data.faces }, (_, i) => ({ i, label: digit.format(i + 1) })), 'is-row')}
      ${group(2, t.skin, data.skins.map((swatch, i) => ({ i, label: `${t.skin} ${digit.format(i + 1)}`, swatch })), 'is-row')}
      ${group(3, t.hair, data.hairs.map((swatch, i) => ({ i, label: t.hairs[i], swatch })), 'is-row')}
      ${group(4, t.colour, data.colours.map((swatch, i) => ({ i, label: t.colours[i], swatch })), 'is-row')}
      ${group(0, t.everyday, outfits.filter((o) => !o.of), 'is-list')}
      ${group(0, t.dress, outfits.filter((o) => o.of), 'is-list')}
    </div>`;
  const show = () => {
    for (const input of el.querySelectorAll('input')) input.checked = look[Number(input.closest('fieldset')!.dataset.k)] === Number(input.value);
    el.querySelector<HTMLFieldSetElement>('[data-k="4"]')!.hidden = !!data.outfits[look[0]].own;
  };
  show();

  const tell = () => chosen && net.send({ t: 'look', look } satisfies ClientMsg);
  let telling: ReturnType<typeof setTimeout> | undefined;
  el.onchange = (e) => {
    const input = e.target as HTMLInputElement;
    look[Number(input.closest('fieldset')!.dataset.k)] = Number(input.value);
    if (data.outfits[look[0]].own) look[4] = 0;
    chosen = true;
    m.wear(...look);
    show();
    try {
      localStorage.setItem(KEY, JSON.stringify(look));
    } catch {
      // as above
    }
    clearTimeout(telling);
    telling = setTimeout(tell, 400); // once they stop trying things on
  };

  let turn = 0.35; // how far round the person the camera stands, from straight ahead of them
  let turning = 0;
  let nudge = 0; // what is left of a tapped turn
  let last = 0;
  const close = () => {
    if (el.hidden) return;
    el.hidden = true;
    turning = nudge = 0;
    m.look(new Float32Array(0));
    game.focus();
  };
  const open = () => {
    turn = 0.35;
    el.hidden = false;
    el.querySelector<HTMLInputElement>('[data-k="0"] input:checked')?.focus();
  };
  el.querySelector<HTMLButtonElement>('.wardrobe-done')!.onclick = close;
  for (const b of el.querySelectorAll<HTMLButtonElement>('[data-turn]')) {
    const by = Number(b.dataset.turn);
    let since = 0;
    b.onpointerdown = (e) => ([turning, since] = [by, e.timeStamp]);
    b.onpointerup = b.onpointerleave = b.onpointercancel = () => (turning = 0);
    b.onclick = (e) => (!e.detail || e.timeStamp - since < 250) && (nudge += by * 0.7); // the keyboard, or a tap too short to turn them
  }
  el.onkeydown = (e) => {
    e.stopPropagation(); // the ride's keys
    if (e.code === 'Escape' || (e.code === 'KeyO' && !e.repeat)) {
      e.preventDefault();
      close();
    }
  };

  // A tap on the person opens it; with it open, a drag on the street turns them.
  let foot = false;
  let down: { x: number; y: number; at: number; turn: number; id: number } | null = null;
  const onMe = (e: PointerEvent) => {
    if (!foot || !el.hidden) return false;
    const at = game.getBoundingClientRect();
    const box = m.player_on_screen();
    const k = stretch();
    const [x, y] = [(e.clientX - at.left) / k, (e.clientY - at.top) / k];
    return box[3] > box[1] && x >= box[0] && x <= box[2] && y >= box[1] && y <= box[3];
  };
  const off = new AbortController();
  const { signal } = off;
  const view = game.closest<HTMLElement>('.game') ?? game;
  const outside = (e: Event) => !(e.target as Element).closest('button, input, label, a, [role="dialog"], .touch-stick, .pg-game');
  view.addEventListener('pointerdown', (e) => {
    if (outside(e) && (!el.hidden || onMe(e))) down = { x: e.clientX, y: e.clientY, at: e.timeStamp, turn, id: e.pointerId };
  }, { signal, capture: true });
  view.addEventListener('pointermove', (e) => {
    if (down && e.pointerId === down.id && !el.hidden) turn = down.turn + (e.clientX - down.x) * 0.01;
    else if (e.pointerType === 'mouse' && !e.buttons) game.style.cursor = onMe(e) ? 'pointer' : '';
  }, { signal, capture: true });
  view.addEventListener('pointerup', (e) => {
    const d = down;
    if (!d || e.pointerId !== d.id) return;
    down = null;
    if (el.hidden && e.timeStamp - d.at < 400 && Math.hypot(e.clientX - d.x, e.clientY - d.y) < 10) open();
  }, { signal, capture: true });
  view.addEventListener('pointercancel', () => (down = null), { signal, capture: true });

  const others = () => m.set_looks(packLooks(net.looks));
  const heard = [net.on('joined', () => (others(), tell())), net.on('enter', others), net.on('leave', others), net.on('look', others)];
  others();
  tell();

  return {
    el,
    get open() {
      return !el.hidden;
    },
    frame(st) {
      foot = st[5] === FOOT;
      const now = performance.now();
      const dt = Math.min(0.1, (now - last) / 1000);
      last = now;
      if (el.hidden) return;
      if (!foot) return close();
      const ease = nudge * Math.min(1, dt * 9);
      nudge -= ease;
      turn += turning * dt * 2 + ease;
      // In front of them, a little below the eyes, with room left for the panel: at the side, or on a phone below.
      const wide = view.clientWidth > 700;
      const a = st[4] + Math.PI + turn;
      const back = wide ? 3.1 : 4.2;
      const [fx, fz] = [-Math.sin(a), -Math.cos(a)]; // from the person to the camera is against this
      const side = wide ? 0.62 : 0;
      const [cx, cz] = [st[0] - fz * side, st[2] + fx * side];
      const aim = st[1] + (wide ? 0.92 : 0.25);
      m.look(new Float32Array([cx - fx * back, aim + 0.35, cz - fz * back, cx, aim, cz]));
    },
    key(e) {
      if (e.code !== 'KeyO' || !foot || e.repeat || e.ctrlKey || e.metaKey || e.altKey) return false;
      e.preventDefault();
      open();
      return true;
    },
    stop() {
      close();
      off.abort();
      clearTimeout(telling);
      for (const f of heard) f();
      game.style.cursor = '';
      el.remove();
    },
  };
}
