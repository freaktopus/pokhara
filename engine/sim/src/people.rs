//! People on foot in the shared world (docs/specs/shared-world.md S3, S5, S6): the player walking and running,
//! the gait and emotes everyone on foot is drawn with, getting in and out of vehicles, and following other players
//! smoothly between the server's snapshots.

use std::f32::consts::{PI, TAU};

use crate::collide::Walls;
use crate::shape::{self, P};
use crate::terrain::Heightfield;

// ---- Walking -----------------------------------------------------------------------------------------------

/// Metres per second.
pub const WALK: f32 = 2.0;
pub const RUN: f32 = 6.0;
const BACK: f32 = 1.0;
const ACCEL: f32 = 14.0; // m/s², starting and stopping
const TURN_RATE: f32 = 2.4; // rad/s
const FACE_EASE: f32 = 12.0; // 1/s, turning to face a way (`Stroll::face`)
const FACE_RATE: f32 = 11.0; // rad/s, at most
/// A person as a circle, for the house walls.
pub const RADIUS: f32 = 0.3;
/// A jump: metres per second up at take-off, under gravity. About half a metre high, two thirds of a second long.
pub const JUMP: f32 = 3.1;
const GRAVITY: f32 = 9.81;

/// What the player asks of their feet this tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stroll {
    /// 1 forward, -1 back.
    pub forward: f32,
    /// Positive turns left.
    pub turn: f32,
    pub run: bool,
    /// The heading to turn to, the short way round, instead of `turn`. They slow while it is far off, so
    /// turning back plants the feet, turns and sets off again.
    pub face: Option<f32>,
}

/// What feet can't go into or must stand on: house walls, the lake's outline (may be empty), the raised road
/// surfaces and the player's own parked vehicles.
pub struct Footing<'a> {
    pub walls: Option<&'a Walls>,
    pub lake: &'a [P],
    pub paving: Option<&'a Paving>,
    pub parked: &'a [Parked<'a>],
}

impl Footing<'_> {
    pub fn wet(&self, p: P) -> bool {
        self.lake.len() >= 3 && shape::contains(self.lake, p)
    }

    /// Whether a person fits at `p`: off the houses, the parked vehicles and out of the lake.
    pub fn free(&self, p: P) -> bool {
        !self.wet(p) && self.walls.is_none_or(|w| w.clear(p, RADIUS)) && self.parked.iter().flatten().all(|&(at, h, c)| reach(p, at, h, c) >= RADIUS)
    }

    /// How far a person at `p` must move to be clear of the parked vehicles.
    fn off_parked(&self, p: P) -> P {
        let mut d = [0.0, 0.0];
        for &(at, h, circles) in self.parked.iter().flatten() {
            let f = [-h.sin(), -h.cos()];
            for &(along, r) in circles {
                let v = [p[0] + d[0] - at[0] - f[0] * along, p[1] + d[1] - at[1] - f[1] * along];
                let l = v[0].hypot(v[1]);
                if l < r + RADIUS && l > 1e-6 {
                    d = [d[0] + v[0] / l * (r + RADIUS - l), d[1] + v[1] / l * (r + RADIUS - l)];
                }
            }
        }
        d
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Walker {
    /// Where the feet are, metres: on the ground, or on the road or footpath over it.
    pub x: f32,
    pub y: f32,
    pub z: f32,
    /// Radians; 0 faces north (-z), positive turns left.
    pub heading: f32,
    /// Metres per second along the heading; negative walking backwards.
    pub speed: f32,
    /// How far above the ground the feet stand (a road or footpath), eased so a kerb is a step, not a jump.
    lift: f32,
    /// Jumping: how high the feet are off what they stand on, metres, and how fast they rise (m/s).
    pub air: f32,
    rise: f32,
}

impl Walker {
    pub fn new(x: f32, z: f32, heading: f32, ground: &Heightfield, at: &Footing) -> Self {
        let lift = at.paving.map_or(0.0, |p| p.lift([x, z]));
        Self { x, y: ground.stand_at(x, z, lift), z, heading, speed: 0.0, lift, air: 0.0, rise: 0.0 }
    }

    /// Jumps, if both feet are on the ground. Whether it did.
    pub fn jump(&mut self) -> bool {
        let grounded = self.air <= 0.0 && self.rise <= 0.0;
        if grounded {
            self.rise = JUMP;
        }
        grounded
    }

    /// Advances one fixed tick of `dt` seconds: speeds up or slows to the asked pace (in the air it carries on
    /// as it took off), turns, walks, slides along house walls, parked vehicles and the lakeshore, and stands on
    /// whatever is underfoot, or rises and falls through a jump.
    pub fn step(&mut self, c: Stroll, dt: f32, ground: &Heightfield, at: &Footing) {
        let flying = self.air > 0.0 || self.rise > 0.0;
        let mut ahead = 1.0;
        if let Some(h) = c.face {
            self.heading += (angle_to(self.heading, h) * (1.0 - (-FACE_EASE * dt).exp())).clamp(-FACE_RATE * dt, FACE_RATE * dt);
            ahead = angle_to(self.heading, h).cos().max(0.0);
        } else {
            self.heading += c.turn.clamp(-1.0, 1.0) * TURN_RATE * dt;
        }
        if !flying {
            let want = ahead * if c.forward > 0.0 { c.forward.min(1.0) * if c.run { RUN } else { WALK } } else { c.forward.max(-1.0) * BACK };
            self.speed += (want - self.speed).clamp(-ACCEL * dt, ACCEL * dt);
        }
        let from = [self.x, self.z];
        let mut p = [self.x - self.heading.sin() * self.speed * dt, self.z - self.heading.cos() * self.speed * dt];
        let d = at.off_parked(p);
        p = [p[0] + d[0], p[1] + d[1]];
        if let Some(w) = at.walls {
            let d = w.push(p, RADIUS, 0.0);
            p = [p[0] + d[0], p[1] + d[1]];
        }
        if at.wet(p) {
            // Along the shore if one direction stays dry, else stop at the water's edge.
            p = [[p[0], from[1]], [from[0], p[1]]].into_iter().find(|q| !at.wet(*q)).unwrap_or(from);
        }
        self.x = p[0].clamp(1.0, ground.size_x - 1.0);
        self.z = p[1].clamp(1.0, ground.size_z - 1.0);
        let lift = at.paving.map_or(0.0, |w| w.lift([self.x, self.z]));
        self.lift += (lift - self.lift) * (dt * 18.0).min(1.0);
        if flying {
            self.rise -= GRAVITY * dt;
            self.air += self.rise * dt;
            if self.air <= 0.0 {
                (self.air, self.rise) = (0.0, 0.0);
            }
        }
        self.y = ground.stand_at(self.x, self.z, self.lift) + self.air;
    }
}

/// The raised surfaces the city's road builder lays over the ground (game/src/city.rs): asphalt, the dusty
/// shoulders beside it and the footpaths along main roads, so feet stand on them rather than in them.
pub struct Paving {
    /// Each road segment: its ends, kind (1 main, 2 secondary, 3 local) and which road it belongs to.
    segments: Vec<(P, P, u8, u32)>,
    /// Which of them have footpaths.
    paths: Vec<bool>,
    origin: P,
    columns: usize,
    rows: usize,
    cells: Vec<Vec<u32>>,
}

const PAVING_CELL: f32 = 12.0;
/// The widest a road reaches beside its centre line, shoulders included.
const PAVING_REACH: f32 = 3.7 + 2.5;

/// Half a road's asphalt width by kind (city.rs `road_width`).
fn half_width(kind: u8) -> f32 {
    crate::traffic::half_width(kind)
}

/// city.rs `road_lift`, and its shoulders and footpaths.
fn asphalt(kind: u8) -> f32 {
    0.25 + (4.0 - kind.clamp(1, 3) as f32) * 0.02
}

fn shoulder(kind: u8) -> f32 {
    0.12 + (4.0 - kind.clamp(1, 3) as f32) * 0.02
}

const KERB: f32 = 0.2;
const FOOTPATH: f32 = 1.9;
const FOOTPATH_RISE: f32 = 0.13;
const SHOULDER: f32 = 2.5;

/// Metres from `p` to the segment `a`-`b`.
pub fn to_segment(p: P, a: P, b: P) -> f32 {
    let (ab, ap) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
    let t = ((ap[0] * ab[0] + ap[1] * ab[1]) / (ab[0] * ab[0] + ab[1] * ab[1]).max(1e-9)).clamp(0.0, 1.0);
    let d = [ap[0] - ab[0] * t, ap[1] - ab[1] * t];
    (d[0] * d[0] + d[1] * d[1]).sqrt()
}

impl Paving {
    /// From each road's kind and centre line, as the city has them; main roads have footpaths where it is `town`.
    pub fn new(roads: &[(u8, Vec<P>)], town: impl Fn(P) -> bool) -> Self {
        let (mut segments, mut paths) = (Vec::new(), Vec::new());
        for (r, (kind, line)) in roads.iter().enumerate() {
            for w in line.windows(2) {
                segments.push((w[0], w[1], *kind, r as u32));
                paths.push(*kind <= 2 && town([(w[0][0] + w[1][0]) / 2.0, (w[0][1] + w[1][1]) / 2.0]));
            }
        }
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        for (a, b, _, _) in &segments {
            for p in [a, b] {
                (lo, hi) = ([lo[0].min(p[0]), lo[1].min(p[1])], [hi[0].max(p[0]), hi[1].max(p[1])]);
            }
        }
        if segments.is_empty() {
            return Self { segments, paths, origin: [0.0; 2], columns: 0, rows: 0, cells: Vec::new() };
        }
        let origin = [lo[0] - PAVING_REACH, lo[1] - PAVING_REACH];
        let columns = ((hi[0] - lo[0] + 2.0 * PAVING_REACH) / PAVING_CELL) as usize + 1;
        let rows = ((hi[1] - lo[1] + 2.0 * PAVING_REACH) / PAVING_CELL) as usize + 1;
        let mut cells = vec![Vec::new(); columns * rows];
        let key = |v: f32, o: f32, n: usize| (((v - o) / PAVING_CELL).floor().max(0.0) as usize).min(n - 1);
        for (i, (a, b, _, _)) in segments.iter().enumerate() {
            for z in key(a[1].min(b[1]) - PAVING_REACH, origin[1], rows)..=key(a[1].max(b[1]) + PAVING_REACH, origin[1], rows) {
                for x in key(a[0].min(b[0]) - PAVING_REACH, origin[0], columns)..=key(a[0].max(b[0]) + PAVING_REACH, origin[0], columns) {
                    cells[z * columns + x].push(i as u32);
                }
            }
        }
        Self { segments, paths, origin, columns, rows, cells }
    }

    /// How far above the ground the surface at `p` is, metres: a road's asphalt wherever any road is, else a
    /// main road's footpath (which stops short of other roads, as the builder lays it), else a shoulder, else 0.
    pub fn lift(&self, p: P) -> f32 {
        self.at(p).1
    }

    /// How many roads run within `PAVING_REACH` of `p`.
    pub fn roads_near(&self, p: P) -> usize {
        let (x, z) = ((p[0] - self.origin[0]) / PAVING_CELL, (p[1] - self.origin[1]) / PAVING_CELL);
        if !(x >= 0.0 && z >= 0.0 && (x as usize) < self.columns && (z as usize) < self.rows) {
            return 0;
        }
        let mut roads: Vec<u32> = self.cells[z as usize * self.columns + x as usize].iter().map(|&i| self.segments[i as usize]).filter(|&(a, b, ..)| to_segment(p, a, b) < PAVING_REACH).map(|(.., r)| r).collect();
        roads.sort_unstable();
        roads.dedup();
        roads.len()
    }

    /// What the road builder laid at `p`, and how far above the ground it lies: see `lift`.
    pub fn at(&self, p: P) -> (Laid, f32) {
        let (x, z) = ((p[0] - self.origin[0]) / PAVING_CELL, (p[1] - self.origin[1]) / PAVING_CELL);
        if !(x >= 0.0 && z >= 0.0 && (x as usize) < self.columns && (z as usize) < self.rows) {
            return (Laid::Bare, 0.0);
        }
        let near = &self.cells[z as usize * self.columns + x as usize];
        let (mut road, mut path, mut side) = ((Laid::Bare, 0.0f32), None, (Laid::Bare, 0.0f32));
        for &i in near {
            let (a, b, kind, r) = self.segments[i as usize];
            let (d, half) = (to_segment(p, a, b), half_width(kind));
            if d < half {
                if asphalt(kind) > road.1 {
                    road = (Laid::Road(kind), asphalt(kind));
                }
            } else if self.paths[i as usize] && d >= half + KERB / 2.0 && d < half + KERB + FOOTPATH {
                path = Some((r, asphalt(kind) + FOOTPATH_RISE));
            }
            if d < half + SHOULDER && shoulder(kind) > side.1 {
                side = (Laid::Shoulder, shoulder(kind));
            }
        }
        if road.1 > 0.0 {
            return road;
        }
        if let Some((r, lift)) = path {
            let crossing = near.iter().any(|&i| {
                let (a, b, kind, o) = self.segments[i as usize];
                o != r && to_segment(p, a, b) < half_width(kind) + 0.6
            });
            if !crossing {
                return (Laid::Path, lift);
            }
        }
        side
    }
}

/// What the road builder laid somewhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Laid {
    Bare,
    /// Asphalt of a road of this kind (1 main, 2 secondary, 3 local).
    Road(u8),
    /// A main road's slab footpath.
    Path,
    /// The packed dust beside a road.
    Shoulder,
}

// ---- Getting in and out ------------------------------------------------------------------------------------

/// Metres from a parked vehicle within which the player can get in (S6).
pub const ENTER: f32 = 4.0;

/// How far `p` is from the body of a vehicle at `at` facing `heading`, made of `circles` (offset ahead along the
/// heading, radius): to the nearest circle's edge, 0 when touching it.
pub fn reach(p: P, at: P, heading: f32, circles: &[(f32, f32)]) -> f32 {
    let f = [-heading.sin(), -heading.cos()];
    circles
        .iter()
        .map(|&(along, r)| {
            let c = [at[0] + f[0] * along, at[1] + f[1] * along];
            (((p[0] - c[0]).powi(2) + (p[1] - c[1]).powi(2)).sqrt() - r).max(0.0)
        })
        .fold(f32::MAX, f32::min)
}

/// A parked vehicle, if there is one: where it is, its heading and its circles (as `reach` takes them).
pub type Parked<'a> = Option<(P, f32, &'a [(f32, f32)])>;

/// Which of the parked vehicles someone at `p` gets into: the nearest within `ENTER`.
pub fn nearest(p: P, parked: &[Parked]) -> Option<usize> {
    parked
        .iter()
        .enumerate()
        .filter_map(|(i, v)| v.map(|(at, h, c)| (i, reach(p, at, h, c))))
        .filter(|&(_, d)| d <= ENTER)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

/// Where someone getting off a vehicle at `at` facing `heading` stands: `side` metres out on its right (the
/// driver's side in Nepal), else on its left, behind, ahead, then further round, wherever `free` allows; on the
/// vehicle's spot if nowhere does.
pub fn beside(at: P, heading: f32, side: f32, free: impl Fn(P) -> bool) -> P {
    let (right, ahead) = ([heading.cos(), -heading.sin()], [-heading.sin(), -heading.cos()]);
    for d in [side, side + 1.0, side + 2.5, side + 5.0] {
        for k in [0.0, 6.0, 9.0, 3.0, 1.0, 11.0, 5.0, 7.0, 2.0, 10.0, 4.0, 8.0] {
            let a = k * PI / 6.0; // 0 right, 3 ahead, 6 left, 9 behind
            let (c, s) = (a.cos(), a.sin());
            let p = [at[0] + (right[0] * c + ahead[0] * s) * d, at[1] + (right[1] * c + ahead[1] * s) * d];
            if free(p) {
                return p;
            }
        }
    }
    at
}

// ---- Other players -----------------------------------------------------------------------------------------

/// Other players are drawn this far in the past, seconds, so there is nearly always a newer snapshot to move
/// toward (the server sends 10 a second).
pub const DELAY: f64 = 0.15;
const HISTORY: usize = 8;
/// A jump this long between two snapshots (metres) is a teleport, not a move: shown at once.
const SNAP: f32 = 80.0;

/// A player as a snapshot record gives them (`[id, x, y, z, h, v, s, e]`), and, once interpolated, how fast
/// they turn and climb.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Seen {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub heading: f32,
    /// 0 scooter, 1 car, 2 plane, 3 on foot.
    pub vehicle: u8,
    pub speed: f32,
    pub emote: u8,
    /// Radians per second, positive turning left, and metres per second up.
    pub turn: f32,
    pub climb: f32,
}

impl Seen {
    /// From one record, `[id, x, y, z, h, v, s, e]`.
    pub fn from_record(r: &[f32]) -> Self {
        Self { x: r[1], y: r[2], z: r[3], heading: r[4], vehicle: r[5] as u8, speed: r[6], emote: r[7] as u8, turn: 0.0, climb: 0.0 }
    }
}

/// The shortest way round from angle `a` to angle `b`, radians in -π..π.
pub fn angle_to(a: f32, b: f32) -> f32 {
    (b - a + PI).rem_euclid(TAU) - PI
}

/// One other player's last few snapshots and when each arrived.
#[derive(Clone, Debug, Default)]
pub struct Track {
    times: [f64; HISTORY],
    seen: [Seen; HISTORY],
    len: usize,
    /// Where the next snapshot goes (a ring).
    next: usize,
}

impl Track {
    /// A snapshot arriving at `t` seconds. One the same as the last is dropped: it says nothing new, and the
    /// page may hand the same records over more than once.
    pub fn push(&mut self, t: f64, s: Seen) {
        if let Some((last_t, last)) = self.get(self.len.wrapping_sub(1))
            && (last == s || t <= last_t)
        {
            return;
        }
        self.times[self.next] = t;
        self.seen[self.next] = s;
        self.next = (self.next + 1) % HISTORY;
        self.len = (self.len + 1).min(HISTORY);
    }

    /// The `k`th snapshot kept, oldest first.
    fn get(&self, k: usize) -> Option<(f64, Seen)> {
        (k < self.len).then(|| {
            let i = (self.next + HISTORY - self.len + k) % HISTORY;
            (self.times[i], self.seen[i])
        })
    }

    /// Where the player was at `t` (already `DELAY` in the past): between the snapshots either side, heading the
    /// short way round; the vehicle and emote of the earlier one; held at the ends.
    pub fn at(&self, t: f64) -> Option<Seen> {
        let (first_t, first) = self.get(0)?;
        if t <= first_t {
            return Some(first);
        }
        for k in 1..self.len {
            let ((ta, a), (tb, b)) = (self.get(k - 1)?, self.get(k)?);
            if t < tb {
                let span = (tb - ta) as f32;
                let f = ((t - ta) as f32 / span).clamp(0.0, 1.0);
                if (b.x - a.x).hypot(b.z - a.z) > SNAP {
                    return Some(if f < 0.5 { a } else { b });
                }
                let mix = |p: f32, q: f32| p + (q - p) * f;
                let turn = angle_to(a.heading, b.heading);
                return Some(Seen {
                    x: mix(a.x, b.x),
                    y: mix(a.y, b.y),
                    z: mix(a.z, b.z),
                    heading: a.heading + turn * f,
                    speed: mix(a.speed, b.speed),
                    turn: turn / span,
                    climb: (b.y - a.y) / span,
                    ..a
                });
            }
        }
        self.get(self.len - 1).map(|(_, s)| s)
    }
}

// ---- The gait and emotes -----------------------------------------------------------------------------------

/// The figure's proportions (game/src/traffic.rs builds them): hip to knee, knee to sole, the hips standing, the
/// shoulder, upper arm (shoulder to elbow) and forearm (elbow to the middle of the hand), metres.
pub const THIGH: f32 = 0.44;
pub const SHIN: f32 = 0.46;
pub const HIPS: f32 = 0.9;
/// The torso turns about this point (above the hips) to bow and sway.
pub const WAIST: f32 = 0.92;
/// The ankle's height over the sole, and the ball of the foot ahead of it, for hips at `HIPS`.
const ANKLE: f32 = 0.09;
const BALL: f32 = 0.135;
/// The gait's own speeds, whatever the player's are: a stroll, whose stride is `STROLL_STRIDE` long, and where
/// walking has turned into running.
const STROLL: f32 = 1.4;
const STROLL_STRIDE: f32 = 1.25;
const BREAK: [f32; 2] = [2.3, 3.4];

/// How a person holds themselves this moment, as the joint angles the game turns its figure's limbs by. Left
/// first in each pair. Angles are radians; see `Gait::pose` for what turns which way.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    /// The hip joints' height above the ground (`HIPS` standing straight).
    pub hips: f32,
    /// The torso about `WAIST`: bowing forward, leaning to the right, turned to the left.
    pub bow: f32,
    pub lean: f32,
    pub turn: f32,
    /// Each leg: the thigh swung forward, and the knee bent.
    pub legs: [[f32; 2]; 2],
    /// Each arm: the shoulder swung forward, raised out to the side, and turned in; the elbow bent forward, and
    /// bent on outward in the plane the arm was raised in.
    pub arms: [[f32; 5]; 2],
    /// How far each palm turns to the front (0 hanging, 1 shown), and how far both hands are joined at the chest.
    pub palms: [f32; 2],
    pub join: f32,
    /// The head turned to the left.
    pub look: f32,
    /// The hips moved to the right, metres, and turned to the left against the shoulders.
    pub sway: f32,
    pub twist: f32,
    /// How far they stand at ease, feet apart (0 on the move, 1 standing).
    pub stand: f32,
}

/// Emotes (S5).
pub const WAVE: u8 = 1;
pub const NAMASTE: u8 = 2;
pub const DANCE: u8 = 3;
pub const CHEER: u8 = 4;
/// Not a player's: somebody of the city telling something, one hand going with the words.
pub const TALK: u8 = 5;

/// A person's stride and emote over time: one per figure.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gait {
    /// Where the left leg is in its stride, 0..1 (the right is half a stride on): 0 as its foot comes down.
    pub phase: f32,
    /// The speed the stride has settled to, m/s, easing after the real one so setting off and stopping don't
    /// snap; not a number until first posed.
    pace: f32,
    /// The emote showing, how far it has blended in (0..1) and how long it has played, seconds.
    emote: u8,
    weight: f32,
    time: f32,
    /// This person's thigh (hip to knee) and shin (knee to sole), metres.
    legs: [f32; 2],
}

impl Default for Gait {
    fn default() -> Self {
        Self::with_legs(THIGH, SHIN)
    }
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// The thigh's swing and the knee's bend that put the ankle `forward` metres ahead of the hip joint and `down`
/// metres below it (two-bone IK, the knee bending forward).
fn reach_foot([a, b]: [f32; 2], forward: f32, down: f32) -> [f32; 2] {
    let d = forward.hypot(down).clamp(0.2, (a + b) * 0.999);
    let knee = PI - ((a * a + b * b - d * d) / (2.0 * a * b)).clamp(-1.0, 1.0).acos();
    let thigh = forward.atan2(down) + ((a * a + d * d - b * b) / (2.0 * a * d)).clamp(-1.0, 1.0).acos();
    [thigh, knee]
}

/// Where the middle joint of a limb goes (a knee, an elbow) for its end to reach `target` from `root`, the two
/// bones `a` and `b` long, bending toward `pole`. Out of reach, the limb points straight at the target.
pub fn bend(root: [f32; 3], target: [f32; 3], a: f32, b: f32, pole: [f32; 3]) -> [f32; 3] {
    let v = [target[0] - root[0], target[1] - root[1], target[2] - root[2]];
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-5);
    let dir = v.map(|x| x / len);
    let d = len.clamp((a - b).abs() + 1e-4, (a + b) * 0.9999);
    let along = (a * a - b * b + d * d) / (2.0 * d);
    let out = (a * a - along * along).max(0.0).sqrt();
    // The pole's direction, square to the limb.
    let p = [pole[0] - root[0], pole[1] - root[1], pole[2] - root[2]];
    let k = p[0] * dir[0] + p[1] * dir[1] + p[2] * dir[2];
    let side = [p[0] - dir[0] * k, p[1] - dir[1] * k, p[2] - dir[2] * k];
    let l = (side[0] * side[0] + side[1] * side[1] + side[2] * side[2]).sqrt().max(1e-6);
    [0, 1, 2].map(|i| root[i] + dir[i] * along + side[i] / l * out)
}

/// From `a` to `b` over `u` 0..`long`, setting off at `from` and arriving at `to` (each a rate per `u`).
fn arc(u: f32, long: f32, [a, from]: [f32; 2], [b, to]: [f32; 2]) -> f32 {
    let s = u / long;
    mix(a, b, smooth(0.0, 1.0, s)) + long * (from * s * (1.0 - s).powi(8) - to * (1.0 - s) * s.powi(8))
}

/// How legs `legs` long (hip to knee, knee to ankle) stride at one speed. A foot on the ground is placed first and
/// the leg reaches for it; in the air the joints swing from how they left the ground to how they meet it again.
struct Stride {
    legs: [f32; 2],
    size: f32,
    /// Two steps, metres, and the share of them a foot is on the ground: under half is running, with a flight.
    long: f32,
    contact: f32,
    /// How far ahead of the hips the ankle comes down, metres, when in its contact the heel starts to rise (0..1),
    /// and how far it has turned up over the ball of the foot as that leaves the ground, radians.
    front: f32,
    rise: f32,
    heel: f32,
    /// The hips' middle height, how far they go up and down from it, metres, and the phase they are lowest at.
    hips: f32,
    bob: f32,
    low: f32,
    /// The furthest the thigh swings forward and the knee bends, radians, each with when in the swing (0..1).
    peaks: [[f32; 2]; 2],
}

impl Stride {
    fn new(v: f32, legs: [f32; 2], size: f32) -> Self {
        let run = smooth(BREAK[0], BREAK[1], v);
        let fast = smooth(3.0, 6.0, v); // from a jog to a full run
        let brisk = (v / STROLL).min(1.0);
        // Shorter strides when slow, so a person setting off or stopping shuffles; a runner's quicken a little.
        let long = size * mix(STROLL_STRIDE * (v / STROLL).sqrt(), 2.0 * v / (2.1 + v / 6.0), run);
        // The ground a foot covers is as much as the leg can reach, so the faster, the shorter it stays.
        let contact = (mix(0.77, 0.83, run) * size / long.max(1e-3)).min(0.6);
        let low = mix(-0.02, contact / 2.0 + 0.01, run);
        let bob = size * mix(0.021 * brisk, mix(0.018, 0.024, fast), run);
        let thigh = mix(mix(0.1, 0.5, smooth(0.0, 1.1, v)), mix(0.72, 0.92, fast), run);
        let knee = mix(mix(0.2, 1.05, smooth(0.0, 0.8, v)), mix(1.55, 1.9, fast), run);
        Stride { legs, size, long, contact, front: mix(0.33, 0.32, run) * contact * long, rise: mix(0.42, 0.3, run), heel: 0.88 * smooth(0.0, 1.2, v), hips: size * mix(mix(0.893, 0.87, brisk), 0.829, run * (2.0 - run)), bob, low, peaks: [[thigh, mix(0.72, 0.7, run)], [knee, mix(0.33, 0.4, run)]] }
    }

    /// The hip joints' height, twice down and up a stride: over the leg that carries when walking, in flight running.
    fn hips(&self, phase: f32) -> f32 {
        self.hips - self.bob * (2.0 * TAU * (phase - self.low)).cos()
    }

    /// The thigh and knee of a foot on the ground: flat, then rolling up over its ball.
    fn stance(&self, p: f32) -> [f32; 2] {
        let turn = self.heel * ((p / self.contact - self.rise) / (1.0 - self.rise)).max(0.0).powi(2);
        let ((s, c), a, b) = (turn.sin_cos(), ANKLE * self.size, BALL * self.size);
        reach_foot(self.legs, self.front - self.long * p + b - b * c + a * s, self.hips(p) - a * c - b * s)
    }

    /// The thigh and knee at `p` of this leg's own stride.
    fn leg(&self, p: f32) -> [f32; 2] {
        if p < self.contact {
            return self.stance(p);
        }
        const H: f32 = 1e-3;
        let air = 1.0 - self.contact;
        let u = (p - self.contact) / air;
        let [off, before, land, after] = [self.contact, self.contact - H, 0.0, H].map(|p| self.stance(p));
        [0, 1].map(|i| {
            let [peak, when] = self.peaks[i];
            // Leaving and landing at the rates the ground moves the leg, so a foot neither snaps up nor stamps.
            let (left, met) = ([off[i], (off[i] - before[i]) / H * air], [land[i], (after[i] - land[i]) / H * air]);
            let bend = if u < when { arc(u, when, left, [peak, 0.0]) } else { arc(u - when, 1.0 - when, [peak, 0.0], met) };
            if i == 1 { bend.max(0.09) } else { bend }
        })
    }
}

impl Gait {
    /// A gait for legs `thigh` and `shin` long (to the sole), metres: shorter legs take shorter strides.
    pub fn with_legs(thigh: f32, shin: f32) -> Self {
        Gait { phase: 0.0, pace: f32::NAN, emote: 0, weight: 0.0, time: 0.0, legs: [thigh, shin] }
    }

    /// The hip joints' height standing straight.
    pub fn hips(&self) -> f32 {
        self.legs[0] + self.legs[1]
    }

    /// Moves the stride on by `dt` seconds at `speed` m/s (negative walking backwards), blends toward `emote`
    /// (0 none), and gives the pose. Feet planted on the ground stay put while the body moves over them: see
    /// `Stride`.
    pub fn pose(&mut self, speed: f32, emote: u8, dt: f32) -> Pose {
        self.pace = if self.pace.is_nan() { speed } else { self.pace + ((speed - self.pace) * (1.0 - (-dt / 0.12).exp())).clamp(-9.0 * dt, 9.0 * dt) };
        let v = self.pace.abs();
        let size = self.hips() / HIPS;
        let (run, fast) = (smooth(BREAK[0], BREAK[1], v), smooth(3.0, 6.0, v));
        let ankle = ANKLE * size;
        let legs = [self.legs[0], self.legs[1] - ankle];
        let stride = Stride::new(v, legs, size);
        // At most four steps a second, setting off faster than the stride has opened.
        self.phase = (self.phase + (speed / stride.long.max(0.05)).clamp(-2.0, 2.0) * dt).rem_euclid(1.0);
        let moving = smooth(0.0, 0.6, v);
        let mut hips = mix(0.996 * self.hips(), stride.hips(self.phase), moving);
        // Each foot, were it flat: its ankle ahead of the hips (m), and how far it is above the ground.
        let feet = [0.0, 0.5].map(|o| {
            let p = (self.phase + o) % 1.0;
            let [thigh, knee] = stride.leg(p);
            // At ease the right foot is a little ahead, its knee soft.
            let ease = if o > 0.0 { 0.07 * (1.0 - moving) * size } else { 0.0 };
            let ahead = legs[0] * thigh.sin() + legs[1] * (thigh - knee).sin();
            let up = stride.hips(p) - legs[0] * thigh.cos() - legs[1] * (thigh - knee).cos() - ankle;
            (ease + ahead, up.max(0.0) * moving, p < stride.contact)
        });
        // The hips sink if they must for a planted foot to stay in reach.
        for &(f, up, down) in &feet {
            if down {
                hips = hips.min(up + ankle + ((legs[0] + legs[1]).powi(2) * 0.998 - f * f).max(0.0).sqrt());
            }
        }

        // Arms swing against the legs: loose at a walk, bent square and driving from hip to chest at a run.
        let swing = mix(0.38, mix(0.55, 0.7, fast), run) * moving;
        let elbow = mix(mix(0.18, 0.39, moving), 1.55, smooth(2.0, 4.2, v)); // folding a little after the legs break into a run
        let arm = |i: usize| {
            let opposite = (TAU * (self.phase + if i == 0 { 0.5 } else { 0.0 })).cos();
            [swing * opposite - 0.12 * run, 0.1 + 0.04 * run, 0.3 * run, elbow + mix(0.13, 0.22, run) * moving * opposite, 0.0]
        };
        let turning = moving * (TAU * self.phase).cos(); // 1 as the left foot comes down, ahead
        let mut pose = Pose { hips, bow: mix(0.04, mix(0.14, 0.2, fast), run) * moving, lean: 0.0, turn: mix(0.08, 0.16, run) * turning, twist: -mix(0.05, 0.08, run) * turning, sway: -mix(0.022, 0.012, run) * size * (TAU * (self.phase - 0.05)).sin() * moving, legs: [[0.0; 2]; 2], arms: [arm(0), arm(1)], ..Pose::default() };

        // The emote: out of the old one first, then into the new one.
        if emote != self.emote {
            self.weight -= dt / 0.2;
            if self.weight <= 0.0 {
                (self.emote, self.weight, self.time) = (emote, 0.0, 0.0);
            }
        } else if self.emote != 0 {
            self.weight = (self.weight + dt / 0.3).min(1.0);
        }
        self.time += dt;
        let w = smooth(0.0, 1.0, self.weight.max(0.0));
        let t = self.time;
        let beat = |hz: f32| (TAU * hz * t).sin();
        let (mut arms, mut bow, mut lean, mut turn, mut bounce): ([Option<[f32; 5]>; 2], f32, f32, f32, f32) = ([None; 2], 0.0, 0.0, 0.0, 0.0);
        match self.emote {
            // The right hand up beside the head, waving.
            WAVE => (arms[1], lean) = (Some([0.25, 1.85, 0.0, 0.15, 1.35 + 0.4 * beat(2.2)]), -0.05),
            // Palms together before the chest, and a slight bow now and then.
            NAMASTE => {
                let u = (t % 2.6) / 2.6;
                arms = [Some([0.5, 0.3, 0.95, 1.95, 0.0]); 2];
                bow = 0.3 * if (0.15..0.65).contains(&u) { (PI * (u - 0.15) / 0.5).sin().powi(2) } else { 0.0 };
            }
            // Arms up and pumping in turn, hips swaying, a bounce on every beat.
            DANCE => {
                let s = beat(1.0);
                arms = [Some([0.3, 1.3 + 0.4 * s, 0.0, 0.2, 1.3]), Some([0.3, 1.3 - 0.4 * s, 0.0, 0.2, 1.3])];
                (lean, turn, bounce) = (0.12 * s, 0.22 * beat(0.5), 0.06 * (1.0 - (TAU * 2.0 * t).cos()) / 2.0);
            }
            // Both arms high in a V, punching up, bobbing.
            CHEER => {
                let up = Some([0.2, 2.65 + 0.18 * beat(2.4), 0.0, 0.15, 0.2]);
                (arms, bow, bounce) = ([up; 2], -0.06, 0.05 * (1.0 - (TAU * 2.4 * t).cos()) / 2.0);
            }
            // The right forearm up, its palm half open, moving with the words and never quite in time.
            TALK => {
                let b = 0.6 * beat(0.55) + 0.4 * beat(0.9);
                arms[1] = Some([0.35 + 0.08 * b, 0.2, 0.15 + 0.12 * beat(0.4), 1.25 + 0.22 * b, 0.0]);
                (bow, lean) = (0.05 + 0.02 * b, 0.015 * beat(0.4));
            }
            _ => {}
        }
        // Standing about: the weight moves from foot to foot, the chest breathes, the eyes wander.
        let idle = (1.0 - moving) * (1.0 - w);
        let over = (2.2 * (0.31 * t + 0.9).sin()).clamp(-1.0, 1.0); // a while on one leg, then the other
        pose.stand = 1.0 - moving;
        pose.sway += (1.0 - moving) * 0.028 * size * smooth(-1.0, 1.0, over).mul_add(2.0, -1.0);
        pose.lean += idle * 0.012 * (0.7 * t).sin();
        pose.bow += idle * (0.02 + 0.012 * (1.6 * t).sin());
        for (k, a) in pose.arms.iter_mut().enumerate() {
            a[0] += idle * (0.05 + 0.02 * (0.5 * t + k as f32).sin() + 0.05 * k as f32);
            a[3] += idle * (0.1 + 0.08 * k as f32);
        }
        pose.look = idle * 0.4 * smooth(-0.6, 0.6, (0.45 * t).sin() * (0.17 * t + 1.0).sin()) - idle * 0.2;
        for ((pose_arm, palm), e) in pose.arms.iter_mut().zip(&mut pose.palms).zip(arms) {
            if let Some(e) = e {
                *palm = match self.emote {
                    NAMASTE => 0.0,
                    TALK => 0.6 * w,
                    _ => w,
                };
                for (a, b) in pose_arm.iter_mut().zip(e) {
                    *a = mix(*a, b, w);
                }
            }
        }
        pose.join = if self.emote == NAMASTE { w } else { 0.0 };
        pose.bow += bow * w;
        pose.lean += lean * w;
        pose.turn += turn * w;
        pose.hips -= bounce * w * size;
        for (leg, (f, up, _)) in pose.legs.iter_mut().zip(feet) {
            *leg = reach_foot(legs, f, pose.hips - up - ankle);
        }
        pose
    }
}

impl Pose {
    /// In the air `up` metres over what the feet stand on (a jump): knees drawn up and arms out for balance,
    /// blending in over the first few centimetres so take-off and landing don't snap.
    pub fn leap(&mut self, up: f32) {
        let k = smooth(0.0, 0.12, up);
        for (leg, tuck) in self.legs.iter_mut().zip([[0.75, 1.1], [0.35, 0.75]]) {
            *leg = [mix(leg[0], tuck[0], k), mix(leg[1], tuck[1], k)];
        }
        for arm in &mut self.arms {
            arm[1] += 0.4 * k;
        }
    }
}

/// How the foot of leg `k` (0 left) is turned in a pose, for legs `thigh` and `shin` long (to the sole) with the
/// ankle `ankle` metres over the sole: the heel turned up over the ball of the foot, which stays on the ground until
/// the foot leaves it, and the toes bent back by the ground under them. Radians, 0 flat.
pub fn foot(p: &Pose, k: usize, [thigh, shin]: [f32; 2], ankle: f32) -> [f32; 2] {
    let ([swing, knee], ball) = (p.legs[k], BALL * (thigh + shin) / HIPS);
    let tilt = swing - knee; // the shin's: a foot in the air behind hangs about square to it, and levels as it comes through
    let behind = smooth(0.0, 0.25, -(thigh * swing.sin() + (shin - ankle) * tilt.sin()) * HIPS / (thigh + shin));
    let (up, long) = (p.hips - thigh * swing.cos() - (shin - ankle) * tilt.cos(), ankle.hypot(ball));
    let most = (up / long).clamp(-1.0, 1.0).asin() - ankle.atan2(ball) + (up - long).max(0.0) * 12.0;
    let hangs = behind.max(smooth(0.1, 0.3, up - ankle));
    let heel = most.min(-1.4 * tilt * hangs).clamp(0.0, 1.6);
    [heel, heel * (1.0 - smooth(0.0, 0.06, up - ankle * heel.cos() - ball * heel.sin()))]
}

/// Where the middle of each hand is, in the figure's own metres (x right, y up, z back), for a pose: the
/// game's joint order (game/src/foot.rs `joints`).
pub fn hands(p: &Pose) -> [[f32; 3]; 2] {
    arms(p).map(|[_, _, hand]| hand)
}

/// Each arm's shoulder, elbow and the middle of its hand, left then right, as `hands` places them.
pub fn arms(p: &Pose) -> [[[f32; 3]; 3]; 2] {
    fn rx(a: f32, v: [f32; 3]) -> [f32; 3] {
        let (s, c) = a.sin_cos();
        [v[0], v[1] * c - v[2] * s, v[1] * s + v[2] * c]
    }
    fn ry(a: f32, v: [f32; 3]) -> [f32; 3] {
        let (s, c) = a.sin_cos();
        [v[0] * c + v[2] * s, v[1], -v[0] * s + v[2] * c]
    }
    fn rz(a: f32, v: [f32; 3]) -> [f32; 3] {
        let (s, c) = a.sin_cos();
        [v[0] * c - v[1] * s, v[0] * s + v[1] * c, v[2]]
    }
    let add = |a: [f32; 3], b: [f32; 3]| [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
    let torso = |v: [f32; 3]| ry(p.turn, rx(-p.bow, rz(-p.lean, v)));
    [-1.0f32, 1.0].map(|side| {
        let a = p.arms[(side > 0.0) as usize];
        let shoulder = |v| rz(side * a[1], rx(a[0], ry(side * a[2], v)));
        let elbow = |v| rz(side * a[4], rx(a[3], v));
        let at = [0.183 * side, 1.385 - WAIST, 0.0];
        let upper = add(at, shoulder([0.0, -0.29, 0.01]));
        let hand = add(upper, shoulder(elbow([0.0, -0.295, -0.035])));
        [at, upper, hand].map(|v| {
            let v = torso(v);
            [v[0], v[1] + WAIST + p.hips - HIPS, v[2]]
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat() -> Heightfield {
        Heightfield::new(2, 2, 200.0, 200.0, vec![10.0; 4])
    }

    fn rec(id: f32, x: f32, z: f32, h: f32) -> [f32; 8] {
        [id, x, 0.0, z, h, 3.0, 1.4, 0.0]
    }

    #[test]
    fn others_are_drawn_between_snapshots_in_time() {
        let mut t = Track::default();
        assert_eq!(t.at(1.0), None, "nothing heard yet");
        t.push(1.0, Seen::from_record(&rec(7.0, 0.0, 0.0, 0.0)));
        t.push(1.1, Seen::from_record(&rec(7.0, 1.0, -2.0, 0.0)));
        let s = t.at(1.075).unwrap();
        assert!((s.x - 0.75).abs() < 1e-4 && (s.z + 1.5).abs() < 1e-4, "three quarters of the way: {s:?}");
        assert_eq!(t.at(0.5).unwrap().x, 0.0, "before the first: held there");
        assert_eq!(t.at(9.0).unwrap().x, 1.0, "after the last: held there");
        // A ring of eight: older snapshots fall away, the newest stay in order.
        for k in 2..20 {
            t.push(1.0 + k as f64 * 0.1, Seen::from_record(&rec(7.0, k as f32, 0.0, 0.0)));
        }
        assert!((t.at(2.85).unwrap().x - 18.5).abs() < 1e-3);
        assert_eq!(t.at(0.0).unwrap().x, 12.0, "the oldest kept");
    }

    #[test]
    fn headings_turn_the_short_way_round() {
        let mut t = Track::default();
        t.push(0.0, Seen::from_record(&rec(1.0, 0.0, 0.0, 3.0)));
        t.push(0.1, Seen::from_record(&rec(1.0, 0.0, 0.0, -3.0))); // 0.28 rad on, across ±π
        let h = t.at(0.05).unwrap().heading;
        assert!((h - (3.0 + (TAU - 6.0) / 2.0)).abs() < 1e-4, "through π, not 0: {h}");
        assert!((t.at(0.05).unwrap().turn - (TAU - 6.0) / 0.1).abs() < 1e-2, "turning left");
        assert!((angle_to(0.1, TAU - 0.1) + 0.2).abs() < 1e-5 && (angle_to(-3.1, 3.1) + 0.0832).abs() < 1e-3);
    }

    #[test]
    fn repeated_or_stale_snapshots_are_ignored_and_teleports_snap() {
        let mut t = Track::default();
        let a = Seen::from_record(&rec(1.0, 0.0, 0.0, 0.0));
        t.push(0.0, a);
        t.push(0.05, a); // the page handed the same records over twice
        t.push(0.1, Seen::from_record(&rec(1.0, 1.0, 0.0, 0.0)));
        t.push(0.08, Seen::from_record(&rec(1.0, 5.0, 0.0, 0.0))); // out of order
        assert!((t.at(0.05).unwrap().x - 0.5).abs() < 1e-4, "timed from the first, not the repeat");
        t.push(0.2, Seen::from_record(&rec(1.0, 500.0, 0.0, 0.0)));
        assert_eq!(t.at(0.14).unwrap().x, 1.0, "no sliding across the map");
        assert_eq!(t.at(0.16).unwrap().x, 500.0);
    }

    #[test]
    fn the_nearest_parked_vehicle_within_four_metres_is_the_one_to_get_into() {
        let scooter: &[(f32, f32)] = &[(0.45, 0.38), (-0.45, 0.38)];
        let car: &[(f32, f32)] = &[(1.0, 0.84), (-1.0, 0.84)];
        // The car faces north at the origin: its nose circle is at z -1, so 4 m past its edge is z -5.84.
        assert!((reach([0.0, -5.84], [0.0, 0.0], 0.0, car) - 4.0).abs() < 1e-4);
        assert_eq!(reach([0.5, -1.0], [0.0, 0.0], 0.0, car), 0.0, "touching");
        let parked = [Some(([10.0, 0.0], 0.0, scooter)), Some(([0.0, 0.0], 0.0, car)), None];
        assert_eq!(nearest([3.0, 0.0], &parked), Some(1), "the car, 2.3 m off, before the scooter");
        assert_eq!(nearest([7.5, 0.0], &parked), Some(0));
        assert_eq!(nearest([0.0, 30.0], &parked), None, "too far from both");
        assert_eq!(nearest([0.0, 0.0], &[None, None]), None, "nothing parked");
    }

    #[test]
    fn getting_out_steps_off_on_the_right_unless_a_wall_is_there() {
        // Facing north, the right is +x.
        let p = beside([0.0, 0.0], 0.0, 1.3, |_| true);
        assert!((p[0] - 1.3).abs() < 1e-4 && p[1].abs() < 1e-4, "{p:?}");
        let p = beside([0.0, 0.0], 0.0, 1.3, |p| p[0] < 0.5);
        assert!((p[0] + 1.3).abs() < 1e-4, "the left instead: {p:?}");
        let walls = Walls::new(&[(vec![[0.5, -20.0], [20.0, -20.0], [20.0, 20.0], [0.5, 20.0]], 6.0), (vec![[-20.0, -20.0], [-0.5, -20.0], [-0.5, 20.0], [-20.0, 20.0]], 6.0)]);
        let at = Footing { walls: Some(&walls), lake: &[], paving: None, parked: &[] };
        let p = beside([0.0, 0.0], 0.0, 1.3, |p| at.free(p));
        assert!(p[0].abs() < 1e-3 && p[1] > 1.0, "between two houses: out behind: {p:?}");
    }

    #[test]
    fn walking_stops_at_house_walls_and_the_lakeshore_and_follows_the_ground() {
        let ground = flat();
        let walls = Walls::new(&[(vec![[50.0, 40.0], [60.0, 40.0], [60.0, 60.0], [50.0, 60.0]], 6.0)]);
        let lake = [[100.0, 0.0], [200.0, 0.0], [200.0, 200.0], [100.0, 200.0]];
        let at = Footing { walls: Some(&walls), lake: &lake, paving: None, parked: &[] };
        // Running east (heading -π/2) toward the house's west wall at x 50.
        let mut w = Walker::new(40.0, 50.0, -PI / 2.0, &ground, &at);
        for _ in 0..600 {
            w.step(Stroll { forward: 1.0, run: true, ..Stroll::default() }, 1.0 / 60.0, &ground, &at);
        }
        assert!((w.x - (50.0 - RADIUS)).abs() < 0.02 && (w.z - 50.0).abs() < 1e-3, "against the wall: {w:?}");
        assert_eq!(w.y, 10.0, "on the ground");
        // North of the house, and on east into the lake at x 100: stops at the shore.
        let mut w = Walker::new(80.0, 20.0, -PI / 2.0, &ground, &at);
        for _ in 0..600 {
            w.step(Stroll { forward: 1.0, run: true, ..Stroll::default() }, 1.0 / 60.0, &ground, &at);
        }
        assert!(w.x < 100.0 && w.x > 99.8, "at the water's edge: {w:?}");
        // At a slant it walks on along the shore.
        w.heading = -PI / 4.0; // north-east
        let z = w.z;
        for _ in 0..60 {
            w.step(Stroll { forward: 1.0, ..Stroll::default() }, 1.0 / 60.0, &ground, &at);
        }
        assert!(w.x < 100.0 && w.z < z - 0.8, "slid north: {w:?}");
    }

    #[test]
    fn walking_and_running_speeds_and_turning() {
        let ground = flat();
        let at = Footing { walls: None, lake: &[], paving: None, parked: &[] };
        let mut w = Walker::new(100.0, 100.0, 0.0, &ground, &at);
        for _ in 0..120 {
            w.step(Stroll { forward: 1.0, ..Stroll::default() }, 1.0 / 60.0, &ground, &at);
        }
        assert!((w.speed - WALK).abs() < 1e-4);
        for _ in 0..120 {
            w.step(Stroll { forward: 1.0, run: true, turn: 1.0, ..Stroll::default() }, 1.0 / 60.0, &ground, &at);
        }
        assert!((w.speed - RUN).abs() < 1e-4 && (w.heading - 2.0 * TURN_RATE).abs() < 1e-3);
        for _ in 0..120 {
            w.step(Stroll { forward: -1.0, ..Stroll::default() }, 1.0 / 60.0, &ground, &at);
        }
        assert!((w.speed + BACK).abs() < 1e-4, "backwards, slowly");
    }

    #[test]
    fn feet_stand_on_the_road_footpath_and_shoulder() {
        // A main road (kind 1, 3.7 m half width) along z = 0 and a lane (kind 3) crossing it at x = 50.
        let paving = Paving::new(&[(1, vec![[0.0, 0.0], [100.0, 0.0]]), (3, vec![[50.0, -40.0], [50.0, 40.0]])], |_| true);
        assert!((paving.lift([20.0, 1.0]) - 0.31).abs() < 1e-4, "asphalt");
        assert!((paving.lift([20.0, 4.7]) - 0.44).abs() < 1e-4, "the footpath, a kerb up");
        assert!((paving.lift([20.0, 6.05]) - 0.18).abs() < 1e-4, "the shoulder beyond it");
        assert_eq!(paving.lift([20.0, 12.0]), 0.0, "the ground");
        assert!((paving.lift([50.0, 4.7]) - 0.27).abs() < 1e-4, "where the lane crosses: its asphalt, no footpath");
        assert!((paving.lift([52.8, 4.7]) - 0.18).abs() < 1e-4, "the footpath stops short of the lane: the shoulder");
        assert_eq!(paving.lift([500.0, 500.0]), 0.0, "off the map of roads");

        let ground = flat();
        let at = Footing { walls: None, lake: &[], paving: Some(&paving), parked: &[] };
        let mut w = Walker::new(20.0, 8.2, 0.0, &ground, &at); // walking north onto the footpath
        for _ in 0..105 {
            w.step(Stroll { forward: 1.0, ..Stroll::default() }, 1.0 / 60.0, &ground, &at);
        }
        assert!((w.y - 10.44).abs() < 1e-3, "up on the footpath: {w:?}");
    }

    #[test]
    fn a_jump_rises_about_half_a_metre_and_carries_the_run_up() {
        let ground = flat();
        let at = Footing { walls: None, lake: &[], paving: None, parked: &[] };
        let mut w = Walker::new(100.0, 150.0, 0.0, &ground, &at);
        let run = Stroll { forward: 1.0, run: true, ..Stroll::default() };
        for _ in 0..120 {
            w.step(run, 1.0 / 60.0, &ground, &at);
        }
        assert!(w.jump(), "from the ground");
        let (z0, mut top, mut ticks) = (w.z, 0.0f32, 0);
        let mut g = Gait::default();
        loop {
            // Let go of W in the air: the run-up carries on all the same.
            w.step(Stroll::default(), 1.0 / 60.0, &ground, &at);
            assert!(w.air == 0.0 || !w.jump(), "no second jump in the air");
            ticks += 1;
            top = top.max(w.air);
            let mut p = g.pose(w.speed, 0, 1.0 / 60.0);
            p.leap(w.air);
            assert!(soles(&p).iter().all(|f| f.1 + w.air > -1e-3), "feet never under the ground mid-jump");
            if w.air == 0.0 {
                break;
            }
        }
        let airtime = ticks as f32 / 60.0;
        assert!((top - 0.49).abs() < 0.03 && (airtime - 0.63).abs() < 0.04, "{top} m high, {airtime} s long");
        assert!((w.speed - RUN).abs() < 1e-4 && ((z0 - w.z) - RUN * airtime).abs() < 0.1, "carried on at a run: {w:?}");
        assert_eq!(w.y, 10.0, "landed on the ground");
        let mut p = Gait::default().pose(0.0, 0, 0.1);
        let still = p;
        p.leap(0.0);
        assert_eq!(p, still, "no tuck on the ground");
    }

    #[test]
    fn parked_vehicles_are_solid_to_feet() {
        let ground = flat();
        let scooter: &[(f32, f32)] = &[(0.45, 0.38), (-0.45, 0.38)];
        // A scooter parked facing north at (100, 90): its back circle is at z 90.45.
        let parked = [Some(([100.0, 90.0], 0.0, scooter)), None];
        let at = Footing { walls: None, lake: &[], paving: None, parked: &parked };
        assert!(!at.free([100.0, 90.3]) && at.free([101.0, 90.0]), "not on it, but beside it");
        let mut w = Walker::new(100.0, 100.0, 0.0, &ground, &at);
        for _ in 0..600 {
            w.step(Stroll { forward: 1.0, ..Stroll::default() }, 1.0 / 60.0, &ground, &at);
        }
        assert!((w.z - (90.45 + 0.38 + RADIUS)).abs() < 0.02, "stopped against its back: {w:?}");
        // At a slant it walks on round it.
        let mut w = Walker::new(100.3, 93.0, 0.1, &ground, &at);
        for _ in 0..600 {
            w.step(Stroll { forward: 1.0, ..Stroll::default() }, 1.0 / 60.0, &ground, &at);
        }
        assert!(w.z < 85.0, "past it: {w:?}");
    }

    /// Where each foot is, held level under its ankle (forward of the hips, the sole's height above the ground).
    fn soles_of(p: &Pose, [a, b]: [f32; 2]) -> [(f32, f32); 2] {
        let ankle = ANKLE * (a + b) / HIPS;
        p.legs.map(|[thigh, knee]| (a * thigh.sin() + (b - ankle) * (thigh - knee).sin(), p.hips - a * thigh.cos() - (b - ankle) * (thigh - knee).cos() - ankle))
    }

    fn soles(p: &Pose) -> [(f32, f32); 2] {
        soles_of(p, [THIGH, SHIN])
    }

    /// Where the ball of each foot is, turned as `foot` has it.
    fn balls(p: &Pose, legs: [f32; 2]) -> [(f32, f32); 2] {
        let size = (legs[0] + legs[1]) / HIPS;
        let (a, b, at) = (ANKLE * size, BALL * size, soles_of(p, legs));
        [0, 1].map(|k| {
            let (s, c) = foot(p, k, legs, a)[0].sin_cos();
            (at[k].0 + b * c - a * s, at[k].1 + a - a * c - b * s)
        })
    }

    /// How far a foot on the ground slides at `speed`, checking on the way that none goes under it.
    fn slide(speed: f32, legs: [f32; 2]) -> f32 {
        let (mut g, dt) = (Gait::with_legs(legs[0], legs[1]), 1.0 / 60.0);
        let (mut body, mut planted, mut worst) = (0.0f32, [None::<f32>; 2], 0.0f32);
        for _ in 0..600 {
            let p = g.pose(speed, 0, dt);
            body += speed * dt;
            let feet = balls(&p, legs);
            let contact = Stride::new(speed.abs(), [legs[0], legs[1] - ANKLE * g.hips() / HIPS], g.hips() / HIPS).contact;
            assert!(feet.iter().chain(&soles_of(&p, legs)).all(|f| f.1 > -1e-3), "no foot below the ground at {speed}, {legs:?}: {feet:?}");
            for (k, (f, up)) in feet.into_iter().enumerate() {
                let phase = (g.phase + k as f32 * 0.5) % 1.0;
                assert!(!(0.2..0.75).contains(&((phase - contact) / (1.0 - contact))) || up > 3e-3, "the swinging foot clears the ground at {speed}, {legs:?}: {up} at {phase}");
                if phase < contact {
                    assert!(up < 6e-3, "a planted foot is on the ground at {speed}, {legs:?}: {up} at {phase}");
                    let at = body + f; // where the ball of the foot is along the way
                    worst = worst.max((at - *planted[k].get_or_insert(at)).abs());
                } else {
                    planted[k] = None;
                }
            }
        }
        worst
    }

    #[test]
    fn feet_stay_planted_on_the_ground_while_walking_and_running() {
        for speed in [0.6, STROLL, WALK, 2.6, 3.0, 4.0, RUN, -BACK] {
            for legs in [[THIGH, SHIN], [0.34, 0.37], [0.47, 0.5], [0.387, 0.514]] {
                let worst = slide(speed, legs);
                assert!(worst < 0.01, "a foot on the ground doesn't slide at {speed} m/s, legs {legs:?}: {worst} m");
            }
        }
        let still = Gait::default().pose(0.0, 0, 0.1);
        assert!((still.hips - HIPS).abs() < 0.01 && soles(&still).iter().all(|f| (-0.001..0.08).contains(&f.0) && f.1.abs() < 0.01), "at ease, one foot a little ahead: {still:?}");
        for legs in [[0.34, 0.37], [0.47, 0.5]] {
            assert!((Gait::with_legs(legs[0], legs[1]).pose(0.0, 0, 0.1).hips - legs[0] - legs[1]).abs() < 0.01, "standing straight");
        }
    }

    /// The left leg through one stride at `speed`, 200 poses from its foot coming down.
    fn stride(speed: f32) -> Vec<Pose> {
        let mut g = Gait::default();
        g.pose(speed, 0, 0.0);
        let dt = Stride::new(speed, [THIGH, SHIN - ANKLE], 1.0).long / speed / 200.0;
        (0..200).map(|k| if k == 0 { g.pose(speed, 0, 0.0) } else { g.pose(speed, 0, dt) }).collect()
    }

    #[test]
    fn walking_and_running_bend_the_joints_as_people_do() {
        // Speed; degrees: the knee as the foot comes down, its most on the ground and in the air, the thigh's
        // furthest forward; how long the foot is down; steps a second; how far the hips go up and down.
        for (speed, land, load, fold, drive, down, steps, bob) in [
            (WALK, 5.0..20.0, 15.0..35.0, 55.0..65.0, 24.0..34.0, 0.5..0.62, 2.2..2.8, 0.03..0.05),
            (4.0, 10.0..30.0, 40.0..58.0, 88.0..110.0, 42.0..55.0, 0.27..0.38, 2.6..3.1, 0.03..0.06),
            (RUN, 10.0..30.0, 40.0..58.0, 90.0..112.0, 45.0..56.0, 0.2..0.32, 2.8..3.15, 0.035..0.07),
        ] {
            let all = stride(speed);
            let s = Stride::new(speed, [THIGH, SHIN - ANKLE], 1.0);
            let n = (s.contact * 200.0) as usize;
            let most = |poses: &[Pose], j: usize| poses.iter().map(|p| p.legs[0][j].to_degrees()).fold(f32::MIN, f32::max);
            let (hi, lo) = all.iter().fold((f32::MIN, f32::MAX), |(hi, lo), p| (hi.max(p.hips), lo.min(p.hips)));
            assert!(land.contains(&all[0].legs[0][1].to_degrees()), "{speed}: lands with the knee at {}", all[0].legs[0][1].to_degrees());
            assert!(load.contains(&most(&all[..n / 2], 1)), "{speed}: the knee gives {}", most(&all[..n / 2], 1));
            assert!(fold.contains(&most(&all, 1)), "{speed}: the knee folds {}", most(&all, 1));
            assert!(drive.contains(&most(&all, 0)), "{speed}: the thigh drives {}", most(&all, 0));
            assert!(down.contains(&s.contact) && steps.contains(&(2.0 * speed / s.long)), "{speed}: down {} of it, {} steps a second", s.contact, 2.0 * speed / s.long);
            assert!(bob.contains(&(hi - lo)), "{speed}: the hips bob {}", hi - lo);
            assert!((0.2..0.3).contains(&soles(&all[0])[0].0), "{speed}: lands {} ahead of the hips", soles(&all[0])[0].0);
            assert!(all.iter().all(|p| p.legs[0][1] > 0.05), "{speed}: no knee locks or bends backward");
            // Running, both feet are off the ground for part of each step, the hips higher then than as they pass over the foot.
            let flying = all.iter().filter(|p| balls(p, [THIGH, SHIN]).iter().all(|f| f.1 > 0.005)).count();
            assert!(if speed > 3.0 { flying > 40 } else { flying == 0 }, "{speed}: in flight {flying} of 200");
            let (over, between) = (all[n / 2].hips, all[n / 2 + 50].hips);
            assert!(if speed > 3.0 { over < between } else { over > between }, "{speed}: hips {over} over the foot, {between} between");
        }
    }

    #[test]
    fn setting_off_running_and_stopping_never_snaps() {
        for hz in [30.0, 60.0] {
            let (mut g, dt) = (Gait::default(), 1.0 / hz);
            let (mut last, mut speed) = (g.pose(0.0, 0, dt), 0.0f32);
            for k in 0..(8.0 * hz) as usize {
                let t = k as f32 * dt;
                // Stands, runs up as a walker does, walks, runs again and stops.
                let want = if t < 0.5 || t > 6.0 { 0.0 } else if (2.5..4.0).contains(&t) { WALK } else { RUN };
                speed += (want - speed).clamp(-ACCEL * dt, ACCEL * dt);
                let p = g.pose(speed, 0, dt);
                for (a, b) in p.legs.iter().flatten().zip(last.legs.iter().flatten()) {
                    assert!((a - b).abs() < 0.65 * 60.0 / hz, "a leg jumps {} at {t} s, {speed} m/s", a - b);
                }
                for (a, b) in p.arms.iter().flatten().zip(last.arms.iter().flatten()) {
                    assert!((a - b).abs() < 0.3 * 60.0 / hz, "an arm jumps {} at {t} s, {speed} m/s", a - b);
                }
                assert!((p.hips - last.hips).abs() < 0.02 * 60.0 / hz, "the hips jump {} at {t} s", p.hips - last.hips);
                assert!(soles(&p).iter().all(|f| f.1 > -1e-3), "no foot below the ground at {t} s");
                last = p;
            }
            assert!(soles(&last).iter().all(|f| (-0.01..0.08).contains(&f.0) && f.1.abs() < 1e-3), "standing again, feet down: {:?}", soles(&last));
        }
    }

    #[test]
    fn facing_turns_the_short_way_and_plants_to_turn_back() {
        let ground = flat();
        let at = Footing { walls: None, lake: &[], paving: None, parked: &[] };
        let dt = 1.0 / 60.0;
        let run = |face: f32| Stroll { forward: 1.0, run: true, face: Some(face), ..Stroll::default() };
        // From 3 to -3 is 0.28 left, across ±π.
        let mut w = Walker::new(100.0, 100.0, 3.0, &ground, &at);
        w.step(run(-3.0), dt, &ground, &at);
        assert!(w.heading > 3.0 && w.heading < 3.1, "left, through π: {}", w.heading);
        for _ in 0..60 {
            w.step(run(-3.0), dt, &ground, &at);
        }
        assert!(angle_to(w.heading, -3.0).abs() < 1e-3 && (w.speed - RUN).abs() < 1e-3, "there, at a run: {w:?}");
        // Straight back.
        let (mut slowest, mut before) = (RUN, w.heading);
        for _ in 0..90 {
            w.step(run(0.1), dt, &ground, &at);
            assert!((w.heading - before).abs() <= FACE_RATE * dt + 1e-4, "no faster than people turn");
            (slowest, before) = (slowest.min(w.speed), w.heading);
        }
        assert!(slowest < 0.7 * RUN, "slows to turn back: {slowest}");
        assert!(angle_to(w.heading, 0.1).abs() < 1e-3 && (w.speed - RUN).abs() < 1e-3, "and away again: {w:?}");
        // From standing it turns before it goes.
        let mut w = Walker::new(100.0, 100.0, 0.0, &ground, &at);
        w.step(run(PI - 0.01), dt, &ground, &at);
        assert_eq!(w.speed, 0.0, "not a step backwards");
    }

    #[test]
    fn a_bent_limb_keeps_its_lengths_and_bends_toward_its_pole() {
        let (root, target) = ([0.0, 1.0, 0.0], [0.0, 0.4, -0.3]);
        let knee = bend(root, target, 0.44, 0.46, [0.0, 1.0, -1.0]);
        let d = |a: [f32; 3], b: [f32; 3]| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
        assert!((d(root, knee) - 0.44).abs() < 1e-4 && (d(knee, target) - 0.46).abs() < 1e-4, "{knee:?}");
        assert!(knee[2] < -0.3, "the knee forward, toward the pole: {knee:?}");
        let straight = bend(root, [0.0, -2.0, 0.0], 0.44, 0.46, [0.0, 0.0, -1.0]);
        assert!(straight[0].abs() < 1e-3 && (straight[1] - 0.56).abs() < 1e-3, "out of reach: straight at it {straight:?}");
    }

    fn settled(emote: u8) -> Pose {
        let mut g = Gait::default();
        let mut p = g.pose(0.0, emote, 0.0);
        for _ in 0..90 {
            p = g.pose(0.0, emote, 1.0 / 60.0);
        }
        p
    }

    #[test]
    fn emotes_read_clearly() {
        let [l, r] = hands(&settled(WAVE));
        assert!(r[1] > 1.7 && l[1] < 1.0, "the right hand up past the head, the left down: {l:?} {r:?}");
        let [l, r] = hands(&settled(NAMASTE));
        let gap = ((l[0] - r[0]).powi(2) + (l[1] - r[1]).powi(2) + (l[2] - r[2]).powi(2)).sqrt();
        assert!(gap < 0.08 && (1.1..1.4).contains(&r[1]) && r[2] < -0.12, "palms together before the chest: {l:?} {r:?}");
        let [l, r] = hands(&settled(CHEER));
        assert!(l[1] > 1.8 && r[1] > 1.8 && r[0] - l[0] > 0.6, "both hands high and apart: {l:?} {r:?}");
        let [l, r] = hands(&settled(DANCE));
        assert!(l[1] > 1.3 && r[1] > 1.3, "hands up dancing: {l:?} {r:?}");
        let [l, r] = hands(&settled(TALK));
        assert!((0.95..1.35).contains(&r[1]) && r[2] < -0.2 && l[1] < 1.0, "one hand before the belly, talking: {l:?} {r:?}");
        // Shoulder to elbow to hand: the upper arm and forearm keep their lengths whatever the pose.
        for p in [settled(WAVE), settled(NAMASTE), Gait::default().pose(RUN, 0, 0.2)] {
            for [s, e, h] in arms(&p) {
                let d = |a: [f32; 3], b: [f32; 3]| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
                assert!((d(s, e) - 0.29017).abs() < 1e-3 && (d(e, h) - 0.29707).abs() < 1e-3, "{:?}", arms(&p));
            }
        }
        // Switching blends out of one and into the next; 0 lets the arms down again.
        let mut g = Gait::default();
        for _ in 0..60 {
            g.pose(0.0, CHEER, 1.0 / 60.0);
        }
        for _ in 0..90 {
            g.pose(0.0, 0, 1.0 / 60.0);
        }
        let [l, r] = hands(&g.pose(0.0, 0, 1.0 / 60.0));
        assert!(l[1] < 1.0 && r[1] < 1.0, "arms down: {l:?} {r:?}");
        let soles = soles(&settled(DANCE));
        assert!(soles.iter().all(|f| (-0.01..0.08).contains(&f.0) && f.1.abs() < 1e-3), "dancing on the spot, feet down: {soles:?}");
    }
}
