# 2026-11-22: The landing page is now the real Nepal

![Pokhara's city view: Phewa Lake, Lakeside's buildings and the hills around them](images/2026-11-22-satellite-pokhara.png)

**What changed**
- The low-poly map is gone. The landing page is now a realistic 3D map: Sentinel-2 satellite imagery (EOxCloudless 2016) on real elevation, with the official province boundaries. See the [spec](../specs/landing-page.md) and [ADR 0010](../decisions/0010-satellite-landing-map.md).
- Drag to explore, scroll to zoom. Provinces glow on hover, landmark hotspots tell their story, and the land outside Nepal fades into haze.
- Fly into Pokhara or Kathmandu for a city view with 17,700 and 25,700 OpenStreetMap buildings rising out of the ground, plus roads and lakes, and press Play.
- The live preview shows it: https://freaktopus.github.io/saptara/

**What's next**
- Test it on an 8 GB laptop, find seam-free free imagery, and start M1's first rideable street.
