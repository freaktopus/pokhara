# 0006: Gameplay from rider life

- **Status:** Accepted
- **Date:** 2026-11-22

## Context
Saptara needs gameplay that is its own, not a copy of other open-world games. Daily life for delivery and ride-hail riders in Nepal has unique, recognizable details. Most places have no street addresses, customers phone to ask where you are, and the city has power cuts, monsoon floods and strikes.

## Decision
- **Tone:** reopened by the maintainer on 2026-11-22 and still undecided (see the README's open questions). Fixed either way: no violence or chaos at religious sites.
- **Landmark directions:** missions give directions by landmark ("past the temple, the blue gate, ask at the tea shop") instead of a GPS line. Landmarks come from OSM and tole data.
- **Customer calls:** the in-game phone rings with calls from customers. Their mood and your tip depend on how late you are.
- **City events:** a module for city-wide events. Load-shedding nights come first (v0.1), then monsoon flooding, bandh road closures, petrol queues and helmet checkpoints.

## Consequences
- Missions need landmark data, so the tole format (0007) must include named landmarks.
- Voice lines need Nepali and English writing and, later, voice recordings from contributors.
- Load-shedding needs lights grouped by zone in the renderer.

## Alternatives considered
- **Open-world chaos and combat:** part of the open tone question. Whatever is chosen stays away from religious sites.
- **Pure sandbox with no missions:** easy to build, but nothing to keep players riding.
