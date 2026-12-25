//! The rules the server enforces (docs/specs/shared-world.md): names, passwords, poses and scores.

/// The first minigame (S8).
pub const RING_FLIGHT: &str = "ring_flight";
/// Rupees per ring passed, for flying the whole course, and for beating your own best.
pub const PER_RING: i64 = 5;
pub const FULL_COURSE: i64 = 50;
pub const NEW_BEST: i64 = 25;

/// Paragliding from Sarangkot (S12): what the server makes of a flight.
pub const PARAGLIDING: &str = "paragliding";

/// Rupees for a passport stamp the server saw earned: a place, a moment.
pub const PER_PLACE: i64 = 20;
pub const PER_MOMENT: i64 = 30;

/// Words no name may contain, in English and romanised Nepali, matched anywhere inside the name
/// once case, `_` and look-alike digits are folded away. Words that hide inside friendly names
/// (ass in Pasang, shit in Shital, nazi in Nazir, cock in cockpit, rape in grapes, lado in ladoo)
/// are left out on purpose, or only their longer forms are listed.
const BAD_WORDS: &[&str] = &[
    // English
    "fuck", "fuk", "bullshit", "shithead", "shitty", "bitch", "cunt", "dick", "penis", "vagina",
    "pussy", "porn", "sexy", "slut", "whore", "nigger", "nigga", "faggot", "rapist", "bastard",
    "wanker", "twat", "tits", "hitler", "piss", "retard", "dildo", "asshole", "jackass", "milf",
    "horny", "jizz", "kkk",
    // Romanised Nepali (and the Hindi ones heard in Nepal)
    "muji", "chikne", "randi", "beshya", "besya", "harami", "chutiya", "chutiye",
    "bhosdi", "bhosda", "madarchod", "behenchod", "bhenchod", "gandu", "lauda", "lawda",
];

/// 3 to 16 letters, digits or `_`, and nothing rude inside.
pub fn name_ok(name: &str) -> bool {
    (3..=16).contains(&name.len())
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        && !has_bad_word(name)
}

/// 8 or more characters; the upper bound only keeps hashing cheap.
pub fn password_ok(password: &str) -> bool {
    (8..=128).contains(&password.chars().count())
}

pub fn has_bad_word(name: &str) -> bool {
    // A 1 reads as i or l, so try both.
    ['i', 'l'].into_iter().any(|one| {
        let folded: String = name
            .chars()
            .filter(|c| *c != '_')
            .map(|c| match c.to_ascii_lowercase() {
                '0' => 'o',
                '1' => one,
                '3' => 'e',
                '4' => 'a',
                '5' => 's',
                '7' => 't',
                c => c,
            })
            .collect();
        BAD_WORDS.iter().any(|w| folded.contains(w))
    })
}

/// A pose `[x, y, z, h, v, s, e]` from a client, checked and rounded (cm, mrad) for the snapshots,
/// or `None` if anything is out of range. NaN fails every comparison, so only finite numbers pass.
pub fn pose([x, y, z, h, v, s, e]: [f64; 7]) -> Option<[f64; 7]> {
    let ok = x.abs() <= 100_000.0
        && z.abs() <= 100_000.0
        && (-1_000.0..=10_000.0).contains(&y)
        && h.abs() <= 10_000.0
        && s.abs() <= 500.0
        && whole(v, 5.0) // 0 scooter, 1 car, 2 plane, 3 on foot, 4 boat, 5 paraglider
        && whole(e, 4.0); // 0 none, 1 wave, 2 namaste, 3 dance, 4 cheer
    ok.then(|| [cm(x), cm(y), cm(z), (h * 1000.0).round() / 1000.0, v, cm(s), e])
}

fn whole(n: f64, max: f64) -> bool {
    (0.0..=max).contains(&n) && n.fract() == 0.0
}

fn cm(n: f64) -> f64 {
    (n * 100.0).round() / 100.0
}

/// A finished ring flight that passed the plausibility checks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Run {
    pub rings: u32,
    pub time: f64,
    /// Rings in the course, as the client reports it (capped at 40).
    pub total: Option<u32>,
}

/// 0–40 rings in 15–900 s, never more than a ring every 2 s, and never more rings than the course has.
pub fn ring_flight(rings: f64, time: f64, total: Option<f64>) -> Option<Run> {
    if !(whole(rings, 40.0) && (15.0..=900.0).contains(&time) && rings <= time / 2.0) {
        return None;
    }
    let total = match total {
        None => None,
        Some(t) if t >= 1.0 && t.fract() == 0.0 && t >= rings => Some(t.min(40.0) as u32),
        Some(_) => return None,
    };
    Some(Run { rings: rings as u32, time: (time * 1000.0).round() / 1000.0, total })
}

/// A flight's points: up to 100 for landing by the target's middle (2 off for every metre), one for every 10 s in
/// the air and every 10 m over the take-off, at most 60 each. src/core/paraglide.ts `glidePoints` shows the same.
pub fn glide_points(time: f64, gain: f64, dist: f64) -> u32 {
    let part = |v: f64, most: f64| v.floor().clamp(0.0, most) as u32;
    part(100.0 - 2.0 * dist, 100.0) + part(time / 10.0, 60.0) + part(gain / 10.0, 60.0)
}

/// A paragliding flight as the board keeps it, its points as `rings`: 20 s to 4 h in the air, climbing no faster
/// than the best thermal, and never at the target sooner than a wing can come down the 650 m to it.
pub fn glide(time: f64, gain: f64, dist: f64) -> Option<Run> {
    let ok = (20.0..=14_400.0).contains(&time) && (0.0..=2_500.0).contains(&gain) && gain <= time * 5.0 && (0.0..=50_000.0).contains(&dist) && (dist > 50.0 || time >= 80.0);
    ok.then(|| Run { rings: glide_points(time, gain, dist), time: (time * 1000.0).round() / 1000.0, total: None })
}

/// Rupees for a flight: one for every two points, and the bonus for beating your own best points.
pub fn glide_payout(run: &Run, best: Option<(u32, f64)>) -> i64 {
    let new_best = run.rings > 0 && best.is_none_or(|(points, _)| run.rings > points);
    i64::from(run.rings / 2) + if new_best { NEW_BEST } else { 0 }
}

/// Rupees for a run, given the player's previous best `(rings, time)` in this game, if any.
pub fn payout(run: &Run, best: Option<(u32, f64)>) -> i64 {
    let full = run.rings > 0 && run.total == Some(run.rings);
    let new_best = run.rings > 0 && best.is_none_or(|(r, t)| run.rings > r || (run.rings == r && run.time < t));
    PER_RING * i64::from(run.rings) + if full { FULL_COURSE } else { 0 } + if new_best { NEW_BEST } else { 0 }
}

/// Where a passport stamp can be earned (content/passport.json), for checking a claim against the player's pose.
pub struct Stamp {
    /// Middle and radius of the places it can happen at, in ground metres; empty: anywhere.
    pub near: Vec<(f64, f64, f64)>,
    pub vehicle: Option<f64>,
    /// Lowest height above the sea.
    pub above: f64,
    pub rupees: i64,
}

/// Metres a player may have moved on since the pose their claim is checked against.
const SLACK: f64 = 60.0;

impl Stamp {
    /// Whether a player at `pose` (`[x, y, z, h, v, s, e]`) could be earning it.
    pub fn plausible(&self, [x, y, z, _, v, _, _]: [f64; 7]) -> bool {
        self.vehicle.is_none_or(|want| want == v)
            && y >= self.above
            && (self.near.is_empty() || self.near.iter().any(|(px, pz, r)| (px - x).hypot(pz - z) <= r + SLACK))
    }
}

/// How a player has been getting about, from their poses: money for a place needs a ride there, not one pose that
/// says so. An area jump, a sign-in in mid-ride or a stalled network starts the ride again.
#[derive(Clone, Copy)]
pub struct Ride {
    x: f64,
    z: f64,
    at: f64,
    /// Metres the player may have moved unseen.
    reach: f64,
    began: f64,
    metres: f64,
}

/// Faster than anything in the game flies, m/s, and how far a stalled network may let poses run on.
const FASTEST: f64 = 90.0;
const REACH: f64 = 450.0;
const RIDE_S: f64 = 2.0;
const RIDE_M: f64 = 15.0;

impl Ride {
    /// `at` in seconds, on any clock that runs on.
    pub fn start([x, _, z, ..]: [f64; 7], at: f64) -> Self {
        Ride { x, z, at, reach: REACH, began: at, metres: 0.0 }
    }

    pub fn moved(self, pose: [f64; 7], at: f64) -> Self {
        let step = (pose[0] - self.x).hypot(pose[2] - self.z);
        let reach = (self.reach + (at - self.at) * FASTEST).min(REACH) - step;
        if reach < 0.0 {
            return Ride::start(pose, at);
        }
        Ride { x: pose[0], z: pose[2], at, reach, began: self.began, metres: self.metres + step }
    }

    pub fn real(&self) -> bool {
        self.at - self.began >= RIDE_S && self.metres >= RIDE_M
    }
}

/// The page's map projection (src/ui/landing/projection.ts): `[longitude, latitude]` to metres from the ground's
/// north-west corner, x east and z south.
pub fn to_ground([lon, lat]: [f64; 2], corner: [f64; 2]) -> (f64, f64) {
    let per_lon = 111.32 * 28.4f64.to_radians().cos();
    ((lon - corner[0]) * per_lon * 1000.0, (corner[1] - lat) * 110.57 * 1000.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_follow_the_character_rule() {
        for ok in ["Asha", "ram_bahadur", "Sita99", "abc", "a_very_long_name"] {
            assert!(name_ok(ok), "{ok}");
        }
        for bad in ["ab", "a_name_far_too_long", "has space", "dash-ed", "नेपाली", "", "semi;colon"] {
            assert!(!name_ok(bad), "{bad}");
        }
    }

    #[test]
    fn the_filter_catches_hidden_and_disguised_words() {
        for bad in ["fuck", "xXFuCkXx", "f_u_c_k", "bullsh1t", "b1tch", "MUJI123", "pilot_randi", "h1tl3r"] {
            assert!(!name_ok(bad), "{bad}");
        }
        for ok in ["Pasang", "Shital", "Nazir", "Cockpit_Kid", "Classic", "Grapes", "LadooLover", "Machhapuchhre"] {
            assert!(name_ok(ok), "{ok}");
        }
    }

    #[test]
    fn passwords_need_eight_characters() {
        assert!(password_ok("momo-lover"));
        assert!(password_ok("नमस्ते नमस्ते")); // characters, not bytes
        assert!(!password_ok("short"));
        assert!(!password_ok(&"x".repeat(129)));
    }

    #[test]
    fn poses_must_be_sane() {
        let p = pose([12.3456, 800.0, -5.0, 1.23456, 2.0, 55.555, 1.0]).unwrap();
        assert!(pose([0.0, 742.0, 0.0, 0.0, 4.0, 1.2, 0.0]).is_some(), "in a boat");
        assert!(pose([0.0, 1500.0, 0.0, 0.0, 5.0, 10.4, 0.0]).is_some(), "under a paraglider");
        assert_eq!(p, [12.35, 800.0, -5.0, 1.235, 2.0, 55.56, 1.0]);
        for bad in [
            [f64::NAN, 0.0, 0.0, 0.0, 3.0, 0.0, 0.0],
            [f64::INFINITY, 0.0, 0.0, 0.0, 3.0, 0.0, 0.0],
            [1e6, 0.0, 0.0, 0.0, 3.0, 0.0, 0.0],
            [0.0, 0.0, 0.0, 0.0, 6.0, 0.0, 0.0],  // no vehicle 6
            [0.0, 0.0, 0.0, 0.0, 1.5, 0.0, 0.0],  // vehicles are whole numbers
            [0.0, 0.0, 0.0, 0.0, 3.0, 0.0, -1.0], // no negative emote
            [0.0, 0.0, 0.0, 0.0, 3.0, 9e9, 0.0],
        ] {
            assert_eq!(pose(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn ring_flights_must_be_possible() {
        assert_eq!(ring_flight(20.0, 60.0, Some(20.0)), Some(Run { rings: 20, time: 60.0, total: Some(20) }));
        assert_eq!(ring_flight(0.0, 15.0, None), Some(Run { rings: 0, time: 15.0, total: None }));
        assert_eq!(ring_flight(40.0, 80.0, Some(400.0)).unwrap().total, Some(40)); // total capped
        assert_eq!(ring_flight(30.0, 20.0, None), None); // more rings than seconds/2
        assert_eq!(ring_flight(41.0, 900.0, None), None);
        assert_eq!(ring_flight(-1.0, 60.0, None), None);
        assert_eq!(ring_flight(2.5, 60.0, None), None);
        assert_eq!(ring_flight(5.0, 14.9, None), None);
        assert_eq!(ring_flight(5.0, 901.0, None), None);
        assert_eq!(ring_flight(5.0, f64::NAN, None), None);
        assert_eq!(ring_flight(10.0, 60.0, Some(8.0)), None); // more rings than the course has
        assert_eq!(ring_flight(5.0, 60.0, Some(0.0)), None);
    }

    #[test]
    fn flights_must_be_possible_and_score_landing_time_and_height() {
        assert_eq!(glide_points(612.0, 134.0, 3.4), 93 + 60 + 13); // the page's test has the same flight
        assert_eq!(glide(612.0, 134.0, 3.4), Some(Run { rings: 166, time: 612.0, total: None }));
        assert_eq!(glide_points(95.0, 0.0, 4_000.0), 9);
        for (time, gain, dist) in [(5.0, 0.0, 900.0), (60.0, 0.0, 2.0), (100.0, 600.0, 900.0), (600.0, 9_000.0, 0.0), (600.0, 10.0, -1.0), (f64::NAN, 0.0, 0.0), (600.0, f64::NAN, 0.0), (600.0, 0.0, f64::INFINITY), (20_000.0, 0.0, 0.0)] {
            assert_eq!(glide(time, gain, dist), None, "{time} s, {gain} m up, {dist} m off");
        }
    }

    #[test]
    fn flights_pay_half_their_points_and_new_bests() {
        let run = Run { rings: 166, time: 612.0, total: None };
        assert_eq!(glide_payout(&run, None), 83 + 25);
        assert_eq!(glide_payout(&run, Some((166, 900.0))), 83, "a tie is no new best");
        assert_eq!(glide_payout(&run, Some((120, 300.0))), 83 + 25);
        assert_eq!(glide_payout(&Run { rings: 0, ..run }, None), 0);
    }

    #[test]
    fn a_ride_is_moving_there_and_not_turning_up() {
        let p = |x: f64| [x, 800.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        let ride = |from: Ride, x: f64, at: f64| (1..=30).fold(from, |r, k| r.moved(p(x + f64::from(k)), at + 0.1 * f64::from(k)));
        let mut r = Ride::start(p(0.0), 0.0);
        assert!(!r.real());
        r = ride(r, 0.0, 0.0);
        assert!(r.real(), "ten metres a second for three seconds");
        r = r.moved(p(5000.0), 3.1);
        assert!(!r.real(), "across town in a tenth of a second");
        assert!(!r.moved(p(5000.0), 60.0).real(), "waiting there is no ride");
        r = ride(r, 5000.0, 3.1);
        assert!(r.real(), "but riding on from a jump is");
        assert!(r.moved(p(5230.0), 9.1).real(), "three quiet seconds of network in a plane");
        let hops = (1..=100).fold(Ride::start(p(0.0), 0.0), |r, k| r.moved(p(50.0 * f64::from(k)), 0.05 * f64::from(k)));
        assert!(!hops.real(), "a kilometre a second in small steps");
    }

    #[test]
    fn stamps_need_a_pose_that_could_earn_them() {
        let kahun = Stamp { near: vec![(1000.0, 2000.0, 60.0)], vehicle: None, above: f64::MIN, rupees: PER_PLACE };
        assert!(kahun.plausible([1050.0, 1400.0, 2000.0, 0.0, 0.0, 9.0, 0.0]));
        assert!(kahun.plausible([1115.0, 1400.0, 2000.0, 0.0, 3.0, 0.0, 0.0]), "a moment late");
        assert!(!kahun.plausible([1200.0, 1400.0, 2000.0, 0.0, 0.0, 9.0, 0.0]), "across the hill");
        let minute = Stamp { near: vec![], vehicle: Some(3.0), above: 1000.0, rupees: PER_MOMENT };
        assert!(minute.plausible([0.0, 1100.0, 0.0, 0.0, 3.0, 0.0, 0.0]));
        assert!(!minute.plausible([0.0, 800.0, 0.0, 0.0, 3.0, 0.0, 0.0]), "down in the valley");
        assert!(!minute.plausible([0.0, 1100.0, 0.0, 0.0, 0.0, 0.0, 0.0]), "on the scooter");
    }

    #[test]
    fn payout_pays_rings_full_courses_and_new_bests() {
        let run = |rings, time, total| Run { rings, time, total };
        assert_eq!(payout(&run(20, 60.0, Some(20)), None), 100 + 50 + 25);
        assert_eq!(payout(&run(20, 60.0, Some(25)), Some((20, 50.0))), 100); // not full, not faster
        assert_eq!(payout(&run(20, 45.0, None), Some((20, 50.0))), 100 + 25); // faster
        assert_eq!(payout(&run(21, 90.0, None), Some((20, 50.0))), 105 + 25); // more rings
        assert_eq!(payout(&run(0, 30.0, Some(10)), None), 0); // nothing for nothing
    }
}
