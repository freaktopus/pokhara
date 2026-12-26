import bevy_pbr::render::mesh_view_bindings::view;

struct Look {
    sun: vec4<f32>,     // toward it; how dark it is
    moon: vec4<f32>,    // toward it; how much of it is lit
    zenith: vec4<f32>,  // colour overhead; sidereal time
    haze: vec4<f32>,    // colour at the horizon away from the sun; cloud cover
    sunward: vec4<f32>, // and toward the sun; haze
    lit: vec4<f32>,     // clouds in the sun; how far they have drifted
    dark: vec4<f32>,    // clouds in shade; rain
    key: vec4<f32>,     // the sun's or the moon's light; how much detail (0..2), plus how far cloud hides the snow range
    bolt: vec4<f32>,    // lightning: the way to it (x, z), how high its cloud stands (tangent), how bright it is now
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> look: Look;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var clouds: texture_2d<f32>; // two cloud banks, streaks, dust
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var clouds_sampler: sampler;

struct Corner {
    @builtin(position) position: vec4<f32>,
    @location(0) ray: vec3<f32>,
}

@vertex
fn vertex(@location(0) position: vec3<f32>) -> Corner {
    var out: Corner;
    out.position = vec4<f32>(position.xy, 0.0, 1.0); // as far as depth goes
    // By way of the view's own space: a point just before the lens, kilometres from the world's middle, is only good to a
    // millimetre, and the whole sky trembled by it as the camera moved.
    let near = view.view_from_clip * vec4<f32>(position.xy, 1.0, 1.0);
    out.ray = (view.world_from_view * vec4<f32>(near.xyz / near.w, 0.0)).xyz;
    return out;
}

fn hash(p: vec3<f32>) -> vec3<f32> {
    var q = fract(p * vec3<f32>(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yxz + 33.33);
    return fract((q.xxy + q.yxx) * q.zyx);
}

// One star at most in each cell of a grid on the faces of a cube round the sky; `s` its cells across. A star is a
// pixel or so wide whatever the lens, and the few bright ones are bigger and coloured by their heat.
fn stars(d: vec3<f32>, s: f32, pixel: f32) -> vec3<f32> {
    let a = abs(d);
    var face = vec3<f32>(d.y / a.x, d.z / a.x, sign(d.x));
    if a.y > a.x && a.y > a.z { face = vec3<f32>(d.x / a.y, d.z / a.y, 2.0 * sign(d.y)); }
    else if a.z > a.x { face = vec3<f32>(d.x / a.z, d.y / a.z, 3.0 * sign(d.z)); }
    let g = face.xy * s;
    let cell = floor(g);
    let h = hash(vec3<f32>(cell + 200.0, face.z * 17.0 + s));
    let k = hash(vec3<f32>(cell.yx + 91.0, face.z * 5.0 + s * 1.7));
    let off = length(g - cell - (0.2 + 0.6 * h.xy)) / s;
    let bright = pow(h.z, 22.0); // many faint, few bright
    let width = pixel * (0.52 + 0.6 * bright);
    let tint = mix(vec3<f32>(1.0, 0.72, 0.48), vec3<f32>(0.68, 0.82, 1.0), k.x);
    return tint * (bright * 1.0 + 0.022 + 0.05 * h.z * h.z * h.z) * exp(-off * off / (width * width)) * step(0.45, k.y);
}

@fragment
fn fragment(in: Corner) -> @location(0) vec4<f32> {
    let d = normalize(in.ray);
    let up = max(d.y, 0.0);
    let night = look.sun.w;
    let cover = look.haze.w;
    let shut = smoothstep(0.55, 0.95, cover);
    let flat = normalize(d.xz + vec2<f32>(1e-5, 0.0));
    let toward = dot(flat, normalize(look.sun.xz + vec2<f32>(1e-5, 0.0))) * 0.5 + 0.5;
    // As the sun goes down its gold sinks to a band along the horizon, and the blue comes down to meet it.
    let sunk = smoothstep(0.17, -0.05, look.sun.y);
    let horizon = mix(look.haze.rgb, look.sunward.rgb, toward * toward * toward * mix(1.0, exp(-5.0 * up), sunk));
    var c = mix(horizon, look.zenith.rgb, pow(up, mix(0.42, 1.6, shut)));
    // As the sun goes under, the Earth's own shadow rises opposite it, blue under a band of pink.
    let low = smoothstep(-0.10, -0.03, look.sun.y) * smoothstep(0.09, 0.0, look.sun.y) * (1.0 - shut);
    let band = (up - 0.13 - look.sun.y * 0.9) / 0.075;
    c += vec3<f32>(0.19, 0.065, 0.085) * low * exp(-band * band) * smoothstep(0.55, 0.0, toward);

    // The heavens, turned about the pole star.
    let space = smoothstep(-0.10, -0.21, look.sun.y) * (1.0 - shut) * smoothstep(0.03, 0.55, up) * (1.0 - 0.6 * look.sunward.w);
    let pixel = length(fwidth(d)) * 0.62;
    if space > 0.01 {
        const LAT: vec2<f32> = vec2<f32>(0.4726, 0.8813); // sine and cosine of 28.2° north
        let north = -d.z;
        let pole = d.y * LAT.x + north * LAT.y;
        let south = d.y * LAT.y - north * LAT.x;
        let turn = vec2<f32>(cos(look.zenith.w), sin(look.zenith.w));
        let e = vec3<f32>(south * turn.x - d.x * turn.y, south * turn.y + d.x * turn.x, pole);
        var heavens = stars(e, 34.0, pixel) + stars(e, 71.0, pixel) * 0.55;
        // The Milky Way: the galaxy's plane, brightest toward its middle, split by dust.
        let off = dot(e, vec3<f32>(-0.8677, -0.1981, 0.4560));
        let core = dot(e, vec3<f32>(-0.0549, -0.8734, -0.4838)) * 0.5 + 0.5;
        let dust = textureSampleLevel(clouds, clouds_sampler, e.xy * 0.6 + e.z * vec2<f32>(0.31, 0.47), 0.0);
        let way = exp(-off * off * 26.0) * (0.35 + 0.9 * core * core) * smoothstep(0.15, 0.75, dust.r + 0.25 - 0.55 * exp(-off * off * 500.0) * dust.g);
        heavens += vec3<f32>(0.050, 0.054, 0.074) * way;
        c += heavens * space;
    }

    // The sun, and the glow of the air round it.
    let cs = dot(d, look.sun.xyz);
    let day = (1.0 - night * night) * (1.0 - shut);
    let glare = look.sunward.rgb * (pow(max(cs, 0.0), 6.0) * 0.18 + pow(max(cs, 0.0), 90.0) * 0.5 + pow(max(cs, 0.0), 1500.0) * 1.6);
    c += glare * day;
    var disc = look.key.rgb * 6.5 * smoothstep(0.999955, 0.999972, cs) * day;

    // The moon at its true size and a half, lit from where the sun is.
    let cm = dot(d, look.moon.xyz);
    let risen = smoothstep(-0.02, 0.05, look.moon.y) * (1.0 - shut);
    c += vec3<f32>(0.055, 0.075, 0.11) * risen * night * look.moon.w * (pow(max(cm, 0.0), 40.0) * 0.5 + pow(max(cm, 0.0), 1200.0) * 1.6);
    const R: f32 = 0.0070;
    if cm > 0.9999 && risen > 0.0 {
        let side = normalize(cross(look.moon.xyz, vec3<f32>(0.0, 1.0, 0.0)));
        let p = vec2<f32>(dot(d, side), dot(d, cross(side, look.moon.xyz))) / R;
        let r = dot(p, p);
        if r < 1.0 {
            let n = normalize(side * p.x + cross(side, look.moon.xyz) * p.y - look.moon.xyz * sqrt(1.0 - r));
            let seas = textureSampleLevel(clouds, clouds_sampler, p * 0.09 + 0.37, 1.0).r;
            let face = smoothstep(-0.03, 0.12, dot(n, look.sun.xyz)) * (0.55 + 0.6 * smoothstep(0.35, 0.6, seas));
            let shown = smoothstep(1.0, 0.9, r) * risen;
            disc += vec3<f32>(1.75, 1.66, 1.45) * face * shown * mix(0.18, 1.0, night);
            c *= 1.0 - shown * night * 0.8;
        }
    }

    // Clouds: banks of cumulus, thicker low and to the south, lit from the sun's side, and thin streaks above them.
    if up > 0.002 {
        let drift = look.lit.w;
        let plane = d.xz / (up + 0.09) * 1.15;
        let bend = textureSampleLevel(clouds, clouds_sampler, plane * 0.021 + drift * 0.3, 0.0).gr;
        let at = plane * 0.115 + (bend - 0.5) * 0.09 + vec2<f32>(drift, drift * 0.35);
        let fine = textureSample(clouds, clouds_sampler, at * 4.3).g;
        let f = textureSample(clouds, clouds_sampler, at).r * 0.84 + fine * 0.16;
        let s = normalize(look.sun.xz + vec2<f32>(1e-5, 0.0));
        let g = textureSampleLevel(clouds, clouds_sampler, at + s * 0.022, 0.0).r * 0.84 + fine * 0.16;
        let south = flat.y * 0.5 + 0.5;
        let edge = mix(0.79, 0.24, cover) - 0.05 * south + 0.05 * up;
        let thick = smoothstep(edge, edge + 0.17, f) * smoothstep(0.002, 0.05, up);
        let sunny = clamp(0.5 + (f - g) * 5.5 - thick * 0.25, 0.0, 1.0) * (1.0 - shut);
        // Thin cloud before the sun or the moon glows.
        let through = pow(max(cs, 0.0), 24.0) * (1.0 - night) * (1.0 - thick * 0.7);
        var bank = mix(look.dark.rgb * (1.0 - 0.35 * shut * smoothstep(0.45, 0.8, f)), look.lit.rgb, sunny) + look.sunward.rgb * through * 0.7 * (1.0 - shut);
        // Those far off fade into the haze like everything else.
        bank = mix(horizon, bank, smoothstep(0.0, mix(0.22, 0.5, shut), up) * mix(0.75, 1.0, shut) + 0.25 * (1.0 - shut));
        let streak = textureSample(clouds, clouds_sampler, vec2<f32>(plane.x * 0.045 + plane.y * 0.03, plane.y * 0.10 - plane.x * 0.02) + bend * 0.12 + drift * 0.5).b;
        let thin = smoothstep(0.5, 0.95, streak) * smoothstep(0.42, 0.62, bend.x) * 0.55 * min(up * 3.0, 1.0) * (1.0 - shut);
        c = mix(c, look.lit.rgb * 0.85, thin);
        c = mix(c, bank, thick);
        disc *= (1.0 - thick) * (1.0 - thin);
    }
    // Cloud round the snow range, as on the peaks themselves (weather.wesl).
    let range = air_range(d, fract(look.key.w), normalize(look.sun.xz + vec2<f32>(1e-5, 0.0)));
    c = mix(c, air_range_colour(range.y, look.key.rgb, horizon), range.x);
    disc *= 1.0 - range.x;
    // Under rain cloud the hills and the low sky are one grey: no ridge may stand out against it.
    c = mix(c, horizon * 0.97, shut * smoothstep(0.55, 0.2, up));
    c += disc;
    if look.bolt.w > 0.0 {
        // Lightning lights its cloud from within, and its channel runs crookedly down to the hills.
        let way = look.bolt.xy;
        let high = d.y / (length(d.xz) + 1e-5);
        let ahead = dot(flat, way);
        let aside = (flat.x * way.y - flat.y * way.x) / look.bolt.z;
        let glow = exp(-aside * aside * 0.5) * exp(-abs(high / look.bolt.z - 1.1) * 1.4);
        var channel = 0.0;
        if ahead > 0.0 && high < look.bolt.z {
            let y = high / look.bolt.z;
            let seed = way * 91.0;
            let bend = (air_noise(vec2<f32>(y * 4.0, seed.x)) - 0.5) * 0.5 + (air_noise(vec2<f32>(y * 17.0, seed.y)) - 0.5) * 0.13;
            channel = exp(-abs(aside - bend) * 95.0) + 0.12 * exp(-abs(aside - bend) * 14.0);
        }
        c += vec3<f32>(0.72, 0.78, 1.0) * look.bolt.w * (0.10 + max(ahead, 0.0) * (0.8 * glow + 3.0 * channel));
    }
    return vec4<f32>(c, 1.0);
}
