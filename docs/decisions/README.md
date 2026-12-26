# Decision notes (ADRs)

One short note per architecture decision, numbered in order. They explain *why* Saptara is built the way it is. See step 2 in [CONTRIBUTING.md](../../CONTRIBUTING.md) for when to write one.

| # | Decision | Status |
| --- | --- | --- |
| [0001](0001-stylized-art-direction.md) | Stylized-real art direction, poster as the art bible | Superseded by 0017 |
| [0002](0002-procedural-nepali-buildings.md) | Buildings come from Nepali style rules; photos are optional overrides | Accepted |
| [0003](0003-runtime-mesh-generation.md) | Ship compact chunk data; build meshes in the browser | Accepted |
| [0004](0004-real-mountain-skyline.md) | Real mountain skyline from the DEM instead of a painted card | Accepted |
| [0005](0005-no-physics-engine-v01.md) | No physics engine in v0.1; custom 2.5D controller | Accepted |
| [0006](0006-landmark-navigation.md) | Gameplay from rider life: landmark directions, customer calls, city events | Changed by 0018 |
| [0007](0007-tole-content-as-data.md) | Tole content is tags and overrides first, photos second | Accepted |
| [0008](0008-landing-map.md) | The landing page is a 2.5D province map with baked miniatures | Superseded by 0010 |
| [0009](0009-free-assets.md) | Assets must be free to use; credit-only licences are fine | Accepted |
| [0010](0010-satellite-landing-map.md) | The landing page is a real satellite map | Superseded by 0011 |
| [0011](0011-toy-world-landing-map.md) | The landing page is a toy world built from real data | Superseded by 0012 |
| [0012](0012-fixed-relief-landing-map.md) | The landing page is a relief model of Nepal | Superseded by 0013 |
| [0013](0013-fixed-country-explorable-cities.md) | A fixed country view, explorable cities, real land cover | Accepted |
| [0014](0014-map-table-logo-loading-screen.md) | A map-table, a logo, and a loading screen into each city | Superseded by 0015 |
| [0015](0015-satellite-game-map.md) | The landing page is a game-style satellite map | Proposed |
| [0016](0016-rust-engine-wasm.md) | The game is a Rust engine (Bevy) compiled to WebAssembly | Proposed |
| [0017](0017-realistic-look-baked.md) | A realistic look, worked out in advance, on WebGL2 | Accepted |
| [0018](0018-open-world-sandbox.md) | Saptara is a full open-world sandbox; Pokhara first | Superseded by 0024 |
| [0020](0020-whole-city-buildings.md) | The whole city's buildings, from maps and satellites, in tiles of detail | Accepted |
| [0021](0021-seven-stars.md) | One look for the page and the ride: first light, a reed pen, one press on Play | Proposed |
| [0022](0022-living-sky.md) | A living sky: the hour and the weather, through one patch of Bevy's shading | Accepted |
| [0023](0023-two-wheeler-that-leans.md) | A two-wheeler that leans, on springs, with grip to lose | Accepted |
| [0024](0024-guided-journey.md) | A guided journey through Nepal, steered by the player's choices | Superseded by 0025 |
| [0025](0025-open-world-no-longer-developed.md) | Pokhara is an open world, open source and no longer developed | Accepted |
| [0026](0026-free-hands.md) | Look anywhere, take any vehicle, and they crash | Accepted |
| [0027](0027-boats-on-the-water.md) | Boats that sit in the water, and the snow range from finer heights | Accepted |

To add one, copy [0000-template.md](0000-template.md) to the next number.
