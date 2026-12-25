# 0012: The landing page is a relief model of Nepal

- **Status:** Superseded by [0013](0013-fixed-country-explorable-cities.md). It superseded [0011](0011-toy-world-landing-map.md).
- **Date:** 2026-11-22
- **Spec:** [docs/specs/landing-page.md](../specs/landing-page.md)

## Context
The toy world (ADR 0011) was fast, but the maintainer found it too cartoonish: bright colours, puffy clouds, oversized landmark toys, and province chips and copy that looked generic. They asked for more realistic colours, faster rendering, a fixed 3D view, province names set into the map itself, denser trees, and only Pokhara and Kathmandu clickable.

## Decision
- **Fixed camera.** No pan, zoom or turn; the camera only flies into a city and back. `MapControls` is removed. A still view renders once and then stays idle.
- **Natural colours.** Muted hypsometric palette (farmland, hill forest, conifers, alpine grass, rock, snow), a low afternoon sun with sky fill, earth-coloured base walls, slate-blue rivers, pale highways, a soft overcast sky.
- **Province names on the land.** A canvas texture (English capitals, Nepali beneath) drawn on the terrain's own geometry over the forest, at low opacity with a faint outline. It costs one draw call and no download.
- **Denser, cheaper trees.** About 45,000 trees at a few triangles each (a 5-sided cone or a 20-face blob), in two instanced draws.
- **No clouds; landmark models only in the city views.**
- **Cities in real colours:** whitewashed and painted walls, some brick, concrete and tin roofs, grey streets.
- **Interface:** masthead top left, a "Choose a city" panel bottom left that the city card replaces, small dark pin labels. No province chips, no hover.

## Amendment (same day)
The fixed camera was rejected once seen: the maintainer asked for the map to be interactive again. `MapControls` (drag, zoom toward the cursor, a little tilt), the "Whole country" button and the province hover glow are back, the glow now in warm light instead of the province colours. Everything else here stands. The names fade out as you zoom in close, and trees are skipped in the city views.

## Consequences
- The first view still downloads about 0.64 MB.
- The home view draws 8 calls, and only while something moves.
- Locked-province messages and landmark hotspots are gone from the landing page; the province list remains for screen readers.

## Alternatives considered
- **Province chips with a calmer style:** still HTML floating over the map, which the maintainer rejected.
- **3D text meshes:** more geometry and a font file to download; a texture on the terrain does the same job for free.
