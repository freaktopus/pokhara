# 0015: The landing page is a game-style satellite map

- **Status:** Proposed, awaiting the maintainer's review on a local preview. Supersedes [0013](0013-fixed-country-explorable-cities.md) and [0014](0014-map-table-logo-loading-screen.md) once accepted.
- **Date:** 2026-11-23
- **Spec:** [docs/specs/landing-page.md](../specs/landing-page.md)

## Context
The maintainer wants the landing map to feel like a game's world map, built on real satellite imagery rather than colours made up in code: natural colours, not dark; sharp when zooming; province hover kept; clicks opening only the playable cities; thin moving clouds; a logo to match; and the whole page feeling like a map screen rather than a website with a map in it.

## Decision
- **Imagery:** the ESA WorldCover 2021 Sentinel-2 cloud-free composite (10 m, CC BY 4.0, already credited for the project). `pipeline/landing-map/build-imagery.ts` reads only the overview levels it needs from the cloud-optimised files and cuts a 512 px tile pyramid in the map's own projection: L0–L3 over the whole 2048 km square (context, with the sea filled as sea), L4–L6 over Nepal (62 m, for province views), L7–L9 only around Pokhara and Kathmandu (31, 16 and 8 m, for city views; L9 from windows of the full-resolution data). Nothing finer is made where the page can't take you. From L4 down each tile has a 65 × 65 elevation grid from Terrain Tiles. Snow and ice, which the composite leaves empty, are filled white. About 690 tiles, 31 MB; the build is incremental and retries dropped connections.
- **Rendering (`tiles.ts`):** a quadtree picks, per area, the coarsest tile whose texels aren't magnified on screen; each becomes a terrain patch with skirts. Missing tiles draw from their nearest loaded ancestor; old ones are evicted. Heights come from the country grid, a coarse context grid around it, and the cities' sharper grids. Sun shadows are baked once.
- **Look:** Nepal is the centrepiece: richer saturation and contrast and a soft warm halo along its border; the land around it in its natural colour, a little calmer and darker. Light aerial haze in the distance; the imagery covers the whole square, so no edge or fog shows. A light unsharp mask brings out the 10 m imagery's roads and ridges. Province borders, the hover glow and the names are drawn by the same shader from the province mask.
- **Interaction:** the country view frames Nepal in the space the interface leaves free, at an angle suited to the screen (phones included); it zooms in to about 1.6× and stops, and drags only as far as the zoom allows. A click on a province flies to frame it with a card; hover glows a province and a tip says what a click does; only Gandaki and Bagmati (and the two pins) open, flying to the city view and loading screen of ADR 0014.
- **Clouds:** a few faint wisps from a seamless noise texture drawn once at load, drifted by CSS above the map (no map frames), kept off the screen's edges, and only on the country view.
- **Flights:** a city click requests the destination's tiles before the camera moves, so the land sharpens as it comes down.
- **Logo:** white सडक with a dark rim and a hard shadow (to hold up over imagery), the road headline kept, and SADAK on a crimson tag.
- **Removed:** land-cover colouring and its 3D forests, the island cliffs, the 3D clouds, the dot-map backdrop.

## Addendum: the live city view (same day)
- A waving 3D Nepal flag on the north-western tip, in its own small WebGL canvas pinned to the map, so the cloth animates without redrawing the map.
- More spotlight on Nepal: brighter and warmer inside, its neighbours in shade (still in their own colours), a soft edge vignette.
- The landmark toys are gone. In a city view its famous places are lit one by one (a beam and a ring) and a page card beside each shows a photo from Wikimedia Commons (free licences with credit), its name and one line. Small cumulus clouds drift, an airliner climbs out of the city's airport and another crosses high above. The show needs every frame, so it runs only while a city's loading screen is up (and not under automated testing, unless a test asks for it with `?show`).
- The key-hint bar is gone; the credits open from an info button.

## Consequences
- The first view is about 1.2 MB; sharper imagery and terrain stream in for the province or city you choose.
- GitHub Pages hosts the 31 MB of tiles with the site.
- 10 m is the sharpest free imagery our asset rules allow; street-level detail would need commercial aerial photos.

## Alternatives considered
- **EOxCloudless 2016:** a seam at 87.2°E and hazier; later years are non-commercial.
- **One big texture:** blurry when zoomed, and slow to load.
