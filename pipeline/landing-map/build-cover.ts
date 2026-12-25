// node pipeline/landing-map/build-cover.ts after map:imagery and map:terrain.
// One north-up albedo map in the DEM's exact extent, not a runtime tile loader.
import assert from 'node:assert/strict';
import sharp from 'sharp';
import { project } from '../../src/ui/landing/projection.ts';
import terrain from '../../public/landing/terrain.json' with { type: 'json' };
import tiles from '../../public/landing/tiles.json' with { type: 'json' };

const { lon, lat } = terrain.cities.pokhara;
const level = 9;
const step = tiles.span / 2 ** level;
const pixel = (x: number, z: number) => project(x, z).map((v, i) => Math.round(((v - tiles.origin[i]) / step) * tiles.tile));
const [x0, z0] = pixel(lon[0], lat[1]);
const [x1, z1] = pixel(lon[1], lat[0]);
const tile = (v: number) => Math.floor(v / tiles.tile);
const width = x1 - x0, height = z1 - z0;
const rgb = Buffer.alloc(width * height * 3);
for (let j = tile(z0); j <= tile(z1 - 1); j++) {
  for (let i = tile(x0); i <= tile(x1 - 1); i++) {
    const name = `${i}_${j}`;
    assert(tiles.levels[level].includes(name), `Missing cover tile ${name}`);
    const { data, info } = await sharp(`public/landing/tiles/${level}/${name}.webp`).removeAlpha().raw().toBuffer({ resolveWithObject: true });
    assert.deepEqual([info.width, info.height, info.channels], [tiles.tile, tiles.tile, 3]);
    const dx = i * tiles.tile - x0, dz = j * tiles.tile - z0;
    const left = Math.max(0, -dx), right = Math.min(tiles.tile, width - dx);
    for (let row = Math.max(0, -dz); row < Math.min(tiles.tile, height - dz); row++) {
      data.copy(rgb, ((row + dz) * width + dx + left) * 3, (row * tiles.tile + left) * 3, (row * tiles.tile + right) * 3);
    }
  }
}

// Remove the composite's grey veil. Preserve the actual boundaries of fields,
// settlements and woodland; bias green-dominant pixels toward broadleaf canopy.
let seed = 2021;
for (let i = 0; i < rgb.length; i += 3) {
  const [r, g, b] = [rgb[i], rgb[i + 1], rgb[i + 2]];
  const leaf = Math.min(1, Math.max(0, (g - r + 3) / 17));
  // One source pixel spans about 8 m. Dapple the darker stands at crown
  // scale so they retain contrast once the normal map fades into its mips.
  seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
  const crown = leaf * Math.min(1, Math.max(0, (129 - g) / 48)) * (seed / 2 ** 32 - 0.5);
  const tone = (v: number) => Math.min(255, Math.max(22, (1.22 * v - 20) * (1 + crown * 0.34)));
  rgb[i] = tone(r - 16 * leaf);
  rgb[i + 1] = tone(g - 5 * leaf);
  rgb[i + 2] = tone(b - 9 * leaf);
}
const result = await sharp(rgb, { raw: { width, height, channels: 3 } })
  .resize(2048, 2048, { fit: 'fill' })
  .sharpen({ sigma: 1.3, m1: 0.65, m2: 0.8 })
  .webp({ quality: 76, effort: 5 })
  .toFile('public/landing/pokhara-cover.webp');
console.log('Pokhara ground cover:', result.size, 'bytes');
