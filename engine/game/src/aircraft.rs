//! The aeroplane and the helicopter as they look: their models, whirling blades and the player at the controls. Neither
//! is a real maker's, nor wears a real company's colours. vehicles.rs moves them; rings.rs flies them through the story.

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, Face, TextureDimension, TextureFormat};
use saptara_sim::craft::Kind;

use crate::figure::{Body, Cast, Seat, Wardrobe};
use crate::rings::Rings;
use crate::vehicles::{PlaneBody, PropBlades, PropDisc, Propeller};

/// Under the plane's root stand both, one of them shown.
#[derive(Component, Clone, Copy, PartialEq)]
struct Model(Kind);

/// A helicopter's rotor: how fast it is seen to turn (slower than it does: a picture sixty times a second can't show
/// that), and about its own x rather than y.
#[derive(Component)]
struct Rotor {
    rate: f32,
    tail: bool,
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, build).add_systems(Update, (show, crew).chain());
}

/// The one that flies, and its rotors: the disc tips the way the pilot sends it.
fn show(time: Res<Time>, rings: Res<Rings>, mut models: Query<(&Model, &mut Visibility)>, mut rotors: Query<(&Rotor, &mut Transform)>) {
    let craft = rings.craft();
    let flown = craft.map_or(Kind::Aeroplane, |c| c.kind);
    for (m, mut v) in &mut models {
        v.set_if_neq(if (m.0 == Kind::Helicopter) == (flown == Kind::Helicopter) { Visibility::Inherited } else { Visibility::Hidden });
    }
    let Some(c) = craft.filter(|c| c.kind == Kind::Helicopter) else { return };
    for (r, mut t) in &mut rotors {
        let a = (time.elapsed_secs() * r.rate).rem_euclid(TAU);
        t.rotation = if r.tail { Quat::from_rotation_x(a) } else { Quat::from_rotation_z(c.bank * 0.1) * Quat::from_rotation_x(-0.05 + c.pitch * 0.15) * Quat::from_rotation_y(a) };
    }
}

/// The player in the pilot's seat during a ring flight, their hands and feet moving with what they fly.
#[allow(clippy::too_many_arguments)]
fn crew(mut commands: Commands, rings: Res<Rings>, cast: Option<Res<Cast>>, wardrobe: Option<Res<Wardrobe>>, models: Query<(Entity, &Model), With<ChildOf>>, mut parts: Query<&mut Transform>, mut pilot: Local<Option<(Body, Kind)>>, real: Query<&ChildOf>, roots: Query<(), With<PlaneBody>>) {
    let (Some(c), Some(cast), Some(wardrobe)) = (rings.craft().filter(|c| c.kind != Kind::Paraglider), cast, wardrobe) else { return };
    if (wardrobe.is_changed() || pilot.as_ref().is_some_and(|p| p.1 != c.kind))
        && let Some((old, _)) = pilot.take()
    {
        commands.entity(old.root).despawn();
    }
    let Some((body, _)) = pilot.as_ref() else {
        let Some((seat, _)) = models.iter().find(|(e, m)| m.0 == c.kind && real.get(*e).is_ok_and(|r| roots.contains(r.0))) else { return };
        let body = Body::spawn(&mut commands, &wardrobe.me, &cast);
        commands.entity(body.root).insert((ChildOf(seat), Visibility::Inherited));
        *pilot = Some((body, c.kind));
        return;
    };
    let (side, fore) = (-0.06 * c.bank, 0.12 * c.pitch);
    let v = Vec3::new;
    let seat = if c.kind == Kind::Aeroplane {
        // Both hands on the wheel, which turns with the bank.
        let hand = |s: f32| v(-0.26 + 0.13 * s, 1.5 + 0.1 * s * c.bank, -1.04 + fore);
        Seat { hips: v(-0.26, 1.27, -0.5), feet: [v(-0.38, 1.05, -1.32), v(-0.14, 1.05, -1.32)], hands: Some([hand(-1.0), hand(1.0)]), bow: Some(0.02), knees_out: 0.0, up: false }
    } else {
        // The right hand on the stick between the knees, the left on the lever beside the seat.
        Seat { hips: v(0.4, 0.98, -0.72), feet: [v(0.26, 0.7, -1.5), v(0.54, 0.7, -1.5)], hands: Some([v(0.1, 0.98 + 0.01 * c.climb, -1.02), v(0.4 + side, 1.14, -1.14 + fore)]), bow: Some(0.03), knees_out: 0.05, up: false }
    };
    let rig = body.seated(&seat);
    body.place(&rig, &mut parts);
}

// ---- Shapes -------------------------------------------------------------------------------------------------

/// Piecewise linear through `(z, value)` keys, flat beyond the ends.
fn keys(z: f32, k: &[(f32, f32)]) -> f32 {
    if z <= k[0].0 {
        return k[0].1;
    }
    for w in k.windows(2) {
        if z <= w[1].0 {
            return w[0].1 + (w[1].1 - w[0].1) * (z - w[0].0) / (w[1].0 - w[0].0);
        }
    }
    k[k.len() - 1].1
}

/// How far a rounded end of radius `r` pulls in at distance `d` from the very end.
fn round_end(d: f32, r: f32) -> f32 {
    let d = d.clamp(0.0, r);
    r - (r * r - (r - d) * (r - d)).sqrt()
}

/// Evenly spaced stations from `a` to `b`, plus `extra` ones where the paint changes, sorted.
fn stations(a: f32, b: f32, step: f32, extra: &[f32]) -> Vec<f32> {
    let n = ((b - a) / step).round() as usize;
    let mut s: Vec<f32> = (0..=n).map(|i| a + (b - a) * i as f32 / n as f32).chain(extra.iter().copied().filter(|z| *z > a && *z < b)).collect();
    s.sort_by(f32::total_cmp);
    s.dedup_by(|x, y| (*x - *y).abs() < 0.003);
    s
}

/// A smooth body swept along z through `zs`: `half(z)` is the right half of its outline there, from the bottom
/// centre round to the top centre (x ≥ 0), mirrored for the left. Each quad goes to the mesh `part(z, segment)`
/// picks, so paint, glass and trim meet on clean lines while sharing smooth normals; both ends are capped flat
/// in part 0.
fn loft(zs: &[f32], half: impl Fn(f32) -> Vec<Vec2>, part: impl Fn(f32, usize) -> usize, parts: usize) -> Vec<Option<Mesh>> {
    let rings: Vec<Vec<Vec2>> = zs.iter().map(|&z| half(z)).collect();
    let h = rings[0].len();
    let n = 2 * h - 2; // points around a whole ring
    let at = |k: usize, r: usize| {
        let (p, side) = if r < h { (rings[k][r], 1.0) } else { (rings[k][2 * h - 2 - r], -1.0) };
        Vec3::new(p.x * side, p.y, zs[k])
    };
    let (mut pos, mut nrm) = (Vec::new(), Vec::new());
    for k in 0..zs.len() {
        let centre = Vec3::new(0.0, (rings[k][0].y + rings[k][h - 1].y) / 2.0, zs[k]);
        for r in 0..n {
            let along = at((k + 1).min(zs.len() - 1), r) - at(k.saturating_sub(1), r);
            let around = at(k, (r + 1) % n) - at(k, (r + n - 1) % n);
            let mut normal = around.cross(along).normalize_or_zero();
            if normal.dot(at(k, r) - centre) < 0.0 {
                normal = -normal;
            }
            pos.push(at(k, r));
            nrm.push(normal);
        }
    }
    let mut idx = vec![Vec::new(); parts];
    let tri = |idx: &mut Vec<u32>, pos: &[Vec3], nrm: &[Vec3], t: [usize; 3]| {
        let face = (pos[t[1]] - pos[t[0]]).cross(pos[t[2]] - pos[t[0]]);
        if face.length_squared() < 1e-12 {
            return;
        }
        let t = if face.dot(nrm[t[0]] + nrm[t[1]] + nrm[t[2]]) >= 0.0 { t } else { [t[0], t[2], t[1]] }; // counter-clockwise from outside
        idx.extend(t.map(|i| i as u32));
    };
    for k in 0..zs.len() - 1 {
        let z = (zs[k] + zs[k + 1]) / 2.0;
        for r in 0..n {
            let seg = if r < h - 1 { r } else { 2 * h - 3 - r };
            let (a, b, c, d) = (k * n + r, k * n + (r + 1) % n, (k + 1) * n + r, (k + 1) * n + (r + 1) % n);
            let i = &mut idx[part(z, seg)];
            tri(i, &pos, &nrm, [a, b, d]);
            tri(i, &pos, &nrm, [a, d, c]);
        }
    }
    for (k, toward) in [(0, zs[0] - zs[1]), (zs.len() - 1, zs[zs.len() - 1] - zs[zs.len() - 2])] {
        let normal = Vec3::Z * toward.signum();
        let first = pos.len();
        for r in 0..n {
            pos.push(at(k, r));
            nrm.push(normal);
        }
        pos.push((0..n).map(|r| at(k, r)).sum::<Vec3>() / n as f32);
        nrm.push(normal);
        for r in 0..n {
            tri(&mut idx[0], &pos, &nrm, [first + n, first + r, first + (r + 1) % n]);
        }
    }
    let (pos, nrm): (Vec<[f32; 3]>, Vec<[f32; 3]>) = (pos.iter().map(|p| p.to_array()).collect(), nrm.iter().map(|p| p.to_array()).collect());
    idx.into_iter()
        .map(|i| {
            (!i.is_empty()).then(|| {
                Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
                    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos.clone())
                    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm.clone())
                    .with_inserted_indices(Indices::U32(i))
            })
        })
        .collect()
}

/// A symmetric wing section `chord` long and `thick` of it deep, from the leading edge (toward -y) over the top
/// (+x) to the trailing edge, centred `shift` along the chord: the right half of an outline for `loft`.
fn airfoil(chord: f32, thick: f32, shift: f32) -> Vec<Vec2> {
    const S: [f32; 11] = [0.0, 0.01, 0.04, 0.1, 0.2, 0.3, 0.45, 0.6, 0.75, 0.9, 1.0];
    S.iter()
        .map(|&s| {
            let t = 5.0 * thick * (0.2969 * s.sqrt() - 0.126 * s - 0.3516 * s * s + 0.2843 * s.powi(3) - 0.1036 * s.powi(4)); // NACA 00xx
            Vec2::new((t * chord).max(0.0), shift + (s - 0.5) * chord)
        })
        .collect()
}

/// Smoothly through `(z, value)` keys without swinging past any, flat beyond the ends.
fn soft(z: f32, k: &[(f32, f32)]) -> f32 {
    let n = k.len();
    if z <= k[0].0 {
        return k[0].1;
    }
    if z >= k[n - 1].0 {
        return k[n - 1].1;
    }
    let i = (1..n).find(|&i| z < k[i].0).unwrap_or(n - 1) - 1;
    let rise = |i: usize| (k[i + 1].1 - k[i].1) / (k[i + 1].0 - k[i].0);
    let bend = |i: usize| {
        if i == 0 || i == n - 1 {
            return rise(i.min(n - 2));
        }
        let (a, b) = (rise(i - 1), rise(i));
        if a * b <= 0.0 { 0.0 } else { 2.0 * a * b / (a + b) }
    };
    let (w, t) = (k[i + 1].0 - k[i].0, (z - k[i].0) / (k[i + 1].0 - k[i].0));
    let (t2, t3) = (t * t, t * t * t);
    (2.0 * t3 - 3.0 * t2 + 1.0) * k[i].1 + (t3 - 2.0 * t2 + t) * w * bend(i) + (3.0 * t2 - 2.0 * t3) * k[i + 1].1 + (t3 - t2) * w * bend(i + 1)
}

/// `blades` blades too fast to see, once round (across) and from hub to tip (down): each a smear that thins out behind
/// it, over a faint whole disc, the tips' paint a paler rim. A picture, not vertex colours: those run out of range at
/// the edges of a disc seen edge-on, and leave black specks.
fn smear(blades: usize) -> Image {
    const SIZE: (usize, usize) = (256, 32);
    let mut data = Vec::with_capacity(SIZE.0 * SIZE.1 * 4);
    for y in 0..SIZE.1 {
        let (out, tip) = (y as f32 / (SIZE.1 - 1) as f32, y >= SIZE.1 - 2);
        for x in 0..SIZE.0 {
            let behind = (x as f32 / SIZE.0 as f32 * blades as f32).fract();
            let alpha = (0.13 + 0.7 * (1.0 - behind).powi(3)) * if tip { 0.4 } else { 0.6 + 0.4 * (out * 3.0).min(1.0) };
            data.extend_from_slice(if tip { &[188, 174, 124] } else { &[52, 52, 52] });
            data.push((alpha * 255.0) as u8);
        }
    }
    let size = Extent3d { width: SIZE.0 as u32, height: SIZE.1 as u32, depth_or_array_layers: 1 };
    let mut image = Image::new(size, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD);
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor { address_mode_u: ImageAddressMode::Repeat, ..ImageSamplerDescriptor::linear() });
    image
}

/// The ring round y that wears it, `from` to `to` metres out.
fn disc(from: f32, to: f32) -> Mesh {
    const ROUND: u32 = 96;
    let (mut pos, mut uv, mut idx) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..=ROUND {
        let turn = i as f32 / ROUND as f32;
        let (s, c) = (turn * TAU).sin_cos();
        for (v, r) in [(0.0, from), (1.0, to)] {
            pos.push([s * r, 0.0, c * r]);
            uv.push([turn, v]);
        }
        if i < ROUND {
            let a = i * 2;
            idx.extend_from_slice(&[a, a + 2, a + 1, a + 1, a + 2, a + 3]);
        }
    }
    let up = vec![[0.0, 1.0, 0.0]; pos.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, up)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx))
}

const WHITE: usize = 0;
const BELOW: usize = 1;
const LINE: usize = 2;
const GLASS: usize = 3;
const DARK: usize = 4;
const STEEL: usize = 5;
const PAINTS: usize = 6;

/// A model's parts by what they are made of, to be drawn as one mesh each.
#[derive(Default)]
struct Kit([Option<Mesh>; PAINTS]);

impl Kit {
    fn add(&mut self, of: usize, mesh: Mesh, at: Transform) {
        let mesh = mesh.with_removed_attribute(Mesh::ATTRIBUTE_UV_0).transformed_by(at);
        match &mut self.0[of] {
            Some(all) => all.merge(&mesh).expect("made alike"),
            none => *none = Some(mesh),
        }
    }
    fn swept(&mut self, parts: Vec<Option<Mesh>>, at: Transform) {
        for (of, m) in parts.into_iter().enumerate() {
            if let Some(m) = m {
                self.add(of, m, at);
            }
        }
    }
    fn blob(&mut self, of: usize, at: [f32; 3], size: [f32; 3]) {
        self.add(of, Sphere::new(1.0).mesh().uv(20, 14), Transform::from_translation(at.into()).with_scale(size.into()));
    }
    fn slab(&mut self, of: usize, at: [f32; 3], size: [f32; 3], turn: Quat) {
        self.add(of, Cuboid::from_size(size.into()).into(), Transform::from_translation(at.into()).with_rotation(turn));
    }
    /// A round bar through `points`, `r` thick.
    fn bar(&mut self, of: usize, points: &[[f32; 3]], r: f32) {
        for w in points.windows(2) {
            let (a, b) = (Vec3::from(w[0]), Vec3::from(w[1]));
            let len = a.distance(b);
            self.add(of, Cylinder::new(1.0, 1.0).mesh().resolution(12).into(), Transform::from_translation((a + b) / 2.0).with_rotation(Quat::from_rotation_arc(Vec3::Y, (b - a) / len)).with_scale(Vec3::new(r, len, r)));
        }
        for p in &points[1..points.len() - 1] {
            self.blob(of, *p, [r; 3]); // the joint between two
        }
    }
}

/// A wing or tail surface, `half` metres to each side of its middle, its chord there and at the tips, its tips in `tip`.
fn span(half: f32, chord: [f32; 2], thick: f32, tip: usize) -> Vec<Option<Mesh>> {
    loft(
        &stations(-half, half, 0.2, &[-half + 0.03, -half + 0.12, -half + 0.5, half - 0.5, half - 0.12, half - 0.03]),
        |z| {
            let c = chord[0] + (chord[1] - chord[0]) * (z.abs() / half);
            airfoil((c - 2.0 * round_end(half - z.abs(), 0.25)).max(c * 0.4), thick, 0.0)
        },
        |z, _| if z.abs() > half - 0.5 { tip } else { WHITE },
        PAINTS,
    )
}

/// A blade of length 1 along y from the hub, pitched.
fn blade(kit: &mut Kit, k: f32, count: f32, from: f32, to: f32, chord: f32, turn: impl Fn(f32) -> Quat) {
    let q = turn(k / count * TAU);
    kit.add(DARK, Cuboid::new(chord, to - from, 0.03).into(), Transform::from_translation(q * Vec3::Y * (from + to) / 2.0).with_rotation(q * Quat::from_rotation_y(0.2)));
    kit.add(LINE, Cuboid::new(chord, 0.09, 0.032).into(), Transform::from_translation(q * Vec3::Y * (to - 0.045)).with_rotation(q * Quat::from_rotation_y(0.2)));
}

// ---- The aeroplane: a high-wing four-seater -----------------------------------------------------------------

/// The plane's fuselage at z (spinner toward -z): a rounded box from the cowling to the tail.
fn plane_half(z: f32) -> Vec<Vec2> {
    const ANGLES: [f32; 17] = [-90.0, -72.0, -55.0, -40.0, -28.0, -18.0, -12.0, -6.0, -3.0, 2.0, 8.0, 20.0, 36.0, 52.0, 64.0, 77.0, 90.0];
    let bottom = keys(z, &[(-3.75, 1.12), (-3.3, 0.98), (-2.5, 0.92), (-1.9, 0.9), (0.6, 0.92), (1.4, 1.12), (3.0, 1.55), (4.35, 1.74)]);
    let top = keys(z, &[(-3.75, 1.52), (-3.3, 1.64), (-2.5, 1.74), (-1.9, 1.78), (-1.22, 2.24), (0.6, 2.26), (1.4, 2.12), (3.0, 1.98), (4.35, 1.92)]);
    let w = keys(z, &[(-3.75, 0.34), (-3.3, 0.46), (-2.5, 0.53), (-1.9, 0.56), (0.6, 0.55), (1.4, 0.46), (3.0, 0.22), (4.35, 0.07)]);
    let (mid, h) = ((bottom + top) / 2.0, (top - bottom) / 2.0);
    ANGLES
        .iter()
        .map(|a| {
            let (s, c) = a.to_radians().sin_cos();
            Vec2::new(w * c.max(0.0).powf(0.75), mid + h * s.signum() * s.abs().powf(0.75))
        })
        .collect()
}

fn plane_part(z: f32, seg: usize) -> usize {
    let within = |a: f32, b: f32| z > a && z < b;
    match seg {
        11 | 12 if within(-1.9, -1.26) || within(-1.18, -0.42) || within(-0.34, 0.42) => GLASS,
        13..=15 if within(-1.9, -1.26) => GLASS, // windscreen
        13 | 14 if within(0.5, 0.95) => GLASS,   // the rear window
        14 | 15 if within(-2.5, -1.9) => DARK,   // no glare off the cowling
        0..=4 if z > -3.55 => BELOW,
        5 | 6 if z > -3.55 => LINE,
        7 if z > 1.4 => LINE, // the line widens toward the tail
        _ => WHITE,
    }
}

fn plane(kit: &mut Kit) {
    let spanwise = Quat::from_mat3(&Mat3::from_cols(Vec3::Y, Vec3::Z, Vec3::X)); // loft z along the span, thickness up
    let upright = Quat::from_mat3(&Mat3::from_cols(-Vec3::X, Vec3::Z, Vec3::Y)); // loft z up, for the fin
    kit.swept(loft(&stations(-3.75, 4.35, 0.1, &[-3.55, -2.5, -1.9, -1.26, -1.18, -0.42, -0.34, 0.42, 0.5, 0.95, 1.4]), plane_half, plane_part, PAINTS), Transform::IDENTITY);
    kit.swept(span(5.6, [1.6, 1.25], 0.12, LINE), Transform::from_xyz(0.0, 2.3, -0.48).with_rotation(spanwise));
    kit.swept(span(1.75, [0.95, 0.7], 0.1, LINE), Transform::from_xyz(0.0, 1.9, 3.85).with_rotation(spanwise));
    let fin = |h: f32, _: usize| if h > 0.5 { BELOW } else if h > 0.34 { LINE } else { WHITE };
    kit.swept(loft(&stations(0.0, 1.35, 0.15, &[0.34, 0.5, 1.25]), |h| airfoil((1.35 - 0.6 * h / 1.35 - 2.0 * round_end(1.35 - h, 0.12)).max(0.3), 0.11, 0.45 * h / 1.35), fin, PAINTS), Transform::from_xyz(0.0, 1.88, 3.62).with_rotation(upright));
    // The gaps round flaps, ailerons, elevator and rudder.
    for x in [-1.0, 1.0] {
        kit.slab(DARK, [1.55 * x, 2.343, 0.0], [1.9, 0.004, 0.014], Quat::IDENTITY);
        kit.slab(DARK, [3.95 * x, 2.336, -0.06], [2.3, 0.004, 0.014], Quat::from_rotation_y(0.045 * x));
        for (at, z) in [(2.5, 0.16), (2.8, 0.14), (5.09, 0.04)] {
            kit.slab(DARK, [at * x, 2.322, z], [0.012, 0.03, 0.34], Quat::from_rotation_x(0.12));
        }
        kit.slab(DARK, [0.85 * x, 1.926, 4.02], [1.5, 0.004, 0.012], Quat::IDENTITY);
        kit.bar(WHITE, &[[0.5 * x, 1.02, -0.3], [2.7 * x, 2.22, -0.55]], 0.035); // wing strut
        kit.bar(WHITE, &[[0.42 * x, 0.97, 0.3], [1.2 * x, 0.27, 0.32]], 0.035); // main gear leg
        kit.blob(DARK, [1.2 * x, 0.23, 0.32], [0.07, 0.23, 0.23]);
        kit.blob(BELOW, [1.2 * x, 0.31, 0.30], [0.12, 0.19, 0.42]); // wheel fairing
        kit.slab(DARK, [0.27 * x, 1.21, -0.32], [0.4, 0.12, 0.44], Quat::IDENTITY); // seats
        kit.slab(DARK, [0.27 * x, 1.56, -0.12], [0.4, 0.66, 0.09], Quat::from_rotation_x(0.12));
        kit.blob(DARK, [0.24 * x, 1.32, -3.745], [0.09, 0.075, 0.02]); // the engine's air, either side of the spinner
        kit.slab(STEEL, [0.565 * x, 1.63, -0.38], [0.02, 0.03, 0.09], Quat::IDENTITY); // door handle
    }
    kit.slab(DARK, [0.0, 1.55, -1.42], [0.94, 0.34, 0.12], Quat::from_rotation_x(-0.2)); // instruments
    kit.slab(DARK, [0.0, 1.6, 0.42], [0.9, 0.9, 0.04], Quat::IDENTITY);
    kit.bar(DARK, &[[0.0, 1.55, 1.5], [0.0, 2.35, 1.9]], 0.012); // aerial
    kit.bar(STEEL, &[[0.22, 0.98, -2.75], [0.24, 0.88, -2.35]], 0.03); // exhaust
    kit.bar(STEEL, &[[-3.0, 2.2, -1.1], [-3.0, 2.12, -1.1], [-3.0, 2.12, -1.4]], 0.012); // airspeed probe
    kit.bar(STEEL, &[[0.0, 1.0, -2.95], [0.0, 0.2, -3.0]], 0.035); // nose gear
    kit.blob(DARK, [0.0, 0.19, -3.0], [0.055, 0.19, 0.19]);
    kit.blob(BELOW, [0.0, 0.26, -3.0], [0.1, 0.16, 0.32]);
    kit.blob(STEEL, [0.0, 1.32, -3.8], [0.14, 0.14, 0.34]); // spinner
}

// ---- The helicopter: a light single, as they fly the mountain trips from Pokhara ----------------------------

/// Its cabin and boom at z, nose toward -z, standing on its skids at y 0.
fn cabin(z: f32) -> Vec<Vec2> {
    const ANGLES: [f32; 16] = [-90.0, -72.0, -54.0, -38.0, -26.0, -16.0, -10.0, -5.0, 0.0, 10.0, 24.0, 40.0, 56.0, 70.0, 82.0, 90.0];
    let bottom = soft(z, &[(-2.8, 1.12), (-2.7, 0.93), (-2.4, 0.74), (-1.8, 0.58), (-1.0, 0.52), (0.7, 0.53), (1.5, 0.82), (2.3, 1.22), (3.2, 1.38), (6.9, 1.62)]);
    let top = soft(z, &[(-2.8, 1.2), (-2.7, 1.4), (-2.4, 1.64), (-1.9, 1.95), (-1.3, 2.2), (-0.6, 2.32), (0.8, 2.32), (1.6, 2.18), (2.3, 1.9), (3.2, 1.8), (6.9, 1.84)]);
    let w = soft(z, &[(-2.8, 0.06), (-2.7, 0.3), (-2.4, 0.55), (-1.8, 0.8), (-1.0, 0.92), (0.4, 0.92), (1.3, 0.72), (2.3, 0.32), (3.2, 0.2), (6.9, 0.1)]);
    let (mid, h) = ((bottom + top) / 2.0, (top - bottom) / 2.0);
    ANGLES
        .iter()
        .map(|a| {
            let (s, c) = a.to_radians().sin_cos();
            Vec2::new(w * c.max(0.0).powf(0.8), mid + h * s.signum() * s.abs().powf(0.85))
        })
        .collect()
}

fn cabin_part(z: f32, seg: usize) -> usize {
    let within = |a: f32, b: f32| z > a && z < b;
    match seg {
        5..=13 if within(-2.74, -1.06) => GLASS,           // the bubble, a post down its middle
        1..=3 if within(-2.45, -1.7) => GLASS,             // to see the ground between the feet
        7..=12 if within(-0.96, -0.04) || within(0.06, 0.92) => GLASS, // the doors'
        0..=3 => BELOW,
        4 | 5 if z > -2.74 => LINE,
        6 | 7 if z > 1.6 => LINE,
        8 | 9 if z > 3.6 => BELOW,
        _ => WHITE,
    }
}

fn helicopter(kit: &mut Kit) {
    let spanwise = Quat::from_mat3(&Mat3::from_cols(Vec3::Y, Vec3::Z, Vec3::X));
    let upright = Quat::from_mat3(&Mat3::from_cols(-Vec3::X, Vec3::Z, Vec3::Y));
    kit.swept(loft(&stations(-2.8, 6.9, 0.1, &[-2.77, -2.74, -2.66, -2.45, -1.7, -1.06, -0.96, -0.04, 0.06, 0.92, 1.6, 3.6]), cabin, cabin_part, PAINTS), Transform::IDENTITY);
    // The engine and the gears on the roof.
    let hood = |z: f32| {
        let w = soft(z, &[(-0.95, 0.1), (-0.7, 0.3), (-0.2, 0.42), (1.2, 0.42), (2.1, 0.3), (2.5, 0.2)]);
        let top = soft(z, &[(-0.95, 2.32), (-0.7, 2.5), (-0.2, 2.72), (0.5, 2.8), (1.4, 2.72), (2.1, 2.5), (2.5, 2.3)]);
        (0..=10).map(|k| { let (s, c) = (k as f32 / 10.0 * std::f32::consts::PI - FRAC_PI_2).sin_cos(); Vec2::new(w * c.max(0.0).powf(0.6), (2.0 + top) / 2.0 + (top - 2.0) / 2.0 * s.signum() * s.abs().powf(0.7)) }).collect()
    };
    kit.swept(loft(&stations(-0.95, 2.5, 0.12, &[0.55, 0.62, 1.5]), hood, |z, s| if (0.55..0.62).contains(&z) { DARK } else if z > 1.5 && s > 4 { LINE } else { WHITE }, PAINTS), Transform::IDENTITY);
    kit.bar(STEEL, &[[0.0, 2.42, 2.2], [0.0, 2.55, 2.75]], 0.15);
    kit.blob(DARK, [0.0, 2.555, 2.76], [0.125, 0.125, 0.04]);
    for x in [-1.0, 1.0] {
        kit.blob(DARK, [0.4 * x, 2.55, 0.15], [0.05, 0.12, 0.28]); // air for the engine
        kit.bar(DARK, &[[0.42 * x, 0.56, -1.35], [0.8 * x, 0.42, -1.4], [1.08 * x, 0.06, -1.45]], 0.032); // legs
        kit.bar(DARK, &[[0.42 * x, 0.56, 0.6], [0.8 * x, 0.42, 0.65], [1.08 * x, 0.06, 0.7]], 0.032);
        kit.bar(DARK, &[[1.08 * x, 0.3, -2.55], [1.08 * x, 0.12, -2.35], [1.08 * x, 0.045, -2.1], [1.08 * x, 0.045, 1.35]], 0.036); // skids
        kit.slab(DARK, [1.0 * x, 0.36, -0.5], [0.16, 0.02, 1.5], Quat::IDENTITY); // step
        kit.slab(DARK, [0.4 * x, 0.88, -0.55], [0.46, 0.14, 0.5], Quat::IDENTITY); // seats
        kit.slab(DARK, [0.4 * x, 1.28, -0.32], [0.46, 0.74, 0.1], Quat::from_rotation_x(0.14));
        kit.slab(STEEL, [0.93 * x, 1.3, -0.12], [0.02, 0.03, 0.11], Quat::IDENTITY);
        kit.slab(BELOW, [0.78 * x, 1.72, 5.0], [0.03, 0.5, 0.42], Quat::from_rotation_y(0.05 * x)); // the tailplane's ends
    }
    kit.slab(DARK, [0.0, 0.66, -0.7], [1.5, 0.05, 3.0], Quat::IDENTITY); // floor
    kit.slab(DARK, [0.0, 1.02, -1.95], [0.5, 0.42, 0.18], Quat::from_rotation_x(-0.3)); // instruments
    kit.slab(DARK, [0.0, 1.02, -0.05], [1.5, 0.14, 0.5], Quat::IDENTITY); // the bench behind
    kit.slab(DARK, [0.0, 1.35, 0.98], [1.45, 1.35, 0.05], Quat::IDENTITY);
    kit.swept(span(0.78, [0.5, 0.45], 0.12, WHITE), Transform::from_xyz(0.0, 1.72, 5.0).with_rotation(spanwise));
    let fin = |h: f32, _: usize| if h > 0.55 { BELOW } else if h > 0.4 { LINE } else { WHITE };
    kit.swept(loft(&stations(0.0, 1.25, 0.12, &[0.4, 0.55, 1.15]), |h| airfoil((0.85 - 0.3 * h - 2.0 * round_end(1.25 - h, 0.1)).max(0.25), 0.13, 0.55 * h), fin, PAINTS), Transform::from_xyz(0.0, 1.72, 6.5).with_rotation(upright));
    kit.swept(loft(&stations(0.0, 0.7, 0.1, &[0.62]), |h| airfoil((0.65 - 0.3 * h - 2.0 * round_end(0.7 - h, 0.08)).max(0.2), 0.13, 0.4 * h), |_, _| BELOW, PAINTS), Transform::from_xyz(0.0, 1.72, 6.45).with_rotation(Quat::from_mat3(&Mat3::from_cols(Vec3::X, Vec3::Z, -Vec3::Y))));
    kit.bar(DARK, &[[0.0, 1.1, 6.7], [0.0, 0.82, 7.1]], 0.02); // keeps the tail rotor off the ground
    kit.bar(STEEL, &[[0.0, 2.7, -0.1], [0.0, 3.12, -0.1]], 0.06); // mast
    kit.bar(STEEL, &[[0.16, 2.72, -0.22], [0.12, 3.0, -0.18]], 0.018);
    kit.bar(STEEL, &[[-0.16, 2.72, -0.22], [-0.12, 3.0, -0.18]], 0.018);
    kit.bar(STEEL, &[[0.0, 1.76, 6.72], [0.26, 1.76, 6.72]], 0.05);
    kit.bar(STEEL, &[[-0.3, 0.98, -2.68], [-0.3, 0.98, -3.0]], 0.012);
}

fn build(mut commands: Commands, mut images: ResMut<Assets<Image>>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let coat = |r: f32, g: f32, b: f32| StandardMaterial { base_color: Color::srgb(r, g, b), perceptual_roughness: 0.32, clearcoat: 0.7, clearcoat_perceptual_roughness: 0.08, ..default() };
    let glass = materials.add(StandardMaterial { base_color: Color::srgba(0.05, 0.08, 0.09, 0.42), perceptual_roughness: 0.05, alpha_mode: AlphaMode::Blend, ..default() });
    let dark = materials.add(StandardMaterial { base_color: Color::srgb(0.035, 0.035, 0.04), perceptual_roughness: 0.6, ..default() });
    let steel = materials.add(StandardMaterial { base_color: Color::srgb(0.72, 0.72, 0.74), perceptual_roughness: 0.28, metallic: 1.0, ..default() });
    let white = materials.add(coat(0.87, 0.88, 0.88));
    // Seen through the windows from within: the paint's own shells, inside out.
    let lining = materials.add(StandardMaterial { base_color: Color::srgb(0.16, 0.155, 0.15), perceptual_roughness: 0.95, cull_mode: Some(Face::Front), ..default() });
    let [two, three] = [2, 3].map(|n| materials.add(StandardMaterial { base_color_texture: Some(images.add(smear(n))), alpha_mode: AlphaMode::Blend, unlit: true, cull_mode: None, ..default() }));
    let mut glow = |r: f32, g: f32, b: f32| materials.add(StandardMaterial { base_color: Color::BLACK, emissive: LinearRgba::rgb(r, g, b), ..default() });
    let lamps = [glow(6.0, 0.1, 0.05), glow(0.1, 5.0, 0.6), glow(5.0, 5.0, 4.6)];
    let bulb = meshes.add(Sphere::new(1.0).mesh().uv(10, 8));

    let mut dressed = |kit: Kit, below: StandardMaterial, line: StandardMaterial, meshes: &mut Assets<Mesh>, lined: bool| -> Vec<(Handle<Mesh>, Handle<StandardMaterial>)> {
        let looks = [white.clone(), materials.add(below), materials.add(line), glass.clone(), dark.clone(), steel.clone()];
        let mut all = Vec::new();
        for (of, (m, look)) in kit.0.into_iter().zip(looks).enumerate() {
            let Some(m) = m.map(|m| meshes.add(m)) else { continue };
            if lined && of <= LINE {
                all.push((m.clone(), lining.clone()));
            }
            all.push((m, look));
        }
        all
    };
    let put = |p: &mut ChildSpawnerCommands, parts: &[(Handle<Mesh>, Handle<StandardMaterial>)]| {
        for (m, look) in parts {
            p.spawn((Mesh3d(m.clone()), MeshMaterial3d(look.clone())));
        }
    };
    let lamp = |of: usize, at: [f32; 3], r: f32| (Mesh3d(bulb.clone()), MeshMaterial3d(lamps[of].clone()), Transform::from_translation(at.into()).with_scale(Vec3::splat(r)), NotShadowCaster);

    let mut kit = Kit::default();
    plane(&mut kit);
    let plane_parts = dressed(kit, coat(0.02, 0.1, 0.2), coat(0.9, 0.5, 0.06), &mut meshes, true);
    let mut kit = Kit::default();
    for k in 0..2 {
        blade(&mut kit, k as f32, 2.0, 0.1, 0.96, 0.14, Quat::from_rotation_z);
    }
    let prop_parts = dressed(kit, default(), coat(0.85, 0.7, 0.1), &mut meshes, false);
    let mut kit = Kit::default();
    helicopter(&mut kit);
    let heli_parts = dressed(kit, coat(0.42, 0.015, 0.03), coat(0.88, 0.58, 0.08), &mut meshes, true);
    let mut kit = Kit::default();
    kit.blob(STEEL, [0.0, 0.02, 0.0], [0.24, 0.09, 0.24]);
    for k in 0..3 {
        let q = Quat::from_rotation_y(k as f32 / 3.0 * TAU);
        kit.slab(DARK, (q * Vec3::new(0.45, 0.03, 0.0)).to_array(), [0.75, 0.05, 0.12], q);
    }
    let hub = dressed(kit, default(), default(), &mut meshes, false);
    let [prop_blur, main_blur, tail_blur] = [disc(0.14, 0.97), disc(0.6, 5.35), disc(0.1, 0.93)].map(|m| meshes.add(m));

    commands.spawn((Transform::default(), Visibility::Hidden, PlaneBody)).with_children(|p| {
        p.spawn((Transform::default(), Visibility::Inherited, Model(Kind::Aeroplane))).with_children(|p| {
            put(p, &plane_parts);
            p.spawn(lamp(0, [-5.6, 2.3, -0.7], 0.05));
            p.spawn(lamp(1, [5.6, 2.3, -0.7], 0.05));
            p.spawn(lamp(0, [0.0, 3.27, 4.1], 0.045)); // beacon on the fin
            p.spawn((Transform::from_xyz(0.0, 1.32, -3.98), Visibility::default(), Propeller)).with_children(|prop| {
                prop.spawn((Transform::default(), Visibility::Inherited, PropBlades)).with_children(|b| put(b, &prop_parts));
                prop.spawn((Mesh3d(prop_blur), MeshMaterial3d(two.clone()), Transform::from_rotation(Quat::from_rotation_x(FRAC_PI_2)), Visibility::Hidden, NotShadowCaster, PropDisc));
            });
        });
        p.spawn((Transform::default(), Visibility::Hidden, Model(Kind::Helicopter))).with_children(|p| {
            put(p, &heli_parts);
            p.spawn(lamp(0, [-0.8, 1.72, 4.78], 0.04));
            p.spawn(lamp(1, [0.8, 1.72, 4.78], 0.04));
            p.spawn(lamp(0, [0.0, 2.99, 7.15], 0.045));
            p.spawn(lamp(2, [0.0, 0.52, -1.5], 0.07)); // landing light
            p.spawn((Transform::from_xyz(0.0, 3.13, -0.1), Visibility::Inherited, Rotor { rate: 23.0, tail: false })).with_children(|r| {
                put(r, &hub);
                r.spawn((Mesh3d(main_blur), MeshMaterial3d(three), Transform::from_xyz(0.0, 0.05, 0.0), NotShadowCaster));
            });
            p.spawn((Transform::from_xyz(0.29, 1.76, 6.72), Visibility::Inherited, Rotor { rate: 37.0, tail: true })).with_children(|r| {
                r.spawn((Mesh3d(tail_blur), MeshMaterial3d(two), Transform::from_rotation(Quat::from_rotation_z(FRAC_PI_2)), NotShadowCaster));
            });
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_smooth_line_goes_through_its_keys_and_never_past_them() {
        let k = [(0.0, 1.0), (1.0, 3.0), (2.0, 3.0), (4.0, 0.0)];
        for (z, v) in k {
            assert!((soft(z, &k) - v).abs() < 1e-5, "{z}");
        }
        assert!((0..=400).map(|i| soft(i as f32 / 100.0, &k)).all(|v| (-1e-5..=3.00001).contains(&v)));
        assert_eq!((soft(-1.0, &k), soft(9.0, &k)), (1.0, 0.0));
    }
}
