import { describe, expect, it } from 'vitest';
import { ATLAS, BOARDS, HOTELS } from '../../src/core/signs';

describe('shop signs', () => {
  // engine/game/src/city.rs reads the atlas as SIGN_COLS × SIGN_ROWS boards, the last HOTEL_SIGNS of them hotels.
  it('fill the atlas the engine reads', () => {
    expect(ATLAS).toEqual({ cols: 2, rows: 16, hotels: 8 });
    expect(BOARDS).toHaveLength(ATLAS.cols * ATLAS.rows);
    expect(BOARDS.slice(-ATLAS.hotels)).toEqual(HOTELS);
  });

  it('never repeat a name', () => {
    expect(new Set(BOARDS.map((b) => b.en)).size).toBe(BOARDS.length);
  });
});
