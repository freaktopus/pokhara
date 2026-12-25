import { describe, expect, it } from 'vitest';
import { loadAreas } from '../../src/core/areas';
import { contours, tint } from '../../src/core/chart';
import { findNames, fold, mapPlaces } from '../../src/core/places';

describe('the chart', () => {
  it('draws one closed ring round a hill for each height', () => {
    // A 3 × 3 grid 100 m apart, one peak of 250 m in the middle.
    const lines = contours({ metres: Float32Array.from([0, 0, 0, 0, 250, 0, 0, 0, 0]), columns: 3, rows: 3, size: [200, 200] }, 100);
    const ends = new Map<string, number>();
    for (let k = 0; k < lines.length; k += 2) {
      const key = `${lines[k].toFixed(2)},${lines[k + 1].toFixed(2)}`;
      ends.set(key, (ends.get(key) ?? 0) + 1);
    }
    expect(lines.length / 4).toBeGreaterThanOrEqual(8); // two rings
    expect([...ends.values()].every((n) => n === 2), 'every end meets another').toBe(true);
    expect(lines.slice(0, 2).every((v) => v >= 0 && v <= 200)).toBe(true);
  });

  it('keeps flat ground clean and lights the slope that faces the light', () => {
    const grey = (c: number[]) => c[0] * 0.3 + c[1] * 0.6 + c[2] * 0.1;
    expect(tint(780, 0)).toEqual([241, 233, 216]);
    expect(grey(tint(1000, 1))).toBeGreaterThan(grey(tint(1000, 0)));
    expect(grey(tint(1000, -1))).toBeLessThan(grey(tint(1000, 0)));
  });
});

describe('finding a place', () => {
  const at = (p: [number, number]): [number, number] => [(p[0] - 83.9) * 98000, (28.29 - p[1]) * 110570];
  const places = (found: string[] = []) => mapPlaces('pokhara', 'en', loadAreas('pokhara', at), at, new Set(found));

  it('forgives the ways a Nepali name is spelt', () => {
    expect(fold('Sarangkot')).toBe(fold('sarankot'));
    expect(fold('Phewa')).toBe(fold('fewa'));
    expect(fold('Damside')).toBe(fold('dam side'));
    const all = [{ names: ['Lakeside', 'लेकसाइड'] }, { names: ['Sarangkot', 'सराङकोट'] }, { names: ['Old Lakeside'] }];
    expect(findNames('lake', all).map((e) => e.names[0])).toEqual(['Lakeside', 'Old Lakeside']);
    expect(findNames('सराङ', all)).toHaveLength(1);
    expect(findNames('nowhere', all)).toHaveLength(0);
    expect(findNames(' ', all)).toHaveLength(3);
  });

  it('marks every game with the sign for games', () => {
    expect(places().filter((p) => p.sign === 'game').map((p) => p.jump?.key)).toEqual(['lakeside:baghchal', 'lakeside:changa']);
  });

  it('gives a passport place its name only once it is found', () => {
    const before = places().filter((p) => p.sign === 'hidden').length;
    expect(places().some((p) => p.name === 'Old Bazaar' || /museum/i.test(p.name))).toBe(false);
    const after = places(['gurkha-museum']);
    expect(after.filter((p) => p.sign === 'hidden')).toHaveLength(before - 1);
    expect(after.find((p) => p.sign === 'stamp')?.name).toMatch(/Gurkha/);
  });
});
