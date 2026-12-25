# 0021: Photographed surfaces and plants, downloaded with the city

- **Status:** Accepted
- **Date:** 2026-12-22
- **Amends:** [0017](0017-realistic-look-baked.md) (textures generated at load, nothing extra downloads)

## Context
Up close the city read as a game: walls, roads and paving were smooth generated noise, trees were flat green leaf discs, the ground near the eye was the satellite's 8 m pixels smeared out. Generated textures can't match the grain of real plaster, aggregate or grass, and drawing a convincing leaf by rule costs more code than it is worth.

## Decision
- **Photographs, CC0 only:** surfaces and plant models from [Poly Haven](https://polyhaven.com/license) (CC0 1.0), credited in CREDITS.md. `pipeline/textures/build-surfaces.ts` downsizes 16 surfaces to 512 px, evens out their broad light and dark so the repeat doesn't show, greys the paint-ready ones (plaster, concrete, tin, shutters, wood, bark) so a vertex colour paints them, and packs colour and relief (normal x, y, roughness) into two WebP strips. `pipeline/textures/build-foliage.ts` renders plant models in Chrome with three.js into one 4 × 4 leaf atlas (whole crowns, sprays for building crowns, bamboo, banana, grass, weeds, ferns, flowers, a potted plant), its alpha as a separate grey plane so WebP keeps colours sharp. About 3.1 MB, fetched with the city's data, never on a CPU renderer.
- **One street material:** every opaque surface of a tile (facades, shops, signs, paint, lamps, roads, kerbs, paving, photographed skins) draws with one program (`engine/game/src/street.wesl`), told apart by the vertex colour's alpha; a tile is three draw calls (standing, on the ground, leaves) instead of ten. Texture coordinates are metres, or laid flat on the ground and up the walls; normals come from the screen-space derivatives, so meshes need no tangents. Repeats are broken by the same layer at a far coarser scale.
- **Shops one can look into:** `pipeline/textures/build-shops.ts` renders eight shops (grocery, café, eatery, trekking gear, pashmina, counter, hardware, books) from Poly Haven models and shapes made in `shop-scenes.js`, lit with soft shadows: back wall, side wall and the goods at the opening. The street shader follows the eye's ray into the room, so shelves have depth without geometry. The sign over the door decides what is sold. The pictures lie under the signs in one texture, as WebGL binds few.
- **Walls by age:** a bay's number carries its wall's finish (paint, bare render, brick between columns) and age: mould tongues, scabs in old paint.
- **Lake shore:** the drawn bank's points move onto the outline, and the ground along it is kept 0.35 m above the water, so the water's edge is where physics stops.
- **Ground:** the satellite colour stays; within about 260 m of the eye it gives way to photographed grass, leaf litter, dust and grit of the same brightness, with a wet band at the lake's edge.
- **Trees by place:** shade trees, silky oaks and denser trees along streets; bananas and bamboo in yards; pines on the hills; crowns from photographed leaf sprays, lit through from behind by Bevy's diffuse transmission (whatever the sky's light is).
- **Trees at three distances** (`engine/game/src/trees.rs`): the same tree at the same spot is a trunk, boughs and sprays that turn to the eye in a near tile, one picture of a whole tree in a mid tile, and in the far blocks one spot in sixteen stands as a larger picture, so woods run to the horizon. The satellite's green says where woods are. The vertex shader (leaf_place.wesl) turns the cards, moves them in the wind and hides a picture where the tree itself stands, so nothing is rebuilt as the player moves. Edges use alpha to coverage.
- **Small plants:** grass and weeds in drifts round the player, weeds at the feet of walls, reeds and water hyacinth along Phewa's shore.
- **Night:** lamps, lit windows, open shops and signs shine by one value, `textures::Lights` (1 dusk, 0 day, 2 night). Nothing bakes the sun's direction.
- **Low:** `textures::level()` (until the quality setting lands) halves the pictures, drops grass, weeds and reeds and builds plainer trees.

## Consequences
- The city download grows by about 3.1 MB; decoding and mipmapping the pictures adds tens of milliseconds to Play.
- About 50 MB of RGBA passes through the engine's memory once at load; WebAssembly memory doesn't shrink.
- A new surface is a pipeline change plus a layer number in `textures::Skin` and street.wesl.

## Alternatives considered
- **Better generated textures:** cheaper to ship, but still read as procedural at the distances players look from.
- **Separate materials per surface:** clearer code, but each compiles its own program (~0.3 s each on a cold Iris Xe, ADR 0017) and costs draw calls.
- **Real tree models:** the CC0 trees are 40–950 MB of geometry each; their leaves as sprays on cards keep the look at a few hundred triangles a tree.
