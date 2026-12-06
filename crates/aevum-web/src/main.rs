//! Binary entrypoint for the AevumCoP Axum web server.

use std::io::{self, Write};
use std::net::SocketAddr;
use std::process::ExitCode;

use aevum_web::{AppState, build_router};

async fn run() -> Result<(), String> {
    // Default strictly to 127.0.0.1 for local/test safety; Docker sets BIND_ADDR=0.0.0.0:8080.
    let bind_raw = std::env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".to_owned());
    let addr: SocketAddr = bind_raw
        .parse()
        .map_err(|e| format!("invalid BIND_ADDR '{bind_raw}': {e}"))?;

    let web_dir = std::env::var("WEB_DIR").unwrap_or_else(|_| "web".to_owned());
    let vault_addr = std::env::var("AEVUM_VAULT_ADDRESS")
        .unwrap_or_else(|_| "0x0000000000000000000000000000000000000000".to_owned());

    let state = AppState::initialize(vault_addr);
    let app = build_router(state, &web_dir);

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .map_err(|e| format!("failed to bind {addr}: {e}"))?;

    let _ = writeln!(io::stdout().lock(), "AevumCoP listening on http://{addr}");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .map_err(|e| format!("server error: {e}"))
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
}

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            let _ = writeln!(io::stderr().lock(), "error: {err}");
            ExitCode::FAILURE
        }
    }
}
