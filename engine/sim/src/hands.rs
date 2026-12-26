//! The help a rider's hands give on wheels: with a house wall coming up that this way will not miss, they ease off,
//! brake if they must and turn toward the open side, but never against the way the player steers. Whoever steers clear by themselves never feels it, and at a
//! crawl nothing holds the player back.

use crate::collide::Walls;
use crate::motor::ease;
use crate::scooter::Controls;
use crate::shape::P;

/// The speed they bring it down to by the wall, m/s: slow enough to come round along it.
const SLOW: f32 = 3.0;
/// The furthest ahead they look, seconds, and how far to each side they look for the open one, radians.
const SEES: f32 = 2.8;
const BESIDE: f32 = 0.35;

/// What the hands do of `asked`, at `at` moving at `speed` m/s the way `heading` points and turning at `turn` rad/s,
/// on ground that lets it brake at `brakes` m/s². `help` (0..=1) is how far they have taken over, eased.
#[allow(clippy::too_many_arguments)]
pub fn wary(asked: Controls, help: &mut f32, walls: &Walls, at: P, heading: f32, speed: f32, turn: f32, brakes: f32, dt: f32) -> Controls {
    // As far as it takes to brake, at half of what the brakes can do.
    let reach = (1.4 * speed * speed / brakes + 3.0).min(speed * SEES);
    let to = |from: P, h: f32, d: f32| [from[0] - h.sin() * d, from[1] - h.cos() * d];
    // Along the bend it is in or the one the player asks for, whichever is clearer, each as two straight halves.
    let bend = |turn: f32| (turn * reach / speed.max(1.0)).clamp(-1.4, 1.4);
    let along = |bend: f32| {
        let mid = to(at, heading + bend * 0.25, reach * 0.5);
        let near = walls.sight(at, mid, 0.0);
        if near < 1.0 { 0.5 * near } else { 0.5 + 0.5 * walls.sight(mid, to(mid, heading + bend * 0.75, reach * 0.5), 0.0) }
    };
    let bend = [bend(turn), bend(asked.steer * brakes / speed.max(1.0))];
    let clear = if speed > SLOW { along(bend[0]).max(along(bend[1])) } else { 1.0 };
    let bend = bend[0];
    *help += (if clear < 1.0 { 1.0 } else { 0.0 } - *help) * ease(dt, 12.0);
    if clear >= 1.0 {
        return asked;
    }
    let open = |off: f32| walls.sight(at, to(at, heading + bend * 0.5 + off, reach), 0.0);
    let side = open(BESIDE) - open(-BESIDE);
    let away = if side.abs() > 0.02 && side * asked.steer >= 0.0 { side.signum() } else { asked.steer };
    let need = (speed * speed - SLOW * SLOW) / (2.0 * (clear * reach - 1.5).max(0.1)) / brakes; // the share of the brakes it takes
    Controls {
        throttle: asked.throttle * (1.0 - *help * (need * 3.0).min(1.0)),
        brake: asked.brake.max(*help * ((need - 0.35) * 2.0).clamp(0.0, 1.0)),
        steer: (asked.steer + away * *help * (need * 2.0).min(1.2)).clamp(-1.0, 1.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::car::Car;
    use crate::scooter::Scooter;
    use crate::surface::{Surface, Under};
    use crate::terrain::Heightfield;

    const DT: f32 = 1.0 / crate::TICK_HZ as f32;
    const GO: Controls = Controls { throttle: 1.0, brake: 0.0, steer: 0.0 };

    /// The middle of a winding street running north, as metres east of 2000, and houses along both sides of it 7 m out.
    fn middle(north: f32) -> f32 {
        14.0 * (north / 55.0).sin()
    }

    fn street() -> Walls {
        let houses = (-4..160).flat_map(|k| {
            [-1.0f32, 1.0].map(|side| {
                let (a, b) = (k as f32 * 9.0, k as f32 * 9.0 + 8.0);
                let at = |n: f32, out: f32| [2000.0 + middle(n) + side * out, 3000.0 - n];
                (vec![at(a, 7.0), at(b, 7.0), at(b, 16.0), at(a, 16.0)], 6.0)
            })
        });
        Walls::new(&houses.collect::<Vec<_>>())
    }

    struct Told {
        far: f32,
        hits: usize,
        /// Seconds it stood still after setting off.
        stuck: f32,
    }

    /// A beginner on a keyboard for 60 s: full throttle all the way, a key either down or up, seeing the road 0.3 s
    /// late, making up their mind every 0.15 s and pressing the wrong key now and then.
    fn beginner(seed: u64, car: bool, wet: f32, help: bool, walls: &Walls) -> Told {
        let ground = Heightfield::new(4, 4, 4000.0, 4000.0, vec![800.0; 16]);
        let s = Surface::Asphalt;
        let road = |_: P| Under { ground: 800.0, above: 0.0, surface: s, grip: s.grip(wet), drag: s.drag(), depth: 0.0 };
        let (mut two, mut four) = (Scooter::new(1998.4, 3000.0, 0.0, &ground), Car::new(1998.4, 3000.0, 0.0, &ground));
        let mut r = seed * 7919 + 1;
        let mut chance = || {
            r = r * 48271 % 2147483647;
            r as f32 / 2147483647.0
        };
        let mut seen: Vec<[f32; 5]> = Vec::new();
        let (mut key, mut wrong, mut eased, mut quiet, mut was) = (0.0f32, 0, 0.0, 9.0f32, 0.0);
        let mut told = Told { far: 0.0, hits: 0, stuck: 0.0 };
        for k in 0..3_600 {
            let (x, z, h, v) = if car { (four.x, four.z, four.heading, four.speed) } else { (two.x, two.z, two.heading, two.speed) };
            let turn = (h - was) / DT;
            was = h;
            seen.push([x, z, h, v, turn]);
            if k % 9 == 0 {
                let [x, z, h, v, turn] = seen[seen.len().saturating_sub(18)];
                let north = 3000.0 - z + (1.1 * v).max(7.0);
                let gone = [2000.0 + middle(north) - 1.6 - x, 3000.0 - north - z];
                let off = (-gone[0]).atan2(-gone[1]) - h - 0.25 * turn;
                key = if off.abs() < 0.12 { 0.0 } else { off.signum() };
                wrong = if wrong == 0 && chance() < 0.02 { 3 } else { (wrong - 1).max(0) };
                key *= if wrong > 0 { -1.0 } else { 1.0 };
            }
            let c = Controls { steer: key, ..GO };
            let c = if help { wary(c, &mut eased, walls, [x, z], h, v, turn, 6.0 * s.grip(wet), DT) } else { c };
            let (mut p, came, went);
            if car {
                four.step(c, 0.0, DT, &road);
                (p, came) = ([four.x, four.z], four.speed);
                if walls.nudge(&mut p, &mut four.heading, &mut four.speed, &[(1.0, 0.84), (-1.0, 0.84)], c.steer, DT) {
                    four.straighten();
                }
                ([four.x, four.z], went) = (p, four.speed);
            } else {
                two.step(c, DT, &road);
                (p, came) = ([two.x, two.z], two.speed);
                if walls.nudge(&mut p, &mut two.heading, &mut two.speed, &[(0.45, 0.38), (-0.45, 0.38)], c.steer, DT) {
                    two.straighten();
                }
                ([two.x, two.z], went) = (p, two.speed);
            }
            quiet += DT;
            if came - went > 0.3 {
                told.hits += (quiet > 0.5) as usize;
                quiet = 0.0;
            }
            told.far += v * DT;
            told.stuck += if k > 120 && v < 0.4 { DT } else { 0.0 };
        }
        told
    }

    #[test]
    fn a_beginner_rides_and_drives_a_street_for_a_minute_without_a_scratch() {
        let walls = street();
        for car in [false, true] {
            let all = |help: bool, wet: f32| (1..=20).map(|seed| beginner(seed, car, wet, help, &walls)).collect::<Vec<_>>();
            let hits = |t: &[Told]| t.iter().map(|t| t.hits).sum::<usize>();
            let (helped, alone, wet) = (all(true, 0.0), all(false, 0.0), all(true, 1.0));
            assert!(hits(&alone) >= if car { 8 } else { 4 }, "the street is no harder than it should be: {} hits alone, car {car}", hits(&alone));
            assert!(hits(&helped) <= 2, "{} hits in 20 rides, car {car}", hits(&helped));
            assert!(hits(&wet) <= 4, "{} hits in 20 wet rides, car {car}", hits(&wet));
            for t in helped.iter().chain(&wet) {
                assert!(t.far > 300.0 && t.stuck < 2.0, "{} m, stood {} s, car {car}", t.far, t.stuck);
            }
        }
    }

    #[test]
    fn the_open_road_and_a_crawl_are_the_players_own() {
        let walls = Walls::new(&[(vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]], 6.0)]);
        let c = Controls { steer: 0.4, ..GO };
        let hands = |at: P, h: f32, v: f32| wary(c, &mut 0.0, &walls, at, h, v, 0.0, 6.0, DT);
        assert_eq!(hands([60.0, 5.0], 0.0, 15.0), c, "nothing ahead");
        assert_eq!(hands([12.0, 20.0], 0.0, 15.0), c, "past the corner of the house");
        assert_eq!(hands([5.0, 13.0], 0.0, 2.0), c, "right up to its wall");
        assert_ne!(hands([5.0, 25.0], 0.0, 15.0), c, "at speed they see it coming");
    }

    #[test]
    fn a_held_key_is_never_steered_against() {
        let walls = street();
        for k in 0..400 {
            let (n, v) = (k as f32 * 3.0, 4.0 + (k % 7) as f32 * 2.0);
            for steer in [-1.0, 1.0] {
                for off in [-0.5, 0.0, 0.5] {
                    let c = wary(Controls { steer, ..GO }, &mut 1.0, &walls, [2000.0 + middle(n), 3000.0 - n], off, v, 0.0, 6.0, DT);
                    assert_eq!(c.steer, steer, "{n} m along at {v} m/s, {off} off");
                }
            }
        }
    }

    #[test]
    fn beside_a_wall_it_turns_as_freely_to_either_side() {
        // Riding on the left, two metres from the houses, then a key held for 0.8 s: toward them, and away.
        let walls = Walls::new(&[(vec![[1980.0, 2000.0], [1990.0, 2000.0], [1990.0, 3100.0], [1980.0, 3100.0]], 6.0)]);
        let ground = Heightfield::new(4, 4, 4000.0, 4000.0, vec![800.0; 16]);
        let road = |_: P| Under { ground: 800.0, above: 0.0, surface: Surface::Asphalt, grip: Surface::Asphalt.grip(0.0), drag: 0.0, depth: 0.0 };
        for from in [3.0, 4.0, 6.0] {
            let turned = [1.0f32, -1.0].map(|steer| {
                let (mut s, mut eased) = (Scooter::new(1990.0 + from, 3000.0, 0.0, &ground), 0.0);
                for k in 0..156 {
                    let c = Controls { steer: if k < 108 { 0.0 } else { steer }, ..GO };
                    let c = wary(c, &mut eased, &walls, [s.x, s.z], s.heading, s.speed, s.turning(), 6.0, DT);
                    s.step(c, DT, &road);
                }
                s.heading.abs().to_degrees()
            });
            assert!(turned.iter().all(|&t| t > 35.0) && turned[0] > 0.8 * turned[1], "{from} m from the wall: {turned:?} degrees, left and right");
        }
    }
}
