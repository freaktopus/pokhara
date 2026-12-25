import type { Context, Lang, PlaceGame } from '../types';
import { HANDS, HIGH, HOLD, LOW, ME, ROUND, RATE, STEPS, WIDE, cross, kite, newFlight, part, speed, step, write, type Flight, type Kite } from './rules';
import { createSky, type Friend } from './sky';

// Kites from the lakeside, in the open city: the kite goes where the hand points, and the faster line cuts the other.
// Whoever else flies here is in the same sky, seen from across: mirrored, their line from the right. Nobody waits for
// anybody: each has their own round, and the server lets the players' lines rub (engine/server/src/changa.rs `Skies`).

const TEXT = {
  en: {
    point: 'Your red kite follows the mouse. The arrow keys work too.',
    touch: 'Your red kite follows your finger.',
    swing: 'The lines have crossed. Swing fast, to and fro!',
    lost: 'Yours was cut. Another is going up. Keep moving when lines cross.',
    keys: 'Mouse or arrows · Esc rest',
    count: 'kites cut',
    title: ['A fine day’s wind', 'One kite cut', '{n} kites cut'],
    best: 'Your best is {n}.',
    newBest: 'Your best yet.',
    zero: 'Fly across a neighbour’s line, then swing to and fro.',
    paid: '+रु {n}',
    again: 'Fly again',
    said: 'Kite cut. {n} so far.',
    saidLost: 'Your kite was cut.',
    friend: '{name} is flying here too. Cross their line!',
    lostTo: '{name} cut yours. Another is going up.',
  },
  // Nepali strings: please have a native speaker review changes.
  ne: {
    point: 'रातो चङ्गा तपाईंको हो। माउस वा तीरले उडाउनुहोस्।',
    touch: 'रातो चङ्गा तपाईंको हो। औँलाले उडाउनुहोस्।',
    swing: 'धागो जुध्यो! छिटो-छिटो यताउता हल्लाउनुहोस्!',
    lost: 'तपाईंको चङ्गा काटियो। अर्को उड्दै छ। धागो जुध्दा नरोकिनुहोस्।',
    keys: 'माउस वा तीर · Esc आराम',
    count: 'चङ्गा काटियो',
    title: ['हावा राम्रो थियो', 'एउटा चङ्गा काट्नुभयो', '{n} वटा चङ्गा काट्नुभयो'],
    best: 'सबैभन्दा धेरै {n} वटा।',
    newBest: 'अहिलेसम्मकै धेरै!',
    zero: 'छिमेकीको धागोमाथि पुग्नुहोस्, अनि यताउता हल्लाउनुहोस्।',
    paid: '+रु {n}',
    again: 'फेरि उडाउनुहोस्',
    said: 'चङ्गा चेट! अहिलेसम्म {n}।',
    saidLost: 'तपाईंको चङ्गा काटियो।',
    friend: '{name} पनि यहीँ उडाउँदै हुनुहुन्छ। धागो जुधाउनुहोस्!',
    lostTo: '{name} ले तपाईंको काट्नुभयो। अर्को उड्दै छ।',
  },
} satisfies Record<Lang, Record<string, string | string[]>>;

const BEST = 'saptara.changa';
const STEP = 1 / RATE;
const REPORT = 6; // ticks between two words to the others of where our kite is
const DOWN = 1.2; // seconds unheard of until another player's kite is down
const HAND = 44; // how fast the arrow keys move the hand, metres a second

export async function create(c: Context): Promise<PlaceGame> {
  const t = TEXT[c.lang];
  const figure = (n: number) => n.toLocaleString(c.lang === 'ne' ? 'ne-NP-u-nu-deva' : 'en');
  const calm = matchMedia('(prefers-reduced-motion: reduce)').matches;
  c.audio.load(['swish', 'madal-dhin', 'madal-taang', 'coin']);
  const flutter = c.audio.loop('kite'), reel = c.audio.loop('reel'), wind = c.audio.loop('wind');
  const sky = createSky(c.root, c.city.at, c.city.facing, c.city.night, calm);
  const box = document.createElement('div');
  box.className = 'ch';
  box.innerHTML = `<div class="ch-time"><i></i></div><p class="ch-count"><b></b><span></span></p><p class="ch-tip" role="status"></p><div class="ch-shouts" aria-hidden="true"></div><p class="sr-only" aria-live="polite"></p>`;
  c.root.append(box);
  const $ = (q: string) => box.querySelector<HTMLElement>(q)!;
  const left = $('.ch-time i'), count = $('.ch-count b'), tip = $('.ch-tip'), shouts = $('.ch-shouts'), live = $('[aria-live]');
  $('.ch-count span').textContent = t.count;
  c.keys(t.keys);

  let f!: Flight, log: string[] = [], lost: number[] = [], won = 0, worn = 0, over = true, owed = 0, gone = false, cheers = 0;
  const friends: Friend[] = []; // the other players' kites
  let hx = 0, hy = 0; // the hand's step
  const hand = { x: 2, y: 13 };
  const before = new Float64Array(10);
  const held = new Set<string>();
  const say = (text: string) => {
    if (tip.textContent !== text) tip.textContent = text;
  };
  const remember = () => {
    [f.me, ...f.them].forEach((k, i) => before.set([k.x, k.y], i * 2));
  };

  async function start(): Promise<void> {
    const seed = await c.round();
    if (gone) return;
    f = newFlight(seed);
    [log, lost, won, worn, owed, hand.x, hand.y] = [[], [], 0, 0, 0, f.me.x, f.me.y];
    remember();
    count.textContent = figure(0);
    say(matchMedia('(pointer: coarse)').matches ? t.touch : t.point);
    over = false;
  }
  function cut(who: number): void {
    const k = who === ME ? f.me : f.them[who];
    sky.part(who, k);
    parted(k, who === ME ? t.lost : '');
  }
  /** A line parted: one that we cut, or ours, and then what to say of it. */
  function parted(k: Kite, lostBy: string): void {
    c.audio.play('swish', 0.55, lostBy ? 0.7 : 1.1, k.x / WIDE);
    if (lostBy) {
      say(lostBy);
      live.textContent = t.saidLost;
      return;
    }
    const n = f.cuts + won;
    count.textContent = figure(n);
    count.animate?.({ scale: calm ? [1, 1] : [1.5, 1] }, { duration: 320, easing: 'cubic-bezier(0.2, 0.9, 0.3, 1)' });
    say('');
    live.textContent = t.said.replace('{n}', figure(n));
    // What everyone on the roofs shouts when a line parts.
    const shout = document.createElement('b'), [x, y] = sky.place(k.x, k.y);
    shout.textContent = 'चङ्गा चेट!';
    shout.lang = 'ne';
    shout.style.left = `${Math.max(90, Math.min(c.root.clientWidth - 90, x))}px`;
    shout.style.top = `${Math.max(70, y)}px`;
    shouts.append(shout);
    setTimeout(() => shout.remove(), 1500);
    c.audio.play('madal-dhin', 0.8);
    setTimeout(() => !gone && c.audio.play('madal-taang', 0.7), 170);
    c.folk(n % 3 ? 4 : 3);
    cheers = 2.2;
    c.emit({ kind: 'speak', who: 'kids', tag: 'chet' });
  }
  const deaf = c.sky.on(
    (k) => {
      let friend = friends.find((q) => q.id === k.id);
      if (!friend) {
        friends.push((friend = { ...kite(-HANDS[0], HANDS[1]), id: k.id, name: k.name, seen: 0, lean: 0, x: -k.x, y: k.y }));
        if (!over) say(t.friend.replace('{name}', k.name));
      }
      [friend.gx, friend.gy, friend.wear, friend.seen] = [-k.x, k.y, k.wear, performance.now() / 1000];
      worn = k.mine;
    },
    (id, by) => {
      const i = friends.findIndex((q) => q.id === id), me = c.me?.id;
      if (i >= 0) {
        const [k] = friends.splice(i, 1);
        sky.part(k, k);
        if (by === me && !over) won++, parted(k, '');
      } else if (id === me && !over && part(f)) {
        lost.push(f.tick);
        worn = 0;
        sky.part(ME, f.me);
        parted(f.me, t.lostTo.replace('{name}', friends.find((q) => q.id === by)?.name ?? ''));
      }
    },
  );
  function finish(): void {
    over = true;
    const n = f.cuts + won;
    let best = 0;
    try {
      best = Number(localStorage.getItem(BEST)) || 0;
      if (n > best) localStorage.setItem(BEST, String(n));
    } catch {
      // storage full or blocked: no best kept
    }
    const lines = [n > best ? t.newBest : n ? t.best.replace('{n}', figure(Math.max(best, n))) : t.zero];
    const title = t.title[Math.min(n, 2)].replace('{n}', figure(n));
    const show = () => c.results({ title, lines, again: { label: t.again, run: () => void start() } });
    say('');
    show();
    flutter.set(0);
    reel.set(0);
    c.emit({ kind: 'finished', game: 'changa', outcome: n ? 'won' : 'even', against: null, level: 1, count: n });
    const flight = f;
    c.finish(log.join(''), lost, (rupees) => {
      if (gone || !over || f !== flight) return;
      lines.push(t.paid.replace('{n}', figure(rupees)));
      c.audio.play('coin', 0.6);
      show();
    });
  }

  const point = (e: PointerEvent) => {
    const r = sky.canvas.getBoundingClientRect();
    // A finger would hide the kite: it flies above the tip.
    sky.at(e.clientX - r.left, e.clientY - r.top - (e.pointerType === 'mouse' ? 0 : 56), hand);
  };
  sky.canvas.addEventListener('pointerdown', (e) => {
    if (e.pointerType !== 'mouse') sky.canvas.setPointerCapture(e.pointerId);
    point(e);
  });
  sky.canvas.addEventListener('pointermove', point);
  await start();
  (window as { __changa?: unknown }).__changa = { flight: () => f, friends, won: () => won, lost: () => lost, hand, place: sky.place, over: () => over };

  return {
    frame(dt, now) {
      if (!over && dt > 0) {
        const across = Number(held.has('ArrowRight') || held.has('KeyD')) - Number(held.has('ArrowLeft') || held.has('KeyA'));
        const up = Number(held.has('ArrowUp') || held.has('KeyW')) - Number(held.has('ArrowDown') || held.has('KeyS'));
        hand.x = Math.max(-WIDE, Math.min(WIDE, hand.x + across * HAND * dt));
        hand.y = Math.max(LOW, Math.min(HIGH, hand.y + up * HAND * dt));
        for (owed += dt; owed >= STEP && f.tick < ROUND; owed -= STEP) {
          if (f.tick % HOLD === 0) {
            hx = Math.round(((hand.x + WIDE) / (2 * WIDE)) * (STEPS - 1));
            hy = Math.round(((hand.y - LOW) / (HIGH - LOW)) * (STEPS - 1));
            log.push(write(hx, hy));
          }
          before[0] = f.me.x;
          before[1] = f.me.y;
          for (let i = 0; i < 4; i++) {
            before[i * 2 + 2] = f.them[i].x;
            before[i * 2 + 3] = f.them[i].y;
          }
          step(f, hx, hy, cut);
          if (f.tick % REPORT === 0 && !f.me.out) c.sky.kite(f.me.x, f.me.y);
        }
        const v = f.me.out ? 0 : speed(f.me), rubs = f.them.some((k) => k.rubs) || friends.some((k) => k.rubs);
        if (rubs && f.cuts + won === 0) say(t.swing);
        flutter.set(f.me.out ? 0 : 0.25 + Math.min(v / 24, 1) * 0.6, 0.85 + Math.min(v / 40, 0.5));
        reel.set(rubs ? 0.55 : Math.min(Math.abs(f.me.vy) / 40, 0.3), rubs ? 1.5 + Math.max(f.me.wear, worn) * 0.5 : 0.9);
        left.style.transform = `scaleX(${(1 - f.tick / ROUND).toFixed(4)})`;
        if (f.tick >= ROUND) finish();
      }
      for (let i = friends.length - 1; i >= 0; i--) {
        const k = friends[i];
        if (now - k.seen > DOWN) {
          friends.splice(i, 1);
          worn = 0;
          continue;
        }
        const x = k.x, near = 1 - Math.exp(-12 * dt);
        k.x += (k.gx - k.x) * near;
        k.y += (k.gy - k.y) * near;
        if (dt > 0) k.vx = (k.x - x) / dt;
        k.rubs = !over && f.me.out === 0 && cross(f.me, k);
      }
      wind.set(0.3);
      if (cheers > 0 && (cheers -= dt) <= 0) c.folk(0);
      sky.draw(f, before, over ? 1 : Math.min(1, owed / STEP), dt, now, friends, worn);
      c.city.look(sky.view);
    },
    key(e, down) {
      if (!/^(Arrow(Left|Right|Up|Down)|Key[WASD])$/.test(e.code)) return false;
      if (down) held.add(e.code);
      else held.delete(e.code);
      return true;
    },
    pause: (on) => {
      if (on) held.clear();
    },
    dispose() {
      gone = true;
      deaf();
      c.city.look(new Float32Array(0));
      sky.dispose();
    },
  };
}
