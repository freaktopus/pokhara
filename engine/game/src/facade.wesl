import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    mesh_view_bindings::lights,
};

// Houses far off, drawn as boxes (textures.rs `far_walls`). Where the window lies in its bay: left, top, right, bottom.
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> window: vec4<f32>;

@fragment
fn fragment(v: VertexOutput, @builtin(front_facing) front: bool) -> FragmentOutput {
    var p = pbr_input_from_standard_material(v, front);
    // Lit at night bay by bay, evening out where they are too small to see.
    let blur = smoothstep(0.25, 0.9, max(fwidth(v.uv.x), fwidth(v.uv.y)));
    let share = fract(lights.ambient_color.a);
    if share >= 0.02 {
        let cell = floor(v.uv);
        let room = fract(sin(vec2<f32>(cell.x * 17.3 + cell.y * 7.7, cell.x * 5.9 + cell.y * 13.1 + 1.7)) * 417.3);
        let at = fract(v.uv);
        let pane = step(window.x, at.x) * step(window.y, at.y) * step(at.x, window.z) * step(at.y, window.w);
        let size = (window.z - window.x) * (window.w - window.y);
        let lit = mix(pane * step(1.0 - share, room.x), size * share * 0.55, blur);
        let lamp = mix(vec3<f32>(1.0, 0.62, 0.32), vec3<f32>(0.66, 0.74, 0.74), step(0.72, room.y) * (1.0 - blur));
        p.material.emissive = vec4<f32>(lamp * lit * 0.95, 0.0);
    }
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(p, apply_pbr_lighting(p));
    return out;
}
