//! 跨平台生成核心；2026-10-12：不依赖 HTTP、Flutter 或全局工作目录。
pub mod document;
pub mod export;
pub mod export_blur;
pub mod fine_edit;
pub mod fonts;
pub mod generation;
pub mod hand_profile;
pub mod hand_samples;
pub mod imaging;
pub mod ink_effects;
mod inline_document;
#[cfg(feature = "local-fonts")]
pub mod local_fonts;
pub use inline_document::{
    DocumentUsage, document_usage, review_text, validate as validate_document,
};
mod parameters;
pub mod pdf_page;
pub mod photo;
pub mod render;
pub mod text;
pub use parameters::{LayoutStyle, Limits, MathWritingStyle, PaperPattern, Parameters};
pub use render::{Cancellation, FontBook, RenderRequest, render};
use thiserror::Error;
pub const ENGINE_NAME: &str = "handwriting-core";
pub const ALGORITHM_VERSION: &str = "1";
/// Release builds may share the publication version without changing source files.
pub fn app_version() -> &'static str {
    option_env!("HANDWRITING_BUILD_VERSION")
        .unwrap_or(include_str!("../../../VERSION"))
        .trim()
}
pub fn rendering_available() -> bool {
    true
}
#[derive(Debug, Error)]
#[error("{code}: {message}")]
pub struct Error {
    pub code: &'static str,
    pub message: String,
}
impl Error {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}
pub type Result<T> = std::result::Result<T, Error>;
