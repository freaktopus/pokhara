//! The places' games played together (docs/specs/place-games.md, "Rooms"): who sits where, whose move it is, who won
//! and what it pays. It only decides; lib.rs sends the messages and pays the rupees.

use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::baghchal::{End, Game, Side};

pub const BAGHCHAL: &str = "baghchal";
/// Rupees for a round seen through: won, even, lost.
const PAY: [i64; 3] = [30, 20, 10];
/// The most a player earns at it in a day, however much they play.
pub const DAY: i64 = 200;
/// A round pays once it has been a real one, so nobody hands out wins by the minute.
const REAL: (usize, Duration) = (20, Duration::from_secs(60));
/// A lost connection keeps its seat this long.
const COMING_BACK: Duration = Duration::from_secs(45);
/// A player who doesn't move for this long loses the round.
const TURN: Duration = Duration::from_secs(180);
const WATCHERS: usize = 20;
/// Calling the others again waits this long.
const CALL: Duration = Duration::from_secs(20);

struct Seat {
    id: i64,
    name: String,
    side: Side,
    gone: Option<Instant>,
}

struct Room {
    id: u32,
    world: usize,
    seats: Vec<Seat>,
    watchers: Vec<i64>,
    game: Game,
    /// The last round's result, `[0 goats, 1 tigers, 2 even; 0 played out, 1 someone left, 2 ran out of time]`.
    over: Option<[u8; 2]>,
    began: Instant,
    moved: Instant,
    again: Vec<i64>,
    called: Option<Instant>,
}

#[derive(Default)]
pub struct Rooms {
    list: Vec<Room>,
    last: u32,
}

/// What must happen now: messages to players, rupees to pay, and worlds whose list of rooms changed.
#[derive(Default)]
pub struct Out {
    pub say: Vec<(i64, Value)>,
    pub pay: Vec<(i64, i64)>,
    pub changed: Vec<usize>,
}

fn other(side: Side) -> Side {
    if side == Side::Goat { Side::Tiger } else { Side::Goat }
}

impl Room {
    fn tell(&self, msg: Value, out: &mut Out) {
        out.say.extend(self.seats.iter().filter(|s| s.gone.is_none()).map(|s| s.id).chain(self.watchers.iter().copied()).map(|id| (id, msg.clone())));
    }

    fn state(&self) -> Value {
        let seats: Vec<Value> = self.seats.iter().map(|s| json!({ "id": s.id, "name": s.name, "side": s.side as u8, "here": s.gone.is_none() })).collect();
        json!({ "t": "room", "room": self.id, "game": BAGHCHAL, "seats": seats, "again": self.again, "state": { "log": self.game.log, "over": self.over } })
    }

    fn running(&self) -> bool {
        self.seats.len() == 2 && self.over.is_none()
    }

    fn open(&self) -> bool {
        self.seats.len() == 1 && self.seats[0].gone.is_none()
    }

    fn fresh(&mut self, now: Instant) {
        (self.game, self.over, self.began, self.moved) = (Game::default(), None, now, now);
        self.again.clear();
    }

    /// Ends the round and pays it: nothing to whoever left, or let the time run out.
    fn finish(&mut self, end: End, why: u8, now: Instant, out: &mut Out) {
        let result = [match end { End::Won(side) => side as u8, End::Even => 2 }, why];
        self.over = Some(result);
        self.tell(json!({ "t": "over", "room": self.id, "result": result }), out);
        if self.game.log.len() < REAL.0 || now.duration_since(self.began) < REAL.1 {
            return;
        }
        for s in self.seats.iter().filter(|s| s.gone.is_none()) {
            match end {
                End::Won(side) if side == s.side => out.pay.push((s.id, PAY[0])),
                End::Even => out.pay.push((s.id, PAY[1])),
                End::Won(_) if why == 0 => out.pay.push((s.id, PAY[2])),
                End::Won(_) => {}
            }
        }
    }
}

impl Rooms {
    /// The world's rooms, for anyone who walks up.
    pub fn list(&self, world: usize) -> Value {
        let list: Vec<Value> = self
            .list
            .iter()
            .filter(|r| r.world == world)
            .map(|r| json!({ "room": r.id, "game": BAGHCHAL, "names": r.seats.iter().map(|s| &s.name).collect::<Vec<_>>(), "open": r.open() }))
            .collect();
        json!({ "t": "rooms", "list": list })
    }

    /// Takes a seat: back in `want` if it was theirs, in `want` if it has one, or (without `want`) with whoever waits,
    /// else in a new room. A full room is watched.
    pub fn sit(&mut self, id: i64, name: &str, world: usize, game: &str, want: Option<u32>, watch: bool, now: Instant) -> Result<Out, &'static str> {
        if game != BAGHCHAL {
            return Err("no_room");
        }
        let theirs = |r: &Room| r.seats.iter().any(|s| s.id == id);
        let found = match want {
            Some(want) => Some(self.list.iter().position(|r| r.id == want && r.world == world).ok_or("no_room")?),
            None => self.list.iter().position(|r| r.world == world && theirs(r)).or_else(|| self.list.iter().position(|r| r.world == world && r.open())),
        };
        let keep = found.map(|i| self.list[i].id);
        let mut out = self.rise_but(id, keep, now);
        // Rising may have closed another room and moved this one.
        let i = match keep {
            Some(keep) => self.list.iter().position(|r| r.id == keep).ok_or("no_room")?,
            None => {
                self.last += 1;
                self.list.push(Room { id: self.last, world, seats: vec![], watchers: vec![], game: Game::default(), over: None, began: now, moved: now, again: vec![], called: None });
                self.list.len() - 1
            }
        };
        let r = &mut self.list[i];
        if let Some(s) = r.seats.iter_mut().find(|s| s.id == id) {
            s.gone = None;
        } else if watch || r.seats.len() == 2 {
            if !r.watchers.contains(&id) {
                if r.watchers.len() >= WATCHERS {
                    return Err("no_room");
                }
                r.watchers.push(id);
            }
        } else {
            r.watchers.retain(|w| *w != id);
            let side = r.seats.first().map_or(Side::Goat, |s| other(s.side));
            r.seats.push(Seat { id, name: name.into(), side, gone: None });
            r.fresh(now);
        }
        r.tell(r.state(), &mut out);
        out.changed.push(world);
        Ok(out)
    }

    /// Gets up from everywhere: a round under way goes to the other player.
    pub fn rise(&mut self, id: i64, now: Instant) -> Out {
        self.rise_but(id, None, now)
    }

    fn rise_but(&mut self, id: i64, keep: Option<u32>, now: Instant) -> Out {
        let mut out = Out::default();
        for r in self.list.iter_mut().filter(|r| Some(r.id) != keep) {
            r.watchers.retain(|w| *w != id);
            let Some(i) = r.seats.iter().position(|s| s.id == id) else { continue };
            let running = r.running();
            let seat = r.seats.remove(i);
            r.again.clear();
            if running {
                r.finish(End::Won(other(seat.side)), 1, now, &mut out);
            }
            r.tell(r.state(), &mut out);
            out.changed.push(r.world);
        }
        self.list.retain(|r| !r.seats.is_empty());
        out
    }

    /// The connection is gone, or the player went to another world: a seat in a round is kept a while.
    pub fn lost(&mut self, id: i64, now: Instant) -> Out {
        let Some(r) = self.list.iter_mut().find(|r| r.running() && r.seats.iter().any(|s| s.id == id)) else { return self.rise(id, now) };
        let mut out = Out::default();
        for s in r.seats.iter_mut().filter(|s| s.id == id) {
            s.gone = Some(now);
        }
        r.tell(r.state(), &mut out);
        out
    }

    /// A move from a player. One that isn't theirs to make changes nothing: they are sent the board as it is.
    pub fn play(&mut self, id: i64, m: &[u8], now: Instant) -> Out {
        let mut out = Out::default();
        let Some(r) = self.list.iter_mut().find(|r| r.seats.iter().any(|s| s.id == id)) else { return out };
        let turn = r.running() && r.seats.iter().any(|s| s.id == id && s.side == r.game.turn());
        let &[from, to] = m else { return out };
        if !turn || !r.game.play(from, to) {
            out.say.push((id, r.state()));
            return out;
        }
        r.moved = now;
        r.tell(json!({ "t": "play", "id": id, "m": m }), &mut out);
        if let Some(end) = r.game.end {
            r.finish(end, 0, now, &mut out);
        }
        out
    }

    /// Another round, once both want it: sides change.
    pub fn again(&mut self, id: i64, now: Instant) -> Out {
        let mut out = Out::default();
        let Some(r) = self.list.iter_mut().find(|r| r.seats.len() == 2 && r.over.is_some() && r.seats.iter().any(|s| s.id == id)) else { return out };
        if !r.again.contains(&id) {
            r.again.push(id);
        }
        if r.again.len() == 2 {
            r.fresh(now);
            for s in &mut r.seats {
                s.side = other(s.side);
            }
        }
        r.tell(r.state(), &mut out);
        out
    }

    /// The room an invitation from this player is to, at most one every 20 s.
    pub fn call(&mut self, id: i64, now: Instant) -> Option<u32> {
        let r = self.list.iter_mut().find(|r| r.open() && r.seats[0].id == id)?;
        if r.called.is_some_and(|at| now.duration_since(at) < CALL) {
            return None;
        }
        r.called = Some(now);
        Some(r.id)
    }

    /// Ends rounds nobody is coming back to, and turns that never end.
    pub fn tick(&mut self, now: Instant) -> Out {
        let mut out = Out::default();
        let left: Vec<i64> = self.list.iter().flat_map(|r| &r.seats).filter(|s| s.gone.is_some_and(|at| now.duration_since(at) >= COMING_BACK)).map(|s| s.id).collect();
        for id in left {
            let more = self.rise(id, now);
            out.say.extend(more.say);
            out.pay.extend(more.pay);
            out.changed.extend(more.changed);
        }
        for r in self.list.iter_mut().filter(|r| r.running() && now.duration_since(r.moved) >= TURN) {
            r.finish(End::Won(other(r.game.turn())), 2, now, &mut out);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::baghchal::HAND;

    const S: Duration = Duration::from_secs(1);

    fn told<'a>(out: &'a Out, id: i64, t: &str) -> Vec<&'a Value> {
        out.say.iter().filter(|(to, v)| *to == id && v["t"] == t).map(|(_, v)| v).collect()
    }

    fn pair() -> (Rooms, Instant) {
        let (mut rooms, now) = (Rooms::default(), Instant::now());
        rooms.sit(1, "Asha", 0, BAGHCHAL, None, false, now).ok().unwrap();
        let out = rooms.sit(2, "Bikash", 0, BAGHCHAL, None, false, now).ok().unwrap();
        assert_eq!(told(&out, 1, "room")[0]["seats"].as_array().unwrap().len(), 2, "the second sits with the first");
        (rooms, now)
    }

    /// Plays `n` quiet moves: goats down from the middle of each side, one tiger to and fro.
    fn some_moves(rooms: &mut Rooms, now: Instant, n: usize) {
        for k in 0..n {
            let state = &rooms.list[0];
            let turn = state.game.turn();
            let id = state.seats.iter().find(|s| s.side == turn).unwrap().id;
            let ok = (0..=HAND).any(|from| {
                (0..25).any(|to| {
                    let before = rooms.list[0].game.log.len();
                    // Never a jump: the game must go on.
                    let far = from < HAND && ((from % 5).abs_diff(to % 5) > 1 || (from / 5).abs_diff(to / 5) > 1);
                    !far && { rooms.play(id, &[from, to], now); rooms.list[0].game.log.len() > before }
                })
            });
            assert!(ok, "move {k}");
        }
    }

    #[test]
    fn only_the_player_to_move_moves_and_only_by_the_rules() {
        let (mut rooms, now) = pair();
        for (id, m) in [(2, vec![HAND, 12]), (1, vec![HAND, 0]), (1, vec![0, 1]), (3, vec![HAND, 12])] {
            let out = rooms.play(id, &m, now);
            assert!(told(&out, 1, "play").is_empty() && rooms.list[0].game.log.is_empty(), "{id} {m:?}");
        }
        let out = rooms.play(1, &[HAND, 12], now);
        assert_eq!(told(&out, 2, "play"), [&json!({ "t": "play", "id": 1, "m": [25, 12] })]);
        assert_eq!(told(&out, 1, "play").len(), 1, "the mover hears it too");
    }

    #[test]
    fn a_third_player_watches_and_other_worlds_have_their_own_rooms() {
        let (mut rooms, now) = pair();
        let out = rooms.sit(3, "Chandra", 0, BAGHCHAL, Some(1), false, now).ok().unwrap();
        assert_eq!(told(&out, 3, "room")[0]["seats"].as_array().unwrap().len(), 2);
        assert_eq!(told(&rooms.play(3, &[HAND, 12], now), 1, "play").len(), 0);
        assert_eq!(told(&rooms.play(1, &[HAND, 12], now), 3, "play").len(), 1);
        assert!(rooms.sit(4, "Dolma", 1, BAGHCHAL, Some(1), false, now).is_err());
        rooms.sit(4, "Dolma", 1, BAGHCHAL, None, false, now).ok().unwrap();
        assert_eq!(rooms.list(1)["list"][0]["open"], true);
        assert_eq!(rooms.list(0)["list"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn leaving_gives_the_round_away_and_pays_only_for_a_real_one() {
        let (mut rooms, now) = pair();
        let out = rooms.rise(2, now + 90 * S);
        assert_eq!(told(&out, 1, "over")[0]["result"], json!([0, 1]));
        assert!(out.pay.is_empty(), "no moves, no rupees");

        let (mut rooms, now) = pair();
        some_moves(&mut rooms, now, 24);
        assert!(rooms.rise(2, now + 30 * S).pay.is_empty(), "24 moves in 30 s");
        let (mut rooms, now) = pair();
        some_moves(&mut rooms, now, 24);
        assert_eq!(rooms.rise(2, now + 90 * S).pay, [(1, PAY[0])]);
        assert!(rooms.rise(1, now + 95 * S).pay.is_empty() && rooms.list.is_empty(), "paid once, and the room closes");
    }

    #[test]
    fn a_lost_connection_keeps_its_seat_for_a_while() {
        let (mut rooms, now) = pair();
        rooms.play(1, &[HAND, 12], now);
        assert_eq!(told(&rooms.lost(2, now), 1, "room")[0]["seats"][1]["here"], false);
        assert!(rooms.tick(now + 20 * S).say.is_empty());
        let out = rooms.sit(2, "Bikash", 0, BAGHCHAL, Some(1), false, now + 21 * S).ok().unwrap();
        assert_eq!(told(&out, 2, "room")[0]["state"]["log"], json!([[25, 12]]), "back to the same board");
        rooms.lost(2, now + 30 * S);
        let out = rooms.tick(now + 80 * S);
        assert_eq!(told(&out, 1, "over")[0]["result"], json!([0, 1]));
        assert!(rooms.list[0].open());
    }

    #[test]
    fn a_turn_ends_and_a_rematch_changes_sides() {
        let (mut rooms, now) = pair();
        rooms.play(1, &[HAND, 12], now);
        assert!(rooms.again(1, now).say.is_empty(), "not before the round is over");
        let out = rooms.tick(now + 181 * S);
        assert_eq!(told(&out, 2, "over")[0]["result"], json!([0, 2]));
        rooms.again(1, now);
        assert!(rooms.list[0].over.is_some());
        let out = rooms.again(2, now);
        let seats = &told(&out, 1, "room")[0]["seats"];
        assert_eq!((&seats[0]["side"], &seats[1]["side"]), (&json!(1), &json!(0)));
        assert!(rooms.list[0].running() && rooms.list[0].game.log.is_empty());
    }

    #[test]
    fn a_player_sits_in_one_room_and_calls_now_and_then() {
        let now = Instant::now();
        let mut rooms = Rooms::default();
        rooms.sit(1, "Asha", 0, BAGHCHAL, None, false, now).ok().unwrap();
        assert_eq!(rooms.call(1, now), Some(1));
        assert_eq!(rooms.call(1, now + 5 * S), None);
        rooms.sit(1, "Asha", 1, BAGHCHAL, None, false, now).ok().unwrap();
        assert_eq!(rooms.list.len(), 1, "the first room closed behind her");
        rooms.lost(1, now);
        assert!(rooms.list.is_empty());
    }
}
