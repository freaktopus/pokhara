# 2026-11-26: Lakeside Road, and Saptara becomes an open world

![A rider on a red scooter on Lakeside Road in late-afternoon sun, painted concrete houses and power lines on both sides, trees ahead and the snow peaks of the Annapurna range at the end of the street](images/2026-11-26-realistic-lakeside.png)

**What changed**
- Saptara is now a full open-world game: on foot, every vehicle including planes, action and police, missions, and multiplayer last ([ADR 0018](../decisions/0018-open-world-sandbox.md)). Temples stay calm: there you watch a temple tour. Pokhara comes first.
- The look is now realistic rather than stylized, on weak laptops too ([ADR 0017](../decisions/0017-realistic-look-baked.md)). The expensive light is worked out while the city loads: the sky is baked into cubemaps that light every wall and reflect in windows and the lake.
- Play in Pokhara starts on Lakeside Road. Every OpenStreetMap building within 1.5 km becomes a Nepali concrete house: painted walls, floor slabs, windows with sunshades, shop shutters, balconies, roof parapets, black water tanks, solar heaters and rebar on the unfinished ones. Roads have dusty shoulders, power poles carry sagging wire bundles, and trees line the streets.
- The real Annapurna range stands at the end of the street, from a new, wider elevation grid.
- A map while you ride: a round radar in the corner that turns with you, and the whole city on M.
- Shops face the street, under loud flex signboards, and most are open and lit at dusk. Trees are leaf cards now, not blobs.
- On a laptop's Intel Iris Xe it runs above 60 fps at 720p. Everything is generated in the browser, so playing Pokhara downloads 5.2 MB.

**What's next**
- Houses that stop the scooter: today it rides through walls.
- Step 2: get off the scooter and walk.
