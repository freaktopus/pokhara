// Checks each game city's data and tiles against their budgets (ADR 0020): node pipeline/budgets/city-tiles.mjs
// The engine (engine/game/src/city.rs) draws every house of a city as a box in big far blocks, real houses in
// mid tiles near the player and their clutter in near tiles round them. This counts, from the city's buildings,
// what that costs where it costs most, with the same tile sizes and reaches, so a denser city, smaller blocks or
// longer reaches show up here before they show up as a slow frame. It also checks the file reads back whole and
// that no house stands on a road.
import { readFileSync } from 'node:fs';
import { project } from '../../src/ui/landing/projection.ts';
import { unpackBuildings } from '../../src/core/streets.ts';

const BLOCK = 2000, MID = 384, MID_REACH = 465, NEAR = 110, NEAR_REACH = 95, SLACK = 1.12; // city.rs
const MID_MATERIALS = 10, NEAR_MATERIALS = 3, FAR_MATERIALS = 3; // far: big houses, small houses, roads
const FIXED = 14 + 15; // ground, mountains, lake, boats, sky, the player's vehicle, the shadow pass's own…
const BUDGET = {
  planeDrawCalls: 200, // from a plane every far block can be on screen, and no tile is in reach
  streetDrawCalls: 320, // every tile in reach at street level, before culling what is off screen (about half)
  farBlockTriangles: 200_000,
  midTileTriangles: 100_000, // walls, shops, parapets and roofs, estimated
  nearTileHouses: 400,
};
const landing = new URL('../../public/landing/', import.meta.url).pathname;
const manifest = JSON.parse(readFileSync(`${landing}terrain.json`, 'utf8'));
const roadHalf = (kind) => (kind <= 1 ? 4.5 : kind === 2 ? 3.5 : 2.5);
const key = (x, z, size) => `${Math.floor(x / size)},${Math.floor(z / size)}`;
const add = (m, k, v) => m.set(k, (m.get(k) ?? 0) + v);
const most = (m) => Math.max(0, ...m.values());
/** The most tiles of side `size` that come within `reach` of any one point. */
const inReach = (size, reach) => {
  let best = 0;
  for (let fx = 0; fx < 1; fx += 0.05)
    for (let fz = 0; fz < 1; fz += 0.05) {
      let n = 0;
      for (let i = -4; i <= 4; i++)
        for (let j = -4; j <= 4; j++) {
          const dx = Math.max(i - fx, fx - i - 1, 0) * size, dz = Math.max(j - fz, fz - j - 1, 0) * size;
          if (Math.hypot(dx, dz) < reach) n++;
        }
      best = Math.max(best, n);
    }
  return best;
};

let failed = false;
for (const id of Object.keys(manifest.cities)) {
  const osm = JSON.parse(readFileSync(`${landing}${id}-osm.json`, 'utf8'));
  const buildings = unpackBuildings(osm.buildings);
  const flat = (r, extra) => Array.isArray(r) && (r.length - extra) % 2 === 0 && r.length - extra >= 4 && r.every((v) => Number.isFinite(v));
  const broken = buildings.filter((b) => !flat(b, 1) || b.length < 7).length + osm.roads.filter((r) => !flat(r, 1)).length + osm.water.filter((w) => !flat(w, 0)).length;
  // The renderer tiles in metres from the DEM corner, not the OSM centre.
  const { lon, lat } = manifest.cities[id];
  const origin = project(lon[0], lat[1]);
  const [dx, dz] = project(...osm.centre).map((v, i) => (v - origin[i]) * 1000);
  const tile = (x, z, size) => key(x + dx, z + dz, size);
  const farTris = new Map(), midTris = new Map(), near = new Map();
  for (const b of buildings) {
    const n = (b.length - 1) / 2, floors = Math.max(1, Math.round((b[0] - 0.5) / 3));
    add(farTris, tile(b[1], b[2], BLOCK), 3 * n - 2); // two triangles a wall, and the roof
    add(midTris, tile(b[1], b[2], MID), n * (2 * floors + 8) + n - 2); // storeys, plinth, parapet both sides, shop boards
    add(near, tile(b[1], b[2], NEAR), 1);
  }
  // Every resampled segment owns a block at its midpoint, including road-only blocks.
  const roads = new Map();
  for (const r of osm.roads) {
    for (let i = 1; i + 3 < r.length; i += 2) {
      const x = r[i], z = r[i + 1], sx = r[i + 2] - x, sz = r[i + 3] - z;
      const n = Math.max(1, Math.ceil(Math.hypot(sx, sz) / 24));
      for (let j = 0; j < n; j++) {
        const t = (j + 0.5) / n;
        add(roads, tile(x + t * sx, z + t * sz, BLOCK), 2);
      }
    }
  }
  const blocks = new Set([...farTris.keys(), ...roads.keys()]).size;
  for (const [k, tris] of roads) add(farTris, k, tris);
  // Houses on roads: any corner on a road's asphalt (the pipeline keeps them a gap away, so none should be).
  const cell = 50, grid = new Map();
  for (const r of osm.roads)
    for (let k = 1; k + 3 < r.length; k += 2) {
      const [ax, az, bx, bz] = r.slice(k, k + 4);
      for (let i = Math.floor((Math.min(ax, bx) - 5) / cell); i <= Math.floor((Math.max(ax, bx) + 5) / cell); i++)
        for (let j = Math.floor((Math.min(az, bz) - 5) / cell); j <= Math.floor((Math.max(az, bz) + 5) / cell); j++) {
          if (!grid.has(`${i},${j}`)) grid.set(`${i},${j}`, []);
          grid.get(`${i},${j}`).push([ax, az, bx, bz, roadHalf(r[0])]);
        }
    }
  const onRoad = buildings.filter((b) => {
    for (let k = 1; k < b.length; k += 2) {
      const [px, pz] = [b[k], b[k + 1]];
      for (const [ax, az, bx, bz, half] of grid.get(key(px, pz, cell)) ?? []) {
        const [dx, dz] = [bx - ax, bz - az];
        const t = Math.max(0, Math.min(1, ((px - ax) * dx + (pz - az) * dz) / (dx * dx + dz * dz || 1)));
        if (Math.hypot(px - ax - dx * t, pz - az - dz * t) < half - 0.6) return true; // rounding to whole metres allowed
      }
    }
    return false;
  }).length;
  const rows = [
    ['records that do not read back', broken, 0],
    ['draw calls from a plane', blocks * FAR_MATERIALS + FIXED, BUDGET.planeDrawCalls],
    ['draw calls of everything in reach at street level', blocks * FAR_MATERIALS + inReach(MID, MID_REACH * SLACK) * MID_MATERIALS + inReach(NEAR, NEAR_REACH * SLACK) * NEAR_MATERIALS + FIXED, BUDGET.streetDrawCalls],
    ['triangles in the fullest far block', most(farTris), BUDGET.farBlockTriangles],
    ['triangles in the fullest mid tile (estimate)', most(midTris), BUDGET.midTileTriangles],
    ['houses in the fullest near tile', most(near), BUDGET.nearTileHouses],
    ['houses on a road', onRoad, id === 'pokhara' ? 0 : Infinity], // only Pokhara's buildings are trimmed yet
  ];
  console.log(`City tiles: ${id} (${buildings.length} houses, ${blocks} far blocks)`);
  for (const [name, value, budget] of rows) {
    const over = value > budget;
    failed ||= over;
    console.log(`${String(value).padStart(10)}  ${name} (budget ${budget})${over ? '  OVER' : ''}`);
  }
  console.log('');
}
if (failed) {
  console.error('Over budget.');
  process.exit(1);
}
