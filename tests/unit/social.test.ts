import { describe, expect, it, vi } from 'vitest';
import phrases from '../../content/phrases.json';
import type { ClientMsg } from '../../src/core/net';
import { clock, defaultWorld, errorText, formatRupees, onEvents, phraseText, rejoin, sharedNet, worldName, type EventUi, type RingRun } from '../../src/core/social';

describe('safe chat phrases', () => {
  it('reads a phrase in each reader’s language', () => {
    expect(phraseText(1, 'en')).toBe('Namaste!');
    expect(phraseText(1, 'ne')).toBe('नमस्ते!');
    expect(phraseText(44, 'en')).toBe("Let's eat momo!");
    expect(phraseText(44, 'ne')).toBe('मम खाऔँ!');
  });

  it('knows nothing it wasn’t given', () => {
    expect(phraseText(999, 'en')).toBeUndefined();
    expect(phraseText(-1, 'ne')).toBeUndefined();
  });

  it('has every phrase in both languages under its own id', () => {
    const all = phrases.groups.flatMap((g) => g.phrases);
    expect(new Set(all.map((p) => p.id)).size).toBe(all.length);
    for (const p of all) {
      expect(p.en.trim()).not.toBe('');
      expect(p.ne).toMatch(/[ऀ-ॿ]/); // Devanagari
    }
    for (const g of phrases.groups) expect(g.phrases.length).toBeLessThanOrEqual(9); // one number key each
  });
});

describe('coming back among the others', () => {
  it('waits for a page too busy to answer at once', async () => {
    vi.useFakeTimers();
    const sent: string[] = [];
    let sock!: { readyState: number; onopen?: () => void; onmessage?: (e: { data: string }) => void };
    const reply = async (msg: object) => (sock.onmessage!({ data: JSON.stringify(msg) }), vi.advanceTimersByTimeAsync(0));
    vi.stubGlobal('location', { protocol: 'http:', hostname: 'localhost' });
    vi.stubGlobal('localStorage', { getItem: (k: string) => ({ 'saptara.session': 'tok', 'saptara.world': 'phewa' })[k] ?? null, setItem() {}, removeItem() {} });
    vi.stubGlobal('WebSocket', class {
      readyState = 0;
      constructor() {
        sock = this;
      }
      send(text: string) {
        sent.push(JSON.parse(text).t);
      }
      close() {}
    });
    void rejoin();
    await vi.advanceTimersByTimeAsync(6000); // the city's first frames
    sock.readyState = 1;
    sock.onopen!();
    await reply({ t: 'welcome', id: 1, name: 'Asha', token: 'tok', rupees: 0 });
    await reply({ t: 'worlds', list: [{ id: 'phewa', players: 1, cap: 50 }] });
    await reply({ t: 'joined', world: 'phewa', players: [] });
    expect(sent).toEqual(['resume', 'worlds', 'join']);
    expect(sharedNet().world).toBe('phewa');
    sharedNet().close();
    vi.unstubAllGlobals();
    vi.useRealTimers();
  });
});

describe('worlds', () => {
  const list = [
    { id: 'phewa', players: 0, cap: 40 },
    { id: 'sarangkot', players: 12, cap: 40 },
    { id: 'begnas', players: 3, cap: 40 },
    { id: 'seti', players: 40, cap: 40 },
  ];

  it('names worlds in the reader’s language', () => {
    expect(worldName('begnas', 'en')).toBe('Begnas');
    expect(worldName('begnas', 'ne')).toBe('बेगनास');
    expect(worldName('elsewhere', 'ne')).toBe('elsewhere');
  });

  it('offers the last world, else the emptiest one with people in it', () => {
    expect(defaultWorld(list, 'sarangkot')).toBe('sarangkot');
    expect(defaultWorld(list, null)).toBe('begnas');
    expect(defaultWorld(list, 'seti')).toBe('begnas'); // full
    expect(defaultWorld([{ id: 'phewa', players: 0, cap: 40 }, { id: 'seti', players: 0, cap: 40 }], null)).toBe('phewa');
    expect(defaultWorld([{ id: 'unknown', players: 2, cap: 40 }], null)).toBeUndefined();
  });
});

describe('numbers', () => {
  it('writes rupees the way a price tag does', () => {
    expect(formatRupees(1250)).toBe('रु 1,250');
    expect(formatRupees(125000)).toBe('रु 1,25,000');
    expect(formatRupees(0)).toBe('रु 0');
  });

  it('writes times as m:ss.s', () => {
    expect(clock(83.44)).toBe('1:23.4');
    expect(clock(59.96)).toBe('1:00.0');
    expect(clock(5)).toBe('0:05.0');
    expect(clock(-1)).toBe('0:00.0');
  });

  it('explains server errors in both languages', () => {
    expect(errorText('name_taken', 'en')).toMatch(/another/);
    expect(errorText('name_taken', 'ne')).toMatch(/[ऀ-ॿ]/);
    expect(errorText('timeout', 'en')).toBe(errorText('offline', 'en'));
    expect(errorText('mystery', 'ne')).toBe(errorText('other', 'ne'));
    expect(errorText('toString', 'en')).toBe(errorText('other', 'en'));
  });
});

describe('engine events', () => {
  function setup() {
    const sent: ClientMsg[] = [];
    const toasts: [string, Record<string, string | number> | undefined][] = [];
    const airport: boolean[] = [];
    const ring = vi.fn();
    const ui: EventUi = { ring, toast: (k, v) => toasts.push([k, v]), airport: (open) => airport.push(open) };
    const run: RingRun = { on: false, total: 0, passed: 0, start: 0, lastTime: 0, lastRings: 0 };
    const fire = (now: number, ...records: number[][]) => onEvents(new Float32Array(records.flat()), run, { send: (m) => sent.push(m) }, ui, now);
    return { sent, toasts, airport, run, fire, ring };
  }

  it('runs a ring flight: start, rings, finish and the score', () => {
    const { sent, toasts, run, airport, fire, ring } = setup();
    fire(1000, [5, 12, 0]);
    expect(run).toMatchObject({ on: true, total: 12, passed: 0, start: 1000 });
    expect(airport).toEqual([false]); // the choices go away once flying
    fire(9000, [6, 3, 7.5]);
    expect(run.passed).toBe(3);
    expect(ring).toHaveBeenCalledTimes(1);
    expect(run.start).toBe(1500); // resynced to the engine's clock
    fire(90_000, [1, 83.25, 11]);
    expect(sent).toEqual([{ t: 'score', game: 'ring_flight', time: 83.25, rings: 11, total: 12 }]);
    expect(toasts).toEqual([['finished', { time: '1:23.3', rings: 11, total: 12 }]]);
    expect(run).toMatchObject({ on: false, lastTime: 83.25, lastRings: 11 }); // kept until the board says if it was a best
    fire(95_000, [1, 60, 4]); // a finish without a start: no stale total
    expect(sent[1]).toEqual({ t: 'score', game: 'ring_flight', time: 60, rings: 4 });
  });

  it('shows and hides the airport choices, and says what happened', () => {
    const { toasts, airport, run, fire } = setup();
    fire(0, [3, 0, 0], [4, 0, 0], [3, 1, 0]);
    expect(airport).toEqual([true, false, true]);
    run.on = true;
    fire(0, [2, 0, 0], [7, 0, 0]);
    expect(run.on).toBe(false); // a crash ends the run
    expect(toasts.map(([k]) => k)).toEqual(['crash', 'noAirport']);
  });

  it('puts the ring clock away when a run is left unfinished, sending no score', () => {
    const { sent, toasts, run, fire } = setup();
    fire(0, [5, 18, 0], [6, 2, 20]);
    fire(30_000, [8, 2, 0]);
    expect(run).toMatchObject({ on: false, total: 0 });
    expect([sent, toasts]).toEqual([[], []]);
  });

  it('ignores unknown kinds and a cut-off record', () => {
    const { sent, toasts, airport, fire } = setup();
    fire(0, [9, 1, 1], [1, 5]);
    expect([sent, toasts, airport]).toEqual([[], [], []]);
  });
});
