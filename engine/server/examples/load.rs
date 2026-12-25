//! A load test for a running server: N players register, join worlds (40 each), send poses at
//! 10 Hz and measure how long a pose takes to come back in the others' snapshots.
//!
//! cargo run --release -p saptara-server --example load -- [--url ws://127.0.0.1:7810] [--clients 40] [--secs 60] [--lurkers 0]

use std::sync::Arc;
use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::sync::Barrier;
use tokio_tungstenite::tungstenite::Message;

const WORLDS: [&str; 6] = ["phewa", "machhapuchhre", "sarangkot", "begnas", "annapurna", "seti"];

#[derive(Default)]
struct Seen {
    snaps: u64,
    entries: u64,
    /// Pose-to-snapshot delays in ms.
    delays: Vec<f64>,
}

#[tokio::main]
async fn main() {
    let (mut url, mut clients, mut secs, mut lurkers) = ("ws://127.0.0.1:7810".to_string(), 40usize, 60u64, 0usize);
    let mut args = std::env::args().skip(1);
    while let (Some(flag), Some(v)) = (args.next(), args.next()) {
        match flag.as_str() {
            "--url" => url = v,
            "--clients" => clients = v.parse().expect("--clients N"),
            "--secs" => secs = v.parse().expect("--secs S"),
            // The last L clients send poses but never read, like a stalled tab.
            "--lurkers" => lurkers = v.parse().expect("--lurkers L"),
            _ => panic!("unknown flag {flag}"),
        }
    }
    let tag = std::process::id() % 10_000;
    let start = Instant::now();
    let ready = Arc::new(Barrier::new(clients));
    let readers = clients - lurkers;
    let runs: Vec<_> = (0..clients)
        .map(|i| {
            let (name, world) = (format!("ld{tag}_{i}"), WORLDS[i / 40 % 6]);
            tokio::spawn(player(url.clone(), name, world, ready.clone(), start, secs, i < readers))
        })
        .collect();
    let mut all = Seen::default();
    for run in runs {
        let seen = run.await.expect("player task");
        all.snaps += seen.snaps;
        all.entries += seen.entries;
        all.delays.extend(seen.delays);
    }
    all.delays.sort_by(f64::total_cmp);
    let pct = |p: f64| all.delays.get(((all.delays.len() as f64 * p) as usize).min(all.delays.len().saturating_sub(1))).copied().unwrap_or(f64::NAN);
    println!(
        "{clients} clients ({lurkers} not reading), {secs} s: {:.2} snaps/s per reader, {:.1} players per snap, pose-to-snap delay ms: mean {:.1}, p50 {:.1}, p99 {:.1}, max {:.1}",
        all.snaps as f64 / readers.max(1) as f64 / secs as f64,
        all.entries as f64 / all.snaps.max(1) as f64,
        all.delays.iter().sum::<f64>() / all.delays.len().max(1) as f64,
        pct(0.5),
        pct(0.99),
        pct(1.0),
    );
}

async fn player(url: String, name: String, world: &'static str, ready: Arc<Barrier>, start: Instant, secs: u64, reads: bool) -> Seen {
    let (mut ws, _) = tokio_tungstenite::connect_async(&url).await.expect("connect");
    let mut say = async |v: Value| ws.send(Message::Text(v.to_string().into())).await.expect("send");
    say(json!({ "t": "register", "name": name, "password": "load-test-pass" })).await;
    say(json!({ "t": "join", "world": world })).await;
    // Wait for `joined`, so everyone starts posing at once.
    while let Some(Ok(msg)) = ws.next().await {
        if msg.to_text().is_ok_and(|t| t.contains(r#""t":"joined""#)) {
            break;
        }
        if msg.to_text().is_ok_and(|t| t.contains(r#""t":"error""#)) {
            panic!("{name}: {msg}");
        }
    }
    ready.wait().await;
    let mut seen = Seen::default();
    let end = Instant::now() + Duration::from_secs(secs);
    let mut tick = tokio::time::interval(Duration::from_millis(100));
    loop {
        tokio::select! {
            _ = tick.tick() => {
                if Instant::now() >= end {
                    break;
                }
                // x carries the send time in ms, so whoever sees it knows how old it is.
                let ms = start.elapsed().as_secs_f64() * 1000.0 % 100_000.0;
                let pose = json!({ "t": "pose", "x": ms, "y": 800, "z": 0, "h": 1.0, "v": 3, "s": 1.5, "e": 0 });
                if ws.send(Message::Text(pose.to_string().into())).await.is_err() {
                    println!("{name}: closed by the server");
                    break;
                }
            }
            msg = ws.next(), if reads => {
                let text = match msg {
                    Some(Ok(Message::Text(text))) => text,
                    Some(Ok(_)) => continue,
                    _ => break,
                };
                let v: Value = serde_json::from_str(&text).expect("json");
                if v["t"] == "snap" {
                    let now = start.elapsed().as_secs_f64() * 1000.0 % 100_000.0;
                    let players = v["players"].as_array().expect("players");
                    seen.snaps += 1;
                    seen.entries += players.len() as u64;
                    seen.delays.extend(players.iter().filter_map(|p| p[1].as_f64()).map(|x| now - x).filter(|d| *d >= 0.0));
                }
            }
        }
    }
    let _ = ws.close(None).await;
    seen
}
