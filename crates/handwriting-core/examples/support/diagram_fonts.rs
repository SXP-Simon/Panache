//! Share decoded fonts across samples while resolving fallback coverage per diagram.
use handwriting_core::{FontBook, Result};
use std::{
    collections::HashMap,
    fs,
    path::Path,
    sync::{Arc, LazyLock, Mutex},
};

fn load(name: &str) -> Result<Arc<fontdue::Font>> {
    static FONTS: LazyLock<Mutex<HashMap<String, Arc<fontdue::Font>>>> =
        LazyLock::new(Mutex::default);
    let mut fonts = FONTS.lock().unwrap();
    if let Some(font) = fonts.get(name) {
        return Ok(font.clone());
    }
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets");
    let bytes = fs::read(dir.join(name))
        .map_err(|e| handwriting_core::Error::new("read_font", format!("{name}: {e}")))?;
    let font = FontBook::load(&bytes)?;
    fonts.insert(name.to_owned(), font.clone());
    Ok(font)
}

pub fn for_text(name: &str, text: &str) -> Result<FontBook> {
    FontBook::with_text_fallbacks(load(name)?, text, |name| load(name).map(Some))
}
