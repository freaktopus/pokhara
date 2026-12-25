//! Bagh-chal's rules (docs/specs/place-games.md), the twin of src/core/games/baghchal/rules.ts: the server plays every
//! move of a shared game itself. Points are 0–24, row by row; a set of points is a 25-bit number.

/// `from` of a goat being placed.
pub const HAND: u8 = 25;
const GOATS: u8 = 20;
const TO_WIN: u8 = 5;
/// Moves in a row without a goat placed or taken before the game is called even.
const QUIET: u32 = 80;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    Goat,
    Tiger,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum End {
    Won(Side),
    Even,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Position {
    goats: u32,
    tigers: u32,
    hand: u8,
    taken: u8,
    turn: Side,
}

#[derive(Clone, Copy)]
struct Move {
    from: u8,
    to: u8,
    over: Option<u8>,
}

pub struct Game {
    at: Position,
    /// Positions since the last goat was placed or taken, once all are down: none may come back.
    seen: Vec<Position>,
    quiet: u32,
    pub log: Vec<(u8, u8)>,
    pub end: Option<End>,
}

fn has(set: u32, p: u8) -> bool {
    set >> p & 1 == 1
}

/// The point `n` steps from `p` in the direction `(dx, dy)`, if the board has it.
fn along(p: u8, dx: i8, dy: i8, n: i8) -> Option<u8> {
    let (x, y) = ((p % 5) as i8 + dx * n, (p / 5) as i8 + dy * n);
    ((0..5).contains(&x) && (0..5).contains(&y)).then_some((y * 5 + x) as u8)
}

impl Position {
    /// Every move the board allows, whatever has been before.
    fn moves(&self) -> Vec<Move> {
        let full = self.goats | self.tigers;
        if self.turn == Side::Goat && self.hand > 0 {
            return (0..25).filter(|p| !has(full, *p)).map(|to| Move { from: HAND, to, over: None }).collect();
        }
        let mine = if self.turn == Side::Goat { self.goats } else { self.tigers };
        let mut out = Vec::new();
        for from in (0..25).filter(|p| has(mine, *p)) {
            for (dx, dy) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
                // Every point has its row and column; every other one has the diagonals too.
                if dx != 0 && dy != 0 && from % 2 == 1 {
                    continue;
                }
                let Some(next) = along(from, dx, dy, 1) else { continue };
                if !has(full, next) {
                    out.push(Move { from, to: next, over: None });
                } else if self.turn == Side::Tiger
                    && has(self.goats, next)
                    && let Some(to) = along(from, dx, dy, 2).filter(|to| !has(full, *to))
                {
                    out.push(Move { from, to, over: Some(next) });
                }
            }
        }
        out
    }

    fn after(mut self, m: Move) -> Position {
        let step = |set: u32| set ^ (1 << m.from) ^ (1 << m.to);
        if m.from == HAND {
            self.goats |= 1 << m.to;
            self.hand -= 1;
        } else if self.turn == Side::Goat {
            self.goats = step(self.goats);
        } else {
            self.tigers = step(self.tigers);
            if let Some(over) = m.over {
                self.goats ^= 1 << over;
                self.taken += 1;
            }
        }
        self.turn = if self.turn == Side::Goat { Side::Tiger } else { Side::Goat };
        self
    }
}

impl Default for Game {
    fn default() -> Self {
        let tigers = 1 | 1 << 4 | 1 << 20 | 1 << 24;
        Game { at: Position { goats: 0, tigers, hand: GOATS, taken: 0, turn: Side::Goat }, seen: vec![], quiet: 0, log: vec![], end: None }
    }
}

impl Game {
    pub fn turn(&self) -> Side {
        self.at.turn
    }

    fn legal(&self) -> Vec<Move> {
        let mut all = if self.end.is_some() { vec![] } else { self.at.moves() };
        if self.at.hand == 0 {
            all.retain(|m| !self.seen.contains(&self.at.after(*m)));
        }
        all
    }

    /// Plays a move; false, and nothing changed, when it isn't a legal one.
    pub fn play(&mut self, from: u8, to: u8) -> bool {
        let Some(m) = self.legal().into_iter().find(|m| m.from == from && m.to == to) else { return false };
        self.at = self.at.after(m);
        self.log.push((from, to));
        if m.from == HAND || m.over.is_some() {
            self.seen.clear();
            self.quiet = 0;
        } else {
            self.quiet += 1;
        }
        if self.at.hand == 0 {
            self.seen.push(self.at);
        }
        self.end = if self.at.taken >= TO_WIN {
            Some(End::Won(Side::Tiger))
        } else if self.at.turn == Side::Tiger && self.at.moves().is_empty() {
            Some(End::Won(Side::Goat))
        } else if self.quiet >= QUIET || self.legal().is_empty() {
            Some(End::Even)
        } else {
            None
        };
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Games the page's rules played (tests/unit/baghchal.test.ts): the same moves are legal here, with the same end.
    #[test]
    fn plays_the_pages_games_move_for_move() {
        #[derive(serde::Deserialize)]
        struct Played {
            moves: Vec<(u8, u8)>,
            legal: Vec<usize>,
            result: String,
        }
        let games: Vec<Played> = serde_json::from_str(include_str!("../tests/baghchal-games.json")).unwrap();
        assert!(games.len() >= 20);
        for played in games {
            let mut g = Game::default();
            for ((from, to), n) in played.moves.iter().zip(&played.legal) {
                assert_eq!(g.legal().len(), *n);
                assert!(!g.play(*to, *to), "a piece can't stay where it is");
                assert!(g.play(*from, *to));
            }
            let end = match g.end {
                Some(End::Won(Side::Goat)) => "goat",
                Some(End::Won(Side::Tiger)) => "tiger",
                Some(End::Even) => "draw",
                None => "none",
            };
            assert_eq!(end, played.result);
            assert!(!g.play(HAND, 12), "it is over");
        }
    }

    #[test]
    fn nonsense_is_refused() {
        let mut g = Game::default();
        for (from, to) in [(HAND, 0), (HAND, 25), (HAND, 255), (0, 1), (255, 255)] {
            assert!(!g.play(from, to), "{from} to {to}");
        }
        assert!(g.log.is_empty());
    }
}
