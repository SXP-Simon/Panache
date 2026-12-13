use super::Engine;
use anyhow::{Result, ensure};
use handwriting_core::{
    Cancellation, Limits,
    hand_profile::{MAX_BYTES, Mode, Options},
};
use serde_json::Value;
use std::{fs, io::Read, path::PathBuf};

#[derive(serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Sheet {
    /// User-chosen absolute path. Keep dark strokes clear of cell edges.
    path: PathBuf,
    /// Sheet (default) accepts a registered page or a cropped 6x4 grid. Guided is a plain
    /// 6x4 image. Notes estimates spacing on unlabelled, separated lines without OCR.
    #[serde(default)]
    mode: Mode,
    /// Target text size in px. Defaults to 48. Keep it equal to the draft size.
    target_size: Option<u16>,
}

impl Sheet {
    pub(crate) fn measure(self, engine: &Engine, cancel: &Cancellation) -> Result<Value> {
        cancel.check()?;
        ensure!(
            self.path.is_absolute()
                && self
                    .path
                    .extension()
                    .and_then(|v| v.to_str())
                    .is_some_and(|s| ["jpg", "jpeg", "png"]
                        .iter()
                        .any(|e| s.eq_ignore_ascii_case(e))),
            "Choose an absolute PNG or JPEG path"
        );
        let m = fs::metadata(&self.path)?;
        ensure!(
            m.is_file() && m.len() <= MAX_BYTES as u64,
            "Choose a regular image up to 16 MiB"
        );
        let mut bytes = Vec::new();
        fs::File::open(&self.path)?
            .take(MAX_BYTES as u64 + 1)
            .read_to_end(&mut bytes)?;
        let analysis = Options {
            mode: self.mode,
            target_size: self.target_size.unwrap_or(48),
        }
        .analyze(
            &bytes,
            &engine.font_dir,
            &engine.names,
            &Limits::default(),
            cancel,
        )?;
        for candidate in &analysis.candidates {
            crate::controls::merge(
                &Default::default(),
                candidate.changes.as_object().unwrap(),
                &engine.names,
            )?;
        }
        Ok(serde_json::to_value(analysis)?)
    }
}
