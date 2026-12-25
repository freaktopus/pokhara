import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    mesh_view_bindings::{view, fog, lights},
};

// Every opaque surface of the streets in one program (textures.rs `Street`). The vertex colour's alpha says what a
// surface is (`textures::Look`): its whole part picks the look, and the colour is its paint or tint.
// y: facade atlas rows (styles); z: the
// share of the signs' texture that is signs, the rest shops; w: weathering.
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> street: vec4<f32>;
// The photographed surfaces, one layer each (`textures::Skin`): colour with roughness, and relief (normal x, y).
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var surfaces: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var surfaces_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var relief: texture_2d_array<f32>;
// Facade bays (colour, roughness in alpha), and the shop signs over the insides of the shops.
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var atlas: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(105) var atlas_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(106) var signs: texture_2d<f32>;

const MATTE: f32 = 1.0;
const GLOSS: f32 = 2.0;
const FACADE: f32 = 3.0;
const SHOP: f32 = 4.0;
const SIGN: f32 = 5.0;
const GLOW: f32 = 6.0;
const ROAD: f32 = 7.0;
const KERB: f32 = 8.0;
const BALUSTERS: f32 = 9.0;
const SKIN: f32 = 10.0;

// A shop's room in metres, and where its pictures lie across their texture (pipeline/textures/build-shops.ts).
const ROOM = vec3<f32>(2.8, 2.4, 2.6);
const SHOPS: f32 = 8.0;
const BACK = vec2<f32>(0.0, 0.375);
const SIDE = vec2<f32>(0.375, 0.25);
const GOODS = vec2<f32>(0.625, 0.375);

// Metres per repeat of each layer, and whether it is paint-ready grey (average 0.5) or a photograph's own colour.
const REPEAT = array<f32, 16>(2.0, 1.8, 2.2, 1.4, 2.7, 2.0, 3.0, 2.0, 2.0, 2.1, 2.0, 1.3, 2.0, 1.8, 2.0, 2.0);
const GAIN = array<f32, 16>(2.0, 2.0, 2.0, 1.0, 2.0, 2.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 2.0, 1.0, 1.0);
// How bright each layer is on average.
const MEAN = array<f32, 16>(0.5, 0.492, 0.501, 0.2, 0.5, 0.5, 0.13, 0.3, 0.12, 0.2, 0.2, 0.09, 0.5, 0.5, 0.24, 0.16);
// Where each facade style's window lies in its bay (textures.rs `Wall::window`): left, top, right, bottom.
const WINDOWS = array<vec4<f32>, 7>(vec4<f32>(0.27, 0.2, 0.73, 0.7), vec4<f32>(0.13, 0.24, 0.87, 0.68), vec4<f32>(0.25, 0.2, 0.75, 0.7), vec4<f32>(0.12, 0.1, 0.88, 0.885), vec4<f32>(0.3, 0.22, 0.7, 0.68), vec4<f32>(0.0), vec4<f32>(0.0));
const ASPHALT: i32 = 6;
const PAVERS: i32 = 7;
const DIRT: i32 = 9;
const PLASTER: i32 = 0;
const OLD_PLASTER: i32 = 1;
const CONCRETE: i32 = 2;
const BRICK: i32 = 3;
const SHUTTER: i32 = 5;

fn hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
}

fn lum(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

struct Layer {
    colour: vec3<f32>,
    normal: vec3<f32>, // tangent space, +y up the picture
    rough: f32,
}

// The mip level at which a texel of a layer repeating every `metres` is as big as the pixel is long.
fn mip(dx: vec2<f32>, dy: vec2<f32>, metres: f32) -> f32 {
    return log2(max(length(dx), length(dy)) / metres * f32(textureDimensions(surfaces).x));
}

// One layer at `uv` (metres), with gradients for its mip level. Its relief flattens out with distance instead of
// glittering.
fn photo(k: i32, uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> Layer {
    let s = 1.0 / REPEAT[k];
    let c = textureSampleGrad(surfaces, surfaces_sampler, uv * s, k, dx * s, dy * s);
    let r = textureSampleLevel(relief, surfaces_sampler, uv * s, k, mip(dx, dy, REPEAT[k]) - 1.0).rg; // half the size of the colours
    var out: Layer;
    out.colour = c.rgb * GAIN[k];
    out.normal = vec3<f32>(r * 2.0 - 1.0, 1.0);
    out.normal.z = sqrt(max(0.0, 1.0 - dot(out.normal.xy, out.normal.xy)));
    out.rough = c.a;
    return out;
}

// A layer with broad light and dark from a far coarser repeat, so that the tiling doesn't show down a long wall or road.
fn layer(k: i32, uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> Layer {
    var out = photo(k, uv, dx, dy);
    let wide = REPEAT[k] * 7.3;
    // Turned, so that the two repeats never line up.
    let turned = vec2<f32>(uv.x * 0.8 - uv.y * 0.6, uv.x * 0.6 + uv.y * 0.8);
    let broad = textureSampleLevel(surfaces, surfaces_sampler, turned / wide + vec2<f32>(0.31, 0.67), k, mip(dx, dy, wide)).rgb;
    out.colour *= mix(1.0, lum(broad) / MEAN[k], 0.55);
    return out;
}

// A shop's picture `part` (its left edge and width) in row `row` at `at` (0..1 from its top left), `dx` and `dy` across it.
fn shop_picture(part: vec2<f32>, row: f32, at: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {
    let cell = vec2<f32>(part.y, (1.0 - street.z) / SHOPS);
    let q = clamp(at, vec2<f32>(0.004), vec2<f32>(0.996));
    return textureSampleGrad(signs, atlas_sampler, vec2<f32>(part.x + q.x * cell.x, street.z + (row + q.y) * cell.y), dx * cell, dy * cell);
}

@fragment
fn fragment(v: VertexOutput, @builtin(front_facing) front: bool) -> FragmentOutput {
    var p = pbr_input_from_standard_material(v, front);
    let look = floor(v.color.a + 0.01);
    let tint = v.color.rgb;
    let wp = v.world_position.xyz;
    let n = normalize(v.world_normal);

    // Texture coordinates in metres: the mesh's own, or laid flat over the ground and up the walls.
    let own = any(v.uv != vec2<f32>(0.0));
    let along = normalize(vec2<f32>(n.z, -n.x) + vec2<f32>(1e-5, 0.0));
    let laid = select(vec2<f32>(dot(wp.xz, along), -wp.y), wp.xz, abs(n.y) > 0.7);
    let uv = select(laid, v.uv, own);
    // The surface's directions from the screen, whose y runs down: no tangents needed. t points along u, b along v.
    let dpx = dpdx(wp);
    let dpy = dpdy(wp);
    let dx = dpdx(uv);
    let dy = dpdy(uv);
    let lx = dpdx(laid);
    let ly = dpdy(laid);
    let px = cross(n, dpy);
    let py = cross(dpx, n);
    let t = px * dx.x + py * dy.x;
    let b = px * dx.y + py * dy.y;
    let frame = inverseSqrt(max(max(dot(t, t), dot(b, b)), 1e-12));
    // For the facade and shop atlas: its own coordinates and their gradients.
    let adx = dpdx(v.uv);
    let ady = dpdy(v.uv);

    var albedo = tint;
    var rough = 0.9;
    var bump = vec3<f32>(0.0, 0.0, 1.0);
    var emit = vec3<f32>(0.0);
    var sheen = 0.5;
    // When it shines (weather.wesl): 0 always, 0.5 with the night.
    var when = 0.0;
    let night = fog.be.x;

    if look == GLOSS {
        rough = 0.3;
    } else if look >= SKIN {
        let k = i32(look - SKIN);
        let s = layer(k, uv, dx, dy);
        albedo = tint * s.colour;
        rough = s.rough;
        bump = s.normal;
        if (k == PLASTER || k == CONCRETE) && !own && abs(n.y) < 0.7 {
            // Slab edges, sunshades and posts weather as the walls do: faded, with dirt run down them.
            let run = lum(textureSampleLevel(surfaces, surfaces_sampler, laid * vec2<f32>(0.83, 0.11), OLD_PLASTER, mip(lx, ly, 2.4)).rgb);
            albedo = mix(albedo, vec3<f32>(lum(albedo)) * vec3<f32>(1.06, 1.0, 0.9), 0.35);
            albedo *= mix(vec3<f32>(1.0), vec3<f32>(0.36, 0.34, 0.3), smoothstep(0.55, 0.32, run) * 0.75 * street.w);
        }
        if k == PAVERS && own {
            // uv: metres across (a footpath's from 0; a forecourt's from 10 in blocks, from 20 in slabs) and along.
            let soft = max(fwidth(uv.x), fwidth(uv.y));
            let grain = lum(s.colour) / MEAN[PAVERS];
            let level = mip(dx, dy, 4.7);
            let dirt = lum(textureSampleLevel(surfaces, surfaces_sampler, uv / 4.7, OLD_PLASTER, level).rgb);
            var gap = 0.0;
            if uv.x > 5.0 && uv.x < 15.0 {
                // Pressed blocks, 10 by 20 cm, laid as bricks: no two fired alike.
                let course = floor(uv.x / 0.1);
                let q = vec2<f32>(uv.x / 0.1, uv.y / 0.2 + 0.5 * (course - 2.0 * floor(course / 2.0)));
                let fine = 1.0 - smoothstep(0.02, 0.07, soft);
                let f = abs(fract(q) - 0.5);
                gap = max(smoothstep(0.42 - soft * 5.0, 0.48, f.x), smoothstep(0.46 - soft * 2.5, 0.49, f.y)) * fine;
                let fired = hash(floor(q));
                albedo = tint * (0.7 + 0.3 * grain) * (1.0 + (fired - 0.5) * 0.5 * fine);
                bump = normalize(vec3<f32>(s.normal.xy * 0.5 + (vec2<f32>(fired, fract(fired * 7.0)) - 0.5) * 0.12 * fine, 1.0));
            } else {
                // Concrete cast in bays of a metre and a half, each its own batch, cracked and mended.
                let batch = hash(floor(uv / vec2<f32>(1.9, 1.5)) + floor(uv.x / 5.0));
                let edge = abs(fract(uv.y / 1.5) - 0.5) * 1.5;
                gap = smoothstep(0.735 - soft, 0.745, edge) * 0.02 / (0.02 + soft);
                let crack = (1.0 - smoothstep(0.008, 0.035, abs(dirt - 0.37))) * (1.0 - smoothstep(1.0, 3.0, level));
                albedo = tint * mix(grain, grain * grain, 0.5) * (0.84 + 0.32 * batch) * (1.0 - 0.55 * crack);
            }
            // Trodden dust where feet pass, darker damp in broad patches, sand and moss in the joints.
            albedo = mix(albedo, vec3<f32>(0.27, 0.21, 0.135), 0.45 * smoothstep(0.5, 0.75, dirt));
            albedo *= 1.0 - 0.4 * smoothstep(0.46, 0.25, dirt);
            albedo = mix(albedo, vec3<f32>(0.07, 0.065, 0.035), gap * 0.75);
            // What rain and brooms leave along the foot of the house.
            let foot = uv.x - floor(uv.x / 10.0) * 10.0;
            albedo *= 1.0 - f32(uv.x > 5.0) * 0.6 * (1.0 - smoothstep(0.05, 0.6, foot + (dirt - 0.5) * 0.8));
            rough = 0.82;
        }
    } else if look == BALUSTERS {
        // Turned posts five to the metre, waisted, between a foot and the hand rail; the balcony's shade in the gaps.
        let x = fract(v.uv.x * 5.0) - 0.5;
        let w = 0.25 + 0.11 * cos(v.uv.y * 12.6);
        let soft = fwidth(v.uv.x) * 5.0;
        let post = mix(1.0 - smoothstep(w - soft * 0.5, w + soft * 0.5 + 0.01, abs(x)), 0.55, smoothstep(0.4, 1.0, soft));
        let solid = max(post, step(v.uv.y, 0.07));
        let turned = sqrt(max(0.0, 1.0 - min(1.0, x * x / (w * w))));
        albedo = tint * mix(0.1, 0.55 + 0.4 * mix(turned, 0.7, smoothstep(0.2, 0.7, soft)), solid) * (0.85 + 0.15 * smoothstep(0.0, 0.25, v.uv.y));
        rough = 0.8;
    } else if look == ROAD {
        // uv: metres across from the centre line and along the road; tint: half the width / 10, main road or not.
        let half = tint.r * 10.0;
        let main = tint.g > 0.5;
        let s = layer(ASPHALT, uv, dx, dy);
        let x = abs(uv.x);
        // Wheels polish two darker, smoother tracks in each lane.
        let lane = fract(x / max(half, 1.0) + 0.5 * f32(!main));
        let track = 1.0 - smoothstep(0.0, 0.12, abs(lane - 0.45));
        // Patches of newer asphalt, darker, each cut to its own size and sealed round with tar.
        let cell = floor(uv / vec2<f32>(3.0, 4.5));
        let pick = hash(cell + floor(half));
        let chosen = step(select(0.86, 0.9, main), pick);
        let in_cell = (abs(fract(uv / vec2<f32>(3.0, 4.5)) - 0.5) - vec2<f32>(0.2 + 0.25 * fract(pick * 31.0), 0.12 + 0.33 * fract(pick * 57.0))) * vec2<f32>(3.0, 4.5);
        let rim = max(in_cell.x, in_cell.y);
        let soft = max(fwidth(uv.x), fwidth(uv.y));
        let mend = chosen * (1.0 - smoothstep(-soft, soft, rim));
        let seam = chosen * (1.0 - smoothstep(0.02, 0.04 + soft, abs(rim))) * 0.05 / (0.05 + soft);
        // The stones stand out of the tar: more contrast than the photograph's flat light has.
        let stone = lum(s.colour) / MEAN[ASPHALT];
        albedo = vec3<f32>(0.168, 0.154, 0.131) * mix(stone, stone * stone, 0.8) * (1.0 - 0.16 * track) * (1.0 - 0.34 * mend);
        // Cracks wander along old plaster's contours; wear and oil draw long bands down the lanes, dust lies between.
        let level = mip(dx, dy, 5.3);
        let age = lum(textureSampleLevel(surfaces, surfaces_sampler, uv / 5.3, OLD_PLASTER, level).rgb);
        let crack = (1.0 - smoothstep(0.004, 0.022, abs(age - 0.33))) * (1.0 - smoothstep(1.0, 3.5, level)) * (1.0 - mend);
        let blot = lum(textureSampleLevel(surfaces, surfaces_sampler, vec2<f32>(uv.x + 0.6 * sin(uv.y * 0.043), uv.y) / vec2<f32>(6.7, 113.0) + 0.2, OLD_PLASTER, mip(dx, dy, 13.0)).rgb);
        // Broad ages of the surface, one laid after another: some darker, some bleached, none at the same step.
        let laying = lum(textureSampleLevel(surfaces, surfaces_sampler, vec2<f32>(wp.x + wp.z * 0.37, wp.z - wp.x * 0.37) / 47.0, OLD_PLASTER, mip(dx, dy, 47.0)).rgb);
        albedo *= 0.86 + 0.8 * (laying - 0.33);
        let oil = smoothstep(0.47, 0.33, blot) * (1.0 - smoothstep(0.1, 0.3, abs(lane - 0.45)));
        albedo *= (1.0 - 0.26 * crack) * (1.0 - 0.4 * seam) * (1.0 - 0.13 * oil);
        albedo = mix(albedo, vec3<f32>(0.23, 0.185, 0.125), 0.3 * smoothstep(0.5, 0.72, blot) * (1.0 - track));
        rough = s.rough - 0.08 * track - 0.15 * oil - 0.3 * seam;
        bump = s.normal;
        // The dashed centre line on main roads, worn where tyres cross it.
        let line = f32(main) * (1.0 - smoothstep(0.06, 0.08, x)) * step(fract(uv.y / 8.0), 0.375);
        albedo = mix(albedo, vec3<f32>(0.62, 0.6, 0.53) * (0.7 + s.colour.r * 2.0), line * (0.5 + 0.4 * smoothstep(0.36, 0.5, age)));
        // Dust and grit drift in from the edges, their white pebbles dulled.
        if x > half - 2.3 {
            let d = photo(DIRT, uv, dx, dy);
            let grit = lum(d.colour);
            let edge = smoothstep(half - select(1.2, 0.6, main), half + 0.15, x + (min(grit, 0.36) - 0.2) * 3.0);
            albedo = mix(albedo, d.colour * (0.95 - 0.5 * smoothstep(0.24, 0.5, grit)), edge * select(1.0, 0.6, main));
            rough = mix(rough, d.rough, edge);
            bump = normalize(mix(bump, d.normal, edge));
        }
    } else if look == KERB {
        // Concrete kerb stones; on the biggest roads painted black and white a metre each along the kerb.
        let s = photo(CONCRETE, wp.xz + vec2<f32>(wp.y * 3.0, 0.0), dx, dy);
        let stripe = select(0.055, 0.66, fract(v.uv.y / 2.0) < 0.5);
        let paint = select(0.36, stripe, tint.r > 0.5);
        // The paint has flaked at the arrises and under tyres, a joint shows at each stone, and dust lies along the foot.
        let worn = lum(textureSampleLevel(surfaces, surfaces_sampler, (wp.xz + wp.y) / 1.7, OLD_PLASTER, mip(dx, dy, 1.7)).rgb);
        let joint = 1.0 - smoothstep(0.008, 0.014 + fwidth(v.uv.y), abs(fract(v.uv.y) - 0.5) * -1.0 + 0.5);
        let bare = smoothstep(0.47, 0.36, worn);
        albedo = mix(vec3<f32>(paint), vec3<f32>(0.27, 0.25, 0.215), 0.12 + 0.8 * bare) * mix(vec3<f32>(1.0), s.colour, 0.7) * tint.g * (1.0 - 0.6 * joint);
        albedo = mix(albedo, vec3<f32>(0.2, 0.165, 0.115), 0.45 * smoothstep(0.45, 0.62, worn) * select(0.4, 1.0, abs(n.y) < 0.5));
        rough = 0.85;
        bump = s.normal;
    } else if look == SHOP {
        let su = 1.0 - fract(v.uv.x); // across, to the viewer's right
        let row = floor(v.uv.y * SHOPS - 0.0005);
        let sv = v.uv.y * SHOPS - row;
        let steel = vec3<f32>(0.23, 0.24, 0.25);
        if su < 0.055 || su > 0.945 || sv < 0.24 {
            let s = photo(PLASTER, laid, lx, ly);
            albedo = tint * s.colour * select(1.0, 0.6, sv > 0.2 && sv < 0.24);
            rough = s.rough;
            bump = s.normal;
        } else if sv > 0.955 {
            let s = photo(CONCRETE, laid, lx, ly);
            albedo = vec3<f32>(0.3, 0.29, 0.27) * s.colour;
            bump = s.normal;
        } else if sv < 0.285 {
            // The shutter, rolled up under the sign.
            let roll = (sv - 0.24) / 0.045;
            albedo = steel * (0.35 + 0.65 * sin(roll * 3.14)) * (0.85 + 0.15 * sin(roll * 60.0));
            rough = 0.5;
        } else if su < 0.066 || su > 0.934 {
            albedo = steel * 0.7;
            rough = 0.45;
        } else {
            // The shop is a room behind its opening: follow the eye's ray in and paint what it meets, first the goods
            // just inside (over clear), then the back wall, a side wall, the tiled floor or the ceiling and its lamp.
            let ray = -p.V;
            let d = vec3<f32>(-dot(ray, normalize(t)), dot(ray, normalize(b)), max(-dot(ray, n), 0.05));
            let o = vec2<f32>((su - 0.066) / 0.868, (sv - 0.285) / 0.67) * ROOM.xy;
            let wide = vec2<f32>(ROOM.x / 0.868, ROOM.y * SHOPS / 0.67);
            let eye = distance(wp, view.world_position);
            let gx = vec2<f32>(-dx.x, dx.y) * wide;
            let gy = vec2<f32>(-dy.x, dy.y) * wide;
            let tx = select(-o.x, ROOM.x - o.x, d.x > 0.0) / select(min(d.x, -1e-4), max(d.x, 1e-4), d.x > 0.0);
            let ty = select(-o.y, ROOM.y - o.y, d.y > 0.0) / select(min(d.y, -1e-4), max(d.y, 1e-4), d.y > 0.0);
            let tz = ROOM.z / d.z;
            let far = min(tz, min(tx, ty));
            let hit = vec3<f32>(o, 0.0) + d * far;
            let depth = hit.z / ROOM.z;
            let grow = 1.0 + far / eye;
            var inner: vec3<f32>;
            var lamp = 1.0;
            if tz <= min(tx, ty) {
                inner = shop_picture(BACK, row, hit.xy / ROOM.xy, gx * grow / ROOM.xy, gy * grow / ROOM.xy).rgb;
            } else if tx < ty {
                let slope = vec2<f32>(d.z / max(abs(d.x), 0.05), 1.0) * grow / ROOM.zy;
                inner = shop_picture(SIDE, row, vec2<f32>(select(1.0 - depth, depth, d.x < 0.0), hit.y / ROOM.y), gx * slope, gy * slope).rgb;
            } else if d.y > 0.0 {
                // Tiles, 0.4 m each, darker toward the walls.
                let q = hit.xz / 0.4;
                let soft = (abs(gx.y) + abs(gy.y)) * grow / max(d.y, 0.05) / 0.4 + 0.02;
                let joint = min(abs(fract(q.x) - 0.5), abs(fract(q.y) - 0.5));
                let edge = min(min(hit.x, ROOM.x - hit.x), ROOM.z - hit.z);
                inner = vec3<f32>(0.42, 0.39, 0.35) * (1.0 - 0.35 * (1.0 - smoothstep(0.0, soft + 0.02, joint)) / (1.0 + soft * 6.0)) * (0.55 + 0.45 * smoothstep(0.0, 0.5, edge));
            } else {
                let tube = step(abs(hit.x - ROOM.x * 0.5), 0.6) * step(abs(hit.z - 0.9), 0.035);
                inner = mix(vec3<f32>(0.5, 0.49, 0.46) * (0.6 + 0.4 * smoothstep(1.2, 0.0, abs(hit.z - 0.9))), vec3<f32>(3.5), tube);
            }
            let q = o + d.xy * (0.4 / d.z);
            var goods = vec4<f32>(0.0);
            if q.x > 0.0 && q.x < ROOM.x && q.y > 0.0 && q.y < ROOM.y && street.z < 1.0 {
                goods = shop_picture(GOODS, row, q / ROOM.xy, gx * (1.0 + 0.4 / d.z / eye) / ROOM.xy, gy * (1.0 + 0.4 / d.z / eye) / ROOM.xy);
            }
            // Daylight falls off inward, and the sun stops at the door; the lamp fills the room, less of it far from the
            // door. At night the eye is used to the dark and sees the same lamp brighter (weather.wesl): not white.
            let clear = 1.0 - goods.a;
            albedo = inner * clear * mix(0.6, 0.12, depth) + goods.rgb;
            emit = (inner * clear + goods.rgb * 0.45) * vec3<f32>(1.1, 1.0, 0.84) * (0.72 - 0.27 * night) * (1.0 - 0.3 * depth);
            if goods.a < 0.5 {
                p.world_position = vec4<f32>(wp + ray * max(far, 0.5), p.world_position.w);
            }
            // Glass-fronted cafés and counters mirror the street over their rooms.
            let glazed = row == 1.0 || row == 5.0;
            rough = select(0.7, 0.1, glazed);
            sheen = select(0.15, 0.5, glazed);
        }
    } else if look == FACADE {
        let row = v.uv.y * street.y;
        let storey = fract(row);
        // Walls away from the street (their bays count from 48 × 64) were built as money came: some bays have no
        // window, some another kind.
        let aside = v.uv.x > 3071.5;
        var kind = floor(row);
        if aside && kind < 4.5 {
            let built = hash(vec2<f32>(floor(v.uv.x), kind));
            kind = select(select(kind, 0.0, built > 0.8 && kind < 3.5), 5.0, built < 0.3);
        }
        // Windows stand back in the wall: follow the eye's ray in to the glass, or to the plaster of the reveal.
        let hole = WINDOWS[i32(kind)];
        let door = vec2<f32>(fract(v.uv.x), storey);
        let inward = vec3<f32>(dot(-p.V, normalize(t)) / 3.2, dot(-p.V, normalize(b)) / 3.0, max(dot(p.V, n), 0.12));
        let back = door + inward.xy / inward.z * 0.13;
        let open = all(door > hole.xy - 0.004) && all(door < hole.zw + 0.004) && kind < 4.5; // a little over, or the frame bleeds out
        let reveal = open && (any(back < hole.xy) || any(back > hole.zw));
        let front = textureSampleGrad(atlas, atlas_sampler, vec2<f32>(door.x, (kind + storey) / street.y), adx, ady);
        var a = front;
        if reveal {
            a = vec4<f32>(vec3<f32>(select(select(0.5, 0.28, back.y < hole.y), 0.82, back.y > hole.w)), 0.92);
        } else if open {
            a = textureSampleGrad(atlas, atlas_sampler, vec2<f32>(back.x, (kind + back.y) / street.y), adx, ady);
            // The lintel's shadow on the glass; a grille stays out at the front.
            a = vec4<f32>(a.rgb * (0.5 + 0.5 * smoothstep(0.0, 0.07, back.y - hole.y)), a.a);
            a = mix(a, front, f32(kind == 2.0) * smoothstep(0.2, 0.35, front.a));
        }
        let wall = smoothstep(0.38, 0.82, a.a);
        // The bay's number holds the wall's finish: eight ages each of paint, bare render, and brick between columns.
        let number = floor(v.uv.x / 64.0) - 48.0 * f32(aside);
        let low = number > 23.5; // the ground floor
        let finish = number - 24.0 * f32(low);
        let age = (finish - floor(finish / 8.0) * 8.0) / 7.0;
        let side = abs(fract(v.uv.x) - 0.5);
        let brick = kind == 4.0 || (finish > 15.5 && storey < 0.885 && side < 0.455);
        let s = photo(select(select(PLASTER, CONCRETE, finish > 7.5), BRICK, brick), laid, lx, ly);
        // Sun and dust take the strength out of any paint.
        let paint = mix(tint, vec3<f32>(lum(tint)) * vec3<f32>(1.06, 1.0, 0.9), 0.3 + 0.2 * age);
        var coat = paint * a.rgb * s.colour;
        if brick {
            coat = tint * s.colour * (0.75 + 0.5 * a.g);
        } else if finish > 7.5 {
            coat = tint * a.rgb * vec3<f32>(0.4, 0.385, 0.35) * s.colour;
        } else {
            // Old paint has come off in scabs, down to the render; round them it has faded, and hair cracks run on.
            let scabs = lum(textureSampleGrad(surfaces, surfaces_sampler, laid / 2.3, OLD_PLASTER, lx / 2.3, ly / 2.3).rgb);
            let hair = (1.0 - smoothstep(0.006, 0.03, abs(scabs - 0.4))) * (1.0 - smoothstep(1.0, 3.0, mip(lx, ly, 2.3)));
            coat *= (1.0 + 0.3 * (scabs - 0.5)) * (1.0 - 0.3 * hair * (0.3 + age));
            coat = mix(coat, vec3<f32>(0.36, 0.345, 0.31) * min(1.0, lum(tint) * 1.8) * s.colour, smoothstep(0.42, 0.3, scabs) * max(age - 0.35, 0.0));
            // Mended: a square of fresh cement here, a leftover tin of nearly the same paint there.
            let field = laid / vec2<f32>(2.9, 2.1) + vec2<f32>(hash(vec2<f32>(finish, 3.0)), 0.0);
            let mend = hash(floor(field) + finish);
            let border = abs(fract(field) - 0.5) - vec2<f32>(0.16 + 0.3 * fract(mend * 37.0), 0.14 + 0.32 * fract(mend * 71.0)) + (scabs - 0.5) * 0.16;
            let mended = step(0.8, mend) * (1.0 - smoothstep(-0.012, 0.012, max(border.x, border.y)));
            coat = mix(coat, select(paint * 1.22, vec3<f32>(0.4, 0.385, 0.35), mend > 0.92) * a.rgb * s.colour, mended * 0.75);
            // Where the plaster has fallen off an old wall, the bricks show.
            if aside && age > 0.4 {
                let gone = lum(textureSampleLevel(surfaces, surfaces_sampler, laid / 14.3 + 0.4, OLD_PLASTER, max(4.0, mip(lx, ly, 14.3))).rgb) + (scabs - 0.5) * 0.12;
                let bare = smoothstep(0.425, 0.418, gone);
                let lip = smoothstep(0.44, 0.422, gone) * (1.0 - bare);
                let laidbrick = photo(BRICK, laid, lx, ly);
                coat = mix(coat * (1.0 - 0.35 * lip), laidbrick.colour * vec3<f32>(0.95, 0.85, 0.8), bare * wall);
            }
        }
        // Rain draws black mould down the wall in long tongues, under every slab and sill and most below the roof's
        // edge: old plaster's own blotches, drawn out.
        let drawn_out = laid * vec2<f32>(0.21, 0.067) + vec2<f32>(finish * 0.37, 0.0);
        let mask = lum(textureSampleLevel(surfaces, surfaces_sampler, drawn_out, OLD_PLASTER, mip(lx, ly, 9.0)).rgb);
        let mould = smoothstep(0.45 + 0.12 * age, 0.24 + 0.12 * age, mask) * (0.3 + 0.7 * (1.0 - storey) * (1.0 - storey)) * (0.35 + 0.65 * age);
        coat *= mix(vec3<f32>(1.0), vec3<f32>(0.34, 0.35, 0.32), mould * street.w);
        coat *= 1.0 - 0.24 * (1.0 - smoothstep(0.0, 0.14, storey)); // the slab's shadow
        // Thin runs of dirt from the ends of sills, from slabs and pipes, each its own length.
        let run = lum(textureSampleLevel(surfaces, surfaces_sampler, laid * vec2<f32>(0.83, 0.045) + finish * 0.21, OLD_PLASTER, mip(lx, ly, 2.4)).rgb);
        let below = select(0.0, smoothstep(hole.x - 0.05, hole.x, door.x) * smoothstep(hole.z + 0.05, hole.z, door.x) * (1.0 - smoothstep(0.0, 0.3, storey - hole.w)), hole.w > 0.0 && storey > hole.w);
        let drip = max(below, (1.0 - smoothstep(0.0, 0.5, storey)) * 0.7);
        coat *= mix(vec3<f32>(1.0), vec3<f32>(0.42, 0.4, 0.35), smoothstep(0.52, 0.34, run) * drip * (0.35 + 0.65 * age) * street.w);
        let bay = floor(v.uv.x);
        let r = fract(sin(vec4<f32>(bay * 17.3, bay * 5.9 + 1.7, bay * 11.1 + 4.1, bay * 23.7 + 2.3)) * 417.3);
        let u = fract(v.uv.x);
        let fine = max(abs(adx.x), abs(ady.x));
        if low && kind != 4.0 {
            // The foot of the wall: a coat of oil paint against the splash of the monsoon, and the mud on it.
            let foot = smoothstep(0.66, 0.664 + fwidth(storey), storey);
            let paint = select(vec3<f32>(0.27, 0.075, 0.045), vec3<f32>(0.16, 0.17, 0.16), lum(tint) * 7.0 - floor(lum(tint) * 7.0) > 0.5);
            coat = mix(coat, paint * s.colour * (1.0 - 0.4 * mould), foot * f32(finish < 7.5));
            let splash = smoothstep(0.72, 1.0, storey + (mask - 0.5) * 0.5);
            coat = mix(coat, vec3<f32>(0.2, 0.15, 0.095) * s.colour, splash * 0.6);
        }
        if kind == 5.0 && r.x > 0.75 {
            // A wall without windows has its louvred vent, high up.
            let q = vec2<f32>(u - 0.5, storey - 0.27) / vec2<f32>(0.1, 0.075);
            let away = max(abs(q.x), abs(q.y));
            let slat = 0.35 + 0.65 * abs(fract(q.y * 2.5) - 0.5) * 2.0;
            coat = mix(coat, vec3<f32>(0.42, 0.4, 0.36), 1.0 - step(1.25, away));
            coat = mix(coat, vec3<f32>(0.09, 0.095, 0.1) * slat, 1.0 - step(1.0, away));
        }
        if r.w > 0.6 && storey < 0.99 {
            // The roof's rain pipe down the edge of a bay, with a collar on each floor and its own thin shadow.
            let off = (u - 0.055) / 0.017;
            let shade = 1.0 - smoothstep(0.0, 1.0, abs(off - 1.8));
            coat *= 1.0 - 0.4 * shade;
            let round = sqrt(max(0.0, 1.0 - off * off));
            let collar = 1.0 - 0.45 * step(abs(storey - 0.5), 0.012);
            let pvc = select(vec3<f32>(0.42, 0.41, 0.38), vec3<f32>(0.2, 0.1, 0.055), r.z > 0.6);
            coat = mix(coat, pvc * (0.45 + 0.6 * round) * collar, step(abs(off), 1.0) * (1.0 - smoothstep(0.01, 0.04, fine)));
        }
        if low && r.y > 0.72 && storey < 0.99 && kind != 6.0 {
            // The electricity meter in its grey box, and the conduit that comes down to it.
            let q = vec2<f32>(u - 0.93, storey - 0.5) / vec2<f32>(0.042, 0.055);
            let away = max(abs(q.x), abs(q.y));
            let cable = step(abs(u - 0.925), 0.005) * step(storey, 0.45) * (1.0 - smoothstep(0.01, 0.03, fine));
            coat *= 1.0 - 0.45 * (1.0 - smoothstep(0.9, 1.5, max(abs(q.x - 0.25), abs(q.y - 0.3))));
            coat = mix(coat, vec3<f32>(0.11), cable);
            coat = mix(coat, mix(vec3<f32>(0.33, 0.34, 0.33), vec3<f32>(0.05, 0.055, 0.06), 1.0 - step(0.45, max(abs(q.x), abs(q.y + 0.25) * 1.4))), 1.0 - step(1.0, away));
        }
        albedo = mix(a.rgb * 0.7, coat, wall); // frames and grilles keep their own metal and wood
        bump = normalize(mix(vec3<f32>(0.0, 0.0, 1.0), s.normal, wall));
        rough = mix(a.a, s.rough, wall);
        if kind == 6.0 && storey > 0.24 && side < 0.45 {
            // A shop's rolling shutter, in its own paint or bare zinc.
            var paints = array<vec3<f32>, 6>(vec3<f32>(0.3, 0.32, 0.33), vec3<f32>(0.3, 0.32, 0.33), vec3<f32>(0.07, 0.16, 0.3), vec3<f32>(0.08, 0.22, 0.16), vec3<f32>(0.26, 0.07, 0.05), vec3<f32>(0.33, 0.29, 0.2));
            let z = photo(SHUTTER, laid, lx, ly);
            let rust = smoothstep(0.42, 0.25, mask) * (0.25 + 0.75 * smoothstep(0.7, 1.0, storey));
            albedo = mix(paints[min(u32(r.x * 6.0), 5u)], vec3<f32>(0.2, 0.1, 0.05), rust * 0.7) * z.colour * min(1.0, 0.45 + lum(tint));
            rough = 0.5;
            bump = z.normal;
        }
        // Behind the glass every room is its own: the bay's number picks how far its curtains are drawn, their
        // cloth and whether a light is on.
        let glass = 1.0 - smoothstep(0.08, 0.2, a.a);
        let x = fract(v.uv.x) - 0.5;
        let drawn = smoothstep(0.0, 0.02, abs(x) - (r.x * 0.62 - 0.12));
        let folds = 1.0 + sin(x * 170.0 + r.y * 6.0) * 0.2 * (1.0 - smoothstep(0.004, 0.012, fwidth(v.uv.x)));
        var cloths = array<vec3<f32>, 6>(vec3<f32>(0.52, 0.47, 0.38), vec3<f32>(0.24, 0.035, 0.03), vec3<f32>(0.47, 0.17, 0.035), vec3<f32>(0.09, 0.17, 0.36), vec3<f32>(0.12, 0.25, 0.10), vec3<f32>(0.62, 0.58, 0.49));
        let hue = cloths[min(u32(r.y * 6.0), 5u)];
        let cloth = mix(hue, vec3<f32>(lum(hue)), 0.3) * 0.5 * folds;
        // Lamps come on with the dark, room by room (weather.wesl says where these numbers come from): warm bulbs in
        // most, white tubes in some. By day a few are on already.
        let share = max(fract(lights.ambient_color.a), 0.05);
        let lit = step(1.0 - share, r.z) * glass;
        let lamp = mix(vec3<f32>(0.85, 0.52, 0.24), vec3<f32>(0.62, 0.72, 0.74), step(0.72, r.x)) * (1.0 + 1.3 * night * r.y * r.y);
        let inside = mix(a.rgb * (0.55 + r.w * 0.9), cloth, drawn);
        albedo = mix(albedo, inside, glass);
        emit += lamp * mix(0.12 + 0.3 * night, 0.3, drawn) * folds * lit;
        // No two panes hang quite plumb, so each mirrors its own piece of sky.
        p.N = normalize(p.N + (vec3<f32>(n.z, 0.0, -n.x) * (r.w - 0.5) + vec3<f32>(0.0, r.y - 0.4, 0.0)) * 0.12 * glass);
        sheen = mix(0.5, 1.0, glass);
        // It mirrors the bright sky, and lower down the dark, uneven line of the houses and trees across the way.
        let mirrored = reflect(-p.V, p.N);
        let up = mirrored.y / max(length(mirrored.xz), 0.05);
        let along_way = atan2(mirrored.x, mirrored.z) * 7.0 + wp.x * 0.11 + wp.z * 0.11;
        let skyline = 0.3 + 0.3 * hash(vec2<f32>(floor(along_way), 5.0)) + 0.05 * sin(along_way * 9.0);
        let seen = mix(vec3<f32>(0.1, 0.095, 0.08), vec3<f32>(0.52, 0.66, 0.85), smoothstep(-0.03, 0.03, up - skyline));
        let grazing = 1.0 - max(dot(p.N, p.V), 0.0);
        emit += seen * (0.1 + 0.75 * pow(grazing, 4.0)) * glass * (1.0 - night);
    } else if look == SIGN {
        let whole = vec2<f32>(1.0, street.z);
        albedo = tint * textureSampleGrad(signs, atlas_sampler, v.uv * whole, adx * whole, ady * whole).rgb;
        rough = 0.55;
        // Lit from within or by a strip light once it is dark.
        emit = albedo * vec3<f32>(0.95, 0.9, 0.8);
        when = 0.5;
    } else if look == GLOW {
        albedo = vec3<f32>(0.9, 0.9, 0.85);
        emit = vec3<f32>(6.0, 5.4, 4.2);
        when = 0.5;
    }

    p.material.base_color = vec4<f32>(max(albedo, vec3<f32>(0.0)), 1.0);
    p.material.perceptual_roughness = clamp(rough, 0.05, 1.0);
    p.material.reflectance = p.material.reflectance * sheen;
    p.material.emissive = vec4<f32>(emit, when);
    if bump.z < 0.999 {
        p.N = normalize(t * frame * bump.x - b * frame * bump.y + p.N * bump.z);
    }
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(p, apply_pbr_lighting(p));
    return out;
}
