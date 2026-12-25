//! Keeping vehicles out of houses: a vehicle is one or two circles, pushed back out of the walls it drives into
//! and sliding along them, losing the part of its speed that went into the wall.

use crate::shape::{self, P};

/// Circles up to this radius find every wall that touches them in their centre's cell.
pub const REACH: f32 = 4.0;
const CELL: f32 = 8.0;
/// How fast a vehicle nosed up to a wall comes round, rad/s.
const COME_ROUND: f32 = 1.5;

struct Wall {
    a: P,
    b: P,
    /// The house's height: a plane flying higher passes over it.
    height: f32,
}

/// Every house wall, bucketed once into a uniform grid (cells of `CELL` metres, each holding the walls within
/// `REACH` of it) so a query looks at a handful of walls and allocates nothing.
pub struct Walls {
    walls: Vec<Wall>,
    houses: Vec<(Vec<P>, [f32; 4])>, // outline and its bounds, for `inside`
    origin: P,
    columns: usize,
    rows: usize,
    starts: Vec<u32>, // cell k holds items[starts[k]..starts[k + 1]]
    items: Vec<u32>,
}

impl Walls {
    /// From house outlines (either winding) and their heights in metres.
    pub fn new(houses: &[(Vec<P>, f32)]) -> Self {
        let mut walls = Vec::new();
        let mut rings = Vec::with_capacity(houses.len());
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        for (ring, height) in houses {
            if ring.len() < 3 {
                continue;
            }
            let ccw = shape::area(ring) > 0.0; // then the inside is to the left of each wall
            let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
            for i in 0..ring.len() {
                let (p, q) = (ring[i], ring[(i + 1) % ring.len()]);
                walls.push(if ccw { Wall { a: p, b: q, height: *height } } else { Wall { a: q, b: p, height: *height } });
                b = [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])];
            }
            (lo, hi) = ([lo[0].min(b[0]), lo[1].min(b[1])], [hi[0].max(b[2]), hi[1].max(b[3])]);
            rings.push((ring.clone(), b));
        }
        if walls.is_empty() {
            return Self { walls, houses: rings, origin: [0.0; 2], columns: 0, rows: 0, starts: vec![0], items: Vec::new() };
        }
        let origin = [lo[0] - REACH, lo[1] - REACH];
        let columns = ((hi[0] - lo[0] + 2.0 * REACH) / CELL) as usize + 1;
        let rows = ((hi[1] - lo[1] + 2.0 * REACH) / CELL) as usize + 1;
        let cells = |w: &Wall| {
            let key = |v: f32, o: f32, n: usize| (((v - o) / CELL).floor().max(0.0) as usize).min(n - 1);
            let (x0, x1) = (w.a[0].min(w.b[0]) - REACH, w.a[0].max(w.b[0]) + REACH);
            let (z0, z1) = (w.a[1].min(w.b[1]) - REACH, w.a[1].max(w.b[1]) + REACH);
            (key(x0, origin[0], columns)..=key(x1, origin[0], columns), key(z0, origin[1], rows)..=key(z1, origin[1], rows))
        };
        // Two passes: count each cell's walls, then lay them out back to back.
        let mut starts = vec![0u32; columns * rows + 1];
        for w in &walls {
            let (xs, zs) = cells(w);
            for z in zs {
                for x in xs.clone() {
                    starts[z * columns + x + 1] += 1;
                }
            }
        }
        for k in 1..starts.len() {
            starts[k] += starts[k - 1];
        }
        let mut fill = starts.clone();
        let mut items = vec![0u32; starts[columns * rows] as usize];
        for (i, w) in walls.iter().enumerate() {
            let (xs, zs) = cells(w);
            for z in zs {
                for x in xs.clone() {
                    items[fill[z * columns + x] as usize] = i as u32;
                    fill[z * columns + x] += 1;
                }
            }
        }
        Self { walls, houses: rings, origin, columns, rows, starts, items }
    }

    fn near(&self, p: P) -> &[u32] {
        let (x, z) = ((p[0] - self.origin[0]) / CELL, (p[1] - self.origin[1]) / CELL);
        if !(x >= 0.0 && z >= 0.0 && (x as usize) < self.columns && (z as usize) < self.rows) {
            return &[];
        }
        let k = z as usize * self.columns + x as usize;
        &self.items[self.starts[k] as usize..self.starts[k + 1] as usize]
    }

    /// How far a circle at `p` of radius `r` (up to `REACH`) must move to clear the walls of houses taller than
    /// `above` metres, as (dx, dz); zero when it touches none. A centre already inside a house is left alone:
    /// vehicles start outside and move less than their radius per tick, so they never get there.
    pub fn push(&self, p: P, r: f32, above: f32) -> P {
        debug_assert!(r <= REACH);
        let mut q = p;
        for &i in self.near(p) {
            let w = &self.walls[i as usize];
            if w.height <= above {
                continue;
            }
            let (ab, aq) = ([w.b[0] - w.a[0], w.b[1] - w.a[1]], [q[0] - w.a[0], q[1] - w.a[1]]);
            if ab[0] * aq[1] - ab[1] * aq[0] > 0.0 {
                continue; // on the inside of this wall's line: another wall of the house is the nearer one
            }
            let t = ((aq[0] * ab[0] + aq[1] * ab[1]) / (ab[0] * ab[0] + ab[1] * ab[1]).max(1e-9)).clamp(0.0, 1.0);
            let d = [aq[0] - ab[0] * t, aq[1] - ab[1] * t];
            let len = (d[0] * d[0] + d[1] * d[1]).sqrt();
            if len < r {
                // Straight out of the wall, or out along its outward side if the centre sits right on it.
                let n = if len > 1e-6 { [d[0] / len, d[1] / len] } else { let l = (ab[0] * ab[0] + ab[1] * ab[1]).sqrt().max(1e-9); [ab[1] / l, -ab[0] / l] };
                q = [q[0] + n[0] * (r - len), q[1] + n[1] * (r - len)];
            }
        }
        [q[0] - p[0], q[1] - p[1]]
    }

    /// How much of the way from `a` to `b` is clear of houses taller than `above` metres, 0..=1.
    pub fn sight(&self, a: P, b: P, above: f32) -> f32 {
        let d = [b[0] - a[0], b[1] - a[1]];
        let steps = (d[0].hypot(d[1]) / REACH).ceil().max(1.0) as usize;
        let mut clear = 1.0f32;
        for k in 0..=steps {
            let t = k as f32 / steps as f32;
            for &i in self.near([a[0] + d[0] * t, a[1] + d[1] * t]) {
                let w = &self.walls[i as usize];
                let (e, f) = ([w.b[0] - w.a[0], w.b[1] - w.a[1]], [w.a[0] - a[0], w.a[1] - a[1]]);
                let across = d[0] * e[1] - d[1] * e[0];
                if w.height <= above || across.abs() < 1e-9 {
                    continue;
                }
                let (on_way, on_wall) = ((f[0] * e[1] - f[1] * e[0]) / across, (f[0] * d[1] - f[1] * d[0]) / across);
                if (0.0..=1.0).contains(&on_wall) && on_way >= 0.0 {
                    clear = clear.min(on_way);
                }
            }
        }
        clear
    }

    /// Moves a vehicle made of `circles` (offset along its heading, radius) out of the walls and takes away the
    /// part of its speed that drove into them; a glancing hit (under 40°) also turns it to run along the wall, so
    /// it slides instead of grinding to a halt. Returns whether it hit anything.
    pub fn bump(&self, pos: &mut P, heading: &mut f32, speed: &mut f32, circles: &[(f32, f32)], above: f32) -> bool {
        let f = [-heading.sin(), -heading.cos()];
        let mut total = [0.0f32; 2];
        for &(along, r) in circles {
            let d = self.push([pos[0] + f[0] * along, pos[1] + f[1] * along], r, above);
            *pos = [pos[0] + d[0], pos[1] + d[1]];
            total = [total[0] + d[0], total[1] + d[1]];
        }
        slide(heading, speed, total)
    }

    /// `bump` for what the player drives forward with `steer` held: nosed up to a wall it also comes round to run along
    /// it, the way they steer or the shorter way, so holding the throttle always gets it going again.
    #[allow(clippy::too_many_arguments)]
    pub fn nudge(&self, pos: &mut P, heading: &mut f32, speed: &mut f32, circles: &[(f32, f32)], steer: f32, dt: f32) -> bool {
        let f = [-heading.sin(), -heading.cos()];
        let nose = circles.first().map_or([0.0; 2], |&(along, r)| self.push([pos[0] + f[0] * along, pos[1] + f[1] * along], r + 0.05, 0.0));
        let len = nose[0].hypot(nose[1]);
        if *speed > 0.0 && len > 0.0 && f[0] * nose[0] + f[1] * nose[1] < -0.65 * len {
            let left = nose[0] * f[1] - nose[1] * f[0]; // how far to its left the wall pushes
            *heading += if steer.abs() > 0.1 { steer.signum() } else if left < 0.0 { -1.0 } else { 1.0 } * COME_ROUND * dt;
        }
        self.bump(pos, heading, speed, circles, 0.0)
    }

    /// Whether `p` is inside any house.
    pub fn inside(&self, p: P) -> bool {
        self.houses.iter().any(|(ring, b)| p[0] >= b[0] && p[0] <= b[2] && p[1] >= b[1] && p[1] <= b[3] && shape::contains(ring, p))
    }

    /// Whether a circle at `p` of radius `r` is clear of every house.
    pub fn clear(&self, p: P, r: f32) -> bool {
        !self.inside(p) && self.push(p, r, 0.0) == [0.0, 0.0]
    }
}

/// After a vehicle was pushed back by `push` (summed over its circles), takes away the part of its speed that
/// went into the obstacle; a glancing hit (under 40°) also turns it to run along it. Returns whether it was pushed.
pub fn slide(heading: &mut f32, speed: &mut f32, push: P) -> bool {
    let len = (push[0] * push[0] + push[1] * push[1]).sqrt();
    if len == 0.0 {
        return false;
    }
    let f = [-heading.sin(), -heading.cos()];
    let n = [push[0] / len, push[1] / len]; // the obstacle pushes back along this
    let into = f[0] * n[0] + f[1] * n[1];
    if into * *speed < 0.0 {
        if *speed > 0.0 && into > -0.65 {
            let along = [f[0] - n[0] * into, f[1] - n[1] * into];
            let turn = (f32::atan2(-along[0], -along[1]) - *heading + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            *heading += turn;
        }
        *speed *= (1.0 - into * into).max(0.0).sqrt();
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    // A 10 m square house from (0, 0) to (10, 10), 6 m tall, and an L-shaped one further east.
    fn town() -> Walls {
        let square = vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        let l: Vec<P> = [[30.0, 0.0], [42.0, 0.0], [42.0, 5.0], [35.0, 5.0], [35.0, 14.0], [30.0, 14.0]].into_iter().rev().collect(); // clockwise
        Walls::new(&[(square, 6.0), (l, 9.0)])
    }

    #[test]
    fn a_circle_driving_into_a_wall_stops_at_it() {
        let w = town();
        // Heading west (heading +π/2 turns left from north) toward the square's east wall at x = 10.
        let (mut pos, mut speed, mut heading) = ([14.0, 5.0], 10.0, std::f32::consts::FRAC_PI_2);
        for _ in 0..120 {
            pos[0] -= speed / 60.0;
            w.bump(&mut pos, &mut heading, &mut speed, &[(0.0, 1.0)], 0.0);
        }
        assert!((pos[0] - 11.0).abs() < 1e-3, "rests one radius off the wall: {pos:?}");
        assert!(speed.abs() < 1e-3, "head-on loses all its speed: {speed}");
        assert_eq!(heading, std::f32::consts::FRAC_PI_2, "and isn't turned");
    }

    #[test]
    fn a_glancing_hit_slides_along_the_wall_and_keeps_most_speed() {
        let w = town();
        // 30° off the wall's direction, into the square's north side (z = 0) from the north-west.
        let mut heading = std::f32::consts::PI + (60f32).to_radians(); // forward = (-sin h, -cos h) = (0.87, 0.5)
        let (mut pos, mut speed) = ([2.0, -0.8], 10.0);
        assert!(w.bump(&mut pos, &mut heading, &mut speed, &[(0.0, 1.0)], 0.0));
        assert!((pos[1] + 1.0).abs() < 1e-4);
        assert!((speed - 10.0 * 0.866).abs() < 0.01, "keeps the part along the wall: {speed}");
        for _ in 0..30 {
            pos = [pos[0] - heading.sin() * speed / 60.0, pos[1] - heading.cos() * speed / 60.0];
            w.bump(&mut pos, &mut heading, &mut speed, &[(0.0, 1.0)], 0.0);
        }
        assert!(pos[0] > 5.0 && (pos[1] + 1.0).abs() < 1e-3, "slid east along the wall: {pos:?}");
        assert!((speed - 8.66).abs() < 0.01, "without losing more: {speed}");
    }

    #[test]
    fn nosed_up_to_a_wall_it_comes_round_and_rides_off_along_it() {
        let w = town();
        // Into the square's east wall head on, and 20° off to either side; steering left, right or not at all.
        for off in [-0.35f32, 0.0, 0.35] {
            for steer in [-1.0f32, 0.0, 1.0] {
                let (mut pos, mut speed, mut heading) = ([10.9, 5.0], 0.0, std::f32::consts::FRAC_PI_2 + off);
                for _ in 0..120 {
                    speed += 3.0 / 60.0;
                    pos = [pos[0] - heading.sin() * speed / 60.0, pos[1] - heading.cos() * speed / 60.0];
                    w.nudge(&mut pos, &mut heading, &mut speed, &[(0.45, 0.38), (-0.45, 0.38)], steer, 1.0 / 60.0);
                    assert!(!w.inside(pos));
                }
                assert!(speed > 1.0 && (pos[1] - 5.0).abs() > 1.0, "{off} {steer}: {speed} m/s at {pos:?}");
                let want = if steer != 0.0 { steer } else { off };
                assert!(want == 0.0 || (heading - std::f32::consts::FRAC_PI_2) * want > 0.0, "{off} {steer}: the way they steer, or the shorter");
            }
        }
    }

    #[test]
    fn corners_and_concave_outlines_push_out_whatever_the_winding() {
        let w = town();
        let d = w.push([-0.5, -0.5], 1.0, 0.0); // off the square's north-west corner, round the corner
        let moved = [-0.5 + d[0], -0.5 + d[1]];
        assert!(((moved[0] * moved[0] + moved[1] * moved[1]).sqrt() - 1.0).abs() < 1e-3, "{moved:?}");
        // In the notch of the clockwise L, touching both arms.
        let d = w.push([35.8, 5.8], 1.0, 0.0);
        assert!(d[0] > 0.1 && d[1] > 0.1, "out of both arms: {d:?}");
        assert_eq!(w.push([20.0, 5.0], 3.9, 0.0), [0.0, 0.0], "nothing near");
    }

    #[test]
    fn a_wall_ends_the_view_where_it_stands() {
        let w = town();
        assert!((w.sight([-4.0, 5.0], [16.0, 5.0], 2.0) - 0.2).abs() < 1e-4, "the square's west wall, 4 m on");
        assert_eq!(w.sight([-4.0, 5.0], [16.0, 5.0], 7.0), 1.0, "over its roof");
        assert_eq!(w.sight([-4.0, -3.0], [16.0, -3.0], 2.0), 1.0, "past it");
        assert!((w.sight([20.0, 2.0], [50.0, 2.0], 2.0) - 1.0 / 3.0).abs() < 1e-4, "the L beyond it");
    }

    #[test]
    fn long_walls_are_found_in_every_cell_they_cross() {
        let long = vec![[0.0, 0.0], [200.0, 0.0], [200.0, 3.0], [0.0, 3.0]];
        let w = Walls::new(&[(long, 4.0)]);
        for x in [1.0, 47.0, 103.0, 199.0] {
            assert!(w.push([x, -0.5], 1.0, 0.0)[1] < -0.4, "x {x}");
        }
    }

    #[test]
    fn planes_pass_over_houses_lower_than_them() {
        let w = town();
        assert_eq!(w.push([10.5, 5.0], 3.0, 7.0), [0.0, 0.0], "over the 6 m house");
        assert!(w.push([10.5, 5.0], 3.0, 5.0)[0] > 0.0, "into its walls below the roof");
    }

    #[test]
    fn inside_and_clear() {
        let w = town();
        assert!(w.inside([5.0, 5.0]) && w.inside([32.0, 10.0]));
        assert!(!w.inside([38.0, 10.0]), "the L's notch is outside");
        assert!(!w.clear([5.0, 5.0], 1.0) && !w.clear([11.0, 5.0], 1.5) && w.clear([20.0, 20.0], 3.0));
        assert!(Walls::new(&[]).clear([0.0, 0.0], 1.0), "no houses, no walls");
    }
}
