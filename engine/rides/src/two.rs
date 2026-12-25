//! Two-wheelers, front toward -z, the ground at y 0: a modern 110-125 cc scooter (the player's, and the street's),
//! a naked commuter and a classic big single. No maker's design: proportions from life, shapes our own.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::math::{Quat, Vec2, Vec3};

use super::forge::*;
use super::paint::Cell;

pub type Build = fn(&mut Forge);

/// What a two-wheeler is made of. The body is sprung; the front (bars, fork, front mudguard) turns with the bars
/// about the head; each wheel is built round its own axle at the origin.
pub struct Bike {
    pub body: fn(&mut Forge),
    pub front: fn(&mut Forge),
    /// The stand it rests on when parked.
    pub stand: fn(&mut Forge),
    /// Front and rear: how each is built, its axle's z and its radius (the axle's height).
    pub wheels: [(Build, f32, f32); 2],
    /// A point on the steering axis, and how far the axis rakes back from upright (radians).
    pub head: Vec3,
    pub rake: f32,
    /// How far it leans on its stand, radians to the left.
    pub rest: f32,
}

pub const SCOOTER: Bike = Bike {
    body: scooter_body,
    front: scooter_front,
    stand: centre_stand,
    wheels: [(scooter_front_wheel, -0.72, 0.245), (scooter_rear_wheel, 0.56, 0.245)],
    head: Vec3::new(0.0, 1.12, -0.48),
    rake: 0.27,
    rest: 0.0,
};

pub const COMMUTER: Bike = Bike {
    body: commuter_body,
    front: commuter_front,
    stand: side_stand,
    wheels: [(commuter_front_wheel, -0.68, 0.296), (commuter_rear_wheel, 0.64, 0.302)],
    head: Vec3::new(0.0, 0.95, -0.46),
    rake: 0.32,
    rest: 0.17,
};

pub const CLASSIC: Bike = Bike {
    body: classic_body,
    front: classic_front,
    stand: side_stand,
    wheels: [(|f| classic_wheel(f, 0.331, 0.047), -0.712, 0.331), (|f| classic_wheel(f, 0.325, 0.057), 0.678, 0.325)],
    head: Vec3::new(0.0, 0.95, -0.46),
    rake: 0.36,
    rest: 0.17,
};

/// A two-wheeler's parts, shaded: the wheels round their own axles, the rest in place.
pub struct Parts {
    pub body: Forge,
    pub front: Forge,
    pub stand: Forge,
    pub wheels: [Forge; 2],
}

impl Bike {
    /// Where the front sits with the bars turned `angle` to the left: its turn, and the shift that keeps the axis.
    pub fn steer(&self, angle: f32) -> (Vec3, Quat) {
        let turn = Quat::from_axis_angle(Vec3::new(0.0, self.rake.cos(), self.rake.sin()), angle);
        (self.head - turn * self.head, turn)
    }

    /// Everything it is made of, at `detail`.
    pub fn parts(&self, detail: f32) -> Parts {
        let wheels = self.wheels.map(|(build, ..)| Forge::wheel(detail, build));
        let mut placed = Forge::new(detail);
        for (w, (_, z, r)) in wheels.iter().zip(&self.wheels) {
            placed.add(w, v(0.0, *r, *z), Quat::IDENTITY);
        }
        let mut fixed = [self.body, self.front, self.stand].map(|build| Forge::of(detail, build));
        Forge::settle(&mut fixed, &[placed], 1.0);
        let [body, front, stand] = fixed;
        Parts { body, front, stand, wheels }
    }

    /// The whole machine in one mesh: rolling, or `parked` on its stand with the bars turned.
    pub fn whole(&self, p: &Parts, parked: bool) -> Forge {
        let mut f = Forge::new(1.0);
        let rest = Quat::from_rotation_z(if parked { self.rest } else { 0.0 });
        let (at, turn) = self.steer(if parked { 0.5 } else { 0.0 });
        f.add(&p.body, Vec3::ZERO, rest);
        f.add(&p.front, rest * at, rest * turn);
        let [(_, z0, r0), (_, z1, r1)] = self.wheels;
        f.add(&p.wheels[0], rest * (at + turn * v(0.0, r0, z0)), rest * turn);
        f.add(&p.wheels[1], rest * v(0.0, r1, z1), rest);
        if parked {
            f.add(&p.stand, Vec3::ZERO, rest);
        }
        f
    }
}

pub const SIDES: [f32; 2] = [-1.0, 1.0];

/// Smoothly 0 to 1 as `x` goes from `a` to `b`.
pub fn ease(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A ridge of height 1 at 0, gone by ±`w`.
pub fn ridge(x: f32, w: f32) -> f32 {
    (1.0 - x.abs() / w).max(0.0)
}

// ---- Scooter ----

/// The apron's shape by height: the middle's z, the half-width, and the edges' z.
fn apron(y: f32) -> (f32, f32, f32) {
    (
        key(y, &[(0.28, -0.35), (0.36, -0.43), (0.46, -0.485), (0.54, -0.555), (0.63, -0.625), (0.74, -0.635), (0.88, -0.60), (1.0, -0.56), (1.06, -0.535)]),
        key(y, &[(0.28, 0.15), (0.36, 0.185), (0.46, 0.212), (0.60, 0.236), (0.74, 0.238), (0.88, 0.208), (1.0, 0.16), (1.06, 0.135)]),
        key(y, &[(0.28, -0.29), (0.46, -0.345), (0.62, -0.40), (0.74, -0.425), (0.88, -0.435), (1.06, -0.44)]),
    )
}

/// The apron's outer surface: `s` -1..1 across at height `y`.
fn apron_at(s: f32, y: f32) -> Vec3 {
    let (mid, w, edge) = apron(y);
    let a = s.abs();
    let bow = a.powf(2.3);
    let crest = 0.014 * ridge(a - key(y, &[(0.4, 0.70), (0.7, 0.55), (1.0, 0.62)]), 0.22) * ease(0.36, 0.55, y);
    v(w * s, y, mid + (edge - mid) * bow - crest)
}

/// Half the black centre panel's width across the apron (as `s`), by height.
fn bib(y: f32) -> f32 {
    key(y, &[(0.28, 0.30), (0.55, 0.26), (0.64, 0.22), (0.80, 0.33), (1.06, 0.52)])
}

/// The rear body's side: `t` 0..1 from its lower edge to the seat, at `z`.
fn flank(z: f32, t: f32, side: f32) -> Vec3 {
    let lo = key(z, &[(-0.02, 0.37), (0.10, 0.378), (0.22, 0.415), (0.40, 0.50), (0.60, 0.585), (0.80, 0.655), (0.88, 0.69)]);
    let hi = key(z, &[(-0.02, 0.752), (0.05, 0.765), (0.15, 0.78), (0.30, 0.79), (0.50, 0.805), (0.70, 0.83), (0.88, 0.815)]);
    let w = key(z, &[(-0.02, 0.095), (0.03, 0.135), (0.12, 0.158), (0.30, 0.178), (0.48, 0.186), (0.66, 0.168), (0.78, 0.135), (0.88, 0.088)]);
    // Widest above the middle, tucked in below and rolled over at the top; a crease climbs toward the tail.
    let roll = 1.0 - 0.34 * (1.0 - t).powf(1.9) - 0.16 * t.powi(5);
    let line = key(z, &[(0.0, 0.34), (0.45, 0.54), (0.88, 0.74)]);
    let crest = (0.013 * ridge(t - line, 0.16) - 0.013 * ridge(t - line + 0.24, 0.16)) * ease(0.08, 0.35, z);
    v((w * roll + crest) * side, lo + (hi - lo) * t, z)
}

const RED_THREAD: Skin = Skin(Cell::Enamel, [0.42, 0.06, 0.06]);
pub const GAP: Skin = Skin(Cell::Matt, [0.012, 0.012, 0.012]);

fn scooter_body(f: &mut Forge) {
    // The front apron: paint either side of a black centre panel, and the plastic leg shield behind it.
    let (rows, cols) = (f.n(22, 8), f.n(8, 3));
    let height = |u: f32| lerp(0.285, 1.05, u);
    for side in SIDES {
        f.sheet(rows, cols, |u, t| { let y = height(u); apron_at(side * lerp(bib(y), 1.0, t), y) }, |_, _| PAINT);
    }
    f.sheet(rows, f.n(8, 4), |u, t| { let y = height(u); apron_at(lerp(-bib(y), bib(y), t), y) + v(0.0, 0.0, 0.004) }, |u, _| if height(u) > 0.57 { SATIN } else { PLASTIC });
    let shield = |u: f32, t: f32| {
        let (y, s) = (height(u), lerp(-1.0, 1.0, t));
        let (_, w, edge) = apron(y);
        // Hollow for the knees either side of the steering column's hump.
        let hump = (-(s / 0.32).powi(2)).exp();
        v(w * 0.985 * s, y, edge + 0.012 + 0.075 * hump * ease(0.3, 0.6, y) - 0.035 * ridge(s.abs() - 0.62, 0.3))
    };
    f.sheet(rows, f.n(16, 8), shield, |_, _| PLASTIC);
    for side in SIDES {
        f.sheet(rows, 2, |u, t| apron_at(side, height(u)).lerp(shield(u, 0.5 + 0.5 * side), t) + v(0.004 * side * (PI * t).sin(), 0.0, 0.0), |_, _| PLASTIC);
    }
    // The top closes under the handlebar.
    f.sheet(2, f.n(12, 6), |u, t| { let s = lerp(-1.0, 1.0, t); apron_at(s, 1.05).lerp(shield(1.0, t), u) + v(0.0, 0.02 * (PI * u).sin(), 0.0) }, |_, _| SATIN);
    if f.fine() {
        let onto = |p: Vec2| apron_at(p.x, p.y) + v(0.0, 0.0, -0.002);
        for side in SIDES {
            let edge: Vec<Vec2> = (0..=12).map(|k| lerp(0.285, 1.05, k as f32 / 12.0)).map(|y| p2(side * bib(y), y)).collect();
            f.line(&edge, 0.022, true, onto, GAP);
            // Indicators swept up the apron's shoulders, in dark surrounds.
            let q = |g: f32| [p2(side * (0.40 - g), 0.655 - g * 0.5), p2(side * (0.86 + g), 0.775 + g * 0.3), p2(side * (0.80 + g), 0.825 + g * 0.6), p2(side * (0.38 - g), 0.715 + g * 0.3)];
            f.panel(q(0.035), 0.35, (8, 4), |p| onto(p) + v(0.0, 0.0, -0.001), SATIN);
            f.lens(q(0.0), 0.35, (8, 4), |p| onto(p) + v(0.0, 0.0, -0.003), v(0.2 * side, 0.0, -1.0), 0.006, Skin(Cell::Blink, [1.0; 3]));
        }
        // Air slots low in the centre panel, the ignition, a luggage hook and the glovebox lid behind.
        f.panel([p2(-0.15, 0.63), p2(0.15, 0.63), p2(0.22, 0.74), p2(-0.22, 0.74)], 0.2, (6, 4), |p| apron_at(p.x, p.y) + v(0.0, 0.0, 0.001), Skin(Cell::Slots, [1.0; 3]));
        f.set(v(0.105, 0.93, -0.405), Quat::from_rotation_y(FRAC_PI_2), |f| f.turned(&[(0.0, -0.008), (0.012, -0.008), (0.014, 0.004), (0.02, 0.008)], 12, |_| CHROME));
        f.pipe(&[v(0.0, 0.80, -0.345), v(0.0, 0.79, -0.315), v(0.0, 0.765, -0.31), v(0.0, 0.76, -0.325)], |_| 0.006, 6, CHROME);
    }

    // Floorboard: ribbed mat on top, painted sills at the sides.
    let deck = |u: f32, a: f32| {
        let z = lerp(-0.335, 0.14, u);
        let (w, h) = (key(z, &[(-0.40, 0.165), (-0.2, 0.178), (0.0, 0.178), (0.14, 0.160)]), 0.052);
        let (c, s) = (a.cos(), a.sin());
        let sq = |x: f32| x.signum() * x.abs().powf(0.45);
        let w = w * if u <= 0.0 { 0.6 } else { 1.0 };
        v(w * sq(c), key(z, &[(-0.40, 0.335), (-0.30, 0.322), (0.14, 0.325)]) + h * sq(s), z)
    };
    f.sheet(f.n(10, 3), f.n(24, 10), |u, t| deck(u, t * TAU), |_, t| if (t * TAU).sin().abs() < 0.75 { PAINT } else { PLASTIC });
    f.mapped(f.n(8, 2), 1, |u, t| v(lerp(-0.150, 0.150, t), 0.3775 + 0.03 * ease(0.2, 0.0, u), lerp(-0.385, 0.03, u)), |_, _| Skin(Cell::Mat, [1.0; 3]), &|u, t| p2(t, u));
    f.block(v(0.0, 0.262, -0.10), v(0.10, 0.022, 0.26), 0.01, IRON);

    // Rear body: black round the front and along the bottom, paint sweeping up to the tail.
    let rake = |u: f32, t: f32| { let z = lerp(-0.02, 0.88, u); z + 0.07 * (t - 0.5) * ease(0.02, 0.2, z) * ridge(z - 0.2, 0.6) };
    // The black lower panel's top edge, running out halfway along.
    let hem = |u: f32| 0.30 * ease(0.66, 0.16, u);
    for side in SIDES {
        let k = 0.25;
        let rise = |u: f32, t: f32| if t < k { t / k * hem(u) } else { lerp(hem(u), 1.0, (t - k) / (1.0 - k)) };
        f.sheet(f.n(26, 9), f.n(12, 4), |u, t| { let t = rise(u, t); flank(rake(u, t), t, side) }, |u, t| if u < 0.155 || t < k && u < 0.66 { PLASTIC } else { PAINT });
        if f.fine() {
            let onto = |p: Vec2| flank(rake(p.x, p.y), p.y, side) + v(0.003 * side, 0.0, 0.0);
            f.line(&[p2(0.154, hem(0.154)), p2(0.154, 0.6), p2(0.154, 1.0)], 0.008, true, onto, GAP);
            let seam: Vec<Vec2> = (0..=8).map(|k| lerp(0.154, 0.66, k as f32 / 8.0)).map(|u| p2(u, hem(u))).collect();
            f.line(&seam, 0.02, true, onto, GAP);
            // A stripe over the crease, vents and a reflector by the tail lamp.
            f.panel([p2(0.30, 0.56), p2(0.84, 0.79), p2(0.80, 0.86), p2(0.40, 0.70)], 0.0, (16, 2), onto, Skin(Cell::Stripe, [1.0; 3]));
            f.panel([p2(0.80, 0.16), p2(0.95, 0.22), p2(0.96, 0.60), p2(0.84, 0.52)], 0.25, (5, 5), onto, Skin(Cell::Slots, [1.0; 3]));
            f.panel([p2(0.70, 0.10), p2(0.76, 0.13), p2(0.77, 0.26), p2(0.71, 0.23)], 0.2, (3, 3), onto, Skin(Cell::Enamel, [0.5, 0.02, 0.02]));
        }
    }
    // The nose under the seat, the belly and the tail's end.
    f.sheet(f.n(8, 4), f.n(8, 4), |u, t| { let (a, b) = (flank(-0.02, u, -1.0), flank(-0.02, u, 1.0)); a.lerp(b, t) + v(0.0, 0.0, -0.05 * (PI * t).sin().powf(0.6)) }, |_, _| PLASTIC);
    f.sheet(f.n(12, 5), 2, |u, t| flank(lerp(-0.02, 0.88, u), 0.0, -1.0).lerp(flank(lerp(-0.02, 0.88, u), 0.0, 1.0), t), |_, _| PLASTIC);
    let tail = |p: Vec2| v(p.x, p.y, 0.895 - 2.4 * p.x * p.x - 0.5 * (p.y - 0.75).powi(2));
    f.panel([p2(-0.088, 0.69), p2(0.088, 0.69), p2(0.094, 0.815), p2(-0.094, 0.815)], 0.25, (6, 10), tail, SATIN);
    f.lens([p2(-0.060, 0.725), p2(0.060, 0.725), p2(0.086, 0.795), p2(-0.086, 0.795)], 0.3, (5, f.n(12, 6)), |p| tail(p) + v(0.0, 0.0, 0.002), Vec3::Z, 0.012, Skin(Cell::Tail, [1.0; 3]));
    f.sheet(f.n(10, 4), 2, |u, t| { let z = lerp(0.50, 0.885, u); let (a, b) = (flank(z, 1.0, -1.0), flank(z, 1.0, 1.0)); a.lerp(b, t) }, |_, _| PAINT);
    for side in SIDES {
        // Rear indicators on the mudguard's shoulders.
        f.set(v(0.135 * side, 0.665, 0.845), Quat::from_rotation_y(0.35 * side), |f| {
            f.ball(Vec3::ZERO, v(0.052, 0.020, 0.026), SATIN);
            f.lens([p2(-0.042, -0.013), p2(0.042, -0.013), p2(0.042, 0.014), p2(-0.042, 0.014)], 0.5, (6, 4), |p| p.extend(0.016), Vec3::Z, 0.012, Skin(Cell::Blink, [1.0; 3]));
        });
    }

    // The seat: the rider's hollow, a step up to the pillion's, stitched along its shoulders.
    let seat = |z: f32, a: f32| {
        // a: 0 the right skirt's hem, 1 the left's; the top between the shoulders.
        let top = key(z, &[(-0.035, 0.775), (0.0, 0.812), (0.08, 0.842), (0.20, 0.853), (0.31, 0.862), (0.39, 0.895), (0.47, 0.918), (0.60, 0.922), (0.70, 0.910), (0.76, 0.865)]);
        let hem = key(z, &[(-0.035, 0.735), (0.05, 0.762), (0.30, 0.785), (0.50, 0.80), (0.76, 0.83)]);
        let w = key(z, &[(-0.035, 0.05), (0.0, 0.085), (0.08, 0.122), (0.22, 0.156), (0.40, 0.165), (0.55, 0.152), (0.68, 0.124), (0.76, 0.07)]);
        let s = 2.0 * a - 1.0;
        let (x, y) = if s.abs() > 0.62 { let k = (s.abs() - 0.62) / 0.38; (1.0 + 0.03 * k, lerp(0.80, 0.0, k)) } else { let k = s.abs() / 0.62; (k.powf(0.9), 1.0 - 0.20 * k.powf(3.2) - 0.03 * (1.0 - k)) };
        v(w * x * s.signum(), hem + (top - hem) * y, z)
    };
    let along = |u: f32| lerp(-0.035, 0.76, u);
    f.mapped(f.n(28, 10), f.n(20, 10), |u, a| seat(along(u), a), |_, a| if (a - 0.5).abs() < 0.30 { Skin(Cell::Quilt, [0.085, 0.08, 0.078]) } else { VINYL }, &|u, a| p2((u * 7.0).fract(), (a * 5.0).fract()));
    f.sheet(1, f.n(12, 6), |u, a| seat(0.76, a).lerp(v(0.0, 0.83, 0.745), u), |_, _| VINYL);
    f.sheet(1, f.n(12, 6), |u, a| seat(-0.035, a).lerp(v(0.0, 0.75, -0.02), u), |_, _| VINYL);
    if f.fine() {
        for a in [0.185, 0.815] {
            let onto = |p: Vec2| seat(p.x, p.y) + v(0.0012 * (a - 0.5f32).signum(), 0.0015, 0.0);
            f.line(&[p2(0.0, a), p2(0.25, a), p2(0.5, a), p2(0.74, a)], 0.010, true, onto, RED_THREAD);
        }
        f.line(&[p2(0.385, 0.2), p2(0.395, 0.5), p2(0.385, 0.8)], 0.005, true, |p| seat(p.x, p.y) + v(0.0, 0.001, -0.001), RED_THREAD);
    }
    // Grab rail round the pillion, pegs and their rubbers.
    for side in SIDES {
        if f.fine() {
            f.pipe(&[v(0.12 * side, 0.385, 0.26), v(0.185 * side, 0.392, 0.262), v(0.262 * side, 0.394, 0.268)], |t| 0.012 + 0.006 * ease(0.5, 0.6, t), 8, ALLOY);
        }
    }
    let rail: Vec<Vec3> = [(-0.150, 0.790, 0.42), (-0.178, 0.842, 0.52), (-0.170, 0.878, 0.67), (-0.128, 0.895, 0.81), (-0.060, 0.892, 0.885), (0.060, 0.892, 0.885), (0.128, 0.895, 0.81), (0.170, 0.878, 0.67), (0.178, 0.842, 0.52), (0.150, 0.790, 0.42)].map(Vec3::from).to_vec();
    f.pipe(&rail, |_| 0.0125, 8, SATIN);

    // Rear mudguard with the plate on it, a lamp over the plate.
    let guard = |u: f32, t: f32| {
        let c = curve(&[v(0.0, 0.70, 0.83), v(0.0, 0.60, 0.885), v(0.0, 0.47, 0.925), v(0.0, 0.36, 0.935), v(0.0, 0.30, 0.915)], u);
        let w = key(u, &[(0.0, 0.085), (0.35, 0.078), (0.7, 0.064), (1.0, 0.030)]);
        let s = 2.0 * t - 1.0;
        c + v(w * s, 0.0, -0.045 * s.abs().powf(2.2) + 0.006 * ridge(s, 0.3))
    };
    f.sheet(f.n(12, 4), f.n(10, 4), guard, |_, _| PLASTIC);
    f.set(v(0.0, 0.585, 0.918), Quat::from_rotation_x(-0.28), |f| {
        f.block(Vec3::ZERO, v(0.104, 0.078, 0.003), 0.002, SATIN);
        f.panel([p2(-0.100, 0.074), p2(0.100, 0.074), p2(0.100, -0.074), p2(-0.100, -0.074)], 0.04, (2, 2), |p| p.extend(0.0045), Skin(Cell::BikePlate, [1.0; 3]));
        f.block(v(0.0, 0.092, 0.006), v(0.032, 0.012, 0.018), 0.006, SATIN);
    });
    // The inner hugger over the tyre.
    f.sheet(f.n(10, 4), 4, |u, t| { let a = lerp(-0.3, 2.3, u); let s = 2.0 * t - 1.0; v(0.062 * s, 0.245 + (0.275 - 0.02 * s * s) * a.sin(), 0.56 - (0.275 - 0.02 * s * s) * a.cos()) }, |_, _| PLASTIC);

    // Engine and belt case, one casting swinging with the rear wheel on the left, its ribbed cover bolted on.
    let case = |a: f32| p2(0.046 * (a.cos().signum() * a.cos().abs().powf(0.6)), a.sin().signum() * a.sin().abs().powf(0.8));
    f.sweep(&|t| v(-0.112, lerp(0.305, 0.262, t), lerp(0.055, 0.645, t)), f.n(14, 6), &|t, a| { let c = case(a); p2(c.x * (1.0 - 0.45 * (2.0 * t - 1.0).powi(6)), c.y * key(t, &[(0.0, 0.052), (0.1, 0.088), (0.25, 0.097), (0.55, 0.070), (0.8, 0.078), (0.93, 0.066), (1.0, 0.040)])) }, f.n(18, 8), &|_, _| CAST, true);
    f.block(v(0.0, 0.275, 0.17), v(0.075, 0.066, 0.115), 0.02, IRON);
    f.block_r(v(0.0, 0.335, 0.09), v(0.055, 0.05, 0.075), 0.015, Quat::from_rotation_x(0.25), IRON);
    f.set(v(0.085, 0.295, 0.185), Quat::IDENTITY, |f| f.turned(&[(0.0, 0.055), (0.05, 0.055), (0.083, 0.042), (0.092, 0.0), (0.088, -0.03)], 20, |_| PLASTIC));
    f.block_r(v(-0.105, 0.405, 0.43), v(0.052, 0.056, 0.15), 0.028, Quat::from_rotation_x(0.10), PLASTIC); // the air filter
    if f.fine() {
        f.sweep(&|t| v(-0.158, lerp(0.306, 0.268, t), lerp(0.10, 0.60, t)), 10, &|t, a| p2(0.006 * a.cos(), a.sin() * key(t, &[(0.0, 0.03), (0.1, 0.060), (0.25, 0.066), (0.55, 0.044), (0.82, 0.050), (1.0, 0.024)])), 14, &|_, _| SATIN, true);
        for (y, z) in [(0.375, 0.10), (0.395, 0.21), (0.345, 0.36), (0.335, 0.52), (0.225, 0.58), (0.235, 0.36), (0.225, 0.15)] {
            f.set(v(-0.155, y, z), Quat::IDENTITY, |f| f.turned(&[(0.0, -0.006), (0.007, -0.006), (0.0075, 0.0)], 6, |_| CHROME));
        }
        // Kick-start, folded back along the case.
        f.pipe(&[v(-0.150, 0.262, 0.43), v(-0.182, 0.262, 0.425), v(-0.188, 0.285, 0.34), v(-0.190, 0.3185, 0.235)], |_| 0.0085, 8, ALLOY);
        f.pipe(&[v(-0.188, 0.316, 0.24), v(-0.250, 0.320, 0.235)], |_| 0.011, 8, RUBBER);
        // The shock absorber and its spring.
        let (a, b) = (v(-0.085, 0.300, 0.585), v(-0.080, 0.600, 0.500));
        f.pipe(&[a, b], |_| 0.016, 8, IRON);
        let coil: Vec<Vec3> = (0..=56).map(|k| { let (t, w) = (k as f32 / 56.0, k as f32 * TAU / 8.0); a.lerp(b, 0.22 + 0.62 * t) + v(w.cos(), 0.0, w.sin()) * 0.027 }).collect();
        f.pipe(&coil, |_| 0.0048, 5, CHROME);
    } else {
        f.pipe(&[v(-0.085, 0.30, 0.585), v(-0.08, 0.60, 0.50)], |_| 0.026, 5, IRON);
    }

    // The exhaust on the right: down pipe, black silencer, its heat shield and tip.
    f.pipe(&[v(0.045, 0.235, 0.10), v(0.085, 0.195, 0.17), v(0.128, 0.205, 0.26), v(0.142, 0.250, 0.36)], |_| 0.0145, 8, IRON);
    let muffler = |t: f32| v(lerp(0.148, 0.170, t), lerp(0.262, 0.345, t), lerp(0.34, 0.815, t));
    let swell = |t: f32| key(t, &[(0.0, 0.026), (0.12, 0.044), (0.3, 0.056), (0.8, 0.058), (0.95, 0.050), (1.0, 0.036)]);
    f.sweep(&muffler, f.n(14, 6), &|t, a| p2(a.cos() * 0.82, a.sin() * 1.08) * swell(t), 18, &|_, _| Skin(Cell::Satin, [0.06, 0.06, 0.062]), true);
    let shield_arc = |t: f32, k: f32| { let (t, a) = (lerp(0.25, 0.86, t), lerp(2.2, 4.05, k)); let s = swell(t) + 0.010; muffler(t) - v(a.cos() * 0.84 * s, -a.sin() * 1.08 * s, 0.0) };
    f.sheet(f.n(8, 3), f.n(8, 4), shield_arc, |t, _| if f_slot(t) { IRON } else { CHROME });
    f.set(muffler(1.0), Quat::from_rotation_y(FRAC_PI_2), |f| f.turned(&[(0.013, 0.03), (0.016, 0.0), (0.016, -0.024), (0.012, -0.024), (0.010, 0.0)], 12, |k| if k > 2 { GAP } else { CHROME }));
    f.pipe(&[v(0.10, 0.36, 0.42), v(0.155, 0.335, 0.50)], |_| 0.012, 6, IRON);
}

/// The slots pressed through the heat shield.
fn f_slot(t: f32) -> bool {
    (0.25..0.38).contains(&t) || (0.62..0.75).contains(&t)
}

/// The handlebar cowl's surface: `x` across, `a` round it (0 forward, a quarter turn up).
fn cowl(x: f32, a: f32) -> Vec3 {
    let w = x.abs();
    let (deep, high) = (key(w, &[(0.0, 0.112), (0.08, 0.104), (0.15, 0.078), (0.20, 0.050), (0.225, 0.030)]), key(w, &[(0.0, 0.092), (0.08, 0.084), (0.15, 0.060), (0.20, 0.042), (0.225, 0.028)]));
    let (c, s) = (a.cos(), a.sin());
    let sq = |v: f32, e: f32| v.signum() * v.abs().powf(e);
    // Fuller in front below, sloping back to the top.
    let z = key(w, &[(0.0, -0.545), (0.10, -0.535), (0.225, -0.500)]) - deep * sq(c, 0.75) + 0.035 * s.max(0.0) * (1.0 - w / 0.3);
    v(x, key(w, &[(0.0, 1.120), (0.10, 1.130), (0.225, 1.172)]) + high * sq(s, 0.8), z)
}

fn scooter_front(f: &mut Forge) {
    let ring = |t: f32| t * TAU;
    let across = |u: f32| { let s = 2.0 * u - 1.0; 0.225 * s.signum() * s.abs().powf(0.85) };
    f.sheet(f.n(22, 10), f.n(24, 10), |u, t| cowl(across(u), ring(t)), |_, t| { let a = ring(t); if a > 1.75 && a < 4.9 { PLASTIC } else { PAINT } });
    f.lens([p2(-0.098, -0.62), p2(0.098, -0.62), p2(0.112, 0.50), p2(-0.112, 0.50)], 0.35, (f.n(10, 4), f.n(14, 6)), |p| cowl(p.x, p.y) + v(0.0, 0.0, -0.003), -Vec3::Z, 0.008, Skin(Cell::Head, [1.0; 3]));
    if f.fine() {
        f.panel([p2(-0.108, -0.72), p2(0.108, -0.72), p2(0.124, 0.60), p2(-0.124, 0.60)], 0.35, (10, 14), |p| cowl(p.x, p.y) + v(0.0, 0.0, -0.0015), SATIN);
        // A smoked visor over the lamp, the instruments behind it facing the rider.
        f.panel([p2(-0.095, 0.85), p2(0.095, 0.85), p2(0.060, 1.62), p2(-0.060, 1.62)], 0.3, (8, 8), |p| { let c = cowl(p.x, p.y); c + v(0.0, 0.016 * ease(0.85, 1.5, p.y), -0.004) }, GLASS);
        f.panel([p2(0.078, 2.72), p2(-0.078, 2.72), p2(-0.070, 1.95), p2(0.070, 1.95)], 0.3, (8, 8), |p| cowl(p.x, p.y) + v(0.0, 0.004, 0.003), Skin(Cell::Dial, [1.0; 3]));
    }
    f.pipe(&[v(0.0, 1.07, -0.50), v(0.0, 0.98, -0.47)], |_| 0.045, 10, PLASTIC);
    for side in SIDES {
        let s = |x: f32, y: f32, z: f32| v(x * side, y, z);
        f.pipe(&[s(0.19, 1.172, -0.502), s(0.352, 1.180, -0.482)], |_| 0.0115, 8, SATIN);
        f.pipe(&[s(0.238, 1.1745, -0.496), s(0.345, 1.180, -0.483)], |_| 0.0175, 12, RUBBER);
        f.pipe(&[s(0.345, 1.180, -0.483), s(0.362, 1.181, -0.481)], |_| 0.0155, 10, ALLOY);
        if f.fine() {
            f.pipe(&[s(0.205, 1.166, -0.525), s(0.250, 1.164, -0.548), s(0.310, 1.164, -0.552), s(0.368, 1.168, -0.532)], |t| 0.0062 + 0.003 * ease(0.93, 1.0, t), 6, ALLOY);
            f.block(s(0.222, 1.176, -0.500), v(0.018, 0.021, 0.022), 0.006, SATIN);
            f.block(s(0.222, 1.186, -0.476), v(0.008, 0.005, 0.005), 0.002, Skin(Cell::Enamel, if side > 0.0 { [0.6, 0.04, 0.03] } else { [0.75, 0.55, 0.05] }));
        }
        mirror(f, side, [s(0.185, 1.188, -0.515), s(0.205, 1.260, -0.508), s(0.245, 1.330, -0.505), s(0.268, 1.362, -0.505)], s(0.300, 1.395, -0.503), v(0.070, 0.040, 0.018));
        // Fork legs down to the axle.
        f.pipe(&[s(0.072, 0.235, -0.715), s(0.072, 0.43, -0.668)], |_| 0.021, 10, Skin(Cell::Cast, [0.30, 0.30, 0.31]));
        f.pipe(&[s(0.072, 0.42, -0.672), s(0.072, 0.50, -0.65)], |_| 0.0155, 8, CHROME);
        f.pipe(&[s(0.072, 0.49, -0.652), s(0.072, 0.66, -0.605)], |_| 0.019, 8, SATIN);
    }
    f.pipe(&[v(-0.072, 0.655, -0.607), v(0.072, 0.655, -0.607)], |_| 0.024, 8, IRON);
    f.pipe(&[v(0.0, 0.65, -0.607), v(0.0, 1.0, -0.515)], |_| 0.020, 8, IRON);
    f.pipe(&[v(-0.085, 0.245, -0.72), v(0.085, 0.245, -0.72)], |_| 0.009, 6, CHROME);
    if f.fine() {
        // The brake caliper and its hose.
        f.block(v(-0.056, 0.325, -0.665), v(0.016, 0.040, 0.024), 0.008, Skin(Cell::Cast, [0.5, 0.4, 0.2]));
        f.pipe(&[v(-0.056, 0.36, -0.655), v(-0.095, 0.46, -0.64), v(-0.085, 0.62, -0.60), v(-0.02, 0.72, -0.57)], |_| 0.0045, 5, RUBBER);
    }
    // The mudguard: pointed in front, wrapping the tyre's shoulders, painted over a black crown.
    let guard = |u: f32, t: f32| {
        let a = lerp(0.42, 2.35, u);
        let w = key(u, &[(0.0, 0.020), (0.12, 0.052), (0.35, 0.070), (0.8, 0.072), (1.0, 0.056)]);
        let s = 2.0 * t - 1.0;
        let r = 0.283 + 0.010 * ridge(s, 0.55) - 0.052 * s.abs().powf(3.0) * ease(0.0, 0.2, u);
        v(w * s, 0.245 + r * a.sin(), -0.72 - r * a.cos())
    };
    f.sheet(f.n(20, 8), f.n(14, 6), guard, |u, t| if (t - 0.5).abs() < 0.14 || u > 0.83 { SATIN } else { PAINT });
}

/// A mirror: its stalk's path, the head's middle and half-size, the glass facing the rider.
pub fn mirror(f: &mut Forge, side: f32, stalk: [Vec3; 4], head: Vec3, half: Vec3) {
    f.pipe(&stalk, |_| 0.0055, 6, SATIN);
    f.set(head, Quat::from_rotation_y(-0.12 * side) * Quat::from_rotation_z(0.18 * side), |f| {
        let rim = |t: f32| { let (c, s) = ((t * TAU).cos(), (t * TAU).sin()); p2(half.x * c.signum() * c.abs().powf(0.7), half.y * s.signum() * s.abs().powf(0.75)) };
        f.sheet(f.n(5, 2), f.n(20, 8), |u, t| { let a = u * FRAC_PI_2; (rim(t) * a.sin().powf(0.8)).extend(-half.z * a.cos()) }, |_, _| SATIN);
        f.sheet(1, f.n(20, 8), |u, t| (rim(t) * (1.0 - 0.10 * u)).extend(0.004 * u), |_, _| SATIN);
        f.sheet(1, f.n(20, 8), |u, t| (rim(t) * 0.90 * (1.0 - u)).extend(0.003), |_, _| CHROME);
    });
}

/// A tyre of radius `r` on a rim of radius `rim`, `half` its half-width, round an axle along x at the origin.
pub fn tyre(f: &mut Forge, r: f32, rim: f32, half: f32, pitches: usize) {
    let h = r - rim;
    let side = [(rim - 0.004, 0.70), (rim + 0.12 * h, 0.84), (rim + 0.40 * h, 1.0), (rim + 0.66 * h, 0.97), (rim + 0.85 * h, 0.76), (rim + 0.965 * h, 0.40), (r, 0.0)];
    let m = side.len() - 1;
    let profile: Vec<(f32, f32)> = side.iter().map(|&(r, w)| (r, -w * half)).chain(side[..m].iter().rev().map(|&(r, w)| (r, w * half))).collect();
    let long: Vec<f32> = profile.windows(2).scan(0.0, |s, w| { *s += (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1); Some(*s) }).collect();
    let total = long[long.len() - 1];
    let at = |u: f32| (u * (profile.len() - 1) as f32).round() as usize;
    let sides = if f.fine() { pitches * 4 } else { f.n(pitches * 3, pitches) };
    f.mapped(
        profile.len() - 1,
        sides,
        |u, t| { let (r, x) = profile[at(u)]; let (s, c) = (t * TAU).sin_cos(); v(x, r * c, r * s) },
        |_, _| Skin(Cell::Tread, [1.0; 3]),
        &|u, t| {
            let k = u * (profile.len() - 1) as f32;
            let l = |i: usize| if i == 0 { 0.0 } else { long[i - 1] / total };
            p2((t * pitches as f32).fract(), lerp(l(k as usize), l((k as usize + 1).min(profile.len() - 1)), k.fract()))
        },
    );
}

/// An alloy rim of radius `rim` and half-width `half` with `n` spokes, each split in two if `twin`.
pub fn alloy(f: &mut Forge, rim: f32, half: f32, n: usize, twin: bool, skin: Skin) {
    let lip = [(rim - 0.016, -half * 0.80), (rim + 0.006, -half), (rim + 0.009, -half * 0.92), (rim - 0.010, -half * 0.5), (rim - 0.010, half * 0.5), (rim + 0.009, half * 0.92), (rim + 0.006, half), (rim - 0.016, half * 0.80), (rim - 0.020, half * 0.4), (rim - 0.020, -half * 0.4), (rim - 0.016, -half * 0.80)];
    f.turned(&lip, 40, |_| skin);
    let hub = 0.036;
    for k in 0..n {
        let a = k as f32 * TAU / n as f32;
        for s in if twin { &[-0.13f32, 0.13][..] } else { &[0.0][..] } {
            let at = |t: f32| { let (r, b) = (lerp(hub * 0.8, rim - 0.014, t), a + s * (0.35 + t) + 0.25 * (t - 0.5) * ease(0.0, 1.0, t)); v(0.0, r * b.cos(), r * b.sin()) };
            // A blade: thin across the wheel's face, deeper along the axle.
            let wide = if twin { 0.008 } else { 0.013 };
            f.sheet(f.n(6, 2), f.n(8, 4), |u, t| {
                let c = at(u);
                let out = (at((u + 0.05).min(1.0)) - at((u - 0.05).max(0.0))).normalize();
                let across = out.cross(Vec3::X);
                let (s, co) = (t * TAU).sin_cos();
                let sq = |x: f32| x.signum() * x.abs().powf(0.5);
                c + across * sq(co) * wide * (1.25 - 0.45 * u) + Vec3::X * sq(s) * half * lerp(0.55, 0.42, u)
            }, |_, _| skin);
        }
    }
    f.turned(&[(0.0, -half * 0.95), (0.016, -half * 0.95), (0.030, -half * 0.75), (hub, -half * 0.3), (hub, half * 0.3), (0.030, half * 0.75), (0.016, half * 0.95), (0.0, half * 0.95)], 16, |_| skin);
}

pub const WHEEL_BLACK: Skin = Skin(Cell::Satin, [0.09, 0.09, 0.095]);

/// A brake disc of radius `r` at `x`, drilled, on its carrier.
pub fn disc(f: &mut Forge, r: f32, x: f32) {
    f.turned(&[(r * 0.62, x - 0.002), (r, x - 0.002), (r, x + 0.002), (r * 0.62, x + 0.002), (r * 0.62, x - 0.002)], 32, |_| ALLOY);
    f.turned(&[(0.02, x), (r * 0.66, x)], 12, |_| IRON);
    if f.fine() {
        for k in 0..18 {
            let a = k as f32 * TAU / 18.0;
            let q = r * if k % 2 == 0 { 0.74 } else { 0.88 };
            f.set(v(x, q * a.cos(), q * a.sin()), Quat::IDENTITY, |f| f.turned(&[(0.0, -0.0026), (0.0048, -0.0026)], 6, |_| GAP));
        }
    }
}

fn scooter_front_wheel(f: &mut Forge) {
    tyre(f, 0.245, 0.155, 0.048, 12);
    alloy(f, 0.152, 0.036, 5, true, WHEEL_BLACK);
    disc(f, 0.100, -0.052);
}

fn scooter_rear_wheel(f: &mut Forge) {
    tyre(f, 0.245, 0.155, 0.052, 12);
    alloy(f, 0.152, 0.038, 5, true, WHEEL_BLACK);
    f.turned(&[(0.0, 0.045), (0.05, 0.045), (0.066, 0.035), (0.066, -0.03)], 20, |_| CAST);
}

/// Two legs under the engine, the rear wheel's weight on them.
fn centre_stand(f: &mut Forge) {
    for side in SIDES {
        f.pipe(&[v(0.05 * side, 0.235, 0.20), v(0.115 * side, 0.012, 0.27)], |_| 0.011, 8, IRON);
        f.pipe(&[v(0.115 * side, 0.010, 0.24), v(0.118 * side, 0.010, 0.31)], |_| 0.010, 6, IRON);
    }
    f.pipe(&[v(-0.10, 0.07, 0.253), v(0.10, 0.07, 0.253)], |_| 0.009, 6, IRON);
}

// ---- Motorbikes ----

pub type Keys<'a> = &'a [(f32, f32)];

/// A closed shell along z from `z0` to `z1`: half-width, bottom and top by z, its section a square rounded by
/// `round` (0 a box, 1 an ellipse); `skin(z, angle)`, the angle from the right side over the top.
#[allow(clippy::too_many_arguments)]
pub fn shell(f: &mut Forge, (z0, z1): (f32, f32), n: (usize, usize), w: Keys, lo: Keys, hi: Keys, round: f32, skin: &dyn Fn(f32, f32) -> Skin) {
    let z = |t: f32| lerp(z0, z1, t);
    let e = lerp(0.25, 1.0, round);
    let pow = |x: f32| x.signum() * x.abs().powf(e);
    f.sweep(
        &|t| v(0.0, (key(z(t), lo) + key(z(t), hi)) / 2.0, z(t)),
        n.0,
        &|t, a| p2(key(z(t), w) * pow(a.cos()), (key(z(t), hi) - key(z(t), lo)) / 2.0 * pow(a.sin())),
        n.1,
        &|t, a| skin(z(t), a),
        true,
    );
}

/// A finned cylinder from `base` along `up`: `n` fins of half-size `wide` × `deep`, `step` apart.
#[allow(clippy::too_many_arguments)]
pub fn fins(f: &mut Forge, base: Vec3, tilt: f32, n: usize, step: f32, wide: f32, deep: f32, skin: Skin) {
    f.set(base, Quat::from_rotation_x(-tilt), |f| {
        let tall = n as f32 * step;
        if f.fine() {
            f.block(v(0.0, tall / 2.0, 0.0), v(wide * 0.74, tall / 2.0, deep * 0.74), 0.012, IRON);
            for k in 0..n {
                let trim = 1.0 - 0.06 * (k % 2) as f32;
                f.block(v(0.0, (k as f32 + 0.5) * step, 0.0), v(wide * trim, 0.0022, deep * trim), 0.002, skin);
            }
        } else {
            f.block(v(0.0, tall / 2.0, 0.0), v(wide, tall / 2.0, deep), 0.01, Skin(Cell::Cast, [0.3, 0.3, 0.31]));
        }
    });
}

/// A shock absorber between `a` (below) and `b` with a spring round it.
pub fn shock(f: &mut Forge, a: Vec3, b: Vec3, r: f32, turns: usize, spring: Skin, can: Skin) {
    if !f.fine() {
        f.pipe(&[a, b], |_| r, 5, can);
        return;
    }
    f.pipe(&[a, b], |t| if t < 0.5 { r * 0.55 } else { r * 0.5 }, 8, IRON);
    f.pipe(&[a.lerp(b, 0.70), b], |_| r * 0.98, 10, can);
    let n = turns * 8;
    let coil: Vec<Vec3> = (0..=n).map(|k| { let (t, w) = (k as f32 / n as f32, k as f32 * TAU / 8.0); a.lerp(b, 0.12 + 0.58 * t) + v(w.cos(), 0.0, w.sin()) * r * 0.92 }).collect();
    f.pipe(&coil, |_| r * 0.17, 5, spring);
}

/// A handlebar through `path` (the right half, from the middle out) with its grips, levers and switches.
pub fn bars(f: &mut Forge, path: &[Vec3], tube: Skin) {
    let whole: Vec<Vec3> = path[1..].iter().rev().map(|p| v(-p.x, p.y, p.z)).chain(path.iter().copied()).collect();
    f.pipe(&whole, |_| 0.011, 8, tube);
    for side in SIDES {
        let m = v(side, 1.0, 1.0);
        let (end, before) = (path[path.len() - 1] * m, path[path.len() - 2] * m);
        let d = (end - before).normalize();
        f.pipe(&[end - d * 0.118, end], |_| 0.0168, 12, RUBBER);
        f.pipe(&[end, end + d * 0.016], |_| 0.014, 8, ALLOY);
        if f.fine() {
            let fore = d.cross(Vec3::Y).normalize() * -side;
            let fore = if fore.z > 0.0 { -fore } else { fore };
            f.pipe(&[end - d * 0.145 + fore * 0.026, end - d * 0.10 + fore * 0.055, end - d * 0.03 + fore * 0.058, end + d * 0.012 + fore * 0.042], |t| 0.0058 + 0.003 * ease(0.93, 1.0, t), 6, ALLOY);
            f.block(end - d * 0.140, v(0.018, 0.018, 0.020), 0.006, SATIN);
            f.pipe(&[end - d * 0.145 + fore * 0.02, v(end.x * 0.5, end.y - 0.05, end.z - 0.14), v(0.04 * side, end.y - 0.17, end.z - 0.17)], |_| 0.0042, 5, RUBBER);
        }
    }
}

/// An indicator on its stalk, from `root` out to `tip`, facing `face` along z.
pub fn blinker(f: &mut Forge, root: Vec3, tip: Vec3, face: f32, shell: Skin) {
    f.pipe(&[root, tip], |_| 0.006, 5, SATIN);
    f.ball(tip, v(0.036, 0.021, 0.030), shell);
    f.lens([p2(tip.x - 0.030, tip.y - 0.016), p2(tip.x + 0.030, tip.y - 0.016), p2(tip.x + 0.030, tip.y + 0.016), p2(tip.x - 0.030, tip.y + 0.016)], 0.7, (f.n(6, 2), f.n(4, 2)), |p| p.extend(tip.z + 0.020 * face), Vec3::Z * face, 0.013, Skin(Cell::Blink, [1.0; 3]));
}

/// A number plate facing back at `at`, leaning by `tilt`.
pub fn number(f: &mut Forge, at: Vec3, tilt: f32) {
    f.set(at, Quat::from_rotation_x(-tilt), |f| {
        f.block(Vec3::ZERO, v(0.104, 0.078, 0.003), 0.002, SATIN);
        f.panel([p2(-0.100, 0.074), p2(0.100, 0.074), p2(0.100, -0.074), p2(-0.100, -0.074)], 0.04, (2, 2), |p| p.extend(0.0045), Skin(Cell::BikePlate, [1.0; 3]));
    });
}

/// A mudguard round an axle at (`y`, `z`): from angle `a0` (0 ahead, a quarter turn up) to `a1`, `w` half-wide,
/// its skirts `drop` deep.
#[allow(clippy::too_many_arguments)]
pub fn mudguard(f: &mut Forge, (y, z): (f32, f32), r: f32, (a0, a1): (f32, f32), w: f32, drop: f32, skin: &dyn Fn(f32, f32) -> Skin) {
    f.sheet(f.n(22, 8), f.n(14, 6), |u, t| {
        let (a, s) = (lerp(a0, a1, u), 2.0 * t - 1.0);
        let ends = 1.0 - 0.35 * ((2.0 * u - 1.0).abs()).powi(8);
        let q = r - drop * s.abs().powf(2.6);
        v(w * ends * s.signum() * s.abs().powf(0.8), y + q * a.sin(), z - q * a.cos())
    }, |u, t| skin(u, 2.0 * t - 1.0));
}

const GOLD: Skin = Skin(Cell::Enamel, [0.78, 0.62, 0.30]);
pub const DARK_CAST: Skin = Skin(Cell::Cast, [0.20, 0.20, 0.21]);

fn commuter_body(f: &mut Forge) {
    // The tank, humped ahead of the rider and drawn in at the knees, with its cap and shrouds.
    let w = [(-0.43, 0.065), (-0.37, 0.112), (-0.24, 0.142), (-0.12, 0.136), (0.0, 0.092), (0.06, 0.062)];
    let hi = [(-0.43, 0.885), (-0.37, 0.955), (-0.25, 0.992), (-0.12, 0.978), (0.0, 0.905), (0.06, 0.845)];
    let lo = [(-0.43, 0.80), (-0.30, 0.745), (-0.10, 0.745), (0.06, 0.765)];
    shell(f, (-0.43, 0.06), (f.n(20, 8), f.n(26, 10)), &w, &lo, &hi, 0.62, &|_, _| PAINT);
    f.set(v(0.0, 0.991, -0.235), Quat::from_rotation_z(FRAC_PI_2), |f| f.turned(&[(0.0, 0.012), (0.034, 0.011), (0.040, 0.004), (0.040, -0.006)], 20, |k| if k == 0 { SATIN } else { CHROME }));
    let side_of = |z: f32, y: f32| {
        // Out from the tank's flank, flaring forward.
        let (l, h) = (key(z, &lo), key(z, &hi));
        let s = ((y - (l + h) / 2.0) / ((h - l) / 2.0)).clamp(-0.98, 0.98);
        key(z.max(-0.40), &w).max(0.10) * (1.0 - s.abs().powf(2.0 / 0.72)).powf(0.36).max(0.75)
    };
    for side in SIDES {
        let onto = |p: Vec2| v((side_of(p.x, p.y) + 0.010 + 0.035 * ease(-0.20, -0.46, p.x)) * side, p.y, p.x);
        // Shrouds: a scoop from the tank's flank pointing ahead past the fork, dark and slotted below, striped above.
        let inward = v(-0.045 * side, 0.0, 0.0);
        f.blade([p2(-0.555, 0.850), p2(-0.120, 0.908), p2(-0.205, 0.775), p2(-0.470, 0.752)], 0.10, (f.n(14, 5), f.n(6, 3)), onto, inward, PAINT);
        f.blade([p2(-0.490, 0.768), p2(-0.200, 0.785), p2(-0.300, 0.670), p2(-0.430, 0.620)], 0.12, (f.n(8, 4), f.n(5, 2)), |p| onto(p) - v(0.006 * side, 0.0, 0.0), inward, SATIN);
        f.emblem(onto(p2(-0.245, 0.865)) + v(0.007 * side, 0.0, 0.0), Quat::from_rotation_y(FRAC_PI_2 * side), 0.024);
        if f.fine() {
            for (d, w) in [(0.0, 0.016), (-0.026, 0.007)] {
                f.line(&[p2(-0.520, 0.836 + d), p2(-0.36, 0.846 + d), p2(-0.225 - d, 0.822 + d)], w, true, |p| onto(p) + v(0.003 * side, 0.0, 0.0), Skin(Cell::Stripe, [1.0; 3]));
            }
            f.panel([p2(-0.455, 0.742), p2(-0.30, 0.752), p2(-0.335, 0.695), p2(-0.420, 0.660)], 0.2, (6, 3), |p| onto(p) - v(0.003 * side, 0.0, 0.0), Skin(Cell::Slots, [1.0; 3]));
            f.panel([p2(-0.110, 0.885), p2(0.005, 0.850), p2(-0.005, 0.785), p2(-0.100, 0.780)], 0.4, (6, 4), |p| v((side_of(p.x, p.y) + 0.004) * side, p.y, p.x), RUBBER);
        }
        // The belly pan, closing the engine from below.
        let pan = |p: Vec2| v(key(p.x, &[(-0.30, 0.060), (-0.12, 0.108), (0.08, 0.110)]) * side, p.y, p.x);
        f.blade([p2(-0.320, 0.400), p2(-0.190, 0.330), p2(0.080, 0.262), p2(-0.200, 0.205)], 0.10, (f.n(8, 4), f.n(5, 3)), pan, v(-0.06 * side, 0.0, 0.0), PAINT);
        // The panel under the seat, the subframe and tail above it.
        let plate = |p: Vec2| v((0.122 - 0.10 * (p.x - 0.12).powi(2) - 0.5 * (p.y - 0.70).powi(2)) * side, p.y, p.x);
        f.panel([p2(0.015, 0.780), p2(0.335, 0.792), p2(0.245, 0.620), p2(0.060, 0.560)], 0.18, (f.n(9, 4), f.n(7, 3)), plate, PAINT);
        f.panel([p2(0.00, 0.700), p2(0.075, 0.690), p2(0.110, 0.500), p2(0.04, 0.480)], 0.2, (4, 4), |p| plate(p) - v(0.012 * side, 0.0, 0.0), PLASTIC);
        if f.fine() {
            f.panel([p2(0.07, 0.752), p2(0.285, 0.762), p2(0.262, 0.728), p2(0.085, 0.716)], 0.2, (8, 2), |p| plate(p) + v(0.003 * side, 0.0, 0.0), Skin(Cell::Stripe, [1.0; 3]));
        }
        f.pipe(&[v(0.075 * side, 0.715, 0.02), v(0.088 * side, 0.735, 0.30), v(0.080 * side, 0.790, 0.66)], |_| 0.013, 7, IRON);
        // Swingarm, pivot plate, pegs, shocks.
        f.pipe(&[v(0.082 * side, 0.375, 0.19), v(0.090 * side, 0.335, 0.42), v(0.092 * side, 0.302, 0.66)], |_| 0.019, 7, DARK_CAST);
        f.plate(v(0.098 * side, 0.0, 0.0), Quat::from_rotation_y(-FRAC_PI_2), &[p2(0.12, 0.30), p2(0.22, 0.31), p2(0.27, 0.40), p2(0.40, 0.46), p2(0.42, 0.50), p2(0.24, 0.49), p2(0.17, 0.55), p2(0.11, 0.54)], 0.010, CAST);
        f.pipe(&[v(0.10 * side, 0.335, 0.055), v(0.215 * side, 0.338, 0.06)], |t| 0.010 + 0.007 * ease(0.35, 0.45, t), 8, RUBBER);
        f.pipe(&[v(0.10 * side, 0.475, 0.405), v(0.205 * side, 0.480, 0.415)], |t| 0.009 + 0.007 * ease(0.35, 0.45, t), 8, RUBBER);
        shock(f, v(0.122 * side, 0.325, 0.585), v(0.118 * side, 0.735, 0.445), 0.030, 8, SATIN, SATIN);
        f.pipe(&[v(0.124 * side, 0.610, 0.545), v(0.122 * side, 0.705, 0.505)], |_| 0.017, 9, GOLD); // its gas canister
        // Grab handles, cast, either side of the pillion.
        f.pipe(&[v(0.112 * side, 0.835, 0.50), v(0.142 * side, 0.875, 0.60), v(0.125 * side, 0.905, 0.76), v(0.068 * side, 0.912, 0.84)], |_| 0.0125, 8, Skin(Cell::Cast, [0.32, 0.32, 0.33]));
        blinker(f, v(0.06 * side, 0.745, 0.86), v(0.145 * side, 0.742, 0.865), 1.0, SATIN);
    }
    // Seat: one piece, stepped.
    let seat_hi = [(0.0, 0.868), (0.07, 0.828), (0.18, 0.808), (0.27, 0.815), (0.335, 0.855), (0.42, 0.882), (0.58, 0.890), (0.69, 0.872)];
    shell(f, (0.0, 0.69), (f.n(24, 9), f.n(24, 10)), &[(0.0, 0.055), (0.08, 0.092), (0.20, 0.128), (0.32, 0.130), (0.45, 0.122), (0.60, 0.102), (0.69, 0.055)], &[(0.0, 0.775), (0.30, 0.775), (0.45, 0.805), (0.69, 0.835)], &seat_hi, 0.42, &|_, a| if a.sin() > 0.35 { Skin(Cell::Vinyl, [0.07, 0.066, 0.062]) } else { VINYL });
    // Tail, its lamp, and the mudguard below with the plate.
    shell(f, (0.30, 0.885), (f.n(16, 6), f.n(16, 8)), &[(0.30, 0.105), (0.50, 0.112), (0.72, 0.090), (0.885, 0.058)], &[(0.30, 0.715), (0.55, 0.752), (0.75, 0.800), (0.885, 0.825)], &[(0.30, 0.790), (0.50, 0.815), (0.72, 0.862), (0.885, 0.878)], 0.45, &|_, _| PAINT);
    // Two upright lamps side by side: this machine's mark from behind.
    for side in SIDES {
        f.lens([p2(0.010, 0.886), p2(0.048, 0.878), p2(0.040, 0.796), p2(0.014, 0.790)].map(|p| p * p2(side, 1.0)), 0.25, (f.n(4, 2), f.n(8, 4)), |p| p.extend(0.890 - 1.5 * p.x * p.x + 0.15 * (p.y - 0.86)), Vec3::Z, 0.010, Skin(Cell::Tail, [1.0; 3]));
    }
    let rear = |u: f32, t: f32| { let c = curve(&[v(0.0, 0.795, 0.74), v(0.0, 0.72, 0.86), v(0.0, 0.60, 0.935), v(0.0, 0.465, 0.965)], u); let s = 2.0 * t - 1.0; c + v(key(u, &[(0.0, 0.075), (0.6, 0.070), (1.0, 0.052)]) * s, 0.0, -0.030 * s * s) };
    f.sheet(f.n(10, 4), f.n(8, 4), rear, |_, _| PLASTIC);
    mudguard(f, (0.302, 0.64), 0.335, (0.9, 2.5), 0.062, 0.03, &|_, _| PLASTIC);
    number(f, v(0.0, 0.615, 0.950), 0.22);

    // Frame: backbone, downtube, cradle.
    f.pipe(&[v(0.0, 0.90, -0.455), v(0.0, 0.72, -0.385), v(0.0, 0.46, -0.275), v(0.0, 0.295, -0.185), v(0.0, 0.275, 0.05)], |_| 0.018, 8, IRON);
    f.pipe(&[v(0.0, 0.93, -0.472), v(0.0, 0.80, -0.435)], |_| 0.032, 10, IRON);
    f.pipe(&[v(0.0, 0.82, -0.42), v(0.0, 0.755, -0.10), v(0.0, 0.72, 0.10), v(0.0, 0.50, 0.17), v(0.0, 0.36, 0.19)], |_| 0.020, 7, IRON);
    // Engine: crankcase, side covers, the finned barrel leaning forward, carburettor and airbox.
    f.block(v(0.0, 0.375, -0.005), v(0.088, 0.075, 0.135), 0.030, DARK_CAST);
    f.block(v(0.0, 0.305, -0.015), v(0.070, 0.030, 0.095), 0.012, DARK_CAST);
    f.set(v(0.085, 0.375, 0.035), Quat::IDENTITY, |f| f.turned(&[(0.088, -0.01), (0.088, 0.020), (0.080, 0.032), (0.052, 0.036), (0.048, 0.030), (0.0, 0.030)], 28, |k| if k > 2 { SATIN } else { CAST }));
    f.set(v(-0.085, 0.370, -0.045), Quat::IDENTITY, |f| f.turned(&[(0.078, 0.01), (0.078, -0.018), (0.068, -0.030), (0.0, -0.032)], 28, |_| CAST));
    f.block(v(-0.100, 0.375, 0.085), v(0.020, 0.050, 0.060), 0.018, CAST);
    fins(f, v(0.0, 0.440, -0.095), 0.26, 9, 0.0165, 0.084, 0.088, Skin(Cell::Cast, [0.24, 0.24, 0.25]));
    fins(f, v(0.0, 0.590, -0.132), 0.26, 4, 0.0165, 0.092, 0.096, CAST);
    f.block_r(v(0.0, 0.672, -0.153), v(0.066, 0.024, 0.074), 0.014, Quat::from_rotation_x(-0.26), CAST);
    f.block(v(0.0, 0.600, 0.005), v(0.030, 0.042, 0.050), 0.015, CAST);
    f.block(v(0.0, 0.625, 0.120), v(0.085, 0.080, 0.080), 0.03, PLASTIC);
    // Exhaust: a black header under the engine into an upswept can.
    f.pipe(&[v(0.020, 0.600, -0.205), v(0.035, 0.555, -0.290), v(0.060, 0.420, -0.322), v(0.085, 0.275, -0.255), v(0.105, 0.232, -0.08), v(0.122, 0.245, 0.14), v(0.138, 0.285, 0.26)], |_| 0.0155, 9, Skin(Cell::Cast, [0.26, 0.23, 0.20]));
    let can = |t: f32| v(lerp(0.140, 0.172, t), lerp(0.290, 0.425, t), lerp(0.28, 0.835, t));
    let swell = |t: f32| key(t, &[(0.0, 0.020), (0.16, 0.038), (0.35, 0.047), (0.9, 0.047), (1.0, 0.036)]);
    f.sweep(&can, f.n(12, 5), &|t, a| p2(a.cos() * 0.9, a.sin() * 1.1) * swell(t), 16, &|t, _| if t > 0.90 { ALLOY } else { SATIN }, true);
    f.sheet(f.n(6, 3), f.n(8, 4), |t, k| { let (t, a) = (lerp(0.38, 0.82, t), lerp(2.3, 4.0, k)); let s = swell(t) + 0.009; can(t) - v(a.cos() * 0.92 * s, -a.sin() * 1.1 * s, 0.0) }, |t, _| if f_slot(t) { IRON } else { ALLOY });
    if f.fine() {
        f.set(can(1.0), Quat::from_rotation_y(FRAC_PI_2), |f| f.turned(&[(0.015, 0.02), (0.015, -0.012), (0.011, -0.012), (0.010, 0.01)], 10, |k| if k > 1 { GAP } else { CHROME }));
        // Chain under its guard, gear and brake pedals, the crash guard round the engine.
        for y in [0.048, -0.030] {
            f.block_r(v(-0.104, 0.342 + y, 0.365), v(0.004, 0.0055, 0.275), 0.002, Quat::from_rotation_x(0.105 - y * 0.15), Skin(Cell::Cast, [0.30, 0.26, 0.20]));
        }
        f.pipe(&[v(-0.125, 0.335, 0.06), v(-0.140, 0.320, -0.02), v(-0.140, 0.335, -0.10)], |_| 0.006, 6, ALLOY);
        f.pipe(&[v(0.125, 0.320, 0.05), v(0.150, 0.300, -0.03), v(0.150, 0.325, -0.11)], |_| 0.006, 6, ALLOY);
    }
    f.pipe(&[v(-0.104, 0.415, 0.21), v(-0.106, 0.425, 0.40), v(-0.106, 0.400, 0.60)], |_| 0.011, 6, PLASTIC);
    for side in SIDES {
        f.pipe(&[v(0.012 * side, 0.640, -0.350), v(0.150 * side, 0.630, -0.345), v(0.212 * side, 0.565, -0.325), v(0.205 * side, 0.455, -0.295), v(0.130 * side, 0.385, -0.262), v(0.015 * side, 0.365, -0.235)], |_| 0.0105, 7, SATIN);
    }
}

fn commuter_front(f: &mut Forge) {
    for side in SIDES {
        let s = |x: f32, y: f32, z: f32| v(x * side, y, z);
        f.pipe(&[s(0.092, 0.235, -0.688), s(0.092, 0.560, -0.590)], |_| 0.0235, 12, SATIN);
        f.pipe(&[s(0.092, 0.550, -0.592), s(0.092, 1.005, -0.452)], |_| 0.0165, 10, CHROME);
        blinker(f, s(0.10, 0.835, -0.545), s(0.195, 0.832, -0.560), -1.0, SATIN);
        mirror(f, side, [s(0.205, 1.090, -0.400), s(0.222, 1.175, -0.402), s(0.258, 1.235, -0.402), s(0.285, 1.262, -0.400)], s(0.325, 1.290, -0.398), v(0.072, 0.040, 0.020));
    }
    for (y, z) in [(0.740, -0.535), (0.985, -0.458)] {
        f.block_r(v(0.0, y, z), v(0.118, 0.016, 0.036), 0.012, Quat::from_rotation_x(0.31), DARK_CAST);
    }
    f.pipe(&[v(-0.10, 0.296, -0.68), v(0.10, 0.296, -0.68)], |_| 0.010, 8, CHROME);
    bars(f, &[v(0.0, 1.035, -0.425), v(0.075, 1.038, -0.425), v(0.160, 1.072, -0.415), v(0.250, 1.092, -0.395), v(0.375, 1.090, -0.350)], SATIN);
    for x in [-0.038, 0.038] {
        f.block(v(x, 1.015, -0.437), v(0.014, 0.026, 0.018), 0.006, DARK_CAST);
    }
    // The lamp's cowl: a painted mask, lens low, smoked screen above, instruments behind.
    let mask = |x: f32, y: f32| {
        let w = key(y, &[(0.755, 0.050), (0.80, 0.092), (0.88, 0.132), (0.96, 0.140), (1.06, 0.100), (1.13, 0.058)]);
        let front = key(y, &[(0.755, -0.600), (0.80, -0.655), (0.88, -0.690), (0.96, -0.672), (1.06, -0.590), (1.13, -0.515)]);
        v(w * x, y, front + 0.125 * x.abs().powf(1.8))
    };
    f.sheet(f.n(16, 7), f.n(16, 8), |u, t| mask(lerp(-1.0, 1.0, t), lerp(0.755, 1.125, u)), |u, _| if u > 0.62 { GLASS } else { PAINT });
    f.sheet(f.n(14, 6), f.n(12, 6), |u, t| { let (x, y) = (lerp(-1.0, 1.0, t), lerp(0.755, 1.02, u)); let m = mask(x, y); v(m.x * 0.98, m.y, -0.520 - 0.02 * (1.0 - x * x)) }, |_, _| PLASTIC);
    for side in SIDES {
        f.sheet(f.n(12, 6), 1, |u, t| { let y = lerp(0.755, 1.02, u); let m = mask(side, y); m.lerp(v(m.x * 0.98, y, -0.52), t) }, |_, _| PLASTIC);
    }
    f.lens([p2(-0.80, 0.918), p2(0.80, 0.918), p2(0.52, 0.788), p2(-0.52, 0.788)], 0.25, (f.n(12, 6), f.n(8, 4)), |p| mask(p.x, p.y) + v(0.0, 0.0, -0.004), -Vec3::Z, 0.008, Skin(Cell::Head, [1.0; 3]));
    if f.fine() {
        f.panel([p2(-0.90, 0.968), p2(0.90, 0.968), p2(0.58, 0.774), p2(-0.58, 0.774)], 0.20, (14, 10), |p| mask(p.x, p.y) + v(0.0, 0.0, -0.002), SATIN);
        // Two slanted pilot lamps over it, like narrowed eyes.
        for side in SIDES {
            f.panel([p2(0.16, 0.934), p2(0.80, 0.958), p2(0.76, 0.932), p2(0.20, 0.924)].map(|p| p * p2(side, 1.0)), 0.15, (8, 2), |p| mask(p.x, p.y) + v(0.0, 0.0, -0.005), Skin(Cell::Strip, [1.0; 3]));
        }
    }
    f.set(v(0.0, 1.035, -0.505), Quat::from_rotation_x(-0.75), |f| {
        f.block(Vec3::ZERO, v(0.082, 0.046, 0.016), 0.014, SATIN);
        f.panel([p2(-0.074, 0.038), p2(0.074, 0.038), p2(0.074, -0.038), p2(-0.074, -0.038)], 0.25, (3, 3), |p| p.extend(0.0175), Skin(Cell::Dial, [1.0; 3]));
    });
    mudguard(f, (0.296, -0.68), 0.322, (0.62, 2.45), 0.062, 0.045, &|u, s| if u > 0.80 || s.abs() < 0.12 { SATIN } else { PAINT });
    for side in SIDES {
        f.pipe(&[v(0.066 * side, 0.50, -0.61), v(0.090 * side, 0.44, -0.628)], |_| 0.010, 6, SATIN);
    }
    if f.fine() {
        f.block(v(0.070, 0.372, -0.590), v(0.020, 0.044, 0.028), 0.010, Skin(Cell::Cast, [0.16, 0.16, 0.17]));
        f.pipe(&[v(0.070, 0.41, -0.585), v(0.115, 0.55, -0.58), v(0.085, 0.78, -0.54), v(0.12, 1.02, -0.45)], |_| 0.0045, 5, RUBBER);
        f.panel([p2(-0.085, 0.725), p2(0.085, 0.725), p2(0.085, 0.682), p2(-0.085, 0.682)], 0.05, (2, 2), |p| p.extend(-0.628), SATIN);
    }
}

fn commuter_front_wheel(f: &mut Forge) {
    tyre(f, 0.296, 0.218, 0.042, 16);
    alloy(f, 0.216, 0.028, 6, false, WHEEL_BLACK);
    disc(f, 0.122, 0.048);
}

fn commuter_rear_wheel(f: &mut Forge) {
    tyre(f, 0.302, 0.218, 0.052, 16);
    alloy(f, 0.216, 0.034, 6, false, WHEEL_BLACK);
    f.turned(&[(0.0, 0.055), (0.055, 0.055), (0.075, 0.045), (0.075, -0.045)], 20, |_| DARK_CAST);
    f.turned(&[(0.085, -0.090), (0.092, -0.090), (0.092, -0.082), (0.085, -0.082)], 24, |_| IRON); // sprocket
    f.turned(&[(0.02, -0.086), (0.088, -0.086)], 12, |_| IRON);
}

/// The 350 cc retro single: teardrop tank with rubber knee pads, two saddles, deep mudguards, teardrop toolboxes, an
/// upright barrel between polished cases and a long straight chrome silencer.
fn classic_body(f: &mut Forge) {
    let w = [(-0.42, 0.055), (-0.36, 0.105), (-0.24, 0.142), (-0.10, 0.132), (0.02, 0.094), (0.11, 0.050)];
    let hi = [(-0.42, 0.865), (-0.36, 0.940), (-0.24, 0.982), (-0.10, 0.968), (0.02, 0.912), (0.11, 0.845)];
    let lo = [(-0.42, 0.790), (-0.28, 0.745), (-0.05, 0.748), (0.11, 0.785)];
    shell(f, (-0.42, 0.11), (f.n(22, 9), f.n(28, 10)), &w, &lo, &hi, 0.80, &|_, _| PAINT);
    f.set(v(0.0, 0.982, -0.225), Quat::from_rotation_z(FRAC_PI_2), |f| f.turned(&[(0.0, 0.020), (0.028, 0.018), (0.036, 0.010), (0.036, 0.002), (0.046, -0.002)], 22, |_| CHROME));
    let flat = |z: f32, y: f32| {
        let (l, h) = (key(z, &lo), key(z, &hi));
        let s = ((y - (l + h) / 2.0) / ((h - l) / 2.0)).clamp(-0.99, 0.99);
        key(z, &w) * (1.0 - s.abs().powf(2.0 / 0.85)).powf(0.425)
    };
    for side in SIDES {
        if f.fine() {
            let onto = |p: Vec2| v((flat(p.x, p.y) + 0.0035) * side, p.y, p.x);
            // Twin coach lines along the tank's flank, and the long rubber knee pad.
            for (y, w) in [(0.846, 0.007), (0.834, 0.003)] {
                f.line(&[p2(-0.385, y - 0.012), p2(-0.25, y), p2(-0.10, y - 0.006)], w, true, onto, GOLD);
            }
            f.panel([p2(-0.120, 0.930), p2(0.045, 0.872), p2(0.055, 0.806), p2(-0.095, 0.785)], 0.75, (8, 8), |p| onto(p) + v(0.003 * side, 0.0, 0.0), Skin(Cell::Slots, [0.9; 3]));
        }
        f.emblem(v((flat(-0.225, 0.895) + 0.006) * side, 0.895, -0.225), Quat::from_rotation_y(FRAC_PI_2 * side) * Quat::from_rotation_x(-0.32), 0.030);
        let toolbox = |p: Vec2| v((0.138 - 0.55 * (p.x - 0.20).powi(2) - 1.1 * (p.y - 0.62).powi(2)) * side, p.y, p.x);
        f.blade([p2(0.030, 0.738), p2(0.395, 0.728), p2(0.330, 0.600), p2(0.095, 0.490)], 0.42, (f.n(12, 5), f.n(10, 4)), toolbox, v(-0.075 * side, 0.0, 0.0), PAINT);
        if f.fine() {
            f.set(toolbox(p2(0.205, 0.640)) + v(0.002 * side, 0.0, 0.0), if side < 0.0 { Quat::from_rotation_y(PI) } else { Quat::IDENTITY }, |f| f.turned(&[(0.016, 0.0), (0.015, 0.006), (0.0, 0.007)], 16, |_| CHROME));
            f.line(&[p2(0.055, 0.712), p2(0.21, 0.720), p2(0.360, 0.708)], 0.004, true, |p| toolbox(p) + v(0.002 * side, 0.0, 0.0), GOLD);
        }
        // Frame rails, stays and shocks.
        f.pipe(&[v(0.055 * side, 0.760, 0.00), v(0.095 * side, 0.752, 0.28), v(0.108 * side, 0.762, 0.50), v(0.100 * side, 0.770, 0.63)], |_| 0.013, 7, IRON);
        f.pipe(&[v(0.045 * side, 0.34, -0.18), v(0.095 * side, 0.270, 0.02), v(0.100 * side, 0.330, 0.24)], |_| 0.015, 7, IRON);
        f.pipe(&[v(0.085 * side, 0.375, 0.20), v(0.095 * side, 0.350, 0.45), v(0.098 * side, 0.322, 0.70)], |_| 0.020, 8, IRON);
        shock(f, v(0.126 * side, 0.350, 0.645), v(0.122 * side, 0.745, 0.510), 0.034, 7, SATIN, SATIN);
        f.pipe(&[v(0.105 * side, 0.335, 0.70), v(0.112 * side, 0.50, 0.93), v(0.088 * side, 0.585, 0.975)], |_| 0.006, 6, CHROME);
        f.pipe(&[v(0.10 * side, 0.345, 0.03), v(0.225 * side, 0.348, 0.035)], |t| 0.010 + 0.008 * ease(0.35, 0.45, t), 8, RUBBER);
        f.pipe(&[v(0.11 * side, 0.430, 0.42), v(0.215 * side, 0.435, 0.43)], |t| 0.009 + 0.008 * ease(0.35, 0.45, t), 8, RUBBER);
        blinker(f, v(0.06 * side, 0.660, 0.97), v(0.140 * side, 0.655, 0.975), 1.0, CHROME);
        // Crash bars, chrome.
        f.pipe(&[v(0.012 * side, 0.700, -0.350), v(0.150 * side, 0.690, -0.350), v(0.222 * side, 0.610, -0.330), v(0.215 * side, 0.460, -0.300), v(0.130 * side, 0.375, -0.265), v(0.015 * side, 0.355, -0.240)], |_| 0.0115, 8, CHROME);
    }
    // The rider's sprung saddle and the pillion's pad.
    shell(f, (0.075, 0.400), (f.n(14, 6), f.n(24, 10)), &[(0.075, 0.055), (0.12, 0.088), (0.22, 0.135), (0.33, 0.142), (0.400, 0.090)], &[(0.075, 0.790), (0.40, 0.785)], &[(0.075, 0.822), (0.14, 0.830), (0.25, 0.828), (0.34, 0.850), (0.400, 0.838)], 0.42, &|_, a| if a.sin() > 0.3 { Skin(Cell::Vinyl, [0.12, 0.068, 0.042]) } else { Skin(Cell::Vinyl, [0.085, 0.050, 0.032]) });
    shell(f, (0.425, 0.720), (f.n(10, 5), f.n(22, 10)), &[(0.425, 0.080), (0.50, 0.108), (0.62, 0.106), (0.720, 0.072)], &[(0.425, 0.812), (0.720, 0.822)], &[(0.425, 0.865), (0.50, 0.882), (0.64, 0.885), (0.720, 0.872)], 0.40, &|_, a| if a.sin() > 0.3 { Skin(Cell::Vinyl, [0.12, 0.068, 0.042]) } else { Skin(Cell::Vinyl, [0.085, 0.050, 0.032]) });
    for side in SIDES {
        shock(f, v(0.075 * side, 0.715, 0.345), v(0.075 * side, 0.800, 0.345), 0.026, 4, CHROME, IRON);
    }
    f.pipe(&[v(-0.085, 0.80, 0.60), v(-0.118, 0.845, 0.72), v(0.0, 0.870, 0.790), v(0.118, 0.845, 0.72), v(0.085, 0.80, 0.60)], |_| 0.008, 7, CHROME);
    f.block(v(0.0, 0.792, 0.57), v(0.060, 0.022, 0.10), 0.01, IRON);
    // The rear mudguard, coach-lined, its lamp and plate.
    let lined = |fine: bool| move |_: f32, s: f32| if fine && (0.50..0.60).contains(&s.abs()) { GOLD } else { PAINT };
    mudguard(f, (0.325, 0.678), 0.398, (0.85, 3.0), 0.094, 0.095, &lined(f.fine()));
    f.block_r(v(0.0, 0.640, 1.000), v(0.046, 0.034, 0.030), 0.014, Quat::from_rotation_x(-0.25), CHROME);
    f.lens([p2(-0.036, 0.664), p2(0.036, 0.664), p2(0.036, 0.618), p2(-0.036, 0.618)], 0.35, (f.n(6, 3), f.n(5, 2)), |p| p.extend(1.030 + 0.25 * (0.64 - p.y)), Vec3::Z, 0.010, Skin(Cell::Tail, [1.0; 3]));
    number(f, v(0.0, 0.515, 1.082), 0.10);
    // Frame.
    f.pipe(&[v(0.0, 0.92, -0.462), v(0.0, 0.70, -0.365), v(0.0, 0.46, -0.285), v(0.0, 0.320, -0.200)], |_| 0.019, 8, IRON);
    f.pipe(&[v(0.0, 0.94, -0.470), v(0.0, 0.79, -0.420)], |_| 0.034, 10, IRON);
    f.pipe(&[v(0.0, 0.80, -0.40), v(0.0, 0.765, -0.05), v(0.0, 0.740, 0.10), v(0.0, 0.50, 0.18), v(0.0, 0.35, 0.20)], |_| 0.021, 7, IRON);
    // The big single: polished cases either side, a tall square barrel, rocker covers.
    f.block(v(0.0, 0.385, 0.005), v(0.080, 0.088, 0.165), 0.040, CAST);
    f.set(v(0.078, 0.385, 0.055), Quat::IDENTITY, |f| f.turned(&[(0.112, -0.01), (0.112, 0.024), (0.100, 0.042), (0.068, 0.050), (0.064, 0.044), (0.0, 0.046)], 32, |_| ALLOY));
    f.set(v(0.072, 0.430, -0.080), Quat::IDENTITY, |f| f.turned(&[(0.058, -0.01), (0.058, 0.024), (0.048, 0.036), (0.0, 0.038)], 24, |_| ALLOY));
    f.sweep(&|t| v(-0.092, lerp(0.395, 0.385, t), lerp(-0.150, 0.195, t)), f.n(12, 5), &|t, a| p2(0.034 * a.cos(), a.sin() * key(t, &[(0.0, 0.050), (0.2, 0.084), (0.5, 0.074), (0.8, 0.090), (1.0, 0.050)])), 20, &|_, _| ALLOY, true);
    fins(f, v(0.0, 0.468, -0.055), 0.0, 9, 0.0175, 0.092, 0.100, Skin(Cell::Cast, [0.30, 0.30, 0.31]));
    fins(f, v(0.0, 0.626, -0.055), 0.0, 4, 0.0175, 0.100, 0.112, CAST);
    f.block(v(0.0, 0.712, -0.055), v(0.074, 0.020, 0.088), 0.014, ALLOY);
    f.block(v(0.0, 0.600, 0.070), v(0.030, 0.045, 0.040), 0.014, CAST);
    f.ball(v(0.0, 0.600, 0.150), v(0.065, 0.065, 0.060), PLASTIC);
    // Exhaust: a chrome header sweeping down to a long tapered silencer.
    f.pipe(&[v(0.030, 0.655, -0.145), v(0.045, 0.640, -0.235), v(0.070, 0.500, -0.305), v(0.100, 0.330, -0.285), v(0.122, 0.262, -0.140), v(0.130, 0.262, 0.12), v(0.136, 0.270, 0.27)], |_| 0.0185, 10, CHROME);
    f.sweep(&|t| v(lerp(0.136, 0.160, t), lerp(0.270, 0.3185, t), lerp(0.26, 1.02, t)), f.n(16, 6), &|t, a| p2(a.cos(), a.sin()) * key(t, &[(0.0, 0.020), (0.08, 0.034), (0.16, 0.046), (0.80, 0.047), (0.86, 0.030), (0.90, 0.025), (1.0, 0.024)]), 18, &|_, _| CHROME, true);
    // The chain inside its case, kick and gear levers.
    f.pipe(&[v(-0.112, 0.405, 0.22), v(-0.114, 0.415, 0.42), v(-0.112, 0.385, 0.66)], |_| 0.014, 7, IRON);
    if f.fine() {
        f.block_r(v(-0.110, 0.300, 0.45), v(0.004, 0.0055, 0.24), 0.002, Quat::from_rotation_x(-0.02), Skin(Cell::Cast, [0.30, 0.26, 0.20]));
        f.pipe(&[v(0.105, 0.455, 0.145), v(0.150, 0.460, 0.150), v(0.158, 0.560, 0.200), v(0.200, 0.580, 0.210)], |_| 0.008, 7, CHROME);
        f.pipe(&[v(-0.120, 0.340, 0.03), v(-0.142, 0.325, -0.05), v(-0.142, 0.340, -0.12)], |_| 0.006, 6, CHROME);
    }
}

fn classic_front(f: &mut Forge) {
    for side in SIDES {
        let s = |x: f32, y: f32, z: f32| v(x * side, y, z);
        f.pipe(&[s(0.098, 0.255, -0.712), s(0.098, 0.560, -0.610)], |_| 0.0265, 12, ALLOY);
        f.pipe(&[s(0.098, 0.550, -0.612), s(0.098, 0.690, -0.563)], |_| 0.0175, 10, CHROME);
        // Painted shrouds over the upper legs, up into the lamp's nacelle.
        f.pipe(&[s(0.098, 0.680, -0.567), s(0.098, 0.985, -0.465)], |_| 0.0320, 14, PAINT);
        blinker(f, s(0.095, 0.800, -0.565), s(0.185, 0.798, -0.575), -1.0, CHROME);
        mirror(f, side, [s(0.225, 1.135, -0.360), s(0.245, 1.215, -0.365), s(0.280, 1.270, -0.365), s(0.300, 1.290, -0.362)], s(0.335, 1.312, -0.360), v(0.056, 0.052, 0.018));
        // Pilot lamps on the nacelle's shoulders.
        f.set(s(0.088, 0.990, -0.565), Quat::from_rotation_y(FRAC_PI_2), |f| f.turned(&[(0.017, -0.02), (0.018, 0.012), (0.013, 0.018), (0.0, 0.022)], 12, |k| if k > 1 { Skin(Cell::Enamel, [0.8, 0.8, 0.76]) } else { CHROME }));
    }
    // The nacelle round the headlamp, its chrome rim and peak.
    f.set(v(0.0, 0.915, -0.600), Quat::from_rotation_y(FRAC_PI_2), |f| {
        f.turned(&[(0.060, -0.135), (0.088, -0.085), (0.102, -0.020), (0.104, 0.020)], 32, |_| PAINT);
        f.turned(&[(0.104, 0.018), (0.110, 0.022), (0.110, 0.040), (0.100, 0.052), (0.094, 0.050)], 32, |_| CHROME);
    });
    f.mapped(f.n(6, 3), f.n(28, 12), |u, t| { let (s, c) = (t * TAU).sin_cos(); v(0.096 * u * c, 0.915 + 0.096 * u * s, -0.650 - 0.020 * (1.0 - u * u)) }, |_, _| Skin(Cell::Round, [0.9; 3]), &|u, t| { let (s, c) = (t * TAU).sin_cos(); p2(0.5 + 0.48 * u * c, 0.5 - 0.48 * u * s) });
    f.sheet(f.n(3, 2), f.n(14, 6), |u, t| { let a = lerp(0.65, 2.49, t); let r = 0.112 + 0.004 * u; v(r * a.cos(), 0.915 + r * a.sin() - 0.01 * u, -0.640 - 0.050 * u * a.sin()) }, |_, _| CHROME);
    f.sheet(f.n(6, 3), f.n(12, 6), |u, t| { let a = PI * t; v(0.108 * a.cos(), 0.975 + 0.034 * a.sin() * (1.0 - 0.3 * u), lerp(-0.580, -0.440, u)) }, |_, _| PAINT);
    f.set(v(0.0, 1.006, -0.515), Quat::from_rotation_x(-1.25), |f| {
        f.mapped(2, 20, |u, t| { let (s, c) = (t * TAU).sin_cos(); v(0.046 * u * c, 0.046 * u * s, 0.008) }, |_, _| Skin(Cell::Dial, [1.0; 3]), &|u, t| { let (s, c) = (t * TAU).sin_cos(); p2(0.34 + 0.34 * u * c, 0.5 - 0.34 * u * s) });
        f.sheet(1, 20, |u, t| { let (s, c) = (t * TAU).sin_cos(); v((0.046 + 0.006 * u) * c, (0.046 + 0.006 * u) * s, 0.010 - 0.006 * u) }, |_, _| CHROME);
    });
    for (y, z) in [(0.705, -0.555), (0.995, -0.455)] {
        f.block_r(v(0.0, y, z), v(0.120, 0.016, 0.034), 0.012, Quat::from_rotation_x(0.34), IRON);
    }
    f.pipe(&[v(-0.105, 0.331, -0.712), v(0.105, 0.331, -0.712)], |_| 0.011, 8, CHROME);
    bars(f, &[v(0.0, 1.050, -0.425), v(0.070, 1.052, -0.425), v(0.160, 1.110, -0.400), v(0.245, 1.142, -0.355), v(0.375, 1.135, -0.265)], CHROME);
    let lined = |fine: bool| move |_: f32, s: f32| if fine && (0.50..0.60).contains(&s.abs()) { GOLD } else { PAINT };
    mudguard(f, (0.331, -0.712), 0.378, (0.45, 2.75), 0.080, 0.080, &lined(f.fine()));
    for side in SIDES {
        for a in [2.70f32, 1.75] {
            f.pipe(&[v(0.104 * side, 0.331, -0.712), v(0.080 * side, 0.331 + 0.310 * a.sin(), -0.712 - 0.310 * a.cos())], |_| 0.0055, 5, CHROME);
        }
    }
}

/// A spoked wheel: chrome rim, laced hub with a drum on one side and a disc on the other.
fn classic_wheel(f: &mut Forge, r: f32, half: f32) {
    tyre(f, r, 0.238, half, 18);
    f.turned(&[(0.218, -0.018), (0.226, -0.030), (0.243, -0.034), (0.246, -0.028), (0.230, -0.014), (0.230, 0.014), (0.246, 0.028), (0.243, 0.034), (0.226, 0.030), (0.218, 0.018), (0.216, 0.0), (0.218, -0.018)], 44, |_| CHROME);
    f.turned(&[(0.0, -0.062), (0.028, -0.062), (0.040, -0.052), (0.056, -0.050), (0.056, -0.042), (0.036, -0.034), (0.036, 0.034), (0.072, 0.040), (0.078, 0.052), (0.070, 0.062), (0.0, 0.066)], 26, |_| ALLOY);
    let n = if f.fine() { 36 } else { 18 };
    for k in 0..n {
        let a = k as f32 * TAU / n as f32;
        let (s, b) = (if k % 2 == 0 { 1.0f32 } else { -1.0 }, a + if k % 4 < 2 { 0.42 } else { -0.42 });
        let (hub, rim) = (if s > 0.0 { 0.066 } else { 0.052 }, 0.220);
        f.pipe(&[v(0.044 * s, hub * b.cos(), hub * b.sin()), v(0.006 * s, rim * a.cos(), rim * a.sin())], |_| if n == 36 { 0.0016 } else { 0.003 }, 3, CHROME);
    }
}

/// A prop on the left for a machine leaning on it.
pub fn side_stand(f: &mut Forge) {
    f.pipe(&[v(-0.085, 0.285, 0.06), v(-0.150, 0.150, 0.10), v(-0.205, 0.040, 0.135)], |_| 0.0095, 7, IRON);
    f.block(v(-0.212, 0.036, 0.138), v(0.026, 0.005, 0.020), 0.004, IRON);
}
