import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_functions::get_tag,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

// How bright lamps burn: headlamps, tail lamps, brake lamps, and light from inside through the glass.
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> lamps: vec4<f32>;

// The atlas is 1024 x 512 (rides/paint.rs): sixteen flat finishes along its top, then pictures.
@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> FragmentOutput {
    var v = in;
    // The vehicle's own look (rides.rs `Look`): paint, 6 bits a channel; stripe; plate; metallic; braking; lamps on.
    let tag = get_tag(v.instance_index);
    let px = v.uv * vec2<f32>(1024.0, 512.0);
    let flat_cell = px.y < 32.0;
    let plate = !flat_cell && px.x < 128.0 && px.y < 192.0;
    if (plate) {
        v.uv.x += f32((tag >> 21u) & 7u) * 0.125;
    }
    let mark = v.color;
    v.color = vec4<f32>(mark.rgb, 1.0);
    var p = pbr_input_from_standard_material(v, front);
    var rough = p.material.base_color.a;
    var c = p.material.base_color.rgb;
    var metal = 0.0;
    if (flat_cell) {
        let cell = u32(px.x / 64.0);
        if (cell <= 1u) {
            // Paint: `mark` holds how dusty it is here instead of a colour.
            let own = vec3<f32>(f32(tag & 63u), f32((tag >> 6u) & 63u), f32((tag >> 12u) & 63u)) / 63.0;
            var stripes = array<vec3<f32>, 8>(vec3<f32>(0.66, 0.63, 0.55), vec3<f32>(0.03, 0.03, 0.035), vec3<f32>(0.38, 0.39, 0.41), vec3<f32>(0.25, 0.028, 0.03), vec3<f32>(0.03, 0.075, 0.21), vec3<f32>(0.55, 0.31, 0.045), vec3<f32>(0.04, 0.20, 0.19), vec3<f32>(0.36, 0.09, 0.03));
            let flake = f32((tag >> 24u) & 1u) * (1.0 - f32(cell));
            let coat = select(stripes[(tag >> 18u) & 7u], own * own * (0.3 + 0.7 * own), cell == 0u);
            c = mix(coat, vec3<f32>(0.21, 0.165, 0.115), mark.r);
            metal = 0.55 * flake * (1.0 - mark.r);
            rough = mix(rough + 0.12 * flake, 0.8, sqrt(mark.r));
        } else if (cell >= 5u && cell <= 7u) {
            metal = select(1.0, 0.85, cell == 7u);
        }
    }
    p.material.base_color = vec4<f32>(c, 1.0);
    p.material.perceptual_roughness = clamp(rough, 0.05, 1.0);
    p.material.metallic = metal;
    p.diffuse_occlusion = vec3<f32>(mark.a);
    p.specular_occlusion = clamp(mark.a * 1.15, 0.0, 1.0);
    // Lamps: the picture's own bright parts burn. Off with the engine; the brake's outshine the tail's.
    let on = f32((tag >> 26u) & 1u);
    if ((px.y >= 192.0 && px.y < 320.0 && px.x >= 128.0 && px.x < 256.0) || (px.y >= 416.0 && px.x < 192.0)) {
        p.material.emissive += vec4<f32>(c * c * c * vec3<f32>(1.0, 0.95, 0.84) * lamps.x * on, 0.0);
    } else if (px.y >= 192.0 && px.y < 256.0 && px.x >= 256.0 && px.x < 384.0) {
        p.material.emissive += vec4<f32>(c * (lamps.y * on + lamps.z * f32((tag >> 25u) & 1u)), 0.0);
    } else if (px.y >= 416.0 && px.y < 448.0 && px.x >= 288.0 && px.x < 416.0) {
        p.material.emissive += vec4<f32>(c * (0.5 + lamps.y) * on, 0.0); // a bus's route
    } else if (px.y >= 192.0 && px.y < 256.0 && px.x >= 512.0 && px.x < 640.0) {
        p.material.emissive += vec4<f32>(c * lamps.y * 0.3 * on, 0.0); // a taxi's sign
    } else if (px.y >= 192.0 && px.y < 416.0 && (px.x >= 640.0 || px.y >= 320.0) && !(px.y >= 320.0 && px.x >= 512.0)) {
        p.material.emissive += vec4<f32>(c * vec3<f32>(1.0, 0.75, 0.45) * lamps.w * on, 0.0);
    }
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(p, apply_pbr_lighting(p));
    return out;
}
