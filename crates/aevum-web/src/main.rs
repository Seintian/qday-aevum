//! Binary entrypoint for the AevumCoP Axum web server with a zero-dependency
//! built-in `--healthcheck` probe for Distroless containers (no `curl` or shell needed).

use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::process::ExitCode;
use std::time::Duration;

use aevum_web::{AppState, build_router};

fn run_healthcheck() -> Result<(), String> {
    let port = std::env::var("HEALTHCHECK_PORT").unwrap_or_else(|_| "8080".to_owned());
    let target = format!("127.0.0.1:{port}");
    let addr: SocketAddr = target
        .parse()
        .map_err(|e| format!("invalid healthcheck target '{target}': {e}"))?;

    let timeout = Duration::from_secs(2);
    let mut stream =
        TcpStream::connect_timeout(&addr, timeout).map_err(|e| format!("connect failed: {e}"))?;
    stream
        .set_read_timeout(Some(timeout))
        .map_err(|e| format!("read timeout failed: {e}"))?;
    stream
        .set_write_timeout(Some(timeout))
        .map_err(|e| format!("write timeout failed: {e}"))?;

    stream
        .write_all(b"GET /api/health HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
        .map_err(|e| format!("write failed: {e}"))?;

    let mut buf = [0_u8; 64];
    let n = stream
        .read(&mut buf)
        .map_err(|e| format!("read failed: {e}"))?;
    let status_line = std::str::from_utf8(buf.get(..n).unwrap_or_default()).unwrap_or_default();

    if status_line.starts_with("HTTP/1.1 200") || status_line.starts_with("HTTP/1.0 200") {
        Ok(())
    } else {
        Err(format!("unhealthy response: {status_line}"))
    }
}

async fn run_server() -> Result<(), String> {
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

    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await
    .map_err(|e| format!("server error: {e}"))
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
}

fn main() -> ExitCode {
    if std::env::args().nth(1).as_deref() == Some("--healthcheck") {
        return match run_healthcheck() {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                let _ = writeln!(io::stderr().lock(), "healthcheck error: {err}");
                ExitCode::FAILURE
            }
        };
    }

    let rt = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(err) => {
            let _ = writeln!(io::stderr().lock(), "runtime init error: {err}");
            return ExitCode::FAILURE;
        }
    };

    match rt.block_on(run_server()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            let _ = writeln!(io::stderr().lock(), "error: {err}");
            ExitCode::FAILURE
        }
    }
}
