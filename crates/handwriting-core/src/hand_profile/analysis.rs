use super::{Fit, Profile};
use crate::{Cancellation, Error, Limits, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::HashMap, fs::File, io::Read, path::Path};

#[derive(Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "local-fonts", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    #[default]
    Sheet,
    Notes,
    Guided,
}

pub struct Options {
    pub mode: Mode,
    pub target_size: u16,
}

#[derive(Serialize)]
pub struct Candidate {
    pub font: String,
    pub fit: Fit,
    pub changes: Value,
}

#[derive(Serialize)]
pub struct Analysis {
    pub version: u8,
    pub mode: Mode,
    pub measurements: Profile,
    pub candidates: Vec<Candidate>,
    pub changes: Value,
    pub guidance: &'static str,
}

impl Options {
    pub fn from_fields(fields: &HashMap<String, String>) -> Result<Self> {
        let mode = match fields.get("mode").map(String::as_str).unwrap_or("sheet") {
            "sheet" => Mode::Sheet,
            "notes" => Mode::Notes,
            "guided" => Mode::Guided,
            _ => {
                return Err(Error::new(
                    "invalid_parameter",
                    "mode must be sheet, notes or guided",
                ));
            }
        };
        let target_size = fields
            .get("target_size")
            .map(|s| s.parse())
            .transpose()
            .map_err(|_| Error::new("invalid_parameter", "target_size must be 16..180 px"))?
            .unwrap_or(48);
        Ok(Self { mode, target_size })
    }

    /// The caller supplies only names enumerated from the bundled asset directory.
    /// Read at most one face at a time. Never cache images or return their location.
    pub fn analyze(
        &self,
        bytes: &[u8],
        font_dir: &Path,
        fonts: &[String],
        limits: &Limits,
        cancel: &Cancellation,
    ) -> Result<Analysis> {
        if !(16..=180).contains(&self.target_size) {
            return Err(Error::new(
                "invalid_parameter",
                "target_size must be 16..180 px",
            ));
        }
        let measurements = Profile::read_mode(bytes, self.mode, limits, cancel)?;
        let mut ranked = Vec::new();
        const FONT_LIMIT: u64 = 32 * 1024 * 1024;
        for name in fonts.iter().take(32) {
            cancel.check()?;
            if Path::new(name).file_name().and_then(|s| s.to_str()) != Some(name.as_str()) {
                continue;
            }
            let Ok(file) = File::open(font_dir.join(name)) else {
                continue;
            };
            if !file
                .metadata()
                .is_ok_and(|m| m.is_file() && m.len() <= FONT_LIMIT)
            {
                continue;
            }
            let mut data = Vec::new();
            if file.take(FONT_LIMIT + 1).read_to_end(&mut data).is_err()
                || data.len() > FONT_LIMIT as usize
            {
                continue;
            }
            if let Some(fit) = measurements.compare_font(&data) {
                ranked.push((name, fit));
            }
        }
        cancel.check()?;
        ranked.sort_by(|a, b| a.1.error.total_cmp(&b.1.error).then_with(|| a.0.cmp(b.0)));
        let candidates: Vec<_> = ranked
            .into_iter()
            .take(3)
            .map(|(name, fit)| {
                let changes = self.changes(&measurements, name, &fit);
                Candidate {
                    font: name.clone(),
                    fit,
                    changes,
                }
            })
            .collect();
        let changes = candidates
            .first()
            .ok_or_else(|| {
                Error::new(
                    "invalid_font",
                    "No bundled font covers the reference characters",
                )
            })?
            .changes
            .clone();
        let guidance = if self.mode == Mode::Notes {
            "Approximate spacing and proportions of separated ink groups. No text recognition or writer identification. Review in preview."
        } else {
            "Based on proportions, not handwriting identity. Review spacing and ink in preview."
        };
        Ok(Analysis {
            version: 1,
            mode: self.mode,
            measurements,
            candidates,
            changes,
            guidance,
        })
    }

    fn changes(&self, p: &Profile, name: &str, fit: &Fit) -> Value {
        let size = f32::from(self.target_size);
        let scale = size / fit.pixels_per_em;
        let [r, g, b] = p.ink_rgb;
        let tenths = |x: f32| f64::from((x * 10.).round()) / 10.;
        // Grid pitch overstates ordinary running-text spacing.
        let spacing = (p.pitch_x_px * scale - fit.advance_em * size)
            * if self.mode == Mode::Notes { 1. } else { 0.35 };
        json!({
            "font":name,"font_size":size,"ink":format!("#{r:02x}{g:02x}{b:02x}"),
            "word_spacing":tenths(spacing.clamp(0.,size*0.14)),
            "line_spacing":(p.pitch_y_px*scale).clamp(size*1.25,size*2.25).round(),
            "font_size_sigma":tenths((p.size_sigma_px*scale).min(size*0.055)),
            "perturb_y_sigma":tenths((p.baseline_sigma_px*scale).min(size*0.06)),
            "perturb_theta_sigma":f64::from((p.angle_sigma_rad.min(0.08)*1000.).round())/1000.,
            "ink_thickness":tenths(((p.stroke_px*scale-size*0.055)*0.5).clamp(-0.7,0.7))
        })
    }
}
