//! Saptara's shared-world server (ADR 0019): accounts, worlds, presence, safe chat, scores and
//! rupees, as JSON over WebSocket. The protocol is docs/specs/shared-world.md.

/// A log line on stderr, stamped with the UTC time.
#[macro_export]
macro_rules! log {
    ($($arg:tt)*) => {{
        let s = $crate::db::now();
        eprintln!("{:02}:{:02}:{:02} {}", s / 3600 % 24, s / 60 % 60, s % 60, format_args!($($arg)*));
    }};
}

pub mod baghchal;
pub mod changa;
pub mod db;
pub mod rooms;
pub mod rules;

use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, watch};
use tokio::task::JoinSet;
use tokio::time::timeout;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;
use tokio_tungstenite::tungstenite::protocol::{CloseFrame, WebSocketConfig};
use tokio_tungstenite::tungstenite::{Message, Utf8Bytes};

use db::Db;
use rooms::Rooms;

pub type Fail = Box<dyn std::error::Error + Send + Sync>;

/// Players per world (S2).
pub const CAP: usize = 40;
/// Largest message a client may send; bigger ones close the connection.
pub const MAX_MESSAGE: usize = 4096;
/// Snapshots go out 10 times a second (S3).
const TICK: Duration = Duration::from_millis(100);
/// Messages queued for one player (about 25 s of snapshots); past that they are dropped.
const OUTBOX: usize = 256;
/// The server pings every 20 s; three quiet pings in a row close the connection.
const PING: Duration = Duration::from_secs(20);
/// The oldest date a page may give a stamp: ten years, in seconds.
const LONGEST_AGO: i64 = 10 * 365 * 24 * 3600;
/// Stamps paid in one go before the player has to wait.
const PAID_AT_ONCE: f64 = 8.0;
const WRITE_TIMEOUT: Duration = Duration::from_secs(10);

pub struct Config {
    pub content: PathBuf,
    pub db: PathBuf,
}

/// What the server reads from `content/`: world ids in order, and the phrase ids players may say.
pub struct Content {
    pub worlds: Vec<String>,
    pub phrases: HashSet<u32>,
    /// Every passport stamp by id (content/passport.json).
    pub stamps: HashMap<String, rules::Stamp>,
    /// How many outfits, faces, skins, hairs and colours there are to choose from (content/wardrobe.json).
    pub looks: Look,
}

impl Content {
    pub fn load(dir: &Path) -> Result<Content, Fail> {
        #[derive(Deserialize)]
        struct Id<T> {
            id: T,
        }
        #[derive(Deserialize)]
        struct Worlds {
            worlds: Vec<Id<String>>,
        }
        #[derive(Deserialize)]
        struct Group {
            phrases: Vec<Id<u32>>,
        }
        #[derive(Deserialize)]
        struct Phrases {
            groups: Vec<Group>,
        }
        #[derive(Deserialize)]
        struct Place {
            id: String,
            at: [f64; 2],
            radius: f64,
            vehicle: Option<f64>,
        }
        #[derive(Deserialize)]
        struct Moment {
            id: String,
            #[serde(default)]
            near: Vec<String>,
            #[serde(default)]
            within: f64,
            vehicle: Option<f64>,
            above: Option<f64>,
        }
        #[derive(Deserialize)]
        struct Passport {
            ground: [f64; 2],
            arrival: Id<String>,
            places: Vec<Place>,
            moments: Vec<Moment>,
        }
        #[derive(Deserialize)]
        struct Wardrobe {
            outfits: Vec<serde::de::IgnoredAny>,
            faces: u8,
            skins: Vec<serde::de::IgnoredAny>,
            hairs: Vec<serde::de::IgnoredAny>,
            colours: Vec<serde::de::IgnoredAny>,
        }
        fn read<T: serde::de::DeserializeOwned>(path: PathBuf) -> Result<T, Fail> {
            let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            Ok(serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?)
        }
        let worlds: Worlds = read(dir.join("worlds.json"))?;
        let phrases: Phrases = read(dir.join("phrases.json"))?;
        let book: Passport = read(dir.join("passport.json"))?;
        let clothes: Wardrobe = read(dir.join("wardrobe.json"))?;
        let count = |list: &[serde::de::IgnoredAny]| list.len() as u8;
        let circle = |p: &Place, extra: f64| {
            let (x, z) = rules::to_ground(p.at, book.ground);
            (x, z, p.radius + extra)
        };
        let anywhere = |rupees| rules::Stamp { near: vec![], vehicle: None, above: f64::MIN, rupees };
        let mut stamps = HashMap::from([(book.arrival.id, anywhere(0))]);
        for p in &book.places {
            stamps.insert(p.id.clone(), rules::Stamp { near: vec![circle(p, 0.0)], vehicle: p.vehicle, ..anywhere(rules::PER_PLACE) });
        }
        for m in book.moments {
            let near = (m.near.iter())
                .map(|id| book.places.iter().find(|p| p.id == *id).map(|p| circle(p, m.within)))
                .collect::<Option<Vec<_>>>()
                .ok_or_else(|| format!("passport.json: {} happens near a place that isn't there", m.id))?;
            let above = m.above.unwrap_or(f64::MIN);
            stamps.insert(m.id, rules::Stamp { near, vehicle: m.vehicle, above, rupees: rules::PER_MOMENT });
        }
        Ok(Content {
            stamps,
            looks: [count(&clothes.outfits), clothes.faces, count(&clothes.skins), count(&clothes.hairs), count(&clothes.colours)],
            worlds: worlds.worlds.into_iter().map(|w| w.id).collect(),
            phrases: phrases.groups.into_iter().flat_map(|g| g.phrases).map(|p| p.id).collect(),
        })
    }
}

/// Runs the server on `listener` until `shutdown` resolves, then closes every connection.
pub async fn serve(listener: TcpListener, config: Config, shutdown: impl Future<Output = ()>) -> Result<(), Fail> {
    let content = Content::load(&config.content)?;
    let db = Db::open(&config.db).map_err(|e| format!("{}: {e}", config.db.display()))?;
    log!(
        "{} worlds, {} phrases, {} stamps, database {}",
        content.worlds.len(),
        content.phrases.len(),
        content.stamps.len(),
        config.db.display()
    );
    let shared = Arc::new(Shared {
        hub: Mutex::new(Hub {
            online: HashMap::new(),
            worlds: vec![Vec::new(); content.worlds.len()],
            rooms: Rooms::default(),
            skies: changa::Skies::default(),
            purses: HashMap::new(),
            started: Instant::now(),
        }),
        content,
        db: Arc::new(db),
        hasher: hasher(),
    });
    log!("listening on ws://{}", listener.local_addr()?);

    let ticker = tokio::spawn({
        let shared = shared.clone();
        async move {
            let mut tick = tokio::time::interval(TICK);
            tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                tick.tick().await;
                let paid = {
                    let mut hub = shared.hub();
                    hub.snaps();
                    let out = hub.rooms.tick(Instant::now());
                    hub.deliver(out)
                };
                shared.pay(paid);
            }
        }
    });
    let (stop, stopped) = watch::channel(());
    let mut connections = JoinSet::new();
    let mut next = 0u64;
    let mut shutdown = std::pin::pin!(shutdown);
    loop {
        tokio::select! {
            _ = &mut shutdown => break,
            accepted = listener.accept() => match accepted {
                Ok((stream, addr)) => {
                    next += 1;
                    let _ = stream.set_nodelay(true);
                    connections.spawn(connection(shared.clone(), stream, addr, next, stopped.clone()));
                }
                Err(e) => {
                    // Usually out of file descriptors: wait instead of spinning.
                    log!("accept failed: {e}");
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
            },
            Some(_) = connections.join_next() => {}
        }
    }
    log!("shutting down, closing {} connections", connections.len());
    drop(stop);
    if timeout(Duration::from_secs(3), async { while connections.join_next().await.is_some() {} }).await.is_err() {
        connections.abort_all();
    }
    ticker.abort();
    log!("stopped");
    Ok(())
}

struct Shared {
    content: Content,
    db: Arc<Db>,
    hub: Mutex<Hub>,
    hasher: std::sync::mpsc::Sender<Job>,
}

type Job = Box<dyn FnOnce() + Send>;

/// One thread runs every Argon2 hash in turn, so its 19 MiB of working memory is reused instead
/// of being kept by each of tokio's blocking threads (that reached 220 MB after 40 sign-ups).
fn hasher() -> std::sync::mpsc::Sender<Job> {
    let (tx, rx) = std::sync::mpsc::channel::<Job>();
    std::thread::spawn(move || rx.into_iter().for_each(|job| job()));
    tx
}

impl Shared {
    fn hub(&self) -> MutexGuard<'_, Hub> {
        self.hub.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Pays for finished rounds of the places' games, off the async threads, and tells the players.
    fn pay(self: &Arc<Self>, due: Vec<Due>) {
        if due.is_empty() {
            return;
        }
        let shared = self.clone();
        tokio::task::spawn_blocking(move || {
            for Due { player, world, game, rupees, most } in due {
                match shared.db.pay(player, &shared.content.worlds[world], game, rupees, most) {
                    Ok((paid, total)) => {
                        log!("player {player} {game}: paid {paid}, now {total} rupees");
                        shared.hub().tell(player, &text(json!({ "t": "rupees", "total": total, "delta": paid, "why": game })));
                    }
                    Err(e) => log!("paying player {player} failed: {e}"),
                }
            }
        });
    }
}

/// Rupees a player has earned at a place's game.
struct Due {
    player: i64,
    world: usize,
    game: &'static str,
    rupees: i64,
    /// The most that game pays in a day.
    most: i64,
}

/// Who is online and in which world. Locked briefly, never across an await.
struct Hub {
    online: HashMap<i64, Online>,
    /// Player ids in each world, in `Content::worlds` order.
    worlds: Vec<Vec<i64>>,
    /// The places' games being played, in every world.
    rooms: Rooms,
    /// The kites players fly together.
    skies: changa::Skies,
    /// Paid stamps per player, a few at once and then one per 45 s, over reconnects too: inventing them is no
    /// quicker than riding. The server sees poses, not the game, so this is what bounds a page that makes them up.
    /// shortcut: one small entry per player who earned a stamp since the start, clear full ones if that ever matters
    purses: HashMap<i64, Bucket>,
    started: Instant,
}

/// What a player wears: outfit, face, skin, hair, colour.
type Look = [u8; 5];

struct Online {
    /// The connection this player is signed in on; a newer sign-in replaces it.
    conn: u64,
    name: String,
    world: Option<usize>,
    pose: Option<[f64; 7]>,
    glide: Option<Glide>,
    ride: Option<rules::Ride>,
    /// How many passport stamps the server saw them earn.
    stamps: u32,
    /// Which two-wheeler (low 4 bits) and car (high 4) they have, as the page numbers them.
    machines: u8,
    /// What they chose to wear, on this connection.
    look: Option<Look>,
    outbox: mpsc::Sender<Utf8Bytes>,
}

/// A paraglider flight as the server saw it in the player's poses: what their score is held to.
#[derive(Clone, Copy)]
struct Glide {
    since: Instant,
    /// When they were last seen under the wing.
    last: Instant,
    from: f64,
    top: f64,
}

/// A score comes at most this long after the last pose under the wing.
const GLIDE_OVER: Duration = Duration::from_secs(10);

fn text(v: Value) -> Utf8Bytes {
    v.to_string().into()
}

impl Hub {
    fn on(&self, id: i64, conn: u64) -> Option<&Online> {
        self.online.get(&id).filter(|o| o.conn == conn)
    }

    fn broadcast(&self, world: usize, msg: &Utf8Bytes) {
        for o in self.worlds[world].iter().filter_map(|id| self.online.get(id)) {
            let _ = o.outbox.try_send(msg.clone()); // a full outbox drops it: that client is far behind
        }
    }

    fn tell(&self, id: i64, msg: &Utf8Bytes) {
        if let Some(o) = self.online.get(&id) {
            let _ = o.outbox.try_send(msg.clone());
        }
    }

    /// Sends what the rooms decided; the rupees it comes to are the caller's to pay, once the hub is unlocked.
    fn deliver(&self, mut out: rooms::Out) -> Vec<Due> {
        for (id, msg) in out.say {
            self.tell(id, &text(msg));
        }
        out.changed.sort_unstable();
        out.changed.dedup();
        for w in out.changed {
            self.broadcast(w, &text(self.rooms.list(w)));
        }
        let world = |id: &i64| self.online.get(id).and_then(|o| o.world);
        out.pay.into_iter().filter_map(|(player, rupees)| Some(Due { player, world: world(&player)?, game: rooms::BAGHCHAL, rupees, most: rooms::DAY })).collect()
    }

    /// Takes a player out of their world and tells the others there.
    fn leave(&mut self, id: i64) {
        let Some(o) = self.online.get_mut(&id) else { return };
        let Some(w) = o.world.take() else { return };
        o.pose = None;
        o.ride = None;
        let msg = text(json!({ "t": "leave", "id": id, "name": o.name }));
        self.worlds[w].retain(|m| *m != id);
        self.broadcast(w, &msg);
        self.skies.end(id);
        let out = self.rooms.lost(id, Instant::now());
        self.deliver(out); // whoever stays is paid by the ticker, if this player doesn't come back
    }

    /// Signs a player in on `conn`. An older connection of theirs loses its outbox, which ends it.
    fn sign_in(&mut self, id: i64, name: String, conn: u64, stamps: u32, outbox: mpsc::Sender<Utf8Bytes>) {
        self.leave(id);
        self.online.insert(id, Online { conn, name, world: None, pose: None, glide: None, ride: None, stamps, machines: 0, look: None, outbox });
    }

    fn sign_out(&mut self, id: i64, conn: u64) {
        if self.on(id, conn).is_some() {
            self.leave(id);
            self.online.remove(&id);
        }
    }

    /// Moves a player into world `w`: `joined` to them, `enter` to everyone already there.
    fn join(&mut self, id: i64, conn: u64, w: usize, world: &str) -> Result<(), &'static str> {
        let Some(o) = self.on(id, conn) else { return Ok(()) };
        let moving = o.world != Some(w);
        if moving {
            if self.worlds[w].len() >= CAP {
                return Err("world_full");
            }
            self.leave(id);
        }
        let others: Vec<Value> = self.worlds[w]
            .iter()
            .filter(|m| **m != id)
            .filter_map(|m| self.online.get(m).map(|o| json!({ "id": m, "name": o.name, "stamps": o.stamps, "r": o.machines, "look": o.look })))
            .collect();
        let o = &self.online[&id];
        let _ = o.outbox.try_send(text(json!({ "t": "joined", "world": world, "players": others })));
        if moving {
            self.broadcast(w, &text(json!({ "t": "enter", "id": id, "name": o.name, "stamps": o.stamps, "r": o.machines, "look": o.look })));
            self.worlds[w].push(id);
            if let Some(o) = self.online.get_mut(&id) {
                o.world = Some(w);
            }
        }
        Ok(())
    }

    fn pose(&mut self, id: i64, conn: u64, pose: [f64; 7]) {
        if let Some(o) = self.online.get_mut(&id).filter(|o| o.conn == conn && o.world.is_some()) {
            let at = self.started.elapsed().as_secs_f64();
            o.pose = Some(pose);
            o.ride = Some(o.ride.map_or_else(|| rules::Ride::start(pose, at), |r| r.moved(pose, at)));
            if pose[4] == 5.0 {
                let now = Instant::now();
                let g = o.glide.get_or_insert(Glide { since: now, last: now, from: pose[1], top: pose[1] });
                if now.duration_since(g.last) > GLIDE_OVER {
                    *g = Glide { since: now, last: now, from: pose[1], top: pose[1] };
                }
                (g.last, g.top) = (now, g.top.max(pose[1]));
            }
        }
    }

    /// The time and height gained a player may claim for the flight just ended: no more than their poses showed (a
    /// little over, for poses that come ten times a second). Each flight counts once.
    fn end_glide(&mut self, id: i64, conn: u64, time: f64, gain: f64) -> Option<(f64, f64)> {
        let g = self.online.get_mut(&id).filter(|o| o.conn == conn)?.glide.take().filter(|g| g.last.elapsed() < GLIDE_OVER)?;
        Some((time.min(g.last.duration_since(g.since).as_secs_f64() + 2.0), gain.min(g.top - g.from + 10.0)))
    }

    /// A player's stamp count changed: everyone in their world hears the new one.
    fn stamps(&mut self, id: i64, conn: u64, n: u32) {
        if let Some(o) = self.online.get_mut(&id).filter(|o| o.conn == conn && o.stamps != n) {
            o.stamps = n;
            if let Some(w) = o.world {
                self.broadcast(w, &text(json!({ "t": "stamps", "id": id, "n": n })));
            }
        }
    }

    /// A player chose another two-wheeler or car: everyone in their world hears which.
    fn machines(&mut self, id: i64, conn: u64, r: u8) {
        if let Some(o) = self.online.get_mut(&id).filter(|o| o.conn == conn && o.machines != r) {
            o.machines = r;
            if let Some(w) = o.world {
                self.broadcast(w, &text(json!({ "t": "ride", "id": id, "r": r })));
            }
        }
    }

    /// A player changed clothes: everyone else in their world sees it.
    fn wear(&mut self, id: i64, conn: u64, look: Look) {
        if let Some(o) = self.online.get_mut(&id).filter(|o| o.conn == conn && o.look != Some(look)) {
            o.look = Some(look);
            if let Some(w) = o.world {
                let msg = text(json!({ "t": "look", "id": id, "look": look }));
                self.worlds[w].iter().filter(|m| **m != id).for_each(|m| self.tell(*m, &msg));
            }
        }
    }

    fn purse(&mut self, id: i64, now: Instant) -> bool {
        self.purses.entry(id).or_insert_with(|| Bucket::new(PAID_AT_ONCE, 1.0 / 45.0)).take(now)
    }

    fn say(&self, id: i64, conn: u64, phrase: u32) {
        if let Some(w) = self.world_of(id, conn) {
            self.broadcast(w, &text(json!({ "t": "said", "id": id, "phrase": phrase })));
        }
    }

    fn world_of(&self, id: i64, conn: u64) -> Option<usize> {
        self.on(id, conn).and_then(|o| o.world)
    }

    /// One `snap` per player: everyone else in their world who has sent a pose.
    fn snaps(&self) {
        let mut entries: Vec<(i64, String)> = Vec::new();
        for members in &self.worlds {
            entries.clear();
            for id in members {
                if let Some([x, y, z, h, v, s, e]) = self.online.get(id).and_then(|o| o.pose) {
                    entries.push((*id, format!("[{id},{x},{y},{z},{h},{v},{s},{e}]")));
                }
            }
            for to in members {
                let Some(o) = self.online.get(to) else { continue };
                let mut snap = String::with_capacity(32 + entries.len() * 48);
                snap.push_str(r#"{"t":"snap","players":["#);
                for (i, (_, entry)) in entries.iter().filter(|(id, _)| id != to).enumerate() {
                    if i > 0 {
                        snap.push(',');
                    }
                    snap.push_str(entry);
                }
                snap.push_str("]}");
                let _ = o.outbox.try_send(snap.into());
            }
        }
    }
}

/// Client → server messages (the spec's protocol table).
#[derive(Deserialize)]
#[serde(tag = "t", rename_all = "lowercase")]
enum In {
    Register { name: String, password: String },
    Login { name: String, password: String },
    Resume { token: String },
    Worlds {},
    Join { world: String },
    /// `r`: which two-wheeler and car they have (older pages don't say).
    Pose { x: f64, y: f64, z: f64, h: f64, v: f64, s: f64, e: f64, #[serde(default)] r: u8 },
    Say { phrase: u32 },
    Score {
        game: String,
        time: f64,
        #[serde(default)]
        rings: f64,
        total: Option<f64>,
        /// Paragliding: metres climbed over the take-off, and landed from the target.
        gain: Option<f64>,
        dist: Option<f64>,
    },
    Board { game: String },
    // The places' games (docs/specs/place-games.md)
    Rooms {},
    Sit {
        game: String,
        room: Option<u32>,
        #[serde(default)]
        watch: bool,
    },
    Play { m: Vec<u8> },
    Again {},
    Rise {},
    Invite { id: i64 },
    Fly {},
    /// Where the player's kite is, ten times a second while a round lasts.
    Kite { x: f64, y: f64 },
    /// `lost`: the ticks at which other players cut the kite.
    Flown { log: String, #[serde(default)] lost: Vec<u32> },
    Passport { stamps: Vec<(String, i64)> },
    Stamp { stamp: String },
    Look { look: Look },
}

/// A token bucket: `cap` at once, refilled at `rate` per second.
struct Bucket {
    tokens: f64,
    cap: f64,
    rate: f64,
    at: Instant,
}

impl Bucket {
    fn new(cap: f64, rate: f64) -> Self {
        Bucket { tokens: cap, cap, rate, at: Instant::now() }
    }

    fn take(&mut self, now: Instant) -> bool {
        self.tokens = (self.tokens + now.saturating_duration_since(self.at).as_secs_f64() * self.rate).min(self.cap);
        self.at = now;
        let ok = self.tokens >= 1.0;
        if ok {
            self.tokens -= 1.0;
        }
        ok
    }
}

#[derive(Clone, Copy)]
enum Kind {
    Pose,
    Say,
    Score,
    Auth,
    Other,
    Stamp,
    Kite,
}

/// One connection's state.
struct Conn {
    shared: Arc<Shared>,
    id: u64,
    /// `(player id, name)` once signed in.
    me: Option<(i64, String)>,
    /// What the hub sends this player; `None` until signed in.
    outbox: Option<mpsc::Receiver<Utf8Bytes>>,
    /// Set when the connection must close.
    closing: Option<&'static str>,
    /// The round of kites this player is flying: its seed, and when it began.
    kites: Option<(u32, Instant)>,
    limits: [Bucket; 7],
    /// Bad or over-limit messages: a burst of 50, then 2 a second, before the connection closes.
    strikes: Bucket,
}

fn error(code: &str, message: &str) -> Value {
    json!({ "t": "error", "code": code, "message": message })
}

fn slow_down() -> Value {
    error("rate", "Slow down a little.")
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T, Fail> + Send + 'static) -> Result<T, Fail> {
    tokio::task::spawn_blocking(f).await?
}

impl Conn {
    fn new(shared: Arc<Shared>, id: u64) -> Self {
        Conn {
            shared,
            id,
            me: None,
            outbox: None,
            closing: None,
            kites: None,
            limits: [
                Bucket::new(20.0, 20.0),       // poses: 20 a second
                Bucket::new(1.0, 1.0 / 1.5),   // phrases: one per 1.5 s
                Bucket::new(1.0, 1.0 / 15.0),  // scores: one per 15 s
                Bucket::new(3.0, 1.0),         // sign-ins: one a second
                Bucket::new(10.0, 5.0),        // worlds, join, board, rooms, passport
                Bucket::new(4.0, 0.2),         // stamps: one per 5 s, a few at once
                Bucket::new(20.0, 12.0),       // kites: ten a second
            ],
            strikes: Bucket::new(50.0, 2.0),
        }
    }

    fn strike(&mut self, now: Instant) {
        if !self.strikes.take(now) {
            self.closing = Some("too many bad messages");
        }
    }

    /// True (and a strike) if this message is over its rate limit.
    fn limited(&mut self, kind: Kind, now: Instant) -> bool {
        let over = !self.limits[kind as usize].take(now);
        if over {
            self.strike(now);
        }
        over
    }

    fn player(&self) -> Option<i64> {
        self.me.as_ref().map(|m| m.0)
    }

    async fn db<T: Send + 'static>(&self, f: impl FnOnce(&Db) -> Result<T, Fail> + Send + 'static) -> Result<T, Fail> {
        let db = self.shared.db.clone();
        blocking(move || f(&db)).await
    }

    /// Runs `f` on the hashing thread.
    async fn hash<T: Send + 'static>(&self, f: impl FnOnce() -> T + Send + 'static) -> Result<T, Fail> {
        let (tx, rx) = tokio::sync::oneshot::channel();
        let job: Job = Box::new(move || {
            let _ = tx.send(f());
        });
        self.shared.hasher.send(job).map_err(|_| "the hashing thread has stopped")?;
        Ok(rx.await?)
    }

    /// Replies to one text message. Bad input never panics: it is dropped and counted.
    async fn handle(&mut self, text: &str) -> Vec<Value> {
        let now = Instant::now();
        let Ok(msg) = serde_json::from_str::<In>(text) else {
            self.strike(now);
            return vec![];
        };
        match self.act(msg, now).await {
            Ok(replies) => replies,
            Err(e) => {
                log!("#{} server error: {e}", self.id);
                vec![error("server", "Something went wrong on the server. Please try again.")]
            }
        }
    }

    async fn act(&mut self, msg: In, now: Instant) -> Result<Vec<Value>, Fail> {
        let not_signed_in = || Ok(vec![error("not_signed_in", "Please sign in first.")]);
        let no_world = || Ok(vec![error("no_world", "Join a world first.")]);
        match msg {
            In::Register { name, password } => {
                if self.limited(Kind::Auth, now) {
                    return Ok(vec![slow_down()]);
                }
                if !rules::name_ok(&name) {
                    return Ok(vec![error("bad_name", "Names are 3 to 16 letters, digits or _, and must be friendly.")]);
                }
                if !rules::password_ok(&password) {
                    return Ok(vec![error("bad_password", "Passwords need at least 8 characters.")]);
                }
                let hash = self.hash(move || db::hash_password(&password)).await??;
                let n = name.clone();
                match self.db(move |db| db.create_player(&n, &hash)).await? {
                    Some(id) => {
                        log!("#{} registered {name} (player {id})", self.id);
                        self.sign_in(id, name, None).await
                    }
                    None => Ok(vec![error("name_taken", "That name is taken. Try another one.")]),
                }
            }
            In::Login { name, password } => {
                if self.limited(Kind::Auth, now) {
                    return Ok(vec![slow_down()]);
                }
                if let Some((id, name, hash)) = self.db(move |db| db.find_player(&name)).await?
                    && self.hash(move || db::password_matches(&password, &hash)).await?
                {
                    return self.sign_in(id, name, None).await;
                }
                Ok(vec![error("bad_login", "Wrong name or password.")])
            }
            In::Resume { token } => {
                if self.limited(Kind::Auth, now) {
                    return Ok(vec![slow_down()]);
                }
                let t = token.clone();
                match self.db(move |db| db.resume(&t)).await? {
                    Some((id, name)) => self.sign_in(id, name, Some(token)).await,
                    None => Ok(vec![error("bad_login", "Your session has ended. Please sign in again.")]),
                }
            }
            In::Worlds {} => {
                if self.limited(Kind::Other, now) {
                    return Ok(vec![slow_down()]);
                }
                let hub = self.shared.hub();
                let list: Vec<Value> = (self.shared.content.worlds.iter().zip(&hub.worlds))
                    .map(|(id, members)| json!({ "id": id, "players": members.len(), "cap": CAP }))
                    .collect();
                Ok(vec![json!({ "t": "worlds", "list": list })])
            }
            In::Join { world } => {
                let Some(id) = self.player() else { return not_signed_in() };
                if self.limited(Kind::Other, now) {
                    return Ok(vec![slow_down()]);
                }
                let Some(w) = self.shared.content.worlds.iter().position(|w| *w == world) else {
                    return Ok(vec![error("no_world", "There is no world by that name.")]);
                };
                match self.shared.hub().join(id, self.id, w, &world) {
                    Ok(()) => {
                        log!("#{} joined {world}", self.id);
                        Ok(vec![])
                    }
                    Err(code) => Ok(vec![error(code, "That world is full. Try another one.")]),
                }
            }
            In::Pose { x, y, z, h, v, s, e, r } => {
                // Over the limit or before sign-in, poses are just dropped: no reply at 10 Hz.
                if !self.limited(Kind::Pose, now)
                    && let Some(id) = self.player()
                {
                    match rules::pose([x, y, z, h, v, s, e]) {
                        Some(pose) => {
                            let mut hub = self.shared.hub();
                            hub.pose(id, self.id, pose);
                            hub.machines(id, self.id, r);
                        }
                        None => self.strike(now),
                    }
                }
                Ok(vec![])
            }
            In::Say { phrase } => {
                let Some(id) = self.player() else { return not_signed_in() };
                if !self.shared.content.phrases.contains(&phrase) {
                    self.strike(now);
                    return Ok(vec![]); // only phrases from content/phrases.json, anything else silently dropped
                }
                if self.limited(Kind::Say, now) {
                    return Ok(vec![slow_down()]);
                }
                self.shared.hub().say(id, self.id, phrase);
                Ok(vec![])
            }
            In::Score { game, time, rings, total, gain, dist } => {
                let Some(id) = self.player() else { return not_signed_in() };
                let run = match game.as_str() {
                    rules::RING_FLIGHT => rules::ring_flight(rings, time, total),
                    rules::PARAGLIDING => {
                        let seen = self.shared.hub().end_glide(id, self.id, time, gain.unwrap_or(f64::NAN));
                        // No target distance: it counts as far off.
                        seen.and_then(|(time, gain)| rules::glide(time, gain, dist.unwrap_or(10_000.0)))
                    }
                    _ => None,
                };
                let Some(run) = run else {
                    self.strike(now);
                    log!("#{} rejected {game}: {rings} rings in {time} s (course {total:?})", self.id);
                    return Ok(vec![error("bad_score", "That run doesn't add up.")]);
                };
                if self.limited(Kind::Score, now) {
                    return Ok(vec![slow_down()]);
                }
                let Some(w) = self.shared.hub().world_of(id, self.id) else { return no_world() };
                let world = self.shared.content.worlds[w].clone();
                let g = game.clone();
                let (paid, total, top) = self
                    .db(move |db| {
                        let (paid, total) = db.record(id, &world, &g, &run)?;
                        Ok((paid, total, db.board(&world, &g)?))
                    })
                    .await?;
                log!("#{} {game}: {} rings in {} s, paid {paid}, now {total} rupees", self.id, run.rings, run.time);
                Ok(vec![json!({ "t": "rupees", "total": total, "delta": paid, "why": game }), board(&game, top)])
            }
            In::Look { look } => {
                let Some(id) = self.player() else { return not_signed_in() };
                if look.iter().zip(&self.shared.content.looks).any(|(n, of)| n >= of) {
                    self.strike(now);
                    return Ok(vec![]); // only what content/wardrobe.json has
                }
                if self.limited(Kind::Other, now) {
                    return Ok(vec![slow_down()]);
                }
                self.shared.hub().wear(id, self.id, look);
                Ok(vec![])
            }
            In::Board { game } => {
                let Some(id) = self.player() else { return not_signed_in() };
                if self.limited(Kind::Other, now) {
                    return Ok(vec![slow_down()]);
                }
                let Some(w) = self.shared.hub().world_of(id, self.id) else { return no_world() };
                let world = self.shared.content.worlds[w].clone();
                let g = game.clone();
                let top = self.db(move |db| db.board(&world, &g)).await?;
                Ok(vec![board(&game, top)])
            }
            msg @ (In::Rooms {} | In::Sit { .. } | In::Play { .. } | In::Again {} | In::Rise {} | In::Invite { .. }) => {
                let Some((id, name)) = self.me.clone() else { return not_signed_in() };
                // Getting up always counts: the other player is waiting.
                if self.limited(Kind::Other, now) && !matches!(msg, In::Rise {}) {
                    return Ok(vec![slow_down()]);
                }
                let mut hub = self.shared.hub();
                let Some(w) = hub.world_of(id, self.id) else { return no_world() };
                let out = match msg {
                    In::Rooms {} => return Ok(vec![hub.rooms.list(w)]),
                    In::Sit { game, room, watch } => match hub.rooms.sit(id, &name, w, &game, room, watch, now) {
                        Ok(out) => out,
                        Err(code) => return Ok(vec![error(code, "That game has ended.")]),
                    },
                    In::Play { m } => hub.rooms.play(id, &m, now),
                    In::Again {} => hub.rooms.again(id, now),
                    In::Invite { id: to } => {
                        if let Some(room) = hub.rooms.call(id, now) {
                            let msg = text(json!({ "t": "invited", "room": room, "game": rooms::BAGHCHAL, "name": name }));
                            hub.worlds[w].iter().filter(|m| **m != id && (to == 0 || to == **m)).for_each(|m| hub.tell(*m, &msg));
                        }
                        return Ok(vec![]);
                    }
                    _ => hub.rooms.rise(id, now),
                };
                let due = hub.deliver(out);
                drop(hub);
                self.shared.pay(due);
                Ok(vec![])
            }
            In::Kite { x, y } => {
                let Some(id) = self.player() else { return not_signed_in() };
                if self.limited(Kind::Kite, now) {
                    return Ok(vec![]);
                }
                let mut hub = self.shared.hub();
                if hub.on(id, self.id).is_some() {
                    for (to, msg) in hub.skies.kite(id, x, y, now) {
                        hub.tell(to, &text(msg));
                    }
                }
                Ok(vec![])
            }
            msg @ (In::Fly {} | In::Flown { .. }) => {
                let Some(player) = self.player() else { return not_signed_in() };
                if self.limited(Kind::Other, now) {
                    return Ok(vec![slow_down()]);
                }
                let Some(world) = self.shared.hub().world_of(player, self.id) else { return no_world() };
                let In::Flown { log, lost } = msg else {
                    let seed = getrandom::u32()?;
                    self.kites = Some((seed, now));
                    self.shared.hub().skies.begin(player, world, now);
                    return Ok(vec![json!({ "t": "fly", "seed": seed, "sky": true })]);
                };
                let (won, times) = self.shared.hub().skies.end(player);
                let began = self.kites.take().filter(|(_, began)| now.duration_since(*began) >= changa::LASTS && lost.len() <= times as usize);
                let flown = began.and_then(|(seed, _)| changa::replay(seed, &log, &lost)).map(|(cuts, _)| cuts + won);
                let Some(cuts) = flown else { return Ok(vec![error("bad_score", "That round can't be counted.")]) };
                if cuts > 0 {
                    self.shared.pay(vec![Due { player, world, game: changa::CHANGA, rupees: changa::pays(cuts), most: changa::DAY }]);
                }
                Ok(vec![])
            }
            In::Passport { stamps } => {
                let Some(id) = self.player() else { return not_signed_in() };
                if self.limited(Kind::Other, now) {
                    return Ok(vec![slow_down()]);
                }
                // The page's own copy, from playing alone: kept (each id once at most), never paid for.
                let known = &self.shared.content.stamps;
                let from = db::now() - LONGEST_AGO;
                let mine: Vec<_> = (stamps.into_iter().take(known.len()))
                    .filter(|(stamp, _)| known.contains_key(stamp))
                    .map(|(stamp, at)| (stamp, at.clamp(from, db::now())))
                    .collect();
                let (all, best) = self
                    .db(move |db| {
                        db.merge_stamps(id, &mine)?;
                        Ok((db.stamps(id)?, db.best(id, rules::RING_FLIGHT)?))
                    })
                    .await?;
                Ok(vec![json!({ "t": "passport", "stamps": all, "best": best })])
            }
            In::Stamp { stamp } => {
                let Some(id) = self.player() else { return not_signed_in() };
                let seen = self.shared.hub().on(id, self.id).and_then(|o| o.pose.zip(o.ride));
                let rupees = match (self.shared.content.stamps.get(&stamp), seen) {
                    (Some(s), Some((pose, ride))) if s.plausible(pose) && (s.near.is_empty() || ride.real()) => s.rupees,
                    _ => {
                        self.strike(now);
                        return Ok(vec![error("bad_stamp", "That stamp isn't given here.")]);
                    }
                };
                if self.limited(Kind::Stamp, now) || (rupees > 0 && !self.shared.hub().purse(id, now)) {
                    return Ok(vec![]); // the page asks again while the player is there
                }
                let s = stamp.clone();
                let (total, n) = self.db(move |db| Ok((db.pay_stamp(id, &s, rupees)?, db.stamp_count(id)?))).await?;
                self.shared.hub().stamps(id, self.id, n);
                let mut replies = vec![json!({ "t": "stamped", "stamp": stamp })];
                if let Some(total) = total
                    && rupees > 0
                {
                    log!("#{} stamp {stamp}, paid {rupees}, now {total} rupees", self.id);
                    replies.push(json!({ "t": "rupees", "total": total, "delta": rupees, "why": "stamp" }));
                }
                Ok(replies)
            }
        }
    }

    /// Signs in on this connection (signing out whoever was here before): `welcome` and `rupees`.
    async fn sign_in(&mut self, id: i64, name: String, token: Option<String>) -> Result<Vec<Value>, Fail> {
        let token = match token {
            Some(token) => token,
            None => self.db(move |db| db.new_session(id)).await?,
        };
        let (rupees, stamps) = self.db(move |db| Ok((db.rupees(id)?, db.stamp_count(id)?))).await?;
        let (tx, rx) = mpsc::channel(OUTBOX);
        {
            let mut hub = self.shared.hub();
            if let Some((old, _)) = self.me.take() {
                hub.sign_out(old, self.id);
            }
            hub.sign_in(id, name.clone(), self.id, stamps, tx);
        }
        self.outbox = Some(rx);
        log!("#{} signed in as {name} (player {id})", self.id);
        let welcome = json!({ "t": "welcome", "id": id, "name": name, "token": token, "rupees": rupees });
        self.me = Some((id, name));
        Ok(vec![welcome, json!({ "t": "rupees", "total": rupees, "delta": 0, "why": "welcome" })])
    }
}

fn board(game: &str, top: Vec<(String, f64, u32)>) -> Value {
    json!({ "t": "board", "game": game, "top": top })
}

async fn send(ws: &mut WebSocketStream<TcpStream>, msg: Message) -> Result<(), ()> {
    match timeout(WRITE_TIMEOUT, ws.send(msg)).await {
        Ok(Ok(())) => Ok(()),
        _ => Err(()),
    }
}

/// The next message from the hub, or never before sign-in. `None` means a newer sign-in took over.
async fn from_hub(outbox: &mut Option<mpsc::Receiver<Utf8Bytes>>) -> Option<Utf8Bytes> {
    match outbox {
        Some(rx) => rx.recv().await,
        None => std::future::pending().await,
    }
}

async fn connection(shared: Arc<Shared>, stream: TcpStream, addr: SocketAddr, id: u64, mut stop: watch::Receiver<()>) {
    let config = WebSocketConfig::default()
        .read_buffer_size(MAX_MESSAGE)
        .max_message_size(Some(MAX_MESSAGE))
        .max_frame_size(Some(MAX_MESSAGE));
    let mut ws = match timeout(Duration::from_secs(10), tokio_tungstenite::accept_async_with_config(stream, Some(config))).await {
        Ok(Ok(ws)) => ws,
        Ok(Err(e)) => return log!("#{id} {addr}: handshake failed: {e}"),
        Err(_) => return log!("#{id} {addr}: handshake timed out"),
    };
    log!("#{id} {addr}: connected");
    let mut c = Conn::new(shared, id);
    let mut ping = tokio::time::interval_at(tokio::time::Instant::now() + PING, PING);
    let mut quiet = 0;
    let why: &'static str = 'conn: loop {
        tokio::select! {
            incoming = ws.next() => {
                quiet = 0;
                match incoming {
                    Some(Ok(Message::Text(msg))) => {
                        for reply in c.handle(&msg).await {
                            if send(&mut ws, Message::Text(text(reply))).await.is_err() {
                                break 'conn "connection lost";
                            }
                        }
                        if let Some(why) = c.closing {
                            break why;
                        }
                    }
                    Some(Ok(Message::Binary(_))) => {
                        c.strike(Instant::now());
                        if let Some(why) = c.closing {
                            break why;
                        }
                    }
                    Some(Ok(Message::Close(_))) | None => break "closed by the client",
                    Some(Ok(_)) => {} // ping, pong
                    Some(Err(e)) => {
                        log!("#{id} {addr}: {e}");
                        break "bad frame";
                    }
                }
            }
            out = from_hub(&mut c.outbox) => match out {
                Some(msg) => if send(&mut ws, Message::Text(msg)).await.is_err() { break "connection lost" },
                None => {
                    c.me = None; // the newer connection owns the player now
                    break "signed in elsewhere";
                }
            },
            _ = ping.tick() => {
                quiet += 1;
                if quiet > 2 {
                    break "idle";
                }
                if send(&mut ws, Message::Ping(Default::default())).await.is_err() {
                    break "connection lost";
                }
            }
            _ = stop.changed() => break "server shutting down",
        }
    };
    if let Some((player, _)) = &c.me {
        c.shared.hub().sign_out(*player, id);
    }
    log!("#{id} {addr}: disconnected ({why})");
    let code = match why {
        "server shutting down" => CloseCode::Away,
        "too many bad messages" => CloseCode::Policy,
        _ => CloseCode::Normal,
    };
    let _ = timeout(Duration::from_secs(1), ws.close(Some(CloseFrame { code, reason: why.into() }))).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_lists_worlds_and_phrases() {
        let c = Content::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content")).unwrap();
        assert_eq!(c.worlds[0], "phewa");
        assert_eq!(c.worlds.len(), 6);
        for said in [1, 22, 68] {
            assert!(c.phrases.contains(&said), "{said}");
        }
        assert!(c.stamps["tal-barahi"].near[0].2 > 50.0 && c.stamps["namaste"].near.len() > 3);
        for never in [0, 7, 9999] {
            assert!(!c.phrases.contains(&never), "{never}");
        }
    }

    #[test]
    fn a_flight_counts_once_and_only_as_the_poses_showed_it() {
        let (outbox, _rx) = mpsc::channel(4);
        let mut hub = Hub { online: HashMap::new(), worlds: vec![vec![]], rooms: Rooms::default(), skies: changa::Skies::default(), purses: HashMap::new(), started: Instant::now() };
        hub.sign_in(1, "Asha".into(), 7, 0, outbox);
        hub.join(1, 7, 0, "phewa").unwrap();
        let pose = |y: f64, v: f64| [0.0, y, 0.0, 0.0, v, 10.0, 0.0];
        hub.pose(1, 7, pose(1455.0, 3.0));
        assert_eq!(hub.end_glide(1, 7, 600.0, 90.0), None, "never flew");
        for y in [1455.0, 1510.0, 900.0] {
            hub.pose(1, 7, pose(y, 5.0));
        }
        let (time, gain) = hub.end_glide(1, 7, 600.0, 900.0).unwrap();
        assert!(time < 3.0 && gain == 65.0, "{time} s, {gain} m");
        assert_eq!(hub.end_glide(1, 7, 600.0, 90.0), None, "once");
    }

    #[test]
    fn buckets_refill_over_time() {
        let t = Instant::now();
        let mut b = Bucket { tokens: 1.0, cap: 1.0, rate: 1.0 / 1.5, at: t };
        assert!(b.take(t));
        assert!(!b.take(t + Duration::from_millis(1400)));
        assert!(b.take(t + Duration::from_millis(2900)));
    }
}
