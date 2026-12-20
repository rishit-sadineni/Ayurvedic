//! Unified Mobile (`/api/*`) and Desktop (`java-frontend`) compatibility adapters.
//!
//! All analysis requests reuse the authoritative `Orchestrator` (`A1–A6`, `PlantDomainNet`,
//! `BioCLIP 2.5`, `SkinEngine`, `KnowledgeBase`, Hybrid RAG, and SQLite) without duplicating ML logic.

use std::net::UdpSocket;
use std::sync::Arc;

use axum::extract::{Multipart, Path as AxumPath, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::api::routes::{extract_multipart_fields_with_role, map_orch_error};
use crate::api::schemas::ChatAnalysisResponse;
use crate::knowledge::{PlantMonographRecord, SpeciesRecord};
use crate::orchestrator::Orchestrator;

fn local_lan_ipv4_addrs() -> Vec<String> {
    let mut addrs = Vec::new();
    if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
        if sock.connect("8.8.8.8:80").is_ok() {
            if let Ok(local) = sock.local_addr() {
                let ip = local.ip();
                if ip.is_ipv4() && !ip.is_loopback() {
                    addrs.push(ip.to_string());
                }
            }
        }
    }
    addrs
}

fn split_non_empty(raw: &str, max_items: usize) -> Vec<String> {
    let items: Vec<String> = raw
        .split([';', '|'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .take(max_items)
        .map(ToString::to_string)
        .collect();
    if items.is_empty() && !raw.trim().is_empty() {
        vec![raw.trim().to_string()]
    } else {
        items
    }
}

fn enrich_plant_json(sp: &SpeciesRecord, mono: Option<&PlantMonographRecord>) -> Value {
    let ayurvedic_name = mono
        .map(|m| m.ayurvedic_name.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("");
    let telugu_name = mono
        .map(|m| m.telugu_name.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("");
    let sanskrit_name = mono
        .map(|m| m.sanskrit_name.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(ayurvedic_name);
    let traditional_uses = mono
        .map(|m| m.traditional_uses.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(&sp.medicinal_uses);
    let prep = mono.map(|m| m.preparation_methods.as_str()).unwrap_or("");
    let contra = mono.map(|m| m.contraindications.as_str()).unwrap_or("");
    let side_fx = mono.map(|m| m.side_effects.as_str()).unwrap_or("");
    let interactions = mono.map(|m| m.drug_interactions.as_str()).unwrap_or("");
    let warnings = mono.map(|m| m.safety_warnings.as_str()).unwrap_or("");
    let src_details = mono
        .map(|m| m.source_details.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(&sp.sources);
    let verification = mono
        .map(|m| m.verification_status.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("dataset_catalog_verified");
    let parts_used: Vec<String> = mono
        .map(|m| m.plant_parts_used.clone())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| vec!["Leaf (dataset specimen)".into()]);

    let shape = mono
        .map(|m| m.leaf_morphology.leaf_shape.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(&sp.leaf_shape);
    let margin = mono
        .map(|m| m.leaf_morphology.leaf_margin.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(&sp.leaf_margin);
    let texture = mono
        .map(|m| m.leaf_morphology.leaf_texture.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(&sp.leaf_texture);

    json!({
        "_id": sp.plant_id,
        "id": sp.plant_id,
        "plant_id": sp.plant_id,
        "plantId": sp.plant_id,
        "Plant_ID": sp.plant_id,
        "common_name": sp.common_name,
        "commonName": sp.common_name,
        "scientific_name": sp.scientific_name,
        "scientificName": sp.scientific_name,
        "family": sp.botanical_family,
        "botanical_family": sp.botanical_family,
        "genus": sp.genus,
        "ayurvedicName": ayurvedic_name,
        "ayurvedic_name": ayurvedic_name,
        "sanskritName": sanskrit_name,
        "sanskrit_name": sanskrit_name,
        "teluguName": telugu_name,
        "telugu_name": telugu_name,
        "partsUsed": parts_used,
        "traditionalUses": traditional_uses,
        "medicinalUses": sp.medicinal_uses,
        "medicinal_uses": sp.medicinal_uses,
        "healthConditions": sp.health_conditions,
        "preparationMethods": prep,
        "contraindications": contra,
        "sideEffects": side_fx,
        "drugInteractions": interactions,
        "safetyWarnings": warnings,
        "precautions": warnings,
        "leafShape": shape,
        "leafMargin": margin,
        "leafTexture": texture,
        "morphology": {
            "shape": shape,
            "margin": margin,
            "texture": texture,
        },
        "sources": src_details,
        "verificationStatus": verification,
    })
}

pub async fn mobile_health(State(orch): State<Arc<Orchestrator>>) -> Json<Value> {
    let port = orch.config.port;
    let lan_urls: Vec<String> = local_lan_ipv4_addrs()
        .into_iter()
        .map(|ip| format!("http://{ip}:{port}"))
        .collect();
    let llm_st = orch.gemini_client.status();
    Json(json!({
        "status": "ok",
        "version": "0.2.0",
        "backend": "rust-axum",
        "database": "rust-sqlite",
        "models_ready": {
            "plant_domain_net": orch.domain_engine.is_some(),
            "plant_bioclip_2_5": orch.bioclip_engine.is_some(),
            "skin_densenet201_onnx": orch.skin_engine.is_some(),
            "hybrid_rag": true,
            "gemini_configured": llm_st.configured,
        },
        "datasets_ready": {
            "plant_species": orch.kb.species.len(),
            "monographs": orch.kb.monographs.len(),
            "skin_conditions": orch.kb.skin_condition_names.len(),
            "symptom_records": orch.kb.symptoms.len(),
        },
        "lan_urls": lan_urls,
        "timestamp": chrono::Utc::now().to_rfc3339(),
    }))
}

#[derive(Deserialize)]
pub struct MobilePlantsQuery {
    search: Option<String>,
    q: Option<String>,
    limit: Option<usize>,
}

pub async fn mobile_list_plants(
    State(orch): State<Arc<Orchestrator>>,
    Query(query): Query<MobilePlantsQuery>,
) -> Json<Value> {
    let term = query
        .search
        .or(query.q)
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    let limit = query.limit.unwrap_or(100).clamp(1, 391);
    let items: Vec<Value> = orch
        .kb
        .species
        .iter()
        .filter(|s| {
            let mono = orch.kb.lookup_monograph(&s.scientific_name);
            term.is_empty()
                || s.plant_id.to_ascii_lowercase().contains(&term)
                || s.common_name.to_ascii_lowercase().contains(&term)
                || s.scientific_name.to_ascii_lowercase().contains(&term)
                || s.botanical_family.to_ascii_lowercase().contains(&term)
                || s.medicinal_uses.to_ascii_lowercase().contains(&term)
                || s.health_conditions.to_ascii_lowercase().contains(&term)
                || mono
                    .map(|m| {
                        m.ayurvedic_name.to_ascii_lowercase().contains(&term)
                            || m.telugu_name.to_ascii_lowercase().contains(&term)
                            || m.sanskrit_name.to_ascii_lowercase().contains(&term)
                    })
                    .unwrap_or(false)
        })
        .take(limit)
        .map(|s| {
            let mono = orch.kb.lookup_monograph(&s.scientific_name);
            enrich_plant_json(s, mono)
        })
        .collect();
    Json(json!({"count": items.len(), "plants": items}))
}

pub async fn mobile_get_plant(
    State(orch): State<Arc<Orchestrator>>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    let trimmed = id.trim();
    let id_low = trimmed.to_ascii_lowercase();
    let found = orch.kb.species.iter().find(|s| {
        let mono = orch.kb.lookup_monograph(&s.scientific_name);
        s.plant_id.eq_ignore_ascii_case(trimmed)
            || s.class_label.eq_ignore_ascii_case(trimmed)
            || s.scientific_name.to_ascii_lowercase() == id_low
            || s.common_name.to_ascii_lowercase() == id_low
            || mono
                .map(|m| m.plant_id.eq_ignore_ascii_case(trimmed))
                .unwrap_or(false)
    });
    match found {
        Some(s) => {
            let mono = orch.kb.lookup_monograph(&s.scientific_name);
            Json(json!({ "plant": enrich_plant_json(s, mono) })).into_response()
        }
        None => (
            StatusCode::NOT_FOUND,
            Json(json!({"detail": format!("Plant '{trimmed}' not found")})),
        )
            .into_response(),
    }
}

fn resolve_plant_meta<'a>(
    orch: &'a Orchestrator,
    sci_name: &str,
) -> Option<&'a PlantMonographRecord> {
    orch.kb.lookup_monograph(sci_name)
}

fn sp_owned_meta(
    orch: &Orchestrator,
    sci_name: &str,
) -> (
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<PlantMonographRecord>,
) {
    let sp_vec = orch.kb.lookup_species(sci_name);
    let sp = sp_vec.first();
    let mono = orch
        .kb
        .lookup_monograph(sci_name)
        .or_else(|| sp.and_then(|s| orch.kb.lookup_monograph(&s.scientific_name)))
        .cloned();
    let plant_id = mono
        .as_ref()
        .map(|m| m.plant_id.clone())
        .filter(|s| !s.is_empty())
        .or_else(|| sp.map(|s| s.plant_id.clone()));
    let family = sp.map(|s| s.botanical_family.clone());
    let uses = sp.map(|s| s.medicinal_uses.clone());
    let sci = sp
        .map(|s| s.scientific_name.clone())
        .unwrap_or_else(|| sci_name.to_string());
    (plant_id, Some(sci), family, uses, mono)
}

pub fn to_mobile_analysis_json(
    orch: &Orchestrator,
    resp: ChatAnalysisResponse,
    analysis_type: &str,
) -> Value {
    let plant_val = resp
        .plant_identification
        .clone()
        .or_else(|| {
            resp.image_analyses
                .iter()
                .find_map(|i| i.plant_identification.clone())
        })
        .unwrap_or(Value::Null);
    let sym_val = resp.symptom_analysis.clone().unwrap_or(Value::Null);
    let kb_val = resp.knowledge_mapping.clone().unwrap_or(Value::Null);

    let first_plant_img = resp
        .image_analyses
        .iter()
        .find(|i| i.detected_domain == "Plant" || i.plant_identification.is_some());
    let is_unsupported_plant = plant_val
        .get("is_unsupported_image")
        .and_then(|v| v.as_bool())
        .or_else(|| first_plant_img.map(|i| i.is_unsupported))
        .unwrap_or(false);
    let is_uncertain_plant = plant_val
        .get("is_uncertain")
        .and_then(|v| v.as_bool())
        .or_else(|| first_plant_img.map(|i| i.is_uncertain))
        .unwrap_or(false);
    let ood_note = plant_val
        .get("uncertainty_note")
        .and_then(|v| v.as_str())
        .map(ToString::to_string)
        .or_else(|| first_plant_img.map(|i| i.summary.clone()));

    let top_plant_preds: Vec<Value> = plant_val
        .get("candidate_plants")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .take(3)
                .map(|c| {
                    let sci = c
                        .get("botanical_name")
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    let comm = c
                        .get("common_name")
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    let (pid_opt, _, fam_kb, uses_kb, mono) = sp_owned_meta(orch, sci);
                    let pid = pid_opt.unwrap_or_else(|| {
                        let cid = c.get("class_id").and_then(|v| v.as_u64()).unwrap_or(0);
                        format!("SP_{cid}")
                    });
                    let fam = c
                        .get("botanical_family")
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.is_empty())
                        .map(ToString::to_string)
                        .or(fam_kb)
                        .unwrap_or_default();
                    let uses = c
                        .get("medicinal_uses")
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.is_empty())
                        .map(ToString::to_string)
                        .or(uses_kb)
                        .unwrap_or_default();
                    json!({
                        "plant_id": pid,
                        "plantId": pid,
                        "Plant_ID": pid,
                        "scientific_name": sci,
                        "scientificName": sci,
                        "common_name": comm,
                        "commonName": comm,
                        "confidence": c.get("confidence").cloned().unwrap_or(json!(0.0)),
                        "family": fam,
                        "medicinal_uses": uses,
                        "medicinalUses": uses,
                        "ayurvedic_name": mono.as_ref().map(|m| m.ayurvedic_name.clone()).unwrap_or_default(),
                        "telugu_name": mono.as_ref().map(|m| m.telugu_name.clone()).unwrap_or_default(),
                        "sanskrit_name": mono.as_ref().map(|m| m.sanskrit_name.clone()).unwrap_or_default(),
                        "morphology": {
                            "shape": c.get("leaf_shape").cloned().unwrap_or(json!("")),
                            "margin": c.get("leaf_margin").cloned().unwrap_or(json!("")),
                            "texture": c.get("leaf_texture").cloned().unwrap_or(json!("")),
                        },
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let skin_raw = sym_val
        .get("skin_analysis")
        .cloned()
        .or_else(|| {
            resp.image_analyses
                .iter()
                .find_map(|i| i.skin_analysis.clone())
        })
        .unwrap_or(Value::Null);

    let skin_preds: Vec<Value> = skin_raw
        .get("differential_predictions")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .map(|c| {
                    let cname = c
                        .get("condition_name")
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    json!({
                        "condition_id": c.get("condition_id").cloned().unwrap_or(Value::Null),
                        "condition_label": cname,
                        "condition_name": cname,
                        "confidence": c.get("confidence").cloned().unwrap_or(json!(0.0)),
                        "clinical_group": c.get("clinical_group").cloned().unwrap_or(Value::Null),
                        "typical_visible_features": c.get("typical_visible_features").cloned().unwrap_or(Value::Null),
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let disclaimer = resp.safety_notices.first().cloned().unwrap_or_else(|| {
        "Educational reference only — consult a qualified clinician before treatment.".to_string()
    });

    json!({
        "analysisType": analysis_type,
        "phase": "rust-unified-a1-a6",
        "isMock": false,
        "request_id": resp.request_id,
        "conversation_id": resp.conversation_id,
        "routing_mode": resp.routing_mode,
        "answer": resp.answer,
        "llm_provider": resp.llm_provider,
        "disclaimer": disclaimer,
        "isUnsupportedImage": is_unsupported_plant,
        "isUncertain": is_uncertain_plant,
        "oodWarning": if is_unsupported_plant || is_uncertain_plant { Value::String(ood_note.unwrap_or_default()) } else { Value::Null },
        "imageAnalyses": resp.image_analyses,
        "plantIdentification": {
            "skipped": plant_val.is_null(),
            "isMock": false,
            "isUnsupportedImage": is_unsupported_plant,
            "isUncertain": is_uncertain_plant,
            "topPredictions": top_plant_preds,
            "raw": plant_val,
        },
        "symptomIdentification": {
            "skipped": sym_val.is_null() && skin_raw.is_null(),
            "skinAnalysis": {
                "isMock": false,
                "predictions": skin_preds,
                "raw": skin_raw,
            },
            "symptomAnalysis": sym_val.get("symptom_text_analysis").cloned().unwrap_or(Value::Null),
        },
        "symptomPlantMapping": {
            "supportedMappings": kb_val.get("matched_species").cloned().or_else(|| kb_val.get("matched_records").cloned()).unwrap_or(json!([])),
            "raw": kb_val,
        },
        "detailAnalysis": {
            "summary": resp.answer,
            "isMockComposite": false,
        },
        "explainableAi": {
            "summary": resp.answer,
            "rationaleSteps": [{ "explanation": resp.answer }],
            "limitations": resp.safety_notices,
            "sources": resp.sources,
        },
        "sources": resp.sources,
        "agentTrace": resp.execution_flow,
        "timestamp": resp.created_at,
    })
}

async fn run_mobile_multipart(
    orch: Arc<Orchestrator>,
    multipart: Multipart,
    default_role: &str,
    analysis_type: &str,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let mp = extract_multipart_fields_with_role(multipart, default_role).await?;
    let req_key = mp
        .client_request_id
        .clone()
        .unwrap_or_else(|| format!("mob_{}", &Uuid::new_v4().simple().to_string()[..12]));
    let cancel_flag = orch.register_execution(&req_key);
    let res = orch
        .run_analysis_multi_universal(
            mp.generic_images,
            mp.plant_bytes,
            mp.plant_filename,
            mp.plant_ct,
            mp.skin_bytes,
            mp.skin_filename,
            mp.skin_ct,
            mp.text,
            mp.context_json,
            mp.conversation_id,
            Some(req_key.clone()),
            Some(cancel_flag),
            None,
        )
        .await;
    orch.finish_execution(&req_key);
    match res {
        Ok(r) => Ok(Json(to_mobile_analysis_json(&orch, r, analysis_type))),
        Err(e) => Err(map_orch_error(e)),
    }
}

pub async fn mobile_analyze_plant(
    State(orch): State<Arc<Orchestrator>>,
    multipart: Multipart,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    run_mobile_multipart(orch, multipart, "plant", "plant").await
}

pub async fn mobile_analyze_skin(
    State(orch): State<Arc<Orchestrator>>,
    multipart: Multipart,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    run_mobile_multipart(orch, multipart, "skin", "skin").await
}

pub async fn mobile_analyze_multimodal(
    State(orch): State<Arc<Orchestrator>>,
    multipart: Multipart,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    run_mobile_multipart(orch, multipart, "auto", "multimodal").await
}

#[derive(Deserialize)]
pub struct MobileSymptomsPayload {
    #[serde(alias = "symptomText")]
    symptom_text: Option<String>,
    text: Option<String>,
    language: Option<String>,
    conversation_id: Option<String>,
}

pub async fn mobile_analyze_symptoms(
    State(orch): State<Arc<Orchestrator>>,
    Json(payload): Json<MobileSymptomsPayload>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let text = payload.symptom_text.or(payload.text).unwrap_or_default();
    let ctx_json = payload
        .language
        .filter(|l| !l.trim().is_empty() && !l.trim().eq_ignore_ascii_case("auto"))
        .map(|l| json!({"preferred_language": l}));
    let req_key = format!("mob_{}", &Uuid::new_v4().simple().to_string()[..12]);
    let cancel_flag = orch.register_execution(&req_key);
    let res = orch
        .run_analysis_multi_universal(
            Vec::new(),
            None,
            None,
            None,
            None,
            None,
            None,
            Some(text),
            ctx_json,
            payload.conversation_id,
            Some(req_key.clone()),
            Some(cancel_flag),
            None,
        )
        .await;
    orch.finish_execution(&req_key);
    match res {
        Ok(r) => Ok(Json(to_mobile_analysis_json(&orch, r, "symptoms"))),
        Err(e) => Err(map_orch_error(e)),
    }
}

/* ---------------- Desktop (`java-frontend`) Compatibility Handlers ---------------- */

pub async fn desktop_identify_plant(
    State(orch): State<Arc<Orchestrator>>,
    multipart: Multipart,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let mp = extract_multipart_fields_with_role(multipart, "plant").await?;
    let req_key = mp
        .client_request_id
        .clone()
        .unwrap_or_else(|| format!("desk_{}", &Uuid::new_v4().simple().to_string()[..12]));
    let cancel_flag = orch.register_execution(&req_key);
    let res = orch
        .run_analysis_multi_universal(
            mp.generic_images,
            mp.plant_bytes,
            mp.plant_filename,
            mp.plant_ct,
            mp.skin_bytes,
            mp.skin_filename,
            mp.skin_ct,
            mp.text,
            mp.context_json,
            mp.conversation_id,
            Some(req_key.clone()),
            Some(cancel_flag),
            None,
        )
        .await;
    orch.finish_execution(&req_key);
    let resp = res.map_err(map_orch_error)?;

    let plant_val = resp
        .plant_identification
        .clone()
        .or_else(|| {
            resp.image_analyses
                .iter()
                .find_map(|i| i.plant_identification.clone())
        })
        .unwrap_or(Value::Null);
    let first_img = resp.image_analyses.first();
    let is_unsupported = plant_val
        .get("is_unsupported_image")
        .and_then(|v| v.as_bool())
        .or_else(|| first_img.map(|i| i.is_unsupported))
        .unwrap_or(false);
    let is_uncertain = plant_val
        .get("is_uncertain")
        .and_then(|v| v.as_bool())
        .or_else(|| first_img.map(|i| i.is_uncertain))
        .unwrap_or(false);

    let candidates = plant_val
        .get("candidate_plants")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let top_cand = candidates.first();
    let sci = plant_val
        .get("predicted_botanical_name")
        .and_then(|v| v.as_str())
        .or_else(|| top_cand.and_then(|c| c.get("botanical_name").and_then(|v| v.as_str())))
        .unwrap_or("")
        .to_string();
    let comm = plant_val
        .get("predicted_common_name")
        .and_then(|v| v.as_str())
        .or_else(|| top_cand.and_then(|c| c.get("common_name").and_then(|v| v.as_str())))
        .unwrap_or("Unconfirmed Image")
        .to_string();
    let conf_01 = plant_val
        .get("confidence_score")
        .and_then(|v| v.as_f64())
        .or_else(|| top_cand.and_then(|c| c.get("confidence").and_then(|v| v.as_f64())))
        .unwrap_or(0.0);
    let confidence_pct = (conf_01 * 1000.0).round() / 10.0;

    let (pid_opt, sci_kb_opt, fam_kb, uses_kb, mono) = sp_owned_meta(&orch, &sci);
    let plant_id = pid_opt.unwrap_or_else(|| "UNVERIFIED".into());
    let family = top_cand
        .and_then(|c| c.get("botanical_family").and_then(|v| v.as_str()))
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .or(fam_kb)
        .unwrap_or_else(|| "Not in 391-species dataset".into());

    let uses_str = top_cand
        .and_then(|c| c.get("medicinal_uses").and_then(|v| v.as_str()))
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .or(uses_kb)
        .unwrap_or_default();
    let parts_used = mono
        .as_ref()
        .map(|m| m.plant_parts_used.clone())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| {
            if is_unsupported {
                Vec::new()
            } else {
                vec!["Leaf specimen".into()]
            }
        });
    let prep = mono
        .as_ref()
        .map(|m| split_non_empty(&m.preparation_methods, 5))
        .unwrap_or_default();
    let precautions: Vec<String> = {
        let mut p = Vec::new();
        if let Some(ref m) = mono {
            if !m.contraindications.is_empty() {
                p.push(format!("Contraindications: {}", m.contraindications));
            }
            if !m.safety_warnings.is_empty() {
                p.push(m.safety_warnings.clone());
            }
        }
        p.extend(resp.safety_notices.iter().cloned());
        if p.is_empty() {
            p.push(
                "Educational botanical screening only; consult a qualified clinician before use."
                    .into(),
            );
        }
        p
    };

    let top_candidates: Vec<Value> = candidates
        .iter()
        .take(3)
        .map(|c| {
            let c_sci = c
                .get("botanical_name")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let (cpid, _, _, _, _) = sp_owned_meta(&orch, c_sci);
            let c_conf = c.get("confidence").and_then(|v| v.as_f64()).unwrap_or(0.0);
            json!({
                "plantId": cpid.unwrap_or_default(),
                "commonName": c.get("common_name").and_then(|v| v.as_str()).unwrap_or(""),
                "scientificName": c_sci,
                "family": c.get("botanical_family").and_then(|v| v.as_str()).unwrap_or(""),
                "confidence": (c_conf * 1000.0).round() / 10.0,
            })
        })
        .collect();

    let ood_note = plant_val
        .get("uncertainty_note")
        .and_then(|v| v.as_str())
        .map(ToString::to_string)
        .or_else(|| first_img.map(|i| i.summary.clone()))
        .unwrap_or_default();

    Ok(Json(json!({
        "plantId": plant_id,
        "commonName": if is_unsupported { ood_note.clone() } else { comm },
        "scientificName": if is_unsupported { "Outside Botanical Classification".to_string() } else { sci_kb_opt.unwrap_or(sci) },
        "family": family,
        "category": if is_unsupported { "Domain Screening Guard" } else { "Ayurvedic Medicinal Flora" },
        "confidence": confidence_pct,
        "nativeRegion": mono.as_ref().map(|m| m.source_details.clone()).filter(|s| !s.is_empty()).unwrap_or_else(|| "Verified Botanical Dataset".into()),
        "ayurvedicClassification": mono.as_ref().map(|m| format!("Ayurvedic: {} | Sanskrit: {}", m.ayurvedic_name, m.sanskrit_name)).unwrap_or_else(|| "BioCLIP 2.5 Visual Identification".into()),
        "regionalNames": {
            "ayurvedic": mono.as_ref().map(|m| m.ayurvedic_name.clone()).unwrap_or_default(),
            "sanskrit": mono.as_ref().map(|m| m.sanskrit_name.clone()).unwrap_or_default(),
            "telugu": mono.as_ref().map(|m| m.telugu_name.clone()).unwrap_or_default(),
        },
        "morphology": {
            "shape": top_cand.and_then(|c| c.get("leaf_shape").cloned()).unwrap_or(json!("")),
            "margin": top_cand.and_then(|c| c.get("leaf_margin").cloned()).unwrap_or(json!("")),
            "texture": top_cand.and_then(|c| c.get("leaf_texture").cloned()).unwrap_or(json!("")),
        },
        "topCandidates": top_candidates,
        "medicinalProperties": if uses_str.is_empty() { Vec::<String>::new() } else { split_non_empty(&uses_str, 5) },
        "traditionalUses": if mono.as_ref().map(|m| m.traditional_uses.as_str()).unwrap_or("").is_empty() {
            split_non_empty(&uses_str, 4)
        } else {
            split_non_empty(&mono.as_ref().unwrap().traditional_uses, 4)
        },
        "partsUsed": parts_used,
        "preparationMethods": prep,
        "precautions": precautions,
        "sources": resp.sources,
        "oodWarning": if is_unsupported || is_uncertain { Value::String(ood_note) } else { Value::Null },
        "isUnsupportedImage": is_unsupported,
        "isUncertain": is_uncertain,
        "answer": resp.answer,
    })))
}

#[derive(Deserialize)]
pub struct DesktopSymptomsPayload {
    symptoms: Vec<String>,
    duration: Option<String>,
    severity: Option<String>,
    observations: Option<String>,
    language: Option<String>,
}

pub async fn desktop_analyze_symptoms(
    State(orch): State<Arc<Orchestrator>>,
    Json(payload): Json<DesktopSymptomsPayload>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let prompt = format!(
        "Symptoms: {}. Duration: {}. Severity: {}. Observations: {}",
        payload.symptoms.join(", "),
        payload.duration.as_deref().unwrap_or("unspecified"),
        payload.severity.as_deref().unwrap_or("unspecified"),
        payload.observations.as_deref().unwrap_or("")
    );
    let ctx_json = payload
        .language
        .filter(|l| !l.trim().is_empty())
        .map(|l| json!({"preferred_language": l}));
    let req_key = format!("desk_{}", &Uuid::new_v4().simple().to_string()[..12]);
    let cancel_flag = orch.register_execution(&req_key);
    let res = orch
        .run_analysis_multi_universal(
            Vec::new(),
            None,
            None,
            None,
            None,
            None,
            None,
            Some(prompt),
            ctx_json,
            None,
            Some(req_key.clone()),
            Some(cancel_flag),
            None,
        )
        .await;
    orch.finish_execution(&req_key);
    let resp = res.map_err(map_orch_error)?;

    let kb_val = resp.knowledge_mapping.clone().unwrap_or(Value::Null);
    let sym_val = resp.symptom_analysis.clone().unwrap_or(Value::Null);

    let kb_arr = kb_val
        .get("matched_records")
        .or_else(|| kb_val.get("matched_species"))
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    let related_plants: Vec<Value> = kb_arr
        .iter()
        .take(5)
        .map(|m| {
            let sci = m
                .get("scientific_name")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let (pid, _, _, _, _) = sp_owned_meta(&orch, sci);
            json!({
                "plantId": pid.unwrap_or_default(),
                "name": m.get("common_name").and_then(|v| v.as_str()).unwrap_or(sci),
                "scientificName": sci,
                "rationale": m
                    .get("medicinal_uses")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Supported Ayurvedic knowledge-base association."),
            })
        })
        .collect();

    let concepts: Vec<String> = sym_val
        .get("candidate_categories")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(ToString::to_string))
                .collect()
        })
        .filter(|v: &Vec<String>| !v.is_empty())
        .unwrap_or_else(|| vec!["Traditional Dosha & Symptom Assessment".into()]);

    let refs: Vec<String> = resp
        .sources
        .iter()
        .map(|s| match &s.url {
            Some(u) if !u.is_empty() => format!("{} — {}", s.title, u),
            _ => s.title.clone(),
        })
        .collect();

    Ok(Json(json!({
        "summary": resp.answer,
        "ayurvedicConcepts": concepts,
        "doshaInformation": sym_val
            .get("urgency_levels")
            .and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(", "))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Consult an Ayurvedic practitioner for individual Prakruti assessment.".into()),
        "relatedPlants": related_plants,
        "traditionalApplications": kb_arr
            .iter()
            .take(4)
            .filter_map(|m| {
                m.get("medicinal_uses")
                    .and_then(|v| v.as_str())
                    .map(ToString::to_string)
            })
            .collect::<Vec<String>>(),
        "supportingReferences": refs,
        "precautions": resp.safety_notices,
    })))
}

#[derive(Deserialize)]
pub struct DesktopAiAnalyzePayload {
    query: String,
    context: Option<String>,
    language: Option<String>,
}

pub async fn desktop_ai_analyze(
    State(orch): State<Arc<Orchestrator>>,
    Json(payload): Json<DesktopAiAnalyzePayload>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let prompt = match payload.context.as_deref().filter(|c| !c.trim().is_empty()) {
        Some(c) => format!("{}\nContext: {}", payload.query.trim(), c.trim()),
        None => payload.query.trim().to_string(),
    };
    let ctx_json = payload
        .language
        .filter(|l| !l.trim().is_empty())
        .map(|l| json!({"preferred_language": l}));
    let req_key = format!("desk_{}", &Uuid::new_v4().simple().to_string()[..12]);
    let cancel_flag = orch.register_execution(&req_key);
    let res = orch
        .run_analysis_multi_universal(
            Vec::new(),
            None,
            None,
            None,
            None,
            None,
            None,
            Some(prompt),
            ctx_json,
            None,
            Some(req_key.clone()),
            Some(cancel_flag),
            None,
        )
        .await;
    orch.finish_execution(&req_key);
    let resp = res.map_err(map_orch_error)?;

    let kb_val = resp.knowledge_mapping.clone().unwrap_or(Value::Null);
    let matched_species = kb_val
        .get("matched_records")
        .or_else(|| kb_val.get("matched_species"))
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    let props: Vec<String> = matched_species
        .iter()
        .take(4)
        .filter_map(|m| {
            m.get("medicinal_uses")
                .and_then(|v| v.as_str())
                .map(ToString::to_string)
        })
        .collect();
    let rels: Vec<String> = matched_species
        .iter()
        .take(4)
        .filter_map(|m| {
            let name = m.get("common_name").and_then(|v| v.as_str())?;
            let sci = m
                .get("scientific_name")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let cond = m
                .get("health_conditions")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            Some(format!("{name} ({sci}) -> {cond}"))
        })
        .collect();
    let refs: Vec<String> = resp.sources.iter().map(|s| s.title.clone()).collect();

    Ok(Json(json!({
        "query": payload.query,
        "plantIntelligence": resp.answer,
        "medicinalProperties": props,
        "ayurvedicClassification": format!("Multi-Agent Pipeline ({})", resp.execution_flow.join(" -> ")),
        "traditionalApplications": props,
        "plantToSymptomRelationships": rels,
        "knowledgeReferences": refs,
        "precautions": resp.safety_notices,
    })))
}

#[derive(Deserialize)]
pub struct DesktopChatPayload {
    message: String,
    conversation_id: Option<String>,
    language: Option<String>,
}

pub async fn desktop_chat(
    State(orch): State<Arc<Orchestrator>>,
    Json(payload): Json<DesktopChatPayload>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let ctx_json = payload
        .language
        .filter(|l| !l.trim().is_empty())
        .map(|l| json!({"preferred_language": l}));
    let req_key = format!("chat_{}", &Uuid::new_v4().simple().to_string()[..12]);
    let cancel_flag = orch.register_execution(&req_key);
    let res = orch
        .run_analysis_multi_universal(
            Vec::new(),
            None,
            None,
            None,
            None,
            None,
            None,
            Some(payload.message),
            ctx_json,
            payload.conversation_id,
            Some(req_key.clone()),
            Some(cancel_flag),
            None,
        )
        .await;
    orch.finish_execution(&req_key);
    let resp = res.map_err(map_orch_error)?;
    Ok(Json(json!({
        "reply": resp.answer,
        "conversation_id": resp.conversation_id,
        "sources": resp.sources,
        "execution_flow": resp.execution_flow,
        "safety_notices": resp.safety_notices,
    })))
}

pub async fn desktop_knowledge_base(State(orch): State<Arc<Orchestrator>>) -> Json<Vec<Value>> {
    // Prioritize verified monographs first, then remaining 391 dataset species up to 120 items
    let mut items = Vec::with_capacity(120);
    for sp in orch.kb.species.iter().take(120) {
        let mono_opt = resolve_plant_meta(&orch, &sp.scientific_name);
        let parts_used = mono_opt
            .map(|m| m.plant_parts_used.clone())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| vec!["Leaf (Verified Specimen)".into()]);
        let assoc_sym = mono_opt
            .map(|m| m.associated_symptoms.clone())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| split_non_empty(&sp.health_conditions, 5));
        let prep = mono_opt
            .map(|m| split_non_empty(&m.preparation_methods, 4))
            .unwrap_or_default();
        let precautions = mono_opt
            .map(|m| {
                let mut v = Vec::new();
                if !m.contraindications.is_empty() {
                    v.push(m.contraindications.clone());
                }
                if !m.safety_warnings.is_empty() {
                    v.push(m.safety_warnings.clone());
                }
                v
            })
            .unwrap_or_default();
        items.push(json!({
            "id": sp.plant_id,
            "plantId": sp.plant_id,
            "commonName": sp.common_name,
            "sanskritName": mono_opt.map(|m| m.sanskrit_name.clone()).filter(|s| !s.is_empty()).unwrap_or_else(|| sp.common_name.clone()),
            "teluguName": mono_opt.map(|m| m.telugu_name.clone()).unwrap_or_default(),
            "scientificName": sp.scientific_name,
            "family": sp.botanical_family,
            "category": if mono_opt.is_some() { "Verified Ayurvedic Monograph" } else { "Medicinal Leaf Dataset Species" },
            "nativeRegion": mono_opt.map(|m| m.source_details.clone()).filter(|s| !s.is_empty()).unwrap_or_else(|| sp.sources.clone()),
            "imageUrl": "/images/tulsi-hero.jpg",
            "doshaEffect": "Traditional Tridosha reference — verify per monograph.",
            "rasa": "Reference Monograph",
            "virya": "Reference Monograph",
            "vipaka": "Reference Monograph",
            "medicinalProperties": split_non_empty(&sp.medicinal_uses, 5),
            "traditionalUses": mono_opt.map(|m| split_non_empty(&m.traditional_uses, 4)).filter(|v| !v.is_empty()).unwrap_or_else(|| split_non_empty(&sp.medicinal_uses, 4)),
            "partsUsed": parts_used,
            "preparationMethods": prep,
            "associatedSymptoms": assoc_sym,
            "precautions": precautions,
            "references": split_non_empty(mono_opt.map(|m| m.source_details.as_str()).filter(|s| !s.is_empty()).unwrap_or(&sp.sources), 4),
            "summary": mono_opt.map(|m| m.traditional_uses.clone()).filter(|s| !s.is_empty()).unwrap_or_else(|| sp.medicinal_uses.clone()),
            "morphology": {
                "shape": sp.leaf_shape,
                "margin": sp.leaf_margin,
                "texture": sp.leaf_texture,
            }
        }));
    }
    Json(items)
}

pub async fn desktop_list_reports(
    State(orch): State<Arc<Orchestrator>>,
) -> Result<Json<Vec<Value>>, (StatusCode, Json<Value>)> {
    orch.db.list_saved_reports().await.map(Json).map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({"error": e.to_string()})),
        )
    })
}

pub async fn desktop_save_report(
    State(orch): State<Arc<Orchestrator>>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    orch.db.save_report(payload).await.map(Json).map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({"error": e.to_string()})),
        )
    })
}

#[derive(Deserialize)]
pub struct ReportDeleteQuery {
    id: Option<String>,
}

pub async fn desktop_delete_report_path(
    State(orch): State<Arc<Orchestrator>>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let deleted = orch.db.delete_saved_report(&id).await.map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({"error": e.to_string()})),
        )
    })?;
    Ok(Json(json!({ "deleted": deleted })))
}

pub async fn desktop_delete_report_query(
    State(orch): State<Arc<Orchestrator>>,
    Query(q): Query<ReportDeleteQuery>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let Some(id) = q.id.filter(|s| !s.trim().is_empty()) else {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({"error": "Missing report id"})),
        ));
    };
    let deleted = orch.db.delete_saved_report(&id).await.map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({"error": e.to_string()})),
        )
    })?;
    Ok(Json(json!({ "deleted": deleted })))
}

pub async fn desktop_get_profile(
    State(orch): State<Arc<Orchestrator>>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let found = orch
        .db
        .get_user_profile("default_explorer")
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({"error": e.to_string()})),
            )
        })?;
    Ok(Json(found.unwrap_or_else(
        || json!({ "profileId": "default_explorer" }),
    )))
}

pub async fn desktop_put_profile(
    State(orch): State<Arc<Orchestrator>>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    orch.db
        .upsert_user_profile("default_explorer", &payload)
        .await
        .map(Json)
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({"error": e.to_string()})),
            )
        })
}

pub async fn desktop_logout() -> Json<Value> {
    Json(json!({ "success": true }))
}
