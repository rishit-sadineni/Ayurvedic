//! Ayurvedic Rust Backend crate root.

pub mod agents;
pub mod api;
pub mod config;
pub mod context;
pub mod db;
pub mod knowledge;
pub mod llm;
pub mod logging;
pub mod models;
pub mod multi_plant;
pub mod ood_local;
pub mod orchestrator;
pub mod presentation;
pub mod qa;
pub mod rag;
pub mod symptoms;
pub mod tools;

use std::sync::Arc;

use axum::Router;
use tower_http::cors::{Any, CorsLayer};
use tower_http::services::ServeDir;

use crate::api::routes::build_api_router;
use crate::config::AppConfig;
use crate::db::Database;
use crate::knowledge::KnowledgeBase;
use crate::models::bioclip::BioClipEngine;
use crate::models::plant_domain::PlantDomainEngine;
use crate::models::skin::SkinEngine;
use crate::orchestrator::Orchestrator;

pub async fn build_app_state(
    cfg: AppConfig,
    in_memory_db: bool,
    load_models: bool,
) -> Arc<Orchestrator> {
    let db = if in_memory_db {
        Database::connect_in_memory()
            .await
            .expect("in-memory sqlite")
    } else {
        Database::connect(&cfg.sqlite_path)
            .await
            .expect("sqlite connection")
    };

    let kb = Arc::new(KnowledgeBase::load(&cfg));
    if !kb.symptom_catalog.is_empty() {
        if let Err(e) = db.sync_symptom_catalog(&kb.symptom_catalog).await {
            tracing::warn!("Failed to sync symptom catalog to SQLite: {e}");
        }
    }

    let skin_engine = if load_models {
        let _ = crate::models::get_or_init_ort_env(&cfg.bioclip_onnx_dir);
        match SkinEngine::load(&cfg.skin_onnx_dir) {
            Ok(eng) => Some(Arc::new(eng)),
            Err(e) => {
                tracing::warn!("SkinEngine not loaded: {e}");
                None
            }
        }
    } else {
        None
    };

    let domain_engine = if load_models {
        let _ = crate::models::get_or_init_ort_env(&cfg.bioclip_onnx_dir);
        match PlantDomainEngine::load(&cfg.bioclip_onnx_dir) {
            Ok(eng) => Some(Arc::new(eng)),
            Err(e) => {
                tracing::warn!("PlantDomainEngine not loaded: {e}");
                None
            }
        }
    } else {
        None
    };

    let bioclip_engine = if load_models {
        let zs_dir = cfg.real_ayurvedic_datasets_dir.join("zero_shot_index");
        match BioClipEngine::load_with_zero_shot(&cfg.bioclip_onnx_dir, Some(&zs_dir)) {
            Ok(eng) => Some(Arc::new(eng)),
            Err(e) => {
                tracing::warn!("BioClipEngine not loaded: {e}");
                None
            }
        }
    } else {
        None
    };

    Arc::new(Orchestrator::new_with_domain(
        cfg,
        db,
        kb,
        skin_engine,
        bioclip_engine,
        domain_engine,
    ))
}

pub fn build_router(state: Arc<Orchestrator>) -> Router {
    let frontend_dir = state.config.frontend_dir.clone();
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let mut router = build_api_router(state).layer(cors);
    if frontend_dir.is_dir() {
        router = router.nest_service("/static", ServeDir::new(frontend_dir));
    }
    router
}
