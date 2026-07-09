pub mod models;

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use rusqlite::Connection;
use sha2::{Digest, Sha256};

const MAX_PREVIEW_LENGTH: usize = 80;

pub struct ClipboardDB {
    conn: Connection,
    max_history: usize,
    images_dir: PathBuf,
}

impl ClipboardDB {
    pub fn new(max_history: usize) -> Result<Self> {
        let db_path = Self::db_path();
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent).context("Failed to create db directory")?;
        }
        let images_dir = Self::images_dir();
        std::fs::create_dir_all(&images_dir).context("Failed to create images directory")?;

        let conn = Connection::open(&db_path).context("Failed to open database")?;
        conn.execute_batch(
            "PRAGMA journal_mode=WAL;
             PRAGMA foreign_keys=ON;",
        )
        .context("Failed to set pragmas")?;

        let db = Self {
            conn,
            max_history,
            images_dir,
        };
        db.create_table()?;
        Ok(db)
    }

    fn db_path() -> PathBuf {
        dirs::data_dir()
            .unwrap_or_else(|| PathBuf::from("/tmp"))
            .join("debclip")
            .join("history.db")
    }

    fn images_dir() -> PathBuf {
        dirs::data_dir()
            .unwrap_or_else(|| PathBuf::from("/tmp"))
            .join("debclip")
            .join("images")
    }

    fn create_table(&self) -> Result<()> {
        self.conn
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS clipboard_history (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                content_hash TEXT NOT NULL UNIQUE,
                type TEXT NOT NULL DEFAULT 'text',
                text_content TEXT,
                image_path TEXT,
                pinned INTEGER NOT NULL DEFAULT 0,
                created_at TEXT DEFAULT (datetime('now'))
            );
            CREATE INDEX IF NOT EXISTS idx_content_hash
                ON clipboard_history(content_hash);
            CREATE INDEX IF NOT EXISTS idx_pinned
                ON clipboard_history(pinned);
            CREATE INDEX IF NOT EXISTS idx_created_at
                ON clipboard_history(created_at);",
            )
            .context("Failed to create table")?;
        Ok(())
    }

    // ── Public API ────────────────────────────────────────────────────

    pub fn add_entry(&self, content: &[u8], content_type: &str) -> Result<Option<i64>> {
        let hash = Sha256::digest(content);
        let hash_hex = hex::encode(hash);

        let (text_content, image_path) = match content_type {
            "text" => {
                let text = String::from_utf8_lossy(content).to_string();
                (Some(text), None)
            }
            "image" => {
                let path = self.save_image(content, &hash_hex)?;
                (None, Some(path))
            }
            _ => anyhow::bail!("Unknown content type: {content_type}"),
        };

        self.conn
            .execute(
                "INSERT OR IGNORE INTO clipboard_history
                 (content_hash, type, text_content, image_path)
                 VALUES (?1, ?2, ?3, ?4)",
                rusqlite::params![hash_hex, content_type, text_content, image_path],
            )
            .context("Failed to insert entry")?;

        if self.conn.changes() > 0 {
            self.trim_history()?;
            Ok(Some(self.conn.last_insert_rowid()))
        } else {
            Ok(None)
        }
    }

    pub fn get_history(&self, search: &str) -> Result<Vec<models::ClipboardEntryPreview>> {
        let mut stmt = if search.is_empty() {
            self.conn
                .prepare(
                    "SELECT id, type, text_content, image_path, pinned, created_at
                     FROM clipboard_history
                     ORDER BY pinned DESC, id DESC",
                )
                .context("Failed to prepare history query")?
        } else {
            self.conn
                .prepare(
                    "SELECT id, type, text_content, image_path, pinned, created_at
                     FROM clipboard_history
                     WHERE text_content LIKE ?1
                     ORDER BY pinned DESC, id DESC",
                )
                .context("Failed to prepare search query")?
        };

        let rows = if search.is_empty() {
            stmt.query_map([], Self::row_to_preview)?
        } else {
            stmt.query_map(
                rusqlite::params![format!("%{}%", search)],
                Self::row_to_preview,
            )?
        };

        let mut results = Vec::new();
        for row in rows {
            results.push(row.context("Failed to read row")?);
        }
        Ok(results)
    }

    pub fn get_entry(&self, id: i64) -> Result<Option<models::ClipboardEntry>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, content_hash, type, text_content, image_path, pinned, created_at
                 FROM clipboard_history WHERE id = ?1",
            )
            .context("Failed to prepare get_entry")?;

        let mut rows = stmt
            .query_map(rusqlite::params![id], |row| {
                Ok(models::ClipboardEntry {
                    id: row.get(0)?,
                    content_hash: row.get(1)?,
                    content_type: row.get(2)?,
                    text_content: row.get(3)?,
                    image_path: row.get(4)?,
                    pinned: row.get::<_, i32>(5)? != 0,
                    created_at: row.get(6)?,
                })
            })
            .context("Failed to query entry")?;

        match rows.next() {
            Some(Ok(entry)) => Ok(Some(entry)),
            Some(Err(e)) => Err(e).context("Failed to read entry"),
            None => Ok(None),
        }
    }

    pub fn read_image_data(&self, image_path: &str) -> Result<Option<Vec<u8>>> {
        let path = Path::new(image_path);
        if path.exists() {
            Ok(Some(
                std::fs::read(path).context("Failed to read image file")?,
            ))
        } else {
            Ok(None)
        }
    }

    pub fn toggle_pin(&self, id: i64) -> Result<bool> {
        let affected = self
            .conn
            .execute(
                "UPDATE clipboard_history
                 SET pinned = CASE WHEN pinned = 0 THEN 1 ELSE 0 END
                 WHERE id = ?1",
                rusqlite::params![id],
            )
            .context("Failed to toggle pin")?;
        Ok(affected > 0)
    }

    pub fn delete_entry(&self, id: i64) -> Result<bool> {
        let entry = self.get_entry(id)?;
        if let Some(e) = entry {
            if e.content_type == "image" {
                if let Some(ref path) = e.image_path {
                    let _ = std::fs::remove_file(path);
                }
            }
            self.conn
                .execute(
                    "DELETE FROM clipboard_history WHERE id = ?1",
                    rusqlite::params![id],
                )
                .context("Failed to delete entry")?;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    pub fn clear_all(&self) -> Result<()> {
        self.conn
            .execute("DELETE FROM clipboard_history", [])
            .context("Failed to clear history")?;

        if self.images_dir.exists() {
            for entry in std::fs::read_dir(&self.images_dir)
                .context("Failed to read images directory")?
                .flatten()
            {
                let path = entry.path();
                if path.extension().is_some_and(|e| e == "png") {
                    let _ = std::fs::remove_file(&path);
                }
            }
        }
        Ok(())
    }

    pub fn count(&self) -> Result<i64> {
        let count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM clipboard_history", [], |row| {
                row.get(0)
            })
            .context("Failed to count entries")?;
        Ok(count)
    }

    pub fn close(&self) {
        // Connection is closed on Drop
    }

    // ── Internal helpers ──────────────────────────────────────────────

    fn save_image(&self, data: &[u8], hash: &str) -> Result<String> {
        let path = self.images_dir.join(format!("{hash}.png"));
        if !path.exists() {
            std::fs::write(&path, data).context("Failed to save image file")?;
        }
        Ok(path.to_string_lossy().to_string())
    }

    fn trim_history(&self) -> Result<()> {
        self.conn
            .execute(
                "DELETE FROM clipboard_history
                 WHERE pinned = 0 AND id NOT IN (
                     SELECT id FROM clipboard_history
                     WHERE pinned = 0
                     ORDER BY id DESC
                     LIMIT ?1
                 )",
                rusqlite::params![self.max_history as i64],
            )
            .context("Failed to trim history")?;
        Ok(())
    }

    fn row_to_preview(row: &rusqlite::Row<'_>) -> rusqlite::Result<models::ClipboardEntryPreview> {
        let content_type: String = row.get(1)?;
        let preview = match content_type.as_str() {
            "text" => {
                let text: Option<String> = row.get(2)?;
                match text {
                    Some(t) => {
                        let oneline = t.replace('\n', " ");
                        if oneline.len() > MAX_PREVIEW_LENGTH {
                            format!("{}...", &oneline[..MAX_PREVIEW_LENGTH])
                        } else {
                            oneline
                        }
                    }
                    None => String::new(),
                }
            }
            "image" => "[Image]".to_string(),
            _ => String::new(),
        };

        Ok(models::ClipboardEntryPreview {
            id: row.get(0)?,
            content_type,
            preview,
            pinned: row.get::<_, i32>(4)? != 0,
            created_at: row.get(5)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_db() -> ClipboardDB {
        // Use in-memory database for tests
        let db = ClipboardDB {
            conn: Connection::open_in_memory().unwrap(),
            max_history: 100,
            images_dir: std::env::temp_dir().join("debclip_test_images"),
        };
        db.create_table().unwrap();
        db
    }

    #[test]
    fn test_add_and_count() {
        let db = test_db();
        assert_eq!(db.count().unwrap(), 0);

        let id = db.add_entry(b"hello world", "text").unwrap().unwrap();
        assert!(id > 0);
        assert_eq!(db.count().unwrap(), 1);
    }

    #[test]
    fn test_deduplicate() {
        let db = test_db();
        let id1 = db.add_entry(b"duplicate", "text").unwrap();
        let id2 = db.add_entry(b"duplicate", "text").unwrap();
        assert!(id1.is_some());
        assert!(id2.is_none());
        assert_eq!(db.count().unwrap(), 1);
    }

    #[test]
    fn test_get_history() {
        let db = test_db();
        db.add_entry(b"first entry", "text").unwrap();
        db.add_entry(b"second entry", "text").unwrap();

        let history = db.get_history("").unwrap();
        assert_eq!(history.len(), 2);
        // Most recent first
        assert!(history[0].preview.contains("second"));
        assert!(history[1].preview.contains("first"));
    }

    #[test]
    fn test_search() {
        let db = test_db();
        db.add_entry(b"apple pie", "text").unwrap();
        db.add_entry(b"banana bread", "text").unwrap();
        db.add_entry(b"cherry tart", "text").unwrap();

        let results = db.get_history("apple").unwrap();
        assert_eq!(results.len(), 1);

        let results = db.get_history("bread").unwrap();
        assert_eq!(results.len(), 1);

        let results = db.get_history("zzz").unwrap();
        assert_eq!(results.len(), 0);
    }

    #[test]
    fn test_get_entry() {
        let db = test_db();
        let id = db.add_entry(b"test entry", "text").unwrap().unwrap();
        let entry = db.get_entry(id).unwrap().unwrap();
        assert_eq!(entry.content_type, "text");
        assert_eq!(entry.text_content.unwrap(), "test entry");
        assert!(!entry.pinned);
    }

    #[test]
    fn test_toggle_pin() {
        let db = test_db();
        let id = db.add_entry(b"pin me", "text").unwrap().unwrap();

        assert!(db.toggle_pin(id).unwrap());
        let entry = db.get_entry(id).unwrap().unwrap();
        assert!(entry.pinned);

        assert!(db.toggle_pin(id).unwrap());
        let entry = db.get_entry(id).unwrap().unwrap();
        assert!(!entry.pinned);
    }

    #[test]
    fn test_delete_entry() {
        let db = test_db();
        let id = db.add_entry(b"delete me", "text").unwrap().unwrap();
        assert_eq!(db.count().unwrap(), 1);

        assert!(db.delete_entry(id).unwrap());
        assert_eq!(db.count().unwrap(), 0);

        assert!(!db.delete_entry(999).unwrap());
    }

    #[test]
    fn test_clear_all() {
        let db = test_db();
        db.add_entry(b"one", "text").unwrap();
        db.add_entry(b"two", "text").unwrap();
        db.add_entry(b"three", "text").unwrap();
        assert_eq!(db.count().unwrap(), 3);

        db.clear_all().unwrap();
        assert_eq!(db.count().unwrap(), 0);
    }

    #[test]
    fn test_trim_history() {
        let db = ClipboardDB {
            conn: Connection::open_in_memory().unwrap(),
            max_history: 3,
            images_dir: std::env::temp_dir().join("debclip_test_trim"),
        };
        db.create_table().unwrap();

        db.add_entry(b"a", "text").unwrap();
        db.add_entry(b"b", "text").unwrap();
        db.add_entry(b"c", "text").unwrap();
        db.add_entry(b"d", "text").unwrap();
        db.add_entry(b"e", "text").unwrap();

        assert_eq!(db.count().unwrap(), 3);

        let history = db.get_history("").unwrap();
        // Should have d, e and one of a,b,c (pinned desc, id desc)
        assert!(history.iter().any(|h| h.preview == "d"));
        assert!(history.iter().any(|h| h.preview == "e"));
    }

    #[test]
    fn test_pinned_survives_trim() {
        let db = ClipboardDB {
            conn: Connection::open_in_memory().unwrap(),
            max_history: 2,
            images_dir: std::env::temp_dir().join("debclip_test_pinned"),
        };
        db.create_table().unwrap();

        let id = db.add_entry(b"keep me", "text").unwrap().unwrap();
        db.toggle_pin(id).unwrap();

        db.add_entry(b"b", "text").unwrap();
        db.add_entry(b"c", "text").unwrap();
        db.add_entry(b"d", "text").unwrap();

        assert_eq!(db.count().unwrap(), 3); // pinned + 2 newest
    }

    #[test]
    fn test_preview_truncation() {
        let db = test_db();
        let long_text = "a".repeat(200);
        db.add_entry(long_text.as_bytes(), "text").unwrap();

        let history = db.get_history("").unwrap();
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].preview.len(), MAX_PREVIEW_LENGTH + 3); // 80 + "..."
        assert!(history[0].preview.ends_with("..."));
    }
}
