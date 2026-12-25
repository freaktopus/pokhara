//! Cars, vans, buses and tempos, front toward -z, the ground at y 0. No maker's design: proportions from life,
//! shapes our own.
//!
//! A body is one or two `Hull`s: rounded boxes given by their width, front and rear at each height, with arches cut
//! into their sides. Glass, lamps, grilles, seams and trim are draped on them.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::math::{Quat, Vec2, Vec3};

use super::forge::*;
use super::paint::Cell;
use super::two::{GAP, Keys, SIDES, alloy, disc, ease, tyre};

/// What a car is made of: its body, and its wheels (x, z, radius, and how each is built round its own axle, its
/// outer face toward +x).
pub struct Car {
    pub body: fn(&mut Forge),
    pub wheels: &'static [(f32, f32, f32)],
    pub wheel: fn(&mut Forge),
}

pub const HATCH: Car = Car { body: |f| hatch(f, false), wheels: &[(-0.640, -1.18, 0.272), (0.640, -1.18, 0.272), (-0.640, 1.18, 0.272), (0.640, 1.18, 0.272)], wheel: car_wheel };
pub const TAXI: Car = Car { body: |f| hatch(f, true), wheels: HATCH.wheels, wheel: steel_wheel };
pub const MICROBUS: Car = Car { body: microbus, wheels: &[(-0.74, -1.38, 0.32), (0.74, -1.38, 0.32), (-0.74, 1.3, 0.32), (0.74, 1.3, 0.32)], wheel: van_wheel };
pub const MINIBUS: Car = Car { body: minibus, wheels: &[(-0.93, -2.35, 0.44), (0.93, -2.35, 0.44), (-0.93, 1.95, 0.44), (0.93, 1.95, 0.44)], wheel: bus_wheel };
pub const TEMPO: Car = Car { body: tempo, wheels: &[(0.0, -1.22, 0.25), (-0.60, 0.98, 0.25), (0.60, 0.98, 0.25)], wheel: tempo_wheel };

/// How a wheel at `x` turns so its outer face looks outward.
pub fn outward(x: f32) -> Quat {
    if x < 0.0 { Quat::from_rotation_y(PI) } else { Quat::IDENTITY }
}

impl Car {
    /// Its body and its wheel (round its own axle) at `detail`, shaded.
    pub fn parts(&self, detail: f32) -> [Forge; 2] {
        let wheel = Forge::wheel(detail, self.wheel);
        let mut body = [Forge::of(detail, self.body)];
        Forge::settle(&mut body, &[self.whole(&[Forge::new(detail), wheel.clone()])], 1.0);
        let [body] = body;
        [body, wheel]
    }

    /// The whole machine in one mesh.
    pub fn whole(&self, [body, wheel]: &[Forge; 2]) -> Forge {
        let mut f = body.clone();
        for &(x, z, r) in self.wheels {
            f.add(wheel, v(x, r, z), outward(x));
        }
        f
    }
}

/// A rounded box: half its width, its front's and its rear's z by height, and how square its plan is at either end
/// (2 an ellipse, 8 nearly a box).
pub(crate) struct Hull<'a> {
    pub w: Keys<'a>,
    pub front: Keys<'a>,
    pub rear: Keys<'a>,
    pub square: [f32; 2],
}

impl Hull<'_> {
    /// Round the right half at height `y`: -π/2 the middle of the front, 0 the side, π/2 the middle of the rear.
    pub fn at(&self, turn: f32, y: f32) -> Vec3 {
        let (s, c) = turn.sin_cos();
        let (n, end) = if turn < 0.0 { (self.square[0], self.front) } else { (self.square[1], self.rear) };
        v(key(y, self.w) * c.max(0.0).powf(2.0 / n), y, key(y, end) * s.abs().powf(2.0 / n))
    }

    pub fn turn_at(&self, z: f32, y: f32) -> f32 {
        let (n, end) = if z < 0.0 { (self.square[0], self.front) } else { (self.square[1], self.rear) };
        (z / key(y, end)).clamp(0.0, 1.0).powf(n / 2.0).asin() * z.signum()
    }

    /// The way the surface faces there.
    pub fn out_at(&self, turn: f32, y: f32) -> Vec3 {
        let e = 0.004;
        let (a, b) = ((turn - e).max(-FRAC_PI_2), (turn + e).min(FRAC_PI_2));
        let (along, up) = (self.at(b, y) - self.at(a, y), self.at(turn, y + e) - self.at(turn, y - e));
        up.cross(along).normalize_or(v(turn.cos(), 0.0, turn.sin()))
    }

    /// Round the corner: `turn` as in `at`, on the right (`side` 1) or the left (-1), `out` metres proud of it.
    pub fn corner(&self, side: f32, turn: f32, y: f32, out: f32) -> Vec3 {
        (self.at(turn, y) + self.out_at(turn, y) * out) * v(side, 1.0, 1.0)
    }

    /// The side at `z`.
    pub fn side(&self, side: f32, z: f32, y: f32, out: f32) -> Vec3 {
        self.corner(side, self.turn_at(z, y), y, out)
    }

    /// The front (`end` -1) or the rear (1) at `x`.
    pub fn face(&self, end: f32, x: f32, y: f32, out: f32) -> Vec3 {
        let n = self.square[(end > 0.0) as usize];
        let turn = (x.abs() / key(y, self.w)).clamp(0.0, 1.0).powf(n / 2.0).acos() * end;
        self.corner(if x < 0.0 { -1.0 } else { 1.0 }, turn, y, out)
    }

    /// Both sides from `lo(z)` up to `hi(z)`, `rows` high, with arches of radius `cut.1` over the axles `cut.0`.
    /// `skin(z, y, turn)`.
    pub fn wall(&self, f: &mut Forge, (cols, rows): (usize, usize), lo: &dyn Fn(f32) -> f32, hi: &dyn Fn(f32) -> f32, (axles, up, r): (&[f32], f32, f32), skin: &dyn Fn(f32, f32, f32) -> Skin) {
        // Stations evenly along the outline, closer over the arches and round the corners, and exactly at the arches' ends.
        let mid = (lo(0.0) + hi(0.0)) / 2.0;
        let over = |z: f32| axles.iter().map(|a| (z - a).abs()).fold(f32::MAX, f32::min);
        let fine: Vec<(f32, f32)> = (0..=600)
            .scan((0.0, self.at(-FRAC_PI_2, mid), -Vec3::Z), |(sum, last, faced), k| {
                let t = lerp(-FRAC_PI_2, FRAC_PI_2, k as f32 / 600.0);
                let (p, n) = (self.at(t, mid), self.out_at(t, mid));
                *sum += p.distance(*last) * if over(p.z) < r { 3.0 } else { 1.0 } + n.distance(*faced) * 0.9;
                (*last, *faced) = (p, n);
                Some((t, *sum))
            })
            .collect();
        let all = fine[600].1;
        let mut turns: Vec<f32> = (0..=cols).map(|k| fine[fine.partition_point(|x| x.1 < all * k as f32 / cols as f32).min(600)].0).collect();
        turns.extend(axles.iter().flat_map(|a| [a - r, a + r]).map(|z| self.turn_at(z, mid)));
        turns.sort_by(f32::total_cmp);
        turns.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
        let m = turns.len() - 1;
        let turn = |u: f32| turns[(u * m as f32).round() as usize];
        for side in SIDES {
            let p = |u: f32, t: f32| {
                let a = turn(u);
                let z = self.at(a, mid).z;
                let d = over(z);
                let floor = if d < r - 1e-4 { lo(z).max(up + (r * r - d * d).sqrt()) } else { lo(z) };
                let y = lerp(lo(z), hi(z), t).max(floor);
                // Near an arch stay at this z whatever the height, or a leaning end pulls the arch's edge out of round.
                let p = self.at(if d < r * 1.7 { lerp(self.turn_at(z, y), a, ease(r * 1.1, r * 1.7, d)) } else { a }, y);
                v(p.x * side, p.y, p.z)
            };
            f.sheet(m, rows, p, |u, t| {
                let k = u * m as f32;
                let a = (turns[k as usize] + turns[k as usize + 1]) / 2.0;
                let z = self.at(a, mid).z;
                skin(z, lerp(lo(z), hi(z), t), a)
            });
            for a in axles {
                // The arch's lip and the dark well behind it.
                let round = |t: f32| { let (s, c) = lerp(-0.12, PI + 0.12, t).sin_cos(); (a - r * c, up + r * s) };
                f.sheet(f.n(18, 6), 1, |u, t| { let (z, y) = round(u); let q = self.side(side, z, y.max(lo(z)), 0.0); v(q.x - 0.30 * t * side, q.y, q.z) }, |_, _| GAP);
                f.sheet(f.n(18, 6), 1, |u, t| { let (z, y) = round(u); let q = self.side(side, z, y.max(lo(z)), -0.29); v(q.x, lerp(q.y, up, t), lerp(q.z, *a, t)) }, |_, _| GAP);
                if f.fine() {
                    let lip: Vec<Vec3> = (0..=8).map(|k| { let (s, c) = lerp(0.02, PI - 0.02, k as f32 / 8.0).sin_cos(); self.side(side, a - (r + 0.004) * c, (up + (r + 0.004) * s).max(lo(*a)), -0.002) }).collect();
                    f.pipe(&lip, |_| 0.011, 6, skin(a - r - 0.01, up + 0.1, 0.0));
                }
            }
        }
    }

    /// Closes the hull at height `y`, crowned by `crown`.
    pub fn lid(&self, f: &mut Forge, n: (usize, usize), y: f32, crown: f32, skin: Skin) {
        let e = 0.9;
        let c = |side: f32, t: f32| self.corner(side, t, y, 0.0);
        let bend = |t: f32| lerp(-e, e, t); // across an end: from the left corner to the right
        let end = |s: f32, t: f32| { let k = bend(t); c(if k < 0.0 { -1.0 } else { 1.0 }, s * (FRAC_PI_2 - k.abs())) };
        let edge = |side: f32, u: f32| c(side, lerp(-(FRAC_PI_2 - e), FRAC_PI_2 - e, u));
        f.patch(n, &|t| end(-1.0, t), &|t| end(1.0, t), &|u| edge(-1.0, u), &|u| edge(1.0, u), &|u, t| v(0.0, crown * (1.0 - (2.0 * u - 1.0).powi(4)) * (1.0 - (2.0 * t - 1.0).powi(4)), 0.0), skin);
    }
}

/// A window: `q` on the flat map `onto(p, out)`, in its black seal.
pub(crate) fn window(f: &mut Forge, q: [Vec2; 4], n: (usize, usize), onto: &dyn Fn(Vec2, f32) -> Vec3, cell: Cell) {
    let c = (q[0] + q[1] + q[2] + q[3]) / 4.0;
    let n = (f.n(n.0, 2), f.n(n.1, 2));
    f.panel(q.map(|p| p + (p - c).signum() * 0.022), 0.10, n, |p| onto(p, 0.003), SATIN);
    f.panel(q, 0.10, n, |p| onto(p, 0.0065), Skin(cell, [1.0; 3]));
}

/// A number plate in the middle of the front (`end` -1) or the rear (1).
pub(crate) fn plate(f: &mut Forge, at: Vec3, end: f32, cell: Cell) {
    f.set(at, if end < 0.0 { Quat::from_rotation_y(PI) } else { Quat::IDENTITY }, |f| {
        f.block(Vec3::ZERO, v(0.225, 0.062, 0.006), 0.003, SATIN);
        f.panel([p2(-0.218, 0.056), p2(0.218, 0.056), p2(0.218, -0.056), p2(-0.218, -0.056)], 0.03, (2, 2), |p| p.extend(0.0075), Skin(cell, [1.0; 3]));
    });
}

/// A door mirror on the right (`side` 1) or left, its arm from `root`.
pub(crate) fn door_mirror(f: &mut Forge, side: f32, root: Vec3, out: f32, half: Vec3, shell: Skin) {
    let m = v(side, 1.0, 1.0);
    f.pipe(&[root * m, (root + v(out * 0.6, 0.02, 0.0)) * m], |_| 0.018, 6, SATIN);
    f.set((root + v(out, 0.05, 0.0)) * m, Quat::from_rotation_y(-0.15 * side), |f| {
        f.sheet(f.n(5, 2), f.n(16, 6), |u, t| {
            let (s, c) = (t * TAU).sin_cos();
            let sq = |x: f32| x.signum() * x.abs().powf(0.6);
            let a = u * FRAC_PI_2;
            v(half.x * sq(c) * a.sin().powf(0.7), half.y * sq(s) * a.sin().powf(0.7), -half.z * a.cos())
        }, |_, _| shell);
        f.panel([p2(-half.x, half.y), p2(half.x, half.y), p2(half.x, -half.y), p2(-half.x, -half.y)].map(|p| p * 0.97), 0.5, (4, 4), |p| p.extend(0.001), SATIN);
        f.panel([p2(-half.x, half.y), p2(half.x, half.y), p2(half.x, -half.y), p2(-half.x, -half.y)].map(|p| p * 0.86), 0.5, (4, 4), |p| p.extend(0.004), CHROME);
    });
}

pub(crate) fn handle(f: &mut Forge, at: Vec3, side: f32, skin: Skin) {
    f.block(at - v(0.004 * side, 0.0, 0.0), v(0.004, 0.026, 0.075), 0.003, GAP);
    f.block(at + v(0.016 * side, 0.004, 0.0), v(0.009, 0.012, 0.085), 0.006, skin);
}

pub(crate) fn round_lamp(f: &mut Forge, at: Vec3, r: f32, end: f32, cell: Cell) {
    f.set(at, Quat::from_rotation_y(-FRAC_PI_2 * end), |f| f.turned(&[(r * 1.18, -0.02), (r * 1.18, 0.012), (r * 1.02, 0.020), (r, 0.008)], 24, |_| CHROME));
    f.mapped(f.n(4, 2), f.n(22, 8), |u, t| { let (s, c) = (t * TAU).sin_cos(); at + v(r * u * c, r * u * s, end * (0.006 + 0.022 * (1.0 - u * u))) }, |_, _| Skin(cell, [1.0; 3]), &|u, t| { let (s, c) = (t * TAU).sin_cos(); p2(0.5 + 0.46 * u * c, 0.5 - 0.46 * u * s) });
}

// ---- Hatchback ----

const TUB: Hull = Hull {
    w: &[(0.18, 0.672), (0.26, 0.708), (0.40, 0.738), (0.56, 0.750), (0.70, 0.752), (0.82, 0.742), (0.92, 0.716), (1.02, 0.686)],
    front: &[(0.18, -1.69), (0.26, -1.785), (0.36, -1.845), (0.48, -1.862), (0.60, -1.842), (0.72, -1.780), (0.82, -1.680), (0.98, -1.48)],
    rear: &[(0.18, 1.45), (0.30, 1.565), (0.42, 1.612), (0.56, 1.618), (0.62, 1.602), (0.66, 1.560), (0.86, 1.545), (1.02, 1.500)],
    square: [3.4, 5.0],
};
const CABIN: Hull = Hull {
    w: &[(0.88, 0.712), (1.0, 0.688), (1.2, 0.636), (1.34, 0.594), (1.42, 0.556), (1.462, 0.506), (1.48, 0.446)],
    front: &[(0.88, -1.02), (0.95, -0.915), (1.40, -0.285), (1.462, -0.165), (1.48, -0.06)],
    rear: &[(0.90, 1.530), (1.0, 1.500), (1.10, 1.465), (1.36, 1.325), (1.43, 1.255), (1.462, 1.195), (1.48, 1.11)],
    square: [4.4, 5.0],
};
/// The shoulder line: where the sides end and the bonnet and the glasshouse begin.
fn shoulder(z: f32) -> f32 {
    key(z, &[(-1.80, 0.768), (-1.60, 0.822), (-1.2, 0.898), (-0.80, 0.940), (0.3, 0.965), (1.1, 0.995), (1.6, 0.998)])
}

/// The bonnet, from the front's edge (at height `brow`) up to the windscreen's foot at `back`, with its creases and
/// shut lines.
pub(crate) fn bonnet(f: &mut Forge, tub: &Hull, shoulder: &dyn Fn(f32) -> f32, brow: f32, back: f32) {
    let e = 0.62;
    let edge = |side: f32, turn: f32| { let z = tub.at(turn, brow).z; tub.corner(side, turn, shoulder(z), 0.0) };
    let end = tub.turn_at(back, shoulder(back));
    let front = |t: f32| { let k = lerp(-e, e, t); edge(if k < 0.0 { -1.0 } else { 1.0 }, -FRAC_PI_2 + k.abs()) };
    let rear = |t: f32| v(lerp(-1.0, 1.0, t) * tub.side(1.0, back, shoulder(back), 0.0).x, shoulder(back), back);
    let left = |u: f32| edge(-1.0, lerp(-FRAC_PI_2 + e, end, u));
    let right = |u: f32| edge(1.0, lerp(-FRAC_PI_2 + e, end, u));
    let crown = |u: f32, t: f32| { let s = (2.0 * t - 1.0).abs(); v(0.0, 0.052 * (1.0 - s.powi(3)) * ease(0.0, 0.30, u) + 0.008 * (1.0 - (s - 0.56).abs() / 0.10).max(0.0) * ease(0.05, 0.4, u), 0.0) };
    f.patch((f.n(18, 6), f.n(20, 8)), &front, &rear, &left, &right, &crown, PAINT);
    if f.fine() {
        let bonnet = patch(&front, &rear, &left, &right, &crown);
        let onto = |p: Vec2| bonnet(p.x, p.y) + v(0.0, 0.0025, 0.0);
        f.line(&[p2(0.06, 0.08), p2(0.4, 0.075), p2(0.94, 0.07)], 0.007, true, onto, GAP);
        f.line(&[p2(0.06, 0.92), p2(0.4, 0.925), p2(0.94, 0.93)], 0.007, true, onto, GAP);
        f.line(&[p2(0.05, 0.10), p2(0.03, 0.5), p2(0.05, 0.90)], 0.007, true, onto, GAP);
        for side in SIDES {
            f.block(bonnet(0.88, 0.5 + 0.17 * side) + v(0.0, 0.006, 0.0), v(0.012, 0.006, 0.009), 0.004, SATIN); // washer jets
        }
    }
}

fn hatch(f: &mut Forge, taxi: bool) {
    let axles = [-1.18, 1.18];
    let sill = |z: f32| key(z, &[(-1.85, 0.235), (-1.5, 0.205), (1.3, 0.215), (1.60, 0.275)]);
    TUB.wall(f, (f.n(96, 24), f.n(24, 6)), &sill, &shoulder, (&axles, 0.272, 0.330), &|_, y, _| if y < 0.235 { PLASTIC } else { PAINT });
    CABIN.wall(f, (f.n(72, 20), f.n(12, 5)), &|z| shoulder(z) - 0.03, &|_| 1.478, (&[], 0.0, 0.0), &|_, _, _| PAINT);
    CABIN.lid(f, (f.n(18, 5), f.n(12, 4)), 1.478, 0.022, PAINT);
    f.sheet(2, 1, |u, t| v(lerp(-0.46, 0.46, t), 0.215, lerp(-1.45, 1.30, u)), |_, _| GAP); // underneath

    bonnet(f, &TUB, &shoulder, 0.82, -0.84);

    // The face: a thin smiling slot with the emblem in it, a big six-sided mouth below, tall almond lamps.
    let nose = |p: Vec2| TUB.face(-1.0, p.x, p.y, 0.005);
    let smile = |k: f32, d: f32| p2(0.40 * k, 0.716 + 0.030 * k * k + d);
    for (d, w, out, skin) in [(0.0, 0.034, 0.004, SATIN), (-0.004, 0.012, 0.009, CHROME)] {
        f.line(&[smile(-1.0, d), smile(-0.5, d), smile(0.0, d), smile(0.5, d), smile(1.0, d)], w, true, |p| TUB.face(-1.0, p.x, p.y, out), skin);
    }
    f.emblem(TUB.face(-1.0, 0.0, 0.720, 0.014), Quat::from_rotation_y(PI) * Quat::from_rotation_x(-0.35), 0.044);
    // The mouth: an upper and a lower half meeting at its widest.
    for (top, low, wide, deep) in [(0.612, 0.470, 0.385, 0.500), (0.470, 0.318, 0.500, 0.410)] {
        f.panel([p2(-wide, top), p2(wide, top), p2(deep, low), p2(-deep, low)], 0.0, (f.n(22, 6), f.n(6, 2)), nose, SATIN);
        let m = 0.030;
        f.panel([p2(-wide + m, top - if top > 0.5 { 0.022 } else { 0.0 }), p2(wide - m, top - if top > 0.5 { 0.022 } else { 0.0 }), p2(deep - m, low + if top > 0.5 { 0.0 } else { 0.022 }), p2(-deep + m, low + if top > 0.5 { 0.0 } else { 0.022 })], 0.0, (f.n(22, 6), f.n(6, 2)), |p| TUB.face(-1.0, p.x, p.y, 0.008), Skin(Cell::Mesh, [1.0; 3]));
    }
    if f.fine() {
        for y in [0.545, 0.400] {
            let w = if y > 0.5 { 0.41 } else { 0.43 };
            let bar: Vec<Vec3> = (0..=8).map(|k| TUB.face(-1.0, lerp(-w, w, k as f32 / 8.0), y, 0.010)).collect();
            f.pipe(&bar, |_| 0.009, 6, SATIN);
        }
    }
    let kind = if taxi { Cell::CabPlate } else { Cell::CarPlate };
    plate(f, TUB.face(-1.0, 0.0, 0.470, 0.020), -1.0, kind);
    for side in SIDES {
        // Headlamps wrap the corners.
        let onto = |out: f32| move |p: Vec2| TUB.corner(side, p.x, p.y, out);
        let q = |g: f32| [p2(-1.09 - g, 0.748 + g * 0.6), p2(-0.60 + g, 0.852 + g * 0.6), p2(-0.64 + g, 0.700 - g * 0.6), p2(-0.97 - g, 0.585 - g * 0.6)];
        f.panel(q(0.016), 0.45, (f.n(10, 4), f.n(6, 3)), onto(0.004), SATIN);
        f.lens(q(0.0), 0.45, (f.n(10, 4), f.n(8, 3)), onto(0.007), v(0.4 * side, 0.0, -0.8), 0.020, Skin(Cell::Head, [1.0; 3]));
        if f.fine() {
            f.panel([p2(-1.00, 0.395), p2(-0.88, 0.395), p2(-0.88, 0.325), p2(-1.00, 0.325)], 0.5, (4, 4), onto(0.006), SATIN);
            f.lens([p2(-0.98, 0.385), p2(-0.90, 0.385), p2(-0.90, 0.335), p2(-0.98, 0.335)], 0.9, (4, 4), onto(0.008), v(0.3 * side, 0.0, -0.9), 0.008, Skin(Cell::Head, [0.8; 3]));
        }

        // The glasshouse: two door windows, a broad painted pillar behind them.
        let glass = |p: Vec2, out: f32| CABIN.side(side, p.x, p.y, out);
        f.panel([p2(-0.760, 0.980), p2(0.985, 1.042), p2(0.880, 1.385), p2(-0.180, 1.396)], 0.08, (f.n(20, 6), f.n(6, 2)), |p| glass(p, 0.0025), SATIN);
        f.panel([p2(-0.60, 1.000), p2(0.205, 1.012), p2(0.205, 1.372), p2(-0.15, 1.374)], 0.06, (f.n(12, 4), f.n(6, 2)), |p| glass(p, 0.006), Skin(Cell::SideGlass, [1.0; 3]));
        f.panel([p2(0.290, 1.016), p2(0.930, 1.058), p2(0.848, 1.364), p2(0.290, 1.370)], 0.10, (f.n(10, 3), f.n(6, 2)), |p| glass(p, 0.006), Skin(Cell::SideGlass, [1.0; 3]));
        let body = |p: Vec2| TUB.side(side, p.x, p.y, 0.0025);
        if f.fine() {
            // Doors: shut lines, frames, handles, a rubbing strip, the filler flap.
            let gap = 0.008;
            f.line(&[p2(-0.735, 0.92), p2(-0.755, 0.75), p2(-0.75, 0.45), p2(-0.70, 0.285)], gap, true, body, GAP);
            f.line(&[p2(0.245, 0.965), p2(0.25, 0.6), p2(0.255, 0.285)], gap, true, body, GAP);
            f.line(&[p2(1.030, 1.000), p2(1.030, 0.84), p2(0.960, 0.680), p2(0.845, 0.56), p2(0.795, 0.42), p2(0.785, 0.285)], gap, true, body, GAP);
            f.line(&[p2(-0.70, 0.285), p2(0.0, 0.283), p2(0.775, 0.285)], gap, true, body, GAP);
            f.line(&[p2(-0.760, 0.976), p2(0.2, 0.998), p2(0.985, 1.036)], 0.014, true, |p| glass(p, 0.005), Skin(Cell::Satin, [0.09; 3])); // the waist rail
            f.line(&[p2(-0.16, 1.400), p2(0.4, 1.412), p2(1.080, 1.395), p2(1.200, 1.20), p2(1.27, 1.00)], 0.010, true, |p| glass(p, 0.003), GAP); // the gutter
            for (z, y) in [(0.110, 0.860), (0.865, 0.875)] {
                handle(f, TUB.side(side, z, y, 0.002), side, if taxi { SATIN } else { PAINT });
            }
            if side > 0.0 {
                f.line(&[p2(1.13, 0.86), p2(1.27, 0.86), p2(1.27, 0.74), p2(1.13, 0.74), p2(1.13, 0.86)], 0.005, false, body, GAP);
            }
            f.panel([p2(-0.815, 0.740), p2(-0.755, 0.740), p2(-0.765, 0.715), p2(-0.825, 0.715)], 0.4, (3, 2), |p| TUB.side(side, p.x, p.y, 0.006), Skin(Cell::Blink, [1.0; 3]));
            f.line(&[p2(-1.525, 0.600), p2(-1.58, 0.52), p2(-1.58, 0.30)], gap, true, |p| TUB.side(side, p.x, p.y, 0.003), GAP); // bumper to wing
            f.line(&[p2(1.44, 0.655), p2(1.50, 0.64), p2(1.55, 0.635)], gap, true, |p| TUB.side(side, p.x, p.y, 0.003), GAP);
        }
        // A pressed crease along the doors, and black rubbing strips low down.
        f.panel([p2(-0.72, 0.530), p2(0.80, 0.530), p2(0.80, 0.482), p2(-0.72, 0.482)], 0.10, (f.n(12, 4), 3), |p| TUB.side(side, p.x, p.y, 0.010), if taxi { PLASTIC } else { SATIN });
        door_mirror(f, side, v(0.668, 1.003, -0.595), 0.105, v(0.085, 0.056, 0.070), if taxi { SATIN } else { PAINT });

        // Tail lamps, high on the corners.
        let q = |g: f32| [p2(0.60 - g, 0.990 + g * 0.8), p2(0.90 + g, 0.965 + g * 0.8), p2(1.02 + g, 0.735 - g * 0.8), p2(0.74 - g, 0.680 - g * 0.8)];
        f.panel(q(0.014), 0.40, (f.n(6, 3), f.n(8, 3)), onto(0.004), SATIN);
        f.lens(q(0.0), 0.40, (f.n(6, 3), f.n(8, 3)), onto(0.007), v(0.5 * side, 0.0, 0.8), 0.018, Skin(Cell::Tail, [1.0; 3]));
        if f.fine() {
            f.panel([p2(0.78, 0.790), p2(0.96, 0.790), p2(0.98, 0.745), p2(0.80, 0.735)], 0.4, (4, 3), onto(0.022), Skin(Cell::Blink, [1.0; 3]));
            f.panel([p2(0.95, 0.400), p2(1.13, 0.400), p2(1.13, 0.370), p2(0.95, 0.370)], 0.2, (4, 2), onto(0.005), Skin(Cell::Enamel, [0.5, 0.02, 0.02]));
        }
    }

    // Windscreen in its black band, wipers, the scuttle under it.
    let screen = |p: Vec2, out: f32| CABIN.face(-1.0, p.x, p.y, out);
    f.panel([p2(-0.575, 1.412), p2(0.575, 1.412), p2(0.680, 0.940), p2(-0.680, 0.940)], 0.05, (f.n(18, 6), f.n(8, 3)), |p| screen(p, 0.003), SATIN);
    f.panel([p2(-0.538, 1.392), p2(0.538, 1.392), p2(0.625, 0.982), p2(-0.625, 0.982)], 0.07, (f.n(18, 6), f.n(8, 3)), |p| screen(p, 0.008), Skin(Cell::Windscreen, [1.0; 3]));
    if f.fine() {
        for (x, tip) in [(-0.40, 0.06), (0.10, 0.52)] {
            let on = |k: f32| screen(p2(lerp(x, tip, k), lerp(0.958, 1.008, k)), 0.022);
            f.pipe(&[on(0.0), on(0.5), on(1.0)], |t| lerp(0.009, 0.005, t), 6, SATIN);
            let on = |k: f32| screen(p2(lerp(x + 0.10, tip + 0.06, k), lerp(0.975, 1.013, k)), 0.014);
            f.pipe(&[on(0.0), on(0.5), on(1.0)], |_| 0.005, 4, RUBBER);
        }
        f.block(screen(p2(0.0, 1.36), -0.03), v(0.10, 0.028, 0.010), 0.008, SATIN); // the inside mirror
    }

    // The tailgate: window, spoiler, handle, plate, bumper.
    let gate = |p: Vec2, out: f32| CABIN.face(1.0, p.x, p.y, out);
    window(f, [p2(0.490, 1.368), p2(-0.490, 1.368), p2(-0.575, 1.065), p2(0.575, 1.065)], (14, 6), &gate, Cell::RearWindow);
    let back = |p: Vec2| TUB.face(1.0, p.x, p.y, 0.003);
    f.sheet(f.n(12, 4), f.n(8, 4), |u, t| { let x = lerp(-0.52, 0.52, u); let (s, c) = lerp(-0.4, PI, t).sin_cos(); let e = CABIN.face(1.0, x, 1.445, 0.0); v(x, 1.452 + 0.020 * s, e.z + 0.015 + 0.076 * c) }, |_, _| PAINT);
    plate(f, TUB.face(1.0, 0.0, 0.480, 0.012), 1.0, kind);
    f.emblem(TUB.face(1.0, 0.0, 0.925, 0.006), Quat::from_rotation_x(-0.12), 0.040);
    f.panel([p2(0.36, 0.565), p2(-0.36, 0.565), p2(-0.30, 0.395), p2(0.30, 0.395)], 0.10, (f.n(14, 4), f.n(4, 2)), back, Skin(Cell::Paint, [0.8; 3]));
    if f.fine() {
        f.line(&[p2(-0.545, 1.03), p2(-0.545, 0.90), p2(-0.505, 0.655), p2(0.505, 0.655), p2(0.545, 0.90), p2(0.545, 1.03)], 0.008, false, back, GAP);
        f.pipe(&[gate(p2(0.0, 1.075), 0.018), gate(p2(-0.12, 1.085), 0.020), gate(p2(-0.32, 1.10), 0.018)], |_| 0.007, 6, SATIN);
        f.ball(gate(p2(0.0, 1.075), 0.010), v(0.022, 0.022, 0.020), SATIN);
        f.pipe(&[v(0.0, 1.495, 0.98), v(0.0, 1.70, 1.20)], |t| lerp(0.007, 0.003, t), 5, SATIN);
        f.ball(v(0.0, 1.497, 0.975), v(0.020, 0.012, 0.028), SATIN);
        for side in SIDES {
            f.line(&[p2(0.0, 0.40 * side), p2(0.5, 0.41 * side), p2(1.02, 0.39 * side)], 0.012, true, |p| v(p.y, 1.4785 + 0.022 * (1.0 - (p.y / 0.45).powi(4)) * (1.0 - ((p.x - 0.52) / 0.62).powi(4)).max(0.0), p.x), GAP); // roof gutters
        }
    }
    f.pipe(&[v(-0.42, 0.235, 1.30), v(-0.42, 0.230, 1.625)], |_| 0.024, 10, Skin(Cell::Cast, [0.35, 0.33, 0.31]));
    if taxi {
        roof_sign(f, v(0.0, 1.50, 0.12));
    }
}

/// The third brake lamp, inside the top of the rear window: shown only while braking.
pub fn stop_lamp(f: &mut Forge) {
    f.block(CABIN.face(1.0, 0.0, 1.345, 0.012), v(0.13, 0.012, 0.004), 0.003, SATIN);
    f.panel([p2(-0.12, 1.352), p2(0.12, 1.352), p2(0.12, 1.338), p2(-0.12, 1.338)], 0.1, (4, 1), |p| CABIN.face(1.0, p.x, p.y, 0.020), Skin(Cell::Tail, [1.0; 3]));
}

/// A taxi's lit sign on two feet.
fn roof_sign(f: &mut Forge, at: Vec3) {
    f.block(at + v(0.0, 0.012, 0.0), v(0.20, 0.010, 0.045), 0.006, SATIN);
    let half = |y: f32| v(lerp(0.235, 0.205, y), lerp(0.02, 0.145, y), lerp(0.062, 0.030, y));
    for end in SIDES {
        f.mapped(1, 1, |u, t| { let h = half(1.0 - t); at + v(lerp(-h.x, h.x, u) * end, h.y, h.z * end) }, |_, _| Skin(Cell::Taxi, [1.0; 3]), &|u, t| p2(u, t));
        f.sheet(1, 1, |u, t| { let h = half(1.0 - t); at + v(h.x * end, h.y, lerp(-h.z, h.z, u)) }, |_, _| Skin(Cell::Enamel, [0.93, 0.74, 0.1]));
    }
    f.sheet(1, 1, |u, t| { let h = half(1.0); at + v(lerp(-h.x, h.x, u), h.y, lerp(-h.z, h.z, t)) }, |_, _| Skin(Cell::Enamel, [0.93, 0.74, 0.1]));
}

fn car_wheel(f: &mut Forge) {
    tyre(f, 0.272, 0.180, 0.078, 20);
    alloy(f, 0.178, 0.064, 5, true, ALLOY);
    disc(f, 0.125, -0.02);
    f.turned(&[(0.174, -0.068), (0.0, -0.064)], 20, |_| GAP);
    f.turned(&[(0.030, 0.060), (0.028, 0.070), (0.0, 0.072)], 14, |_| SATIN);
}

/// A pressed steel wheel with its cap and nuts: `r` the tyre's, `rim` the rim's radius, `half` the half-width.
pub(crate) fn pressed(f: &mut Forge, r: f32, rim: f32, half: f32, pitches: usize, skin: Skin) {
    tyre(f, r, rim, half, pitches);
    let k = half / 0.088;
    f.turned(&[(rim + 0.006, 0.074 * k), (rim - 0.012, 0.070 * k), (rim - 0.022, 0.030 * k), (rim * 0.74, 0.022 * k), (rim * 0.60, 0.044 * k), (rim * 0.36, 0.046 * k), (rim * 0.30, 0.060 * k), (0.0, 0.066 * k)], 28, |_| skin);
    f.turned(&[(rim + 0.006, -0.074 * k), (rim - 0.02, -0.06 * k), (0.0, -0.04 * k)], 18, |_| GAP);
    if f.fine() {
        for j in 0..5 {
            let (s, c) = (j as f32 * TAU / 5.0).sin_cos();
            f.set(v(0.046 * k, rim * 0.48 * c, rim * 0.48 * s), Quat::IDENTITY, |f| f.turned(&[(0.010, 0.0), (0.009, 0.014), (0.0, 0.015)], 6, |_| CHROME));
        }
        for j in 0..10 {
            let (s, c) = ((j as f32 + 0.5) * TAU / 10.0).sin_cos();
            f.set(v(0.0335 * k, rim * 0.69 * c, rim * 0.69 * s), Quat::IDENTITY, |f| f.turned(&[(rim * 0.075, 0.0), (0.0, 0.0005)], 8, |_| GAP));
        }
    }
}

fn steel_wheel(f: &mut Forge) {
    pressed(f, 0.272, 0.168, 0.076, 20, Skin(Cell::Alloy, [0.50, 0.51, 0.53]));
}
fn van_wheel(f: &mut Forge) {
    pressed(f, 0.32, 0.192, 0.095, 20, Skin(Cell::Alloy, [0.60, 0.61, 0.62]));
}
fn bus_wheel(f: &mut Forge) {
    pressed(f, 0.44, 0.245, 0.125, 24, Skin(Cell::Enamel, [0.62, 0.10, 0.08]));
}
fn tempo_wheel(f: &mut Forge) {
    pressed(f, 0.25, 0.140, 0.062, 16, Skin(Cell::Enamel, [0.72, 0.72, 0.70]));
}

// ---- Microbus ----

const VAN: Hull = Hull {
    w: &[(0.28, 0.785), (0.42, 0.838), (0.70, 0.862), (1.05, 0.865), (1.15, 0.856), (1.72, 0.775), (1.86, 0.735), (1.93, 0.680), (1.955, 0.62)],
    front: &[(0.28, -2.20), (0.42, -2.335), (0.60, -2.355), (0.80, -2.335), (0.98, -2.255), (1.08, -2.120), (1.70, -1.560), (1.86, -1.430), (1.93, -1.34), (1.955, -1.26)],
    rear: &[(0.28, 2.24), (0.42, 2.350), (0.60, 2.360), (0.66, 2.325), (1.10, 2.320), (1.75, 2.225), (1.90, 2.150), (1.955, 2.06)],
    square: [7.0, 9.0],
};

fn microbus(f: &mut Forge) {
    let axles = [-1.38, 1.3];
    let sill = |z: f32| key(z, &[(-2.35, 0.32), (-2.0, 0.285), (2.0, 0.285), (2.36, 0.33)]);
    VAN.wall(f, (f.n(104, 26), f.n(30, 9)), &sill, &|_| 1.953, (&axles, 0.32, 0.395), &|_, y, _| if y < 0.36 { PLASTIC } else { PAINT });
    VAN.lid(f, (f.n(18, 5), f.n(12, 4)), 1.953, 0.030, PAINT);
    f.sheet(2, 1, |u, t| v(lerp(-0.55, 0.55, t), 0.29, lerp(-2.15, 2.2, u)), |_, _| GAP);

    let nose = |out: f32| move |p: Vec2| VAN.face(-1.0, p.x, p.y, out);
    f.panel([p2(-0.42, 0.900), p2(0.42, 0.900), p2(0.40, 0.765), p2(-0.40, 0.765)], 0.12, (f.n(12, 4), f.n(5, 2)), nose(0.004), SATIN);
    f.panel([p2(-0.40, 0.885), p2(0.40, 0.885), p2(0.38, 0.780), p2(-0.38, 0.780)], 0.12, (f.n(12, 4), f.n(5, 2)), nose(0.008), Skin(Cell::Slots, [1.0; 3]));
    f.panel([p2(-0.56, 0.470), p2(0.56, 0.470), p2(0.60, 0.350), p2(-0.60, 0.350)], 0.15, (f.n(14, 5), f.n(4, 2)), nose(0.005), Skin(Cell::Mesh, [1.0; 3]));
    plate(f, VAN.face(-1.0, 0.0, 0.565, 0.010), -1.0, Cell::CabPlate);
    if f.fine() {
        for y in [0.885, 0.832, 0.780] {
            let bar: Vec<Vec3> = (0..=8).map(|k| VAN.face(-1.0, lerp(-0.40, 0.40, k as f32 / 8.0), y, 0.012)).collect();
            f.pipe(&bar, |_| 0.007, 6, CHROME);
        }
        let split: Vec<Vec2> = (0..=10).map(|k| p2(lerp(-0.76, 0.76, k as f32 / 10.0), 0.665)).collect();
        f.line(&split, 0.008, true, nose(0.003), GAP);
        let lid: Vec<Vec2> = (0..=10).map(|k| { let t = lerp(-1.0f32, 1.0, k as f32 / 10.0); p2(0.68 * t, 0.955 - 0.03 * t.abs().powi(3)) }).collect();
        f.line(&lid, 0.007, true, nose(0.003), GAP); // the bonnet
    }
    // Windscreen and wipers.
    f.panel([p2(-0.700, 1.735), p2(0.700, 1.735), p2(0.800, 1.055), p2(-0.800, 1.055)], 0.05, (f.n(18, 6), f.n(10, 3)), nose(0.004), SATIN);
    f.panel([p2(-0.650, 1.705), p2(0.650, 1.705), p2(0.735, 1.110), p2(-0.735, 1.110)], 0.07, (f.n(18, 6), f.n(10, 3)), nose(0.009), Skin(Cell::Windscreen, [1.0; 3]));
    f.panel([p2(-0.640, 1.715), p2(0.640, 1.715), p2(0.655, 1.610), p2(-0.655, 1.610)], 0.05, (f.n(12, 4), 2), nose(0.012), Skin(Cell::Stripe, [1.0; 3])); // a painted sun strip
    if f.fine() {
        for (x, tip) in [(-0.50, -0.02), (0.06, 0.56)] {
            let on = |k: f32| VAN.face(-1.0, lerp(x, tip, k), lerp(1.085, 1.150, k), 0.022);
            f.pipe(&[on(0.0), on(0.5), on(1.0)], |t| lerp(0.010, 0.006, t), 6, SATIN);
        }
    }
    for side in SIDES {
        let onto = |out: f32| move |p: Vec2| VAN.corner(side, p.x, p.y, out);
        let q = |g: f32| [p2(-1.18 - g, 0.905 + g * 0.6), p2(-0.74 + g, 0.925 + g * 0.6), p2(-0.76 + g, 0.765 - g * 0.6), p2(-1.16 - g, 0.755 - g * 0.6)];
        f.panel(q(0.014), 0.2, (f.n(9, 4), f.n(6, 3)), onto(0.004), SATIN);
        f.lens(q(0.0), 0.2, (f.n(9, 4), f.n(6, 3)), onto(0.007), v(0.4 * side, 0.0, -0.8), 0.014, Skin(Cell::Head, [1.0; 3]));
        f.panel([p2(-0.715, 0.915), p2(-0.655, 0.910), p2(-0.665, 0.775), p2(-0.72, 0.770)], 0.2, (3, 3), onto(0.008), Skin(Cell::Blink, [1.0; 3]));

        // Glass: the cab's door, then the saloon's long panes, on one black band.
        let wall = |out: f32| move |p: Vec2| VAN.side(side, p.x, p.y, out);
        f.panel([p2(-1.830, 1.125), p2(2.090, 1.140), p2(2.020, 1.700), p2(-1.360, 1.700)], 0.04, (f.n(24, 8), f.n(8, 3)), wall(0.003), SATIN);
        f.panel([p2(-1.660, 1.150), p2(-0.790, 1.150), p2(-0.790, 1.672), p2(-1.250, 1.672)], 0.06, (f.n(10, 3), f.n(7, 3)), wall(0.007), Skin(Cell::SideGlass, [1.0; 3]));
        f.panel([p2(-0.690, 1.150), p2(0.700, 1.150), p2(0.700, 1.672), p2(-0.690, 1.672)], 0.05, (f.n(10, 3), f.n(7, 3)), wall(0.007), Skin(Cell::BusGlass, [1.0; 3]));
        f.panel([p2(0.770, 1.150), p2(2.050, 1.160), p2(1.985, 1.672), p2(0.770, 1.672)], 0.05, (f.n(10, 3), f.n(7, 3)), wall(0.007), Skin(Cell::BusGlass, [1.0; 3]));
        // Two bands along the side, as the route's cooperative paints them.
        f.panel([p2(-2.02, 0.965), p2(2.16, 0.965), p2(2.16, 0.850), p2(-2.06, 0.850)], 0.02, (f.n(26, 9), 3), wall(0.003), Skin(Cell::Stripe, [1.0; 3]));
        f.panel([p2(-2.06, 0.825), p2(2.16, 0.825), p2(2.16, 0.795), p2(-2.07, 0.795)], 0.02, (f.n(26, 9), 1), wall(0.003), Skin(Cell::Stripe, [1.0; 3]));
        if f.fine() {
            let gap = 0.009;
            f.line(&[p2(-1.72, 1.13), p2(-1.80, 0.98), p2(-1.83, 0.80)], gap, true, wall(0.005), GAP);
            f.line(&[p2(-0.74, 1.70), p2(-0.74, 1.0), p2(-0.74, 0.36)], gap, true, wall(0.008), GAP);
            f.line(&[p2(-0.975, 0.36), p2(-0.85, 0.36), p2(-0.74, 0.36)], gap, true, wall(0.004), GAP);
            f.line(&[p2(0.02, 1.15), p2(0.02, 1.672)], 0.022, false, wall(0.010), SATIN); // sliding panes
            f.line(&[p2(1.42, 1.155), p2(1.42, 1.672)], 0.022, false, wall(0.010), SATIN);
            handle(f, VAN.side(side, -0.86, 0.985, 0.004), side, SATIN);
            if side < 0.0 {
                // The sliding door on the kerb side and its rail.
                f.line(&[p2(0.735, 1.70), p2(0.735, 1.0), p2(0.735, 0.36), p2(0.0, 0.36), p2(-0.74, 0.36)], gap, false, wall(0.005), GAP);
                f.line(&[p2(0.78, 1.055), p2(2.10, 1.055)], 0.022, false, wall(0.006), GAP);
                handle(f, VAN.side(side, -0.58, 0.985, 0.004), side, SATIN);
            }
            f.line(&[p2(-1.35, 1.735), p2(0.4, 1.755), p2(2.05, 1.745)], 0.012, true, wall(0.004), GAP);
        }
        door_mirror(f, side, v(0.835, 1.130, -1.640), 0.135, v(0.070, 0.105, 0.060), SATIN);
        // Tall tail lamps.
        let q = |g: f32| [p2(0.80 - g, 1.080 + g), p2(1.02 + g, 1.080 + g), p2(1.02 + g, 0.700 - g), p2(0.80 - g, 0.700 - g)];
        f.panel(q(0.014), 0.12, (3, f.n(8, 3)), onto(0.004), SATIN);
        f.lens(q(0.0), 0.12, (f.n(4, 2), f.n(8, 3)), onto(0.007), v(0.4 * side, 0.0, 0.8), 0.012, Skin(Cell::Tail, [1.0; 3]));
        f.panel([p2(0.82, 0.900), p2(1.00, 0.900), p2(1.00, 0.820), p2(0.82, 0.820)], 0.1, (3, 2), onto(0.021), Skin(Cell::Blink, [1.0; 3]));
    }
    let back = |p: Vec2, out: f32| VAN.face(1.0, p.x, p.y, out);
    window(f, [p2(0.610, 1.690), p2(-0.610, 1.690), p2(-0.665, 1.190), p2(0.665, 1.190)], (10, 6), &back, Cell::RearWindow);
    plate(f, VAN.face(1.0, 0.0, 0.860, 0.012), 1.0, Cell::CabPlate);
    f.block(VAN.face(1.0, 0.0, 0.960, 0.012), v(0.30, 0.018, 0.014), 0.008, CHROME);
    f.panel([p2(0.72, 0.600), p2(-0.72, 0.600), p2(-0.70, 0.400), p2(0.70, 0.400)], 0.1, (f.n(12, 4), f.n(4, 2)), |p| back(p, 0.006), PLASTIC);
    if f.fine() {
        f.line(&[p2(-0.66, 1.75), p2(-0.725, 1.15), p2(-0.72, 0.665), p2(0.72, 0.665), p2(0.725, 1.15), p2(0.66, 1.75), p2(-0.66, 1.75)], 0.009, false, |p| back(p, 0.004), GAP);
    }
    // The carrier: rails, slats, and a tarpaulin over someone's sacks.
    rack(f, (-0.62, 0.62), (-0.70, 1.85), 1.985, 0.085);
    f.block_r(v(-0.12, 2.105, 0.95), v(0.40, 0.095, 0.52), 0.07, Quat::from_rotation_y(0.05), Skin(Cell::Vinyl, [0.10, 0.24, 0.46]));
    f.pipe(&[v(-0.30, 0.27, 1.9), v(-0.30, 0.26, 2.37)], |_| 0.026, 10, Skin(Cell::Cast, [0.35, 0.33, 0.31]));
}

/// A roof carrier over `x`, `z` at height `y`, its rail `tall` above the slats.
fn rack(f: &mut Forge, x: (f32, f32), z: (f32, f32), y: f32, tall: f32) {
    let steel = Skin(Cell::Alloy, [0.42, 0.43, 0.44]);
    let r = 0.013;
    for h in [0.0, tall] {
        let c = [v(x.0, y + h, z.0), v(x.1, y + h, z.0), v(x.1, y + h, z.1), v(x.0, y + h, z.1)];
        for k in 0..4 {
            f.pipe(&[c[k], c[(k + 1) % 4]], |_| r, 6, steel);
        }
    }
    let n = ((z.1 - z.0) / if f.fine() { 0.26 } else { 0.7 }) as usize;
    for k in 0..=n {
        let at = lerp(z.0, z.1, k as f32 / n as f32);
        f.pipe(&[v(x.0, y, at), v(x.1, y, at)], |_| r * 0.8, 5, steel);
        if k % 2 == 0 {
            for x in [x.0, x.1] {
                f.pipe(&[v(x, y - 0.06, at), v(x, y + tall, at)], |_| r * 0.8, 5, steel);
            }
        }
    }
}

// ---- Minibus ----

const BUS: Hull = Hull {
    w: &[(0.42, 1.045), (0.60, 1.090), (1.0, 1.105), (1.5, 1.105), (2.35, 1.060), (2.52, 1.010), (2.60, 0.930), (2.63, 0.86)],
    front: &[(0.42, -3.50), (0.60, -3.585), (1.10, -3.590), (1.45, -3.550), (2.25, -3.400), (2.45, -3.330), (2.58, -3.22), (2.63, -3.12)],
    rear: &[(0.42, 3.50), (0.60, 3.580), (1.5, 3.575), (2.35, 3.510), (2.52, 3.450), (2.60, 3.370), (2.63, 3.28)],
    square: [9.0, 12.0],
};

fn minibus(f: &mut Forge) {
    let axles = [-2.35, 1.95];
    let sill = |z: f32| key(z, &[(-3.6, 0.48), (-3.2, 0.44), (3.1, 0.44), (3.6, 0.50)]);
    let stripe = Skin(Cell::Stripe, [1.0; 3]);
    BUS.wall(f, (f.n(96, 28), f.n(24, 9)), &sill, &|_| 2.628, (&axles, 0.44, 0.545), &|_, y, _| if y > 2.38 { stripe } else { PAINT });
    BUS.lid(f, (f.n(18, 5), f.n(12, 4)), 2.628, 0.045, Skin(Cell::Enamel, [0.86, 0.86, 0.83]));
    f.sheet(2, 1, |u, t| v(lerp(-0.75, 0.75, t), 0.45, lerp(-3.4, 3.45, u)), |_, _| GAP);

    let nose = |out: f32| move |p: Vec2| BUS.face(-1.0, p.x, p.y, out);
    // Two flat screens with a pillar between, a painted peak above.
    f.panel([p2(-0.985, 2.300), p2(0.985, 2.300), p2(1.020, 1.440), p2(-1.020, 1.440)], 0.04, (f.n(20, 6), f.n(8, 3)), nose(0.005), SATIN);
    for side in SIDES {
        f.panel([p2(0.025 * side, 2.270), p2(0.930 * side, 2.265), p2(0.965 * side, 1.480), p2(0.025 * side, 1.480)], 0.05, (f.n(10, 3), f.n(8, 3)), nose(0.010), Skin(Cell::Windscreen, [1.0; 3]));
        if f.fine() {
            let on = |k: f32| BUS.face(-1.0, lerp(0.10, 0.62, k) * side, lerp(1.465, 1.60, k), 0.028);
            f.pipe(&[on(0.0), on(0.5), on(1.0)], |t| lerp(0.013, 0.008, t), 6, SATIN);
        }
    }
    f.sheet(f.n(14, 5), 2, |u, t| { let x = lerp(-0.96, 0.96, u); let q = BUS.face(-1.0, x, 2.315, 0.0); q + v(0.0, 0.05 - 0.06 * t, -0.24 * t) }, |_, _| stripe);
    // The face: a barred grille, twin round lamps in a painted panel, a deep bumper.
    f.panel([p2(-0.98, 1.300), p2(0.98, 1.300), p2(0.98, 0.900), p2(-0.98, 0.900)], 0.10, (f.n(18, 6), f.n(5, 2)), nose(0.005), stripe);
    f.panel([p2(-0.47, 1.265), p2(0.47, 1.265), p2(0.47, 0.935), p2(-0.47, 0.935)], 0.08, (f.n(10, 4), f.n(5, 2)), nose(0.011), Skin(Cell::Mesh, [1.0; 3]));
    if f.fine() {
        for k in 0..5 {
            let y = lerp(0.945, 1.255, k as f32 / 4.0);
            f.pipe(&[BUS.face(-1.0, -0.47, y, 0.022), BUS.face(-1.0, 0.47, y, 0.022)], |_| 0.011, 6, CHROME);
        }
    }
    f.sweep(&|t| { let k = lerp(-1.0, 1.0, t); BUS.corner(k.signum(), -FRAC_PI_2 + 1.12 * k.abs(), 0.66, 0.045) }, f.n(24, 8), &|_, a| p2(0.040 * a.cos().signum() * a.cos().abs().powf(0.5), 0.105 * a.sin().signum() * a.sin().abs().powf(0.5)), f.n(12, 6), &|_, _| Skin(Cell::Satin, [0.10, 0.10, 0.11]), true);
    plate(f, BUS.face(-1.0, 0.0, 0.66, 0.095), -1.0, Cell::CabPlate);
    for side in SIDES {
        round_lamp(f, BUS.face(-1.0, 0.80 * side, 1.105, 0.012), 0.098, -1.0, Cell::Head);
        round_lamp(f, BUS.face(-1.0, 0.585 * side, 1.105, 0.012), 0.078, -1.0, Cell::Head);
        f.lens([p2(0.90 * side, 1.255), p2(0.965 * side, 1.255), p2(0.965 * side, 0.95), p2(0.90 * side, 0.95)], 0.3, (3, f.n(5, 2)), nose(0.012), -Vec3::Z, 0.014, Skin(Cell::Blink, [1.0; 3]));

        let wall = |out: f32| move |p: Vec2| BUS.side(side, p.x, p.y, out);
        // Windows in a black band; the kerb side's door is behind the front wheel's step.
        let from = if side < 0.0 { -2.02 } else { -3.05 };
        f.panel([p2(from - 0.06, 1.445), p2(3.34, 1.445), p2(3.31, 2.250), p2(from - 0.03, 2.250)], 0.03, (f.n(24, 8), f.n(8, 3)), wall(0.004), SATIN);
        let panes = 6;
        for k in 0..panes {
            let (a, b) = (lerp(from, 3.30, k as f32 / panes as f32) + 0.025, lerp(from, 3.30, (k + 1) as f32 / panes as f32) - 0.025);
            // Two rows of heads to a pane.
            f.mapped(f.n(4, 1), f.n(6, 2), |u, t| wall(0.009)(p2(lerp(a, b, u), lerp(2.220, 1.480, t))), |_, _| Skin(Cell::BusGlass, [1.0; 3]), &|u, t| p2(((k % 2) as f32 + u) / 2.0, t));
            if f.fine() {
                f.line(&[p2((a + b) / 2.0, 2.22), p2((a + b) / 2.0, 1.48)], 0.024, false, wall(0.013), ALLOY);
                f.line(&[p2(a, 1.95), p2(b, 1.95)], 0.014, false, wall(0.014), ALLOY); // guard rails
                f.line(&[p2(a, 1.62), p2(b, 1.62)], 0.014, false, wall(0.016), ALLOY);
            }
        }
        // The painted frieze under the windows, repeated along the side, and a skirt line.
        for k in 0..3 {
            let (a, b) = (lerp(-3.28, 3.40, k as f32 / 3.0), lerp(-3.28, 3.40, (k + 1) as f32 / 3.0));
            f.mapped(f.n(9, 3), 2, |u, t| wall(0.004)(p2(lerp(a, b, u), lerp(1.395, 1.075, t))), |_, _| Skin(Cell::Frieze, [1.0; 3]), &|u, t| p2(u, t));
        }
        f.panel([p2(-3.30, 0.985), p2(3.40, 0.985), p2(3.40, 0.940), p2(-3.30, 0.940)], 0.0, (f.n(20, 7), 1), |p| BUS.side(side, p.x, p.y.max(0.44 + (0.553f32.powi(2) - (p.x - axles[0]).abs().min((p.x - axles[1]).abs()).min(0.553).powi(2)).sqrt()), 0.004), stripe);
        if side < 0.0 {
            // The door: folded leaves of glass over a step.
            f.panel([p2(-3.16, 2.26), p2(-2.10, 2.26), p2(-2.10, 1.02), p2(-3.16, 1.02)], 0.03, (f.n(6, 3), f.n(8, 3)), wall(0.007), SATIN);
            for z in [-3.12, -2.61] {
                f.panel([p2(z, 2.22), p2(z + 0.47, 2.22), p2(z + 0.47, 1.10), p2(z, 1.10)], 0.05, (f.n(4, 2), f.n(6, 2)), wall(0.012), GLASS);
                if f.fine() {
                    f.pipe(&[wall(0.05)(p2(z + 0.40, 1.95)), wall(0.05)(p2(z + 0.40, 1.45))], |_| 0.012, 6, CHROME);
                }
            }
        } else if f.fine() {
            f.line(&[p2(-3.20, 1.40), p2(-3.20, 0.95)], 0.010, false, wall(0.007), GAP);
            f.line(&[p2(-2.55, 2.25), p2(-2.55, 1.02)], 0.010, false, wall(0.012), GAP);
            handle(f, BUS.side(side, -2.68, 1.42, 0.006), side, CHROME);
        }
        // Mirrors on long arms.
        let m = v(side, 1.0, 1.0);
        f.pipe(&[v(1.02, 2.22, -3.36) * m, v(1.20, 2.20, -3.56) * m, v(1.24, 2.05, -3.60) * m], |_| 0.012, 6, SATIN);
        f.block_r(v(1.24, 1.88, -3.60) * m, v(0.085, 0.17, 0.025), 0.02, Quat::from_rotation_y(-0.2 * side), SATIN);
        f.block_r(v(1.24, 1.88, -3.572) * m, v(0.072, 0.155, 0.003), 0.002, Quat::from_rotation_y(-0.2 * side), CHROME);
        // Tail lamps in a column.
        for (y, cell) in [(1.22, Cell::Tail), (1.02, Cell::Blink), (0.82, Cell::Tail)] {
            round_lamp(f, BUS.face(1.0, 0.90 * side, y, 0.006), 0.072, 1.0, cell);
        }
        f.panel([p2(1.55, 0.78), p2(1.5, 0.78), p2(1.5, 0.70), p2(1.55, 0.70)], 0.1, (2, 2), wall(0.006), Skin(Cell::Enamel, [0.75, 0.4, 0.05]));
        // Mud flaps.
        for a in axles {
            f.block(v(0.93 * side, 0.36, a + 0.60), v(0.14, 0.17, 0.006), 0.004, RUBBER);
        }
    }
    let back = |p: Vec2, out: f32| BUS.face(1.0, p.x, p.y, out);
    window(f, [p2(0.78, 2.230), p2(-0.78, 2.230), p2(-0.82, 1.560), p2(0.82, 1.560)], (12, 6), &back, Cell::RearWindow);
    f.mapped(f.n(8, 3), 2, |u, t| back(p2(lerp(-0.78, 0.78, u), lerp(1.44, 1.24, t)), 0.005), |_, _| Skin(Cell::Frieze, [1.0; 3]), &|u, t| p2(u * 0.5, t));
    plate(f, BUS.face(1.0, 0.0, 0.92, 0.012), 1.0, Cell::CabPlate);
    f.block(BUS.face(1.0, 0.0, 0.62, 0.05), v(1.02, 0.095, 0.045), 0.02, Skin(Cell::Satin, [0.10, 0.10, 0.11]));
    if f.fine() {
        f.line(&[p2(-0.70, 1.20), p2(0.70, 1.20), p2(0.70, 0.76), p2(-0.70, 0.76), p2(-0.70, 1.20)], 0.010, false, |p| back(p, 0.005), GAP);
        // A ladder up to the carrier.
        for x in [0.52, 0.80] {
            f.pipe(&[back(p2(x, 0.95), 0.07), back(p2(x, 1.7), 0.09), back(p2(x, 2.55), 0.09), v(x, 2.80, 3.30)], |_| 0.013, 6, ALLOY);
        }
        for k in 0..7 {
            let y = lerp(1.05, 2.50, k as f32 / 6.0);
            f.pipe(&[back(p2(0.52, y), 0.085), back(p2(0.80, y), 0.085)], |_| 0.011, 5, ALLOY);
        }
    }
    // The carrier's load: tarpaulins, sacks, a trunk, a rolled mat.
    rack(f, (-0.90, 0.90), (-1.7, 3.15), 2.715, 0.16);
    let load = |c: Rgb| Skin(Cell::Vinyl, c);
    f.block_r(v(-0.05, 2.90, 0.10), v(0.72, 0.17, 0.78), 0.12, Quat::from_rotation_y(0.03), load([0.10, 0.27, 0.50]));
    f.block_r(v(0.28, 2.88, 1.55), v(0.42, 0.15, 0.36), 0.03, Quat::from_rotation_y(-0.08), load([0.34, 0.20, 0.11]));
    f.ball(v(-0.42, 2.86, 1.50), v(0.34, 0.17, 0.26), Skin(Cell::Matt, [0.72, 0.66, 0.52]));
    f.ball(v(-0.40, 2.86, 2.05), v(0.32, 0.17, 0.25), Skin(Cell::Matt, [0.68, 0.62, 0.50]));
    f.pipe(&[v(-0.10, 2.84, 2.45), v(0.74, 2.84, 2.52)], |_| 0.11, 10, load([0.46, 0.10, 0.12]));
}

// ---- Tempo ----

const CAB: Hull = Hull {
    w: &[(0.36, 0.40), (0.55, 0.565), (0.75, 0.625), (1.10, 0.640), (1.70, 0.605), (1.76, 0.58)],
    front: &[(0.36, -1.36), (0.55, -1.475), (0.80, -1.520), (1.08, -1.500), (1.70, -1.270), (1.76, -1.22)],
    rear: &[(0.36, -0.42), (1.76, -0.42)],
    square: [2.9, 12.0],
};
const BOX: Hull = Hull {
    w: &[(0.38, 0.68), (0.45, 0.690), (1.15, 0.700), (1.72, 0.680), (1.76, 0.66)],
    front: &[(0.38, -0.52), (1.76, -0.52)],
    rear: &[(0.38, 1.575), (1.0, 1.60), (1.76, 1.55)],
    square: [16.0, 14.0],
};

fn tempo(f: &mut Forge) {
    let stripe = Skin(Cell::Stripe, [1.0; 3]);
    // The cab is a rounded shell open at the sides, over the single front wheel.
    for side in SIDES {
        f.sheet(f.n(18, 7), f.n(16, 6), |u, t| CAB.corner(side, lerp(-FRAC_PI_2, -0.42, u), lerp(0.36, 1.76, t), 0.0), |_, _| PAINT);
        f.sheet(f.n(8, 3), f.n(8, 3), |u, t| CAB.corner(side, lerp(-0.42, 0.0, u) - 0.0, lerp(0.38, lerp(1.06, 0.84, ease(0.0, 1.0, u)), t), 0.0).lerp(v(CAB.at(0.0, 0.8).x * side, lerp(0.38, 0.84, t), -0.50), ease(0.4, 1.0, u)), |_, _| PAINT);
        f.pipe(&[v(0.60 * side, 0.86, -0.50), v(0.60 * side, 1.75, -0.50)], |_| 0.018, 7, SATIN);
        f.pipe(&[v(0.58 * side, 1.06, -1.16), v(0.55 * side, 1.40, -1.06), v(0.54 * side, 1.74, -0.96)], |_| 0.014, 7, SATIN);
    }
    f.sheet(1, 1, |u, t| v(lerp(-0.42, 0.42, u) * lerp(0.4, 1.0, t), 0.40, lerp(-1.28, -0.50, t)), |_, _| PLASTIC);
    f.sheet(1, 1, |u, t| v(lerp(-0.58, 0.58, u), lerp(0.40, 1.74, t), -0.505), |_, _| Skin(Cell::Vinyl, [0.10, 0.10, 0.11]));
    // The driver, half seen inside: a seat, the bars, a dash.
    f.block(v(0.0, 0.72, -0.66), v(0.42, 0.07, 0.14), 0.05, VINYL);
    f.pipe(&[v(0.0, 0.55, -1.22), v(0.0, 1.06, -1.10)], |_| 0.022, 7, IRON);
    f.pipe(&[v(-0.30, 1.05, -0.96), v(-0.16, 1.09, -1.08), v(0.16, 1.09, -1.08), v(0.30, 1.05, -0.96)], |_| 0.014, 6, SATIN);

    let nose = |out: f32| move |p: Vec2| CAB.face(-1.0, p.x, p.y, out);
    f.panel([p2(-0.475, 1.665), p2(0.475, 1.665), p2(0.545, 1.120), p2(-0.545, 1.120)], 0.08, (f.n(16, 6), f.n(7, 3)), nose(0.004), SATIN);
    f.panel([p2(-0.445, 1.640), p2(0.445, 1.640), p2(0.510, 1.150), p2(-0.510, 1.150)], 0.10, (f.n(16, 6), f.n(7, 3)), nose(0.009), Skin(Cell::Windscreen, [1.0; 3]));
    f.panel([p2(-0.50, 1.045), p2(0.50, 1.045), p2(0.48, 0.975), p2(-0.48, 0.975)], 0.05, (f.n(14, 5), 2), nose(0.004), stripe);
    if f.fine() {
        let on = |k: f32| CAB.face(-1.0, lerp(0.02, 0.24, k), lerp(1.125, 1.45, k), 0.024);
        f.pipe(&[on(0.0), on(0.5), on(1.0)], |_| 0.007, 6, SATIN);
        f.panel([p2(-0.18, 0.900), p2(0.18, 0.900), p2(0.16, 0.790), p2(-0.16, 0.790)], 0.1, (6, 3), nose(0.005), Skin(Cell::Slots, [1.0; 3]));
    }
    plate(f, CAB.face(-1.0, 0.0, 0.660, 0.012), -1.0, Cell::CabPlate);
    for side in SIDES {
        round_lamp(f, CAB.face(-1.0, 0.335 * side, 0.845, 0.010), 0.075, -1.0, Cell::Head);
        f.lens([p2(0.445 * side, 0.93), p2(0.505 * side, 0.93), p2(0.505 * side, 0.87), p2(0.445 * side, 0.87)], 0.8, (3, 3), nose(0.008), -Vec3::Z, 0.014, Skin(Cell::Blink, [1.0; 3]));
        door_mirror(f, side, v(0.575, 1.18, -1.10), 0.13, v(0.050, 0.065, 0.040), SATIN);
    }
    // The front wheel's mudguard.
    f.sheet(f.n(14, 5), f.n(8, 4), |u, t| { let (a, s) = (lerp(0.35, 2.7, u), 2.0 * t - 1.0); let r = 0.30 - 0.05 * s * s; v(0.10 * s, 0.25 + r * a.sin(), -1.22 - r * a.cos()) }, |_, _| PLASTIC);
    for side in SIDES {
        f.pipe(&[v(0.085 * side, 0.25, -1.22), v(0.085 * side, 0.50, -1.12)], |_| 0.018, 6, IRON);
    }

    // The passengers' box.
    let sill = |_: f32| 0.40;
    BOX.wall(f, (f.n(44, 16), f.n(12, 5)), &sill, &|_| 1.755, (&[0.98], 0.25, 0.315), &|_, y, _| if y < 0.46 { PLASTIC } else if y < 0.98 { PAINT } else { Skin(Cell::Enamel, [0.86, 0.84, 0.78]) });
    f.sheet(1, 1, |u, t| v(lerp(-0.42, 0.42, u), 0.41, lerp(-0.5, 1.55, t)), |_, _| GAP);
    for side in SIDES {
        let wall = |out: f32| move |p: Vec2| BOX.side(side, p.x, p.y, out);
        f.panel([p2(-0.42, 1.085), p2(1.45, 1.085), p2(1.43, 1.590), p2(-0.42, 1.590)], 0.05, (f.n(8, 3), f.n(5, 2)), wall(0.003), SATIN);
        for (a, b) in [(-0.39, 0.53), (0.58, 1.41)] {
            f.panel([p2(a, 1.115), p2(b, 1.115), p2(b, 1.560), p2(a, 1.560)], 0.08, (f.n(5, 2), f.n(5, 2)), wall(0.007), Skin(Cell::BusGlass, [1.0; 3]));
            if f.fine() {
                f.line(&[p2((a + b) / 2.0, 1.12), p2((a + b) / 2.0, 1.56)], 0.018, false, wall(0.010), ALLOY);
            }
        }
        f.panel([p2(-0.47, 1.030), p2(1.46, 1.030), p2(1.46, 0.955), p2(-0.47, 0.955)], 0.0, (f.n(10, 4), 1), wall(0.004), stripe);
        round_lamp(f, BOX.face(1.0, 0.585 * side, 0.72, 0.006), 0.052, 1.0, Cell::Tail);
        round_lamp(f, BOX.face(1.0, 0.585 * side, 0.86, 0.006), 0.045, 1.0, Cell::Blink);
    }
    // The way in at the back: dark inside, benches either side, a step and a grab rail.
    let back = |p: Vec2, out: f32| BOX.face(1.0, p.x, p.y, out);
    f.panel([p2(0.44, 1.64), p2(-0.44, 1.64), p2(-0.44, 0.50), p2(0.44, 0.50)], 0.06, (3, 4), |p| back(p, 0.003), GAP);
    f.panel([p2(0.40, 1.60), p2(-0.40, 1.60), p2(-0.40, 1.08), p2(0.40, 1.08)], 0.06, (3, 3), |p| back(p, 0.006), Skin(Cell::RearWindow, [0.8; 3]));
    for side in SIDES {
        f.block(v(0.30 * side, 0.80, 1.603), v(0.12, 0.045, 0.010), 0.008, Skin(Cell::Vinyl, [0.34, 0.09, 0.08]));
        f.pipe(&[v(0.47 * side, 0.62, 1.64), v(0.47 * side, 1.10, 1.665), v(0.47 * side, 1.55, 1.64)], |_| 0.012, 6, CHROME);
    }
    f.block(v(0.0, 0.40, 1.68), v(0.40, 0.012, 0.09), 0.008, ALLOY);
    plate(f, v(0.0, 0.50, 1.625), 1.0, Cell::CabPlate);
    // One roof over both, its edge turned down.
    f.sweep(&|t| v(0.0, 1.775, lerp(-1.36, 1.63, t)), f.n(14, 5), &|t, a| { let k = 1.0 - 0.28 * (1.0 - ease(0.0, 0.22, t)); p2(0.725 * k * a.cos().signum() * a.cos().abs().powf(0.4), 0.050 * a.sin().signum() * a.sin().abs().powf(0.7) + 0.035 * (a.sin().max(0.0))) }, f.n(20, 10), &|_, _| PAINT, true);
}
