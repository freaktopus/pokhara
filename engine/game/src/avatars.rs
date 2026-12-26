//! Other players in the shared world (docs/specs/shared-world.md S3, S5): drawn on foot or in their vehicles from
//! the records `set_others` hands over, moving smoothly, with emotes; and where each shows on screen, for the
//! page's name tags and speech bubbles.
//!
//! Each snapshot is kept per player (`saptara_sim::people::Track`) and they are drawn `DELAY` behind, between
//! two snapshots. On foot they are a person like the player (crate::figure) in one of a few looks; riding, their own
//! choice of two-wheeler (figure.rs seats a rider on it) or car (rides.rs `dress`), a copy of the player's plane, or a doonga with a paddler. Every copy
//! shares its meshes and materials.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use saptara_sim::people::{self, DELAY, Gait, Seen, Track};

use crate::boats::{Kit, Rowing};
use crate::figure::{self, Cast, Wardrobe};
use crate::foot::{Body, Gesture, Paved};
use crate::hear::{self, Sounding};
use saptara_sim::swim;

use crate::paraglide::{self, SailMaterial};
use crate::rides::Kind;
use crate::vehicles::{self, PlaneBody, Skyline};
use crate::{FollowCamera, Ground, Player};

pub fn plugin(app: &mut App) {
    app.init_resource::<Crowd>()
        .add_systems(PostStartup, setup)
        .add_systems(Update, (hear, draw).chain())
        .add_systems(PostUpdate, on_screen.after(bevy::transform::TransformSystems::Propagate));
}

/// Ids from here up aren't players but the city's named people (src/core/characters.ts), standing at their places;
/// the last two digits are what they look like, one of the street's people (`figure::dress`).
const NAMED: u32 = 10_000_000;

/// How somebody sits on the edge of a chautari's paved top, their feet on the step below (landmark.rs `chautari`).
const EDGE: figure::Seat = figure::Seat { hips: Vec3::new(0.0, 0.13, 0.0), feet: [Vec3::new(-0.14, -0.39, -0.42), Vec3::new(0.13, -0.39, -0.36)], hands: None, bow: Some(0.12), knees_out: 0.03, up: false };
/// From its middle to where they sit, at most, metres.
const EDGE_REACH: f32 = 3.0;

/// Beyond these (metres from the player) someone isn't drawn: on a scooter, in a car, in a plane, on foot.
const SHOW: [f32; 4] = [400.0, 400.0, 3_000.0, 160.0];
/// Name tags show this close (S3).
const TAGGED: f32 = 150.0;
/// The page's tag point over each: 0.4 m over a rider's helmet, a car's roof, a plane's fin, a head (metres up).
const TAG: [f32; 4] = [2.3, 1.95, 3.7, 2.15];
/// At most this many other players (a world holds 40): records past it are dropped.
const MOST: usize = 64;

/// Where other players are on the ground (on foot, on a scooter or in a car), for the street's traffic to stop for.
#[derive(Resource, Default)]
pub(crate) struct Crowd(pub(crate) Vec<[f32; 2]>);

#[derive(Resource)]
pub(crate) struct Others {
    list: Vec<Other>,
    /// A hidden copy of the player's own plane, to copy for each player flying.
    plane: Entity,
    /// Which two-wheeler and car each player has, by id (`rides::machine`), when they aren't the first of each.
    machines: std::collections::HashMap<u32, u8>,
    /// A propeller's blur, for their planes (the copies' blades stand still).
    blur: (Handle<Mesh>, Handle<StandardMaterial>),
}

impl Others {
    /// Everyone on a scooter, in a car or in a boat, for crate::hear.
    pub(crate) fn sounding(&self, out: &mut Vec<Sounding>) {
        out.extend(self.list.iter().filter_map(|x| {
            let s = x.shown?;
            let voice = match s.vehicle {
                0 => hear::SCOOTER,
                1 if matches!(crate::rides::machine(x.machines, true), Kind::Crossover | Kind::Compact) => hear::ELECTRIC,
                1 if matches!(crate::rides::machine(x.machines, true), Kind::Coupe | Kind::Tourer) => hear::FAST,
                1 => hear::CAR,
                4 => hear::BOAT,
                _ => return None,
            };
            let stroke = x.boat.as_ref().filter(|_| s.vehicle == 4).map_or(0.0, |b| b.stroke());
            Some([2_000.0 + x.id as f32, voice, s.x, 0.0, s.z, s.speed, s.heading, stroke])
        }));
    }
}

struct Other {
    id: u32,
    track: Track,
    gait: Gait,
    /// Seated: how far their arms are in an emote, 0..1.
    arms: f32,
    /// How far their head is turned to the viewer, radians to the left, and how much that counts, 0..1.
    heed: Vec2,
    heard: bool,
    machines: u8,
    body: Body,
    /// Their scooter, car and plane, built the first time they ride each; and the plane's blur.
    rides: [Option<Entity>; 3],
    blur: Option<Entity>,
    boat: Option<Rowing>,
    glider: Option<paraglide::Rig>,
    /// Where they were last drawn, if they were, for `on_screen`.
    shown: Option<Seen>,
}

impl Other {
    fn leave(&self, commands: &mut Commands) {
        for e in std::iter::once(self.body.root).chain(self.rides.into_iter().flatten()).chain(self.boat.as_ref().map(|b| b.root)).chain(self.glider.as_ref().map(|g| g.root)) {
            commands.entity(e).despawn();
        }
    }
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    plane: Single<Entity, With<PlaneBody>>,
) {
    let plane = copy(&mut commands, *plane, Transform::default(), Visibility::Hidden);
    let blur = (meshes.add(Cylinder::new(0.97, 0.004)), materials.add(StandardMaterial { base_color: Color::srgba(0.12, 0.12, 0.12, 0.16), alpha_mode: AlphaMode::Blend, unlit: true, ..default() }));
    commands.insert_resource(Others { list: Vec::new(), plane, machines: default(), blur });
}

/// A copy of a model with all its parts, sharing their meshes and materials. The player's own markers (which
/// their vehicle systems move them by) aren't `Clone`, so they don't come along.
fn copy(commands: &mut Commands, model: Entity, at: Transform, seen: Visibility) -> Entity {
    commands.entity(model).clone_and_spawn_with_opt_out(|b| {
        b.linked_cloning(true);
    })
    .insert((at, seen))
    .id()
}

/// Takes the page's latest records: a snapshot for each player, figures for newcomers, and goodbye to anyone no
/// longer in them.
fn hear(mut commands: Commands, real: Res<Time<Real>>, cast: Res<Cast>, mut wardrobe: ResMut<Wardrobe>, mut meshes: ResMut<Assets<Mesh>>, mut others: ResMut<Others>) {
    let looks = crate::inbox().looks.take();
    if let Some(looks) = looks {
        // Whoever changed comes back in their new clothes with the next records.
        let changed = wardrobe.hear(&looks, &cast, &mut meshes);
        others.list.retain(|x| {
            let stays = !changed.contains(&(x.id as usize));
            if !stays {
                x.leave(&mut commands);
            }
            stays
        });
    }
    let (records, machines) = { let mut mail = crate::inbox(); (mail.others.take(), mail.others_rides.take()) };
    let o = &mut *others;
    if let Some(m) = machines {
        o.machines = m.as_chunks::<2>().0.iter().map(|r| (r[0] as u32, r[1] as u8)).collect();
    }
    let Some(records) = records else { return };
    let now = real.elapsed_secs_f64();
    for x in &mut o.list {
        x.heard = false;
    }
    for r in records.as_chunks::<8>().0 {
        // From the network: only whole, finite records.
        if !r.iter().all(|v| v.is_finite()) || !(0.0..=255.0).contains(&r[5]) || r[0] < 0.0 {
            continue;
        }
        let id = r[0] as u32;
        let i = match o.list.iter().position(|x| x.id == id) {
            Some(i) => i,
            None if o.list.len() < MOST => {
                // Harka and Aakash are met face to face; the others only pass.
                let named = id.checked_sub(NAMED).map(|n| n as usize % 100).map(|n| figure::figure(&cast, &figure::Dress { close: matches!(n, 2 | 4), ..figure::dress(n) }, &mut meshes));
                let look = named.as_ref().unwrap_or_else(|| wardrobe.other(id as usize));
                let body = Body::spawn(&mut commands, look, &cast);
                if named.is_some() || figure::waits(id) {
                    commands.entity(body.root).insert(figure::Heeds::of(id));
                }
                o.list.push(Other { id, track: Track::default(), gait: look.gait(), arms: 0.0, heed: Vec2::ZERO, heard: false, machines: 0, body, rides: [None; 3], blur: None, boat: None, glider: None, shown: None });
                o.list.len() - 1
            }
            None => continue,
        };
        let x = &mut o.list[i];
        // Another machine than last time: the old one goes, the new one is built when they next ride it.
        let has = o.machines.get(&id).copied().unwrap_or(0);
        if has != std::mem::replace(&mut x.machines, has) {
            for e in x.rides[..2].iter_mut().filter_map(Option::take) {
                commands.entity(e).despawn();
            }
        }
        x.track.push(now, Seen { emote: if r[7] <= f32::from(people::TALK) { r[7] as u8 } else { 0 }, ..Seen::from_record(r) });
        x.heard = true;
    }
    o.list.retain(|x| {
        if !x.heard {
            x.leave(&mut commands);
        }
        x.heard
    });
}

/// Puts everyone where they were `DELAY` ago: walking, running or doing their emote on foot, or riding.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn draw(
    mut commands: Commands,
    time: Res<Time>,
    real: Res<Time<Real>>,
    player: Res<Player>,
    ground: Option<Res<Ground>>,
    sky: Option<Res<Skyline>>,
    (paved, under): (Option<Res<Paved>>, Option<Res<crate::feel::Under>>),
    (boats, wings, mut sails): (Option<Res<Kit>>, Option<Res<paraglide::Kit>>, ResMut<Assets<SailMaterial>>),
    (cast, wardrobe, rides, chautaris, eye): (Res<Cast>, Res<Wardrobe>, Res<crate::rides::Rides>, Option<Res<crate::landmarks::Chautaris>>, Query<&GlobalTransform, With<FollowCamera>>),
    mut others: ResMut<Others>,
    mut crowd: ResMut<Crowd>,
    mut parts: Query<&mut Transform>,
    mut seen: Query<&mut Visibility>,
    mut gestures: Query<&mut Gesture>,
) {
    let Some(ground) = ground else { return };
    let t = real.elapsed_secs_f64() - DELAY;
    let Others { list, plane, blur, .. } = &mut *others;
    let mut show = |e: Entity, on: bool| {
        if let Ok(mut v) = seen.get_mut(e) {
            v.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
        }
    };
    crowd.0.clear();
    for x in list.iter_mut() {
        let Some(s) = x.track.at(t) else { continue };
        let v = s.vehicle as usize; // 0 scooter, 1 car, 2 plane, 3 on foot, 4 boat, 5 paraglider
        // On the ground as this city has it here: feet and wheels on the road or footpath, as the player's own are.
        // Planes (and anything newer) are where they say.
        let lift = if matches!(v, 0 | 1 | 3) { paved.as_ref().map_or(0.0, |p| p.0.lift([s.x, s.z])) } else { 0.0 };
        let mut at = Vec3::new(s.x, if v == 2 || v > 3 { s.y } else { ground.0.stand_at(s.x, s.z, lift) }, s.z);
        // A jump shows as their own y rising over the ground; small differences (a kerb eased differently) don't.
        let lake = if v == 3 { under.as_ref().and_then(|l| l.0.bed([s.x, s.z], &ground.0)) } else { None };
        let swims = lake.is_some_and(|(_, depth)| depth > swim::STAND);
        if let Some((bed, _)) = lake {
            at.y = if swims { s.y } else { bed };
        }
        let up = if v == 3 && lake.is_none() { ((s.y - at.y - 0.15) * 1.45).clamp(0.0, 2.0) } else { 0.0 };
        at.y += up;
        x.shown = (at.distance(player.pos) < SHOW[if v == 5 { 2 } else { v.min(3) }]).then_some(Seen { y: at.y, ..s });
        if x.shown.is_some() && matches!(v, 0 | 1 | 3) {
            crowd.0.push([s.x, s.z]);
        }
        let drawn = |k: usize| x.shown.is_some() && v == k;
        if drawn(4) && let Some(kit) = boats.as_ref() {
            let id = x.id as usize;
            let boat = x.boat.get_or_insert_with(|| kit.remote(&mut commands, id, wardrobe.other(id), &cast));
            boat.remote_pose(&s, time.elapsed_secs(), &mut parts);
            show(boat.root, true);
        } else if let Some(boat) = &x.boat {
            show(boat.root, false);
        }
        if drawn(5) && let Some(kit) = wings.as_ref() {
            let id = x.id as usize;
            let glider = x.glider.get_or_insert_with(|| kit.remote(&mut commands, &mut sails, id, wardrobe.other_riding(id), &cast));
            let floor = |x: f32, z: f32| vehicles::floor(&ground.0, sky.as_deref(), x, z);
            let behind = floor(s.x + s.heading.sin() * 6.5, s.z + s.heading.cos() * 6.5);
            glider.remote_pose(&s, s.y - floor(s.x, s.z), behind, time.delta_secs(), &mut parts, &mut sails);
            show(glider.root, true);
        } else if let Some(glider) = &x.glider {
            show(glider.root, false);
        }
        let standing = drawn(3) || (x.shown.is_some() && v > 5);
        show(x.body.root, standing);
        if standing && swims {
            let prone = (s.speed / 0.8).clamp(0.0, 1.0);
            let stroke = (real.elapsed_secs_f64() * f64::from(0.35 + 0.3 * prone) + f64::from(x.id % 7) * 0.31).fract() as f32;
            crate::foot::afloat(&x.body, &swim::pose(stroke, prone), prone, 0.0, at, s.heading, &mut parts);
        } else if standing {
            let mut pose = x.gait.pose(if v == 3 { s.speed } else { 0.0 }, s.emote, time.delta_secs());
            // The place's own people turn their head to whoever looks at them from close by; the eyes do the rest.
            if (x.id >= NAMED || figure::waits(x.id)) && let Ok(eye) = eye.single() {
                let to = eye.translation() - at;
                let turn = ((-to.x).atan2(-to.z) - s.heading + PI).rem_euclid(TAU) - PI;
                let near = to.xz().length() < figure::HEEDS && turn.abs() < 1.9;
                let aim = if near { Vec2::new((turn * 0.85).clamp(-0.95, 0.95), 1.0) } else { Vec2::ZERO };
                x.heed = x.heed.lerp(aim, 1.0 - (-5.0 * time.delta_secs()).exp());
                pose.look = pose.look * (1.0 - 0.75 * x.heed.y) + x.heed.x;
            }
            // Only the places' own people sit: a player there stands on the stone.
            let stone = chautaris.as_ref().filter(|_| figure::waits(x.id)).and_then(|c| c.0.iter().find(|c| c.xz().distance(at.xz()) < EDGE_REACH));
            if let Some(stone) = stone {
                x.arms = (x.arms + time.delta_secs() * if s.emote == 0 { -3.0 } else { 3.0 }).clamp(0.0, 1.0);
                let mut rig = x.body.seated(&figure::Seat { bow: EDGE.bow.map(|b| b + pose.bow), ..EDGE });
                rig.look(pose.look);
                rig.blend_arms(&x.body.rig(&pose), x.arms * x.arms * (3.0 - 2.0 * x.arms));
                x.body.stand(at.with_y(stone.y), s.heading, &mut parts);
                x.body.place(&rig, &mut parts);
            } else {
                pose.leap(up);
                x.body.pose(&pose, at, s.heading, &mut parts);
            }
        }
        // On a scooter, the rider lets go of the handlebar for their emote (foot.rs `ride_emote`).
        if let Some(mut g) = x.rides[0].and_then(|e| gestures.get_mut(e).ok()) {
            g.emote = if drawn(0) { s.emote } else { 0 };
        }
        let (sx, sz) = ground.0.slope_at(s.x, s.z);
        let (fx, fz) = (-s.heading.sin(), -s.heading.cos());
        let slope = (sx * fx + sz * fz).atan();
        let tilt = match v {
            0 => Quat::from_rotation_x(slope) * Quat::from_rotation_z((s.speed * s.turn / 9.81).atan().clamp(-0.73, 0.73)), // leaning into turns
            1 => Quat::from_rotation_x(slope) * Quat::from_rotation_z((sx * -fz + sz * fx).atan()),
            2 if s.y - vehicles::floor(&ground.0, sky.as_deref(), s.x, s.z) > 1.0 => {
                // Banked as the plane's own turns need (saptara_sim::plane: TURN 1.4), pitched along its climb.
                Quat::from_rotation_x(s.climb.atan2(s.speed.max(1.0))) * Quat::from_rotation_z((s.turn * s.speed.max(20.0) / (1.4 * 9.81)).atan().clamp(-0.95, 0.95))
            }
            _ => Quat::IDENTITY,
        };
        let turn = Quat::from_rotation_y(s.heading) * tilt;
        let place = if v == 0 { crate::rides::stand(at, turn) } else { Transform::from_translation(at).with_rotation(turn) };
        for (k, ride) in x.rides.iter_mut().enumerate() {
            match *ride {
                Some(e) => {
                    show(e, drawn(k));
                    if drawn(k)
                        && let Ok(mut tr) = parts.get_mut(e)
                    {
                        *tr = place;
                    }
                }
                None if drawn(k) => {
                    let e = if k == 2 {
                        copy(&mut commands, *plane, place, Visibility::Inherited)
                    } else {
                        let e = commands.spawn((place, Visibility::Inherited)).id();
                        let kind = crate::rides::machine(x.machines, k == 1);
                        crate::rides::dress(&mut commands, &rides, e, kind, crate::rides::own_look(kind));
                        e
                    };
                    if k == 0 {
                        commands.entity(e).insert(Gesture::of(x.id as usize));
                    }
                    *ride = Some(e);
                }
                None => {}
            }
        }
        if let Some(plane) = x.rides[2] {
            let e = *x.blur.get_or_insert_with(|| {
                let at = Transform::from_xyz(0.0, 1.32, -3.98).with_rotation(Quat::from_rotation_x(FRAC_PI_2));
                commands.spawn((Mesh3d(blur.0.clone()), MeshMaterial3d(blur.1.clone()), at, Visibility::Hidden, NotShadowCaster, ChildOf(plane))).id()
            });
            show(e, drawn(2) && s.speed > 15.0);
        }
    }
}

/// Fills the page's `others_on_screen`: `[id, x, y, visible]` per player, in CSS pixels, a little over their
/// head; visible when in front of the camera and within `TAGGED` metres.
fn on_screen(others: Res<Others>, player: Res<Player>, camera: Single<(&Camera, &GlobalTransform), With<FollowCamera>>) {
    let (camera, eye) = *camera;
    let mut mail = crate::inbox();
    let ends = [1.8, 0.0].map(|up| camera.world_to_viewport(eye, player.pos + Vec3::Y * up).ok());
    mail.mine = match ends {
        [Some(head), Some(feet)] if player.vehicle == crate::Vehicle::OnFoot => {
            let half = (feet.y - head.y) * 0.2;
            [head.x - half, head.y, feet.x + half, feet.y]
        }
        _ => [0.0; 4],
    };
    let out = &mut mail.on_screen;
    out.clear();
    for x in &others.list {
        let mut tag = [x.id as f32, 0.0, 0.0, 0.0];
        if let Some(s) = x.shown {
            let p = Vec3::new(s.x, s.y + TAG[s.vehicle.min(3) as usize], s.z);
            if p.distance(eye.translation()) <= TAGGED
                && let Ok(at) = camera.world_to_viewport(eye, p)
            {
                tag[1..].copy_from_slice(&[at.x, at.y, 1.0]);
            }
        }
        out.extend_from_slice(&tag);
    }
}
