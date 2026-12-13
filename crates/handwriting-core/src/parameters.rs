use crate::fonts::LatinFont;
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct Limits {
    pub max_pixels: u64,
    pub max_text_chars: usize,
    pub max_pages: usize,
    pub max_file_bytes: usize,
    pub max_archive_bytes: u64,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            max_pixels: 16_000_000,
            max_text_chars: 100_000,
            max_pages: 200,
            max_file_bytes: 32 * 1024 * 1024,
            max_archive_bytes: 64 * 1024 * 1024,
        }
    }
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LayoutStyle {
    #[default]
    Standard,
    Homework,
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "local-fonts", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum MathWritingStyle {
    #[default]
    Neat,
    Loose,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaperPattern {
    Grid,
    Dots,
}

fn default_latin_scale() -> u8 {
    100
}

/// Complete struct literals must supply `transparent_background: false` for paper output.
/// For complete pre-camera struct literals, also add `camera: Default::default()`.
/// A struct update using `..Parameters::default()` picks up optional export fields.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Parameters {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hand_samples: Option<crate::hand_samples::HandSamples>,
    /// New captures favor the writer's primary form. Unmarked saved jobs keep
    /// the original non-repeating sequence and round, constant-width strokes.
    #[serde(default)]
    pub sample_blending: bool,
    #[serde(skip)]
    pub png_finish: Option<crate::export_blur::Finish>,
    #[serde(flatten)]
    pub camera: crate::export::CameraInput,
    #[serde(default)]
    pub layout_style: LayoutStyle,
    #[serde(default)]
    pub math_writing_style: MathWritingStyle,
    #[serde(default)]
    pub math_pen_dynamics: bool,
    #[serde(default)]
    pub paper_pattern: Option<PaperPattern>,
    #[serde(default)]
    pub latin_font: Option<LatinFont>,
    #[serde(default)]
    pub latin_digits: bool,
    #[serde(default = "default_latin_scale")]
    pub latin_font_scale: u8,
    #[serde(default)]
    pub first_line_indent: bool,
    #[serde(default)]
    pub monospaced: bool,
    pub font_size: f32,
    pub line_spacing: f32,
    pub word_spacing: f32,
    pub left_margin: f32,
    pub right_margin: f32,
    pub top_margin: f32,
    pub bottom_margin: f32,
    pub line_spacing_sigma: f32,
    #[serde(default)]
    pub writing_rhythm: u8,
    pub font_size_sigma: f32,
    pub word_spacing_sigma: f32,
    #[serde(default)]
    pub optical_spacing: u8,
    pub perturb_x_sigma: f32,
    pub perturb_y_sigma: f32,
    pub perturb_theta_sigma: f32,
    pub strikethrough_probability: f32,
    pub strikethrough_length_sigma: f32,
    pub strikethrough_width_sigma: f32,
    pub strikethrough_angle_sigma: f32,
    pub strikethrough_width: f32,
    pub ink_depth_sigma: f32,
    pub ink_layers: bool,
    #[serde(default)]
    pub illustration_uses_pen: bool,
    #[serde(default)]
    pub transparent_background: bool,
    #[serde(default)]
    pub fine_edit: bool,
    #[serde(default)]
    pub fine_edits: Option<crate::fine_edit::Adjustments>,
    pub ink_opacity: u8,
    pub ink_thickness: f64,
    pub ink_softness: f64,
    /// Projected photo only: percent of the ink color modulated by the photographed substrate.
    #[serde(default)]
    pub photo_ink_light: u8,
    /// Native photo-pixel focus gradient applied to the projected ink plane.
    #[serde(default)]
    pub photo_ink_focus: Option<crate::export_blur::Gradient>,
    pub fill: [u8; 4],
    pub underlined: bool,
    pub background_ruled: bool,
    /// Use the measured writing area and keep body ink above its photographed ruling.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub guided_rows: bool,
    pub english_spacing: bool,
    pub grid_layout: bool,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub seed: u64,
    pub preview: bool,
    pub full_preview: bool,
    /// One-based page requested by an interactive preview, independent of saved layout.
    #[serde(skip)]
    pub preview_page: Option<usize>,
    pub pdf_save: bool,
}
impl Default for Parameters {
    fn default() -> Self {
        Self {
            hand_samples: None,
            sample_blending: true,
            png_finish: None,
            camera: Default::default(),
            layout_style: LayoutStyle::Standard,
            math_writing_style: MathWritingStyle::Neat,
            math_pen_dynamics: false,
            paper_pattern: None,
            latin_font: None,
            latin_digits: false,
            latin_font_scale: default_latin_scale(),
            first_line_indent: false,
            monospaced: false,
            font_size: 124.,
            line_spacing: 200.,
            word_spacing: 1.,
            left_margin: 50.,
            right_margin: 50.,
            top_margin: 50.,
            bottom_margin: 50.,
            line_spacing_sigma: 0.,
            writing_rhythm: 0,
            font_size_sigma: 2.,
            word_spacing_sigma: 2.,
            optical_spacing: 0,
            perturb_x_sigma: 3.,
            perturb_y_sigma: 3.,
            perturb_theta_sigma: 0.05,
            strikethrough_probability: 0.005,
            strikethrough_length_sigma: 2.,
            strikethrough_width_sigma: 2.,
            strikethrough_angle_sigma: 2.,
            strikethrough_width: 8.,
            ink_depth_sigma: 30.,
            ink_layers: false,
            illustration_uses_pen: false,
            transparent_background: false,
            fine_edit: false,
            fine_edits: None,
            ink_opacity: 100,
            ink_thickness: 0.,
            ink_softness: 0.,
            photo_ink_light: 0,
            photo_ink_focus: None,
            fill: [0, 0, 0, 255],
            underlined: false,
            background_ruled: false,
            guided_rows: false,
            english_spacing: false,
            grid_layout: false,
            width: Some(2481),
            height: Some(3507),
            seed: 0,
            preview: true,
            full_preview: true,
            preview_page: None,
            pdf_save: false,
        }
    }
}
impl Parameters {
    pub fn from_form(f: &HashMap<String, String>) -> Result<Self> {
        let mut p = Self::default();
        macro_rules! numbers { ($($key:ident),*) => { $(if let Some(v) = f.get(stringify!($key)) { p.$key = v.parse().map_err(|_| Error::new("invalid_parameter", stringify!($key)))?; })* }; }
        numbers!(
            font_size,
            line_spacing,
            word_spacing,
            left_margin,
            right_margin,
            top_margin,
            bottom_margin,
            line_spacing_sigma,
            writing_rhythm,
            font_size_sigma,
            word_spacing_sigma,
            optical_spacing,
            perturb_x_sigma,
            perturb_y_sigma,
            perturb_theta_sigma,
            strikethrough_probability,
            strikethrough_length_sigma,
            strikethrough_width_sigma,
            strikethrough_angle_sigma,
            strikethrough_width,
            ink_depth_sigma,
            ink_opacity,
            ink_thickness,
            ink_softness,
            latin_font_scale,
            seed
        );
        fn boolean(f: &HashMap<String, String>, key: &str, default: bool) -> Result<bool> {
            match f.get(key).map(|v| v.to_ascii_lowercase()).as_deref() {
                None => Ok(default),
                Some("true") => Ok(true),
                Some("false") => Ok(false),
                _ => Err(Error::new("invalid_parameter", key)),
            }
        }
        if p.writing_rhythm > 100 {
            return Err(Error::new("invalid_parameter", "writing_rhythm"));
        }
        if p.optical_spacing > 100 {
            return Err(Error::new("invalid_parameter", "optical_spacing"));
        }
        p.camera = crate::export::CameraInput {
            camera_make: f.get("camera_make").cloned(),
            camera_model: f.get("camera_model").cloned(),
            camera_lens: f.get("camera_lens").cloned(),
            camera_iso: f
                .get("camera_iso")
                .map(|s| s.parse())
                .transpose()
                .map_err(|_| Error::new("invalid_parameter", "camera_iso"))?,
        };
        p.camera.validate()?;
        p.layout_style = match f.get("layout_style").map(String::as_str) {
            None | Some("standard") => LayoutStyle::Standard,
            Some("homework") => LayoutStyle::Homework,
            _ => return Err(Error::new("invalid_parameter", "layout_style")),
        };
        p.math_writing_style = match f.get("math_writing_style").map(String::as_str) {
            None | Some("neat") => MathWritingStyle::Neat,
            Some("loose") => MathWritingStyle::Loose,
            _ => return Err(Error::new("invalid_parameter", "math_writing_style")),
        };
        p.math_pen_dynamics = boolean(f, "math_pen_dynamics", false)?;
        p.underlined = boolean(f, "isUnderlined", false)?;
        p.paper_pattern = match f.get("paper_pattern").map(String::as_str) {
            None => None,
            Some("grid") => Some(PaperPattern::Grid),
            Some("dots") => Some(PaperPattern::Dots),
            _ => return Err(Error::new("invalid_parameter", "paper_pattern")),
        };
        p.latin_font = f
            .get("latin_font_option")
            .map(|value| LatinFont::from_id(value))
            .transpose()?;
        p.latin_digits = match f.get("digit_font").map(String::as_str) {
            None | Some("primary") => false,
            Some("latin") => true,
            _ => return Err(Error::new("invalid_parameter", "digit_font")),
        };
        if !(50..=150).contains(&p.latin_font_scale) {
            return Err(Error::new("invalid_parameter", "latin_font_scale"));
        }
        p.first_line_indent = boolean(f, "first_line_indent", false)?;
        p.monospaced = boolean(f, "monospaced", false)?;
        p.background_ruled = boolean(f, "background_ruled", false)?;
        p.english_spacing = boolean(f, "enableEnglishSpacing", false)?;
        p.grid_layout = boolean(f, "grid_layout", false)?;
        p.preview = boolean(f, "preview", true)?;
        p.full_preview = boolean(f, "full_preview", true)?;
        p.pdf_save = boolean(f, "pdf_save", false)?;
        if let Some(value) = f.get("preview_page") {
            let page: usize = value
                .parse()
                .map_err(|_| Error::new("invalid_parameter", "preview_page"))?;
            if !p.preview || p.pdf_save || !p.full_preview || page == 0 {
                return Err(Error::new("invalid_parameter", "preview_page"));
            }
            p.preview_page = Some(page);
        }
        let uniform = f
            .get("export_blur_px")
            .map(|v| v.parse())
            .transpose()
            .map_err(|_| Error::new("invalid_parameter", "export_blur_px"))?;
        let gradient = f
            .get("export_blur_gradient")
            .map(|v| serde_json::from_str(v))
            .transpose()
            .map_err(|_| Error::new("invalid_parameter", "export_blur_gradient"))?;
        p.png_finish = crate::export_blur::finish(uniform, gradient)?;
        p.ink_layers = boolean(f, "ink_layers", false)?;
        p.hand_samples = f
            .get("hand_samples")
            .map(|s| crate::hand_samples::HandSamples::parse(s.as_bytes()))
            .transpose()?;
        p.sample_blending = boolean(f, "sample_blending", false)?;
        p.illustration_uses_pen = boolean(f, "illustration_uses_pen", false)?;
        p.transparent_background = boolean(f, "transparent_background", false)?;
        p.fine_edit = boolean(f, "fine_edit", false)?;
        if p.fine_edit {
            p.ink_layers = true;
            p.fine_edits = f
                .get("fine_edits")
                .map(|json| crate::fine_edit::Adjustments::parse(json))
                .transpose()?;
        }
        if p.ink_opacity > 100
            || !(-2. ..=2.).contains(&p.ink_thickness)
            || !(0. ..=2.).contains(&p.ink_softness)
            || (p.ink_thickness * 10.).fract() != 0.
            || (p.ink_softness * 10.).fract() != 0.
        {
            return Err(Error::new("invalid_parameter", "ink_effects"));
        }
        p.width = f
            .get("width")
            .map(|s| s.parse::<u32>())
            .transpose()
            .map_err(|_| Error::new("invalid_parameter", "width"))?;
        p.height = f
            .get("height")
            .map(|s| s.parse::<u32>())
            .transpose()
            .map_err(|_| Error::new("invalid_parameter", "height"))?;
        if let Some(fill) = f.get("fill") {
            let values: Vec<u8> = fill
                .trim_matches(|c: char| c == '(' || c == ')' || c == '[' || c == ']')
                .split(',')
                .map(|s| s.trim().parse())
                .collect::<std::result::Result<_, _>>()
                .map_err(|_| Error::new("invalid_parameter", "fill"))?;
            match values.as_slice() {
                [v] => p.fill = [*v, *v, *v, 255],
                [r, g, b] => p.fill = [*r, *g, *b, 255],
                [r, g, b, a] => p.fill = [*r, *g, *b, *a],
                _ => return Err(Error::new("invalid_parameter", "fill")),
            }
        }
        Ok(p)
    }
    pub fn validate(&self, width: u32, height: u32, limits: &Limits) -> Result<()> {
        if let Some(pack) = &self.hand_samples {
            pack.validate()?;
        }
        if self
            .preview_page
            .is_some_and(|page| page > limits.max_pages)
        {
            return Err(Error::new("page_limit", "页数超出限制"));
        }
        if self.photo_ink_light > 100 {
            return Err(Error::new(
                "invalid_parameter",
                "photo_ink_light must be 0..100",
            ));
        }
        crate::export_blur::finish(None, self.photo_ink_focus)?;
        let nonnegative = [
            self.left_margin,
            self.right_margin,
            self.top_margin,
            self.bottom_margin,
            self.line_spacing_sigma,
            self.font_size_sigma,
            self.word_spacing_sigma,
            self.perturb_x_sigma,
            self.perturb_y_sigma,
            self.perturb_theta_sigma,
            self.strikethrough_probability,
            self.strikethrough_length_sigma,
            self.strikethrough_width_sigma,
            self.strikethrough_angle_sigma,
            self.strikethrough_width,
            self.ink_depth_sigma,
        ];
        if nonnegative
            .iter()
            .any(|v| !v.is_finite() || *v < 0. || *v > 10000.)
            || !self.word_spacing.is_finite()
            || !self.font_size.is_finite()
            || !self.line_spacing.is_finite()
            || self.font_size < 1.
            || self.font_size > 2048.
            || self.writing_rhythm > 100
            || self.line_spacing < self.font_size
            || self.optical_spacing > 100
            || self.strikethrough_probability > 1.
            || self.word_spacing <= -self.font_size / 2.
        {
            return Err(Error::new("invalid_parameter", "参数超出范围"));
        }
        if width == 0 || height == 0 || u64::from(width) * u64::from(height) > limits.max_pixels {
            return Err(Error::new("image_limit", "图片尺寸超出限制"));
        }
        if self.left_margin + self.effective_right_margin() + self.font_size > width as f32
            || self.top_margin + self.bottom_margin + self.line_spacing > height as f32
        {
            return Err(Error::new("invalid_layout", "纸张无法容纳当前字号和边距"));
        }
        Ok(())
    }
    pub fn preview_ink_layers(&self) -> bool {
        self.ink_layers && !self.png_finish.is_some_and(|f| f.active())
    }

    // 2026-10-12：保留 Python 入口对右边距的字距补偿。
    pub fn effective_right_margin(&self) -> f32 {
        self.right_margin - self.word_spacing * 2.
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn optical_spacing_defaults_off_and_accepts_whole_percentages() {
        let mut form = HashMap::new();
        assert_eq!(Parameters::from_form(&form).unwrap().optical_spacing, 0);
        form.insert("optical_spacing".into(), "100".into());
        assert_eq!(Parameters::from_form(&form).unwrap().optical_spacing, 100);
        for raw in ["-1", "101", "0.5"] {
            form.insert("optical_spacing".into(), raw.into());
            assert!(Parameters::from_form(&form).is_err());
        }
    }

    #[test]
    fn writing_rhythm_defaults_off_and_accepts_whole_percentages() {
        let mut form = HashMap::new();
        assert_eq!(Parameters::from_form(&form).unwrap().writing_rhythm, 0);
        form.insert("writing_rhythm".into(), "100".into());
        assert_eq!(Parameters::from_form(&form).unwrap().writing_rhythm, 100);
        for raw in ["-1", "101", "0.5"] {
            form.insert("writing_rhythm".into(), raw.into());
            assert!(Parameters::from_form(&form).is_err());
        }
    }

    #[test]
    fn sample_blending_requires_an_opt_in_for_old_wire_inputs() {
        let sample = include_str!("../../../examples/handwriting/demo.panache-hand.json");
        let mut form = HashMap::from([("hand_samples".into(), sample.into())]);
        let old = Parameters::from_form(&form).unwrap();
        assert!(!old.sample_blending);
        let mut json = serde_json::to_value(&old).unwrap();
        json.as_object_mut().unwrap().remove("sample_blending");
        assert!(
            !serde_json::from_value::<Parameters>(json)
                .unwrap()
                .sample_blending
        );
        form.insert("sample_blending".into(), "true".into());
        let new = Parameters::from_form(&form).unwrap();
        assert!(new.sample_blending);
        let key = |p| crate::fine_edit::document_key("明田", p);
        assert_ne!(key(&old), key(&new));
        form.insert("sample_blending".into(), "bad".into());
        assert!(Parameters::from_form(&form).is_err());
    }

    #[test]
    fn math_pen_dynamics_is_opt_in_for_forms_and_saved_drafts() {
        let mut raw = serde_json::to_value(Parameters::default()).unwrap();
        assert_eq!(
            raw.as_object_mut()
                .unwrap()
                .remove("math_pen_dynamics")
                .unwrap(),
            false
        );
        let old: Parameters = serde_json::from_value(raw).unwrap();
        let mut form = HashMap::new();
        assert!(!Parameters::from_form(&form).unwrap().math_pen_dynamics);
        form.insert("math_pen_dynamics".into(), "true".into());
        let enabled = Parameters::from_form(&form).unwrap();
        assert!(enabled.math_pen_dynamics);
        let key = |p| crate::fine_edit::document_key("√(a+b)", p);
        assert_ne!(key(&old), key(&enabled));
        form.insert("math_pen_dynamics".into(), "1".into());
        assert!(Parameters::from_form(&form).is_err());
    }

    #[test]
    fn math_style_agrees_across_forms_and_saved_parameters() {
        let mut saved = serde_json::to_value(Parameters::default()).unwrap();
        assert_eq!(
            saved
                .as_object_mut()
                .unwrap()
                .remove("math_writing_style")
                .unwrap(),
            "neat"
        );
        assert_eq!(
            serde_json::from_value::<Parameters>(saved)
                .unwrap()
                .math_writing_style,
            MathWritingStyle::Neat
        );
        let mut form = HashMap::new();
        assert_eq!(
            Parameters::from_form(&form).unwrap().math_writing_style,
            MathWritingStyle::Neat
        );
        for (name, style) in [
            ("neat", MathWritingStyle::Neat),
            ("loose", MathWritingStyle::Loose),
        ] {
            form.insert("math_writing_style".into(), name.into());
            let params = Parameters::from_form(&form).unwrap();
            assert_eq!(params.math_writing_style, style);
            assert_eq!(
                serde_json::to_value(params).unwrap()["math_writing_style"],
                name
            );
        }
        form.insert("math_writing_style".into(), "unknown".into());
        assert_eq!(
            Parameters::from_form(&form).unwrap_err().code,
            "invalid_parameter"
        );
    }
}
