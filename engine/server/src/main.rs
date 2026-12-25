//! `saptara-server`: the shared-world server (docs/specs/shared-world.md). `npm run server` runs it.

use std::path::PathBuf;
use std::process::ExitCode;

use saptara_server::{Config, log, serve};

const USAGE: &str = "usage: saptara-server [--port 7810] [--content content] [--db engine/server/saptara.db]";

#[tokio::main]
async fn main() -> ExitCode {
    let mut port: u16 = 7810;
    let mut config = Config { content: PathBuf::from("content"), db: PathBuf::from("engine/server/saptara.db") };
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        match (flag.as_str(), args.next()) {
            ("--port", Some(v)) if v.parse::<u16>().is_ok() => port = v.parse().unwrap_or(port),
            ("--content", Some(v)) => config.content = v.into(),
            ("--db", Some(v)) => config.db = v.into(),
            ("--help" | "-h", _) => {
                println!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            _ => {
                eprintln!("{USAGE}");
                return ExitCode::FAILURE;
            }
        }
    }
    let listener = match tokio::net::TcpListener::bind(("0.0.0.0", port)).await {
        Ok(l) => l,
        Err(e) => {
            log!("cannot listen on port {port}: {e}");
            return ExitCode::FAILURE;
        }
    };
    match serve(listener, config, shutdown()).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            log!("{e}");
            ExitCode::FAILURE
        }
    }
}

/// Ctrl+C, or SIGTERM from a process manager.
async fn shutdown() {
    #[cfg(unix)]
    if let Ok(mut term) = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = term.recv() => {}
        }
        return;
    }
    let _ = tokio::signal::ctrl_c().await;
}
