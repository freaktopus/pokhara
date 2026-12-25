import './menu.css';
import { saved, type SoundSettings } from '../ui/landing/sound';
import { ALWAYS, KEYS, cap, type KeyGroup, type Lang } from './keys';
import { qualityRow } from './quality-ui';
import { TEXT as TOUCH, touching } from './touch';
import { CREDITS } from './credits';

// The gear in the top right corner, and the one sheet that opens out of it: the pause menu (Esc), the settings (the
// gear), every key (F1 or ?) and the credits. Open, the gear is the way out. The ride waits while it is open; Esc goes back the way you came.

export type Page = 'pause' | 'settings' | 'keys' | 'credits';

// Nepali strings: please have a native speaker review changes.
const TEXT = {
  en: {
    pause: 'Paused', settings: 'Settings', keys: 'Keys', touchKeys: 'Controls', on: 'Ride on', map: 'Map', passport: 'Passport', leave: 'Leave the ride', menu: 'Menu', credits: 'Credits', close: 'Close',
    sound: 'Sound', music: 'Music', effects: 'Effects', now: 'Right now', stick: 'Thumb stick', or: 'or',
  },
  ne: {
    pause: 'रोकिएको', settings: 'सेटिङ', keys: 'किहरू', touchKeys: 'नियन्त्रण', on: 'अगाडि बढौँ', map: 'नक्सा', passport: 'राहदानी', leave: 'यात्राबाट निस्कौँ', menu: 'मेनु', credits: 'श्रेय', close: 'बन्द गर्नुहोस्',
    sound: 'आवाज', music: 'सङ्गीत', effects: 'प्रभाव ध्वनि', now: 'अहिले', stick: 'औँलाको स्टिक', or: 'वा',
  },
} satisfies Record<Lang, Record<string, string>>;

export interface MenuActions {
  /** The engine's vehicle now: its keys lead the list. */
  vehicle(): number;
  /** The ride stands still while the sheet is open, and goes on with the keys after. */
  hold(on: boolean): void;
  map(): void;
  passport?(): void;
  leave(): void;
  /** What only this city has to choose on the pause page (the player's machines). */
  extra?: HTMLElement;
}

export interface Menu {
  /** The gear, then the sheet: they go last in the ride's screen, over everything. */
  els: HTMLElement[];
  readonly page: Page | null;
  open(page: Page): void;
  close(): void;
  /** A key the ride heard: true when the menu took it. */
  key(e: KeyboardEvent): boolean;
}

function node<K extends keyof HTMLElementTagNameMap>(tag: K, className = '', text = ''): HTMLElementTagNameMap[K] {
  const e = document.createElement(tag);
  if (className) e.className = className;
  if (text) e.textContent = text;
  return e;
}
const button = (className: string, text: string, act: () => void) => Object.assign(node('button', className, text), { type: 'button', onclick: act });
const calm = () => matchMedia('(prefers-reduced-motion: reduce)').matches;

/** A key's cap as an element. */
export const keycap = (code: string): HTMLElement => node('kbd', `cap${cap(code).length > 1 ? ' is-wide' : ''}`, cap(code));

/** One vehicle's keys, or by touch its buttons. */
function group(g: KeyGroup, lang: Lang, lead: string): HTMLElement {
  const t = TEXT[lang];
  const el = node('section', `keys-group${lead ? ' is-now' : ''}`);
  const title = node('h3', '', g.name[lang]);
  if (lead) title.append(' ', node('small', '', lead));
  const list = node('dl');
  for (const r of g.rows) {
    if (touching() && !r.touch) continue;
    const dt = node('dt');
    if (touching()) dt.append(node('span', 'keys-touch', r.touch === 'stick' ? t.stick : TOUCH[lang][r.touch as keyof (typeof TOUCH)['en']]));
    else r.keys.forEach((k) => dt.append(keycap(k)));
    const line = node('div');
    line.append(dt, node('dd', '', r.does[lang]));
    list.append(line);
  }
  el.append(title, list);
  return el;
}

export function createMenu(lang: Lang, on: MenuActions): Menu {
  const t = TEXT[lang];
  let page: Page | null = null;
  const behind: Page[] = []; // the pages Esc goes back through

  const gear = button('game-gear', '', () => (page ? close() : open('settings')));
  const gearName = node('span', 'sr-only');
  const plate = node('span', 'gloss');
  plate.append(node('i'));
  gear.append(plate, gearName);
  const gearSays = (on: boolean) => {
    gear.setAttribute('aria-expanded', String(on));
    gear.title = gearName.textContent = on ? t.close : t.settings;
  };
  gearSays(false);
  const layer = node('div', 'menu');
  layer.hidden = true;
  const sheet = node('section', 'menu-sheet gloss');
  sheet.setAttribute('role', 'dialog');
  sheet.setAttribute('aria-modal', 'true');
  layer.append(sheet);
  layer.onpointerdown = (e) => {
    if (e.target === layer) close();
  };

  const pages: Record<Page, () => HTMLElement[]> = {
    pause() {
      const list = node('nav', 'menu-list');
      list.append(button('menu-go gloss is-main', t.on, close));
      list.append(button('menu-go is-map', t.map, () => leaveTo(on.map)));
      if (on.passport) list.append(button('menu-go is-passport', t.passport, () => leaveTo(on.passport!)));
      list.append(button('menu-go is-keys', touching() ? t.touchKeys : t.keys, () => open('keys')));
      list.append(button('menu-go is-settings', t.settings, () => open('settings')));
      return [list, ...(on.extra ? [on.extra] : []), button('menu-go is-leave', t.leave, () => leaveTo(on.leave))];
    },
    settings() {
      const s: SoundSettings = saved();
      const change = (c: Partial<SoundSettings>) => {
        Object.assign(s, c);
        try {
          localStorage.setItem('saptara.sound', JSON.stringify(s));
        } catch {
          // storage is off: the settings keep what they were
        }
        window.dispatchEvent(new Event('saptara-sound')); // the front page's sound and the ride's
        for (const r of [music, effects]) r.input.disabled = !s.on;
      };
      const row = (name: string, type: string, change: () => void) => {
        const label = node('label', 'setting');
        const el = node('input');
        el.type = type;
        el.onchange = change;
        label.append(node('span', '', name), el);
        return { label, input: el };
      };
      const sound = row(t.sound, 'checkbox', () => change({ on: sound.input.checked }));
      sound.input.checked = s.on;
      sound.input.setAttribute('role', 'switch');
      const level = (name: string, key: 'music' | 'effects') => {
        const r = row(name, 'range', () => change({ [key]: Number(r.input.value) / 100 }));
        r.input.step = '5'; // 0 to 100, as a range is
        r.input.value = String(Math.round(s[key] * 100));
        r.input.disabled = !s.on;
        return r;
      };
      const music = level(t.music, 'music'), effects = level(t.effects, 'effects');
      const graphics = qualityRow();
      graphics.words(lang);
      return [sound.label, music.label, effects.label, graphics.el, button('menu-go is-keys', touching() ? t.touchKeys : t.keys, () => open('keys')), button('menu-go is-credits', t.credits, () => open('credits'))];
    },
    credits: () =>
      CREDITS.map((c) => {
        const p = node('p', 'credit');
        const link = Object.assign(node('a', '', c.licence), { href: c.url, target: '_blank', rel: 'noopener' });
        p.append(node('b', '', c.what[lang]), `${c.who} `, link);
        return p;
      }),
    keys() {
      const now = on.vehicle();
      const mine = KEYS.find((g) => g.vehicle === now) ?? KEYS[0];
      const any = KEYS.find((g) => g.vehicle === ALWAYS)!;
      const all = node('div', 'keys');
      all.append(group(mine, lang, t.now), group(any, lang, ''), ...KEYS.filter((g) => g !== mine && g !== any).map((g) => group(g, lang, '')));
      return [all];
    },
  };

  function open(to: Page, back = false): void {
    const fresh = !page;
    if (page === to) return;
    if (page && !back) behind.push(page);
    const from = behind.at(-1);
    page = to;
    if (fresh) on.hold(true);
    layer.hidden = false;
    layer.dataset.page = to;
    gearSays(true);
    const name = to === 'keys' && touching() ? t.touchKeys : t[to];
    sheet.setAttribute('aria-label', name);
    const head = node('header');
    // One way back and one way out, in the same two places on every page.
    if (from || to !== 'pause') head.append(button('menu-back', !from || from === 'pause' ? t.menu : t[from], goBack));
    head.append(node('h2', '', name));
    const body = node('div', 'menu-body');
    body.append(...pages[to]());
    sheet.replaceChildren(head, body);
    (to === 'keys' || to === 'credits' ? head : body).querySelector<HTMLElement>('button, input')!.focus({ preventScroll: true });
    if (fresh && !calm()) sheet.animate([{ clipPath: 'circle(1.4rem at calc(100% - 1.4rem) 1.4rem)' }, { clipPath: 'circle(150% at calc(100% - 1.4rem) 1.4rem)' }], { duration: 260, easing: 'cubic-bezier(0.22, 0.8, 0.24, 1)' });
  }
  /** To the page before, or from one opened by itself to the pause menu. */
  const goBack = () => open(behind.pop() ?? 'pause', true);
  function shutNow(): void {
    page = null;
    behind.length = 0;
    gearSays(false);
  }
  /** Back into the gear, and the ride goes on at once: nobody waits for a sheet to leave. */
  function close(): void {
    if (!page) return;
    shutNow();
    on.hold(false);
    if (calm()) return void (layer.hidden = true);
    layer.inert = true;
    void sheet
      .animate([{ clipPath: 'circle(120% at calc(100% - 1.4rem) 1.4rem)' }, { clipPath: 'circle(1.4rem at calc(100% - 1.4rem) 1.4rem)', opacity: 0.6 }], { duration: 150, easing: 'ease-in' })
      .finished.catch(() => {})
      .then(() => {
        layer.inert = false;
        if (!page) layer.hidden = true;
      });
  }
  /** Straight on to something else that holds the ride itself. */
  function leaveTo(act: () => void): void {
    shutNow();
    layer.hidden = true;
    on.hold(false);
    act();
  }

  /** What Tab stops at in the sheet, in order. */
  const stops = () => [...layer.querySelectorAll<HTMLElement>('button, input:not(:disabled), select, a')];
  layer.addEventListener('keydown', (e) => {
    e.stopPropagation(); // the sheet has the keys, not the ride
    if (e.key === 'Escape') behind.length ? goBack() : close();
    else if (e.key === 'F1' || e.key === '?') page === 'keys' ? close() : open('keys');
    else if ((page === 'keys' || page === 'credits') && /^(Arrow(Up|Down)|Page(Up|Down))$/.test(e.key)) sheet.querySelector('.menu-body')!.scrollBy({ top: (e.key.endsWith('Down') ? 1 : -1) * (e.key[0] === 'P' ? 400 : 80) });
    else if ((e.key === 'ArrowDown' || e.key === 'ArrowUp') && page === 'pause' && (e.target as Element).closest('.menu-list')) {
      const all = [...layer.querySelectorAll<HTMLElement>('.menu-list button')];
      all[(all.indexOf(e.target as HTMLElement) + (e.key === 'ArrowDown' ? 1 : -1) + all.length) % all.length].focus();
    } else if (e.key === 'Tab' && e.shiftKey && e.target === stops()[0]) gear.focus(); // the gear is the sheet's last stop
    else return;
    e.preventDefault();
  });

  return {
    els: [layer, gear],
    get page() {
      return page;
    },
    open,
    close,
    key(e) {
      if (page && e.key === 'Tab' && !e.shiftKey) {
        e.preventDefault(); // from the gear round to the top again
        stops()[0].focus();
        return true;
      }
      if (e.repeat || e.ctrlKey || e.metaKey || e.altKey) return false;
      const to = e.key === 'F1' || e.key === '?' ? 'keys' : e.key === 'Escape' ? 'pause' : null;
      if (!to) return false;
      e.preventDefault();
      if (page) close(); // the gear has the focus
      else open(to);
      return true;
    },
  };
}
