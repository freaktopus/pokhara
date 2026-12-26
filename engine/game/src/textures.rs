//! Surfaces generated at load time instead of downloaded (ADR 0017): facades, shopfronts, asphalt with its
//! markings, paving, valley ground, leaves and lake ripples, each with mipmaps and anisotropic filtering.
//!
//! Facades and shopfronts are atlases: one storey-tall bay per style, stacked top to bottom, so every house in a
//! tile shares one material (one draw call) whatever its style. Walls repeat the bay along u and pick their
//! style's strip in v.

use std::f32::consts::PI;

use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::asset::uuid_handle;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ColorWrites, RenderPipelineDescriptor, SpecializedMeshPipelineError};
use bevy::shader::ShaderRef;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension};
use std::sync::Mutex;
use wasm_bindgen::prelude::*;
use saptara_sim::seed::{hash, noise};

/// One texel of a pattern: colour (sRGB, 0..1), roughness, and the light it gives off.
#[derive(Clone, Copy)]
struct Px {
    c: [f32; 3],
    rough: f32,
    glow: [f32; 3],
}

fn px(c: [f32; 3], rough: f32) -> Px {
    Px { c, rough, glow: [0.0; 3] }
}

fn mul(c: [f32; 3], k: f32) -> [f32; 3] {
    c.map(|x| x * k)
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// An RGBA8 image with a box-filtered mip chain (down to the first odd side). `keep_cover` raises alpha in the
/// smaller mips so alpha-tested leaves don't thin out and vanish with distance.
fn image(w: u32, h: u32, srgb: bool, keep_cover: bool, level: Vec<[f32; 4]>) -> Image {
    mipped(w, h, if srgb { TextureFormat::Rgba8UnormSrgb } else { TextureFormat::Rgba8Unorm }, keep_cover, level)
}

/// The same in one of the RGBA8 formats, or in half floats for what 256 steps are too coarse for.
fn mipped(w: u32, h: u32, format: TextureFormat, keep_cover: bool, mut level: Vec<[f32; 4]>) -> Image {
    let (mut data, mut w, mut h, mut mips) = (Vec::new(), w, h, 0);
    loop {
        let boost = if keep_cover { 1.0 + 0.4 * mips as f32 } else { 1.0 };
        for p in &level {
            let p = [p[0], p[1], p[2], p[3] * boost];
            if format == TextureFormat::Rgba16Float {
                data.extend(p.iter().flat_map(|c| crate::sky::half(*c).to_le_bytes()));
            } else {
                data.extend(p.iter().map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8));
            }
        }
        mips += 1;
        if w % 2 == 1 || h % 2 == 1 {
            break;
        }
        let (hw, hh) = (w / 2, h / 2);
        let mut next = Vec::with_capacity((hw * hh) as usize);
        for y in 0..hh {
            for x in 0..hw {
                let mut p = [0.0; 4];
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    for (k, c) in level[((y * 2 + dy) * w + x * 2 + dx) as usize].iter().enumerate() {
                        p[k] += c * 0.25;
                    }
                }
                next.push(p);
            }
        }
        (level, w, h) = (next, hw, hh);
    }
    let mut img = Image {
        data: Some(data),
        asset_usage: bevy::asset::RenderAssetUsages::RENDER_WORLD, // the GPU has it: no copy stays behind
        sampler: ImageSampler::Descriptor(ImageSamplerDescriptor {
            address_mode_u: ImageAddressMode::Repeat,
            address_mode_v: ImageAddressMode::Repeat,
            mag_filter: ImageFilterMode::Linear,
            min_filter: ImageFilterMode::Linear,
            mipmap_filter: ImageFilterMode::Linear,
            anisotropy_clamp: crate::quality::now().anisotropy,
            ..default()
        }),
        ..default()
    };
    img.texture_descriptor.size = Extent3d { width: w << (mips - 1), height: h << (mips - 1), depth_or_array_layers: 1 };
    img.texture_descriptor.mip_level_count = mips;
    img.texture_descriptor.format = format;
    img.texture_descriptor.dimension = TextureDimension::D2;
    img
}

/// `emissive_exposure_weight` says when a material shines (weather.wesl): always (0, the default), once it is dark, or
/// only by daylight. All of them in screen units: Bevy never applies the exposure here.
pub const AT_NIGHT: f32 = 0.5;

/// What the sky's clouds are cut from (sky.wesl): two unlike banks of tiling noise, long fibres, and nothing.
pub fn cloud_noise() -> Image {
    const N: u32 = 512;
    let bank = |u: f32, v: f32, seed: i32| (0..5).map(|k| {
        let n = 7 << k;
        noise(u * n as f32, v * n as f32, n, seed + k) * [0.5, 0.25, 0.14, 0.07, 0.04][k as usize]
    }).sum::<f32>();
    let t = (0..N * N).map(|i| {
        let (u, v) = ((i % N) as f32 / N as f32, (i / N) as f32 / N as f32);
        let fibre = noise(u * 9.0, v * 9.0, 9, 221) * 0.6 + noise(u * 14.0, v * 120.0, 840, 222) * 0.25 + noise(u * 40.0, v * 40.0, 40, 223) * 0.15;
        [bank(u, v, 231), bank(v, u, 241), fibre, 1.0]
    });
    image(N, N, false, false, t.collect())
}

/// Every texel of a `w` × `h` pattern, evaluated once.
fn bake(w: u32, h: u32, f: impl Fn(f32, f32) -> Px) -> Vec<Px> {
    (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| f((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32)).collect()
}

/// Colour, roughness (green channel, as Bevy reads it) and, if `glow`, emissive textures from one pattern. With
/// `rough` the surface is that rough all over instead: one texture fetch fewer on the ground and the roads, which
/// fill most of the screen.
fn material(images: &mut Assets<Image>, w: u32, h: u32, glow: bool, rough: Option<f32>, f: impl Fn(f32, f32) -> Px) -> StandardMaterial {
    let t = bake(w, h, f);
    let color = image(w, h, true, false, t.iter().map(|p| [p.c[0], p.c[1], p.c[2], 1.0]).collect());
    let map = rough.is_none().then(|| images.add(image(w, h, false, false, t.iter().map(|p| [1.0, p.rough, 0.0, 1.0]).collect())));
    let emissive = glow.then(|| images.add(image(w, h, true, false, t.iter().map(|p| [p.glow[0], p.glow[1], p.glow[2], 1.0]).collect())));
    StandardMaterial {
        base_color_texture: Some(images.add(color)),
        metallic_roughness_texture: map,
        emissive_texture: emissive,
        perceptual_roughness: rough.unwrap_or(1.0),
        metallic: 0.0,
        ..default()
    }
}

fn inside(u: f32, v: f32, r: (f32, f32, f32, f32)) -> bool {
    u >= r.0 && u <= r.2 && v >= r.1 && v <= r.3
}

/// Plaster: soft blotches at three scales, 0.85..1, tiling every bay.
fn plaster(u: f32, v: f32, seed: i32) -> f32 {
    let n = noise(u * 4.0, v * 4.0, 4, seed) * 0.5 + noise(u * 16.0, v * 16.0, 16, seed + 1) * 0.3 + noise(u * 64.0, v * 64.0, 64, seed + 2) * 0.2;
    0.77 + n * 0.23
}

// ---------------------------------------------------------------------------------------------------------------
// Facades: one storey-tall bay per style.

/// Wall styles, top to bottom in the facade atlas.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wall {
    /// A framed window with a dark wooden frame and a sill: the classic concrete house.
    Framed,
    /// A wide aluminium sliding window, two to three panes, curtains behind.
    Sliding,
    /// A window behind a painted steel grille.
    Grilled,
    /// Full-height glass balcony doors: hotels and guest houses (balconies are geometry).
    Hotel,
    /// Exposed red brick tile cladding with a carved wooden window.
    Brick,
    /// A party wall with no windows, waiting for the neighbour to build against it.
    Blank,
    /// A closed shop: rolling shutter under a lintel where the signboard hangs.
    Shutter,
}

pub const WALLS: [Wall; 7] = [Wall::Framed, Wall::Sliding, Wall::Grilled, Wall::Hotel, Wall::Brick, Wall::Blank, Wall::Shutter];

/// The slab band at the foot of every storey, v from the top (the same in every style).
pub const SLAB_BAND: (f32, f32) = (0.885, 0.965);

impl Wall {
    /// The style's v range in the facade atlas.
    pub fn strip(self) -> (f32, f32) {
        let k = self as usize as f32;
        (k / WALLS.len() as f32, (k + 1.0) / WALLS.len() as f32)
    }

    /// Where the window sits in a bay (u across, v down from the slab above), if there is one.
    pub fn window(self) -> Option<(f32, f32, f32, f32)> {
        match self {
            Wall::Framed => Some((0.27, 0.2, 0.73, 0.7)),
            Wall::Sliding => Some((0.13, 0.24, 0.87, 0.68)),
            Wall::Grilled => Some((0.25, 0.2, 0.75, 0.7)),
            Wall::Hotel => Some((0.12, 0.1, 0.88, 0.885)),
            Wall::Brick => Some((0.3, 0.22, 0.7, 0.68)),
            Wall::Blank | Wall::Shutter => None,
        }
    }
}

/// Glass in a window: the sky's reflection brightening toward the top, a curtain or a dim room behind it.
fn glass(u: f32, v: f32, w: (f32, f32, f32, f32), pane: i32, style: i32) -> Px {
    let t = (v - w.1) / (w.3 - w.1);
    let sky = 0.23 * (1.0 - t) + 0.11;
    let streak = (((u - w.0) * 3.0 - t * 1.2) * PI).sin().max(0.0).powi(8) * 0.05; // a soft diagonal sheen
    let k = hash(pane, style, 5);
    // Plain cloth: this picture repeats on every house, so street.wesl gives each room its own colour.
    const CURTAINS: [[f32; 3]; 3] = [[0.75, 0.70, 0.62], [0.85, 0.82, 0.76], [0.62, 0.58, 0.50]];
    let room = if k < 0.55 {
        let c = CURTAINS[(hash(pane, style, 6) * 3.0) as usize % 3];
        let fold = 0.8 + 0.2 * ((u - w.0) * 90.0).sin();
        mul(c, 0.62 * fold)
    } else {
        [0.08, 0.07, 0.06]
    };
    px([room[0] + sky * 0.8 + streak, room[1] + sky * 0.9 + streak, room[2] + sky + streak], 0.05)
}

/// The slab edge at the foot of a storey with its shadow line, over plaster.
fn wall_base(u: f32, v: f32, p: f32) -> Px {
    if v > SLAB_BAND.0 {
        let k = if v > SLAB_BAND.1 { 0.62 } else { 0.82 };
        return px([p * k, p * k, p * k * 0.98], 0.9);
    }
    // Rain grime gathers just above the slab, and a faint column line marks the bay edge.
    let grime = ((v - 0.7) / 0.185).clamp(0.0, 1.0) * noise(u * 24.0, 0.0, 24, 9) * 0.12;
    let column = if !(0.012..=0.988).contains(&u) { 0.93 } else { 1.0 };
    px(mul([p, p, p], (1.0 - grime) * column), 0.92)
}

/// The frame, lintel shadow, sill and the grime that runs down from it, round any window `w`.
fn window_surround(u: f32, v: f32, w: (f32, f32, f32, f32), mut out: Px) -> Px {
    if inside(u, v, (w.0 - 0.02, w.1 - 0.05, w.2 + 0.02, w.1)) {
        out.c = mul(out.c, 0.72); // lintel shadow
    }
    if inside(u, v, (w.0 - 0.03, w.3, w.2 + 0.03, w.3 + 0.025)) {
        out.c = mul(out.c, 1.06); // sill
    }
    if v > w.3 + 0.025 && v < SLAB_BAND.0 && u > w.0 && u < w.2 {
        let streak = noise(u * 40.0, 0.0, 40, 5);
        let fade = 1.0 - (v - w.3) / (SLAB_BAND.0 - w.3);
        out.c = mul(out.c, 1.0 - streak * fade * 0.25);
    }
    out
}

fn facade(style: Wall, u: f32, v: f32) -> Px {
    let s = style as i32;
    let p = plaster(u, v, 11 + s);
    let mut out = wall_base(u, v, p);
    let Some(w) = style.window() else {
        return match style {
            Wall::Shutter => shutter(u, v, p, out),
            _ => {
                // A blank wall: patchy damp stains and the outline of the frame behind the plaster.
                let damp = (noise(u * 3.0, v * 2.0, 3, 17) - 0.55).max(0.0) * 0.5;
                out.c = mul(out.c, 1.0 - damp);
                out
            }
        };
    };
    if style == Wall::Brick && v < SLAB_BAND.0 {
        // Red brick tiles in running bond: 14 across a bay, 38 courses a storey, cement joints.
        let (bu, bv) = (u * 14.0, v * 38.0);
        let row = bv.floor() as i32;
        let bx = bu + if row % 2 == 0 { 0.0 } else { 0.5 };
        let joint = bv.fract() < 0.14 || bx.fract() < 0.06;
        let k = hash(bx.floor() as i32, row, 31);
        out = if joint { px([0.62, 0.6, 0.55], 0.95) } else { px(mul([0.62, 0.30, 0.20], 0.8 + 0.3 * k), 0.85) };
    }
    out = window_surround(u, v, w, out);
    if !inside(u, v, w) {
        return out;
    }
    let (fu, fv) = ((u - w.0) / (w.2 - w.0), (v - w.1) / (w.3 - w.1)); // 0..1 inside the window
    let near = |a: f32, b: f32, d: f32| (a - b).abs() < d;
    match style {
        Wall::Framed | Wall::Brick => {
            let wood = if style == Wall::Brick { [0.24, 0.14, 0.08] } else { [0.20, 0.17, 0.14] };
            let frame = 0.022;
            if u < w.0 + frame || u > w.2 - frame || v < w.1 + frame || v > w.3 - frame || near(fu, 0.5, 0.018) || near(fv, 0.36, 0.02) {
                return px(wood, 0.55);
            }
            glass(u, v, w, (fu * 2.0) as i32 + (fv > 0.36) as i32 * 2, s)
        }
        Wall::Sliding => {
            // Silver aluminium: an outer frame, three panes, one slid behind its neighbour.
            let alu = [0.72, 0.73, 0.75];
            let panes = 3.0;
            if fu < 0.025 || fu > 0.975 || fv < 0.04 || fv > 0.96 || (fu * panes).fract() < 0.03 || near(fv, 0.22, 0.015) {
                return px(alu, 0.35);
            }
            let pane = (fu * panes) as i32;
            if pane == 1 && fv > 0.22 {
                return px([0.12, 0.115, 0.11], 0.12); // open: the room behind the mosquito net (facade.wesl furnishes it)
            }
            glass(u, v, w, pane, s)
        }
        Wall::Grilled => {
            // A steel grille in front of the glass: bars, two rails and a diamond in the middle.
            let bar = (fu * 9.0).fract() < 0.12 || near(fv, 0.3, 0.012) || near(fv, 0.7, 0.012);
            let diamond = near((fu - 0.5).abs() + (fv - 0.5).abs() * 0.7, 0.18, 0.012);
            if bar || diamond || fu < 0.02 || fu > 0.98 || fv < 0.02 || fv > 0.98 {
                return px([0.16, 0.2, 0.18], 0.4);
            }
            glass(u, v, w, (fu * 2.0) as i32, s)
        }
        Wall::Hotel => {
            // Two glass doors to the balcony with a transom above, sheer curtains half drawn.
            let alu = [0.66, 0.67, 0.69];
            if fu < 0.02 || fu > 0.98 || fv < 0.02 || near(fu, 0.5, 0.012) || near(fv, 0.2, 0.01) || fv > 0.985 {
                return px(alu, 0.35);
            }
            let mut g = glass(u, v, w, (fu * 2.0) as i32 + 7, s);
            if fv > 0.2 && (fu < 0.18 || fu > 0.82) {
                let fold = 0.85 + 0.15 * (fu * 160.0).sin();
                g.c = mix(g.c, mul([0.86, 0.84, 0.78], fold), 0.75);
                g.rough = 0.15;
            }
            g
        }
        _ => out,
    }
}

/// A rolling shutter under a lintel, between plaster piers, dirtier toward the pavement.
fn shutter(u: f32, v: f32, p: f32, mut out: Px) -> Px {
    if inside(u, v, (0.0, 0.2, 1.0, 0.24)) {
        out.c = mul([p, p, p], 0.6); // shadow under the signboard
    }
    if inside(u, v, (0.05, 0.24, 0.95, 1.0)) {
        let rib = 0.86 + 0.14 * (v * 2.0 * PI * 38.0).sin().abs();
        let dirt = 1.0 - ((v - 0.75) / 0.25).clamp(0.0, 1.0) * 0.3;
        let rust = noise(u * 10.0, v * 3.0, 10, 3);
        let k = rib * dirt * (0.9 + rust * 0.1);
        let paint = if hash((u * 3.0) as i32, 0, 77) > 0.6 { [0.42, 0.52, 0.62] } else { [0.62, 0.65, 0.66] };
        out = px(mul(paint, k), 0.45);
        if inside(u, v, (0.47, 0.93, 0.53, 0.96)) {
            out.c = [0.1, 0.1, 0.1]; // the padlock
        }
    }
    if v > 0.92 {
        out.c = mul(out.c, 1.0 - (v - 0.92) / 0.08 * 0.35); // splashed dirt at the foot
    }
    out
}

/// Every opaque surface of a city's streets in one material and one program (street.wesl): facades from the atlas,
/// shops one can look into, shop signs, plain paint, lamps, roads, kerbs and the photographed surfaces, told apart by the
/// vertex colour's alpha (`look`).
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct Street {
    /// y: facade styles in the atlas; z: the signs' share of their texture, over the shops; w: weathering.
    #[uniform(100)]
    settings: Vec4,
    #[texture(101, dimension = "2d_array")]
    #[sampler(102)]
    surfaces: Handle<Image>,
    #[texture(103, dimension = "2d_array")]
    relief: Handle<Image>,
    #[texture(104)]
    #[sampler(105)]
    atlas: Handle<Image>,
    #[texture(106)]
    signs: Handle<Image>,
}

const STREET: Handle<bevy::shader::Shader> = uuid_handle!("e98dd281-3f44-4337-85b6-c36a840842d7");

impl MaterialExtension for Street {
    fn fragment_shader() -> ShaderRef {
        STREET.into()
    }
}

pub type Facade = ExtendedMaterial<StandardMaterial, Street>;

/// Walls far off, with their windows lit at night (facade.wesl).
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct Panes {
    /// The window in its bay: left, top, right, bottom (0..1).
    #[uniform(100)]
    window: Vec4,
}

const FACADE: Handle<bevy::shader::Shader> = uuid_handle!("5d0b7c42-8e19-4f36-a7d4-91c3e6f0b258");

impl MaterialExtension for Panes {
    fn fragment_shader() -> ShaderRef {
        FACADE.into()
    }
}

pub type FarWalls = ExtendedMaterial<StandardMaterial, Panes>;

/// What a surface of the city is, in its vertex colour's alpha (street.wesl): its colour is the paint or tint.
pub mod look {
    pub const MATTE: f32 = 1.0;
    pub const GLOSS: f32 = 2.0;
    /// uv: the facade atlas (bays along u, a style's strip in v).
    pub const FACADE: f32 = 3.0;
    /// uv: across the bay, and the shop's strip (`Shop`).
    pub const SHOP: f32 = 4.0;
    /// uv: the sign atlas.
    pub const SIGN: f32 = 5.0;
    pub const GLOW: f32 = 6.0;
    /// uv: metres across from the centre line and along; colour: half the width / 10, 1 on main roads.
    pub const ROAD: f32 = 7.0;
    /// uv.y: metres along; colour: 1 painted black and white, then its shade.
    pub const KERB: f32 = 8.0;
    /// A balcony's row of cast balusters; uv: metres along, and up it from 0 to 1.
    pub const BALUSTERS: f32 = 9.0;
    /// A photographed surface: uv in metres, or zero to lay it flat on the ground and up the walls.
    pub const fn skin(s: super::Skin) -> f32 {
        10.0 + s as usize as f32
    }
}

/// The photographed surfaces (pipeline/textures/build-surfaces.ts), in their order there. The paint-ready ones are
/// grey and take the vertex colour as their paint.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[allow(dead_code)] // some are picked only in street.wesl and ground.wesl, by their number
pub enum Skin {
    Plaster,
    OldPlaster,
    Concrete,
    Brick,
    Tin,
    Shutter,
    Asphalt,
    Pavers,
    Grass,
    Dirt,
    Gravel,
    Forest,
    Wood,
    Bark,
    Stone,
    Slate,
}

const SKINS: u32 = 16;

/// Each surface's average colour (sRGB bytes), for a page that sent no photographs (a CPU renderer).
const PLAIN: [[u8; 3]; SKINS as usize] = [
    [188; 3], [186; 3], [188; 3], [151, 115, 98], [188; 3], [188; 3], [97, 96, 95], [154, 149, 143], [107, 97, 67], [133, 124, 104], [135, 124, 109], [97, 83, 66], [188; 3], [188; 3], [143, 135, 123], [118, 111, 104],
];

/// A picture from the page: its name, RGBA8 bytes, width and height.
type Picture = (String, Vec<u8>, u32, u32);

/// Pictures the page sent for the next city (`load_picture`), by name.
static PICTURES: Mutex<Vec<Picture>> = Mutex::new(Vec::new());

/// A picture for the next city, RGBA8 rows from the top: "surfaces" and "relief" (`SKINS` square layers stacked top
/// to bottom: colour, and the normal's x and y with roughness), "foliage" (the leaf atlas) and "shops" (a row a shop, as
/// wide as the signs: back wall, side wall, the goods at the opening over clear) and "range" (`peaks`). Call before
/// `load_scene`; a city without them is plainer.
#[wasm_bindgen]
pub fn load_picture(name: &str, rgba: Vec<u8>, width: u32, height: u32) {
    if width > 0 && height > 0 && rgba.len() == (width * height * 4) as usize {
        let mut list = PICTURES.lock().unwrap_or_else(|e| e.into_inner());
        list.retain(|(n, ..)| n != name);
        list.push((name.to_owned(), rgba, width, height));
    }
}

/// Takes the picture `name` the page sent, if it did.
fn picture(name: &str) -> Option<(Vec<u8>, u32, u32)> {
    let mut list = PICTURES.lock().unwrap_or_else(|e| e.into_inner());
    let k = list.iter().position(|(n, ..)| n == name)?;
    let (_, data, w, h) = list.swap_remove(k);
    Some((data, w, h))
}

/// RGBA8 `layers` of `w` × `w`, stacked top to bottom in `data`, with byte box-filtered mips, its first `skip` levels
/// left out (half size and less): a 2D array, or a plain 2D texture for one layer. With `cells` (per side), each
/// cell's alpha in each smaller mip is scaled so that as much of it passes the 0.5 cut as at full size: cut-out
/// leaves neither thin away nor fill their card with distance.
fn layered(data: Vec<u8>, w: u32, layers: u32, srgb: bool, cells: usize, skip: u32) -> Image {
    let skip = skip.min(w.trailing_zeros());
    let mips = w.trailing_zeros() + 1;
    let size = (w * w * 4) as usize;
    let mut out = Vec::with_capacity(data.len() / (3 << (2 * skip)) * 4 + 64);
    for layer in 0..layers as usize {
        let mut level = data[layer * size..(layer + 1) * size].to_vec();
        let mut lw = w as usize;
        // How much of a cell passes the cut, its alpha scaled by `scale`.
        let passing = |level: &[u8], lw: usize, cell: usize, scale: f32| {
            let n = lw / cells;
            let (x0, y0) = (cell % cells * n, cell / cells * n);
            (y0..y0 + n).flat_map(|y| (x0..x0 + n).map(move |x| (x, y))).filter(|&(x, y)| level[(y * lw + x) * 4 + 3] as f32 * scale >= 127.5).count() as f32 / (n * n) as f32
        };
        let goal: Vec<f32> = (0..cells * cells).map(|c| passing(&level, lw, c, 1.0)).collect();
        for mip in 0..mips {
            if mip >= skip {
                let start = out.len();
                out.extend_from_slice(&level);
                if mip > 0 && cells > 0 && lw >= cells * 2 {
                    for (c, &want) in goal.iter().enumerate() {
                        let (mut lo, mut hi) = (0.5f32, 8.0f32);
                        for _ in 0..12 {
                            let mid = (lo + hi) / 2.0;
                            if passing(&level, lw, c, mid) < want { lo = mid } else { hi = mid }
                        }
                        let n = lw / cells;
                        let (x0, y0) = (c % cells * n, c / cells * n);
                        for y in y0..y0 + n {
                            for x in x0..x0 + n {
                                let a = &mut out[start + (y * lw + x) * 4 + 3];
                                *a = (*a as f32 * hi).min(255.0) as u8;
                            }
                        }
                    }
                }
            }
            if lw == 1 {
                break;
            }
            let hw = lw / 2;
            let at = |x: usize, y: usize, c: usize| level[(y * lw + x) * 4 + c] as u32;
            let next: Vec<u8> = (0..hw * hw * 4)
                .map(|i| {
                    let (p, c) = (i / 4, i % 4);
                    let (x, y) = (p % hw * 2, p / hw * 2);
                    ((at(x, y, c) + at(x + 1, y, c) + at(x, y + 1, c) + at(x + 1, y + 1, c) + 2) / 4) as u8
                })
                .collect();
            (level, lw) = (next, hw);
        }
    }
    let mut img = image(1, 1, srgb, false, vec![[1.0; 4]]);
    img.data = Some(out);
    img.texture_descriptor.size = Extent3d { width: w >> skip, height: w >> skip, depth_or_array_layers: layers };
    img.texture_descriptor.mip_level_count = mips - skip;
    if layers > 1 {
        img.texture_view_descriptor = Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::D2Array), ..default() });
    }
    img
}

/// The street surfaces of the city being built: made once from the page's pictures, then shared by the streets and
/// the ground.
static SKINS_MADE: Mutex<Option<(Handle<Image>, Handle<Image>)>> = Mutex::new(None);

/// The surfaces and their relief the page sent, or one plain texel per layer.
fn skins(images: &mut Assets<Image>) -> (Handle<Image>, Handle<Image>) {
    let mut made = SKINS_MADE.lock().unwrap_or_else(|e| e.into_inner());
    let sent = |name| picture(name).filter(|(_, w, h)| *h == *w * SKINS && w.is_power_of_two());
    let (colour, relief) = (sent("surfaces"), sent("relief"));
    if let (None, None, Some(done)) = (&colour, &relief, made.as_ref()) {
        return done.clone();
    }
    let skip = u32::from(crate::quality::now().level == crate::quality::Level::Low);
    // Roughness rides in the colours' alpha, so the relief needs only two channels.
    let (mut data, w) = colour.map_or_else(|| (PLAIN.iter().flat_map(|c| [c[0], c[1], c[2], 220]).collect(), 1), |(d, w, _)| (d, w));
    let relief = relief.filter(|r| r.1 == w);
    if let Some((r, ..)) = &relief {
        data.iter_mut().skip(3).step_by(4).zip(r.iter().skip(2).step_by(4)).for_each(|(a, rough)| *a = *rough);
    }
    let colour = layered(data, w, SKINS, true, 0, skip);
    let (data, w) = relief.map_or_else(|| ([128, 128, 0, 0].repeat(SKINS as usize), 1), |(d, w, _)| (d, w));
    let mut relief = layered(data, w, SKINS, false, 0, skip + 1); // half the colours' size: bumps are soft
    relief.data = relief.data.map(|d| d.as_chunks::<4>().0.iter().flat_map(|c| [c[0], c[1]]).collect());
    relief.texture_descriptor.format = TextureFormat::Rg8Unorm;
    let pair = (images.add(colour), images.add(relief));
    *made = Some(pair.clone());
    pair
}

/// The facade bays: colour, with roughness in alpha.
fn facades(images: &mut Assets<Image>) -> Handle<Image> {
    const W: u32 = 256;
    let rows = WALLS.len() as f32;
    let px = bake(W, W * WALLS.len() as u32, |u, v| {
        let k = ((v * rows) as usize).min(WALLS.len() - 1);
        facade(WALLS[k], u, v * rows - k as f32)
    });
    images.add(image(W, W * WALLS.len() as u32, true, false, px.iter().map(|p| [p.c[0], p.c[1], p.c[2], p.rough]).collect()))
}

/// The page's shop signs over the insides of the shops (picture "shops", as wide), and the signs' share of the height:
/// one texture, as WebGL binds few. Made once, then shared by later cities.
static BOARDS_MADE: Mutex<Option<(Handle<Image>, f32)>> = Mutex::new(None);

fn boards(images: &mut Assets<Image>, signs: Option<(Vec<u8>, u32, u32)>) -> (Handle<Image>, f32) {
    let mut made = BOARDS_MADE.lock().unwrap_or_else(|e| e.into_inner());
    let shops = picture("shops");
    if let (None, Some(done)) = (&shops, made.as_ref()) {
        return done.clone();
    }
    let (mut data, w, mut h) = signs.filter(|(d, w, h)| *w > 0 && *h > 0 && d.len() == (w * h * 4) as usize).unwrap_or((vec![255; 4], 1, 1));
    let share = match shops.filter(|s| s.1 == w) {
        Some((rooms, _, rows)) => {
            data.extend(rooms);
            h += rows;
            1.0 - rows as f32 / h as f32
        }
        None => 1.0,
    };
    let done = (images.add(mipmapped(data, w, h)), share);
    if share < 1.0 {
        *made = Some(done.clone());
    }
    done
}

/// The city's one street material (see `Street`), with the page's sign atlas.
pub fn street(images: &mut Assets<Image>, signs: Option<(Vec<u8>, u32, u32)>) -> Facade {
    let (surfaces, relief) = skins(images);
    let (signs, share) = boards(images, signs);
    Facade {
        base: StandardMaterial { perceptual_roughness: 0.9, ..default() },
        extension: Street { settings: Vec4::new(0.0, WALLS.len() as f32, share, 0.8), surfaces, relief, atlas: facades(images), signs },
    }
}

/// The satellite ground's canopy and field contrast and its dry-season grade (ground.wesl).
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct Soil {
    #[uniform(100)]
    settings: Vec4,
    /// x: the lake's level, or far below without one; y: how near the eye the photographed ground reaches (m).
    #[uniform(107)]
    shore: Vec4,
    #[texture(108, dimension = "2d_array")]
    #[sampler(109)]
    surfaces: Handle<Image>,
    #[texture(110, dimension = "2d_array")]
    relief: Handle<Image>,
}

const GROUND: Handle<bevy::shader::Shader> = uuid_handle!("3c1f6b0e-9a24-4d7e-8f53-b2e6d4a91c08");

impl MaterialExtension for Soil {
    fn fragment_shader() -> ShaderRef {
        GROUND.into()
    }
}

pub type Ground = ExtendedMaterial<StandardMaterial, Soil>;

/// The mountains round the city (peaks.wesl).
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct Range {
    /// The picture's north-west corner and size in the ground's metres.
    #[uniform(100)]
    area: Vec4,
    #[texture(101)]
    #[sampler(102)]
    peaks: Handle<Image>,
}

const RANGE: Handle<bevy::shader::Shader> = uuid_handle!("a1c75e20-3b8d-4f6a-9e47-6d0b52f8c913");

impl MaterialExtension for Range {
    fn fragment_shader() -> ShaderRef {
        RANGE.into()
    }
}

pub type Peaks = ExtendedMaterial<StandardMaterial, Range>;

/// The mountains' look: the page's picture "range" of the peaks, its three planes woven into one, which covers the part
/// of a wide grid `size` metres large and at `corner` that build-range.ts gives as `PEAKS` within its `WIDE`.
pub fn peaks(images: &mut Assets<Image>, corner: Vec2, size: Vec2) -> Peaks {
    let base = StandardMaterial { perceptual_roughness: 0.95, reflectance: 0.08, ..default() };
    let (data, w, h) = picture("range").unwrap_or((vec![128; 4], 1, 1));
    let (from, share) = if w > 1 { (Vec2::new(0.1 / 0.9, 0.09 / 0.75), Vec2::new(0.75 / 0.9, 0.36 / 0.75)) } else { (Vec2::splat(-9.0), Vec2::ONE) };
    let mut map = mipmapped(data, w, h);
    map.texture_descriptor.format = TextureFormat::Rgba8Unorm;
    let area = (corner + from * size).extend(share.x * size.x).extend(share.y * size.y);
    Peaks { base, extension: Range { area, peaks: images.add(map) } }
}

/// Where leaves stand and how they move (leaf_place.wesl).
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub struct Plant {
    /// The player's x and z when the city round them was last whole, how far its real trees reach, and their tile.
    #[uniform(100)]
    pub near: Vec4,
    /// The same for the tiles whose trees are pictures.
    #[uniform(100)]
    pub far: Vec4,
    /// x: the wind's strength, 1 a light breeze.
    #[uniform(100)]
    pub air: Vec4,
}

const LEAF: Handle<bevy::shader::Shader> = uuid_handle!("7be0c9c4-51a5-4c0e-9f0b-0d3a86e2f417");
const LEAF_SHADOW: Handle<bevy::shader::Shader> = uuid_handle!("e2a4b7d1-6c38-49fb-8a15-5f9c71d20b63");

impl MaterialExtension for Plant {
    fn vertex_shader() -> ShaderRef {
        LEAF.into()
    }

    fn fragment_shader() -> ShaderRef {
        LEAF.into()
    }

    fn prepass_vertex_shader() -> ShaderRef {
        LEAF_SHADOW.into()
    }

    /// A leaf's soft edge says how many samples it covers, never how clear the canvas is: the page would shine through.
    fn specialize(_: &MaterialExtensionPipeline, descriptor: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: MaterialExtensionKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        for target in descriptor.fragment.iter_mut().flat_map(|f| f.targets.iter_mut().flatten()) {
            target.write_mask = ColorWrites::COLOR;
        }
        Ok(())
    }
}

pub type Leaves = ExtendedMaterial<StandardMaterial, Plant>;

pub fn plugin(app: &mut App) {
    let mut shaders = app.world_mut().resource_mut::<Assets<bevy::shader::Shader>>();
    let _ = shaders.insert(STREET.id(), bevy::shader::Shader::from_wesl(include_str!("street.wesl"), "embedded://saptara_game/street.wesl"));
    let _ = shaders.insert(GROUND.id(), bevy::shader::Shader::from_wesl(include_str!("ground.wesl"), "embedded://saptara_game/ground.wesl"));
    let _ = shaders.insert(RANGE.id(), bevy::shader::Shader::from_wesl(include_str!("peaks.wesl"), "embedded://saptara_game/peaks.wesl"));
    let _ = shaders.insert(FACADE.id(), bevy::shader::Shader::from_wesl(include_str!("facade.wesl"), "embedded://saptara_game/facade.wesl"));
    let _ = shaders.insert(LEAF.id(), bevy::shader::Shader::from_wesl(concat!(include_str!("leaf.wesl"), include_str!("leaf_place.wesl")), "embedded://saptara_game/leaf.wesl"));
    let _ = shaders.insert(LEAF_SHADOW.id(), bevy::shader::Shader::from_wesl(concat!(include_str!("leaf_shadow.wesl"), include_str!("leaf_place.wesl")), "embedded://saptara_game/leaf_shadow.wesl"));
    app.add_plugins((MaterialPlugin::<Facade>::default(), MaterialPlugin::<Ground>::default(), MaterialPlugin::<Leaves>::default(), MaterialPlugin::<Peaks>::default(), MaterialPlugin::<FarWalls>::default()));
}

/// Walls far off: one storey of one framed bay, repeating across a whole house drawn as a box, so distant houses
/// keep rows of windows. Small, and matte: from that far a window is a pixel or two. Its glass is pale, as the sky
/// in it is from afar, which keeps the whole bay light enough on average for roofs to sample it too
/// (`FAR_ROOF_UV`): once a house is a few pixels, its mipmaps are that average.
pub fn far_walls(images: &mut Assets<Image>) -> FarWalls {
    let base = material(images, 64, 64, false, Some(0.9), |u, v| {
        let p = facade(Wall::Framed, u, v);
        px(mix(p.c, [0.78, 0.8, 0.82], 0.18), 0.9)
    });
    FarWalls { base, extension: Panes { window: Wall::Framed.window().unwrap_or_default().into() } }
}

/// Where a far box's roof samples the far walls: plain plaster beside the window.
pub const FAR_ROOF_UV: [f32; 2] = [0.08, 0.4];

// ---------------------------------------------------------------------------------------------------------------
// Open shops.

/// What a shop sells, in the order of its pictures (pipeline/textures/shop-scenes.js): street.wesl looks into the room.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shop {
    Grocery,
    Cafe,
    Eatery,
    Trek,
    Pashmina,
    /// A pharmacy, money changer or travel agent.
    Counter,
    Hardware,
    Books,
}

impl Shop {
    /// The room's v range among the shops.
    pub fn strip(self) -> (f32, f32) {
        let k = self as usize as f32;
        (k / 8.0, (k + 1.0) / 8.0)
    }
}

/// Valley ground: dry grass broken by bare earth, as brightness and warmth over the terrain's vertex colour.
fn earth(u: f32, v: f32) -> Px {
    let patches = noise(u * 4.0, v * 4.0, 4, 41) * 0.6 + noise(u * 12.0, v * 12.0, 12, 42) * 0.4;
    let dirt = ((patches - 0.58) / 0.15).clamp(0.0, 1.0);
    let blades = noise(u * 128.0, v * 128.0, 128, 43) * 0.6 + noise(u * 48.0, v * 48.0, 48, 44) * 0.4;
    let g = 0.62 + blades * 0.28;
    let grass = [g * 0.92, g, g * 0.8];
    let soil = [g * 0.95, g * 0.88, g * 0.72];
    px(mix(grass, soil, dirt), 0.95)
}

pub fn ground(images: &mut Assets<Image>) -> StandardMaterial {
    material(images, 256, 256, false, Some(0.95), earth)
}

/// The composite preserves actual terraces and clearings. Break up its broad patches
/// with seamless, sloping crowns at several scales over each 96 m of ground.
/// Its alpha holds crown-scale light and dark for ground.wesl, which reads it at three scales.
pub fn cover(images: &mut Assets<Image>, (rgba, w, h): (Vec<u8>, u32, u32), lake: Option<f32>) -> Ground {
    const N: u32 = 256;
    let height = |u: f32, v: f32| noise(u * 12.0, v * 12.0, 12, 45) + noise(u * 29.0, v * 29.0, 29, 46) * 0.46 + noise(u * 88.0, v * 88.0, 88, 47) * 0.18;
    let mottle = |u: f32, v: f32| noise(u * 16.0, v * 16.0, 16, 48) * 0.5 + noise(u * 40.0, v * 40.0, 40, 49) * 0.3 + noise(u * 110.0, v * 110.0, 110, 50) * 0.2;
    let d = 1.0 / N as f32;
    let normals = bake(N, N, |u, v| {
        let n = Vec3::new(height(u - d, v) - height(u + d, v), height(u, v - d) - height(u, v + d), 0.85).normalize();
        // `rough` carries the mottle to the alpha channel, stretched to use its whole range.
        Px { c: (n * 0.5 + Vec3::splat(0.5)).to_array(), rough: ((mottle(u, v) - 0.5) * 2.4 + 0.5).clamp(0.0, 1.0), glow: [0.0; 3] }
    });
    let map = image(N, N, false, false, normals.iter().map(|p| [p.c[0], p.c[1], p.c[2], p.rough]).collect());
    let base = StandardMaterial {
        base_color_texture: Some(images.add(mipmapped(rgba, w, h))),
        normal_map_texture: Some(images.add(map)),
        normal_map_channel: bevy::mesh::UvChannel::Uv1,
        perceptual_roughness: 0.95,
        reflectance: 0.08,
        ..default()
    };
    let (surfaces, relief) = skins(images);
    let reach = [60.0, 140.0, 260.0][crate::quality::now().level as usize];
    Ground { base, extension: Soil { settings: Vec4::new(1.5, 0.55, 0.85, 0.8), shore: Vec4::new(lake.unwrap_or(-1e4), reach, 0.0, 0.0), surfaces, relief } }
}

/// Phewa: dark olive water with a tiling ripple normal map, glossy enough to mirror the sky light and the hills
/// (Fresnel does the rest: dark looking down, bright at a low angle). The mesh carries tangents for the map.
pub fn water(images: &mut Assets<Image>) -> StandardMaterial {
    const SIZE: u32 = 256;
    let height = |u: f32, v: f32| noise(u * 8.0, v * 8.0, 8, 101) * 0.5 + noise(u * 16.0, v * 32.0, 16, 102) * 0.3 + noise(u * 32.0, v * 32.0, 32, 103) * 0.2;
    let d = 1.0 / SIZE as f32;
    let normals = bake(SIZE, SIZE, |u, v| {
        let (dx, dy) = ((height(u + d, v) - height(u - d, v)) / (2.0 * d), (height(u, v + d) - height(u, v - d)) / (2.0 * d));
        // Gentle: at the low angles the lake is seen at, a steeper ripple tips the reflection off the hills into the sky.
        let n = Vec3::new(-dx * 0.0034, -dy * 0.0032, 1.0).normalize();
        px([n.x * 0.5 + 0.5, n.y * 0.5 + 0.5, n.z * 0.5 + 0.5], 0.0)
    });
    // Ripples this gentle are a few steps of a byte: from the air they showed as stripes that crawled.
    let map = mipped(SIZE, SIZE, TextureFormat::Rgba16Float, false, normals.iter().map(|p| [p.c[0], p.c[1], p.c[2], 1.0]).collect());
    StandardMaterial {
        base_color: Color::srgb(0.085, 0.15, 0.13),
        perceptual_roughness: 0.105,
        reflectance: 0.36,
        normal_map_texture: Some(images.add(map)),
        ..default()
    }
}

/// Leaf clusters for tree cards: many small leaves in a rough disc on a clear background.
fn leaf_cluster(size: u32) -> Vec<[f32; 4]> {
    let s = size as f32;
    let mut px = vec![[0.0f32; 4]; (size * size) as usize];
    for k in 0..420 {
        let (a, r) = (hash(k, 0, 81) * 2.0 * PI, hash(k, 1, 81).sqrt() * 0.4);
        let (cx, cy) = (0.5 + a.cos() * r, 0.5 + a.sin() * r);
        let turn = hash(k, 2, 81) * PI;
        let (len, wid) = (0.025 + hash(k, 3, 81) * 0.024, 0.011 + hash(k, 4, 81) * 0.009);
        let shade = 0.63 + hash(k, 5, 81) * 0.37;
        let span = |c: f32| (((c - len) * s) as i32).max(0)..(((c + len) * s) as i32 + 1).min(size as i32);
        for y in span(cy) {
            for x in span(cx) {
                let (dx, dy) = ((x as f32 + 0.5) / s - cx, (y as f32 + 0.5) / s - cy);
                let (along, across) = (dx * turn.cos() + dy * turn.sin(), dy * turn.cos() - dx * turn.sin());
                let d = (along / len).powi(2) + (across / wid).powi(2);
                if d <= 1.0 {
                    let rib = if across.abs() < wid * 0.12 { 0.8 } else { 1.0 };
                    let k = shade * rib * (0.85 + 0.15 * (1.0 - d));
                    px[(y as u32 * size + x as u32) as usize] = [k * 0.9, k, k * 0.75, 1.0];
                }
            }
        }
    }
    px
}

/// The cells of the leaf atlas (pipeline/textures/build-foliage.ts), 4 × 4, in its order: whole crowns, sprays of
/// leaves seen from above for building crowns, bamboo and banana leaves, then grass, weeds, ferns, flowers and a
/// potted plant seen from the side.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Leaf {
    Wide,
    Round,
    Tall,
    PineTree,
    Broad,
    Airy,
    Dense,
    Pine,
    Bamboo,
    Banana,
    Grass,
    DryGrass,
    Weeds,
    Fern,
    Flowers,
    Potted,
}

impl Leaf {
    /// The cell's texture coordinates, top-left and bottom-right, kept a little inside it so mips don't bleed.
    pub fn uv(self) -> (Vec2, Vec2) {
        let k = self as usize;
        let lo = Vec2::new((k % 4) as f32, (k / 4) as f32) / 4.0;
        (lo + Vec2::splat(0.004), lo + Vec2::splat(0.25 - 0.004))
    }

    /// The picture's width over its height, as it was shot (the cell squeezes it square).
    pub fn aspect(self) -> f32 {
        [1.36, 1.83, 1.1, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.67, 1.98, 1.96, 1.97, 1.0, 1.5][self as usize]
    }
}

/// The leaf atlas once made: the page sends it once, later cities share it.
static LEAVES_MADE: Mutex<Option<Handle<Image>>> = Mutex::new(None);

/// Leaves for the city's trees and plants: the page's leaf atlas, cut out by alpha, drawn from both sides and lit
/// through from behind (diffuse transmission, by whatever light the sky gives); a generated cluster in every cell
/// without it.
pub fn leaves(images: &mut Assets<Image>) -> Leaves {
    let mut made = LEAVES_MADE.lock().unwrap_or_else(|e| e.into_inner());
    let atlas = picture("foliage").filter(|(_, w, h)| w == h && w.is_power_of_two() && *w >= 64);
    let image = match (atlas, made.take()) {
        (Some((data, w, _)), _) => images.add(layered(data, w, 1, true, 4, u32::from(crate::quality::now().level == crate::quality::Level::Low))),
        (None, Some(last)) => last,
        (None, None) => {
            const N: u32 = 128;
            let cell = leaf_cluster(N);
            let tiled = (0..N * 4).flat_map(|y| (0..N * 4).map(move |x| (x % N, y % N))).map(|(x, y)| cell[(y * N + x) as usize]).collect();
            images.add(image(N * 4, N * 4, true, true, tiled))
        }
    };
    *made = Some(image.clone());
    let base = StandardMaterial {
        // The vertex colours are bytes' worth of 0..1; doubled here, a leaf can be lighter than its picture.
        base_color: Color::linear_rgb(2.0, 2.0, 2.0),
        base_color_texture: Some(image),
        alpha_mode: AlphaMode::AlphaToCoverage,
        cull_mode: None,
        double_sided: false,
        perceptual_roughness: 0.75,
        // Almost no sheen: crowns against a low sun otherwise catch its glint on every card.
        reflectance: 0.12,
        diffuse_transmission: 0.24,
        thickness: 0.1,
        ..default()
    };
    Leaves { base, extension: Plant { air: Vec4::X, ..default() } }
}

/// Shop signs: the page's atlas of painted flex boards (RGBA8, `w` × `h`, rows top to bottom) with mipmaps, or
/// a plain white board for vertex colour alone if the page sent none.
pub fn signs(images: &mut Assets<Image>, atlas: Option<(Vec<u8>, u32, u32)>) -> StandardMaterial {
    let (data, w, h) = atlas.filter(|(d, w, h)| *w > 0 && *h > 0 && d.len() == (w * h * 4) as usize).unwrap_or((vec![255; 4], 1, 1));
    let boards = images.add(mipmapped(data, w, h));
    // Lit from within or by a strip light once it is dark.
    StandardMaterial { base_color_texture: Some(boards.clone()), emissive_texture: Some(boards), emissive: LinearRgba::rgb(0.95, 0.9, 0.8), emissive_exposure_weight: AT_NIGHT, perceptual_roughness: 0.55, ..default() }
}

pub(crate) fn mipmapped(mut data: Vec<u8>, w: u32, h: u32) -> Image {
    data.reserve_exact(data.len() / 3);
    // Box-filtered mips in bytes: the atlas is big, and the float path would hold four times its size.
    let (mut level, mut lw, mut lh, mut mips) = (0, w, h, 1);
    while lw % 2 == 0 && lh % 2 == 0 {
        let (hw, hh) = (lw / 2, lh / 2);
        let next = data.len();
        for y in 0..hh {
            for x in 0..hw {
                for k in 0..4 {
                    let at = |dx: u32, dy: u32| data[level + (((y * 2 + dy) * lw + x * 2 + dx) * 4 + k) as usize] as u32;
                    data.push(((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8);
                }
            }
        }
        level = next;
        (lw, lh, mips) = (hw, hh, mips + 1);
    }
    let mut img = image(1, 1, true, false, vec![[1.0; 4]]);
    img.data = Some(data);
    img.texture_descriptor.size = Extent3d { width: w, height: h, depth_or_array_layers: 1 };
    img.texture_descriptor.mip_level_count = mips;
    if let ImageSampler::Descriptor(d) = &mut img.sampler {
        (d.address_mode_u, d.address_mode_v) = (ImageAddressMode::ClampToEdge, ImageAddressMode::ClampToEdge);
    }
    img
}
