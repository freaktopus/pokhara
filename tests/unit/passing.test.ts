import { describe, expect, it } from 'vitest';
import { impatient, reach, type Heard } from '../../src/core/passing';

const out: Heard = { level: 0, pan: 0, pitch: 1, cutoff: 0 };

describe('passing traffic', () => {
  it('puts a ride on its own side, loudest abreast, higher coming and lower going', () => {
    const at = (right: number, ahead: number, away: number) => ({ ...reach(right, 0, ahead, away, out) });
    const coming = at(3, 40, -12), abreast = at(3, 0, 0), gone = at(3, -40, 12);
    expect(abreast.pan).toBeGreaterThan(0.5);
    expect(at(-3, 0, 0).pan).toBeCloseTo(-abreast.pan);
    expect(Math.abs(coming.pan)).toBeLessThan(0.1);
    expect(abreast.level / coming.level).toBeGreaterThan(5);
    expect(coming.pitch / gone.pitch).toBeCloseTo((343 + 12) / (343 - 12), 5);
    expect(gone.cutoff).toBeLessThan(coming.cutoff); // behind is duller
    expect(at(0, 136, 0).level).toBe(0);
  });

  it('honks only at someone in the way', () => {
    expect(impatient(0, 5, 0, 0)).toBe('held');
    expect(impatient(0, 15, 9, 4)).toBe('passing');
    expect(impatient(0, 15, 9, 0)).toBe(null); // a walker standing: the driver brakes, no need
    expect(impatient(6, 5, 0, 0)).toBe(null);
    expect(impatient(0, -5, 9, 4)).toBe(null);
  });
});
