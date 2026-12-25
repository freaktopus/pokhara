// The Pokhara Passport: a book that fills up by being somewhere. This file knows the places and moments
// (content/passport.json), notices them from the engine's state() and events, keeps the player's stamps in
// localStorage and, when signed in, on the server (docs/specs/shared-world.md S12). book.ts draws it all.
// It never counts days, never warns, never asks: a stamp is a surprise for whoever turned up.

import data from '../../content/passport.json';
import { project } from '../ui/landing/projection';
import type { Net } from './net';
import type { SocialEngine } from './social';

export type Lang = 'en' | 'ne';
type At = [number, number];
type Text = Readonly<Record<Lang, string>>;

export interface Entry {
  id: string;
  name: Text;
  lure: Text;
  fact: Text;
  /** Only in this vehicle (3 on foot, 4 boat …). */
  vehicle?: number;
}
export interface Place extends Entry {
  page: string;
  at: At;
  radius: number;
  /** A temple, stupa or monastery: its stamp comes down softly. */
  sacred?: boolean;
  /** Only once stopped. */
  slow?: boolean;
  /** Where the stamp goes on its page: x, y (100 × 139) and tilt. */
  spot: [number, number, number];
}
export interface Moment extends Entry {
  near?: string[];
  within?: number;
  above?: number;
}

export const ARRIVAL = data.arrival as Omit<Entry, 'lure'>;
export const PAGES = data.pages as readonly { id: string; name: Text }[];
export const PLACES = data.places as unknown as readonly Place[];
export const MOMENTS = data.moments as unknown as readonly Moment[];
export const GROUND = data.ground as At;
const KNOWN = new Map<string, Entry | typeof ARRIVAL>([ARRIVAL, ...PLACES, ...MOMENTS].map((e) => [e.id, e]));
export const entry = (id: string) => KNOWN.get(id);

/** Stamps by id, with when each was given (unix seconds). */
export type Stamps = Map<string, number>;

// --- What the player has. One passport per browser, or per player once somebody has signed in on it. ---

export const PASSPORT_KEY = 'saptara.passport';
type Store = Pick<Storage, 'getItem' | 'setItem'>;

export interface Saved {
  /** Whose it is; undefined until someone signs in, who then takes it over. */
  owner?: string;
  stamps: Stamps;
  /** The best ring flight: rings, seconds. */
  best?: [number, number];
}

function read(store: Store | null, key: string): Saved {
  try {
    const raw = JSON.parse(store?.getItem(key) ?? '{}') as { owner?: unknown; stamps?: unknown; best?: unknown };
    const stamps: Stamps = new Map();
    if (raw.stamps && typeof raw.stamps === 'object')
      for (const [id, at] of Object.entries(raw.stamps)) if (KNOWN.has(id) && typeof at === 'number' && at > 0) stamps.set(id, at);
    const b = raw.best;
    return {
      ...(typeof raw.owner === 'string' ? { owner: raw.owner } : {}),
      stamps,
      ...(Array.isArray(b) && b.length === 2 && b.every(Number.isFinite) ? { best: b as [number, number] } : {}),
    };
  } catch {
    return { stamps: new Map() }; // blocked storage or a broken record: an empty book, not a broken game
  }
}

function write(store: Store | null, key: string, s: Saved): void {
  try {
    store?.setItem(key, JSON.stringify({ ...s, stamps: Object.fromEntries(s.stamps) }));
  } catch {
    // full or blocked: it lasts this visit
  }
}

export const better = (a: [number, number] | undefined, b: [number, number] | undefined) =>
  !a ? b : !b ? a : b[0] > a[0] || (b[0] === a[0] && b[1] < a[1]) ? b : a;

/** Every stamp from both, with the earlier date. */
const both = (a: Saved, b: Saved): Saved => {
  const stamps: Stamps = new Map(a.stamps);
  for (const [id, at] of b.stamps) stamps.set(id, Math.min(at, stamps.get(id) ?? Infinity));
  const owner = a.owner ?? b.owner, best = better(a.best, b.best);
  return { ...(owner ? { owner } : {}), stamps, ...(best ? { best } : {}) };
};

export function createPassport(store: Store | null) {
  let mine = read(store, PASSPORT_KEY);
  /** What is stored may be newer than ours (the game open in two tabs) or somebody else's: neither is written over. */
  const save = () => {
    const there = read(store, PASSPORT_KEY);
    if (mine.owner && there.owner && there.owner !== mine.owner) {
      const aside = `${PASSPORT_KEY}.${there.owner}`;
      write(store, aside, both(there, read(store, aside)));
    } else mine = both(mine, there);
    write(store, PASSPORT_KEY, mine);
  };
  return {
    get stamps(): ReadonlyMap<string, number> {
      return mine.stamps;
    },
    get best() {
      return mine.best;
    },
    /** True when it's new. */
    give(id: string, at: number): boolean {
      if (mine.stamps.has(id) || !KNOWN.has(id)) return false;
      mine.stamps.set(id, at);
      save();
      return true;
    },
    flew(rings: number, seconds: number): void {
      mine.best = better(mine.best, rings > 0 ? [rings, seconds] : undefined);
      save();
    },
    /**
     * `name` signed in on this browser. A passport nobody owns becomes theirs; somebody else's is put aside under
     * its owner's name (a brother and sister at one computer), and theirs is taken out again.
     */
    signedIn(name: string): void {
      if (mine.owner && mine.owner !== name) {
        save();
        mine = read(store, `${PASSPORT_KEY}.${name}`);
      }
      mine.owner = name;
      save();
    },
    /** Adds the server's stamps, keeping every one from both sides and the earlier date. */
    merge(rows: readonly unknown[], best?: unknown): void {
      for (const r of rows) {
        if (!Array.isArray(r) || !KNOWN.has(r[0]) || typeof r[1] !== 'number') continue;
        mine.stamps.set(r[0], Math.min(r[1], mine.stamps.get(r[0]) ?? Infinity));
      }
      if (Array.isArray(best) && best.length === 2 && best.every(Number.isFinite)) mine.best = better(mine.best, best as [number, number]);
      save();
    },
  };
}

// --- Where things are, in the ground's metres (x east, z south). ---

const [GX, GZ] = project(...GROUND);
export function toGround([lon, lat]: At): At {
  const [x, z] = project(lon, lat);
  return [(x - GX) * 1000, (z - GZ) * 1000];
}
const SPOTS = PLACES.map((p) => toGround(p.at));
const indexOf = (id: string) => PLACES.findIndex((p) => p.id === id);
const spot = (id: string) => SPOTS[indexOf(id)];

/** A place's distance from `x`, `z` in metres, and which way it is (rad clockwise from north). */
export const distance = (id: string, x: number, z: number) => Math.hypot(spot(id)[0] - x, spot(id)[1] - z);
export const bearing = (id: string, x: number, z: number) => Math.atan2(spot(id)[0] - x, z - spot(id)[1]);
export const groundOf = (id: string) => spot(id);

/** The nearest places without a stamp, at most `n`, each from another page of the book while there is a choice. */
export function invitations(got: ReadonlyMap<string, number>, x: number, z: number, n: number): Place[] {
  const open = PLACES.filter((p) => !got.has(p.id) && p.vehicle === undefined).sort((a, b) => distance(a.id, x, z) - distance(b.id, x, z));
  const picked: Place[] = [];
  for (const other of [true, false])
    for (const p of open) if (picked.length < n && !picked.includes(p) && !(other && picked.some((q) => q.page === p.page))) picked.push(p);
  return picked.sort((a, b) => distance(a.id, x, z) - distance(b.id, x, z));
}

// --- Noticing. Called every frame with the engine's state(), so nothing in here allocates while nothing happens. ---

const FOOT = 3;
const PLANE = 2;
const BOAT = 4;
const WING = 5;
const TAU = 2 * Math.PI;
const JUMPED_M = 60; // further than this in one frame is a respawn, not travel
const MOVE_M = 18; // after one, a stamp needs a few metres of the player's own
const STAY_S = 0.8; // how long in a place before it counts
const SOFT = 1; // m/s down at the wheels
const HOP_M = 0.3;

export interface World {
  /** Boat stands, x, z pairs. */
  stands: ArrayLike<number>;
  /** Metres above the sea at x, z. */
  height(x: number, z: number): number;
  onLake(x: number, z: number): boolean;
}

export type Flight = 0 | 1 | 2 | 3; // choose_flight's kinds: none yet, own plane, passenger, ring flight

/** Watches the player; `give` is called with each stamp's id as it is earned (again and again is fine). */
export function createWatcher(world: World, give: (id: string) => void) {
  const island = spot('tal-barahi');
  const pagoda = spot('peace-pagoda');
  const summit = toGround([83.949, 28.4955]); // Machhapuchhre
  const stone = indexOf('chipledhunga');
  const shore = indexOf('far-shore');
  let px = NaN, pz = 0, py = 0, pv = -1;
  let ox = NaN, oz = 0; // where the player was last put down
  let here = -1, stay = 0;
  // boat trip
  let ghats = 0, east = false, west = false, still = 0;
  // rounds: how far round, and the last angle
  let turned = 0, angle = NaN;
  // plane
  let total = 0; // rings in the flight under way
  let air = false, sink = 0, hit = 0, passenger = false, low = 0;
  // climb, quiet, hops
  let base = false, quiet = 0, floor = NaN, up = false, hops = 0, hopAt = 0;
  // greetings
  let waved = -1e9, answered = -1e9, now = 0, emote = 0;

  const reset = () => {
    ghats = 0;
    here = -1;
    east = west = air = up = false;
    still = stay = turned = quiet = hops = low = 0;
    angle = floor = NaN;
  };
  /** Once round `at` clockwise between `near` and `far` metres, without leaving. */
  const round = (at: At, near: number, far: number, x: number, z: number): boolean => {
    const dx = x - at[0], dz = z - at[1], d = Math.hypot(dx, dz);
    if (d > far || d < near) {
      turned = 0;
      angle = NaN;
      return false;
    }
    const a = Math.atan2(dz, dx); // grows clockwise on a north-up map: z points south
    if (!Number.isNaN(angle)) turned += a - angle - TAU * Math.round((a - angle) / TAU);
    angle = a;
    if (turned < 0) turned = 0; // backwards doesn't count, and doesn't count against you either
    return turned > TAU * 0.97;
  };

  return {
    /** `s`: x, y, z, speed (m/s), heading (rad, 0 north, growing to the left), vehicle. `dt` seconds. */
    update(s: ArrayLike<number>, dt: number): void {
      const x = s[0], y = s[1], z = s[2], speed = Math.abs(s[3]), v = s[5];
      if (!(y > 0) || !(dt > 0)) return; // the city isn't in yet
      dt = Math.min(dt, 0.25);
      now += dt;
      if (Number.isNaN(px) || Math.hypot(x - px, z - pz) > JUMPED_M) {
        reset();
        base = false;
        ox = x;
        oz = z;
        py = y;
      }
      if (v !== pv) {
        reset();
        if (v === PLANE || v === WING) base = false;
        else passenger = false;
      }
      const vy = (y - py) / dt;
      px = x;
      py = y;
      pz = z;
      pv = v;
      const own = Math.hypot(x - ox, z - oz) > MOVE_M; // got here, not put here
      if (own) ox = Infinity;

      // Places. From the air only airports count, once down and slow.
      let at = -1;
      for (let i = 0; i < SPOTS.length; i++) {
        const p = PLACES[i];
        const dx = SPOTS[i][0] - x, dz = SPOTS[i][1] - z;
        if (dx * dx + dz * dz > p.radius * p.radius) continue;
        if (p.vehicle !== undefined ? v !== p.vehicle : (v === PLANE && !p.id.startsWith('airport')) || v === WING) continue;
        if ((p.slow || v === PLANE) && (speed > 12 || Math.abs(vy) > 0.5)) continue;
        at = i;
        break;
      }
      if (at !== here) stay = 0;
      here = at;
      if (at >= 0 && own && (stay += dt) > STAY_S) give(PLACES[at].id);

      if (v === BOAT) {
        for (let i = 0; i + 1 < world.stands.length; i += 2) if (Math.hypot(world.stands[i] - x, world.stands[i + 1] - z) < 55) ghats |= 1 << (i / 2);
        if (world.stands.length && ghats === (1 << (world.stands.length / 2)) - 1) give('four-ghats');
        if (ghats) east = true;
        if (here === shore) west = true;
        if (east && west) give('crossing');
        if (round(island, 25, 200, x, z)) give('island-kora');
        // Facing Machhapuchhre: the heading grows to the left, a bearing to the right.
        const off = Math.atan2(summit[0] - x, z - summit[1]) + s[4];
        still = speed < 0.3 && Math.abs(off - TAU * Math.round(off / TAU)) < 0.4 ? still + dt : 0;
        if (still > 4) give('mirror');
      } else if (v === PLANE) {
        const h = y - world.height(x, z);
        if (h > 25) {
          if (!air) hit = 0;
          air = true;
        }
        if (air && h < 6 && sink > 0.2 && Math.abs(vy) < 0.1) hit = Math.max(hit, sink); // the wheels took the weight
        sink += (-vy - sink) * Math.min(1, dt / 0.12);
        if (air && h < 6 && speed < 2) {
          air = false;
          if (hit > 0 && hit < SOFT && !passenger) give('soft-landing');
        }
        low = !passenger && h < 14 && speed > 15 && world.onLake(x, z) ? low + dt : 0;
        if (low > 4) give('kingfisher');
      } else if (v === FOOT) {
        if (round(pagoda, 14, 100, x, z)) give('pagoda-kora');
        quiet = y > 1000 && speed < 0.1 && Math.abs(vy) < 0.05 ? quiet + dt : 0;
        if (quiet > 60) give('still-minute');
        if (here === stone) {
          if (Math.abs(vy) < 0.2 && (Number.isNaN(floor) || !up)) floor = y;
          if (!up && y - floor > HOP_M) up = true;
          else if (up && y - floor < 0.08) {
            up = false;
            hops = now - hopAt < 6 ? hops + 1 : 1;
            hopAt = now;
            if (hops >= 3) give('slippery-jump');
          }
        }
      }
      if (v !== PLANE && v !== WING) {
        if (y < 830) base = true;
        else if (base && y > 1500) give('long-climb');
      }
    },
    /** The engine's `take_events()` records; returns the finished ring flight's rings and seconds, if one was. */
    events(ev: ArrayLike<number>): [number, number] | null {
      let done: [number, number] | null = null;
      for (let k = 0; k + 2 < ev.length; k += 3) {
        if (ev[k] === 5) total = ev[k + 1];
        if (ev[k] === 2) air = false; // a crash is no landing
        if (ev[k] === 1) {
          done = [ev[k + 2], ev[k + 1]];
          if (total && ev[k + 2] >= total) give('all-rings');
        }
      }
      return done;
    },
    flight(kind: number): void {
      passenger = kind === 2;
    },
    /** The player's own emote (1 wave, 2 namaste). */
    emote(n: number): void {
      if (n === 1 && emote !== 1) {
        waved = now;
        if (now - answered < 8) give('wave-back');
      }
      emote = n;
      if (n === 2 && pv === FOOT)
        for (let i = 0; i < SPOTS.length; i++) if (PLACES[i].sacred && Math.hypot(SPOTS[i][0] - px, SPOTS[i][1] - pz) < PLACES[i].radius + 25) give('namaste');
    },
    /** Everyone else, `[id, x, y, z, h, v, s, e]` each: somebody near waving counts as an answer for a few seconds. */
    others(r: ArrayLike<number>): void {
      for (let k = 0; k + 7 < r.length; k += 8) {
        if (r[k + 7] !== 1 || Math.hypot(r[k + 1] - px, r[k + 3] - pz) > 40) continue;
        answered = now;
        if (now - waved < 8) give('wave-back');
      }
    },
  };
}

/** The engine as social.ts sees it, with the watcher listening in: no change to social.ts, no second take_events(). */
export function listen(m: SocialEngine, w: ReturnType<typeof createWatcher>, flew: (rings: number, seconds: number) => void): SocialEngine {
  return {
    others_on_screen: () => m.others_on_screen(),
    set_others(r) {
      w.others(r);
      m.set_others(r);
    },
    set_rides: (r) => m.set_rides(r),
    set_emote(n) {
      w.emote(n);
      m.set_emote(n);
    },
    choose_flight(k) {
      w.flight(k);
      m.choose_flight(k);
    },
    take_events() {
      const ev = m.take_events();
      if (ev.length) {
        const run = w.events(ev);
        if (run) flew(...run);
      }
      return ev;
    },
  };
}

// --- The server's copy. It pays rupees for stamps it saw happen; the page's word alone adds a stamp, never money. ---

export function connectPassport(net: Net, mine: ReturnType<typeof createPassport>, changed: () => void, rupees: (id: string, n: number) => void) {
  const paid = new Set<string>();
  let last = ''; // the server's `rupees` for a stamp follows its `stamped`
  const sent = new Map<string, number>(); // when a stamp was last claimed, performance.now() ms
  const hello = (name: string) => {
    paid.clear();
    sent.clear();
    mine.signedIn(name);
    net.send({ t: 'passport', stamps: [...mine.stamps] });
    changed();
  };
  const off = [
    net.on('welcome', (m) => hello(m.name)),
    net.on('passport', (m) => {
      mine.merge(m.stamps, m.best);
      for (const r of m.stamps) if (Array.isArray(r) && r[2]) paid.add(String(r[0]));
      changed();
    }),
    net.on('stamped', (m) => void paid.add((last = m.stamp))),
    net.on('rupees', (m) => void (m.why === 'stamp' && m.delta > 0 && rupees(last, m.delta))),
  ];
  if (net.me) hello(net.me.name); // signed in before the ride
  return {
    /** The player is earning `id` right now: ask the server to see it and pay, once, wherever the stamp came from. */
    claim(id: string): void {
      const t = performance.now();
      if (!net.world || paid.has(id) || t - (sent.get(id) ?? -1e9) < 20_000) return;
      sent.set(id, t);
      net.send({ t: 'stamp', stamp: id });
    },
    /** A new stamp goes to the server's copy whatever becomes of the claim (signed out, it goes with the next hello). */
    keep(id: string, at: number): void {
      if (net.me) net.send({ t: 'passport', stamps: [[id, at]] });
    },
    stop: () => off.forEach((f) => f()),
  };
}
