//! The chase camera's arm: where the eye sits behind a ride and what it looks at. One arm for everything the player
//! moves by; each says how long and how high it is.
//!
//! The arm is worked out from the ride outward and only its give is eased (how far it trails, which way it looks, how
//! high), so the ride never shakes against the camera however unevenly frames come. It trails a little under power
//! and closes up under the brake, looks into a turn, tips a little with the lean, widens with speed, and is kicked by
//! knocks. The player looks round with the mouse or a finger (`Ride::look`): on foot the camera is theirs and the walker
//! goes by it (`Arm::gaze`); on a ride it comes back behind once they leave it alone. `calm` (a player who asked for less motion) keeps the following and drops the tipping, widening and kicks.

use std::f32::consts::{PI, TAU};

use crate::collide::Walls;
use crate::motor::ease;
use crate::people::Parked;

/// What it follows, as this frame shows it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ride {
    pub at: [f32; 3],
    /// Radians, 0 north, growing to the left; how steeply its path climbs; how far it leans, positive to the left.
    pub heading: f32,
    pub climb: f32,
    pub lean: f32,
    /// Metres a second along the heading.
    pub speed: f32,
    /// How far behind and above it the eye sits at rest, metres.
    pub back: f32,
    pub up: f32,
    /// Seconds of its turn to look ahead: 0 for feet, which turn on the spot.
    pub ahead: f32,
    /// How far the player turned the view this frame, radians: to the left, and to see from higher up.
    pub look: [f32; 2],
    /// On foot: the view stays where the player left it, however the ride turns under it.
    pub free: bool,
}

/// Where to put the camera: the eye, the point it looks at, its tip to the left and how much wider than at rest it
/// sees, radians.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shot {
    pub eye: [f32; 3],
    pub at: [f32; 3],
    pub roll: f32,
    pub wide: f32,
}

/// How fast the arm swings round after the ride, follows it up and down, and takes up its trailing, 1/s.
const SWING: f32 = 5.5;
const RISE: f32 = 7.0;
const TRAIL: f32 = 4.2;
/// Metres further back for each metre a second, up to `FULL` metres a second, where it also sees `WIDE` more.
const STRETCH: f32 = 0.09;
const FULL: f32 = 22.0;
const WIDE: f32 = 0.13;
/// The highest the eye sits against a house wall, metres: its shop signs and balconies start above.
const UNDER: f32 = 2.7;
/// The share of the ride's lean the camera takes.
const TIP: f32 = 0.13;
/// The furthest it looks into a turn, radians.
const INTO: f32 = 0.26;
/// A knock's kick: how fast it rings and how fast it dies away, 1/s.
const RING: f32 = 19.0;
const DIES: f32 = 8.5;
/// How far it keeps from the ground and from walls, metres.
const OFF_GROUND: f32 = 1.5;
const OFF_WALLS: f32 = 0.45;
/// The furthest it steps aside for a parked machine, metres, and how much it then rises for each of them.
const ASIDE: f32 = 1.3;
const OVER: f32 = 0.35;
/// The highest it climbs over the player to look down a bank, metres.
const HIGHEST: f32 = 9.0;
/// How far the player can tip the view, radians: to look up at the mountains, and down from overhead.
const TIPS: (f32, f32) = (-0.7, 1.0);
/// How low the eye comes over the ground to look up, metres.
const LOW: f32 = 0.45;
/// How long after the player last looked round the view goes back behind them, seconds, on foot and on a ride; how fast,
/// 1/s; and from what speed, m/s.
const LEFT_ALONE: (f32, f32) = (1.2, 1.8);
const BACK_BEHIND: (f32, f32) = (1.3, 2.4);
const GOING: (f32, f32) = (0.5, 3.0);
/// Put down further off than this, metres, it starts afresh.
const AFRESH: f32 = 40.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct Arm {
    started: bool,
    was: Ride,
    vehicle: u8,
    /// The way it looks, less the ride's heading; the ride's turn, eased, rad/s.
    off: f32,
    turn: f32,
    /// The ride's height as the arm follows it, less its real one.
    sunk: f32,
    climb: f32,
    /// How far the player has turned the view round the ride and tipped it, and seconds since they last did.
    round: f32,
    tilt: f32,
    since: f32,
    /// How far it trails, metres, and its own speed.
    trail: f32,
    own: f32,
    back: f32,
    up: f32,
    roll: f32,
    wide: f32,
    /// What is left of a jump from one ride to the next, metres.
    slip: [f32; 3],
    /// A knock's kick forward and up, metres, and how fast each moves.
    kick: [[f32; 2]; 2],
    /// The share of the arm that walls leave (`Arm::blocked`).
    room: f32,
    /// How far it has stepped to its right, past a machine parked in its view.
    aside: f32,
}

fn turned(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

impl Arm {
    /// The way the camera looks, radians, as headings go.
    pub fn gaze(&self) -> f32 {
        self.was.heading + self.off + self.round
    }

    /// How far the player has turned the view to the left and tipped it, radians: for a ride with a camera of its own.
    pub fn looked(&self) -> [f32; 2] {
        [self.round, self.tilt]
    }

    /// A knock: `forward` metres a second of speed lost, `up` metres a second of bump.
    pub fn knock(&mut self, forward: f32, up: f32) {
        self.kick[0][1] += 0.55 * forward.min(9.0);
        self.kick[1][1] += 0.45 * up.min(4.0) + 0.12 * forward.min(9.0);
    }

    /// One frame of `dt` seconds following `r`, in vehicle number `vehicle`.
    pub fn follow(&mut self, r: Ride, vehicle: u8, calm: bool, dt: f32) {
        let dt = dt.clamp(1e-4, 0.1);
        let moved = [0, 1, 2].map(|k| r.at[k] - self.was.at[k]);
        let far = moved.iter().map(|d| d * d).sum::<f32>().sqrt();
        if !self.started || far > AFRESH {
            *self = Self { started: true, was: r, vehicle, back: r.back, up: r.up, own: r.speed, climb: r.climb, room: 1.0, since: 9.0, ..Default::default() };
        } else if vehicle != self.vehicle {
            // Off one ride and on to another: glide across to it, and round to the way it faces.
            self.slip = [0, 1, 2].map(|k| self.slip[k] - moved[k]);
            self.off += turned(self.was.heading - r.heading) + std::mem::take(&mut self.round);
            (self.vehicle, self.own, self.trail, self.was) = (vehicle, r.speed, 0.0, r);
        }
        let toward = |x: &mut f32, to: f32, rate: f32| *x += (to - *x) * ease(dt, rate);
        // What moves on steadily leaves the arm a steady way behind, whatever the frame: the exact answer to a ramp.
        let ramp = |x: &mut f32, moved: f32, to: f32, rate: f32| {
            let rest = to - moved / dt / rate;
            *x = rest + (*x - rest) * (-rate * dt).exp();
        };
        let spun = turned(r.heading - self.was.heading);
        toward(&mut self.turn, spun / dt, 7.0);
        self.since = if r.look == [0.0; 2] { self.since + dt } else { 0.0 };
        self.tilt = (self.tilt + r.look[1]).clamp(TIPS.0, TIPS.1);
        if r.free {
            self.off += r.look[0] - spun;
            if self.since > LEFT_ALONE.0 {
                // Round behind them in their own time: not at all while they walk toward the camera.
                self.off -= self.off.sin() * (r.speed.abs() / 2.0).min(1.0) * ease(dt, if r.speed.abs() > GOING.0 { BACK_BEHIND.0 } else { 0.0 });
            }
        } else {
            ramp(&mut self.off, spun, (self.turn * r.ahead).clamp(-INTO, INTO), SWING);
            self.round = turned(self.round + r.look[0]);
            if self.since > LEFT_ALONE.1 && r.speed.abs() > GOING.1 {
                toward(&mut self.round, 0.0, BACK_BEHIND.1);
                toward(&mut self.tilt, 0.0, BACK_BEHIND.1);
            }
        }
        self.off = turned(self.off);
        ramp(&mut self.sunk, r.at[1] - self.was.at[1], 0.0, RISE);
        self.sunk = self.sunk.clamp(-2.0, 2.0);
        toward(&mut self.climb, r.climb, 3.0);
        // A weight on a spring pulled along: it hangs back while the ride gains speed and swings in when it brakes.
        self.trail = (self.trail + (r.speed - self.own) * dt).clamp(-0.9, 1.2);
        self.own += (TRAIL * TRAIL * self.trail + 2.0 * TRAIL * (r.speed - self.own)) * dt;
        toward(&mut self.back, r.back, 4.5);
        toward(&mut self.up, r.up, 4.5);
        for s in &mut self.slip {
            toward(s, 0.0, 5.0);
        }
        let live = if calm { 0.0 } else { 1.0 };
        toward(&mut self.roll, live * TIP * r.lean, 6.0);
        toward(&mut self.wide, live * WIDE * (r.speed.abs() / FULL).min(1.0).powf(1.4), 2.5);
        for k in &mut self.kick {
            if calm {
                *k = [0.0; 2];
            }
            // Small steps: it rings faster than a slow frame.
            for _ in 0..4 {
                k[1] -= (RING * RING * k[0] + 2.0 * DIES * k[1]) * dt / 4.0;
                k[0] += k[1] * dt / 4.0;
            }
        }
        toward(&mut self.room, 1.0, 2.2);
        self.was = r;
    }

    /// The share of the arm the walls leave free this frame: it shortens at once and lengthens slowly.
    pub fn blocked(&mut self, free: f32) {
        self.room = self.room.min(free.max(0.03));
    }

    /// Steps aside, over the player's shoulder, when one of their own `parked` machines stands between it and them.
    pub fn past(&mut self, parked: &[Parked], dt: f32) {
        let r = &self.was;
        let (sin, cos) = self.gaze().sin_cos();
        let long = self.back * self.room;
        let mut want = 0.0f32;
        for &(at, h, circles) in parked.iter().flatten() {
            for &(along, size) in circles {
                let d = [at[0] - h.sin() * along - r.at[0], at[1] - h.cos() * along - r.at[2]];
                let (behind, right) = (d[0] * sin + d[1] * cos, d[0] * cos - d[1] * sin);
                // Out of the picture's edge, which is as far out as the machine is off.
                let need = size + 0.35 + 0.75 * (long - behind).max(0.0) - right.abs();
                if behind > 0.2 && behind < long + size + 0.5 && need > want.abs() {
                    want = if right > 0.0 { -need } else { need };
                }
            }
        }
        self.aside += (want.clamp(-ASIDE, ASIDE) - self.aside) * ease(dt.clamp(1e-4, 0.1), 5.0);
    }

    /// This frame's shot, its eye outside every house wall and over the `floor`.
    pub fn clear(&mut self, walls: Option<&Walls>, floor: impl Fn(f32, f32) -> f32) -> Shot {
        let from = [self.was.at[0], self.was.at[2]];
        if let Some(w) = walls {
            let eye = self.shot().eye;
            let way = [eye[0] - from[0], eye[2] - from[1]];
            let long = way[0].hypot(way[1]).max(0.1);
            let side = [-way[1] / long * OFF_WALLS, way[0] / long * OFF_WALLS];
            let above = eye[1] - floor(eye[0], eye[2]) - 0.5;
            // Three lines of sight, so a corner is seen coming and never cuts the picture's edge.
            let clear = [0.0, 1.0, -1.0].map(|k| w.sight(from, [eye[0] + side[0] * k, eye[2] + side[1] * k], above)).into_iter().fold(1.0, f32::min);
            if clear < 1.0 {
                self.blocked(clear - OFF_WALLS / long);
            }
        }
        let mut shot = self.shot();
        if let Some(w) = walls.filter(|_| self.room < 1.0 || self.slip != [0.0; 3] || self.aside != 0.0) {
            // What a shorter arm doesn't settle: a step aside or a glide from ride to ride that would cross a wall.
            let way = [shot.eye[0] - from[0], shot.eye[2] - from[1]];
            let long = way[0].hypot(way[1]).max(0.01);
            let free = w.sight(from, [from[0] + way[0] * (1.0 + 0.3 / long), from[1] + way[1] * (1.0 + 0.3 / long)], (shot.eye[1] - floor(shot.eye[0], shot.eye[2]) - 0.5).min(UNDER));
            if free < 1.0 {
                let keep = (free * (1.0 + 0.3 / long) - 0.3 / long).clamp(0.0, 1.0);
                (shot.eye[0], shot.eye[2]) = (from[0] + way[0] * keep, from[1] + way[1] * keep);
            }
            // And not brushing along one, unless the gap is too narrow for that.
            let off = w.push([shot.eye[0], shot.eye[2]], 0.3, 0.0);
            let eased = [shot.eye[0] + off[0], shot.eye[2] + off[1]];
            if off != [0.0; 2] && w.sight(from, eased, 0.0) == 1.0 {
                (shot.eye[0], shot.eye[2]) = (eased[0], eased[1]);
            }
        }
        let up = (-self.tilt / 0.3).clamp(0.0, 1.0);
        let raised = floor(shot.eye[0], shot.eye[2]) + OFF_GROUND + (LOW - OFF_GROUND) * up - shot.eye[1];
        if raised > 0.0 {
            shot.eye[1] += raised;
            shot.at[1] += raised * up; // still looking up as far as it was
        }
        // Down a bank it looks over the edge behind the player instead of into it.
        let head = self.was.at[1] + 0.45 * self.up;
        for t in [0.25, 0.5, 0.75] {
            let edge = floor(from[0] + (shot.eye[0] - from[0]) * t, from[1] + (shot.eye[2] - from[1]) * t) + 0.3;
            if edge > head {
                shot.eye[1] = shot.eye[1].max((head + (edge - head) / t).min(self.was.at[1] + HIGHEST));
            }
        }
        shot
    }

    pub fn shot(&self) -> Shot {
        let r = &self.was;
        let gaze = self.gaze();
        let long = self.back + STRETCH * r.speed.clamp(0.0, FULL) + self.trail;
        let [forward, up] = [self.kick[0][0], self.kick[1][0]];
        let (sin, cos) = gaze.sin_cos();
        let (rise, level) = self.climb.sin_cos();
        let base = [r.at[0] + self.slip[0], r.at[1] + self.slip[1] + self.sunk, r.at[2] + self.slip[2]];
        // Tipped about a point at the player's shoulders, so they stay in the picture.
        let (dip, flat) = self.tilt.sin_cos();
        let pivot = 0.65 * self.up;
        let along = |d: f32, h: f32| {
            let (d, h) = (d * flat + (h - pivot) * dip, pivot + (h - pivot) * flat - d * dip);
            [base[0] - sin * level * d, base[1] + rise * d + h, base[2] - cos * level * d]
        };
        // Held short by a wall it climbs to look over the player's head, but stays under the balcony on that wall.
        let up_short = self.up + ((1.35 * self.up).min(UNDER) - self.up) * (1.0 - self.room);
        // Stepped aside it still looks the same way, so the machine leaves the picture; the player moves off its middle.
        let step = |[x, y, z]: [f32; 3], d: f32| [x + cos * d, y, z - sin * d];
        let eye = along(forward - long * self.room, up_short + OVER * self.aside.abs() + up);
        let at = along(self.back * 0.65 + forward * 0.5, self.up * 0.45 + up * 0.6);
        Shot { eye: step(eye, self.aside), at: step(at, 0.6 * self.aside), roll: self.roll * self.round.cos(), wide: self.wide }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: Ride = Ride { at: [0.0; 3], heading: 0.0, climb: 0.0, lean: 0.0, speed: 0.0, back: 6.0, up: 2.6, ahead: 0.28, look: [0.0; 2], free: false };

    /// Rides north at `speed` m/s for `seconds`, in frames of the given lengths, over and over.
    fn ride(a: &mut Arm, r: &mut Ride, turn: f32, seconds: f32, frames: &[f32]) {
        let mut t = 0.0;
        for dt in frames.iter().cycle() {
            r.heading += turn * dt;
            r.at[0] -= r.heading.sin() * r.speed * dt;
            r.at[2] -= r.heading.cos() * r.speed * dt;
            a.follow(*r, 0, false, *dt);
            t += dt;
            if t > seconds {
                break;
            }
        }
    }

    fn behind(a: &Arm, r: &Ride) -> f32 {
        let s = a.shot();
        (s.eye[0] - r.at[0]).hypot(s.eye[2] - r.at[2])
    }

    #[test]
    fn it_sits_behind_and_above_and_stays_put_at_rest() {
        let (mut a, mut r) = (Arm::default(), R);
        ride(&mut a, &mut r, 0.0, 2.0, &[1.0 / 60.0]);
        let s = a.shot();
        assert!((s.eye[2] - 6.0).abs() < 1e-3 && (s.eye[1] - 2.6).abs() < 1e-3 && s.eye[0].abs() < 1e-3, "{s:?}");
        assert!(s.at[2] < 0.0 && s.roll == 0.0 && s.wide < 1e-6);
    }

    #[test]
    fn uneven_frames_never_shake_the_ride_against_it() {
        let (mut a, mut r) = (Arm::default(), Ride { speed: 16.0, ..R });
        let uneven = [0.012, 0.031, 0.017, 0.024, 0.015, 0.040];
        ride(&mut a, &mut r, 0.6, 4.0, &uneven);
        let (mut lo, mut hi) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
        for k in 0..60 {
            ride(&mut a, &mut r, 0.6, 0.0, &uneven[k % 6..k % 6 + 1]);
            let (d, off) = (behind(&a, &r), a.off);
            (lo, hi) = ((lo.0.min(d), lo.1.min(off)), (hi.0.max(d), hi.1.max(off)));
        }
        assert!(hi.0 - lo.0 < 0.01 && hi.1 - lo.1 < 0.002, "{lo:?} to {hi:?}");
    }

    #[test]
    fn it_trails_under_power_closes_up_under_the_brake_and_looks_into_a_turn() {
        let steady = |v: f32| {
            let (mut a, mut r) = (Arm::default(), Ride { speed: v, ..R });
            ride(&mut a, &mut r, 0.0, 4.0, &[1.0 / 60.0]);
            (a, r)
        };
        let (mut a, mut r) = steady(8.0);
        let even = behind(&a, &r);
        for _ in 0..40 {
            r.speed += 4.5 / 60.0;
            ride(&mut a, &mut r, 0.0, 0.0, &[1.0 / 60.0]);
        }
        assert!(behind(&a, &r) > even + 0.35, "{} from {even}", behind(&a, &r));
        let (mut a, mut r) = steady(14.0);
        let even = behind(&a, &r);
        for _ in 0..40 {
            r.speed -= 8.5 / 60.0;
            ride(&mut a, &mut r, 0.0, 0.0, &[1.0 / 60.0]);
        }
        assert!(behind(&a, &r) < even - 0.6, "{} from {even}", behind(&a, &r));
        let (mut a, mut r) = steady(11.0);
        ride(&mut a, &mut r, 0.8, 1.5, &[1.0 / 60.0]);
        assert!(a.off > 0.02 && a.off < 0.2, "into the turn: {}", a.off);
    }

    #[test]
    fn a_knock_kicks_it_for_a_moment_and_not_at_all_when_calm() {
        for calm in [false, true] {
            let (mut a, mut most) = (Arm::default(), 0.0f32);
            a.follow(R, 0, calm, 1.0 / 60.0);
            let rest = a.shot().eye[2];
            a.knock(9.0, 0.0);
            for _ in 0..90 {
                a.follow(R, 0, calm, 1.0 / 60.0);
                most = most.max((a.shot().eye[2] - rest).abs());
            }
            assert!(if calm { most == 0.0 } else { most > 0.05 && most < 0.3 }, "{most} m, calm {calm}");
            assert!((a.shot().eye[2] - rest).abs() < 1e-3, "and settles");
        }
    }

    #[test]
    fn on_foot_the_view_is_the_players_and_comes_round_behind_only_when_left_alone() {
        let (mut a, dt) = (Arm::default(), 1.0 / 60.0);
        let mut r = Ride { back: 3.4, up: 1.9, ahead: 0.0, free: true, ..R };
        a.follow(r, 3, false, dt);
        a.follow(Ride { look: [1.5, 0.3], ..r }, 3, false, dt);
        for _ in 0..600 {
            a.follow(r, 3, false, dt);
        }
        assert!((a.gaze() - 1.5).abs() < 1e-3, "standing, it stays: {}", a.gaze());
        r.heading = 3.0; // the walker turns on the spot under it
        a.follow(r, 3, false, dt);
        assert!((turned(a.gaze() - 1.5)).abs() < 1e-3, "and never swings with them: {}", a.gaze());
        r.speed = 2.0;
        for _ in 0..600 {
            a.follow(r, 3, false, dt);
        }
        assert!(turned(a.gaze() - 3.0).abs() < 0.05, "walking on, it is behind them again: {}", a.gaze());
    }

    #[test]
    fn on_a_ride_the_player_looks_all_round_and_it_comes_back_as_they_ride_on() {
        let (mut a, dt) = (Arm::default(), 1.0 / 60.0);
        let r = Ride { speed: 8.0, ..R };
        a.follow(r, 0, false, dt);
        a.follow(Ride { look: [PI * 0.9, 0.5], ..r }, 0, false, dt);
        let s = a.shot();
        assert!(s.eye[2] < -4.0 && s.eye[1] > 4.0, "in front of it and higher: {s:?}");
        for _ in 0..300 {
            a.follow(r, 0, false, dt);
        }
        assert!(a.looked().iter().all(|v| v.abs() < 0.01), "{:?}", a.looked());
    }

    #[test]
    fn looking_up_shows_the_mountains_and_keeps_the_eye_off_the_ground() {
        let (mut a, dt) = (Arm::default(), 1.0 / 60.0);
        let r = Ride { back: 3.4, up: 1.9, ahead: 0.0, free: true, ..R };
        a.follow(r, 3, false, dt);
        for (tip, least, most) in [(-9.0, 20.0, 40.0), (9.0, -80.0, -50.0)] {
            a.follow(Ride { look: [0.0, tip], ..r }, 3, false, dt);
            let s = a.clear(None, |_, _| 0.0);
            let up = (s.at[1] - s.eye[1]).atan2((s.at[0] - s.eye[0]).hypot(s.at[2] - s.eye[2])).to_degrees();
            assert!((least..most).contains(&up) && s.eye[1] >= LOW - 1e-3, "{up}° from {s:?}");
        }
    }

    #[test]
    fn walls_shorten_it_at_once_and_it_lengthens_slowly() {
        let (mut a, mut r) = (Arm::default(), R);
        ride(&mut a, &mut r, 0.0, 1.0, &[1.0 / 60.0]);
        a.blocked(0.4);
        assert!((behind(&a, &r) - 2.4).abs() < 0.01, "{}", behind(&a, &r));
        a.follow(r, 0, false, 1.0 / 60.0);
        assert!(behind(&a, &r) < 2.6);
        ride(&mut a, &mut r, 0.0, 3.0, &[1.0 / 60.0]);
        assert!(behind(&a, &r) > 5.9);
    }

    #[test]
    fn it_never_enters_a_house_or_a_parked_machine() {
        // A lane 3 m wide between houses, with a corner and a dead end.
        let house = |a: [f32; 2], b: [f32; 2]| (vec![a, [b[0], a[1]], b, [a[0], b[1]]], 9.0);
        let walls = Walls::new(&[house([-10.0, -30.0], [-1.5, 10.0]), house([1.5, -30.0], [12.0, 2.0]), house([-10.0, 10.0], [30.0, 20.0])]);
        let circles = [(0.45, 0.38), (-0.45, 0.38)];
        for (vehicle, back, up, room) in [(3, 3.4, 1.9, 0.3), (0, 6.0, 2.6, 0.38), (1, 7.5, 3.0, 0.84)] {
            for spot in [[0.0, -10.0], [0.6, 5.0], [-0.6, 9.0], [8.0, 6.0]] {
                let (mut a, dt) = (Arm::default(), 1.0 / 60.0);
                for k in 0..900 {
                    // Turning on the spot with a jerk now and then, a scooter parked close by, getting on and off.
                    let heading = k as f32 * 0.021 + if k % 200 > 150 { 1.5 } else { 0.0 };
                    let off = walls.push(spot, room, 0.0);
                    let at = [spot[0] + off[0] + if k % 300 > 250 { 0.4 } else { 0.0 }, 0.0, spot[1] + off[1]];
                    a.follow(Ride { at, heading, back, up, speed: (k % 90) as f32 / 10.0, ..R }, if k % 400 > 390 { 9 } else { vehicle }, false, dt);
                    let parked = [Some(([at[0] - 0.8, at[2] + 0.9], 0.4, &circles[..]))];
                    a.past(&parked, dt);
                    let eye = a.clear(Some(&walls), |_, _| 0.0).eye;
                    assert!(walls.clear([eye[0], eye[2]], 0.12), "vehicle {vehicle} at {at:?} heading {heading}: {eye:?}");
                    assert!(eye[1] >= 1.5 && eye[1] < 4.5, "over the scooter's mirrors: {eye:?}");
                }
            }
        }
    }

    #[test]
    fn it_looks_over_the_edge_of_a_bank_at_a_ride_down_it() {
        // Level ground 5 m up, falling away to the water north of 0 at 45°.
        let floor = |_: f32, z: f32| (5.0 + z).clamp(0.0, 5.0);
        for z in [0.0, -1.0, -2.0, -3.0, -4.0, -5.0] {
            let mut a = Arm::default();
            let mut r = R;
            r.at = [0.0, floor(0.0, z), z];
            a.follow(r, 0, false, 1.0 / 60.0);
            let e = a.clear(None, floor).eye;
            for k in 1..40 {
                let t = k as f32 / 40.0;
                let sight = r.at[1] + 1.2 + (e[1] - r.at[1] - 1.2) * t;
                assert!(sight > floor(0.0, z + (e[2] - z) * t), "at {z} the bank hides it from {e:?}");
            }
            assert!(e[1] < r.at[1] + 9.1);
        }
    }

    #[test]
    fn a_scooter_parked_behind_the_player_leaves_the_picture() {
        let walk = Ride { back: 3.4, up: 1.9, ahead: 0.0, ..R };
        let circles = [(0.45, 0.38), (-0.45, 0.38)];
        for (x, z) in [(-0.8, 1.2), (0.8, 1.2), (-0.8, 2.2), (0.3, 2.2)] {
            let mut a = Arm::default();
            for _ in 0..120 {
                a.follow(walk, 3, false, 1.0 / 60.0);
                a.past(&[Some(([x, z], 0.0, &circles[..]))], 1.0 / 60.0);
            }
            let s = a.clear(None, |_, _| 0.0);
            // How far off the middle of the picture its handlebar is: half of a wide picture is 43°.
            let (view, bar) = ([s.at[0] - s.eye[0], s.at[2] - s.eye[2]], [x - s.eye[0], z - 0.45 - s.eye[2]]);
            let angle = (view[0] * bar[1] - view[1] * bar[0]).atan2(view[0] * bar[0] + view[1] * bar[1]).abs().to_degrees();
            let me = (view[0] * -s.eye[2] - view[1] * -s.eye[0]).atan2(view[0] * -s.eye[0] + view[1] * -s.eye[2]).abs().to_degrees();
            assert!(angle > 30.0, "scooter at {x} {z}: {angle}° off");
            assert!(me < 24.0, "and the player stays in it: {me}°");
        }
        let mut a = Arm::default();
        a.follow(walk, 3, false, 1.0 / 60.0);
        a.past(&[Some(([6.0, 0.0], 0.0, &circles[..])), None], 1.0 / 60.0);
        assert_eq!(a.aside, 0.0, "one off to the side is no bother");
    }

    #[test]
    fn it_glides_from_one_ride_to_the_next_and_jumps_across_town() {
        let (mut a, mut r) = (Arm::default(), R);
        ride(&mut a, &mut r, 0.0, 1.0, &[1.0 / 60.0]);
        let eye = a.shot().eye;
        a.follow(Ride { at: [1.5, 0.0, 0.0], heading: 1.0, back: 3.4, up: 1.9, ..R }, 3, false, 1.0 / 60.0);
        let s = a.shot().eye;
        assert!((s[0] - eye[0]).hypot(s[2] - eye[2]) < 1.2, "{eye:?} to {s:?}");
        a.follow(Ride { at: [900.0, 0.0, 0.0], ..R }, 3, false, 1.0 / 60.0);
        assert!((a.shot().eye[0] - 900.0).abs() < 0.01);
    }
}
