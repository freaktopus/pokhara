//! What the player flies through the story's rings: an aeroplane, a helicopter or a paraglider, each at its own steady
//! speed, steered by four directions and nothing else. It never lands and never crashes: near the ground or the water it
//! climbs by itself, and before a hillside too steep to climb it turns away.
//!
//! Units as in AGENTS.md; headings are radians, 0 north (-z), growing to the left.

use std::f32::consts::{PI, TAU};

/// The fastest any of them rolls, rad/s.
const ROLL: f32 = 1.6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Aeroplane,
    Helicopter,
    Paraglider,
}

/// How a kind flies: metres, seconds, radians.
struct Ways {
    speed: f32,
    turn: f32,
    /// How far it leans in its tightest turn; and the share of its speed it wins diving and loses climbing.
    lean: f32,
    gain: f32,
    up: f32,
    down: f32,
    /// Its climb with nobody pulling: a wing without an engine comes down.
    rest: f32,
    /// Seconds its turn takes to answer.
    lag: f32,
    /// Kept over the ground, and how far from the next ring it goes before it turns back.
    clear: f32,
    leash: f32,
}

impl Kind {
    fn ways(self) -> Ways {
        match self {
            Kind::Aeroplane => Ways { speed: 55.0, turn: 0.34, lean: 0.85, gain: 0.16, up: 17.0, down: 17.0, rest: 0.0, lag: 0.32, clear: 38.0, leash: 1_300.0 },
            Kind::Helicopter => Ways { speed: 40.0, turn: 0.46, lean: 0.62, gain: 0.2, up: 13.0, down: 13.0, rest: 0.0, lag: 0.3, clear: 30.0, leash: 900.0 },
            Kind::Paraglider => Ways { speed: 14.5, turn: 0.48, lean: 0.56, gain: 0.12, up: 1.6, down: 5.0, rest: -1.9, lag: 0.42, clear: 22.0, leash: 350.0 },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Craft {
    pub kind: Kind,
    pub at: [f32; 3],
    pub heading: f32,
    /// How fast it turns, rad/s, and climbs, m/s.
    pub turning: f32,
    pub climb: f32,
    /// Positive with the left side down; positive with the nose up.
    pub bank: f32,
    pub pitch: f32,
    pub speed: f32,
    /// Turning away from a hillside, and to which side (1 left).
    shy: f32,
}

fn turned(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

impl Craft {
    pub fn new(kind: Kind, at: [f32; 3], heading: f32) -> Self {
        let w = kind.ways();
        Self { kind, at, heading, turning: 0.0, climb: w.rest, bank: 0.0, pitch: 0.0, speed: w.speed, shy: 0.0 }
    }

    /// How far left of straight ahead `to` lies, radians, and how far off, metres over the ground.
    pub fn bearing(&self, to: [f32; 3]) -> (f32, f32) {
        let (x, z) = (to[0] - self.at[0], to[2] - self.at[2]);
        (turned((-x).atan2(-z) - self.heading), x.hypot(z))
    }

    /// What a pilot's hand does to fly through `to`: `[left, up]`, each -1..1.
    pub fn toward(&self, to: [f32; 3]) -> [f32; 2] {
        let w = self.kind.ways();
        let (off, far) = self.bearing(to);
        let climb = (to[1] - self.at[1]) / (far / w.speed).max(1.0);
        let up = if climb > w.rest { (climb - w.rest) / (w.up - w.rest) } else { (climb - w.rest) / (w.down + w.rest) };
        [(off * 1.8 / w.turn).clamp(-1.0, 1.0), up.clamp(-1.0, 1.0)]
    }

    /// One fixed tick with the player's `[left, up]`, each -1..1. `home`: the next ring, to be turned back to from too far
    /// away; `top`: no higher than this.
    pub fn step(&mut self, hand: [f32; 2], home: [f32; 3], top: f32, dt: f32, floor: impl Fn(f32, f32) -> f32) {
        let w = self.kind.ways();
        let up = hand[1].clamp(-1.0, 1.0);
        let mut turn = hand[0].clamp(-1.0, 1.0) * w.turn;
        let mut climb = w.rest + up * if up > 0.0 { w.up - w.rest } else { w.down + w.rest };
        let (off, far) = self.bearing(home);
        if far > w.leash && off.abs() > 0.6 {
            turn = off.signum() * w.turn;
        }
        if self.at[1] > top {
            climb = climb.min(-1.0);
        }
        // Along the way it is going, and what the ground there asks for.
        let ground = |by: f32, t: f32| {
            let a = self.heading + by + self.turning * t * 0.5;
            floor(self.at[0] - a.sin() * w.speed * t, self.at[2] - a.cos() * w.speed * t)
        };
        let most = w.up * 1.3;
        let need = [0.5, 1.0, 2.0, 3.5, 5.0, 7.0].into_iter().map(|t| (ground(0.0, t) + w.clear - self.at[1]) / t).fold(f32::MIN, f32::max);
        climb = climb.max(need.min(most));
        if need > most * 0.8 {
            if self.shy == 0.0 {
                let side = |by: f32| ground(by, 3.0).max(ground(by, 6.0));
                self.shy = if side(0.9) <= side(-0.9) { 1.0 } else { -1.0 };
            }
            turn = self.shy * w.turn * 1.4;
        } else if need < most * 0.5 {
            self.shy = 0.0;
        }
        // It leans first, no faster than such a thing can roll, and the lean takes it round.
        let lean = (turn / w.turn * w.lean).clamp(-w.lean * 1.4, w.lean * 1.4);
        self.bank += ((lean - self.bank) / w.lag).clamp(-ROLL, ROLL) * dt;
        self.turning = self.bank / w.lean * w.turn;
        self.climb += (climb - self.climb) * (dt / 0.45).min(1.0);
        // Downhill it gathers speed, uphill and in tight turns it loses some.
        let pace = -self.climb.min(w.up) / w.up - 0.5 * (self.bank / w.lean).powi(2) + w.rest / w.up;
        self.speed += (w.speed * (1.0 + w.gain * pace) - self.speed) * (dt / 1.6).min(1.0);
        self.heading = turned(self.heading + self.turning * dt);
        self.at[0] -= self.heading.sin() * self.speed * dt;
        self.at[2] -= self.heading.cos() * self.speed * dt;
        self.at[1] = (self.at[1] + self.climb * dt).max(floor(self.at[0], self.at[2]) + w.clear * 0.4);
        // The nose leads its path a little; a helicopter pulls itself along nose down, and lifts it to slow.
        let pitch = match self.kind {
            Kind::Aeroplane => 0.03 + 0.9 * climb / self.speed,
            Kind::Helicopter => -0.11 + 0.6 * climb / self.speed,
            Kind::Paraglider => 0.0,
        };
        self.pitch += (pitch - self.pitch) * (dt / 0.6).min(1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flight::{Course, Run};

    const DT: f32 = 1.0 / crate::TICK_HZ as f32;
    const KINDS: [Kind; 3] = [Kind::Aeroplane, Kind::Helicopter, Kind::Paraglider];

    /// A lake at 798 m between two hillsides, the northern one as steep as a wall.
    fn valley(_: f32, z: f32) -> f32 {
        798.0 + (z - 900.0).clamp(0.0, 700.0) * 0.45 + (-z - 900.0).clamp(0.0, 400.0) * 2.0
    }

    #[test]
    fn whatever_the_player_does_it_stays_off_the_ground_and_the_water_and_near_the_rings() {
        for kind in KINDS {
            for script in 0..40 {
                let h = |k: i32| crate::seed::hash(script, k, 5);
                let mut c = Craft::new(kind, [0.0, 860.0, 0.0], h(0) * TAU);
                let clear = kind.ways().clear;
                for tick in 0..60 * 120 {
                    let k = tick / 150;
                    // Mostly diving, and turning any way at all.
                    c.step([(h(k * 2 + 1) * 3.0).floor() - 1.0, if h(k * 2 + 2) < 0.7 { -1.0 } else { 1.0 }], [0.0, 900.0, 0.0], 1_150.0, DT, valley);
                    let above = c.at[1] - valley(c.at[0], c.at[2]);
                    assert!(above > clear * 0.39, "{kind:?} {script}: {above} m up at {:?}", c.at);
                    assert!(c.at[1] < 1_400.0 && c.at[0].hypot(c.at[2]) < 3_000.0, "{kind:?} {script}: lost at {:?}", c.at);
                }
            }
        }
    }

    #[test]
    fn four_directions_do_what_they_say_and_letting_go_flies_straight() {
        let far = |_: f32, _: f32| 0.0;
        for kind in KINDS {
            let after = |hand: [f32; 2]| {
                let mut c = Craft::new(kind, [0.0, 900.0, 0.0], 0.0);
                (0..90).for_each(|_| c.step(hand, [0.0, 900.0, 0.0], 5_000.0, DT, far));
                c
            };
            let (left, right, up, down, none) = (after([1.0, 0.0]), after([-1.0, 0.0]), after([0.0, 1.0]), after([0.0, -1.0]), after([0.0, 0.0]));
            assert!(left.at[0] < -1.0 && left.bank > 0.2 && right.at[0] > 1.0 && right.bank < -0.2, "{kind:?}");
            assert!(up.at[1] > none.at[1] + 2.0 && down.at[1] < none.at[1] - 2.0 && none.at[0].abs() < 0.01, "{kind:?}");
        }
    }

    #[test]
    fn a_pilot_catches_every_ring_of_a_bending_course() {
        for kind in KINDS {
            let w = kind.ways();
            let step = w.speed * 6.9;
            let (mut p, mut h, mut rings) = ([0.0f32, 1_000.0, 0.0], 0.0f32, Vec::new());
            for k in 0..12 {
                h += if k < 4 { 0.0 } else { 0.55 };
                p = [p[0] - h.sin() * step, p[1] + w.rest * 6.9, p[2] - h.cos() * step];
                rings.push(p);
            }
            let course = Course::new([0.0, 1_000.0, 0.0], rings, w.speed * 0.4);
            let (mut c, mut run) = (Craft::new(kind, [0.0, 1_000.0, 0.0], 0.0), Run::default());
            while !run.done(&course) {
                let was = c.at;
                c.step(c.toward(course.rings[run.next]), course.rings[run.next], 2_000.0, DT, |_, _| 700.0);
                run.step(&course, was, c.at, DT);
                assert!(run.seconds < 100.0, "{kind:?} lost at ring {}", run.next);
            }
            assert_eq!(run.passed, 12, "{kind:?}");
            assert!((60.0..90.0).contains(&run.seconds), "{kind:?} {} s", run.seconds);
        }
    }
}
