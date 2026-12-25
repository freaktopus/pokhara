import { describe, expect, it } from 'vitest';
import boats from '../../content/boats.json';
import { ATLAS, boatPlaces } from '../../src/core/boats';

describe('Phewa boats', () => {
  // engine/game/src/boats.rs reads NAME_COLS × NAME_ROWS cells: NAMES boat names, then the booth's board.
  it('fill the atlas the engine reads', () => {
    expect(ATLAS).toMatchObject({ cols: 2, rows: 5 });
    expect(boats.names).toHaveLength(8);
    expect(new Set(boats.names).size).toBe(boats.names.length);
  });

  it('hand the engine stands in the ground’s metres', () => {
    const shift = ([lon, lat]: [number, number]): [number, number] => [lon * 10, lat * 10];
    const p = boatPlaces('pokhara', shift);
    expect(p).toHaveLength(boats.cities.pokhara.stands.length * 2);
    expect(Array.from(p.slice(0, 2))).toEqual([Math.fround(83.955453 * 10), Math.fround(28.207954 * 10)]);
    expect(boatPlaces('kathmandu', shift)).toEqual(new Float32Array(0));
  });
});
