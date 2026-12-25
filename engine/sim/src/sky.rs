//! Where the sun and the moon stand over Pokhara at a given moment, and the valley's weather then. Both follow from
//! the clock alone, so every player sees the same sky without a server.
//!
//! Low-precision almanac formulas: the sun to about 0.02°, the moon to about half a degree (its own width).

use crate::seed::{hash, noise};

const LAT: f64 = 28.2;
const LON: f64 = 84.0;
/// Nepal time is 5 h 45 min ahead of UTC, in seconds.
pub const NEPAL: f64 = 20_700.0;
const DAY: f64 = 86_400.0;

/// Unit vector toward something in the sky: x east, y up, z south.
pub type Dir = [f32; 3];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sky {
    pub sun: Dir,
    pub moon: Dir,
    /// How much of the moon's face is lit, 0 (new) to 1 (full).
    pub moon_lit: f32,
    /// Local sidereal time in radians: how far the stars have turned.
    pub stars: f32,
}

fn sind(d: f64) -> f64 {
    d.to_radians().sin()
}

/// Ecliptic longitude and latitude (degrees) `d` days after J2000 to a direction, `lst` degrees of sidereal time on.
fn direction(lambda: f64, beta: f64, d: f64, lst: f64) -> Dir {
    let (l, b, e) = (lambda.to_radians(), beta.to_radians(), (23.439 - 0.000_000_36 * d).to_radians());
    let ra = (l.sin() * e.cos() - b.tan() * e.sin()).atan2(l.cos());
    let dec = (b.sin() * e.cos() + b.cos() * e.sin() * l.sin()).asin();
    let (h, lat) = (lst.to_radians() - ra, LAT.to_radians());
    let up = lat.sin() * dec.sin() + lat.cos() * dec.cos() * h.cos();
    let east = -dec.cos() * h.sin();
    let north = dec.sin() * lat.cos() - dec.cos() * h.cos() * lat.sin();
    [east as f32, up as f32, -north as f32]
}

/// The sky over Pokhara at `unix` seconds.
pub fn sky(unix: f64) -> Sky {
    let d = unix / DAY - 10_957.5; // days since J2000
    let lst = 280.460_618_37 + 360.985_647_366_29 * d + LON;
    let g = 357.529 + 0.985_600_28 * d;
    let sun = 280.459 + 0.985_647_36 * d + 1.915 * sind(g) + 0.020 * sind(2.0 * g);
    let (m, f) = (134.963 + 13.064_993 * d, 93.272 + 13.229_350 * d); // the moon's anomaly and distance from its node
    let mean = 218.316 + 13.176_396 * d;
    let e2 = 2.0 * (mean - (280.459 + 0.985_647_36 * d)); // twice its elongation
    let moon = mean + 6.289 * sind(m) + 1.274 * sind(e2 - m) + 0.658 * sind(e2) - 0.186 * sind(g) - 0.114 * sind(2.0 * f);
    let beta = 5.128 * sind(f);
    let apart = beta.to_radians().cos() * (moon - sun).to_radians().cos();
    Sky { sun: direction(sun, 0.0, d, lst), moon: direction(moon, beta, d, lst), moon_lit: ((1.0 - apart) / 2.0) as f32, stars: lst.rem_euclid(360.0).to_radians() as f32 }
}

/// `unix` moved to `hour` (0..24) on the same day in Nepal.
pub fn at_hour(unix: f64, hour: f64) -> f64 {
    ((unix + NEPAL) / DAY).floor() * DAY - NEPAL + hour * 3_600.0
}

/// The hour of the day in Nepal, 0..24.
pub fn hour(unix: f64) -> f64 {
    (unix + NEPAL).rem_euclid(DAY) / 3_600.0
}

/// The air over the valley. All 0..1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Weather {
    /// How much of the sky the clouds cover.
    pub cloud: f32,
    pub haze: f32,
    /// How hard it rains now: a drizzle to about 0.3, a downpour from about 0.7.
    pub rain: f32,
    /// How wet the ground is: it stays wet for a while after rain.
    pub wet: f32,
    /// How far cloud hides the snow range: 0 it stands clear, 1 nothing of it shows.
    pub veil: f32,
    /// How thundery and squally it is.
    pub storm: f32,
}

impl Weather {
    pub const CLEAR: Self = Self { cloud: 0.36, haze: 0.1, rain: 0.0, wet: 0.0, veil: 0.12, storm: 0.0 };
    pub const HAZY: Self = Self { cloud: 0.42, haze: 0.85, rain: 0.0, wet: 0.0, veil: 0.3, storm: 0.0 };
    pub const DRIZZLE: Self = Self { cloud: 0.9, haze: 0.45, rain: 0.28, wet: 0.8, veil: 0.92, storm: 0.0 };
    pub const RAIN: Self = Self { cloud: 1.0, haze: 0.55, rain: 0.9, wet: 1.0, veil: 1.0, storm: 0.7 };
    /// The rain has just gone: washed air, torn cloud, wet streets.
    pub const AFTER: Self = Self { cloud: 0.6, haze: 0.0, rain: 0.0, wet: 0.85, veil: 0.55, storm: 0.0 };

    pub fn lerp(self, to: Self, t: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * t;
        Self {
            cloud: mix(self.cloud, to.cloud),
            haze: mix(self.haze, to.haze),
            rain: mix(self.rain, to.rain),
            wet: mix(self.wet, to.wet),
            veil: mix(self.veil, to.veil),
            storm: mix(self.storm, to.storm),
        }
    }
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Seeded noise that wanders between 0 and 1, turning about once every `period` seconds.
fn wander(unix: f64, period: f64, seed: i32) -> f32 {
    noise((unix / period).rem_euclid(4096.0) as f32, 0.5, 4096, seed)
}

/// Each spell of weather lasts this long, the last quarter turning into the next.
const SPELL: f64 = 5_400.0;

/// How far into the monsoon (mid-June to late September) and the thundery spring before it `unix` is, each 0..1.
fn season(unix: f64) -> (f32, f32) {
    let year = ((unix + NEPAL) / DAY / 365.2425).fract() as f32; // 0 at New Year
    let bump = |centre: f32, half: f32| (1.0 - ((year - centre).abs() / half).powi(4)).max(0.0);
    (bump(0.6, 0.15), bump(0.32, 0.12))
}

/// Spell number `k`, before what the spells before it leave behind: rain on most monsoon days and some spring
/// afternoons, haze before the monsoon and on winter mornings, clear autumns.
fn spell(k: i64) -> Weather {
    let mid = (k as f64 + 0.5) * SPELL;
    let (monsoon, spring) = season(mid);
    let clock = hour(mid);
    let salt = |s: i32| hash(k as i32, (k >> 32) as i32, s);
    let afternoon = if (13.0..20.0).contains(&clock) { 1.0 } else { 0.35 };
    if salt(701) < 0.03 + 0.5 * monsoon + 0.2 * spring * afternoon {
        let hard = salt(704);
        let storm = if salt(705) < 0.3 + 0.5 * spring { smooth(0.35, 0.8, hard) } else { 0.0 };
        return Weather { cloud: 0.92 + 0.08 * salt(703), rain: 0.2 + 0.8 * hard, storm, wet: 0.0, ..Weather::DRIZZLE.lerp(Weather::RAIN, hard) };
    }
    let base = if salt(702) < 0.12 + 0.55 * spring + if clock < 10.0 { 0.15 } else { 0.0 } { Weather::HAZY } else { Weather::CLEAR };
    Weather { cloud: (base.cloud + (salt(703) - 0.5) * 0.3 + 0.25 * monsoon).clamp(0.05, 0.8), ..base }
}

fn air(unix: f64) -> Weather {
    let t = unix / SPELL;
    let k = t.floor();
    let turn = smooth(0.75, 1.0, (t - k) as f32);
    let w = spell(k as i64);
    if turn == 0.0 { w } else { w.lerp(spell(k as i64 + 1), turn) }
}

/// The weather at `unix` seconds, the same for everyone.
pub fn weather(unix: f64) -> Weather {
    let now = air(unix);
    // What the rain of the last `minutes` leaves behind, fading as they pass.
    let left = |minutes: f64| (0..10).map(|k| (air(unix - 6.0 * minutes * k as f64).rain * 3.0).min(1.0) * (1.0 - k as f32 / 10.0)).fold(0.0, f32::max);
    // Puddles fill within minutes and dry over three quarters of an hour; the air stays washed for two hours.
    let (wet, washed) = (left(50.0), left(120.0) * (1.0 - now.rain * 3.0).max(0.0));
    // Cloud gathers round the high peaks in the middle of the day, more in the monsoon, and tears open again.
    let ((monsoon, spring), h) = (season(unix), hour(unix) as f32);
    let gathers = (0.1 + 0.55 * monsoon + 0.25 * spring + 0.35 * washed) * (0.45 + 0.75 * smooth(8.5, 13.0, h) * smooth(19.0, 16.5, h));
    let veil = (gathers + 1.1 * (wander(unix, 1_500.0, 711) - 0.42) * gathers.sqrt()).clamp(0.0, 1.0);
    Weather { wet, haze: now.haze * (1.0 - 0.85 * washed), cloud: now.cloud.max(0.58 * washed), veil: veil.max(smooth(0.5, 0.95, now.cloud)), ..now }
}

/// The wind: how the air over the valley floor moves, in m/s along x (east) and z (south).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wind {
    /// Ten metres above open ground, between gusts.
    pub mean: [f32; 2],
    /// How much gusts add to it and lulls take away, as a share of it.
    pub gust: f32,
    /// How far the gusts have travelled, m.
    drift: f32,
}

/// How fast gusts travel over the valley, m/s, along the usual way of its winds (to the north-east).
const TRAVEL: [f32; 2] = [4.2, -3.1];

/// The wind at `unix` seconds in weather `w`, with the sun where it is at `hour`: a breeze up the valley by day, a
/// breath of cool air down it by night, squalls from the west in a storm.
pub fn wind(unix: f64, hour: f64, w: &Weather) -> Wind {
    let day = smooth(8.5, 13.0, hour as f32) * smooth(20.0, 16.5, hour as f32);
    // A storm's own wind takes the place of the breeze.
    let squall = 1.8 * w.rain + w.storm * (4.0 + 7.0 * wander(unix, 140.0, 712));
    let speed = 0.7 + 2.6 * day * (0.5 + wander(unix, 900.0, 713)) * (1.0 - w.storm);
    let way = 0.35 + 2.2 * day + 1.2 * (wander(unix, 2_400.0, 714) - 0.5); // radians from south toward east
    Wind {
        mean: [speed * way.sin() + squall * 0.95, speed * way.cos() + squall * 0.3],
        gust: 0.3 + 0.35 * w.storm,
        drift: (unix.rem_euclid(PERIOD as f64 * GUST as f64)) as f32,
    }
}

/// Gusts are about this many metres across, and their pattern repeats after this many of them.
const GUST: f32 = 70.0;
const PERIOD: i32 = 1024;

impl Wind {
    /// The wind at a place (metres east and south) `up` metres above the ground: slower near it, faster high up, in
    /// gusts that travel across the valley, so flags along a street lift one after another.
    pub fn at(&self, x: f32, z: f32, up: f32) -> [f32; 2] {
        let (x, z) = ((x - TRAVEL[0] * self.drift) / GUST, (z - TRAVEL[1] * self.drift) / GUST);
        let puff = 0.65 * noise(x, z, PERIOD, 715) + 0.35 * noise(x * 3.0, z * 3.0, PERIOD * 3, 716);
        let k = (up.max(0.5) / 10.0).powf(0.2).min(2.2) * (1.0 + self.gust * (puff - 0.5) * 3.2).max(0.1);
        let turn = (noise(x + 31.0, z, PERIOD, 717) - 0.5) * 0.9;
        let (s, c) = turn.sin_cos();
        [k * (self.mean[0] * c - self.mean[1] * s), k * (self.mean[0] * s + self.mean[1] * c)]
    }
}

/// A stroke of lightning.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strike {
    /// Which one, never 0: a new number is a new stroke.
    pub number: u32,
    /// Seconds since the flash.
    pub age: f32,
    /// Where it came down, in metres east and south of the valley's middle: on the hills round it.
    pub at: [f32; 2],
}

/// The last stroke before `unix`, if one flashed in the last 40 seconds (by then its thunder has rolled away).
/// `storm` is how thundery it was at a moment. Two strokes are at least four seconds apart.
pub fn strike(unix: f64, storm: impl Fn(f64) -> f32) -> Option<Strike> {
    const SLOT: f64 = 9.0;
    let last = (unix / SLOT).floor() as i64;
    (last - 5..=last).rev().find_map(|k| {
        let salt = |s: i32| hash(k as i32, (k >> 32) as i32, s);
        let flash = (k as f64 + 0.55 * salt(722) as f64) * SLOT;
        let age = unix - flash;
        if age < 0.0 || age > 40.0 || salt(721) >= 0.6 * storm(flash) {
            return None;
        }
        let (far, way) = (2_500.0 + 11_500.0 * salt(723), salt(724) * std::f32::consts::TAU);
        Some(Strike { number: (k.rem_euclid(1 << 23) + 1) as u32, age: age as f32, at: [far * way.sin(), -far * way.cos()] })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Midnight UTC on days since 1970.
    fn day(days: f64) -> f64 {
        days * DAY
    }

    fn altitude(d: Dir) -> f32 {
        d[1].asin().to_degrees()
    }

    #[test]
    fn the_sun_rises_and_sets_on_time() {
        // Pokhara's published times (sunrise-sunset.org), UTC hours from midnight of the date.
        let h = |h: f64, m: f64, s: f64| h + m / 60.0 + s / 3600.0;
        for (days, rise, set) in [
            (20_532.0, h(0.0, 27.0, 56.0), h(12.0, 35.0, 5.0)),   // 20 March 2026
            (20_625.0, h(-1.0, 27.0, 42.0), h(13.0, 23.0, 50.0)), // 21 June 2026
            (20_777.0, h(0.0, 49.0, 38.0), h(11.0, 29.0, 28.0)),  // 20 November 2026
            (20_808.0, h(1.0, 11.0, 22.0), h(11.0, 32.0, 31.0)),  // 21 December 2026
        ] {
            for (at, east) in [(rise, true), (set, false)] {
                let sun = sky(day(days) + at * 3600.0).sun;
                // The sun's top edge touches the horizon at -0.83°; the sun moves a degree in 4 minutes or so.
                assert!((altitude(sun) + 0.83).abs() < 0.4, "day {days} at {at}: {}", altitude(sun));
                assert_eq!(sun[0] > 0.0, east);
            }
        }
    }

    #[test]
    fn the_sun_stands_due_south_at_noon() {
        let noon = sky(day(20_777.0) + (6.0 + 9.55 / 60.0) * 3600.0).sun;
        assert!(noon[0].abs() < 0.01 && noon[2] > 0.0);
        assert!((altitude(noon) - 42.1).abs() < 0.3, "{}", altitude(noon)); // 90 - 28.2 - 19.7
    }

    #[test]
    fn the_moon_is_full_and_new_on_its_dates() {
        let full = sky(day(20_781.0) + 14.9 * 3600.0); // 24 November 2026, 14:53 UTC
        assert!(full.moon_lit > 0.995, "{}", full.moon_lit);
        let new = sky(day(20_796.0) + 0.9 * 3600.0); // 9 December 2026, 00:52 UTC
        assert!(new.moon_lit < 0.005, "{}", new.moon_lit);
        assert!(altitude(full.moon) > 0.0); // a full moon is up in the evening
    }

    #[test]
    fn hours_are_nepals() {
        let noon = at_hour(day(20_777.0), 12.0);
        assert!((hour(noon) - 12.0).abs() < 1e-6);
        assert_eq!(noon, day(20_777.0) + 6.25 * 3600.0);
    }

    #[test]
    fn weather_is_shared_smooth_and_seasonal() {
        let year = day(20_454.0); // 1 January 2026
        let rainy = |from: f64, to: f64| {
            let n = 2_000;
            (0..n).filter(|k| weather(year + DAY * (from + (to - from) * *k as f64 / n as f64)).rain > 0.1).count() as f32 / n as f32
        };
        let (monsoon, autumn) = (rainy(180.0, 250.0), rainy(290.0, 350.0));
        assert!((0.3..0.75).contains(&monsoon), "monsoon {monsoon}");
        assert!(autumn < 0.12, "autumn {autumn}");
        let mut last = weather(year);
        for k in 0..20_000 {
            let w = weather(year + 60.0 * k as f64);
            for (a, b) in [(w.cloud, last.cloud), (w.haze, last.haze), (w.rain, last.rain), (w.veil, last.veil), (w.storm, last.storm)] {
                assert!((0.0..=1.0).contains(&a) && (a - b).abs() < 0.16, "{w:?} after {last:?}");
            }
            assert!((w.wet - last.wet).abs() < 0.3); // puddles fill within minutes
            assert!(w.wet >= (w.rain * 3.0).min(1.0) - 1e-4);
            last = w;
        }
    }

    #[test]
    fn the_range_hides_and_comes_back() {
        // Over a week of the monsoon and one of autumn: how much of the daylight the range is hidden, and how often it opens.
        let watch = |from: f64| {
            let veils: Vec<f32> = (0..7 * 72).map(|k| day(from + (k / 72) as f64) + 600.0 * (k % 72) as f64).map(|t| weather(t).veil).collect();
            let hidden = veils.iter().filter(|v| **v > 0.7).count() as f32 / veils.len() as f32;
            (hidden, veils.windows(2).filter(|w| w[0] >= 0.4 && w[1] < 0.4).count())
        };
        let ((monsoon, opens), (autumn, _)) = (watch(20_454.0 + 210.0), watch(20_454.0 + 310.0));
        assert!(monsoon > 0.35 && monsoon < 0.95 && opens >= 5, "monsoon {monsoon}, opens {opens}");
        assert!(autumn < 0.15, "autumn {autumn}");
    }

    #[test]
    fn rain_leaves_washed_air_and_wet_streets() {
        // The first dry moments after a monsoon rain.
        let year = day(20_454.0 + 190.0);
        let t = (0..50_000).map(|k| year + 60.0 * k as f64).find(|t| weather(t - 600.0).rain > 0.1 && weather(*t).rain == 0.0).unwrap();
        let w = weather(t);
        assert!(w.wet > 0.5 && w.haze < 0.4 && w.cloud < 0.85, "{w:?}");
        assert!(weather(t + 4.0 * 3600.0).wet < 1.0);
    }

    #[test]
    fn the_wind_blows_up_the_valley_by_day() {
        let speed = |v: [f32; 2]| v[0].hypot(v[1]);
        let (noon, night) = (wind(0.0, 14.0, &Weather::CLEAR), wind(0.0, 3.0, &Weather::CLEAR));
        assert!(noon.mean[1] < 0.0 && (1.0..6.0).contains(&speed(noon.mean)), "{noon:?}"); // to the north
        assert!(speed(night.mean) < 1.5 && night.mean[1] > 0.0, "{night:?}");
        let squall = (0..60).map(|k| speed(wind(60.0 * k as f64, 15.0, &Weather::RAIN).at(0.0, 0.0, 10.0))).fold(0.0, f32::max);
        assert!((9.0..24.0).contains(&squall), "{squall}");
        // Weaker by the ground than above it, and never a jump from one step to the next.
        assert!(speed(noon.at(500.0, 500.0, 1.5)) < speed(noon.at(500.0, 500.0, 60.0)));
        for k in 0..2_000 {
            let t = 1.795e9 + k as f64 / 60.0;
            let (a, b) = (wind(t, 14.0, &Weather::RAIN).at(9e3, 6e3, 2.0), wind(t + 1.0 / 60.0, 14.0, &Weather::RAIN).at(9e3, 6e3, 2.0));
            assert!(speed([a[0] - b[0], a[1] - b[1]]) < 0.5);
        }
    }

    #[test]
    fn lightning_strikes_in_storms_only() {
        let from = 1.795e9;
        assert!((0..1_000).all(|k| strike(from + 7.0 * k as f64, |_| 0.0).is_none()));
        let (mut seen, mut last) = (Vec::new(), 0);
        for k in 0..36_000 {
            let Some(s) = strike(from + 0.1 * k as f64, |_| 1.0) else { continue };
            assert!((0.0..=40.0).contains(&s.age) && (2_500.0..=14_000.0).contains(&s.at[0].hypot(s.at[1])));
            if s.number != last {
                assert!(s.age < 0.11 || seen.is_empty());
                (last, _) = (s.number, seen.push(0.1 * k as f64));
            }
        }
        assert!((150..350).contains(&seen.len()), "{} in an hour", seen.len());
        assert!(seen.windows(2).all(|w| w[1] - w[0] > 3.9));
    }
}
