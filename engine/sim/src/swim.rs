//! Swimming: on the surface upright treading water or stretched out in a crawl, and under it for as long as the dive
//! is held. Where the water is shallow the swimmer stands up and walks (game/src/foot.rs).

use std::f32::consts::{PI, TAU};

use crate::people::Pose;

/// Metres of water that carry somebody walking in, and that they stand up in again.
pub const DEEP: f32 = 1.25;
pub const STAND: f32 = 1.05;
/// How far under the surface the feet of a swimmer count as being, for the camera and the net, metres.
pub const FEET: f32 = 1.2;
/// Metres per second, easily and all out.
pub const EASY: f32 = 1.3;
pub const FAST: f32 = 2.3;
/// The deepest dive, and what a diver keeps from the bed, metres.
pub const DEEPEST: f32 = 3.0;
const OFF_BED: f32 = 0.7;
const DOWN: f32 = 1.3; // m/s
const UP: f32 = 0.8;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Swimmer {
    pub x: f32,
    pub z: f32,
    /// Radians; 0 faces north (-z), positive turns left.
    pub heading: f32,
    pub speed: f32,
    /// Metres under the surface, and how fast that grows.
    pub depth: f32,
    pub sink: f32,
    /// How far through a stroke of both arms, 0..1.
    pub stroke: f32,
    /// 0 upright, 1 stretched out.
    pub prone: f32,
}

impl Swimmer {
    pub fn new(x: f32, z: f32, heading: f32, speed: f32) -> Self {
        Self { x, z, heading, speed: speed.clamp(0.0, FAST), ..Self::default() }
    }

    /// One fixed tick of `dt` seconds toward `face` (a heading; none to stay), in water `bed` metres deep.
    pub fn step(&mut self, face: Option<f32>, fast: bool, dive: bool, bed: f32, dt: f32) {
        if let Some(h) = face {
            let off = (h - self.heading + PI).rem_euclid(TAU) - PI;
            self.heading += off.clamp(-3.5 * dt, 3.5 * dt);
        }
        let want = if face.is_none() { 0.0 } else if fast { FAST } else { EASY };
        self.speed += (want - self.speed).clamp(-2.0 * dt, 2.5 * dt);
        let floor = (bed - OFF_BED).clamp(0.0, DEEPEST);
        let to = if dive && self.depth < floor { DOWN } else if (!dive && self.depth > 0.0) || self.depth > floor { -UP } else { 0.0 };
        self.sink += (to - self.sink).clamp(-3.0 * dt, 3.0 * dt);
        self.depth = (self.depth + self.sink * dt).clamp(0.0, DEEPEST);
        if self.depth == 0.0 || (dive && self.depth >= floor) {
            self.sink = self.sink.min(0.0) * (self.depth > 0.0) as u8 as f32;
        }
        self.x -= self.heading.sin() * self.speed * dt;
        self.z -= self.heading.cos() * self.speed * dt;
        self.stroke = (self.stroke + (0.35 + 0.3 * self.speed) * dt).fract();
        let out = if self.speed > 0.4 || self.depth > 0.3 { 1.0 } else { 0.0 };
        self.prone += (out - self.prone) * (4.0 * dt).min(1.0);
    }
}

/// How a swimmer holds their limbs `stroke` through it: sculling and treading water upright, or `prone` in a crawl.
pub fn pose(stroke: f32, prone: f32) -> Pose {
    let a = TAU * stroke;
    let mix = |up: f32, out: f32| up + (out - up) * prone;
    let mut p = Pose { hips: crate::people::HIPS, bow: mix(0.1, -0.15), turn: 0.32 * a.sin() * prone, ..Pose::default() };
    for k in 0..2 {
        let own = a + PI * k as f32;
        // The crawl: from stretched out ahead down past the hip, then over the back, the elbow high.
        let round = PI - own.rem_euclid(TAU);
        let over = (-own.sin()).max(0.0);
        let swim = [round, 0.12 + 0.35 * over, 0.0, 0.25 + 1.1 * over, 0.0];
        let scull = [0.75, 0.55 + 0.3 * (2.0 * a).sin(), 0.0, 0.75, 0.0];
        // Out of the crawl the arm comes round the short way, not through the body.
        p.arms[k] = std::array::from_fn(|j| mix(scull[j], swim[j]));
        let kick = (3.0 * own).sin();
        p.legs[k] = [mix(0.45 + 0.35 * own.sin(), 0.06 + 0.24 * kick), mix(0.75 + 0.4 * own.cos(), 0.18 - 0.14 * kick)];
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    const DT: f32 = 1.0 / 60.0;

    #[test]
    fn a_swimmer_gets_about_dives_no_deeper_than_the_bed_and_comes_up() {
        let mut s = Swimmer::new(0.0, 0.0, 0.0, 0.0);
        for _ in 0..240 {
            s.step(Some(PI / 2.0), true, false, 4.0, DT);
        }
        assert!((s.speed - FAST).abs() < 1e-3 && s.x < -5.0 && s.depth == 0.0 && s.prone > 0.9, "{s:?}");
        for _ in 0..600 {
            s.step(None, false, true, 2.5, DT);
        }
        assert!((s.depth - 1.8).abs() < 0.1 && s.speed == 0.0, "off the bed: {s:?}");
        for _ in 0..240 {
            s.step(None, false, false, 2.5, DT);
        }
        assert!(s.depth == 0.0 && s.prone < 0.1, "up again: {s:?}");
    }

    #[test]
    fn a_crawl_reaches_ahead_with_one_arm_while_the_other_pulls() {
        let p = pose(0.0, 1.0);
        assert!((p.arms[0][0] - PI).abs() < 1e-4 && p.arms[1][0].abs() < 1e-4);
    }
}
