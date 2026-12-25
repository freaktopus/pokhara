# 0011: The landing page is a toy world built from real data

- **Status:** Superseded by [0012](0012-fixed-relief-landing-map.md). It superseded [0010](0010-satellite-landing-map.md).
- **Date:** 2026-11-22
- **Spec:** [docs/specs/landing-page.md](../specs/landing-page.md)

## Context
The satellite map (ADR 0010) looked like a web map rather than a game, downloaded 4.2 MB before anything showed, and the free imagery had seams and haze. The maintainer asked for assets in the style of Kode Sports Club's site: a colourful, hand-made-looking 3D world, but derived from Nepal's real geography, and fast.

## Decision
- **No imagery.** The land is coloured in a shader from real elevation and slope: Terai field patchwork, green hills with terrace lines, teal forest, ochre alpine slopes, snow.
- **A floating island.** Nepal's real outline drops away as layered cliffs, with clouds around it in a bright sky.
- **Real features, toy style.** The 48 longest rivers, 57 lakes and the trunk and primary highways come from OpenStreetMap (`pipeline/landing-map/build-features.ts`) and draw as ribbons that stay crisp at any zoom. About 9,000 trees are placed from elevation and slope with seeded noise, so they cost no download.
- **Landmark toys** (`models.ts`): Dharahara, the stupas, pagodas, Tal Barahi and others, built from primitives with baked light. They stand big from far away and shrink toward real size as you zoom in.
- **Cities in toy colours:** OpenStreetMap buildings with pastel walls and bright roofs, white streets, turquoise water and lollipop trees.
- Everything is vertex-coloured: one shader family, nine draw calls for the country, no textures beyond the province mask.

## Consequences
- The first view downloads about 0.65 MB (was 4.2 MB), and each city 0.4 to 0.5 MB.
- No imagery licence to credit; the remaining sources are elevation (credit), boundaries (CC BY-IGO) and OpenStreetMap (ODbL).
- The look is ours to art-direct: palettes and shapes live in `style.ts`, `models.ts` and `world.ts`.

## Alternatives considered
- **Keep the satellite map:** realistic, but slow, seamy, and not what the maintainer wants.
- **Hand-modelled GLB assets:** finer detail, but heavy downloads and slow to change; code-built models are enough at this size.
