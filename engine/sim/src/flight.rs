//! Flying from airports (docs/specs/shared-world.md S7, S8): which way a runway is used, where flying ends (a
//! crash or leaving the map puts the plane back on its runway), the Phewa ring flight's gates, and the scenic
//! passenger flight, an autopilot path that never comes near the ground except on the runway.
//!
//! Points are `[x, z]` on the ground and `[x, y, z]` in the air, in a city's metres (x east, z south, y up).

use crate::shape::P;

/// Above this, or past the edges of the map, a flight is over: back to the runway.
pub const CEILING: f32 = 9_000.0;

/// A runway's centre line and width, in metres.
#[derive(Clone, Debug, PartialEq)]
pub struct Runway {
    pub ends: [P; 2],
    pub width: f32,
}

impl Runway {
    pub fn length(&self) -> f32 {
        dist(self.ends[0], self.ends[1])
    }

    /// Which way to take off: from `start` toward `end`, the end with the lower ground beyond it, the way
    /// mountain airports take off downhill away from the hills and land uphill toward them.
    pub fn takeoff(&self, floor: impl Fn(f32, f32) -> f32) -> Takeoff {
        let ahead = |from: P, to: P| {
            let d = unit(from, to);
            (1..=8).map(|k| floor(to[0] + d[0] * 500.0 * k as f32, to[1] + d[1] * 500.0 * k as f32)).fold(f32::MIN, f32::max)
        };
        let [a, b] = self.ends;
        let (start, end) = if ahead(a, b) <= ahead(b, a) { (a, b) } else { (b, a) };
        let d = unit(start, end);
        Takeoff { start, end, dir: d, heading: heading(d) }
    }
}

/// A runway in the direction it is used.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Takeoff {
    /// The threshold the roll starts from, and the far end.
    pub start: P,
    pub end: P,
    /// Unit vector from `start` to `end`.
    pub dir: P,
    /// The plane's heading along it (0 north, growing to the left).
    pub heading: f32,
}

/// Whether a flight at (x, y, z) has left the flyable area: past `lo`..`hi` on the ground, or above `CEILING`.
pub fn lost(p: [f32; 3], lo: P, hi: P) -> bool {
    p[0] < lo[0] || p[0] > hi[0] || p[2] < lo[1] || p[2] > hi[1] || p[1] > CEILING
}

// ---- The ring flight -----------------------------------------------------------------------------------------

/// A course of rings to fly through in order, each facing along the course.
#[derive(Clone, Debug, PartialEq)]
pub struct Course {
    pub rings: Vec<[f32; 3]>,
    /// Unit normals, from each ring's neighbours.
    pub normals: Vec<[f32; 3]>,
    pub radius: f32,
}

/// How far from a ring's centre still counts as through it: a little past its rim, so a wingtip graze is fair.
const THROUGH: f32 = 1.25;
/// Crossing a ring's plane this far from it (in radii) counts as a miss; farther away it is just open sky.
const NEAR: f32 = 12.0;

impl Course {
    /// Rings at `centres`, facing from the ring before to the ring after; the first faces away from `start`.
    pub fn new(start: [f32; 3], centres: Vec<[f32; 3]>, radius: f32) -> Self {
        let n = centres.len();
        let normals = (0..n)
            .map(|k| {
                let a = if k == 0 { start } else { centres[k - 1] };
                let b = if k + 1 < n { centres[k + 1] } else { centres[k] };
                let d = sub(b, a);
                let d = if len(d) < 1e-3 { sub(centres[k], a) } else { d };
                scale(d, 1.0 / len(d).max(1e-6))
            })
            .collect();
        Self { rings: centres, normals, radius }
    }

    /// Where the segment `a`→`b` crosses ring `k`'s plane going forward, as the distance from its centre.
    fn crossing(&self, k: usize, a: [f32; 3], b: [f32; 3]) -> Option<f32> {
        let (c, n) = (self.rings[k], self.normals[k]);
        let (da, db) = (dot(sub(a, c), n), dot(sub(b, c), n));
        (da < 0.0 && db >= 0.0).then(|| {
            let t = da / (da - db);
            len(sub(add(a, scale(sub(b, a), t)), c))
        })
    }
}

/// One go at a course: which ring is next, how many were flown through, and the clock.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Run {
    pub next: usize,
    pub passed: u32,
    pub seconds: f32,
}

/// What a tick of a run did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gate {
    /// Flew through ring `k`.
    Through(usize),
    /// Went past ring `k` without flying through it.
    Missed(usize),
}

impl Run {
    pub fn done(&self, course: &Course) -> bool {
        self.next >= course.rings.len()
    }

    /// One fixed tick: the plane moved from `a` to `b`. Flying through the next ring passes it; crossing its plane
    /// near it but outside misses it; flying through the one after it misses the next and passes that one.
    pub fn step(&mut self, course: &Course, a: [f32; 3], b: [f32; 3], dt: f32) -> Option<Gate> {
        if self.done(course) {
            return None;
        }
        self.seconds += dt;
        let r = course.radius;
        let k = self.next;
        let through = |k: usize| course.crossing(k, a, b).is_some_and(|d| d <= r * THROUGH);
        if through(k) {
            self.next += 1;
            self.passed += 1;
            return Some(Gate::Through(k));
        }
        if k + 1 < course.rings.len() && through(k + 1) {
            self.next += 2;
            self.passed += 1;
            return Some(Gate::Through(k + 1));
        }
        if course.crossing(k, a, b).is_some_and(|d| d <= r * NEAR) {
            self.next += 1;
            return Some(Gate::Missed(k));
        }
        None
    }
}

// ---- The passenger flight ------------------------------------------------------------------------------------

/// The scenic flight's path, sampled every `STEP` metres along it: `[x, y, z, speed]`, from the take-off roll to
/// the stop after landing.
#[derive(Clone, Debug, PartialEq)]
pub struct Tour {
    pub path: Vec<[f32; 4]>,
    /// Indices where the wheels leave the runway and touch it again, and where the final approach starts (what
    /// skipping the flight jumps to).
    pub liftoff: usize,
    pub touchdown: usize,
    pub approach: usize,
}

const STEP: f32 = 10.0;
/// Height kept over the ground away from the runway, metres.
pub const CLEARANCE: f32 = 150.0;
/// Steepest climb the path takes to get over the ground, and steepest descent after it (steeper than the glide
/// path, so a path held up by a ridge always comes down onto it before the runway), rise per metre.
const CLIMB: f32 = 0.09;
const DESCENT: f32 = 0.18;
const CRUISE: f32 = 70.0;
/// The final approach: from this far out, down a 5.4° glide path (a mountain airport's steep approach).
const FINAL: f32 = 2_500.0;
const GLIDE: f32 = 0.095;

impl Tour {
    /// Takes off along `runway`, flies over `sights` (`[x, z, height above the ground]` each), turns onto a
    /// final approach and lands back on the same runway the same way, as traffic does with the wind.
    pub fn new(runway: &Takeoff, length: f32, sights: &[[f32; 3]], floor: impl Fn(f32, f32) -> f32) -> Self {
        let at = |p: P, along: f32| [p[0] + runway.dir[0] * along, p[1] + runway.dir[1] * along];
        let (s, e) = (runway.start, runway.end);
        let ground = |p: P| floor(p[0], p[1]);
        // Control points [x, y, z, speed]. The roll, the climb-out and the end of the final approach are
        // straight along the runway; the corners in between are rounded.
        let point = |p: P, y: f32, v: f32| [p[0], y, p[1], v];
        let lift = at(s, (length * 0.4).min(420.0));
        let touch = at(s, 200.0);
        let mut ctrl = vec![point(s, ground(s), 0.0), point(lift, ground(lift), 36.0), point(at(e, 600.0), ground(e) + 60.0, 50.0)];
        ctrl.extend(sights.iter().map(|q| point([q[0], q[1]], floor(q[0], q[1]) + q[2], CRUISE)));
        ctrl.extend([
            point(at(s, -FINAL), ground(s) + FINAL * GLIDE, 50.0),
            point(at(s, -250.0), ground(s) + 250.0 * GLIDE, 36.0),
            point(touch, ground(touch), 31.0),
            point(at(s, (length * 0.7).min(900.0)), ground(at(s, (length * 0.7).min(900.0))), 0.0),
        ]);
        let fixed: Vec<bool> = (0..ctrl.len()).map(|k| k < 2 || k + 3 >= ctrl.len()).collect();

        // Round the corners (Chaikin), leaving the fixed points where they are, then sample evenly.
        let (mut pts, mut fixed) = (ctrl.clone(), fixed);
        for _ in 0..5 {
            let (mut next, mut keep) = (vec![pts[0]], vec![fixed[0]]);
            for k in 0..pts.len() - 1 {
                let (a, b) = (pts[k], pts[k + 1]);
                if !fixed[k] {
                    next.push(mix(a, b, 0.25));
                    keep.push(false);
                }
                if fixed[k + 1] {
                    next.push(b);
                    keep.push(true);
                } else {
                    next.push(mix(a, b, 0.75));
                    keep.push(false);
                }
            }
            (pts, fixed) = (next, keep);
        }
        let mut path: Vec<[f32; 4]> = Vec::new();
        for w in pts.windows(2) {
            let n = (dist([w[0][0], w[0][2]], [w[1][0], w[1][2]]) / STEP).ceil().max(1.0) as usize;
            path.extend((0..n).map(|k| mix(w[0], w[1], k as f32 / n as f32)));
        }
        path.push(*pts.last().expect("a tour has points"));
        // Both lie on the runway twice, rolling out and rolling in: lift-off is the first pass, touchdown the last.
        let on = |q: P| move |p: &[f32; 4]| dist([p[0], p[2]], q) < 1.0;
        let liftoff = path.iter().position(on(lift)).expect("fixed points are on the path");
        let touchdown = path.iter().rposition(on(touch)).expect("fixed points are on the path");
        // The final approach: the last stretch within reach of the runway.
        let approach = (liftoff..touchdown).rev().find(|&k| dist([path[k][0], path[k][2]], s) > FINAL * 1.05).map_or(touchdown, |k| k + 1);

        // On the runway the wheels are on the ground, speeding up and slowing down evenly; in the air the path
        // keeps clear of the ground, more so away from the runway, climbing no steeper than `CLIMB` to get over a
        // ridge and coming down no steeper than `DESCENT` after it.
        let (top, landing, last) = (path[liftoff][3], path[touchdown][3], path.len() - 1);
        for (k, p) in path.iter_mut().enumerate() {
            let g = floor(p[0], p[2]);
            if k <= liftoff {
                p[1] = g;
                p[3] = top * (k as f32 / liftoff.max(1) as f32).sqrt();
            } else if k >= touchdown {
                p[1] = g;
                p[3] = landing * ((last - k) as f32 / (last - touchdown).max(1) as f32).sqrt();
            } else {
                let ramp = ((k - liftoff) as f32 * 0.06).min((touchdown - k) as f32 * 0.04) * STEP;
                p[1] = p[1].max(g + ramp.min(if k < approach { CLEARANCE } else { 15.0 }));
            }
        }
        for k in (liftoff + 1..approach).rev() {
            path[k][1] = path[k][1].max(path[k + 1][1] - CLIMB * STEP);
        }
        for k in liftoff + 1..touchdown {
            path[k][1] = path[k][1].max(path[k - 1][1] - DESCENT * STEP);
        }
        Self { path, liftoff, touchdown, approach }
    }
}

/// A passenger's seat on a tour: how far along it, and the plane's attitude, eased.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ride {
    /// Path index and the fraction toward the next sample.
    pub at: f32,
    pub bank: f32,
}

/// Where the plane is on a tour, and how it sits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub pos: [f32; 3],
    pub heading: f32,
    pub pitch: f32,
    pub bank: f32,
    pub speed: f32,
    pub on_ground: bool,
}

impl Ride {
    pub fn done(&self, tour: &Tour) -> bool {
        self.at >= (tour.path.len() - 1) as f32
    }

    /// Jumps to the final approach.
    pub fn skip(&mut self, tour: &Tour) {
        self.at = self.at.max(tour.approach as f32);
        self.bank = 0.0;
    }

    /// One fixed tick along the tour.
    pub fn step(&mut self, tour: &Tour, dt: f32) -> Pose {
        let last = tour.path.len() - 1;
        let sample = |at: f32| {
            let k = (at.floor() as usize).min(last - 1);
            mix(tour.path[k], tour.path[k + 1], (at - k as f32).clamp(0.0, 1.0))
        };
        let here = sample(self.at);
        // A rolling start and a rolling stop, never quite zero, so the path is always finished.
        self.at = (self.at + here[3].max(4.0) * dt / STEP).min(last as f32);
        let (p, q) = (sample(self.at), sample((self.at + 2.0).min(last as f32)));
        let (b, c) = (sample((self.at + 4.0).min(last as f32)), sample((self.at + 6.0).min(last as f32)));
        let d = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
        let flat = (d[0] * d[0] + d[2] * d[2]).sqrt();
        let h = heading([d[0], d[2]]);
        let h2 = heading([c[0] - b[0], c[2] - b[2]]);
        let on_ground = (self.at as usize) <= tour.liftoff || (self.at as usize) >= tour.touchdown;
        // A coordinated turn: bank from how fast the heading turns at this speed.
        let turn = wrap(h2 - h) / (4.0 * STEP).max(1e-3) * p[3];
        let want = if on_ground { 0.0 } else { (p[3] * turn / 9.81).atan().clamp(-0.5, 0.5) };
        self.bank += (want - self.bank) * (dt * 1.5).min(1.0);
        let attitude = if on_ground { 0.0 } else { 0.05 }; // the wing flies a little nose-up
        let pitch = if flat > 1e-3 { d[1].atan2(flat) + attitude } else { 0.0 };
        Pose { pos: [p[0], p[1], p[2]], heading: h, pitch, bank: self.bank, speed: p[3], on_ground }
    }
}

// ---- Small vector helpers ------------------------------------------------------------------------------------

fn dist(a: P, b: P) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

fn unit(a: P, b: P) -> P {
    let d = dist(a, b).max(1e-6);
    [(b[0] - a[0]) / d, (b[1] - a[1]) / d]
}

/// The heading (0 north, growing to the left) of a direction on the ground.
fn heading(d: P) -> f32 {
    (-d[0]).atan2(-d[1])
}

fn wrap(a: f32) -> f32 {
    (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

fn mix<const N: usize>(a: [f32; N], b: [f32; N], t: f32) -> [f32; N] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn scale(a: [f32; 3], k: f32) -> [f32; 3] {
    [a[0] * k, a[1] * k, a[2] * k]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn len(a: [f32; 3]) -> f32 {
    dot(a, a).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plane::{Plane, Stick};

    const DT: f32 = 1.0 / crate::TICK_HZ as f32;

    /// A valley floor at 800 m with a ridge to the north, rising to 2,600 m.
    fn hills(x: f32, z: f32) -> f32 {
        800.0 + (-z - 3_000.0).max(0.0) * 0.12 + (x * 0.004).sin() * 40.0
    }

    fn runway() -> Runway {
        Runway { ends: [[0.0, 0.0], [0.0, -1_400.0]], width: 30.0 }
    }

    #[test]
    fn takes_off_toward_the_low_ground() {
        let r = runway();
        // North rises: take off south, from the north end.
        let t = r.takeoff(hills);
        assert_eq!((t.start, t.end), ([0.0, -1_400.0], [0.0, 0.0]));
        assert!((t.heading.abs() - std::f32::consts::PI).abs() < 1e-4, "faces south: {}", t.heading);
        let flat_south = r.takeoff(|_, z| 800.0 + z.max(0.0) * 0.2); // now the south rises
        assert_eq!(flat_south.start, [0.0, 0.0]);
        assert!(flat_south.heading.abs() < 1e-4, "faces north: {}", flat_south.heading);
    }

    #[test]
    fn leaving_the_map_or_climbing_too_high_ends_a_flight() {
        let (lo, hi) = ([0.0, 0.0], [10_000.0, 10_000.0]);
        assert!(!lost([5_000.0, 2_000.0, 5_000.0], lo, hi));
        assert!(lost([-1.0, 900.0, 5_000.0], lo, hi) && lost([5_000.0, 900.0, 10_001.0], lo, hi));
        assert!(lost([5_000.0, CEILING + 1.0, 5_000.0], lo, hi));
    }

    fn course() -> Course {
        Course::new([0.0, 100.0, 100.0], vec![[0.0, 100.0, 0.0], [0.0, 100.0, -400.0], [0.0, 100.0, -800.0]], 15.0)
    }

    /// Flies straight north from z = 100 to z = -900 at height `y` and offset `x`, ticking a run.
    fn fly_line(run: &mut Run, c: &Course, x: f32, y: f32) -> Vec<Gate> {
        let mut gates = Vec::new();
        let mut a = [x, y, 100.0];
        for _ in 0..1_000 {
            let b = [a[0], a[1], a[2] - 1.0];
            gates.extend(run.step(c, a, b, DT));
            a = b;
        }
        gates
    }

    #[test]
    fn flying_through_rings_passes_them_and_ends_the_course() {
        let c = course();
        let mut run = Run::default();
        assert_eq!(fly_line(&mut run, &c, 3.0, 104.0), vec![Gate::Through(0), Gate::Through(1), Gate::Through(2)]);
        assert!(run.done(&c) && run.passed == 3);
        assert!((run.seconds - 900.0 * DT).abs() < 0.1, "the clock stops at the last ring: {}", run.seconds);
    }

    #[test]
    fn past_a_ring_but_outside_it_is_a_miss_and_far_away_is_nothing() {
        let c = course();
        let mut run = Run::default();
        assert_eq!(fly_line(&mut run, &c, 18.0, 100.0), vec![Gate::Through(0), Gate::Through(1), Gate::Through(2)], "the rim counts");
        let mut run = Run::default();
        assert_eq!(fly_line(&mut run, &c, 40.0, 100.0), vec![Gate::Missed(0), Gate::Missed(1), Gate::Missed(2)]);
        assert_eq!(run.passed, 0);
        let mut run = Run::default();
        assert!(fly_line(&mut run, &c, 2_000.0, 100.0).is_empty(), "open sky is not a ring");
        assert_eq!(run.next, 0);
        // Backwards through a ring does not count.
        let mut run = Run::default();
        assert_eq!(run.step(&c, [0.0, 100.0, -1.0], [0.0, 100.0, 1.0], DT), None);
    }

    #[test]
    fn skipping_a_ring_for_the_one_after_misses_the_skipped_one() {
        let c = course();
        let mut run = Run::default();
        // Comes in from the side between ring 0 and ring 1, then through ring 1.
        let mut gates = Vec::new();
        let mut a = [300.0, 100.0, -200.0];
        for _ in 0..600 {
            let b = if a[0] > 0.0 { [a[0] - 1.0, 100.0, a[2]] } else { [0.0, 100.0, a[2] - 1.0] };
            gates.extend(run.step(&c, a, b, DT));
            a = b;
        }
        assert_eq!(gates, vec![Gate::Through(1)]);
        assert_eq!((run.next, run.passed), (2, 1));
    }

    fn tour() -> (Takeoff, Tour) {
        let r = runway();
        let t = r.takeoff(hills);
        // Over a lake to the south, toward the ridge to the north, round, and back.
        let sights = [[-2_000.0, 3_000.0, 250.0], [-1_000.0, -6_000.0, 400.0], [3_000.0, -8_000.0, 400.0], [4_000.0, -2_000.0, 300.0]];
        (t, Tour::new(&t, r.length(), &sights, hills))
    }

    #[test]
    fn the_scenic_flight_stays_clear_of_the_ground_and_lands_on_the_runway() {
        let (t, tour) = tour();
        assert!(tour.liftoff < tour.approach && tour.approach < tour.touchdown && tour.touchdown < tour.path.len());
        for (k, p) in tour.path.iter().enumerate() {
            let g = hills(p[0], p[2]);
            if k <= tour.liftoff || k >= tour.touchdown {
                assert!((p[1] - g).abs() < 1e-3, "wheels on the ground at {k}");
                let from = [p[0] - t.start[0], p[2] - t.start[1]];
                let off = (from[0] * t.dir[1] - from[1] * t.dir[0]).abs();
                assert!(off < 1.0, "on the centre line at {k}: {off}");
            } else {
                let away = k > tour.liftoff + 60 && k < tour.touchdown - 60; // 600 m from the wheels touching
                assert!(p[1] >= g + if away { 14.0 } else { 0.0 }, "clear of the ground at {k}: {} over {g}", p[1]);
            }
        }
        // Away from the runway the path keeps well clear: past the climb-out and before the final approach.
        let high = tour.path[tour.liftoff + 300..tour.approach - 150].iter().map(|p| p[1] - hills(p[0], p[2])).fold(f32::MAX, f32::min);
        assert!(high >= CLEARANCE - 1.0, "{high}");
        // No climb or dive too steep for a passenger.
        for w in tour.path.windows(2) {
            let run = ((w[1][0] - w[0][0]).powi(2) + (w[1][2] - w[0][2]).powi(2)).sqrt().max(1e-3);
            assert!(((w[1][1] - w[0][1]) / run).abs() < 0.25, "gentle: {:?} {:?}", w[0], w[1]);
        }
        let end = tour.path[tour.path.len() - 1];
        assert_eq!(end[3], 0.0, "stops at the end");
    }

    #[test]
    fn a_ride_follows_the_tour_to_a_stop_and_skipping_goes_to_the_approach() {
        let (_, tour) = tour();
        let mut ride = Ride::default();
        let mut seconds = 0.0;
        let mut top: f32 = 0.0;
        while !ride.done(&tour) {
            let pose = ride.step(&tour, DT);
            assert!(pose.pos[1] >= hills(pose.pos[0], pose.pos[2]) - 1e-2, "never under the ground");
            assert!(pose.bank.abs() <= 0.5 && pose.pitch.abs() < 0.3, "{pose:?}");
            top = top.max(pose.speed);
            seconds += DT;
            assert!(seconds < 1_500.0, "finishes");
        }
        assert!(top > 50.0 && top <= CRUISE + 1e-3, "{top}");
        let mut skipped = Ride::default();
        for _ in 0..600 {
            skipped.step(&tour, DT);
        }
        skipped.skip(&tour);
        assert!(skipped.at >= tour.approach as f32);
        let mut n = 0;
        while !skipped.done(&tour) {
            skipped.step(&tour, DT);
            n += 1;
        }
        assert!((n as f32) * DT < 180.0, "a skip lands within a few minutes: {}", n as f32 * DT);
    }

    #[test]
    fn a_parked_plane_on_the_threshold_takes_off_along_the_runway() {
        let t = runway().takeoff(hills);
        let mut p = Plane::parked(t.start[0], hills(t.start[0], t.start[1]), t.start[1], t.heading);
        for _ in 0..(40.0 / DT) as usize {
            let s = Stick { throttle: 1.0, pitch: if p.on_ground && p.speed > 34.0 { 1.0 } else { 0.0 }, roll: 0.0 };
            assert!(!p.step(s, DT, hills), "no crash");
        }
        assert!(!p.on_ground && p.y > hills(p.x, p.z) + 30.0, "airborne: {}", p.y - hills(p.x, p.z));
        assert!(p.x.abs() < 1.0 && p.z > 0.0, "straight out to the south: {} {}", p.x, p.z);
    }
}
