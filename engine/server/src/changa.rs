//! Changa's rules (docs/specs/place-games.md), the same flight as src/core/games/changa/rules.ts: a finished round is
//! flown again from the player's record of where the hand was, and pays for the kites that flight cuts. Every sum is in
//! the same order there, and only + - * / and sqrt are used, so both come to the same bits (tests/changa-flights.json).

use std::time::{Duration, Instant};

use serde_json::{Value, json};

/// The game's name in messages and scores.
pub const CHANGA: &str = "changa";
/// The most a player earns at it in a day, however much they play.
pub const DAY: i64 = 100;
/// A round's record can't come sooner than the round lasts (75 s, less a little for the road).
pub const LASTS: Duration = Duration::from_secs(73);

const PER_CUT: u32 = 2;
const MOST: u32 = 30;
const HOLD: usize = 3;
const READS: usize = 1500;
const STEPS: f64 = 64.0;
const DT: f64 = 1.0 / 60.0;
const WIDE: f64 = 34.0;
const LOW: f64 = 3.0;
const HIGH: f64 = 31.0;
const HANDS: (f64, f64) = (-9.0, -14.0);
/// Where the neighbours stand, when their first kites go up, and how much of its line is worn when it does.
const NEIGHBOURS: [(f64, u32, f64); 4] = [(22.0, 0, 0.35), (-31.0, 420, 0.1), (33.0, 900, 0.0), (-24.0, 1560, 0.0)];

#[derive(Clone, Copy, Default)]
struct Kite {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    gx: f64,
    gy: f64,
    hx: f64,
    hy: f64,
    wear: f64,
    out: u32,
    turn: u32,
    hunts: bool,
    pace: f64,
}

impl Kite {
    fn new(hx: f64, hy: f64) -> Self {
        Kite { x: hx, y: LOW, hx, hy, pace: 3.0, ..Default::default() }
    }

    fn fly(&mut self, pull: f64, drag: f64, reach: f64, wind: f64) {
        let (mut dx, mut dy) = (self.gx - self.x, self.gy - self.y);
        let d = (dx * dx + dy * dy).sqrt();
        if d > reach {
            dx = (dx * reach) / d;
            dy = (dy * reach) / d;
        }
        self.vx += (dx * pull - self.vx * drag + wind) * DT;
        self.vy += (dy * pull - self.vy * drag) * DT;
        self.x += self.vx * DT;
        self.y += self.vy * DT;
    }

    fn speed(&self) -> f64 {
        (self.vx * self.vx + self.vy * self.vy).sqrt()
    }
}

fn turn(a: (f64, f64), b: (f64, f64), c: (f64, f64)) -> bool {
    (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0) > 0.0
}

fn cross(a: &Kite, b: &Kite) -> bool {
    let (ah, ak, bh, bk) = ((a.hx, a.hy), (a.x, a.y), (b.hx, b.hy), (b.x, b.y));
    turn(ah, ak, bh) != turn(ah, ak, bk) && turn(bh, bk, ah) != turn(bh, bk, ak)
}

struct Flight {
    tick: u32,
    seed: u32,
    wind: f64,
    gust: f64,
    me: Kite,
    them: [Kite; 4],
    cuts: u32,
    losses: u32,
}

impl Flight {
    fn new(seed: u32) -> Self {
        let mut me = Kite::new(HANDS.0, HANDS.1);
        (me.x, me.y) = (2.0, 13.0);
        let mut them = NEIGHBOURS.map(|(hx, out, wear)| Kite { out, wear, ..Kite::new(hx, -2.0) });
        them[0] = Kite { x: 14.0, y: 21.0, gx: 12.0, gy: 21.0, turn: 150, ..them[0] };
        Flight { tick: 0, seed: seed.max(1), wind: 0.0, gust: 0.0, me, them, cuts: 0, losses: 0 }
    }

    /// Another player's line has parted the player's own.
    fn part(&mut self) {
        if self.me.out == 0 {
            self.losses += 1;
            self.me.out = 120;
        }
    }

    fn chance(&mut self, n: u32) -> u32 {
        let mut s = self.seed;
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        self.seed = s;
        s % n
    }

    fn step(&mut self, hx: f64, hy: f64) {
        if self.tick.is_multiple_of(120) {
            self.gust = f64::from(self.chance(201)) / 100.0 - 1.0;
        }
        self.wind += (self.gust - self.wind) * 0.02;
        if self.me.out > 0 {
            self.me.out -= 1;
            if self.me.out == 0 {
                self.me = Kite { x: 0.0, y: LOW, vx: 0.0, vy: 12.0, wear: 0.0, ..self.me };
            }
        } else {
            self.me.gx = (hx / (STEPS - 1.0)) * 2.0 * WIDE - WIDE;
            self.me.gy = LOW + (hy / (STEPS - 1.0)) * (HIGH - LOW);
            self.me.fly(15.0, 4.4, 12.0, self.wind * 8.0);
        }
        let me = self.me;
        for i in 0..4 {
            let mut k = self.them[i];
            if k.out > 0 {
                k.out -= 1;
                if k.out == 0 {
                    k = Kite { x: k.hx * 0.8, y: LOW, vx: 0.0, vy: 8.0, turn: self.tick, ..k };
                }
                self.them[i] = k;
                continue;
            }
            if self.tick >= k.turn {
                k.hunts = self.chance(100) < (20 + self.cuts * 6).min(75);
                k.gx = f64::from(self.chance(57)) - 28.0;
                k.gy = 8.0 + f64::from(self.chance(21));
                k.pace = (3.0 + f64::from(self.cuts) * 0.35).min(7.0);
                k.turn = self.tick + 90 + self.chance(150);
            }
            if k.hunts && me.out == 0 {
                k.gx = me.x + if k.hx > 0.0 { -7.0 } else { 7.0 };
                k.gy = (me.y + 3.0).min(HIGH);
            }
            k.fly(k.pace, 3.0, 7.0, self.wind * 5.0);
            self.them[i] = k;
        }
        let mut rubbed = false;
        for i in 0..4 {
            let k = self.them[i];
            if k.out > 0 || self.me.out > 0 || !cross(&self.me, &k) {
                continue;
            }
            rubbed = true;
            self.them[i].wear += (0.02 + (self.me.speed().min(22.0) - 5.0).max(0.0) * 0.033) * DT;
            self.me.wear += (0.03 + k.speed().min(24.0) * 0.02) * DT;
            if self.them[i].wear >= 1.0 {
                self.cuts += 1;
                let out = 240 + self.chance(180);
                self.them[i] = Kite { out, wear: 0.0, ..self.them[i] };
            } else if self.me.wear >= 1.0 {
                self.losses += 1;
                self.me.out = 120;
            }
        }
        if !rubbed {
            self.me.wear = (self.me.wear - 0.2 * DT).max(0.0);
        }
        self.tick += 1;
    }
}

fn code(c: u8) -> Option<f64> {
    Some(f64::from(match c {
        b'A'..=b'Z' => c - b'A',
        b'a'..=b'z' => c - b'a' + 26,
        b'0'..=b'9' => c - b'0' + 52,
        b'-' => 62,
        b'_' => 63,
        _ => return None,
    }))
}

/// Flies a finished round again from its record: `(kites cut, own kites lost)`, or `None` if it isn't one. `lost`: the
/// ticks at which another player cut the kite.
pub fn replay(seed: u32, log: &str, lost: &[u32]) -> Option<(u32, u32)> {
    let log = log.as_bytes();
    if log.len() != READS * 2 {
        return None;
    }
    let mut f = Flight::new(seed);
    for hand in log.chunks(2) {
        let (hx, hy) = (code(hand[0])?, code(hand[1])?);
        for _ in 0..HOLD {
            if lost.contains(&f.tick) {
                f.part();
            }
            f.step(hx, hy);
        }
    }
    Some((f.cuts, f.losses))
}

/// Rupees for a round.
pub fn pays(cuts: u32) -> i64 {
    i64::from((cuts * PER_CUT).min(MOST))
}

/// The most kites of players in one sky; the next flyer opens another.
const TOGETHER: usize = 4;
/// A kite not heard of for this long is down, or its player rests.
const DOWN: Duration = Duration::from_millis(1200);
/// A flyer not heard of for this long hears nothing more of the others.
const AWAY: Duration = Duration::from_secs(10);
/// How long a player whose kite was cut needs for another.
const NEXT: Duration = Duration::from_secs(2);

struct Flyer {
    id: i64,
    world: usize,
    sky: u32,
    /// Where the kite is; `None` while there is none up.
    at: Option<(f64, f64)>,
    speed: f64,
    wear: f64,
    heard: Instant,
    cut_at: Option<Instant>,
    won: u32,
    lost: u32,
}

/// The skies players share. Everyone flies their own round against the neighbours and says where their kite is; here
/// the players' lines rub on each other. Each player sees the others from across: mirrored, their hands at the right.
#[derive(Default)]
pub struct Skies {
    list: Vec<Flyer>,
    last: u32,
}

impl Skies {
    /// A round begins, in a sky of this world with room in it.
    pub fn begin(&mut self, id: i64, world: usize, now: Instant) {
        self.end(id);
        let up = |f: &&Flyer| f.world == world && now.duration_since(f.heard) < AWAY;
        let room = self.list.iter().filter(up).map(|f| f.sky).find(|sky| self.list.iter().filter(up).filter(|f| f.sky == *sky).count() < TOGETHER);
        let sky = room.unwrap_or_else(|| {
            self.last += 1;
            self.last
        });
        self.list.push(Flyer { id, world, sky, at: None, speed: 0.0, wear: 0.0, heard: now, cut_at: None, won: 0, lost: 0 });
    }

    /// The round is over, or its player has gone: how many players' kites they cut, and how often they were cut.
    pub fn end(&mut self, id: i64) -> (u32, u32) {
        let Some(i) = self.list.iter().position(|f| f.id == id) else { return (0, 0) };
        let f = self.list.swap_remove(i);
        (f.won, f.lost)
    }

    /// A player's kite is at `x`, `y`, some ten times a second: what the others in that sky must hear.
    pub fn kite(&mut self, id: i64, x: f64, y: f64, now: Instant) -> Vec<(i64, Value)> {
        let mut say = vec![];
        let Some(i) = self.list.iter().position(|f| f.id == id) else { return say };
        if x.abs() > 50.0 || !(0.0..=50.0).contains(&y) || self.list[i].cut_at.is_some_and(|at| now.duration_since(at) < NEXT) {
            return say;
        }
        let f = &mut self.list[i];
        let gap = now.duration_since(f.heard).as_secs_f64();
        // Reports bunch up on the road: a speed is over 50 ms at least, and eased.
        let fresh = f.at.filter(|_| gap < 0.5).map_or(0.0, |(px, py)| (x - px).hypot(y - py) / gap.max(0.05));
        f.speed = (f.speed + fresh.min(24.0)) / 2.0;
        (f.at, f.heard) = (Some((x, y)), now);
        let (dt, speed, sky) = (gap.min(0.2), f.speed, f.sky);
        let mine = Kite { x, y, ..Kite::new(HANDS.0, HANDS.1) };
        let mut rubbed = false;
        for j in 0..self.list.len() {
            let k = &mut self.list[j];
            let Some((kx, ky)) = k.at.filter(|_| j != i && k.sky == sky && now.duration_since(k.heard) < DOWN) else { continue };
            if !cross(&mine, &Kite { x: -kx, y: ky, ..Kite::new(-HANDS.0, HANDS.1) }) {
                continue;
            }
            rubbed = true;
            k.wear += (0.03 + speed * 0.02) * dt;
            if k.wear < 1.0 {
                continue;
            }
            (k.wear, k.at, k.cut_at) = (0.0, None, Some(now));
            k.lost += 1;
            let cut = json!({ "t": "cut", "id": k.id, "by": id });
            self.list[i].won += 1;
            say.extend(self.list.iter().filter(|f| f.sky == sky).map(|f| (f.id, cut.clone())));
        }
        if !rubbed {
            self.list[i].wear = (self.list[i].wear - 0.2 * dt).max(0.0);
        }
        let wear = self.list[i].wear;
        say.extend(self.list.iter().filter(|f| f.id != id && f.sky == sky && now.duration_since(f.heard) < AWAY).map(|f| (f.id, json!({ "t": "kite", "id": id, "x": x, "y": y, "wear": wear, "mine": f.wear }))));
        say
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two players in a sky for `seconds`: the first saws up and down across the other's line, who holds still.
    fn duel(skies: &mut Skies, start: Instant, seconds: u64) -> Vec<(i64, Value)> {
        let mut heard = vec![];
        for k in 0..seconds * 10 {
            let now = start + Duration::from_millis(k * 100);
            heard.extend(skies.kite(1, 12.0, if k % 10 < 5 { 10.0 + (k % 10) as f64 * 2.0 } else { 28.0 - (k % 10) as f64 * 2.0 }, now));
            heard.extend(skies.kite(2, 12.0, 14.0, now + Duration::from_millis(50)));
        }
        heard
    }

    #[test]
    fn the_faster_of_two_players_cuts_the_other() {
        let (mut skies, now) = (Skies::default(), Instant::now());
        for (id, world) in [(1, 0), (2, 0), (3, 1)] {
            skies.begin(id, world, now);
        }
        let heard = duel(&mut skies, now, 8);
        let cut = json!({ "t": "cut", "id": 2, "by": 1 });
        assert!(heard.contains(&(1, cut.clone())) && heard.contains(&(2, cut)), "both hear it");
        assert!(heard.iter().all(|(to, m)| *to != 3 && m["by"] != 2), "nobody in another world does, and the still one cuts nobody");
        let (won, lost) = skies.end(1);
        assert!(won >= 1 && lost == 0);
        assert_eq!(skies.end(2), (0, won));
        assert_eq!(skies.end(1), (0, 0), "counted once");
    }

    #[test]
    fn a_full_sky_opens_another_and_one_alone_hears_nobody() {
        let (mut skies, now) = (Skies::default(), Instant::now());
        (1..=5).for_each(|id| skies.begin(id, 0, now));
        assert!(skies.kite(5, 0.0, 10.0, now).is_empty(), "the fifth is alone");
        assert_eq!(skies.kite(1, 0.0, 10.0, now).len(), 3);
        assert!(skies.kite(1, 1e9, 10.0, now).is_empty() && skies.kite(9, 0.0, 10.0, now).is_empty());
    }

    #[derive(serde::Deserialize)]
    struct Flown {
        seed: u32,
        log: String,
        cuts: u32,
        losses: u32,
        #[serde(default)]
        lost: Vec<u32>,
    }

    #[test]
    fn flies_every_round_as_the_page_did() {
        let flown: Vec<Flown> = serde_json::from_str(include_str!("../tests/changa-flights.json")).unwrap();
        assert!(flown.iter().any(|f| f.cuts > 3) && flown.iter().any(|f| f.losses > 0) && flown.iter().any(|f| !f.lost.is_empty()));
        for f in flown {
            assert_eq!(replay(f.seed, &f.log, &f.lost), Some((f.cuts, f.losses)), "seed {}", f.seed);
        }
    }

    #[test]
    fn a_record_that_is_not_a_round_is_refused() {
        assert_eq!(replay(1, "AA", &[]), None);
        assert_eq!(replay(1, &"A!".repeat(READS), &[]), None);
        assert_eq!(pays(3), 6);
        assert_eq!(pays(400), 30);
    }
}
