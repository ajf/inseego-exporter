//! inseego-exporter: scrapes an Inseego FX2000-series gateway on each
//! Prometheus scrape.
//!
//! Configuration (environment):
//!   INSEEGO_URL      gateway base URL      (default http://192.168.1.1)
//!   LISTEN_ADDR      listen address        (default 0.0.0.0:9858)
//!   TIMEOUT_SECONDS  per-request timeout   (default 8)

use axum::{Router, extract::State, http::header, response::IntoResponse, routing::get};
use inseego_exporter::{device::Device, metrics::render};
use std::time::Duration;

fn env_or(key: &str, default: &str) -> String {
    std::env::var(key).unwrap_or_else(|_| default.to_string())
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();

    let url = env_or("INSEEGO_URL", "http://192.168.1.1");
    let listen = env_or("LISTEN_ADDR", "0.0.0.0:9858");
    let timeout: u64 = env_or("TIMEOUT_SECONDS", "8").parse()?;
    let device = Device::new(&url, Duration::from_secs(timeout))?;

    let app = Router::new()
        .route("/metrics", get(metrics))
        .route("/", get(|| async { "inseego-exporter: see /metrics\n" }))
        .with_state(device);

    let listener = tokio::net::TcpListener::bind(&listen).await?;
    tracing::info!(%listen, %url, "serving");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown())
        .await?;
    Ok(())
}

/// SIGTERM or Ctrl-C. In a scratch container the binary is PID 1, which
/// ignores SIGTERM unless it handles it, so `podman stop` would hang to its
/// kill timeout without this.
async fn shutdown() {
    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        .expect("install SIGTERM handler");
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        _ = term.recv() => {}
    }
}

async fn metrics(State(device): State<Device>) -> impl IntoResponse {
    let scrape = device.scrape().await;
    (
        [(
            header::CONTENT_TYPE,
            "text/plain; version=0.0.4; charset=utf-8",
        )],
        render(&scrape),
    )
}
