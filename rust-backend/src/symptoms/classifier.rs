//! Multilingual symptom classification pipeline (EN / TE / HI + transliterations).

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::symptoms::catalog::{AyurvedicIndication, ConditionMapping, SymptomCatalog};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClassifiedSymptom {
    pub symptom_id: String,
    pub canonical_name: String,
    pub category: String,
    pub matched_text: String,
    pub matched_term: String,
    pub matched_language: String,
    pub match_method: String, // "exact_primary", "exact_synonym", "exact_transliteration", "exact_spelling_variant", "fuzzy_spelling_variant"
    pub confidence: f32,
    pub asserted: bool,
    pub assertion_status: String, // "explicitly_reported" | "negated"
    pub evidence_origin: String,  // "patient_reported_explicit"
    pub is_red_flag_indicator: bool,
    pub source: String,
    pub verification_status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AmbiguousSymptomMatch {
    pub raw_phrase: String,
    pub symptom_id: Option<String>,
    pub reason: String,
    pub clarification_prompt: String,
    pub confidence: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InferredAssociation {
    pub association_type: String, // "related_condition_category" | "related_condition" | "traditional_ayurvedic_concept"
    pub symptom_id: String,
    pub label: String,
    pub category: Option<String>,
    pub urgency_level: Option<String>,
    pub source: String,
    pub verification_status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AyurvedicSymptomMapping {
    pub symptom_id: String,
    pub canonical_name: String,
    pub indications: Vec<AyurvedicIndication>,
    pub mapping_status: String,
    pub handoff_note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SymptomClassificationResult {
    pub original_text: String,
    pub normalized_text: String,
    pub detected_language: String,
    pub explicit_symptoms: Vec<ClassifiedSymptom>,
    pub negated_symptoms: Vec<ClassifiedSymptom>,
    pub ambiguous_symptoms: Vec<AmbiguousSymptomMatch>,
    pub unrecognized_terms: Vec<String>,
    pub inferred_associations: Vec<InferredAssociation>,
    pub canonical_english_query_terms: Vec<String>,
    pub categories: Vec<String>,
    pub red_flag_symptoms: Vec<String>,
    pub related_conditions: Vec<ConditionMapping>,
    pub ayurvedic_indications: Vec<AyurvedicSymptomMapping>,
    pub overall_confidence: f32,
    pub uncertainty_flags: Vec<String>,
    pub needs_clarification: bool,
    pub clarification_prompts: Vec<String>,
    pub disclaimer: String,
}

/// Returns true if the character belongs to the Telugu Unicode block.
fn is_telugu_char(c: char) -> bool {
    ('\u{0C00}'..='\u{0C7F}').contains(&c)
}

/// Returns true if the character belongs to the Devanagari (Hindi/Sanskrit) Unicode block.
fn is_devanagari_char(c: char) -> bool {
    ('\u{0900}'..='\u{097F}').contains(&c)
}

/// Unicode-safe normalization preserving English/Latin, Telugu, and Devanagari scripts
/// (including Indic vowel signs / matras which are combining marks, NOT alphanumeric in ASCII).
pub fn normalize_multilingual_text(raw: &str) -> String {
    let mut cleaned = String::with_capacity(raw.len());
    for c in raw.chars() {
        if is_telugu_char(c) || is_devanagari_char(c) || c.is_alphanumeric() {
            for lc in c.to_lowercase() {
                cleaned.push(lc);
            }
        } else if c == '-' || c == '/' {
            cleaned.push(' ');
        } else if c.is_whitespace() {
            cleaned.push(' ');
        } else {
            // Strip punctuation into space to keep phrase boundaries crisp.
            cleaned.push(' ');
        }
    }
    cleaned.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Split multilingual normalized text into tokens while keeping Telugu and Hindi words intact.
pub fn tokenize_multilingual(raw: &str) -> Vec<String> {
    normalize_multilingual_text(raw)
        .split_whitespace()
        .filter(|t| !t.is_empty())
        .map(|t| t.to_string())
        .collect()
}

/// Detect dominant input language (`en`, `te`, `hi`, `mixed`, or `unknown`).
pub fn detect_language(raw: &str) -> String {
    let mut has_te = false;
    let mut has_hi = false;
    let mut has_latin = false;
    let mut te_count = 0usize;
    let mut hi_count = 0usize;
    let mut latin_count = 0usize;

    for c in raw.chars() {
        if is_telugu_char(c) {
            has_te = true;
            te_count += 1;
        } else if is_devanagari_char(c) {
            has_hi = true;
            hi_count += 1;
        } else if c.is_ascii_alphabetic() {
            has_latin = true;
            latin_count += 1;
        }
    }

    let scripts = (has_te as u8) + (has_hi as u8) + (has_latin as u8);
    if scripts == 0 {
        return "unknown".into();
    }
    if scripts >= 2 {
        return "mixed".into();
    }
    if has_te && te_count > 0 {
        return "te".into();
    }
    if has_hi && hi_count > 0 {
        return "hi".into();
    }
    if has_latin && latin_count > 0 {
        return "en".into();
    }
    "unknown".into()
}

/// Bounded Levenshtein edit distance for ASCII/Latin typo recovery.
pub fn levenshtein_ascii(a: &str, b: &str) -> usize {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.is_empty() {
        return bb.len();
    }
    if bb.is_empty() {
        return ab.len();
    }
    let mut prev: Vec<usize> = (0..=bb.len()).collect();
    let mut curr = vec![0usize; bb.len() + 1];
    for (i, &ca) in ab.iter().enumerate() {
        curr[0] = i + 1;
        for (j, &cb) in bb.iter().enumerate() {
            let cost = usize::from(ca != cb);
            curr[j + 1] = (prev[j + 1] + 1).min(curr[j] + 1).min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[bb.len()]
}

fn is_clause_breaker(tok: &str) -> bool {
    matches!(
        tok,
        "but"
            | "however"
            | "yet"
            | "although"
            | "except"
            | "కానీ"
            | "అయితే"
            | "लेकिन"
            | "मगर"
            | "परंतु"
            | "किंतु"
            | "kintu"
            | "lekin"
            | "magar"
            | "kaani"
            | "kani"
    )
}

fn is_negated_around(tokens: &[String], start_idx: usize, end_idx: usize) -> bool {
    // Prefix negations in English & transliterated Hindi/Telugu: "no fever", "without rash", "bina bukhar"
    // Stop scanning backwards at a clause breaker ("but", "కానీ", "लेकिन") or another symptom's suffix negation.
    let prefix_start = start_idx.saturating_sub(3);
    for i in (prefix_start..start_idx).rev() {
        let tok = tokens[i].as_str();
        if is_clause_breaker(tok) {
            break;
        }
        if matches!(
            tok,
            "no" | "not" | "without" | "never" | "denies" | "denied" | "absent" | "bina" | "बिना"
        ) {
            return true;
        }
    }
    // Suffix negations common in Telugu/Hindi word order: "జ్వరం లేదు", "fever ledu", "bukhar nahi hai"
    // Stop scanning forwards at a clause breaker.
    let suffix_end = (end_idx + 3).min(tokens.len());
    for i in end_idx..suffix_end {
        let tok = tokens[i].as_str();
        if is_clause_breaker(tok) {
            break;
        }
        if matches!(
            tok,
            "ledu"
                | "levu"
                | "kadhu"
                | "nahi"
                | "nahin"
                | "లేదు"
                | "లేవు"
                | "కాదు"
                | "नहीं"
                | "नही"
        ) {
            return true;
        }
    }
    false
}

fn is_non_symptom_stopword(tok: &str) -> bool {
    matches!(
        tok,
        "i" | "me"
            | "my"
            | "am"
            | "is"
            | "are"
            | "was"
            | "were"
            | "be"
            | "been"
            | "have"
            | "has"
            | "had"
            | "having"
            | "feel"
            | "feeling"
            | "felt"
            | "getting"
            | "got"
            | "very"
            | "really"
            | "also"
            | "too"
            | "and"
            | "or"
            | "but"
            | "with"
            | "without"
            | "no"
            | "not"
            | "the"
            | "a"
            | "an"
            | "of"
            | "on"
            | "in"
            | "at"
            | "to"
            | "for"
            | "from"
            | "since"
            | "past"
            | "last"
            | "days"
            | "day"
            | "week"
            | "weeks"
            | "month"
            | "months"
            | "hour"
            | "hours"
            | "yesterday"
            | "today"
            | "morning"
            | "night"
            | "severe"
            | "mild"
            | "moderate"
            | "bad"
            | "worse"
            | "some"
            | "this"
            | "that"
            | "these"
            | "those"
            | "it"
            | "its"
            | "there"
            | "here"
            | "please"
            | "help"
            | "what"
            | "can"
            | "should"
            | "do"
            | "does"
            | "did"
            | "about"
            | "many"
            | "much"
            | "more"
            | "little"
            | "lot"
            | "arm"
            | "arms"
            | "leg"
            | "legs"
            | "hand"
            | "hands"
            | "face"
            | "skin"
            | "head"
            | "back"
            | "body"
            | "forearm"
            | "elbow"
            | "knee"
            | "foot"
            | "feet"
            | "chest"
            | "stomach"
            | "neck"
            | "throat"
            | "naaku"
            | "naku"
            | "undi"
            | "unnadi"
            | "ledu"
            | "vundi"
            | "mujhe"
            | "mujhko"
            | "mera"
            | "meri"
            | "mere"
            | "hai"
            | "hain"
            | "ho"
            | "raha"
            | "rahi"
            | "tha"
            | "thi"
            | "nahi"
            | "nahin"
            | "aur"
            | "se"
            | "ko"
            | "ki"
            | "ka"
            | "ke"
            | "mein"
            | "par"
            | "నాకు"
            | "ఉంది"
            | "ఉన్నాయి"
            | "లేదు"
            | "మరియు"
            | "వల్ల"
            | "రోజులుగా"
            | "నుండి"
            | "తో"
            | "చాలా"
            | "मुझे"
            | "मेरे"
            | "मेरी"
            | "है"
            | "हैं"
            | "हो"
            | "रहा"
            | "रही"
            | "और"
            | "से"
            | "को"
            | "की"
            | "का"
            | "के"
            | "में"
            | "पर"
            | "नहीं"
            | "बहुत"
            | "दिन"
            | "one"
            | "two"
            | "three"
            | "four"
            | "five"
            | "six"
            | "seven"
    )
}

fn is_generic_ambiguous_phrase(tok: &str) -> Option<(&'static str, &'static str)> {
    match tok {
        "pain" | "ache" | "painful" | "noppi" | "dard" | "నొప్పి" | "दर्द" => Some((
            "Generic pain term without specific body location or quality.",
            "Where is the pain located, how severe is it, and how long has it lasted?",
        )),
        "allergy" | "allergic" | "అలర్జీ" | "एलर्जी" => Some((
            "Broad allergy mention without specifying visible or systemic symptoms.",
            "What specific symptoms are present (e.g., itching, hives, rash, sneezing, or breathing trouble)?",
        )),
        "problem" | "issue" | "sick" | "unwell" | "discomfort" | "uneasy" | "సమస్య"
        | "समस्या" | "तबीयत" | "అస్వస్థత" => Some((
            "Vague/general unwell description that cannot be mapped to a single standardized symptom.",
            "Could you describe the specific symptoms you are noticing (for example, fever, cough, rash, pain, or nausea)?",
        )),
        "infection" | "ఇన్ఫెక్షన్" | "संक्रमण" => Some((
            "User-suspected infection term rather than a specific observable symptom.",
            "What physical symptoms are you noticing (such as redness, swelling, pus, fever, or pain)?",
        )),
        _ => None,
    }
}

fn phrase_match_span(tokens: &[String], phrase_tokens: &[String]) -> Option<(usize, usize)> {
    if phrase_tokens.is_empty() || phrase_tokens.len() > tokens.len() {
        return None;
    }
    let plen = phrase_tokens.len();
    for i in 0..=(tokens.len() - plen) {
        if tokens[i..i + plen] == phrase_tokens[..] {
            return Some((i, i + plen));
        }
    }
    None
}

fn is_ascii_fuzzy_candidate(tok: &str) -> bool {
    tok.is_ascii()
        && tok.len() >= 4
        && tok.chars().all(|c| c.is_ascii_alphabetic())
        && !is_non_symptom_stopword(tok)
}

/// Quick helper used by A1 intent routing to recognize Telugu/Hindi/transliterated symptom text.
pub fn is_multilingual_symptom_text(raw: &str) -> bool {
    let norm = normalize_multilingual_text(raw);
    if norm.is_empty() {
        return false;
    }
    const INDIC_AND_TRANSLIT_CUES: &[&str] = &[
        // Telugu script
        "జ్వరం",
        "దగ్గు",
        "దురద",
        "తలనొప్పి",
        "నొప్పి",
        "దద్దుర్లు",
        "వాంతులు",
        "వికారం",
        "విరేచనాలు",
        "మలబద్ధకం",
        "జలుబు",
        "వాపు",
        "మంట",
        "బొబ్బలు",
        "చీము",
        "రక్తం",
        "నీరసం",
        "చలి",
        "తుమ్ములు",
        "ఆయాసం",
        "శ్వాస",
        "కామెర్లు",
        "గాయం",
        "చెమటలు",
        "మొటిమలు",
        "ఎరుపు",
        "తిమ్మిర్లు",
        "తలతిరుగుడు",
        "నిద్రలేమి",
        "ఎసిడిటీ",
        "అజీర్ణం",
        "కీళ్ల",
        "నడుము",
        "మెడ",
        "గొంతు",
        "చెవి",
        "కడుపు",
        "ఛాతీ",
        "గుండె",
        "మలంలో",
        "మూత్రం",
        "ఆకలి",
        "గడ్డ",
        "ఆందోళన",
        "కుంగుబాటు",
        "జుట్టు",
        "నోటి",
        "బరువు",
        "మసక",
        "స్పృహ",
        // Hindi Devanagari script
        "बुखार",
        "ज्वर",
        "खांसी",
        "खाँसी",
        "खुजली",
        "सिरदर्द",
        "दर्द",
        "दाने",
        "चकत्ते",
        "उल्टी",
        "मतली",
        "दस्त",
        "कब्ज",
        "जुकाम",
        "सूजन",
        "जलन",
        "छाले",
        "फफोले",
        "मवाद",
        "खून",
        "थकान",
        "कमजोरी",
        "ठंड",
        "कंपकंपी",
        "छींक",
        "सांस",
        "पीलिया",
        "घाव",
        "पसीना",
        "मुँहासे",
        "मुहासे",
        "लालिमा",
        "सुन्नपन",
        "झुनझुनी",
        "चक्कर",
        "अनिद्रा",
        "एसिडिटी",
        "अपच",
        "बदहजमी",
        "गले",
        "कान",
        "पेट",
        "सीने",
        "छाती",
        "पित्ती",
        "धड़कन",
        "भूख",
        "गांठ",
        "चिंता",
        "अवसाद",
        "बाल",
        "पेशाब",
        "वजन",
        "धुंधली",
        "बेहोशी",
        "खारिश",
        // Common Telugu/Hindi transliterations (Tenglish / Hinglish)
        "jwaram",
        "jvaram",
        "daggu",
        "durada",
        "talanoppi",
        "thalanoppi",
        "noppi",
        "daddurlu",
        "vantulu",
        "vikaram",
        "virechanalu",
        "malabaddhakam",
        "jalubu",
        "vapu",
        "manta",
        "bobbalu",
        "cheemu",
        "neerasam",
        "aayasam",
        "kamerlu",
        "motimalu",
        "timmirlu",
        "talatirugudu",
        "nidralemi",
        "ajeernam",
        "tummulu",
        "bukhar",
        "bukhaar",
        "khansi",
        "khaansi",
        "khujli",
        "khujlee",
        "kujli",
        "kharish",
        "sirdard",
        "dard",
        "chakte",
        "ulti",
        "matli",
        "dast",
        "kabj",
        "kabz",
        "jukam",
        "zukaam",
        "sujan",
        "jalan",
        "chhale",
        "phaphole",
        "mawad",
        "thakan",
        "kamjori",
        "kamzori",
        "chakkar",
        "anidra",
        "apach",
        "badhajmi",
        "badhazmi",
        "pitti",
        "muhase",
        "piliya",
        "dhadkan",
        "bhookh",
        "gaanth",
        "peshab",
        "chheenk",
        "pasina",
        "ghaav",
        "sunnapan",
        "jhunjhuni",
        "ghabrahat",
        "lalima",
    ];
    INDIC_AND_TRANSLIT_CUES.iter().any(|cue| norm.contains(cue))
}

pub struct SymptomClassifier<'a> {
    pub catalog: &'a SymptomCatalog,
}

impl<'a> SymptomClassifier<'a> {
    pub fn new(catalog: &'a SymptomCatalog) -> Self {
        Self { catalog }
    }

    pub fn classify(
        &self,
        raw_text: &str,
        language_hint: Option<&str>,
    ) -> SymptomClassificationResult {
        let original_text = raw_text.to_string();
        let normalized_text = normalize_multilingual_text(raw_text);
        let detected_language = match language_hint
            .map(|h| h.trim().to_ascii_lowercase())
            .as_deref()
        {
            Some("en") | Some("te") | Some("hi") => {
                language_hint.unwrap().trim().to_ascii_lowercase()
            }
            _ => detect_language(raw_text),
        };

        let disclaimer = "Educational symptom normalization & mapping only — NOT a medical diagnosis or prescription. Traditional Ayurvedic associations are separated from clinical findings and pending BAMS/MD review.".to_string();

        if normalized_text.is_empty() {
            return SymptomClassificationResult {
                original_text,
                normalized_text,
                detected_language,
                explicit_symptoms: Vec::new(),
                negated_symptoms: Vec::new(),
                ambiguous_symptoms: Vec::new(),
                unrecognized_terms: Vec::new(),
                inferred_associations: Vec::new(),
                canonical_english_query_terms: Vec::new(),
                categories: Vec::new(),
                red_flag_symptoms: Vec::new(),
                related_conditions: Vec::new(),
                ayurvedic_indications: Vec::new(),
                overall_confidence: 0.0,
                uncertainty_flags: vec!["EMPTY_OR_INVALID_INPUT".into()],
                needs_clarification: true,
                clarification_prompts: vec![
                    "Please describe at least one symptom in English, Telugu, or Hindi.".into(),
                ],
                disclaimer,
            };
        }

        let tokens = tokenize_multilingual(&normalized_text);
        let mut consumed = vec![false; tokens.len()];
        let mut explicit_symptoms: Vec<ClassifiedSymptom> = Vec::new();
        let mut negated_symptoms: Vec<ClassifiedSymptom> = Vec::new();
        let mut seen_symptom_ids: HashSet<String> = HashSet::new();
        let mut seen_negated_ids: HashSet<String> = HashSet::new();
        let mut ambiguous_symptoms: Vec<AmbiguousSymptomMatch> = Vec::new();
        let mut clarification_prompts: Vec<String> = Vec::new();
        let mut uncertainty_flags: Vec<String> = Vec::new();

        // Phase 1: Longest-phrase exact matching (primary / synonym / transliteration / spelling_variant)
        for idx_term in &self.catalog.indexed_terms {
            let phrase_tokens: Vec<String> = idx_term
                .normalized
                .split_whitespace()
                .map(|s| s.to_string())
                .collect();
            if phrase_tokens.is_empty() || phrase_tokens.len() > tokens.len() {
                continue;
            }
            if let Some((start, end)) = phrase_match_span(&tokens, &phrase_tokens) {
                if consumed[start..end].iter().any(|&c| c) {
                    continue;
                }
                let Some(sym) = self.catalog.get_by_id(&idx_term.symptom_id) else {
                    continue;
                };
                for c in &mut consumed[start..end] {
                    *c = true;
                }

                let negated = is_negated_around(&tokens, start, end);
                let base_conf = match idx_term.term_type.as_str() {
                    "primary" => 0.95_f32,
                    "synonym" => 0.88_f32,
                    "transliteration" => 0.86_f32,
                    _ => 0.82_f32, // spelling_variant
                };
                let matched_text = tokens[start..end].join(" ");
                let entry = ClassifiedSymptom {
                    symptom_id: sym.symptom_id.clone(),
                    canonical_name: sym.canonical_name.clone(),
                    category: sym.category.clone(),
                    matched_text: matched_text.clone(),
                    matched_term: idx_term.term.clone(),
                    matched_language: idx_term.language.clone(),
                    match_method: format!("exact_{}", idx_term.term_type),
                    confidence: base_conf,
                    asserted: !negated,
                    assertion_status: if negated {
                        "negated".into()
                    } else {
                        "explicitly_reported".into()
                    },
                    evidence_origin: "patient_reported_explicit".into(),
                    is_red_flag_indicator: sym.is_red_flag_indicator,
                    source: sym.source.clone(),
                    verification_status: sym.verification_status.clone(),
                };

                if negated {
                    if seen_negated_ids.insert(sym.symptom_id.clone()) {
                        negated_symptoms.push(entry);
                    }
                } else if seen_symptom_ids.insert(sym.symptom_id.clone()) {
                    explicit_symptoms.push(entry);
                }
            }
        }

        // Phase 2: Bounded Levenshtein fuzzy match on remaining ASCII/Latin single tokens (typo recovery)
        for (i, tok) in tokens.iter().enumerate() {
            if consumed[i] || !is_ascii_fuzzy_candidate(tok) {
                continue;
            }
            let max_d = if tok.len() >= 7 { 2 } else { 1 };
            let mut best: Option<(usize, f32, &crate::symptoms::catalog::IndexedTerm)> = None;
            for idx_term in &self.catalog.indexed_terms {
                if !idx_term.normalized.is_ascii() || idx_term.normalized.contains(' ') {
                    continue;
                }
                if idx_term.normalized.len().abs_diff(tok.len()) > max_d {
                    continue;
                }
                let d = levenshtein_ascii(tok, &idx_term.normalized);
                if d > 0 && d <= max_d {
                    let conf = (0.80 - (d as f32) * 0.08).clamp(0.60, 0.78);
                    let take = match best {
                        Some((bd, bc, _)) => d < bd || (d == bd && conf > bc),
                        None => true,
                    };
                    if take {
                        best = Some((d, conf, idx_term));
                    }
                }
            }
            if let Some((_, conf, idx_term)) = best {
                if let Some(sym) = self.catalog.get_by_id(&idx_term.symptom_id) {
                    consumed[i] = true;
                    let negated = is_negated_around(&tokens, i, i + 1);
                    let entry = ClassifiedSymptom {
                        symptom_id: sym.symptom_id.clone(),
                        canonical_name: sym.canonical_name.clone(),
                        category: sym.category.clone(),
                        matched_text: tok.clone(),
                        matched_term: idx_term.term.clone(),
                        matched_language: idx_term.language.clone(),
                        match_method: "fuzzy_spelling_variant".into(),
                        confidence: (conf * 100.0).round() / 100.0,
                        asserted: !negated,
                        assertion_status: if negated {
                            "negated".into()
                        } else {
                            "explicitly_reported".into()
                        },
                        evidence_origin: "patient_reported_explicit".into(),
                        is_red_flag_indicator: sym.is_red_flag_indicator,
                        source: sym.source.clone(),
                        verification_status: sym.verification_status.clone(),
                    };
                    if !uncertainty_flags.contains(&"SPELLING_NORMALIZED_MATCH".to_string()) {
                        uncertainty_flags.push("SPELLING_NORMALIZED_MATCH".into());
                    }
                    if negated {
                        if seen_negated_ids.insert(sym.symptom_id.clone()) {
                            negated_symptoms.push(entry);
                        }
                    } else if seen_symptom_ids.insert(sym.symptom_id.clone()) {
                        explicit_symptoms.push(entry);
                    }
                }
            }
        }

        // Phase 3: Check isolated ambiguous terms & generic phrases
        for (i, tok) in tokens.iter().enumerate() {
            if consumed[i] {
                continue;
            }
            if let Some((reason, prompt)) = is_generic_ambiguous_phrase(tok) {
                consumed[i] = true;
                ambiguous_symptoms.push(AmbiguousSymptomMatch {
                    raw_phrase: tok.clone(),
                    symptom_id: None,
                    reason: reason.into(),
                    clarification_prompt: prompt.into(),
                    confidence: 0.35,
                });
                if !clarification_prompts.contains(&prompt.to_string()) {
                    clarification_prompts.push(prompt.into());
                }
                if !uncertainty_flags.contains(&"AMBIGUOUS_SYMPTOM_TERM".to_string()) {
                    uncertainty_flags.push("AMBIGUOUS_SYMPTOM_TERM".into());
                }
            }
        }

        // Flag standardized symptoms that are inherently ambiguous when reported alone
        if explicit_symptoms.len() == 1 {
            if let Some(sym) = self.catalog.get_by_id(&explicit_symptoms[0].symptom_id) {
                if sym.is_ambiguous_when_isolated {
                    let prompt = format!(
                        "Could you share more detail about '{}' (location, duration, severity, and any accompanying symptoms)?",
                        sym.canonical_name
                    );
                    ambiguous_symptoms.push(AmbiguousSymptomMatch {
                        raw_phrase: explicit_symptoms[0].matched_text.clone(),
                        symptom_id: Some(sym.symptom_id.clone()),
                        reason: format!(
                            "'{}' is broad when reported in isolation without location or duration.",
                            sym.canonical_name
                        ),
                        clarification_prompt: prompt.clone(),
                        confidence: 0.55,
                    });
                    if !clarification_prompts.contains(&prompt) {
                        clarification_prompts.push(prompt);
                    }
                    if !uncertainty_flags.contains(&"AMBIGUOUS_ISOLATED_SYMPTOM".to_string()) {
                        uncertainty_flags.push("AMBIGUOUS_ISOLATED_SYMPTOM".into());
                    }
                }
            }
        }

        // Phase 4: Collect unrecognized content tokens (do not fabricate symptoms!)
        let mut unrecognized_terms = Vec::new();
        for (i, tok) in tokens.iter().enumerate() {
            if consumed[i] || tok.chars().count() < 3 || tok.chars().all(|c| c.is_ascii_digit()) {
                continue;
            }
            if is_non_symptom_stopword(tok) {
                continue;
            }
            if !unrecognized_terms.contains(tok) {
                unrecognized_terms.push(tok.clone());
            }
        }
        unrecognized_terms.truncate(12);

        // Phase 5: Build strictly separated inferred associations, condition links, and Ayurvedic mappings
        let mut categories = Vec::new();
        let mut red_flag_symptoms = Vec::new();
        let mut canonical_english_query_terms = Vec::new();
        let mut related_conditions = Vec::new();
        let mut seen_conds = HashSet::new();
        let mut ayurvedic_indications = Vec::new();
        let mut inferred_associations = Vec::new();

        for exp in &explicit_symptoms {
            if let Some(sym) = self.catalog.get_by_id(&exp.symptom_id) {
                if !categories.contains(&sym.category) {
                    categories.push(sym.category.clone());
                }
                if sym.is_red_flag_indicator && !red_flag_symptoms.contains(&sym.symptom_id) {
                    red_flag_symptoms.push(sym.symptom_id.clone());
                }
                let en_term = sym.languages.en.term.clone();
                if !en_term.is_empty() && !canonical_english_query_terms.contains(&en_term) {
                    canonical_english_query_terms.push(en_term);
                }

                for cat in &sym.related_condition_categories {
                    inferred_associations.push(InferredAssociation {
                        association_type: "related_condition_category".into(),
                        symptom_id: sym.symptom_id.clone(),
                        label: cat.clone(),
                        category: Some(cat.clone()),
                        urgency_level: None,
                        source: sym.source.clone(),
                        verification_status: sym.verification_status.clone(),
                    });
                }

                for cm in &sym.related_conditions {
                    if seen_conds.insert(cm.condition_name.to_ascii_lowercase()) {
                        related_conditions.push(cm.clone());
                    }
                    inferred_associations.push(InferredAssociation {
                        association_type: "related_condition".into(),
                        symptom_id: sym.symptom_id.clone(),
                        label: cm.condition_name.clone(),
                        category: Some(cm.condition_category.clone()),
                        urgency_level: Some(cm.urgency_level.clone()),
                        source: sym.source.clone(),
                        verification_status: sym.verification_status.clone(),
                    });
                }

                for ind in &sym.ayurvedic_indications {
                    inferred_associations.push(InferredAssociation {
                        association_type: "traditional_ayurvedic_concept".into(),
                        symptom_id: sym.symptom_id.clone(),
                        label: format!("{} ({})", ind.iast_term, ind.sanskrit_term),
                        category: Some("Ayurvedic Traditional Concept".into()),
                        urgency_level: None,
                        source: ind.source.clone(),
                        verification_status: ind.verification_status.clone(),
                    });
                }

                ayurvedic_indications.push(AyurvedicSymptomMapping {
                    symptom_id: sym.symptom_id.clone(),
                    canonical_name: sym.canonical_name.clone(),
                    indications: sym.ayurvedic_indications.clone(),
                    mapping_status: if sym.ayurvedic_indications.is_empty() {
                        "unmapped_no_verified_single_concept".into()
                    } else {
                        "mapped_traditional_concept_pending_bams_review".into()
                    },
                    handoff_note: "Symptom-level traditional association only. Pass symptom_id to Pranithi's Ayurvedic Knowledge Engine for formulation, dosage, and safety evaluation.".into(),
                });
            }
        }

        if explicit_symptoms.is_empty() && negated_symptoms.is_empty() {
            uncertainty_flags.push("NO_STANDARDIZED_SYMPTOM_MATCH".into());
            let prompt = "No standardized symptoms were confidently recognized from this description. Please clarify the specific symptoms (e.g., fever, cough, itching, rash, pain) in English, Telugu, or Hindi.".to_string();
            if !clarification_prompts.contains(&prompt) {
                clarification_prompts.push(prompt);
            }
        } else if explicit_symptoms.is_empty() && !negated_symptoms.is_empty() {
            uncertainty_flags.push("ONLY_NEGATED_SYMPTOMS_DETECTED".into());
        } else if !unrecognized_terms.is_empty() {
            uncertainty_flags.push("UNRECOGNIZED_TERMS_PRESENT".into());
        }

        if !red_flag_symptoms.is_empty() {
            uncertainty_flags.push("RED_FLAG_SYMPTOM_REPORTED".into());
        }

        let overall_confidence = if !explicit_symptoms.is_empty() {
            let sum: f32 = explicit_symptoms.iter().map(|s| s.confidence).sum();
            let avg = sum / explicit_symptoms.len() as f32;
            let penalty = if !ambiguous_symptoms.is_empty() {
                0.08
            } else {
                0.0
            };
            (((avg - penalty).clamp(0.10, 0.99)) * 10000.0).round() / 10000.0
        } else if !ambiguous_symptoms.is_empty() {
            0.35
        } else {
            0.0
        };

        let needs_clarification = explicit_symptoms.is_empty()
            || !ambiguous_symptoms.is_empty()
            || !clarification_prompts.is_empty();

        SymptomClassificationResult {
            original_text,
            normalized_text,
            detected_language,
            explicit_symptoms,
            negated_symptoms,
            ambiguous_symptoms,
            unrecognized_terms,
            inferred_associations,
            canonical_english_query_terms,
            categories,
            red_flag_symptoms,
            related_conditions,
            ayurvedic_indications,
            overall_confidence,
            uncertainty_flags,
            needs_clarification,
            clarification_prompts,
            disclaimer,
        }
    }
}

/// Convenience function for classifying raw multilingual symptom text against a loaded catalog.
pub fn classify_symptoms(
    catalog: &SymptomCatalog,
    raw_text: &str,
    language_hint: Option<&str>,
) -> SymptomClassificationResult {
    SymptomClassifier::new(catalog).classify(raw_text, language_hint)
}
