import bevy_pbr::render::mesh_view_bindings::{view, globals};

struct Rain {
    light: vec4<f32>, // the drops' colour; how hard it rains
    wind: vec4<f32>,  // how far it has carried the drops (x, z), and how fast it carries them now
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> rain: Rain;

struct Streak {
    @builtin(position) position: vec4<f32>,
    @location(0) across: vec2<f32>,
    @location(1) shade: f32,
}

const BOX: vec3<f32> = vec3<f32>(26.0, 16.0, 26.0);

// `position` is a drop's place in a box that repeats round the camera; `uv` its corner: across the streak and along it.
@vertex
fn vertex(@location(0) position: vec3<f32>, @location(2) uv: vec2<f32>) -> Streak {
    var out: Streak;
    let eye = view.world_position;
    let kind = fract(position.x * 7.31 + position.z * 3.77);
    let speed = 8.5 + 2.5 * kind;
    let fall = vec3<f32>(rain.wind.z, -speed, rain.wind.w);
    let p = position * BOX + vec3<f32>(rain.wind.x, -speed * globals.time, rain.wind.y);
    let near = (fract((p - eye) / BOX + 0.5) - 0.5) * BOX;
    let d = length(near);
    let along = normalize(fall);
    // This way round, or every drop shows its back and is culled.
    let side = normalize(cross(near + vec3<f32>(0.001, 0.0, 0.0), along));
    // Never thinner than about a pixel: thinner drops fade instead.
    let width = max(0.0045, d * 0.0011);
    let at = eye + near + side * (uv.x * width) + along * (uv.y * 0.26);
    out.position = view.clip_from_world * vec4<f32>(at, 1.0);
    // Fewer drops when it rains less.
    if kind > rain.light.w { out.position = vec4<f32>(0.0, 0.0, -1.0, 1.0); }
    out.across = uv;
    out.shade = smoothstep(0.5, 1.6, d) * smoothstep(13.0, 8.0, d) * 0.0045 / width;
    return out;
}

@fragment
fn fragment(in: Streak) -> @location(0) vec4<f32> {
    let edge = 1.0 - in.across.x * in.across.x;
    return vec4<f32>(rain.light.rgb, edge * smoothstep(1.0, 0.2, abs(in.across.y)) * in.shade * 0.75);
}
