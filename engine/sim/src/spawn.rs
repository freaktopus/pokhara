//! Spawning anywhere: where a player put down far away (the map's areas, src/core/areas.ts) stands, and where their
//! scooter parks, given what fits where (off the houses, out of the lake, on the city's ground).

use std::f32::consts::PI;

use crate::people::ENTER;
use crate::shape::P;

/// Rings searched round the asked-for spot, metres: the spot itself, then further and further out.
const RINGS: [f32; 17] = [0.0, 1.0, 2.5, 4.0, 6.0, 9.0, 13.0, 20.0, 30.0, 45.0, 70.0, 100.0, 150.0, 220.0, 320.0, 450.0, 650.0];
/// A scooter parked beside a player on foot stands this far off: out of `ENTER`'s reach (its body is about a metre
/// long), so F at a boat stand takes a boat rather than the scooter.
pub const PARK: f32 = ENTER + 2.0;

/// The spot nearest `at` that `ok` allows, searching rings round it, ahead along `heading` first (radians, 0 north
/// (-z), growing to the left), from `from` metres out; None within 650 m.
pub fn nearest(at: P, heading: f32, from: f32, ok: impl Fn(P) -> bool) -> Option<P> {
    let (right, ahead) = ([heading.cos(), -heading.sin()], [-heading.sin(), -heading.cos()]);
    for d in RINGS.into_iter().filter(|&d| d >= from) {
        for k in [3.0, 0.0, 6.0, 2.0, 4.0, 1.0, 5.0, 9.0, 11.0, 7.0, 10.0, 8.0] {
            let a = k * PI / 6.0; // 3 ahead, 0 right, 6 left, 9 behind
            let (c, s) = (a.cos(), a.sin());
            let p = [at[0] + (right[0] * c + ahead[0] * s) * d, at[1] + (right[1] * c + ahead[1] * s) * d];
            if ok(p) {
                return Some(p);
            }
            if d == 0.0 {
                break; // one point
            }
        }
    }
    None
}

/// Metres of open way a called machine wants before it, and how much of that it gives up to point a radian nearer the
/// way the player faces.
const RUN_UP: f32 = 9.0;
const LOOKS: f32 = 6.0;

/// Where a machine called to a player at `at` facing `heading` stands, and which way: the nearest place beside them,
/// their right first, where it is `clear`, with open way before it (`run(from, heading)` metres). On `good` ground, a
/// road, if there is some near; failing all that, wherever it is clear.
pub fn called(at: P, heading: f32, clear: impl Fn(P) -> bool, good: impl Fn(P) -> bool, run: impl Fn(P, f32) -> f32) -> (P, f32) {
    let (right, ahead) = ([heading.cos(), -heading.sin()], [-heading.sin(), -heading.cos()]);
    let spots = |rings: &'static [f32]| {
        rings.iter().flat_map(move |&d| {
            [0.0, -1.0, 1.0, -2.0, 2.0, 6.0, -3.0, 3.0, -4.0, 4.0, -5.0, 5.0].map(|k: f32| {
                let (s, c) = (k * PI / 6.0).sin_cos(); // 0 is straight right, ±3 ahead and behind
                [at[0] + (right[0] * c + ahead[0] * s) * d, at[1] + (right[1] * c + ahead[1] * s) * d]
            })
        })
    };
    let near: &[f32] = &[2.6, 4.0, 6.0, 9.0, 13.0];
    let far: &[f32] = &[2.6, 4.0, 6.0, 9.0, 13.0, 20.0, 30.0, 45.0, 70.0, 100.0, 150.0, 220.0, 320.0, 450.0, 650.0, 900.0, 1300.0];
    for (rings, picky) in [(near, true), (far, false)] {
        for p in spots(rings).filter(|&p| clear(p) && (!picky || good(p))) {
            let (h, open, _) = [0.0, 1.0, -1.0, 2.0, -2.0, 3.0, -3.0, 4.0, -4.0, 5.0, -5.0, 6.0]
                .map(|k: f32| k * PI / 6.0)
                .map(|off| { let open = run(p, heading + off).min(3.0 * RUN_UP); (heading + off, open, open - LOOKS * off.abs()) })
                .into_iter()
                .reduce(|a, b| if b.2 > a.2 { b } else { a })
                .unwrap_or((heading, 0.0, 0.0));
            if open >= RUN_UP {
                return (p, h);
            }
        }
    }
    (spots(far).find(|&p| clear(p)).unwrap_or(at), heading)
}

/// Where a player put down at `at` stands (`me`) and their scooter parks (`scooter`): riding, both on the nearest
/// spot a scooter fits; on foot, on the nearest spot a person fits, the scooter `PARK` metres or more off, on the
/// right if it can be. Falls back to `at` where nothing fits.
pub fn land(at: P, heading: f32, riding: bool, person: impl Fn(P) -> bool, scooter: impl Fn(P) -> bool) -> (P, P) {
    if riding {
        let s = nearest(at, heading, 0.0, &scooter).unwrap_or(at);
        return (s, s);
    }
    let me = nearest(at, heading, 0.0, &person).unwrap_or(at);
    let s = nearest(me, heading - PI / 2.0, PARK, &scooter).unwrap_or(me); // the right first, not in the view ahead
    (me, s)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A house: the square of side 20 m centred on the origin.
    fn out_of_house(p: P) -> bool {
        p[0].abs() > 10.0 || p[1].abs() > 10.0
    }

    #[test]
    fn a_free_spot_is_kept() {
        assert_eq!(nearest([30.0, 5.0], 0.0, 0.0, out_of_house), Some([30.0, 5.0]));
        assert_eq!(land([30.0, 5.0], 1.0, true, out_of_house, out_of_house), ([30.0, 5.0], [30.0, 5.0]));
    }

    #[test]
    fn a_spot_in_a_house_moves_out_of_it_to_the_nearest_free_one() {
        let p = nearest([8.0, 0.0], 0.0, 0.0, out_of_house).unwrap();
        assert!(out_of_house(p));
        assert!((p[0] - 8.0).hypot(p[1]) <= 4.0, "{p:?} is further than the nearest wall needs"); // the wall is 2 m away
    }

    #[test]
    fn looks_ahead_first() {
        // Free all round: of the first ring, the spot ahead (north, -z, at heading 0) is taken.
        let p = nearest([0.0, 0.0], 0.0, 2.5, |_| true).unwrap();
        assert!((p[0]).abs() < 1e-4 && (p[1] + 2.5).abs() < 1e-4, "{p:?}");
        // Facing west (heading π/2), ahead is -x.
        let p = nearest([0.0, 0.0], PI / 2.0, 2.5, |_| true).unwrap();
        assert!((p[0] + 2.5).abs() < 1e-4 && p[1].abs() < 1e-4, "{p:?}");
    }

    #[test]
    fn on_foot_the_scooter_parks_out_of_reach_but_near() {
        let (me, s) = land([30.0, 0.0], 0.0, false, out_of_house, out_of_house);
        assert_eq!(me, [30.0, 0.0]);
        let d = (s[0] - me[0]).hypot(s[1] - me[1]);
        assert!(d >= PARK && d < 10.0, "scooter {d} m off");
        assert!(out_of_house(s));
        // Reach is to the scooter's body (two 0.38 m circles 0.45 m either side of its middle): still beyond ENTER.
        assert!(d - 0.45 - 0.38 > ENTER);
    }

    #[test]
    fn the_scooter_parks_on_the_right_out_of_the_view_ahead() {
        // Facing north, the right is east (+x); facing west (π/2), it is north (-z).
        let (_, s) = land([0.0, 0.0], 0.0, false, |_| true, |_| true);
        assert!((s[0] - PARK).abs() < 1e-4 && s[1].abs() < 1e-4, "{s:?}");
        let (_, s) = land([0.0, 0.0], PI / 2.0, false, |_| true, |_| true);
        assert!(s[0].abs() < 1e-4 && (s[1] + PARK).abs() < 1e-4, "{s:?}");
        // With the right taken, still not straight ahead while anywhere else is free.
        let (_, s) = land([0.0, 0.0], 0.0, false, |_| true, |p| p[0] < 1.0);
        assert!(s[1] > -1.0 || s[0] < -1.0, "{s:?}");
    }

    #[test]
    fn riding_the_player_is_on_the_scooter() {
        let (me, s) = land([0.0, 0.0], 0.0, true, |_| false, out_of_house);
        assert_eq!(me, s);
        assert!(out_of_house(s));
    }

    #[test]
    fn a_car_called_beside_a_wall_stands_clear_of_it_and_can_drive_off() {
        use crate::collide::Walls;
        use crate::people::reach;
        // A lane 7 m wide running north between two rows of houses, the road down its middle.
        let row = |x: f32| (vec![[x, -60.0], [x + 10.0, -60.0], [x + 10.0, 60.0], [x, 60.0]], 6.0);
        let walls = Walls::new(&[row(-13.5), row(3.5)]);
        let scooter = [(0.45, 0.38), (-0.45, 0.38)];
        for x in [-3.0, -1.0, 1.0, 3.0] {
            for turn in 0..12 {
                let (at, facing) = ([x, 5.0], turn as f32 * PI / 6.0);
                for left in [[x - 0.8, 5.0], [x, 6.5], [0.0, 2.0]] {
                    let clear = |p: P| walls.clear(p, 1.9) && reach(p, left, 0.3, &scooter) > 1.9;
                    let (p, h) = called(at, facing, clear, |p| p[0].abs() < 2.5, |p, h| 27.0 * walls.sight(p, [p[0] - 27.0 * h.sin(), p[1] - 27.0 * h.cos()], 0.0));
                    assert!(clear(p), "{p:?}");
                    let on = [p[0] - 9.0 * h.sin(), p[1] - 9.0 * h.cos()];
                    assert!(walls.sight(p, on, 0.0) == 1.0, "9 m of open way from {p:?} heading {h}");
                    assert!((p[0] - x).hypot(p[1] - 5.0) < 14.0, "and near: {p:?}");
                }
            }
        }
        // Nothing in the way: at the right hand, facing as the player does.
        let (p, h) = called([0.0, 0.0], 0.7, |_| true, |_| true, |_, _| 1e3);
        assert!(h == 0.7 && (p[0] - 2.6 * 0.7f32.cos()).abs() < 1e-4, "{p:?} {h}");
    }

    #[test]
    fn nowhere_free_falls_back_to_the_spot() {
        assert_eq!(nearest([1.0, 2.0], 0.0, 0.0, |_| false), None);
        assert_eq!(land([1.0, 2.0], 0.0, false, |_| false, |_| false), ([1.0, 2.0], [1.0, 2.0]));
    }
}
