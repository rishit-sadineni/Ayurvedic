//! Reusable intent-aware 5-second visual presentation builder.
//! Automatically selects the optimal layout (first-aid, formulation comparison,
//! formulation info, plant ID, skin assessment, symptom guide, or Ayurvedic concept)
//! from verified A1-A6, KB, Hybrid RAG, and safety outputs.

use serde::{Deserialize, Serialize};

use crate::agents::a1::{classify_query_intent_category, QueryIntentCategory};
use crate::agents::a4::A4Result;
use crate::agents::a5::A5Result;
use crate::agents::a6::A6Output;
use crate::api::schemas::SourceLink;
use crate::knowledge::{FormulationRecord, KnowledgeBase};
use crate::rag::HybridRagResult;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SafetyBanner {
    /// "emergency" | "caution"
    pub severity: String,
    pub title: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub red_flags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PlantVisualCard {
    pub plant_index: usize,
    pub common_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scientific_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub badge: Option<String>,
    /// "ok" | "warn" | "info"
    pub badge_tone: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_url: Option<String>,
    pub image_alt: String,
    pub summary_line: String,
    pub is_uncertain: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct FormulationVisualCard {
    pub formulation_id: String,
    pub formulation_name: String,
    pub formulation_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_caption: Option<String>,
    /// "arishta" | "churna" | "kwatha" | "taila" | "ghrita" | "vati" | "formulation"
    pub icon_kind: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub key_ingredients: Vec<String>,
    pub traditional_indications: String,
    pub dosage: String,
    pub precautions: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub classical_reference: Option<String>,
    pub dosage_established: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct FirstAidStep {
    pub step_number: usize,
    pub title: String,
    pub action: String,
    /// "water" | "remove" | "dressing" | "doctor"
    pub icon: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct FlowNode {
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// "neutral" | "warn" | "ok" | "accent"
    pub tone: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct FlowchartDiagram {
    pub title: String,
    pub nodes: Vec<FlowNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PreparationStepImage {
    pub step_number: usize,
    /// "Raw Ingredients" | "Preparation Process" | "Final Product"
    pub stage: String,
    pub image_url: String,
    pub fallback_image_url: String,
    pub alt: String,
    pub caption: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PreparationGallery {
    pub entity_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scientific_name: Option<String>,
    pub formulation_type: String,
    pub preparation_summary: String,
    pub reference_notice: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub safety_caution: Option<String>,
    pub is_broken_skin_contraindicated: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<PreparationStepImage>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ExpandableSection {
    pub id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub badge: Option<String>,
    #[serde(default)]
    pub default_open: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub paragraphs: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bullets: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub preparation_galleries: Vec<PreparationGallery>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<SourceLink>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct FollowUpPrompt {
    pub label: String,
    pub prompt: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
}

impl FollowUpPrompt {
    fn new(label: &str, prompt: &str, icon: Option<&str>) -> Self {
        Self {
            label: cap_words(label, 6),
            prompt: prompt.to_string(),
            icon: icon.map(String::from),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ResponsePresentation {
    /// "first_aid" | "formulation_comparison" | "formulation_info" | "emergency" | "symptom_guide" | "skin_assessment" | "plant_profile" | "multi_plant" | "plant_skin_check" | "ayurvedic_concept" | "ayurvedic_qa" | "out_of_domain"
    pub mode: String,
    /// Explicit UI layout directive for frontend rendering.
    pub layout_type: String,
    /// <= 15 words main action-first takeaway.
    pub main_takeaway: String,
    /// Contextual illustration tag when genuinely helpful: "burn_first_aid" | "triage" | "skin" | "herb" | "ayurveda" | "alert"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub illustration: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub first_aid_steps: Vec<FirstAidStep>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub do_actions: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dont_actions: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub safety_banner: Option<SafetyBanner>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub formulation_cards: Vec<FormulationVisualCard>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub plant_cards: Vec<PlantVisualCard>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flowchart: Option<FlowchartDiagram>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follow_up_question: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub follow_up_selectors: Vec<FollowUpPrompt>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub expandable_sections: Vec<ExpandableSection>,
}

pub struct PresentationInput<'a> {
    pub user_query: &'a str,
    pub routing_mode: &'a str,
    pub kb: &'a KnowledgeBase,
    pub a4: Option<&'a A4Result>,
    pub a5: Option<&'a A5Result>,
    pub a6: Option<&'a A6Output>,
    pub rag: Option<&'a HybridRagResult>,
    pub sources: &'a [SourceLink],
    pub is_followup: bool,
}

pub fn refine_takeaway_from_answer(pres: &mut ResponsePresentation, answer: &str) {
    if !matches!(pres.mode.as_str(), "ayurvedic_qa" | "ayurvedic_concept") {
        return;
    }
    let first_line = answer
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with('*') && !l.starts_with('-'))
        .unwrap_or(answer.trim());
    let cleaned = first_line
        .replace("**", "")
        .replace("__", "")
        .replace('`', "");
    let first_sent = cleaned
        .split(['.', '!', '?'])
        .next()
        .map(str::trim)
        .unwrap_or("");
    if first_sent.split_whitespace().count() >= 3 {
        let mut s = cap_words(first_sent, 15);
        if !s.ends_with(['.', '!', '?']) {
            s.push('.');
        }
        pres.main_takeaway = s;
    }
}

pub fn cap_words(raw: &str, max_words: usize) -> String {
    let words: Vec<&str> = raw.split_whitespace().collect();
    if words.len() <= max_words {
        return words.join(" ");
    }
    let trimmed = words[..max_words]
        .join(" ")
        .trim_end_matches([',', ';', ':'])
        .to_string();
    if trimmed.ends_with(['.', '!', '?']) {
        trimmed
    } else {
        format!("{trimmed}.")
    }
}

fn short_sentence(raw: &str, max_chars: usize) -> String {
    let cleaned: String = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if cleaned.chars().count() <= max_chars {
        return cleaned;
    }
    let slice: String = cleaned.chars().take(max_chars).collect();
    if let Some(pos) = slice.rfind(". ") {
        if pos >= max_chars / 2 {
            return slice[..=pos].to_string();
        }
    }
    if let Some(pos) = slice.rfind(' ') {
        return format!("{}...", &slice[..pos]);
    }
    format!("{slice}...")
}

fn encode_query_component(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char)
            }
            b' ' => out.push('+'),
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

pub fn user_reported_red_flags(text: &str) -> bool {
    let low = text.to_ascii_lowercase();
    [
        "chills",
        "breath",
        "shortness of breath",
        "chest pain",
        "lip",
        "throat",
        "tongue",
        "blister",
        "oozing",
        "pus",
        "bleed",
        "severe pain",
        "intense pain",
        "burning pain",
        "spreading fast",
        "rapidly spreading",
        "faint",
        "dizzy",
        "confused",
        "stiff neck",
        "new medicine",
        "new medication",
        "started a drug",
        "anaphyl",
        "high fever",
    ]
    .iter()
    .any(|kw| low.contains(kw))
}

pub fn is_skin_related_symptom(user_query: &str, a4: Option<&A4Result>) -> bool {
    if a4.and_then(|r| r.skin_analysis.as_ref()).is_some() {
        return true;
    }
    let q_low = user_query.to_ascii_lowercase();
    let cats = a4
        .map(|r| r.candidate_categories.join(" ").to_ascii_lowercase())
        .unwrap_or_default();
    let syms = a4
        .map(|r| r.identified_symptoms.join(" ").to_ascii_lowercase())
        .unwrap_or_default();
    let combined = format!("{q_low} {cats} {syms}");
    [
        "rash",
        "skin",
        "itch",
        "hives",
        "eczema",
        "psoriasis",
        "acne",
        "pimple",
        "dermat",
        "blister",
        "redness",
        "scaly",
        "tinea",
        "ringworm",
        "fungal",
        "boil",
    ]
    .iter()
    .any(|kw| combined.contains(kw))
}

pub fn is_fever_symptom(user_query: &str) -> bool {
    let low = user_query.to_ascii_lowercase();
    low.contains("fever") && !low.contains("what is ") && !low.contains("in ayurveda")
}

pub fn is_informational_condition_question(user_query: &str) -> bool {
    let low = user_query.trim().to_ascii_lowercase();
    low.starts_with("what is ")
        || low.starts_with("what are ")
        || low.starts_with("explain ")
        || low.starts_with("define ")
        || low.starts_with("tell me about ")
}

pub fn is_brief_unspecified_symptom(user_query: &str, a4: Option<&A4Result>) -> bool {
    let Some(r4) = a4 else {
        return false;
    };
    if r4.skin_analysis.is_some() || is_informational_condition_question(user_query) {
        return false;
    }
    let word_count = user_query.split_whitespace().count();
    word_count <= 7 && !user_reported_red_flags(user_query) && r4.identified_symptoms.len() <= 2
}

fn is_high_risk_skin_class(a4: Option<&A4Result>) -> bool {
    a4.and_then(|r| r.skin_analysis.as_ref())
        .and_then(|sa| sa.top_condition_id.as_deref())
        .map(|cid| {
            matches!(
                cid,
                "COND_DRUG_RASH" | "COND_HERPES" | "COND_IMPETIGO_BACTERIAL" | "COND_URTICARIA"
            )
        })
        .unwrap_or(false)
}

fn is_emergency_or_unsafe_selfcare(input: &PresentationInput<'_>) -> bool {
    if user_reported_red_flags(input.user_query) || is_high_risk_skin_class(input.a4) {
        return true;
    }
    if let Some(a6) = input.a6 {
        if a6
            .ayurvedic_concepts
            .iter()
            .any(|c| !c.self_treatment_appropriate)
        {
            return true;
        }
    }
    false
}

fn species_image_url(kb: &KnowledgeBase, scientific_name: Option<&str>) -> Option<String> {
    let sci = scientific_name?.trim();
    if sci.is_empty() {
        return None;
    }
    if kb.find_species_image_file(sci).is_some() {
        Some(format!(
            "/api/v1/knowledge/species-image?species={}",
            encode_query_component(sci)
        ))
    } else {
        None
    }
}

pub fn build_response_presentation(input: &PresentationInput<'_>) -> ResponsePresentation {
    if input.routing_mode == "out_of_domain_declined" {
        return ResponsePresentation {
            mode: "out_of_domain".into(),
            layout_type: "out_of_domain".into(),
            main_takeaway: "I only help with Ayurvedic care, medicinal plants, and health.".into(),
            follow_up_question: Some("What health, plant, or Ayurveda topic can I help with?".into()),
            follow_up_selectors: vec![
                FollowUpPrompt::new(
                    "Compare formulations",
                    "Tell me about Abhayarishta and Ashwagandharishta",
                    Some("ayurveda"),
                ),
                FollowUpPrompt::new(
                    "Medicinal plant",
                    "What is Ashwagandha used for?",
                    Some("herb"),
                ),
                FollowUpPrompt::new(
                    "Ayurvedic concept",
                    "What is Jwara in Ayurveda?",
                    Some("ayurveda"),
                ),
            ],
            ..Default::default()
        };
    }

    let has_skin_photo = input
        .a4
        .and_then(|r| r.skin_analysis.as_ref())
        .is_some();
    let has_plant_photo = input
        .a5
        .map(|p| !p.is_unsupported_image && (p.predicted_botanical_name.is_some() || !p.detected_plants.is_empty()))
        .unwrap_or(false);

    let intent_cat = classify_query_intent_category(
        input.user_query,
        has_plant_photo,
        has_skin_photo,
        Some(input.kb),
    );

    // 1. First-Aid & Burn Injuries take 100% clinical priority (no Ayurvedic herbs/ghee/pastes)
    if intent_cat == QueryIntentCategory::FirstAidInjury {
        return build_first_aid_presentation(input.user_query);
    }

    // 2. Formulation Comparison (2+ formulations) OR Single Formulation Info
    if matches!(
        intent_cat,
        QueryIntentCategory::FormulationComparison | QueryIntentCategory::FormulationInfo
    ) && !has_skin_photo
        && !has_plant_photo
    {
        if let Some(pres) = build_formulation_presentation(input, intent_cat) {
            return pres;
        }
    }

    let brief_symptom = is_brief_unspecified_symptom(input.user_query, input.a4);
    let skin_symptom = is_skin_related_symptom(input.user_query, input.a4);
    let fever_symptom = is_fever_symptom(input.user_query);
    let info_question = is_informational_condition_question(input.user_query) && !has_skin_photo;
    let user_red = user_reported_red_flags(input.user_query);
    let unsafe_or_emergency = is_emergency_or_unsafe_selfcare(input);

    let mode = if unsafe_or_emergency && !has_plant_photo {
        "emergency"
    } else if has_plant_photo && has_skin_photo {
        "plant_skin_check"
    } else if input
        .a5
        .map(|p| p.detected_plants.len() >= 2)
        .unwrap_or(false)
    {
        "multi_plant"
    } else if has_skin_photo {
        "skin_assessment"
    } else if has_plant_photo || intent_cat == QueryIntentCategory::PlantInfo {
        "plant_profile"
    } else if intent_cat == QueryIntentCategory::GeneralAyurveda || info_question {
        "ayurvedic_qa"
    } else if matches!(
        input.routing_mode,
        "symptoms_only" | "symptoms_followup" | "symptom_or_skin"
    ) || input.a4.is_some()
    {
        "symptom_guide"
    } else {
        "ayurvedic_qa"
    };

    let main_takeaway = build_main_takeaway(
        input,
        mode,
        brief_symptom,
        skin_symptom,
        fever_symptom,
        user_red,
        unsafe_or_emergency,
    );
    let illustration = pick_illustration(mode, unsafe_or_emergency);
    let (do_actions, dont_actions) = build_do_dont(
        input,
        mode,
        brief_symptom,
        skin_symptom,
        fever_symptom,
        unsafe_or_emergency,
    );
    let safety_banner = build_safety_banner(
        input,
        mode,
        brief_symptom,
        skin_symptom,
        fever_symptom,
        user_red,
        unsafe_or_emergency,
    );

    let plant_cards = if unsafe_or_emergency
        || matches!(mode, "symptom_guide" | "ayurvedic_qa")
        || (brief_symptom && !has_plant_photo && intent_cat != QueryIntentCategory::PlantInfo)
    {
        Vec::new()
    } else {
        build_plant_cards(input)
    };

    let flowchart = build_minimal_flowchart(input, mode, unsafe_or_emergency);
    let (follow_up_question, follow_up_selectors) =
        build_single_followup(input, mode, brief_symptom, skin_symptom, fever_symptom, unsafe_or_emergency);
    let expandable_sections =
        build_expandable_sections(input, mode, brief_symptom, unsafe_or_emergency);

    let layout_type = if mode == "ayurvedic_qa" && (intent_cat == QueryIntentCategory::GeneralAyurveda || info_question) {
        "ayurvedic_concept"
    } else if mode == "plant_profile" && !has_plant_photo {
        "plant_info"
    } else {
        mode
    };

    ResponsePresentation {
        mode: mode.into(),
        layout_type: layout_type.into(),
        main_takeaway,
        illustration,
        first_aid_steps: Vec::new(),
        do_actions,
        dont_actions,
        safety_banner,
        formulation_cards: Vec::new(),
        plant_cards,
        flowchart,
        follow_up_question,
        follow_up_selectors,
        expandable_sections,
    }
}

fn build_first_aid_presentation(user_query: &str) -> ResponsePresentation {
    let q_low = user_query.to_ascii_lowercase();
    let is_burn = ["burn", "burned", "burns", "scald", "scalded", "charcoal", "boiling"]
        .iter()
        .any(|k| q_low.contains(k));
    let on_feet = q_low.contains("foot") || q_low.contains("feet") || q_low.contains("hand") || q_low.contains("face");

    if is_burn {
        let takeaway = if on_feet {
            "Cool the burn under cool running water for 20 minutes, then get medical care."
        } else {
            "Cool the burn immediately under cool running water for 20 minutes."
        };
        let steps = vec![
            FirstAidStep {
                step_number: 1,
                title: "Cool for 20 minutes".into(),
                action: "Hold under cool (not ice-cold) running tap water for 20 minutes.".into(),
                icon: "water".into(),
            },
            FirstAidStep {
                step_number: 2,
                title: "Remove loose footwear or jewelry".into(),
                action: "Remove shoes, socks, or rings gently ONLY if not stuck to skin.".into(),
                icon: "remove".into(),
            },
            FirstAidStep {
                step_number: 3,
                title: "Cover loosely".into(),
                action: "Protect with a clean, non-fluffy cloth or sterile non-stick dressing.".into(),
                icon: "dressing".into(),
            },
            FirstAidStep {
                step_number: 4,
                title: if on_feet { "Get medical exam promptly".into() } else { "Check if medical care is needed".into() },
                action: if on_feet {
                    "Burns on the feet have higher infection and mobility risk — see a doctor promptly.".into()
                } else {
                    "See a doctor right away for blisters, deep/charred skin, or large areas.".into()
                },
                icon: "doctor".into(),
            },
        ];
        return ResponsePresentation {
            mode: "first_aid".into(),
            layout_type: "first_aid".into(),
            main_takeaway: cap_words(takeaway, 15),
            illustration: Some("burn_first_aid".into()),
            first_aid_steps: steps,
            do_actions: Vec::new(),
            dont_actions: vec![
                cap_words("Apply ghee, oils, butter, or aloe vera on fresh burns", 10),
                cap_words("Put ice, toothpaste, or herbal pastes on the wound", 10),
                cap_words("Pop blisters or pull away stuck cloth or socks", 10),
            ],
            safety_banner: Some(SafetyBanner {
                severity: "emergency".into(),
                title: if on_feet {
                    "Foot Burns Need Prompt Medical Evaluation".into()
                } else {
                    "When to Get Emergency Burn Care".into()
                },
                message: "Seek urgent care immediately if you notice any of these signs:".into(),
                red_flags: vec![
                    cap_words("White, leathery, or charred painless skin", 10),
                    cap_words("Deep blisters, large burn area, or high pain", 10),
                    cap_words("You have diabetes, poor circulation, or signs of infection", 10),
                ],
            }),
            formulation_cards: Vec::new(),
            plant_cards: Vec::new(),
            flowchart: Some(FlowchartDiagram {
                title: "Burn First-Aid Flow".into(),
                nodes: vec![
                    FlowNode { label: "1. Burn".into(), note: Some("Stop heat source".into()), tone: "warn".into() },
                    FlowNode { label: "2. Cool Water".into(), note: Some("20 min running water".into()), tone: "accent".into() },
                    FlowNode { label: "3. Clean Cover".into(), note: Some("Loose sterile dressing".into()), tone: "neutral".into() },
                    FlowNode { label: "4. Doctor Check".into(), note: Some("Assess foot/depth".into()), tone: "ok".into() },
                ],
            }),
            follow_up_question: Some("Do you see blisters, charred skin, or is anything stuck to the burn?".into()),
            follow_up_selectors: vec![
                FollowUpPrompt::new("Blisters or raw skin", "The burn has blisters and raw painful skin.", Some("alert")),
                FollowUpPrompt::new("Red & sore only", "The skin is red and sore without blisters.", Some("triage")),
                FollowUpPrompt::new("White or charred", "Parts of the burn look white, numb, or charred.", Some("alert")),
            ],
            expandable_sections: Vec::new(),
        };
    }

    // General acute injury / bleeding / poisoning / trauma first aid
    ResponsePresentation {
        mode: "first_aid".into(),
        layout_type: "first_aid".into(),
        main_takeaway: "Prioritize standard first aid and get prompt medical care for acute injuries.".into(),
        illustration: Some("alert".into()),
        first_aid_steps: vec![
            FirstAidStep {
                step_number: 1,
                title: "Stay safe & stop ongoing harm".into(),
                action: "Move away from the hazard and apply firm clean pressure if bleeding.".into(),
                icon: "dressing".into(),
            },
            FirstAidStep {
                step_number: 2,
                title: "Keep the wound clean".into(),
                action: "Rinse minor dirt with clean water; do not probe deep wounds.".into(),
                icon: "water".into(),
            },
            FirstAidStep {
                step_number: 3,
                title: "Seek urgent clinical care".into(),
                action: "Get prompt medical attention if pain, swelling, or bleeding is severe.".into(),
                icon: "doctor".into(),
            },
        ],
        do_actions: Vec::new(),
        dont_actions: vec![
            cap_words("Apply herbal pastes or oils to fresh wounds", 10),
            cap_words("Delay emergency care if bleeding or breathing worsens", 10),
        ],
        safety_banner: Some(SafetyBanner {
            severity: "emergency".into(),
            title: "Urgent Medical Care Advised".into(),
            message: "Acute injuries require medical assessment rather than home herbal care.".into(),
            red_flags: vec![
                cap_words("Heavy bleeding, deep wound, or severe swelling", 10),
                cap_words("Dizziness, fainting, or trouble breathing", 10),
            ],
        }),
        flowchart: None,
        follow_up_question: Some("Is there heavy bleeding, numbness, or severe swelling?".into()),
        follow_up_selectors: vec![
            FollowUpPrompt::new("Heavy bleeding/severe pain", "There is heavy bleeding or severe pain.", Some("alert")),
            FollowUpPrompt::new("Mild surface injury", "It is a mild surface injury.", Some("triage")),
        ],
        ..Default::default()
    }
}

fn formulation_icon_kind(category: &str) -> String {
    let low = category.to_ascii_lowercase();
    if low.contains("arishta") || low.contains("asava") {
        "arishta".into()
    } else if low.contains("churna") || low.contains("curna") {
        "churna".into()
    } else if low.contains("kwatha") || low.contains("kashaya") {
        "kwatha".into()
    } else if low.contains("taila") {
        "taila".into()
    } else if low.contains("ghrita") {
        "ghrita".into()
    } else if low.contains("vati") || low.contains("guggulu") || low.contains("gutika") {
        "vati".into()
    } else {
        "formulation".into()
    }
}

fn clean_formulation_display_name(f: &FormulationRecord) -> String {
    let up = f.formulation_name.trim();
    if up.eq_ignore_ascii_case("ABHAYARISTA") {
        return "Abhayarishta".into();
    }
    if up.eq_ignore_ascii_case("ASVAGANDHADYARISTA") {
        return "Ashwagandharishta".into();
    }
    if up.eq_ignore_ascii_case("TRIPHALA CURNA") {
        return "Triphala Churna".into();
    }
    // Convert SCREAMING_CAPS from CSV cleanly to Title Case
    if up.chars().all(|c| !c.is_ascii_lowercase()) && up.len() > 3 {
        return up
            .split_whitespace()
            .map(|w| {
                let mut ch = w.chars();
                match ch.next() {
                    None => String::new(),
                    Some(first) => first.to_uppercase().collect::<String>() + &ch.as_str().to_lowercase(),
                }
            })
            .collect::<Vec<_>>()
            .join(" ");
    }
    up.to_string()
}

fn build_formulation_card(f: &FormulationRecord, kb: &KnowledgeBase) -> FormulationVisualCard {
    let disp_name = clean_formulation_display_name(f);
    let icon_kind = formulation_icon_kind(&f.category);
    // Find first key botanical ingredient that actually has a verified dataset photo on disk!
    let mut img_url = None;
    let mut img_cap = None;
    for (idx, sci) in f.ingredient_scientific_names.iter().enumerate() {
        if let Some(url) = species_image_url(kb, Some(sci)) {
            let common_ing = f
                .ingredients
                .get(idx)
                .map(|s| {
                    if s.to_ascii_lowercase().contains(&sci.to_ascii_lowercase()) {
                        s.clone()
                    } else {
                        format!("{s} ({sci})")
                    }
                })
                .unwrap_or_else(|| sci.clone());
            img_url = Some(url);
            img_cap = Some(format!("Key ingredient: {common_ing}"));
            break;
        }
    }

    let key_ingredients: Vec<String> = f
        .ingredients
        .iter()
        .enumerate()
        .filter(|(_, name)| {
            let l = name.to_ascii_lowercase();
            !l.contains("water") && !l.contains("decoction") && !l.is_empty()
        })
        .take(5)
        .map(|(idx, name)| {
            if let Some(sci) = f.ingredient_scientific_names.get(idx) {
                if !sci.trim().is_empty() && !name.to_ascii_lowercase().contains(&sci.to_ascii_lowercase()) {
                    format!("{name} ({sci})")
                } else {
                    name.clone()
                }
            } else {
                name.clone()
            }
        })
        .collect();

    let dosage = if f.reference_dosage.trim().is_empty() {
        "Not established in verified AFI references — consult a practitioner.".into()
    } else {
        short_sentence(&f.reference_dosage, 120)
    };

    let form_type_desc = match icon_kind.as_str() {
        "arishta" => format!("{} (Fermented herbal decoction)", f.category),
        "churna" => format!("{} (Fine herbal powder)", f.category),
        "kwatha" => format!("{} (Boiled herbal decoction)", f.category),
        "taila" => format!("{} (Medicated oil)", f.category),
        "ghrita" => format!("{} (Medicated ghee)", f.category),
        _ => f.category.clone(),
    };

    FormulationVisualCard {
        formulation_id: f.formulation_id.clone(),
        formulation_name: disp_name,
        formulation_type: form_type_desc,
        image_url: img_url,
        image_caption: img_cap,
        icon_kind,
        key_ingredients,
        traditional_indications: if f.traditional_indication.trim().is_empty() {
            "See classical reference notes.".into()
        } else {
            short_sentence(&f.traditional_indication, 140)
        },
        dosage,
        precautions: short_sentence(&f.contraindications_and_precautions, 150),
        classical_reference: f.source_references.first().map(|s| short_sentence(s, 95)),
        dosage_established: f.dosage_established,
    }
}

fn build_formulation_presentation(
    input: &PresentationInput<'_>,
    intent_cat: QueryIntentCategory,
) -> Option<ResponsePresentation> {
    let mut forms = input
        .a6
        .map(|a| a.matched_formulations.clone())
        .unwrap_or_default();
    if forms.is_empty() {
        forms = input.kb.find_named_formulations(input.user_query);
    }
    if forms.is_empty() {
        return None;
    }

    let is_comp = intent_cat == QueryIntentCategory::FormulationComparison && forms.len() >= 2;
    let cards: Vec<FormulationVisualCard> = forms
        .iter()
        .take(if is_comp { 3 } else { 1 })
        .map(|f| build_formulation_card(f, input.kb))
        .collect();

    let main_takeaway = if is_comp && cards.len() >= 2 {
        cap_words(
            &format!(
                "{} and {} are different {} formulations with distinct uses.",
                cards[0].formulation_name, cards[1].formulation_name, forms[0].category
            ),
            15,
        )
    } else {
        let c = &cards[0];
        cap_words(
            &format!(
                "{} is a traditional {} used for {}.",
                c.formulation_name,
                forms[0].category,
                short_sentence(&c.traditional_indications, 45)
            ),
            15,
        )
    };

    let flowchart = if is_comp {
        Some(FlowchartDiagram {
            title: "Formulation Selection".into(),
            nodes: vec![
                FlowNode { label: "Your Goal".into(), note: Some("Digestion vs vitality".into()), tone: "neutral".into() },
                FlowNode { label: "Match Formula".into(), note: Some("Check key herbs & dose".into()), tone: "accent".into() },
                FlowNode { label: "Safety Check".into(), note: Some("Alcohol, pregnancy, meds".into()), tone: "warn".into() },
                FlowNode { label: "Practitioner".into(), note: Some("Confirm suitability".into()), tone: "ok".into() },
            ],
        })
    } else {
        None
    };

    let (fq, selectors) = if is_comp && cards.len() >= 2 {
        (
            Some(format!(
                "Are you comparing them for digestion or stress and vitality?"
            )),
            vec![
                FollowUpPrompt::new(
                    &format!("More on {}", cards[0].formulation_name),
                    &format!("Tell me detailed precautions and full ingredients of {}.", cards[0].formulation_name),
                    Some("ayurveda"),
                ),
                FollowUpPrompt::new(
                    &format!("More on {}", cards[1].formulation_name),
                    &format!("Tell me detailed precautions and full ingredients of {}.", cards[1].formulation_name),
                    Some("ayurveda"),
                ),
            ],
        )
    } else {
        (
            Some("Would you like full ingredients, preparation notes, or safety cautions?".into()),
            vec![
                FollowUpPrompt::new(
                    "Who should avoid it",
                    &format!("Who should avoid taking {}?", cards[0].formulation_name),
                    Some("alert"),
                ),
                FollowUpPrompt::new(
                    "How is it prepared",
                    &format!("How is {} traditionally prepared and taken?", cards[0].formulation_name),
                    Some("ayurveda"),
                ),
            ],
        )
    };

    let exp_bullets: Vec<String> = forms
        .iter()
        .take(3)
        .map(|f| {
            format!(
                "{}: Sources — {}. Method: {}",
                clean_formulation_display_name(f),
                f.source_references.join("; "),
                short_sentence(&f.traditional_preparation_method, 110)
            )
        })
        .collect();

    let prep_galleries: Vec<PreparationGallery> = forms
        .iter()
        .take(if is_comp { 3 } else { 2 })
        .filter_map(|f| build_formulation_preparation_gallery(f, input.kb))
        .collect();

    let expandable_sections = if exp_bullets.is_empty() && prep_galleries.is_empty() {
        Vec::new()
    } else {
        vec![ExpandableSection {
            id: "preparation_methods".into(),
            title: "Preparation Methods & Classical Sources".into(),
            badge: Some("Illustrative Reference".into()),
            default_open: query_mentions_preparation(input.user_query) || !prep_galleries.is_empty(),
            paragraphs: Vec::new(),
            bullets: exp_bullets,
            preparation_galleries: prep_galleries,
            sources: Vec::new(),
        }]
    };

    Some(ResponsePresentation {
        mode: if is_comp { "formulation_comparison".into() } else { "formulation_info".into() },
        layout_type: if is_comp { "formulation_comparison".into() } else { "formulation_info".into() },
        main_takeaway,
        illustration: Some("ayurveda".into()),
        first_aid_steps: Vec::new(),
        do_actions: Vec::new(),
        dont_actions: Vec::new(),
        safety_banner: None,
        formulation_cards: cards,
        plant_cards: Vec::new(),
        flowchart,
        follow_up_question: fq,
        follow_up_selectors: selectors,
        expandable_sections,
    })
}

fn pick_illustration(mode: &str, unsafe_or_emergency: bool) -> Option<String> {
    if unsafe_or_emergency || mode == "emergency" {
        return Some("alert".into());
    }
    match mode {
        "skin_assessment" => Some("skin".into()),
        "plant_profile" | "multi_plant" => Some("herb".into()),
        "symptom_guide" => Some("triage".into()),
        "plant_skin_check" | "ayurvedic_concept" => Some("ayurveda".into()),
        _ => None,
    }
}

fn build_main_takeaway(
    input: &PresentationInput<'_>,
    mode: &str,
    brief_symptom: bool,
    skin_symptom: bool,
    fever_symptom: bool,
    user_red: bool,
    unsafe_or_emergency: bool,
) -> String {
    if user_red || mode == "emergency" {
        let skin_id = input
            .a4
            .and_then(|r| r.skin_analysis.as_ref())
            .and_then(|sa| sa.top_condition_id.as_deref());
        let raw = if skin_id == Some("COND_DRUG_RASH") {
            "See a doctor urgently; this may be a medication reaction."
        } else if unsafe_or_emergency {
            "Get prompt medical care and skip herbal or home remedies."
        } else {
            "Seek urgent medical care for these severe warning symptoms."
        };
        return cap_words(raw, 15);
    }

    match mode {
        "symptom_guide" => {
            if fever_symptom {
                cap_words(
                    "Rest, stay hydrated, and track your temperature and warning signs.",
                    15,
                )
            } else if brief_symptom && skin_symptom {
                cap_words(
                    "Keep the area clean and dry, and share one detail below.",
                    15,
                )
            } else if brief_symptom {
                cap_words(
                    "Rest and stay hydrated, and share one symptom detail below.",
                    15,
                )
            } else {
                cap_words(
                    "Use gentle care first and see a doctor if symptoms worsen.",
                    15,
                )
            }
        }
        "skin_assessment" => {
            if let Some(sa) = input.a4.and_then(|r| r.skin_analysis.as_ref()) {
                if let Some(ref pred) = sa.top_prediction {
                    return cap_words(
                        &format!(
                            "Looks most like {pred} ({:.0}%); confirm with a doctor first.",
                            sa.top_confidence * 100.0
                        ),
                        15,
                    );
                }
            }
            cap_words(
                "Skin photo is unclear; share symptoms or consult a dermatologist.",
                15,
            )
        }
        "plant_profile" => {
            if let Some(a5) = input.a5 {
                if a5.is_unsupported_image {
                    return cap_words(
                        "Not a clear plant photo; upload a close leaf picture.",
                        15,
                    );
                }
                if let Some(ref sci) = a5.predicted_botanical_name {
                    let common = a5.predicted_common_name.as_deref().unwrap_or(sci);
                    return cap_words(
                        &format!("Matched {common}; check safety notes before any use."),
                        15,
                    );
                }
                return cap_words(
                    "Plant looks outside our catalog; check visible traits below.",
                    15,
                );
            }
            if let Some(m) = input.a6.and_then(|a| a.per_plant_mappings.first()) {
                let name = m
                    .common_name
                    .as_deref()
                    .or(m.scientific_name.as_deref())
                    .unwrap_or("This plant");
                return cap_words(
                    &format!("{name} has traditional Ayurvedic uses; check safety before use."),
                    15,
                );
            }
            cap_words(
                "Review traditional uses and check safety before trying herbs.",
                15,
            )
        }
        "multi_plant" => {
            let n = input.a5.map(|p| p.detected_plants.len()).unwrap_or(2);
            cap_words(
                &format!("Detected {n} plants; review each card and safety note below."),
                15,
            )
        }
        "plant_skin_check" => {
            if let Some(v) = input.a6.and_then(|a| a.plant_evaluation_verdict.as_ref()) {
                let status = v.suitability_status.to_ascii_lowercase();
                if status.contains("unsuit") || status.contains("unsafe") {
                    return cap_words(
                        &format!("Avoid applying {} here; see safer options below.", v.primary_plant),
                        15,
                    );
                }
                return cap_words(
                    &format!("{} has traditional support, but patch-test and confirm diagnosis first.", v.primary_plant),
                    15,
                );
            }
            cap_words(
                "Confirm the skin issue before applying any plant preparation.",
                15,
            )
        }
        "ayurvedic_concept" => cap_words(
            "Ayurvedic concepts explain balance traditionally and complement modern medical care.",
            15,
        ),
        _ => cap_words(
            "Use proven medical care alongside gentle, doctor-approved Ayurvedic habits.",
            15,
        ),
    }
}

fn build_do_dont(
    input: &PresentationInput<'_>,
    mode: &str,
    brief_symptom: bool,
    skin_symptom: bool,
    fever_symptom: bool,
    unsafe_or_emergency: bool,
) -> (Vec<String>, Vec<String>) {
    if unsafe_or_emergency || mode == "emergency" {
        let dos = vec![
            cap_words("See a doctor or urgent clinic promptly", 10),
            cap_words("Note any new medicines or triggers started recently", 10),
        ];
        let donts = vec![
            cap_words("Apply herbal pastes, oils, or home remedies", 10),
            cap_words("Stop prescribed medicines without talking to your doctor", 10),
            cap_words("Wait if breathing, swelling, or fever worsens", 10),
        ];
        return (dos, donts);
    }

    match mode {
        "symptom_guide" => {
            if fever_symptom {
                (
                    vec![
                        cap_words("Drink water, oral fluids, or warm clear broth", 10),
                        cap_words("Rest and track your temperature regularly", 10),
                        cap_words("See a doctor if fever lasts over 3 days", 10),
                    ],
                    vec![
                        cap_words("Ignore fever over 103°F (39.4°C) or severe pain", 10),
                        cap_words("Use herbal decoctions instead of urgent medical care", 10),
                    ],
                )
            } else if brief_symptom && skin_symptom {
                (
                    vec![
                        cap_words("Wash gently with plain lukewarm water", 10),
                        cap_words("Wear soft, loose cotton clothing", 10),
                        cap_words("Tell me where it is and how it feels", 10),
                    ],
                    vec![
                        cap_words("Scratch, scrub, or pop any spots", 10),
                        cap_words("Apply unverified herbs or strong scented creams", 10),
                        cap_words("Ignore blisters, fever, or fast spreading", 10),
                    ],
                )
            } else if skin_symptom {
                (
                    vec![
                        cap_words("Keep the area clean, cool, and dry", 10),
                        cap_words("Track triggers like soaps, foods, or medicines", 10),
                        cap_words("See a doctor if symptoms persist", 10),
                    ],
                    vec![
                        cap_words("Self-treat broken skin with herbal pastes", 10),
                        cap_words("Scratch or use harsh fragranced products", 10),
                    ],
                )
            } else {
                (
                    vec![
                        cap_words("Rest and drink enough plain water", 10),
                        cap_words("Note how long symptoms have lasted", 10),
                        cap_words("See a doctor if symptoms worsen", 10),
                    ],
                    vec![
                        cap_words("Ignore high fever or severe pain", 10),
                        cap_words("Mix herbal remedies with prescribed medicines", 10),
                    ],
                )
            }
        }
        "skin_assessment" => (
            vec![
                cap_words("Confirm this visual match with a dermatologist", 10),
                cap_words("Use mild fragrance-free cleanser meanwhile", 10),
            ],
            vec![
                cap_words("Treat a photo guess as a confirmed diagnosis", 10),
                cap_words("Apply raw herbs on broken or oozing skin", 10),
            ],
        ),
        "plant_profile" | "multi_plant" => {
            let has_toxic = input
                .a6
                .map(|a| !a.safety_validation.plant_toxicity_alerts.is_empty())
                .unwrap_or(false);
            if has_toxic {
                (
                    vec![
                        cap_words("Consult a qualified clinician before any use", 10),
                        cap_words("Check precautions and toxicity notes below", 10),
                    ],
                    vec![
                        cap_words("Ingest seeds, oils, or homemade extracts", 10),
                        cap_words("Apply directly to children or broken skin", 10),
                    ],
                )
            } else {
                (
                    vec![
                        cap_words("Use standardized herb preparations from verified sources", 10),
                        cap_words("Check interactions with your current medicines", 10),
                    ],
                    vec![
                        cap_words("Replace prescribed medical treatments with herbs", 10),
                        cap_words("Use during pregnancy or breastfeeding without doctor advice", 10),
                    ],
                )
            }
        }
        "plant_skin_check" => (
            vec![
                cap_words("Check suitability verdict and evidence first", 10),
                cap_words("Patch-test any safe topical herb first", 10),
            ],
            vec![
                cap_words("Apply herbs to open or blistering skin", 10),
                cap_words("Skip medical care for worsening rashes", 10),
            ],
        ),
        // General Ayurveda / concept explanations: keep uncluttered without generic hospital DO/DON'T walls
        "ayurvedic_concept" => (Vec::new(), Vec::new()),
        _ => (
            vec![
                cap_words("Work with your doctor on proven care", 10),
                cap_words("Share specific symptoms for tailored guidance", 10),
            ],
            vec![
                cap_words("Stop prescribed treatment for herbal remedies", 10),
                cap_words("Mix supplements without checking drug interactions", 10),
            ],
        ),
    }
}

fn build_safety_banner(
    input: &PresentationInput<'_>,
    mode: &str,
    brief_symptom: bool,
    skin_symptom: bool,
    fever_symptom: bool,
    user_red: bool,
    unsafe_or_emergency: bool,
) -> Option<SafetyBanner> {
    if unsafe_or_emergency || mode == "emergency" {
        let mut flags = Vec::new();
        if let Some(a4) = input.a4 {
            for rf in &a4.red_flags {
                let clean = cap_words(rf, 10);
                if !clean.is_empty() && !flags.contains(&clean) {
                    flags.push(clean);
                }
                if flags.len() >= 3 {
                    break;
                }
            }
        }
        if flags.is_empty() {
            flags.push(cap_words("Rapidly spreading rash, blisters, or oozing", 10));
            flags.push(cap_words("Fever, chills, or severe pain", 10));
            flags.push(cap_words("Swelling of face, lips, or trouble breathing", 10));
        }
        let reason = if is_high_risk_skin_class(input.a4) {
            "Pattern may require prompt medical evaluation; avoid home remedies."
        } else {
            "Reported symptoms may need prompt in-person medical care."
        };
        return Some(SafetyBanner {
            severity: "emergency".into(),
            title: "Urgent Medical Care Advised".into(),
            message: reason.into(),
            red_flags: flags,
        });
    }

    let has_toxic_plant = input
        .a6
        .map(|a6| !a6.safety_validation.plant_toxicity_alerts.is_empty())
        .unwrap_or(false)
        && (input.a5.is_some() || input.routing_mode == "botanical_query");

    if has_toxic_plant {
        let msg = input
            .a6
            .and_then(|a6| a6.safety_validation.plant_toxicity_alerts.first())
            .map(|s| short_sentence(s, 140))
            .unwrap_or_else(|| "This plant carries safety risks; avoid self-treatment.".into());
        return Some(SafetyBanner {
            severity: "emergency".into(),
            title: "Plant Toxicity Alert".into(),
            message: msg,
            red_flags: Vec::new(),
        });
    }

    if mode == "skin_assessment" || ((brief_symptom || mode == "symptom_guide") && !user_red) {
        let flags = if fever_symptom {
            vec![
                cap_words("Temperature above 103°F (39.4°C) or lasting 3+ days", 10),
                cap_words("Stiff neck, confusion, or severe headache", 10),
                cap_words("Trouble breathing, chest pain, or new rash", 10),
            ]
        } else if skin_symptom {
            vec![
                cap_words("Blisters, oozing, warmth, or fast spreading", 10),
                cap_words("Fever, chills, or strong burning pain", 10),
                cap_words("Face/lip swelling or starting after new medicine", 10),
            ]
        } else {
            vec![
                cap_words("High fever, fainting, or chest pain", 10),
                cap_words("Trouble breathing or sudden severe worsening", 10),
            ]
        };
        return Some(SafetyBanner {
            severity: "caution".into(),
            title: "Get Urgent Care If You Notice:".into(),
            message: "Seek a doctor right away if any of these appear:".into(),
            red_flags: flags,
        });
    }

    None
}

fn build_plant_cards(input: &PresentationInput<'_>) -> Vec<PlantVisualCard> {
    let mut cards = Vec::new();

    if let Some(a5) = input.a5 {
        if a5.detected_plants.len() >= 2 {
            for dp in a5.detected_plants.iter().take(4) {
                let mapping = input
                    .a6
                    .and_then(|a6| a6.per_plant_mappings.iter().find(|m| m.plant_index == dp.plant_index));
                let sci = dp.predicted_botanical_name.clone();
                let common = mapping
                    .and_then(|m| m.common_name.clone())
                    .or_else(|| dp.predicted_common_name.clone())
                    .unwrap_or_else(|| sci.clone().unwrap_or_else(|| "Uncertain Plant".into()));
                let conf_lbl = dp
                    .confidence_score
                    .map(|c| format!("{:.0}% match", c * 100.0))
                    .or_else(|| Some("Uncertain".into()));
                let summary_raw = mapping
                    .map(|m| m.traditional_uses.as_str())
                    .or(dp.medicinal_uses.as_deref())
                    .unwrap_or("Needs a clearer close-up photo to confirm.");
                cards.push(PlantVisualCard {
                    plant_index: dp.plant_index,
                    common_name: common.clone(),
                    scientific_name: sci.clone(),
                    badge: conf_lbl,
                    badge_tone: if dp.is_uncertain || dp.predicted_botanical_name.is_none() {
                        "warn".into()
                    } else {
                        "ok".into()
                    },
                    image_url: species_image_url(input.kb, sci.as_deref()),
                    image_alt: format!("{common} leaf"),
                    summary_line: cap_words(summary_raw, 12),
                    is_uncertain: dp.is_uncertain || dp.predicted_botanical_name.is_none(),
                });
            }
            return cards;
        }

        if !a5.is_unsupported_image {
            let sci = a5.predicted_botanical_name.clone();
            let primary_map = input
                .a6
                .and_then(|a6| a6.per_plant_mappings.iter().find(|m| m.is_primary_plant))
                .or_else(|| input.a6.and_then(|a6| a6.per_plant_mappings.first()));
            let ow = input.rag.and_then(|r| r.plant_profiles.first());
            let common = a5
                .predicted_common_name
                .clone()
                .or_else(|| primary_map.and_then(|m| m.common_name.clone()))
                .or_else(|| ow.and_then(|p| p.common_names.first().cloned()))
                .unwrap_or_else(|| sci.clone().unwrap_or_else(|| "Unconfirmed Plant".into()));
            let summary_raw = primary_map
                .map(|m| m.traditional_uses.as_str())
                .or_else(|| ow.map(|p| p.traditional_uses.as_str()))
                .unwrap_or("Open Ayurvedic details below for uses and precautions.");
            let conf_lbl = a5
                .confidence_score
                .map(|c| format!("{:.0}% match", c * 100.0))
                .or_else(|| a5.ood_assessment.as_ref().map(|_| "Open-World ID".into()));
            cards.push(PlantVisualCard {
                plant_index: 1,
                common_name: common.clone(),
                scientific_name: sci.clone(),
                badge: conf_lbl,
                badge_tone: if a5.is_uncertain { "warn".into() } else { "ok".into() },
                image_url: species_image_url(input.kb, sci.as_deref()),
                image_alt: format!("{common} leaf"),
                summary_line: cap_words(summary_raw, 12),
                is_uncertain: a5.is_uncertain,
            });
            return cards;
        }
    }

    if let Some(a6) = input.a6 {
        for (idx, m) in a6.per_plant_mappings.iter().take(2).enumerate() {
            let sci = m.scientific_name.clone();
            let common = m
                .common_name
                .clone()
                .unwrap_or_else(|| sci.clone().unwrap_or_else(|| "Medicinal Plant".into()));
            cards.push(PlantVisualCard {
                plant_index: idx + 1,
                common_name: common.clone(),
                scientific_name: sci.clone(),
                badge: m.ayurvedic_name.clone().or_else(|| Some("Ayurvedic herb".into())),
                badge_tone: "info".into(),
                image_url: species_image_url(input.kb, sci.as_deref()),
                image_alt: format!("{common} leaf"),
                summary_line: cap_words(&m.traditional_uses, 12),
                is_uncertain: m.is_uncertain,
            });
        }
    }

    cards
}

fn build_minimal_flowchart(
    input: &PresentationInput<'_>,
    mode: &str,
    unsafe_or_emergency: bool,
) -> Option<FlowchartDiagram> {
    if mode != "plant_skin_check" || unsafe_or_emergency {
        return None;
    }
    let plant_lbl = input
        .a5
        .and_then(|p| p.predicted_common_name.as_deref().or(p.predicted_botanical_name.as_deref()))
        .unwrap_or("Uploaded Plant");
    let skin_lbl = input
        .a4
        .and_then(|r| r.skin_analysis.as_ref())
        .and_then(|s| s.top_prediction.as_deref())
        .unwrap_or("Skin Check");
    let verdict_lbl = input
        .a6
        .and_then(|a| a.plant_evaluation_verdict.as_ref())
        .map(|v| cap_words(&v.suitability_status, 4))
        .unwrap_or_else(|| "Safety Check".into());
    let v_tone = if verdict_lbl.to_ascii_lowercase().contains("unsuit")
        || verdict_lbl.to_ascii_lowercase().contains("unsafe")
    {
        "warn"
    } else {
        "ok"
    };
    Some(FlowchartDiagram {
        title: "Compatibility Flow".into(),
        nodes: vec![
            FlowNode {
                label: cap_words(plant_lbl, 3),
                note: Some("BioCLIP 2.5".into()),
                tone: "accent".into(),
            },
            FlowNode {
                label: cap_words(skin_lbl, 3),
                note: Some("DenseNet201".into()),
                tone: "neutral".into(),
            },
            FlowNode {
                label: verdict_lbl,
                note: Some("Safety & Evidence".into()),
                tone: v_tone.into(),
            },
        ],
    })
}

fn build_single_followup(
    input: &PresentationInput<'_>,
    mode: &str,
    brief_symptom: bool,
    skin_symptom: bool,
    fever_symptom: bool,
    unsafe_or_emergency: bool,
) -> (Option<String>, Vec<FollowUpPrompt>) {
    if unsafe_or_emergency || mode == "emergency" {
        return (
            Some("Did this start soon after a new medicine or trigger?".into()),
            vec![
                FollowUpPrompt::new(
                    "Started after new medicine",
                    "Yes, it started after I began a new medicine.",
                    Some("alert"),
                ),
                FollowUpPrompt::new(
                    "Spreading fast or fever",
                    "It is spreading fast and I have fever or pain.",
                    Some("alert"),
                ),
                FollowUpPrompt::new(
                    "No severe signs",
                    "No fever or swelling, just mild discomfort.",
                    Some("triage"),
                ),
            ],
        );
    }

    match mode {
        "symptom_guide" => {
            if fever_symptom {
                (
                    Some("How high is your fever and how long has it lasted?".into()),
                    vec![
                        FollowUpPrompt::new(
                            "Mild (<101°F), 1 day",
                            "My fever is mild under 101°F and started today.",
                            Some("triage"),
                        ),
                        FollowUpPrompt::new(
                            "High (>102°F) or 3+ days",
                            "My fever is high or has lasted more than 3 days.",
                            Some("alert"),
                        ),
                        FollowUpPrompt::new(
                            "With cough or body ache",
                            "I also have a cough and body aches.",
                            Some("triage"),
                        ),
                    ],
                )
            } else if brief_symptom && skin_symptom {
                (
                    Some("What does the rash look or feel like right now?".into()),
                    vec![
                        FollowUpPrompt::new(
                            "Itchy, red & dry",
                            "My rash is itchy, red, and dry on intact skin.",
                            Some("skin"),
                        ),
                        FollowUpPrompt::new(
                            "Blisters or painful",
                            "My rash has blisters and feels painful or burning.",
                            Some("alert"),
                        ),
                        FollowUpPrompt::new(
                            "New soap or medicine",
                            "It started after using a new soap, cream, or medicine.",
                            Some("triage"),
                        ),
                        FollowUpPrompt::new(
                            "Mild & fading",
                            "It is mild, not spreading, and not painful.",
                            Some("triage"),
                        ),
                    ],
                )
            } else {
                (
                    Some("How long have you had these symptoms?".into()),
                    vec![
                        FollowUpPrompt::new(
                            "Started today",
                            "These symptoms just started within the last day.",
                            Some("triage"),
                        ),
                        FollowUpPrompt::new(
                            "Several days or weeks",
                            "This has lasted several days or weeks.",
                            Some("triage"),
                        ),
                    ],
                )
            }
        }
        "skin_assessment" => {
            let q = input
                .a4
                .and_then(|r| r.skin_analysis.as_ref())
                .and_then(|sa| sa.clarifying_symptom_questions.first())
                .cloned()
                .unwrap_or_else(|| "Does the spot itch, hurt, or feel warm?".into());
            (
                Some(short_sentence(&q, 90)),
                vec![
                    FollowUpPrompt::new("Itchy & dry", "It is mainly itchy and dry.", Some("skin")),
                    FollowUpPrompt::new("Painful or oozing", "It feels painful, warm, or oozing.", Some("alert")),
                ],
            )
        }
        "plant_profile" | "multi_plant" => (
            Some("Would you like safe preparation steps or precautions next?".into()),
            vec![
                FollowUpPrompt::new(
                    "Traditional preparation",
                    "How is this herb traditionally prepared and used?",
                    Some("herb"),
                ),
                FollowUpPrompt::new(
                    "Side effects & precautions",
                    "What side effects or medication interactions apply?",
                    Some("alert"),
                ),
            ],
        ),
        "plant_skin_check" => (
            Some("Do you want safer Ayurvedic options for this condition?".into()),
            vec![
                FollowUpPrompt::new(
                    "Safer plant options",
                    "Which plants have better safety support for this skin condition?",
                    Some("herb"),
                ),
                FollowUpPrompt::new(
                    "How to patch-test",
                    "How do I patch-test a topical herb safely?",
                    Some("triage"),
                ),
            ],
        ),
        "ayurvedic_concept" => (
            Some("Would you like classical types or gentle supportive care next?".into()),
            vec![
                FollowUpPrompt::new(
                    "Classical types",
                    "What are the main classical subtypes or stages in Ayurveda?",
                    Some("ayurveda"),
                ),
                FollowUpPrompt::new(
                    "When to see a doctor",
                    "When does this condition require modern medical care?",
                    Some("alert"),
                ),
            ],
        ),
        _ => (
            Some("Would you like Ayurvedic diet habits or precautions next?".into()),
            vec![
                FollowUpPrompt::new(
                    "Diet & daily habits",
                    "What simple diet and daily habits support this in Ayurveda?",
                    Some("ayurveda"),
                ),
                FollowUpPrompt::new(
                    "Precautions & interactions",
                    "What precautions or drug interactions matter here?",
                    Some("alert"),
                ),
            ],
        ),
    }
}

fn build_expandable_sections(
    input: &PresentationInput<'_>,
    mode: &str,
    brief_symptom: bool,
    unsafe_or_emergency: bool,
) -> Vec<ExpandableSection> {
    let mut sections = Vec::new();

    if !unsafe_or_emergency && !brief_symptom && !matches!(mode, "symptom_guide") {
        let mut paras = Vec::new();
        let mut bullets = Vec::new();

        if let Some(a6) = input.a6 {
            for c in a6.ayurvedic_concepts.iter().take(2) {
                paras.push(format!(
                    "{}: {}",
                    c.clinical_name,
                    short_sentence(&c.ayurvedic_concept, 180)
                ));
                bullets.push(format!(
                    "Traditional balance view (educational): {}",
                    short_sentence(&c.traditional_dosha_lens, 140)
                ));
            }
            for m in a6.per_plant_mappings.iter().take(3) {
                let name = m
                    .common_name
                    .as_deref()
                    .or(m.scientific_name.as_deref())
                    .unwrap_or("Plant");
                let ayur = m
                    .ayurvedic_name
                    .as_deref()
                    .map(|a| format!(" (Ayurvedic: {a})"))
                    .unwrap_or_default();
                let prep = m
                    .preparation_methods
                    .as_deref()
                    .map(|p| format!(" Prep: {}.", short_sentence(p, 80)))
                    .unwrap_or_default();
                bullets.push(format!(
                    "{name}{ayur}: {}.{prep} Avoid if: {}.",
                    short_sentence(&m.traditional_uses, 100),
                    short_sentence(&m.contraindications, 90)
                ));
            }
            for f in a6.matched_formulations.iter().take(2) {
                bullets.push(format!(
                    "Formulation — {} ({}): {}. Caution: {}",
                    clean_formulation_display_name(f),
                    f.category,
                    short_sentence(&f.traditional_indication, 80),
                    short_sentence(&f.contraindications_and_precautions, 80)
                ));
            }
        }

        if let Some(rag) = input.rag {
            for ch in rag
                .ranked_chunks
                .iter()
                .filter(|c| c.chunk_id.starts_with("aurvedha_db_trt_"))
                .take(2)
            {
                let item = format!("{}: {}", ch.title, short_sentence(&ch.content, 130));
                if !bullets.contains(&item) {
                    bullets.push(item);
                }
            }
        }

        if !paras.is_empty() || !bullets.is_empty() {
            sections.push(ExpandableSection {
                id: "ayurveda_details".into(),
                title: "Ayurvedic Info, Uses & Precautions".into(),
                badge: Some("Optional details".into()),
                default_open: false,
                paragraphs: paras,
                bullets,
                preparation_galleries: Vec::new(),
                sources: Vec::new(),
            });
        }

        let prep_galleries = collect_preparation_galleries(input, mode);
        if !prep_galleries.is_empty() {
            let prep_notes: Vec<String> = prep_galleries
                .iter()
                .map(|g| format!("{}: {}", g.entity_name, g.preparation_summary))
                .collect();
            sections.push(ExpandableSection {
                id: "preparation_methods".into(),
                title: "Preparation Methods".into(),
                badge: Some("Illustrative Reference".into()),
                default_open: query_mentions_preparation(input.user_query)
                    || matches!(mode, "plant_profile" | "multi_plant" | "plant_skin_check"),
                paragraphs: vec![
                    "Visual images below show illustrative Ayurvedic preparation stages only. They do not imply clinical proof, sterility, or personal medical suitability."
                        .into(),
                ],
                bullets: prep_notes,
                preparation_galleries: prep_galleries,
                sources: Vec::new(),
            });
        }
    }

    let mut tech_bullets = Vec::new();
    if let Some(a5) = input.a5 {
        if !a5.candidate_plants.is_empty() {
            let cands: Vec<String> = a5
                .candidate_plants
                .iter()
                .take(3)
                .map(|c| format!("{} ({:.1}%)", c.botanical_name, c.confidence * 100.0))
                .collect();
            tech_bullets.push(format!("BioCLIP 2.5 top matches: {}", cands.join(" · ")));
        }
    }
    if let Some(a4) = input.a4 {
        if let Some(ref sa) = a4.skin_analysis {
            if !sa.differential_predictions.is_empty() {
                let diffs: Vec<String> = sa
                    .differential_predictions
                    .iter()
                    .take(3)
                    .map(|d| format!("{} ({:.1}%)", d.condition_name, d.confidence * 100.0))
                    .collect();
                tech_bullets.push(format!("DenseNet201 visual scores: {}", diffs.join(" · ")));
            }
        }
    }
    let clean_sources: Vec<SourceLink> = input
        .sources
        .iter()
        .filter(|s| s.url.is_some())
        .take(4)
        .cloned()
        .collect();
    if !tech_bullets.is_empty() || !clean_sources.is_empty() {
        sections.push(ExpandableSection {
            id: "evidence_sources".into(),
            title: "Model Details & Research Sources".into(),
            badge: if clean_sources.is_empty() {
                Some("Technical".into())
            } else {
                Some(format!("{} sources", clean_sources.len()))
            },
            default_open: false,
            paragraphs: Vec::new(),
            bullets: tech_bullets,
            preparation_galleries: Vec::new(),
            sources: clean_sources,
        });
    }

    sections
}

const PREP_REFERENCE_NOTICE: &str =
    "Illustrative preparation reference only — visual stages do not establish clinical efficacy or personal safety.";

const PREP_TOPICAL_BROKEN_SKIN_WARNING: &str =
    "Do NOT apply preparations onto broken, infected, oozing, blistering, or severely inflamed skin; perform a 24-hour intact-skin patch test and review contraindications before use.";

fn query_mentions_preparation(query: &str) -> bool {
    let low = query.to_ascii_lowercase();
    [
        "prepare",
        "preparation",
        "how to make",
        "how is it made",
        "how is it prepared",
        "steps",
        "swarasa",
        "kwatha",
        "lepa",
        "churna",
        "taila",
        "ghrita",
        "decoction",
        "paste",
        "gel",
        "recipe",
    ]
    .iter()
    .any(|kw| low.contains(kw))
}

fn infer_preparation_method_kind(category_or_method: &str) -> &'static str {
    let low = category_or_method.to_ascii_lowercase();
    if low.contains("lepa") || low.contains("paste") || low.contains("poultice") {
        "lepa"
    } else if low.contains("swarasa") || low.contains("inner gel") || low.contains("mucilage") || low.contains("juice") {
        "swarasa"
    } else if low.contains("kwatha") || low.contains("kashaya") || low.contains("decoction") {
        "kwatha"
    } else if low.contains("churna") || low.contains("curna") || low.contains("powder") {
        "churna"
    } else if low.contains("taila") || low.contains("oil") {
        "taila"
    } else if low.contains("ghrita") || low.contains("ghrta") || low.contains("ghee") {
        "ghrita"
    } else if low.contains("arishta") || low.contains("arista") || low.contains("asava") {
        "arishta"
    } else {
        "kwatha"
    }
}

fn aloe_swarasa_steps(kb: &KnowledgeBase, label: &str) -> Vec<PreparationStepImage> {
    let raw_url = species_image_url(kb, Some("Aloe vera"))
        .unwrap_or_else(|| "/static/assets/preparations/raw_herb_fallback.svg".into());
    vec![
        PreparationStepImage {
            step_number: 1,
            stage: "Raw Ingredients".into(),
            image_url: raw_url,
            fallback_image_url: "/static/assets/preparations/raw_herb_fallback.svg".into(),
            alt: format!("Fresh Aloe vera (Kumari) leaves for {label}"),
            caption: format!("1. Fresh Aloe vera (Kumari) leaf — raw botanical ingredient for {label}."),
        },
        PreparationStepImage {
            step_number: 2,
            stage: "Preparation Process".into(),
            image_url: "/static/assets/preparations/aloe_step2_cut.jpg".into(),
            fallback_image_url: "/static/assets/preparations/swarasa_process.svg".into(),
            alt: "Washed and sectioned fresh Aloe vera leaf on clean surface".into(),
            caption: "2. Washed and cleanly cut Aloe vera leaf sections ready to drain yellow sap.".into(),
        },
        PreparationStepImage {
            step_number: 3,
            stage: "Preparation Process".into(),
            image_url: "/static/assets/preparations/aloe_step3_latex_gel.jpg".into(),
            fallback_image_url: "/static/assets/preparations/swarasa_process.svg".into(),
            alt: "Draining yellow Aloe latex and extracting transparent inner gel".into(),
            caption: "3. Removal of irritating yellow latex (aloin rind sap) and scooping the transparent inner gel.".into(),
        },
        PreparationStepImage {
            step_number: 4,
            stage: "Final Product".into(),
            image_url: "/static/assets/preparations/aloe_step4_bowl.svg".into(),
            fallback_image_url: "/static/assets/preparations/swarasa_final.svg".into(),
            alt: "Extracted transparent Aloe vera inner gel in a clean glass bowl".into(),
            caption: "4. Final extracted clear Aloe vera inner gel (Kumari Swarasa) in a clean glass bowl.".into(),
        },
    ]
}

fn neem_kwatha_steps(kb: &KnowledgeBase, label: &str) -> Vec<PreparationStepImage> {
    let raw_url = species_image_url(kb, Some("Azadirachta indica"))
        .unwrap_or_else(|| "/static/assets/preparations/raw_herb_fallback.svg".into());
    vec![
        PreparationStepImage {
            step_number: 1,
            stage: "Raw Ingredients".into(),
            image_url: raw_url,
            fallback_image_url: "/static/assets/preparations/raw_herb_fallback.svg".into(),
            alt: format!("Fresh Azadirachta indica (Neem) leaves for {label}"),
            caption: format!("1. Fresh Azadirachta indica (Neem) leaves — raw botanical ingredient for {label}."),
        },
        PreparationStepImage {
            step_number: 2,
            stage: "Preparation Process".into(),
            image_url: "/static/assets/preparations/neem_step2_prep.jpg".into(),
            fallback_image_url: "/static/assets/preparations/kwatha_process.svg".into(),
            alt: "Measured clean Neem leaves prepared with water for decoction".into(),
            caption: "2. Cleaned Neem leaves measured with purified water before gentle boiling.".into(),
        },
        PreparationStepImage {
            step_number: 3,
            stage: "Preparation Process".into(),
            image_url: "/static/assets/preparations/neem_step3_vessel.svg".into(),
            fallback_image_url: "/static/assets/preparations/kwatha_process.svg".into(),
            alt: "Neem leaves simmering in water inside a clean decoction vessel".into(),
            caption: "3. Decoction simmering gently in an uncovered clean vessel per classical Kwatha rules.".into(),
        },
        PreparationStepImage {
            step_number: 4,
            stage: "Final Product".into(),
            image_url: "/static/assets/preparations/neem_step4_decoction.svg".into(),
            fallback_image_url: "/static/assets/preparations/kwatha_final.svg".into(),
            alt: "Final strained Neem leaf decoction (Nimbadi Kwatha)".into(),
            caption: "4. Final strained Nimbadi Kwatha (Neem leaf decoction) cooled to lukewarm before safe use.".into(),
        },
    ]
}

fn raktachandana_lepa_steps(kb: &KnowledgeBase, label: &str) -> Vec<PreparationStepImage> {
    let sci_fallback = species_image_url(kb, Some("Pterocarpus santalinus"))
        .unwrap_or_else(|| "/static/assets/preparations/raw_herb_fallback.svg".into());
    vec![
        PreparationStepImage {
            step_number: 1,
            stage: "Raw Ingredients".into(),
            image_url: "/static/assets/preparations/sandal_step1_heartwood.jpg".into(),
            fallback_image_url: sci_fallback,
            alt: format!("Pterocarpus santalinus (Red Sandalwood) heartwood and fine crimson powder for {label}"),
            caption: format!("1. Genuine Red Sandalwood (Pterocarpus santalinus) heartwood and fine crimson powder for {label}."),
        },
        PreparationStepImage {
            step_number: 2,
            stage: "Preparation Process".into(),
            image_url: "/static/assets/preparations/sandal_step2_mix.jpg".into(),
            fallback_image_url: "/static/assets/preparations/lepa_process.svg".into(),
            alt: "Red Sandalwood powder being mixed with clean water in porcelain mortar".into(),
            caption: "2. Fine Red Sandalwood powder being blended gradually with purified clean water.".into(),
        },
        PreparationStepImage {
            step_number: 3,
            stage: "Preparation Process".into(),
            image_url: "/static/assets/preparations/sandal_step3_paste.jpg".into(),
            fallback_image_url: "/static/assets/preparations/lepa_process.svg".into(),
            alt: "Pestle smoothing Red Sandalwood paste in mortar".into(),
            caption: "3. Grinding and stirring until a smooth, lump-free cooling Lepa paste forms.".into(),
        },
        PreparationStepImage {
            step_number: 4,
            stage: "Final Product".into(),
            image_url: "/static/assets/preparations/sandal_step4_bowl.jpg".into(),
            fallback_image_url: "/static/assets/preparations/lepa_final.svg".into(),
            alt: "Final smooth Raktachandana Lepa paste in a small ceramic bowl".into(),
            caption: "4. Final prepared Raktachandana Lepa paste in a small bowl (intact skin only; patch-test first).".into(),
        },
    ]
}

fn generic_preparation_steps(
    entity_name: &str,
    scientific_name: Option<&str>,
    part_used_hint: Option<&str>,
    method_kind: &str,
    kb: &KnowledgeBase,
) -> Vec<PreparationStepImage> {
    let raw_url = species_image_url(kb, scientific_name)
        .unwrap_or_else(|| "/static/assets/preparations/raw_herb_fallback.svg".into());
    let sci_note = scientific_name
        .map(|s| format!(" ({s})"))
        .unwrap_or_default();
    let part_note = part_used_hint
        .filter(|s| !s.trim().is_empty())
        .map(|s| format!(" [{s}]"))
        .unwrap_or_default();

    let (step2_url, step2_fb, step2_cap, step3_url, step3_fb, step3_cap) = match method_kind {
        "churna" => (
            "/static/assets/preparations/churna_process.jpg",
            "/static/assets/preparations/lepa_process.svg",
            format!("2. Shade-dried botanicals for {entity_name} pulverized in mortar and fine-sieved."),
            "/static/assets/preparations/churna_final.jpg",
            "/static/assets/preparations/churna_process.jpg",
            format!("3. Final homogeneous herbal Churna powder of {entity_name} stored cleanly."),
        ),
        "lepa" => (
            "/static/assets/preparations/lepa_process.svg",
            "/static/assets/preparations/lepa_process.svg",
            format!("2. Fine botanical powder of {entity_name} mixed with clean aqueous base into a paste."),
            "/static/assets/preparations/lepa_final.svg",
            "/static/assets/preparations/lepa_final.svg",
            format!("3. Final smooth {entity_name} paste in a clean bowl (for intact, non-broken skin only)."),
        ),
        "swarasa" => (
            "/static/assets/preparations/swarasa_process.svg",
            "/static/assets/preparations/swarasa_process.svg",
            format!("2. Cleaned fresh botanical material of {entity_name} crushed and strained through clean cloth."),
            "/static/assets/preparations/swarasa_final.svg",
            "/static/assets/preparations/swarasa_final.svg",
            format!("3. Final strained fresh {entity_name} Swarasa prepared right before guidance-based use."),
        ),
        "taila" => (
            "/static/assets/preparations/taila_process.svg",
            "/static/assets/preparations/taila_process.svg",
            format!("2. Slow Ayurvedic Taila Paka simmering of {entity_name} herb paste, oil, and decoction."),
            "/static/assets/preparations/taila_final.svg",
            "/static/assets/preparations/taila_final.svg",
            format!("3. Final moisture-free strained {entity_name} medicated Taila in an amber vessel."),
        ),
        "ghrita" => (
            "/static/assets/preparations/taila_process.svg",
            "/static/assets/preparations/taila_process.svg",
            format!("2. Controlled Ghrita Paka lipid infusion of {entity_name} herbs with clarified butter."),
            "/static/assets/preparations/ghrita_final.svg",
            "/static/assets/preparations/ghrita_final.svg",
            format!("3. Final clarified {entity_name} medicated Ghrita in a clean glass jar."),
        ),
        "arishta" => (
            "/static/assets/preparations/kwatha_process.svg",
            "/static/assets/preparations/kwatha_process.svg",
            format!("2. Boiled herbal Kwatha base prepared prior to controlled Sandhana maturation for {entity_name}."),
            "/static/assets/preparations/arishta_final.svg",
            "/static/assets/preparations/arishta_final.svg",
            format!("3. Final filtered {entity_name} fermented formulation in a clean amber glass bottle."),
        ),
        _ => (
            "/static/assets/preparations/kwatha_process.svg",
            "/static/assets/preparations/kwatha_process.svg",
            format!("2. Coarsely prepared {entity_name} botanicals simmered in water for Kwatha reduction."),
            "/static/assets/preparations/kwatha_final.svg",
            "/static/assets/preparations/kwatha_final.svg",
            format!("3. Final strained {entity_name} decoction ready at lukewarm temperature."),
        ),
    };

    vec![
        PreparationStepImage {
            step_number: 1,
            stage: "Raw Ingredients".into(),
            image_url: raw_url,
            fallback_image_url: "/static/assets/preparations/raw_herb_fallback.svg".into(),
            alt: format!("Botanical ingredient{sci_note} for {entity_name}"),
            caption: format!("1. Raw medicinal ingredient for {entity_name}{sci_note}{part_note}."),
        },
        PreparationStepImage {
            step_number: 2,
            stage: "Preparation Process".into(),
            image_url: step2_url.into(),
            fallback_image_url: step2_fb.into(),
            alt: format!("{entity_name} preparation step"),
            caption: step2_cap,
        },
        PreparationStepImage {
            step_number: 3,
            stage: "Final Product".into(),
            image_url: step3_url.into(),
            fallback_image_url: step3_fb.into(),
            alt: format!("Final prepared {entity_name}"),
            caption: step3_cap,
        },
    ]
}

fn build_formulation_preparation_gallery(
    f: &FormulationRecord,
    kb: &KnowledgeBase,
) -> Option<PreparationGallery> {
    let disp_name = clean_formulation_display_name(f);
    let fid = f.formulation_id.to_ascii_uppercase();
    let name_low = disp_name.to_ascii_lowercase();
    let method_kind = infer_preparation_method_kind(&format!("{} {}", f.category, f.traditional_preparation_method));

    let primary_sci = f
        .ingredient_scientific_names
        .iter()
        .find(|s| species_image_url(kb, Some(s)).is_some())
        .or_else(|| f.ingredient_scientific_names.first())
        .cloned();
    let parts_hint = (!f.plant_parts_used.is_empty()).then(|| f.plant_parts_used.join(", "));

    let steps = if fid == "FORM_KUMARI_SWARASA" || name_low.contains("kumari") || primary_sci.as_deref() == Some("Aloe vera") {
        aloe_swarasa_steps(kb, &disp_name)
    } else if fid == "FORM_NIMBADI_KWATHA" || (name_low.contains("nimbadi") && method_kind == "kwatha") {
        neem_kwatha_steps(kb, &disp_name)
    } else if fid == "FORM_RAKTACHANDANA_LEPA" || (name_low.contains("raktachandana") && method_kind == "lepa") {
        raktachandana_lepa_steps(kb, &disp_name)
    } else {
        generic_preparation_steps(
            &disp_name,
            primary_sci.as_deref(),
            parts_hint.as_deref(),
            method_kind,
            kb,
        )
    };

    let topical = f.administration_route.to_ascii_lowercase().contains("external")
        || matches!(method_kind, "lepa" | "swarasa" | "taila");
    let caution_txt = if f.contraindications_and_precautions.trim().is_empty() {
        topical.then(|| PREP_TOPICAL_BROKEN_SKIN_WARNING.to_string())
    } else if topical && !f.contraindications_and_precautions.to_ascii_lowercase().contains("broken") {
        Some(format!(
            "{} {}",
            short_sentence(&f.contraindications_and_precautions, 150),
            PREP_TOPICAL_BROKEN_SKIN_WARNING
        ))
    } else {
        Some(short_sentence(&f.contraindications_and_precautions, 180))
    };

    Some(PreparationGallery {
        entity_name: disp_name,
        scientific_name: primary_sci,
        formulation_type: f.category.clone(),
        preparation_summary: short_sentence(&f.traditional_preparation_method, 220),
        reference_notice: PREP_REFERENCE_NOTICE.into(),
        safety_caution: caution_txt,
        is_broken_skin_contraindicated: topical,
        steps,
    })
}

fn build_plant_preparation_gallery(
    m: &crate::agents::a6::PerPlantMappingEntry,
    kb: &KnowledgeBase,
) -> Option<PreparationGallery> {
    let prep = m.preparation_methods.as_deref()?.trim();
    if prep.is_empty() || prep.starts_with("Unknown /") {
        return None;
    }
    let sci = m.scientific_name.as_deref();
    let display = m
        .common_name
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .or(sci)
        .unwrap_or("Medicinal Plant")
        .to_string();
    let sci_low = sci.unwrap_or("").to_ascii_lowercase();
    let disp_low = display.to_ascii_lowercase();
    let method_kind = infer_preparation_method_kind(prep);

    let steps = if sci_low.contains("aloe vera") || sci_low.contains("aloe barbadensis") || disp_low.contains("aloe") {
        aloe_swarasa_steps(kb, &display)
    } else if sci_low.contains("azadirachta indica") || disp_low.contains("neem") {
        if method_kind == "lepa" {
            generic_preparation_steps(
                &display,
                sci,
                (!m.plant_parts_used.is_empty()).then(|| m.plant_parts_used.join(", ")).as_deref(),
                "lepa",
                kb,
            )
        } else {
            neem_kwatha_steps(kb, &display)
        }
    } else if sci_low.contains("pterocarpus santalinus") || disp_low.contains("red sandal") || disp_low.contains("raktachandana") {
        raktachandana_lepa_steps(kb, &display)
    } else {
        generic_preparation_steps(
            &display,
            sci,
            (!m.plant_parts_used.is_empty()).then(|| m.plant_parts_used.join(", ")).as_deref(),
            method_kind,
            kb,
        )
    };

    let route_low = m.administration_route.as_deref().unwrap_or("").to_ascii_lowercase();
    let topical = route_low.contains("external") || route_low.contains("topical") || matches!(method_kind, "lepa" | "taila" | "swarasa");
    let caution_txt = if m.contraindications.trim().is_empty() || m.contraindications.starts_with("Unknown /") {
        Some(PREP_TOPICAL_BROKEN_SKIN_WARNING.to_string())
    } else if topical {
        Some(format!(
            "{} {}",
            short_sentence(&m.contraindications, 140),
            PREP_TOPICAL_BROKEN_SKIN_WARNING
        ))
    } else {
        Some(short_sentence(&m.contraindications, 170))
    };

    Some(PreparationGallery {
        entity_name: display,
        scientific_name: m.scientific_name.clone(),
        formulation_type: match method_kind {
            "swarasa" => "Swarasa / Fresh Extract".into(),
            "kwatha" => "Kwatha / Decoction".into(),
            "lepa" => "Lepa / External Paste".into(),
            "churna" => "Churna / Powder".into(),
            "taila" => "Taila / Medicated Oil".into(),
            "ghrita" => "Ghrita / Medicated Ghee".into(),
            _ => "Traditional Reference".into(),
        },
        preparation_summary: short_sentence(prep, 220),
        reference_notice: PREP_REFERENCE_NOTICE.into(),
        safety_caution: caution_txt,
        is_broken_skin_contraindicated: topical,
        steps,
    })
}

fn collect_preparation_galleries(input: &PresentationInput<'_>, mode: &str) -> Vec<PreparationGallery> {
    let mut galleries = Vec::new();
    let mut seen_names: Vec<String> = Vec::new();
    let Some(a6) = input.a6 else {
        return galleries;
    };

    // Prioritize explicitly matched formulations if the query is formulation/preparation-focused
    // or if no plant-specific 4-step override already covers the same herb.
    for m in a6.per_plant_mappings.iter().take(if mode == "multi_plant" { 3 } else { 2 }) {
        if m.is_uncertain && a6.matched_formulations.is_empty() && !query_mentions_preparation(input.user_query) {
            continue;
        }
        if let Some(g) = build_plant_preparation_gallery(m, input.kb) {
            let key = g.entity_name.to_ascii_lowercase();
            if !seen_names.contains(&key) {
                seen_names.push(key);
                galleries.push(g);
            }
        }
    }

    for f in a6.matched_formulations.iter().take(2) {
        if let Some(g) = build_formulation_preparation_gallery(f, input.kb) {
            let sci_low = g.scientific_name.as_deref().unwrap_or("").to_ascii_lowercase();
            let key = g.entity_name.to_ascii_lowercase();
            let already_has_same_single_plant = !sci_low.is_empty()
                && galleries.iter().any(|existing| {
                    existing
                        .scientific_name
                        .as_deref()
                        .unwrap_or("")
                        .eq_ignore_ascii_case(&sci_low)
                })
                && galleries.len() == 1
                && (sci_low.contains("aloe vera") || sci_low.contains("azadirachta indica") || sci_low.contains("pterocarpus santalinus"));
            if already_has_same_single_plant && !query_mentions_preparation(input.user_query) {
                continue;
            }
            if !seen_names.contains(&key) {
                seen_names.push(key);
                galleries.push(g);
            }
        }
    }

    galleries.into_iter().take(3).collect()
}
