//! Engines and gearboxes: how hard the driven wheels are pushed, and the revs and gear the player hears.
//!
//! A scooter's belt drive holds the engine near the revs the throttle asks for and lets the ratio follow the road
//! speed; a car's box steps through its gears with the clutch open in between. Both slip their clutch to pull away
//! from a standstill, and both hold the machine back when the throttle closes.

use std::f32::consts::TAU;

/// How an engine reaches the wheels: overall ratios, engine turns per turn of the wheel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Drive {
    /// A belt and a centrifugal clutch: any ratio from `low` (pulling away) to `high`.
    Belt { low: f32, high: f32 },
    /// Gears from first to top, shifted for the driver.
    Gears(&'static [f32]),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Engine {
    pub idle: f32,
    pub redline: f32,
    /// Torque at full throttle by revs, newton metres, rising revs.
    pub torque: &'static [(f32, f32)],
    /// Drag of the closed throttle at the redline, newton metres (it grows with the revs).
    pub braking: f32,
    /// The clutch has taken up by these revs.
    pub grab: f32,
    pub drive: Drive,
    /// Radius of the driven wheel, metres.
    pub wheel: f32,
}

/// What a 110 cc scooter's engine gives: about 6 kW, all of it by belt.
pub const SCOOTER: Engine = Engine {
    idle: 1_650.0,
    redline: 8_600.0,
    torque: &[(1_500.0, 5.0), (3_000.0, 8.6), (5_500.0, 9.8), (7_000.0, 8.9), (8_600.0, 6.0)],
    braking: 3.2,
    grab: 3_300.0,
    drive: Drive::Belt { low: 24.0, high: 8.6 },
    wheel: 0.245,
};

/// A 150 cc commuter's single: about 10 kW through five gears.
pub const COMMUTER: Engine = Engine {
    idle: 1_400.0,
    redline: 9_500.0,
    torque: &[(1_200.0, 8.0), (3_500.0, 11.8), (6_500.0, 13.2), (8_500.0, 11.6), (9_800.0, 8.5)],
    braking: 4.0,
    grab: 3_000.0,
    drive: Drive::Gears(&[31.0, 20.0, 14.6, 11.4, 9.4]),
    wheel: 0.30,
};

/// A long-stroke 350 single: about 15 kW, nearly all of its pull from low down, through five tall gears.
pub const CLASSIC: Engine = Engine {
    idle: 1_050.0,
    redline: 6_200.0,
    torque: &[(900.0, 19.0), (2_500.0, 26.0), (4_000.0, 27.0), (5_500.0, 24.0), (6_400.0, 17.0)],
    braking: 8.0,
    grab: 1_900.0,
    drive: Drive::Gears(&[16.5, 10.6, 7.9, 6.3, 5.4]),
    wheel: 0.31,
};

/// A 400 cc roadster's single: about 29 kW through six gears.
pub const ROADSTER: Engine = Engine {
    idle: 1_350.0,
    redline: 9_000.0,
    torque: &[(1_200.0, 22.0), (3_000.0, 32.0), (6_500.0, 37.5), (8_000.0, 34.5), (9_200.0, 26.0)],
    braking: 9.0,
    grab: 2_600.0,
    drive: Drive::Gears(&[16.0, 11.6, 9.0, 7.4, 6.4, 5.7]),
    wheel: 0.308,
};

/// A high-revving 200 single: about 18 kW through six short gears.
pub const NAKED: Engine = Engine {
    idle: 1_600.0,
    redline: 10_200.0,
    torque: &[(1_400.0, 9.0), (4_000.0, 14.5), (8_000.0, 19.2), (9_800.0, 17.2), (10_400.0, 12.0)],
    braking: 5.5,
    grab: 3_600.0,
    drive: Drive::Gears(&[27.0, 18.6, 13.8, 11.0, 9.2, 8.0]),
    wheel: 0.308,
};

/// A small hatchback's 1.2 litre four: about 60 kW through five gears.
pub const HATCHBACK: Engine = Engine {
    idle: 850.0,
    redline: 6_200.0,
    torque: &[(800.0, 78.0), (2_000.0, 102.0), (4_000.0, 112.0), (5_500.0, 102.0), (6_400.0, 78.0)],
    braking: 34.0,
    grab: 1_500.0,
    drive: Drive::Gears(&[14.6, 7.8, 5.25, 3.98, 3.2]),
    wheel: 0.29,
};

/// Losses between the crank and the road.
const EFFICIENCY: f32 = 0.88;
/// Seconds the clutch is open for a change of gear.
const SHIFT: f32 = 0.28;

/// An engine at work.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Motor {
    pub rpm: f32,
    /// 0 with the clutch open and the machine standing; 1 for a belt drive pulling; -1 in reverse.
    pub gear: i8,
    /// The throttle as the engine has it: it follows the hand, and shuts for a change of gear.
    pub throttle: f32,
    /// Seconds left of the change of gear under way.
    shift: f32,
}

fn lerp_curve(curve: &[(f32, f32)], x: f32) -> f32 {
    let last = curve.len() - 1;
    if x <= curve[0].0 {
        return curve[0].1;
    }
    for w in curve.windows(2) {
        if x <= w[1].0 {
            return w[0].1 + (w[1].1 - w[0].1) * (x - w[0].0) / (w[1].0 - w[0].0);
        }
    }
    curve[last].1
}

impl Motor {
    pub fn idling(e: &Engine) -> Self {
        Self { rpm: e.idle, ..Default::default() }
    }

    /// One tick with the hand at `throttle` (0..=1) and the driven wheel's tread moving at `tread` m/s (negative
    /// backwards; `reverse` asks a car for its reverse gear). Returns the push at the tread in newtons, positive the
    /// way the gear drives; closed, the throttle holds the machine back.
    pub fn step(&mut self, e: &Engine, throttle: f32, reverse: bool, tread: f32, dt: f32) -> f32 {
        let turning = tread.abs() / e.wheel * 60.0 / TAU; // the wheel's rpm
        self.shift = (self.shift - dt).max(0.0);
        let hand = if self.shift > 0.0 { 0.0 } else { throttle.clamp(0.0, 1.0) };
        self.throttle += (hand - self.throttle) * ease(dt, if hand < self.throttle { 22.0 } else { 12.0 });
        let ratio = match e.drive {
            Drive::Belt { low, high } => {
                // The variator keeps the revs the throttle asks for until the belt runs out of travel.
                let want = e.grab + (0.82 * e.redline - e.grab) * self.throttle;
                (want / turning.max(1.0)).clamp(high, low)
            }
            Drive::Gears(gears) => {
                self.change(e, gears, throttle, reverse, tread, turning);
                gears[(self.gear.unsigned_abs().max(1) - 1) as usize]
            }
        };
        // The clutch slips until the wheel turns fast enough to hold the engine up on its own.
        let road = turning * ratio;
        let slipping = e.idle + (e.grab * 1.12 - e.idle) * smooth(self.throttle * 2.5);
        let target = if self.shift > 0.0 { road.max(e.idle) } else { road.max(slipping) };
        self.rpm += (target.min(e.redline * 1.02) - self.rpm) * ease(dt, if target > self.rpm { 11.0 } else { 8.0 });
        if let Drive::Belt { .. } = e.drive {
            self.gear = (self.rpm > e.idle * 1.25 || tread > 1.0) as i8;
        }
        if self.shift > 0.0 {
            return 0.0;
        }
        let pull = self.throttle * lerp_curve(e.torque, self.rpm) * (1.0 - smooth((self.rpm / e.redline - 0.97) / 0.05));
        // The closed throttle drags, but only once the road turns the engine over through a closed clutch.
        let hold = (1.0 - self.throttle) * e.braking * self.rpm / e.redline * smooth((road / e.grab - 0.55) / 0.4);
        (pull - hold) * ratio * EFFICIENCY / e.wheel
    }

    /// Picks the gear a calm driver would: later at full throttle, and never up and down again at one speed.
    fn change(&mut self, e: &Engine, gears: &[f32], throttle: f32, reverse: bool, tread: f32, turning: f32) {
        if reverse {
            self.gear = -1;
            return;
        }
        if self.gear < 1 {
            self.gear = if throttle > 0.0 || tread.abs() > 0.5 { 1 } else { 0 };
            return;
        }
        if tread.abs() < 0.3 && throttle == 0.0 {
            self.gear = 0;
            return;
        }
        if self.shift > 0.0 {
            return;
        }
        let g = self.gear as usize;
        let at = |g: usize| turning * gears[g - 1];
        let up = 2_300.0 + (e.redline * 0.92 - 2_300.0) * throttle.powi(2);
        if g < gears.len() && at(g) > up {
            (self.gear, self.shift) = (g as i8 + 1, SHIFT);
        } else if g > 1 && at(g) < 1_250.0 + 1_500.0 * throttle.powi(2) && at(g - 1) < up * 0.82 {
            (self.gear, self.shift) = (g as i8 - 1, SHIFT * 0.8);
        }
    }
}

/// The share of the way an exponential approach at `rate` covers in `dt`, whatever the tick.
pub fn ease(dt: f32, rate: f32) -> f32 {
    1.0 - (-dt * rate).exp()
}

pub fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / crate::TICK_HZ as f32;

    fn hold(m: &mut Motor, e: &Engine, throttle: f32, tread: f32, seconds: f32) -> f32 {
        (0..(seconds / DT) as usize).fold(0.0, |_, _| m.step(e, throttle, false, tread, DT))
    }

    #[test]
    fn they_idle_at_rest_and_push_nothing() {
        for e in [SCOOTER, HATCHBACK] {
            let mut m = Motor::idling(&e);
            let push = hold(&mut m, &e, 0.0, 0.0, 2.0);
            assert!((m.rpm - e.idle).abs() < 5.0 && push.abs() < 1.0, "{m:?} {push}");
            assert_eq!(m.gear, 0);
        }
    }

    #[test]
    fn a_belt_pulls_hard_from_rest_at_steady_revs_and_runs_out_at_speed() {
        let mut m = Motor::idling(&SCOOTER);
        let start = hold(&mut m, &SCOOTER, 1.0, 0.0, 1.0);
        assert!(start > 500.0, "pulls away: {start} N");
        let (slow, slow_rpm) = (hold(&mut m, &SCOOTER, 1.0, 8.0, 2.0), m.rpm);
        let (fast, fast_rpm) = (hold(&mut m, &SCOOTER, 1.0, 14.0, 2.0), m.rpm);
        assert!((slow_rpm - fast_rpm).abs() < 200.0, "the variator holds the revs: {slow_rpm} then {fast_rpm}");
        assert!(slow > fast && fast > 200.0, "less push the faster it goes: {slow} N, {fast} N");
        assert!(hold(&mut m, &SCOOTER, 0.0, 10.0, 2.0) < -30.0, "closed, it holds back");
    }

    #[test]
    fn a_car_goes_up_through_its_gears_and_never_hunts() {
        for throttle in [0.25, 0.5, 1.0] {
            let mut m = Motor::idling(&HATCHBACK);
            let (mut v, mut changes, mut last) = (0.0f32, 0, 0);
            for _ in 0..(20.0 / DT) as usize {
                let push = m.step(&HATCHBACK, throttle, false, v, DT);
                v = (v + push / 1_050.0 * DT).clamp(0.0, 25.0);
                assert!(m.rpm < HATCHBACK.redline * 1.03, "{m:?}");
                if m.gear != last {
                    changes += 1;
                    assert!(m.gear > last, "only ever up while it speeds up at {throttle}: {last} to {}", m.gear);
                    last = m.gear;
                }
            }
            assert!(m.gear >= 3 && changes <= 5, "{m:?} after {changes} changes at {throttle}");
        }
    }

    #[test]
    fn a_car_changes_down_as_it_slows() {
        let mut m = Motor::idling(&HATCHBACK);
        hold(&mut m, &HATCHBACK, 0.2, 20.0, 5.0);
        let top = m.gear;
        hold(&mut m, &HATCHBACK, 0.0, 5.0, 3.0);
        assert!(top == 5 && m.gear <= 2 && m.gear >= 1, "{top} down to {}", m.gear);
        assert_eq!({ m.step(&HATCHBACK, 0.5, true, -1.0, DT); m.gear }, -1);
    }
}
