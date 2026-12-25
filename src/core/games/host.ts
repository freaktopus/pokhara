import './games.css';
import data from '../../../content/games.json';
import type { Net } from '../net';
import { readSky, type SkyEngine, type SkyNow } from '../sky';
import type { SocialEngine } from '../social';
import { createGameAudio, type GameAudio } from './sound';
import { sit, type Room, type RoomInfo } from './rooms';
import { emitGameEvent, type Context, type GameId, type Lang, type PlaceGame, type Results } from './types';

// The games you find in places (docs/specs/place-games.md): who waits there, the invitation when you walk up, and the
// layer a game plays in while the city rests behind it, out of focus. Each game is its own download, fetched as the
// player comes near.

const TEXT = {
  en: {
    key: 'E',
    leave: 'Leave',
    resume: 'Play on',
    paused: 'Taking a rest',
    loading: 'Sitting down…',
    failed: 'That didn’t load. Check the connection and try again.',
    waiting: '{name} is waiting to play',
    watch: 'Watch {names}',
    invited: '{name} asks you to play: {game}',
    join: 'Join',
    later: 'Not now',
    gone: 'That game has ended.',
    and: ' and ',
  },
  // Nepali strings: please have a native speaker review changes.
  ne: {
    key: 'E',
    leave: 'निस्कनुहोस्',
    resume: 'खेल्दै जानुहोस्',
    paused: 'एकछिन आराम',
    loading: 'बस्दै…',
    failed: 'खुलेन। इन्टरनेट हेरेर फेरि प्रयास गर्नुहोस्।',
    waiting: '{name} खेल्ने साथी पर्खँदै हुनुहुन्छ',
    watch: '{names} को खेल हेर्नुहोस्',
    invited: '{name} खेल्न बोलाउँदै हुनुहुन्छ: {game}',
    join: 'जाऔँ',
    later: 'अहिले होइन',
    gone: 'त्यो खेल सकियो।',
    and: ' र ',
  },
} satisfies Record<Lang, Record<string, string>>;

const fill = (s: string, vars: Record<string, string>) => s.replace(/\{(\w+)\}/g, (_, k: string) => vars[k] ?? '');
const FOLK = 9_000_000; // ids for the people who wait at the places: far above any player's
const YOUNG = 1000; // added for children (figure.rs `Wardrobe`)
const LOAD: Record<GameId, () => Promise<{ create(c: Context): Promise<PlaceGame> }>> = {
  baghchal: () => import('./baghchal/game'),
  changa: () => import('./changa/game'),
};

/** What the games ask of the engine. */
export type GamesEngine = SocialEngine & Pick<SkyEngine, 'sky_state'> & {
  /** Holds the camera at [x, y, z] looking at [x, y, z]; anything else gives it back (landmarks.rs). */
  look(view: Float32Array): void;
  respawn(x: number, z: number, heading: number, vehicle: number): void;
};
const radians = (bearing: number) => (bearing * Math.PI) / 180;

interface Playing {
  game: PlaceGame | null;
  layer: HTMLElement;
  audio: GameAudio;
  room: Room | null;
  id: GameId;
  paused: boolean;
  last: number;
  close(): void;
}

export interface Games {
  /** The layer over the city: the invitation and the game being played. */
  el: HTMLElement;
  /** The engine with the places' people standing among the other players. */
  engine: SocialEngine;
  /** Once a frame with the engine's `state()`. */
  update(state: ArrayLike<number>): void;
  /** The city's keys come here first; true when used (always, during a game). */
  key(e: KeyboardEvent): boolean;
  readonly playing: boolean;
  /** Somebody here asks the player to play: the way in is on screen. */
  readonly asking: boolean;
  stop(): void;
}

export function createGames(m: GamesEngine, city: string, lang: Lang, groundAt: (at: [number, number]) => [number, number], net: Net, rest: (on: boolean) => void): Games {
  const t = TEXT[lang];
  const places = (city === data.city ? data.places : []).map((p) => ({ ...p, id: p.id as GameId, ground: groundAt(p.at as [number, number]) }));
  const el = document.createElement('div');
  el.className = 'pg';
  el.innerHTML = `
    <div class="pg-ask" hidden><button type="button" class="pg-go gloss"><kbd></kbd><span></span></button><div class="pg-more"></div></div>
    <div class="pg-call" role="status"></div>
    <p class="sr-only" aria-live="polite"></p>`;
  const ask = el.querySelector<HTMLElement>('.pg-ask')!, go = el.querySelector<HTMLButtonElement>('.pg-go')!, more = el.querySelector<HTMLElement>('.pg-more')!, call = el.querySelector<HTMLElement>('.pg-call')!, live = el.querySelector('[aria-live]')!;
  go.querySelector('kbd')!.textContent = t.key;

  // The people at the places stand in the engine as other players do; their names float over them as tags.
  const folk = places.flatMap((p) => p.people.map((who) => ({ place: p, who, at: [p.ground[0] + who.offset[0], p.ground[1] + who.offset[1]], heading: -radians(who.facing), emote: 0 })));
  const ids = folk.map((f, i) => FOLK + i + ('young' in f.who ? YOUNG : 0));
  let others = new Float32Array(0);
  const send = () => {
    const all = new Float32Array(others.length + folk.length * 8);
    folk.forEach((f, i) => all.set([ids[i], f.at[0], 0, f.at[1], f.heading, 3, 0, f.emote], i * 8));
    all.set(others, folk.length * 8);
    // Players who fly from the very same spot stand side by side.
    let beside = 0;
    for (const p of places)
      for (let k = folk.length * 8; 'open' in p && k < all.length; k += 8) {
        if (all[k + 5] !== 3 || Math.hypot(all[k + 1] - p.ground[0], all[k + 3] - p.ground[1]) > 0.7) continue;
        beside += 1.5;
        all[k + 1] += Math.cos(radians(p.facing)) * beside;
        all[k + 3] += Math.sin(radians(p.facing)) * beside;
      }
    m.set_others(all);
  };
  const mine = {
    set_others(records: Float32Array) {
      others = records.slice();
      send();
    },
    // Their tags are drawn here; the shared world's layer only sees players.
    others_on_screen() {
      const all = m.others_on_screen();
      const players: number[] = [];
      for (const tag of tags) tag.seen = false;
      for (let k = 0; k + 3 < all.length; k += 4) {
        const i = (all[k] - FOLK) % YOUNG;
        if (all[k] < FOLK) players.push(all[k], all[k + 1], all[k + 2], all[k + 3]);
        else if (tags[i] && all[k + 3] > 0) {
          tags[i].seen = true;
          tags[i].el.style.transform = `translate(${all[k + 1].toFixed(1)}px, ${all[k + 2].toFixed(1)}px)`;
        }
      }
      for (const tag of tags) if (tag.el.hidden === tag.seen) tag.el.hidden = !tag.seen;
      return new Float32Array(players);
    },
  };
  // Everything else is the engine's own. (Its module can't be spread or assigned to, only stood behind.)
  const engine = Object.create(m, Object.getOwnPropertyDescriptors(mine)) as SocialEngine;
  const tags = folk.map((f) => {
    const tag = document.createElement('p');
    tag.className = 'pg-folk';
    tag.hidden = true;
    tag.setAttribute('aria-hidden', 'true');
    tag.innerHTML = '<b></b><span></span>';
    tag.firstElementChild!.textContent = f.who.name[lang];
    tag.lastElementChild!.textContent = f.place.name[lang];
    el.prepend(tag);
    return { el: tag, seen: false };
  });

  let here: (typeof places)[number] | null = null; // the place the player stands at
  let rooms: RoomInfo[] = [];
  let play: Playing | null = null;
  let gone = false;
  let where: ArrayLike<number> = [0, 0, 0, 0, 0, 3]; // the engine's state() this frame

  function invite(): void {
    ask.hidden = !here || !!play;
    if (!here || play) return;
    go.querySelector('span')!.textContent = here.ask[lang];
    more.replaceChildren(
      ...rooms
        .filter((r) => r.game === here!.id && r.names.length)
        .slice(0, 3)
        .map((r) => {
          const b = document.createElement('button');
          b.type = 'button';
          b.className = 'pg-link';
          b.textContent = r.open ? fill(t.waiting, { name: r.names[0] }) : fill(t.watch, { names: r.names.slice(0, 2).join(t.and) });
          b.onclick = () => void enter(r.game, r.room, !r.open);
          return b;
        }),
    );
  }
  const off = [
    net.on('rooms', (msg) => {
      rooms = msg.list.filter((r) => r && typeof r.room === 'number' && Array.isArray(r.names));
      invite();
    }),
    net.on('joined', () => net.send({ t: 'rooms' })),
    net.on('invited', (msg) => {
      const place = places.find((p) => p.id === msg.game);
      if (!place || play) return;
      const box = document.createElement('div');
      box.className = 'pg-invited gloss';
      box.innerHTML = '<p></p><button type="button" class="pg-button gloss is-main"></button><button type="button" class="pg-link"></button>';
      box.querySelector('p')!.textContent = fill(t.invited, { name: msg.name, game: place.name[lang] });
      const [yes, no] = box.querySelectorAll('button');
      yes.textContent = t.join;
      no.textContent = t.later;
      yes.onclick = () => (box.remove(), void enter(msg.game, msg.room));
      no.onclick = () => box.remove();
      call.replaceChildren(box);
      setTimeout(() => box.remove(), 20_000);
    }),
  ];

  /** The people of a place do an emote; null: everyone rests. */
  function emote(at: typeof here, n = 0): void {
    for (const f of folk) f.emote = f.place === at ? n : 0;
    send();
  }
  /** The ground's height at a spot, once the engine has put the player on it (a second at the most). */
  async function landed([x, z]: [number, number]): Promise<number> {
    for (let i = 0; i < 60 && Math.hypot(where[0] - x, where[2] - z) > 1.5; i++) await new Promise(requestAnimationFrame);
    return where[1];
  }

  /** Opens a game over the city. With `room`, sits down there (or watches). */
  async function enter(id: GameId, room?: number, watch = false): Promise<void> {
    if (play) return;
    const place = places.find((p) => p.id === id)!;
    const open = 'open' in place; // played in the city itself, which goes on around it
    const back = where; // where the player came from
    const layer = document.createElement('section');
    layer.className = 'pg-game';
    layer.dataset.game = id;
    layer.lang = lang;
    layer.tabIndex = -1;
    layer.setAttribute('role', 'application'); // the arrows go to the game, screen reader or not
    layer.setAttribute('aria-label', place.name[lang]);
    layer.innerHTML = `
      <p class="pg-wait">${t.loading}</p>
      <button type="button" class="pg-leave gloss"></button>
      <p class="pg-keys"></p>
      <div class="pg-sheet gloss" role="dialog" aria-modal="true" hidden><h2></h2><div class="pg-lines"></div><div class="pg-actions"><button type="button" class="pg-button gloss is-main"></button><button type="button" class="pg-link"></button></div></div>`;
    const sheet = layer.querySelector<HTMLElement>('.pg-sheet')!, [yes, no] = sheet.querySelectorAll('button');
    const leave = layer.querySelector<HTMLButtonElement>('.pg-leave')!;
    leave.textContent = t.leave;
    no.textContent = t.leave;
    const audio = createGameAudio();
    const close = () => {
      if (play !== me) return;
      play = null;
      me.game?.dispose();
      me.room?.leave();
      audio.dispose();
      layer.remove();
      el.parentElement?.classList.remove('is-playing', 'is-open');
      removeEventListener('blur', onBlur);
      emote(null);
      if (!open) rest(false);
      else {
        if (back[5] !== 3) m.respawn(back[0], back[2], back[4], back[5]); // on the machine they came on
        document.querySelector<HTMLElement>('#saptara-game')?.focus();
      }
      emitGameEvent({ kind: 'left', game: id });
      invite();
    };
    const me: Playing = (play = { game: null, layer, audio, room: null, id, paused: false, last: performance.now(), close });
    leave.onclick = no.onclick = close;
    let result: Results | null = null;
    const showSheet = (title: string, lines: string[], label: string, act: () => void) => {
      sheet.querySelector('h2')!.textContent = title;
      sheet.querySelector('.pg-lines')!.replaceChildren(...lines.map((l) => Object.assign(document.createElement('p'), { textContent: l })));
      yes.textContent = label;
      yes.onclick = act;
      sheet.hidden = false;
      yes.focus({ preventScroll: true });
      live.textContent = [title, ...lines].join('. ');
    };
    const hideSheet = () => {
      sheet.hidden = true;
      layer.focus({ preventScroll: true });
    };
    // A round alone waits for the player; one with others goes on without them.
    const pause = (on: boolean) => {
      if (!me.game || result || me.paused === on) return;
      me.paused = on;
      if (!me.room) me.game.pause(on);
      if (!me.room) audio.pause(on);
      if (on) showSheet(t.paused, [], t.resume, () => pause(false));
      else hideSheet();
    };
    const onBlur = () => !me.room && pause(true);
    addEventListener('blur', onBlur);
    layer.addEventListener('keydown', (e) => {
      e.stopPropagation();
      if (e.ctrlKey || e.metaKey || e.altKey) return;
      if (e.code === 'Escape') {
        e.preventDefault();
        if (result || !me.game) close();
        else pause(!me.paused);
      } else if (sheet.hidden && !(e.target instanceof HTMLButtonElement && (e.code === 'Enter' || e.code === 'Space')) && me.game?.key(e, true)) e.preventDefault();
    });
    // A click beside the game, on the city, would leave the keys with nobody.
    layer.addEventListener('focusout', (e) => {
      if (play === me && !e.relatedTarget && document.hasFocus()) queueMicrotask(() => play === me && layer.focus({ preventScroll: true }));
    });
    layer.addEventListener('keyup', (e) => {
      e.stopPropagation();
      me.game?.key(e, false);
    });
    el.append(layer);
    el.parentElement?.classList.add(open ? 'is-open' : 'is-playing');
    invite();
    if (open) m.respawn(place.ground[0], place.ground[1], -radians(place.facing), 3);
    else rest(true);
    layer.focus({ preventScroll: true });
    const fail = (why: string) => {
      layer.querySelector('.pg-wait')!.textContent = why;
      setTimeout(close, 2600);
    };
    if (room !== undefined) {
      me.room = await sit(net, id, room, watch);
      if (play !== me) return void me.room?.leave();
      if (!me.room) return fail(t.gone);
    }
    let shared = false; // this round flies in the world's sky (an older server has none)
    const context: Context = {
      root: layer,
      lang,
      audio,
      get room() {
        return me.room;
      },
      get me() {
        return net.world && net.me ? net.me : null;
      },
      emit: emitGameEvent,
      results(r) {
        result = r;
        if (r) showSheet(r.title, r.lines, r.again.label, () => (hideSheet(), (result = null), r.again.run()));
        else hideSheet();
      },
      keys: (text) => (layer.querySelector('.pg-keys')!.textContent = text),
      // A shared round starts the game afresh in a room: an open one if someone waits there, else a new one.
      together() {
        const open = rooms.find((r) => r.game === id && r.open);
        close();
        void enter(id, open?.room ?? 0);
      },
      others: () => (net.world ? net.players.size : 0),
      city: {
        // The spot itself: the engine takes a frame to put the player on it.
        at: [place.ground[0], open ? await landed(place.ground) : 0, place.ground[1]],
        facing: radians(place.facing),
        night: readSky(m.sky_state(), {} as SkyNow).night,
        look: (view) => m.look(view),
      },
      folk: (n) => emote(place, n),
      round: () =>
        new Promise((done) => {
          const own = () => (off(), done((Math.random() * 2 ** 32) >>> 0));
          const off = net.on('fly', (msg) => (clearTimeout(late), off(), (shared = !!msg.sky), done(msg.seed)));
          const late = setTimeout(own, net.world ? 1500 : 0); // offline, or a server from before kites: just for fun
          if (net.world) net.send({ t: 'fly' });
        }),
      finish(log, lost, paid) {
        shared = false;
        const off = net.on('rupees', (msg) => {
          if (msg.why !== id) return;
          off();
          if (msg.delta > 0) paid(msg.delta);
        });
        setTimeout(off, 5000);
        if (net.world) net.send({ t: 'flown', log, lost });
      },
      sky: {
        kite: (x, y) => shared && net.send({ t: 'kite', x: Math.round(x * 100) / 100, y: Math.round(y * 100) / 100 }),
        on(kite, cut) {
          const off = [net.on('kite', (k) => kite({ ...k, name: net.players.get(k.id) ?? '' })), net.on('cut', (k) => cut(k.id, k.by))];
          return () => off.forEach((f) => f());
        },
      },
    };
    if (play !== me) return;
    try {
      const game = await (await LOAD[id]()).create(context);
      if (play !== me) return game.dispose();
      me.game = game;
      me.last = performance.now();
      layer.classList.add('is-on');
      emitGameEvent({ kind: 'entered', game: id });
    } catch (err) {
      console.error(err);
      if (play === me) fail(t.failed);
    }
  }
  go.onclick = () => here && void enter(here.id);
  if (folk.length) send();
  if (net.world) net.send({ t: 'rooms' });

  return {
    el,
    engine,
    get playing() {
      return !!play;
    },
    get asking() {
      return !ask.hidden;
    },
    update(state) {
      where = state;
      if (play) {
        const now = performance.now(), dt = Math.min(0.05, (now - play.last) / 1000);
        play.last = now;
        play.game?.frame(play.paused && !play.room ? 0 : dt, now / 1000);
        return;
      }
      // Walk up (or roll up slowly) to be asked.
      const slow = Math.abs(state[3]) < 5 && state[5] !== 2;
      let at: typeof here = null;
      for (const p of places) if (slow && Math.hypot(state[0] - p.ground[0], state[2] - p.ground[1]) < p.near + (here === p ? 1.5 : 0)) at = p;
      if (at === here) return;
      here = at;
      if (at) void LOAD[at.id]().catch(() => {}); // on its way while they read
      emote(at, 2); // a namaste
      invite();
      if (at) live.textContent = `${at.ask[lang]}: ${t.key}`;
    },
    key(e) {
      if (play) return true;
      if (e.code !== 'KeyE' || !here || e.repeat || e.ctrlKey || e.metaKey || e.altKey) return false;
      e.preventDefault();
      void enter(here.id);
      return true;
    },
    stop() {
      if (gone) return;
      gone = true;
      play?.close();
      for (const f of off) f();
      others = new Float32Array(0);
      m.set_others(others);
      el.remove();
    },
  };
}
