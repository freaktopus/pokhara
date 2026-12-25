//! Suspension: one wheel, the spring over it, and the share of the machine that rests there. A two-wheeler has two of
//! these; what couples them is the weight that braking and pulling throw from one to the other.

use crate::motor::ease;

const GRAVITY: f32 = 9.81;
/// Metres a wheel rolls to climb most of a step: its own roundness.
const ROUND: f32 = 0.16;
/// The most the tyre and rim pass on, m/s² of the weight above: past it they squash.
const HARSHEST: f32 = 42.0;
/// Metres they squash.
const SQUASH: f32 = 0.05;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    /// How fast the weight bounces on it, rad/s: soft below 11, sporty above 15.
    pub rate: f32,
    /// The damper, as a share of what would stop a bounce dead.
    pub damping: f32,
    /// Metres it can shorten below where it rests, before the stops.
    pub travel: f32,
}

impl Spring {
    /// Metres it is squeezed by the weight alone, which is also how far the wheel drops in the air.
    pub fn sag(&self) -> f32 {
        GRAVITY / (self.rate * self.rate)
    }
}

/// One wheel and the weight over it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Corner {
    /// How high the tyre stands over the bare ground: paving, bumps and kerbs, rounded off by the wheel.
    pub over: f32,
    /// The height of the tyre's foot, metres.
    pub wheel: f32,
    /// The height of the body here; as high as `wheel` at rest.
    pub body: f32,
    /// How fast the body rises here, m/s.
    pub rise: f32,
    /// The weight on the wheel, as a share of what rests there standing still; 0 in the air.
    pub load: f32,
    /// How fast the spring shortens, m/s.
    pub travel: f32,
}

impl Corner {
    pub fn resting(y: f32) -> Self {
        Self { wheel: y, body: y, load: 1.0, ..Default::default() }
    }

    /// Metres the spring is shorter than at rest, never past its travel; below zero when it hangs.
    pub fn dip(&self, s: &Spring) -> f32 {
        (self.wheel - self.body).clamp(-s.sag(), s.travel)
    }

    /// One tick over `ground` with something `above` it, having rolled `rolled` metres, while braking or pulling
    /// presses down with `press` m/s² more than the weight. Returns how far the wheel climbed a step, metres.
    pub fn step(&mut self, s: &Spring, ground: f32, above: f32, rolled: f32, press: f32, dt: f32) -> f32 {
        let climb = (above - self.over) * (1.0 - (-rolled / ROUND).exp() * (1.0 - ease(dt, 5.0)));
        self.over += climb;
        let was = self.wheel;
        self.wheel = ground + self.over;
        let short = s.sag() + self.wheel - self.body;
        self.travel = (self.wheel - was) / dt - self.rise;
        let mut push = 0.0;
        if short > 0.0 {
            let stops = (short - s.sag() - s.travel).max(0.0);
            push = (s.rate * s.rate * (short + 5.0 * stops) + 2.0 * s.damping * s.rate * self.travel).clamp(0.0, HARSHEST);
        } else {
            self.travel = 0.0; // hanging
        }
        self.load = push / GRAVITY;
        self.rise += (push - GRAVITY - if short > 0.0 { press } else { 0.0 }) * dt;
        self.body += self.rise * dt;
        // Past the stops the tyre and the bump rubber take the blow and give none of it back.
        let lowest = self.wheel - s.travel - SQUASH;
        if self.body < lowest {
            (self.body, self.rise) = (lowest, self.rise.max(0.0));
        }
        climb
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: Spring = Spring { rate: 13.0, damping: 0.4, travel: 0.07 };

    #[test]
    fn it_comes_to_rest_and_stays_there_at_any_tick() {
        for hz in [30.0, 60.0, 144.0] {
            let mut c = Corner::resting(10.0);
            c.body = 10.05;
            for _ in 0..(4.0 * hz) as usize {
                c.step(&S, 10.0, 0.0, 0.0, 0.0, 1.0 / hz);
            }
            assert!((c.body - 10.0).abs() < 1e-3 && c.rise.abs() < 1e-3 && (c.load - 1.0).abs() < 0.01, "{hz} Hz: {c:?}");
        }
    }

    #[test]
    fn a_hard_landing_is_taken_not_thrown_back() {
        for fall in [2.0, 5.0, 8.0] {
            let mut c = Corner { rise: -fall, ..Corner::resting(0.0) };
            let (mut low, mut high) = (0.0f32, 0.0f32);
            for _ in 0..180 {
                c.step(&S, 0.0, 0.0, 0.0, 0.0, 1.0 / 60.0);
                (low, high) = (low.min(c.body), high.max(c.body));
            }
            assert!(low > -0.13 && high < 0.12, "{fall} m/s: down {low} m, back up {high} m");
        }
    }

    #[test]
    fn weight_thrown_on_it_shortens_it_by_no_more_than_the_stops_allow() {
        let mut c = Corner::resting(0.0);
        for _ in 0..240 {
            c.step(&S, 0.0, 0.0, 0.0, 8.0, 1.0 / 60.0);
        }
        assert!((c.dip(&S) - 8.0 / 169.0).abs() < 2e-3 && (c.load - 1.0 - 8.0 / GRAVITY).abs() < 0.02, "{c:?}");
    }
}
