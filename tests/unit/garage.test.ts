import { expect, test } from 'vitest';
import { parseRide } from '../../src/core/garage';

test('a saved ride is kept only while it is on the lists', () => {
  expect(parseRide('[4,2]')).toEqual([4, 2]);
  for (const bad of [null, '', '{', '{}', '[5,5]', '[-1,1.5]', '["1",null]']) expect(parseRide(bad)).toEqual([0, 0]);
  expect(parseRide('[9,1]')).toEqual([0, 1]);
});
