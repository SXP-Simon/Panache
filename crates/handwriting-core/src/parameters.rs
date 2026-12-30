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
    #[serde(skip)]
    pub png_finish: Option<crate::export_blur::Finish>,
    /// A delivery option, deliberately excluded from the saved layout identity.
    #[serde(skip)]
    pub writerstudio: Option<crate::writerstudio::Options>,
    #[serde(skip)]
    pub plotter_format: crate::writerstudio::PlotterFormat,
    #[serde(skip)]
    pub plotter_gcode: crate::writerstudio::GcodeConfig,
    #[serde(skip)]
    pub plotter_hpgl: crate::writerstudio::HpglConfig,
    #[serde(skip)]
    pub plotter_svg_grouping: crate::writerstudio::SvgGrouping,
    #[serde(skip)]
    pub plotter_max_segment_mm: Option<f64>,
    #[serde(skip)]
    pub plotter_calibration: bool,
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
    /// Per-character ink offsets in paper pixels, before the global ink filter.
    #[serde(default)]
    pub han_thickness: f64,
    #[serde(default)]
    pub latin_thickness: f64,
    #[serde(default)]
    pub digit_thickness: f64,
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
    /// Internal balance of standalone Han characters, in percent.
    #[serde(default)]
    pub han_variation: u8,
    /// Shape and movement of standalone ASCII letters and digits, in percent.
    #[serde(default)]
    pub latin_flow: u8,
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
    pub hand_drawn_tables: bool,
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
            png_finish: None,
            writerstudio: None,
            plotter_format: Default::default(),
            plotter_gcode: Default::default(),
            plotter_hpgl: Default::default(),
            plotter_svg_grouping: Default::default(),
            plotter_max_segment_mm: None,
            plotter_calibration: false,
            camera: Default::default(),
            layout_style: LayoutStyle::Standard,
            math_writing_style: MathWritingStyle::Neat,
            math_pen_dynamics: false,
            paper_pattern: None,
            latin_font: None,
            latin_digits: false,
            latin_font_scale: default_latin_scale(),
            han_thickness: 0.,
            latin_thickness: 0.,
            digit_thickness: 0.,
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
            han_variation: 0,
            latin_flow: 0,
            strikethrough_probability: 0.005,
            strikethrough_length_sigma: 2.,
            strikethrough_width_sigma: 2.,
            strikethrough_angle_sigma: 2.,
            strikethrough_width: 8.,
            ink_depth_sigma: 30.,
            ink_layers: false,
            illustration_uses_pen: false,
            hand_drawn_tables: false,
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
        macro_rules! numbers {
            ($($key:ident),*) => {
                $(
                    if let Some(v) = f.get(stringify!($key)) {
                        p.$key = v.parse().map_err(|_| {
                            Error::new(
                                "invalid_parameter",
                                format!("{}格式无效，请输入有效数字", field_label(stringify!($key))),
                            )
                        })?;
                    }
                )*
            };
        }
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
            han_variation,
            latin_flow,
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
            han_thickness,
            latin_thickness,
            digit_thickness,
            seed
        );
        fn boolean(f: &HashMap<String, String>, key: &str, default: bool) -> Result<bool> {
            match f.get(key).map(|v| v.to_ascii_lowercase()).as_deref() {
                None => Ok(default),
                Some("true") => Ok(true),
                Some("false") => Ok(false),
                _ => Err(Error::new(
                    "invalid_parameter",
                    format!("{}参数必须是 true 或 false", field_label(key)),
                )),
            }
        }
        if p.writing_rhythm > 100 {
            return Err(Error::new(
                "invalid_parameter",
                "连续书写节奏必须在 0 到 100 之间",
            ));
        }
        if p.optical_spacing > 100 {
            return Err(Error::new(
                "invalid_parameter",
                "光学字距必须在 0 到 100 之间",
            ));
        }
        p.camera = crate::export::CameraInput {
            camera_make: f.get("camera_make").cloned(),
            camera_model: f.get("camera_model").cloned(),
            camera_lens: f.get("camera_lens").cloned(),
            camera_iso: f
                .get("camera_iso")
                .map(|s| s.parse())
                .transpose()
                .map_err(|_| {
                    Error::new("invalid_parameter", "相机 ISO 必须是 1 到 65535 之间的整数")
                })?,
        };
        p.camera.validate()?;
        p.layout_style = match f.get("layout_style").map(String::as_str) {
            None | Some("standard") => LayoutStyle::Standard,
            Some("homework") => LayoutStyle::Homework,
            _ => {
                return Err(Error::new(
                    "invalid_parameter",
                    "排版模式无效，仅支持 standard 或 homework",
                ));
            }
        };
        p.math_writing_style = match f.get("math_writing_style").map(String::as_str) {
            None | Some("neat") => MathWritingStyle::Neat,
            Some("loose") => MathWritingStyle::Loose,
            _ => {
                return Err(Error::new(
                    "invalid_parameter",
                    "数学书写风格无效，仅支持 neat 或 loose",
                ));
            }
        };
        p.math_pen_dynamics = boolean(f, "math_pen_dynamics", false)?;
        p.underlined = boolean(f, "isUnderlined", false)?;
        p.paper_pattern = match f.get("paper_pattern").map(String::as_str) {
            None => None,
            Some("grid") => Some(PaperPattern::Grid),
            Some("dots") => Some(PaperPattern::Dots),
            _ => {
                return Err(Error::new(
                    "invalid_parameter",
                    "底纸样式无效，仅支持 grid 或 dots",
                ));
            }
        };
        p.latin_font = f
            .get("latin_font_option")
            .map(|value| LatinFont::from_id(value))
            .transpose()?;
        p.latin_digits = match f.get("digit_font").map(String::as_str) {
            None | Some("primary") => false,
            Some("latin") => true,
            _ => {
                return Err(Error::new(
                    "invalid_parameter",
                    "数字字体选项无效，仅支持 primary 或 latin",
                ));
            }
        };
        if !(50..=150).contains(&p.latin_font_scale) {
            return Err(Error::new(
                "invalid_parameter",
                "英文字号比例必须在 50 到 150 之间",
            ));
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
                .map_err(|_| Error::new("invalid_parameter", "预览页码必须是大于 0 的整数"))?;
            if page == 0 {
                return Err(Error::new(
                    "invalid_parameter",
                    "预览页码必须是大于 0 的整数",
                ));
            }
            if !p.preview || p.pdf_save || !p.full_preview {
                return Err(Error::new(
                    "invalid_parameter",
                    "仅在整稿图片预览模式下支持指定预览页码",
                ));
            }
            p.preview_page = Some(page);
        }
        let uniform = f
            .get("export_blur_px")
            .map(|v| v.parse())
            .transpose()
            .map_err(|_| Error::new("invalid_parameter", "柔化半径必须是 0 到 2 之间的数字"))?;
        let gradient = f
            .get("export_blur_gradient")
            .map(|v| serde_json::from_str(v))
            .transpose()
            .map_err(|_| Error::new("invalid_parameter", "两点渐变柔化参数格式无效"))?;
        p.png_finish = crate::export_blur::finish(uniform, gradient)?;
        if let Some(s) = f.get("writerstudio") {
            if p.preview
                || p.pdf_save
                || p.png_finish.is_some_and(|finish| finish.active())
                || s.len() > 1024
            {
                return Err(Error::new(
                    "invalid_parameter",
                    "写字机导出不能同时请求图片预览、PDF 或图片柔化",
                ));
            }
            let options: crate::writerstudio::Options = serde_json::from_str(s)
                .map_err(|_| Error::new("invalid_parameter", "写字机导出参数格式无效"))?;
            options.validate()?;
            p.plotter_format = match f.get("plotter_format").map(String::as_str) {
                None | Some("wsproj") => crate::writerstudio::PlotterFormat::Wsproj,
                Some("svg") => crate::writerstudio::PlotterFormat::Svg,
                Some("json") => crate::writerstudio::PlotterFormat::Json,
                Some("gcode") => crate::writerstudio::PlotterFormat::Gcode,
                Some("hpgl") => crate::writerstudio::PlotterFormat::Hpgl,
                Some(_) => {
                    return Err(Error::new(
                        "invalid_parameter",
                        "写字机导出格式无效，仅支持 wsproj、svg、json、gcode 或 hpgl",
                    ));
                }
            };
            if let Some(raw_gcode) = f.get("plotter_gcode") {
                if p.plotter_format != crate::writerstudio::PlotterFormat::Gcode
                    || raw_gcode.len() > 1024
                {
                    return Err(Error::new(
                        "invalid_parameter",
                        "plotter_gcode 仅在 plotter_format 为 gcode 时可用，且长度不超过 1024 字节",
                    ));
                }
                let cfg: crate::writerstudio::GcodeConfig = serde_json::from_str(raw_gcode)
                    .map_err(|_| Error::new("invalid_parameter", "G-code 参数格式无效"))?;
                cfg.validate()?;
                p.plotter_gcode = cfg;
            }
            if let Some(raw_hpgl) = f.get("plotter_hpgl") {
                if p.plotter_format != crate::writerstudio::PlotterFormat::Hpgl
                    || raw_hpgl.len() > 1024
                {
                    return Err(Error::new(
                        "invalid_parameter",
                        "plotter_hpgl 仅在 plotter_format 为 hpgl 时可用，且长度不超过 1024 字节",
                    ));
                }
                let cfg: crate::writerstudio::HpglConfig = serde_json::from_str(raw_hpgl)
                    .map_err(|_| Error::new("invalid_parameter", "HP-GL 参数格式无效"))?;
                cfg.validate()?;
                p.plotter_hpgl = cfg;
            }
            if let Some(raw_grouping) = f.get("plotter_svg_grouping") {
                if p.plotter_format != crate::writerstudio::PlotterFormat::Svg {
                    return Err(Error::new(
                        "invalid_parameter",
                        "plotter_svg_grouping 仅在 plotter_format 为 svg 时可用",
                    ));
                }
                p.plotter_svg_grouping = match raw_grouping.as_str() {
                    "blocks" => crate::writerstudio::SvgGrouping::Blocks,
                    "by_color" => crate::writerstudio::SvgGrouping::ByColor,
                    "by_kind" => crate::writerstudio::SvgGrouping::ByKind,
                    "axidraw" => crate::writerstudio::SvgGrouping::Axidraw,
                    "preview" => crate::writerstudio::SvgGrouping::Preview,
                    _ => {
                        return Err(Error::new(
                            "invalid_parameter",
                            "SVG 分组方式无效，仅支持 blocks、by_color、by_kind、axidraw 或 preview",
                        ));
                    }
                };
            }
            if let Some(raw_seg) = f.get("plotter_max_segment_mm") {
                if p.plotter_format != crate::writerstudio::PlotterFormat::Json {
                    return Err(Error::new(
                        "invalid_parameter",
                        "plotter_max_segment_mm 仅在 plotter_format 为 json 时可用",
                    ));
                }
                let step = raw_seg
                    .parse::<f64>()
                    .map_err(|_| Error::new("invalid_parameter", "弧长细分步长格式无效"))?;
                if !step.is_finite() || !(0.1..=50.0).contains(&step) {
                    return Err(Error::new(
                        "invalid_parameter",
                        "弧长细分步长 plotter_max_segment_mm 须在 0.1 到 50 mm 之间",
                    ));
                }
                p.plotter_max_segment_mm = Some(step);
            }
            if matches!(
                p.plotter_format,
                crate::writerstudio::PlotterFormat::Svg
                    | crate::writerstudio::PlotterFormat::Gcode
                    | crate::writerstudio::PlotterFormat::Hpgl
            ) && options.page.is_none()
            {
                return Err(Error::new(
                    "invalid_parameter",
                    "SVG、G-code 与 HP-GL 每次导出一页，请在 writerstudio 中指定 page 页码",
                ));
            }
            p.plotter_calibration = boolean(f, "plotter_calibration", false)?;
            if p.plotter_calibration && options.page.is_some_and(|page| page != 1) {
                return Err(Error::new("invalid_parameter", "硬件标定样张仅包含第 1 页"));
            }
            if p.plotter_calibration && options.dot_dab {
                return Err(Error::new(
                    "invalid_parameter",
                    "硬件标定样张不接受 dot_dab，请保持标定几何原样",
                ));
            }
            p.writerstudio = Some(options);
        } else if f.contains_key("plotter_format")
            || f.contains_key("plotter_gcode")
            || f.contains_key("plotter_hpgl")
            || f.contains_key("plotter_svg_grouping")
            || f.contains_key("plotter_max_segment_mm")
            || f.contains_key("plotter_calibration")
        {
            return Err(Error::new("invalid_parameter", "缺少写字机参数"));
        }
        p.ink_layers = boolean(f, "ink_layers", false)?;
        p.illustration_uses_pen = boolean(f, "illustration_uses_pen", false)?;
        p.hand_drawn_tables = boolean(f, "hand_drawn_tables", false)?;
        p.transparent_background = boolean(f, "transparent_background", false)?;
        p.fine_edit = boolean(f, "fine_edit", false)?;
        if p.fine_edit {
            p.ink_layers = true;
            p.fine_edits = f
                .get("fine_edits")
                .map(|json| crate::fine_edit::Adjustments::parse(json))
                .transpose()?;
        }
        p.validate_script_thickness()?;
        if p.ink_opacity > 100 {
            return Err(Error::new(
                "invalid_parameter",
                "墨色浓淡必须在 0 到 100 之间",
            ));
        }
        if !(-2. ..=2.).contains(&p.ink_thickness) || (p.ink_thickness * 10.).fract() != 0. {
            return Err(Error::new(
                "invalid_parameter",
                "笔画粗细必须在 -2 到 2 之间，且最多保留一位小数",
            ));
        }
        if !(0. ..=2.).contains(&p.ink_softness) || (p.ink_softness * 10.).fract() != 0. {
            return Err(Error::new(
                "invalid_parameter",
                "边缘柔化必须在 0 到 2 之间，且最多保留一位小数",
            ));
        }
        p.width = f
            .get("width")
            .map(|s| s.parse::<u32>())
            .transpose()
            .map_err(|_| Error::new("invalid_parameter", "纸张宽度必须是大于 0 的整数"))?;
        p.height = f
            .get("height")
            .map(|s| s.parse::<u32>())
            .transpose()
            .map_err(|_| Error::new("invalid_parameter", "纸张高度必须是大于 0 的整数"))?;
        if let Some(fill) = f.get("fill") {
            let values: Vec<u8> = fill
                .trim_matches(|c: char| c == '(' || c == ')' || c == '[' || c == ']')
                .split(',')
                .map(|s| s.trim().parse())
                .collect::<std::result::Result<_, _>>()
                .map_err(|_| {
                    Error::new(
                        "invalid_parameter",
                        "墨水颜色格式无效，请使用 (R, G, B) 或 (R, G, B, A)",
                    )
                })?;
            match values.as_slice() {
                [v] => p.fill = [*v, *v, *v, 255],
                [r, g, b] => p.fill = [*r, *g, *b, 255],
                [r, g, b, a] => p.fill = [*r, *g, *b, *a],
                _ => {
                    return Err(Error::new(
                        "invalid_parameter",
                        "墨水颜色格式无效，请使用 (R, G, B) 或 (R, G, B, A)",
                    ));
                }
            }
        }
        Ok(p)
    }
    fn validate_script_thickness(&self) -> Result<()> {
        for (key, value) in [
            ("han_thickness", self.han_thickness),
            ("latin_thickness", self.latin_thickness),
            ("digit_thickness", self.digit_thickness),
        ] {
            if !(-2. ..=2.).contains(&value) || (value * 10.).fract() != 0. {
                return Err(Error::new(
                    "invalid_parameter",
                    format!(
                        "{}必须在 -2 到 2 之间，且最多保留一位小数",
                        field_label(key)
                    ),
                ));
            }
        }
        Ok(())
    }

    pub fn validate(&self, width: u32, height: u32, limits: &Limits) -> Result<()> {
        self.validate_script_thickness()?;
        if let Some(options) = self.writerstudio {
            options.validate()?;
            self.plotter_gcode.validate()?;
            self.plotter_hpgl.validate()?;
            if let Some(step) = self.plotter_max_segment_mm
                && (!step.is_finite() || !(0.1..=50.0).contains(&step))
            {
                return Err(Error::new(
                    "invalid_parameter",
                    "弧长细分步长 plotter_max_segment_mm 须在 0.1 到 50 mm 之间",
                ));
            }
            if matches!(
                self.plotter_format,
                crate::writerstudio::PlotterFormat::Svg
                    | crate::writerstudio::PlotterFormat::Gcode
                    | crate::writerstudio::PlotterFormat::Hpgl
            ) && options.page.is_none()
            {
                return Err(Error::new(
                    "invalid_parameter",
                    "SVG、G-code 与 HP-GL 每次导出一页，请在 writerstudio 中指定 page 页码",
                ));
            }
            if options.page.is_some_and(|page| page > limits.max_pages) {
                return Err(Error::new("page_limit", "写字机页码超出上限"));
            }
            if self.plotter_calibration {
                if options.page.is_some_and(|page| page != 1) {
                    return Err(Error::new("invalid_parameter", "硬件标定样张仅包含第 1 页"));
                }
                if options.dot_dab {
                    return Err(Error::new(
                        "invalid_parameter",
                        "硬件标定样张不接受 dot_dab，请保持标定几何原样",
                    ));
                }
                let height_mm = (options.width_mm * f64::from(height) / f64::from(width.max(1))
                    * 10_000.0)
                    .round()
                    / 10_000.0;
                crate::writerstudio::CalibrationSpec {
                    width_mm: options.width_mm,
                    height_mm,
                    pen_mm: options.pen_mm,
                }
                .validate()?;
            }
        }
        if let Some(page) = self.preview_page
            && page > limits.max_pages
        {
            return Err(Error::new(
                "page_limit",
                format!("预览页码（{page}）超出上限（最多 {} 页）", limits.max_pages),
            ));
        }
        if self.latin_flow > 100 {
            return Err(Error::new(
                "invalid_parameter",
                "英数字书写节奏必须在 0 到 100 之间",
            ));
        }
        if self.han_variation > 100 {
            return Err(Error::new(
                "invalid_parameter",
                "汉字结构变化必须在 0 到 100 之间",
            ));
        }
        if self.photo_ink_light > 100 {
            return Err(Error::new(
                "invalid_parameter",
                "底纸透光必须在 0 到 100 之间",
            ));
        }
        if self.writing_rhythm > 100 {
            return Err(Error::new(
                "invalid_parameter",
                "连续书写节奏必须在 0 到 100 之间",
            ));
        }
        if self.optical_spacing > 100 {
            return Err(Error::new(
                "invalid_parameter",
                "光学字距必须在 0 到 100 之间",
            ));
        }
        crate::export_blur::finish(None, self.photo_ink_focus)?;
        if !(1. ..=2048.).contains(&self.font_size) {
            return Err(Error::new("invalid_parameter", "字号必须在 1 到 2048 之间"));
        }
        if !self.line_spacing.is_finite() {
            return Err(Error::new("invalid_parameter", "行距必须为有效数字"));
        }
        if self.line_spacing < self.font_size {
            return Err(Error::new(
                "invalid_parameter",
                format!(
                    "行距（{}）不能小于字号（{}），请调大行距或减小字号",
                    format_number(self.line_spacing),
                    format_number(self.font_size),
                ),
            ));
        }
        if !self.word_spacing.is_finite() {
            return Err(Error::new("invalid_parameter", "字间距必须为有效数字"));
        }
        if self.word_spacing <= -self.font_size / 2. {
            return Err(Error::new(
                "invalid_parameter",
                format!(
                    "字间距（{}）过小，必须大于负字号的一半（>{}）",
                    format_number(self.word_spacing),
                    format_number(-self.font_size / 2.),
                ),
            ));
        }
        if !(0. ..=1.).contains(&self.strikethrough_probability) {
            return Err(Error::new(
                "invalid_parameter",
                "删除线概率必须在 0 到 1 之间",
            ));
        }
        let nonnegative = [
            ("左边距", self.left_margin),
            ("右边距", self.right_margin),
            ("上边距", self.top_margin),
            ("下边距", self.bottom_margin),
            ("行距扰动", self.line_spacing_sigma),
            ("字号扰动", self.font_size_sigma),
            ("字距扰动", self.word_spacing_sigma),
            ("水平扰动", self.perturb_x_sigma),
            ("垂直扰动", self.perturb_y_sigma),
            ("旋转扰动", self.perturb_theta_sigma),
            ("删除线长度扰动", self.strikethrough_length_sigma),
            ("删除线宽度扰动", self.strikethrough_width_sigma),
            ("删除线角度扰动", self.strikethrough_angle_sigma),
            ("删除线宽度", self.strikethrough_width),
            ("墨色扰动", self.ink_depth_sigma),
        ];
        for (label, value) in nonnegative {
            if !(0. ..=10000.).contains(&value) {
                return Err(Error::new(
                    "invalid_parameter",
                    format!("{label}必须在 0 到 10000 之间"),
                ));
            }
        }
        if width == 0 || height == 0 {
            return Err(Error::new(
                "image_limit",
                format!("纸张尺寸（{width}×{height}）必须大于 0"),
            ));
        }
        if u64::from(width) * u64::from(height) > limits.max_pixels {
            return Err(Error::new(
                "image_limit",
                format!(
                    "纸张尺寸（{width}×{height}）超出上限，总像素不能超过 {}",
                    limits.max_pixels,
                ),
            ));
        }
        let horizontal_needed = self.left_margin + self.effective_right_margin() + self.font_size;
        if horizontal_needed > width as f32 {
            return Err(Error::new(
                "invalid_layout",
                format!(
                    "纸张宽度（{width}）不足，无法容纳当前左右边距与字号（至少需要 {}）",
                    format_number(horizontal_needed.ceil()),
                ),
            ));
        }
        let vertical_needed = self.top_margin + self.bottom_margin + self.line_spacing;
        if vertical_needed > height as f32 {
            return Err(Error::new(
                "invalid_layout",
                format!(
                    "纸张高度（{height}）不足，无法容纳当前上下边距与行距（至少需要 {}）",
                    format_number(vertical_needed.ceil()),
                ),
            ));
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

fn format_number(value: f32) -> String {
    if value == 0. {
        return "0".to_string();
    }
    if value.fract() == 0. {
        format!("{value:.0}")
    } else {
        let text = format!("{value:.3}");
        text.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

fn field_label(key: &str) -> &str {
    match key {
        "font_size" => "字号",
        "line_spacing" => "行距",
        "word_spacing" => "字间距",
        "left_margin" => "左边距",
        "right_margin" => "右边距",
        "top_margin" => "上边距",
        "bottom_margin" => "下边距",
        "line_spacing_sigma" => "行距扰动",
        "writing_rhythm" => "连续书写节奏",
        "font_size_sigma" => "字号扰动",
        "word_spacing_sigma" => "字距扰动",
        "optical_spacing" => "光学字距",
        "perturb_x_sigma" => "水平扰动",
        "perturb_y_sigma" => "垂直扰动",
        "perturb_theta_sigma" => "旋转扰动",
        "han_variation" => "汉字结构变化",
        "latin_flow" => "英数字书写节奏",
        "strikethrough_probability" => "删除线概率",
        "strikethrough_length_sigma" => "删除线长度扰动",
        "strikethrough_width_sigma" => "删除线宽度扰动",
        "strikethrough_angle_sigma" => "删除线角度扰动",
        "strikethrough_width" => "删除线宽度",
        "ink_depth_sigma" => "墨色扰动",
        "ink_opacity" => "墨色浓淡",
        "ink_thickness" => "笔画粗细",
        "ink_softness" => "边缘柔化",
        "han_thickness" => "中文粗细补偿",
        "latin_thickness" => "英文粗细补偿",
        "digit_thickness" => "数字粗细补偿",
        "latin_font_scale" => "英文字号比例",
        "seed" => "随机种子",
        "isUnderlined" => "横线开关",
        "first_line_indent" => "段首空两格",
        "monospaced" => "中英文等宽",
        "background_ruled" => "底纸横线",
        "enableEnglishSpacing" => "英文间距",
        "grid_layout" => "网格排版",
        "preview" => "预览模式",
        "full_preview" => "整稿预览",
        "pdf_save" => "PDF 导出",
        "ink_layers" => "墨迹分层",
        "illustration_uses_pen" => "插图笔迹",
        "hand_drawn_tables" => "手绘格线",
        "math_pen_dynamics" => "模拟数学笔压",
        "transparent_background" => "透明背景",
        "fine_edit" => "精细编辑",
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hand_drawn_tables_are_opt_in() {
        let mut saved = serde_json::to_value(Parameters::default()).unwrap();
        saved.as_object_mut().unwrap().remove("hand_drawn_tables");
        assert!(
            !serde_json::from_value::<Parameters>(saved)
                .unwrap()
                .hand_drawn_tables
        );
        let mut form = HashMap::new();
        assert!(!Parameters::from_form(&form).unwrap().hand_drawn_tables);
        form.insert("hand_drawn_tables".into(), "true".into());
        assert!(Parameters::from_form(&form).unwrap().hand_drawn_tables);
        form.insert("hand_drawn_tables".into(), "sometimes".into());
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

    #[test]
    fn script_offsets_are_bounded_and_keep_old_draft_keys_at_zero() {
        let key = |p: &Parameters| crate::fine_edit::document_key("a1", p);
        let mut p = Parameters::default();
        let old = key(&p);
        let mut keys = std::collections::HashSet::new();
        for field in ["han_thickness", "latin_thickness", "digit_thickness"] {
            let form =
                |value: &str| Parameters::from_form(&[(field.to_owned(), value.to_owned())].into());
            for v in ["NaN", "inf", "-2.1", "2.1", "0.15"] {
                assert!(form(v).is_err());
            }
            assert_eq!(key(&form("-0.0").unwrap()), old);
            for v in ["-2", "0.1", "2"] {
                let k = key(&form(v).unwrap());
                assert_ne!(k, old);
                assert!(keys.insert(k));
            }
        }
        p.digit_thickness = f64::INFINITY;
        assert!(p.validate(2000, 3000, &Limits::default()).is_err());
    }

    #[test]
    fn latin_flow_updates_fine_edit_layout_key_only_when_enabled() {
        let off = Parameters::default();
        let on_45 = Parameters {
            latin_flow: 45,
            ..Parameters::default()
        };
        let on_65 = Parameters {
            latin_flow: 65,
            ..Parameters::default()
        };
        let k_off = crate::fine_edit::document_key("Hello 2026", &off);
        let k_45 = crate::fine_edit::document_key("Hello 2026", &on_45);
        let k_65 = crate::fine_edit::document_key("Hello 2026", &on_65);
        assert_ne!(k_off, k_45);
        assert_ne!(k_45, k_65);
    }

    #[test]
    fn validate_reports_specific_parameter_and_layout_reasons() {
        let limits = Limits::default();

        let line_too_small = Parameters {
            font_size: 124.,
            line_spacing: 100.,
            ..Parameters::default()
        };
        let err = line_too_small.validate(2481, 3507, &limits).unwrap_err();
        assert_eq!(err.code, "invalid_parameter");
        assert!(err.message.contains("行距（100）"), "{}", err.message);
        assert!(err.message.contains("字号（124）"), "{}", err.message);

        let word_too_small = Parameters {
            font_size: 100.,
            word_spacing: -50.,
            ..Parameters::default()
        };
        let err = word_too_small.validate(2481, 3507, &limits).unwrap_err();
        assert_eq!(err.code, "invalid_parameter");
        assert!(err.message.contains("字间距"), "{}", err.message);

        let margin_too_large = Parameters {
            left_margin: 10001.,
            ..Parameters::default()
        };
        let err = margin_too_large.validate(2481, 3507, &limits).unwrap_err();
        assert_eq!(err.code, "invalid_parameter");
        assert!(err.message.contains("左边距"), "{}", err.message);
        assert!(err.message.contains("10000"), "{}", err.message);

        let narrow_page = Parameters {
            font_size: 120.,
            left_margin: 200.,
            right_margin: 200.,
            ..Parameters::default()
        };
        let err = narrow_page.validate(400, 3507, &limits).unwrap_err();
        assert_eq!(err.code, "invalid_layout");
        assert!(err.message.contains("纸张宽度（400）"), "{}", err.message);

        let short_page = Parameters {
            line_spacing: 200.,
            top_margin: 150.,
            bottom_margin: 150.,
            ..Parameters::default()
        };
        let err = short_page.validate(2481, 400, &limits).unwrap_err();
        assert_eq!(err.code, "invalid_layout");
        assert!(err.message.contains("纸张高度（400）"), "{}", err.message);

        let mut form = HashMap::new();
        form.insert("ink_thickness".into(), "2.5".into());
        let err = Parameters::from_form(&form).unwrap_err();
        assert_eq!(err.code, "invalid_parameter");
        assert!(err.message.contains("笔画粗细"), "{}", err.message);
    }

    #[test]
    fn plotter_formats_and_gcode_validate_against_writerstudio_options() {
        use crate::writerstudio::{GcodeConfig, PenLift, PlotterFormat};
        let mut form = HashMap::new();
        form.insert("preview".into(), "false".into());
        form.insert("plotter_format".into(), "json".into());
        assert!(Parameters::from_form(&form).is_err());

        form.insert("writerstudio".into(), r#"{"width_mm":148}"#.into());
        assert_eq!(
            Parameters::from_form(&form).unwrap().plotter_format,
            PlotterFormat::Json
        );
        form.insert("plotter_format".into(), "svg".into());
        assert!(Parameters::from_form(&form).is_err());
        form.insert("plotter_format".into(), "gcode".into());
        assert!(Parameters::from_form(&form).is_err());

        form.insert("writerstudio".into(), r#"{"width_mm":148,"page":1}"#.into());
        let default_gcode = Parameters::from_form(&form).unwrap();
        assert_eq!(default_gcode.plotter_format, PlotterFormat::Gcode);
        assert_eq!(default_gcode.plotter_gcode, GcodeConfig::default());

        form.insert(
            "plotter_gcode".into(),
            r#"{"lift":{"kind":"servo","pen_up_pwm":35,"pen_down_pwm":95,"dwell_ms":120}}"#.into(),
        );
        let servo = Parameters::from_form(&form).unwrap();
        assert!(matches!(servo.plotter_gcode.lift, PenLift::Servo { .. }));
        form.insert("plotter_format".into(), "json".into());
        assert!(Parameters::from_form(&form).is_err());

        let mut cal_form = HashMap::new();
        cal_form.insert("preview".into(), "false".into());
        cal_form.insert("plotter_calibration".into(), "true".into());
        assert!(Parameters::from_form(&cal_form).is_err());
        cal_form.insert("writerstudio".into(), r#"{"width_mm":148,"page":2}"#.into());
        assert!(Parameters::from_form(&cal_form).is_err());
        cal_form.insert("writerstudio".into(), r#"{"width_mm":148,"page":1}"#.into());
        let cal = Parameters::from_form(&cal_form).unwrap();
        assert!(cal.plotter_calibration);
        assert!(cal.validate(1480, 2100, &Limits::default()).is_ok());
        assert!(cal.validate(5000, 1000, &Limits::default()).is_err());
    }
}
