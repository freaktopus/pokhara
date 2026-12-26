//! Saptara's game: a Bevy app compiled to WebAssembly (decision 0016).
//!
//! The page talks to it through a few exported functions: `boot` once, then `load_city`, `pause`, `resume`, and
//! `state` for the HUD and tests. A browser page can start Bevy's event loop only once, so leaving the game pauses
//! it and entering a city again hands it new ground.

mod aircraft;
mod airport;
mod avatars;
mod between;
mod boats;
mod camera;
mod city;
mod drawing;
mod feel;
mod figure;
mod foot;
mod ghat;
mod hear;
mod humps;
mod landmarks;
mod paraglide;
mod quality;
mod rides;
mod rings;
mod sky;
mod textures;
mod traffic;
mod travel;
mod trees;
mod vehicles;
mod wrecks;
mod weather;
mod world;

use std::sync::Mutex;

use bevy::prelude::*;
use bevy::camera::Exposure;
use bevy::light::{CascadeShadowConfigBuilder, EnvironmentMapLight};
use bevy::post_process::bloom::Bloom;
use bevy::render::view::Tonemapping;
use bevy::time::Fixed;
use bevy::winit::{UpdateMode, WinitSettings};
use saptara_sim::{hands, Controls, Heightfield, Scooter, TICK_HZ};
use wasm_bindgen::prelude::*;

use camera::follow_camera;

/// Messages from the page, picked up by the app on its next frame.
struct Inbox {
    /// The page's choice of two-wheeler and car, until rides.rs takes it.
    ride: Option<[u8; 2]>,
    city: Option<(Heightfield, f32, f32, f32)>, // ground, spawn x, spawn z, heading
    paused: bool,
    scene: Option<city::Scene>,
    /// What the HUD, sound, map and tests read: see `state`.
    state: [f32; STATE],
    /// The shared world (docs/specs/shared-world.md): everyone else's latest records, `[id, x, y, z, h, v, s, e]`
    /// each, taken by `avatars`; the player's own emote; where remote players show on screen; and events for the
    /// page (`[kind, a, b]` each).
    others: Option<Vec<f32>>,
    others_rides: Option<Vec<f32>>,
    emote: u8,
    on_screen: Vec<f32>,
    /// The box round the player's own person on screen while on foot (`player_on_screen`), filled by `avatars`.
    mine: [f32; 4],
    /// What the player wears (`wear`) and what others do (`set_looks`), until figure.rs and avatars.rs take them.
    look: Option<figure::Look>,
    looks: Option<Vec<f32>>,
    events: Vec<f32>,
    /// Who is saying a line now and how loud it is at this moment, 0..1 (`voice`), read by figure.rs.
    voice: (u32, f32),
    /// What can be heard going by (`hear`).
    near: Vec<f32>,
    /// The page's answer at an airport (`choose_flight`), taken by `vehicles`.
    flight: Option<u8>,
    /// The city's airports, ring course and scenic flight (`load_airports`), taken by `airport`.
    airports: Option<(Vec<f32>, Vec<f32>, Vec<f32>)>,
    /// Where the page puts the player down next (`respawn`): x, z, heading, vehicle. Taken by `vehicles::respawn`.
    respawn: Option<(f32, f32, f32, u8)>,
}

/// x, y, z (m), speed (m/s), heading (rad, 0 north, growing to the left), vehicle (`Vehicle as u8`), building (1
/// while the streets round a respawned player are still going up), then what the ride feels like (`feel::Feel`).
const STATE: usize = 7 + feel::FIELDS;

static INBOX: Mutex<Inbox> = Mutex::new(Inbox {
    ride: None,
    city: None,
    paused: false,
    scene: None,
    state: [0.0; STATE],
    others: None,
    others_rides: None,
    emote: 0,
    on_screen: Vec::new(),
    mine: [0.0; 4],
    look: None,
    looks: None,
    events: Vec::new(),
    voice: (0, 0.0),
    near: Vec::new(),
    flight: None,
    airports: None,
    respawn: None,
});

fn inbox() -> std::sync::MutexGuard<'static, Inbox> {
    INBOX.lock().unwrap_or_else(|e| e.into_inner())
}

/// Starts the engine in the canvas matching `canvas` (a CSS selector). Call once per page.
#[wasm_bindgen]
pub fn boot(canvas: &str) {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Saptara".into(),
                canvas: Some(canvas.into()),
                fit_canvas_to_parent: true,
                // Arrow keys and space steer the scooter, not the page.
                prevent_default_event_handling: true,
                ..default()
            }),
            ..default()
        }))
        .insert_resource(WinitSettings::game())
        .insert_resource(Time::<Fixed>::from_hz(TICK_HZ))
        .insert_resource(ClearColor(world::SKY))
        .init_resource::<Player>()
        .init_resource::<camera::Chase>()
        .add_systems(Startup, setup)
        .add_systems(Update, (take_mail, vehicles::respawn, read_controls, city::stream).chain())
        .add_systems(FixedUpdate, ride)
        .add_systems(PostUpdate, (report, follow_camera).before(bevy::transform::TransformSystems::Propagate))
        .add_plugins((quality::plugin, (drawing::plugin, weather::plugin), textures::plugin, rides::plugin, figure::plugin, vehicles::plugin, traffic::plugin, foot::plugin, avatars::plugin, boats::plugin, landmarks::plugin, airport::plugin, (paraglide::plugin, rings::plugin, aircraft::plugin), (feel::plugin, hear::plugin, wrecks::plugin), between::plugin))
        .run();
}

/// Gives the engine a city's ground: `metres` row by row from the north-west, `columns` × `rows` samples over
/// `size_x` × `size_z` metres, and where the scooter starts.
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn load_city(metres: Vec<f32>, columns: usize, rows: usize, size_x: f32, size_z: f32, spawn_x: f32, spawn_z: f32, heading: f32) {
    inbox().city = Some((Heightfield::new(columns, rows, size_x, size_z, metres), spawn_x, spawn_z, heading));
}

/// The city's houses, roads and water, and the wide mountain grid, in the ground's metres (see `city::Scene`).
/// Call before `load_city`, so both arrive on the same frame.
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn load_scene(buildings: Vec<f32>, roads: Vec<f32>, water: Vec<f32>, sky: Vec<f32>, sky_columns: usize, sky_rows: usize, sky_size_x: f32, sky_size_z: f32, sky_x: f32, sky_z: f32, detail: f32) {
    let skyline = (!sky.is_empty()).then(|| (Heightfield::new(sky_columns, sky_rows, sky_size_x, sky_size_z, sky), Vec2::new(sky_x, sky_z)));
    inbox().scene = Some(city::Scene { buildings, roads, water, skyline, detail, cover: None });
}

/// Optional north-up satellite colour for the pending scene, matching its heightfield bounds.
#[wasm_bindgen]
pub fn load_cover(rgba: Vec<u8>, width: u32, height: u32) {
    if (1..=4096).contains(&width) && (1..=4096).contains(&height) && rgba.len() == (width * height * 4) as usize && let Some(scene) = &mut inbox().scene {
        feel::cover(&rgba, width, height);
        scene.cover = Some((rgba, width, height));
    }
}

/// The city's airports, the ring course and the scenic flight, in the ground's metres (see `airport::build`):
/// `airports` holds `[n, x0, z0, x1, z1, width, then n outline points x, z]` per airport (its runway's two ends
/// and width, and its grounds); `course` is `[airport index, ring radius, then x, z, height above the ground per
/// ring]` (empty for none); `sights` is `[x, z, height above the ground]` per place the scenic flight passes.
/// Call before `load_city`, so they arrive with the city's ground.
#[wasm_bindgen]
pub fn load_airports(airports: Vec<f32>, course: Vec<f32>, sights: Vec<f32>) {
    inbox().airports = Some((airports, course, sights));
}

/// The page's painted shop signs: an RGBA atlas, `width` × `height`, rows from the top (see `city::set_signs`).
/// Call before `load_scene`.
#[wasm_bindgen]
pub fn load_signs(rgba: Vec<u8>, width: u32, height: u32) {
    city::set_signs(rgba, width, height);
}

/// Phewa's boats for the next city (content/boats.json): the boat stands `[x, z, …]` on land, and the names painted on the boats and the rental
/// booth's board, an RGBA atlas `width` × `height` (see `boats::set_places`). Call before `load_city`.
#[wasm_bindgen]
pub fn load_boats(stands: Vec<f32>, names: Vec<u8>, width: u32, height: u32) {
    boats::set_places(stands, names, width, height);
}

/// For tests and screenshots: puts the player, if on foot, beside boat stand `i`.
#[wasm_bindgen]
pub fn go_to_stand(i: u32) {
    boats::go_to_stand(i as usize);
}

/// Puts the player down at once at (`x`, `z`) facing `heading` (rad), on foot (`vehicle` 3) or riding the scooter
/// (0), at the nearest free spot there, with the scooter parked nearby; a flight, a boat or a called car or plane is
/// left behind. Waits for a city that is still loading. The city's detail round the spot then goes up over a few
/// frames, which the page hides behind a fade until `state()[6]` drops to 0 (see `vehicles::respawn`).
#[wasm_bindgen]
pub fn respawn(x: f32, z: f32, heading: f32, vehicle: u8) {
    inbox().respawn = Some((x, z, heading, vehicle));
}

/// Stops the clock and drops to a slow redraw while the landing page is showing.
#[wasm_bindgen]
pub fn pause() {
    inbox().paused = true;
}

#[wasm_bindgen]
pub fn resume() {
    inbox().paused = false;
}

/// The player, whatever they ride: x, y, z (m), speed (m/s), heading (rad, 0 north, growing to the left), the
/// vehicle (0 scooter, 1 car, 2 plane, 3 on foot, 4 boat, 5 paraglider, 7 helicopter), and 1 while the streets round them are still
/// being built after a `respawn` (0 once they are all in); then the throttle, revs, gear, tyre slip, surface,
/// suspension speed, brake, wetness and wind (docs/specs/shared-world.md, Engine ↔ page).
#[wasm_bindgen]
pub fn state() -> Vec<f32> {
    inbox().state.to_vec()
}

/// Everyone else in the player's world, as the server last sent them: `[id, x, y, z, h, v, s, e]` per player.
#[wasm_bindgen]
pub fn set_others(records: Vec<f32>) {
    inbox().others = Some(records);
}

/// Who of the people in `set_others` is saying a line now, and how loud it is at this moment, 0..1: every frame. Their
/// mouth follows it. 0 for silence.
#[wasm_bindgen]
pub fn voice(id: u32, loud: f32) {
    inbox().voice = (id, loud.clamp(0.0, 1.0));
}

/// Which two-wheeler and car everyone else has: `[id, r]` per player, `r` the first plus 16 times the second.
#[wasm_bindgen]
pub fn set_rides(records: Vec<f32>) {
    inbox().others_rides = Some(records);
}

/// Where each remote player shows on screen: `[id, sx, sy, visible]` per player, in CSS pixels.
#[wasm_bindgen]
pub fn others_on_screen() -> Vec<f32> {
    inbox().on_screen.clone()
}

/// What the player wears, from the wardrobe: outfit, face, skin, hair, colour (figure.rs `Look`; content/wardrobe.json).
#[wasm_bindgen]
pub fn wear(outfit: u8, face: u8, skin: u8, hair: u8, colour: u8) {
    inbox().look = Some([outfit, face, skin, hair, colour]);
}

/// What everyone else in the world wears, all of them each time: `[id, outfit, face, skin, hair, colour]` per player.
/// Anyone not in it keeps the look their id gives them.
#[wasm_bindgen]
pub fn set_looks(records: Vec<f32>) {
    inbox().looks = Some(records);
}

/// The box round the player's own person, in CSS pixels: left, top, right, bottom. All 0 when not on foot or in view.
#[wasm_bindgen]
pub fn player_on_screen() -> Vec<f32> {
    inbox().mine.to_vec()
}

/// The player's own emote: 1 wave, 2 namaste, 3 dance, 4 cheer; 0 stops it.
#[wasm_bindgen]
pub fn set_emote(id: u8) {
    inbox().emote = id;
}

/// What happened since the last call, for the page: `[kind, a, b]` per event (see the shared-world spec).
#[wasm_bindgen]
pub fn take_events() -> Vec<f32> {
    std::mem::take(&mut inbox().events)
}

/// Which two-wheeler and which car the player has (src/core/garage.ts lists them; anything else is ignored).
#[wasm_bindgen]
pub fn choose_ride(bike: u8, car: u8) {
    inbox().ride = Some([bike, car]);
}

/// The page's answer at an airport: 1 fly your own plane, 2 ride as a passenger, 3 the ring flight.
#[wasm_bindgen]
pub fn choose_flight(kind: u8) {
    inbox().flight = Some(kind);
}

/// What the player is riding. The page reads it as a number (`state()[5]`).
#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Vehicle {
    #[default]
    Scooter = 0,
    Car = 1,
    Plane = 2,
    OnFoot = 3,
    Boat = 4,
    Paraglider = 5,
}

/// Where the player is and what they ride: whichever vehicle is active writes it every tick, and the camera, the
/// page (HUD, map, sound) and traffic read it.
#[derive(Resource, Default, Clone, Copy, Debug, PartialEq)]
pub struct Player {
    pub pos: Vec3,
    /// Metres per second along the heading; negative when reversing.
    pub speed: f32,
    /// Radians; 0 faces north (-z), growing to the left.
    pub heading: f32,
    /// Radians the player's path climbs, for the chase camera; 0 on foot and afloat.
    pub pitch: f32,
    pub vehicle: Vehicle,
    /// How far behind and above the chase camera sits, in metres (set by the active vehicle).
    pub camera_back: f32,
    pub camera_up: f32,
}

#[derive(Resource)]
struct Ground(Heightfield);

#[derive(Resource)]
struct Rider(Scooter);

#[derive(Resource, Default)]
struct Input(Controls);

#[derive(Component)]
struct ScooterBody;

#[derive(Component)]
struct FollowCamera;

fn setup(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    commands.insert_resource(Input::default());
    let light = sky::map(&mut images);
    commands.spawn((
        Camera3d::default(),
        Projection::from(PerspectiveProjection { fov: camera::VIEW, near: 0.2, far: 150_000.0, ..default() }),
        Tonemapping::AcesFitted, // filmic, and needs no lookup tables
        Exposure { ev100: sky::EV100 },
        Bloom::NATURAL,
        // The weather sets the fog, the light maps' strength and the sun below every frame (weather.rs `shine`).
        DistanceFog::default(),
        EnvironmentMapLight { diffuse_map: weather::STREETS, specular_map: light, intensity: sky::unit() * sky::SKY_LIGHT, ..default() },
        Transform::from_xyz(0.0, 10.0, 10.0),
        FollowCamera,
    ));
    commands.spawn((
        DirectionalLight { shadow_maps_enabled: true, shadow_depth_bias: 0.03, shadow_normal_bias: 0.8, ..default() },
        CascadeShadowConfigBuilder { num_cascades: 1, maximum_distance: 160.0, first_cascade_far_bound: 160.0, ..default() }.build(),
        Transform::default(),
    ));
    // The player's scooter: a root the simulation moves; rides.rs puts the machine on it, figure.rs its rider.
    commands.spawn((Transform::default(), Visibility::default(), ScooterBody, figure::Gesture::default()));
}

/// Applies the page's messages: a new city's ground, and pause or resume.
#[allow(clippy::too_many_arguments)]
fn take_mail(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut leaves: ResMut<Assets<textures::Leaves>>,
    mut facades: ResMut<Assets<textures::Facade>>,
    mut far_walls: ResMut<Assets<textures::FarWalls>>,
    (mut grounds, mut peaks): (ResMut<Assets<textures::Ground>>, ResMut<Assets<textures::Peaks>>),
    (old, mut left): (Query<Entity, With<world::Terrain>>, ResMut<wrecks::Left>),
    mut time: ResMut<Time<Virtual>>,
    mut winit: ResMut<WinitSettings>,
    mut player: ResMut<Player>,
    mut started: Local<bool>,
) {
    let mut mail = inbox();
    // A city waits out the first frame, while the stand-in light uploads (sky::map).
    let ready = std::mem::replace(&mut *started, true);
    if let Some((mut ground, x, z, heading)) = mail.city.take_if(|_| ready) {
        // The city builds round the player: start there, not wherever the last city was left.
        player.pos = Vec3::new(x, ground.height_at(x, z), z);
        rides::clear_parked();
        left.clear(&mut commands);
        for e in &old {
            commands.entity(e).despawn();
        }
        // A city lays its own ground (sunk under its lake); without one, the bare ground.
        if let Some(mut scene) = mail.scene.take() {
            match &mut scene.skyline {
                Some((sky, corner)) => {
                    sky.underlay(&ground, corner.to_array());
                    commands.insert_resource(vehicles::Skyline(sky.clone(), *corner));
                }
                None => commands.remove_resource::<vehicles::Skyline>(),
            }
            let streets = city::spawn(&mut commands, &mut meshes, &mut materials, &mut leaves, &mut facades, &mut far_walls, &mut grounds, &mut peaks, &mut images, &mut ground, scene, Vec2::new(x, z), mail.airports.as_ref().map_or(&[], |a| a.0.as_slice()));
            commands.insert_resource(streets);
        } else {
            commands.insert_resource(sky::Bake::default());
            world::spawn_terrain(&mut commands, &mut meshes, &mut materials, &mut grounds, &mut images, &ground, Vec3::ZERO, None, None);
        }
        commands.insert_resource(Rider(Scooter::new(x, z, heading, &ground)));
        commands.insert_resource(Ground(ground));
    }
    if mail.paused != time.is_paused() {
        if mail.paused {
            time.pause();
            // Hidden behind the map: no redraws until the page resumes it (an hour is "never" in practice).
            winit.focused_mode = UpdateMode::reactive_low_power(std::time::Duration::from_secs(3600));
            winit.unfocused_mode = winit.focused_mode;
        } else {
            time.unpause();
            *winit = WinitSettings::game();
        }
    }
}

/// Keyboard to controls: W/↑ throttle, S/↓ or space brake (and reverse), A/← and D/→ steer. In the car space is the
/// handbrake instead (vehicles.rs `drive`).
fn read_controls(keys: Res<ButtonInput<KeyCode>>, player: Res<Player>, mut input: ResMut<Input>) {
    let down = |a: KeyCode, b: KeyCode| keys.pressed(a) || keys.pressed(b);
    input.0 = Controls {
        throttle: if down(KeyCode::KeyW, KeyCode::ArrowUp) { 1.0 } else { 0.0 },
        brake: if down(KeyCode::KeyS, KeyCode::ArrowDown) || keys.pressed(KeyCode::Space) && player.vehicle != Vehicle::Car { 1.0 } else { 0.0 },
        steer: (down(KeyCode::KeyA, KeyCode::ArrowLeft) as i8 - down(KeyCode::KeyD, KeyCode::ArrowRight) as i8) as f32,
    };
}

/// One fixed tick of the ride, then the scooter's picture follows the simulation. Only while riding it: parked,
/// it stays where it was left.
#[allow(clippy::too_many_arguments)]
pub(crate) fn ride(
    ground: Option<Res<Ground>>,
    obstacles: Option<Res<vehicles::Obstacles>>,
    rider: Option<ResMut<Rider>>,
    input: Res<Input>,
    (time, choice): (Res<Time<Fixed>>, Res<rides::Choice>),
    mut player: ResMut<Player>,
    mut body: Query<&mut Transform, With<ScooterBody>>,
    mut help: Local<f32>, // how far the rider's hands have taken over
    (paved, land, mut feel): (Option<Res<foot::Paved>>, Option<Res<feel::Under>>, ResMut<feel::Feel>),
) {
    let (Some(ground), Some(mut rider)) = (ground, rider) else { return };
    if player.vehicle != Vehicle::Scooter {
        return;
    }
    let s = &mut rider.0;
    s.build = choice.build();
    let (afloat, came) = (s.depth > 0.0, s.speed.abs());
    let dt = time.delta_secs();
    let input = crate::travel::scooter(s).unwrap_or(input.0);
    let turn = s.turning();
    let c = obstacles.as_ref().map_or(input, |o| hands::wary(input, &mut help, &o.walls, [s.x, s.z], s.heading, s.speed, turn, feel.brakes(), dt));
    s.step(c, dt, &feel::under(&ground.0, land.as_deref(), paved.as_deref(), feel.wet));
    if let Some(o) = &obstacles {
        let (mut p, was) = ([s.x, s.z], s.speed.abs());
        if o.walls.nudge(&mut p, &mut s.heading, &mut s.speed, &vehicles::SCOOTER, c.steer, dt) {
            feel.hit(was - s.speed.abs(), feel::Hit::Wall);
            (s.x, s.z) = (p[0], p[1]);
            s.straighten();
        }
    }
    if s.depth > 0.0 && !afloat {
        feel.hit(came * 0.7, feel::Hit::Water); // what the first metre or two takes
    }
    for mut t in &mut body {
        *t = rides::placed(s);
    }
    *player = Player { pos: Vec3::new(s.x, s.y, s.z), speed: s.speed, heading: s.heading, pitch: s.feet().1 * 0.7, vehicle: Vehicle::Scooter, camera_back: 6.0, camera_up: 2.6 };
}

/// Publishes the player for the page (HUD, map, sound) and tests.
fn report(player: Res<Player>, rings: Res<rings::Rings>, city: Option<Res<city::City>>, feel: Res<feel::Feel>) {
    let p = *player;
    let building = city.is_some_and(|c| c.rushing());
    let mut state = [0.0; STATE];
    state[..7].copy_from_slice(&[p.pos.x, p.pos.y, p.pos.z, p.speed, p.heading, p.vehicle as u8 as f32, building as u8 as f32]);
    if player.vehicle == Vehicle::Plane && rings.craft().is_some_and(|c| c.kind == saptara_sim::craft::Kind::Helicopter) {
        state[5] = 7.0;
    }
    state[7..].copy_from_slice(&feel.fields());
    inbox().state = state;
}
