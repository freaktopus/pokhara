//! What happens when vehicles meet, and the machines nobody drives any more. The player's ride, the street's traffic and
//! whatever stands about knock each other by their weight and speed (`saptara_sim::crash`), with a thump the page plays,
//! a kick for the camera and a few sparks. And F takes any of them: its driver gets out and walks on, and what the
//! player came with stays where they left it.

use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use saptara_sim::car::Car;
use saptara_sim::crash::{Body, Loose, meet};
use saptara_sim::people::{ENTER, Parked, reach};
use saptara_sim::scooter::Scooter;
use saptara_sim::seed::hash;
use saptara_sim::shape::P;
use saptara_sim::traffic::Class;

use crate::feel::{Feel, Hit};
use crate::foot::Paved;
use crate::rides::{Choice, Kind, LODS, Level, Look, Rides, Row, parked_kind};
use crate::traffic::Streetlife;
use crate::vehicles::{self, CarBody, Garage, Obstacles};
use crate::world::ScooterRider;
use crate::{Ground, Player, Rider, ScooterBody, Vehicle};

pub fn plugin(app: &mut App) {
    app.init_resource::<Left>()
        .add_systems(Startup, make_sparks)
        .add_systems(Update, (take_over.before(crate::foot::get_in_or_out).after(vehicles::call), draw, fly))
        .add_systems(FixedUpdate, crash.after(crate::ride).after(vehicles::drive).after(crate::traffic::tick));
}

/// The most machines left standing about: then the oldest goes.
const MOST: usize = 24;

struct Machine {
    kind: Kind,
    look: Look,
    loose: Loose,
    root: Entity,
    wheels: Vec<Entity>,
    detail: usize,
}

/// Every machine left where somebody got off it, or knocked off its stand.
#[derive(Resource, Default)]
pub(crate) struct Left(Vec<Machine>);

fn half(class: Class) -> [f32; 2] {
    let (long, wide) = class.size();
    [long / 2.0, wide / 2.0]
}

impl Left {
    fn leave(&mut self, commands: &mut Commands, rides: &Rides, (kind, look): (Kind, Look), at: P, heading: f32) -> &mut Loose {
        if self.0.len() >= MOST {
            commands.entity(self.0.remove(0).root).despawn();
        }
        let finish = MeshMaterial3d(rides.finish.clone());
        let root = commands.spawn((Mesh3d(rides.stood(kind, 0).clone()), finish.clone(), look.tag(false, false), Transform::from_xyz(at[0], -500.0, at[1]), Visibility::Inherited)).with_child(rides.contact(kind)).id();
        // A two-wheeler on its stand is one piece; a car's wheels are apart from close by.
        let wheels = if kind.bike().is_some() { Vec::new() } else { rides.model(kind).wheels.iter().map(|w| commands.spawn((Mesh3d(w.mesh.clone()), finish.clone(), look.tag(false, false), Transform::from_translation(w.at).with_rotation(w.rest), NotShadowCaster, ChildOf(root))).id()).collect() };
        self.0.push(Machine { kind, look, loose: Loose::new(at, heading, kind.class().mass(), half(kind.class()), kind.bike().is_some()), root, wheels, detail: 0 });
        &mut self.0.last_mut().unwrap().loose
    }

    /// Forgets them all: a new city.
    pub(crate) fn clear(&mut self, commands: &mut Commands) {
        self.0.drain(..).for_each(|m| commands.entity(m.root).despawn());
    }

    /// Where each stands and of what size, for the traffic to go round.
    pub(crate) fn standing(&self) -> impl Iterator<Item = (P, Class)> {
        self.0.iter().map(|m| (m.loose.body.at, m.kind.class()))
    }

    /// Each as circles, for feet.
    pub(crate) fn hulls(&self) -> impl Iterator<Item = (P, f32, &'static [(f32, f32)])> {
        self.0.iter().map(|m| (m.loose.body.at, m.loose.body.heading, m.kind.hull()))
    }
}

fn spot(foot: Vec3, dir: Vec3) -> (P, f32) {
    ([foot.x, foot.z], (-dir.x).atan2(-dir.z))
}

/// The machines round `p` that feet can't walk through, besides the player's own: traffic, left ones and those at the shops.
pub(crate) fn around(p: P, life: &Streetlife, left: &Left, row: &Row) -> [Parked<'static>; 8] {
    let mut near = [None; 8];
    let shops = row.near.iter().map(|&(_, foot, dir, pick)| {
        let (at, h) = spot(foot, dir);
        (at, h, parked_kind(pick).0.hull())
    });
    let close = life.hulls().chain(left.hulls()).chain(shops).filter(|(at, ..)| (at[0] - p[0]).hypot(at[1] - p[1]) < 7.0);
    near.iter_mut().zip(close).for_each(|(n, m)| *n = Some(m));
    near
}

/// Which machine F takes.
#[derive(Clone, Copy)]
enum Found {
    Street(usize),
    Left(usize),
    Shop(usize),
}

/// F on foot beside somebody else's vehicle: the player gets on, or in. Their own, if that is nearer, is foot.rs's.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn take_over(
    mut commands: Commands,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    time: Res<Time<Virtual>>,
    (ground, paved, rides): (Option<Res<Ground>>, Option<Res<Paved>>, Res<Rides>),
    mut player: ResMut<Player>,
    rider: Option<ResMut<Rider>>,
    mut garage: ResMut<Garage>,
    mut choice: ResMut<Choice>,
    mut life: ResMut<Streetlife>,
    mut left: ResMut<Left>,
    mut row: ResMut<Row>,
    mut seated: Query<&mut Visibility, (With<ScooterRider>, Without<CarBody>)>,
    mut body: Query<&mut Visibility, (With<CarBody>, Without<ScooterRider>)>,
) {
    let (Some(ground), Some(mut rider)) = (ground, rider) else { return };
    if player.vehicle != Vehicle::OnFoot || !keys.just_pressed(KeyCode::KeyF) || time.is_paused() {
        return;
    }
    let here = [player.pos.x, player.pos.z];
    let own = crate::foot::parked(Some(&rider), &garage).into_iter().flatten().map(|(at, h, c)| reach(here, at, h, c)).fold(ENTER, f32::min);
    let mut best = (own, None);
    let mut look = |found: Found, (at, h, hull): (P, f32, &[(f32, f32)])| {
        let d = reach(here, at, h, hull);
        if d < best.0 {
            best = (d, Some(found));
        }
    };
    life.near(here, ENTER).into_iter().for_each(|(i, m)| look(Found::Street(i), m));
    left.hulls().enumerate().for_each(|(i, m)| look(Found::Left(i), m));
    for (k, &(_, foot, dir, pick)) in row.near.iter().enumerate() {
        let (at, h) = spot(foot, dir);
        look(Found::Shop(k), (at, h, parked_kind(pick).0.hull()));
    }
    let Some(found) = best.1 else { return };
    let (kind, paint, at, heading, speed) = match found {
        Found::Street(i) => {
            let Some(taken) = life.take(i, here) else { return };
            taken
        }
        Found::Left(i) => {
            let m = left.0.remove(i);
            commands.entity(m.root).despawn();
            (m.kind, m.look, m.loose.body.at, m.loose.body.heading, 0.0)
        }
        Found::Shop(k) => {
            let (foot, dir, pick) = row.take(k);
            let ((kind, paint), (at, h)) = (parked_kind(pick), spot(foot, dir));
            (kind, paint, at, h, 0.0)
        }
    };
    keys.clear_just_pressed(KeyCode::KeyF); // they are on it now: not off again
    let lift = paved.as_ref().map_or(0.0, |w| w.0.lift(at));
    let two = kind.bike().is_some();
    if two {
        let s = &rider.0;
        left.leave(&mut commands, &rides, (choice.bike, choice.look(false)), [s.x, s.z], s.heading);
        let mut s = Scooter::new(at[0], at[1], heading, &ground.0);
        s.raise(lift, &ground.0);
        s.speed = speed;
        rider.0 = s;
    } else {
        if let Some(c) = &garage.car {
            left.leave(&mut commands, &rides, (choice.car, choice.look(true)), [c.x, c.z], c.heading);
        }
        let mut c = Car::new(at[0], at[1], heading, &ground.0);
        c.raise(lift);
        c.speed = speed;
        garage.car = Some(c);
        garage.kind = Some(kind);
        crate::inbox().events.extend_from_slice(&[CAR_SOUND, kind.voice() as f32, 0.0]);
    }
    choice.take(kind, paint);
    player.vehicle = if two { Vehicle::Scooter } else { Vehicle::Car }; // its own system takes over next tick
    for mut v in &mut seated {
        *v = if two { Visibility::Inherited } else { Visibility::Hidden };
    }
    if !two {
        for mut v in &mut body {
            *v = Visibility::Inherited;
        }
    }
}

/// The page's event for a car taken off the street: `a` is which of its own it sounds like.
pub(crate) const CAR_SOUND: f32 = 33.0;

/// Touching gentler than this only pushes, m/s.
const KNOCK: f32 = 0.8;

/// One fixed tick of everybody running into everybody, after all of them have moved.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn crash(
    mut commands: Commands,
    time: Res<Time<Fixed>>,
    (ground, obstacles, rides): (Option<Res<Ground>>, Option<Res<Obstacles>>, Res<Rides>),
    mut player: ResMut<Player>,
    rider: Option<ResMut<Rider>>,
    mut garage: ResMut<Garage>,
    choice: Res<Choice>,
    mut life: ResMut<Streetlife>,
    mut left: ResMut<Left>,
    mut row: ResMut<Row>,
    mut feel: ResMut<Feel>,
    mut sparks: ResMut<Sparks>,
    mut roots: Query<(&mut Transform, &mut Visibility, Has<CarBody>), Or<(With<ScooterBody>, With<CarBody>)>>,
) {
    let (Some(ground), Some(mut rider)) = (ground, rider) else { return };
    let dt = time.delta_secs();
    for m in left.0.iter_mut().filter(|m| !m.loose.resting()) {
        m.loose.step(obstacles.as_ref().map(|o| &o.walls), dt);
        life.strike(&mut m.loose.body);
    }
    let driving = player.vehicle == Vehicle::Car;
    let (kind, mut me) = match (player.vehicle, &garage.car) {
        (Vehicle::Scooter, _) if rider.0.clearance() < 0.6 => {
            let s = &rider.0;
            let way = s.heading - s.drift;
            (choice.bike, Body { at: [s.x, s.z], heading: s.heading, vel: [-way.sin() * s.speed, -way.cos() * s.speed], spin: 0.0, mass: choice.bike.class().mass(), half: half(choice.bike.class()) })
        }
        (Vehicle::Car, Some(c)) if c.clearance() < 0.9 => {
            let (sin, cos) = c.heading.sin_cos();
            (choice.car, Body { at: [c.x, c.z], heading: c.heading, vel: [-sin * c.speed - cos * c.slide, -cos * c.speed + sin * c.slide], spin: c.yaw, mass: choice.car.class().mass(), half: half(choice.car.class()) })
        }
        _ => return,
    };
    let from = me.at;
    let mut hardest = life.strike(&mut me);
    let mut felt = |closing: f32, at: P| {
        if hardest.is_none_or(|(h, _)| closing > h) {
            hardest = Some((closing, at));
        }
    };
    let long = me.half[0];
    let near = move |at: P, l: f32| (at[0] - from[0]).hypot(at[1] - from[1]) < long + l + 1.0;
    for m in &mut left.0 {
        if near(m.loose.body.at, m.loose.body.half[0]) && let Some(closing) = meet(&mut me, &mut m.loose.body) {
            if closing > KNOCK {
                m.loose.knock(closing, me.at);
            }
            felt(closing, m.loose.body.at);
        }
    }
    // One that stood at the shops, and the player's own other machine, stand about like the rest once they are hit.
    let mut k = 0;
    while k < row.near.len() {
        let (_, foot, dir, pick) = row.near[k];
        let (at, h) = spot(foot, dir);
        let (kind, paint) = parked_kind(pick);
        k += 1;
        if !near(at, 1.0) {
            continue;
        }
        let mut other = Loose::new(at, h, kind.class().mass(), half(kind.class()), true);
        if let Some(closing) = meet(&mut me, &mut other.body) {
            k -= 1;
            row.take(k);
            other.knock(closing, me.at);
            *left.leave(&mut commands, &rides, (kind, paint), at, h) = other;
            felt(closing, at);
        }
    }
    let other = if driving { Some(([rider.0.x, rider.0.z], rider.0.heading, (choice.bike, choice.look(false)))) } else { garage.car.as_ref().map(|c| ([c.x, c.z], c.heading, (choice.car, choice.look(true)))) };
    if let Some((at, h, what)) = other.filter(|o| near(o.0, 5.0)) {
        let mut hit = Loose::new(at, h, what.0.class().mass(), half(what.0.class()), driving);
        if let Some(closing) = meet(&mut me, &mut hit.body) {
            hit.knock(closing, me.at);
            *left.leave(&mut commands, &rides, what, at, h) = hit;
            felt(closing, at);
            if driving {
                // There is always a scooter to call (B): it waits in the map's far corner.
                rider.0 = Scooter::new(5.0, 5.0, 0.0, &ground.0);
            } else {
                garage.car = None;
            }
            for (mut t, mut v, is_car) in &mut roots {
                if is_car && !driving {
                    *v = Visibility::Hidden;
                } else if !is_car && driving {
                    *t = crate::rides::placed(&rider.0);
                }
            }
        }
    }
    let Some((closing, at)) = hardest else { return };
    if driving {
        let Some(c) = garage.car.as_mut() else { return };
        c.knocked(me.at, me.vel, me.spin);
        (player.speed, player.heading) = (c.speed, c.heading);
    } else {
        rider.0.knocked(me.at, me.vel, me.spin);
        player.speed = rider.0.speed;
    }
    (player.pos.x, player.pos.z) = (me.at[0], me.at[1]);
    if closing > KNOCK {
        feel.hit(closing * 0.8, Hit::Vehicle);
        let to = [at[0] - me.at[0], at[1] - me.at[1]];
        let far = to[0].hypot(to[1]).max(0.1);
        let reach = me.half[0].min(far * 0.6);
        sparks.burst(Vec3::new(me.at[0] + to[0] / far * reach, player.pos.y + if kind.bike().is_some() { 0.45 } else { 0.55 }, me.at[1] + to[1] / far * reach), closing, me.vel);
    }
}

/// Puts the machines left about where they are, on the ground, in the detail their distance asks for.
#[allow(clippy::type_complexity)]
fn draw(
    mut left: ResMut<Left>,
    player: Res<Player>,
    (ground, paved, rides, level): (Option<Res<Ground>>, Option<Res<Paved>>, Res<Rides>, Res<Level>),
    mut parts: Query<(&mut Mesh3d, &mut Transform, &mut Visibility)>,
) {
    let Some(ground) = ground else { return };
    for m in &mut left.0 {
        let b = &m.loose.body;
        let (at, f) = (b.at, [-b.heading.sin() * b.half[0] * 0.7, -b.heading.cos() * b.half[0] * 0.7]);
        let height = |x: f32, z: f32| ground.0.height_at(x, z);
        let lift = paved.as_ref().map_or(0.0, |w| w.0.lift(at));
        let climb = ((height(at[0] + f[0], at[1] + f[1]) - height(at[0] - f[0], at[1] - f[1])) / (1.4 * b.half[0])).atan();
        let detail = level.detail((player.pos.x - at[0]).hypot(player.pos.z - at[1]), m.detail).min(LODS - 1);
        if let Ok((mut mesh, mut t, _)) = parts.get_mut(m.root) {
            t.set_if_neq(lying(Vec3::new(at[0], height(at[0], at[1]) + lift, at[1]), Quat::from_rotation_y(b.heading) * Quat::from_rotation_x(climb), m.loose.fall));
            let want = rides.stood(m.kind, detail);
            if mesh.0 != *want {
                mesh.0 = want.clone();
            }
        }
        if detail.min(1) != m.detail.min(1) {
            for &w in &m.wheels {
                if let Ok((_, _, mut v)) = parts.get_mut(w) {
                    *v = if detail == 0 { Visibility::Inherited } else { Visibility::Hidden };
                }
            }
        }
        m.detail = detail;
    }
}

/// A machine on the ground at `foot`, fallen `fall` radians to its left: over onto its side, not into the road.
pub(crate) fn lying(foot: Vec3, turn: Quat, fall: f32) -> Transform {
    Transform::from_translation(foot + Vec3::Y * 0.28 * fall.sin().abs()).with_rotation(turn * Quat::from_rotation_z(fall))
}

// ---- Sparks and splinters ----

const SPARKS: usize = 40;

/// The bits that fly off in a crash, over and over the same few.
#[derive(Resource, Default)]
struct Sparks {
    /// Where, how fast, and seconds left, each.
    bits: Vec<(Vec3, Vec3, f32)>,
    next: usize,
    count: i32,
}

#[derive(Component)]
struct Spark(usize);

fn make_sparks(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let bit = meshes.add(Cuboid::new(0.035, 0.012, 0.07));
    // Hot metal, glass and paint.
    let looks = [([1.0, 0.62, 0.18], true), ([0.75, 0.82, 0.85], false), ([0.07, 0.07, 0.08], false)]
        .map(|([r, g, b], hot)| materials.add(StandardMaterial { base_color: Color::linear_rgb(r, g, b), emissive: if hot { LinearRgba::rgb(9_000.0, 4_200.0, 700.0) } else { LinearRgba::BLACK }, perceptual_roughness: 0.4, ..default() }));
    for k in 0..SPARKS {
        commands.spawn((Mesh3d(bit.clone()), MeshMaterial3d(looks[k % 3].clone()), Transform::default(), Visibility::Hidden, NotShadowCaster, Spark(k)));
    }
    commands.insert_resource(Sparks { bits: vec![default(); SPARKS], ..default() });
}

impl Sparks {
    /// A knock at `at`, as hard as `closing` m/s, on something moving at `vel`.
    fn burst(&mut self, at: Vec3, closing: f32, vel: P) {
        if closing < 2.5 {
            return;
        }
        for _ in 0..((closing * 2.0) as usize).min(SPARKS / 2) {
            self.count = self.count.wrapping_add(1);
            let r = |k: i32| hash(self.count, k, 9_201) * 2.0 - 1.0;
            let fling = Vec3::new(r(0), 0.7 + 0.6 * r(1), r(2)) * (1.2 + 0.28 * closing.min(16.0));
            self.bits[self.next] = (at, fling + Vec3::new(vel[0], 0.0, vel[1]) * 0.4, 0.7 + 0.4 * r(3));
            self.next = (self.next + 1) % SPARKS;
        }
    }
}

fn fly(time: Res<Time>, player: Res<Player>, mut sparks: ResMut<Sparks>, mut seen: Query<(&Spark, &mut Transform, &mut Visibility)>) {
    let dt = time.delta_secs();
    for (s, mut t, mut v) in &mut seen {
        let (at, vel, left) = &mut sparks.bits[s.0];
        if *left <= 0.0 {
            v.set_if_neq(Visibility::Hidden);
            continue;
        }
        *left -= dt;
        vel.y -= 9.81 * dt;
        *at += *vel * dt;
        // shortcut: the road is taken as level with the player's wheels, needs the ground's height here if it shows on slopes.
        if at.y < player.pos.y + 0.02 {
            (at.y, *vel) = (player.pos.y + 0.02, Vec3::new(vel.x * 0.5, vel.y.abs() * 0.3, vel.z * 0.5));
        }
        let spin = *left * 14.0 + s.0 as f32;
        *t = Transform::from_translation(*at).with_rotation(Quat::from_euler(EulerRot::XYZ, spin, spin * 0.7, spin * 1.3)).with_scale(Vec3::splat((*left * 3.0).min(1.0)));
        v.set_if_neq(Visibility::Inherited);
    }
}
