//! Axum HTTP server entrypoint for the AUSHIQ (Nature Meets Intelligence) Rust backend.

use ayurvedic_rust_backend::config::AppConfig;
use ayurvedic_rust_backend::{build_app_state, build_router};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let cfg = AppConfig::from_env();
    let addr = format!("{}:{}", cfg.host, cfg.port);
    tracing::info!(
        "Loading datasets and ONNX models from {}",
        cfg.project_root.display()
    );

    let state = build_app_state(cfg, false, true).await;
    tracing::info!(
        "Loaded {} plant species, {} leaf metadata rows, {} symptom records | skin_onnx={} | bioclip_onnx={}",
        state.kb.species.len(),
        state.kb.unique_leaf_count,
        state.kb.symptoms.len(),
        state.skin_engine.is_some(),
        state.bioclip_engine.is_some(),
    );

    let app = build_router(state);
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .expect("bind TCP listener");
    tracing::info!("Rust Axum backend listening on http://{addr}");
    axum::serve(listener, app).await.expect("axum serve");
}
