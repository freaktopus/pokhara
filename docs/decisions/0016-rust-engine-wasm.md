# 0016: The game is a Rust engine (Bevy) compiled to WebAssembly

- **Status:** Proposed
- **Date:** 2026-11-23

## Context
The landing page (TypeScript, three.js) is done enough to hand over to a game, but the game itself is still a placeholder screen. The maintainer wants the game written in Rust and run in the browser as WebAssembly, with Rust owning the whole game rather than only its hot loops. The parts ahead are the ones Rust is good at: a fixed-step simulation (scooter, traffic), runtime mesh generation for every chunk (0003), and strict determinism (AGENTS.md rule 7).

## Decision
- **Engine:** the game is one Rust crate in `engine/`, built on **Bevy 0.20.1** (ECS, renderer, input, audio), compiled to `wasm32-unknown-unknown` and bound to the page with **wasm-bindgen 0.2.130**. Bevy draws with WebGL2, which every target browser has; WebGPU can come later behind a tier.
- **Boundary:** the landing page stays TypeScript. On Play, `src/core/game.ts` loads the engine's JS glue and WASM, gives it a canvas, and calls `start(city, lang)`. The engine exports `start`, `pause` and `resume`, because a browser page can create Bevy's event loop only once: going back to the map pauses the engine instead of tearing it down, and choosing a city again resumes it. This keeps spec R19 (the game downloads only after a city is chosen).
- **Data:** the engine reads the same pipeline output as the landing page (`public/landing/*`, later the chunk files from 0003). The pipeline stays Node + TypeScript.
- **Build:** `npm run engine:build` runs `cargo build --release --target wasm32-unknown-unknown` and `wasm-bindgen --target web` into `public/engine/` (generated, git-ignored); `npm run build` runs it before Vite. Release builds use LTO, one codegen unit and `opt-level = 3`: a fifth less processor work in a frame than `"z"` for 2.2 MB more download (the numbers are in `engine/Cargo.toml`).
- **Tests:** game logic lives in plain Rust modules with `cargo test` on the host; the browser handoff is covered by Playwright.
- **0003 changes:** the mesh-build "Web Worker" becomes Rust systems inside the engine (Bevy's task pools), not a TypeScript worker.

## Consequences
- One language for everything inside the game, with real types, fast native tests, and no garbage-collector pauses in the frame loop.
- The download grows: Bevy's WASM is several MB (compressed). It must stay within "download before first playable" (20 MB) and is measured by the budget script.
- Contributors need the Rust toolchain plus the `wasm32-unknown-unknown` target and `wasm-bindgen-cli` at the pinned version; a plain `npm install` is no longer enough to build the game.
- Bevy releases break APIs every few months. We pin it exactly and upgrade on purpose, never in a feature change.
- three.js remains for the landing page only, so the project carries two renderers. The landing page is small and done; we accept that.

## Alternatives considered
- **Rust core + three.js rendering:** smaller download and keeps the existing renderer, but the maintainer wants the whole game in Rust.
- **Plain wgpu + winit, no engine:** smaller WASM, but we would write the ECS, asset loading, input and audio ourselves.
- **Keep the game in TypeScript:** no new toolchain, but loses Rust's speed and safety for the simulation and mesh generation.
