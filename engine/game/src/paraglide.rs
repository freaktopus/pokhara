//! Paragliding from Sarangkot (docs/specs/shared-world.md S12): the launch and the landing field by Phewa with their
//! windsocks, mats and waiting wings; the player's flight, alone or as a local pilot's passenger; the wing itself;
//! other gliders and black kites that circle in the real thermals and so mark them; and the views (V).
//!
//! The handling, the air and the local pilot are `saptara_sim::paraglide`; the places come from the page
//! (content/paragliding.json, `load_glide`), which also shows the panel, the numbers and the score.

use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Mutex;

use bevy::asset::{RenderAssetUsages, uuid_handle};
use bevy::image::{ImageAddressMode, ImageSampler};
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use saptara_sim::paraglide::{Air, BANK, Event, Phase, Site, Stick, TRIM, Tandem, Wing};
use saptara_sim::people::{self, Gait, Seen, Walker};
use saptara_sim::seed::{hash, noise};
use saptara_sim::shape::{self, P};
use wasm_bindgen::prelude::*;

use crate::airport::{Paint, lin};
use crate::city::Streets;
use crate::figure::{self, Body, Cast, Dress, Figure, Seat, who};
use crate::foot::{self, Feet, Paved};
use crate::vehicles::{self, Garage, Obstacles, Skyline};
use crate::world::Terrain;
use crate::{FollowCamera, Ground, Input, Player, Rider, Vehicle, inbox};

pub fn plugin(app: &mut App) {
    let shader = bevy::shader::Shader::from_wesl(include_str!("paraglide.wesl"), "embedded://saptara_game/paraglide.wesl");
    let _ = app.world_mut().resource_mut::<Assets<bevy::shader::Shader>>().insert(SAIL_SHADER.id(), shader);
    app.add_plugins(MaterialPlugin::<SailMaterial>::default())
        .add_systems(PreUpdate, clip_in_or_out.after(bevy::input::InputSystems))
        .add_systems(Update, (build.run_if(resource_exists_and_changed::<Streets>), watch, draw, soar).chain())
        .add_systems(FixedUpdate, fly)
        // After the chase camera; `landmarks::look` (screenshots) still has the last word.
        .add_systems(PostUpdate, view.after(crate::follow_camera).before(crate::landmarks::hold_camera).before(bevy::transform::TransformSystems::Propagate));
}

// ---- The page --------------------------------------------------------------------------------------------------

/// `take_events` kinds (docs/specs/shared-world.md, Engine ↔ page).
mod kind {
    pub const AT_LAUNCH: f32 = 20.0;
    pub const LEFT_LAUNCH: f32 = 21.0;
    pub const AIRBORNE: f32 = 22.0;
    pub const LANDED: f32 = 23.0;
    pub const RESET: f32 = 24.0;
    pub const AT_LANDING: f32 = 25.0;
    pub const LEFT_LANDING: f32 = 26.0;
}

fn event(kind: f32, a: f32, b: f32) {
    inbox().events.extend_from_slice(&[kind, a, b]);
}

static PLACES: Mutex<Option<Site>> = Mutex::new(None);
static CHOICE: Mutex<Option<u8>> = Mutex::new(None);
static PUT: Mutex<Option<[f32; 4]>> = Mutex::new(None);
const LIVE: usize = 11;
static NOW: Mutex<[f32; LIVE]> = Mutex::new([0.0; LIVE]);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The next city's paragliding, in its ground's metres: the launch x, z and heading (rad), the landing target x, z,
/// the wind (m/s along x and z), a view over the lake x, z, then thermals x, z each. Call before `load_city`; an
/// empty list for a city without.
#[wasm_bindgen]
pub fn load_glide(data: Vec<f32>) {
    *lock(&PLACES) = (data.len() >= 11 && data.iter().all(|v| v.is_finite())).then(|| Site {
        launch: [data[0], data[1]],
        heading: data[2],
        target: [data[3], data[4]],
        wind: [data[5], data[6]],
        lookout: [data[7], data[8]],
        house: data[9..].as_chunks::<2>().0.to_vec(),
    });
}

/// The page's answer at the launch: 1 fly yourself, 2 ride with a local pilot.
#[wasm_bindgen]
pub fn choose_glide(kind: u8) {
    *lock(&CHOICE) = Some(kind);
}

/// For the story's shots, tests and screenshots: in the air at once, `above` metres over (`x`, `z`), flying `heading`;
/// after `choose_glide(2)` with the local pilot, on the way over the lake and down.
#[wasm_bindgen]
pub fn place_glide(x: f32, z: f32, above: f32, heading: f32) {
    *lock(&PUT) = Some([x, z, above, heading]);
}

/// The flight's numbers for the page: phase (0 launch, 1 air, 2 landed), metres above the ground, climb (m/s),
/// seconds flown, metres gained over the take-off, metres to the target, its direction (rad left of straight ahead),
/// 1 with a local pilot, how far the wing is up (0..1), the brakes left and right (0..1).
#[wasm_bindgen]
pub fn glide_state() -> Vec<f32> {
    lock(&NOW).to_vec()
}

/// Ground the city keeps houses and trees off: the launch with the first metres of the run, and the landing field.
pub fn clearings() -> Vec<P> {
    lock(&PLACES).as_ref().map_or_else(Vec::new, |s| {
        let f = [-s.heading.sin(), -s.heading.cos()];
        let at = |p: P, d: f32| [p[0] + f[0] * d, p[1] + f[1] * d];
        vec![s.launch, at(s.launch, -14.0), at(s.launch, 25.0), at(s.launch, 55.0), at(s.launch, 85.0), s.target, [s.target[0] - 40.0, s.target[1] + 10.0], [s.target[0] + 40.0, s.target[1] - 15.0]]
    })
}

/// Whether `p` is among the wings laid out at the launch: no place to park.
pub(crate) fn among_wings(p: P) -> bool {
    lock(&PLACES).as_ref().is_some_and(|s| (p[0] - s.launch[0]).hypot(p[1] - s.launch[1]) < 24.0)
}

// ---- State -----------------------------------------------------------------------------------------------------

#[derive(Resource)]
pub(crate) struct Sky {
    site: Site,
    air: Air,
    /// Phewa's level, where the water is.
    level: f32,
}

#[derive(Resource)]
pub(crate) struct Flight {
    wing: Wing,
    rig: Rig,
    /// The local pilot's plan, whether they fly this one, and their figure behind the passenger.
    guide: Tandem,
    tandem: bool,
    guide_body: Body,
    own: Own,
    first_person: bool,
    /// Counting down to being put back on the landing field (or the launch) after water or a wall.
    fall: Option<f32>,
    /// The wing still lies where the last flight ended.
    resting: bool,
    /// Which place the page was last told the player is at: 0 neither, 1 the launch, 2 the landing field.
    told: u8,
    /// The chase view's own smoothed heading.
    gaze: f32,
    shadow: Entity,
    casting: bool,
}

/// Ground height for a wing: the ground, the hills round the city, and the lake's surface.
fn floor_at(ground: &Ground, sky: Option<&Skyline>, lake: Option<&Obstacles>, level: f32, x: f32, z: f32) -> f32 {
    let y = vehicles::floor(&ground.0, sky, x, z);
    if y < level + 8.0 && lake.is_some_and(|o| o.lake.len() >= 3 && shape::contains(&o.lake, [x, z])) { level } else { y }
}

/// How near the launch (metres) you clip in, and how near the target the page offers the way back up.
const CLIP_IN: f32 = 16.0;
const FIELD: f32 = 45.0;
/// Seconds on the ground after landing before you are out of the harness.
const UNCLIP: f32 = 2.8;
/// Seconds the page has to fade out before a soft reset.
const FADE: f32 = 0.45;
/// The wing turns for home this far from the map's edge, metres.
const EDGE: f32 = 500.0;

fn gliding(w: &Wing, wind: P) -> Player {
    Player { pos: Vec3::new(w.x, w.y, w.z), speed: w.over_ground(wind), heading: w.heading, pitch: 0.0, vehicle: Vehicle::Paraglider, camera_back: 12.0, camera_up: 2.0 }
}

/// F, before foot.rs sees it: on foot at the launch it asks the page to offer the flights (unless your own vehicle is
/// right beside you), on the ground it takes you out of the harness, and with a local pilot in the air it skips to
/// the landing. The page's choice clips you in. V changes the view.
#[allow(clippy::too_many_arguments)]
fn clip_in_or_out(
    mut keys: ResMut<ButtonInput<KeyCode>>,
    time: Res<Time<Virtual>>,
    sky: Option<Res<Sky>>,
    ground: Option<Res<Ground>>,
    hills: Option<Res<Skyline>>,
    (obstacles, paved): (Option<Res<Obstacles>>, Option<Res<Paved>>),
    rider: Option<Res<Rider>>,
    garage: Res<Garage>,
    mut player: ResMut<Player>,
    feet: Option<ResMut<Feet>>,
    flight: Option<ResMut<Flight>>,
) {
    let chosen = lock(&CHOICE).take();
    let (Some(sky), Some(ground), Some(mut feet), Some(mut flight)) = (sky, ground, feet, flight) else { return };
    if time.is_paused() {
        return;
    }
    let here = [player.pos.x, player.pos.z];
    let near = |p: P, r: f32| (p[0] - here[0]).hypot(p[1] - here[1]) < r;
    let floor = |x: f32, z: f32| floor_at(&ground, hills.as_deref(), obstacles.as_deref(), sky.level, x, z);
    let pressed = keys.just_pressed(KeyCode::KeyF);
    let landing = crate::inbox().respawn.is_some(); // put down first, then up in the air
    if !landing && let Some([x, z, above, heading]) = lock(&PUT).take() {
        let mut w = Wing::new(&sky.site, floor);
        (w.x, w.y, w.z, w.heading) = (x, floor(x, z) + above, z, heading);
        (w.phase, w.up, w.speed, w.flown) = (Phase::Air, 1.0, TRIM, 30.0);
        flight.wing = w;
        (flight.tandem, flight.fall, flight.resting, flight.gaze) = (chosen == Some(2), None, false, heading);
        flight.guide.out();
        *player = gliding(&flight.wing, sky.site.wind);
        return;
    }
    if player.vehicle == Vehicle::OnFoot {
        if let Some(kind @ (1 | 2)) = chosen
            && near(sky.site.launch, CLIP_IN * 2.0)
        {
            flight.wing = Wing::new(&sky.site, floor);
            (flight.guide, flight.tandem, flight.fall, flight.resting) = (Tandem::default(), kind == 2, None, false);
            flight.gaze = sky.site.heading;
            *player = gliding(&flight.wing, sky.site.wind);
        } else if pressed && (near(sky.site.launch, CLIP_IN) || near(sky.site.target, FIELD)) {
            if people::nearest(here, &foot::parked(rider.as_deref(), &garage)).is_some() {
                return;
            }
            keys.clear_just_pressed(KeyCode::KeyF);
            event(if near(sky.site.launch, CLIP_IN) { kind::AT_LAUNCH } else { kind::AT_LANDING }, 0.0, 1.0);
        }
        return;
    }
    if player.vehicle != Vehicle::Paraglider {
        return;
    }
    if keys.just_pressed(KeyCode::KeyV) {
        flight.first_person = !flight.first_person;
    }
    let fl = &mut *flight;
    let w = &mut fl.wing;
    let mut out = w.phase == Phase::Down && w.since > UNCLIP;
    if pressed {
        keys.clear_just_pressed(KeyCode::KeyF);
        if w.phase != Phase::Air {
            out = true;
        } else if fl.tandem {
            let p = Tandem::entry(&sky.site);
            let y = floor(p[0], p[1]) + 150.0;
            if w.y > y + 60.0 {
                (w.x, w.y, w.z) = (p[0], y, p[1] - 45.0);
                fl.guide.skip();
            }
        }
    }
    if out && fl.fall.is_none() {
        let solid = foot::parked(rider.as_deref(), &garage);
        let at = foot::footing(obstacles.as_deref(), paved.as_deref(), &solid);
        let p = people::beside([w.x, w.z], w.heading, 0.0, |p| at.free(p));
        feet.walker = Walker::new(p[0].clamp(2.0, ground.0.size_x - 2.0), p[1].clamp(2.0, ground.0.size_z - 2.0), w.heading, &ground.0, &at);
        fl.resting = true;
        *player = foot::on_foot(&feet.walker);
    }
}

/// One fixed tick in the harness.
#[allow(clippy::too_many_arguments)]
pub(crate) fn fly(
    rings: Res<crate::rings::Rings>,
    sky: Option<Res<Sky>>,
    ground: Option<Res<Ground>>,
    hills: Option<Res<Skyline>>,
    obstacles: Option<Res<Obstacles>>,
    input: Res<Input>,
    time: Res<Time<Fixed>>,
    mut player: ResMut<Player>,
    flight: Option<ResMut<Flight>>,
) {
    let (Some(sky), Some(ground), Some(mut flight)) = (sky, ground, flight) else { return };
    let fl = &mut *flight;
    if player.vehicle != Vehicle::Paraglider {
        fl.fall = None;
        return;
    }
    if let Some(c) = rings.craft() {
        // Through the story's rings: only the wing's picture is ours.
        let pull = [c.turning, -c.turning].map(|t| (t * 1.2 + (c.climb + 1.9) * 0.12).clamp(0.0, 0.8));
        let w = &mut fl.wing;
        ([w.x, w.y, w.z], w.heading, w.bank, w.pitch) = (c.at, c.heading, c.bank, c.pitch);
        (w.speed, w.climb, w.phase, w.up, w.brakes, w.flown) = (c.speed, c.climb, Phase::Air, 1.0, pull, 30.0);
        (fl.tandem, fl.fall, fl.resting) = (false, None, false);
        *player = gliding(&fl.wing, [0.0, 0.0]);
        return;
    }
    let dt = time.delta_secs();
    let floor = |x: f32, z: f32| floor_at(&ground, hills.as_deref(), obstacles.as_deref(), sky.level, x, z);
    let (w, site) = (&mut fl.wing, &sky.site);
    if let Some(left) = &mut fl.fall {
        *left -= dt;
        if *left <= 0.0 {
            // Barely off the launch, try again from there; else the landing field.
            let back = (w.x - site.launch[0]).hypot(w.z - site.launch[1]) < 400.0;
            let p = if back { site.launch } else { site.target };
            inbox().respawn = Some((p[0], p[1] - 3.0, site.heading, Vehicle::OnFoot as u8));
            *left = f32::MAX; // once: `vehicles::respawn` does the rest
        }
        return;
    }
    let above = w.y - floor(w.x, w.z);
    let mut stick = if fl.tandem {
        fl.guide.fly(w, site, &sky.air, dt, floor)
    } else {
        Stick { turn: input.0.steer, brake: input.0.brake, bar: input.0.throttle }
    };
    let home = |w: &Wing| {
        let off = (-(site.target[0] - w.x)).atan2(-(site.target[1] - w.z)) - w.heading;
        off.sin().atan2(off.cos())
    };
    let g = &ground.0;
    if w.phase == Phase::Air && !((EDGE..g.size_x - EDGE).contains(&w.x) && (EDGE..g.size_z - EDGE).contains(&w.z)) {
        stick.turn = (home(w) * 1.5).clamp(-1.0, 1.0);
    }
    let lift = if w.phase == Phase::Air { sky.air.lift([w.x, w.y, w.z], time.elapsed_secs(), &floor) } else { 0.0 };
    let was = w.phase;
    match w.step(stick, dt, site.wind, lift, floor) {
        Some(Event::Airborne) => event(kind::AIRBORNE, 0.0, 0.0),
        Some(Event::Landed(hit)) => {
            if obstacles.as_ref().is_some_and(|o| o.lake.len() >= 3 && shape::contains(&o.lake, [w.x, w.z])) {
                fl.fall = Some(FADE);
                event(kind::RESET, 1.0, 0.0);
            } else {
                event(kind::LANDED, (w.x - site.target[0]).hypot(w.z - site.target[1]), hit);
            }
        }
        None => {}
    }
    if let Some(o) = obstacles.as_ref() {
        let mut p = [w.x, w.z];
        if was != Phase::Air {
            o.walls.bump(&mut p, &mut w.heading, &mut w.pace, &[(0.0, 0.4)], 0.0);
            (w.x, w.z) = (p[0], p[1]);
        } else if w.phase == Phase::Air && above < 60.0 && o.walls.push(p, 0.6, above) != [0.0, 0.0] {
            fl.fall = Some(FADE);
            event(kind::RESET, 2.0, 0.0);
        }
    }
    *player = gliding(w, site.wind);
    let climb = if w.phase == Phase::Air { w.climb } else { 0.0 };
    *lock(&NOW) = [w.phase as u8 as f32, above.max(0.0), climb, w.flown, w.gained(), (w.x - site.target[0]).hypot(w.z - site.target[1]), home(w), fl.tandem as u8 as f32, w.up, w.brakes[0], w.brakes[1]];
}

/// Tells the page when the player walks up to the launch or the landing field, and leaves it.
fn watch(player: Res<Player>, sky: Option<Res<Sky>>, flight: Option<ResMut<Flight>>) {
    let (Some(sky), Some(mut flight)) = (sky, flight) else { return };
    let near = |p: P, r: f32| (p[0] - player.pos.x).hypot(p[1] - player.pos.z) < r;
    let slack = if flight.told > 0 { 1.25 } else { 1.0 };
    let at = match player.vehicle {
        Vehicle::OnFoot if near(sky.site.launch, CLIP_IN * slack) => 1,
        Vehicle::OnFoot if near(sky.site.target, FIELD * slack) => 2,
        _ => 0,
    };
    if at == flight.told {
        return;
    }
    match flight.told {
        1 => event(kind::LEFT_LAUNCH, 0.0, 0.0),
        2 => event(kind::LEFT_LANDING, 0.0, 0.0),
        _ => {}
    }
    match at {
        1 => event(kind::AT_LAUNCH, 0.0, 0.0),
        2 => event(kind::AT_LANDING, 0.0, 0.0),
        _ => {}
    }
    flight.told = at;
}

// ---- The wing's cloth ------------------------------------------------------------------------------------------

const SAIL_SHADER: Handle<bevy::shader::Shader> = uuid_handle!("b1f6a3c2-5d0e-4e77-9b1c-6a40c2d7e915");

/// What bends a wing (paraglide.wesl): the brakes left and right, how far it is up, its middle's height.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub(crate) struct Sail {
    #[uniform(100)]
    pull: Vec4,
}

impl MaterialExtension for Sail {
    fn vertex_shader() -> ShaderRef {
        SAIL_SHADER.into()
    }

    fn enable_prepass() -> bool {
        false
    }
}

pub(crate) type SailMaterial = ExtendedMaterial<StandardMaterial, Sail>;

/// The risers hang from here, over the pilot's feet; the wing and pilot swing about it.
const CLIP: Vec3 = Vec3::new(0.0, 1.22, 0.0);
/// The wing's middle over the risers' feet, the radius it is arched on, half its angle, and its widest chord: a
/// 25 m² beginner's wing.
const HIGH: f32 = 6.9;
const ARCH: f32 = 4.9;
const HALF: f32 = 1.15;
const CHORD: f32 = 2.75;

type Rgb = [f32; 3];

/// A wing's colours, all invented: the body, the nose and tips, and the line between. Two or three to a wing, as
/// real makers keep it.
struct Scheme(Rgb, Rgb, Rgb);
const WHITE: Rgb = [0.93, 0.93, 0.90];
const INK: Rgb = [0.10, 0.11, 0.14];
const SCHEMES: [Scheme; 6] = [
    Scheme([0.93, 0.33, 0.08], [0.05, 0.46, 0.54], WHITE),
    Scheme([0.90, 0.68, 0.10], WHITE, INK),
    Scheme([0.10, 0.27, 0.62], WHITE, [0.36, 0.62, 0.84]),
    Scheme([0.74, 0.10, 0.11], INK, WHITE),
    Scheme([0.16, 0.45, 0.28], WHITE, INK),
    Scheme(WHITE, [0.88, 0.36, 0.09], INK),
];

impl Scheme {
    /// The cloth `x` of the way along the chord and `s` across the span: a clean stripe behind the nose, the tips in
    /// the nose's colour. Its edges lie on the rows of `TOP` and the rest.
    fn at(&self, s: f32, x: f32) -> Rgb {
        let s = s.abs();
        if x < 0.17 || s > 0.88 {
            self.1
        } else if x < 0.225 || x > 0.94 {
            self.2
        } else {
            self.0
        }
    }
}

/// A mesh being sewn: every face with its own corners, so colours meet on clean seams.
#[derive(Default)]
struct Sew {
    pos: Vec<[f32; 3]>,
    nrm: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
}

impl Sew {
    /// `share`, in the colour's alpha, is how much of the wing's movement this point follows (paraglide.wesl).
    fn vert(&mut self, p: Vec3, n: Vec3, uv: [f32; 2], c: Rgb, share: f32) -> u32 {
        let c = lin(c[0], c[1], c[2]);
        self.pos.push(p.to_array());
        self.nrm.push(n.to_array());
        self.uv.push(uv);
        self.col.push([c[0], c[1], c[2], share]);
        self.pos.len() as u32 - 1
    }

    /// Two triangles facing along `out`.
    fn face(&mut self, q: [u32; 4], out: Vec3) {
        let p = |k: usize| Vec3::from(self.pos[q[k] as usize]);
        let flip = (p(1) - p(0)).cross(p(2) - p(0)).dot(out) < 0.0;
        self.idx.extend(if flip { [q[0], q[2], q[1], q[0], q[3], q[2]] } else { [q[0], q[1], q[2], q[0], q[2], q[3]] });
    }

    /// An ellipsoid of half-axes `r` round `at`, turned by `turn`.
    fn ball(&mut self, at: Vec3, r: Vec3, turn: Quat, c: Rgb) {
        const N: u32 = 10;
        const M: u32 = 7;
        let first = self.pos.len() as u32;
        for j in 0..=M {
            for i in 0..=N {
                let (a, b) = (i as f32 / N as f32 * TAU, j as f32 / M as f32 * PI);
                let d = Vec3::new(b.sin() * a.cos(), b.cos(), b.sin() * a.sin());
                self.vert(at + turn * (d * r), (turn * (d / r)).normalize(), [0.0; 2], c, 1.0);
            }
        }
        for j in 0..M {
            for i in 0..N {
                let k = first + j * (N + 1) + i;
                self.idx.extend_from_slice(&[k, k + 1, k + N + 1, k + 1, k + N + 2, k + N + 1]);
            }
        }
    }

    /// A round, smooth limb through `path`'s points, each with its radius.
    fn limb(&mut self, path: &[(Vec3, f32)], c: Rgb) {
        const N: u32 = 14;
        let first = self.pos.len() as u32;
        for (i, &(p, r)) in path.iter().enumerate() {
            let (a, b) = (path[i.saturating_sub(1)], path[(i + 1).min(path.len() - 1)]);
            let along = (b.0 - a.0).normalize();
            let slope = (b.1 - a.1) / b.0.distance(a.0);
            let u = along.any_orthonormal_vector();
            let v = along.cross(u);
            for k in 0..=N {
                let (sin, cos) = (k as f32 / N as f32 * TAU).sin_cos();
                let out = u * cos + v * sin;
                self.vert(p + out * r, (out - along * slope).normalize(), [0.0; 2], c, 1.0);
            }
        }
        for i in 0..path.len() as u32 - 1 {
            for k in 0..N {
                let q = first + i * (N + 1) + k;
                let out = Vec3::from(self.nrm[q as usize]);
                self.face([q, q + 1, q + N + 2, q + N + 1], out);
            }
        }
    }

    /// A strap from `a` to `b`, `w` wide and `t` thick (half-widths).
    fn strap(&mut self, a: Vec3, b: Vec3, w: f32, t: f32, c: Rgb) {
        let along = (b - a).normalize();
        let u = along.cross(Vec3::Z).try_normalize().unwrap_or(Vec3::X);
        let v = along.cross(u);
        for (n, side) in [(u * w, v * t), (-u * w, v * t), (v * t, u * w), (-v * t, u * w)] {
            let q = [a + n - side, a + n + side, b + n + side, b + n - side].map(|p| self.vert(p, n.normalize(), [0.0; 2], c, 1.0));
            self.face(q, n);
        }
    }

    fn mesh(self, topology: PrimitiveTopology) -> Mesh {
        Mesh::new(topology, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nrm)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
            .with_inserted_indices(Indices::U32(self.idx))
    }
}

/// A point of the wing's surface: `s` across (-1..1), `x` along the chord, on the top or the underside, `puff` more
/// or less blown up between the ribs. The risers' feet are the origin, the nose toward -z.
fn cloth(s: f32, x: f32, top: bool, puff: f32) -> Vec3 {
    // Widest in the middle, the tips rounded and swept back.
    let c = CHORD * (1.0 - (s * 0.93) * (s * 0.93)).max(0.05).sqrt();
    let nose = -1.15 + (CHORD - c) * 0.6;
    let a = s * HALF;
    // A ram-air section: a full round nose, thickest a quarter back, nearly flat below.
    let t = 0.9 * (0.2969 * x.sqrt() - 0.126 * x - 0.3516 * x * x + 0.2843 * x.powi(3) - 0.1015 * x.powi(4));
    let r = ARCH + c * if top { t * 1.25 * puff } else { -t * 0.42 * puff };
    Vec3::new(r * a.sin(), HIGH - ARCH + r * a.cos(), nose + c * x)
}

/// Where the chord's rows of a wing lie: the player's and other players', and a distant one's. The underside's
/// first row is the cells' open mouths.
const TOP: [f32; 13] = [0.0, 0.012, 0.04, 0.09, 0.17, 0.225, 0.3, 0.42, 0.56, 0.72, 0.86, 0.94, 1.0];
const UNDER: [f32; 9] = [0.0, 0.045, 0.1, 0.17, 0.225, 0.42, 0.7, 0.94, 1.0];
const FAR_TOP: [f32; 7] = [0.0, 0.05, 0.17, 0.225, 0.6, 0.94, 1.0];
const FAR_UNDER: [f32; 6] = [0.0, 0.045, 0.17, 0.225, 0.94, 1.0];

/// A wing of `cells` cells, `sub` strips to each, in `scheme`.
fn canopy(scheme: &Scheme, cells: usize, sub: usize, top: &[f32], under: &[f32]) -> Sew {
    let mut m = Sew::default();
    let n = cells * sub;
    let centre = Vec3::new(0.0, HIGH - ARCH, 0.0);
    for (rows, up) in [(top, true), (under, false)] {
        for k in 0..n {
            let mid = (k as f32 + 0.5) / n as f32 * 2.0 - 1.0;
            for r in rows.windows(2) {
                let mouth = !up && r[1] <= 0.05;
                let paint = if mouth { [0.05, 0.05, 0.07] } else { scheme.at(mid, (r[0] + r[1]) / 2.0) };
                let q = [(k, r[0]), (k + 1, r[0]), (k + 1, r[1]), (k, r[1])].map(|(j, x)| {
                    let s = j as f32 / n as f32 * 2.0 - 1.0;
                    let u = (j % sub) as f32 / sub as f32; // across the cell, 0 at its rib
                    let puff = 0.86 + 0.8 * u * (1.0 - u);
                    let p = cloth(s, x, up, puff);
                    let e = 0.01;
                    let along = cloth(s, (x + e).min(1.0), up, puff) - cloth(s, (x - e).max(0.0), up, puff);
                    let span = Vec3::new((s * HALF).cos(), -(s * HALF).sin(), 0.0);
                    let flat = along.cross(span).normalize_or(Vec3::Y);
                    // Light comes through the cloth, so the underside is lit as the top is, a little dimmer.
                    let flat = if flat.dot(p - centre) < 0.0 { -flat } else { flat };
                    // Rounded between the ribs: each side of a cell tilts its own way, and the seams are darker.
                    let tilt = if u > 0.0 { u - 0.5 } else if j == k { -0.5 } else { 0.5 };
                    let shade = if u > 0.0 { 1.0 } else { 0.82 } * if up || mouth { 1.0 } else { 0.88 };
                    m.vert(p, (flat + span * tilt * 0.55).normalize(), [x, s], paint.map(|c| c * shade), 1.0)
                });
                let out = (Vec3::from(m.pos[q[0] as usize]) - centre) * if up { 1.0 } else { -1.0 };
                m.face(q, Vec3::new(out.x, out.y, if up { -0.5 } else { 0.0 } * out.y.abs()));
            }
        }
    }
    m
}

/// The lines from the two risers up to the wing, each main line splitting in three on its way, and the brakes' fans
/// to the trailing edge.
fn lines() -> Sew {
    const SPLIT: f32 = 0.64;
    let mut m = Sew::default();
    let mut fan = |from: Vec3, s0: f32, step: f32, x: f32, c: Rgb| {
        let mid = from.lerp(cloth(s0 + step, x, false, 0.86), SPLIT);
        let mut line = |a: Vec3, b: Vec3, wa: f32, wb: f32, s: f32| {
            let ends = [m.vert(a, Vec3::Y, [x, s], c, wa), m.vert(b, Vec3::Y, [x, s], c, wb)];
            m.idx.extend(ends);
        };
        line(from, mid, 0.0, SPLIT, s0 + step);
        for j in 0..3 {
            let s = s0 + step * j as f32;
            line(mid, cloth(s, x, false, 0.86), SPLIT, 1.0, s);
        }
    };
    for side in [-1.0f32, 1.0] {
        let riser = Vec3::new(0.22 * side, 0.45, 0.0);
        for (x, c) in [(0.08, [0.55, 0.16, 0.13]), (0.32, [0.5, 0.48, 0.44]), (0.62, [0.22, 0.3, 0.46])] {
            for k in 0..4 {
                fan(riser, side * (0.06 + 0.23 * k as f32), side * 0.08, x, c);
            }
        }
        for k in 0..3 {
            fan(Vec3::new(0.24 * side, 0.4, 0.08), side * (0.3 + 0.24 * k as f32), side * 0.07, 1.0, [0.7, 0.45, 0.15]);
        }
    }
    m
}

/// The risers: webbing from the harness to the lines, with their links.
fn risers() -> Sew {
    let mut m = Sew::default();
    for side in [-1.0f32, 1.0] {
        let foot = Vec3::new(0.2 * side, 0.0, -0.02);
        m.ball(foot, Vec3::new(0.02, 0.05, 0.03), Quat::IDENTITY, [0.6, 0.6, 0.62]);
        for (z, c) in [(-0.07, [0.62, 0.09, 0.08]), (0.0, [0.06, 0.06, 0.07]), (0.07, [0.06, 0.06, 0.07])] {
            let top = Vec3::new(0.22 * side, 0.45, z);
            m.strap(foot, top, 0.0095, 0.0025, c);
            m.ball(top, Vec3::new(0.0055, 0.014, 0.0055), Quat::IDENTITY, [0.6, 0.6, 0.6]);
        }
    }
    m
}

/// The harness about a pilot whose hips are 0.9 m up: the seat and back with its airbag, shoulder, leg and chest
/// straps.
fn harness() -> Sew {
    let mut m = Sew::default();
    let (black, trim, web) = ([0.07, 0.075, 0.09], [0.05, 0.36, 0.42], [0.14, 0.14, 0.16]);
    let hips = Vec3::new(0.0, 0.9, 0.0);
    m.ball(hips + Vec3::new(0.0, 0.2, 0.25), Vec3::new(0.24, 0.42, 0.17), Quat::from_rotation_x(0.3), black);
    m.ball(hips + Vec3::new(0.0, -0.16, 0.02), Vec3::new(0.25, 0.13, 0.33), Quat::from_rotation_x(0.12), black);
    m.ball(hips + Vec3::new(0.0, 0.18, 0.31), Vec3::new(0.18, 0.3, 0.14), Quat::from_rotation_x(0.3), trim);
    for x in [-1.0f32, 1.0] {
        m.strap(hips + Vec3::new(0.17 * x, 0.55, 0.13), hips + Vec3::new(0.19 * x, 0.3, -0.13), 0.022, 0.005, web);
        m.strap(hips + Vec3::new(0.2 * x, 0.32, -0.04), hips + Vec3::new(0.2 * x, -0.12, 0.0), 0.025, 0.006, web);
    }
    m.strap(hips + Vec3::new(-0.19, 0.32, -0.14), hips + Vec3::new(0.19, 0.32, -0.14), 0.018, 0.004, web);
    m
}

// ---- What the pilot sees of themselves -------------------------------------------------------------------------

/// The player's own gloves, sleeves, legs and boots for the first-person view, made for it: the figure seen from
/// outside is hidden then, so however people are built, nothing here depends on it.
struct Own {
    root: Entity,
    hands: [Entity; 2],
    /// The brakes' handles and the cords up to the risers.
    cords: [Entity; 2],
    legs: Entity,
}

/// Where the legs hang from, from `CLIP`.
const HIP: Vec3 = Vec3::new(0.0, -0.36, 0.0);

/// A gloved fist at the origin round a brake handle, the back of the hand toward us (+z), the sleeve going down -y.
/// `s`: -1 left, 1 right.
fn fist(s: f32) -> Sew {
    let mut m = Sew::default();
    let (glove, pad, trim, sleeve) = ([0.10, 0.105, 0.12], [0.17, 0.175, 0.19], [0.05, 0.36, 0.42], [0.16, 0.22, 0.18]);
    m.ball(Vec3::new(0.0, -0.012, 0.008), Vec3::new(0.044, 0.05, 0.023), Quat::IDENTITY, glove);
    for k in 0..4 {
        let x = (k as f32 - 1.5) * 0.0205;
        let top = 0.034 - 0.004 * (k as f32 - 1.5).abs();
        m.limb(&[(Vec3::new(x, top - 0.02, 0.02), 0.004), (Vec3::new(x, top, 0.012), 0.0112), (Vec3::new(x, top + 0.004, -0.012), 0.0108), (Vec3::new(x, top - 0.014, -0.034), 0.0104), (Vec3::new(x, top - 0.036, -0.032), 0.009), (Vec3::new(x, top - 0.044, -0.026), 0.0)], glove);
        m.ball(Vec3::new(x, top + 0.002, 0.014), Vec3::new(0.0085, 0.009, 0.0125), Quat::IDENTITY, pad);
    }
    // The thumb, on the inside, closed over the fingers.
    m.limb(&[(Vec3::new(-0.026 * s, -0.045, 0.004), 0.013), (Vec3::new(-0.048 * s, -0.018, -0.006), 0.0135), (Vec3::new(-0.046 * s, 0.006, -0.026), 0.0115), (Vec3::new(-0.03 * s, 0.014, -0.044), 0.0095), (Vec3::new(-0.022 * s, 0.016, -0.048), 0.0)], glove);
    m.limb(&[(Vec3::new(0.0, -0.035, 0.004), 0.03), (Vec3::new(0.0, -0.062, 0.004), 0.029), (Vec3::new(0.0, -0.1, 0.004), 0.035)], glove);
    m.limb(&[(Vec3::new(0.0, -0.066, 0.004), 0.0315), (Vec3::new(0.0, -0.08, 0.004), 0.0335)], trim);
    // The sleeve, its cuff over the glove, creased toward the elbow.
    m.limb(
        &[(0.09, 0.034), (0.088, 0.04), (0.105, 0.041), (0.112, 0.039), (0.15, 0.045), (0.175, 0.043), (0.215, 0.051), (0.24, 0.048), (0.29, 0.056), (0.36, 0.058)].map(|(y, r)| (Vec3::new(0.0, -y, 0.004), r)),
        sleeve,
    );
    m
}

/// A brake's handle, held at the origin, and its cord to one metre up +y.
fn brake() -> Sew {
    let mut m = Sew::default();
    for x in [-0.046, 0.046] {
        m.strap(Vec3::new(x, 0.0, -0.014), Vec3::new(0.0, 0.3, 0.0), 0.008, 0.002, [0.62, 0.09, 0.08]);
    }
    m.limb(&[(Vec3::Y * 0.29, 0.0013), (Vec3::Y, 0.0013)], [0.72, 0.5, 0.2]);
    m
}

/// Legs stretched out ahead (-z) from the hips at the origin, boots up.
fn legs() -> Sew {
    let mut m = Sew::default();
    let (cloth, boot, sole, sock) = ([0.10, 0.13, 0.22], [0.30, 0.22, 0.15], [0.05, 0.05, 0.05], [0.55, 0.53, 0.48]);
    for s in [-1.0f32, 1.0] {
        let at = |x: f32, y: f32, z: f32| Vec3::new(x * s, y, z);
        m.limb(&[(at(0.1, 0.0, 0.0), 0.095), (at(0.13, 0.03, -0.3), 0.08), (at(0.145, 0.04, -0.46), 0.068), (at(0.14, 0.03, -0.6), 0.062), (at(0.13, 0.01, -0.8), 0.057), (at(0.127, 0.005, -0.92), 0.052), (at(0.127, 0.005, -0.93), 0.04)], cloth);
        m.limb(&[(at(0.127, 0.005, -0.9), 0.042), (at(0.127, 0.005, -0.955), 0.042)], sock);
        m.limb(&[(at(0.127, 0.005, -0.94), 0.04), (at(0.127, 0.005, -0.945), 0.05), (at(0.127, 0.005, -1.0), 0.047), (at(0.127, 0.0, -1.05), 0.045), (at(0.127, -0.01, -1.09), 0.0)], boot);
        let tip = Quat::from_rotation_z(-0.12 * s) * Quat::from_rotation_x(1.2);
        m.ball(at(0.133, 0.07, -1.075), Vec3::new(0.046, 0.04, 0.135), tip, boot);
        m.ball(at(0.133, 0.07, -1.1), Vec3::new(0.05, 0.026, 0.146), tip, sole);
    }
    m
}

impl Own {
    fn new(commands: &mut Commands, meshes: &mut Assets<Mesh>, gear: &Handle<StandardMaterial>, rig: Entity) -> Self {
        let root = commands.spawn((Transform::from_translation(CLIP), Visibility::Hidden, ChildOf(rig))).id();
        let mut part = |m: Sew| commands.spawn((Mesh3d(meshes.add(m.mesh(PrimitiveTopology::TriangleList))), MeshMaterial3d(gear.clone()), Transform::default(), NotShadowCaster, ChildOf(root))).id();
        Own { root, hands: [-1.0, 1.0].map(|s| part(fist(s))), cords: [0, 1].map(|_| part(brake())), legs: part(legs()) }
    }

    /// Hands on the brakes, `riding` along with a pilot on the risers instead; `seat` 0 on our feet, 1 sat back.
    fn pose(&self, l: &Look, seat: f32, riding: bool, parts: &mut Query<&mut Transform>) {
        let mut put = |e: Entity, t: Transform| {
            if let Ok(mut tr) = parts.get_mut(e) {
                *tr = t;
            }
        };
        for (i, s) in [-1.0f32, 1.0].into_iter().enumerate() {
            let b = l.brakes[i];
            let hand = if riding { Vec3::new(0.215 * s, 0.17, -0.02) } else { Vec3::new(mix(0.315, 0.3, b) * s, mix(0.23, 0.04, b), mix(-0.1, -0.2, b)) };
            let elbow = Vec3::new(0.43 * s, hand.y - 0.27, hand.z + 0.2);
            put(self.hands[i], Transform::from_translation(hand).with_rotation(Quat::from_rotation_arc(Vec3::NEG_Y, (elbow - hand).normalize())));
            let up = Vec3::new(0.24 * s, 0.4, 0.08) - hand; // to the brake lines' foot (`lines`)
            put(self.cords[i], Transform::from_translation(hand).with_rotation(Quat::from_rotation_arc(Vec3::Y, up.normalize())).with_scale(Vec3::new(1.0, up.length(), 1.0)));
        }
        // Hanging straight down until we sit back; in a turn they swing out a little.
        put(self.legs, Transform::from_translation(HIP).with_rotation(Quat::from_rotation_z(l.bank * 0.12) * Quat::from_rotation_x((seat - 1.0) * FRAC_PI_2 - l.pitch * 0.3)));
    }
}

// ---- A glider with its pilot -----------------------------------------------------------------------------------

/// The meshes and materials every glider shares.
#[derive(Resource)]
pub(crate) struct Kit {
    wings: Vec<Handle<Mesh>>,
    lines: Handle<Mesh>,
    risers: Handle<Mesh>,
    harness: Handle<Mesh>,
    gear: Handle<StandardMaterial>,
}

/// A glider, the player's or another's.
pub(crate) struct Rig {
    pub root: Entity,
    pilot: Body,
    harness: Entity,
    /// Turns about `CLIP`: laid out behind, overhead when flying.
    sail: Entity,
    canopy: Entity,
    cloths: [Handle<SailMaterial>; 2],
    gait: Gait,
    /// 0 standing, 1 sat back in the harness; and (other players') how far up the wing is.
    seat: f32,
    up: f32,
}

/// How a glider is right now.
struct Look {
    at: Vec3,
    heading: f32,
    bank: f32,
    pitch: f32,
    up: f32,
    brakes: [f32; 2],
    /// Sat back in the harness, or on their feet.
    flying: bool,
    pace: f32,
    /// The ground's height where a wing on the ground lies, behind.
    behind: f32,
    /// A passenger: holding the risers, the pilot behind has the brakes.
    riding: bool,
}

impl Kit {
    fn new(meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>) -> Self {
        let tri = PrimitiveTopology::TriangleList;
        Kit {
            wings: SCHEMES.iter().map(|s| meshes.add(canopy(s, 34, 3, &TOP, &UNDER).mesh(tri))).collect(),
            lines: meshes.add(lines().mesh(PrimitiveTopology::LineList)),
            risers: meshes.add(risers().mesh(tri)),
            harness: meshes.add(harness().mesh(tri)),
            gear: materials.add(StandardMaterial { perceptual_roughness: 0.6, ..default() }),
        }
    }

    fn rig(&self, commands: &mut Commands, sails: &mut Assets<SailMaterial>, figure: &Figure, cast: &Cast, scheme: usize) -> Rig {
        let root = commands.spawn((Transform::default(), Visibility::Hidden)).id();
        let pilot = Body::spawn(commands, figure, cast);
        commands.entity(pilot.root).insert((ChildOf(root), Visibility::Inherited));
        let harness = commands.spawn((Mesh3d(self.harness.clone()), MeshMaterial3d(self.gear.clone()), Transform::default(), ChildOf(root))).id();
        let sail = commands.spawn((Transform::from_translation(CLIP), Visibility::Inherited, ChildOf(root))).id();
        let extension = Sail { pull: Vec4::new(0.0, 0.0, 1.0, HIGH) };
        let cloth = sails.add(SailMaterial { base: StandardMaterial { perceptual_roughness: 0.62, reflectance: 0.35, diffuse_transmission: 0.45, ..default() }, extension: extension.clone() });
        let cord = sails.add(SailMaterial { base: StandardMaterial { unlit: true, ..default() }, extension });
        let canopy = commands.spawn((Mesh3d(self.wings[scheme % self.wings.len()].clone()), MeshMaterial3d(cloth.clone()), Transform::default(), ChildOf(sail))).id();
        commands.spawn((Mesh3d(self.lines.clone()), MeshMaterial3d(cord.clone()), Transform::default(), NotShadowCaster, ChildOf(sail)));
        commands.spawn((Mesh3d(self.risers.clone()), MeshMaterial3d(self.gear.clone()), Transform::default(), NotShadowCaster, ChildOf(sail)));
        Rig { root, pilot, harness, sail, canopy, cloths: [cloth, cord], gait: figure.gait(), seat: 0.0, up: 0.0 }
    }

    /// A glider for another player (avatars.rs), in a helmeted look.
    pub fn remote(&self, commands: &mut Commands, sails: &mut Assets<SailMaterial>, id: usize, figure: &Figure, cast: &Cast) -> Rig {
        self.rig(commands, sails, figure, cast, 1 + id % (SCHEMES.len() - 1))
    }
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn ease(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

/// The pilot in flight: sat back in the harness, legs out in front, their weight to the inside of the turn, hands on
/// the brakes: up at the risers, down by the hips when pulled.
fn sat(brakes: [f32; 2], bank: f32) -> Seat {
    let hand = |s: f32, b: f32| CLIP + Vec3::new(mix(0.24, 0.3, b) * s, mix(0.4, -0.05, b), mix(0.05, -0.18, b));
    Seat { hips: Vec3::new(-0.08 * bank, 0.9, 0.0), feet: [-1.0, 1.0].map(|s| Vec3::new(0.12 * s, 0.46, -0.68)), hands: Some([hand(-1.0, brakes[0]), hand(1.0, brakes[1])]), bow: Some(-0.2), knees_out: 0.02, up: true }
}

impl Rig {
    fn pose(&mut self, l: &Look, dt: f32, parts: &mut Query<&mut Transform>, sails: &mut Assets<SailMaterial>) {
        self.seat = (self.seat + if l.flying { dt / 1.6 } else { -dt / 0.5 }).clamp(0.0, 1.0);
        let k = ease(self.seat);
        let turn = Quat::from_rotation_y(l.heading) * Quat::from_rotation_z(l.bank) * Quat::from_rotation_x(l.pitch);
        // Lying down it points at the ground behind.
        let down = FRAC_PI_2 - (l.behind + 0.25 - (l.at.y + CLIP.y)).atan2(HIGH - 0.4);
        for (e, t) in [
            (self.root, Transform::from_translation(l.at + CLIP - turn * CLIP).with_rotation(turn)),
            (self.harness, {
                let lean = Quat::from_rotation_x(mix(-0.25, 0.1, k));
                Transform::from_translation(Vec3::Y * 0.9 - lean * Vec3::Y * 0.9).with_rotation(lean)
            }),
            (self.sail, Transform::from_translation(CLIP).with_rotation(Quat::from_rotation_x(down * (1.0 - ease(l.up))))),
        ] {
            if let Ok(mut tr) = parts.get_mut(e) {
                *tr = t;
            }
        }
        // Hands up on the risers while the wing comes up, leaning into its pull; then on the brakes.
        let mut pose = self.gait.pose(l.pace, 0, dt);
        pose.bow += if l.flying { 0.0 } else { 1.2 * l.up * (1.0 - l.up) };
        let mut rig = self.pilot.rig(&pose);
        let seat = self.pilot.seated(&sat(if l.riding { [0.5; 2] } else { l.brakes }, l.bank));
        rig.blend_arms(&seat, if l.up > 0.02 || l.flying { 1.0 } else { 0.25 });
        rig.blend(&seat, k);
        self.pilot.place(&rig, parts);
        for h in &self.cloths {
            if let Some(mut m) = sails.get_mut(h) {
                m.extension.pull = Vec4::new(l.brakes[0], l.brakes[1], l.up, HIGH);
            }
        }
    }

    /// Another player's glider from their snapshots: banked as their turn needs, `above` the ground, which lies
    /// at `behind` where their wing would.
    #[allow(clippy::too_many_arguments)]
    pub fn remote_pose(&mut self, s: &Seen, above: f32, behind: f32, dt: f32, parts: &mut Query<&mut Transform>, sails: &mut Assets<SailMaterial>) {
        let flying = above > 0.7;
        self.up = (self.up + if flying || s.speed > 0.6 { dt / 2.2 } else { -dt / 1.7 }).clamp(0.0, 1.0);
        let bank = if flying { (s.speed.max(7.0) * s.turn / 9.81).atan().clamp(-0.8, 0.8) } else { 0.0 };
        let brakes = [1.0, -1.0].map(|k| (k * bank / BANK).clamp(0.0, 1.0) * 0.45);
        self.pose(&Look { at: Vec3::new(s.x, s.y, s.z), heading: s.heading, bank, pitch: 0.0, up: self.up, brakes, flying, pace: s.speed, behind, riding: false }, dt, parts, sails);
    }
}

// ---- Drawing the player's --------------------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn draw(
    mut commands: Commands,
    time: Res<Time>,
    player: Res<Player>,
    sky: Option<Res<Sky>>,
    ground: Option<Res<Ground>>,
    hills: Option<Res<Skyline>>,
    obstacles: Option<Res<Obstacles>>,
    air: Res<crate::weather::Air>,
    flight: Option<ResMut<Flight>>,
    mut sails: ResMut<Assets<SailMaterial>>,
    mut parts: Query<&mut Transform>,
    mut seen: Query<&mut Visibility>,
) {
    let (Some(sky), Some(ground), Some(mut flight)) = (sky, ground, flight) else { return };
    let fl = &mut *flight;
    let on = player.vehicle == Vehicle::Paraglider;
    let floor = |x: f32, z: f32| floor_at(&ground, hills.as_deref(), obstacles.as_deref(), sky.level, x, z);
    let mut set = |e: Entity, to: Visibility| {
        if let Ok(mut v) = seen.get_mut(e) {
            v.set_if_neq(to);
        }
    };
    let shown = |on: bool| if on { Visibility::Inherited } else { Visibility::Hidden };
    let (w, dt) = (&mut fl.wing, time.delta_secs());
    if !on && fl.resting {
        // Out of the harness: the wing sinks and lies there until we walk off.
        w.up = (w.up - dt / 1.7).max(0.0);
        (w.bank, w.pitch, w.pace, w.brakes) = (0.0, 0.0, 0.0, [0.0; 2]);
        fl.resting = player.pos.distance(Vec3::new(w.x, w.y, w.z)) < 90.0;
    }
    let first = on && fl.first_person;
    set(fl.rig.root, shown(on || fl.resting));
    // From the inside, the view's own hands and legs instead of the figure.
    set(fl.rig.pilot.root, shown(on && !first));
    set(fl.own.root, shown(first));
    for cord in fl.own.cords {
        set(cord, shown(!fl.tandem && w.up > 0.9));
    }
    set(fl.rig.harness, shown(on && !first));
    set(fl.guide_body.root, shown(on && fl.tandem && !first));
    if !on && !fl.resting {
        set(fl.shadow, shown(false));
        return;
    }
    let f = w.forward();
    let above = w.y - floor(w.x, w.z);
    let flying = w.phase == Phase::Air;
    let look = Look {
        at: Vec3::new(w.x, w.y, w.z),
        heading: w.heading,
        bank: w.bank,
        pitch: w.pitch,
        up: w.up,
        brakes: w.brakes,
        flying: flying && w.flown > 0.8 && !(above < 7.0 && w.flown > 12.0), // legs down to land
        pace: if flying { 5.0 * (1.0 - w.flown / 1.2).max(0.0) } else { w.pace }, // still running, on air, at first
        behind: floor(w.x - f[0] * 6.5, w.z - f[1] * 6.5),
        riding: fl.tandem,
    };
    fl.rig.pose(&look, dt, &mut parts, &mut sails);
    if first {
        fl.own.pose(&look, ease(fl.rig.seat), fl.tandem, &mut parts);
    }
    if on && fl.tandem {
        // The pilot close behind, a little higher, knees either side of the passenger, reaching over their shoulders.
        let k = ease(fl.rig.seat);
        let at = Vec3::new(0.0, 0.16 * k, 0.46);
        let seat = sat(w.brakes, w.bank);
        let seat = Seat { feet: seat.feet.map(|p| p * Vec3::new(2.4, 1.0, 0.75)), hands: seat.hands.map(|h| h.map(|p| p - at)), knees_out: 0.1, ..seat };
        let mut stride = fl.rig.gait;
        let mut rig = fl.guide_body.rig(&stride.pose(look.pace, 0, 0.0));
        let seat = fl.guide_body.seated(&seat);
        rig.blend_arms(&seat, 1.0);
        rig.blend(&seat, k);
        fl.guide_body.place(&rig, &mut parts);
        if let Ok(mut t) = parts.get_mut(fl.guide_body.root) {
            t.translation = at;
        }
    }
    if flying != fl.casting {
        fl.casting = flying;
        if flying {
            commands.entity(fl.rig.canopy).remove::<NotShadowCaster>();
        } else {
            commands.entity(fl.rig.canopy).insert(NotShadowCaster); // laid out, its shadow would be a standing wing's
        }
    }
    // Beyond the shadow map the wing's shadow is a soft dark shape sliding over fields and roofs.
    let sun = air.light.key;
    let mut cast = false;
    if on && flying && sun.y > 0.05 && air.light.key_light.max_element() > 0.5 {
        let mut p = look.at + Vec3::Y * HIGH;
        let mut gone = 0.0;
        for _ in 0..40 {
            let h = p.y - floor(p.x, p.z);
            if h < 0.5 || gone > 3_500.0 {
                break;
            }
            let step = (h * 0.8).max(0.5);
            p -= sun * step;
            gone += step;
        }
        if (110.0..3_500.0).contains(&gone) {
            cast = true;
            let d = 6.0;
            let n = Vec3::new(floor(p.x - d, p.z) - floor(p.x + d, p.z), 2.0 * d, floor(p.x, p.z - d) - floor(p.x, p.z + d)).normalize();
            if let Ok(mut t) = parts.get_mut(fl.shadow) {
                *t = Transform::from_xyz(p.x, floor(p.x, p.z) + 1.6, p.z).with_rotation(Quat::from_rotation_arc(Vec3::Y, n) * Quat::from_rotation_y(w.heading)).with_scale(Vec3::splat(1.0 + gone / 500.0));
            }
        }
    }
    set(fl.shadow, shown(cast));
}

/// The views from the air: behind and a little over the pilot with the whole wing in sight, leaning with its swing;
/// or the pilot's own, risers and hands in front.
fn view(player: Res<Player>, flight: Option<ResMut<Flight>>, ground: Option<Res<Ground>>, hills: Option<Res<Skyline>>, time: Res<Time>, chase: Res<crate::camera::Chase>, mut camera: Query<&mut Transform, With<FollowCamera>>) {
    let (Some(mut flight), Some(ground)) = (flight, ground) else { return };
    if player.vehicle != Vehicle::Paraglider {
        return;
    }
    let fl = &mut *flight;
    let w = &fl.wing;
    let off = w.heading - fl.gaze;
    fl.gaze += off.sin().atan2(off.cos()) * (1.0 - (-time.delta_secs() * 2.2).exp());
    let at = Vec3::new(w.x, w.y, w.z);
    let [round, tilt] = chase.0.looked();
    let floor = |p: Vec3| vehicles::floor(&ground.0, hills.as_deref(), p.x, p.z);
    for mut t in &mut camera {
        if fl.first_person {
            let turn = Quat::from_rotation_y(w.heading) * Quat::from_rotation_z(w.bank * 0.7) * Quat::from_rotation_x(w.pitch * 0.6);
            t.translation = at + CLIP + turn * Vec3::new(0.0, 0.36, 0.5);
            t.rotation = turn * Quat::from_rotation_y(w.bank * 0.25 + round) * Quat::from_rotation_x(-0.02 - tilt); // looking into the turn
            continue;
        }
        let ahead = Vec3::new(-fl.gaze.sin(), 0.0, -fl.gaze.cos());
        let right = Vec3::new(-ahead.z, 0.0, ahead.x);
        // On the launch, higher and further back: the wing laid out in front of us, the lake beyond.
        let k = if w.phase == Phase::Air { ease((w.flown / 4.0).min(1.0)) } else { 0.0 };
        let mut eye = at - ahead * mix(15.5, 12.5, k) + Vec3::Y * mix(3.0, 3.4, k) + right * (mix(3.5, 0.0, k) + w.bank * 2.5);
        // Looking round, the camera and what it looks at go round the pilot together.
        let turn = Quat::from_rotation_y(round) * Quat::from_axis_angle(right, -tilt);
        eye = at + turn * (eye - at);
        eye.y = eye.y.max(floor(eye) + mix(2.8, 1.6, k));
        *t = Transform::from_translation(eye).looking_at(at + turn * (ahead * 6.0 + Vec3::Y * mix(2.6, 3.4, k)), Vec3::Y);
        t.rotate_local_z(w.bank * 0.3 * round.cos());
    }
}

// ---- The city's flying places ----------------------------------------------------------------------------------

/// Another glider in thermal `home`, or one of a flock's black kites: the `k`th.
#[derive(Component)]
struct Soarer {
    k: i32,
    home: usize,
    bird: bool,
}

/// Toward the sun that warms the thermals, low in the west-south-west: the same at every hour, so everyone finds them
/// in the same places.
const AFTERNOON: [f32; 3] = [-0.814, 0.342, 0.470];

/// How many other gliders fly at each quality, low to high; the flocks of black kites (none on Low), and how many to each.
const OTHERS: [usize; 3] = [5, 10, 14];
const FLOCKS: usize = 2;
const BIRDS: usize = 4;

/// A windsock and which way it blows.
#[derive(Component)]
struct Sock(Vec3);

/// Builds the launch, the landing field and everyone already in the air, once per city; and the player's glider,
/// once.
#[allow(clippy::too_many_arguments)]
fn build(
    mut commands: Commands,
    streets: Res<Streets>,
    ground: Option<Res<Ground>>,
    hills: Option<Res<Skyline>>,
    (cast, wardrobe): (Res<Cast>, Res<figure::Wardrobe>),
    old: Option<Res<Flight>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut sails: ResMut<Assets<SailMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    commands.remove_resource::<Sky>();
    let Some(ground) = ground else { return };
    let Some(site) = lock(&PLACES).clone() else { return };
    let lake: Vec<P> = streets.lake.iter().map(|p| p.to_array()).collect();
    let wet = |p: P| lake.len() >= 3 && shape::contains(&lake, p);
    let floor = |x: f32, z: f32| if wet([x, z]) { streets.level } else { vehicles::floor(&ground.0, hills.as_deref(), x, z) };
    let air = Air::new(&site, [ground.0.size_x, ground.0.size_z], AFTERNOON, 20_261_127, wet, |x, z| vehicles::floor(&ground.0, hills.as_deref(), x, z));
    let tri = PrimitiveTopology::TriangleList;

    if old.is_none() {
        let kit = Kit::new(&mut meshes, &mut materials);
        let me = figure::figure(&cast, &Dress { helmet: Some(WHITE), ..crew(wardrobe.mine.clone()) }, &mut meshes);
        let guide = figure::figure(&cast, &Dress { helmet: Some(INK), top: [0.55, 0.10, 0.10], ..crew(figure::dress(3)) }, &mut meshes);
        let rig = kit.rig(&mut commands, &mut sails, &me, &cast, 0);
        let guide_body = Body::spawn(&mut commands, &guide, &cast);
        commands.entity(guide_body.root).insert(ChildOf(rig.root));
        commands.entity(rig.canopy).insert(NotShadowCaster);
        let own = Own::new(&mut commands, &mut meshes, &kit.gear, rig.root);
        let soft = StandardMaterial { base_color: Color::srgba(0.0, 0.0, 0.02, 0.6), alpha_mode: AlphaMode::Blend, unlit: true, depth_bias: 40.0, ..crate::textures::signs(&mut images, Some(shade())) };
        let shadow = commands.spawn((Mesh3d(meshes.add(Plane3d::default().mesh().size(14.0, 7.0))), MeshMaterial3d(materials.add(soft)), Transform::default(), Visibility::Hidden, NotShadowCaster)).id();
        commands.insert_resource(Flight { wing: Wing::new(&site, floor), rig, guide: Tandem::default(), tandem: false, guide_body, own, first_person: false, fall: None, resting: false, told: 0, gaze: site.heading, shadow, casting: false });
        commands.insert_resource(kit);
    }

    // The others in the air, some in the launch's own thermal (the first), the rest
    // in those near the way to the lake.
    let matte = materials.add(StandardMaterial { perceptual_roughness: 0.75, ..default() });
    let mid = [(site.launch[0] + site.target[0]) / 2.0, (site.launch[1] + site.target[1]) / 2.0];
    let mut near: Vec<usize> = (0..air.thermals.len()).collect();
    let off = |k: &usize| (air.thermals[*k].at[0] - mid[0]).hypot((air.thermals[*k].at[1] - mid[1]) * 0.7);
    near.sort_by(|a, b| off(a).total_cmp(&off(b)));
    if !near.is_empty() {
        let far: Vec<Handle<Mesh>> = SCHEMES.iter().map(|s| meshes.add(whole(s).mesh(tri))).collect();
        for k in 0..OTHERS[2] {
            commands.spawn((Mesh3d(far[k % far.len()].clone()), MeshMaterial3d(matte.clone()), Transform::default(), NotShadowCaster, Soarer { k: k as i32, home: if k < 4 { 0 } else { near[k * k % near.len().min(9)] }, bird: false }, Terrain));
        }
        let kite = meshes.add(kite().mesh(tri));
        for k in 0..FLOCKS * BIRDS {
            commands.spawn((Mesh3d(kite.clone()), MeshMaterial3d(matte.clone()), Transform::default(), NotShadowCaster, Soarer { k: k as i32, home: 0, bird: true }, Terrain));
        }
    }

    // The two fields: the valley's own grass, the turf mats at one and the mark at the other.
    let drawn = |x: f32, z: f32| ground.0.drawn_at(x, z).max(ground.0.height_at(x, z));
    let grass = crate::textures::signs(&mut images, Some(blades()));
    // It repeats, where a sign's edge would smear.
    if let Some(mut i) = grass.base_color_texture.as_ref().and_then(|t| images.get_mut(t))
        && let ImageSampler::Descriptor(d) = &mut i.sampler
    {
        (d.address_mode_u, d.address_mode_v) = (ImageAddressMode::Repeat, ImageAddressMode::Repeat);
    }
    let turf = materials.add(StandardMaterial { perceptual_roughness: 1.0, reflectance: 0.2, alpha_mode: AlphaMode::Blend, depth_bias: 10.0, ..grass });
    commands.spawn((Mesh3d(meshes.add(mark(&drawn, Vec2::from(site.target)).mesh(tri))), MeshMaterial3d(turf.clone()), NotShadowCaster, Terrain));
    let opaque = StandardMaterial { alpha_mode: AlphaMode::Opaque, ..materials.get(&turf).cloned().unwrap_or_default() };
    let mat = materials.add(opaque);
    commands.spawn((Mesh3d(meshes.add(mats(&site, &drawn).mesh(tri))), MeshMaterial3d(mat), NotShadowCaster, Terrain));
    let mut paint = Paint::default();
    dress_launch(&mut paint, &site, &drawn);
    dress_field(&mut paint, &site, &drawn);
    if let Some(m) = paint.mesh() {
        commands.spawn((Mesh3d(meshes.add(m)), MeshMaterial3d(matte), Terrain));
    }
    let mut sock = Sew::default();
    for k in 0..5 {
        let r = |k: usize| 0.3 - 0.035 * k as f32;
        tube(&mut sock, k as f32 * 0.42, (k + 1) as f32 * 0.42, r(k), r(k + 1), if k % 2 == 0 { [0.88, 0.32, 0.06] } else { WHITE });
    }
    let sock = meshes.add(sock.mesh(tri));
    let cloth = materials.add(StandardMaterial { perceptual_roughness: 0.85, double_sided: true, cull_mode: None, ..default() });
    let blow = Vec3::new(site.wind[0], -0.5, site.wind[1]).normalize();
    for p in [ahead(&site, 6.0, 13.0), field_pole(&site)] {
        commands.spawn((Mesh3d(sock.clone()), MeshMaterial3d(cloth.clone()), Transform::from_xyz(p[0], drawn(p[0], p[1]) + 5.0, p[1]), Sock(blow), Terrain));
    }
    // Wings laid out and waiting off to the sides, with people about.
    for (scheme, p, h) in [(1, ahead(&site, -9.0, -17.0), site.heading), (2, ahead(&site, -11.0, 17.0), site.heading + 0.1), (5, [site.target[0] - 34.0, site.target[1] - 10.0], 0.7)] {
        let (sx, sz) = ground.0.slope_at(p[0], p[1]);
        let tilt = Quat::from_rotation_arc(Vec3::Y, Vec3::new(-sx, 1.0, -sz).normalize());
        commands.spawn((Mesh3d(meshes.add(spread(&SCHEMES[scheme]).mesh(tri))), MeshMaterial3d(cloth.clone()), Transform::from_xyz(p[0], drawn(p[0], p[1]) + 0.12, p[1]).with_rotation(tilt * Quat::from_rotation_y(h)), Terrain));
    }
    let folk: Vec<Handle<Mesh>> = (0..4)
        .map(|k| {
            let f = figure::figure(&cast, &crew(figure::dress([1, 6, 19, 12][k])), &mut meshes);
            meshes.add(figure::still(&cast, &f, &f.gait().pose(0.0, 0, 0.0)))
        })
        .collect();
    let h = site.heading;
    for (k, (p, h)) in [
        (ahead(&site, -2.0, -14.5), h + 0.3),
        (ahead(&site, -3.5, 14.5), h - 0.2),
        (ahead(&site, 1.0, 8.5), h + 2.0),
        (ahead(&site, 0.5, 9.8), h - 1.5),
        ([site.target[0] - 27.0, site.target[1] - 9.0], 1.1),
        ([site.target[0] + 19.0, site.target[1] - 13.0], 1.9),
    ]
    .into_iter()
    .enumerate()
    {
        commands.spawn((Mesh3d(folk[k % folk.len()].clone()), MeshMaterial3d(cast.material.clone()), Transform::from_xyz(p[0], drawn(p[0], p[1]) + 0.05, p[1]).with_rotation(Quat::from_rotation_y(h)), Terrain));
    }
    info!("paragliding: {} thermals, launch {:?} at {:.0} m, landing {:?} at {:.0} m", air.thermals.len(), site.launch, floor(site.launch[0], site.launch[1]), site.target, floor(site.target[0], site.target[1]));
    commands.insert_resource(Sky { site, air, level: streets.level });
}

impl Flight {
    /// The pilot, for a change of clothes.
    pub(crate) fn pilot(&mut self) -> &mut Body {
        &mut self.rig.pilot
    }
}

/// A street person dressed to fly: long trousers, nothing that flaps, no pack.
pub(crate) fn crew(d: Dress) -> Dress {
    let cast = match d.cast {
        who::JACKET | who::SHIRT | who::WORK_SHIRT | who::SWEATER | who::POLO | who::TREKKER | who::JEANS | who::TREKKER_WOMAN => d.cast,
        c if figure::woman(c) => who::JEANS,
        _ => who::JACKET,
    };
    Dress { cast, pack: None, ..d }
}

/// A place at the launch, metres ahead down the run and to its right.
fn ahead(s: &Site, along: f32, side: f32) -> P {
    let f = [-s.heading.sin(), -s.heading.cos()];
    [s.launch[0] + f[0] * along - f[1] * side, s.launch[1] + f[1] * along + f[0] * side]
}

fn field_pole(s: &Site) -> P {
    [s.target[0] + 24.0, s.target[1] - 12.0]
}

/// A band of tube round +y from `a` to `b`.
fn tube(m: &mut Sew, a: f32, b: f32, ra: f32, rb: f32, c: Rgb) {
    const N: usize = 10;
    let d = |k: usize| {
        let t = k as f32 / N as f32 * TAU;
        Vec3::new(t.cos(), 0.0, t.sin())
    };
    for k in 0..N {
        let (u, v) = (d(k), d(k + 1));
        let q = [(u * ra + Vec3::Y * a, u), (v * ra + Vec3::Y * a, v), (v * rb + Vec3::Y * b, v), (u * rb + Vec3::Y * b, u)].map(|(p, n)| m.vert(p, n, [0.0; 2], c, 1.0));
        m.face(q, u);
    }
}

/// Packed wings, as rucksacks standing on the grass.
const PACKS: [Rgb; 4] = [[0.55, 0.12, 0.10], [0.12, 0.22, 0.42], [0.16, 0.17, 0.19], [0.18, 0.34, 0.24]];

fn furnish(m: &mut Paint, floor: &impl Fn(f32, f32) -> f32, pole: P, packs: &[P]) {
    let stand = |p: P, h: f32| Vec3::new(p[0], floor(p[0], p[1]) + h, p[1]);
    m.cuboid(stand(pole, 2.4), Vec3::X * 0.04, Vec3::Y * 2.7, Vec3::Z * 0.04, lin(0.8, 0.8, 0.78));
    for (k, p) in packs.iter().enumerate() {
        let c = PACKS[k % PACKS.len()];
        // Full in the middle and drawn in at the top and the foot, under a darker lid.
        for (y, x, h, z, tone) in [(0.27, 0.22, 0.27, 0.15, 0.9), (0.24, 0.27, 0.17, 0.19, 1.0), (0.55, 0.19, 0.05, 0.13, 0.6)] {
            m.cuboid(stand(*p, y), Vec3::X * x, Vec3::Y * h, Vec3::Z * z, lin(c[0] * tone, c[1] * tone, c[2] * tone));
        }
    }
}

/// The take-off: strips of artificial turf, a seam of bare grass between each, trodden pale down the middle.
fn mats(s: &Site, floor: &impl Fn(f32, f32) -> f32) -> Sew {
    let u = Vec2::new(-s.heading.sin(), -s.heading.cos());
    let mut m = Sew::default();
    for k in -2i32..=2 {
        let (o, tone, long) = (Vec2::from(ahead(s, 4.0, 2.05 * k as f32)), 1.0 + 0.2 * hash(k, 3, 11), 9.0 + 0.5 * hash(k, 4, 11));
        let rows: Vec<[u32; 2]> = (-9i32..=9)
            .map(|i| {
                [-0.98f32, 0.98].map(|b| {
                    let p = o + u * (i as f32 / 9.0 * long) + u.perp() * b;
                    let worn = 0.8 * noise(p.x / 1.7, p.y / 1.7, 4096, 63);
                    let c = [0, 1, 2].map(|q| ([0.34, 0.41, 0.27][q] * (1.0 - worn) + [0.56, 0.52, 0.38][q] * worn) * tone);
                    m.vert(Vec3::new(p.x, floor(p.x, p.y) + 0.05, p.y), Vec3::Y, [p.dot(u) / (TUFT * 0.6), p.dot(u.perp()) / (TUFT * 0.6)], c, 1.0)
                })
            })
            .collect();
        for w in rows.windows(2) {
            m.face([w[0][0], w[1][0], w[1][1], w[0][1]], Vec3::Y);
        }
    }
    m
}

/// The launch: the windsock's pole and packed wings beside the mats.
fn dress_launch(m: &mut Paint, s: &Site, floor: &impl Fn(f32, f32) -> f32) {
    furnish(m, floor, ahead(s, 6.0, 13.0), &[ahead(s, -6.0, -9.5), ahead(s, -6.0, 9.0), ahead(s, -7.2, 9.6), ahead(s, 3.0, 10.8)]);
}

/// The landing field: the windsock's pole and packed wings.
fn dress_field(m: &mut Paint, s: &Site, floor: &impl Fn(f32, f32) -> f32) {
    let t = s.target;
    furnish(m, floor, field_pole(s), &[[t[0] - 26.0, t[1] - 7.0], [t[0] - 25.2, t[1] - 7.8], [t[0] + 20.0, t[1] - 14.5]]);
}

/// How big one repeat of the grass is, metres.
const TUFT: f32 = 1.7;

/// Short grass from above, light so the lawn's own colour tints it: blade over blade at every angle, the lower ones in
/// the shade of the upper, as RGBA for `textures::signs`, repeating.
fn blades() -> (Vec<u8>, u32, u32) {
    const N: i32 = 512;
    const BLADES: i32 = 15_000;
    let clump = |x: f32, y: f32| noise(x / N as f32 * 11.0, y / N as f32 * 11.0, 11, 71);
    let mut px = vec![[0.2f32, 0.22, 0.16]; (N * N) as usize];
    for k in 0..BLADES {
        let [x, y, turn, len, bend, tint] = [81, 82, 83, 84, 85, 86].map(|salt| hash(k, 7, salt));
        let (mut at, mut way) = (Vec2::new(x, y) * N as f32, turn * TAU);
        let tall = clump(at.x, at.y);
        let light = (0.34 + 0.5 * k as f32 / BLADES as f32) * (0.7 + 0.5 * tall) * (0.8 + 0.4 * tint);
        let tone = if tint > 0.93 { [1.25, 1.02, 0.62] } else { [0.94 + 0.16 * tint, 1.06, 0.78] }; // a dry one here and there
        let steps = 10.0 + 16.0 * len * (0.5 + tall);
        for i in 0..steps as i32 {
            let t = i as f32 / steps;
            let c = tone.map(|q| q * light * (0.72 + 0.5 * t)); // lighter to its tip
            for w in 0..if t < 0.65 { 2 } else { 1 } {
                let p = (at + Vec2::from_angle(way).perp() * w as f32).floor().as_ivec2();
                px[(p.y.rem_euclid(N) * N + p.x.rem_euclid(N)) as usize] = c;
            }
            at += Vec2::from_angle(way);
            way += (bend - 0.5) * 0.09;
        }
    }
    let bytes = px.iter().flat_map(|c| [c[0], c[1], c[2], 1.0].map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8)).collect();
    (bytes, N as u32, N as u32)
}

/// The target: a lime ring and spot on grass that landings have trodden thin and brown, both worn off in patches.
fn mark(floor: &impl Fn(f32, f32) -> f32, o: Vec2) -> Sew {
    const N: i32 = 72;
    let mut m = Sew::default();
    let (earth, lime) = ([0.62, 0.52, 0.35], [1.3, 1.28, 1.18]);
    for (at, c, most, lift) in [(&[0.02f32, 1.5, 3.0, 4.5, 6.0, 7.5, 9.0][..], earth, 0.75, 0.03), (&[2.6, 2.7, 2.9, 3.0], lime, 0.6, 0.05), (&[0.02, 0.3, 0.45], lime, 0.5, 0.05)] {
        let rows: Vec<Vec<u32>> = at
            .iter()
            .enumerate()
            .map(|(k, &r)| {
                (0..=N)
                    .map(|i| {
                        let wobble = if k == 0 { 0.0 } else { 0.1 * (hash(i % N, k as i32, 64) - 0.5) * r.min(1.0) };
                        let p = o + Vec2::from_angle((i % N) as f32 / N as f32 * TAU) * (r + wobble);
                        let thin = 0.5 * noise(p.x / 0.8, p.y / 0.8, 4096, 65) + 0.8 * noise(p.x / 2.6, p.y / 2.6, 4096, 66);
                        // Nothing at a rim; the spot and the trodden patch are full in their middle.
                        let edge = k == at.len() - 1 || (k == 0 && r > 0.1);
                        let fade = if c == earth { 1.0 - r / 9.0 } else { 1.0 };
                        let share = if edge { 0.0 } else { (most * fade.sqrt() * (1.7 - 1.7 * thin)).clamp(0.0, most) };
                        m.vert(Vec3::new(p.x, floor(p.x, p.y) + lift, p.y), Vec3::Y, [p.x / TUFT, p.y / TUFT], c, share)
                    })
                    .collect()
            })
            .collect();
        for w in rows.windows(2) {
            for i in 0..N as usize {
                m.face([w[0][i], w[0][i + 1], w[1][i + 1], w[1][i]], Vec3::Y);
            }
        }
    }
    m
}

/// A distant glider in one mesh: a simpler wing, a few lines, the pilot sat under it. Its origin is the risers' feet.
fn whole(s: &Scheme) -> Sew {
    let mut m = canopy(s, 14, 2, &FAR_TOP, &FAR_UNDER);
    let jacket = if s.0 == WHITE { s.1 } else { s.0 }.map(|c| c * 0.6);
    for side in [-1.0f32, 1.0] {
        for x in [0.1, 0.6] {
            for at in [0.15, 0.5, 0.85] {
                m.strap(Vec3::new(0.2 * side, 0.4, 0.0), cloth(at * side, x, false, 0.86), 0.006, 0.006, [0.4, 0.39, 0.37]);
            }
        }
        m.strap(Vec3::new(0.2 * side, 0.45, 0.0), Vec3::new(0.16 * side, -0.1, 0.0), 0.02, 0.02, [0.1, 0.1, 0.1]);
        m.ball(Vec3::new(0.09 * side, -0.35, -0.42), Vec3::new(0.08, 0.09, 0.3), Quat::from_rotation_x(-0.1), [0.12, 0.14, 0.2]);
        m.ball(Vec3::new(0.24 * side, 0.32, -0.12), Vec3::new(0.05, 0.22, 0.06), Quat::from_rotation_x(0.4), jacket);
    }
    m.ball(Vec3::new(0.0, 0.0, 0.2), Vec3::new(0.24, 0.44, 0.26), Quat::from_rotation_x(0.35), [0.07, 0.07, 0.09]);
    m.ball(Vec3::new(0.0, 0.1, 0.0), Vec3::new(0.18, 0.3, 0.14), Quat::IDENTITY, jacket);
    m.ball(Vec3::new(0.0, 0.52, 0.02), Vec3::new(0.12, 0.14, 0.14), Quat::IDENTITY, WHITE);
    m
}

/// A wing spread out on the grass on its back, the nose uphill (+z) and the tips curling toward its pilot (-z).
fn spread(s: &Scheme) -> Sew {
    let mut m = canopy(s, 22, 2, &FAR_TOP, &FAR_UNDER);
    for (p, n) in m.pos.iter_mut().zip(&mut m.nrm) {
        let [x, y, z] = *p;
        let crease = |k: i32| hash((x * 9.0) as i32, (z * 7.0) as i32, k);
        // The underside faces up, creased where the air has gone.
        let thick = (ARCH - x.hypot(y - (HIGH - ARCH))) * 0.35;
        *p = [x * 1.05, thick + 0.12 + 0.08 * crease(5), -z + (y - HIGH) * 0.8];
        *n = Vec3::new(crease(6) - 0.5, 1.6, crease(7) - 0.5).normalize().to_array();
    }
    m
}

/// A black kite with its wings held out to soar: brown, long fingered wings and a shallow forked tail.
fn kite() -> Sew {
    let mut m = Sew::default();
    let (dark, pale) = ([0.16, 0.10, 0.06], [0.42, 0.32, 0.2]);
    m.ball(Vec3::ZERO, Vec3::new(0.07, 0.07, 0.26), Quat::IDENTITY, dark);
    let mut flap = |p: [Vec3; 4], c: Rgb| {
        for (n, k) in [(Vec3::Y, 1.0), (Vec3::NEG_Y, 0.8)] {
            let q = p.map(|p| m.vert(p, n, [0.0; 2], c.map(|c| c * k), 1.0));
            m.face(q, n);
        }
    };
    for s in [-1.0f32, 1.0] {
        let v = |x: f32, y: f32, z: f32| Vec3::new(x * s, y, z);
        flap([v(0.04, 0.02, -0.12), v(0.42, 0.09, -0.2), v(0.42, 0.09, 0.1), v(0.04, 0.02, 0.14)], dark);
        flap([v(0.42, 0.09, -0.2), v(0.6, 0.1, -0.13), v(0.58, 0.1, 0.1), v(0.42, 0.09, 0.1)], pale);
        for f in 0..4 {
            let (z, x) = (-0.12 + 0.055 * f as f32, 0.82 - 0.03 * f as f32);
            flap([v(0.59, 0.1, z), v(x, 0.16, z + 0.02), v(x, 0.16, z + 0.045), v(0.59, 0.1, z + 0.05)], dark);
        }
        flap([v(0.0, 0.0, 0.18), v(0.05, 0.0, 0.18), v(0.15, 0.0, 0.52), v(0.0, 0.0, 0.46)], pale);
    }
    m
}

/// The wing's far shadow: a soft crescent with a dot for the pilot, as RGBA for `textures::signs`.
fn shade() -> (Vec<u8>, u32, u32) {
    const W: u32 = 64;
    const H: u32 = 32;
    let mut px = Vec::with_capacity((W * H * 4) as usize);
    for y in 0..H {
        for x in 0..W {
            let (u, v) = ((x as f32 + 0.5) / W as f32 * 2.0 - 1.0, (y as f32 + 0.5) / H as f32 * 2.0 - 1.0);
            let half = 0.36 * (1.0 - (u / 0.86).powi(2)).max(0.0).sqrt();
            let wing = if half > 0.0 { ((half + 0.12 - (v + 0.25 - 0.45 * u * u).abs()) / 0.24).clamp(0.0, 1.0) } else { 0.0 };
            let man = ((0.16 - (u * 2.0).hypot(v - 0.62)) / 0.12).clamp(0.0, 1.0);
            px.extend_from_slice(&[255, 255, 255, (wing.max(man) * 255.0) as u8]);
        }
    }
    (px, W, H)
}

/// Everyone else in the air: gliders going round in their thermals, black kites in the ones nearest the player; and
/// the windsocks.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn soar(
    time: Res<Time>,
    player: Res<Player>,
    sky: Option<Res<Sky>>,
    ground: Option<Res<Ground>>,
    hills: Option<Res<Skyline>>,
    mut all: Query<(&Soarer, &mut Transform, &mut Visibility), Without<Sock>>,
    mut socks: Query<(&Sock, &mut Transform)>,
    mut flock: Local<[Option<(usize, f32)>; FLOCKS]>,
) {
    let (Some(sky), Some(ground)) = (sky, ground) else { return };
    let (t, me, air) = (time.elapsed_secs(), player.pos, &sky.air);
    if sky.is_changed() {
        *flock = [None; FLOCKS];
    }
    // A flock stays with its thermal, near the player's height, until they are far from it; then it is found in the
    // nearest other one.
    let far = |k: usize| (air.thermals[k].at[0] - me.x).hypot(air.thermals[k].at[1] - me.z);
    for i in 0..FLOCKS {
        if flock[i].is_none_or(|(k, _)| far(k) > 1_300.0) {
            let taken = flock[1 - i].map(|(k, _)| k);
            flock[i] = (0..air.thermals.len()).filter(|k| Some(*k) != taken).min_by(|a, b| far(*a).total_cmp(&far(*b))).map(|k| (k, me.y));
        }
        if let Some((_, y)) = &mut flock[i] {
            *y += (me.y - *y) * (time.delta_secs() * 0.15).min(1.0);
        }
    }
    let level = crate::quality::now().level as usize;
    for (s, mut at, mut seen) in &mut all {
        let shown = if s.bird { level > 0 } else { (s.k as usize) < OTHERS[level] };
        seen.set_if_neq(if shown { Visibility::Inherited } else { Visibility::Hidden });
        if !shown {
            continue;
        }
        let h = |n: i32| hash(s.k, n, if s.bird { 77 } else { 371 });
        let (home, r, v, height) = if s.bird {
            let Some((home, y)) = flock[s.k as usize / BIRDS] else { continue };
            (home, 13.0 + 22.0 * h(1), 8.5, Some(y + (h(2) - 0.4) * 45.0 + 5.0 * (t * 0.13 + h(3) * TAU).sin()))
        } else {
            (s.home, 26.0 + 22.0 * h(1), 9.5, None)
        };
        let th = &air.thermals[home];
        let g = vehicles::floor(&ground.0, hills.as_deref(), th.at[0], th.at[1]);
        // Up in the core and back down again, over a few minutes.
        let y = height.unwrap_or(g + 210.0 + 330.0 * h(4) + 110.0 * (t * 0.02 + h(5) * TAU).sin()).max(g + 45.0);
        let c = air.core(th, y - g);
        let way = if s.bird || h(6) < 0.7 { 1.0 } else { -1.0 }; // most go the same way round: left
        let a = h(7) * TAU - way * v / r * t;
        // Moving along (sin a, -cos a) × way.
        let heading = (-a.sin() * way).atan2(a.cos() * way);
        at.translation = Vec3::new(c[0] + r * a.cos(), y, c[1] + r * a.sin());
        at.rotation = Quat::from_rotation_y(heading) * Quat::from_rotation_z(way * (v * v / (9.81 * r)).atan());
    }
    for (s, mut at) in &mut socks {
        at.rotation = Quat::from_rotation_y(0.16 * (t * 0.7).sin() + 0.05 * (t * 2.7).sin()) * Quat::from_rotation_arc(Vec3::Y, s.0);
    }
}

