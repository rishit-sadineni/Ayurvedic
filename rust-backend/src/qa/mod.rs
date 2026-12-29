//! Deterministic local question-answering system restricted strictly to Ayurvedic healthcare FAQs,
//! greetings, assistant identity, and active session summaries.

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::db::{ChatMessage, SessionAnalysisContext};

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
