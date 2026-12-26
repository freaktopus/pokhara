//! Every vehicle on wheels: what they look like, how their parts move, and the ones parked along the shops.
//!
//! Models are built at startup by the `saptara-rides` crate (two-wheelers in `two.rs` and `street.rs`, the rest in `four.rs`, `electric.rs` and `sights.rs`), thinned
//! into levels of detail, and all share one material (`rides.wesl`): an atlas painted by `paint.rs`, with the
//! paint, stripe, plate and lit lamps of each vehicle in its `MeshTag` (`Look`). So vehicles of one kind draw
//! together whatever their colour. `Lamps` dims or brightens every lamp at once.

use std::collections::HashMap;
use std::f32::consts::{PI, TAU};
use std::sync::Mutex;

use bevy::asset::{RenderAssetUsages, uuid_handle};
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, MeshTag, PrimitiveTopology};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use saptara_rides::forge::Forge;
use saptara_rides::{electric, four, paint, sights, street, thin, two};
use saptara_sim::scooter::{self, Build, Scooter, WHEEL};
use saptara_sim::seed::hash;
use saptara_sim::traffic::Class;

use crate::vehicles::{BrakeLight, CAR, CarBody, Garage, SCOOTER};
use crate::{Input, Player, Rider, ScooterBody, Vehicle};

pub fn plugin(app: &mut App) {
    let _ = app.world_mut().resource_mut::<Assets<bevy::shader::Shader>>().insert(SHADER.id(), bevy::shader::Shader::from_wesl(include_str!("rides.wesl"), "embedded://saptara_game/rides.wesl"));
    app.add_plugins(MaterialPlugin::<Finish>::default())
        .init_resource::<Lamps>()
        .init_resource::<Level>()
        .init_resource::<Choice>()
        .init_resource::<Row>();
    let world = app.world_mut();
    let rides = world.resource_scope(|world, mut meshes: Mut<Assets<Mesh>>| {
        world.resource_scope(|world, mut images: Mut<Assets<Image>>| {
            world.resource_scope(|world, mut finishes: Mut<Assets<Finish>>| Rides::new(&mut meshes, &mut images, &mut finishes, &mut world.resource_mut::<Assets<StandardMaterial>>()))
        })
    });
    world.insert_resource(rides);
    app.add_systems(Startup, (outfit.after(crate::setup).after(crate::vehicles::spawn_models), spawn_row)).add_systems(Update, (light, (choose, outfit.run_if(resource_changed::<Choice>), roll).chain(), show_row));
}

/// How brightly lamps burn, 0 (broad daylight) to 1 (night): headlamps, tail and brake lamps, taxi signs and the
/// light inside vehicles, all of them. The sky sets it.
#[derive(Resource)]
pub struct Lamps(pub f32);

impl Default for Lamps {
    fn default() -> Self {
        Lamps(0.12)
    }
}

/// How much vehicles may cost, 0 low to 2 high (the default): how far detail reaches, how many stand parked and
/// whether they have contact shadows.
#[derive(Resource)]
pub struct Level(pub u8);

impl Default for Level {
    fn default() -> Self {
        Level(2)
    }
}

impl Level {
    /// The level of detail at `d` metres, kept a little past each edge if it `was` finer, so nothing flickers there.
    pub fn detail(&self, d: f32, was: usize) -> usize {
        let k = [0.4, 0.7, 1.0][self.0.min(2) as usize];
        NEAR.iter().enumerate().take_while(|(i, edge)| d > (**edge + if was <= *i { 2.0 } else { 0.0 }) * k).count()
    }

    pub fn contact_shadows(&self) -> bool {
        self.0 > 0
    }
}

/// What the player rides and drives, from the page's `choose_ride`.
#[derive(Resource)]
pub(crate) struct Choice {
    pub(crate) bike: Kind,
    pub(crate) car: Kind,
    /// Their own two, and how the bike and the car they have now are painted when those are somebody else's.
    own: [Kind; 2],
    coats: [Option<Look>; 2],
}

impl Default for Choice {
    fn default() -> Self {
        Choice { bike: BIKES[0], car: CARS[0], own: [BIKES[0], CARS[0]], coats: [None; 2] }
    }
}

impl Choice {
    /// The player takes a `kind` painted like this off the street.
    pub(crate) fn take(&mut self, kind: Kind, look: Look) {
        let two = kind.bike().is_some();
        *if two { &mut self.bike } else { &mut self.car } = kind;
        self.coats[!two as usize] = Some(look);
    }

    /// Back to their own bike, or car. Whether they had another.
    pub(crate) fn own_again(&mut self, car: bool) -> bool {
        *if car { &mut self.car } else { &mut self.bike } = self.own[car as usize];
        self.coats[car as usize].take().is_some()
    }

    /// Whether they ride a bike that isn't their own.
    pub(crate) fn taken(&self) -> bool {
        self.coats[0].is_some()
    }

    /// The paint of the bike or the car they have now.
    pub(crate) fn look(&self, car: bool) -> Look {
        self.coats[car as usize].unwrap_or_else(|| own_look(if car { self.car } else { self.bike }))
    }

    /// How the chosen two-wheeler rides.
    pub(crate) fn build(&self) -> &'static Build {
        match self.bike {
            Kind::Commuter => &scooter::COMMUTER,
            Kind::Classic => &scooter::CLASSIC,
            Kind::Roadster => &scooter::ROADSTER,
            Kind::Naked => &scooter::NAKED,
            _ => &scooter::SCOOTER,
        }
    }
}

/// The machines to choose from, in the page's order (src/core/garage.ts).
const BIKES: [Kind; 5] = [Kind::Scooter, Kind::Classic, Kind::Roadster, Kind::Commuter, Kind::Naked];
const CARS: [Kind; 5] = [Kind::Hatch, Kind::Crossover, Kind::Compact, Kind::Coupe, Kind::Tourer];

fn choose(mut choice: ResMut<Choice>) {
    if let Some([bike, car]) = crate::inbox().ride.take()
        && let (Some(&bike), Some(&car)) = (BIKES.get(bike as usize), CARS.get(car as usize))
        && [bike, car] != choice.own
    {
        *choice = Choice { bike, car, own: [bike, car], coats: [None; 2] };
    }
}

/// Where each level of detail gives way to the next, metres, and what share of the triangles each farther level
/// keeps, percent.
const NEAR: [f32; LODS - 1] = [9.0, 26.0, 60.0];
const KEPT: [usize; LODS - 1] = [28, 9, 3];
pub const LODS: usize = 4;

const SHADER: Handle<bevy::shader::Shader> = uuid_handle!("7d0c4a52-1b1e-4e0f-9a37-5b7f2c96e3a1");

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct Coat {
    #[uniform(100)]
    lamps: Vec4,
}

impl MaterialExtension for Coat {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

pub type Finish = ExtendedMaterial<StandardMaterial, Coat>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Scooter,
    Commuter,
    Classic,
    Hatch,
    Taxi,
    Microbus,
    Minibus,
    Tempo,
    Roadster,
    Naked,
    Crossover,
    Compact,
    CityBus,
    Tipper,
    Coupe,
    Tourer,
}

pub(crate) const KINDS: [Kind; 16] = [Kind::Scooter, Kind::Commuter, Kind::Classic, Kind::Hatch, Kind::Taxi, Kind::Microbus, Kind::Minibus, Kind::Tempo, Kind::Roadster, Kind::Naked, Kind::Crossover, Kind::Compact, Kind::CityBus, Kind::Tipper, Kind::Coupe, Kind::Tourer];

enum Plan {
    Two(&'static two::Bike),
    Four(&'static four::Car),
}

impl Kind {
    fn plan(self) -> Plan {
        match self {
            Kind::Scooter => Plan::Two(&two::SCOOTER),
            Kind::Commuter => Plan::Two(&two::COMMUTER),
            Kind::Classic => Plan::Two(&two::CLASSIC),
            Kind::Hatch => Plan::Four(&four::HATCH),
            Kind::Taxi => Plan::Four(&four::TAXI),
            Kind::Microbus => Plan::Four(&four::MICROBUS),
            Kind::Minibus => Plan::Four(&four::MINIBUS),
            Kind::Tempo => Plan::Four(&four::TEMPO),
            Kind::Roadster => Plan::Two(&street::ROADSTER),
            Kind::Naked => Plan::Two(&street::NAKED),
            Kind::Crossover => Plan::Four(&electric::CROSSOVER),
            Kind::Compact => Plan::Four(&electric::COMPACT),
            Kind::CityBus => Plan::Four(&sights::CITY_BUS),
            Kind::Tipper => Plan::Four(&sights::TIPPER),
            Kind::Coupe => Plan::Four(&sights::COUPE),
            Kind::Tourer => Plan::Four(&sights::TOURER),
        }
    }

    /// How it is built, if on two wheels.
    pub(crate) fn bike(self) -> Option<&'static two::Bike> {
        match self.plan() {
            Plan::Two(b) => Some(b),
            Plan::Four(_) => None,
        }
    }

    /// What it is in a crash and to the traffic: its size and weight.
    pub(crate) fn class(self) -> Class {
        match self {
            Kind::Scooter => Class::Scooter,
            Kind::Commuter | Kind::Classic | Kind::Roadster | Kind::Naked => Class::Motorbike,
            Kind::Hatch | Kind::Crossover | Kind::Compact | Kind::Coupe | Kind::Tourer => Class::Hatchback,
            Kind::Taxi => Class::Taxi,
            Kind::Microbus => Class::Microbus,
            Kind::Minibus => Class::Minibus,
            Kind::Tempo => Class::Tempo,
            Kind::CityBus => Class::CityBus,
            Kind::Tipper => Class::Tipper,
        }
    }

    /// It as circles for house walls and feet: offset along its heading and radius, metres, the nose first.
    pub(crate) fn hull(self) -> &'static [(f32, f32)] {
        match self.class() {
            Class::Scooter | Class::Motorbike => &SCOOTER,
            Class::Hatchback | Class::Taxi | Class::Tempo => &CAR,
            Class::Microbus => &[(1.4, 0.92), (0.0, 0.92), (-1.4, 0.92)],
            Class::Minibus => &[(2.45, 1.12), (0.8, 1.12), (-0.8, 1.12), (-2.45, 1.12)],
            Class::Tipper => &[(1.8, 1.22), (0.0, 1.22), (-1.8, 1.22)],
            Class::CityBus => &[(3.25, 1.27), (1.1, 1.27), (-1.1, 1.27), (-3.25, 1.27)],
        }
    }

    /// Which of the page's cars it sounds like.
    pub(crate) fn voice(self) -> usize {
        CARS.iter().position(|&c| c == self).unwrap_or(0)
    }

    /// Its contact shadow's width and length, metres.
    fn footprint(self) -> Vec2 {
        match self {
            Kind::Scooter | Kind::Commuter | Kind::Classic | Kind::Roadster | Kind::Naked => Vec2::new(0.62, 2.1),
            Kind::Hatch | Kind::Taxi => Vec2::new(1.95, 3.9),
            Kind::Crossover => Vec2::new(2.35, 5.0),
            Kind::Compact => Vec2::new(2.25, 4.6),
            Kind::Microbus => Vec2::new(2.2, 5.3),
            Kind::Minibus => Vec2::new(2.8, 8.0),
            Kind::Tempo => Vec2::new(1.8, 3.7),
            Kind::CityBus => Vec2::new(3.1, 9.9),
            Kind::Tipper => Vec2::new(2.9, 6.6),
            Kind::Coupe => Vec2::new(2.3, 5.0),
            Kind::Tourer => Vec2::new(2.4, 5.2),
        }
    }

    /// How vehicle `i` of this kind is painted: the colours seen on Pokhara's streets, a little faded.
    pub fn look(self, i: i32) -> Look {
        let pick = |k: i32, n: usize| (hash(i, k, 4_611) * n as f32) as usize % n;
        let of = |list: &[([f32; 3], bool)]| list[pick(1, list.len())];
        let (paint, metallic) = match self {
            Kind::Scooter => of(&[([0.50, 0.07, 0.09], false), ([0.80, 0.79, 0.75], false), ([0.10, 0.10, 0.11], false), ([0.36, 0.37, 0.39], true), ([0.15, 0.22, 0.36], true), ([0.42, 0.56, 0.58], false), ([0.62, 0.47, 0.16], false)]),
            Kind::Commuter => of(&[([0.07, 0.07, 0.08], false), ([0.07, 0.07, 0.08], false), ([0.46, 0.06, 0.07], false), ([0.10, 0.15, 0.32], false), ([0.38, 0.39, 0.41], true), ([0.74, 0.74, 0.71], false)]),
            Kind::Classic => of(&[([0.06, 0.06, 0.065], false), ([0.30, 0.05, 0.06], false), ([0.24, 0.27, 0.19], false), ([0.34, 0.35, 0.37], true), ([0.13, 0.19, 0.30], false)]),
            Kind::Roadster => of(&[([0.58, 0.05, 0.07], false), ([0.09, 0.09, 0.10], false), ([0.13, 0.20, 0.36], false), ([0.70, 0.70, 0.67], false)]),
            Kind::Naked => of(&[([0.86, 0.86, 0.84], false), ([0.08, 0.08, 0.085], false), ([0.93, 0.36, 0.08], false)]),
            Kind::Crossover => of(&[([0.16, 0.52, 0.66], true), ([0.84, 0.85, 0.85], false), ([0.33, 0.35, 0.38], true), ([0.09, 0.09, 0.10], false), ([0.58, 0.60, 0.62], true)]),
            Kind::Compact => of(&[([0.86, 0.80, 0.80], false), ([0.52, 0.66, 0.72], false), ([0.40, 0.42, 0.45], true), ([0.84, 0.85, 0.84], false), ([0.62, 0.44, 0.46], false)]),
            Kind::Hatch => of(&[([0.82, 0.82, 0.79], false), ([0.58, 0.59, 0.60], true), ([0.46, 0.06, 0.07], false), ([0.24, 0.25, 0.27], true), ([0.13, 0.19, 0.32], true), ([0.47, 0.42, 0.35], true)]),
            Kind::Taxi | Kind::Microbus => ([0.83, 0.83, 0.80], false),
            Kind::Minibus => of(&[([0.44, 0.10, 0.09], false), ([0.13, 0.25, 0.45], false), ([0.12, 0.34, 0.22], false), ([0.80, 0.78, 0.70], false)]),
            Kind::Tempo => of(&[([0.16, 0.37, 0.24], false), ([0.14, 0.27, 0.46], false), ([0.80, 0.78, 0.71], false)]),
            Kind::CityBus => of(&[([0.86, 0.87, 0.86], false), ([0.16, 0.48, 0.30], false), ([0.18, 0.40, 0.66], false)]),
            Kind::Tipper => of(&[([0.90, 0.58, 0.10], false), ([0.74, 0.16, 0.11], false), ([0.16, 0.36, 0.62], false), ([0.84, 0.82, 0.74], false)]),
            Kind::Coupe => ([0.78, 0.80, 0.82], true),
            Kind::Tourer => ([0.10, 0.30, 0.24], true),
        };
        let stripe = match self {
            Kind::Microbus => [4, 3, 6, 7][pick(2, 4)],
            Kind::Minibus => [5, 0, 3][pick(2, 3)],
            Kind::CityBus => [6, 4, 0][pick(2, 3)],
            Kind::Tipper => [4, 3, 6][pick(2, 3)],
            Kind::Tempo => [0, 5, 3][pick(2, 3)],
            _ => [2, 0, 7, 1][pick(2, 4)],
        };
        Look::new(paint, stripe, pick(3, 8) as u32, metallic)
    }
}

/// One vehicle's paint, stripe, plate and lamps, packed for `rides.wesl`.
#[derive(Clone, Copy, PartialEq)]
pub struct Look(u32);

impl Look {
    fn new(paint: [f32; 3], stripe: u32, plate: u32, metallic: bool) -> Self {
        let [r, g, b] = paint.map(|c| (c * 63.0).round() as u32);
        Look(r | g << 6 | b << 12 | stripe << 18 | plate << 21 | (metallic as u32) << 24)
    }

    /// Its tag with the engine `running` (lamps on) and the rider `braking`.
    pub fn tag(self, running: bool, braking: bool) -> MeshTag {
        MeshTag::new(self.0 | (braking as u32) << 25 | (running as u32) << 26)
    }
}

pub struct Wheel {
    pub mesh: Handle<Mesh>,
    pub at: Vec3,
    pub radius: f32,
    /// Turned so its outer face looks outward.
    pub rest: Quat,
}

pub struct Model {
    /// Finest first; the finest is without its wheels, which turn.
    pub lods: [Handle<Mesh>; LODS],
    pub wheels: Vec<Wheel>,
    /// Two-wheelers: on its stand with the bars turned, for the two finest levels (farther it doesn't show).
    parked: Option<[Handle<Mesh>; 2]>,
    /// Two-wheelers, for the player's: body, front and stand apart.
    apart: Option<[Handle<Mesh>; 3]>,
}

#[derive(Resource)]
pub struct Rides {
    pub finish: Handle<Finish>,
    models: Vec<Model>,
    /// The hatchback's third brake lamp.
    stop_lamp: Handle<Mesh>,
    contact: (Handle<Mesh>, Handle<StandardMaterial>),
}

impl Rides {
    fn new(meshes: &mut Assets<Mesh>, images: &mut Assets<Image>, finishes: &mut Assets<Finish>, materials: &mut Assets<StandardMaterial>) -> Self {
        let start = bevy::platform::time::Instant::now();
        let atlas = images.add(crate::textures::mipmapped(paint::atlas(), paint::W as u32, paint::H as u32));
        let finish = finishes.add(Finish {
            // Sheets are one-sided metal and plastic seen from both sides.
            base: StandardMaterial { base_color_texture: Some(atlas), perceptual_roughness: 1.0, metallic: 0.0, double_sided: true, cull_mode: None, ..default() },
            extension: Coat { lamps: Vec4::ZERO },
        });
        let mut add = |f: &Forge| meshes.add(mesh(f));
        let farther = |whole: &Forge| thin::thin(whole, &KEPT.map(|k| whole.idx.len() / 3 * k / 100));
        let models = KINDS
            .iter()
            .map(|kind| match kind.plan() {
                Plan::Two(b) => {
                    let p = b.parts(1.0);
                    let mut lods = farther(&b.whole(&p, false));
                    let mut body = p.body.clone();
                    body.add(&p.front, Vec3::ZERO, Quat::IDENTITY);
                    lods.insert(0, body);
                    let stood = b.whole(&p, true);
                    let parked = Some([add(&stood), add(&thin::thin(&stood, &[stood.idx.len() / 3 * KEPT[0] / 100])[0])]);
                    let wheels = [0, 1].map(|k| Wheel { mesh: add(&p.wheels[k]), at: Vec3::new(0.0, b.wheels[k].2, b.wheels[k].1), radius: b.wheels[k].2, rest: Quat::IDENTITY }).into();
                    let apart = BIKES.contains(kind).then(|| [&p.body, &p.front, &p.stand].map(&mut add));
                    Model { lods: std::array::from_fn(|k| add(&lods[k])), wheels, parked, apart }
                }
                Plan::Four(c) => {
                    let p = c.parts(1.0);
                    let lods = farther(&c.whole(&p));
                    let one = add(&p[1]);
                    let wheels = c.wheels.iter().map(|&(x, z, radius)| Wheel { mesh: one.clone(), at: Vec3::new(x, radius, z), radius, rest: four::outward(x) }).collect();
                    Model { lods: [add(&p[0]), add(&lods[0]), add(&lods[1]), add(&lods[2])], wheels, parked: None, apart: None }
                }
            })
            .collect();
        let mut lamp = [Forge::of(1.0, four::stop_lamp)];
        Forge::settle(&mut lamp, &[], 0.0);
        let stop_lamp = add(&lamp[0]);
        // The dark a vehicle keeps under itself, deepest in the middle: a soft square, stretched to each.
        const S: usize = 64;
        let soft: Vec<u8> = (0..S * S)
            .flat_map(|k| {
                let p = Vec2::new((k % S) as f32 + 0.5, (k / S) as f32 + 0.5) / S as f32 * 2.0 - 1.0;
                let d = (1.0 - p.x.abs().powi(3)) * (1.0 - p.y.abs().powi(6));
                [0, 0, 0, (d.clamp(0.0, 1.0).powf(1.4) * 205.0) as u8]
            })
            .collect();
        let contact = (
            meshes.add(Plane3d::new(Vec3::Y, Vec2::splat(0.5))),
            materials.add(StandardMaterial { base_color_texture: Some(images.add(crate::textures::mipmapped(soft, S as u32, S as u32))), alpha_mode: AlphaMode::Blend, unlit: true, depth_bias: 40.0, ..default() }),
        );
        info!("rides: built in {:?}", start.elapsed());
        Rides { finish, models, stop_lamp, contact }
    }

    /// A machine left standing, at this level of detail: a two-wheeler on its stand, a car from afar with its wheels.
    pub(crate) fn stood(&self, kind: Kind, detail: usize) -> &Handle<Mesh> {
        let m = self.model(kind);
        match &m.parked {
            Some(p) if detail < 2 => &p[detail],
            _ => &m.lods[detail.min(LODS - 1)],
        }
    }

    pub fn model(&self, kind: Kind) -> &Model {
        &self.models[kind as usize]
    }

    /// The soft dark under a vehicle, to spawn as its child.
    pub fn contact(&self, kind: Kind) -> impl Bundle + use<> {
        let s = kind.footprint();
        (Mesh3d(self.contact.0.clone()), MeshMaterial3d(self.contact.1.clone()), Transform::from_xyz(0.0, 0.025, 0.0).with_scale(Vec3::new(s.x, 1.0, s.y)), NotShadowCaster)
    }
}

fn mesh(f: &Forge) -> Mesh {
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, f.pos.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, f.nrm.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, f.uv.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, f.col.clone())
        .with_inserted_indices(Indices::U32(f.idx.clone()))
}

fn light(lamps: Res<Lamps>, rides: Res<Rides>, mut finishes: ResMut<Assets<Finish>>) {
    if lamps.is_changed()
        && let Some(mut f) = finishes.get_mut(&rides.finish)
    {
        let k = lamps.0.clamp(0.0, 1.0);
        // On screen: a glint by day, a glare at night.
        f.extension.lamps = Vec4::new(0.6 + 14.0 * k, 0.25 + 2.6 * k, 2.6 + 4.0 * k, 0.5 * k * k);
    }
}

// ---- Vehicles people drive: the player's scooter and car, and other players' copies of them (avatars.rs) ----

/// On a driven vehicle's root: how it moved, from which its parts' motion (and its rider's, figure.rs) follows.
#[derive(Component)]
pub(crate) struct Motion {
    pub(crate) kind: Kind,
    look: Look,
    was: Vec3,
    heading: f32,
    at: f32,
    speed: f32,
    /// How far its front and rear wheels have rolled, metres; the front wheel's angle; on its springs, the body's
    /// nose-up pitch and lean, radians, and how far it rides above where it rests, metres; the air under the wheels.
    rolled: [f32; 2],
    pub(crate) steer: f32,
    pitch: f32,
    sway: f32,
    heave: f32,
    air: f32,
    /// How much higher than the root's plane the front left and rear right wheels stand, metres (the others lower).
    twist: f32,
}

/// Half a scooter tyre's round tread: leaning, it rolls over onto its side, not about a line on the ground.
const TREAD: f32 = 0.05;
/// As far as the rider's arms follow the bars, radians.
const HANDS: f32 = 0.45;

/// The player's scooter's root, as the simulation has it; `roll` works its parts.
pub fn placed(s: &Scooter) -> Transform {
    let (y, slope) = s.feet();
    stand(Vec3::new(s.x, y, s.z), Quat::from_rotation_y(s.heading) * Quat::from_rotation_x(slope) * Quat::from_rotation_z(s.lean))
}

/// A two-wheeler's root with its tyres on the ground at `foot`, turned and leaned by `turn`.
pub fn stand(foot: Vec3, turn: Quat) -> Transform {
    Transform::from_translation(foot + (Vec3::Y - turn * Vec3::Y) * TREAD).with_rotation(turn)
}

impl Motion {
    /// The body's place on its springs.
    pub(crate) fn springs(&self) -> Transform {
        Transform::from_xyz(0.0, self.heave, 0.0).with_rotation(Quat::from_rotation_x(self.pitch) * Quat::from_rotation_z(self.sway))
    }
}

#[derive(Component)]
pub(crate) enum Part {
    /// On the springs: the body and the lamps in it.
    Sprung,
    /// A two-wheeler's bars, fork and front mudguard.
    Front,
    Wheel { at: Vec3, radius: f32, rest: Quat, front: bool },
    Stand,
    Contact(Vec3),
}

/// Builds the player's two-wheeler and car, as chosen, onto their roots (world.rs, vehicles.rs).
#[allow(clippy::type_complexity)]
fn outfit(mut commands: Commands, rides: Res<Rides>, choice: Res<Choice>, roots: Query<(Entity, Option<&Children>, Has<ScooterBody>), Or<(With<ScooterBody>, With<CarBody>)>>, old: Query<(), With<Part>>) {
    for (e, children, is_scooter) in &roots {
        for &c in children.into_iter().flatten().filter(|c| old.contains(**c)) {
            commands.entity(c).despawn();
        }
        dress(&mut commands, &rides, e, if is_scooter { choice.bike } else { choice.car }, choice.look(!is_scooter));
        if !is_scooter && choice.car == Kind::Hatch {
            let lamp = (Mesh3d(rides.stop_lamp.clone()), MeshMaterial3d(rides.finish.clone()), choice.look(true).tag(false, false), Transform::default(), Part::Sprung, Visibility::Hidden, BrakeLight);
            commands.entity(e).with_child(lamp);
        }
    }
}

/// The machine another player has, from their `r` (docs/specs/shared-world.md): the first of each for one this
/// engine doesn't know.
pub(crate) fn machine(r: u8, car: bool) -> Kind {
    let of = |list: &[Kind], k: u8| *list.get(k as usize).unwrap_or(&list[0]);
    if car { of(&CARS, r >> 4) } else { of(&BIKES, r & 15) }
}

/// How a player's own `kind` is painted.
pub(crate) fn own_look(kind: Kind) -> Look {
    let (paint, stripe, plate, metallic) = match kind {
        Kind::Classic => ([0.24, 0.27, 0.19], 5, 3, false),
        Kind::Commuter => ([0.07, 0.07, 0.08], 3, 3, false),
        Kind::Naked => ([0.86, 0.86, 0.84], 1, 3, false),
        Kind::Roadster => ([0.58, 0.05, 0.07], 0, 3, false),
        Kind::Crossover => ([0.16, 0.52, 0.66], 2, 5, true),
        Kind::Compact => ([0.86, 0.80, 0.80], 2, 5, false),
        Kind::Coupe => ([0.72, 0.10, 0.09], 2, 5, false),
        Kind::Tourer => ([0.20, 0.34, 0.50], 2, 5, true),
        Kind::Hatch => ([0.47, 0.045, 0.055], 2, 5, false),
        _ => ([0.50, 0.055, 0.075], 2, 3, false),
    };
    Look::new(paint, stripe, plate, metallic)
}

/// Builds a `kind` with moving parts onto `root`.
pub(crate) fn dress(commands: &mut Commands, r: &Rides, root: Entity, kind: Kind, look: Look) {
    let part = |mesh: &Handle<Mesh>, part: Part| (Mesh3d(mesh.clone()), MeshMaterial3d(r.finish.clone()), look.tag(false, false), Transform::default(), part);
    let wheel = |w: &Wheel| part(&w.mesh, Part::Wheel { at: w.at, radius: w.radius, rest: w.rest, front: w.at.z < 0.0 });
    let m = r.model(kind);
    let motion = Motion { kind, look, was: Vec3::ZERO, heading: 0.0, at: 0.0, speed: 0.0, rolled: [0.0; 2], steer: 0.0, pitch: 0.0, sway: 0.0, heave: 0.0, air: 0.0, twist: 0.0 };
    commands.entity(root).insert(motion).with_children(|s| {
        if let Some([body, front, stand]) = &m.apart {
            s.spawn(part(body, Part::Sprung));
            s.spawn(part(front, Part::Front)).with_child(wheel(&m.wheels[0]));
            s.spawn(wheel(&m.wheels[1]));
            s.spawn((part(stand, Part::Stand), Visibility::Hidden));
        } else {
            s.spawn(part(&m.lods[0], Part::Sprung));
            for w in &m.wheels {
                s.spawn(wheel(w));
            }
        }
        let size = kind.footprint();
        s.spawn((r.contact(kind), Part::Contact(Vec3::new(size.x, 1.0, size.y))));
    });
}

/// Turns wheels and bars, works the springs and lights the lamps of every driven vehicle by how it moves.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(crate) fn roll(
    (time, fixed): (Res<Time>, Res<Time<Fixed>>),
    player: Res<Player>,
    input: Res<Input>,
    (rider, garage): (Option<Res<Rider>>, Res<Garage>),
    level: Res<Level>,
    mut roots: Query<(&mut Motion, &Transform, &Children, Has<ScooterBody>, Has<CarBody>), Without<Part>>,
    mut parts: Query<(&Part, &mut Transform, &mut Visibility, Option<&mut MeshTag>, Option<&Children>)>,
) {
    for (mut m, at, children, scooter, car) in &mut roots {
        let bike = m.kind.bike();
        let two = bike.is_some();
        let (heading, _, lean) = at.rotation.to_euler(EulerRot::YXZ);
        // The player's own move once a fixed tick, everyone else's every frame.
        let now = if scooter || car { fixed.elapsed_secs() } else { time.elapsed_secs() };
        let dt = now - m.at;
        let moved = at.translation - m.was;
        let ridden = (scooter && player.vehicle == Vehicle::Scooter) || (car && player.vehicle == Vehicle::Car) || !(scooter || car);
        if scooter && let Some(r) = &rider {
            // The player's own: the simulation knows where every part is.
            let s = &r.0;
            let (y, slope) = s.feet();
            m.rolled = s.spin.map(|a| a * WHEEL);
            (m.steer, m.pitch, m.heave, m.air) = (HANDS * (s.bar / HANDS).tanh(), s.pitch - slope, s.y - y, s.clearance());
        } else if car && let Some(c) = &garage.car {
            let (y, _, _, twist) = c.feet();
            m.rolled = c.rolled;
            (m.steer, m.pitch, m.sway, m.heave, m.air, m.twist) = (c.steer, c.pitch, c.roll, c.y - y, c.clearance(), twist);
        } else if dt > 0.0 {
            let turned = (heading - m.heading + PI).rem_euclid(TAU) - PI;
            (m.was, m.heading, m.at) = (at.translation, heading, now);
            let along = moved.dot(at.rotation * Vec3::NEG_Z);
            if along.abs() > 6.0 || dt > 0.5 {
                m.speed = 0.0; // put down somewhere else
                continue;
            }
            let speed = along / dt;
            let ease = |rate: f32| (dt * rate).min(1.0);
            let push = ((speed - m.speed) / dt).clamp(-10.0, 6.0);
            m.speed = speed;
            m.rolled = m.rolled.map(|r| (r + along).rem_euclid(1_000.0 * TAU * 0.29 * 0.245));
            let yaw = turned / dt;
            let steer = if speed.abs() > 0.3 { (1.3 * yaw / speed.abs().max(2.0) * speed.signum()).atan() } else { 0.0 };
            let limit = if two { 0.20 } else { 0.55 }; // a rider's hands go with the bars, unbent
            m.steer += (steer.clamp(-limit, limit) - m.steer) * ease(9.0);
            m.pitch += (push * if two { 0.0065 } else { 0.005 } - m.pitch) * ease(7.0);
            m.sway += (if two { 0.0 } else { (-0.006 * speed * yaw).clamp(-0.05, 0.05) } - m.sway) * ease(6.0);
        }
        let braking = ridden && if scooter || car { input.0.brake > 0.0 } else { m.pitch < -0.008 };
        let tag = m.look.tag(ridden, braking);
        let body = m.springs();
        let (shift, turn) = bike.map_or((Vec3::ZERO, Quat::IDENTITY), |b| b.steer(m.steer));
        for &c in children {
            let Ok((part, mut t, mut seen, lit, inner)) = parts.get_mut(c) else { continue };
            if let Some(mut lit) = lit {
                lit.set_if_neq(tag.clone());
            }
            match part {
                Part::Sprung => _ = t.set_if_neq(body),
                Part::Front => {
                    t.set_if_neq(body * Transform::from_translation(shift).with_rotation(turn));
                    let inner = inner.and_then(|i| i.first().copied());
                    if let Some(w) = inner
                        && let Ok((Part::Wheel { at, radius, .. }, mut t, _, lit, _)) = parts.get_mut(w)
                    {
                        // The fork takes up what the nose dips: its wheel stays on the ground, sliding up along it.
                        let up = at.z * m.pitch.sin() - m.heave;
                        let slid = *at + Vec3::new(0.0, up, up * bike.map_or(0.0, |b| b.rake.tan()));
                        t.set_if_neq(Transform::from_translation(slid).with_rotation(Quat::from_rotation_x(-m.rolled[0] / radius)));
                        if let Some(mut lit) = lit {
                            lit.set_if_neq(tag.clone());
                        }
                    }
                }
                Part::Wheel { at, radius, rest, front } => {
                    let steer = Quat::from_rotation_y(if *front && !two { m.steer } else { 0.0 });
                    let up = if two { 0.0 } else { m.twist * (at.x * at.z).signum() };
                    t.set_if_neq(Transform::from_translation(*at + Vec3::Y * up).with_rotation(steer * Quat::from_rotation_x(-m.rolled[!*front as usize] / radius) * *rest));
                }
                Part::Stand => _ = seen.set_if_neq(if ridden { Visibility::Hidden } else { Visibility::Inherited }),
                Part::Contact(size) => {
                    // Flat on the ground however far the machine leans or jumps.
                    let (flat, tread) = if two { (Quat::from_rotation_z(-lean), TREAD) } else { (Quat::IDENTITY, 0.0) };
                    let at = Vec3::Y * tread + flat * Vec3::Y * (0.025 - tread - m.air);
                    t.set_if_neq(Transform::from_translation(at).with_rotation(flat).with_scale(*size * (1.0 - m.air).max(0.4)));
                    seen.set_if_neq(if level.contact_shadows() { Visibility::Inherited } else { Visibility::Hidden });
                }
            }
        }
    }
}

// ---- Two-wheelers parked along the shops ----

/// Where the city's tiles have put parked two-wheelers (`park`), by decimetre: where, which way, and a number that
/// picks which and in what colour.
type Spots = HashMap<[i32; 2], (Vec3, Vec3, f32)>;
static SPOTS: Mutex<Option<Spots>> = Mutex::new(None);

/// Parks a two-wheeler at `foot`, facing `dir`; `pick` 0..1 chooses it. Only the nearest are drawn (`show_row`).
pub fn park(foot: Vec3, dir: Vec3, pick: f32) {
    let mut spots = SPOTS.lock().unwrap_or_else(|e| e.into_inner());
    spots.get_or_insert_default().insert([(foot.x * 10.0) as i32, (foot.z * 10.0) as i32], (foot, dir, pick));
}

/// Which two-wheeler stands at a spot, and how it is painted: as on Lakeside's kerbs, mostly scooters and commuters,
/// the bigger machines among them.
pub(crate) fn parked_kind(pick: f32) -> (Kind, Look) {
    let i = (pick * 9_973.0) as i32;
    let kind = [Kind::Scooter, Kind::Commuter, Kind::Classic, Kind::Scooter, Kind::Commuter, Kind::Naked, Kind::Scooter, Kind::Roadster, Kind::Commuter][i as usize % 9];
    (kind, kind.look(i))
}

impl Row {
    /// Takes the one at `k` of the nearest off its spot, for good (until the city there is built again).
    pub(crate) fn take(&mut self, k: usize) -> (Vec3, Vec3, f32) {
        let (_, foot, dir, pick) = self.near.remove(k);
        if let Some(spots) = &mut *SPOTS.lock().unwrap_or_else(|e| e.into_inner()) {
            spots.remove(&[(foot.x * 10.0) as i32, (foot.z * 10.0) as i32]);
        }
        self.next = 0.0;
        (foot, dir, pick)
    }
}

/// Forgets them all: a new city.
pub fn clear_parked() {
    *SPOTS.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

const PARKED: usize = 110;
/// Beyond this parked two-wheelers aren't drawn, as before with the city's near tiles.
const PARKED_REACH: f32 = 125.0;

/// The nearest spots, sorted afresh a few times a second into the same storage.
#[derive(Resource, Default)]
pub(crate) struct Row {
    pub(crate) near: Vec<(f32, Vec3, Vec3, f32)>,
    next: f32,
}

#[derive(Component)]
struct Parked {
    k: usize,
    detail: usize,
}

fn spawn_row(mut commands: Commands, rides: Res<Rides>) {
    for k in 0..PARKED {
        let root = (Mesh3d(rides.model(Kind::Scooter).lods[LODS - 1].clone()), MeshMaterial3d(rides.finish.clone()), MeshTag::new(0), Transform::default(), Visibility::Hidden, NotShadowCaster, Parked { k, detail: LODS });
        commands.spawn(root).with_child(rides.contact(Kind::Scooter));
    }
}

#[allow(clippy::type_complexity)]
fn show_row(
    mut commands: Commands,
    time: Res<Time<Real>>,
    level: Res<Level>,
    rides: Res<Rides>,
    camera: Single<&GlobalTransform, With<crate::FollowCamera>>,
    mut row: ResMut<Row>,
    mut bikes: Query<(Entity, &mut Parked, &mut Mesh3d, &mut MeshTag, &mut Transform, &mut Visibility)>,
) {
    let now = time.elapsed_secs();
    if now < row.next {
        return;
    }
    row.next = now + 0.2;
    let eye = camera.translation();
    let near = &mut row.near;
    near.clear();
    if let Some(spots) = &*SPOTS.lock().unwrap_or_else(|e| e.into_inner()) {
        near.extend(spots.values().map(|&(p, dir, pick)| (p.distance(eye), p, dir, pick)).filter(|s| s.0 < PARKED_REACH));
    }
    near.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    near.truncate([PARKED / 3, PARKED * 2 / 3, PARKED][level.0.min(2) as usize]);
    for (e, mut b, mut mesh, mut tag, mut t, mut seen) in &mut bikes {
        let Some(&(d, p, dir, pick)) = near.get(b.k) else {
            seen.set_if_neq(Visibility::Hidden);
            continue;
        };
        seen.set_if_neq(Visibility::Inherited);
        let (kind, look) = parked_kind(pick);
        // The spot changes hands as the player moves, so what was there says nothing: no slack at the edges.
        let detail = level.detail(d, LODS);
        let want = rides.stood(kind, detail);
        if mesh.0 != *want {
            mesh.0 = want.clone();
        }
        tag.set_if_neq(look.tag(false, false));
        t.set_if_neq(Transform::from_translation(p).with_rotation(Quat::from_rotation_y((-dir.x).atan2(-dir.z))));
        // Far ones have their contact shadow only.
        if (b.detail < 2) != (detail < 2) {
            if detail < 2 {
                commands.entity(e).remove::<NotShadowCaster>();
            } else {
                commands.entity(e).insert(NotShadowCaster);
            }
        }
        b.detail = detail;
    }
}
