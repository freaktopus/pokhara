
// Shared by leaf.wesl and leaf_shadow.wesl, which this is appended to: where a leaf vertex goes. The whole part of its
// texture coordinate u says how it stands (trees.rs):
// 0 a card fixed in the world, its alpha how freely the wind moves it;
// 1 a spray of leaves turning to the view about `at`, half its width alpha × 4 m, so a crown is full from every side;
// 2 a whole tree as one picture standing on `at`, alpha × 40 m tall; 3 the same, hidden while the grove tile it is in
// stands as real trees; 4 the same, hidden while its street tile is built.
struct Plant {
    near: vec4<f32>, // the player's x and z when the city round them was last whole, how far real trees reach, their tile
    far: vec4<f32>,  // the same for the street tiles
    air: vec4<f32>,  // x: the wind's strength
}
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> plant: Plant;

const WIDTH = array<f32, 4>(1.02, 1.12, 0.78, 0.62);

struct Placed {
    position: vec3<f32>,
    normal: vec3<f32>,
}

// Whether the tile holding `p` is among those built round the player (as sim `tiles::distance` measures it).
fn built(p: vec2<f32>, lod: vec4<f32>) -> bool {
    let tile = floor(p / lod.w) * lod.w;
    return length(max(max(tile - lod.xy, lod.xy - tile - vec2<f32>(lod.w)), vec2<f32>(0.0))) < lod.z;
}

fn place(at: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, size: f32) -> Placed {
    var out: Placed;
    out.position = at;
    out.normal = normal;
    let stands = floor(uv.x + 0.0005);
    if stands < 0.5 {
        return out;
    }
    let cell = vec2<f32>(uv.x - stands, uv.y) * 4.0;
    let corner = vec2<f32>(select(-1.0, 1.0, fract(cell.x) > 0.5), select(-1.0, 1.0, fract(cell.y) < 0.5));
    if stands < 1.5 {
        let turn = fract(sin(dot(at, vec3<f32>(12.9898, 37.719, 78.233))) * 43758.5453) * 6.2832;
        let q = vec2<f32>(corner.x * cos(turn) - corner.y * sin(turn), corner.x * sin(turn) + corner.y * cos(turn));
        let off = view.world_from_view[0].xyz * q.x + view.world_from_view[1].xyz * q.y;
        out.position = at + off * size * 4.0;
        out.normal = normalize(normal + off * 0.8);
        return out;
    }
    let hidden = (stands > 2.5 && stands < 3.5 && built(at.xz, plant.near)) || (stands > 3.5 && built(at.xz, plant.far));
    if hidden {
        return out;
    }
    let h = size * 40.0;
    // Shadows are drawn from the sun, which has a direction but no place.
    let away = select(normalize(at - view.world_position), -view.world_from_view[2].xyz, view.clip_from_view[3].w == 1.0);
    let flat = normalize(away.xz + vec2<f32>(1e-5, 0.0));
    let right = vec3<f32>(-flat.y, 0.0, flat.x);
    // Seen from above, the picture leans back to keep facing the eye.
    let up = normalize(mix(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(flat.x, 0.0, flat.y), smoothstep(0.3, 1.0, abs(away.y))));
    out.position = at + right * corner.x * h * 0.5 * WIDTH[i32(cell.x)] + up * (corner.y * 0.5 + 0.48) * h;
    out.normal = normalize(right * corner.x * 0.7 + up * (corner.y * 0.55 + 0.45) - away * 0.55);
    return out;
}
