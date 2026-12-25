//! Drawing between ticks. The simulation moves 60 times a second and the screen at its own rate, so a ride shown
//! where its last tick left it judders against a camera that moves every frame. Each frame shows the player, and
//! the machine they ride, part of the way from the tick before to the last one instead.

use std::f32::consts::{PI, TAU};

use bevy::app::RunFixedMainLoop;
use bevy::app::RunFixedMainLoopSystems::{AfterFixedMainLoop, BeforeFixedMainLoop};
use bevy::prelude::*;

use crate::vehicles::{CarBody, PlaneBody};
use crate::{Player, ScooterBody};

pub fn plugin(app: &mut App) {
    app.init_resource::<Shown>()
        .add_systems(PostStartup, mark)
        .add_systems(RunFixedMainLoop, (settle.in_set(BeforeFixedMainLoop), show.in_set(AfterFixedMainLoop)))
        .add_systems(FixedLast, note);
}

/// The player as this frame shows them; `Player` is where the last tick left them.
#[derive(Resource, Default)]
pub struct Shown {
    pub player: Player,
    was: Player,
    now: Player,
}

/// On a ride's root (never on other players' copies, which move every frame): its place at the last two ticks and
/// where it was drawn. Not `Clone`, so the copies don't get it.
#[derive(Component, Default)]
struct Ticks {
    was: Transform,
    now: Transform,
    drawn: Transform,
}

/// Further than anything moves in a tick, metres: it was put down somewhere else.
const JUMP: f32 = 4.0;

#[allow(clippy::type_complexity)]
fn mark(mut commands: Commands, roots: Query<Entity, Or<(With<ScooterBody>, With<CarBody>, With<PlaneBody>)>>) {
    for e in &roots {
        commands.entity(e).insert(Ticks::default());
    }
}

/// Before the frame's ticks: everything back where the last one left it, or where it was put since.
fn settle(player: Res<Player>, mut shown: ResMut<Shown>, mut roots: Query<(&mut Transform, &mut Ticks)>) {
    if *player != shown.now {
        (shown.was, shown.now) = (*player, *player);
    }
    for (mut t, mut k) in &mut roots {
        if *t != k.drawn {
            (k.was, k.now) = (*t, *t);
        } else if k.drawn != k.now {
            *t = k.now;
        }
    }
}

/// After each tick.
fn note(player: Res<Player>, mut shown: ResMut<Shown>, mut roots: Query<(&Transform, &mut Ticks)>) {
    let near = shown.now.vehicle == player.vehicle && shown.now.pos.distance(player.pos) < JUMP;
    (shown.was, shown.now) = (if near { shown.now } else { *player }, *player);
    for (t, mut k) in &mut roots {
        (k.was, k.now) = (if k.now.translation.distance(t.translation) < JUMP { k.now } else { *t }, *t);
    }
}

/// After the frame's ticks: the share of a tick the clock is past the last one is the share of the way to show.
fn show(time: Res<Time<Fixed>>, mut shown: ResMut<Shown>, mut roots: Query<(&mut Transform, &mut Ticks)>) {
    let t = time.overstep_fraction();
    let (a, b) = (shown.was, shown.now);
    let mix = |a: f32, b: f32| a + (b - a) * t;
    shown.player = Player {
        pos: a.pos.lerp(b.pos, t),
        speed: mix(a.speed, b.speed),
        heading: a.heading + ((b.heading - a.heading + PI).rem_euclid(TAU) - PI) * t,
        pitch: mix(a.pitch, b.pitch),
        ..b
    };
    for (mut at, mut k) in &mut roots {
        k.drawn = Transform { translation: k.was.translation.lerp(k.now.translation, t), rotation: k.was.rotation.slerp(k.now.rotation, t), scale: k.now.scale };
        at.set_if_neq(k.drawn);
    }
}
