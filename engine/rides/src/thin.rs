//! The same model with fewer triangles, for farther off: edges collapse onto one of their ends, those that change its
//! shape least first (quadric error, after Garland and Heckbert 1997), a few thousand at a time. Its outline and its
//! big parts last longest.

use bevy::math::{DVec3, Vec3};

use super::forge::Forge;
use super::paint::Cell;

/// The squared distances to a set of planes, weighted, as one symmetric form.
#[derive(Clone, Copy, Default)]
struct Quadric([f64; 10]);

impl Quadric {
    fn plane(n: DVec3, at: DVec3, w: f64) -> Self {
        let d = -n.dot(at);
        Quadric([n.x * n.x, n.x * n.y, n.x * n.z, n.x * d, n.y * n.y, n.y * n.z, n.y * d, n.z * n.z, n.z * d, d * d].map(|k| k * w))
    }
    fn add(&mut self, o: &Quadric) {
        self.0.iter_mut().zip(o.0).for_each(|(a, b)| *a += b);
    }
    fn at(&self, p: DVec3) -> f64 {
        let q = &self.0;
        let (x, y, z) = (p.x, p.y, p.z);
        x * (q[0] * x + 2.0 * (q[1] * y + q[2] * z + q[3])) + y * (q[4] * y + 2.0 * (q[5] * z + q[6])) + z * (q[7] * z + 2.0 * q[8]) + q[9]
    }
}

/// How much a sheet's edge and a border between two finishes hold their place, against the surface.
const HEM: f64 = 0.6;

fn normal([a, b, c]: [DVec3; 3]) -> DVec3 {
    (b - a).cross(c - a)
}

/// `f` cut down to about each of `targets` triangles, which go down.
pub fn thin(f: &Forge, targets: &[usize]) -> Vec<Forge> {
    let mut made = f.clone(); // gains vertices as corners move
    // Vertices in one place are one point.
    let mut order: Vec<u32> = (0..f.pos.len() as u32).collect();
    let keys: Vec<[i32; 3]> = f.pos.iter().map(|p| (Vec3::from(*p) * 10_000.0).round().as_ivec3().to_array()).collect();
    order.sort_unstable_by_key(|&v| keys[v as usize]);
    let (mut point, mut pts) = (vec![0u32; f.pos.len()], Vec::<DVec3>::new());
    for (k, &v) in order.iter().enumerate() {
        if k == 0 || keys[v as usize] != keys[order[k - 1] as usize] {
            pts.push(Vec3::from(f.pos[v as usize]).as_dvec3());
        }
        point[v as usize] = pts.len() as u32 - 1;
    }
    let ends = |t: &[u32; 3], point: &[u32]| t.map(|v| point[v as usize]);
    let mut tris: Vec<[u32; 3]> = f.idx.as_chunks::<3>().0.to_vec();
    tris.retain(|t| normal(ends(t, &point).map(|p| pts[p as usize])).length_squared() > 1e-18);

    let mut errors = vec![Quadric::default(); pts.len()];
    let mut hems: Vec<([u32; 2], u32)> = Vec::with_capacity(tris.len() * 3);
    for (i, t) in tris.iter().enumerate() {
        let g = ends(t, &point);
        let n = normal(g.map(|p| pts[p as usize]));
        let q = Quadric::plane(n.normalize(), pts[g[0] as usize], n.length() / 6.0);
        for k in 0..3 {
            errors[g[k] as usize].add(&q);
            let (a, b) = (g[k], g[(k + 1) % 3]);
            hems.push(([a.min(b), a.max(b)], i as u32));
        }
    }
    hems.sort_unstable();
    let cell = |t: u32| Cell::at(f.uv[tris[t as usize][0] as usize]);
    for same in hems.chunk_by(|x, y| x.0 == y.0) {
        if same.len() == 1 || same[1..].iter().any(|s| cell(s.1) != cell(same[0].1)) {
            let [a, b] = same[0].0.map(|p| pts[p as usize]);
            for s in same {
                let n = normal(ends(&tris[s.1 as usize], &point).map(|p| pts[p as usize]));
                let q = Quadric::plane((b - a).cross(n).normalize_or_zero(), a, a.distance_squared(b) * HEM);
                same[0].0.iter().for_each(|&p| errors[p as usize].add(&q));
            }
        }
    }

    // Kept between passes, so each only fills them again.
    let (mut first, mut faces): (Vec<u32>, Vec<u32>) = Default::default();
    let mut edges: Vec<(u32, u32, u32)> = Vec::new();
    let mut gone = vec![0u32; pts.len()];
    let mut touched = vec![false; pts.len()];
    let mut to: Vec<u32> = (0..made.pos.len() as u32).collect();
    let mut corners: Vec<(u32, u32)> = Vec::new();
    let mut out = Vec::with_capacity(targets.len());
    for &target in targets {
        while tris.len() > target {
            // The faces round each point.
            first.clear();
            first.resize(pts.len() + 1, 0);
            tris.iter().for_each(|t| ends(t, &point).iter().for_each(|&p| first[p as usize + 1] += 1));
            (1..first.len()).for_each(|k| first[k] += first[k - 1]);
            faces.clear();
            faces.resize(tris.len() * 3, 0);
            for (i, t) in tris.iter().enumerate().rev() {
                for p in ends(t, &point) {
                    first[p as usize + 1] -= 1;
                    faces[first[p as usize + 1] as usize] = i as u32;
                }
            }
            // `first[p + 1]` is now where p's faces start and `first[p + 2]` where they end.
            first.push(faces.len() as u32);
            let round = |p: u32| first[p as usize + 1] as usize..first[p as usize + 2] as usize;

            edges.clear();
            for t in &tris {
                let g = ends(t, &point);
                for k in 0..3 {
                    let (a, b) = (g[k], g[(k + 1) % 3]);
                    let (pa, pb) = (pts[a as usize], pts[b as usize]);
                    let mut q = errors[a as usize];
                    q.add(&errors[b as usize]);
                    let (to_a, to_b) = (q.at(pa), q.at(pb));
                    let (from, onto, cost) = if to_a < to_b { (b, a, to_a) } else { (a, b, to_b) };
                    // Between equals the shorter edge goes first.
                    edges.push((((cost.max(0.0) + 1e-10 * pa.distance_squared(pb)) as f32).to_bits(), from, onto));
                }
            }
            // Each collapse takes about two faces; each edge is in the list about twice.
            let goal = ((tris.len() - target) / 2).max(1);
            let limit = {
                let k = (goal * 2).min(edges.len() - 1);
                let (cheap, nth, _) = edges.select_nth_unstable(k);
                let most = nth.0;
                cheap.sort_unstable();
                f32::from_bits(most) * 1.5
            };
            (0..pts.len()).for_each(|p| (gone[p], touched[p]) = (p as u32, false));
            let mut done = 0;
            for &(cost, u, w) in &edges {
                if done >= goal || f32::from_bits(cost) > limit {
                    break;
                }
                if touched[u as usize] || touched[w as usize] {
                    continue;
                }
                let now = |t: &[u32; 3]| ends(t, &point).map(|p| gone[p as usize]);
                // No face may turn over.
                let folds = faces[round(u)].iter().any(|&t| {
                    let g = now(&tris[t as usize]);
                    if g.contains(&w) || g[0] == g[1] || g[1] == g[2] || g[2] == g[0] {
                        return false;
                    }
                    let (was, new) = (normal(g.map(|p| pts[p as usize])), normal(g.map(|p| pts[if p == u { w } else { p } as usize])));
                    new.dot(was) < 0.2 * new.length() * was.length() || new.length_squared() < 1e-18
                });
                if folds {
                    continue;
                }
                // Corners at `u` take the look of `w`'s across the same face, or keep their own.
                corners.clear();
                for &t in &faces[round(u)] {
                    let t = &tris[t as usize];
                    let at = |p: u32| t.iter().copied().find(|&v| point[v as usize] == p);
                    if let (Some(a), Some(b)) = (at(u), at(w)) {
                        corners.push((a, b));
                    }
                }
                for &t in &faces[round(u)] {
                    for v in tris[t as usize] {
                        if point[v as usize] == u && to[v as usize] == v {
                            to[v as usize] = match corners.iter().find(|c| c.0 == v) {
                                Some(c) => c.1,
                                None => {
                                    let v = v as usize;
                                    made.pos.push(pts[w as usize].as_vec3().to_array());
                                    made.nrm.push(made.nrm[v]);
                                    made.uv.push(made.uv[v]);
                                    made.col.push(made.col[v]);
                                    point.push(w);
                                    to.push(to.len() as u32);
                                    to.len() as u32 - 1
                                }
                            };
                        }
                    }
                }
                gone[u as usize] = w;
                let q = errors[u as usize];
                errors[w as usize].add(&q);
                (touched[u as usize], touched[w as usize]) = (true, true);
                done += 1;
            }
            if done == 0 {
                break;
            }
            tris.iter_mut().for_each(|t| *t = t.map(|v| to[v as usize]));
            tris.retain(|t| { let [a, b, c] = ends(t, &point); a != b && b != c && c != a });
        }
        // Two faces back to back are one, for both sides show.
        tris.sort_by_cached_key(|t| { let mut g = ends(t, &point); g.sort_unstable(); g });
        tris.dedup_by_key(|t| { let mut g = ends(t, &point); g.sort_unstable(); g });
        out.push(gather(&made, &tris));
    }
    out
}

/// The faces left, with only the vertices they use.
fn gather(from: &Forge, tris: &[[u32; 3]]) -> Forge {
    let mut f = Forge::new(1.0);
    let mut at = vec![u32::MAX; from.pos.len()];
    for &v in tris.iter().flatten() {
        let v = v as usize;
        if at[v] == u32::MAX {
            at[v] = f.pos.len() as u32;
            f.pos.push(from.pos[v]);
            f.nrm.push(from.nrm[v]);
            f.uv.push(from.uv[v]);
            f.col.push(from.col[v]);
        }
        f.idx.push(at[v]);
    }
    f
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::two::SCOOTER;

    fn size(f: &Forge) -> Vec3 {
        let ends = |k: fn(Vec3, Vec3) -> Vec3| f.pos.iter().map(|p| Vec3::from(*p)).reduce(k).unwrap();
        ends(Vec3::max) - ends(Vec3::min)
    }

    #[test]
    fn a_thinned_scooter_is_lighter_and_still_as_big() {
        let whole = SCOOTER.whole(&SCOOTER.parts(1.0), false);
        let n = whole.idx.len() / 3;
        let levels = thin(&whole, &[n * 28 / 100, n * 9 / 100, n * 3 / 100]);
        for (f, share) in levels.iter().zip([28, 9, 3]) {
            assert!(f.idx.len() / 3 <= n * share / 100, "{share}%: {} of {n}", f.idx.len() / 3);
            assert!(f.idx.iter().all(|&i| (i as usize) < f.pos.len()));
            assert!((size(f) - size(&whole)).abs().max_element() < 0.12, "{share}%: {}", size(f));
        }
    }
}
