//! Airports and flying from them (docs/specs/shared-world.md S7, S8). The page hands over Pokhara's airports
//! (content/airports.json, from OpenStreetMap), the ring course and the scenic flight's sights
//! (content/courses.json) with `load_airports`. This draws each airport's runway with its markings, the apron,
//! a windsock and the terminal; tells the page when the player is at one (`take_events`); and runs the flight the
//! page's panel chooses (`choose_flight`): your own plane on the runway, the scenic passenger flight on
//! autopilot, or the Phewa ring flight. A crash, or flying off the map, puts the plane back on the runway it took
//! off from.

use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use saptara_sim::Heightfield;
use saptara_sim::flight::{self, Course, Gate, Ride, Run, Runway, Takeoff, Tour};
use saptara_sim::plane::Plane;
use saptara_sim::shape::{self, P};

use crate::vehicles::{Skyline, floor};
use crate::world::Terrain;
use crate::{Ground, Player, Vehicle, inbox};

/// `take_events` kinds (docs/specs/shared-world.md, Engine ↔ page).
mod kind {
    pub const FINISHED: f32 = 1.0;
    pub const RESET: f32 = 2.0;
    pub const AT_AIRPORT: f32 = 3.0;
    pub const LEFT_AIRPORT: f32 = 4.0;
    pub const STARTED: f32 = 5.0;
    pub const RING: f32 = 6.0;
    pub const NO_AIRPORT: f32 = 7.0;
    pub const RUN_LEFT: f32 = 8.0;
}

fn event(kind: f32, a: f32, b: f32) {
    inbox().events.extend_from_slice(&[kind, a, b]);
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Flight>().add_systems(Startup, looks).add_systems(Update, (build.run_if(resource_exists_and_changed::<Ground>), watch, show).chain());
}

struct Airport {
    area: Vec<P>,
    runway: Runway,
    takeoff: Takeoff,
}

/// The city's airports, in its metres.
#[derive(Resource)]
pub struct Airports {
    list: Vec<Airport>,
    /// The ring course and the airport it starts from.
    course: Option<(usize, Course)>,
    /// What the scenic flight flies over: `[x, z, height above the ground]` each.
    sights: Vec<[f32; 3]>,
    /// The flyable area's corners, (x, z).
    bounds: (P, P),
}

impl Airports {
    /// The airport whose grounds `p` is on.
    fn at(&self, p: Vec3) -> Option<usize> {
        self.list.iter().position(|a| shape::contains(&a.area, [p.x, p.z]))
    }

    /// A plane stopped at the start of airport `a`'s runway, engine idling, facing down it.
    fn ready(&self, a: usize, floor: &impl Fn(f32, f32) -> f32) -> Plane {
        let t = &self.list[a].takeoff;
        let (x, z) = (t.start[0] + t.dir[0] * LINE_UP, t.start[1] + t.dir[1] * LINE_UP);
        Plane::parked(x, floor(x, z), z, t.heading)
    }
}

/// How far inside the threshold a plane lines up: its tail clear of the runway's end.
const LINE_UP: f32 = 14.0;

/// The flight the player is on, and where they are.
#[derive(Resource, Default)]
pub struct Flight {
    /// The airport the player is at, for events 3 and 4.
    inside: Option<usize>,
    /// The airport the current flight took off from: a crash comes back here.
    from: usize,
    run: Option<Run>,
    tour: Option<(Tour, Ride)>,
    /// Where the plane was last tick, for the rings.
    last: [f32; 3],
}

/// P: at an airport, asks the page to offer its flights (kind 3 with b = 1); anywhere else, to say where to go
/// (kind 7). Planes come only from airports.
pub fn ask(airports: Option<&Airports>, pos: Vec3) {
    match airports.and_then(|a| a.at(pos)) {
        Some(a) => event(kind::AT_AIRPORT, a as f32, 1.0),
        None => event(kind::NO_AIRPORT, 0.0, 0.0),
    }
}

impl Flight {
    /// On the scenic flight as a passenger: the keys only skip it.
    pub fn riding(&self) -> bool {
        self.tour.is_some()
    }

    /// The page's choice at an airport (`choose_flight`): 1 your own plane, 2 the scenic flight as a passenger, 3
    /// the ring flight (from the airport its course starts at). The plane for it, on its runway; None away from
    /// an airport.
    pub fn choose(&mut self, kind: u8, airports: Option<&Airports>, pos: Vec3, floor: &impl Fn(f32, f32) -> f32) -> Option<Plane> {
        let airports = airports?;
        let here = airports.at(pos)?;
        let a = match kind {
            1 | 2 => here,
            3 => airports.course.as_ref()?.0,
            _ => return None,
        };
        let plane = airports.ready(a, floor);
        self.leave_run();
        (self.from, self.tour, self.last) = (a, None, [plane.x, plane.y, plane.z]);
        if kind == 2 {
            let t = &airports.list[a];
            let tour = Tour::new(&t.takeoff, t.runway.length(), &airports.sights, floor);
            let low = tour.path[(tour.liftoff + 200).min(tour.approach)..tour.approach].iter().map(|p| p[1] - floor(p[0], p[2])).fold(f32::MAX, f32::min);
            info!("airport: scenic flight, {:.1} km, at least {low:.0} m over the ground between climb-out and approach", tour.path.len() as f32 / 100.0);
            self.tour = Some((tour, Ride::default()));
        } else if kind == 3 {
            self.start_run(airports);
        }
        Some(plane)
    }

    /// Ends a ring flight before its last ring (kind 8, a = rings passed), so the page puts its clock away.
    fn leave_run(&mut self) {
        if let Some(run) = self.run.take() {
            event(kind::RUN_LEFT, run.passed as f32, 0.0);
        }
    }

    fn start_run(&mut self, airports: &Airports) {
        if let Some((_, course)) = &airports.course {
            self.run = Some(Run::default());
            event(kind::STARTED, course.rings.len() as f32, 0.0);
        }
    }

    /// One tick of the scenic flight, flying `plane` along it; false when there is none. At its end the plane
    /// stops on the runway with the player at the controls.
    pub fn ride(&mut self, plane: &mut Plane, dt: f32) -> bool {
        let Some((tour, ride)) = self.tour.as_mut() else { return false };
        let p = ride.step(tour, dt);
        let throttle = if (ride.at as usize) >= tour.touchdown { 0.0 } else if p.on_ground { 1.0 } else { 0.6 };
        *plane = Plane { x: p.pos[0], y: p.pos[1], z: p.pos[2], heading: p.heading, pitch: p.pitch, bank: p.bank, speed: p.speed, throttle, sink: 0.0, on_ground: p.on_ground };
        if ride.done(tour) {
            self.tour = None;
            plane.speed = 0.0;
        }
        true
    }

    /// After a tick of the player's own flying: a crash (`hit`) or flying off the map puts the plane back on the
    /// runway it took off from (kind 2, and a ring flight starts again); otherwise the ring flight's rings.
    pub fn after(&mut self, airports: Option<&Airports>, plane: &mut Plane, hit: bool, dt: f32, floor: &impl Fn(f32, f32) -> f32) {
        let Some(airports) = airports else { return };
        let now = [plane.x, plane.y, plane.z];
        if hit || flight::lost(now, airports.bounds.0, airports.bounds.1) {
            let a = self.from.min(airports.list.len() - 1);
            *plane = airports.ready(a, floor);
            event(kind::RESET, a as f32, 0.0);
            if self.run.is_some() {
                self.start_run(airports);
            }
            self.last = [plane.x, plane.y, plane.z];
            return;
        }
        if let (Some(run), Some((_, course))) = (self.run.as_mut(), airports.course.as_ref()) {
            if let Some(Gate::Through(_)) = run.step(course, self.last, now, dt) {
                event(kind::RING, run.passed as f32, run.seconds);
            }
            if run.done(course) {
                event(kind::FINISHED, run.seconds, run.passed as f32);
                self.run = None;
            }
        }
        self.last = now;
    }
}

/// A new city: its airports, from what the page sent before it, laid on its ground.
fn build(mut commands: Commands, ground: Res<Ground>, sky: Option<Res<Skyline>>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, looks: Res<Looks>, mut flight: ResMut<Flight>) {
    flight.leave_run();
    *flight = Flight::default();
    commands.remove_resource::<Airports>();
    let Some((list, rings, sights)) = inbox().airports.take() else { return };
    let floor_at = |x: f32, z: f32| floor(&ground.0, sky.as_deref(), x, z);
    // Each airport: [n, x0, z0, x1, z1, width, then n outline points x, z].
    let mut airports = Vec::new();
    let mut k = 0;
    while k + 6 <= list.len() {
        let end = k + 6 + 2 * list[k] as usize;
        if end > list.len() {
            break; // a short record is a bug upstream; keep what came before it
        }
        let runway = Runway { ends: [[list[k + 1], list[k + 2]], [list[k + 3], list[k + 4]]], width: list[k + 5] };
        let takeoff = runway.takeoff(floor_at);
        airports.push(Airport { area: list[k + 6..end].as_chunks::<2>().0.to_vec(), runway, takeoff });
        k = end;
    }
    if airports.is_empty() {
        return;
    }
    // The course: [airport, ring radius, then x, z, height above the ground per ring].
    let course = (rings.len() >= 5).then(|| {
        let a = (rings[0] as usize).min(airports.len() - 1);
        let t = &airports[a].takeoff;
        let start = [t.start[0], floor_at(t.start[0], t.start[1]), t.start[1]];
        let centres = rings[2..].as_chunks::<3>().0.iter().map(|r| [r[0], floor_at(r[0], r[1]) + r[2], r[1]]).collect();
        (a, Course::new(start, centres, rings[1]))
    });
    // Flyable over the wide mountain grid, short of its edges; without one, over the city's ground.
    const EDGE: f32 = 1_500.0;
    let bounds = match sky.as_deref() {
        Some(Skyline(g, corner)) => ([corner.x + EDGE, corner.y + EDGE], [corner.x + g.size_x - EDGE, corner.y + g.size_z - EDGE]),
        None => ([0.0, 0.0], [ground.0.size_x, ground.0.size_z]),
    };

    // Laid on whichever is higher, the height vehicles ride on or the ground as its mesh draws it, so the ground
    // never shows through.
    let on_top = |x: f32, z: f32| floor_at(x, z).max(drawn(&ground.0, x, z));
    let mut paint: [Paint; 5] = Default::default();
    for a in &airports {
        lay_out(&mut paint, a, &on_top, &mut commands, &looks);
    }
    // Each layer a step nearer in depth than the one under it: WebGL's depth buffer can't tell a few centimetres
    // apart a few hundred metres off, and a constant bias keeps pace with it at every distance.
    for (k, p) in paint.into_iter().enumerate() {
        if let Some(mesh) = p.mesh() {
            let look = materials.add(StandardMaterial { perceptual_roughness: 0.95, depth_bias: k as f32 * 4.0, ..default() });
            let e = commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(look), Terrain)).id();
            if k != BUILT {
                commands.entity(e).insert(NotShadowCaster); // flat on the ground: it would only shadow itself
            }
        }
    }
    if let Some((_, c)) = &course {
        for (k, (centre, normal)) in c.rings.iter().zip(&c.normals).enumerate() {
            commands.spawn((
                Mesh3d(looks.ring.clone()),
                MeshMaterial3d(looks.ahead.clone()),
                Transform::from_translation(Vec3::from(*centre)).with_rotation(Quat::from_rotation_arc(Vec3::Y, Vec3::from(*normal))).with_scale(Vec3::splat(c.radius)),
                Visibility::Hidden,
                NotShadowCaster,
                RingMark(k, c.radius),
                Terrain,
            ));
        }
    }
    info!("airport: {} airports, {} rings", airports.len(), course.as_ref().map_or(0, |(_, c)| c.rings.len()));
    commands.insert_resource(Airports { list: airports, course, sights: sights.as_chunks::<3>().0.to_vec(), bounds });
}

/// The ground's height at (x, z) as `world::spawn_terrain` draws it: flat triangles between the samples, which lie
/// a little above or below the smooth height vehicles ride on.
fn drawn(g: &Heightfield, x: f32, z: f32) -> f32 {
    let fx = (x / g.cell_x() - 0.5).clamp(0.0, g.columns as f32 - 1.001);
    let fz = (z / g.cell_z() - 0.5).clamp(0.0, g.rows as f32 - 1.001);
    let (i, j) = (fx.floor() as isize, fz.floor() as isize);
    let (tx, tz) = (fx - i as f32, fz - j as f32);
    let (a, b, c, d) = (g.sample(i, j), g.sample(i + 1, j), g.sample(i, j + 1), g.sample(i + 1, j + 1));
    // Each cell is split from its north-east corner to its south-west one.
    if tx + tz <= 1.0 { a + (b - a) * tx + (c - a) * tz } else { d + (c - d) * (1.0 - tx) + (b - d) * (1.0 - tz) }
}

/// Tells the page when the player arrives at or leaves an airport, ends the flights the player has got out of,
/// and lets Esc or F skip the scenic flight to its landing.
fn watch(player: Res<Player>, airports: Option<Res<Airports>>, keys: Res<ButtonInput<KeyCode>>, time: Res<Time<Virtual>>, mut flight: ResMut<Flight>) {
    let at = airports.as_ref().and_then(|a| a.at(player.pos));
    if at != flight.inside {
        if let Some(a) = flight.inside {
            event(kind::LEFT_AIRPORT, a as f32, 0.0);
        }
        if let Some(a) = at {
            event(kind::AT_AIRPORT, a as f32, 0.0);
        }
        flight.inside = at;
    }
    if player.vehicle != Vehicle::Plane && (flight.run.is_some() || flight.tour.is_some()) {
        flight.leave_run();
        flight.tour = None;
    }
    if !time.is_paused() && (keys.just_pressed(KeyCode::Escape) || keys.just_pressed(KeyCode::KeyF)) && let Some((tour, ride)) = flight.tour.as_mut() {
        ride.skip(tour); // F on the ground gets out instead (foot.rs), which ends the flight
    }
}

/// The ring flight's rings: the next one gold and breathing, the two after it glowing to show the line; and the
/// windsocks sway.
fn show(flight: Res<Flight>, time: Res<Time>, looks: Res<Looks>, mut rings: Query<(&RingMark, &mut Visibility, &mut MeshMaterial3d<StandardMaterial>, &mut Transform), Without<Sock>>, mut socks: Query<(&Sock, &mut Transform)>) {
    let next = flight.run.as_ref().map(|r| r.next);
    let t = time.elapsed_secs();
    for (ring, mut seen, mut look, mut place) in &mut rings {
        let ahead = next.is_some_and(|n| (n..n + 3).contains(&ring.0));
        seen.set_if_neq(if ahead { Visibility::Inherited } else { Visibility::Hidden });
        let (want, size) = if next == Some(ring.0) { (&looks.next, 1.0 + 0.05 * (t * 3.5).sin()) } else { (&looks.ahead, 1.0) };
        if ahead && look.0 != *want {
            look.0 = want.clone();
        }
        place.scale = Vec3::splat(ring.1 * size);
    }
    for (sock, mut place) in &mut socks {
        place.rotation = Quat::from_rotation_y(0.18 * (t * 0.6 + sock.1).sin() + 0.06 * (t * 2.3 + sock.1).sin()) * sock.0;
    }
}

// ---- Looks ----------------------------------------------------------------------------------------------------

/// A ring of the course: its place in it and its radius.
#[derive(Component)]
struct RingMark(usize, f32);

/// A windsock's resting turn and its own sway phase.
#[derive(Component)]
struct Sock(Quat, f32);

#[derive(Resource)]
pub(crate) struct Looks {
    pub(crate) ring: Handle<Mesh>,
    pub(crate) next: Handle<StandardMaterial>,
    pub(crate) ahead: Handle<StandardMaterial>,
    band: Handle<Mesh>,
    orange: Handle<StandardMaterial>,
    white: Handle<StandardMaterial>,
}

fn looks(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let mut glow = |c: LinearRgba| materials.add(StandardMaterial { base_color: Color::BLACK, emissive: c, ..default() });
    let (next, ahead) = (glow(LinearRgba::rgb(10.0, 4.4, 0.35)), glow(LinearRgba::rgb(1.2, 3.4, 5.0)));
    let mut plain = |c: Color| materials.add(StandardMaterial { base_color: c, perceptual_roughness: 0.9, ..default() });
    commands.insert_resource(Looks {
        // A unit ring, scaled to the course's radius; its tube stays thick enough to see from far off.
        ring: meshes.add(Torus { minor_radius: 0.09, major_radius: 1.0 }.mesh().major_resolution(48).minor_resolution(10)),
        next,
        ahead,
        band: meshes.add(ConicalFrustum { radius_top: 0.9, radius_bottom: 1.0, height: 1.0 }),
        orange: plain(Color::srgb(0.95, 0.35, 0.04)),
        white: plain(Color::srgb(0.9, 0.9, 0.88)),
    });
}

/// Merged geometry in vertex colours: everything at an airport but the windsock's cloth is one mesh.
#[derive(Default)]
pub(crate) struct Paint {
    pos: Vec<[f32; 3]>,
    nrm: Vec<[f32; 3]>,
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
}

impl Paint {
    /// A quad, corners counter-clockwise seen from the side it faces.
    pub(crate) fn quad(&mut self, p: [Vec3; 4], c: [f32; 4]) {
        let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
        let first = self.pos.len() as u32;
        for v in p {
            self.pos.push(v.to_array());
            self.nrm.push(n.to_array());
            self.col.push(c);
        }
        self.idx.extend_from_slice(&[first, first + 1, first + 2, first, first + 2, first + 3]);
    }

    /// A box round `centre` with half-extent axes `x`, `y` and `z` (right-handed: x × y = z).
    pub(crate) fn cuboid(&mut self, centre: Vec3, x: Vec3, y: Vec3, z: Vec3, c: [f32; 4]) {
        for (n, a, b) in [(x, y, z), (-x, z, y), (y, z, x), (-y, x, z), (z, x, y), (-z, y, x)] {
            let o = centre + n;
            self.quad([o - a - b, o + a - b, o + a + b, o - a + b], c);
        }
    }

    /// A rectangle laid on the ground `lift` above it, round `centre`, `half.x` along `u` and `half.y` across,
    /// bending with the ground every dozen metres; with `skirt`, its rim folds down into the ground so no gap
    /// shows where the coarse ground mesh dips below it.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn lay(&mut self, floor: &impl Fn(f32, f32) -> f32, centre: Vec2, u: Vec2, half: Vec2, lift: f32, c: [f32; 4], skirt: bool) {
        let side = Vec2::new(-u.y, u.x);
        let (n, m) = ((half.x / 6.0).ceil().max(1.0) as usize, (half.y / 6.0).ceil().max(1.0) as usize);
        let at = |i: usize, j: usize, drop: f32| {
            let p = centre + u * half.x * (2.0 * i as f32 / n as f32 - 1.0) + side * half.y * (2.0 * j as f32 / m as f32 - 1.0);
            Vec3::new(p.x, floor(p.x, p.y) + lift - drop, p.y)
        };
        let first = self.pos.len() as u32;
        for i in 0..=n {
            for j in 0..=m {
                self.vertex(floor, at(i, j, 0.0), c);
            }
        }
        let v = |i: usize, j: usize| first + (i * (m + 1) + j) as u32;
        for i in 0..n {
            for j in 0..m {
                self.idx.extend_from_slice(&[v(i, j), v(i, j + 1), v(i + 1, j + 1), v(i, j), v(i + 1, j + 1), v(i + 1, j)]);
            }
        }
        if skirt {
            let shade = scale(c, 0.7);
            for i in 0..n {
                self.quad([at(i + 1, 0, 0.0), at(i + 1, 0, 1.5), at(i, 0, 1.5), at(i, 0, 0.0)], shade);
                self.quad([at(i, m, 0.0), at(i, m, 1.5), at(i + 1, m, 1.5), at(i + 1, m, 0.0)], shade);
            }
            for j in 0..m {
                self.quad([at(0, j, 0.0), at(0, j, 1.5), at(0, j + 1, 1.5), at(0, j + 1, 0.0)], shade);
                self.quad([at(n, j + 1, 0.0), at(n, j + 1, 1.5), at(n, j, 1.5), at(n, j, 0.0)], shade);
            }
        }
    }

    /// A vertex on the ground, shaded smoothly with the ground's own slope there.
    fn vertex(&mut self, floor: &impl Fn(f32, f32) -> f32, p: Vec3, c: [f32; 4]) {
        let d = 4.0;
        let (sx, sz) = ((floor(p.x + d, p.z) - floor(p.x - d, p.z)) / (2.0 * d), (floor(p.x, p.z + d) - floor(p.x, p.z - d)) / (2.0 * d));
        self.pos.push(p.to_array());
        self.nrm.push(Vec3::new(-sx, 1.0, -sz).normalize().to_array());
        self.col.push(c);
    }

    /// Mown grass over an airport's grounds away from `skip`: `CELL`-metre squares inside `area`, each corner on
    /// the highest ground near it, so the ground mesh's creases between its samples never poke through; the rim
    /// sinks into the ground so the field has no edge to see under.
    fn field(&mut self, floor: &impl Fn(f32, f32) -> f32, area: &[P], skip: impl Fn(Vec2) -> bool, lift: f32, c: [f32; 4]) {
        const CELL: f32 = 20.0;
        let (lo, hi) = area.iter().fold((Vec2::MAX, Vec2::MIN), |(lo, hi), p| (lo.min(Vec2::from(*p)), hi.max(Vec2::from(*p))));
        let (n, m) = (((hi.x - lo.x) / CELL).ceil() as usize, ((hi.y - lo.y) / CELL).ceil() as usize);
        let centre = |k: usize| lo + (Vec2::new((k % n) as f32, (k / n) as f32) + 0.5) * CELL;
        let inside: Vec<bool> = (0..n * m).map(|k| shape::contains(area, centre(k).to_array())).collect();
        let draw: Vec<bool> = (0..n * m).map(|k| inside[k] && !skip(centre(k))).collect();
        let high = |x: f32, z: f32| [-1.0, 0.0, 1.0].iter().flat_map(|i| [-1.0, 0.0, 1.0].map(|j| floor(x + i * CELL / 2.0, z + j * CELL / 2.0))).fold(f32::MIN, f32::max);
        let cell = |i: usize, j: usize| i >= 1 && j >= 1 && i <= n && j <= m && inside[(j - 1) * n + i - 1]; // cell (i-1, j-1)
        let first = self.pos.len() as u32;
        for j in 0..=m {
            for i in 0..=n {
                let rim = !(cell(i, j) && cell(i + 1, j) && cell(i, j + 1) && cell(i + 1, j + 1));
                let (x, z) = (lo.x + i as f32 * CELL, lo.y + j as f32 * CELL);
                self.vertex(floor, Vec3::new(x, high(x, z) + lift - if rim { 1.5 } else { 0.0 }, z), c);
            }
        }
        let v = |i: usize, j: usize| first + (j * (n + 1) + i) as u32;
        for j in 0..m {
            for i in 0..n {
                if draw[j * n + i] {
                    self.idx.extend_from_slice(&[v(i, j), v(i, j + 1), v(i + 1, j + 1), v(i, j), v(i + 1, j + 1), v(i + 1, j)]);
                }
            }
        }
    }

    pub(crate) fn mesh(self) -> Option<Mesh> {
        (!self.idx.is_empty()).then(|| {
            Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
                .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nrm)
                .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
                .with_inserted_indices(Indices::U32(self.idx))
        })
    }
}

pub(crate) fn lin(r: f32, g: f32, b: f32) -> [f32; 4] {
    Color::srgb(r, g, b).to_linear().to_f32_array()
}

fn scale(c: [f32; 4], k: f32) -> [f32; 4] {
    [c[0] * k, c[1] * k, c[2] * k, c[3]]
}

/// Digits 0-9, 3 × 5, top row first, for the runway numbers.
const DIGITS: [[u8; 5]; 10] = [
    [0b111, 0b101, 0b101, 0b101, 0b111],
    [0b010, 0b110, 0b010, 0b010, 0b111],
    [0b111, 0b001, 0b111, 0b100, 0b111],
    [0b111, 0b001, 0b111, 0b001, 0b111],
    [0b101, 0b101, 0b111, 0b001, 0b001],
    [0b111, 0b100, 0b111, 0b001, 0b111],
    [0b111, 0b100, 0b111, 0b101, 0b111],
    [0b111, 0b001, 0b001, 0b001, 0b001],
    [0b111, 0b101, 0b111, 0b101, 0b111],
    [0b111, 0b101, 0b111, 0b001, 0b111],
];

/// The terminal's sign, "POKHARA", in 5 × 7 letters, top row first.
const SIGN: [[u8; 7]; 7] = [
    [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000], // P
    [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110], // O
    [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001], // K
    [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001], // H
    [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001], // A
    [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001], // R
    [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001], // A
];

/// One airport on the ground: the runway with its shoulders, markings and numbers, a taxiway to the apron, the
/// terminal with its tower and sign on the side the airport's grounds lie, and a windsock across from it.
/// What lies on what at an airport, bottom up: each its own mesh (see `build`).
const BUILT: usize = 0;
const GRASS: usize = 1;
const PAVED: usize = 2;
const TARMAC: usize = 3;
const LINES: usize = 4;

fn lay_out(paint: &mut [Paint; 5], a: &Airport, floor: &impl Fn(f32, f32) -> f32, commands: &mut Commands, looks: &Looks) {
    let (u, w, len) = (Vec2::from(a.takeoff.dir), a.runway.width, a.runway.length());
    let (s, e) = (Vec2::from(a.takeoff.start), Vec2::from(a.takeoff.end));
    let mid = (s + e) / 2.0;
    let side = Vec2::new(-u.y, u.x);
    let centroid = a.area.iter().fold(Vec2::ZERO, |acc, p| acc + Vec2::from(*p)) / a.area.len().max(1) as f32;
    let land = if (centroid - mid).dot(side) >= 0.0 { side } else { -side }; // the terminal's side
    let (tarmac, shoulder, concrete, paint_white, rubber, yellow) = (lin(0.17, 0.17, 0.18), lin(0.33, 0.33, 0.31), lin(0.46, 0.46, 0.44), lin(0.86, 0.86, 0.84), lin(0.11, 0.11, 0.12), lin(0.85, 0.65, 0.1));
    const LIFT: f32 = 0.15; // the runway over the ground: the grass clears the ground mesh between its vertices
    const MARK: f32 = LIFT + 0.02;

    // Nothing is laid under the runway: surfaces a few centimetres apart on different grids show through each
    // other from afar. Beside it and past its ends lie paved shoulders, then closely laid grass; round the apron
    // and terminal a yard of grass under the raised apron; and a coarser field over the rest of the grounds,
    // overlapping those a little.
    let grass = lin(0.22, 0.34, 0.12);
    let (gap, half_len) = (w / 2.0, len / 2.0);
    let apron = mid + land * (gap + 85.0);
    let (strip, yard) = ((mid, u, Vec2::new(half_len + 60.0, gap + 45.0)), (mid + land * (gap + 95.0), u, Vec2::new(150.0, 95.0)));
    for k in [-1.0, 1.0] {
        paint[PAVED].lay(floor, mid + side * k * (gap + 3.5), u, Vec2::new(half_len + 30.0, 3.5), LIFT - 0.03, shoulder, false);
        paint[PAVED].lay(floor, mid + u * k * (half_len + 15.0), u, Vec2::new(15.0, gap), LIFT - 0.03, shoulder, false);
        paint[GRASS].lay(floor, mid + side * k * (gap + 26.0), u, Vec2::new(half_len + 60.0, 19.0), LIFT - 0.07, grass, false);
        paint[GRASS].lay(floor, mid + u * k * (half_len + 45.0), u, Vec2::new(15.0, gap + 7.0), LIFT - 0.07, grass, false);
    }
    paint[GRASS].lay(floor, yard.0, yard.1, yard.2, LIFT - 0.07, grass, false);
    let within = |p: Vec2, (centre, dir, half): (Vec2, Vec2, Vec2)| {
        let d = p - centre;
        d.dot(dir).abs() < half.x - 15.0 && d.perp_dot(dir).abs() < half.y - 15.0
    };
    paint[GRASS].field(floor, &a.area, |p| within(p, strip) || within(p, yard), LIFT - 0.05, grass);

    let first = paint[TARMAC].pos.len();
    paint[TARMAC].lay(floor, mid, u, Vec2::new(len / 2.0, w / 2.0), LIFT, tarmac, false);
    // Rubber from landing wheels, darkest down the middle of each touchdown zone, in the tarmac's own colours:
    // a patch laid over it would flicker against it from afar.
    let t = &mut paint[TARMAC];
    for (p, c) in t.pos[first..].iter().zip(&mut t.col[first..]) {
        let d = Vec2::new(p[0], p[2]) - s;
        let (along, across) = (d.dot(u), d.perp_dot(u).abs());
        let zone = |x: f32| (1.0 - ((x - 380.0) / 260.0).abs()).clamp(0.0, 1.0);
        let worn = zone(along.min(len - along)) * (1.0 - across / (w * 0.3)).clamp(0.0, 1.0);
        *c = std::array::from_fn(|k| c[k] + (rubber[k] - c[k]) * worn.min(1.0) * 0.8);
    }
    // Edge lines along the whole length, a dashed centre line between the numbers.
    for k in [-1.0, 1.0] {
        paint[LINES].lay(floor, mid + side * k * (w / 2.0 - 1.0), u, Vec2::new(len / 2.0 - 2.0, 0.45), MARK, paint_white, false);
    }
    let mut d = 80.0;
    while d + 30.0 < len - 80.0 {
        paint[LINES].lay(floor, s + u * (d + 15.0), u, Vec2::new(15.0, 0.45), MARK, paint_white, false);
        d += 50.0;
    }
    for (end, v) in [(s, u), (e, -u)] {
        let right = Vec2::new(-v.y, v.x); // seen by a pilot rolling along v
        let at = |along: f32, across: f32| end + v * along + right * across;
        // The threshold's piano keys.
        let keys = if w >= 40.0 { 6 } else { 4 };
        for k in 0..keys {
            for sign in [-1.0, 1.0] {
                paint[LINES].lay(floor, at(21.0, sign * (2.7 + 3.6 * k as f32)), u, Vec2::new(15.0, 0.9), MARK, paint_white, false);
            }
        }
        // The runway number: its heading in tens of degrees (0 north, clockwise), 01 to 36.
        let bearing = v.x.atan2(-v.y).to_degrees().rem_euclid(360.0);
        let number = ((bearing / 10.0).round() as u32 + 35) % 36 + 1;
        let digits = [number / 10, number % 10];
        for (k, digit) in digits.iter().enumerate() {
            for (row, bits) in DIGITS[*digit as usize].iter().enumerate() {
                for col in 0..3 {
                    if (bits >> (2 - col)) & 1 == 1 {
                        let across = (k as f32 - 0.5) * 4.5 + (col as f32 - 1.0) * 1.0;
                        paint[LINES].lay(floor, at(48.0 + (4 - row) as f32 * 1.8 + 0.9, across), u, Vec2::new(0.9, 0.5), MARK, paint_white, false);
                    }
                }
            }
        }
        // Touchdown zone bars and the aiming point.
        let off = w * 0.18 + 0.9;
        for (along, bars) in [(150.0, 3), (450.0, 2)] {
            if along + 150.0 < len / 2.0 {
                for b in 0..bars {
                    for sign in [-1.0, 1.0] {
                        paint[LINES].lay(floor, at(along + 11.0, sign * (off + 2.7 * b as f32)), u, Vec2::new(11.0, 0.9), MARK, paint_white, false);
                    }
                }
            }
        }
        let aim = if w >= 40.0 { 3.0 } else { 2.0 };
        for sign in [-1.0, 1.0] {
            paint[LINES].lay(floor, at(300.0_f32.min(len * 0.25) + 22.5, sign * (w * 0.25 + aim)), u, Vec2::new(22.5, aim), MARK, paint_white, false);
        }
    }

    // A taxiway from the runway's shoulder to the apron in front of the terminal: a pad raised clear of the grass.
    const PAD: f32 = LIFT + 0.1;
    paint[TARMAC].lay(floor, mid + land * (gap + 23.5), land, Vec2::new(16.5, 9.0), PAD, tarmac, true);
    paint[LINES].lay(floor, mid + land * (gap + 23.5), land, Vec2::new(16.5, 0.15), PAD + 0.02, yellow, false);
    paint[PAVED].lay(floor, apron, u, Vec2::new(110.0, 45.0), PAD - 0.01, concrete, true);
    paint[LINES].lay(floor, apron - land * 41.0, u, Vec2::new(108.0, 0.15), PAD + 0.02, yellow, false);

    // The terminal: a long low block, glazed toward the runway, under a flat roof with the town's name on it.
    let centre = mid + land * (gap + 140.0);
    let (x3, z3, up) = (Vec3::new(u.x, 0.0, u.y), Vec3::new(land.x, 0.0, land.y), Vec3::Y);
    let x3 = if x3.cross(up).dot(z3) > 0.0 { x3 } else { -x3 }; // right-handed: x × y = z
    let corners = [-1.0, 1.0].map(|i| [-1.0, 1.0].map(|j| {
        let p = centre + Vec2::new(x3.x, x3.z) * 29.0 * i + land * 9.0 * j;
        floor(p.x, p.y)
    }));
    let (lo, hi) = corners.iter().flatten().fold((f32::MAX, f32::MIN), |(lo, hi), h| (lo.min(*h), hi.max(*h)));
    let (base, top) = (lo - 1.0, hi + 7.5);
    let c3 = Vec3::new(centre.x, 0.0, centre.y);
    let (cream, glass, roof, board) = (lin(0.82, 0.78, 0.68), lin(0.05, 0.08, 0.1), lin(0.3, 0.3, 0.31), lin(0.06, 0.12, 0.32));
    paint[BUILT].cuboid(c3 + up * (base + top) / 2.0, x3 * 28.0, up * (top - base) / 2.0, z3 * 8.0, cream);
    paint[BUILT].cuboid(c3 + up * (hi + 3.4) - z3 * 8.05, x3 * 26.0, up * 1.9, z3 * 0.08, glass);
    paint[BUILT].cuboid(c3 + up * (top + 0.3), x3 * 29.5, up * 0.3, z3 * 9.5, roof);
    let face = c3 - z3 * 6.5 + up * (top + 2.3);
    paint[BUILT].cuboid(face + z3 * 0.15, x3 * 9.5, up * 1.7, z3 * 0.15, board);
    // Letters on the board's runway side, read from the runway: left to right along `right`.
    let right = z3.cross(up);
    let pixel = 0.34;
    let width = SIGN.len() as f32 * 6.0 - 1.0;
    for (k, letter) in SIGN.iter().enumerate() {
        for (row, bits) in letter.iter().enumerate() {
            for col in 0..5 {
                if (bits >> (4 - col)) & 1 == 1 {
                    let p = face - z3 * 0.02 + right * ((k as f32 * 6.0 + col as f32 + 0.5 - width / 2.0) * pixel) + up * ((3.0 - row as f32) * pixel);
                    let (r, h) = (right * pixel * 0.5, up * pixel * 0.5);
                    paint[BUILT].quad([p - r - h, p + r - h, p + r + h, p - r + h], paint_white);
                }
            }
        }
    }
    // The tower at the terminal's end: a shaft, a glass cab and its roof.
    let tower = c3 + x3 * 35.0;
    paint[BUILT].cuboid(tower + up * (base + hi + 16.0) / 2.0, x3 * 2.2, up * (hi + 16.0 - base) / 2.0, z3 * 2.2, cream);
    paint[BUILT].cuboid(tower + up * (hi + 17.6), x3 * 3.3, up * 1.6, z3 * 3.3, glass);
    paint[BUILT].cuboid(tower + up * (hi + 19.4), x3 * 3.7, up * 0.2, z3 * 3.7, roof);

    // A windsock across the runway from the terminal, near where take-offs start, pointing downwind: the wind
    // blows down the runway toward the start, so planes take off into it.
    let pole = s + u * 160.0 - land * (gap + 45.0);
    let foot = Vec3::new(pole.x, floor(pole.x, pole.y) - 0.5, pole.y);
    paint[BUILT].cuboid(foot + up * 3.5, x3 * 0.07, up * 3.5, z3 * 0.07, paint_white);
    let downwind = (Vec3::new(-u.x, 0.0, -u.y) - up * 0.22).normalize();
    commands
        .spawn((Transform::from_translation(foot + up * 6.8), Visibility::default(), Sock(Quat::from_rotation_arc(Vec3::Y, downwind), mid.x * 0.01), Terrain))
        .with_children(|sock| {
            for band in 0..5 {
                let r = 0.45 - 0.045 * band as f32;
                let look = if band % 2 == 0 { &looks.orange } else { &looks.white };
                sock.spawn((Mesh3d(looks.band.clone()), MeshMaterial3d(look.clone()), Transform::from_xyz(0.0, 0.36 + band as f32 * 0.72, 0.0).with_scale(Vec3::new(r, 0.72, r))));
            }
        });
}
