# Pokhara

*An open world by the lake, right in your browser.*

### ▶ [Play Nepal: play-nepal.vercel.app](https://play-nepal.vercel.app)

[![POKHARA in gold over the Annapurna range at sunrise, filmed in the game](public/landing/film-title.webp)](https://play-nepal.vercel.app)

Ride, row, fly and walk through a real Pokhara, Nepal: its streets and 96,000 buildings from map and satellite data, Phewa Lake, and the Annapurna range behind. Nothing to install, no story to follow, nowhere you have to be.

> **Status: no further progress or upgrades in this repository.** All future development and updates happen at **[play-nepal.vercel.app](https://play-nepal.vercel.app)** (the full Nepal open world). This repository stays open source as an archive. Issues and pull requests may go unanswered, so fork it and make it yours.

## Play

You start on a scooter on Lakeside Road. Press **M** for the map, click **anywhere**, then **Go there now**: you land on the nearest road, in a boat on the lake, or on foot up a hill.

- Take any car, motorbike or boat you walk or swim up to (**F**), swim and dive in the lake, paddle a boat, fly a plane from the airport, or paraglide from Sarangkot.
- Play bagh-chal, fly kites (changa), collect passport stamps, and find the hidden places marked with dashed rings.
- **W A S D** or the arrows move you, **Shift** runs, and the mouse looks round (click first). The keys for everything else are in the pause menu (**Esc**). On a phone, the controls are on the screen.

It needs a current browser with WebGL 2. The first visit downloads about 20 MB and takes a while to get ready; later visits are quicker. If it is slow, choose lower graphics in Settings. The live site is single-player: the shared-world server is in `engine/server`, but isn't hosted.

## Run it yourself

Node 26 or newer:

```sh
git clone https://github.com/freaktopus/pokhara && cd pokhara
npm install
gh release download engine --dir public/engine   # the built engine; or download its three files from the Releases page
npm run dev
```

To change the engine, build it from its source instead ([Rust](https://rustup.rs), a few minutes the first time):

```sh
cargo install wasm-bindgen-cli --version 0.2.130 --locked
npm run engine:build
```

`npm run build:web` makes a static site in `dist/` that any web host can serve. `npm test` runs the unit tests, `npm run engine:test` the engine's, and `npm run test:e2e` the browser checks.

## What is where

| Folder | What it holds |
| --- | --- |
| `engine/` | The 3D world and its physics: Rust and Bevy, compiled to WebAssembly. Also the shared-world server |
| `src/` | The page, the map, menus, sound and small games: TypeScript |
| `content/` | Places, people and rides, as data |
| `pipeline/` | The scripts that made the maps, terrain, people, textures and sounds |
| `docs/` | [How it is built](docs/architecture.md), [why](docs/decisions/), and the [development log](docs/devlog/) |

The game grew out of a larger project called Saptara, so that name is still in the code and older notes. AI agents wrote most of the code; humans directed, reviewed and playtested.

## Licences

| What | Licence |
| --- | --- |
| Code | [MIT](LICENSE) |
| Original art, models, film and audio | CC0 1.0 |
| City data derived from OpenStreetMap | ODbL 1.0, © OpenStreetMap contributors |
| Voices (AI-generated speech) | CC BY-SA 4.0; how they are made is in [pipeline/voices](pipeline/voices/README.md) |
| Everything by others | Each source's own licence, listed in [CREDITS.md](CREDITS.md) |
