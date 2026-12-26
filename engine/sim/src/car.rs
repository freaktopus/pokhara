//! The player's car, a small front-wheel-drive hatchback.
//!
//! Each wheel has its own spring; each axle has its own grip, shared between pulling or braking and turning, and as
//! much of it as the weight that braking, power and the road leave there. So it dives, leans out of a turn, runs wide
//! when asked for too much and swings its tail out on the handbrake. What keeps it easy on two arrow keys is the
//! driver's hands: they turn the wheel no further than the tyres can use at this speed, and steer into a slide by
//! themselves, so letting go always straightens it out. The brakes never lock a wheel; only the handbrake does.

use crate::motor::{self, Motor, ease, smooth};
use crate::scooter::Controls;
use crate::shape::P;
use crate::spring::{Corner, Spring};
use crate::surface::Under;
use crate::terrain::Heightfield;

pub const TOP_SPEED: f32 = 25.0; // m/s, 90 km/h
pub const REVERSE_SPEED: f32 = 5.0;
/// The axles before and behind the middle that `x` and `z` mark, and the wheels to each side of it, as the model has
/// them (`saptara_rides::four`).
const AXLE: f32 = 1.18;
const SIDE: f32 = 0.64;
pub const WHEELBASE: f32 = 2.0 * AXLE;
/// With its driver, kilos.
const MASS: f32 = 1_000.0;
/// The share of the weight on the front wheels standing still, and so how far the weight sits from each axle.
const NOSE: f32 = 0.58;
const TO_FRONT: f32 = WHEELBASE * (1.0 - NOSE);
const TO_REAR: f32 = WHEELBASE * NOSE;
/// How high the weight sits, against the wheelbase and against the track: what braking and turning throw across.
const TALL: f32 = 0.5 / WHEELBASE;
const TIPPY: f32 = 0.5 / (2.0 * SIDE);
/// The share of a turn's throw that the springs feel; the anti-roll bar holds the rest.
const ROLLS: f32 = 0.45;
/// How it resists being turned, against its weight, m².
const SWING: f32 = 1.45;
const FRONT: Spring = Spring { rate: 8.8, damping: 0.4, travel: 0.085 };
const REAR: Spring = Spring { rate: 9.4, damping: 0.4, travel: 0.085 };

const GRAVITY: f32 = 9.81;
/// Air drag, 1/m.
const AIR: f32 = 0.0004;
/// What the pedal asks for pressed to the floor, m/s², and the share of its grip a braked or driven tyre may use.
const PEDAL: f32 = 9.4;
const NERVE: f32 = 0.93;
/// The rear tyres hold a little more than the front, so it runs wide before it spins; a locked one holds less.
const PLANTED: f32 = 1.12;
const LOCKED: f32 = 0.62;
/// Seconds the brake is held at a stand before it backs up.
const BEFORE_REVERSE: f32 = 0.3;
pub const MAX_STEER: f32 = 0.6; // rad at the front wheels, full lock
/// How far the car may point off its way before the driver's hands catch it, radians.
const CATCH: f32 = 0.1;
/// How far the tail comes round before the driver holds it there, radians.
const ROUND: f32 = 0.55;

#[derive(Clone, Debug, PartialEq)]
pub struct Car {
    pub x: f32,
    /// The height the body rides at: the ground under it, less what the springs give.
    pub y: f32,
    pub z: f32,
    /// Radians; 0 faces north (-z), positive turns left.
    pub heading: f32,
    /// Metres per second along the heading, negative when reversing, and sideways, positive to the left.
    pub speed: f32,
    pub slide: f32,
    /// How fast it turns, rad/s.
    pub yaw: f32,
    /// The front wheels' angle, radians, positive left.
    pub steer: f32,
    /// The body on its springs against the ground under the wheels, radians: nose up, and leaning left (it leans out
    /// of a turn).
    pub pitch: f32,
    pub roll: f32,
    /// Front left, front right, rear left, rear right.
    pub wheels: [Corner; 4],
    /// How far the front and the rear wheels have rolled, metres.
    pub rolled: [f32; 2],
    /// 0..1, how far the tyres are past their grip.
    pub slip: f32,
    /// Seconds since the last wheel left the ground; 0 on it.
    pub aloft: f32,
    /// How hard it came down from a jump this tick, m/s; else 0.
    pub landed: f32,
    /// How deep in the lake it stands, metres.
    pub depth: f32,
    /// The brakes as the pads have them, 0..1.
    pub brake: f32,
    pub motor: Motor,
    /// The handbrake, the steering wheel (-1..=1) and how fast the front tyres' tread runs, m/s.
    hand: f32,
    wheel: f32,
    tread: f32,
    still: f32,
    /// The last tick's acceleration forward and to the left, m/s².
    accel: [f32; 2],
}

/// The share of its grip a tyre gives running `s` times the angle off its way where it holds best.
fn bite(s: f32) -> f32 {
    let a = s.abs();
    (if a < 1.0 { 1.5 * a - 0.5 * a * a * a } else { 1.0 - 0.14 * smooth((a - 1.0) / 4.0) }).copysign(s)
}

/// The angle off its way where a tyre holds best, radians: looser ground gives more before it holds.
fn best(grip: f32) -> f32 {
    0.11 + 0.12 * (1.0 - grip).clamp(0.0, 1.0)
}

fn left_of(hold: f32, used: f32) -> f32 {
    (hold * hold - used * used).max(0.0).sqrt()
}

impl Car {
    pub fn new(x: f32, z: f32, heading: f32, ground: &Heightfield) -> Self {
        let mut c = Self {
            x,
            y: 0.0,
            z,
            heading,
            speed: 0.0,
            slide: 0.0,
            yaw: 0.0,
            steer: 0.0,
            pitch: 0.0,
            roll: 0.0,
            wheels: [Corner::default(); 4],
            rolled: [0.0; 2],
            slip: 0.0,
            aloft: 0.0,
            landed: 0.0,
            depth: 0.0,
            brake: 0.0,
            motor: Motor::idling(&motor::HATCHBACK),
            hand: 0.0,
            wheel: 0.0,
            tread: 0.0,
            still: 1.0,
            accel: [0.0; 2],
        };
        c.wheels = c.corners().map(|p| Corner::resting(ground.height_at(p[0], p[1])));
        c.settle();
        c
    }

    /// The direction it points on the ground plane, as (x, z).
    pub fn forward(&self) -> (f32, f32) {
        (-self.heading.sin(), -self.heading.cos())
    }

    /// Stands it on paving `lift` metres above the ground.
    pub fn raise(&mut self, lift: f32) {
        for w in &mut self.wheels {
            (w.over, w.wheel, w.body) = (w.over + lift, w.wheel + lift, w.body + lift);
        }
        self.settle();
    }

    /// Leaves it standing, its springs at rest.
    pub fn park(&mut self) {
        (self.speed, self.slip, self.brake, self.hand, self.accel) = (0.0, 0.0, 0.0, 0.0, [0.0; 2]);
        self.straighten();
        for w in &mut self.wheels {
            *w = Corner { over: w.over, ..Corner::resting(w.wheel) };
        }
        self.settle();
    }

    /// Another vehicle ran into it, or it into one: now it is at `at`, going `vel` over the ground and turning at `spin`.
    pub fn knocked(&mut self, at: P, vel: P, spin: f32) {
        let (fx, fz) = self.forward();
        (self.x, self.z) = (at[0], at[1]);
        (self.speed, self.slide, self.yaw) = (vel[0] * fx + vel[1] * fz, vel[0] * fz - vel[1] * fx, spin.clamp(-4.0, 4.0));
    }

    /// Ends a slide: a wall took it.
    pub fn straighten(&mut self) {
        (self.slide, self.yaw) = (0.0, 0.0);
    }

    /// How far to the left of where they point its rear wheels are going, radians: its tail is out to the other side.
    pub fn drift(&self) -> f32 {
        if self.speed > 2.0 { (self.slide - self.yaw * TO_REAR).atan2(self.speed) } else { 0.0 }
    }

    /// The ground the tyres' feet stand on: its height under the middle, how it climbs ahead and to the right, radians,
    /// and how much higher than that the front left and rear right stand (and the other two lower), metres.
    pub fn feet(&self) -> (f32, f32, f32, f32) {
        let foot = |k: usize| self.wheels[k].body + self.wheels[k].dip(if k < 2 { &FRONT } else { &REAR });
        let [fl, fr, rl, rr] = [foot(0), foot(1), foot(2), foot(3)];
        ((fl + fr + rl + rr) / 4.0, ((fl + fr - rl - rr) / (2.0 * WHEELBASE)).atan(), ((fr + rr - fl - rl) / (4.0 * SIDE)).atan(), (fl - fr - rl + rr) / 4.0)
    }

    /// Metres of air under the wheels.
    pub fn clearance(&self) -> f32 {
        (self.feet().0 - self.wheels.iter().map(|w| w.wheel).sum::<f32>() / 4.0).max(0.0)
    }

    fn corners(&self) -> [P; 4] {
        let (fx, fz) = self.forward();
        [(AXLE, SIDE), (AXLE, -SIDE), (-AXLE, SIDE), (-AXLE, -SIDE)].map(|(a, l)| [self.x + fx * a + fz * l, self.z + fz * a - fx * l])
    }

    /// The body's place from its four corners.
    fn settle(&mut self) {
        let [fl, fr, rl, rr] = self.wheels.map(|w| w.body);
        let (_, climb, tilt, _) = self.feet();
        self.y = (fl + fr + rl + rr) / 4.0;
        self.pitch = ((fl + fr - rl - rr) / (2.0 * WHEELBASE)).atan() - climb;
        self.roll = ((fr + rr - fl - rl) / (4.0 * SIDE)).atan() - tilt;
    }

    /// Advances one fixed tick of `dt` seconds over the ground `under` a point, with the handbrake at `hand` (0..=1). Pure: the same inputs always give the
    /// same result.
    pub fn step(&mut self, c: Controls, hand: f32, dt: f32, under: &impl Fn(P) -> Under) {
        let (gas, pedal) = (c.throttle.clamp(0.0, 1.0), c.brake.clamp(0.0, 1.0));
        let v = self.speed.hypot(self.slide);

        // The wheels and their springs.
        let u = self.corners().map(under);
        let [ahead, aside] = self.accel;
        let mut climbs = 0.0;
        for (k, (w, u)) in self.wheels.iter_mut().zip(&u).enumerate() {
            let (spring, share, throw) = if k < 2 { (FRONT, NOSE, -1.0) } else { (REAR, 1.0 - NOSE, 1.0) };
            let press = throw * ahead * TALL / share + if k % 2 == 0 { -1.0 } else { 1.0 } * 2.0 * aside * TIPPY * ROLLS;
            let step = w.step(&spring, u.ground, u.above, v * dt, press, dt) - 0.12 * v * dt;
            climbs += if w.load > 0.0 { step.max(0.0) * share / 2.0 } else { 0.0 };
        }
        self.settle();
        let load = |a: usize| (self.wheels[a].load + self.wheels[a + 1].load) / 2.0;
        let (nf, nr) = (load(0) * NOSE, load(2) * (1.0 - NOSE)); // shares of the whole weight
        let weight = nf + nr;
        self.landed = 0.0;
        if weight == 0.0 {
            self.aloft += dt;
        } else {
            if self.aloft > 0.12 {
                self.landed = self.wheels.iter().fold(0.0, |most: f32, w| most.max(-w.rise));
            }
            self.aloft = 0.0;
        }
        // What each axle can hold, in m/s² of the whole car.
        let hold = |a: usize, share: f32| GRAVITY * share / 2.0 * (u[a].grip * self.wheels[a].load + u[a + 1].grip * self.wheels[a + 1].load);
        let (hold_f, hold_r) = (hold(0, NOSE), PLANTED * hold(2, 1.0 - NOSE));
        let grip = u.iter().fold(1.0, |least: f32, u| least.min(u.grip));

        // The driver's hands: over to the side in a moment, back quicker; into a slide by themselves, though less so
        // with the handbrake pulled, which is asking for one.
        let fast = self.speed.abs();
        let quick = if c.steer * self.wheel < 0.0 || c.steer.abs() < self.wheel.abs() { 6.5 } else { 4.2 / (1.0 + fast / 22.0) };
        self.wheel += (c.steer.clamp(-1.0, 1.0) - self.wheel).clamp(-quick * dt, quick * dt);
        let limit = MAX_STEER.min((0.95 * GRAVITY * grip * WHEELBASE / (fast * fast).max(0.1)).atan() + 0.8 * best(grip));
        let drift = self.drift();
        let caught = (drift.abs() - CATCH).max(0.0).copysign(drift) * (1.0 - 0.6 * self.hand);
        self.steer = (self.wheel * limit + caught).clamp(-MAX_STEER, MAX_STEER);

        // The pedals and the engine, through the front wheels. The brake backs it up once it has stood a moment, and
        // the throttle brakes a car rolling back.
        let backing = pedal > 0.0 && gas == 0.0 && (self.speed < 0.0 || self.still > BEFORE_REVERSE);
        let rolling_back = gas > 0.0 && self.speed < -0.3;
        let press = if backing { 0.0 } else if rolling_back { gas } else { pedal };
        self.brake += (press - self.brake) * ease(dt, 16.0);
        self.hand += (hand - self.hand) * ease(dt, if hand > self.hand { 16.0 } else { 9.0 });
        let foot = if backing { pedal * (REVERSE_SPEED + self.speed).clamp(0.0, 1.0) } else if rolling_back { 0.0 } else { gas * ((TOP_SPEED - self.speed) / 1.2).clamp(0.0, 1.0) };
        let push = self.motor.step(&motor::HATCHBACK, foot, backing, self.tread, dt) / MASS;
        let push = if backing { -push } else if self.speed < 0.0 && push < 0.0 { 0.0 } else { push };
        let stop = |n: f32, hold: f32| (self.brake * PEDAL * n / weight.max(0.01)).min(NERVE * hold);
        let (stop_f, stop_r) = (stop(nf, hold_f), stop(nr, 0.65 * hold_r));

        // Each axle's own way over the ground, and how far off it the tyres point.
        let (sin, cos) = self.steer.sin_cos();
        let (vf, vr) = (self.slide + self.yaw * TO_FRONT, self.slide - self.yaw * TO_REAR);
        let off_f = (vf * cos - self.speed * sin).atan2((self.speed * cos + vf * sin).abs().max(0.5)) / best(u[0].grip);
        let off_r = vr.atan2(fast.max(0.5)) / best(u[2].grip);
        let way = if self.speed < 0.0 { -1.0 } else { 1.0 };
        // The front tyres pull and turn at once: asked for more than they have left, they spin. The driver's foot
        // keeps that to a chirp: spun up further, the gearbox would hunt between gears and never pull.
        let side_f = -hold_f * bite(off_f);
        let room = NERVE * left_of(hold_f, 0.75 * side_f);
        let pull = push.clamp(-room, room);
        let past = push - pull;
        self.tread = if past.abs() > 0.05 { (self.tread + past * 20.0 * dt).clamp(self.speed.min(0.0) - 2.0, self.speed.max(0.0) + 2.0) } else { self.tread + (self.speed - self.tread) * ease(dt, 25.0) };
        let stop_f = stop_f.min(room);
        let side_f = side_f.clamp(-left_of(hold_f, pull.abs().max(stop_f)), left_of(hold_f, pull.abs().max(stop_f)));
        // Locked by the handbrake, the rear ones only drag against wherever they are going.
        let skid = LOCKED * hold_r / fast.hypot(vr).max(0.5);
        let mix = |rolls: f32, locked: f32| rolls + (locked - rolls) * self.hand;
        let side_r = mix((-hold_r * bite(off_r)).clamp(-left_of(hold_r, stop_r), left_of(hold_r, stop_r)), -skid * vr);
        let stop_r = mix(stop_r, skid * fast);

        // Along the road: what pushes it, then what only ever slows it, never past a stop.
        let grade = (u[0].ground + u[1].ground - u[2].ground - u[3].ground) / (2.0 * WHEELBASE);
        let lie = (u[0].ground + u[2].ground - u[1].ground - u[3].ground) / (4.0 * SIDE);
        let level = 1.0 / (1.0 + grade * grade).sqrt();
        let live = smooth((v - 1.5) / 2.5); // below walking pace the tyres simply roll where they point
        let mut along = pull * cos - live * side_f * sin - if weight > 0.0 { GRAVITY * grade * level } else { 0.0 };
        let rolling = u.iter().map(|u| u.drag).sum::<f32>() / 4.0;
        self.depth = u.iter().fold(0.0, |most: f32, u| most.max(u.depth));
        let deeper = (u[0].depth + u[1].depth - u[2].depth - u[3].depth) * if backing { -1.0 } else { 1.0 } >= 0.0;
        // Water holds it hard on the way in and lets it back out; in mud or on a bank too steep for it, it still creeps.
        let wade = if self.depth == 0.0 { 0.0 } else if deeper { 7.0 + 4.5 * v } else { 0.8 * v };
        let drag = stop_f + stop_r + rolling * weight * GRAVITY + AIR * v * v + wade;
        if weight > 0.0 && v < 2.0 && grade.abs() < 1.2 && !(deeper && self.depth > 0.0) && self.hand < 0.5 {
            if gas > 0.0 && self.speed >= -0.1 {
                along = along.max(drag + 1.4 * gas);
            } else if backing {
                along = along.min(-drag - 1.4 * pedal * (REVERSE_SPEED + self.speed).clamp(0.0, 1.0));
            }
        }
        let before = [self.speed, self.slide];
        let turned = [self.yaw * self.slide, -self.yaw * self.speed]; // its nose turns away from under its speed
        self.speed += (along + live * turned[0]) * dt;
        if self.brake > 0.05 && self.speed * before[0] < 0.0 {
            self.speed = 0.0;
        }
        self.speed = (self.speed.abs() - drag * dt).max(0.0).copysign(self.speed);
        if climbs > 0.0 {
            // A step up costs the speed that lifted the car over it.
            self.speed *= (1.0 - 2.0 * GRAVITY * climbs / (self.speed * self.speed).max(0.01)).max(0.6).sqrt();
        }
        // With no pedal pressed it stays where it stopped, on any slope.
        if gas == 0.0 && (pedal == 0.0 || !backing && self.brake > 0.05) && v < 0.5 && self.speed.abs() < 0.5 {
            self.speed = 0.0;
        }
        self.still = if self.speed == 0.0 { self.still + dt } else { 0.0 };

        // To the side: the tyres' push, and the same rolling at walking pace where the front wheels lead.
        let across = side_f * cos + (pull - stop_f * way) * sin;
        if weight > 0.0 {
            self.slide += live * (across + side_r - GRAVITY * lie.clamp(-0.6, 0.6) + turned[1]) * dt;
            self.yaw += live * (across * TO_FRONT - side_r * TO_REAR) / SWING * dt;
            // Turning faster than the ground can bend its way is the start of a spin, and is held back; the handbrake asks for it.
            let most = grip * GRAVITY / fast.max(1.0);
            self.yaw += (self.yaw.clamp(-most, most) - self.yaw) * ease(dt, 14.0 * live * (1.0 - self.hand));
            // Far enough round, it is not let go any further: nobody ends up facing backwards.
            if self.yaw * drift < 0.0 {
                self.yaw *= 1.0 - ease(dt, 14.0 * smooth((drift.abs() - ROUND) / 0.4));
            }
            let rolls = self.speed * self.steer.tan() / WHEELBASE;
            let k = (1.0 - live) * ease(dt, 25.0);
            self.yaw += (rolls - self.yaw) * k;
            self.slide += (rolls * TO_REAR - self.slide) * k;
        }
        let felt = [(self.speed - before[0]) / dt - live * turned[0], (self.slide - before[1]) / dt + self.yaw * self.speed];
        for (a, f) in self.accel.iter_mut().zip(felt) {
            *a = if weight > 0.0 { *a + (f.clamp(-12.0, 12.0) - *a) * ease(dt, 30.0) } else { 0.0 };
        }

        self.heading += self.yaw * dt;
        let (fx, fz) = self.forward();
        let aside = self.slide - self.yaw * (AXLE - TO_FRONT); // of the middle, a little behind the weight
        self.x += (fx * self.speed * level + fz * aside) * dt;
        self.z += (fz * self.speed * level - fx * aside) * dt;
        for (r, t) in self.rolled.iter_mut().zip([self.tread, self.speed * (1.0 - self.hand)]) {
            *r = (*r + t * dt).rem_euclid(1_000.0 * std::f32::consts::TAU * 0.272);
        }
        let past = |off: f32| (off.abs() - 1.3) / 2.5;
        let skids = past(off_f).max(past(off_r)).max(self.hand * v / 5.0) * live;
        self.slip = if weight > 0.0 { skids.max((self.tread - self.speed).abs() / 5.0 - 0.1).clamp(0.0, 1.0) } else { 0.0 };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surface::{Hump, Surface};

    const DT: f32 = 1.0 / crate::TICK_HZ as f32;
    const GAS: Controls = Controls { throttle: 1.0, brake: 0.0, steer: 0.0 };
    const STOP: Controls = Controls { throttle: 0.0, brake: 1.0, steer: 0.0 };
    const NONE: Controls = Controls { throttle: 0.0, brake: 0.0, steer: 0.0 };

    fn flat() -> Heightfield {
        Heightfield::new(4, 4, 4000.0, 4000.0, vec![800.0; 16])
    }

    /// Level ground of one material, with `above` standing on it.
    fn laid(s: Surface, wet: f32, above: impl Fn(P) -> f32) -> impl Fn(P) -> Under {
        move |p| Under { ground: 800.0, above: above(p), surface: s, grip: s.grip(wet), drag: s.drag(), depth: 0.0 }
    }

    fn road(wet: f32) -> impl Fn(P) -> Under {
        laid(Surface::Asphalt, wet, |_| 0.0)
    }

    /// North up a hill of `grade`.
    fn hill(grade: f32) -> impl Fn(P) -> Under {
        move |p| Under { ground: 800.0 - (p[1] - 2000.0) * grade, above: 0.0, surface: Surface::Asphalt, grip: 0.98, drag: 0.014, depth: 0.0 }
    }

    fn going(speed: f32) -> Car {
        let mut c = Car::new(2000.0, 2000.0, 0.0, &flat());
        (c.speed, c.tread) = (speed, speed);
        c
    }

    fn drive(c: &mut Car, k: Controls, seconds: f32, g: &impl Fn(P) -> Under) {
        for _ in 0..(seconds / DT) as usize {
            c.step(k, 0.0, DT, g);
        }
    }

    fn stopping(speed: f32, g: &impl Fn(P) -> Under) -> f32 {
        let mut c = going(speed);
        while c.speed > 0.0 {
            c.step(STOP, 0.0, DT, g);
        }
        2000.0 - c.z
    }

    #[test]
    fn it_reaches_about_90_kmh_and_no_more() {
        let mut c = going(0.0);
        drive(&mut c, GAS, 4.0, &road(0.0));
        assert!(c.speed > 11.0 && c.speed < 16.0, "50 km/h in about 4 s: {}", c.speed * 3.6);
        drive(&mut c, GAS, 60.0, &road(0.0));
        assert!(c.speed <= TOP_SPEED && c.speed > TOP_SPEED * 0.92, "{} km/h", c.speed * 3.6);
        assert!(c.z < 2000.0 && (c.x - 2000.0).abs() < 1e-2, "heading 0 drives north");
    }

    #[test]
    fn it_pulls_away_on_a_soaked_road_and_on_dirt_without_spinning_its_wheels_up() {
        for g in [&laid(Surface::Asphalt, 1.0, |_| 0.0) as &dyn Fn(P) -> Under, &laid(Surface::Dirt, 0.0, |_| 0.0)] {
            let (mut c, mut shifts) = (going(0.0), 0);
            for _ in 0..360 {
                let was = c.motor.gear;
                c.step(GAS, 0.0, DT, &|p| g(p));
                shifts += (c.motor.gear != was) as usize;
            }
            assert!(c.speed > 11.0 && shifts <= 3, "{} m/s after 6 s, {shifts} changes of gear", c.speed);
        }
    }

    #[test]
    fn it_stops_from_50_in_about_12_metres_dry_and_clearly_longer_wet_or_on_dirt() {
        let [dry, wet, dirt] = [stopping(13.9, &road(0.0)), stopping(13.9, &road(1.0)), stopping(13.9, &laid(Surface::Dirt, 0.0, |_| 0.0))];
        assert!((10.0..14.0).contains(&dry), "{dry} m");
        assert!((dry * 1.4..26.0).contains(&wet) && (dry * 1.4..26.0).contains(&dirt), "{wet} m wet, {dirt} m on dirt");
    }

    #[test]
    fn it_steers_while_it_brakes() {
        let mut c = going(16.0);
        drive(&mut c, Controls { steer: 1.0, ..STOP }, 1.2, &road(1.0));
        assert!(c.heading > 0.15 && c.drift().abs() < 0.3, "turns {} and keeps its tail in: {}", c.heading, c.drift());
    }

    #[test]
    fn the_turning_circle_grows_with_speed_and_the_tyres_hold() {
        let circle = |speed: f32, wet: f32| {
            let mut c = going(speed);
            let mut most: f32 = 0.0;
            for k in 0..240 {
                c.step(Controls { throttle: if c.speed < speed { 0.6 } else { 0.0 }, steer: 1.0, ..NONE }, 0.0, DT, &road(wet));
                if k > 60 {
                    most = most.max(c.speed * c.yaw);
                }
                assert!(c.drift().abs() < 0.25, "it runs wide, it doesn't spin: {} at {speed}", c.drift());
            }
            (c.speed / c.yaw, most)
        };
        let ((slow, _), (town, _), (fast, side)) = (circle(3.0, 0.0), circle(10.0, 0.0), circle(22.0, 0.0));
        assert!(slow > 2.5 && slow < 5.0, "tight at walking pace: {slow} m");
        assert!(town > 7.5 && town < 18.0, "round a street corner at 36 km/h: {town} m");
        assert!(fast > 30.0 && side > 6.0 && side < 10.8, "wide at speed: {fast} m, {side} m/s²");
        let (soaked, wide) = circle(10.0, 1.0);
        assert!(soaked > town * 1.3 && wide < side * 0.75, "wider in the wet: {soaked} m, {wide} m/s²");
    }

    #[test]
    fn a_tap_of_the_key_is_a_small_correction_and_it_runs_straight_after() {
        let mut c = going(16.0);
        drive(&mut c, Controls { throttle: 0.3, steer: 1.0, ..NONE }, 0.1, &road(0.0));
        drive(&mut c, Controls { throttle: 0.3, ..NONE }, 1.5, &road(0.0));
        assert!(c.heading > 0.01 && c.heading < 0.12, "{} rad", c.heading);
        assert!(c.yaw.abs() < 0.01 && c.slide.abs() < 0.05, "{c:?}");
    }

    #[test]
    fn full_lock_from_side_to_side_never_spins_it() {
        for (speed, wet) in [(12.0, 0.0), (22.0, 0.0), (12.0, 1.0), (22.0, 1.0)] {
            let mut c = going(speed);
            let mut most: f32 = 0.0;
            for k in 0..480 {
                c.step(Controls { throttle: 0.6, steer: if k / 50 % 2 == 0 { 1.0 } else { -1.0 }, ..NONE }, 0.0, DT, &road(wet));
                most = most.max(c.drift().abs());
            }
            assert!(most < 0.4, "{most} rad at {speed} m/s, wet {wet}");
        }
    }

    #[test]
    fn the_handbrake_swings_the_tail_round_and_letting_go_brings_it_back() {
        for wet in [0.0, 1.0] {
            let mut c = going(14.0);
            for _ in 0..54 {
                c.step(Controls { steer: 1.0, ..NONE }, 1.0, DT, &road(wet));
            }
            assert!(c.drift() < -0.3 && c.heading > 0.5 && c.slip > 0.3, "wet {wet}: its way is right of its nose by {}, turned {}, {}", c.drift(), c.heading, c.slip);
            drive(&mut c, Controls { throttle: 0.4, ..NONE }, 2.0, &road(wet));
            assert!(c.slide.abs() < 0.5 && c.yaw.abs() < 0.1 && c.slip < 0.1, "wet {wet}: {c:?}");
        }
    }

    #[test]
    fn brakes_stop_it_then_it_reverses_slowly() {
        let mut c = going(TOP_SPEED);
        let mut seconds = 0.0;
        while c.speed > 0.0 {
            c.step(STOP, 0.0, DT, &road(0.0));
            seconds += DT;
        }
        assert!(seconds > 2.5 && seconds < 3.3, "90 to 0 in about 3 s: {seconds}");
        drive(&mut c, STOP, 0.2, &road(0.0));
        assert_eq!(c.speed, 0.0, "it stands a moment first");
        drive(&mut c, STOP, 6.0, &road(0.0));
        assert!(c.speed < -REVERSE_SPEED * 0.8 && c.speed >= -REVERSE_SPEED, "reverses: {}", c.speed);
        let was = c.heading;
        drive(&mut c, Controls { steer: 1.0, ..STOP }, 1.0, &road(0.0));
        assert!(c.heading < was - 0.3, "backing with the wheel to the left swings its nose right: {}", c.heading - was);
        drive(&mut c, GAS, 1.5, &road(0.0));
        assert!(c.speed > 0.0, "throttle stops it rolling back, then drives on: {}", c.speed);
    }

    #[test]
    fn it_holds_on_a_steep_hill_and_pulls_away_up_it() {
        let mut c = Car::new(2000.0, 2000.0, 0.0, &flat());
        drive(&mut c, NONE, 5.0, &hill(0.3));
        assert_eq!((c.speed, c.z), (0.0, 2000.0));
        drive(&mut c, GAS, 3.0, &hill(0.3));
        assert!(c.speed > 2.0, "{}", c.speed);
    }

    #[test]
    fn it_dives_squats_and_leans_out_of_turns() {
        let mut c = going(20.0);
        drive(&mut c, STOP, 0.5, &road(0.0));
        assert!(c.pitch < -0.02 && c.pitch > -0.07, "nose down: {}", c.pitch);
        assert!(c.wheels[0].load > 1.1 && c.wheels[2].load < 0.8, "the weight goes forward: {:?}", c.wheels.map(|w| w.load));
        let mut c = going(0.0);
        drive(&mut c, GAS, 0.8, &road(0.0));
        assert!(c.pitch > 0.006, "nose up: {}", c.pitch);
        let mut c = going(12.0);
        drive(&mut c, Controls { throttle: 0.3, steer: 1.0, ..NONE }, 1.0, &road(0.0));
        assert!(c.roll < -0.02 && c.roll > -0.09, "a left turn leans it right: {}", c.roll);
    }

    #[test]
    fn a_speed_breaker_rocks_it_when_slow_and_throws_it_when_fast() {
        let over = |speed: f32| {
            let mut c = going(speed);
            let (mut most, mut air, mut landed) = (0.0f32, 0.0f32, 0.0f32);
            for _ in 0..240 {
                c.step(Controls { throttle: if c.speed < speed { 0.4 } else { 0.0 }, ..NONE }, 0.0, DT, &laid(Surface::Asphalt, 0.0, |p| Hump::rise(p[1] - 1990.0)));
                (most, air, landed) = (most.max(c.pitch.abs() + (c.y - 800.0).abs()), air.max(c.aloft), landed.max(c.landed));
            }
            assert!(c.pitch.abs() < 0.01 && (c.y - 800.0).abs() < 0.01 && c.speed > speed * 0.8, "it settles and rolls on: {c:?}");
            (most, air, landed)
        };
        let ((slow, no_air, _), (fast, ..)) = (over(4.0), over(16.0));
        assert!(slow > 0.05 && no_air == 0.0, "{slow} {no_air}");
        assert!(fast < 0.4, "thrown, not launched: {fast}");
    }

    #[test]
    fn a_kerb_under_two_wheels_tilts_it_and_it_climbs_one_head_on() {
        let mut c = going(6.0);
        drive(&mut c, Controls { throttle: 0.2, ..NONE }, 1.5, &laid(Surface::Asphalt, 0.0, |p| if p[0] < 2000.0 { 0.15 } else { 0.0 }));
        let (_, _, tilt, _) = c.feet();
        assert!((tilt + (0.15f32 / (2.0 * SIDE)).atan()).abs() < 0.02, "the left wheels are up on it: {tilt}");
        let mut c = going(4.0);
        drive(&mut c, Controls { throttle: 0.5, ..NONE }, 2.0, &laid(Surface::Asphalt, 0.0, |p| if p[1] < 1996.0 { 0.15 } else { 0.0 }));
        assert!(c.z < 1993.0 && (c.y - 800.15).abs() < 0.03, "{} {}", c.z, c.y);
    }

    #[test]
    fn kerbs_and_speed_breakers_at_town_speeds_never_make_it_jump() {
        for speed in [3.0, 6.0, 9.0, 12.0] {
            for kerb in [true, false] {
                let over = |p: P| if kerb { if p[1] < 1990.0 { 0.15 } else { 0.0 } } else { Hump::rise(p[1] - 1990.0) };
                let mut c = going(speed);
                let (mut high, mut air) = (0.0f32, 0.0f32);
                for _ in 0..(25.0 / speed / DT) as usize {
                    c.step(Controls { throttle: if c.speed < speed { 0.5 } else { 0.0 }, ..NONE }, 0.0, DT, &laid(Surface::Asphalt, 0.0, over));
                    (high, air) = (high.max(c.y - 800.0 - if kerb { 0.15 } else { 0.0 }), air.max(c.aloft));
                }
                println!("kerb {kerb} at {speed}: {high:.2} m up, {air:.2} s in the air, on at {:.1}", c.speed);
                assert!(c.z < 1980.0 && c.speed > speed * 0.85, "over it and on: {} m/s at {}, kerb {kerb}", c.speed, c.z);
                assert!(high < 0.2 && air < 0.2, "{high} m up, {air} s in the air at {speed} m/s, kerb {kerb}");
            }
        }
    }

    #[test]
    fn it_comes_down_from_a_drop_on_all_fours() {
        let mut c = going(12.0);
        let mut landed: f32 = 0.0;
        for _ in 0..180 {
            c.step(GAS, 0.0, DT, &laid(Surface::Dirt, 0.0, |p| if p[1] > 1992.0 { 1.2 } else { 0.0 }));
            landed = landed.max(c.landed);
        }
        assert!(landed > 2.0 && landed < 7.0 && c.aloft == 0.0 && c.speed > 8.0, "{landed} m/s, {c:?}");
    }

    #[test]
    fn the_lake_stops_it_and_lets_it_back_out() {
        // The bank falls away north of 1990; the water stands a metre under the road.
        let shore = |p: P| {
            let ground = 800.0 - ((1990.0 - p[1]) * 0.25).clamp(0.0, 1.3);
            let depth = ((1990.0 - p[1]) * 0.25 - 1.0).max(0.0);
            let s = if depth > 0.0 { Surface::Water } else { Surface::Grass };
            Under { ground, above: 0.0, surface: s, grip: s.grip(0.0), drag: s.drag(), depth }
        };
        let mut c = going(12.0);
        drive(&mut c, GAS, 6.0, &shore);
        assert!(c.z > 1978.0 && c.depth > 0.0, "{} m, {} deep", c.z, c.depth);
        drive(&mut c, STOP, 12.0, &shore);
        assert!(c.z > 1990.0 && c.depth == 0.0, "backs out: {} {}", c.z, c.depth);
    }

    #[test]
    fn the_same_drive_repeats_exactly_and_stays_finite() {
        let script = [Controls { steer: 0.4, ..GAS }, Controls { brake: 0.6, steer: -1.0, ..NONE }, Controls { steer: 1.0, ..GAS }, STOP];
        let run = || {
            let mut c = going(0.0);
            for k in 0..3_600 {
                c.step(script[(k / 97) % 4], (k / 97 % 4 == 2) as u8 as f32, DT, &road(0.5));
                assert!(c.speed.is_finite() && c.yaw.abs() < 5.0 && c.speed.hypot(c.slide) < TOP_SPEED + 1.0, "{c:?}");
            }
            c
        };
        assert_eq!(run(), run());
    }
}
