//! The same picture with less work for the graphics chip and the processor.

use std::hash::{BuildHasher, Hash, Hasher};

use bevy::camera::primitives::Aabb;
use bevy::core_pipeline::core_3d::Opaque3d;
use bevy::ecs::schedule::ScheduleCleanupPolicy;
use bevy::pbr::{MeshBindGroups, MeshUniform, SkinUniforms, prepare_mesh_bind_groups};
use bevy::platform::hash::FixedHasher;
use bevy::prelude::*;
use bevy::render::batching::no_gpu_preprocessing::BatchedInstanceBuffer;
use bevy::render::batching::sort_binned_render_phase;
use bevy::render::mesh::allocator::MeshAllocator;
use bevy::render::render_phase::ViewBinnedRenderPhases;
use bevy::render::render_resource::BindingResource;
use bevy::render::sync_world::{MainEntity, MainEntityHashMap};
use bevy::render::{Extract, ExtractSchedule, Render, RenderApp, RenderSystems};

/// How far off each solid thing in view is, as a step of `STEPS`.
#[derive(Resource, Default)]
struct Steps(MainEntityHashMap<u8>);

/// Few steps, so that things of one material still draw together: changing it costs the processor.
const STEPS: [f32; 5] = [40.0, 100.0, 220.0, 500.0, 1_200.0];

/// By the middle of its box: the ground, which reaches everywhere, comes last.
fn step(middle: Vec3, eye: Vec3) -> u8 {
    let d = middle.distance(eye);
    STEPS.iter().position(|s| d < *s).unwrap_or(STEPS.len()) as u8
}

#[allow(clippy::type_complexity)]
fn measure(mut steps: ResMut<Steps>, camera: Extract<Query<&GlobalTransform, With<Camera3d>>>, things: Extract<Query<(Entity, &GlobalTransform, &Aabb, &ViewVisibility), With<Mesh3d>>>) {
    steps.0.clear();
    let Ok(eye) = camera.single() else { return };
    let eye = eye.translation();
    steps.0.extend(things.iter().filter(|t| t.3.get()).map(|(e, at, b, _)| (MainEntity::from(e), step(at.transform_point(b.center.into()), eye))));
}

/// Draws near things first: whatever they hide is then never shaded. Bevy goes by pipeline and mesh alone.
fn near_first(steps: Res<Steps>, mut phases: ResMut<ViewBinnedRenderPhases<Opaque3d>>) {
    for phase in phases.values_mut() {
        phase.batchable_meshes.sort_by_cached_key(|key, bin| (bin.entities().keys().filter_map(|e| steps.0.get(e)).min().copied().unwrap_or(u8::MAX), key.clone()));
    }
}

/// Without depth clamping, which WebGL lacks, Bevy writes a shadow's depth in the fragment shader, so the chip can't
/// skip what is hidden. The vertex shader has already moved whatever is nearer than the light's view onto its near
/// plane, and the depth buffer holds no more than that: the same map. The value goes to a colour that isn't kept.
fn patch_shadows(app: &App) {
    crate::weather::patch(app, "bevy_pbr/prepass/io.wesl", &[("@builtin(frag_depth) frag_depth: f32,", "@location(0) frag_depth: f32,")], "");
}

/// What Bevy bound for the meshes last frame and the one before: it writes the joints to two buffers in turn. Each
/// under a hash of the buffers in it; it keeps them alive, so no new one can pass for one of them.
#[derive(Resource, Default)]
struct Bound {
    now: Option<u64>,
    before: Option<(u64, MeshBindGroups)>,
    stale: bool,
}

/// Bevy binds the buffers of every mesh anew each frame, several times for every few dozen meshes: a third of all the
/// processor did here. This finds the set made for the same buffers, if there is one. (No mesh here has morph targets
/// or a light map, which would have to count too.)
fn reuse(mut bound: ResMut<Bound>, groups: Option<ResMut<MeshBindGroups>>, instances: Option<Res<BatchedInstanceBuffer<MeshUniform>>>, skins: Res<SkinUniforms>, meshes: Res<MeshAllocator>) {
    let bound = &mut *bound;
    bound.stale = true;
    let Some(BindingResource::Buffer(each)) = instances.as_ref().and_then(|i| i.instance_data_binding()) else { return };
    let mut hash = FixedHasher.build_hasher();
    (each.buffer, each.offset, each.size, skins.current_buffer.id(), skins.prev_buffer.id()).hash(&mut hash);
    for slab in meshes.metadata_slabs() {
        (slab, meshes.buffer_for_slab(slab).map(|b| b.id())).hash(&mut hash);
    }
    let key = hash.finish();
    let last = bound.now.replace(key);
    if last == Some(key) {
        bound.stale = false;
        return;
    }
    let (Some(last), Some(mut groups)) = (last, groups) else { return };
    let found = bound.before.take().filter(|b| b.0 == key);
    bound.stale = found.is_none();
    // Without one, Bevy makes a new set in place of the empty one left here.
    let next = found.map_or_else(|| MeshBindGroups::GpuPreprocessing(default()), |b| b.1);
    bound.before = Some((last, std::mem::replace(&mut *groups, next)));
}

pub fn plugin(app: &mut App) {
    patch_shadows(app);
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render.init_resource::<Steps>().add_systems(ExtractSchedule, measure).add_systems(Render, near_first.in_set(RenderSystems::PhaseSort).after(sort_binned_render_phase::<Opaque3d>));
        let gone = render.remove_systems_in_set(Render, prepare_mesh_bind_groups, ScheduleCleanupPolicy::RemoveSystemsOnlyAllowBreakages);
        assert!(matches!(gone, Ok(1)), "Bevy's mesh bind groups changed: update drawing.rs");
        render.init_resource::<Bound>().add_systems(Render, (reuse, prepare_mesh_bind_groups.run_if(|b: Res<Bound>| b.stale)).chain().in_set(RenderSystems::PrepareBindGroups));
    }
}
