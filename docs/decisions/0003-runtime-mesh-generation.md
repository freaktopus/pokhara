# 0003: Ship compact chunk data and build meshes in the browser

- **Status:** Accepted
- **Date:** 2026-11-22

## Context
The first plan was to bake every chunk into a GLB in Blender. That makes downloads large, ties the pipeline to Blender, and fixes the detail level at build time, so High-tier machines can't get more geometry.

## Decision
- **At build time**, a Node + TypeScript pipeline turns OSM and DEM data into one compact binary file per chunk (footprints, heights, style seeds, roads, lane graph, zones, spawns), aiming for about 20 KB each.
- **At runtime**, a Web Worker runs the building style rules at the detail level of the current tier and returns merged meshes. Ambient occlusion is computed per vertex while building the mesh.
- Hand-made hero landmarks stay as GLB (Meshopt + KTX2).

## Consequences
- All of Pokhara should fit in a few MB.
- Higher tiers get more detail (balconies, rooftop clutter) from the same data.
- The pipeline needs no Blender, so agents and CI can run all of it.
- Mesh building costs CPU on load. It must stay off the main thread and within a time budget per chunk.
- Baked lightmaps are out. AO and the art direction (0001) carry the lighting.

## Alternatives considered
- **Blender-baked GLB chunks:** better lightmaps, but large files, a heavy pipeline and a fixed detail level.
- **Generate everything at runtime from raw OSM:** no pipeline, but slow to load and hard to keep within budgets.
