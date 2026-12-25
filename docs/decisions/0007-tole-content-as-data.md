# 0007: Tole content is tags and overrides first, photos second

- **Status:** Accepted
- **Date:** 2026-11-22

## Context
Locals know their streets better than any map. Asking them for straight-on facade photos is a high bar, and it brings privacy work (blurring faces and number plates).

## Decision
Each tole folder (`content/cities/<city>/toles/<tole>/`) holds plain data files. These are building overrides (colour, floors, shop type, invented sign text), named landmarks for directions, props, and missions. Photos are an optional extra. Later, a tole editor in the browser lets a local ride their street, click buildings and export this data as a PR.

## Consequences
- Non-coders can contribute with a text editor today and point-and-click later.
- The exact file format gets defined in M1, with a JSON schema that CI validates.

## Alternatives considered
- **Photos as the main contribution:** slow, high effort, and privacy-heavy.
