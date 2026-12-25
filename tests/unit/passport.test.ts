import { existsSync, readFileSync } from 'node:fs';
import { describe, expect, it, vi } from 'vitest';
import {
  ARRIVAL, GROUND, MOMENTS, PAGES, PASSPORT_KEY, PLACES, bearing, connectPassport, createPassport, createWatcher, distance, groundOf, invitations, toGround,
} from '../../src/core/passport';
import { INKS, STAMPS, edgeSvg, stampSvg } from '../../src/core/stamps';
import boats from '../../content/boats.json';
import type { Net } from '../../src/core/net';

const memory = () => {
  const m = new Map<string, string>();
  return { getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => void m.set(k, v), m };
};
const stands = boats.cities.pokhara.stands.flatMap((s) => toGround(s as [number, number]));

/** A player to move about: `go` steps the watcher at 10 Hz. State: x, y, z, speed, heading, vehicle. */
function player(vehicle = 0, y = 900) {
  const got: string[] = [];
  const w = createWatcher({ stands, height: () => 800, onLake: () => true }, (id) => void (got.includes(id) || got.push(id)));
  const s = [5000, y, 5000, 0, 0, vehicle];
  const go = (seconds: number, change: (t: number) => Partial<Record<'x' | 'y' | 'z' | 'v' | 'h' | 'vehicle', number>> = () => ({})) => {
    for (let k = 1; k <= Math.round(seconds * 10); k++) {
      const c = change(k / 10);
      const at = [c.x ?? s[0], c.y ?? s[1], c.z ?? s[2], c.v ?? s[3], c.h ?? s[4], c.vehicle ?? s[5]];
      at.forEach((v, i) => (s[i] = v));
      w.update(s, 0.1);
    }
  };
  /** Put down beside a place, then a short way travelled into it. */
  const visit = (id: string) => {
    const [x, z] = groundOf(id);
    go(0.1, () => ({ x: x + 40, z }));
    go(3, (t) => ({ x: x + 40 - t * 10, z, v: 10 }));
    go(2, () => ({ v: 0 }));
  };
  return { got, w, s, go, visit };
}

describe('the content', () => {
  const all = [ARRIVAL, ...PLACES, ...MOMENTS];
  it('draws every stamp once, each with its own outline', () => {
    expect(new Set(all.map((e) => e.id)).size).toBe(all.length);
    expect(Object.keys(STAMPS).sort()).toEqual(all.map((e) => e.id).sort());
    expect(new Set(Object.values(STAMPS).map((a) => a.edge)).size).toBe(all.length);
    for (const e of all) {
      expect(stampSvg(e.id, e.name, 1, '22 DEC 2026'), e.id).not.toMatch(/undefined|NaN/);
      expect(edgeSvg(e.id)).toContain('<path');
      expect(INKS[STAMPS[e.id].ink]).toBeTruthy();
    }
  });

  it('says everything in both languages, and names its sources', () => {
    for (const e of [...PLACES, ...MOMENTS]) for (const t of [e.name, e.lure, e.fact]) {
      expect(t.en.length, e.id).toBeGreaterThan(3);
      expect(t.ne, e.id).toMatch(/[\u0900-\u097f]/);
    }
    expect(PLACES.length).toBeGreaterThanOrEqual(30);
    const raw = JSON.parse(readFileSync('content/passport.json', 'utf8')) as { places: { id: string; sources: string[] }[] };
    for (const p of raw.places) for (const s of p.sources) expect(s, p.id).toMatch(/^https:\/\//);
    // A riddle never gives the name away.
    for (const p of PLACES) expect(p.lure.en.toLowerCase(), p.id).not.toContain(p.name.en.toLowerCase());
  });

  it('puts every place on a page, inside its edges, and on the ground the game loads', () => {
    for (const p of PLACES) {
      expect(PAGES.some((g) => g.id === p.page), p.id).toBe(true);
      const [w, h] = STAMPS[p.id].size.map((v) => (v * 0.18) / 2);
      expect(p.spot[0] - w, p.id).toBeGreaterThan(-1);
      expect(p.spot[0] + w, p.id).toBeLessThan(101);
      expect(p.spot[1] + h, p.id).toBeLessThan(134);
    }
    if (existsSync('public/landing/terrain.json')) {
      const city = JSON.parse(readFileSync('public/landing/terrain.json', 'utf8')).cities.pokhara as { lon: number[]; lat: number[] };
      expect(GROUND).toEqual([city.lon[0], city.lat[1]]); // the server measures from here too
      for (const p of PLACES) expect(p.at[0] > city.lon[0] && p.at[0] < city.lon[1] && p.at[1] > city.lat[0] && p.at[1] < city.lat[1], p.id).toBe(true);
    }
  });
});

describe('places', () => {
  it('stamps whoever comes, and not whoever is put down there', () => {
    const p = player();
    p.visit('old-bazaar');
    expect(p.got).toEqual(['old-bazaar']);
    const q = player();
    const [x, z] = groundOf('old-bazaar');
    q.go(10, () => ({ x, z }));
    expect(q.got).toEqual([]);
  });

  it('counts from the air only at an airport, once down and slow', () => {
    const p = player(2);
    p.visit('stadium');
    expect(p.got).toEqual([]);
    p.visit('airport-old');
    expect(p.got).toEqual(['airport-old']);
    const over = player(2);
    const [x, z] = groundOf('airport-old');
    over.go(6, (t) => ({ x: x - 150 + t * 50, z, v: 50 }));
    expect(over.got).toEqual([]);
  });

  it('keeps the paraglider’s two for the paraglider', () => {
    const p = player();
    p.visit('wing-launch');
    expect(p.got).not.toContain('wing-launch');
    const q = player(5, 1500);
    q.visit('wing-launch');
    expect(q.got).toEqual(['wing-launch']);
  });

  it('invites to the nearest places without a stamp, from different pages', () => {
    const [x, z] = groundOf('barahi-ghat');
    expect(invitations(new Map(), x, z, 1)[0].id).toBe('barahi-ghat');
    const three = invitations(new Map([['barahi-ghat', 1]]), x, z, 3);
    expect(new Set(three.map((p) => p.page)).size).toBe(3);
    expect(three.map((p) => distance(p.id, x, z))).toEqual(three.map((p) => distance(p.id, x, z)).sort((a, b) => a - b));
    expect(invitations(new Map(PLACES.map((p) => [p.id, 1])), x, z, 3)).toEqual([]);
    expect(bearing('sarangkot', ...toGround([83.9487114, 28.2]))).toBeCloseTo(0); // due north
  });
});

describe('moments', () => {
  const circle = (id: string, r: number, seconds: number, way: 1 | -1) => (t: number) => {
    const [x, z] = groundOf(id);
    const a = (way * 2 * Math.PI * t) / seconds;
    return { x: x + r * Math.cos(a), z: z + r * Math.sin(a), v: 3 };
  };
  it('goes round the island clockwise by boat, and not the other way', () => {
    const p = player(4);
    p.go(32, circle('tal-barahi', 90, 30, 1));
    expect(p.got).toContain('island-kora');
    const q = player(4);
    q.go(70, circle('tal-barahi', 90, 30, -1));
    expect(q.got).not.toContain('island-kora');
    const walk = player(3);
    walk.go(32, circle('peace-pagoda', 40, 30, 1));
    expect(walk.got).toContain('pagoda-kora');
  });

  it('sees the mountain in the water once the boat is still and faces it', () => {
    const p = player(4);
    const [x, z] = groundOf('tal-barahi');
    p.go(6, () => ({ x: x - 200, z, h: Math.PI / 2 }));
    expect(p.got).not.toContain('mirror');
    p.go(6, () => ({ h: 0 }));
    expect(p.got).toContain('mirror');
  });

  it('crosses the lake and visits all four ghats in one trip', () => {
    const p = player(4);
    for (let k = 0; k < stands.length; k += 2) p.go(0.2, () => ({ x: stands[k] - 20, z: stands[k + 1] }));
    expect(p.got).not.toContain('four-ghats'); // put down at each: no trip
    const q = player(4);
    const legs = [...stands, ...groundOf('far-shore')];
    let [x, z] = legs;
    q.go(0.1, () => ({ x, z }));
    for (let k = 2; k < legs.length; k += 2) {
      const [ax, az] = [x, z];
      const s = Math.hypot(legs[k] - x, legs[k + 1] - z) / 25;
      q.go(s, (t) => ({ x: (x = ax + ((legs[k] - ax) * t) / s), z: (z = az + ((legs[k + 1] - az) * t) / s), v: 25 }));
    }
    expect(q.got).toEqual(expect.arrayContaining(['four-ghats', 'crossing']));
  });

  const land = (sink: number, ride = false) => {
    const p = player(2, 800);
    if (ride) p.w.flight(2);
    p.go(4, (t) => ({ y: 800 + t * 10, v: 40 }));
    p.go(40 / sink + 1, (t) => ({ y: Math.max(800, 840 - t * sink), v: 30 }));
    p.go(2, () => ({ y: 800, v: 0 }));
    return p.got;
  };
  it('knows a soft landing from a hard one, and from somebody else’s', () => {
    expect(land(0.7)).toContain('soft-landing');
    expect(land(3)).not.toContain('soft-landing');
    expect(land(0.7, true)).not.toContain('soft-landing');
  });

  it('flies low over the lake, and climbs from it to the ridge', () => {
    const p = player(2, 840);
    p.go(6, (t) => ({ y: 810, x: 5000 + t * 40, v: 40 }));
    expect(p.got).toContain('kingfisher');
    const q = player(0, 806);
    q.go(1);
    q.go(80, (t) => ({ y: 806 + t * 9, x: 5000 + t * 10, v: 10 }));
    expect(q.got).toContain('long-climb');
    const dropped = player(0, 806);
    dropped.go(1);
    dropped.go(3, () => ({ y: 1590, x: 2000 }));
    expect(dropped.got).not.toContain('long-climb');
  });

  it('notices a minute of nothing, three hops, good manners and every ring', () => {
    const p = player(3, 1500);
    p.go(55);
    expect(p.got).toEqual([]);
    p.go(7);
    expect(p.got).toEqual(['still-minute']);
    const q = player(3, 810);
    q.visit('chipledhunga');
    for (let k = 0; k < 3; k++) q.go(1, (t) => ({ y: 810 + Math.max(0, 1 - ((t - 0.4) / 0.3) ** 2) }));
    expect(q.got).toContain('slippery-jump');
    q.w.emote(2);
    expect(q.got).not.toContain('namaste');
    q.visit('bindhyabasini');
    q.w.emote(2);
    expect(q.got).toContain('namaste');
    q.w.events([5, 18, 0]);
    expect(q.w.events([1, 140, 17])).toEqual([17, 140]);
    expect(q.got).not.toContain('all-rings');
    q.w.events([5, 18, 0, 1, 150, 18]);
    expect(q.got).toContain('all-rings');
  });

  it('waves back: near enough, soon enough, whoever starts', () => {
    const wave = (dx: number) => [7, 5000 + dx, 900, 5000, 0, 3, 0, 1];
    const p = player(3);
    p.go(0.2);
    p.w.emote(1);
    p.w.others(wave(300));
    expect(p.got).toEqual([]);
    p.w.others(wave(10));
    expect(p.got).toEqual(['wave-back']);
    const q = player(3);
    q.go(0.2);
    q.w.others(wave(10));
    q.go(20);
    q.w.emote(1);
    expect(q.got).toEqual([]);
  });
});

describe('the passport', () => {
  it('keeps what it has, over a reload and a broken record', () => {
    const store = memory();
    const p = createPassport(store);
    expect(p.give('hemja', 100)).toBe(true);
    expect(p.give('hemja', 200)).toBe(false);
    expect(p.give('atlantis', 100)).toBe(false);
    p.flew(12, 90);
    p.flew(10, 50);
    const q = createPassport(store);
    expect([...q.stamps]).toEqual([['hemja', 100]]);
    expect(q.best).toEqual([12, 90]);
    store.setItem(PASSPORT_KEY, '{oops');
    expect(createPassport(store).stamps.size).toBe(0);
    expect(createPassport(null).give('hemja', 1)).toBe(true);
  });

  it('merges with the server without losing a stamp, and keeps two children’s books apart', () => {
    const store = memory();
    const p = createPassport(store);
    p.give('hemja', 100);
    p.signedIn('Asha'); // played alone, then signed in: it's hers
    p.merge([['hemja', 50, true], ['kahun', 70, false], ['atlantis', 1, false], 'junk'], [18, 140]);
    expect([...p.stamps]).toEqual([['hemja', 50], ['kahun', 70]]);
    expect(p.best).toEqual([18, 140]);
    p.signedIn('Bikash');
    expect(p.stamps.size).toBe(0);
    p.give('sarangkot', 90);
    p.signedIn('Asha');
    expect([...p.stamps.keys()]).toEqual(['hemja', 'kahun']);
  });

  it('loses nothing with the game open in two tabs, or signed in as two children', () => {
    const store = memory();
    const a = createPassport(store), b = createPassport(store);
    a.give('hemja', 100);
    b.give('kahun', 200);
    a.flew(9, 80);
    expect([...createPassport(store).stamps.keys()].sort()).toEqual(['hemja', 'kahun']);
    a.signedIn('Asha');
    b.signedIn('Bikash'); // the other tab was never hers, so what it holds is his too
    a.give('sarangkot', 300);
    b.give('hemja', 400);
    a.give('matepani', 500);
    const asha = createPassport(store);
    asha.signedIn('Asha');
    for (const id of ['hemja', 'kahun', 'sarangkot', 'matepani']) expect(asha.stamps.has(id), id).toBe(true);
    asha.signedIn('Bikash');
    expect(asha.stamps.has('kahun')).toBe(true);
    expect(asha.stamps.has('sarangkot')).toBe(false);
  });

  it('asks the server once for each stamp it has not paid', () => {
    const handlers: Record<string, (m: never) => void> = {};
    const send = vi.fn();
    const got: [string, number][] = [];
    const net = { me: null as object | null, world: 'phewa', send, on: (t: string, f: (m: never) => void) => ((handlers[t] = f), () => {}) } as unknown as Net;
    const p = createPassport(memory());
    p.give('hemja', 100);
    const link = connectPassport(net, p, () => {}, (id, n) => got.push([id, n]));
    handlers.welcome({ name: 'Asha' } as never);
    expect(send).toHaveBeenLastCalledWith({ t: 'passport', stamps: [['hemja', 100]] });
    handlers.passport({ stamps: [['hemja', 100, false], ['kahun', 70, true]] } as never);
    send.mockClear();
    link.claim('hemja'); // earned alone, visited again: it pays now
    link.claim('hemja');
    link.claim('kahun');
    expect(send.mock.calls).toEqual([[{ t: 'stamp', stamp: 'hemja' }]]);
    handlers.stamped({ stamp: 'hemja' } as never);
    handlers.rupees({ total: 20, delta: 20, why: 'stamp' } as never);
    handlers.rupees({ total: 80, delta: 60, why: 'ring_flight' } as never);
    expect(got).toEqual([['hemja', 20]]);
  });
});
