// The shared world's client (docs/specs/shared-world.md, decision 0019): one WebSocket to the Saptara server for
// signing in, worlds, poses, phrases and scores. It reconnects on its own and resumes the session; without a server
// the game still runs, alone.

import type { RoomInfo, Seat } from './games/rooms';
import type { GameId } from './games/types';

export type ClientMsg =
  | { t: 'register' | 'login'; name: string; password: string }
  | { t: 'resume'; token: string }
  | { t: 'worlds' }
  | { t: 'join'; world: string }
  | { t: 'pose'; x: number; y: number; z: number; h: number; v: number; s: number; e: number; r: number }
  | { t: 'say'; phrase: number }
  | { t: 'score'; game: string; time: number; rings: number; total?: number }
  | { t: 'score'; game: 'paragliding'; time: number; gain: number; dist: number }
  | { t: 'board'; game: string }
  | { t: 'passport'; stamps: [id: string, at: number][] }
  | { t: 'stamp'; stamp: string }
  | { t: 'look'; look: number[] } // content/wardrobe.json
  // The places' games (docs/specs/place-games.md)
  | { t: 'sit'; game: string; room?: number; watch?: boolean }
  | { t: 'play'; m: number[] }
  | { t: 'invite'; id: number }
  | { t: 'fly' }
  | { t: 'kite'; x: number; y: number }
  | { t: 'flown'; log: string; lost: readonly number[] }
  | { t: 'rise' | 'again' | 'rooms' };

export interface WorldInfo {
  id: string;
  players: number;
  cap: number;
}

export type ServerMsg =
  | { t: 'welcome'; id: number; name: string; token: string; rupees: number }
  | { t: 'worlds'; list: WorldInfo[] }
  | { t: 'joined'; world: string; players: { id: number; name: string; stamps?: number; r?: number; look?: number[] | null }[] }
  | { t: 'enter'; id: number; name: string; stamps?: number; r?: number; look?: number[] | null }
  | { t: 'leave'; id: number; name: string }
  | { t: 'snap'; players: number[][] }
  | { t: 'said'; id: number; phrase: number }
  | { t: 'rupees'; total: number; delta: number; why: string }
  | { t: 'board'; game: string; top: [string, number, number][] }
  | { t: 'rooms'; list: RoomInfo[] }
  | { t: 'room'; room: number; game: GameId; seats: Seat[]; again: number[]; state: unknown }
  | { t: 'play'; id: number; m: number[] }
  | { t: 'over'; room: number; result: number[] }
  | { t: 'invited'; room: number; game: GameId; name: string }
  | { t: 'fly'; seed: number; sky?: boolean }
  | { t: 'kite'; id: number; x: number; y: number; wear: number; mine: number }
  | { t: 'cut'; id: number; by: number }
  | { t: 'passport'; stamps: unknown[]; best?: unknown }
  | { t: 'stamped'; stamp: string }
  | { t: 'stamps'; id: number; n: number }
  | { t: 'ride'; id: number; r: number }
  | { t: 'look'; id: number; look: number[] }
  | { t: 'error'; code: string; message: string };

type Msg<T extends ServerMsg['t']> = Extract<ServerMsg, { t: T }>;
export type Welcome = Msg<'welcome'>;
export type Status = 'connecting' | 'online' | 'offline';
type Listeners = { [T in ServerMsg['t']]: (msg: Msg<T>) => void } & { status: (status: Status) => void };

export const SESSION_KEY = 'saptara.session';
const OPEN = 1; // WebSocket.OPEN, spelled out so a test's fake socket needn't carry the constant
const REQUEST_MS = 8000; // a request the server never answers fails instead of hanging the panel

// The fields the page reads from each message; a message without them is dropped (the server is a trust boundary too).
const FIELDS: Record<ServerMsg['t'], Record<string, 'number' | 'string' | 'array'>> = {
  welcome: { id: 'number', name: 'string', token: 'string', rupees: 'number' },
  worlds: { list: 'array' },
  joined: { world: 'string', players: 'array' },
  enter: { id: 'number', name: 'string' },
  leave: { id: 'number' },
  snap: { players: 'array' },
  said: { id: 'number', phrase: 'number' },
  rupees: { total: 'number', delta: 'number' },
  board: { game: 'string', top: 'array' },
  rooms: { list: 'array' },
  room: { room: 'number', game: 'string', seats: 'array', again: 'array' },
  play: { id: 'number', m: 'array' },
  over: { room: 'number', result: 'array' },
  fly: { seed: 'number' },
  kite: { id: 'number', x: 'number', y: 'number', wear: 'number', mine: 'number' },
  cut: { id: 'number', by: 'number' },
  invited: { room: 'number', game: 'string', name: 'string' },
  passport: { stamps: 'array' },
  stamped: { stamp: 'string' },
  stamps: { id: 'number', n: 'number' },
  ride: { id: 'number', r: 'number' },
  look: { id: 'number', look: 'array' },
  error: { code: 'string' },
};

// Which request an error answers; any other code fails every request still waiting.
const ERROR_FOR: Record<string, ServerMsg['t'] | null> = {
  name_taken: 'welcome',
  bad_login: 'welcome',
  bad_name: 'welcome',
  bad_password: 'welcome',
  world_full: 'joined',
  // Answers to a pose, phrase, score or board: nothing to fail.
  rate: null,
  bad_score: null,
  bad_stamp: null,
  no_world: null,
  no_room: null,
};

export const encode = (msg: ClientMsg): string => JSON.stringify(msg);

export function decode(text: string): ServerMsg | null {
  let msg: unknown;
  try {
    msg = JSON.parse(text);
  } catch {
    return null;
  }
  if (!msg || typeof msg !== 'object') return null;
  const t = (msg as { t?: unknown }).t;
  if (typeof t !== 'string' || !Object.hasOwn(FIELDS, t)) return null;
  for (const [key, kind] of Object.entries(FIELDS[t as ServerMsg['t']])) {
    const v = (msg as Record<string, unknown>)[key];
    if (kind === 'array' ? !Array.isArray(v) : typeof v !== kind) return null;
  }
  return msg as ServerMsg;
}

const round = (v: number, places: number) => Math.round(v * 10 ** places) / 10 ** places;

/** A `pose` from the engine's `state()` (x, y, z, speed, heading, vehicle) the player's emote and their machines (garage.ts), rounded to keep 10 Hz small. */
export function poseFrom(state: ArrayLike<number>, emote: number, ride: number): ClientMsg {
  // The world knows no helicopter (7): the others see a plane.
  return { t: 'pose', x: round(state[0], 2), y: round(state[1], 2), z: round(state[2], 2), h: round(state[4], 3), v: state[5] === 7 ? 2 : state[5], s: round(state[3], 2), e: emote, r: ride };
}

/** Wait before the n-th reconnect (0-based): 1 s, 2 s, 4 s … up to 30 s. */
export const backoff = (n: number) => Math.min(30_000, 1000 * 2 ** n);

type Store = Pick<Storage, 'getItem' | 'setItem' | 'removeItem'>;

export interface Net {
  readonly status: Status;
  /** Who is signed in on this connection. */
  readonly me: Welcome | null;
  /** The world this connection is in. */
  readonly world: string | null;
  /** Everyone else in that world, by id: the roster from `joined`, kept up by `enter` and `leave`. */
  readonly players: ReadonlyMap<number, string>;
  /** How many passport stamps each of them has. */
  readonly stamps: ReadonlyMap<number, number>;
  /** Which two-wheeler and car each of them has (`r` in the spec). */
  readonly rides: ReadonlyMap<number, number>;
  /** What those of them who chose wear (wardrobe.ts). */
  readonly looks: ReadonlyMap<number, number[]>;
  /** Listens for a server message (or the connection's status); returns the way to stop. */
  on<T extends keyof Listeners>(t: T, fn: Listeners[T]): () => void;
  /** Opens the connection (resuming a saved session) and resolves whether it is up within `wait` ms. */
  connect(wait?: number): Promise<boolean>;
  register(name: string, password: string): Promise<Welcome>;
  login(name: string, password: string): Promise<Welcome>;
  worlds(): Promise<WorldInfo[]>;
  join(world: string): Promise<Msg<'joined'>>;
  /** Fire and forget (pose, say, score, board): dropped while offline. */
  send(msg: ClientMsg): void;
  /** Forgets the saved session and closes; `connect` again for a fresh one. */
  signOut(): void;
  /** Leaves on purpose: no reconnecting until the next `connect`. */
  close(): void;
}

/**
 * Where the world server is: the build's own address, else port 7810 of the machine that served the page. An https
 * page can't open ws://, so a public site built without an address has none ('') and plays alone.
 */
export const serverUrl = (set: string | undefined, at: { protocol: string; hostname: string }): string =>
  set ?? (at.protocol === 'http:' ? `ws://${at.hostname}:7810` : '');

function localStore(): Store | null {
  try {
    return localStorage;
  } catch {
    return null; // storage blocked (a sandboxed frame)
  }
}

export function createNet(url: string, Socket: typeof WebSocket = WebSocket, store: Store | null = localStore()): Net {
  let ws: WebSocket | null = null;
  let status: Status = 'offline';
  let me: Welcome | null = null;
  let world: string | null = null;
  let want: string | null = null; // the world to join again after a reconnect
  const players = new Map<number, string>();
  const stamps = new Map<number, number>();
  const rides = new Map<number, number>();
  const looks = new Map<number, number[]>();
  const wears = (id: number, look: unknown) => (Array.isArray(look) ? looks.set(id, look.map(Number)) : looks.delete(id));
  let tries = 0;
  let retry: ReturnType<typeof setTimeout> | undefined;
  let closed = true;
  let waiters: ((up: boolean) => void)[] = [];
  const pending = new Map<ServerMsg['t'], { resolve: (msg: ServerMsg) => void; reject: (err: Error) => void }>();
  const listeners = new Map<string, Set<(arg: never) => void>>();

  const token = {
    get: () => {
      try {
        return store?.getItem(SESSION_KEY) ?? null;
      } catch {
        return null;
      }
    },
    set: (v: string | null) => {
      try {
        if (v) store?.setItem(SESSION_KEY, v);
        else store?.removeItem(SESSION_KEY);
      } catch {
        // storage full or blocked: the session lasts this visit only
      }
    },
  };

  function emit(t: string, arg: unknown): void {
    for (const fn of listeners.get(t) ?? []) (fn as (a: unknown) => void)(arg);
  }
  function setStatus(s: Status): void {
    if (s === status) return;
    status = s;
    emit('status', s);
  }
  function settle(up: boolean): void {
    const w = waiters;
    waiters = [];
    for (const f of w) f(up);
  }
  function failAll(code: string): void {
    for (const p of pending.values()) p.reject(new Error(code));
    pending.clear();
  }

  function request<T extends ServerMsg['t']>(msg: ClientMsg, answer: T): Promise<Msg<T>> {
    return new Promise((resolve, reject) => {
      const sock = ws;
      if (sock?.readyState !== OPEN) return reject(new Error('offline'));
      pending.get(answer)?.reject(new Error('replaced'));
      const timer = setTimeout(() => {
        if (pending.get(answer)?.reject === fail) pending.delete(answer);
        fail(new Error('timeout'));
      }, REQUEST_MS);
      function fail(err: Error) {
        clearTimeout(timer);
        reject(err);
      }
      pending.set(answer, { resolve: (m) => (clearTimeout(timer), resolve(m as Msg<T>)), reject: fail });
      sock.send(encode(msg));
    });
  }

  function receive(msg: ServerMsg): void {
    if (msg.t === 'welcome') {
      me = msg;
      token.set(msg.token);
    } else if (msg.t === 'joined') {
      world = want = msg.world;
      players.clear();
      stamps.clear();
      rides.clear();
      looks.clear();
      for (const p of msg.players) {
        if (!p || typeof p.id !== 'number') continue;
        players.set(p.id, String(p.name));
        stamps.set(p.id, Number(p.stamps) || 0);
        rides.set(p.id, Number(p.r) || 0);
        wears(p.id, p.look);
      }
    } else if (msg.t === 'enter') {
      players.set(msg.id, msg.name);
      stamps.set(msg.id, Number(msg.stamps) || 0);
      rides.set(msg.id, Number(msg.r) || 0);
      wears(msg.id, msg.look);
    } else if (msg.t === 'stamps') {
      stamps.set(msg.id, msg.n);
    } else if (msg.t === 'ride') {
      rides.set(msg.id, msg.r);
    } else if (msg.t === 'look') {
      wears(msg.id, msg.look);
    } else if (msg.t === 'leave') {
      players.delete(msg.id);
      looks.delete(msg.id);
    } else if (msg.t === 'error') {
      const answers = Object.hasOwn(ERROR_FOR, msg.code) ? ERROR_FOR[msg.code] : undefined;
      for (const [t, p] of pending) {
        if (answers === undefined || t === answers) {
          pending.delete(t);
          p.reject(new Error(msg.code));
        }
      }
    }
    const p = pending.get(msg.t);
    if (p) {
      pending.delete(msg.t);
      p.resolve(msg);
    }
    emit(msg.t, msg);
  }

  function dropped(): void {
    ws = null;
    me = null;
    world = null;
    players.clear();
    failAll('offline');
    setStatus('offline');
    settle(false);
    if (!closed) retry = setTimeout(open, backoff(tries++));
  }

  function open(): void {
    retry = undefined;
    setStatus('connecting');
    let sock: WebSocket;
    try {
      sock = new Socket(url);
    } catch {
      return dropped(); // a malformed address
    }
    ws = sock;
    sock.onmessage = (e: MessageEvent) => {
      const msg = sock === ws && typeof e.data === 'string' ? decode(e.data) : null;
      if (msg) receive(msg);
    };
    sock.onclose = () => {
      if (sock === ws) dropped();
    };
    sock.onopen = async () => {
      tries = 0;
      const saved = token.get();
      if (saved) {
        try {
          await request({ t: 'resume', token: saved }, 'welcome');
          if (want) await request({ t: 'join', world: want }, 'joined');
        } catch (err) {
          if (sock !== ws) return; // it dropped meanwhile: the retry resumes again
          const code = (err as Error).message;
          if (code === 'world_full') want = null;
          else if (code !== 'timeout') token.set(null); // the server turned the session down: sign in again
        }
      }
      if (sock !== ws) return;
      setStatus('online');
      settle(true);
    };
  }

  function close(): void {
    closed = true;
    want = null;
    clearTimeout(retry);
    retry = undefined;
    const sock = ws;
    if (sock) {
      dropped();
      sock.close();
    }
  }

  return {
    get status() {
      return status;
    },
    get me() {
      return me;
    },
    get world() {
      return world;
    },
    players,
    stamps,
    rides,
    looks,
    on(t, fn) {
      let set = listeners.get(t);
      if (!set) listeners.set(t, (set = new Set()));
      set.add(fn);
      return () => void set.delete(fn);
    },
    connect(wait = 3000) {
      closed = false;
      if (status === 'online') return Promise.resolve(true);
      if (!ws) {
        // the player is waiting: try now rather than at the end of a backoff
        clearTimeout(retry);
        tries = 0;
        open();
      }
      return new Promise<boolean>((resolve) => {
        if (status === 'online') return resolve(true); // a fake socket may open synchronously
        waiters.push(resolve);
        setTimeout(() => resolve(false), wait);
      });
    },
    register: (name, password) => request({ t: 'register', name, password }, 'welcome'),
    login: (name, password) => request({ t: 'login', name, password }, 'welcome'),
    worlds: () => request({ t: 'worlds' }, 'worlds').then((m) => m.list),
    join(id) {
      want = id;
      return request({ t: 'join', world: id }, 'joined');
    },
    send(msg) {
      if (ws?.readyState === OPEN) ws.send(encode(msg));
    },
    signOut() {
      token.set(null);
      close();
    },
    close,
  };
}
