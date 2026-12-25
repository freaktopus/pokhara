# 0013: A fixed country view, explorable cities, real land cover

- **Status:** Accepted (asked for by the maintainer). Supersedes [0012](0012-fixed-relief-landing-map.md).
- **Date:** 2026-11-23
- **Spec:** [docs/specs/landing-page.md](../specs/landing-page.md)

## Context
The relief map (ADR 0012) was realistic but felt empty and didn't feel like Nepal. The maintainer pointed to Arnis, which builds a whole world from real map data, and asked for the same derive-it-from-data approach with realistic rendering. They also asked for Nepal's own colours, clouds and filler, a fixed map where only a click animates, and zoom only inside the playable cities. Since nobody can zoom to an arbitrary place any more, the budget that zooming used to need can go into the one country view everyone sees.

## Decision
- **Camera:** the country view is fixed. A click on Pokhara or Kathmandu flies in; inside a city, `MapControls` allow pan, zoom and a little tilt within 6 km of its centre. The flight keeps the city in view by moving the look-at point in step with the zoom.
- **Land cover:** ESA WorldCover 2021 (10 m, CC BY 4.0), reduced by `pipeline/landing-map/build-landcover.ts` to one 1024 px WebP of tree, cropland and built-up shares (160 KB). It decides the land's colours (Terai mustard and paddy, hill terraces, forest by altitude, brick-and-tin villages) and where the 60,000 trees stand. `geotiff` reads only the 150 m overviews of the cloud-optimised tiles, so the pipeline downloads tens of megabytes, not gigabytes.
- **Spent on the country view:** sun shadows baked per vertex at load, so the Himalaya casts long afternoon shadows at no frame cost; soft billboard cloud banks below the peaks, with their shadows on the land; up to 2× pixel ratio.
- **Saved:** landmark models only in and around the two cities; no province hover; trees, names, clouds and cloud shadows skipped in city views, which render at up to 1.25× pixel ratio.
- **Nepal's colours:** the flag's crimson and blue, marigold, lokta-paper panels, a prayer-flag strip under the name and a dhaka-weave band on the panels.

## Consequences
- The first view downloads about 0.8 MB (was 0.64 MB). Load spends some extra milliseconds baking shadows.
- Most of Nepal can't be seen up close on the landing page. That is the point: the country view is one picture, made as good as we can.

## Alternatives considered
- **OpenStreetMap land use for the whole country:** patchy outside the cities, and far bigger to download and process than WorldCover.
- **Real-time shadow maps:** cost every frame; a fixed view only needs them once, so baking is enough.
