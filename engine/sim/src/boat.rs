//! A doonga, Phewa's long wooden rowing boat, with one paddler: each stroke pushes it on in a surge, the water's
//! drag slows it into a long glide, and strokes on one side turn it. It stays on the water: the shoreline and
//! anything round in the way (Tal Barahi's island, moored boats, other boats) push it back, and it slides along
//! them. Also the rules for taking a boat at a stand and getting off near the shore, and a boatman's autopilot.

use std::f32::consts::{PI, TAU};
use std::sync::OnceLock;

use crate::collide;
use crate::people::{self, Pose};
use crate::scooter::Controls;
use crate::shape::{self, P};
use crate::surface::Bank;
use crate::terrain::Heightfield;

/// Bow to stern, metres.
pub const LENGTH: f32 = 6.2;
/// The hull as circles for the shore and other boats: offset along the heading and radius, metres.
pub const HULL: [(f32, f32); 5] = [(2.7, 0.4), (1.4, 0.59), (0.0, 0.62), (-1.4, 0.59), (-2.7, 0.4)];
/// The fastest one paddler gets it, m/s (about 9 km/h); the drag balances the strokes just under it.
pub const TOP_SPEED: f32 = 2.6;
pub const BACK_SPEED: f32 = 1.3;
/// Seconds per stroke, and the part of it (0..1) the blade spends in the water, pulling.
pub const STROKE: f32 = 1.25;
pub const POWER: f32 = 0.55;
const PULL: f32 = 1.6; // m/s² at the height of a forward stroke
const BACK_PULL: f32 = 0.55; // back-paddling pulls weaker
const SWEEP: f32 = 0.3; // a turning stroke alone still pushes a little forward
const DRAG: f32 = 0.04; // per second, plus QUADRATIC × v², plus STILL so it comes to rest
const QUADRATIC: f32 = 0.08;
const STILL: f32 = 0.01;
const TURN_DRAG: f32 = 0.5; // a turning hull scrubs speed, per rad/s
const YAW: f32 = 0.5; // rad/s² from turning strokes
const YAW_DAMPING: f32 = 1.6; // per second: the top turn rate is YAW / YAW_DAMPING, a full circle in about 20 s
/// A stand's boats are taken within this of it, metres.
pub const BOARD_REACH: f32 = 15.0;
/// A boat lands within this of the shore or a jetty, metres.
pub const LAND_REACH: f32 = 10.0;
/// The floor boards above the waterline, where seated people's feet rest (high enough that the lake's flat surface
/// never shows over them as the boat rocks), and the hips' height above them on a thwart, metres.
pub const FLOOR: f32 = 0.09;
pub const SEATED: f32 = 0.36;
/// The paddle, grip to blade tip, metres.
pub const PADDLE: f32 = 1.78;

#[derive(Clone, Debug, PartialEq)]
pub struct Boat {
    pub x: f32,
    pub z: f32,
    /// Radians; 0 faces north (-z), positive turns left.
    pub heading: f32,
    /// Metres per second along the heading; negative going backwards.
    pub speed: f32,
    /// Radians per second, positive turning left.
    pub turn: f32,
    /// Where the paddle is in its stroke, 0..1: pulling until `POWER`, then swinging forward through the air.
    pub stroke: f32,
    /// The paddle's side: 1 right, -1 left. A stroke on the right turns the boat left.
    pub side: f32,
    /// Whether this stroke pulls backwards.
    pub back: bool,
    /// How it still drifts from a knock, over the water, m/s.
    pub shove: P,
}

impl Boat {
    pub fn new(x: f32, z: f32, heading: f32) -> Self {
        Self { x, z, heading, speed: 0.0, turn: 0.0, stroke: 0.0, side: 1.0, back: false, shove: [0.0; 2] }
    }

    /// The direction of travel, as (x, z).
    pub fn forward(&self) -> P {
        [-self.heading.sin(), -self.heading.cos()]
    }

    /// How hard the blade pulls right now, 0..1: a smooth pulse through each stroke's pull.
    pub fn pulse(&self) -> f32 {
        if self.stroke < POWER { (PI * self.stroke / POWER).sin() } else { 0.0 }
    }

    /// Advances one fixed tick of `dt` seconds: W paddles on, S back-paddles, A and D turn (positive steer left).
    /// Pure: the same inputs always give the same result.
    pub fn step(&mut self, c: Controls, dt: f32) {
        let ahead = c.throttle.clamp(0.0, 1.0) - c.brake.clamp(0.0, 1.0);
        let steer = c.steer.clamp(-1.0, 1.0);
        let paddling = ahead != 0.0 || steer != 0.0;
        // The stroke runs while paddling and finishes its swing once the keys are let go. Each new stroke picks
        // its side (away from the turn) and direction.
        if (paddling && self.stroke == 0.0) || self.stroke > 0.0 {
            if self.stroke == 0.0 || self.stroke + dt / STROKE >= 1.0 {
                if steer != 0.0 {
                    self.side = steer.signum();
                }
                self.back = ahead < 0.0;
            }
            self.stroke += dt / STROKE;
            if self.stroke >= 1.0 {
                self.stroke = if paddling { self.stroke - 1.0 } else { 0.0 };
            }
        }
        let pulse = if paddling { self.pulse() } else { 0.0 };
        let thrust = if ahead < 0.0 { BACK_PULL * ahead } else { PULL * ahead.max(SWEEP * steer.abs()) };

        let v = self.speed;
        let drag = (DRAG * v.abs() + QUADRATIC * v * v + STILL + TURN_DRAG * self.turn.abs() * v.abs()) * dt;
        let coasted = if v.abs() <= drag { 0.0 } else { v - drag * v.signum() };
        self.speed = (coasted + thrust * pulse * dt).clamp(-BACK_SPEED, TOP_SPEED);
        // Turning comes with the strokes too, but never stops dead between them.
        self.turn += (YAW * steer * (0.3 + 2.0 * pulse) - YAW_DAMPING * self.turn) * dt;
        self.heading = (self.heading + self.turn * dt).rem_euclid(TAU);
        let f = self.forward();
        self.x += (f[0] * self.speed + self.shove[0]) * dt;
        self.z += (f[1] * self.speed + self.shove[1]) * dt;
        self.shove = self.shove.map(|v| if v.abs() < 0.01 { 0.0 } else { v * (1.0 - 0.9 * dt) });
    }

    /// A boatman's controls toward `target`: turn to face it, paddle at `effort` (0..1) once roughly facing it,
    /// and glide (or back-paddle) the last stretch so it arrives slowly. With the target behind, it backs off as
    /// it turns: turning strokes alone press on ahead, and would hold a boat berthed bow in against the bank.
    pub fn toward(&self, target: P, effort: f32) -> Controls {
        let (dx, dz) = (target[0] - self.x, target[1] - self.z);
        let dist = (dx * dx + dz * dz).sqrt();
        let off = (f32::atan2(-dx, -dz) - self.heading + PI).rem_euclid(TAU) - PI;
        let glide = self.speed.max(0.0) * 7.0; // about how far it coasts from this speed
        let steer = if off.abs() < 0.03 { 0.0 } else { (off * 2.0).clamp(-1.0, 1.0) };
        let throttle = if off.abs() < 0.8 && dist > glide { effort } else { 0.0 };
        let brake = if off.abs() > PI / 2.0 { 1.0 } else if dist < glide * 0.5 && self.speed > 0.6 { 0.5 } else { 0.0 };
        Controls { throttle, brake, steer }
    }

    /// A boatman's controls `c` with way given to the boats in `others` (hulls as circles): it steers round the
    /// nearest one ahead in its path, keeping it on the left (so two meeting bow to bow both turn right and
    /// pass), and stops paddling, then holds water, when one is close.
    pub fn give_way(&self, c: Controls, others: &[(P, f32)]) -> Controls {
        let f = self.forward();
        let left = [f[1], -f[0]];
        let look = 8.0 + self.speed.max(0.0) * 6.0;
        let mut nearest: Option<(f32, f32)> = None;
        for &(o, r) in others {
            let rel = [o[0] - self.x, o[1] - self.z];
            let (ahead, side) = (rel[0] * f[0] + rel[1] * f[1], rel[0] * left[0] + rel[1] * left[1]);
            if ahead > 0.0 && ahead < look && side.abs() < r + HULL[2].1 + 1.2 && nearest.is_none_or(|(a, _)| ahead < a) {
                nearest = Some((ahead, side));
            }
        }
        let Some((ahead, side)) = nearest else { return c };
        let close = ahead < LENGTH / 2.0 + 2.5;
        Controls {
            throttle: if close { 0.0 } else { c.throttle },
            brake: if close && self.speed > 0.3 { 0.5 } else { 0.0 },
            steer: if side < -0.3 { 1.0 } else { -1.0 },
        }
    }
}

/// Its hull as circles where it lies.
pub fn hull(x: f32, z: f32, heading: f32) -> impl Iterator<Item = (P, f32)> {
    HULL.into_iter().map(move |(along, r)| ([x - heading.sin() * along, z - heading.cos() * along], r))
}

/// Two boats running into each other: apart again, each shoved off and swung round by where it was hit. How fast they
/// met, m/s; none if they don't touch.
pub fn ram(a: &mut Boat, b: &mut Boat) -> Option<f32> {
    if (a.x - b.x).hypot(a.z - b.z) > LENGTH + 0.5 {
        return None;
    }
    let mut worst: Option<(f32, P, P)> = None;
    for (p, r) in hull(a.x, a.z, a.heading) {
        for (q, s) in hull(b.x, b.z, b.heading) {
            let d = [q[0] - p[0], q[1] - p[1]];
            let l = d[0].hypot(d[1]).max(1e-4);
            if r + s > l && worst.is_none_or(|(w, ..)| r + s - l > w) {
                worst = Some((r + s - l, [d[0] / l, d[1] / l], [p[0] + d[0] / l * r, p[1] + d[1] / l * r]));
            }
        }
    }
    let (deep, n, at) = worst?;
    (a.x, a.z, b.x, b.z) = (a.x - n[0] * deep / 2.0, a.z - n[1] * deep / 2.0, b.x + n[0] * deep / 2.0, b.z + n[1] * deep / 2.0);
    let over = |b: &Boat| { let f = b.forward(); [f[0] * b.speed + b.shove[0], f[1] * b.speed + b.shove[1]] };
    let (va, vb) = (over(a), over(b));
    let closing = (va[0] - vb[0]) * n[0] + (va[1] - vb[1]) * n[1];
    if closing <= 0.0 {
        return Some(0.0);
    }
    let push = 0.6 * closing; // alike in weight, and a little bounce
    for (boat, v, way) in [(a, va, -push), (b, vb, push)] {
        let v = [v[0] + n[0] * way, v[1] + n[1] * way];
        let f = boat.forward();
        let along = (v[0] * f[0] + v[1] * f[1]).clamp(-BACK_SPEED, TOP_SPEED);
        (boat.speed, boat.shove) = (along, [v[0] - f[0] * along, v[1] - f[1] * along]);
        let arm = [at[0] - boat.x, at[1] - boat.z];
        boat.turn = (boat.turn + 0.25 * way * (arm[1] * n[0] - arm[0] * n[1])).clamp(-0.9, 0.9);
    }
    Some(closing)
}

/// How a boat rocks at time `t`: small waves under it, a roll toward each stroke, and a lean out of a turn. How far
/// it rises (metres), its pitch and its roll (radians).
pub fn sway(t: f32, phase: f32, b: Option<&Boat>) -> (f32, f32, f32) {
    let bob = 0.018 * (1.7 * t + phase).sin() + 0.01 * (2.9 * t + 2.0 * phase).sin();
    let pitch = 0.01 * (1.3 * t + 0.7 * phase).sin();
    let mut roll = 0.014 * (1.1 * t + 1.3 * phase).sin();
    if let Some(b) = b {
        roll += 0.035 * b.side * b.pulse() - 0.08 * b.turn * b.speed;
    }
    (bob, pitch, roll.clamp(-0.12, 0.12))
}

/// How the paddler sits and holds the paddle at this point of `b`'s stroke: the pose (on a thwart, feet on the
/// floor, the torso swinging with the stroke), and the paddle's grip and blade tip in the figure's own metres
/// (x right, y up from its feet, z back), through both hands. The blade reaches forward on the boat's `side`,
/// pulls back through the water, then swings forward in the air; a back stroke runs the other way.
pub fn paddler(b: &Boat) -> (Pose, [f32; 3], [f32; 3]) {
    let s = b.stroke;
    // How far through the sweep the blade is (0 reaching forward, 1 back at the hip) and how high it is lifted.
    let (mut at, lift) = if s < POWER { (s / POWER, 0.0) } else { let u = (s - POWER) / (1.0 - POWER); (1.0 - u, (PI * u).sin().sqrt()) };
    if b.back {
        at = 1.0 - at;
    }
    let ease = at * at * (3.0 - 2.0 * at);
    let mix = |a: f32, c: f32| a + (c - a) * ease;
    let bottom = [mix(0.7, -0.25) + 0.7 * lift, 0.46 + 0.15 * lift, 0.0, mix(0.1, 0.55) + 0.3 * lift, 0.0];
    let top = [mix(1.36, 0.95) - 0.2 * lift, 0.22, 0.52, mix(1.05, 1.5), 0.0]; // before the chest, never the face
    let side = b.side.signum();
    let mut pose = Pose { hips: SEATED, bow: mix(0.28, 0.02), lean: side * (0.06 - 0.1 * lift), turn: side * mix(0.32, -0.12), legs: [[1.8, 1.75]; 2], arms: [top, top], ..Pose::default() };
    pose.arms[(side > 0.0) as usize] = bottom;
    let hands = people::hands(&pose);
    let (low, high) = (hands[(side > 0.0) as usize], hands[(side < 0.0) as usize]);
    let d = [low[0] - high[0], low[1] - high[1], low[2] - high[2]];
    let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-3);
    let d = [d[0] / l, d[1] / l, d[2] / l];
    let grip = [high[0] - d[0] * 0.08, high[1] - d[1] * 0.08, high[2] - d[2] * 0.08];
    (pose, grip, [grip[0] + d[0] * PADDLE, grip[1] + d[1] * PADDLE, grip[2] + d[2] * PADDLE])
}

/// Phewa as the boats know it: the shoreline, and round things to keep off (Tal Barahi's island, moored boats).
pub struct Water {
    shore: Vec<P>,
    /// Whether the shoreline runs counter-clockwise in (x, z): then the water is to the left of each edge.
    ccw: bool,
    /// Centre and radius, metres.
    pub rocks: Vec<(P, f32)>,
    bed: Option<Bed>,
    /// Over the lake in cells of `CELL`: how far every point of the cell is at least from the shore, 0 where some of it
    /// may be ashore. Measured when a boat first comes there.
    room: Vec<OnceLock<f32>>,
    /// The cells' first corner, and how many across.
    corner: P,
    across: usize,
}

/// The ground under the water (see `Water::over`).
struct Bed {
    /// Before and after the samples inside the shoreline were sunk.
    land: Heightfield,
    sunk: Heightfield,
    /// The bank as it is drawn.
    bank: Bank,
    /// How high it may come under a boat.
    top: f32,
}

/// Metres.
const CELL: f32 = 16.0;

impl Water {
    pub fn new(shore: Vec<P>, rocks: Vec<(P, f32)>) -> Self {
        let ccw = shape::area(&shore) > 0.0;
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        for p in &shore {
            (lo, hi) = ([lo[0].min(p[0]), lo[1].min(p[1])], [hi[0].max(p[0]), hi[1].max(p[1])]);
        }
        let cells = |k: usize| ((hi[k] - lo[k]).max(0.0) / CELL) as usize + 1;
        let (across, down) = (cells(0), cells(1));
        Self { shore, ccw, rocks, bed: None, room: (0..across * down).map(|_| OnceLock::new()).collect(), corner: lo, across }
    }

    /// Whether a circle at `p` of radius `r` is on the lake and certainly clear of its shore: false where only a look
    /// along the whole shoreline can tell.
    fn roomy(&self, p: P, r: f32) -> bool {
        let (x, z) = ((p[0] - self.corner[0]) / CELL, (p[1] - self.corner[1]) / CELL);
        if x < 0.0 || z < 0.0 || x as usize >= self.across {
            return false;
        }
        let Some(room) = self.room.get(z as usize * self.across + x as usize) else { return false };
        let room = room.get_or_init(|| {
            let middle = [self.corner[0] + (x.floor() + 0.5) * CELL, self.corner[1] + (z.floor() + 0.5) * CELL];
            if self.inside(middle) { (self.shore_near(middle).1 - CELL * 0.708).max(0.0) } else { 0.0 }
        });
        *room > r
    }

    /// Keeps boats, too, where the ground as drawn lies below `top`: `land` with the samples in the lake `sunk`
    /// under its surface at `level`, and the bank finer along the shoreline. Where the land stands high, the bank shows well inside it.
    pub fn over(mut self, land: Heightfield, sunk: Heightfield, level: f32, top: f32) -> Self {
        let bank = Bank::new(&land, &self.shore, level);
        self.bed = Some(Bed { land, sunk, bank, top });
        self
    }

    /// A continuous fender along the island's stone wall, steps and jetty. Sample once at load,
    /// closer together than the diameter so even the narrow ends of a boat can't slip through.
    pub fn protect_island(&mut self, ring: &[P], jetty: [P; 2]) {
        let mut fence = |a: P, b: P, radius: f32| {
            let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
            let steps = (dx.hypot(dz) / radius).ceil().max(1.0) as usize;
            for i in 0..steps {
                let t = i as f32 / steps as f32;
                self.rocks.push(([a[0] + dx * t, a[1] + dz * t], radius));
            }
        };
        for i in 0..ring.len() {
            fence(ring[i], ring[(i + 1) % ring.len()], 1.0);
        }
        fence(jetty[0], jetty[1], 1.85);
        self.rocks.push((jetty[0], 3.5)); // broad stone steps
        self.rocks.push((jetty[1], 1.7));
    }

    /// Whether `p` is on the lake, the water showing there.
    pub fn wet(&self, p: P) -> bool {
        self.inside(p) && self.deep(p)
    }

    fn inside(&self, p: P) -> bool {
        self.shore.len() >= 3 && shape::contains(&self.shore, p)
    }

    /// Whether the ground as drawn lies under a boat at `p` (always, without one).
    fn deep(&self, p: P) -> bool {
        self.bed.as_ref().is_none_or(|b| {
            let y = b.bank.at(&b.land, p).map_or_else(|| b.sunk.drawn_at(p[0], p[1]), |(y, _)| y);
            y < b.top
        })
    }

    /// Up the drawn ground's slope at `p` (toward the bank), if it has one.
    fn uphill(&self, p: P) -> Option<P> {
        let g = &self.bed.as_ref()?.sunk;
        let (sx, sz) = g.slope_at(p[0], p[1]);
        let l = sx.hypot(sz);
        (l > 1e-4).then(|| [sx / l, sz / l])
    }

    /// Where the water shows going out from `q` along `n`, the ground drawn under it.
    pub fn edge(&self, q: P, n: P) -> P {
        let mut s = 0.0;
        while s < 120.0 && !self.deep([q[0] + n[0] * s, q[1] + n[1] * s]) {
            s += 0.5;
        }
        [q[0] + n[0] * s, q[1] + n[1] * s]
    }

    /// The nearest point of the shoreline to `p`, how far it is, and the direction from there out onto the water.
    pub fn shore_near(&self, p: P) -> (P, f32, P) {
        let mut best = (p, f32::MAX, [0.0, 0.0]);
        let n = self.shore.len();
        for i in 0..n {
            let (a, b) = (self.shore[i], self.shore[(i + 1) % n]);
            let ab = [b[0] - a[0], b[1] - a[1]];
            let len2 = (ab[0] * ab[0] + ab[1] * ab[1]).max(1e-9);
            let t = (((p[0] - a[0]) * ab[0] + (p[1] - a[1]) * ab[1]) / len2).clamp(0.0, 1.0);
            let q = [a[0] + ab[0] * t, a[1] + ab[1] * t];
            let d = ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt();
            if d < best.1 {
                let l = len2.sqrt();
                let inward = if self.ccw { [-ab[1] / l, ab[0] / l] } else { [ab[1] / l, -ab[0] / l] };
                best = (q, d, inward);
            }
        }
        best
    }

    /// How far a circle at `p` of radius `r` must move to be on open water: inside the shoreline by `r`, and
    /// clear of the rocks and of `others` (boats on the move). Zero when it already is.
    pub fn push(&self, p: P, r: f32, others: &[(P, f32)]) -> P {
        let mut d = [0.0, 0.0];
        // Twice: off one shore, a circle in a cove can still touch the other.
        for _ in 0..2 {
            let c = [p[0] + d[0], p[1] + d[1]];
            if self.shore.len() < 3 || self.roomy(c, r) {
                break;
            }
            let (q, dist, inward) = self.shore_near(c);
            let wet = self.inside(c);
            if wet && dist >= r {
                break;
            }
            // Out along the shore's normal when right on it; otherwise straight away from (or back across) it.
            let n = if dist < 1e-4 { inward } else if wet { [(c[0] - q[0]) / dist, (c[1] - q[1]) / dist] } else { [(q[0] - c[0]) / dist, (q[1] - c[1]) / dist] };
            d = [q[0] + n[0] * r - p[0], q[1] + n[1] * r - p[1]];
        }
        // Down the drawn bank until the circle's uphill side is over the bed.
        let c = [p[0] + d[0], p[1] + d[1]];
        if let Some(up) = self.uphill(c) {
            let mut s = 0.0;
            while s < 120.0 && !self.deep([c[0] + up[0] * (r - s), c[1] + up[1] * (r - s)]) {
                s += 0.25;
            }
            d = [d[0] - up[0] * s, d[1] - up[1] * s];
        }
        self.off_rocks(p, r, others, d)
    }

    /// `d`, and how much further a circle at `p` of radius `r` moved by it must go to be clear of the rocks and `others`.
    pub fn off_rocks(&self, p: P, r: f32, others: &[(P, f32)], mut d: P) -> P {
        for &(o, radius) in self.rocks.iter().chain(others) {
            let v = [p[0] + d[0] - o[0], p[1] + d[1] - o[1]];
            let d2 = v[0] * v[0] + v[1] * v[1];
            if d2 < (radius + r).powi(2) && d2 > 1e-12 {
                let l = d2.sqrt();
                d = [d[0] + v[0] / l * (radius + r - l), d[1] + v[1] / l * (radius + r - l)];
            }
        }
        d
    }

    /// Whether a boat can paddle straight from `a` to `b` with about `r` metres to spare on both sides.
    pub fn clear_way(&self, a: P, b: P, r: f32) -> bool {
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let steps = (dx.hypot(dz) / r).ceil().max(1.0);
        (0..=steps as usize).all(|i| self.push([a[0] + dx * i as f32 / steps, a[1] + dz * i as f32 / steps], r, &[]) == [0.0, 0.0])
    }

    /// Keeps `boat` on open water (see `push`), taking away the speed it ran into the shore with and turning it
    /// along a glancing one, so it slides. Returns whether anything pushed it.
    pub fn keep(&self, boat: &mut Boat, others: &[(P, f32)]) -> bool {
        let nudge = |boat: &mut Boat| {
            let mut total = [0.0f32; 2];
            for &(along, r) in &HULL {
                let f = boat.forward();
                let d = self.push([boat.x + f[0] * along, boat.z + f[1] * along], r, others);
                (boat.x, boat.z) = (boat.x + d[0], boat.z + d[1]);
                total = [total[0] + d[0], total[1] + d[1]];
            }
            total
        };
        let total = nudge(boat);
        let hit = collide::slide(&mut boat.heading, &mut boat.speed, total);
        if hit {
            boat.turn *= 0.5;
            // Turned to slide, or pushed off one end by the other: settle once more, where it now lies.
            nudge(boat);
            nudge(boat);
        }
        hit
    }

    /// The water's edge nearest the stand at `stand` (on land) as it shows, and the way out onto the lake there.
    pub fn bank(&self, stand: P) -> (P, P) {
        let (q, _, n) = self.shore_near(stand);
        let q = self.edge(q, n);
        (q, self.uphill(q).map_or(n, |up| [-up[0], -up[1]]))
    }

    /// Where a boat taken at the stand at `stand` (on land) starts: off its `bank`, its stern a metre out and its
    /// bow to the open water. Position and heading.
    pub fn launch(&self, stand: P) -> (P, f32) {
        let (q, n) = self.bank(stand);
        let mut boat = Boat::new(q[0] + n[0] * (LENGTH / 2.0 + 1.0), q[1] + n[1] * (LENGTH / 2.0 + 1.0), f32::atan2(-n[0], -n[1]));
        for _ in 0..8 {
            self.keep(&mut boat, &[]); // a curving shore
        }
        ([boat.x, boat.z], boat.heading)
    }

    /// Whether a boat at `p` is close enough to get off: within `LAND_REACH` of the shore (or the drawn bank) or
    /// of a jetty.
    pub fn can_land(&self, p: P, jetties: &[P]) -> bool {
        let near = |q: &P| (p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) <= LAND_REACH * LAND_REACH;
        let bank = self.uphill(p).is_some_and(|up| !self.deep([p[0] + up[0] * LAND_REACH, p[1] + up[1] * LAND_REACH]));
        self.shore_near(p).1 <= LAND_REACH || bank || jetties.iter().any(near)
    }
}

/// The nearest of `stands` to `p`, if any.
pub fn nearest(stands: &[P], p: P) -> Option<usize> {
    let d2 = |s: &P| (s[0] - p[0]).powi(2) + (s[1] - p[1]).powi(2);
    (0..stands.len()).min_by(|&a, &b| d2(&stands[a]).total_cmp(&d2(&stands[b])))
}

/// The stand whose boats someone at `p` can take: the nearest, if within `BOARD_REACH`.
pub fn stand_near(stands: &[P], p: P) -> Option<usize> {
    nearest(stands, p).filter(|&i| (stands[i][0] - p[0]).powi(2) + (stands[i][1] - p[1]).powi(2) <= BOARD_REACH * BOARD_REACH)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::seed::hash;

    const DT: f32 = 1.0 / crate::TICK_HZ as f32;
    const W: Controls = Controls { throttle: 1.0, brake: 0.0, steer: 0.0 };
    const S: Controls = Controls { throttle: 0.0, brake: 1.0, steer: 0.0 };
    const A: Controls = Controls { throttle: 0.0, brake: 0.0, steer: 1.0 };
    const NONE: Controls = Controls { throttle: 0.0, brake: 0.0, steer: 0.0 };

    /// A 1 km square lake, counter-clockwise.
    fn open() -> Water {
        Water::new(vec![[0.0, 0.0], [1000.0, 0.0], [1000.0, 1000.0], [0.0, 1000.0]], Vec::new())
    }

    fn paddle(b: &mut Boat, c: Controls, seconds: f32, w: &Water) -> (f32, f32) {
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for _ in 0..(seconds / DT) as usize {
            b.step(c, DT);
            w.keep(b, &[]);
            (lo, hi) = (lo.min(b.speed), hi.max(b.speed));
        }
        (lo, hi)
    }

    fn hull_circles(b: &Boat) -> [(P, f32); 5] {
        let f = b.forward();
        HULL.map(|(along, r)| ([b.x + f[0] * along, b.z + f[1] * along], r))
    }

    /// Two boatmen paddling bow to bow down the same line, each for a point past the other's start: how close the
    /// hulls came (edge to edge) and where the boats ended up.
    fn meet(polite: bool) -> (f32, Boat, Boat) {
        let w = open();
        let (mut a, mut b) = (Boat::new(500.0, 600.0, 0.0), Boat::new(500.3, 400.0, PI));
        let (ta, tb) = ([500.0, 380.0], [500.0, 620.0]);
        let mut closest = f32::MAX;
        for _ in 0..(240.0 / DT) as usize {
            let (ha, hb) = (hull_circles(&a), hull_circles(&b));
            let (ca, cb) = (a.toward(ta, 0.7), b.toward(tb, 0.7));
            let (ca, cb) = if polite { (a.give_way(ca, &hb), b.give_way(cb, &ha)) } else { (ca, cb) };
            a.step(ca, DT);
            b.step(cb, DT);
            for (p, r) in hull_circles(&a) {
                for (q, s) in hull_circles(&b) {
                    closest = closest.min((p[0] - q[0]).hypot(p[1] - q[1]) - r - s);
                }
            }
            w.keep(&mut a, &hull_circles(&b));
            w.keep(&mut b, &hull_circles(&a));
        }
        (closest, a, b)
    }

    #[test]
    fn boats_that_meet_are_knocked_apart_and_swung_round() {
        // One paddles north into the other's side, ahead of its middle.
        let (mut a, mut b) = (Boat::new(0.0, 0.0, 0.0), Boat::new(1.5, -3.6, PI / 2.0));
        a.speed = 2.0;
        assert!(ram(&mut a, &mut b).is_some_and(|v| (v - 2.0).abs() < 0.05));
        assert!(a.speed < 1.0 && b.shove[1] < -1.0, "{a:?} {b:?}");
        assert!(b.turn < -0.1, "its bow (west) is pushed north, to the right: {}", b.turn);
        for _ in 0..600 {
            b.step(Controls::default(), 1.0 / 60.0);
        }
        assert_eq!(b.shove, [0.0, 0.0]);
        assert_eq!(ram(&mut a, &mut b), None);
    }

    #[test]
    fn boatmen_meeting_bow_to_bow_give_way_and_pass() {
        assert!(meet(false).0 < 0.0, "without giving way they collide");
        let (closest, a, b) = meet(true);
        assert!(closest > 0.3, "the hulls kept apart: {closest} m");
        assert!(a.z < 400.0 && b.z > 600.0, "both got past: {a:?} {b:?}");
        // Nothing in the way: the boatman's own controls.
        let c = a.toward([0.0, 0.0], 0.7);
        assert_eq!(a.give_way(c, &hull_circles(&b)), c);
    }

    #[test]
    fn a_boatman_bound_for_somewhere_behind_him_backs_out_before_turning() {
        // Bow in at a berth (heading north), the next stop anywhere astern: pressing on ahead would hold it
        // against the bank.
        for side in [-60.0f32, -5.0, 5.0, 60.0] {
            let (w, target) = (open(), [500.0 + side, 600.0]);
            let mut b = Boat::new(500.0, 500.0, 0.0);
            let mut ahead = 0.0f32;
            let there = (0..(240.0 / DT) as usize).any(|_| {
                b.step(b.toward(target, 0.8), DT);
                w.keep(&mut b, &[]);
                ahead = ahead.max(500.0 - b.z);
                (b.x - target[0]).hypot(b.z - target[1]) < 6.0
            });
            assert!(there, "bound {side} m across: {b:?}");
            assert!(ahead < 0.3, "pressed {ahead} m ahead");
        }
    }

    #[test]
    fn strokes_build_a_gentle_surging_speed_and_it_glides_on() {
        let w = open();
        let mut b = Boat::new(500.0, 900.0, 0.0);
        paddle(&mut b, W, 4.0, &w);
        assert!(b.speed > 1.0 && b.speed < 2.2, "a few strokes in: {}", b.speed);
        paddle(&mut b, W, 40.0, &w);
        let (lo, hi) = paddle(&mut b, W, STROKE * 2.0, &w);
        assert!(hi <= TOP_SPEED && lo > 1.9, "about 8 km/h at most: {lo}..{hi}");
        assert!(hi - lo > 0.1, "each stroke surges: {lo}..{hi}");
        assert!((b.x - 500.0).abs() < 1e-2 && b.z < 900.0, "heading 0 paddles north");
        paddle(&mut b, NONE, 3.0, &w);
        assert!(b.speed > 1.0, "glides on: {}", b.speed);
        paddle(&mut b, NONE, 60.0, &w);
        assert_eq!(b.speed, 0.0, "and comes to rest");
        assert_eq!(b.stroke, 0.0, "the paddle finished its stroke");
    }

    #[test]
    fn back_paddling_stops_it_then_backs_slowly() {
        let mut b = Boat::new(500.0, 500.0, 0.0);
        b.speed = 2.0;
        let mut stopped = None;
        for k in 0..(30.0 / DT) as usize {
            b.step(S, DT);
            if stopped.is_none() && b.speed <= 0.0 {
                stopped = Some(k as f32 * DT);
            }
        }
        let t = stopped.expect("it stops");
        assert!(t > 1.5 && t < 8.0, "stops in {t} s");
        assert!(b.speed < -0.8 && b.speed >= -BACK_SPEED, "backs at {}", b.speed);
    }

    #[test]
    fn turning_strokes_turn_it_on_the_spot_and_in_a_wide_arc_under_way() {
        let w = open();
        let mut b = Boat::new(500.0, 500.0, 0.0);
        let mut fastest: f32 = 0.0;
        for _ in 0..(10.0 / DT) as usize {
            b.step(A, DT);
            fastest = fastest.max(b.turn.abs());
        }
        assert!(b.heading > 1.5 && b.heading < 3.5, "A turns left, about a third of a circle in 10 s: {}", b.heading);
        assert!(fastest <= YAW / YAW_DAMPING * 2.4, "never spins: {fastest}");
        assert!(b.speed > 0.0 && b.speed < 1.0, "sweeps creep forward: {}", b.speed);
        let mut d = Boat::new(500.0, 500.0, 3.0);
        paddle(&mut d, Controls { steer: -1.0, ..NONE }, 5.0, &w);
        assert!(d.heading < 2.5, "D turns right: {}", d.heading);

        // Under way, paddling and turning together: a circle several boat lengths across, and slower.
        let mut c = Boat::new(500.0, 500.0, 0.0);
        paddle(&mut c, W, 30.0, &w);
        let straight = c.speed;
        paddle(&mut c, Controls { steer: 1.0, ..W }, 30.0, &w);
        let radius = c.speed / c.turn.abs();
        assert!(radius > 4.0 && radius < 12.0, "turning circle radius {radius} m");
        assert!(c.speed < straight * 0.85, "turning scrubs speed: {} vs {straight}", c.speed);
    }

    #[test]
    fn the_shore_stops_it_head_on_and_it_slides_along_a_glancing_one() {
        let w = open();
        // West, straight at the shore at x = 0.
        let mut b = Boat::new(20.0, 500.0, PI / 2.0);
        paddle(&mut b, W, 30.0, &w);
        assert!((b.x - LENGTH / 2.0).abs() < 0.01, "rests bow to shore: {}", b.x);
        assert!(b.speed.abs() < 0.3, "head-on stops it: {}", b.speed);
        // North-west at 30° to the shore at z = 0: it ends up running along it, east to west.
        let mut g = Boat::new(500.0, 30.0, (60f32).to_radians());
        paddle(&mut g, W, 40.0, &w);
        assert!(g.z > 0.4 && g.z < 4.0 && g.x < 440.0, "slid west along the shore: {:?}", (g.x, g.z));
        assert!(g.speed > 1.0, "keeping speed: {}", g.speed);
    }

    #[test]
    fn it_never_leaves_the_water_whatever_the_paddler_does() {
        // An L-shaped lake, both windings, with an island in its corner; five minutes of seeded random paddling.
        let l = vec![[0.0, 0.0], [120.0, 0.0], [120.0, 40.0], [40.0, 40.0], [40.0, 160.0], [0.0, 160.0]];
        for ring in [l.clone(), l.iter().rev().copied().collect()] {
            let w = Water::new(ring, vec![([20.0, 20.0], 6.0)]);
            let mut b = Boat::new(20.0, 120.0, 0.3);
            for k in 0..(300.0 / DT) as i32 {
                let r = |j: i32| hash(k / 90, j, 7) * 2.0 - 1.0; // a new whim every second and a half
                b.step(Controls { throttle: r(0).max(0.0) * 1.5, brake: (-r(0) - 0.6).max(0.0), steer: r(1).round() }, DT);
                w.keep(&mut b, &[]);
                for (along, rad) in HULL {
                    let f = b.forward();
                    let p = [b.x + f[0] * along, b.z + f[1] * along];
                    assert!(w.wet(p), "on land at tick {k}: {p:?}");
                    assert!(w.shore_near(p).1 >= rad - 0.05, "hull through the shore at tick {k}: {p:?}");
                    assert!(((p[0] - 20.0).powi(2) + (p[1] - 20.0).powi(2)).sqrt() >= 6.0 + rad - 0.05, "through the island at {k}");
                }
            }
        }
    }

    #[test]
    fn other_boats_push_it_aside() {
        let w = open();
        let mut b = Boat::new(500.8, 520.0, 0.0);
        let anchored = [([500.0, 500.0], 0.6)];
        for _ in 0..(20.0 / DT) as usize {
            b.step(W, DT);
            w.keep(&mut b, &anchored);
            for (along, r) in HULL {
                let f = b.forward();
                let d = ((b.x + f[0] * along - 500.0).powi(2) + (b.z + f[1] * along - 500.0).powi(2)).sqrt();
                assert!(d > r + 0.6 - 0.05, "never through it: {d}");
            }
        }
        assert!(b.z < 495.0, "slid past it");
    }

    #[test]
    fn even_the_pointed_ends_stay_off_the_bank() {
        let w = open();
        for heading in [0.0, PI] {
            let mut b = Boat::new(250.0, 2.8, heading);
            w.keep(&mut b, &[]);
            assert!(b.z >= LENGTH / 2.0, "tip on land at {heading}: {}", b.z);
        }
    }

    #[test]
    fn ferry_can_reach_the_jetty_but_not_cross_it_or_the_island() {
        let mut w = open();
        let jetty = [[530.0, 500.0], [539.0, 500.0]];
        w.protect_island(&[[470.0, 480.0], [530.0, 480.0], [530.0, 520.0], [470.0, 520.0]], jetty);
        let mut b = Boat::new(600.0, 500.0, PI / 2.0);
        paddle(&mut b, W, 60.0, &w);
        assert!(b.x >= 539.0 + LENGTH / 2.0);
        assert!(w.can_land([b.x, b.z], &jetty[1..]));
        let mut other = Boat::new(500.0, 550.0, 0.0);
        paddle(&mut other, W, 40.0, &w);
        assert!(other.z >= 520.0 + LENGTH / 2.0);
        assert!(!w.can_land([other.x, other.z], &jetty[1..]));
    }

    #[test]
    fn what_counts_as_roomy_is_clear_of_the_shore() {
        let w = Water::new(vec![[0.0, 0.0], [400.0, 60.0], [330.0, 420.0], [180.0, 200.0], [-40.0, 380.0]], vec![]);
        let mut roomy = 0;
        for i in 0..120 {
            for j in 0..120 {
                let p = [-60.0 + i as f32 * 4.1, -30.0 + j as f32 * 4.1];
                if w.roomy(p, 0.62) {
                    roomy += 1;
                    assert!(w.inside(p) && w.shore_near(p).1 >= 0.62, "{p:?}");
                }
            }
        }
        assert!(roomy > 1000, "{roomy}");
    }

    #[test]
    fn boats_are_taken_at_a_stand_and_left_near_the_shore() {
        let w = open();
        let stands = [[300.0, -8.0], [-6.0, 700.0]]; // on land beyond the north and west shores
        assert_eq!(stand_near(&stands, [305.0, -15.0]), Some(0));
        assert_eq!(stand_near(&stands, [300.0, 10.0]), None, "18 m away is too far");
        assert_eq!(nearest(&stands, [10.0, 600.0]), Some(1));
        let (p, h) = w.launch(stands[0]);
        let mut b = Boat::new(p[0], p[1], h);
        assert!(w.wet(p) && !w.keep(&mut b, &[]), "afloat and clear of the shore: {p:?}");
        assert!(b.forward()[1] > 0.99, "bow out onto the lake: {:?}", b.forward());
        assert!((p[0] - 300.0).abs() < 1e-3 && p[1] < 6.0, "right off the stand: {p:?}");
        assert!(w.can_land([300.0, 8.0], &[]) && !w.can_land([300.0, 30.0], &[]));
        assert!(w.can_land([500.0, 504.0], &[[500.0, 500.0]]), "at a jetty out on the lake");
        let shore = w.shore_near([-3.0, 250.0]);
        assert!(shore.1 == 3.0 && shore.2 == [1.0, 0.0], "from land, the way back onto the water: {shore:?}");
    }

    #[test]
    fn where_the_ground_is_drawn_above_the_water_it_is_the_bank() {
        // Land 20 m above the water on 50 m cells, the shore at x = 100: so high a bank is drawn along the coarse slope,
        // from 20 m at x = 75 to the bed, 4 m down, at 125. It passes 0.3 m down at 75 + 50 * 20.3 / 24, inside the outline.
        let land = Heightfield::new(20, 20, 1000.0, 1000.0, vec![20.0; 400]);
        let sunk = Heightfield::new(20, 20, 1000.0, 1000.0, (0..400).map(|k| if k % 20 < 2 { 20.0 } else { -4.0 }).collect());
        let w = Water::new(vec![[100.0, 0.0], [1000.0, 0.0], [1000.0, 1000.0], [100.0, 1000.0]], Vec::new()).over(land, sunk, 0.0, -0.3);
        let edge = 75.0 + 50.0 * 20.3 / 24.0;
        assert!(!w.wet([edge - 1.0, 500.0]) && w.wet([edge + 1.0, 500.0]));
        assert!((w.edge([0.0, 500.0], [1.0, 0.0])[0] - edge).abs() <= 0.5);
        let (q, n) = w.bank([-6.0, 520.0]);
        assert!((q[0] - edge).abs() <= 0.5 && (q[1] - 520.0).abs() < 1e-3 && n[0] > 0.99, "{q:?} {n:?}");
        let (p, h) = w.launch([-6.0, 500.0]);
        let mut b = Boat::new(p[0], p[1], h);
        assert!(!w.keep(&mut b, &[]) && b.forward()[0] > 0.99, "afloat off the bank, bow out: {p:?}");
        assert!(w.can_land([edge + 6.0, 500.0], &[]) && !w.can_land([edge + 20.0, 500.0], &[]));
        // A minute of paddling at the bank, this way and that: the hull never runs up it.
        let mut b = Boat::new(edge + 20.0, 500.0, PI / 2.0 + 0.4);
        let mut closest = f32::MAX;
        for k in 0..(60.0 / DT) as i32 {
            b.step(Controls { steer: if k / 400 % 2 == 0 { 0.4 } else { -0.4 }, ..W }, DT);
            w.keep(&mut b, &[]);
            for (along, r) in HULL {
                let x = b.x + b.forward()[0] * along;
                assert!(x - r > edge - 0.3, "up the bank at tick {k}: {x}");
                closest = closest.min(x - r);
            }
        }
        assert!(closest < edge + 0.5, "it did reach the bank: {closest}");
    }

    #[test]
    fn on_a_low_bank_the_water_reaches_its_outline() {
        // Land 1 m above the water, on 50 m cells: the shore at x = 100 runs between the samples at 75 and 125.
        let land = Heightfield::new(20, 20, 1000.0, 1000.0, vec![1.0; 400]);
        let sunk = Heightfield::new(20, 20, 1000.0, 1000.0, (0..400).map(|k| if k % 20 < 2 { 1.0 } else { -4.0 }).collect());
        let w = Water::new(vec![[100.0, 10.0], [990.0, 10.0], [990.0, 990.0], [100.0, 990.0]], Vec::new()).over(land, sunk, 0.0, -0.3);
        assert!(w.wet([101.0, 500.0]) && !w.wet([99.0, 500.0]));
        // Drawn from 1 m up on the outline to 16 m down a sixth of a cell further: 0.3 m down within a metre.
        let edge = 100.0 + 50.0 / 6.0 * 1.3 / 17.0;
        assert!((w.bank([95.0, 500.0]).0[0] - edge).abs() <= 0.5);
        assert_eq!(w.push([101.5, 500.0], 0.6, &[]), [0.0, 0.0]);
    }

    #[test]
    fn the_lake_never_shows_over_the_floor_boards() {
        // The lake is drawn as one flat sheet at height 0, inside the hulls too.
        let mut b = Boat::new(0.0, 0.0, 0.0);
        for k in 0..(600.0 / DT) as i32 {
            b.step(Controls { steer: if k / 900 % 2 == 0 { 1.0 } else { -1.0 }, ..W }, DT);
            for boat in [None, Some(&b)] {
                let (bob, pitch, roll) = sway(k as f32 * DT, 1.7, boat);
                for (along, r) in HULL {
                    let low = FLOOR + bob - pitch.abs() * along.abs() - roll.abs() * r * 0.75; // the floor is narrower than the beam
                    assert!(low > 0.0, "flooded {low} m at {along} m along, tick {k}");
                }
            }
        }
    }

    #[test]
    fn a_boatman_only_sets_out_where_the_way_is_clear() {
        let mut w = open();
        w.protect_island(&[[470.0, 480.0], [530.0, 480.0], [530.0, 520.0], [470.0, 520.0]], [[530.0, 500.0], [539.0, 500.0]]);
        assert!(!w.clear_way([300.0, 500.0], [700.0, 500.0], 6.0), "straight through the island");
        assert!(!w.clear_way([300.0, 523.0], [700.0, 523.0], 6.0), "scraping along it");
        assert!(w.clear_way([300.0, 540.0], [700.0, 540.0], 6.0), "well past it");
        assert!(!w.clear_way([300.0, 540.0], [300.0, 1200.0], 6.0), "across the shore");
    }

    #[test]
    fn the_blade_pulls_through_the_water_beside_the_boat_and_swings_back_in_the_air() {
        for side in [1.0, -1.0] {
            let mut b = Boat::new(0.0, 0.0, 0.0);
            b.side = side;
            for k in 0..20 {
                b.stroke = k as f32 / 20.0;
                let (_, grip, tip) = paddler(&b);
                let water = FLOOR + tip[1]; // the figure's feet stand on the floor
                println!("{side} {:.2}: grip {grip:.2?} tip {tip:.2?} water {water:.2}", b.stroke);
                assert!(tip[0] * side > 0.62, "outboard on its side at {}: {tip:?}", b.stroke);
                assert!(grip[1] > tip[1] + 0.3, "grip up, blade down at {}", b.stroke);
                if (0.08..POWER - 0.08).contains(&b.stroke) {
                    assert!(water < -0.2, "in the water while pulling at {}: {water}", b.stroke);
                }
                if (0.68..0.88).contains(&b.stroke) {
                    assert!(water > 0.05, "out of it swinging forward at {}: {water}", b.stroke);
                }
            }
            b.stroke = 0.05;
            let catch = paddler(&b).2[2];
            b.stroke = POWER - 0.05;
            assert!(paddler(&b).2[2] > catch + 0.6, "the blade sweeps back along the hull");
        }
    }

    #[test]
    fn a_boatman_paddles_to_where_he_is_going_and_arrives_slowly() {
        let w = open();
        let mut b = Boat::new(200.0, 800.0, 2.0);
        let target = [600.0, 300.0];
        let mut arrived = None;
        for k in 0..(600.0 / DT) as usize {
            b.step(b.toward(target, 0.8), DT);
            w.keep(&mut b, &[]);
            if ((b.x - target[0]).powi(2) + (b.z - target[1]).powi(2)).sqrt() < 6.0 {
                arrived = Some((k as f32 * DT, b.speed));
                break;
            }
        }
        let (t, v) = arrived.expect("gets there");
        assert!(t < 450.0, "640 m in {t} s");
        assert!(v < 1.2, "arriving gently: {v}");
    }
}
