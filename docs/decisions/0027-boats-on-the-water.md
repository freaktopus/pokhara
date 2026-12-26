# 0027: Boats that sit in the water, and the snow range from finer heights

- **Status:** Accepted (the owner, 26 December 2026)
- **Date:** 2026-12-26

## Context
The boats looked laid on top of the lake: no reflection, no wake, a dark underside painted above the waterline, hulls in flat facets. Eight boats moved on a lake that has dozens. The first page's film showed all of it. The film's mountains and woods, made on an older branch, had never come into the game.

## Decision
- **The hull is one curve** from end to end, after photographs of Phewa's boats: tarred below the waterline, one colour above it, the rim in another. The roofed boats are white and blue.
- **Reflections are the boats drawn again** (`Mirror` in `engine/game/src/boats.rs`): the vertex shader puts each point where its image under the surface would be seen, at the depth of the water in front of it. The hull's outside, the canopy, the paddle and the people themselves, by the same skeletons; none on Low. No second pass over the scene.
- **Every moving boat draws a V** on the water, one shared mesh stretched with its speed.
- **More boats:** 8 on Low, 16 on Medium, 26 on High, out from every stand.
- **The paddler's upper hand** stays before the chest; it went up to the face.
- **A landmark's own outline is no house:** the city also asks whether a house's middle lies on a landmark. The World Peace Pagoda had a round block of flats standing on it.
- **`look` takes a lens** (a ninth number, degrees), for the film's long lenses.
- **The snow range** has its own finer heights and satellite snow (`pipeline/landing-map/build-range.ts`), and the woods round the lake stand tree by tree.

## Consequences
- The island, the banks and swimmers have no reflection of their own; the sky and the hills do, as before.
- `outline`'s second row up the side is the waterline: a change to the hull's shape must keep it there.
