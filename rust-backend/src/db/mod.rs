//! SQLx SQLite persistence for conversations, follow-up context, and analysis metadata.

use std::path::Path;
use std::str::FromStr;

use chrono::Utc;
use serde::{Deserialize, Serialize};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
use sqlx::{Row, SqlitePool};
use uuid::Uuid;

use crate::symptoms::catalog::{
    AyurvedicIndication, ConditionMapping, LanguageEntry, StandardizedSymptom, SymptomCatalog,
    SymptomLanguageBundle,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RichChatMessage {
    pub role: String,
    pub content: String,
    pub created_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct UploadedImageRef {
    #[serde(default)]
    pub image_type: String,
    #[serde(default)]
    pub filename: String,
    #[serde(default)]
    pub sha256_prefix: String,
    #[serde(default)]
    pub width: u32,
    #[serde(default)]
    pub height: u32,
    #[serde(default)]
    pub uploaded_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SessionAnalysisContext {
    #[serde(default)]
    pub routing_mode: Option<String>,
    #[serde(default)]
    pub previous_intent: Option<String>,
    #[serde(default)]
    pub uploaded_images: Vec<UploadedImageRef>,
    #[serde(default)]
    pub predicted_plant: Option<String>,
    #[serde(default)]
    pub predicted_common_name: Option<String>,
    #[serde(default)]
    pub plant_identification: Option<serde_json::Value>,
    #[serde(default)]
    pub skin_top_prediction: Option<String>,
    #[serde(default)]
    pub skin_top_condition_id: Option<String>,
    #[serde(default)]
    pub skin_identification: Option<serde_json::Value>,
    #[serde(default)]
    pub symptom_analysis: Option<serde_json::Value>,
    #[serde(default)]
    pub identified_symptoms: Vec<String>,
    #[serde(default)]
    pub matched_species: Vec<String>,
    #[serde(default)]
    pub red_flags: Vec<String>,
    #[serde(default)]
    pub urgency_levels: Vec<String>,
    #[serde(default)]
    pub entities: Vec<String>,
    #[serde(default)]
    pub last_general_topic: Option<String>,
    #[serde(default)]
    pub last_assistant_answer: Option<String>,
    #[serde(default)]
    pub last_sources: Vec<String>,
}

#[derive(Clone)]
pub struct Database {
    pool: SqlitePool,
}

impl Database {
    pub async fn connect(sqlite_path: &Path) -> Result<Self, sqlx::Error> {
        if let Some(parent) = sqlite_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let db_url = format!(
            "sqlite://{}",
            sqlite_path.to_string_lossy().replace('\\', "/")
        );
        let opts = SqliteConnectOptions::from_str(&db_url)?
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal);
        let pool = SqlitePoolOptions::new()
            .max_connections(5)
            .connect_with(opts)
            .await?;

        let db = Self { pool };
        db.init_schema().await?;
        Ok(db)
    }

    pub async fn connect_in_memory() -> Result<Self, sqlx::Error> {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await?;
        let db = Self { pool };
        db.init_schema().await?;
        Ok(db)
    }

    async fn init_schema(&self) -> Result<(), sqlx::Error> {
        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS conversations (
                conversation_id TEXT PRIMARY KEY,
                created_at TEXT NOT NULL,
                last_analysis_context TEXT
            );
            "#,
        )
        .execute(&self.pool)
        .await?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS conversation_messages (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                conversation_id TEXT NOT NULL,
                role TEXT NOT NULL,
                content TEXT NOT NULL,
                created_at TEXT NOT NULL,
                metadata_json TEXT,
                FOREIGN KEY (conversation_id) REFERENCES conversations(conversation_id) ON DELETE CASCADE
            );
            "#,
        )
        .execute(&self.pool)
        .await?;

        // Backward-compatible migration for existing SQLite files created before metadata_json.
        let _ = sqlx::query("ALTER TABLE conversation_messages ADD COLUMN metadata_json TEXT")
            .execute(&self.pool)
            .await;

        // Symptom knowledge tables (Rishita's workstream) — kept separate from plant/skin datasets.
        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS symptoms (
                symptom_id TEXT PRIMARY KEY,
                canonical_name TEXT NOT NULL,
                dataset_key TEXT,
                category TEXT NOT NULL,
                description TEXT NOT NULL,
                severity_hint TEXT NOT NULL DEFAULT '',
                is_red_flag_indicator INTEGER NOT NULL DEFAULT 0,
                is_ambiguous_when_isolated INTEGER NOT NULL DEFAULT 0,
                source TEXT NOT NULL,
                verification_status TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            "#,
        )
        .execute(&self.pool)
        .await?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS symptom_terms (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                symptom_id TEXT NOT NULL,
                language TEXT NOT NULL,
                term TEXT NOT NULL,
                term_type TEXT NOT NULL,
                normalized_term TEXT NOT NULL,
                FOREIGN KEY (symptom_id) REFERENCES symptoms(symptom_id) ON DELETE CASCADE,
                UNIQUE (symptom_id, language, normalized_term, term_type)
            );
            "#,
        )
        .execute(&self.pool)
        .await?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS symptom_condition_mappings (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                symptom_id TEXT NOT NULL,
                condition_name TEXT NOT NULL,
                condition_category TEXT NOT NULL,
                urgency_level TEXT NOT NULL,
                relationship_type TEXT NOT NULL,
                source TEXT NOT NULL,
                verification_status TEXT NOT NULL,
                FOREIGN KEY (symptom_id) REFERENCES symptoms(symptom_id) ON DELETE CASCADE,
                UNIQUE (symptom_id, condition_name)
            );
            "#,
        )
        .execute(&self.pool)
        .await?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS symptom_ayurvedic_indications (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                symptom_id TEXT NOT NULL,
                sanskrit_term TEXT NOT NULL,
                iast_term TEXT NOT NULL,
                english_concept TEXT NOT NULL,
                dosha_associations_json TEXT NOT NULL,
                association_type TEXT NOT NULL,
                source TEXT NOT NULL,
                verification_status TEXT NOT NULL,
                handoff_note TEXT NOT NULL,
                FOREIGN KEY (symptom_id) REFERENCES symptoms(symptom_id) ON DELETE CASCADE,
                UNIQUE (symptom_id, sanskrit_term)
            );
            "#,
        )
        .execute(&self.pool)
        .await?;

        sqlx::query("CREATE INDEX IF NOT EXISTS idx_symptoms_category ON symptoms(category)")
            .execute(&self.pool)
            .await?;
        sqlx::query(
            "CREATE INDEX IF NOT EXISTS idx_symptom_terms_lang_norm ON symptom_terms(language, normalized_term)",
        )
        .execute(&self.pool)
        .await?;
        sqlx::query(
            "CREATE INDEX IF NOT EXISTS idx_symptom_cond_sym_id ON symptom_condition_mappings(symptom_id)",
        )
        .execute(&self.pool)
        .await?;
        sqlx::query(
            "CREATE INDEX IF NOT EXISTS idx_symptom_ayur_sym_id ON symptom_ayurvedic_indications(symptom_id)",
        )
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    pub async fn ensure_session(
        &self,
        conversation_id: Option<&str>,
    ) -> Result<String, sqlx::Error> {
        let cid = match conversation_id {
            Some(s) if !s.trim().is_empty() => s.trim().to_string(),
            _ => format!("conv_{}", &Uuid::new_v4().simple().to_string()[..12]),
        };
        let now = Utc::now().to_rfc3339();
        sqlx::query(
            "INSERT OR IGNORE INTO conversations (conversation_id, created_at) VALUES (?, ?)",
        )
        .bind(&cid)
        .bind(&now)
        .execute(&self.pool)
        .await?;
        Ok(cid)
    }

    pub async fn append_turn(
        &self,
        conversation_id: &str,
        role: &str,
        content: &str,
    ) -> Result<(), sqlx::Error> {
        self.append_turn_with_metadata(conversation_id, role, content, None)
            .await
    }

    pub async fn append_turn_with_metadata(
        &self,
        conversation_id: &str,
        role: &str,
        content: &str,
        metadata: Option<&serde_json::Value>,
    ) -> Result<(), sqlx::Error> {
        self.ensure_session(Some(conversation_id)).await?;
        let now = Utc::now().to_rfc3339();
        let meta_str = metadata.and_then(|v| serde_json::to_string(v).ok());
        sqlx::query(
            "INSERT INTO conversation_messages (conversation_id, role, content, created_at, metadata_json) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(conversation_id)
        .bind(role)
        .bind(content)
        .bind(&now)
        .bind(meta_str)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn get_messages(
        &self,
        conversation_id: &str,
    ) -> Result<Vec<ChatMessage>, sqlx::Error> {
        let rows = sqlx::query(
            "SELECT role, content FROM conversation_messages WHERE conversation_id = ? ORDER BY id ASC LIMIT 60",
        )
        .bind(conversation_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|r| ChatMessage {
                role: r.get::<String, _>("role"),
                content: r.get::<String, _>("content"),
            })
            .collect())
    }

    pub async fn get_rich_messages(
        &self,
        conversation_id: &str,
    ) -> Result<Vec<RichChatMessage>, sqlx::Error> {
        let rows = sqlx::query(
            "SELECT role, content, created_at, metadata_json FROM conversation_messages WHERE conversation_id = ? ORDER BY id ASC LIMIT 60",
        )
        .bind(conversation_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|r| {
                let raw_meta: Option<String> = r.get("metadata_json");
                let metadata =
                    raw_meta.and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok());
                RichChatMessage {
                    role: r.get::<String, _>("role"),
                    content: r.get::<String, _>("content"),
                    created_at: r.get::<String, _>("created_at"),
                    metadata,
                }
            })
            .collect())
    }

    pub async fn set_last_analysis_context(
        &self,
        conversation_id: &str,
        ctx: &SessionAnalysisContext,
    ) -> Result<(), sqlx::Error> {
        self.ensure_session(Some(conversation_id)).await?;
        let json_str = serde_json::to_string(ctx).unwrap_or_default();
        sqlx::query("UPDATE conversations SET last_analysis_context = ? WHERE conversation_id = ?")
            .bind(json_str)
            .bind(conversation_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn get_last_analysis_context(
        &self,
        conversation_id: &str,
    ) -> Result<Option<SessionAnalysisContext>, sqlx::Error> {
        let row = sqlx::query(
            "SELECT last_analysis_context FROM conversations WHERE conversation_id = ?",
        )
        .bind(conversation_id)
        .fetch_optional(&self.pool)
        .await?;
        let Some(r) = row else {
            return Ok(None);
        };
        let raw: Option<String> = r.get("last_analysis_context");
        Ok(raw.and_then(|s| serde_json::from_str::<SessionAnalysisContext>(&s).ok()))
    }

    pub async fn clear_session(&self, conversation_id: &str) -> Result<(), sqlx::Error> {
        sqlx::query("DELETE FROM conversation_messages WHERE conversation_id = ?")
            .bind(conversation_id)
            .execute(&self.pool)
            .await?;
        sqlx::query("DELETE FROM conversations WHERE conversation_id = ?")
            .bind(conversation_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Idempotently import or update the standardized multilingual symptom catalog in SQLite.
    /// Safe to invoke repeatedly without creating duplicate records or touching conversation tables.
    pub async fn sync_symptom_catalog(
        &self,
        catalog: &SymptomCatalog,
    ) -> Result<usize, sqlx::Error> {
        let now = Utc::now().to_rfc3339();
        let handoff_note = "Symptom-level traditional association only. Pass symptom_id to Pranithi's Ayurvedic Knowledge Engine for formulation, dosage, and safety evaluation.";
        let mut tx = self.pool.begin().await?;

        for sym in &catalog.symptoms {
            sqlx::query(
                r#"
                INSERT INTO symptoms (
                    symptom_id, canonical_name, dataset_key, category, description,
                    severity_hint, is_red_flag_indicator, is_ambiguous_when_isolated,
                    source, verification_status, updated_at
                )
                VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                ON CONFLICT(symptom_id) DO UPDATE SET
                    canonical_name = excluded.canonical_name,
                    dataset_key = excluded.dataset_key,
                    category = excluded.category,
                    description = excluded.description,
                    severity_hint = excluded.severity_hint,
                    is_red_flag_indicator = excluded.is_red_flag_indicator,
                    is_ambiguous_when_isolated = excluded.is_ambiguous_when_isolated,
                    source = excluded.source,
                    verification_status = excluded.verification_status,
                    updated_at = excluded.updated_at
                "#,
            )
            .bind(&sym.symptom_id)
            .bind(&sym.canonical_name)
            .bind(&sym.dataset_key)
            .bind(&sym.category)
            .bind(&sym.description)
            .bind(&sym.severity_hint)
            .bind(i64::from(sym.is_red_flag_indicator))
            .bind(i64::from(sym.is_ambiguous_when_isolated))
            .bind(&sym.source)
            .bind(&sym.verification_status)
            .bind(&now)
            .execute(&mut *tx)
            .await?;

            for cm in &sym.related_conditions {
                sqlx::query(
                    r#"
                    INSERT INTO symptom_condition_mappings (
                        symptom_id, condition_name, condition_category,
                        urgency_level, relationship_type, source, verification_status
                    )
                    VALUES (?, ?, ?, ?, ?, ?, ?)
                    ON CONFLICT(symptom_id, condition_name) DO UPDATE SET
                        condition_category = excluded.condition_category,
                        urgency_level = excluded.urgency_level,
                        relationship_type = excluded.relationship_type,
                        source = excluded.source,
                        verification_status = excluded.verification_status
                    "#,
                )
                .bind(&sym.symptom_id)
                .bind(&cm.condition_name)
                .bind(&cm.condition_category)
                .bind(&cm.urgency_level)
                .bind(&cm.relationship_type)
                .bind(&sym.source)
                .bind(&sym.verification_status)
                .execute(&mut *tx)
                .await?;
            }

            for ind in &sym.ayurvedic_indications {
                let doshas =
                    serde_json::to_string(&ind.dosha_associations).unwrap_or_else(|_| "[]".into());
                sqlx::query(
                    r#"
                    INSERT INTO symptom_ayurvedic_indications (
                        symptom_id, sanskrit_term, iast_term, english_concept,
                        dosha_associations_json, association_type, source,
                        verification_status, handoff_note
                    )
                    VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
                    ON CONFLICT(symptom_id, sanskrit_term) DO UPDATE SET
                        iast_term = excluded.iast_term,
                        english_concept = excluded.english_concept,
                        dosha_associations_json = excluded.dosha_associations_json,
                        association_type = excluded.association_type,
                        source = excluded.source,
                        verification_status = excluded.verification_status,
                        handoff_note = excluded.handoff_note
                    "#,
                )
                .bind(&sym.symptom_id)
                .bind(&ind.sanskrit_term)
                .bind(&ind.iast_term)
                .bind(&ind.english_concept)
                .bind(&doshas)
                .bind(&ind.association_type)
                .bind(&ind.source)
                .bind(&ind.verification_status)
                .bind(handoff_note)
                .execute(&mut *tx)
                .await?;
            }
        }

        for term in &catalog.indexed_terms {
            sqlx::query(
                r#"
                INSERT OR IGNORE INTO symptom_terms (
                    symptom_id, language, term, term_type, normalized_term
                )
                VALUES (?, ?, ?, ?, ?)
                "#,
            )
            .bind(&term.symptom_id)
            .bind(&term.language)
            .bind(&term.term)
            .bind(&term.term_type)
            .bind(&term.normalized)
            .execute(&mut *tx)
            .await?;
        }

        tx.commit().await?;
        Ok(catalog.symptoms.len())
    }

    pub async fn db_symptom_stats(&self) -> Result<serde_json::Value, sqlx::Error> {
        let symptoms_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM symptoms")
            .fetch_one(&self.pool)
            .await?;
        let terms_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM symptom_terms")
            .fetch_one(&self.pool)
            .await?;
        let conditions_count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM symptom_condition_mappings")
                .fetch_one(&self.pool)
                .await?;
        let indications_count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM symptom_ayurvedic_indications")
                .fetch_one(&self.pool)
                .await?;
        Ok(serde_json::json!({
            "symptoms": symptoms_count,
            "symptom_terms": terms_count,
            "condition_mappings": conditions_count,
            "ayurvedic_indications": indications_count,
        }))
    }

    pub async fn db_get_symptom_by_id(
        &self,
        symptom_id: &str,
    ) -> Result<Option<StandardizedSymptom>, sqlx::Error> {
        let key = symptom_id.trim().to_ascii_uppercase();
        let row = sqlx::query(
            r#"
            SELECT symptom_id, canonical_name, dataset_key, category, description,
                   severity_hint, is_red_flag_indicator, is_ambiguous_when_isolated,
                   source, verification_status
            FROM symptoms WHERE symptom_id = ?
            "#,
        )
        .bind(&key)
        .fetch_optional(&self.pool)
        .await?;

        let Some(r) = row else {
            return Ok(None);
        };

        let term_rows = sqlx::query(
            "SELECT language, term, term_type FROM symptom_terms WHERE symptom_id = ? ORDER BY id ASC",
        )
        .bind(&key)
        .fetch_all(&self.pool)
        .await?;

        let mut langs = SymptomLanguageBundle::default();
        for tr in term_rows {
            let lang: String = tr.get("language");
            let term: String = tr.get("term");
            let ttype: String = tr.get("term_type");
            let entry: &mut LanguageEntry = match lang.as_str() {
                "en" => &mut langs.en,
                "te" => &mut langs.te,
                "hi" => &mut langs.hi,
                _ => continue,
            };
            match ttype.as_str() {
                "primary" => entry.term = term,
                "synonym" => entry.synonyms.push(term),
                "transliteration" => entry.transliterations.push(term),
                "spelling_variant" => entry.spelling_variants.push(term),
                _ => {}
            }
        }

        let cond_rows = sqlx::query(
            "SELECT condition_name, condition_category, urgency_level, relationship_type FROM symptom_condition_mappings WHERE symptom_id = ? ORDER BY id ASC",
        )
        .bind(&key)
        .fetch_all(&self.pool)
        .await?;
        let related_conditions = cond_rows
            .into_iter()
            .map(|cr| ConditionMapping {
                condition_name: cr.get("condition_name"),
                condition_category: cr.get("condition_category"),
                urgency_level: cr.get("urgency_level"),
                relationship_type: cr.get("relationship_type"),
            })
            .collect();

        let ind_rows = sqlx::query(
            "SELECT sanskrit_term, iast_term, english_concept, dosha_associations_json, association_type, source, verification_status FROM symptom_ayurvedic_indications WHERE symptom_id = ? ORDER BY id ASC",
        )
        .bind(&key)
        .fetch_all(&self.pool)
        .await?;
        let ayurvedic_indications = ind_rows
            .into_iter()
            .map(|ir| {
                let raw_doshas: String = ir.get("dosha_associations_json");
                let dosha_associations =
                    serde_json::from_str::<Vec<String>>(&raw_doshas).unwrap_or_default();
                AyurvedicIndication {
                    sanskrit_term: ir.get("sanskrit_term"),
                    iast_term: ir.get("iast_term"),
                    english_concept: ir.get("english_concept"),
                    dosha_associations,
                    association_type: ir.get("association_type"),
                    source: ir.get("source"),
                    verification_status: ir.get("verification_status"),
                }
            })
            .collect();

        Ok(Some(StandardizedSymptom {
            symptom_id: r.get("symptom_id"),
            canonical_name: r.get("canonical_name"),
            dataset_key: r.get("dataset_key"),
            category: r.get("category"),
            description: r.get("description"),
            severity_hint: r.get("severity_hint"),
            is_red_flag_indicator: r.get::<i64, _>("is_red_flag_indicator") != 0,
            is_ambiguous_when_isolated: r.get::<i64, _>("is_ambiguous_when_isolated") != 0,
            languages: langs,
            related_condition_categories: Vec::new(),
            related_conditions,
            ayurvedic_indications,
            source: r.get("source"),
            verification_status: r.get("verification_status"),
        }))
    }
}
