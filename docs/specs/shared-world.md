# Shared world requirements (v1)

- **Status:** Building (2026-11-27). Decisions: [ADR 0019](../decisions/0019-shared-world.md).
- **Code:** server `engine/server/` (Rust), page `src/core/net.ts`, `src/core/social.ts`, engine `engine/game/src/{avatars,foot,vehicles,airport}.rs` and `engine/sim/src/flight.rs`, content `content/{phrases,worlds,airports,courses,radio}.json` (`airports.json` from `pipeline/landing-map/build-airports.ts`).

Saptara is a shared world in real Nepal for everyone, kids included. You sign in, pick a world, and arrive in Pokhara with whoever else is there: you see them walking, riding and flying, wave, say ready-made phrases, and play minigames together for points and rupees.

## Requirements

- **S1 Accounts.** Register or sign in with a username (3–16 letters, digits or `_`, passing a word filter) and a password (8+ characters). The server stores Argon2 hashes, rupees and best scores in SQLite, and hands back a session token the page keeps in `localStorage` (`saptara.session`).
- **S2 Worlds.** The page lists the worlds in `content/worlds.json` with how many players each has; the player picks one (or the emptiest-but-not-empty by default) and joins it. Each world has a player cap (40).
- **S3 Presence.** Each client sends its pose 10 times a second; the server sends each client a snapshot of everyone else in its world 10 times a second. Remote players are drawn on foot or in their scooter, car or plane, moving smoothly (interpolated ~150 ms behind), with a name tag.
- **S4 Safe chat.** T (or Enter) opens a phrase menu from `content/phrases.json` grouped by topic; a chosen phrase shows as a speech bubble over the speaker for everyone in the world, in each reader's own language. No typed text is ever sent.
- **S5 Emotes.** 1 wave, 2 namaste, 3 dance, 4 cheer: an animation on your avatar that others see.
- **S6 On foot.** The player can walk and run (W A S D, Shift to run). F gets out of the current vehicle (it stays parked) or into your own parked scooter, car or plane within 4 m. C still calls the car and B the scooter to you; both put you on board. On foot at a Lakeside boat stand, F takes a doonga (vehicle 4: W S paddle, A D turn); F near the shore or Tal Barahi's jetty gets off at the nearest stand.
- **S7 Airports.** Planes only at an airport (`content/airports.json`, from OpenStreetMap runways): P works only inside an airport area and offers "Fly your own plane" or "Ride as a passenger" (a scenic flight on autopilot over Phewa and toward the Annapurnas, then back). A crash never hurts: you are put back at the airport you took off from.
- **S8 Minigames, points and rupees.** First game: the **Phewa ring flight**, a course of rings from the airport over the lake; the time and rings passed are sent to the server, which checks them against plausible bounds, records the best score and pays rupees. A leaderboard per world shows the best players there. Rupees show on the HUD.
- **S9 Car radio.** In the car, R switches between real Nepali radio stations (`content/radio.json`), played from each station's own public stream; the station name shows. Off by default; settings respected.
- **S10 Voices.** Shopkeepers and passers-by near the player say short, fixed Nepali lines, pre-rendered with the Ampixa Nepali TTS voice into small audio files by a pipeline script. Named characters at fixed places (`content/characters.json`) greet, hint, tease and react the same way, with their words shown over them; games call `voices.speak(character, tag)`.
- **S10b The host.** One warm voice (content/host.json, src/core/host.ts) welcomes the player in Nepali as the ride begins (a longer welcome the first time), and speaks once a visit at big moments: the first car, motorbike, boat, swim, dive, flight, nightfall and rain, and after a hard crash. On the landing page it speaks as the map opens and a province is chosen. It never holds up play, never talks over the street's people, keeps 12 s of quiet between moments, follows the sound settings, and always shows its words; Ampixa is named in the credits.
- **S12 Paragliding.** From Sarangkot's old take-off to the old landing field by Phewa (`content/paragliding.json`, both from OpenStreetMap; the map's quick spot "Paragliding"). On foot at the launch F (or arriving) offers **Fly yourself** or **Fly with a local pilot**. In the harness (vehicle 5): hold W to raise the wing and run, then W speed bar, A D turn, S brakes (flare to land), W with A or D spirals down, V first person; F gets out on the ground, and skips a tandem flight to its landing. The breeze lifts along the slopes that face it, and seeded thermals rise over sunny ground: other gliders and black kites circle in them. Every landing is safe; water or a house is a soft reset to the landing field (the launch, within 400 m of it). After landing you are on foot, B brings the scooter, and F on the field goes back up to the launch.
  **Points:** landing up to 100 (2 off per metre from the middle), 1 per 10 s in the air and 1 per 10 m gained over the take-off, at most 60 each; flights under 20 s and tandem flights don't count. **Rupees:** half the points, +25 for a new best. The server counts both itself and allows no more time or height than the player's own poses showed.
- **S11 Names.** Nothing in Saptara names or refers to any existing game or franchise.
- **S12 Passport.** Stamps for being somewhere (`content/passport.json`) are kept in `localStorage` and per player on the server. Merging keeps every stamp from both sides with its earlier date, and never takes one out. A page's own list is kept but earns nothing and shows to nobody else; rupees (20 a place, 30 a moment, once) and the count on a name tag come only from stamps the server saw earned: a pose in the right place, vehicle and height, after at least 2 s and 15 m of travel no faster than 90 m/s since the last jump, at most 8 at once and then one per 45 s per player, over reconnects too. The server sees poses, not the game: a page that fakes a whole ride at riding speed is not caught.

## Protocol (WebSocket, JSON text frames)

The page uses `VITE_SAPTARA_SERVER` if the build set it, else port 7810 of the machine that served it (`ws://localhost:7810` at home). An https site built without an address plays alone, without asking for sign-in. Every message is an object with a type `t`.

Client → server

| t | Fields | Notes |
| --- | --- | --- |
| `register` | `name`, `password` | → `welcome` or `error` |
| `login` | `name`, `password` | → `welcome` or `error` |
| `resume` | `token` | → `welcome` or `error` (token expired) |
| `worlds` | | → `worlds` |
| `join` | `world` | → `joined`; leaves any previous world |
| `pose` | `x`, `y`, `z`, `h`, `v`, `s`, `e` | ground metres, heading rad, vehicle (0 scooter, 1 car, 2 plane, 3 on foot, 4 boat, 5 paraglider), speed m/s, emote (0 none) — 10 Hz; `r`, optional: the player's two-wheeler + 16 × their car, as `src/core/garage.ts` lists them |
| `say` | `phrase` | an id from `content/phrases.json`; anything else is dropped |
| `score` | `game`, `time`, `rings` | a finished minigame run → `rupees`, maybe `board` |
| `score` | `game` = `paragliding`, `time`, `gain`, `dist` | a flight: seconds in the air, metres gained, metres from the target (S12) → the same; its `board` has points in place of rings |
| `board` | `game` | → `board` |
| `passport` | `stamps`: `[[id, unix seconds], …]` | the page's own stamps, after sign-in and with each new one → `passport` |
| `look` | `look`: five indexes | what the player wears, after `joined` and on a change (see The wardrobe) |
| `stamp` | `stamp` | earning it now → `stamped`, maybe `rupees`; or `error` `bad_stamp` |

Server → client

| t | Fields | Notes |
| --- | --- | --- |
| `welcome` | `id`, `name`, `token`, `rupees` | signed in |
| `worlds` | `list`: `[{ id, players, cap }]` | names come from `content/worlds.json` |
| `joined` | `world`, `players`: `[{ id, name }]` | everyone already there |
| `enter` / `leave` | `id`, `name` | someone joined or left the world |
| `snap` | `players`: `[[id, x, y, z, h, v, s, e], …]` | everyone else in the world, 10 Hz |
| `ride` | `id`, `r` | a player chose another two-wheeler or car (also `r` in `joined` and `enter`) |
| `said` | `id`, `phrase` | someone said a phrase |
| `rupees` | `total`, `delta`, `why` | after a score or a stamp (`why` = `stamp`), or on sign-in |
| `board` | `game`, `top`: `[[name, time, rings], …]` | best 10 in this world |
| `passport` | `stamps`: `[[id, unix seconds, paid], …]`, `best`: `[rings, seconds]` or null | the server's whole copy, to merge |
| `stamped` | `stamp` | the server saw it earned |
| `stamps` | `id`, `n` | a player's count went up (also `stamps` in `joined` and `enter`) |
| `look` | `id`, `look` | a player changed clothes (also `look` in `joined` and `enter`, null if they never chose) |
| `error` | `code`, `message` | `name_taken`, `bad_login`, `bad_name`, `bad_password`, `world_full`, `not_signed_in`, `bad_stamp`, `rate` |

## Engine ↔ page

Exports in `engine/game/src/lib.rs`, beside `boot`, `load_city`, `load_scene`, `load_signs`, `pause`, `resume`, `state`:

- `state()` → a `Float32Array`. New fields are only ever added at the end, so a reader must cope with a shorter array from an older engine:

  | # | Field | Notes |
  | --- | --- | --- |
  | 0–2 | x, y, z | ground metres |
  | 3 | speed | m/s along the heading, negative when reversing |
  | 4 | heading | radians, 0 north, growing to the left |
  | 5 | vehicle | 0 scooter, 1 car, 2 plane, 3 on foot, 4 boat, 5 paraglider |
  | 6 | building | 1 while the streets round a respawned player are still going up |
  | 7 | throttle | 0..1, as the engine has it (it shuts for a change of gear); on foot how hard the player runs, in a boat how hard they paddle |
  | 8 | revs | engine or propeller, a minute; 0 without one |
  | 9 | gear | 0 none or neutral, 1 up from first (always 1 for the scooter's belt drive once it pulls), -1 reverse |
  | 10 | slip | 0..1, how far the tyres are past their grip: 0 holding, 1 sliding or spinning freely |
  | 11 | surface | 0 asphalt, 1 paving, 2 dirt or gravel, 3 grass, 4 wood, 5 water, 6 air (wheels or wings off the ground), 7 stone |
  | 12 | suspension | how fast the springs move now, m/s, never negative |
  | 13 | brake | 0..1 |
  | 14 | wetness | of the ground, 0..1 |
  | 15 | wind | at the player, m/s (over the ground, without the ride's own speed) |
- `set_others(records: Float32Array)`: everyone else, `[id, x, y, z, h, v, s, e]` per player, as received (the engine interpolates).
- `others_on_screen()` → `[id, sx, sy, visible]` per remote player, in CSS pixels, for the page's name tags and bubbles.
- `sounds_near()` → `[id, kind, x, y, z, speed, heading, stroke]` for the eight loudest rides within 140 m of the player, for the page's sound; new ten times a second. Kinds: 0 scooter, 1 motorbike, 2 petrol car, 3 electric car, 4 diesel van or three-wheeler, 5 rowing boat (its stroke 0..1), 6 city bus or tipper, 7 fast car. Ids stay with a ride: street traffic from 0, the boatmen's boats from 1000, other players from 2000. Readers must ignore kinds they don't know.
- `set_emote(id)`: the player's own emote (0 stops it).
- `set_rides(records: Float32Array)`: which machines everyone else has, `[id, r]` per player (`r` as in `pose`).
- `take_events()` → `[kind, a, b]` records since the last call: kind 1 = ring flight finished (a = seconds, b = rings passed), kind 2 = plane crash, put back at the airport (a = airport index), kind 3 = at an airport (a = airport index; b = 0 on entering its area, b = 1 when P is pressed there: offer the flights), kind 4 = left it, kind 5 = ring flight started (a = rings in the course), kind 6 = ring passed (a = rings passed so far, b = seconds since the start), kind 7 = P pressed away from an airport (the page says where to go), kind 8 = a ring flight left before its last ring (a = rings passed: the player chose another flight or got out of the plane; nothing to score). Airport indices follow `content/airports.json`. Paragliding (S12): kind 20 = at the launch and 25 = on the landing field (b = 0 on arriving, 1 when F is pressed there: offer the choices), 21 and 26 = left them, 22 = airborne, 23 = landed (a = metres from the target, b = how hard, m/s; `glide_state` has the rest), 24 = a soft reset in 0.45 s (a = 1 water, 2 a house: fade out until on foot again). Knocks: kind 30 = hit (a = m/s of speed lost, b = what: 0 wall, 1 vehicle, 2 person, 3 loose thing, 4 kerb, 5 ground after a jump, 6 water), kind 31 = bump (a = how fast the wheel was thrown up or dropped, m/s; b = surface, as `state()[11]`). A scrape or a rough stretch sends at most about five a second. Readers must ignore kinds they don't know. Kind 33 = the player's car is now another (a = which of the page's cars it sounds like), kind 34 = the camera went under the lake (a = 1) or came out of it (a = 0).
- `look_round(left, up)` turns the view by so many radians: to the left, and up to see from higher (src/core/gaze.ts). On foot, W A S D go by the way the camera looks.
- `choose_flight(kind)`: the page's answer at an airport: 1 fly your own plane, 2 ride as a passenger, 3 the ring flight (from the course's own airport, whichever airport the player is at). Each puts the player in the plane on the runway threshold, engine idling; outside an airport area it does nothing. A ring flight's clock starts here; a crash during it puts the plane back on the runway and starts it again (kind 2, then kind 5). Getting out of the plane, or choosing again, ends a ring flight (kind 8) or a passenger flight. Esc, or F in the air, skips a passenger flight to its final approach (F on the ground gets out); it ends stopped on the runway with the player at the controls. Choosing works on foot too.
- `load_glide(data)`: before `load_city`, the city's paragliding places (format in `engine/game/src/paraglide.rs`; empty for none). `choose_glide(kind)`: at the launch, 1 fly yourself, 2 with a local pilot. `glide_state()` → phase (0 launch, 1 air, 2 landed), height above the ground, climb, seconds flown, metres gained, metres to the target, its direction, tandem, how far the wing is up, left and right brake.
- `load_airports(airports, course, sights)`: before `load_city`, the city's airports, ring course and scenic flight's sights in the ground's metres (format in `engine/game/src/lib.rs`); the page sends empty arrays for a city without airports.

## People of Pokhara: faces and dress

Every body in `pipeline/people/cast.ts` has a face of its own, and each look in the game alters the head and skin tone a little. A face never stands for a community: features and skin tones vary inside each. Most walkers wear today's clothes; one in sixteen, and some of the boats' passengers to Tal Barahi, are dressed for an occasion.

| Dress | As made | Source |
| --- | --- | --- |
| Gurung woman | Velvet cholo (maroon or blue), checked gunyu, blue patuki, dark tikis, ghalek over the left shoulder, coral and green bead strings, gold at the ears and brow | [Kathmandu Post, 2023](https://kathmandupost.com/life--style/2023/05/06/traditional-gurung-attire-at-a-crossroads-as-modernity-seeps-in), [PieceWork on Ghandruk](https://pieceworkmagazine.com/evolving-dress-traditions-in-nepal/), photo [Ghatu dance](https://commons.wikimedia.org/wiki/File:Ghatu_Dance.jpg) |
| Gurung man | White bhoto and kachhad, bhangra crossed over the chest with its bag behind, black waistcoat, topi | Kathmandu Post, as above |
| Magar woman | Cholo, dark checked lungi, yellow patuka, red ghalek, white pachhyauri on the left shoulder, beads and gold | [Global Press Journal](https://globalpressjournal.com/asia/nepal/young-women-of-nepal-s-magar-ethnic-group-proudly-don-traditional-clothes-prompting-a-fashion-trend/), photos [Magar girls](https://commons.wikimedia.org/wiki/File:Indigenous_magar_girls_of_Nepal.JPG), [Kauda dance](https://commons.wikimedia.org/wiki/File:Kauda_dance.jpg) |
| Magar man | White bhoto and kachhad, black waistcoat and topi, a white cloth on the shoulder | Photo [Magar attire](https://commons.wikimedia.org/wiki/File:In_a_traditional_magar_attire_02.jpg) |
| Newar woman | Haku patasi (black, red border), striped blouse tied across, white patuka, the ga across the chest, right arm free | [Onlinekhabar, 2021](https://english.onlinekhabar.com/haku-patasi-traditional-wear-nepal.html), photo [Newa women](https://commons.wikimedia.org/wiki/File:A_group_of_newa_woman.jpg) |
| Newar man | Tapalan and suruwal, white patuka, black waistcoat and topi | [Newar traditional clothing](https://en.wikipedia.org/wiki/Newar_traditional_clothing) |
| Tamang woman | Blue cholo, dark red gunyu in horizontal bands, yellow patuka, round felt hat with a turned-up brim, gold at the ears and brow, beads | [Onlinekhabar, ethnic costumes](https://english.onlinekhabar.com/major-ethnic-costumes-of-nepal.html), photos [Tamang couple](https://commons.wikimedia.org/wiki/File:Tamang_couple_in_traditional_attire.jpg), [Basantapur](https://commons.wikimedia.org/wiki/File:A_women_wearing_traditional_Tamang_Costume_at_Basantapur_Durbar_Square_02.jpg) |
| Tamang man | Long cream shirt, sleeveless waistcoat of undyed wool bound in brown, the same hat | Photo Tamang couple; [Tamang Buddhist Federation](https://www.tamangbuddhist.org.np/tamang-traditional-attire/) |
| Tibetan and Sherpa woman | Light blouse, dark blue sleeveless chuba, sash, the striped pangden in front (a married woman's) | Onlinekhabar, as above; [Sherpa fashion](https://khumbule.com/?p=261); photo [Cultural dress in Nepal](https://commons.wikimedia.org/wiki/File:Cultural_Dress_in_Nepal.jpg) |
| Gunyu cholo (Bahun, Chhetri, Dalit women, and shared by many) | Maroon cholo, a full gunyu printed with flowers, yellow patuka, green pote | Photos [Nepali culture](https://commons.wikimedia.org/wiki/File:Nepali_culture.JPG), [Traditional dress](https://commons.wikimedia.org/wiki/File:Traditional_dress_Nepal.jpg) |
| Tharu woman (after the Rana Tharu) | White blouse with patchwork, skirt in navy, white, yellow and green bands, dark shawl | Photo [Rana Tharu](https://commons.wikimedia.org/wiki/File:N%C3%A9pal_rana_tharu1429a.jpg), [Onlinekhabar, Tharu dresses](https://english.onlinekhabar.com/sushila-chaudhary-tharu-dresses-nepal.html) |
| Tharu and Madhesi man | Shirt, white dhoti, checked gamcha round the neck | Onlinekhabar, Tharu dresses |
| Thakali | No set of its own: sources give the blouse, lungi and shawl for women every day, and daura suruwal with a waistcoat for men, both here | [Thakali people](https://en.wikipedia.org/wiki/Thakali_people), [Himalayan Times](https://thehimalayantimes.com/opinion/thakalis-who-are-they) |
| Monk | Maroon robe and shawl over an ochre vest, the right arm bare, head shaved. On the street only, not in the wardrobe | Common monastic dress; no source read for it yet |
| Every day, older women | Blouse, printed lungi, patuka, shawl | PieceWork, as above |

For a Nepali reader to check:

- Gurung: which shoulder the ghalek goes over; the tikis (sources name it, none shows how it hangs); whether men wear the bhangra crossed as made, and which topi.
- Magar: sources disagree on men's dress (kachhad here); which way the red ghalek and white cloth go for women; dress differs between regions.
- Newar: the haku patasi's length (one source says just past the knee, photos show the ankle; made at mid-calf) and the colour of the shawl.
- Whether festive jewellery looks right on a temple visit, and whether any face reads as a caricature.
- No khukuri is worn: none of the sources shows it in ordinary use in town today.

- Tamang: the hat's shape and band, and whether the bands of the gunyu are right; the federation's own words for the garments differ from the ones used here.
- Tibetan and Sherpa: Sherpa married women also wear an apron behind, which isn't made; the blouse's colour.
- Tharu: the patchwork and bands follow one Rana Tharu photo; Dangaura and Chitwan dress differ and aren't made. The dhoti is worn here as a plain fall of cloth, not drawn between the legs.
- Every Nepali name in `content/wardrobe.json`.

### The wardrobe

On foot, a tap or click on your own person (or O, or Clothes in the touch menu) opens it (`src/core/wardrobe.ts`). A look is five indexes into `content/wardrobe.json`: outfit, face, skin, hair, colour. It is kept in `localStorage` (`saptara.look`).

- Client to server: `{t:'look', look:[outfit, face, skin, hair, colour]}` after `joined` and on a change. The server drops one outside `content/wardrobe.json`, counts it as a bad message, and limits the rate with the other requests.
- Server to client: `{t:'look', id, look}` to everyone else in the world; `look` (or null) with each player in `joined`, and in `enter`. Older pages ignore both; a player who never chose keeps the look their id gives.
- Engine: `wear(outfit, face, skin, hair, colour)`; `set_looks(records)` with `[id, ...look]` for everyone, each time; `player_on_screen()` gives the box round the player's own person.

### Sky and weather

Everyone's sky comes from the clock alone (decision 0022), so nothing is sent: any two pages on "Live" have the same hour, rain, wind and lightning at the same moment. A player who picks an hour or a weather sees and hears that one instead. The formulas and their tests are in `engine/sim/src/sky.rs`.

**In the engine**, read the resource `weather::Air` (`Res<Air>`, set in `PostUpdate`): `night`, `wet`, `rain` (each 0..1), `gust` (the wind at the player, m/s along x = east and z = south), `wind.at(x, z, up)` (the wind anywhere, `up` metres above the ground, with gusts that travel across the valley), `strike` (the last lightning and the way to it from the player, for 40 s), `light` (the sky's colours, and `light.weather` for cloud, haze, veil and storm).

**On the page**, `SkyControl.frame()` (`src/core/sky.ts`) returns a `SkyNow` with every value named, the same object each frame; tests get the raw numbers from `__saptaraGame.sky()`. Both come from the export `sky_state()`:

| Index | Value |
|---|---|
| 0 | hour in Nepal, 0..24 |
| 1 | the sun's height, degrees |
| 2 | how dark it is, 0 day to 1 night |
| 3, 4 | cloud cover; haze (0..1) |
| 5 | rain, 0..1: light to about 0.3, a downpour from about 0.7 |
| 6 | how wet the ground is, 0..1: it dries over about 45 minutes |
| 7 | how far cloud hides the snow range, 0 clear to 1 hidden |
| 8 | how thundery it is, 0..1 |
| 9, 10 | the wind at the player, m/s, along x (east) and z (south): the way it blows to |
| 11 | the last lightning's number; a new number is a new flash, 0 is none in the last 40 s |
| 12 | seconds since that flash |
| 13, 14 | the way to it from the player, m, along x and z; its thunder arrives after distance / 340 seconds |

The other exports: `set_clock(unix)` every frame, `set_sky(hour, weather, pace)` (hour below 0 is the real one; weather 0 real, 1 clear, 2 hazy, 3 downpour, 4 light rain, 5 just after rain; a chosen hour's clock then runs `pace` times as fast as ours, 0 holds it). A reader must cope with a shorter array from an older engine.
