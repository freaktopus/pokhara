import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import AREAS from '../../content/areas.json';
import {
  AGAIN, BACK, CAST, FAST, GREET, NAMASTE, NAMED, NEWCOMER, PASS, PAUSE, REMARKS, SAID, createChatter, createFigures, createPicker, gesture, partOfDay, type Tag,
} from '../../src/core/characters';
import { unpackBuildings } from '../../src/core/streets';
import { HOST } from '../../src/core/host';
import { LINES } from '../../src/core/voices';
import { project } from '../../src/ui/landing/projection';

const TAGS: Tag[] = ['hello', 'first', 'next', 'hint', 'secret', 'tease', 'idle', 'fast', 'land', 'wave', 'win', 'lose', 'game:momo', 'game:baghchal', 'game:kite'];

describe('content/characters.json', () => {
  it('has a cast in Pokhara, each with a name, a place and a voice', () => {
    expect(CAST.length).toBeGreaterThanOrEqual(10);
    expect(new Set(CAST.map((c) => c.id)).size).toBe(CAST.length);
    const all = AREAS.areas.flatMap((a) => a.outline as [number, number][]);
    const [w, e] = [Math.min(...all.map((p) => p[0])), Math.max(...all.map((p) => p[0]))];
    const [s, n] = [Math.min(...all.map((p) => p[1])), Math.max(...all.map((p) => p[1]))];
    for (const c of CAST) {
      expect(c.name.en && c.name.ne).toBeTruthy();
      expect(c.at[0] > w && c.at[0] < e && c.at[1] > s && c.at[1] < n, c.id).toBe(true);
      expect(c.facing).toBeGreaterThanOrEqual(0);
      expect(c.facing).toBeLessThan(360);
    }
  });

  it('has short, unique lines in both languages with a file each, and no stray files', () => {
    expect(new Set(SAID.map((l) => l.id)).size).toBe(SAID.length);
    let bytes = 0;
    for (const l of SAID) {
      expect(CAST.some((c) => c.id === l.who), l.id).toBe(true);
      expect(TAGS, l.id).toContain(l.tag);
      expect([undefined, 'morning', 'evening', 'night']).toContain(l.when);
      expect(l.ne).toMatch(/^[\u0900-\u097f\u200d\s,.!?…]+$/); // the voice reads Devanagari only
      expect(l.ne.length).toBeLessThan(60);
      expect(l.en).toBeTruthy();
      const file = `public/voices/${l.id}.mp3`;
      expect(existsSync(file), file).toBe(!l.silent);
      if (!l.silent) bytes += statSync(file).size;
    }
    expect(bytes).toBeLessThan(2 * 1024 * 1024);
    const known = new Set([...SAID.filter((l) => !l.silent), ...LINES, ...HOST].map((l) => `${l.id}.mp3`));
    expect(readdirSync('public/voices').filter((f) => !known.has(f))).toEqual([]);
  });

  it('gives everyone the kinds of line they need at any hour', () => {
    for (const c of CAST)
      for (const tag of ['hello', 'first', 'hint', 'tease', 'idle', 'fast', 'wave', 'win', 'lose'] as Tag[])
        expect(SAID.some((l) => l.who === c.id && l.tag === tag && !l.when), `${c.id} ${tag}`).toBe(true);
    for (const tag of ['game:momo', 'game:baghchal', 'game:kite']) expect(SAID.filter((l) => l.tag === tag).length).toBeGreaterThanOrEqual(3);
  });
});

describe('which line is said', () => {
  const HEARD = SAID.map((l) => ({ ...l, silent: undefined })); // whichever recordings exist today

  it('is never a silent one from somebody who has a voice', () => {
    const lines = SAID.filter((l) => l.who === 'maya').map((l) => ({ ...l, tag: 'hint' as Tag, when: undefined }));
    const pick = createPicker(1, [...lines, { ...lines[0], id: 'mute', silent: true }]);
    for (let i = 0; i < 40; i++) expect(pick('maya', 'hint', i * AGAIN)?.id).not.toBe('mute');
  });

  it('is the same for a seed, goes through all that fit before repeating, and never repeats soon', () => {
    const run = (seed: number) => {
      const pick = createPicker(seed, HEARD);
      return Array.from({ length: 9 }, (_, i) => pick('khadga', 'game:baghchal', i * AGAIN)!.id);
    };
    expect(run(1)).toEqual(run(1));
    expect(new Set(run(1).slice(0, 4)).size).toBe(4);
    const pick = createPicker(1, HEARD);
    expect(pick('harka', 'fast', 0)).toBeDefined();
    expect(pick('harka', 'fast', AGAIN - 1)).toBeUndefined();
    expect(pick('harka', 'fast', AGAIN)).toBeDefined();
    expect(pick('nobody', 'fast', 0)).toBeUndefined();
  });

  it('greets by the time of day', () => {
    expect([2, 6, 12, 18, 22].map(partOfDay)).toEqual(['night', 'morning', undefined, 'evening', 'night']);
    expect(createPicker(1, HEARD)('shanta', 'hello', 0, 'night')!.id).toBe('shanta-hello-4');
    for (let seed = 0; seed < 20; seed++) expect(createPicker(seed, HEARD)('shanta', 'hello', 0)!.when).toBeUndefined();
  });
});

describe('when a character speaks up', () => {
  const stay = (c: ReturnType<typeof createChatter>, from: number, to: number) => {
    const said: [number, Tag][] = [];
    for (let t = from; t < to; t += 0.1) {
      const tag = c.take(t, 0, 5, 0, false);
      if (tag) said.push([t, tag]);
    }
    return said;
  };

  it('greets once, makes a few spaced remarks, then lets the player be until they come back', () => {
    const c = createChatter(4);
    const said = stay(c, 0, 600);
    expect(said[0][1]).toBe('hello');
    expect(said).toHaveLength(1 + REMARKS);
    for (let k = 1; k < said.length; k++) {
      expect(said[k][0] - said[k - 1][0]).toBeGreaterThanOrEqual(PAUSE[0]);
      expect(said[k][0] - said[k - 1][0]).toBeLessThanOrEqual(PAUSE[1] + 0.2);
    }
    expect(stay(c, 600 + BACK / 2, 602 + BACK / 2)).toEqual([]);
    expect(stay(c, 610 + 2 * BACK, 611 + 2 * BACK).map((s) => s[1])).toEqual(['hello']);
  });

  it('tells a newcomer whom to meet next, right after the welcome', () => {
    expect(stay(createChatter(4, true), 0, 100).map((s) => s[1]).slice(0, 3)).toEqual(['hello', 'first', 'next']);
  });

  it('has its newcomer line only in the first minutes, once', () => {
    expect(stay(createChatter(4, true), 0, 200).filter((s) => s[1] === 'first')).toHaveLength(1);
    expect(stay(createChatter(4, true), NEWCOMER, NEWCOMER + 200).some((s) => s[1] === 'first')).toBe(false);
    expect(stay(createChatter(4), 0, 200).some((s) => s[1] === 'first')).toBe(false);
  });

  it('shouts after a fast rider, not after a runner, and not again at once', () => {
    const c = createChatter(4);
    expect(c.take(0, 0, PASS - 1, FAST + 1, false)).toBeUndefined();
    expect(c.take(1, 0, PASS - 1, FAST + 1, true)).toBe('fast');
    expect(c.take(2, 0, PASS - 1, FAST + 1, true)).toBeUndefined();
    expect(c.take(3, 0, PASS + 1, 0, false)).toBeUndefined();
    expect(c.take(3, -1, Infinity, 0, false)).toBeUndefined();
    expect(c.take(3, 1, GREET + 1, 0, false)).toBeUndefined();
  });
});

describe('the figures', () => {
  const engine = () => {
    const m = {
      sent: new Float32Array(0) as Float32Array,
      set_rides() {},
      set_others: (r: Float32Array) => void (m.sent = r),
      others_on_screen: () => new Float32Array([7, 10, 20, 1, NAMED + 200 + CAST[2].look, 30, 40, 1]),
      set_emote() {},
      take_events: () => new Float32Array(0),
      choose_flight() {},
    };
    return m;
  };
  const places = CAST.map((_, i): [number, number] => [i * 100, 0]);

  it('stand among the other players, whoever sends those, and keep their name tags to themselves', () => {
    const m = engine();
    const f = createFigures(m, places);
    expect(m.sent.length).toBe(CAST.length * 8);
    f.engine.set_others(new Float32Array([7, 1, 2, 3, 0, 3, 0, 0]));
    expect(m.sent.length).toBe((CAST.length + 1) * 8);
    expect(m.sent[0]).toBe(7);
    expect(Array.from(m.sent.subarray(8, 16))).toEqual([NAMED + CAST[0].look, 0, 0, 0, Math.fround((-CAST[0].facing * Math.PI) / 180), 3, 0, 0]);
    expect(Array.from(f.engine.others_on_screen()).filter((_, k) => k % 4 === 3)).toEqual([1, 0]);
    expect(Array.from(f.heads.subarray(6, 9))).toEqual([30, 40, 1]);
  });

  it('turn to the player they talk to, with their hands, and back again', () => {
    const m = engine();
    const f = createFigures(m, places);
    let t = 0;
    const facing = () => m.sent[8 + 4];
    for (let k = 0; k < 60; k++) f.turn((t += 100), 1, 100, 10, NAMASTE); // the player stands south of the second one
    expect(Math.abs(Math.sin(facing()))).toBeLessThan(0.05);
    expect(Math.cos(facing())).toBeLessThan(-0.99); // facing +z, the south
    expect(m.sent[8 + 7]).toBe(NAMASTE);
    for (let k = 0; k < 60; k++) f.turn((t += 100), -1, 100, 10, 0);
    expect(Math.cos(facing() + (CAST[1].facing * Math.PI) / 180)).toBeGreaterThan(0.99);
    expect(m.sent[8 + 7]).toBe(0);
  });

  it('join their palms for a namaste', () => {
    expect(gesture({ tag: 'hello', ne: 'नमस्ते!' })).toBe(NAMASTE);
    expect(gesture({ tag: 'idle', ne: 'ताल उही।' })).toBe(0);
  });

  it('look like people the engine has, and stand clear of traffic, walls and water', { timeout: 30_000 }, () => {
    const rs = readFileSync('engine/game/src/avatars.rs', 'utf8') + readFileSync('engine/game/src/figure.rs', 'utf8');
    expect(rs).toContain('const NAMED: u32 = 10_000_000;');
    const looks = Number(rs.match(/const LOOKS: usize = (\d\d);/)![1]);
    const osm = JSON.parse(readFileSync('public/landing/pokhara-osm.json', 'utf8')) as { centre: [number, number]; roads: number[][]; buildings: number[]; water: number[][] };
    const [cx, cz] = project(...osm.centre);
    const closed = (ring: number[]) => [...ring, ring[0], ring[1]];
    const houses = unpackBuildings(osm.buildings).map((b) => closed(b.slice(1)));
    /** Metres from (x, z) to a line, or 0 inside it if it is a ring. */
    const distance = (line: number[], x: number, z: number, ring: boolean) => {
      let best = Infinity, inside = false;
      for (let k = 0; k + 3 < line.length; k += 2) {
        const ax = line[k], az = line[k + 1], bx = line[k + 2], bz = line[k + 3], dx = bx - ax, dz = bz - az;
        const t = Math.min(1, Math.max(0, ((x - ax) * dx + (z - az) * dz) / (dx * dx + dz * dz || 1)));
        best = Math.min(best, Math.hypot(ax + t * dx - x, az + t * dz - z));
        if (az > z !== bz > z && x < ax + ((z - az) / dz) * dx) inside = !inside;
      }
      return ring && inside ? 0 : best;
    };
    for (const c of CAST) {
      expect(c.look).toBeLessThan(looks);
      const [kx, kz] = project(...c.at), x = (kx - cx) * 1000, z = (kz - cz) * 1000;
      // Half the asphalt (engine/sim/src/traffic.rs half_width), and a step.
      for (const [kind, ...line] of osm.roads) expect(distance(line, x, z, false), `${c.id}: road`).toBeGreaterThan(({ 1: 4.5, 2: 3.5 }[kind] ?? 2.5) + 1);
      expect(Math.min(...houses.map((h) => distance(h, x, z, true))), `${c.id}: wall`).toBeGreaterThan(0.8);
      expect(Math.min(...osm.water.map((w) => distance(closed(w), x, z, true))), `${c.id}: water`).toBeGreaterThan(1.5);
    }
  });
});
