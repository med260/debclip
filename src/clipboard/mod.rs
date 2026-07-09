pub mod wayland;
pub mod x11;

use anyhow::Result;

#[derive(Debug, Clone, PartialEq)]
pub enum ContentType {
    Text,
    Image,
    Empty,
}

pub trait ClipboardBackend: Send + Sync {
    fn get_text(&self) -> Result<String>;
    fn get_image(&self) -> Result<Option<Vec<u8>>>;
    fn set_text(&self, text: &str) -> Result<()>;
    fn set_image(&self, data: &[u8]) -> Result<()>;
    fn content_type(&self) -> Result<ContentType>;
    fn content_hash(&self) -> Result<Option<String>>;
}

pub fn detect_backend() -> Result<Box<dyn ClipboardBackend>> {
    let session = std::env::var("XDG_SESSION_TYPE")
        .unwrap_or_else(|_| "x11".into())
        .to_lowercase();

    if session == "wayland" {
        Ok(Box::new(wayland::WaylandClipboard::new()?))
    } else {
        Ok(Box::new(x11::X11Clipboard::new()?))
    }
}
