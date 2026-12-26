//! Trees and plants (ADR 0021): which tree stands where, and how it is drawn. Near the player a tree is a trunk, its
//! boughs and sprays of photographed leaves that turn to the eye; farther off it is one picture of a whole tree at the
//! same spot, as tall and as green (leaf_place.wesl), so hills and town keep their trees to the horizon.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;
use saptara_sim::Heightfield;
use saptara_sim::seed::{hash, noise};

use crate::city::{Builder, lin, on, scale};
use crate::textures::{Leaf, Skin, look};

/// Trees stand on a jittered grid this fine.
pub const STEP: f32 = 7.0;
/// Of those, the ones in every `SPARE`th row and column also show from afar, each standing for its neighbours.
pub const SPARE: i32 = 5;
/// And in the woods round the lake, which the story looks at from its shores and boats, those in every `WOOD`th.
pub const WOOD: i32 = 2;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    /// Pipal, bar, chilaune and other big round shade trees.
    Shade,
    /// Silky oak and jacaranda: tall, narrow and feathery.
    Silky,
    /// The mast tree (ashok) planted along streets and before hotels: a dark green column to the ground.
    Mast,
    /// Smaller dense trees: mango, orange, bottlebrush.
    Dense,
    /// Chir pine on the hills.
    Pine,
    Banana,
    Bamboo,
}

/// A tree: its kind, the foot of its trunk, its height and crown radius in metres, and its seed.
#[derive(Clone, Copy)]
pub struct Tree {
    kind: Kind,
    pub foot: Vec3,
    h: f32,
    r: f32,
    seed: i32,
}

/// What the satellite sees growing at a spot, 0..1: closed woodland, and anything green at all.
#[derive(Clone, Copy, Default)]
pub struct Growth {
    pub wood: f32,
    pub green: f32,
}

/// The satellite's woodland and greenery over the ground (as ground.wesl reads its colours), a cell every other pixel.
pub struct Cover {
    cells: Vec<[u8; 2]>,
    w: usize,
    h: usize,
    size: Vec2,
}

impl Cover {
    pub fn new((rgba, w, h): &(Vec<u8>, u32, u32), size: Vec2) -> Self {
        let (pw, w, h) = (*w as usize, *w as usize / 2, *h as usize / 2);
        let linear: Vec<f32> = (0..256).map(|b| Color::srgb_u8(b as u8, 0, 0).to_linear().red).collect();
        let cells = (0..w * h)
            .map(|i| {
                let at = ((i / w * 2) * pw + i % w * 2) * 4;
                let [r, g, b] = [0, 1, 2].map(|k| linear[rgba[at + k] as usize]);
                let green = ((g - r) * 14.0).clamp(0.0, 1.0);
                let light = ((r * 0.3 + g * 0.55 + b * 0.15 - 0.065) / 0.05).clamp(0.0, 1.0);
                [green * (1.0 - light * light * (3.0 - 2.0 * light)), green].map(|v| (v * 255.0) as u8)
            })
            .collect();
        Self { cells, w, h, size }
    }

    pub fn at(&self, p: Vec2) -> Growth {
        let c = (p / self.size * Vec2::new(self.w as f32, self.h as f32)).max(Vec2::ZERO);
        let [wood, green] = self.cells[(c.y as usize).min(self.h - 1) * self.w + (c.x as usize).min(self.w - 1)];
        Growth { wood: wood as f32 / 255.0, green: green as f32 / 255.0 }
    }
}

/// How a spot takes a tree.
#[derive(Clone, Copy, PartialEq)]
pub enum Site {
    /// Taken: a road, a house, water, a runway.
    Closed,
    /// Beside a street.
    Street,
    /// Open ground, yards and hillsides.
    Open,
}

/// The tree at grid point (`gx`, `gz`), if one stands there: the same one every time, near or far. `floor` is the
/// height of the valley floor; `site` says what a spot is.
pub fn at(ground: &Heightfield, cover: Option<&Cover>, gx: i32, gz: i32, floor: f32, site: impl Fn(Vec2) -> Site) -> Option<Tree> {
    let p = Vec2::new(gx as f32 + hash(gx, gz, 61) - 0.5, gz as f32 + hash(gx, gz, 62) - 0.5) * STEP;
    let clump = ((noise(p.x / 80.0, p.y / 80.0, 4096, 63) - 0.5) * 2.5).clamp(0.0, 1.0);
    let grows = cover.map_or(Growth { wood: 0.0, green: 0.5 }, |c| c.at(p));
    // Woodland is closed; fields keep trees along their edges and by houses; streets are planted.
    let open = (clump * (0.25 + 0.5 * grows.green)).max(0.05 + 0.07 * grows.green).max(grows.wood * 0.85);
    let chance = hash(gx, gz, 64);
    if chance > open.max(0.4) {
        return None; // spares the look-ups below
    }
    let street = match site(p) {
        Site::Closed => return None,
        Site::Street => true,
        Site::Open => false,
    };
    if chance > if street { open.max(0.4) } else { open } {
        return None;
    }
    let seed = gx * 7919 + gz;
    let foot = Vec3::new(p.x, ground.height_at(p.x, p.y), p.y);
    let roll = hash(seed, 9, 65);
    let (sx, sz) = ground.slope_at(p.x, p.y);
    let hill = foot.y - floor > 60.0 && sx.hypot(sz) > 0.12;
    // Pines keep together on the drier upper slopes; the rest of the woods is broadleaf.
    let pines = noise(p.x / 260.0, p.y / 260.0, 4096, 67) + ((foot.y - floor) / 900.0).min(0.3);
    let kind = if hill {
        if pines > 0.9 && roll < 0.85 { Kind::Pine } else if roll < 0.6 { Kind::Shade } else if roll < 0.9 { Kind::Dense } else { Kind::Bamboo }
    } else if street {
        if roll < 0.45 { Kind::Shade } else if roll < 0.62 { Kind::Silky } else if roll < 0.8 { Kind::Mast } else { Kind::Dense }
    } else if roll < 0.32 {
        Kind::Shade
    } else if roll < 0.46 {
        Kind::Silky
    } else if roll < 0.7 {
        Kind::Dense
    } else if roll < 0.88 {
        Kind::Banana
    } else {
        Kind::Bamboo
    };
    let (a, b) = (hash(seed, 1, 65), hash(seed, 2, 65));
    // Forest trees are drawn up by their neighbours: a little taller, their crowns touching.
    let close = 1.0 + 0.25 * grows.wood;
    let (h, r) = match kind {
        Kind::Shade => (8.0 + a * 6.5, 3.3 + b * 2.4),
        Kind::Silky => (10.0 + a * 7.0, 1.9 + b * 0.9),
        Kind::Mast => (6.0 + a * 4.5, 0.8 + b * 0.35),
        Kind::Dense => (4.8 + a * 3.4, 2.1 + b * 1.3),
        Kind::Pine => (9.0 + a * 11.0, 2.0 + b * 0.9 + a * 0.7),
        Kind::Banana => (2.6 + a * 1.4, 2.2),
        Kind::Bamboo => (8.0 + a * 4.0, 3.0),
    };
    Some(Tree { kind, foot, h: h * close, r: r * close, seed })
}

/// Which tiles hide a tree's picture, because the tree itself stands in them (leaf_place.wesl).
#[derive(Clone, Copy, PartialEq)]
pub enum Lod {
    /// A street tile's trees: hidden where real trees are built.
    Mid,
    /// A far block's trees, spread out and larger: hidden where street tiles are built.
    Far,
    /// The same where they stand close (`WOOD`), at nearly their own size.
    Wood,
}

impl Tree {
    /// Dusty, natural greens (linear, halved: `textures::leaves` doubles them), each tree a little lighter or darker,
    /// warmer or cooler than the next. The photographed sprays are olive; these bring them to each kind's own leaf.
    fn tint(&self, k: f32) -> [f32; 4] {
        let c = match self.kind {
            Kind::Shade => [0.76, 0.98, 0.82],
            Kind::Silky => [0.9, 0.98, 0.9],
            Kind::Mast => [0.6, 0.8, 0.64],
            Kind::Dense => [0.66, 0.86, 0.7],
            Kind::Pine => [0.6, 0.76, 0.62],
            Kind::Banana => [0.62, 0.8, 0.72],
            Kind::Bamboo => [0.52, 0.62, 0.52],
        };
        let light = 0.58 + hash(self.seed, 6, 65) * 0.34;
        let warm = (hash(self.seed, 7, 65) - 0.4) * 0.2;
        [c[0] * light * (1.0 + warm) * k * 0.5, c[1] * light * k * 0.5, c[2] * light * (1.0 - warm) * k * 0.5, 1.0]
    }

    /// The whole tree as one picture that turns to the eye.
    pub fn picture(&self, leaves: &mut Builder, lod: Lod) {
        let leaf = match self.kind {
            Kind::Shade if hash(self.seed, 8, 65) < 0.5 => Leaf::Wide,
            Kind::Shade | Kind::Dense | Kind::Banana | Kind::Bamboo => Leaf::Round,
            Kind::Silky | Kind::Mast => Leaf::Tall,
            Kind::Pine => Leaf::PineTree,
        };
        let h = self.h * match lod {
            Lod::Mid => 1.0,
            Lod::Far => 1.5,
            Lod::Wood => 1.25,
        };
        let stands = if lod == Lod::Mid { 3.0 } else { 4.0 };
        turning(leaves, leaf, self.foot - Vec3::Y * 0.2, Vec3::Y, stands, (h / 40.0).min(1.0), self.tint(0.92));
    }

    /// The tree itself: its trunk and boughs into `wood`, its leaves into `leaves`.
    pub fn build(&self, wood: &mut Builder, leaves: &mut Builder) {
        match self.kind {
            Kind::Banana => self.banana(wood, leaves),
            Kind::Bamboo => self.bamboo(wood, leaves),
            Kind::Pine => self.pine(wood, leaves),
            Kind::Mast => self.mast(wood, leaves),
            _ => self.broadleaf(wood, leaves),
        }
    }

    fn random(&self, k: i32, salt: i32) -> Vec3 {
        Vec3::new(hash(self.seed, k, salt) - 0.5, hash(self.seed, k, salt + 1) - 0.5, hash(self.seed, k, salt + 2) - 0.5) * 2.0
    }

    /// Lobes of leaves round the ends of the boughs, as a crown really grows: gaps of sky between them, the sunny
    /// side of each lit and its underside dark.
    fn broadleaf(&self, wood: &mut Builder, leaves: &mut Builder) {
        let Tree { foot, h, r, seed, .. } = *self;
        // How high the trunk forks and the crown sits, how tall the crown is for its width, its lobes, and its leaf.
        let (fork, sits, squash, lobes, leaf) = match self.kind {
            Kind::Silky => (0.3, 0.6, (h * 0.42 / r).min(3.4), 9, Leaf::Airy),
            Kind::Dense => (0.24, 0.6, 0.85, 6, Leaf::Dense),
            _ => (0.3, 0.66, 0.62, 8, Leaf::Broad),
        };
        let bark = match self.kind {
            Kind::Silky => lin(0.42, 0.39, 0.35),
            _ => lin(0.37, 0.33, 0.29),
        };
        let bark = on(bark, look::skin(Skin::Bark));
        let lean = self.random(0, 79).with_y(0.0) * 0.05 * h;
        let crown = foot + Vec3::Y * h * sits + lean;
        let radii = Vec3::new(r, r * squash, r);
        let top = foot + Vec3::Y * h * fork + lean * 0.5;
        let girth = (0.05 + h * 0.018) * if self.kind == Kind::Shade { 1.35 } else { 1.0 };
        let bend = self.random(1, 79).with_y(0.0) * 0.03 * h;
        limb(wood, &[foot - Vec3::Y * 0.3, foot + Vec3::Y * 0.35, foot.lerp(top, 0.55) + bend, top], &[girth * 1.75, girth * 1.08, girth * 0.85, girth * 0.75], 8, bark);
        let spin = hash(seed, 3, 65) * TAU;
        for k in 0..lobes {
            // Lobes spread evenly over the upper crown (a golden-angle spiral), none hanging straight below.
            let t = (k as f32 + 0.5) / lobes as f32;
            let up = 0.95 - t * 1.35;
            let a = spin + k as f32 * 2.4 + (hash(seed, k, 71) - 0.5) * 0.7;
            let dir = Vec3::new(a.cos() * (1.0 - up * up).sqrt(), up, a.sin() * (1.0 - up * up).sqrt());
            let lobe = crown + dir * radii * (0.5 + hash(seed, k, 72) * 0.42);
            let lr = r * (0.32 + hash(seed, k, 73) * 0.24) * if self.kind == Kind::Silky { 1.05 } else { 1.0 };
            let from = foot.lerp(top, 0.75 + 0.25 * (k % 2) as f32) + bend * 0.4;
            if k < 6 {
                let knee = from.lerp(lobe, 0.5) + (Vec3::Y * 0.1 + self.random(k, 82) * 0.08) * from.distance(lobe);
                limb(wood, &[from, knee, lobe], &[girth * 0.55, girth * 0.34, girth * 0.1], 5, bark);
            }
            // Boughs of true-sized leaves over the lobe, more of them on a bigger one, sky between.
            let n = ((lr * lr * 2.6) as i32).clamp(5, 13);
            for j in 0..n {
                let (y, b) = (1.0 - (j as f32 + 0.5) / n as f32 * 1.8, a + j as f32 * 2.4);
                let d = Vec3::new(b.cos() * (1.0 - y * y).max(0.0).sqrt(), y, b.sin() * (1.0 - y * y).max(0.0).sqrt());
                // Every third one reaches out of the round, as young shoots do.
                let c = lobe + d * lr * (0.45 + hash(seed, k * 16 + j, 83) * 0.4 + if j % 3 == 0 { 0.3 } else { 0.0 });
                let rel = (c - crown) / radii;
                let out = (d * 0.6 + rel * 0.55 + Vec3::Y * 0.3).normalize_or(Vec3::Y);
                // Leaves shade each other: darker toward the middle of the crown and under each lobe.
                let ao = (0.32 + 0.68 * smooth(0.25, 1.05, rel.length())) * (0.55 + 0.45 * (0.5 + 0.5 * d.y)) * (0.8 + 0.2 * (0.5 + 0.5 * rel.y));
                let half = (0.28 + lr * 0.38) * (0.75 + hash(seed, k * 16 + j, 81) * 0.5);
                turning(leaves, leaf, c, out, 1.0, half / 4.0, self.tint(ao * 1.15));
            }
        }
    }

    /// A mast tree: boughs hanging close round a straight stem, from a man's height to the tip.
    fn mast(&self, wood: &mut Builder, leaves: &mut Builder) {
        let Tree { foot, h, r, seed, .. } = *self;
        let girth = 0.05 + h * 0.008;
        limb(wood, &[foot - Vec3::Y * 0.3, foot + Vec3::Y * h * 0.5, foot + Vec3::Y * h * 0.95], &[girth * 1.4, girth, 0.02], 6, on(lin(0.40, 0.37, 0.33), look::skin(Skin::Bark)));
        let n = (h * 4.2) as i32;
        for k in 0..n {
            let t = (k as f32 + 0.5) / n as f32;
            let a = k as f32 * 2.4 + hash(seed, k, 71);
            let round = r * (1.0 - t * t * 0.75) * (0.35 + 0.65 * smooth(0.0, 0.12, t));
            let out = Vec3::new(a.cos(), 0.0, a.sin());
            let c = foot + Vec3::Y * h * (0.14 + 0.82 * t) + out * round * (0.45 + hash(seed, k, 72) * 0.35);
            let half = round * (0.62 + hash(seed, k, 73) * 0.25) + 0.12;
            turning(leaves, Leaf::Dense, c, (out + Vec3::Y * 0.35).normalize(), 1.0, half / 4.0, self.tint(0.6 + 0.45 * hash(seed, k, 74)));
        }
    }

    /// A chir pine: a tall trunk that tapers all the way up, bare low down but for a few dead stubs, then boughs that
    /// sweep out and up, no two alike, each with its fans of long needles; the crown open, lopsided and round-topped.
    fn pine(&self, wood: &mut Builder, leaves: &mut Builder) {
        let Tree { foot, h, r, seed, .. } = *self;
        let bark = on(lin(0.40, 0.31, 0.25), look::skin(Skin::Bark));
        let lean = self.random(0, 79).with_y(0.0) * 0.035 * h;
        let sway = self.random(1, 79).with_y(0.0) * 0.012 * h;
        let girth = 0.06 + h * 0.0115;
        let stem = |t: f32| foot + Vec3::Y * h * t + lean * t * t + sway * (t * PI).sin();
        let thick = |t: f32| girth * (1.05 - t).max(0.06);
        limb(wood, &[stem(0.0) - Vec3::Y * 0.4, stem(0.03), stem(0.3), stem(0.6), stem(0.85), stem(1.0)], &[girth * 1.55, girth * 1.12, thick(0.3), thick(0.6), thick(0.85), 0.015], 7, bark);
        let low = 0.32 + 0.24 * hash(seed, 4, 65); // where the live crown starts
        for k in 0..3 {
            let (t, a) = (low * (0.55 + 0.17 * k as f32), hash(seed, k, 78) * TAU);
            limb(wood, &[stem(t), stem(t) + Vec3::new(a.cos(), 0.1, a.sin()) * (0.35 + 0.6 * hash(seed, k, 79))], &[0.03, 0.012], 3, bark);
        }
        let n = 19;
        for k in 0..n {
            let t = (k as f32 + 0.7 * hash(seed, k, 71)) / n as f32;
            let a = k as f32 * 2.4 + 1.1 * hash(seed, k, 72);
            // Widest a third of the way up, and now and then a bough far out of line or stunted.
            let round = (1.0 - ((t - 0.3) / 0.78).powi(2)).max(0.05).sqrt();
            let reach = r * 1.3 * round * (0.5 + 0.7 * hash(seed, k, 73));
            let at = low + (0.985 - low) * t;
            let (root, out) = (stem(at), Vec3::new(a.cos(), 0.0, a.sin()));
            let bough = |s: f32| root + out * reach * s + Vec3::Y * reach * (0.1 * s + (0.3 + 0.55 * t) * s * s);
            limb(wood, &[root, bough(0.5), bough(0.95)], &[thick(at) * 0.42 + 0.012, thick(at) * 0.26 + 0.008, 0.01], 3, bark);
            for j in 0..4 {
                let id = k * 4 + j;
                let s = 0.42 + 0.2 * j as f32;
                let c = bough(s) + self.random(id, 76) * Vec3::new(0.3, 0.14, 0.3) * reach * 0.8 + Vec3::Y * 0.12;
                let half = (0.42 + 0.17 * reach) * (0.75 + 0.5 * hash(seed, id, 77));
                // The needles deep in the crown stand in its shade; those at the top and the ends are sunlit.
                let ao = (0.5 + 0.5 * s) * (0.72 + 0.36 * t);
                turning(leaves, Leaf::Pine, c, (out * 0.6 * s + Vec3::Y * 0.7).normalize(), 1.0, half / 4.0, self.tint(ao));
            }
        }
        turning(leaves, Leaf::Pine, stem(1.0), Vec3::Y, 1.0, 0.6 / 4.0, self.tint(1.05));
    }

    /// A clump of banana plants: soft green stems, big paddle leaves that arch out and hang, a few torn and dry.
    fn banana(&self, wood: &mut Builder, leaves: &mut Builder) {
        let seed = self.seed;
        for stem in 0..2 + (hash(seed, 5, 65) * 3.0) as i32 {
            let root = self.foot + self.random(stem, 84).with_y(0.0) * 0.9;
            let h = self.h * (0.62 + hash(seed, stem, 85) * 0.35);
            let top = root + Vec3::Y * h + self.random(stem, 86).with_y(0.0) * 0.12 * h;
            limb(wood, &[root - Vec3::Y * 0.2, root.lerp(top, 0.5), top], &[0.13, 0.11, 0.07], 6, on(lin(0.44, 0.47, 0.29), look::skin(Skin::Bark)));
            for k in 0..8 {
                let id = stem * 8 + k;
                let a = k as f32 / 8.0 * TAU + hash(seed, id, 66) * 0.8;
                let out = Vec3::new(a.cos(), 0.0, a.sin());
                let len = 1.5 + hash(seed, id, 67) * 1.0;
                let rise = 0.7 + hash(seed, id, 68) * 1.3;
                let tint = if hash(seed, id, 69) < 0.16 { scale(lin(0.8, 0.66, 0.44), 0.5) } else { self.tint(0.85 + 0.3 * hash(seed, id, 70)) };
                paddle(leaves, top, out, rise, len, tint);
            }
        }
    }

    /// A clump of culms leaning out of one root and nodding at their tips, narrow leaves from a man's height up.
    fn bamboo(&self, wood: &mut Builder, leaves: &mut Builder) {
        let seed = self.seed;
        let culm = on(lin(0.42, 0.46, 0.27), look::skin(Skin::Bark));
        for k in 0..15 {
            let base = self.foot + self.random(k, 70) * Vec3::new(0.8, 0.0, 0.8);
            let h = self.h * (0.7 + hash(seed, k, 73) * 0.4);
            let out = (base - self.foot).with_y(0.0).normalize_or(Vec3::X) + self.random(k, 74).with_y(0.0) * 0.4;
            let bend = |t: f32| base + Vec3::Y * h * (t - 0.12 * t * t * t) + out * h * 0.34 * t * t;
            limb(wood, &[base - Vec3::Y * 0.2, bend(0.45), bend(0.8), bend(1.0)], &[0.055, 0.045, 0.03, 0.012], 4, culm);
            for j in 0..6 {
                let t = 0.26 + j as f32 * 0.14 + hash(seed, k * 8 + j, 75) * 0.06;
                let c = bend(t.min(1.0)) + self.random(k * 8 + j, 76) * 0.25;
                let rel = (c - self.foot - Vec3::Y * self.h * 0.6) / Vec3::new(3.0, self.h * 0.5, 3.0);
                let ao = 0.55 + 0.45 * smooth(0.1, 0.9, rel.length());
                turning(leaves, Leaf::Bamboo, c, (rel + Vec3::Y * 0.4).normalize_or(Vec3::Y), 1.0, (0.95 + hash(seed, k * 8 + j, 77) * 0.45) / 4.0, self.tint(ao));
            }
        }
    }
}

fn smooth(lo: f32, hi: f32, x: f32) -> f32 {
    let t = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A limb through `pts` with a radius at each, `sides` round, lit smooth, its bark's coordinates in metres.
fn limb(b: &mut Builder, pts: &[Vec3], radii: &[f32], sides: usize, c: [f32; 4]) {
    let first = b.pos.len() as u32;
    let whole = (pts[pts.len() - 1] - pts[0]).normalize_or(Vec3::Y);
    let across = if whole.y.abs() > 0.8 { Vec3::X } else { Vec3::Y };
    let mut along = 0.01;
    for (i, &p) in pts.iter().enumerate() {
        let dir = (pts[(i + 1).min(pts.len() - 1)] - pts[i.saturating_sub(1)]).normalize_or(Vec3::Y);
        let u = (across - dir * across.dot(dir)).normalize_or(Vec3::Z);
        let v = dir.cross(u);
        if i > 0 {
            along += p.distance(pts[i - 1]);
        }
        for k in 0..=sides {
            let (sin, cos) = (k as f32 / sides as f32 * TAU).sin_cos();
            let n = u * cos + v * sin;
            b.vert(p + n * radii[i], n, Vec2::new(0.01 + k as f32 / sides as f32 * TAU * radii[0], along), c);
        }
    }
    let row = sides as u32 + 1;
    for i in 0..pts.len() as u32 - 1 {
        for k in 0..sides as u32 {
            let q = first + i * row + k;
            b.quad([q, q + 1, q + row + 1, q + row]);
        }
    }
}

/// A picture that turns to the eye (leaf_place.wesl): `stands` and `size` as it reads them, `out` the way it is lit.
fn turning(b: &mut Builder, leaf: Leaf, at: Vec3, out: Vec3, stands: f32, size: f32, tint: [f32; 4]) {
    let (lo, hi) = leaf.uv();
    let c = [tint[0].min(1.0), tint[1].min(1.0), tint[2].min(1.0), size];
    let q = [Vec2::new(lo.x, hi.y), hi, Vec2::new(hi.x, lo.y), lo].map(|uv| b.vert(at, out, uv + Vec2::X * stands, c));
    b.idx.extend_from_slice(&[q[0], q[1], q[2], q[0], q[2], q[3]]);
}

/// A banana leaf from `root` toward `out`, climbing by `rise` and drooping over its length, folded along its rib.
fn paddle(b: &mut Builder, root: Vec3, out: Vec3, rise: f32, len: f32, tint: [f32; 4]) {
    let (lo, hi) = Leaf::Banana.uv();
    let (mid, half) = ((lo.x + hi.x) / 2.0, (hi.x - lo.x) * 0.2);
    let side = out.cross(Vec3::Y).normalize_or(Vec3::X) * len * 0.24;
    let at = |t: f32| root + (out * (1.0 - 0.15 * t) + Vec3::Y * (rise - (rise + 0.35) * t * t * 0.8)).normalize_or(out) * len * t;
    const N: usize = 3;
    let mut last: Option<[u32; 3]> = None;
    for k in 0..=N {
        let t = k as f32 / N as f32;
        let (p, v) = (at(t), hi.y + (lo.y - hi.y) * t);
        let n = (Vec3::Y + out * 0.5 * t).normalize();
        let wind = 0.2 + 0.8 * t;
        let q = [(-1.0f32, 0.12), (0.0, 0.0), (1.0, 0.12)].map(|(s, lift)| b.vert(p + side * s + Vec3::Y * lift * len * 0.17, (n + side * s * 1.2).normalize(), Vec2::new(mid + half * s, v), [tint[0], tint[1], tint[2], wind]));
        if let Some(p) = last {
            for j in 0..2 {
                b.idx.extend_from_slice(&[p[j], p[j + 1], q[j + 1], p[j], q[j + 1], q[j]]);
            }
        }
        last = Some(q);
    }
}

/// A plant at the foot of something: `n` crossed cards of `leaf`, `w` metres across, standing on `foot`, turned by
/// `turn`, lit as the ground round it, darker at the root, the wind in its tips. `tint` as `lin` gives it.
pub fn tuft(b: &mut Builder, leaf: Leaf, foot: Vec3, w: f32, turn: f32, n: usize, tint: [f32; 4]) {
    let h = w / leaf.aspect();
    let (lo, hi) = leaf.uv();
    for k in 0..n {
        let a = turn + k as f32 * PI / n as f32;
        let x = Vec3::new(a.cos(), 0.0, a.sin()) * (w / 2.0);
        // Sunk, so the picture's straight base hides in the ground: grass, solid low down, up to its loose blades.
        let base = foot - Vec3::Y * h * if leaf == Leaf::Grass { 0.42 } else { 0.12 };
        let corners = [(base - x, Vec2::new(lo.x, hi.y), 0.0), (base + x, hi, 0.0), (base + x + Vec3::Y * h, Vec2::new(hi.x, lo.y), 1.0), (base - x + Vec3::Y * h, lo, 1.0)];
        let q = corners.map(|(p, uv, up)| {
            let c = scale(tint, 0.5 * (0.55 + 0.45 * up));
            b.vert(p, Vec3::Y, uv, [c[0].min(1.0), c[1].min(1.0), c[2].min(1.0), up * 0.6])
        });
        b.idx.extend_from_slice(&[q[0], q[1], q[2], q[0], q[2], q[3]]);
    }
}
