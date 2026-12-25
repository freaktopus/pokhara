# 2026-11-23: The landing page becomes a satellite game map

![Nepal on Sentinel-2 imagery, its provinces named on the land, the flag on its north-western tip](images/2026-11-23-satellite-map.png)

**What changed**
- Real satellite imagery: the ESA WorldCover 2021 Sentinel-2 composite, cut into a tile pyramid by `pipeline/landing-map/build-imagery.ts`, with an elevation grid per tile. Sharp only where you can go: Nepal for province views, down to 8 m around Pokhara and Kathmandu (31 MB of tiles in all, about 1.6 MB for the first view). See [ADR 0015](../decisions/0015-satellite-game-map.md).
- Nepal in the spotlight, its neighbours in natural but calmer colour; the map frames itself to the screen, phones included, zooms a little and stops.
- Click a province to fly to it; Gandaki and Bagmati offer a ride into their city. A waving Nepal flag stands on the Lipulekh–Limpiyadhura tip.
- The city loading screen is live: a few small clouds, an airliner climbing out of the city's airport, and the famous places lit one by one with a card, a photo from Wikimedia Commons and a line about each.
- A new सडक logo whose headline is a road.

**What's next**
- A test on a real 8 GB laptop, a native speaker's read of the Nepali, and M1's first rideable street.
