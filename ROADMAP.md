# Roadmap

**No further progress or upgrades will happen in this repository** ([decision 0025](docs/decisions/0025-open-world-no-longer-developed.md)). All future updates happen at **[play-nepal.vercel.app](https://play-nepal.vercel.app)**. This list stays as a record of what was built and what was left, for anyone who forks it.

## The open world

1. [ ] **Realistic Lakeside on a weak laptop** ([spec](docs/specs/realistic-lakeside.md), [ADR 0017](docs/decisions/0017-realistic-look-baked.md)): built, awaiting review
   - [x] Start on Lakeside Road, from content data
   - [x] Real Annapurna skyline from a wider elevation grid, with snow
   - [x] OpenStreetMap houses as Nepali concrete houses: painted walls, windows, shutters, parapets, sunshades, balconies, water tanks, solar heaters, rebar
   - [x] Roads with dusty shoulders, Phewa Lake, trees, power poles and wires
   - [x] Late-afternoon sun, sky light baked into cubemaps, haze, filmic tone mapping, bloom
   - [x] Shops on street-facing ground floors with flex signboards, most open and lit at dusk; leaf-card trees
   - [x] Map while playing: a radar that turns with the rider, and the whole city on M (pauses the ride)
   - [x] Pokhara's landmarks built in code at their real places and heights: Tal Barahi on its island, the World Peace Pagoda, Bindhyabasini and Sarangkot's top with its paragliders, with prayer flags in a shared wind
   - [x] Satellite ground cover, fine shore mesh, hill reflections and weathered shopfronts in Pokhara
   - [ ] Recheck whole-city performance on an 8 GB laptop: 30 fps at 720p and ready to ride within 5 s
   - [ ] Houses stop the scooter (no collision yet: it rides through walls)
   - [ ] A Pokhara local calls it real
2. [ ] On foot: walk, run, jump, get on and off the scooter
3. [ ] A living city: all of Pokhara streamed in chunks, traffic, people, dogs, cows
   - [x] Every building of Pokhara: OpenStreetMap, satellite footprints and heights, row houses in real gaps; real houses near the player, boxes with windows to the hills, built in tiles as you go
   - [x] Spawn anywhere: Pokhara's areas (its wards and airports) on the map and before a ride; a tap puts you in an area, at its airport, boat stand or landmark
4. [ ] Vehicles: cars, buses, then planes from Pokhara airport
5. Dropped: action, police and a wanted level
6. Dropped: a guided story
7. [ ] Multiplayer with a shared simulation

## Planning (done)

- [x] README with plan and design pillars
- [x] Contributor workflow, agent rules (`AGENTS.md`, `CLAUDE.md`), issue and PR templates
- [x] First decision notes (0001–0007)

## M0 Skeleton

- [x] Set the minimum machine: a laptop with 8 GB of RAM
- [x] Vite + TypeScript (strict) + Three.js project
- [x] Pin versions in `AGENTS.md`
- [x] CI: build, Vitest, budget check, Playwright, live preview
- [ ] Lint
- [ ] Rust game engine (Bevy → WebAssembly, [ADR 0016](docs/decisions/0016-rust-engine-wasm.md)): Play boots it with the city's real terrain and a rideable scooter (awaiting review)
- [ ] Core loop with fixed-step simulation and typed event bus
- [ ] Debug overlay (FPS, draw calls, triangles, memory) and URL flags
- [x] Playwright screenshot tests, attached to CI runs as artifacts

## Landing page ([spec](docs/specs/landing-page.md))

- [x] Relief-model Nepal from real elevation, with the official boundary (2020 map), rivers, lakes, highways and dense forest
- [x] Fixed country view with real land cover, baked shadows and clouds; only Pokhara and Kathmandu clickable
- [ ] Satellite game map: Sentinel-2 imagery tiles, drag and zoom, province hover, SAPTARA logo, city loading screens (awaiting review)
- [x] Drag to explore, scroll to zoom, province highlights, "Coming soon" for locked provinces
- [x] Landmark hotspots with their stories, in Nepali and English
- [x] City views of Pokhara and Kathmandu with OpenStreetMap buildings, roads and water
- [x] Play hands off to the game chunk, with error and retry
- [x] Landmark models in the city views
- [x] Flat map when WebGL won't start
- [ ] Native speaker review of the Nepali text
- [ ] Holds the Low tier frame target on an 8 GB laptop
- [ ] Replace the city placeholder with the real city (M1)

## M1 The poster shot

- [x] Pick the Pokhara origin and the first Lakeside road
- [ ] Pipeline: OSM extract → chunk binary format (footprints, heights, roads)
- [x] Nepali concrete house style rules (box, colour, windows, shutters, rooftop tanks, rebar)
- [x] Per-vertex AO in the mesh builder
- [x] Terrain from the DEM and Phewa Lake
- [x] Real Annapurna skyline mesh from the DEM
- [x] Golden hour lighting preset and post pass
- [ ] Screenshot matches the poster; a Pokhara local recognizes it

## M2 Ride it

- [ ] Terrain height and footprint collision queries
- [ ] Scooter controller (arcade, weighty): leans, two springs, grip by surface ([ADR 0023](docs/decisions/0023-two-wheeler-that-leans.md), awaiting review)
- [ ] Follow camera with shake and speed-based FOV: one arm for every ride, held out of house walls (awaiting review)
- [x] Engine, horn and ambient audio
- [ ] Night rain preset with wet roads
- [ ] 30 fps at 720p on the reference laptop

## M3 Lakeside district

- [ ] Chunk streaming and mesh-build worker
- [x] Chunk budget script in CI (`pipeline/budgets/city-tiles.mjs`)
- [ ] Lane graph from OSM and AI traffic
- [ ] Pedestrians, dogs and cows
- [x] Minimap

## M4 First playable

- [ ] Delivery mission with landmark directions
- [ ] Customer calls on the in-game phone
- [ ] Ride-hail pickup
- [ ] Drone-view exploration (instead of on-foot play)
- [ ] Load-shedding nights
- [ ] HUD, Nepali and English UI
- [ ] Auto tier detection
- [ ] Public browser demo

## M5 Kathmandu slice

- [ ] Newari brick building style rules
- [ ] Choose the first Kathmandu area (still open; Thamel to Basantapur is one candidate)
- [ ] That area streamed and drivable, within budgets

## Later

- Tole editor in the browser
- On-foot play
- Tempos, microbuses, taxis
- Monsoon flooding, bandhs, petrol queues
- Multiplayer
- WebGPU Ultra tier
