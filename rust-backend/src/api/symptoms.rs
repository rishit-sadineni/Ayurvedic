//! HTTP handlers for standardized multilingual symptom retrieval & classification APIs.
//!
//! Endpoints:
//! - GET  /api/v1/symptoms
//! - GET  /api/v1/symptoms/search?q=...&lang=en|te|hi|all&limit=20
//! - POST /api/v1/symptoms/classify
//! - GET  /api/v1/symptoms/{symptom_id}
//! - GET  /api/v1/symptoms/{symptom_id}/translations
//! - GET  /api/v1/symptoms/{symptom_id}/conditions
//! - GET  /api/v1/symptoms/{symptom_id}/ayurvedic-indications

use std::sync::Arc;

use axum::extract::{Path as AxumPath, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::agents::a1::MAX_TEXT_CHARS;
use crate::orchestrator::Orchestrator;
use crate::symptoms::classify_symptoms;

const MAX_QUERY_CHARS: usize = 200;
const HANDOFF_NOTE: &str = "Symptom-level traditional association only. Pass symptom_id to Pranithi's Ayurvedic Knowledge Engine for formulation, dosage, and safety evaluation.";
const SYMPTOM_DISCLAIMER: &str = "Educational symptom knowledge & normalization API only — NOT a medical diagnosis, treatment recommendation, or prescription.";

#[derive(Debug, Deserialize)]
pub struct ListSymptomsQuery {
    pub q: Option<String>,
    pub lang: Option<String>,
    pub category: Option<String>,
    pub limit: Option<usize>,
    pub offset: Option<usize>,
}

#[derive(Debug, Deserialize)]
pub struct SearchSymptomsQuery {
    pub q: Option<String>,
    pub lang: Option<String>,
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ClassifySymptomsRequest {
    pub text: String,
    pub language_hint: Option<String>,
    #[serde(default = "default_true")]
    pub include_conditions: bool,
    #[serde(default = "default_true")]
    pub include_ayurvedic_indications: bool,
}

fn default_true() -> bool {
    true
}

fn api_error(status: StatusCode, code: &str, message: &str) -> Response {
    (
        status,
        Json(json!({
            "detail": {
                "error": code,
                "message": message,
            }
        })),
    )
        .into_response()
}

fn validate_lang(lang: Option<&str>) -> Result<Option<String>, Response> {
    let Some(raw) = lang else {
        return Ok(None);
    };
    let clean = raw.trim().to_ascii_lowercase();
    if clean.is_empty() || clean == "all" || clean == "auto" {
        return Ok(None);
    }
    if matches!(clean.as_str(), "en" | "te" | "hi") {
        Ok(Some(clean))
    } else {
        Err(api_error(
            StatusCode::BAD_REQUEST,
            "invalid_language",
            &format!("Unsupported language '{raw}'. Allowed values: en, te, hi, all."),
        ))
    }
}

fn validate_symptom_id(raw: &str) -> Result<String, Response> {
    let clean = raw.trim().to_ascii_uppercase();
    if clean.is_empty()
        || clean.len() > 64
        || !clean.starts_with("SYM_")
        || !clean.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "invalid_symptom_id",
            &format!(
                "Invalid symptom_id '{raw}'. Expected standardized format starting with 'SYM_' (alphanumeric and underscores only)."
            ),
        ));
    }
    Ok(clean)
}

fn validate_limit(limit: Option<usize>, default_val: usize) -> Result<usize, Response> {
    let val = limit.unwrap_or(default_val);
    if val == 0 || val > 100 {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "invalid_limit",
            "Parameter 'limit' must be between 1 and 100.",
        ));
    }
    Ok(val)
}

pub async fn list_symptoms(
    State(orch): State<Arc<Orchestrator>>,
    Query(params): Query<ListSymptomsQuery>,
) -> Response {
    let lang = match validate_lang(params.lang.as_deref()) {
        Ok(l) => l,
        Err(resp) => return resp,
    };
    let limit = match validate_limit(params.limit, 60) {
        Ok(l) => l,
        Err(resp) => return resp,
    };
    let offset = params.offset.unwrap_or(0);
    let cat = &orch.kb.symptom_catalog;

    if let Some(q) = params.q.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        if q.chars().count() > MAX_QUERY_CHARS {
            return api_error(
                StatusCode::BAD_REQUEST,
                "invalid_query",
                &format!("Query 'q' exceeds {MAX_QUERY_CHARS} characters."),
            );
        }
        let hits = cat.search(q, lang.as_deref(), limit);
        return Json(json!({
            "query": q,
            "language_filter": lang.unwrap_or_else(|| "all".into()),
            "total_catalog_symptoms": cat.len(),
            "count": hits.len(),
            "results": hits,
            "categories": cat.unique_categories(),
            "schema_version": cat.schema_version,
            "disclaimer": SYMPTOM_DISCLAIMER,
        }))
        .into_response();
    }

    let items = cat.list_filtered(params.category.as_deref(), limit, offset);
    let db_stats = orch.db.db_symptom_stats().await.ok();
    Json(json!({
        "total_catalog_symptoms": cat.len(),
        "offset": offset,
        "limit": limit,
        "count": items.len(),
        "category_filter": params.category,
        "categories": cat.unique_categories(),
        "sqlite_stats": db_stats,
        "symptoms": items,
        "schema_version": cat.schema_version,
        "disclaimer": SYMPTOM_DISCLAIMER,
    }))
    .into_response()
}

pub async fn search_symptoms(
    State(orch): State<Arc<Orchestrator>>,
    Query(params): Query<SearchSymptomsQuery>,
) -> Response {
    let q = params.q.as_deref().map(str::trim).unwrap_or("");
    if q.is_empty() {
        return api_error(
            StatusCode::BAD_REQUEST,
            "missing_query",
            "Query parameter 'q' is required and cannot be empty.",
        );
    }
    if q.chars().count() > MAX_QUERY_CHARS {
        return api_error(
            StatusCode::BAD_REQUEST,
            "invalid_query",
            &format!("Query parameter 'q' exceeds {MAX_QUERY_CHARS} character limit."),
        );
    }
    let lang = match validate_lang(params.lang.as_deref()) {
        Ok(l) => l,
        Err(resp) => return resp,
    };
    let limit = match validate_limit(params.limit, 20) {
        Ok(l) => l,
        Err(resp) => return resp,
    };

    let cat = &orch.kb.symptom_catalog;
    let hits = cat.search(q, lang.as_deref(), limit);
    Json(json!({
        "query": q,
        "language_filter": lang.unwrap_or_else(|| "all".into()),
        "count": hits.len(),
        "results": hits,
        "schema_version": cat.schema_version,
        "disclaimer": SYMPTOM_DISCLAIMER,
    }))
    .into_response()
}

pub async fn classify_symptoms_handler(
    State(orch): State<Arc<Orchestrator>>,
    Json(payload): Json<ClassifySymptomsRequest>,
) -> Response {
    if payload.text.trim().is_empty() {
        return api_error(
            StatusCode::BAD_REQUEST,
            "empty_text",
            "Field 'text' is required and cannot be empty or whitespace.",
        );
    }
    if payload.text.chars().count() > MAX_TEXT_CHARS {
        return api_error(
            StatusCode::BAD_REQUEST,
            "text_too_long",
            &format!("Field 'text' exceeds {MAX_TEXT_CHARS} character limit."),
        );
    }
    let lang_hint = match validate_lang(payload.language_hint.as_deref()) {
        Ok(l) => l,
        Err(resp) => return resp,
    };

    let mut result = classify_symptoms(
        &orch.kb.symptom_catalog,
        &payload.text,
        lang_hint.as_deref(),
    );
    let mut dataset_retrieval = None;
    if payload.include_conditions && !result.canonical_english_query_terms.is_empty() {
        let query_str = result.canonical_english_query_terms.join(" ");
        dataset_retrieval = Some(orch.kb.search_symptom_records(&query_str, 5));
    }
    if !payload.include_conditions {
        result.related_conditions.clear();
    }
    if !payload.include_ayurvedic_indications {
        result.ayurvedic_indications.clear();
    }

    let mut val = serde_json::to_value(&result).unwrap_or_else(|_| json!({}));
    if let Value::Object(ref mut map) = val {
        map.insert(
            "dataset_retrieval".into(),
            dataset_retrieval
                .and_then(|d| serde_json::to_value(d).ok())
                .unwrap_or(Value::Null),
        );
        map.insert(
            "schema_version".into(),
            Value::String(orch.kb.symptom_catalog.schema_version.clone()),
        );
    }
    Json(val).into_response()
}

pub async fn get_symptom_by_id(
    State(orch): State<Arc<Orchestrator>>,
    AxumPath(raw_id): AxumPath<String>,
) -> Response {
    let symptom_id = match validate_symptom_id(&raw_id) {
        Ok(id) => id,
        Err(resp) => return resp,
    };
    let Some(sym) = orch.kb.symptom_catalog.get_by_id(&symptom_id) else {
        return api_error(
            StatusCode::NOT_FOUND,
            "symptom_not_found",
            &format!("No standardized symptom found for id '{symptom_id}'."),
        );
    };
    Json(json!({
        "symptom": sym,
        "source": sym.source,
        "verification_status": sym.verification_status,
        "schema_version": orch.kb.symptom_catalog.schema_version,
        "disclaimer": SYMPTOM_DISCLAIMER,
    }))
    .into_response()
}

pub async fn get_symptom_translations(
    State(orch): State<Arc<Orchestrator>>,
    AxumPath(raw_id): AxumPath<String>,
) -> Response {
    let symptom_id = match validate_symptom_id(&raw_id) {
        Ok(id) => id,
        Err(resp) => return resp,
    };
    let Some(view) = orch.kb.symptom_catalog.get_translations(&symptom_id) else {
        return api_error(
            StatusCode::NOT_FOUND,
            "symptom_not_found",
            &format!("No standardized symptom found for id '{symptom_id}'."),
        );
    };
    Json(json!({
        "symptom_id": view.symptom_id,
        "canonical_name": view.canonical_name,
        "category": view.category,
        "translations": view.languages,
        "source": view.source,
        "verification_status": view.verification_status,
        "schema_version": orch.kb.symptom_catalog.schema_version,
        "disclaimer": SYMPTOM_DISCLAIMER,
    }))
    .into_response()
}

pub async fn get_symptom_conditions(
    State(orch): State<Arc<Orchestrator>>,
    AxumPath(raw_id): AxumPath<String>,
) -> Response {
    let symptom_id = match validate_symptom_id(&raw_id) {
        Ok(id) => id,
        Err(resp) => return resp,
    };
    let Some(sym) = orch.kb.symptom_catalog.get_by_id(&symptom_id) else {
        return api_error(
            StatusCode::NOT_FOUND,
            "symptom_not_found",
            &format!("No standardized symptom found for id '{symptom_id}'."),
        );
    };

    let q_term = sym.dataset_key.as_deref().unwrap_or(&sym.languages.en.term);
    let dataset_matches = orch.kb.search_symptom_records(q_term, 5);

    Json(json!({
        "symptom_id": sym.symptom_id,
        "canonical_name": sym.canonical_name,
        "category": sym.category,
        "related_condition_categories": sym.related_condition_categories,
        "related_conditions": sym.related_conditions,
        "dataset_triage_matches": dataset_matches.matched_records,
        "source": sym.source,
        "verification_status": sym.verification_status,
        "schema_version": orch.kb.symptom_catalog.schema_version,
        "disclaimer": "Condition mappings are literature/dataset associations for educational triage research only — NOT a confirmed medical diagnosis.",
    }))
    .into_response()
}

pub async fn get_symptom_ayurvedic_indications(
    State(orch): State<Arc<Orchestrator>>,
    AxumPath(raw_id): AxumPath<String>,
) -> Response {
    let symptom_id = match validate_symptom_id(&raw_id) {
        Ok(id) => id,
        Err(resp) => return resp,
    };
    let Some(sym) = orch.kb.symptom_catalog.get_by_id(&symptom_id) else {
        return api_error(
            StatusCode::NOT_FOUND,
            "symptom_not_found",
            &format!("No standardized symptom found for id '{symptom_id}'."),
        );
    };

    let mapping_status = if sym.ayurvedic_indications.is_empty() {
        "unmapped_no_verified_single_concept"
    } else {
        "mapped_traditional_concept_pending_bams_review"
    };

    Json(json!({
        "symptom_id": sym.symptom_id,
        "canonical_name": sym.canonical_name,
        "category": sym.category,
        "mapping_status": mapping_status,
        "ayurvedic_indications": sym.ayurvedic_indications,
        "separation_notice": "Traditional Ayurvedic symptom concepts are strictly distinct from patient-reported symptoms and modern medical diagnoses.",
        "handoff_note": HANDOFF_NOTE,
        "scope_boundary": "Excludes formulations, dosages, prescriptions, and adverse-effect predictions (owned by Pranithi's Ayurvedic Knowledge Engine).",
        "source": sym.source,
        "verification_status": sym.verification_status,
        "schema_version": orch.kb.symptom_catalog.schema_version,
    }))
    .into_response()
}
