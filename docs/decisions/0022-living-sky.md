# 0022: A living sky: the hour and the weather, through one patch of Bevy's shading

- **Status:** Accepted
- **Date:** 2026-12-22
- **Changes:** [0017](0017-realistic-look-baked.md) (the sky and its haze are no longer baked once at load)

## Context
Pokhara was frozen in one late afternoon: the sky, the haze on the hills and the sun were baked in at load. We want the whole day, the night and the monsoon, the same for every player, on WebGL2, where there is no compute, one shadow cascade, and every new material costs about 0.3 s when the city first draws.

## Decision
- **The clock is the server.** `engine/sim/src/sky.rs` works out the sun, the moon, the stars' turn and a seeded, seasonal weather from the time alone (tested against published sunrises, sunsets and moon phases). Every page has the same clock, so everyone shares a sky and nothing is sent.
- **One `Light`** (`sky.rs`) holds the colours of the air for any height of the sun, matched to photographs. Exposure never changes: night's colours are what an eye used to the dark sees, so a lamp's strength is one number, day and night. Under a low sun matte surfaces get up to half as much light again as the sky shows (`eye`), as an eye opens to the shade.
- **The dome is a shader** (`sky.wesl`), one triangle behind everything. The light map for walls and water is still baked on the CPU, about a millisecond a frame, again whenever the sun has moved by half its width; between bakes its strength follows the light exactly, so no step shows.
- **Weather is a patch, not a set of materials.** `weather.rs` changes three lines of Bevy's own `pbr_functions.wesl` as it loads and appends `weather.wesl`: haze that thins with height, mist on the lake, cloud on the hills, the hills' shade climbing until only the snow is lit, wet and puddled ground, and street light. Every material gets all of it, whoever wrote it, with no new shader to compile. It also drops Bevy's fog, which looked up the shadow map a second time for every pixel.
- **The range hides and comes back.** The weather says how far cloud hides the snow peaks (`veil`); the ground's air and the dome draw the same cloud by direction alone (`range.wesl`), so a bank runs on from a peak into the sky behind it. It grows and tears open in place, with no clock in the shader, so all players see the same gap.
- **Wind and lightning come from the clock too**, for the rain's slant, the sound and the physics to read (docs/specs/shared-world.md, "Sky and weather"). A flash is a soft pulse with one weaker return and at least four seconds between strokes, well under three flashes a second.
- **Numbers travel in slots Bevy already has:** the view's fog settings and the (black) ambient light's alpha. A material says when it shines through `emissive_exposure_weight`: 0 always, `AT_NIGHT` or `BY_DAY`.
- **Street light is one texture over the whole city** (7 m a texel: how much light, and the ground's height), in the camera's slot for a matte light map, which the glossy map's roughest levels replace. The few real lights go to the nearest lamps and to headlights.

## Consequences
- A Bevy upgrade may move the patched lines; the engine then stops at start with the shader's name rather than drawing wrongly.
- The street light map takes 25 MB of graphics memory. A software renderer goes without it.
- Mist, haze and shade are per pixel; the ground's vertex colours now hold only the ground's own colour.
- A first visit opens in low, warm sun with the mountains clear, not at whatever hour it is in Nepal. The clock of a chosen hour runs on four times as fast as ours, so the evening and the lamps come within half an hour; the pill shows that clock.
- The choice in the HUD is the player's alone: two players side by side may see different hours. "Live" is the shared one.
- `weather::Level` is the one place that decides how much of this runs (0 low, 1 medium, 2 high).

## Alternatives considered
- **A cube map sky for each hour, blended:** banding, 30 MB for a day, and no stars worth looking at.
- **Our own material for everything:** a rewrite of every module's materials, and slower first frames.
- **Bevy's atmosphere:** needs compute shaders, which WebGL2 lacks.
