//! What the player can hear going by, for the page's sound (src/core/passing.ts): the loudest few of the street's
//! traffic, the boatmen's boats and other players' rides, ten times a second. The page moves them on in between.

use std::time::Duration;

use bevy::prelude::*;
use bevy::time::common_conditions::on_timer;
use wasm_bindgen::prelude::*;

use crate::avatars::Others;
use crate::boats::Fleet;
use crate::traffic::Streetlife;
use crate::{Ground, Player};

/// One that sounds: id, kind (`SCOOTER`…), x, y, z, speed (m/s), heading (rad), and in a boat the stroke (0..1).
pub(crate) type Sounding = [f32; 8];
pub(crate) const SCOOTER: f32 = 0.0;
pub(crate) const MOTORBIKE: f32 = 1.0;
pub(crate) const CAR: f32 = 2.0;
pub(crate) const ELECTRIC: f32 = 3.0;
pub(crate) const DIESEL: f32 = 4.0;
pub(crate) const BOAT: f32 = 5.0;
pub(crate) const HEAVY: f32 = 6.0;
pub(crate) const FAST: f32 = 7.0;
/// How far each carries, against the others.
const LOUD: [f32; 8] = [0.8, 1.0, 0.7, 0.4, 1.3, 0.12, 1.6, 0.9];
const MOST: usize = 8;
const REACH: f32 = 140.0;

pub fn plugin(app: &mut App) {
    app.add_systems(PostUpdate, listen.run_if(on_timer(Duration::from_millis(100))));
}

fn listen(player: Res<Player>, ground: Option<Res<Ground>>, streets: Option<Res<Streetlife>>, fleet: Option<Res<Fleet>>, others: Option<Res<Others>>, mut all: Local<Vec<Sounding>>) {
    let Some(ground) = ground else { return };
    all.clear();
    if let Some(s) = streets {
        s.sounding(&mut all);
    }
    if let Some(f) = fleet {
        f.sounding(&mut all);
    }
    if let Some(o) = others {
        o.sounding(&mut all);
    }
    for r in all.iter_mut() {
        r[3] = ground.0.height_at(r[2], r[4]);
    }
    let far = |r: &Sounding| player.pos.distance_squared(Vec3::new(r[2], r[3], r[4]));
    all.retain(|r| far(r) < REACH * REACH);
    let loud = |r: &Sounding| (LOUD[r[1] as usize] * (0.4 + r[5].abs() / 10.0)).powi(2) / far(r).max(4.0);
    all.sort_unstable_by(|a, b| loud(b).total_cmp(&loud(a)));
    all.truncate(MOST);
    let near = &mut crate::inbox().near;
    near.clear();
    near.extend(all.iter().flatten());
}

/// The loudest few rides near the player, loudest first: `[id, kind, x, y, z, speed, heading, stroke]` each, new ten
/// times a second (docs/specs/shared-world.md).
#[wasm_bindgen]
pub fn sounds_near() -> Vec<f32> {
    crate::inbox().near.clone()
}
