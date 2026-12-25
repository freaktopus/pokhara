//! The big ones and the rare ones: a city bus, a tipper with painted boards, and two low cars worth turning round
//! for, a rear-engined coupe and a long-nosed grand tourer. Proportions from life; our emblem where a badge would sit.

use std::f32::consts::{FRAC_PI_2, PI};

use bevy::math::{Quat, Vec2, Vec3};

use super::electric::turbine;
use super::forge::*;
use super::four::{Car, Hull, door_mirror, handle, plate, pressed, round_lamp, window};
use super::paint::Cell;
use super::two::{GAP, Keys, SIDES, ease};

pub const CITY_BUS: Car = Car { body: city_bus, wheels: &[(-1.03, -2.50, 0.46), (1.03, -2.50, 0.46), (-1.03, 2.20, 0.46), (1.03, 2.20, 0.46)], wheel: |f| pressed(f, 0.46, 0.265, 0.13, 24, Skin(Cell::Alloy, [0.66, 0.67, 0.68])) };
pub const TIPPER: Car = Car { body: tipper, wheels: &[(-0.99, -1.95, 0.50), (0.99, -1.95, 0.50), (-0.97, 1.60, 0.50), (0.97, 1.60, 0.50)], wheel: |f| pressed(f, 0.50, 0.270, 0.155, 24, Skin(Cell::Enamel, [0.80, 0.55, 0.08])) };
pub const COUPE: Car = Car { body: |f| low(f, &REAR_ENGINED), wheels: &[(-0.785, -1.25, 0.345), (0.785, -1.25, 0.345), (-0.785, 1.20, 0.345), (0.785, 1.20, 0.345)], wheel: |f| turbine(f, 0.345, 0.262, 0.118, 10, 0.0) };
pub const TOURER: Car = Car { body: |f| f.set(v(0.0, 0.0, 0.35), Quat::IDENTITY, |f| low(f, &LONG_NOSED)), wheels: &[(-0.80, -1.50, 0.352), (0.80, -1.50, 0.352), (-0.80, 1.28, 0.352), (0.80, 1.28, 0.352)], wheel: |f| turbine(f, 0.352, 0.270, 0.120, 7, 0.22) };

const fn p(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

// ---- The low cars ----

struct Low<'a> {
    tub: Hull<'a>,
    cabin: Hull<'a>,
    /// Where the sides end and the bonnet, the haunches and the glasshouse begin, by z.
    shoulder: Keys<'a>,
    /// The height of the bonnet's front edge, the windscreen's foot, the roof.
    brow: f32,
    foot: f32,
    roof: f32,
    /// How far the bonnet dips (below 0) or swells between the wings.
    crown: f32,
    axles: [f32; 2],
    r: f32,
    /// The side window: front low, front high, rear high, rear low.
    glass: [Vec2; 4],
    /// Windscreen and rear window: half-width and height, top then bottom.
    screen: [Vec2; 2],
    rear: [Vec2; 2],
    /// The red bar's height across the tail.
    bar: f32,
    /// The engine sits behind: round lamps, no grille, slats under the rear window.
    behind: bool,
}

const REAR_ENGINED: Low = Low {
    tub: Hull {
        w: &[(0.16, 0.800), (0.26, 0.870), (0.45, 0.915), (0.62, 0.925), (0.75, 0.905), (0.88, 0.845)],
        front: &[(0.16, -2.05), (0.26, -2.200), (0.42, -2.262), (0.55, -2.240), (0.66, -2.140), (0.76, -1.950), (0.88, -1.70)],
        rear: &[(0.16, 2.02), (0.30, 2.170), (0.48, 2.250), (0.66, 2.245), (0.78, 2.190), (0.90, 2.080)],
        square: [4.4, 3.8],
    },
    cabin: Hull {
        w: &[(0.72, 0.800), (0.80, 0.785), (0.92, 0.735), (1.08, 0.655), (1.20, 0.575), (1.26, 0.505), (1.290, 0.410)],
        front: &[(0.72, -1.05), (0.84, -0.86), (1.20, -0.30), (1.26, -0.16), (1.290, -0.02)],
        rear: &[(0.72, 2.05), (0.84, 1.860), (0.95, 1.620), (1.08, 1.280), (1.20, 0.860), (1.26, 0.520), (1.290, 0.22)],
        square: [4.0, 3.0],
    },
    shoulder: &[(-2.2, 0.600), (-1.9, 0.715), (-1.55, 0.790), (-1.2, 0.815), (-0.7, 0.800), (0.0, 0.795), (0.6, 0.815), (1.2, 0.858), (1.7, 0.850), (2.2, 0.800)],
    brow: 0.60,
    foot: -0.86,
    roof: 1.288,
    crown: -0.040,
    axles: [-1.25, 1.20],
    r: 0.345,
    glass: [p(-0.740, 0.850), p(-0.150, 1.205), p(0.560, 1.185), p(1.200, 0.945)],
    screen: [p(0.520, 1.240), p(0.700, 0.845)],
    rear: [p(0.440, 1.215), p(0.560, 0.985)],
    bar: 0.695,
    behind: true,
};

const LONG_NOSED: Low = Low {
    tub: Hull {
        w: &[(0.16, 0.820), (0.28, 0.900), (0.48, 0.955), (0.64, 0.965), (0.78, 0.940), (0.93, 0.870)],
        front: &[(0.16, -2.51), (0.28, -2.670), (0.44, -2.735), (0.58, -2.725), (0.70, -2.640), (0.80, -2.450), (0.93, -2.18)],
        rear: &[(0.16, 1.67), (0.30, 1.850), (0.50, 1.940), (0.70, 1.950), (0.84, 1.900), (0.95, 1.760)],
        square: [4.4, 3.8],
    },
    cabin: Hull {
        w: &[(0.76, 0.820), (0.86, 0.800), (0.98, 0.740), (1.12, 0.660), (1.22, 0.590), (1.275, 0.500), (1.300, 0.400)],
        front: &[(0.76, -1.10), (0.90, -0.900), (1.22, -0.310), (1.275, -0.180), (1.300, -0.05)],
        rear: &[(0.76, 1.80), (0.90, 1.620), (1.00, 1.420), (1.12, 1.100), (1.22, 0.720), (1.275, 0.430), (1.300, 0.20)],
        square: [4.0, 3.0],
    },
    shoulder: &[(-2.7, 0.660), (-2.45, 0.745), (-2.1, 0.830), (-1.75, 0.868), (-0.95, 0.862), (-0.15, 0.848), (0.55, 0.882), (1.05, 0.915), (1.55, 0.905), (1.95, 0.865)],
    brow: 0.68,
    foot: -0.90,
    roof: 1.298,
    crown: 0.030,
    axles: [-1.85, 0.93],
    r: 0.352,
    glass: [p(-0.760, 0.905), p(-0.160, 1.215), p(0.420, 1.200), p(0.980, 0.995)],
    screen: [p(0.520, 1.250), p(0.715, 0.905)],
    rear: [p(0.440, 1.225), p(0.560, 1.010)],
    bar: 0.765,
    behind: false,
};

fn low(f: &mut Forge, s: &Low) {
    let (tub, cabin) = (&s.tub, &s.cabin);
    let shoulder = |z: f32| key(z, s.shoulder);
    let arch = s.r + 0.032;
    let (nose, back) = (tub.front[2].1, tub.rear[2].1);
    let sill = |z: f32| key(z, &[(nose, 0.20), (nose + 0.4, 0.165), (back - 0.4, 0.165), (back, 0.22)]);
    tub.wall(f, (f.n(110, 28), f.n(24, 7)), &sill, &shoulder, (&s.axles, s.r, arch), &|_, y, _| if y < 0.215 { SATIN } else { PAINT });
    cabin.wall(f, (f.n(76, 20), f.n(16, 5)), &|z| shoulder(z) - 0.03, &|_| s.roof, (&[], 0.0, 0.0), &|_, _, _| PAINT);
    cabin.lid(f, (f.n(16, 5), f.n(12, 4)), s.roof, 0.012, PAINT);
    f.sheet(2, 1, |u, t| v(lerp(-0.62, 0.62, t), 0.175, lerp(nose + 0.5, back - 0.5, u)), |_, _| GAP);

    let mid = (sill(0.0) + shoulder(0.0)) / 2.0;
    let high = (shoulder(0.0) - 0.03 + s.roof) / 2.0;
    // The haunches: from the sides' top in to the glasshouse, and round behind it over the tail.
    let deck = |side: f32, u: f32, t: f32, out: f32| {
        let (a, b) = (tub.turn_at(s.foot, shoulder(s.foot)), cabin.turn_at(s.foot + 0.05, shoulder(s.foot)));
        let (a, b) = (lerp(a, FRAC_PI_2, u), lerp(b, FRAC_PI_2, u));
        // Edge to edge with the two walls (`Hull::wall` takes its heights at mid-height too).
        let (o, i) = (tub.corner(side, a, shoulder(tub.at(a, mid).z), 0.0), cabin.corner(side, b, shoulder(cabin.at(b, high).z) - 0.012, 0.0));
        o.lerp(i, t) + v(0.0, 0.022 * (PI * t).sin() + out, 0.0)
    };
    for side in SIDES {
        f.sheet(f.n(40, 12), f.n(5, 2), |u, t| deck(side, u, t, 0.0), |_, _| PAINT);
    }
    // The bonnet between the wings.
    let e = 0.66;
    let edge = |side: f32, turn: f32| tub.corner(side, turn, shoulder(tub.at(turn, mid).z), 0.0);
    let end = tub.turn_at(s.foot, shoulder(s.foot));
    let front = |t: f32| { let k = lerp(-e, e, t); edge(if k < 0.0 { -1.0 } else { 1.0 }, -FRAC_PI_2 + k.abs()) };
    let foot = |t: f32| v(lerp(-1.0, 1.0, t) * tub.side(1.0, s.foot, shoulder(s.foot), 0.0).x, shoulder(s.foot), s.foot);
    let left = |u: f32| edge(-1.0, lerp(-FRAC_PI_2 + e, end, u));
    let right = |u: f32| edge(1.0, lerp(-FRAC_PI_2 + e, end, u));
    let crown = |u: f32, t: f32| { let k = (2.0 * t - 1.0).abs(); v(0.0, s.crown * (1.0 - ease(0.45, 0.85, k)) * ease(0.0, 0.35, u) * (1.0 - ease(0.8, 1.0, u)) + 0.014 * (1.0 - k.powi(3)), 0.0) };
    f.patch((f.n(22, 7), f.n(24, 9)), &front, &foot, &left, &right, &crown, PAINT);
    if f.fine() {
        let lid = patch(&front, &foot, &left, &right, &crown);
        let onto = |q: Vec2| lid(q.x, q.y) + v(0.0, 0.0025, 0.0);
        f.line(&[p(0.97, 0.20), p(0.5, 0.205), p(0.10, 0.27), p(0.05, 0.5), p(0.10, 0.73), p(0.5, 0.795), p(0.97, 0.80)], 0.006, true, onto, GAP);
        f.panel([p(0.955, 0.16), p(0.955, 0.84), p(0.995, 0.86), p(0.995, 0.14)], 0.0, (2, 14), onto, SATIN); // the scuttle under the screen
    }

    let face = |out: f32| move |q: Vec2| tub.face(-1.0, q.x, q.y, out);
    let tail = |out: f32| move |q: Vec2| tub.face(1.0, q.x, q.y, out);
    f.emblem(tub.face(-1.0, 0.0, s.brow - 0.030, 0.005), Quat::from_rotation_y(PI) * Quat::from_rotation_x(-0.6), 0.034);
    if s.behind {
        // No grille: three low mouths.
        for (x, half) in [(0.0, 0.34), (0.61, 0.17), (-0.61, 0.17)] {
            f.panel([p(x - half, 0.375), p(x + half, 0.375), p(x + half * 0.92, 0.245), p(x - half * 0.92, 0.245)], 0.18, (f.n(12, 4), f.n(5, 2)), face(0.004), SATIN);
            f.panel([p(x - half + 0.015, 0.362), p(x + half - 0.015, 0.362), p(x + half * 0.92 - 0.015, 0.258), p(x - half * 0.92 + 0.015, 0.258)], 0.18, (f.n(12, 4), f.n(5, 2)), face(0.007), Skin(Cell::Mesh, [0.8; 3]));
        }
    } else {
        // A wide oval mouth of bright bars, a slot below it.
        let q = |g: f32| [p(-0.47 - g, 0.575 + g), p(0.47 + g, 0.575 + g), p(0.40 + g, 0.330 - g), p(-0.40 - g, 0.330 - g)];
        f.panel(q(0.012), 0.45, (f.n(20, 6), f.n(8, 3)), face(0.004), CHROME);
        f.panel(q(0.0), 0.45, (f.n(20, 6), f.n(8, 3)), face(0.008), GAP);
        for k in 0..if f.fine() { 6 } else { 0 } {
            let y = lerp(0.365, 0.545, k as f32 / 5.0);
            let w = 0.415 * (1.0 - ((y - 0.455) / 0.19).powi(2) * 0.35);
            let bar: Vec<Vec3> = (0..=8).map(|k| tub.face(-1.0, lerp(-w, w, k as f32 / 8.0), y, 0.012)).collect();
            f.pipe(&bar, |_| 0.0055, 5, CHROME);
        }
        f.panel([p(-0.62, 0.262), p(0.62, 0.262), p(0.56, 0.205), p(-0.56, 0.205)], 0.2, (f.n(20, 6), 2), face(0.005), SATIN);
    }
    plate(f, tub.face(-1.0, 0.0, if s.behind { 0.440 } else { 0.350 }, 0.024), -1.0, Cell::CarPlate);

    for side in SIDES {
        let onto = |out: f32| move |q: Vec2| tub.corner(side, q.x, q.y, out);
        if s.behind {
            let ring = |g: f32| [p(-1.105 - g, 0.705 + g * 0.5), p(-0.830 + g, 0.715 + g * 0.5), p(-0.830 + g, 0.545 - g * 0.5), p(-1.105 - g, 0.535 - g * 0.5)];
            f.panel(ring(0.016), 1.0, (f.n(12, 5), f.n(12, 5)), onto(0.003), SATIN);
            f.lens(ring(0.0), 1.0, (f.n(12, 5), f.n(12, 5)), onto(0.006), v(0.25 * side, 0.35, -0.9), 0.030, Skin(Cell::Round, [1.0; 3]));
            f.panel([p(-1.12, 0.442), p(-0.80, 0.448), p(-0.80, 0.428), p(-1.12, 0.420)], 0.1, (f.n(8, 3), 1), onto(0.006), Skin(Cell::Strip, [1.0; 3]));
        } else {
            let q = |g: f32| [p(-1.13 - g, 0.700 + g * 0.5), p(-0.66 + g, 0.765 + g * 0.5), p(-0.74 + g, 0.665 - g * 0.5), p(-1.08 - g, 0.625 - g * 0.5)];
            f.panel(q(0.012), 0.25, (f.n(12, 5), f.n(6, 3)), onto(0.003), SATIN);
            f.lens(q(0.0), 0.25, (f.n(12, 5), f.n(6, 3)), onto(0.006), v(0.3 * side, 0.3, -0.8), 0.010, Skin(Cell::Head, [0.95; 3]));
        }

        // One long side window, bright along the waist.
        let glass = |out: f32| move |q: Vec2| cabin.side(side, q.x, q.y, out);
        let [a, b, c, d] = s.glass;
        f.panel([a, d, c, b], 0.10, (f.n(26, 8), f.n(8, 3)), glass(0.0025), SATIN);
        let m = 0.36;
        let on = |z: f32, t: f32| { let lo = lerp(a.y, d.y, (z - a.x) / (d.x - a.x)) + 0.014; lerp(lo, lerp(b.y, c.y, ((z - b.x) / (c.x - b.x)).clamp(0.0, 1.0)) - 0.016, t) };
        f.panel([p(a.x + 0.11, on(a.x + 0.11, 0.0)), p(m, on(m, 0.0)), p(m, on(m, 1.0)), p(b.x + 0.03, on(b.x, 1.0))], 0.06, (f.n(14, 4), f.n(7, 2)), glass(0.006), Skin(Cell::SideGlass, [1.0; 3]));
        f.panel([p(m + 0.045, on(m, 0.0)), p(d.x - 0.09, d.y + 0.016), p(c.x - 0.02, c.y - 0.018), p(m + 0.035, on(m, 1.0))], 0.12, (f.n(10, 3), f.n(7, 2)), glass(0.006), GLASS);
        let body = |out: f32| move |q: Vec2| tub.side(side, q.x, q.y, out);
        if f.fine() {
            f.line(&[a, a.lerp(d, 0.5) - p(0.0, 0.004), d], 0.009, true, glass(0.007), if s.behind { SATIN } else { CHROME });
            let (z0, z1) = (a.x - 0.02, m + 0.06);
            f.line(&[p(z0, shoulder(z0) - 0.004), p(z0 - 0.02, 0.60), p(z0 + 0.03, 0.26), p(z0 + 0.10, 0.235), p(z1 - 0.12, 0.235), p(z1 - 0.02, 0.30), p(z1 + 0.05, 0.60), p(z1 + 0.03, shoulder(z1) - 0.004)], 0.007, true, body(0.0025), GAP);
            handle(f, tub.side(side, z1 - 0.16, 0.700, 0.0), side, PAINT);
            if side > 0.0 {
                f.panel([p(s.axles[0] + 0.10, 0.775), p(s.axles[0] + 0.22, 0.775), p(s.axles[0] + 0.22, 0.745), p(s.axles[0] + 0.10, 0.745)], 0.4, (3, 2), body(0.004), PAINT);
            }
            if !s.behind {
                // The breather behind the front wheel.
                f.panel([p(s.axles[0] + arch + 0.10, 0.640), p(s.axles[0] + arch + 0.36, 0.620), p(s.axles[0] + arch + 0.33, 0.585), p(s.axles[0] + arch + 0.10, 0.560)], 0.1, (6, 3), body(0.004), GAP);
                f.line(&[p(s.axles[0] + arch + 0.10, 0.602), p(s.axles[0] + arch + 0.38, 0.604)], 0.012, false, body(0.010), CHROME);
            }
        }
        f.panel([p(s.axles[0] + arch + 0.05, 0.255), p(s.axles[1] - arch - 0.05, 0.255), p(s.axles[1] - arch - 0.05, 0.185), p(s.axles[0] + arch + 0.05, 0.185)], 0.05, (f.n(12, 4), 2), body(0.014), SATIN);
        door_mirror(f, side, v(tub.side(1.0, a.x + 0.08, shoulder(a.x), 0.0).x - 0.07, a.y - 0.012, a.x + 0.12), 0.130, v(0.090, 0.052, 0.065), PAINT);

        // The tail lamp's end round the corner, and what looks out from under the bumper.
        let y = s.bar;
        f.lens([p(0.86, y + 0.026), p(1.22, y + 0.020), p(1.20, y - 0.018), p(0.86, y - 0.036)], 0.15, (f.n(10, 4), f.n(4, 2)), onto(0.006), v(0.4 * side, 0.0, 0.8), 0.008, Skin(Cell::Tail, [1.0; 3]));
        f.set(tub.face(1.0, 0.47 * side, 0.285, -0.05), Quat::from_rotation_y(-FRAC_PI_2), |f| f.turned(&[(0.040, -0.02), (0.050, 0.0), (0.050, 0.085), (0.043, 0.088), (0.040, 0.02), (0.0, 0.0)], 18, |k| if k < 3 { CHROME } else { GAP }));
    }
    // The bar across the tail, plate, dark valance.
    let y = s.bar;
    f.panel([p(-0.74, y + 0.030), p(0.74, y + 0.030), p(0.74, y - 0.038), p(-0.74, y - 0.038)], 0.05, (f.n(26, 7), 2), tail(0.003), SATIN);
    f.lens([p(-0.74, y + 0.012), p(0.74, y + 0.012), p(0.74, y - 0.014), p(-0.74, y - 0.014)], 0.02, (f.n(26, 7), 2), tail(0.007), Vec3::Z, 0.004, Skin(Cell::Tail, [1.0; 3]));
    plate(f, tub.face(1.0, 0.0, 0.505, 0.012), 1.0, Cell::CarPlate);
    f.panel([p(0.66, 0.365), p(-0.66, 0.365), p(-0.58, 0.225), p(0.58, 0.225)], 0.10, (f.n(18, 5), f.n(5, 2)), tail(0.004), SATIN);
    f.emblem(tub.face(1.0, 0.0, y - 0.085, 0.005), Quat::IDENTITY, 0.030);

    // Glass front and back.
    let screen = |out: f32| move |q: Vec2| cabin.face(-1.0, q.x, q.y, out);
    let [t, b] = s.screen;
    f.panel([p(-t.x, t.y), t, b, p(-b.x, b.y)], 0.06, (f.n(20, 6), f.n(8, 3)), screen(0.003), SATIN);
    let (t2, b2) = (t - p(0.030, 0.016), b - p(0.040, -0.030));
    f.panel([p(-t2.x, t2.y), t2, b2, p(-b2.x, b2.y)], 0.08, (f.n(20, 6), f.n(8, 3)), screen(0.007), Skin(Cell::Windscreen, [1.0; 3]));
    let gate = |q: Vec2, out: f32| cabin.face(1.0, q.x, q.y, out);
    let [t, b] = s.rear;
    window(f, [t, p(-t.x, t.y), p(-b.x, b.y), b], (16, 8), &gate, Cell::RearWindow);
    if f.fine() {
        for (x, tip) in [(-0.50, 0.02), (0.02, 0.52)] {
            let on = |k: f32| screen(0.018)(p(lerp(x, tip, k), b2.y + lerp(-0.012, 0.030, k)));
            f.pipe(&[on(0.0), on(0.5), on(1.0)], |t| lerp(0.008, 0.005, t), 6, SATIN);
        }
        if s.behind {
            f.panel([p(-0.50, 0.950), p(0.50, 0.950), p(0.54, 0.885), p(-0.54, 0.885)], 0.1, (16, 4), |q| gate(q, 0.004), Skin(Cell::Slots, [0.7; 3]));
        }
    }
}

// ---- City bus ----

const COACH: Hull = Hull {
    w: &[(0.32, 1.140), (0.50, 1.200), (1.00, 1.225), (1.60, 1.225), (2.60, 1.190), (2.88, 1.130), (3.00, 1.030), (3.05, 0.92)],
    front: &[(0.32, -4.42), (0.55, -4.500), (1.00, -4.520), (2.60, -4.430), (2.92, -4.350), (3.05, -4.22)],
    rear: &[(0.32, 4.42), (0.55, 4.500), (2.70, 4.460), (2.92, 4.390), (3.05, 4.27)],
    square: [11.0, 14.0],
};

fn city_bus(f: &mut Forge) {
    let axles = [-2.50, 2.20];
    let stripe = Skin(Cell::Stripe, [1.0; 3]);
    COACH.wall(f, (f.n(104, 30), f.n(28, 10)), &|z| key(z, &[(-4.5, 0.40), (-4.0, 0.35), (4.0, 0.35), (4.5, 0.42)]), &|_| 3.048, (&axles, 0.46, 0.555), &|_, y, _| if y < 0.52 { PLASTIC } else if y < 0.74 { stripe } else { PAINT });
    COACH.lid(f, (f.n(18, 5), f.n(12, 4)), 3.048, 0.040, Skin(Cell::Enamel, [0.88, 0.88, 0.86]));
    f.sheet(2, 1, |u, t| v(lerp(-0.85, 0.85, t), 0.36, lerp(-4.3, 4.3, u)), |_, _| GAP);
    // The cooling pod and two hatches on the roof.
    f.block(v(0.0, 3.13, 0.9), v(0.72, 0.085, 1.05), 0.06, Skin(Cell::Enamel, [0.80, 0.81, 0.81]));
    f.block(v(0.0, 3.095, -2.4), v(0.34, 0.030, 0.34), 0.02, SATIN);

    let nose = |out: f32| move |q: Vec2| COACH.face(-1.0, q.x, q.y, out);
    // One great sheet of glass, the route in lights at its top.
    f.panel([p(-1.10, 2.900), p(1.10, 2.900), p(1.165, 1.180), p(-1.165, 1.180)], 0.06, (f.n(24, 8), f.n(12, 4)), nose(0.005), SATIN);
    f.panel([p(-1.03, 2.560), p(1.03, 2.560), p(1.09, 1.250), p(-1.09, 1.250)], 0.05, (f.n(24, 8), f.n(10, 3)), nose(0.010), Skin(Cell::Windscreen, [1.0; 3]));
    f.mapped(f.n(12, 4), 2, |u, t| nose(0.012)(p(lerp(0.66, -0.66, u), lerp(2.835, 2.625, t))), |_, _| Skin(Cell::Route, [1.0; 3]), &|u, t| p2(u, t));
    f.panel([p(-0.42, 1.080), p(0.42, 1.080), p(0.40, 0.985), p(-0.40, 0.985)], 0.2, (f.n(12, 4), 2), nose(0.006), SATIN);
    f.emblem(COACH.face(-1.0, 0.0, 1.032, 0.014), Quat::from_rotation_y(PI), 0.062);
    f.panel([p(-0.70, 0.620), p(0.70, 0.620), p(0.66, 0.480), p(-0.66, 0.480)], 0.12, (f.n(14, 5), 2), nose(0.006), Skin(Cell::Slots, [0.8; 3]));
    plate(f, COACH.face(-1.0, 0.0, 0.720, 0.012), -1.0, Cell::CabPlate);
    for side in SIDES {
        let q = |g: f32| [p((0.60 - g) * side, 0.930 + g), p((1.10 + g) * side, 0.985 + g), p((1.10 + g) * side, 0.780 - g), p((0.66 - g) * side, 0.780 - g)];
        f.panel(q(0.018), 0.25, (f.n(10, 4), f.n(6, 3)), nose(0.005), SATIN);
        f.lens(q(0.0), 0.25, (f.n(10, 4), f.n(6, 3)), nose(0.009), -Vec3::Z, 0.018, Skin(Cell::Head, [1.0; 3]));
        if f.fine() {
            let on = |k: f32| nose(0.030)(p(lerp(0.08, 0.86, k) * side, lerp(1.215, 1.330, k)));
            f.pipe(&[on(0.0), on(0.5), on(1.0)], |t| lerp(0.014, 0.008, t), 6, SATIN);
        }

        // Windows in one dark band from end to end; two doors on the kerb side.
        let wall = |out: f32| move |q: Vec2| COACH.side(side, q.x, q.y, out);
        f.panel([p(-4.20, 1.560), p(4.22, 1.560), p(4.18, 2.660), p(-4.14, 2.660)], 0.03, (f.n(30, 9), f.n(9, 3)), wall(0.004), SATIN);
        let doors: &[(f32, f32)] = if side < 0.0 { &[(-4.10, -3.16), (0.02, 1.18)] } else { &[] };
        let panes: &[(f32, f32)] = if side < 0.0 { &[(-3.08, -1.58), (-1.50, -0.06), (1.26, 2.66), (2.74, 4.12)] } else { &[(-4.04, -3.12), (-3.04, -1.64), (-1.56, -0.16), (-0.08, 1.30), (1.38, 2.72), (2.80, 4.12)] };
        for (k, &(a, b)) in panes.iter().enumerate() {
            f.mapped(f.n(5, 1), f.n(6, 2), |u, t| wall(0.009)(p(lerp(a, b, u), lerp(2.610, 1.600, t))), |_, _| Skin(Cell::BusGlass, [1.0; 3]), &|u, t| p2(((k % 2) as f32 + u) / 2.0, t));
            if f.fine() {
                f.line(&[p(a, 2.27), p(b, 2.27)], 0.018, false, wall(0.013), SATIN); // the sliding top light
                f.line(&[p((a + b) / 2.0, 2.61), p((a + b) / 2.0, 2.27)], 0.018, false, wall(0.013), SATIN);
            }
        }
        for &(a, b) in doors {
            f.panel([p(a, 2.640), p(b, 2.640), p(b, 0.420), p(a, 0.420)], 0.02, (f.n(5, 2), f.n(12, 5)), wall(0.007), SATIN);
            let m = (a + b) / 2.0;
            for (a, b) in [(a + 0.05, m - 0.02), (m + 0.02, b - 0.05)] {
                f.panel([p(a, 2.580), p(b, 2.580), p(b, 0.560), p(a, 0.560)], 0.06, (f.n(3, 1), f.n(10, 4)), wall(0.012), GLASS);
                if f.fine() {
                    f.pipe(&[wall(0.045)(p(lerp(a, b, 0.5), 1.75)), wall(0.045)(p(lerp(a, b, 0.5), 1.15))], |_| 0.013, 6, Skin(Cell::Enamel, [0.90, 0.62, 0.06]));
                }
            }
        }
        if f.fine() {
            for z in [-1.45, 0.0, 1.30, 3.10] {
                if !(side < 0.0 && (z > -0.1 && z < 1.4)) {
                    f.line(&[p(z, 1.54), p(z, 0.44)], 0.008, false, wall(0.003), GAP);
                }
            }
        }
        // The second colour sweeps up toward the back.
        f.panel([p(-1.0, 1.500), p(4.24, 1.500), p(4.24, 1.110), p(1.30, 1.330)], 0.0, (f.n(20, 6), 3), wall(0.0035), stripe);
        // Mirrors hang forward like feelers.
        let m = v(side, 1.0, 1.0);
        f.pipe(&[v(1.10, 2.80, -4.30) * m, v(1.24, 2.78, -4.68) * m, v(1.27, 2.55, -4.76) * m], |_| 0.022, 7, SATIN);
        f.block_r(v(1.27, 2.34, -4.76) * m, v(0.100, 0.210, 0.045), 0.035, Quat::from_rotation_y(-0.2 * side), SATIN);
        f.block_r(v(1.27, 2.34, -4.712) * m, v(0.082, 0.185, 0.003), 0.002, Quat::from_rotation_y(-0.2 * side), CHROME);
        for (y, cell) in [(1.26, Cell::Tail), (1.06, Cell::Blink), (0.86, Cell::Tail)] {
            round_lamp(f, COACH.face(1.0, 1.03 * side, y, 0.006), 0.075, 1.0, cell);
        }
        for a in axles {
            f.block(v(1.02 * side, 0.36, a + 0.62), v(0.15, 0.18, 0.006), 0.004, RUBBER);
        }
    }
    let back = |q: Vec2, out: f32| COACH.face(1.0, q.x, q.y, out);
    window(f, [p(0.94, 2.640), p(-0.94, 2.640), p(-0.98, 1.780), p(0.98, 1.780)], (12, 6), &back, Cell::RearWindow);
    f.panel([p(0.80, 1.420), p(-0.80, 1.420), p(-0.80, 0.980), p(0.80, 0.980)], 0.05, (f.n(12, 4), f.n(5, 2)), |q| back(q, 0.005), Skin(Cell::Slots, [0.5; 3])); // the engine's breather
    plate(f, COACH.face(1.0, 0.0, 0.850, 0.012), 1.0, Cell::CabPlate);
    f.block(COACH.face(1.0, 0.0, 0.52, 0.03), v(1.08, 0.105, 0.050), 0.03, SATIN);
}

// ---- Tipper ----

/// The cab about its own middle: `CAB_AT` puts it over the front wheels.
const CAB: Hull = Hull {
    w: &[(0.62, 1.100), (0.80, 1.140), (1.45, 1.150), (2.30, 1.085), (2.48, 1.020), (2.54, 0.930)],
    front: &[(0.62, -0.790), (0.80, -0.850), (1.35, -0.850), (1.55, -0.820), (2.30, -0.640), (2.48, -0.560), (2.54, -0.47)],
    rear: &[(0.62, 0.70), (2.30, 0.700), (2.48, 0.660), (2.54, 0.58)],
    square: [8.0, 12.0],
};
const CAB_AT: f32 = -2.15;

fn tipper(f: &mut Forge) {
    let stripe = Skin(Cell::Stripe, [1.0; 3]);
    let steel = Skin(Cell::Enamel, [0.10, 0.10, 0.11]);
    f.set(v(0.0, 0.0, CAB_AT), Quat::IDENTITY, |f| {
        CAB.wall(f, (f.n(72, 22), f.n(20, 8)), &|_| 0.64, &|_| 2.538, (&[0.20], 0.50, 0.590), &|_, y, _| if y < 0.80 { stripe } else { PAINT });
        CAB.lid(f, (f.n(10, 4), f.n(10, 4)), 2.538, 0.035, PAINT);
        f.sheet(1, 1, |u, t| v(lerp(-1.0, 1.0, u), 0.70, lerp(-0.75, 0.68, t)), |_, _| GAP);
        let nose = |out: f32| move |q: Vec2| CAB.face(-1.0, q.x, q.y, out);
        f.panel([p(-0.985, 2.310), p(0.985, 2.310), p(1.060, 1.580), p(-1.060, 1.580)], 0.05, (f.n(18, 6), f.n(7, 3)), nose(0.005), SATIN);
        f.panel([p(-0.945, 2.280), p(0.945, 2.280), p(1.015, 1.620), p(-1.015, 1.620)], 0.06, (f.n(18, 6), f.n(7, 3)), nose(0.010), Skin(Cell::Windscreen, [1.0; 3]));
        // Tassels along the top of the screen, a peaked board painted over it.
        for k in 0..if f.fine() { 15 } else { 0 } {
            let x = lerp(-0.90, 0.90, k as f32 / 14.0);
            f.block(nose(0.016)(p(x, 2.235)), v(0.022, 0.034, 0.004), 0.003, Skin(Cell::Vinyl, if k % 2 == 0 { [0.62, 0.05, 0.07] } else { [0.85, 0.60, 0.08] }));
        }
        f.mapped(f.n(14, 5), 3, |u, t| { let x = lerp(1.02, -1.02, u); v(x, lerp(2.82 - 0.16 * (x / 1.02).powi(2), 2.46, t), lerp(-0.73, -0.66, t)) }, |_, _| Skin(Cell::Frieze, [1.0; 3]), &|u, t| p2(u, t));
        f.sheet(f.n(14, 5), 1, |u, t| { let x = lerp(1.02, -1.02, u); v(x, lerp(2.82 - 0.16 * (x / 1.02).powi(2), 2.50, t), lerp(-0.71, -0.40, t)) }, |_, _| PAINT);
        // The face: a slatted grille between twin lamps, a marigold garland across it.
        f.panel([p(-1.03, 1.340), p(1.03, 1.340), p(1.04, 0.960), p(-1.04, 0.960)], 0.10, (f.n(16, 6), f.n(5, 2)), nose(0.005), SATIN);
        f.panel([p(-0.56, 1.310), p(0.56, 1.310), p(0.56, 0.990), p(-0.56, 0.990)], 0.08, (f.n(10, 4), f.n(4, 2)), nose(0.010), Skin(Cell::Slots, [1.0; 3]));
        f.emblem(nose(0.022)(p(0.0, 1.430)), Quat::from_rotation_y(PI), 0.070);
        for k in 0..if f.fine() { 21 } else { 0 } {
            let t = lerp(-1.0f32, 1.0, k as f32 / 20.0);
            f.ball(nose(0.045)(p(0.62 * t, 1.12 + 0.20 * t * t)), Vec3::splat(0.033), Skin(Cell::Matt, if k % 4 == 3 { [0.70, 0.08, 0.05] } else { [0.95, 0.48, 0.04] }));
        }
        for side in SIDES {
            round_lamp(f, nose(0.012)(p(0.86 * side, 1.150)), 0.105, -1.0, Cell::Head);
            f.lens([p(0.665 * side, 1.250), p(0.725 * side, 1.250), p(0.725 * side, 1.060), p(0.665 * side, 1.060)], 0.3, (3, 4), nose(0.012), -Vec3::Z, 0.014, Skin(Cell::Blink, [1.0; 3]));
            let wall = |out: f32| move |q: Vec2| CAB.side(side, q.x, q.y, out);
            f.panel([p(-0.560, 1.580), p(0.360, 1.580), p(0.360, 2.260), p(-0.440, 2.260)], 0.08, (f.n(8, 3), f.n(6, 2)), wall(0.004), SATIN);
            f.panel([p(-0.520, 1.615), p(0.325, 1.615), p(0.325, 2.225), p(-0.410, 2.225)], 0.08, (f.n(8, 3), f.n(6, 2)), wall(0.009), Skin(Cell::SideGlass, [1.0; 3]));
            f.mapped(f.n(5, 2), f.n(3, 1), |u, t| wall(0.004)(p(lerp(-0.56, 0.36, u), lerp(1.500, 1.200, t))), |_, _| Skin(Cell::Frieze, [1.0; 3]), &|u, t| p2(u * 0.5, t));
            if f.fine() {
                f.line(&[p(-0.60, 2.29), p(-0.66, 1.56), p(-0.66, 1.15)], 0.010, true, wall(0.004), GAP);
                f.line(&[p(0.41, 2.30), p(0.41, 1.6), p(0.41, 1.12)], 0.010, true, wall(0.004), GAP);
                handle(f, wall(0.006)(p(0.28, 1.545)), side, CHROME);
            }
            let m = v(side, 1.0, 1.0);
            f.pipe(&[v(1.05, 2.25, -0.62) * m, v(1.24, 2.22, -0.80) * m, v(1.26, 2.10, -0.82) * m], |_| 0.013, 6, SATIN);
            f.block_r(v(1.26, 1.92, -0.82) * m, v(0.085, 0.180, 0.025), 0.02, Quat::from_rotation_y(-0.2 * side), SATIN);
            f.block_r(v(1.26, 1.92, -0.792) * m, v(0.072, 0.165, 0.003), 0.002, Quat::from_rotation_y(-0.2 * side), CHROME);
        }
        // A deep bumper, striped.
        f.block(v(0.0, 0.62, -0.88), v(1.14, 0.150, 0.085), 0.03, stripe);
        f.block(v(0.0, 0.62, -0.965), v(0.80, 0.030, 0.006), 0.004, Skin(Cell::Enamel, [0.88, 0.86, 0.80]));
        plate(f, v(0.0, 0.72, -0.975), -1.0, Cell::CabPlate);
    });

    // The frame, tank, ram and what hangs under the body.
    for side in SIDES {
        f.block(v(0.42 * side, 0.86, 0.65), v(0.045, 0.11, 2.15), 0.01, steel);
        f.block(v(0.99 * side, 1.055, 1.60), v(0.17, 0.012, 0.62), 0.01, steel); // mudguard
        f.block(v(0.97 * side, 0.52, 2.30), v(0.19, 0.24, 0.007), 0.005, RUBBER);
        for y in [0.62, 0.82] {
            f.pipe(&[v(1.08 * side, y, -0.92), v(1.08 * side, y, 0.90)], |_| 0.018, 6, Skin(Cell::Enamel, [0.80, 0.78, 0.72])); // side guard
        }
        round_lamp(f, v(0.86 * side, 0.86, 2.86), 0.070, 1.0, Cell::Tail);
        round_lamp(f, v(0.66 * side, 0.86, 2.86), 0.055, 1.0, Cell::Blink);
    }
    f.pipe(&[v(0.74, 0.76, -0.80), v(0.74, 0.76, 0.10)], |_| 0.215, 16, Skin(Cell::Alloy, [0.60, 0.61, 0.62]));
    f.pipe(&[v(0.0, 0.84, -0.9), v(0.0, 1.10, 0.1)], |_| 0.085, 12, CHROME);
    f.pipe(&[v(-0.95, 0.50, 1.60), v(0.95, 0.50, 1.60)], |_| 0.085, 10, steel);
    f.ball(v(0.0, 0.50, 1.60), Vec3::splat(0.20), steel);
    f.block(v(0.0, 0.86, 2.82), v(1.10, 0.085, 0.030), 0.01, stripe);
    plate(f, v(0.0, 0.86, 2.862), 1.0, Cell::CabPlate);

    // The body: painted boards between ribs, a lip over the cab, sand heaped in it.
    let (z0, z1, y0, y1, w) = (-1.32, 2.88, 1.12, 2.02, 1.17);
    f.block(v(0.0, y0 + 0.02, (z0 + z1) / 2.0), v(w - 0.02, 0.05, (z1 - z0) / 2.0), 0.02, steel);
    for side in SIDES {
        f.block(v((w - 0.03) * side, (y0 + y1) / 2.0, (z0 + z1) / 2.0), v(0.022, (y1 - y0) / 2.0, (z1 - z0) / 2.0), 0.008, PAINT);
        for k in 0..3 {
            let (a, b) = (lerp(z0, z1, k as f32 / 3.0) + 0.09, lerp(z0, z1, (k + 1) as f32 / 3.0) - 0.09);
            let (a, b) = if side > 0.0 { (b, a) } else { (a, b) }; // reads left to right from outside
            f.mapped(f.n(3, 1), f.n(2, 1), |u, t| v((w + 0.004) * side, lerp(y1 - 0.09, y0 + 0.10, t), lerp(a, b, u)), |_, _| Skin(Cell::Board, [1.0; 3]), &|u, t| p2(u, t));
        }
        for k in 0..=3 {
            f.block(v((w + 0.022) * side, (y0 + y1) / 2.0, lerp(z0 + 0.03, z1 - 0.03, k as f32 / 3.0)), v(0.034, (y1 - y0) / 2.0, 0.040), 0.010, stripe);
        }
        for y in [y0 + 0.03, y1] {
            f.block(v((w + 0.012) * side, y, (z0 + z1) / 2.0), v(0.042, 0.036, (z1 - z0) / 2.0 + 0.02), 0.012, stripe);
        }
    }
    f.block(v(0.0, (y0 + y1) / 2.0 + 0.10, z0), v(w, (y1 - y0) / 2.0 + 0.10, 0.025), 0.01, PAINT);
    f.block_r(v(0.0, y1 + 0.27, z0 - 0.02), v(w, 0.10, 0.03), 0.01, Quat::from_rotation_x(-0.35), stripe);
    f.block(v(0.0, (y0 + y1) / 2.0 - 0.03, z1), v(w, (y1 - y0) / 2.0 - 0.03, 0.025), 0.01, PAINT);
    f.mapped(f.n(6, 2), f.n(3, 1), |u, t| v(lerp(-0.98, 0.98, u), lerp(y1 - 0.18, y0 + 0.18, t), z1 + 0.030), |_, _| Skin(Cell::Board, [1.0; 3]), &|u, t| p2(u, t));
    for side in SIDES {
        f.block(v(1.08 * side, (y0 + y1) / 2.0 - 0.03, z1 + 0.035), v(0.045, (y1 - y0) / 2.0 - 0.03, 0.030), 0.01, stripe);
    }
    f.sheet(f.n(14, 5), f.n(10, 4), |u, t| {
        let (x, z) = (lerp(-1.0, 1.0, t), lerp(-1.0, 1.0, u));
        let heap = (1.0 - x.powi(4)) * (1.0 - z.powi(4)) * (0.26 + 0.05 * (z * 7.0 + x * 3.0).sin() + 0.03 * (x * 9.0 - z * 4.0).cos());
        v(x * (w - 0.05), y1 - 0.10 + heap, (z0 + z1) / 2.0 + z * ((z1 - z0) / 2.0 - 0.03))
    }, |_, _| Skin(Cell::Matt, [0.53, 0.50, 0.45]));
}
