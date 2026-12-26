//! What happens when vehicles touch: two boxes meeting on the road trade speed and spin as solid bodies do, and a
//! machine nobody drives slides to rest, a two-wheeler falling over if it was hit hard enough.
//! Everything is seen from above, with the points and headings of `traffic`.

use crate::collide::Walls;
use crate::traffic::{P, add, dist, dot, facing, left, lerp, mul, sub, unit};

const G: f32 = 9.81;
/// How hard tyres hold a machine sliding any way at all, and one lying on its side, in g.
pub(crate) const TYRES: f32 = 0.6;
pub(crate) const LYING: f32 = 0.45;
/// A two-wheeler hit harder than this goes over, m/s, and lies this far on its side, radians.
pub(crate) const TOPPLES: f32 = 2.0;
pub(crate) const FALLEN: f32 = 1.35;

/// A vehicle as a solid box on the ground.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Body {
    pub at: P,
    pub heading: f32,
    /// Velocity over the ground, m/s, and how fast it turns, rad/s (positive to the left).
    pub vel: P,
    pub spin: f32,
    /// Kilos.
    pub mass: f32,
    /// Half its length and half its width, metres.
    pub half: [f32; 2],
}

impl Body {
    /// How hard it is to turn, kg m².
    fn inertia(&self) -> f32 {
        self.mass * (self.half[0] * self.half[0] + self.half[1] * self.half[1]) / 3.0
    }

    /// How far it reaches from its middle along direction `d`.
    pub(crate) fn extent(&self, d: P) -> f32 {
        let f = facing(self.heading);
        dot(f, d).abs() * self.half[0] + dot(left(f), d).abs() * self.half[1]
    }

    /// The point of the box closest to `p` (`p` itself inside it).
    pub(crate) fn closest(&self, p: P) -> P {
        let (f, rel, [l, w]) = (facing(self.heading), sub(p, self.at), self.half);
        add(self.at, add(mul(f, dot(rel, f).clamp(-l, l)), mul(left(f), dot(rel, left(f)).clamp(-w, w))))
    }

    /// Whether it is close enough to `o` that they could touch.
    pub(crate) fn near(&self, o: &Body) -> bool {
        dist(self.at, o.at) < self.half[0] + self.half[1] + o.half[0] + o.half[1]
    }

    /// Velocity of the part of it that is `arm` from its middle.
    fn moving(&self, arm: P) -> P {
        add(self.vel, mul(left(arm), self.spin))
    }

    /// How much a push along `n` at `arm` moves that part of it, per unit of push.
    fn give(&self, arm: P, n: P) -> f32 {
        let turn = dot(left(arm), n);
        1.0 / self.mass + turn * turn / self.inertia()
    }

    fn push(&mut self, arm: P, by: P) {
        self.vel = add(self.vel, mul(by, 1.0 / self.mass));
        self.spin += dot(left(arm), by) / self.inertia();
    }

    /// Out of the house walls, losing the speed into them; returns how far it was moved.
    pub(crate) fn keep_out(&mut self, walls: &Walls) -> P {
        let (f, [l, w], was) = (facing(self.heading), self.half, self.at);
        let n = (l / w).ceil() as i32; // circles close enough together that no corner of a house slips in between
        for k in 0..=n {
            let arm = mul(f, (l - w) * (2.0 * k as f32 / n as f32 - 1.0));
            let d = walls.push(add(self.at, arm), w, 0.0);
            if d == [0.0; 2] {
                continue;
            }
            self.at = add(self.at, d);
            let out = unit(d);
            let arm = sub(arm, mul(out, w));
            let into = -dot(self.moving(arm), out);
            if into > 0.0 {
                let before = dot(self.vel, out);
                self.push(arm, mul(out, into / self.give(arm, out)));
                // Its tail slapping the wall doesn't throw it back off.
                let back = dot(self.vel, out) - before.max(0.0);
                self.vel = sub(self.vel, mul(out, back.max(0.0)));
            }
        }
        sub(self.at, was)
    }

    /// Slides on for `dt` seconds with nobody driving, held back by `grip` g, to an exact stop.
    pub(crate) fn skid(&mut self, grip: f32, walls: Option<&Walls>, dt: f32) {
        let v = self.vel[0].hypot(self.vel[1]);
        // In steps too short to pass through a wall.
        let steps = (v * dt / (self.half[1] * 0.5)).ceil().max(1.0);
        for _ in 0..steps as usize {
            self.at = add(self.at, mul(self.vel, dt / steps));
            self.heading += self.spin * dt / steps;
            if let Some(w) = walls {
                self.keep_out(w);
            }
        }
        let v = self.vel[0].hypot(self.vel[1]);
        let drop = grip * G * dt;
        self.vel = if v > drop { mul(self.vel, 1.0 - drop / v) } else { [0.0; 2] };
        // The same grip, on average about half its length from the middle.
        let drop = drop * self.mass * self.half[0] * 0.53 / self.inertia();
        self.spin -= self.spin.clamp(-drop, drop);
    }
}

/// If the two boxes overlap, pushes them apart, the lighter one further, and trades the blow between them at the
/// point where they touch. Returns how fast they were closing there, m/s.
pub fn meet(a: &mut Body, b: &mut Body) -> Option<f32> {
    if !a.near(b) {
        return None;
    }
    // The way out is where they overlap least.
    let (rel, fa, fb) = (sub(b.at, a.at), facing(a.heading), facing(b.heading));
    let (mut deep, mut n) = (f32::INFINITY, [0.0; 2]);
    for axis in [fa, left(fa), fb, left(fb)] {
        let along = dot(rel, axis);
        let over = a.extent(axis) + b.extent(axis) - along.abs();
        if over <= 0.0 {
            return None;
        }
        if over < deep {
            (deep, n) = (over, if along < 0.0 { mul(axis, -1.0) } else { axis });
        }
    }
    // They touch in the middle of the corners that are in the other box; lying across each other, between them.
    let (mut sum, mut count) = ([0.0; 2], 0.0);
    for (x, y) in [(&*a, &*b), (&*b, &*a)] {
        for (i, j) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
            let f = facing(x.heading);
            let corner = add(x.at, add(mul(f, x.half[0] * i), mul(left(f), x.half[1] * j)));
            if dist(y.closest(corner), corner) < 0.01 {
                (sum, count) = (add(sum, corner), count + 1.0);
            }
        }
    }
    let at = if count > 0.0 { mul(sum, 1.0 / count) } else { lerp(a.closest(b.at), b.closest(a.at), 0.5) };
    let (ra, rb) = (sub(at, a.at), sub(at, b.at));
    let closing = dot(sub(a.moving(ra), b.moving(rb)), n);
    if closing > 0.0 {
        // Metal gives: hardly any bounce, less the harder the hit.
        let blow = closing * (1.0 + 0.15 / (1.0 + 0.1 * closing)) / (a.give(ra, n) + b.give(rb, n));
        a.push(ra, mul(n, -blow));
        b.push(rb, mul(n, blow));
        // Then they scrape: never more than stops the scraping, so no energy comes from nowhere.
        let t = left(n);
        let scrape = (dot(sub(a.moving(ra), b.moving(rb)), t) / (a.give(ra, t) + b.give(rb, t))).clamp(-0.35 * blow, 0.35 * blow);
        a.push(ra, mul(t, -scrape));
        b.push(rb, mul(t, scrape));
    }
    let apart = (deep + 1e-3) / (a.mass + b.mass); // a hair more, so that at rest they don't touch again
    a.at = sub(a.at, mul(n, apart * b.mass));
    b.at = add(b.at, mul(n, apart * a.mass));
    Some(closing.max(0.0))
}

/// A two-wheeler going over to `side` (1 left, -1 right): slowly at first, down in half a second.
pub(crate) fn topple(fall: f32, side: f32, dt: f32) -> f32 {
    (fall + side * (0.9 + 3.6 * fall.abs()) * dt).clamp(-FALLEN, FALLEN)
}

/// A machine nobody drives, standing with its brakes on until something hits it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Loose {
    pub body: Body,
    pub two_wheeled: bool,
    /// How far it lies on its side, radians: positive to its left, 0 standing.
    pub fall: f32,
    /// Which way it is going over, 1 left or -1 right; 0 while it stands.
    side: f32,
}

impl Loose {
    pub fn new(at: P, heading: f32, mass: f32, half: [f32; 2], two_wheeled: bool) -> Self {
        Loose { body: Body { at, heading, mass, half, ..Default::default() }, two_wheeled, ..Default::default() }
    }

    /// After `meet`: hit at `closing` m/s by something at `from`, a two-wheeler falls away from it, for good.
    pub fn knock(&mut self, closing: f32, from: P) {
        if self.two_wheeled && closing > TOPPLES && self.side == 0.0 {
            self.side = if dot(sub(from, self.body.at), left(facing(self.body.heading))) > 0.0 { -1.0 } else { 1.0 };
        }
    }

    /// One tick of sliding and falling, kept out of the houses.
    pub fn step(&mut self, walls: Option<&Walls>, dt: f32) {
        if self.resting() {
            return;
        }
        self.fall = topple(self.fall, self.side, dt);
        self.body.skid(if self.side == 0.0 { TYRES } else { LYING }, walls, dt);
    }

    /// Whether it has come to rest: until it is hit again, `step` leaves it exactly as it is.
    pub fn resting(&self) -> bool {
        self.body.vel == [0.0; 2] && self.body.spin == 0.0 && self.fall == self.side * FALLEN
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::seed::hash;
    use std::f32::consts::{FRAC_PI_2, PI, TAU};

    const DT: f32 = 1.0 / crate::TICK_HZ as f32;

    fn body(at: P, heading: f32, speed: f32, mass: f32, half: [f32; 2]) -> Body {
        Body { at, heading, vel: mul(facing(heading), speed), spin: 0.0, mass, half }
    }
    fn car(at: P, heading: f32, speed: f32) -> Body {
        body(at, heading, speed, 1050.0, [1.85, 0.8])
    }
    fn scooter(at: P, heading: f32, speed: f32) -> Body {
        body(at, heading, speed, 185.0, [0.9, 0.375])
    }

    /// Momentum along x and z and about the origin, and kinetic energy, of the two together.
    fn totals(two: [&Body; 2]) -> ([f64; 3], f64) {
        let (mut m, mut e) = ([0.0; 3], 0.0);
        for b in two {
            let [x, z, vx, vz, w, mass, i] = [b.at[0], b.at[1], b.vel[0], b.vel[1], b.spin, b.mass, b.inertia()].map(f64::from);
            m = [m[0] + mass * vx, m[1] + mass * vz, m[2] + mass * (z * vx - x * vz) + i * w];
            e += 0.5 * mass * (vx * vx + vz * vz) + 0.5 * i * w * w;
        }
        (m, e)
    }

    #[test]
    fn momentum_is_kept_and_energy_never_grows() {
        let mut touched = 0;
        for k in 0..4000 {
            let r = |j: i32, lo: f32, hi: f32| lo + (hi - lo) * hash(k, j, 77);
            let one = |j: i32| Body {
                at: [r(j, -3.0, 3.0), r(j + 1, -3.0, 3.0)],
                heading: r(j + 2, -PI, PI),
                vel: [r(j + 3, -25.0, 25.0), r(j + 4, -25.0, 25.0)],
                spin: r(j + 5, -4.0, 4.0),
                mass: r(j + 6, 150.0, 9500.0),
                half: [r(j + 7, 0.9, 4.5), r(j + 8, 0.35, 1.25)],
            };
            let (a, b) = (one(0), one(10));
            let (mut a1, mut b1) = (a, b);
            let Some(closing) = meet(&mut a1, &mut b1) else {
                assert!(a1 == a && b1 == b);
                continue;
            };
            touched += 1;
            assert!(closing >= 0.0);
            // Before they are moved apart: the blow alone.
            let ((m0, e0), (m1, e1)) = (totals([&a, &b]), totals([&Body { at: a.at, ..a1 }, &Body { at: b.at, ..b1 }]));
            assert!(e1 <= e0 * (1.0 + 1e-5), "{k}: energy {e0} -> {e1}");
            for i in 0..3 {
                assert!((m1[i] - m0[i]).abs() < 1e-4 * (e0 * 2.0 * f64::from(a.mass + b.mass)).sqrt().max(1.0), "{k}: momentum {m0:?} -> {m1:?}");
            }
            let middle = |a: &Body, b: &Body| lerp(a.at, b.at, b.mass / (a.mass + b.mass));
            assert!(dist(middle(&a, &b), middle(&a1, &b1)) < 1e-3, "pushed apart about their common middle");
            assert!(meet(&mut a1, &mut b1).is_none(), "{k}: still overlapping");
        }
        assert!(touched > 1500, "{touched}");
    }

    #[test]
    fn head_on_both_stop() {
        let (mut a, mut b) = (car([0.0, 0.0], 0.0, 10.0), car([0.0, -3.6], PI, 10.0));
        let closing = meet(&mut a, &mut b).unwrap();
        assert!((closing - 20.0).abs() < 1e-3);
        assert!(a.vel[1].abs() < 1.5 && b.vel[1].abs() < 1.5 && a.vel[1] >= 0.0 && b.vel[1] <= 0.0, "{:?} {:?}", a.vel, b.vel);
        assert!(a.spin.abs() < 0.01 && b.spin.abs() < 0.01);
        assert!(dist(a.at, b.at) >= 3.7);
    }

    #[test]
    fn hit_behind_its_middle_from_the_side_it_spins() {
        // Northbound, struck on its right side near the tail by one going west: the tail goes left, the nose right.
        let (mut a, mut b) = (car([0.0, 0.0], 0.0, 8.0), car([2.6, 1.3], FRAC_PI_2, 12.0));
        assert!(meet(&mut a, &mut b).unwrap() > 11.0);
        assert!(a.spin < -1.0, "spin {}", a.spin);
        assert!(a.vel[0] < -3.0, "shoved west: {:?}", a.vel);
    }

    #[test]
    fn a_glancing_hit_keeps_most_speed() {
        let (mut a, mut b) = (car([0.0, 0.0], 0.0, 12.0), car([1.55, -1.0], 0.1, 6.0));
        let closing = meet(&mut a, &mut b).unwrap();
        assert!(closing < 2.0, "{closing}");
        assert!(-a.vel[1] > 11.0 && a.spin.abs() < 1.0, "{a:?}");
    }

    #[test]
    fn a_scooter_stops_at_a_bus_that_hardly_notices() {
        let (mut s, mut bus) = (scooter([0.0, 0.0], 0.0, 12.0), body([0.0, -2.1], FRAC_PI_2, 0.0, 9500.0, [4.55, 1.25]));
        assert!(meet(&mut s, &mut bus).unwrap() > 11.9);
        assert!(s.vel[1].abs() < 1.5, "{:?}", s.vel);
        assert!(bus.vel[0].hypot(bus.vel[1]) < 0.35 && bus.spin.abs() < 0.05, "{bus:?}");
    }

    #[test]
    fn a_heap_of_them_comes_apart_and_stops() {
        for k in 0..60 {
            let mut heap: Vec<Loose> = (0..5)
                .map(|i| {
                    let r = |j: i32| hash(k, i * 10 + j, 5);
                    let mut l = Loose::new([r(0) * 5.0, r(1) * 5.0], r(2) * TAU, 185.0 + 2000.0 * r(3), [0.9 + 2.0 * r(4), 0.4 + 0.6 * r(5)], false);
                    l.body.vel = [r(6) * 20.0 - 10.0, r(7) * 20.0 - 10.0];
                    l
                })
                .collect();
            let mut last = 0;
            for t in 0..300 {
                heap.iter_mut().for_each(|l| l.step(None, DT));
                for i in 0..heap.len() {
                    let (a, b) = heap.split_at_mut(i + 1);
                    for o in b {
                        if meet(&mut a[i].body, &mut o.body).is_some() {
                            last = t;
                        }
                    }
                }
            }
            assert!(last < 240, "{k}: still touching at {last}");
            assert!(heap.iter().all(Loose::resting));
        }
    }

    #[test]
    fn a_parked_two_wheeler_falls_away_and_lies_exactly_still() {
        for (x, side) in [(-1.0f32, -1.0f32), (1.0, 1.0)] {
            // Hit from the west (its left, facing north) and from the east.
            let mut bike = Loose::new([0.0, 0.0], 0.0, 160.0, [1.0, 0.4], true);
            let mut hitter = car([x * 2.2, 0.0], x * FRAC_PI_2, 6.0);
            let closing = meet(&mut hitter, &mut bike.body).unwrap();
            bike.knock(closing, hitter.at);
            let mut fell = 0.0;
            for _ in 0..240 {
                bike.step(None, DT);
                fell += if bike.fall.abs() < FALLEN { DT } else { 0.0 };
            }
            assert_eq!(bike.fall, side * FALLEN);
            assert!((0.4..0.6).contains(&fell), "down in {fell} s");
            assert!(bike.resting() && bike.body.at[0] * x < -1.0, "{:?}", bike.body);
            let was = bike;
            bike.step(None, DT);
            assert_eq!(bike, was);
        }
        let mut bike = Loose::new([0.0, 0.0], 0.0, 160.0, [1.0, 0.4], true);
        bike.knock(1.5, [1.0, 0.0]);
        bike.step(None, DT);
        assert_eq!(bike.fall, 0.0, "a nudge leaves it standing");
        let mut car = Loose::new([0.0, 0.0], 0.0, 1050.0, [1.85, 0.8], false);
        car.knock(15.0, [1.0, 0.0]);
        assert!(car.resting() && car.fall == 0.0);
    }

    #[test]
    fn a_slide_into_a_house_ends_at_its_wall() {
        let walls = Walls::new(&[(vec![[5.0, -10.0], [15.0, -10.0], [15.0, 10.0], [5.0, 10.0]], 6.0)]);
        for (k, fast) in [(0, 15.0), (1, 28.0), (2, 40.0)] {
            let mut l = Loose::new([0.0, 0.0], 0.4 * k as f32, 160.0, [1.0, 0.4], true);
            l.body.vel = [fast, 1.0];
            for _ in 0..400 {
                l.step(Some(&walls), DT);
                assert!(!walls.inside(l.body.at) && l.body.at[0] < 4.61, "{:?}", l.body.at);
            }
            assert!(l.resting() && l.body.at[0] > 2.5, "{:?}", l.body);
        }
    }
}
