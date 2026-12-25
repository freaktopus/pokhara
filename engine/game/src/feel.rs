//! What the ride feels like this instant, for the page's sound and the camera: `state()` fields 7 to 15 and the
//! knocks in `take_events()` (docs/specs/shared-world.md, Engine ↔ page). Each ride's own numbers come from its
//! model in `saptara_sim`; this file reads whichever one the player is on.

use std::sync::Mutex;

use bevy::prelude::*;
use saptara_sim::people::RUN;
use saptara_sim::spring::Corner;
use saptara_sim::surface::{self, Bank, Cover, Land, Surface};
use saptara_sim::terrain::Heightfield;

use crate::city::Streets;
use crate::foot::Paved;
use crate::humps::{self, Humps};
use crate::landmarks::{self, Island};
use crate::vehicles::Garage;
use crate::{Ground, Input, Player, Rider, Vehicle};

pub fn plugin(app: &mut App) {
    app.init_resource::<Feel>()
        .add_systems(Update, lay.run_if(resource_exists_and_changed::<Streets>))
        .add_systems(FixedPostUpdate, sense);
}

/// How many fields `Feel` adds to `state()`.
pub const FIELDS: usize = 9;

#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct Feel {
    /// The throttle as the engine has it, 0..1; on foot how hard the player runs, in a boat how hard they paddle.
    pub throttle: f32,
    /// The engine's or the propeller's revs a minute; 0 without one.
    pub rpm: f32,
    pub gear: f32,
    /// How far the tyres are past their grip, 0..1.
    pub slip: f32,
    pub surface: Surface,
    /// How fast the suspension moves, m/s.
    pub travel: f32,
    pub brake: f32,
    /// How wet the ground is, 0..1. The weather's own (`Air`).
    pub wet: f32,
    /// The wind where the player is, m/s.
    pub wind: f32,
    /// Seconds ridden, and when and how hard the last hit and the last bump were, so a scrape isn't a drum roll.
    clock: f32,
    last: [(f32, f32); 2],
    /// The hardest hit and bump since the camera last looked, m/s: it takes them (camera.rs).
    pub jolt: [f32; 2],
}

/// What a hit was against: the `b` of event 30.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)] // the whole contract, though not every ride can meet everything yet
pub enum Hit {
    Wall = 0,
    Vehicle = 1,
    Person = 2,
    Loose = 3,
    Kerb = 4,
    /// The ground, after a jump.
    Landing = 5,
    Water = 6,
}

const HIT: f32 = 30.0;
const BUMP: f32 = 31.0;

impl Feel {
    /// `state()` 7 to 15.
    pub fn fields(&self) -> [f32; FIELDS] {
        [self.throttle, self.rpm, self.gear, self.slip, self.surface as u8 as f32, self.travel, self.brake, self.wet, self.wind]
    }

    /// A knock that took `lost` m/s off the player's speed: event 30.
    pub fn hit(&mut self, lost: f32, what: Hit) {
        if lost > 0.3 {
            self.knock(0, HIT, lost, what as u8 as f32);
        }
    }

    /// The wheels thrown up or dropped at `speed` m/s: event 31.
    pub fn bump(&mut self, speed: f32) {
        if speed > 0.35 {
            self.knock(1, BUMP, speed, self.surface as u8 as f32);
        }
    }

    /// What a rider can count on the brakes for on this ground, m/s².
    pub fn brakes(&self) -> f32 {
        6.0 * self.surface.grip(self.wet).max(0.3)
    }

    /// What wheels on springs meet, for the scooter and the car alike.
    fn rolling(&mut self, aloft: f32, depth: f32, landed: f32, wheels: &[Corner], ground: Surface) {
        self.surface = if aloft > 0.05 { Surface::Air } else if depth > 0.0 { Surface::Water } else { ground };
        self.travel = wheels.iter().fold(0.0, |most: f32, w| most.max(w.travel.abs())).min(4.0); // past that the tyre squashes
        self.hit(landed, Hit::Landing);
        // The little ones are the road's own; from here on it is a knock.
        self.bump(if self.travel > 0.7 { self.travel } else { 0.0 });
    }

    /// Lets a knock through unless one at least as hard came just before it.
    fn knock(&mut self, line: usize, kind: f32, a: f32, b: f32) {
        let (at, was) = self.last[line];
        if self.clock - at > 0.22 || a > was * 1.5 {
            self.last[line] = (self.clock, a);
            self.jolt[line] = self.jolt[line].max(a);
            crate::inbox().events.extend_from_slice(&[kind, a, b]);
        }
    }
}

/// The city's surfaces, for wheels and feet.
#[derive(Resource)]
pub struct Under(pub Land);

static COVER: Mutex<Option<Cover>> = Mutex::new(None);

/// The next city's satellite picture (`load_cover`), for telling grass from bare earth.
pub fn cover(rgba: &[u8], width: u32, height: u32) {
    *COVER.lock().unwrap_or_else(|e| e.into_inner()) = Some(Cover::new(rgba, width as usize, height as usize));
}

/// The ground under the player's wheels, for a ride's `step`; plain asphalt until the city is up.
pub fn under(ground: &Heightfield, land: Option<&Under>, paved: Option<&Paved>, wet: f32) -> impl Fn([f32; 2]) -> surface::Under {
    move |p| match land {
        Some(l) => l.0.under(p, ground, wet),
        None => {
            let s = Surface::Asphalt;
            surface::Under { ground: ground.height_at(p[0], p[1]), above: paved.map_or(0.0, |w| w.0.lift(p)), surface: s, grip: s.grip(wet), drag: s.drag(), depth: 0.0 }
        }
    }
}

/// The city's surfaces, once per city.
#[allow(clippy::too_many_arguments)]
fn lay(
    streets: Res<Streets>,
    ground: Option<Res<Ground>>,
    island: Option<Res<Island>>,
    old: Query<Entity, With<Humps>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
) {
    let Some(ground) = ground else { return };
    let roads: Vec<(u8, Vec<[f32; 2]>)> = streets.roads.iter().map(|(k, l)| (*k, l.iter().map(|p| p.to_array()).collect())).collect();
    let mut land = Land::new(&roads, streets.lake.iter().map(|p| p.to_array()).collect(), [ground.0.size_x, ground.0.size_z], |p| crate::city::town(&ground.0, streets.level, p.into()));
    if let Some(i) = island {
        land.wood.push((i.jetty, 1.6));
        land.court = i.ring.clone();
    }
    if streets.lake.len() >= 3 {
        land.bank = Some(Bank::new(&ground.0, &streets.lake.iter().map(|p| p.to_array()).collect::<Vec<_>>(), streets.level));
    }
    land.stone = landmarks::courts();
    land.cover = COVER.lock().unwrap_or_else(|e| e.into_inner()).take().unwrap_or_default();
    for e in &old {
        commands.entity(e).despawn();
    }
    if let Some(mesh) = humps::build(&land, &ground.0) {
        let asphalt = materials.add(StandardMaterial { perceptual_roughness: 0.9, ..default() });
        commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(asphalt), Humps));
        info!("city: {} speed breakers", land.humps.len());
    }
    commands.insert_resource(Under(land));
}

/// After every tick of the ride: what it felt like.
fn sense(player: Res<Player>, input: Res<Input>, rider: Option<Res<Rider>>, garage: Res<Garage>, under: Option<Res<Under>>, (time, air): (Res<Time<Fixed>>, Res<crate::weather::Air>), mut feel: ResMut<Feel>) {
    let dt = time.delta_secs();
    let at = [player.pos.x, player.pos.z];
    let spot = under.as_ref().map(|u| u.0.at(at));
    let f = &mut *feel;
    f.clock += dt;
    let (wet, clock, last, jolt) = (air.wet, f.clock, f.last, f.jolt);
    // In the air with no engine, until a ride says otherwise.
    *f = Feel { surface: Surface::Air, wet, clock, last, jolt, ..default() };
    let ground = spot.map_or(Surface::Asphalt, |s| s.surface);
    if player.vehicle == Vehicle::Scooter
        && let Some(r) = &rider
    {
        let (s, m) = (&r.0, r.0.motor);
        (f.throttle, f.rpm, f.gear, f.brake, f.slip) = (m.throttle, m.rpm, m.gear as f32, s.brake, s.slip);
        f.rolling(s.aloft, s.depth, s.landed, &s.wheels, ground);
    } else if player.vehicle == Vehicle::Car
        && let Some(c) = &garage.car
    {
        let m = c.motor;
        (f.throttle, f.rpm, f.gear, f.brake, f.slip) = (m.throttle, m.rpm, m.gear as f32, c.brake, c.slip);
        f.rolling(c.aloft, c.depth, c.landed, &c.wheels, ground);
    } else if player.vehicle == Vehicle::Plane
        && let Some(p) = &garage.plane
    {
        (f.throttle, f.rpm) = (p.throttle, 750.0 + 1_750.0 * p.throttle);
        if p.on_ground {
            (f.surface, f.brake) = (ground, if p.throttle == 0.0 && p.speed > 0.0 { 1.0 } else { 0.0 });
        }
    } else if player.vehicle == Vehicle::Boat {
        (f.throttle, f.surface) = (input.0.throttle.max(input.0.brake), Surface::Water);
    } else if player.vehicle == Vehicle::OnFoot {
        (f.throttle, f.surface) = ((player.speed.abs() / RUN).min(1.0), ground);
    }
    f.wind = Vec2::from_array(air.wind.at(at[0], at[1], 2.0)).length();
}
