import { describe, expect, it } from 'vitest';
import places from '../../content/paragliding.json';
import areas from '../../content/areas.json';
import { LAUNCH_SPOT, glidePlaces, glidePoints, varioTone } from '../../src/core/paraglide';

describe('paragliding', () => {
  it('counts points as the server does (engine/server/src/rules.rs has the same flights)', () => {
    expect(glidePoints(612, 134, 3.4)).toBe(93 + 60 + 13);
    expect(glidePoints(95, 0, 4000)).toBe(9);
  });

  it('hands the engine its places, which way to run and where the wind blows', () => {
    const p = glidePlaces('pokhara', ([lon, lat]) => [lon, lat]);
    expect(p).toHaveLength(9 + 2 * places.thermals.length);
    expect(p[2]).toBeCloseTo((-places.launch.facing * Math.PI) / 180);
    expect(p[6]).toBeLessThan(0); // a southerly blows north: -z
    expect(glidePlaces('kathmandu', (at) => at)).toHaveLength(0);
  });

  it('has its spot on the map', () => {
    expect(areas.quick).toContain(LAUNCH_SPOT);
  });

  it('sings higher and quicker the faster the climb', () => {
    const [slow, fast] = [varioTone(0.5), varioTone(3)];
    expect(fast[0]).toBeGreaterThan(slow[0]);
    expect(fast[1]).toBeLessThan(slow[1]);
  });
});
