//! Seeded randomness (AGENTS.md rule 7): every "random" choice in the city goes through these, so the same city
//! builds the same way on every machine and every run.

/// A repeatable hash of three integers, 0..=1.
pub fn hash(x: i32, y: i32, seed: i32) -> f32 {
    let mut h = (x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263) ^ seed.wrapping_mul(1_442_695_041)) as u32;
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    (h ^ (h >> 16)) as f32 / u32::MAX as f32
}

/// Smooth value noise on a lattice that repeats every `period` cells, 0..=1.
pub fn noise(x: f32, y: f32, period: i32, seed: i32) -> f32 {
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - xi as f32, y - yi as f32);
    let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let h = |i: i32, j: i32| hash(i.rem_euclid(period), j.rem_euclid(period), seed);
    let a = h(xi, yi) + (h(xi + 1, yi) - h(xi, yi)) * sx;
    let b = h(xi, yi + 1) + (h(xi + 1, yi + 1) - h(xi, yi + 1)) * sx;
    a + (b - a) * sy
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_repeats_and_spreads() {
        assert_eq!(hash(12, -7, 3), hash(12, -7, 3));
        let values: Vec<f32> = (0..1000).map(|i| hash(i, 0, 1)).collect();
        assert!(values.iter().all(|v| (0.0..=1.0).contains(v)));
        let mean = values.iter().sum::<f32>() / values.len() as f32;
        assert!((mean - 0.5).abs() < 0.05, "mean {mean}");
        assert_ne!(hash(1, 0, 1), hash(1, 0, 2)); // the seed matters
    }

    #[test]
    fn noise_tiles_and_stays_in_range() {
        for k in 0..200 {
            let (x, y) = (k as f32 * 0.37, k as f32 * 0.91);
            let v = noise(x, y, 8, 5);
            assert!((0.0..=1.0).contains(&v));
            assert!((v - noise(x + 8.0, y - 16.0, 8, 5)).abs() < 1e-5); // repeats every period
        }
    }
}
