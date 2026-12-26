# Credits

Every third-party data source and asset used in Saptara, with its license. Add a line in the same PR that adds the asset. Third-party assets must be free to use: CC0, public domain, or a licence that only asks for credit ([ADR 0009](docs/decisions/0009-free-assets.md)). Data sources keep their own licences.

## Data

| Source | Used for | License |
| --- | --- | --- |
| [ESA WorldCover 2021](https://esa-worldcover.org) Sentinel-2 cloud-free composite, © ESA WorldCover project / Contains modified Copernicus Sentinel data (2021) processed by ESA WorldCover consortium | Satellite imagery on the landing map and colour-adjusted, reprojected ground cover in Pokhara (pipeline/landing-map/build-cover.ts) | CC BY 4.0 |
| Photos of famous places, from [Wikimedia Commons](https://commons.wikimedia.org): authors and licences in [docs/credits/place-photos.md](docs/credits/place-photos.md) | The landing page: the place cards in its city views, and the two cities in its list | CC BY-SA 3.0/4.0, CC0 (each photo's own) |
| [Yatra One](https://fonts.google.com/specimen/Yatra+One), © 2014 The Yatra Project Authors | Place names, numerals and Play (src/ui/fonts, a Latin and Devanagari subset) | OFL 1.1 |
| [Barlow Condensed](https://github.com/jpt/barlow) by Jeremy Tribby | Titles and map names on the landing page, and the SAPTARA logo (converted to outlines) | OFL 1.1 |
| © OpenStreetMap contributors | Roads, buildings and water, including the landing map's city views, and the wards behind Pokhara's areas (`content/areas.json`) | ODbL 1.0 |
| [Overture Maps Foundation](https://overturemaps.org) buildings theme (release 2026-11-18.0), which conflates OpenStreetMap with Google Open Buildings and Microsoft Global ML Building Footprints | Satellite-detected building outlines where OpenStreetMap has none ([ADR 0020](docs/decisions/0020-whole-city-buildings.md)) | ODbL 1.0 |
| [Google Open Buildings 2.5D Temporal](https://sites.research.google/gr/open-buildings/temporal/) (2023), which uses Copernicus Sentinel data (2016–2023) processed by ESA | Building heights, and where row houses fill gaps along busy roads ([ADR 0020](docs/decisions/0020-whole-city-buildings.md)) | ODbL 1.0 (dual-licensed CC BY 4.0 and ODbL 1.0; used under ODbL) |
| © OpenStreetMap contributors, via the OpenStreetMap API by element id | Where Pokhara's landmarks stand and Tal Barahi's island (`content/landmarks.json`) | ODbL 1.0 |
| Photos on [Wikimedia Commons](https://commons.wikimedia.org) (Barahi Temple (9191444126), Barahi Temple Island, Lake and Mountain, Barahi temple pokhara, Barahi1, Barahi Island Temple, Phewa Lake, Peace Pagoda Pokhara, World Peace Pagoda in Pokhara, Bindhyabasini Temple (9048739188)); the World Peace Pagoda's height from Wikipedia (Shanti Stupa, Pokhara) | Looked at for the landmarks' shapes, proportions and colours; no image is shipped | Each photo's own (CC BY-SA, CC BY); text CC BY-SA 4.0 |
| Photos of Lakeside and its boats on [Wikimedia Commons](https://commons.wikimedia.org), each with its author and licence in [docs/design/stages](docs/design/stages) | Looked at for the ghat, its boats and the start street; no image is shipped | Each photo's own (CC BY-SA, CC BY) |
| Survey Department of Nepal and UN Resident Coordinator's Office in Nepal, via [OCHA HDX cod-ab-npl](https://data.humdata.org/dataset/cod-ab-npl), simplified copy from [nepali-geo-pro-max](https://github.com/l3lackcurtains/nepali-geo-pro-max) (MIT) | Province boundaries on the landing map (2020 official map) | CC BY-IGO 3.0 |
| [Terrain Tiles](https://registry.opendata.aws/terrain-tiles/) (Mapzen/Tilezen) on AWS Open Data: SRTM and GMTED2010 terrain data courtesy of the U.S. Geological Survey; ETOPO1 by the U.S. National Oceanic and Atmospheric Administration | Elevation on the landing map | Credit required ([terms](https://github.com/tilezen/joerd/blob/master/docs/attribution.md)) |
| Copernicus GLO-30 DEM (© DLR e.V. / Airbus, provided under COPERNICUS by the European Union and ESA) | Terrain and mountain skyline (pipeline/landing-map/build-range.ts) | Copernicus DEM licence |
| Modified Copernicus Sentinel-2 data (2025), processed by ESA, from the [Sentinel-2 COGs on AWS](https://registry.opendata.aws/sentinel-2-l2a-cogs/) | Pokhara from the air while a ride loads, `public/landing/views` (pipeline/landing-map/build-views.ts), and the snow on the range (build-range.ts) | [Copernicus Sentinel data terms](https://sentinels.copernicus.eu/documents/247904/690755/Sentinel_Data_Legal_Notice) (free, full and open) |
| [Yatra One](https://fonts.google.com/specimen/Yatra+One), © 2014 The Yatra Project Authors | Place names, numerals and Play (src/ui/fonts, a Latin and Devanagari subset) | OFL 1.1 |

## Assets

| Asset | Author | License | Used in |
| --- | --- | --- | --- |
| The film on the first page (`public/landing/film*`) | Pokhara contributors; recorded in the game itself | CC0 1.0 | The first page |
| The place games' surfaces (`public/games/slab-*`, `paving-*`): [gravel_concrete_03](https://polyhaven.com/a/gravel_concrete_03), [rock_tile_floor](https://polyhaven.com/a/rock_tile_floor); `board-*` is cut from the first by `pipeline/games/build-textures.ts` | Poly Haven contributors | CC0 1.0 | The place games |
| The place games' light (`public/games/shade.hdr`): [sunny_vondelpark](https://polyhaven.com/a/sunny_vondelpark) | Poly Haven contributors | CC0 1.0 | The place games |
| Bagh-chal's tiger and goat (`public/games/*.mesh`), sculpted by `pipeline/games/build-pieces.ts` | Saptara contributors | CC0 1.0 | Bagh-chal |
| The voices of the named characters (`public/voices/<character>-*.mp3`, words in `content/characters.json`), of shopkeepers and passers-by (words in `content/voices.json`) and of the host (`public/voices/host-*.mp3`, words in `content/host.json`) | Saptara contributors; AI-generated speech by Ampixa's Eka ([`ampixa/audio8-nepali`](https://huggingface.co/ampixa/audio8-nepali), made with Audio8 TTS under the Audio8 Community License), rendered by `pipeline/voices/characters.py`. The voices are invented, each altered in pitch and size from the sample nep_0546 of Google's [OpenSLR 43](https://www.openslr.org/43/) (CC BY-SA 4.0) | CC BY-SA 4.0 | The people at their places in Pokhara |
| `public/people/` (the people's bodies, skins, eyes, hair and most of their clothes, reshaped, simplified and baked into one mesh file and atlas by `pipeline/people/`) | [MakeHuman](http://www.makehumancommunity.org)'s base mesh, targets, rig and [system assets](https://static.makehumancommunity.org/assets/assetpacks.html) by Data Collection AB, Joel Palmius, Jonas Hauquier and others, and from its community's packs: clothes and shoes by MargaretToigo (toigo_*), polo shirt by Namuhekam, [tunic](http://www.makehumancommunity.org/node/1763) by WDG, [hair bun](http://www.makehumancommunity.org/node/2477) by RehmanPolanski, [double braid](http://www.makehumancommunity.org/node/1336) by Elvaerwyn, [motorcycle helmet](http://www.makehumancommunity.org/node/2025) by culturalibre after kveidem, short hair (culturalibre_hair_02) also by culturalibre | CC0 1.0, as each asset's page states (the tunic, bun, braid and short hair files still carry the fitting tool's default licence comment) |

## Photographed surfaces and plants

From [Poly Haven](https://polyhaven.com/license), all [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/). Cropped, graded and packed by `pipeline/textures/` (surfaces: downsized to 512 px, colour evened out, paint-ready ones greyed; plants: rendered from their models and arranged into leaf sprays, grass and weeds; goods: rendered into the shops' interiors).

| Asset | Author | Licence | Used in |
| --- | --- | --- | --- |
| [Painted Plaster Wall](https://polyhaven.com/a/painted_plaster_wall) | Amal Kumar | CC0 1.0 | `public/textures/surfaces.webp`, `relief.webp`: walls, roofs, roads, paving, ground |
| [Worn Mossy Plasterwall](https://polyhaven.com/a/worn_mossy_plasterwall) | Amal Kumar | CC0 1.0 | `public/textures/surfaces.webp`, `relief.webp`: walls, roofs, roads, paving, ground |
| [Concrete Wall 007](https://polyhaven.com/a/concrete_wall_007) | Dario Barresi, Rico Cilliers, Charlotte Baglioni | CC0 1.0 | `public/textures/surfaces.webp`, `relief.webp`: walls, roofs, roads, paving, ground |
| [Red Brick](https://polyhaven.com/a/red_brick) | Rob Tuytel | CC0 1.0 | `public/textures/surfaces.webp`, `relief.webp`: walls, roofs, roads, paving, ground |
| [Corrugated Iron 02](https://polyhaven.com/a/corrugated_iron_02) | Jenelle van Heerden, Sergej Majboroda | CC0 1.0 | `public/textures/surfaces.webp`, `relief.webp`: walls, roofs, roads, paving, ground |
| [Painted Metal Shutter](https://polyhaven.com/a/painted_metal_shutter) | Dario Barresi, Rico Cilliers, Charlotte Baglioni | CC0 1.0 | `public/textures/surfaces.webp`, `relief.webp`: walls, roofs, roads, paving, ground |
| [Asphalt 01](https://polyhaven.com/a/asphalt_01) | Dario Barresi, Charlotte Baglioni | CC0 1.0 | `public/textures/surfaces.webp`, `relief.webp`: walls, roofs, roads, paving, ground |
| [Concrete Pavement](https://polyhaven.com/a/concrete_pavement) | Charlotte Baglioni | CC0 1.0 | `public/textures/surfaces.webp`, `relief.webp`: walls, roofs, roads, paving, ground |
| [Leafy Grass](https://polyhaven.com/a/leafy_grass) | Charlotte Baglioni | CC0 1.0 | `public/textures/surfaces.webp`, `relief.webp`: walls, roofs, roads, paving, ground |
| [Grass Path 3](https://polyhaven.com/a/grass_path_3) | Rob Tuytel | CC0 1.0 | `public/textures/surfaces.webp`, `relief.webp`: walls, roofs, roads, paving, ground |
| [Rocky Trail](https://polyhaven.com/a/rocky_trail) | Amal Kumar | CC0 1.0 | `public/textures/surfaces.webp`, `relief.webp`: walls, roofs, roads, paving, ground |
| [Leaves Forest Ground](https://polyhaven.com/a/leaves_forest_ground) | Dario Barresi, Dimitrios Savva | CC0 1.0 | `public/textures/surfaces.webp`, `relief.webp`: walls, roofs, roads, paving, ground |
| [Weathered Planks](https://polyhaven.com/a/weathered_planks) | Dario Barresi, Dimitrios Savva | CC0 1.0 | `public/textures/surfaces.webp`, `relief.webp`: walls, roofs, roads, paving, ground |
| [Japanese Camphor Bark](https://polyhaven.com/a/japanese_camphor_bark) | Charlotte Baglioni | CC0 1.0 | `public/textures/surfaces.webp`, `relief.webp`: walls, roofs, roads, paving, ground |
| [Stone Wall](https://polyhaven.com/a/stone_wall) | Dario Barresi, Charlotte Baglioni | CC0 1.0 | `public/textures/surfaces.webp`, `relief.webp`: walls, roofs, roads, paving, ground |
| [Roof Slates 02](https://polyhaven.com/a/roof_slates_02) | Rob Tuytel | CC0 1.0 | `public/textures/surfaces.webp`, `relief.webp`: walls, roofs, roads, paving, ground |
| [Jacaranda Tree](https://polyhaven.com/a/jacaranda_tree) | Rob Tuytel, Rico Cilliers | CC0 1.0 | `public/textures/foliage.webp`: trees, grass, weeds and plants |
| [Island Tree 02](https://polyhaven.com/a/island_tree_02) | Rob Tuytel, Rico Cilliers | CC0 1.0 | `public/textures/foliage.webp`: trees, grass, weeds and plants |
| [Tree Small 02](https://polyhaven.com/a/tree_small_02) | Rico Cilliers | CC0 1.0 | `public/textures/foliage.webp`: trees, grass, weeds and plants |
| [Grass Medium 01](https://polyhaven.com/a/grass_medium_01) | Rob Tuytel, Rico Cilliers | CC0 1.0 | `public/textures/foliage.webp`: trees, grass, weeds and plants |
| [Grass Medium 02](https://polyhaven.com/a/grass_medium_02) | Rico Cilliers | CC0 1.0 | `public/textures/foliage.webp`: trees, grass, weeds and plants |
| [Nettle Plant](https://polyhaven.com/a/nettle_plant) | Rob Tuytel, Rico Cilliers | CC0 1.0 | `public/textures/foliage.webp`: trees, grass, weeds and plants |
| [Shrub 01](https://polyhaven.com/a/shrub_01) | Rico Cilliers | CC0 1.0 | `public/textures/foliage.webp`: trees, grass, weeds and plants |
| [Fern 02](https://polyhaven.com/a/fern_02) | Rob Tuytel, Rico Cilliers | CC0 1.0 | `public/textures/foliage.webp`: trees, grass, weeds and plants |
| [Anthurium Botany 01](https://polyhaven.com/a/anthurium_botany_01) | Rob Tuytel, Rico Cilliers | CC0 1.0 | `public/textures/foliage.webp`: trees, grass, weeds and plants |
| [Periwinkle Plant](https://polyhaven.com/a/periwinkle_plant) | Amal Kumar | CC0 1.0 | `public/textures/foliage.webp`: trees, grass, weeds and plants |
| [Potted Plant 02](https://polyhaven.com/a/potted_plant_02) | Rico Cilliers | CC0 1.0 | `public/textures/foliage.webp`: trees, grass, weeds and plants |
| [Bananas](https://polyhaven.com/a/bananas) | Alexander Shulha | CC0 1.0 | `public/textures/shops.webp`: shop interiors |
| [Brass Goblets](https://polyhaven.com/a/brass_goblets) | Tina | CC0 1.0 | `public/textures/shops.webp`: shop interiors |
| [Brass Pot 01](https://polyhaven.com/a/brass_pot_01) | Rico Cilliers | CC0 1.0 | `public/textures/shops.webp`: shop interiors |
| [Brass Pot 02](https://polyhaven.com/a/brass_pot_02) | Rico Cilliers | CC0 1.0 | `public/textures/shops.webp`: shop interiors |
| [Brass Vase 01](https://polyhaven.com/a/brass_vase_01) | Rico Cilliers | CC0 1.0 | `public/textures/shops.webp`: shop interiors |
| [Brass Vase 03](https://polyhaven.com/a/brass_vase_03) | Rico Cilliers | CC0 1.0 | `public/textures/shops.webp`: shop interiors |
| [Carved Wooden Elephant](https://polyhaven.com/a/carved_wooden_elephant) | Greg Zaal | CC0 1.0 | `public/textures/shops.webp`: shop interiors |
| [Cement Bag](https://polyhaven.com/a/cement_bag) | PierreB3D | CC0 1.0 | `public/textures/shops.webp`: shop interiors |
| [Classic Laptop](https://polyhaven.com/a/classic_laptop) | Arrangemonk | CC0 1.0 | `public/textures/shops.webp`: shop interiors |
| [Cross Pein Hammer](https://polyhaven.com/a/cross_pein_hammer) | Tics | CC0 1.0 | `public/textures/shops.webp`: shop interiors |
| [Dining Chair 02](https://polyhaven.com/a/dining_chair_02) | James Ray Cock | CC0 1.0 | `public/textures/shops.webp`: shop interiors |
| [Food Apple 01](https://polyhaven.com/a/food_apple_01) | Oliver Harries | CC0 1.0 | `public/textures/shops.webp`: shop interiors |
| [Food Lime 01](https://polyhaven.com/a/food_lime_01) | Oliver Harries | CC0 1.0 | `public/textures/shops.webp`: shop interiors |
| [Food Pomegranate 01](https://polyhaven.com/a/food_pomegranate_01) | Oliver Harries | CC0 1.0 | `public/textures/shops.webp`: shop interiors |
| [Garden Hose Wall Mounted 01](https://polyhaven.com/a/garden_hose_wall_mounted_01) | Kuutti Siitonen | CC0 1.0 | `public/textures/shops.webp`: shop interiors |
| [Handsaw Wood](https://polyhaven.com/a/handsaw_wood) | Konrad Szałankiewicz | CC0 1.0 | `public/textures/shops.webp`: shop interiors |
| [Life Jacket](https://polyhaven.com/a/life_jacket) | PierreB3D | CC0 1.0 | `public/textures/shops.webp`: shop interiors |
| [Metal Jerrycan](https://polyhaven.com/a/metal_jerrycan) | Sean Buckley | CC0 1.0 | `public/textures/shops.webp`: shop interiors |
| [Metal Toolbox](https://polyhaven.com/a/metal_toolbox) | Mateusz Sadek | CC0 1.0 | `public/textures/shops.webp`: shop interiors |
| [Modern Ceiling Lamp 01](https://polyhaven.com/a/modern_ceiling_lamp_01) | James Ray Cock | CC0 1.0 | `public/textures/shops.webp`: shop interiors |
| [Pipe Wrench](https://polyhaven.com/a/pipe_wrench) | Will Evarts | CC0 1.0 | `public/textures/shops.webp`: shop interiors |
| [Plastic Broom](https://polyhaven.com/a/plastic_broom) | L | CC0 1.0 | `public/textures/shops.webp`: shop interiors |
| [Plastic Crate 02](https://polyhaven.com/a/plastic_crate_02) | Fabi_G | CC0 1.0 | `public/textures/shops.webp`: shop interiors |
| [Plastic Crate 03](https://polyhaven.com/a/plastic_crate_03) | Pacific Penguin | CC0 1.0 | `public/textures/shops.webp`: shop interiors |
| [Plastic Monobloc Chair 01](https://polyhaven.com/a/plastic_monobloc_chair_01) | Kuutti Siitonen | CC0 1.0 | `public/textures/shops.webp`: shop interiors |
| [Postcard Set 01](https://polyhaven.com/a/postcard_set_01) | James Ray Cock, Jurita Burger | CC0 1.0 | `public/textures/shops.webp`: shop interiors |
| [Potted Plant 04](https://polyhaven.com/a/potted_plant_04) | James Ray Cock | CC0 1.0 | `public/textures/shops.webp`: shop interiors |
| [Round Wooden Table 01](https://polyhaven.com/a/round_wooden_table_01) | Ulan Cabanilla | CC0 1.0 | `public/textures/shops.webp`: shop interiors |
| [Small Lpg Tank](https://polyhaven.com/a/small_lpg_tank) | Ulan Cabanilla | CC0 1.0 | `public/textures/shops.webp`: shop interiors |
| [Tea Set 01](https://polyhaven.com/a/tea_set_01) | James Ray Cock, Rico Cilliers, Jurita Burger | CC0 1.0 | `public/textures/shops.webp`: shop interiors |
| [Throw Pillows 01](https://polyhaven.com/a/throw_pillows_01) | Serhii Khromov | CC0 1.0 | `public/textures/shops.webp`: shop interiors |
| [Yellow Onion](https://polyhaven.com/a/yellow_onion) | Kuutti Siitonen | CC0 1.0 | `public/textures/shops.webp`: shop interiors |

## Field recordings

All cuts are level-matched, faded and encoded as Ogg Opus. Source terms: [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) and [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/). The linked pages identify the original recordings; exact cuts and processing are in `pipeline/audio/build-audio.ts`.

| File | Recording and author | Licence | Edits |
| --- | --- | --- | --- |
| `public/audio/scooter-start.ogg` | [02 motorbike 125 starting-up.wav (the same Yamaha)](https://freesound.org/s/499231/) by 16HPanskaFantys_Tomas | CC0 1.0 | the electric starter and the engine catching, a tenth faster, faded out; Opus |
| `public/audio/roll-asphalt.ogg` | [audi a4 b8 20tdi tyres asphalt medium speed mono.wav](https://freesound.org/s/425398/) by Soundholder | CC BY 3.0 | tyres on asphalt, looped with a blended seam; Opus |
| `public/audio/roll-gravel.ogg` | [tire rolling 1.wav](https://freesound.org/s/390798/) by mhad | CC0 1.0 | a tyre on gravel, looped with a blended seam; Opus |
| `public/audio/roll-stone.ogg` | [cobblestones.wav (a bicycle over them)](https://freesound.org/s/528158/) by gecop | CC0 1.0 | wheels over cobbles, rumble reduced, looped with a blended seam; Opus |
| `public/audio/roll-wood.ogg` | [Skateboard rolling down wooden bridge.wav](https://freesound.org/s/243762/) by Bruno_Garcez | CC0 1.0 | small wheels over the planks of a bridge, looped with a blended seam; Opus |
| `public/audio/roll-wet.ogg` | [Cars driving on a wet road (2).wav](https://freesound.org/s/396489/) by macdaddyno1 | CC0 1.0 | the hiss of tyres on a wet road, looped with a blended seam; Opus |
| `public/audio/squeal.ogg` | [G39-21-Tire Squeals.wav](https://freesound.org/s/438638/) by craigsmith | CC0 1.0 | a tyre squealing, the engine under it filtered out, looped with a blended seam; Opus |
| `public/audio/skid.ogg` | [Braking on gravel (bike).wav](https://freesound.org/s/437537/) by prsvl | CC0 1.0 | a locked wheel sliding on gravel, looped with a blended seam; Opus |
| `public/audio/bumps.ogg` | [Interior of car, driving 15mph, speed bumps, windows open](https://freesound.org/s/620701/) by minimumlabyrinth | CC BY 4.0 | four knocks of the wheels over speed bumps; Opus |
| `public/audio/crash.ogg` | [Scooter_Fall_Over_Impact_Fiberglass_Asphalt.wav](https://freesound.org/s/395040/) by AslakHostaker | CC0 1.0 | a scooter falling over on asphalt; Opus |
| `public/audio/stand.ogg` | [7-1 Motorcycle stand.wav](https://freesound.org/s/498799/) by 16GPanskaMosnova_Lucie | CC0 1.0 | a motorcycle set on its stand; Opus |
| `public/audio/splash.ogg` | [Big Water Splash.wav](https://freesound.org/s/442773/) by qubodup | CC0 1.0 | one splash; Opus |
| `public/audio/steps-asphalt.ogg` | [Footsteps_Walk.wav](https://freesound.org/s/490951/) by Nox_Sound | CC0 1.0 | five single steps on gritty ground; Opus |
| `public/audio/steps-paving.ogg` | [Footsteps_MountainBoots_Tile_Mono_NTG4.wav](https://freesound.org/s/555868/) by Nox_Sound | CC0 1.0 | eight single steps; Opus |
| `public/audio/steps-dirt.ogg` | [Footsteps_MountainBoots_Gravel_Mono_NTG4.wav](https://freesound.org/s/556002/) by Nox_Sound | CC0 1.0 | eight single steps; Opus |
| `public/audio/steps-grass.ogg` | [Footsteps_MountainBoots_Grass_Mono_NTG4.wav](https://freesound.org/s/556042/) by Nox_Sound | CC0 1.0 | eight single steps; Opus |
| `public/audio/steps-wood.ogg` | [Hiking Boot Footsteps on Wooden Planks](https://freesound.org/s/521589/) by Fission9 | CC0 1.0 | six single steps; Opus |
| `public/audio/steps-stone.ogg` | [Footsteps_MountainBoots_Rock_Walk_Long_Mono.wav](https://freesound.org/s/558472/) by Nox_Sound | CC0 1.0 | eight single steps; Opus |
| `public/audio/scooter.ogg` | [Moto accelerating (an Italika scooter)](https://freesound.org/s/343686/) by ElementRS2 | CC BY 4.0 | its pulls and overruns from 1,700 to 8,000 rpm, clipped peaks restored, evened out in level and cut together; its idle is [a Yamaha YBR 125](https://freesound.org/s/499236/) by 16HPanskaFantys_Tomas, CC0 1.0; Opus |
| `public/audio/bike-horn.ogg` | [MZ ETZ250 motorcycle horn](https://freesound.org/s/414264/) by Silbad | CC BY 4.0 | one press: its attack, then a loop of its steady tone; turned down; Opus |
| `public/audio/car-idle.ogg` | [peugot 206 car interior open window accelerating aggressively and driving hastefully](https://freesound.org/s/176635/) by jorickhoofd | CC BY 4.0 | idle; cut to whole firing cycles, its revs held steady by resampling, and looped with a blended seam; Opus |
| `public/audio/car-low.ogg` | [peugot 206 car interior open window accelerating aggressively and driving hastefully](https://freesound.org/s/176635/) by jorickhoofd | CC BY 4.0 | easing off at low revs; cut to whole firing cycles, its revs held steady by resampling, and looped with a blended seam; Opus |
| `public/audio/car-mid.ogg` | [peugot 206 car interior open window accelerating aggressively and driving hastefully](https://freesound.org/s/176635/) by jorickhoofd | CC BY 4.0 | cruising; cut to whole firing cycles, its revs held steady by resampling, and looped with a blended seam; Opus |
| `public/audio/car-high.ogg` | [peugot 206 car interior open window accelerating aggressively and driving hastefully](https://freesound.org/s/176635/) by jorickhoofd | CC BY 4.0 | pulling hard; cut to whole firing cycles, its revs held steady by resampling, and looped with a blended seam; Opus |
| `public/audio/car-horn.ogg` | [peugot 206 car exterior engine stationary horn claxon reverb](https://freesound.org/s/176638/) by jorickhoofd | CC BY 4.0 | one press: its attack, then a loop of its steady tone; turned down; Opus |
| `public/audio/pass-bike.ogg` | [Jerry Honda 125 slow follow & ride off](https://freesound.org/s/574325/) by 3bagbrew | CC0 1.0 | a 125 single at low revs from close behind; cut to whole firing cycles, its revs held steady by resampling, and looped with a blended seam; Opus |
| `public/audio/pass-car.ogg` | [Car Fiat Punto pass by](https://freesound.org/s/534125/) by extrafonia2 | CC0 1.0 | a small petrol car just past; cut to whole firing cycles, its revs held steady by resampling, and looped with a blended seam; Opus |
| `public/audio/pass-diesel.ogg` | [Truck-Diesel 10dodge idle](https://freesound.org/s/478130/) by canucklovingbrit | CC0 1.0 | a diesel ticking over, looped with a blended seam; Opus |
| `public/audio/pass-truck.ogg` | [20131120 LKW ZoomH1XY](https://freesound.org/s/208765/) by Soundscape_Leuphana | CC0 1.0 | a lorry's big diesel; cut to whole firing cycles, its revs held steady by resampling, and looped with a blended seam; Opus |
| `public/audio/v8-idle.ogg` | [Henkilöauto, lähtö, ulko / A car, door, start, idling, pulling away, exterior, Dodge Charger 471 V8](https://freesound.org/s/325097/) by YleArkisto | CC BY 4.0 | idle, its treble raised; cut to whole firing cycles, its revs held steady by resampling, and looped with a blended seam; Opus |
| `public/audio/v8-pull.ogg` | [Henkilöauto, lähtö, ulko / A car, door, start, idling, pulling away, exterior, Dodge Charger 471 V8](https://freesound.org/s/325097/) by YleArkisto | CC BY 4.0 | pulling away, its treble raised; cut to whole firing cycles, its revs held steady by resampling, and looped with a blended seam; Opus |
| `public/audio/v8-coast.ogg` | [Henkilöauto, lähtö, ulko / A car, door, start, idling, pulling away, exterior, Dodge Charger 471 V8](https://freesound.org/s/325097/) by YleArkisto | CC BY 4.0 | rolling away, its treble raised; cut to whole firing cycles, its revs held steady by resampling, and looped with a blended seam; Opus |
| `public/audio/car-coast.ogg` | [peugot 206 car interior open window accelerating aggressively and driving hastefully](https://freesound.org/s/176635/) by jorickhoofd | CC BY 4.0 | falling revs; cut to whole firing cycles, its revs held steady by resampling, and looped with a blended seam; Opus |
| `public/audio/plane-outside.ogg` | [Propeller plane and birds singing](https://commons.wikimedia.org/wiki/File:Propeller_plane_and_birds_singing.ogg) by ezwa | Public domain | exterior pass, isolated blade beat (50–650 Hz), pitch stabilised and looped; Opus |
| `public/audio/plane-cruise.ogg` | [Small Aircraft Katana DV20 - inside](https://freesound.org/s/369483/) by Alcappuccino | CC0 1.0 | cruise power; cut to whole propeller cycles, its revs held steady by resampling, and looped with a blended seam; Opus |
| `public/audio/plane-climb.ogg` | [Small Aircraft Katana DV20 - inside](https://freesound.org/s/369483/) by Alcappuccino | CC0 1.0 | climb power; cut to whole propeller cycles, its revs held steady by resampling, and looped with a blended seam; Opus |
| `public/audio/helicopter.ogg` | [Sea-king Helicopter](https://freesound.org/s/333505/) by Sandermotions | CC0 1.0 | its closest stretch, evened out in level and looped with a blended seam; Opus |
| `public/audio/wind.ogg` | [Car Strong Wind Noise.mp3](https://freesound.org/s/439242/) by FunWithSound | CC0 1.0 | a stretch of rushing wind, looped with a blended seam; Opus |
| `public/audio/paddle-1.ogg` | [200906 Water waves lapping, lake, gentle, close, PEC 9am.flac](https://freesound.org/s/568819/) by TRP | CC0 1.0 | isolated close splash for a paddle stroke, faded; Opus |
| `public/audio/paddle-2.ogg` | [200906 Water waves lapping, lake, gentle, close, PEC 9am.flac](https://freesound.org/s/568819/) by TRP | CC0 1.0 | second close splash for a paddle stroke, faded; Opus |
| `public/audio/town.ogg` | [AMB-Street,Car,Bike,Horn,People,MetalWorkshop-Lalitpur,Nepal-14Jul2023,1221H](https://freesound.org/s/731244/) by soundandmelodies | CC0 1.0 | a stretch of a Nepali street (scooters, horns, voices), its sides balanced, close passes held back, looped with a blended seam; Opus |
| `public/audio/lake.ogg` | [200906 Water waves lapping, lake, gentle, close, PEC 9am.flac](https://freesound.org/s/568819/) by TRP | CC0 1.0 | a stretch of small waves on a lake shore, rumble removed, splash peaks compressed, softened above 6 kHz and looped; Opus |
| `public/audio/hills.ogg` | [Dawn Chorus From Himalayan Foothills](https://freesound.org/s/429048/) by Calcuttan | CC BY 4.0 | birdsong, rumble and shrill highs reduced, looped with a blended seam; Opus |
| `public/audio/rain.ogg` | [Rainstorm hitting pavement_2.wav](https://freesound.org/s/518422/) by jdsutter | CC0 1.0 | heavy monsoon rain on a pavement, rumble and hiss reduced, looped with a blended seam; Opus |
| `public/audio/bazaar.ogg` | [Nepal, children and adults in the city street talking, scooters, bicycles, horns, bells](https://freesound.org/s/385127/) by YleArkisto | CC BY 4.0 | a stretch of a Nepali street with people talking, loud moments held back, looped with a blended seam; Opus |
| `public/audio/cafes.ogg` | [Greenwich Inn Patio (Kathmandu)](https://freesound.org/s/387566/) by dkaufman | CC0 1.0 | a stretch of talk on a patio in Kathmandu, looped with a blended seam; Opus |
| `public/audio/aarti.ogg` | [BR 061 India Varanasi (bells and gongs in a Hindu temple)](https://freesound.org/s/440148/) by kevp888 | CC BY 4.0 | a stretch of a temple’s bells and gongs, looped with a blended seam; Opus |
| `public/audio/night.ogg` | [night bird grasshopper (Nepal at night)](https://freesound.org/s/499711/) by isohoo | CC0 1.0 | crickets and night birds, the noise under them filtered, looped with a blended seam; Opus |
| `public/audio/frogs.ogg` | [Rice Patty Frogs 20 s.](https://freesound.org/s/215174/) by john9 | CC BY 3.0 | frogs in a rice field, looped with a blended seam; Opus |
| `public/audio/thunder.ogg` | [NM-Mejor-Lado-Thunder-01](https://freesound.org/s/194849/) by aaronstar | CC0 1.0 | one long roll, coming back from the mountains; Opus |
| `public/audio/dog-1.ogg` | [Quiet night with dogs barking far away](https://freesound.org/s/271365/) by leonelmail | CC0 1.0 | a far-off bark, the hum under it filtered; Opus |
| `public/audio/dog-2.ogg` | [Quiet night with dogs barking far away](https://freesound.org/s/271365/) by leonelmail | CC0 1.0 | two far-off barks, the hum under them filtered; Opus |
| `public/audio/crow-1.ogg` | [kaak.wav](https://freesound.org/s/136259/) by Calcuttan | CC0 1.0 | three calls; Opus |
| `public/audio/crow-2.ogg` | [kaak.wav](https://freesound.org/s/136259/) by Calcuttan | CC0 1.0 | two calls; Opus |
| `public/audio/bulbul-1.ogg` | [Red whiskered bulbul.wav](https://freesound.org/s/27869/) by genghisattenborough | CC BY 4.0 | one call; Opus |
| `public/audio/bulbul-2.ogg` | [Red whiskered bulbul.wav](https://freesound.org/s/27869/) by genghisattenborough | CC BY 4.0 | a phrase; Opus |
| `public/audio/myna.ogg` | [Dubai Birds Common Myna and House Sparrow](https://freesound.org/s/752071/) by qubodup | CC0 1.0 | a bout of chatter; Opus |
| `public/audio/cuckoo.ogg` | [Common hawk cuckoo bird at Nepal](https://freesound.org/s/699449/) by travel_ant | CC0 1.0 | one call, the noise floor filtered; Opus |
| `public/audio/bell.ogg` | [bell_rings.mp3 (a temple bell, Pashupatinath, Kathmandu)](https://freesound.org/s/199901/) by pashupati_007 | CC0 1.0 | one ringing; Opus |
| `public/audio/tap.ogg` | [wooden-taps](https://freesound.org/s/125790/) by alienistcog | CC0 1.0 | four small taps on wood; Opus |
| `public/audio/latch.ogg` | [Metal Latching 1-2](https://freesound.org/s/154447/) by lucaslara | CC0 1.0 | one click of a latch, softened; Opus |
| `public/audio/chime.ogg` | [Finger Cymbals](https://freesound.org/s/175932/) by MirkoMeter84 | CC0 1.0 | one stroke of small finger cymbals; Opus |
| `public/audio/coin.ogg` | [coin sounds](https://opengameart.org/content/coin-sounds) by syncopika | CC0 1.0 | short clink, high-passed and faded; Opus |
| `public/audio/stamp.ogg` | [Office stamp](https://freesound.org/s/514486/) by whammy | CC0 1.0 | one press of an office stamp and its spring back; Opus |
| `public/audio/thump.ogg` | [Thump.mp3](https://freesound.org/s/683031/) by mpuffenbarger | CC0 1.0 | one thump, starting so that it lands with the stamp; Opus |
| `public/audio/page.ogg` | [Page Turn 02.wav](https://freesound.org/s/397549/) by MATRIXXX_ | CC0 1.0 | one page turned; Opus |
| `public/audio/madal-dhin.ogg` | [maadal-01-dhin.wav](https://freesound.org/s/532813/) by pbimal | CC0 1.0 | one stroke; Opus |
| `public/audio/madal-taang.ogg` | [maadal-02-taang.wav](https://freesound.org/s/536028/) by pbimal | CC0 1.0 | one stroke; Opus |
| `public/audio/ghantee.ogg` | [ghantee-10.flac](https://freesound.org/s/547703/) by pbimal | CC0 1.0 | one shake and its ring; Opus |
| `public/audio/stone-1.ogg` | [Thud_metallic_2.wav](https://freesound.org/s/164219/) by Adam_N | CC0 1.0 | one knock; Opus |
| `public/audio/stone-2.ogg` | [hrnek položení.wav](https://freesound.org/s/377500/) by 13GPanska_Nalevajko_Filip | CC0 1.0 | one knock; Opus |
| `public/audio/stone-3.ogg` | [Stacking Plates 03.wav](https://freesound.org/s/322404/) by Glitchedtones | CC0 1.0 | one clack; Opus |
| `public/audio/brass-1.ogg` | [Table Slam.wav](https://freesound.org/s/364835/) by KenRT | CC0 1.0 | one metal knock; Opus |
| `public/audio/brass-2.ogg` | [Metallic_Rattle.wav](https://freesound.org/s/340552/) by mickyman5000 | CC0 1.0 | one short rattle, softened; Opus |
| `public/audio/take.ogg` | [Sound_FX_dish_Plate.wav](https://freesound.org/s/321203/) by tiagusilva37 | CC0 1.0 | two dishes meeting, softened; Opus |
| `public/audio/kite.ogg` | [Bike Flag.wav](https://freesound.org/s/78966/) by RoofDog | CC0 1.0 | a flag fluttering, rumble removed, looped with a blended seam; Opus |
| `public/audio/reel.ogg` | [Fly Fishing Reel Running_5.wav](https://freesound.org/s/507099/) by paulprit | CC0 1.0 | a reel running, looped with a blended seam; Opus |
| `public/audio/swish.ogg` | [Single Clean Light Sword Whoosh](https://freesound.org/s/394877/) by deleted_user_6479820 | CC0 1.0 | one swish; Opus |
| `public/audio/pokhara-song.ogg` | The song of the game's film: [Sarangi.mp3 (played in the streets of Nepal)](https://freesound.org/s/556679/) by captainnoone, then a tune of our own on recorded notes from [VSCO 2 Community Edition](https://github.com/sgossner/VSCO-2-CE) and [VCSL](https://github.com/sgossner/VCSL) by Versilian Studios, with this game's madal | CC0 1.0 | arranged and mixed for the film; Opus |

## Linked, not hosted

| Source | Used for | Terms |
| --- | --- | --- |
| Radio Annapurna, Radio Kantipur and Ujyaalo 90 Network (`content/radio.json`) | The car radio plays each station's own public stream, live from the station | The programmes stay the stations'; Saptara only links the stream each station's own website plays, and copies or hosts nothing |
