//! Flat shapes on the ground plane, as (x, z) pairs: building outlines and the lake.

pub type P = [f32; 2];

fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1]]
}

fn cross(a: P, b: P) -> f32 {
    a[0] * b[1] - a[1] * b[0]
}

/// Signed area of a closed outline (the last point joins the first): positive when it runs counter-clockwise
/// in (x, z).
pub fn area(ring: &[P]) -> f32 {
    (0..ring.len()).map(|i| cross(ring[i], ring[(i + 1) % ring.len()])).sum::<f32>() / 2.0
}

/// Whether `p` lies inside or on the triangle `a b c`, whichever way it winds.
pub fn in_triangle(p: P, a: P, b: P, c: P) -> bool {
    let (d1, d2, d3) = (cross(sub(b, a), sub(p, a)), cross(sub(c, b), sub(p, b)), cross(sub(a, c), sub(p, c)));
    !((d1 < 0.0 || d2 < 0.0 || d3 < 0.0) && (d1 > 0.0 || d2 > 0.0 || d3 > 0.0))
}

/// Splits a simple outline of either winding into triangles (indices into `ring`) by ear clipping. A
/// self-touching outline stops early and keeps the triangles found so far. Quadratic or worse: thin long rings
/// out before calling.
pub fn triangulate(ring: &[P]) -> Vec<[usize; 3]> {
    let sign = area(ring).signum();
    let mut left: Vec<usize> = (0..ring.len()).collect();
    let mut out = Vec::with_capacity(ring.len().saturating_sub(2));
    while left.len() > 3 {
        let m = left.len();
        let ear = (0..m).find(|&k| {
            let (a, b, c) = (left[(k + m - 1) % m], left[k], left[(k + 1) % m]);
            cross(sub(ring[b], ring[a]), sub(ring[c], ring[b])) * sign >= 0.0
                && !left.iter().any(|&p| p != a && p != b && p != c && in_triangle(ring[p], ring[a], ring[b], ring[c]))
        });
        let Some(k) = ear else { break };
        out.push([left[(k + m - 1) % m], left[k], left[(k + 1) % m]]);
        left.remove(k);
    }
    if left.len() == 3 {
        out.push([left[0], left[1], left[2]]);
    }
    out
}

/// Whether `p` is inside the outline (even-odd rule). The outline's points are anything that turns into (x, z).
pub fn contains<T: Copy + Into<P>>(ring: &[T], p: P) -> bool {
    let mut inside = false;
    let mut j = ring.len() - 1;
    for i in 0..ring.len() {
        let (a, b): (P, P) = (ring[i].into(), ring[j].into());
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
            inside = !inside;
        }
        j = i;
    }
    inside
}

#[cfg(test)]
mod tests {
    use super::*;

    fn covered(ring: &[P]) -> f32 {
        triangulate(ring).iter().map(|t| area(&[ring[t[0]], ring[t[1]], ring[t[2]]]).abs()).sum()
    }

    #[test]
    fn area_is_signed_by_winding() {
        let square = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        assert_eq!(area(&square), 100.0);
        let mut back = square;
        back.reverse();
        assert_eq!(area(&back), -100.0);
    }

    #[test]
    fn concave_outlines_triangulate_exactly() {
        // An L-shaped house, both windings: n - 2 triangles covering exactly its area.
        let l = [[0.0, 0.0], [12.0, 0.0], [12.0, 5.0], [5.0, 5.0], [5.0, 14.0], [0.0, 14.0]];
        for ring in [l.to_vec(), l.iter().rev().copied().collect()] {
            assert_eq!(triangulate(&ring).len(), 4);
            assert!((covered(&ring) - area(&ring).abs()).abs() < 1e-3);
        }
    }

    #[test]
    fn collinear_points_still_close_the_outline() {
        let ring = [[0.0, 0.0], [5.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        assert!((covered(&ring) - 100.0).abs() < 1e-3);
    }

    #[test]
    fn contains_tells_inside_from_the_notch() {
        let l = [[0.0, 0.0], [12.0, 0.0], [12.0, 5.0], [5.0, 5.0], [5.0, 14.0], [0.0, 14.0]];
        assert!(contains(&l, [2.0, 10.0]));
        assert!(!contains(&l, [9.0, 10.0])); // in the notch of the L
        assert!(!contains(&l, [-1.0, 1.0]));
    }
}
