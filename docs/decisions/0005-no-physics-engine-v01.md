# 0005: No physics engine in v0.1

- **Status:** Accepted
- **Date:** 2026-11-22

## Context
The world is extruded building footprints on a terrain heightmap, and the only player vehicle in v0.1 is a scooter with arcade handling. Rapier would add about 1 MB of WASM plus collider generation for every chunk.

## Decision
v0.1 uses a custom 2.5D controller: height queries against the terrain, and 2D collision against building footprints and road edges. AI traffic moves kinematically along the lane graph. We revisit Rapier when we need real crashes, ragdolls or more vehicle types.

## Consequences
- Smaller download, less code, and no colliders to build per chunk.
- Collisions stay simple (slide along walls, bump other vehicles).
- If we add Rapier later, the `physics` module's interface should stay the same.

## Alternatives considered
- **Rapier from the start:** more realistic, but costs download size and effort before it's needed.
