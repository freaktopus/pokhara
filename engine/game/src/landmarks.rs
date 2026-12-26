//! The city's landmarks: Tal Barahi on its island, the World Peace Pagoda, Bindhyabasini and Sarangkot's top
//! (built in `saptara_sim::landmark`; the page sends where they stand, from content/landmarks.json), and the chautari
//! where bagh-chal is played (content/games.json).
//! Each goes at its real place, on its ground or the lake, turned to its real bearing, as one mesh per material: a
//! handful of draw calls. Prayer flags flutter in one wind for all, moved in the vertex shader; lamps glow.
//! They are calm scenery: vehicles stop at their walls, and nothing happens inside them.

use std::sync::Mutex;

use bevy::asset::{RenderAssetUsages, uuid_handle};
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use saptara_sim::Heightfield;
use saptara_sim::landmark::{self, Model, PAINTS, Paint};
use saptara_sim::shape::P;
use wasm_bindgen::prelude::*;

use crate::city::Streets;
use crate::world::Terrain;

/// The page's landmarks for the next city (see `load_landmarks`).
static PLACES: Mutex<Option<(String, Vec<f32>)>> = Mutex::new(None);

/// The landmarks standing on the next city's ground: their ids (content/landmarks.json) separated by spaces, and
/// per landmark `[x, z, facing, n, x, z, …]`: where it stands in the ground's metres, the compass bearing its front
/// faces (radians, clockwise from north) and the `n` points of its outline, if it has one. Call before `load_scene`.
#[wasm_bindgen]
pub fn load_landmarks(ids: &str, data: Vec<f32>) {
    *PLACES.lock().unwrap_or_else(|e| e.into_inner()) = Some((ids.to_owned(), data));
}

/// For the story, screenshots and tests: holds the camera at `[x, y, z, at_x, at_y, at_z]` (the ground's metres) looking
/// at the second point; anything else lets it follow the player again. Two more numbers, each 0 or 1, say whether
/// the first and the second point are metres from the player instead: a camera that goes along, or turns with them.
/// A ninth is the lens: how many degrees it sees from top to bottom (the player's own sees 55).
#[wasm_bindgen]
pub fn look(view: Vec<f32>) {
    *LOOK.lock().unwrap_or_else(|e| e.into_inner()) = match *view {
        [a, b, c, d, e, f] => Some([a, b, c, d, e, f, 0.0, 0.0, VIEW]),
        [a, b, c, d, e, f, g, h] => Some([a, b, c, d, e, f, g, h, VIEW]),
        _ => view.try_into().ok(),
    };
}

static LOOK: Mutex<Option<[f32; 9]>> = Mutex::new(None);

const VIEW: f32 = 55.0;

/// One landmark from the page: its id, place, bearing and outline (in the ground's metres).
struct Place {
    id: String,
    at: Vec2,
    facing: f32,
    outline: Vec<Vec2>,
}

fn places() -> Vec<Place> {
    let guard = PLACES.lock().unwrap_or_else(|e| e.into_inner());
    let Some((ids, data)) = guard.as_ref() else { return Vec::new() };
    let mut out = Vec::new();
    let mut k = 0;
    for id in ids.split_whitespace() {
        let Some(&[x, z, facing, n]) = data.get(k..k + 4) else { break };
        let end = k + 4 + n as usize * 2;
        let Some(ring) = data.get(k + 4..end) else { break }; // a short record is a bug upstream; keep what came before
        out.push(Place { id: id.to_owned(), at: Vec2::new(x, z), facing, outline: ring.chunks(2).map(|p| Vec2::new(p[0], p[1])).collect() });
        k = end;
    }
    out
}

/// Whether `p` lies on a landmark (within its outline, or near its middle), so the city leaves out the
/// OpenStreetMap buildings mapped there, and its own scattered trees: the landmark builds its own.
pub fn covers() -> impl Fn(Vec2) -> bool {
    // Decode the outlines once per city, not once per building.
    let sites = places();
    move |p| sites.iter().any(|l| p.distance_squared(l.at) < 144.0 || (l.outline.len() >= 3 && saptara_sim::shape::contains(&l.outline, p.to_array())))
}

/// The paved ground round each landmark that has no outline of its own: its middle and radius, metres.
pub fn courts() -> Vec<(P, f32)> {
    places().iter().filter(|l| l.outline.is_empty()).map(|l| (l.at.to_array(), 20.0)).collect()
}

/// Landmarks built by `place` and waiting for their meshes (`spawn`, which has the materials).
#[derive(Resource)]
struct Pending(Vec<(Model, Transform)>);

/// Island wall and jetty in ground metres, from the same placement as the rendered model.
#[derive(Resource)]
pub struct Island {
    pub ring: Vec<P>,
    pub jetty: [P; 2],
}

/// Where people sit on dressed stone round a pipal: the middle of each chautari and the height of its paved top.
#[derive(Resource, Default)]
pub(crate) struct Chautaris(pub(crate) Vec<Vec3>);

/// Builds the page's landmarks for a city with this ground (and Phewa at `lake`, if it has a lake), adds their walls
/// to the streets' houses so vehicles stop at them, and leaves them for `spawn` to draw.
pub fn place(commands: &mut Commands, ground: &Heightfield, lake: Option<f32>, streets: &mut Streets) {
    let mut built = Vec::new();
    let mut chautaris = Chautaris::default();
    commands.remove_resource::<Island>();
    for l in places() {
        let turn = Quat::from_rotation_y(-l.facing);
        // The outline in the landmark's own frame: from its place, turned back to face -z.
        let outline: Vec<P> = l.outline.iter().map(|p| (turn.inverse() * Vec3::new(p.x - l.at.x, 0.0, p.y - l.at.y)).xz().to_array()).collect();
        let Some(model) = landmark::build(&l.id, &outline) else { continue };
        let world = |p: &P| l.at + (turn * Vec3::new(p[0], 0.0, p[1])).xz();
        if let Some(jetty) = model.jetty {
            commands.insert_resource(Island { ring: l.outline.iter().map(|p| p.to_array()).collect(), jetty: jetty.map(|p| world(&p).to_array()) });
        }
        // On the lake, or on the lowest ground under its walls so it never floats (its plinth reaches down).
        let y = match (landmark::on_lake(&l.id), lake) {
            (Some(above), Some(level)) => level + above,
            _ => model.footprint.iter().flat_map(|(ring, _)| ring.iter()).map(&world).chain([l.at]).map(|p| ground.height_at(p.x, p.y)).fold(f32::MAX, f32::min),
        };
        for (ring, height) in &model.footprint {
            streets.houses.push((ring.iter().map(world).collect(), *height));
        }
        if l.id == "chautari" {
            chautaris.0.push(Vec3::new(l.at.x, y + model.footprint[0].1, l.at.y));
        }
        info!("landmark {}: {} triangles, {} draw calls, {:.1} m tall, at y {:.1}", l.id, model.triangles(), model.draw_calls(), model.height(), y);
        built.push((model, Transform::from_translation(Vec3::new(l.at.x, y, l.at.y)).with_rotation(turn)));
    }
    commands.insert_resource(chautaris);
    commands.insert_resource(Pending(built));
}

/// The breeze that moves every prayer flag (flags.wesl reads it with the time).
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
struct Wind {
    /// x, z: which way the breeze blows and how far it pushes a flag's hem (m); w: how far the hem flaps (m).
    #[uniform(100)]
    breeze: Vec4,
}

const FLAGS_SHADER: Handle<bevy::shader::Shader> = uuid_handle!("3d0c4b7e-9a21-4f6e-8c55-1b2e7f9a4d60");

impl MaterialExtension for Wind {
    fn vertex_shader() -> ShaderRef {
        FLAGS_SHADER.into()
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }
}

type FlagMaterial = ExtendedMaterial<StandardMaterial, Wind>;

/// The prayer flags' vertex shader: the stock mesh transform, then each point pushed downwind and flapped across the
/// flag in proportion to how free it hangs (uv.y, 0 on the cord), the flap running along the string (uv.x, metres)
/// so the flags ripple one after another, in gusts that drift across the valley.
const FLAGS_WESL: &str = r#"
import bevy_pbr::render::{
    mesh_functions,
    forward_io::{Vertex, VertexOutput, decompress_vertex},
    view_transformations::position_world_to_clip,
    mesh_view_bindings::globals,
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> breeze: vec4<f32>;

@vertex
fn vertex(vertex_in: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let v = decompress_vertex(vertex_in, vertex_in.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(vertex_in.instance_index);
    var p = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(v.position, 1.0));
    let n = mesh_functions::mesh_normal_local_to_world(v.normal, vertex_in.instance_index);
    let t = globals.time;
    let free = v.uv.y;
    let gust = 0.6 + 0.4 * sin(t * 0.5 + p.x * 0.011 + p.z * 0.007);
    let flap = sin(t * 7.0 - v.uv.x * 2.3) * 0.7 + sin(t * 11.3 - v.uv.x * 4.1) * 0.3;
    let push = vec3<f32>(breeze.x, 0.0, breeze.y) * gust + n * (flap * breeze.w * gust);
    p = vec4<f32>(p.xyz + push * free, 1.0);
    out.world_position = p;
    out.position = position_world_to_clip(p.xyz);
    out.world_normal = n;
@if(VERTEX_UVS_A)
    out.uv = v.uv;
@if(VERTEX_COLORS)
    out.color = v.color;
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = vertex_in.instance_index;
    return out;
}
"#;

// The landmarks' photographed surfaces are the city's.
const _: () = {
    use crate::textures::{look::skin, Skin};
    assert!(landmark::PLASTER == skin(Skin::Plaster) && landmark::CONCRETE == skin(Skin::Concrete) && landmark::PAVERS == skin(Skin::Pavers) && landmark::DIRT == skin(Skin::Dirt));
    assert!(landmark::WOOD == skin(Skin::Wood) && landmark::BARK == skin(Skin::Bark) && landmark::STONE == skin(Skin::Stone));
};

/// The landmarks' materials, shared by all of them.
#[derive(Resource)]
struct Kit {
    metal: Handle<StandardMaterial>,
    glow: Handle<StandardMaterial>,
    flags: Handle<FlagMaterial>,
}

pub fn plugin(app: &mut App) {
    let shader = bevy::shader::Shader::from_wesl(FLAGS_WESL, "embedded://saptara_game/flags.wesl");
    let _ = app.world_mut().resource_mut::<Assets<bevy::shader::Shader>>().insert(FLAGS_SHADER.id(), shader);
    app.add_plugins(MaterialPlugin::<FlagMaterial>::default())
        .add_systems(Startup, kit)
        .add_systems(Update, spawn.run_if(resource_exists::<Pending>))
        .add_systems(PostUpdate, hold_camera.after(crate::follow_camera).before(bevy::transform::TransformSystems::Propagate));
}

fn kit(mut commands: Commands, mut materials: ResMut<Assets<StandardMaterial>>, mut flags: ResMut<Assets<FlagMaterial>>) {
    commands.insert_resource(Kit {
        metal: materials.add(StandardMaterial { metallic: 1.0, perceptual_roughness: 0.32, ..default() }),
        // Warm lamps; emissive is in screen units (one sky unit shows as 1.0), whatever the exposure.
        glow: materials.add(StandardMaterial { base_color: Color::srgb(1.0, 0.9, 0.7), emissive: LinearRgba::rgb(5.0, 3.6, 1.8), emissive_exposure_weight: 0.0, ..default() }),
        flags: flags.add(FlagMaterial {
            base: StandardMaterial { perceptual_roughness: 0.9, double_sided: true, cull_mode: None, ..default() },
            // Up the valley from the lake, as Pokhara's afternoon breeze blows.
            extension: Wind { breeze: Vec4::new(0.10, -0.14, 0.0, 0.07) },
        }),
    });
}

fn mesh(part: &landmark::Part) -> Mesh {
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, part.pos.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, part.nrm.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, part.uv.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, part.col.clone())
        .with_inserted_indices(Indices::U32(part.idx.clone()))
}

/// Gives the built landmarks their meshes, one entity per material, cleared with the rest of the city.
fn spawn(mut commands: Commands, pending: Res<Pending>, kit: Option<Res<Kit>>, city: Option<Res<crate::city::City>>, mut meshes: ResMut<Assets<Mesh>>) {
    let (Some(kit), Some(city)) = (kit, city) else { return };
    for (model, at) in &pending.0 {
        for paint in PAINTS {
            let part = &model.parts[paint as usize];
            if part.idx.is_empty() {
                continue;
            }
            let mut mesh = mesh(part);
            if paint == Paint::Leaves {
                // Sprays from the city's leaf atlas, turning to the eye (leaf_place.wesl).
                use crate::textures::Leaf;
                let uv: Vec<[f32; 2]> = part
                    .uv
                    .iter()
                    .map(|&[u, v]| {
                        let (lo, hi) = [Leaf::Broad, Leaf::Dense, Leaf::Broad][u as usize].uv();
                        (lo + (hi - lo) * Vec2::new(u.fract() * 2.0, v) + Vec2::X).to_array()
                    })
                    .collect();
                mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
            }
            let e = commands.spawn((Mesh3d(meshes.add(mesh)), *at, Terrain)).id();
            match paint {
                // The city's own surface: photographed stone and bark where a colour asks for it, and wet in the rain.
                Paint::Matte => commands.entity(e).insert(MeshMaterial3d(city.surfaces().clone())),
                Paint::Metal => commands.entity(e).insert(MeshMaterial3d(kit.metal.clone())),
                Paint::Glow => commands.entity(e).insert((MeshMaterial3d(kit.glow.clone()), NotShadowCaster)),
                Paint::Leaves => commands.entity(e).insert(MeshMaterial3d(city.leaves().clone())),
                Paint::Flags => commands.entity(e).insert((MeshMaterial3d(kit.flags.clone()), NotShadowCaster)),
            };
        }
    }
    commands.remove_resource::<Pending>();
}

/// Where `look` holds the camera on the ground now, the player being at `me`.
pub(crate) fn held(me: Vec3) -> Option<P> {
    let v = (*LOOK.lock().unwrap_or_else(|e| e.into_inner()))?;
    Some([v[0] + me.x * v[6], v[2] + me.z * v[6]])
}

/// Holds the camera where `look` put it, after the chase camera has moved.
pub(crate) fn hold_camera(shown: Res<crate::between::Shown>, mut camera: Query<(&mut Transform, &mut Projection), With<crate::FollowCamera>>) {
    let Some(v) = *LOOK.lock().unwrap_or_else(|e| e.into_inner()) else { return };
    for (mut t, mut lens) in &mut camera {
        let me = shown.player.pos;
        *t = Transform::from_translation(Vec3::new(v[0], v[1], v[2]) + me * v[6]).looking_at(Vec3::new(v[3], v[4], v[5]) + me * v[7], Vec3::Y);
        if let Projection::Perspective(l) = &mut *lens {
            l.fov = v[8].clamp(5.0, 100.0).to_radians();
        }
    }
}
