//! A4 - Symptom & Skin Evidence Fusion Agent
//! (DenseNet201 M3 skin classifier + optional M2 SymptomEvidenceProvider + A2 context fusion).

use std::collections::HashMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::agents::a2::A4PayloadMeta;
use crate::agents::a4_fusion::{
    fuse_symptom_and_skin_evidence, A4FusionReport, DatasetSymptomFallbackProvider,
    SkinClassifierProvider, SymptomEvidenceProvider,
};
use crate::knowledge::{KnowledgeBase, SymptomRetrievalResult};
use crate::logging::ExecutionTracker;
use crate::models::bioclip::ImageDomainObservation;
use crate::models::plant_domain::PlantDomainPrediction;
use crate::models::skin::{SkinAnalysisResult, SkinEngine};
use crate::ood_local::{evaluate_skin_ood_with_detector, UnifiedOodAssessment};
use crate::symptoms::SymptomClassificationResult;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct A4Result {
    pub agent: String,
    pub execution_mode: String,
    pub is_mock: bool,
    pub real_model_available: bool,
    pub adapter_source: String,
    pub identified_symptoms: Vec<String>,
    pub confidence_scores: HashMap<String, f32>,
    pub skin_analysis: Option<SkinAnalysisResult>,
    #[serde(default)]
    pub ood_assessment: Option<UnifiedOodAssessment>,
    pub symptom_text_analysis: Option<SymptomRetrievalResult>,
    #[serde(default)]
    pub structured_symptom_classification: Option<SymptomClassificationResult>,
    pub skin_condition_ids: Vec<String>,
    pub urgency_levels: Vec<String>,
    pub red_flags: Vec<String>,
    pub candidate_categories: Vec<String>,
    #[serde(default)]
    pub fusion_report: Option<A4FusionReport>,
    pub notes: String,
}

pub fn run_a4(
    payload: &A4PayloadMeta,
    skin_bytes: Option<&[u8]>,
    skin_engine: Option<&SkinEngine>,
    skin_domain_obs: Option<&ImageDomainObservation>,
    kb: &KnowledgeBase,
    tracker: Option<&mut ExecutionTracker>,
) -> Result<A4Result, String> {
    run_a4_with_domain(
        payload,
        skin_bytes,
        skin_engine,
        skin_domain_obs,
        None,
        kb,
        tracker,
    )
}

pub fn run_a4_with_domain(
    payload: &A4PayloadMeta,
    skin_bytes: Option<&[u8]>,
    skin_engine: Option<&SkinEngine>,
    skin_domain_obs: Option<&ImageDomainObservation>,
    domain_pred: Option<&PlantDomainPrediction>,
    kb: &KnowledgeBase,
    tracker: Option<&mut ExecutionTracker>,
) -> Result<A4Result, String> {
    let skin_provider = skin_engine.map(|e| e as &dyn SkinClassifierProvider);
    let sym_fallback = DatasetSymptomFallbackProvider { kb };
    run_a4_with_providers_and_domain(
        payload,
        skin_bytes,
        skin_provider,
        skin_domain_obs,
        domain_pred,
        Some(&sym_fallback),
        tracker,
    )
}

pub fn run_a4_with_providers(
    payload: &A4PayloadMeta,
    skin_bytes: Option<&[u8]>,
    skin_provider: Option<&dyn SkinClassifierProvider>,
    skin_domain_obs: Option<&ImageDomainObservation>,
    symptom_provider: Option<&dyn SymptomEvidenceProvider>,
    tracker: Option<&mut ExecutionTracker>,
) -> Result<A4Result, String> {
    run_a4_with_providers_and_domain(
        payload,
        skin_bytes,
        skin_provider,
        skin_domain_obs,
        None,
        symptom_provider,
        tracker,
    )
}

pub fn run_a4_with_providers_and_domain(
    payload: &A4PayloadMeta,
    skin_bytes: Option<&[u8]>,
    skin_provider: Option<&dyn SkinClassifierProvider>,
    skin_domain_obs: Option<&ImageDomainObservation>,
    domain_pred: Option<&PlantDomainPrediction>,
    symptom_provider: Option<&dyn SymptomEvidenceProvider>,
    tracker: Option<&mut ExecutionTracker>,
) -> Result<A4Result, String> {
    let has_skin = skin_bytes.is_some() || payload.skin_image_path.is_some();
    let clean_text = payload
        .symptoms_text
        .as_deref()
        .map(|t| t.trim())
        .filter(|t| !t.is_empty());
    let has_text = clean_text.is_some();

    let mode = if has_skin { "REAL_MODEL" } else { "REAL_AGENT" };

    let mut tracker_opt = tracker;
    if let Some(t) = tracker_opt.as_deref_mut() {
        t.record_agent_stage(
            "A4",
            "STARTED",
            mode,
            "Starting A4 Symptom & Skin Evidence Fusion",
            None,
        );
    }

    if !has_skin && !has_text {
        let err =
            "A4 requires at least one available modality (skin image or symptom text).".to_string();
        if let Some(t) = tracker_opt.as_deref_mut() {
            t.record_agent_stage("A4", "FAILED", mode, &err, Some(&err));
        }
        return Err(err);
    }

    let mut skin_analysis = if has_skin {
        let engine = skin_provider.ok_or_else(|| {
            let err =
                "Skin DenseNet201 ONNX engine is not loaded or skin_densenet201.onnx is missing."
                    .to_string();
            if let Some(t) = tracker_opt.as_deref_mut() {
                t.record_agent_stage("A4", "FAILED", mode, &err, Some(&err));
            }
            err
        })?;
        let res = if let Some(bytes) = skin_bytes {
            engine.predict_skin_bytes(bytes, 3)
        } else if let Some(path_str) = &payload.skin_image_path {
            engine.predict_skin_file(Path::new(path_str), 3)
        } else {
            unreachable!()
        };
        match res {
            Ok(sa) => Some(sa),
            Err(e) => {
                let err = format!("Skin DenseNet201 inference error: {e}");
                if let Some(t) = tracker_opt.as_deref_mut() {
                    t.record_agent_stage("A4", "FAILED", mode, &err, Some(&err));
                }
                return Err(err);
            }
        }
    } else {
        None
    };

    let ood_decision = skin_analysis.as_ref().map(|sa| {
        evaluate_skin_ood_with_detector(
            sa.top_prediction.as_deref(),
            sa.top_confidence,
            skin_domain_obs,
            domain_pred,
        )
    });

    if let (Some(ref mut sa), Some(ref dec)) = (&mut skin_analysis, &ood_decision) {
        if dec.suppress_class_diagnosis {
            sa.top_condition_id = None;
            sa.top_prediction = None;
            sa.clinical_group = Some(
                dec.assessment
                    .taxonomic_or_clinical_group
                    .clone()
                    .unwrap_or_else(|| dec.domain.as_str().to_string()),
            );
            // Keep top-3 DenseNet201 candidates & clarifying questions ONLY when human skin with a visible lesion
            // is below confidence threshold (`outside_or_ambiguous_12_classes`) so Gemini can reason over
            // differential possibilities and ask follow-ups; wipe classes completely for non-skin/blur/normal skin.
            if dec.assessment.dataset_status != "outside_or_ambiguous_12_classes" {
                sa.differential_predictions.clear();
                sa.clarifying_symptom_questions.clear();
            }
        }
        sa.uncertainty_note = dec.note.clone();
    }

    let symptom_evidence = match (clean_text, symptom_provider) {
        (Some(txt), Some(provider)) => match provider.extract_symptoms(txt) {
            Ok(ev) => Some(ev),
            Err(e) => {
                let err = format!("Symptom evidence extraction error: {e}");
                if let Some(t) = tracker_opt.as_deref_mut() {
                    t.record_agent_stage("A4", "FAILED", mode, &err, Some(&err));
                }
                return Err(err);
            }
        },
        (Some(txt), None) => {
            let err = format!(
                "Symptom text was provided ('{} chars'), but no SymptomEvidenceProvider is configured.",
                txt.chars().count()
            );
            if let Some(t) = tracker_opt.as_deref_mut() {
                t.record_agent_stage("A4", "FAILED", mode, &err, Some(&err));
            }
            return Err(err);
        }
        (None, _) => None,
    };

    let symptom_text_analysis = symptom_evidence
        .as_ref()
        .and_then(|ev| ev.raw_retrieval.clone());
    let structured_symptom_classification = symptom_evidence
        .as_ref()
        .and_then(|ev| ev.structured_classification.clone());

    let fusion_report = fuse_symptom_and_skin_evidence(
        symptom_evidence.as_ref(),
        skin_analysis.as_ref(),
        ood_decision.as_ref(),
        &payload.extracted_context,
    );

    let mut identified_symptoms = Vec::new();
    let mut confidence_scores = HashMap::new();
    let mut skin_condition_ids = Vec::new();
    let mut urgency_levels = Vec::new();
    let mut red_flags = Vec::new();
    let mut candidate_categories = Vec::new();
    let mut notes_parts = Vec::new();

    if let Some(ref sa) = skin_analysis {
        let suppressed = ood_decision
            .as_ref()
            .map(|d| d.suppress_class_diagnosis)
            .unwrap_or(false);
        if !suppressed {
            for pred in &sa.differential_predictions {
                if !identified_symptoms.contains(&pred.condition_name) {
                    identified_symptoms.push(pred.condition_name.clone());
                }
                confidence_scores.insert(pred.condition_name.clone(), pred.confidence);
                if !skin_condition_ids.contains(&pred.condition_id) && pred.confidence >= 0.15 {
                    skin_condition_ids.push(pred.condition_id.clone());
                }
            }
            if skin_condition_ids.is_empty() {
                if let Some(ref top_cid) = sa.top_condition_id {
                    skin_condition_ids.push(top_cid.clone());
                }
            }
            notes_parts.push(format!(
                "DenseNet201 ({}) top skin match: {} ({:.1}%).",
                sa.runtime,
                sa.top_prediction.as_deref().unwrap_or("Unknown"),
                sa.top_confidence * 100.0
            ));
        } else if let Some(ref dec) = ood_decision {
            if !sa.differential_predictions.is_empty()
                && dec.assessment.dataset_status == "outside_or_ambiguous_12_classes"
            {
                let diff_summary: Vec<String> = sa
                    .differential_predictions
                    .iter()
                    .take(3)
                    .map(|p| format!("{} ({:.1}%)", p.condition_name, p.confidence * 100.0))
                    .collect();
                notes_parts.push(format!(
                    "DenseNet201 low-confidence differential signals (non-diagnostic): {}.",
                    diff_summary.join(", ")
                ));
                for p in &sa.differential_predictions {
                    confidence_scores.insert(p.condition_name.clone(), p.confidence);
                }
            }
            if dec.urgent_warning {
                red_flags.push(
                    "Visual skin feature check flagged possible blistering, crusting, or swelling; seek medical assessment promptly if severe or worsening."
                        .into(),
                );
            }
            notes_parts.push(dec.note.clone());
        }
    }

    if let Some(ref ev) = symptom_evidence {
        for sym in &ev.extracted_symptoms {
            if !identified_symptoms.contains(sym) {
                identified_symptoms.push(sym.clone());
            }
        }
        for cand in &ev.candidate_conditions {
            confidence_scores
                .entry(cand.condition_name.clone())
                .or_insert(cand.confidence);
        }
        urgency_levels = ev.urgency_levels.clone();
        for rf in &ev.red_flags {
            if !red_flags.contains(rf) {
                red_flags.push(rf.clone());
            }
        }
        candidate_categories = ev.candidate_categories.clone();

        if let Some(ref tr) = symptom_text_analysis {
            if !tr.matched_records.is_empty() {
                notes_parts.push(format!(
                    "Matched {} record(s) from symptom_text_dataset (top category: {}, urgency: {}).",
                    tr.matched_records.len(),
                    candidate_categories.first().map(|s| s.as_str()).unwrap_or("unspecified"),
                    urgency_levels.first().map(|s| s.as_str()).unwrap_or("unspecified"),
                ));
            } else {
                notes_parts.push(
                    "No close match found in symptom_text_dataset; extracted query terms only."
                        .into(),
                );
            }
        } else {
            notes_parts.push(format!(
                "Symptom evidence extracted via {}.",
                ev.provider_name
            ));
        }

        if let Some(ref dec) = ood_decision {
            if dec.urgent_warning
                && !urgency_levels
                    .iter()
                    .any(|u| u.eq_ignore_ascii_case("High"))
            {
                urgency_levels.push("Prompt Clinical Review Advised".into());
            }
        }
    } else if let Some(ref dec) = ood_decision {
        if dec.urgent_warning {
            urgency_levels.push("Prompt Clinical Review Advised".into());
        }
    }

    if !fusion_report.conflicting_evidence_warnings.is_empty() {
        notes_parts.push(format!(
            "Conflict warning(s): {}",
            fusion_report.conflicting_evidence_warnings.join(" ")
        ));
    }
    notes_parts.push(format!(
        "Fusion status: {} (overall_confidence={:.1}%).",
        fusion_report.status,
        fusion_report.overall_confidence * 100.0
    ));

    if let Some(t) = tracker_opt.as_deref_mut() {
        t.record_agent_stage(
            "A4",
            "COMPLETED",
            mode,
            &format!(
                "A4 fused {} finding(s) [status={}]",
                identified_symptoms.len(),
                fusion_report.status
            ),
            None,
        );
    }

    let ood_assessment = ood_decision.map(|d| d.assessment);

    let skin_used = skin_analysis.is_some();
    let ood_used = skin_used && skin_domain_obs.is_some();
    let adapter_source = match (skin_used, ood_used, symptom_evidence.is_some()) {
        (true, true, true) => {
            "rust_ort_densenet201 + bioclip_ood_observer + m2_optional_interface + a4_fusion"
        }
        (true, false, true) => "rust_ort_densenet201 + m2_optional_interface + a4_fusion",
        (true, true, false) => "rust_ort_densenet201 + bioclip_ood_observer + a4_fusion",
        (true, false, false) => "rust_ort_densenet201 + a4_fusion",
        (false, _, true) => "m2_optional_interface + a4_fusion",
        (false, _, false) => "a4_fusion",
    };

    Ok(A4Result {
        agent: "A4_SymptomIdentification".into(),
        execution_mode: mode.into(),
        is_mock: false,
        real_model_available: skin_provider.is_some(),
        adapter_source: adapter_source.into(),
        identified_symptoms,
        confidence_scores,
        skin_analysis,
        ood_assessment,
        symptom_text_analysis,
        structured_symptom_classification,
        skin_condition_ids,
        urgency_levels,
        red_flags,
        candidate_categories,
        fusion_report: Some(fusion_report),
        notes: notes_parts.join(" "),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::a2::ExtractedContext;
    use crate::agents::a4_fusion::{
        PreExtractedLlmSymptomProvider, SymptomConditionCandidate, SymptomEvidenceInput,
    };
    use crate::models::bioclip::ZeroShotScore;
    use crate::models::skin::SkinPrediction;
    use serde_json::json;

    struct MockSkinClassifier {
        result: Result<SkinAnalysisResult, String>,
    }

    impl SkinClassifierProvider for MockSkinClassifier {
        fn predict_skin_bytes(
            &self,
            _bytes: &[u8],
            _top_k: usize,
        ) -> Result<SkinAnalysisResult, String> {
            self.result.clone()
        }

        fn predict_skin_file(
            &self,
            _path: &Path,
            _top_k: usize,
        ) -> Result<SkinAnalysisResult, String> {
            self.result.clone()
        }
    }

    fn make_skin_res(top_name: &str, top_id: &str, conf: f32) -> SkinAnalysisResult {
        SkinAnalysisResult {
            model: "densenet201".into(),
            runtime: "mock_test".into(),
            image_size: "288x288".into(),
            preprocessed_size: "288x288".into(),
            top_condition_id: Some(top_id.into()),
            top_prediction: Some(top_name.into()),
            clinical_group: Some("Dermatology".into()),
            top_confidence: conf,
            uncertainty_note: String::new(),
            clarifying_symptom_questions: vec![],
            differential_predictions: vec![SkinPrediction {
                condition_id: top_id.into(),
                condition_name: top_name.into(),
                confidence: conf,
                clinical_group: "Dermatology".into(),
                typical_visible_features: "visible rash".into(),
                clarifying_symptom_question: String::new(),
            }],
            inference_ms: 1.0,
        }
    }

    fn make_skin_obs(skin: f32, unclear: f32, lesion: f32, normal: f32) -> ImageDomainObservation {
        ImageDomainObservation {
            plant_score: 0.05,
            skin_score: skin,
            other_score: 0.05,
            unclear_score: unclear,
            mean_brightness: 0.5,
            contrast_std: 35.0,
            sharpness_score: 18.0,
            broad_plant_taxa: vec![],
            skin_visual_features: vec![
                ZeroShotScore {
                    label: "visible redness or erythema".into(),
                    group: "lesion".into(),
                    score: lesion,
                    urgent_hint: false,
                },
                ZeroShotScore {
                    label: "normal or largely unblemished human skin".into(),
                    group: "normal_skin".into(),
                    score: normal,
                    urgent_hint: false,
                },
            ],
        }
    }

    fn make_payload(text: Option<&str>, has_skin: bool) -> A4PayloadMeta {
        A4PayloadMeta {
            symptoms_text: text.map(|s| s.to_string()),
            symptom_tokens: vec![],
            extracted_context: ExtractedContext::default(),
            skin_image_meta: None,
            skin_image_path: None,
            has_skin_bytes: has_skin,
            detected_language: None,
            preprocessing: json!({}),
        }
    }

    fn make_sym_provider(
        mode: &str,
        symptoms: Vec<&str>,
        cond: &str,
        cat: &str,
        conf: f32,
        red_flags: Vec<&str>,
    ) -> PreExtractedLlmSymptomProvider {
        PreExtractedLlmSymptomProvider {
            structured: SymptomEvidenceInput {
                provider_name: "test_symptom_provider".into(),
                provider_mode: mode.into(),
                llm_configured: mode == "LLM_STRUCTURED",
                extracted_symptoms: symptoms.into_iter().map(|s| s.to_string()).collect(),
                candidate_conditions: vec![SymptomConditionCandidate {
                    condition_name: cond.into(),
                    category: cat.into(),
                    confidence: conf,
                }],
                candidate_categories: vec![cat.into()],
                urgency_levels: vec![if red_flags.is_empty() {
                    "Routine".into()
                } else {
                    "Urgent".into()
                }],
                red_flags: red_flags.into_iter().map(|s| s.to_string()).collect(),
                raw_retrieval: None,
                structured_classification: None,
            },
        }
    }

    #[test]
    fn test_a4_symptom_evidence_only() {
        let payload = make_payload(Some("itchy dry rash"), false);
        let sym = make_sym_provider(
            "LLM_STRUCTURED",
            vec!["itching", "dry rash"],
            "Eczema",
            "Dermatology",
            0.65,
            vec![],
        );
        let res = run_a4_with_providers(&payload, None, None, None, Some(&sym), None).unwrap();
        let fusion = res.fusion_report.unwrap();
        assert!(!fusion.modality_evidence.skin_image_used);
        assert!(fusion.modality_evidence.symptom_text_used);
        assert!(fusion
            .missing_modalities
            .contains(&"skin_image".to_string()));
        assert_eq!(fusion.status, "COMPLETED_SINGLE_MODALITY");
        assert!(fusion.disclaimer.contains("NOT a medical diagnosis"));
    }

    #[test]
    fn test_a4_skin_evidence_only() {
        let payload = make_payload(None, true);
        let mock_skin = MockSkinClassifier {
            result: Ok(make_skin_res("Acne", "COND_ACNE", 0.82)),
        };
        let obs = make_skin_obs(0.85, 0.04, 0.60, 0.10);
        let res = run_a4_with_providers(
            &payload,
            Some(b"fake-bytes"),
            Some(&mock_skin),
            Some(&obs),
            None,
            None,
        )
        .unwrap();
        let fusion = res.fusion_report.unwrap();
        assert!(fusion.modality_evidence.skin_image_used);
        assert!(!fusion.modality_evidence.symptom_text_used);
        assert!(fusion
            .missing_modalities
            .contains(&"symptom_text".to_string()));
        assert_eq!(fusion.status, "COMPLETED_SINGLE_MODALITY");
        assert_eq!(fusion.possible_conditions[0].condition_name, "Acne");
    }

    #[test]
    fn test_a4_both_modalities_corroborated() {
        let payload = make_payload(Some("itchy red scaly patches"), true);
        let mock_skin = MockSkinClassifier {
            result: Ok(make_skin_res(
                "Eczema",
                "COND_ECZEMA_ATOPIC_DERMATITIS",
                0.78,
            )),
        };
        let obs = make_skin_obs(0.86, 0.04, 0.64, 0.08);
        let sym = make_sym_provider(
            "DATASET_FALLBACK",
            vec!["itching", "scaly rash"],
            "Eczema",
            "Dermatology",
            0.55,
            vec![],
        );
        let res = run_a4_with_providers(
            &payload,
            Some(b"fake-bytes"),
            Some(&mock_skin),
            Some(&obs),
            Some(&sym),
            None,
        )
        .unwrap();
        let fusion = res.fusion_report.unwrap();
        assert_eq!(fusion.status, "COMPLETED_FUSED");
        assert!(fusion.conflicting_evidence_warnings.is_empty());
        assert_eq!(fusion.possible_conditions[0].support_level, "corroborated");
        assert!(fusion.possible_conditions[0].fused_confidence > 0.78);
    }

    #[test]
    fn test_a4_conflicting_predictions_and_severity() {
        // Case 1: Skin predicts Acne while symptom text describes non-dermatologic respiratory issue
        let payload = make_payload(Some("cough and shortness of breath"), true);
        let mock_skin = MockSkinClassifier {
            result: Ok(make_skin_res("Acne", "COND_ACNE", 0.74)),
        };
        let obs = make_skin_obs(0.84, 0.04, 0.55, 0.12);
        let sym = make_sym_provider(
            "DATASET_FALLBACK",
            vec!["cough", "dyspnea"],
            "Acute Bronchitis",
            "Respiratory",
            0.62,
            vec![],
        );
        let res = run_a4_with_providers(
            &payload,
            Some(b"fake-bytes"),
            Some(&mock_skin),
            Some(&obs),
            Some(&sym),
            None,
        )
        .unwrap();
        let fusion = res.fusion_report.unwrap();
        assert_eq!(fusion.status, "COMPLETED_UNCERTAIN");
        assert!(!fusion.conflicting_evidence_warnings.is_empty());
        assert!(fusion
            .uncertainty_flags
            .contains(&"CONFLICTING_EVIDENCE".to_string()));

        // Case 2: Skin predicts Acne while user explicitly describes psoriasis + fever
        let payload2 = make_payload(Some("psoriasis with fever"), true);
        let sym2 = make_sym_provider(
            "DATASET_FALLBACK",
            vec!["psoriasis", "fever"],
            "Psoriasis",
            "Dermatology",
            0.60,
            vec!["fever"],
        );
        let res2 = run_a4_with_providers(
            &payload2,
            Some(b"fake-bytes"),
            Some(&mock_skin),
            Some(&obs),
            Some(&sym2),
            None,
        )
        .unwrap();
        let fusion2 = res2.fusion_report.unwrap();
        assert!(fusion2.conflicting_evidence_warnings.len() >= 2);
    }

    #[test]
    fn test_a4_low_confidence_and_uncertain_results() {
        let payload = make_payload(None, true);
        let mock_skin = MockSkinClassifier {
            result: Ok(make_skin_res("Eczema", "COND_ECZEMA", 0.31)),
        };
        let obs = make_skin_obs(0.82, 0.05, 0.35, 0.15);
        let res = run_a4_with_providers(
            &payload,
            Some(b"fake-bytes"),
            Some(&mock_skin),
            Some(&obs),
            None,
            None,
        )
        .unwrap();
        let fusion = res.fusion_report.unwrap();
        assert_eq!(fusion.status, "COMPLETED_UNCERTAIN");
        assert!(res.skin_analysis.unwrap().top_prediction.is_none());
        assert!(fusion
            .uncertainty_flags
            .iter()
            .any(|f| f.contains("SKIN_DIAGNOSIS_SUPPRESSED")));
    }

    #[test]
    fn test_a4_missing_classifier_and_model_unavailable() {
        // 1. Neither modality supplied -> clear validation error
        let empty_payload = make_payload(None, false);
        let err_empty =
            run_a4_with_providers(&empty_payload, None, None, None, None, None).unwrap_err();
        assert!(err_empty.contains("requires at least one available modality"));

        // 2. Skin image supplied, SkinEngine missing -> explicit unavailable error (maps to 503)
        let skin_payload = make_payload(None, true);
        let err_unavail =
            run_a4_with_providers(&skin_payload, Some(b"bytes"), None, None, None, None)
                .unwrap_err();
        assert!(err_unavail.contains("DenseNet201 ONNX engine is not loaded"));

        // 3. Skin classifier returns runtime error -> propagated cleanly, never fabricated
        let failing_skin = MockSkinClassifier {
            result: Err("ONNX session failed".into()),
        };
        let err_fail = run_a4_with_providers(
            &skin_payload,
            Some(b"bytes"),
            Some(&failing_skin),
            None,
            None,
            None,
        )
        .unwrap_err();
        assert!(err_fail.contains("ONNX session failed"));
    }

    struct FailingSymptomProvider;

    impl SymptomEvidenceProvider for FailingSymptomProvider {
        fn extract_symptoms(&self, _text: &str) -> Result<SymptomEvidenceInput, String> {
            Err("symptom extractor unavailable".into())
        }
    }

    #[test]
    fn test_a4_text_only_ignores_loaded_skin_model_and_reports_adapter_source_honestly() {
        let tmp = tempfile::tempdir().unwrap();
        let mut tracker = ExecutionTracker::new("symptoms_only", tmp.path());

        let payload = make_payload(Some("itchy dry rash"), false);
        let mock_skin = MockSkinClassifier {
            result: Ok(make_skin_res("Eczema", "COND_ECZEMA", 0.90)),
        };
        let obs = make_skin_obs(0.86, 0.04, 0.60, 0.10);
        let sym = make_sym_provider(
            "DATASET_FALLBACK",
            vec!["itching", "rash"],
            "Eczema",
            "Dermatology",
            0.55,
            vec![],
        );

        let res = run_a4_with_providers(
            &payload,
            None,
            Some(&mock_skin),
            Some(&obs),
            Some(&sym),
            Some(&mut tracker),
        )
        .unwrap();

        assert!(
            res.real_model_available,
            "Skin provider is loaded so real_model_available=true"
        );
        assert_eq!(res.execution_mode, "REAL_AGENT");
        assert_eq!(res.adapter_source, "m2_optional_interface + a4_fusion");
        assert!(res.skin_analysis.is_none());
        assert!(res.ood_assessment.is_none());

        let trace = tracker.to_value();
        assert_eq!(trace["agents"]["A4"]["status"], "Completed");
        assert_eq!(trace["agents"]["A4"]["execution_mode"], "REAL_AGENT");
    }

    #[test]
    fn test_a4_skin_image_with_and_without_ood_observer_and_failure_tracking() {
        let payload = make_payload(None, true);
        let mock_skin = MockSkinClassifier {
            result: Ok(make_skin_res("Acne", "COND_ACNE", 0.85)),
        };
        let obs = make_skin_obs(0.86, 0.04, 0.60, 0.10);

        let with_obs = run_a4_with_providers(
            &payload,
            Some(b"skin"),
            Some(&mock_skin),
            Some(&obs),
            None,
            None,
        )
        .unwrap();
        assert!(with_obs.real_model_available);
        assert_eq!(with_obs.execution_mode, "REAL_MODEL");
        assert_eq!(
            with_obs.adapter_source,
            "rust_ort_densenet201 + bioclip_ood_observer + a4_fusion"
        );
        assert!(with_obs.ood_assessment.is_some());

        let without_obs =
            run_a4_with_providers(&payload, Some(b"skin"), Some(&mock_skin), None, None, None)
                .unwrap();
        assert!(without_obs.real_model_available);
        assert_eq!(without_obs.execution_mode, "REAL_MODEL");
        assert_eq!(
            without_obs.adapter_source,
            "rust_ort_densenet201 + a4_fusion"
        );
        assert!(without_obs.ood_assessment.is_some());

        // Failure tracking: unavailable skin provider
        let tmp = tempfile::tempdir().unwrap();
        let mut t_unavail = ExecutionTracker::new("symptoms_only", tmp.path());
        assert!(run_a4_with_providers(
            &payload,
            Some(b"skin"),
            None,
            None,
            None,
            Some(&mut t_unavail)
        )
        .is_err());
        let tr_unavail = t_unavail.to_value();
        assert_eq!(tr_unavail["agents"]["A4"]["status"], "Failed");
        assert_eq!(tr_unavail["agents"]["A4"]["execution_mode"], "REAL_MODEL");

        // Failure tracking: failing skin classifier
        let mut t_skin_err = ExecutionTracker::new("symptoms_only", tmp.path());
        let failing_skin = MockSkinClassifier {
            result: Err("ONNX session failed".into()),
        };
        assert!(run_a4_with_providers(
            &payload,
            Some(b"skin"),
            Some(&failing_skin),
            None,
            None,
            Some(&mut t_skin_err)
        )
        .is_err());
        let tr_skin_err = t_skin_err.to_value();
        assert_eq!(tr_skin_err["agents"]["A4"]["status"], "Failed");
        assert!(tr_skin_err["agents"]["A4"]["error_message"]
            .as_str()
            .unwrap()
            .contains("ONNX session failed"));

        // Failure tracking: unavailable symptom provider
        let txt_payload = make_payload(Some("itchy rash"), false);
        let mut t_no_sym = ExecutionTracker::new("symptoms_only", tmp.path());
        assert!(
            run_a4_with_providers(&txt_payload, None, None, None, None, Some(&mut t_no_sym))
                .is_err()
        );
        let tr_no_sym = t_no_sym.to_value();
        assert_eq!(tr_no_sym["agents"]["A4"]["status"], "Failed");
        assert_eq!(tr_no_sym["agents"]["A4"]["execution_mode"], "REAL_AGENT");

        // Failure tracking: failing symptom extraction provider
        let mut t_sym_err = ExecutionTracker::new("symptoms_only", tmp.path());
        let failing_sym = FailingSymptomProvider;
        assert!(run_a4_with_providers(
            &txt_payload,
            None,
            None,
            None,
            Some(&failing_sym),
            Some(&mut t_sym_err)
        )
        .is_err());
        let tr_sym_err = t_sym_err.to_value();
        assert_eq!(tr_sym_err["agents"]["A4"]["status"], "Failed");
        assert_eq!(tr_sym_err["agents"]["A4"]["execution_mode"], "REAL_AGENT");
        assert!(tr_sym_err["agents"]["A4"]["error_message"]
            .as_str()
            .unwrap()
            .contains("symptom extractor unavailable"));
    }
}
