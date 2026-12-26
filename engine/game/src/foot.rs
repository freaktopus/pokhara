//! The player on foot (docs/specs/shared-world.md S6): walking and running, and F to get out of a vehicle or into
//! one of your own parked ones nearby. While on foot it writes `crate::Player` with `Vehicle::OnFoot`.
//!
//! The walking, gait and emotes are `saptara_sim::people`; this file reads the keys and poses the player's figure
//! (one of the street's people, crate::figure), as `avatars` does other players'.

use bevy::prelude::*;
use saptara_sim::people::{self, Footing, Gait, Parked, Paving, Pose, Stroll, Walker};
use saptara_sim::swim::{self, Swimmer};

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
    /// Swimming, where the lake is too deep to stand in.
    swim: Option<Swimmer>,
    /// How far below the land's own height they stand, wading, metres (eased).
    wade: f32,
}

impl Feet {
    /// The player's person in another look (the wardrobe's).
    pub(crate) fn dress(&mut self, commands: &mut Commands, f: &crate::figure::Figure) {
        self.body.dress(commands, f);
        self.gait = f.gait();
    }

    pub(crate) fn swimming(&self) -> bool {
        self.swim.is_some()
    }

    /// Into the lake, whose surface is at `level`.
    pub(crate) fn dive_in(&mut self, s: Swimmer, level: f32) {
        let w = &mut self.walker;
        *w = Walker::default();
        (w.x, w.y, w.z, w.heading, w.speed) = (s.x, level - swim::FEET - s.depth, s.z, s.heading, s.speed);
        self.swim = Some(s);
    }

    /// Where a swimmer on the surface stirs the water.
    pub(crate) fn ripple(&self) -> Option<Vec2> {
        self.swim.as_ref().filter(|s| s.depth < 0.4).map(|s| Vec2::new(s.x, s.z))
    }
}

/// How far behind and above the player the camera follows on foot, metres.
const CAMERA_BACK: f32 = 3.4;
const CAMERA_UP: f32 = 1.9;

fn spawn_player(mut commands: Commands, cast: Res<Cast>, wardrobe: Res<Wardrobe>) {
    let body = Body::spawn(&mut commands, &wardrobe.me, &cast);
    commands.insert_resource(Feet { walker: Walker::default(), gait: wardrobe.me.gait(), body, swim: None, wade: 0.0 }); // F places the walker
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
        garage.car.as_ref().map(|c| ([c.x, c.z], c.heading, garage.hull())),
        garage.plane.as_ref().filter(|p| p.on_ground).map(|p| ([p.x, p.z], p.heading, &PLANE_FEET[..])),
    ]
}

/// F: off the vehicle the player is in (it stops and stays parked) onto their feet beside it, or into the nearest
/// of their own parked vehicles within `people::ENTER` metres. A plane only lets you out on the ground.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn get_in_or_out(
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
            car.map(|c| ([c.x, c.z], c.heading, garage.hull())),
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

/// One fixed tick on foot: W A S D or the arrows walk as the camera sees it, Shift runs, Space jumps.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn walk(
    keys: Res<ButtonInput<KeyCode>>,
    ground: Option<Res<Ground>>,
    obstacles: Option<Res<Obstacles>>,
    paved: Option<Res<Paved>>,
    rider: Option<Res<Rider>>,
    garage: Res<Garage>,
    time: Res<Time<Fixed>>,
    chase: Res<crate::camera::Chase>,
    (life, left, row): (Res<crate::traffic::Streetlife>, Res<crate::wrecks::Left>, Res<crate::rides::Row>),
    (land, streets, mut feel): (Option<Res<crate::feel::Under>>, Option<Res<Streets>>, ResMut<crate::feel::Feel>),
    (lake, fleet, rowing): (Option<Res<crate::boats::Lake>>, Option<Res<crate::boats::Fleet>>, Option<Res<crate::boats::Rowing>>),
    mut player: ResMut<Player>,
    mut feet: ResMut<Feet>,
) {
    let Some(ground) = ground else { return };
    let feet = &mut *feet;
    // Off their feet, or put somewhere else since: not in the water there.
    if player.vehicle != Vehicle::OnFoot || feet.swim.as_ref().is_some_and(|s| (s.x, s.z) != (feet.walker.x, feet.walker.z)) {
        feet.swim = None;
    }
    if player.vehicle != Vehicle::OnFoot {
        return;
    }
    let down = |a: KeyCode, b: KeyCode| (keys.pressed(a) || keys.pressed(b)) as i8 as f32;
    let stroll = crate::travel::feet(&mut feet.walker).unwrap_or_else(|| {
        let ahead = down(KeyCode::KeyW, KeyCode::ArrowUp) - down(KeyCode::KeyS, KeyCode::ArrowDown);
        let left = down(KeyCode::KeyA, KeyCode::ArrowLeft) - down(KeyCode::KeyD, KeyCode::ArrowRight);
        let going = ahead != 0.0 || left != 0.0;
        // Whichever way the camera looks is forward.
        Stroll { forward: going as u8 as f32, face: going.then(|| chase.0.gaze() + left.atan2(ahead)), run: keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]), ..default() }
    });
    let (dt, level) = (time.delta_secs(), streets.as_ref().map_or(0.0, |s| s.level));
    let bed = |p: [f32; 2]| land.as_ref().and_then(|l| l.0.bed(p, &ground.0));
    let space = keys.pressed(KeyCode::Space) || keys.just_pressed(KeyCode::Space);
    if let Some(mut s) = feet.swim.take() {
        let deep = bed([s.x, s.z]).map_or(0.0, |b| b.1);
        if deep > swim::STAND || s.depth > 0.3 {
            let was = s.depth;
            s.step(stroll.face.filter(|_| stroll.forward != 0.0), stroll.run, space, deep, dt);
            if let Some(lake) = &lake {
                let d = crate::boats::off_boats(lake, fleet.as_deref(), rowing.as_deref(), [s.x, s.z], 0.35);
                (s.x, s.z) = (s.x + d[0], s.z + d[1]);
            }
            (s.x, s.z) = (s.x.clamp(1.0, ground.0.size_x - 1.0), s.z.clamp(1.0, ground.0.size_z - 1.0));
            if (was < 0.25) != (s.depth < 0.25) {
                feel.hit(1.5, crate::feel::Hit::Water); // under, or up for air
            }
            feet.dive_in(s, level);
            *player = on_foot(&feet.walker);
            return;
        }
        // Shallow enough to stand up.
        let at = footing(obstacles.as_deref(), paved.as_deref(), &[]);
        feet.walker = Walker::new(s.x, s.z, s.heading, &ground.0, &at);
        feet.walker.speed = s.speed;
        feet.wade = bed([s.x, s.z]).map_or(0.0, |b| b.0 - feet.walker.y);
    }
    if space {
        feet.walker.jump(); // held, it jumps again on landing; a tap within one frame still counts
    }
    let [a, b, c] = parked(rider.as_deref(), &garage);
    let [d, e, f, g, h, i, j, k] = crate::wrecks::around([feet.walker.x, feet.walker.z], &life, &left, &row);
    let solid = [a, b, c, d, e, f, g, h, i, j, k];
    let was = [feet.walker.x, feet.walker.z];
    // Into the lake feet may go, but not up onto the island's wall out of it.
    let at = Footing { lake: &[], ..footing(obstacles.as_deref(), paved.as_deref(), &solid) };
    feet.walker.step(stroll, dt, &ground.0, &at);
    let w = &mut feet.walker;
    let water = bed([w.x, w.z]);
    if let (Some(_), Some(lake)) = (water, &lake) {
        let d = crate::boats::off_boats(lake, fleet.as_deref(), rowing.as_deref(), [w.x, w.z], people::RADIUS);
        // Sliding along what is in the way; wedged, they stay.
        (w.x, w.z) = if d[0].hypot(d[1]) < 0.5 { (w.x + d[0], w.z + d[1]) } else { (was[0], was[1]) };
    }
    let depth = water.map_or(0.0, |b| b.1);
    let down = water.map_or(0.0, |b| (b.0 - (w.y - w.air)).min(0.0));
    feet.wade += (down - feet.wade) * (dt * 10.0).min(1.0);
    if depth > swim::DEEP && w.air <= 0.4 {
        let s = Swimmer::new(w.x, w.z, w.heading, w.speed);
        feel.hit(1.5 + 0.5 * w.speed.abs(), crate::feel::Hit::Water);
        feet.dive_in(s, level);
        *player = on_foot(&feet.walker);
        return;
    }
    // Water to the waist holds a runner back.
    w.speed = w.speed.min(people::RUN * (1.0 - 0.6 * (depth / swim::DEEP).min(1.0)));
    *player = on_foot(w);
    player.pos.y += feet.wade;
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
    let Feet { walker: w, gait, body, swim, .. } = &mut *feet;
    if let Some(s) = swim {
        afloat(body, &swim::pose(s.stroke, s.prone), s.prone, s.sink, shown.player.pos, shown.player.heading, &mut parts);
        return;
    }
    let mut pose = gait.pose(w.speed, emote, time.delta_secs());
    pose.leap(w.air);
    body.pose(&pose, shown.player.pos, shown.player.heading, &mut parts);
}

/// Puts a swimmer's figure in the water: `at` their feet as the player's are counted (`swim::FEET` under the surface when
/// not diving), upright to stretched out by `prone`, nose down or up as they `sink`.
pub(crate) fn afloat(body: &Body, pose: &Pose, prone: f32, sink: f32, at: Vec3, heading: f32, parts: &mut Query<&mut Transform>) {
    const MIDDLE: Vec3 = Vec3::new(0.0, 0.95, 0.0);
    body.pose(pose, at, heading, parts);
    if let Ok(mut t) = parts.get_mut(body.root) {
        t.rotation = Quat::from_rotation_y(heading) * Quat::from_rotation_x(-prone * (1.42 + 0.45 * sink));
        t.translation = at + Vec3::Y * (swim::FEET - 0.5 + 0.38 * prone) - t.rotation * (MIDDLE * t.scale);
    }
}
