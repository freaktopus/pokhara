//! How much the game draws: High (the default on every device), Medium or Low, as the player picked it in the page's
//! settings. Nothing here changes on its own: the page calls `set_quality` before `boot` and when the setting changes.
//!
//! A system reads `Res<Quality>` and scales what it does; code without a `World` (texture and mesh builders) calls
//! `quality::now()`. High is always 1.0 / the full look, so a feature that forgets to read it still looks right there.
//!
//! This file also packs every mesh before it goes to the GPU (`pack`), whoever built it: same picture, a third less
//! memory to hold, upload and read.

use std::sync::atomic::{AtomicU8, Ordering};

use bevy::light::{CascadeShadowConfig, CascadeShadowConfigBuilder, DirectionalLightShadowMap, PointLightShadowMap};
use bevy::mesh::{AttributeQuantization, VertexAttributeValues};
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy::camera::Hdr;
use bevy::render::RenderApp;
use bevy::render::mesh::allocator::MeshAllocatorSettings;
use wasm_bindgen::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Level {
    Low = 0,
    Medium = 1,
    High = 2,
}

/// What each level draws. Read it, don't write it: `apply` replaces it when the player changes the setting.
#[derive(Resource, Clone, Copy, PartialEq, Debug)]
pub struct Quality {
    pub level: Level,
    /// The sun's shadow map, texels a side, and how far from the camera it reaches, metres.
    pub shadow_map: usize,
    pub shadow_distance: f32,
    /// Times every draw distance of detail, props, trees, vehicles and people.
    pub reach: f32,
    /// Share of the people, of the vehicles and of the trees and plants to draw (0..1).
    pub people: f32,
    pub traffic: f32,
    pub foliage: f32,
    /// Glow round bright things. Off also draws straight to 8-bit colour, which spares a full-screen pass.
    pub bloom: bool,
    /// Extra passes or per-pixel work for reflections, sun shafts, ripples and the like. Off: sky light only.
    pub reflections: bool,
    /// Samples per pixel at the edges of things: 4, or 1 for none.
    pub msaa: u8,
    /// The most samples a texture filter takes at a low angle (`textures::image`).
    pub anisotropy: u16,
}

impl Quality {
    pub const fn of(level: Level) -> Self {
        match level {
            Level::High => Self { level, shadow_map: 2048, shadow_distance: 160.0, reach: 1.0, people: 1.0, traffic: 1.0, foliage: 1.0, bloom: true, reflections: true, msaa: 4, anisotropy: 8 },
            Level::Medium => Self { level, shadow_map: 2048, shadow_distance: 130.0, reach: 0.8, people: 0.7, traffic: 0.7, foliage: 0.8, bloom: true, reflections: true, msaa: 4, anisotropy: 4 },
            Level::Low => Self { level, shadow_map: 1024, shadow_distance: 75.0, reach: 0.55, people: 0.4, traffic: 0.5, foliage: 0.6, bloom: false, reflections: false, msaa: 1, anisotropy: 2 },
        }
    }
}

static LEVEL: AtomicU8 = AtomicU8::new(Level::High as u8);

/// The player's choice: 0 Low, 1 Medium, 2 High. Works before `boot` and at any time after; textures already painted
/// keep their filtering until the next city.
#[wasm_bindgen]
pub fn set_quality(level: u8) {
    LEVEL.store(level.min(Level::High as u8), Ordering::Relaxed);
}

/// The quality in force, for code that can't take a `Res<Quality>`.
pub fn now() -> Quality {
    Quality::of(match LEVEL.load(Ordering::Relaxed) {
        0 => Level::Low,
        1 => Level::Medium,
        _ => Level::High,
    })
}

pub fn plugin(app: &mut App) {
    app.insert_resource(now())
        .insert_resource(DirectionalLightShadowMap { size: now().shadow_map })
        // Only the sun casts shadows, but Bevy always makes a cube map for lamps that would: 24 MB at its usual size.
        .insert_resource(PointLightShadowMap { size: 1 })
        .add_systems(First, (choose, apply.run_if(resource_changed::<Quality>)).chain())
        .add_systems(Last, pack);
    // The indices of all meshes share one buffer that grows by this much when full: by half, up to 9 MB lay empty.
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render.world_mut().resource_mut::<MeshAllocatorSettings>().growth_factor = 1.1;
    }
}

fn choose(mut quality: ResMut<Quality>) {
    quality.set_if_neq(now());
}

/// Sets the vehicles, the sun and the camera for the quality in force. The bloom the camera was given comes back with High.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn apply(mut commands: Commands, quality: Res<Quality>, mut map: ResMut<DirectionalLightShadowMap>, mut rides: ResMut<crate::rides::Level>, mut weather: ResMut<crate::weather::Level>, mut suns: Query<&mut CascadeShadowConfig, With<DirectionalLight>>, cameras: Query<(Entity, Option<&Bloom>), With<Camera3d>>, mut kept: Local<Option<Bloom>>) {
    if map.size != quality.shadow_map {
        map.size = quality.shadow_map;
    }
    (rides.0, weather.0) = (quality.level as u8, quality.level as u8);
    let d = quality.shadow_distance;
    for mut sun in &mut suns {
        *sun = CascadeShadowConfigBuilder { num_cascades: 1, maximum_distance: d, first_cascade_far_bound: d, ..default() }.build();
    }
    for (camera, bloom) in &cameras {
        if let Some(b) = bloom {
            *kept = Some(b.clone());
        }
        let mut camera = commands.entity(camera);
        camera.insert(if quality.msaa > 1 { Msaa::Sample4 } else { Msaa::Off });
        if quality.bloom {
            camera.insert_if_new(kept.clone().unwrap_or(Bloom::NATURAL));
        } else {
            camera.remove::<(Bloom, Hdr)>();
        }
    }
}

/// Packs new meshes on their way to the GPU (see `pack_mesh`), after the systems that build them.
fn pack(mut events: MessageReader<AssetEvent<Mesh>>, mut meshes: ResMut<Assets<Mesh>>) {
    for event in events.read() {
        // Untracked: the mesh was only just added, and goes to the GPU after this in the same frame.
        if let AssetEvent::Added { id } = event && let Some(mesh) = meshes.get_mut_untracked(*id) {
            pack_mesh(mesh);
        }
    }
}

/// Packs a mesh: normals and tangents in 4 bytes, colours and a joint's weights in 8, and 16-bit indices where they
/// fit. Bevy's vertex shaders unpack them. Positions and texture coordinates stay as they are: over a tile or a long
/// road, 16 bits would show. Safe to call twice. A builder that makes many big meshes in one frame should call it on each.
pub fn pack_mesh(mesh: &mut Mesh) {
    // Each fails harmlessly when the mesh has no such attribute or it is packed already.
    let _ = mesh.compress_normals();
    let _ = mesh.compress_tangents();
    let _ = mesh.quantize_joint_weights(AttributeQuantization::Unorm16);
    // A colour over 1 (a light painted per vertex, a dye, a surface's number in alpha) needs a half float.
    if let Some(VertexAttributeValues::Float32x4(c)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR) {
        let plain = c.iter().flatten().all(|v| *v <= 1.0);
        let _ = mesh.quantize_colors(if plain { AttributeQuantization::Unorm16 } else { AttributeQuantization::Float16 });
    }
    mesh.compress_indices();
}
