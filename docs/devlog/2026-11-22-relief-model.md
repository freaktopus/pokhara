# 2026-11-22: The landing page becomes a fixed relief model

![Nepal as a relief model, with the province names on the land and the two city pins](images/2026-11-22-relief-model.png)

**What changed**
- Natural colours and light instead of toy colours: farmland, hill forest, snow, a low afternoon sun ([ADR 0012](../decisions/0012-fixed-relief-landing-map.md)).
- Only Pokhara and Kathmandu are clickable, on the map or in the "Choose a city" panel. A fixed camera was tried and reverted: the map drags and zooms as before, and provinces glow warmly on hover.
- Province names are painted onto the land, above about 45,000 trees.
- Clouds and the big landmark toys are gone from the country view; the landmarks remain in the city views.
- A calmer interface: one masthead, one panel, small pin labels.
- Fixed a camera bug where flights started from the destination and the reduced-motion jump left the camera's target behind.

**What's next**
- A test on an 8 GB laptop, and a native speaker's read of the Nepali text.
