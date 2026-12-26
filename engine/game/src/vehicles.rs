//! The player's vehicles besides the scooter: one car and one plane. C calls the car and B the scooter to the
//! player; the plane comes only at an airport, through the page's flight choice (airport.rs). Each has its own
//! handling, chase camera and collisions with houses.
//!
//! Whichever vehicle is active writes `crate::Player` every fixed tick; the others stay parked where they were left,
//! and a plane left in the air glides down and rests on the ground.

use std::f32::consts::TAU;

use bevy::prelude::*;
use saptara_sim::car::Car;
use saptara_sim::collide::Walls;
use saptara_sim::craft::Kind;
use saptara_sim::hands;
use saptara_sim::people::{self, Laid, Parked, Walker};
use saptara_sim::plane::{Plane, Stick};
use saptara_sim::shape::{self, P};
use saptara_sim::spawn;
use saptara_sim::{Heightfield, Scooter};

use crate::airport::{self, Airports, Flight};
use crate::boats;
use crate::city::{City, Streets};
use crate::feel;
use crate::rides::Choice;
use crate::foot::{self, Feet, Paved};
use crate::world::ScooterRider;
use crate::{Ground, Input, Player, Rider, ScooterBody, Vehicle};

/// The wide mountain grid around the city and its north-west corner, in the city's metres: planes fly over it.
#[derive(Resource)]
pub struct Skyline(pub Heightfield, pub Vec2);

/// What vehicles can't go through: house walls, and (when placing a called vehicle) the lake.
#[derive(Resource)]
pub struct Obstacles {
    pub walls: Walls,
    pub lake: Vec<P>,
}

/// The car and the plane, once called.
#[derive(Resource, Default)]
pub(crate) struct Garage {
    pub(crate) car: Option<Car>,
    pub(crate) plane: Option<Plane>,
    /// What the car is, when it is one taken off the street.
    pub(crate) kind: Option<crate::rides::Kind>,
    /// How far the driver's hands have taken over (`hands::wary`).
    help: f32,
    /// Picture only: how far the propeller has turned, radians.
    prop: f32,
}

impl Garage {
    /// The car as circles, for walls and feet.
    pub(crate) fn hull(&self) -> &'static [(f32, f32)] {
        self.kind.map_or(&CAR, |k| k.hull())
    }
}

#[derive(Component)]
pub(crate) struct CarBody;

/// Lamps lit only while braking.
#[derive(Component)]
pub(crate) struct BrakeLight;

#[derive(Component)]
pub(crate) struct PlaneBody;

#[derive(Component)]
pub(crate) struct Propeller;

/// The blur of a fast propeller, shown in place of its blades.
#[derive(Component)]
pub(crate) struct PropDisc;

#[derive(Component)]
pub(crate) struct PropBlades;

/// Each vehicle as circles for the house walls: offset along its heading and radius, metres.
pub const SCOOTER: [(f32, f32); 2] = [(0.45, 0.38), (-0.45, 0.38)];
pub const CAR: [(f32, f32); 2] = [(1.0, 0.84), (-1.0, 0.84)];
pub const PLANE: [(f32, f32); 1] = [(0.0, 3.5)];
/// The wide mountain grid is drawn this far down, under the city's sharper ground (city.rs).
const SKYLINE_DROP: f32 = 30.0;

pub fn plugin(app: &mut App) {
    app.init_resource::<Garage>()
        .add_systems(Startup, spawn_models)
        .add_systems(Update, (build_obstacles.run_if(resource_exists_and_changed::<Streets>), call).chain())
        .add_systems(FixedUpdate, (drive, fly));
}

/// The ground's height at (x, z) as drawn: the city's own ground, or the wide mountain grid around it.
pub fn floor(ground: &Heightfield, sky: Option<&Skyline>, x: f32, z: f32) -> f32 {
    let on = |g: &Heightfield, x: f32, z: f32| (0.0..=g.size_x).contains(&x) && (0.0..=g.size_z).contains(&z);
    let city = on(ground, x, z).then(|| ground.height_at(x, z));
    let far = sky.and_then(|s| on(&s.0, x - s.1.x, z - s.1.y).then(|| s.0.height_at(x - s.1.x, z - s.1.y) - SKYLINE_DROP));
    match (city, far) {
        (Some(a), Some(b)) => a.max(b),
        (a, b) => a.or(b).unwrap_or_else(|| ground.height_at(x, z)),
    }
}

/// The house walls in a grid, once per city.
fn build_obstacles(streets: Res<Streets>, mut commands: Commands) {
    let houses: Vec<(Vec<P>, f32)> = streets.houses.iter().map(|(ring, h)| (ring.iter().map(|p| p.to_array()).collect(), *h)).collect();
    commands.insert_resource(Obstacles { walls: Walls::new(&houses), lake: streets.lake.iter().map(|p| p.to_array()).collect() });
}

/// Where a called vehicle of radius `r` stands and which way it faces (`spawn::called`): off the houses, the lake and
/// the player's machine `left` behind, on the city's ground, on a road if one is near.
fn spot(at: Vec2, heading: f32, r: f32, obstacles: Option<&Obstacles>, paved: Option<&Paved>, left: Parked, ground: &Heightfield) -> (P, f32) {
    let edge = 60.0;
    let inside = |p: P| (edge..ground.size_x - edge).contains(&p[0]) && (edge..ground.size_z - edge).contains(&p[1]);
    let clear = |p: P| inside(p) && left.is_none_or(|(q, h, c)| people::reach(p, q, h, c) > r) && obstacles.is_none_or(|o| o.walls.clear(p, r) && !(o.lake.len() >= 3 && shape::contains(&o.lake, p)));
    let road = |p: P| paved.is_none_or(|w| matches!(w.0.at(p).0, Laid::Road(_)));
    let run = |p: P, h: f32| {
        let d = 27.0;
        // As wide as it is: a line along each side.
        let line = |k: f32| {
            let a = [p[0] + h.cos() * k, p[1] - h.sin() * k];
            obstacles.map_or(1.0, |o| o.walls.sight(a, [a[0] - h.sin() * d, a[1] - h.cos() * d], 0.0))
        };
        d * line(0.5 * r).min(line(-0.5 * r))
    };
    spawn::called(at.to_array(), heading, clear, road, run)
}

/// C and B bring the car or the scooter to the player and put them in it. P asks for a plane, which only an
/// airport has; the page's answer (`choose_flight`) puts the player in it on the runway.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn call(
    airports: Option<Res<Airports>>,
    (mut flight, rings): (ResMut<Flight>, Res<crate::rings::Rings>),
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time<Virtual>>,
    ground: Option<Res<Ground>>,
    sky: Option<Res<Skyline>>,
    (obstacles, paved, feet): (Option<Res<Obstacles>>, Option<Res<Paved>>, Option<Res<crate::foot::Feet>>),
    mut player: ResMut<Player>,
    mut rider: Option<ResMut<Rider>>,
    (mut garage, mut choice): (ResMut<Garage>, ResMut<Choice>),
    mut bodies: Query<(&mut Visibility, &mut Transform, Has<CarBody>), Or<(With<CarBody>, With<PlaneBody>)>>,
    mut rider_seen: Query<&mut Visibility, (With<ScooterRider>, Without<CarBody>, Without<PlaneBody>)>,
) {
    let Some(ground) = ground else { return };
    if ground.is_changed() {
        // A new city: back on the scooter, the car and plane not called yet.
        *garage = Garage::default();
        player.vehicle = Vehicle::Scooter;
        for (mut v, _, _) in &mut bodies {
            *v = Visibility::Hidden;
        }
        for mut v in &mut rider_seen {
            *v = Visibility::Inherited;
        }
    }
    let floor_at = |x: f32, z: f32| floor(&ground.0, sky.as_deref(), x, z);
    let kind = crate::inbox().flight.take(); // its own statement: choosing sends events, which lock the inbox again
    if rings.craft().is_some() || matches!(player.vehicle, Vehicle::Boat | Vehicle::Paraglider) || (player.vehicle == Vehicle::OnFoot && feet.is_some_and(|f| f.swimming())) {
        return; // F (or landing) must put us back on our feet before we can call a vehicle.
    }
    let chosen = kind.and_then(|kind| flight.choose(kind, airports.as_deref(), player.pos, &floor_at));
    let want = match chosen {
        Some(_) => Vehicle::Plane,
        None => {
            let want = [(KeyCode::KeyC, Vehicle::Car), (KeyCode::KeyP, Vehicle::Plane), (KeyCode::KeyB, Vehicle::Scooter)].into_iter().find(|(k, _)| keys.just_pressed(*k));
            let Some((_, want)) = want else { return };
            if time.is_paused() || flight.riding() {
                return; // a passenger only watches
            }
            if want == Vehicle::Plane {
                airport::ask(airports.as_deref(), player.pos);
                return;
            }
            if want == player.vehicle {
                return;
            }
            want
        }
    };
    let (at, mut h) = (Vec2::new(player.pos.x, player.pos.z), player.heading);
    let place = match want {
        Vehicle::Car => {
            let left = rider.as_ref().map(|r| ([r.0.x, r.0.z], r.0.heading, &SCOOTER[..]));
            let s;
            (s, h) = spot(at, h, 1.9, obstacles.as_deref(), paved.as_deref(), left, &ground.0);
            let mut car = Car::new(s[0], s[1], h, &ground.0);
            car.raise(paved.as_ref().map_or(0.0, |w| w.0.lift(s)));
            let place = Vec3::new(car.x, car.y, car.z);
            garage.car = Some(car);
            if garage.kind.take().is_some() && choice.own_again(true) {
                crate::inbox().events.extend_from_slice(&[crate::wrecks::CAR_SOUND, choice.car.voice() as f32, 0.0]);
            }
            place
        }
        Vehicle::Plane => {
            let Some(plane) = chosen else { return };
            let place = Vec3::new(plane.x, plane.y, plane.z);
            h = plane.heading;
            garage.plane = Some(plane);
            place
        }
        Vehicle::Scooter => {
            let Some(rider) = rider.as_mut() else { return };
            let left = garage.car.as_ref().map(|c| ([c.x, c.z], c.heading, garage.hull()));
            let s;
            (s, h) = spot(at, h, 0.8, obstacles.as_deref(), paved.as_deref(), left, &ground.0);
            rider.0 = Scooter::new(s[0], s[1], h, &ground.0);
            if choice.taken() {
                choice.own_again(false);
            }
            rider.0.raise(paved.as_ref().map_or(0.0, |w| w.0.lift(s)), &ground.0);
            Vec3::ZERO
        }
        Vehicle::OnFoot | Vehicle::Boat | Vehicle::Paraglider => return, // not keys: F, in foot.rs, boats.rs and paraglide.rs
    };
    player.vehicle = want;
    for mut v in &mut rider_seen {
        *v = if want == Vehicle::Scooter { Visibility::Inherited } else { Visibility::Hidden };
    }
    for (mut v, mut t, is_car) in &mut bodies {
        if want != Vehicle::Scooter && is_car == (want == Vehicle::Car) {
            *v = Visibility::Inherited;
            *t = Transform::from_translation(place).with_rotation(Quat::from_rotation_y(h));
        }
    }
}

/// The page's `respawn`: the player put down at once far away, on foot or on the scooter, at the nearest spot a
/// person (and a scooter) fits (`spawn::land`); the scooter comes along, parked a few steps off when on foot (out of
/// reach, so F at a boat stand takes a boat); the car and plane are sent away, which ends any flight; a boat is left, or with
/// `Vehicle::Boat` they sit in one on the lake just there. The city's tiles round the spot are rushed up (`City::rush`). Waits for a city still loading.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn respawn(
    ground: Option<Res<Ground>>,
    obstacles: Option<Res<Obstacles>>,
    paved: Option<Res<Paved>>,
    city: Option<ResMut<City>>,
    mut player: ResMut<Player>,
    mut feet: ResMut<Feet>,
    mut rider: Option<ResMut<Rider>>,
    mut garage: ResMut<Garage>,
    mut bodies: Query<&mut Visibility, (Or<(With<CarBody>, With<PlaneBody>)>, Without<ScooterRider>)>,
    mut rider_seen: Query<&mut Visibility, With<ScooterRider>>,
    mut scooter: Query<&mut Transform, With<ScooterBody>>,
    (lake, mut rowing): (Option<Res<boats::Lake>>, Option<ResMut<boats::Rowing>>),
) {
    let (Some(ground), Some(o), Some(paved), Some(rider)) = (ground, obstacles, paved, rider.as_mut()) else { return };
    if ground.is_changed() || o.is_changed() || paved.is_changed() {
        return; // a city arriving: its houses and paving aren't in yet
    }
    let Some((x, z, heading, vehicle)) = crate::inbox().respawn.take() else { return };
    let g = &ground.0;
    let at = foot::footing(Some(&o), Some(&paved), &[]); // the vehicles left behind are moved or sent away
    let edge = |p: P| (60.0..g.size_x - 60.0).contains(&p[0]) && (60.0..g.size_z - 60.0).contains(&p[1]);
    let fits = |p: P| edge(p) && o.walls.clear(p, 0.8) && !at.wet(p) && !crate::paraglide::among_wings(p);
    let riding = vehicle == Vehicle::Scooter as u8;
    let (me, s) = spawn::land([x, z], heading, riding, |p| edge(p) && at.free(p), fits);
    rider.0 = Scooter::new(s[0], s[1], heading, g);
    rider.0.raise(paved.0.lift(s), g); // on the road or footpath, not in it
    for mut t in &mut scooter {
        *t = crate::rides::placed(&rider.0);
    }
    *garage = Garage::default();
    for mut v in &mut bodies {
        *v = Visibility::Hidden;
    }
    for mut v in &mut rider_seen {
        *v = if riding { Visibility::Inherited } else { Visibility::Hidden };
    }
    if riding {
        *player = Player { pos: Vec3::new(s[0], rider.0.y, s[1]), speed: 0.0, heading, pitch: 0.0, vehicle: Vehicle::Scooter, camera_back: 6.0, camera_up: 2.6 };
    } else {
        feet.walker = Walker::new(me[0], me[1], heading, g, &at);
        *player = foot::on_foot(&feet.walker);
        if vehicle == Vehicle::Boat as u8 && let (Some(lake), Some(rowing)) = (lake, &mut rowing) {
            *player = rowing.set_out([x, z], heading, &lake);
        }
    }
    if let Some(mut city) = city {
        city.rush();
    }
}

/// One fixed tick of the car while the player drives it: handling, houses, then the picture.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn drive(
    ground: Option<Res<Ground>>,
    obstacles: Option<Res<Obstacles>>,
    input: Res<Input>,
    time: Res<Time<Fixed>>,
    mut player: ResMut<Player>,
    mut garage: ResMut<Garage>,
    mut body: Query<&mut Transform, With<CarBody>>,
    mut brakes: Query<&mut Visibility, With<BrakeLight>>,
    (keys, paved, land, mut feel): (Res<ButtonInput<KeyCode>>, Option<Res<Paved>>, Option<Res<feel::Under>>, ResMut<feel::Feel>),
) {
    let Some(ground) = ground else { return };
    if player.vehicle != Vehicle::Car {
        return;
    }
    let hull = garage.hull();
    let long = garage.kind.map_or(3.7, |k| k.class().size().0);
    let g = &mut *garage;
    let Some(car) = g.car.as_mut() else { return };
    let hand = if keys.pressed(KeyCode::Space) { 1.0 } else { 0.0 };
    let (afloat, came) = (car.depth > 0.0, car.speed.abs());
    let dt = time.delta_secs();
    let c = match &obstacles {
        // The handbrake is asking for a slide: then nobody else steers.
        Some(o) if hand == 0.0 => hands::wary(input.0, &mut g.help, &o.walls, [car.x, car.z], car.heading, car.speed, car.yaw, feel.brakes(), dt),
        _ => input.0,
    };
    car.step(c, hand, dt, &feel::under(&ground.0, land.as_deref(), paved.as_deref(), feel.wet));
    if let Some(o) = &obstacles {
        let (mut p, was) = ([car.x, car.z], car.speed.hypot(car.slide));
        if o.walls.nudge(&mut p, &mut car.heading, &mut car.speed, hull, c.steer, dt) {
            feel.hit(was - car.speed.abs(), feel::Hit::Wall);
            (car.x, car.z) = (p[0], p[1]);
            car.straighten();
        }
    }
    if car.depth > 0.0 && !afloat {
        feel.hit(came * 0.7, feel::Hit::Water);
    }

    // Its root lies on the ground under its wheels; rides.rs sways the body on its springs and turns the wheels.
    let (y, climb, tilt, _) = car.feet();
    for mut t in &mut body {
        t.translation = Vec3::new(car.x, y, car.z);
        t.rotation = Quat::from_rotation_y(car.heading) * Quat::from_rotation_x(climb) * Quat::from_rotation_z(tilt);
    }
    let braking = if c.brake > 0.0 { Visibility::Inherited } else { Visibility::Hidden };
    for mut v in &mut brakes {
        v.set_if_neq(braking);
    }
    *player = Player { pos: Vec3::new(car.x, car.y, car.z), speed: car.speed, heading: car.heading, pitch: climb * 0.7, vehicle: Vehicle::Car, camera_back: 5.65 + 0.5 * long + (long - 3.7).max(0.0) * 0.5, camera_up: 3.0 + (long - 3.7).max(0.0) * 0.35 };
}

/// One fixed tick of the plane: flown by the player or the scenic flight's autopilot, or gliding down on its own
/// once left in the air. A crash puts it back on its runway (airport.rs).
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn fly(
    airports: Option<Res<Airports>>,
    (mut flight, rings): (ResMut<Flight>, Res<crate::rings::Rings>),
    ground: Option<Res<Ground>>,
    sky: Option<Res<Skyline>>,
    obstacles: Option<Res<Obstacles>>,
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time<Fixed>>,
    mut player: ResMut<Player>,
    mut garage: ResMut<Garage>,
    mut body: Query<&mut Transform, (With<PlaneBody>, Without<Propeller>)>,
    mut prop: Query<&mut Transform, With<Propeller>>,
    mut looks: Query<(&mut Visibility, Has<PropDisc>), Or<(With<PropDisc>, With<PropBlades>)>>,
) {
    let Some(ground) = ground else { return };
    let g = &mut *garage;
    let Some(plane) = g.plane.as_mut() else { return };
    let floor_at = |x: f32, z: f32| floor(&ground.0, sky.as_deref(), x, z);
    let dt = time.delta_secs();
    let piloted = player.vehicle == Vehicle::Plane;
    let riding = piloted && (rings.craft().is_some() || flight.ride(plane, dt)); // rings.rs has flown it already
    let mut hit = false;
    if riding {
        // The autopilot flies the scenic flight's path, clear of everything.
    } else if piloted {
        let key = |k: KeyCode| keys.pressed(k) as i8 as f32;
        let stick = Stick {
            throttle: key(KeyCode::KeyW) - key(KeyCode::KeyS),
            pitch: key(KeyCode::ArrowDown) - key(KeyCode::ArrowUp),
            roll: (key(KeyCode::KeyA) + key(KeyCode::ArrowLeft)).min(1.0) - (key(KeyCode::KeyD) + key(KeyCode::ArrowRight)).min(1.0),
        };
        hit = plane.step(stick, dt, floor_at);
    } else if plane.on_ground && plane.speed == 0.0 {
        return; // parked
    } else {
        plane.glide(dt, floor_at);
    }
    // Houses: on the wheels it rolls around them; flying into one below its roof, or coming down on Phewa, is a
    // crash.
    if let Some(o) = obstacles.as_ref().filter(|_| !riding) {
        let (mut p, above) = ([plane.x, plane.z], plane.y - floor_at(plane.x, plane.z));
        if piloted && !plane.on_ground {
            hit |= o.walls.push(p, PLANE[0].1, above) != [0.0, 0.0];
        } else if o.walls.bump(&mut p, &mut plane.heading, &mut plane.speed, &PLANE, above) {
            (plane.x, plane.z) = (p[0], p[1]);
        }
        hit |= piloted && plane.on_ground && o.lake.len() >= 3 && shape::contains(&o.lake, [plane.x, plane.z]);
    }
    if piloted && !riding {
        flight.after(airports.as_deref(), plane, hit, dt, &floor_at);
    }
    let idle = if piloted || !plane.on_ground { 9.0 } else { 0.0 };
    g.prop = (g.prop + (idle + 55.0 * plane.throttle) * dt).rem_euclid(TAU);
    for mut t in &mut body {
        t.translation = Vec3::new(plane.x, plane.y, plane.z);
        t.rotation = Quat::from_rotation_y(plane.heading) * Quat::from_rotation_x(plane.pitch) * Quat::from_rotation_z(plane.bank);
    }
    for mut t in &mut prop {
        t.rotation = Quat::from_rotation_z(g.prop);
    }
    let fast = plane.throttle > 0.3;
    for (mut v, blur) in &mut looks {
        v.set_if_neq(if blur == fast { Visibility::Inherited } else { Visibility::Hidden });
    }
    if piloted {
        let (camera_back, camera_up) = if let Some(c) = rings.craft() { if c.kind == Kind::Helicopter { (13.0, 6.0) } else { (16.0, 4.4) } } else if riding { (24.0, 6.5) } else { (18.0, 5.0) }; // a passenger sees more around
        *player = Player { pos: Vec3::new(plane.x, plane.y, plane.z), speed: plane.speed, heading: plane.heading, pitch: plane.climb(), vehicle: Vehicle::Plane, camera_back, camera_up };
    }
}

/// The car's root; rides.rs builds the car onto it. The plane's is aircraft.rs's.
pub(crate) fn spawn_models(mut commands: Commands) {
    commands.spawn((Transform::default(), Visibility::Hidden, CarBody));
}
