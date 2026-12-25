//! The city cut into square tiles on the ground, so what the player is near can be built in detail and the rest
//! drawn simply (engine/game/src/city.rs): which tile a point is in, how far a tile is, which tiles to build, and
//! which stretches of a road belong to a tile.

use std::ops::Range;

use crate::shape::P;

/// The tile of side `size` holding `p`, as (column, row) counted from the origin.
pub fn key(p: P, size: f32) -> (i32, i32) {
    ((p[0] / size).floor() as i32, (p[1] / size).floor() as i32)
}

/// How far `p` is from the nearest point of tile `k` (0 inside it).
pub fn distance(p: P, k: (i32, i32), size: f32) -> f32 {
    let (x0, z0) = (k.0 as f32 * size, k.1 as f32 * size);
    let dx = (x0 - p[0]).max(p[0] - x0 - size).max(0.0);
    let dz = (z0 - p[1]).max(p[1] - z0 - size).max(0.0);
    dx.hypot(dz)
}

/// How far across the ground a reach of `r` metres goes from `altitude` metres up (0 once it's higher than `r`):
/// detail fades by distance from the eye, so from a plane less of the city is near.
pub fn ground_reach(r: f32, altitude: f32) -> f32 {
    (r * r - altitude.max(0.0).powi(2)).max(0.0).sqrt()
}

/// Every tile of side `size` that comes within `reach` of `p`.
pub fn around(p: P, size: f32, reach: f32) -> impl Iterator<Item = (i32, i32)> {
    let (lo, hi) = (key([p[0] - reach, p[1] - reach], size), key([p[0] + reach, p[1] + reach], size));
    (lo.0..=hi.0).flat_map(move |i| (lo.1..=hi.1).map(move |j| (i, j))).filter(move |&k| distance(p, k, size) < reach)
}

/// The stretches of the polyline `pts` that belong to tile `k`: runs of points whose segments have their middle
/// in it, so every segment belongs to exactly one tile and neighbouring tiles share the points where they meet.
pub fn runs(pts: &[P], size: f32, k: (i32, i32)) -> impl Iterator<Item = Range<usize>> + '_ {
    let owned = move |s: usize| key([(pts[s][0] + pts[s + 1][0]) / 2.0, (pts[s][1] + pts[s + 1][1]) / 2.0], size) == k;
    let n = pts.len().saturating_sub(1); // segments
    let mut s = 0;
    std::iter::from_fn(move || {
        while s < n && !owned(s) {
            s += 1;
        }
        if s >= n {
            return None;
        }
        let start = s;
        while s < n && owned(s) {
            s += 1;
        }
        Some(start..s + 1) // points start..=s
    })
}

/// A counter-clockwise outline moved `d` metres inward, each corner along its bisector (at most `3 d`, so sharp
/// corners don't fly off).
pub fn inset(ring: &[P], d: f32) -> Vec<P> {
    let n = ring.len();
    (0..n)
        .map(|i| {
            let (a, b, c) = (ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]);
            // Outward is to the right of each edge, so inward is to its left: (-dz, dx).
            let left = |p: P, q: P| {
                let (dx, dz) = (q[0] - p[0], q[1] - p[1]);
                let l = dx.hypot(dz).max(1e-6);
                [-dz / l, dx / l]
            };
            let (n1, n2) = (left(a, b), left(b, c));
            let m = [n1[0] + n2[0], n1[1] + n2[1]];
            let cos = (m[0] * n1[0] + m[1] * n1[1]).max(1e-3); // |m| cos(half the turn)
            let s = (d / cos).min(3.0 * d / m[0].hypot(m[1]).max(1e-3));
            [b[0] + m[0] * s, b[1] + m[1] * s]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shape::{area, contains};

    #[test]
    fn keys_and_distances() {
        assert_eq!(key([10.0, -10.0], 400.0), (0, -1));
        assert_eq!(distance([10.0, 10.0], (0, 0), 400.0), 0.0);
        assert!((distance([-30.0, 200.0], (0, 0), 400.0) - 30.0).abs() < 1e-4);
        assert!((distance([430.0, 440.0], (0, 0), 400.0) - 50.0).abs() < 1e-4); // the corner, 30 and 40 off
    }

    #[test]
    fn reach_shrinks_with_altitude() {
        assert_eq!(ground_reach(700.0, 0.0), 700.0);
        assert!((ground_reach(500.0, 300.0) - 400.0).abs() < 1e-3);
        assert_eq!(ground_reach(500.0, 800.0), 0.0);
    }

    #[test]
    fn around_finds_the_tiles_in_reach() {
        let near: Vec<_> = around([200.0, 200.0], 400.0, 150.0).collect();
        assert_eq!(near, vec![(0, 0)]); // the middle of a tile, 200 m from its edges
        let corner: Vec<_> = around([10.0, 10.0], 400.0, 50.0).collect();
        assert_eq!(corner.len(), 4); // near a corner: the four tiles meeting there
        assert_eq!(around([0.0, 0.0], 400.0, 0.0).count(), 0);
    }

    #[test]
    fn every_segment_belongs_to_one_tile_and_runs_share_their_ends() {
        let line: Vec<P> = (0..=20).map(|k| [k as f32 * 50.0 - 30.0, 100.0]).collect(); // from x -30 to 970
        let mut segments = 0;
        for k in [(-1, 0), (0, 0), (1, 0), (2, 0)] {
            for r in runs(&line, 400.0, k) {
                segments += r.len() - 1;
                for s in r.start..r.end - 1 {
                    assert_eq!(key([(line[s][0] + line[s + 1][0]) / 2.0, 100.0], 400.0), k);
                }
            }
        }
        assert_eq!(segments, 20);
        let first: Vec<_> = runs(&line, 400.0, (0, 0)).collect();
        let second: Vec<_> = runs(&line, 400.0, (1, 0)).collect();
        assert_eq!(first[0].end - 1, second[0].start, "neighbouring runs meet at a shared point");
    }

    #[test]
    fn a_road_leaving_and_coming_back_makes_two_runs() {
        let line: Vec<P> = vec![[10.0, 10.0], [100.0, 10.0], [500.0, 10.0], [600.0, 10.0], [300.0, 50.0], [200.0, 50.0]];
        let r: Vec<_> = runs(&line, 400.0, (0, 0)).collect();
        assert_eq!(r, vec![0..3, 4..6]);
    }

    #[test]
    fn inset_shrinks_inside_the_outline() {
        let square = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        let l = [[0.0, 0.0], [12.0, 0.0], [12.0, 5.0], [5.0, 5.0], [5.0, 14.0], [0.0, 14.0]];
        for ring in [square.to_vec(), l.to_vec()] {
            assert!(area(&ring) > 0.0, "counter-clockwise in (x, z)");
            let small = inset(&ring, 0.3);
            assert!(area(&small) < area(&ring) && area(&small) > area(&ring) * 0.8);
            for p in &small {
                assert!(contains(&ring, *p));
            }
        }
        let s = inset(&square, 0.5);
        assert!((s[0][0] - 0.5).abs() < 1e-4 && (s[0][1] - 0.5).abs() < 1e-4);
    }
}
