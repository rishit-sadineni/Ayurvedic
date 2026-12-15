//! SQLx SQLite persistence for conversations, follow-up context, and analysis metadata.

use std::path::Path;
use std::str::FromStr;

use chrono::Utc;
use serde::{Deserialize, Serialize};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
use sqlx::{Row, SqlitePool};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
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
        let db_url = format!("sqlite://{}", sqlite_path.to_string_lossy().replace('\\', "/"));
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
                FOREIGN KEY (conversation_id) REFERENCES conversations(conversation_id) ON DELETE CASCADE
            );
            "#,
        )
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    pub async fn ensure_session(&self, conversation_id: Option<&str>) -> Result<String, sqlx::Error> {
        let cid = match conversation_id {
            Some(s) if !s.trim().is_empty() => s.trim().to_string(),
            _ => format!("conv_{}", &Uuid::new_v4().simple().to_string()[..12]),
        };
        let now = Utc::now().to_rfc3339();
        sqlx::query("INSERT OR IGNORE INTO conversations (conversation_id, created_at) VALUES (?, ?)")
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
        self.ensure_session(Some(conversation_id)).await?;
        let now = Utc::now().to_rfc3339();
        sqlx::query(
            "INSERT INTO conversation_messages (conversation_id, role, content, created_at) VALUES (?, ?, ?, ?)",
        )
        .bind(conversation_id)
        .bind(role)
        .bind(content)
        .bind(&now)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn get_messages(&self, conversation_id: &str) -> Result<Vec<ChatMessage>, sqlx::Error> {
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
        let row = sqlx::query("SELECT last_analysis_context FROM conversations WHERE conversation_id = ?")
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
}
