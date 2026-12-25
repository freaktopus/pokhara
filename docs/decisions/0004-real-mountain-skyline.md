# 0004: Real mountain skyline from the DEM

- **Status:** Accepted
- **Date:** 2026-11-22

## Context
Machhapuchhre and the Annapurna range are what make Pokhara instantly recognizable. A painted backdrop card is cheap, but it is only correct from one direction.

## Decision
The pipeline builds one low-detail distant mesh of the surrounding mountains from Copernicus GLO-30 DEM data. It renders behind fog with stylized shading. On Low tier, Phewa Lake's reflection is the same mesh drawn mirrored and tinted, with no reflection pass.

## Consequences
- The skyline is correct from anywhere in the city.
- It costs one extra mesh and a few draw calls.
- The DEM data needs correct attribution in CREDITS.md.

## Alternatives considered
- **Painted backdrop card:** cheaper, but wrong as soon as you turn.
- **Planar reflections for the lake:** too expensive for Low. Allowed on High.
