//! The city (spec realistic-lakeside): its ground, every house of the city built as Nepali concrete houses, hotels
//! and shops, roads with their kerbs and footpaths, Phewa Lake (its boats are boats.rs), trees, power poles, street lights and
//! wires, and the wide mountain grid.
//!
//! Three levels of detail, each a few merged meshes per square tile so draw calls stay few (ADR 0020):
//! - far blocks: every house in the city as a box with windows, and every road as a plain strip, built once;
//! - mid tiles near the player: the houses' real walls, shops and roofs, the roads with their footpaths, kerbs,
//!   poles and street lights, and the trees;
//! - near tiles round the player: what makes a house Nepali up close (sunshades, balconies, signs, roof tanks,
//!   rebar), parked motorbikes and the wires.
//!
//! Mid and near tiles are built as the player moves, a few milliseconds a frame, nearest first, and dropped once
//! left behind. A far box sits just inside its house, so the house hides it wherever both are drawn.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::Mutex;
use std::time::Duration;

use bevy::asset::RenderAssetUsages;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::platform::time::Instant;
use bevy::prelude::*;
use saptara_sim::Heightfield;
use saptara_sim::seed::{hash, noise};
use saptara_sim::shape::{self, P};
use saptara_sim::tiles;

use crate::sky;
use crate::trees::{self, Cover, Lod, tuft};
use crate::textures::{self, Leaf, Shop, Skin, Wall, look};
use crate::world::{self, Terrain};

/// The page's map data, in the ground's metres: buildings `[n, height, x, z, …]`, roads `[n, kind, x, z, …]`
/// (kind 1 main road, 2 secondary, 3 local), water `[n, x, z, …]`, and the wide mountain grid with its
/// north-west corner.
pub struct Scene {
    pub buildings: Vec<f32>,
    pub roads: Vec<f32>,
    pub water: Vec<f32>,
    pub skyline: Option<(Heightfield, Vec2)>,
    /// 1 builds the full city; less shrinks every reach below and keeps far boxes within `SOFT_CITY` (the page
    /// sends 0.25 on software renderers).
    pub detail: f32,
    pub cover: Option<(Vec<u8>, u32, u32)>,
}

/// What the rest of the game needs from the streets once the city is built: roads for traffic and routes, house
/// outlines for collisions, and the lake. All in the ground's metres, (x, z).
#[derive(Resource, Default, Clone)]
pub struct Streets {
    /// Road kind (1 main, 2 secondary, 3 local) and centre line, for every road near the built area.
    pub roads: Vec<(u8, Vec<Vec2>)>,
    /// Every built house's outline, counter-clockwise in (x, z), with its height in metres.
    pub houses: Vec<(Vec<Vec2>, f32)>,
    /// Phewa's shoreline, or empty, and its water level in metres.
    pub lake: Vec<Vec2>,
    pub level: f32,
}

/// Far blocks: big, so the whole city is a few dozen draw calls even from a plane. Beyond `SPARSE` from the eye a
/// block hides its houses smaller than `SMALL` square metres, a pixel or two from there (kept as their own meshes,
/// not copies, to spare memory).
const BLOCK: f32 = 2_000.0;
const SPARSE: f32 = 2_200.0;
/// Far blocks this near the start are up before the first frame; the haze and the streets hide the rest going up.
const FAR_FIRST: f32 = 1_500.0;
const SMALL: f32 = 60.0;
/// Mid tiles: houses' real walls, streets and trees within `MID_REACH` of the player (from the eye, so less from
/// up high). Small enough that what is off screen, or outside the sun's shadow map, is skipped whole.
const MID: f32 = 384.0;
const MID_REACH: f32 = 465.0;
/// Near tiles: sunshades, balconies, signs, roof clutter, motorbikes and wires within `NEAR_REACH`; farther
/// away they are a few pixels.
const NEAR: f32 = 110.0;
const NEAR_REACH: f32 = 95.0;
/// Height above the ground counts this much more than distance along it in the reaches above (`Data::reach`).
const ALTITUDE: f32 = 1.6;
/// A tile stays until the player is this many times its reach away, so it isn't rebuilt going back and forth.
const SLACK: f32 = 1.12;
/// Building tiles takes at most this long a frame.
const BUDGET: Duration = Duration::from_micros(3_500);
/// After a respawn, behind the page's fade: this long a frame and this many meshes, until every tile in reach is in.
const RUSH: Duration = Duration::from_millis(22);
const RUSH_MESHES: usize = 12;
/// Without a GPU (`Scene::detail` below 1), far boxes stop this far from the start.
const SOFT_CITY: f32 = 1_500.0;
/// Far roads sample the ground this often: farther apart than near roads, which they lie just under.
const FAR_STEP: f32 = 24.0;
const BAY: f32 = 3.2;
/// How far round the lake its woods are drawn tree by tree from afar.
const LAKESIDE: f32 = 600.0;
/// A shop's storey is taller than the floors above it.
const SHOP_STOREY: f32 = 3.4;

/// Shop signs painted by the page (src/core/signs.ts): an RGBA atlas of `SIGN_COLS` × `SIGN_ROWS` flex boards,
/// row by row from the top, the last `HOTEL_SIGNS` naming hotels. Set before the city loads.
static SIGN_ATLAS: Mutex<Option<(Vec<u8>, u32, u32)>> = Mutex::new(None);
const SIGN_COLS: u32 = 2;
const SIGN_ROWS: u32 = 16;
const HOTEL_SIGNS: u32 = 8;

/// What is sold under each of the page's shop signs, in their order.
const SOLD: [Shop; (SIGN_COLS * SIGN_ROWS - HOTEL_SIGNS) as usize] = {
    use Shop::*;
    [
        Cafe, Grocery, Eatery, Trek, Counter, Counter, Pashmina, Eatery, Eatery, Hardware, Counter, Grocery, //
        Cafe, Trek, Counter, Counter, Grocery, Grocery, Books, Pashmina, Eatery, Eatery, Trek, Pashmina,
    ]
};

/// Keeps the page's sign atlas for the next city (see `SIGN_ATLAS`).
pub fn set_signs(rgba: Vec<u8>, width: u32, height: u32) {
    *SIGN_ATLAS.lock().unwrap_or_else(|e| e.into_inner()) = Some((rgba, width, height));
}

#[derive(Default)]
pub(crate) struct Builder {
    pub(crate) pos: Vec<[f32; 3]>,
    nrm: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    col: Vec<[f32; 4]>,
    pub(crate) idx: Vec<u32>,
}

impl Builder {
    pub(crate) fn vert(&mut self, p: Vec3, n: Vec3, uv: Vec2, c: [f32; 4]) -> u32 {
        self.pos.push(p.to_array());
        self.nrm.push(n.to_array());
        self.uv.push(uv.to_array());
        self.col.push(c);
        self.pos.len() as u32 - 1
    }

    /// A triangle facing along its first vertex's normal, whichever way it was listed.
    fn tri(&mut self, a: u32, b: u32, c: u32) {
        let p = |i: u32| Vec3::from_array(self.pos[i as usize]);
        let face = (p(b) - p(a)).cross(p(c) - p(a));
        if face.dot(Vec3::from_array(self.nrm[a as usize])) < 0.0 {
            self.idx.extend_from_slice(&[a, c, b]);
        } else {
            self.idx.extend_from_slice(&[a, b, c]);
        }
    }

    pub(crate) fn quad(&mut self, q: [u32; 4]) {
        self.tri(q[0], q[1], q[2]);
        self.tri(q[0], q[2], q[3]);
    }

    /// A flat face with corners `p` (in order round it) facing `n`, one colour, and texture coordinates `uv`.
    pub(crate) fn face_uv(&mut self, p: [Vec3; 4], n: Vec3, uv: [Vec2; 4], c: [f32; 4]) {
        let q = [0, 1, 2, 3].map(|k| self.vert(p[k], n, uv[k], c));
        self.quad(q);
    }

    pub(crate) fn face(&mut self, p: [Vec3; 4], n: Vec3, c: [f32; 4]) {
        self.face_uv(p, n, [Vec2::ZERO; 4], c);
    }

    /// A wall-like quad from `a` along `along` for `len` metres, `y0` to `y1`, facing `out`, with u running
    /// `u` and v from `v.1` at the foot to `v.0` at the top; colours at the foot and top.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn wall(&mut self, a: Vec3, along: Vec3, len: f32, y: (f32, f32), out: Vec3, u: (f32, f32), v: (f32, f32), c: ([f32; 4], [f32; 4])) {
        let at = |s: f32, h: f32| Vec3::new(a.x, h, a.z) + along * s;
        let q = [
            self.vert(at(0.0, y.0), out, Vec2::new(u.0, v.1), c.0),
            self.vert(at(len, y.0), out, Vec2::new(u.1, v.1), c.0),
            self.vert(at(len, y.1), out, Vec2::new(u.1, v.0), c.1),
            self.vert(at(0.0, y.1), out, Vec2::new(u.0, v.0), c.1),
        ];
        self.quad(q);
    }

    #[allow(clippy::too_many_arguments)]
    /// A box round `centre` with half-extent vectors `x`, `y` (up) and `z`; the top and underside get their own
    /// colours so slabs read lit above and shaded below.
    pub(crate) fn cuboid(&mut self, centre: Vec3, x: Vec3, y: Vec3, z: Vec3, side: [f32; 4], top: [f32; 4], under: [f32; 4]) {
        for (n, a, b, c) in [(x, y, z, side), (-x, y, z, side), (z, x, y, side), (-z, x, y, side), (y, x, z, top), (-y, x, z, under)] {
            let o = centre + n;
            self.face([o - a - b, o + a - b, o + a + b, o - a + b], n.normalize(), c);
        }
    }

    #[allow(clippy::too_many_arguments)]
    /// A prism from `a` to `b`, `sides` sides, radius `r0` tapering to `r1`, open at both ends unless `cap`.
    pub(crate) fn prism(&mut self, a: Vec3, b: Vec3, r0: f32, r1: f32, sides: usize, c: [f32; 4], cap: bool) {
        let axis = (b - a).normalize();
        let u = if axis.y.abs() < 0.9 { axis.cross(Vec3::Y).normalize() } else { axis.cross(Vec3::X).normalize() };
        let v = axis.cross(u);
        let first = self.pos.len() as u32;
        for k in 0..=sides {
            let t = k as f32 / sides as f32 * std::f32::consts::TAU;
            let n = u * t.cos() + v * t.sin();
            self.vert(a + n * r0, n, Vec2::ZERO, c);
            self.vert(b + n * r1, n, Vec2::ZERO, c);
        }
        for k in 0..sides as u32 {
            let (i, j) = (first + k * 2, first + k * 2 + 2);
            self.quad([i, j, j + 1, i + 1]);
        }
        if cap {
            // Both ends: a short wide prism (a wheel) seen from an open end shows only culled back faces.
            for (end, n, offset) in [(b, axis, 1), (a, -axis, 0)] {
                let lid = self.vert(end, n, Vec2::ZERO, c);
                for k in 0..sides as u32 {
                    let (i, j) = (first + k * 2 + offset, first + k * 2 + 2 + offset);
                    let (pi, pj) = (Vec3::from_array(self.pos[i as usize]), Vec3::from_array(self.pos[j as usize]));
                    let (vi, vj) = (self.vert(pi, n, Vec2::ZERO, c), self.vert(pj, n, Vec2::ZERO, c));
                    self.tri(lid, vi, vj);
                }
            }
        }
    }

    fn tris(&self) -> usize {
        self.idx.len() / 3
    }

    /// The mesh built so far, copied out at its exact size (the GPU keeps it; the CPU copy goes after upload),
    /// leaving the builder empty to reuse.
    pub(crate) fn take(&mut self) -> Option<Mesh> {
        let mut mesh = (!self.idx.is_empty()).then(|| {
            Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos.clone())
                .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nrm.clone())
                .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv.clone())
                .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col.clone())
                .with_inserted_indices(Indices::U32(self.idx.clone()))
        });
        self.clear();
        mesh.iter_mut().for_each(crate::quality::pack_mesh); // now, not with the frame's others: a city builds hundreds at once
        mesh
    }

    /// The mesh, moving the builder's buffers into it rather than copying them.
    fn into_mesh(self) -> Option<Mesh> {
        (!self.idx.is_empty()).then(|| {
            Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
                .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nrm)
                .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
                .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
                .with_inserted_indices(Indices::U32(self.idx))
        })
    }

    /// Spawns a far block's mesh, if any: it neither casts nor receives a shadow (the sun's shadow map ends long
    /// before it), which spares its pixels the shadow lookup.
    fn spawn_once<M: bevy::pbr::Material>(&mut self, commands: &mut Commands, meshes: &mut Assets<Mesh>, material: &Handle<M>) -> Option<Entity> {
        let mesh = self.take()?;
        Some(commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(material.clone()), Terrain, NotShadowCaster, NotShadowReceiver)).id())
    }

    /// Moves `other`'s triangles into this mesh, its untagged vertices (alpha 1) tagged as `default` (`textures::look`).
    fn absorb(&mut self, other: &mut Builder, default: f32) {
        let base = self.pos.len() as u32;
        self.pos.append(&mut other.pos);
        self.nrm.append(&mut other.nrm);
        self.uv.append(&mut other.uv);
        self.col.extend(other.col.drain(..).map(|c| if (c[3] - 1.0).abs() < 1e-3 { [c[0], c[1], c[2], default] } else { c }));
        self.idx.extend(other.idx.drain(..).map(|i| i + base));
    }

    fn clear(&mut self) {
        self.pos.clear();
        self.nrm.clear();
        self.uv.clear();
        self.col.clear();
        self.idx.clear();
    }

    /// Spawns the merged mesh, if any, and empties the builder; `shadow` says whether it casts into the sun's
    /// shadow map.
    fn spawn<M: bevy::pbr::Material>(&mut self, commands: &mut Commands, meshes: &mut Assets<Mesh>, material: &Handle<M>, shadow: bool) -> Option<Entity> {
        let mesh = self.take()?;
        let e = commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(material.clone()), Terrain)).id();
        if !shadow {
            commands.entity(e).insert(NotShadowCaster);
        }
        Some(e)
    }
}

/// Splits `[n, extra…, x, z, …]` records into their extra values and points.
fn records(data: &[f32], extra: usize) -> Vec<(&[f32], Vec<Vec2>)> {
    let mut out = Vec::new();
    let mut k = 0;
    while k + extra < data.len() {
        let n = data[k] as usize;
        let end = k + 1 + extra + n * 2;
        if end > data.len() {
            break; // a short record is a bug upstream; build what came before it
        }
        let pts = data[k + 1 + extra..end].chunks(2).map(|p| Vec2::new(p[0], p[1])).collect();
        out.push((&data[k + 1..k + 1 + extra], pts));
        k = end;
    }
    out
}

fn flat(ring: &[Vec2]) -> Vec<P> {
    ring.iter().map(|p| p.to_array()).collect()
}

pub(crate) fn lin(r: f32, g: f32, b: f32) -> [f32; 4] {
    Color::srgb(r, g, b).to_linear().to_f32_array()
}

pub(crate) fn scale(c: [f32; 4], k: f32) -> [f32; 4] {
    [c[0] * k, c[1] * k, c[2] * k, c[3]]
}

/// One of `list`, chosen by `h` in 0..1.
pub(crate) fn pick<T: Copy>(list: &[T], h: f32) -> T {
    list[(h * list.len() as f32) as usize % list.len()]
}

/// Paint colours of Pokhara houses, weighted toward white, cream and bare concrete.
const PAINT: [(f32, f32, f32); 21] = [
    (0.90, 0.90, 0.88),
    (0.90, 0.90, 0.88),
    (0.86, 0.86, 0.83),
    (0.92, 0.90, 0.82),
    (0.74, 0.42, 0.29),
    (0.88, 0.84, 0.72),
    (0.90, 0.82, 0.64),
    (0.80, 0.70, 0.67),
    (0.62, 0.62, 0.60),
    (0.60, 0.71, 0.80),
    (0.64, 0.75, 0.67),
    (0.88, 0.78, 0.50),
    (0.66, 0.40, 0.29),
    (0.55, 0.55, 0.53),
    (0.56, 0.69, 0.56),
    (0.72, 0.72, 0.70),
    (0.42, 0.61, 0.63),
    (0.45, 0.62, 0.76),
    (0.78, 0.67, 0.57),
    (0.69, 0.74, 0.53),
    (0.88, 0.85, 0.79),
];

/// Contrasting paint for slab bands and parapet copings.
const TRIM: [(f32, f32, f32); 6] = [(0.95, 0.95, 0.93), (0.48, 0.12, 0.10), (0.22, 0.38, 0.26), (0.92, 0.82, 0.58), (0.55, 0.55, 0.55), (0.29, 0.34, 0.48)];

/// Corrugated tin roofs: green, red, blue and plain galvanised gone dull.
const TIN: [(f32, f32, f32); 5] = [(0.20, 0.38, 0.28), (0.52, 0.17, 0.12), (0.16, 0.33, 0.58), (0.55, 0.56, 0.57), (0.42, 0.24, 0.16)];

/// Flex signboards when the page sent no painted ones: red, blue, yellow, green, white, orange, maroon.
const SIGNS: [(f32, f32, f32); 7] = [(0.78, 0.10, 0.10), (0.10, 0.27, 0.66), (0.95, 0.78, 0.12), (0.10, 0.50, 0.26), (0.92, 0.92, 0.90), (0.95, 0.47, 0.10), (0.50, 0.08, 0.12)];


/// One tile's meshes as they are built, by kind of surface; spawned merged into one mesh that casts shadows, one
/// laid on the ground that doesn't, and the leaves.
#[derive(Default)]
struct Parts {
    walls: Builder,
    open: Builder,
    signs: Builder,
    plain: Builder,
    gloss: Builder,
    leaves: Builder,
    road: Builder,
    paving: Builder,
    kerb: Builder,
    glow: Builder,
    solid: Builder,
    flat: Builder,
}

impl Parts {
    /// Spawns up to `most` of the merged meshes with their materials into `out`, leaving the builders empty; adds
    /// their triangles to `tris` (standing, on the ground, leaves). Whether none is left.
    fn spawn(&mut self, commands: &mut Commands, meshes: &mut Assets<Mesh>, m: &Materials, out: &mut Vec<Entity>, tris: &mut [usize; 3], most: usize) -> bool {
        for (b, kind) in [(&mut self.walls, look::FACADE), (&mut self.open, look::SHOP), (&mut self.signs, look::SIGN), (&mut self.plain, look::MATTE), (&mut self.gloss, look::GLOSS), (&mut self.glow, look::GLOW)] {
            self.solid.absorb(b, kind);
        }
        for (b, kind) in [(&mut self.road, look::ROAD), (&mut self.paving, look::skin(Skin::Pavers)), (&mut self.kerb, look::KERB)] {
            self.flat.absorb(b, kind);
        }
        let mut left = most;
        for (k, (b, shadow)) in [(&mut self.solid, true), (&mut self.flat, false), (&mut self.leaves, true)].into_iter().enumerate() {
            if b.idx.is_empty() {
                continue;
            }
            if left == 0 {
                return false;
            }
            left -= 1;
            tris[k] += b.tris();
            out.extend(if k == 2 { b.spawn(commands, meshes, &m.leaves, shadow) } else { b.spawn(commands, meshes, &m.city, shadow) });
        }
        true
    }

    fn clear(&mut self) {
        for b in [&mut self.walls, &mut self.open, &mut self.signs, &mut self.plain, &mut self.gloss, &mut self.leaves, &mut self.road, &mut self.paving, &mut self.kerb, &mut self.glow, &mut self.solid, &mut self.flat] {
            b.clear();
        }
    }
}

/// A colour tagged as a kind of surface (`textures::look`).
pub(crate) fn on(c: [f32; 4], kind: f32) -> [f32; 4] {
    [c[0], c[1], c[2], kind]
}

/// The city's materials.
struct Materials {
    city: Handle<textures::Facade>,
    leaves: Handle<textures::Leaves>,
    far: Handle<textures::FarWalls>,
}

/// Uniform grid over the ground for "what is near here".
struct Grid<T> {
    cell: f32,
    cells: HashMap<(i32, i32), Vec<T>>,
}

impl<T: Copy> Grid<T> {
    fn new(cell: f32) -> Self {
        Self { cell, cells: HashMap::new() }
    }

    fn key(&self, p: Vec2) -> (i32, i32) {
        ((p.x / self.cell).floor() as i32, (p.y / self.cell).floor() as i32)
    }

    fn insert(&mut self, lo: Vec2, hi: Vec2, item: T) {
        let ((x0, z0), (x1, z1)) = (self.key(lo), self.key(hi));
        for x in x0..=x1 {
            for z in z0..=z1 {
                self.cells.entry((x, z)).or_default().push(item);
            }
        }
    }

    fn near(&self, p: Vec2) -> &[T] {
        self.cells.get(&self.key(p)).map_or(&[], |v| v.as_slice())
    }
}

/// A road segment in the lookup grid: its ends, half its width and which road it belongs to.
type Lane = (Vec2, Vec2, f32, usize);

/// A road as built: its kind and width, its centre line resampled every 6 m (as points and as plain pairs for
/// `tiles::runs`), the distance along it at each point, and its bounds.
struct Road {
    kind: f32,
    width: f32,
    pts: Vec<Vec2>,
    flat: Vec<P>,
    along: Vec<f32>,
    lo: Vec2,
    hi: Vec2,
}

impl Road {
    fn new(kind: f32, line: &[Vec2], step: f32) -> Self {
        let pts = resample(line, step);
        let mut along = Vec::with_capacity(pts.len());
        let mut d = 0.0;
        for (k, p) in pts.iter().enumerate() {
            if k > 0 {
                d += p.distance(pts[k - 1]);
            }
            along.push(d);
        }
        let (lo, hi) = pts.iter().fold((Vec2::MAX, Vec2::MIN), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
        Self { kind, width: road_width(kind), flat: flat(&pts), pts, along, lo, hi }
    }

    fn touches(&self, key: (i32, i32), size: f32) -> bool {
        let lo = Vec2::new(key.0 as f32, key.1 as f32) * size;
        let pad = Vec2::splat(self.width);
        (self.lo - pad).cmple(lo + Vec2::splat(size)).all() && (self.hi + pad).cmpge(lo).all()
    }
}

/// A power pole beside a main road, and the top and cross-arm of the one before it, which its wires come from.
struct Pole {
    foot: Vec3,
    arm: Vec3,
    dir: Vec3,
    seed: (i32, i32),
    prev: Option<(Vec3, Vec3)>,
}

impl Pole {
    /// Where its street light hangs, if it has one.
    fn lamp(&self) -> Option<Vec3> {
        (hash(self.seed.0, self.seed.1, 20) < 0.6).then(|| self.foot + Vec3::Y * 7.3 - self.arm * 1.8)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Layer {
    Mid,
    Near,
}

impl Layer {
    fn size(self) -> f32 {
        match self {
            Layer::Mid => MID,
            Layer::Near => NEAR,
        }
    }
}

/// A tile being built, a few houses a frame: its layer and key, and the next of its houses to build.
struct Job {
    layer: Layer,
    key: (i32, i32),
    next: usize,
    /// When it started and over how many frames, for the log.
    started: Instant,
    frames: u32,
    /// Its meshes spawned so far.
    entities: Vec<Entity>,
}

/// Everything a tile is built from, kept from loading.
struct Data {
    ground: Heightfield,
    /// Every house: outline (counter-clockwise in (x, z)) and height. Its index seeds its look.
    houses: Vec<(Vec<Vec2>, f32)>,
    /// House indices by the mid and the near tile their first corner is in.
    mid: HashMap<(i32, i32), Vec<u32>>,
    near: HashMap<(i32, i32), Vec<u32>>,
    indoors: Grid<u32>,
    roads: Vec<Road>,
    lanes: Grid<Lane>,
    poles: Vec<Pole>,
    lake: Vec<P>,
    /// Phewa's water level, if the city has a lake.
    level: Option<f32>,
    /// The valley floor's height: the lake's, or the lowest ground.
    floor: f32,
    cover: Option<Cover>,
    lake_lo: Vec2,
    lake_hi: Vec2,
    /// Boat stands on the shore and the paragliders' fields, kept clear of trees.
    stands: Vec<Vec2>,
    airfields: Vec<Vec<Vec2>>,
    /// The landmarks' own ground (landmarks::covers).
    landmark: Box<dyn Fn(Vec2) -> bool + Send + Sync>,
    painted: bool,
    /// Mid and near reach, smaller without a GPU.
    reach: (f32, f32),
}

impl Data {
    /// How far across the ground `layer`'s tiles are built from `altitude` metres up. Height counts more than
    /// distance along the ground: from above a box shows the roof a house has, and a plane outruns tiles anyway.
    fn reach(&self, layer: Layer, altitude: f32) -> f32 {
        tiles::ground_reach((if layer == Layer::Mid { self.reach.0 } else { self.reach.1 }) * crate::quality::now().reach, altitude * ALTITUDE)
    }

    fn on_road(&self, p: Vec2, pad: f32) -> bool {
        self.lanes.near(p).iter().any(|&(a, b, half, _)| distance_to_segment(p, a, b) < half + pad)
    }

    /// Whether `p` lies between a road and the houses along it, where people walk and park (`forecourt`).
    fn paved(&self, p: Vec2) -> bool {
        self.on_road(p, 8.0)
            && self.indoors.near(p).iter().any(|&h| {
                let ring = &self.houses[h as usize].0;
                (0..ring.len()).any(|e| distance_to_segment(p, ring[e], ring[(e + 1) % ring.len()]) < 4.2)
            })
    }

    /// The nearest tile in reach of `me` that isn't built: mid tiles before near ones at the same distance.
    fn next(&self, shown: &HashMap<(Layer, (i32, i32)), Vec<Entity>>, me: Vec2, altitude: f32) -> Option<Job> {
        let mut best: Option<(f32, Layer, (i32, i32))> = None;
        for layer in [Layer::Mid, Layer::Near] {
            for key in tiles::around(me.to_array(), layer.size(), self.reach(layer, altitude)) {
                let d = tiles::distance(me.to_array(), key, layer.size());
                if !shown.contains_key(&(layer, key)) && best.is_none_or(|(b, ..)| d < b) {
                    best = Some((d, layer, key));
                }
            }
        }
        best.map(|(_, layer, key)| Job { layer, key, next: 0, started: Instant::now(), frames: 0, entities: Vec::new() })
    }

    /// What lights the streets at night (`weather::light_streets`): the lamps, and the shops open to a street.
    fn glow(&self) -> impl Iterator<Item = (Vec2, f32, f32)> {
        let lamps = self.poles.iter().filter_map(Pole::lamp).map(|p| (Vec2::new(p.x, p.z), 1.0, 9.0));
        let shops = self.houses.iter().enumerate().filter(|(i, _)| hash(*i as i32, 2, 1) < 0.8).flat_map(|(_, (ring, _))| {
            ring.iter().zip(ring.iter().cycle().skip(1)).filter_map(|(&a, &b)| {
                let (mid, out) = ((a + b) / 2.0, Vec2::new(b.y - a.y, a.x - b.x).normalize_or_zero());
                let width = a.distance(b);
                (width >= 2.0 && self.on_road(mid + out * 4.0, 3.0)).then(|| (mid + out * 2.5, 0.045 * width.min(9.0), 6.0))
            })
        });
        lamps.chain(shops)
    }

    /// Builds `job` into `parts` until `deadline` (to the end without one); whether it's done.
    fn build(&self, parts: &mut Parts, job: &mut Job, deadline: Option<Instant>) -> bool {
        let list = match job.layer {
            Layer::Mid => self.mid.get(&job.key),
            Layer::Near => self.near.get(&job.key),
        };
        let list = list.map_or(&[][..], |l| l.as_slice());
        let site = Site {
            painted: self.painted,
            street: &|p| self.on_road(p, 3.0),
            // Bikes stay off main carriageways but crowd the edges of lanes, as they do.
            free: &|p| !self.lanes.near(p).iter().any(|&(a, b, half, _)| distance_to_segment(p, a, b) < half + if half < 3.0 { -1.3 } else { 0.3 }),
            surface: &|p| {
                let path = town(&self.ground, self.level.unwrap_or(0.0), p) && self.lanes.near(p).iter().any(|&(a, b, half, _)| half >= 3.5 && (half..half + 2.1).contains(&distance_to_segment(p, a, b)));
                self.ground.height_at(p.x, p.y) + if path { road_lift(2.0) + 0.13 } else { 0.0 }
            },
        };
        let late = || deadline.is_some_and(|d| Instant::now() >= d);
        while job.next < list.len() {
            let i = list[job.next] as usize;
            let (ring, height) = &self.houses[i];
            house(parts, &self.ground, i as i32, ring, *height, &site, job.layer == Layer::Mid);
            job.next += 1;
            if late() {
                return false;
            }
        }
        // Then its trees, a row at a time, and a mid tile's streets or a near tile's wires, grass and shore.
        let rows = (job.layer.size() / trees::STEP) as usize + 3;
        while job.next < list.len() + rows {
            self.trees(parts, job.layer, job.key, job.next - list.len());
            job.next += 1;
            if late() {
                return false;
            }
        }
        if job.next == list.len() + rows {
            match job.layer {
                Layer::Mid => self.streets(parts, job.key),
                Layer::Near => {
                    self.wires(parts, job.key);
                    self.tufts(parts, job.key);
                    self.shore(parts, job.key);
                }
            }
            job.next += 1;
        }
        true
    }

    /// The tree at a point of the trees' grid, if one stands there.
    fn tree(&self, gx: i32, gz: i32) -> Option<trees::Tree> {
        trees::at(&self.ground, self.cover.as_ref(), gx, gz, self.floor, |p| {
            if hash(p.x as i32, p.y as i32, 77) >= crate::quality::now().foliage
                || self.on_road(p, 1.2)
                || self.indoors.near(p).iter().any(|&h| shape::contains(&self.houses[h as usize].0, p.to_array()))
                || self.airfields.iter().any(|a| a.len() >= 3 && shape::contains(a, p.to_array()))
                || self.stands.iter().any(|s| p.distance_squared(*s) < 900.0)
                || (self.landmark)(p)
                || (p.cmpge(self.lake_lo).all() && p.cmple(self.lake_hi).all() && shape::contains(&self.lake, p.to_array()))
            {
                trees::Site::Closed
            } else if self.on_road(p, 6.0) {
                trees::Site::Street
            } else {
                trees::Site::Open
            }
        })
    }

    /// Row `row` of a tile's trees: the trees themselves in a near tile, pictures of them in a mid tile, which hide
    /// where the near tiles stand.
    fn trees(&self, parts: &mut Parts, layer: Layer, key: (i32, i32), row: usize) {
        if layer == Layer::Near && crate::quality::now().level as u8 == 0 {
            return;
        }
        let size = layer.size();
        let from = (Vec2::new(key.0 as f32, key.1 as f32) * size / trees::STEP).floor().as_ivec2();
        for gx in from.x..=from.x + (size / trees::STEP) as i32 + 2 {
            let Some(tree) = self.tree(gx, from.y + row as i32) else { continue };
            // Its tile is the one its foot is in, as leaf_place.wesl tells which pictures to hide.
            if tiles::key([tree.foot.x, tree.foot.z], size) != key {
                continue;
            }
            match layer {
                Layer::Near => tree.build(&mut parts.plain, &mut parts.leaves),
                Layer::Mid => tree.picture(&mut parts.leaves, Lod::Mid),
            }
        }
    }

    /// A far block's trees, spread out and larger: they hide where the mid tiles stand.
    fn far_trees(&self, key: (i32, i32), leaves: &mut Builder) {
        let step = trees::STEP * trees::SPARE as f32;
        let lo = Vec2::new(key.0 as f32, key.1 as f32) * BLOCK;
        let (from, to) = ((lo / step).ceil().as_ivec2(), ((lo + BLOCK) / step).ceil().as_ivec2());
        let (near, far) = (self.lake_lo - LAKESIDE, self.lake_hi + LAKESIDE);
        let closed = |gx: i32, gz: i32| {
            let p = Vec2::new(gx as f32, gz as f32) * trees::STEP;
            p.cmpge(near).all() && p.cmple(far).all() && self.cover.as_ref().is_some_and(|c| c.at(p).wood > 0.6)
        };
        for (x, z) in (from.x..to.x).flat_map(|x| (from.y..to.y).map(move |z| (x, z))) {
            // Any one of the block's trees, so no rows show from the air.
            let [i, j] = [141, 142].map(|salt| (hash(x, z, salt) * trees::SPARE as f32) as i32);
            let (gx, gz) = (x * trees::SPARE + i, z * trees::SPARE + j);
            if !closed(gx, gz) && let Some(tree) = self.tree(gx, gz) {
                tree.picture(leaves, Lod::Far);
            }
        }
        let step = trees::STEP * trees::WOOD as f32;
        let (from, to) = ((lo.max(near) / step).ceil().as_ivec2(), ((lo + BLOCK).min(far) / step).ceil().as_ivec2());
        for (x, z) in (from.x..to.x).flat_map(|x| (from.y..to.y).map(move |z| (x, z))) {
            let [i, j] = [143, 144].map(|salt| (hash(x, z, salt) * trees::WOOD as f32) as i32);
            let (gx, gz) = (x * trees::WOOD + i, z * trees::WOOD + j);
            if closed(gx, gz) && let Some(tree) = self.tree(gx, gz) {
                tree.picture(leaves, Lod::Wood);
            }
        }
    }

    /// A mid tile's streets: the roads' asphalt and shoulders, footpaths and kerbs beside the main roads, and their
    /// poles and street lights.
    fn streets(&self, parts: &mut Parts, key: (i32, i32)) {
        for (r, road) in self.roads.iter().enumerate().filter(|(_, road)| road.touches(key, MID)) {
            for run in tiles::runs(&road.flat, MID, key) {
                road_strip(&mut parts.road, &self.ground, road, run.clone(), road_lift(road.kind), true);
                if road.kind <= 2.0 {
                    // Footpaths stop wherever they would lie on another road: a junction, or the other half of a
                    // dual carriageway. The next way of the same road runs on beside them, so it never cuts them.
                    let crossing = |p: Vec2| !town(&self.ground, self.level.unwrap_or(0.0), p) || self.lanes.near(p).iter().any(|&(a, b, half, o)| o != r && distance_to_segment(p, a, b) < half + 0.6);
                    footpaths(&mut parts.paving, &mut parts.kerb, &self.ground, road, run, &crossing);
                }
            }
        }
        for p in self.poles.iter().filter(|p| tiles::key([p.foot.x, p.foot.z], MID) == key) {
            pole(parts, p);
        }
    }

    /// A near tile's grass and weeds on open ground, in drifts, drier in places: none on Low, sparser on Medium.
    fn tufts(&self, parts: &mut Parts, key: (i32, i32)) {
        let step = match crate::quality::now().level as u8 {
            0 => return,
            1 => 2.2,
            _ => 1.4,
        };
        let lo = Vec2::new(key.0 as f32, key.1 as f32) * NEAR;
        let (gx0, gz0) = ((lo.x / step).ceil() as i32, (lo.y / step).ceil() as i32);
        let (gx1, gz1) = (((lo.x + NEAR) / step).ceil() as i32, ((lo.y + NEAR) / step).ceil() as i32);
        for gx in gx0..gx1 {
            for gz in gz0..gz1 {
                let p = Vec2::new(gx as f32 + hash(gx, gz, 120) - 0.5, gz as f32 + hash(gx, gz, 121) - 0.5) * step;
                let drift = noise(p.x / 14.0, p.y / 14.0, 4096, 122);
                if hash(gx, gz, 123) > drift * 1.1 - 0.2
                    || self.on_road(p, 2.4)
                    || self.paved(p)
                    || self.indoors.near(p).iter().any(|&h| shape::contains(&self.houses[h as usize].0, p.to_array()))
                    || self.airfields.iter().any(|a| a.len() >= 3 && shape::contains(a, p.to_array()))
                    || self.stands.iter().any(|s| p.distance_squared(*s) < 400.0)
                    || (p.cmpge(self.lake_lo).all() && p.cmple(self.lake_hi).all() && shape::contains(&self.lake, p.to_array()))
                {
                    continue;
                }
                let roll = hash(gx, gz, 124);
                let dry = noise(p.x / 30.0, p.y / 30.0, 4096, 125) > 0.6;
                // Each with how light it stands: broad leaves are dull with the dust of the dry season.
                let (leaf, w, light) = if dry && roll < 0.7 {
                    (Leaf::DryGrass, 0.8, 1.0)
                } else if roll < 0.45 {
                    (Leaf::Grass, 0.8, 0.9)
                } else if roll < 0.66 {
                    (Leaf::DryGrass, 0.7, 1.0)
                } else if roll < 0.93 {
                    (Leaf::Weeds, 0.6, 0.62)
                } else if roll < 0.97 {
                    (Leaf::Fern, 0.7, 0.45)
                } else {
                    (Leaf::Flowers, 0.5, 0.7)
                };
                let k = (0.85 + hash(gx, gz, 126) * 0.25) * light;
                let foot = Vec3::new(p.x, self.ground.height_at(p.x, p.y), p.y);
                // Lit grass is lighter than the photographed ground's average, which holds its shadows.
                tuft(&mut parts.leaves, leaf, foot, w * (0.8 + hash(gx, gz, 127) * 0.5), hash(gx, gz, 128) * 3.1, 2, lin(k * 1.3, k * 1.3, k * 1.2));
            }
        }
    }

    /// A near tile's lake shore: stands of reeds and grass in the shallows, and mats of water hyacinth afloat beside
    /// them, in stretches; the boat stands stay clear.
    fn shore(&self, parts: &mut Parts, key: (i32, i32)) {
        let Some(level) = self.level.filter(|_| crate::quality::now().level > crate::quality::Level::Low) else { return };
        let ring = &self.lake;
        for e in 0..ring.len() {
            let (a, b) = (Vec2::from(ring[e]), Vec2::from(ring[(e + 1) % ring.len()]));
            if tiles::key(((a + b) / 2.0).to_array(), NEAR) != key {
                continue;
            }
            let len = a.distance(b);
            let along = (b - a) / len.max(1e-3);
            let side = Vec2::new(-along.y, along.x);
            let water = if shape::contains(ring, ((a + b) / 2.0 + side * 1.5).to_array()) { side } else { -side };
            for k in 0..(len / 1.1) as i32 {
                let p = a + along * (k as f32 + 0.5) * 1.1;
                let (x, z) = ((p.x * 0.9) as i32, (p.y * 0.9) as i32);
                if self.stands.iter().any(|s| p.distance_squared(*s) < 900.0) {
                    continue;
                }
                let reeds = noise(p.x / 45.0, p.y / 45.0, 4096, 130);
                let mats = noise(p.x / 28.0, p.y / 28.0, 4096, 131);
                if reeds > 0.55 && hash(x, z, 132) < (reeds - 0.55) * 4.0 {
                    let out = hash(x, z, 133) * 2.5 - 0.3;
                    let q = p + water * out;
                    let leaf = Leaf::DryGrass;
                    let foot = Vec3::new(q.x, level - 0.25, q.y).max(Vec3::new(q.x, self.ground.height_at(q.x, q.y) - 0.1, q.y));
                    tuft(&mut parts.leaves, leaf, foot, 1.8 + hash(x, z, 135) * 1.2, hash(x, z, 136) * 3.0, 2, lin(0.92, 0.9, 0.82));
                }
                if mats > 0.58 {
                    for j in 0..1 + ((mats - 0.58) * 12.0) as i32 {
                        let q = p + water * (0.4 + hash(x, z * 8 + j, 137) * 4.0) + along * (hash(x, z * 8 + j, 138) - 0.5);
                        tuft(&mut parts.leaves, Leaf::Weeds, Vec3::new(q.x, level - 0.04, q.y), 0.7 + hash(x, z * 8 + j, 139) * 0.5, hash(x, z * 8 + j, 140) * 3.0, 2, lin(0.85, 0.95, 0.85));
                    }
                }
            }
        }
    }

    /// A near tile's wires: from each of its poles back to the one before it.
    fn wires(&self, parts: &mut Parts, key: (i32, i32)) {
        let black = lin(0.03, 0.03, 0.03);
        for p in self.poles.iter().filter(|p| tiles::key([p.foot.x, p.foot.z], NEAR) == key) {
            let Some((prev, prev_arm)) = p.prev else { continue };
            let (top, seed) = (p.foot + Vec3::Y * 8.2, p.seed);
            for (k, off) in [-0.75f32, -0.25, 0.25, 0.75].into_iter().enumerate() {
                let sag = 0.35 + hash(seed.0, seed.1, k as i32) * 0.4;
                span(&mut parts.plain, prev - Vec3::Y * 0.45 + prev_arm * off, top - Vec3::Y * 0.45 + p.arm * off, sag, 0.016, black);
            }
            // Telephone and cable-TV bundles, lower and slacker.
            for (k, drop) in [1.5f32, 1.62, 1.75, 1.95, 2.15].into_iter().enumerate() {
                let sag = 0.9 + hash(seed.0, seed.1, 10 + k as i32) * 0.9;
                span(&mut parts.plain, prev - Vec3::Y * drop - prev_arm * 0.15, top - Vec3::Y * drop - p.arm * 0.15, sag, 0.022 + hash(seed.0, seed.1, 30 + k as i32) * 0.03, black);
            }
        }
    }
}

/// The city kept for building tiles as the player moves (`stream`), and the tiles built so far.
#[derive(Resource)]
pub struct City {
    data: Data,
    materials: Materials,
    shown: HashMap<(Layer, (i32, i32)), Vec<Entity>>,
    job: Option<Job>,
    /// Scratch meshes, reused tile after tile.
    parts: Parts,
    /// The longest a frame has spent building tiles, for the log.
    slowest: Duration,
    far: Vec<Block>,
    /// Where the player was (x, z), and how far the near and mid layers reached, when every tile in reach was last built: up to there
    /// trees stand in place of their pictures (`textures::Plant`).
    whole: Vec4,
    /// Far blocks still to build.
    undone: Option<FarWork>,
    /// Since a respawn (`rush`), until every tile in reach is built: when it began.
    rushing: Option<Instant>,
}

/// A far block's small houses' boxes, hidden when it is far off (`SPARSE`).
struct Block {
    key: (i32, i32),
    small: Option<Entity>,
    sparse: bool,
}

/// A far block still to build: the indices of its houses, and of the roads that cross it.
struct Undone {
    key: (i32, i32),
    houses: Vec<u32>,
    roads: Vec<u32>,
}

/// The far blocks still to build, the nearest last. One at a time: all at once, with the copies they are uploaded
/// from, they were a third of the most memory the game ever held, and a tab never gives memory back.
struct FarWork {
    blocks: Vec<Undone>,
    /// Every road, sampled `FAR_STEP` apart.
    lines: Vec<Road>,
    big: Builder,
    small: Builder,
    road: Builder,
    /// Trees to the horizon.
    leaves: Builder,
    wooded: bool,
}

impl FarWork {
    fn next(&mut self, commands: &mut Commands, meshes: &mut Assets<Mesh>, m: &Materials, data: &Data) -> Option<Block> {
        let Data { ground, houses, .. } = data;
        let block = self.blocks.pop()?;
        let mut box_up = |b: &mut Builder| b.spawn_once(commands, meshes, &m.far);
        // The big houses a quarter at a time, so that those out of view are not drawn.
        let quarter = |ring: &[Vec2]| tiles::key(ring[0].to_array(), BLOCK / 2.0);
        for (x, z) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            for &i in &block.houses {
                let (ring, height) = &houses[i as usize];
                if quarter(ring) == (block.key.0 * 2 + x, block.key.1 * 2 + z) {
                    let outline = flat(ring);
                    far_box(if shape::area(&outline).abs() >= SMALL { &mut self.big } else { &mut self.small }, ground, i as i32, &outline, *height);
                }
            }
            box_up(&mut self.big);
        }
        let small = box_up(&mut self.small);
        for &r in &block.roads {
            let line = &self.lines[r as usize];
            for run in tiles::runs(&line.flat, BLOCK, block.key) {
                road_strip(&mut self.road, ground, line, run, road_lift(line.kind) - 0.16, false);
            }
        }
        self.road.spawn_once(commands, meshes, &m.city);
        if self.wooded {
            data.far_trees(block.key, &mut self.leaves);
            self.leaves.spawn_once(commands, meshes, &m.leaves);
        }
        Some(Block { key: block.key, small, sparse: false })
    }
}

impl City {
    /// Drops the tiles left behind and builds the nearest missing ones until `deadline` (all of them without one).
    fn run(&mut self, commands: &mut Commands, meshes: &mut Assets<Mesh>, me: Vec2, altitude: f32, deadline: Option<Instant>) -> [usize; 3] {
        let City { data, materials, shown, job, parts, rushing, whole, .. } = self;
        let most = match deadline {
            None => usize::MAX,
            Some(_) if rushing.is_some() => RUSH_MESHES,
            Some(_) => 3, // while riding, a few meshes a frame, so uploading a whole tile doesn't stall one
        };
        let keep = |layer: Layer, key: (i32, i32)| tiles::distance(me.to_array(), key, layer.size()) < data.reach(layer, altitude) * SLACK;
        shown.retain(|&(layer, key), entities| {
            let kept = keep(layer, key);
            if !kept {
                for &e in entities.iter() {
                    commands.entity(e).despawn();
                }
            }
            kept
        });
        let mut tris = [0; 3];
        loop {
            if let Some(j) = job.take_if(|j| !keep(j.layer, j.key)) {
                for e in j.entities {
                    commands.entity(e).despawn();
                }
                parts.clear();
            }
            if job.is_none() {
                *job = data.next(shown, me, altitude);
            }
            let Some(j) = job.as_mut() else {
                let near = if crate::quality::now().level == crate::quality::Level::Low { 0.0 } else { data.reach(Layer::Near, altitude) };
                let now = me.extend(near).extend(data.reach(Layer::Mid, altitude));
                if whole.distance(now) > 2.0 {
                    *whole = now;
                }
                if let Some(t) = rushing.take() {
                    info!("city: {} tiles round the new spot, built in {:?}", shown.len(), t.elapsed());
                }
                break;
            };
            j.frames += 1;
            if !data.build(parts, j, deadline) {
                break; // out of time: carry on next frame
            }
            let all = parts.spawn(commands, meshes, materials, &mut j.entities, &mut tris, most);
            if !all {
                break;
            }
            if deadline.is_some() {
                debug!("city: {:?} tile {:?} built over {} frames, {:?}", j.layer, j.key, j.frames, j.started.elapsed());
            }
            shown.insert((j.layer, j.key), std::mem::take(&mut j.entities));
            *job = None;
            if deadline.is_some_and(|d| Instant::now() >= d) {
                break;
            }
        }
        tris
    }
}

impl City {
    /// A player just put down far away (`vehicles::respawn`): the tiles round them are built faster, over a few
    /// frames the page hides, rather than in one long one.
    pub fn rush(&mut self) {
        self.rushing = Some(Instant::now());
    }

    pub fn surfaces(&self) -> &Handle<textures::Facade> {
        &self.materials.city
    }

    pub fn leaves(&self) -> &Handle<textures::Leaves> {
        &self.materials.leaves
    }

    /// Hides the pictures of the trees that stand.
    fn tell(&self, plant: &mut textures::Plant) {
        let w = self.whole;
        plant.near = Vec4::new(w.x, w.y, w.z, NEAR);
        plant.far = Vec4::new(w.x, w.y, w.w, MID);
    }

    /// Whether tiles round a respawned player are still being built.
    pub fn rushing(&self) -> bool {
        self.rushing.is_some()
    }
}

/// Builds the tiles round the player as they move and drops those left behind, a few milliseconds a frame.
pub fn stream(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut leaves: ResMut<Assets<textures::Leaves>>, city: Option<ResMut<City>>, player: Res<crate::Player>, air: Res<crate::weather::Air>) {
    let Some(mut city) = city else { return };
    let me = Vec2::new(player.pos.x, player.pos.z);
    let altitude = player.pos.y - city.data.ground.height_at(me.x, me.y);
    let City { undone, far, data, materials, .. } = &mut *city;
    if let Some(work) = undone {
        match work.next(&mut commands, &mut meshes, materials, data) {
            Some(block) => far.push(block),
            None => *undone = None,
        }
    }
    for b in &mut city.far {
        let d = tiles::distance(me.to_array(), b.key, BLOCK).hypot(altitude);
        let sparse = if b.sparse { d > SPARSE - 100.0 } else { d > SPARSE + 100.0 };
        if sparse != b.sparse {
            b.sparse = sparse;
            if let Some(e) = b.small {
                commands.entity(e).insert(if sparse { Visibility::Hidden } else { Visibility::Inherited });
            }
        }
    }
    let start = Instant::now();
    let rushing = city.rushing();
    let before = city.whole;
    city.run(&mut commands, &mut meshes, me, altitude, Some(start + if rushing { RUSH } else { BUDGET }));
    // Leaves move with the wind at the player, 1 a light breeze; told in steps too small to see.
    let breeze = (air.gust.length() / 2.5).clamp(0.4, 4.0);
    let stale = leaves.get(&city.materials.leaves).is_some_and(|m| (m.extension.air.x - breeze).abs() > 0.15);
    if (stale || city.whole != before) && let Some(mut m) = leaves.get_mut(&city.materials.leaves) {
        city.tell(&mut m.extension);
        m.extension.air.x = breeze;
    }
    let spent = start.elapsed();
    if !rushing && spent > city.slowest + Duration::from_millis(1) && spent > BUDGET * 2 {
        info!("city: a frame spent {spent:?} building tiles");
        city.slowest = spent;
    }
}

/// Builds the city around `around`: the far blocks of the whole city, the tiles in reach, the lake and the
/// ground, and keeps what later tiles are built from as the `City` resource.
#[allow(clippy::too_many_arguments)]
pub fn spawn(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, leaves: &mut Assets<textures::Leaves>, facades: &mut Assets<textures::Facade>, far_walls: &mut Assets<textures::FarWalls>, grounds: &mut Assets<textures::Ground>, peaks: &mut Assets<textures::Peaks>, images: &mut Assets<Image>, ground: &mut Heightfield, scene: Scene, around: Vec2, airports: &[f32]) -> Streets {
    let start = Instant::now();
    let mut streets = Streets::default();
    let k = scene.detail.clamp(0.1, 1.0);
    let soft = k < 1.0;
    let atlas = SIGN_ATLAS.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let painted = atlas.is_some();

    // Phewa: the largest water outline, at the level of the flat lake bed the elevation data shows.
    let lake_ring = records(&scene.water, 0).into_iter().map(|(_, r)| r).max_by(|a, b| shape::area(&flat(a)).abs().total_cmp(&shape::area(&flat(b)).abs()));
    let lake_ring = lake_ring.map(|r| flat(&r)).unwrap_or_default();
    let mut lake_mesh = Builder::default();
    let level = (lake_ring.len() >= 3).then(|| lake(&mut lake_mesh, ground, &lake_ring));
    // Its banks stand clear of the water, for what drives on them too.
    if let Some(level) = level {
        ground.raise_bank(&lake_ring, level + 0.35);
    }
    let ground = &*ground;

    let lines = records(&scene.roads, 1);
    let roads: Vec<Road> = lines.iter().map(|(head, line)| Road::new(head[0], line, 6.0)).collect();
    let mut lanes: Grid<Lane> = Grid::new(25.0);
    for (r, road) in roads.iter().enumerate() {
        for w in road.pts.windows(2) {
            lanes.insert(w[0].min(w[1]) - Vec2::splat(8.0), w[0].max(w[1]) + Vec2::splat(8.0), (w[0], w[1], road.width / 2.0, r));
        }
    }
    streets.roads = lines.iter().map(|(head, line)| (head[0] as u8, line.clone())).collect();

    // Every house, and the far block it is in, to build one at a time (`FarWork`).
    let mut houses = Vec::new();
    let (mut mid, mut near) = (HashMap::<(i32, i32), Vec<u32>>::new(), HashMap::<(i32, i32), Vec<u32>>::new());
    let mut indoors = Grid::new(25.0);
    let mut blocks: HashMap<(i32, i32), (Vec<u32>, Vec<u32>)> = HashMap::new(); // houses, roads
    let landmark = Box::new(crate::landmarks::covers());
    // The ghats where boats are hired stay open: no house within 40 m of a stand, where boats.rs builds the booth
    // and moors its rows along the shore.
    let stands: Vec<Vec2> = crate::boats::stands().into_iter().chain(crate::paraglide::clearings()).map(Vec2::from).collect();
    let ghat = |ring: &[Vec2]| stands.iter().any(|s| ring.iter().any(|p| p.distance_squared(*s) < 1600.0));
    for (head, mut ring) in records(&scene.buildings, 1) {
        // A landmark's own outline is mapped as a house too, its corners just on the edge: its middle tells.
        let middle = ring.iter().sum::<Vec2>() / ring.len().max(1) as f32;
        if ring.len() < 3 || (soft && ring[0].distance(around) > SOFT_CITY) || landmark(ring[0]) || landmark(middle) || ghat(&ring) {
            continue;
        }
        let outline = flat(&ring);
        if shape::area(&outline) < 0.0 {
            ring.reverse(); // counter-clockwise in (x, z): outward is to the right of each edge
        }
        let i = houses.len() as u32;
        blocks.entry(tiles::key(ring[0].to_array(), BLOCK)).or_default().0.push(i);
        mid.entry(tiles::key(ring[0].to_array(), MID)).or_default().push(i);
        near.entry(tiles::key(ring[0].to_array(), NEAR)).or_default().push(i);
        let (lo, hi) = ring.iter().fold((Vec2::MAX, Vec2::MIN), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
        indoors.insert(lo - Vec2::splat(4.2), hi + Vec2::splat(4.2), i);
        streets.houses.push((ring.clone(), head[0]));
        houses.push((ring, head[0]));
    }
    // Every road as a plain strip in its far blocks, sampled sparsely and lying just under the near roads.
    let far_lines: Vec<Road> = lines.iter().map(|(head, line)| Road::new(head[0], line, FAR_STEP)).collect();
    for (r, road) in far_lines.iter().enumerate() {
        let (lo, hi) = (tiles::key(road.lo.to_array(), BLOCK), tiles::key(road.hi.to_array(), BLOCK));
        for key in (lo.0..=hi.0).flat_map(|i| (lo.1..=hi.1).map(move |j| (i, j))) {
            if tiles::runs(&road.flat, BLOCK, key).next().is_some() {
                blocks.entry(key).or_default().1.push(r as u32);
            }
        }
    }

    let eye = Vec3::new(around.x, ground.height_at(around.x, around.y) + 2.0, around.y);
    let cover = scene.cover.as_ref().map(|c| Cover::new(c, Vec2::new(ground.size_x, ground.size_z)));
    world::spawn_terrain(commands, meshes, materials, grounds, images, ground, Vec3::ZERO, scene.cover, level.map(|l| (lake_ring.as_slice(), l)));
    let poles = poles(ground, &roads);
    let built = start.elapsed();

    let m = Materials { city: facades.add(textures::street(images, atlas)), leaves: leaves.add(textures::leaves(images)), far: far_walls.add(textures::far_walls(images)) };
    let water = materials.add(textures::water(images));
    let painted_in = start.elapsed() - built;

    // Trees grow on the hills too, where there are no houses.
    if !soft {
        for key in (0..=(ground.size_x / BLOCK) as i32).flat_map(|x| (0..=(ground.size_z / BLOCK) as i32).map(move |z| (x, z))) {
            blocks.entry(key).or_default();
        }
    }
    // The blocks near the start now, the rest over the next frames (`stream`), nearest first.
    let count = blocks.len();
    let mut blocks: Vec<_> = blocks.into_iter().map(|(key, (houses, roads))| Undone { key, houses, roads }).collect();
    blocks.sort_by(|a, b| tiles::distance(around.to_array(), b.key, BLOCK).total_cmp(&tiles::distance(around.to_array(), a.key, BLOCK)));
    let mut undone = FarWork { blocks, lines: far_lines, big: Builder::default(), small: Builder::default(), road: Builder::default(), leaves: Builder::default(), wooded: !soft };
    if let Some(mut mesh) = lake_mesh.into_mesh() {
        // Tangents for the ripple map: u runs east, v south.
        let n = mesh.count_vertices();
        mesh.insert_attribute(Mesh::ATTRIBUTE_TANGENT, vec![[1.0f32, 0.0, 0.0, -1.0]; n]);
        commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(water), Terrain, NotShadowCaster));
    }

    if let Some((sky_grid, corner)) = scene.skyline {
        // Under the city's sharper ground, which covers it near the player; on its own beyond.
        const DROP: f32 = 30.0;
        let look = peaks.add(textures::peaks(images, corner, Vec2::new(sky_grid.size_x, sky_grid.size_z)));
        world::spawn_range(commands, meshes, look, &sky_grid, Vec3::new(corner.x, -DROP, corner.y), Vec2::new(ground.size_x, ground.size_z));
        // Light and reflections with the real skyline round the start in them.
        let hills = sky::Horizon::trace(&sky_grid, corner, DROP, ground, eye, houses.iter().map(|h: &(Vec<Vec2>, f32)| h.0[0]));
        commands.insert_resource(sky::Bake::new(hills, !soft));
    } else {
        commands.insert_resource(sky::Bake::default());
    }
    streets.lake = lake_ring.iter().map(|p| Vec2::from(*p)).collect();
    streets.level = level.unwrap_or(0.0);
    crate::landmarks::place(commands, ground, level, &mut streets);
    if lake_ring.len() >= 3 {
        streets.houses.extend(crate::boats::stands().iter().map(|&s| (crate::ghat::Ghat::new(s, &lake_ring).hut(), 2.6)));
    }
    let airfields = records(airports, 5).into_iter().map(|(_, ring)| ring).collect();
    let (lake_lo, lake_hi) = streets.lake.iter().fold((Vec2::MAX, Vec2::MIN), |(lo, hi), &p| (lo.min(p), hi.max(p)));
    let data = Data { ground: ground.clone(), level, lake_lo, lake_hi, floor: level.unwrap_or_else(|| ground.range().0), cover, stands, airfields, landmark, houses, mid, near, indoors, roads, lanes, poles, lake: lake_ring, painted, reach: (MID_REACH * k.sqrt(), NEAR_REACH * k) };
    commands.insert_resource(crate::weather::Level(if soft { 0 } else { crate::quality::now().level as u8 }));
    if !soft {
        crate::weather::light_streets(images, ground, data.glow());
    }
    commands.insert_resource(crate::weather::Lamps(data.poles.iter().filter_map(Pole::lamp).collect()));
    let mut far = Vec::with_capacity(count);
    while undone.blocks.last().is_some_and(|b| tiles::distance(around.to_array(), b.key, BLOCK) < FAR_FIRST) {
        far.extend(undone.next(commands, meshes, &m, &data));
    }
    info!("city: {} houses in {count} far blocks, {} of them up at once", data.houses.len(), far.len());
    let mut city = City { data, materials: m, shown: HashMap::new(), job: None, parts: Parts::default(), slowest: Duration::ZERO, far, undone: Some(undone), whole: Vec4::MIN, rushing: None };
    let before = start.elapsed();
    let tris = city.run(commands, meshes, around, 0.0, None);
    let tris = tris.map(|t| t / 1000);
    info!("city: built in {built:?}, textures {painted_in:?}, {} tiles round the start in {:?}, all {:?}; k triangles {tris:?} (standing, on the ground, leaves)", city.shown.len(), start.elapsed() - before, start.elapsed());
    if let Some(mut m) = leaves.get_mut(&city.materials.leaves) {
        city.tell(&mut m.extension);
    }
    commands.insert_resource(city);
    streets
}

/// A paint as it shows from afar: sun-bleached and dusty.
fn faded((r, g, b): (f32, f32, f32)) -> (f32, f32, f32) {
    let grey = 0.3 * r + 0.55 * g + 0.15 * b;
    let to = |c: f32, dust: f32| (c * 0.55 + grey * dust * 0.45) * 0.84;
    (to(r, 1.0), to(g, 1.0), to(b, 0.97))
}

/// A house far off as a box just inside its outline and under its roof, so the house hides it wherever both are
/// drawn: painted like the house, with repeating windows, and its flat concrete roof.
fn far_box(b: &mut Builder, ground: &Heightfield, i: i32, ring: &[P], height: f32) {
    let ys = ring.iter().map(|p| ground.height_at(p[0], p[1]));
    let (lo, hi) = ys.fold((f32::MAX, f32::MIN), |(lo, hi), y| (lo.min(y), hi.max(y)));
    let (base, top) = (lo - 0.4, hi + height.max(3.0) - 0.15);
    let lower = if hash(i, 2, 1) < 0.8 { SHOP_STOREY } else { 3.0 };
    let floors = ((height.max(3.0) + 0.12 - lower) / (2.8 + hash(i, 15, 1) * 0.4)).round().max(0.0) + 1.0;
    let style = pick(&STYLES, hash(i, 13, 1));
    let paint = if style == Wall::Brick { (0.62, 0.45, 0.36) } else { faded(pick(&PAINT, hash(i, 0, 1))) };
    let shade = 0.82 + hash(i, 1, 1) * 0.18;
    let tint = |ao: f32| lin(paint.0 * shade * ao, paint.1 * shade * ao, paint.2 * shade * ao);
    let colours = (tint(0.55), tint(1.0));
    let inner = tiles::inset(ring, 0.25);
    for e in 0..inner.len() {
        let (a, c) = (Vec2::from(inner[e]), Vec2::from(inner[(e + 1) % inner.len()]));
        let len = a.distance(c);
        if len < 0.2 {
            continue;
        }
        let along = Vec3::new(c.x - a.x, 0.0, c.y - a.y) / len;
        let out = Vec3::new(along.z, 0.0, -along.x);
        let bays = (len / BAY).round().max(1.0);
        let room = (hash(i, e as i32, 92) * 512.0).floor(); // its own windows lit at night
        b.wall(Vec3::new(a.x, 0.0, a.y), along, len, (base, top), out, (room, room + bays), (0.0, floors), colours);
    }
    // The same roof as close up, faded with its walls.
    let colour = if floors <= 2.0 && ring.len() == 4 && hash(i, 18, 1) < 0.35 {
        let (r, g, b) = faded(pick(&TIN, hash(i, 20, 1)));
        lin(r, g, b)
    } else {
        concrete(i)
    };
    let first = b.pos.len() as u32;
    for p in &inner {
        b.vert(Vec3::new(p[0], top, p[1]), Vec3::Y, Vec2::from(textures::FAR_ROOF_UV), colour);
    }
    for t in shape::triangulate(&inner) {
        b.tri(first + t[0] as u32, first + t[1] as u32, first + t[2] as u32);
    }
}

fn concrete(i: i32) -> [f32; 4] {
    let grey = 0.34 + hash(i, 3, 1) * 0.34;
    lin(grey, grey, grey * 0.98)
}

fn road_width(kind: f32) -> f32 {
    saptara_sim::traffic::half_width(kind as u8) * 2.0
}

fn distance_to_segment(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

/// `line` with extra points so no step is longer than `step` metres.
fn resample(line: &[Vec2], step: f32) -> Vec<Vec2> {
    let mut pts = vec![line[0]];
    for w in line.windows(2) {
        let n = (w[0].distance(w[1]) / step).ceil().max(1.0) as usize;
        pts.extend((1..=n).map(|k| w[0].lerp(w[1], k as f32 / n as f32)));
    }
    pts
}

/// The unit vector to the left of `pts` at point `k`.
fn left(pts: &[Vec2], k: usize) -> Vec2 {
    let dir = (pts[(k + 1).min(pts.len() - 1)] - pts[k.saturating_sub(1)]).normalize_or_zero();
    Vec2::new(-dir.y, dir.x)
}

/// What a house needs to know about where it stands.
struct Site<'a> {
    /// The page painted the shop signs (otherwise the boards are plain colour).
    painted: bool,
    /// Whether `p` is on or beside a road.
    street: &'a dyn Fn(Vec2) -> bool,
    /// Whether a bike may stand at `p`.
    free: &'a dyn Fn(Vec2) -> bool,
    /// What a parked bike stands on at `p`: the ground, or a footpath.
    surface: &'a dyn Fn(Vec2) -> f32,
}

/// Facade styles, weighted as Pokhara's houses are.
const STYLES: [Wall; 8] = [Wall::Framed, Wall::Framed, Wall::Sliding, Wall::Sliding, Wall::Sliding, Wall::Grilled, Wall::Grilled, Wall::Brick];

/// One house from its outline (counter-clockwise) and height: a taller shop storey with signboards where a wall
/// faces a street, upper floors in one of the facade styles (hotels get glass doors and balconies), a flat roof
/// with its parapet or a tin roof (its `shell`, for mid tiles), or else the clutter that makes it Nepali up close
/// (for near tiles): sunshades, balconies, painted bands, signs, roof tanks, rebar and the motorbikes outside.
#[allow(clippy::too_many_arguments)]
fn house(parts: &mut Parts, ground: &Heightfield, i: i32, ring: &[Vec2], height: f32, site: &Site, shell: bool) {
    let extras = !shell;
    let (lo, hi) = ring.iter().map(|p| ground.height_at(p.x, p.y)).fold((f32::MAX, f32::MIN), |(lo, hi), y| (lo.min(y), hi.max(y)));
    // Start the shop at street level. Put a plinth under the downhill side
    // instead of burying the door or adding storeys to absorb the slope.
    let base = hi - 0.12;
    let top = hi + height.max(3.0);
    let shopfront = hash(i, 2, 1) < 0.8;
    let lower = if shopfront { SHOP_STOREY } else { 3.0 };
    let upper = 2.8 + hash(i, 15, 1) * 0.4;
    let uppers = ((top - base - lower) / upper).round().max(0.0) as usize;
    let floors = uppers + 1;
    let fit = (top - base) / (lower + uppers as f32 * upper); // stretch the storeys to the real height
    let floor_y = |f: usize| if f == 0 { base } else { base + (lower + (f - 1) as f32 * upper) * fit };
    let style = pick(&STYLES, hash(i, 13, 1));
    let hotel = floors >= 3 && hash(i, 14, 1) < 0.4;
    let paint = if style == Wall::Brick { (0.95, 0.93, 0.9) } else { pick(&PAINT, hash(i, 0, 1)) };
    let shade = 0.82 + hash(i, 1, 1) * 0.18;
    let tint = |ao: f32| lin(paint.0 * shade * ao, paint.1 * shade * ao, paint.2 * shade * ao);
    let trim = (extras && hash(i, 16, 1) < 0.5).then(|| pick(&TRIM, hash(i, 17, 1))).map(|t| lin(t.0, t.1, t.2));
    let unfinished = hash(i, 5, 1) < 0.25; // rebar left for the next floor, and no parapet yet
    let sunshades = extras && hash(i, 6, 1) < 0.75;
    let tin = floors <= 2 && ring.len() == 4 && hash(i, 18, 1) < 0.35;
    let edge_len = |e: usize| ring[e].distance(ring[(e + 1) % ring.len()]);
    let longest = (0..ring.len()).max_by(|&a, &b| edge_len(a).total_cmp(&edge_len(b))).unwrap_or(0);
    let balcony_edge = (extras && floors >= 3 && !hotel && hash(i, 7, 1) < 0.45).then_some(longest);
    let veranda = extras && !hotel && !tin && hash(i, 26, 1) < 0.6;
    let metal = lin(0.13, 0.13, 0.14);
    let plaster = |c: [f32; 4]| on(c, look::skin(Skin::Plaster));

    for e in 0..ring.len() {
        let (a, b) = (ring[e], ring[(e + 1) % ring.len()]);
        let d = b - a;
        let len = d.length();
        if len < 0.2 {
            continue;
        }
        let along = Vec3::new(d.x, 0.0, d.y) / len;
        let out = Vec3::new(d.y, 0.0, -d.x) / len;
        let out2 = Vec2::new(out.x, out.z);
        let bays = (len / BAY).round().max(1.0);
        let bay = len / bays;
        let at = |s: f32, y: f32| Vec3::new(a.x, y, a.y) + along * s;
        if shell {
            parts.plain.wall(at(0.0, 0.0), along, len, (lo - 0.6, base), out, (0.0, 0.0), (0.0, 0.0), (on(lin(0.19, 0.18, 0.17), look::skin(Skin::Concrete)), on(lin(0.49, 0.47, 0.44), look::skin(Skin::Concrete))));
        }
        let fronts = len >= 2.0 && (site.street)((a + b) / 2.0 + out2 * 4.0);
        if shell && fronts {
            forecourt(&mut parts.paving, ground, i, a, d / len, out2, len);
        }
        let wall = if hotel && fronts {
            Wall::Hotel
        } else if !fronts && hash(i, e as i32, 19) < 0.35 {
            Wall::Blank
        } else {
            style
        };
        // Side walls often stay unpainted: bare render, or brick between the columns. The finish (0 painted, 8
        // render, 16 brick) and the wall's age (0 to 7) go to street.wesl in the bays' number, with 24 more on the
        // ground floor, which has a painted foot, and 48 more away from the street.
        let finish = if fronts || style == Wall::Brick { 0 } else { [0, 0, 0, 8, 8, 16][(hash(i, e as i32, 93) * 6.0) as usize % 6] };
        let age = (hash(i, 23, 1) * if hotel { 5.0 } else { 8.0 }) as i32;
        let coat = |ao: f32| if finish > 0 { lin(0.95 * shade * ao, 0.93 * shade * ao, 0.9 * shade * ao) } else { tint(ao) };
        for f in 0..floors {
            let (y0, y1) = (floor_y(f), floor_y(f + 1));
            // Contact shadow: dark at the foot of the wall, gone by the first floor.
            let (ao0, ao1) = if f == 0 { (0.45, 0.95) } else { (1.0, 1.0) };
            if f == 0 && shopfront && fronts {
                shop_row(parts, i, e as i32, at(0.0, 0.0), along, out, bays as usize, bay, (y0, y1), (tint(ao0), tint(ao1)), site, shell);
                continue;
            }
            let w = if f == 0 && wall == Wall::Hotel { style } else { wall };
            if shell {
                // Whole bays added to u keep the wrapped atlas in place and give the shader a stable room number on
                // each floor and side.
                let room = ((finish + age + if f == 0 { 24 } else { 0 } + if fronts { 0 } else { 48 }) * 64) as f32 + (hash(i, e as i32, 92 + f as i32) * 32.0).floor();
                parts.walls.wall(at(0.0, 0.0), along, len, (y0, y1), out, (room, room + bays), w.strip(), (coat(ao0), coat(ao1)));
            }
            let storey = y1 - y0;
            // Concrete sunshades over the windows, painted like the house.
            if let (true, Some((wx0, wy0, wx1, _)), false) = (sunshades && fronts && len >= 1.5, w.window(), w == Wall::Hotel) {
                let y = y1 - wy0 * storey + 0.04;
                for k in 0..bays as usize {
                    let (s0, s1) = ((k as f32 + wx0 - 0.04) * bay, (k as f32 + wx1 + 0.04) * bay);
                    let c = at((s0 + s1) / 2.0, y) + out * 0.24;
                    parts.plain.cuboid(c, along * (s1 - s0) / 2.0, Vec3::Y * 0.045, out * 0.24, plaster(tint(0.95)), plaster(tint(1.05)), plaster(tint(0.55)));
                }
            }
            // A hotel's balcony runs the length of each upper floor: a slab and a steel railing.
            if w == Wall::Hotel && extras && f >= 1 && len >= 3.0 {
                let (s0, s1) = (0.25, len - 0.25);
                let mid = at(len / 2.0, y0);
                parts.plain.cuboid(mid + out * 0.55 + Vec3::Y * 0.07, along * (s1 - s0) / 2.0, Vec3::Y * 0.07, out * 0.55, plaster(tint(0.95)), on(lin(0.6, 0.58, 0.55), look::skin(Skin::Concrete)), plaster(tint(0.5)));
                for h in [0.5, 1.0] {
                    parts.gloss.cuboid(mid + out * 1.05 + Vec3::Y * (0.14 + h), along * (s1 - s0) / 2.0, Vec3::Y * 0.025, out * 0.025, metal, metal, metal);
                }
                let posts = ((s1 - s0) / 1.2).ceil() as usize;
                for p in 0..=posts {
                    let s = s0 + (s1 - s0) * p as f32 / posts as f32;
                    parts.gloss.cuboid(at(s, y0 + 0.66) + out * 1.05, along * 0.02, Vec3::Y * 0.52, out * 0.02, metal, metal, metal);
                }
            }
            // Lakeside's balcony: the whole front on each upper floor, a broad slab in the house's second colour and a
            // row of white cast balusters.
            if veranda && fronts && f >= 1 && len >= 4.0 && (site.free)(((a + b) / 2.0) + out2 * 1.4) {
                let mid = at(len / 2.0, y0);
                let half = along * (len / 2.0 - 0.02);
                let (band, white) = (trim.unwrap_or(lin(0.22, 0.39, 0.29)), lin(0.95, 0.93, 0.87));
                parts.plain.cuboid(mid + out * 0.6 + Vec3::Y * 0.04, half, Vec3::Y * 0.17, out * 0.6, plaster(band), on(lin(0.6, 0.58, 0.55), look::skin(Skin::Concrete)), plaster(scale(band, 0.6)));
                parts.plain.cuboid(mid + out * 1.13 + Vec3::Y * 0.96, half, Vec3::Y * 0.05, out * 0.08, plaster(white), plaster(white), plaster(scale(white, 0.6)));
                let mut row = |c: Vec3, x: Vec3, n: Vec3| {
                    let (y, w) = (Vec3::Y * 0.35, x.length() * 2.0);
                    let uv = [Vec2::ZERO, Vec2::new(w, 0.0), Vec2::new(w, 1.0), Vec2::Y];
                    parts.plain.face_uv([c - x - y, c + x - y, c + x + y, c - x + y], n, uv, on(white, look::BALUSTERS));
                };
                let c = mid + Vec3::Y * 0.56;
                row(c + out * 1.17, half, out);
                row(c + out * 1.09, half, -out);
                for s in [-1.0, 1.0] {
                    row(c + out * 0.6 + half * s, out * 0.57, along * s);
                }
                // Somebody waters their plants up here.
                for k in 0..(len / 0.9) as i32 {
                    let seed = e as i32 * 512 + f as i32 * 64 + k;
                    if hash(i, seed, 151) < 0.38 {
                        let s = 0.4 + (k as f32 + hash(i, seed, 152) * 0.6) * 0.9;
                        if s < len - 0.3 {
                            potted(parts, at(s, y0 + 1.01) + out * 1.13, 0.8 + hash(i, seed, 153) * 0.35, i, seed);
                        }
                    }
                }
            }
            // A balcony on each upper floor of the longest wall: slab and a solid painted railing.
            if balcony_edge == Some(e) && !(veranda && fronts) && f >= 1 && len >= 4.0 {
                let w = (len * 0.6).min(7.0) / 2.0;
                let mid = at(len / 2.0, y0);
                let depth = 1.1;
                parts.plain.cuboid(mid + out * depth / 2.0 + Vec3::Y * 0.08, along * w, Vec3::Y * 0.08, out * depth / 2.0, plaster(tint(0.9)), plaster(tint(0.95)), plaster(tint(0.5)));
                let rail = mid + Vec3::Y * 0.66;
                parts.plain.cuboid(rail + out * (depth - 0.05), along * w, Vec3::Y * 0.5, out * 0.05, plaster(tint(1.0)), plaster(tint(1.05)), plaster(tint(0.7)));
                for s in [-1.0, 1.0] {
                    parts.plain.cuboid(rail + out * depth / 2.0 + along * (w - 0.05) * s, along * 0.05, Vec3::Y * 0.5, out * (depth / 2.0 - 0.05), plaster(tint(1.0)), plaster(tint(1.05)), plaster(tint(0.7)));
                }
            }
        }
        // A big side wall earns its owner something: a painted board, high up where the street sees it.
        if extras && !fronts && site.painted && floors >= 2 && len >= 6.0 && hash(i, e as i32, 101) < 0.45 {
            let (w, cell) = ((len * 0.3).min(2.6), (hash(i, e as i32, 102) * SOLD.len() as f32) as u32 % SOLD.len() as u32);
            let mid = at(len * (0.35 + 0.3 * hash(i, e as i32, 103)), floor_y(1) + 1.5) + out * 0.06;
            let steel = lin(0.4, 0.4, 0.4);
            parts.gloss.cuboid(mid, along * (w + 0.04), Vec3::Y * (w / 4.0 + 0.04), out * 0.03, steel, steel, steel);
            sign(&mut parts.signs, mid + out * 0.035, along * w, Vec3::Y * w / 4.0, out, cell, [0.85, 0.85, 0.85, 1.0]);
        }
        // Weeds and grass where the wall meets the ground, away from the shopfronts.
        if extras && !fronts && len >= 2.0 && hash(i, e as i32, 95) < 0.45 && crate::quality::now().level > crate::quality::Level::Low {
            for k in 0..1 + (hash(i, e as i32, 96) * 3.0) as i32 {
                let s = len * hash(i, e as i32 * 8 + k, 97);
                let p = at(s, 0.0) + out * 0.18;
                let leaf = pick(&[Leaf::Weeds, Leaf::Weeds, Leaf::Grass, Leaf::Fern], hash(i, e as i32 * 8 + k, 98));
                tuft(&mut parts.leaves, leaf, Vec3::new(p.x, ground.height_at(p.x, p.z), p.z), 0.6 + hash(i, e as i32 * 8 + k, 99) * 0.4, hash(i, k, 100) * 3.0, 2, lin(0.9, 0.9, 0.86));
            }
        }
        // Painted bands where the floor slabs meet the facade.
        if let Some(trim) = trim {
            for f in 1..floors {
                parts.plain.cuboid(at(len / 2.0, floor_y(f) + 0.12), along * (len / 2.0 + 0.04), Vec3::Y * 0.12, out * 0.05, plaster(trim), plaster(scale(trim, 1.05)), plaster(scale(trim, 0.6)));
            }
        }
        if tin {
            continue;
        }
        // A low parapet round the roof, inside and out, in the facade's slab band; a painted coping on top.
        if !unfinished {
            let (s0, s1) = wall.strip();
            let band = (s0 + textures::SLAB_BAND.0 * (s1 - s0), s0 + textures::SLAB_BAND.1 * (s1 - s0));
            for side in [out, -out].into_iter().filter(|_| shell) {
                let room = ((finish + age) * 64) as f32;
                parts.walls.wall(at(0.0, 0.0), along, len, (top, top + 0.9), side, (room, room + bays), band, (coat(0.8), coat(1.0)));
            }
            if let Some(trim) = trim {
                parts.plain.cuboid(at(len / 2.0, top + 0.93), along * (len / 2.0 + 0.04), Vec3::Y * 0.03, out * 0.12, trim, scale(trim, 1.05), scale(trim, 0.6));
            }
        }
    }

    if tin {
        if shell {
            tin_roof(&mut parts.plain, ring, top, pick(&TIN, hash(i, 20, 1)), tint(0.9)); // dull with age, and one draw fewer a tile
        }
        return;
    }
    let outline = flat(ring);
    if shell {
        // Flat concrete roof.
        let colour = on(concrete(i), look::skin(Skin::Concrete));
        let first = parts.plain.pos.len() as u32;
        for p in ring {
            parts.plain.vert(Vec3::new(p.x, top, p.y), Vec3::Y, Vec2::ZERO, colour);
        }
        for t in shape::triangulate(&outline) {
            parts.plain.tri(first + t[0] as u32, first + t[1] as u32, first + t[2] as u32);
        }
        return;
    }
    roof_clutter(parts, i, ring, &outline, top, longest, unfinished, hotel || (shopfront && hash(i, 21, 1) < 0.25), tint(1.0));
    // A hotel's name on a board along its parapet, toward the street.
    if hotel && site.painted {
        let e = (0..ring.len()).find(|&e| edge_len(e) >= 6.0 && (site.street)((ring[e] + ring[(e + 1) % ring.len()]) / 2.0 + {
            let d = ring[(e + 1) % ring.len()] - ring[e];
            Vec2::new(d.y, -d.x).normalize_or_zero() * 4.0
        }));
        if let Some(e) = e {
            let (a, b) = (ring[e], ring[(e + 1) % ring.len()]);
            let along = Vec3::new(b.x - a.x, 0.0, b.y - a.y).normalize();
            let out = Vec3::new(along.z, 0.0, -along.x);
            let w = (edge_len(e) * 0.7).min(9.0) / 2.0;
            let mid = Vec3::new((a.x + b.x) / 2.0, top + 1.6, (a.y + b.y) / 2.0) + out * 0.1;
            let cell = SIGN_COLS * SIGN_ROWS - HOTEL_SIGNS + (hash(i, 22, 1) * HOTEL_SIGNS as f32) as u32 % HOTEL_SIGNS;
            sign(&mut parts.signs, mid, along * w, Vec3::Y * (w / 4.0).min(1.1), out, cell, [1.0; 4]);
            parts.gloss.cuboid(mid - out * 0.06 - Vec3::Y * 0.4, along * w * 0.9, Vec3::Y * 0.02, out * 0.02, metal, metal, metal);
        }
    }
}

/// The paving a shop lays from its door toward the road, following the ground: each house its own blocks or
/// concrete, whose pattern street.wesl draws from the metres across (from 10 blocks, from 20 slabs) and along. Lower than any
/// road, shoulder or footpath, which cover it where they meet.
fn forecourt(b: &mut Builder, ground: &Heightfield, i: i32, a: Vec2, along: Vec2, out: Vec2, len: f32) {
    // Red or ochre blocks, or cast concrete, which most of Lakeside has.
    const FLOORS: [(f32, [f32; 3]); 4] = [(10.0, [0.36, 0.13, 0.075]), (10.0, [0.36, 0.24, 0.13]), (20.0, [0.27, 0.245, 0.2]), (20.0, [0.31, 0.27, 0.21])];
    let (from, c) = pick(&FLOORS, hash(i, 24, 1));
    let lift = 0.07 + hash(i, 25, 1) * 0.02; // neighbours' paving overlaps at corners
    let n = (len / 3.0).ceil() as usize;
    let mut prev: Option<[u32; 3]> = None;
    for k in 0..=n {
        let s = len * k as f32 / n as f32;
        let row = [0.0, 1.9, 3.8].map(|o| {
            let p = a + along * s + out * o;
            b.vert(Vec3::new(p.x, ground.height_at(p.x, p.y) + lift, p.y), Vec3::Y, Vec2::new(from + o, s), [c[0], c[1], c[2], 1.0])
        });
        if let Some(p) = prev {
            b.quad([p[0], p[1], row[1], row[0]]);
            b.quad([p[1], p[2], row[2], row[1]]);
        }
        prev = Some(row);
    }
}

/// One cell of the sign atlas on a board facing `out`, centred at `c` with half extents `x` (across) and `y`.
fn sign(b: &mut Builder, c: Vec3, x: Vec3, y: Vec3, out: Vec3, cell: u32, colour: [f32; 4]) {
    let (col, row) = (cell % SIGN_COLS, cell / SIGN_COLS);
    let (u0, u1) = (col as f32 / SIGN_COLS as f32, (col + 1) as f32 / SIGN_COLS as f32);
    let (v0, v1) = (row as f32 / SIGN_ROWS as f32, (row + 1) as f32 / SIGN_ROWS as f32);
    // Seen from outside, `x` (along the outline) runs to the viewer's left: the text runs against it.
    let uv = [Vec2::new(u1, v1), Vec2::new(u0, v1), Vec2::new(u0, v0), Vec2::new(u1, v0)];
    b.face_uv([c - x - y, c + x - y, c + x + y, c - x + y], out, uv, colour);
}

/// A street-facing ground floor as a row of one-bay shops: open and lit or shuttered, each with its signboard
/// (the `shell`: a plain board's face), or else the board in depth with its painted sign and the motorbikes
/// parked outside.
#[allow(clippy::too_many_arguments)]
fn shop_row(parts: &mut Parts, i: i32, e: i32, a: Vec3, along: Vec3, out: Vec3, bays: usize, bay: f32, y: (f32, f32), tint: ([f32; 4], [f32; 4]), site: &Site, shell: bool) {
    let at = |s: f32, h: f32| Vec3::new(a.x, h, a.z) + along * s;
    for k in 0..bays {
        let seed = e * 64 + k as i32;
        let s0 = k as f32 * bay;
        let lit = hash(i, seed, 11) < 0.7; // most shops are still open at dusk
        let cell = (hash(i, seed, 14) * SOLD.len() as f32) as usize % SOLD.len();
        if shell && lit {
            parts.open.wall(at(s0, 0.0), along, bay, y, out, (0.0, 1.0), SOLD[cell].strip(), tint);
        } else if shell {
            let room = (hash(i, seed, 12) * 64.0).floor();
            parts.walls.wall(at(s0, 0.0), along, bay, y, out, (room, room + 1.0), Wall::Shutter.strip(), tint);
        }
        // A flex signboard across the shop: painted with the page's names near the player, plain beyond. The near
        // board's box holds the far board's face, which it hides.
        let c = at(s0 + bay / 2.0, y.1 - 0.45) + out * 0.1;
        let half = (bay / 2.0 - 0.12, 0.34);
        let colour = pick(&SIGNS, hash(i, seed, 13));
        let board = lin(colour.0, colour.1, colour.2);
        if shell {
            let (x, y) = (along * half.0, Vec3::Y * half.1);
            parts.plain.face([c - x - y, c + x - y, c + x + y, c - x + y], out, board);
        } else {
            parts.plain.cuboid(c, along * half.0, Vec3::Y * half.1, out * 0.05, board, board, scale(board, 0.5));
            sign(&mut parts.signs, c + out * 0.052, along * half.0, Vec3::Y * half.1, out, cell as u32, if site.painted { [1.0; 4] } else { board });
        }
        // A sheet of tin on two poles against sun and rain, its paint faded.
        if !shell && lit && hash(i, seed, 27) < 0.4 {
            const SHEETS: [[f32; 3]; 5] = [[0.42, 0.075, 0.055], [0.05, 0.15, 0.36], [0.07, 0.22, 0.13], [0.36, 0.2, 0.16], [0.3, 0.3, 0.29]];
            let s = pick(&SHEETS, hash(i, seed, 28));
            let sheet = [s[0], s[1], s[2], look::skin(Skin::Tin)];
            let (x, reach) = (along * (bay / 2.0 - 0.06), out * 1.55);
            let (top, low) = (at(s0 + bay / 2.0, y.1 - 0.84) + out * 0.04, at(s0 + bay / 2.0, y.1 - 1.24) + reach);
            let n = (Vec3::Y * 1.51 + out * 0.4).normalize();
            let corners = [top - x, top + x, low + x, low - x];
            let uv = [Vec2::new(0.01, 0.01), Vec2::new(bay, 0.01), Vec2::new(bay, 1.56), Vec2::new(0.01, 1.56)];
            parts.plain.face_uv(corners, n, uv, sheet);
            parts.plain.face_uv(corners, -n, uv, scale(sheet, 0.45));
            for side in [-0.96, 0.96] {
                let foot = low + x * side;
                parts.gloss.cuboid(Vec3::new(foot.x, (foot.y + y.0) / 2.0 - 0.1, foot.z), along * 0.018, Vec3::Y * ((foot.y - y.0) / 2.0 + 0.1), out * 0.018, lin(0.45, 0.45, 0.44), lin(0.45, 0.45, 0.44), lin(0.3, 0.3, 0.3));
            }
        }
        // Plants in clay pots at the pillar between two shops.
        if !shell && hash(i, seed, 154) < 0.4 {
            for m in 0..1 + (hash(i, seed, 155) * 2.0) as i32 {
                let p = at(s0 + 0.1 + m as f32 * 0.42, 0.0) + out * (0.34 + hash(i, seed * 4 + m, 156) * 0.12);
                potted(parts, Vec3::new(p.x, (site.surface)(p.xz()), p.z), 0.8 + hash(i, seed * 4 + m, 157) * 0.4, i, seed * 4 + m);
            }
        }
        // A motorbike nose-in to the shop, wherever it is off the road.
        if !shell {
            // One outside about every sixth shop: open pavement, and the fronts to be seen.
            let n = usize::from(hash(i, seed, 15) > 0.84);
            for m in 0..n {
                let s = s0 + bay * (0.2 + 0.6 * (m as f32 + 0.5) / n as f32);
                let p = at(s, 0.0) + out * (1.6 + hash(i, seed * 8 + m as i32, 16) * 0.5);
                let turn = (hash(i, seed * 8 + m as i32, 17) - 0.5) * 0.4;
                let dir = Quat::from_rotation_y(turn) * -out;
                // Both wheels on one level: farther out, if the footpath's edge would run under it.
                let level = |p: &Vec3| {
                    let [f, r] = [0.75, -0.75].map(|k| (site.surface)((*p + dir * k).xz()));
                    (site.free)(p.xz()) && (f - r).abs() < 0.12
                };
                if let Some(p) = [0.0, 0.6, 1.2].map(|k| p + out * k).into_iter().find(level) {
                    crate::rides::park(Vec3::new(p.x, (site.surface)(p.xz()), p.z), dir, hash(i, seed * 8 + m as i32, 18));
                }
            }
        }
    }
}

/// A gable roof of corrugated tin on a four-sided house, ridge along its longer sides, with painted gables, into `out`.
fn tin_roof(out: &mut Builder, ring: &[Vec2], top: f32, colour: (f32, f32, f32), wall: [f32; 4]) {
    let v = |p: Vec2| Vec3::new(p.x, top, p.y);
    let long = if ring[0].distance(ring[1]) >= ring[1].distance(ring[2]) { 0 } else { 1 };
    let (a, b, c, d) = (ring[long], ring[long + 1], ring[(long + 2) % 4], ring[(long + 3) % 4]);
    let rise = (a.distance(d) * 0.22).clamp(0.6, 1.6);
    let (m0, m1) = (v((a + d) / 2.0) + Vec3::Y * rise, v((b + c) / 2.0) + Vec3::Y * rise);
    let eave = 0.3;
    let tin = on(lin(colour.0, colour.1, colour.2), look::skin(Skin::Tin));
    let wall = on(wall, look::skin(Skin::Plaster));
    let centre = (a + b + c + d) / 4.0;
    for (p, q) in [(a, b), (c, d)] {
        let outward = (v((p + q) / 2.0) - v(centre)).normalize_or_zero();
        let (lo0, lo1) = (v(p) + outward * eave - Vec3::Y * 0.12, v(q) + outward * eave - Vec3::Y * 0.12);
        let (hi0, hi1) = if p == a { (m0, m1) } else { (m1, m0) };
        let n = (lo1 - lo0).cross(hi0 - lo0).normalize();
        let n = if n.y < 0.0 { -n } else { n };
        // Corrugations run down the slope: u along the eaves, v up to the ridge, in metres.
        let (run, rise) = (lo0.distance(lo1), lo0.distance(hi0));
        let uv = [Vec2::new(0.01, rise), Vec2::new(run, rise), Vec2::new(run, 0.0), Vec2::new(0.01, 0.0)];
        out.face_uv([lo0, lo1, hi1, hi0], n, uv, tin);
        out.face_uv([lo0, lo1, hi1, hi0], -n, uv, scale(tin, 0.5)); // the underside of the eaves
    }
    for (p, q, m) in [(d, a, m0), (b, c, m1)] {
        let n = (v(q) - v(p)).cross(m - v(p)).normalize();
        let k = out.pos.len() as u32;
        for x in [v(p), v(q), m] {
            out.vert(x, n, Vec2::ZERO, wall);
        }
        out.tri(k, k + 1, k + 2);
        let k = out.pos.len() as u32;
        for x in [v(p), v(q), m] {
            out.vert(x, -n, Vec2::ZERO, wall);
        }
        out.tri(k, k + 1, k + 2);
    }
}

/// What stands on a flat roof near the player: the stair room with its water tank, more tanks, a solar heater,
/// rebar on an unfinished floor, prayer flags, and on terraces umbrellas and potted plants.
#[allow(clippy::too_many_arguments)]
fn roof_clutter(parts: &mut Parts, i: i32, ring: &[Vec2], outline: &[P], top: f32, longest: usize, unfinished: bool, terrace: bool, wall: [f32; 4]) {
    let centre = ring.iter().copied().sum::<Vec2>() / ring.len() as f32;
    let area = shape::area(outline);
    let roomy = area > 30.0 && shape::contains(outline, centre.to_array());
    let roof = |p: Vec2| Vec3::new(p.x, top, p.y);
    let fits = |c: Vec2, x: Vec2, z: Vec2| [c + x + z, c + x - z, c - x + z, c - x - z].iter().all(|p| shape::contains(outline, p.to_array()));
    let a = ring[longest];
    let x = (ring[(longest + 1) % ring.len()] - a).normalize_or_zero();
    let z = Vec2::new(x.y, -x.x);
    let (x3, z3) = (Vec3::new(x.x, 0.0, x.y), Vec3::new(z.x, 0.0, z.y));
    let black = lin(0.05, 0.05, 0.05);
    let mut tank_at = roomy.then_some(roof(centre));
    // The stair room ("mumty"): a small box over the stairwell with a door onto the roof and a tank on top.
    if roomy && !unfinished && hash(i, 30, 1) < 0.6 {
        let c = centre - x * 1.5 - z * 0.8;
        if fits(c, x * 1.5, z * 1.3) {
            let base = roof(c) + Vec3::Y * 1.2;
            let plaster = |c: [f32; 4]| on(c, look::skin(Skin::Plaster));
            parts.plain.cuboid(base, x3 * 1.4, Vec3::Y * 1.2, z3 * 1.2, plaster(wall), plaster(wall), plaster(wall));
            parts.plain.cuboid(base + Vec3::Y * 1.27, x3 * 1.55, Vec3::Y * 0.07, z3 * 1.35, plaster(scale(wall, 0.9)), on(lin(0.55, 0.54, 0.52), look::skin(Skin::Concrete)), plaster(scale(wall, 0.5)));
            parts.plain.face(
                [base + x3 * 1.401 - z3 * 0.45 - Vec3::Y * 1.2, base + x3 * 1.401 + z3 * 0.45 - Vec3::Y * 1.2, base + x3 * 1.401 + z3 * 0.45 + Vec3::Y * 0.85, base + x3 * 1.401 - z3 * 0.45 + Vec3::Y * 0.85],
                x3,
                on(lin(0.42, 0.3, 0.2), look::skin(Skin::Wood)),
            );
            tank_at = Some(base + Vec3::Y * 1.34);
        }
    }
    // Black plastic water tank on most roofs.
    if let Some(t) = tank_at.filter(|_| hash(i, 4, 1) < 0.8) {
        parts.gloss.prism(t, t + Vec3::Y * 1.2, 0.6, 0.6, 10, black, true);
        if area > 120.0 && hash(i, 31, 1) < 0.5 {
            let t2 = t + x3 * 1.4;
            parts.gloss.prism(t2, t2 + Vec3::Y * 1.0, 0.5, 0.5, 10, lin(0.1, 0.22, 0.45), true);
        }
    }
    // A solar water heater on some: a dark panel tilted to the south and its white tank.
    if roomy && area > 60.0 && hash(i, 8, 1) < 0.35 {
        let c = roof(centre + Vec2::new(2.0, 1.5)) + Vec3::Y * 0.6;
        let tilt = Vec3::new(0.0, 0.57, -0.82); // the panel's up-slope direction, rising to the north
        let n = Vec3::X.cross(tilt).normalize();
        parts.gloss.cuboid(c, Vec3::X * 0.9, n * 0.03, tilt * 0.9, lin(0.06, 0.09, 0.16), lin(0.06, 0.09, 0.16), lin(0.3, 0.3, 0.3));
        parts.plain.cuboid(c + tilt * 1.0 + Vec3::Y * 0.2, Vec3::X * 0.95, Vec3::Y * 0.2, Vec3::Z * 0.2, lin(0.85, 0.85, 0.83), lin(0.9, 0.9, 0.88), lin(0.5, 0.5, 0.5));
    }
    // A roof terrace: umbrellas over tables, and plants in pots along the parapet.
    if terrace && roomy {
        for k in 0..2 + (hash(i, 32, 1) * 2.0) as i32 {
            let p = centre + x * (hash(i, k, 33) - 0.5) * 5.0 + z * (hash(i, k, 34) - 0.5) * 3.0;
            if !fits(p, x * 1.2, z * 1.2) {
                continue;
            }
            let colour = pick(&[(0.75, 0.12, 0.1), (0.1, 0.4, 0.25), (0.9, 0.88, 0.8), (0.12, 0.25, 0.55), (0.85, 0.6, 0.2)], hash(i, k, 35));
            let c = lin(colour.0, colour.1, colour.2);
            parts.plain.prism(roof(p), roof(p) + Vec3::Y * 2.3, 0.03, 0.03, 4, lin(0.3, 0.3, 0.3), false);
            parts.plain.prism(roof(p) + Vec3::Y * 2.0, roof(p) + Vec3::Y * 1.98, 1.3, 1.3, 8, scale(c, 0.6), true);
            parts.plain.prism(roof(p) + Vec3::Y * 2.0, roof(p) + Vec3::Y * 2.5, 1.3, 0.03, 8, c, false);
            parts.plain.cuboid(roof(p) + Vec3::Y * 0.72, x3 * 0.45, Vec3::Y * 0.03, z3 * 0.45, lin(0.4, 0.28, 0.18), lin(0.45, 0.32, 0.2), lin(0.2, 0.15, 0.1));
        }
    }
    if roomy && (terrace || hash(i, 36, 1) < 0.3) {
        for k in (0..ring.len().min(6)).step_by(2) {
            let p = ring[k] + (centre - ring[k]).normalize_or_zero() * 0.6;
            parts.plain.prism(roof(p), roof(p) + Vec3::Y * 0.4, 0.2, 0.25, 6, lin(0.55, 0.28, 0.16), true);
            let plant = if hash(i, k as i32, 37) < 0.7 { Leaf::Potted } else { Leaf::Flowers };
            tuft(&mut parts.leaves, plant, roof(p) + Vec3::Y * 0.36, 0.75, hash(i, k as i32, 38) * 3.0, 2, lin(0.95, 0.95, 0.95));
        }
    }
    // Prayer flags strung from a bamboo pole on the roof to a far corner.
    if roomy && hash(i, 38, 1) < 0.3 {
        let pole = roof(centre + z * 1.0);
        parts.plain.prism(pole, pole + Vec3::Y * 3.5, 0.04, 0.03, 4, lin(0.5, 0.42, 0.28), false);
        let far = ring[(longest + ring.len() / 2) % ring.len()];
        flags(&mut parts.plain, pole + Vec3::Y * 3.4, roof(far) + Vec3::Y * 0.9);
    }
    // Rebar sticking up from the corner columns of an unfinished top floor.
    if unfinished && ring.len() <= 10 {
        let rust = lin(0.36, 0.2, 0.12);
        for (k, p) in ring.iter().enumerate() {
            let inward = (centre - *p).normalize_or_zero() * 0.25;
            for (dx, dz) in [(-0.08, -0.08), (0.08, -0.08), (-0.08, 0.08), (0.08, 0.08)] {
                let foot = roof(*p + inward + Vec2::new(dx, dz));
                let lean = Vec3::new(hash(i, k as i32, 9) - 0.5, 0.0, hash(i, k as i32, 10) - 0.5) * 0.12;
                parts.plain.prism(foot, foot + Vec3::Y * 1.1 + lean, 0.012, 0.012, 3, rust, false);
            }
        }
    }
}

/// A string of prayer flags from `a` to `b`, blue, white, red, green and yellow in turn, seen from both sides.
fn flags(b: &mut Builder, a: Vec3, c: Vec3) {
    const COLOURS: [(f32, f32, f32); 5] = [(0.1, 0.3, 0.75), (0.92, 0.92, 0.9), (0.8, 0.12, 0.1), (0.1, 0.55, 0.25), (0.95, 0.8, 0.1)];
    let n = (a.distance(c) / 0.45) as usize;
    let along = (c - a).normalize_or_zero();
    let side = along.cross(Vec3::Y).normalize_or_zero();
    for k in 0..n {
        let t = (k as f32 + 0.25) / n as f32;
        let p = a.lerp(c, t) - Vec3::Y * 0.6 * 4.0 * t * (1.0 - t);
        let colour = COLOURS[k % 5];
        let col = lin(colour.0, colour.1, colour.2);
        let q = [p, p + along * 0.3, p + along * 0.3 - Vec3::Y * 0.32, p - Vec3::Y * 0.32];
        b.face(q, side, col);
        b.face(q, -side, col);
    }
    span(b, a, c, 0.6, 0.008, lin(0.6, 0.6, 0.55));
}

/// The stretch `run` of a road as an asphalt ribbon laid on the ground `lift` metres up, following its points so
/// it hugs the slope, with (if `shoulders`) shoulders of packed dust beside it. The asphalt's texture coordinates are
/// metres across from the centre line and along the road, for its markings and wear (street.wesl).
fn road_strip(b: &mut Builder, ground: &Heightfield, road: &Road, run: Range<usize>, lift: f32, shoulders: bool) {
    let pts = &road.pts;
    let half = road.width / 2.0;
    let dust = 0.12 + (4.0 - road.kind) * 0.02;
    let asphalt = [half / 10.0, if road.kind <= 1.0 { 1.0 } else { 0.0 }, 0.0, look::ROAD];
    // The same dust that lies on the asphalt's edge (street.wesl), so that no line shows between them.
    let shoulder = on([0.9, 0.87, 0.82, 1.0], look::skin(Skin::Dirt));
    // Strips from one offset to the left of the centre line to another, each with its lift and look. Bigger roads
    // draw over smaller ones at junctions, and every road over every shoulder; the shoulders only run beside the
    // asphalt, not under it, so its pixels are shaded once.
    let strips = [(half, -half, lift, asphalt), (half + 2.5, half - 0.3, dust, shoulder), (0.3 - half, -half - 2.5, dust, shoulder)];
    for (o0, o1, lift, colour) in strips.into_iter().take(if shoulders { 3 } else { 1 }) {
        let own = colour[3] == look::ROAD;
        let mut prev: Option<[u32; 2]> = None;
        for k in run.clone() {
            let side = left(pts, k);
            let at = |p: Vec2| Vec3::new(p.x, ground.height_at(p.x, p.y) + lift, p.y);
            let uv = |o: f32| if own { Vec2::new(o, road.along[k] + 0.01) } else { Vec2::ZERO };
            // The dust ends where it happens to, not along a ruler.
            let ragged = |o: f32| {
                let p = pts[k] + side * o;
                if o.abs() > half + 1.0 { pts[k] + side * (o - o.signum() * 1.3 * noise(p.x / 5.0, p.y / 5.0, 4096, 141)) } else { p }
            };
            let l = b.vert(at(ragged(o0)), Vec3::Y, uv(o0), colour);
            let r = b.vert(at(ragged(o1)), Vec3::Y, uv(o1), colour);
            if let Some([pl, pr]) = prev {
                b.quad([pl, pr, r, l]);
            }
            prev = Some([l, r]);
        }
    }
}

/// Whether `p` is down in the valley, where main roads have kerbs and footpaths (all of a city without a lake at
/// `level`, 0). Up the hills a road has only its stony verge.
pub(crate) fn town(ground: &Heightfield, level: f32, p: Vec2) -> bool {
    level == 0.0 || ground.height_at(p.x, p.y) < level + 250.0
}

fn road_lift(kind: f32) -> f32 {
    0.25 + (4.0 - kind) * 0.02
}

/// Raised footpaths of concrete slabs on both sides of the stretch `run` of a main road behind a kerb, painted
/// black and white on the biggest roads, broken wherever they would lie on another road (`crossing(p)`).
fn footpaths(b: &mut Builder, kerbs: &mut Builder, ground: &Heightfield, road: &Road, run: Range<usize>, crossing: &dyn Fn(Vec2) -> bool) {
    const KERB: f32 = 0.2;
    const PATH: f32 = 1.9;
    let slab = [0.3, 0.277, 0.235, 1.0];
    let (pts, kind) = (&road.pts, road.kind);
    let half = road.width / 2.0;
    let lift = road_lift(kind);
    let y = |p: Vec2| ground.height_at(p.x, p.y) + lift;
    for sgn in [1.0f32, -1.0] {
        let mut prev: Option<[u32; 4]> = None;
        for k in run.clone() {
            let side = left(pts, k);
            let side = side * sgn;
            if crossing(pts[k] + side * (half + KERB)) || crossing(pts[k] + side * (half + KERB + PATH)) {
                prev = None;
                continue;
            }
            let (pi, po) = (pts[k] + side * (half + KERB), pts[k] + side * (half + KERB + PATH));
            let (yi, yo) = (y(pi) + 0.13, y(po) + 0.13);
            let (vi, vo) = (Vec3::new(pi.x, yi, pi.y), Vec3::new(po.x, yo, po.y));
            let face = Vec3::new(side.x, 0.0, side.y);
            let low = Vec3::new(po.x, yo - 0.45, po.y);
            let edge = on([0.7, 0.7, 0.7, 1.0], look::skin(Skin::Concrete));
            let uv = |o: f32| Vec2::new(o, road.along[k] + 0.01);
            let q = [b.vert(vi, Vec3::Y, uv(0.01), slab), b.vert(vo, Vec3::Y, uv(PATH - 0.01), slab), b.vert(vo, face, Vec2::ZERO, edge), b.vert(low, face, Vec2::ZERO, edge)];
            if let Some(p) = prev {
                b.quad([p[0], p[1], q[1], q[0]]);
                b.quad([p[2], p[3], q[3], q[2]]);
            }
            prev = Some(q);
        }
        // The kerb: painted black and white on the biggest roads, grey on the rest (street.wesl). Long pieces, not a
        // stone each: far off, tiny triangles cost more than they show.
        let painted = if kind <= 1.0 { 1.0 } else { 0.0 };
        let mut prev: Option<[u32; 4]> = None;
        for k in run.clone() {
            let side = left(pts, k) * sgn;
            if crossing(pts[k] + side * (half + 0.1)) {
                prev = None;
                continue;
            }
            let a = pts[k] + side * half;
            let foot = Vec3::new(a.x, y(a), a.y);
            let (w, up, uv) = (Vec3::new(side.x, 0.0, side.y) * KERB, Vec3::Y * 0.15, Vec2::new(1.0, road.along[k]));
            let face = -w.normalize();
            let (top, front) = ([painted, 1.0, 0.0, 1.0], [painted, 0.85, 0.0, 1.0]);
            let q = [kerbs.vert(foot + up, Vec3::Y, uv, top), kerbs.vert(foot + up + w, Vec3::Y, uv, top), kerbs.vert(foot - Vec3::Y * 0.05, face, uv, front), kerbs.vert(foot + up, face, uv, front)];
            if let Some(p) = prev {
                kerbs.quad([p[0], p[1], q[1], q[0]]);
                kerbs.quad([p[2], p[3], q[3], q[2]]);
            }
            prev = Some(q);
        }
    }
}

/// Phewa's surface: one flat sheet at the lake's level, its texture coordinates in world metres for the ripples.
/// Returns the level.
fn lake(b: &mut Builder, ground: &Heightfield, ring: &[P]) -> f32 {
    let tris = shape::triangulate(ring);
    let mut beds: Vec<f32> = tris
        .iter()
        .map(|t| {
            let c = (Vec2::from(ring[t[0]]) + Vec2::from(ring[t[1]]) + Vec2::from(ring[t[2]])) / 3.0;
            ground.height_at(c.x, c.y)
        })
        .collect();
    beds.sort_by(f32::total_cmp);
    let level = beds.get(beds.len() / 5).copied().unwrap_or(742.0) + 0.6;
    for p in ring {
        b.vert(Vec3::new(p[0], level, p[1]), Vec3::Y, Vec2::new(p[0], p[1]) / 12.0, [1.0; 4]);
    }
    for t in tris {
        b.tri(t[0] as u32, t[1] as u32, t[2] as u32);
    }
    level
}

/// Concrete poles every 32 m along one side of each main road, each remembering the one before it for its wires.
fn poles(ground: &Heightfield, roads: &[Road]) -> Vec<Pole> {
    const SPACING: f32 = 32.0;
    let mut out = Vec::new();
    for road in roads.iter().filter(|r| r.kind <= 2.0) {
        let (mut walked, mut next) = (0.0, 0.0);
        let mut last: Option<(Vec3, Vec3)> = None; // pole top and its cross-arm direction
        for w in road.pts.windows(2) {
            let len = w[0].distance(w[1]);
            let dir = (w[1] - w[0]) / len.max(1e-6);
            let side = Vec2::new(dir.y, -dir.x);
            while next <= walked + len {
                let p = w[0] + dir * (next - walked) + side * (road.width / 2.0 + 1.6);
                next += SPACING;
                let foot = Vec3::new(p.x, ground.height_at(p.x, p.y) - 0.2, p.y);
                let arm = Vec3::new(side.x, 0.0, side.y);
                out.push(Pole { foot, arm, dir: Vec3::new(dir.x, 0.0, dir.y), seed: (p.x as i32, p.y as i32), prev: last });
                last = Some((foot + Vec3::Y * 8.2, arm));
            }
            walked += len;
        }
    }
    out
}

/// A pole with its cross-arm and, on most, a street light leaning out over the road with its LED head, already on
/// at dusk.
fn pole(parts: &mut Parts, p: &Pole) {
    let concrete = on(lin(0.56, 0.55, 0.52), look::skin(Skin::Concrete));
    let top = p.foot + Vec3::Y * 8.2;
    parts.plain.prism(p.foot, top, 0.13, 0.09, 4, concrete, true);
    parts.plain.cuboid(top - Vec3::Y * 0.5, p.arm * 0.85, Vec3::Y * 0.05, p.dir * 0.05, concrete, concrete, concrete);
    // The slack of the cables coiled up on it, and notices pasted round it, one over the other.
    let black = on(lin(0.035, 0.035, 0.04), look::MATTE);
    for k in 0..(hash(p.seed.0, p.seed.1, 161) * 3.6) as i32 {
        let c = p.foot + Vec3::Y * (5.75 + k as f32 * 0.26) + p.arm * (0.16 + 0.06 * k as f32);
        let r = 0.2 + hash(p.seed.0, p.seed.1, 162 + k) * 0.12;
        let at = |t: i32| c + (p.dir * (t as f32 * std::f32::consts::TAU / 9.0).cos() + Vec3::Y * (t as f32 * std::f32::consts::TAU / 9.0).sin()) * r;
        for t in 0..9 {
            parts.plain.prism(at(t), at(t + 1), 0.026, 0.026, 3, black, false);
        }
    }
    const PAPERS: [[f32; 3]; 5] = [[0.85, 0.83, 0.76], [0.8, 0.74, 0.3], [0.72, 0.8, 0.84], [0.8, 0.5, 0.42], [0.86, 0.84, 0.8]];
    for k in 0..(hash(p.seed.0, p.seed.1, 170) * 8.0) as i32 {
        let h = |salt: i32| hash(p.seed.0 * 16 + k, p.seed.1, salt);
        // The square pole's faces look along the map's diagonals (`prism`).
        let n = [Vec3::new(1.0, 0.0, 1.0), Vec3::new(-1.0, 0.0, 1.0), Vec3::new(-1.0, 0.0, -1.0), Vec3::new(1.0, 0.0, -1.0)][k as usize % 4].normalize();
        let side = n.cross(Vec3::Y);
        let c = p.foot + Vec3::Y * (1.15 + h(171) * 1.0) + n * (0.09 + k as f32 * 0.0015) + side * (h(172) - 0.5) * 0.03;
        let (x, y, paper) = (side * 0.075, Vec3::Y * (0.09 + h(173) * 0.06), pick(&PAPERS, h(174)));
        parts.plain.face([c - x - y, c + x - y, c + x + y, c - x + y], n, on(scale(lin(paper[0], paper[1], paper[2]), 0.8), look::MATTE));
    }
    if let Some(tip) = p.lamp() {
        let root = p.foot + Vec3::Y * 6.6;
        parts.plain.prism(root, tip, 0.035, 0.03, 4, lin(0.5, 0.5, 0.5), false);
        parts.glow.cuboid(tip - p.arm * 0.22 - Vec3::Y * 0.04, p.arm * 0.28, Vec3::Y * 0.05, p.dir * 0.12, [1.0; 4], [1.0; 4], [1.0; 4]);
    }
}

/// A plant in a clay pot or an old paint tin, `size` times half a metre wide.
fn potted(parts: &mut Parts, foot: Vec3, size: f32, i: i32, seed: i32) {
    const POTS: [[f32; 3]; 4] = [[0.58, 0.27, 0.16], [0.52, 0.23, 0.13], [0.62, 0.6, 0.55], [0.16, 0.34, 0.5]];
    let c = pick(&POTS, hash(i, seed, 158));
    let clay = on(lin(c[0], c[1], c[2]), look::MATTE);
    let h = 0.26 * size;
    parts.plain.prism(foot, foot + Vec3::Y * h, 0.1 * size, 0.145 * size, 7, clay, true);
    let leaf = pick(&[Leaf::Potted, Leaf::Potted, Leaf::Fern, Leaf::Flowers], hash(i, seed, 159));
    tuft(&mut parts.leaves, leaf, foot + Vec3::Y * h, 0.62 * size, hash(i, seed, 160) * 3.0, 2, lin(0.95, 0.97, 0.92));
}

/// A wire from `a` to `b` hanging `sag` metres at its middle.
pub(crate) fn span(b: &mut Builder, a: Vec3, c: Vec3, sag: f32, r: f32, colour: [f32; 4]) {
    const SEGMENTS: usize = 6;
    let at = |t: f32| a.lerp(c, t) - Vec3::Y * sag * 4.0 * t * (1.0 - t);
    for k in 0..SEGMENTS {
        let (t0, t1) = (k as f32 / SEGMENTS as f32, (k + 1) as f32 / SEGMENTS as f32);
        b.prism(at(t0), at(t1), r, r, 3, colour, false);
    }
}
