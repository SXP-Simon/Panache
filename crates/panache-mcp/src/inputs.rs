use anyhow::{Result, ensure};
use handwriting_core::local_fonts::FontSource;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Default, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct FontList {
    /// Case-insensitive substring of the face, localized family or filename.
    pub query: String,
    pub source: Option<FontSource>,
    pub offset: usize,
    /// Number of faces to return (default 20, maximum 100).
    pub limit: Option<usize>,
    /// Rescan after adding, removing or installing fonts.
    pub refresh: bool,
    /// Set false only to look up an already approved font or its ID when no new style choice is needed. Omit or set true for samples and style choices, even with an exact-name query.
    pub include_sample_guidance: Option<bool>,
    /// Instead of searching, render the same saved page in its current font and up to two alternatives.
    pub sample: Option<FontSample>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FontSample {
    pub draft_id: String,
    /// Omit for latest.
    pub revision: Option<u32>,
    /// One-based section and page (both default to 1).
    pub section: Option<u32>,
    pub page: Option<usize>,
    /// One or two candidate IDs from list_fonts. The current font is shown automatically.
    pub fonts: Vec<String>,
    /// Optional common crop [x,y,width,height] in native output pixels. Frame real mixed text at writing size.
    pub crop: Option<[u32; 4]>,
}

#[derive(Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Paper {
    #[default]
    Plain,
    Ruled,
    Grid,
    Dots,
}

#[derive(Clone, Copy, Deserialize, JsonSchema, Default)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    #[default]
    Pdf,
    Zip,
}

#[derive(Clone, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Style {
    /// Main font ID from list_fonts. Bundled filenames remain valid. English letters and digits follow it by default.
    #[schemars(transform = remove_schema_default)]
    pub font: String,
    pub paper: Paper,
    /// RGB hex color, e.g. #302c30.
    pub ink: String,
    /// Whole-draft stroke adjustment for text and math, in paper-space px. Positive thickens,
    /// negative thins, and zero (default) keeps the selected pen. Use steps of 0.1 px.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = -2, max = 2))]
    pub ink_thickness: Option<f64>,
    /// Han character stroke offset before ink_thickness. Positive thickens, negative
    /// thins, and zero is the default. Use steps of 0.1 px.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = -2, max = 2))]
    pub han_thickness: Option<f64>,
    /// Optional separate handwriting for A-Z and a-z. Omit to follow the main font.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latin_font: Option<handwriting_core::fonts::LatinFont>,
    /// Letter size relative to the main font, in percent. Defaults to 100.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 50, max = 150))]
    pub latin_font_scale: Option<u8>,
    /// Apply the letter font and scale to digits too. Defaults to false.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latin_digits: Option<bool>,
    /// A-Z and a-z stroke offset before ink_thickness. Steps of 0.1 px, default zero.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = -2, max = 2))]
    pub latin_thickness: Option<f64>,
    /// 0-9 stroke offset before ink_thickness, independent of latin_digits. Steps of 0.1 px.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = -2, max = 2))]
    pub digit_thickness: Option<f64>,
    /// Export the ink alone on a transparent canvas for PNG previews and ZIP assets. PDF includes the paper.
    pub transparent_background: bool,
    /// Pixels at the paper's native resolution (794 × 1123 for presets). Accepted range 16–72.
    /// Omit to fit the default size inside reliably detected flat ruled rows.
    #[schemars(transform = remove_schema_default)]
    pub font_size: u8,
    /// Use for a school assignment, with or without a paper photo. Selects homework layout and its handwriting defaults.
    pub homework: bool,
    /// Balance the gaps between Chinese characters, punctuation and Latin text using visible ink contours. Off at zero (default).
    #[schemars(range(min = 0, max = 100))]
    pub optical_spacing: u8,
    /// Slightly vary letter size and tilt. Defaults on for new homework. Use false for the usual, steadier variation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub relaxed_handwriting: Option<bool>,
    /// Add correlated baseline and spacing changes within runs of Chinese characters. Reset at punctuation and line breaks. Off at zero (default).
    #[schemars(range(min = 0, max = 100))]
    pub writing_rhythm: u8,
    /// Math symbols, operators, Greek letters and radicals. Choose loose for scratch calculations
    /// or hurried lecture notes, neat (default) for a clean copy or handout.
    /// Independent of relaxed_handwriting, which varies overall letter size and tilt.
    pub math_writing_style: handwriting_core::MathWritingStyle,
    /// Simulate pen pressure along drawn math strokes. Off by default. Font outlines are unchanged.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub math_pen_dynamics: bool,
    /// Use the manuscript pen color, opacity, thickness and softness for embedded illustrations.
    /// New homework enables this by default. Existing labels inside the image keep their drawn shapes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub illustration_uses_pen: Option<bool>,
    /// Draw solid and dashed table rules freehand. Keep intersections fixed. Off by default.
    pub hand_drawn_tables: bool,
    /// Keep this value to reproduce handwriting variations.
    #[schemars(transform = remove_schema_default)]
    pub seed: u32,
}
fn remove_schema_default(schema: &mut schemars::Schema) {
    schema.remove("default");
}

impl Default for Style {
    fn default() -> Self {
        Self {
            font: "霞鹜文楷.ttf".into(),
            paper: Paper::Plain,
            ink: "#302c30".into(),
            ink_thickness: None,
            han_thickness: None,
            latin_font: None,
            latin_font_scale: None,
            latin_digits: None,
            latin_thickness: None,
            digit_thickness: None,
            transparent_background: false,
            font_size: 34,
            homework: false,
            optical_spacing: 0,
            relaxed_handwriting: None,
            writing_rhythm: 0,
            math_writing_style: Default::default(),
            math_pen_dynamics: false,
            illustration_uses_pen: None,
            hand_drawn_tables: false,
            seed: u32::from_le_bytes(Uuid::new_v4().as_bytes()[..4].try_into().unwrap()),
        }
    }
}
impl Style {
    pub fn ink_rgba(&self) -> Result<[u8; 4]> {
        let hex = self.ink.strip_prefix('#').unwrap_or("");
        ensure!(
            hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()),
            "ink must be #RRGGBB"
        );
        let rgb = u32::from_str_radix(hex, 16)?.to_be_bytes();
        Ok([rgb[1], rgb[2], rgb[3], 255])
    }
}
#[derive(Clone, Copy, Default, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum PaperMode {
    #[default]
    Photo,
    Flatten,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PaperScene {
    Artwork,
    CleanNotes,
    // Historical drafts used the detailed photo workflow.
    #[default]
    Photographed,
}

#[derive(serde::Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Guide {
    /// Count writable baselines from row 0. At the image center, leave one full row interval above row 0; on a tight crop start at the next visible ruling.
    pub row: u16,
    /// Left end [x,y] of this ruling or chosen field in native photo pixels. For full-width ruled writing, measure its actual end on this row, including any change in x with perspective.
    pub left: [u32; 2],
    /// Right end [x,y] of the same ruling or field. On a printed line use its center, leaving ink clearance to the layout.
    pub right: [u32; 2],
    /// Optional interior [x,y] measurements for a curved ruling, ordered left to right. The projection follows straight segments through these points (up to seven per guide).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(length(max = 7))]
    pub via: Vec<[u32; 2]>,
}

// Only creation distinguishes omitted choices from explicitly selected defaults.
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreationStyle {
    #[serde(default, deserialize_with = "explicit_value")]
    font: Option<String>,
    #[serde(default, deserialize_with = "explicit_value")]
    pub font_size: Option<u8>,
    #[serde(flatten)]
    settings: Style,
}
fn explicit_value<'de, T: Deserialize<'de>, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

impl CreationStyle {
    pub fn clean_notes_variation(&self) -> bool {
        self.settings.relaxed_handwriting.unwrap_or(false)
    }

    pub fn resolve(&self, bundled: &[String]) -> Style {
        let mut style = self.settings.clone();
        if let Some(size) = self.font_size {
            style.font_size = size;
        }
        if let Some(font) = &self.font {
            style.font.clone_from(font);
        } else if style.homework && bundled.iter().any(|id| id == "李国夫手写体.ttf") {
            style.font = "李国夫手写体.ttf".into();
        } else if !bundled.is_empty() && !bundled.iter().any(|id| id == &style.font) {
            style.font = bundled
                .iter()
                .find(|id| !id.to_ascii_lowercase().ends_with(".svg"))
                .unwrap_or(&bundled[0])
                .clone();
        }
        if style.homework {
            // Resolve only on creation: older saved styles keep their original rendering.
            style.relaxed_handwriting.get_or_insert(true);
            style.illustration_uses_pen.get_or_insert(true);
        }
        style
    }
}

#[derive(Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Save {
    /// Bind this edit to the pending revise decision returned by advance_rsi_task.
    pub rsi_decision_id: Option<String>,
    /// Optional absolute path to an image file readable on the computer running Panache. Imports and aligns the paper once.
    /// A chat attachment or URL alone is not a file path. If the client cannot transfer the photo to that computer, explain this instead of guessing a path.
    /// Use with the default plain preset. All revisions share the saved image.
    pub paper_path: Option<std::path::PathBuf>,
    /// When asked to write on the supplied sheet, pass its original file as paper_path and use photo (default).
    /// Keep the header, rulings and perspective even for PDF export. Use flatten for a requested straightened sheet;
    /// recreate a blank template only when requested.
    pub paper_mode: Option<PaperMode>,
    /// Workflow for an imported background. Choose artwork for a designed composition,
    /// clean_notes for an ordinary flat note, or photographed to match the original
    /// perspective, light and focus. Omit to use the measured paper. Independent of paper_mode.
    pub paper_scene: Option<PaperScene>,
    /// Optional photo-space baselines overriding auto detection. Cover the writing area with 2..32 guides, first writable baseline row 0. On photographed ruled paper measure each visible writable line when possible. Keep the actual row numbers for skipped lines; their positions are interpolated.
    pub paper_guides: Option<Vec<Guide>>,
    /// Original Markdown of just this section. A new section starts on a fresh page.
    /// When editing an imported section with source_format=engine, pass its complete engine source
    /// from read_section(view=source), keeping native notation and image payloads intact. Its saved format is retained.
    /// In prose, put a space on both sides of `/` when it separates terms, as in `输入 / 输出` or `input / output`.
    /// For a stacked fraction, write `1/2` or `a/b` with no spaces around `/`.
    /// In a circuitikz environment use to[ammeter] and to[voltmeter] for meters.
    /// V and I are sources. For a flowchart use native source, for example:
    /// \begin{circuitikz}[flowchart]
    /// \draw (0,0) node[ellipse]{Start}; \draw (0,-2) node[rectangle]{B1};
    /// \draw[->] (0,0) -- (0,-2); \end{circuitikz}
    /// Use up to eight continuous domain plots per circuitikz diagram, with explicit axes and labels:
    /// \begin{circuitikz}
    /// \draw[->] (-3,0) -- (3,0) node[right]{x}; \draw[->] (0,-2) -- (0,4) node[above]{y};
    /// \draw[domain=-2:2] plot (\x,{\x^2-1}); \end{circuitikz}
    /// Also supports sin, cos, tan (radians), exp, ln, sqrt, abs, pi and e. Example:
    /// \draw[domain=-pi:pi,dashed] plot (\x,{sin(\x)});
    /// Keep the domain increasing and free of singularities. Use plot coordinates {(0,0) (1,2) (2,1)} for data.
    /// Unsupported paths or unsafe domains keep the whole diagram literal. No plots in flowcharts.
    /// Embedded images remain intact in the source. Pages render them as hand-drawn outlines without their original colors.
    /// If color matters, explain this and offer a preview. Keep the image in the text rather than using it as the paper.
    pub markdown: String,
    /// Omit to create a draft. Supply the returned ID to append or edit.
    pub draft_id: Option<String>,
    /// Required when updating an existing draft.
    pub expected_revision: Option<u32>,
    /// One-based. Omit to append.
    pub section: Option<u32>,
    /// Set only on creation.
    pub title: Option<String>,
    /// Creation only. Omit for default built-ins or use [] to disable TeX extensions.
    /// An explicit list replaces the defaults and is applied in order (later rules win).
    /// Use built-in IDs from list_tex_packages, or {"custom":"id"} for a package the user
    /// selects from their configured file. The definitions are fixed for this draft.
    #[schemars(length(max = 32))]
    pub tex_packages: Option<Vec<crate::markdown::TexPackageChoice>>,
    /// For homework, including text alone, set homework=true. Omit font to use the bundled 李国夫手写体.ttf
    /// when available. Honor a named font, and use relaxed_handwriting=false for steadier letters if requested.
    /// Set only on creation.
    #[schemars(with = "Option<Style>")]
    pub style: Option<CreationStyle>,
}
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReplaceText {
    /// Bind this edit to the pending revise decision returned by advance_rsi_task.
    pub rsi_decision_id: Option<String>,
    pub draft_id: String,
    pub expected_revision: u32,
    pub section: u32,
    /// Exact whole line (normally 1–160 characters). A second occurrence anywhere in the section source, even within another line, is ambiguous.
    pub old_text: String,
    /// Different whole line. Normally use 1–160 letters (including Han characters), digits or interior ASCII spaces.
    pub new_text: String,
    /// Set true on a suggested retry for a long line or ordinary punctuation. Uses stored source and preserves image data.
    #[serde(default)]
    pub retry_plain: bool,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Describe {
    /// Pass with group to read this saved draft's effective values.
    pub draft_id: Option<String>,
    /// Requires draft_id and group. Omit to read the latest saved revision.
    pub revision: Option<u32>,
    /// Use {} to list group names, or group alone for its fields, units, ranges and choices.
    /// Use "layout" for line spacing and page geometry, not paper guide calibration.
    pub group: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Tune {
    /// Bind this edit to the pending revise decision returned by advance_rsi_task.
    pub rsi_decision_id: Option<String>,
    /// Request before/after values for up to two variation keys in changes. effective_changes omits keys whose effective value stayed the same.
    #[serde(default)]
    #[schemars(length(max = 2))]
    pub readback_variation: Vec<String>,
    /// Set to true only when the user wants to preserve manual glyph adjustments. Reject reflow that would stop applying them. Ink and camera changes can still be saved.
    #[serde(default)]
    pub preserve_local_adjustments: bool,
    /// Replace the writing area with 2..32 photo-space baselines from first to last writable row. On ruled paper trace both actual ends per row; on unruled paper choose the intended field. Pass [] to restore the original import calibration. Existing text is reflowed.
    /// Setting guides (including []) clears saved top_margin, bottom_margin, left_margin, right_margin, and text line_spacing unless those keys are included in changes in the same call.
    /// To keep specific overrides, resend only their approved saved values in changes; omit them to inherit from the paper. Restoring those numbers still reflows hand-placed text. If its placement must stay, also set preserve_local_adjustments=true. If refused, leave the draft as it is.
    pub paper_guides: Option<Vec<Guide>>,
    /// Import an absolute local TTF/OTF file into this draft. Its bytes are retained across restarts.
    pub font_path: Option<std::path::PathBuf>,
    /// Brief observable issue or user instruction that motivated this edit (max 320 characters).
    pub note: Option<String>,
    pub draft_id: String,
    /// Current revision returned by list_drafts or the last edit.
    pub expected_revision: u32,
    /// For math strokes use {"math_writing_style":"loose"} (scratch work) or "neat" (clean copy).
    /// For overall letter tilt use {"perturb_theta_sigma":0.07}. Group objects from describe_controls also work inside changes. Null restores a control.
    #[serde(default)]
    pub changes: serde_json::Map<String, serde_json::Value>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct List {
    /// Rows to skip in creation order. Omit with before_draft_id. The response echoes this skip count (default 0).
    pub offset: Option<u32>,
    /// For the next page, pass the exact next_before_draft_id returned by list_drafts.
    pub before_draft_id: Option<String>,
}

#[derive(Clone, Copy, Default, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum ReadView {
    Review,
    Trajectory,
    #[default]
    Excerpt,
    Summary,
    Source,
}

#[derive(Clone, Copy, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum ReviewPage {
    Number(u32),
    Last(LastPage),
}

#[derive(Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LastPage {
    Last,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Read {
    /// With view=review, retrieve the most recently recorded full-page measurement at this one-based
    /// page, or "last" to paginate the selected section at the same revision. With "last" or before_text,
    /// specify the section containing the requested body in a multi-section draft. Omit review_id.
    pub page: Option<ReviewPage>,
    /// For a page review just before an addition: an exact, distinctive fragment of the added Markdown.
    /// Uses the revision immediately before its unique introduction; repeated introductions are ambiguous. Omit revision.
    pub before_text: Option<String>,
    /// With view=review, retrieve one immutable measurement and its attributed feedback by ID instead of page.
    pub review_id: Option<String>,
    /// With trajectory, pass next_cursor to continue the same snapshot, including its filters. Omit offset.
    pub cursor: Option<String>,
    /// With trajectory, return only annotations from this source.
    pub feedback_origin: Option<FeedbackOrigin>,
    /// Default excerpt omits inline image bytes; summary omits text; source reads exact Markdown.
    /// In text views, style is the creation style and controls contains revision overrides.
    /// For effective math_writing_style use describe_controls(group="typography", draft_id, revision).
    pub view: Option<ReadView>,
    pub draft_id: String,
    /// Omit for latest.
    pub revision: Option<u32>,
    /// One-based. In trajectory, select events attributed to this section; omit for the whole draft, including global edits. Text views default to section 1.
    pub section: Option<u32>,
    /// Trajectory: matching events to skip. Text views: Unicode characters to skip.
    pub offset: Option<u32>,
    /// Trajectory: 1..50 matching events (default 12). Text views: 1..4000 characters (default 1000).
    pub limit: Option<u32>,
}
#[derive(Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum PreviewView {
    Review,
    Paper,
    Image,
    Layout,
}

#[derive(serde::Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Shape {
    /// Horizontal shear in degrees, -20..20. Positive displaces the bottom to the right.
    pub shear_degrees: i8,
    /// Top edge width relative to bottom, 80..120 percent. 100 makes parallel sides.
    pub top_width_percent: u8,
}

#[derive(Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NaturalLine {
    /// Start of the writing baseline in original preview pixels, at the selection's left edge.
    pub start: [u32; 2],
    /// End of the available baseline, in writing direction. Extra space stays blank.
    pub end: [u32; 2],
    /// Uniform size relative to the source layout, 50..200 (default 100). Reuse the same value on adjacent rows.
    pub scale_percent: Option<u8>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Nudge {
    /// Bind this edit to the pending revise decision returned by advance_rsi_task.
    pub rsi_decision_id: Option<String>,
    /// Optional short user feedback or observable reason to retain with this revision.
    pub note: Option<String>,
    pub draft_id: String,
    /// Use the revision returned by the layout that supplied these IDs. On conflict, read the latest layout and locate the intended text again.
    pub expected_revision: u32,
    pub section: u32,
    pub page: usize,
    /// Up to 32 glyph IDs from preview_handwriting(view="layout") on this page.
    pub ids: Vec<u32>,
    /// Move one complete drawing by its native diagram ID or raster illustration parent ID. Use
    /// place_center to translate the current outline and all labels together, or target_quad to
    /// map the original drawing into exact image corners. Supply only one of these adjustments.
    #[serde(default)]
    pub whole_drawing: bool,
    /// For a named text target, send its intended glyph text in ids order (one exact string per ID). A mismatch rejects the whole edit. For repeated text, use nearby words or position to select the occurrence.
    pub expected_texts: Option<Vec<String>>,
    /// Move this selection as a group so its mean glyph center lands at [x,y] on the preview. Use separately from dx, dy and shape.
    pub place_center: Option<[u32; 2]>,
    /// Place one source line along a worksheet baseline, preserving letter proportions, spacing, and baseline offsets in paper space. Use separately from other geometry changes.
    pub natural_line: Option<NaturalLine>,
    /// Exact stretch to the original block's TL,TR,BR,BL image destinations (for a 90° counterclockwise sidebar: BL,TL,TR,BR of the field). Use only for intentional four-corner warping. Replaces prior geometry.
    pub target_quad: Option<[[u32; 2]; 4]>,
    /// Absolute offsets in pixels from the original glyph position. Omitted fields retain their values.
    pub dx: Option<i32>,
    pub dy: Option<i32>,
    /// Percent of original size, 50..200.
    pub scale: Option<u8>,
    /// Clockwise rotation in degrees, -45..45 (engine coordinates).
    pub angle: Option<i8>,
    /// For text glyphs, a local multiplier of the draft-wide ink opacity, 0..100 percent. 100 adds no fading, 0 hides the glyph. This cannot exceed the global opacity.
    pub opacity: Option<u8>,
    /// Optional gradual fade within each selected glyph or diagram. Two [height %, opacity multiplier %]
    /// anchors in the unrotated glyph, top to bottom. Both coordinates are 0..100; heights must increase.
    /// Values extend beyond the ends. Example [[0,65],[60,100]] preserves the bottom 40%.
    /// Multiplies opacity. Pass [[0,100],[100,100]] to clear.
    pub opacity_ramp: Option<[[u8; 2]; 2]>,
    /// Stroke weight delta in pixels, -2..2, in 0.1 px steps.
    pub thickness: Option<f64>,
    /// Edge softness delta in pixels, -2..2, in 0.1 px steps.
    pub softness: Option<f64>,
    /// Local RGB ink, "#RRGGBB". Use "inherit" to restore the original ink.
    pub color: Option<String>,
    /// Optional residual glyph shape in paper space. Replaces prior shape; 0 degrees and 100 percent resets.
    pub shape: Option<Shape>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Preview {
    /// File a replayable evidence receipt for this active task and explicit revision.
    pub rsi_task_id: Option<String>,
    /// In image view, explicitly preview the ZIP PNG finish at the same native dimensions.
    /// Gaussian sigma in output pixels (0..2). Use 0 for the original. Add region to see a 1:1 detail.
    #[schemars(range(min = 0, max = 2))]
    pub export_blur_px: Option<f64>,
    /// In image view, use instead of export_blur_px for a gradual change of focus.
    /// Anchors are relative to the full output, including when requesting a native crop.
    pub export_blur_gradient: Option<crate::engine::export_blur::Gradient>,
    /// In review, compare with an earlier revision. Omit region for stored, data-only evidence (offset/limit paginate edits). With region, render paired crops.
    pub compare_revision: Option<u32>,
    /// Pin the earlier stored full-page check by ID. Requires view=review and compare_revision, without a region. The check must belong to that earlier revision, draft, section and page.
    pub before_review_id: Option<String>,
    /// 3..32 vertices in native output image pixels, origin top left. Layout selects glyph centers. Review measures the polygon and shows its bounding crop.
    pub region: Option<Vec<[i32; 2]>>,
    /// With review, region and compare_revision, mark the original position of moved content. The crop covers both polygons; differences outside their union cover the rest of the page.
    pub previous_region: Option<Vec<[i32; 2]>>,
    /// In layout view, only return raster illustration outlines and isolated details. Omit for generated circuitikz: its labels and lines are one glyph.
    pub illustrations_only: Option<bool>,
    /// Layout: whole drawings only, including native diagrams and raster illustration roots.
    pub drawings_only: Option<bool>,
    /// "image" (default), "paper" for saved stationery, "layout" for glyph geometry, or "review" for appearance evidence.
    /// For a hand-drawn diagram, compare its lines with nearby writing in a small review region at the same zoom.
    pub view: Option<PreviewView>,
    /// For image (the default): render the page again instead of reusing its cached PNG,
    /// e.g. after replacing a configured font file. Does not change the draft or file a review.
    #[serde(default)]
    pub fresh: bool,
    /// Layout mode: start index and number of glyphs (default 12, max 32).
    pub offset: Option<usize>,
    pub limit: Option<usize>,
    pub draft_id: String,
    pub revision: Option<u32>,
    /// Section number (one-based). Defaults to the first section.
    pub section: Option<u32>,
    /// Page within the section (one-based). Defaults to its first page.
    pub page: Option<usize>,
}
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Export {
    pub draft_id: String,
    /// For an RSI delivery, use the task ID from export_arguments. The task must have a selection.
    /// Omit revision to use that selection automatically. A supplied revision must match it.
    pub rsi_task_id: Option<String>,
    pub revision: Option<u32>,
    /// PDF includes the paper. ZIP contains page PNGs and respects the transparent_background ink control.
    pub format: Option<Format>,
    /// ZIP only. Gaussian blur sigma in original image pixels, 0..2 (default 0). Softens the whole finished page, including photographed paper, for this export only.
    #[schemars(range(min = 0, max = 2))]
    pub export_blur_px: Option<f64>,
    /// ZIP PNGs: two focus anchors on the full page, with normalized x/y (0..1) and sigma_px (0..2).
    /// Use instead of export_blur_px. Strength varies along the line and holds constant past each end.
    pub export_blur_gradient: Option<crate::engine::export_blur::Gradient>,
    /// Include the exported bytes as an embedded MCP resource for clients that can offer attachments.
    /// Up to 512 KiB before base64 encoding. Larger files stay available at the returned server path.
    #[serde(default)]
    pub include_file: bool,
    /// Optional host report: list only active homework experience IDs whose advice you actually used
    /// in this delivered revision (at most 16). Search results alone do not count.
    /// Omit if not reporting, or pass [] to report that none were used. Do not search just to fill this field.
    pub applied_experience_ids: Option<Vec<String>>,
}

#[derive(Clone, Copy, Deserialize, JsonSchema, PartialEq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FeedbackOrigin {
    UserQuote,
    ModelObservation,
}

impl FeedbackOrigin {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::UserQuote => "user_quote",
            Self::ModelObservation => "model_observation",
        }
    }
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReviewFeedback {
    pub draft_id: String,
    pub review_id: String,
    /// user_quote is reserved for the user's actual words; use model_observation for your interpretation.
    pub origin: FeedbackOrigin,
    /// Short, page-specific feedback, up to 320 characters.
    pub text: String,
}

#[cfg(test)]
mod seed_schema_tests {
    use super::{CreationStyle, Style};
    use serde_json::{Value, json};

    #[test]
    fn seed_schema_omits_random_default_without_changing_deserialization() {
        let schemas: Vec<Value> = (0..4)
            .map(|_| serde_json::to_value(schemars::schema_for!(Style)).unwrap())
            .collect();
        assert!(schemas.windows(2).all(|pair| pair[0] == pair[1]));
        let schema = &schemas[0];
        let seed = &schema["properties"]["seed"];
        assert_eq!(seed["type"], "integer");
        assert!(seed.get("default").is_none());
        assert!(
            !schema["required"]
                .as_array()
                .is_some_and(|fields| fields.contains(&json!("seed")))
        );
        assert!(schema["properties"]["font_size"].get("default").is_none());
        let automatic: CreationStyle = serde_json::from_value(json!({})).unwrap();
        assert_eq!(automatic.font_size, None);
        let chosen: CreationStyle = serde_json::from_value(json!({"font_size":34})).unwrap();
        assert_eq!(chosen.font_size, Some(34));

        let explicit: Style = serde_json::from_value(json!({"seed": 42})).unwrap();
        assert_eq!(explicit.seed, 42);
        assert_eq!(serde_json::to_value(&explicit).unwrap()["seed"], 42);
        let omitted: Style = serde_json::from_value(json!({})).unwrap();
        assert_eq!(omitted.font_size, 34);
    }
}

fn default_pen_mm() -> f64 {
    handwriting_core::writerstudio::Pen::default().diameter_mm
}

pub use handwriting_core::writerstudio::PlotterFormat;

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WriterStudio {
    pub draft_id: String,
    /// Omit for latest.
    pub revision: Option<u32>,
    /// Default 1, or all sections with all_pages.
    #[schemars(range(min = 1))]
    pub section: Option<u32>,
    /// Within section, default 1. Omit with all_pages.
    #[schemars(range(min = 1))]
    pub page: Option<usize>,
    #[serde(default)]
    pub all_pages: bool,
    /// Project file (.wsproj, default), 1:1 physical-millimetre single-line SVG (.svg, one page per call), vendor-neutral trajectory JSON (.json, panache-plotter v1 with top-left mm, guides, blocks, and sampled 0..1 ink pressure), offline GRBL/grblHAL/Marlin/Klipper G-code (.gcode, one page per call), or classic HP-GL (.hpgl, one page per call, 40 integer units/mm).
    #[serde(default)]
    pub format: PlotterFormat,
    /// Optional GRBL/grblHAL/Marlin/Klipper parameters when format is "gcode" (Z-axis spring pressure/taper, servo dialect including klipper_set_servo and grblhal_m68, park_mm parking/swap coordinate, dry-run framing, two-point alignment, multi-pen swap pause, bed bounds, dot_dwell_ms for gel/fountain-pen dots, merge_gap_mm to keep micro-gaps pen-down, progress="off"|"comments"|"m73"|"lcd" for 1-based resume markers and M73/M117 LCD telemetry; rejected in mode="frame", avoid m73/lcd on stock 8-bit GRBL 1.1). Rejected for other formats.
    #[serde(default)]
    pub gcode: Option<handwriting_core::writerstudio::GcodeConfig>,
    /// Optional classic HP-GL parameters when format is "hpgl" (origin, offset_mm, angle_deg, two_point_align, velocity_cm_s, pen force FS 1..=8, 8-slot pen_carousel mapping, bed_mm bounds, park_mm end park, frame_only inkless framing quad, merge_gap_mm to chain micro-gaps with PD). Rejected for other formats.
    #[serde(default)]
    pub hpgl: Option<handwriting_core::writerstudio::HpglConfig>,
    /// SVG grouping when format is "svg": blocks (default, WriterStudio compatible), by_color (AxiDraw/vpype Inkscape layers), by_kind, axidraw (adds non-plotting %0-guide paper/ruling/ink-bbox/registration layer and !pause-pen-* layers between colors), or preview (adds non-plotting %0-travel air/swap travel and %0-direction start-dot/chevron diagnostic layers on top of axidraw).
    #[serde(default)]
    pub svg_grouping: handwriting_core::writerstudio::SvgGrouping,
    /// Optional uniform arc-length subdivision step in mm (0.1..=50) when format is "json" for SCARA/BrachioGraph inverse kinematics.
    #[schemars(range(min = 0.1, max = 50))]
    #[serde(default)]
    pub max_segment_mm: Option<f64>,
    /// Full sheet width including margins. Height scales to match.
    #[schemars(range(min = 10, max = 1000))]
    pub width_mm: f64,
    /// Measured pen line width.
    #[serde(default = "default_pen_mm")]
    #[schemars(range(min = 0.1, max = 2))]
    pub pen_mm: f64,
    #[serde(default)]
    pub mode: handwriting_core::writerstudio::Mode,
    /// Width compensation strategy: "off" (pen tip only), "light" or "full" (extra parallel overlap passes on wide strokes), or "pressure" (no extra passes; measures per-point physical ink widths into optional widths in .wsproj, widths_mm in .plotter.json, and [P5, P95] Z-axis depth when z_pressure_mm > 0).
    #[serde(default)]
    pub compensation: handwriting_core::writerstudio::Compensation,
    /// Expand pinpoint open dot strokes into a subtle tilted rolling micro-orbit so gel/rollerball pens reliably transfer ink across all five export formats. Rejected when calibration=true.
    #[serde(default)]
    pub dot_dab: bool,
    /// Emit a deterministic 4-block pure-vector hardware calibration sheet (fiducials A/B + 5/10 mm ruler, 0.15..0.50 mm nib overlap gauge, 4.0..0.05 mm lift/dot_dwell_ms ladder, CCW 11-o'clock circles + chevrons + 3-stroke box) instead of rendering manuscript text.
    #[serde(default)]
    pub calibration: bool,
    /// Optional explicit calibration sheet height in mm (80..=1000) when calibration=true; defaults to the draft paper aspect ratio.
    #[schemars(range(min = 80, max = 1000))]
    #[serde(default)]
    pub calibration_height_mm: Option<f64>,
    /// Embed files up to 512 KiB.
    #[serde(default)]
    pub include_file: bool,
}

#[cfg(test)]
mod tests {
    use super::WriterStudio;
    use serde_json::{Value, json};

    #[test]
    fn compensation_schema_is_flat_enum_with_pressure() {
        let root: Value = serde_json::to_value(schemars::schema_for!(WriterStudio)).unwrap();
        let comp = root
            .pointer("/$defs/Compensation")
            .or_else(|| root.pointer("/properties/compensation"))
            .expect("compensation schema must exist");
        assert!(
            comp.get("oneOf").is_none(),
            "Compensation schema must remain a flat enum, got: {comp}"
        );
        assert_eq!(
            comp.get("enum"),
            Some(&json!(["off", "light", "full", "pressure"])),
            "Unexpected Compensation enum: {comp}"
        );
    }
}
