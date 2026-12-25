//! Paragliding off Sarangkot: the wing's handling from the run down the launch to the flare, the air it flies in
//! (wind up the real slopes, thermals over sunny ground), and the local pilot who flies a tandem.
//!
//! A gentle beginner's wing: it flies itself at trim, never stalls or collapses, and every landing is a landing.
//! Units as in AGENTS.md; headings are radians, 0 north (-z), growing to the left.

use std::f32::consts::TAU;

use crate::seed::hash;
use crate::shape::P;

/// Airspeeds, m/s: brakes full on, hands up, and full speed bar.
pub const SLOW: f32 = 6.2;
pub const TRIM: f32 = 10.4;
pub const FAST: f32 = 14.5;
/// How far the wing banks at full weight shift and brake, radians.
pub const BANK: f32 = 0.62;
/// Seconds of running for the wing to come up overhead, and the ground speed (m/s) that lifts the feet.
pub const RISE: f32 = 2.6;
pub const LIFT_OFF: f32 = 6.0;
const G: f32 = 9.81;

/// Where people fly here, in the ground's metres (content/paragliding.json).
#[derive(Clone, Debug, Default)]
pub struct Site {
    /// The launch, and the heading that runs down it.
    pub launch: P,
    pub heading: f32,
    /// The middle of the landing target.
    pub target: P,
    /// Which way the breeze blows, m/s.
    pub wind: P,
    /// A place over the lake every tandem passes, for the view.
    pub lookout: P,
    /// Thermals the local pilots count on; the first is the one off the launch.
    pub house: Vec<P>,
}

// ---- The air ---------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thermal {
    pub at: P,
    pub radius: f32,
    /// How fast the air rises in its core, m/s.
    pub strength: f32,
    phase: f32,
}

/// Thermals fade out toward this height above sea level: the cloud base of a clear autumn afternoon.
pub const CLOUD_BASE: f32 = 2_450.0;
/// Thermals lean downwind by this many seconds of wind per metre of height.
const LEAN: f32 = 0.1;
/// One thermal, at most, per square this big.
const CELL: f32 = 800.0;

#[derive(Clone, Debug, Default)]
pub struct Air {
    pub wind: P,
    pub thermals: Vec<Thermal>,
}

/// Rise per metre along x and z, over a wing's idea of a slope rather than a single terrace.
fn slope(p: P, floor: &impl Fn(f32, f32) -> f32) -> P {
    const D: f32 = 50.0;
    [(floor(p[0] + D, p[1]) - floor(p[0] - D, p[1])) / (2.0 * D), (floor(p[0], p[1] + D) - floor(p[0], p[1] - D)) / (2.0 * D)]
}

impl Air {
    /// The site's house thermals, and seeded ones over the `size` metres of ground: where it faces the sun (`sun`
    /// points toward it), is not water, and leaves the air calm round the landing.
    pub fn new(site: &Site, size: P, sun: [f32; 3], seed: i32, wet: impl Fn(P) -> bool, floor: impl Fn(f32, f32) -> f32) -> Self {
        let mut thermals: Vec<Thermal> = site.house.iter().map(|&at| Thermal { at, radius: 105.0, strength: 3.4, phase: 0.0 }).collect();
        for j in 0..(size[1] / CELL) as i32 {
            for i in 0..(size[0] / CELL) as i32 {
                let h = |k: i32| hash(i * 97 + j, k, seed);
                let at = [(i as f32 + 0.15 + 0.7 * h(1)) * CELL, (j as f32 + 0.15 + 0.7 * h(2)) * CELL];
                if wet(at) || thermals.iter().any(|t| (t.at[0] - at[0]).hypot(t.at[1] - at[1]) < 450.0) || (site.target[0] - at[0]).hypot(site.target[1] - at[1]) < 650.0 {
                    continue;
                }
                let s = slope(at, &floor);
                let sunny = (sun[1] - s[0] * sun[0] - s[1] * sun[2]) / (1.0 + s[0] * s[0] + s[1] * s[1]).sqrt();
                if h(3) < 0.25 + sunny {
                    thermals.push(Thermal { at, radius: 70.0 + 40.0 * h(4), strength: 2.3 + 1.4 * h(5), phase: h(6) * TAU });
                }
            }
        }
        Self { wind: site.wind, thermals }
    }

    /// Where a thermal's core stands `above` metres over the ground: leaning downwind.
    pub fn core(&self, t: &Thermal, above: f32) -> P {
        [t.at[0] + self.wind[0] * above * LEAN, t.at[1] + self.wind[1] * above * LEAN]
    }

    /// How fast the air at `p` rises, m/s, at time `t`: the breeze pushed up a slope (or down behind it), thermals,
    /// and the slow sink between them.
    pub fn lift(&self, p: [f32; 3], t: f32, floor: &impl Fn(f32, f32) -> f32) -> f32 {
        let above = (p[1] - floor(p[0], p[2])).max(0.0);
        let s = slope([p[0], p[2]], floor);
        // Sun-warmed slopes draw the breeze up them: more than the wind alone would.
        let ridge = ((self.wind[0] * s[0] + self.wind[1] * s[1]) * 1.5).clamp(-0.6, 2.0) * (-above / 130.0).exp();
        let mut warm: f32 = 0.0;
        for th in &self.thermals {
            let c = self.core(th, above);
            let d = (p[0] - c[0]).hypot(p[2] - c[1]) / th.radius;
            if d < 2.5 {
                let pulse = 0.88 + 0.12 * (t * 0.11 + th.phase).sin();
                warm = warm.max(th.strength * pulse * (-d * d).exp());
            }
        }
        let grown = (above / 60.0).min(1.0) * ((CLOUD_BASE - p[1]) / 250.0).clamp(0.0, 1.0);
        ridge + warm * grown - 0.12
    }

    /// The thermal nearest `p`, if there are any.
    pub fn nearest(&self, p: P) -> Option<&Thermal> {
        self.thermals.iter().min_by(|a, b| (a.at[0] - p[0]).hypot(a.at[1] - p[1]).total_cmp(&(b.at[0] - p[0]).hypot(b.at[1] - p[1])))
    }
}

// ---- The wing --------------------------------------------------------------------------------------------------

/// What the pilot's hands and feet do.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stick {
    /// Weight shift and one brake: 1 left, -1 right.
    pub turn: f32,
    /// Both brakes, 0 hands up to 1 all the way down: slows the wing, and flares it to land.
    pub brake: f32,
    /// The speed bar; on the ground, running. Turning hard on it winds into a spiral, the quick way down.
    pub bar: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    /// On the launch, the wing laid out behind or coming up.
    #[default]
    Launch,
    Air,
    /// Landed, the wing coming down.
    Down,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Airborne,
    /// Feet on the ground, coming down at this many m/s against it.
    Landed(f32),
}

#[derive(Clone, Debug, Default)]
pub struct Wing {
    /// The pilot's feet on the ground, or the same point of them in the air.
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub heading: f32,
    pub phase: Phase,
    /// How far the wing is up: 0 laid on the ground behind, 1 overhead.
    pub up: f32,
    /// Airspeed, and the feet's speed on the ground.
    pub speed: f32,
    pub pace: f32,
    /// Metres per second up.
    pub climb: f32,
    /// The pendulum: banked (positive left) and pitched (positive nose up), and how fast each swings.
    pub bank: f32,
    bank_rate: f32,
    pub pitch: f32,
    pitch_rate: f32,
    /// The brakes as pulled, left and right, 0..1; and the bar.
    pub brakes: [f32; 2],
    pub bar: f32,
    /// Seconds in the air; seconds since landing.
    pub flown: f32,
    pub since: f32,
    /// Height of the take-off, and the highest point since.
    pub from: f32,
    pub top: f32,
}

/// How fast a wing at airspeed `v` sinks in still air, m/s.
pub fn sink(v: f32) -> f32 {
    let d = v - 9.0;
    0.98 + d * d * if d > 0.0 { 0.028 } else { 0.095 }
}

fn toward(v: f32, to: f32, step: f32) -> f32 {
    v + (to - v).clamp(-step, step)
}

impl Wing {
    /// Standing at the launch with the wing laid out behind.
    pub fn new(site: &Site, floor: impl Fn(f32, f32) -> f32) -> Self {
        let [x, z] = site.launch;
        let y = floor(x, z);
        Self { x, y, z, heading: site.heading, from: y, top: y, ..Self::default() }
    }

    pub fn forward(&self) -> P {
        [-self.heading.sin(), -self.heading.cos()]
    }

    /// The highest this flight has been over its take-off, metres.
    pub fn gained(&self) -> f32 {
        (self.top - self.from).max(0.0)
    }

    /// Speed over the ground, m/s.
    pub fn over_ground(&self, wind: P) -> f32 {
        if self.phase != Phase::Air {
            return self.pace;
        }
        let f = self.forward();
        (f[0] * self.speed + wind[0]).hypot(f[1] * self.speed + wind[1])
    }

    /// One fixed tick of `dt` seconds in air that moves with `wind` and rises at `lift` m/s here.
    pub fn step(&mut self, c: Stick, dt: f32, wind: P, lift: f32, floor: impl Fn(f32, f32) -> f32) -> Option<Event> {
        let (turn, brake, bar) = (c.turn.clamp(-1.0, 1.0), c.brake.clamp(0.0, 1.0), c.bar.clamp(0.0, 1.0));
        for (k, side) in [1.0, -1.0].into_iter().enumerate() {
            let want = (brake + 0.45 * (turn * side).max(0.0)).min(1.0);
            self.brakes[k] = toward(self.brakes[k], want, dt * if want > self.brakes[k] { 1.9 } else { 2.6 });
        }
        self.bar = toward(self.bar, if self.phase == Phase::Air { bar } else { 0.0 }, dt * 1.2);
        let f = self.forward();
        let mut out = None;
        match self.phase {
            Phase::Launch | Phase::Down => {
                let run = self.phase == Phase::Launch && bar > 0.0;
                self.up = if run { (self.up + dt / RISE).min(1.0) } else { (self.up - dt / 1.7).max(0.0) };
                // A few leaning steps against the wing while it rises, then a real run once it carries.
                let want = if !run { 0.0 } else if self.up < 0.75 { 1.3 } else { 7.5 };
                self.pace = toward(self.pace, want, dt * if want > self.pace { 2.6 } else { 4.5 });
                self.heading += turn * 0.5 * dt;
                self.x += f[0] * self.pace * dt;
                self.z += f[1] * self.pace * dt;
                let y = floor(self.x, self.z);
                self.climb = (y - self.y) / dt;
                self.y = y;
                self.settle(0.0, 0.0, dt);
                self.since += dt;
                if self.pace >= LIFT_OFF && self.up >= 1.0 {
                    self.phase = Phase::Air;
                    self.speed = (self.pace - wind[0] * f[0] - wind[1] * f[1]).max(SLOW);
                    self.climb = self.climb.clamp(-3.0, 0.0);
                    (self.from, self.top, self.flown) = (y, y, 0.0);
                    out = Some(Event::Airborne);
                }
            }
            Phase::Air => {
                let both = self.brakes[0].min(self.brakes[1]);
                let want = TRIM + (FAST - TRIM) * self.bar - (TRIM + (FAST - TRIM) * self.bar - SLOW) * both.powf(1.2);
                let gain = (want - self.speed) / 0.9;
                self.speed += gain * dt;
                let spiral = turn.abs() * self.bar;
                self.settle(turn * (BANK + 0.3 * spiral), -gain * 0.05, dt);
                self.heading += G * self.bank.tan() / self.speed.max(8.0) * 0.9 * dt;
                // Slowing down trades speed for height, which is what a flare is; letting go gives it back.
                let zoom = (-self.speed * gain / G * 0.4).clamp(-2.5, 2.2);
                let want = zoom + lift - sink(self.speed) / self.bank.cos().powf(1.5 + 0.7 * spiral);
                self.climb += (want - self.climb) * (dt / 0.45).min(1.0);
                self.x += (f[0] * self.speed + wind[0]) * dt;
                self.z += (f[1] * self.speed + wind[1]) * dt;
                let ground = floor(self.x, self.z);
                let was = floor(self.x - (f[0] * self.speed + wind[0]) * dt, self.z - (f[1] * self.speed + wind[1]) * dt);
                self.y += self.climb * dt;
                self.flown += dt;
                self.top = self.top.max(self.y);
                if self.y <= ground {
                    self.y = ground;
                    if self.flown > 1.5 {
                        self.phase = Phase::Down;
                        self.pace = self.over_ground(wind).min(7.0);
                        self.since = 0.0;
                        out = Some(Event::Landed(((ground - was) / dt - self.climb).max(0.0)));
                    }
                }
            }
        }
        out
    }

    /// The pilot swings under the wing toward this bank and pitch, a little past it and back.
    fn settle(&mut self, bank: f32, pitch: f32, dt: f32) {
        self.bank_rate += (1.9 * 1.9 * (bank - self.bank) - 2.0 * 0.42 * 1.9 * self.bank_rate) * dt;
        self.bank += self.bank_rate * dt;
        self.pitch_rate += (2.3 * 2.3 * (pitch - self.pitch) - 2.0 * 0.3 * 2.3 * self.pitch_rate) * dt;
        self.pitch += self.pitch_rate * dt;
    }
}

// ---- The local pilot -------------------------------------------------------------------------------------------

/// A tandem flight: off the launch, round in the house thermal, out over the lake for the view, and down onto the
/// target.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tandem {
    leg: u8,
    since: f32,
}

const CLIMBING: u8 = 1;
const VIEW: u8 = 2;
const HOLD: u8 = 3;
const FINAL: u8 = 4;
/// Finals start this far downwind of the target, and this high over it.
const OUT: f32 = 240.0;
const HIGH: f32 = 46.0;

impl Tandem {
    /// Straight to the end: the caller has put the wing at `entry`.
    pub fn skip(&mut self) {
        *self = Self { leg: HOLD, since: 0.0 };
    }

    /// On from the climb: over the lake for the view, then down.
    pub fn out(&mut self) {
        *self = Self { leg: VIEW, since: 0.0 };
    }

    /// Where finals start, on the ground: downwind of the target.
    pub fn entry(site: &Site) -> P {
        let l = site.wind[0].hypot(site.wind[1]).max(0.1);
        [site.target[0] + site.wind[0] / l * OUT, site.target[1] + site.wind[1] / l * OUT]
    }

    pub fn fly(&mut self, w: &Wing, site: &Site, air: &Air, dt: f32, floor: impl Fn(f32, f32) -> f32) -> Stick {
        self.since += dt;
        let above = w.y - floor(w.x, w.z);
        let over = w.y - floor(site.target[0], site.target[1]);
        let far = |p: P| (p[0] - w.x).hypot(p[1] - w.z);
        let (leg, yes) = match self.leg {
            CLIMBING => (VIEW, self.since > 100.0 || w.gained() > 160.0),
            VIEW => (HOLD, far(site.lookout) < 90.0 || over < 200.0),
            HOLD => (FINAL, over < HIGH + (far(site.target) - OUT) / 6.0),
            FINAL => (FINAL, false),
            _ => (CLIMBING, w.phase == Phase::Air && above > 22.0),
        };
        if yes {
            *self = Self { leg, since: 0.0 };
        }
        let head = |to: P| {
            let d = [to[0] - w.x, to[1] - w.z];
            // Aim off for the drift.
            let k = d[0].hypot(d[1]).max(1.0) / TRIM;
            let off = (-(d[0] - air.wind[0] * k)).atan2(-(d[1] - air.wind[1] * k)) - w.heading;
            (off.sin().atan2(off.cos()) * 1.5).clamp(-0.85, 0.85)
        };
        // Round `c`, turning left, about `r` metres out.
        let circle = |c: P, r: f32| {
            let out = [w.x - c[0], w.z - c[1]];
            let d = out[0].hypot(out[1]).max(1.0);
            if d > r * 2.5 {
                return head(c);
            }
            let k = ((d - r) / r).clamp(-1.0, 1.0);
            // Counter-clockwise from above: the tangent, turned in when too far out.
            let t = [out[1] / d - out[0] / d * k, -out[0] / d - out[1] / d * k];
            let off = (-t[0]).atan2(-t[1]) - w.heading;
            (0.4 + off.sin().atan2(off.cos()) * 1.1).clamp(-0.3, 0.9)
        };
        match self.leg {
            CLIMBING => match air.thermals.first() {
                Some(t) => Stick { turn: circle(air.core(t, above), 34.0), ..Stick::default() },
                None => Stick::default(),
            },
            VIEW => Stick { turn: head(site.lookout), bar: 0.7, ..Stick::default() },
            HOLD => {
                // High over the landing: spiral down, as they do to end a ride; then easy circles.
                let turn = circle(Self::entry(site), 45.0);
                let spin = over > 170.0 && far(Self::entry(site)) < 90.0;
                Stick { turn: if spin { 1.0 } else { turn }, brake: 0.0, bar: if spin { 1.0 } else { 0.0 } }
            }
            FINAL => {
                let d = far(site.target);
                let f = w.forward();
                let ahead = d > 60.0 || (site.target[0] - w.x) * f[0] + (site.target[1] - w.z) * f[1] > 0.0;
                let ratio = if ahead { d / over.max(0.5) } else { 0.0 };
                let brake = if above < 2.2 { 1.0 } else { ((6.8 - ratio) / 2.6).clamp(0.0, 0.75) };
                Stick { turn: if ahead && above > 3.0 { head(site.target) } else { 0.0 }, brake, bar: 0.0 }
            }
            _ => Stick { bar: if w.phase == Phase::Launch { 1.0 } else { 0.0 }, ..Stick::default() },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;
    /// A hillside 650 m high falling to the south at 24°, then a flat valley with the target in it.
    fn hill(_x: f32, z: f32) -> f32 {
        800.0 + ((2_460.0 - z) * 0.45).clamp(0.0, 700.0)
    }

    fn site() -> Site {
        Site { launch: [1_000.0, 1_020.0], heading: std::f32::consts::PI, target: [1_100.0, 3_900.0], wind: [0.4, -2.3], lookout: [700.0, 3_300.0], house: vec![[1_050.0, 1_450.0]] }
    }

    fn air() -> Air {
        Air::new(&site(), [5_000.0, 5_000.0], [-0.6, 0.5, 0.6], 7, |_| false, hill)
    }

    fn launched() -> Wing {
        let mut w = Wing::new(&site(), hill);
        for _ in 0..60 * 12 {
            if w.step(Stick { bar: 1.0, ..Stick::default() }, DT, site().wind, 0.0, hill) == Some(Event::Airborne) {
                return w;
            }
        }
        panic!("never left the ground");
    }

    /// Still air a long way up, for measuring.
    fn cruise(c: Stick, seconds: f32) -> Wing {
        let mut w = Wing { y: 3_000.0, phase: Phase::Air, up: 1.0, speed: TRIM, ..Wing::default() };
        for _ in 0..(seconds * 60.0) as usize {
            w.step(c, DT, [0.0, 0.0], 0.0, |_, _| 0.0);
        }
        w
    }

    #[test]
    fn the_wing_comes_up_then_the_feet_leave_the_ground() {
        let mut w = Wing::new(&site(), hill);
        w.step(Stick::default(), DT, site().wind, 0.0, hill);
        assert_eq!((w.up, w.pace), (0.0, 0.0), "nothing happens until you run");
        let w = launched();
        assert!(w.z > 1_025.0 && w.z < 1_060.0, "a short run: {}", w.z);
        // Two seconds on there is air under the feet.
        let mut w = w;
        for _ in 0..150 {
            w.step(Stick::default(), DT, site().wind, 0.0, hill);
        }
        assert_eq!(w.phase, Phase::Air);
        assert!(w.y - hill(w.x, w.z) > 2.0, "{}", w.y - hill(w.x, w.z));
    }

    #[test]
    fn letting_go_before_the_run_lays_the_wing_down_again() {
        let mut w = Wing::new(&site(), hill);
        for _ in 0..90 {
            w.step(Stick { bar: 1.0, ..Stick::default() }, DT, site().wind, 0.0, hill);
        }
        assert!(w.up > 0.5);
        for _ in 0..120 {
            w.step(Stick::default(), DT, site().wind, 0.0, hill);
        }
        assert_eq!((w.up, w.pace, w.phase), (0.0, 0.0, Phase::Launch));
    }

    #[test]
    fn glides_about_nine_to_one_faster_on_the_bar_slower_on_the_brakes() {
        let ratio = |w: &Wing| w.speed / -w.climb;
        let (trim, bar, brake) = (cruise(Stick::default(), 20.0), cruise(Stick { bar: 1.0, ..Stick::default() }, 20.0), cruise(Stick { brake: 1.0, ..Stick::default() }, 20.0));
        assert!((8.5..10.5).contains(&ratio(&trim)), "{}", ratio(&trim));
        assert!((bar.speed - FAST).abs() < 0.1 && bar.climb < trim.climb - 0.5);
        assert!((brake.speed - SLOW).abs() < 0.1 && ratio(&brake) < 5.0);
    }

    #[test]
    fn turns_swing_past_the_bank_and_settle() {
        let turn = Stick { turn: 1.0, ..Stick::default() };
        let (mut w, mut most) = (cruise(Stick::default(), 5.0), 0.0f32);
        for _ in 0..600 {
            w.step(turn, DT, [0.0, 0.0], 0.0, |_, _| 0.0);
            most = most.max(w.bank);
        }
        assert!(w.heading > 1.0, "left is left");
        assert!(most > BANK * 1.1 && most < 1.0, "swings past: {most}");
        assert!((w.bank - BANK).abs() < 0.03);
        assert!(w.climb < -1.2, "turning costs height");
    }

    #[test]
    fn a_flare_stops_the_sink_for_a_moment() {
        let mut w = cruise(Stick::default(), 10.0);
        let mut best = f32::MIN;
        for _ in 0..120 {
            w.step(Stick { brake: 1.0, ..Stick::default() }, DT, [0.0, 0.0], 0.0, |_, _| 0.0);
            best = best.max(w.climb);
        }
        assert!((-0.3..1.5).contains(&best), "{best}");
    }

    #[test]
    fn thermals_climb_slopes_lift_and_the_seed_repeats() {
        let a = air();
        assert_eq!(a.thermals, air().thermals);
        assert!(a.thermals.len() > 5);
        let t = a.thermals[0];
        let c = a.core(&t, 200.0);
        let y = hill(c[0], c[1]) + 200.0;
        assert!(a.lift([c[0], y, c[1]], 3.0, &hill) > 2.0, "strong enough to climb in");
        assert!(a.lift([c[0], CLOUD_BASE + 10.0, c[1]], 3.0, &hill) < 0.0, "nothing over the cloud base");
        // Breeze up the slope near it, away from any thermal.
        let p = (0..200).map(|k| [k as f32 * 25.0, 1_900.0]).find(|p| a.thermals.iter().all(|t| (t.at[0] - p[0]).hypot(t.at[1] - p[1]) > 280.0)).unwrap();
        assert!(a.lift([p[0], hill(p[0], p[1]) + 20.0, p[1]], 0.0, &hill) > 0.8);
    }

    #[test]
    fn the_local_pilot_takes_off_climbs_and_lands_on_the_target() {
        let (site, air) = (site(), air());
        let (mut w, mut pilot) = (Wing::new(&site, hill), Tandem::default());
        let mut t = 0.0;
        while w.phase != Phase::Down {
            let c = pilot.fly(&w, &site, &air, DT, hill);
            let lift = if w.phase == Phase::Air { air.lift([w.x, w.y, w.z], t, &hill) } else { 0.0 };
            if let Some(Event::Landed(hit)) = w.step(c, DT, air.wind, lift, hill) {
                assert!(hit < 2.5, "softly: {hit}");
            }
            t += DT;
            assert!(t < 900.0, "still up at {:?}, {} {} {}", pilot, w.x, w.y, w.z);
        }
        assert!(t > 120.0 && w.gained() > 40.0, "a real flight: {t} s, {} m", w.gained());
        let off = (w.x - site.target[0]).hypot(w.z - site.target[1]);
        assert!(off < 25.0, "{off} m from the target");
    }
}
