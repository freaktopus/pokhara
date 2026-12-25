import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { buildGraph, findRoute, formatDistance, radarPoint, type RoadGraph } from '../../src/core/map';

describe('radar', () => {
  // Heading 0 faces north (-z) and grows turning left; whatever the rider faces shows at the top (-y).
  it('puts what is ahead at the top, whichever way the rider faces', () => {
    const ahead: [number, number, number][] = [
      [0, -10, 0], // facing north, a point to the north
      [-10, 0, Math.PI / 2], // facing west
      [0, 10, Math.PI], // facing south
      [10, 0, -Math.PI / 2], // facing east
    ];
    for (const [dx, dz, heading] of ahead) {
      const [x, y] = radarPoint(dx, dz, heading, 2);
      expect(x).toBeCloseTo(0);
      expect(y).toBeCloseTo(-20);
    }
  });

  it('puts what is on the right on the right', () => {
    const [x, y] = radarPoint(10, 0, 0, 1); // facing north, east is to the right
    expect(x).toBeCloseTo(10);
    expect(y).toBeCloseTo(0);
  });
});

const line = (...p: number[]) => Float32Array.from(p);
/** Metres along a route. */
const length = (r: Float64Array) => {
  let m = 0;
  for (let k = 2; k < r.length; k += 2) m += Math.hypot(r[k] - r[k - 2], r[k + 1] - r[k - 1]);
  return m;
};

describe('road graph', () => {
  const node = (g: RoadGraph, x: number, z: number) => g.links.findIndex((_, n) => Math.hypot(g.at[n * 2] - x, g.at[n * 2 + 1] - z) < 0.01);

  it('joins roads that share or nearly share a point', () => {
    const g = buildGraph([line(0, 0, 100, 0), line(101.5, 0.5, 200, 0)]); // ends 1.6 m apart
    expect(g.links).toHaveLength(3);
    expect(findRoute(g, 0, 0, 200, 0)).not.toBeNull();
  });

  it('keeps roads apart that end further than the snap', () => {
    expect(findRoute(buildGraph([line(0, 0, 100, 0), line(105, 0, 200, 0)]), 0, 0, 200, 0)).toBeNull();
  });

  it('joins a road that ends on the middle of another (a T junction)', () => {
    const g = buildGraph([line(0, 0, 200, 0), line(100, 1.5, 100, 100)]);
    expect(g.links).toHaveLength(4); // three ends and the junction
    expect(length(findRoute(g, 0, 0, 100, 100)!)).toBeCloseTo(200, 0);
  });

  it('joins roads that cross between their points', () => {
    const g = buildGraph([line(0, 0, 200, 0), line(100, -100, 100, 100)]);
    expect(g.links).toHaveLength(5); // four ends and the crossing
    expect(g.links[node(g, 100, 0)]).toHaveLength(4);
  });

  it('joins most of Pokhara into one network', () => {
    const osm = JSON.parse(readFileSync('public/landing/pokhara-osm.json', 'utf8')) as { roads: number[][] };
    const g = buildGraph(osm.roads.map((r) => Float32Array.from(r.slice(1))));
    const seen = new Uint8Array(g.links.length);
    let biggest = 0;
    for (let n = 0; n < g.links.length; n++) {
      if (seen[n]) continue;
      const stack = [n];
      seen[n] = 1;
      let size = 0;
      for (; stack.length; size++) {
        for (const m of g.links[stack.pop()!]) {
          if (!seen[m]) {
            seen[m] = 1;
            stack.push(m);
          }
        }
      }
      biggest = Math.max(biggest, size);
    }
    expect(biggest / g.links.length).toBeGreaterThan(0.9);
  });
});

describe('GPS route', () => {
  // A 3 × 3 grid of streets 100 m apart, drawn as long lines that cross at the junctions, with the middle row
  // missing its east half.
  const grid = [line(0, 0, 200, 0), line(0, 100, 100, 100), line(0, 200, 200, 200), line(0, 0, 0, 200), line(100, 0, 100, 200), line(200, 0, 200, 200)];

  it('takes the shortest way along the streets', () => {
    // Round by the z = 0 row is 360 m; by the z = 200 row, 440 m.
    const r = findRoute(buildGraph(grid), 0, 100, 200, 60)!;
    expect(length(r)).toBeCloseTo(360);
    expect(r.some((v, k) => k % 2 === 1 && v === 0)).toBe(true);
    expect([...r.slice(0, 2)]).toEqual([0, 100]);
    expect([...r.slice(-2)]).toEqual([200, 60]);
  });

  it('starts and ends on the road nearest the points given', () => {
    const r = findRoute(buildGraph(grid), 3, 40, 197, 160)!;
    expect([...r.slice(0, 2)]).toEqual([0, 40]);
    expect([...r.slice(-2)]).toEqual([200, 160]);
    expect(length(r)).toBeCloseTo(40 + 200 + 160); // up the west side, along the top, down the east side
  });

  it('goes straight along one road when both ends are on it', () => {
    expect(length(findRoute(buildGraph(grid), 20, 0, 180, 0)!)).toBeCloseTo(160);
  });

  it('returns null when no road leads there', () => {
    expect(findRoute(buildGraph([...grid, line(1000, 1000, 1100, 1000)]), 0, 0, 1050, 1000)).toBeNull();
  });
});

describe('route distance', () => {
  it('reads like a satnav', () => {
    expect(formatDistance(847)).toBe('850 m');
    expect(formatDistance(42)).toBe('40 m');
    expect(formatDistance(994)).toBe('990 m');
    expect(formatDistance(996)).toBe('1.0 km');
    expect(formatDistance(1234)).toBe('1.2 km');
    expect(formatDistance(9940)).toBe('9.9 km');
    expect(formatDistance(12_400)).toBe('12 km');
    expect(formatDistance(1500, 'मि.', 'कि.मि.')).toBe('1.5 कि.मि.');
  });
});
