# 0010: The landing page is a real satellite map

- **Status:** Superseded by [0011](0011-toy-world-landing-map.md). It superseded [0008](0008-landing-map.md).
- **Date:** 2026-11-22
- **Spec:** [docs/specs/landing-page.md](../specs/landing-page.md)

## Context
The first landing page, a low-poly province map with miniatures (ADR 0008), looked too basic. The maintainer asked for an interactive map in the spirit of Lewa House's realistic terrain map and Kode's detailed explorable map, built from real satellite imagery of each province. The minimum machine is now a laptop with 8 GB of RAM, which leaves room for it.

## Decision
- **Imagery:** EOxCloudless 2016 by EOX IT Services GmbH, the Sentinel-2 cloudless mosaic, which is CC BY 4.0 (later years are non-commercial). The required attribution is shown on the page.
- **Elevation:** Terrain Tiles on AWS Open Data (SRTM and GMTED2010 from the USGS, ETOPO1 from NOAA).
- **Pipeline:** `pipeline/landing-map/build-terrain.ts` downloads both once, reprojects them to the map projection, colour-matches the mosaic's worst seam, bakes relief shading into the imagery, and rasterizes a province mask (ids plus distance to the nearest border). `build-cities.ts` takes buildings, roads and water from OpenStreetMap for each city's core. The outputs are static files in `public/landing/`. `sharp` is added as a pipeline-only dependency for image work.
- **Rendering:** the country is one textured terrain mesh and one draw call. A single shader does the province glow, the borders, the haze outside Nepal and the aerial perspective. Each city adds a sharper terrain patch, merged buildings, roads and water.
- **Navigation:** three.js `MapControls`, which ships with three, so it adds no dependency. Flights between views, render on demand.
- **Removed:** the low-poly miniatures and the slab map (ADR 0008).

## Consequences
- The first view downloads about 4.2 MB, and each city adds 0.6 to 0.7 MB when visited. A loading screen covers the wait.
- Free imagery stops at 10 m per pixel, so city detail comes from OpenStreetMap buildings, roads and water rather than the photo.
- The 2016 mosaic has a seasonal seam at 87.2°E. Colour matching softens it, but snow cover still differs across it.
- The landing page is photographic, while the game's own art direction (ADR 0001) is unchanged.

## Alternatives considered
- **Google Photorealistic 3D Tiles:** a README non-goal, because we can't cache or redistribute them.
- **Esri, Mapbox or Bing imagery:** their terms don't allow it.
- **EOxCloudless 2018 and later:** better seams, but CC BY-NC-SA, which our asset rules don't allow (ADR 0009).
- **Keeping the stylized map:** rejected by the maintainer.
