import { describe, expect, it } from 'vitest';
import { readFileSync, statSync } from 'node:fs';
import { PROVINCES, provinceShapes } from '../../src/ui/landing/data';
import { contains, project, ringsArea } from '../../src/ui/landing/geo';
import { STRINGS } from '../../src/ui/landing/i18n';

const shapes = provinceShapes();

describe('map projection', () => {
  it('puts Pokhara about 142 km from Kathmandu', () => {
    const [ax, az] = project(83.9856, 28.2096);
    const [bx, bz] = project(85.324, 27.7172);
    expect(Math.hypot(ax - bx, az - bz)).toBeCloseTo(142, -1);
  });

  it('points north toward -z', () => {
    expect(project(84, 29)[1]).toBeLessThan(project(84, 28)[1]);
  });
});

describe('province data', () => {
  it('has the 7 provinces, with only Pokhara and Kathmandu playable', () => {
    expect(PROVINCES.map((p) => p.id)).toEqual(['sudurpashchim', 'karnali', 'lumbini', 'gandaki', 'bagmati', 'madhesh', 'koshi']);
    const playable = PROVINCES.filter((p) => p.city).map((p) => [p.id, p.city?.id]);
    expect(playable).toEqual([['gandaki', 'pokhara'], ['bagmati', 'kathmandu']]);
  });

  it('names and describes every province, city and landmark in Nepali and English', () => {
    for (const p of PROVINCES) {
      const texts = [p.name, p.city?.name, p.city?.about, ...p.landmarks.flatMap((l) => [l.name, l.about])];
      for (const text of texts) {
        if (!text) continue;
        expect(text.en.trim()).not.toBe('');
        expect(text.ne).toMatch(/[ऀ-ॿ]/); // Devanagari
      }
    }
  });

  it('keeps every label, city and landmark inside its own province', () => {
    PROVINCES.forEach((p, i) => {
      const spots: [string, [number, number]][] = [['label', project(...p.label)]];
      if (p.city) spots.push([p.city.id, project(...p.city.at)]);
      for (const l of p.landmarks) spots.push([l.name.en, project(...l.at)]);
      for (const [what, [x, z]] of spots) expect(contains(shapes[i], x, z), `${p.id}: ${what}`).toBe(true);
    });
  });

  it('merges each province into closed outlines that cover all its districts', () => {
    // Nepal's official area is 147,516 km² (including the 2020 map); allow for the simplified boundary.
    const total = shapes.reduce((sum, s) => sum + ringsArea(s.rings), 0);
    expect(total).toBeGreaterThan(145_000);
    expect(total).toBeLessThan(150_000);
    for (const s of shapes) expect(s.rings.length).toBeLessThan(4);
  });

  it('has outlines that never cross themselves, so they triangulate cleanly', () => {
    const side = (r: Float64Array, p: number, q: number, t: number) =>
      Math.sign((r[q] - r[p]) * (r[t + 1] - r[p + 1]) - (r[q + 1] - r[p + 1]) * (r[t] - r[p]));
    let crossings = 0; // counted, then checked once: an expect() per segment pair is millions of calls
    for (const shape of shapes) {
      for (const r of shape.rings) {
        const n = r.length;
        for (let i = 0; i < n; i += 2) {
          for (let j = i + 4; j < n; j += 2) {
            if (i === 0 && j === n - 2) continue; // neighbours across the closing point
            const a = i, b = (i + 2) % n, c = j, d = (j + 2) % n;
            if (side(r, a, b, c) * side(r, a, b, d) < 0 && side(r, c, d, a) * side(r, c, d, b) < 0) crossings++;
          }
        }
      }
    }
    expect(crossings).toBe(0);
  });

  it('follows the 2020 official map, with the Kalapani–Limpiyadhura area inside Sudurpashchim', () => {
    const [x, z] = project(80.86, 30.22); // near Gunji, west of the Kali river
    expect(contains(shapes[0], x, z)).toBe(true);
  });
});

describe('terrain files', () => {
  const manifest = JSON.parse(readFileSync('public/landing/terrain.json', 'utf8'));

  it('covers the whole country, and each city covers its centre', () => {
    const [lon0, lon1] = manifest.country.lon, [lat0, lat1] = manifest.country.lat;
    expect(lon0 < 80.05 && lon1 > 88.2 && lat0 < 26.35 && lat1 > 30.47).toBe(true);
    for (const p of PROVINCES.filter((q) => q.city)) {
      const c = manifest.cities[p.city!.id];
      expect(c.lon[0] < p.city!.at[0] && c.lon[1] > p.city!.at[0] && c.lat[0] < p.city!.at[1] && c.lat[1] > p.city!.at[1]).toBe(true);
    }
  });

  it('lists every file it names, with its real size', () => {
    const { country, cities } = manifest;
    const size = (...f: string[]) => f.reduce((s, n) => s + statSync(`public/landing/${n}`).size, 0);
    expect(country.bytes).toBe(size(country.height, country.mask, country.features, manifest.context.height));
    for (const c of Object.values(cities) as { height: string; bytes: number }[]) {
      expect(c.bytes).toBe(size(c.height));
    }
  });
});

describe('strings', () => {
  it('has every English string in Nepali too', () => {
    expect(Object.keys(STRINGS.ne).sort()).toEqual(Object.keys(STRINGS.en).sort());
    for (const value of Object.values(STRINGS.ne)) expect(value.trim()).not.toBe('');
  });
});

describe('withRetries', () => {
  it('returns on a later attempt after failures', async () => {
    const { withRetries } = await import('../../src/ui/landing/assets');
    let n = 0;
    await expect(
      withRetries(async () => {
        if (++n < 3) throw new Error('flaky');
        return 'ok';
      }),
    ).resolves.toBe('ok');
    expect(n).toBe(3);
  });
});
