import bevy_pbr::{
    prepass::io::{Vertex, VertexOutput, decompress_vertex},
    render::{mesh_functions, mesh_view_bindings::view, view_transformations::position_world_to_clip},
};

// The leaves' shadows: the same places as leaf.wesl (the sprays turn to the sun), without the wind.

@vertex
fn vertex(in: Vertex) -> VertexOutput {
    let v = decompress_vertex(in, in.instance_index);
    let world = mesh_functions::mesh_position_local_to_world(mesh_functions::get_world_from_local(in.instance_index), vec4<f32>(v.position, 1.0)).xyz;
    let placed = place(world, vec3<f32>(0.0, 1.0, 0.0), v.uv, v.color.a);
    var out: VertexOutput;
    out.world_position = vec4<f32>(placed.position, 1.0);
    out.position = position_world_to_clip(placed.position);
    @if(UNCLIPPED_DEPTH_ORTHO_EMULATION) {
        out.unclipped_depth = out.position.z;
        out.position.z = min(out.position.z, 1.0);
    }
    out.uv = vec2<f32>(fract(v.uv.x + 0.0005) - 0.0005, v.uv.y);
    @if(VERTEX_COLORS)
    out.color = vec4<f32>(1.0);
    @if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = in.instance_index;
    return out;
}
