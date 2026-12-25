//! The bigger motorbikes seen on Lakeside: a modern 400 cc roadster in the British manner and an orange-framed naked
//! single. Measured from life (wheelbase, wheels, seat height, stance); where a maker's badge would sit, our emblem.

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::math::{Quat, Vec2, Vec3};

use super::forge::*;
use super::paint::Cell;
use super::two::*;

pub const ROADSTER: Bike = Bike {
    body: roadster_body,
    front: roadster_front,
    stand: side_stand,
    wheels: [(roadster_front_wheel, -0.70, 0.297), (roadster_rear_wheel, 0.677, 0.308)],
    head: Vec3::new(0.0, 0.95, -0.44),
    rake: 0.42,
    rest: 0.17,
};

pub const NAKED: Bike = Bike {
    body: naked_body,
    front: naked_front,
    stand: side_stand,
    wheels: [(naked_front_wheel, -0.70, 0.297), (naked_rear_wheel, 0.660, 0.308)],
    head: Vec3::new(0.0, 0.95, -0.44),
    rake: 0.42,
    rest: 0.17,
};

const ORANGE: Skin = Skin(Cell::Enamel, [0.95, 0.33, 0.04]);
const GILT: Skin = Skin(Cell::Alloy, [0.80, 0.58, 0.24]);
const BLACK_CAST: Skin = Skin(Cell::Cast, [0.11, 0.11, 0.115]);
const SILVER: Skin = Skin(Cell::Alloy, [0.72, 0.73, 0.75]);

/// Where the fork is at height `y`: both machines rake alike.
fn leg(y: f32) -> f32 {
    -0.70 + (y - 0.297) * 0.447
}

/// Upside-down forks between their two clamps, thick `outer` tubes above bright sliders, with the brake's caliper.
fn fork(f: &mut Forge, outer: Skin, from: f32) {
    for side in SIDES {
        let at = |y: f32| v(0.098 * side, y, leg(y));
        f.pipe(&[at(0.262), at(0.36)], |t| lerp(0.021, 0.026, t), 12, BLACK_CAST);
        f.pipe(&[at(0.34), at(from + 0.02)], |_| 0.0205, 12, CHROME);
        f.pipe(&[at(from), at(from + 0.05)], |_| 0.0275, 14, BLACK_CAST);
        f.pipe(&[at(from + 0.04), at(1.0)], |_| 0.0262, 14, outer);
    }
    for (y, h) in [(0.775, 0.022), (0.985, 0.014)] {
        f.block_r(v(0.0, y, leg(y) + 0.012), v(0.130, h, 0.040), 0.012, Quat::from_rotation_x(0.42), BLACK_CAST);
    }
    f.pipe(&[v(-0.115, 0.297, -0.70), v(0.115, 0.297, -0.70)], |_| 0.0105, 8, CHROME);
    f.block_r(v(-0.082, 0.375, -0.585), v(0.026, 0.055, 0.030), 0.012, Quat::from_rotation_x(0.6), GILT);
    if f.fine() {
        f.pipe(&[v(-0.085, 0.43, -0.575), v(-0.115, 0.60, -0.53), v(-0.07, 0.86, -0.42), v(-0.16, 1.04, -0.37)], |_| 0.0045, 5, RUBBER);
    }
}

/// A water-cooled single, black, its two round covers rimmed by `trim`, behind a finned radiator.
fn engine(f: &mut Forge, trim: Skin, finned: bool) {
    f.block(v(0.0, 0.375, 0.015), v(0.092, 0.092, 0.165), 0.035, BLACK_CAST);
    f.block(v(0.0, 0.290, -0.02), v(0.075, 0.035, 0.12), 0.015, BLACK_CAST);
    f.block_r(v(0.0, 0.455, 0.125), v(0.080, 0.045, 0.075), 0.02, Quat::from_rotation_x(-0.2), BLACK_CAST);
    // Barrel and head leaning forward.
    if finned {
        fins(f, v(0.0, 0.455, -0.085), 0.22, 8, 0.0165, 0.092, 0.098, Skin(Cell::Cast, [0.25, 0.25, 0.26]));
    } else {
        f.block_r(v(0.0, 0.515, -0.100), v(0.076, 0.075, 0.082), 0.018, Quat::from_rotation_x(-0.22), BLACK_CAST);
    }
    f.block_r(v(0.0, 0.622, -0.120), v(0.094, 0.050, 0.108), 0.018, Quat::from_rotation_x(-0.22), BLACK_CAST);
    f.block_r(v(0.0, 0.684, -0.133), v(0.072, 0.022, 0.086), 0.014, Quat::from_rotation_x(-0.22), if finned { trim } else { BLACK_CAST });
    for (side, r, y, z) in [(1.0f32, 0.098, 0.378, 0.045), (-1.0, 0.082, 0.372, -0.045)] {
        f.set(v(0.088 * side, y, z), if side < 0.0 { Quat::from_rotation_y(std::f32::consts::PI) } else { Quat::IDENTITY }, |f| {
            f.turned(&[(r, -0.02), (r, 0.018), (r * 0.93, 0.030), (r * 0.72, 0.034), (r * 0.70, 0.030), (0.0, 0.031)], 30, |k| if k == 2 { trim } else if k > 3 { SATIN } else { BLACK_CAST });
            if f.fine() {
                for j in 0..7 {
                    let (s, c) = (j as f32 * TAU / 7.0).sin_cos();
                    f.set(v(0.027, r * 0.86 * c, r * 0.86 * s), Quat::IDENTITY, |f| f.turned(&[(0.007, 0.0), (0.007, 0.007), (0.0, 0.008)], 6, |_| CHROME));
                }
            }
        });
    }
    f.block(v(-0.102, 0.392, 0.105), v(0.018, 0.055, 0.065), 0.016, BLACK_CAST); // the sprocket's cover
    // The radiator, its fan's cowl behind and hoses up to the head.
    f.block_r(v(0.0, 0.600, -0.345), v(0.128, 0.115, 0.014), 0.008, Quat::from_rotation_x(0.12), SATIN);
    f.set(v(0.0, 0.600, -0.3605), Quat::from_rotation_x(0.12), |f| f.panel([p2(-0.112, 0.100), p2(0.112, 0.100), p2(0.112, -0.100), p2(-0.112, -0.100)], 0.03, (2, 2), |p| p.extend(0.0), Skin(Cell::Fins, [0.35; 3])));
    f.pipe(&[v(0.085, 0.68, -0.335), v(0.105, 0.70, -0.26), v(0.070, 0.66, -0.17)], |_| 0.014, 8, RUBBER);
    f.block(v(0.0, 0.630, 0.050), v(0.034, 0.040, 0.070), 0.015, BLACK_CAST);
    f.block(v(0.0, 0.655, 0.150), v(0.095, 0.085, 0.085), 0.03, PLASTIC); // airbox
}

/// Foot controls and pegs on their hangers: the rider's, and the pillion's on a cast stay.
fn pegs(f: &mut Forge, hanger: Skin) {
    for side in SIDES {
        let s = |x: f32, y: f32, z: f32| v(x * side, y, z);
        f.plate(v(0.112 * side, 0.0, 0.0), Quat::from_rotation_y(-FRAC_PI_2), &[p2(0.10, 0.33), p2(0.19, 0.30), p2(0.24, 0.36), p2(0.225, 0.48), p2(0.16, 0.53), p2(0.13, 0.44)], 0.010, hanger);
        f.pipe(&[s(0.112, 0.352, 0.145), s(0.225, 0.358, 0.150)], |t| 0.009 + 0.007 * ease(0.30, 0.40, t), 8, RUBBER);
        f.pipe(&[s(0.100, 0.660, 0.300), s(0.118, 0.560, 0.390), s(0.122, 0.500, 0.415), s(0.108, 0.600, 0.440), s(0.090, 0.740, 0.480)], |_| 0.0095, 6, hanger);
        f.pipe(&[s(0.118, 0.500, 0.412), s(0.212, 0.506, 0.418)], |t| 0.008 + 0.006 * ease(0.30, 0.40, t), 8, RUBBER);
        if f.fine() {
            f.pipe(&[s(0.122, 0.345, 0.12), s(0.145, 0.315, 0.03), s(0.145, 0.335, -0.045)], |_| 0.006, 6, SILVER);
        }
    }
}

/// A cast swingarm to the rear axle at (`y`, `z`), one shock leaning forward, chain and sprocket on the left.
fn tail_end(f: &mut Forge, (y, z): (f32, f32), arm: Skin, spring: Skin) {
    for side in SIDES {
        f.sweep(&|t| v(lerp(0.088, 0.108, t) * side, lerp(0.415, y, t), lerp(0.18, z + 0.03, t)), f.n(8, 3), &|t, a| p2(0.014 * a.cos(), a.sin() * key(t, &[(0.0, 0.045), (0.25, 0.034), (0.8, 0.026), (1.0, 0.030)])), 12, &|_, _| arm, true);
        f.set(v(0.118 * side, y, z), Quat::IDENTITY, |f| f.turned(&[(0.0, -0.012), (0.017, -0.012), (0.017, 0.012), (0.0, 0.012)], 10, |_| CHROME));
    }
    f.block(v(0.0, 0.402, 0.270), v(0.085, 0.030, 0.035), 0.012, arm);
    shock(f, v(0.02, 0.420, 0.330), v(0.02, 0.705, 0.225), 0.040, 7, spring, SATIN);
    if f.fine() {
        for (a, b) in [(0.452, y + 0.098), (0.375, y - 0.098)] {
            f.pipe(&[v(-0.094, a, 0.115), v(-0.094, b, z)], |_| 0.0055, 4, Skin(Cell::Cast, [0.32, 0.28, 0.21]));
        }
    }
}

/// A cast wheel with `n` spokes from a slim hub, for a tyre of radius `r` and half-width `half`.
fn cast_wheel(f: &mut Forge, r: f32, half: f32, n: usize, skin: Skin, tape: Option<Skin>) {
    let rim = 0.216;
    tyre(f, r, rim + 0.004, half, 18);
    alloy(f, rim, half * 0.72, n, false, skin);
    if let Some(tape) = tape
        && f.fine()
    {
        for s in SIDES {
            f.turned(&[(rim - 0.001, half * 0.745 * s), (rim - 0.006, half * 0.735 * s)], 40, |_| tape);
        }
    }
}

fn sprocket(f: &mut Forge) {
    f.turned(&[(0.094, -0.097), (0.102, -0.097), (0.102, -0.091), (0.094, -0.091), (0.094, -0.097)], 30, |_| IRON);
    f.turned(&[(0.03, -0.094), (0.095, -0.094)], 12, |_| IRON);
    disc(f, 0.115, 0.072);
}

// ---- The roadster ----

fn roadster_front_wheel(f: &mut Forge) {
    cast_wheel(f, 0.297, 0.055, 10, WHEEL_BLACK, None);
    disc(f, 0.150, -0.058);
}

fn roadster_rear_wheel(f: &mut Forge) {
    cast_wheel(f, 0.308, 0.075, 10, WHEEL_BLACK, None);
    sprocket(f);
}

const R_W: Keys = &[(-0.405, 0.060), (-0.37, 0.110), (-0.28, 0.146), (-0.18, 0.150), (-0.09, 0.128), (0.0, 0.098), (0.06, 0.070)];
const R_HI: Keys = &[(-0.405, 0.880), (-0.36, 0.942), (-0.26, 0.975), (-0.14, 0.965), (-0.03, 0.905), (0.06, 0.835)];
const R_LO: Keys = &[(-0.405, 0.800), (-0.30, 0.752), (-0.10, 0.745), (0.06, 0.765)];

/// A point `out` off a tank's flank (its keys `w`, `lo`, `hi`, rounded by `round`) at height `y` and `z`.
pub fn flank_of(w: Keys, lo: Keys, hi: Keys, round: f32, z: f32, y: f32, out: f32) -> f32 {
    let (l, h) = (key(z, lo), key(z, hi));
    let s = ((y - (l + h) / 2.0) / ((h - l) / 2.0)).clamp(-0.98, 0.98).abs();
    let e = lerp(0.25, 1.0, round);
    key(z, w) * (1.0 - s.powf(2.0 / e)).powf(e / 2.0) + out
}

fn roadster_body(f: &mut Forge) {
    // The tank: broad shoulders, hollowed for the knees, a band of the second colour round it, a flush cap.
    shell(f, (-0.405, 0.06), (f.n(24, 9), f.n(30, 12)), R_W, R_LO, R_HI, 0.62, &|_, _| PAINT);
    f.set(v(0.0, 0.973, -0.240), Quat::from_rotation_z(FRAC_PI_2), |f| f.turned(&[(0.0, 0.008), (0.036, 0.007), (0.042, 0.002), (0.042, -0.006)], 22, |k| if k == 0 { SATIN } else { ALLOY }));
    for side in SIDES {
        let onto = |out: f32| move |p: Vec2| v(flank_of(R_W, R_LO, R_HI, 0.62, p.x, p.y, out) * side, p.y, p.x);
        if f.fine() {
            // The band sweeps back along the flank between two thin lines.
            f.panel([p2(-0.375, 0.918), p2(-0.095, 0.915), p2(-0.045, 0.858), p2(-0.385, 0.846)], 0.10, (16, 6), onto(0.0022), Skin(Cell::Stripe, [1.0; 3]));
            f.line(&[p2(-0.385, 0.836), p2(-0.20, 0.840), p2(-0.030, 0.848)], 0.006, true, onto(0.0024), Skin(Cell::Stripe, [1.0; 3]));
            f.panel([p2(-0.090, 0.842), p2(0.015, 0.842), p2(0.010, 0.782), p2(-0.105, 0.776)], 0.45, (6, 5), onto(0.004), RUBBER);
        }
        f.emblem(v(flank_of(R_W, R_LO, R_HI, 0.62, -0.225, 0.880, 0.005) * side, 0.880, -0.225), Quat::from_rotation_y(FRAC_PI_2 * side) * Quat::from_rotation_x(-0.12), 0.027);
        // Frame: a trellis of black tube from the head round the engine; side covers with their mesh.
        f.pipe(&[v(0.040 * side, 0.880, -0.400), v(0.085 * side, 0.755, -0.20), v(0.100 * side, 0.690, 0.02), v(0.104 * side, 0.560, 0.150), v(0.100 * side, 0.400, 0.185)], |_| 0.0165, 8, SATIN);
        f.pipe(&[v(0.036 * side, 0.800, -0.385), v(0.070 * side, 0.620, -0.300), v(0.088 * side, 0.430, -0.225), v(0.080 * side, 0.300, -0.120)], |_| 0.0145, 8, SATIN);
        f.pipe(&[v(0.095 * side, 0.715, -0.05), v(0.092 * side, 0.745, 0.22), v(0.082 * side, 0.775, 0.60)], |_| 0.013, 7, SATIN);
        let cover = |p: Vec2| v((0.122 - 0.5 * (p.x - 0.13).powi(2)) * side, p.y, p.x);
        f.blade([p2(-0.005, 0.755), p2(0.270, 0.770), p2(0.205, 0.635), p2(0.045, 0.585)], 0.18, (f.n(8, 4), f.n(6, 3)), cover, v(-0.05 * side, 0.0, 0.0), PAINT);
        f.panel([p2(0.035, 0.735), p2(0.215, 0.745), p2(0.180, 0.660), p2(0.070, 0.625)], 0.2, (4, 4), |p| cover(p) + v(0.003 * side, 0.0, 0.0), Skin(Cell::Mesh, [0.9; 3]));
        blinker(f, v(0.055 * side, 0.745, 0.770), v(0.130 * side, 0.745, 0.785), 1.0, SATIN);
    }
    // One long flat bench, a fold where the pillion's half begins, ending in a short upswept hoop.
    let hide = |k: f32| Skin(Cell::Vinyl, [0.075 * k, 0.060 * k, 0.050 * k]);
    shell(f, (-0.005, 0.660), (f.n(24, 9), f.n(24, 10)), &[(-0.005, 0.060), (0.06, 0.092), (0.17, 0.126), (0.33, 0.128), (0.50, 0.118), (0.60, 0.100), (0.660, 0.060)], &[(-0.005, 0.770), (0.30, 0.765), (0.660, 0.810)], &[(-0.005, 0.838), (0.07, 0.822), (0.18, 0.812), (0.28, 0.822), (0.34, 0.848), (0.50, 0.862), (0.660, 0.858)], 0.45, &|_, a| if a.sin() > 0.35 { hide(1.3) } else { hide(0.8) });
    if f.fine() {
        for z in [0.36, 0.41, 0.46, 0.51, 0.56] {
            f.pipe(&[v(-0.100, 0.848, z), v(-0.05, 0.860, z), v(0.0, 0.8625, z), v(0.05, 0.860, z), v(0.100, 0.848, z)], |_| 0.0022, 4, hide(0.5));
        }
    }
    f.pipe(&[v(-0.100, 0.775, 0.42), v(-0.108, 0.800, 0.60), v(-0.060, 0.832, 0.735), v(0.0, 0.838, 0.752), v(0.060, 0.832, 0.735), v(0.108, 0.800, 0.60), v(0.100, 0.775, 0.42)], |_| 0.0125, 8, SATIN);
    f.block(v(0.0, 0.800, 0.690), v(0.055, 0.022, 0.055), 0.015, SATIN);
    f.lens([p2(-0.052, 0.814), p2(0.052, 0.814), p2(0.046, 0.786), p2(-0.046, 0.786)], 0.6, (f.n(8, 4), f.n(5, 2)), |p| p.extend(0.750 - 2.0 * p.x * p.x), Vec3::Z, 0.010, Skin(Cell::Tail, [1.0; 3]));
    // The plate's long hanger, and the guard close over the tyre.
    let rear = |u: f32, t: f32| { let c = curve(&[v(0.0, 0.790, 0.68), v(0.0, 0.725, 0.800), v(0.0, 0.610, 0.880), v(0.0, 0.500, 0.905)], u); let s = 2.0 * t - 1.0; c + v(key(u, &[(0.0, 0.050), (0.5, 0.040), (0.75, 0.066), (1.0, 0.060)]) * s, 0.0, -0.022 * s * s) };
    f.sheet(f.n(10, 4), f.n(8, 4), rear, |_, _| PLASTIC);
    number(f, v(0.0, 0.590, 0.902), 0.20);
    mudguard(f, (0.308, 0.677), 0.335, (0.25, 1.9), 0.078, 0.03, &|_, _| PLASTIC);

    engine(f, GILT, true);
    tail_end(f, (0.308, 0.677), BLACK_CAST, Skin(Cell::Enamel, [0.09, 0.09, 0.09]));
    pegs(f, SATIN);
    // Exhaust: a brushed header down past the radiator, a chamber under the engine, a short upswept can.
    f.pipe(&[v(0.030, 0.610, -0.215), v(0.045, 0.575, -0.300), v(0.075, 0.430, -0.318), v(0.100, 0.290, -0.225), v(0.118, 0.245, -0.050), v(0.128, 0.265, 0.140), v(0.137, 0.322, 0.310), v(0.143, 0.350, 0.375)], |_| 0.0195, 10, SILVER);
    for (dy, dx, end) in [(0.0, 0.0, 0.790f32), (0.066, -0.010, 0.745)] {
        let can = |t: f32| v(lerp(0.140, 0.172, t) + dx, lerp(0.320, 0.470, t) + dy, lerp(0.330, end, t));
        f.sweep(&can, f.n(10, 4), &|t, a| p2(a.cos(), a.sin()) * key(t, &[(0.0, 0.020), (0.14, 0.036), (0.92, 0.038), (1.0, 0.030)]), 16, &|t, _| if t > 0.86 { SATIN } else { SILVER }, true);
        if f.fine() {
            f.set(can(1.0), Quat::from_rotation_y(FRAC_PI_2), |f| f.turned(&[(0.019, 0.006), (0.019, -0.006), (0.0, -0.005)], 12, |k| if k > 0 { GAP } else { CHROME }));
        }
    }
}

fn roadster_front(f: &mut Forge) {
    fork(f, GILT, 0.545);
    bars(f, &[v(0.0, 1.045, -0.385), v(0.080, 1.048, -0.385), v(0.170, 1.085, -0.365), v(0.270, 1.098, -0.330), v(0.395, 1.080, -0.270)], SATIN);
    for side in SIDES {
        blinker(f, v(0.10 * side, 0.800, -0.500), v(0.185 * side, 0.800, -0.510), -1.0, SATIN);
        f.block(v(0.040 * side, 1.018, -0.387), v(0.014, 0.028, 0.018), 0.006, BLACK_CAST);
        // Round mirrors at the bars' ends.
        f.pipe(&[v(0.398 * side, 1.080, -0.270), v(0.440 * side, 1.115, -0.285), v(0.455 * side, 1.150, -0.290)], |_| 0.006, 6, SATIN);
        f.set(v(0.465 * side, 1.168, -0.290), Quat::from_rotation_y(-0.2 * side), |f| {
            f.ball(v(0.0, 0.0, -0.004), v(0.046, 0.046, 0.013), SATIN);
            f.sheet(1, f.n(18, 8), |u, t| { let (s, c) = (t * TAU).sin_cos(); v(0.040 * u * c, 0.040 * u * s, 0.0105) }, |_, _| CHROME);
        });
    }
    // The round lamp in its black bowl between two short arms, its ring of daylight, a dial above.
    f.set(v(0.0, 0.892, -0.555), Quat::from_rotation_y(FRAC_PI_2), |f| {
        f.turned(&[(0.0, -0.085), (0.052, -0.076), (0.084, -0.036), (0.094, 0.010), (0.096, 0.036), (0.088, 0.044)], 32, |k| if k == 4 { CHROME } else { SATIN });
    });
    f.mapped(f.n(5, 2), f.n(28, 12), |u, t| { let (s, c) = (t * TAU).sin_cos(); v(0.089 * u * c, 0.892 + 0.089 * u * s, -0.598 - 0.016 * (1.0 - u * u)) }, |_, _| Skin(Cell::Round, [1.0; 3]), &|u, t| { let (s, c) = (t * TAU).sin_cos(); p2(0.5 + 0.48 * u * c, 0.5 - 0.48 * u * s) });
    for side in SIDES {
        f.pipe(&[v(0.098 * side, 0.890, leg(0.89)), v(0.092 * side, 0.892, -0.545)], |_| 0.012, 7, BLACK_CAST);
    }
    f.set(v(0.0, 1.035, -0.475), Quat::from_rotation_x(-0.65), |f| {
        f.block(Vec3::ZERO, v(0.070, 0.046, 0.014), 0.013, SATIN);
        f.panel([p2(-0.062, 0.038), p2(0.062, 0.038), p2(0.062, -0.038), p2(-0.062, -0.038)], 0.35, (3, 3), |p| p.extend(0.0155), Skin(Cell::Dial, [1.0; 3]));
    });
    mudguard(f, (0.297, -0.70), 0.322, (0.80, 2.45), 0.066, 0.040, &|_, _| SATIN);
    for side in SIDES {
        f.pipe(&[v(0.070 * side, 0.560, -0.560), v(0.096 * side, 0.500, leg(0.50))], |_| 0.012, 6, SATIN);
    }
}

// ---- The orange-framed naked ----

fn naked_front_wheel(f: &mut Forge) {
    cast_wheel(f, 0.297, 0.055, 10, ORANGE, None);
    disc(f, 0.150, -0.058);
}

fn naked_rear_wheel(f: &mut Forge) {
    cast_wheel(f, 0.308, 0.075, 10, ORANGE, None);
    sprocket(f);
}

const N_W: Keys = &[(-0.40, 0.070), (-0.35, 0.120), (-0.24, 0.150), (-0.12, 0.138), (-0.02, 0.100), (0.03, 0.082)];
const N_HI: Keys = &[(-0.40, 0.940), (-0.33, 0.985), (-0.22, 1.010), (-0.11, 0.985), (-0.02, 0.905), (0.03, 0.855)];
const N_LO: Keys = &[(-0.40, 0.830), (-0.20, 0.775), (0.03, 0.765)];

fn naked_body(f: &mut Forge) {
    // The tank stands high and falls steeply to the seat; blades carry its shoulders down past the radiator.
    shell(f, (-0.40, 0.03), (f.n(20, 8), f.n(26, 10)), N_W, N_LO, N_HI, 0.45, &|_, _| PAINT);
    f.set(v(0.0, 1.008, -0.245), Quat::from_rotation_z(FRAC_PI_2), |f| f.turned(&[(0.0, 0.010), (0.034, 0.009), (0.040, 0.003), (0.040, -0.006)], 20, |k| if k == 0 { SATIN } else { ALLOY }));
    for side in SIDES {
        let s = |x: f32, y: f32, z: f32| v(x * side, y, z);
        // The blade's skin: along the tank above, standing off the frame below and ahead.
        let onto = move |out: f32| move |p: Vec2| {
            let x = key(p.x, &[(-0.56, 0.150), (-0.42, 0.172), (-0.28, 0.172), (-0.12, 0.148), (0.02, 0.105)]) - 0.55 * (p.y - 0.86).max(0.0).powf(1.35) - 0.10 * (0.80 - p.y).max(0.0);
            v((x + out) * side, p.y, p.x)
        };
        let inward = v(-0.040 * side, 0.0, 0.0);
        f.blade([p2(-0.430, 0.935), p2(-0.120, 0.965), p2(-0.300, 0.740), p2(-0.555, 0.650)], 0.05, (f.n(12, 5), f.n(9, 4)), onto(0.004), inward, PAINT);
        f.blade([p2(-0.125, 0.955), p2(0.035, 0.830), p2(-0.030, 0.745), p2(-0.300, 0.735)], 0.05, (f.n(10, 4), f.n(7, 3)), onto(0.002), inward, SATIN);
        f.blade([p2(-0.300, 0.748), p2(-0.215, 0.738), p2(-0.330, 0.590), p2(-0.500, 0.640)], 0.08, (f.n(6, 3), f.n(5, 3)), onto(0.0), inward, SATIN);
        if f.fine() {
            // Stickers: a broad slash, thinner ones after it, and a clean patch for a name under the emblem.
            f.panel([p2(-0.445, 0.880), p2(-0.360, 0.895), p2(-0.430, 0.700), p2(-0.520, 0.672)], 0.02, (6, 8), onto(0.0065), ORANGE);
            f.panel([p2(-0.335, 0.900), p2(-0.312, 0.904), p2(-0.392, 0.708), p2(-0.414, 0.702)], 0.02, (2, 8), onto(0.0065), SATIN);
            f.panel([p2(-0.290, 0.908), p2(-0.250, 0.914), p2(-0.340, 0.722), p2(-0.374, 0.714)], 0.02, (3, 8), onto(0.0065), ORANGE);
        }
        f.emblem(onto(0.009)(p2(-0.200, 0.905)), Quat::from_rotation_y(FRAC_PI_2 * side) * Quat::from_rotation_x(-0.25), 0.024);

        // The trellis.
        let joints = [s(0.050, 0.880, -0.385), s(0.098, 0.700, -0.225), s(0.116, 0.690, -0.030), s(0.118, 0.640, 0.165), s(0.060, 0.760, -0.400), s(0.104, 0.545, -0.150), s(0.118, 0.510, 0.060), s(0.112, 0.395, 0.185)];
        for (a, b) in [(0, 1), (1, 2), (2, 3), (4, 1), (4, 5), (1, 5), (5, 2), (5, 6), (2, 6), (6, 3), (3, 7), (6, 7)] {
            f.pipe(&[joints[a], joints[b]], |_| if a + 1 == b || (a, b) == (4, 5) { 0.0155 } else { 0.0115 }, 9, ORANGE);
        }
        // Subframe and the dark tail's flank; a white blade under the pillion with a slash on it.
        f.pipe(&[s(0.108, 0.640, 0.165), s(0.090, 0.765, 0.40), s(0.055, 0.890, 0.74)], |_| 0.011, 7, SATIN);
        let tail = |out: f32| move |p: Vec2| s(key(p.x, &[(0.05, 0.118), (0.30, 0.122), (0.60, 0.092), (0.86, 0.040)]) + out, p.y, p.x);
        f.blade([p2(0.030, 0.815), p2(0.330, 0.860), p2(0.300, 0.745), p2(0.070, 0.690)], 0.10, (f.n(8, 4), f.n(5, 3)), tail(0.0), v(-0.05 * side, 0.0, 0.0), SATIN);
        f.blade([p2(0.300, 0.862), p2(0.830, 0.955), p2(0.790, 0.915), p2(0.300, 0.780)], 0.06, (f.n(10, 4), f.n(5, 3)), tail(0.002), v(-0.03 * side, 0.0, 0.0), PAINT);
        if f.fine() {
            f.panel([p2(0.440, 0.868), p2(0.620, 0.900), p2(0.600, 0.878), p2(0.430, 0.838)], 0.02, (5, 2), tail(0.0045), ORANGE);
        }
        blinker(f, s(0.045, 0.800, 0.880), s(0.110, 0.795, 0.900), 1.0, SATIN);
    }
    // Two seats: the rider's low hollow, the pillion's perched behind it.
    shell(f, (-0.060, 0.385), (f.n(18, 7), f.n(24, 10)), &[(-0.060, 0.060), (0.04, 0.095), (0.18, 0.138), (0.30, 0.134), (0.385, 0.100)], &[(-0.060, 0.790), (0.385, 0.830)], &[(-0.060, 0.905), (0.05, 0.850), (0.17, 0.834), (0.27, 0.850), (0.350, 0.905), (0.385, 0.915)], 0.42, &|_, a| if a.sin() > 0.35 { Skin(Cell::Vinyl, [0.075, 0.072, 0.07]) } else { VINYL });
    shell(f, (0.355, 0.780), (f.n(14, 6), f.n(22, 10)), &[(0.355, 0.085), (0.43, 0.112), (0.58, 0.098), (0.70, 0.070), (0.780, 0.040)], &[(0.355, 0.840), (0.780, 0.930)], &[(0.355, 0.905), (0.42, 0.932), (0.60, 0.955), (0.780, 0.965)], 0.42, &|_, a| if a.sin() > 0.35 { Skin(Cell::Vinyl, [0.075, 0.072, 0.07]) } else { VINYL });
    shell(f, (0.60, 0.870), (f.n(8, 4), f.n(14, 8)), &[(0.60, 0.080), (0.80, 0.050), (0.870, 0.036)], &[(0.60, 0.845), (0.870, 0.905)], &[(0.60, 0.925), (0.870, 0.952)], 0.4, &|_, _| SATIN);
    f.lens([p2(-0.034, 0.948), p2(0.034, 0.948), p2(0.030, 0.912), p2(-0.030, 0.912)], 0.3, (f.n(6, 3), f.n(4, 2)), |p| p.extend(0.873), Vec3::Z, 0.010, Skin(Cell::Tail, [1.0; 3]));
    // The plate far back on its slim hanger, the hugger over the tyre.
    f.pipe(&[v(0.0, 0.880, 0.800), v(0.0, 0.780, 0.905), v(0.0, 0.690, 0.965)], |_| 0.019, 7, SATIN);
    f.block_r(v(0.0, 0.690, 0.958), v(0.070, 0.030, 0.008), 0.004, Quat::from_rotation_x(-0.45), SATIN);
    number(f, v(0.0, 0.615, 1.000), 0.42);
    mudguard(f, (0.308, 0.660), 0.330, (0.35, 2.35), 0.080, 0.035, &|_, _| PLASTIC);

    engine(f, ORANGE, false);
    tail_end(f, (0.308, 0.660), Skin(Cell::Cast, [0.17, 0.17, 0.18]), Skin(Cell::Enamel, [0.84, 0.84, 0.82]));
    pegs(f, SILVER);
    // The header curls into a box under the engine, behind an angular belly pan with a slash of colour.
    f.pipe(&[v(0.030, 0.600, -0.215), v(0.040, 0.560, -0.295), v(0.055, 0.420, -0.310), v(0.045, 0.280, -0.200)], |_| 0.0195, 9, Skin(Cell::Cast, [0.34, 0.30, 0.26]));
    f.block(v(0.0, 0.225, 0.130), v(0.105, 0.045, 0.135), 0.025, BLACK_CAST);
    f.set(v(0.108, 0.240, 0.235), Quat::from_rotation_y(-0.35), |f| f.turned(&[(0.030, -0.03), (0.026, 0.020), (0.020, 0.020), (0.018, -0.01), (0.0, -0.01)], 14, |k| if k > 1 { GAP } else { SILVER }));
    for side in SIDES {
        let pan = |out: f32| move |p: Vec2| v((key(p.x, &[(-0.32, 0.072), (-0.18, 0.112), (0.05, 0.122)]) + out) * side, p.y, p.x);
        f.blade([p2(-0.345, 0.430), p2(-0.185, 0.345), p2(0.030, 0.215), p2(-0.215, 0.195)], 0.06, (f.n(8, 4), f.n(5, 3)), pan(0.0), v(-0.07 * side, 0.0, 0.0), SATIN);
        if f.fine() {
            f.panel([p2(-0.215, 0.275), p2(-0.120, 0.265), p2(-0.030, 0.215), p2(-0.205, 0.212)], 0.04, (5, 3), pan(0.003), ORANGE);
        }
    }
}

fn naked_front(f: &mut Forge) {
    fork(f, BLACK_CAST, 0.545);
    bars(f, &[v(0.0, 1.050, -0.390), v(0.080, 1.053, -0.390), v(0.170, 1.095, -0.372), v(0.270, 1.108, -0.340), v(0.395, 1.094, -0.285)], SATIN);
    for side in SIDES {
        blinker(f, v(0.09 * side, 0.835, -0.520), v(0.170 * side, 0.835, -0.530), -1.0, SATIN);
        f.block(v(0.040 * side, 1.022, -0.392), v(0.014, 0.028, 0.018), 0.006, SILVER);
        mirror(f, side, [v(0.215 * side, 1.112, -0.355), v(0.240 * side, 1.175, -0.365), v(0.285 * side, 1.225, -0.370), v(0.310 * side, 1.240, -0.365)], v(0.350 * side, 1.256, -0.362), v(0.072, 0.036, 0.018));
    }
    // The mask: a shield, broad at the brow and pointed at the chin, the lamp filling its middle.
    let mask = |x: f32, y: f32| {
        let w = key(y, &[(0.735, 0.034), (0.79, 0.074), (0.87, 0.112), (0.945, 0.126), (1.01, 0.092), (1.065, 0.060)]);
        let front = key(y, &[(0.735, -0.590), (0.80, -0.628), (0.88, -0.640), (0.95, -0.618), (1.01, -0.572), (1.065, -0.530)]);
        v(w * x, y, front + 0.085 * x.abs().powf(1.6))
    };
    f.sheet(f.n(16, 7), f.n(16, 8), |u, t| mask(lerp(-1.0, 1.0, t), lerp(0.735, 1.065, u)), |u, _| if u > 0.76 { SATIN } else { PAINT });
    for side in SIDES {
        f.sheet(f.n(14, 6), 2, |u, t| { let y = lerp(0.735, 1.040, u); let m = mask(side, y); m.lerp(v(m.x * 0.85, y, -0.480), t) }, |_, _| SATIN);
    }
    f.panel([p2(-0.80, 0.950), p2(0.80, 0.950), p2(0.70, 0.785), p2(-0.70, 0.785)], 0.25, (f.n(12, 6), f.n(10, 5)), |p| mask(p.x, p.y) - v(0.0, 0.0, 0.002), SATIN);
    f.lens([p2(-0.70, 0.940), p2(0.70, 0.940), p2(0.58, 0.800), p2(-0.58, 0.800)], 0.25, (f.n(12, 6), f.n(10, 5)), |p| mask(p.x, p.y) - v(0.0, 0.0, 0.004), -Vec3::Z, 0.008, Skin(Cell::Head, [1.0; 3]));
    f.set(v(0.0, 1.050, -0.480), Quat::from_rotation_x(-0.70), |f| {
        f.block(Vec3::ZERO, v(0.072, 0.042, 0.014), 0.012, SATIN);
        f.panel([p2(-0.064, 0.034), p2(0.064, 0.034), p2(0.064, -0.034), p2(-0.064, -0.034)], 0.15, (3, 3), |p| p.extend(0.0155), Skin(Cell::Dial, [1.0; 3]));
    });
    mudguard(f, (0.297, -0.70), 0.322, (0.78, 2.45), 0.066, 0.045, &|_, _| SATIN);
    for side in SIDES {
        let guard = |p: Vec2| v(0.074 * side, p.y, p.x);
        f.blade([p2(-0.700, 0.600), p2(-0.555, 0.585), p2(-0.560, 0.430), p2(-0.625, 0.430)], 0.12, (4, 4), guard, v(-0.010 * side, 0.0, 0.0), SATIN);
        f.pipe(&[v(0.070 * side, 0.520, -0.585), v(0.096 * side, 0.500, leg(0.50))], |_| 0.012, 6, SATIN);
    }
}
