//! Hybrid Open-World Botanical & Clinical RAG Engine.
//!
//! Combines 5 complementary knowledge tiers:
//! 1. Local 391-species Ayurvedic botanical catalog & monograph KB (`plants_kb.json`).
//! 2. Dataset 4 structured symptom, red-flag & urgency dataset (1,700 records).
//! 3. Persistent SQLite RAG store (`botanical_rag_profiles` + `rag_knowledge_chunks`).
//! 4. Structured open-world botanical taxonomy, common names & distributions (GBIF + Wikipedia).
//! 5. Verified biomedical/ethnobotanical literature (NCBI PubMed E-utilities + DuckDuckGo monographs).

use std::collections::{HashMap, HashSet};

use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::api::schemas::SourceLink;
use crate::db::Database;
use crate::knowledge::{tokenize_text, KnowledgeBase, SymptomRetrievalResult};
use crate::tools::PubMedArticle;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct OpenWorldBotanicalProfile {
    pub scientific_name: String,
    #[serde(default)]
    pub common_names: Vec<String>,
    #[serde(default)]
    pub kingdom: Option<String>,
    #[serde(default)]
    pub phylum: Option<String>,
    #[serde(default)]
    pub class_name: Option<String>,
    #[serde(default)]
    pub order: Option<String>,
    #[serde(default)]
    pub family: Option<String>,
    #[serde(default)]
    pub genus: Option<String>,
    #[serde(default)]
    pub growth_form: Option<String>,
    #[serde(default)]
    pub botanical_characteristics: Vec<String>,
    #[serde(default)]
    pub geographic_distribution: Vec<String>,
    #[serde(default)]
    pub traditional_uses: String,
    #[serde(default)]
    pub preparation_methods: String,
    #[serde(default)]
    pub traditional_routes_of_use: String,
    #[serde(default)]
    pub contraindications_and_interactions: String,
    #[serde(default)]
    pub safety_warnings: Vec<String>,
    #[serde(default)]
    pub in_391_catalog: bool,
    #[serde(default)]
    pub literature_papers: Vec<PubMedArticle>,
    #[serde(default)]
    pub external_summary: String,
    #[serde(default)]
    pub sources: Vec<String>,
    #[serde(default)]
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RagEvidenceChunk {
    pub chunk_id: String,
    pub source_type: String,
    pub title: String,
    pub content: String,
    pub score: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HybridRagResult {
    pub queried_plants: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub condition_query: Option<String>,
    pub plant_profiles: Vec<OpenWorldBotanicalProfile>,
    pub ranked_chunks: Vec<RagEvidenceChunk>,
    pub pubmed_papers: Vec<PubMedArticle>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub symptom_dataset4: Option<SymptomRetrievalResult>,
    pub sources: Vec<SourceLink>,
    pub retrieval_notes: Vec<String>,
}

/// Rank candidate chunks with lightweight IDF-weighted lexical overlap + source/condition priority.
pub fn rank_rag_chunks(
    query: &str,
    plant_names: &[String],
    mut chunks: Vec<RagEvidenceChunk>,
    top_n: usize,
) -> Vec<RagEvidenceChunk> {
    if chunks.is_empty() {
        return chunks;
    }

    let mut q_tokens = tokenize_text(query);
    for p in plant_names {
        q_tokens.extend(tokenize_text(p));
    }
    if q_tokens.is_empty() {
        chunks.truncate(top_n);
        return chunks;
    }

    let total_docs = chunks.len() as f64;
    let mut doc_freq: HashMap<String, usize> = HashMap::new();
    let doc_tokens: Vec<HashSet<String>> = chunks
        .iter()
        .map(|c| {
            let toks: HashSet<String> = tokenize_text(&format!("{} {}", c.title, c.content))
                .into_iter()
                .collect();
            for t in &toks {
                *doc_freq.entry(t.clone()).or_insert(0) += 1;
            }
            toks
        })
        .collect();

    for (chunk, toks) in chunks.iter_mut().zip(doc_tokens.iter()) {
        let mut s = 0.0f64;
        for qt in &q_tokens {
            if toks.contains(qt) {
                let df = *doc_freq.get(qt).unwrap_or(&1) as f64;
                let idf = ((total_docs - df + 0.5) / (df + 0.5) + 1.0).ln().max(0.15);
                s += idf;
            }
        }
        // Slight boost for authoritative dataset / verified monograph / PubMed evidence
        let source_boost = match chunk.source_type.as_str() {
            "catalog_391_monograph" | "dataset4_symptom" => 1.15,
            "pubmed_research" | "gbif_taxonomy" => 1.10,
            _ => 1.0,
        };
        chunk.score = ((s * source_boost) * 1000.0).round() / 1000.0;
    }

    chunks.sort_by(|a, b| b.score.total_cmp(&a.score));
    chunks.truncate(top_n);
    chunks
}

/// Execute local Hybrid RAG retrieval across Dataset 4, 391-species KB,
/// monographs, and SQLite persistent RAG storage (no external web requests).
pub async fn retrieve_hybrid_botanical_rag(
    plant_names: &[String],
    common_hints: &[String],
    growth_hints: &[String],
    condition_or_query: Option<&str>,
    kb: &KnowledgeBase,
    db: &Database,
) -> HybridRagResult {
    let mut out = HybridRagResult {
        queried_plants: plant_names.to_vec(),
        condition_query: condition_or_query
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string()),
        ..Default::default()
    };

    let query_str = condition_or_query.unwrap_or("").trim();
    let mut candidate_chunks: Vec<RagEvidenceChunk> = Vec::new();

    // 1. Dataset 4 clinical symptom / urgency / red-flag retrieval whenever health terms or symptoms appear
    if !query_str.is_empty() {
        let sym_ret = kb.search_symptom_records(query_str, 5);
        if !sym_ret.extracted_symptoms.is_empty() || !sym_ret.matched_records.is_empty() {
            for rec in sym_ret.matched_records.iter().take(3) {
                candidate_chunks.push(RagEvidenceChunk {
                    chunk_id: format!("d4_{}", rec.record_id),
                    source_type: "dataset4_symptom".into(),
                    title: format!("Dataset 4: {} ({})", rec.condition_label, rec.urgency_level),
                    content: format!(
                        "Condition category: {}. Symptoms: {}. Possible conditions: {}. Red flags: {}. Source: {}",
                        rec.condition_category,
                        rec.symptom_names.join(", "),
                        rec.possible_conditions.join(", "),
                        if rec.red_flags.is_empty() { "None specified".into() } else { rec.red_flags.join("; ") },
                        rec.data_source
                    ),
                    score: rec.similarity_score,
                    source_url: None,
                });
            }
            out.sources.push(SourceLink {
                title: "symptom_text_dataset/symptom_triage_records.jsonl (Dataset 4)".into(),
                url: None,
                source: Some("dataset4_symptom_kb".into()),
                snippet: Some(format!(
                    "Extracted symptoms: {}",
                    sym_ret.extracted_symptoms.join(", ")
                )),
            });
            out.symptom_dataset4 = Some(sym_ret);
        }
    }

    // 2. Build/retrieve OpenWorldBotanicalProfile for each target plant (up to 6 plants cleanly)
    for (idx, plant_raw) in plant_names.iter().take(6).enumerate() {
        let clean_plant = plant_raw.trim();
        if clean_plant.is_empty() {
            continue;
        }
        let common_hint = common_hints.get(idx).map(String::as_str).unwrap_or("");
        let growth_hint = growth_hints.get(idx).map(String::as_str).unwrap_or("");

        // 2a. Check local 391-species catalog & curated plants_kb.json monographs first
        let sp_hits = kb.lookup_species(clean_plant);
        let sp_opt = sp_hits.first();
        let canonical_sci = sp_opt
            .map(|s| s.scientific_name.clone())
            .unwrap_or_else(|| clean_plant.to_string());
        let mono_opt = kb.lookup_monograph(&canonical_sci);

        // 2b. Load persisted SQLite RAG profile if present
        let cached_profile: Option<OpenWorldBotanicalProfile> = db
            .get_botanical_rag_profile(&canonical_sci)
            .await
            .ok()
            .flatten()
            .and_then(|v| serde_json::from_value(v).ok());

        let mut profile = cached_profile.unwrap_or_else(|| OpenWorldBotanicalProfile {
            scientific_name: canonical_sci.clone(),
            in_391_catalog: sp_opt.is_some(),
            updated_at: Utc::now().to_rfc3339(),
            ..Default::default()
        });

        if !growth_hint.is_empty() && profile.growth_form.is_none() {
            profile.growth_form = Some(growth_hint.to_string());
        }
        if !common_hint.is_empty()
            && !profile
                .common_names
                .iter()
                .any(|c| c.eq_ignore_ascii_case(common_hint))
        {
            profile.common_names.push(common_hint.to_string());
        }

        // Seed from 391 catalog + plants_kb.json whenever species is known locally
        if let Some(sp) = sp_opt {
            profile.in_391_catalog = true;
            profile
                .family
                .get_or_insert_with(|| sp.botanical_family.clone());
            profile.genus.get_or_insert_with(|| sp.genus.clone());
            if !sp.common_name.is_empty()
                && !profile
                    .common_names
                    .iter()
                    .any(|c| c.eq_ignore_ascii_case(&sp.common_name))
            {
                profile.common_names.insert(0, sp.common_name.clone());
            }
            if profile.traditional_uses.is_empty() {
                profile.traditional_uses = sp.medicinal_uses.clone();
            }
            let morph = format!(
                "Leaf shape: {}; margin: {}; texture: {}; documented conditions: {}",
                sp.leaf_shape, sp.leaf_margin, sp.leaf_texture, sp.health_conditions
            );
            if !profile.botanical_characteristics.contains(&morph) {
                profile.botanical_characteristics.push(morph);
            }
            if !profile
                .sources
                .contains(&"medicinal_plant_dataset/species_catalog.csv".to_string())
            {
                profile
                    .sources
                    .push("medicinal_plant_dataset/species_catalog.csv".into());
            }
            candidate_chunks.push(RagEvidenceChunk {
                chunk_id: format!("cat_{}", canonical_sci.to_ascii_lowercase().replace(' ', "_")),
                source_type: "catalog_391_monograph".into(),
                title: format!("391 Catalog: {} ({})", sp.scientific_name, sp.common_name),
                content: format!(
                    "Family: {}. Traditional medicinal uses: {}. Conditions: {}. Morphology: shape {}, margin {}, texture {}.",
                    sp.botanical_family, sp.medicinal_uses, sp.health_conditions, sp.leaf_shape, sp.leaf_margin, sp.leaf_texture
                ),
                score: 1.0,
                source_url: None,
            });
        }
        if let Some(m) = mono_opt {
            if !m.traditional_uses.is_empty() {
                profile.traditional_uses = m.traditional_uses.clone();
            }
            if !m.preparation_methods.is_empty() {
                profile.preparation_methods = m.preparation_methods.clone();
            }
            if !m.administration_route.is_empty() {
                profile.traditional_routes_of_use = m.administration_route.clone();
            }
            let mut contra = Vec::new();
            if !m.contraindications.is_empty() {
                contra.push(format!("Contraindications: {}", m.contraindications));
            }
            if !m.side_effects.is_empty() {
                contra.push(format!("Side effects: {}", m.side_effects));
            }
            if !m.drug_interactions.is_empty() {
                contra.push(format!("Drug interactions: {}", m.drug_interactions));
            }
            if !contra.is_empty() {
                profile.contraindications_and_interactions = contra.join(" | ");
            }
            if !m.safety_warnings.is_empty()
                && !profile.safety_warnings.contains(&m.safety_warnings)
            {
                profile.safety_warnings.push(m.safety_warnings.clone());
            }
            let mut prop_note = String::new();
            if !m.ayurvedic_properties.rasa.is_empty()
                || !m.ayurvedic_properties.guna.is_empty()
                || !m.ayurvedic_properties.virya.is_empty()
            {
                let ptxt = format!(
                    "Verified Monograph Dravyaguna ({}): Rasa={}, Guna={}, Virya={}, Vipaka={}, Dosha={}",
                    m.scientific_name,
                    m.ayurvedic_properties.rasa,
                    m.ayurvedic_properties.guna,
                    m.ayurvedic_properties.virya,
                    m.ayurvedic_properties.vipaka,
                    m.ayurvedic_properties.dosha_karma
                );
                if !profile.botanical_characteristics.contains(&ptxt) {
                    profile.botanical_characteristics.insert(0, ptxt.clone());
                }
                prop_note = format!(" {ptxt}.");
            }
            candidate_chunks.push(RagEvidenceChunk {
                chunk_id: format!("mono_{}", canonical_sci.to_ascii_lowercase().replace(' ', "_")),
                source_type: "catalog_391_monograph".into(),
                title: format!("Ayurvedic Monograph: {} ({})", m.scientific_name, m.ayurvedic_name),
                content: format!(
                    "Traditional uses: {}.{} Preparations: {}. Routes of use: {}. Safety/contraindications: {}. {}",
                    m.traditional_uses,
                    prop_note,
                    m.preparation_methods,
                    m.administration_route,
                    profile.contraindications_and_interactions,
                    m.safety_warnings
                ),
                score: 1.15,
                source_url: None,
            });
        }

        // Enrich directly from AURVEDHA database fields loaded in KnowledgeBase
        let key_low = canonical_sci.to_ascii_lowercase();
        if let Some(m_aur) = kb.aurvedha_plants.get(&key_low) {
            if !m_aur.telugu_name.is_empty() {
                let c = format!("Telugu name (verified): {}", m_aur.telugu_name);
                if !profile.botanical_characteristics.contains(&c) {
                    profile.botanical_characteristics.push(c);
                }
            } else {
                let c = "Telugu name: Missing / Unverified in database (do NOT invent one)".to_string();
                if !profile.botanical_characteristics.contains(&c) {
                    profile.botanical_characteristics.push(c);
                }
            }
            if !m_aur.sanskrit_name.is_empty() {
                let c = format!("Sanskrit name(s): {}", m_aur.sanskrit_name);
                if !profile.botanical_characteristics.contains(&c) {
                    profile.botanical_characteristics.push(c);
                }
            }
            if !m_aur.ayurvedic_properties.rasa.is_empty()
                || !m_aur.ayurvedic_properties.guna.is_empty()
                || !m_aur.ayurvedic_properties.virya.is_empty()
            {
                let c = format!(
                    "Dravyaguna (Rasa={}, Guna={}, Virya={}, Vipaka={}, Dosha={})",
                    m_aur.ayurvedic_properties.rasa,
                    m_aur.ayurvedic_properties.guna,
                    m_aur.ayurvedic_properties.virya,
                    m_aur.ayurvedic_properties.vipaka,
                    m_aur.ayurvedic_properties.dosha_karma
                );
                if !profile.botanical_characteristics.contains(&c) {
                    profile.botanical_characteristics.push(c);
                }
            }
            if m_aur.source_details.contains("Part '") || m_aur.source_details.contains("Prabhava") || m_aur.source_details.contains("conflict note") {
                let c = format!("AURVEDHA Detailed Properties & Notes: {}", m_aur.source_details);
                if !profile.botanical_characteristics.contains(&c) {
                    profile.botanical_characteristics.push(c);
                }
            }
        }
        if let Some(mks) = kb.chemical_markers.get(&key_low) {
            let c = format!("Standardized Chemical Markers (Meena 2009 / Joy 1998): {}", mks.join(" | "));
            if !profile.botanical_characteristics.contains(&c) {
                profile.botanical_characteristics.push(c);
            }
        }
        if let Some(cons) = kb.conservation_statuses.get(&key_low) {
            let c = format!("Conservation/Trade Status (Meena 2009 Table 5): {cons}");
            if !profile.botanical_characteristics.contains(&c) {
                profile.botanical_characteristics.push(c);
            }
        }

        // Load any stored SQLite chunks for this entity
        if let Ok(rows) = db.fetch_rag_chunks_for_entity(&canonical_sci, 8).await {
            for (cid_chunk, stype, title, content, url) in rows {
                candidate_chunks.push(RagEvidenceChunk {
                    chunk_id: cid_chunk,
                    source_type: format!("cached_{stype}"),
                    title,
                    content,
                    score: 0.9,
                    source_url: url,
                });
            }
        }

        out.plant_profiles.push(profile);
    }

    // 3. Add top general matching species snippets when plant_names is empty,
    //    except when the clinical query represents an acute contraindicated skin pattern.
    let q_low = query_str.to_ascii_lowercase();
    let skip_auto_plants = q_low.contains("adverse drug reaction")
        || q_low.contains("drug rash")
        || q_low.contains("stevens-johnson")
        || q_low.contains("herpes")
        || q_low.contains("impetigo");
    if plant_names.is_empty() && !query_str.is_empty() && !skip_auto_plants {
        let local_matches =
            kb.map_plants_and_symptoms(&[], &[query_str.to_string()], &[], &[], &[], 3);
        for sp in local_matches.matched_species {
            candidate_chunks.push(RagEvidenceChunk {
                chunk_id: format!(
                    "symplant_{}",
                    sp.scientific_name.to_ascii_lowercase().replace(' ', "_")
                ),
                source_type: "catalog_391_monograph".into(),
                title: format!("{} ({})", sp.scientific_name, sp.common_name),
                content: format!(
                    "Traditional uses: {} | Conditions: {}",
                    sp.medicinal_uses, sp.health_conditions
                ),
                score: 0.85,
                source_url: None,
            });
        }
        // Also pull matching SQLite RAG chunks (including AURVEDHA formulations, conservation & markers)
        let mut seen_cids: HashSet<String> = candidate_chunks.iter().map(|c| c.chunk_id.clone()).collect();
        let mut targeted_hints: Vec<String> = Vec::new();
        for tok in query_str.split(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
            let up = tok.to_ascii_uppercase();
            if up.starts_with("FORM_") || up.starts_with("PLT_") {
                targeted_hints.push(up);
            }
        }
        for phrase in ["almost extinct", "greatly threatened", "threatened", "pandey", "arthritis", "standardized", "marker", "vasicine", "andrographolides", "bacosides", "boswellic"] {
            if q_low.contains(phrase) {
                targeted_hints.push(phrase.to_string());
            }
        }
        for tok in tokenize_text(query_str).into_iter().take(6) {
            if !targeted_hints.iter().any(|h| h.eq_ignore_ascii_case(&tok)) {
                targeted_hints.push(tok);
            }
        }
        for hint in targeted_hints.into_iter().take(8) {
            if let Ok(rows) = db.fetch_rag_chunks_for_entity(&hint, 6).await {
                for (cid_chunk, stype, title, content, url) in rows {
                    if seen_cids.insert(cid_chunk.clone()) {
                        candidate_chunks.push(RagEvidenceChunk {
                            chunk_id: cid_chunk,
                            source_type: format!("cached_{stype}"),
                            title,
                            content,
                            score: 0.92,
                            source_url: url,
                        });
                    }
                }
            }
        }
    }

    // Surface threatened / endangered species directly from KnowledgeBase when conservation status is queried
    if q_low.contains("extinct") || q_low.contains("threatened") || q_low.contains("endangered") || q_low.contains("conservation") {
        let mut cons_lines: Vec<String> = kb
            .conservation_statuses
            .iter()
            .filter(|(_, v)| {
                let vl = v.to_ascii_lowercase();
                vl.contains("almost extinct") || vl.contains("greatly threatened") || vl.contains("threatened")
            })
            .map(|(k, v)| format!("{k}: {v}"))
            .collect();
        cons_lines.sort();
        if !cons_lines.is_empty() {
            candidate_chunks.push(RagEvidenceChunk {
                chunk_id: "kb_conservation_meena2009".into(),
                source_type: "catalog_391_monograph".into(),
                title: "India Threatened & Endangered Medicinal Plants (Meena et al. 2009 Table 5)".into(),
                content: cons_lines.join(" | "),
                score: 5.0,
                source_url: None,
            });
        }
    }

    let rank_q = if query_str.is_empty() {
        plant_names.join(" ")
    } else {
        query_str.to_string()
    };
    out.ranked_chunks = rank_rag_chunks(&rank_q, plant_names, candidate_chunks, 12);
    out.retrieval_notes.push(format!(
        "Hybrid RAG assembled {} plant profile(s), {} ranked knowledge chunk(s), and {} PubMed paper(s).",
        out.plant_profiles.len(),
        out.ranked_chunks.len(),
        out.pubmed_papers.len()
    ));
    out
}

/// Enrich a local HybridRagResult with peer-reviewed external Ayurvedic/dermatological research
/// from PubMed & EuropePMC (strictly filtered for plant + condition relevance and cached to SQLite).
pub async fn enrich_hybrid_rag_with_external_research(
    rag: &mut HybridRagResult,
    web_tools: &crate::tools::WebTools,
    db: &Database,
    primary_plants: &[String],
    skin_condition_names: &[String],
    self_treatment_appropriate: bool,
    topic_query: Option<&str>,
) {
    let mut cond_terms: Vec<String> = Vec::new();
    for cname in skin_condition_names {
        let low = cname.trim().to_ascii_lowercase();
        if low.contains("acne") {
            cond_terms.extend(["acne".into(), "acne vulgaris".into()]);
        } else if low.contains("psoriasis") {
            cond_terms.push("psoriasis".into());
        } else if low.contains("eczema") || low.contains("atopic") {
            cond_terms.extend(["eczema".into(), "atopic dermatitis".into()]);
        } else if low.contains("urticaria") || low.contains("hives") {
            cond_terms.push("urticaria".into());
        } else if low.contains("fungal") || low.contains("tinea") {
            cond_terms.extend([
                "tinea".into(),
                "dermatophytosis".into(),
                "antifungal".into(),
            ]);
        } else if low.contains("drug rash") || low.contains("eruption") {
            cond_terms.extend(["drug eruption".into(), "adverse drug reaction".into()]);
        } else if low.contains("contact dermatitis") {
            cond_terms.push("contact dermatitis".into());
        } else if low.contains("folliculitis") {
            cond_terms.push("folliculitis".into());
        } else if low.contains("herpes") {
            cond_terms.extend(["herpes".into(), "herpes zoster".into()]);
        } else if low.contains("impetigo") {
            cond_terms.push("impetigo".into());
        } else if low.contains("vitiligo") {
            cond_terms.push("vitiligo".into());
        } else if low.contains("insect bite") {
            cond_terms.extend(["insect bite".into(), "pruritus".into()]);
        } else if !low.is_empty() {
            cond_terms.push(low);
        }
    }

    let topic_low = topic_query.unwrap_or("").to_ascii_lowercase();
    let topic_asks_research_or_skin = [
        "research",
        "study",
        "studies",
        "clinical",
        "evidence",
        "trial",
        "pubmed",
        "journal",
        "ayush",
        "skin",
        "rash",
        "acne",
        "eczema",
        "psoriasis",
        "urticaria",
        "fungal",
        "tinea",
    ]
    .iter()
    .any(|kw| topic_low.contains(kw));

    // Task 8 optimization: Skip external PubMed/EuropePMC calls for pure morphology/parts/name queries
    // that are already answered deterministically from 391-species KB & plants_kb.json.
    let pure_local_morph_query = cond_terms.is_empty()
        && !topic_asks_research_or_skin
        && !topic_low.is_empty()
        && ["leaf", "leaves", "shape", "margin", "texture", "morphology", "part", "botanical family", "telugu", "sanskrit"]
            .iter()
            .any(|kw| topic_low.contains(kw))
        && !topic_low.contains("benefit")
        && !topic_low.contains("disease")
        && !topic_low.contains("use");

    if pure_local_morph_query {
        rag.retrieval_notes.push(
            "Skipped external research HTTP query (Task 8): morphology/part question answered directly from local botanical KB.".into(),
        );
        return;
    }

    if primary_plants.is_empty() && cond_terms.is_empty() && !topic_asks_research_or_skin {
        return;
    }

    // Skip slow external PubMed HTTP when user asks a pure local database/formulary/marker/conservation lookup
    let pure_local_db_query = cond_terms.is_empty()
        && !topic_asks_research_or_skin
        && [
            "in your database",
            "stored in your database",
            "standardized marker",
            "almost extinct",
            "greatly threatened",
            "endangered",
            "form_",
            "pandey 2013",
            "meena 2009",
            "kumar 2017",
            "joy 1998",
            "virya",
            "prabhava",
            "rasa",
            "guna",
            "vipaka",
            "telugu",
            "sanskrit",
            "botanical family",
        ]
        .iter()
        .any(|kw| topic_low.contains(kw));
    if pure_local_db_query {
        rag.retrieval_notes.push(
            "Skipped external PubMed HTTP call: local AURVEDHA/SQLite database lookup answered directly.".into(),
        );
        return;
    }

    // Build deterministic normalized cache key so identical queries reuse cached research without network calls
    let mut norm_plants: Vec<String> = primary_plants
        .iter()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect();
    norm_plants.sort();
    norm_plants.dedup();
    let mut norm_conds: Vec<String> = cond_terms
        .iter()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect();
    norm_conds.sort();
    norm_conds.dedup();
    let norm_topic = if topic_asks_research_or_skin && norm_plants.is_empty() && norm_conds.is_empty() {
        topic_low.as_str()
    } else {
        ""
    };
    let cache_key = format!(
        "p=[{}]|c=[{}]|t=[{}]|self={}",
        norm_plants.join(","),
        norm_conds.join(","),
        norm_topic,
        self_treatment_appropriate
    );

    let mut fetched: Vec<PubMedArticle> = Vec::new();
    let mut served_from_cache = false;
    if let Ok(Some(cached_json)) = db.get_cached_research(&cache_key, 24).await {
        if let Ok(cached_articles) = serde_json::from_str::<Vec<PubMedArticle>>(&cached_json) {
            fetched = cached_articles;
            served_from_cache = true;
        }
    }

    let mut seen_urls: HashSet<String> = HashSet::new();
    if !served_from_cache {
        let ext_res = tokio::time::timeout(std::time::Duration::from_secs(6), async {
        let mut local_fetched: Vec<PubMedArticle> = Vec::new();
        if !primary_plants.is_empty() && !cond_terms.is_empty() {
            // Run plant+condition paper lookup AND condition-alternative plant research concurrently
            let alt_fut = async {
                if self_treatment_appropriate {
                    web_tools
                        .search_ayurvedic_research(&[], &cond_terms, None, true, 3)
                        .await
                        .unwrap_or_default()
                } else {
                    Vec::new()
                }
            };
            let (pair_res, alt_res) = tokio::join!(
                web_tools.search_ayurvedic_research(primary_plants, &cond_terms, None, true, 3),
                alt_fut
            );
            if let Ok(list) = pair_res {
                for mut art in list {
                    art.relevance_note = format!(
                        "Specific research on {} + {}: {}",
                        primary_plants.join("/"),
                        skin_condition_names.join("/"),
                        art.study_type
                    );
                    if seen_urls.insert(art.url.clone()) {
                        local_fetched.push(art);
                    }
                }
            }
            for mut art in alt_res {
                art.relevance_note = format!(
                    "Condition-relevant Ayurvedic/plant study for {}: {}",
                    skin_condition_names.join("/"),
                    art.study_type
                );
                if seen_urls.insert(art.url.clone()) {
                    local_fetched.push(art);
                }
            }
        } else if !cond_terms.is_empty() {
            let topic_hint = if self_treatment_appropriate {
                None
            } else {
                Some("clinical diagnosis safety")
            };
            if let Ok(list) = web_tools
                .search_ayurvedic_research(&[], &cond_terms, topic_hint, true, 4)
                .await
            {
                for art in list {
                    if seen_urls.insert(art.url.clone()) {
                        local_fetched.push(art);
                    }
                }
            }
        } else if !primary_plants.is_empty() {
            let tq = topic_query.filter(|_| topic_asks_research_or_skin);
            if let Ok(list) = web_tools
                .search_ayurvedic_research(primary_plants, &[], tq, false, 3)
                .await
            {
                for art in list {
                    if seen_urls.insert(art.url.clone()) {
                        local_fetched.push(art);
                    }
                }
            }
        } else if topic_asks_research_or_skin {
            if let Ok(list) = web_tools
                .search_ayurvedic_research(&[], &[], topic_query, false, 3)
                .await
            {
                for art in list {
                    if seen_urls.insert(art.url.clone()) {
                        local_fetched.push(art);
                    }
                }
            }
        }
        local_fetched
        }).await;
        if let Ok(list) = ext_res {
            fetched = list;
        } else {
            rag.retrieval_notes.push("External PubMed research fetch timed out (6s bound); continuing with verified local KB.".into());
        }

        if !fetched.is_empty() {
            if let Ok(raw_json) = serde_json::to_string(&fetched) {
                let _ = db.upsert_cached_research(&cache_key, &raw_json).await;
            }
        }
    }

    if fetched.is_empty() {
        rag.retrieval_notes.push(
            "External Ayurvedic/PubMed research query returned 0 matching peer-reviewed articles (or external network unavailable).".into(),
        );
        return;
    }

    let entity_key = primary_plants
        .first()
        .cloned()
        .or_else(|| skin_condition_names.first().cloned())
        .unwrap_or_else(|| "ayurveda_research".into());

    let mut db_chunks: Vec<(String, String, String, String, String, Option<String>)> = Vec::new();
    for art in fetched {
        rag.sources.push(SourceLink {
            title: format!("{} ({} {})", art.title, art.journal, art.pubdate),
            url: Some(art.url.clone()),
            source: Some("pubmed_ayurveda_research".into()),
            snippet: if art.abstract_snippet.is_empty() {
                Some(art.relevance_note.clone())
            } else {
                Some(art.abstract_snippet.clone())
            },
        });
        rag.ranked_chunks.push(RagEvidenceChunk {
            chunk_id: format!("ext_{}", art.pmid),
            source_type: "pubmed_research".into(),
            title: art.title.clone(),
            content: if art.abstract_snippet.is_empty() {
                format!("{} — {} ({})", art.relevance_note, art.journal, art.pubdate)
            } else {
                format!(
                    "[{}] {} ({}, {}): {}",
                    art.study_type,
                    art.journal,
                    art.pubdate,
                    art.relevance_note,
                    art.abstract_snippet
                )
            },
            score: 1.25,
            source_url: Some(art.url.clone()),
        });
        db_chunks.push((
            format!("ext_{}", art.pmid),
            entity_key.clone(),
            "pubmed_research".into(),
            art.title.clone(),
            art.abstract_snippet.clone(),
            Some(art.url.clone()),
        ));
        rag.pubmed_papers.push(art);
    }

    if !db_chunks.is_empty() {
        let _ = db.upsert_rag_chunks(&db_chunks).await;
    }
    rag.retrieval_notes.push(format!(
        "{} {} relevant peer-reviewed Ayurvedic/dermatological study record(s) from EuropePMC/PubMed.",
        if served_from_cache { "Reused cached" } else { "Retrieved" },
        rag.pubmed_papers.len()
    ));
}

/// Format structured Hybrid RAG dossier cleanly for Gemini prompt grounding or API metadata.
pub fn format_hybrid_rag_for_prompt(rag: &HybridRagResult) -> String {
    let mut parts = Vec::new();
    for p in &rag.plant_profiles {
        let mut lines = vec![format!(
            "Botanical Profile — Scientific Name: {} | In 391 Catalog: {}",
            p.scientific_name, p.in_391_catalog
        )];
        if !p.common_names.is_empty() {
            lines.push(format!("  Common Names: {}", p.common_names.join(", ")));
        }
        lines.push(format!(
            "  Scientific Classification: Kingdom={}, Phylum={}, Class={}, Order={}, Family={}, Genus={}",
            p.kingdom.as_deref().unwrap_or("Plantae"),
            p.phylum.as_deref().unwrap_or("—"),
            p.class_name.as_deref().unwrap_or("—"),
            p.order.as_deref().unwrap_or("—"),
            p.family.as_deref().unwrap_or("—"),
            p.genus.as_deref().unwrap_or("—"),
        ));
        if let Some(ref gf) = p.growth_form {
            lines.push(format!("  Growth Form / Category: {gf}"));
        }
        if !p.geographic_distribution.is_empty() {
            lines.push(format!(
                "  Documented Geographic Distribution (GBIF): {}",
                p.geographic_distribution.join(", ")
            ));
        }
        if !p.botanical_characteristics.is_empty() {
            lines.push(format!(
                "  Botanical Characteristics: {}",
                p.botanical_characteristics.join("; ")
            ));
        }
        if !p.external_summary.is_empty() {
            lines.push(format!("  Wikipedia Summary: {}", p.external_summary));
        }
        if !p.traditional_uses.is_empty() {
            lines.push(format!(
                "  Documented Traditional Uses: {}",
                p.traditional_uses
            ));
        }
        if !p.preparation_methods.is_empty() {
            lines.push(format!(
                "  Documented Preparation Methods: {}",
                p.preparation_methods
            ));
        }
        if !p.traditional_routes_of_use.is_empty() {
            lines.push(format!(
                "  Documented Traditional Routes of Use: {}",
                p.traditional_routes_of_use
            ));
        }
        if !p.contraindications_and_interactions.is_empty() {
            lines.push(format!(
                "  Contraindications & Interactions: {}",
                p.contraindications_and_interactions
            ));
        }
        if !p.safety_warnings.is_empty() {
            lines.push(format!(
                "  Safety Warnings: {}",
                p.safety_warnings.join(" | ")
            ));
        }
        parts.push(lines.join("\n"));
    }

    if !rag.pubmed_papers.is_empty() {
        let pubs: Vec<String> = rag
            .pubmed_papers
            .iter()
            .take(5)
            .map(|a| {
                let tier = if !a.evidence_tier.is_empty() {
                    a.evidence_tier.as_str()
                } else if !a.study_type.is_empty() {
                    a.study_type.as_str()
                } else {
                    "Peer-Reviewed Literature"
                };
                let rel = if a.relevance_note.is_empty() {
                    String::new()
                } else {
                    format!(" | {}", a.relevance_note)
                };
                let auth_str = if a.authors.is_empty() {
                    String::new()
                } else {
                    format!(" | Authors: {}", a.authors)
                };
                let doi_str = if a.doi.is_empty() {
                    String::new()
                } else {
                    format!(" | DOI: {}", a.doi)
                };
                let abs = if a.abstract_snippet.is_empty() {
                    String::new()
                } else {
                    format!("\n  Abstract finding: {}", a.abstract_snippet)
                };
                format!(
                    "- [Evidence Tier: {tier}{rel} | ID {}{auth_str}{doi_str}] {} — {} ({}) {}{abs}",
                    a.pmid, a.title, a.journal, a.pubdate, a.url
                )
            })
            .collect();
        parts.push(format!(
            "External Peer-Reviewed Ayurvedic & Clinical Research (PubMed / EuropePMC):\n{}",
            pubs.join("\n")
        ));
    }

    if !rag.ranked_chunks.is_empty() {
        let top_chunks: Vec<String> = rag
            .ranked_chunks
            .iter()
            .take(8)
            .map(|c| {
                format!(
                    "- [{} | score={:.2}] {}: {}",
                    c.source_type, c.score, c.title, c.content
                )
            })
            .collect();
        parts.push(format!(
            "Top Hybrid RAG Retrieved Passages:\n{}",
            top_chunks.join("\n")
        ));
    }

    parts.join("\n\n")
}

/// Convert Hybrid RAG profiles into JSON metadata attachable to `knowledge_mapping` for UI cards.
pub fn rag_metadata_json(rag: &HybridRagResult) -> Value {
    json!({
        "open_world_profiles": rag.plant_profiles,
        "pubmed_papers": rag.pubmed_papers,
        "ranked_chunks_count": rag.ranked_chunks.len(),
        "retrieval_notes": rag.retrieval_notes,
    })
}
