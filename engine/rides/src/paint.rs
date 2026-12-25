//! The one picture every vehicle is painted from: flat cells for plain finishes (paint, plastic, chrome…) and
//! drawn ones for plates, lamps, tyres, grilles and the view through windows. Colour in RGB, roughness in alpha
//! (rides.wesl takes them apart); painted here at startup, nothing is downloaded but the plates' letters.

use bevy::math::{Vec2, Vec3, vec2};
use saptara_sim::seed::{hash, noise};

pub const W: usize = 1024;
pub const H: usize = 512;

/// Road dust, linear.
pub const DUST: [f32; 3] = [0.21, 0.165, 0.115];

pub fn linear(c: f32) -> f32 {
    if c <= 0.040_45 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

/// A finish or a picture in the atlas. The first sixteen are flat cells along its top, in this order (rides.wesl
/// knows them by number).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cell {
    /// The vehicle's own colour, and the second colour of its stripes.
    Paint,
    Stripe,
    Plastic,
    Satin,
    Rubber,
    Chrome,
    Alloy,
    Cast,
    Vinyl,
    Glass,
    Enamel,
    Matt,
    /// Number plates: eight of each side by side, the vehicle's tag picks one.
    BikePlate,
    CarPlate,
    CabPlate,
    /// A tyre from bead to bead (down), one pitch of its tread (across).
    Tread,
    Head,
    Tail,
    Blink,
    Dial,
    Mesh,
    Slots,
    Quilt,
    Mat,
    Taxi,
    Fins,
    Windscreen,
    RearWindow,
    SideGlass,
    BusGlass,
    Frieze,
    /// A single round lamp with a ring of daytime light; a plain white light strip; our own emblem, two peaks over
    /// water in a ring, where a maker's badge would sit.
    Round,
    Strip,
    Emblem,
    /// A bus's route in lights; a painted board for a lorry's side.
    Route,
    Board,
}

/// Flat finishes' roughness, in `Cell` order.
const ROUGH: [f32; 12] = [0.2, 0.22, 0.6, 0.36, 0.86, 0.1, 0.34, 0.52, 0.52, 0.05, 0.22, 0.95];

impl Cell {
    /// Where a drawn cell lies in the atlas: x, y, width and height in pixels.
    fn rect(self) -> Option<[usize; 4]> {
        Some(match self {
            Cell::BikePlate => [0, 32, 128, 96],
            Cell::CarPlate => [0, 128, 128, 32],
            Cell::CabPlate => [0, 160, 128, 32],
            Cell::Tread => [0, 192, 128, 128],
            Cell::Head => [128, 192, 128, 128],
            Cell::Tail => [256, 192, 128, 64],
            Cell::Blink => [256, 256, 64, 64],
            Cell::Dial => [320, 256, 64, 64],
            Cell::Mesh => [384, 192, 64, 64],
            Cell::Slots => [448, 192, 64, 64],
            Cell::Quilt => [384, 256, 64, 64],
            Cell::Mat => [448, 256, 64, 64],
            Cell::Taxi => [512, 192, 128, 64],
            Cell::Fins => [512, 256, 128, 64],
            Cell::Windscreen => [640, 192, 192, 128],
            Cell::RearWindow => [832, 192, 192, 128],
            Cell::SideGlass => [0, 320, 256, 96],
            Cell::BusGlass => [256, 320, 256, 96],
            Cell::Frieze => [512, 320, 512, 96],
            Cell::Round => [0, 416, 96, 96],
            Cell::Strip => [96, 416, 96, 32],
            Cell::Emblem => [192, 416, 96, 96],
            Cell::Route => [288, 416, 128, 32],
            Cell::Board => [416, 416, 256, 96],
            _ => return None,
        })
    }

    /// The atlas coordinates of `at` (0..1 across and down) in this cell.
    pub fn place(self, at: Vec2) -> Vec2 {
        match self.rect() {
            // Half a texel in from the edges, so neighbours don't bleed in.
            Some([x, y, w, h]) => {
                let at = at.clamp(Vec2::ZERO, Vec2::ONE);
                vec2((x as f32 + 0.5 + at.x * (w - 1) as f32) / W as f32, (y as f32 + 0.5 + at.y * (h - 1) as f32) / H as f32)
            }
            None => vec2((self as u8 as f32 + 0.5) / 16.0, 16.0 / H as f32),
        }
    }

    /// The flat cell at atlas coordinates `uv`; any drawn one is `Matt`.
    pub fn at(uv: [f32; 2]) -> Cell {
        const FLAT: [Cell; 12] = [Cell::Paint, Cell::Stripe, Cell::Plastic, Cell::Satin, Cell::Rubber, Cell::Chrome, Cell::Alloy, Cell::Cast, Cell::Vinyl, Cell::Glass, Cell::Enamel, Cell::Matt];
        if uv[1] * H as f32 >= 32.0 { Cell::Matt } else { FLAT[((uv[0] * 16.0) as usize).min(11)] }
    }

    /// Whether `Forge::settle` may mix dust into its vertex colour (on drawn cells that colour tints the picture).
    pub fn takes_dust(self) -> bool {
        !matches!(self, Cell::Glass | Cell::Matt)
    }
}

/// The plates' letters (pipeline/rides/build-glyphs.ts): sixteen 32 × 40 glyphs, then two words 256 wide.
static GLYPHS: &[u8; 512 * 80] = include_bytes!("glyphs.bin");
const GA: usize = 10;
const PA: usize = 11;
const CHA: usize = 12;
const JA: usize = 13;

/// How much ink the glyph sheet has at (x, y), in its pixels.
fn ink(x: f32, y: f32) -> f32 {
    let (x, y) = ((x - 0.5).max(0.0), (y - 0.5).max(0.0));
    let (i, j) = (x as usize, y as usize);
    let at = |i: usize, j: usize| GLYPHS[j.min(79) * 512 + i.min(511)] as f32 / 255.0;
    let (f, g) = (x.fract(), y.fract());
    (at(i, j) * (1.0 - f) + at(i + 1, j) * f) * (1.0 - g) + (at(i, j + 1) * (1.0 - f) + at(i + 1, j + 1) * f) * g
}

/// A line of glyphs centred in the box x0..x1, y0..y1: the ink at (x, y).
fn row(glyphs: &[Option<usize>], x: f32, y: f32, b: [f32; 4]) -> f32 {
    let wide = (b[2] - b[0]) / glyphs.len() as f32;
    let k = (x - b[0]) / wide;
    if k < 0.0 || k >= glyphs.len() as f32 || y < b[1] || y >= b[3] {
        return 0.0;
    }
    let Some(g) = glyphs[k as usize] else { return 0.0 };
    // The letters' ink lies between 7 and 37 of the 40 rows.
    ink(g as f32 * 32.0 + 2.0 + k.fract() * 28.0, 7.0 + (y - b[1]) / (b[3] - b[1]) * 30.0)
}

fn ridge(x: f32, w: f32) -> f32 {
    (1.0 - x / w).max(0.0)
}

struct Sheet(Vec<[f32; 4]>);

impl Sheet {
    /// Paints a cell: `f(x, y)` in its pixels gives colour (sRGB) and roughness.
    fn draw(&mut self, c: Cell, f: impl Fn(f32, f32) -> ([f32; 3], f32)) {
        let Some([x0, y0, w, h]) = c.rect() else { return };
        self.at([x0, y0, w, h], f);
    }

    fn at(&mut self, [x0, y0, w, h]: [usize; 4], f: impl Fn(f32, f32) -> ([f32; 3], f32)) {
        for y in 0..h {
            for x in 0..w {
                let ([r, g, b], rough) = f(x as f32 + 0.5, y as f32 + 0.5);
                self.0[(y0 + y) * W + x0 + x] = [r, g, b, rough];
            }
        }
    }
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    (Vec3::from(a).lerp(Vec3::from(b), t.clamp(0.0, 1.0))).to_array()
}

fn grey(c: f32) -> [f32; 3] {
    [c; 3]
}

/// 1 inside the box, 0 outside, with a pixel's softness; its corners rounded by `r`.
fn boxed(x: f32, y: f32, [x0, y0, x1, y1]: [f32; 4], r: f32) -> f32 {
    let (c, h) = (vec2((x0 + x1) / 2.0, (y0 + y1) / 2.0), vec2((x1 - x0) / 2.0, (y1 - y0) / 2.0) - Vec2::splat(r));
    let d = ((vec2(x, y) - c).abs() - h).max(Vec2::ZERO).length() - r;
    (0.5 - d).clamp(0.0, 1.0)
}

/// The whole atlas, RGBA8 rows from the top.
pub fn atlas() -> Vec<u8> {
    let mut s = Sheet(vec![[0.5, 0.5, 0.5, 0.6]; W * H]);
    for (k, rough) in ROUGH.into_iter().enumerate() {
        s.at([k * 64, 0, 64, 32], |_, _| (grey(1.0), rough));
    }

    // Plates: letters on red for private vehicles, on black for public ones. Invented: lot ९९ was never issued.
    let digit = |n: i32, k: i32| Some((hash(n, k, 4_177) * 10.0) as usize % 10);
    let worn = |x: f32, y: f32, seed: i32| 0.86 + 0.14 * noise(x * 0.13, y * 0.13, 4096, seed);
    let white = grey(0.86);
    for n in 0..8i32 {
        let number = [digit(n, 0), digit(n, 1), digit(n, 2), digit(n, 3)];
        let (top, red, black) = (|c: usize| [Some(GA), None, Some(9), Some(9), None, Some(c)], [0.6, 0.035, 0.045], grey(0.035));
        let x0 = n as usize * 128;
        s.at([x0, 32, 128, 96], |x, y| {
            let rim = boxed(x, y, [2.5, 2.5, 125.5, 93.5], 7.0) - boxed(x, y, [5.5, 5.5, 122.5, 90.5], 5.0);
            let text = row(&top(PA), x, y, [12.0, 11.0, 116.0, 43.0]).max(row(&number, x, y, [14.0, 46.0, 114.0, 87.0]));
            let k = worn(x, y, n);
            (mix(red, white, rim.max(text)).map(|c| c * k), 0.42)
        });
        for (y0, letter, ground) in [(128, CHA, red), (160, JA, black)] {
            let [a, b, c, d] = number;
            let line = [Some(GA), Some(9), Some(9), Some(letter), None, a, b, c, d];
            s.at([x0, y0, 128, 32], |x, y| {
                let rim = boxed(x, y, [1.0, 1.0, 127.0, 31.0], 3.0) - boxed(x, y, [2.5, 2.5, 125.5, 29.5], 2.0);
                let text = row(&line, x, y, [5.0, 5.0, 123.0, 27.0]);
                (mix(ground, white, rim.max(text)).map(|c| c * worn(x, y, n)), 0.42)
            });
        }
    }

    // A tyre: ribbed sidewalls, shoulder blocks and a centre rib with slanted grooves, dust in the grooves.
    s.draw(Cell::Tread, |x, y| {
        let (u, w) = (x / 128.0, (y / 128.0 - 0.5).abs() * 2.0);
        let rubber = 0.17 + 0.03 * noise(x * 0.2, y * 0.2, 4096, 3);
        if w > 0.62 {
            let rib = if (0.66..0.7).contains(&w) || (0.9..0.93).contains(&w) { 1.45 } else if w > 0.74 && w < 0.86 { 1.0 + 0.2 * ((u * 64.0).fract() - 0.5).signum() * 0.5 } else { 0.95 };
            return (grey(rubber * rib), 0.8);
        }
        let slant = (u * 2.0 + w * 1.1 + if y > 64.0 { 0.5 } else { 0.0 }).fract();
        let groove = (slant < 0.14 && w > 0.1) || (0.26..0.31).contains(&w) && slant < 0.8;
        if groove { ([0.12, 0.105, 0.09], 0.95) } else { (grey(rubber * 1.25), 0.84) }
    });

    // A headlamp: two bowls in a silvered housing behind a clear lens, lit in the middle of each.
    s.draw(Cell::Head, |x, y| {
        let (dx, dy) = (((x - 64.0).abs() - 27.0) / 27.0, (y - 66.0) / 40.0);
        let r = dx.hypot(dy);
        let flute = 0.93 + 0.07 * (x * 0.9).sin();
        let bowl = (0.30 + 0.55 * r) * (0.75 - 0.35 * dy);
        let bulb = (1.0 - r * 2.6).clamp(0.0, 1.0);
        let shell = 0.50 - 0.28 * (y / 128.0);
        let c = if r < 1.0 { bowl } else { shell } * flute * boxed(x, y, [5.0, 5.0, 123.0, 123.0], 16.0).max(0.12);
        let brow = y < 20.0 && y > 12.0; // a daytime strip along the top
        (if brow { [0.95, 0.97, 1.0] } else { mix(grey(c), [1.0, 0.96, 0.88], bulb * 1.5) }, 0.07)
    });
    // A tail lamp: red lens over a grid of prisms, brighter where the bulbs sit.
    s.draw(Cell::Tail, |x, y| {
        let prism = 0.82 + 0.18 * ((x * 0.785).sin() * (y * 0.785).sin());
        let bulbs = [32.0, 96.0].iter().map(|c| (-((x - c).powi(2) + (y - 32.0).powi(2)) / 500.0).exp()).sum::<f32>();
        let rim = boxed(x, y, [3.0, 3.0, 125.0, 61.0], 8.0);
        (mix([0.2, 0.01, 0.01], [0.72, 0.03, 0.03], (0.45 + 0.6 * bulbs) * prism * rim), 0.1)
    });
    s.draw(Cell::Blink, |x, y| {
        let prism = 0.85 + 0.15 * (x * 0.785).sin();
        let bulb = (-((x - 32.0).powi(2) + (y - 32.0).powi(2)) / 300.0).exp();
        (mix([0.5, 0.2, 0.03], [0.95, 0.5, 0.08], (0.35 + 0.8 * bulb) * prism), 0.1)
    });
    // An instrument: a dial with its needle beside a small lit display.
    s.draw(Cell::Dial, |x, y| {
        let (dx, dy) = (x - 22.0, y - 32.0);
        let (r, a) = (dx.hypot(dy), dy.atan2(dx));
        let tick = (17.0..21.0).contains(&r) && (a * 12.0 / std::f32::consts::PI).fract().abs() < 0.3;
        let needle = r < 17.0 && (a + 2.4).abs() * r < 1.2;
        let screen = boxed(x, y, [44.0, 20.0, 61.0, 46.0], 2.0);
        let bar = screen > 0.5 && ((y / 5.0).fract() < 0.5) && x < 58.0;
        if needle { ([0.9, 0.15, 0.1], 0.2) } else if tick { (grey(0.85), 0.2) } else if bar { ([0.16, 0.2, 0.17], 0.2) } else if screen > 0.5 { ([0.45, 0.55, 0.47], 0.2) } else { (grey(0.03), 0.12) }
    });
    s.draw(Cell::Mesh, |x, y| {
        let (i, j) = ((x / 8.0).fract() - 0.5, (y / 8.0 + if (x / 8.0) as i32 % 2 == 0 { 0.5 } else { 0.0 }).fract() - 0.5);
        if i.abs().max(j.abs() * 0.9 + i.abs() * 0.4) < 0.36 { (grey(0.012), 0.9) } else { (grey(0.12), 0.45) }
    });
    s.draw(Cell::Slots, |_, y| {
        let t = (y / 10.7).fract();
        (grey(if t < 0.55 { 0.012 } else { 0.1 + 0.12 * (t - 0.55) }), if t < 0.55 { 0.9 } else { 0.5 })
    });
    // Seat vinyl with a woven grain.
    s.draw(Cell::Quilt, |x, y| {
        let weave = ((x * 0.785).sin() * (y * 0.785).sin()) * 0.5 + 0.5;
        (grey(0.75 + 0.35 * weave), 0.5 + 0.2 * weave)
    });
    s.draw(Cell::Mat, |x, _| {
        let t = (x / 8.0).fract();
        (grey(if t < 0.45 { 0.06 } else { 0.13 }), 0.85)
    });
    // A taxi's roof sign, English over Nepali.
    s.draw(Cell::Taxi, |x, y| {
        let text = if y < 34.0 { ink(60.0 + x * 1.06, 40.0 + 4.0 + y * 1.05) } else { ink(320.0 + x, 40.0 + 2.0 + (y - 33.0) * 1.2) };
        let text = if (12.0..116.0).contains(&x) && (3.0..62.0).contains(&y) { text } else { 0.0 };
        (mix([0.93, 0.74, 0.1], grey(0.04), text), 0.35)
    });
    s.draw(Cell::Fins, |_, y| {
        let t = (y / 8.0).fract();
        (grey(if t < 0.5 { 0.12 } else { 0.75 }), 0.5)
    });

    // Through dark glass: seats, the wheel, and daylight in the windows across the cabin.
    let sky = |y: f32, h: f32| mix([0.2, 0.235, 0.26], [0.075, 0.085, 0.09], y / h);
    let dark = grey(0.022);
    s.draw(Cell::Windscreen, |x, y| {
        let far = boxed(x, y, [40.0, 26.0, 152.0, 66.0], 8.0); // the rear window beyond
        let seat = |c: f32| boxed(x, y, [c - 24.0, 46.0, c + 24.0, 130.0], 10.0).max(boxed(x, y, [c - 12.0, 24.0, c + 12.0, 44.0], 6.0));
        let (dx, dy) = (x - 142.0, (y - 112.0) * 1.2);
        let wheel = (dx.hypot(dy) - 30.0).abs() < 2.8;
        let c = mix(dark, sky(y, 128.0), far * 0.8);
        let c = mix(c, grey(0.05), seat(52.0).max(seat(142.0)));
        let c = if y > 106.0 { mix(c, grey(0.075), 0.9) } else { c }; // the dashboard
        (if wheel { grey(0.012) } else { c }, 0.04)
    });
    s.draw(Cell::RearWindow, |x, y| {
        let far = boxed(x, y, [26.0, 22.0, 166.0, 92.0], 10.0);
        let rest = |c: f32| boxed(x, y, [c - 14.0, 52.0, c + 14.0, 84.0], 7.0).max(boxed(x, y, [c - 30.0, 82.0, c + 30.0, 128.0], 9.0));
        let c = mix(dark, sky(y, 100.0), far * 0.75);
        let wire = (y / 10.0).fract() < 0.09; // the demister
        let c = mix(c, grey(0.045), rest(52.0).max(rest(140.0)));
        (if wire { mix(c, [0.16, 0.12, 0.08], 0.5) } else { c }, 0.04)
    });
    s.draw(Cell::SideGlass, |x, y| {
        let far = boxed(x, y, [22.0, 14.0, 118.0, 66.0], 8.0).max(boxed(x, y, [132.0, 14.0, 232.0, 66.0], 8.0));
        let seat = |c: f32| boxed(x, y, [c - 15.0, 34.0, c + 12.0, 96.0], 8.0).max(boxed(x, y, [c - 8.0, 14.0, c + 8.0, 32.0], 4.0));
        let c = mix(dark, sky(y, 96.0), far * 0.85);
        (mix(c, grey(0.04), seat(112.0).max(seat(206.0))), 0.04)
    });
    s.draw(Cell::BusGlass, |x, y| {
        let k = (x / 64.0).fract() * 64.0;
        let n = (x / 64.0) as i32;
        let seat = boxed(k, y, [30.0, 40.0, 50.0, 96.0], 6.0);
        let head = if hash(n, 1, 77) < 0.7 { boxed(k, y, [32.0, 22.0, 47.0, 42.0], 7.0).max(boxed(k, y, [24.0, 42.0, 52.0, 96.0], 9.0)) } else { 0.0 };
        let cloth = [[0.1, 0.06, 0.05], [0.06, 0.07, 0.1], [0.09, 0.09, 0.08], [0.1, 0.05, 0.07]][n as usize % 4];
        let c = mix(dark, sky(y, 96.0), boxed(x, y, [4.0, 10.0, 252.0, 60.0], 6.0) * 0.85);
        (mix(mix(c, grey(0.045), seat), cloth, head), 0.04)
    });
    // Painted along a bus's sides: waves and flowers between two lines, white to be tinted.
    s.draw(Cell::Frieze, |x, y| {
        let line = (y - 8.0).abs() < 2.5 || (y - 88.0).abs() < 2.5;
        let wave = ((y - 48.0) - 20.0 * (x / 512.0 * std::f32::consts::TAU * 4.0).sin()).abs() < 5.0;
        let (dx, dy) = ((x / 64.0).fract() * 64.0 - 32.0, y - 48.0 + 24.0 * if (x / 64.0) as i32 % 2 == 0 { 1.0 } else { -1.0 });
        let (r, a) = (dx.hypot(dy), dy.atan2(dx));
        let petal = r < 11.0 + 5.0 * (a * 5.0).cos() && r > 4.0;
        (if petal { [1.0, 0.75, 0.1] } else if line || wave { grey(0.95) } else { grey(0.3) }, 0.3)
    });

    s.draw(Cell::Round, |x, y| {
        let (dx, dy) = ((x - 48.0) / 48.0, (y - 48.0) / 48.0);
        let r = dx.hypot(dy);
        let ring = (0.74..0.90).contains(&r);
        let split = (dy - 0.02).abs() < 0.035 && r < 0.70;
        let bowl = (0.16 + 0.42 * r) * (0.85 - 0.4 * dy) * (0.92 + 0.08 * (x * 1.1).sin());
        let bulb = (1.0 - dx.hypot((dy.abs() - 0.32) * 1.4) * 3.0).clamp(0.0, 1.0);
        (if ring { [0.93, 0.96, 1.0] } else if split || r >= 0.90 { grey(0.05) } else { mix(grey(bowl), [1.0, 0.96, 0.88], bulb) }, 0.07)
    });
    s.draw(Cell::Strip, |_, y| (grey(if (6.0..26.0).contains(&y) { 0.95 } else { 0.5 }), 0.1));
    s.draw(Cell::Emblem, |x, y| {
        let (dx, dy) = ((x - 48.0) / 48.0, (y - 48.0) / 48.0);
        let r = dx.hypot(dy);
        // The left peak, forked at its top, stands before a lower right one; two ripples below.
        let left = dy > -0.52 + (dx + 0.14).abs() * 1.35 - 0.16 * ridge((dx + 0.14).abs(), 0.10) && dy < 0.24;
        let right = dy > -0.18 + (dx - 0.34).abs() * 1.2 && dy < 0.24;
        let ripple = [0.38, 0.56].iter().any(|h| (dy - h - 0.035 * (dx * 12.0).sin()).abs() < 0.045) && r < 0.70;
        let on = (0.80..0.97).contains(&r) || (left || right || ripple) && r < 0.76;
        (grey(if on { 0.95 } else { 0.06 }), if on { 0.2 } else { 0.4 })
    });

    // Amber dots on black: a number and the letters of its line.
    s.draw(Cell::Route, |x, y| {
        let dot = |a: f32| (a.floor() + 0.5, ((a.fract() - 0.5) * 2.0).abs());
        let ((cx, fx), (cy, fy)) = (dot(x / 1.6), dot(y / 1.6));
        let text = row(&[Some(1), Some(4), None, Some(PA), Some(GA)], cx * 1.6, cy * 1.6, [14.0, 3.0, 114.0, 29.0]);
        (mix(grey(0.02), [1.0, 0.56, 0.08], text * (1.15 - 0.5 * fx.max(fy))), 0.3)
    });
    // What the lorry painters love: the white fishtail peak in the sun over a blue lake, a boat on it, flowers round.
    s.draw(Cell::Board, |x, y| {
        let edge = (x.min(256.0 - x)).min(y.min(96.0 - y));
        if edge < 11.0 {
            let along = if y.min(96.0 - y) < 11.0 { x } else { y + 3.0 };
            let (dx, dy) = ((along / 16.0).fract() * 16.0 - 8.0, edge - 5.5);
            let r = dx.hypot(dy);
            let petal = r < 4.2 + 1.2 * (dy.atan2(dx) * 5.0).cos();
            return (if r < 1.7 { [0.95, 0.80, 0.15] } else if petal { [0.93, 0.90, 0.84] } else { [0.62, 0.05, 0.08] }, 0.3);
        }
        if edge < 13.0 {
            return ([0.95, 0.72, 0.10], 0.3);
        }
        let shore = 62.0;
        let sun = (x - 196.0).hypot(y - 30.0);
        let peak = |c: f32, top: f32, k: f32| top + (x - c).abs() * k + 2.5 * noise(x * 0.12, c, 4096, 9);
        let main = peak(112.0, 17.0, 1.05).min(peak(120.0, 20.0, 1.0)) + 5.0 * ridge((x - 116.0).abs(), 3.0);
        let side = peak(60.0, 34.0, 0.55).min(peak(170.0, 38.0, 0.6));
        let hills = 52.0 + 5.0 * (x * 0.06).sin();
        let sky = mix([0.10, 0.42, 0.75], [0.98, 0.72, 0.42], (y - 12.0) / 48.0);
        let mut c = if sun < 9.0 { [1.0, 0.86, 0.25] } else { sky };
        if y > side { c = mix([0.86, 0.90, 0.97], [0.35, 0.47, 0.68], (y - side) / 18.0); }
        if y > main { c = if x < 115.0 { mix([1.0, 0.98, 0.94], [0.62, 0.72, 0.86], (y - main) / 40.0) } else { mix([0.86, 0.80, 0.82], [0.40, 0.50, 0.70], (y - main) / 34.0) }; }
        if y > hills { c = mix([0.10, 0.45, 0.20], [0.05, 0.28, 0.14], (y - hills) / 9.0); }
        if y > shore {
            let glint = ((y * 0.9).sin() * 6.0 + x * 0.35).sin() > 0.86;
            c = if glint { [0.75, 0.88, 0.95] } else { mix([0.16, 0.55, 0.78], [0.04, 0.25, 0.50], (y - shore) / 22.0) };
        }
        let boat = 71.0 + ((x - 84.0) / 20.0).powi(2) * -4.0;
        if (x - 84.0).abs() < 20.0 && y < 75.0 && y > boat + 0.0 && y > 70.0 - 0.0 { c = [0.80, 0.12, 0.10]; }
        (c, 0.3)
    });

    s.0.iter().flat_map(|p| p.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8)).collect()
}
