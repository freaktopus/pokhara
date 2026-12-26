//! What the game draws: the city's ground from its heightfield.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use saptara_sim::Heightfield;
use saptara_sim::seed::noise;
use saptara_sim::shape;

/// The sky and the haze it fades into, matching the landing page's.
pub const SKY: Color = Color::srgb(0.70, 0.78, 0.85);

#[derive(Component)]
pub struct Terrain;

/// The ground with every sample inside the lake's outline sunk under the water, as `spawn_terrain` draws it but for
/// the finer bank there.
pub fn lake_bed(ground: &Heightfield, shore: &[[f32; 2]], level: f32) -> Heightfield {
    let mut bed = ground.clone();
    let (lo, hi) = shore.iter().fold(([f32::MAX; 2], [f32::MIN; 2]), |(lo, hi), p| ([lo[0].min(p[0]), lo[1].min(p[1])], [hi[0].max(p[0]), hi[1].max(p[1])]));
    for j in 0..bed.rows {
        for i in 0..bed.columns {
            let p = [(i as f32 + 0.5) * bed.cell_x(), (j as f32 + 0.5) * bed.cell_z()];
            if (lo[0]..=hi[0]).contains(&p[0]) && (lo[1]..=hi[1]).contains(&p[1]) && let Some(depth) = ground.sunk(shore, p) {
                let m = &mut bed.metres[j * bed.columns + i];
                *m = m.min(level - depth);
            }
        }
    }
    bed
}

/// The ground in patches, one vertex per sample, coloured by what the land is likely to be: lake, valley floor,
/// forest, rock. With `lake` (an outline and its water level), the ground inside it sinks below the water, so the
/// coarse grid's slope down to the lake bed doesn't hide the shallows.
#[allow(clippy::too_many_arguments)]
pub fn spawn_terrain(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, grounds: &mut Assets<crate::textures::Ground>, images: &mut Assets<Image>, g: &Heightfield, offset: Vec3, cover: Option<(Vec<u8>, u32, u32)>, lake: Option<(&[[f32; 2]], f32)>) {
    let (lake_lo, lake_hi) = lake.map_or((Vec2::MAX, Vec2::MIN), |(ring, _)| ring.iter().fold((Vec2::MAX, Vec2::MIN), |(lo, hi), p| (lo.min(Vec2::from(*p)), hi.max(Vec2::from(*p)))));
    let wet = |p: Vec2| lake.is_some_and(|(ring, _)| p.cmpge(lake_lo).all() && p.cmple(lake_hi).all() && shape::contains(ring, p.to_array()));
    let (cx, cz) = (g.cell_x(), g.cell_z());
    // The bank is drawn finer than the ground (N parts a cell), its nearest points moved onto the outline: the water's
    // edge follows it, and no ground outside it dips toward the bed.
    const N: u32 = 6;
    let reach = cx.max(cz) / N as f32 / 2.0;
    let cuts = lake.map(|(ring, _)| g.cuts(ring)).unwrap_or_default();
    let nearest = |edges: &[(Vec2, Vec2)], p: Vec2| {
        edges.iter().map(|&(a, b)| a + (b - a) * ((p - a).dot(b - a) / (b - a).length_squared().max(1e-6)).clamp(0.0, 1.0)).filter(|q| q.distance(p) < reach).min_by(|q, r| q.distance_squared(p).total_cmp(&r.distance_squared(p)))
    };
    let shoreline: Vec<(Vec2, Vec2)> = lake.map_or(Vec::new(), |(ring, _)| (0..ring.len()).map(|k| (Vec2::from(ring[k]), Vec2::from(ring[(k + 1) % ring.len()]))).collect());
    let (lo, _) = g.range();
    let mapped = cover.is_some();
    // Satellite colour with canopy and field detail, or generated grass and earth.
    enum Look {
        Mapped(Handle<crate::textures::Ground>),
        Plain(Handle<StandardMaterial>),
    }
    let look = match cover {
        Some(pixels) => Look::Mapped(grounds.add(crate::textures::cover(images, pixels, lake.map(|l| l.1)))),
        None => Look::Plain(materials.add(crate::textures::ground(images))),
    };
    // Cull the ground behind the camera in patches. Adjacent patches share
    // their boundary samples (and normals), so moving between them opens no seams.
    let patches = 4;
    for j in 0..patches {
        for i in 0..patches {
            let (col, row) = (i * (g.columns - 1) / patches, j * (g.rows - 1) / patches);
            let cols = (i + 1) * (g.columns - 1) / patches - col + 1;
            let rows = (j + 1) * (g.rows - 1) / patches - row + 1;
            let mut positions = Vec::with_capacity(cols * rows);
            let mut normals = Vec::with_capacity(cols * rows);
            let mut colors = Vec::with_capacity(cols * rows);
            let mut uvs = Vec::with_capacity(cols * rows);
            let mut secondary = Vec::new();
            let mut tangents = Vec::new();
            let mut bank = Vec::new();
            let mut vertex = |x: f32, z: f32, y: f32, sx: f32, sz: f32| {
                positions.push([x + offset.x, y + offset.y, z + offset.z]);
                normals.push(Vec3::new(-sx, 1.0, -sz).normalize().to_array());
                if !mapped {
                    uvs.push([(x + offset.x) / 9.0, (z + offset.z) / 9.0]);
                    colors.push(ground_color(x + offset.x, z + offset.z, y, (sx * sx + sz * sz).sqrt(), lo));
                    return;
                }
                // North-west at (0,0); tangent east, bitangent south (Y × X = -Z).
                uvs.push([x / g.size_x, z / g.size_z]);
                secondary.push([x / 96.0, z / 96.0]);
                tangents.push(Vec3::new(1.0, sx, 0.0).normalize().extend(-1.0).to_array());
                colors.push([1.0; 4]);
            };
            for j in row..row + rows {
                for i in col..col + cols {
                    let (x, z) = ((i as f32 + 0.5) * cx, (j as f32 + 0.5) * cz);
                    let (ii, jj) = (i as isize, j as isize);
                    let mut y = g.sample(ii, jj);
                    let p = Vec2::new(x + offset.x, z + offset.z);
                    let wet = wet(p);
                    let underwater = wet && nearest(&shoreline, p).is_none();
                    if wet {
                        // A sample just inside the outline stays just under water: higher, it stood out as a square of land.
                        let depth = if underwater { 4.0 } else { 0.05 };
                        y = y.min(lake.map_or(y, |(_, level)| level - depth - offset.y));
                    }
                    if mapped && lake.is_some() {
                        bank.push((underwater, y));
                    }
                    let sx = (g.sample(ii + 1, jj) - g.sample(ii - 1, jj)) / (2.0 * cx);
                    let sz = (g.sample(ii, jj + 1) - g.sample(ii, jj - 1)) / (2.0 * cz);
                    vertex(x, z, y, sx, sz);
                }
            }
            let mut indices = Vec::with_capacity((cols - 1) * (rows - 1) * 6);
            let mut next = (cols * rows) as u32;
            for j in 0..rows as u32 - 1 {
                for i in 0..cols as u32 - 1 {
                    let k = j * cols as u32 + i;
                    let (a, b, c, d) = (k, k + 1, k + cols as u32, k + cols as u32 + 1);
                    let corners = [a, b, c, d];
                    let cut = cuts.cell((col + i as usize) as i32, (row + j as usize) as i32);
                    if bank.is_empty() || (!cut.contains(&true) && corners.iter().all(|&v| bank[v as usize].0 == bank[a as usize].0)) {
                        indices.extend_from_slice(&[a, c, b, b, c, d]);
                        continue;
                    }
                    // Only cells on the shoreline need a finer mesh. Edges it doesn't cross stay
                    // linear so they meet the coarse neighbours without a crack.
                    let bed = lake.unwrap().1 - 4.0;
                    let heights = corners.map(|v| bank[v as usize].1);
                    let corner = Vec2::new((col as f32 + i as f32 + 0.5) * cx, (row as f32 + j as f32 + 0.5) * cz);
                    let size = Vec2::new(cx, cz);
                    let edges: Vec<(Vec2, Vec2)> = shoreline.iter().copied().filter(|(p, q)| p.max(*q).cmpge(corner - reach).all() && p.min(*q).cmple(corner + size + reach).all()).collect();
                    for r in 0..=N {
                        for s in 0..=N {
                            let uv = Vec2::new(s as f32, r as f32) / N as f32;
                            let p = corner + uv * size;
                            // An edge that is no part of the shoreline, or a corner shared with coarse cells.
                            let straight = r == 0 && !cut[0] || r == N && !cut[1] || s == 0 && !cut[2] || s == N && !cut[3] || r % N == 0 && s % N == 0;
                            let (p, y) = if straight {
                                let [a, b, c, d] = heights;
                                (p, (a + (b - a) * uv.x) * (1.0 - uv.y) + (c + (d - c) * uv.x) * uv.y)
                            } else {
                                match nearest(&edges, p) {
                                    Some(q) => (q, g.height_at(q.x, q.y)),
                                    None => {
                                        let y = saptara_sim::terrain::bank_height(g.height_at(p.x, p.y), bed, wet(p), heights, uv.x, uv.y);
                                        // Deep right away, out of sight: a high bank then meets the water near the outline.
                                        (p, if wet(p) && y <= bed + 0.01 { bed - 12.0 } else { y })
                                    }
                                }
                            };
                            let (x, z) = (p.x, p.y);
                            let (sx, sz) = g.slope_at(x, z);
                            vertex(x, z, y, sx, sz);
                            if r < N && s < N {
                                let v = next + r * (N + 1) + s;
                                let below = v + N + 1;
                                indices.extend_from_slice(&[v, below, v + 1, v + 1, below, below + 1]);
                            }
                        }
                    }
                    next += (N + 1) * (N + 1);
                }
            }
            let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
                .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
                .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
                .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
                .with_inserted_indices(Indices::U32(indices));
            if mapped {
                mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, secondary);
                mesh.insert_attribute(Mesh::ATTRIBUTE_TANGENT, tangents);
            }
            // Hills light by their slopes; casting into the one sun shadow map would cost a whole-valley draw.
            let mut patch = commands.spawn((Mesh3d(meshes.add(mesh)), bevy::light::NotShadowCaster, Terrain));
            match &look {
                Look::Mapped(h) => patch.insert(MeshMaterial3d(h.clone())),
                Look::Plain(h) => patch.insert(MeshMaterial3d(h.clone())),
            };
        }
    }
}

/// The mountains round the city from the wide grid `g`, whose north-west corner stands at `offset`: nothing under the
/// `city`'s own ground (its size), and a slope that is even over a block of cells as one face.
pub fn spawn_range(commands: &mut Commands, meshes: &mut Assets<Mesh>, look: Handle<crate::textures::Peaks>, g: &Heightfield, offset: Vec3, city: Vec2) {
    const BLOCK: usize = 8;
    const PATCH: usize = 184;
    let (cx, cz) = (g.cell_x(), g.cell_z());
    let at = |i: usize, j: usize| Vec3::new((i as f32 + 0.5) * cx, g.sample(i as isize, j as isize), (j as f32 + 0.5) * cz) + offset;
    let hidden = |a: Vec3, b: Vec3| a.x > cx && a.z > cz && b.x < city.x - cx && b.z < city.y - cz;
    for (pj, pi) in (0..g.rows - 1).step_by(PATCH).flat_map(|j| (0..g.columns - 1).step_by(PATCH).map(move |i| (j, i))) {
        let mut made = vec![u32::MAX; (PATCH + 1) * (PATCH + 1)];
        let (mut positions, mut normals, mut indices) = (Vec::new(), Vec::new(), Vec::new());
        let mut face = |i: usize, j: usize, n: usize, m: usize| {
            if hidden(at(i, j), at(i + n, j + m)) {
                return;
            }
            let [a, b, c, d] = [(i, j), (i + n, j), (i, j + m), (i + n, j + m)].map(|(i, j)| {
                let k = &mut made[(j - pj) * (PATCH + 1) + i - pi];
                if *k == u32::MAX {
                    *k = positions.len() as u32;
                    let (ii, jj) = (i as isize, j as isize);
                    positions.push(at(i, j).to_array());
                    normals.push(Vec3::new((g.sample(ii - 1, jj) - g.sample(ii + 1, jj)) / (2.0 * cx), 1.0, (g.sample(ii, jj - 1) - g.sample(ii, jj + 1)) / (2.0 * cz)).normalize().to_array());
                }
                *k
            });
            indices.extend_from_slice(&[a, c, b, b, c, d]);
        };
        for (j, i) in (pj..(pj + PATCH).min(g.rows - 1)).step_by(BLOCK).flat_map(|j| (pi..(pi + PATCH).min(g.columns - 1)).step_by(BLOCK).map(move |i| (j, i))) {
            let (n, m) = (BLOCK.min(g.columns - 1 - i), BLOCK.min(g.rows - 1 - j));
            let [a, b, c, d] = [(i, j), (i + n, j), (i, j + m), (i + n, j + m)].map(|(i, j)| at(i, j).y);
            let even = (0..=m).all(|t| (0..=n).all(|s| {
                let (u, v) = (s as f32 / n as f32, t as f32 / m as f32);
                ((a + (b - a) * u) * (1.0 - v) + (c + (d - c) * u) * v - at(i + s, j + t).y).abs() < 12.0 // under a pixel from where anyone looks
            }));
            if even {
                face(i, j, n, m);
            } else {
                (0..m).for_each(|t| (0..n).for_each(|s| face(i + s, j + t, 1, 1)));
            }
        }
        if indices.is_empty() {
            continue;
        }
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
            .with_inserted_indices(Indices::U32(indices));
        commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(look.clone()), bevy::light::NotShadowCaster, Terrain));
    }
}

/// What the land is likely to be at (x, z), elevation `y` and `slope`: Phewa, farmed valley floor and terraces,
/// the dense forest on Pokhara's hills, scrub above the treeline, rock, and snow on the Annapurna peaks.
fn ground_color(x: f32, z: f32, y: f32, slope: f32, lo: f32) -> [f32; 4] {
    let lin = |c: [f32; 3]| Color::srgb(c[0], c[1], c[2]).to_linear().to_f32_array();
    // Lakes are dead flat at the bottom of the valley (Phewa sits in Pokhara's).
    if y < lo + 4.0 && slope < 0.004 {
        return lin([0.20, 0.36, 0.42]);
    }
    let mix = |a: [f32; 3], b: [f32; 3], t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
    let patch = noise(x / 700.0, z / 700.0, 4096, 51);
    let grain = noise(x / 160.0, z / 160.0, 4096, 52);
    let field = mix([0.33, 0.34, 0.19], [0.46, 0.42, 0.27], grain); // terraces and valley floor, drying after the monsoon
    let forest = mix([0.105, 0.145, 0.085], [0.165, 0.20, 0.115], grain);
    // The valley floor is farmed; its hillsides are forest, except where gentler slopes are cut into terraces.
    let hill = ((slope - 0.05) / 0.12).clamp(0.0, 1.0).max(((y - lo - 100.0) / 200.0).clamp(0.0, 1.0));
    let terraces = ((patch - 0.68) / 0.1).clamp(0.0, 1.0) * (1.0 - ((slope - 0.3) / 0.2).clamp(0.0, 1.0));
    let wooded = hill * (1.0 - terraces);
    let rock = [0.27, 0.25, 0.24];
    let steep = ((slope - 0.9) / 0.6).clamp(0.0, 1.0);
    let c = mix(field, forest, wooded);
    let c = mix(c, [0.30, 0.25, 0.18], ((y - 2900.0) / 500.0).clamp(0.0, 1.0)); // scrub and meadow above the trees
    let c = mix(c, rock, ((y - 3800.0) / 400.0).clamp(0.0, 1.0).max(steep * ((y - 2500.0) / 500.0).clamp(0.0, 1.0)));
    // Snow holds on all but the steepest faces, where ribs and gullies of bare rock run down. The 200 m grid
    // softens every slope, so bare rock starts gentler here than it would on the mountain.
    let rib = noise(x / 450.0, z / 450.0, 4096, 53);
    // The higher, the colder: near the summits it clings to steeper ground.
    let holds = 0.86 + 0.45 * ((y - 4800.0) / 2000.0).clamp(0.0, 1.0);
    let bare = ((slope + (rib - 0.5) * 0.6 - holds) / 0.35).clamp(0.0, 1.0);
    let c = mix(c, [0.90, 0.92, 0.95], ((y - 4300.0) / 500.0).clamp(0.0, 1.0) * (1.0 - bare * 0.85));
    lin(c)
}

/// The scooter's rider (crate::figure), hidden while the player drives or flies something else.
#[derive(Component)]
pub struct ScooterRider;
