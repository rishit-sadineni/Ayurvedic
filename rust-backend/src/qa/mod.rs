//! Deterministic local question-answering system restricted strictly to Ayurvedic healthcare FAQs,
//! greetings, assistant identity, and active session summaries.

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::db::{ChatMessage, SessionAnalysisContext};
use crate::knowledge::KnowledgeBase;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeterministicQaOutcome {
    pub answered_locally: bool,
    pub category: String,
    pub answer: String,
    pub needs_web_search: bool,
    #[serde(default)]
    pub topic: Option<String>,
}

pub fn answer_deterministic(
    query: &str,
    history: &[ChatMessage],
    last_ctx: Option<&SessionAnalysisContext>,
) -> DeterministicQaOutcome {
    let trimmed = query.trim();
    let low = trimmed.to_ascii_lowercase();

    // 1. Greetings.
    let greet_re = Regex::new(
        r"^(?:hi|hello|hey|good\s+morning|good\s+afternoon|good\s+evening|greetings|namaste|thanks|thank\s+you)[!.,\s]*$",
    )
    .expect("valid regex");
    if greet_re.is_match(&low) {
        return DeterministicQaOutcome {
            answered_locally: true,
            category: "greeting".into(),
            answer: "Namaste! I am your Ayurvedic Healthcare & Medicinal Plant Assistant. You can upload medicinal plant or skin-condition photos or ask about Ayurveda, diseases and symptoms, medicinal plants, classical formulations, dosage references, diet/lifestyle, or safety contraindications.".into(),
            needs_web_search: false,
            topic: None,
        };
    }

    // 2. Identity / capability questions.
    if low.contains("your name")
        || low.contains("who are you")
        || low.contains("what are you")
        || low.contains("what can you do")
    {
        return DeterministicQaOutcome {
            answered_locally: true,
            category: "identity".into(),
            answer: "I'm specialized in Ayurvedic healthcare, medicinal plants and traditional medicine. I combine a 391-species BioCLIP 2.5 plant classifier, a 12-class DenseNet201 skin-condition model, a 1,700-record symptom triage dataset, classical Ayurvedic formulations, safety validation, and Google Gemini grounded synthesis.".into(),
            needs_web_search: false,
            topic: Some("assistant_identity".into()),
        };
    }

    // 3. Ayurvedic session recap follow-up ("What did we find earlier?", "Tell me more about that plant")
    if let Some(ctx) = last_ctx {
        if low.contains("in more detail") && ctx.last_general_topic.as_deref() == Some("assistant_identity") {
            return DeterministicQaOutcome {
                answered_locally: true,
                category: "identity_detail".into(),
                answer: "System architecture details: Requests flow through Input & Ayurvedic Domain Guard (A1), Model-Exact Preprocessing (A2), BioCLIP 2.5 ONNX for 391 plants (A5), DenseNet201 ONNX + 1,700-record symptom triage (A4), Formulations, Dosage References & 9-Axis Safety Validation (A6), Grounded Explanation Assembly (A3), and SQLite session persistence.".into(),
                needs_web_search: false,
                topic: Some("assistant_identity".into()),
            };
        }

        if (low.contains("previous")
            || low.contains("earlier")
            || low.contains("that plant")
            || low.contains("this plant")
            || low.contains("follow up")
            || low.contains("what did we find")
            || low.contains("remind me"))
            && (ctx.predicted_plant.is_some()
                || ctx.skin_top_prediction.is_some()
                || !ctx.matched_species.is_empty())
        {
            let mut parts = Vec::new();
            if let Some(p) = &ctx.predicted_plant {
                parts.push(format!(
                    "Previous plant identification: {} ({}).",
                    p,
                    ctx.predicted_common_name.as_deref().unwrap_or("N/A")
                ));
            }
            if let Some(s) = &ctx.skin_top_prediction {
                parts.push(format!("Previous skin analysis top match: {s}."));
            }
            if !ctx.identified_symptoms.is_empty() {
                parts.push(format!(
                    "Identified symptoms: {}.",
                    ctx.identified_symptoms.join(", ")
                ));
            }
            if !ctx.matched_species.is_empty() {
                parts.push(format!(
                    "Referenced botanical species: {}.",
                    ctx.matched_species.join(", ")
                ));
            }
            if !history.is_empty() {
                parts.push(format!("Session turns recorded: {}.", history.len() / 2));
            }
            return DeterministicQaOutcome {
                answered_locally: true,
                category: "session_followup".into(),
                answer: parts.join(" "),
                needs_web_search: false,
                topic: ctx
                    .predicted_plant
                    .clone()
                    .or_else(|| ctx.skin_top_prediction.clone()),
            };
        }
    }

    // 4. Ayurvedic/Clinical FAQs.
    if low.contains("how does plant")
        || low.contains("how many plant")
        || low.contains("supported plant")
    {
        return DeterministicQaOutcome {
            answered_locally: true,
            category: "faq_plants".into(),
            answer: "The plant classifier recognizes 391 botanical and medicinal species using BioCLIP 2.5 Huge (ViT-H/14) fine-tuned with a 391-class cosine prototype adapter, backed by 4,993 reference images and morphological metadata.".into(),
            needs_web_search: false,
            topic: Some("faq_plants".into()),
        };
    }
    if low.contains("how many skin")
        || low.contains("supported skin")
        || low.contains("what skin condition")
    {
        return DeterministicQaOutcome {
            answered_locally: true,
            category: "faq_skin".into(),
            answer: "The DenseNet201 skin model evaluates 12 categories: Acne, Contact Dermatitis, Drug Rash / Eruption, Eczema / Atopic Dermatitis, Folliculitis, Fungal Infection (Tinea), Herpes (Simplex / Zoster), Impetigo / Bacterial, Insect Bite, Psoriasis, Urticaria (Hives), and Vitiligo. Results are decision-support only, not medical diagnoses.".into(),
            needs_web_search: false,
            topic: Some("faq_skin".into()),
        };
    }

    // 5. Remaining in-domain questions route to A4/A6/RAG/Gemini.
    DeterministicQaOutcome {
        answered_locally: false,
        category: "ayurveda_or_health_pipeline".into(),
        answer: String::new(),
        needs_web_search: false,
        topic: Some(trimmed.to_string()),
    }
}

/// Deterministic post-generation safety-override guard backed by `herb_safety_interactions.csv`.
/// Appends a non-duplicative `[CRITICAL Safety Override]` or `[Safety & Interactions]` note
/// whenever a toxic botanical or documented blood-thinner/pregnancy/renal interaction is mentioned.
pub fn apply_herb_safety_override(answer: &str, kb: &KnowledgeBase) -> (String, Vec<String>) {
    let trimmed = answer.trim();
    if trimmed.is_empty() {
        return (String::new(), Vec::new());
    }
    let low = trimmed.to_ascii_lowercase();
    let mut appended_alerts: Vec<String> = Vec::new();
    let mut notices: Vec<String> = Vec::new();

    for rec in &kb.herb_safety_interactions {
        let sev_up = rec.severity.trim().to_ascii_uppercase();
        if !matches!(sev_up.as_str(), "CRITICAL" | "HIGH") {
            continue;
        }
        let ent_low = rec.entity_name.to_ascii_lowercase();
        let sci_head = rec
            .entity_name
            .split('(')
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        let raw_head = rec
            .botanical_raw
            .split(['(', ':'])
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();

        let mut aliases: Vec<&str> = Vec::new();
        if sci_head.len() >= 5 {
            aliases.push(sci_head.as_str());
        }
        if raw_head.len() >= 5 {
            aliases.push(raw_head.as_str());
        }
        let extra: &[&str] = if ent_low.contains("aconitum") {
            &["aconitum", "vatsanabha", "aconitine"]
        } else if ent_low.contains("abrus") {
            &["abrus", "gunja", "abrin"]
        } else if ent_low.contains("strychnos") {
            &["strychnos", "nux-vomica", "kuchila", "strychnine"]
        } else if ent_low.contains("croton") {
            &["croton tiglium", "jamalgota"]
        } else if ent_low.contains("gloriosa") {
            &["gloriosa", "langali", "garbhaghatini"]
        } else if ent_low.contains("aristolochia") {
            &["aristolochia", "kitamari", "aristolochic"]
        } else if ent_low.contains("plumbago") {
            &["plumbago zeylanica", "chitraka"]
        } else if ent_low.contains("curcuma") {
            &["curcuma longa", "turmeric", "haridra"]
        } else if ent_low.contains("zingiber") {
            &["zingiber officinale", "ginger", "shunthi"]
        } else if ent_low.contains("aloe") {
            &["aloe vera", "aloe latex", "kumari"]
        } else if ent_low.contains("withania") {
            &["withania somnifera", "ashwagandha"]
        } else if ent_low.contains("piper longum") {
            &["piper longum", "pippali"]
        } else if ent_low.contains("moringa") {
            &["moringa oleifera", "moringa", "shigru"]
        } else if ent_low.contains("triphala") {
            &["triphala"]
        } else {
            &[]
        };

        let matched = aliases.iter().chain(extra.iter()).any(|kw| {
            !kw.is_empty() && low.contains(kw)
        });
        if !matched {
            continue;
        }

        let is_blood_thinner_or_preg = rec.drug_interactions.to_ascii_lowercase().contains("warfarin")
            || rec.drug_interactions.to_ascii_lowercase().contains("aspirin")
            || rec.drug_interactions.to_ascii_lowercase().contains("blood")
            || rec.contraindications.to_ascii_lowercase().contains("pregnancy");
        let is_toxic_herb = sev_up == "CRITICAL" || rec.safety_category.contains("TOXICITY") || rec.safety_category.contains("TOXIN");
        if !is_toxic_herb && !is_blood_thinner_or_preg {
            continue;
        }

        let cite = if rec.source_dataset.contains("kumar_2017") {
            "Kumar et al., 2017"
        } else if rec.source_dataset.contains("joy_1998") {
            "Joy et al., 1998"
        } else if rec.source_dataset.contains("kareem_2022") {
            "Kareem & Yoganandham, 2022"
        } else {
            rec.source_dataset.as_str()
        };

        let already_flagged = low.contains(&format!("[{} safety", sev_up.to_ascii_lowercase()))
            && low.contains(&sci_head);
        if already_flagged {
            continue;
        }

        // For HIGH-severity herbs, avoid duplicating if key interaction/contraindication is already stated clearly.
        let inter_covered = !rec.drug_interactions.trim().is_empty()
            && ((rec.drug_interactions.to_ascii_lowercase().contains("warfarin") && (low.contains("warfarin") || low.contains("blood thinner") || low.contains("anticoagulant")))
                || (rec.drug_interactions.to_ascii_lowercase().contains("sedative") && low.contains("sedative"))
                || (rec.drug_interactions.to_ascii_lowercase().contains("potassium") && low.contains("potassium")));
        let contra_covered = rec.contraindications.to_ascii_lowercase().contains("pregnancy")
            && low.contains("pregnan");
        if !is_toxic_herb && inter_covered && contra_covered {
            continue;
        }

        let mut detail_parts = Vec::new();
        if !rec.contraindications.trim().is_empty() {
            detail_parts.push(format!("Contraindicated: {}", rec.contraindications.trim()));
        }
        if !rec.drug_interactions.trim().is_empty() {
            detail_parts.push(format!("Interactions: {}", rec.drug_interactions.trim()));
        }
        if is_toxic_herb && !rec.improper_usage_and_risks.trim().is_empty() {
            detail_parts.push(rec.improper_usage_and_risks.trim().to_string());
        }
        let tag = if is_toxic_herb {
            "CRITICAL Safety Override"
        } else {
            "Safety & Interaction Notice"
        };
        let msg = format!(
            "**[{tag} — {} ({})]:** {}",
            rec.entity_name,
            cite,
            detail_parts.join(" | ")
        );
        notices.push(format!("{tag} ({}): {}", rec.entity_name, detail_parts.join(" | ")));
        if !appended_alerts.contains(&msg) {
            appended_alerts.push(msg);
        }
        if appended_alerts.len() >= 2 {
            break;
        }
    }

    if appended_alerts.is_empty() {
        (trimmed.to_string(), notices)
    } else {
        (
            format!("{}\n\n{}", trimmed, appended_alerts.join("\n")),
            notices,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AppConfig;
    use std::path::PathBuf;

    #[test]
    fn test_herb_safety_override_guard() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .to_path_buf();
        let cfg = AppConfig::from_root(&root);
        let kb = KnowledgeBase::load(&cfg);

        let (out_acon, notices_acon) = apply_herb_safety_override(
            "Aconitum ferox is sometimes discussed in classical detoxification texts.",
            &kb,
        );
        assert!(
            out_acon.contains("CRITICAL Safety Override"),
            "Expected critical override for Aconitum ferox: {out_acon}"
        );
        assert!(!notices_acon.is_empty());

        let (out_turm, notices_turm) = apply_herb_safety_override(
            "Turmeric root contains curcuminoids used in culinary cooking.",
            &kb,
        );
        assert!(
            out_turm.contains("Kumar et al., 2017"),
            "Expected Kumar et al., 2017 citation for Turmeric interaction: {out_turm}"
        );
        assert!(out_turm.to_ascii_lowercase().contains("warfarin"));
        assert!(!notices_turm.is_empty());

        let (out_clean, notices_clean) = apply_herb_safety_override(
            "Stay hydrated and monitor mild symptoms closely.",
            &kb,
        );
        assert_eq!(out_clean, "Stay hydrated and monitor mild symptoms closely.");
        assert!(notices_clean.is_empty());
    }
}
