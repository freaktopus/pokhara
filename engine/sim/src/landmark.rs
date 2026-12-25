//! Pokhara's landmarks as plain geometry (content/landmarks.json says where they stand): built from boxes, beams,
//! lathed profiles and extruded outlines, with a reusable pagoda builder (plinth, tiers, struts, roofs, pinnacle)
//! and stupa builder (terraces, dome, harmika, spire, umbrella). No engine here, so tests count every landmark's
//! triangles and draw calls and check its height against the real one; `game/src/landmarks.rs` makes the meshes.
//!
//! Each landmark is built in its own frame: metres, y up from its foot (0 is the ground, the island's top or the
//! lake), its front facing -z. The game turns it to its real bearing and sets it at its real place.

use std::f32::consts::{FRAC_PI_4, PI, SQRT_2, TAU};
use std::ops::{Add, Mul, Neg, Sub};

use crate::seed::hash;
use crate::shape::{self, P};

/// A point or direction in a landmark's frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V(pub f32, pub f32, pub f32);

impl V {
    pub const Y: V = V(0.0, 1.0, 0.0);

    pub fn dot(self, o: V) -> f32 {
        self.0 * o.0 + self.1 * o.1 + self.2 * o.2
    }

    pub fn cross(self, o: V) -> V {
        V(self.1 * o.2 - self.2 * o.1, self.2 * o.0 - self.0 * o.2, self.0 * o.1 - self.1 * o.0)
    }

    pub fn len(self) -> f32 {
        self.dot(self).sqrt()
    }

    /// The unit vector along `self` (up, for a zero vector).
    pub fn norm(self) -> V {
        let l = self.len();
        if l > 1e-9 { self * (1.0 / l) } else { V::Y }
    }

    pub fn lerp(self, o: V, t: f32) -> V {
        self + (o - self) * t
    }

    fn arr(self) -> [f32; 3] {
        [self.0, self.1, self.2]
    }
}

impl Add for V {
    type Output = V;
    fn add(self, o: V) -> V {
        V(self.0 + o.0, self.1 + o.1, self.2 + o.2)
    }
}

impl Sub for V {
    type Output = V;
    fn sub(self, o: V) -> V {
        V(self.0 - o.0, self.1 - o.1, self.2 - o.2)
    }
}

impl Mul<f32> for V {
    type Output = V;
    fn mul(self, k: f32) -> V {
        V(self.0 * k, self.1 * k, self.2 * k)
    }
}

impl Neg for V {
    type Output = V;
    fn neg(self) -> V {
        V(-self.0, -self.1, -self.2)
    }
}

/// A linear vertex colour.
pub type C = [f32; 4];

/// A colour as written (sRGB, 0..1), made linear for the vertex colours.
pub fn rgb(r: f32, g: f32, b: f32) -> C {
    let lin = |c: f32| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
    [lin(r), lin(g), lin(b), 1.0]
}

fn shade(c: C, k: f32) -> C {
    [c[0] * k, c[1] * k, c[2] * k, c[3]]
}

/// The city's photographed surfaces (engine/game textures.rs `look::skin`), told by a matte colour's alpha.
pub const PLASTER: f32 = 10.0;
pub const CONCRETE: f32 = 12.0;
pub const PAVERS: f32 = 17.0;
pub const DIRT: f32 = 19.0;
pub const WOOD: f32 = 22.0;
pub const BARK: f32 = 23.0;
pub const STONE: f32 = 24.0;

fn skin(c: C, kind: f32) -> C {
    [c[0], c[1], c[2], kind]
}

/// Which material a triangle is drawn with. Each one a landmark uses is one draw call.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Paint {
    /// Painted plaster, brick, stone, wood and tile, by vertex colour.
    Matte = 0,
    /// Gilt copper and sheet metal (a metal roof is grey metal).
    Metal = 1,
    /// Lamps, which glow.
    Glow = 2,
    /// Prayer flags, which flutter in the shared wind: uv is (metres along the string, 0 on the cord to 1 at the hem).
    Flags = 3,
    /// Leaf cards on the trees (the city's foliage texture), uv across each card.
    Leaves = 4,
}

pub const PAINTS: [Paint; 5] = [Paint::Matte, Paint::Metal, Paint::Glow, Paint::Flags, Paint::Leaves];

/// One material's merged mesh.
#[derive(Default, Clone, Debug)]
pub struct Part {
    pub pos: Vec<[f32; 3]>,
    pub nrm: Vec<[f32; 3]>,
    pub uv: Vec<[f32; 2]>,
    pub col: Vec<[f32; 4]>,
    pub idx: Vec<u32>,
}

/// A landmark's meshes, one per material, and what vehicles can't drive through.
#[derive(Default, Debug)]
pub struct Model {
    pub parts: [Part; 5],
    /// Outlines in the landmark's frame, (x, z), with their heights.
    pub footprint: Vec<(Vec<P>, f32)>,
    /// Ghat and outer edge of the deck in this same frame, for approaching boats.
    pub jetty: Option<[P; 2]>,
    /// The tip of the structure itself (not its trees or flags), metres above its foot.
    top: f32,
    /// While set, what is built is setting (trees, the island), not the landmark: it doesn't count in `top`.
    setting: bool,
}

/// How far to the horizontal, by angle `a` round the vertical axis (0 points to -z, the front; growing clockwise
/// seen from above, so π/2 is +x).
fn radial(a: f32) -> V {
    V(a.sin(), 0.0, -a.cos())
}

impl Model {
    pub fn draw_calls(&self) -> usize {
        self.parts.iter().filter(|p| !p.idx.is_empty()).count()
    }

    pub fn triangles(&self) -> usize {
        self.parts.iter().map(|p| p.idx.len() / 3).sum()
    }

    /// Foot to tip of the structure, metres.
    pub fn height(&self) -> f32 {
        self.top
    }

    fn vert(&mut self, paint: Paint, p: V, n: V, uv: [f32; 2], c: C) -> u32 {
        if !self.setting && matches!(paint, Paint::Matte | Paint::Metal | Paint::Glow) {
            self.top = self.top.max(p.1);
        }
        let part = &mut self.parts[paint as usize];
        part.pos.push(p.arr());
        part.nrm.push(n.arr());
        part.uv.push(uv);
        part.col.push(c);
        part.pos.len() as u32 - 1
    }

    /// A triangle facing along its first vertex's normal, whichever way it was listed.
    fn tri(&mut self, paint: Paint, a: u32, b: u32, c: u32) {
        let part = &mut self.parts[paint as usize];
        let p = |i: u32| {
            let v = part.pos[i as usize];
            V(v[0], v[1], v[2])
        };
        let n = part.nrm[a as usize];
        let face = (p(b) - p(a)).cross(p(c) - p(a));
        if face.dot(V(n[0], n[1], n[2])) < 0.0 {
            part.idx.extend_from_slice(&[a, c, b]);
        } else {
            part.idx.extend_from_slice(&[a, b, c]);
        }
    }

    fn quad_uv(&mut self, paint: Paint, q: [V; 4], n: V, uv: [[f32; 2]; 4], c: C) {
        let v = [0, 1, 2, 3].map(|k| self.vert(paint, q[k], n, uv[k], c));
        self.tri(paint, v[0], v[1], v[2]);
        self.tri(paint, v[0], v[2], v[3]);
    }

    /// A flat four-cornered face (corners in order round it) facing `n`.
    fn quad(&mut self, paint: Paint, q: [V; 4], n: V, c: C) {
        self.quad_uv(paint, q, n, [[0.0; 2]; 4], c);
    }

    /// A box round `c` with half-extent vectors `x`, `y` and `z` (at right angles); its underside darker.
    fn block(&mut self, paint: Paint, c: V, x: V, y: V, z: V, col: C) {
        for (n, a, b, k) in [(x, y, z, 1.0), (-x, y, z, 1.0), (z, x, y, 1.0), (-z, x, y, 1.0), (y, x, z, 1.0), (-y, x, z, 0.6)] {
            let o = c + n;
            self.quad(paint, [o - a - b, o + a - b, o + a + b, o - a + b], n.norm(), shade(col, k));
        }
    }

    /// An upright box from `lo` to `hi` (opposite corners).
    fn cuboid(&mut self, paint: Paint, lo: V, hi: V, col: C) {
        let h = (hi - lo) * 0.5;
        self.block(paint, (lo + hi) * 0.5, V(h.0, 0.0, 0.0), V(0.0, h.1, 0.0), V(0.0, 0.0, h.2), col);
    }

    /// A square box centred on the vertical axis through `at`, `half` wide each way, from `y0` to `y1`.
    fn slab(&mut self, paint: Paint, at: V, half: f32, y0: f32, y1: f32, col: C) {
        self.cuboid(paint, V(at.0 - half, y0, at.2 - half), V(at.0 + half, y1, at.2 + half), col);
    }

    /// A square beam `w` thick from `a` to `b`.
    fn beam(&mut self, paint: Paint, a: V, b: V, w: f32, col: C) {
        let axis = (b - a) * 0.5;
        let side = if axis.norm().1.abs() > 0.95 { V(1.0, 0.0, 0.0) } else { axis.cross(V::Y).norm() };
        let up = side.cross(axis).norm();
        self.block(paint, (a + b) * 0.5, side * (w / 2.0), axis, up * (w / 2.0), col);
    }

    /// A solid of revolution round the upright axis through `at`: `profile` is (radius, height) from the bottom up,
    /// `sides` round from angle `phase`. Smooth normals for domes and bells; flat facets for roofs and plinths. A
    /// four-sided one turned by π/4 is a square with its sides along x and z (its radius the half-diagonal).
    #[allow(clippy::too_many_arguments)]
    fn lathe(&mut self, paint: Paint, at: V, profile: &[(f32, f32)], sides: usize, phase: f32, smooth: bool, colour: &dyn Fn(usize) -> C) {
        // Each segment's outward normal in (radial, up), from its slope.
        let seg: Vec<(f32, f32)> = profile
            .windows(2)
            .map(|w| {
                let (dr, dy) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
                let l = (dr * dr + dy * dy).sqrt().max(1e-6);
                (dy / l, -dr / l)
            })
            .collect();
        for s in 0..seg.len() {
            let ((r0, y0), (r1, y1)) = (profile[s], profile[s + 1]);
            // A point's normal: its segment's, or for smooth shading the mean with the next or last segment.
            let normal = |k: usize, a: f32, mid: f32| {
                let (nr, ny) = if !smooth {
                    seg[s]
                } else {
                    let other = if k == s { s.saturating_sub(1) } else { (s + 1).min(seg.len() - 1) };
                    ((seg[s].0 + seg[other].0) / 2.0, (seg[s].1 + seg[other].1) / 2.0)
                };
                (radial(if smooth { a } else { mid }) * nr + V::Y * ny).norm()
            };
            let col = colour(s);
            for j in 0..sides {
                let (a0, a1) = (phase + j as f32 / sides as f32 * TAU, phase + (j + 1) as f32 / sides as f32 * TAU);
                let mid = (a0 + a1) / 2.0;
                let p = |r: f32, y: f32, a: f32| at + radial(a) * r + V::Y * y;
                let q = [(r0, y0, a0, s), (r1, y1, a0, s + 1), (r1, y1, a1, s + 1), (r0, y0, a1, s)];
                let v = q.map(|(r, y, a, k)| self.vert(paint, p(r, y, a), normal(k, a, mid), [0.0; 2], col));
                if r1 > 1e-4 {
                    self.tri(paint, v[0], v[1], v[2]);
                }
                if r0 > 1e-4 {
                    self.tri(paint, v[0], v[2], v[3]);
                }
            }
        }
    }

    /// A flat round (or `sides`-cornered) lid at height `y`, facing up or down.
    #[allow(clippy::too_many_arguments)]
    fn disc(&mut self, paint: Paint, at: V, r: f32, y: f32, sides: usize, phase: f32, up: bool, col: C) {
        let n = if up { V::Y } else { -V::Y };
        let c = self.vert(paint, at + V::Y * y, n, [0.0; 2], col);
        for j in 0..sides {
            let (a0, a1) = (phase + j as f32 / sides as f32 * TAU, phase + (j + 1) as f32 / sides as f32 * TAU);
            let p0 = self.vert(paint, at + radial(a0) * r + V::Y * y, n, [0.0; 2], col);
            let p1 = self.vert(paint, at + radial(a1) * r + V::Y * y, n, [0.0; 2], col);
            self.tri(paint, c, p0, p1);
        }
    }

    /// An outline (x, z) raised from `y0` to `y1`: its sides, and its top when `top` is given.
    fn extrude(&mut self, paint: Paint, ring: &[P], y0: f32, y1: f32, side: C, top: Option<C>) {
        let mut ring = ring.to_vec();
        if shape::area(&ring) < 0.0 {
            ring.reverse(); // counter-clockwise in (x, z): outward is to the right of each edge
        }
        for e in 0..ring.len() {
            let (a, b) = (ring[e], ring[(e + 1) % ring.len()]);
            let out = V(b[1] - a[1], 0.0, a[0] - b[0]).norm();
            self.quad(paint, [V(a[0], y0, a[1]), V(b[0], y0, b[1]), V(b[0], y1, b[1]), V(a[0], y1, a[1])], out, side);
        }
        if let Some(col) = top {
            let v: Vec<u32> = ring.iter().map(|p| self.vert(paint, V(p[0], y1, p[1]), V::Y, [0.0; 2], col)).collect();
            for t in shape::triangulate(&ring) {
                self.tri(paint, v[t[0]], v[t[1]], v[t[2]]);
            }
        }
    }

    /// A shape drawn in the (z, y) plane, `ring`, made solid from `x0` to `x1`: a flight of stairs' body.
    fn extrude_x(&mut self, paint: Paint, ring: &[P], x0: f32, x1: f32, col: C) {
        for (x, n) in [(x0, -1.0), (x1, 1.0)] {
            let v: Vec<u32> = ring.iter().map(|p| self.vert(paint, V(x, p[1], p[0]), V(n, 0.0, 0.0), [0.0; 2], col)).collect();
            for t in shape::triangulate(ring) {
                self.tri(paint, v[t[0]], v[t[1]], v[t[2]]);
            }
        }
        let ccw = shape::area(ring) > 0.0;
        for e in 0..ring.len() {
            let (a, b) = (ring[e], ring[(e + 1) % ring.len()]);
            let d = (b[0] - a[0], b[1] - a[1]);
            let out = if ccw { V(0.0, -d.0, d.1) } else { V(0.0, d.0, -d.1) };
            self.quad(paint, [V(x0, a[1], a[0]), V(x1, a[1], a[0]), V(x1, b[1], b[0]), V(x0, b[1], b[0])], out.norm(), col);
        }
    }

    /// A railing from `a` to `b` (on the deck), `h` high: posts, a top rail and a mid rail.
    fn railing(&mut self, a: V, b: V, h: f32, post: C, rail: C) {
        let len = (b - a).len();
        let n = (len / 1.2).ceil().max(1.0) as usize;
        for k in 0..=n {
            let p = a.lerp(b, k as f32 / n as f32);
            self.beam(Paint::Matte, p, p + V::Y * h, 0.09, post);
        }
        self.beam(Paint::Matte, a + V::Y * h, b + V::Y * h, 0.08, rail);
        self.beam(Paint::Matte, a + V::Y * (h * 0.5), b + V::Y * (h * 0.5), 0.05, rail);
    }

    /// A balustrade round a circle on a deck at `y`: a low plinth, balusters and a coping, white.
    fn balustrade(&mut self, at: V, r: f32, y: f32, h: f32, col: C, gap: Option<(f32, f32)>) {
        let sides = ((TAU * r) / 0.55) as usize;
        let open = |a: f32| gap.is_some_and(|(mid, half)| ((a - mid + PI).rem_euclid(TAU) - PI).abs() < half);
        for j in 0..sides {
            let (a0, a1) = (j as f32 / sides as f32 * TAU, (j + 1) as f32 / sides as f32 * TAU);
            if open((a0 + a1) / 2.0) {
                continue;
            }
            let (p0, p1) = (at + radial(a0) * r + V::Y * y, at + radial(a1) * r + V::Y * y);
            let out = radial((a0 + a1) / 2.0);
            // Plinth and coping as two thin bands, a baluster between each pair of corners.
            for (lo, hi, w) in [(0.0, 0.18, 0.18), (h - 0.1, h, 0.2)] {
                let (q0, q1) = (p0 + V::Y * lo, p1 + V::Y * lo);
                self.quad(Paint::Matte, [q0 + out * (w / 2.0), q1 + out * (w / 2.0), q1 + out * (w / 2.0) + V::Y * (hi - lo), q0 + out * (w / 2.0) + V::Y * (hi - lo)], out, col);
                self.quad(Paint::Matte, [q0 - out * (w / 2.0), q1 - out * (w / 2.0), q1 - out * (w / 2.0) + V::Y * (hi - lo), q0 - out * (w / 2.0) + V::Y * (hi - lo)], -out, shade(col, 0.9));
                self.quad(Paint::Matte, [q0 - out * (w / 2.0) + V::Y * (hi - lo), q1 - out * (w / 2.0) + V::Y * (hi - lo), q1 + out * (w / 2.0) + V::Y * (hi - lo), q0 + out * (w / 2.0) + V::Y * (hi - lo)], V::Y, col);
            }
            let m = p0.lerp(p1, 0.5);
            self.beam(Paint::Matte, m + V::Y * 0.18, m + V::Y * (h - 0.1), 0.1, shade(col, 0.95));
        }
    }

    /// A string of prayer flags from `a` to `b` sagging `sag` metres: blue, white, red, green and yellow in turn,
    /// each hanging free below the cord to flutter in the wind.
    pub fn prayer_flags(&mut self, a: V, b: V, sag: f32) {
        let colours = [rgb(0.10, 0.30, 0.78), rgb(0.93, 0.93, 0.90), rgb(0.82, 0.12, 0.10), rgb(0.10, 0.56, 0.26), rgb(0.96, 0.80, 0.10)];
        let len = (b - a).len();
        let n = (len / 0.42) as usize;
        let cord = |t: f32| a.lerp(b, t) - V::Y * (sag * 4.0 * t * (1.0 - t));
        let along = (b - a).norm();
        let face = along.cross(V::Y).norm();
        for k in 0..n {
            let (t0, t1) = ((k as f32 + 0.12) / n as f32, (k as f32 + 0.88) / n as f32);
            let (p0, p1) = (cord(t0), cord(t1));
            let (s0, s1) = (t0 * len, t1 * len);
            let drop = 0.32;
            self.quad_uv(Paint::Flags, [p0, p1, p1 - V::Y * drop, p0 - V::Y * drop], face, [[s0, 0.0], [s1, 0.0], [s1, 1.0], [s0, 1.0]], colours[k % 5]);
        }
        let segments = 6;
        for k in 0..segments {
            let (t0, t1) = (k as f32 / segments as f32, (k + 1) as f32 / segments as f32);
            self.beam(Paint::Matte, cord(t0), cord(t1), 0.025, rgb(0.6, 0.58, 0.52));
        }
    }

    /// A tall pole with its long flag (a darchok), the flag free along its outer edge.
    fn banner(&mut self, foot: V, h: f32, col: C) {
        self.beam(Paint::Matte, foot - V::Y * 0.3, foot + V::Y * h, 0.09, rgb(0.55, 0.45, 0.32));
        let (top, len, w) = (foot + V::Y * (h - 0.3), h * 0.55, 0.55);
        self.quad_uv(Paint::Flags, [top, top - V::Y * len, top - V::Y * len + V(w, 0.0, 0.0), top + V(w, 0.0, 0.0)], V(0.0, 0.0, 1.0), [[0.0, 0.0], [len, 0.0], [len, 1.0], [0.0, 1.0]], col);
    }

    /// A lamp post with a glowing lantern.
    fn lamp(&mut self, foot: V, h: f32) {
        self.beam(Paint::Matte, foot, foot + V::Y * h, 0.1, rgb(0.15, 0.15, 0.16));
        let c = foot + V::Y * (h + 0.18);
        self.block(Paint::Glow, c, V(0.16, 0.0, 0.0), V(0.0, 0.2, 0.0), V(0.0, 0.0, 0.16), rgb(1.0, 0.86, 0.6));
        self.slab(Paint::Matte, c, 0.22, 0.2, 0.28, rgb(0.15, 0.15, 0.16));
    }

    /// A hipped roof over a `hx` by `hz` (half sizes) rectangle round `c`, its eaves at `c.1`, rising `rise`.
    fn hip_roof(&mut self, paint: Paint, c: V, hx: f32, hz: f32, rise: f32, col: C) {
        let ridge = (hx - hz).max(0.0);
        let (a, b) = (c + V(-ridge, rise, 0.0), c + V(ridge, rise, 0.0));
        let e = [c + V(-hx, 0.0, -hz), c + V(hx, 0.0, -hz), c + V(hx, 0.0, hz), c + V(-hx, 0.0, hz)];
        let up = |n: V| (n + V::Y * 1.2).norm();
        self.quad(paint, [e[0], e[1], b, a], up(V(0.0, 0.0, -1.0)), col);
        self.quad(paint, [e[2], e[3], a, b], up(V(0.0, 0.0, 1.0)), col);
        for (p, q, top, n) in [(e[1], e[2], b, V(1.0, 0.0, 0.0)), (e[3], e[0], a, V(-1.0, 0.0, 0.0))] {
            let v = [self.vert(paint, p, up(n), [0.0; 2], col), self.vert(paint, q, up(n), [0.0; 2], col), self.vert(paint, top, up(n), [0.0; 2], col)];
            self.tri(paint, v[0], v[1], v[2]);
        }
        self.cuboid(paint, e[0] - V(0.05, 0.12, 0.05), e[2] + V(0.05, 0.0, 0.05), shade(col, 0.7));
    }

    /// A pati, the open shelter where pilgrims rest: a white plinth, posts and a red tin hipped roof.
    fn pati(&mut self, c: V, hx: f32, hz: f32) {
        let white = rgb(0.93, 0.92, 0.88);
        self.cuboid(Paint::Matte, c - V(hx, 0.5, hz), c + V(hx, 0.45, hz), white);
        let n = ((hx * 2.0) / 2.4).ceil() as i32;
        for k in 0..=n {
            for s in [-1.0, 1.0] {
                let p = c + V(-hx + 0.3 + (2.0 * hx - 0.6) * k as f32 / n as f32, 0.45, s * (hz - 0.3));
                self.cuboid(Paint::Matte, p - V(0.12, 0.0, 0.12), p + V(0.12, 2.3, 0.12), rgb(0.42, 0.24, 0.14));
            }
        }
        self.hip_roof(Paint::Metal, c + V(0.0, 2.75, 0.0), hx + 0.6, hz + 0.6, 1.2, rgb(0.62, 0.14, 0.1));
    }

    /// A limb along `path` (where, how thick, how deep its ribs are as a part of that), as an old fig grows: five
    /// ribs run its length, and the furrows between them are darker.
    fn limb(&mut self, path: &[(V, f32, f32)], sides: usize, col: C) {
        let along = path[path.len() - 1].0 - path[0].0;
        let across = if along.norm().1.abs() > 0.95 { V(1.0, 0.0, 0.0) } else { along.cross(V::Y).norm() };
        let mut last: Vec<u32> = Vec::new();
        // In metres, whole repeats of the bark (1.8 m, street.wesl) round it, so that it closes without a seam.
        let round = (path[path.len() / 2].1 * TAU / 1.8).round().max(1.0) * 1.8;
        let mut far = 1.0;
        for (k, &(c, r, rib)) in path.iter().enumerate() {
            far += if k == 0 { 0.0 } else { (c - path[k - 1].0).len() };
            let axis = (path[(k + 1).min(path.len() - 1)].0 - path[k.saturating_sub(1)].0).norm();
            let u = (across - axis * across.dot(axis)).norm();
            let v = axis.cross(u);
            let ring: Vec<u32> = (0..=sides)
                .map(|j| {
                    let a = j as f32 / sides as f32 * TAU;
                    let wave = 0.7 * (a * 5.0).sin() + 0.3 * (a * 3.0 + 1.0).sin();
                    let slope = rib * (3.5 * (a * 5.0).cos() + 0.9 * (a * 3.0 + 1.0).cos());
                    let (out, about) = (u * a.cos() + v * a.sin(), v * a.cos() - u * a.sin());
                    self.vert(Paint::Matte, c + out * (r * (1.0 + rib * wave)), (out - about * slope).norm(), [j as f32 / sides as f32 * round, -far], shade(col, 1.0 + wave * rib * 1.8))
                })
                .collect();
            for j in 0..if k == 0 { 0 } else { sides } {
                self.tri(Paint::Matte, last[j], last[j + 1], ring[j + 1]);
                self.tri(Paint::Matte, last[j], ring[j + 1], ring[j]);
            }
            last = ring;
        }
    }

    /// A tree: a trunk and boughs, and a crown of leaf cards in four uneven lobes, darker below. `kind` 0 is a broad
    /// fig, 1 a dense dark one as mangoes are, 2 a tall airy one.
    fn tree(&mut self, foot: V, h: f32, r: f32, seed: i32, kind: usize) {
        let was = std::mem::replace(&mut self.setting, true);
        // Halved, as the leaves' material doubles it, and only a tint: the picture brings the green.
        let light = 0.46 + hash(seed, 3, 301) * 0.3;
        let (tint, tall) = [([0.76, 0.98, 0.82], 0.8), ([0.56, 0.76, 0.62], 0.95), ([1.0, 1.06, 0.78], 1.3)][kind];
        let warm = (hash(seed, 4, 301) - 0.4) * 0.24;
        let leaf = [tint[0] * light * (1.0 + warm), tint[1] * light, tint[2] * light * (1.0 - warm), 1.0];
        let bark = skin(rgb(0.40, 0.36, 0.32), BARK);
        self.lathe(Paint::Matte, foot - V::Y * 0.3, &[(0.16 + h * 0.018, 0.0), (0.1, h * 0.45)], 5, 0.0, false, &|_| bark);
        let crown = foot + V::Y * (h - r * (tall + 0.05));
        let random = |k: i32, salt: i32| V(hash(seed, k, salt) - 0.5, hash(seed, k, salt + 1) - 0.5, hash(seed, k, salt + 2) - 0.5) * 2.0;
        for k in 0..3 {
            let d = random(k, 311);
            let tip = crown + V(d.0 * r, d.1 * 0.4 * r, d.2 * r) * 0.6;
            self.beam(Paint::Matte, foot + V::Y * (h * 0.4), tip, 0.1, bark);
        }
        // Sprays of leaves that turn to the eye: each a card whose corners all lie at its middle, its size (over 4 m)
        // in its alpha (engine/game/src/leaf_place.wesl), its kind of leaf in the whole part of u.
        for k in 0..34 {
            let (d, lobe) = (random(k, 321).norm(), random(k % 4, 341).norm() * 0.36);
            let reach = 0.3 + hash(seed, k, 325) * 0.42;
            let at = lobe + d * reach;
            let c = crown + V(at.0 * r, at.1 * r * tall, at.2 * r);
            let normal = (at + d * 0.4 + V::Y * 0.4).norm();
            // Dark deep in the crown and in the clefts between its lobes.
            let ao = (0.34 + 0.66 * ((at.len() - 0.25) / 0.55).clamp(0.0, 1.0)) * (0.72 + 0.28 * d.1);
            let mut col = shade(leaf, ao);
            col[3] = r * (0.26 + hash(seed, k, 335) * 0.18) / 4.0;
            let u = kind as f32;
            let q = [[u, 1.0], [u + 0.5, 1.0], [u + 0.5, 0.0], [u, 0.0]].map(|uv| self.vert(Paint::Leaves, c, normal, uv, col));
            self.tri(Paint::Leaves, q[0], q[1], q[2]);
            self.tri(Paint::Leaves, q[0], q[2], q[3]);
        }
        self.setting = was;
    }
}

/// One storey of a pagoda: its walls, then the roof over them.
pub struct Tier {
    /// Half the width of the walls, and their height.
    pub half: f32,
    pub wall: f32,
    /// Half the width at the eaves; how far the eaves hang below the top of the walls; how far the roof rises from
    /// the eaves to where the next storey's walls (or the pinnacle) stand on it.
    pub eave: f32,
    pub drop: f32,
    pub rise: f32,
    /// Carved struts under the eaves along each side, besides the corner ones.
    pub struts: usize,
}

/// A Nepali pagoda (Newar style): a stepped plinth, storeys of carved timber and brick each under a wide sloping
/// roof held out by diagonal struts, eaves hung with a fringed valance and bells, and a gilt pinnacle on top.
pub struct Pagoda<'a> {
    /// Steps of the plinth from the ground: half width and height.
    pub plinth: &'a [(f32, f32)],
    pub tiers: &'a [Tier],
    /// The gilt pinnacle (gajur) on the top roof, metres.
    pub finial: f32,
    pub base: C,
    pub wall: C,
    pub wood: C,
    pub roof: C,
    /// Roofs of sheet metal (drawn as metal) rather than tile.
    pub metal_roof: bool,
}

const GOLD: (f32, f32, f32) = (0.86, 0.66, 0.26);

fn gold() -> C {
    rgb(GOLD.0, GOLD.1, GOLD.2)
}

/// Builds `p` standing on `at`; returns the height of its tip.
pub fn pagoda(m: &mut Model, at: V, p: &Pagoda) -> f32 {
    let mut y = at.1;
    for (k, &(half, h)) in p.plinth.iter().enumerate() {
        // The lowest step reaches a metre down, so a sloping site shows no gap under it.
        let foot = if k == 0 { y - 1.0 } else { y };
        m.slab(Paint::Matte, at, half, foot, y + h, p.base);
        m.slab(Paint::Matte, at, half + 0.04, y + h - 0.08, y + h, shade(p.base, 0.85));
        y += h;
    }
    let roof_paint = if p.metal_roof { Paint::Metal } else { Paint::Matte };
    let valance = rgb(0.95, 0.94, 0.9);
    let red = rgb(0.72, 0.1, 0.1);
    for (k, t) in p.tiers.iter().enumerate() {
        let top_wall = y + t.wall;
        // Walls, a carved timber band at their top, a door or latticed windows on each side.
        m.slab(Paint::Matte, at, t.half, y, top_wall, p.wall);
        m.slab(Paint::Matte, at, t.half + 0.07, top_wall - 0.32, top_wall, p.wood);
        m.slab(Paint::Matte, at, t.half + 0.05, y, y + 0.18, p.wood);
        for side in 0..4 {
            let a = side as f32 * PI / 2.0;
            let (out, along) = (radial(a), radial(a + PI / 2.0));
            let face = at + out * (t.half + 0.04);
            if k == 0 && side == 0 {
                // The door, dark in its timber frame, under a gilt torana.
                let (w, h) = (t.half * 0.42, (t.wall - 0.75).min(2.0));
                m.block(Paint::Matte, face + V::Y * (y + h / 2.0 + 0.18 - at.1), along * (w + 0.14), V::Y * (h / 2.0 + 0.1), out * 0.05, p.wood);
                m.block(Paint::Matte, face + out * 0.02 + V::Y * (y + h / 2.0 + 0.18 - at.1), along * w, V::Y * (h / 2.0), out * 0.05, rgb(0.08, 0.05, 0.04));
                let arch = face + out * 0.1 + V::Y * (y + h + 0.48 - at.1);
                m.block(Paint::Metal, arch, along * (w + 0.2), V::Y * 0.26, out * 0.04, gold());
            } else {
                let n = if t.half > 1.8 { 3 } else { 1 };
                for j in 0..n {
                    let s = (j as f32 - (n - 1) as f32 / 2.0) * t.half * 0.6;
                    let c = face + along * s + V::Y * (y + t.wall * 0.55 - at.1);
                    m.block(Paint::Matte, c, along * 0.36, V::Y * 0.4, out * 0.06, p.wood);
                    m.block(Paint::Matte, c + out * 0.03, along * 0.26, V::Y * 0.3, out * 0.05, rgb(0.06, 0.04, 0.03));
                }
            }
        }
        // The roof, from the eaves up to the next storey or the pinnacle, its underside of dark boards, a fringed
        // valance round its edge.
        let eave_y = top_wall - t.drop;
        let next = p.tiers.get(k + 1).map_or(0.32, |n| n.half);
        let ridge = eave_y + t.rise;
        let last = k + 1 == p.tiers.len();
        m.lathe(roof_paint, at, &[(t.eave * SQRT_2, eave_y), (next * SQRT_2, ridge)], 4, FRAC_PI_4, false, &|_| p.roof);
        // Listed outward and down, so it faces down.
        m.lathe(Paint::Matte, at, &[(t.half * SQRT_2, top_wall), (t.eave * SQRT_2, eave_y - 0.06)], 4, FRAC_PI_4, false, &|_| shade(p.wood, 0.7));
        m.lathe(Paint::Matte, at, &[(t.eave * SQRT_2 + 0.02, eave_y - 0.42), (t.eave * SQRT_2 + 0.02, eave_y - 0.1), (t.eave * SQRT_2, eave_y)], 4, FRAC_PI_4, false, &|s| if s == 0 { valance } else { red });
        m.lathe(Paint::Matte, at, &[(t.eave * SQRT_2 + 0.03, eave_y - 0.5), (t.eave * SQRT_2 + 0.02, eave_y - 0.42)], 4, FRAC_PI_4, false, &|_| red);
        // Metal roofs run in sheets with standing seams down the slope.
        if p.metal_roof {
            for side in 0..4 {
                let a = side as f32 * PI / 2.0;
                let (out, along) = (radial(a), radial(a + PI / 2.0));
                let seams = (t.eave * 2.0 / 0.7) as i32;
                for j in 1..seams {
                    let s = -t.eave + j as f32 * t.eave * 2.0 / seams as f32;
                    let s_top = s * next / t.eave;
                    let (lo, hi) = (at + out * t.eave + along * s + V::Y * (eave_y + 0.03 - at.1), at + out * next + along * s_top + V::Y * (ridge + 0.03 - at.1));
                    m.beam(Paint::Metal, lo, hi, 0.05, shade(p.roof, 0.8));
                }
            }
        }
        // Struts: a diagonal one at each corner, `struts` along each side, with a bell hung at each eave above them.
        for side in 0..4 {
            let a = side as f32 * PI / 2.0;
            let (out, along) = (radial(a), radial(a + PI / 2.0));
            for j in 0..=t.struts {
                let s = if t.struts == 0 { 0.0 } else { (j as f32 / t.struts as f32 - 0.5) * 2.0 * t.half * 0.8 };
                if t.struts > 0 && j == t.struts {
                    continue; // the corner strut stands for the last one
                }
                let foot = at + out * (t.half + 0.06) + along * s + V::Y * (y + t.wall * 0.4 - at.1);
                let head = at + out * (t.eave * 0.86) + along * (s * t.eave / t.half * 0.95) + V::Y * (eave_y - 0.12 - at.1);
                m.beam(Paint::Matte, foot, head, 0.14, p.wood);
                m.lathe(Paint::Metal, head + out * (t.eave * 0.14 - 0.05) - V::Y * 0.62, &[(0.0, 0.0), (0.09, 0.02), (0.06, 0.16), (0.0, 0.2)], 5, 0.0, false, &|_| gold());
            }
            let corner = at + (out + along) * (t.half + 0.06) + V::Y * (y + t.wall * 0.4 - at.1);
            let tip = at + (out + along) * (t.eave * 0.9) + V::Y * (eave_y - 0.12 - at.1);
            m.beam(Paint::Matte, corner, tip, 0.16, p.wood);
        }
        y = ridge;
        if last {
            // The gajur: a gilt bell-shaped pinnacle of stacked rings, tapering to a point.
            let s = p.finial;
            let profile = [(0.36, 0.0), (0.42, 0.06), (0.3, 0.16), (0.38, 0.3), (0.16, 0.44), (0.24, 0.54), (0.1, 0.7), (0.14, 0.78), (0.05, 0.92), (0.0, 1.0)].map(|(r, h)| (r * s * 0.55, y + h * s - at.1));
            m.lathe(Paint::Metal, at, &profile, 10, 0.0, true, &|_| gold());
            y += s;
        }
    }
    y - at.1
}

/// A stupa: round terraces with balustrades, a dome, the square harmika (with the Buddha's eyes, Nepal-style, or a
/// Dharma wheel), a gilt umbrella and a spire of rings, then the finial.
pub struct Stupa<'a> {
    /// Round terraces from the ground up: radius and height, each with a balustrade round its rim.
    pub terraces: &'a [(f32, f32)],
    /// The drum the dome stands on (radius, height), then the dome's own height above it.
    pub drum: (f32, f32),
    pub dome: f32,
    /// The harmika: half width and height.
    pub harmika: (f32, f32),
    pub eyes: bool,
    /// The gilt umbrella over the harmika: radius and height.
    pub umbrella: (f32, f32),
    /// The spire: radius at its foot, rings, and height; then the finial.
    pub spire: (f32, usize, f32),
    pub finial: f32,
    pub white: C,
    /// Half the width of the stairs up the front, where the balustrades open (0 for none).
    pub stairs: f32,
}

/// Builds `s` standing on `at`; returns the height of its tip.
pub fn stupa(m: &mut Model, at: V, s: &Stupa) -> f32 {
    let mut y = 0.0;
    let sides = 48;
    let deck = rgb(0.78, 0.77, 0.74);
    for (k, &(r, h)) in s.terraces.iter().enumerate() {
        let foot = if k == 0 { -2.0 } else { y };
        m.lathe(Paint::Matte, at, &[(r, foot), (r, y + h - 0.35), (r + 0.25, y + h - 0.3), (r + 0.25, y + h)], sides, 0.0, false, &|seg| if seg == 1 { shade(s.white, 0.8) } else { s.white });
        m.disc(Paint::Matte, at, r + 0.25, y + h, sides, 0.0, true, deck);
        let gap = (s.stairs > 0.0).then(|| (0.0, (s.stairs / r).min(1.0)));
        m.balustrade(at, r - 0.1, y + h, 1.05, s.white, gap);
        y += h;
    }
    // The drum, a ribbed band at its top under a lip, and the dome.
    let (r, h) = s.drum;
    let white = s.white;
    m.lathe(Paint::Matte, at, &[(r, y), (r, y + h * 0.72), (r + 0.12, y + h * 0.72), (r + 0.12, y + h * 0.97), (r + 0.3, y + h * 0.97), (r + 0.3, y + h)], sides, 0.0, true, &|k| if k == 2 { shade(white, 0.93) } else { white });
    for j in 0..64 {
        let a = j as f32 / 64.0 * TAU;
        let p = at + radial(a) * (r + 0.14) + V::Y * y;
        m.beam(Paint::Matte, p + V::Y * (h * 0.73), p + V::Y * (h * 0.96), 0.12, shade(white, 0.97));
    }
    y += h;
    let d = s.dome;
    let dome: Vec<(f32, f32)> = (0..=10).map(|k| {
        let t = k as f32 / 10.0 * PI / 2.0;
        (r * t.cos(), y + d * t.sin())
    }).collect();
    m.lathe(Paint::Matte, at, &dome, sides, 0.0, true, &|_| white);
    // The harmika sits where the dome is as wide as it.
    let (hw, hh) = s.harmika;
    let seat = y + d * (1.0 - (hw * SQRT_2 / r).powi(2)).max(0.0).sqrt() - 0.1;
    m.slab(Paint::Matte, at, hw, seat, seat + hh, white);
    m.slab(Paint::Matte, at, hw + 0.25, seat + hh - 0.3, seat + hh, white);
    m.slab(Paint::Matte, at, hw + 0.12, seat + hh * 0.45, seat + hh * 0.55, shade(white, 0.92));
    for side in 0..4 {
        let a = side as f32 * PI / 2.0;
        let (out, along) = (radial(a), radial(a + PI / 2.0));
        let c = at + out * (hw + 0.03) + V::Y * (seat + hh * 0.72);
        if s.eyes {
            for e in [-1.0, 1.0] {
                m.block(Paint::Matte, c + along * (e * hw * 0.38), along * (hw * 0.2), V::Y * 0.08, out * 0.02, rgb(0.05, 0.05, 0.08));
            }
        } else {
            // The Dharma wheel: an eight-pointed gilt star of two squares.
            let up = V::Y;
            let w = hh * 0.17;
            m.block(Paint::Metal, c - up * (hh * 0.2), along * w, up * w, out * 0.04, gold());
            m.block(Paint::Metal, c - up * (hh * 0.2) + out * 0.01, (along + up).norm() * w, (up - along).norm() * w, out * 0.04, gold());
        }
    }
    y = seat + hh;
    // The gilt umbrella, an eight-sided roof flaring out over the harmika.
    let (ur, uh) = s.umbrella;
    m.lathe(Paint::Metal, at, &[(hw * 0.9, y), (ur, y + uh * 0.2), (ur * 1.02, y + uh * 0.32), (ur * 0.4, y + uh)], 8, PI / 8.0, false, &|_| gold());
    y += uh;
    // The spire: stacked rings tapering upward.
    let (sr, rings, sh) = s.spire;
    let ring_h = sh / rings as f32;
    let mut profile = Vec::with_capacity(rings * 2 + 1);
    for k in 0..rings {
        let rk = sr * (1.0 - 0.5 * k as f32 / rings as f32);
        profile.push((rk * 0.82, y + k as f32 * ring_h));
        profile.push((rk, y + (k as f32 + 0.45) * ring_h));
    }
    profile.push((sr * 0.45, y + sh));
    m.lathe(Paint::Metal, at, &profile, 12, 0.0, false, &|_| gold());
    y += sh;
    let f = s.finial;
    let tip = [(0.3, 0.0), (0.5, 0.15), (0.32, 0.3), (0.42, 0.45), (0.14, 0.62), (0.2, 0.72), (0.06, 0.9), (0.0, 1.0)].map(|(r, h)| (r * f * 0.5, y + h * f));
    m.lathe(Paint::Metal, at, &tip, 10, 0.0, true, &|_| gold());
    y + f
}

/// A seated Buddha in gilt on a lotus seat, `h` tall, facing `out`.
fn buddha(m: &mut Model, at: V, out: V, h: f32) {
    let g = gold();
    m.lathe(Paint::Metal, at, &[(0.0, 0.0), (h * 0.42, 0.0), (h * 0.46, h * 0.08), (h * 0.36, h * 0.14)], 12, 0.0, true, &|_| g);
    m.lathe(Paint::Metal, at + out * (h * 0.06), &[(h * 0.36, h * 0.12), (h * 0.34, h * 0.3), (h * 0.22, h * 0.42), (h * 0.24, h * 0.6), (h * 0.12, h * 0.68)], 12, 0.0, true, &|_| g);
    let head: Vec<(f32, f32)> = (0..=6).map(|k| {
        let t = -PI / 2.0 + k as f32 / 6.0 * PI;
        (h * 0.12 * t.cos(), h * 0.8 + h * 0.12 * t.sin())
    }).collect();
    m.lathe(Paint::Metal, at + out * (h * 0.06), &head, 10, 0.0, true, &|_| g);
}

/// Tal Barahi: the two-tiered pagoda of the goddess Barahi on its island in Phewa, inside its white shrine wall,
/// the island walled in stone and shaded by big trees, its ghat and jetty on the side the temple faces. `island`
/// is the island's outline in the temple's frame; the frame's foot is the island's top.
pub fn tal_barahi(island: &[P]) -> Model {
    let mut m = Model::default();
    let white = skin(rgb(0.93, 0.92, 0.88), PLASTER);
    let red = skin(rgb(0.68, 0.12, 0.10), PLASTER);
    let stone = skin(rgb(0.62, 0.6, 0.55), CONCRETE);
    // The temple: an OpenStreetMap footprint of 4.8 by 4 m, dark carved timber, grey sheet-metal roofs with their
    // white and red fringes.
    let tiers = [Tier { half: 2.2, wall: 2.5, eave: 3.5, drop: 0.35, rise: 1.45, struts: 2 }, Tier { half: 1.45, wall: 1.55, eave: 2.55, drop: 0.3, rise: 1.5, struts: 1 }];
    let wood = skin(rgb(0.24, 0.14, 0.09), WOOD);
    pagoda(&mut m, V(0.0, 0.0, 0.0), &Pagoda { plinth: &[(3.0, 0.4), (2.75, 0.4)], tiers: &tiers, finial: 2.45, base: white, wall: skin(rgb(0.40, 0.25, 0.16), WOOD), wood, roof: rgb(0.66, 0.67, 0.66), metal_roof: true });
    m.footprint.push((square(3.0), 10.0));
    // The shrine wall round the temple's court: white with a red coping, open in front.
    m.setting = true;
    let court = 5.2;
    for side in 0..4 {
        let a = side as f32 * PI / 2.0;
        let (out, along) = (radial(a), radial(a + PI / 2.0));
        for (s0, s1) in if side == 0 { vec![(-court, -1.4), (1.4, court)] } else { vec![(-court, court)] } {
            let (p0, p1) = (out * court + along * s0, out * court + along * s1);
            let c = (p0 + p1) * 0.5;
            let half = (s1 - s0) / 2.0;
            m.block(Paint::Matte, c + V::Y * 0.55, along * half, V::Y * 0.55, out * 0.14, white);
            m.block(Paint::Matte, c + V::Y * 1.16, along * (half + 0.05), V::Y * 0.06, out * 0.2, red);
        }
    }
    m.cuboid(Paint::Matte, V(-court, -0.02, -court), V(court, 0.04, court), skin([1.05, 1.0, 0.94, 1.0], PAVERS));
    // The island: its stone walls from under the water up to the paving, a white and red railing along the rim.
    m.extrude(Paint::Matte, island, -3.0, 0.0, skin([0.95, 0.93, 0.9, 1.0], STONE), Some(skin([0.8, 0.76, 0.68, 1.0], PAVERS)));
    let mut ring = island.to_vec();
    if shape::area(&ring) < 0.0 {
        ring.reverse();
    }
    // The ghat: where the island comes nearest straight out in front of the temple, stone steps into the lake.
    let front = (0..ring.len()).min_by(|&a, &b| ghat_score(ring[a]).total_cmp(&ghat_score(ring[b]))).unwrap_or(0);
    for e in 0..ring.len() {
        let (a, b) = (ring[e], ring[(e + 1) % ring.len()]);
        let (pa, pb) = (V(a[0], 0.0, a[1]), V(b[0], 0.0, b[1]));
        let inward = V(a[1] - b[1], 0.0, b[0] - a[0]).norm() * 0.3;
        if e == front || (e + 1) % ring.len() == front {
            continue;
        }
        m.railing(pa + inward, pb + inward, 0.85, white, red);
        // Shrubs grow inside it, away from the temple.
        if pa.2 < -court - 3.0 && hash(e as i32, 1, 362) < 0.7 {
            m.tree((pa + pb) * 0.5 + inward * 4.0, 1.9 + hash(e as i32, 2, 362) * 0.8, 1.15, e as i32 + 700, 1);
        }
    }
    let landing = V(ring[front][0], 0.0, ring[front][1]);
    let out = V(landing.0, 0.0, landing.2).norm();
    let along = out.cross(V::Y).norm();
    for k in 0..5 {
        let c = landing + out * (0.5 + k as f32 * 0.45) - V::Y * (0.15 + k as f32 * 0.3);
        m.block(Paint::Matte, c, along * 3.2, V::Y * 0.15, out * 0.25, shade(stone, 1.0 - k as f32 * 0.06));
    }
    for s in [-1.0, 1.0] {
        m.lamp(landing + along * (s * 3.6) - out * 0.4, 2.6);
    }
    // The jetty the boats tie up at: a concrete deck on posts from the foot of the ghat, bollards along its sides.
    let (deck, jetty) = (-0.65, 7.4);
    let tip = landing + out * (1.6 + jetty);
    m.jetty = Some([[landing.0, landing.2], [tip.0, tip.2]]);
    m.block(Paint::Matte, landing + out * (1.6 + jetty / 2.0) + V::Y * (deck - 0.15), along * 1.6, V::Y * 0.15, out * (jetty / 2.0), shade(stone, 1.1));
    for k in 0..4 {
        for s in [-1.0, 1.0] {
            let p = landing + out * (2.4 + k as f32 * 2.1) + along * (s * 1.35);
            m.block(Paint::Matte, p + V::Y * (deck - 1.8), along * 0.15, V::Y * 1.5, out * 0.15, shade(stone, 0.8));
            m.lathe(Paint::Matte, p + along * (s * 0.05) + V::Y * deck, &[(0.12, 0.0), (0.12, 0.3), (0.16, 0.36), (0.0, 0.4)], 6, 0.0, false, &|_| rgb(0.2, 0.2, 0.22));
        }
    }
    // Trees over the island behind the temple, big enough that they tower over it.
    let (lo, hi) = ring.iter().fold(([f32::MAX; 2], [f32::MIN; 2]), |(lo, hi), p| ([lo[0].min(p[0]), lo[1].min(p[1])], [hi[0].max(p[0]), hi[1].max(p[1])]));
    let step = 6.0;
    let mut k = 0;
    let mut x = lo[0] + step / 2.0;
    while x < hi[0] {
        let mut z = lo[1] + step / 2.0;
        while z < hi[1] {
            k += 1;
            let p = [x + (hash(k, 1, 361) - 0.5) * 3.0, z + (hash(k, 2, 361) - 0.5) * 3.0];
            // Old figs, dark mangoes and a few tall airy trees, none the height of the next.
            let kind = [0, 1, 0, 2, 1, 0, 2][(hash(k, 5, 361) * 7.0) as usize % 7];
            let r = [4.4, 3.4, 3.0][kind] + hash(k, 4, 361) * 1.5;
            let shelters = [(-5.5, -15.5), (7.0, -17.5)].iter().any(|s| (p[0] - s.0).abs() < 4.0 && (p[1] - s.1).abs() < 6.5);
            // From a boat before the ghat one looks up an open way to the temple's roofs.
            let seen = (p[0] + p[1] * landing.0 / -landing.2).abs() < r * 0.7 + 1.4;
            // The temple stands at the island's open west end, the trees behind it toward the ghat.
            let clear = p[1] < -court - 1.5 - r * 0.5 && (V(p[0], 0.0, p[1]) - landing).len() > 8.0 && !shelters && !seen;
            if clear && shape::contains(&ring, p) && inset(&ring, p) > 2.0 {
                let h = r * [1.8, 2.0, 3.1][kind] + 1.2 + hash(k, 3, 361) * 3.4; // wide crowns hanging low over the rim
                m.tree(V(p[0], 0.0, p[1]), h, r, k + 400, kind);
            }
            z += step;
        }
        x += step;
    }
    // The pilgrims' shelters where OpenStreetMap maps two buildings between the temple and the ghat.
    m.pati(V(-5.5, 0.0, -15.5), 2.4, 5.0);
    m.pati(V(7.0, 0.0, -17.5), 2.4, 3.6);
    // The gateway at the top of the ghat: white pillars, a red lintel and a small red roof.
    let gate = landing - out * 1.2;
    for s in [-1.0, 1.0] {
        let p = gate + along * (s * 2.2);
        m.block(Paint::Matte, p + V::Y * 1.5, along * 0.25, V::Y * 1.5, out * 0.25, white);
        m.lamp(p + V::Y * 3.0, 0.3);
    }
    m.block(Paint::Matte, gate + V::Y * 3.2, along * 2.6, V::Y * 0.22, out * 0.35, red);
    // Prayer flags from the pinnacle down to the court's corners.
    for c in [V(court, 1.2, court), V(-court, 1.2, court)] {
        m.prayer_flags(V(0.0, 8.0, 0.0), c, 0.4);
    }
    m.setting = false;
    m
}

/// How well an island point suits the ghat: far out in front (-z) and near the temple's axis.
fn ghat_score(p: P) -> f32 {
    p[1] + p[0].abs() * 0.5
}

/// How far `p` is inside `ring`: the distance to its nearest edge.
fn inset(ring: &[P], p: P) -> f32 {
    (0..ring.len())
        .map(|e| {
            let (a, b) = (ring[e], ring[(e + 1) % ring.len()]);
            let (ab, ap) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
            let t = ((ap[0] * ab[0] + ap[1] * ab[1]) / (ab[0] * ab[0] + ab[1] * ab[1]).max(1e-6)).clamp(0.0, 1.0);
            ((ap[0] - ab[0] * t).powi(2) + (ap[1] - ab[1] * t).powi(2)).sqrt()
        })
        .fold(f32::MAX, f32::min)
}

fn square(half: f32) -> Vec<P> {
    vec![[-half, -half], [half, -half], [half, half], [-half, half]]
}

fn circle(r: f32, n: usize) -> Vec<P> {
    (0..n).map(|k| {
        let a = k as f32 / n as f32 * TAU;
        [r * a.sin(), -r * a.cos()]
    }).collect()
}

/// The World Peace Pagoda (Shanti Stupa) on Anadu Hill: a white stupa 35 m tall and 33 m across, two terraces with
/// balustrades, its stairs in front, a gilt Buddha in a gilt niche on each side of the drum, a Dharma wheel on
/// the harmika, the gilt umbrella and spire.
pub fn peace_pagoda() -> Model {
    let mut m = Model::default();
    let white = rgb(0.95, 0.95, 0.93);
    // Proportions from photographs, scaled to the published height: terraces 6 and 3 m, the drum 9 m, the dome 6 m;
    // above it the harmika, umbrella, spire and finial take 43:20:45:15 of the rest.
    stupa(&mut m, V(0.0, 0.0, 0.0), &Stupa { terraces: &[(16.3, 6.0), (11.8, 3.0)], drum: (7.8, 9.0), dome: 6.0, harmika: (2.9, 3.9), eyes: false, umbrella: (3.3, 2.0), spire: (0.95, 7, 4.6), finial: 1.55, white, stairs: 4.2 });
    // Niches: a gilt arch round a deep red recess, a gilt Buddha in it, one to each side.
    for side in 0..4 {
        let a = side as f32 * PI / 2.0;
        let (out, along) = (radial(a), radial(a + PI / 2.0));
        let base = 9.0;
        let face = out * 7.85;
        m.block(Paint::Matte, face + V::Y * (base + 3.0), along * 1.5, V::Y * 2.8, out * 0.06, rgb(0.42, 0.1, 0.08));
        for s in [-1.0, 1.0] {
            m.block(Paint::Metal, face + along * (s * 1.75) + out * 0.1 + V::Y * (base + 3.0), along * 0.28, V::Y * 3.0, out * 0.14, gold());
        }
        for k in 0..5 {
            let t = k as f32 / 4.0 * PI;
            let c = face + out * 0.1 + along * (-1.75 * t.cos()) + V::Y * (base + 6.0 + 1.0 * t.sin());
            m.block(Paint::Metal, c, along * 0.5, V::Y * 0.3, out * 0.14, gold());
        }
        m.block(Paint::Metal, face + out * 0.1 + V::Y * base, along * 2.05, V::Y * 0.2, out * 0.16, gold());
        buddha(&mut m, face + out * 0.3 + V::Y * (base + 0.4), out, 3.1);
    }
    // The stairs, from the path up to the upper terrace, between solid white balustrades.
    let (run, rise, w) = (15.0, 9.0, 3.4);
    let foot = -11.8 - run;
    m.extrude_x(Paint::Matte, &[[foot, 0.0], [foot, -1.0], [-11.0, -1.0], [-11.0, rise]], -w - 0.4, w + 0.4, rgb(0.9, 0.9, 0.88));
    let steps = 52;
    for k in 0..steps {
        let t0 = k as f32 / steps as f32;
        let (z0, y0) = (foot + run * t0, rise * t0);
        m.cuboid(Paint::Matte, V(-w, y0, z0), V(w, y0 + rise / steps as f32, z0 + run / steps as f32 + 0.02), rgb(0.72, 0.7, 0.66));
    }
    for s in [-1.0, 1.0] {
        let x = s * (w + 0.2);
        m.extrude_x(Paint::Matte, &[[foot - 0.6, -0.5], [foot - 0.6, 1.1], [-11.6, rise + 1.1], [-11.6, -0.5]], x - 0.2, x + 0.2, white);
    }
    // Lamps round the lower terrace.
    for k in 0..8 {
        let a = (k as f32 + 0.5) / 8.0 * TAU;
        m.lamp(radial(a) * 15.3 + V::Y * 6.0, 2.2);
    }
    m.footprint.push((circle(16.6, 24), 12.0));
    m.footprint.push((vec![[-w - 0.6, foot - 0.6], [w + 0.6, foot - 0.6], [w + 0.6, -14.0], [-w - 0.6, -14.0]], 3.0));
    m
}

/// A shikhara shrine: a square white cella on its plinth with a red valance, stepped cornices and a curved
/// four-sided tower ribbed at its corners, a gilt amalaka and pot on top, a gilt door frame in front. `k` scales it.
fn shikhara(m: &mut Model, at: V, k: f32) {
    let white = rgb(0.95, 0.95, 0.93);
    let red = rgb(0.72, 0.1, 0.1);
    let brick = rgb(0.58, 0.32, 0.24);
    m.slab(Paint::Matte, at, 3.0 * k, at.1 - 1.0, at.1 + 0.4 * k, brick);
    m.slab(Paint::Matte, at, 2.75 * k, at.1 + 0.4 * k, at.1 + 0.8 * k, white);
    let y = at.1 + 0.8 * k;
    m.slab(Paint::Matte, at, 2.4 * k, y, y + 3.4 * k, white);
    m.slab(Paint::Matte, at, 2.48 * k, y, y + 0.12 * k, red);
    m.slab(Paint::Matte, at, 2.5 * k, y + 3.0 * k, y + 3.4 * k, red);
    m.slab(Paint::Matte, at, 2.52 * k, y + 3.0 * k, y + 3.06 * k, gold());
    m.slab(Paint::Matte, at, 2.7 * k, y + 3.4 * k, y + 3.7 * k, white);
    m.slab(Paint::Matte, at, 2.55 * k, y + 3.7 * k, y + 4.0 * k, white);
    m.slab(Paint::Matte, at, 2.3 * k, y + 4.0 * k, y + 4.6 * k, white);
    let tower = [(2.2, 4.6), (2.18, 5.2), (2.0, 5.9), (1.62, 6.6), (1.08, 7.15), (0.5, 7.45)].map(|(r, h)| (r * k * SQRT_2, y + h * k - at.1));
    m.lathe(Paint::Matte, at, &tower, 4, FRAC_PI_4, false, &|s| shade(white, 1.0 - s as f32 * 0.02));
    let tower8 = tower.map(|(r, h)| (r * 0.96, h));
    m.lathe(Paint::Matte, at, &tower8, 8, PI / 8.0, false, &|_| shade(white, 0.97));
    let top = y + 7.45 * k - at.1;
    let pot = [(0.5, 0.0), (0.62, 0.12), (0.5, 0.24), (0.22, 0.3), (0.3, 0.5), (0.18, 0.75), (0.1, 0.9), (0.0, 1.25)].map(|(r, h)| (r * k, top + h * k));
    m.lathe(Paint::Metal, at, &pot, 10, 0.0, true, &|_| gold());
    // The door: a dark opening in a gilt frame, gilt lions on guard.
    let face = at + V(0.0, 0.0, -2.42 * k);
    m.block(Paint::Metal, face + V::Y * (y - at.1 + 1.35 * k), V(0.9 * k, 0.0, 0.0), V(0.0, 1.35 * k, 0.0), V(0.0, 0.0, 0.08), gold());
    m.block(Paint::Matte, face + V(0.0, y - at.1 + 1.1 * k, -0.05), V(0.55 * k, 0.0, 0.0), V(0.0, 1.1 * k, 0.0), V(0.0, 0.0, 0.06), rgb(0.1, 0.06, 0.04));
    for s in [-1.0, 1.0] {
        let p = face + V(s * 1.5 * k, y - at.1, -0.8 * k);
        m.lathe(Paint::Metal, p, &[(0.3 * k, 0.0), (0.3 * k, 0.3 * k), (0.2 * k, 0.6 * k), (0.22 * k, 0.9 * k), (0.0, 1.1 * k)], 8, 0.0, true, &|_| gold());
    }
}

/// Bindhyabasini, the hilltop temple of the goddess in old Pokhara's bazaar: a white shikhara with a red valance
/// and gilt pinnacle on a brick-paved terrace, smaller white shrines beside it, bells hung in white frames before
/// its door, prayer flags and lamps.
pub fn bindhyabasini() -> Model {
    let mut m = Model::default();
    let white = rgb(0.95, 0.95, 0.93);
    shikhara(&mut m, V(0.0, 0.0, 0.0), 1.0);
    m.footprint.push((square(3.1), 9.0));
    m.setting = true;
    // The terrace, reaching down into the hill.
    m.cuboid(Paint::Matte, V(-9.0, -4.0, -9.0), V(9.0, -0.02, 9.0), rgb(0.56, 0.34, 0.26));
    m.cuboid(Paint::Matte, V(-9.1, -0.02, -9.1), V(9.1, 0.0, 9.1), rgb(0.62, 0.56, 0.5));
    // Ganesh's and Saraswati's shrines beside the goddess's.
    shikhara(&mut m, V(6.2, 0.0, 2.5), 0.45);
    shikhara(&mut m, V(-6.2, 0.0, 3.5), 0.4);
    // Bells in white frames before the door.
    for s in [-1.0, 1.0] {
        let c = V(s * 2.6, 0.0, -5.4);
        for x in [-0.7, 0.7] {
            m.cuboid(Paint::Matte, c + V(x - 0.17, 0.0, -0.17), c + V(x + 0.17, 2.5, 0.17), white);
        }
        m.cuboid(Paint::Matte, c + V(-1.05, 2.5, -0.25), c + V(1.05, 2.85, 0.25), white);
        m.lathe(Paint::Metal, c + V::Y * 1.75, &[(0.0, 0.0), (0.34, 0.02), (0.3, 0.2), (0.2, 0.55), (0.06, 0.7), (0.0, 0.75)], 10, 0.0, true, &|_| shade(gold(), 0.8));
    }
    for (x, z) in [(-8.2, -8.2), (8.2, -8.2), (-8.2, 8.2), (8.2, 8.2)] {
        m.lamp(V(x, 0.0, z), 3.0);
    }
    for c in [V(-8.6, 0.0, -8.6), V(8.6, 0.0, -8.6), V(8.6, 0.0, 8.6)] {
        m.prayer_flags(V(0.0, 9.0, 0.0), c + V::Y * 3.0, 0.6);
    }
    m.tree(V(-7.0, 0.0, 7.5), 12.0, 4.2, 501, 0);
    m.tree(V(7.5, 0.0, 7.0), 10.0, 3.8, 502, 2);
    m.setting = false;
    m
}

/// Sarangkot's top: the three-deck concrete view tower on its paved hilltop, and the prayer flags strung from a tall
/// pole over it.
pub fn sarangkot() -> Model {
    let mut m = Model::default();
    let concrete = rgb(0.86, 0.85, 0.82);
    let red = rgb(0.70, 0.12, 0.10);
    let half = 5.0;
    let decks = [3.3, 6.6, 9.9];
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (0.0, -1.0), (0.0, 1.0), (-1.0, 0.0), (1.0, 0.0)] {
        let p = V(x * (half - 0.3), 0.0, z * (half - 0.3));
        m.cuboid(Paint::Matte, p + V(-0.25, -1.0, -0.25), p + V(0.25, decks[2], 0.25), concrete);
    }
    for (k, &y) in decks.iter().enumerate() {
        m.slab(Paint::Matte, V(0.0, 0.0, 0.0), half, y, y + 0.25, concrete);
        m.slab(Paint::Matte, V(0.0, 0.0, 0.0), half + 0.05, y + 0.18, y + 0.25, shade(concrete, 0.92));
        let corners = [V(-half, 0.0, -half), V(half, 0.0, -half), V(half, 0.0, half), V(-half, 0.0, half)].map(|c| c * 0.97 + V::Y * (y + 0.25));
        for e in 0..4 {
            // The stairs come up through the back of each lower deck.
            if k < 2 && e == 2 {
                m.railing(corners[2], corners[2].lerp(corners[3], 0.45), 1.0, concrete, red);
                continue;
            }
            let h = if k == 2 { 11.0 - y - 0.25 } else { 1.0 };
            m.railing(corners[e], corners[(e + 1) % 4], h, concrete, red);
        }
    }
    // Flights of stairs up the back, one between each pair of decks.
    let mut y0 = 0.0;
    for &y1 in &decks {
        let (a, b) = (V(-half + 0.6, y0, half - 0.8), V(-half + 0.6 + (y1 - y0) * 1.1, y1, half - 0.8));
        m.beam(Paint::Matte, a, b, 0.2, shade(concrete, 0.9));
        let n = ((y1 - y0) / 0.2) as usize;
        for j in 0..n {
            let p = a.lerp(b, (j as f32 + 0.5) / n as f32);
            m.cuboid(Paint::Matte, p + V(-0.14, 0.0, -0.6), p + V(0.14, 0.18, 0.6), shade(concrete, 0.95));
        }
        y0 = y1;
    }
    // The ground floor closed in as a tea room: white walls, a red band, a door and windows in front.
    m.slab(Paint::Matte, V(0.0, 0.0, 0.0), half - 0.45, -0.5, decks[0], rgb(0.93, 0.92, 0.88));
    m.slab(Paint::Matte, V(0.0, 0.0, 0.0), half - 0.4, decks[0] - 0.5, decks[0] - 0.2, red);
    m.cuboid(Paint::Matte, V(-0.6, 0.0, -half + 0.4), V(0.6, 2.2, -half + 0.5), rgb(0.12, 0.08, 0.06));
    for x in [-2.8, 2.8] {
        m.cuboid(Paint::Matte, V(x - 0.8, 1.0, -half + 0.4), V(x + 0.8, 2.2, -half + 0.5), rgb(0.1, 0.14, 0.18));
    }
    m.footprint.push((square(half + 0.1), 11.0));
    m.setting = true;
    m.cuboid(Paint::Matte, V(-8.5, -4.0, -8.5), V(8.5, 0.0, 8.5), rgb(0.5, 0.48, 0.44));
    let pole = V(-7.5, 0.0, -7.0);
    m.beam(Paint::Matte, pole, pole + V::Y * 9.0, 0.14, rgb(0.55, 0.45, 0.32));
    for (x, z) in [(-8.2, 8.2), (8.2, -8.2), (1.0, -8.3), (-8.3, 1.0)] {
        m.prayer_flags(pole + V::Y * 8.8, V(x, 1.4, z), 0.5);
    }
    for (x, z) in [(1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        m.prayer_flags(V(x * half, 10.2, z * half), V(x * 8.2, 1.2, z * 8.2), 0.4);
    }
    for (k, (x, z)) in [(-8.0, -3.0), (8.0, 3.0), (3.0, 8.0)].into_iter().enumerate() {
        m.banner(V(x, 0.0, z), 6.0, [rgb(0.1, 0.3, 0.78), rgb(0.95, 0.8, 0.1), rgb(0.93, 0.93, 0.9)][k]);
    }
    m.setting = false;
    m
}

/// A chautari, the resting place of dressed stone that people build round a pipal: a step to sit on, a paved top, the
/// old tree up through its middle with threads wound round it, and at the front edge a bagh-chal board set out with
/// its tigers and goats, for whoever sits down (content/games.json; the page plays it, src/core/games).
pub fn chautari() -> Model {
    let mut m = Model::default();
    let (step, half) = (3.15, 2.55);
    let (sit, top) = (0.60, 1.02); // the ground may rise 0.4 m across it
    let wall = skin([1.0, 0.98, 0.94, 1.0], STONE);
    m.slab(Paint::Matte, V::default(), step, -0.62, sit, wall);
    m.slab(Paint::Matte, V::default(), half, sit, top, wall);
    m.footprint.push((square(step), top));
    // Flagstones: one row along the step, seven by seven on top but for the earth the tree stands in.
    let flag = skin(rgb(0.60, 0.57, 0.51), CONCRETE);
    let lip = 0.04; // they stand out over the walls
    let mut lay = |x: f32, z: f32, w: f32, d: f32, y: f32, k: i32| {
        m.cuboid(Paint::Matte, V(x - w + 0.007, y - 0.06, z - d + 0.007), V(x + w - 0.007, y + 0.022 + hash(k, 1, 351) * 0.008, z + d - 0.007), shade(flag, 0.8 + hash(k, 2, 351) * 0.34));
    };
    let (wide, edge) = ((half + lip) / 7.0, (step + lip - half) / 2.0);
    for k in 0..49 {
        let (x, z) = (((k % 7) as f32 - 3.0) * wide * 2.0, ((k / 7) as f32 - 3.0) * wide * 2.0);
        if x.hypot(z) > 1.0 {
            lay(x, z, wide, wide, top, k);
        }
    }
    let long = (step + lip) / 8.0;
    for k in 0..8 {
        let x = -step - lip + long * (2 * k + 1) as f32;
        for (j, s) in [-1.0, 1.0].into_iter().enumerate() {
            lay(x, s * (half + edge), long, edge, sit, 60 + k * 4 + j as i32);
            lay(s * (half + edge), x, edge, long, sit, 62 + k * 4 + j as i32);
        }
    }
    m.setting = true;
    m.disc(Paint::Matte, V::default(), 1.42, top + 0.012, 16, 0.0, true, skin([0.8, 0.76, 0.7, 1.0], DIRT));
    pipal(&mut m, V(0.0, top, 0.0));
    bagh_chal(&mut m, V(0.0, top + 0.026, -2.06));
    m.setting = false;
    m
}

/// An old pipal: stems grown together into one ribbed trunk that spreads at the root, and boughs thrown out wide,
/// each with its own head of leaves.
fn pipal(m: &mut Model, foot: V) {
    let bark = skin(rgb(0.56, 0.52, 0.46), BARK);
    let up = |y: f32| foot + V::Y * y;
    m.limb(&[(up(-0.1), 1.12, 0.30), (up(0.28), 0.86, 0.25), (up(0.9), 0.69, 0.19), (up(1.9), 0.62, 0.15), (up(3.0), 0.64, 0.17), (up(3.9), 0.42, 0.2), (up(5.2), 0.2, 0.12), (up(6.8), 0.03, 0.0)], 30, bark);
    // Threads tied round it, one festival after another.
    for k in 0..9 {
        let y = 1.22 + k as f32 * 0.055;
        let dye = [rgb(0.76, 0.10, 0.10), rgb(0.94, 0.91, 0.84), rgb(0.93, 0.66, 0.12)][k % 3];
        m.limb(&[(up(y), 0.715, 0.09), (up(y + 0.04), 0.712, 0.09)], 30, dye);
    }
    // A head of leaves with its middle `lift` over `at`: a tree so low that its own trunk is hidden in it.
    let head = |m: &mut Model, at: V, lift: f32, r: f32, seed: i32| m.tree(at + V::Y * lift, r * 0.85, r, seed, 0);
    // A bough from the trunk by `elbow` to `tip`, thinning all the way; it forks at the elbow and again under its leaves,
    // and the forks run out as twigs inside them, in the crown's shade.
    let bough = |m: &mut Model, from: V, elbow: V, tip: V, thick: f32, seed: i32| {
        m.limb(&[(from, thick, 0.1), (from.lerp(elbow, 0.55), thick * 0.72, 0.09), (elbow, thick * 0.5, 0.07), (elbow.lerp(tip, 0.6), thick * 0.27, 0.04), (tip + (tip - elbow) * 0.45, 0.015, 0.0)], 10, shade(bark, 0.9));
        let way = tip - elbow;
        let side = way.cross(V::Y).norm();
        for j in 0..6 {
            let one = |salt: i32| hash(seed, j, salt);
            let at = [0.0, 0.05, 0.35, 0.45, 0.7, 0.8][j as usize];
            let (root, long) = (elbow.lerp(tip, at), way.len() * (1.15 - 0.45 * at) * (0.75 + 0.5 * one(371)));
            let go = (way.norm() * 0.55 + side * ((j % 2) as f32 * 2.0 - 1.0) * (0.5 + 0.5 * one(372)) + V::Y * (0.25 + 0.5 * one(373))).norm();
            let girth = thick * (0.36 - 0.24 * at);
            m.limb(&[(root, girth, 0.05), (root + go * long * 0.5 + V::Y * 0.08, girth * 0.5, 0.0), (root + go * long + V::Y * 0.3, 0.012, 0.0)], 6, shade(bark, 0.78));
        }
    };
    for k in 0..5 {
        let out = radial(k as f32 / 5.0 * TAU + 0.3);
        let tip = foot + out * 1.5 + V::Y * (7.4 + (k % 2) as f32 * 0.9);
        bough(m, up(3.2) + out * 0.1, up(5.2) + out * 0.6, tip, 0.34, 3740 + k);
        head(m, tip, 0.7, 2.5, 3700 + k);
    }
    for k in 0..8 {
        let one = |salt: i32| hash(k, 1, salt);
        let out = radial((k as f32 + one(361) * 0.5) / 8.0 * TAU);
        let (reach, rise) = (3.9 + one(362) * 1.4, 5.1 + one(363) * 0.9);
        let (elbow, tip) = (foot + out * (reach * 0.42) + V::Y * (rise * 0.72), foot + out * reach + V::Y * rise);
        bough(m, up(2.6) + out * 0.15, elbow, tip, 0.31, 3750 + k);
        head(m, tip, 0.8, 2.1 + one(365) * 0.4, 3710 + k);
        head(m, foot + out * (reach * 0.62) + V::Y * (rise + 1.5), 0.0, 2.3 + one(367) * 0.4, 3720 + k);
    }
}

/// A bagh-chal board on the stone at `at`, set out for a game seen from the front (-z): brass lines let into dark
/// stone, a tiger on each corner, the herd waiting on the player's right, the plate and a glass of tea on the left,
/// and round straw mats to sit on.
fn bagh_chal(m: &mut Model, at: V) {
    const STEP: f32 = 0.13;
    let brass = rgb(0.83, 0.58, 0.24);
    let face = at + V::Y * 0.055;
    m.cuboid(Paint::Matte, at - V(0.36, 0.03, 0.36), face + V(0.36, 0.0, 0.36), rgb(0.27, 0.29, 0.27));
    let point = |i: i32, j: i32| face + V((i - 2) as f32 * STEP, 0.0, (j - 2) as f32 * STEP);
    for k in 0..5 {
        m.beam(Paint::Metal, point(k, 0), point(k, 4), 0.007, brass);
        m.beam(Paint::Metal, point(0, k), point(4, k), 0.007, brass);
    }
    for (a, b, c, d) in [(0, 0, 4, 4), (0, 4, 4, 0), (0, 2, 2, 0), (2, 0, 4, 2), (4, 2, 2, 4), (2, 4, 0, 2)] {
        m.beam(Paint::Metal, point(a, b), point(c, d), 0.006, brass);
    }
    // Small enough that a body, a head and a tail say tiger; the page shows the cast ones close up.
    for (i, j) in [(0, 0), (4, 0), (0, 4), (4, 4)] {
        let p = point(i, j);
        let to = (V(0.0, face.1, face.2) - p).norm();
        let side = to.cross(V::Y);
        m.lathe(Paint::Metal, p, &[(0.042, 0.0), (0.042, 0.008), (0.0, 0.01)], 10, 0.0, false, &|_| brass);
        for s in [-1.0, 1.0] {
            m.beam(Paint::Metal, p + to * (0.026 * s) + V::Y * 0.006, p + to * (0.024 * s) + V::Y * 0.05, 0.026, shade(brass, 0.8));
        }
        m.block(Paint::Metal, p + V::Y * 0.058, to * 0.042, V::Y * 0.018, side * 0.019, brass);
        m.block(Paint::Metal, p + to * 0.05 + V::Y * 0.078, to * 0.017, V::Y * 0.017, side * 0.018, brass);
        m.beam(Paint::Metal, p - to * 0.04 + V::Y * 0.066, p - to * 0.055 + V::Y * 0.108, 0.009, brass);
    }
    for k in 0..20 {
        let p = at + V(-0.5 - (k % 4) as f32 * 0.085 - hash(k, 1, 371) * 0.015, 0.0, 0.24 - (k / 4) as f32 * 0.105 - hash(k, 2, 371) * 0.015);
        let ivory = shade(rgb(0.84, 0.78, 0.67), 0.86 + hash(k, 3, 371) * 0.22);
        m.lathe(Paint::Matte, p, &[(0.03, 0.0), (0.03, 0.007), (0.016, 0.012), (0.021, 0.034), (0.012, 0.05), (0.019, 0.063), (0.0, 0.082)], 8, 0.0, true, &|_| ivory);
    }
    m.lathe(Paint::Metal, at + V(0.62, 0.0, 0.12), &[(0.0, 0.004), (0.12, 0.006), (0.14, 0.022), (0.146, 0.022), (0.125, 0.0)], 20, 0.0, false, &|_| brass);
    m.lathe(Paint::Matte, at + V(0.5, 0.0, -0.2), &[(0.026, 0.0), (0.033, 0.075), (0.0, 0.076)], 10, 0.0, false, &|_| rgb(0.66, 0.42, 0.25));
    for mat in [at + V(0.0, 0.0, 0.74), V(0.0, at.1 - 0.42, at.2 - 0.79)] {
        for (r, y, c) in [(0.27, 0.032, rgb(0.72, 0.22, 0.16)), (0.235, 0.036, rgb(0.80, 0.66, 0.40)), (0.12, 0.039, rgb(0.24, 0.42, 0.30)), (0.08, 0.042, rgb(0.80, 0.66, 0.40))] {
            m.lathe(Paint::Matte, mat, &[(r, 0.0), (r, y), (0.0, y)], 22, 0.0, false, &|_| c);
        }
    }
}

/// Builds the landmark `id` (content/landmarks.json) with its `outline` in its own frame, if it is one we know.
pub fn build(id: &str, outline: &[P]) -> Option<Model> {
    match id {
        "tal-barahi" => Some(tal_barahi(outline)),
        "peace-pagoda" => Some(peace_pagoda()),
        "bindhyabasini" => Some(bindhyabasini()),
        "sarangkot" => Some(sarangkot()),
        "chautari" => Some(chautari()),
        _ => None,
    }
}

/// Where a landmark's foot goes: the lake for those standing in it (the island's top a metre above the water),
/// else the lowest ground under it, so it never floats.
pub fn on_lake(id: &str) -> Option<f32> {
    (id == "tal-barahi").then_some(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tal Barahi's island (OpenStreetMap way 44843317), metres from the temple in its frame, as
    /// content/landmarks.json places it.
    fn island() -> Vec<P> {
        vec![[-11.6, -43.0], [-14.2, -22.0], [-18.1, -9.9], [-5.9, 3.3], [-10.8, 4.9], [-11.5, 12.6], [1.9, 14.4], [18.2, -1.9], [22.5, -6.5], [23.2, -12.5], [25.2, -18.9], [22.5, -20.5], [25.0, -28.2], [27.6, -28.3], [30.8, -31.4], [30.5, -35.1], [30.0, -39.2], [27.1, -40.7], [28.1, -45.8], [24.9, -46.3], [23.5, -45.2], [17.5, -47.6], [11.0, -49.0], [3.8, -54.1], [-5.8, -51.4]]
    }

    fn all() -> Vec<(&'static str, Model)> {
        ["tal-barahi", "peace-pagoda", "bindhyabasini", "sarangkot", "chautari"].into_iter().map(|id| (id, build(id, &island()).unwrap()))
            .collect()
    }

    #[test]
    fn every_landmark_fits_the_budget() {
        // The budget per landmark: at most 6 draw calls, under 350,000 triangles.
        for (id, m) in all() {
            println!("{id}: {} draw calls, {} triangles, {:.2} m", m.draw_calls(), m.triangles(), m.height());
            assert!(m.draw_calls() <= 6, "{id}: {} draw calls", m.draw_calls());
            assert!(m.triangles() < 350_000, "{id}: {} triangles", m.triangles());
            assert!(m.triangles() > 200, "{id}: built nothing");
        }
    }

    #[test]
    fn heights_match_the_real_buildings() {
        // Real heights (content/landmarks.json gives the sources): the Peace Pagoda's 115 ft is published; the rest
        // are estimates from photographs, held here so the models don't drift from them.
        for (id, real, tolerance) in [("peace-pagoda", 35.05, 0.2), ("tal-barahi", 9.6, 0.3), ("bindhyabasini", 9.5, 0.3), ("sarangkot", 11.0, 0.3)] {
            let m = build(id, &island()).unwrap();
            assert!((m.height() - real).abs() <= tolerance, "{id}: {} m, real {real} m", m.height());
        }
    }

    #[test]
    fn meshes_are_well_formed() {
        for (id, m) in all() {
            for p in &m.parts {
                assert_eq!(p.pos.len(), p.nrm.len());
                assert_eq!(p.pos.len(), p.uv.len());
                assert_eq!(p.pos.len(), p.col.len());
                assert_eq!(p.idx.len() % 3, 0);
                assert!(p.idx.iter().all(|&i| (i as usize) < p.pos.len()), "{id}: index out of range");
                assert!(p.pos.iter().flatten().chain(p.nrm.iter().flatten()).all(|v| v.is_finite()), "{id}: not finite");
            }
        }
    }

    #[test]
    fn landmarks_stand_where_vehicles_cannot_pass() {
        for (id, m) in all() {
            assert!(!m.footprint.is_empty(), "{id}");
            assert!(m.footprint.iter().any(|(ring, _)| shape::contains(ring, [0.0, 0.0])), "{id}: its middle is open");
        }
    }

    #[test]
    fn the_same_landmark_builds_the_same_way() {
        let (a, b) = (tal_barahi(&island()), tal_barahi(&island()));
        assert_eq!(a.parts[0].pos, b.parts[0].pos);
        assert_eq!(a.parts[4].pos, b.parts[4].pos);
    }

    #[test]
    fn the_island_has_its_trees_ghat_and_lamps_but_the_temple_stays_clear() {
        let m = tal_barahi(&island());
        let [ghat, tip] = m.jetty.unwrap();
        assert_eq!(ghat, [3.8, -54.1]);
        assert!((tip[1] + 63.1).abs() < 0.1);
        assert!(m.parts[Paint::Leaves as usize].idx.len() / 6 >= 10 * 14, "too few trees");
        assert!(!m.parts[Paint::Flags as usize].idx.is_empty());
        assert!(!m.parts[Paint::Glow as usize].idx.is_empty());
        // No leaf card within the shrine wall.
        assert!(m.parts[Paint::Leaves as usize].pos.iter().all(|p| p[0].abs().max(p[2].abs()) > 3.0 || p[1] > 9.0));
    }

    #[test]
    fn the_chautari_is_low_enough_to_sit_on_and_its_tree_hangs_clear_of_heads() {
        let m = chautari();
        assert!((0.9..1.2).contains(&m.height()), "{} m", m.height());
        assert!(m.parts[Paint::Leaves as usize].pos.iter().all(|p| p[1] > 2.4), "leaves in the players' faces");
        // The board is within the front edge, and nothing of it is under the trunk.
        assert!(m.parts[Paint::Metal as usize].pos.iter().all(|p| p[2] > -2.55 && p[2] < -1.4 && p[1] > 0.8));
    }

    #[test]
    fn pagoda_and_stupa_builders_stack_their_parts() {
        let mut m = Model::default();
        let tiers = [Tier { half: 2.0, wall: 2.0, eave: 3.0, drop: 0.3, rise: 1.0, struts: 1 }];
        let tip = pagoda(&mut m, V(0.0, 0.0, 0.0), &Pagoda { plinth: &[(2.5, 0.5)], tiers: &tiers, finial: 1.0, base: rgb(1.0, 1.0, 1.0), wall: rgb(1.0, 0.0, 0.0), wood: rgb(0.2, 0.1, 0.0), roof: rgb(0.5, 0.5, 0.5), metal_roof: false });
        // Plinth 0.5, walls 2, eaves 0.3 below their top, roof 1, pinnacle 1.
        assert!((tip - 4.2).abs() < 1e-4, "{tip}");
        assert!((m.height() - tip).abs() < 1e-4);
        let mut s = Model::default();
        let tip = stupa(&mut s, V(0.0, 0.0, 0.0), &Stupa { terraces: &[(10.0, 2.0)], drum: (6.0, 4.0), dome: 4.0, harmika: (1.5, 2.0), eyes: true, umbrella: (2.0, 1.0), spire: (0.6, 5, 3.0), finial: 1.0, white: rgb(1.0, 1.0, 1.0), stairs: 0.0 });
        assert!((s.height() - tip).abs() < 1e-4);
        assert!(tip > 2.0 + 4.0 + 4.0);
    }
}
