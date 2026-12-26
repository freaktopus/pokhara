//! The player's scooter: a 110 cc automatic with its rider (decision 0023).
//!
//! It turns by leaning. The stick asks for a sideways push, the machine takes a moment to lean over for it, and the
//! lean and the speed make the turn; at walking pace the handlebar steers instead. Each wheel has its own spring and
//! its own grip, shared between braking and turning. The rider does what any rider does without thinking: never leans
//! further than the ground will hold and eases the front brake before it locks. The rear is left to the player: brake
//! hard on dirt or in the wet and it steps out, let go or steer into it and it comes back. It never falls over.

use std::f32::consts::TAU;

use crate::motor::{self, Engine, Motor, ease, smooth};
use crate::shape::P;
use crate::spring::{Corner, Spring};
use crate::surface::Under;
use crate::terrain::Heightfield;

/// What the rider asks for this tick, each in -1..=1 (throttle and brake 0..=1).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Controls {
    pub throttle: f32,
    pub brake: f32,
    /// Positive turns left (counter-clockwise seen from above).
    pub steer: f32,
}

/// What one two-wheeler has of its own; the wheelbase and the wheels are shared.
#[derive(Debug, PartialEq)]
pub struct Build {
    /// The machine and its rider, kilos.
    pub mass: f32,
    pub engine: &'static Engine,
    pub fork: Spring,
    pub shock: Spring,
    /// What the front and the rear brake can do at a full squeeze, as a share of the whole weight.
    pub brakes: [f32; 2],
    /// The tangent of the deepest lean, and how quickly it tips in against the scooter.
    pub deepest: f32,
    pub quick: f32,
}

/// The 110 cc scooter: 42° of lean, about where the stand touches.
pub const SCOOTER: Build = Build { mass: 185.0, engine: &motor::SCOOTER, fork: FORK, shock: SHOCK, brakes: [0.45, 0.21], deepest: 0.9, quick: 1.0 };
/// The 150 cc commuter: light and tall on soft springs.
pub const COMMUTER: Build = Build { mass: 222.0, engine: &motor::COMMUTER, fork: Spring { rate: 12.0, damping: 0.38, travel: 0.085 }, shock: Spring { rate: 13.5, damping: 0.36, travel: 0.07 }, brakes: [0.48, 0.20], deepest: 0.95, quick: 0.97 };
/// The retro 350: heavy, slow to tip in, early to touch down.
pub const CLASSIC: Build = Build { mass: 270.0, engine: &motor::CLASSIC, fork: Spring { rate: 11.5, damping: 0.36, travel: 0.085 }, shock: Spring { rate: 13.0, damping: 0.34, travel: 0.065 }, brakes: [0.50, 0.20], deepest: 0.84, quick: 0.86 };
/// The 400 cc roadster: firm, planted, strong brakes.
pub const ROADSTER: Build = Build { mass: 251.0, engine: &motor::ROADSTER, fork: Spring { rate: 14.0, damping: 0.52, travel: 0.085 }, shock: Spring { rate: 15.0, damping: 0.50, travel: 0.08 }, brakes: [0.60, 0.21], deepest: 1.1, quick: 0.98 };
/// The orange naked 200: light, stiff and the quickest to turn.
pub const NAKED: Build = Build { mass: 224.0, engine: &motor::NAKED, fork: Spring { rate: 15.0, damping: 0.50, travel: 0.085 }, shock: Spring { rate: 16.0, damping: 0.48, travel: 0.08 }, brakes: [0.58, 0.21], deepest: 1.15, quick: 1.08 };

/// The axles, ahead of and behind the middle that `x` and `z` mark, as the model has them (`saptara_rides::two`).
pub const FRONT: f32 = 0.72;
pub const REAR: f32 = 0.56;
const BASE: f32 = FRONT + REAR;
/// How high the weight sits, against the wheelbase: what braking throws forward.
const TALL: f32 = 0.6 / BASE;
/// The share of the weight on the front wheel standing still.
const NOSE: f32 = 0.43;
pub const WHEEL: f32 = 0.245;
pub const FORK: Spring = Spring { rate: 13.5, damping: 0.42, travel: 0.065 };
pub const SHOCK: Spring = Spring { rate: 14.5, damping: 0.4, travel: 0.06 };

const GRAVITY: f32 = 9.81;
/// Half the air's density, times the rider's front and how badly it slips through, N per (m/s)².
const AIR: f32 = 0.45;
/// The share of the front tyre's grip the rider dares to brake with.
const NERVE: f32 = 0.82;
/// The share of the grip a turn uses.
const EDGE: f32 = 0.9;
/// How many times tighter it turns than its lean alone would take it: true to life, a corner in town took longer than
/// a player at a keyboard will wait.
pub const CARVE: f32 = 1.6;
/// The handlebar's lock, radians.
pub const LOCK: f32 = 0.62;
/// Walking it backwards with the feet, m/s, and how long the brake is held at a stand before that starts.
pub const REVERSE_SPEED: f32 = 1.8;
const BEFORE_REVERSE: f32 = 0.45;
const PARK_SLOPE: f32 = 0.25; // a rider holds the scooter still on grades up to 25%
/// The furthest the tail comes round, radians.
const ROUND: f32 = 0.65;

#[derive(Clone, Debug, PartialEq)]
pub struct Scooter {
    /// Which machine it is.
    pub build: &'static Build,
    pub x: f32,
    /// The height the body rides at: the ground under it, less what the springs give.
    pub y: f32,
    pub z: f32,
    /// Radians; 0 faces north (-z), positive turns left.
    pub heading: f32,
    /// Metres per second along the ground; negative when walked backwards.
    pub speed: f32,
    /// Radians it leans into a turn, positive to the left.
    pub lean: f32,
    /// Radians the nose points up: the slope, the dive under the brake, the squat under power.
    pub pitch: f32,
    pub motor: Motor,
    /// The handlebar's angle, positive to the left.
    pub bar: f32,
    /// How far the tail has come round: the way it points less the way it goes, radians.
    pub drift: f32,
    /// The front and the rear wheel with their springs (`Build`).
    pub wheels: [Corner; 2],
    /// How far each wheel has turned, radians.
    pub spin: [f32; 2],
    /// 0..1, how far the tyres are past their grip.
    pub slip: f32,
    /// Seconds since both wheels left the ground; 0 on it.
    pub aloft: f32,
    /// How hard it came down from a jump this tick, m/s; else 0.
    pub landed: f32,
    /// Seconds it has stood still: a foot is down.
    pub still: f32,
    /// How deep in the lake it stands, metres.
    pub depth: f32,
    /// The brakes as the pads have them, 0..1.
    pub brake: f32,
    lean_rate: f32,
    drift_rate: f32,
    /// How fast the rear tyre's tread runs, m/s: 0 locked, faster than the road when it spins.
    tread: f32,
    /// How far the rear tyre has let go, 0..1.
    loose: f32,
    /// The pull or the braking of the last tick, m/s².
    accel: f32,
    /// What is left of a knock from another vehicle: sideways, m/s to the left, and round, rad/s.
    shoved: f32,
    spun: f32,
}

impl Scooter {
    pub fn new(x: f32, z: f32, heading: f32, ground: &Heightfield) -> Self {
        let mut s = Self {
            build: &SCOOTER,
            x,
            y: 0.0,
            z,
            heading,
            speed: 0.0,
            lean: 0.0,
            pitch: 0.0,
            motor: Motor::idling(&motor::SCOOTER),
            bar: 0.0,
            drift: 0.0,
            wheels: [Corner::default(); 2],
            spin: [0.0; 2],
            slip: 0.0,
            aloft: 0.0,
            landed: 0.0,
            still: 1.0,
            depth: 0.0,
            brake: 0.0,
            lean_rate: 0.0,
            drift_rate: 0.0,
            tread: 0.0,
            loose: 0.0,
            accel: 0.0,
            shoved: 0.0,
            spun: 0.0,
        };
        s.raise(0.0, ground);
        s
    }

    /// How fast its lean turns it, rad/s, positive to the left.
    pub fn turning(&self) -> f32 {
        if self.speed > 1.0 { CARVE * GRAVITY * self.lean.tan() / self.speed } else { 0.0 }
    }

    /// The direction it points on the ground plane, as (x, z).
    pub fn forward(&self) -> (f32, f32) {
        (-self.heading.sin(), -self.heading.cos())
    }

    /// Stands it at rest on paving `lift` metres above the ground, or on the ground as it is drawn.
    pub fn raise(&mut self, lift: f32, ground: &Heightfield) {
        self.wheels = self.axles().map(|p| {
            let y = ground.stand_at(p[0], p[1], lift);
            Corner { over: y - ground.height_at(p[0], p[1]), ..Corner::resting(y) }
        });
        self.settle();
    }

    /// Stops it dead and upright, for getting off.
    pub fn halt(&mut self) {
        (self.speed, self.lean, self.lean_rate, self.bar) = (0.0, 0.0, 0.0, 0.0);
        self.straighten();
    }

    /// Leaves it standing, its springs at rest.
    pub fn park(&mut self) {
        self.halt();
        for w in &mut self.wheels {
            *w = Corner { over: w.over, ..Corner::resting(w.wheel) };
        }
        self.settle();
    }

    /// The line through the tyres' feet: its height under the middle and how it climbs, radians. The body rides over
    /// it by what the springs give.
    pub fn feet(&self) -> (f32, f32) {
        let foot = |k: usize, s: &Spring| self.wheels[k].body + self.wheels[k].dip(s);
        let (f, r) = (foot(0, &self.build.fork), foot(1, &self.build.shock));
        (r + (f - r) * REAR / BASE, ((f - r) / BASE).atan())
    }

    /// Metres of air under the wheels.
    pub fn clearance(&self) -> f32 {
        let foot = |k: usize, s: &Spring| self.wheels[k].body + self.wheels[k].dip(s) - self.wheels[k].wheel;
        ((foot(0, &self.build.fork) + foot(1, &self.build.shock)) / 2.0).max(0.0)
    }

    /// Another vehicle ran into it, or it into one: now it is at `at`, going `vel` over the ground and turning at `spin`.
    /// The rider's feet catch it.
    pub fn knocked(&mut self, at: P, vel: P, spin: f32) {
        let (fx, fz) = self.forward();
        (self.x, self.z, self.speed) = (at[0], at[1], vel[0] * fx + vel[1] * fz);
        let shoved = vel[0] * fz - vel[1] * fx;
        self.lean_rate -= (shoved - self.shoved).clamp(-5.0, 5.0) * 0.5;
        (self.shoved, self.spun) = (shoved.clamp(-8.0, 8.0), (self.spun + spin).clamp(-3.0, 3.0));
        self.straighten();
    }

    /// Ends a slide: a wall took it.
    pub fn straighten(&mut self) {
        (self.drift, self.drift_rate, self.loose, self.slip) = (0.0, 0.0, 0.0, 0.0);
    }

    /// Where the front and the rear wheel stand.
    fn axles(&self) -> [P; 2] {
        let (fx, fz) = self.forward();
        [[self.x + fx * FRONT, self.z + fz * FRONT], [self.x - fx * REAR, self.z - fz * REAR]]
    }

    /// The body's place from its two ends.
    fn settle(&mut self) {
        let [f, r] = self.wheels.map(|w| w.body);
        self.y = r + (f - r) * REAR / BASE;
        self.pitch = ((f - r) / BASE).atan();
    }

    /// Advances one fixed tick of `dt` seconds over the ground `under` a point. Pure: the same inputs always give
    /// the same result.
    pub fn step(&mut self, c: Controls, dt: f32, under: &impl Fn(P) -> Under) {
        let b = self.build;
        let throttle = c.throttle.clamp(0.0, 1.0);
        let steer = c.steer.clamp(-1.0, 1.0);
        let v = self.speed.abs();

        // The wheels and their springs. Braking presses the front down and lifts the rear, pulling the other way.
        let [front, rear] = self.axles().map(under);
        let thrown = self.accel * TALL;
        let mut climbs = [0.0; 2];
        for (k, (u, spring, press)) in [(front, b.fork, -thrown / NOSE), (rear, b.shock, thrown / (1.0 - NOSE))].into_iter().enumerate() {
            climbs[k] = self.wheels[k].step(&spring, u.ground, u.above, v * dt, press, dt);
        }
        let falling = self.wheels.map(|w| -w.rise).into_iter().fold(0.0, f32::max);
        self.settle();
        let [nf, nr] = [self.wheels[0].load * NOSE, self.wheels[1].load * (1.0 - NOSE)]; // shares of the whole weight
        self.landed = 0.0;
        if nf + nr == 0.0 {
            self.aloft += dt;
        } else {
            if self.aloft > 0.12 {
                self.landed = falling;
            }
            self.aloft = 0.0;
        }

        // What each tyre can hold, in m/s² of the whole machine.
        let (hold_f, hold_r) = (front.grip * nf * GRAVITY, rear.grip * nr * GRAVITY);
        let turning = GRAVITY * self.lean.tan();
        let left = |hold: f32, used: f32| (hold * hold - used * used).max(0.0).sqrt();

        // The brakes, then the engine through the rear tyre.
        let backing = c.brake > 0.0 && throttle == 0.0 && (self.speed < 0.0 || self.still > BEFORE_REVERSE);
        self.brake = if backing { 0.0 } else { self.brake + (c.brake.clamp(0.0, 1.0) - self.brake) * ease(dt, 14.0) };
        let stop_f = (self.brake * b.brakes[0] * GRAVITY).min(NERVE * left(hold_f, turning * NOSE));
        let stop_r = self.brake * b.brakes[1] * GRAVITY;
        let pull = self.motor.step(b.engine, throttle, false, self.tread.max(0.0), dt) / b.mass;
        // The rider's hand allows for what the closed engine already holds back.
        let asked = if pull < 0.0 && self.speed > 0.0 { pull.min(-stop_r) } else { pull - stop_r * self.speed.signum() };
        let sideways = turning.abs() * (1.0 - NOSE);
        let over = if hold_r > 0.0 { asked.hypot(sideways) / hold_r - 1.0 } else { 0.0 };
        self.loose += ((over * 4.0).clamp(0.0, 1.0) - self.loose) * ease(dt, if over > 0.0 { 14.0 } else { 6.0 });
        let given = asked.clamp(-hold_r, hold_r) * (1.0 - 0.15 * self.loose);
        // The tread keeps up with the road unless it has let go: then the brake stops it or the engine spins it.
        let past = asked - given;
        if self.loose > 0.05 && past.abs() > 0.05 {
            self.tread = (self.tread + past * b.mass / 14.0 * dt).clamp(0.0, v + 9.0);
        } else {
            self.tread += (self.speed - self.tread) * ease(dt, 25.0);
        }

        // Along the road: the slope between the wheels, rolling drag, the air.
        let grade = (front.ground - rear.ground) / BASE;
        let level = 1.0 / (1.0 + grade * grade).sqrt();
        let weight = nf + nr;
        let mut accel = given - if weight > 0.0 { GRAVITY * grade * level } else { 0.0 };
        if backing {
            accel -= 1.6 * ((REVERSE_SPEED + self.speed) / 0.5).clamp(0.0, 1.0);
        }
        // What only ever slows it, and never past a stop; closing the throttle at walking pace, the rider dabs a brake.
        let dab = if throttle == 0.0 && !backing && v < 4.0 { 0.55 } else { 0.0 };
        let drag = stop_f + (front.drag * nf + rear.drag * nr) * GRAVITY + AIR * v * v / b.mass + dab * weight.min(1.0) + 0.45 * hold_r * self.drift.sin().abs();
        // Water drags hard on the way in and lets it back out. On a bank or in mud too steep for the engine, or for
        // walking it backwards, the rider's feet help: it never sticks.
        self.depth = front.depth.max(rear.depth);
        let deeper = (front.depth - rear.depth) * if backing { -1.0 } else { 1.0 } >= 0.0;
        let drag = drag + if self.depth == 0.0 { 0.0 } else if deeper { 7.0 + 4.5 * v } else { 0.8 * v };
        if weight > 0.0 && v < 2.0 && grade.abs() < 1.2 && !(deeper && self.depth > 0.0) {
            if throttle > 0.0 && self.speed >= -0.1 && grade > 0.0 {
                accel = accel.max(drag + 1.4 * throttle);
            } else if backing && grade < 0.0 {
                accel = accel.min(-drag - 1.4 * ((REVERSE_SPEED + self.speed) / 0.5).clamp(0.0, 1.0));
            }
        }
        let before = self.speed;
        self.speed += accel * dt;
        if self.brake > 0.05 && self.speed * before < 0.0 {
            self.speed = 0.0; // the brakes hold it, they don't throw it back
        }
        let slowed = self.speed.abs() - drag * dt;
        self.speed = if slowed <= 0.0 { 0.0 } else { slowed.copysign(self.speed) };
        // A step up costs the speed that lifted the machine over it.
        for (climb, share) in climbs.into_iter().zip([NOSE, 1.0 - NOSE]) {
            let step = climb - 0.12 * v * dt;
            if step > 0.0 && weight > 0.0 {
                self.speed *= (1.0 - 2.0 * GRAVITY * share * step / (self.speed * self.speed).max(0.01)).max(0.6).sqrt();
            }
        }
        let resting = throttle == 0.0 && (!backing && self.brake > 0.05 || c.brake == 0.0) && self.speed.abs() < 0.5 && grade.abs() < PARK_SLOPE;
        if resting && self.speed.abs() < 0.15 || resting && c.brake == 0.0 && before.abs() < 0.3 {
            self.speed = 0.0;
        }
        self.accel += ((self.speed - before) / dt - self.accel) * ease(dt, 30.0);
        if weight == 0.0 {
            self.accel = 0.0;
        }
        self.still = if self.speed == 0.0 { self.still + dt } else { 0.0 };
        let v = self.speed.abs();

        // Leaning: the stick asks for a push to the side, as much as the handlebar could turn at this speed and the
        // ground will hold. It leans over on its own time, slower the faster the wheels spin.
        let grip = front.grip.min(rear.grip);
        let tightest = LOCK.tan() / BASE;
        let ask = steer * (v * v * tightest / CARVE).min(GRAVITY * b.deepest.min(EDGE * grip));
        let mut aim = (ask / GRAVITY).atan() * self.speed.signum();
        if self.still > 0.25 {
            aim = 0.05; // the left foot is down
        }
        if weight > 0.0 {
            let quick = (12.0 - 0.15 * v.min(20.0)) * b.quick;
            self.lean_rate += ((aim - self.lean) * quick * quick - 1.7 * quick * self.lean_rate) * dt;
        } else {
            self.lean_rate *= 1.0 - ease(dt, 2.0);
        }
        self.lean = (self.lean + self.lean_rate * dt).clamp(-0.85, 0.85);

        // The lean makes the turn, if the front tyre holds it; at walking pace the handlebar does.
        let held = left(hold_f, stop_f) / NOSE;
        let turning = GRAVITY * self.lean.tan();
        let wide = (turning.abs() - held).max(0.0) * if weight > 0.0 { 1.0 } else { 0.0 };
        let turning = turning.clamp(-held, held);
        let walking = 1.0 - smooth((v - 1.0) / 3.0);
        let mut turn = walking * self.speed * self.bar.tan() / BASE;
        if weight > 0.0 && self.still == 0.0 {
            turn += (1.0 - walking) * CARVE * turning / v.max(1.0);
        }
        let steady = (BASE * turn / v.max(1.5)).atan();
        let bar = (walking * steer * LOCK + (1.0 - walking) * (1.4 * steady - 0.05 * self.lean_rate - self.drift)).clamp(-LOCK, LOCK);
        self.bar += (bar - self.bar) * ease(dt, 11.0);

        // The tail: loose, a turn throws it outward and it goes on by itself; steering the other way or letting the
        // tyre grip brings it back.
        let l = self.loose * smooth((v - 1.5) / 2.5);
        self.drift_rate += (l * (0.55 * sideways * self.lean.signum() + 1.2 * self.drift + 1.6 * steer) - (1.0 - l) * 60.0 * self.drift - (1.5 + 8.0 * (1.0 - l)) * self.drift_rate) * dt;
        let was = self.drift;
        self.drift = (self.drift + self.drift_rate * dt).clamp(-ROUND, ROUND);
        if self.drift.abs() == ROUND {
            self.drift_rate = 0.0;
        }
        self.heading += turn * dt + self.drift - was;
        let spun = (self.tread - v).abs() / (0.25 * v).max(1.5);
        self.slip = (self.loose * spun.max(self.drift.abs() / 0.35)).max(self.drift.abs() / ROUND).max(wide / 3.0).min(1.0);
        if v == 0.0 && throttle == 0.0 {
            (self.slip, self.loose) = (0.0, 0.0);
        }

        let way = self.heading - self.drift;
        self.x -= way.sin() * self.speed * level * dt;
        self.z -= way.cos() * self.speed * level * dt;
        if self.shoved != 0.0 || self.spun != 0.0 {
            let (fx, fz) = self.forward();
            (self.x, self.z) = (self.x + fz * self.shoved * dt, self.z - fx * self.shoved * dt);
            self.heading += self.spun * dt;
            let rubbed = |v: f32, by: f32| v.signum() * (v.abs() - by * dt).max(0.0);
            (self.shoved, self.spun) = (rubbed(self.shoved, 7.0), rubbed(self.spun, 6.0));
        }
        for (s, t) in self.spin.iter_mut().zip([self.speed, self.tread]) {
            *s = (*s + t / WHEEL * dt).rem_euclid(TAU);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surface::Surface;

    const DT: f32 = 1.0 / crate::TICK_HZ as f32;
    const FULL: Controls = Controls { throttle: 1.0, brake: 0.0, steer: 0.0 };
    const STOP: Controls = Controls { throttle: 0.0, brake: 1.0, steer: 0.0 };

    fn flat() -> Heightfield {
        Heightfield::new(4, 4, 4000.0, 4000.0, vec![800.0; 16])
    }

    /// Smooth ground of one material whose height is `h` at `z`.
    fn plain(surface: Surface, wet: f32, h: impl Fn(f32) -> f32) -> impl Fn(P) -> Under {
        move |p| Under { ground: 800.0, above: h(p[1]), surface, grip: surface.grip(wet), drag: surface.drag(), depth: 0.0 }
    }

    fn road() -> impl Fn(P) -> Under {
        plain(Surface::Asphalt, 0.0, |_| 0.0)
    }

    /// Rises `grade` metres a metre toward the north.
    fn hill(grade: f32) -> impl Fn(P) -> Under {
        move |p| Under { ground: 3000.0 - p[1] * grade, ..road()(p) }
    }

    fn at_speed(v: f32) -> Scooter {
        let mut s = Scooter::new(2000.0, 2000.0, 0.0, &flat());
        (s.speed, s.tread, s.still) = (v, v, 0.0);
        s
    }

    fn standing(under: &impl Fn(P) -> Under) -> Scooter {
        let mut s = at_speed(0.0);
        s.wheels = s.axles().map(|p| Corner::resting(under(p).ground));
        s.settle();
        s
    }

    fn ride(s: &mut Scooter, c: Controls, seconds: f32, under: &impl Fn(P) -> Under) {
        for _ in 0..(seconds / DT).round() as usize {
            s.step(c, DT, under);
        }
    }

    /// Metres to a stand from `v`, and the most it slipped.
    fn stopping(v: f32, under: &impl Fn(P) -> Under) -> (f32, f32) {
        let (mut s, mut slip) = (at_speed(v), 0.0f32);
        for _ in 0..1200 {
            s.step(STOP, DT, under);
            slip = slip.max(s.slip);
            if s.speed <= 0.0 {
                break;
            }
        }
        (2000.0 - s.z, slip)
    }

    #[test]
    fn every_machine_rides_as_its_kind_does() {
        // Seconds to 60 km/h, top speed in m/s, and metres to a stand from 60 km/h.
        for (b, sprint, top, stop) in [(&COMMUTER, 3.5..7.5, 25.0..34.0, 13.0..24.0), (&CLASSIC, 3.5..7.5, 28.0..36.0, 13.0..24.0), (&ROADSTER, 2.0..4.5, 35.0..48.0, 13.0..22.0), (&NAKED, 2.2..5.0, 30.0..43.0, 13.0..22.0)] {
            let mut s = Scooter { build: b, ..standing(&road()) };
            let mut t = 0.0;
            while s.speed < 16.7 && t < 20.0 {
                s.step(FULL, DT, &road());
                t += DT;
                assert!(s.wheels[0].load > 0.0, "front wheel down");
            }
            assert!(sprint.contains(&t), "{} kg: 60 km/h in {t} s", b.mass);
            ride(&mut s, FULL, 60.0, &road());
            assert!(top.contains(&s.speed), "{} kg: top {} m/s", b.mass, s.speed);
            let mut s = Scooter { build: b, ..at_speed(16.7) };
            while s.speed > 0.0 {
                s.step(STOP, DT, &road());
            }
            assert!(stop.contains(&(2000.0 - s.z)), "{} kg: stops in {} m", b.mass, 2000.0 - s.z);
            let mut s = Scooter { build: b, ..at_speed(12.0) };
            ride(&mut s, Controls { throttle: 0.4, brake: 0.0, steer: 1.0 }, 1.5, &road());
            assert!((0.55..0.86).contains(&s.lean) && s.lean.is_finite(), "{} kg: leans {}", b.mass, s.lean);
        }
    }

    #[test]
    fn it_is_quick_off_the_line_and_tops_out_like_a_small_scooter() {
        let mut s = standing(&road());
        ride(&mut s, FULL, 4.0, &road());
        assert!((10.0..14.0).contains(&s.speed), "after 4 s: {} m/s", s.speed);
        assert!(s.z < 2000.0 && (s.x - 2000.0).abs() < 1e-3, "north, and straight");
        ride(&mut s, FULL, 60.0, &road());
        assert!((19.0..23.5).contains(&s.speed), "top speed {} m/s", s.speed);
    }

    #[test]
    fn it_stops_from_50_in_about_15_metres_dry_and_clearly_longer_wet_or_on_dirt() {
        let (dry, slip) = stopping(13.9, &road());
        assert!((13.5..16.5).contains(&dry) && slip < 0.4, "dry {dry} m, slip {slip}");
        let (wet, slip) = stopping(13.9, &plain(Surface::Asphalt, 1.0, |_| 0.0));
        assert!(wet > dry * 1.2 && slip > 0.4, "wet {wet} m, slip {slip}");
        let (dirt, slip) = stopping(13.9, &plain(Surface::Dirt, 0.0, |_| 0.0));
        assert!(dirt > dry * 1.25 && slip > 0.5, "dirt {dirt} m, slip {slip}");
    }

    #[test]
    fn the_turn_follows_from_the_lean_and_the_speed() {
        for v in [6.0, 9.0, 14.0] {
            let mut s = at_speed(v);
            let steer = Controls { steer: 0.6, throttle: 0.3, brake: 0.0 };
            ride(&mut s, steer, 2.5, &road());
            let (h, v) = (s.heading, s.speed);
            ride(&mut s, steer, 0.2, &road());
            let rate = (s.heading - h) / 0.2;
            let radius = v / rate;
            let ideal = v * v / (CARVE * 9.81 * s.lean.tan());
            assert!((radius / ideal - 1.0).abs() < 0.08, "at {v} m/s leaning {} it turns in {radius} m, not {ideal}", s.lean);
        }
    }

    #[test]
    fn leaning_takes_time_and_begins_with_a_hint_of_countersteer() {
        let mut s = at_speed(13.0);
        let left = Controls { steer: 1.0, throttle: 0.4, brake: 0.0 };
        ride(&mut s, left, 0.1, &road());
        assert!(s.heading >= 0.0 && s.bar < 0.0 && s.lean > 0.0, "first the bars go the other way, and it never does: {s:?}");
        assert!(s.lean < 0.35, "it can't snap over: {}", s.lean);
        ride(&mut s, left, 0.7, &road());
        assert!(s.lean > 0.6 && s.heading > 0.5, "then it is over and turning: {} {}", s.lean, s.heading);
        ride(&mut s, Controls { throttle: 0.4, ..Default::default() }, 1.2, &road());
        assert!(s.lean.abs() < 0.04, "and stands up again: {}", s.lean);
    }

    #[test]
    fn at_walking_pace_the_bars_turn_it_in_a_lane_and_never_on_the_spot() {
        let mut s = standing(&road());
        ride(&mut s, Controls { steer: 1.0, ..Default::default() }, 1.0, &road());
        assert_eq!((s.heading, s.x), (0.0, 2000.0));
        let (mut lo, mut hi) = (s.x, s.x);
        for _ in 0..600 {
            let throttle = if s.speed < 1.6 { 0.35 } else { 0.0 };
            s.step(Controls { steer: 1.0, throttle, brake: 0.0 }, DT, &road());
            (lo, hi) = (lo.min(s.x), hi.max(s.x));
        }
        assert!(s.heading > 3.2 && hi - lo < 5.5, "a U-turn in {} m, turned {}", hi - lo, s.heading);
    }

    #[test]
    fn a_hard_brake_turning_on_dirt_steps_the_tail_out_and_letting_go_brings_it_back() {
        let dirt = plain(Surface::Dirt, 0.0, |_| 0.0);
        let mut s = at_speed(12.0);
        ride(&mut s, Controls { steer: 0.7, throttle: 0.3, brake: 0.0 }, 0.8, &dirt);
        assert!(s.slip < 0.2, "it holds before the brake: {}", s.slip);
        ride(&mut s, Controls { steer: 0.7, throttle: 0.0, brake: 1.0 }, 0.7, &dirt);
        assert!(s.drift > 0.12 && s.slip > 0.4, "the tail comes round: {} slip {}", s.drift, s.slip);
        let out = s.drift;
        ride(&mut s, Controls { steer: -0.3, throttle: 0.2, brake: 0.0 }, 0.9, &dirt);
        assert!(s.drift.abs() < out * 0.25 && s.slip < 0.2 && s.speed > 1.0, "caught: {} slip {}", s.drift, s.slip);
    }

    #[test]
    fn it_dives_under_the_brake_and_squats_under_power() {
        let mut s = at_speed(13.0);
        ride(&mut s, STOP, 0.6, &road());
        assert!(s.pitch < -0.03 && s.wheels[0].dip(&FORK) > 0.02, "nose down {}", s.pitch);
        let mut s = standing(&road());
        ride(&mut s, FULL, 0.7, &road());
        assert!(s.pitch > 0.012, "nose up {}", s.pitch);
    }

    #[test]
    fn a_speed_breaker_lifts_it_off_when_fast_and_only_rocks_it_when_slow() {
        let hump = |z: f32| crate::surface::Hump::rise(z - 1980.0);
        let over = |v: f32| {
            let (mut s, mut air, mut hit, mut high) = (at_speed(v), 0.0f32, 0.0f32, 0.0f32); // over one of the city's own
            for _ in 0..(40.0 / v / DT) as usize {
                let throttle = if s.speed < v { 0.5 } else { 0.0 };
                s.step(Controls { throttle, ..Default::default() }, DT, &plain(Surface::Asphalt, 0.0, hump));
                (air, hit, high) = (air.max(s.aloft), hit.max(s.landed), high.max(s.y - 800.0));
            }
            assert!(s.speed > v * 0.7, "it rides on: {}", s.speed);
            (air, hit, high)
        };
        let (air, _, high) = over(3.0);
        assert!(air == 0.0 && high < 0.13, "slow: {air} s up, {high} m");
        let (air, hit, high) = over(16.0);
        assert!(air > 0.1 && air < 0.7 && hit > 0.3 && high < 0.5, "fast: {air} s up, landing at {hit} m/s, {high} m high");
    }

    #[test]
    fn a_kerb_knocks_it_and_costs_speed_but_never_throws_it() {
        let kerb = plain(Surface::Paving, 0.0, |z| if z < 1990.0 { 0.13 } else { 0.0 });
        for v in [2.5, 6.0, 12.0] {
            let (mut s, mut high) = (at_speed(v), 0.0f32);
            for _ in 0..(20.0 / v / DT) as usize {
                s.step(Controls { throttle: 0.2, ..Default::default() }, DT, &kerb);
                high = high.max(s.y - 800.13);
            }
            assert!(s.z < 1989.0 && high < 0.3, "at {v}: up to {high} m over the footpath, {s:?}");
            assert!((s.wheels[0].over - 0.13).abs() < 0.01);
        }
    }

    #[test]
    fn no_slope_or_kerb_gives_it_energy() {
        // Down into a dip and up the other side, the engine closed: never higher than it came from.
        let bowl = |p: P| Under { ground: 800.0 + 0.0008 * (p[1] - 1900.0).powi(2), ..road()(p) };
        let mut s = standing(&bowl);
        s.speed = 1.0;
        let energy = |s: &Scooter| 9.81 * bowl([s.x, s.z]).ground + s.speed * s.speed / 2.0;
        let first = energy(&s);
        for _ in 0..3600 {
            s.step(Controls::default(), DT, &bowl);
            assert!(energy(&s) < first + 0.15, "{} over {first}", energy(&s));
        }
        // Coasting over a field of steps it never once speeds up.
        let steps = plain(Surface::Asphalt, 0.0, |z| if (z / 3.0).floor() as i32 % 2 == 0 { 0.1 } else { 0.0 });
        let mut s = at_speed(10.0);
        for _ in 0..240 {
            let was = s.speed;
            s.step(Controls::default(), DT, &steps);
            assert!(s.speed <= was, "{was} to {}", s.speed);
        }
    }

    #[test]
    fn the_lake_stops_it_in_a_few_metres_and_lets_it_out_again() {
        // The water begins at z 1980 and deepens northward.
        let shore = |p: P| Under { depth: ((1980.0 - p[1]) * 0.4).max(0.0), ground: 800.0 - ((1980.0 - p[1]) * 0.4).clamp(0.0, 0.3), ..plain(Surface::Dirt, 0.0, |_| 0.0)(p) };
        let mut s = at_speed(16.0);
        ride(&mut s, FULL, 4.0, &shore);
        assert!(s.speed < 0.05 && (1974.0..1979.5).contains(&s.z), "{} at {}", s.speed, s.z);
        ride(&mut s, STOP, 7.0, &shore);
        assert!(s.z > 1981.0, "backed out to {}", s.z);
    }

    #[test]
    fn no_grassy_bank_is_too_steep_to_ride_out_of() {
        let bank = |p: P| Under { grip: Surface::Grass.grip(1.0), drag: Surface::Grass.drag(), ..hill(0.6)(p) };
        let mut s = standing(&bank);
        ride(&mut s, FULL, 4.0, &bank);
        assert!(s.z < 1997.5 && s.speed < 3.0, "{} {}", s.z, s.speed);
    }

    #[test]
    fn hills_slow_it_going_up() {
        let (mut up, mut level) = (standing(&hill(0.1)), standing(&road()));
        ride(&mut up, FULL, 4.0, &hill(0.1));
        ride(&mut level, FULL, 4.0, &road());
        assert!(up.speed < level.speed - 1.0 && up.speed > 4.0, "uphill {} vs level {}", up.speed, level.speed);
    }

    #[test]
    fn parked_it_never_stirs_on_a_gentle_slope_but_rolls_down_a_steep_one() {
        for hz in [30.0, 60.0, 144.0] {
            let gentle = hill(0.1);
            let mut s = standing(&gentle);
            for _ in 0..(6.0 * hz) as usize {
                s.step(Controls::default(), 1.0 / hz, &gentle);
            }
            assert_eq!((s.speed, s.z), (0.0, 2000.0));
            let y = s.y;
            for _ in 0..120 {
                s.step(Controls::default(), 1.0 / hz, &gentle);
                assert!((s.y - y).abs() < 5e-4, "it trembles at {hz} Hz");
            }
        }
        let steep = hill(0.4);
        let mut s = standing(&steep);
        ride(&mut s, Controls::default(), 2.0, &steep);
        assert!(s.speed < -1.0, "rolls back down: {}", s.speed);
    }

    #[test]
    fn it_stops_before_it_backs_up_and_rolls_out_by_itself() {
        let mut s = at_speed(4.0);
        ride(&mut s, STOP, 0.9, &road());
        assert_eq!(s.speed, 0.0, "a stand first");
        ride(&mut s, STOP, 2.0, &road());
        assert!(s.speed < -1.0 && s.speed >= -REVERSE_SPEED - 0.01, "then backwards: {}", s.speed);
        let mut s = at_speed(2.0);
        ride(&mut s, Controls::default(), 5.0, &road());
        assert_eq!(s.speed, 0.0);
    }

    #[test]
    fn the_same_ride_repeats_exactly_and_hardly_depends_on_the_tick() {
        let script = [Controls { throttle: 1.0, steer: 0.3, brake: 0.0 }, Controls { brake: 0.5, steer: -1.0, throttle: 0.0 }];
        let run = |hz: f32| {
            let mut s = standing(&road());
            for k in 0..(6.0 * hz) as usize {
                s.step(script[(k as f32 / hz / 1.5) as usize % 2], 1.0 / hz, &road());
            }
            s
        };
        assert_eq!(run(60.0), run(60.0));
        let (a, b) = (run(60.0), run(120.0));
        assert!((a.x - b.x).hypot(a.z - b.z) < 1.5, "{} {} or {} {}", a.x, a.z, b.x, b.z);
    }

    #[test]
    fn a_knock_shoves_it_aside_turns_it_and_is_soon_over() {
        let mut s = at_speed(8.0);
        s.knocked([2000.0, 2000.0], [-3.0, -4.0], 1.5); // north and to its left (west)
        assert!((s.speed - 4.0).abs() < 1e-4);
        ride(&mut s, Controls::default(), 1.0, &road());
        assert!(s.x < 1999.3 && s.heading > 0.1, "shoved to {} and turned {}", s.x, s.heading);
        assert_eq!((s.shoved, s.spun), (0.0, 0.0));
        assert!(s.lean.abs() < 0.5, "and the rider holds it up: {}", s.lean);
    }

    /// `k2-engine test` prints these; nothing to check.
    #[test]
    #[ignore = "a table to plot, not a check"]
    fn plots() {
        let wet = |w| plain(Surface::Asphalt, w, |_| 0.0);
        let rides: [(&str, f32, f32, &[(f32, Controls)]); 3] = [
            ("corner", 11.0, 0.0, &[(0.5, Controls { throttle: 0.4, brake: 0.0, steer: 0.0 }), (1.8, Controls { throttle: 0.4, brake: 0.0, steer: 1.0 }), (1.5, Controls { throttle: 0.4, brake: 0.0, steer: 0.0 })]),
            ("stop-dry", 13.9, 0.0, &[(0.3, Controls { throttle: 0.0, brake: 0.0, steer: 0.0 }), (3.0, STOP)]),
            ("stop-wet-turning", 13.9, 1.0, &[(0.8, Controls { throttle: 0.3, brake: 0.0, steer: 0.6 }), (0.9, Controls { throttle: 0.0, brake: 1.0, steer: 0.6 }), (1.5, Controls { throttle: 0.2, brake: 0.0, steer: 0.0 })]),
        ];
        for (name, v, w, script) in rides {
            let (mut s, mut t) = (at_speed(v), 0.0);
            for &(seconds, c) in script {
                for _ in 0..(seconds / DT) as usize {
                    s.step(c, DT, &wet(w));
                    t += DT;
                    println!("PLOT,{name},{t:.3},{:.3},{:.4},{:.4},{:.4},{:.4},{:.3},{:.4},{:.4},{:.4}", s.speed, s.lean, s.heading, s.bar, s.drift, s.slip, s.pitch, s.wheels[0].dip(&FORK), s.wheels[1].dip(&SHOCK));
                }
            }
        }
    }
}
