//! General conversation-context & coreference resolution for plants, skin conditions, symptoms, and general Q&A.

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::db::{ChatMessage, SessionAnalysisContext};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum FollowUpFocus {
    #[default]
    None,
    PlantMedicinalUses,
    PlantLeaves,
    PlantPart,
    PlantGeneral,
    SkinConditionMeaning,
    SkinRedFlags,
    SkinBotanicalSupport,
    SymptomRedFlags,
    SymptomGeneral,
    GeneralDetail,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ResolvedContext {
    pub is_followup: bool,
    pub resolved_entity: Option<String>,
    pub resolved_entity_kind: Option<String>,
    pub focus: FollowUpFocus,
    pub expanded_query: String,
    pub override_routing_mode: Option<String>,
    pub target_plants: Vec<String>,
    pub target_skin_name: Option<String>,
    pub target_skin_condition_id: Option<String>,
    pub target_symptoms: Vec<String>,
}

/// Resolve anaphoric/deictic references ("it", "its leaves", "this plant", "this condition",
/// "what should I watch out for", "explain that in more detail") against stored SQLite session state.
pub fn resolve_conversation_references(
    text: &str,
    _history: &[ChatMessage],
    last_ctx: Option<&SessionAnalysisContext>,
    explicit_named_plants: &[String],
    has_new_plant_image: bool,
    has_new_skin_image: bool,
) -> ResolvedContext {
    let trimmed = text.trim();
    if trimmed.is_empty() || has_new_plant_image || has_new_skin_image {
        return ResolvedContext::default();
    }

    let Some(ctx) = last_ctx else {
        return ResolvedContext::default();
    };

    // If user explicitly named a new plant species in text, target that species instead of prior context.
    if !explicit_named_plants.is_empty() {
        return ResolvedContext::default();
    }

    let low = trimmed.to_ascii_lowercase();

    // Do not hijack self-contained greetings, identity questions, arithmetic, or standalone code queries.
    let self_contained_math =
        Regex::new(r"^\s*(?:what\s+is\s+)?[\d\s+\-*/^().=?]+$").expect("valid");
    if self_contained_math.is_match(&low)
        || low.contains("your name")
        || low.contains("who are you")
        || matches!(low.as_str(), "hi" | "hello" | "hey" | "namaste")
    {
        return ResolvedContext::default();
    }

    let standalone_code_math = Regex::new(
        r"(?i)\b(?:java|python|rust|javascript|typescript|c\+\+|c|sql|html|css|code|program|script|constructor|inheritance|polymorphism|encapsulation|interface|function|method|loop|array|prime|compiler|syntax|algorithm|equation|integral|derivative|matrix|algebra|calculus|binary|recursion)\b",
    )
    .expect("valid");
    let domain_words = Regex::new(
        r"(?i)\b(?:plant|leaf|leaves|herb|herbal|botanical|species|skin|rash|itch|condition|symptom|disease|remedy|ayurved|neem|tulsi|mango)\b",
    )
    .expect("valid");
    if standalone_code_math.is_match(&low) && !domain_words.is_match(&low) {
        return ResolvedContext::default();
    }

    let ref_re = Regex::new(
        r"(?i)\b(?:it|its|this|that|these|those|both|the\s+plant|this\s+plant|that\s+plant|the\s+plants|the\s+herb|this\s+herb|that\s+herb|this\s+species|that\s+species|this\s+flower|that\s+flower|this\s+tree|the\s+leaf|its\s+leaf|its\s+leaves|the\s+leaves|this\s+condition|that\s+condition|this\s+disease|that\s+disease|this\s+rash|that\s+rash|previous\s+image|last\s+image|first\s+image|second\s+image|third\s+image|image\s*1|image\s*2|image\s*3|plant\s+you\s+identified|condition\s+you\s+identified|earlier|previous|above|same\s+plant|what\s+did\s+we\s+find|remind\s+me|watch\s+out|red\s+flag|warning\s+sign|in\s+more\s+detail|more\s+details|explain\s+that|elaborate|tell\s+me\s+more|what\s+about|where\s+does\s+it\s+grow)\b",
    )
    .expect("valid");

    // Also detect implicit botanical follow-ups like "What part is traditionally used?" or "How is this plant prepared?"
    let implicit_plant_q_re = Regex::new(
        r"(?i)\b(?:which\s+part|what\s+part|traditionally\s+used|traditional\s+uses|medicinal\s+uses|health\s+benefits|what\s+diseases\s+can\s+i\s+use|preparation\s+method|how\s+is\s+(?:it|this\s+plant)\s+(?:prepared|used)|geographic\s+distribution|where\s+does\s+(?:it|this)\s+grow|contraindication|side\s+effect|interaction)\b",
    )
    .expect("valid");
    let implicit_skin_q_re = Regex::new(
        r"(?i)\b(?:what\s+does\s+(?:this|that|it)\s+mean|condition\s+mean|what\s+should\s+i\s+watch\s+out\s+for|is\s+(?:this|it)\s+(?:serious|dangerous|contagious)|when\s+(?:should|to)\s+see\s+a?\s*doctor|also\s+have|why\s+is\s+\w+\s+possible|what\s+precautions|precautions?\s+matter)\b",
    )
    .expect("valid");

    let has_ref = ref_re.is_match(&low)
        || implicit_plant_q_re.is_match(&low)
        || implicit_skin_q_re.is_match(&low);

    if !has_ref {
        return ResolvedContext::default();
    }

    let latest_plant = ctx
        .predicted_plant
        .clone()
        .or_else(|| ctx.matched_species.first().cloned())
        .or_else(|| {
            ctx.predicted_common_name
                .clone()
                .filter(|c| !c.starts_with("Plant outside 391-species catalog"))
        });
    let has_plant = latest_plant.is_some();
    let resolved_skin_name = ctx.skin_top_prediction.clone().or_else(|| {
        ctx.skin_identification.as_ref().and_then(|v| {
            v.get("differential_predictions")?
                .as_array()?
                .first()?
                .get("condition_name")?
                .as_str()
                .map(|s| format!("Uncertain skin pattern (top candidate: {s})"))
        })
    });
    let has_skin = resolved_skin_name.is_some() || ctx.skin_identification.is_some();
    let has_sym = !ctx.identified_symptoms.is_empty() || ctx.symptom_analysis.is_some();
    let has_general = ctx.last_general_topic.is_some() || ctx.last_assistant_answer.is_some();

    let mentions_leaf = is_leaf_query(&low);
    let mentions_part = is_part_query(&low);
    let mentions_plant_use = is_plant_use_query(&low);
    let explicit_plant_word = Regex::new(r"(?i)\b(?:plant|herb|species|botanical|leaf|leaves|flower|flowers|tree|cactus|succulent|fern|shrub|vine)\b")
        .expect("valid")
        .is_match(&low);

    let mentions_red_flags = Regex::new(
        r"(?i)\b(?:watch\s+out|red\s+flag|warning|serious|dangerous|emergency|urgent|doctor|seek\s+care|worsen|complication)\b",
    )
    .expect("valid")
        .is_match(&low);
    let mentions_skin_meaning = Regex::new(
        r"(?i)\b(?:condition\s+mean|what\s+does\s+(?:this|that|it)\s+mean|skin|rash|lesion|acne|eczema|psoriasis|contagious|serious|cause)\b",
    )
    .expect("valid")
        .is_match(&low);
    let mentions_general_detail = Regex::new(
        r"(?i)\b(?:explain\s+that|in\s+more\s+detail|more\s+details|elaborate|give\s+an?\s+example)\b",
    )
    .expect("valid")
        .is_match(&low);

    let prev_intent = ctx.previous_intent.as_deref().unwrap_or("");
    let prev_was_general = prev_intent == "general_chat" || prev_intent == "external_research";
    let prev_was_skin_or_sym = prev_intent == "symptoms_only" || prev_intent == "symptoms_followup";
    let prev_was_plant = prev_intent == "plant_only" || prev_intent == "botanical_query";

    // Gather all active plants from multi-image context + catalog matches
    let mut all_session_plants: Vec<String> = Vec::new();
    for item in &ctx.last_image_analyses {
        if item.detected_domain == "Plant" && !item.is_unsupported {
            if let Some(ref lbl) = item.label {
                if !lbl.is_empty()
                    && !all_session_plants
                        .iter()
                        .any(|p| p.eq_ignore_ascii_case(lbl))
                {
                    all_session_plants.push(lbl.clone());
                }
            }
        }
    }
    if let Some(ref sci) = latest_plant {
        if !all_session_plants
            .iter()
            .any(|p| p.eq_ignore_ascii_case(sci))
        {
            all_session_plants.insert(0, sci.clone());
        }
    }

    // Ordinal reference resolution for multi-image turns ("first image", "image 2", "second photo")
    let ordinal_idx = if low.contains("first image")
        || low.contains("image 1")
        || low.contains("1st image")
    {
        Some(1usize)
    } else if low.contains("second image") || low.contains("image 2") || low.contains("2nd image") {
        Some(2usize)
    } else if low.contains("third image") || low.contains("image 3") || low.contains("3rd image") {
        Some(3usize)
    } else {
        None
    };

    // Mixed plant + skin follow-up (or connecting Image 1 plant with Image 2 skin without re-uploading)
    let mentions_both = low.contains("both")
        || low.contains("these images")
        || low.contains("all images")
        || (has_plant
            && has_skin
            && (explicit_plant_word || mentions_plant_use)
            && (mentions_skin_meaning
                || mentions_red_flags
                || prev_intent == "combined"
                || low.contains("skin")
                || low.contains("condition")));

    if mentions_both && has_plant && has_skin {
        let skin_name = ctx.skin_top_prediction.clone().unwrap_or_default();
        let combined_label = format!("{} + {}", all_session_plants.join(", "), skin_name);
        return ResolvedContext {
            is_followup: true,
            resolved_entity: Some(combined_label.clone()),
            resolved_entity_kind: Some("mixed_plant_skin".into()),
            focus: FollowUpFocus::SkinBotanicalSupport,
            expanded_query: format!(
                "{trimmed} [resolved session context: plants={}; skin={skin_name}]",
                all_session_plants.join(", ")
            ),
            override_routing_mode: Some("symptoms_followup".into()),
            target_plants: all_session_plants,
            target_skin_name: Some(skin_name),
            target_skin_condition_id: ctx.skin_top_condition_id.clone(),
            target_symptoms: ctx.identified_symptoms.clone(),
        };
    }

    if let Some(ord) = ordinal_idx {
        if let Some(found) = ctx
            .last_image_analyses
            .iter()
            .find(|f| f.image_index == ord)
        {
            if found.detected_domain == "Plant" && !found.is_unsupported {
                if let Some(ref sci) = found.label {
                    let focus = classify_plant_question_focus(trimmed);
                    return ResolvedContext {
                        is_followup: true,
                        resolved_entity: Some(sci.clone()),
                        resolved_entity_kind: Some("plant".into()),
                        focus,
                        expanded_query: format!("{trimmed} [resolved Image {ord}: {sci}]"),
                        override_routing_mode: Some("botanical_query".into()),
                        target_plants: vec![sci.clone()],
                        target_skin_name: ctx.skin_top_prediction.clone(),
                        target_skin_condition_id: ctx.skin_top_condition_id.clone(),
                        target_symptoms: ctx.identified_symptoms.clone(),
                    };
                }
            } else if found.detected_domain == "Human skin" && !found.is_unsupported {
                let skin_name = found
                    .label
                    .clone()
                    .or_else(|| ctx.skin_top_prediction.clone())
                    .unwrap_or_else(|| "uploaded skin image".into());
                return ResolvedContext {
                    is_followup: true,
                    resolved_entity: Some(skin_name.clone()),
                    resolved_entity_kind: Some("skin".into()),
                    focus: if mentions_red_flags {
                        FollowUpFocus::SkinRedFlags
                    } else {
                        FollowUpFocus::SkinConditionMeaning
                    },
                    expanded_query: format!("{trimmed} [resolved Image {ord}: {skin_name}]"),
                    override_routing_mode: Some("symptoms_followup".into()),
                    target_plants: all_session_plants,
                    target_skin_name: Some(skin_name),
                    target_skin_condition_id: ctx.skin_top_condition_id.clone(),
                    target_symptoms: ctx.identified_symptoms.clone(),
                };
            }
        }
    }

    // 1. General follow-up ("Explain that in more detail.") when previous turn was general QA/research
    if (mentions_general_detail && prev_was_general)
        || (prev_was_general
            && has_general
            && !explicit_plant_word
            && !mentions_skin_meaning
            && !mentions_red_flags
            && !mentions_plant_use)
    {
        let topic = ctx
            .last_general_topic
            .clone()
            .unwrap_or_else(|| "previous topic".into());
        return ResolvedContext {
            is_followup: true,
            resolved_entity: Some(topic.clone()),
            resolved_entity_kind: Some("general_topic".into()),
            focus: FollowUpFocus::GeneralDetail,
            expanded_query: format!("{trimmed} (context: {topic})"),
            override_routing_mode: Some("general_chat".into()),
            ..Default::default()
        };
    }

    // 2. Botanical follow-up when plant cues match OR previous turn was plant-focused
    if has_plant
        && (mentions_leaf
            || mentions_part
            || mentions_plant_use
            || explicit_plant_word
            || (prev_was_plant && !mentions_red_flags && !mentions_skin_meaning))
    {
        let sci = latest_plant.unwrap();
        let focus = classify_plant_question_focus(trimmed);
        return ResolvedContext {
            is_followup: true,
            resolved_entity: Some(sci.clone()),
            resolved_entity_kind: Some("plant".into()),
            focus,
            expanded_query: format!("{trimmed} [resolved plant: {sci}]"),
            override_routing_mode: Some("botanical_query".into()),
            target_plants: vec![sci],
            ..Default::default()
        };
    }

    // 3. Skin / Symptom follow-up when skin/symptom cues match OR previous turn was symptoms/skin
    if (has_skin || has_sym)
        && (mentions_skin_meaning || mentions_red_flags || prev_was_skin_or_sym || !has_plant)
    {
        if has_skin && !mentions_red_flags {
            let skin_name = resolved_skin_name
                .clone()
                .unwrap_or_else(|| "uploaded skin image".into());
            let focus = if explicit_plant_word || mentions_plant_use {
                FollowUpFocus::SkinBotanicalSupport
            } else {
                FollowUpFocus::SkinConditionMeaning
            };
            return ResolvedContext {
                is_followup: true,
                resolved_entity: Some(skin_name.clone()),
                resolved_entity_kind: Some("skin".into()),
                focus,
                expanded_query: format!("{trimmed} [resolved condition: {skin_name}]"),
                override_routing_mode: Some("symptoms_followup".into()),
                target_skin_name: Some(skin_name),
                target_skin_condition_id: ctx.skin_top_condition_id.clone(),
                target_symptoms: ctx.identified_symptoms.clone(),
                ..Default::default()
            };
        }

        if has_skin && mentions_red_flags {
            let skin_name = resolved_skin_name
                .clone()
                .unwrap_or_else(|| "uploaded skin image".into());
            return ResolvedContext {
                is_followup: true,
                resolved_entity: Some(skin_name.clone()),
                resolved_entity_kind: Some("skin".into()),
                focus: FollowUpFocus::SkinRedFlags,
                expanded_query: format!("{trimmed} [resolved condition: {skin_name}]"),
                override_routing_mode: Some("symptoms_followup".into()),
                target_skin_name: Some(skin_name),
                target_skin_condition_id: ctx.skin_top_condition_id.clone(),
                target_symptoms: ctx.identified_symptoms.clone(),
                ..Default::default()
            };
        }

        if has_sym {
            let sym_entity = ctx
                .identified_symptoms
                .first()
                .cloned()
                .unwrap_or_else(|| "reported symptoms".into());
            let focus = if mentions_red_flags {
                FollowUpFocus::SymptomRedFlags
            } else {
                FollowUpFocus::SymptomGeneral
            };
            return ResolvedContext {
                is_followup: true,
                resolved_entity: Some(sym_entity),
                resolved_entity_kind: Some("symptom".into()),
                focus,
                expanded_query: format!(
                    "{trimmed} [resolved symptoms: {}]",
                    ctx.identified_symptoms.join(", ")
                ),
                override_routing_mode: Some("symptoms_followup".into()),
                target_symptoms: ctx.identified_symptoms.clone(),
                ..Default::default()
            };
        }
    }

    // 4. Fallback to latest available plant, skin, or general topic if a deictic reference was detected
    if let Some(sci) = latest_plant {
        let focus = if mentions_part {
            FollowUpFocus::PlantPart
        } else if mentions_leaf {
            FollowUpFocus::PlantLeaves
        } else if mentions_plant_use {
            FollowUpFocus::PlantMedicinalUses
        } else {
            FollowUpFocus::PlantGeneral
        };
        return ResolvedContext {
            is_followup: true,
            resolved_entity: Some(sci.clone()),
            resolved_entity_kind: Some("plant".into()),
            focus,
            expanded_query: format!("{trimmed} [resolved plant: {sci}]"),
            override_routing_mode: Some("botanical_query".into()),
            target_plants: vec![sci],
            ..Default::default()
        };
    }

    if has_general {
        let topic = ctx
            .last_general_topic
            .clone()
            .unwrap_or_else(|| "previous topic".into());
        return ResolvedContext {
            is_followup: true,
            resolved_entity: Some(topic.clone()),
            resolved_entity_kind: Some("general_topic".into()),
            focus: FollowUpFocus::GeneralDetail,
            expanded_query: format!("{trimmed} (context: {topic})"),
            override_routing_mode: Some("general_chat".into()),
            ..Default::default()
        };
    }

    ResolvedContext::default()
}

pub fn classify_plant_question_focus(text: &str) -> FollowUpFocus {
    let low = text.trim().to_ascii_lowercase();
    if is_part_query(&low) {
        FollowUpFocus::PlantPart
    } else if is_leaf_query(&low) {
        FollowUpFocus::PlantLeaves
    } else if is_plant_use_query(&low) {
        FollowUpFocus::PlantMedicinalUses
    } else {
        FollowUpFocus::PlantGeneral
    }
}

fn is_leaf_query(low: &str) -> bool {
    Regex::new(r"(?i)\b(?:leaf|leaves|foliage|shape|margin|texture|color)\b")
        .expect("valid")
        .is_match(low)
}

fn is_part_query(low: &str) -> bool {
    Regex::new(r"(?i)\b(?:which\s+part|what\s+part|plant\s+part|part\s+of|bark|root|stem|seed|flower|fruit)\b")
        .expect("valid")
        .is_match(low)
}

fn is_plant_use_query(low: &str) -> bool {
    Regex::new(
        r"(?i)\b(?:use\s+(?:it|this|that)?\s*for|used\s+for|medicinal|medicin\w*|uses?|remed\w*|benefi\w*|benif\w*|befic\w*|advantag\w*|ailment\w*|illness\w*|diseas\w*|dieses\w*|dises\w*|cure\w*|treat\w*|health\s+support|good\s+for|help\s+with|herbal)\b",
    )
    .expect("valid")
    .is_match(low)
}
