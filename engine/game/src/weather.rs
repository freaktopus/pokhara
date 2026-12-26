//! The hour and the weather, as everyone in the world sees them (decision 0022). The page tells the engine the time
//! and what the player chose (`set_clock`, `set_sky`); this module works out the sky's `Light` from them and hands it
//! to the dome, the sun, the light maps, the fog and, through Bevy's own shading code, to every surface
//! (weather.wesl): haze and mist, the hills' shade, wet streets, lamps. Others read `Air`.

use std::path::Path;
use std::sync::Mutex;

use bevy::asset::RenderAssetUsages;
use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::asset::uuid_handle;
use bevy::light::{EnvironmentMapLight, NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, TextureFormat};
use bevy::render::view::ColorGrading;
use bevy::shader::ShaderRef;
use saptara_sim::Heightfield;
use saptara_sim::seed::hash;
use saptara_sim::sky::{self as almanac, Strike, Weather, Wind};
use wasm_bindgen::prelude::*;

use crate::sky::{self, Bake, Dome, Light, smooth};
use crate::{Player, Vehicle};

/// What the page asked for, and what it reads back.
struct Page {
    /// The sky asked for is there with the next frame (`cut_sky`).
    at_once: bool,
    clock: f64,
    hour: f32,
    weather: u8,
    /// When the chosen hour began, and how many times as fast as ours its clock runs on.
    from: f64,
    pace: f32,
    state: [f32; 15],
}

static PAGE: Mutex<Page> = Mutex::new(Page { at_once: false, clock: 0.0, hour: -1.0, weather: 0, from: 0.0, pace: 0.0, state: [0.0; 15] });

fn page() -> std::sync::MutexGuard<'static, Page> {
    PAGE.lock().unwrap_or_else(|e| e.into_inner())
}

/// The time now, in seconds since 1970 (the page's `Date.now() / 1000`), sent every frame.
#[wasm_bindgen]
pub fn set_clock(unix: f64) {
    page().clock = unix;
}

/// Which sky to show: `hour` 0..24 (Nepal time, on a clear day in late November with a bright moon) or below 0 for
/// the real time; `weather` 0 real, 1 clear, 2 hazy, 3 rain (a thundery downpour), 4 light rain, 5 just after rain. The
/// sky runs there over a few seconds; from then on a chosen hour's clock goes `pace` times as fast as ours (0 holds it).
#[wasm_bindgen]
pub fn set_sky(hour: f32, weather: u8, pace: f32) {
    let mut p = page();
    (p.hour, p.weather, p.from, p.pace) = (hour, weather, p.clock, pace);
}

/// After `set_sky`: no running there, the sky changes at once. For a cut, while the page is dark.
#[wasm_bindgen]
pub fn cut_sky() {
    page().at_once = true;
}

/// The sky on screen (docs/specs/shared-world.md, "Sky and weather"): the hour in Nepal, the sun's height in degrees;
/// how dark it is, cloud, haze, rain, how wet the ground is, how far cloud hides the snow range and how thundery it is
/// (each 0..1); the wind at the player along x (east) and z (south), m/s; the last lightning's number (0 none),
/// seconds since its flash, and the way to it from the player along x and z, m.
#[wasm_bindgen]
pub fn sky_state() -> Vec<f32> {
    page().state.to_vec()
}

/// How much of all this the machine can afford: 0 low, 1 medium, 2 high. The one place it is decided.
#[derive(Resource, Clone, Copy, PartialEq, Eq)]
pub struct Level(pub u8);

/// The air now, for the rest of the game to read.
#[derive(Resource)]
pub struct Air {
    pub light: Light,
    /// 0 by day to 1 by night.
    pub night: f32,
    pub wet: f32,
    pub rain: f32,
    /// Ask it for the wind at a place (`Wind::at`); `gust` is the wind at the player, m/s along x and z.
    pub wind: Wind,
    pub gust: Vec2,
    /// The last lightning, while its thunder may still be on its way (at 340 m/s), and the way to it from the player, m.
    pub strike: Option<(Strike, Vec2)>,
    hour: f64,
    weather: Weather,
    /// The sky running from one hour to another: the choice it is for, where from, how many hours, how far along (0..1).
    run: (f32, f64, f64, f32),
}

/// A day with a clear view and a moon most of the way to full, up through the evening: 20 November 2026, noon.
const CHOSEN_DAY: f64 = 1_795_155_300.0;
const RUN_SECONDS: f32 = 3.0;
/// Lightning falls round here: the middle of the valley floor, in the ground's metres.
const MIDDLE: Vec2 = Vec2::new(7_000.0, 8_500.0);

/// How thick the valley's haze is, per metre: after the monsoon the view reaches over 60 km.
fn thickness(w: &Weather) -> f32 {
    3.912 / 37_000.0 * (0.3 + 2.8 * w.haze + 7.0 * w.rain)
}

/// How much haze lies between an eye on the valley floor and a point `d` metres off and `rise` metres higher (0..1).
/// The haze sits in the valley, so a line of sight that climbs to the snow peaks crosses less of it.
pub fn haze(d: f32, rise: f32, w: &Weather) -> f32 {
    const H: f32 = 620.0;
    let thinning = if rise > 1.0 { H / rise * (1.0 - (-rise / H).exp()) } else { 1.0 };
    1.0 - (-thickness(w) * d * thinning).exp()
}

impl Air {
    /// The share of windows with a light on, by the hour: most in the evening, few after midnight.
    fn windows(&self) -> f32 {
        let h = ((self.hour + 12.0) % 24.0 - 12.0) as f32; // -12..12, midnight 0
        let evening = 0.52 * smooth(-8.0, -5.5, h) * smooth(0.0, -2.5, h);
        (evening + 0.26 * smooth(4.0, 5.5, h) * smooth(8.0, 6.5, h) + 0.07) * self.night
    }

    /// How brightly the last lightning lights the clouds now, 0..1: a stroke and its weaker return, fainter from far off.
    fn flash(&self) -> f32 {
        self.strike.map_or(0.0, |(s, way)| {
            let pulse = |from: f32| if s.age < from { 0.0 } else { (-9.0 * (s.age - from)).exp() };
            let light = (pulse(0.0) + 0.5 * pulse(0.16)) / (1.0 + way.length_squared() / 4.9e7);
            if light < 0.004 { 0.0 } else { light.min(1.0) }
        })
    }

    /// The numbers weather.wesl reads from the view's fog settings. `lake` is Phewa's level, `shade` what the hills shade.
    fn fog(&self, l: &Light, lake: f32, shade: f32) -> DistanceFog {
        let h = self.hour as f32;
        let mist = 0.0034 * smooth(3.0, 5.5, h) * smooth(9.6, 7.6, h) * (1.0 - self.rain) * (1.0 - smooth(0.6, 0.9, l.weather.cloud));
        let shut = smooth(0.6, 0.97, l.weather.cloud);
        // Haze that lies in the hills' shade has no gold in it, whatever the sky behind it shows.
        let gold = l.sunward.lerp(l.haze, 0.6 * smooth(800.0, 1_800.0, shade));
        // Whole metres, and after the point how far cloud hides the snow range.
        let base = (9_500.0 - shut.sqrt() * (8_050.0 + 260.0 * self.rain)).floor() + 0.99 * l.weather.veil;
        DistanceFog {
            color: Color::linear_rgba(l.haze.x, l.haze.y, l.haze.z, thickness(&l.weather)),
            directional_light_color: Color::linear_rgba(gold.x, gold.y, gold.z, mist),
            directional_light_exponent: lake,
            falloff: FogFalloff::Atmospheric { extinction: Vec3::new(self.night, self.wet, self.rain), inscattering: Vec3::new(shade, base, l.sun.x.atan2(-l.sun.z)) },
        }
    }
}

/// Follows the clock and the player's choice.
fn follow(time: Res<Time<Real>>, player: Res<Player>, mut air: ResMut<Air>, mut fresh: Local<Option<u8>>) {
    let mut p = page();
    let dt = time.delta_secs();
    let live = p.hour < 0.0;
    let ran = p.hour as f64 + (p.clock - p.from).max(0.0) * p.pace as f64 / 3_600.0;
    let day = if live { p.clock } else { CHOSEN_DAY + (ran / 24.0).floor() * 86_400.0 };
    let want = if live { almanac::hour(p.clock) } else { ran.rem_euclid(24.0) };
    let first = std::mem::take(&mut p.at_once) || fresh.is_none();
    if first {
        air.run = (p.hour, want, 0.0, 1.0);
    } else if air.run.0 != p.hour {
        // Run the shorter way round the clock.
        let hours = (want - air.hour + 36.0).rem_euclid(24.0) - 12.0;
        air.run = (p.hour, air.hour, hours, 0.0);
    }
    let run = &mut air.run;
    run.3 = (run.3 + dt.min(0.05) / RUN_SECONDS).min(1.0);
    let hour = if run.3 < 1.0 { (run.1 + run.2 * smooth(0.0, 1.0, run.3) as f64).rem_euclid(24.0) } else { want };
    let goal = match p.weather {
        1 => Weather::CLEAR,
        2 => Weather::HAZY,
        3 => Weather::RAIN,
        4 => Weather::DRIZZLE,
        5 => Weather::AFTER,
        _ => almanac::weather(p.clock),
    };
    let ease = |rate: f32| if first { 1.0 } else { 1.0 - (-dt * rate).exp() };
    let wet = air.weather.wet + (goal.wet - air.weather.wet) * ease(if goal.wet > air.weather.wet { 0.5 } else { 0.12 });
    air.weather = Weather { wet, ..air.weather.lerp(goal, ease(0.9)) };
    *fresh = Some(p.weather);
    air.hour = hour;
    air.light = Light::new(&almanac::sky(almanac::at_hour(day, hour)), air.weather);
    (air.night, air.wet, air.rain) = (air.light.night, air.weather.wet, air.weather.rain);
    let w = air.weather;
    air.wind = almanac::wind(p.clock, hour, &w);
    air.gust = Vec2::from_array(air.wind.at(player.pos.x, player.pos.z, 2.0));
    let (kind, clock) = (p.weather, p.clock);
    let stormy = |unix: f64| if kind == 0 { almanac::weather(unix).storm } else { goal.storm };
    air.strike = almanac::strike(clock, stormy).map(|s| (s, MIDDLE + Vec2::from_array(s.at) - Vec2::new(player.pos.x, player.pos.z)));
    let (number, age, way) = air.strike.map_or((0, 0.0, Vec2::ZERO), |(s, way)| (s.number, s.age, way));
    p.state = [
        hour as f32, air.light.sun.y.asin().to_degrees(), air.night, w.cloud, w.haze, w.rain, w.wet, w.veil, w.storm,
        air.gust.x, air.gust.y, number as f32, age, way.x, way.y,
    ];
}

/// Hands the air's light to the dome, the sun, the light maps and the fog.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn shine(
    (air, level, time): (Res<Air>, Res<Level>, Res<Time>),
    mut bake: ResMut<Bake>,
    mut images: ResMut<Assets<Image>>,
    mut domes: ResMut<Assets<Dome>>,
    streets: Option<Res<crate::city::Streets>>,
    player: Res<Player>,
    mut ambient: ResMut<GlobalAmbientLight>,
    mut camera: Query<(&mut DistanceFog, &mut EnvironmentMapLight, &mut ColorGrading), With<Camera3d>>,
    mut suns: Query<(&mut DirectionalLight, &mut Transform)>,
) {
    bake.step(&mut images, &air.light);
    // Lightning is over long before a light map is baked: it brightens the one there is.
    let flash = air.flash();
    let mut l = air.light;
    let glare = Vec3::new(0.20, 0.23, 0.30) * flash;
    (l.haze, l.sunward, l.zenith) = (l.haze + glare, l.sunward + glare, l.zenith + glare);
    let l = &l;
    // Above the valley the Earth's own shade climbs once the sun is under the horizon: 4 km for every two degrees.
    let dip = l.sun.y.min(0.0);
    let earth = if l.key == l.sun { 700.0 + 6_371_000.0 * dip * dip / 2.0 - if dip == 0.0 { 1e4 } else { 0.0 } } else { -1e4 };
    let shade = bake.hills.as_ref().map_or(-1e4, |h| h.shade(l.key)).max(earth).clamp(-1e4, 2e4);
    let [dark, bright] = sky::GRADE;
    let day = 1.0 - air.night;
    for (mut fog, mut maps, mut grade) in &mut camera {
        grade.global.exposure = dark.0 + (bright.0 - dark.0) * day;
        grade.global.post_saturation = dark.1 + (bright.1 - dark.1) * day;
        *fog = air.fog(l, streets.as_ref().map_or(0.0, |s| s.level), shade);
        maps.intensity = sky::unit() * sky::SKY_LIGHT * bake.strength(&air.light) * (1.0 + 0.45 * flash / l.strength.max(0.02));
    }
    // Black light whose alpha is free for weather.wesl: the level, and after the point the share of lit windows.
    *ambient = GlobalAmbientLight { color: Color::linear_rgba(0.0, 0.0, 0.0, level.0 as f32 + air.windows()), brightness: 1.0, ..default() };
    for (mut sun, mut at) in &mut suns {
        let most = l.key_light.max_element();
        sun.illuminance = std::f32::consts::PI * sky::unit() * most;
        let c = l.key_light / most.max(1e-6);
        sun.color = Color::linear_rgb(c.x, c.y, c.z);
        // No shadows to draw where no light falls.
        sun.shadow_maps_enabled = most > 0.03 && shade < player.pos.y + 250.0;
        // Turn it in small steps: a shadow map that turns every frame makes every edge crawl.
        if at.back().cross(l.key).length() > 0.0015 {
            *at = Transform::from_translation(l.key).looking_at(Vec3::ZERO, Vec3::Y);
        }
    }
    // A chosen hour always has the same clouds, starting to drift from there.
    let clock = if air.run.0 < 0.0 { page().clock } else { time.elapsed_secs_f64() };
    let drift = (clock * 0.000_12 + air.hour * 0.02).rem_euclid(20.0) as f32;
    let bolt = air.strike.map_or(Vec4::ZERO, |(_, way)| {
        let far = way.length().max(500.0);
        (way / far).extend(1_700.0 / far).extend(flash)
    });
    for (_, dome) in domes.iter_mut() {
        dome.set(l, drift, level.0, bolt);
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Rain.

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
struct Rain {
    #[uniform(0)]
    light: Vec4,
    #[uniform(0)]
    wind: Vec4,
}

const RAIN: Handle<Shader> = uuid_handle!("1d6e4c02-8f0b-4f0c-a5de-3b6b7a4c9e10");

impl Material for Rain {
    fn vertex_shader() -> ShaderRef {
        RAIN.into()
    }
    fn fragment_shader() -> ShaderRef {
        RAIN.into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
}

/// Every drop as a streak: its place in the box round the camera, and its four corners.
fn drops(n: i32) -> Mesh {
    let (mut at, mut uv, mut idx) = (Vec::new(), Vec::new(), Vec::new());
    for k in 0..n {
        let first = at.len() as u32;
        for corner in [[-1.0f32, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]] {
            at.push([hash(k, 0, 711), hash(k, 1, 711), hash(k, 2, 711)]);
            uv.push(corner);
        }
        idx.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx))
}

fn fall((air, level, time): (Res<Air>, Res<Level>, Res<Time>), mut carried: Local<Vec2>, mut rains: ResMut<Assets<Rain>>, mut drops: Query<&mut Visibility, With<MeshMaterial3d<Rain>>>) {
    for mut v in &mut drops {
        v.set_if_neq(if air.rain > 0.02 { Visibility::Inherited } else { Visibility::Hidden });
    }
    if air.rain > 0.02 {
        // The box of drops repeats every 26 m (rain.wesl).
        *carried = (*carried + air.gust * time.delta_secs()).rem_euclid(Vec2::splat(26.0));
        let c = air.light.haze * 1.6 + Vec3::new(0.055, 0.05, 0.045) * air.night;
        for (_, r) in rains.iter_mut() {
            r.light = c.extend(air.rain * [0.3, 0.65, 1.0][level.0.min(2) as usize]); // the share of the drops drawn
            r.wind = Vec4::new(carried.x, carried.y, air.gust.x, air.gust.y);
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Street lights.

/// The city's street lamps, for the few real lights near the player.
#[derive(Resource)]
pub struct Lamps(pub Vec<Vec3>);

/// The street light map is a cube map's six faces laid out three across and two down over the city, each `FACE` texels
/// wide with a border, `TEXEL` metres a texel (weather.wesl).
const FACE: usize = 1024;
const TEXEL: f32 = 7.2;

/// Every surface can read two light maps from the camera. The glossy one ends in the matte one (sky.rs), so the slot
/// for a matte map of its own is free, and the street light map goes there.
pub const STREETS: Handle<Image> = uuid_handle!("6a1f2c7e-90d3-4b61-8f7a-1c25e4d8b390");

/// Every lamp's and lit shopfront's light on the ground of the whole city, `(place, strength, reach)`, in one texture:
/// how much light, and the height of the ground it falls on.
pub fn light_streets(images: &mut Assets<Image>, ground: &Heightfield, glow: impl Iterator<Item = (Vec2, f32, f32)>) {
    const INNER: usize = FACE - 2;
    const WIDE: usize = INNER * 3;
    const HIGH: usize = INNER * 2;
    let mut map = vec![[0.0f32; 2]; WIDE * HIGH];
    for (at, strength, reach) in glow {
        let (lo, hi) = ((at - reach * 2.0) / TEXEL, (at + reach * 2.0) / TEXEL);
        for y in lo.y.max(0.0) as usize..(hi.y.max(0.0) as usize + 2).min(HIGH) {
            for x in lo.x.max(0.0) as usize..(hi.x.max(0.0) as usize + 2).min(WIDE) {
                let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) * TEXEL;
                let t = &mut map[y * WIDE + x];
                if t[1] == 0.0 {
                    t[1] = ground.height_at(p.x, p.y);
                }
                t[0] += strength * (-p.distance_squared(at) / (reach * reach)).exp();
            }
        }
    }
    let mut data = Vec::with_capacity(6 * FACE * FACE * 4);
    for face in 0..6 {
        for y in 0..FACE {
            for x in 0..FACE {
                let row = (face / 3 * INNER + y).saturating_sub(1).min(HIGH - 1);
                for v in map[row * WIDE + (face % 3 * INNER + x).saturating_sub(1).min(WIDE - 1)] {
                    data.extend_from_slice(&sky::half(v).to_le_bytes());
                }
            }
        }
    }
    let _ = images.insert(&STREETS, sky::cubemap(FACE as u32, 1, TextureFormat::Rg16Float, data));
}

/// One of the few real lights that move with the player: under the nearest street lamps, and ahead of headlights.
#[derive(Component)]
enum Follow {
    Lamp(usize),
    /// The player's own headlight, then the nearest traffic's. Hung above the lamp itself, or the road at the wheel
    /// would be lit a hundred times as brightly as ten metres on.
    Beam(usize),
}

/// How many at the highest level; at the lowest only the player's own headlight.
const LAMPS: usize = 5;
const BEAMS: usize = 3;

/// Intensity (lumens, as Bevy counts them) that lights a surface `d` metres away `k` times as brightly as its colour.
fn lumens(k: f32, d: f32) -> f32 {
    4.0 * std::f32::consts::PI * std::f32::consts::PI * sky::unit() * k * d * d
}

#[allow(clippy::type_complexity)]
fn place_lights(
    (air, level): (Res<Air>, Res<Level>),
    player: Res<Player>,
    lamps: Option<Res<Lamps>>,
    traffic: Query<(&Transform, &InheritedVisibility), (With<crate::traffic::Car>, Without<Follow>)>,
    mut lights: Query<(&Follow, &mut SpotLight, &mut Transform, &mut Visibility)>,
    mut burning: ResMut<crate::rides::Lamps>,
    (mut near, mut cars): (Local<Vec<(f32, Vec3)>>, Local<Vec<(f32, Transform)>>),
) {
    // Vehicles light up at dusk and in heavy rain; a glint by day.
    let glow = 0.12 + 0.88 * air.night.max(0.5 * air.rain);
    if (glow - burning.0).abs() > 0.004 {
        burning.0 = glow;
    }
    let on = air.night > 0.05;
    if on {
        near.clear();
        near.extend(lamps.iter().flat_map(|l| l.0.iter()).map(|p| (p.distance_squared(player.pos), *p)).filter(|p| p.0 < 4_900.0));
        near.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        cars.clear();
        cars.extend(traffic.iter().filter(|(_, v)| v.get()).map(|(t, _)| (t.translation.distance_squared(player.pos), *t)).filter(|c| c.0 < 4_900.0));
        cars.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    }
    // A wet road throws a lamp's light on ahead, not back: less of it is seen, and it must not glare.
    let dull = air.night * (1.0 - 0.94 * air.wet);
    let fade = |d2: f32| smooth(68.0, 45.0, d2.sqrt()) * dull;
    for (real, mut light, mut at, mut seen) in &mut lights {
        let beam = |p: Vec3, dir: Vec3| Transform::from_translation(p).looking_to(dir - Vec3::Y * 0.12, Vec3::Y);
        let (strength, place) = match real {
            Follow::Lamp(k) => near.get(*k).map_or((0.0, *at), |(d, p)| (lumens(1.7, 7.0) * fade(*d), Transform::from_translation(*p).looking_to(Vec3::NEG_Y, Vec3::X))),
            Follow::Beam(0) => {
                let ahead = Vec3::new(-player.heading.sin(), 0.0, -player.heading.cos());
                let (rides, front, up) = match player.vehicle {
                    Vehicle::Scooter => (true, 0.4, 2.1),
                    Vehicle::Car => (true, 1.2, 2.0),
                    _ => (false, 0.0, 0.0),
                };
                (if rides { lumens(1.2, 9.0) * dull } else { 0.0 }, beam(player.pos + ahead * front + Vec3::Y * up, ahead))
            }
            Follow::Beam(k) => cars.get(k - 1).map_or((0.0, *at), |(d, t)| {
                let ahead = *t.forward();
                (lumens(0.35, 8.0) * fade(*d), beam(t.translation + ahead * 1.0 + Vec3::Y * 2.0, ahead))
            }),
        };
        let (Follow::Lamp(k) | Follow::Beam(k)) = real;
        let shown = on && strength > 0.0 && match level.0 {
            0 => matches!(real, Follow::Beam(0)),
            1 => *k < 2,
            _ => true,
        };
        seen.set_if_neq(if shown { Visibility::Inherited } else { Visibility::Hidden });
        if shown {
            light.intensity = strength;
            *at = place;
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------

/// Changes one of Bevy's own shaders before it loads: each pair's first text for its second, and `more` at the end.
pub fn patch(app: &App, shader: &str, changes: &[(&str, &str)], more: &str) {
    let bevys = app.world().resource::<EmbeddedAssetRegistry>();
    let source = bevys.remove_asset(Path::new(shader)).expect("the shader is embedded");
    let mut text = String::from_utf8_lossy(source.value()).into_owned();
    for (from, to) in changes {
        assert!(text.contains(from), "Bevy's {shader} changed: update weather.rs");
        text = text.replace(from, to);
    }
    text.push_str(more);
    bevys.insert_asset(shader.into(), Path::new(shader), text.into_bytes());
}

/// Adds weather.wesl to Bevy's shading: `apply_pbr_lighting` soaks the surface first, the sun reaches only what the
/// hills leave, and `air_fog` takes the place of Bevy's fog (which looked up the shadow map a second time). Matte light
/// comes from the third roughest level of the one light map (`STREETS` has its own map's place).
fn patch_shading(app: &App) {
    patch(app, "bevy_pbr/light_probe/environment_map.wesl", &[(
        "radiances.irradiance = textureSampleLevel(\n            bindings::diffuse_environment_map,\n            bindings::environment_map_sampler,\n            irradiance_sample_dir,\n            0.0)",
        "radiances.irradiance = textureSampleLevel(\n            bindings::specular_environment_map,\n            bindings::environment_map_sampler,\n            irradiance_sample_dir,\n            f32(light_probes.smallest_specular_mip_level_for_view) - 2.0)",
    )], "");
    // Where a corner stands from the eye, then turned: the whole matrix at once carries the camera's kilometres from the
    // world's middle, whose last digits change with every step it takes, and everything near trembled.
    patch(app, "bevy_pbr/render/view_transformations.wesl", &[(
        "    let clip_pos = view_bindings::view.clip_from_world * vec4(world_pos, 1.0);\n    return clip_pos;",
        "    let view = view_bindings::view;\n    if view.clip_from_view[3].w == 1.0 { return view.clip_from_world * vec4(world_pos, 1.0); }\n    return view.clip_from_view * vec4((view.view_from_world * vec4(world_pos - view.world_position, 0.0)).xyz, 1.0);",
    )], "");
    patch(app, "bevy_pbr/render/pbr_functions.wesl", &[
        ("fn apply_pbr_lighting(\n    in: pbr_types::PbrInput,\n) -> vec4<f32> {", "fn apply_pbr_lighting(\n    dry: pbr_types::PbrInput,\n) -> vec4<f32> {\n    let in = air_soak(dry);"),
        ("var light_contrib = lighting::directional_light(i, &lighting_input, enable_diffuse);", "var light_contrib = lighting::directional_light(i, &lighting_input, enable_diffuse) * air_sunlit(in.world_position.y);"),
        // A side turned from the sun gets none of it, whatever stands between them: no need to look in the shadow map.
        ("        var shadow: f32 = 1.0;\n        if ((in.flags & MESH_FLAGS_SHADOW_RECEIVER_BIT) != 0u\n                && (view_bindings::lights.directional_lights[i].flags", "        var shadow: f32 = 1.0;\n        if (dot(in.N, (*light).direction_to_light) > 0.0 && (in.flags & MESH_FLAGS_SHADOW_RECEIVER_BIT) != 0u\n                && (view_bindings::lights.directional_lights[i].flags"),
        ("    let view_to_world = fragment_world_position.xyz - view_world_position.xyz;\n", "    if true { return air_fog(input_color, fragment_world_position, view_world_position); }\n    let view_to_world = fragment_world_position.xyz - view_world_position.xyz;\n"),
    ], concat!(include_str!("weather.wesl"), include_str!("range.wesl")));
}

pub fn plugin(app: &mut App) {
    patch_shading(app);
    let _ = app.world_mut().resource_mut::<Assets<Image>>().insert(&STREETS, sky::cubemap(1, 1, TextureFormat::Rg16Float, vec![0; 24])); // until a city lights its streets
    let _ = app.world_mut().resource_mut::<Assets<Shader>>().insert(RAIN.id(), Shader::from_wesl(include_str!("rain.wesl"), "embedded://saptara_game/rain.wesl"));
    let light = Light::new(&almanac::sky(CHOSEN_DAY), Weather::CLEAR);
    app.add_plugins((sky::plugin, MaterialPlugin::<Rain>::default()))
        .insert_resource(Level(2))
        .insert_resource(Air { light, night: 0.0, wet: 0.0, rain: 0.0, wind: Wind::default(), gust: Vec2::ZERO, strike: None, hour: 12.0, weather: Weather::CLEAR, run: (-1.0, 12.0, 0.0, 1.0) })
        .add_systems(Startup, setup)
        .add_systems(PostUpdate, (follow, (shine, fall, place_lights)).chain().after(crate::report).before(bevy::transform::TransformSystems::Propagate));
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut domes: ResMut<Assets<Dome>>, mut rains: ResMut<Assets<Rain>>, mut images: ResMut<Assets<Image>>) {
    use bevy::camera::visibility::NoFrustumCulling;
    let none = (NoFrustumCulling, NotShadowCaster, NotShadowReceiver);
    commands.spawn((sky::dome(&mut meshes, &mut domes, &mut images), none.clone()));
    commands.spawn((Mesh3d(meshes.add(drops(3_600))), MeshMaterial3d(rains.add(Rain { light: Vec4::ZERO, wind: Vec4::ZERO })), none, Visibility::Hidden));
    let spot = |outer: f32, inner: f32, range: f32, c: Color| SpotLight { color: c, intensity: 0.0, range, radius: 0.12, outer_angle: outer, inner_angle: inner, ..default() };
    for k in 0..LAMPS {
        commands.spawn((Follow::Lamp(k), spot(1.2, 0.35, 26.0, if k % 3 == 1 { Color::linear_rgb(0.9, 0.95, 1.0) } else { Color::linear_rgb(1.0, 0.66, 0.34) }), Visibility::Hidden));
    }
    for k in 0..BEAMS {
        commands.spawn((Follow::Beam(k), spot(0.74, 0.0, 60.0, Color::linear_rgb(1.0, 0.9, 0.72)), Visibility::Hidden));
    }
}
