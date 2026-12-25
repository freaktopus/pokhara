# 2026-11-22: The landing map

![Hovering Bagmati raises Dharahara, Swayambhunath, Boudhanath and Nyatapola](images/2026-11-22-landing-map.png)

**What changed**
- The first screen is now a 3D map of Nepal's 7 provinces, drawn from the Survey Department's official boundary (2020 map). See the [spec](../specs/landing-page.md) and [ADR 0008](../decisions/0008-landing-map.md).
- Hover or tab to a province and it rises. Its miniatures spring up: Dharahara, Swayambhunath, Boudhanath and Nyatapola for Kathmandu; Phewa Lake with Tal Barahi, the World Peace Pagoda, Bindhyabasini and Machhapuchhre for Pokhara. The other provinces show one muted miniature each and say "Coming soon".
- Click Pokhara or Kathmandu to fly in and hand off to the game. For now that's a placeholder until the first street exists.
- Nepali and English throughout, full keyboard and screen-reader support, and a flat SVG map when WebGL won't start.
- The project skeleton landed with it: Vite, TypeScript, Three.js, Vitest, Playwright, a CI workflow and a download budget check (165 kB gzipped, budget 1 MB).

**What's next**
- A native speaker review of the Nepali text.
- Testing on the reference laptop.
- M1: the first rideable Lakeside street.
