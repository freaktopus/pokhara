//! A city's ground: a regular grid of elevations, queried with bilinear filtering.

use std::collections::HashSet;

/// Elevations in metres on a grid that spans `size_x` by `size_z` metres, row by row from the north-west corner.
/// Sample (i, j) sits at the centre of its cell, the way the pipeline's PNGs are written.
#[derive(Clone, Debug)]
pub struct Heightfield {
    pub columns: usize,
    pub rows: usize,
    pub size_x: f32,
    pub size_z: f32,
    pub metres: Vec<f32>,
}

impl Heightfield {
    /// Panics if `metres` doesn't hold `columns * rows` samples or the grid is smaller than 2 × 2: the data comes
    /// from our own pipeline, so a mismatch is a bug, not bad input.
    pub fn new(columns: usize, rows: usize, size_x: f32, size_z: f32, metres: Vec<f32>) -> Self {
        assert!(columns >= 2 && rows >= 2, "a heightfield needs at least 2 × 2 samples");
        assert_eq!(metres.len(), columns * rows, "heightfield size and sample count disagree");
        Self { columns, rows, size_x, size_z, metres }
    }

    pub fn cell_x(&self) -> f32 {
        self.size_x / self.columns as f32
    }

    pub fn cell_z(&self) -> f32 {
        self.size_z / self.rows as f32
    }

    /// The sample at column `i`, row `j`, clamped to the grid.
    pub fn sample(&self, i: isize, j: isize) -> f32 {
        let i = i.clamp(0, self.columns as isize - 1) as usize;
        let j = j.clamp(0, self.rows as isize - 1) as usize;
        self.metres[j * self.columns + i]
    }

    /// The ground's elevation at (x, z), bilinear between samples and flat beyond the edges.
    pub fn height_at(&self, x: f32, z: f32) -> f32 {
        let fx = (x / self.cell_x() - 0.5).clamp(0.0, self.columns as f32 - 1.0);
        let fz = (z / self.cell_z() - 0.5).clamp(0.0, self.rows as f32 - 1.0);
        let (i, j) = (fx.floor() as isize, fz.floor() as isize);
        let (tx, tz) = (fx - i as f32, fz - j as f32);
        let top = self.sample(i, j) * (1.0 - tx) + self.sample(i + 1, j) * tx;
        let bottom = self.sample(i, j + 1) * (1.0 - tx) + self.sample(i + 1, j + 1) * tx;
        top * (1.0 - tz) + bottom * tz
    }

    /// The ground's elevation at (x, z) as the game's terrain mesh draws it: each cell two flat triangles, split
    /// from sample (i + 1, j) to (i, j + 1) (world.rs `spawn_terrain`), and flat beyond the edges.
    pub fn drawn_at(&self, x: f32, z: f32) -> f32 {
        let fx = (x / self.cell_x() - 0.5).clamp(0.0, self.columns as f32 - 1.0);
        let fz = (z / self.cell_z() - 0.5).clamp(0.0, self.rows as f32 - 1.0);
        let (i, j) = ((fx.floor() as isize).min(self.columns as isize - 2), (fz.floor() as isize).min(self.rows as isize - 2));
        let (tx, tz) = (fx - i as f32, fz - j as f32);
        let (a, b, c, d) = (self.sample(i, j), self.sample(i + 1, j), self.sample(i, j + 1), self.sample(i + 1, j + 1));
        if tx + tz <= 1.0 { a + (b - a) * tx + (c - a) * tz } else { d + (c - d) * (1.0 - tx) + (b - d) * (1.0 - tz) }
    }

    /// Where a foot stands at (x, z) on something `lift` above the ground: never under the ground as it is drawn.
    pub fn stand_at(&self, x: f32, z: f32, lift: f32) -> f32 {
        (self.height_at(x, z) + lift).max(self.drawn_at(x, z))
    }

    /// The ground's slope at (x, z) as rise per metre along x and along z (central differences over one cell).
    pub fn slope_at(&self, x: f32, z: f32) -> (f32, f32) {
        let (dx, dz) = (self.cell_x(), self.cell_z());
        let sx = (self.height_at(x + dx, z) - self.height_at(x - dx, z)) / (2.0 * dx);
        let sz = (self.height_at(x, z + dz) - self.height_at(x, z - dz)) / (2.0 * dz);
        (sx, sz)
    }

    /// Keep the coarse, peak-preserving skyline under the finer city. Each city
    /// sample caps all four corners of its skyline cell, including on steep banks.
    /// `corner` is the skyline's north-west corner in city metres.
    pub fn underlay(&mut self, city: &Self, corner: [f32; 2]) {
        let (dx, dz) = (self.cell_x(), self.cell_z());
        for j in 0..city.rows {
            let z = (((j as f32 + 0.5) * city.cell_z() - corner[1]) / dz - 0.5).floor() as isize;
            for i in 0..city.columns {
                let x = (((i as f32 + 0.5) * city.cell_x() - corner[0]) / dx - 0.5).floor() as isize;
                for row in z.max(0)..=(z + 1).min(self.rows as isize - 1) {
                    for col in x.max(0)..=(x + 1).min(self.columns as isize - 1) {
                        let h = &mut self.metres[row as usize * self.columns + col as usize];
                        *h = h.min(city.metres[j * city.columns + i]);
                    }
                }
            }
        }
    }

    /// The lowest and highest elevations, for colouring the ground by height.
    pub fn range(&self) -> (f32, f32) {
        self.metres.iter().fold((f32::MAX, f32::MIN), |(lo, hi), &m| (lo.min(m), hi.max(m)))
    }
}

/// Which lines between neighbouring samples an outline crosses, each named by its west or north sample.
#[derive(Default)]
pub struct Cuts {
    along_x: HashSet<(i32, i32)>,
    along_z: HashSet<(i32, i32)>,
}

impl Cuts {
    /// Whether the outline crosses the north, south, west and east edges of cell (i, j), whose north-west corner is
    /// sample (i, j).
    pub fn cell(&self, i: i32, j: i32) -> [bool; 4] {
        [self.along_x.contains(&(i, j)), self.along_x.contains(&(i, j + 1)), self.along_z.contains(&(i, j)), self.along_z.contains(&(i + 1, j))]
    }
}

impl Heightfield {
    /// How far under a lake's surface the ground sample at `p` is drawn, for the lake's outline `ring`: well under, but
    /// only just right by the outline (higher, it stood out as a square of land). None on land.
    pub fn sunk(&self, ring: &[[f32; 2]], p: [f32; 2]) -> Option<f32> {
        let by_the_edge = || {
            let reach = self.cell_x().max(self.cell_z()) / 12.0; // half a part of the finer bank (world.rs `spawn_terrain`)
            (0..ring.len()).any(|k| crate::people::to_segment(p, ring[k], ring[(k + 1) % ring.len()]) < reach)
        };
        crate::shape::contains(ring, p).then(|| if by_the_edge() { 0.05 } else { 4.0 })
    }

    pub fn cuts(&self, ring: &[[f32; 2]]) -> Cuts {
        let mut out = Cuts::default();
        let at = |p: [f32; 2]| [p[0] / self.cell_x() - 0.5, p[1] / self.cell_z() - 0.5];
        for k in 0..ring.len() {
            let (a, b) = (at(ring[k]), at(ring[(k + 1) % ring.len()]));
            for (axis, set) in [(1, &mut out.along_x), (0, &mut out.along_z)] {
                let (lo, hi) = (a[axis].min(b[axis]), a[axis].max(b[axis]));
                let mut line = lo.floor() as i32 + 1;
                while line as f32 <= hi {
                    let t = (line as f32 - a[axis]) / (b[axis] - a[axis]);
                    let cross = (a[1 - axis] + (b[1 - axis] - a[1 - axis]) * t).floor() as i32;
                    set.insert(if axis == 1 { (cross, line) } else { (line, cross) });
                    line += 1;
                }
            }
        }
        out
    }

    /// Lifts the samples round every cell the outline runs through to `top` at least, so that no ground beside a lake
    /// lies under its water.
    pub fn raise_bank(&mut self, ring: &[[f32; 2]], top: f32) {
        let cuts = self.cuts(ring);
        for j in 0..self.rows - 1 {
            for i in 0..self.columns - 1 {
                if cuts.cell(i as i32, j as i32).contains(&true) {
                    for k in [j * self.columns + i, j * self.columns + i + 1, (j + 1) * self.columns + i, (j + 1) * self.columns + i + 1] {
                        self.metres[k] = self.metres[k].max(top);
                    }
                }
            }
        }
    }
}

/// Height on a subdivided lake bank. The mapped waterline wins in the shallows.
/// Where the DEM and shoreline disagree by tens of metres, ease back to the
/// coarse slope instead of pulling one fine triangle into a vertical cliff.
pub fn bank_height(y: f32, bed: f32, wet: bool, corners: [f32; 4], u: f32, v: f32) -> f32 {
    let [nw, ne, sw, se] = corners;
    let top = nw + u * (ne - nw);
    let bottom = sw + u * (se - sw);
    let coarse = top + v * (bottom - top);
    let fine = if wet { y.min(bed) } else { y };
    let steep = ((y - bed - 8.0) / 14.0).clamp(0.0, 1.0);
    fine + steep * (coarse - fine)
}

#[cfg(test)]
mod tests {
    use super::*;

    // A 2 × 2 grid, 10 m cells: samples sit at (5, 5), (15, 5), (5, 15), (15, 15).
    fn ramp() -> Heightfield {
        Heightfield::new(2, 2, 20.0, 20.0, vec![100.0, 110.0, 100.0, 110.0])
    }

    #[test]
    fn ground_along_a_shore_is_never_under_its_water() {
        // A lake across a 6 × 6 grid of 10 m cells whose bed and east bank lie under its level.
        let mut f = Heightfield::new(6, 6, 60.0, 60.0, (0..36).map(|k| if k % 6 < 4 { 98.0 } else { 99.0 }).collect());
        let ring = [[12.0, 11.0], [44.0, 14.0], [41.0, 47.0], [13.0, 42.0]];
        assert_eq!(f.cuts(&ring).cell(1, 1), [false; 4], "wholly under water");
        f.raise_bank(&ring, 100.3);
        for k in 0..4 {
            let (a, b) = (ring[k], ring[(k + 1) % 4]);
            for t in 0..=20 {
                let t = t as f32 / 20.0;
                assert!(f.height_at(a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t) >= 100.299);
            }
        }
        assert_eq!(f.sample(5, 0), 99.0, "far ground stays");
    }

    #[test]
    fn shore_keeps_shallows_clear_without_a_wall_on_the_steep_bank() {
        let bank = [795.0, 855.0, 795.0, 855.0];
        assert_eq!(bank_height(801.0, 795.0, true, bank, 0.1, 0.2), 795.0);
        assert_eq!(bank_height(825.0, 795.0, true, bank, 0.5, 0.2), 825.0);
        // The shared edge has the same height when the neighbour runs in reverse.
        let other = [855.0, 795.0, 865.0, 795.0];
        assert_eq!(bank_height(820.0, 795.0, false, bank, 0.25, 1.0), bank_height(820.0, 795.0, false, other, 0.75, 0.0));
    }

    #[test]
    fn coarse_peaks_never_bury_the_city_but_survive_outside_it() {
        let mut sky = Heightfield::new(7, 7, 70.0, 70.0, vec![400.0; 49]);
        sky.underlay(&ramp(), [-25.0, -25.0]);
        assert_eq!(sky.sample(0, 0), 400.0);
        assert_eq!(sky.sample(6, 6), 400.0);
        for z in 5..=15 {
            for x in 5..=15 {
                assert!(sky.height_at(25.0 + x as f32, 25.0 + z as f32) <= ramp().height_at(x as f32, z as f32));
            }
        }
    }

    #[test]
    fn height_is_exact_on_samples_and_bilinear_between() {
        let f = ramp();
        assert_eq!(f.height_at(5.0, 5.0), 100.0);
        assert_eq!(f.height_at(15.0, 15.0), 110.0);
        assert!((f.height_at(10.0, 10.0) - 105.0).abs() < 1e-4);
    }

    #[test]
    fn drawn_ground_is_two_flat_triangles_per_cell() {
        // One raised corner, (15, 15): the triangle split runs from (15, 5) to (5, 15), so the raised corner's
        // triangle is the only one that rises, and the cell's middle lies on the split, level with the others.
        let f = Heightfield::new(2, 2, 20.0, 20.0, vec![100.0, 100.0, 100.0, 104.0]);
        assert_eq!(f.drawn_at(10.0, 10.0), 100.0);
        assert_eq!(f.drawn_at(7.0, 7.0), 100.0);
        assert!((f.drawn_at(13.0, 13.0) - 102.4).abs() < 1e-4);
        assert_eq!(f.drawn_at(15.0, 15.0), 104.0);
        for p in [7.0, 10.0, 13.0, 15.0] {
            assert!(f.stand_at(p, p, 0.0) >= f.drawn_at(p, p) && f.stand_at(p, p, 9.0) == f.height_at(p, p) + 9.0, "feet on the ground, not in it");
        }
        assert!((f.height_at(10.0, 10.0) - 101.0).abs() < 1e-4, "where bilinear filtering differs");
    }

    #[test]
    fn height_is_flat_beyond_the_edges() {
        let f = ramp();
        assert_eq!(f.height_at(-50.0, 5.0), 100.0);
        assert_eq!(f.height_at(500.0, 5.0), 110.0);
    }

    #[test]
    fn slope_points_uphill() {
        let (sx, sz) = ramp().slope_at(10.0, 10.0);
        assert!(sx > 0.0, "rises to the east");
        assert!(sz.abs() < 1e-4, "level north to south");
    }

    #[test]
    #[should_panic]
    fn rejects_a_mismatched_grid() {
        Heightfield::new(3, 3, 1.0, 1.0, vec![0.0; 4]);
    }
}
