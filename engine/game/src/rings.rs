//! The story's ring flight: the player's aeroplane, helicopter or paraglider (`saptara_sim::craft`) through rings hung
//! along the real sights, at the page's word (`fly_rings`), which also shows the count and the clock (`ring_state`).
//! After the last ring, or once the time is up, a pilot takes over until the page has them put down somewhere.

use std::sync::Mutex;

use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use saptara_sim::craft::{Craft, Kind};
use saptara_sim::flight::{Course, Gate, Run};
use saptara_sim::plane::Plane;
use wasm_bindgen::prelude::*;

use crate::airport::Looks;
use crate::vehicles::{self, Garage, Skyline};
use crate::{Ground, Player, Vehicle};

static ASKED: Mutex<Option<Vec<f32>>> = Mutex::new(None);
const LIVE: usize = 8;
static NOW: Mutex<[f32; LIVE]> = Mutex::new([0.0; LIVE]);
static HAND: Mutex<[f32; 2]> = Mutex::new([0.0; 2]);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Starts a ring flight in the air, once a `respawn` under way is done: `[craft (0 aeroplane, 1 helicopter, 2 paraglider),
/// ring radius, seconds it may take, start x, y, z, then x, y, z per ring]`, metres, y over the sea.
#[wasm_bindgen]
pub fn fly_rings(course: Vec<f32>) {
    *lock(&NOW) = [0.0; LIVE];
    *lock(&HAND) = [0.0; 2];
    *lock(&ASKED) = (course.len() >= 9 && course.iter().all(|v| v.is_finite())).then_some(course);
}

/// The ring flight's numbers: rings in all (0 before it starts), the next one, rings caught, seconds, 1 once it is over,
/// and the next ring's direction (rad left of straight ahead), distance and height over the player, metres.
#[wasm_bindgen]
pub fn ring_state() -> Vec<f32> {
    lock(&NOW).to_vec()
}

/// How the mouse steers a ring flight, beside the keys: to the left and up, each -1..1.
#[wasm_bindgen]
pub fn steer_rings(left: f32, up: f32) {
    *lock(&HAND) = [left, up].map(|v| if v.is_finite() { v.clamp(-1.0, 1.0) } else { 0.0 });
}

struct Go {
    craft: Craft,
    course: Course,
    run: Run,
    limit: f32,
    /// The highest a player may climb.
    top: f32,
    marks: Vec<Entity>,
    /// The ring last caught, and seconds since.
    caught: Option<(usize, f32)>,
}

/// The ring flight under way, if any.
#[derive(Resource, Default)]
pub(crate) struct Rings(Option<Go>);

impl Rings {
    pub(crate) fn craft(&self) -> Option<&Craft> {
        self.0.as_ref().map(|g| &g.craft)
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Rings>().add_systems(Update, (begin, show).chain()).add_systems(FixedUpdate, fly.before(vehicles::fly).before(crate::paraglide::fly));
}

/// The craft as the plane's own numbers, for its picture, its sound and the camera.
fn as_plane(c: &Craft) -> Plane {
    Plane { pitch: c.pitch, bank: c.bank, speed: c.speed, throttle: (0.6 + 0.03 * c.climb).clamp(0.4, 1.0), ..Plane::flying(c.at[0], c.at[1], c.at[2], c.heading) }
}

fn begin(mut commands: Commands, mut rings: ResMut<Rings>, looks: Res<Looks>, mut player: ResMut<Player>, mut garage: ResMut<Garage>, mut planes: Query<&mut Visibility, With<vehicles::PlaneBody>>) {
    // Put down somewhere else: the flight is over.
    if rings.0.is_some() && !matches!(player.vehicle, Vehicle::Plane | Vehicle::Paraglider)
        && let Some(old) = rings.0.take()
    {
        old.marks.into_iter().for_each(|e| commands.entity(e).despawn());
    }
    if crate::inbox().respawn.is_some() {
        return;
    }
    let Some(d) = lock(&ASKED).take() else { return };
    if let Some(old) = rings.0.take() {
        old.marks.into_iter().for_each(|e| commands.entity(e).despawn());
    }
    let kind = [Kind::Aeroplane, Kind::Helicopter, Kind::Paraglider][(d[0].max(0.0) as usize).min(2)];
    let start = [d[3], d[4], d[5]];
    let course = Course::new(start, d[6..].as_chunks::<3>().0.to_vec(), d[1]);
    let first = course.rings[0];
    let craft = Craft::new(kind, start, (start[0] - first[0]).atan2(start[2] - first[2]));
    player.vehicle = if kind == Kind::Paraglider { Vehicle::Paraglider } else { Vehicle::Plane };
    player.pos = Vec3::from(start);
    garage.plane = (kind != Kind::Paraglider).then(|| as_plane(&craft));
    for mut v in &mut planes {
        *v = if garage.plane.is_some() { Visibility::Inherited } else { Visibility::Hidden };
    }
    let marks = course
        .rings
        .iter()
        .zip(&course.normals)
        .map(|(at, normal)| {
            let place = Transform::from_translation(Vec3::from(*at)).with_rotation(Quat::from_rotation_arc(Vec3::Y, Vec3::from(*normal))).with_scale(Vec3::splat(d[1]));
            commands.spawn((Mesh3d(looks.ring.clone()), MeshMaterial3d(looks.ahead.clone()), place, Visibility::Hidden, NotShadowCaster)).id()
        })
        .collect();
    let top = course.rings.iter().map(|r| r[1]).fold(start[1], f32::max) + 90.0;
    rings.0 = Some(Go { craft, course, run: Run::default(), limit: d[2], top, marks, caught: None });
}

/// One fixed tick: the player's four directions, or the pilot's once it is over. It begins when the streets below stand.
#[allow(clippy::too_many_arguments)]
fn fly(mut rings: ResMut<Rings>, city: Option<Res<crate::city::City>>, ground: Option<Res<Ground>>, sky: Option<Res<Skyline>>, keys: Res<ButtonInput<KeyCode>>, time: Res<Time<Fixed>>, mut garage: ResMut<Garage>) {
    let (Some(ground), Some(go)) = (ground, rings.0.as_mut()) else { return };
    if go.run.seconds == 0.0 && city.is_some_and(|c| c.rushing()) {
        return;
    }
    let (dt, last) = (time.delta_secs(), go.course.rings.len() - 1);
    let over = go.run.done(&go.course) || go.run.seconds >= go.limit;
    let down = |a: KeyCode, b: KeyCode| (keys.pressed(a) || keys.pressed(b)) as i8 as f32;
    let hand = if over {
        [0.3, if go.craft.kind == Kind::Paraglider { 0.6 } else { 0.1 }] // round over the lake, for the view
    } else {
        let [left, up] = *lock(&HAND);
        [left + down(KeyCode::KeyA, KeyCode::ArrowLeft) - down(KeyCode::KeyD, KeyCode::ArrowRight), up + down(KeyCode::KeyW, KeyCode::ArrowUp) - down(KeyCode::KeyS, KeyCode::ArrowDown)]
    };
    let (was, home) = (go.craft.at, go.course.rings[go.run.next.min(last)]);
    go.craft.step(hand, home, go.top, dt, |x, z| vehicles::floor(&ground.0, sky.as_deref(), x, z));
    if !over && let Some(Gate::Through(k)) = go.run.step(&go.course, was, go.craft.at, dt) {
        go.caught = Some((k, 0.0));
    }
    if garage.plane.is_some() {
        garage.plane = Some(as_plane(&go.craft));
    }
    let next = go.course.rings[go.run.next.min(last)];
    let (off, far) = go.craft.bearing(next);
    *lock(&NOW) = [last as f32 + 1.0, go.run.next as f32, go.run.passed as f32, go.run.seconds, over as u8 as f32, off, far, next[1] - go.craft.at[1]];
}

/// The next ring gold and breathing, the two after it paler to show the line; one flown through opens and is gone.
fn show(mut rings: ResMut<Rings>, time: Res<Time>, looks: Res<Looks>, mut marks: Query<(&mut Visibility, &mut MeshMaterial3d<StandardMaterial>, &mut Transform)>) {
    let Some(go) = rings.0.as_mut() else { return };
    let over = go.run.seconds >= go.limit;
    if let Some((_, since)) = &mut go.caught {
        *since += time.delta_secs();
    }
    for (k, e) in go.marks.iter().enumerate() {
        let Ok((mut seen, mut look, mut place)) = marks.get_mut(*e) else { continue };
        let burst = go.caught.filter(|c| c.0 == k && c.1 < 0.4).map(|c| c.1 / 0.4);
        let ahead = !over && (go.run.next..go.run.next + 3).contains(&k);
        seen.set_if_neq(if ahead || burst.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        let next = k == go.run.next || burst.is_some();
        let want = if next { &looks.next } else { &looks.ahead };
        if look.0 != *want {
            look.0 = want.clone();
        }
        let size = burst.map_or(if next { 1.0 + 0.05 * (time.elapsed_secs() * 3.5).sin() } else { 1.0 }, |t| 1.0 + 0.7 * t);
        place.scale = Vec3::splat(go.course.radius * size);
    }
}
