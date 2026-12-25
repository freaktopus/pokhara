# 0020: The whole city's buildings, from maps and satellites, in tiles of detail

- **Status:** Accepted
- **Date:** 2026-12-11
- **Spec:** [docs/specs/realistic-lakeside.md](../specs/realistic-lakeside.md)

## Context
The game built full houses only within 1.5 km of the start, from OpenStreetMap alone. From a plane or the hills the city just ended, and wherever OpenStreetMap is missing buildings the ground was empty grass. Only a few dozen of Pokhara's OpenStreetMap buildings carry a height, so the rest were 2 to 4 storeys at random. Pokhara's valley floor holds about 100,000 buildings; drawing them all in full detail is far beyond a laptop's GPU.

## Decision
- **Footprints:** OpenStreetMap first; satellite-detected footprints from [Overture Maps](https://docs.overturemaps.org/guides/buildings/) (Google Open Buildings and Microsoft footprints, conflated, ODbL) fill in the rest, each dropped if more than 15% of it lies inside a mapped building. Every footprint is trimmed back to keep a gap from the road surfaces the game draws; a road through it removes it.
- **Heights:** plausible OpenStreetMap tags first; then [Google Open Buildings 2.5D Temporal](https://sites.research.google/gr/open-buildings/temporal/) (2023, ODbL) measured over the footprint; otherwise a guess from how built-up the ground within 150 m is, main-road frontage and named areas (Lakeside's hotels), with a stable seed. Houses beside rivers stay at 1–2 storeys.
- **Infill:** row houses along main and secondary roads only where the satellite sees buildings and nothing open (parks, fields, temple and school grounds, the airfield, water) is there.
- **Format:** the same `<city>-osm.json`, its buildings packed as small integer steps between neighbours (`src/core/streets.ts`), so 100,000 buildings download in under a megabyte.
- **Tools:** the satellite data is fetched once by `pipeline/landing-map/fetch-buildings.py` (Python with DuckDB and rasterio, outside the npm toolchain, into the gitignored cache); `build-cities.ts` merges it and runs without it (OpenStreetMap only).
- **Detail by distance** (engine/game/src/city.rs): every house as a box with repeating windows in 2 km far blocks, built once; real walls, shops, roofs, streets and trees in 384 m mid tiles within 465 m; balconies, sunshades, signs, roof clutter, motorbikes and wires in 110 m near tiles within 95 m. Keep tiles for 12% beyond their reach to avoid churn. Blocks beyond 2.2 km (±100 m) hide footprints under 60 m². Software rendering limits the far buildings to 1.5 km from spawn and shortens the other reaches. Reaches are measured from the eye, so from a plane the city is boxes. Mid and near tiles are built a few milliseconds a frame as the player moves, nearest first, and dropped when left behind. The inset far box stays behind the detailed walls while their tile loads or unloads.

## Consequences
- The whole city is there from the plane and the hills, and empty grass where houses stand is mostly gone.
- Pokhara's streets file grows from 0.34 MB to about 0.9 MB compressed.
- Building a tile costs CPU while riding; a fast plane can outrun the mid tiles, which then show as boxes until they catch up.
- Satellite heights are about ±2 m and footprints are approximate; a building that OpenStreetMap later maps replaces its satellite copy the next time the pipeline runs.
- Data credits: OpenStreetMap, Overture Maps Foundation and Google Open Buildings in CREDITS.md and the game's credit line.

## Alternatives considered
- **More detail within a fixed radius:** still ends at the radius, and costs the most where the player isn't.
- **Bevy's visibility ranges for the levels of detail:** swaps whole meshes by camera distance but can't show a house's box until its tile's real houses are built; nesting a box inside the house is simpler and never leaves a gap.
- **Google's 2.5D heights alone, without OpenStreetMap or a guess:** they blur small houses into their neighbours; we use them where a footprint covers enough of their 4 m cells.
- **Microsoft or Google footprints downloaded directly:** Overture already conflates them with OpenStreetMap under one licence.
