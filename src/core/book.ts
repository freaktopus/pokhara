import './passport.css';
import { ARRIVAL, MOMENTS, PAGES, PLACES, bearing, connectPassport, createPassport, createWatcher, distance, entry, groundOf, invitations, listen, type Lang, type Moment, type Place, type World } from './passport';
import { INK_FILTERS, STAMPS, edgeSvg, stampSvg } from './stamps';
import { formatDistance } from './map';
import { clock, fill, formatRupees, type SocialEngine } from './social';
import type { Net } from './net';
import type { Cue } from './sound';

// The passport as an object: a small cloth-bound book in the corner of the ride, the stamp coming down on a slip of
// its paper, and the book itself (J) with pages to turn. Everything it knows comes from passport.ts.

const TEXT = {
  en: {
    book: 'Your passport',
    short: 'Passport',
    belongs: 'Belongs to',
    nobody: 'whoever is holding it',
    stamp: '1 stamp',
    stamps: '{n} stamps',
    best: 'Best ring flight: {rings} rings in {time}',
    next: 'If you’re going out anyway',
    all: 'That’s all of them. You know Pokhara better than most people born here.',
    moments: 'Things that just happen',
    go: 'Show me the way',
    going: 'It’s on your map',
    close: 'Close the book',
    forward: 'Next page',
    back: 'Previous page',
    metres: 'm',
    km: 'km',
  },
  // Nepali strings: please have a native speaker review changes.
  ne: {
    book: 'तपाईंको राहदानी',
    short: 'राहदानी',
    belongs: 'यो किताब',
    nobody: 'जसको हातमा छ, उसैको',
    stamp: '१ छाप',
    stamps: '{n} छाप',
    best: 'उत्कृष्ट रिङ उडान: {time} मा {rings} रिङ',
    next: 'बाहिर निस्कने नै हो भने',
    all: 'सबै भेटियो। यहीँ जन्मेकाले भन्दा बढी पोखरा चिन्नुभयो।',
    moments: 'त्यत्तिकै भइदिने कुरा',
    go: 'बाटो देखाउनुहोस्',
    going: 'नक्सामा राखियो',
    close: 'किताब बन्द गर्नुहोस्',
    forward: 'अर्को पाना',
    back: 'अघिल्लो पाना',
    metres: 'मि.',
    km: 'कि.मि.',
  },
} satisfies Record<Lang, Record<string, string>>;

const PRESS_AT = 640; // ms into the ceremony when rubber meets paper (passport.css)
const HIT_IN = 95; // ms into the two recordings when it lands
const PAID_AT = 1350; // the rupees come once the hand has gone
const READ_MS = 5600; // then the slip goes into the book
const LURE_MS = 14_000; // how long a riddle stays beside the book
const REMIND_MS = 180_000;

// The cover: madder cloth, and in gold the two roofs of Tal Barahi under the fishtail.
const COVER = `<svg viewBox="0 0 100 139" aria-hidden="true"><g fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round" stroke-linecap="round">
<path d="M8 8H92V131H8Z"/><path d="M22 66L38 47L43 51L49 34L52 41L56 35L63 54L67 51L78 66"/>
<path d="M50 60V56M34 76Q50 71 66 76L50 62ZM28 88Q50 82 72 88L60 77H40ZM40 86V94M60 86V94M47 94V88H53V94M30 95H70M26 99Q34 97 42 99T58 99T74 99M34 103Q42 101 50 103T66 103"/></g>
<text x="50" y="27" class="s-ne" font-size="9.500">पोखरा राहदानी</text><text x="50" y="120" class="s-en" font-size="8.500" letter-spacing=".12em">POKHARA PASSPORT</text></svg>`;
// The office stamp seen from above: a block as big as its rubber, and the turned knob the hand holds.
const HANDLE = `<div class="pass-wood"></div><svg viewBox="0 0 110 140" aria-hidden="true"><defs><linearGradient id="pass-wood" x2="1"><stop stop-color="#6d4021"/><stop offset=".35" stop-color="#b57a45"/><stop offset=".6" stop-color="#9c6437"/><stop offset="1" stop-color="#4e2c14"/></linearGradient></defs>
<ellipse cx="55" cy="122" rx="34" ry="11" fill="#2a1608" opacity=".35"/><path fill="url(#pass-wood)" d="M55 3C83 3 93 25 85 45C79 61 71 68 71 88C71 104 77 110 82 117Q83 127 55 127T28 117C33 110 39 104 39 88C39 68 31 61 25 45C17 25 27 3 55 3Z"/><path fill="#e8bd88" opacity=".5" d="M42 13Q31 27 39 45Q45 57 46 75Q39 59 33 45Q27 25 42 13Z"/></svg>`;

const el = (tag: string, cls: string, html = '') => {
  const e = document.createElement(tag);
  e.className = cls;
  e.innerHTML = html;
  return e;
};
const button = (cls: string, label: string, html = '') => {
  const b = el('button', cls, html) as HTMLButtonElement;
  b.type = 'button';
  b.setAttribute('aria-label', label);
  return b;
};
const words = (cls: string, text: string, tag = 'p') => {
  const e = el(tag, cls);
  e.textContent = text;
  return e;
};
const calm = () => matchMedia('(prefers-reduced-motion: reduce)').matches;

export interface PassportOptions {
  lang: Lang;
  engine: SocialEngine;
  net: Net;
  world: World;
  cue(kind: Cue): void;
  /** Sets the map's waypoint, in ground metres. */
  waypoint(x: number, z: number): void;
  /** The ride stands still while the book is open, and gets the keys back after. */
  hold(on: boolean): void;
}

export function startPassport(o: PassportOptions) {
  const t = TEXT[o.lang];
  const other: Lang = o.lang === 'en' ? 'ne' : 'en';
  let store: Storage | null = null;
  try {
    store = localStorage;
  } catch {
    // blocked: the passport lasts this visit
  }
  const mine = createPassport(store);
  /** Numbers in the book are written in its language's digits. */
  const digits = (s: string | number) => (o.lang === 'ne' ? String(s).replace(/\d/g, (d) => '०१२३४५६७८९'[+d]) : String(s));
  const day = (at: number) => new Date(at * 1000).toLocaleDateString('en-GB', { day: '2-digit', month: 'short', year: 'numeric' }).toUpperCase();
  let rupees: number | null = null;
  let where: ArrayLike<number> = [0, 0, 0, 0, 0, 0];
  let wingSeen = PLACES.some((p) => p.vehicle && mine.stamps.has(p.id)); // the two paraglider places wait for a paraglider
  const inBook = (p: Place) => p.vehicle === undefined || wingSeen;

  const root = el('div', 'pass', INK_FILTERS);
  root.lang = o.lang;

  // --- The corner of the ride: the book's button (game.ts puts it in the row of things to do), and one place worth going to. ---
  const small = button('social-key pass-small gloss', t.short, `<span>${t.short}</span> <kbd>J</kbd>`);
  const tip = el('div', 'pass-next');
  const corner = el('div', 'pass-corner');
  corner.append(tip);
  root.append(corner);

  interface Line {
    place: Place;
    el: HTMLButtonElement;
    needle: HTMLElement;
    far: HTMLElement;
    shownTurn: number;
    shownFar: string;
  }
  let lines: Line[] = [];
  let lureUntil = 0, remindAt = 0, tickAt = 0, lookAt = 0;
  function invite(n: number, now: number): void {
    if (matchMedia('(max-width: 760px), (max-height: 520px)').matches) n = 1; // three would lie over the road there
    lines = invitations(mine.stamps, where[0], where[2], n).map((place) => {
      const b = button('pass-line gloss', `${place.lure[o.lang]} ${t.go}`, '<span class="pass-lure"></span><span class="pass-way"><i></i><b></b></span>');
      b.querySelector('.pass-lure')!.textContent = place.lure[o.lang];
      b.onclick = () => {
        lead(place);
        lureUntil = performance.now() + 2500;
        b.classList.add('is-set');
        b.querySelector('.pass-lure')!.textContent = t.going;
      };
      return { place, el: b, needle: b.querySelector('i')!, far: b.querySelector('b')!, shownTurn: NaN, shownFar: '' };
    });
    tip.replaceChildren(...lines.map((l) => l.el));
    lureUntil = now + LURE_MS * (n > 1 ? 1.6 : 1);
    remindAt = now + REMIND_MS;
    tip.classList.add('is-telling');
  }
  /** Four times a second: how far, which way, and whether somewhere else has come much nearer. */
  function guide(now: number): void {
    if (now < tickAt) return;
    tickAt = now + 250;
    const x = where[0], z = where[2], h = where[4];
    for (const l of lines) {
      const far = digits(formatDistance(distance(l.place.id, x, z), t.metres, t.km));
      if (far !== l.shownFar) l.far.textContent = l.shownFar = far;
      const turn = Math.round((((bearing(l.place.id, x, z) + h) * 180) / Math.PI) / 4) * 4;
      if (turn !== l.shownTurn) l.needle.style.rotate = `${(l.shownTurn = turn)}deg`;
    }
    if (tip.classList.contains('is-telling') && now > lureUntil) {
      if (lines.length > 1) invite(1, now); // three to choose from, then the nearest one quietly
      tip.classList.remove('is-telling');
    }
    if (!lines.length || now < lookAt) return;
    lookAt = now + 2000;
    const near = invitations(mine.stamps, x, z, 1)[0];
    const nearer = near && near !== lines[0].place && lines.length === 1 && distance(near.id, x, z) < 0.6 * distance(lines[0].place.id, x, z);
    if (nearer || now > remindAt) invite(1, now);
  }
  const lead = (p: Place) => {
    const [x, z] = groundOf(p.id);
    o.waypoint(x, z);
  };

  // --- The stamp coming down. One at a time, never in the way: nothing in it takes a click. ---
  const press = el('div', 'pass-press');
  press.hidden = true;
  press.setAttribute('aria-hidden', 'true');
  // What a screen reader hears of it: a live region has to be there before its words are.
  const said = el('p', 'pass-said');
  said.setAttribute('role', 'status');
  root.append(press, said);
  const queue: string[] = [];
  let busy = false;
  let showing = '', since = 0; // the stamp in hand, and since when
  const paid = new Map<string, number>(); // rupees for stamps still waiting their turn
  /** The server paid for a stamp: on its own slip while that's out, else beside the little book. */
  function pay(id: string, n: number): void {
    if (queue.includes(id)) return void paid.set(id, n);
    const on = showing === id ? press.querySelector('.pass-slip') : null;
    later(on ? Math.max(0, PAID_AT - performance.now() + since) : 0, () => {
      const sum = words('pass-paid', `+${digits(formatRupees(n))}`);
      (on ?? corner).append(sum);
      said.textContent += ` ${sum.textContent}`;
      o.cue('rupees');
      if (!on) later(3000, () => sum.remove());
    });
  }
  const timers = new Set<number>();
  const later = (ms: number, f: () => void) => {
    const id = window.setTimeout(() => {
      timers.delete(id);
      f();
    }, ms);
    timers.add(id);
  };
  function bring(): void {
    const id = queue.shift();
    if (!id || busy) return;
    busy = true;
    showing = id;
    since = performance.now();
    const e = entry(id)!;
    const soft = PLACES.find((p) => p.id === id)?.sacred || id === 'namaste' || id === 'still-minute';
    const slip = el('div', 'pass-slip', `<div class="pass-ink">${stampSvg(id, e.name, mine.stamps.size, day(mine.stamps.get(id)!))}</div>`);
    slip.style.setProperty('--tilt', `${tilt(id)}deg`);
    slip.append(words('pass-name', e.name[o.lang]), words('pass-fact', e.fact[o.lang]));
    const [w, h] = STAMPS[id].size;
    const tool = el('div', 'pass-tool', HANDLE);
    tool.style.setProperty('--w', String(w));
    tool.style.setProperty('--h', String(h));
    press.className = `pass-press${soft ? ' is-soft' : ''}`;
    press.replaceChildren(slip, tool);
    press.hidden = false;
    said.textContent = `${e.name[o.lang]}. ${e.fact[o.lang]}`;
    const sum = paid.get(id);
    if (sum) pay(id, sum);
    paid.delete(id);
    later(calm() ? 0 : PRESS_AT - HIT_IN, () => o.cue(soft ? 'press' : 'stamp'));
    later(READ_MS, () => press.classList.add('is-going'));
    later(READ_MS + 480, () => {
      press.hidden = true;
      small.classList.remove('is-fed');
      void small.offsetWidth; // so a second stamp bumps the book again
      small.classList.add('is-fed');
      busy = false;
      showing = '';
      const places = PLACES.reduce((n, p) => n + (mine.stamps.has(p.id) ? 1 : 0), 0);
      if (!queue.length) invite(places === 1 ? 3 : 1, performance.now());
      bring();
    });
  }
  /** Each stamp sits at its own small angle, always the same one. */
  const tilt = (id: string) => PLACES.find((p) => p.id === id)?.spot[2] ?? ((id.charCodeAt(0) * 7 + id.length * 5) % 9) - 4;

  // Before the link: somebody signed in already is greeted at once.
  let open = false, at = 0, turning = false;
  const link = connectPassport(o.net, mine, () => void (open && show(at)), pay);
  function give(id: string): void {
    const now = Math.floor(Date.now() / 1000);
    const fresh = mine.give(id, now);
    if (fresh) link.keep(id, now);
    link.claim(id);
    if (!fresh) return;
    queue.push(id);
    bring();
  }
  const watcher = createWatcher(o.world, give);
  const engine = listen(o.engine, watcher, (rings, s) => mine.flew(rings, s));
  const offRupees = o.net.on('rupees', (m) => void (rupees = m.total));
  if (o.net.me) rupees = o.net.me.rupees;

  // --- The book. ---
  const layer = el('div', 'pass-open');
  layer.hidden = true;
  layer.setAttribute('role', 'dialog');
  layer.setAttribute('aria-modal', 'true');
  layer.setAttribute('aria-label', t.book);
  layer.tabIndex = -1;
  const book = el('div', 'book');
  const left = el('div', 'book-side is-left');
  const right = el('div', 'book-side is-right');
  const prev = button('book-turn is-prev', t.back);
  const next = button('book-turn is-next', t.forward);
  const shut = button('book-close', t.close);
  const note = el('div', 'book-note');
  note.setAttribute('aria-live', 'polite');
  book.append(left, right, prev, next, shut, note);
  layer.append(book);
  root.append(layer);

  /** The two pages side by side, or one at a time where only one fits. */
  const wide = () => innerWidth > innerHeight * 1.02;
  const sheets: (() => HTMLElement)[] = [front, ahead, ...PAGES.map((p) => () => places(p.id, p.name)), () => moments(0, 7), () => moments(7, MOMENTS.length)];

  function page(cls: string, title?: string): HTMLElement {
    const p = el('div', `page ${cls}`);
    if (title) p.append(words('page-title', title, 'h2'));
    return p;
  }
  function front(): HTMLElement {
    const p = page('is-front');
    p.append(words('page-name', o.lang === 'en' ? 'Pokhara Passport' : 'पोखरा राहदानी', 'h2'), words('page-alt', o.lang === 'en' ? 'पोखरा राहदानी' : 'Pokhara Passport'));
    p.append(words('page-label', t.belongs), words('page-holder', o.net.me?.name ?? t.nobody));
    const n = mine.stamps.size;
    p.append(words('page-count', n === 1 ? t.stamp : fill(t.stamps, { n: digits(n) })));
    if (rupees !== null) p.append(words('page-line', digits(formatRupees(rupees))));
    if (mine.best) p.append(words('page-line', fill(t.best, { rings: digits(mine.best[0]), time: digits(clock(mine.best[1])) })));
    const got = mine.stamps.get(ARRIVAL.id);
    if (got) {
      const s = el('div', 'page-arrival', stampSvg(ARRIVAL.id, ARRIVAL.name, 1, day(got)));
      p.append(s);
    }
    return p;
  }
  function ahead(): HTMLElement {
    const p = page('is-ahead', t.next);
    const list = invitations(mine.stamps, where[0], where[2], 3);
    if (!list.length) p.append(words('page-all', t.all));
    for (const place of list) {
      const b = button('page-way', `${place.lure[o.lang]} ${t.go}`, `${edgeSvg(place.id)}<span></span><b></b>`);
      b.querySelector('span')!.textContent = place.lure[o.lang];
      b.querySelector('b')!.textContent = digits(formatDistance(distance(place.id, where[0], where[2]), t.metres, t.km));
      b.onclick = () => {
        lead(place);
        b.classList.add('is-set');
        b.querySelector('b')!.textContent = t.going;
      };
      p.append(b);
    }
    return p;
  }
  function places(id: string, name: Readonly<Record<Lang, string>>): HTMLElement {
    const p = page('is-places', name[o.lang]);
    PLACES.forEach((place, k) => {
      if (place.page !== id || !inBook(place)) return;
      const got = mine.stamps.get(place.id);
      const b = button('page-stamp', got ? place.name[o.lang] : place.lure[o.lang], got ? stampSvg(place.id, place.name, k) : edgeSvg(place.id));
      const [x, y, r] = place.spot;
      b.style.cssText = `--x:${x};--y:${y};--r:${r}deg`;
      b.onclick = () => tell(place, got, b);
      p.append(b);
    });
    return p;
  }
  function moments(from: number, to: number): HTMLElement {
    const p = page('is-moments', from ? undefined : t.moments);
    MOMENTS.slice(from, to).forEach((m: Moment, k) => {
      const got = mine.stamps.has(m.id);
      const row = el('div', `page-moment${got ? '' : ' is-open'}`, `<div>${got ? stampSvg(m.id, m.name, k) : ''}</div>`);
      const say = el('p', '');
      if (got) say.append(words('', m.name[o.lang], 'b'), ' ', m.fact[o.lang]);
      else say.textContent = m.lure[o.lang];
      row.append(say);
      p.append(row);
    });
    return p;
  }
  /** A slip of paper with what there is to say about a place. */
  function tell(p: Place, got: number | undefined, from: HTMLElement): void {
    book.querySelector('.is-told')?.classList.remove('is-told');
    from.classList.add('is-told');
    note.className = `book-note ${from.closest('.is-right') ? 'is-right' : 'is-left'}`;
    note.style.setProperty('--at', String(p.spot[1] / 1.39));
    const go = button('book-go', t.go);
    go.textContent = t.go;
    go.onclick = () => {
      lead(p);
      go.textContent = t.going;
      go.disabled = true;
    };
    const parts = got
      ? [words('note-name', p.name[o.lang]), Object.assign(words('note-alt', p.name[other]), { lang: other }), words('note-text', p.fact[o.lang])]
      : [words('note-text is-lure', p.lure[o.lang])];
    note.replaceChildren(...parts, go);
    void note.offsetWidth;
    note.classList.add('is-up');
  }

  /** A page that goes, or a corner that is no longer there to press, mustn't take the keys with it. */
  const holdKeys = () => {
    const a = document.activeElement;
    if (open && (!layer.contains(a) || a!.matches(':disabled'))) layer.focus();
  };
  const step = () => (wide() ? 2 : 1);
  const last = () => (wide() ? sheets.length - 2 : sheets.length - 1);
  function show(k: number): void {
    at = Math.max(0, Math.min(last(), wide() ? k - (k % 2) : k));
    book.classList.toggle('is-single', !wide());
    left.replaceChildren(sheets[at]());
    right.replaceChildren(...(wide() ? [sheets[at + 1]()] : []));
    prev.disabled = at === 0;
    next.disabled = at === last();
    note.classList.remove('is-up');
    layer.scrollTop = 0;
    holdKeys();
  }
  async function turn(dir: 1 | -1): Promise<void> {
    const to = at + dir * step();
    if (turning || to < 0 || to > last()) return;
    o.cue('page');
    if (calm() || !wide()) {
      show(to);
      if (!calm()) left.firstElementChild?.animate([{ opacity: 0, translate: `${dir * 12}% 0` }, { opacity: 1, translate: '0 0' }], { duration: 220, easing: 'ease-out' });
      return;
    }
    turning = true;
    const leaf = el('div', `book-leaf ${dir > 0 ? 'is-right' : 'is-left'}`);
    const [side, under] = dir > 0 ? [right, 1] : [left, 0];
    const lifted = side.firstElementChild!;
    const back = sheets[to + 1 - under]();
    const [a, b] = [el('div', 'leaf-face'), el('div', 'leaf-face is-back')];
    a.append(lifted);
    b.append(back);
    leaf.append(a, b);
    side.replaceChildren(sheets[to + under]());
    book.insertBefore(leaf, prev);
    note.classList.remove('is-up');
    holdKeys();
    await leaf.animate([{ transform: 'rotateY(0)' }, { transform: `rotateY(${dir * -180}deg)` }], { duration: 560, easing: 'cubic-bezier(.45,.05,.3,1)' }).finished.catch(() => {});
    leaf.remove();
    turning = false;
    if (open) show(to);
  }
  prev.onclick = () => void turn(-1);
  next.onclick = () => void turn(1);

  function toggle(on: boolean): void {
    if (open === on) return;
    open = on;
    o.hold(on);
    if (!on) {
      layer.hidden = true;
      left.replaceChildren(); // nothing of the book stays in the page while riding
      right.replaceChildren();
      return;
    }
    layer.hidden = false;
    show(at);
    layer.focus();
    o.cue('page');
    if (calm()) return;
    // It comes up from the corner and its cover falls open.
    book.animate([{ transform: 'translate(24vw,-18vh) scale(.3) rotate(8deg)', opacity: 0 }, { transform: 'none', opacity: 1 }], { duration: 420, easing: 'cubic-bezier(.2,.8,.25,1)' });
    if (!wide()) return;
    const cover = el('div', 'book-leaf is-right is-cover', `<div class="leaf-face"><div class="pass-cover">${COVER}</div></div><div class="leaf-face is-back"><div class="page"></div></div>`);
    book.insertBefore(cover, prev);
    void cover
      .animate([{ transform: 'rotateY(0)' }, { transform: 'rotateY(0)', offset: 0.25 }, { transform: 'rotateY(-180deg)' }], { duration: 900, easing: 'cubic-bezier(.4,.1,.3,1)' })
      .finished.catch(() => {})
      .then(() => cover.remove());
  }
  small.onclick = () => toggle(true);
  shut.onclick = () => toggle(false);
  layer.onpointerdown = (e) => e.target === layer && toggle(false);
  // A finger drawn across the page turns it (touch-action keeps the browser out of it).
  let from: PointerEvent | null = null;
  book.onpointerdown = (e) => void (from = e.pointerType === 'touch' ? e : null);
  book.onpointerup = (e) => {
    const dx = from && from.pointerId === e.pointerId ? e.clientX - from.clientX : 0;
    if (Math.abs(dx) > 45 && Math.abs(dx) > 1.5 * Math.abs(e.clientY - from!.clientY)) void turn(dx < 0 ? 1 : -1);
    from = null;
  };
  layer.addEventListener('keydown', (e) => {
    e.stopPropagation(); // the book has the keys, not the ride
    if (e.key === 'Escape' || e.code === 'KeyJ') toggle(false);
    else if (e.key === 'ArrowRight' || e.key === 'PageDown') void turn(1);
    else if (e.key === 'ArrowLeft' || e.key === 'PageUp') void turn(-1);
    else if (e.key === 'Tab') {
      // Tab stays in the book.
      const all = [...layer.querySelectorAll<HTMLElement>('button:not(:disabled)')];
      const k = all.indexOf(document.activeElement as HTMLElement) + (e.shiftKey ? -1 : 1);
      all[(k + all.length) % all.length]?.focus();
    } else return;
    e.preventDefault();
  });
  const resized = () => void (open && show(at));
  addEventListener('resize', resized);

  let arrived = 0; // seconds in the city, until the arrival stamp
  let was = 0;
  return {
    el: root,
    /** What opens the book; the stamps go into it. */
    button: small,
    /** The engine for social.ts, with the passport listening in. */
    engine,
    get open() {
      return open;
    },
    /** Every frame with the engine's state(); `riding` is false under the full map. */
    frame(state: ArrayLike<number>, riding: boolean): void {
      const now = performance.now();
      const dt = Math.min(0.25, (now - was) / 1000);
      was = now;
      if (!riding || open || !(state[1] > 0)) return;
      where = state;
      if (state[5] === 5) wingSeen = true;
      if (arrived >= 0 && (arrived += dt) > 4) {
        arrived = -1;
        give(ARRIVAL.id);
        if (!busy) invite(1, now); // somebody who has been here before: straight to what's near
      }
      watcher.update(state, dt);
      guide(now);
    },
    show: () => toggle(true),
    /** The stamps in the book. */
    get stamps(): ReadonlySet<string> {
      return new Set(mine.stamps.keys());
    },
    key(e: KeyboardEvent): boolean {
      if (e.code !== 'KeyJ' || e.repeat || e.ctrlKey || e.metaKey || e.altKey) return false;
      e.preventDefault();
      toggle(true);
      return true;
    },
    stop(): void {
      for (const id of timers) clearTimeout(id);
      removeEventListener('resize', resized);
      offRupees();
      link.stop();
      small.remove();
      root.remove();
    },
  };
}
