//! The chase camera: one arm (`saptara_sim::arm`) behind whatever the player moves by, held out of hillsides and
//! house walls. The paraglider has its own views (paraglide.rs).

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use bevy::prelude::*;
use saptara_sim::arm::{Arm, Ride};
use wasm_bindgen::prelude::*;

use crate::between::Shown;
use crate::feel::Feel;
use crate::foot;
use crate::vehicles::{self, Garage, Obstacles, Skyline};
use crate::{FollowCamera, Ground, Rider, Vehicle};

/// The field of view at rest, radians.
pub const VIEW: f32 = 55.0 / 57.295_78;

static CALM: AtomicBool = AtomicBool::new(false);

/// Whether the player asked for less motion: the camera then only follows, without tipping, widening or kicks.
#[wasm_bindgen]
pub fn set_calm(on: bool) {
    CALM.store(on, Ordering::Relaxed);
}

pub(crate) fn calm() -> bool {
    CALM.load(Ordering::Relaxed)
}

/// How far the camera still is from the player on its way in, 1 … 0, as `f32` bits.
static APPROACH: AtomicU32 = AtomicU32::new(0);

/// The way in from the front page: at 1 the camera stands high over the lake side of the player and looks north at
/// the range, as the page's picture does; at 0 it is behind the player, as always. The page moves it in between.
#[wasm_bindgen]
pub fn set_approach(left: f32) {
    APPROACH.store(left.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
}

/// Where the way in begins, from the player: metres east, up and south.
const FROM: Vec3 = Vec3::new(-150.0, 62.0, 210.0);

/// The camera `left` of the way out from its place behind the player.
fn approach(shot: Transform, player: Vec3, left: f32) -> Transform {
    // Height goes last, so the way down is over the roofs and not through them.
    let eye = shot.translation.lerp(player + FROM, left).with_y(shot.translation.y.lerp(player.y + FROM.y, left.powf(0.6)));
    let north = Transform::IDENTITY.looking_to(Vec3::new(0.05, -0.05, -1.0), Vec3::Y).rotation;
    Transform::from_translation(eye).with_rotation(shot.rotation.slerp(north, left * left * (3.0 - 2.0 * left)))
}

/// How far the camera keeps from the ground on its way in, metres.
const OFF_GROUND: f32 = 1.5;

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn follow_camera(
    shown: Res<Shown>,
    ground: Option<Res<Ground>>,
    sky: Option<Res<Skyline>>,
    obstacles: Option<Res<Obstacles>>,
    (rider, garage): (Option<Res<Rider>>, Res<Garage>),
    time: Res<Time>,
    mut feel: ResMut<Feel>,
    mut arm: Local<Arm>,
    mut camera: Query<(&mut Transform, &mut Projection), With<FollowCamera>>,
) {
    let Some(ground) = ground else { return };
    let p = shown.player;
    let (lean, ahead) = match p.vehicle {
        Vehicle::Scooter => (rider.as_ref().map_or(0.0, |r| r.0.lean), 0.28),
        Vehicle::Car => (0.0, 0.28),
        Vehicle::Plane => (garage.plane.as_ref().map_or(0.0, |p| p.bank), 0.0),
        _ => (0.0, 0.0),
    };
    let [hit, bump] = std::mem::take(&mut feel.jolt);
    if hit + bump > 0.0 {
        arm.knock(hit, bump);
    }
    // In a slide it looks half the way the car is going, not where its nose points.
    let heading = p.heading + if p.vehicle == Vehicle::Car { garage.car.as_ref().map_or(0.0, |c| 0.5 * c.drift()) } else { 0.0 };
    // On wheels it follows the road's climb, not how the machine stands on a bank or a kerb.
    let climb = if matches!(p.vehicle, Vehicle::Scooter | Vehicle::Car) { p.pitch.clamp(-0.3, 0.3) * (p.speed.abs() / 4.0).min(1.0) } else { p.pitch };
    let ride = Ride { at: p.pos.to_array(), heading, climb, lean, speed: p.speed, back: p.camera_back, up: p.camera_up, ahead };
    arm.follow(ride, p.vehicle as u8, CALM.load(Ordering::Relaxed), time.delta_secs());
    let floor = |x: f32, z: f32| vehicles::floor(&ground.0, sky.as_deref(), x, z);
    let parked = if p.vehicle == Vehicle::OnFoot { foot::parked(rider.as_deref(), &garage) } else { [None; 3] };
    arm.past(&parked[..2], time.delta_secs());
    let shot = arm.clear(obstacles.as_ref().map(|o| &o.walls), floor);
    let eye = Vec3::from(shot.eye);
    for (mut t, mut lens) in &mut camera {
        *t = Transform::from_translation(eye).looking_at(Vec3::from(shot.at), Vec3::Y);
        t.rotate_local_z(shot.roll);
        let left = f32::from_bits(APPROACH.load(Ordering::Relaxed));
        if left > 0.0 {
            *t = approach(*t, p.pos, left);
            t.translation.y = t.translation.y.max(floor(t.translation.x, t.translation.z) + OFF_GROUND);
        }
        if let Projection::Perspective(l) = &mut *lens {
            l.fov = VIEW + shot.wide;
        }
    }
}
