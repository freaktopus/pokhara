import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing, air_noise},
    mesh_view_bindings::view,
};

// The mountains round the city, foothills to snow (textures.rs `peaks`). The mesh gives their outline; a picture of the
// peaks (pipeline/landing-map/build-range.ts) says at 48 m a texel how the ground faces and what it is made of.
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> box: vec4<f32>; // its north-west corner and size, m
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var peaks: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var peaks_sampler: sampler;

@fragment
fn fragment(v: VertexOutput, @builtin(front_facing) front: bool) -> FragmentOutput {
    var p = pbr_input_from_standard_material(v, front);
    let at = v.world_position.xyz;
    let uv = (at.xz - box.xy) / box.zw;
    let seen = textureSample(peaks, peaks_sampler, uv).rgb;
    let edge = min(min(uv.x, uv.y), min(1.0 - uv.x, 1.0 - uv.y));
    let known = smoothstep(0.004, 0.03, edge);
    var n = normalize(v.world_normal);
    let faces = seen.rg * 2.0 - 1.0;
    n = normalize(mix(n, vec3<f32>(faces.x, sqrt(max(0.02, 1.0 - dot(faces, faces))), faces.y), known));
    // How much light it sends back: by height alone where there is no picture.
    let made = mix(0.05 + 0.09 * smoothstep(2700.0, 4000.0, at.y) + 0.6 * smoothstep(4300.0, 5000.0, at.y), seen.b * seen.b, known);
    // Crowns, clearings and terraces, each gone before it is finer than a pixel.
    let pixel = distance(at, view.world_position) * 0.0014;
    let low = 1.0 - smoothstep(2000.0, 2900.0, at.y);
    let crowns = (air_noise(at.xz / 26.0) - 0.5) * (1.0 - smoothstep(8.0, 22.0, pixel)) + (air_noise(at.xz / 90.0 + 7.0) - 0.5) * (1.0 - smoothstep(30.0, 80.0, pixel));
    var farmed = 0.0;
    if low > 0.0 { farmed = low * smoothstep(0.55, 0.75, air_noise(at.xz / 520.0) * 0.6 + air_noise(at.xz / 170.0 + 3.0) * 0.4) * smoothstep(0.72, 0.88, n.y); }
    let wood = made * vec3<f32>(0.44, 0.56, 0.31) * (1.0 + 0.9 * crowns);
    let straw = vec3<f32>(0.105, 0.088, 0.048) * (1.0 + 0.5 * crowns);
    let rock = made * vec3<f32>(0.80, 0.70, 0.60);
    // Sunlight is warm, and an eye takes snow in it for white.
    let snow = made * vec3<f32>(0.60, 0.66, 0.76);
    var c = mix(mix(rock, mix(wood, straw, farmed), 1.0 - smoothstep(2500.0, 3500.0, at.y)), snow, smoothstep(0.2, 0.42, made));
    p.N = n;
    p.world_normal = n;
    p.material.base_color = vec4<f32>(c, 1.0);
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(p, apply_pbr_lighting(p));
    return out;
}
