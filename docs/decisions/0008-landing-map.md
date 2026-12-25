# 0008: The landing page is a 2.5D province map with baked miniatures

- **Status:** Superseded by [0010](0010-satellite-landing-map.md)
- **Date:** 2026-11-22
- **Spec:** [docs/specs/landing-page.md](../specs/landing-page.md)

## Context
The first screen is a map of Nepal's 7 provinces, where hovering a province raises its landmark miniatures and clicking Pokhara or Kathmandu starts the game. It must use Nepal's official boundary, run on the Low tier laptop, work by keyboard and screen reader, and have a fallback when WebGL won't start.

## Decision
- **Boundaries:** Survey Department of Nepal data from OCHA HDX `cod-ab-npl` (CC BY-IGO), through the simplified copy in `nepali-geo-pro-max`. It follows the official 2020 map. That copy stores provinces as their districts, so `pipeline/landing-map/build-provinces.ts` merges them into one clean outline per province and the browser does no geometry work.
- **Map:** each province is a raised slab (2.5D) under a perspective camera tilted 36°. A hovered province rises 4 km and brightens.
- **Miniatures:** built in code from a few primitives each (`miniatures.ts`). Sun lighting and ground darkening are baked into vertex colours. Miniatures and the Himalaya peaks share one mesh and one draw call: a small vertex shader sinks, grows and spreads each province's miniatures from per-province uniforms. Nothing is rebuilt on hover, and no texture is used.
- **Rendering on demand:** frames run only while something animates, so an idle map costs no GPU time.
- **Labels and access:** province labels are HTML buttons placed over the map. They are the keyboard and screen-reader path, and the visible bilingual names. The canvas is hidden from assistive tech.
- **Fallback:** without WebGL, the same controller drives a flat SVG map with the same labels, hover and clicks.
- **Game hand-off:** the game is a separate chunk (`src/core/game.ts`), fetched only after a city is chosen and started during the camera move.
- **Fonts:** system fonts only. Every desktop OS ships a Devanagari face (Nirmala UI, Kohinoor Devanagari, Noto Sans Devanagari), so no font files need to download.
- **New dependencies:** `three` (already chosen in the README), `nepali-geo-pro-max` (dev only, the boundary source), and `vite`, `typescript`, `vitest`, `@playwright/test` and `@types/node` for the toolchain the README already names.

## Consequences
- The landing page is 165 kB gzipped, with 16 draw calls and about 20k triangles.
- New landmarks are new builder functions plus a line of data in `content/provinces.json`, not model files.
- Province outlines change only by rerunning `npm run map:provinces`.
- The SVG fallback has no miniatures.
- The game is a placeholder until M1, but the hand-off contract (`preloadCity`, `startCity`) is in place.

## Alternatives considered
- **OpenStreetMap boundaries:** they follow the boundary as administered on the ground, which leaves out the Kalapani area of the official 2020 map.
- **Fully 3D terrain relief:** needs elevation data and many more triangles for little gain at this zoom.
- **Hand-made GLB miniatures with a texture atlas:** better detail, but needs Blender work for every landmark and more draw calls or a bigger download. Code-built models are enough at this size.
- **SVG plus CSS transforms only:** the lightest option, but it can't make miniatures rise in 3D. It became the fallback instead.
