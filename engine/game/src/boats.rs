//! Boating on Phewa: doongas (the lake's long wooden rowing boats, built from code after photos of the real
//! ones) moored in rows at the Lakeside boat stands and the island's ghat; on foot at a stand, F takes one and
//! the player paddles it about (W S paddle, A D turn, F gets off near the shore or a jetty, at the nearest stand, and out
//! on the lake jumps in to swim). Any other boat within reach can be taken with F too, and boats knock each other about;
//! and life on the lake: boatmen paddling tourists about, and a ferry to Tal Barahi's jetty. The handling, the
//! shoreline and the paddler's pose are `saptara_sim::boat`; the stands and the painted names come
//! from the page (content/boats.json, `set_places`).

use std::f32::consts::TAU;
use std::sync::Mutex;

use bevy::asset::RenderAssetUsages;
use bevy::asset::uuid_handle;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, Face};
use bevy::shader::{Shader, ShaderRef};
use saptara_sim::Controls;
use saptara_sim::boat::{self, Boat, FLOOR, HULL, LENGTH, PADDLE, SEATED, Water};
use saptara_sim::people::{self, Pose, Walker};
use saptara_sim::seed::hash;
use saptara_sim::swim::Swimmer;
use saptara_sim::shape::P;

use crate::city::Streets;
use crate::foot::{self, Body, Feet, Paved};
use crate::figure::{self, Cast, Figure};
use crate::ghat::Ghat;
use crate::feel::{Feel, Hit};
use crate::hear::{self, Sounding};
use crate::vehicles::{Garage, Obstacles};
use crate::world::Terrain;
use crate::{Ground, Input, Player, Rider, Vehicle};

pub fn plugin(app: &mut App) {
    let shader = Shader::from_wesl(MIRROR_WESL, "embedded://saptara_game/mirror.wesl");
    let _ = app.world_mut().resource_mut::<Assets<Shader>>().insert(MIRROR_SHADER.id(), shader);
    app.add_plugins(MaterialPlugin::<MirrorMaterial>::default())
        .add_systems(PreUpdate, take_or_leave.after(bevy::input::InputSystems))
        .add_systems(Update, (build.run_if(resource_exists_and_changed::<Streets>), draw).chain())
        .add_systems(FixedUpdate, row);
}

// ---- Boats in the water's mirror --------------------------------------------------------------------------------

/// The lake as a mirror for the boats on it: each boat is drawn a second time upside down under the surface, laid on the
/// surface where the eye would see it, darker and broken by the ripples.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub(crate) struct Mirror {
    /// x: the lake's level. y: how far above it the image begins (people's feet are behind the planks).
    #[uniform(100)]
    lake: Vec4,
}

const MIRROR_SHADER: Handle<Shader> = uuid_handle!("7c2e9d14-6b3f-4a58-9e07-c1d85f2ab346");

impl MaterialExtension for Mirror {
    fn vertex_shader() -> ShaderRef {
        MIRROR_SHADER.into()
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }
}

type MirrorMaterial = ExtendedMaterial<StandardMaterial, Mirror>;

/// Light and shade are the boat's own (its place and normal go on unchanged); only where it lands on the screen is the
/// mirrored point's, at the depth of the water in front of it.
const MIRROR_WESL: &str = r#"
import bevy_pbr::render::{
    mesh_functions,
    skinning,
    forward_io::{Vertex, VertexOutput, decompress_vertex},
    view_transformations::position_world_to_clip,
    mesh_view_bindings::{globals, view},
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> lake: vec4<f32>;

// The water's own colour (textures::water), linear.
const DEEP: vec3<f32> = vec3<f32>(0.008, 0.020, 0.015);

@vertex
fn vertex(vertex_in: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let v = decompress_vertex(vertex_in, vertex_in.instance_index);
@if(SKINNED)
    let world_from_local = skinning::skin_model(v.joint_indices, v.joint_weights, vertex_in.instance_index);
@if(!SKINNED)
    let world_from_local = mesh_functions::get_world_from_local(vertex_in.instance_index);
    let p = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(v.position, 1.0));
    let eye = view.world_position.xyz;
    let over = max(eye.y - lake.x, 0.001);
    let up = max(p.y - lake.x, 0.0);
    let t = globals.time;
    // The higher the thing, the further its image is thrown about by the ripples.
    let stir = up * (0.04 * sin(up * 9.0 - t * 2.3 + p.x * 1.3) + 0.022 * sin(up * 17.0 + t * 1.7 + p.z * 1.9));
    let aside = normalize(vec2<f32>(eye.z - p.z, p.x - eye.x) + 1e-4) * stir;
    let q = vec3<f32>(p.x + aside.x, lake.x - up, p.z + aside.y);
    out.position = position_world_to_clip(q);
    // Where the way to it goes through the surface: depth is one over the distance, so the clip depth just grows. All that
    // is seen through one point of the surface would share its depth, so a hair is added: the boat before its people, and
    // of a person what is nearer before the rest, by how far it is from their middle.
    var before = 0.02;
    if lake.y > 0.0 {
        let middle = position_world_to_clip(mesh_functions::get_world_from_local(vertex_in.instance_index)[3].xyz).w;
        before = 0.0105 - 0.008 * clamp(out.position.w - middle, -1.0, 1.0);
    }
    out.position.z *= (over + up) / over + before;
    if eye.y < lake.x + 0.02 { out.position = vec4<f32>(2.0, 2.0, 2.0, 1.0); }
    out.world_position = p;
@if(SKINNED)
    out.world_normal = skinning::skin_normals(world_from_local, v.normal);
@if(!SKINNED)
    out.world_normal = mesh_functions::mesh_normal_local_to_world(v.normal, vertex_in.instance_index);
    let grazing = 1.0 - (over + up) / distance(eye, q);
    let shine = clamp(0.10 + 0.85 * pow(grazing, 3.0), 0.0, 0.8);
@if(VERTEX_UVS_A)
    out.uv = v.uv;
@if(VERTEX_COLORS)
    out.color = vec4<f32>(mix(DEEP, v.color.rgb, shine), select(v.color.a * (0.88 - 0.22 * smoothstep(0.3, 2.6, up)), 0.0, up < lake.y));
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = vertex_in.instance_index;
    return out;
}
"#;

// ---- The page's places ----------------------------------------------------------------------------------------

/// Stands in ground metres and the painted names as an RGBA atlas of `NAME_COLS` × `NAME_ROWS` cells: `NAMES` boat names, then
/// the rental booth's board.
struct Places {
    stands: Vec<P>,
    names: Option<(Vec<u8>, u32, u32)>,
}

static PLACES: Mutex<Option<Places>> = Mutex::new(None);
/// A stand to put the player beside, on foot (`go_to_stand`).
static VISIT: Mutex<Option<usize>> = Mutex::new(None);
const NAME_COLS: u32 = 2;
const NAME_ROWS: u32 = 5;
const NAMES: u32 = 8;
const BOOTH_BOARD: u32 = 8;
/// The stand where the story's boatman waits (content/boats.json, content/story/pokhara.json).
const STORY: usize = 1;

/// Stands `[x, z, …]` and optional names atlas for the next city.
pub fn set_places(stands: Vec<f32>, names: Vec<u8>, width: u32, height: u32) {
    let stands = stands.as_chunks::<2>().0.to_vec();
    let names = (width > 0 && height > 0 && names.len() == (width * height * 4) as usize).then_some((names, width, height));
    *PLACES.lock().unwrap_or_else(|e| e.into_inner()) = Some(Places { stands, names });
}

/// The stands waiting for the next city, so the city keeps houses and trees off them (city::spawn).
pub fn stands() -> Vec<P> {
    PLACES.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map_or_else(Vec::new, |p| p.stands.clone())
}

/// For tests and screenshots: puts the player, if on foot, beside boat stand `i` on the next frame.
pub fn go_to_stand(i: usize) {
    *VISIT.lock().unwrap_or_else(|e| e.into_inner()) = Some(i);
}

// ---- State ----------------------------------------------------------------------------------------------------

#[derive(Resource)]
pub(crate) struct Lake {
    /// The shoreline, the island and every moored boat: what every boat keeps off.
    water: Water,
    level: f32,
    /// The stands on land, and where each one's boats are taken: position and heading.
    stands: Vec<P>,
    launches: Vec<(P, f32)>,
    jetties: Vec<P>,
}

/// A figure in a boat with a paddle: its body, the paddle, and where its feet are in the boat's metres.
struct Rig {
    body: Body,
    paddle: Entity,
    seat: Vec3,
}

/// A player in a doonga, local or remote.
#[derive(Resource)]
pub(crate) struct Rowing {
    boat: Boat,
    pub root: Entity,
    rig: Rig,
    /// What boat it is, and the parts that show it.
    fit: Fit,
    shell: Vec<Entity>,
    /// On the lake, whether or not the player is in it; else it waits at a stand, unseen.
    afloat: bool,
    /// The V it draws on the water; a remote player's boat has none.
    trail: Option<Entity>,
}

/// What a boat looks like: its paint, painted name and canopy, or which of the roofed boats it is.
#[derive(Clone, Copy, Default)]
struct Fit {
    scheme: usize,
    name: Option<usize>,
    canopy: Option<usize>,
    raft: Option<usize>,
}

impl Fit {
    /// Its hull as circles where it lies.
    fn hull(self, at: P, heading: f32) -> Vec<(P, f32)> {
        match self.raft {
            Some(_) => [-1.9, 0.0, 1.9].map(|a| ([at[0] - heading.sin() * a, at[1] - heading.cos() * a], 1.7)).to_vec(),
            None => boat::hull(at[0], at[1], heading).collect(),
        }
    }
}

impl Rowing {
    /// The player's boat is now this one, where it lies. The one they had stays on the lake, if it was there.
    fn change(&mut self, commands: &mut Commands, kit: &Kit, lake: &mut Lake, fit: Fit, boat: Boat) {
        if self.afloat {
            kit.moor(commands, lake, self.fit, [self.boat.x, self.boat.z], self.boat.heading);
        }
        for e in self.shell.drain(..) {
            commands.entity(e).despawn();
        }
        let (parts, name) = kit.shell(commands, self.root, fit);
        self.shell.extend(parts.into_iter().chain(name));
        (self.fit, self.boat, self.afloat) = (fit, boat, true);
    }

    /// The player in this boat at `at`, still.
    pub(crate) fn set_out(&mut self, at: P, heading: f32, lake: &Lake) -> Player {
        (self.boat, self.afloat) = (Boat::new(at[0], at[1], heading), true);
        boating(&self.boat, lake.level)
    }

    /// How far through a stroke the paddle is, 0..1.
    pub fn stroke(&self) -> f32 {
        self.boat.stroke
    }

    /// The paddler, for a change of clothes.
    pub fn paddler(&mut self) -> &mut Body {
        &mut self.rig.body
    }

    /// Network snapshots have speed, but not the phase of each stroke.
    pub fn remote_pose(&mut self, s: &people::Seen, t: f32, parts: &mut Query<&mut Transform>) {
        let b = &mut self.boat;
        (b.x, b.z, b.heading, b.speed, b.turn) = (s.x, s.z, s.heading, s.speed, s.turn);
        b.back = s.speed < 0.0;
        b.stroke = if s.speed.abs() + s.turn.abs() > 0.1 { (t / boat::STROKE).fract() } else { 0.0 };
        if let Ok(mut tr) = parts.get_mut(self.root) {
            *tr = place(b, s.y, t, 0.0);
        }
        paddle_rig(&self.rig, b, parts);
    }
}

/// The boats paddled about by boatmen, and all their hulls as circles (refilled each tick) for the player's.
#[derive(Resource)]
pub(crate) struct Fleet {
    boats: Vec<Doonga>,
    circles: Vec<(P, f32)>,
    /// The hulls one boatman gives way to and keeps off: everyone else's (refilled for each).
    others: Vec<(P, f32)>,
    /// Where two boats just met, for a splash.
    splash: Option<P>,
}

impl Fleet {
    /// Every boatman's boat, for crate::hear.
    pub(crate) fn sounding(&self, out: &mut Vec<Sounding>) {
        out.extend(self.boats.iter().enumerate().map(|(i, Doonga { boat: b, .. })| [1_000.0 + i as f32, hear::BOAT, b.x, 0.0, b.z, b.speed, b.heading, b.stroke]));
    }
}

struct Doonga {
    boat: Boat,
    root: Entity,
    rig: Rig,
    /// The boatman held still mid-stroke as one mesh, drawn instead of `rig` beyond `PADDLING` metres.
    still: Entity,
    far: bool,
    seed: i32,
    /// Which stop of its route it is heading for, where that is, and how long it still waits there.
    leg: u32,
    target: P,
    wait: f32,
    /// Wandering about from a stand; or the ferry's stops: where, how close counts, how long it waits.
    stops: Option<[(P, f32, f32); 3]>,
    home: P,
    fit: Fit,
    trail: Entity,
}

/// A moored boat rocking on the water where it was tied.
#[derive(Component)]
struct Moored {
    at: Vec3,
    heading: f32,
    fit: Fit,
    /// How it still rolls from a knock, radians.
    rolling: f32,
}

/// A boat's parts that cast shadows, while it is near enough for its shadow to show (`CASTING`).
#[derive(Component)]
struct Shade {
    parts: Vec<Entity>,
    cast: bool,
}

/// The wake's ripples: a ring each, spreading and fading.
#[derive(Component)]
struct Ripple {
    age: f32,
    grow: f32,
    size: f32,
}

#[derive(Resource)]
struct Wake {
    pool: Vec<Entity>,
    next: usize,
    /// The same ring ever fainter, so ripples fade by swapping material rather than changing one.
    fades: Vec<Handle<StandardMaterial>>,
    since: f32,
    stroke: f32,
}

/// Beyond this from the player a boat's shadow would fall outside the sun's one shadow cascade (160 m): it casts
/// none, saving its draws in the shadow pass.
const CASTING: f32 = 175.0;
/// Within this of the player boatmen paddle; beyond it their arms would be a pixel or two, and they sit still.
const PADDLING: f32 = 160.0;
/// Passengers sit still on the thwarts, hands in their laps.
const SITTING: Pose = Pose { hips: SEATED, bow: 0.06, lean: 0.0, turn: 0.0, legs: [[1.8, 1.75]; 2], arms: [[0.5, 0.1, 0.3, 1.15, 0.0]; 2], palms: [0.0; 2], join: 0.0, look: 0.0, sway: 0.0, twist: 0.0, stand: 0.0 };
const RIPPLE_LIFE: f32 = 3.5;
const RIPPLES: usize = 28;
/// The paddler's thwart, near the stern; passengers sit on the others. Metres along the boat (bow at -z).
const THWARTS: [f32; 5] = [-1.9, -0.95, 0.0, 0.95, 1.95];
const STERN_SEAT: f32 = 1.95;

// ---- The player's F -------------------------------------------------------------------------------------------

/// How far a swimmer of radius `r` at `p` must move to be clear of every boat and the island.
pub(crate) fn off_boats(lake: &Lake, fleet: Option<&Fleet>, rowing: Option<&Rowing>, p: P, r: f32) -> P {
    let d = lake.water.off_rocks(p, r, fleet.map_or(&[], |f| &f.circles), [0.0; 2]);
    match rowing.filter(|w| w.afloat) {
        Some(w) => {
            let own: [(P, f32); HULL.len()] = std::array::from_fn(|k| ([w.boat.x - w.boat.heading.sin() * HULL[k].0, w.boat.z - w.boat.heading.cos() * HULL[k].0], HULL[k].1));
            own.iter().fold(d, |d, &(o, radius)| {
                let v = [p[0] + d[0] - o[0], p[1] + d[1] - o[1]];
                let l = v[0].hypot(v[1]).max(1e-4);
                let more = (radius + r - l).max(0.0) / l;
                [d[0] + v[0] * more, d[1] + v[1] * more]
            })
        }
        None => d,
    }
}

/// A boat F can take.
#[derive(Clone, Copy)]
enum Found {
    Own,
    Fleet(usize),
    Moored(Entity),
}

/// F, before foot.rs sees it: on foot or swimming, takes the nearest boat within `people::ENTER`, or at a boat stand the
/// one that waits there (unless something on wheels is nearer); in a boat, gets off near the shore or a jetty, onto your
/// feet beside the nearest stand (the boat goes back to it), and out on the lake jumps in, the boat staying there.
/// A swimmer by a jetty climbs out.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn take_or_leave(
    mut commands: Commands,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    time: Res<Time<Virtual>>,
    lake: Option<ResMut<Lake>>,
    ground: Option<Res<Ground>>,
    obstacles: Option<Res<Obstacles>>,
    paved: Option<Res<Paved>>,
    rider: Option<Res<Rider>>,
    garage: Res<Garage>,
    mut player: ResMut<Player>,
    mut feet: Option<ResMut<Feet>>,
    rowing: Option<ResMut<Rowing>>,
    (fleet, kit): (Option<ResMut<Fleet>>, Option<Res<Kit>>),
    moored: Query<(Entity, &Moored)>,
    (life, left, shops): (Res<crate::traffic::Streetlife>, Res<crate::wrecks::Left>, Res<crate::rides::Row>),
) {
    let (Some(mut lake), Some(ground), Some(mut rowing), Some(mut fleet), Some(kit)) = (lake, ground, rowing, fleet, kit) else { return };
    let visit = VISIT.lock().unwrap_or_else(|e| e.into_inner()).take().filter(|&i| i < lake.stands.len() && player.vehicle == Vehicle::OnFoot);
    if time.is_paused() || !keys.just_pressed(KeyCode::KeyF) && visit.is_none() {
        return;
    }
    let solid = foot::parked(rider.as_deref(), &garage);
    let land = |i: usize, lake: &Lake, feet: &mut Feet, player: &mut Player| {
        let at = foot::footing(obstacles.as_deref(), paved.as_deref(), &solid);
        let edge = |p: P| (2.0..ground.0.size_x - 2.0).contains(&p[0]) && (2.0..ground.0.size_z - 2.0).contains(&p[1]);
        let heading = lake.launches[i].1;
        let p = people::beside(lake.stands[i], heading, 2.5, |p| edge(p) && at.free(p));
        feet.walker = Walker::new(p[0], p[1], heading, &ground.0, &at);
        *player = foot::on_foot(&feet.walker);
    };
    let Some(feet) = feet.as_mut() else { return };
    if let Some(i) = visit {
        land(i, &lake, feet, &mut player);
        return;
    }
    let here = [player.pos.x, player.pos.z];
    match player.vehicle {
        Vehicle::Boat => {
            keys.clear_just_pressed(KeyCode::KeyF); // the feet mustn't take it straight back
            let b = &rowing.boat;
            if lake.water.can_land([b.x, b.z], &lake.jetties) && let Some(i) = boat::nearest(&lake.stands, [b.x, b.z]) {
                rowing.afloat = false;
                land(i, &lake, feet, &mut player);
                return;
            }
            // Over the side, on whichever has open water.
            let side = |s: f32| [b.x + b.heading.cos() * s, b.z - b.heading.sin() * s];
            let p = [1.3, -1.3].map(side).into_iter().find(|&p| lake.water.wet(p) && lake.water.off_rocks(p, 0.3, &fleet.circles, [0.0; 2]) == [0.0; 2]).unwrap_or(side(1.3));
            let swimmer = Swimmer::new(p[0], p[1], b.heading, 0.0);
            feet.dive_in(swimmer, lake.level);
            *player = foot::on_foot(&feet.walker);
        }
        Vehicle::OnFoot => {
            let wheels = foot::parked(rider.as_deref(), &garage).into_iter().chain(crate::wrecks::around(here, &life, &left, &shops)).flatten();
            let wheels = wheels.map(|(at, h, c)| people::reach(here, at, h, c)).fold(people::ENTER, f32::min);
            let mut best: (f32, Option<Found>) = (wheels, None);
            let mut look = |found: Found, x: f32, z: f32, h: f32| {
                let d = people::reach(here, [x, z], h, &HULL);
                if d < best.0 {
                    best = (d, Some(found));
                }
            };
            if rowing.afloat {
                look(Found::Own, rowing.boat.x, rowing.boat.z, rowing.boat.heading);
            }
            for (k, d) in fleet.boats.iter().enumerate() {
                look(Found::Fleet(k), d.boat.x, d.boat.z, d.boat.heading);
            }
            let swimming = feet.swimming();
            let stand = boat::stand_near(&lake.stands, here).filter(|_| !swimming);
            if stand.is_none() {
                // From the bank at a stand, one lying free is handed over instead of one hemmed in by the row.
                moored.iter().for_each(|(e, m)| look(Found::Moored(e), m.at.x, m.at.z, m.heading));
            }
            match best.1 {
                Some(Found::Own) => {}
                Some(Found::Fleet(k)) => {
                    let (fit, boat) = (fleet.boats[k].fit, fleet.boats[k].boat.clone());
                    fleet.boats[k].elsewhere(&lake, here);
                    rowing.change(&mut commands, &kit, &mut lake, fit, boat);
                }
                Some(Found::Moored(e)) => {
                    let Ok((_, m)) = moored.get(e) else { return };
                    let at = [m.at.x, m.at.z];
                    let own = m.fit.hull(at, m.heading);
                    lake.water.rocks.retain(|r| !own.contains(r));
                    commands.entity(e).despawn();
                    rowing.change(&mut commands, &kit, &mut lake, m.fit, Boat::new(at[0], at[1], m.heading));
                }
                None => {
                    if wheels < people::ENTER {
                        return; // foot.rs and wrecks.rs have it
                    }
                    if let Some(i) = stand {
                        let (p, h) = lake.launches[i];
                        let fit = rowing.fit;
                        rowing.change(&mut commands, &kit, &mut lake, fit, Boat::new(p[0], p[1], h));
                    } else {
                        let by_jetty = swimming && lake.jetties.iter().any(|j| (j[0] - here[0]).hypot(j[1] - here[1]) < boat::LAND_REACH);
                        if by_jetty && let Some(i) = boat::nearest(&lake.stands, here) {
                            keys.clear_just_pressed(KeyCode::KeyF);
                            land(i, &lake, feet, &mut player);
                        }
                        return;
                    }
                }
            }
            keys.clear_just_pressed(KeyCode::KeyF);
            *player = boating(&rowing.boat, lake.level);
        }
        _ => {}
    }
}

fn boating(b: &Boat, level: f32) -> Player {
    Player { pos: Vec3::new(b.x, level, b.z), speed: b.speed, heading: b.heading, pitch: 0.0, vehicle: Vehicle::Boat, camera_back: 7.5, camera_up: 2.3 }
}

// ---- Each tick ------------------------------------------------------------------------------------------------

fn hull_circles(b: &Boat) -> impl Iterator<Item = (P, f32)> {
    boat::hull(b.x, b.z, b.heading)
}

/// One fixed tick on the lake: the boatmen's boats, giving way to each other and the player's boat and keeping off
/// the moored rows, then the player's when aboard.
fn row(lake: Option<Res<Lake>>, input: Res<Input>, time: Res<Time<Fixed>>, mut player: ResMut<Player>, rowing: Option<ResMut<Rowing>>, fleet: Option<ResMut<Fleet>>, mut feel: ResMut<Feel>, mut moored: Query<&mut Moored>) {
    let (Some(lake), Some(mut rowing), Some(mut fleet)) = (lake, rowing, fleet) else { return };
    let dt = time.delta_secs();
    let Fleet { boats, circles, others, splash } = &mut *fleet;
    let aboard = player.vehicle == Vehicle::Boat;
    for k in 0..boats.len() {
        others.clear();
        for (j, d) in boats.iter().enumerate() {
            if j != k && (d.boat.x - boats[k].boat.x).hypot(d.boat.z - boats[k].boat.z) < 40.0 {
                others.extend(hull_circles(&d.boat));
            }
        }
        if rowing.afloat {
            others.extend(hull_circles(&rowing.boat));
        }
        let d = &mut boats[k];
        let c = boatman(d, &lake, dt);
        d.boat.step(d.boat.give_way(c, others), dt);
        lake.water.keep(&mut d.boat, others);
    }
    if rowing.afloat {
        let c = if aboard { crate::travel::boat(&mut rowing.boat).unwrap_or(input.0) } else { Controls::default() };
        rowing.boat.step(c, dt);
        let mut met = 0.0f32;
        for d in boats.iter_mut() {
            met = met.max(boat::ram(&mut rowing.boat, &mut d.boat).unwrap_or(0.0));
        }
        circles.clear();
        circles.extend(boats.iter().flat_map(|d| hull_circles(&d.boat)));
        let was = rowing.boat.speed.abs();
        if lake.water.keep(&mut rowing.boat, circles) {
            met = met.max(was - rowing.boat.speed.abs());
        }
        if aboard && met > 0.35 {
            feel.hit(1.8 * met, Hit::Loose); // wood on wood, louder than its speed
            let (b, f) = (&rowing.boat, rowing.boat.forward());
            *splash = Some([b.x + f[0] * LENGTH / 2.0, b.z + f[1] * LENGTH / 2.0]);
            for mut m in &mut moored {
                if (m.at.x - b.x).hypot(m.at.z - b.z) < LENGTH + 0.5 {
                    m.rolling = (0.12 * met).min(0.25);
                }
            }
        }
        if aboard {
            *player = boating(&rowing.boat, lake.level);
        }
    } else {
        circles.clear();
        circles.extend(boats.iter().flat_map(|d| hull_circles(&d.boat)));
    }
}

impl Doonga {
    /// The player took the boat at `here`: its boatman is next seen in another like it, out of sight from there.
    fn elsewhere(&mut self, lake: &Lake, here: P) {
        let far = |p: &P| (p[0] - here[0]).hypot(p[1] - here[1]) > PADDLING;
        let at = match self.stops {
            Some(stops) => stops.map(|s| s.0).into_iter().find(far).unwrap_or(stops[2].0),
            None => (1..12).map(|k| wander(lake, self.home, None, self.seed, self.leg + k)).find(far).unwrap_or(self.home),
        };
        self.boat = Boat::new(at[0], at[1], self.boat.heading);
        (self.target, self.wait) = (at, 5.0);
    }
}

/// A boatman's paddling: on to the next stop (waiting there a while), about the lake or on the ferry's round.
fn boatman(d: &mut Doonga, lake: &Lake, dt: f32) -> Controls {
    if d.wait > 0.0 {
        d.wait -= dt;
        return Controls::default();
    }
    let (radius, pause, effort) = match d.stops {
        Some(stops) => (stops[d.leg as usize % 3].1, stops[d.leg as usize % 3].2, 0.8),
        None => (9.0, 3.0 + 20.0 * hash(d.seed, d.leg as i32, 41), 0.5 + 0.25 * hash(d.seed, 0, 42)),
    };
    if (d.boat.x - d.target[0]).hypot(d.boat.z - d.target[1]) < radius {
        d.leg += 1;
        d.wait = pause;
        d.target = match d.stops {
            Some(stops) => stops[d.leg as usize % 3].0,
            None => wander(lake, d.home, Some([d.boat.x, d.boat.z]), d.seed, d.leg),
        };
        return Controls::default();
    }
    d.boat.toward(d.target, effort)
}

/// Somewhere out on the open lake within a few hundred metres of `home`, well off the shore and the island, and
/// straight across open water from where the boat is (`from`), so nobody ends up paddling into the island. With
/// nowhere like that it stays put, and tries again after its wait.
fn wander(lake: &Lake, home: P, from: Option<P>, seed: i32, leg: u32) -> P {
    for k in 0..16 {
        let n = leg as i32 * 16 + k;
        let p = [home[0] + (hash(seed, n, 43) - 0.6) * 900.0, home[1] + (hash(seed, n, 44) - 0.5) * 700.0];
        // `water` has the moored boats too: the way there doesn't cut through a row.
        if lake.water.wet(p) && lake.water.shore_near(p).1 > 35.0 && lake.water.push(p, 25.0, &[]) == [0.0, 0.0] && from.is_none_or(|f| lake.water.clear_way(f, p, 6.0)) {
            return p;
        }
    }
    from.unwrap_or(home)
}

// ---- Building it all ------------------------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct Paint {
    hull: [f32; 3],
    ends: [f32; 3],
    cap: [f32; 3],
    inside: [f32; 3],
    seats: [f32; 3],
    stripe: [f32; 3],
}

const fn paint(hull: [f32; 3], ends: [f32; 3], cap: [f32; 3], inside: [f32; 3], seats: [f32; 3], stripe: [f32; 3]) -> Paint {
    Paint { hull, ends, cap, inside, seats, stripe }
}

const RED: [f32; 3] = [0.72, 0.12, 0.09];
const YELLOW: [f32; 3] = [0.93, 0.72, 0.12];
const BLUE: [f32; 3] = [0.13, 0.33, 0.70];
const WOOD: [f32; 3] = [0.42, 0.26, 0.14];
const WHITE: [f32; 3] = [0.92, 0.92, 0.88];
/// Phewa's colour schemes, from photos of the boats at the Lakeside stands: mostly blues with red ends and
/// gunwales, then turquoise, red, green, yellow, orange and violet, the inside painted too and the thwarts in a
/// contrasting colour.
const PAINTS: [Paint; 8] = [
    paint([0.10, 0.36, 0.70], [0.10, 0.36, 0.70], RED, [0.60, 0.15, 0.13], [0.16, 0.42, 0.72], [0.10, 0.36, 0.70]),
    paint([0.16, 0.50, 0.74], [0.16, 0.50, 0.74], RED, [0.20, 0.46, 0.70], WOOD, WHITE),
    paint([0.12, 0.48, 0.50], [0.12, 0.48, 0.50], YELLOW, [0.18, 0.50, 0.52], [0.62, 0.16, 0.12], [0.12, 0.48, 0.50]),
    paint([0.62, 0.13, 0.12], [0.62, 0.13, 0.12], BLUE, [0.16, 0.42, 0.56], YELLOW, YELLOW),
    paint([0.13, 0.40, 0.26], [0.13, 0.40, 0.26], YELLOW, [0.18, 0.46, 0.30], YELLOW, [0.13, 0.40, 0.26]),
    paint([0.84, 0.62, 0.13], [0.62, 0.13, 0.12], BLUE, [0.78, 0.60, 0.20], BLUE, BLUE),
    paint([0.76, 0.38, 0.12], [0.76, 0.38, 0.12], BLUE, [0.70, 0.42, 0.18], WOOD, [0.76, 0.38, 0.12]),
    paint([0.12, 0.30, 0.62], [0.62, 0.13, 0.12], RED, [0.20, 0.42, 0.68], [0.62, 0.13, 0.12], WHITE),
];
/// The roofed boats' twin hulls, white over blue.
const RAFTS: [Paint; 2] = [
    paint([0.84, 0.86, 0.86], [0.84, 0.86, 0.86], [0.14, 0.42, 0.68], [0.30, 0.52, 0.70], [0.14, 0.42, 0.68], [0.14, 0.42, 0.68]),
    paint([0.16, 0.44, 0.70], [0.16, 0.44, 0.70], WHITE, [0.30, 0.52, 0.70], [0.62, 0.13, 0.12], WHITE),
];
/// Blues are the most common by far.
const PAINT_ODDS: [usize; 18] = [0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 2, 2, 3, 4, 5, 6, 7];
const CANOPIES: [[f32; 3]; 3] = [[0.80, 0.16, 0.22], [0.14, 0.52, 0.36], [0.16, 0.36, 0.72]];
const LIFE_JACKET: [f32; 3] = [0.98, 0.40, 0.06];

/// What the water shows of each: `hull`, `canopy` and `raft` seen from below.
struct Images {
    hulls: Vec<Handle<Mesh>>,
    canopies: Vec<Handle<Mesh>>,
    rafts: Vec<Handle<Mesh>>,
}

/// The meshes and materials every boat shares.
#[derive(Resource)]
pub(crate) struct Kit {
    hulls: Vec<Handle<Mesh>>,
    names: Vec<Handle<Mesh>>,
    canopies: Vec<Handle<Mesh>>,
    rafts: Vec<Handle<Mesh>>,
    images: Images,
    paddle: Handle<Mesh>,
    paint: Handle<StandardMaterial>,
    cloth: Handle<StandardMaterial>,
    lettering: Option<Handle<StandardMaterial>>,
    /// Boats' images in the water, where the machine affords them.
    mirror: Option<Handle<MirrorMaterial>>,
    /// The same for the people in them.
    crowd: Option<Handle<MirrorMaterial>>,
    trail: Handle<Mesh>,
    foam: Handle<StandardMaterial>,
}

impl Kit {
    pub fn remote(&self, commands: &mut Commands, id: usize, figure: &Figure, people: &Cast) -> Rowing {
        let fit = Fit { scheme: id % PAINTS.len(), name: Some(id % NAMES as usize), ..default() };
        let (root, ..) = self.spawn(commands, Vec3::ZERO, 0.0, fit, false);
        commands.entity(root).remove::<Terrain>(); // owned by avatars, not the current city's scenery
        Rowing { boat: Boat::new(0.0, 0.0, 0.0), root, rig: self.rig(commands, root, figure, people), fit, shell: Vec::new(), afloat: true, trail: None }
    }

    /// A boat's root at `at` facing `heading`, its parts that cast shadows, and the rest (its name, its image in the water).
    fn spawn(&self, commands: &mut Commands, at: Vec3, heading: f32, fit: Fit, visible: bool) -> (Entity, Vec<Entity>, Vec<Entity>) {
        let root = commands.spawn((Transform::from_translation(at).with_rotation(Quat::from_rotation_y(heading)), if visible { Visibility::Inherited } else { Visibility::Hidden }, Terrain)).id();
        let (parts, name) = self.shell(commands, root, fit);
        (root, parts, name)
    }

    /// The parts of a boat like `fit` on `root`: those that cast shadows, and the rest.
    fn shell(&self, commands: &mut Commands, root: Entity, fit: Fit) -> (Vec<Entity>, Vec<Entity>) {
        let mut rest = Vec::new();
        if let Some(k) = fit.raft {
            self.mirror(commands, root, &self.images.rafts[k], Vec3::ZERO, &mut rest);
        } else {
            self.mirror(commands, root, &self.images.hulls[fit.scheme], Vec3::ZERO, &mut rest);
            if let Some(c) = fit.canopy {
                self.mirror(commands, root, &self.images.canopies[c], Vec3::ZERO, &mut rest);
            }
        }
        if let Some(k) = fit.raft {
            return (vec![commands.spawn((Mesh3d(self.rafts[k].clone()), MeshMaterial3d(self.cloth.clone()), ChildOf(root))).id()], rest);
        }
        let mut casting = vec![commands.spawn((Mesh3d(self.hulls[fit.scheme].clone()), MeshMaterial3d(self.paint.clone()), ChildOf(root))).id()];
        rest.extend(fit.name.zip(self.lettering.as_ref()).map(|(n, m)| commands.spawn((Mesh3d(self.names[n].clone()), MeshMaterial3d(m.clone()), NotShadowCaster, ChildOf(root))).id()));
        if let Some(c) = fit.canopy {
            casting.push(commands.spawn((Mesh3d(self.canopies[c].clone()), MeshMaterial3d(self.cloth.clone()), ChildOf(root))).id());
        }
        (casting, rest)
    }

    /// `mesh`'s image in the water, at `at` in the boat's metres.
    fn mirror(&self, commands: &mut Commands, root: Entity, mesh: &Handle<Mesh>, at: Vec3, out: &mut Vec<Entity>) {
        if let Some(m) = &self.mirror {
            out.push(commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(m.clone()), Transform::from_translation(at), NotShadowCaster, ChildOf(root))).id());
        }
    }

    /// The same for somebody who sits still.
    fn reflect(&self, commands: &mut Commands, root: Entity, person: &Handle<Mesh>, at: Vec3) {
        if let Some(m) = &self.crowd {
            commands.spawn((Mesh3d(person.clone()), MeshMaterial3d(m.clone()), Transform::from_translation(at), NotShadowCaster, ChildOf(root)));
        }
    }

    fn trail(&self, commands: &mut Commands) -> Entity {
        commands.spawn((Mesh3d(self.trail.clone()), MeshMaterial3d(self.foam.clone()), Transform::default(), Visibility::Hidden, NotShadowCaster, Terrain)).id()
    }

    /// A boat with nobody in it, lying at `c`: every other boat keeps off it.
    fn moor(&self, commands: &mut Commands, lake: &mut Lake, fit: Fit, c: P, heading: f32) {
        self.lay(commands, lake.level, fit, c, heading);
        lake.water.rocks.extend(fit.hull(c, heading));
    }

    fn lay(&self, commands: &mut Commands, level: f32, fit: Fit, c: P, heading: f32) {
        let at = Vec3::new(c[0], level, c[1]);
        let (root, parts, _) = self.spawn(commands, at, heading, fit, true);
        commands.entity(root).insert((Moored { at, heading, fit, rolling: 0.0 }, Shade { parts, cast: true }));
    }

    /// A figure seated on the thwart at `z` (and `x` across), facing the bow; a paddler gets a paddle too.
    fn seat(&self, commands: &mut Commands, root: Entity, figure: &Figure, people: &Cast, x: f32, z: f32) -> (Body, Vec3) {
        let body = Body::spawn(commands, figure, people);
        commands.entity(body.root).insert((ChildOf(root), Visibility::Inherited));
        (body, Vec3::new(x, FLOOR, z))
    }

    fn rig(&self, commands: &mut Commands, root: Entity, figure: &Figure, people: &Cast) -> Rig {
        let (mut body, seat) = self.seat(commands, root, figure, people, 0.0, STERN_SEAT);
        let paddle = commands.spawn((Mesh3d(self.paddle.clone()), MeshMaterial3d(self.paint.clone()), Transform::default(), ChildOf(root))).id();
        if let Some(m) = &self.crowd {
            body.reflect(commands, MeshMaterial3d(m.clone()));
        }
        self.mirror(commands, paddle, &self.paddle, Vec3::ZERO, &mut Vec::new());
        Rig { body, paddle, seat }
    }
}

/// On a new city: the lake as the boats know it, the moored rows and booths at each stand, boats scattered
/// offshore, the player's boat (waiting at the first stand) and the boatmen's.
#[allow(clippy::too_many_arguments)]
fn build(
    mut commands: Commands,
    streets: Res<Streets>,
    island: Option<Res<crate::landmarks::Island>>,
    ground: Option<Res<Ground>>,
    (people, wardrobe): (Option<Res<Cast>>, Res<figure::Wardrobe>),
    mut meshes: ResMut<Assets<Mesh>>,
    (mut materials, mut mirrors, looks): (ResMut<Assets<StandardMaterial>>, ResMut<Assets<MirrorMaterial>>, Res<Assets<figure::Looks>>),
    mut images: ResMut<Assets<Image>>,
    city: Option<Res<crate::city::City>>,
) {
    // The last city's boats went with its ground (they are all `Terrain`).
    commands.remove_resource::<Kit>();
    commands.remove_resource::<Lake>();
    commands.remove_resource::<Rowing>();
    commands.remove_resource::<Fleet>();
    commands.remove_resource::<Wake>();
    let (Some(ground), Some(people)) = (ground, people) else { return };
    let Some(Places { stands, names }) = PLACES.lock().unwrap_or_else(|e| e.into_inner()).take() else { return };
    let shore: Vec<P> = streets.lake.iter().map(|p| p.to_array()).collect();
    if shore.len() < 3 || stands.is_empty() {
        return;
    }
    let level = streets.level;
    let bed = crate::world::lake_bed(&ground.0, &shore, level); // boats keep to where the water shows
    let top = level - 0.3; // a hull draws 0.16 m, and rocks
    let mut open = Water::new(shore.clone(), Vec::new()).over(ground.0.clone(), bed.clone(), level, top);
    let ghats: Vec<Ghat> = stands.iter().map(|&s| Ghat::new(s, &shore)).collect();
    let jetty = island.as_ref().map(|island| {
        open.protect_island(&island.ring, island.jetty);
        island.jetty[1]
    });
    // From the foot of the ghat's steps, bow to the open water.
    let launches: Vec<(P, f32)> = ghats
        .iter()
        .map(|g| {
            let p = g.at(0.0, crate::ghat::BOWS + LENGTH / 2.0 + 0.5);
            let mut b = Boat::new(p.x, p.y, f32::atan2(-g.out.x, -g.out.y));
            for _ in 0..8 {
                open.keep(&mut b, &[]); // a curving shore
            }
            ([b.x, b.z], b.heading)
        })
        .collect();

    // Shared meshes and materials.
    let tier = crate::quality::now().level as usize;
    let paint_material = materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.55, ..default() });
    let cloth = materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.9, double_sided: true, cull_mode: None, ..default() });
    let lettering = names.map(|atlas| materials.add(StandardMaterial { alpha_mode: AlphaMode::Mask(0.5), ..crate::textures::signs(&mut images, Some(atlas)) }));
    let kit = Kit { // shared across all stands
        hulls: (0..PAINTS.len()).map(|k| meshes.add(hull(&PAINTS[k], k % 2 == 1, false).mesh())).collect(),
        names: (0..NAMES).map(|k| meshes.add(name_plates(k).mesh())).collect(),
        canopies: CANOPIES.iter().map(|c| meshes.add(canopy(*c, false).mesh())).collect(),
        rafts: RAFTS.iter().map(|p| meshes.add(raft(p, false).mesh())).collect(),
        images: Images {
            hulls: PAINTS.iter().map(|p| meshes.add(hull(p, false, true).mesh())).collect(),
            canopies: CANOPIES.iter().map(|c| meshes.add(canopy(*c, true).mesh())).collect(),
            rafts: RAFTS.iter().map(|p| meshes.add(raft(p, true).mesh())).collect(),
        },
        paddle: meshes.add(paddle().mesh()),
        paint: paint_material,
        cloth,
        lettering,
        mirror: (tier > 0).then(|| mirrors.add(MirrorMaterial {
            base: StandardMaterial { perceptual_roughness: 0.9, reflectance: 0.0, alpha_mode: AlphaMode::Blend, cull_mode: Some(Face::Front), ..default() },
            extension: Mirror { lake: Vec4::new(level, 0.0, 0.0, 0.0) },
        })),
        crowd: (tier > 0).then(|| mirrors.add(MirrorMaterial {
            // Not blended: an arm before the chest needs the depth to stay before it.
            base: StandardMaterial { base_color_texture: looks.get(&people.material).and_then(|m| m.base.base_color_texture.clone()), perceptual_roughness: 1.0, reflectance: 0.0, alpha_mode: AlphaMode::Mask(0.4), cull_mode: Some(Face::Front), ..default() },
            extension: Mirror { lake: Vec4::new(level, 0.24, 0.0, 0.0) },
        })),
        trail: meshes.add(trail()),
        foam: materials.add(StandardMaterial { perceptual_roughness: 0.6, alpha_mode: AlphaMode::Blend, ..default() }),
    };
    let scheme = |k: i32| PAINT_ODDS[(hash(k, 1, 61) * PAINT_ODDS.len() as f32) as usize % PAINT_ODDS.len()];
    let name = |k: i32| (hash(k, 2, 61) < 0.8).then_some((hash(k, 3, 61) * NAMES as f32) as usize % NAMES as usize);

    // The rows at each stand: bow to the shore, side by side, the middle slot left for the boat you take. At the
    // first, the ferry's berth (next-but-four) too, with room either side to turn in.
    let mut moored: Vec<(P, f32)> = Vec::new();
    let mut ferry_slot = None;
    let board = meshes.add(board().mesh());
    for (i, ghat) in ghats.iter().enumerate() {
        let n = ghat.out.to_array();
        let mut bows = Vec::new();
        // At the ghat the story starts from, a second row lies beyond the first.
        for (j, row) in (0..if i == STORY { 2 } else { 1 }).flat_map(|row| (-11i32..=11).map(move |j| (j, row))) {
            let sparse = i != STORY && j % 2 == 0; // the story never stands at the others
            if j == 0 || sparse || (row == 1 && j.abs() < 3) || (i == 0 && (-2..=7).contains(&j) && j != 5) {
                continue;
            }
            let k = i as i32 * 100 + j + row * 40;
            let q = ghat.at(j as f32 * 1.45 + row as f32 * 0.7, crate::ghat::BOWS + row as f32 * (LENGTH + 0.5) + hash(k, 5, 61) * 0.5);
            let c = [q.x + n[0] * LENGTH / 2.0, q.y + n[1] * LENGTH / 2.0];
            if (row == 1 && hash(k, 6, 61) < 0.25) || !open.wet([q.x, q.y]) || open.push(c, 0.62, &[]) != [0.0, 0.0] {
                continue;
            }
            if i == 0 && j == 5 {
                ferry_slot = Some((c, n));
                continue;
            }
            let turn = (hash(k, 4, 61) - 0.5) * 0.2;
            let heading = f32::atan2(n[0], n[1]) + turn;
            if row == 0 {
                bows.push(Vec2::from(c) - Vec2::new(heading.sin(), heading.cos()) * (HALF - 0.15));
            }
            moored.push((c, heading));
        }
        if let (Some(city), Some(mesh)) = (&city, ghat.build(&ground.0, level, &bows, i as i32).take()) {
            commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(city.surfaces().clone()), Terrain));
        }
        if let Some(m) = &kit.lettering {
            for (at, facing) in ghat.boards(&ground.0) {
                commands.spawn((Mesh3d(board.clone()), MeshMaterial3d(m.clone()), NotShadowCaster, Transform::from_translation(at).with_rotation(Quat::from_rotation_y(f32::atan2(-facing.x, -facing.y))), Terrain));
            }
        }
    }
    // A few tied up either side of the island ghat. Leave the jetty and ferry approach clear.
    if let Some(island) = island.as_ref() {
        let [base, tip] = island.jetty.map(Vec2::from);
        let out = (tip - base).normalize();
        for j in [-5, -4, -3, 3, 4, 5] {
            let p = base + out * 3.6 + Vec2::new(-out.y, out.x) * (j as f32 * 1.55);
            moored.push((p.to_array(), out.x.atan2(out.y)));
        }
    }
    let mut circles = open.rocks.clone();
    for (k, &(c, h)) in moored.iter().enumerate() {
        let k = k as i32;
        let canopy = (hash(k, 8, 61) < 0.12).then_some((hash(k, 9, 61) * CANOPIES.len() as f32) as usize % CANOPIES.len());
        let fit = Fit { scheme: scheme(k), name: name(k), canopy, raft: None };
        kit.lay(&mut commands, level, fit, c, h);
        circles.extend(fit.hull(c, h));
    }
    // The roofed boats that take a family across, lying off the story's ghat.
    if let Some(ghat) = ghats.get(STORY) {
        for (k, (s, x, turn)) in [(7.0, 27.0, 0.5f32), (31.0, 17.0, 1.2), (-9.0, 36.0, -0.7), (47.0, 26.0, 0.9)].into_iter().enumerate() {
            let c = ghat.q + ghat.along * s + ghat.out * x;
            if open.push(c.to_array(), 3.2, &[]) != [0.0, 0.0] {
                continue;
            }
            let (heading, fit) = (f32::atan2(ghat.out.x, ghat.out.y) + turn, Fit { raft: Some(k % 2), ..default() });
            kit.lay(&mut commands, level, fit, c.to_array(), heading);
            circles.extend(fit.hull(c.to_array(), heading));
        }
    }
    let water = Water::new(shore, circles).over(ground.0.clone(), bed, level, top);

    // Who's in the boats.
    // Passengers in life vests; boatmen in a shirt or sweater, as they paddle Phewa.
    let looks = |k: usize, jacket: bool, boatman: bool| {
        let mut d = figure::dress(k);
        d.pack = None;
        if boatman {
            d.cast = [figure::who::WORK_SHIRT, figure::who::SWEATER, figure::who::SHIRT][k % 3];
            d.top = [[0.82, 0.8, 0.72], [0.3, 0.27, 0.22], [0.55, 0.62, 0.7]][k % 3];
        }
        d.vest = jacket;
        d
    };
    // Some are dressed for the temple on the island.
    // Passengers never move a limb: each look seated is one mesh, drawn for every boat in one go.
    let tourists: Vec<Handle<Mesh>> = (0..6)
        .map(|k| {
            let f = figure::figure(&people, &looks(if k % 3 == 2 { figure::festive(k) } else { k * 3 + 1 }, true, false), &mut meshes);
            meshes.add(figure::still(&people, &f, &SITTING))
        })
        .collect();
    if let Some(ghat) = ghats.get(STORY) {
        for (k, at) in ghat.seats(&ground.0).into_iter().enumerate() {
            let turn = f32::atan2(-ghat.out.x, -ghat.out.y) + (hash(k as i32, 7, 61) - 0.5) * 0.5;
            commands.spawn((Mesh3d(tourists[(k * 2 + 1) % tourists.len()].clone()), MeshMaterial3d(people.material.clone()), Transform::from_translation(at).with_rotation(Quat::from_rotation_y(turn)), Terrain));
        }
    }
    let boatmen: Vec<Figure> = (0..3).map(|k| figure::figure(&people, &looks(k * 5 + 2, false, true), &mut meshes)).collect();
    let resting = boat::paddler(&Boat::new(0.0, 0.0, 0.0)).0;
    let mut stills = Vec::new();
    for f in &boatmen {
        stills.push(meshes.add(figure::still(&people, f, &resting)));
    }
    let mut me = wardrobe.mine.clone();
    (me.vest, me.pack) = (true, None);
    let me = figure::figure(&people, &me, &mut meshes);

    // The player's boat, waiting at the first stand until taken.
    let (p, h) = launches[0];
    let fit = Fit { scheme: 1, name: Some(0), ..default() };
    let (root, parts, plate) = kit.spawn(&mut commands, Vec3::new(p[0], level, p[1]), h, fit, false);
    let rig = kit.rig(&mut commands, root, &me, &people);
    let wake = kit.trail(&mut commands);
    commands.insert_resource(Rowing { boat: Boat::new(p[0], p[1], h), root, rig, fit, shell: parts.into_iter().chain(plate).collect(), afloat: false, trail: Some(wake) });

    // The boatmen: some wandering with tourists, and the ferry to Tal Barahi.
    let lake = Lake { water, level, stands, launches, jetties: jetty.into_iter().collect() };
    let mut fleet = Fleet { boats: Vec::new(), circles: Vec::with_capacity(26 * HULL.len()), others: Vec::with_capacity(26 * HULL.len()), splash: None };
    for k in 0..[8, 16, 26][tier] {
        let ferry = k == 0;
        let home = lake.launches[k as usize % lake.launches.len()].0; // boats are out from every stand
        let stops = match (ferry, ferry_slot, jetty) {
            (true, Some((slot, n)), Some(jetty)) => Some([(jetty, 6.0, 25.0), ([slot[0] + n[0] * 14.0, slot[1] + n[1] * 14.0], 5.0, 0.0), (slot, 2.0, 30.0)]),
            (true, ..) => continue,
            _ => None,
        };
        let start = match stops {
            Some(s) => (s[2].0, f32::atan2(s[2].0[0] - s[1].0[0], s[2].0[1] - s[1].0[1])), // bow out of its slot
            None => (wander(&lake, home, None, k * 7, 0), hash(k, 10, 61) * TAU),
        };
        let fit = Fit { scheme: scheme(k + 900), name: name(k + 900), canopy: (ferry || k % 3 == 1).then_some(k as usize % CANOPIES.len()), raft: None };
        let (root, mut casting, _) = kit.spawn(&mut commands, Vec3::new(start.0[0], level, start.0[1]), start.1, fit, true);
        let rig = kit.rig(&mut commands, root, &boatmen[k as usize % boatmen.len()], &people);
        let still = commands.spawn((Mesh3d(stills[k as usize % boatmen.len()].clone()), MeshMaterial3d(people.material.clone()), Transform::from_translation(rig.seat), Visibility::Hidden, ChildOf(root))).id();
        casting.extend(rig.body.meshes().iter().copied().chain([rig.paddle, still]));
        let riders = if ferry { 4 } else { (hash(k, 11, 61) * 4.4) as usize };
        kit.reflect(&mut commands, still, &stills[k as usize % boatmen.len()], Vec3::ZERO);
        for s in 0..riders {
            let (z, x) = (THWARTS[1 + s / 2] - 0.05, if riders - (s / 2) * 2 == 1 { 0.0 } else if s % 2 == 0 { -0.22 } else { 0.22 });
            let look = tourists[(k as usize * 3 + s) % tourists.len()].clone();
            kit.reflect(&mut commands, root, &look, Vec3::new(x, FLOOR, z));
            casting.push(commands.spawn((Mesh3d(look), MeshMaterial3d(people.material.clone()), Transform::from_xyz(x, FLOOR, z), ChildOf(root))).id());
        }
        commands.entity(root).insert(Shade { parts: casting, cast: true });
        let mut boat = Boat::new(start.0[0], start.0[1], start.1);
        boat.stroke = hash(k, 12, 61); // not all in step
        let mut d = Doonga { boat, root, rig, still, far: false, seed: k * 7, leg: 0, target: start.0, wait: 2.0 + 6.0 * hash(k, 13, 61), stops, home, fit, trail: kit.trail(&mut commands) };
        d.target = match stops {
            Some(s) => s[0].0,
            None => wander(&lake, home, Some(start.0), d.seed, 1),
        };
        fleet.boats.push(d);
    }

    // The wake: a pool of ripples.
    let ring = ripple_ring();
    let base = crate::textures::signs(&mut images, Some(ring));
    let fades = (0..6).map(|k| materials.add(StandardMaterial { base_color: Color::srgba(0.86, 0.9, 0.94, 0.095 * (1.0 - k as f32 / 6.0)), alpha_mode: AlphaMode::Blend, unlit: true, ..base.clone() })).collect::<Vec<_>>();
    let quad = meshes.add(Plane3d::default().mesh().size(1.0, 1.0));
    let pool = (0..RIPPLES).map(|_| commands.spawn((Mesh3d(quad.clone()), MeshMaterial3d(fades[0].clone()), Transform::default(), Visibility::Hidden, NotShadowCaster, Ripple { age: RIPPLE_LIFE, grow: 0.0, size: 0.0 }, Terrain)).id()).collect();
    commands.insert_resource(Wake { pool, next: 0, fades, since: 0.0, stroke: 0.0 });
    info!("boats: {} moored, {} paddled about, {} stands, jetty {:?}", moored.len(), fleet.boats.len(), lake.stands.len(), lake.jetties);
    commands.insert_resource(kit);
    commands.insert_resource(lake);
    commands.insert_resource(fleet);
}

// ---- Drawing --------------------------------------------------------------------------------------------------

/// A boat at `at` on the lake's surface facing `heading`, rocking (`boat::sway`).
fn afloat(at: Vec3, heading: f32, t: f32, phase: f32, b: Option<&Boat>) -> Transform {
    let (bob, pitch, roll) = boat::sway(t, phase, b);
    Transform::from_translation(at + Vec3::Y * bob).with_rotation(Quat::from_rotation_y(heading) * Quat::from_rotation_x(pitch) * Quat::from_rotation_z(roll))
}

fn place(b: &Boat, level: f32, t: f32, phase: f32) -> Transform {
    afloat(Vec3::new(b.x, level, b.z), b.heading, t, phase, Some(b))
}

/// Poses a paddler and their paddle for the boat's stroke.
fn paddle_rig(rig: &Rig, b: &Boat, parts: &mut Query<&mut Transform>) {
    let (pose, grip, tip) = boat::paddler(b);
    rig.body.pose(&pose, rig.seat, 0.0, parts);
    let (grip, tip) = (rig.seat + Vec3::from(grip), rig.seat + Vec3::from(tip));
    if let Ok(mut t) = parts.get_mut(rig.paddle) {
        *t = Transform::from_translation(grip).with_rotation(Quat::from_rotation_arc(Vec3::NEG_Y, (tip - grip).normalize_or(Vec3::NEG_Y)));
    }
}

#[allow(clippy::too_many_arguments)]
fn draw(
    mut commands: Commands,
    time: Res<Time>,
    player: Res<Player>,
    lake: Option<Res<Lake>>,
    rowing: Option<Res<Rowing>>,
    fleet: Option<ResMut<Fleet>>,
    wake: Option<ResMut<Wake>>,
    mut moored: Query<(Entity, &mut Moored)>,
    mut ripples: Query<(Entity, &mut Ripple, &mut MeshMaterial3d<StandardMaterial>)>,
    mut parts: Query<&mut Transform>,
    mut seen: Query<&mut Visibility>,
    mut shades: Query<(&mut Shade, &GlobalTransform)>,
    feet: Option<Res<Feet>>,
) {
    let (Some(lake), Some(rowing), Some(mut fleet), Some(mut wake)) = (lake, rowing, fleet, wake) else { return };
    let (t, dt) = (time.elapsed_secs(), time.delta_secs());
    let mut show = |e: Entity, on: bool| {
        if let Ok(mut v) = seen.get_mut(e) {
            v.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
        }
    };
    // Beyond these distances a boat's rocking and its boatman's arms are under a pixel or two: they keep still.
    let near = |x: f32, z: f32, reach: f32| (x - player.pos.x).hypot(z - player.pos.z) < reach;
    let aboard = player.vehicle == Vehicle::Boat;
    // The V behind a boat under way, longer and wider the faster it goes.
    let trail = |e: Entity, b: &Boat, on: bool, parts: &mut Query<&mut Transform>, show: &mut dyn FnMut(Entity, bool)| {
        let k = ((b.speed - 0.25) / 1.6).clamp(0.0, 1.0);
        let on = on && k > 0.02;
        show(e, on);
        if on && let Ok(mut tr) = parts.get_mut(e) {
            *tr = Transform::from_xyz(b.x, lake.level + 0.03, b.z).with_rotation(Quat::from_rotation_y(b.heading)).with_scale(Vec3::new(0.35 + 0.65 * k, 1.0, 0.45 + 0.55 * k));
        }
    };
    if let Some(e) = rowing.trail {
        trail(e, &rowing.boat, rowing.afloat, &mut parts, &mut show);
    }
    for d in &fleet.boats {
        trail(d.trail, &d.boat, near(d.boat.x, d.boat.z, 600.0), &mut parts, &mut show);
    }
    show(rowing.root, rowing.afloat);
    show(rowing.rig.body.root, aboard);
    show(rowing.rig.paddle, aboard);
    if rowing.afloat {
        if let Ok(mut tr) = parts.get_mut(rowing.root) {
            *tr = place(&rowing.boat, lake.level, t, 0.0);
        }
        if aboard {
            paddle_rig(&rowing.rig, &rowing.boat, &mut parts);
        }
    }
    for (k, d) in fleet.boats.iter_mut().enumerate() {
        if let Ok(mut tr) = parts.get_mut(d.root) {
            *tr = place(&d.boat, lake.level, t, k as f32 * 1.7);
        }
        // Far off, the boatman is one still mesh with the paddle at rest, not ten moving parts.
        let far = !near(d.boat.x, d.boat.z, PADDLING);
        if far != d.far {
            d.far = far;
            show(d.rig.body.root, !far);
            show(d.still, far);
            if far {
                paddle_rig(&d.rig, &Boat::new(0.0, 0.0, 0.0), &mut parts);
            }
        }
        if !far {
            paddle_rig(&d.rig, &d.boat, &mut parts);
        }
    }
    for (e, mut m) in &mut moored {
        if near(m.at.x, m.at.z, 120.0)
            && let Ok(mut tr) = parts.get_mut(e)
        {
            *tr = afloat(m.at, m.heading, t, m.at.x * 0.37 + m.at.z * 0.11, None);
            if m.rolling > 0.001 {
                tr.rotate_local_z(m.rolling * (4.5 * t).sin());
                m.rolling *= 1.0 - (1.2 * dt).min(1.0);
            }
        }
    }
    for (mut shade, at) in &mut shades {
        let cast = near(at.translation().x, at.translation().z, CASTING);
        if cast != shade.cast {
            shade.cast = cast;
            for &e in &shade.parts {
                if cast {
                    commands.entity(e).try_remove::<NotShadowCaster>();
                } else {
                    commands.entity(e).try_insert(NotShadowCaster);
                }
            }
        }
    }

    // The wake: rings dropped behind the stern while under way (spreading into a V), and a swirl where the
    // paddle leaves the water.
    let b = &rowing.boat;
    let mut splash = |at: Vec2, size: f32, grow: f32, wake: &mut Wake| {
        let e = wake.pool[wake.next];
        wake.next = (wake.next + 1) % wake.pool.len();
        if let Ok((_, mut r, _)) = ripples.get_mut(e) {
            *r = Ripple { age: 0.0, grow, size };
        }
        if let Ok(mut tr) = parts.get_mut(e) {
            tr.translation = Vec3::new(at.x, lake.level + 0.02, at.y);
        }
    };
    if let Some(at) = fleet.splash.take() {
        splash(Vec2::from(at), 0.7, 0.9, &mut wake);
        splash(Vec2::from(at), 0.3, 0.6, &mut wake);
    }
    if let Some(at) = feet.as_ref().and_then(|f| f.ripple()) && wake.since > 0.6 {
        wake.since = 0.0;
        splash(at, 0.5, 0.3, &mut wake);
    }
    if !aboard {
        wake.since += dt;
    } else {
        wake.since += dt;
        let f = Vec2::from(b.forward());
        if b.speed.abs() > 0.3 && wake.since > 0.75 / b.speed.abs().max(0.5) {
            wake.since = 0.0;
            splash(Vec2::new(b.x, b.z) - f * (LENGTH / 2.0 - 0.4) * b.speed.signum(), 0.8, 0.5, &mut wake);
        }
        if wake.stroke < boat::POWER && b.stroke >= boat::POWER {
            let (_, _, tip) = boat::paddler(b);
            let off = Quat::from_rotation_y(b.heading) * (rowing.rig.seat + Vec3::from(tip));
            splash(Vec2::new(b.x + off.x, b.z + off.z), 0.4, 0.35, &mut wake);
        }
        wake.stroke = b.stroke;
    }
    for (e, mut r, mut m) in &mut ripples {
        let live = r.age < RIPPLE_LIFE;
        if live {
            r.age += dt;
            let k = ((r.age / RIPPLE_LIFE * wake.fades.len() as f32) as usize).min(wake.fades.len() - 1);
            if m.0 != wake.fades[k] {
                m.0 = wake.fades[k].clone();
            }
            if let Ok(mut tr) = parts.get_mut(e) {
                tr.scale = Vec3::splat(r.size + r.grow * r.age * 2.0);
            }
        }
        show(e, r.age < RIPPLE_LIFE);
    }
}

// ---- Models ---------------------------------------------------------------------------------------------------

/// A model being built: faces with their own corners (so paint meets in clean lines) and smooth normals.
#[derive(Default)]
struct Mesher {
    pos: Vec<[f32; 3]>,
    nrm: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
}

fn lin(c: [f32; 3]) -> [f32; 4] {
    Color::srgb(c[0], c[1], c[2]).to_linear().to_f32_array()
}

fn shade(c: [f32; 3], k: f32) -> [f32; 3] {
    [c[0] * k, c[1] * k, c[2] * k]
}

impl Mesher {
    fn vert(&mut self, p: Vec3, n: Vec3, uv: Vec2, c: [f32; 3]) -> u32 {
        self.pos.push(p.to_array());
        self.nrm.push(n.to_array());
        self.uv.push(uv.to_array());
        self.col.push(lin(c));
        self.pos.len() as u32 - 1
    }

    /// A quad facing along its corners' normals, whichever way it was listed.
    fn quad(&mut self, p: [Vec3; 4], n: [Vec3; 4], uv: [Vec2; 4], c: [f32; 3]) {
        let face = (p[1] - p[0]).cross(p[2] - p[0]) + (p[2] - p[0]).cross(p[3] - p[0]);
        if face.length_squared() < 1e-12 {
            return;
        }
        let q = [0, 1, 2, 3].map(|k| self.vert(p[k], n[k], uv[k], c));
        let flip = face.dot(n[0] + n[1] + n[2] + n[3]) < 0.0;
        let t = if flip { [q[0], q[2], q[1], q[0], q[3], q[2]] } else { [q[0], q[1], q[2], q[0], q[2], q[3]] };
        self.idx.extend_from_slice(&t);
    }

    fn flat(&mut self, p: [Vec3; 4], n: Vec3, c: [f32; 3]) {
        self.quad(p, [n; 4], [Vec2::ZERO; 4], c);
    }

    /// A box round `centre` with half-extent vectors `x`, `y` and `z`.
    fn cuboid(&mut self, centre: Vec3, x: Vec3, y: Vec3, z: Vec3, c: [f32; 3]) {
        for (n, a, b) in [(x, y, z), (-x, y, z), (z, x, y), (-z, x, y), (y, x, z), (-y, x, z)] {
            let o = centre + n;
            self.flat([o - a - b, o + a - b, o + a + b, o - a + b], n.normalize(), shade(c, if n == -y { 0.6 } else { 1.0 }));
        }
    }

    /// A six-sided rod from `a` to `b`.
    fn rod(&mut self, a: Vec3, b: Vec3, r: f32, c: [f32; 3]) {
        let axis = (b - a).normalize();
        let u = axis.any_orthonormal_vector();
        let v = axis.cross(u);
        for k in 0..6 {
            let (t0, t1) = (k as f32 * TAU / 6.0, (k + 1) as f32 * TAU / 6.0);
            let (n0, n1) = (u * t0.cos() + v * t0.sin(), u * t1.cos() + v * t1.sin());
            self.quad([a + n0 * r, a + n1 * r, b + n1 * r, b + n0 * r], [n0, n1, n1, n0], [Vec2::ZERO; 4], c);
        }
    }

    /// An upright, in short lengths where the ripples must bend it.
    fn post(&mut self, a: Vec3, b: Vec3, r: f32, c: [f32; 3], bends: bool) {
        let n = if bends { 10 } else { 1 };
        for k in 0..n {
            self.rod(a.lerp(b, k as f32 / n as f32), a.lerp(b, (k + 1) as f32 / n as f32), r, c);
        }
    }

    /// A sheet of cloth facing `n`, with a back of its own for the water, whose image hides what faces away.
    fn sheet(&mut self, p: [Vec3; 4], n: Vec3, c: [f32; 3], backed: bool) {
        self.flat(p, n, c);
        if backed {
            self.flat(p, -n, shade(c, 0.7));
        }
    }

    fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nrm)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
            .with_inserted_indices(Indices::U32(self.idx))
    }
}

/// A smooth curve through `(u, value)` keys, level at the first (the boat's middle).
fn keys(u: f32, k: &[(f32, f32)]) -> f32 {
    let slope = |i: usize| match i {
        0 => 0.0,
        i if i + 1 < k.len() => (k[i + 1].1 - k[i - 1].1) / (k[i + 1].0 - k[i - 1].0),
        i => (k[i].1 - k[i - 1].1) / (k[i].0 - k[i - 1].0),
    };
    let i = k.windows(2).position(|w| u <= w[1].0).unwrap_or(k.len() - 2);
    let ((a, y0), (b, y1)) = (k[i], k[i + 1]);
    let (d, t) = (b - a, ((u - a) / (b - a)).clamp(0.0, 1.0));
    let (t2, t3) = (t * t, t * t * t);
    y0 * (2.0 * t3 - 3.0 * t2 + 1.0) + slope(i) * d * (t3 - 2.0 * t2 + t) + y1 * (3.0 * t2 - 2.0 * t3) + slope(i + 1) * d * (t3 - t2)
}

/// A doonga's cross-section `u` of the way from the middle (0) to either end (1): the gunwale's half-beam and
/// height, the bottom's height and the chine's half-width, metres from the waterline. Long and narrow, one unbroken
/// curve from end to end, the ends drawn to points that sweep up out of the water.
fn section(u: f32) -> (f32, f32, f32, f32) {
    let w = keys(u, &[(0.0, 0.6), (0.3, 0.575), (0.55, 0.485), (0.75, 0.34), (0.9, 0.16), (1.0, 0.012)]);
    let g = keys(u, &[(0.0, 0.36), (0.3, 0.375), (0.6, 0.44), (0.8, 0.54), (1.0, 0.70)]);
    let k = keys(u, &[(0.0, -0.17), (0.5, -0.15), (0.75, -0.08), (0.9, 0.09), (1.0, 0.40)]);
    let b = keys(u, &[(0.0, 0.40), (0.5, 0.33), (0.75, 0.18), (0.9, 0.05), (1.0, 0.0)]);
    (w.max(0.0), g, k, b.max(0.0))
}

/// Up the side from the chine (0) to the gunwale (1): where the paint changes.
const SIDE: [f32; 8] = [0.0, 0.12, 0.3, 0.5, 0.68, 0.76, 0.86, 1.0];

/// The outside of the hull at `u` and `t` of the way up its side: (x, y).
fn side_at(u: f32, t: f32) -> Vec2 {
    let (w, g, k, b) = section(u);
    Vec2::new(b + (w - b) * t.powf(0.8), k + 0.03 + (g - k - 0.03) * t)
}

/// The right half of the outside, bottom centre to gunwale. The second row up the side lies on the waterline, where the
/// tar under water ends.
fn outline(u: f32) -> [Vec2; 11] {
    let (_, g, k, b) = section(u);
    let mut o = [Vec2::ZERO; 11];
    (o[0], o[1], o[2]) = (Vec2::new(0.0, k), Vec2::new(b * 0.5, k), Vec2::new(b * 0.9, k + 0.01));
    let water = ((0.035 - k - 0.03) / (g - k - 0.03)).clamp(0.0, 0.9);
    for (j, t) in SIDE.iter().enumerate() {
        o[3 + j] = side_at(u, if j == 0 { 0.0 } else { water + (1.0 - water) * (t - SIDE[1]) / (1.0 - SIDE[1]) });
    }
    o
}

/// Where along the hull the stations are: close at the pointed ends, and on the paint's edges.
const STATIONS: [f32; 17] = [0.0, 0.1, 0.2, 0.3, 0.4, 0.48, 0.56, 0.64, 0.7, 0.76, 0.8, 0.84, 0.88, 0.92, 0.95, 0.975, 1.0];
const HALF: f32 = LENGTH / 2.0;
/// The ends are decked over from here (of the half-length) out.
const DECK: f32 = 0.84;

/// A doonga painted `p`, bow toward -z, the waterline at y 0: the hull outside and in, the gunwale capping,
/// small decks at both ends, floor boards and five thwarts; `jackets` leaves two life jackets on a seat.
/// As the water shows it (`image`) it is only what is seen from below.
fn hull(p: &Paint, jackets: bool, image: bool) -> Mesher {
    let mut m = Mesher::default();
    let zs: Vec<f32> = STATIONS.iter().rev().map(|u| -u * HALF).chain(STATIONS.iter().skip(1).map(|u| u * HALF)).collect();
    let rings: Vec<[Vec2; 11]> = zs.iter().map(|z| outline(z.abs() / HALF)).collect();
    let at = |k: usize, r: usize, s: f32| Vec3::new(rings[k][r].x * s, rings[k][r].y, zs[k]);
    // Smooth normals round each station (the right half; the left mirrors).
    let normal = |k: usize, r: usize| {
        let along = at((k + 1).min(zs.len() - 1), r, 1.0) - at(k.saturating_sub(1), r, 1.0);
        let around = at(k, (r + 1).min(10), 1.0) - if r == 0 { at(k, 1, -1.0) } else { at(k, r - 1, 1.0) };
        let mut n = around.cross(along).normalize_or(Vec3::Y);
        let mid = Vec3::new(0.0, (rings[k][0].y + rings[k][10].y) / 2.0, zs[k]);
        if n.dot(at(k, r, 1.0) - mid) < 0.0 {
            n = -n;
        }
        n
    };
    let mirror = |v: Vec3, s: f32| Vec3::new(v.x * s, v.y, v.z);
    for k in 0..zs.len() - 1 {
        let u = ((zs[k] + zs[k + 1]) / 2.0).abs() / HALF;
        for s in [1.0, -1.0] {
            for r in 0..10 {
                // Tarred to the waterline; the ends' undersides, clear of the water, are painted like the side.
                let colour = if r <= 3 && u < 0.86 {
                    [0.10, 0.09, 0.08]
                } else if r <= 3 {
                    shade(p.ends, 0.8)
                } else {
                    let t = (SIDE[r - 3] + SIDE[r - 2]) / 2.0;
                    if t > 0.86 {
                        p.cap
                    } else if (0.68..0.76).contains(&t) {
                        p.stripe
                    } else if u > 0.8 {
                        p.ends
                    } else {
                        p.hull
                    }
                };
                let c = [at(k, r, s), at(k + 1, r, s), at(k + 1, r + 1, s), at(k, r + 1, s)];
                let n = [normal(k, r), normal(k + 1, r), normal(k + 1, r + 1), normal(k, r + 1)].map(|n| mirror(n, s));
                m.quad(c, n, [Vec2::ZERO; 4], colour);
            }
        }
        if image {
            continue;
        }
        // Inside, the decks, the floor and the gunwale's cap.
        let (u0, u1) = (zs[k].abs() / HALF, zs[k + 1].abs() / HALF);
        let (g0, g1) = (section(u0).1, section(u1).1);
        let (w0, w1) = (section(u0).0, section(u1).0);
        if u.max(u0).max(u1) > DECK + 1e-3 {
            let deck = [Vec3::new(-w0, g0 - 0.004, zs[k]), Vec3::new(w0, g0 - 0.004, zs[k]), Vec3::new(w1, g1 - 0.004, zs[k + 1]), Vec3::new(-w1, g1 - 0.004, zs[k + 1])];
            m.flat(deck, Vec3::Y, p.cap);
            continue;
        }
        let floor_t = |u: f32| {
            let (_, g, k, _) = section(u);
            ((FLOOR - k - 0.03) / (g - k - 0.03)).clamp(0.0, 1.0)
        };
        let inner = |u: f32, i: usize| {
            let t0 = floor_t(u);
            let t = t0 + (1.0 - t0) * i as f32 / 5.0;
            let o = side_at(u, t);
            Vec2::new((o.x - 0.03).max(0.0), if i == 0 { FLOOR } else { o.y })
        };
        for s in [1.0, -1.0] {
            for i in 0..5 {
                let plank = if i % 2 == 0 { 1.0 } else { 0.86 };
                let q = [(u0, zs[k], i), (u1, zs[k + 1], i), (u1, zs[k + 1], i + 1), (u0, zs[k], i + 1)].map(|(u, z, i)| {
                    let v = inner(u, i);
                    Vec3::new(v.x * s, v.y, z)
                });
                let n = Vec3::new(-s, 0.35, 0.0).normalize();
                m.flat(q, n, shade(p.inside, plank));
            }
            let (a0, a1) = (side_at(u0, 1.0), side_at(u1, 1.0));
            let cap = [Vec3::new(a0.x * s, g0, zs[k]), Vec3::new(a1.x * s, g1, zs[k + 1]), Vec3::new((a1.x - 0.035) * s, g1, zs[k + 1]), Vec3::new((a0.x - 0.035) * s, g0, zs[k])];
            m.flat(cap, Vec3::Y, p.cap);
        }
        let (f0, f1) = (inner(u0, 0).x, inner(u1, 0).x);
        for (a, b, tone) in [(-1.0, -0.33, 0.7), (-0.33, 0.33, 0.78), (0.33, 1.0, 0.7)] {
            let q = [Vec3::new(f0 * a, FLOOR, zs[k]), Vec3::new(f0 * b, FLOOR, zs[k]), Vec3::new(f1 * b, FLOOR, zs[k + 1]), Vec3::new(f1 * a, FLOOR, zs[k + 1])];
            m.flat(q, Vec3::Y, shade(p.inside, tone));
        }
    }
    if image {
        return m;
    }
    // Upright painted ribs where the transverse frames meet the planking, close set as in the real boats.
    for i in -8..=8 {
        let z = i as f32 * 0.3;
        for side in [-1.0, 1.0] {
            let u = z.abs() / HALF;
            let a = side_at(u, 0.3);
            let b = side_at(u, 1.0);
            let rib = Vec3::new((b.x - a.x) * side, b.y - a.y, 0.0);
            let centre = Vec3::new((a.x - 0.042) * side, a.y, z) + rib * 0.5;
            m.cuboid(centre, Vec3::X * 0.018, rib * 0.5, Vec3::Z * 0.035, shade(p.inside, 0.75));
        }
    }
    for z in THWARTS {
        let half = side_at(z.abs() / HALF, 0.86).x - 0.04;
        m.cuboid(Vec3::new(0.0, FLOOR + 0.26, z), Vec3::X * half, Vec3::Y * 0.022, Vec3::Z * 0.1, p.seats);
    }
    if jackets {
        for (x, z) in [(-0.2, THWARTS[1]), (0.22, THWARTS[1] + 0.02)] {
            m.cuboid(Vec3::new(x, FLOOR + 0.31, z), Vec3::X * 0.17, Vec3::Y * 0.03, Vec3::Z * 0.12, LIFE_JACKET);
        }
    }
    m
}

/// The atlas cell `k`'s corners in texture space: (left, top) and (right, bottom).
fn cell(k: u32) -> (Vec2, Vec2) {
    let (c, r) = ((k % NAME_COLS) as f32, (k / NAME_COLS) as f32);
    let (w, h) = (1.0 / NAME_COLS as f32, 1.0 / NAME_ROWS as f32);
    (Vec2::new(c * w + 0.002, r * h + 0.004), Vec2::new((c + 1.0) * w - 0.002, (r + 1.0) * h - 0.004))
}

/// Name `k` painted on both sides near the bow, reading from the outside.
fn name_plates(k: u32) -> Mesher {
    let mut m = Mesher::default();
    let (lo, hi) = cell(k);
    let (z0, z1, y0, y1) = (-1.42, -0.42, 0.075, 0.232);
    let t_at = |u: f32, y: f32| {
        let (_, g, k, _) = section(u);
        (y - k - 0.03) / (g - k - 0.03)
    };
    for s in [1.0f32, -1.0] {
        let corner = |z: f32, y: f32| {
            let u = z.abs() / HALF;
            let x = side_at(u, t_at(u, y)).x + 0.015;
            Vec3::new(x * s, y, z)
        };
        let p = [corner(z1, y0), corner(z0, y0), corner(z0, y1), corner(z1, y1)];
        // From outside on the right, the bow (−z) is to the reader's right; on the left, to their left.
        let (ua, ub) = if s > 0.0 { (lo.x, hi.x) } else { (hi.x, lo.x) };
        let uv = [Vec2::new(ua, hi.y), Vec2::new(ub, hi.y), Vec2::new(ub, lo.y), Vec2::new(ua, lo.y)];
        let n = Vec3::new(s, -0.15, 0.0).normalize();
        m.quad(p, [n; 4], uv, [1.0; 3]);
    }
    m
}

/// A cloth canopy over the middle thwarts on four thin poles, with a short valance.
fn canopy(c: [f32; 3], image: bool) -> Mesher {
    let mut m = Mesher::default();
    let (x, z0, z1, top) = (0.47, THWARTS[1] - 0.1, THWARTS[3] + 0.1, FLOOR + 1.78);
    for (px, pz) in [(-x, z0), (x, z0), (-x, z1), (x, z1)] {
        m.post(Vec3::new(px, FLOOR + 0.26, pz), Vec3::new(px, top, pz), 0.018, [0.55, 0.55, 0.55], image);
    }
    let (rx, rz0, rz1) = (x + 0.12, z0 - 0.15, z1 + 0.15);
    m.sheet([Vec3::new(-rx, top, rz0), Vec3::new(rx, top, rz0), Vec3::new(rx, top, rz1), Vec3::new(-rx, top, rz1)], Vec3::Y, c, image);
    let fringe = shade(c, 0.85);
    for (a, b) in [((-rx, rz0), (rx, rz0)), ((rx, rz0), (rx, rz1)), ((rx, rz1), (-rx, rz1)), ((-rx, rz1), (-rx, rz0))] {
        let (a, b) = (Vec3::new(a.0, top, a.1), Vec3::new(b.0, top, b.1));
        let out = (b - a).cross(Vec3::Y).normalize();
        m.sheet([a, b, b - Vec3::Y * 0.14, a - Vec3::Y * 0.14], -out, fringe, image);
    }
    m
}

/// A wooden paddle hanging from its grip (the origin) down -y: a T-grip, the shaft, and a blade painted red.
fn paddle() -> Mesher {
    let mut m = Mesher::default();
    let wood = [0.55, 0.38, 0.22];
    m.rod(Vec3::new(-0.07, 0.0, 0.0), Vec3::new(0.07, 0.0, 0.0), 0.02, wood);
    m.rod(Vec3::ZERO, Vec3::new(0.0, -(PADDLE - 0.45), 0.0), 0.018, wood);
    let blade = [0.78, 0.2, 0.08];
    let (top, tip) = (-(PADDLE - 0.48), -PADDLE);
    let widths = [(top, 0.03), (top - 0.08, 0.075), (tip + 0.1, 0.08), (tip, 0.045)];
    for w in widths.windows(2) {
        let (a, b) = (w[0], w[1]);
        for s in [1.0, -1.0] {
            m.flat([Vec3::new(-a.1, a.0, 0.012 * s), Vec3::new(a.1, a.0, 0.012 * s), Vec3::new(b.1, b.0, 0.012 * s), Vec3::new(-b.1, b.0, 0.012 * s)], Vec3::Z * s, blade);
        }
    }
    m
}

/// Two doongas side by side under one deck and a pitched canvas roof on posts, benches along its rails.
fn raft(p: &Paint, image: bool) -> Mesher {
    const APART: f32 = 0.92;
    let mut m = Mesher::default();
    for x in [-APART, APART] {
        let h = hull(p, false, image);
        let first = m.pos.len() as u32;
        m.pos.extend(h.pos.iter().map(|v| [v[0] + x, v[1], v[2]]));
        m.nrm.extend(h.nrm);
        m.uv.extend(h.uv);
        m.col.extend(h.col);
        m.idx.extend(h.idx.iter().map(|i| i + first));
    }
    let (steel, plank, canvas) = ([0.22, 0.42, 0.62], [0.44, 0.33, 0.23], [0.13, 0.40, 0.66]);
    let (w, l, deck, eaves) = (1.5, 1.95, 0.52, 2.35);
    for k in 0..9 {
        let z = (k as f32 - 4.0) * l / 4.5;
        m.cuboid(Vec3::new(0.0, deck, z), Vec3::X * w, Vec3::Y * 0.022, Vec3::Z * (l / 4.5 - 0.012)*0.5, shade(plank, 0.8 + 0.3 * hash(k, 1, 62)));
    }
    for x in [-w, w] {
        for z in [-l, 0.0, l] {
            m.post(Vec3::new(x, deck, z), Vec3::new(x, eaves, z), 0.022, steel, image);
        }
        for y in [deck + 0.42, deck + 0.78, eaves] {
            m.rod(Vec3::new(x, y, -l), Vec3::new(x, y, l), 0.018, steel);
        }
        m.cuboid(Vec3::new(x * 0.83, deck + 0.4, 0.0), Vec3::X * 0.17, Vec3::Y * 0.02, Vec3::Z * (l - 0.1), p.seats);
        // The roof's slope on this side and the scalloped edge that hangs from it.
        let (r, e, z) = (Vec3::new(0.0, eaves + 0.42, 0.0), Vec3::new(x * 1.16, eaves - 0.04, 0.0), Vec3::Z * (l + 0.35));
        m.sheet([r - z, r + z, e + z, e - z], Vec3::new(x, 4.0, 0.0).normalize(), canvas, image);
        m.sheet([e - z, e + z, e + z - Vec3::Y * 0.17, e - z - Vec3::Y * 0.17], Vec3::X * x.signum(), p.ends, image);
    }
    m.rod(Vec3::new(0.0, eaves + 0.4, -l - 0.3), Vec3::new(0.0, eaves + 0.4, l + 0.3), 0.02, steel);
    for z in [-l, l] {
        m.rod(Vec3::new(-w, eaves, z), Vec3::new(0.0, eaves + 0.4, z), 0.018, steel);
        m.rod(Vec3::new(w, eaves, z), Vec3::new(0.0, eaves + 0.4, z), 0.018, steel);
    }
    m
}

/// What a boat under way draws on the lake, its middle at the origin and its bow toward -z: a crest down each side of a
/// narrow V, short waves across between them, and the stern's smooth broken water, all fading out behind.
fn trail() -> Mesh {
    const ALONG: usize = 72;
    const ACROSS: usize = 32;
    const REACH: f32 = 17.0;
    let mut m = Mesher::default();
    let (mut pos, mut col, mut idx) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..=ALONG {
        let s = i as f32 / ALONG as f32 * REACH; // metres behind the bow
        for j in 0..=ACROSS {
            let q = (j as f32 / ACROSS as f32 * 2.0 - 1.0) * 1.25; // 1: on the crest
            let half = 0.16 + 0.34 * s.min(1.6) + 0.17 * (s - 1.6).max(0.0);
            let fade = (1.0 - s / REACH).powf(1.4) * (s / 0.5).min(1.0);
            let edge = ((1.25 - q.abs()) / 0.2).clamp(0.0, 1.0);
            let crest = (-((q.abs() - 1.0) / (0.09 + 0.1 / (1.0 + s))).powi(2)).exp() * (0.74 + 0.26 * (s * 5.1 + q * 0.9).sin() * (s * 1.7 + 0.6).cos());
            let ribs = (1.0 - q.abs()).max(0.0) * (0.5 + 0.5 * (s * 4.1 + q * q * 2.4 + (s * 1.3).sin()).sin()).powi(2) * (s - LENGTH).clamp(0.0, 1.0);
            let churn = (-(q * half / 0.34).powi(2)).exp() * (s - LENGTH + 0.6).clamp(0.0, 1.0) * (-(s - LENGTH) / 3.2).exp() * (0.7 + 0.3 * hash(i as i32, j as i32, 63));
            pos.push([q * half, 0.0, s - HALF]);
            col.push([1.0, 1.0, 1.0, (fade * edge * (0.30 * crest + 0.12 * ribs + 0.42 * churn)).clamp(0.0, 0.6)]);
            if i > 0 && j > 0 {
                let (d, w) = ((i * (ACROSS + 1) + j) as u32, ACROSS as u32 + 1);
                idx.extend([d - w - 1, d - 1, d, d - w - 1, d, d - w]);
            }
        }
    }
    (m.nrm, m.uv) = (vec![[0.0, 1.0, 0.0]; pos.len()], vec![[0.0; 2]; pos.len()]);
    (m.pos, m.col, m.idx) = (pos, col, idx);
    m.mesh()
}

/// A ghat's board (atlas cell `BOOTH_BOARD`), facing -z from its middle.
fn board() -> Mesher {
    let mut m = Mesher::default();
    let (lo, hi) = cell(BOOTH_BOARD);
    let (x, y) = (1.1, 0.246);
    let p = [Vec3::new(-x, -y, 0.0), Vec3::new(x, -y, 0.0), Vec3::new(x, y, 0.0), Vec3::new(-x, y, 0.0)];
    m.quad(p, [Vec3::NEG_Z; 4], [Vec2::new(hi.x, hi.y), Vec2::new(lo.x, hi.y), Vec2::new(lo.x, lo.y), Vec2::new(hi.x, lo.y)], [1.0; 3]);
    m
}

/// A soft ring for the wake, as RGBA bytes for `textures::signs`.
fn ripple_ring() -> (Vec<u8>, u32, u32) {
    const S: u32 = 64;
    let mut px = Vec::with_capacity((S * S * 4) as usize);
    for y in 0..S {
        for x in 0..S {
            let d = Vec2::new(x as f32 + 0.5, y as f32 + 0.5).distance(Vec2::splat(S as f32 / 2.0)) / (S as f32 / 2.0);
            let a = (-((d - 0.8) / 0.08).powi(2)).exp() + 0.15 * (-((d - 0.62) / 0.06).powi(2)).exp();
            px.extend_from_slice(&[255, 255, 255, (a.min(1.0) * 255.0) as u8]);
        }
    }
    (px, S, S)
}
