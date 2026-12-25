// A paraglider's cloth and lines (paraglide.rs): the stock mesh transform after the trailing edge bends to the
// brakes, the cells billow, and the wing tips back onto the ground while it is not flying.
//
// uv.x: along the chord, 0 at the nose; uv.y: across the span, -1 left tip to 1; colour alpha: how much of the
// wing's movement a point follows (1 on the cloth, 0 at the risers).
import bevy_pbr::render::{
    mesh_functions,
    forward_io::{Vertex, VertexOutput, decompress_vertex},
    view_transformations::position_world_to_clip,
    mesh_view_bindings::globals,
};

struct Sail {
    // Left and right brake, how far up the wing is, the height of its middle over the risers.
    pull: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> sail: Sail;

@vertex
fn vertex(vertex_in: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let v = decompress_vertex(vertex_in, vertex_in.instance_index);
    let t = globals.time;
    let chord = v.uv.x;
    let span = v.uv.y;
    let share = max(v.color.a, 0.001);
    // A line's lower ends move with the place on the wing they lead to.
    let riser = vec3<f32>(sign(span) * 0.22, 0.45, 0.0);
    var p = select(riser + (v.position - riser) / share, v.position, share > 0.995);
    let start = p;
    var n = v.normal;
    let out_dir = normalize(vec3<f32>(p.x, p.y - (sail.pull.w - 4.9), 0.0));

    let side = smoothstep(-0.25, 0.25, span);
    let brake = mix(sail.pull.x, sail.pull.y, side);
    let bend = smoothstep(0.55, 1.0, chord);
    p -= out_dir * bend * bend * brake * 0.62;
    n = normalize(n + vec3<f32>(0.0, 0.0, 1.0) * bend * brake * 0.7);

    let up = sail.pull.z;
    let slack = 1.0 - up;
    let ripple = sin(t * 5.1 + span * 13.0 + chord * 4.0) * 0.6 + sin(t * 8.3 - span * 21.0 + chord * 7.0) * 0.4;
    p += out_dir * ripple * (0.012 + 0.02 * brake + 0.2 * slack * smoothstep(0.0, 0.2, up)) * (0.3 + chord);
    let crease = sin(span * 47.0 + chord * 9.0) * sin(chord * 17.0 - span * 11.0);
    p += out_dir * crease * 0.09 * smoothstep(0.4, 1.0, slack);

    // Tipped back about its middle: lying on its back when down, catching the air first as it comes up.
    let tip = 1.36 * (1.0 - smoothstep(0.0, 0.5, up));
    let c = cos(tip);
    let s = sin(tip);
    let q = p - vec3<f32>(0.0, sail.pull.w, 0.0);
    p = vec3<f32>(p.x, sail.pull.w + q.y * c - q.z * s, q.y * s + q.z * c);
    n = vec3<f32>(n.x, n.y * c - n.z * s, n.y * s + n.z * c);

    p = v.position + (p - start) * v.color.a;
    let world_from_local = mesh_functions::get_world_from_local(vertex_in.instance_index);
    let w = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(p, 1.0));
    out.world_position = w;
    out.position = position_world_to_clip(w.xyz);
    out.world_normal = mesh_functions::mesh_normal_local_to_world(n, vertex_in.instance_index);
@if(VERTEX_UVS_A)
    out.uv = v.uv;
@if(VERTEX_COLORS)
    out.color = vec4<f32>(v.color.rgb, 1.0);
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = vertex_in.instance_index;
    return out;
}
