// Builds the game's and the landing page's sounds in public/audio from free field recordings: node pipeline/audio/build-audio.ts [names]
//
// Public-domain, CC0 and CC BY recordings (ADR 0009). Fetch only public audio (previews for Freesound)
// into pipeline/.cache/audio (or $AUDIO_CACHE), cuts the part we use, and writes small Opus files. Engines
// are held to one steady speed (`flatten`) and cut to whole firing cycles with a blended seam (`seamless`), so a
// pitch-shifted loop can stand for any revs. Loops carry PAD seconds of their own wrap on both ends, so the codec's
// edges never fall on the loop points: the game loops from PAD to the end minus PAD. Horns keep their attack, then
// loop their steady tone while the key is held. It prints each file's loop data (for src/core/sound.ts) and the
// CREDITS.md rows. Name files to build only those: node pipeline/audio/build-audio.ts scooter steps-wood. Needs ffmpeg
// with libopus.
import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { findCycles, firingRate } from './cycles.ts';
import { flatten, median, peak, rms, seam, seamless, trackFreq } from './dsp.ts';

const SR = 48000;
const PAD = 0.1; // seconds of wrap around every loop (see above); src/core/sound.ts has the same
const MAX_PEAK = 10 ** (-3 / 20); // no file peaks above -3 dBFS
const OUT = new URL('../../public/audio/', import.meta.url).pathname;
const CACHE = process.env.AUDIO_CACHE ?? new URL('../.cache/audio/', import.meta.url).pathname;

type Licence = 'CC0 1.0' | 'CC BY 3.0' | 'CC BY 4.0' | 'Public domain';
interface Source {
  title: string;
  author: string;
  licence: Licence;
}
/** `row`: the clip's place in the open copy of Freesound's free recordings on Hugging Face (benjamin-paine/freesound-laion-640k). */
type Recording = Source & ({ preview: string } | { row: string } | { url: string; page: string });
/** Freesound clips as published in the FSD50K dataset (each clip under its own licence). */
const FSD = 'https://huggingface.co/datasets/Fhrozen/FSD50k/resolve/main/clips';
/** Numeric keys are Freesound ids. */
const SOURCES: Record<string, Recording> = {
  333505: { title: 'Sea-king Helicopter', author: 'Sandermotions', licence: 'CC0 1.0', row: 'train/1993' },
  coin: { title: 'coin sounds', author: 'syncopika', licence: 'CC0 1.0', page: 'https://opengameart.org/content/coin-sounds', url: 'https://opengameart.org/sites/default/files/coinsounds011015.ogg' },
  plane: { title: 'Propeller plane and birds singing', author: 'ezwa', licence: 'Public domain', page: 'https://commons.wikimedia.org/wiki/File:Propeller_plane_and_birds_singing.ogg', url: 'https://upload.wikimedia.org/wikipedia/commons/6/63/Propeller_plane_and_birds_singing.ogg' },
  414264: { title: 'MZ ETZ250 motorcycle horn', author: 'Silbad', licence: 'CC BY 4.0', preview: '414/414264_5810358' },
  176635: { title: 'peugot 206 car interior open window accelerating aggressively and driving hastefully', author: 'jorickhoofd', licence: 'CC BY 4.0', preview: '176/176635_2888453' },
  176638: { title: 'peugot 206 car exterior engine stationary horn claxon reverb', author: 'jorickhoofd', licence: 'CC BY 4.0', preview: '176/176638_2888453' },
  369483: { title: 'Small Aircraft Katana DV20 - inside', author: 'Alcappuccino', licence: 'CC0 1.0', preview: '369/369483_4536481' },
  439242: { title: 'Car Strong Wind Noise.mp3', author: 'FunWithSound', licence: 'CC0 1.0', preview: '439/439242_6456158' },
  731244: { title: 'AMB-Street,Car,Bike,Horn,People,MetalWorkshop-Lalitpur,Nepal-14Jul2023,1221H', author: 'soundandmelodies', licence: 'CC0 1.0', preview: '731/731244_10924423' },
  568819: { title: '200906 Water waves lapping, lake, gentle, close, PEC 9am.flac', author: 'TRP', licence: 'CC0 1.0', preview: '568/568819_97550' },
  429048: { title: 'Dawn Chorus From Himalayan Foothills', author: 'Calcuttan', licence: 'CC BY 4.0', preview: '429/429048_2474372' },
  518422: { title: 'Rainstorm hitting pavement_2.wav', author: 'jdsutter', licence: 'CC0 1.0', preview: '518/518422_4101524' },
  731225: { title: 'AMB-Early Morning,People,Movement,Bells-Indrayani Pith-Kirtipur,Nepal-11Oct2022', author: 'soundandmelodies', licence: 'CC0 1.0', preview: '731/731225_10924423' },
  136259: { title: 'kaak.wav', author: 'Calcuttan', licence: 'CC0 1.0', preview: '136/136259_2474372' },
  27869: { title: 'Red whiskered bulbul.wav', author: 'genghisattenborough', licence: 'CC BY 4.0', preview: '27/27869_205108' },
  752071: { title: 'Dubai Birds Common Myna and House Sparrow', author: 'qubodup', licence: 'CC0 1.0', preview: '752/752071_71257' },
  699449: { title: 'Common hawk cuckoo bird at Nepal', author: 'travel_ant', licence: 'CC0 1.0', preview: '699/699449_15159521' },
  199901: { title: 'bell_rings.mp3 (a temple bell, Pashupatinath, Kathmandu)', author: 'pashupati_007', licence: 'CC0 1.0', preview: '199/199901_3721240' },
  532813: { title: 'maadal-01-dhin.wav', author: 'pbimal', licence: 'CC0 1.0', preview: '532/532813_11830391' },
  536028: { title: 'maadal-02-taang.wav', author: 'pbimal', licence: 'CC0 1.0', preview: '536/536028_11830391' },
  // The places' games.
  164219: { title: 'Thud_metallic_2.wav', author: 'Adam_N', licence: 'CC0 1.0', page: 'https://freesound.org/s/164219/', url: `${FSD}/dev/164219.wav` },
  377500: { title: 'hrnek položení.wav', author: '13GPanska_Nalevajko_Filip', licence: 'CC0 1.0', page: 'https://freesound.org/s/377500/', url: `${FSD}/dev/377500.wav` },
  322404: { title: 'Stacking Plates 03.wav', author: 'Glitchedtones', licence: 'CC0 1.0', page: 'https://freesound.org/s/322404/', url: `${FSD}/dev/322404.wav` },
  364835: { title: 'Table Slam.wav', author: 'KenRT', licence: 'CC0 1.0', page: 'https://freesound.org/s/364835/', url: `${FSD}/eval/364835.wav` },
  340552: { title: 'Metallic_Rattle.wav', author: 'mickyman5000', licence: 'CC0 1.0', page: 'https://freesound.org/s/340552/', url: `${FSD}/dev/340552.wav` },
  321203: { title: 'Sound_FX_dish_Plate.wav', author: 'tiagusilva37', licence: 'CC0 1.0', page: 'https://freesound.org/s/321203/', url: `${FSD}/eval/321203.wav` },
  78966: { title: 'Bike Flag.wav', author: 'RoofDog', licence: 'CC0 1.0', page: 'https://freesound.org/s/78966/', url: `${FSD}/dev/78966.wav` },
  394877: { title: 'Single Clean Light Sword Whoosh', author: 'deleted_user_6479820', licence: 'CC0 1.0', page: 'https://freesound.org/s/394877/', url: `${FSD}/dev/394877.wav` },
  507099: { title: 'Fly Fishing Reel Running_5.wav', author: 'paulprit', licence: 'CC0 1.0', preview: '507/507099_8682843' },
  514486: { title: 'Office stamp', author: 'whammy', licence: 'CC0 1.0', preview: '514/514486_22858' },
  683031: { title: 'Thump.mp3', author: 'mpuffenbarger', licence: 'CC0 1.0', preview: '683/683031_4257513' },
  397549: { title: 'Page Turn 02.wav', author: 'MATRIXXX_', licence: 'CC0 1.0', preview: '397/397549_6142149' },
  547703: { title: 'ghantee-10.flac', author: 'pbimal', licence: 'CC0 1.0', preview: '547/547703_11830391' },
  343686: { title: 'Moto accelerating (an Italika scooter)', author: 'ElementRS2', licence: 'CC BY 4.0', row: 'train/381367' },
  499236: { title: '05 motorbike 125 idle.wav (a Yamaha YBR 125)', author: '16HPanskaFantys_Tomas', licence: 'CC0 1.0', row: 'train/280118' },
  499231: { title: '02 motorbike 125 starting-up.wav (the same Yamaha)', author: '16HPanskaFantys_Tomas', licence: 'CC0 1.0', row: 'train/163857' },
  425398: { title: 'audi a4 b8 20tdi tyres asphalt medium speed mono.wav', author: 'Soundholder', licence: 'CC BY 3.0', row: 'train/296750' },
  390798: { title: 'tire rolling 1.wav', author: 'mhad', licence: 'CC0 1.0', row: 'train/395886' },
  528158: { title: 'cobblestones.wav (a bicycle over them)', author: 'gecop', licence: 'CC0 1.0', row: 'test/47067' },
  243762: { title: 'Skateboard rolling down wooden bridge.wav', author: 'Bruno_Garcez', licence: 'CC0 1.0', row: 'train/299637' },
  396489: { title: 'Cars driving on a wet road (2).wav', author: 'macdaddyno1', licence: 'CC0 1.0', row: 'train/270183' },
  438638: { title: 'G39-21-Tire Squeals.wav', author: 'craigsmith', licence: 'CC0 1.0', row: 'train/258455' },
  437537: { title: 'Braking on gravel (bike).wav', author: 'prsvl', licence: 'CC0 1.0', row: 'train/316434' },
  620701: { title: 'Interior of car, driving 15mph, speed bumps, windows open', author: 'minimumlabyrinth', licence: 'CC BY 4.0', row: 'train/57713' },
  395040: { title: 'Scooter_Fall_Over_Impact_Fiberglass_Asphalt.wav', author: 'AslakHostaker', licence: 'CC0 1.0', row: 'train/454010' },
  498799: { title: '7-1 Motorcycle stand.wav', author: '16GPanskaMosnova_Lucie', licence: 'CC0 1.0', row: 'train/278204' },
  442773: { title: 'Big Water Splash.wav', author: 'qubodup', licence: 'CC0 1.0', row: 'train/198348' },
  490951: { title: 'Footsteps_Walk.wav', author: 'Nox_Sound', licence: 'CC0 1.0', row: 'train/122306' },
  555868: { title: 'Footsteps_MountainBoots_Tile_Mono_NTG4.wav', author: 'Nox_Sound', licence: 'CC0 1.0', row: 'train/272096' },
  556002: { title: 'Footsteps_MountainBoots_Gravel_Mono_NTG4.wav', author: 'Nox_Sound', licence: 'CC0 1.0', row: 'train/140532' },
  556042: { title: 'Footsteps_MountainBoots_Grass_Mono_NTG4.wav', author: 'Nox_Sound', licence: 'CC0 1.0', row: 'train/306437' },
  558472: { title: 'Footsteps_MountainBoots_Rock_Walk_Long_Mono.wav', author: 'Nox_Sound', licence: 'CC0 1.0', row: 'train/106748' },
  574325: { title: 'Jerry Honda 125 slow follow & ride off', author: '3bagbrew', licence: 'CC0 1.0', row: 'train/207406' },
  534125: { title: 'Car Fiat Punto pass by', author: 'extrafonia2', licence: 'CC0 1.0', row: 'train/375447' },
  325097: { title: 'Henkilöauto, lähtö, ulko / A car, door, start, idling, pulling away, exterior, Dodge Charger 471 V8', author: 'YleArkisto', licence: 'CC BY 4.0', row: 'train/3630' },
  208765: { title: '20131120 LKW ZoomH1XY', author: 'Soundscape_Leuphana', licence: 'CC0 1.0', row: 'train/192' },
  478130: { title: 'Truck-Diesel 10dodge idle', author: 'canucklovingbrit', licence: 'CC0 1.0', row: 'train/21472' },
  385127: { title: 'Nepal, children and adults in the city street talking, scooters, bicycles, horns, bells', author: 'YleArkisto', licence: 'CC BY 4.0', row: 'train/369059' },
  440148: { title: 'BR 061 India Varanasi (bells and gongs in a Hindu temple)', author: 'kevp888', licence: 'CC BY 4.0', row: 'train/144233' },
  387566: { title: 'Greenwich Inn Patio (Kathmandu)', author: 'dkaufman', licence: 'CC0 1.0', row: 'test/11650' },
  499711: { title: 'night bird grasshopper (Nepal at night)', author: 'isohoo', licence: 'CC0 1.0', row: 'train/27680' },
  215174: { title: 'Rice Patty Frogs 20 s.', author: 'john9', licence: 'CC BY 3.0', row: 'train/375704' },
  450341: { title: 'country rural night crickets and distant dog bark with nice slap echo', author: 'kyles', licence: 'CC0 1.0', row: 'train/373368' },
  271365: { title: 'Quiet night with dogs barking far away', author: 'leonelmail', licence: 'CC0 1.0', row: 'train/141871' },
  194849: { title: 'NM-Mejor-Lado-Thunder-01', author: 'aaronstar', licence: 'CC0 1.0', row: 'train/270534' },
  125790: { title: 'wooden-taps', author: 'alienistcog', licence: 'CC0 1.0', row: 'train/90805' },
  154447: { title: 'Metal Latching 1-2', author: 'lucaslara', licence: 'CC0 1.0', row: 'train/276064' },
  175932: { title: 'Finger Cymbals', author: 'MirkoMeter84', licence: 'CC0 1.0', row: 'train/39821' },
  521589: { title: 'Hiking Boot Footsteps on Wooden Planks', author: 'Fission9', licence: 'CC0 1.0', row: 'train/137964' },
};

interface Recipe {
  out: string; // public/audio/<out>.ogg
  src: number | string;
  at: number; // seconds into the source
  dur: number;
  what: string; // for CREDITS: what it is and how it was changed
  stereo?: boolean;
  af?: string; // ffmpeg filters on the way in
  kbps?: number;
  /** A loop: `len` seconds (rounded to whole cycles of the steadied line), blended over `fade` seconds. */
  loop?: { len: number; fade: number; noise?: boolean };
  /** Steady the line found between lo and hi Hz (by its harmonic, or the loudness beat for a single); `rpm` per Hz. */
  steady?: { lo: number; hi: number; beat?: boolean; rpmPerHz: number };
  /** A horn: `attack` seconds as recorded, then a `len`-second loop of the steady tone. */
  horn?: { attack: number; len: number; fade: number };
  /** Several takes of one short sound, each starting this many seconds into the source: `SLOT` seconds apart in the file. */
  cuts?: number[];
  /** Loudness: RMS (dBFS) for loops, horns and the first quarter second of each cut, peak for one-shots. */
  level: number;
  fadeOut?: number;
}
const SLOT = 0.5; // src/core/ride-sound.ts has the same

const ENGINE = 'cut to whole firing cycles, its revs held steady by resampling, and looped with a blended seam';
const RECIPES: Recipe[] = [
  // Under the wheels: the tyres on each surface, the tyres past their grip, and the knocks of a rough road.
  { out: 'scooter-start', src: 499231, at: 2.56, dur: 2.1, what: 'the electric starter and the engine catching, a tenth faster, faded out', af: 'highpass=f=30,asetrate=53760,aresample=48000', level: -4, fadeOut: 1 },
  { out: 'roll-asphalt', src: 425398, at: 12, dur: 7, what: 'tyres on asphalt, looped with a blended seam', af: 'highpass=f=90', loop: { len: 6, fade: 0.8, noise: true }, level: -20 },
  { out: 'roll-gravel', src: 390798, at: 0.2, dur: 5, what: 'a tyre on gravel, looped with a blended seam', loop: { len: 4.3, fade: 0.6, noise: true }, level: -20 },
  { out: 'roll-stone', src: 528158, at: 6, dur: 6.6, what: 'wheels over cobbles, rumble reduced, looped with a blended seam', af: 'highpass=f=80,bass=g=-6:f=140', loop: { len: 5.6, fade: 0.8, noise: true }, level: -21 },
  { out: 'roll-wood', src: 243762, at: 11.5, dur: 6, what: 'small wheels over the planks of a bridge, looped with a blended seam', loop: { len: 5, fade: 0.8, noise: true }, level: -20 },
  { out: 'roll-wet', src: 396489, at: 2.5, dur: 6.4, what: 'the hiss of tyres on a wet road, looped with a blended seam', af: 'highpass=f=700,highpass=f=700', loop: { len: 5.4, fade: 0.8, noise: true }, level: -20 },
  { out: 'squeal', src: 438638, at: 23.2, dur: 1.44, what: 'a tyre squealing, the engine under it filtered out, looped with a blended seam', af: 'highpass=f=420,highpass=f=420', loop: { len: 1.15, fade: 0.25, noise: true }, level: -20 },
  { out: 'skid', src: 437537, at: 0.68, dur: 1.02, what: 'a locked wheel sliding on gravel, looped with a blended seam', af: 'highpass=f=80', loop: { len: 0.8, fade: 0.2, noise: true }, level: -20 },
  { out: 'bumps', src: 620701, at: 0, dur: 0, cuts: [12.3, 34.82, 72.62, 98.44], what: 'four knocks of the wheels over speed bumps', af: 'highpass=f=45', level: -20 },
  { out: 'crash', src: 395040, at: 1.13, dur: 1.35, what: 'a scooter falling over on asphalt', af: 'highpass=f=45', level: -3, fadeOut: 0.3 },
  { out: 'stand', src: 498799, at: 1.5, dur: 0.42, what: 'a motorcycle set on its stand', af: 'highpass=f=60', level: -5, fadeOut: 0.15 },
  { out: 'splash', src: 442773, at: 0, dur: 2.1, what: 'one splash', level: -3, fadeOut: 0.5 },
  { out: 'bike-horn', src: 414264, at: 0.2, dur: 1.9, what: 'one press: its attack, then a loop of its steady tone; turned down', horn: { attack: 0.12, len: 0.5, fade: 0.08 }, level: -16 },
  // The car: one small petrol hatchback, from inside with the window open.
  { out: 'car-idle', src: 176635, at: 0.3, dur: 4.4, what: `idle; ${ENGINE}`, af: 'highpass=f=20', loop: { len: 3.5, fade: 0.3 }, steady: { lo: 24, hi: 34, rpmPerHz: 30 }, level: -20 },
  { out: 'car-low', src: 176635, at: 27.0, dur: 2.2, what: `easing off at low revs; ${ENGINE}`, af: 'highpass=f=20', loop: { len: 1.6, fade: 0.25 }, steady: { lo: 65, hi: 95, rpmPerHz: 30 }, level: -20 },
  { out: 'car-mid', src: 176635, at: 33.2, dur: 2.0, what: `cruising; ${ENGINE}`, af: 'highpass=f=20', loop: { len: 1.5, fade: 0.25 }, steady: { lo: 95, hi: 115, rpmPerHz: 30 }, level: -20 },
  { out: 'car-high', src: 176635, at: 11.8, dur: 2.4, what: `pulling hard; ${ENGINE}`, af: 'highpass=f=20', loop: { len: 1.8, fade: 0.25 }, steady: { lo: 110, hi: 135, rpmPerHz: 30 }, level: -20 },
  { out: 'car-horn', src: 176638, at: 6.7, dur: 0.75, what: 'one press: its attack, then a loop of its steady tone; turned down', horn: { attack: 0.08, len: 0.3, fade: 0.06 }, level: -16 },
  { out: 'car-coast', src: 176635, at: 14.2, dur: 3.7, what: `falling revs; ${ENGINE}`, af: 'highpass=f=42', loop: { len: 3.1, fade: 0.35 }, steady: { lo: 98, hi: 125, rpmPerHz: 30 }, level: -20 },
  { out: 'plane-outside', src: 'plane', at: 27.1, dur: 6.2, what: 'exterior pass, isolated blade beat (50–650 Hz), pitch stabilised and looped', af: 'highpass=f=50,lowpass=f=650,lowpass=f=650', loop: { len: 5.4, fade: 0.5 }, steady: { lo: 74, hi: 88, rpmPerHz: 30 }, level: -20 },
  // The plane: a two-seat trainer from the cockpit, at cruise and climb power.
  { out: 'plane-cruise', src: 369483, at: 40, dur: 7, what: `cruise power; ${ENGINE.replace('firing', 'propeller')}`, loop: { len: 6, fade: 0.5 }, steady: { lo: 95, hi: 115, rpmPerHz: 20 }, level: -20 },
  { out: 'plane-climb', src: 369483, at: 97, dur: 7, what: `climb power; ${ENGINE.replace('firing', 'propeller')}`, loop: { len: 6, fade: 0.5 }, steady: { lo: 112, hi: 128, rpmPerHz: 20 }, level: -20 },
  // Everyone else on the road, from beside it (src/core/passing.ts).
  { out: 'pass-bike', src: 574325, at: 7.9, dur: 2.7, what: `a 125 single at low revs from close behind; ${ENGINE}`, af: 'highpass=f=45,dynaudnorm=f=250:g=5', loop: { len: 2.2, fade: 0.3 }, steady: { lo: 17, hi: 24, beat: true, rpmPerHz: 120 }, level: -20 },
  { out: 'pass-car', src: 534125, at: 4.7, dur: 2.7, what: `a small petrol car just past; ${ENGINE}`, af: 'highpass=f=45,dynaudnorm=f=250:g=5', loop: { len: 2, fade: 0.4 }, steady: { lo: 98, hi: 114, rpmPerHz: 30 }, level: -20 },
  { out: 'pass-diesel', src: 478130, at: 1.5, dur: 4.2, what: 'a diesel ticking over, looped with a blended seam', af: 'highpass=f=40', loop: { len: 3.4, fade: 0.6, noise: true }, level: -20 },
  { out: 'pass-truck', src: 208765, at: 6.2, dur: 6.6, what: `a lorry's big diesel; ${ENGINE}`, af: 'highpass=f=30', loop: { len: 5.6, fade: 0.6 }, steady: { lo: 36, hi: 48, rpmPerHz: 20 }, level: -20 },
  { out: 'helicopter', src: 333505, at: 48.5, dur: 7.6, what: 'its closest stretch, evened out in level and looped with a blended seam', af: 'highpass=f=32,dynaudnorm=f=400:g=7:m=4', loop: { len: 6.4, fade: 1, noise: true }, level: -20 },
  // The two big cars: an old eight-cylinder, at rest and pulling away.
  { out: 'v8-idle', src: 325097, at: 8.3, dur: 4.6, what: `idle, its treble raised; ${ENGINE}`, af: 'highpass=f=30,highshelf=f=320:g=12', loop: { len: 3.8, fade: 0.4 }, steady: { lo: 55, hi: 75, rpmPerHz: 15 }, level: -20 },
  { out: 'v8-pull', src: 325097, at: 16.2, dur: 2.8, what: `pulling away, its treble raised; ${ENGINE}`, af: 'highpass=f=36,highshelf=f=320:g=12,dynaudnorm=f=250:g=5', loop: { len: 2.1, fade: 0.35 }, steady: { lo: 125, hi: 165, rpmPerHz: 15 }, level: -20 },
  { out: 'v8-coast', src: 325097, at: 22.6, dur: 4.4, what: `rolling away, its treble raised; ${ENGINE}`, af: 'highpass=f=36,highshelf=f=320:g=12,dynaudnorm=f=250:g=5', loop: { len: 3.6, fade: 0.4 }, steady: { lo: 115, hi: 145, rpmPerHz: 15 }, level: -20 },
  { out: 'wind', src: 439242, at: 20, dur: 9, what: 'a stretch of rushing wind, looped with a blended seam', loop: { len: 8, fade: 1, noise: true }, level: -20 },
  // Boots on each kind of ground, and two close splashes for the paddle entering the water.
  { out: 'steps-asphalt', src: 490951, at: 0, dur: 0, cuts: [0.02, 1.013, 2.009, 3.012, 3.995], what: 'five single steps on gritty ground', level: -26 },
  { out: 'steps-paving', src: 555868, at: 0, dur: 0, cuts: [0.029, 1.074, 3.214, 4.288, 5.391, 6.409, 7.405, 8.435], what: 'eight single steps', af: 'highpass=f=70', level: -26 },
  { out: 'steps-dirt', src: 556002, at: 0, dur: 0, cuts: [0.499, 1.603, 3.718, 4.803, 5.902, 7.059, 8.149, 11.562], what: 'eight single steps', af: 'highpass=f=70', level: -26 },
  { out: 'steps-grass', src: 556042, at: 0, dur: 0, cuts: [1.107, 2.229, 6.474, 11.531, 14.585, 15.673, 16.855, 17.793], what: 'eight single steps', af: 'highpass=f=70', level: -28 },
  { out: 'steps-wood', src: 521589, at: 0, dur: 0, cuts: [0.104, 0.54, 0.94, 1.404, 1.829, 2.265], what: 'six single steps', level: -24 },
  { out: 'steps-stone', src: 558472, at: 0, dur: 0, cuts: [1.872, 3.759, 4.714, 6.508, 7.459, 8.366, 11.264, 13.208], what: 'eight single steps', af: 'highpass=f=70', level: -26 },
  { out: 'paddle-1', src: 568819, at: 6, dur: 1.35, what: 'isolated close splash for a paddle stroke, faded', level: -5, fadeOut: 0.35 },
  { out: 'paddle-2', src: 568819, at: 8.45, dur: 1.28, what: 'second close splash for a paddle stroke, faded', level: -5, fadeOut: 0.35 },
  // Places.
  { out: 'town', src: 731244, at: 10, dur: 32, stereo: true, kbps: 56, what: 'a stretch of a Nepali street (scooters, horns, voices), its sides balanced, close passes held back, looped with a blended seam', af: 'pan=stereo|c0=0.45*c0+0.9*c1|c1=0.2*c0+1.5*c1,dynaudnorm=f=1000:g=7:m=6:p=0.5', loop: { len: 30, fade: 2, noise: true }, level: -26 },
  { out: 'lake', src: 568819, at: 20, dur: 22, stereo: true, kbps: 56, what: 'a stretch of small waves on a lake shore, rumble removed, splash peaks compressed, softened above 6 kHz and looped', af: 'highpass=f=35,lowpass=f=6000,acompressor=threshold=0.025:ratio=3:attack=2:release=180:detection=peak', loop: { len: 20, fade: 2, noise: true }, level: -26 },
  { out: 'hills', src: 429048, at: 58, dur: 32, what: 'birdsong, rumble and shrill highs reduced, looped with a blended seam', af: 'highpass=f=65,highshelf=f=4500:g=-8', loop: { len: 30, fade: 2, noise: true }, level: -26 },
  { out: 'rain', src: 518422, at: 18, dur: 26, what: 'heavy monsoon rain on a pavement, rumble and hiss reduced, looped with a blended seam', af: 'highpass=f=90,highshelf=f=6500:g=-5', loop: { len: 24, fade: 2, noise: true }, level: -24 },
  // Fetched only where, when or in the weather they are heard.
  { out: 'bazaar', src: 385127, at: 112, dur: 26, kbps: 32, what: 'a stretch of a Nepali street with people talking, loud moments held back, looped with a blended seam', af: 'highpass=f=80,acompressor=threshold=0.06:ratio=3:attack=5:release=250', loop: { len: 23.5, fade: 2, noise: true }, level: -26 },
  { out: 'cafes', src: 387566, at: 18, dur: 26, kbps: 32, what: 'a stretch of talk on a patio in Kathmandu, looped with a blended seam', af: 'highpass=f=80', loop: { len: 23.5, fade: 2, noise: true }, level: -27 },
  { out: 'aarti', src: 440148, at: 20, dur: 18, kbps: 32, what: 'a stretch of a temple’s bells and gongs, looped with a blended seam', af: 'highpass=f=70', loop: { len: 16, fade: 1.6, noise: true }, level: -26 },
  { out: 'night', src: 499711, at: 8, dur: 22, kbps: 32, what: 'crickets and night birds, the noise under them filtered, looped with a blended seam', af: 'highpass=f=900,highpass=f=900,lowpass=f=11000', loop: { len: 19.5, fade: 2, noise: true }, level: -30 },
  { out: 'frogs', src: 215174, at: 3, dur: 14, kbps: 32, what: 'frogs in a rice field, looped with a blended seam', af: 'highpass=f=250', loop: { len: 12, fade: 1.6, noise: true }, level: -28 },
  { out: 'thunder', src: 194849, at: 2, dur: 13.2, kbps: 32, what: 'one long roll, coming back from the mountains', af: 'highpass=f=25', level: -4, fadeOut: 3 },
  // Far-off sounds.
  { out: 'dog-1', src: 271365, at: 80.3, dur: 0.9, what: 'a far-off bark, the hum under it filtered', af: 'highpass=f=350,lowpass=f=3500', level: -8, fadeOut: 0.3 },
  { out: 'dog-2', src: 271365, at: 97.05, dur: 1.5, what: 'two far-off barks, the hum under them filtered', af: 'highpass=f=350,lowpass=f=3500', level: -8, fadeOut: 0.4 },
  { out: 'crow-1', src: 136259, at: 6.3, dur: 1.9, what: 'three calls', level: -6, fadeOut: 0.1 },
  { out: 'crow-2', src: 136259, at: 11.8, dur: 1.9, what: 'two calls', level: -6, fadeOut: 0.1 },
  { out: 'bulbul-1', src: 27869, at: 2.3, dur: 1.2, what: 'one call', level: -6, fadeOut: 0.1 },
  { out: 'bulbul-2', src: 27869, at: 6.8, dur: 1.9, what: 'a phrase', level: -6, fadeOut: 0.1 },
  { out: 'myna', src: 752071, at: 8.3, dur: 2.1, what: 'a bout of chatter', level: -6, fadeOut: 0.1 },
  { out: 'cuckoo', src: 699449, at: 10.8, dur: 1.4, what: 'one call, the noise floor filtered', af: 'highpass=f=500', level: -6, fadeOut: 0.15 },
  { out: 'bell', src: 199901, at: 11.3, dur: 4.2, what: 'one ringing', level: -6, fadeOut: 0.8 },
  { out: 'coin', src: 'coin', at: 8.57, dur: 0.51, what: 'short clink, high-passed and faded', af: 'highpass=f=320', level: -4, fadeOut: 0.11 },
  // The interface: wood, brass and a small bell (paper is `page`).
  { out: 'tap', src: 125790, at: 0, dur: 0, cuts: [0.322, 1.533, 4.424, 5.514], what: 'four small taps on wood', af: 'highpass=f=120', level: -24 },
  { out: 'latch', src: 154447, at: 0.585, dur: 0.3, what: 'one click of a latch, softened', af: 'highpass=f=200,lowpass=f=7000', level: -6, fadeOut: 0.12 },
  { out: 'chime', src: 175932, at: 0.03, dur: 1.4, what: 'one stroke of small finger cymbals', level: -6, fadeOut: 0.9 },
  // Bagh-chal: pieces set down on stone, and a tiger's leap landing.
  { out: 'stone-1', src: 164219, at: 0.13, dur: 0.3, what: 'one knock', af: 'highpass=f=90', level: -5, fadeOut: 0.1 },
  { out: 'stone-2', src: 377500, at: 0.5, dur: 0.35, what: 'one knock', af: 'highpass=f=90', level: -5, fadeOut: 0.12 },
  { out: 'stone-3', src: 322404, at: 0, dur: 0.35, what: 'one clack', af: 'lowpass=f=7000', level: -7, fadeOut: 0.12 },
  { out: 'brass-1', src: 364835, at: 0, dur: 0.75, what: 'one metal knock', level: -6, fadeOut: 0.3 },
  { out: 'brass-2', src: 340552, at: 0.05, dur: 0.6, what: 'one short rattle, softened', af: 'lowpass=f=6500', level: -9, fadeOut: 0.25 },
  { out: 'take', src: 321203, at: 1.92, dur: 1.2, what: 'two dishes meeting, softened', af: 'lowpass=f=6000', level: -7, fadeOut: 0.5 },
  // Kites: paper in the wind, the reel, and a line let go.
  { out: 'kite', src: 78966, at: 0.2, dur: 6.4, what: 'a flag fluttering, rumble removed, looped with a blended seam', af: 'highpass=f=180', loop: { len: 5.6, fade: 0.6, noise: true }, level: -22 },
  { out: 'reel', src: 507099, at: 1, dur: 4.2, what: 'a reel running, looped with a blended seam', af: 'lowpass=f=7000', loop: { len: 3.6, fade: 0.4, noise: true }, level: -22 },
  { out: 'swish', src: 394877, at: 0.05, dur: 0.7, what: 'one swish', level: -8, fadeOut: 0.3 },
  // The landing page.
  { out: 'madal-dhin', src: 532813, at: 0, dur: 1.2, what: 'one stroke', level: -3, fadeOut: 0.3 },
  { out: 'madal-taang', src: 536028, at: 0, dur: 0.8, what: 'one stroke', level: -3, fadeOut: 0.2 },
  { out: 'stamp', src: 514486, at: 0, dur: 0.5, what: 'one press of an office stamp and its spring back', level: -3, fadeOut: 0.06 },
  { out: 'thump', src: 683031, at: 0.085, dur: 0.42, what: 'one thump, starting so that it lands with the stamp', level: -3, fadeOut: 0.12 },
  { out: 'page', src: 397549, at: 0, dur: 0.7, what: 'one page turned', level: -6, fadeOut: 0.08 },
  { out: 'ghantee', src: 547703, at: 0, dur: 5.3, what: 'one shake and its ring', level: -3, fadeOut: 1 },
];

/**
 * An engine revving up and down, for src/core/engine-voice.ts: the stretches where it pulls and where it runs down
 * (seconds into the source). The file is those stretches, evenly loud, one after the other; where every cycle lies in
 * it goes to src/core/engine-takes.json.
 */
interface TakeRecipe {
  out: string;
  src: number;
  af: string;
  /** Firings to a cycle, and the slowest and fastest they come, Hz. */
  beats: number;
  rate: readonly [number, number];
  pull: readonly (readonly [number, number])[];
  lift: readonly (readonly [number, number])[];
  /** A cleaner idle of a like engine: each of its knocks stands alone, `rpm` apart, with its own ring. */
  idle?: { src: number; af: string; rate: readonly [number, number]; at: readonly [number, number]; rpm: number };
  what: string;
  kbps: number;
}
const TAKES: TakeRecipe[] = [
  {
    out: 'scooter', src: 343686, af: 'adeclip=threshold=5,highpass=f=30', beats: 1, rate: [11, 80], kbps: 44,
    pull: [[4.25, 6.45], [8.35, 9.4], [9.75, 11.5], [12.85, 14.35], [19.3, 20.2], [22.65, 23.4]],
    lift: [[11.55, 12.8], [20.6, 22.55], [23.45, 27.3]],
    idle: { src: 499236, af: 'highpass=f=30,asetrate=53760,aresample=48000', rate: [8, 16], at: [18, 22.2], rpm: 1650 },
    what: 'its pulls and overruns from 1,700 to 8,000 rpm, clipped peaks restored, evened out in level and cut together; its idle is [a Yamaha YBR 125](https://freesound.org/s/499236/) by 16HPanskaFantys_Tomas, CC0 1.0',
  },
];

const db = (x: number) => 20 * Math.log10(x + 1e-12);

async function source(id: string | number): Promise<string> {
  const s = SOURCES[id], dir = `${CACHE}/fs_${id}`, file = 'row' in s ? `${CACHE}/${id}.flac` : `${dir}/hq.ogg`;
  if (existsSync(file)) return file;
  mkdirSync(dir, { recursive: true });
  let url = 'url' in s ? s.url : 'preview' in s ? `https://cdn.freesound.org/previews/${s.preview}-hq.ogg` : '';
  if ('row' in s) {
    const [split, offset] = s.row.split('/');
    const rows = await fetch(`https://datasets-server.huggingface.co/rows?dataset=benjamin-paine%2Ffreesound-laion-640k&config=default&split=${split}&offset=${offset}&length=1`);
    const { row } = ((await rows.json()) as { rows: { row: { freesound_id: number; audio: { src: string }[] } }[] }).rows[0];
    if (row.freesound_id !== id) throw new Error(`${id}: the open copy has ${row.freesound_id} at ${s.row}`);
    url = row.audio[0].src;
  }
  const res = await fetch(url, { headers: { 'User-Agent': 'SaptaraAudio/1.0 (https://github.com/freaktopus/pokhara)' } });
  if (!res.ok) throw new Error(`fetch ${id}: ${res.status}`);
  writeFileSync(file, Buffer.from(await res.arrayBuffer()));
  return file;
}

/** Decodes `dur` seconds from `at` into one Float32Array per channel at 48 kHz. */
function decode(file: string, at: number, dur: number, channels: number, af?: string): Float32Array[] {
  const raw = execFileSync('ffmpeg', ['-v', 'error', '-ss', String(at), '-t', String(dur), '-i', file, ...(af ? ['-af', af] : []), '-ac', String(channels), '-ar', String(SR), '-f', 'f32le', '-'], {
    maxBuffer: 1 << 28,
  });
  const all = new Float32Array(raw.buffer, raw.byteOffset, raw.byteLength / 4);
  return Array.from({ length: channels }, (_, c) => Float32Array.from({ length: all.length / channels }, (_, i) => all[i * channels + c]));
}

function encode(out: string, channels: Float32Array[], kbps: number): void {
  const n = channels[0].length, inter = new Float32Array(n * channels.length);
  for (let i = 0; i < n; i++) for (let c = 0; c < channels.length; c++) inter[i * channels.length + c] = channels[c][i];
  execFileSync('ffmpeg', ['-v', 'error', '-y', '-f', 'f32le', '-ar', String(SR), '-ac', String(channels.length), '-i', '-', '-c:a', 'libopus', '-b:a', `${kbps}k`, '-application', 'audio', '-map_metadata', '-1', '-fflags', '+bitexact', `${OUT}${out}.ogg`], {
    input: Buffer.from(inter.buffer),
  });
}

const fadeEdges = (x: Float32Array, inS: number, outS: number) => {
  const a = Math.round(inS * SR), b = Math.round(outS * SR);
  for (let i = 0; i < a && i < x.length; i++) x[i] *= i / a;
  for (let i = 0; i < b && i < x.length; i++) x[x.length - 1 - i] *= i / b;
};
const wrap = (y: Float32Array) => {
  const p = Math.round(PAD * SR), out = new Float32Array(y.length + 2 * p);
  out.set(y.subarray(y.length - p), 0);
  out.set(y, p);
  out.set(y.subarray(0, p), p + y.length);
  return out;
};

const only = process.argv.slice(2);
const wanted = (r: { out: string }) => !only.length || only.includes(r.out);
mkdirSync(OUT, { recursive: true });
const credits: string[] = [];
const credit = (r: { out: string; src: number | string; what: string }) => {
  const s = SOURCES[r.src], link = 'page' in s ? s.page : `https://freesound.org/s/${r.src}/`;
  credits.push(`| \`public/audio/${r.out}.ogg\` | [${s.title}](${link}) by ${s.author} | ${s.licence} | ${r.what}; Opus |`);
};
for (const r of RECIPES.filter(wanted)) {
  const file = await source(r.src);
  let ch = r.cuts ? [] : decode(file, r.at, r.dur, r.stereo ? 2 : 1, r.af);
  let note = '';
  let cycle = 0;
  if (r.steady) {
    const hop = 0.05, win = r.steady.beat ? 0.6 : 0.4;
    const mono = ch[0].map((v, i) => (ch.length > 1 ? (v + ch[1][i]) / 2 : v));
    const track = median(trackFreq(mono, SR, r.steady.lo, r.steady.hi, hop, win, r.steady.beat), 5);
    const f0 = [...track].sort((a, b) => a - b)[track.length >> 1];
    ch = flatten(ch, SR, track, hop, win / 2, f0);
    cycle = f0;
    note = `line ${Math.min(...track).toFixed(1)}–${Math.max(...track).toFixed(1)} Hz held at ${f0.toFixed(2)} Hz = ${Math.round(f0 * r.steady.rpmPerHz)} rpm`;
  }
  let y: Float32Array[];
  if (r.loop) {
    const fade = Math.round(r.loop.fade * SR);
    let len = Math.round(r.loop.len * SR);
    if (cycle) len = Math.round(Math.round((r.loop.len * cycle)) * (SR / cycle)); // whole cycles
    len = Math.min(len, ch[0].length - fade);
    y = ch.map((x) => seamless(x, len, fade, r.loop!.noise));
    const g = Math.min(10 ** (r.level / 20) / rms(y[0]), MAX_PEAK / Math.max(...y.map(peak))); // a splash may hold it lower
    y = y.map((x) => wrap(x.map((v) => v * g)));
    const sm = seam(y[0].subarray(Math.round(PAD * SR), y[0].length - Math.round(PAD * SR)));
    note += `${note ? '; ' : ''}loop ${(len / SR).toFixed(4)} s, seam jump ${sm.wrap.toFixed(4)} (largest inside ${sm.inside.toFixed(4)})`;
  } else if (r.horn) {
    const x = ch[0], a = Math.round(r.horn.attack * SR), fade = Math.round(r.horn.fade * SR), len = Math.round(r.horn.len * SR);
    const head = x.slice(0, a + fade), body = seamless(x.subarray(a), len, fade);
    const out = new Float32Array(head.length + body.length + Math.round(PAD * SR));
    out.set(head, 0);
    out.set(body, head.length);
    out.set(body.subarray(0, Math.round(PAD * SR)), head.length + body.length);
    fadeEdges(out, 0.003, 0);
    const g = Math.min(10 ** (r.level / 20) / rms(body), MAX_PEAK / peak(out));
    y = [out.map((v) => v * g)];
    note = `loop ${(head.length / SR).toFixed(4)}–${((head.length + body.length) / SR).toFixed(4)} s`;
  } else if (r.cuts) {
    // Each take from just before its start, nearly as loud as the others: a third of their own difference stays.
    y = [new Float32Array(Math.round(r.cuts.length * SLOT * SR))];
    r.cuts.forEach((at, i) => {
      const lead = Math.min(at, 0.012), [x] = decode(file, at - lead, SLOT - 0.02, 1, r.af);
      fadeEdges(x, 0.004, 0.12);
      const loud = rms(x.subarray(0, SR / 4)), want = 10 ** (r.level / 20);
      const g = Math.min(want / (loud ** 0.67 * want ** 0.33), MAX_PEAK / peak(x));
      y[0].set(x.map((v) => v * g), Math.round(i * SLOT * SR));
    });
    note = `${r.cuts.length} takes`;
  } else {
    y = ch;
    for (const x of y) fadeEdges(x, 0.005, r.fadeOut ?? 0.05);
    const g = 10 ** (r.level / 20) / Math.max(...y.map(peak));
    y = y.map((x) => x.map((v) => v * g));
  }
  encode(r.out, y, r.kbps ?? (r.loop || r.horn ? 48 : 40));
  const size = statSync(`${OUT}${r.out}.ogg`).size;
  console.log(`${r.out.padEnd(13)} ${(y[0].length / SR).toFixed(2).padStart(6)} s ${String(Math.round(size / 1024)).padStart(4)} kB  rms ${db(rms(y[0])).toFixed(1)} peak ${db(Math.max(...y.map(peak))).toFixed(1)} dBFS  ${note}`);
  credit(r);
}

const TAKES_FILE = new URL('../../src/core/engine-takes.json', import.meta.url).pathname;
const takes = existsSync(TAKES_FILE) ? (JSON.parse(readFileSync(TAKES_FILE, 'utf8')) as Record<string, Record<'pull' | 'lift', number[][]>>) : {};
for (const r of TAKES.filter(wanted)) {
  const [x] = decode(await source(r.src), 0, 600, 1, r.af);
  const stretches = [...r.pull.map(([a, b]) => [a, b, true] as const), ...r.lift.map(([a, b]) => [a, b, false] as const)];
  const runs = findCycles(x, SR, firingRate(x, SR, ...r.rate), r.beats, stretches);
  // Evenly loud: each cycle's level, smoothed over its neighbours, turned to one value. The revs' and the throttle's
  // own loudness is the game's to give, and a quiet idle keeps clear of the codec's floor.
  const parts: Float32Array[] = [], take = { pull: [] as number[][], lift: [] as number[][] };
  let length = 0;
  const add = (x: Float32Array, at: number[]) => {
    const level = at.slice(1).map((b, i) => rms(x.subarray(at[i], b)));
    const even = level.map((_, i) => {
      const near = level.slice(Math.max(0, i - 4), i + 5);
      return 10 ** (-20 / 20) / (near.reduce((a, b) => a + b, 0) / near.length);
    });
    const from = Math.max(0, 2 * at[0] - at[1]), to = Math.min(x.length, 2 * at[at.length - 1] - at[at.length - 2]); // a cycle's room at both ends
    const y = new Float32Array(to - from);
    for (let i = from, k = 0; i < to; i++) {
      while (k < even.length - 1 && i >= at[k + 1]) k++;
      const p = Math.min(1, Math.max(0, (i - at[k]) / (at[k + 1] - at[k]))), next = even[Math.min(k + 1, even.length - 1)];
      y[i - from] = x[i] * (even[k] + (next - even[k]) * p);
    }
    fadeEdges(y, 0.002, 0.002);
    const run = [length + at[0] - from, ...level.map((_, i) => at[i + 1] - at[i])];
    parts.push(y);
    length += y.length;
    return run;
  };
  for (const { open, at } of runs) take[open ? 'pull' : 'lift'].push(add(x, at));
  if (r.idle) {
    const { src, af, rate, at, rpm } = r.idle, [x] = decode(await source(src), 0, 600, 1, af);
    const [first, ...lengths] = add(x, findCycles(x, SR, firingRate(x, SR, ...rate), r.beats, [[...at, false]])[0].at);
    lengths.reduce((at, len) => (take.pull.push([at, Math.round((120 * SR) / rpm)]), at + len), first);
    take.lift.push(...take.pull.slice(-lengths.length));
  }
  const y = new Float32Array(length);
  parts.reduce((o, part) => (y.set(part, o), o + part.length), 0);
  const g = Math.min(1, MAX_PEAK / peak(y));
  encode(r.out, [y.map((v) => v * g)], r.kbps);
  takes[r.out] = take;
  const rpm = Object.values(take).map((t) => t.flatMap((run) => run.slice(1)).map((n) => (120 * SR) / n));
  console.log(`${r.out.padEnd(13)} ${(length / SR).toFixed(2).padStart(6)} s ${String(Math.round(statSync(`${OUT}${r.out}.ogg`).size / 1024)).padStart(4)} kB  rms ${db(rms(y) * g).toFixed(1)} dBFS  cycles ${rpm.map((v) => `${v.length} at ${Math.round(Math.min(...v))}–${Math.round(Math.max(...v))} rpm`).join(', ')}`);
  credit(r);
}
writeFileSync(TAKES_FILE, JSON.stringify(takes, null, 1).replace(/\n +(?=[\d\]])/g, '') + '\n');
console.log('\nCREDITS.md rows:\n' + credits.join('\n'));
