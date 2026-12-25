import { describe, expect, it } from 'vitest';
import { area, type Pt } from '../../pipeline/landing-map/osm';
import { clipHalfPlane, dedupe, density, heightOf, infill, roadGrid, roadReach, ROAD_GAP, segmentDistance, trimOffRoads, type Footprint, type Road, type Setting } from '../../pipeline/landing-map/buildings';
import { packBuildings, unpackBuildings } from '../../src/core/streets';

const box = (x: number, z: number, w: number, d: number): Pt[] => [[x, z], [x + w, z], [x + w, z + d], [x, z + d]];
const osm = (ring: Pt[], id = 1): Footprint => ({ ring, source: 'osm', id });
const sat = (ring: Pt[], id = 2): Footprint => ({ ring, source: 'satellite', id });
const plain: Setting = { density: 0.1, frontage: false, river: 30, area: 80 };
const storeys = (metres: number) => Math.round((metres - 0.5) / 3);

describe('merging satellite footprints with OpenStreetMap', () => {
  it('drops a satellite footprint that repeats a mapped building, keeps one beside it', () => {
    const kept = dedupe([osm(box(0, 0, 10, 10))], [sat(box(1, 1, 9, 9), 2), sat(box(12, 0, 8, 8), 3)]);
    expect(kept.map((b) => b.id)).toEqual([3]);
  });

  it('keeps a footprint that only touches a mapped one, and never two copies of the same satellite house', () => {
    const kept = dedupe([osm(box(0, 0, 10, 10))], [sat(box(9.5, 0, 8, 8), 2), sat(box(9.6, 0, 8, 8), 3)]);
    expect(kept.map((b) => b.id)).toEqual([2]);
  });
});

describe('keeping houses off the roads', () => {
  // A main road along z = 0; a house's far wall runs into it.
  const road: Road = { kind: 1, line: [[-100, 0], [100, 0]] };
  const reach = roadReach(1) + ROAD_GAP;

  it('cuts a house back to the edge of the road and its footpath, with a gap', () => {
    const ring = trimOffRoads(box(0, 5, 10, 12), roadGrid([road]));
    expect(ring).not.toBeNull();
    for (const p of ring!) expect(segmentDistance(p, [-100, 0], [100, 0])).toBeGreaterThanOrEqual(reach - 1e-6);
    expect(area(ring!)).toBeCloseTo(10 * (17 - reach));
  });

  it('drops a house the road runs through, and one with too little left', () => {
    expect(trimOffRoads(box(0, -5, 10, 10), roadGrid([road]))).toBeNull();
    expect(trimOffRoads(box(0, 2, 10, reach + 1), roadGrid([road]))).toBeNull();
  });

  it('leaves houses clear of the road alone', () => {
    const ring = box(0, 20, 10, 10);
    expect(trimOffRoads(ring, roadGrid([road]))).toEqual(ring);
  });

  it('clips a concave outline by a half-plane exactly', () => {
    const l: Pt[] = [[0, 0], [12, 0], [12, 5], [5, 5], [5, 14], [0, 14]];
    const cut = clipHalfPlane(l, [0, 10], [1, 10], 0, [0, 0]); // keep z ≤ 10
    expect(area(cut)).toBeCloseTo(area(l) - 5 * 4);
  });
});

describe('heights', () => {
  it('trusts plausible tags and ignores silly ones', () => {
    expect(heightOf({ ...osm(box(0, 0, 10, 10)), height: 14 }, plain)).toBe(14);
    expect(storeys(heightOf({ ...osm(box(0, 0, 10, 10)), levels: 5 }, plain))).toBe(5);
    expect(storeys(heightOf({ ...osm(box(0, 0, 10, 10)), levels: 80, id: 7 }, plain))).toBeLessThanOrEqual(3);
  });

  it('uses the satellite height where there is one', () => {
    expect(storeys(heightOf(sat(box(0, 0, 10, 10)), { ...plain, measured: 12.1 }))).toBe(4);
  });

  it('builds dense cores taller than the outskirts, and main-road frontage at least two storeys', () => {
    const many = (s: Setting) => Array.from({ length: 200 }, (_, id) => storeys(heightOf(sat(box(0, 0, 10, 10), id), s)));
    const mean = (a: number[]) => a.reduce((x, y) => x + y) / a.length;
    const core = many({ ...plain, density: 0.5 }), edge = many(plain), front = many({ ...plain, frontage: true });
    expect(Math.min(...core)).toBeGreaterThanOrEqual(3);
    expect(Math.max(...core)).toBeLessThanOrEqual(6);
    expect(Math.max(...edge)).toBeLessThanOrEqual(3);
    expect(Math.min(...front)).toBeGreaterThanOrEqual(2);
    expect(mean(core)).toBeGreaterThan(mean(edge) + 1.5);
    expect(new Set(core).size).toBeGreaterThan(2); // varied, by seed
  });

  it('is the same every run', () => {
    expect(heightOf(sat(box(0, 0, 10, 10), 42), { ...plain, density: 0.3 })).toBe(heightOf(sat(box(0, 0, 10, 10), 42), { ...plain, density: 0.3 }));
  });

  it('keeps houses by rivers low, whatever the data says', () => {
    expect(storeys(heightOf(sat(box(0, 0, 10, 10)), { ...plain, density: 0.5, measured: 15, river: 4 }))).toBe(1);
    expect(storeys(heightOf(sat(box(0, 0, 10, 10)), { ...plain, density: 0.5, measured: 15, river: 10 }))).toBe(2);
  });

  it('measures how built-up the ground around each house is', () => {
    // 10 m houses every 12 m over 360 m: about two thirds built over, the share a dense bazaar has.
    const dense = Array.from({ length: 900 }, (_, k) => box((k % 30) * 12, Math.floor(k / 30) * 12, 10, 10));
    const d = density([...dense, box(2000, 0, 10, 10)]);
    expect(d[15 * 30 + 15]).toBeGreaterThan(0.6);
    expect(d[900]).toBeLessThan(0.01);
  });
});

describe('row houses in the gaps', () => {
  const road: Road = { kind: 2, line: [[0, 0], [200, 0]] };
  const all = () => true;

  it('fills both sides of a busy road with houses that touch but never overlap, clear of the road', () => {
    const rows = infill([road], all, all, () => {}, 1);
    expect(rows.length).toBeGreaterThan(40);
    for (const side of [1, -1]) {
      const mine = rows.filter((r) => Math.sign(r.ring[2][1]) === side).map((r) => [Math.min(r.ring[0][0], r.ring[1][0]), Math.max(r.ring[0][0], r.ring[1][0])]);
      mine.sort((a, b) => a[0] - b[0]);
      for (let k = 1; k < mine.length; k++) expect(mine[k][0]).toBeGreaterThanOrEqual(mine[k - 1][1] - 1e-6);
    }
    for (const r of rows) for (const p of r.ring) expect(Math.abs(p[1])).toBeGreaterThanOrEqual(roadReach(2) + ROAD_GAP);
  });

  it('keeps clear of junctions, local lanes and wherever it isn’t wanted', () => {
    const rows = infill([road, { kind: 3, line: [[0, 50], [200, 50]] }], all, all, () => {}, 1);
    for (const r of rows) for (const p of r.ring) expect(p[0]).toBeGreaterThanOrEqual(8 - 1e-6);
    expect(infill([road], all, (ring) => ring[0][0] > 100, () => {}, 1).every((r) => r.ring[0][0] > 100)).toBe(true);
    expect(infill([road], () => false, all, () => {}, 1)).toEqual([]);
  });
});

describe('packing buildings for the download', () => {
  it('round-trips, and reads older files as they are', () => {
    const buildings = [[10, 100, -50, 108, -50, 108, -40], [7, 120, -60, 125, -60, 125, -52, 120, -52]];
    const packed = packBuildings(buildings);
    expect(packed.every((v) => Number.isInteger(v))).toBe(true);
    expect(unpackBuildings(packed)).toEqual(buildings);
    expect(unpackBuildings(buildings)).toBe(buildings);
    expect(unpackBuildings([...packed, 9, 1])).toEqual(buildings); // a short last record is left out
  });
});
