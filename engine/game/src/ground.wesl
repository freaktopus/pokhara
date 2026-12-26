import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing, air_hash},
    pbr_bindings::{normal_map_texture, normal_map_sampler},
    mesh_view_bindings::view,
};

// Canopy contrast, field contrast, dry-season grade, how far bare ground greys.
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> soil: vec4<f32>;
// x: the lake's level; y: how far from the eye the photographed ground reaches (m).
@group(constants::MATERIAL_BIND_GROUP) @binding(107) var<uniform> shore: vec4<f32>;
// The street surfaces (textures.rs `Skin`): grass, dirt, gravel and forest floor are photographed here.
@group(constants::MATERIAL_BIND_GROUP) @binding(108) var surfaces: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(109) var surfaces_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(110) var relief: texture_2d_array<f32>;

const GRASS: i32 = 8;
const DIRT: i32 = 9;
const GRAVEL: i32 = 10;
const FOREST: i32 = 11;

fn lum(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

struct Photo {
    colour: vec3<f32>, // over the layer's own average brightness
    relief: vec3<f32>, // normal x and y, roughness
}

// `weight` of a layer at `uv` metres (two metres a repeat), added to `sum`; nothing is read for a layer that isn't there.
fn lay(sum: Photo, k: i32, weight: f32, tint: vec3<f32>, uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> Photo {
    if weight < 0.02 {
        return sum;
    }
    let c = textureSampleGrad(surfaces, surfaces_sampler, uv * 0.5, k, dx * 0.5, dy * 0.5);
    // Relief from a mip as coarse as the pixel is long: it flattens out with distance instead of glittering.
    let r = textureSampleLevel(relief, surfaces_sampler, uv * 0.5, k, log2(max(length(dx), length(dy)) * 128.0)).rg;
    return Photo(sum.colour + c.rgb * tint * weight, sum.relief + vec3<f32>(r * 2.0 - 1.0, c.a) * weight);
}

// The roof of a closed wood seen from outside, `s` metres a crown: the way the nearest crown bulges (x, z), and how far up
// it the spot lies, 0 in the dark between crowns to 1 on top; each crown's own tone last.
fn crown(at: vec2<f32>, s: f32) -> vec4<f32> {
    let q = at / s;
    let cell = floor(q);
    var best = vec4<f32>(0.0, 0.0, 9.0, 0.0);
    for (var j = -1; j <= 1; j++) {
        for (var i = -1; i <= 1; i++) {
            let c = cell + vec2<f32>(f32(i), f32(j));
            let h = air_hash(c);
            let to = q - c - 0.15 - 0.7 * h;
            // Crowns differ in size: the big ones stand over the small.
            let d = dot(to, to) - 0.22 * h.x;
            if d < best.z { best = vec4<f32>(to, d, h.y); }
        }
    }
    return vec4<f32>(best.xy, 1.0 - smoothstep(-0.2, 0.42, best.z), best.w);
}

@fragment
fn fragment(v: VertexOutput, @builtin(front_facing) front: bool) -> FragmentOutput {
    var p = pbr_input_from_standard_material(v, front);
    let c = p.material.base_color.rgb;
    // The satellite colour says what grows here: woodland is dark and green over red, fields lighter.
    let lum0 = dot(c, vec3<f32>(0.3, 0.55, 0.15));
    let green = clamp((c.g - c.r) * 14.0, 0.0, 1.0);
    let wood = green * (1.0 - smoothstep(0.075, 0.14, lum0));
    let field = green * (1.0 - wood);
    // Crowns, clumps and stands from the normal map's alpha at three scales (96 m, about 450 m and 2 km tiles).
    // Each averages to 0.5 in its own mips, so a scale fades out on its own once it is finer than a pixel.
    let a = textureSample(normal_map_texture, normal_map_sampler, v.uv_b).a;
    let b = textureSample(normal_map_texture, normal_map_sampler, v.uv_b * 0.213 + vec2<f32>(0.37, 0.61)).a;
    let d = textureSample(normal_map_texture, normal_map_sampler, v.uv_b * 0.047 + vec2<f32>(0.71, 0.19)).a;
    let detail = (a - 0.5) * 0.9 + (b - 0.5) * 1.1 + (d - 0.5) * 0.8;
    // November: the rice is in, terraces are straw and olive rather than the monsoon green the composite shows.
    // Bare ground in town is concrete and dust: the composite's roofs tint it mauve up close.
    // Woodland is dark olive: the composite's shaded slopes read emerald, and are lighter than any wood.
    let woods = mix(c, lum0 * vec3<f32>(0.42, 0.46, 0.29), 0.92 * wood);
    let dry = mix(mix(woods, lum0 * vec3<f32>(0.68, 0.55, 0.30), soil.z * field), lum0 * vec3<f32>(0.98, 0.92, 0.82), soil.w * (1.0 - green));
    let k = 1.0 + detail * mix(soil.y, soil.x, wood);
    var albedo = max(dry * k, vec3<f32>(0.0));

    // A wood from a way off is its crowns: domes lit on one side, dark between. Big ones carry on where the small ones
    // are finer than a pixel; `trees.rs` stands real pictures of trees among them.
    let away = distance(v.world_position.xyz, view.world_position);
    let pixel = max(length(dpdx(v.world_position.xyz)), length(dpdy(v.world_position.xyz)));
    let small = 1.0 - smoothstep(2.0, 3.5, pixel);
    let large = 1.0 - smoothstep(6.0, 20.0, pixel);
    // Along the slope there is nothing to see of them but their dark sides.
    let faced = smoothstep(0.08, 0.4, dot(normalize(v.world_normal), normalize(view.world_position - v.world_position.xyz)));
    albedo *= mix(1.0, mix(0.55, 1.0, faced), wood);
    let canopy = wood * smoothstep(25.0, 90.0, away) * large * faced;
    if canopy > 0.02 {
        // Lifted by height too, or a cliff would stretch them into streaks.
        let on = v.world_position.xz + v.world_position.y * vec2<f32>(0.83, 0.71);
        var roof = vec4<f32>(0.0);
        if small < 1.0 { roof = crown(on + 40.0, 24.0) * vec4<f32>(0.6, 0.6, 0.7, 1.0) + vec4<f32>(0.0, 0.0, 0.15, 0.0); }
        if small > 0.0 { roof = mix(roof, crown(on, 8.5) * vec4<f32>(0.9, 0.9, 0.8, 1.0) + vec4<f32>(0.0, 0.0, 0.1, 0.0), small); }
        let bulge = roof.xy;
        let top = roof.z;
        let tone = roof.w;
        albedo *= mix(1.0, (0.30 + 1.15 * top) * (0.75 + 0.5 * tone), canopy);
        albedo *= mix(vec3<f32>(1.0), mix(vec3<f32>(0.92, 1.0, 1.0), vec3<f32>(1.14, 1.0, 0.8), tone), canopy);
        p.N = normalize(p.N + vec3<f32>(bulge.x, 0.0, bulge.y) * canopy);
    }

    // Near the eye the satellite's 8 m pixels give way to photographed ground of the same kind and brightness:
    // grass in fields and open ground, leaf litter under trees, dust and grit where it is bare.
    let wp = v.world_position.xyz;
    let uv = wp.xz;
    let dx = dpdx(uv);
    let dy = dpdy(uv);
    let near = 1.0 - smoothstep(shore.y * 0.45, shore.y, away);
    let above = wp.y - shore.x;
    if near > 0.0 {
        // Patches of worn earth wander through the grass, more of them where the satellite sees bare ground; mud and
        // stones on the lake's bank.
        let bank = 1.0 - smoothstep(0.25, 0.9, above);
        let worn = max(smoothstep(0.42, 0.68, (1.0 - green) * 0.62 + (b - 0.5) * 1.7 + (a - 0.5) * 1.3), bank);
        let grit = smoothstep(0.4, 0.7, d + (a - 0.5) + bank * 0.25);
        var q = Photo(vec3<f32>(0.0), vec3<f32>(0.0));
        q = lay(q, GRASS, (1.0 - worn) * (1.0 - wood), vec3<f32>(5.9, 6.4, 8.0), uv, dx, dy);
        q = lay(q, DIRT, worn * (1.0 - grit) * (1.0 - wood), vec3<f32>(5.0), uv + vec2<f32>(0.37, 0.11), dx, dy);
        q = lay(q, GRAVEL, worn * grit * (1.0 - wood), vec3<f32>(5.0), uv * 0.8, dx * 0.8, dy * 0.8);
        q = lay(q, FOREST, wood, vec3<f32>(11.1), uv, dx, dy);
        // The photographs bring their own colour; the satellite keeps the brightness and the broad hue, but for the
        // lake's darkness, which its pixels smear over the bank.
        let bright = lum(albedo);
        let held = clamp(bright, 0.075, 0.3);
        let tone = mix(vec3<f32>(held), albedo * held / max(bright, 1e-3), 0.35) * q.colour;
        // Grass is straw-tipped in the dry season, and earth redder underfoot than from space.
        albedo = mix(albedo, max(mix(vec3<f32>(lum(tone)), tone, 1.05), vec3<f32>(0.0)), near);
        p.material.perceptual_roughness = mix(p.material.perceptual_roughness, q.relief.z, near);
        p.N = normalize(p.N + vec3<f32>(q.relief.x, 0.0, -q.relief.y) * near * 0.9);
    }

    // The lake's edge: a dark wet band where the water meets the bank.
    let wet = 1.0 - smoothstep(0.02, 0.28, above);
    albedo *= 1.0 - 0.45 * wet;
    p.material.perceptual_roughness = mix(p.material.perceptual_roughness, 0.4, wet);
    p.material.base_color = vec4<f32>(albedo, p.material.base_color.a);
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(p, apply_pbr_lighting(p));
    return out;
}
