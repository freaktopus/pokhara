//! The people of Saptara: real human bodies, made by pipeline/people/build-people.ts from MakeHuman's CC0 base
//! mesh, skins, hair and clothes, dressed for Pokhara (kurta suruwal, saris and shawls, daura and topi, school
//! uniforms, trekkers' packs), and skinned to a 27-joint skeleton that the sim's gait and emotes drive
//! (saptara_sim::people). The page hands the data over before the engine starts (`load_people`).
//!
//! Each person comes as a near mesh (a few thousand triangles: a face, hands with fingers, folds in the clothes)
//! and a far one (a few hundred). One texture atlas holds everyone; cloth is grey in it and dyed per person
//! through vertex colours, which also carry how much of the sky reaches each point. Close by, a person is a
//! skinned mesh posed every frame (`Body`); far off, one still mesh per look, so a crowd draws in a few batches.
//!
//! Joints hang straight in the game's frame when their rotation is the identity: legs and arms down, the face
//! toward -z. The sim's angles turn them as they turned the old figure's limbs: a thigh or shoulder swung
//! forward about x, an arm raised out about z (mirrored by side), a knee bent back, an elbow forward.

use std::sync::Mutex;

use bevy::asset::{RenderAssetUsages, uuid_handle};
use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::NoAutoAabb;
use bevy::ecs::query::QueryFilter;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, Extent3d, TextureDimension, TextureFormat};
use bevy::shader::ShaderRef;
use saptara_sim::people::{self, Gait, Pose};
use saptara_sim::seed::hash;
use wasm_bindgen::prelude::*;

use crate::rides::{Kind, Motion};
use crate::world::ScooterRider;
use crate::{Player, ScooterBody, Vehicle};

pub fn plugin(app: &mut App) {
    let _ = app.world_mut().resource_mut::<Assets<bevy::shader::Shader>>().insert(SHADER.id(), bevy::shader::Shader::from_wesl(include_str!("figure.wesl"), "embedded://saptara_game/figure.wesl"));
    app.add_plugins(MaterialPlugin::<Looks>::default());
    app.add_systems(PostUpdate, eyes.before(TransformSystems::Propagate));
    app.add_systems(PreStartup, setup).add_systems(PostStartup, spawn_rider).add_systems(Update, (change, ride).chain().after(crate::rides::roll));
}

/// By quality (quality.rs), low to high: at most this many people close by are skinned and moving (on WebGL2 each is a draw of its own); the rest are
/// one still mesh per look.
pub(crate) const NEAR_PEOPLE: [usize; 3] = [4, 8, 16];
/// How close (metres) a person must be to move their limbs, by quality.
pub(crate) const NEAR: [f32; 3] = [16.0, 26.0, 40.0];

/// The people's data from the page: pipeline/people/build-people.ts's `people.bin` (unzipped) and its atlas as
/// RGBA, `width` × `height`; `relief` is how its surface leans, at half the size, rightward over upward, as grey
/// RGBA; `faces` is the page of close faces, square, how light over how high, as grey RGBA. Call before `boot`.
#[wasm_bindgen]
pub fn load_people(data: Vec<u8>, atlas: Vec<u8>, width: u32, height: u32, relief: Vec<u8>, faces: Vec<u8>) {
    if atlas.len() == (width * height * 4) as usize && width.is_power_of_two() && height.is_power_of_two() {
        *DATA.lock().unwrap_or_else(|e| e.into_inner()) = Some((data, atlas, [width, height], relief, faces));
    }
}

type Data = (Vec<u8>, Vec<u8>, [u32; 2], Vec<u8>, Vec<u8>);
static DATA: Mutex<Option<Data>> = Mutex::new(None);

// ---- The skeleton -------------------------------------------------------------------------------------------

pub(crate) const J: usize = 32;
/// Each joint's parent (pipeline/people/makehuman.ts `JOINTS`): the trunk, the left then right arm from the
/// clavicle to the fingers, the left then right leg, both upper eyelids, the left and right eye, the lower jaw, both brows.
const PARENT: [usize; J] = [0, 0, 1, 2, 3, 2, 5, 6, 7, 8, 9, 10, 2, 12, 13, 14, 15, 16, 17, 0, 19, 20, 21, 0, 23, 24, 25, 4, 4, 4, 4, 4];
const PELVIS: usize = 0;
const SPINE: usize = 1;
const CHEST: usize = 2;
const NECK: usize = 3;
const HEAD: usize = 4;
/// The first joint of each arm (its clavicle; then upper, fore, twist, hand, knuckle, finger) and leg (thigh;
/// then shin, foot, toes), left then right.
const ARM: [usize; 2] = [5, 12];
const LEG: [usize; 2] = [19, 23];
/// The eyelids; the eyes, the jaw and the brows follow. `eyes` moves them.
const LIDS: usize = 27;
const SIDE: [f32; 2] = [-1.0, 1.0];

/// Colour slots (pipeline/people/cast.ts `SLOTS`).
const SLOTS: usize = 11;
#[allow(dead_code)]
mod slot {
    pub const SKIN: usize = 0;
    pub const KEEP: usize = 1;
    pub const HAIR: usize = 2;
    pub const TOP: usize = 3;
    pub const SHIRT: usize = 4;
    pub const LEGS: usize = 5;
    pub const SHOES: usize = 6;
    pub const WRAP: usize = 7;
    pub const PACK: usize = 8;
    pub const HELMET: usize = 9;
    pub const VEST: usize = 10;
}
/// Pieces that come and go together (cast.ts `GROUPS`), as bits: the body and clothes, the hair or hat, a
/// helmet, a life vest, a pack, and what only shows close by.
pub(crate) const BODY: u8 = 1;
pub(crate) const HAIR: u8 = 2;
pub(crate) const HELMET: u8 = 4;
pub(crate) const VEST: u8 = 8;
pub(crate) const PACK: u8 = 16;
/// The strands of hair and lashes of someone seen from close by.
const CLOSE: u8 = 32;
const GROUPS: usize = 6;

type Rgb = [f32; 3];

/// One detail level of a person's mesh, as modelled (arms out a little, feet at the origin, facing -z).
struct Lod {
    pos: Vec<[f32; 3]>,
    nrm: Vec<[f32; 3]>,
    /// Which way the texture runs, for the relief; only close up.
    tan: Vec<[f32; 4]>,
    uv: Vec<[f32; 2]>,
    ao: Vec<f32>,
    slot: Vec<u8>,
    joints: Vec<[u16; 4]>,
    weights: Vec<[f32; 4]>,
    /// Where each group's triangles end in `idx`.
    groups: [u32; GROUPS],
    idx: Vec<u32>,
}

/// One person of the cast as built.
struct Person {
    bind: [Vec3; J],
    /// Each joint's frame as modelled: the turn from straight (the game's frame) to the model.
    frame: [Quat; J],
    /// Each joint's place in its parent, straight.
    offset: [Vec3; J],
    means: [Vec3; SLOTS],
    lods: [Lod; 2],
    inverse: Handle<SkinnedMeshInverseBindposes>,
    /// Thigh (hip to knee) and shin (knee to sole) straight, and the ankle's height over the sole.
    legs: [f32; 2],
    ankle: f32,
}

const SHADER: Handle<bevy::shader::Shader> = uuid_handle!("a4c1f2de-6b7a-4d0e-8f53-2c9e61b7d480");

/// What skin, eyes and hair need beyond the standard material (figure.wesl).
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub(crate) struct Close {
    /// The middle and breadth of each iris in the atlas, then each close face's place there (two corners) and on `page`.
    #[uniform(100)]
    places: [Vec4; 8],
    /// Close faces: how light against the atlas, and how high.
    #[texture(101)]
    #[sampler(102)]
    page: Option<Handle<Image>>,
}

impl MaterialExtension for Close {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

pub(crate) type Looks = ExtendedMaterial<StandardMaterial, Close>;

/// All the people, and the material they share.
#[derive(Resource)]
pub(crate) struct Cast {
    people: Vec<Person>,
    pub(crate) material: Handle<Looks>,
}

/// A look: one of the cast, dyed and dressed one way, with its meshes. Cheap to clone.
#[derive(Clone)]
pub(crate) struct Figure {
    person: usize,
    near: Handle<Mesh>,
    /// Still, mid-stride: for afar.
    pub(crate) far: Handle<Mesh>,
    inverse: Handle<SkinnedMeshInverseBindposes>,
    offset: [Vec3; J],
    legs: [f32; 2],
    ankle: f32,
    pub(crate) dress: Dress,
}

impl Figure {
    /// A gait for this body's legs.
    pub(crate) fn gait(&self) -> Gait {
        Gait::with_legs(self.legs[0], self.legs[1])
    }
}

struct Reader<'a> {
    b: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn bytes(&mut self, n: usize) -> &[u8] {
        let s = &self.b[self.at.min(self.b.len())..(self.at + n).min(self.b.len())];
        self.at += n.div_ceil(4) * 4;
        s
    }
    fn u32s<const N: usize>(&mut self) -> [u32; N] {
        let b = self.bytes(N * 4).to_vec();
        std::array::from_fn(|k| b.get(k * 4..k * 4 + 4).map_or(0, |x| u32::from_le_bytes([x[0], x[1], x[2], x[3]])))
    }
    fn f32s(&mut self, n: usize) -> Vec<f32> {
        self.bytes(n * 4).as_chunks::<4>().0.iter().map(|x| f32::from_le_bytes(*x)).collect()
    }
    /// `n` rows of `stride` numbers, each column as differences from the one before (build-people.ts `packed`).
    fn packed(&mut self, n: usize, stride: usize) -> Vec<u16> {
        let b = self.bytes(n * stride * 2);
        let mut out = vec![0u16; n * stride];
        if b.len() < n * stride * 2 {
            return out;
        }
        for k in 0..stride {
            let mut last = 0u16;
            for i in 0..n {
                let z = b[k * n + i] as u16 | (b[n * stride + k * n + i] as u16) << 8;
                let d = if z & 1 == 1 { !(z >> 1) } else { z >> 1 };
                last = last.wrapping_add(d);
                out[i * stride + k] = last;
            }
        }
        out
    }
}

/// The people from `people.bin`: none if it is missing or doesn't read.
fn decode(b: &[u8], inverses: &mut Assets<SkinnedMeshInverseBindposes>) -> (Vec<Person>, Vec<u8>, [Vec4; 8]) {
    let mut r = Reader { b, at: 0 };
    let [magic, count, joints, slots, groups, rough] = r.u32s::<6>();
    if magic != 0x5050_5332 || joints as usize != J || slots as usize != SLOTS || groups as usize != GROUPS || count > 64 {
        return (Vec::new(), Vec::new(), [Vec4::ZERO; 8]);
    }
    let roughness = r.bytes((rough * rough) as usize).to_vec();
    let places = r.f32s(32).as_chunks::<4>().0.iter().map(|p| Vec4::from_array(*p)).collect::<Vec<_>>().try_into().unwrap_or([Vec4::ZERO; 8]);
    let mut people = Vec::new();
    for _ in 0..count {
        let foot = r.f32s(4);
        let bind: [Vec3; J] = r.f32s(J * 3).as_chunks::<3>().0.iter().map(|&c| Vec3::from(c)).collect::<Vec<_>>().try_into().unwrap_or([Vec3::ZERO; J]);
        let frame: [Quat; J] = r.f32s(J * 4).as_chunks::<4>().0.iter().map(|q| Quat::from_xyzw(q[0], q[1], q[2], q[3]).normalize().inverse()).collect::<Vec<_>>().try_into().unwrap_or([Quat::IDENTITY; J]);
        let means: [Vec3; SLOTS] = r.f32s(SLOTS * 3).as_chunks::<3>().0.iter().map(|c| Vec3::from_slice(c).max(Vec3::splat(0.02))).collect::<Vec<_>>().try_into().unwrap_or([Vec3::ONE; SLOTS]);
        let lods = [0, 1].map(|lod| {
            let [n, g0, g1, g2, g3, g4, g5] = r.u32s::<7>();
            let n = n as usize;
            let (lo, span) = (Vec3::new(-1.0, -0.05, -0.6), Vec3::new(2.0, 2.05, 1.2));
            let pos: Vec<[f32; 3]> = r.packed(n, 3).as_chunks::<3>().0.iter().map(|p| (Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32) / 16383.0 * span + lo).to_array()).collect();
            let uv: Vec<[f32; 2]> = r.packed(n, 2).as_chunks::<2>().0.iter().map(|p| [p[0] as f32 / 16383.0, p[1] as f32 / 16383.0]).collect();
            let rest = r.bytes(n * 12).to_vec();
            let at = |k: usize, i: usize| rest.get(k * n + i).copied().unwrap_or(0);
            let nrm: Vec<[f32; 3]> = (0..n).map(|i| Vec3::new(at(0, i) as i8 as f32, at(1, i) as i8 as f32, at(2, i) as i8 as f32).normalize_or(Vec3::Y).to_array()).collect();
            let ao = (0..n).map(|i| at(3, i) as f32 / 255.0).collect();
            let slot = (0..n).map(|i| at(4, i).min(SLOTS as u8 - 1)).collect();
            let joints = (0..n).map(|i| [5, 6, 7, 8].map(|k| (at(k, i) as u16).min(J as u16 - 1))).collect();
            let weights = (0..n)
                .map(|i| {
                    let w = [at(9, i), at(10, i), at(11, i)].map(|x| x as f32 / 255.0);
                    [w[0], w[1], w[2], (1.0 - w[0] - w[1] - w[2]).max(0.0)]
                })
                .collect();
            let idx: Vec<u32> = r.packed(g5 as usize, 1).into_iter().map(|i| (i as u32).min(n.saturating_sub(1) as u32)).collect();
            let tan = if lod == 0 { tangents(&pos, &nrm, &uv, &idx) } else { Vec::new() };
            Lod { pos, nrm, tan, uv, ao, slot, joints, weights, groups: [g0, g1, g2, g3, g4, g5], idx }
        });
        let mut offset = [Vec3::ZERO; J];
        for j in 1..J {
            offset[j] = frame[PARENT[j]].inverse() * (bind[j] - bind[PARENT[j]]);
        }
        let inverse = inverses.add(SkinnedMeshInverseBindposes::from(bind.iter().zip(&frame).map(|(p, q)| Mat4::from_rotation_translation(*q, *p).inverse()).collect::<Vec<_>>()));
        let (hip, knee, ankle) = (bind[LEG[0]], bind[LEG[0] + 1], bind[LEG[0] + 2]);
        let legs = [hip.distance(knee), knee.distance(ankle) + foot[0]];
        people.push(Person { bind, frame, offset, means, lods, inverse, legs, ankle: foot[0] });
    }
    (people, roughness, places)
}

/// Which way each point's texture runs to the right, and the hand of the way it runs up.
fn tangents(pos: &[[f32; 3]], nrm: &[[f32; 3]], uv: &[[f32; 2]], idx: &[u32]) -> Vec<[f32; 4]> {
    let mut run = vec![[Vec3::ZERO; 2]; pos.len()];
    for t in idx.as_chunks::<3>().0 {
        let [a, b, c] = t.map(|i| (Vec3::from(pos[i as usize]), Vec2::from(uv[i as usize])));
        let (p, q, u, v) = (b.0 - a.0, c.0 - a.0, b.1 - a.1, c.1 - a.1);
        let turn = u.perp_dot(v).signum();
        for i in t {
            run[*i as usize][0] += (p * v.y - q * u.y) * turn;
            run[*i as usize][1] -= (q * u.x - p * v.x) * turn; // v grows downward
        }
    }
    run.iter().zip(nrm).map(|([right, up], n)| {
        let n = Vec3::from(*n);
        let t = right.reject_from(n).normalize_or(n.any_orthonormal_vector());
        t.extend(if n.cross(t).dot(*up) < 0.0 { -1.0 } else { 1.0 }).to_array()
    }).collect()
}

/// The relief as a normal map of two channels, with its mip chain.
fn relief(grey: &[u8], size: [u32; 2]) -> Image {
    let n = (size[0] * size[1]) as usize;
    let mut img = mipmapped((0..n).flat_map(|i| [grey[i * 4], grey[(i + n) * 4], 0, 255]).collect(), size, false);
    img.data = img.data.map(|d| d.as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1]]).collect());
    img.texture_descriptor.format = TextureFormat::Rg8Unorm;
    img
}

/// An RGBA8 picture at half the size, box-filtered.
fn half(level: &[u8], [w, h]: [u32; 2]) -> Vec<u8> {
    let to = [w, h].map(|a| (a / 2).max(1));
    let mut next = vec![0u8; (to[0] * to[1] * 4) as usize];
    for y in 0..to[1] {
        for x in 0..to[0] {
            for k in 0..4 {
                let sum: u32 = [(0, 0), (1, 0), (0, 1), (1, 1)].iter().map(|(dx, dy)| level[(((y * 2 + dy).min(h - 1) * w + (x * 2 + dx).min(w - 1)) * 4 + k) as usize] as u32).sum();
                next[((y * to[0] + x) * 4 + k) as usize] = ((sum + 2) / 4) as u8;
            }
        }
    }
    next
}

/// An RGBA8 picture with a box-filtered mip chain; alpha held up in the smaller levels so hair doesn't thin out.
fn mipmapped(mut level: Vec<u8>, [mut w, mut h]: [u32; 2], srgb: bool) -> Image {
    let (mut data, mut mips, full) = (Vec::with_capacity(level.len() * 4 / 3 + 16), 0, Extent3d { width: w, height: h, depth_or_array_layers: 1 });
    loop {
        data.extend_from_slice(&level);
        mips += 1;
        if w.max(h) == 1 {
            break;
        }
        let mut next = half(&level, [w, h]);
        let boost = 1.0 + 0.15 * mips as f32;
        for a in next.iter_mut().skip(3).step_by(4) {
            *a = (*a as f32 * boost).min(255.0) as u8;
        }
        (level, w, h) = (next, (w / 2).max(1), (h / 2).max(1));
    }
    let mut img = Image {
        data: Some(data),
        sampler: ImageSampler::Descriptor(ImageSamplerDescriptor {
            address_mode_u: ImageAddressMode::ClampToEdge,
            address_mode_v: ImageAddressMode::ClampToEdge,
            mag_filter: ImageFilterMode::Linear,
            min_filter: ImageFilterMode::Linear,
            mipmap_filter: ImageFilterMode::Linear,
            anisotropy_clamp: 8,
            ..default()
        }),
        ..default()
    };
    img.texture_descriptor.size = full;
    img.texture_descriptor.mip_level_count = mips;
    img.texture_descriptor.format = if srgb { TextureFormat::Rgba8UnormSrgb } else { TextureFormat::Rgba8Unorm };
    img.texture_descriptor.dimension = TextureDimension::D2;
    img
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<Looks>>, mut images: ResMut<Assets<Image>>, mut inverses: ResMut<Assets<SkinnedMeshInverseBindposes>>) {
    let data = DATA.lock().unwrap_or_else(|e| e.into_inner()).take();
    let (people, atlas, roughness, relief, page, places) = match data {
        Some((bin, rgba, [w, h], lean, faces)) => {
            let (people, rough, places) = decode(&bin, &mut inverses);
            let atlas = (!people.is_empty()).then(|| images.add(mipmapped(rgba, [w, h], true)));
            let side = (rough.len() as f32).sqrt() as u32;
            let rough = (side > 0 && side.is_power_of_two()).then(|| images.add(mipmapped(rough.iter().flat_map(|&r| [255, r, 0, 255]).collect(), [side; 2], false)));
            let lean = (lean.len() == (w * h * 2) as usize).then(|| images.add(relief(&lean, [w / 2, h / 2])));
            let side = (faces.len() as f32 / 8.0).sqrt() as u32;
            let page = (side.is_power_of_two() && faces.len() == (side * side * 8) as usize).then(|| images.add(self::relief(&faces, [side; 2])));
            (people, atlas, rough, lean, page, places)
        }
        None => (Vec::new(), None, None, None, None, [Vec4::ZERO; 8]),
    };
    if people.is_empty() {
        warn!("people: no data from the page; nobody will be drawn");
    }
    let material = materials.add(Looks { extension: Close { places, page }, base: StandardMaterial {
        base_color_texture: atlas,
        metallic_roughness_texture: roughness,
        normal_map_texture: relief,
        perceptual_roughness: 1.0,
        metallic: 0.0,
        reflectance: 0.4,
        alpha_mode: AlphaMode::Mask(0.5), // alpha to coverage would soften the hair, but makes people glow white at night
        double_sided: true,
        cull_mode: None,
        ..default()
    } });
    let cast = Cast { people, material };
    let wardrobe = Wardrobe::new(&cast, &mut meshes);
    commands.insert_resource(wardrobe);
    commands.insert_resource(cast);
}

// ---- Meshes -------------------------------------------------------------------------------------------------

/// The colours a look is dyed with, per slot.
fn dyes(d: &Dress) -> [Rgb; SLOTS] {
    let mut c = [[1.0; 3]; SLOTS];
    c[slot::SKIN] = d.skin;
    c[slot::HAIR] = d.hair;
    c[slot::TOP] = d.top;
    c[slot::SHIRT] = d.shirt;
    c[slot::LEGS] = d.legs;
    c[slot::SHOES] = d.shoes;
    c[slot::WRAP] = d.wrap;
    c[slot::PACK] = d.pack.unwrap_or(d.top);
    c[slot::HELMET] = d.helmet.unwrap_or([0.9, 0.9, 0.88]);
    c
}

/// Which pieces a look wears.
fn groups(d: &Dress) -> u8 {
    BODY | if d.helmet.is_some() { HELMET } else { HAIR } | if d.vest { VEST } else { 0 } | if d.pack.is_some() { PACK } else { 0 } | if d.close && d.helmet.is_none() { CLOSE } else { 0 }
}

/// A person's mesh in a look: skinned (`pose` none) or held still in a pose (each joint's place, straight).
fn build(p: &Person, lod: usize, d: &Dress, pose: Option<&[Transform; J]>) -> Mesh {
    let l = &p.lods[lod];
    let dye = dyes(d);
    let lin = |c: Rgb| Color::srgb(c[0], c[1], c[2]).to_linear().to_vec3();
    let tint: [Vec3; SLOTS] = std::array::from_fn(|k| if k == slot::KEEP { Vec3::ONE } else { lin(dye[k]) / p.means[k] });
    let mask = groups(d);
    let mut idx = Vec::with_capacity(l.idx.len());
    let mut from = 0;
    for (g, &end) in l.groups.iter().enumerate() {
        if mask & (1 << g) != 0 {
            idx.extend_from_slice(&l.idx[from as usize..end as usize]);
        }
        from = end;
    }
    // Only the points of what is worn go to the GPU: never 65,536 of them (a whole person has 24,000).
    let (mut worn, mut place_of) = (Vec::new(), vec![u32::MAX; l.pos.len()]);
    for i in &mut idx {
        let at = &mut place_of[*i as usize];
        if *at == u32::MAX {
            *at = worn.len() as u32;
            worn.push(*i as usize);
        }
        *i = *at;
    }
    // Alpha says what it is to figure.wesl: 1 cloth and such, 0.75 skin, 0.5 hair.
    let kind = |s: usize| [1.0, 0.75, 0.5][if s == slot::SKIN { 1 } else if s == slot::HAIR { 2 } else { 0 }];
    let col: Vec<[f32; 4]> = worn.iter().map(|&i| (tint[l.slot[i] as usize] * (0.3 + 0.7 * l.ao[i])).extend(kind(l.slot[i] as usize)).to_array()).collect();
    // Heads differ a little from look to look, about the joint the head turns on.
    let place: Vec<Vec3> = worn
        .iter()
        .map(|&i| {
            let share: f32 = (0..4).filter(|&k| l.joints[i][k] as usize == HEAD || l.joints[i][k] as usize >= LIDS).map(|k| l.weights[i][k]).sum();
            let at = Vec3::from(l.pos[i]);
            at + (at - p.bind[HEAD]) * (d.head - Vec3::ONE) * share
        })
        .collect();
    let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD).with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, worn.iter().map(|&i| l.uv[i]).collect::<Vec<_>>()).with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col).with_inserted_indices(Indices::U16(idx.into_iter().map(|i| i as u16).collect()));
    match pose {
        None => {
            m.insert_attribute(Mesh::ATTRIBUTE_POSITION, place);
            m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, worn.iter().map(|&i| l.nrm[i]).collect::<Vec<_>>());
            if !l.tan.is_empty() {
                m.insert_attribute(Mesh::ATTRIBUTE_TANGENT, worn.iter().map(|&i| l.tan[i]).collect::<Vec<_>>());
            }
            m.insert_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, VertexAttributeValues::Uint16x4(worn.iter().map(|&i| l.joints[i]).collect()));
            m.insert_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, worn.iter().map(|&i| l.weights[i]).collect::<Vec<_>>());
        }
        Some(t) => {
            let skin: [Mat4; J] = std::array::from_fn(|j| t[j].to_matrix() * Mat4::from_rotation_translation(p.frame[j], p.bind[j]).inverse());
            let (mut pos, mut nrm) = (Vec::with_capacity(worn.len()), Vec::with_capacity(worn.len()));
            for (&i, at) in worn.iter().zip(place) {
                let (mut a, mut n) = (Vec3::ZERO, Vec3::ZERO);
                for k in 0..4 {
                    let m = &skin[l.joints[i][k] as usize];
                    a += m.transform_point3(at) * l.weights[i][k];
                    n += m.transform_vector3(Vec3::from(l.nrm[i])) * l.weights[i][k];
                }
                pos.push(a.to_array());
                nrm.push(n.normalize_or(Vec3::Y).to_array());
            }
            m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
            m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nrm);
        }
    }
    m
}

/// A look of the cast, with its meshes (none drawn if the people didn't load).
pub(crate) fn figure(cast: &Cast, d: &Dress, meshes: &mut Assets<Mesh>) -> Figure {
    let person = d.cast.min(cast.people.len().saturating_sub(1));
    let Some(p) = cast.people.get(person) else {
        let legs = [people::THIGH, people::SHIN];
        return Figure { person, near: Handle::default(), far: Handle::default(), inverse: Handle::default(), offset: [Vec3::ZERO; J], legs, ankle: 0.08, dress: d.clone() };
    };
    let mut f = Figure { person, near: meshes.add(build(p, 0, d, None)), far: Handle::default(), inverse: p.inverse.clone(), offset: p.offset, legs: p.legs, ankle: p.ankle, dress: d.clone() };
    // Afar: mid-stride, a quarter of the way through it.
    let mut g = f.gait();
    let mut pose = g.pose(people::WALK, 0, 0.0);
    for _ in 0..12 {
        pose = g.pose(people::WALK, 0, 1.0 / 60.0);
    }
    f.far = meshes.add(build(p, 1, d, Some(&solve(&f, &rig(&f, &pose), Transform::IDENTITY))));
    f
}

/// The same from afar, standing instead of walking.
pub(crate) fn standing(cast: &Cast, f: &Figure) -> Mesh {
    cast.people.get(f.person).map_or_else(empty, |p| build(p, 1, &f.dress, Some(&solve(f, &rig(f, &f.gait().pose(0.0, 0, 0.0)), Transform::IDENTITY))))
}

fn empty() -> Mesh {
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, Vec::<[f32; 3]>::new()).with_inserted_indices(Indices::U32(Vec::new()))
}

/// A figure held still in `pose` as one mesh (feet at the origin, facing -z): passengers, boatmen at rest.
pub(crate) fn still(cast: &Cast, f: &Figure, pose: &Pose) -> Mesh {
    cast.people.get(f.person).map_or_else(empty, |p| build(p, 0, &f.dress, Some(&solve(f, &rig(f, pose), Transform::IDENTITY))))
}

/// The same, seated by `seat` (in its parent's metres).
pub(crate) fn still_seated(cast: &Cast, f: &Figure, seat: &Seat, lod: usize) -> Mesh {
    cast.people.get(f.person).map_or_else(empty, |p| build(p, lod, &f.dress, Some(&solve(f, &sit(f, seat), Transform::IDENTITY))))
}

// ---- Posing -------------------------------------------------------------------------------------------------

/// Joint rotations in their parents (straight is the identity), and where the pelvis is.
#[derive(Clone, Copy)]
pub(crate) struct Rig {
    pub(crate) rot: [Quat; J],
    pub(crate) pelvis: Vec3,
}

impl Default for Rig {
    fn default() -> Self {
        Rig { rot: [Quat::IDENTITY; J], pelvis: Vec3::ZERO }
    }
}

/// Each joint's place, from the pelvis out (`root` places the whole figure).
fn solve(f: &Figure, r: &Rig, root: Transform) -> [Transform; J] {
    let mut t = [Transform::IDENTITY; J];
    t[PELVIS] = Transform::from_translation(root.transform_point(r.pelvis)).with_rotation(root.rotation * r.rot[PELVIS]);
    for j in 1..J {
        let p = t[PARENT[j]];
        t[j] = Transform::from_translation(p.translation + p.rotation * f.offset[j]).with_rotation(p.rotation * r.rot[j]);
    }
    t
}

/// The sim's pose (saptara_sim::people `Pose`) as joint rotations: the same angles the old figure turned its
/// limbs by, with the torso shared between the spine and chest, the feet kept level and the hands relaxed.
fn rig(f: &Figure, p: &Pose) -> Rig {
    let mut r = Rig { pelvis: Vec3::new(0.0, p.hips, 0.0), ..default() };
    let torso = Quat::from_rotation_y(p.turn) * Quat::from_rotation_x(-p.bow) * Quat::from_rotation_z(-p.lean);
    r.rot[SPINE] = Quat::IDENTITY.slerp(torso, 0.45);
    r.rot[CHEST] = Quat::IDENTITY.slerp(torso, 0.55);
    // The hips over the leg that carries, the shoulders level again above them; walking, the hips turn with the stride.
    r.pelvis.x = p.sway;
    r.rot[PELVIS] = Quat::from_rotation_z(p.sway * 1.6) * Quat::from_rotation_y(p.twist);
    r.rot[SPINE] = r.rot[PELVIS].inverse() * Quat::from_rotation_z(p.sway * 1.1) * r.rot[SPINE];
    let look = p.look - p.turn * 0.8;
    r.rot[NECK] = Quat::from_rotation_y(look * 0.4) * Quat::from_rotation_x(p.bow * 0.2);
    r.rot[HEAD] = Quat::from_rotation_y(look * 0.6) * Quat::from_rotation_x(p.bow * 0.3); // the eyes stay on the way ahead
    for k in 0..2 {
        let (s, a, l) = (SIDE[k], p.arms[k], p.legs[k]);
        r.rot[ARM[k] + 1] = Quat::from_rotation_z(s * a[1]) * Quat::from_rotation_x(a[0]) * Quat::from_rotation_y(s * a[2]);
        r.rot[ARM[k] + 2] = Quat::from_rotation_z(s * a[4]) * Quat::from_rotation_x(a[3]);
        // A shown palm: half the turn along the forearm, half at the wrist, the fingers opening.
        let open = p.palms[k];
        r.rot[ARM[k] + 3] = Quat::from_rotation_y(-s * 0.75 * open);
        r.rot[ARM[k] + 4] = Quat::from_rotation_y(-s * 0.75 * open);
        r.rot[ARM[k] + 5] = Quat::from_rotation_z(-s * 0.3 * (1.0 - open));
        r.rot[ARM[k] + 6] = Quat::from_rotation_z(-s * 0.5 * (1.0 - 0.8 * open));
        // Standing, the feet are a little apart whichever way the hips lean, the toes turned out.
        let apart = ((s * 0.018 * p.stand - p.sway) / f.legs.iter().sum::<f32>()).atan();
        let out = Quat::from_rotation_y(-s * 0.2 * p.stand);
        r.rot[LEG[k]] = r.rot[PELVIS].inverse() * Quat::from_rotation_z(apart) * out * Quat::from_rotation_x(l[0]);
        r.rot[LEG[k] + 1] = Quat::from_rotation_x(-l[1]);
        let [heel, toes] = people::foot(p, k, f.legs, f.ankle);
        r.rot[LEG[k] + 2] = Quat::from_rotation_x(-(l[0] - l[1] + heel).clamp(-1.2, 1.2)) * Quat::from_rotation_z(-apart);
        r.rot[LEG[k] + 3] = Quat::from_rotation_x(toes);
    }
    if p.join > 0.0 {
        join(f, &mut r, p.join);
    }
    r
}

/// A rotation whose -y points along `down` and whose -z leans toward `front` (both in the same frame).
fn aim(down: Vec3, front: Vec3) -> Quat {
    let y = -down.normalize_or(Vec3::NEG_Y);
    let z = (-front).reject_from(y).normalize_or(Vec3::Z.reject_from(y).normalize_or(Vec3::X));
    Quat::from_mat3(&Mat3::from_cols(y.cross(z), y, z))
}

/// Brings an arm's wrist to `w`, its elbow toward `pole` and its hand turned as `hand`, half the turn along the
/// forearm; `t` is where the joints are (`solve`).
fn reach(f: &Figure, r: &mut Rig, k: usize, t: &[Transform; J], w: Vec3, pole: Vec3, hand: Quat) {
    let (shoulder, parent) = (t[ARM[k] + 1].translation, t[ARM[k]].rotation);
    let (upper, fore) = (f.offset[ARM[k] + 2].length(), f.offset[ARM[k] + 3].length() + f.offset[ARM[k] + 4].length());
    let elbow = Vec3::from(people::bend(shoulder.to_array(), w.to_array(), upper, fore, pole.to_array()));
    // The forearm bends forward from the upper arm: its -z leans toward where the forearm goes.
    let up = aim(elbow - shoulder, w - elbow);
    let hinge = up * Vec3::X;
    let y = -(w - elbow).normalize_or(Vec3::NEG_Y);
    let lo = Quat::from_mat3(&Mat3::from_cols(hinge.reject_from(y).normalize_or(Vec3::X), y, hinge.reject_from(y).normalize_or(Vec3::X).cross(y)));
    // The forearm only turns about itself; the rest of the way is the wrist's.
    let x = (hand * Vec3::X).reject_from(y).normalize_or(lo * Vec3::X);
    let twist = lo.slerp(Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y))), 0.5);
    r.rot[ARM[k] + 1] = parent.inverse() * up;
    r.rot[ARM[k] + 2] = up.inverse() * lo;
    r.rot[ARM[k] + 3] = lo.inverse() * twist;
    r.rot[ARM[k] + 4] = twist.inverse() * hand;
}

/// Palms together before the chest, fingers up, elbows out: `w` of the way there from `r`'s arms.
fn join(f: &Figure, r: &mut Rig, w: f32) {
    let mut to = *r;
    let t = solve(f, r, Transform::IDENTITY);
    let chest = t[CHEST];
    // The left palm (+x) faces the right one (-x); the thumbs are toward the chest.
    let hand = chest.rotation * Quat::from_rotation_x(-0.25) * Quat::from_mat3(&Mat3::from_cols(Vec3::X, Vec3::NEG_Y, Vec3::NEG_Z));
    let shoulder = f.offset[ARM[0]].y + f.offset[ARM[0] + 1].y;
    let size = f.legs.iter().sum::<f32>() / people::HIPS;
    for k in 0..2 {
        let s = SIDE[k];
        let wrist = chest.transform_point(Vec3::new(s * 0.022, shoulder - 0.2 * size, -0.25 * size));
        let pole = t[ARM[k] + 1].translation + chest.rotation * Vec3::new(s * 0.7, -0.6, 0.0);
        reach(f, &mut to, k, &t, wrist, pole, hand);
        to.rot[ARM[k] + 5] = Quat::IDENTITY;
        to.rot[ARM[k] + 6] = Quat::IDENTITY;
    }
    r.blend_arms(&to, w);
}

/// Where a figure sits and what it holds, in the metres of whatever it sits on (its parent): the middle of the
/// hip joints, each sole's middle and each hand's grip, left then right. A figure without hands to place lets
/// its arms rest (`hands` none); `bow` leans it forward from the hips, radians (none: as the grips need).
#[derive(Clone, Copy)]
pub(crate) struct Seat {
    pub(crate) hips: Vec3,
    pub(crate) feet: [Vec3; 2],
    pub(crate) hands: Option<[Vec3; 2]>,
    pub(crate) bow: Option<f32>,
    /// Knees pushed out (metres at the knee), to clear a fuel tank or a passenger.
    pub(crate) knees_out: f32,
    /// The hands reach up to what they hold, palms forward, as to a strap; else forward over a bar, palms down.
    pub(crate) up: bool,
}

impl Seat {
    /// Astride a two-wheeler: where the hips are, the right sole and the right hand (the left ones mirror them).
    pub(crate) const fn astride(hips: Vec3, sole: Vec3, hand: Vec3, knees_out: f32) -> Self {
        Seat { hips, feet: [Vec3::new(-sole.x, sole.y, sole.z), sole], hands: Some([Vec3::new(-hand.x, hand.y, hand.z), hand]), bow: None, knees_out, up: false }
    }
}

/// The figure seated: hips at the seat, feet on their pegs, hands on their grips, by reaching each limb
/// (saptara_sim::people `bend`), knees forward and elbows out and down.
pub(crate) fn sit(f: &Figure, s: &Seat) -> Rig {
    let mut r = Rig { pelvis: s.hips, ..default() };
    let lean = |r: &mut Rig, bow: f32| {
        let t = Quat::from_rotation_x(-bow);
        r.rot[SPINE] = Quat::IDENTITY.slerp(t, 0.5);
        r.rot[CHEST] = Quat::IDENTITY.slerp(t, 0.5);
        r.rot[HEAD] = Quat::from_rotation_x(bow * 0.6);
    };
    let (upper, fore) = (f.offset[ARM[0] + 2].length(), f.offset[ARM[0] + 3].length() + f.offset[ARM[0] + 4].length());
    let wrist = |grip: Vec3| grip + if s.up { Vec3::new(0.0, -0.08, 0.015) } else { Vec3::new(0.0, 0.025, 0.05) };
    match (s.bow, s.hands) {
        (Some(b), _) => lean(&mut r, b),
        (None, Some(h)) => {
            // As upright as reaching the grips allows, elbows a little bent.
            let mut best = (f32::MAX, 0.0);
            for k in 0..14 {
                let b = k as f32 * 0.05;
                lean(&mut r, b);
                let t = solve(f, &r, Transform::IDENTITY);
                let d = (0..2).map(|i| t[ARM[i] + 1].translation.distance(wrist(h[i]))).fold(0.0f32, f32::max);
                let miss = (d - 0.9 * (upper + fore)).abs() + b * 0.05;
                if miss < best.0 {
                    best = (miss, b);
                }
            }
            lean(&mut r, best.1);
        }
        _ => lean(&mut r, 0.1),
    }
    for k in 0..2 {
        let s_ = SIDE[k];
        // Legs: knee toward the front and up, sole flat.
        let t = solve(f, &r, Transform::IDENTITY);
        let (hip, parent) = (t[LEG[k]].translation, t[PELVIS].rotation);
        let ankle = s.feet[k] + Vec3::new(0.0, f.ankle, 0.04);
        let pole = hip + Vec3::new(s_ * (0.15 + s.knees_out * 4.0), 0.5, -1.0);
        let knee = Vec3::from(people::bend(hip.to_array(), ankle.to_array(), f.legs[0], f.legs[1] - f.ankle, pole.to_array()));
        let thigh = aim(knee - hip, -(ankle - knee));
        let shin = aim(ankle - knee, -(ankle - knee).cross(thigh * Vec3::X));
        let shin = Quat::from_mat3(&Mat3::from_cols(thigh * Vec3::X, shin * Vec3::Y, (thigh * Vec3::X).cross(shin * Vec3::Y)));
        r.rot[LEG[k]] = parent.inverse() * thigh;
        r.rot[LEG[k] + 1] = thigh.inverse() * shin;
        r.rot[LEG[k] + 2] = shin.inverse();
    }
    let Some(hands) = s.hands else {
        for k in 0..2 {
            r.rot[ARM[k] + 1] = Quat::from_rotation_z(SIDE[k] * 0.12) * Quat::from_rotation_x(0.35);
            r.rot[ARM[k] + 2] = Quat::from_rotation_x(0.9);
        }
        return r;
    };
    for k in 0..2 {
        let s_ = SIDE[k];
        let t = solve(f, &r, Transform::IDENTITY);
        let shoulder = t[ARM[k] + 1].translation;
        let w = wrist(hands[k]);
        let pole = shoulder + Vec3::new(s_ * 0.45, -0.7, 0.35);
        // The hand closes round the grip, its palm (+x on the left, -x on the right) to the ground, or ahead.
        let ahead = (hands[k] - w).normalize_or(Vec3::NEG_Z) + if s.up { Vec3::ZERO } else { Vec3::new(0.0, -0.4, -0.3) };
        let palm = if s.up { Vec3::NEG_Z } else { Vec3::NEG_Y };
        let hy = -ahead.normalize();
        let hx = (palm * -s_).reject_from(hy).normalize_or(Vec3::X);
        let hand = Quat::from_mat3(&Mat3::from_cols(hx, hy, hx.cross(hy)));
        reach(f, &mut r, k, &t, w, pole, hand);
        r.rot[ARM[k] + 5] = Quat::from_rotation_z(-s_ * 1.25);
        r.rot[ARM[k] + 6] = Quat::from_rotation_z(-s_ * 1.35);
    }
    r
}

// ---- A posed person -----------------------------------------------------------------------------------------

/// A person close by: a skinned mesh and its joints under one root, posed each frame. The root stands where the
/// feet are, facing -z (or where its parent seats it).
pub(crate) struct Body {
    pub(crate) root: Entity,
    joints: [Entity; J],
    mesh: Entity,
    /// The same again upside down in the water (`reflect`).
    image: Option<Entity>,
    figure: Figure,
}

impl Body {
    /// A person in look `f`, hidden until posed.
    pub(crate) fn spawn(commands: &mut Commands, f: &Figure, cast: &Cast) -> Self {
        let root = commands.spawn((Transform::default(), Visibility::Hidden)).id();
        let rest = solve(f, &Rig { pelvis: Vec3::Y * f.legs.iter().sum::<f32>(), ..default() }, Transform::IDENTITY);
        let joints = rest.map(|t| commands.spawn((t, ChildOf(root))).id());
        let mesh = commands
            .spawn((
                Mesh3d(f.near.clone()),
                MeshMaterial3d(cast.material.clone()),
                SkinnedMesh { inverse_bindposes: f.inverse.clone(), joints: joints.to_vec() },
                // The joints move the mesh anywhere round the root: seated, arms up, mid-jump.
                Aabb::from_min_max(Vec3::new(-1.0, -0.6, -1.2), Vec3::new(1.0, 2.4, 1.0)),
                NoAutoAabb,
                Transform::default(),
                ChildOf(root),
            ))
            .id();
        commands.entity(root).insert(Eyes::of(&joints, f));
        Body { root, joints, mesh, image: None, figure: f.clone() }
    }

    /// Draws the person once more in `material`, moving as they do: their image in the water.
    pub(crate) fn reflect(&mut self, commands: &mut Commands, material: impl Bundle) {
        let f = &self.figure;
        let skin = SkinnedMesh { inverse_bindposes: f.inverse.clone(), joints: self.joints.to_vec() };
        let around = Aabb::from_min_max(Vec3::new(-1.0, -0.6, -1.2), Vec3::new(1.0, 2.4, 1.0));
        self.image = Some(commands.spawn((Mesh3d(f.near.clone()), material, skin, around, NoAutoAabb, bevy::light::NotShadowCaster, Transform::default(), ChildOf(self.root))).id());
    }

    /// The same person in another look, or another person: the joints stay.
    pub(crate) fn dress(&mut self, commands: &mut Commands, f: &Figure) {
        for mesh in [Some(self.mesh), self.image].into_iter().flatten() {
            commands.entity(mesh).insert((Mesh3d(f.near.clone()), SkinnedMesh { inverse_bindposes: f.inverse.clone(), joints: self.joints.to_vec() }));
        }
        commands.entity(self.root).insert(Eyes::of(&self.joints, f));
        self.figure = f.clone();
    }

    /// The entities with meshes, for shadows.
    pub(crate) fn meshes(&self) -> &[Entity] {
        std::slice::from_ref(&self.mesh)
    }

    /// Stands the figure with its feet at `at`, facing `heading`, in `pose`.
    pub(crate) fn pose<F: QueryFilter>(&self, pose: &Pose, at: Vec3, heading: f32, parts: &mut Query<&mut Transform, F>) {
        self.stand(at, heading, parts);
        self.place(&rig(&self.figure, pose), parts);
    }

    /// Puts the figure's root at `at`, facing `heading`; its joints stay as they were.
    pub(crate) fn stand<F: QueryFilter>(&self, at: Vec3, heading: f32, parts: &mut Query<&mut Transform, F>) {
        if let Ok(mut t) = parts.get_mut(self.root) {
            *t = Transform::from_translation(at).with_rotation(Quat::from_rotation_y(heading));
        }
    }

    /// Puts the joints where `r` has them, in the root's metres.
    pub(crate) fn place<F: QueryFilter>(&self, r: &Rig, parts: &mut Query<&mut Transform, F>) {
        for (e, t) in self.joints.into_iter().zip(solve(&self.figure, r, Transform::IDENTITY)) {
            if let Ok(mut tr) = parts.get_mut(e) {
                *tr = t;
            }
        }
    }

    /// The rig for `pose`, to blend with another (`Rig::blend`).
    pub(crate) fn rig(&self, pose: &Pose) -> Rig {
        rig(&self.figure, pose)
    }

    /// The rig seated by `seat`, in the root's metres.
    pub(crate) fn seated(&self, seat: &Seat) -> Rig {
        sit(&self.figure, seat)
    }
}

/// Eyes that blink and wander, whatever the body does, and the mouth and brows of who speaks.
#[derive(Component)]
struct Eyes {
    head: Entity,
    parts: [Entity; 5],
    offset: [Vec3; 5],
}

impl Eyes {
    fn of(joints: &[Entity; J], f: &Figure) -> Self {
        Eyes { head: joints[HEAD], parts: [0, 1, 2, 3, 4].map(|k| joints[LIDS + k]), offset: [0, 1, 2, 3, 4].map(|k| f.offset[LIDS + k]) }
    }
}

/// Someone who looks back at whoever looks at them from less than `HEEDS` metres away, and may speak.
#[derive(Component)]
pub(crate) struct Heeds {
    /// Theirs in `set_others`, to know their voice by (`crate::voice`).
    id: u32,
    /// How far open their mouth is, and how much they stress what they say, 0..1.
    open: f32,
    stress: f32,
}

impl Heeds {
    pub(crate) fn of(id: u32) -> Self {
        Heeds { id, open: 0.0, stress: 0.0 }
    }

    /// The voice at `loud` for `dt` seconds more.
    fn say(&mut self, loud: f32, dt: f32) {
        self.open += (loud - self.open) * (1.0 - (-40.0 * dt).exp());
        // Brows and head go with whole words, not with syllables.
        let t = ((loud - 0.45) / 0.45).clamp(0.0, 1.0);
        self.stress += (t * t * (3.0 - 2.0 * t) - self.stress) * (1.0 - (-5.0 * dt).exp());
    }
}
pub(crate) const HEEDS: f32 = 5.0;

/// How far shut a pair of lids is (0..1) and where the eyes look (radians left, up), `t` seconds into person `n`'s life.
fn gaze(t: f32, n: i32) -> (f32, Vec2) {
    let own = |k: i32, s: i32| hash(n.wrapping_mul(131).wrapping_add(k), s, SEED);
    // A blink every three seconds or so, each at its own moment; now and then two.
    let (k, x) = ((t / 3.1).floor() as i32, t.rem_euclid(3.1) - 2.4 * own((t / 3.1).floor() as i32, 81));
    let shut = |x: f32| if (0.0..0.24).contains(&x) { (x / 0.24 * std::f32::consts::PI).sin().powf(0.6) } else { 0.0 };
    let shut = shut(x).max(if own(k, 82) < 0.15 { shut(x - 0.36) } else { 0.0 });
    // The eyes rest on one thing, then jump to the next.
    let (k, x) = ((t / 1.3).floor() as i32, t.rem_euclid(1.3));
    let at = |k: i32| if own(k, 83) < 0.45 { Vec2::ZERO } else { Vec2::new(own(k, 84) - 0.5, own(k, 85) - 0.55) * Vec2::new(0.36, 0.14) };
    (shut, at(k - 1).lerp(at(k), (x / 0.05).min(1.0)))
}

/// Turns everyone's eyes and lids, and moves the mouth of who speaks, after whatever posed the head.
fn eyes(time: Res<Time>, real: Res<Time<Real>>, mut faces: Query<(Entity, &Eyes, &InheritedVisibility, Option<&mut Heeds>)>, view: Query<Entity, With<crate::FollowCamera>>, mut parts: Query<&mut Transform>) {
    let view = view.single().ok().and_then(|e| parts.get(e).ok()).map(|t| t.translation);
    let voice = crate::inbox().voice;
    for (e, f, seen, mut heeds) in &mut faces {
        if !seen.get() {
            continue;
        }
        let Ok(mut head) = parts.get(f.head).copied() else { continue };
        let (mut open, mut stress) = (0.0, 0.0);
        if let Some(h) = heeds.as_mut() {
            // By the clock on the wall: a mouth shuts while the game is paused too.
            let loud = if h.id == voice.0 { voice.1 } else { 0.0 };
            h.say(loud, real.delta_secs());
            (open, stress) = (h.open, h.stress);
            if stress > 0.001 && !crate::camera::calm() {
                head.rotation *= Quat::from_rotation_x(-NOD * stress);
                if let Ok(mut t) = parts.get_mut(f.head) {
                    *t = head;
                }
            }
        }
        let n = e.index_u32() as i32;
        let (shut, look) = gaze(time.elapsed_secs() + 7.0 * hash(n, 80, SEED), n);
        // To the viewer, leaving them for a moment now and then.
        let to = view.filter(|_| heeds.is_some()).map(|v| head.rotation.inverse() * (v - head.transform_point(f.offset[0]))).filter(|d| d.length() < HEEDS && -d.z > d.x.abs());
        let look = to.map_or(look, |d| look * 0.3 + Vec2::new((-d.x).atan2(-d.z).clamp(-0.5, 0.5), d.y.atan2(-d.z).clamp(-0.3, 0.3)));
        let turn = Quat::from_rotation_y(look.x) * Quat::from_rotation_x(look.y);
        let lids = Quat::from_rotation_x(look.y * 0.5 - LID_REST - (LID_SHUT - LID_REST) * shut);
        let jaw = Quat::from_rotation_x(JAW_SHUT - JAW_OPEN * open);
        for (((part, offset), q), up) in f.parts.into_iter().zip(f.offset).zip([lids, turn, turn, jaw, Quat::IDENTITY]).zip([0.0, 0.0, 0.0, 0.0, BROWS * stress]) {
            if let Ok(mut t) = parts.get_mut(part) {
                *t = head * Transform::from_translation(offset + Vec3::Y * up).with_rotation(q);
            }
        }
    }
}
/// How far the upper lids come down from as modelled: at rest, and shut (radians about the eyes).
const LID_REST: f32 = 0.04;
const LID_SHUT: f32 = 0.62;
/// How far the jaw goes up from as modelled, lips a little apart, to shut them; and down from there at the loudest (radians).
const JAW_SHUT: f32 = 0.02;
const JAW_OPEN: f32 = 0.12;
/// On a stressed word: how far the head nods (radians) and the brows go up (metres).
const NOD: f32 = 0.05;
const BROWS: f32 = 0.003;

impl Rig {
    /// Turns the head to the left.
    pub(crate) fn look(&mut self, by: f32) {
        self.rot[HEAD] = Quat::from_rotation_y(by) * self.rot[HEAD];
    }

    /// All of `other`, `w` of the way to it (0 none).
    pub(crate) fn blend(&mut self, other: &Rig, w: f32) {
        self.pelvis = self.pelvis.lerp(other.pelvis, w);
        for (a, b) in self.rot.iter_mut().zip(&other.rot) {
            *a = a.slerp(*b, w);
        }
    }

    /// The arms of `other`, `w` of the way to them (0 none).
    pub(crate) fn blend_arms(&mut self, other: &Rig, w: f32) {
        for arm in ARM {
            for j in arm..arm + 7 {
                self.rot[j] = self.rot[j].slerp(other.rot[j], w);
            }
        }
    }
}

// ---- Dress: the casting sheet -------------------------------------------------------------------------------

/// What a person looks like: which of the cast (pipeline/people/cast.ts `CAST`) and the colours they wear.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Dress {
    pub(crate) cast: usize,
    /// The head's breadth, height and depth against its body's as built: one body, many faces.
    pub(crate) head: Vec3,
    pub(crate) skin: Rgb,
    pub(crate) hair: Rgb,
    pub(crate) top: Rgb,
    /// A shirt under a jacket, a sari's blouse.
    pub(crate) shirt: Rgb,
    pub(crate) legs: Rgb,
    pub(crate) shoes: Rgb,
    /// A sari, shawl or dupatta.
    pub(crate) wrap: Rgb,
    pub(crate) pack: Option<Rgb>,
    /// A life vest (in a doonga).
    pub(crate) vest: bool,
    /// A helmet instead of the hair or hat.
    pub(crate) helmet: Option<Rgb>,
    /// Someone the player meets face to face: with strands of hair and lashes, where the cast has them.
    pub(crate) close: bool,
}

/// The cast as cast.ts lists it.
pub(crate) mod who {
    pub const JACKET: usize = 0;
    pub const SHIRT: usize = 1;
    pub const WORK_SHIRT: usize = 2;
    pub const DAURA: usize = 3;
    pub const SWEATER: usize = 4;
    pub const POLO: usize = 5;
    pub const TREKKER: usize = 6;
    pub const SCHOOLBOY: usize = 7;
    pub const KURTA: usize = 8;
    pub const KURTA_SHAWL: usize = 9;
    pub const SARI: usize = 10;
    pub const ELDER_SARI: usize = 11;
    pub const JEANS: usize = 12;
    pub const SCHOOLGIRL: usize = 13;
    pub const TREKKER_WOMAN: usize = 14;
    pub const GURUNG_WOMAN: usize = 15;
    pub const GURUNG_MAN: usize = 16;
    pub const MAGAR_WOMAN: usize = 17;
    pub const MAGAR_MAN: usize = 18;
    pub const NEWAR_WOMAN: usize = 19;
    pub const NEWAR_MAN: usize = 20;
    pub const LUNGI: usize = 21;
    pub const TAMANG_WOMAN: usize = 22;
    pub const TAMANG_MAN: usize = 23;
    pub const CHUBA_WOMAN: usize = 24;
    pub const GUNYU_CHOLO: usize = 25;
    pub const THARU_WOMAN: usize = 26;
    pub const DHOTI: usize = 27;
    pub const MONK: usize = 28;
}

/// Whether one of the cast is a woman or girl.
pub(crate) fn woman(cast: usize) -> bool {
    use who::*;
    matches!(cast, KURTA..=TREKKER_WOMAN | GURUNG_WOMAN | MAGAR_WOMAN | NEWAR_WOMAN | LUNGI | TAMANG_WOMAN | CHUBA_WOMAN | GUNYU_CHOLO | THARU_WOMAN)
}

const SEED: i32 = 1_207;

/// Look `i`'s head: a few hundredths broader or narrower, longer or shorter, deeper or flatter.
fn head(i: i32) -> Vec3 {
    Vec3::ONE + (Vec3::new(hash(i, 60, SEED), hash(i, 61, SEED), hash(i, 62, SEED)) - 0.5) * Vec3::new(0.09, 0.07, 0.06)
}

fn pick(list: &[Rgb], i: i32, k: i32) -> Rgb {
    list[(hash(i, k, SEED) * list.len() as f32) as usize % list.len()]
}

/// Skin tones of the valley, from photos of Pokhara's streets: warm browns, lighter and darker.
const SKIN: [Rgb; 7] = [[0.62, 0.45, 0.34], [0.55, 0.39, 0.29], [0.68, 0.5, 0.38], [0.48, 0.33, 0.24], [0.6, 0.42, 0.31], [0.72, 0.55, 0.43], [0.52, 0.36, 0.26]];
const VISITOR_SKIN: [Rgb; 5] = [[0.9, 0.74, 0.64], [0.82, 0.63, 0.51], [0.45, 0.3, 0.21], [0.94, 0.79, 0.7], [0.74, 0.57, 0.45]];
const BLACK_HAIR: Rgb = [0.085, 0.075, 0.07];
const GREY_HAIR: Rgb = [0.55, 0.54, 0.52];
const GREYING_HAIR: Rgb = [0.27, 0.26, 0.25];
const VISITOR_HAIR: [Rgb; 4] = [[0.3, 0.19, 0.1], [0.72, 0.57, 0.34], BLACK_HAIR, [0.46, 0.29, 0.16]];
const HOMESPUN: Rgb = [0.88, 0.86, 0.8];
const SHIRTS: [Rgb; 8] = [[0.76, 0.76, 0.73], [0.55, 0.68, 0.84], [0.45, 0.13, 0.15], [0.52, 0.52, 0.5], [0.4, 0.43, 0.3], [0.2, 0.25, 0.4], [0.86, 0.82, 0.7], [0.7, 0.35, 0.2]];
const JACKETS: [Rgb; 6] = [[0.09, 0.09, 0.1], [0.3, 0.18, 0.1], [0.16, 0.23, 0.18], [0.13, 0.16, 0.3], [0.34, 0.35, 0.37], [0.42, 0.11, 0.1]];
const TROUSERS: [Rgb; 6] = [[0.14, 0.18, 0.3], [0.09, 0.09, 0.1], [0.5, 0.44, 0.32], [0.3, 0.3, 0.32], [0.22, 0.17, 0.13], [0.2, 0.24, 0.38]];
const KURTA: [Rgb; 8] = [[0.6, 0.1, 0.2], [0.82, 0.6, 0.15], [0.1, 0.45, 0.45], [0.85, 0.42, 0.55], [0.2, 0.3, 0.68], [0.2, 0.5, 0.28], [0.85, 0.42, 0.15], [0.45, 0.2, 0.52]];
const SARI: [Rgb; 7] = [[0.72, 0.07, 0.1], [0.1, 0.5, 0.25], [0.9, 0.45, 0.1], [0.85, 0.3, 0.5], [0.15, 0.3, 0.65], [0.85, 0.7, 0.15], [0.5, 0.1, 0.35]];
const LUNGI: [Rgb; 4] = [[0.38, 0.1, 0.14], [0.16, 0.2, 0.36], [0.14, 0.3, 0.22], [0.34, 0.2, 0.14]];
const SHAWL: [Rgb; 5] = [[0.85, 0.8, 0.7], [0.45, 0.1, 0.15], [0.4, 0.4, 0.42], [0.12, 0.12, 0.12], [0.6, 0.45, 0.3]];
const VISITOR_TOPS: [Rgb; 6] = [[0.8, 0.15, 0.12], [0.1, 0.5, 0.55], [0.95, 0.8, 0.2], [0.92, 0.92, 0.9], [0.25, 0.45, 0.75], [0.3, 0.55, 0.3]];
pub(crate) const PACKS: [Rgb; 5] = [[0.85, 0.35, 0.1], [0.15, 0.3, 0.6], [0.2, 0.45, 0.25], [0.7, 0.1, 0.1], [0.25, 0.25, 0.28]];
const SHOES: [Rgb; 4] = [[0.07, 0.06, 0.06], [0.28, 0.17, 0.1], [0.86, 0.86, 0.85], [0.16, 0.16, 0.18]];
const HELMETS: [Rgb; 6] = [[0.9, 0.9, 0.88], [0.7, 0.08, 0.08], [0.07, 0.07, 0.08], [0.15, 0.25, 0.6], [0.9, 0.75, 0.1], [0.5, 0.5, 0.52]];

/// The people of Pokhara's streets, `LOOKS` ways: men in shirts, jackets and sweaters, older men in daura
/// suruwal and a dhaka topi, women in kurta suruwal, jeans or saris with shawls, schoolchildren in uniform, and
/// Lakeside's trekkers with their packs. After those, `FESTIVE` looks: the hills' and valley's own dress, for the
/// temple and the odd passer-by dressed for an occasion.
pub(crate) const LOOKS: usize = 41;
const FESTIVE: usize = 15;
const CAST_OF: [usize; LOOKS] = [1, 2, 5, 1, 2, 0, 4, 0, 4, 3, 3, 8, 12, 9, 10, 11, 7, 7, 13, 6, 6, 14, 21, 21, 0, 5, 15, 15, 16, 17, 18, 19, 19, 20, 22, 23, 24, 25, 26, 27, 28];

/// The look of the street's walker `i`: today's clothes, one in sixteen in the dress of an occasion.
pub(crate) fn walker(i: i32) -> usize {
    let r = hash(i, 51, SEED);
    let street = LOOKS - FESTIVE;
    if hash(i, 52, SEED) < 1.0 / 16.0 { festive((r * FESTIVE as f32) as usize) } else { (r * street as f32) as usize % street }
}

/// The looks of an occasion, in turn.
pub(crate) fn festive(k: usize) -> usize {
    LOOKS - FESTIVE + k % FESTIVE
}

pub(crate) fn dress(i: usize) -> Dress {
    let n = i as i32;
    let c = |list: &[Rgb], k: i32| pick(list, n, k);
    let cast = CAST_OF[i % LOOKS];
    let mut d = Dress { cast, head: head(n), skin: c(&SKIN, 1), hair: BLACK_HAIR, top: c(&SHIRTS, 2), shirt: c(&SHIRTS[..2], 3), legs: c(&TROUSERS, 4), shoes: c(&SHOES[..2], 5), wrap: c(&SHAWL, 6), pack: None, vest: false, helmet: None, close: false };
    match cast {
        who::JACKET | who::SWEATER => d.top = c(&JACKETS, 7),
        who::DAURA => (d.top, d.shirt, d.legs, d.hair) = (c(&JACKETS[..3], 7), [0.74, 0.715, 0.65], [0.86, 0.84, 0.78], GREY_HAIR),
        who::KURTA | who::KURTA_SHAWL => {
            let k = c(&KURTA, 8);
            (d.top, d.legs, d.wrap) = (k, if i.is_multiple_of(2) { [0.9, 0.88, 0.82] } else { k }, c(&SHAWL, 9));
            if cast == who::KURTA {
                d.wrap = c(&KURTA, 10);
            }
        }
        who::JEANS => (d.top, d.legs, d.pack) = (c(&KURTA, 8), [0.16, 0.22, 0.4], Some(c(&PACKS, 11))),
        who::SARI | who::ELDER_SARI => {
            (d.wrap, d.shirt) = (c(&SARI, 8), c(&SARI, 12));
            if cast == who::ELDER_SARI {
                (d.hair, d.wrap) = (GREY_HAIR, c(&SARI, 13));
            }
        }
        who::SCHOOLBOY | who::SCHOOLGIRL => {
            // School uniform: a navy or maroon sweater over a white shirt, grey or navy below, a satchel.
            let colour = [[0.12, 0.14, 0.32], [0.42, 0.1, 0.14]][i % 2];
            (d.top, d.shirt, d.legs, d.shoes, d.pack) = (colour, [0.93, 0.94, 0.95], [[0.38, 0.38, 0.4], [0.12, 0.15, 0.3]][i % 2], SHOES[0], Some(c(&PACKS, 11)));
        }
        who::TREKKER | who::TREKKER_WOMAN => {
            (d.skin, d.hair, d.top, d.pack, d.shoes) = (c(&VISITOR_SKIN, 1), c(&VISITOR_HAIR, 14), c(&VISITOR_TOPS, 2), Some(c(&PACKS, 11)), [0.32, 0.23, 0.16]);
            d.legs = [[0.5, 0.45, 0.33], [0.3, 0.31, 0.33]][i % 2];
        }
        who::GURUNG_WOMAN => (d.top, d.shirt, d.legs, d.wrap) = ([[0.42, 0.07, 0.13], [0.16, 0.18, 0.46]][i % 2], [0.13, 0.25, 0.55], [[0.13, 0.2, 0.45], [0.36, 0.1, 0.2]][i % 2], [[0.09, 0.08, 0.09], [0.45, 0.05, 0.09]][i % 2]),
        who::MAGAR_WOMAN => (d.top, d.shirt, d.legs, d.wrap) = ([[0.09, 0.08, 0.09], [0.5, 0.06, 0.1]][i % 2], [0.9, 0.75, 0.1], [0.12, 0.13, 0.25], [0.5, 0.08, 0.1]),
        who::GURUNG_MAN | who::MAGAR_MAN => (d.top, d.shirt, d.legs, d.wrap) = (HOMESPUN, HOMESPUN, HOMESPUN, [0.8, 0.76, 0.64]),
        who::NEWAR_WOMAN => (d.shirt, d.wrap) = (HOMESPUN, [HOMESPUN, [0.07, 0.36, 0.22]][i % 2]),
        who::NEWAR_MAN => (d.top, d.shirt, d.legs) = ([0.55, 0.52, 0.46], HOMESPUN, [0.55, 0.52, 0.46]),
        who::LUNGI => (d.hair, d.top, d.shirt, d.legs) = (if i.is_multiple_of(2) { GREY_HAIR } else { BLACK_HAIR }, c(&KURTA, 8), c(&TROUSERS, 12), c(&LUNGI, 13)),
        who::TAMANG_WOMAN => (d.top, d.shirt) = ([0.13, 0.2, 0.5], [0.9, 0.75, 0.1]),
        who::TAMANG_MAN => (d.top, d.legs) = ([0.88, 0.84, 0.72], [0.2, 0.19, 0.2]),
        // Blouse, chuba and sash.
        who::CHUBA_WOMAN => (d.top, d.legs, d.shirt) = ([0.88, 0.7, 0.72], [0.1, 0.13, 0.32], [0.3, 0.07, 0.12]),
        who::GUNYU_CHOLO => (d.top, d.shirt) = ([0.48, 0.05, 0.12], [0.9, 0.75, 0.3]),
        who::THARU_WOMAN => (d.shirt, d.wrap) = ([0.62, 0.1, 0.2], [0.1, 0.09, 0.1]),
        who::DHOTI => (d.top, d.legs, d.wrap) = (c(&SHIRTS[..2], 2), HOMESPUN, [0.62, 0.12, 0.1]),
        who::MONK => (d.top, d.legs, d.wrap) = ([0.62, 0.3, 0.08], [0.32, 0.05, 0.08], [0.36, 0.06, 0.09]),
        _ => {}
    }
    if i == 4 {
        d.hair = GREYING_HAIR;
    }
    d
}

/// A scooter or motorbike rider in the street's traffic: men mostly, in jackets or shirts and a helmet; a
/// pillion often a woman in a kurta, often bareheaded.
pub(crate) fn rider_dress(n: i32, pillion: bool) -> Dress {
    let c = |list: &[Rgb], k: i32| pick(list, n, k);
    let woman = pillion && hash(n, 30, SEED) < 0.6;
    let cast = if woman { who::KURTA } else { [who::JACKET, who::SHIRT, who::WORK_SHIRT, who::POLO][(hash(n, 31, SEED) * 4.0) as usize % 4] };
    let mut d = dress(0);
    (d.cast, d.head, d.skin, d.legs, d.shoes, d.pack) = (cast, head(n + 100), c(&SKIN, 38), c(&TROUSERS, 37), c(&SHOES, 39), None);
    d.top = if woman { c(&KURTA, 31) } else if cast == who::JACKET { c(&JACKETS, 33) } else { c(&SHIRTS, 34) };
    if woman {
        (d.legs, d.wrap) = (d.top, c(&KURTA, 32));
    }
    d.helmet = (!pillion || hash(n, 35, SEED) < 0.4).then(|| c(&HELMETS, 36));
    d
}

/// The player's own look: a green jacket over a white shirt and jeans, white trainers. Players carry no bag.
pub(crate) fn my_dress() -> Dress {
    Dress { cast: who::JACKET, head: Vec3::ONE, skin: [0.37, 0.255, 0.195], hair: BLACK_HAIR, top: [0.2, 0.25, 0.2], shirt: [0.9, 0.9, 0.88], legs: [0.2, 0.235, 0.3], shoes: [0.88, 0.88, 0.86], wrap: [0.5; 3], pack: None, vest: false, helmet: None, close: true }
}

/// What a player chose in the wardrobe (content/wardrobe.json): outfit, face, skin, hair and colour, each an index.
/// All zeros is the player's look before choosing. From the network too: an index past its list means its first.
pub(crate) type Look = [u8; 5];

/// The outfits a player may wear, in content/wardrobe.json's order: every one has a helmet for riding.
const OUTFITS: [usize; 22] = [
    who::JACKET, who::SHIRT, who::POLO, who::SWEATER, who::JEANS, who::KURTA, who::KURTA_SHAWL, who::SARI, who::LUNGI, who::DAURA, who::GUNYU_CHOLO,
    who::GURUNG_WOMAN, who::GURUNG_MAN, who::MAGAR_WOMAN, who::MAGAR_MAN, who::TAMANG_WOMAN, who::TAMANG_MAN, who::NEWAR_WOMAN, who::NEWAR_MAN, who::CHUBA_WOMAN, who::THARU_WOMAN, who::DHOTI,
];
/// Heads against their body's as built: breadth, height, depth.
const FACES: [Vec3; 6] = [Vec3::ONE, Vec3::new(1.06, 0.98, 1.0), Vec3::new(0.95, 1.03, 1.01), Vec3::new(1.03, 1.03, 0.97), Vec3::new(0.97, 0.97, 1.02), Vec3::new(1.05, 1.02, 1.03)];
const SKINS: [Rgb; 7] = [[0.6, 0.43, 0.32], [0.76, 0.59, 0.47], [0.69, 0.51, 0.39], [0.64, 0.46, 0.35], [0.54, 0.38, 0.28], [0.47, 0.32, 0.23], [0.39, 0.26, 0.18]];
const HAIRS: [Rgb; 3] = [BLACK_HAIR, [0.17, 0.11, 0.075], GREY_HAIR];
/// The main garment's colour; the first is the outfit's own.
const COLOURS: [Rgb; 9] = [[1.0; 3], [0.16, 0.22, 0.18], [0.1, 0.1, 0.11], [0.13, 0.17, 0.4], [0.48, 0.06, 0.12], [0.8, 0.2, 0.12], [0.9, 0.68, 0.14], [0.1, 0.45, 0.42], [0.86, 0.84, 0.78]];

/// A look's dress. Cloth whose colour is part of the dress itself (a haku patasi's black) keeps it.
fn chosen(l: Look) -> Dress {
    fn of<T: Copy>(list: &[T], k: u8) -> T {
        list[if (k as usize) < list.len() { k as usize } else { 0 }]
    }
    let cast = of(&OUTFITS, l[0]);
    let mut d = if cast == who::JACKET { my_dress() } else { dress(CAST_OF.iter().position(|&c| c == cast).unwrap_or(0)) };
    (d.head, d.skin, d.hair, d.pack) = (of(&FACES, l[1]), of(&SKINS, l[2]), of(&HAIRS, l[3]), None);
    if l[4] > 0 && (l[4] as usize) < COLOURS.len() {
        *(if cast == who::SARI { &mut d.wrap } else { &mut d.top }) = COLOURS[l[4] as usize];
    }
    d
}

/// The looks everyone shares: the player on foot and riding, and the looks other players come in.
#[derive(Resource)]
pub(crate) struct Wardrobe {
    pub(crate) mine: Dress,
    /// What other players chose, on foot and riding; those who didn't have one of `others` by their id.
    chosen: HashMap<usize, (Look, Figure, Figure)>,
    pub(crate) me: Figure,
    pub(crate) me_riding: Figure,
    others: Vec<Figure>,
    others_riding: Vec<Figure>,
    elder: Figure,
    young: [Figure; 2],
}

/// From this id up they are not players but the old men who wait at the places' games (src/core/games/host.ts `FOLK`).
const FOLK: usize = 9_000_000;
/// And from this one the children (host.ts `YOUNG`).
const YOUNG: usize = FOLK + 1000;

/// Whether `id` is one of the old men who wait at the places' games.
pub(crate) fn waits(id: u32) -> bool {
    (FOLK..YOUNG).contains(&(id as usize))
}

/// The looks other players come in (by id): the street's people in brighter tops, all grown-ups.
const OTHERS: [usize; 8] = [1, 6, 12, 20, 3, 11, 21, 7];
const OTHER_TOPS: [Rgb; 8] = [[0.8, 0.15, 0.12], [0.12, 0.42, 0.62], [0.95, 0.72, 0.12], [0.2, 0.55, 0.3], [0.9, 0.45, 0.6], [0.45, 0.25, 0.65], [0.1, 0.55, 0.55], [0.92, 0.48, 0.12]];

impl Wardrobe {
    /// The look player `id` comes in on foot, and riding or flying: in a helmet, without a pack.
    pub(crate) fn other(&self, id: usize) -> &Figure {
        match id {
            YOUNG.. => &self.young[id % 2],
            FOLK.. => &self.elder,
            _ => self.chosen.get(&id).map_or(&self.others[id % self.others.len()], |c| &c.1),
        }
    }
    pub(crate) fn other_riding(&self, id: usize) -> &Figure {
        self.chosen.get(&id).map_or(&self.others_riding[id % self.others_riding.len()], |c| &c.2)
    }

    /// Takes everyone's looks (`set_looks`), and says whose changed.
    pub(crate) fn hear(&mut self, records: &[f32], cast: &Cast, meshes: &mut Assets<Mesh>) -> Vec<usize> {
        let now: HashMap<usize, Look> = records.as_chunks::<6>().0.iter().take(64).filter(|r| r.iter().all(|v| *v >= 0.0)).map(|r| (r[0] as usize, [1, 2, 3, 4, 5].map(|k| r[k] as u8))).collect();
        let mut changed: Vec<usize> = self.chosen.iter().filter(|(id, c)| now.get(*id) != Some(&c.0)).map(|(id, _)| *id).collect();
        for id in &changed {
            self.chosen.remove(id);
        }
        for (id, look) in now {
            if !self.chosen.contains_key(&id) {
                let d = chosen(look);
                self.chosen.insert(id, (look, figure(cast, &d, meshes), figure(cast, &riding(&d, id as i32), meshes)));
                changed.push(id);
            }
        }
        changed
    }

    fn new(cast: &Cast, meshes: &mut Assets<Mesh>) -> Self {
        let others: Vec<Dress> = OTHERS
            .iter()
            .zip(OTHER_TOPS)
            .map(|(&b, top)| {
                let mut d = dress(b);
                (d.top, d.pack) = (top, None);
                d
            })
            .collect();
        let mine = my_dress();
        Wardrobe {
            me: figure(cast, &mine, meshes),
            me_riding: figure(cast, &my_riding(&mine), meshes),
            mine,
            chosen: HashMap::default(),
            others: others.iter().map(|d| figure(cast, d, meshes)).collect(),
            elder: figure(cast, &Dress { close: true, ..dress(CAST_OF.iter().position(|&c| c == who::DAURA).unwrap_or(0)) }, meshes),
            young: [who::SCHOOLBOY, who::SCHOOLGIRL].map(|w| figure(cast, &dress(CAST_OF.iter().position(|&c| c == w).unwrap_or(0)), meshes)),
            others_riding: others.iter().enumerate().map(|(k, d)| figure(cast, &riding(d, k as i32), meshes)).collect(),
        }
    }
}

/// Dressed to ride: a helmet on, the pack off.
fn riding(d: &Dress, k: i32) -> Dress {
    Dress { helmet: Some(pick(&HELMETS, k, 40)), pack: None, ..d.clone() }
}

fn my_riding(d: &Dress) -> Dress {
    Dress { helmet: Some([0.85, 0.85, 0.83]), ..riding(d, 0) }
}

/// The player changes clothes: on foot, on the scooter, in their boat and under their wing.
#[allow(clippy::too_many_arguments)]
fn change(
    mut commands: Commands,
    cast: Res<Cast>,
    mut wardrobe: ResMut<Wardrobe>,
    mut meshes: ResMut<Assets<Mesh>>,
    feet: Option<ResMut<crate::foot::Feet>>,
    mut rider: Query<&mut Riding, With<ScooterRider>>,
    boat: Option<ResMut<crate::boats::Rowing>>,
    flight: Option<ResMut<crate::paraglide::Flight>>,
) {
    let Some(look) = crate::inbox().look.take() else { return };
    let d = chosen(look);
    if d == wardrobe.mine {
        return;
    }
    (wardrobe.me, wardrobe.me_riding) = (figure(&cast, &d, &mut meshes), figure(&cast, &my_riding(&d), &mut meshes));
    if let Some(mut f) = feet {
        f.dress(&mut commands, &wardrobe.me);
    }
    for mut r in &mut rider {
        r.body.dress(&mut commands, &wardrobe.me_riding);
        (r.seated, r.steer) = (r.body.seated(&SCOOTER_SEAT), f32::MAX); // `ride` seats them on the machine they have
    }
    if let Some(mut b) = boat {
        b.paddler().dress(&mut commands, &figure(&cast, &Dress { vest: true, pack: None, ..d.clone() }, &mut meshes));
    }
    if let Some(mut f) = flight {
        f.pilot().dress(&mut commands, &figure(&cast, &Dress { helmet: Some([0.93, 0.93, 0.91]), ..crate::paraglide::crew(d.clone()) }, &mut meshes));
    }
    wardrobe.mine = d;
}

// ---- Riders -------------------------------------------------------------------------------------------------

/// On a scooter (rides/two.rs `SCOOTER`), in its metres, front toward -z: soles on its board, hands round its grips.
pub(crate) const SCOOTER_SEAT: Seat = Seat::astride(Vec3::new(0.0, 0.94, 0.24), Vec3::new(0.1, 0.379, -0.17), Vec3::new(0.295, 1.177, -0.49), 0.0);

/// An emote on a scooter (the player's, or another player's copy of it): which, and how far the rider has let go
/// of the handlebar for it. `look` picks another player's rider from `Wardrobe::others_riding`.
#[derive(Component, Default)]
pub(crate) struct Gesture {
    pub(crate) emote: u8,
    pub(crate) look: usize,
    gait: Gait,
    weight: f32,
}

impl Gesture {
    /// A copy of the scooter ridden by another player, whose rider wears look `look`.
    pub(crate) fn of(look: usize) -> Self {
        Gesture { look, ..default() }
    }
}

/// The rider of a scooter: the player's (`ScooterRider`, following the scooter) or a copy's (its child).
#[derive(Component)]
pub(crate) struct Riding {
    body: Body,
    scooter: Entity,
    /// Seated, and the bars' angle its hands are at.
    seated: Rig,
    steer: f32,
    on: Kind,
}

/// The player's rider: off the scooter's entity, so other players' copies of it (avatars.rs) don't take it along.
fn spawn_rider(mut commands: Commands, cast: Res<Cast>, wardrobe: Res<Wardrobe>, scooter: Single<Entity, With<ScooterBody>>) {
    let body = Body::spawn(&mut commands, &wardrobe.me_riding, &cast);
    commands.entity(body.root).insert((ScooterRider, Visibility::Inherited));
    let seated = body.seated(&SCOOTER_SEAT);
    commands.entity(body.root).insert(Riding { seated, body, scooter: *scooter, steer: 0.0, on: Kind::Scooter });
}

/// Riders on scooters: seated, gripping the bars, letting go for an emote (both hands for namaste, a dance or a
/// cheer, the right for a wave), easing out of the grip over a third of a second and back into it after; moving with
/// the scooter on its springs, the hands with its bars. Copies of the player's scooter (other players') get a rider
/// of their own the first time.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn ride(
    mut commands: Commands,
    time: Res<Time>,
    cast: Res<Cast>,
    wardrobe: Res<Wardrobe>,
    player: Res<Player>,
    mut scooters: Query<(Entity, &mut Gesture, Has<ScooterBody>, &Transform, &Motion), Without<Riding>>,
    mut riders: Query<(&mut Riding, &mut Transform), Without<Gesture>>,
    mut parts: Query<&mut Transform, (Without<Riding>, Without<Gesture>)>,
    mut seen: Local<Vec<Entity>>,
) {
    let dt = time.delta_secs();
    for (e, mut g, mine, ..) in &mut scooters {
        if mine {
            g.emote = if player.vehicle == Vehicle::Scooter { crate::inbox().emote } else { 0 };
        }
        let step = dt / 0.3;
        g.weight = (g.weight + if g.emote != 0 { step } else { -step }).clamp(0.0, 1.0);
        if mine || seen.contains(&e) {
            continue;
        }
        seen.push(e);
        let body = Body::spawn(&mut commands, wardrobe.other_riding(g.look), &cast);
        commands.entity(body.root).insert((ChildOf(e), Visibility::Inherited));
        let seated = body.seated(&SCOOTER_SEAT);
        commands.entity(body.root).insert(Riding { seated, body, scooter: e, steer: 0.0, on: Kind::Scooter });
    }
    seen.retain(|&e| scooters.contains(e));
    for (mut r, mut t) in &mut riders {
        let Ok((_, mut g, mine, at, motion)) = scooters.get_mut(r.scooter) else { continue };
        let springs = motion.springs();
        *t = if mine { *at * springs } else { springs }; // a copy's rider is its child, the player's follows
        if ((motion.steer - r.steer).abs() > 0.002 || motion.kind != r.on)
            && let (Some(bike), Some([seat, _])) = (motion.kind.bike(), crate::traffic::seats(motion.kind))
        {
            let (shift, turn) = bike.steer(motion.steer);
            (r.steer, r.on) = (motion.steer, motion.kind);
            r.seated = r.body.seated(&Seat { hands: seat.hands.map(|h| h.map(|g| shift + turn * g)), ..seat });
        }
        let mut pose = r.seated;
        if g.weight > 0.0 {
            let emote = g.emote;
            let arms = r.body.rig(&g.gait.pose(0.0, emote, dt));
            let w = g.weight * g.weight * (3.0 - 2.0 * g.weight);
            pose.blend_arms(&arms, w);
        }
        r.body.place(&pose, &mut parts);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mouth_follows_a_voice_and_shuts_after_it() {
        let mut h = Heeds::of(1);
        for _ in 0..6 {
            h.say(1.0, 1.0 / 60.0);
        }
        assert!(h.open > 0.95 && h.stress < 0.5, "the mouth is there within a tenth of a second, the head comes later");
        for _ in 0..90 {
            h.say(0.0, 1.0 / 60.0);
        }
        assert!(h.open < 1e-3 && h.stress < 1e-2);
    }
}
