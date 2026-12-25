// The air and the weather for every lit surface. weather.rs adds this file to Bevy's own pbr_functions.wesl, where
// each material's shading passes through, so no material needs to know about it.
//
// The view's fog settings carry the numbers (weather.rs `Air::fog`):
//   base_color: haze away from the sun; how thick the haze is, per metre
//   directional_light_color: haze toward the sun; how thick the mist is, per metre
//   directional_light_exponent: the lake's level, where the mist lies
//   be: how dark it is, how wet the ground is, how hard it rains
//   bi: the height the hills' shade reaches, the clouds' base (whole metres) plus how far cloud hides the snow range, the
//     sun's compass bearing
// and the ambient light's alpha: how much detail the machine affords (0..2), plus the share of windows with a light on.

const CITY_TEXEL: f32 = 7.2; // metres a texel; as in weather.rs

// How much of the sun's (or moon's) light reaches height `y`: as the sun goes down the hills' shade climbs from the
// valley floor, and the snow peaks keep the last of it. Up there, over most of the air, it is brighter too, most of all
// while the valley is still in shade: the first light on the snow outshines everything below.
fn air_sunlit(y: f32) -> f32 {
    let shade = view_bindings::fog.bi.x;
    return smoothstep(-130.0, 130.0, y - shade) * (1.0 + mix(0.1, 1.1, smoothstep(900.0, 2200.0, shade)) * smoothstep(2500.0, 5000.0, y));
}

// Street and shop light at `p`, baked over the whole city: its strength, and the ground's height there.
// None until the map has loaded: a view without it has nothing bound there, and the whole surface would fail to draw.
@if(!ENVIRONMENT_MAP)
fn air_lamps(p: vec2<f32>) -> vec2<f32> { return vec2<f32>(0.0); }
@if(ENVIRONMENT_MAP)
fn air_lamps(p: vec2<f32>) -> vec2<f32> {
    let side = f32(textureDimensions(view_bindings::diffuse_environment_map).x);
    let t = p / (CITY_TEXEL * (side - 2.0));
    let face = floor(t);
    if side < 2.0 || any(face < vec2<f32>(0.0)) || face.x > 2.0 || face.y > 1.0 { return vec2<f32>(0.0); }
    // The map lies on a cube map's faces, three across and two down: the way from the cube's middle to the spot.
    let q = ((t - face) * (side - 2.0) + 1.0) / side * 2.0 - 1.0;
    let k = face.y * 3.0 + face.x;
    var way = vec3<f32>(1.0, -q.y, -q.x);
    if k == 1.0 { way = vec3<f32>(-1.0, -q.y, q.x); }
    else if k == 2.0 { way = vec3<f32>(q.x, 1.0, q.y); }
    else if k == 3.0 { way = vec3<f32>(q.x, -1.0, -q.y); }
    else if k == 4.0 { way = vec3<f32>(q.x, -q.y, 1.0); }
    else if k == 5.0 { way = vec3<f32>(-q.x, -q.y, -1.0); }
    return textureSampleLevel(view_bindings::diffuse_environment_map, view_bindings::environment_map_sampler, way, 0.0).rg;
}

// Rings where drops land: the slope of the water at `p` (metres).
fn air_drops(p: vec2<f32>, seed: f32) -> vec2<f32> {
    let t = view_bindings::globals.time * 1.7;
    let cell = floor(p);
    let h = air_hash(cell + seed);
    let turn = t + h.x * 7.0;
    let age = fract(turn);
    let at = 0.3 + 0.4 * air_hash(cell + floor(turn) * 3.7 + seed);
    let to = p - cell - at;
    let r = length(to) + 1e-4;
    let wave = sin((r - age * 0.42) * 62.0) * smoothstep(0.07, 0.0, abs(r - age * 0.42)) * (1.0 - age);
    return to / r * wave * smoothstep(0.5, 0.35, r);
}

// The surface as the weather and the hour leave it: wet, rippled, and lit by the lamps round it.
fn air_soak(dry: pbr_types::PbrInput) -> pbr_types::PbrInput {
    var p = dry;
    let night = view_bindings::fog.be.x;
    let wet = view_bindings::fog.be.y;
    let rain = view_bindings::fog.be.z;
    let at = p.world_position.xyz;
    let far = distance(at, view_bindings::view.world_position);
    let up = p.world_normal.y;
    let glossy = p.material.perceptual_roughness < 0.2;
    let own = p.material.base_color.rgb;
    // By moonlight an eye sees shapes, hardly colours.
    p.material.base_color = vec4<f32>(mix(own, vec3<f32>(dot(own, vec3<f32>(0.3, 0.55, 0.15))), 0.55 * night), p.material.base_color.a);
    if wet > 0.01 && !glossy {
        // Wet stone and soil go dark; water stands where the ground dips.
        let open = smoothstep(0.35, 0.85, up);
        let soak = wet * (0.25 + 0.75 * open);
        let near = 1.0 - smoothstep(35.0, 130.0, far);
        let level = smoothstep(0.985, 0.998, up);
        var dip = 0.35;
        if near > 0.0 && level > 0.0 { dip = mix(0.35, air_noise(at.xz * 0.42) * 0.62 + air_noise(at.xz * 1.7 + 9.0) * 0.38, near); }
        let pool = smoothstep(0.66 - 0.2 * wet, 0.74 - 0.2 * wet, dip) * level * smoothstep(0.3, 0.8, wet) * near;
        p.material.base_color = vec4<f32>(p.material.base_color.rgb * mix(1.0, mix(0.52, 0.38, pool), soak), p.material.base_color.a);
        let rough = p.material.perceptual_roughness;
        p.material.perceptual_roughness = mix(mix(rough, min(rough, 0.36), wet * open * near), 0.16, pool);
        p.N = normalize(mix(p.N, vec3<f32>(0.0, 1.0, 0.0), pool));
    }
    if rain > 0.02 && up > 0.9 && p.material.perceptual_roughness < 0.2 && far < 45.0 && view_bindings::lights.ambient_color.a >= 1.0 {
        let slope = air_drops(at.xz * 2.1, 0.0) + air_drops(at.xz * 2.9 + 17.3, 5.0);
        p.N = normalize(p.N + vec3<f32>(slope.x, 0.0, slope.y) * 0.34 * min(rain * 1.6, 1.0) * (1.0 - far / 45.0));
    }

    // What shines by itself: its exposure weight says when. 0 is a lamp that is always on (and stands out more to an eye used to the dark), 0.5 one that comes on with
    // the night, 1 the day's light through a leaf.
    let kind = p.material.emissive.a;
    let gain = select(select(night, 1.0 - night * 0.97, kind > 0.75), 1.0 + night, kind < 0.25);
    var shine = p.material.emissive.rgb * gain;
    if night > 0.02 {
        let lamp = air_lamps(at.xz);
        // Lamps hang 7 m up: they light the street and the ground floors, and little above. Real lights take over the
        // detail close to the player.
        let height = max(at.y - lamp.y - 3.0, 0.0) / 4.5;
        let light = 2.0 * lamp.x * exp(-height) * (0.62 + 0.38 * p.N.y);
        let tint = mix(vec3<f32>(1.0, 0.60, 0.27), vec3<f32>(0.86, 0.90, 1.0), smoothstep(0.52, 0.62, air_noise(at.xz * 0.013)));
        shine += own * mix(1.0, 0.5, wet) * tint * light * night * mix(0.5, 1.0, smoothstep(15.0, 70.0, far));
        if wet > 0.05 && up > 0.8 && far < 260.0 && view_bindings::lights.ambient_color.a >= 2.0 {
            // Wet streets mirror the lit fronts ahead as a long soft streak.
            let ahead = -normalize(p.V.xz + 1e-5) * min(3.0 + far * 0.35, 26.0);
            let mirror = pow(1.0 - clamp(p.V.y, 0.0, 1.0), 4.0) * smoothstep(0.55, 0.05, p.material.perceptual_roughness);
            shine += tint * air_lamps(at.xz + ahead).x * mirror * wet * night * 0.5;
        }
    }
    p.material.emissive = vec4<f32>(shine, 0.0);
    return p;
}

// Metres of air between heights `a` and `b` over a path `d` long, as thick as at `base`, thinning by e each `h` up.
fn air_path(d: f32, a: f32, b: f32, base: f32, h: f32) -> f32 {
    let ka = exp(-max((a - base) / h, -0.4));
    let kb = exp(-max((b - base) / h, -0.4));
    let climb = (b - a) / h;
    if abs(climb) < 0.02 { return d * ka; }
    return d * clamp((ka - kb) / climb, 0.0, 1.5);
}

fn air_fog(input: vec4<f32>, at: vec3<f32>, eye: vec3<f32>) -> vec4<f32> {
    let fog = view_bindings::fog;
    let to = at - eye;
    let d = length(to);
    let bearing = vec2<f32>(sin(fog.bi.z), -cos(fog.bi.z));
    let toward = dot(normalize(to.xz + 1e-5), bearing) * 0.5 + 0.5;
    let tint = mix(fog.base_color.rgb, fog.directional_light_color.rgb, toward * toward * toward);
    // The valley's haze, thinning with height: far hills go blue while the peaks above it stay clear.
    let clear = exp(-air_path(d, eye.y, at.y, 800.0, 620.0) * fog.base_color.a);
    var c = mix(tint, input.rgb, clear);
    if fog.directional_light_color.a > 0.0 {
        // Morning mist: a thin sheet lying on the lake, torn and slowly moving.
        let t = view_bindings::globals.time * 0.004;
        let torn = 0.35 + 1.3 * air_noise(at.xz * 0.0045 + t) * (0.5 + air_noise(at.xz * 0.017 - t * 2.0));
        let sheet = exp(-air_path(d, eye.y, at.y, fog.directional_light_exponent, 7.0) * fog.directional_light_color.a * torn);
        c = mix(mix(tint, vec3<f32>(dot(tint, vec3<f32>(0.33))), 0.3) * 1.08, c, sheet);
    }
    // Cloud round the snow range, the same one the sky behind it shows (sky.wesl).
    let base = floor(fog.bi.y);
    if d > 9000.0 {
        let bank = air_range(to / d, fract(fog.bi.y), bearing);
        if bank.x > 0.0 {
            let key = view_bindings::lights.directional_lights[0].color.rgb * view_bindings::view.exposure / 3.14159;
            c = mix(c, air_range_colour(bank.y, key * air_sunlit(at.y), tint), bank.x * smoothstep(9000.0, 14000.0, d));
        }
    }
    // Rain clouds sit on the hills and hide everything above their base.
    if at.y > base - 150.0 && d > 300.0 {
        let torn = air_noise(at.xz * 0.0021 + view_bindings::globals.time * 0.01) + 0.5 * air_noise(at.xz * 0.0075 - view_bindings::globals.time * 0.013);
        let in_cloud = smoothstep(-90.0, 160.0, at.y - base + (torn - 0.75) * 260.0) * smoothstep(300.0, 1400.0, d);
        c = mix(c, tint * 0.97, in_cloud);
    }
    return vec4<f32>(c, input.a);
}
