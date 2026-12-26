# 0026: Look anywhere, take any vehicle, and they crash

- **Status:** Accepted (the owner, 26 December 2026)
- **Date:** 2026-12-26

## Context
The camera only followed, walking turned on the spot like a tank, the motorbike turned slowly, and the street's vehicles and the lake's boats were scenery: solid, but nobody could take one or knock one.

## Decision
- **The view is the player's.** The mouse (held by a click, given back by Esc) or a finger turns it. On foot it stays where it is put and keys walk by it; on a ride it comes back behind after a moment.
- **F takes the nearest** car, motorbike, bus or boat within 4 m, moving or parked. Its driver gets out and walks on; a boatman is next seen in another boat. What the player came with stays where they left it (the last 24 machines; every boat).
- **Vehicles knock each other** by weight and speed (`engine/sim/src/crash.rs`): oriented boxes, one impulse and tyre friction, not a physics engine. Struck traffic slides, waits, and drives back to its lane. A struck two-wheeler goes over and is picked up. The player's own never falls (0023).
- **People are never run into**, as before: they step aside.
- **The lake can be swum**: walk in from the bank or jump off a boat; Space dives, to 3 m.
- **A held key is never steered against.** The rider's hands (`hands::wary`) still brake for a wall, but turn away from it only when the player isn't steering the other way.
- **The motorbike turns 1.6 times as fast** as its lean alone would, and leans over sooner.

## Consequences
- A bus or a truck taken off the street handles like the car, in its own size and weight.
- Other players see one's own bike or car, not the one taken.
- With a mouse, a click no longer opens the wardrobe (O does); a tap still does.
- Nothing is damaged for good: no dents, no fire.
- Boats, wheels and swimmers all go by the bank exactly as it is drawn (`Bank` in `engine/sim/src/surface.rs`); before, a boat could slide into it. What `spawn_terrain` draws there and `Bank::refine` must change together.
