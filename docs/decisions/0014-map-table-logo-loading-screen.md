# 0014: A map-table, a logo, and a loading screen into each city

- **Status:** Superseded by [0015](0015-satellite-game-map.md) before acceptance; its loading screen and logo motif carry over.
- **Date:** 2026-11-23
- **Spec:** [docs/specs/landing-page.md](../specs/landing-page.md)

## Context
The maintainer found the sky behind the map inconsistent with it, the typography and layout too basic, and the city views too close. They asked for a subtle, slightly dark world-map texture behind the map, a little zoom on the country view, a Sadak logo in Nepali, place names like a game-map poster, and, instead of exploring a city, a flight to a Google-Earth-like view of it followed by a game-style loading screen with tips.

## Decision
- **Logo:** सडक in Noto Sans Devanagari ExtraCondensed Black, built to SVG outlines by `pipeline/brand/build-logo.ts`, with the letters' headline (shirorekha) drawn as a road with a marigold centre line, because सडक means road. The road is the page's one bold motif: every progress bar is a road too.
- **Backdrop:** the world as faint dots and a light graticule on slate (`pipeline/landing-map/build-world.ts`, Natural Earth 1:110m, public domain), centred on Nepal's longitude: 18 KB. Over a city, a sky fades in behind the mountains.
- **Type:** Barlow Condensed (OFL) for titles and map names, the system face for text and Nepali. Two Latin WOFF2 files, 44 KB.
- **Names on the map:** provinces in bold capitals with a dark halo and Nepali beneath; key places smaller, skipped where they would crowd a province name.
- **Camera:** the country view zooms toward the cursor to 1.4× at most. A city flight ends 26 km south of a point 6 km north of the city, looking north; a shared relief uniform eases heights from 2.5× to 1.25× and the lens widens from 32° to 42° on the way, so city and Himalaya share the frame. Nothing moves the camera in a city.
- **Loading screen:** the city's name, a tip from `content/tips.json` every 7 seconds, and a road that fills as the flight, the city's detail and the game code arrive. Play is always enabled and waits for what is still loading.

## Consequences
- The first view is about 0.85 MB (was 0.8 MB).
- City views lose free exploration; the game itself is where cities are explored.
- Design references from other products (for example Google Earth screenshots) live in a git-ignored `refs/` folder, never in `public/`, so they are never shipped.

## Alternatives considered
- **A 3D globe behind Nepal:** more draw calls and more to load for a texture that should stay quiet.
- **Keeping full exaggeration over cities:** the Himalaya then towers out of any frame that also shows the city.
