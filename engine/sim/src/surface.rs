//! What lies under a wheel or a foot: its material, how high the paving stands over the terrain, and how each
//! material grips, drags and rolls. Built from the same road data the city is drawn from.

use std::collections::HashMap;
use std::sync::Mutex;

use crate::people::{Laid, Paving, to_segment};
use crate::seed::{hash, noise};
use crate::shape::{self, P};
use crate::terrain::{Cuts, Heightfield};
use crate::traffic::half_width;

/// The materials, as `state()[11]` numbers them (docs/specs/shared-world.md).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Surface {
    #[default]
    Asphalt = 0,
    Paving = 1,
    /// Dirt and gravel: road shoulders, yards, tracks.
    Dirt = 2,
    Grass = 3,
    Wood = 4,
    Water = 5,
    Air = 6,
    Stone = 7,
}

impl Surface {
    /// The most sideways or braking force a tyre finds here, as a share of the weight on it, with the ground `wet`
    /// (0 dry, 1 soaked).
    pub fn grip(self, wet: f32) -> f32 {
        let (dry, soaked) = match self {
            Surface::Asphalt => (0.98, 0.55),
            Surface::Paving => (0.86, 0.54),
            Surface::Stone => (0.8, 0.48),
            Surface::Dirt => (0.52, 0.4),
            Surface::Grass => (0.48, 0.3),
            Surface::Wood => (0.72, 0.38),
            Surface::Water => (0.15, 0.15),
            Surface::Air => (0.0, 0.0),
        };
        dry + (soaked - dry) * wet.clamp(0.0, 1.0)
    }

    /// Rolling resistance as a share of the weight.
    pub fn drag(self) -> f32 {
        match self {
            Surface::Asphalt => 0.014,
            Surface::Paving | Surface::Stone | Surface::Wood => 0.019,
            Surface::Dirt => 0.034,
            Surface::Grass => 0.075,
            Surface::Water => 0.6,
            Surface::Air => 0.0,
        }
    }
}

/// The ground at one point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub surface: Surface,
    /// Metres above the terrain.
    pub lift: f32,
    /// The road's kind (1 main, 2 secondary, 3 local); 0 off the asphalt.
    pub road: u8,
}

/// The ground as a wheel meets it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Under {
    /// The bare ground's height, metres.
    pub ground: f32,
    /// What stands on it: paving, a kerb, a speed breaker, stones and ruts.
    pub above: f32,
    pub surface: Surface,
    pub grip: f32,
    pub drag: f32,
    /// How deep the lake is here, metres.
    pub depth: f32,
}

/// The lake's bed and banks as the game draws them (world.rs `spawn_terrain`): on its coarse grid the water's edge
/// shows metres away from the mapped outline.
pub struct Bank {
    shore: Vec<P>,
    level: f32,
    /// How far under the surface each of the ground's samples is drawn; 0 on land.
    sunk: Vec<f32>,
    cuts: Cuts,
    /// The finer points (x, height, z) drawn in the cells along the shoreline, row by row, worked out when something
    /// first comes there.
    fine: Mutex<HashMap<(usize, usize), [[f32; 3]; PARTS * PARTS]>>,
}

/// Points along each side of a shoreline cell: it is drawn six times as fine.
const PARTS: usize = 7;

/// Metres the lake's bed is drawn under its surface.
const SUNK: f32 = 4.0;
/// Metres under the surface where wheels find a shelf: nobody rides out of sight.
const SHELF: f32 = 0.3;

impl Bank {
    pub fn new(ground: &Heightfield, shore: &[P], level: f32) -> Self {
        let b = shore.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])]);
        let inside = |k: usize| {
            let p = [((k % ground.columns) as f32 + 0.5) * ground.cell_x(), ((k / ground.columns) as f32 + 0.5) * ground.cell_z()];
            if p[0] >= b[0] && p[1] >= b[1] && p[0] <= b[2] && p[1] <= b[3] { ground.sunk(shore, p).unwrap_or(0.0) } else { 0.0 }
        };
        Self { shore: shore.to_vec(), level, sunk: (0..ground.metres.len()).map(inside).collect(), cuts: ground.cuts(shore), fine: Mutex::default() }
    }

    /// The drawn bed at `p` if it is on the bank or in the lake, and how deep the water stands there.
    pub fn at(&self, g: &Heightfield, p: P) -> Option<(f32, f32)> {
        let split = |v: f32, cell: f32, n: usize| {
            let f = (v / cell - 0.5).clamp(0.0, n as f32 - 1.0);
            let i = (f as usize).min(n - 2);
            (i, f - i as f32)
        };
        let ((i, u), (j, v)) = (split(p[0], g.cell_x(), g.columns), split(p[1], g.cell_z(), g.rows));
        let ids = [(i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)];
        let depths = ids.map(|(i, j)| self.sunk[j * g.columns + i]);
        let fine = |i: usize, j: usize| {
            let (cut, d) = (self.cuts.cell(i as i32, j as i32), [(i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)].map(|(i, j)| self.sunk[j * g.columns + i] >= SUNK));
            cut.contains(&true) || d.iter().any(|&x| x != d[0])
        };
        if depths == [0.0; 4] && !fine(i, j) {
            return None;
        }
        let q = self.corners(g, [i, j]);
        let coarse = if u + v <= 1.0 { q[0] + (q[1] - q[0]) * u + (q[2] - q[0]) * v } else { q[3] + (q[2] - q[3]) * (1.0 - u) + (q[1] - q[3]) * (1.0 - v) };
        let y = if fine(i, j) {
            let mut known = self.fine.lock().unwrap_or_else(|e| e.into_inner());
            // Its points on the outline may have moved over the cell's edge: then a neighbour's triangles reach here.
            let round = [(0, 0), (-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)];
            round.iter().filter_map(|&(a, b)| Some((i.checked_add_signed(a)?, j.checked_add_signed(b)?))).filter(|&(i, j)| i + 1 < g.columns && j + 1 < g.rows && fine(i, j))
                .find_map(|(i, j)| on_mesh(known.entry((i, j)).or_insert_with(|| self.refine(g, [i, j])), p))
                .unwrap_or(coarse).max(self.level - SUNK)
        } else {
            coarse
        };
        Some((y, (self.level - y).max(0.0)))
    }

    /// The heights the corners of the cell at `i`, `j` are drawn at.
    fn corners(&self, g: &Heightfield, [i, j]: [usize; 2]) -> [f32; 4] {
        [(i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)].map(|(i, j)| {
            let (m, d) = (g.metres[j * g.columns + i], self.sunk[j * g.columns + i]);
            if d > 0.0 { m.min(self.level - d) } else { m }
        })
    }

    /// The fine points of the cell at `i`, `j`, as world.rs `spawn_terrain` draws them.
    fn refine(&self, g: &Heightfield, [i, j]: [usize; 2]) -> [[f32; 3]; PARTS * PARTS] {
        let n = PARTS - 1;
        let bed = self.level - SUNK;
        let reach = g.cell_x().max(g.cell_z()) / n as f32 / 2.0;
        let (heights, cut) = (self.corners(g, [i, j]), self.cuts.cell(i as i32, j as i32));
        std::array::from_fn(|k| {
            let (s, r) = (k % PARTS, k / PARTS);
            let (u, v) = (s as f32 / n as f32, r as f32 / n as f32);
            let p = [(i as f32 + 0.5 + u) * g.cell_x(), (j as f32 + 0.5 + v) * g.cell_z()];
            if r == 0 && !cut[0] || r == n && !cut[1] || s == 0 && !cut[2] || s == n && !cut[3] || r % n == 0 && s % n == 0 {
                let [a, b, c, d] = heights;
                return [p[0], (a + (b - a) * u) * (1.0 - v) + (c + (d - c) * u) * v, p[1]];
            }
            let far = |q: &P| (q[0] - p[0]).hypot(q[1] - p[1]);
            let edge = (0..self.shore.len()).map(|k| {
                let (a, b) = (self.shore[k], self.shore[(k + 1) % self.shore.len()]);
                let d = [b[0] - a[0], b[1] - a[1]];
                let t = (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / (d[0] * d[0] + d[1] * d[1]).max(1e-6)).clamp(0.0, 1.0);
                [a[0] + d[0] * t, a[1] + d[1] * t]
            }).min_by(|a, b| far(a).total_cmp(&far(b)));
            if let Some(q) = edge.filter(|q| far(q) < reach) {
                return [q[0], g.height_at(q[0], q[1]), q[1]];
            }
            let wet = shape::contains(&self.shore, p);
            let y = crate::terrain::bank_height(g.height_at(p[0], p[1]), bed, wet, heights, u, v);
            [p[0], if wet && y <= bed + 0.01 { bed - 12.0 } else { y }, p[1]]
        })
    }
}

/// The height at `p` on a cell's fine triangles, the highest where they overlap; None off them.
fn on_mesh(m: &[[f32; 3]; PARTS * PARTS], p: P) -> Option<f32> {
    let on = |a: [f32; 3], b: [f32; 3], c: [f32; 3]| {
        let area = (b[0] - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (b[2] - a[2]);
        let v = ((p[0] - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (p[1] - a[2])) / area;
        let w = ((b[0] - a[0]) * (p[1] - a[2]) - (p[0] - a[0]) * (b[2] - a[2])) / area;
        (area.abs() > 1e-4 && v >= -1e-3 && w >= -1e-3 && v + w <= 1.001).then(|| a[1] + v * (b[1] - a[1]) + w * (c[1] - a[1]))
    };
    let n = PARTS - 1;
    (0..n * n).flat_map(|k| {
        let k = k / n * PARTS + k % n;
        [on(m[k], m[k + PARTS], m[k + 1]), on(m[k + 1], m[k + PARTS], m[k + PARTS + 1])]
    }).flatten().reduce(f32::max)
}

/// A speed breaker: a hump of asphalt from one side of a road to the other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hump {
    pub at: P,
    /// The road's way here, a unit vector.
    pub way: P,
    /// Half the road's width.
    pub half: f32,
}

impl Hump {
    /// Metres from its middle to where it meets the road, and its height.
    pub const REACH: f32 = 0.7;
    pub const HEIGHT: f32 = 0.1;

    /// How high it stands `along` metres before or past its middle.
    pub fn rise(along: f32) -> f32 {
        if along.abs() >= Self::REACH { 0.0 } else { Self::HEIGHT * (std::f32::consts::FRAC_PI_2 * along / Self::REACH).cos().powi(2) }
    }
}

/// Where speed breakers lie: on some secondary roads and a few lanes, one every few hundred metres, on a
/// straight bit well clear of any other road.
fn humps(roads: &[(u8, Vec<P>)], paving: &Paving) -> Vec<Hump> {
    const EVERY: f32 = 260.0;
    let mut out: Vec<Hump> = Vec::new();
    for (r, (kind, line)) in roads.iter().enumerate() {
        let share = if *kind == 2 { 0.4 } else { 0.1 };
        if !(2..=3).contains(kind) || hash(r as i32, 5, 811) > share {
            continue;
        }
        let mut next = 60.0 + 120.0 * hash(r as i32, 6, 811);
        let mut gone = 0.0;
        for w in line.windows(2) {
            let d = [w[1][0] - w[0][0], w[1][1] - w[0][1]];
            let len = d[0].hypot(d[1]);
            // In the middle of a straight run of at least eight metres.
            if len > 8.0 && gone + len > next {
                let hump = Hump { at: [w[0][0] + d[0] / 2.0, w[0][1] + d[1] / 2.0], way: [d[0] / len, d[1] / len], half: half_width(*kind) };
                let alone = paving.roads_near(hump.at) == 1;
                if alone && out.iter().all(|o| (o.at[0] - hump.at[0]).hypot(o.at[1] - hump.at[1]) > 90.0) {
                    out.push(hump);
                    next = gone + len + EVERY;
                }
            }
            gone += len;
        }
    }
    out
}

/// Which land is green, from the city's satellite picture: one bit a pixel, row by row from the north-west.
#[derive(Clone, Debug, Default)]
pub struct Cover {
    green: Vec<u64>,
    columns: usize,
    rows: usize,
}

impl Cover {
    /// From an RGBA picture that spans the whole ground.
    pub fn new(rgba: &[u8], columns: usize, rows: usize) -> Self {
        let mut green = vec![0u64; (columns * rows).div_ceil(64)];
        for (i, p) in rgba.as_chunks::<4>().0.iter().take(columns * rows).enumerate() {
            let [r, g, b, _] = p.map(i32::from);
            green[i / 64] |= u64::from(g * 2 > r + b + 6) << (i % 64);
        }
        Self { green, columns, rows }
    }

    /// At `u`, `v` across and down the ground, 0..1. Green where there is no picture.
    fn green(&self, u: f32, v: f32) -> bool {
        if self.green.is_empty() {
            return true;
        }
        let at = |t: f32, n: usize| ((t * n as f32) as usize).min(n - 1);
        let i = at(v.max(0.0), self.rows) * self.columns + at(u.max(0.0), self.columns);
        self.green[i / 64] >> (i % 64) & 1 == 1
    }
}

/// Everything a wheel or a foot can stand on in a city.
pub struct Land {
    paving: Paving,
    lake: Vec<P>,
    lake_box: [f32; 4],
    /// Jetties: a line of planks from end to end, and half its width.
    pub wood: Vec<([P; 2], f32)>,
    /// Paved temple grounds: a middle and a radius, or an outline.
    pub stone: Vec<(P, f32)>,
    pub court: Vec<P>,
    pub cover: Cover,
    pub bank: Option<Bank>,
    /// The ground's size, metres.
    pub size: P,
    /// The speed breakers, west to east.
    pub humps: Vec<Hump>,
}

impl Land {
    pub fn new(roads: &[(u8, Vec<P>)], lake: Vec<P>, size: P, town: impl Fn(P) -> bool) -> Self {
        let lake_box = lake.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])]);
        let paving = Paving::new(roads, town);
        let mut humps = humps(roads, &paving);
        humps.sort_by(|a, b| a.at[0].total_cmp(&b.at[0]));
        Self { paving, humps, lake, lake_box, wood: Vec::new(), stone: Vec::new(), court: Vec::new(), cover: Cover::default(), bank: None, size }
    }

    /// The ground under a wheel at `p` on `terrain`, as `wet` as it is (0 dry, 1 soaked).
    pub fn under(&self, p: P, terrain: &Heightfield, wet: f32) -> Under {
        let s = self.at(p);
        let above = s.lift + relief(s, p) + if s.road > 1 { self.hump(p) } else { 0.0 };
        let on = |surface: Surface, ground, above, depth| Under { ground, above, surface, grip: surface.grip(wet), drag: surface.drag(), depth };
        let ground = terrain.height_at(p[0], p[1]);
        if !matches!(s.surface, Surface::Grass | Surface::Dirt | Surface::Water) || s.lift > 0.0 {
            return on(s.surface, ground, above, 0.0);
        }
        // Off the paving, on the ground as it is drawn: big flat triangles, and the lake's banks.
        match self.bank.as_ref().and_then(|b| b.at(terrain, p).map(|(y, depth)| (y.max(b.level - SHELF), depth))) {
            Some((y, depth)) if depth > 0.0 => Under { surface: Surface::Water, ..on(Surface::Dirt, y, 0.0, depth) },
            Some((y, _)) => on(if s.surface == Surface::Water { Surface::Dirt } else { s.surface }, y, above, 0.0),
            None => on(s.surface, ground, above + terrain.drawn_at(p[0], p[1]) - ground, 0.0),
        }
    }

    /// The lake's drawn bed at `p` and how deep the water is there, if feet at `p` are in the lake.
    pub fn bed(&self, p: P, terrain: &Heightfield) -> Option<(f32, f32)> {
        if self.at(p).surface != Surface::Water {
            return None;
        }
        self.bank.as_ref()?.at(terrain, p)
    }

    /// How high a speed breaker stands at `p`; 0 off them.
    fn hump(&self, p: P) -> f32 {
        const FAR: f32 = 8.0; // no hump reaches further than half its road
        let from = self.humps.partition_point(|h| h.at[0] < p[0] - FAR);
        self.humps[from..].iter().take_while(|h| h.at[0] <= p[0] + FAR).fold(0.0, |most: f32, h| {
            let d = [p[0] - h.at[0], p[1] - h.at[1]];
            let (along, across) = (d[0] * h.way[0] + d[1] * h.way[1], d[0] * h.way[1] - d[1] * h.way[0]);
            if across.abs() < h.half { most.max(Hump::rise(along)) } else { most }
        })
    }

    pub fn at(&self, p: P) -> Spot {
        let spot = |surface, lift| Spot { surface, lift, road: 0 };
        if self.wood.iter().any(|&([a, b], half)| to_segment(p, a, b) < half) {
            return spot(Surface::Wood, 0.0);
        }
        let (laid, lift) = self.paving.at(p);
        match laid {
            Laid::Road(road) => return Spot { surface: Surface::Asphalt, lift, road },
            Laid::Path => return spot(Surface::Paving, lift),
            _ => {}
        }
        if self.stone.iter().any(|&(c, r)| (p[0] - c[0]).hypot(p[1] - c[1]) < r) || (self.court.len() >= 3 && shape::contains(&self.court, p)) {
            return spot(Surface::Stone, lift);
        }
        if laid == Laid::Shoulder {
            return spot(Surface::Dirt, lift);
        }
        let b = self.lake_box;
        if p[0] > b[0] && p[1] > b[1] && p[0] < b[2] && p[1] < b[3] && shape::contains(&self.lake, p) {
            return spot(Surface::Water, 0.0);
        }
        spot(if self.cover.green(p[0] / self.size[0], p[1] / self.size[1]) { Surface::Grass } else { Surface::Dirt }, 0.0)
    }
}

/// The small ups and downs of each material, metres: main roads smooth, lanes patched and worn, dirt loose.
fn relief(s: Spot, p: P) -> f32 {
    let rough = |size: f32, height: f32, seed: i32| height * (noise(p[0] / size, p[1] / size, 1 << 16, seed) - 0.5);
    match (s.surface, s.road) {
        (Surface::Asphalt, 0 | 1) => rough(4.0, 0.012, 801) + rough(0.8, 0.003, 802),
        (Surface::Asphalt, 2) => rough(4.0, 0.018, 801) + rough(0.8, 0.007, 802),
        (Surface::Asphalt, _) => rough(3.0, 0.026, 801) + rough(0.8, 0.012, 802),
        (Surface::Paving, _) => rough(1.0, 0.012, 803),
        (Surface::Stone, _) => rough(0.6, 0.016, 803),
        (Surface::Wood, _) => rough(0.3, 0.012, 804),
        (Surface::Dirt, _) => rough(3.0, 0.05, 805) + rough(0.7, 0.03, 806),
        (Surface::Grass, _) => rough(3.0, 0.06, 805) + rough(0.9, 0.035, 806),
        (Surface::Water | Surface::Air, _) => 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn town() -> Land {
        // A main road running east at z = 100, a lane running south off it at x = 200, and a pond.
        let roads = vec![(1u8, vec![[0.0, 100.0], [400.0, 100.0]]), (3, vec![[200.0, 100.0], [200.0, 300.0]])];
        let mut land = Land::new(&roads, vec![[300.0, 200.0], [380.0, 200.0], [380.0, 280.0], [300.0, 280.0]], [400.0, 400.0], |_| true);
        land.wood.push(([[290.0, 240.0], [320.0, 240.0]], 1.0));
        land.stone.push(([50.0, 300.0], 12.0));
        land
    }

    #[test]
    fn each_place_has_its_material() {
        let l = town();
        let at = |x, z| l.at([x, z]);
        assert_eq!((at(100.0, 100.0).surface, at(100.0, 100.0).road), (Surface::Asphalt, 1));
        assert_eq!((at(200.0, 250.0).surface, at(200.0, 250.0).road), (Surface::Asphalt, 3));
        assert_eq!(at(100.0, 105.5).surface, Surface::Paving);
        assert_eq!(at(203.5, 250.0).surface, Surface::Dirt);
        assert_eq!(at(120.0, 200.0).surface, Surface::Grass);
        assert_eq!(at(350.0, 250.0).surface, Surface::Water);
        assert_eq!(at(310.0, 240.0).surface, Surface::Wood, "the jetty, over the water");
        assert_eq!(at(52.0, 305.0).surface, Surface::Stone);
        assert!(at(100.0, 105.5).lift > at(100.0, 100.0).lift, "the footpath stands above the road");
    }

    #[test]
    fn the_lake_deepens_from_its_drawn_edge_and_wheels_keep_to_a_shelf() {
        let ground = Heightfield::new(40, 40, 400.0, 400.0, vec![10.0; 1600]);
        let mut l = town();
        l.bank = Some(Bank::new(&ground, &[[300.0, 200.0], [380.0, 200.0], [380.0, 280.0], [300.0, 280.0]], 9.5));
        let at = |x: f32| l.under([x, 225.0], &ground, 0.0);
        assert_eq!((at(250.0).depth, at(250.0).surface), (0.0, Surface::Grass));
        assert!(at(350.0).depth > 3.9 && at(350.0).surface == Surface::Water && (at(350.0).ground - 9.2).abs() < 1e-3);
        let depths: Vec<f32> = (0..60).map(|k| at(285.0 + k as f32 * 0.5).depth).collect();
        // Dry to the outline at 300, then as steep as it is drawn: the bed is out of sight half a metre on.
        assert!(depths[..=30].iter().all(|&d| d == 0.0) && depths[32..].iter().all(|&d| d > 3.9), "{depths:?}");
    }

    #[test]
    fn the_waters_edge_follows_an_outline_that_misses_the_grid() {
        // 50 m cells drawn in 8.3 m parts, and shores that run between them: the bank's points are moved onto each.
        let ground = Heightfield::new(20, 20, 1000.0, 1000.0, vec![1.0; 400]);
        for shore in [97.0, 100.0, 103.0, 107.0, 111.0] {
            let b = Bank::new(&ground, &[[shore, 10.0], [990.0, 10.0], [990.0, 990.0], [shore, 990.0]], 0.0);
            let depth = |x: f32| b.at(&ground, [x, 503.0]).map_or(0.0, |(_, d)| d);
            assert!(depth(shore - 0.5) == 0.0 && depth(shore + 1.5) > 0.3, "{shore}: {} {}", depth(shore - 0.5), depth(shore + 1.5));
        }
    }

    #[test]
    fn green_pixels_are_grass_and_the_rest_dirt() {
        let mut l = Land::new(&[], Vec::new(), [20.0, 10.0], |_| true);
        l.cover = Cover::new(&[60, 90, 50, 255, 140, 128, 110, 255], 2, 1);
        assert_eq!((l.at([5.0, 5.0]).surface, l.at([15.0, 5.0]).surface), (Surface::Grass, Surface::Dirt));
    }

    #[test]
    fn wet_ground_grips_less_everywhere() {
        for s in [Surface::Asphalt, Surface::Paving, Surface::Dirt, Surface::Grass, Surface::Wood, Surface::Stone] {
            assert!(s.grip(1.0) < s.grip(0.0) * 0.8, "{s:?}");
        }
    }

    #[test]
    fn speed_breakers_lie_across_lanes_clear_of_junctions_and_are_felt() {
        let roads: Vec<(u8, Vec<P>)> = (0..12).map(|k| (2, (0..40).map(|i| [i as f32 * 20.0, k as f32 * 100.0]).collect())).chain([(1, vec![[210.0, -50.0], [210.0, 1300.0]])]).collect();
        let land = Land::new(&roads, Vec::new(), [2000.0, 2000.0], |_| true);
        assert!(land.humps.len() > 2 && land.humps == Land::new(&roads, Vec::new(), [2000.0, 2000.0], |_| true).humps, "{}", land.humps.len());
        let flat = Heightfield::new(2, 2, 2000.0, 2000.0, vec![0.0; 4]);
        for h in &land.humps {
            assert!((h.at[0] - 210.0).abs() > 10.0, "on the crossing: {h:?}");
            let up = |along: f32| land.under([h.at[0] + h.way[0] * along, h.at[1] + h.way[1] * along], &flat, 0.0).above;
            assert!(up(0.0) - up(2.0) > 0.04, "{} {}", up(0.0), up(2.0));
        }
    }
}
