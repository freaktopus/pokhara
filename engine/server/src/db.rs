//! Accounts, sessions, scores and rupees in SQLite (ADR 0019). Only the server writes rupees.

use std::path::Path;
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use argon2::Argon2;
use argon2::password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash};
use rusqlite::{Connection, ErrorCode, OptionalExtension, params};

use crate::Fail;
use crate::rules::{self, Run};

/// Sessions last 30 days from their last use.
const SESSION_SECS: i64 = 30 * 24 * 3600;

const SCHEMA: &str = "
PRAGMA journal_mode = WAL;
PRAGMA synchronous = NORMAL;
PRAGMA foreign_keys = ON;
CREATE TABLE IF NOT EXISTS players (
  id INTEGER PRIMARY KEY,
  name TEXT NOT NULL UNIQUE COLLATE NOCASE,
  hash TEXT NOT NULL,
  rupees INTEGER NOT NULL DEFAULT 0,
  created INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS sessions (
  token TEXT PRIMARY KEY,
  player INTEGER NOT NULL REFERENCES players(id),
  expires INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS scores (
  id INTEGER PRIMARY KEY,
  player INTEGER NOT NULL REFERENCES players(id),
  world TEXT NOT NULL,
  game TEXT NOT NULL,
  time REAL NOT NULL,
  rings INTEGER NOT NULL,
  at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS stamps (
  player INTEGER NOT NULL REFERENCES players(id),
  stamp TEXT NOT NULL,
  at INTEGER NOT NULL,
  paid INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY (player, stamp)
) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS scores_by_world ON scores (world, game, rings DESC, time);
CREATE INDEX IF NOT EXISTS scores_by_player ON scores (player, game, rings DESC, time);
";

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// An Argon2id PHC string with a fresh random salt. Slow on purpose: call it off the async threads.
pub fn hash_password(password: &str) -> Result<String, Fail> {
    Ok(Argon2::default().hash_password(password.as_bytes()).map_err(|e| e.to_string())?.to_string())
}

pub fn password_matches(password: &str, hash: &str) -> bool {
    PasswordHash::new(hash).is_ok_and(|h| Argon2::default().verify_password(password.as_bytes(), &h).is_ok())
}

pub struct Db(Mutex<Connection>);

impl Db {
    pub fn open(path: &Path) -> Result<Db, Fail> {
        let c = Connection::open(path)?;
        c.execute_batch(SCHEMA)?;
        c.execute("DELETE FROM sessions WHERE expires <= ?1", [now()])?;
        Ok(Db(Mutex::new(c)))
    }

    fn c(&self) -> MutexGuard<'_, Connection> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The new player's id, or `None` if the name is taken (in any case).
    pub fn create_player(&self, name: &str, hash: &str) -> Result<Option<i64>, Fail> {
        let c = self.c();
        match c.execute("INSERT INTO players (name, hash, created) VALUES (?1, ?2, ?3)", params![name, hash, now()]) {
            Ok(_) => Ok(Some(c.last_insert_rowid())),
            Err(e) if e.sqlite_error_code() == Some(ErrorCode::ConstraintViolation) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    /// `(id, name as registered, hash)` for a name in any case.
    pub fn find_player(&self, name: &str) -> Result<Option<(i64, String, String)>, Fail> {
        Ok(self
            .c()
            .query_row("SELECT id, name, hash FROM players WHERE name = ?1", [name], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })
            .optional()?)
    }

    /// A new session token: 32 random bytes as hex.
    pub fn new_session(&self, player: i64) -> Result<String, Fail> {
        let mut bytes = [0u8; 32];
        getrandom::fill(&mut bytes)?;
        let token: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        self.c().execute(
            "INSERT INTO sessions (token, player, expires) VALUES (?1, ?2, ?3)",
            params![token, player, now() + SESSION_SECS],
        )?;
        Ok(token)
    }

    /// `(id, name)` for a live session, which then lasts another 30 days.
    pub fn resume(&self, token: &str) -> Result<Option<(i64, String)>, Fail> {
        let c = self.c();
        let found = c
            .query_row(
                "SELECT p.id, p.name FROM sessions s JOIN players p ON p.id = s.player WHERE s.token = ?1 AND s.expires > ?2",
                params![token, now()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        if found.is_some() {
            c.execute("UPDATE sessions SET expires = ?2 WHERE token = ?1", params![token, now() + SESSION_SECS])?;
        }
        Ok(found)
    }

    pub fn rupees(&self, player: i64) -> Result<i64, Fail> {
        Ok(self.c().query_row("SELECT rupees FROM players WHERE id = ?1", [player], |r| r.get(0))?)
    }

    /// Stores a checked run and pays for it: `(rupees paid, new total)`.
    pub fn record(&self, player: i64, world: &str, game: &str, run: &Run) -> Result<(i64, i64), Fail> {
        let mut c = self.c();
        let tx = c.transaction()?;
        let best = tx
            .query_row(
                "SELECT rings, time FROM scores WHERE player = ?1 AND game = ?2 ORDER BY rings DESC, time ASC LIMIT 1",
                params![player, game],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let paid = if game == rules::PARAGLIDING { rules::glide_payout(run, best) } else { rules::payout(run, best) };
        tx.execute(
            "INSERT INTO scores (player, world, game, time, rings, at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![player, world, game, run.time, run.rings, now()],
        )?;
        let total = tx.query_row(
            "UPDATE players SET rupees = rupees + ?2 WHERE id = ?1 RETURNING rupees",
            params![player, paid],
            |r| r.get(0),
        )?;
        tx.commit()?;
        Ok((paid, total))
    }

    /// Pays for a round of a place's game, as far as the day's `most` allows: `(rupees paid, new total)`. The round is
    /// kept among the scores with what it paid as its `rings`.
    pub fn pay(&self, player: i64, world: &str, game: &str, rupees: i64, most: i64) -> Result<(i64, i64), Fail> {
        let mut c = self.c();
        let tx = c.transaction()?;
        let today: i64 = tx.query_row(
            "SELECT COALESCE(SUM(rings), 0) FROM scores WHERE player = ?1 AND game = ?2 AND at > ?3",
            params![player, game, now() - 24 * 3600],
            |r| r.get(0),
        )?;
        let paid = rupees.min(most - today).max(0);
        tx.execute(
            "INSERT INTO scores (player, world, game, time, rings, at) VALUES (?1, ?2, ?3, 0, ?4, ?5)",
            params![player, world, game, paid, now()],
        )?;
        let total = tx.query_row("UPDATE players SET rupees = rupees + ?2 WHERE id = ?1 RETURNING rupees", params![player, paid], |r| r.get(0))?;
        tx.commit()?;
        Ok((paid, total))
    }

    /// Adds stamps from the player's own copy of their passport, unpaid, keeping the earlier date of any the server
    /// has too. Nothing is ever taken out.
    pub fn merge_stamps(&self, player: i64, stamps: &[(String, i64)]) -> Result<(), Fail> {
        let mut c = self.c();
        let tx = c.transaction()?;
        for (stamp, at) in stamps {
            tx.execute(
                "INSERT INTO stamps (player, stamp, at) VALUES (?1, ?2, ?3)
                 ON CONFLICT (player, stamp) DO UPDATE SET at = MIN(at, excluded.at)",
                params![player, stamp, at],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Records a stamp the server saw earned and pays for it, once: the new total, or `None` if it was paid before.
    pub fn pay_stamp(&self, player: i64, stamp: &str, rupees: i64) -> Result<Option<i64>, Fail> {
        let mut c = self.c();
        let tx = c.transaction()?;
        let fresh = tx.execute(
            "INSERT INTO stamps (player, stamp, at, paid) VALUES (?1, ?2, ?3, 1)
             ON CONFLICT (player, stamp) DO UPDATE SET paid = 1 WHERE paid = 0",
            params![player, stamp, now()],
        )? > 0;
        if !fresh {
            return Ok(None);
        }
        let total = tx.query_row(
            "UPDATE players SET rupees = rupees + ?2 WHERE id = ?1 RETURNING rupees",
            params![player, rupees],
            |r| r.get(0),
        )?;
        tx.commit()?;
        Ok(Some(total))
    }

    /// `(stamp, unix seconds, paid)` for every stamp, oldest first.
    pub fn stamps(&self, player: i64) -> Result<Vec<(String, i64, bool)>, Fail> {
        let c = self.c();
        let mut st = c.prepare_cached("SELECT stamp, at, paid FROM stamps WHERE player = ?1 ORDER BY at, stamp")?;
        let rows = st.query_map([player], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Only those the server saw earned: what a page says it has is for its own book, not for others to see.
    pub fn stamp_count(&self, player: i64) -> Result<u32, Fail> {
        Ok(self.c().query_row("SELECT COUNT(*) FROM stamps WHERE player = ?1 AND paid = 1", [player], |r| r.get(0))?)
    }

    /// The player's best run of a game in any world: `(rings, seconds)`.
    pub fn best(&self, player: i64, game: &str) -> Result<Option<(u32, f64)>, Fail> {
        Ok(self
            .c()
            .query_row(
                "SELECT rings, time FROM scores WHERE player = ?1 AND game = ?2 AND rings > 0 ORDER BY rings DESC, time ASC LIMIT 1",
                params![player, game],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?)
    }

    /// The best 10 players of a game in a world, each by their best run: most rings, then fastest.
    pub fn board(&self, world: &str, game: &str) -> Result<Vec<(String, f64, u32)>, Fail> {
        let c = self.c();
        let mut st = c.prepare_cached(
            "SELECT p.name, b.time, b.rings FROM (
               SELECT player, time, rings,
                      ROW_NUMBER() OVER (PARTITION BY player ORDER BY rings DESC, time ASC) AS n
               FROM scores WHERE world = ?1 AND game = ?2
             ) b JOIN players p ON p.id = b.player
             WHERE b.n = 1 ORDER BY b.rings DESC, b.time ASC LIMIT 10",
        )?;
        let rows = st.query_map(params![world, game], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passwords_hash_and_verify() {
        let hash = hash_password("momo-lover-1").unwrap();
        assert!(hash.starts_with("$argon2id$"));
        assert!(password_matches("momo-lover-1", &hash));
        assert!(!password_matches("momo-lover-2", &hash));
        assert!(!password_matches("momo-lover-1", "not a hash"));
    }

    #[test]
    fn names_are_unique_in_any_case_and_the_board_keeps_each_best() {
        let db = Db::open(Path::new(":memory:")).unwrap();
        let asha = db.create_player("Asha", "h").unwrap().unwrap();
        assert_eq!(db.create_player("ASHA", "h").unwrap(), None);
        assert_eq!(db.find_player("asha").unwrap().unwrap().1, "Asha");
        let bikash = db.create_player("Bikash", "h").unwrap().unwrap();

        let run = |rings, time| Run { rings, time, total: None };
        assert_eq!(db.record(asha, "phewa", "ring_flight", &run(10, 60.0)).unwrap(), (75, 75));
        assert_eq!(db.record(asha, "phewa", "ring_flight", &run(8, 40.0)).unwrap(), (40, 115));
        assert_eq!(db.record(bikash, "phewa", "ring_flight", &run(10, 50.0)).unwrap(), (75, 75));
        db.record(bikash, "begnas", "ring_flight", &run(30, 70.0)).unwrap();
        let board = db.board("phewa", "ring_flight").unwrap();
        assert_eq!(board, vec![("Bikash".into(), 50.0, 10), ("Asha".into(), 60.0, 10)]);

        // A day's rounds of a place's game stop paying at the most.
        for want in [(30, 145), (30, 175), (10, 185), (0, 185)] {
            assert_eq!(db.pay(asha, "phewa", "baghchal", 30, 70).unwrap(), want);
        }

        // A passport merges without losing a stamp, keeps the earlier date, and pays for each stamp once.
        db.merge_stamps(asha, &[("sarangkot".into(), 200), ("kahun".into(), 300)]).unwrap();
        db.merge_stamps(asha, &[("sarangkot".into(), 100), ("kahun".into(), 900)]).unwrap();
        assert_eq!(db.stamps(asha).unwrap(), vec![("sarangkot".into(), 100, false), ("kahun".into(), 300, false)]);
        assert_eq!(db.pay_stamp(asha, "kahun", 20).unwrap(), Some(205));
        assert_eq!(db.pay_stamp(asha, "kahun", 20).unwrap(), None);
        db.merge_stamps(asha, &[("kahun".into(), 250)]).unwrap();
        assert_eq!(db.stamps(asha).unwrap()[1], ("kahun".into(), 250, true));
        assert_eq!((db.stamp_count(asha).unwrap(), db.stamp_count(bikash).unwrap()), (1, 0), "only what was paid counts");
        assert_eq!(db.best(asha, "ring_flight").unwrap(), Some((10, 60.0)));

        let token = db.new_session(asha).unwrap();
        assert_eq!(token.len(), 64);
        assert_eq!(db.resume(&token).unwrap(), Some((asha, "Asha".into())));
        assert_eq!(db.resume("0000").unwrap(), None);
    }
}
