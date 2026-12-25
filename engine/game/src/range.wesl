
// What the sky and the ground's air share, added to both sky.wesl and weather.wesl: the cloud round the snow range
// has to run on from the peaks into the sky behind them, so both draw it by direction alone.

fn air_hash(p: vec2<f32>) -> vec2<f32> {
    var q = fract(vec3<f32>(p.xyx) * vec3<f32>(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yzx + 33.33);
    return fract((q.xx + q.yz) * q.zy);
}

fn air_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let s = f * f * (3.0 - 2.0 * f);
    let a = mix(air_hash(i).x, air_hash(i + vec2<f32>(1.0, 0.0)).x, s.x);
    let b = mix(air_hash(i + vec2<f32>(0.0, 1.0)).x, air_hash(i + vec2<f32>(1.0, 1.0)).x, s.x);
    return mix(a, b, s.y);
}

// Cloud banks along the snow range toward `d`, `veil` 0 (none) to 1 (the range is gone): how thick, and how sunlit.
// They stay in place and grow and tear open as `veil` changes, so every player sees the same ones.
fn air_range(d: vec3<f32>, veil: f32, sunward: vec2<f32>) -> vec2<f32> {
    let flat = length(d.xz) + 1e-5;
    let up = d.y / flat;
    let north = smoothstep(0.05, 0.55, -d.z / flat);
    if veil < 0.03 || north <= 0.0 || up < 0.0 || up > 0.42 { return vec2<f32>(0.0); }
    let across = atan2(d.x, -d.z);
    // Flat below, heaped above.
    let p = vec2<f32>(across * 7.0 + 40.0, up * 24.0 + 3.0);
    let broad = air_noise(p);
    let heap = air_noise(p * 2.3 + 11.0);
    let fine = air_noise(p * 5.1 + 5.0) * 0.6 + air_noise(p * 11.0) * 0.4;
    let f = broad * 0.5 + heap * 0.3 + fine * 0.2;
    let belt = smoothstep(0.015, 0.07, up) * smoothstep(0.40, 0.12, up);
    let edge = mix(0.86, 0.02, veil) + (1.0 - belt) * 0.45;
    let thick = smoothstep(edge, edge + 0.2, f) * north;
    // Lit from the sun's side and from above.
    let side = sign(sunward.x * -d.z + sunward.y * d.x);
    let g = air_noise(p * 2.3 + 11.0 + vec2<f32>(side * 0.35, 0.45)) * 0.6 + broad * 0.4;
    return vec2<f32>(thick, clamp(0.55 + (heap * 0.6 + broad * 0.4 - g) * 1.6 + (fine - 0.5) * 0.35, 0.0, 1.0));
}

fn air_range_colour(sunny: f32, key: vec3<f32>, haze: vec3<f32>) -> vec3<f32> {
    return mix(haze * 0.78, key * 0.5 + haze * 0.55, sunny);
}
