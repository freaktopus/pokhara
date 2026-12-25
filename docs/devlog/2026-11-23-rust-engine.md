# 2026-11-23: The game becomes a Rust engine in WebAssembly

![A rider on a crimson scooter heading north across Pokhara's valley, the hills rising ahead](images/2026-11-23-rust-engine.png)

**What changed**
- The project is now called Saptara (it was Sadak), with a new logo that grows Nyatapola, Boudhanath and Machhapuchhre out of its letters.
- The game is a Rust engine on Bevy, compiled to WebAssembly ([ADR 0016](../decisions/0016-rust-engine-wasm.md)). Press Play in Pokhara or Kathmandu and you ride a scooter on the city's real terrain: W or ↑ to go, S or ↓ to brake, A D or ← → to steer.
- The game logic lives in `engine/sim`, plain Rust with its own tests: the scooter speeds up, tops out near 60 km/h, slows uphill, holds still when parked, and repeats a ride exactly.
- The engine downloads only after you choose a city, about 4.3 MB compressed, and stays loaded: going back to the map pauses it.
- The landing page has sound and a settings panel.

**What's next**
- Phewa Lake as water, the first OpenStreetMap streets and houses, sound in the game, and touch controls for phones.
