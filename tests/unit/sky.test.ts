import { describe, expect, it } from 'vitest';
import { HOURS, firstSky, partOfDay, readSky, weatherSeen, type SkyNow } from '../../src/core/sky';

describe('the first sky', () => {
  it('is golden hour with the mountains clear', () => {
    expect(firstSky(null)).toEqual({ hour: 'golden', air: 'clear' });
  });

  it('is the remembered choice after that, unless it makes no sense', () => {
    expect(firstSky('{"hour":"night","air":"rain"}')).toEqual({ hour: 'night', air: 'rain' });
    for (const bad of ['', '{', 'null', '7', '{"hour":"noon","air":"rain"}', '{"hour":"toString","air":"live"}']) {
      expect(firstSky(bad)).toEqual({ hour: 'golden', air: 'clear' });
    }
  });
});

describe('the list of hours', () => {
  it('marks where a chosen clock has got to', () => {
    for (const h of ['sunrise', 'day', 'golden', 'night'] as const) expect(partOfDay(HOURS[h])).toBe(h);
    expect([0, 5.4, 6, 9, 15.5, 17.7, 18, 23.9].map(partOfDay)).toEqual(['night', 'night', 'sunrise', 'day', 'golden', 'golden', 'night', 'night']);
  });
});

describe('the sky on screen', () => {
  it('says the weather there is, not the one chosen', () => {
    // The engine's CLEAR, HAZY, AFTER, DRIZZLE and RAIN (engine/sim/src/sky.rs).
    const seen = (cloud: number, haze: number, rain: number, storm = 0) => weatherSeen({ cloud, haze, rain, storm } as SkyNow);
    expect([seen(0.36, 0.1, 0), seen(0.42, 0.85, 0), seen(0.55, 0, 0), seen(0.9, 0.45, 0.28), seen(1, 0.55, 0.9, 0.7), seen(1, 0.55, 0.9)]).toEqual(['clear', 'hazy', 'clear', 'drizzle', 'storm', 'rain']);
  });

  it('names the engine\'s numbers and says how far the lightning struck', () => {
    const now = {} as SkyNow;
    expect(readSky([14, 35, 0, 1, 0.5, 0.9, 1, 1, 0.7, 3, -2, 41, 1.5, 3000, -4000], now)).toBe(now);
    expect(now).toMatchObject({ hour: 14, rain: 0.9, wet: 1, veil: 1, storm: 0.7, windX: 3, windZ: -2, strike: 41, strikeAge: 1.5, strikeDistance: 5000 });
    expect(now.strikeBearing).toBeCloseTo(Math.atan2(3, 4)); // to the north-east
  });
});
