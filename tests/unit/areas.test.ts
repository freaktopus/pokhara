import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import airports from '../../content/airports.json';
import data from '../../content/areas.json';
import boats from '../../content/boats.json';
import landmarks from '../../content/landmarks.json';
import { createJumper, findJump, loadAreas, mapAreas, quickJumps, type Jump, type JumpEngine } from '../../src/core/areas';
import { areaAt } from '../../src/core/map';
import { unpackBuildings } from '../../src/core/streets';
import { project } from '../../src/ui/landing/projection';

type Pt = [number, number];

// The city as the game builds it, in metres from its centre (x east, z south), like pipeline/landing-map/build-areas.ts.
const osm = JSON.parse(readFileSync(new URL('../../public/landing/pokhara-osm.json', import.meta.url), 'utf8')) as {
  centre: Pt;
  buildings: number[];
  roads: number[][];
  water: number[][];
};
const [cx, cz] = project(osm.centre[0], osm.centre[1]);
const local = ([lon, lat]: number[]): Pt => {
  const [x, z] = project(lon, lat);
  return [(x - cx) * 1000, (z - cz) * 1000];
};
const areas = loadAreas('pokhara', local);
const ring = (r: number[]) => ({ ring: Float32Array.from(r), name: '', label: [0, 0] as Pt });
const inRing = (r: Float32Array, [x, z]: Pt) => areaAt([{ ring: r, name: '', label: [0, 0] }], x, z) === 0;
const inside = (outline: number[][], p: Pt) => inRing(Float32Array.from(outline.flatMap(local)), p);

/** Metres from `p` to the nearest segment of the [x, z, …] lines (`from`: where the points start in each). */
function distance(lines: number[][], from: number, [x, z]: Pt): number {
  let best = Infinity;
  for (const l of lines) {
    for (let k = from; k + 3 < l.length; k += 2) {
      const [ax, az, bx, bz] = [l[k], l[k + 1], l[k + 2], l[k + 3]];
      const len = (bx - ax) ** 2 + (bz - az) ** 2 || 1;
      const t = Math.max(0, Math.min(1, ((x - ax) * (bx - ax) + (z - az) * (bz - az)) / len));
      best = Math.min(best, Math.hypot(ax + t * (bx - ax) - x, az + t * (bz - az) - z));
    }
  }
  return best;
}
const houses = unpackBuildings(osm.buildings).map((b) => b.slice(1).concat(b[1], b[2])); // closed rings
const near = (p: Pt, m: number) => houses.filter((h) => Math.abs(h[0] - p[0]) < m + 200 && Math.abs(h[1] - p[1]) < m + 200);
/** Clear of every house by `pad` metres. */
const clear = (p: Pt, pad: number) => near(p, pad).every((h) => !inRing(Float32Array.from(h), p) && distance([h], 0, p) >= pad);
const wet = (p: Pt) => osm.water.some((w) => inRing(Float32Array.from(w), p));

describe("Pokhara's areas (content/areas.json)", () => {
  it('are the real wards and airports, named in English and Nepali', () => {
    expect(areas.length).toBeGreaterThanOrEqual(10);
    expect(areas.length).toBeLessThanOrEqual(25);
    expect(new Set(areas.map((a) => a.id)).size).toBe(areas.length);
    for (const a of data.areas) {
      for (const n of [a.name, ...a.also, ...a.spots.map((s) => s.name)]) {
        expect(n.en.trim(), a.id).not.toBe('');
        expect(n.ne, a.id).toMatch(/^[\u0900-\u097F\s]+$/); // Devanagari only
      }
      expect(a.outline.length, a.id).toBeGreaterThanOrEqual(3);
    }
    expect(data._about).toContain('OpenStreetMap'); // ODbL: credited
  });

  it('spawn on a road inside the area, facing along it, clear of houses and water', () => {
    for (const a of data.areas) {
      const p = local(a.spawn.at);
      expect(inside(a.outline, p), `${a.id} spawns outside its outline`).toBe(true);
      expect(wet(p), `${a.id} spawns in the lake`).toBe(false);
      expect(clear(p, 2), `${a.id} spawns in or against a house`).toBe(true);
      if (a.ward === null) continue; // an airport's grounds: its apron
      expect(distance(osm.roads, 1, p), `${a.id} spawns off the road`).toBeLessThan(1);
      // Facing along the road: a step ahead is still on it.
      const h = (a.spawn.facing * Math.PI) / 180;
      expect(distance(osm.roads, 1, [p[0] + Math.sin(h) * 4, p[1] - Math.cos(h) * 4]), `${a.id} faces off the road`).toBeLessThan(2.5);
    }
  });

  it('hold their spots: every airport, a boat stand, every landmark on land; all clear of houses and water', () => {
    const spots = data.areas.flatMap((a) => a.spots.map((s) => ({ ...s, area: a })));
    for (const s of spots) {
      const p = local(s.at);
      expect(inside(s.area.outline, p), `${s.id} outside ${s.area.id}`).toBe(true);
      expect(wet(p), `${s.id} in the lake`).toBe(false);
      expect(clear(p, 2), `${s.id} in a house`).toBe(true);
    }
    // P works at an airport spot: it is on the airport's own grounds (engine/game/src/airport.rs `Airports::at`).
    for (const a of airports.airports) {
      const s = spots.find((s) => s.kind === 'airport' && s.area.id === `airport-${a.id}`);
      expect(s, a.id).toBeDefined();
      expect(inside(a.area, local(s!.at)), `${a.id}'s spot is off its grounds`).toBe(true);
    }
    // F works at a boat spot: a stand is within reach (engine/sim/src/boat.rs `BOARD_REACH`, 15 m).
    const stands = boats.cities.pokhara.stands.map(local);
    const boatSpots = spots.filter((s) => s.kind === 'boats');
    expect(boatSpots.length).toBeGreaterThan(0);
    for (const s of boatSpots) expect(Math.min(...stands.map((t) => Math.hypot(t[0] - local(s.at)[0], t[1] - local(s.at)[1])))).toBeLessThan(10);
    // Every landmark on land is a spot somewhere (Tal Barahi is on its island: reached by boat).
    for (const l of landmarks.landmarks.filter((l) => l.city === 'pokhara' && l.id !== 'tal-barahi')) {
      expect(spots.some((s) => s.kind === 'landmark' && s.id === l.id), l.id).toBe(true);
    }
  });

  it('turn into jumps: areas on the scooter, spots on foot, headings as the engine counts them', () => {
    const lakeside = findJump(areas, 'lakeside')!;
    expect(lakeside).toMatchObject({ kind: 'area', vehicle: 0 });
    const facing = data.areas.find((a) => a.id === 'lakeside')!.spawn.facing;
    expect(lakeside.heading).toBeCloseTo((-facing * Math.PI) / 180); // compass degrees → radians growing to the left
    expect(findJump(areas, 'lakeside:boats')).toMatchObject({ kind: 'boats', vehicle: 3 });
    // An airport's own spawn is its airport spot, on foot (no road there).
    expect(findJump(areas, 'airport-vnpk')).toBe(findJump(areas, 'airport-vnpk:airport'));
    expect(findJump(areas, 'airport-vnpk')).toMatchObject({ kind: 'airport', vehicle: 3 });
    expect(findJump(areas, 'nowhere')).toBeUndefined();
    // The quick spots all exist, Lakeside and an airport among them.
    expect(quickJumps(areas).map((j) => j.key)).toEqual(data.quick);
    expect(data.quick).toContain('lakeside');
    expect(quickJumps(areas).some((j) => j.kind === 'airport')).toBe(true);
    expect(loadAreas('kathmandu', local)).toEqual([]);
  });
});

describe('map hit-testing', () => {
  it('finds the area under a point, the smallest where they overlap, none outside', () => {
    const big = ring([0, 0, 100, 0, 100, 100, 0, 100]);
    const small = ring([40, 40, 60, 40, 60, 60, 40, 60]);
    const odd = ring([200, 0, 300, 0, 300, 100, 250, 20, 200, 100]); // a notch cut in its top
    expect(areaAt([big, small, odd], 10, 10)).toBe(0);
    expect(areaAt([big, small, odd], 50, 50)).toBe(1);
    expect(areaAt([small, big, odd], 50, 50)).toBe(0); // whatever the order
    expect(areaAt([big, small, odd], 220, 50)).toBe(2);
    expect(areaAt([big, small, odd], 250, 60)).toBe(-1); // in the notch
    expect(areaAt([big, small, odd], -5, 50)).toBe(-1);
    expect(areaAt([], 0, 0)).toBe(-1);
  });

  it("finds each of Pokhara's spawns in its own area, an airport's over the ward around it", () => {
    const shown = mapAreas(areas, 'en');
    for (const [i, a] of areas.entries()) expect(areaAt(shown, a.spawn.x, a.spawn.z), a.id).toBe(i);
    expect(shown.filter((a) => a.first).map((a) => a.name)).toEqual(['Pokhara Airport', 'Pokhara International Airport']);
    expect(mapAreas(areas, 'ne')[areas.findIndex((a) => a.id === 'lakeside')].name).toBe('लेकसाइड');
  });
});

describe('the jump', () => {
  /** An engine that puts the player down a frame after `respawn`, then builds streets for `building` frames. */
  function fakeEngine(building = 3) {
    const calls: number[][] = [];
    let state = [0, 0, 0, 0, 0, 0, 0];
    let pending: number[] | null = null;
    let left = 0;
    const m: JumpEngine & { frame(): void } = {
      respawn(...args) {
        calls.push(args);
        pending = args;
      },
      state: () => Float32Array.from(state),
      frame() {
        if (pending) {
          state = [pending[0], 1, pending[1], 0, pending[2], pending[3], 1];
          [pending, left] = [null, building];
        } else if (left && !--left) state[6] = 0;
      },
    };
    return { m, calls, state: () => state };
  }
  const jump = (key: string): Jump => findJump(areas, key)!;

  it('fades out, puts the player down, waits for the streets, fades back in', async () => {
    const { m, calls, state } = fakeEngine(4);
    const log: string[] = [];
    const j = createJumper(
      m,
      async (dark) => void log.push(dark ? 'dark' : `light at ${state()[0]}, building ${state()[6]}`),
      async () => m.frame(),
    );
    expect(await j.go(jump('lakeside'))).toBe(true);
    const l = jump('lakeside');
    expect(calls).toEqual([[l.x, l.z, l.heading, 0]]); // on the scooter
    expect(log).toEqual(['dark', `light at ${l.x}, building 0`]);
  });

  it('puts the player on foot at a spot', async () => {
    const { m, calls } = fakeEngine();
    const j = createJumper(m, async () => {}, async () => m.frame());
    await j.go(jump('lakeside:boats'));
    expect(calls[0][3]).toBe(3);
  });

  it('never runs two jumps at once, and is ready again right after', async () => {
    const { m, calls } = fakeEngine();
    const j = createJumper(m, async () => {}, async () => m.frame());
    const first = j.go(jump('lakeside'));
    expect(await j.go(jump('sarangkot'))).toBe(false); // under way
    expect(await first).toBe(true);
    expect(await j.go(jump('sarangkot'))).toBe(true);
    expect(calls).toHaveLength(2);
  });

  it('brings the light back when the engine fails', async () => {
    const log: boolean[] = [];
    const m: JumpEngine = {
      respawn() {
        throw new Error('engine down');
      },
      state: () => new Float32Array(7),
    };
    const j = createJumper(m, async (dark) => void log.push(dark), async () => {});
    await expect(j.go(jump('lakeside'))).rejects.toThrow('engine down');
    expect(log).toEqual([true, false]);
  });

  it('comes back from an engine that never answers', async () => {
    const m: JumpEngine = { respawn() {}, state: () => new Float32Array(7) };
    let frames = 0;
    const j = createJumper(m, async () => {}, async () => void frames++);
    expect(await j.go(jump('lakeside'))).toBe(true);
    expect(frames).toBeLessThan(400);
  });
});
