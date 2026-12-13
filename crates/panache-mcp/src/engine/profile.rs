use super::Engine;
use anyhow::{Context, Result, ensure};
use handwriting_core::{
    Cancellation,
    hand_profile::{MAX_BYTES, Profile},
};
use serde_json::{Value, json};
use std::{fs, io::Read, path::PathBuf};

#[derive(serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Sheet {
    /// User-chosen absolute path. Keep dark strokes clear of cell edges.
    path: PathBuf,
    /// Target text size in px. Defaults to 48. Keep it equal to the draft size.
    target_size: Option<u16>,
}

impl Sheet {
    fn measure_sheet(&self, cancel: &Cancellation) -> Result<Profile> {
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
            "Choose a regular image up to 4 MiB"
        );
        let mut bytes = Vec::new();
        fs::File::open(&self.path)?
            .take(MAX_BYTES as u64 + 1)
            .read_to_end(&mut bytes)?;
        Ok(Profile::read(&bytes, cancel)?)
    }

    pub(crate) fn measure(self, engine: &Engine, cancel: &Cancellation) -> Result<Value> {
        let size = f32::from(self.target_size.unwrap_or(48));
        ensure!(
            (16.0..=180.).contains(&size),
            "target_size must be 16..180 px"
        );
        let p = self.measure_sheet(cancel)?;
        let mut ranked = Vec::new();
        // Inspect installed bundled faces one at a time without caching full glyphs.
        for name in engine.names.iter().take(32) {
            cancel.check()?;
            let path = engine.font_dir.join(name);
            if fs::metadata(&path)?.len() > 32 * 1024 * 1024 {
                continue;
            }
            if let Some(fit) = p.compare_font(&fs::read(path)?) {
                ranked.push((name, fit));
            }
        }
        ranked.sort_by(|a, b| a.1.error.total_cmp(&b.1.error));
        let (name, fit) = ranked
            .first()
            .context("No matching bundled font covers the sheet")?;
        let scale = size / fit.pixels_per_em;
        let [r, g, b] = p.ink_rgb;
        let tenths = |x: f32| f64::from((x * 10.).round()) / 10.;
        // Cell pitch overstates running-text spacing. Dampen the excess and
        // leave open space between rows for detached marks.
        let spacing = (p.pitch_x_px * scale - fit.advance_em * size) * 0.35;
        let changes = json!({
            "font":name,"font_size":size,"ink":format!("#{r:02x}{g:02x}{b:02x}"),
            "word_spacing":tenths(spacing.clamp(0.,size*0.14)),
            "line_spacing":(p.pitch_y_px*scale).clamp(size*1.25,size*2.25).round(),
            "font_size_sigma":tenths((p.size_sigma_px*scale).min(size*0.055)),
            "perturb_y_sigma":tenths((p.baseline_sigma_px*scale).min(size*0.06)),
            "perturb_theta_sigma":f64::from((p.angle_sigma_rad.min(0.08)*1000.).round())/1000.,
            "ink_thickness":tenths(((p.stroke_px*scale-size*0.055)*0.5).clamp(-0.7,0.7))
        });
        crate::controls::merge(
            &Default::default(),
            changes.as_object().unwrap(),
            &engine.names,
        )?;
        Ok(
            json!({"version":1,"measurements":p,"candidates":ranked.iter().take(3).map(|(name,fit)|json!({"font":name,"fit":fit})).collect::<Vec<_>>(),
            "changes":changes,"guidance":"Based on proportions, not handwriting identity. Review spacing and ink in preview. Send only changes to tune_handwriting to apply."}),
        )
    }
}
