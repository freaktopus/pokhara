import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex},
    mesh_functions,
    mesh_view_bindings::{view, globals},
    pbr_bindings::{base_color_texture, base_color_sampler},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    view_transformations::position_world_to_clip,
};

// Leaves, grass and whole far trees (trees.rs, `textures::leaves`). leaf_place.wesl puts each vertex in its place.

@vertex
fn vertex(in: Vertex) -> VertexOutput {
    let v = decompress_vertex(in, in.instance_index);
    let world = mesh_functions::mesh_position_local_to_world(mesh_functions::get_world_from_local(in.instance_index), vec4<f32>(v.position, 1.0)).xyz;
    let placed = place(world, mesh_functions::mesh_normal_local_to_world(v.normal, in.instance_index), v.uv, v.color.a);
    // The wind: a slow lean of the whole bough in gusts that cross the ground, and each leaf card's own flutter.
    let stands = floor(v.uv.x + 0.0005);
    var free = 0.0;
    if stands < 0.5 {
        free = v.color.a;
    } else if stands < 1.5 {
        free = 0.7;
    }
    let t = globals.time;
    let gust = 0.55 + 0.45 * sin(t * 0.4 + dot(world.xz, vec2<f32>(0.021, 0.013)));
    let phase = dot(world.xz, vec2<f32>(0.23, 0.19));
    let lean = vec3<f32>(sin(t * 1.3 + phase), 0.0, cos(t * 1.1 + phase * 1.4)) * 0.05;
    let flutter = vec3<f32>(sin(t * 4.1 + dot(placed.position, vec3<f32>(2.1, 1.7, 1.3))), sin(t * 3.3 + dot(placed.position, vec3<f32>(1.1, 2.3, 1.9))), 0.0) * 0.018;
    let at = placed.position + (lean + flutter) * gust * free * plant.air.x;

    var out: VertexOutput;
    out.world_position = vec4<f32>(at, 1.0);
    out.position = position_world_to_clip(at);
    out.world_normal = placed.normal;
    out.uv = vec2<f32>(v.uv.x - stands, v.uv.y);
    // A spray's size goes on to the fragments; 1 for all else.
    out.color = vec4<f32>(v.color.rgb, select(1.0, min(v.color.a, 0.99), stands > 0.5 && stands < 1.5));
    @if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = in.instance_index;
    return out;
}

@fragment
fn fragment(v: VertexOutput, @builtin(front_facing) front: bool) -> FragmentOutput {
    // The cut first, before any light is worked out: most of a card is air. Its edge is as soft as a pixel, which the
    // screen's samples then smooth (alpha to coverage).
    let a = textureSample(base_color_texture, base_color_sampler, v.uv).a;
    let cover = clamp((a - 0.5) / max(fwidth(a), 0.02) + 0.5, 0.0, 1.0);
    if cover < 0.2 {
        discard;
    }
    var p = pbr_input_from_standard_material(v, front);
    p.material.base_color.a = cover;
    if v.color.a < 0.995 {
        // A spray is a flat card, but the bough it shows is round and deep: its lighter leaves stand forward, so sun
        // and shade fall on it leaf by leaf instead of cutting straight across, and each leaf leans its own way.
        let half = v.color.a * 4.0;
        let at = fract(v.uv * 4.0) * 2.0 - 1.0;
        let fine = textureSampleLevel(base_color_texture, base_color_sampler, v.uv, 2.5).rgb;
        let wide = textureSampleLevel(base_color_texture, base_color_sampler, v.uv, 5.0).rgb;
        let rise = clamp((fine.g - wide.g) / max(wide.g, 0.01), -0.8, 0.8);
        let round = sqrt(max(0.0, 1.0 - dot(at, at)));
        p.world_position += vec4<f32>(p.V * half * (round * 0.7 + rise * 1.1 - 0.35), 0.0);
        let lean = fract(vec3<f32>(fine.r * 91.0, fine.g * 67.0, fine.b * 113.0)) - 0.5;
        p.N = normalize(p.N + lean * 0.7 + p.V * round * 0.3);
        // Between the leaves one looks into the dark of the crown; the outer ones are younger and yellower.
        let deep = clamp(0.8 + rise * 0.9, 0.35, 1.5);
        p.material.base_color = vec4<f32>(p.material.base_color.rgb * deep * mix(vec3<f32>(0.94, 1.0, 1.06), vec3<f32>(1.12, 1.02, 0.8), clamp(0.5 + rise, 0.0, 1.0)), cover);
    }
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(p, apply_pbr_lighting(p));
    out.color.a = cover;
    return out;
}
