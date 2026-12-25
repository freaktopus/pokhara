import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { SESSION_KEY, backoff, createNet, decode, encode, poseFrom, serverUrl, type ClientMsg } from '../../src/core/net';

/** A WebSocket the test drives by hand. */
class FakeSocket {
  static all: FakeSocket[] = [];
  readyState = 0;
  sent: ClientMsg[] = [];
  onopen: (() => void) | null = null;
  onclose: (() => void) | null = null;
  onmessage: ((e: { data: string }) => void) | null = null;
  constructor(public url: string) {
    FakeSocket.all.push(this);
  }
  send(text: string) {
    this.sent.push(JSON.parse(text));
  }
  close() {
    this.drop();
  }
  // test side
  open() {
    this.readyState = 1;
    this.onopen?.();
  }
  drop() {
    this.readyState = 3;
    this.onclose?.();
  }
  reply(msg: object) {
    this.onmessage?.({ data: JSON.stringify(msg) });
  }
  last() {
    return this.sent.at(-1);
  }
}
const latest = () => FakeSocket.all.at(-1)!;

function memoryStore(init: Record<string, string> = {}) {
  const data = new Map(Object.entries(init));
  return {
    data,
    getItem: (k: string) => data.get(k) ?? null,
    setItem: (k: string, v: string) => void data.set(k, v),
    removeItem: (k: string) => void data.delete(k),
  };
}

const flush = async () => {
  for (let k = 0; k < 5; k++) await Promise.resolve(); // let the resume's awaits run (timers are fake)
};
const WELCOME = { t: 'welcome', id: 7, name: 'tara', token: 'tok-1', rupees: 1250 };

describe('messages', () => {
  it('encodes client messages as JSON with a type', () => {
    expect(JSON.parse(encode({ t: 'say', phrase: 21 }))).toEqual({ t: 'say', phrase: 21 });
    expect(JSON.parse(encode({ t: 'score', game: 'ring_flight', time: 83.4, rings: 12, total: 12 }))).toEqual({ t: 'score', game: 'ring_flight', time: 83.4, rings: 12, total: 12 });
  });

  it('turns the engine state into a rounded pose, in the protocol order', () => {
    const state = new Float32Array([12.3456, 801.239, -40.111, 5.5555, 1.23456, 3]);
    expect(poseFrom(state, 2, 36)).toEqual({ t: 'pose', x: 12.35, y: 801.24, z: -40.11, h: 1.235, v: 3, s: 5.56, e: 2, r: 36 });
  });

  it('decodes every server message the page reads', () => {
    const ok = [
      WELCOME,
      { t: 'worlds', list: [{ id: 'phewa', players: 3, cap: 40 }] },
      { t: 'joined', world: 'phewa', players: [{ id: 2, name: 'sonam' }] },
      { t: 'enter', id: 2, name: 'sonam' },
      { t: 'leave', id: 2, name: 'sonam' },
      { t: 'snap', players: [[2, 1, 2, 3, 0.5, 3, 1.2, 0]] },
      { t: 'said', id: 2, phrase: 1 },
      { t: 'rupees', total: 1335, delta: 85, why: 'best' },
      { t: 'board', game: 'ring_flight', top: [['sonam', 81.2, 12]] },
      { t: 'error', code: 'bad_login', message: 'no' },
    ];
    for (const msg of ok) expect(decode(JSON.stringify(msg))).toEqual(msg);
  });

  it('drops anything malformed', () => {
    for (const text of ['', 'not json', 'null', '42', '[]', '{}', '{"t":"nope"}', '{"t":"toString"}', '{"t":"__proto__"}', '{"t":"said","id":"2","phrase":1}', '{"t":"snap","players":{}}', '{"t":"welcome","id":1,"name":"a","token":"b"}']) {
      expect(decode(text)).toBeNull();
    }
  });

  it('backs off 1, 2, 4 … seconds, up to 30', () => {
    expect([0, 1, 2, 3, 4, 5, 6, 9].map(backoff)).toEqual([1000, 2000, 4000, 8000, 16000, 30000, 30000, 30000]);
  });
});

describe('the server address', () => {
  it('follows the page at home, and is none on a public https site without its own', () => {
    expect(serverUrl(undefined, { protocol: 'http:', hostname: 'localhost' })).toBe('ws://localhost:7810');
    expect(serverUrl(undefined, { protocol: 'http:', hostname: '192.168.1.20' })).toBe('ws://192.168.1.20:7810');
    expect(serverUrl(undefined, { protocol: 'https:', hostname: 'example.org' })).toBe('');
    expect(serverUrl('wss://worlds.example.org', { protocol: 'https:', hostname: 'example.org' })).toBe('wss://worlds.example.org');
  });
});

describe('the connection', () => {
  beforeEach(() => {
    FakeSocket.all = [];
    vi.useFakeTimers();
  });
  afterEach(() => vi.useRealTimers());

  const make = (store = memoryStore()) => ({ store, net: createNet('ws://test', FakeSocket as unknown as typeof WebSocket, store) });

  it('signs in, keeps the session token and joins a world', async () => {
    const { net, store } = make();
    const up = net.connect();
    latest().open();
    expect(await up).toBe(true);
    expect(net.status).toBe('online');
    const login = net.login('tara', 'secret123');
    expect(latest().last()).toEqual({ t: 'login', name: 'tara', password: 'secret123' });
    latest().reply(WELCOME);
    expect((await login).name).toBe('tara');
    expect(store.data.get(SESSION_KEY)).toBe('tok-1');
    const join = net.join('phewa');
    latest().reply({ t: 'joined', world: 'phewa', players: [] });
    await join;
    expect(net.world).toBe('phewa');
  });

  it('keeps the roster of the world it is in', async () => {
    const { net } = make();
    const up = net.connect();
    latest().open();
    await up;
    latest().reply({ t: 'joined', world: 'phewa', players: [{ id: 2, name: 'sonam' }, { id: 3, name: 'asha' }] });
    latest().reply({ t: 'enter', id: 4, name: 'kiran' });
    latest().reply({ t: 'leave', id: 2, name: 'sonam' });
    expect([...net.players]).toEqual([[3, 'asha'], [4, 'kiran']]);
    latest().reply({ t: 'joined', world: 'begnas', players: [] }); // a new world, a new roster
    expect(net.players.size).toBe(0);
    latest().reply({ t: 'enter', id: 5, name: 'maya' });
    latest().drop();
    expect(net.players.size).toBe(0);
  });

  it('fails a request with the server’s error code', async () => {
    const { net } = make();
    const up = net.connect();
    latest().open();
    await up;
    const reg = net.register('tara', 'secret123');
    latest().reply({ t: 'error', code: 'name_taken', message: '' });
    await expect(reg).rejects.toThrow('name_taken');
    const join = net.join('phewa');
    latest().reply({ t: 'error', code: 'rate', message: '' }); // answers to a phrase or a score, not the join
    latest().reply({ t: 'error', code: 'bad_score', message: '' });
    latest().reply({ t: 'error', code: 'world_full', message: '' });
    await expect(join).rejects.toThrow('world_full');
  });

  it('fails a request the server never answers', async () => {
    const { net } = make();
    const up = net.connect();
    latest().open();
    await up;
    const worlds = net.worlds();
    vi.advanceTimersByTime(9000);
    await expect(worlds).rejects.toThrow('timeout');
  });

  it('reports no server as offline, and leaves it at that once closed', async () => {
    const { net } = make();
    const up = net.connect(3000);
    latest().drop(); // connection refused
    expect(await up).toBe(false);
    expect(net.status).toBe('offline');
    net.close();
    vi.advanceTimersByTime(60_000);
    expect(FakeSocket.all).toHaveLength(1);
  });

  it('reconnects with backoff, resumes the session and rejoins the world', async () => {
    const { net, store } = make(memoryStore({ [SESSION_KEY]: 'tok-1' }));
    const statuses: string[] = [];
    net.on('status', (s) => statuses.push(s));
    const up = net.connect();
    latest().open();
    expect(latest().last()).toEqual({ t: 'resume', token: 'tok-1' });
    latest().reply(WELCOME);
    await flush();
    expect(await up).toBe(true);
    const join = net.join('phewa');
    latest().reply({ t: 'joined', world: 'phewa', players: [] });
    await join;

    latest().drop(); // the server went away
    expect(net.status).toBe('offline');
    expect(net.world).toBeNull();
    vi.advanceTimersByTime(999);
    expect(FakeSocket.all).toHaveLength(1);
    vi.advanceTimersByTime(1);
    expect(FakeSocket.all).toHaveLength(2);
    latest().drop(); // still down: wait longer
    vi.advanceTimersByTime(1999);
    expect(FakeSocket.all).toHaveLength(2);
    vi.advanceTimersByTime(1);
    expect(FakeSocket.all).toHaveLength(3);

    latest().open();
    expect(latest().last()).toEqual({ t: 'resume', token: 'tok-1' });
    latest().reply({ ...WELCOME, token: 'tok-2' });
    await flush();
    expect(latest().last()).toEqual({ t: 'join', world: 'phewa' });
    latest().reply({ t: 'joined', world: 'phewa', players: [] });
    await flush();
    expect(net.status).toBe('online');
    expect(net.world).toBe('phewa');
    expect(store.data.get(SESSION_KEY)).toBe('tok-2');
    expect(statuses).toEqual(['connecting', 'online', 'offline', 'connecting', 'offline', 'connecting', 'online']);
  });

  it('forgets a session the server turns down', async () => {
    const { net, store } = make(memoryStore({ [SESSION_KEY]: 'old' }));
    const up = net.connect();
    latest().open();
    latest().reply({ t: 'error', code: 'bad_login', message: 'Your session has ended.' }); // what engine/server answers
    expect(await up).toBe(true);
    expect(net.me).toBeNull();
    expect(store.data.has(SESSION_KEY)).toBe(false);
  });

  it('signs out: the token goes and nothing reconnects', async () => {
    const { net, store } = make(memoryStore({ [SESSION_KEY]: 'tok-1' }));
    const up = net.connect();
    latest().open();
    latest().reply(WELCOME);
    await up;
    net.signOut();
    expect(store.data.has(SESSION_KEY)).toBe(false);
    expect(net.status).toBe('offline');
    vi.advanceTimersByTime(60_000);
    expect(FakeSocket.all).toHaveLength(1);
  });

  it('sends poses and phrases only while connected, and passes messages to listeners', async () => {
    const { net } = make();
    net.send({ t: 'say', phrase: 1 }); // offline: dropped
    const up = net.connect();
    latest().open();
    await up;
    const said: number[] = [];
    const stop = net.on('said', (m) => said.push(m.phrase));
    net.send({ t: 'say', phrase: 2 });
    expect(latest().sent).toEqual([{ t: 'say', phrase: 2 }]);
    latest().reply({ t: 'said', id: 3, phrase: 62 });
    latest().onmessage?.({ data: '{"t":"said","id":3}' }); // malformed: ignored
    stop();
    latest().reply({ t: 'said', id: 3, phrase: 63 });
    expect(said).toEqual([62]);
  });
});
