import { readFileSync } from 'node:fs';
import { expect, test } from 'vitest';
import data from '../../content/wardrobe.json';
import { packLooks, parseLook } from '../../src/core/wardrobe';

test('a look is kept only while every part of it is on the lists', () => {
  expect(parseLook([21, 5, 6, 2, 8])).toEqual([21, 5, 6, 2, 8]);
  for (const bad of [null, {}, [], [0, 0, 0, 0], [22, 0, 0, 0, 0], [0, -1, 0, 0, 0], [0, 0, 1.5, 0, 0], ['0', 0, 0, 0, 0]]) expect(parseLook(bad)).toBeNull();
  expect([...packLooks(new Map([[7, [1, 2, 3, 0, 1]], [8, [99, 0, 0, 0, 0]]]))]).toEqual([7, 1, 2, 3, 0, 1]);
});

test('the engine has everything the wardrobe offers', () => {
  const rust = readFileSync('engine/game/src/figure.rs', 'utf8');
  const size = (name: string) => Number(new RegExp(`const ${name}: \\[\\w+; (\\d+)\\]`).exec(rust)?.[1]);
  expect(['OUTFITS', 'FACES', 'SKINS', 'HAIRS', 'COLOURS'].map(size)).toEqual([data.outfits.length, data.faces, data.skins.length, data.hairs.length, data.colours.length]);
});
