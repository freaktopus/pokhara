//! The player's plane, a small high-wing propeller plane: arcade flight. A held throttle, lift that grows with
//! the square of the speed and runs out below the stall speed, drag, gravity, and banked turns.

pub const CRUISE: f32 = 50.0; // m/s, 180 km/h at `CRUISE_THROTTLE`
pub const CRUISE_THROTTLE: f32 = 0.6;
pub const STALL: f32 = 30.0; // below this the wing can't hold the plane up
const TOP: f32 = 65.0; // level, full throttle
const THRUST: f32 = 6.0; // m/s² at full throttle
const DRAG: f32 = THRUST / (TOP * TOP);
const GRAVITY: f32 = 9.81;
const MAX_BANK: f32 = 0.95;
const ROLL_RATE: f32 = 1.3; // rad/s
const PITCH_RATE: f32 = 0.55;
const MAX_PITCH: f32 = 0.7;
const TURN: f32 = 1.4; // turns this much quicker than a real coordinated turn, for fun
const THROTTLE_RATE: f32 = 0.5; // of full, per second the key is held
const ROLLING: f32 = 0.3; // m/s² on the wheels
const WHEEL_BRAKE: f32 = 3.0;
const TAXI_TURN: f32 = 0.7; // rad/s with the nose wheel
const HARD_LANDING: f32 = 6.0; // m/s down: any harder is a crash (forgiving, for a game)

/// What the pilot asks for this tick, each in -1..=1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stick {
    /// Raises (positive) or lowers the held throttle.
    pub throttle: f32,
    /// Positive lifts the nose.
    pub pitch: f32,
    /// Positive banks and turns left (and steers left on the ground).
    pub roll: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Plane {
    /// Where the wheels touch, in metres.
    pub x: f32,
    pub y: f32,
    pub z: f32,
    /// Radians; 0 faces north (-z), positive turns left.
    pub heading: f32,
    /// The nose above the horizon, radians.
    pub pitch: f32,
    /// Radians, positive with the left wing down.
    pub bank: f32,
    /// Airspeed along the nose, m/s.
    pub speed: f32,
    /// 0..=1, held between key presses.
    pub throttle: f32,
    /// How fast it is dropping for want of lift, m/s.
    pub sink: f32,
    pub on_ground: bool,
}

impl Plane {
    /// In the air at `y`, flying level at cruise speed along `heading`.
    pub fn flying(x: f32, y: f32, z: f32, heading: f32) -> Self {
        Self { x, y, z, heading, pitch: 0.0, bank: 0.0, speed: CRUISE, throttle: CRUISE_THROTTLE, sink: 0.0, on_ground: false }
    }

    /// On its wheels at `y`, stopped, engine at idle, facing `heading`: ready on a runway.
    pub fn parked(x: f32, y: f32, z: f32, heading: f32) -> Self {
        Self { speed: 0.0, throttle: 0.0, on_ground: true, ..Self::flying(x, y, z, heading) }
    }

    /// Where the nose points, as (x, y, z).
    pub fn forward(&self) -> (f32, f32, f32) {
        let c = self.pitch.cos();
        (-self.heading.sin() * c, self.pitch.sin(), -self.heading.cos() * c)
    }

    /// The angle the plane is actually climbing at (below the nose when it sinks), radians.
    pub fn climb(&self) -> f32 {
        let (_, fy, _) = self.forward();
        (fy * self.speed - self.sink).atan2(self.pitch.cos() * self.speed)
    }

    /// One fixed tick with a pilot. `floor(x, z)` is the ground's height; touching it gently lands. Hitting it
    /// hard (too fast down, banked, or into a hillside) is a crash: true, with the plane left on the ground where
    /// it hit, for the caller to put back at its airport.
    pub fn step(&mut self, s: Stick, dt: f32, floor: impl Fn(f32, f32) -> f32) -> bool {
        self.fly(s, dt, &floor, false)
    }

    /// One fixed tick without a pilot: it glides down wings level, flares, lands wherever it comes down and
    /// brakes to a stop.
    pub fn glide(&mut self, dt: f32, floor: impl Fn(f32, f32) -> f32) {
        let height = self.y - floor(self.x, self.z);
        let want = if self.on_ground { 0.0 } else if height > 15.0 { -0.2 } else { -0.03 };
        let s = Stick { throttle: -1.0, pitch: ((want - self.pitch) * 4.0).clamp(-1.0, 1.0), roll: 0.0 };
        self.fly(s, dt, &floor, true);
    }

    fn fly(&mut self, s: Stick, dt: f32, floor: &impl Fn(f32, f32) -> f32, gentle: bool) -> bool {
        let (pull, roll) = (s.pitch.clamp(-1.0, 1.0), s.roll.clamp(-1.0, 1.0));
        self.throttle = (self.throttle + s.throttle.clamp(-1.0, 1.0) * THROTTLE_RATE * dt).clamp(0.0, 1.0);
        let lift = (self.speed / STALL).powi(2);
        let (hx, hz) = (-self.heading.sin(), -self.heading.cos());

        if self.on_ground {
            // Rolling: nose-wheel steering, brakes held at idle (so it waits on a sloping runway), harder on the
            // throttle-down key, and past the stall speed a pull on the stick lifts the nose and then the plane.
            self.bank = 0.0;
            self.heading += roll * TAXI_TURN * (self.speed / 8.0).clamp(0.0, 1.0) * dt;
            let here = floor(self.x, self.z);
            let rise = floor(self.x + hx, self.z + hz) - here;
            let brake = if self.throttle > 0.0 || s.throttle > 0.0 {
                0.0
            } else if s.throttle < 0.0 {
                WHEEL_BRAKE
            } else {
                WHEEL_BRAKE * 0.5
            };
            let resist = (ROLLING + brake + DRAG * self.speed * self.speed) * dt;
            let push = (self.throttle * THRUST - GRAVITY * rise / (1.0 + rise * rise).sqrt()) * dt;
            self.speed = (self.speed + push - resist).max(0.0);
            self.pitch = if lift >= 1.0 && pull > 0.0 { self.pitch + pull * PITCH_RATE * dt } else { (self.pitch - dt).max(0.0) };
            self.x += hx * self.speed * dt;
            self.z += hz * self.speed * dt;
            if self.pitch > 0.05 && lift >= 1.0 {
                self.on_ground = false;
            } else {
                self.y = floor(self.x, self.z);
            }
            return false;
        }

        self.bank += (roll * MAX_BANK - self.bank).clamp(-ROLL_RATE * dt, ROLL_RATE * dt); // levels itself when let go
        self.pitch = (self.pitch + pull * PITCH_RATE * dt).clamp(-MAX_PITCH, MAX_PITCH);
        // A bank needs more lift than level flight; what the wing can't give makes the plane sink, and in a
        // stall the nose drops until it has the speed back.
        let need = 1.0 / self.bank.cos().max(0.2);
        let short = ((need - lift) / need).clamp(0.0, 1.0);
        if short > 0.0 {
            self.sink = (self.sink + GRAVITY * short * dt).min(40.0);
            self.pitch = (self.pitch - short * 0.8 * dt).max(-MAX_PITCH);
        } else {
            self.sink *= 1.0 - (1.5 * dt).min(1.0);
        }
        self.heading += TURN * GRAVITY * self.bank.tan() / self.speed.max(20.0) * dt;
        let accel = self.throttle * THRUST - DRAG * self.speed * self.speed - GRAVITY * self.pitch.sin();
        self.speed = (self.speed + accel * dt).max(0.0);
        let (fx, fy, fz) = self.forward();
        self.x += fx * self.speed * dt;
        self.y += (fy * self.speed - self.sink) * dt;
        self.z += fz * self.speed * dt;

        let ground = floor(self.x, self.z);
        if self.y <= ground {
            let down = self.sink - fy * self.speed;
            let hillside = (floor(self.x + hx * 4.0, self.z + hz * 4.0) - ground) / 4.0 > 0.3;
            let crash = !gentle && (down >= HARD_LANDING || self.bank.abs() >= 0.35 || hillside);
            *self = Self { y: ground, pitch: 0.0, bank: 0.0, sink: 0.0, on_ground: true, ..self.clone() };
            return crash;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / crate::TICK_HZ as f32;
    const FLAT: fn(f32, f32) -> f32 = |_, _| 800.0;

    fn fly(p: &mut Plane, s: Stick, seconds: f32, floor: fn(f32, f32) -> f32) -> (f32, f32) {
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for _ in 0..(seconds / DT) as usize {
            assert!(!p.step(s, DT, floor), "no crash");
            assert!(p.y >= floor(p.x, p.z) - 1e-3, "never under the ground");
            (lo, hi) = (lo.min(p.y), hi.max(p.y));
        }
        (lo, hi)
    }

    #[test]
    fn hands_off_at_cruise_it_flies_level_and_straight() {
        let mut p = Plane::flying(0.0, 920.0, 0.0, 0.0);
        let (lo, hi) = fly(&mut p, Stick::default(), 20.0, FLAT);
        assert!(lo > 915.0 && hi < 925.0, "holds height: {lo}..{hi}");
        assert!((p.speed - CRUISE).abs() < 2.0, "{}", p.speed);
        assert!(p.z < -900.0 && p.x.abs() < 1e-2, "heading 0 flies north: {} {}", p.x, p.z);
    }

    #[test]
    fn the_nose_climbs_and_dives_trading_speed() {
        let mut up = Plane::flying(0.0, 1000.0, 0.0, 0.0);
        fly(&mut up, Stick { pitch: 1.0, ..Default::default() }, 0.4, FLAT);
        fly(&mut up, Stick::default(), 5.0, FLAT);
        assert!(up.y > 1030.0 && up.speed < CRUISE, "climbs, slower: {} {}", up.y, up.speed);
        let mut down = Plane::flying(0.0, 1000.0, 0.0, 0.0);
        fly(&mut down, Stick { pitch: -1.0, ..Default::default() }, 0.4, FLAT);
        fly(&mut down, Stick::default(), 5.0, FLAT);
        assert!(down.y < 970.0 && down.speed > CRUISE, "dives, faster: {} {}", down.y, down.speed);
    }

    #[test]
    fn too_slow_it_stalls_drops_its_nose_and_sinks() {
        let mut p = Plane::flying(0.0, 1500.0, 0.0, 0.0);
        fly(&mut p, Stick { throttle: -1.0, pitch: 1.0, ..Default::default() }, 1.0, FLAT);
        fly(&mut p, Stick { throttle: -1.0, ..Default::default() }, 12.0, FLAT);
        let (sink, nose) = (p.sink, p.pitch);
        assert!(sink > 2.0 || p.speed > STALL, "it either sinks or has dived back to speed");
        assert!(nose < 0.3, "the nose has dropped: {nose}");
        assert!(p.y < 1490.0, "{}", p.y);
    }

    #[test]
    fn banking_turns_and_letting_go_levels_the_wings() {
        let mut p = Plane::flying(0.0, 1000.0, 0.0, 0.0);
        fly(&mut p, Stick { roll: 1.0, ..Default::default() }, 3.0, FLAT);
        assert!(p.bank > 0.8 && p.heading > 0.5, "banked left and turning left: {} {}", p.bank, p.heading);
        let (lo, _) = fly(&mut p, Stick { roll: -1.0, ..Default::default() }, 1.5, FLAT);
        fly(&mut p, Stick::default(), 1.5, FLAT);
        assert!(p.bank.abs() < 1e-3, "{}", p.bank);
        assert!(lo > 990.0, "a turn at cruise speed holds its height: {lo}");
    }

    #[test]
    fn diving_into_the_ground_is_a_crash_and_a_gentle_touch_is_a_landing() {
        let mut p = Plane::flying(0.0, 830.0, 0.0, 0.0);
        fly(&mut p, Stick { pitch: -1.0, ..Default::default() }, 0.6, FLAT);
        let crashed = (0..(4.0 / DT) as usize).any(|_| p.step(Stick::default(), DT, FLAT));
        assert!(crashed && p.on_ground && (p.y - 800.0).abs() < 1e-3, "reported, left on the ground: {}", p.y);
        let mut gentle = Plane::flying(0.0, 801.0, 0.0, 0.0);
        let crashed = (0..(4.0 / DT) as usize).any(|_| gentle.step(Stick { throttle: -1.0, pitch: -0.05, ..Default::default() }, DT, FLAT));
        assert!(!crashed && gentle.on_ground, "a low, flat touch just lands");
    }

    #[test]
    fn parked_at_idle_it_holds_still_on_a_sloping_runway() {
        let slope: fn(f32, f32) -> f32 = |_, z| 800.0 + z * 0.05; // 5 %, downhill to the north
        let mut p = Plane::parked(0.0, 800.0, 0.0, 0.0);
        fly(&mut p, Stick::default(), 10.0, slope);
        assert!(p.speed == 0.0 && p.z.abs() < 1e-3, "{} {}", p.speed, p.z);
    }

    #[test]
    fn it_takes_off_from_the_ground_and_climbs_away() {
        let mut p = Plane::parked(0.0, 800.0, 0.0, 0.0);
        fly(&mut p, Stick { throttle: 1.0, ..Default::default() }, 3.0, FLAT);
        assert!(p.on_ground && p.speed > 5.0, "rolls: {}", p.speed);
        fly(&mut p, Stick::default(), 6.0, FLAT);
        assert!(p.on_ground && p.speed > STALL, "fast enough to fly: {}", p.speed);
        fly(&mut p, Stick { pitch: 1.0, ..Default::default() }, 0.6, FLAT);
        fly(&mut p, Stick::default(), 8.0, FLAT);
        assert!(!p.on_ground && p.y > 830.0, "airborne and climbing: {}", p.y);
    }

    #[test]
    fn left_alone_in_the_air_it_glides_down_lands_and_stops() {
        let hills: fn(f32, f32) -> f32 = |x, z| 800.0 + (x * 0.01).sin() * 20.0 + (z * 0.013).cos() * 15.0;
        let mut p = Plane::flying(0.0, 960.0, 0.0, 0.7);
        let mut highest = p.y;
        for _ in 0..(120.0 / DT) as usize {
            p.glide(DT, hills);
            assert!(p.y >= hills(p.x, p.z) - 1e-3 && p.y <= highest + 0.5, "only ever goes down");
            highest = p.y.min(highest).max(hills(p.x, p.z));
        }
        assert!(p.on_ground && p.speed == 0.0, "at rest: {} {}", p.on_ground, p.speed);
    }

    #[test]
    fn the_same_flight_repeats_exactly() {
        let script = [Stick { throttle: 1.0, pitch: 0.3, roll: 0.5 }, Stick { throttle: -0.5, pitch: -0.4, roll: -1.0 }];
        let run = || {
            let mut p = Plane::flying(0.0, 900.0, 0.0, 0.3);
            for k in 0..1200 {
                let _ = p.step(script[(k / 150) % 2], DT, FLAT);
            }
            p
        };
        assert_eq!(run(), run());
    }
}
