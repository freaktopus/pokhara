# Realistic Lakeside requirements (project 1 of 7)

- **Status:** Building (2026-11-26). The first step of the open-world plan ([ADR 0018](../decisions/0018-open-world-sandbox.md)); the look is decided in [ADR 0017](../decisions/0017-realistic-look-baked.md).
- **Code:** `engine/game/src/` (`sky.rs`, `city.rs`, `textures.rs`, `world.rs`), shapes in `engine/sim/src/shape.rs`, the page handoff in `src/core/game.ts`, data from `pipeline/landing-map/`.
- **Checks:** `npm run engine:test`, `npm run budget`, `tests/screenshots/landing.spec.ts` (rides into Pokhara and saves `game-pokhara.png`), `node tests/perf/views.mjs /tmp/pokhara 5210 street plane shore lane` against a production preview.

Press Play on Pokhara and you are on Lakeside Road by Phewa Lake, late in the afternoon, facing north. Real streets and houses from OpenStreetMap, painted and cluttered the way Pokhara's concrete houses are, under the real Annapurna range. It has to feel real on an everyday laptop in a browser.

## Goals

- A Pokhara local recognizes Lakeside Road and calls it real, not "a game".
- Hold the Low frame target (30 fps at 720p) on a laptop with integrated graphics and 8 GB of RAM, with headroom for traffic and people later.
- Download nothing new beyond the map data: textures and detail are generated.

## Non-goals (this step)

- Walking, other vehicles, traffic, people (steps 2–4).
- Streaming traffic and people across the whole city (step 3).
- Night, rain, a day cycle.
- A WebGPU tier.

## Requirements

- **R1** Play in Pokhara starts on Lakeside Road (content: `spawn` in `content/provinces.json`), facing north.
- **R2** Real ground from the elevation data. In Pokhara, use the satellite composite from the landing map for the pattern of forest, farms and fields, with a tiled canopy normal map and a ground shader (`ground.wesl`) that mottles woodland at crown, clump and stand scales and grades the monsoon-green fields to November. Without hardware acceleration or the composite, fall back to generated grass and earth.
- **R3** The real Annapurna range on the horizon from a wider elevation grid (`pipeline/landing-map/build-terrain.ts`, region `pokhara-skyline`), with snow on the peaks.
- **R4** Every building of the city ([ADR 0020](../decisions/0020-whole-city-buildings.md)): OpenStreetMap's, satellite footprints where it has none and row houses in real gaps along busy roads, at believable heights, as Nepali concrete houses on tiles within 465 m of the player and as boxes with windows beyond (tiny footprints culled at distance), so the city reaches the hills from the street, the hills and the plane. Near the player each house is painted walls, floor slabs, framed windows, shops with flex signboards on ground floors that face a street (most open and lit, some shuttered), a roof parapet, a black water tank on most roofs, rebar on some unfinished roofs.
- **R5** Facade detail that breaks the box: concrete sunshades over windows, and balconies on some floors of some houses.
- **R6** Roads as asphalt with dusty edges, laid on the ground; Phewa Lake with a finer mesh along the shore and ripples reflecting a sky and mountain panorama baked at spawn.
- **R7** Trees along streets and in open ground, and power poles with sagging wires along the main roads.
- **R8** Late-afternoon light: low warm sun from the west-south-west with one sharp shadow, sky light from a generated sky, haze toward the mountains, filmic tone mapping and bloom.
- **R9** Deterministic: the same city always builds the same way (AGENTS.md rule 7).
- **R10** Budgets: 30 fps at 720p on an Intel Iris Xe class GPU; engine download under 5 MB compressed; ready to ride within 5 s of Play on a fast connection.
- **R11** A map while playing: a round radar in a corner, turned so the rider's heading points up, with north marked; M opens the whole city north-up with the rider on it and pauses the ride; M or Esc closes it. Drawn from the same OpenStreetMap layers as the city (`src/core/map.ts`).

## Decided

- **Decided:** buildings, roads, lake and trees come from `pokhara-osm.json`, its buildings packed (ADR 0020); the city is built in tiles as the player moves (`city::stream`), on the main thread a few milliseconds a frame rather than in a worker (ADR 0003's worker waits for threads in the WebAssembly build).
- **Decided:** `node pipeline/landing-map/build-cover.ts` crops and grades the local level-9 imagery to the Pokhara elevation grid after `map:imagery` and `map:terrain`. Commit the resulting `public/landing/pokhara-cover.webp`; Play fetches only that image for land colour.
- **Decided:** house colours, which ground floors are shops, balconies, tanks and rebar are seeded per building index, so they repeat exactly.
