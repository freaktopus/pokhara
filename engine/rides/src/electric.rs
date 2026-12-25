//! The electric cars now common in Pokhara: a compact family SUV and a rounder hatchback on the same long
//! wheelbase. No grille, slim lamps joined by a bright bar, a red bar right across the tail.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::math::{Quat, Vec2, Vec3};

use super::forge::*;
use super::four::{Car, Hull, bonnet, door_mirror, handle, plate, window};
use super::paint::Cell;
use super::two::{GAP, Keys, SIDES, ease, tyre};

pub const CROSSOVER: Car = Car { body: |f| electric(f, &SUV), wheels: &[(-0.79, -1.36, 0.345), (0.79, -1.36, 0.345), (-0.79, 1.36, 0.345), (0.79, 1.36, 0.345)], wheel: suv_wheel };
pub const COMPACT: Car = Car { body: |f| electric(f, &HATCHBACK), wheels: &[(-0.755, -1.35, 0.318), (0.755, -1.35, 0.318), (-0.755, 1.35, 0.318), (0.755, 1.35, 0.318)], wheel: hatch_wheel };

struct Shape<'a> {
    tub: Hull<'a>,
    cabin: Hull<'a>,
    /// Where the sides end and the bonnet and the glasshouse begin, by z.
    shoulder: Keys<'a>,
    /// The bonnet's front edge height, the windscreen's foot, the roof's top.
    brow: f32,
    foot: f32,
    roof: f32,
    axle: f32,
    r: f32,
    /// The side windows' ends on the waist and the roof: front low, front high, rear high, rear low; and their
    /// heights there.
    glass: [Vec2; 4],
    /// The windscreen's and rear window's half-widths and heights, top then bottom.
    screen: [Vec2; 2],
    rear: [Vec2; 2],
    /// Lamps' height, and the red bar's.
    lamp: f32,
    bar: f32,
    /// A crossover's cladding, rails and skid plates.
    clad: bool,
}

const SUV: Shape = Shape {
    tub: Hull {
        w: &[(0.22, 0.850), (0.32, 0.892), (0.50, 0.915), (0.70, 0.928), (0.86, 0.924), (1.0, 0.900), (1.12, 0.866)],
        front: &[(0.22, -2.04), (0.32, -2.155), (0.46, -2.222), (0.62, -2.238), (0.76, -2.205), (0.86, -2.120), (0.95, -1.98), (1.12, -1.70)],
        rear: &[(0.22, 2.02), (0.34, 2.140), (0.50, 2.205), (0.66, 2.215), (0.80, 2.190), (0.95, 2.140), (1.12, 2.085)],
        square: [5.4, 5.2],
    },
    cabin: Hull {
        w: &[(0.95, 0.870), (1.08, 0.846), (1.30, 0.768), (1.48, 0.694), (1.56, 0.635), (1.595, 0.565), (1.610, 0.480)],
        front: &[(0.95, -1.22), (1.05, -1.06), (1.50, -0.34), (1.575, -0.205), (1.610, -0.06)],
        rear: &[(1.0, 2.105), (1.10, 2.060), (1.30, 1.905), (1.50, 1.715), (1.575, 1.620), (1.610, 1.500)],
        square: [4.4, 5.0],
    },
    shoulder: &[(-2.20, 0.800), (-1.95, 0.868), (-1.50, 0.950), (-1.0, 1.005), (0.0, 1.030), (1.0, 1.068), (1.7, 1.100), (2.15, 1.105)],
    brow: 0.86,
    foot: -1.03,
    roof: 1.606,
    axle: 1.36,
    r: 0.345,
    glass: [p(-0.965, 1.060), p(-0.300, 1.505), p(1.390, 1.495), p(1.800, 1.150)],
    screen: [p(0.655, 1.545), p(0.845, 1.035)],
    rear: [p(0.560, 1.490), p(0.700, 1.165)],
    lamp: 0.795,
    bar: 0.945,
    clad: true,
};

const HATCHBACK: Shape = Shape {
    tub: Hull {
        w: &[(0.20, 0.815), (0.30, 0.855), (0.48, 0.878), (0.68, 0.885), (0.84, 0.880), (0.98, 0.856), (1.10, 0.826)],
        front: &[(0.20, -1.96), (0.30, -2.055), (0.44, -2.112), (0.58, -2.120), (0.72, -2.080), (0.82, -1.990), (0.92, -1.84), (1.10, -1.58)],
        rear: &[(0.20, 1.86), (0.32, 1.960), (0.48, 2.005), (0.64, 2.008), (0.80, 1.975), (0.95, 1.925), (1.10, 1.870)],
        square: [4.6, 4.8],
    },
    cabin: Hull {
        w: &[(0.93, 0.832), (1.06, 0.806), (1.28, 0.728), (1.44, 0.655), (1.52, 0.595), (1.555, 0.525), (1.570, 0.440)],
        front: &[(0.93, -1.40), (1.03, -1.22), (1.46, -0.42), (1.535, -0.265), (1.570, -0.10)],
        rear: &[(0.98, 1.885), (1.08, 1.845), (1.28, 1.710), (1.46, 1.540), (1.535, 1.440), (1.570, 1.320)],
        square: [4.0, 4.4],
    },
    shoulder: &[(-2.10, 0.765), (-1.85, 0.835), (-1.50, 0.915), (-1.1, 0.975), (0.0, 1.005), (1.0, 1.045), (1.6, 1.080), (1.95, 1.085)],
    brow: 0.82,
    foot: -1.20,
    roof: 1.566,
    axle: 1.35,
    r: 0.318,
    glass: [p(-1.120, 1.035), p(-0.370, 1.465), p(1.230, 1.455), p(1.610, 1.125)],
    screen: [p(0.615, 1.505), p(0.800, 1.010)],
    rear: [p(0.520, 1.450), p(0.655, 1.135)],
    lamp: 0.755,
    bar: 0.930,
    clad: false,
};

const fn p(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

const BRIGHT: Skin = Skin(Cell::Alloy, [0.78, 0.79, 0.80]);

fn electric(f: &mut Forge, s: &Shape) {
    shape(f, s);
    // The roof arches: highest over the driver, falling away to the tail, the glass with it.
    for p in &mut f.pos {
        let up = ((p[1] - 1.06) / (s.roof - 1.06)).clamp(0.0, 1.1);
        p[1] -= up * key(p[2], &[(-0.9, 0.05), (-0.35, 0.018), (0.1, 0.0), (0.7, 0.022), (1.3, 0.085), (1.9, 0.150)]);
    }
}

fn shape(f: &mut Forge, s: &Shape) {
    let (tub, cabin) = (&s.tub, &s.cabin);
    let shoulder = |z: f32| key(z, s.shoulder);
    let axles = [-s.axle, s.axle];
    let arch = s.r + 0.055;
    let (nose, back) = (tub.front[3].1, tub.rear[3].1);
    let sill = |z: f32| key(z, &[(nose, 0.27), (nose + 0.35, 0.225), (back - 0.35, 0.225), (back, 0.30)]);
    tub.wall(f, (f.n(104, 26), f.n(26, 7)), &sill, &shoulder, (&axles, s.r, arch), &|_, y, _| if y < if s.clad { 0.345 } else { 0.275 } { PLASTIC } else { PAINT });
    cabin.wall(f, (f.n(72, 20), f.n(14, 5)), &|z| shoulder(z) - 0.03, &|_| s.roof, (&[], 0.0, 0.0), &|_, _, _| PAINT);
    cabin.lid(f, (f.n(18, 5), f.n(12, 4)), s.roof, 0.024, PAINT);
    f.sheet(2, 1, |u, t| v(lerp(-0.60, 0.60, t), 0.235, lerp(nose + 0.48, back - 0.45, u)), |_, _| GAP);
    bonnet(f, tub, &shoulder, s.brow, s.foot);

    // The closed nose: a bright bar joins the lamps under the bonnet's lip, our emblem in the middle of it.
    let face = |out: f32| move |q: Vec2| tub.face(-1.0, q.x, q.y, out);
    let l = s.lamp;
    f.panel([p2(-0.60, l + 0.018), p2(0.60, l + 0.018), p2(0.60, l - 0.022), p2(-0.60, l - 0.022)], 0.05, (f.n(22, 6), 2), face(0.005), if s.clad { BRIGHT } else { SATIN });
    f.panel([p2(-0.60, l + 0.024), p2(0.60, l + 0.024), p2(0.60, l + 0.017), p2(-0.60, l + 0.017)], 0.0, (f.n(22, 6), 1), face(0.008), Skin(Cell::Strip, [0.9; 3]));
    let at = tub.face(-1.0, 0.0, l - 0.075, 0.006);
    f.emblem(at, Quat::from_rotation_y(PI) * Quat::from_rotation_x(-0.10), 0.045);
    // Bumper: a wide low intake, and a dark blade standing at either corner.
    f.panel([p2(-0.60, 0.425), p2(0.60, 0.425), p2(0.70, 0.300), p2(-0.70, 0.300)], 0.12, (f.n(24, 6), f.n(6, 2)), face(0.005), SATIN);
    f.panel([p2(-0.57, 0.412), p2(0.57, 0.412), p2(0.655, 0.315), p2(-0.655, 0.315)], 0.12, (f.n(24, 6), f.n(6, 2)), face(0.008), Skin(Cell::Slots, [0.8; 3]));
    if s.clad {
        f.panel([p2(-0.66, 0.300), p2(0.66, 0.300), p2(0.58, 0.262), p2(-0.58, 0.262)], 0.15, (f.n(24, 6), f.n(3, 1)), face(0.012), BRIGHT);
    }
    plate(f, tub.face(-1.0, 0.0, 0.535, 0.012), -1.0, Cell::CarPlate);
    let tail = |out: f32| move |q: Vec2| tub.face(1.0, q.x, q.y, out);
    for side in SIDES {
        let onto = |out: f32| move |q: Vec2| tub.corner(side, q.x, q.y, out);
        // Lamps: slim, their inner ends low, sweeping back and up into the wing; a white line over each.
        let q = |g: f32| [p2(-1.20 - g, l + 0.022 + g * 0.5), p2(-0.62 + g, l + 0.082 + g * 0.5), p2(-0.68 + g, l + 0.018 - g * 0.5), p2(-1.16 - g, l - 0.060 - g * 0.5)];
        f.panel(q(0.012), 0.10, (f.n(14, 5), f.n(6, 2)), onto(0.004), SATIN);
        f.lens(q(0.0), 0.10, (f.n(14, 5), f.n(6, 2)), onto(0.007), v(0.4 * side, 0.0, -0.8), 0.008, Skin(Cell::Head, [0.95; 3]));
        f.panel([p2(-1.20, l + 0.026), p2(-0.62, l + 0.086), p2(-0.63, l + 0.074), p2(-1.20, l + 0.012)], 0.0, (f.n(14, 5), 1), onto(0.014), Skin(Cell::Strip, [1.0; 3]));
        f.panel([p2(-1.10, 0.565), p2(-0.80, 0.590), p2(-0.86, 0.440), p2(-1.06, 0.430)], 0.12, (f.n(8, 3), f.n(6, 2)), onto(0.005), SATIN);
        f.panel([p2(-1.075, 0.548), p2(-0.82, 0.570), p2(-0.87, 0.456), p2(-1.045, 0.448)], 0.12, (f.n(8, 3), f.n(6, 2)), onto(0.009), Skin(Cell::Slots, [0.7; 3]));

        // Glass: one dark band, three panes, a bright line along the roof that comes down behind the last.
        let glass = |out: f32| move |q: Vec2| cabin.side(side, q.x, q.y, out);
        let [a, b, c, d] = s.glass;
        f.panel([a, d, c, b], 0.04, (f.n(24, 7), f.n(7, 2)), glass(0.0025), SATIN);
        let up = |z: f32, t: f32| { let k = (z - a.x) / (d.x - a.x); lerp(lerp(a.y, d.y, k) + 0.018, lerp(b.y, c.y, k) - 0.020, t) };
        let (m, n) = (0.255, d.x - 0.70);
        f.panel([p2(a.x + 0.16, up(a.x + 0.16, 0.0)), p2(m, up(m, 0.0)), p2(m, up(m, 1.0)), p2(b.x + 0.04, up(b.x, 1.0))], 0.05, (f.n(12, 4), f.n(7, 2)), glass(0.006), Skin(Cell::SideGlass, [1.0; 3]));
        f.panel([p2(m + 0.075, up(m, 0.0)), p2(n, up(n, 0.0)), p2(n - 0.07, up(n, 1.0)), p2(m + 0.075, up(m, 1.0))], 0.05, (f.n(10, 3), f.n(7, 2)), glass(0.006), Skin(Cell::SideGlass, [1.0; 3]));
        f.panel([p2(n + 0.06, up(n, 0.0)), p2(d.x - 0.10, d.y + 0.020), p2(c.x - 0.03, c.y - 0.020), p2(n - 0.01, up(n, 1.0))], 0.06, (f.n(6, 2), f.n(6, 2)), glass(0.006), GLASS);
        if f.fine() {
            f.line(&[a + p2(0.02, 0.012), a.lerp(b, 0.5) + p2(-0.012, 0.015), b + p2(0.0, 0.012), b.lerp(c, 0.5) + p2(0.0, 0.016), c + p2(0.02, 0.008), d + p2(0.012, 0.0)], 0.013, true, glass(0.006), BRIGHT);
            f.line(&[a - p2(0.0, 0.004), a.lerp(d, 0.5) - p2(0.0, 0.006), d], 0.010, true, glass(0.006), SATIN);
        }
        // The rear pillar's silvered fin.
        f.panel([c + p2(0.045, -0.012), c + p2(0.125, -0.030), d + p2(0.110, 0.02), d + p2(0.035, 0.008)], 0.05, (f.n(8, 3), f.n(10, 3)), glass(0.010), if s.clad { BRIGHT } else { SATIN });

        let body = |out: f32| move |q: Vec2| tub.side(side, q.x, q.y, out);
        let (z0, z1, z2) = (-s.axle + arch + 0.045, 0.31, s.axle - 0.29);
        if f.fine() {
            // Shut lines and handles.
            let gap = 0.008;
            f.line(&[p2(a.x + 0.10, shoulder(a.x) - 0.01), p2(z0 - 0.02, 0.80), p2(z0, 0.55), p2(z0 + 0.03, 0.36)], gap, true, body(0.0025), GAP);
            f.line(&[p2(z1, shoulder(z1) - 0.01), p2(z1 + 0.01, 0.70), p2(z1 + 0.01, 0.36)], gap, true, body(0.0025), GAP);
            f.line(&[p2(s.axle + 0.10, shoulder(1.4) - 0.02), p2(s.axle + 0.02, s.r + arch + 0.05), p2(z2 - 0.06, s.r + arch * 0.72), p2(z2 - 0.14, 0.50), p2(z2 - 0.16, 0.36)], gap, true, body(0.0025), GAP);
            f.line(&[p2(z0 + 0.03, 0.36), p2(0.0, 0.358), p2(z2 - 0.16, 0.36)], gap, true, body(0.0025), GAP);
            for z in [z1 - 0.15, z1 + 0.76] {
                handle(f, tub.side(side, z, 0.905, 0.002), side, PAINT);
            }
            f.line(&[p2(-s.axle - 0.10, 0.905), p2(-0.5, 0.945), p2(0.6, 0.965), p2(1.75, 1.000)], 0.010, true, body(0.004), Skin(Cell::Paint, [1.0; 3])); // a crease catching the light
            let door = [p2(-s.axle - 0.02, 0.885), p2(-s.axle + 0.10, 0.890), p2(-s.axle + 0.10, 0.795), p2(-s.axle - 0.02, 0.790)];
            if side < 0.0 {
                f.line(&[door[0], door[1], door[2], door[3], door[0]], 0.005, false, body(0.0025), GAP); // the charging flap
            }
        }
        if s.clad {
            // Dark cladding round the arches and along the sills, a bright strip low on the doors.
            for a in axles {
                let ring: Vec<Vec2> = (0..=14).map(|k| { let (sn, cs) = lerp(-0.05, PI + 0.05, k as f32 / 14.0).sin_cos(); p2(a - (arch + 0.022) * cs, (s.r + (arch + 0.022) * sn).max(0.27)) }).collect();
                f.line(&ring, 0.055, true, body(0.010), PLASTIC);
            }
            f.panel([p2(z0 - 0.02, 0.420), p2(z2 - 0.09, 0.420), p2(z2 - 0.09, 0.300), p2(z0 - 0.02, 0.300)], 0.03, (f.n(12, 4), 3), body(0.010), PLASTIC);
            f.panel([p2(z0 + 0.05, 0.432), p2(z2 - 0.16, 0.432), p2(z2 - 0.16, 0.412), p2(z0 + 0.05, 0.412)], 0.05, (f.n(12, 4), 1), body(0.014), BRIGHT);
            // Roof rails on their feet.
            let rail = |z: f32| cabin.side(side, z, s.roof - 0.022, 0.0) + v(-0.015 * side, 0.046, 0.0);
            f.pipe(&[rail(-0.12) - v(0.0, 0.045, 0.06), rail(0.02), rail(0.45), rail(0.90), rail(1.28), rail(1.38) - v(0.0, 0.045, -0.04)], |_| 0.0125, 8, BRIGHT);
        }
        door_mirror(f, side, v(tub.side(1.0, a.x + 0.10, shoulder(a.x), 0.0).x - 0.03, a.y - 0.012, a.x + 0.16), 0.125, v(0.098, 0.062, 0.075), PAINT);

        // Tail: the lamp's end wraps the corner and climbs forward.
        let y = s.bar;
        let q = |g: f32| [p2(0.60 - g, y + 0.038 + g * 0.5), p2(1.16 + g, y + 0.030 + g * 0.5), p2(1.14 + g, y - 0.055 - g * 0.5), p2(0.72 - g, y - 0.095 - g * 0.5)];
        f.panel(q(0.012), 0.12, (f.n(12, 4), f.n(6, 2)), onto(0.004), SATIN);
        f.lens(q(0.0), 0.12, (f.n(12, 4), f.n(6, 2)), onto(0.007), v(0.4 * side, 0.0, 0.8), 0.012, Skin(Cell::Tail, [1.0; 3]));
        f.panel([p2(0.84, 0.470), p2(1.12, 0.480), p2(1.08, 0.400), p2(0.88, 0.395)], 0.15, (f.n(6, 3), f.n(4, 2)), onto(0.006), SATIN);
        if f.fine() {
            f.panel([p2(0.90, 0.452), p2(1.08, 0.460), p2(1.06, 0.438), p2(0.90, 0.430)], 0.2, (4, 2), onto(0.010), Skin(Cell::Enamel, [0.5, 0.02, 0.02]));
        }
    }
    let y = s.bar;
    f.panel([p2(-0.80, y + 0.022), p2(0.80, y + 0.022), p2(0.80, y - 0.030), p2(-0.80, y - 0.030)], 0.02, (f.n(24, 6), 2), tail(0.005), SATIN);
    f.lens([p2(-0.80, y + 0.014), p2(0.80, y + 0.014), p2(0.80, y - 0.016), p2(-0.80, y - 0.016)], 0.02, (f.n(24, 6), 2), tail(0.009), Vec3::Z, 0.004, Skin(Cell::Tail, [1.0; 3]));
    f.emblem(tub.face(1.0, 0.0, y - 0.105, 0.006), Quat::from_rotation_x(-0.10), 0.045);

    // Windscreen in its black surround, wipers.
    let screen = |out: f32| move |q: Vec2| cabin.face(-1.0, q.x, q.y, out);
    let [t, b] = s.screen;
    f.panel([p2(-t.x, t.y), t, b, p2(-b.x, b.y)], 0.05, (f.n(18, 6), f.n(8, 3)), screen(0.003), SATIN);
    let (t2, b2) = (t - p2(0.045, 0.022), b - p2(0.060, -0.042));
    f.panel([p2(-t2.x, t2.y), t2, b2, p2(-b2.x, b2.y)], 0.07, (f.n(18, 6), f.n(8, 3)), screen(0.008), Skin(Cell::Windscreen, [1.0; 3]));
    if f.fine() {
        for (x, tip) in [(-0.58, 0.02), (0.02, 0.60)] {
            let on = |k: f32| screen(0.022)(p2(lerp(x, tip, k), b.y + lerp(0.012, 0.050, k)));
            f.pipe(&[on(0.0), on(0.5), on(1.0)], |t| lerp(0.009, 0.005, t), 6, SATIN);
        }
        // The dark glass roof and its fin.
        let roof = |q: Vec2| v(q.x, s.roof + 0.003 + 0.024 * (1.0 - (q.x / 0.52).powi(4)).max(0.0) * (1.0 - ((q.y - 0.65) / 0.90).powi(4)).max(0.0), q.y);
        if s.clad {
            f.panel([p2(-0.36, 0.06), p2(0.36, 0.06), p2(0.36, 0.95), p2(-0.36, 0.95)], 0.06, (8, 10), roof, GLASS);
        }
        f.sweep(&|t| v(0.0, s.roof + 0.002 + 0.055 * t, lerp(1.20, 1.36, t)), 5, &|t, a| p2(0.020 * (1.0 - t * 0.8) * a.cos(), 0.055 * (1.0 - t * 0.8) * a.sin()), 8, &|_, _| PAINT, true);
    }

    // Tailgate: the window under a long spoiler, plate, dark diffuser.
    let gate = |q: Vec2, out: f32| cabin.face(1.0, q.x, q.y, out);
    let [t, b] = s.rear;
    window(f, [t, p2(-t.x, t.y), p2(-b.x, b.y), b], (14, 6), &gate, Cell::RearWindow);
    f.sheet(f.n(14, 4), f.n(8, 4), |u, k| { let x = lerp(-t.x - 0.03, t.x + 0.03, u); let (sn, cs) = lerp(-0.4, PI, k).sin_cos(); let e = cabin.face(1.0, x, s.roof - 0.055, 0.0); v(x, s.roof - 0.040 + 0.020 * sn, e.z + 0.02 + 0.115 * cs) }, |_, _| if s.clad { SATIN } else { PAINT });
    plate(f, tub.face(1.0, 0.0, 0.665, 0.012), 1.0, Cell::CarPlate);
    f.panel([p2(0.74, 0.455), p2(-0.74, 0.455), p2(-0.64, 0.290), p2(0.64, 0.290)], 0.10, (f.n(16, 4), f.n(5, 2)), tail(0.004), PLASTIC);
    if s.clad {
        f.panel([p2(0.52, 0.345), p2(-0.52, 0.345), p2(-0.46, 0.295), p2(0.46, 0.295)], 0.10, (f.n(16, 4), 2), tail(0.012), BRIGHT);
    }
    if f.fine() {
        f.line(&[p2(-0.66, 1.06), p2(-0.68, 0.85), p2(-0.62, 0.560), p2(-0.2, 0.560), p2(0.2, 0.560), p2(0.62, 0.560), p2(0.68, 0.85), p2(0.66, 1.06)], 0.008, false, tail(0.006), GAP);
        f.pipe(&[gate(b * p2(0.0, 1.0) + p2(0.0, 0.012), 0.018), gate(p2(-0.16, b.y + 0.030), 0.020), gate(p2(-0.34, b.y + 0.050), 0.018)], |_| 0.007, 6, SATIN);
    }
}

/// A two-tone wheel: `n` broad blades, bright on one flank and dark in the gaps, swept like a turbine's.
pub(crate) fn turbine(f: &mut Forge, r: f32, rim: f32, half: f32, n: usize, sweep: f32) {
    tyre(f, r, rim, half, 20);
    f.turned(&[(rim + 0.006, half * 0.86), (rim - 0.010, half * 0.84), (rim - 0.020, half * 0.55), (rim - 0.022, -half * 0.8), (rim + 0.006, -half * 0.86)], 40, |k| if k == 0 { BRIGHT } else { SATIN });
    f.turned(&[(rim - 0.020, half * 0.05), (0.0, half * 0.02)], 24, |_| GAP);
    f.turned(&[(rim - 0.020, -half * 0.8), (0.0, -half * 0.7)], 20, |_| GAP);
    let face = |q: f32, a: f32, x: f32| v(x, q * a.cos(), q * a.sin());
    let step = TAU / n as f32;
    for k in 0..n {
        let a = k as f32 * step;
        let blade = |u: f32, t: f32| {
            let q = lerp(0.045, rim - 0.012, u);
            let w = lerp(0.42, 0.26, u) * step;
            face(q, a + sweep * ease(0.0, 1.0, u) + (t - 0.5) * 2.0 * w, half * lerp(0.62, 0.80, u))
        };
        f.sheet(f.n(5, 2), 4, blade, |_, t| if t < 0.5 { BRIGHT } else { SATIN });
        for t in [0.0, 1.0] {
            f.sheet(f.n(5, 2), 1, |u, d| blade(u, t) - v(half * 0.55 * d, 0.0, 0.0), |_, _| SATIN);
        }
    }
    f.turned(&[(0.055, half * 0.50), (0.052, half * 0.70), (0.030, half * 0.76), (0.0, half * 0.77)], 20, |_| SATIN);
    f.emblem(v(half * 0.785, 0.0, 0.0), Quat::from_rotation_y(FRAC_PI_2), 0.026);
}

fn suv_wheel(f: &mut Forge) {
    turbine(f, 0.345, 0.238, 0.108, 5, 0.40);
}

fn hatch_wheel(f: &mut Forge) {
    turbine(f, 0.318, 0.212, 0.098, 7, -0.28);
}
