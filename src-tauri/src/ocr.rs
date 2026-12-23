//! Text recognition types. Results stay in memory. The `Recognizer` trait keeps
//! the engine swappable for a local model later.

pub use crate::platform::ocr::Engine;

/// One recognized line plus its bounding box (in the *original* image's pixel
/// coordinates, before the 2x upscale).
#[derive(Clone, Debug)]
pub struct OcrLineBox {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// Swappable recognition interface.
pub trait Recognizer: Send + Sync {
    fn recognize(
        &self,
        pixels: &[u8],
        width: i32,
        height: i32,
    ) -> Result<Vec<OcrLineBox>, String>;
    fn available_languages(&self) -> Result<Vec<String>, String>;
}
