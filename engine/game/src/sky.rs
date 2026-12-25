//! The sky and its light through the day (decisions 0017 and 0022): the colours of the air for any height of the sun
//! (`Light`), the dome to look at (sky.wesl) and one light map to light with, a mip chain from glossy to matte. It is
//! baked on the CPU a slice a frame as the sun moves (`Bake`), with the real skyline round the
//! start in them (forested hills, the snow peaks), so the lake and the glass reflect the hills, not empty sky.

use std::f32::consts::PI;

use bevy::asset::{RenderAssetUsages, uuid_handle};
use bevy::image::{ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::mesh::PrimitiveTopology;
use bevy::platform::time::Instant;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, Extent3d, TextureFormat, TextureUsages, TextureViewDescriptor, TextureViewDimension};
use bevy::shader::ShaderRef;
use saptara_sim::Heightfield;
use saptara_sim::seed::noise;
use saptara_sim::sky::{Sky, Weather};

/// Exposure: one unit of sky radiance shows as 1.0 on screen before tone mapping, day and night: the night's colours
/// are the ones an eye used to the dark sees, so lamps and shop windows stand out by themselves.
pub const EV100: f32 = 12.0;

/// Light per sky unit, in Bevy's units (lux, cd/m²): what turns `Light` values into scene light.
pub fn unit() -> f32 {
    1.2 * 2f32.powf(EV100)
}

pub const SKY_LIGHT: f32 = 1.15;

/// How the picture answers the light, by night and by day: its exposure in stops, and its colour, of which the filmic
/// curve takes away about a seventh in daylight.
pub const GRADE: [(f32, f32); 2] = [(0.0, 1.0), (0.42, 1.14)];

/// How sharp the sun's halo is in the light matte surfaces get.
const HALO: f32 = 8.0;

/// The light map lives at a fixed id, so it can be baked again without reaching the camera.
const SPECULAR: Handle<Image> = uuid_handle!("8c2b9d47-61e0-4f3a-b8d5-77e4a0c3f612");

/// The air's colours with the sun this many degrees up: overhead, at the horizon away from the sun and toward it, the
/// sun's own light on something facing it, high enough to stand clear of the hills' shade, and how far the eye opens to
/// the shade once the sun is low: how much more light matte surfaces get than the sky shows.
struct Hour {
    sun: f32,
    zenith: Vec3,
    haze: Vec3,
    sunward: Vec3,
    light: Vec3,
    eye: f32,
}

const fn hour(sun: f32, zenith: [f32; 3], haze: [f32; 3], sunward: [f32; 3], light: [f32; 3], eye: f32) -> Hour {
    Hour { sun, zenith: Vec3::from_array(zenith), haze: Vec3::from_array(haze), sunward: Vec3::from_array(sunward), light: Vec3::from_array(light), eye }
}

/// Matched by eye to photographs of Pokhara at each hour; 20° is the afternoon the city was first painted for.
const HOURS: [Hour; 10] = [
    hour(-18.0, [0.0085, 0.0155, 0.036], [0.034, 0.042, 0.07], [0.034, 0.042, 0.07], [0.0; 3], 1.5),
    hour(-12.0, [0.02, 0.034, 0.098], [0.055, 0.073, 0.143], [0.11, 0.098, 0.15], [0.0; 3], 1.5),
    hour(-6.0, [0.049, 0.096, 0.27], [0.132, 0.176, 0.356], [0.95, 0.35, 0.19], [0.0; 3], 1.5),
    hour(-3.0, [0.052, 0.118, 0.345], [0.2, 0.25, 0.42], [1.5, 0.52, 0.18], [1.0, 0.33, 0.215], 1.55),
    hour(0.0, [0.05, 0.135, 0.4], [0.33, 0.36, 0.48], [1.75, 0.72, 0.28], [2.3, 0.84, 0.35], 1.75),
    hour(4.0, [0.046, 0.145, 0.42], [0.38, 0.45, 0.6], [1.65, 0.92, 0.42], [3.4, 1.7, 0.76], 1.8),
    hour(10.0, [0.042, 0.15, 0.43], [0.38, 0.52, 0.74], [1.18, 1.0, 0.74], [3.7, 2.5, 1.45], 1.6),
    hour(20.0, [0.04, 0.155, 0.46], [0.35, 0.55, 0.85], [0.76, 0.86, 0.9], [3.3, 2.87, 2.3], 1.35),
    hour(35.0, [0.042, 0.165, 0.49], [0.4, 0.6, 0.88], [0.6, 0.76, 0.93], [3.0, 2.86, 2.6], 1.2),
    hour(60.0, [0.048, 0.18, 0.52], [0.44, 0.64, 0.9], [0.62, 0.76, 0.92], [3.05, 2.93, 2.75], 1.15),
];

/// Everything the picture needs to know about the sky at one moment. Colours in sky units.
#[derive(Clone, Copy, Debug)]
pub struct Light {
    pub sun: Vec3,
    pub moon: Vec3,
    pub moon_lit: f32,
    pub stars: f32,
    pub weather: Weather,
    pub zenith: Vec3,
    pub haze: Vec3,
    pub sunward: Vec3,
    /// The one light that casts shadows: the sun, or the moon once the sun is well down.
    pub key: Vec3,
    pub key_light: Vec3,
    /// 0 by day to 1 by night: when lamps come on and stars come out.
    pub night: f32,
    /// How strong the light maps should be now, for scaling one baked a moment ago.
    pub strength: f32,
    eye: f32,
}

pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn luminance(c: Vec3) -> f32 {
    c.dot(Vec3::new(0.21, 0.72, 0.07))
}

impl Light {
    pub fn new(sky: &Sky, weather: Weather) -> Self {
        let (sun, moon) = (Vec3::from_array(sky.sun), Vec3::from_array(sky.moon));
        let up = sun.y.asin().to_degrees();
        let k = HOURS.iter().rposition(|h| h.sun <= up).unwrap_or(0).min(HOURS.len() - 2);
        let (a, b) = (&HOURS[k], &HOURS[k + 1]);
        let t = ((up - a.sun) / (b.sun - a.sun)).clamp(0.0, 1.0);
        let (mut zenith, mut haze, mut sunward, mut light) = (a.zenith.lerp(b.zenith, t), a.haze.lerp(b.haze, t), a.sunward.lerp(b.sunward, t), a.light.lerp(b.light, t));
        let night = smooth(3.0, -6.0, up);
        // The moon: up, and lit; its light is the sun's, which the eye sees as blue.
        let moonlight = smooth(0.0, 0.25, moon.y) * sky.moon_lit.powf(1.5) * smooth(-7.0, -11.0, up);
        zenith += Vec3::new(0.007, 0.014, 0.031) * moonlight;
        haze += Vec3::new(0.014, 0.022, 0.038) * moonlight;
        sunward += Vec3::new(0.014, 0.022, 0.038) * moonlight;
        let by_moon = up < -6.5;
        if by_moon {
            light = Vec3::new(0.21, 0.26, 0.36) * moonlight;
        }
        // The town lights the haze over it from below.
        haze += Vec3::new(0.013, 0.0085, 0.0045) * night;
        sunward += Vec3::new(0.013, 0.0085, 0.0045) * night;
        // Haze pales and flattens the sky; rain clouds shut the sun out and leave one grey light from everywhere.
        let grey = |c: Vec3, k: f32| Vec3::new(0.93, 0.99, 1.08) * luminance(c) * k;
        let milky = 0.45 * smooth(0.2, 1.0, weather.haze);
        zenith = zenith.lerp(haze * 0.72, milky);
        haze = haze.lerp(grey(haze, 1.0) * Vec3::new(1.06, 1.0, 0.92), milky);
        light *= 1.0 - 0.5 * milky;
        let shut = smooth(0.55, 0.95, weather.cloud);
        zenith = zenith.lerp(grey(haze, 0.56), shut);
        sunward = sunward.lerp(grey(haze.lerp(sunward, 0.15), 0.78), shut);
        haze = haze.lerp(grey(haze, 0.74), shut);
        light *= 1.0 - 0.97 * shut;
        // By night low cloud throws the town's own light back down.
        let town = Vec3::new(0.050, 0.041, 0.036) * night * shut;
        (haze, sunward, zenith) = (haze + town, sunward + town, zenith + town * 0.8);
        let strength = luminance(zenith + haze + sunward);
        Self { sun, moon, moon_lit: sky.moon_lit, stars: sky.stars, weather, zenith, haze, sunward, key: if by_moon { moon } else { sun }, key_light: light, night, strength, eye: a.eye + (b.eye - a.eye) * t }
    }

    /// Haze toward the horizon in direction `d`: blue away from the sun, golden toward it. As the sun goes down the gold
    /// sinks to a band along the horizon (sky.wesl draws the same).
    fn horizon(&self, d: Vec3) -> Vec3 {
        let toward = Vec2::new(d.x, d.z).normalize_or_zero().dot(Vec2::new(self.sun.x, self.sun.z).normalize_or_zero()) * 0.5 + 0.5;
        let sunk = smooth(0.17, -0.05, self.sun.y);
        self.haze.lerp(self.sunward, toward.powi(3) * (1.0 - sunk * (1.0 - (-5.0 * d.y.max(0.0)).exp())))
    }

    /// Clouds in the sun and in their own shade.
    pub fn clouds(&self) -> (Vec3, Vec3) {
        let shut = smooth(0.55, 0.95, self.weather.cloud);
        (self.key_light * 0.75 + self.haze * 0.42, (self.haze * 0.62 + self.zenith * 0.1).lerp(self.haze * 0.8, shut))
    }
}

/// What stands above the horizon all round a point: per compass bin, the top of the forested hills and of the
/// snow peaks behind them (as the tangent of their elevation angle) and how far away each is.
pub struct Horizon {
    bins: Vec<[f32; 4]>, // hill tan, hill distance, peak tan, peak distance
    eye: Vec3,
    /// How brightly the houses near each compass bin twinkle at night, 0..1.
    town: Vec<f32>,
}

const BINS: usize = 256;

impl Horizon {
    /// Marches out from `eye` over the wide grid `g` (whose north-west corner sits at `corner`, `drop` metres
    /// below its samples) to 60 km. `houses` stand where the lights are at night.
    pub fn trace(g: &Heightfield, corner: Vec2, drop: f32, city: &Heightfield, eye: Vec3, houses: impl Iterator<Item = Vec2>) -> Self {
        let mut town = vec![0.0f32; BINS];
        for p in houses {
            let to = p - Vec2::new(eye.x, eye.z);
            town[(to.x.atan2(-to.y).rem_euclid(2.0 * PI) / (2.0 * PI) * BINS as f32) as usize % BINS] += 40.0 / to.length().max(200.0);
        }
        town.iter_mut().for_each(|t| *t = t.min(1.0));
        let bins = (0..BINS)
            .map(|b| {
                let a = b as f32 / BINS as f32 * 2.0 * PI;
                let dir = Vec2::new(a.sin(), -a.cos());
                let (mut best, mut d) = ([0.0, 1.0, 0.0, 1.0], 150.0);
                while d < 60_000.0 {
                    let p = Vec2::new(eye.x, eye.z) + dir * d;
                    let h = if (0.0..city.size_x).contains(&p.x) && (0.0..city.size_z).contains(&p.y) {
                        city.height_at(p.x, p.y)
                    } else {
                        g.height_at(p.x - corner.x, p.y - corner.y) - drop
                    };
                    let tan = (h - eye.y) / d;
                    if h < 3_600.0 && tan > best[0] {
                        best[0..2].copy_from_slice(&[tan, d]);
                    }
                    if tan > best[2] {
                        best[2..4].copy_from_slice(&[tan, d]);
                    }
                    d += (d * 0.015).max(60.0);
                }
                best
            })
            .collect::<Vec<[f32; 4]>>();
        // Where one ridge ends before another the haze changes at once: soften that step, or it stands in the lake as
        // a hard upright edge.
        let far = |b: usize, k: usize| (0..13).map(|i| bins[(b + BINS + i - 6) % BINS][k]).sum::<f32>() / 13.0;
        let bins = (0..BINS).map(|b| [bins[b][0], far(b, 1), bins[b][2], far(b, 3)]).collect();
        Self { bins, eye, town }
    }

    /// The height below which the hills around still shade the valley from a light toward `d`.
    pub fn shade(&self, d: Vec3) -> f32 {
        let flat = Vec2::new(d.x, d.z).length().max(1e-4);
        let a = d.x.atan2(-d.z).rem_euclid(2.0 * PI) / (2.0 * PI) * BINS as f32 - 0.5;
        let k = a.floor();
        let (p, q) = (self.bins[k as isize as usize % BINS], self.bins[(k + 1.0) as usize % BINS]);
        let (tan, far) = (p[0] + (q[0] - p[0]) * (a - k), (p[1] + (q[1] - p[1]) * (a - k)).max(1_500.0));
        self.eye.y + (tan - d.y / flat) * far
    }

    fn at(&self, d: Vec3) -> ([f32; 4], f32) {
        let a = d.x.atan2(-d.z).rem_euclid(2.0 * PI);
        let k = (a / (2.0 * PI) * BINS as f32) as usize % BINS;
        (self.bins[k], self.town[k])
    }
}

/// Light from the sky toward world direction `d`, in sky units, for lighting with: what sky.wesl draws, without its
/// fine detail, over lit earth and with the skyline in front of it. `glow` sharpens the sun's halo; `shade` is the
/// height the hills' shade reaches up to.
fn radiance(l: &Light, d: Vec3, glow: f32, hills: Option<&Horizon>, shade: f32) -> Vec3 {
    let horizon = l.horizon(d);
    let flat = Vec2::new(d.x, d.z).normalize_or_zero();
    // Faces turned toward the viewer and away from the sun are lit; those toward the sun stand dark against it.
    let front = -flat.dot(Vec2::new(l.key.x, l.key.z).normalize_or_zero());
    let sky = l.haze * 0.6 + l.zenith;
    if d.y < 0.0 {
        let earth = sky * 0.2 + l.key_light * 0.22 * l.key.y.max(0.0) + Vec3::new(0.030, 0.019, 0.009) * l.night;
        return horizon.lerp(earth, (-d.y * 8.0).min(1.0));
    }
    if let Some(h) = hills {
        let ([hill, near, peak, far], town) = h.at(d);
        let tan = d.y / Vec2::new(d.x, d.z).length().max(1e-4);
        let haze = |far: f32| crate::weather::haze(far, far * tan, &l.weather);
        let lit = |far: f32| l.key_light * (0.12 + 0.6 * front.max(0.0)) * smooth(shade - 150.0, shade + 150.0, h.eye.y + far * tan);
        if tan < hill {
            let forest = Vec3::new(0.038, 0.066, 0.036) * (sky + lit(near));
            // Houses' lights along the shore and up the slopes, thinning toward the top.
            let speck = if noise(d.x * 170.0, d.z * 170.0 + d.y * 300.0, 4096, 212) > 0.72 { 1.0 } else { 0.06 };
            let lamps = Vec3::new(1.5, 0.85, 0.36) * (town * speck * l.night * (1.0 - tan / hill).powi(3));
            return forest.lerp(horizon, haze(near)) + lamps;
        }
        if tan < peak {
            let rock = noise(d.x * 60.0, d.y * 400.0, 4096, 211) > 0.62;
            let snow = if rock { 0.12 } else { 0.6 } * (sky * 0.8 + lit(far));
            return snow.lerp(horizon, haze(far).max(smooth(0.25, 0.8, l.weather.veil)));
        }
    }
    let mut c = horizon.lerp(l.zenith, d.y.powf(0.42));
    let shut = smooth(0.55, 0.95, l.weather.cloud);
    let cos = d.dot(l.key).max(0.0);
    // Matte surfaces get most of the sun from the sun itself: its wide halo would only wash out the shade.
    let strong = if glow == HALO { 0.6 } else { 1.1 };
    c += l.key_light * (cos.powf(glow) * strong + cos.powf(glow * 0.08) * 0.14) * (1.0 - shut);
    // Clouds as broad banks: enough for a grey or a bright patch in the lake.
    let (lit, dark) = l.clouds();
    let plane = Vec2::new(d.x, d.z) / (d.y + 0.09) * 1.15;
    let f = noise(plane.x, plane.y, 4096, 201) * 0.6 + noise(plane.x * 2.3 + 7.0, plane.y * 2.3, 4096, 202) * 0.4;
    let cover = smooth(0.86 - 0.62 * l.weather.cloud, 1.06 - 0.62 * l.weather.cloud, f).max(shut) * (d.y * 12.0).min(1.0);
    c.lerp(dark.lerp(lit, 0.35 * (1.0 - shut)), cover)
}

/// `n` directions spread evenly over the sphere.
fn fibonacci(n: usize) -> Vec<Vec3> {
    (0..n)
        .map(|i| {
            let y = 1.0 - 2.0 * (i as f32 + 0.5) / n as f32;
            let r = (1.0 - y * y).sqrt();
            let a = i as f32 * PI * (3.0 - 5f32.sqrt());
            Vec3::new(a.cos() * r, y, a.sin() * r)
        })
        .collect()
}

/// f32 to IEEE half bits, flushing tiny values to zero and clamping huge ones (enough for sky light).
pub fn half(x: f32) -> u16 {
    let b = x.to_bits();
    let sign = ((b >> 16) & 0x8000) as u16;
    let e = ((b >> 23) & 0xff) as i32 - 112;
    if e <= 0 {
        sign
    } else if e >= 31 {
        sign | 0x7bff
    } else {
        sign | ((e as u16) << 10) | ((b & 0x7f_ffff) >> 13) as u16
    }
}

/// The first three bands of the sky's light as spherical harmonics, already averaged over the cosine lobe: the light a
/// matte surface facing any way receives, from nine numbers.
type Matte = [Vec3; 9];

fn bands(n: Vec3) -> [f32; 9] {
    [1.0, n.x, n.y, n.z, n.x * n.y, n.y * n.z, 3.0 * n.y * n.y - 1.0, n.x * n.z, n.x * n.x - n.z * n.z]
}

fn matte(samples: &[(Vec3, Vec3)]) -> Matte {
    // Each band's norm squared times 4π, times its share of the cosine lobe (1, 2/3, 1/4).
    const K: [f32; 9] = [1.0, 2.0, 2.0, 2.0, 3.75, 3.75, 0.3125, 3.75, 0.9375];
    let mut out = [Vec3::ZERO; 9];
    for &(d, c) in samples {
        for ((o, b), k) in out.iter_mut().zip(bands(d)).zip(K) {
            *o += c * (b * k / samples.len() as f32);
        }
    }
    out
}

fn received(m: &Matte, n: Vec3) -> Vec3 {
    m.iter().zip(bands(n)).map(|(c, b)| *c * b).sum::<Vec3>().max(Vec3::ZERO)
}

/// The world direction of texel (`x`, `y`) on `face` of a cube map `s` texels wide.
fn texel(face: u32, x: u32, y: u32, s: u32) -> Vec3 {
    let u = (x as f32 + 0.5) / s as f32 * 2.0 - 1.0;
    let v = (y as f32 + 0.5) / s as f32 * 2.0 - 1.0;
    let d = match face {
        0 => Vec3::new(1.0, -v, -u),
        1 => Vec3::new(-1.0, -v, u),
        2 => Vec3::new(u, 1.0, v),
        3 => Vec3::new(u, -1.0, -v),
        4 => Vec3::new(u, -v, 1.0),
        _ => Vec3::new(-u, -v, -1.0),
    };
    // Cube maps are left-handed: Bevy samples them with z negated.
    d.normalize() * Vec3::new(1.0, 1.0, -1.0)
}

pub fn cubemap(size: u32, mips: u32, format: TextureFormat, data: Vec<u8>) -> Image {
    let mut img = Image {
        data: Some(data),
        asset_usage: RenderAssetUsages::RENDER_WORLD,
        texture_view_descriptor: Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::Cube), ..default() }),
        sampler: ImageSampler::Descriptor(ImageSamplerDescriptor {
            mag_filter: ImageFilterMode::Linear,
            min_filter: ImageFilterMode::Linear,
            mipmap_filter: ImageFilterMode::Linear,
            ..default()
        }),
        ..default()
    };
    img.texture_descriptor.size = Extent3d { width: size, height: size, depth_or_array_layers: 6 };
    img.texture_descriptor.mip_level_count = mips;
    img.texture_descriptor.format = format;
    // Without COPY_DST Bevy makes a new texture for a new bake; with it, it would copy only the first mip into the old.
    img.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING;
    img
}

/// The light map in the making: a row of texels at a time, for as long as a frame can spare.
#[derive(Resource, Default)]
pub struct Bake {
    pub hills: Option<Horizon>,
    detailed: bool,
    /// Whether the map on screen is a small one, to be baked again sharp.
    coarse: bool,
    /// The light on screen.
    shown: Option<Light>,
    job: Option<Job>,
}

/// One bake: its light, that light on matte surfaces, the height the hills shade, the next face, mip and row, and the
/// texels so far.
struct Job {
    light: Light,
    even: Matte,
    shade: f32,
    mips: u32,
    at: [u32; 3],
    data: Vec<u8>,
}

/// Whether `a` and `b` look different enough to bake again: the sun has moved by half its own width, or the air changed.
fn differ(a: &Light, b: &Light) -> bool {
    let (p, q) = (a.weather, b.weather);
    let air = (p.cloud - q.cloud).abs().max((p.haze - q.haze).abs()).max((p.veil - q.veil).abs());
    a.key.dot(b.key) < 0.999_99 || (a.strength / b.strength).ln().abs() > 0.04 || air > 0.02
}

impl Bake {
    pub fn new(hills: Horizon, detailed: bool) -> Self {
        Self { hills: Some(hills), detailed, ..default() }
    }

    /// How strong the baked map should shine for the light to be `now`'s.
    pub fn strength(&self, now: &Light) -> f32 {
        self.shown.map_or(1.0, |s| (now.strength / s.strength).min(1.5))
    }

    /// Bakes toward `now` for about a millisecond (to the end the first time). While the sky runs from one hour to
    /// another, a small map keeps up with it (a sixteenth of the texels); the sharp one follows once it has settled.
    pub fn step(&mut self, images: &mut Assets<Image>, now: &Light) {
        let start = Instant::now();
        let full = if self.detailed { 8 } else { 7 };
        let left_behind = |then: &Light| (then.strength / now.strength).ln().abs() > 0.15;
        let first = self.shown.is_none();
        // A sharp map of a sky that has gone is no use: start on the one there is now.
        self.job.take_if(|j| j.mips == full && left_behind(&j.light));
        if self.job.is_none() {
            let coarse = self.shown.as_ref().is_some_and(left_behind);
            if self.shown.is_some_and(|s| !differ(&s, now)) && !self.coarse {
                return;
            }
            self.coarse = coarse;
            let mips = if coarse { 6 } else { full };
            let shade = self.hills.as_ref().map_or(-1e4, |h| h.shade(now.key));
            let samples: Vec<(Vec3, Vec3)> = fibonacci(256).into_iter().map(|d| (d, radiance(now, d, HALO, self.hills.as_ref(), shade))).collect();
            // An eye takes the light of a blue sky for white: by day the shade is cool, not lilac.
            let even = matte(&samples).map(|c| c.lerp(Vec3::new(0.9, 1.0, 1.06) * luminance(c), 0.5 * (1.0 - now.night)));
            self.job = Some(Job { light: *now, even, shade, mips, at: [0; 3], data: Vec::with_capacity(((8 * 6) << (2 * (mips - 1))) * 4 / 3 + 512) });
        }
        let Some(Job { light, even, shade, mips, at: [face, mip, row], data }) = &mut self.job else { return };
        let mips = *mips;
        while *face < 6 {
            let s = 1 << (mips - 1 - *mip);
            let rough = *mip as f32 / (mips - 1) as f32;
            let blur = rough.powf(1.5);
            for x in 0..s {
                let d = texel(*face, x, *row, s);
                // The roughest three levels are the matte light, which weather.rs has walls and ground read from here
                // too; the sharpest (and largest) reflects only the skyline.
                let mut c = if *mip + 3 < mips { radiance(light, d, 1500.0 * (1.0 - rough).powi(4) + 4.0, self.hills.as_ref(), *shade) } else { Vec3::ZERO };
                if *mip > 0 {
                    c = if *mip + 3 < mips { c.lerp(received(even, d), blur) } else { received(even, d) * light.eye };
                }
                put(data, c);
            }
            *row += 1;
            if *row == s {
                (*row, *mip) = (0, *mip + 1);
            }
            if *mip == mips {
                (*mip, *face) = (0, *face + 1);
            }
            if !first && start.elapsed().as_micros() > 1_200 {
                return;
            }
        }
        let _ = images.insert(&SPECULAR, cubemap(1 << (mips - 1), mips, TextureFormat::Rgba16Float, std::mem::take(data)));
        self.shown = Some(*light);
        self.job = None;
    }
}

fn put(data: &mut Vec<u8>, c: Vec3) {
    for k in [c.x, c.y, c.z, 1.0] {
        data.extend_from_slice(&half(k).to_le_bytes());
    }
}

/// The camera's light map: a plain grey until the first bake. Bevy gives a view its environment map only a frame
/// after the images upload, and every material drawn before then compiles twice, with and without.
pub fn map(images: &mut Assets<Image>) -> Handle<Image> {
    let mut data = Vec::new();
    (0..6).for_each(|_| put(&mut data, Vec3::splat(0.5)));
    let _ = images.insert(&SPECULAR, cubemap(1, 1, TextureFormat::Rgba16Float, data));
    SPECULAR
}

// ---------------------------------------------------------------------------------------------------------------
// The dome.

/// The visible sky, drawn in one screen-covering triangle behind everything (sky.wesl).
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct Dome {
    #[uniform(0)]
    look: [Vec4; 9],
    #[texture(1)]
    #[sampler(2)]
    noise: Handle<Image>,
}

const DOME: Handle<Shader> = uuid_handle!("b7d6a1f0-52c4-4b7e-9d0e-6e0f3c9a8145");

impl Material for Dome {
    fn vertex_shader() -> ShaderRef {
        DOME.into()
    }
    fn fragment_shader() -> ShaderRef {
        DOME.into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend // after the city, so only the open sky is shaded
    }
    fn depth_bias(&self) -> f32 {
        -1e9 // and before anything else see-through
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
}

impl Dome {
    /// `bolt` is the lightning: the way to it (x, z), how high its cloud stands (tangent), how bright it is now.
    pub fn set(&mut self, l: &Light, drift: f32, level: u8, bolt: Vec4) {
        let (lit, dark) = l.clouds();
        self.look = [
            l.sun.extend(l.night),
            l.moon.extend(l.moon_lit),
            l.zenith.extend(l.stars),
            l.haze.extend(l.weather.cloud),
            l.sunward.extend(l.weather.haze),
            lit.extend(drift),
            dark.extend(l.weather.rain),
            l.key_light.extend(level as f32 + 0.99 * l.weather.veil),
            bolt,
        ];
    }
}

pub fn plugin(app: &mut App) {
    let shader = Shader::from_wesl(concat!(include_str!("sky.wesl"), include_str!("range.wesl")), "embedded://saptara_game/sky.wesl");
    let _ = app.world_mut().resource_mut::<Assets<Shader>>().insert(DOME.id(), shader);
    app.add_plugins(MaterialPlugin::<Dome>::default()).init_resource::<Bake>();
}

pub fn dome(meshes: &mut Assets<Mesh>, domes: &mut Assets<Dome>, images: &mut Assets<Image>) -> (Mesh3d, MeshMaterial3d<Dome>) {
    let corners = vec![[-1.0f32, -1.0, 0.0], [3.0, -1.0, 0.0], [-1.0, 3.0, 0.0]];
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, corners);
    (Mesh3d(meshes.add(mesh)), MeshMaterial3d(domes.add(Dome { look: [Vec4::ZERO; 9], noise: images.add(crate::textures::cloud_noise()) })))
}
