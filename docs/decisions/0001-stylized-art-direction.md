# 0001: Stylized-real art direction

- **Status:** Superseded by [0017](0017-realistic-look-baked.md)
- **Date:** 2026-11-22

## Context
The baseline is an everyday laptop with 8 GB of RAM and integrated graphics. Photorealism on that hardware looks uncanny and costs more than we can afford. The project poster (`docs/poster.png`) already shows a look that is cheap to render and instantly reads as Pokhara.

## Decision
Saptara aims for "stylized but real-feeling": real geography, real building shapes and real sound, lit like a painting. The poster is the art bible. It means gradient skies, strong silhouettes, warm rim light, haze, and glowing headlights and windows. Golden hour and night rain are the first lighting presets.

## Consequences
- Low tier can look finished, not like a downgraded version of High.
- Photo facades become optional instead of required.
- We need a short visual style guide (palette, fog, light colours) before M1 ends.

## Alternatives considered
- **Photorealism with photo facades:** expensive on Low, and needs huge amounts of contributor photos before anything looks right.
- **Fully cartoon / low-poly:** cheap, but loses the "I know this street" feeling.
