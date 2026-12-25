# 0018: Saptara is a full open-world sandbox

- **Status:** Superseded by [0024](0024-guided-journey.md)
- **Date:** 2026-11-26
- **Changes:** [0006](0006-landmark-navigation.md) (rider life stays as one kind of mission, no longer the whole game)

## Context
The maintainer widened the game from "life of a rider" to an open world where the player can do anything, with the staples of the genre: on foot, every vehicle including planes, fighting, weapons, crime, police and a wanted level, missions, and multiplayer later. It is set in real Nepal, Pokhara first.

## Decision
- The player is a person: walk, run, ride, drive and fly anywhere in the city.
- **Religious sites:** players can't enter them or act there. Going up to a temple, stupa or shrine plays a non-interactive temple-tour animation instead (AGENTS.md rule 12 stands).
- **Police and brands are invented:** our own police force, uniform and badges, like the invented shop names. No real Nepal Police insignia, and nothing from any existing game.
- **Multiplayer, later, shares the simulation:** each player's machine runs the traffic and people near it and sends updates to the others. Frames are never split across machines. Until then the simulation stays separate from drawing (`engine/sim`) and deterministic, so it can move to a shared model without a rewrite.
- **Planes** fly over the Nepal-wide terrain and imagery the landing map already has; only cities get full detail.
- **Pokhara only for now;** Kathmandu waits.
- Build order, each step playable: 1 realistic Lakeside street on a weak laptop ([0017](0017-realistic-look-baked.md)) → 2 on foot → 3 living city → 4 vehicles, planes → 5 action and police → 6 missions, story, temple tours → 7 multiplayer.

## Consequences
- On-foot play, character animation and combat move from "later" into the plan.
- Content rules around religious sites and real institutions are now gameplay rules, checked in review.
- Players can cheat in shared-simulation multiplayer; fine for co-op and casual play, revisit before anything competitive.

## Alternatives considered
- **Keep the calm rider game:** smaller, but not what the maintainer wants.
- **Peers rendering frames for each other:** a frame has 16–33 ms and an internet round trip alone is 20–100 ms. Streaming a whole game from a strong player's machine as video may come later as "play on a friend's PC".
