//! The ghats where boats are hired at Lakeside, after photographs (docs/design/stages/ghat.md): a cast terrace along
//! the shore with stone steps down into Phewa, railings, mooring poles, and the boatmen's hut with its tin-roofed
//! shelter and the life jackets hung to dry. One mesh a ghat in the streets' own surfaces. boats.rs puts them at the
//! boat stands (content/boats.json) and moors the rows before them.

use bevy::prelude::*;
use saptara_sim::Heightfield;
use saptara_sim::boat::Water;
use saptara_sim::seed::{hash, noise};
use saptara_sim::shape::P;

use crate::city::{Builder, lin, on, scale, span};
use crate::textures::{Skin, look};

/// Metres along the shore either side of the stand, and how deep the terrace runs back from the water.
const REACH: i32 = 17;
const BACK: f32 = 6.5;
/// The terrace's edge, metres out from the mapped shoreline: over the ground's own ragged edge.
const EDGE: f32 = 2.8;
const STEPS: usize = 8;
const TREAD: f32 = 0.33;
/// The lowest step lies this far under the water.
const SUNK: f32 = 0.7;
/// Where the moored bows come to, out from the shoreline.
pub const BOWS: f32 = EDGE + STEPS as f32 * TREAD * 0.55 + 0.35;
/// The hut's middle along the shore and out from it, and its half sizes; the shelter stands beside it.
const HUT: Vec2 = Vec2::new(11.6, -5.2);
const ROOM: Vec2 = Vec2::new(1.4, 1.15);
const SHELTER: f32 = 5.4;

/// A ghat's own directions: the shoreline nearest its stand, `along` it and `out` over the lake.
pub struct Ghat {
    pub q: Vec2,
    pub along: Vec2,
    pub out: Vec2,
    /// The shoreline every metre from -REACH to REACH along.
    shore: Vec<Vec2>,
}

impl Ghat {
    pub fn new(stand: P, ring: &[P]) -> Self {
        let water = Water::new(ring.to_vec(), Vec::new());
        let (q, _, n) = water.shore_near(stand);
        let (q, out) = (Vec2::from(q), Vec2::from(n));
        let along = Vec2::new(out.y, -out.x);
        let shore = (-REACH..=REACH).map(|s| Vec2::from(water.shore_near((q + along * s as f32).to_array()).0)).collect();
        Self { q, along, out, shore }
    }

    /// The point `s` metres along the shore and `x` out from it.
    pub fn at(&self, s: f32, x: f32) -> Vec2 {
        let k = (s + REACH as f32).clamp(0.0, REACH as f32 * 2.0);
        let i = (k as usize).min(self.shore.len() - 2);
        self.shore[i].lerp(self.shore[i + 1], k - i as f32) + self.out * x
    }

    /// The ground plan of the hut's room, which nobody walks through.
    pub fn hut(&self) -> Vec<Vec2> {
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(a, b)| self.plan(a * ROOM.x, b * ROOM.y)).to_vec()
    }

    /// A point of the hut's plan, square whatever the shoreline does.
    fn plan(&self, a: f32, b: f32) -> Vec2 {
        self.at(HUT.x, HUT.y) + self.along * a + self.out * b
    }

    /// The boards' places: over the shelter's front, and on its end toward the ghat; each with the way it faces.
    pub fn boards(&self, ground: &Heightfield) -> [(Vec3, Vec2); 2] {
        let y = self.floor(ground) + 2.42;
        let front = self.plan(-ROOM.x - SHELTER / 2.0, ROOM.y + 0.36);
        let end = self.plan(-ROOM.x - SHELTER - 0.34, 0.0);
        [(Vec3::new(front.x, y, front.y), self.out), (Vec3::new(end.x, y, end.y), -self.along)]
    }

    /// Where people wait for a boat, their figures' feet, looking over the lake: on the shelter's bench, and on the
    /// top step.
    pub fn seats(&self, ground: &Heightfield) -> Vec<Vec3> {
        let bench = [-1.7, -1.1, 1.2].map(|a| (self.plan(-ROOM.x - SHELTER / 2.0 + a, -ROOM.y + 0.36), self.floor(ground) + 0.485));
        let step = [4.6, 5.25].map(|s| (self.at(s, EDGE - 0.22), self.top(ground, s, EDGE) + 0.05));
        bench.into_iter().chain(step).map(|(p, y)| Vec3::new(p.x, y - 0.28, p.y)).collect()
    }

    fn floor(&self, ground: &Heightfield) -> f32 {
        let far = -ROOM.x - SHELTER;
        [(far, -1.2), (far, 1.2), (ROOM.x, -1.2), (ROOM.x, 1.2)].map(|(a, b)| self.plan(a, b)).iter().map(|p| ground.height_at(p.x, p.y)).fold(f32::MIN, f32::max) + 0.12
    }

    /// The whole ghat, the lake at `level`; `bows` are the moored boats' bows, each tied to the terrace.
    pub fn build(&self, ground: &Heightfield, level: f32, bows: &[Vec2], seed: i32) -> Builder {
        let mut b = Builder::default();
        self.steps(&mut b, ground, level);
        self.edges(&mut b, ground, level, seed);
        self.house(&mut b, ground);
        let rope = on(lin(0.62, 0.55, 0.42), look::MATTE);
        for (k, bow) in bows.iter().enumerate() {
            let s = (*bow - self.q).dot(self.along);
            let ring = self.at(s + hash(seed, k as i32, 11) - 0.5, EDGE - 0.12);
            let top = self.top(ground, s, EDGE);
            b.prism(Vec3::new(ring.x, top, ring.y), Vec3::new(ring.x, top + 0.09, ring.y), 0.035, 0.03, 5, on(lin(0.2, 0.19, 0.18), look::MATTE), true);
            span(&mut b, Vec3::new(ring.x, top + 0.06, ring.y), Vec3::new(bow.x, level + 0.66, bow.y), 0.12, 0.011, rope);
        }
        b
    }

    /// The terrace's height: along the shore it keeps to the ground, and level out over its edge.
    fn top(&self, ground: &Heightfield, s: f32, x: f32) -> f32 {
        let p = self.at(s, x.min(0.0));
        ground.height_at(p.x, p.y) + 0.05
    }

    fn steps(&self, b: &mut Builder, ground: &Heightfield, level: f32) {
        // Cast bays like the forecourts' (street.wesl), then a dressed kerb and the flight.
        let paving = |s: f32, x: f32| scale(on(lin(0.47, 0.45, 0.41), look::skin(Skin::Pavers)), 0.88 + 0.16 * noise(s * 0.31 + 50.0, x * 0.4 + 9.0, 4096, 71));
        let paving = |s: f32, x: f32| on(paving(s, x), look::skin(Skin::Pavers));
        let rows: Vec<f32> = (0..=4).map(|k| -BACK + (BACK + EDGE - 0.4) * k as f32 / 4.0).collect();
        for i in 0..REACH * 2 {
            let (s0, s1) = ((i - REACH) as f32, (i - REACH + 1) as f32);
            for x in rows.windows(2) {
                let q = [(s0, x[0]), (s1, x[0]), (s1, x[1]), (s0, x[1])].map(|(s, x)| {
                    let p = self.at(s, x);
                    b.vert(Vec3::new(p.x, self.top(ground, s, x), p.y), Vec3::Y, Vec2::new(26.0 + x, s + 40.0), paving(s, x))
                });
                b.quad(q);
            }
            // The flight, its lowest stones dark with weed. Every stone a little different from the next.
            let (t0, t1) = (self.top(ground, s0, 1.0) + 0.03, self.top(ground, s1, 1.0) + 0.03);
            let rise = |t: f32| (t - (level - SUNK)) / STEPS as f32;
            for k in 0..=STEPS {
                let (x0, x1) = if k == 0 { (EDGE - 0.4, EDGE) } else { (EDGE + (k - 1) as f32 * TREAD, EDGE + k as f32 * TREAD) };
                let (y0, y1) = (t0 - rise(t0) * k as f32, t1 - rise(t1) * k as f32);
                let own = 0.8 + 0.3 * hash(i / 2 + k as i32 * 3, k as i32, 72);
                let wet = (1.0 - (y0 - level - 0.06) / 0.22).clamp(0.0, 1.0);
                let stone = scale(lin(0.62 - 0.32 * wet, 0.60 - 0.26 * wet, 0.55 - 0.36 * wet), own);
                let (tread, riser) = (on(stone, look::skin(Skin::Concrete)), on(scale(stone, 0.72), look::skin(Skin::Concrete)));
                let v = |s: f32, x: f32, y: f32| { let p = self.at(s, x); Vec3::new(p.x, y, p.y) };
                b.face([v(s0, x0, y0), v(s1, x0, y1), v(s1, x1, y1), v(s0, x1, y0)], Vec3::Y, tread);
                let out = Vec3::new(self.out.x, 0.0, self.out.y);
                b.face([v(s0, x1, y0), v(s1, x1, y1), v(s1, x1, y1 - rise(t1)), v(s0, x1, y0 - rise(t0))], out, riser);
            }
        }
    }

    /// The walls the flight ends in, blue pipe railings down them, and mooring poles in the shallows.
    fn edges(&self, b: &mut Builder, ground: &Heightfield, level: f32, seed: i32) {
        let along = Vec3::new(self.along.x, 0.0, self.along.y);
        let wall = on(lin(0.7, 0.67, 0.61), look::skin(Skin::OldPlaster));
        let blue = on(lin(0.10, 0.36, 0.62), look::GLOSS);
        let foot = EDGE + STEPS as f32 * TREAD;
        for end in [-REACH as f32, REACH as f32] {
            let v = |x: f32, y: f32| { let p = self.at(end, x); Vec3::new(p.x, y, p.y) };
            let t = self.top(ground, end, 1.0);
            for (a, c) in [(v(-1.6, t), v(EDGE, t)), (v(EDGE, t), v(foot, level - SUNK))] {
                let run = (c - a) / 2.0;
                b.cuboid((a + c) / 2.0 - Vec3::Y * 0.35, run, Vec3::Y * 0.6, along * 0.16, wall, wall, wall);
            }
            let posts = [v(-1.5, t + 0.2), v(-0.1, t + 0.2), v(EDGE, t + 0.2), v(EDGE + 1.1, t - (t - level + SUNK) * 0.42 + 0.2), v(foot - 0.45, level - SUNK * 0.62 + 0.2)];
            for w in posts.windows(2) {
                for up in [0.95, 0.5] {
                    b.prism(w[0] + Vec3::Y * up, w[1] + Vec3::Y * up, 0.024, 0.024, 6, blue, false);
                }
            }
            for p in posts {
                b.prism(p - Vec3::Y * 0.2, p + Vec3::Y * 0.97, 0.026, 0.026, 6, blue, true);
            }
        }
        for k in 0..14 {
            let s = (k as f32 / 13.0 * 2.0 - 1.0) * (REACH as f32 - 1.0) + hash(seed, k, 73);
            if s.abs() < 3.0 {
                continue; // the way out for the boat taken here
            }
            let p = self.at(s, BOWS + 6.6 + hash(seed, k, 74) * 1.6);
            let lean = Vec3::new(hash(seed, k, 75) - 0.5, 0.0, hash(seed, k, 76) - 0.5) * 0.35;
            let bamboo = on(scale(lin(0.55, 0.47, 0.33), 0.7 + 0.5 * hash(seed, k, 77)), look::skin(Skin::Wood));
            b.prism(Vec3::new(p.x, level - 1.0, p.y), Vec3::new(p.x, level + 0.9 + hash(seed, k, 78) * 0.9, p.y) + lean, 0.045, 0.035, 6, bamboo, true);
        }
    }

    /// The hut and its shelter, facing the lake.
    fn house(&self, b: &mut Builder, ground: &Heightfield) {
        let (x, z) = (Vec3::new(self.along.x, 0.0, self.along.y), Vec3::new(self.out.x, 0.0, self.out.y));
        let floor = self.floor(ground);
        let o = self.plan(0.0, 0.0);
        let at = |a: f32, y: f32, c: f32| Vec3::new(o.x, floor + y, o.y) + x * a + z * c;
        let slab = on(lin(0.66, 0.63, 0.57), look::skin(Skin::Concrete));
        let white = on(lin(0.86, 0.84, 0.78), look::skin(Skin::Plaster));
        let blue = on(lin(0.13, 0.38, 0.58), look::skin(Skin::Plaster));
        let frame = on(lin(0.09, 0.30, 0.52), look::GLOSS);
        let dark = on(lin(0.09, 0.085, 0.08), look::MATTE);
        let wood = on(lin(0.46, 0.31, 0.19), look::skin(Skin::Wood));
        let far = -ROOM.x - SHELTER;
        // The floor they share, a step above the terrace.
        b.cuboid(at((ROOM.x + far) / 2.0, -0.45, 0.05), x * ((ROOM.x - far) / 2.0 + 0.15), Vec3::Y * 0.47, z * (ROOM.y + 0.3), slab, slab, slab);
        // The room: a blue foot, white above, a flat slab roof with the water tank.
        b.cuboid(at(0.0, 0.4, 0.0), x * ROOM.x, Vec3::Y * 0.4, z * ROOM.y, blue, blue, blue);
        b.cuboid(at(0.0, 1.6, 0.0), x * (ROOM.x - 0.015), Vec3::Y * 0.85, z * (ROOM.y - 0.015), white, white, white);
        b.cuboid(at(0.0, 2.5, 0.0), x * (ROOM.x + 0.28), Vec3::Y * 0.07, z * (ROOM.y + 0.3), slab, slab, slab);
        let tank = on(lin(0.05, 0.36, 0.20), look::GLOSS);
        b.prism(at(0.3, 2.57, -0.3), at(0.3, 3.5, -0.3), 0.52, 0.52, 16, tank, false);
        for k in 0..4 {
            b.prism(at(0.3, 2.68 + k as f32 * 0.22, -0.3), at(0.3, 2.74 + k as f32 * 0.22, -0.3), 0.545, 0.545, 16, tank, true);
        }
        b.prism(at(0.3, 3.5, -0.3), at(0.3, 3.68, -0.3), 0.52, 0.2, 16, tank, true);
        // The ticket window over its counter toward the lake, the door toward the shelter.
        let hole = |b: &mut Builder, c: Vec3, r: Vec3, n: Vec3, w: f32, h: f32| {
            b.cuboid(c + n * 0.004, r * w, Vec3::Y * h, n * 0.012, dark, dark, dark);
            for (d, a, y) in [(r * w, 0.045, h + 0.045), (-r * w, 0.045, h + 0.045)] {
                b.cuboid(c + d, r * a, Vec3::Y * y, n * 0.045, frame, frame, frame);
            }
            for d in [h, -h] {
                b.cuboid(c + Vec3::Y * d, r * (w + 0.045), Vec3::Y * 0.045, n * 0.045, frame, frame, frame);
            }
        };
        hole(b, at(-0.2, 1.52, ROOM.y), x, z, 0.62, 0.45);
        b.cuboid(at(-0.2, 1.04, ROOM.y + 0.16), x * 0.78, Vec3::Y * 0.025, z * 0.2, wood, wood, wood);
        for k in -3..=3 {
            b.prism(at(-0.2 + k as f32 * 0.155, 1.1, ROOM.y + 0.02), at(-0.2 + k as f32 * 0.155, 1.95, ROOM.y + 0.02), 0.009, 0.009, 5, frame, false);
        }
        hole(b, at(-ROOM.x, 1.0, 0.3), z, -x, 0.42, 0.98);
        // The shelter: blue pipe posts, a plastered back wall, rafters under a sloping tin roof.
        let (mid, half) = ((far - ROOM.x) / 2.0, SHELTER / 2.0);
        b.cuboid(at(mid, 0.55, -ROOM.y), x * half, Vec3::Y * 0.55, z * 0.08, blue, slab, blue);
        let roof = |c: f32| 2.36 + 0.17 * (c / ROOM.y);
        for k in 0..3 {
            let a = far + 0.06 + (SHELTER - 0.2) * k as f32 / 2.0;
            for c in [-ROOM.y, ROOM.y] {
                b.prism(at(a, 0.0, c), at(a, roof(c), c), 0.035, 0.035, 8, frame, false);
            }
            b.prism(at(a, roof(-1.4), -1.45), at(a, roof(1.4), 1.45), 0.03, 0.03, 6, frame, false);
        }
        for c in [-ROOM.y, 0.0, ROOM.y] {
            b.prism(at(far, roof(c), c), at(-ROOM.x, roof(c), c), 0.03, 0.03, 6, frame, false);
        }
        let slope = z * 1.55 + Vec3::Y * 0.17 * 1.55 / ROOM.y;
        let (tin, under) = (on(lin(0.12, 0.42, 0.68), look::skin(Skin::Tin)), on(lin(0.42, 0.45, 0.47), look::skin(Skin::Tin)));
        b.cuboid(at(mid - 0.12, 2.42, 0.0), x * (half + 0.2), Vec3::Y * 0.012, slope, tin, tin, under);
        // A bench along the back, paddles leaning by the door, and the life jackets on their rails.
        b.cuboid(at(mid, 0.46, -ROOM.y + 0.3), x * (half - 0.3), Vec3::Y * 0.025, z * 0.19, wood, wood, wood);
        for k in 0..3 {
            b.cuboid(at(mid + (k as f32 - 1.0) * (half - 0.5), 0.22, -ROOM.y + 0.3), x * 0.04, Vec3::Y * 0.22, z * 0.16, wood, wood, wood);
        }
        let red = on(lin(0.72, 0.16, 0.07), look::MATTE);
        for k in 0..5 {
            let c = -0.35 - k as f32 * 0.14;
            let (low, high) = (at(-ROOM.x - 0.42, 0.02, c), at(-ROOM.x - 0.05, 1.42, c - 0.05));
            b.prism(low.lerp(high, 0.3), high, 0.018, 0.018, 6, wood, true);
            let up = (high - low) * 0.17;
            b.cuboid(low + up, z * 0.075, up, x * 0.012, red, red, red);
        }
        let mut hang = |c: Vec3, r: Vec3, n: Vec3, k: i32| {
            b.prism(c + Vec3::Y * 0.34 - r * 0.2, c + Vec3::Y * 0.34 + r * 0.2, 0.01, 0.01, 5, dark, false);
            jacket(b, c, r, n, k);
        };
        for k in 0..5 {
            hang(at(far - 0.06, 1.66, -0.92 + k as f32 * 0.46), z, -x, k); // on the end toward the ghat
        }
        for k in 0..9 {
            hang(at(far + 0.42 + k as f32 * 0.53, 1.72, -ROOM.y + 0.05), x, z, 10 + k);
        }
        b.prism(at(far - 0.06, 2.0, -ROOM.y), at(far - 0.06, 2.0, ROOM.y), 0.018, 0.018, 6, wood, false);
        b.prism(at(far, 2.06, -ROOM.y + 0.05), at(-ROOM.x, 2.06, -ROOM.y + 0.05), 0.018, 0.018, 6, wood, false);
    }
}

/// A foam life jacket hung at `c`, seen from `n`, `r` across it: two chest panels and a back, joined at the shoulders,
/// with its belts and buckles.
fn jacket(b: &mut Builder, c: Vec3, r: Vec3, n: Vec3, k: i32) {
    let tilt = (hash(k, 1, 81) - 0.5) * 0.14;
    let (r, up) = ((r + Vec3::Y * tilt).normalize(), (Vec3::Y - r * tilt).normalize());
    let worn = 0.75 + 0.3 * hash(k, 2, 81);
    let foam = on(scale(if hash(k, 3, 81) < 0.86 { lin(0.98, 0.33, 0.05) } else { lin(0.95, 0.62, 0.06) }, worn), look::MATTE);
    let (belt, buckle) = (on(lin(0.05, 0.05, 0.06), look::MATTE), on(lin(0.8, 0.8, 0.78), look::GLOSS));
    b.cuboid(c - n * 0.06, r * 0.19, up * 0.27, n * 0.022, foam, foam, foam);
    for s in [-1.0, 1.0] {
        b.cuboid(c + r * s * 0.105 - up * 0.06 + n * 0.02, r * 0.09, up * 0.2, n * 0.032, foam, foam, foam);
        b.cuboid(c + r * s * 0.135 + up * 0.19, r * 0.055, up * 0.09, n * 0.05, foam, foam, foam);
    }
    for y in [0.02, -0.16] {
        b.cuboid(c + up * y + n * 0.022, r * 0.2, up * 0.017, n * 0.035, belt, belt, belt);
        b.cuboid(c + up * y + n * 0.05, r * 0.028, up * 0.024, n * 0.014, buckle, buckle, buckle);
    }
}
