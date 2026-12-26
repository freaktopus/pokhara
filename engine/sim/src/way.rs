//! A way somebody is taken along: the filmed rides, rows and walks between the story's places. The ride itself is the
//! usual one (scooter.rs, boat.rs, people.rs); this only holds its handlebar, paddle or feet, looking a little ahead.

use std::f32::consts::{PI, TAU};

use crate::people::Stroll;
use crate::shape::P;
use crate::{Controls, Scooter};

pub struct Way {
    points: Vec<P>,
    /// The stretch they are on: from this point to the next.
    at: usize,
    /// How fast they go, m/s.
    pub pace: f32,
}

fn far(a: P, b: P) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

impl Way {
    /// None without at least two points, or a pace.
    pub fn new(points: Vec<P>, pace: f32) -> Option<Self> {
        (points.len() > 1 && pace > 0.0 && points.iter().flatten().all(|v| v.is_finite())).then_some(Self { points, at: 0, pace })
    }

    /// The spot `reach` metres on from `p` along the way; None once its end is nearer than that.
    pub fn ahead(&mut self, p: P, mut reach: f32) -> Option<P> {
        // How far along a stretch `p` is, 0..1.
        let along = |a: P, b: P| (((p[0] - a[0]) * (b[0] - a[0]) + (p[1] - a[1]) * (b[1] - a[1])) / far(a, b).powi(2).max(1e-6)).clamp(0.0, 1.0);
        while self.at + 2 < self.points.len() && along(self.points[self.at], self.points[self.at + 1]) >= 1.0 {
            self.at += 1;
        }
        let (a, b) = (self.points[self.at], self.points[self.at + 1]);
        let k = along(a, b);
        let mut from = [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k];
        for &to in &self.points[self.at + 1..] {
            let d = far(from, to);
            if d >= reach {
                let k = reach / d.max(1e-6);
                return Some([from[0] + (to[0] - from[0]) * k, from[1] + (to[1] - from[1]) * k]);
            }
            reach -= d;
            from = to;
        }
        None
    }

    /// The rider's hands: along the way at its pace, and to a stop at its end.
    pub fn ride(&mut self, s: &Scooter) -> Controls {
        let v = s.speed.max(0.0);
        let reach = 3.5 + 0.6 * v;
        let Some(to) = self.ahead([s.x, s.z], reach) else {
            return Controls { brake: if v > 0.3 { 0.5 } else { 0.0 }, ..Controls::default() };
        };
        // The sideways pull that bends the path through that spot, as a share of what a full lean gives.
        let steer = (2.0 * off([s.x, s.z], s.heading, to).sin() / reach * v.max(3.0).powi(2) / (5.5 * crate::scooter::CARVE)).clamp(-1.0, 1.0);
        Controls { throttle: ((self.pace - v) * 0.5 + 0.12).clamp(0.0, 1.0), brake: if v > self.pace + 1.5 { 0.3 } else { 0.0 }, steer }
    }

    /// Their feet, from `p` facing `heading`.
    pub fn walk(&mut self, p: P, heading: f32) -> Stroll {
        let Some(to) = self.ahead(p, 1.2) else { return Stroll::default() };
        Stroll { forward: self.pace / crate::people::WALK, turn: (off(p, heading, to) * 1.2).clamp(-1.0, 1.0), run: false, ..Stroll::default() }
    }
}

/// How far `to` lies left of straight ahead, radians.
fn off(p: P, heading: f32, to: P) -> f32 {
    (f32::atan2(p[0] - to[0], p[1] - to[1]) - heading + PI).rem_euclid(TAU) - PI
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Heightfield;
    use crate::people::{Footing, Walker};
    use crate::surface::{Surface, Under};

    const DT: f32 = 1.0 / crate::TICK_HZ as f32;
    /// Down a street, then round a right-angled corner.
    const CORNER: [P; 5] = [[100.0, 100.0], [100.0, 130.0], [97.0, 136.0], [91.0, 139.0], [60.0, 139.0]];

    fn beside(p: P) -> f32 {
        CORNER.windows(2).map(|w| {
            let d = far(w[0], w[1]);
            let k = (((p[0] - w[0][0]) * (w[1][0] - w[0][0]) + (p[1] - w[0][1]) * (w[1][1] - w[0][1])) / (d * d)).clamp(0.0, 1.0);
            far(p, [w[0][0] + (w[1][0] - w[0][0]) * k, w[0][1] + (w[1][1] - w[0][1]) * k])
        }).fold(f32::MAX, f32::min)
    }

    #[test]
    fn a_scooter_keeps_to_its_way_round_a_corner_and_stops_at_the_end() {
        let ground = Heightfield::new(4, 4, 400.0, 400.0, vec![800.0; 16]);
        let under = |_: P| Under { ground: 800.0, above: 0.0, surface: Surface::Asphalt, grip: Surface::Asphalt.grip(0.0), drag: Surface::Asphalt.drag(), depth: 0.0 };
        for pace in [4.0, 7.0] {
            let mut s = Scooter::new(100.0, 100.0, PI, &ground);
            s.speed = pace;
            let mut way = Way::new(CORNER.to_vec(), pace).unwrap();
            let mut worst = 0.0f32;
            for _ in 0..(110.0 / pace / DT) as usize {
                let c = way.ride(&s);
                s.step(c, DT, &under);
                worst = worst.max(beside([s.x, s.z]));
            }
            assert!(worst < 1.2, "{pace} m/s: {worst} m off the way");
            assert!(far([s.x, s.z], CORNER[4]) < 8.0 && s.speed < 0.5, "{pace} m/s: ended at {} {} doing {}", s.x, s.z, s.speed);
        }
    }

    #[test]
    fn a_walker_follows_it_too() {
        let ground = Heightfield::new(4, 4, 400.0, 400.0, vec![800.0; 16]);
        let at = Footing { walls: None, lake: &[], paving: None, parked: &[] };
        let mut w = Walker::new(100.0, 100.0, PI, &ground, &at);
        let mut way = Way::new(CORNER.to_vec(), 1.4).unwrap();
        for _ in 0..(90.0 / DT) as usize {
            let c = way.walk([w.x, w.z], w.heading);
            w.step(c, DT, &ground, &at);
            assert!(beside([w.x, w.z]) < 0.6);
        }
        assert!(far([w.x, w.z], CORNER[4]) < 1.5 && w.speed < 0.1);
    }

    #[test]
    fn no_way_without_two_points() {
        assert!(Way::new(vec![[0.0, 0.0]], 3.0).is_none() && Way::new(CORNER.to_vec(), 0.0).is_none());
    }
}
