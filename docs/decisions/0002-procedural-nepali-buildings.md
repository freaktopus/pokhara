# 0002: Buildings come from Nepali style rules

- **Status:** Accepted
- **Date:** 2026-11-22

## Context
Urban Nepal is built from a small set of recurring parts. These include painted 3–5 storey concrete boxes, balconies, shop shutters on the ground floor, black rooftop water tanks, solar heaters and rebar on the unfinished top floor. Waiting for contributor photos of every building would leave most of the city blank for a long time.

## Decision
A `buildings` module turns each OSM footprint plus a seed into a recognizable house using style rules. It starts with the "Nepali concrete house" style. A "Newari brick" style (carved windows, tiered roofs) follows for Kathmandu. Tole overrides (see 0007) set the real colour, floor count, shop type and sign text for specific buildings. Photos can replace a facade texture where they exist.

## Consequences
- The whole city looks plausible from day one.
- The rules must be seeded and deterministic so screenshots repeat.
- The rules need regular review by locals, so they don't drift into "generic South Asia".

## Alternatives considered
- **Photo facades everywhere:** too slow to collect, and raises privacy issues.
- **Generic extruded boxes:** cheap but not recognizable.
