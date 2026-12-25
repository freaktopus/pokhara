# How it is built

The plan the game was built to, kept as history: parts of it were changed later (see [decisions](decisions/)).

## Target hardware and quality tiers

**Reference machine (Low tier baseline):** a laptop with 8 GB of RAM is the minimum for now, running a current desktop browser. Support for lower specs comes later.

The game runs a short benchmark at startup to pick a tier. The player can always override it.

| Tier | Who it's for | Frame target | What's on |
| --- | --- | --- | --- |
| **Low** (baseline) | 8 GB RAM laptops, including integrated GPUs | 30 fps at 720p (render scale can drop) | Box buildings with per-vertex AO, procedural windows, fog plus real mountain skyline, mirrored-skyline lake reflection, blob shadows, one post pass (tonemap, LUT, vignette, FXAA), dynamic resolution |
| **Medium** | Typical laptops | 60 fps at 1080p (goal) | Low, plus balcony and rooftop geometry, one real-time sun shadow cascade, longer draw distance, more traffic and crowds |
| **High** | Gaming laptops, desktops | 60 fps at 1080p+ | Medium, plus SSAO, bloom, cascaded shadows, screen-space reflections on wet roads, denser clutter |
| **Ultra** | High-end GPUs | Best effort | High, plus temporal AA, volumetric fog, dense crowds. A WebGPU path may live here later |

## Tech stack

Every version gets pinned in [AGENTS.md](../AGENTS.md) during M0. Agents write better code when they're told exactly which version they're targeting.

| Area | Choice | Why |
| --- | --- | --- |
| Language | Rust for the game, TypeScript (strict) for the landing page and the pipeline | Rust gives the simulation and mesh building native speed and no garbage-collector pauses in the browser; types keep AI-written modules honest at their boundaries ([ADR 0016](decisions/0016-rust-engine-wasm.md)) |
| Game engine | Bevy, compiled to WebAssembly with wasm-bindgen | A full engine (ECS, renderer, input, audio) in Rust; the game downloads only after a city is chosen ([ADR 0016](decisions/0016-rust-engine-wasm.md)) |
| Build / dev server | Vite | Fast, simple, static output |
| Rendering | Bevy on WebGL2 in the game; Three.js (`WebGLRenderer`) for the landing map | WebGL2 runs on old laptops. WebGPU is revisited later for Ultra |
| Post-processing | `postprocessing` (pmndrs) | Mature effect stack for `WebGLRenderer`, with effects merged into few passes |
| Physics | Custom 2.5D controller in Rust (`engine/sim`): terrain heightmap + building-footprint collision | The world is extruded footprints on terrain, so a full physics engine isn't needed yet. Rapier comes later if crashes need it ([ADR 0005](decisions/0005-no-physics-engine-v01.md)) |
| Mesh building | Rust systems in the engine, on the player's machine | Turns compact chunk data into meshes at the right detail for the tier ([ADR 0003](decisions/0003-runtime-mesh-generation.md), [ADR 0016](decisions/0016-rust-engine-wasm.md)) |
| Audio | Bevy audio in the game; Web Audio on the landing page | Spatial horns, bells and engines at almost no cost |
| Fonts | System fonts | Every desktop OS has a Devanagari face, so no font files need to download |
| Chunk format | Compact binary (footprints, heights, style seeds, roads, lanes) | About 20 KB per chunk instead of MBs of meshes |
| Landmark models | glTF / GLB with Meshopt, KTX2 textures | Only for hand-made hero landmarks |
| Pipeline | Node + TypeScript scripts | Agents and CI can run the whole pipeline. No Blender needed |
| Map data | OpenStreetMap extracts (Geofabrik / Overpass) | Open, editable, good coverage of Kathmandu Valley and Pokhara |
| Landing map | Sentinel-2 satellite imagery (ESA WorldCover 2021) on real terrain, streamed as tiles | Game-style map: drag, zoom, hover provinces, click a playable city ([ADR 0015](decisions/0015-satellite-game-map.md)) |
| Terrain and skyline | Copernicus GLO-30 DEM | Free 30 m elevation for the lake, the hills and the real Annapurna skyline ([ADR 0004](decisions/0004-real-mountain-skyline.md)) |
| Tests | `cargo test` (game logic), Vitest (unit), Playwright (screenshots, perf captures) | Lets agents see their own output |
| Hosting | Static site + CDN for chunk files [TBD: provider] | No server needed for single-player |
| Multiplayer (later) | Colyseus | Not in v0.1 |

## Architecture

Two halves: an **offline pipeline** that turns open data into compact chunk files, and a **runtime** in the browser that streams those chunks around the player and builds their meshes.

### Runtime modules

```mermaid
flowchart TB
  CDN[(Chunk files + manifest on CDN)] --> WORLD
  CORE["core<br/>loop, settings, quality tier, event bus"]
  WORLD["world<br/>chunk streaming, mesh-build worker, LOD, floating origin"]
  BUILD["buildings<br/>house style rules: footprint + seed -> mesh"]
  RENDER["render<br/>materials, lighting, post chain, dynamic resolution"]
  PHYS["physics<br/>heightmap, footprint collision"]
  ACTORS["vehicles + player<br/>scooter, camera rig"]
  TRAFFIC["traffic + crowds<br/>lane graph AI, instanced people"]
  MISSIONS["missions<br/>deliveries, landmark directions, calls"]
  EVENTS["city events<br/>load-shedding, monsoon, bandh"]
  AUDIO["audio<br/>zone ambience, positional emitters"]
  UI["ui<br/>HUD, minimap, phone, menus, i18n"]
  DEBUG["debug<br/>URL flags, stats overlay, perf hooks"]

  CORE --> WORLD
  WORLD --> BUILD
  WORLD --> RENDER
  WORLD --> PHYS
  WORLD --> TRAFFIC
  ACTORS --> PHYS
  ACTORS --> RENDER
  TRAFFIC --> PHYS
  MISSIONS --> UI
  EVENTS --> RENDER
  EVENTS --> TRAFFIC
  ACTORS --> AUDIO
  TRAFFIC --> AUDIO
  DEBUG -.-> CORE
```

| Module | Owns | Talks to others through |
| --- | --- | --- |
| `core` | Fixed-step loop (simulation at 60 Hz, render as fast as allowed), clock, settings, tier detection, typed event bus | Events and a small service registry |
| `world` | Grid of chunks around the player, load/unload, mesh-build worker, LOD swaps, floating-origin rebasing, memory budget | `chunk:loaded` / `chunk:unloaded` events |
| `buildings` | House style rules (Nepali concrete house first, Newari brick later), per-vertex AO, tier-based detail | Pure functions called from the worker |
| `render` | Renderer setup, facade / window / wet-road materials, sun and sky, skyline, per-tier post chain, dynamic resolution | Reads scene graph, listens to tier changes |
| `physics` | Terrain height queries, footprint collision, raycasts | Fed by `world` and `vehicles` |
| `vehicles` / `player` | Scooter controller first, follow camera with shake and speed-based FOV, input | Physics queries, camera events |
| `traffic` | AI vehicles on each chunk's lane graph, instanced pedestrians, cows and dogs, simple rules (yield, honk, overtake) | Lane graph data from chunks |
| `missions` | Data-driven jobs (delivery, ride-hail pickup), landmark directions, customer calls, timers, rewards | Events and UI |
| `events` | City-wide events: load-shedding zones at night, monsoon flooding, bandh road closures, petrol queues | Events only |
| `audio` | Ambient beds per zone (lakeside, market, temple), positional horns, bells and engines | Listens to actor and zone events |
| `ui` | Landing map (`ui/landing`), HUD (speed, minimap from OSM, mission marker), in-game phone, menus, settings, Nepali and English text | Events only |
| `debug` | `?spawn=lakeside&time=night&tier=low` style flags, FPS / draw calls / triangles / memory overlay, hooks for Playwright | Read-only access to everything |

**Coordinates:** 1 unit = 1 m, Y-up. Each city has a local origin, and the game rebases the world near the player to avoid float jitter. Pokhara origin: [TBD: lat/lon near Lakeside].

### Data flow for one chunk

1. `world` sees the player near a chunk edge and requests the neighbors from the manifest.
2. The loader fetches the chunk's binary file (footprints, heights, style seeds, roads, lane graph, audio zones, spawn points).
3. The mesh-build worker runs the `buildings` rules at the current tier's detail and returns merged meshes.
4. `render` adds the meshes, `physics` adds the footprints, and `traffic` registers the lane graph.
5. Chunks behind the player drop to lower detail, then unload once the memory budget needs the space.

## World and content pipeline

```mermaid
flowchart LR
  OSM[OSM extract] --> GEN[Chunk generator]
  DEM[Copernicus DEM] --> GEN
  DEM --> SKY[Skyline mesh]
  TOLE["content/cities/*/toles/*<br/>tags, overrides, photos, missions"] --> GEN
  GEN --> CHECK[Budget check]
  SKY --> CHECK
  CHECK --> OUT[("Chunks + manifest")]
```

- **Cities:** Pokhara first, starting with Lakeside. Kathmandu comes next; which area goes first is still open (Thamel to Basantapur is one candidate).
- **Chunks:** a square grid, about 200 m per cell to start (tune after profiling). Each chunk is one compact binary file.
- **Buildings:** OSM footprints, with heights from `height` / `building:levels` tags or sensible defaults. Style rules turn each footprint and a seed into a recognizable Nepali house: painted concrete, balconies, shop shutters, rooftop water tanks and solar heaters, rebar on the unfinished top floor. Tole overrides set the real colour, shop type and sign text. ([ADR 0002](decisions/0002-procedural-nepali-buildings.md))
- **Roads and water:** road meshes and lane graphs from OSM ways, Phewa Lake from water polygons, terrain from the DEM.
- **Skyline:** a low-detail distant mesh of the real Annapurna range from the DEM, so Machhapuchhre sits exactly where it really is.
- **Hero landmarks** (Tal Barahi, Basantapur Durbar Square and so on) are built by hand over time as separate GLB models.
- **The details that say "Nepal":** Devanagari shop signs with invented names, tangled power lines, prayer flags, tempos and microbuses, dust, potholes, street dogs, cows and honking.

## The realism illusion stack

Realism comes from cheap tricks layered together. Listed roughly by payoff:

1. **Art direction and lighting presets:** golden hour and night rain first, painted the way the poster is. Both hide flaws well. A full day cycle comes later.
2. **Style rules for Nepali buildings,** so every street has the right shapes, colours and rooftop clutter.
3. **Fog and haze in front of the real mountain skyline.** These hide LOD changes and sell scale.
4. **Per-vertex AO** computed while building meshes. Nearly free.
5. **Procedural windows** with interior mapping: a shader fakes rooms behind the glass, with no interior geometry.
6. **Wet roads at night** using cubemap reflections and puddle decals on Low, and screen-space reflections on High.
7. **Decals and imperfection:** grime, posters, cracks and sagging wires. Nothing is perfectly straight.
8. **Motion:** flags and laundry moved by a vertex shader, instanced crowds and traffic, dust particles.
9. **Sound:** zone ambience plus positional horns, bells, engines and vendors.
10. **Camera feel:** subtle shake, a wider FOV at speed, motion blur on High.
11. **Dynamic resolution** so weak GPUs hold their frame rate.

## Gameplay v0.1

> Replaced on 2026-12-22 by the guided journey ([ADR 0024](decisions/0024-guided-journey.md)). What follows is the earlier plan, kept for its history.

The tone is still open. Whatever it becomes: no violence or chaos at temples, stupas or other religious sites.

- Spawn in Lakeside, Pokhara, on a scooter.
- **Drone view:** switch to a camera drone and fly over the city to explore it. It takes the place of on-foot play in v0.1.
- Ride with arcade-leaning handling that still feels weighty.
- A handful of AI vehicles, pedestrians, dogs and cows follow the lane graph.
- **Missions:** food or parcel delivery and a ride-hail pickup. There are no street addresses: directions come as landmarks ("past the temple, the blue gate, ask at the tea shop").
- **The customer calls you** on the in-game phone while you ride. Their mood and your tip depend on how late you are.
- **Night with load-shedding:** whole areas go dark, lit only by headlights and shop inverters.
- Switch between golden hour and night rain.
- **HUD:** speed, minimap, mission marker, phone. UI in Nepali and English.
- Settings saved locally. No accounts, no backend.

On-foot play, more vehicles (tempo, microbus, taxi), monsoon flooding, bandhs and Kathmandu come after v0.1.

## Performance budgets and CI

The numbers below are **starting guesses**. Replace them after the first profiling pass on the reference machine.

| Budget (Low tier) | Starting guess | Checked by |
| --- | --- | --- |
| Frame time on reference laptop | 33 ms (30 fps) at 720p | Manual weekly run + Playwright perf capture |
| Draw calls per frame | [TBD, start at 300] | Debug overlay, perf capture |
| Draw calls per chunk | [TBD, start at 20] | Budget script (CI) |
| Triangles per chunk (Low detail) | [TBD, start at 60k] | Budget script (CI) |
| Chunk file size | [TBD, start at 50 KB] | Budget script (CI) |
| Download before first playable | [TBD, start at 20 MB] | Build script (CI) |
| Per-frame allocations in hot paths | Zero | Code review + profiler |

**CI checks budgets, not fps.** Triangle counts, draw calls and file sizes come out the same on every run, but fps in CI depends on the machine. Every pull request runs:

- unit tests (Vitest)
- the chunk budget script, which fails the PR if any chunk goes over
- Playwright screenshots at fixed spots (`?spawn=…&time=…&tier=low`), attached to the PR so reviewers and agents can see the change

## Repo layout

```
saptara/
├── AGENTS.md                 # rules every AI agent follows (CLAUDE.md points here)
├── CONTRIBUTING.md           # how work moves from idea to merged PR
├── ROADMAP.md                # milestones with live checklists
├── CREDITS.md                # every third-party asset and its license
├── README.md
├── .github/                  # issue and PR templates
├── engine/                   # the game: Rust, compiled to WebAssembly (ADR 0016)
│   ├── sim/                  # game logic with no engine: scooter, terrain heights (cargo test)
│   └── game/                 # the Bevy app: world, rendering, input; exports boot/load_city/pause/resume
├── src/                      # the page (Vite + TypeScript)
│   ├── core/                 # game.ts: downloads the engine on Play and hands it a canvas
│   └── ui/                   # the landing page
├── pipeline/                 # offline tools: OSM + DEM -> chunks
│   ├── landing-map/          # landing page data: province outlines, terrain, rivers, lakes, highways, city detail
│   ├── extract/
│   ├── generate/
│   ├── skyline/
│   └── budgets/
├── content/
│   └── cities/
│       ├── pokhara/
│       │   ├── city.json     # origin, bounds, defaults
│       │   └── toles/
│       │       └── lakeside/ # tags, overrides, photos, missions for one area
│       └── kathmandu/
├── tests/
│   ├── unit/
│   ├── screenshots/
│   └── perf/
└── docs/
    ├── specs/                # what a feature must do, with numbered requirements
    ├── decisions/            # one short note per architecture decision (ADR)
    └── devlog/               # short dated notes on what changed and what's next
```
