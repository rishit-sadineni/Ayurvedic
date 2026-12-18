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
use crate::tools::{GbifTaxonProfile, PubMedArticle, WebTools, WikipediaSummary};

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

/// Execute end-to-end Hybrid RAG retrieval across Dataset 4, 391-species KB,
/// SQLite persistent RAG storage, GBIF, Wikipedia, PubMed, and public monographs.
#[allow(clippy::too_many_arguments)]
pub async fn retrieve_hybrid_botanical_rag(
    plant_names: &[String],
    common_hints: &[String],
    growth_hints: &[String],
    condition_or_query: Option<&str>,
    kb: &KnowledgeBase,
    db: &Database,
    web_tools: &WebTools,
    allow_live_external: bool,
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
    let mut seen_urls: HashSet<String> = HashSet::new();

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

    // 2. Build/retrieve OpenWorldBotanicalProfile for each target plant (up to 3 plants cleanly)
    for (idx, plant_raw) in plant_names.iter().take(3).enumerate() {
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
            candidate_chunks.push(RagEvidenceChunk {
                chunk_id: format!("mono_{}", canonical_sci.to_ascii_lowercase().replace(' ', "_")),
                source_type: "catalog_391_monograph".into(),
                title: format!("Ayurvedic Monograph: {} ({})", m.scientific_name, m.ayurvedic_name),
                content: format!(
                    "Traditional uses: {}. Preparations: {}. Routes of use: {}. Safety/contraindications: {}. {}",
                    m.traditional_uses,
                    m.preparation_methods,
                    m.administration_route,
                    profile.contraindications_and_interactions,
                    m.safety_warnings
                ),
                score: 1.1,
                source_url: None,
            });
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

        // 2c. Live external open-world retrieval (GBIF + Wikipedia + PubMed + DDG plant-condition query)
        let need_profile_enrichment = profile.geographic_distribution.is_empty()
            || profile.external_summary.is_empty()
            || profile.family.is_none()
            || profile.literature_papers.is_empty();
        let has_condition_focus =
            !query_str.is_empty() && query_str.split_whitespace().count() >= 2;

        if allow_live_external && (need_profile_enrichment || has_condition_focus) {
            let lookup_name = if canonical_sci.is_empty() {
                common_hint
            } else {
                canonical_sci.as_str()
            };
            let pubmed_query = if has_condition_focus {
                format!(
                    "(\"{lookup_name}\" OR \"{}\") AND (({}) OR traditional OR medicinal OR pharmacology OR safety)",
                    common_hint,
                    query_str
                )
            } else {
                format!("\"{lookup_name}\" AND (medicinal OR traditional OR ethnobotany OR pharmacology OR toxicity)")
            };
            let ddg_query = if has_condition_focus {
                format!("{lookup_name} {common_hint} traditional preparation uses safety contraindications {query_str}")
            } else {
                format!("{lookup_name} {common_hint} botanical distribution traditional medicinal preparation contraindications")
            };

            let (gbif_res, wiki_res, pubmed_res, web_res) = tokio::join!(
                async {
                    if need_profile_enrichment {
                        web_tools.fetch_gbif_taxon(lookup_name).await.ok()
                    } else {
                        None
                    }
                },
                async {
                    if profile.external_summary.is_empty() {
                        web_tools.fetch_wikipedia_botanical(lookup_name).await.ok()
                    } else {
                        None
                    }
                },
                web_tools.search_pubmed_literature(&pubmed_query, 4),
                web_tools.search(&ddg_query, 4),
            );

            let mut new_chunks_for_db: Vec<(
                String,
                String,
                String,
                String,
                String,
                Option<String>,
            )> = Vec::new();

            if let Some(gbif) = gbif_res {
                apply_gbif_to_profile(&mut profile, &gbif);
                let chunk_txt = format!(
                    "Taxonomy: Kingdom {}, Phylum {}, Class {}, Order {}, Family {}, Genus {}. Common names: {}. Geographic distribution: {}.",
                    gbif.kingdom.as_deref().unwrap_or("Plantae"),
                    gbif.phylum.as_deref().unwrap_or("—"),
                    gbif.class_name.as_deref().unwrap_or("—"),
                    gbif.order.as_deref().unwrap_or("—"),
                    gbif.family.as_deref().unwrap_or("—"),
                    gbif.genus.as_deref().unwrap_or("—"),
                    gbif.common_names.join(", "),
                    gbif.geographic_distribution.join(", ")
                );
                let cid_key = format!(
                    "gbif_{}",
                    canonical_sci.to_ascii_lowercase().replace(' ', "_")
                );
                new_chunks_for_db.push((
                    cid_key.clone(),
                    canonical_sci.clone(),
                    "gbif_taxonomy".into(),
                    format!("GBIF Taxonomy & Distribution: {}", gbif.canonical_name),
                    chunk_txt.clone(),
                    Some(gbif.source_url.clone()),
                ));
                candidate_chunks.push(RagEvidenceChunk {
                    chunk_id: cid_key,
                    source_type: "gbif_taxonomy".into(),
                    title: format!("GBIF Backbone: {}", gbif.canonical_name),
                    content: chunk_txt,
                    score: 1.0,
                    source_url: Some(gbif.source_url.clone()),
                });
                push_source(
                    &mut out.sources,
                    &mut seen_urls,
                    format!("GBIF Taxonomy: {}", gbif.canonical_name),
                    gbif.source_url,
                    "gbif_api",
                    None,
                );
            }

            if let Some(wiki) = wiki_res {
                apply_wiki_to_profile(&mut profile, &wiki);
                let cid_key = format!(
                    "wiki_{}",
                    canonical_sci.to_ascii_lowercase().replace(' ', "_")
                );
                new_chunks_for_db.push((
                    cid_key.clone(),
                    canonical_sci.clone(),
                    "wikipedia_botany".into(),
                    wiki.title.clone(),
                    wiki.summary.clone(),
                    Some(wiki.url.clone()),
                ));
                candidate_chunks.push(RagEvidenceChunk {
                    chunk_id: cid_key,
                    source_type: "wikipedia_botany".into(),
                    title: format!("Wikipedia Botany: {}", wiki.title),
                    content: wiki.summary.clone(),
                    score: 0.95,
                    source_url: Some(wiki.url.clone()),
                });
                push_source(
                    &mut out.sources,
                    &mut seen_urls,
                    wiki.title,
                    wiki.url,
                    "wikipedia_rest",
                    Some(wiki.summary.chars().take(180).collect()),
                );
            }

            if let Ok(papers) = pubmed_res {
                for art in papers {
                    if !profile.literature_papers.iter().any(|p| p.pmid == art.pmid) {
                        profile.literature_papers.push(art.clone());
                    }
                    if !out.pubmed_papers.iter().any(|p| p.pmid == art.pmid) {
                        out.pubmed_papers.push(art.clone());
                    }
                    let txt = format!(
                        "Published research (PMID {}): {} Journal: {} ({})",
                        art.pmid, art.title, art.journal, art.pubdate
                    );
                    let cid_key = format!("pmid_{}", art.pmid);
                    new_chunks_for_db.push((
                        cid_key.clone(),
                        canonical_sci.clone(),
                        "pubmed_research".into(),
                        art.title.clone(),
                        txt.clone(),
                        Some(art.url.clone()),
                    ));
                    candidate_chunks.push(RagEvidenceChunk {
                        chunk_id: cid_key,
                        source_type: "pubmed_research".into(),
                        title: format!("PubMed PMID {}: {}", art.pmid, art.title),
                        content: txt,
                        score: 1.05,
                        source_url: Some(art.url.clone()),
                    });
                    push_source(
                        &mut out.sources,
                        &mut seen_urls,
                        art.title,
                        art.url,
                        "pubmed_eutilities",
                        Some(format!("{} ({})", art.journal, art.pubdate)),
                    );
                }
            }

            if let Ok(sr) = web_res {
                for item in sr.results.iter().take(3) {
                    let cid_key = format!(
                        "web_{}",
                        item.url
                            .len()
                            .saturating_mul(31)
                            .wrapping_add(item.title.len())
                    );
                    new_chunks_for_db.push((
                        cid_key.clone(),
                        canonical_sci.clone(),
                        "external_monograph".into(),
                        item.title.clone(),
                        item.snippet.clone(),
                        Some(item.url.clone()),
                    ));
                    candidate_chunks.push(RagEvidenceChunk {
                        chunk_id: cid_key,
                        source_type: "external_monograph".into(),
                        title: item.title.clone(),
                        content: item.snippet.clone(),
                        score: 0.85,
                        source_url: Some(item.url.clone()),
                    });
                    push_source(
                        &mut out.sources,
                        &mut seen_urls,
                        item.title.clone(),
                        item.url.clone(),
                        &item.domain,
                        Some(item.snippet.clone()),
                    );
                }
                if let Some(first) = sr.results.first() {
                    if let Ok(page) = web_tools.fetch_page(&first.url).await {
                        let snippet: String = page.extracted_text.chars().take(1200).collect();
                        if !snippet.trim().is_empty() {
                            candidate_chunks.push(RagEvidenceChunk {
                                chunk_id: format!("page_{}", first.url.len()),
                                source_type: "external_monograph".into(),
                                title: page.title.clone(),
                                content: snippet,
                                score: 0.92,
                                source_url: Some(page.final_url.clone()),
                            });
                        }
                    }
                }
            }

            profile.updated_at = Utc::now().to_rfc3339();
            if let Ok(val) = serde_json::to_value(&profile) {
                let primary_common = profile
                    .common_names
                    .first()
                    .map(String::as_str)
                    .unwrap_or("");
                let _ = db
                    .upsert_botanical_rag_profile(&canonical_sci, primary_common, &val)
                    .await;
            }
            if !new_chunks_for_db.is_empty() {
                let _ = db.upsert_rag_chunks(&new_chunks_for_db).await;
            }
        }

        out.plant_profiles.push(profile);
    }

    // 3. Always add top general matching species / Dataset 4 snippets if plant_names was empty
    if plant_names.is_empty() && !query_str.is_empty() {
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
    }

    let rank_q = if query_str.is_empty() {
        plant_names.join(" ")
    } else {
        query_str.to_string()
    };
    out.ranked_chunks = rank_rag_chunks(&rank_q, plant_names, candidate_chunks, 8);
    out.retrieval_notes.push(format!(
        "Hybrid RAG assembled {} plant profile(s), {} ranked knowledge chunk(s), and {} PubMed paper(s).",
        out.plant_profiles.len(),
        out.ranked_chunks.len(),
        out.pubmed_papers.len()
    ));
    out
}

fn push_source(
    sources: &mut Vec<SourceLink>,
    seen: &mut HashSet<String>,
    title: String,
    url: String,
    source_tag: &str,
    snippet: Option<String>,
) {
    if url.trim().is_empty() || !seen.insert(url.clone()) {
        return;
    }
    sources.push(SourceLink {
        title,
        url: Some(url),
        source: Some(source_tag.into()),
        snippet,
    });
}

fn apply_gbif_to_profile(p: &mut OpenWorldBotanicalProfile, g: &GbifTaxonProfile) {
    if !g.canonical_name.is_empty() && p.scientific_name.is_empty() {
        p.scientific_name = g.canonical_name.clone();
    }
    p.kingdom = g.kingdom.clone().or(p.kingdom.take());
    p.phylum = g.phylum.clone().or(p.phylum.take());
    p.class_name = g.class_name.clone().or(p.class_name.take());
    p.order = g.order.clone().or(p.order.take());
    p.family = p.family.take().or_else(|| g.family.clone());
    p.genus = p.genus.take().or_else(|| g.genus.clone());
    for cn in &g.common_names {
        if !p.common_names.iter().any(|x| x.eq_ignore_ascii_case(cn)) {
            p.common_names.push(cn.clone());
        }
    }
    for d in &g.geographic_distribution {
        if !p
            .geographic_distribution
            .iter()
            .any(|x| x.eq_ignore_ascii_case(d))
        {
            p.geographic_distribution.push(d.clone());
        }
    }
    if !p.sources.contains(&g.source_url) {
        p.sources.push(g.source_url.clone());
    }
}

fn apply_wiki_to_profile(p: &mut OpenWorldBotanicalProfile, w: &WikipediaSummary) {
    if p.external_summary.is_empty() {
        p.external_summary = w.summary.chars().take(1200).collect();
    }
    if !p.sources.contains(&w.url) {
        p.sources.push(w.url.clone());
    }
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
            .take(4)
            .map(|a| {
                format!(
                    "- [PMID {}] {} — {} ({}) {}",
                    a.pmid, a.title, a.journal, a.pubdate, a.url
                )
            })
            .collect();
        parts.push(format!(
            "Published Peer-Reviewed Literature (PubMed):\n{}",
            pubs.join("\n")
        ));
    }

    if !rag.ranked_chunks.is_empty() {
        let top_chunks: Vec<String> = rag
            .ranked_chunks
            .iter()
            .take(5)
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
