//! The player on foot (docs/specs/shared-world.md S6): walking and running, and F to get out of a vehicle or into
//! one of your own parked ones nearby. While on foot it writes `crate::Player` with `Vehicle::OnFoot`.
//!
//! The walking, gait and emotes are `saptara_sim::people`; this file reads the keys and poses the player's figure
//! (one of the street's people, crate::figure), as `avatars` does other players'.

use bevy::prelude::*;
use saptara_sim::people::{self, Footing, Gait, Parked, Paving, Stroll, Walker};

use crate::city::Streets;
pub(crate) use crate::figure::{Body, Gesture};
use crate::figure::{Cast, Wardrobe};
use crate::vehicles::{self, BrakeLight, Garage, Obstacles, PropDisc};
use crate::world::ScooterRider;
use crate::{Ground, Player, Rider, ScooterBody, Vehicle};

pub fn plugin(app: &mut App) {
    app.add_systems(PostStartup, spawn_player)
        .add_systems(Update, (build_paving.run_if(resource_exists_and_changed::<Streets>), get_in_or_out, draw_player).chain())
        .add_systems(FixedUpdate, walk);
}

/// The city's raised road surfaces, for feet (and the people `avatars` draws).
#[derive(Resource)]
pub(crate) struct Paved(pub(crate) Paving);

/// The player's feet: where they walk, their stride, and their figure.
#[derive(Resource)]
pub(crate) struct Feet {
    pub(crate) walker: Walker,
    gait: Gait,
    body: Body,
}

impl Feet {
    /// The player's person in another look (the wardrobe's).
    pub(crate) fn dress(&mut self, commands: &mut Commands, f: &crate::figure::Figure) {
        self.body.dress(commands, f);
        self.gait = f.gait();
    }
}

/// How far behind and above the player the camera follows on foot, metres.
const CAMERA_BACK: f32 = 3.4;
const CAMERA_UP: f32 = 1.9;

fn spawn_player(mut commands: Commands, cast: Res<Cast>, wardrobe: Res<Wardrobe>) {
    let body = Body::spawn(&mut commands, &wardrobe.me, &cast);
    commands.insert_resource(Feet { walker: Walker::default(), gait: wardrobe.me.gait(), body }); // F places the walker
}

fn build_paving(streets: Res<Streets>, ground: Option<Res<Ground>>, mut commands: Commands) {
    let roads: Vec<(u8, Vec<[f32; 2]>)> = streets.roads.iter().map(|(k, l)| (*k, l.iter().map(|p| p.to_array()).collect())).collect();
    commands.insert_resource(Paved(Paving::new(&roads, |p| ground.as_ref().is_none_or(|g| crate::city::town(&g.0, streets.level, p.into())))));
}

/// What feet meet in this city, and the player's own vehicles parked in it (`parked`).
pub(crate) fn footing<'a>(obstacles: Option<&'a Obstacles>, paved: Option<&'a Paved>, parked: &'a [Parked<'a>]) -> Footing<'a> {
    Footing { walls: obstacles.map(|o| &o.walls), lake: obstacles.map_or(&[], |o| &o.lake), paving: paved.map(|p| &p.0), parked }
}

/// The plane as feet meet it, circles like `vehicles::PLANE`: the nose and propeller, the cabin with its wing
/// struts and wheels, and the tail. The wing and tailplane are over head height.
const PLANE_FEET: [(f32, f32); 4] = [(3.4, 0.95), (0.6, 1.5), (-1.8, 0.6), (-3.6, 0.5)];

/// The player's own vehicles standing about, as feet can't walk through them: the scooter, the car and the
/// plane while on the ground. Only meant while on foot (otherwise one of them is being ridden).
pub(crate) fn parked(rider: Option<&Rider>, garage: &Garage) -> [Parked<'static>; 3] {
    [
        rider.map(|r| ([r.0.x, r.0.z], r.0.heading, &vehicles::SCOOTER[..])),
        garage.car.as_ref().map(|c| ([c.x, c.z], c.heading, &vehicles::CAR[..])),
        garage.plane.as_ref().filter(|p| p.on_ground).map(|p| ([p.x, p.z], p.heading, &PLANE_FEET[..])),
    ]
}

/// F: off the vehicle the player is in (it stops and stays parked) onto their feet beside it, or into the nearest
/// of their own parked vehicles within `people::ENTER` metres. A plane only lets you out on the ground.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn get_in_or_out(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time<Virtual>>,
    ground: Option<Res<Ground>>,
    obstacles: Option<Res<Obstacles>>,
    paved: Option<Res<Paved>>,
    mut player: ResMut<Player>,
    mut feet: ResMut<Feet>,
    mut rider: Option<ResMut<Rider>>,
    mut garage: ResMut<Garage>,
    mut seated: Query<&mut Visibility, With<ScooterRider>>,
    mut lamps: Query<&mut Visibility, (Or<(With<BrakeLight>, With<PropDisc>)>, Without<ScooterRider>)>,
    mut scooter: Query<&mut Transform, With<ScooterBody>>,
) {
    let Some(ground) = ground else { return };
    if !keys.just_pressed(KeyCode::KeyF) || time.is_paused() {
        return;
    }
    let mut riding = |v: Vehicle| {
        for mut r in &mut seated {
            *r = if v == Vehicle::Scooter { Visibility::Inherited } else { Visibility::Hidden };
        }
    };
    if player.vehicle == Vehicle::OnFoot {
        let (car, plane) = (garage.car.as_ref(), garage.plane.as_ref().filter(|p| p.on_ground));
        let parked = [
            rider.as_ref().map(|r| ([r.0.x, r.0.z], r.0.heading, &vehicles::SCOOTER[..])),
            car.map(|c| ([c.x, c.z], c.heading, &vehicles::CAR[..])),
            plane.map(|p| ([p.x, p.z], p.heading, &vehicles::PLANE[..])),
        ];
        let Some(i) = people::nearest([feet.walker.x, feet.walker.z], &parked) else { return };
        player.vehicle = [Vehicle::Scooter, Vehicle::Car, Vehicle::Plane][i]; // its own system takes over next tick
        riding(player.vehicle);
        return;
    }
    // Stop it where it is, and step off on the right (`side` metres from its middle).
    let (spot, heading, side) = match player.vehicle {
        Vehicle::Scooter => {
            let Some(r) = rider.as_mut() else { return };
            let s = &mut r.0;
            s.park();
            for mut t in &mut scooter {
                *t = crate::rides::placed(s);
            }
            ([s.x, s.z], s.heading, 0.8)
        }
        Vehicle::Car => {
            let Some(c) = garage.car.as_mut() else { return };
            c.park();
            ([c.x, c.z], c.heading, 1.45)
        }
        Vehicle::Plane => {
            let Some(p) = garage.plane.as_mut().filter(|p| p.on_ground) else { return };
            (p.speed, p.throttle) = (0.0, 0.0);
            ([p.x, p.z], p.heading, 2.3) // clear of the tailplane, for the camera
        }
        _ => return, // on foot already, or a vehicle F doesn't handle here
    };
    for mut v in &mut lamps {
        *v = Visibility::Hidden; // the brake lights and the propeller's blur, which their systems leave as they were
    }
    let solid = parked(rider.as_deref(), &garage);
    let at = footing(obstacles.as_deref(), paved.as_deref(), &solid);
    let edge = |p: [f32; 2]| (2.0..ground.0.size_x - 2.0).contains(&p[0]) && (2.0..ground.0.size_z - 2.0).contains(&p[1]);
    let p = people::beside(spot, heading, side, |p| edge(p) && at.free(p));
    feet.walker = Walker::new(p[0], p[1], heading, &ground.0, &at);
    player.vehicle = Vehicle::OnFoot;
    riding(Vehicle::OnFoot);
    *player = on_foot(&feet.walker);
}

pub(crate) fn on_foot(w: &Walker) -> Player {
    Player { pos: Vec3::new(w.x, w.y, w.z), speed: w.speed, heading: w.heading, pitch: 0.0, vehicle: Vehicle::OnFoot, camera_back: CAMERA_BACK, camera_up: CAMERA_UP }
}

/// One fixed tick on foot: W/↑ forward, S/↓ back, A/← D/→ turn, Shift runs, Space jumps.
#[allow(clippy::too_many_arguments)]
fn walk(
    keys: Res<ButtonInput<KeyCode>>,
    ground: Option<Res<Ground>>,
    obstacles: Option<Res<Obstacles>>,
    paved: Option<Res<Paved>>,
    rider: Option<Res<Rider>>,
    garage: Res<Garage>,
    time: Res<Time<Fixed>>,
    mut player: ResMut<Player>,
    mut feet: ResMut<Feet>,
) {
    let Some(ground) = ground else { return };
    if player.vehicle != Vehicle::OnFoot {
        return;
    }
    let down = |a: KeyCode, b: KeyCode| (keys.pressed(a) || keys.pressed(b)) as i8 as f32;
    let stroll = crate::travel::feet(&mut feet.walker).unwrap_or(Stroll {
        forward: down(KeyCode::KeyW, KeyCode::ArrowUp) - down(KeyCode::KeyS, KeyCode::ArrowDown),
        turn: down(KeyCode::KeyA, KeyCode::ArrowLeft) - down(KeyCode::KeyD, KeyCode::ArrowRight),
        run: keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]),
    });
    if keys.pressed(KeyCode::Space) || keys.just_pressed(KeyCode::Space) {
        feet.walker.jump(); // held, it jumps again on landing; a tap within one frame still counts
    }
    let solid = parked(rider.as_deref(), &garage);
    feet.walker.step(stroll, time.delta_secs(), &ground.0, &footing(obstacles.as_deref(), paved.as_deref(), &solid));
    *player = on_foot(&feet.walker);
}

/// The player's figure, only while on foot: walking, running and the emote the page asks for.
fn draw_player(time: Res<Time>, (player, shown): (Res<Player>, Res<crate::between::Shown>), mut feet: ResMut<Feet>, mut parts: Query<&mut Transform>, mut seen: Query<&mut Visibility>) {
    let on = player.vehicle == Vehicle::OnFoot;
    if let Ok(mut v) = seen.get_mut(feet.body.root) {
        v.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    }
    if !on {
        return;
    }
    let emote = crate::inbox().emote;
    let Feet { walker: w, gait, body } = &mut *feet;
    let mut pose = gait.pose(w.speed, emote, time.delta_secs());
    pose.leap(w.air);
    body.pose(&pose, shown.player.pos, shown.player.heading, &mut parts);
}
