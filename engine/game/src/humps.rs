//! The speed breakers, drawn where the wheels feel them (`saptara_sim::surface`): asphalt humps across the lanes,
//! in worn black and yellow bands. One mesh for the whole city.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use saptara_sim::Heightfield;
use saptara_sim::seed::{hash, noise};
use saptara_sim::surface::{Hump, Land};

#[derive(Component)]
pub struct Humps;

/// A band of paint across the road, metres, and slices along it.
const BAND: f32 = 0.5;
const SLICES: usize = 8;
/// Clear of the road's own surface, so the thin edges don't flicker.
const CLEAR: f32 = 0.012;

pub fn build(land: &Land, ground: &Heightfield) -> Option<Mesh> {
    let (mut at, mut normals, mut colours, mut tris) = (Vec::new(), Vec::new(), Vec::new(), Vec::<u32>::new());
    for (n, h) in land.humps.iter().enumerate() {
        // Measured from its middle, to keep the bands exact far from the city's corner.
        let bands = (2.0 * h.half / BAND).round() as usize;
        let lift = land.at(h.at).lift;
        let worn = 0.35 + 0.4 * hash(n as i32, 1, 821);
        for b in 0..bands {
            let first = at.len() as u32;
            for side in [0, 1] {
                let across = h.half - (b + side) as f32 * 2.0 * h.half / bands as f32;
                for k in 0..=SLICES {
                    let along = (k as f32 / SLICES as f32 * 2.0 - 1.0) * Hump::REACH;
                    let p = [h.at[0] + h.way[0] * along + h.way[1] * across, h.at[1] + h.way[1] * along - h.way[0] * across];
                    let slope = (Hump::rise(along + 0.02) - Hump::rise(along - 0.02)) / 0.04;
                    at.push([p[0], ground.height_at(p[0], p[1]) + lift + CLEAR + Hump::rise(along), p[1]]);
                    normals.push(Vec3::new(-h.way[0] * slope, 1.0, -h.way[1] * slope).normalize().to_array());
                    // Tyres rub the paint off along the two tracks they keep to, and the sun does the rest.
                    let track = 1.0 - ((across.abs() / h.half - 0.45).abs() * 4.0).min(1.0);
                    let paint = (1.0 - worn * (0.5 + 0.5 * track) - 0.35 * noise(p[0] * 2.3, p[1] * 2.3, 1 << 16, 822)).clamp(0.1, 1.0);
                    let (bare, coat) = (Vec3::splat(0.085), if b % 2 == 0 { Vec3::new(0.62, 0.40, 0.045) } else { Vec3::splat(0.022) });
                    colours.push(bare.lerp(coat, paint).extend(1.0).to_array());
                }
            }
            for k in 0..SLICES as u32 {
                let (a, c) = (first + k, first + k + SLICES as u32 + 1);
                tris.extend_from_slice(&[a, c, a + 1, a + 1, c, c + 1]);
            }
        }
    }
    (!at.is_empty()).then(|| {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
            .with_inserted_indices(Indices::U32(tris))
    })
}
