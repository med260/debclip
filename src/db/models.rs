use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClipboardEntry {
    pub id: i64,
    pub content_hash: String,
    pub content_type: String,
    pub text_content: Option<String>,
    pub image_path: Option<String>,
    pub pinned: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClipboardEntryPreview {
    pub id: i64,
    pub content_type: String,
    pub preview: String,
    pub pinned: bool,
    pub created_at: String,
}
