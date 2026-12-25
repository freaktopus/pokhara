import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::lights,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
    pbr_types,
};

// The middle (xy) and breadth (zw) of each iris in the atlas; then each close face: its corners there, and on the page.
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> places: array<vec4<f32>, 8>;
// Close faces: how light each point is against the atlas (its square root, 1 at 180), and how high it stands.
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var page: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var page_sampler: sampler;

// Seen against the sun, a face lies in its own head's shadow, which the shadow map is far too coarse to show: the lower
// lip and the eyes flashed white. What would catch the sun there is turned to the viewer, away from it.
fn shaded(n: vec3<f32>, view: vec3<f32>, sun: vec3<f32>) -> vec3<f32> {
    let against = smoothstep(0.0, 0.3, -dot(view, sun)) * smoothstep(-0.1, 0.1, dot(n, sun));
    return normalize(mix(n, view, against));
}

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> FragmentOutput {
    var v = in;
    // What it is (figure.rs `build`): 1 cloth, 0.75 skin, 0.5 hair.
    let kind = in.color.a;
    v.color.a = 1.0;
    let right = dpdx(in.uv);
    let down = dpdy(in.uv);
    var p = pbr_input_from_standard_material(v, front);
    p.material.base_color = alpha_discard(p.material.flags, p.material.alpha_cutoff, p.material.base_color);
    let sun = lights.directional_lights[0].direction_to_light.xyz;
    let N = normalize(in.world_normal) * select(-1.0, 1.0, front);

    if (kind > 0.6 && kind < 0.9) {
        // Skin: oil over a surface that lets light in. Red goes furthest, so the edge of a shadow glows and is soft.
        var rough = 0.62;
        @if(VERTEX_TANGENTS)
        for (var k = 2u; k < 8u; k += 2u) {
            let here = places[k];
            if (all(in.uv > here.xy) && all(in.uv < here.zw)) {
                let there = places[k + 1u];
                let scale = (there.zw - there.xy) / (here.zw - here.xy);
                let at = there.xy + (in.uv - here.xy) * scale;
                let step = 1.0 / f32(textureDimensions(page).x);
                let dx = right * scale;
                let dy = down * scale;
                let c = textureSampleGrad(page, page_sampler, at, dx, dy).rg;
                let r = textureSampleGrad(page, page_sampler, at + vec2<f32>(step, 0.0), dx, dy).g;
                let u = textureSampleGrad(page, page_sampler, at - vec2<f32>(0.0, step), dx, dy).g;
                p.material.base_color = vec4<f32>(p.material.base_color.rgb * (2.0 * c.r * c.r), p.material.base_color.a);
                let T = normalize(in.world_tangent.xyz);
                let B = in.world_tangent.w * cross(N, T);
                p.N = normalize(N + (T * (c.g - r) + B * (c.g - u)) * 0.8);
                rough = clamp(0.6 + (0.5 - c.g) * 0.4, 0.5, 0.78);
            }
        }
        // Blood under brown skin: less orange than the pictures' lamps made it.
        p.material.base_color = vec4<f32>(mix(vec3<f32>(luma(p.material.base_color.rgb)), p.material.base_color.rgb, 0.76), p.material.base_color.a);
        let facing = dot(N, sun);
        let edge = smoothstep(-0.35, 0.05, facing) * smoothstep(0.65, 0.05, facing);
        p.N = shaded(normalize(p.N + sun * 0.22 * edge), p.V, sun);
        p.material.base_color = vec4<f32>(p.material.base_color.rgb * mix(vec3<f32>(1.0), vec3<f32>(1.22, 0.95, 0.88), edge), p.material.base_color.a);
        p.material.perceptual_roughness = rough;
        // Nothing shines in a mouth.
        p.material.reflectance = vec3<f32>(0.35 * smoothstep(0.006, 0.02, luma(p.material.base_color.rgb)));
        // The back of the skin is only ever seen through an open mouth, whose own lining has holes: the dark in there.
        if (!front) {
            p.material.base_color = vec4<f32>(0.006, 0.002, 0.002, 1.0);
            p.material.perceptual_roughness = 1.0;
            p.material.reflectance = vec3<f32>(0.0);
        }
        p.specular_occlusion = 0.5;
        // In the shade a face still gets what the ground and walls round it throw back.
        p.diffuse_occlusion *= vec3<f32>(1.5, 1.38, 1.3);
    } else if (kind < 0.6) {
        p.material.perceptual_roughness = 0.74;
        p.material.reflectance = vec3<f32>(0.22);
        p.specular_occlusion = 0.4;
    } else {
        for (var k = 0u; k < 2u; k++) {
            // An eye, in breadths of its iris from the middle: right and up as its picture is.
            let d = (in.uv - places[k].xy) / places[k].zw * vec2<f32>(1.0, -1.0);
            let r = length(d);
            if (r < 2.6) {
                p = eye(p, in, d, r, N, sun);
            }
        }
    }
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(p, apply_pbr_lighting(p));
    return out;
}

fn eye(input: pbr_types::PbrInput, in: VertexOutput, d: vec2<f32>, r: f32, N: vec3<f32>, sun: vec3<f32>) -> pbr_types::PbrInput {
    var p = input;
    var T = vec3<f32>(1.0, 0.0, 0.0);
    var B = vec3<f32>(0.0, 1.0, 0.0);
    @if(VERTEX_TANGENTS) {
        T = normalize(in.world_tangent.xyz);
        B = in.world_tangent.w * cross(N, T);
    }
    // The iris lies behind the cornea: seen from the side, it moves.
    let view = vec2<f32>(dot(p.V, T), dot(p.V, B)) / max(dot(p.V, N), 0.35);
    let inside = 1.0 - smoothstep(0.86, 1.04, r);
    let q = d - view * 0.3 * inside;
    let s = length(q);
    let turn = atan2(q.y, q.x);
    let threads = 0.5 + 0.22 * sin(turn * 47.0 + 3.0 * sin(turn * 9.0)) + 0.18 * sin(turn * 83.0 + s * 9.0) + 0.1 * sin(turn * 23.0 - s * 14.0);
    // Light that comes in on one side falls on the far one.
    let through = clamp(0.75 - 0.6 * dot(q, vec2<f32>(dot(sun, T), dot(sun, B))), 0.3, 1.6);
    var iris = mix(vec3<f32>(0.014, 0.006, 0.004), vec3<f32>(0.070, 0.028, 0.012), threads * smoothstep(1.0, 0.45, s)) * through;
    iris *= smoothstep(1.08, 0.8, s);
    iris = mix(vec3<f32>(0.003), iris, smoothstep(0.34, 0.42, s));
    // The white is never white: warm, veined, and darker toward the lids.
    let white = p.material.base_color.rgb * vec3<f32>(0.80, 0.70, 0.64);
    let ring = smoothstep(1.35, 1.0, r);
    var c = mix(white * mix(1.0, 0.62, ring), iris, inside);
    c *= 1.0 - 0.6 * smoothstep(0.25, 1.15, d.y); // the upper lid's shade
    p.material.base_color = vec4<f32>(c, 1.0);
    p.material.perceptual_roughness = 0.09;
    p.material.reflectance = vec3<f32>(0.42);
    p.N = shaded(normalize(N + (T * d.x + B * d.y) * 0.16 * smoothstep(1.25, 0.7, r)), p.V, sun); // the cornea stands out
    return p;
}
