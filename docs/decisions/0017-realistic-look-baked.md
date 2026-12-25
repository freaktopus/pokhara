# 0017: A realistic look, worked out in advance, on WebGL2

- **Status:** Accepted
- **Date:** 2026-11-26
- **Supersedes:** [0001](0001-stylized-art-direction.md)

## Context
The maintainer wants Saptara to feel realistic, "crazy graphics", even on a weak laptop in a browser: 8 GB of RAM is the floor and 4 GB the stretch goal. 0001 chose a stylized, painted look because photorealism looked too costly there. A throwaway test on 2026-11-26 rendered 1.5 km of real Lakeside (OpenStreetMap houses, Phewa, the real Annapurna skyline, sun shadows, sky light, bloom) at about 96 fps at 720p on an Intel Iris Xe. The frame budget isn't the limit; detail is.

## Decision
- Aim for a realistic look on every tier. Realism comes from light and detail, not from polygon counts.
- Stay on **WebGL2**, one build. Expensive light is worked out before or while the city loads, not every frame:
  - sky light: the sky is generated once into cubemaps that light every surface and give windows and the lake their reflections;
  - contact shadows at the foot of walls and under ledges are baked into vertex colours when houses are built;
  - procedural photo-style textures (plaster, glass, shutters, asphalt, earth) with mipmaps and anisotropic filtering, generated at load, so nothing extra downloads;
  - one sharp sun shadow (WebGL2 allows one cascade), filmic tone mapping (ACES, no lookup tables), bloom, haze toward the real skyline.
- Detail is built from rules (0002), not downloaded: balconies, window sunshades, shop shutters, roof tanks and rebar, trees, poles and wires.
- A WebGPU build with live effects (screen-space shading and reflections, a simulated sky) may come later as the top quality tier, on top of this, without redoing it.

## Consequences
- The Low tier looks finished, not like a cut-down High.
- Low sun angles need tuned shadow bias: with one cascade, golden hour put everything in shadow until the bias was raised.
- Bloom adds about 0.17 MB to the compressed engine.
- No live reflections on wet roads or bounce light on Low; they are faked.
- Every distinct material compiles its own full lighting program when the city first draws, about 0.3 s each on a cold Iris Xe, so Play waits for all of them. Keep the set of materials small, and have the view's sky light in place a frame before the city appears (`sky::maps`, `take_mail`): otherwise each material compiles twice, once without the light and once with it.

## Alternatives considered
- **Two builds, WebGPU first with a WebGL2 fallback:** best on decent laptops, but two builds to test, and the live effects it unlocks are the ones weak laptops can't afford.
- **3D scans or photo-real city tiles:** look real immediately, but we can't redistribute the data and it doesn't fit 4 GB.
- **Keep the stylized look (0001):** cheaper, but not what the game is now for.
