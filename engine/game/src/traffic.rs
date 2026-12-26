//! Life on the streets: AI cars, scooters, buses and pedestrians moving along the roads in `crate::city::Streets`
//! around `crate::Player`, keeping left as Nepal does. Deterministic from seeds (AGENTS.md rule 7).
//!
//! The simulation is `saptara_sim::traffic` (one fixed tick at a time); this file draws everyone where it puts them.
//! Vehicles come from rides.rs, people from figure.rs: the nearest few walk as skinned bodies, the rest are one
//! still mesh per look, and riders are seated once into a mesh that goes with their machine. Everything is built at
//! startup for a fixed pool of agents, so nothing is allocated per frame, agents sharing a model draw in one batch,
//! and each stops at a draw distance: on WebGL2 every distinct mesh is a draw call per pass, and those, not the
//! simulation, are what traffic costs.
//!
//! A new city (`Streets` changing) rebuilds the road graph and brings everyone back around the player; the
//! entities themselves live for the whole session.

use bevy::light::NotShadowCaster;
use bevy::mesh::MeshTag;
use bevy::prelude::*;
use saptara_sim::people::{Gait, angle_to};
use saptara_sim::seed::hash;
use saptara_sim::traffic::{Agent, Class, Graph, Street, Traffic, facing, half_width};

use crate::city::Streets;
use crate::figure::{self, Body, Cast, SCOOTER_SEAT, Seat};
use crate::hear::{self, Sounding};
use crate::foot::Paved;
use crate::rides::{KINDS, Kind, LODS, Level, Look, Rides, Row};
use crate::vehicles::{Garage, Obstacles, SCOOTER};
use crate::{Ground, Player};

const VEHICLES: usize = 14; // a quiet street: the story is about the place
const WALKERS: usize = 18;
const SEED: i32 = 1_207;

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(FixedUpdate, tick).add_systems(Update, draw);
}

#[derive(Resource, Default)]
pub(crate) struct Streetlife {
    graph: Graph,
    sim: Traffic,
    /// Each vehicle's level of detail (rides.rs), whether it is slowing down and for how many more ticks it shows so.
    cars: Vec<Seen>,
    /// Which people are close enough for moving limbs (`figure::NEAR`).
    near_people: Vec<bool>,
    /// The people in reach of moving limbs this frame, nearest first (kept to reuse).
    nearest: Vec<(f32, usize)>,
    /// When people were last posed, seconds.
    posed: f32,
    /// What people go round near the player (kept to reuse).
    things: Vec<([f32; 2], f32)>,
    /// What stands empty in the road (kept to reuse).
    parked: Vec<([f32; 2], Class)>,
}

/// How many vehicles there are at this quality.
fn drawn() -> usize {
    (VEHICLES as f32 * crate::quality::now().traffic).ceil() as usize
}

impl Streetlife {
    /// Each vehicle as circles: where, which way, and its hull.
    pub(crate) fn hulls(&self) -> impl Iterator<Item = ([f32; 2], f32, &'static [(f32, f32)])> {
        self.sim.vehicles.iter().zip(&self.cars).filter(|(a, _)| a.active).map(|(a, c)| (a.at, a.heading, c.kind.hull()))
    }

    /// The vehicle nearest to `p` within `reach` metres.
    #[allow(clippy::type_complexity)]
    pub(crate) fn near(&self, p: [f32; 2], reach: f32) -> Option<(usize, ([f32; 2], f32, &'static [(f32, f32)]))> {
        self.sim.nearest(p, reach).map(|i| (i, (self.sim.vehicles[i].at, self.sim.vehicles[i].heading, self.cars[i].kind.hull())))
    }

    /// The player takes vehicle `i`: what it is, its paint, where, which way and how fast. Its driver walks on.
    pub(crate) fn take(&mut self, i: usize, player: [f32; 2]) -> Option<(Kind, Look, [f32; 2], f32, f32)> {
        let kind = self.cars[i].kind;
        self.sim.take(&self.graph, i, player).map(|(at, heading, speed)| (kind, kind.look(i as i32), at, heading, speed))
    }

    /// Something running into the traffic: how hard, and where what it hit is.
    pub(crate) fn strike(&mut self, me: &mut saptara_sim::crash::Body) -> Option<(f32, [f32; 2])> {
        self.sim.strike(me).map(|(closing, i)| (closing, self.sim.vehicles[i].at))
    }

    /// Every vehicle on the streets, for crate::hear.
    pub(crate) fn sounding(&self, out: &mut Vec<Sounding>) {
        out.extend(self.sim.vehicles.iter().enumerate().filter(|(_, a)| a.active).map(|(i, a)| {
            let voice = match self.cars[i].kind {
                Kind::Scooter => hear::SCOOTER,
                Kind::Commuter | Kind::Classic | Kind::Roadster | Kind::Naked => hear::MOTORBIKE,
                Kind::Hatch | Kind::Taxi => hear::CAR,
                Kind::Coupe | Kind::Tourer => hear::FAST,
                Kind::Crossover | Kind::Compact => hear::ELECTRIC,
                Kind::Microbus | Kind::Minibus | Kind::Tempo => hear::DIESEL,
                Kind::CityBus | Kind::Tipper => hear::HEAVY,
            };
            [i as f32, voice, a.at[0], 0.0, a.at[1], a.speed, a.heading, 0.0]
        }));
    }
}

/// How a vehicle was last drawn.
#[derive(Clone, Copy)]
struct Seen {
    kind: Kind,
    detail: usize,
    speed: f32,
    braking: u8,
}

/// Beyond these a vehicle or person is a few pixels in the haze and is not drawn at all.
const SHOW_CAR: f32 = 350.0;
const SHOW_PERSON: f32 = 160.0;

/// The root of vehicle `i`: its body, its wheels in it from afar.
#[derive(Component)]
pub(crate) struct Car {
    i: usize,
    kind: Kind,
    look: Look,
}

/// What goes with a vehicle's body.
#[derive(Component)]
enum Fitting {
    /// A wheel, turning, close up.
    Wheel { radius: f32, rest: Quat },
    /// Whoever is on it, for close up and from afar.
    Rider([Handle<Mesh>; 2]),
    Contact,
}

/// The vehicle a `Fitting` is on.
#[derive(Component)]
struct Of(usize);

/// Walker `i` from afar: one still mesh of its look, mid-stride. Close by, its `body` walks instead, its feet
/// planted (saptara_sim::people `Gait`).
#[derive(Component)]
struct Person {
    i: usize,
    gait: Gait,
    body: Body,
    /// Which way they face and how high the ground there is, each easing to where it should be.
    facing: f32,
    lift: f32,
}

/// One fixed tick of the simulation, rebuilding the road graph when a new city's streets arrive.
#[allow(clippy::too_many_arguments)]
pub(crate) fn tick(streets: Option<Res<Streets>>, player: Res<Player>, crowd: Res<crate::avatars::Crowd>, rider: Option<Res<crate::Rider>>, garage: Res<Garage>, time: Res<Time>, row: Res<Row>, obstacles: Option<Res<Obstacles>>, left: Res<crate::wrecks::Left>, mut life: ResMut<Streetlife>, mut eye: Local<[f32; 2]>) {
    let Some(streets) = streets else { return };
    let life = &mut *life;
    if streets.is_changed() {
        let roads: Vec<(u8, Vec<[f32; 2]>)> = streets.roads.iter().map(|(k, l)| (*k, l.iter().map(|p| p.to_array()).collect())).collect();
        life.graph = Graph::build(&roads);
        life.sim.reset();
    }
    // A camera that drifts by a hand's breadth stands still; one that goes along with a ride doesn't.
    let held = crate::landmarks::held(player.pos);
    let was = std::mem::replace(&mut *eye, held.unwrap_or_default());
    let still = held.filter(|p| (p[0] - was[0]).hypot(p[1] - was[1]) < 1.5 * time.delta_secs());
    life.sim.film(still);
    let in_the_way = player.vehicle != crate::Vehicle::Plane;
    // The player's own scooter and car left standing in the road: a parked thing to get round.
    let scooter = rider.as_ref().filter(|_| player.vehicle != crate::Vehicle::Scooter).map(|r| [r.0.x, r.0.z]);
    let car = garage.car.as_ref().filter(|_| player.vehicle != crate::Vehicle::Car).map(|c| [c.x, c.z]);
    let parked = &mut life.parked;
    parked.clear();
    parked.extend(scooter.map(|p| (p, Class::Scooter)).into_iter().chain(car.map(|p| (p, garage.kind.map_or(Class::Hatchback, |k| k.class())))).chain(left.standing()));
    let me = [player.pos.x, player.pos.z];
    life.sim.most = drawn();
    life.sim.step(&life.graph, me, player.heading, player.speed, in_the_way, &crowd.0, parked, time.delta_secs());
    life.sim.wreck(obstacles.as_ref().map(|o| &o.walls), me, time.delta_secs());

    // What people go round: the machines parked at the shops, the player's own, and everyone else.
    let things = &mut life.things;
    things.clear();
    for (_, p, dir, _) in &row.near {
        things.extend([0.5, -0.5].map(|k| ([p.x + dir.x * k, p.z + dir.z * k], 0.42)));
    }
    let own = [rider.as_ref().map(|r| (r.0.x, r.0.z, r.0.heading, &SCOOTER[..])), garage.car.as_ref().map(|c| (c.x, c.z, c.heading, garage.hull()))];
    for (x, z, h, circles) in own.into_iter().flatten().chain(left.hulls().map(|(at, h, c)| (at[0], at[1], h, c))) {
        things.extend(circles.iter().map(|&(k, r)| ([x - h.sin() * k, z - h.cos() * k], r)));
    }
    if player.vehicle == crate::Vehicle::OnFoot {
        things.push(([player.pos.x, player.pos.z], 0.5));
    }
    things.extend(crowd.0.iter().map(|&p| (p, 0.5)));
    let street = Street { walls: obstacles.as_ref().map(|o| &o.walls), things };
    life.sim.go_round(&life.graph, [player.pos.x, player.pos.z], &street, time.delta_secs());
}

/// Puts every vehicle and person where the simulation has them, on the ground: vehicles pitched with the slope,
/// two-wheelers leaning into turns, wheels turning, legs and arms swinging.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn draw(
    mut life: ResMut<Streetlife>,
    player: Res<Player>,
    time: Res<Time>,
    ground: Option<Res<Ground>>,
    (rides, level, paved): (Res<Rides>, Res<Level>, Option<Res<Paved>>),
    mut cars: Query<(Entity, &Car, &mut Mesh3d, &mut MeshTag, &mut Transform, &mut Visibility)>,
    mut fittings: Query<(Entity, &Fitting, &Of, &mut Transform, &mut Visibility, Option<&mut Mesh3d>, Has<NotShadowCaster>), Without<Car>>,
    mut people: Query<(&mut Person, &mut Transform, &mut Visibility), (Without<Car>, Without<Fitting>)>,
    mut parts: Query<&mut Transform, (Without<Car>, Without<Fitting>, Without<Person>)>,
    mut bodies: Query<&mut Visibility, (Without<Car>, Without<Fitting>, Without<Person>)>,
    mut commands: Commands,
) {
    let Some(ground) = ground else { return };
    if !life.is_changed() {
        return; // no tick since the last frame
    }
    // Only the near flags change here: no need to wake this system again next frame.
    let Streetlife { graph: g, sim, cars: seen, near_people, nearest, posed, .. } = life.bypass_change_detection();
    let dt = (time.elapsed_secs() - std::mem::replace(posed, time.elapsed_secs())).clamp(0.0, 0.1);
    let me = Vec2::new(player.pos.x, player.pos.z);
    let height = |p: Vec2| ground.0.height_at(p.x, p.y);
    // The asphalt and its shoulders sit a little above the ground, bigger roads higher (city.rs).
    let asphalt = |kind: u8| 0.25 + (4 - kind.clamp(1, 3)) as f32 * 0.02;
    let shoulder = |kind: u8| 0.12 + (4 - kind.clamp(1, 3)) as f32 * 0.02;
    let q = crate::quality::now();
    for (e, car, mut mesh, mut tag, mut t, mut vis) in &mut cars {
        let a = &sim.vehicles[car.i];
        let was = &mut seen[car.i];
        let (len, _) = a.class.size();
        let (at, f) = (Vec2::from(a.at), Vec2::from(facing(a.heading)) * len * 0.35);
        let d = at.distance(me);
        let shown = a.active && d < SHOW_CAR * q.reach;
        vis.set_if_neq(if shown { Visibility::Inherited } else { Visibility::Hidden });
        if !shown {
            was.detail = LODS;
            continue;
        }
        let detail = level.detail(d, was.detail);
        // Far off, a vehicle's shadow is its contact shadow: a map's would be a draw call for a smudge.
        if (detail < 3) != (was.detail < 3) || was.detail == LODS {
            if detail < 3 {
                commands.entity(e).remove::<NotShadowCaster>();
            } else {
                commands.entity(e).insert(NotShadowCaster);
            }
        }
        was.detail = detail;
        // Brake lamps while slowing, for a moment after, and standing in a queue.
        was.braking = if a.speed < was.speed - 0.015 || a.speed < 0.2 { 18 } else { was.braking.saturating_sub(1) };
        was.speed = a.speed;
        tag.set_if_neq(car.look.tag(true, was.braking > 0));
        let want = &rides.model(car.kind).lods[detail];
        if mesh.0 != *want {
            mesh.0 = want.clone();
        }
        let pitch = ((height(at + f) - height(at - f)) / (len * 0.7)).atan();
        *t = crate::wrecks::lying(Vec3::new(at.x, height(at) + asphalt(g.kind(a.route.lane)), at.y), Quat::from_rotation_y(a.heading) * Quat::from_rotation_x(pitch), a.fall + lean(a));
    }
    for (e, fitting, of, mut t, mut vis, mesh, shadowless) in &mut fittings {
        let (a, detail) = (&sim.vehicles[of.0], seen[of.0].detail);
        let on = match fitting {
            Fitting::Wheel { .. } => detail == 0,
            Fitting::Rider(_) => detail < LODS,
            Fitting::Contact => detail < 3 && level.contact_shadows(),
        };
        vis.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
        if !on {
            continue;
        }
        match fitting {
            Fitting::Wheel { radius, rest } => t.rotation = Quat::from_rotation_x(-a.odo / radius) * *rest,
            Fitting::Rider(meshes) => {
                // No shadow without the machine's own.
                if shadowless && detail < 3 {
                    commands.entity(e).remove::<NotShadowCaster>();
                } else if !shadowless && detail == 3 {
                    commands.entity(e).insert(NotShadowCaster);
                }
                let want = &meshes[(detail > 1) as usize];
                if let Some(mut mesh) = mesh
                    && mesh.0 != *want
                {
                    mesh.0 = want.clone();
                }
            }
            Fitting::Contact => t.rotation = Quat::from_rotation_z(-lean(a) - a.fall), // flat on the road
        }
    }
    // The nearest few people walk; the rest are their look's still mesh.
    nearest.clear();
    let counted = |i: usize| (i as f32) < WALKERS as f32 * q.people;
    for (p, ..) in &people {
        let a = &sim.walkers[p.i];
        let d = Vec2::from(a.at).distance(me) - if near_people[p.i] { 3.0 } else { 0.0 }; // no flicker at the edge
        if a.active && counted(p.i) && d < figure::NEAR[q.level as usize] {
            nearest.push((if a.stand { d * 1.5 } else { d }, p.i)); // a stander's still mesh looks right for longer
        }
    }
    nearest.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    nearest.truncate(figure::NEAR_PEOPLE[q.level as usize]);
    near_people.fill(false);
    for &(_, i) in nearest.iter() {
        near_people[i] = true;
    }
    for (mut p, mut t, mut vis) in &mut people {
        let p = &mut *p;
        let a = &sim.walkers[p.i];
        let at = Vec2::from(a.stands());
        let shown = a.active && counted(p.i) && at.distance(me) < SHOW_PERSON * q.reach;
        let near = shown && near_people[p.i];
        vis.set_if_neq(if shown && !near { Visibility::Inherited } else { Visibility::Hidden });
        if let Ok(mut v) = bodies.get_mut(p.body.root) {
            v.set_if_neq(if near { Visibility::Inherited } else { Visibility::Hidden });
        }
        if !shown {
            p.lift = f32::NAN;
            continue;
        }
        let kind = g.kind(a.route.lane);
        let lift = match &paved {
            Some(w) if at.distance(me) < 60.0 => w.0.lift(at.to_array()),
            _ if a.off.abs() < half_width(kind) + 0.1 => asphalt(kind),
            _ => shoulder(kind),
        };
        if p.lift.is_nan() {
            (p.lift, p.facing) = (lift, a.heading);
        }
        // Up and down a kerb, and round a corner, in a step rather than at once.
        p.lift += (lift - p.lift) * (dt * 14.0).min(1.0);
        p.facing += angle_to(p.facing, a.heading) * (dt * 7.0).min(1.0);
        let feet = Vec3::new(at.x, height(at) + p.lift, at.y);
        *t = Transform::from_translation(feet).with_rotation(Quat::from_rotation_y(p.facing));
        if near {
            let speed = a.hop.max(if a.stand { 0.0 } else { a.speed });
            let pose = p.gait.pose(speed, 0, dt);
            p.body.pose(&pose, feet, p.facing, &mut parts);
        }
    }
}

/// How far a two-wheeler leans into its turn, radians to the left.
fn lean(a: &Agent) -> f32 {
    if a.class.two_wheeled() { (a.speed * a.speed * a.bend / 9.81).atan().clamp(-0.5, 0.5) } else { 0.0 }
}

// ---------------------------------------------------------------------------------------------------------------
// Building everyone.

/// Where the rider and a pillion sit on each two-wheeler: over its seat, soles on its boards or pegs, hands round
/// its grips or on the rider's waist (rides/two.rs).
pub(crate) fn seats(kind: Kind) -> Option<[Seat; 2]> {
    let v = Vec3::new;
    Some(match kind {
        Kind::Scooter => [SCOOTER_SEAT, Seat::astride(v(0.0, 1.005, 0.58), v(0.225, 0.412, 0.28), v(0.17, 1.06, 0.33), 0.08)],
        Kind::Commuter => [Seat::astride(v(0.0, 0.895, 0.22), v(0.185, 0.355, 0.08), v(0.32, 1.091, -0.37), 0.03), Seat::astride(v(0.0, 0.975, 0.55), v(0.18, 0.496, 0.43), v(0.17, 1.02, 0.29), 0.08)],
        Kind::Classic => [Seat::astride(v(0.0, 0.915, 0.25), v(0.185, 0.366, 0.055), v(0.327, 1.138, -0.299), 0.03), Seat::astride(v(0.0, 0.97, 0.58), v(0.19, 0.452, 0.445), v(0.17, 1.04, 0.32), 0.08)],
        Kind::Roadster => [Seat::astride(v(0.0, 0.900, 0.21), v(0.185, 0.375, 0.148), v(0.338, 1.089, -0.300), 0.03), Seat::astride(v(0.0, 0.950, 0.50), v(0.19, 0.522, 0.416), v(0.17, 1.02, 0.26), 0.08)],
        Kind::Naked => [Seat::astride(v(0.0, 0.922, 0.19), v(0.185, 0.375, 0.148), v(0.338, 1.101, -0.313), 0.03), Seat::astride(v(0.0, 1.030, 0.52), v(0.19, 0.522, 0.416), v(0.17, 1.06, 0.25), 0.08)],
        _ => return None,
    })
}

/// The riders of each two-wheeler, a few ways each, some with a pillion: for close up and from afar.
fn riders(kind: Kind, cast: &Cast, meshes: &mut Assets<Mesh>) -> Vec<[Handle<Mesh>; 2]> {
    let Some(seats) = seats(kind) else { return Vec::new() };
    let (first, ways) = match kind {
        Kind::Scooter => (0, 5),
        Kind::Commuter => (10, 5),
        Kind::Classic => (20, 3),
        Kind::Roadster => (30, 3),
        _ => (40, 3),
    };
    (first..first + ways)
        .map(|n| {
            let two = hash(n, 20, SEED) < 0.4;
            let on = [false, true].map(|pillion| (!pillion || two).then(|| figure::figure(cast, &figure::rider_dress(n, pillion), meshes)));
            [0, 1].map(|lod| {
                let mut all: Option<Mesh> = None;
                for (f, seat) in on.iter().zip(&seats) {
                    let Some(m) = f.as_ref().map(|f| figure::still_seated(cast, f, seat, lod)) else { continue };
                    match &mut all {
                        Some(a) => drop(a.merge(&m)), // made alike, so they merge
                        None => all = Some(m),
                    }
                }
                all.map_or_else(default, |m| meshes.add(m))
            })
        })
        .collect()
}

/// The vehicle of class `c` that agent `i` drives.
fn kind(c: Class, i: usize, rare: &mut Vec<Kind>) -> Kind {
    let pick = |of: &[Kind]| of[(hash(i as i32, 53, SEED) * of.len() as f32) as usize % of.len()];
    match c {
        Class::Scooter => Kind::Scooter,
        Class::Motorbike => pick(&[Kind::Commuter, Kind::Classic, Kind::Commuter, Kind::Naked, Kind::Roadster]),
        // One of each in all the streets, a sight to find.
        Class::Hatchback => rare.pop().unwrap_or_else(|| pick(&[Kind::Hatch, Kind::Crossover, Kind::Compact])),
        Class::Taxi => Kind::Taxi,
        Class::Microbus => Kind::Microbus,
        Class::Minibus => Kind::Minibus,
        Class::Tempo => Kind::Tempo,
        Class::CityBus => Kind::CityBus,
        Class::Tipper => Kind::Tipper,
    }
}

fn setup(rides: Res<Rides>, cast: Res<Cast>, mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    let sim = Traffic::new(VEHICLES, WALKERS, SEED);
    let seated = KINDS.map(|k| riders(k, &cast, &mut meshes));
    let mut rare = vec![Kind::Tourer, Kind::Coupe];
    let mut cars = Vec::with_capacity(VEHICLES);
    for (i, a) in sim.vehicles.iter().enumerate() {
        let kind = kind(a.class, i, &mut rare);
        cars.push(Seen { kind, detail: LODS, speed: 0.0, braking: 0 });
        let (m, look) = (rides.model(kind), kind.look(i as i32));
        let finish = MeshMaterial3d(rides.finish.clone());
        commands.spawn((Mesh3d(m.lods[LODS - 1].clone()), finish.clone(), look.tag(true, false), Transform::default(), Visibility::Hidden, Car { i, kind, look })).with_children(|c| {
            for w in &m.wheels {
                c.spawn((Mesh3d(w.mesh.clone()), finish.clone(), look.tag(true, false), Transform::from_translation(w.at), Visibility::Hidden, Fitting::Wheel { radius: w.radius, rest: w.rest }, Of(i), NotShadowCaster));
            }
            let list = &seated[kind as usize];
            if !list.is_empty() {
                let pair = &list[(hash(i as i32, 50, SEED) * list.len() as f32) as usize % list.len()];
                c.spawn((Mesh3d(pair[1].clone()), MeshMaterial3d(cast.material.clone()), Transform::default(), Visibility::Hidden, Fitting::Rider(pair.clone()), Of(i)));
            }
            c.spawn((rides.contact(kind), Visibility::Hidden, Fitting::Contact, Of(i)));
        });
    }

    // The street's people: each look once (crate::figure), each walker a body of its own for close by.
    let looks: Vec<figure::Figure> = (0..figure::LOOKS).map(|j| figure::figure(&cast, &figure::dress(j), &mut meshes)).collect();
    let mut standing: Vec<Option<Handle<Mesh>>> = vec![None; looks.len()];
    for i in 0..sim.walkers.len() {
        let look = figure::walker(i as i32);
        let f = &looks[look];
        // Those in a group (the first ones) never walk: from afar they stand.
        let far = if sim.stands(i) { standing[look].get_or_insert_with(|| meshes.add(figure::standing(&cast, f))).clone() } else { f.far.clone() };
        let person = Person { i, gait: f.gait(), body: Body::spawn(&mut commands, f, &cast), facing: 0.0, lift: f32::NAN };
        commands.spawn((Mesh3d(far), MeshMaterial3d(cast.material.clone()), Transform::default(), Visibility::Hidden, NotShadowCaster, person));
    }
    commands.insert_resource(Streetlife { cars, near_people: vec![false; sim.walkers.len()], sim, ..default() });
}
