# Landing page requirements (v7: the satellite game map)

- **Status:** v8, awaiting the maintainer's review (2026-12-22). The page opens on Phewa Lake before dawn, the sunrise is the ride's real download, and one press on Play goes to Lakeside. The map of Nepal is one link away ([docs/design/seven-stars.md](../design/seven-stars.md), decision 0021).
- **Code:** `src/ui/landing/`, data in `content/provinces.json`, generated files in `public/landing/` (from `pipeline/landing-map/`).
- **Checks:** `tests/unit/landing.test.ts`, `tests/screenshots/landing.spec.ts`, `npm run budget`.

The landing page is Nepal's world map, as a game would show it: real satellite imagery on real terrain, framed to fit any screen, with Nepal in rich colour under a soft warm outline and the land around it in natural, calmer colour. It zooms in a little and no more; beyond that you choose. Provinces glow under the pointer, and a click flies to frame one, with a card: Gandaki and Bagmati offer a ride into Pokhara and Kathmandu, the others are coming soon. A city flies down to a low view across it to the Himalaya, under a loading screen with tips, and Play starts the game there. A few thin clouds drift over the map, and the national flag waves on its north-western tip.

Items marked **Decided** filled a gap in the original draft. Change them through a PR like any other decision.

## Goals

- Make the first screen feel like Nepal at a glance, before any gameplay: real land, real snow, real streets.
- Make it obvious which cities are playable now and which are coming later.
- Get the player into a city quickly: one click to fly in, one click to play.
- Run smoothly on the minimum machine, a laptop with 8 GB of RAM.

## Scope

**In scope for v0.1**

- The whole of Nepal with all 7 provinces: Koshi, Madhesh, Bagmati, Gandaki, Lumbini, Karnali and Sudurpashchim.
- Landmark models in the Pokhara and Kathmandu city views.
- City views of Pokhara and Kathmandu, and Play into each.
- Nepali and English text.

**Out of scope for v0.1**

- Playable cities in the other 5 provinces. They show as "coming soon".
- Accounts, saves, settings menus beyond the basics.
- Phones and tablets.

## The map

- **R1.** The map shows Nepal's official boundary and the 7 province boundaries: Survey Department of Nepal data from OCHA HDX `cod-ab-npl` (CC BY-IGO), following the official 2020 map with Kalapani, Lipulekh and Limpiyadhura in Sudurpashchim. A unit test checks this.
- **R2.** The land is real: **Decided:** the ESA WorldCover 2021 Sentinel-2 cloud-free composite (10 m, CC BY 4.0), cut into a 512 px tile pyramid by `pipeline/landing-map/build-imagery.ts`: the whole 2048 km square around Nepal (sea filled as sea), 62 m per pixel over Nepal for province views, and 31, 16 and 8 m only around Pokhara and Kathmandu, where city views go. Each tile from L4 has its own 65 × 65 elevation grid. Snow and ice, which the composite leaves empty, are filled white. Heights are 2.5× over the country; sun shadows are baked. About 31 MB of tiles in all.
- **R3.** Seven stars stand over the seven provinces, west to east, joined by a thin line and named in the reader's language. Gandaki's is lit in the accent; Bagmati's is open; the others wait. On a phone only the lit and the chosen star show their names.
- **R4.** Pokhara and Kathmandu are reached through their provinces' stars. A waving 3D Nepal flag stands on the north-western tip (Lipulekh, Kalapani, Limpiyadhura, as on the 2020 map), in its own small canvas.
- **R5.** The Himalaya is the real terrain, with real snow.

## Landmarks and cities

- **R6.** In a city view the city's famous places (its peaks included) are lit one by one: a soft beam and a ring spreading on the ground, then a card beside the place with its photo, name, one line about it and the photo's credit. The card points at the place from whichever side has room and stays on screen. Photos come from Wikimedia Commons under CC0, public-domain, CC BY or CC BY-SA licences (`pipeline/landing-map/build-places.ts`, credited in `docs/credits/place-photos.md`).
- **R7.** **Decided:** Kathmandu: Dharahara, Kathmandu Durbar Square, Swayambhunath, Pashupatinath, Boudhanath, Patan Durbar Square and Nyatapola, plus Chitwan National Park in Bagmati.
- **R8.** **Decided:** Pokhara: Phewa Lake and Tal Barahi, the World Peace Pagoda, Sarangkot and Bindhyabasini Temple, plus Machhapuchhre and Annapurna I.
- **R9.** **Decided:** each locked province has one landmark: Shuklaphanta, Rara Lake, Lumbini, Janaki Mandir and Sagarmatha.
- **R10.** City views use the city's sharper elevation under the satellite imagery, which shows the streets and buildings themselves; no 3D buildings are drawn on the landing page (the game builds its own from OpenStreetMap).
- **R11.** Navigation: the country view frames Nepal in the space the interface leaves free, from an angle that suits the screen's shape. Scroll zooms in toward the cursor to about 1.6× and stops; drag moves the map only as far as the zoom allows (not at all when zoomed out). A province or city view holds still. "Back to Nepal" or Escape flies back.

## Interactions

| Action | What happens |
| --- | --- |
| Hover a city pin or its list entry | Both highlight. |
| Scroll over the country | Zooms in toward the cursor, a little, then stops. |
| Drag over the country | Moves the map only as far as the zoom allows. |
| Hover a province | It glows, and a tip names it and says whether a click opens a city. |
| Click a province | Flies to frame it, with a card: a ride into its city (Gandaki, Bagmati) or "coming soon". |
| Click Pokhara or Kathmandu (pin or list) | The camera flies into the city view under a loading screen that offers Play and Back to Nepal. |
| Click anywhere else on the map | Nothing loads. |
| Tab / Enter | Moves through the language toggle and the city list; Enter on a city enters it and moves focus to Play. |
| Escape | Leaves the city view. |
- **R12.** Pointing at a province, or reaching its star by keyboard, turns the light up on it and names it at the foot of the map; a hand cursor shows it can be chosen. Choosing it brings it closer.
- **R13.** Progress is the sunrise and a doonga: the light comes down the Annapurnas and the boat crosses Phewa as the ride arrives, with the share in words ("Daybreak over Pokhara, 27%"); when it is here, it is morning. It is never faked and never holds a ready ride back. The lake answers the pointer with rings. Play carries the same picture on, closer and closer to the shore, moved by the compositor alone because starting the engine holds the page's thread; the place's name and one true line (`content/tips.json`) stand in it, small words on plates. It parts only when there is a street to see; the ride's camera then starts high over the same lake (`set_approach`) and comes down to the player in about four seconds, sooner at the first key or touch. With reduced motion it starts behind the player.
- **R14.** If the player prefers reduced motion, the camera jumps instead of flying and the pins do not pulse.

## Entering a city

- **R15.** On click, the camera flies into the city view, which loads its detail on the way.
- **R16.** The ride starts downloading with the page, so Play is quick. With the browser's data saver on it waits for Play.
- **R17.** If anything fails to load (the map, a city, the game), the player sees a clear message and a retry button.

## Performance

- **R18.** The landing page meets the Low tier target from the main README on the minimum machine. Frames render only while something moves.
- **R19.** Play never asks a question: it starts at Lakeside. A player who signed in before rejoins their world meanwhile. Signing in, another start and other cities are there for whoever looks for them.
- **R20.** **Decided:** the first view stays under 1 MB gzipped, without three.js; the map adds at most 2 MB when it is opened. Tiles load only for what is on screen, finer only where the view needs it.
- **R21.** One draw call per imagery tile in view (about 30 at the whole-country view), frames only while something moves, at most about 140 tiles kept in GPU memory.
- **R22.** If WebGL fails to start, the title is a still picture with the word over it and the map is flat, with the same seven stars.

## Accessibility and language

- **R23.** Everything is reachable by keyboard: Enter plays from the title, the stars are buttons in west to east order, Escape goes one step back. Screen readers hear each province with its status.
- **R24.** A language toggle switches all text, and the word itself, between Nepali and English.
- **R25.** Text meets normal contrast standards: light text on the night, on dark ground or with a dark halo over the land.

## Acceptance criteria

- [x] All 7 provinces are named on the land, within the official boundary.
- [x] The map fits the screen, zooms a little and stops; provinces glow on hover and frame on click; only Pokhara and Kathmandu can be ridden, under a loading screen with tips.
- [x] Clicking Pokhara or Kathmandu flies into a city view with real buildings, and Play starts the game there.
- [x] Keyboard alone can choose and enter a city.
- [x] Download failures show an error with a working retry.
- [ ] The page holds its frame target on the minimum machine. (Waiting on a test run on an 8 GB laptop.)

## Open questions

- Is there background music or ambient sound on the landing page?
- Should the other provinces get a teaser (for example a short line when you hover them) before they open?
