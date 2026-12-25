import { describe, expect, it } from 'vitest';
import { createSlowWatch, LEVELS, pixelCap, quality } from '../../src/core/quality';
import { QUALITY_TEXT } from '../../src/core/quality-ui';

describe('quality', () => {
  it('is High until the player picks another, on any device', () => {
    expect(quality.level).toBe('high');
    expect(quality.engine).toBe(2);
    quality.set('low');
    expect(quality.engine).toBe(0);
    quality.set('high');
  });

  it('caps a phone at two pixels per CSS pixel on High', () => {
    expect(LEVELS.map(pixelCap)).toEqual([2, 1.5, 1]);
  });

  it('has every word in both languages', () => {
    expect(Object.keys(QUALITY_TEXT.ne)).toEqual(Object.keys(QUALITY_TEXT.en));
  });
});

describe('the slow note', () => {
  it('waits for a long slow spell', () => {
    const watch = createSlowWatch(5);
    const spell = (ms: number, seconds: number) => Array.from({ length: Math.ceil((seconds * 1000) / ms) }, () => watch(ms)).some(Boolean);
    expect(spell(70, 4)).toBe(false);
    expect(spell(20, 2)).toBe(false); // recovered: start over
    expect(spell(70, 4)).toBe(false);
    expect(spell(70, 3)).toBe(true);
  });
});
