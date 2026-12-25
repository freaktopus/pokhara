//! The bench every vehicle is built on: swept, turned and draped surfaces with smooth normals that break at real
//! edges, coloured per vertex, then shaded by how much sky each point sees (`Forge::settle`).
//!
//! Everything is seen from both sides (the material doesn't cull), so a panel is one sheet and nothing here cares
//! which way a face winds.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::math::{IVec3, Quat, Vec2, Vec3};

use super::paint::{self, Cell};

pub type Rgb = [f32; 3];

/// A quick hash for welding: the standard one took most of the time models take to build.
#[derive(Default)]
struct Quick(u64);

impl Hasher for Quick {
    fn finish(&self) -> u64 {
        self.0 ^ self.0 >> 29
    }
    fn write(&mut self, bytes: &[u8]) {
        for b in bytes.chunks(4) {
            self.write_u32(b.iter().fold(0, |n, b| n << 8 | *b as u32));
        }
    }
    fn write_u32(&mut self, n: u32) {
        self.0 = (self.0.rotate_left(5) ^ n as u64).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
}

type Welds<K> = HashMap<K, u32, BuildHasherDefault<Quick>>;

pub fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}
pub fn p2(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

/// What a face is made of: a finish (a cell of the shared atlas) and its colour. Body paint takes its colour from
/// the vehicle's tag instead (rides.wesl), so one mesh comes in every colour.
#[derive(Clone, Copy)]
pub struct Skin(pub Cell, pub Rgb);

pub const PAINT: Skin = Skin(Cell::Paint, [1.0; 3]);
pub const PLASTIC: Skin = Skin(Cell::Plastic, [0.075, 0.075, 0.08]);
pub const SATIN: Skin = Skin(Cell::Satin, [0.05, 0.05, 0.055]);
pub const RUBBER: Skin = Skin(Cell::Rubber, [0.045, 0.045, 0.045]);
pub const CHROME: Skin = Skin(Cell::Chrome, [0.86, 0.86, 0.87]);
pub const ALLOY: Skin = Skin(Cell::Alloy, [0.62, 0.63, 0.65]);
pub const CAST: Skin = Skin(Cell::Cast, [0.46, 0.47, 0.48]);
pub const IRON: Skin = Skin(Cell::Cast, [0.13, 0.13, 0.135]);
pub const VINYL: Skin = Skin(Cell::Vinyl, [0.055, 0.052, 0.05]);
pub const GLASS: Skin = Skin(Cell::Glass, [0.02, 0.025, 0.03]);

/// A corner's place in a textured cell, 0..1 across and down it.
pub type Map<'a> = &'a dyn Fn(f32, f32) -> Vec2;

#[derive(Clone)]
pub struct Forge {
    pub pos: Vec<[f32; 3]>,
    pub nrm: Vec<[f32; 3]>,
    pub uv: Vec<[f32; 2]>,
    pub col: Vec<[f32; 4]>,
    pub idx: Vec<u32>,
    /// 1 for close up; less rounds everything more coarsely and leaves out small parts (`fine`).
    pub detail: f32,
    /// Faces meeting at more than this (cosine) keep their edge.
    pub crease: f32,
    turn: Quat,
    at: Vec3,
}

impl Forge {
    pub fn new(detail: f32) -> Self {
        Forge { pos: Vec::new(), nrm: Vec::new(), uv: Vec::new(), col: Vec::new(), idx: Vec::new(), detail, crease: 0.75, turn: Quat::IDENTITY, at: Vec3::ZERO }
    }

    pub fn fine(&self) -> bool {
        self.detail > 0.6
    }

    /// `n` segments close up, fewer far off, at least `least`.
    pub fn n(&self, n: usize, least: usize) -> usize {
        // From very far even the least is more than shows.
        ((n as f32 * self.detail).round() as usize).max(if self.detail < 0.2 { least.div_ceil(2) } else { least })
    }

    /// Builds `f`'s parts turned by `turn` and set at `at`.
    pub fn set(&mut self, at: Vec3, turn: Quat, f: impl FnOnce(&mut Forge)) {
        let was = (self.turn, self.at);
        (self.at, self.turn) = (self.at + self.turn * at, self.turn * turn);
        f(self);
        (self.turn, self.at) = was;
    }

    /// One part: points, and triangles with their skins and the corners' places in the atlas.
    #[allow(clippy::type_complexity)]
    fn part(&mut self, pts: &[Vec3], tris: &[([u32; 3], Skin, [Vec2; 3])]) {
        let key = |p: Vec3| (p * 20_000.0).round().as_ivec3().to_array();
        let mut welded: Welds<[i32; 3]> = HashMap::with_capacity_and_hasher(pts.len(), Default::default());
        let id: Vec<u32> = pts
            .iter()
            .map(|p| {
                let n = welded.len() as u32;
                *welded.entry(key(*p)).or_insert(n)
            })
            .collect();
        let mut round: Vec<Vec<(Vec3, f32)>> = vec![Vec::new(); welded.len()];
        let mut faces = Vec::with_capacity(tris.len());
        for (t, skin, uv) in tris {
            let [a, b, c] = t.map(|i| pts[i as usize]);
            let n = (b - a).cross(c - a).normalize_or_zero();
            if n == Vec3::ZERO {
                continue;
            }
            for (k, q) in [(a, b, c), (b, c, a), (c, a, b)].into_iter().enumerate() {
                round[id[t[k] as usize] as usize].push((n, (q.1 - q.0).angle_between(q.2 - q.0)));
            }
            faces.push((t, skin, uv, n));
        }
        let mut made: Welds<[u32; 9]> = HashMap::with_capacity_and_hasher(pts.len(), Default::default());
        for (t, skin, uv, n) in faces {
            for k in 0..3 {
                let i = id[t[k] as usize];
                let smooth: Vec3 = round[i as usize].iter().filter(|(m, _)| m.dot(n) > self.crease).map(|(m, w)| *m * *w).sum();
                let smooth = smooth.normalize_or(n);
                let at = skin.0.place(uv[k]);
                let ([nx, ny, nz], [r, g, b]) = ((smooth * 500.0).round().as_ivec3().to_array(), skin.1.map(f32::to_bits));
                let code = [i, nx as u32, ny as u32, nz as u32, at.x.to_bits(), at.y.to_bits(), r, g, b];
                let next = self.pos.len() as u32;
                let j = *made.entry(code).or_insert(next);
                if j == next {
                    self.pos.push((self.at + self.turn * pts[t[k] as usize]).to_array());
                    self.nrm.push((self.turn * smooth).to_array());
                    self.uv.push(at.to_array());
                    let [r, g, b] = skin.1.map(paint::linear);
                    self.col.push([r, g, b, 1.0]);
                }
                self.idx.push(j);
            }
        }
    }

    /// A sheet of `nu` × `nv` quads through `p(u, v)`, u and v running 0..1, skinned quad by quad.
    pub fn sheet(&mut self, nu: usize, nv: usize, p: impl Fn(f32, f32) -> Vec3, skin: impl Fn(f32, f32) -> Skin) {
        self.mapped(nu, nv, p, skin, &|u, v| p2(u, v));
    }

    /// `sheet`, placing each corner in its textured cell with `map(u, v)`.
    pub fn mapped(&mut self, nu: usize, nv: usize, p: impl Fn(f32, f32) -> Vec3, skin: impl Fn(f32, f32) -> Skin, map: Map) {
        let at = |i: usize, n: usize| i as f32 / n as f32;
        let pts: Vec<Vec3> = (0..=nu).flat_map(|i| (0..=nv).map(move |j| (i, j))).map(|(i, j)| p(at(i, nu), at(j, nv))).collect();
        let w = nv as u32 + 1;
        let mut tris = Vec::with_capacity(nu * nv * 2);
        for i in 0..nu {
            for j in 0..nv {
                let s = skin((i as f32 + 0.5) / nu as f32, (j as f32 + 0.5) / nv as f32);
                // A map that starts again at some quad's edge stays on each quad's own side there.
                let uv = |di: f32, dj: f32| {
                    let place = |di: f32, dj: f32| map((i as f32 + di) / nu as f32, (j as f32 + dj) / nv as f32);
                    let (on, inside) = (place(di, dj), place(di.clamp(0.001, 0.999), dj.clamp(0.001, 0.999)));
                    if on.distance_squared(inside) < 4e-4 { on } else { inside }
                };
                let (a, b, c, d) = (uv(0.0, 0.0), uv(0.0, 1.0), uv(1.0, 0.0), uv(1.0, 1.0));
                let k = i as u32 * w + j as u32;
                // Split along the shorter diagonal, which follows a curved surface better.
                let q = [k, k + 1, k + w, k + w + 1];
                let len = |m: u32, n: u32| pts[m as usize].distance_squared(pts[n as usize]);
                if len(q[1], q[2]) <= len(q[0], q[3]) {
                    tris.push(([q[0], q[2], q[1]], s, [a, c, b]));
                    tris.push(([q[1], q[2], q[3]], s, [b, c, d]));
                } else {
                    tris.push(([q[0], q[2], q[3]], s, [a, c, d]));
                    tris.push(([q[0], q[3], q[1]], s, [a, d, b]));
                }
            }
        }
        self.part(&pts, &tris);
    }

    /// A pipe of radius `r(t)` along `path` (smoothed unless `straight`), `sides` round, its ends closed.
    pub fn pipe(&mut self, path: &[Vec3], r: impl Fn(f32) -> f32, sides: usize, skin: Skin) {
        let (sides, m) = (self.n(sides, 4), if path.len() > 2 { self.n((path.len() - 1) * 6, path.len() - 1) } else { 1 });
        let at = |t: f32| if path.len() > 2 { curve(path, t) } else { path[0].lerp(path[1], t) };
        self.sweep(&at, m, &|t, a| p2(a.cos(), a.sin()) * r(t), sides, &|_, _| skin, true);
    }

    /// Sweeps a closed outline `ring(t, angle)` along `path(t)`, upright where it can be, closing the ends if `cap`.
    /// The outline's x runs to the left of the path and its y up from it; `skin(t, angle)`.
    pub fn sweep(&mut self, path: &dyn Fn(f32) -> Vec3, m: usize, ring: &dyn Fn(f32, f32) -> Vec2, sides: usize, skin: &dyn Fn(f32, f32) -> Skin, cap: bool) {
        let frame = |t: f32| {
            let e = 0.5 / m.max(8) as f32;
            let along = (path((t + e).min(1.0)) - path((t - e).max(0.0))).normalize_or(Vec3::Z);
            let side = if along.y.abs() > 0.98 { Vec3::X } else { Vec3::Y.cross(along).normalize() };
            let side = (side - along * side.dot(along)).normalize();
            (side, along.cross(side))
        };
        let along = |u: f32| if cap { ((u * (m + 2) as f32 - 1.0) / m as f32).clamp(0.0, 1.0) } else { u };
        let p = |u: f32, v: f32| {
            let (t, k) = (along(u), if cap && (u <= 0.0 || u >= 1.0) { 0.0 } else { 1.0 });
            let (side, up) = frame(t);
            let o = ring(t, v * TAU) * k;
            path(t) + side * o.x + up * o.y
        };
        self.sheet(if cap { m + 2 } else { m }, sides, p, |u, v| skin(along(u), v * TAU));
    }

    /// A shape turned about the x axis: `profile` in (radius, x), each step with its own skin.
    pub fn turned(&mut self, profile: &[(f32, f32)], sides: usize, skin: impl Fn(usize) -> Skin) {
        let m = profile.len() - 1;
        let sides = self.n(sides, 6);
        self.sheet(
            m,
            sides,
            |u, v| {
                let (r, x) = profile[(u * m as f32).round() as usize];
                let (s, c) = (v * TAU).sin_cos();
                Vec3::new(x, r * c, r * s)
            },
            |u, _| skin((u * m as f32) as usize),
        );
    }

    /// A box with bevelled edges: half-size `half`, bevel `b`.
    pub fn block(&mut self, at: Vec3, half: Vec3, b: f32, skin: Skin) {
        self.block_r(at, half, b, Quat::IDENTITY, skin);
    }

    pub fn block_r(&mut self, at: Vec3, half: Vec3, b: f32, turn: Quat, skin: Skin) {
        let b = b.min(half.min_element() * 0.98);
        let inner = half - Vec3::splat(b);
        let k = if b > 0.006 && self.fine() { 2 } else { 1 };
        // Each face a grid whose border curls over the edge, so neighbours share a smooth bevel.
        self.set(at, turn, |f| {
            for axis in 0..3 {
                for s in [-1.0f32, 1.0] {
                    let m = 2 * k + 1;
                    let face = |u: f32, v: f32| {
                        let edge = |t: f32| {
                            let i = (t * m as f32).round() as usize;
                            let (side, j) = if i <= k { (-1.0, k - i) } else { (1.0, i - k - 1) };
                            (side, j as f32 / k as f32 * FRAC_PI_2 / 2.0)
                        };
                        let ((su, au), (sv, av)) = (edge(u), edge(v));
                        let n = Vec3::new(su * au.tan(), sv * av.tan(), 1.0).normalize();
                        let c = Vec3::new(su * [inner.y, inner.z, inner.x][axis], sv * [inner.z, inner.x, inner.y][axis], [inner.x, inner.y, inner.z][axis]) + n * b;
                        let c = Vec3::new(c.x, c.y, c.z * s);
                        match axis {
                            0 => Vec3::new(c.z, c.x, c.y),
                            1 => Vec3::new(c.y, c.z, c.x),
                            _ => c,
                        }
                    };
                    f.sheet(m, m, face, |_, _| skin);
                }
            }
        });
    }

    /// An ellipsoid.
    pub fn ball(&mut self, at: Vec3, half: Vec3, skin: Skin) {
        let (a, b) = (self.n(10, 4), self.n(16, 6));
        self.sheet(
            a,
            b,
            |u, v| {
                let ((s, c), (t, d)) = (((u - 0.5) * std::f32::consts::PI).sin_cos(), (v * TAU).sin_cos());
                at + Vec3::new(c * d, s, c * t) * half
            },
            |_, _| skin,
        );
    }

    /// A panel with corners `q` (in order round it) on a flat map of a surface, its corners rounded by `round`
    /// (0 square to 1 a disc), draped onto the surface with `onto`.
    pub fn panel(&mut self, q: [Vec2; 4], round: f32, n: (usize, usize), onto: impl Fn(Vec2) -> Vec3, skin: Skin) {
        self.lens(q, round, n, onto, Vec3::ZERO, 0.0, skin);
    }

    /// `panel`, bulging by `swell` metres in the middle along `out`: lenses.
    #[allow(clippy::too_many_arguments)]
    pub fn lens(&mut self, q: [Vec2; 4], round: f32, n: (usize, usize), onto: impl Fn(Vec2) -> Vec3, out: Vec3, swell: f32, skin: Skin) {
        let bulge = |u: f32, v: f32| (1.0 - (2.0 * u - 1.0).powi(4)) * (1.0 - (2.0 * v - 1.0).powi(4));
        let (us, vs) = (spaced(n.0, |t| onto(squircle(q, round, t, 0.5))), spaced(n.1, |t| onto(squircle(q, round, 0.5, t))));
        let at = |k: f32, s: &[f32]| {
            let k = k * (s.len() - 1) as f32;
            let i = (k as usize).min(s.len() - 2);
            lerp(s[i], s[i + 1], k - i as f32)
        };
        self.mapped(n.0, n.1, |u, v| { let (u, v) = (at(u, &us), at(v, &vs)); onto(squircle(q, round, u, v)) + out * swell * bulge(u, v) }, |_, _| skin, &|u, v| square(round, at(u, &us), at(v, &vs)));
    }

    /// `panel` with a thickness: its edges run `inward`, so a cowl or a fin looks solid from any side.
    pub fn blade(&mut self, q: [Vec2; 4], round: f32, n: (usize, usize), onto: impl Fn(Vec2) -> Vec3, inward: Vec3, skin: Skin) {
        self.panel(q, round, n, &onto, skin);
        self.sheet(
            4 * n.0.max(n.1),
            1,
            |t, k| {
                let (side, s) = ((t * 4.0) as usize % 4, (t * 4.0).fract());
                let (u, v) = [(s, 0.0), (1.0, s), (1.0 - s, 1.0), (0.0, 1.0 - s)][side];
                onto(squircle(q, round, u, v)) + inward * k
            },
            |_, _| skin,
        );
    }

    /// Our emblem, `r` in radius, at `at` facing `turn`'s +z.
    pub fn emblem(&mut self, at: Vec3, turn: Quat, r: f32) {
        if self.fine() {
            self.set(at, turn, |f| f.mapped(1, 20, |u, t| { let (s, c) = (t * TAU).sin_cos(); v(r * u * c, r * u * s, 0.001) }, |_, _| Skin(Cell::Emblem, [0.9, 0.9, 0.92]), &|u, t| { let (s, c) = (t * TAU).sin_cos(); p2(0.5 + 0.5 * u * c, 0.5 - 0.5 * u * s) }));
        }
    }

    /// A sheet filling four edges: `front` and `back` run left to right, `left` and `right` front to back, each 0..1;
    /// raised by `bulge(u, t)` in between (Coons patch).
    #[allow(clippy::too_many_arguments)]
    pub fn patch(&mut self, n: (usize, usize), front: &dyn Fn(f32) -> Vec3, back: &dyn Fn(f32) -> Vec3, left: &dyn Fn(f32) -> Vec3, right: &dyn Fn(f32) -> Vec3, bulge: &dyn Fn(f32, f32) -> Vec3, skin: Skin) {
        let p = patch(front, back, left, right, bulge);
        self.sheet(n.0, n.1, p, |_, _| skin);
    }

    /// A line of width `w` along `path` on a flat map of a surface, draped with `onto`: seams, seals, stitching.
    pub fn line(&mut self, path: &[Vec2], w: f32, smooth: bool, onto: impl Fn(Vec2) -> Vec3, skin: Skin) {
        let m = if smooth { self.n((path.len() - 1) * 6, path.len() - 1) } else { (path.len() - 1) * self.n(4, 1) };
        let k = path.len() - 1;
        let at = |t: f32| {
            if smooth {
                return flat_curve(path, t);
            }
            let s = t.clamp(0.0, 1.0) * k as f32;
            let i = (s as usize).min(k - 1);
            path[i].lerp(path[i + 1], s - i as f32)
        };
        let e = 0.25 / m as f32;
        self.sheet(
            m,
            1,
            |t, s| {
                let along = (at((t + e).min(1.0)) - at((t - e).max(0.0))).normalize_or(Vec2::X);
                onto(at(t) + along.perp() * w * (s - 0.5))
            },
            |_, _| skin,
        );
    }

    /// A flat plate cut to `outline` (in its own x, y), `thick` deep along z, set at `at` and turned by `turn`.
    pub fn plate(&mut self, at: Vec3, turn: Quat, outline: &[Vec2], thick: f32, skin: Skin) {
        let ring: Vec<[f32; 2]> = outline.iter().map(|p| p.to_array()).collect();
        let n = ring.len() as u32;
        let h = thick / 2.0;
        let pts: Vec<Vec3> = [h, -h].iter().flat_map(|z| outline.iter().map(move |p| p.extend(*z))).collect();
        let o = [Vec2::ZERO; 3];
        let mut tris = Vec::new();
        for [a, b, c] in saptara_sim::shape::triangulate(&ring) {
            let t = [a as u32, b as u32, c as u32];
            tris.push((t, skin, o));
            tris.push(([t[0] + n, t[2] + n, t[1] + n], skin, o));
        }
        for i in 0..n {
            let j = (i + 1) % n;
            tris.push(([i, i + n, j], skin, o));
            tris.push(([j, i + n, j + n], skin, o));
        }
        self.set(at, turn, |f| f.part(&pts, &tris));
    }

    /// Adds another model, turned and set in place.
    pub fn add(&mut self, other: &Forge, at: Vec3, turn: Quat) {
        let base = self.pos.len() as u32;
        self.pos.extend(other.pos.iter().map(|p| (at + turn * Vec3::from(*p)).to_array()));
        self.nrm.extend(other.nrm.iter().map(|n| (turn * Vec3::from(*n)).to_array()));
        self.uv.extend_from_slice(&other.uv);
        self.col.extend_from_slice(&other.col);
        self.idx.extend(other.idx.iter().map(|i| i + base));
    }

    /// `build`'s model at `detail`.
    pub fn of(detail: f32, build: impl FnOnce(&mut Forge)) -> Forge {
        let mut f = Forge::new(detail);
        build(&mut f);
        f
    }

    /// A wheel round its axle at the origin, shaded and dusted evenly all round, for it turns.
    pub fn wheel(detail: f32, build: fn(&mut Forge)) -> Forge {
        let mut f = [Forge::of(detail, |f| f.set(Vec3::Y * 0.5, Quat::IDENTITY, build))];
        Forge::settle(&mut f, &[], 1.0);
        let [mut f] = f;
        f.pos.iter_mut().for_each(|p| p[1] -= 0.5);
        f
    }

    /// Finishes the parts of a model standing on the ground at y 0: each vertex keeps in its alpha how much of the
    /// sky it sees past them all (and `cast`, whatever else stands round) and the ground, and takes the road's
    /// `dust` the lower it sits.
    pub fn settle(parts: &mut [Forge], cast: &[Forge], dust: f32) {
        let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
        for p in parts.iter().chain(cast).flat_map(|c| &c.pos) {
            (lo, hi) = (lo.min(Vec3::from(*p)), hi.max(Vec3::from(*p)));
        }
        const N: i32 = 56;
        let cell = (hi - lo).max_element() / (N - 6) as f32;
        let lo = lo - Vec3::splat(cell * 3.0);
        let mut full = vec![false; (N * N * N) as usize];
        let slot = |p: Vec3| {
            let i = ((p - lo) / cell).floor().as_ivec3();
            (i.min_element() >= 0 && i.max_element() < N).then(|| ((i.y * N + i.z) * N + i.x) as usize)
        };
        for c in parts.iter().chain(cast) {
            for t in c.idx.as_chunks::<3>().0 {
                let [a, b, d] = t.map(|i| Vec3::from(c.pos[i as usize]));
                let n = ((a.distance(b).max(a.distance(d)).max(b.distance(d)) / cell * 1.6).ceil() as i32).max(1);
                for i in 0..=n {
                    for j in 0..=n - i {
                        if let Some(s) = slot(a + (b - a) * (i as f32 / n as f32) + (d - a) * (j as f32 / n as f32)) {
                            full[s] = true;
                        }
                    }
                }
            }
        }
        // How far each voxel sees in each of a few directions, worked out once per voxel, not per vertex.
        const RAYS: usize = 32;
        const STEPS: usize = 16;
        let rays: [Vec3; RAYS] = std::array::from_fn(|k| {
            let (y, a) = (1.0 - (2 * k + 1) as f32 / RAYS as f32, k as f32 * 2.399_963);
            let r = (1.0 - y * y).sqrt();
            Vec3::new(r * a.cos(), y, r * a.sin())
        });
        let paths: Vec<[[i32; 3]; STEPS]> = rays.iter().map(|d| std::array::from_fn(|k| (*d * (k + 1) as f32).round().as_ivec3().to_array())).collect();
        let ground = (-lo.y / cell).floor() as i32;
        let mut views: Vec<Option<Box<[f32; RAYS]>>> = vec![None; full.len()];
        let mut seen = |p: Vec3, n: Vec3| {
            let at = ((p + n * cell * 1.4 - lo) / cell).floor().as_ivec3().clamp(IVec3::ZERO, IVec3::splat(N - 1));
            let view = views[((at.y * N + at.z) * N + at.x) as usize].get_or_insert_with(|| {
                Box::new(std::array::from_fn(|k| {
                    for (step, d) in paths[k].iter().enumerate() {
                        let [x, y, z] = [at.x + d[0], at.y + d[1], at.z + d[2]];
                        if y < ground {
                            return 0.45; // the ground: lit, but not the sky
                        }
                        if x < 0 || y < 0 || z < 0 || x >= N || y >= N || z >= N {
                            return 1.0;
                        }
                        if full[((y * N + z) * N + x) as usize] {
                            return step as f32 / STEPS as f32 * 0.6;
                        }
                    }
                    1.0
                }))
            });
            let (mut open, mut all) = (0.0, 0.0);
            for (d, left) in rays.iter().zip(view.iter()) {
                let w = d.dot(n).max(0.0);
                (open, all) = (open + w * left, all + w);
            }
            open / all.max(1e-6)
        };
        for part in parts {
            for k in 0..part.pos.len() {
                let (p, n) = (Vec3::from(part.pos[k]), Vec3::from(part.nrm[k]));
                let sky = seen(p, n).max(seen(p, -n));
                let c = &mut part.col[k];
                c[3] = (0.12 + sky * 1.05).min(1.0);
                let grime = saptara_sim::seed::noise(p.x * 9.0 + p.z * 13.0, p.y * 17.0 + p.x * 5.0, 4096, 9);
                let low = (1.0 - p.y / 0.75).clamp(0.0, 1.0).powi(2);
                let film = dust * (low * (0.16 + 0.5 * grime) + 0.03 * grime + 0.10 * n.y.max(0.0) * low.sqrt());
                let cell = Cell::at(part.uv[k]);
                if cell == Cell::Paint {
                    *c = [film.min(0.8), 1.0, 0.0, c[3]]; // the shader dusts the paint
                } else if cell.takes_dust() {
                    for (c, d) in c.iter_mut().zip(paint::DUST) {
                        *c += (d - *c) * film.min(0.8);
                    }
                }
            }
        }
    }
}

/// `Forge::patch`'s surface at (u front to back, t left to right).
pub fn patch<'a>(front: &'a dyn Fn(f32) -> Vec3, back: &'a dyn Fn(f32) -> Vec3, left: &'a dyn Fn(f32) -> Vec3, right: &'a dyn Fn(f32) -> Vec3, bulge: &'a dyn Fn(f32, f32) -> Vec3) -> impl Fn(f32, f32) -> Vec3 + 'a {
    move |u, t| {
        let corners = front(0.0).lerp(front(1.0), t).lerp(back(0.0).lerp(back(1.0), t), u);
        front(t).lerp(back(t), u) + left(u).lerp(right(u), t) - corners + bulge(u, t)
    }
}

/// `n` steps along `p`, closer where it bends, so a panel round a corner hugs the body under it.
fn spaced(n: usize, p: impl Fn(f32) -> Vec3) -> Vec<f32> {
    const FINE: usize = 48;
    let pts: [Vec3; FINE + 1] = std::array::from_fn(|k| p(k as f32 / FINE as f32));
    let long: f32 = pts.windows(2).map(|w| w[0].distance(w[1])).sum();
    let mut sum = [0.0; FINE + 1];
    for k in 1..=FINE {
        let along = (pts[k] - pts[k - 1]).normalize_or_zero();
        let bend = if k > 1 { along.distance((pts[k - 1] - pts[k - 2]).normalize_or(along)) } else { 0.0 };
        sum[k] = sum[k - 1] + pts[k].distance(pts[k - 1]) / long.max(1e-6) + bend;
    }
    (0..=n)
        .map(|j| {
            let want = sum[FINE] * j as f32 / n as f32;
            let k = sum.partition_point(|s| *s < want).clamp(1, FINE);
            (k as f32 - 1.0 + ((want - sum[k - 1]) / (sum[k] - sum[k - 1]).max(1e-9)).clamp(0.0, 1.0)) / FINE as f32
        })
        .collect()
}

/// The corner map `panel` lays over a square: (u, v) in 0..1 to the panel's rounded outline between corners `q`.
fn squircle(q: [Vec2; 4], round: f32, u: f32, v: f32) -> Vec2 {
    let s = square(round, u, v);
    q[0].lerp(q[1], s.x).lerp(q[3].lerp(q[2], s.x), s.y)
}

fn square(round: f32, u: f32, v: f32) -> Vec2 {
    let (x, y) = (2.0 * u - 1.0, 2.0 * v - 1.0);
    p2(x * (1.0 - round * y * y / 2.0).sqrt(), y * (1.0 - round * x * x / 2.0).sqrt()) * 0.5 + Vec2::splat(0.5)
}

/// A smooth curve through `pts` at `t` 0..1 (Catmull-Rom).
pub fn curve(pts: &[Vec3], t: f32) -> Vec3 {
    let n = pts.len() - 1;
    let s = t.clamp(0.0, 1.0) * n as f32;
    let i = (s as usize).min(n - 1);
    let f = s - i as f32;
    let at = |k: isize| {
        let k = i as isize + k;
        if k < 0 {
            pts[0] * 2.0 - pts[1]
        } else if k > n as isize {
            pts[n] * 2.0 - pts[n - 1]
        } else {
            pts[k as usize]
        }
    };
    let (a, b, c, d) = (at(-1), at(0), at(1), at(2));
    (b * 2.0 + (c - a) * f + (a * 2.0 - b * 5.0 + c * 4.0 - d) * f * f + (b * 3.0 - a - c * 3.0 + d) * f * f * f) * 0.5
}

pub fn flat_curve(pts: &[Vec2], t: f32) -> Vec2 {
    let n = pts.len() - 1;
    let s = t.clamp(0.0, 1.0) * n as f32;
    let i = (s as usize).min(n - 1);
    let at = |k: usize| pts[k.min(n)].extend(0.0);
    let four = [if i == 0 { at(0) * 2.0 - at(1) } else { at(i - 1) }, at(i), at(i + 1), if i + 2 > n { at(n) * 2.0 - at(n - 1) } else { at(i + 2) }];
    curve(&four, (1.0 + s - i as f32) / 3.0).truncate()
}

/// A smooth value through `(x, value)` keys without overshoot (monotone cubic), flat beyond the ends.
pub fn key(x: f32, k: &[(f32, f32)]) -> f32 {
    let n = k.len();
    if x <= k[0].0 {
        return k[0].1;
    }
    if x >= k[n - 1].0 {
        return k[n - 1].1;
    }
    let i = k.windows(2).position(|w| x <= w[1].0).unwrap_or(n - 2);
    let slope = |i: usize| (k[i + 1].1 - k[i].1) / (k[i + 1].0 - k[i].0);
    let tangent = |i: usize| {
        if i == 0 {
            return slope(0);
        }
        if i == n - 1 {
            return slope(n - 2);
        }
        let (a, b) = (slope(i - 1), slope(i));
        if a * b <= 0.0 { 0.0 } else { 2.0 * a * b / (a + b) }
    };
    let h = k[i + 1].0 - k[i].0;
    let t = (x - k[i].0) / h;
    let (m0, m1) = (tangent(i) * h, tangent(i + 1) * h);
    let (t2, t3) = (t * t, t * t * t);
    k[i].1 * (2.0 * t3 - 3.0 * t2 + 1.0) + m0 * (t3 - 2.0 * t2 + t) + k[i + 1].1 * (3.0 * t2 - 2.0 * t3) + m1 * (t3 - t2)
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
