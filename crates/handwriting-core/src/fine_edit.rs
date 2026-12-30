//! 2026-11-18：按排版单元保存墨迹及页面坐标，供客户端实时编辑和导出。
use crate::{Cancellation, Error, LayoutStyle, Parameters, Result, export, ink_effects};
use base64::{Engine, engine::general_purpose::STANDARD};
use image::{GrayImage, Pixel, Rgba, RgbaImage};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Adjustment {
    pub id: u32,
    pub dx: i32,
    pub dy: i32,
    pub scale: u8,
    pub angle: i8,
    pub opacity: u8,
    // 2026-11-27：以未变换图块高度为坐标，在两个锚点间渐变笔迹浓度。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opacity_ramp: Option<OpacityRamp>,
    pub color: Option<[u8; 3]>,
    // 2026-11-18：相对全局设置的偏移，以 0.1 px 为单位。
    #[serde(default)]
    pub thickness: i8,
    #[serde(default)]
    pub softness: i8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warp: Option<[f64; 8]>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(transparent)]
pub struct OpacityRamp(pub [[u8; 2]; 2]);

impl OpacityRamp {
    pub fn valid(self) -> bool {
        self.0[0][0] < self.0[1][0] && self.0.into_iter().flatten().all(|v| v <= 100)
    }

    fn multiplier(self, position: f64) -> f64 {
        let [[start, a], [end, b]] = self.0.map(|pair| pair.map(f64::from));
        let t = ((position - start) / (end - start)).clamp(0., 1.);
        (a + t * (b - a)) / 100.
    }
}

impl Adjustment {
    pub fn hides_ink(&self) -> bool {
        self.opacity == 0
            || self
                .opacity_ramp
                .is_some_and(|ramp| ramp.0.iter().all(|point| point[1] == 0))
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Adjustments {
    pub key: String,
    pub glyphs: Vec<Adjustment>,
}

/// Original paper-space ink bounds, before any per-glyph adjustment.
#[derive(Serialize)]
pub struct GlyphBounds {
    #[serde(skip)]
    pub is_grid_table: bool,
    #[serde(skip)]
    pub is_text: bool,
    #[serde(skip)]
    pub is_native_diagram: bool,
    #[serde(skip)]
    pub node_count: u32,
    pub illustration: Option<u32>,
    pub id: u32,
    pub bounds: [i32; 4],
    pub source_utf16: Option<[u32; 2]>,
    pub baseline: i32,
}

/// Inspect a one-based page without encoding or exposing its glyph mask atlas.
pub fn inspect_page(
    request: &crate::RenderRequest,
    page: usize,
    cancel: &Cancellation,
) -> Result<(String, Vec<GlyphBounds>)> {
    if !request.params.fine_edit || !(1..=request.limits.max_pages).contains(&page) {
        return Err(Error::new("invalid_parameter", "Invalid fine edit page"));
    }
    let mut geometry = None;
    let pages = crate::render::render_pages(request, cancel, page, |i, _, ink| {
        if i + 1 == page
            && let Some(crate::render::PageInk::Fine(tiles)) = ink
        {
            geometry = Some(
                tiles
                    .into_iter()
                    .map(|t| GlyphBounds {
                        is_grid_table: t.is_grid_table,
                        id: t.id,
                        node_count: t.node_count,
                        is_text: t.is_text,
                        is_native_diagram: t.is_native_diagram,
                        illustration: t.illustration,
                        bounds: [t.x, t.y, t.mask.width() as i32, t.mask.height() as i32],
                        source_utf16: t.source,
                        baseline: t.baseline,
                    })
                    .collect(),
            );
        }
        Ok(())
    })?;
    Ok((
        document_key(&request.text, &request.params),
        geometry.ok_or_else(|| {
            Error::new(
                "invalid_page",
                format!("Page {page} not found; available page count: {pages}"),
            )
        })?,
    ))
}

/// Inspect glyph bounds across pages `1..=max_page` in one layout pass so callers
/// such as `panache-plot` can apply `\textcolor` spans without re-rendering per page.
pub fn inspect_pages(
    request: &crate::RenderRequest,
    max_page: usize,
    cancel: &Cancellation,
) -> Result<(String, Vec<GlyphBounds>)> {
    if !request.params.fine_edit || !(1..=request.limits.max_pages).contains(&max_page) {
        return Err(Error::new("invalid_parameter", "Invalid fine edit page"));
    }
    let mut all = Vec::new();
    crate::render::render_pages(request, cancel, max_page, |_, _, ink| {
        if let Some(crate::render::PageInk::Fine(tiles)) = ink {
            all.extend(tiles.into_iter().map(|t| GlyphBounds {
                is_grid_table: t.is_grid_table,
                id: t.id,
                node_count: t.node_count,
                is_text: t.is_text,
                is_native_diagram: t.is_native_diagram,
                illustration: t.illustration,
                bounds: [t.x, t.y, t.mask.width() as i32, t.mask.height() as i32],
                source_utf16: t.source,
                baseline: t.baseline,
            }));
        }
        Ok(())
    })?;
    Ok((document_key(&request.text, &request.params), all))
}

/// Map top-level parsed `Node` indices (matching `GlyphBounds::id` for non-illustration tiles)
/// to UTF-16 ranges in `text`, including across `---` page breaks and structured math nodes.
///
/// Unlike `GlyphBounds::source_utf16`, this does not alter client `fine_edit` contracts.
pub fn node_utf16_ranges(text: &str, p: &Parameters) -> Option<Vec<[u32; 2]>> {
    use crate::text::circuit::LabelSyntax;
    let edition = LayoutVersion::for_document(text, p);
    let fine_layout = edition.math_layout(text, p);
    let label_syntax = match edition {
        LayoutVersion::Fine23 => LabelSyntax::Meters,
        LayoutVersion::Fine24 => LabelSyntax::Ellipse,
        LayoutVersion::Fine27 => LabelSyntax::Plots,
        LayoutVersion::Fine28 | LayoutVersion::Fine29 => LabelSyntax::Combined,
        LayoutVersion::Fine30 | LayoutVersion::Fine31 => LabelSyntax::ExtendedCircuit,
        _ if fine_layout >= LayoutVersion::Fine11 => LabelSyntax::UprightUnits,
        _ if fine_layout >= LayoutVersion::Fine8 => LabelSyntax::ExtendedUnits,
        _ => LabelSyntax::Legacy,
    };
    let syntax = crate::text::InlineSyntax {
        slash_scripts: edition.slash_scripts(),
        root: edition.root_syntax(),
        eval: edition.eval_syntax(),
        binom: edition.binom_syntax(),
        cancel: edition.cancel_syntax(),
    };
    crate::text::parse_node_utf16_ranges(
        text,
        p.english_spacing,
        p.first_line_indent || p.monospaced,
        label_syntax,
        syntax,
    )
}

impl Adjustments {
    pub(crate) fn parse(raw: &str) -> Result<Self> {
        let invalid = || Error::new("invalid_parameter", "fine_edits");
        // 2026-11-19：保留万字调整上限，为每个字的透视系数留出空间。
        if raw.len() > 4_000_000 {
            return Err(invalid());
        }
        let value: Self = serde_json::from_str(raw).map_err(|_| invalid())?;
        if !value.valid() {
            return Err(invalid());
        }
        Ok(value)
    }

    pub(crate) fn valid(&self) -> bool {
        self.key.len() == 64
            && self.key.bytes().all(|b| b.is_ascii_hexdigit())
            && self.glyphs.len() <= 10_000
            && self.glyphs.iter().all(|v| {
                (-65535..=65535).contains(&v.dx)
                    && (-65535..=65535).contains(&v.dy)
                    && (50..=200).contains(&v.scale)
                    && (-45..=45).contains(&v.angle)
                    && v.opacity <= 100
                    && v.opacity_ramp.is_none_or(OpacityRamp::valid)
                    && (-20..=20).contains(&v.thickness)
                    && (-20..=20).contains(&v.softness)
                    && v.warp
                        .is_none_or(|m| m.into_iter().all(|value| value.abs() <= 65_535.))
            })
    }
}

// Crop extents set the pivot and gradient domain; keep them when reopening saved edits.
// Fine4 introduced coverage masks; Fine5 drew all Ω/μ. Fine6 selects Greek forms per
// primary font. Fine7 also adapts set notation. Fine8 recognizes more circuit unit labels.
// Fine9 separates touching nested radical roofs. Fine10 preserves literal frames.
// Fine11 distinguishes implicit delimiter spaces in upright circuit micro-units. Fine10 recognizes prepared literal code.
// Fine12 matches the weight of a neat radical roof to its resized native hook.
// Fine13 uses a uniform round pen for loose mathematical strokes.
// Fine14 takes the radical's pen weight from the writing around it in both modes.
// Fine15 gives loose fraction bars a continuous pen trajectory.
// Fine16 continues a loose radical's hook into its own swept rule.
// Fine17 varies round-nib contact along loose pen paths.
// Fine18 changes loose hook, rule, integral and Greek return trajectories.
// Fine19 keeps the drawn single strokes of loose ξ, ζ and ν together during placement.
// Fine20 changes only the strokes of handwritten boxes.
// Fine21 adds font-weighted matrix delimiters and written neat radical/fraction paths.
// Fine22 writes paired harpoons with the same pen as annotated equilibrium arrows.
// Fine23 turns circuits with ammeters or voltmeters from literal source into one tile.
// Fine24 turns flowcharts with ellipse nodes from literal source into one tile.
// Fine25 gives neat kappa and its cursive variant their own fallback pen strokes.
// Fine26 writes nabla, partial and h-bar on the paper pen's baseline.
// Fine27 turns diagrams with function plots from literal source into one tile.
// Fine22–27 were independent branches. Fine28 combines their features on one page.
// Fine29 adds handwritten contour/surface integrals, classical analysis/cardinal, geometry, morphism, and diagonal ellipsis glyphs.
// Fine30 unifies the v1.29.0 typography (BMP blackboard capitals, CJK slash guard, symmetric slash operands), circuit (including elementary plots, dashed paths, variable/controlled symbols, named nodes, midway nodes on non-short branches, outward horizontal/node labels, plot coordinates, rectangles, and circles), MathPen symbol, structured math (horizontal braces, ⟦ root: ... ⟧, Unicode root index guard, ⟦ eval: ... ⟧ evaluation bars, ⟦ binom: ... ⟧ binomials, ⟦ cancel: ... ⟧ strike-throughs, ⟦ prescript: ... ⟧ prescripts), staggered consecutive Node::Scripts columns, and big-operator/script updates while preserving Fine2..Fine29 saved layouts.
// Fine31 anchors measured polylines, varies diagram shafts and supports handwritten grid dashes.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum LayoutVersion {
    Fine2,
    Fine3,
    Fine4,
    Fine5,
    Fine6,
    Fine7,
    Fine8,
    Fine9,
    Fine10,
    Fine11,
    Fine12,
    Fine13,
    Fine14,
    Fine15,
    Fine16,
    Fine17,
    Fine18,
    Fine19,
    Fine20,
    Fine21,
    Fine22,
    Fine23,
    Fine24,
    Fine25,
    Fine26,
    Fine27,
    Fine28,
    Fine29,
    Fine30,
    Fine31,
}

impl LayoutVersion {
    pub(crate) const CURRENT: Self = Self::Fine19;

    fn prefix(self) -> &'static [u8] {
        match self {
            Self::Fine2 => b"panache-fine-2\0",
            Self::Fine3 => b"panache-fine-3\0",
            Self::Fine4 => b"panache-fine-4\0",
            Self::Fine5 => b"panache-fine-5\0",
            Self::Fine6 => b"panache-fine-6\0",
            Self::Fine7 => b"panache-fine-7\0",
            Self::Fine8 => b"panache-fine-8\0",
            Self::Fine9 => b"panache-fine-9\0",
            Self::Fine10 => b"panache-fine-10\0",
            Self::Fine11 => b"panache-fine-11\0",
            Self::Fine12 => b"panache-fine-12\0",
            Self::Fine13 => b"panache-fine-13\0",
            Self::Fine14 => b"panache-fine-14\0",
            Self::Fine15 => b"panache-fine-15\0",
            Self::Fine16 => b"panache-fine-16\0",
            Self::Fine17 => b"panache-fine-17\0",
            Self::Fine18 => b"panache-fine-18\0",
            Self::Fine19 => b"panache-fine-19\0",
            Self::Fine20 => b"panache-fine-20\0",
            Self::Fine21 => b"panache-fine-21\0",
            Self::Fine22 => b"panache-fine-22\0",
            Self::Fine23 => b"panache-fine-23\0",
            Self::Fine24 => b"panache-fine-24\0",
            Self::Fine25 => b"panache-fine-25\0",
            Self::Fine26 => b"panache-fine-26\0",
            Self::Fine27 => b"panache-fine-27\0",
            Self::Fine28 => b"panache-fine-28\0",
            Self::Fine29 => b"panache-fine-29\0",
            Self::Fine30 => b"panache-fine-30\0",
            Self::Fine31 => b"panache-fine-31\0",
        }
    }

    pub(crate) fn for_document(text: &str, p: &Parameters) -> Self {
        let current_math = Self::current_math(text, p);
        if p.fine_edit
            && let Some(edits) = &p.fine_edits
        {
            let older: &[Self] = if p.math_writing_style == crate::MathWritingStyle::Loose {
                // Fine12 only changed neat roots. Older loose drafts use Fine11.
                &[
                    Self::Fine18,
                    Self::Fine17,
                    Self::Fine16,
                    Self::Fine15,
                    Self::Fine14,
                    Self::Fine13,
                    Self::Fine11,
                ]
            } else {
                &[
                    Self::Fine12,
                    Self::Fine11,
                    Self::Fine10,
                    Self::Fine9,
                    Self::Fine8,
                    Self::Fine7,
                    Self::Fine6,
                    Self::Fine5,
                    Self::Fine4,
                    Self::Fine3,
                    Self::Fine2,
                ]
            };
            // Include Fine14 for neat root drafts, which previously reached it by default.
            for version in [
                Self::Fine31,
                Self::Fine30,
                Self::Fine29,
                Self::Fine28,
                Self::Fine27,
                Self::Fine26,
                Self::Fine25,
                Self::Fine24,
                Self::Fine23,
                Self::Fine22,
                Self::Fine21,
                Self::Fine20,
                current_math,
            ]
            .into_iter()
            .chain(older.iter().copied())
            {
                if edits.key == layout_key(text, p, version.prefix()) {
                    return version;
                }
            }
        }
        let mut edition = current_math;
        // Quoted table cells and labels can contain JSON-escaped symbols.
        let escaped = |codes: &[&str]| {
            text.contains('⟦')
                && text.split(r"\u").skip(1).any(|tail| {
                    tail.get(..4)
                        .is_some_and(|code| codes.iter().any(|c| code.eq_ignore_ascii_case(c)))
                })
        };
        if text.contains(['⇌', '⇋']) || escaped(&["21cb", "21cc"]) {
            edition = edition.with_feature(Self::Fine22);
        }
        if p.math_writing_style == crate::MathWritingStyle::Neat
            && (text.contains(['κ', 'ϰ'])
                || has_tex_command(text, &["kappa", "varkappa"])
                || escaped(&["03ba", "03f0"]))
        {
            edition = edition.with_feature(Self::Fine25);
        }
        if text.contains(['∇', '∂', 'ℏ']) || escaped(&["2207", "2202", "210f"]) {
            edition = edition.with_feature(Self::Fine26);
        }
        if text.contains([
            '∯', '∰', '∲', '∳', '℘', 'ℜ', 'ℑ', 'ℶ', 'ℷ', 'ℸ', '∟', '⊿', '⊶', '⊷', '⊸', '⊹', '⋰',
            '⋱',
        ]) || escaped(&[
            "222f", "2230", "2232", "2233", "2118", "211c", "2111", "2136", "2137", "2138", "221f",
            "22bf", "22b6", "22b7", "22b8", "22b9", "22f0", "22f1",
        ]) {
            edition = edition.with_feature(Self::Fine29);
        }
        if text.contains(['⌊', '⌋', '⌈', '⌉', '⟨', '⟩', '〈', '〉'])
            || escaped(&[
                "2308", "2309", "230a", "230b", "27e8", "27e9", "2329", "232a",
            ])
        {
            edition = edition.with_feature(Self::Fine30);
        }
        if text.contains(['⨁', '⨂', '⨀', '⨿', '∐', '⌣', '⌢', '↦', '⟼'])
            || escaped(&[
                "2a00", "2a01", "2a02", "2a3f", "2210", "2322", "2323", "21a6", "27fc",
            ])
        {
            edition = edition.with_feature(Self::Fine30);
        }
        if text.contains([
            '⩽', '⩾', '⪕', '⪖', '⪇', '⪈', '⪅', '⪆', '⪉', '⪊', '⪵', '⪶', '⪷', '⪸', '⪹', '⪺',
        ]) || escaped(&[
            "2a7d", "2a7e", "2a85", "2a86", "2a87", "2a88", "2a89", "2a8a", "2a95", "2a96", "2ab5",
            "2ab6", "2ab7", "2ab8", "2ab9", "2aba",
        ]) {
            edition = edition.with_feature(Self::Fine30);
        }
        if text.contains([
            '⊢', '⊣', '⊬', '⊨', '⊭', '≺', '≻', '≼', '≽', '⋠', '⋡', '⊲', '⊳', '⊴', '⊵', '⋈', '⋉',
            '⋊',
        ]) || escaped(&[
            "22a2", "22a3", "22ac", "22a8", "22ad", "227a", "227b", "227c", "227d", "22e0", "22e1",
            "22b2", "22b3", "22b4", "22b5", "22c8", "22c9", "22ca",
        ]) {
            edition = edition.with_feature(Self::Fine30);
        }
        if text.contains([
            '↪', '↩', '↠', '↞', '↣', '↢', '⇀', '⇁', '↼', '↽', '↾', '↿', '⇉', '⇇', '⇄', '⇆',
        ]) || escaped(&[
            "21aa", "21a9", "21a0", "219e", "21a3", "21a2", "21c0", "21c1", "21bc", "21bd", "21be",
            "21bf", "21c9", "21c7", "21c4", "21c6",
        ]) {
            edition = edition.with_feature(Self::Fine30);
        }
        if text.contains([
            '≔', '≕', '≜', '⋖', '⋗', '≊', '≂', '≎', '≏', '≆', '≇', '⊕', '⊖', '⊗', '⊘', '⊞', '⊟',
            '⊠', '⊡',
        ]) || escaped(&[
            "2254", "2255", "225c", "22d6", "22d7", "224a", "2242", "224e", "224f", "2246", "2247",
            "2295", "2296", "2297", "2298", "229e", "229f", "22a0", "22a1",
        ]) {
            edition = edition.with_feature(Self::Fine30);
        }
        if text.contains([
            '⊀', '⊁', '⋪', '⋫', '⋬', '⋭', '≁', '≄', '≉', '⊩', '⊪', '⊮', '⊯', '⋔', '≬', '⇜', '⇝',
            '↭',
        ]) || escaped(&[
            "2280", "2281", "22ea", "22eb", "22ec", "22ed", "2241", "2244", "2249", "22a9", "22aa",
            "22ae", "22af", "22d4", "226c", "21dc", "21dd", "21ad",
        ]) {
            edition = edition.with_feature(Self::Fine30);
        }
        if text.contains([
            '⌜', '⌝', '⌞', '⌟', '⟪', '⟫', '〚', '〛', '⟬', '⟭', '⦇', '⦈', '⦉', '⦊', '∡', '∢', '⊺',
            '⋆', '≍', '≭', '↺', '↻', '↶', '↷',
        ]) || escaped(&[
            "231c", "231d", "231e", "231f", "27ea", "27eb", "301a", "301b", "27ec", "27ed", "2987",
            "2988", "2989", "298a", "2221", "2222", "22ba", "22c6", "224d", "226d", "21ba", "21bb",
            "21b6", "21b7",
        ]) {
            edition = edition.with_feature(Self::Fine30);
        }
        if text.contains([
            '≰', '≱', '∤', '∦', '≶', '≷', '⋚', '⋛', '≑', '≒', '≓', '≗', '≘', '≙', '≚', '≛', '∹',
            '⫫',
        ]) || escaped(&[
            "2270", "2271", "2224", "2226", "2276", "2277", "22da", "22db", "2251", "2252", "2253",
            "2257", "2258", "2259", "225a", "225b", "2239", "2aeb",
        ]) {
            edition = edition.with_feature(Self::Fine30);
        }
        if text.contains([
            '′', '″', '‴', '⁗', '‵', '‶', '‷', 'ℓ', 'ℵ', '℧', '∘', '∙', '⋄', '⋇', '≀', '⊙', '⊚',
            '⊛', '⊝',
        ]) || escaped(&[
            "2032", "2033", "2034", "2057", "2035", "2036", "2037", "2113", "2135", "2127", "2218",
            "2219", "22c4", "22c7", "2240", "2299", "229a", "229b", "229d",
        ]) {
            edition = edition.with_feature(Self::Fine30);
        }
        if text.contains(['ℂ', 'ℍ', 'ℕ', 'ℙ', 'ℚ', 'ℝ', 'ℤ'])
            || escaped(&["2102", "210d", "2115", "2119", "211a", "211d", "2124"])
            || text.chars().any(|c| {
                crate::fonts::CALLIGRAPHIC_CAPITALS.contains(c)
                    || crate::fonts::BLACKBOARD_CAPITALS.contains(c)
                    || crate::fonts::FRAKTUR_LETTERS.contains(c)
            })
            || text.contains(['∑', 'Σ', '∏', '∫', '∬', '∭', '∮', '∲', '∳', '∞'])
            || escaped(&[
                "212c", "2130", "2131", "210b", "2110", "2112", "2133", "211b", "212d", "210c",
                "2111", "211c", "2128", "2211", "03a3", "220f", "222b", "222c", "222d", "222e",
                "2232", "2233", "221e",
            ])
        {
            edition = edition.with_feature(Self::Fine30);
        }
        if text.contains([
            '⨌', '⦵', '⟮', '⟯', '⎰', '⎱', '□', '■', '◊', '▹', '∠', '‖', '∥', '≢', '∷', '∴', '∵',
            '∝', '≃', '≅', '⪯', '⪰', '≪', '≫', '⋮', '⋯', '↑', '↓', '↕', '⇑', '⇓', '⇕', '↤', '⟻',
            '⟵', '⟶', '⟷', '⟸', '⟹', '⟺', '‰', '‱', '†', '‡', '℃', '℉', '⋀', '⋁', '\u{030a}',
            '\u{20db}', '\u{20dc}', '\u{20e1}', '\u{0332}',
        ]) || escaped(&[
            "2a0c", "29b5", "27ee", "27ef", "23b0", "23b1", "25a1", "25a0", "25ca", "25b9", "2220",
            "2016", "2225", "2262", "2237", "2234", "2235", "221d", "2243", "2245", "2aaf", "2ab0",
            "226a", "226b", "22ee", "22ef", "2191", "2193", "2195", "21d1", "21d3", "21d5", "21a4",
            "27fb", "27f5", "27f6", "27f7", "27f8", "27f9", "27fa", "2030", "2031", "2020", "2021",
            "2103", "2109", "22c0", "22c1", "030a", "20db", "20dc", "20e1", "0332",
        ]) {
            edition = edition.with_feature(Self::Fine30);
        }
        let may_have_shapes = text.contains(crate::text::circuit::BEGIN)
            && (text.contains("coordinates")
                || text.contains("rectangle")
                || text.contains("circle"));
        let may_have_diagram = may_have_shapes
            || (text.contains(crate::text::circuit::BEGIN)
                && (text.contains("ammeter")
                    || text.contains("voltmeter")
                    || text.contains("ellipse")
                    || text.contains("plot")
                    || text.contains("dashed")
                    || text.contains("vR")
                    || text.contains("vC")
                    || text.contains("cV")
                    || text.contains("cI")
                    || text.contains("cvsource")
                    || text.contains("cisource")
                    || text.contains("variable ")
                    || text.contains("controlled ")
                    || text.contains("\\node")
                    || (text.contains("node") && text.contains('('))
                    || text.contains("midway")
                    || text.contains("above")
                    || text.contains("below")
                    || text.contains('=')));
        let check_descender = may_have_descender_superscript(text);
        let may_have_prime_script = (text.contains(['\'', '′', '″', '‴', '⁗', '‵', '‶', '‷'])
            || escaped(&[
                "0027", "2032", "2033", "2034", "2057", "2035", "2036", "2037",
            ]))
            && (text.contains(['_', '^'])
                || text
                    .chars()
                    .any(|c| !c.is_ascii() && crate::text::script_char(c).is_some())
                || (text.contains('⟦') && text.contains(r"\u")));
        let may_have_consecutive_scripts = may_have_consecutive_scripts(text, escaped(&["2060"]));
        if may_have_diagram
            || check_descender
            || may_have_prime_script
            || may_have_consecutive_scripts
            || text.contains(['⟦', '√', '∛', '∜'])
            || has_tex_command(text, &["sqrt"])
            || has_fraction(text)
        {
            let prepared = crate::text::normalize_prepared(
                text,
                p.english_spacing,
                p.first_line_indent || p.monospaced,
            );
            let nodes = crate::text::parse(&prepared);
            if nodes.iter().any(|node| {
                use crate::text::{Node, TableKind, TableRule};
                match node {
                    Node::Diagram(_) => true,
                    Node::Circuit(c) => c.coordinate_plots.iter().any(|&i| c.plots[i].len() > 2),
                    Node::Table(t) => {
                        // The ink toggle must not change the fine layout key.
                        t.kind == TableKind::Grid
                            && t.horizontal
                                .iter()
                                .chain(&t.vertical)
                                .any(|r| *r == TableRule::Dashed)
                    }
                    _ => false,
                }
            }) {
                return Self::Fine31;
            }
            if may_have_shapes {
                fn count_circuits(nodes: &[crate::text::Node]) -> usize {
                    use crate::text::Node;
                    nodes
                        .iter()
                        .map(|n| match n {
                            Node::Circuit(_) => 1,
                            Node::Table(t) => {
                                t.rows.iter().flatten().map(|c| count_circuits(c)).sum()
                            }
                            Node::Fraction(a, b)
                            | Node::Radical(a, b)
                            | Node::Binomial(a, b)
                            | Node::StyledBinomial {
                                upper: a, lower: b, ..
                            } => count_circuits(a) + count_circuits(b),
                            Node::InferenceRule(r) => {
                                r.premises.iter().map(|p| count_circuits(p)).sum::<usize>()
                                    + count_circuits(&r.conclusion)
                                    + count_circuits(&r.left)
                                    + count_circuits(&r.right)
                            }
                            Node::VerticalArrow(va) => {
                                count_circuits(&va.left) + count_circuits(&va.right)
                            }
                            Node::Accent(body, _)
                            | Node::Boxed { body, .. }
                            | Node::Cancel { body, .. } => count_circuits(body),
                            Node::Scripts { upper, lower } => {
                                count_circuits(upper) + count_circuits(lower)
                            }
                            Node::Arrow(a) => count_circuits(&a.above) + count_circuits(&a.below),
                            Node::Stack { base, above, below }
                            | Node::Prescript { base, above, below } => {
                                count_circuits(base) + count_circuits(above) + count_circuits(below)
                            }
                            Node::HorizontalBrace { body, label, .. } => {
                                count_circuits(body) + count_circuits(label)
                            }
                            Node::EvalBar {
                                body, lower, upper, ..
                            } => {
                                count_circuits(body) + count_circuits(lower) + count_circuits(upper)
                            }
                            _ => 0,
                        })
                        .sum()
                }
                let legacy = crate::text::parse_with_literal_frames(
                    &prepared,
                    crate::text::circuit::LabelSyntax::Combined,
                    crate::text::SlashScripts::Symmetric,
                    crate::text::RootSyntax::General,
                    crate::text::EvalSyntax::General,
                    crate::text::BinomSyntax::General,
                    crate::text::CancelSyntax::General,
                );
                if count_circuits(&nodes) > count_circuits(&legacy) {
                    edition = edition.with_feature(Self::Fine30);
                }
            }
            if may_have_prime_script && contains_prime_script(&nodes) {
                edition = edition.with_feature(Self::Fine30);
            }
            if may_have_consecutive_scripts && contains_consecutive_scripts(&nodes) {
                edition = edition.with_feature(Self::Fine30);
            }
            for node in &nodes {
                let crate::text::Node::Circuit(c) = node else {
                    continue;
                };
                if c.segments
                    .iter()
                    .any(|s| matches!(s.kind.as_str(), "ammeter" | "voltmeter"))
                {
                    edition = edition.with_feature(Self::Fine23);
                }
                if c.decorations.iter().any(|d| d.kind == "ellipse") {
                    edition = edition.with_feature(Self::Fine24);
                }
                if c.elementary_plots
                    || c.plot_dashes.iter().any(|d| d.is_dashed())
                    || c.segments.iter().any(|s| s.dash.is_dashed())
                {
                    edition = edition.with_feature(Self::Fine30);
                } else if !c.plots.is_empty() {
                    edition = edition.with_feature(Self::Fine27);
                }
                // Include `"open"` here (unlike clearance) because non-short midway requires ExtendedCircuit.
                let has_component_midway = c.decorations.iter().any(|d| {
                    c.segments.iter().any(|s| {
                        s.kind != "short"
                            && ((s.start.0 + s.end.0) / 2. - d.point.0).abs() <= 1e-4
                            && ((s.start.1 + s.end.1) / 2. - d.point.1).abs() <= 1e-4
                    })
                });
                let has_vertical_label = c.decorations.iter().any(|d| {
                    matches!(
                        d.kind.as_str(),
                        "above"
                            | "below"
                            | "above left"
                            | "above right"
                            | "below left"
                            | "below right"
                    )
                }) || c.segments.iter().any(|s| {
                    let dx = s.end.0 - s.start.0;
                    let dy = s.end.1 - s.start.1;
                    let len = dx.hypot(dy);
                    len > 0.
                        && (dy / len).abs() <= 0.5
                        && s.labels.iter().any(|l| {
                            l.text.contains([
                                '/', '^', '_', '⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹',
                                '₀', '₁', '₂', '₃', '₄', '₅', '₆', '₇', '₈', '₉', 'ⁿ', 'ᵢ', 'ⱼ',
                                'ₖ', 'ₘ', 'ₓ', '⁺', '⁻',
                            ])
                        })
                });
                if has_component_midway || has_vertical_label {
                    edition = edition.with_feature(Self::Fine30);
                }
                if c.extended_nodes
                    || c.segments
                        .iter()
                        .any(|s| matches!(s.kind.as_str(), "vR" | "vC" | "cV" | "cI"))
                {
                    edition = edition.with_feature(Self::Fine30);
                }
            }
            if (check_descender && contains_descender_superscript(&nodes))
                || slash_operands_change(&prepared, &nodes)
                || (text.contains('⟦') && contains_baseline_aligned_matrix(&nodes))
                || (text.contains('⟦') && contains_fine30_structure(&nodes))
                || crate::render::glyph::contains_tall_delimiter_span(&nodes)
                || root_syntax_changes(&prepared, &nodes)
                || eval_syntax_changes(&prepared, &nodes)
                || binom_syntax_changes(&prepared, &nodes)
                || cancel_syntax_changes(&prepared, &nodes)
            {
                edition = edition.with_feature(Self::Fine30);
            }
            if crate::text::contains_prescript(&nodes) {
                edition = edition.with_feature(Self::Fine30);
            }
            if edition >= Self::Fine22 {
                return edition;
            }
            if contains_written_math(
                &nodes,
                p.math_writing_style == crate::MathWritingStyle::Neat,
            ) || slash_scripts_change(&prepared, &nodes)
            {
                return Self::Fine21;
            }
            if crate::text::contains_box(&nodes) {
                return Self::Fine20;
            }
        }
        edition
    }

    // Preserve standalone keys. A second distinct feature needs a combined key,
    // otherwise an older saved edit could silently switch parsers or glyphs.
    // Fine30 is a superset of Fine22–29; Fine29 is a superset of Fine22–28.
    fn with_feature(self, feature: Self) -> Self {
        if self < Self::Fine22 || self == feature {
            feature
        } else if self == Self::Fine30 || feature == Self::Fine30 {
            Self::Fine30
        } else if self == Self::Fine29 || feature == Self::Fine29 {
            Self::Fine29
        } else {
            Self::Fine28
        }
    }

    fn current_math(text: &str, p: &Parameters) -> Self {
        if p.math_writing_style == crate::MathWritingStyle::Loose {
            Self::Fine19
        } else if text.contains(['√', '∛', '∜']) || has_tex_command(text, &["sqrt"]) {
            Self::Fine14
        } else {
            Self::Fine11
        }
    }

    pub(crate) fn math_layout(self, text: &str, p: &Parameters) -> Self {
        if self >= Self::Fine20 {
            Self::current_math(text, p)
        } else {
            self
        }
    }

    pub(crate) fn legacy_mask(self) -> bool {
        self < Self::Fine4
    }

    pub(crate) fn slash_scripts(self) -> crate::text::SlashScripts {
        if self >= Self::Fine30 {
            crate::text::SlashScripts::Symmetric
        } else if self >= Self::Fine21 {
            crate::text::SlashScripts::Denominator
        } else {
            crate::text::SlashScripts::Legacy
        }
    }

    pub(crate) fn root_syntax(self) -> crate::text::RootSyntax {
        if self >= Self::Fine30 {
            crate::text::RootSyntax::General
        } else {
            crate::text::RootSyntax::Legacy
        }
    }

    pub(crate) fn eval_syntax(self) -> crate::text::EvalSyntax {
        if self >= Self::Fine30 {
            crate::text::EvalSyntax::General
        } else {
            crate::text::EvalSyntax::Legacy
        }
    }

    pub(crate) fn binom_syntax(self) -> crate::text::BinomSyntax {
        if self >= Self::Fine30 {
            crate::text::BinomSyntax::General
        } else {
            crate::text::BinomSyntax::Legacy
        }
    }

    pub(crate) fn cancel_syntax(self) -> crate::text::CancelSyntax {
        if self >= Self::Fine30 {
            crate::text::CancelSyntax::General
        } else {
            crate::text::CancelSyntax::Legacy
        }
    }
}

pub(crate) fn uses_bmp_blackboard_subset(text: &str, p: &Parameters) -> bool {
    !(p.fine_edit
        && p.fine_edits.is_some()
        && LayoutVersion::for_document(text, p) < LayoutVersion::Fine30)
}

#[cfg(test)]
pub(crate) fn key_for_version(text: &str, p: &Parameters, version: LayoutVersion) -> String {
    layout_key(text, p, version.prefix())
}

pub(crate) fn document_key(text: &str, p: &Parameters) -> String {
    layout_key(text, p, LayoutVersion::for_document(text, p).prefix())
}

fn circuit_labels(circuit: &crate::text::circuit::Circuit) -> impl Iterator<Item = &str> {
    circuit
        .decorations
        .iter()
        .map(|node| node.text.as_str())
        .chain(
            circuit
                .segments
                .iter()
                .flat_map(|segment| &segment.labels)
                .map(|label| label.text.as_str()),
        )
}

fn slash_operands_change(text: &str, nodes: &[crate::text::Node]) -> bool {
    use crate::text::{self as parser, Node, SlashScripts};
    let escaped = text.contains('⟦') && text.contains(r"\u");
    let candidate = escaped || has_compact_slash(text);
    (candidate && nodes != parser::parse_with_slash_scripts(text, SlashScripts::Denominator))
        || nodes.iter().any(|node| match node {
            Node::Circuit(circuit) => circuit_labels(circuit).any(|label| {
                has_compact_slash(label)
                    && parser::parse(label)
                        != parser::parse_with_slash_scripts(label, SlashScripts::Denominator)
            }),
            _ => false,
        })
}

fn slash_scripts_change(text: &str, nodes: &[crate::text::Node]) -> bool {
    use crate::text::{self as parser, Node, SlashScripts};
    // A quoted table or stack field can encode the formula characters as JSON escapes.
    let escaped = text.contains('⟦') && text.contains(r"\u");
    let candidate = escaped
        || has_compact_slash(text)
            && (text.contains(['^', '_'])
                || text
                    .chars()
                    .any(|c| !c.is_ascii() && parser::script_char(c).is_some()));
    (candidate && nodes != parser::parse_with_slash_scripts(text, SlashScripts::Legacy))
        || nodes.iter().any(|node| match node {
            Node::Circuit(circuit) => circuit_labels(circuit).any(|label| {
                has_compact_slash(label)
                    && parser::parse(label)
                        != parser::parse_with_slash_scripts(label, SlashScripts::Legacy)
            }),
            _ => false,
        })
}

fn root_syntax_changes(text: &str, nodes: &[crate::text::Node]) -> bool {
    use crate::text::{
        self as parser, BinomSyntax, CancelSyntax, EvalSyntax, Node, RootSyntax, SlashScripts,
    };
    let escaped = text.contains('⟦') && text.contains(r"\u");
    let candidate = escaped || text.contains("root:") || text.contains('√');
    (candidate
        && nodes
            != parser::parse_with_syntax(
                text,
                SlashScripts::Symmetric,
                RootSyntax::Legacy,
                EvalSyntax::General,
                BinomSyntax::General,
                CancelSyntax::General,
            ))
        || nodes.iter().any(|node| match node {
            Node::Circuit(circuit) => circuit_labels(circuit).any(|label| {
                (label.contains("root:") || label.contains('√'))
                    && parser::parse(label)
                        != parser::parse_with_syntax(
                            label,
                            SlashScripts::Symmetric,
                            RootSyntax::Legacy,
                            EvalSyntax::General,
                            BinomSyntax::General,
                            CancelSyntax::General,
                        )
            }),
            _ => false,
        })
}

fn eval_syntax_changes(text: &str, nodes: &[crate::text::Node]) -> bool {
    use crate::text::{
        self as parser, BinomSyntax, CancelSyntax, EvalSyntax, Node, RootSyntax, SlashScripts,
    };
    let escaped = text.contains('⟦') && text.contains(r"\u");
    let candidate = escaped || text.contains("eval");
    (candidate
        && nodes
            != parser::parse_with_syntax(
                text,
                SlashScripts::Symmetric,
                RootSyntax::General,
                EvalSyntax::Legacy,
                BinomSyntax::General,
                CancelSyntax::General,
            ))
        || nodes.iter().any(|node| match node {
            Node::Circuit(circuit) => circuit_labels(circuit).any(|label| {
                (label.contains("eval") || (label.contains('⟦') && label.contains(r"\u")))
                    && parser::parse(label)
                        != parser::parse_with_syntax(
                            label,
                            SlashScripts::Symmetric,
                            RootSyntax::General,
                            EvalSyntax::Legacy,
                            BinomSyntax::General,
                            CancelSyntax::General,
                        )
            }),
            _ => false,
        })
}

fn binom_syntax_changes(text: &str, nodes: &[crate::text::Node]) -> bool {
    use crate::text::{
        self as parser, BinomSyntax, CancelSyntax, EvalSyntax, Node, RootSyntax, SlashScripts,
    };
    let escaped = text.contains('⟦') && text.contains(r"\u");
    let candidate = escaped || text.contains("binom:");
    (candidate
        && nodes
            != parser::parse_with_syntax(
                text,
                SlashScripts::Symmetric,
                RootSyntax::General,
                EvalSyntax::General,
                BinomSyntax::Legacy,
                CancelSyntax::General,
            ))
        || nodes.iter().any(|node| match node {
            Node::Circuit(circuit) => circuit_labels(circuit).any(|label| {
                (label.contains("binom:") || (label.contains('⟦') && label.contains(r"\u")))
                    && parser::parse(label)
                        != parser::parse_with_syntax(
                            label,
                            SlashScripts::Symmetric,
                            RootSyntax::General,
                            EvalSyntax::General,
                            BinomSyntax::Legacy,
                            CancelSyntax::General,
                        )
            }),
            _ => false,
        })
}

fn cancel_syntax_changes(text: &str, nodes: &[crate::text::Node]) -> bool {
    use crate::text::{
        self as parser, BinomSyntax, CancelSyntax, EvalSyntax, Node, RootSyntax, SlashScripts,
    };
    let escaped = text.contains('⟦') && text.contains(r"\u");
    let candidate =
        escaped || text.contains("cancel") || text.contains("infer") || text.contains("varrow");
    (candidate
        && nodes
            != parser::parse_with_syntax(
                text,
                SlashScripts::Symmetric,
                RootSyntax::General,
                EvalSyntax::General,
                BinomSyntax::General,
                CancelSyntax::Legacy,
            ))
        || nodes.iter().any(|node| match node {
            Node::Circuit(circuit) => circuit_labels(circuit).any(|label| {
                (label.contains("cancel")
                    || label.contains("infer")
                    || label.contains("varrow")
                    || (label.contains('⟦') && label.contains(r"\u")))
                    && parser::parse(label)
                        != parser::parse_with_syntax(
                            label,
                            SlashScripts::Symmetric,
                            RootSyntax::General,
                            EvalSyntax::General,
                            BinomSyntax::General,
                            CancelSyntax::Legacy,
                        )
            }),
            _ => false,
        })
}

fn contains_written_math(nodes: &[crate::text::Node], neat: bool) -> bool {
    use crate::text::{Node, TableKind};
    nodes.iter().any(|node| match node {
        Node::Fraction(a, b)
        | Node::Radical(a, b)
        | Node::Binomial(a, b)
        | Node::StyledBinomial {
            upper: a, lower: b, ..
        } => neat || contains_written_math(a, neat) || contains_written_math(b, neat),
        Node::InferenceRule(r) => {
            neat || r.premises.iter().any(|p| contains_written_math(p, neat))
                || contains_written_math(&r.conclusion, neat)
                || contains_written_math(&r.left, neat)
                || contains_written_math(&r.right, neat)
        }
        Node::VerticalArrow(va) => {
            contains_written_math(&va.left, neat) || contains_written_math(&va.right, neat)
        }
        Node::Table(table) => {
            !matches!(table.kind, TableKind::Grid | TableKind::Matrix)
                || table
                    .rows
                    .iter()
                    .flatten()
                    .any(|cell| contains_written_math(cell, neat))
        }
        Node::Accent(body, _) | Node::Boxed { body, .. } | Node::Cancel { body, .. } => {
            contains_written_math(body, neat)
        }
        Node::Scripts { upper, lower } => {
            contains_written_math(upper, neat) || contains_written_math(lower, neat)
        }
        Node::Arrow(arrow) => {
            contains_written_math(&arrow.above, neat) || contains_written_math(&arrow.below, neat)
        }
        Node::Stack { base, above, below } | Node::Prescript { base, above, below } => {
            contains_written_math(base, neat)
                || contains_written_math(above, neat)
                || contains_written_math(below, neat)
        }
        Node::EvalBar {
            body, lower, upper, ..
        } => {
            contains_written_math(body, neat)
                || contains_written_math(lower, neat)
                || contains_written_math(upper, neat)
        }
        Node::HorizontalBrace { body, label, .. } => {
            contains_written_math(body, neat) || contains_written_math(label, neat)
        }
        Node::Circuit(circuit) => circuit_labels(circuit)
            .any(|label| contains_written_math(&crate::text::parse(label), neat)),
        _ => false,
    })
}

fn may_have_consecutive_scripts(text: &str, escaped_2060: bool) -> bool {
    if escaped_2060 || (text.contains('⟦') && text.contains(r"\u")) {
        return true;
    }
    let mut prev: Option<char> = None;
    let mut prev_script_upper: Option<bool> = None;
    for ch in text.chars() {
        if ch == crate::text::STAGGERED_SCRIPT_SEPARATOR && prev != Some('\u{2063}') {
            return true;
        }
        let ch_script_upper = if ch.is_ascii() {
            None
        } else {
            crate::text::script_char(ch).map(|(_, upper)| upper)
        };
        let explicit_after_close = matches!(prev, Some(')' | '}'))
            && (matches!(ch, '^' | '_') || ch_script_upper.is_some());
        let consecutive_after_script = prev_script_upper.is_some_and(|upper| {
            matches!(ch, '^' | '_') || ch_script_upper.is_some_and(|next| next != upper)
        });
        if explicit_after_close || consecutive_after_script {
            return true;
        }
        prev = Some(ch);
        prev_script_upper = ch_script_upper;
    }
    false
}

fn contains_consecutive_scripts(nodes: &[crate::text::Node]) -> bool {
    use crate::text::Node;
    if nodes
        .windows(2)
        .any(|w| matches!(w, [Node::Scripts { .. }, Node::Scripts { .. }]))
    {
        return true;
    }
    nodes.iter().any(|node| match node {
        Node::Fraction(a, b) | Node::Radical(a, b) | Node::Binomial(a, b) => {
            contains_consecutive_scripts(a) || contains_consecutive_scripts(b)
        }
        Node::Accent(body, _) | Node::Boxed { body, .. } | Node::Cancel { body, .. } => {
            contains_consecutive_scripts(body)
        }
        Node::Scripts { upper, lower } => {
            contains_consecutive_scripts(upper) || contains_consecutive_scripts(lower)
        }
        Node::Arrow(arrow) => {
            contains_consecutive_scripts(&arrow.above) || contains_consecutive_scripts(&arrow.below)
        }
        Node::Stack { base, above, below } | Node::Prescript { base, above, below } => {
            contains_consecutive_scripts(base)
                || contains_consecutive_scripts(above)
                || contains_consecutive_scripts(below)
        }
        Node::HorizontalBrace { body, label, .. } => {
            contains_consecutive_scripts(body) || contains_consecutive_scripts(label)
        }
        Node::EvalBar {
            body, lower, upper, ..
        } => {
            contains_consecutive_scripts(body)
                || contains_consecutive_scripts(lower)
                || contains_consecutive_scripts(upper)
        }
        Node::Table(table) => table
            .rows
            .iter()
            .flatten()
            .any(|cell| contains_consecutive_scripts(cell)),
        Node::StyledBinomial { upper, lower, .. } => {
            contains_consecutive_scripts(upper) || contains_consecutive_scripts(lower)
        }
        Node::InferenceRule(rule) => {
            rule.premises
                .iter()
                .any(|p| contains_consecutive_scripts(p))
                || contains_consecutive_scripts(&rule.conclusion)
                || contains_consecutive_scripts(&rule.left)
                || contains_consecutive_scripts(&rule.right)
        }
        Node::VerticalArrow(arrow) => {
            contains_consecutive_scripts(&arrow.left) || contains_consecutive_scripts(&arrow.right)
        }
        Node::Circuit(circuit) => circuit_labels(circuit)
            .any(|label| contains_consecutive_scripts(&crate::text::parse(label))),
        _ => false,
    })
}

fn may_have_descender_superscript(text: &str) -> bool {
    const SUPERSCRIPT_TRIGGERS: [char; 22] = [
        '^', '⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹', '⁺', '⁻', '⁼', '⁽', '⁾', 'ⁿ', 'ⁱ',
        'ˣ', 'ʸ', 'ᵏ', 'ᵐ',
    ];
    let json_escaped = text.contains('⟦') && text.contains(r"\u");
    let has_sup = json_escaped || text.contains(SUPERSCRIPT_TRIGGERS);
    has_sup
        && (json_escaped
            || text.contains(crate::text::circuit::BEGIN)
            || text.contains(crate::text::DESCENDER_SCRIPT_BASES))
}

fn contains_descender_superscript(nodes: &[crate::text::Node]) -> bool {
    use crate::text::Node;
    if nodes.windows(2).any(|pair| {
        matches!(
            pair,
            [base, Node::Scripts { upper, .. }]
                if !upper.is_empty() && crate::text::is_descender_script_base(base)
        )
    }) {
        return true;
    }
    nodes.iter().any(|node| match node {
        Node::Fraction(a, b) | Node::Radical(a, b) | Node::Binomial(a, b) => {
            contains_descender_superscript(a) || contains_descender_superscript(b)
        }
        Node::Accent(body, _) | Node::Boxed { body, .. } | Node::Cancel { body, .. } => {
            contains_descender_superscript(body)
        }
        Node::Scripts { upper, lower } => {
            contains_descender_superscript(upper) || contains_descender_superscript(lower)
        }
        Node::Arrow(arrow) => {
            contains_descender_superscript(&arrow.above)
                || contains_descender_superscript(&arrow.below)
        }
        Node::Stack { base, above, below } | Node::Prescript { base, above, below } => {
            contains_descender_superscript(base)
                || contains_descender_superscript(above)
                || contains_descender_superscript(below)
        }
        Node::HorizontalBrace { body, label, .. } => {
            contains_descender_superscript(body) || contains_descender_superscript(label)
        }
        Node::EvalBar {
            body, lower, upper, ..
        } => {
            contains_descender_superscript(body)
                || contains_descender_superscript(lower)
                || contains_descender_superscript(upper)
        }
        Node::Table(table) => table
            .rows
            .iter()
            .flatten()
            .any(|cell| contains_descender_superscript(cell)),
        Node::StyledBinomial { upper, lower, .. } => {
            contains_descender_superscript(upper) || contains_descender_superscript(lower)
        }
        Node::InferenceRule(rule) => {
            rule.premises
                .iter()
                .any(|p| contains_descender_superscript(p))
                || contains_descender_superscript(&rule.conclusion)
                || contains_descender_superscript(&rule.left)
                || contains_descender_superscript(&rule.right)
        }
        Node::VerticalArrow(arrow) => {
            contains_descender_superscript(&arrow.left)
                || contains_descender_superscript(&arrow.right)
        }
        Node::Circuit(circuit) => circuit_labels(circuit)
            .any(|label| contains_descender_superscript(&crate::text::parse(label))),
        _ => false,
    })
}

fn contains_prime_script(nodes: &[crate::text::Node]) -> bool {
    use crate::render::units::{is_prime_char, is_prime_script_base, is_unicode_prime};
    use crate::text::Node;
    for i in 0..nodes.len() {
        let post_prime = is_prime_script_base(&nodes[i])
            && matches!(
                nodes.get(i + 1),
                Some(Node::Scripts { upper, lower }) if upper.is_empty() && !lower.is_empty()
            )
            && matches!(nodes.get(i + 2), Some(Node::Char(c)) if is_unicode_prime(*c));
        let pre_prime = matches!(nodes[i], Node::Char(c) if is_prime_char(c))
            && matches!(
                nodes.get(i + 1),
                Some(Node::Scripts { lower, .. }) if !lower.is_empty()
            );
        if post_prime || pre_prime {
            return true;
        }
        let nested = match &nodes[i] {
            Node::Fraction(a, b) | Node::Radical(a, b) | Node::Binomial(a, b) => {
                contains_prime_script(a) || contains_prime_script(b)
            }
            Node::Accent(body, _) | Node::Boxed { body, .. } | Node::Cancel { body, .. } => {
                contains_prime_script(body)
            }
            Node::Scripts { upper, lower } => {
                contains_prime_script(upper) || contains_prime_script(lower)
            }
            Node::Arrow(arrow) => {
                contains_prime_script(&arrow.above) || contains_prime_script(&arrow.below)
            }
            Node::Stack { base, above, below } | Node::Prescript { base, above, below } => {
                contains_prime_script(base)
                    || contains_prime_script(above)
                    || contains_prime_script(below)
            }
            Node::HorizontalBrace { body, label, .. } => {
                contains_prime_script(body) || contains_prime_script(label)
            }
            Node::EvalBar {
                body, lower, upper, ..
            } => {
                contains_prime_script(body)
                    || contains_prime_script(lower)
                    || contains_prime_script(upper)
            }
            Node::Table(table) => table
                .rows
                .iter()
                .flatten()
                .any(|cell| contains_prime_script(cell)),
            Node::StyledBinomial { upper, lower, .. } => {
                contains_prime_script(upper) || contains_prime_script(lower)
            }
            Node::InferenceRule(rule) => {
                rule.premises.iter().any(|p| contains_prime_script(p))
                    || contains_prime_script(&rule.conclusion)
                    || contains_prime_script(&rule.left)
                    || contains_prime_script(&rule.right)
            }
            Node::VerticalArrow(arrow) => {
                contains_prime_script(&arrow.left) || contains_prime_script(&arrow.right)
            }
            Node::Circuit(circuit) => circuit_labels(circuit)
                .any(|label| contains_prime_script(&crate::text::parse(label))),
            _ => false,
        };
        if nested {
            return true;
        }
    }
    false
}

fn is_pure_ascii_digits(cell: &[crate::text::Node]) -> bool {
    !cell.is_empty()
        && cell
            .iter()
            .all(|n| matches!(n, crate::text::Node::Char(c) if c.is_ascii_digit()))
}

fn table_needs_row_baselines(table: &crate::text::Table) -> bool {
    table.kind != crate::text::TableKind::Grid
        && table.rows.iter().any(|row| {
            let non_empty: Vec<_> = row.iter().filter(|cell| !cell.is_empty()).collect();
            non_empty.len() >= 2 && !non_empty.iter().all(|cell| is_pure_ascii_digits(cell))
        })
}

fn contains_baseline_aligned_matrix(nodes: &[crate::text::Node]) -> bool {
    use crate::text::Node;
    nodes.iter().any(|node| match node {
        // Commutative diagrams share row baselines and were introduced with Fine30.
        Node::Diagram(_) => true,
        Node::Table(table) => {
            table_needs_row_baselines(table)
                || table
                    .rows
                    .iter()
                    .flatten()
                    .any(|cell| contains_baseline_aligned_matrix(cell))
        }
        Node::Fraction(a, b) | Node::Radical(a, b) | Node::Binomial(a, b) => {
            contains_baseline_aligned_matrix(a) || contains_baseline_aligned_matrix(b)
        }
        Node::Accent(body, _) | Node::Boxed { body, .. } | Node::Cancel { body, .. } => {
            contains_baseline_aligned_matrix(body)
        }
        Node::Scripts { upper, lower } => {
            contains_baseline_aligned_matrix(upper) || contains_baseline_aligned_matrix(lower)
        }
        Node::Arrow(arrow) => {
            contains_baseline_aligned_matrix(&arrow.above)
                || contains_baseline_aligned_matrix(&arrow.below)
        }
        Node::Stack { base, above, below } | Node::Prescript { base, above, below } => {
            contains_baseline_aligned_matrix(base)
                || contains_baseline_aligned_matrix(above)
                || contains_baseline_aligned_matrix(below)
        }
        Node::HorizontalBrace { body, label, .. } => {
            contains_baseline_aligned_matrix(body) || contains_baseline_aligned_matrix(label)
        }
        Node::EvalBar {
            body, lower, upper, ..
        } => {
            contains_baseline_aligned_matrix(body)
                || contains_baseline_aligned_matrix(lower)
                || contains_baseline_aligned_matrix(upper)
        }
        Node::StyledBinomial { upper, lower, .. } => {
            contains_baseline_aligned_matrix(upper) || contains_baseline_aligned_matrix(lower)
        }
        Node::InferenceRule(rule) => {
            rule.premises
                .iter()
                .any(|p| contains_baseline_aligned_matrix(p))
                || contains_baseline_aligned_matrix(&rule.conclusion)
                || contains_baseline_aligned_matrix(&rule.left)
                || contains_baseline_aligned_matrix(&rule.right)
        }
        Node::VerticalArrow(arrow) => {
            contains_baseline_aligned_matrix(&arrow.left)
                || contains_baseline_aligned_matrix(&arrow.right)
        }
        Node::Circuit(circuit) => circuit_labels(circuit).any(|label| {
            label.contains('⟦') && contains_baseline_aligned_matrix(&crate::text::parse(label))
        }),
        _ => false,
    })
}

fn contains_fine30_structure(nodes: &[crate::text::Node]) -> bool {
    use crate::text::Node;
    nodes.iter().any(|node| match node {
        Node::HorizontalBrace { .. }
        | Node::EvalBar { .. }
        | Node::Binomial(..)
        | Node::StyledBinomial { .. }
        | Node::InferenceRule(_)
        | Node::VerticalArrow(_) => true,
        Node::Table(table) => table
            .rows
            .iter()
            .flatten()
            .any(|cell| contains_fine30_structure(cell)),
        Node::Fraction(a, b) | Node::Radical(a, b) => {
            contains_fine30_structure(a) || contains_fine30_structure(b)
        }
        Node::Accent(body, _) | Node::Boxed { body, .. } | Node::Cancel { body, .. } => {
            contains_fine30_structure(body)
        }
        Node::Scripts { upper, lower } => {
            contains_fine30_structure(upper) || contains_fine30_structure(lower)
        }
        Node::Arrow(arrow) => {
            contains_fine30_structure(&arrow.above) || contains_fine30_structure(&arrow.below)
        }
        Node::Stack { base, above, below } | Node::Prescript { base, above, below } => {
            contains_fine30_structure(base)
                || contains_fine30_structure(above)
                || contains_fine30_structure(below)
        }
        Node::Circuit(circuit) => circuit_labels(circuit).any(|label| {
            label.contains('⟦') && contains_fine30_structure(&crate::text::parse(label))
        }),
        _ => false,
    })
}

/// Older clients replay the common adjustment fields against their own tile bounds.
pub(crate) fn draft_keys(text: &str, p: &Parameters) -> (String, Option<String>) {
    let version = LayoutVersion::for_document(text, p);
    (
        layout_key(text, p, version.prefix()),
        (!version.legacy_mask() && p.math_writing_style == crate::MathWritingStyle::Neat)
            .then(|| original_key(text, p, LayoutVersion::Fine3.prefix())),
    )
}

fn has_tex_command(text: &str, names: &[&str]) -> bool {
    text.split('\\').skip(1).any(|tail| {
        let name = tail
            .split(|c: char| !c.is_ascii_alphabetic())
            .next()
            .unwrap_or_default();
        names.contains(&name)
    })
}

fn has_compact_slash(text: &str) -> bool {
    text.match_indices('/').any(|(i, _)| {
        let before = text[..i].chars().next_back();
        let after = text[i + 1..].chars().next();
        before.is_some_and(|c| !c.is_whitespace()) && after.is_some_and(|c| !c.is_whitespace())
    })
}

fn has_fraction(text: &str) -> bool {
    has_compact_slash(text)
        || text.contains([
            '½', '⅓', '⅔', '¼', '¾', '⅕', '⅖', '⅗', '⅘', '⅙', '⅚', '⅛', '⅜', '⅝', '⅞',
        ])
        || has_tex_command(text, &["frac", "dfrac", "tfrac"])
}

// Sharing a letter's motion changes its crop and local edit pivot, but
// does not opt a page into newer math or circuit syntax.
fn has_thin_scripts(text: &str, p: &Parameters) -> bool {
    (p.latin_thickness < 0. && text.bytes().any(|b| b.is_ascii_alphabetic()))
        || (p.digit_thickness < 0. && text.bytes().any(|b| b.is_ascii_digit()))
}

pub(crate) fn join_scripts(text: &str, p: &Parameters, version: LayoutVersion) -> bool {
    has_thin_scripts(text, p)
        && !(p.fine_edit
            && p.fine_edits
                .as_ref()
                .is_some_and(|e| e.key == original_key(text, p, version.prefix())))
}

fn layout_key(text: &str, p: &Parameters, version: &[u8]) -> String {
    let original = original_key(text, p, version);
    if !has_thin_scripts(text, p)
        || (p.fine_edit && p.fine_edits.as_ref().is_some_and(|e| e.key == original))
    {
        return original;
    }
    let mut hash = Sha256::new();
    hash.update(b"script-motion-1");
    hash.update(original.as_bytes());
    format!("{:x}", hash.finalize())
}

fn original_key(text: &str, p: &Parameters, version: &[u8]) -> String {
    let mut hash = Sha256::new();
    hash.update(version);
    hash.update(text.as_bytes());
    hash.update([
        u8::from(p.english_spacing),
        u8::from(p.first_line_indent || p.monospaced),
        u8::from(p.layout_style == LayoutStyle::Homework),
    ]);
    // Existing keys end in a boolean. Preserve them for old drafts, and keep
    // adjustments anchored to the glyph bounds of their original math style.
    if p.math_pen_dynamics {
        hash.update(b"math-pen-dynamics-1");
    }
    // The stroke edge affects optical spacing and the bounds of compound formulas.
    if p.latin_thickness != 0. || p.digit_thickness != 0. {
        hash.update(b"script-thickness-1");
        for offset in [p.latin_thickness, p.digit_thickness] {
            hash.update(((offset * 10.).round() as i8).to_le_bytes());
        }
    }
    // Keep existing letter/digit-only keys byte-for-byte compatible.
    if p.han_thickness != 0. {
        hash.update(b"han-thickness-1");
        hash.update(((p.han_thickness * 10.).round() as i8).to_le_bytes());
    }
    if p.latin_flow > 0 {
        hash.update(b"latin-flow-1");
        hash.update([p.latin_flow]);
    }
    if p.math_writing_style == crate::MathWritingStyle::Loose {
        if [
            LayoutVersion::Fine13,
            LayoutVersion::Fine14,
            LayoutVersion::Fine15,
            LayoutVersion::Fine16,
            LayoutVersion::Fine17,
            LayoutVersion::Fine18,
            LayoutVersion::Fine19,
            LayoutVersion::Fine20,
            LayoutVersion::Fine21,
            LayoutVersion::Fine22,
            LayoutVersion::Fine23,
            LayoutVersion::Fine24,
            LayoutVersion::Fine26,
            LayoutVersion::Fine27,
            LayoutVersion::Fine28,
            LayoutVersion::Fine29,
            LayoutVersion::Fine30,
        ]
        .iter()
        .any(|v| version == v.prefix())
        {
            hash.update(b"math-loose-7");
            return format!("{:x}", hash.finalize());
        }
        // A different ink crop changes the pivot for local glyph transforms.
        // Keep the trial keys for documents outside each stroke revision.
        // Circuit labels may contain TeX commands instead of Unicode letters.
        let edition = if text.contains(['∃', '∄', 'Σ', 'ξ', '√', '∛', '∜'])
            || has_tex_command(text, &["exists", "nexists", "Sigma", "xi", "sqrt"])
        {
            b"math-loose-6"
        } else if has_fraction(text)
            || text.contains(['π', 'θ'])
            || has_tex_command(text, &["pi", "theta"])
        {
            b"math-loose-5"
        } else if text.contains(['β', 'ω']) || has_tex_command(text, &["beta", "omega"]) {
            b"math-loose-4"
        } else {
            b"math-loose-3"
        };
        hash.update(edition);
    }
    format!("{:x}", hash.finalize())
}

#[cfg(test)]
mod layout_version_tests {
    use super::*;

    #[test]
    fn thin_script_motion_replays_the_original_edit_pivot() {
        let mut p = Parameters {
            fine_edit: true,
            digit_thickness: -1.,
            ..Parameters::default()
        };
        let source = "198 中文 √x";
        let edition = LayoutVersion::for_document(source, &p);
        let original = original_key(source, &p, edition.prefix());
        let new_key = document_key(source, &p);
        assert_ne!(new_key, original);
        for (key, shared) in [(new_key, true), (original, false)] {
            p.fine_edits = Some(Adjustments {
                key: key.clone(),
                glyphs: vec![],
            });
            assert_eq!(document_key(source, &p), key);
            assert!(LayoutVersion::for_document(source, &p) == edition);
            assert_eq!(join_scripts(source, &p, edition), shared);
        }
        p.fine_edits = None;
        let plain = "中文 √x";
        let plain_edition = LayoutVersion::for_document(plain, &p);
        assert_eq!(
            document_key(plain, &p),
            original_key(plain, &p, plain_edition.prefix())
        );
    }

    #[test]
    fn prescript_selects_fine30_and_keeps_old_drafts() {
        use LayoutVersion::*;
        let mut p = Parameters {
            fine_edit: true,
            ..Parameters::default()
        };
        let sample = "⟦ prescript: U ; above=235 ; below=92 ⟧";
        assert!(LayoutVersion::for_document(sample, &p) == Fine30);
        let in_circuit = format!(
            r"\begin{{circuitikz}}[flowchart]\draw (0,0) node[rectangle]{{{sample}}};\end{{circuitikz}}"
        );
        assert!(LayoutVersion::for_document(&in_circuit, &p) == Fine30);
        assert!(LayoutVersion::for_document(&format!("{sample} ⇌ ∂ κ"), &p) == Fine30);
        for old in [Fine11, Fine21, Fine28, Fine29] {
            p.fine_edits = Some(Adjustments {
                key: layout_key(sample, &p, old.prefix()),
                glyphs: vec![],
            });
            assert!(LayoutVersion::for_document(sample, &p) == old);
        }
        p.fine_edits = None;
        let loose = Parameters {
            fine_edit: true,
            math_writing_style: crate::MathWritingStyle::Loose,
            ..p
        };
        assert!(LayoutVersion::for_document(sample, &loose) == Fine30);
    }

    #[test]
    fn elementary_plots_and_dashed_paths_select_fine30_and_keep_old_drafts() {
        use LayoutVersion::*;
        let mut p = Parameters {
            fine_edit: true,
            ..Parameters::default()
        };
        let quad = r"\begin{circuitikz}\draw[domain=-2:2] plot (\x,{\x^2-1});\end{circuitikz}";
        let trig = r"\begin{circuitikz}\draw[domain=-pi:pi] plot (\x,{sin(\x)});\end{circuitikz}";
        let dashed_line = r"\begin{circuitikz}\draw[dashed] (0,0) -- (2,0);\end{circuitikz}";
        let dashed_plot =
            r"\begin{circuitikz}\draw[dashed, domain=-1:1] plot (\x,{\x^2});\end{circuitikz}";
        let styled_plot =
            r"\begin{circuitikz}\draw[domain=0:1, thin] plot (\x,{\x^2});\end{circuitikz}";
        assert!(LayoutVersion::for_document(quad, &p) == Fine27);
        for sample in [trig, dashed_line, dashed_plot, styled_plot] {
            assert!(
                LayoutVersion::for_document(sample, &p) == Fine30,
                "{sample}"
            );
            for old in [Fine11, Fine27, Fine28, Fine29] {
                p.fine_edits = Some(Adjustments {
                    key: layout_key(sample, &p, old.prefix()),
                    glyphs: vec![],
                });
                assert!(LayoutVersion::for_document(sample, &p) == old, "{sample}");
            }
            p.fine_edits = None;
        }
        assert!(LayoutVersion::for_document(&format!("{trig}\n⇌ ∂ κ"), &p) == Fine30);
        let loose = Parameters {
            fine_edit: true,
            math_writing_style: crate::MathWritingStyle::Loose,
            ..Parameters::default()
        };
        assert!(LayoutVersion::for_document(trig, &loose) == Fine30);
    }

    #[test]
    fn cjk_slash_guards_prose_while_preserving_fractions_and_old_drafts() {
        use crate::text::{Node, SlashScripts, parse};
        fn count_fractions(nodes: &[Node]) -> usize {
            nodes
                .iter()
                .map(|n| match n {
                    Node::Fraction(a, b) => 1 + count_fractions(a) + count_fractions(b),
                    Node::Radical(a, b) => count_fractions(a) + count_fractions(b),
                    Node::Scripts { upper, lower } => {
                        count_fractions(upper) + count_fractions(lower)
                    }
                    Node::Accent(body, _)
                    | Node::Boxed { body, .. }
                    | Node::Cancel { body, .. } => count_fractions(body),
                    Node::Arrow(arrow) => {
                        count_fractions(&arrow.above) + count_fractions(&arrow.below)
                    }
                    Node::Stack { base, above, below } | Node::Prescript { base, above, below } => {
                        count_fractions(base) + count_fractions(above) + count_fractions(below)
                    }
                    Node::HorizontalBrace { body, label, .. } => {
                        count_fractions(body) + count_fractions(label)
                    }
                    Node::EvalBar {
                        body, lower, upper, ..
                    } => count_fractions(body) + count_fractions(lower) + count_fractions(upper),
                    Node::Table(table) => table
                        .rows
                        .iter()
                        .flat_map(|row| row.iter())
                        .map(|cell| count_fractions(cell))
                        .sum(),
                    Node::Circuit(_) => 0,
                    _ => 0,
                })
                .sum()
        }

        for prose in [
            "烯烃/炔烃加成与自由基取代机理",
            "输入/输出",
            "输入/输出/关闭",
            "10元/kg",
            "60km/小时",
            "（路程）/（时间）",
            "ａ/ｂ",
            "１/２",
        ] {
            assert_eq!(count_fractions(&parse(prose)), 0, "{prose}");
        }
        for (expr, expected) in [
            ("(路程)/(时间)", 1),
            ("(路程)/(时间)ᵢ", 1),
            ("(路程)/(时间)^(2)", 1),
            ("斜率为1/2，求x/2的值", 2),
            ("系数为x/2", 1),
            ("V/R的比值", 1),
            ("a/b/c", 1),
        ] {
            assert_eq!(count_fractions(&parse(expr)), expected, "{expr}");
        }

        let mut p = Parameters {
            fine_edit: true,
            ..Parameters::default()
        };
        assert!(LayoutVersion::for_document("输入/输出", &p) == LayoutVersion::Fine30);
        assert!(LayoutVersion::for_document("输入/输出 ⇌ ∂", &p) == LayoutVersion::Fine30);
        assert!(LayoutVersion::for_document("纯文本测试", &p) == LayoutVersion::Fine11);
        assert!(LayoutVersion::for_document("指数 ½，正文 a/b", &p) == LayoutVersion::Fine21);
        assert!(LayoutVersion::for_document("m/s²", &p) == LayoutVersion::Fine21);
        assert!(
            LayoutVersion::for_document("输入/输出", &p).slash_scripts() == SlashScripts::Symmetric
        );
        for nested in [
            r#"⟦ matrix: "\u8f93\u5165\u002f\u8f93\u51fa" ; "a" ⟧"#,
            r#"⟦ stack: "输入/输出" ; above="上/下" ⟧"#,
            r"\begin{circuitikz}[flowchart]\draw (0,0) node[rectangle]{输入/输出};\end{circuitikz}",
        ] {
            assert!(
                LayoutVersion::for_document(nested, &p) == LayoutVersion::Fine30,
                "{nested}"
            );
        }
        for (extra, old_feature) in [
            ("⇌⇋", LayoutVersion::Fine22),
            (
                r"\begin{circuitikz}\draw (0,0) to[voltmeter] (2,0);\end{circuitikz}",
                LayoutVersion::Fine23,
            ),
            (
                r"\begin{circuitikz}[flowchart]\draw (0,0) node[ellipse]{开始};\end{circuitikz}",
                LayoutVersion::Fine24,
            ),
            ("κϰ", LayoutVersion::Fine25),
            ("∂ℏ∇", LayoutVersion::Fine26),
            (
                r"\begin{circuitikz}\draw[domain=-1:1] plot (\x,{\x^2});\end{circuitikz}",
                LayoutVersion::Fine27,
            ),
        ] {
            let combined = format!("输入/输出\n{extra}");
            assert!(
                LayoutVersion::for_document(&combined, &p) == LayoutVersion::Fine30,
                "{combined}"
            );
            let mut replay = p.clone();
            replay.fine_edits = Some(Adjustments {
                key: layout_key(&combined, &replay, old_feature.prefix()),
                glyphs: vec![],
            });
            assert!(
                LayoutVersion::for_document(&combined, &replay) == old_feature,
                "{combined}"
            );
        }
        for (old, expected_mode) in [
            (LayoutVersion::Fine11, SlashScripts::Legacy),
            (LayoutVersion::Fine21, SlashScripts::Denominator),
            (LayoutVersion::Fine28, SlashScripts::Denominator),
            (LayoutVersion::Fine29, SlashScripts::Denominator),
        ] {
            p.fine_edits = Some(Adjustments {
                key: layout_key("输入/输出", &p, old.prefix()),
                glyphs: vec![],
            });
            let resolved = LayoutVersion::for_document("输入/输出", &p);
            assert!(resolved == old);
            assert!(resolved.slash_scripts() == expected_mode);
        }
        let mut loose = Parameters {
            fine_edit: true,
            math_writing_style: crate::MathWritingStyle::Loose,
            ..Parameters::default()
        };
        assert!(LayoutVersion::for_document("输入/输出", &loose) == LayoutVersion::Fine30);
        for (old, expected_mode) in [
            (LayoutVersion::Fine19, SlashScripts::Legacy),
            (LayoutVersion::Fine21, SlashScripts::Denominator),
            (LayoutVersion::Fine28, SlashScripts::Denominator),
            (LayoutVersion::Fine29, SlashScripts::Denominator),
        ] {
            loose.fine_edits = Some(Adjustments {
                key: layout_key("输入/输出", &loose, old.prefix()),
                glyphs: vec![],
            });
            let resolved = LayoutVersion::for_document("输入/输出", &loose);
            assert!(resolved == old);
            assert!(resolved.slash_scripts() == expected_mode);
        }
    }

    #[test]
    fn mixed_layout_is_order_independent_and_repeated_features_keep_their_keys() {
        use LayoutVersion::*;
        let p = Parameters::default();
        let cases = [
            ("⇌⇋", Fine22),
            (
                r"\begin{circuitikz}\draw (0,0) to[voltmeter] (2,0);\end{circuitikz}",
                Fine23,
            ),
            (
                r"\begin{circuitikz}[flowchart]\draw (0,0) node[ellipse]{Start};\end{circuitikz}",
                Fine24,
            ),
            ("κϰ", Fine25),
            ("∂ℏ∇", Fine26),
            (
                r"\begin{circuitikz}\draw[domain=-1:1] plot (\x,{\x^2});\end{circuitikz}",
                Fine27,
            ),
        ];
        for (left, version) in cases {
            for (right, other) in cases {
                let text = format!("{left}\n{right}");
                let expected = if version == other { version } else { Fine28 };
                assert!(LayoutVersion::for_document(&text, &p) == expected, "{text}");
            }
        }
        let mut loose = Parameters {
            fine_edit: true,
            math_writing_style: crate::MathWritingStyle::Loose,
            ..p
        };
        let text = r#"⟦ matrix: "\u21CC" ; "\u2202" ⟧"#;
        assert!(LayoutVersion::for_document(text, &loose) == Fine28);
        for old in [Fine19, Fine21, Fine22, Fine26, Fine28] {
            loose.fine_edits = Some(Adjustments {
                key: layout_key(text, &loose, old.prefix()),
                glyphs: vec![],
            });
            assert!(LayoutVersion::for_document(text, &loose) == old);
        }
    }

    #[test]
    fn primes_script_and_circled_operators_select_fine30_and_preserve_saved_keys() {
        use LayoutVersion::*;
        let symbols = [
            '′', '″', '‴', '⁗', '‵', '‶', '‷', 'ℓ', 'ℵ', '℧', '∘', '∙', '⋄', '⋇', '≀', '⊙', '⊚',
            '⊛', '⊝',
        ];
        for style in [
            crate::MathWritingStyle::Neat,
            crate::MathWritingStyle::Loose,
        ] {
            let p = Parameters {
                fine_edit: true,
                math_writing_style: style,
                ..Parameters::default()
            };
            for c in symbols {
                let text = format!("a {c} b");
                assert!(
                    LayoutVersion::for_document(&text, &p) == Fine30,
                    "{style:?} {c}"
                );
            }
            for escaped in [
                r#"⟦ matrix: "\u2032" ; "\u2033" ⟧"#,
                r#"⟦ matrix: "\u2034" ; "\u2057" ⟧"#,
                r#"⟦ matrix: "\u2035" ; "\u2036" ⟧"#,
                r#"⟦ matrix: "\u2037" ; "\u2113" ⟧"#,
                r#"⟦ matrix: "\u2135" ; "\u2127" ⟧"#,
                r#"⟦ matrix: "\u2218" ; "\u2219" ⟧"#,
                r#"⟦ matrix: "\u22C4" ; "\u22C7" ⟧"#,
                r#"⟦ matrix: "\u2240" ; "\u2299" ⟧"#,
                r#"⟦ matrix: "\u229A" ; "\u229B" ⟧"#,
                r#"⟦ matrix: "\u229D" ; "x" ⟧"#,
            ] {
                assert!(
                    LayoutVersion::for_document(escaped, &p) == Fine30,
                    "{style:?} {escaped}"
                );
            }
            let combos = [
                "⇌⇋",
                r"\begin{circuitikz}\draw (0,0) to[voltmeter] (2,0);\end{circuitikz}",
                r"\begin{circuitikz}[flowchart]\draw (0,0) node[ellipse]{Start};\end{circuitikz}",
                "κϰ",
                "∂ℏ∇",
                r"\begin{circuitikz}\draw[domain=-1:1] plot (\x,{\x^2});\end{circuitikz}",
            ];
            for other in combos {
                let forward = format!("y⁗\n{other}");
                let backward = format!("{other}\nx⊛h");
                assert!(
                    LayoutVersion::for_document(&forward, &p) == Fine30,
                    "{forward}"
                );
                assert!(
                    LayoutVersion::for_document(&backward, &p) == Fine30,
                    "{backward}"
                );
            }
            let sample = "y⁗ + 2y‴ - y″ + y′ + x‵ + ℓ + ℵ₀ + ℧ + f∘g + a∙b + A⋄B + a⋇b + G≀H + x⊛h";
            let old_versions: &[LayoutVersion] = if style == crate::MathWritingStyle::Neat {
                &[
                    Fine11, Fine20, Fine21, Fine22, Fine23, Fine24, Fine25, Fine26, Fine27, Fine28,
                    Fine29,
                ]
            } else {
                &[Fine19, Fine21, Fine22, Fine26, Fine28, Fine29]
            };
            for &old in old_versions {
                let saved = layout_key(sample, &p, old.prefix());
                let with_saved = Parameters {
                    fine_edits: Some(Adjustments {
                        key: saved.clone(),
                        glyphs: vec![],
                    }),
                    ..p.clone()
                };
                assert!(
                    LayoutVersion::for_document(sample, &with_saved) == old,
                    "{style:?} failed to preserve saved key"
                );
                assert_eq!(document_key(sample, &with_saved), saved);
            }
            if style == crate::MathWritingStyle::Neat {
                let radical_sample = "√(x) + y⁗";
                let saved = layout_key(radical_sample, &p, Fine14.prefix());
                let with_saved = Parameters {
                    fine_edits: Some(Adjustments {
                        key: saved.clone(),
                        glyphs: vec![],
                    }),
                    ..p.clone()
                };
                assert!(LayoutVersion::for_document(radical_sample, &with_saved) == Fine14);
                assert_eq!(document_key(radical_sample, &with_saved), saved);
            }
        }
    }

    #[test]
    fn divisibility_select_fine30_and_preserve_saved_keys() {
        use LayoutVersion::*;
        let symbols = [
            '≰', '≱', '∤', '∦', '≶', '≷', '⋚', '⋛', '≑', '≒', '≓', '≗', '≘', '≙', '≚', '≛', '∹',
            '⫫',
        ];
        for style in [
            crate::MathWritingStyle::Neat,
            crate::MathWritingStyle::Loose,
        ] {
            let p = Parameters {
                fine_edit: true,
                math_writing_style: style,
                ..Parameters::default()
            };
            for c in symbols {
                let text = format!("a {c} b");
                assert!(
                    LayoutVersion::for_document(&text, &p) == Fine30,
                    "{style:?} {c}"
                );
            }
            for escaped in [
                r#"⟦ matrix: "\u2270" ; "\u2271" ⟧"#,
                r#"⟦ matrix: "\u2224" ; "\u2226" ⟧"#,
                r#"⟦ matrix: "\u2257" ; "\u225B" ⟧"#,
                r#"⟦ matrix: "\u2239" ; "\u2AEB" ⟧"#,
            ] {
                assert!(
                    LayoutVersion::for_document(escaped, &p) == Fine30,
                    "{style:?} {escaped}"
                );
            }
            let combos = [
                "⇌⇋",
                r"\begin{circuitikz}\draw (0,0) to[voltmeter] (2,0);\end{circuitikz}",
                r"\begin{circuitikz}[flowchart]\draw (0,0) node[ellipse]{Start};\end{circuitikz}",
                "κϰ",
                "∂ℏ∇",
                r"\begin{circuitikz}\draw[domain=-1:1] plot (\x,{\x^2});\end{circuitikz}",
            ];
            for other in combos {
                let forward = format!("p ∤ q\n{other}");
                let backward = format!("{other}\nX ⫫ Y");
                assert!(
                    LayoutVersion::for_document(&forward, &p) == Fine30,
                    "{forward}"
                );
                assert!(
                    LayoutVersion::for_document(&backward, &p) == Fine30,
                    "{backward}"
                );
            }
            let sample = "p ∤ ab ≗ X ⫫ Y";
            let old_versions: &[LayoutVersion] = if style == crate::MathWritingStyle::Neat {
                &[
                    Fine11, Fine20, Fine21, Fine22, Fine23, Fine24, Fine25, Fine26, Fine27, Fine28,
                    Fine29,
                ]
            } else {
                &[Fine19, Fine21, Fine22, Fine26, Fine28, Fine29]
            };
            for &old in old_versions {
                let saved = layout_key(sample, &p, old.prefix());
                let with_saved = Parameters {
                    fine_edits: Some(Adjustments {
                        key: saved.clone(),
                        glyphs: vec![],
                    }),
                    ..p.clone()
                };
                assert!(
                    LayoutVersion::for_document(sample, &with_saved) == old,
                    "{style:?} replay {:?}",
                    old.prefix()
                );
                assert_eq!(document_key(sample, &with_saved), saved);
            }
        }
    }

    #[test]
    fn corners_select_fine30_and_preserve_saved_keys() {
        use LayoutVersion::*;
        let symbols = [
            '⌜', '⌝', '⌞', '⌟', '⟪', '⟫', '〚', '〛', '∡', '∢', '⊺', '⋆', '≍', '≭', '↺', '↻', '↶',
            '↷',
        ];
        for style in [
            crate::MathWritingStyle::Neat,
            crate::MathWritingStyle::Loose,
        ] {
            let p = Parameters {
                fine_edit: true,
                math_writing_style: style,
                ..Parameters::default()
            };
            for c in symbols {
                let text = format!("a {c} b");
                assert!(
                    LayoutVersion::for_document(&text, &p) == Fine30,
                    "{style:?} {c}"
                );
            }
            for escaped in [
                r#"⟦ matrix: "\u231c" ; "\u231F" ⟧"#,
                r#"⟦ matrix: "\u27ea" ; "\u301B" ⟧"#,
                r#"⟦ matrix: "\u2221" ; "\u226D" ⟧"#,
                r#"⟦ matrix: "\u21ba" ; "\u21B7" ⟧"#,
            ] {
                assert!(
                    LayoutVersion::for_document(escaped, &p) == Fine30,
                    "{style:?} {escaped}"
                );
            }
            let combos = [
                "⇌⇋",
                r"\begin{circuitikz}\draw (0,0) to[voltmeter] (2,0);\end{circuitikz}",
                r"\begin{circuitikz}[flowchart]\draw (0,0) node[ellipse]{Start};\end{circuitikz}",
                "κϰ",
                "∂ℏ∇",
                r"\begin{circuitikz}\draw[domain=-1:1] plot (\x,{\x^2});\end{circuitikz}",
            ];
            for other in combos {
                let forward = format!("⌜φ⌝\n{other}");
                let backward = format!("{other}\n⟪u,v⟫");
                assert!(
                    LayoutVersion::for_document(&forward, &p) == Fine30,
                    "{forward}"
                );
                assert!(
                    LayoutVersion::for_document(&backward, &p) == Fine30,
                    "{backward}"
                );
            }
            let sample = "⌜φ⌝ ⟪u,v⟫ 〚X〛 ∡ ≍ ↺ ↶";
            let old_versions: &[LayoutVersion] = if style == crate::MathWritingStyle::Neat {
                &[
                    Fine11, Fine20, Fine21, Fine22, Fine23, Fine24, Fine25, Fine26, Fine27, Fine28,
                    Fine29,
                ]
            } else {
                &[Fine19, Fine21, Fine22, Fine26, Fine28, Fine29]
            };
            for &old in old_versions {
                let saved = layout_key(sample, &p, old.prefix());
                let with_saved = Parameters {
                    fine_edits: Some(Adjustments {
                        key: saved.clone(),
                        glyphs: vec![],
                    }),
                    ..p.clone()
                };
                assert!(
                    LayoutVersion::for_document(sample, &with_saved) == old,
                    "{style:?} replay {:?}",
                    old.prefix()
                );
                assert_eq!(document_key(sample, &with_saved), saved);
            }
        }
    }

    #[test]
    fn forcing_select_fine30_and_preserve_saved_keys() {
        use LayoutVersion::*;
        let symbols = [
            '⊀', '⊁', '⋪', '⋫', '⋬', '⋭', '≁', '≄', '≉', '⊩', '⊪', '⊮', '⊯', '⋔', '≬', '⇜', '⇝',
            '↭',
        ];
        for style in [
            crate::MathWritingStyle::Neat,
            crate::MathWritingStyle::Loose,
        ] {
            let p = Parameters {
                fine_edit: true,
                math_writing_style: style,
                ..Parameters::default()
            };
            for c in symbols {
                let text = format!("a {c} b");
                assert!(
                    LayoutVersion::for_document(&text, &p) == Fine30,
                    "{style:?} {c}"
                );
            }
            for escaped in [
                r#"⟦ matrix: "\u2280" ; "\u22ED" ⟧"#,
                r#"⟦ matrix: "\u22a9" ; "\u21AD" ⟧"#,
                r#"⟦ matrix: "\u22d4" ; "\u226C" ⟧"#,
            ] {
                assert!(
                    LayoutVersion::for_document(escaped, &p) == Fine30,
                    "{style:?} {escaped}"
                );
            }
            let combos = [
                "⇌⇋",
                r"\begin{circuitikz}\draw (0,0) to[voltmeter] (2,0);\end{circuitikz}",
                r"\begin{circuitikz}[flowchart]\draw (0,0) node[ellipse]{Start};\end{circuitikz}",
                "κϰ",
                "∂ℏ∇",
                r"\begin{circuitikz}\draw[domain=-1:1] plot (\x,{\x^2});\end{circuitikz}",
            ];
            for other in combos {
                let forward = format!("p ⊩ φ\n{other}");
                let backward = format!("{other}\nM ⋔ N");
                assert!(
                    LayoutVersion::for_document(&forward, &p) == Fine30,
                    "{forward}"
                );
                assert!(
                    LayoutVersion::for_document(&backward, &p) == Fine30,
                    "{backward}"
                );
            }
            let sample = "p ⊩ φ ⋔ N";
            let old_versions: &[LayoutVersion] = if style == crate::MathWritingStyle::Neat {
                &[
                    Fine11, Fine20, Fine21, Fine22, Fine23, Fine24, Fine25, Fine26, Fine27, Fine28,
                    Fine29,
                ]
            } else {
                &[Fine19, Fine21, Fine22, Fine26, Fine28, Fine29]
            };
            for &old in old_versions {
                let saved = layout_key(sample, &p, old.prefix());
                let with_saved = Parameters {
                    fine_edits: Some(Adjustments {
                        key: saved.clone(),
                        glyphs: vec![],
                    }),
                    ..p.clone()
                };
                assert!(
                    LayoutVersion::for_document(sample, &with_saved) == old,
                    "{style:?} replay {:?}",
                    old.prefix()
                );
                assert_eq!(document_key(sample, &with_saved), saved);
            }
        }
    }

    #[test]
    fn definitions_select_fine30_and_preserve_saved_keys() {
        use LayoutVersion::*;
        let symbols = [
            '≔', '≕', '≜', '⋖', '⋗', '≊', '≂', '≎', '≏', '≆', '≇', '⊕', '⊖', '⊗', '⊘', '⊞', '⊟',
            '⊠', '⊡',
        ];
        for style in [
            crate::MathWritingStyle::Neat,
            crate::MathWritingStyle::Loose,
        ] {
            let p = Parameters {
                fine_edit: true,
                math_writing_style: style,
                ..Parameters::default()
            };
            for c in symbols {
                let text = format!("a {c} b");
                assert!(
                    LayoutVersion::for_document(&text, &p) == Fine30,
                    "{style:?} {c}"
                );
            }
            for escaped in [
                r#"⟦ matrix: "\u2254" ; "\u22A1" ⟧"#,
                r#"⟦ matrix: "\u224e" ; "\u22D7" ⟧"#,
            ] {
                assert!(
                    LayoutVersion::for_document(escaped, &p) == Fine30,
                    "{style:?} {escaped}"
                );
            }
            let combos = [
                "⇌⇋",
                r"\begin{circuitikz}\draw (0,0) to[voltmeter] (2,0);\end{circuitikz}",
                r"\begin{circuitikz}[flowchart]\draw (0,0) node[ellipse]{Start};\end{circuitikz}",
                "κϰ",
                "∂ℏ∇",
                r"\begin{circuitikz}\draw[domain=-1:1] plot (\x,{\x^2});\end{circuitikz}",
            ];
            for other in combos {
                let forward = format!("x ≔ y\n{other}");
                let backward = format!("{other}\nx ⊠ y");
                assert!(
                    LayoutVersion::for_document(&forward, &p) == Fine30,
                    "{forward}"
                );
                assert!(
                    LayoutVersion::for_document(&backward, &p) == Fine30,
                    "{backward}"
                );
            }
            let sample = "x ≔ y ⊞ z";
            let old_versions: &[LayoutVersion] = if style == crate::MathWritingStyle::Neat {
                &[
                    Fine11, Fine20, Fine21, Fine22, Fine23, Fine24, Fine25, Fine26, Fine27, Fine28,
                    Fine29,
                ]
            } else {
                &[Fine19, Fine21, Fine22, Fine26, Fine28, Fine29]
            };
            for &old in old_versions {
                let saved = layout_key(sample, &p, old.prefix());
                let with_saved = Parameters {
                    fine_edits: Some(Adjustments {
                        key: saved.clone(),
                        glyphs: vec![],
                    }),
                    ..p.clone()
                };
                assert!(
                    LayoutVersion::for_document(sample, &with_saved) == old,
                    "{style:?} replay {:?}",
                    old.prefix()
                );
                assert_eq!(document_key(sample, &with_saved), saved);
            }
        }
    }

    #[test]
    fn arrows_select_fine30_and_preserve_saved_keys() {
        use LayoutVersion::*;
        let p = Parameters::default();
        for sym in [
            "↪", "↩", "↠", "↞", "↣", "↢", "⇀", "⇁", "↼", "↽", "↾", "↿", "⇉", "⇇", "⇄", "⇆",
        ] {
            assert!(LayoutVersion::for_document(sym, &p) == Fine30, "{sym}");
        }
        let escaped = r#"⟦ matrix: "A\u21aaX" ; "u\u21C0u" ⟧"#;
        let escaped_upper = r#"⟦ matrix: "f\u21BE" ; "g\u21C9" ⟧"#;
        assert!(LayoutVersion::for_document(escaped, &p) == Fine30);
        assert!(LayoutVersion::for_document(escaped_upper, &p) == Fine30);
        assert!(LayoutVersion::for_document("a -> b", &p) == Fine11);

        for snippet in [
            "⇌⇋",
            r"\begin{circuitikz}\draw (0,0) to[voltmeter] (2,0);\end{circuitikz}",
            r"\begin{circuitikz}[flowchart]\draw (0,0) node[ellipse]{Start};\end{circuitikz}",
            "κϰ",
            "∂ℏ∇",
            r"\begin{circuitikz}\draw[domain=-1:1] plot (\x,{\x^2});\end{circuitikz}",
        ] {
            assert!(LayoutVersion::for_document(&format!("A↪X\n{snippet}"), &p) == Fine30);
            assert!(LayoutVersion::for_document(&format!("{snippet}\nA↪X"), &p) == Fine30);
        }
        let mut neat = Parameters {
            fine_edit: true,
            ..Parameters::default()
        };
        let text = "x ↦ Tx, u_n ⇀ u, f_n ⇉ f";
        for old in [
            Fine11, Fine22, Fine23, Fine24, Fine25, Fine26, Fine27, Fine28, Fine29,
        ] {
            neat.fine_edits = Some(Adjustments {
                key: layout_key(text, &neat, old.prefix()),
                glyphs: vec![],
            });
            assert!(LayoutVersion::for_document(text, &neat) == old);
        }
        let mut loose = Parameters {
            fine_edit: true,
            math_writing_style: crate::MathWritingStyle::Loose,
            ..Parameters::default()
        };
        assert!(LayoutVersion::for_document(text, &loose) == Fine30);
        for old in [Fine19, Fine21, Fine28, Fine29] {
            loose.fine_edits = Some(Adjustments {
                key: layout_key(text, &loose, old.prefix()),
                glyphs: vec![],
            });
            assert!(LayoutVersion::for_document(text, &loose) == old);
        }
    }

    #[test]
    fn algebra_symbols_select_fine30_and_preserve_saved_keys() {
        use LayoutVersion::*;
        let p = Parameters::default();
        for sym in [
            "⊢", "⊣", "⊬", "⊨", "⊭", "≺", "≻", "≼", "≽", "⋠", "⋡", "⊲", "⊳", "⊴", "⊵", "⋈", "⋉",
            "⋊",
        ] {
            assert!(LayoutVersion::for_document(sym, &p) == Fine30, "{sym}");
        }
        let escaped = r#"⟦ matrix: "a\u227Cb" ; "N\u22B4G" ⟧"#;
        let escaped_upper = r#"⟦ matrix: "R\u22C8S" ; "x\u22E0y" ⟧"#;
        assert!(LayoutVersion::for_document(escaped, &p) == Fine30);
        assert!(LayoutVersion::for_document(escaped_upper, &p) == Fine30);
        assert!(LayoutVersion::for_document("a < b + c", &p) == Fine11);

        for snippet in [
            "⇌⇋",
            r"\begin{circuitikz}\draw (0,0) to[voltmeter] (2,0);\end{circuitikz}",
            r"\begin{circuitikz}[flowchart]\draw (0,0) node[ellipse]{Start};\end{circuitikz}",
            "κϰ",
            "∂ℏ∇",
            r"\begin{circuitikz}\draw[domain=-1:1] plot (\x,{\x^2});\end{circuitikz}",
        ] {
            assert!(LayoutVersion::for_document(&format!("N⊴G\n{snippet}"), &p) == Fine30);
            assert!(LayoutVersion::for_document(&format!("{snippet}\nN⊴G"), &p) == Fine30);
        }
        let mut neat = Parameters {
            fine_edit: true,
            ..Parameters::default()
        };
        let text = "Γ ⊨ φ, a ≼ b, R ⋈ S";
        for old in [Fine11, Fine22, Fine26, Fine28, Fine29] {
            neat.fine_edits = Some(Adjustments {
                key: layout_key(text, &neat, old.prefix()),
                glyphs: vec![],
            });
            assert!(LayoutVersion::for_document(text, &neat) == old);
        }
        let mut loose = Parameters {
            fine_edit: true,
            math_writing_style: crate::MathWritingStyle::Loose,
            ..Parameters::default()
        };
        assert!(LayoutVersion::for_document(text, &loose) == Fine30);
        for old in [Fine19, Fine21, Fine28, Fine29] {
            loose.fine_edits = Some(Adjustments {
                key: layout_key(text, &loose, old.prefix()),
                glyphs: vec![],
            });
            assert!(LayoutVersion::for_document(text, &loose) == old);
        }
    }

    #[test]
    fn written_inequalities_keep_saved_layouts_and_combine_order_independently() {
        use LayoutVersion::*;
        let p = Parameters::default();
        let chars = [
            '⩽', '⩾', '⪕', '⪖', '⪇', '⪈', '⪅', '⪆', '⪉', '⪊', '⪵', '⪶', '⪷', '⪸', '⪹', '⪺',
        ];
        for c in chars {
            assert!(
                LayoutVersion::for_document(&c.to_string(), &p) == Fine30,
                "{c} should select Fine30"
            );
        }
        for code in [
            "2a7d", "2a7e", "2a85", "2a86", "2a87", "2a88", "2a89", "2a8a", "2a95", "2a96", "2ab5",
            "2ab6", "2ab7", "2ab8", "2ab9", "2aba", "2A95",
        ] {
            let escaped = format!(r#"⟦ matrix: "\u{code}" ⟧"#);
            assert!(
                LayoutVersion::for_document(&escaped, &p) == Fine30,
                "{escaped} should select Fine30"
            );
        }
        let earlier = [
            "⇌⇋",
            r"\begin{circuitikz}\draw (0,0) to[voltmeter] (2,0);\end{circuitikz}",
            r"\begin{circuitikz}[flowchart]\draw (0,0) node[ellipse]{Start};\end{circuitikz}",
            "κϰ",
            "∂ℏ∇",
            r"\begin{circuitikz}\draw[domain=-1:1] plot (\x,{\x^2});\end{circuitikz}",
        ];
        for snippet in earlier {
            assert!(
                LayoutVersion::for_document(&format!("a ⪕ b\n{snippet}"), &p) == Fine30,
                "Fine30 + {snippet}"
            );
            assert!(
                LayoutVersion::for_document(&format!("{snippet}\na ⪕ b"), &p) == Fine30,
                "{snippet} + Fine30"
            );
        }
        let text = "a ⪕ b\n∂f/∂x";
        let mut neat = Parameters {
            fine_edit: true,
            ..p
        };
        for old in [Fine11, Fine26, Fine28, Fine29] {
            neat.fine_edits = Some(Adjustments {
                key: layout_key(text, &neat, old.prefix()),
                glyphs: vec![],
            });
            assert!(LayoutVersion::for_document(text, &neat) == old);
        }
        let mut loose = Parameters {
            fine_edit: true,
            math_writing_style: crate::MathWritingStyle::Loose,
            ..Parameters::default()
        };
        for old in [Fine19, Fine26, Fine28, Fine29] {
            loose.fine_edits = Some(Adjustments {
                key: layout_key(text, &loose, old.prefix()),
                glyphs: vec![],
            });
            assert!(LayoutVersion::for_document(text, &loose) == old);
        }
    }

    #[test]
    fn written_operators_keep_saved_layouts_and_combine_order_independently() {
        use LayoutVersion::*;
        let p = Parameters::default();
        for c in ['⨁', '⨂', '⨀', '⨿', '∐', '⌣', '⌢', '↦', '⟼'] {
            assert!(
                LayoutVersion::for_document(&c.to_string(), &p) == Fine30,
                "{c} should select Fine30"
            );
        }
        assert!(LayoutVersion::for_document(r#"⟦ matrix: "\u2a01" ⟧"#, &p) == Fine30);
        assert!(LayoutVersion::for_document(r#"⟦ matrix: "\u2A01" ⟧"#, &p) == Fine30);
        let earlier = [
            "⇌⇋",
            r"\begin{circuitikz}\draw (0,0) to[voltmeter] (2,0);\end{circuitikz}",
            r"\begin{circuitikz}[flowchart]\draw (0,0) node[ellipse]{Start};\end{circuitikz}",
            "κϰ",
            "∂ℏ∇",
            r"\begin{circuitikz}\draw[domain=-1:1] plot (\x,{\x^2});\end{circuitikz}",
        ];
        for snippet in earlier {
            assert!(
                LayoutVersion::for_document(&format!("x ↦ y\n{snippet}"), &p) == Fine30,
                "Fine30 + {snippet}"
            );
            assert!(
                LayoutVersion::for_document(&format!("{snippet}\nx ↦ y"), &p) == Fine30,
                "{snippet} + Fine30"
            );
        }

        let text = "x ↦ y\n∂f/∂x";
        let mut neat = Parameters {
            fine_edit: true,
            ..p
        };
        for old in [Fine11, Fine26, Fine28, Fine29] {
            neat.fine_edits = Some(Adjustments {
                key: layout_key(text, &neat, old.prefix()),
                glyphs: vec![],
            });
            assert!(LayoutVersion::for_document(text, &neat) == old);
        }
        let mut loose = Parameters {
            fine_edit: true,
            math_writing_style: crate::MathWritingStyle::Loose,
            ..Parameters::default()
        };
        for old in [Fine19, Fine26, Fine28, Fine29] {
            loose.fine_edits = Some(Adjustments {
                key: layout_key(text, &loose, old.prefix()),
                glyphs: vec![],
            });
            assert!(LayoutVersion::for_document(text, &loose) == old);
        }
    }

    #[test]
    fn brackets_select_fine30_and_keep_old_drafts() {
        use LayoutVersion::*;
        let cases = [
            "⌊n/2⌋ + ⌈n/2⌉ = n",
            "⟨ψ|φ⟩",
            r#"⟦ matrix: "\u27e8" ; "\u27e9" ⟧"#,
            r#"⟦ matrix: "\u230a" ; "\u230b" ⟧"#,
            r#"⟦ matrix: "\u2308" ; "\u2309" ⟧"#,
        ];
        for style in [
            crate::MathWritingStyle::Neat,
            crate::MathWritingStyle::Loose,
        ] {
            for text in cases {
                let mut p = Parameters {
                    fine_edit: true,
                    math_writing_style: style,
                    ..Parameters::default()
                };
                assert!(LayoutVersion::for_document(text, &p) == Fine30, "{text}");
                for old in [Fine28, Fine29] {
                    p.fine_edits = Some(Adjustments {
                        key: layout_key(text, &p, old.prefix()),
                        glyphs: vec![],
                    });
                    assert!(LayoutVersion::for_document(text, &p) == old, "{text}");
                }
            }
        }
        let mixed = "⇌\n∂\n⟨u, v⟩";
        assert!(LayoutVersion::for_document(mixed, &Parameters::default()) == Fine30);
        assert!(LayoutVersion::for_document("x + y", &Parameters::default()) < Fine30);
    }

    #[test]
    fn plot_coordinates_and_shapes_select_their_editions_and_preserve_saved_keys() {
        use LayoutVersion::*;
        let p = Parameters::default();
        let coords =
            r"\begin{circuitikz}\draw plot coordinates { (0,0) (1,1.5) (2,1) };\end{circuitikz}";
        let rect = r"\begin{circuitikz}\draw (0,0) rectangle (3,2);\end{circuitikz}";
        let circ = r"\begin{circuitikz}\draw (0,0) circle (1.5);\end{circuitikz}";
        let circ_opt = r"\begin{circuitikz}\draw (0,0) circle[radius=1.5];\end{circuitikz}";
        for (text, expected) in [
            (coords, Fine31),
            (rect, Fine30),
            (circ, Fine30),
            (circ_opt, Fine30),
        ] {
            assert!(LayoutVersion::for_document(text, &p) == expected, "{text}");
            let loose = Parameters {
                math_writing_style: crate::MathWritingStyle::Loose,
                ..Parameters::default()
            };
            assert!(
                LayoutVersion::for_document(text, &loose) == expected,
                "loose {text}"
            );
        }
        // Bare parabola keeps Fine27; parabola with node[above] upgrades to Fine30 for outward label anchoring.
        let bare_parabola = r"\begin{circuitikz}
\draw[domain=-2:2] plot (\x,{\x^2-1});
\end{circuitikz}";
        let parabola = r"\begin{circuitikz}
\draw[->] (-3,0) -- (3,0) node[right]{x};
\draw[->] (0,-2) -- (0,4) node[above]{y};
\draw[domain=-2:2] plot (\x,{\x^2-1});
\end{circuitikz}";
        let flowchart_ellipse = r"\begin{circuitikz}[flowchart]
\draw (0,0) node[ellipse]{Start};
\draw (0,-2) node[rectangle]{Step};
\end{circuitikz}";
        let flowchart_circle = r"\begin{circuitikz}[flowchart]
\draw (0,0) node[circle]{A};
\draw (0,-2) node[rectangle]{B};
\end{circuitikz}";
        let unsupported_plot = r"\begin{circuitikz}
\draw[->] (-3,0) -- (3,0);
\draw[domain=-2:2] plot (\x,{1/\x});
\end{circuitikz}";
        assert!(LayoutVersion::for_document(bare_parabola, &p) == Fine27);
        assert!(LayoutVersion::for_document(parabola, &p) == Fine30);
        assert!(LayoutVersion::for_document(flowchart_ellipse, &p) == Fine24);
        assert!(LayoutVersion::for_document(flowchart_circle, &p) == Fine11);
        assert!(LayoutVersion::for_document(unsupported_plot, &p) == Fine11);

        for snippet in [
            "⇌⇋",
            r"\begin{circuitikz}\draw (0,0) to[voltmeter] (2,0);\end{circuitikz}",
            flowchart_ellipse,
            "κϰ",
            "∂ℏ∇",
            bare_parabola,
            parabola,
        ] {
            assert!(LayoutVersion::for_document(&format!("{coords}\n{snippet}"), &p) == Fine31);
            assert!(LayoutVersion::for_document(&format!("{snippet}\n{coords}"), &p) == Fine31);
        }
        let mut neat = Parameters {
            fine_edit: true,
            ..Parameters::default()
        };
        for old in [Fine30, Fine31] {
            neat.fine_edits = Some(Adjustments {
                key: layout_key(coords, &neat, old.prefix()),
                glyphs: vec![],
            });
            assert!(LayoutVersion::for_document(coords, &neat) == old);
        }
        for old in [Fine11, Fine27, Fine28, Fine29] {
            neat.fine_edits = Some(Adjustments {
                key: layout_key(circ, &neat, old.prefix()),
                glyphs: vec![],
            });
            assert!(LayoutVersion::for_document(circ, &neat) == old);
        }
        let mut loose = Parameters {
            fine_edit: true,
            math_writing_style: crate::MathWritingStyle::Loose,
            ..Parameters::default()
        };
        for old in [Fine19, Fine27, Fine28, Fine29] {
            loose.fine_edits = Some(Adjustments {
                key: layout_key(rect, &loose, old.prefix()),
                glyphs: vec![],
            });
            assert!(LayoutVersion::for_document(rect, &loose) == old);
        }
    }

    #[test]
    fn midway_and_vertical_labels_keep_saved_layouts_and_combine_order_independently() {
        use LayoutVersion::*;
        let p = Parameters::default();
        let open_midway = r"\begin{circuitikz}\draw (2,2) to[open,o-o] (2,0) node[midway]{$u_{oc}$};\end{circuitikz}";
        let res_midway =
            r"\begin{circuitikz}\draw (0,0) to[R] (2,0) node[midway,above]{$R_1$};\end{circuitikz}";
        let horiz_cap = r"\begin{circuitikz}\draw (0,0) to[C,l=$1/(sC)$] (2,0);\end{circuitikz}";
        let above_wire =
            r"\begin{circuitikz}\draw (0,0) -- (2,0) node[midway,above]{$1/(sC)$};\end{circuitikz}";
        for text in [open_midway, res_midway, horiz_cap, above_wire] {
            assert!(
                LayoutVersion::for_document(text, &p) == Fine30,
                "{text} should select Fine30"
            );
        }
        for snippet in [
            "⇌⇋",
            r"\begin{circuitikz}\draw (0,0) to[voltmeter] (2,0);\end{circuitikz}",
            r"\begin{circuitikz}[flowchart]\draw (0,0) node[ellipse]{Start};\end{circuitikz}",
            "κϰ",
            "∂ℏ∇",
            r"\begin{circuitikz}\draw[domain=-1:1] plot (\x,{\x^2});\end{circuitikz}",
        ] {
            assert!(
                LayoutVersion::for_document(&format!("{open_midway}\n{snippet}"), &p) == Fine30
            );
            assert!(
                LayoutVersion::for_document(&format!("{snippet}\n{open_midway}"), &p) == Fine30
            );
        }
        let mut neat = Parameters {
            fine_edit: true,
            ..Parameters::default()
        };
        for old in [Fine11, Fine23, Fine28, Fine29] {
            neat.fine_edits = Some(Adjustments {
                key: layout_key(horiz_cap, &neat, old.prefix()),
                glyphs: vec![],
            });
            assert!(LayoutVersion::for_document(horiz_cap, &neat) == old);
        }
        for old in [Fine11, Fine28, Fine29] {
            neat.fine_edits = Some(Adjustments {
                key: layout_key(above_wire, &neat, old.prefix()),
                glyphs: vec![],
            });
            assert!(LayoutVersion::for_document(above_wire, &neat) == old);
        }
        let mut loose = Parameters {
            fine_edit: true,
            math_writing_style: crate::MathWritingStyle::Loose,
            ..Parameters::default()
        };
        assert!(LayoutVersion::for_document(open_midway, &loose) == Fine30);
        assert!(LayoutVersion::for_document(horiz_cap, &loose) == Fine30);
        for old in [Fine19, Fine21, Fine28, Fine29] {
            loose.fine_edits = Some(Adjustments {
                key: layout_key(open_midway, &loose, old.prefix()),
                glyphs: vec![],
            });
            assert!(LayoutVersion::for_document(open_midway, &loose) == old);
        }
        assert!(
            LayoutVersion::for_document(
                r"\begin{circuitikz}\draw (0,0) to[R] (0,2);\end{circuitikz}",
                &p
            ) == Fine11
        );
    }

    #[test]
    fn extended_circuit_selects_fine30_and_keeps_old_drafts() {
        use LayoutVersion::*;
        let cases = [
            r"\begin{circuitikz}\draw (0,0) to[vR,l=$R_p$] (3,0);\end{circuitikz}",
            r"\begin{circuitikz}\draw (0,0) to[variable resistor] (3,0);\end{circuitikz}",
            r"\begin{circuitikz}\draw (0,0) to[vC,l=$C_v$] (3,0);\end{circuitikz}",
            r"\begin{circuitikz}\draw (0,0) to[cV,l=$\mu U_1$] (3,0);\end{circuitikz}",
            r"\begin{circuitikz}\draw (0,0) to[cI,l=$\beta I_b$] (3,0);\end{circuitikz}",
            r"\begin{circuitikz}\draw (0,0) to[controlled current source] (3,0);\end{circuitikz}",
            r"\begin{circuitikz}\draw (0,0) to[R] (2,0) node[ocirc] (tap) {};\draw (tap) to[C] (2,-2);\end{circuitikz}",
            r"\begin{circuitikz}\draw (0,0) to[R] (2,0);\node[above] at (2,0) {$U_o$};\end{circuitikz}",
            r"\begin{circuitikz}[flowchart]\node[ellipse] (s) at (0,0) {开始};\node[rectangle] (t) at (0,-2) {结束};\draw[->] (s) -- (t);\end{circuitikz}",
        ];
        for text in cases {
            let mut p = Parameters {
                fine_edit: true,
                ..Parameters::default()
            };
            assert!(LayoutVersion::for_document(text, &p) == Fine30, "{text}");
            for old in [Fine28, Fine29] {
                p.fine_edits = Some(Adjustments {
                    key: layout_key(text, &p, old.prefix()),
                    glyphs: vec![],
                });
                assert!(LayoutVersion::for_document(text, &p) == old, "{text}");
            }
        }
        let mixed = format!("⇌\n∂\n{}", cases[2]);
        assert!(LayoutVersion::for_document(&mixed, &Parameters::default()) == Fine30);
        let legacy = r"\begin{circuitikz}\draw (0,0) to[R,l=$R$] (2,0);\end{circuitikz}";
        assert!(LayoutVersion::for_document(legacy, &Parameters::default()) < Fine29);
    }

    #[test]
    fn bmp_blackboard_selects_fine30_and_replays_old_drafts() {
        use crate::MathWritingStyle::{Loose, Neat};
        use LayoutVersion::*;
        let cases = [
            "ℂ ℍ ℕ ℙ ℚ ℝ ℤ",
            r#"⟦ matrix: "\u211d" ; "\u2102" ⟧"#,
            "⇌\n∂\nℝ",
        ];
        for (style, olds) in [
            (Neat, [Fine11, Fine28, Fine29].as_slice()),
            (Loose, [Fine11, Fine19, Fine28, Fine29].as_slice()),
        ] {
            for text in cases {
                let mut p = Parameters {
                    fine_edit: true,
                    math_writing_style: style,
                    ..Parameters::default()
                };
                assert!(LayoutVersion::for_document(text, &p) == Fine30, "{text}");
                assert!(uses_bmp_blackboard_subset(text, &p), "{text}");
                for &old in olds {
                    p.fine_edits = Some(Adjustments {
                        key: layout_key(text, &p, old.prefix()),
                        glyphs: vec![],
                    });
                    assert!(LayoutVersion::for_document(text, &p) == old, "{text}");
                    assert!(!uses_bmp_blackboard_subset(text, &p), "{text}");
                }
            }
        }
        assert!(LayoutVersion::for_document("x + y", &Parameters::default()) < Fine30);
    }

    #[test]
    fn paired_harpoons_keep_saved_layouts_and_leave_annotated_arrows_alone() {
        for style in [
            crate::MathWritingStyle::Neat,
            crate::MathWritingStyle::Loose,
        ] {
            let mut p = Parameters {
                fine_edit: true,
                math_writing_style: style,
                ..Default::default()
            };
            for text in ["A⇌B", "B⇋A", r#"⟦ matrix: "A\u21CbB" ; "C\u21CCD" ⟧"#] {
                assert!(LayoutVersion::for_document(text, &p) == LayoutVersion::Fine22);
                for old in [
                    LayoutVersion::current_math(text, &p),
                    LayoutVersion::Fine20,
                    LayoutVersion::Fine21,
                ] {
                    p.fine_edits = Some(Adjustments {
                        key: layout_key(text, &p, old.prefix()),
                        glyphs: vec![],
                    });
                    assert!(LayoutVersion::for_document(text, &p) == old);
                    p.fine_edits = None;
                }
            }
            let text = "A⟦ arrow: <=> ; above=Fe ⟧B ↔ C";
            assert!(LayoutVersion::for_document(text, &p) == LayoutVersion::current_math(text, &p));
        }
    }

    #[test]
    fn neat_kappas_use_new_layout_only_without_a_saved_key() {
        let mut p = Parameters {
            fine_edit: true,
            ..Default::default()
        };
        for text in [
            "κ",
            "T_(ϰ)",
            r#"⟦ matrix: "a\u03BA" ; "b\u03f0" ⟧"#,
            r"\begin{circuitikz}\draw (0,0) to[R,l=$\varkappa$] (2,0);\end{circuitikz}",
        ] {
            assert!(
                LayoutVersion::for_document(text, &p) == LayoutVersion::Fine25,
                "{text}"
            );
            for version in [
                LayoutVersion::Fine11,
                LayoutVersion::Fine20,
                LayoutVersion::Fine21,
            ] {
                p.fine_edits = Some(Adjustments {
                    key: layout_key(text, &p, version.prefix()),
                    glyphs: vec![],
                });
                assert!(LayoutVersion::for_document(text, &p) == version);
                p.fine_edits = None;
            }
        }
        assert!(LayoutVersion::for_document("Κ k u", &p) == LayoutVersion::Fine11);
        p.math_writing_style = crate::MathWritingStyle::Loose;
        assert!(LayoutVersion::for_document("κ ϰ", &p) == LayoutVersion::Fine19);
    }

    #[test]
    fn written_calculus_preserves_saved_glyph_positions() {
        for style in [
            crate::MathWritingStyle::Neat,
            crate::MathWritingStyle::Loose,
        ] {
            let mut p = Parameters {
                fine_edit: true,
                math_writing_style: style,
                ..Default::default()
            };
            for text in ["∇²ψ", "∂x", "ℏω", r#"⟦ matrix: "A\u210F" ; "\u2202" ⟧"#] {
                assert!(LayoutVersion::for_document(text, &p) == LayoutVersion::Fine26);
                for old in [
                    LayoutVersion::current_math(text, &p),
                    LayoutVersion::Fine20,
                    LayoutVersion::Fine21,
                ] {
                    p.fine_edits = Some(Adjustments {
                        key: layout_key(text, &p, old.prefix()),
                        glyphs: vec![],
                    });
                    assert!(LayoutVersion::for_document(text, &p) == old);
                    p.fine_edits = None;
                }
            }
            assert!(
                LayoutVersion::for_document("Δ δ h", &p)
                    == LayoutVersion::current_math("Δ δ h", &p)
            );
        }
    }

    #[test]
    fn changed_slash_scripts_select_fine21_for_loose_drafts() {
        let mut p = Parameters {
            fine_edit: true,
            math_writing_style: crate::MathWritingStyle::Loose,
            ..Default::default()
        };
        for source in [
            "m/s^{2}",
            "⟦ stack: \"√(m/s^{2})\" ; above=\"rate\" ⟧",
            r#"⟦ matrix: "m\u002fs^{2}" ; "7" ⟧"#,
            r"\begin{circuitikz}[flowchart]\draw (0,0) node[rectangle]{$m/(s+t)^{2}$};\end{circuitikz}",
        ] {
            assert!(
                LayoutVersion::for_document(source, &p) == LayoutVersion::Fine21,
                "{source}"
            );
            p.fine_edits = Some(Adjustments {
                key: layout_key(source, &p, LayoutVersion::Fine19.prefix()),
                glyphs: vec![],
            });
            assert!(
                LayoutVersion::for_document(source, &p).slash_scripts()
                    == crate::text::SlashScripts::Legacy
            );
            p.fine_edits = None;
        }
        for source in ["m/s²", "`m/s^{2}`", "https://example.invalid/m/s^{2}"] {
            assert!(
                LayoutVersion::for_document(source, &p) == LayoutVersion::Fine19,
                "{source}"
            );
        }
        // `(m/s)^{2}` wraps a 2D fraction in parentheses, so new drafts use Fine30 while Fine19 replays cleanly.
        assert!(LayoutVersion::for_document("(m/s)^{2}", &p) == LayoutVersion::Fine30);
        p.fine_edits = Some(Adjustments {
            key: layout_key("(m/s)^{2}", &p, LayoutVersion::Fine19.prefix()),
            glyphs: vec![],
        });
        assert!(LayoutVersion::for_document("(m/s)^{2}", &p) == LayoutVersion::Fine19);
        p.fine_edits = None;
    }

    #[test]
    fn matrix_row_baselines_select_fine30_and_replay_saved_drafts() {
        use LayoutVersion::*;
        for style in [
            crate::MathWritingStyle::Neat,
            crate::MathWritingStyle::Loose,
        ] {
            let mut p = Parameters {
                fine_edit: true,
                math_writing_style: style,
                ..Default::default()
            };
            for text in [
                "⟦ cases: x  a ; y  b ⟧",
                "⟦ pmatrix: 1  x₁  x₁² ; 1  p₂  y₂³ ⟧",
                "⟦ bmatrix: p  a  b  x² ; g  c  q  y³ ⟧",
                "⟦ matrix: 0  →  A  ⟦ arrow: -> ; above=f ⟧  B ⟧",
                r"\begin{circuitikz}[flowchart]\draw (0,0) node[rectangle]{$⟦ pmatrix: p | a ⟧$};\end{circuitikz}",
                "\\begin{circuitikz}[flowchart]\\draw (0,0) node[rectangle]{Start};\\end{circuitikz}\n⟦ bmatrix: p  a ; g  b ⟧",
                "∲ S\n⟦ cases: x  a ; y  b ⟧",
                "⟦ cases: x  a ; y  b ⟧\n∲ S",
                "∂u/∂t\n⟦ bmatrix: p  a ; g  b ⟧",
                "⟦ bmatrix: p  a ; g  b ⟧\nA ⇌ B",
            ] {
                assert!(
                    LayoutVersion::for_document(text, &p) == Fine30,
                    "{style:?}: {text}"
                );
            }
            if style == crate::MathWritingStyle::Loose {
                let sample = "⟦ cases: x  a ; y  b ⟧";
                let mut expected_hash = Sha256::new();
                expected_hash.update(Fine30.prefix());
                expected_hash.update(sample.as_bytes());
                expected_hash.update([0u8, 0u8, 0u8]);
                expected_hash.update(b"math-loose-7");
                assert_eq!(
                    document_key(sample, &p),
                    format!("{:x}", expected_hash.finalize())
                );
            }
            for text in ["⟦ matrix: 1  2 ; 3  4 ⟧", "⟦ box: ⟦ pmatrix: x ; y ⟧ ⟧"] {
                let expected = if matches!(text, "⟦ matrix: 1  2 ; 3  4 ⟧") {
                    LayoutVersion::current_math(text, &p)
                } else {
                    Fine21
                };
                assert!(
                    LayoutVersion::for_document(text, &p) == expected,
                    "{style:?}: {text}"
                );
            }
            for text in ["⟦ bmatrix: 1  2 ; 3  4 ⟧", "⟦ cases: 1  0 ; 0  1 ⟧"] {
                assert!(
                    LayoutVersion::for_document(text, &p) == Fine21,
                    "{style:?}: {text}"
                );
            }
            let grid = "⟦ X | 0  1 ; ── ; P | (8)/(15)  (1)/(3) ⟧";
            let expected_grid = if style == crate::MathWritingStyle::Loose {
                Fine19
            } else {
                Fine21
            };
            assert!(LayoutVersion::for_document(grid, &p) == expected_grid);

            for sample in [
                "⟦ cases: x  a ; y  b ⟧",
                "⟦ pmatrix: 1  x₁  x₁² ; 1  p₂  y₂³ ⟧",
            ] {
                let old_versions: &[LayoutVersion] = if style == crate::MathWritingStyle::Loose {
                    &[Fine19, Fine20, Fine21, Fine28, Fine29]
                } else {
                    &[Fine11, Fine20, Fine21, Fine28, Fine29]
                };
                for &old in old_versions {
                    p.fine_edits = Some(Adjustments {
                        key: layout_key(sample, &p, old.prefix()),
                        glyphs: vec![],
                    });
                    assert!(
                        LayoutVersion::for_document(sample, &p) == old,
                        "{style:?}: {sample}"
                    );
                    p.fine_edits = None;
                }
            }
            if style == crate::MathWritingStyle::Neat {
                let radical_matrix = "⟦ cases: √(x)  a ; y  b ⟧";
                p.fine_edits = Some(Adjustments {
                    key: layout_key(radical_matrix, &p, Fine14.prefix()),
                    glyphs: vec![],
                });
                assert!(LayoutVersion::for_document(radical_matrix, &p) == Fine14);
                p.fine_edits = None;
            }
        }
    }

    #[test]
    fn symmetric_slash_operands_select_fine30_and_replay_saved_drafts() {
        for style in [
            crate::MathWritingStyle::Neat,
            crate::MathWritingStyle::Loose,
        ] {
            let mut p = Parameters {
                fine_edit: true,
                math_writing_style: style,
                ..Default::default()
            };
            for source in [
                "P(AB)/P(B)",
                "(x+1)²/2",
                "1/x̄",
                "y′/y",
                "xⁿ/n!",
                "∂y/∂x",
                r"\begin{circuitikz}[flowchart]\draw (0,0) node[rectangle]{$P(AB)/P(B)$};\end{circuitikz}",
                r"\begin{circuitikz}[flowchart]\draw (0,0) node[rectangle]{$1/x̄$};\end{circuitikz}",
                r"\begin{circuitikz}[flowchart]\draw (0,0) node[rectangle]{$∂y/∂x$};\end{circuitikz}",
                r#"⟦ matrix: "P(AB)\u002fP(B)" ; "7" ⟧"#,
                r#"⟦ matrix: "1/x\u0304" ; "7" ⟧"#,
                "∲ S + P(AB)/P(B)",
                "∂u/∂t = ∂²u/∂x²",
                "A ⇌ B，P(AB)/P(B)",
            ] {
                assert!(
                    LayoutVersion::for_document(source, &p) == LayoutVersion::Fine30,
                    "{style:?}: {source}"
                );
            }
            if style == crate::MathWritingStyle::Loose {
                // Fine30 must stay anchored to math-loose-7 instead of falling back to math-loose-5/6.
                let sample = "P(AB)/P(B)";
                let mut expected_hash = Sha256::new();
                expected_hash.update(LayoutVersion::Fine30.prefix());
                expected_hash.update(sample.as_bytes());
                expected_hash.update([0u8, 0u8, 0u8]);
                expected_hash.update(b"math-loose-7");
                assert_eq!(
                    document_key(sample, &p),
                    format!("{:x}", expected_hash.finalize())
                );
            }
            let current_simple = if style == crate::MathWritingStyle::Loose {
                LayoutVersion::Fine19
            } else {
                LayoutVersion::Fine21
            };
            for source in ["a/b", "m/s²"] {
                assert!(
                    LayoutVersion::for_document(source, &p) == current_simple,
                    "{style:?}: {source}"
                );
            }
            for source in ["m/s^{2}", "m/f(x)_{i}"] {
                assert!(
                    LayoutVersion::for_document(source, &p) == LayoutVersion::Fine21,
                    "{style:?}: {source}"
                );
            }
            let sample = "P(AB)/P(B)";
            let replay_cases: Vec<(LayoutVersion, crate::text::SlashScripts)> =
                if style == crate::MathWritingStyle::Loose {
                    vec![
                        (LayoutVersion::Fine19, crate::text::SlashScripts::Legacy),
                        (
                            LayoutVersion::Fine21,
                            crate::text::SlashScripts::Denominator,
                        ),
                        (
                            LayoutVersion::Fine29,
                            crate::text::SlashScripts::Denominator,
                        ),
                    ]
                } else {
                    vec![
                        (LayoutVersion::Fine11, crate::text::SlashScripts::Legacy),
                        (
                            LayoutVersion::Fine21,
                            crate::text::SlashScripts::Denominator,
                        ),
                        (
                            LayoutVersion::Fine22,
                            crate::text::SlashScripts::Denominator,
                        ),
                        (
                            LayoutVersion::Fine28,
                            crate::text::SlashScripts::Denominator,
                        ),
                        (
                            LayoutVersion::Fine29,
                            crate::text::SlashScripts::Denominator,
                        ),
                    ]
                };
            for (old, expected_scripts) in replay_cases {
                p.fine_edits = Some(Adjustments {
                    key: layout_key(sample, &p, old.prefix()),
                    glyphs: vec![],
                });
                let replayed = LayoutVersion::for_document(sample, &p);
                assert!(replayed == old, "{style:?}: {sample}");
                assert!(replayed.slash_scripts() == expected_scripts);
                p.fine_edits = None;
            }
            if style == crate::MathWritingStyle::Neat {
                let radical_sample = "√(x) + P(AB)/P(B)";
                p.fine_edits = Some(Adjustments {
                    key: layout_key(radical_sample, &p, LayoutVersion::Fine14.prefix()),
                    glyphs: vec![],
                });
                let replayed = LayoutVersion::for_document(radical_sample, &p);
                assert!(replayed == LayoutVersion::Fine14);
                assert!(replayed.slash_scripts() == crate::text::SlashScripts::Legacy);
                p.fine_edits = None;
            }
        }
    }

    #[test]
    fn changed_root_syntax_selects_fine30_and_replays_legacy_drafts() {
        let mut p = Parameters {
            fine_edit: true,
            math_writing_style: crate::MathWritingStyle::Loose,
            ..Default::default()
        };
        for source in [
            "⟦ root: |aₖ| ; index=k ⟧",
            "x³√(x)",
            "ᵏ√(x)",
            r#"⟦ matrix: "x\u00B3\u221A(x)" ; "1" ⟧"#,
            r"\begin{circuitikz}[flowchart]\draw (0,0) node[rectangle]{x³√(x)};\end{circuitikz}",
        ] {
            assert!(
                LayoutVersion::for_document(source, &p) == LayoutVersion::Fine30,
                "{source}"
            );
            for old in [
                LayoutVersion::Fine19,
                LayoutVersion::Fine28,
                LayoutVersion::Fine29,
            ] {
                p.fine_edits = Some(Adjustments {
                    key: layout_key(source, &p, old.prefix()),
                    glyphs: vec![],
                });
                assert!(
                    LayoutVersion::for_document(source, &p).root_syntax()
                        == crate::text::RootSyntax::Legacy
                );
            }
            p.fine_edits = None;
        }
        // Drafts with ordinary roots keep their existing Fine19 / Fine14 keys.
        assert!(LayoutVersion::for_document("x ³√(x)", &p) == LayoutVersion::Fine19);
        assert!(LayoutVersion::for_document("√(x)", &p) == LayoutVersion::Fine19);
        let neat = Parameters::default();
        assert!(LayoutVersion::for_document("x ³√(x)", &neat) == LayoutVersion::Fine21);
        assert!(LayoutVersion::for_document("x³√(x)", &neat) == LayoutVersion::Fine30);
        assert!(
            LayoutVersion::for_document("⇌ ⟦ root: x ; index=k ⟧", &neat) == LayoutVersion::Fine30
        );
        assert!(LayoutVersion::for_document("⇌ ³√(x)", &neat) == LayoutVersion::Fine22);
    }

    #[test]
    fn changed_eval_syntax_selects_fine30_and_replays_legacy_drafts() {
        let mut p = Parameters {
            fine_edit: true,
            math_writing_style: crate::MathWritingStyle::Loose,
            ..Default::default()
        };
        for source in [
            "⟦ eval: (x³)/(3) ; lower=0 ; upper=1 ⟧",
            "⟦ eval[double]: u ; lower=1 ; upper=e ⟧",
            r#"⟦ matrix: "⟦ \u0065val: x ; lower=0 ⟧" ; "1" ⟧"#,
            r"\begin{circuitikz}[flowchart]\draw (0,0) node[rectangle]{⟦ eval: x ; lower=0 ⟧};\end{circuitikz}",
        ] {
            assert!(
                LayoutVersion::for_document(source, &p) == LayoutVersion::Fine30,
                "{source}"
            );
            for old in [
                LayoutVersion::Fine19,
                LayoutVersion::Fine28,
                LayoutVersion::Fine29,
            ] {
                p.fine_edits = Some(Adjustments {
                    key: layout_key(source, &p, old.prefix()),
                    glyphs: vec![],
                });
                assert!(
                    LayoutVersion::for_document(source, &p).eval_syntax()
                        == crate::text::EvalSyntax::Legacy
                );
            }
            p.fine_edits = None;
        }
        assert!(LayoutVersion::for_document("F(x)|₀¹", &p) == LayoutVersion::Fine19);
        let neat = Parameters::default();
        assert!(LayoutVersion::for_document("⇌ √(x)", &neat) == LayoutVersion::Fine22);
        assert!(
            LayoutVersion::for_document("⇌ ⟦ eval: F(x) ; lower=0 ⟧", &neat)
                == LayoutVersion::Fine30
        );
    }

    #[test]
    fn changed_binom_syntax_selects_fine30_and_replays_legacy_drafts() {
        let mut p = Parameters {
            fine_edit: true,
            math_writing_style: crate::MathWritingStyle::Loose,
            ..Default::default()
        };
        for source in [
            "⟦ binom: n ; k ⟧",
            r#"⟦ matrix: "⟦ \u0062inom: n ; k ⟧" ; "1" ⟧"#,
            r"\begin{circuitikz}[flowchart]\draw (0,0) node[rectangle]{⟦ binom: n ; k ⟧};\end{circuitikz}",
        ] {
            assert!(
                LayoutVersion::for_document(source, &p) == LayoutVersion::Fine30,
                "{source}"
            );
            for old in [
                LayoutVersion::Fine19,
                LayoutVersion::Fine28,
                LayoutVersion::Fine29,
            ] {
                p.fine_edits = Some(Adjustments {
                    key: layout_key(source, &p, old.prefix()),
                    glyphs: vec![],
                });
                assert!(
                    LayoutVersion::for_document(source, &p).binom_syntax()
                        == crate::text::BinomSyntax::Legacy
                );
            }
            p.fine_edits = None;
        }
        assert!(LayoutVersion::for_document("C(n, k)", &p) == LayoutVersion::Fine19);
        let neat = Parameters::default();
        assert!(LayoutVersion::for_document("⇌ √(x)", &neat) == LayoutVersion::Fine22);
        assert!(LayoutVersion::for_document("⇌ ⟦ binom: n ; k ⟧", &neat) == LayoutVersion::Fine30);
    }

    #[test]
    fn changed_cancel_syntax_selects_fine30_and_replays_legacy_drafts() {
        let mut p = Parameters {
            fine_edit: true,
            math_writing_style: crate::MathWritingStyle::Loose,
            ..Default::default()
        };
        for source in [
            "⟦ cancel: x-1 ⟧",
            "⟦ cancel[back]: s ⟧",
            "⟦ cancel[cross]: 0 ⟧",
            r#"⟦ matrix: "⟦ \u0063ancel: x ⟧" ; "1" ⟧"#,
            r"\begin{circuitikz}[flowchart]\draw (0,0) node[rectangle]{⟦ cancel: x ⟧};\end{circuitikz}",
        ] {
            assert!(
                LayoutVersion::for_document(source, &p) == LayoutVersion::Fine30,
                "{source}"
            );
            p.fine_edits = Some(Adjustments {
                key: layout_key(source, &p, LayoutVersion::Fine19.prefix()),
                glyphs: vec![],
            });
            assert!(
                LayoutVersion::for_document(source, &p).cancel_syntax()
                    == crate::text::CancelSyntax::Legacy
            );
            p.fine_edits = Some(Adjustments {
                key: layout_key(source, &p, LayoutVersion::Fine28.prefix()),
                glyphs: vec![],
            });
            assert!(
                LayoutVersion::for_document(source, &p).cancel_syntax()
                    == crate::text::CancelSyntax::Legacy
            );
            p.fine_edits = None;
        }
        assert!(LayoutVersion::for_document("cancel: x", &p) == LayoutVersion::Fine19);
        let mut spaced = Parameters {
            fine_edit: true,
            english_spacing: true,
            ..Default::default()
        };
        let spaced_src = "x ⟦ cancel: a b ⟧ y";
        assert!(LayoutVersion::for_document(spaced_src, &spaced) == LayoutVersion::Fine30);
        spaced.fine_edits = Some(Adjustments {
            key: layout_key(spaced_src, &spaced, LayoutVersion::Fine29.prefix()),
            glyphs: vec![],
        });
        assert!(
            LayoutVersion::for_document(spaced_src, &spaced).cancel_syntax()
                == crate::text::CancelSyntax::Legacy
        );
        spaced.fine_edits = Some(Adjustments {
            key: layout_key(spaced_src, &spaced, LayoutVersion::Fine28.prefix()),
            glyphs: vec![],
        });
        let replay = LayoutVersion::for_document(spaced_src, &spaced);
        assert!(replay.cancel_syntax() == crate::text::CancelSyntax::Legacy);
        assert_eq!(
            crate::text::normalize_prepared_with_syntax(
                spaced_src,
                true,
                false,
                replay.cancel_syntax(),
            ),
            "x ⟦ cancel:  a  b ⟧ y"
        );
        let neat = Parameters::default();
        assert!(LayoutVersion::for_document("⇌ √(x)", &neat) == LayoutVersion::Fine22);
        assert!(LayoutVersion::for_document("⇌ ⟦ cancel: x ⟧", &neat) == LayoutVersion::Fine30);
    }

    #[test]
    fn written_math_changes_only_rendered_structures_and_replays_saved_editions() {
        for style in [
            crate::MathWritingStyle::Neat,
            crate::MathWritingStyle::Loose,
        ] {
            let mut p = Parameters {
                fine_edit: true,
                math_writing_style: style,
                ..Default::default()
            };
            for text in [
                "⟦ bmatrix: 1  2 ; 3  4 ⟧",
                "⟦ cases: 1  0 ; 0  1 ⟧",
                "⟦ box: ⟦ pmatrix: x ; y ⟧ ⟧",
            ] {
                assert!(LayoutVersion::for_document(text, &p) == LayoutVersion::Fine21);
                let fresh = document_key(text, &p);
                for old in [LayoutVersion::current_math(text, &p), LayoutVersion::Fine20] {
                    let saved = layout_key(text, &p, old.prefix());
                    assert_ne!(fresh, saved);
                    p.fine_edits = Some(Adjustments {
                        key: saved.clone(),
                        glyphs: vec![],
                    });
                    assert_eq!(document_key(text, &p), saved);
                    assert!(LayoutVersion::for_document(text, &p) == old);
                    p.fine_edits = None;
                }
            }
            for text in [
                "普通正文 x²",
                "https://example.org/a/b",
                "`a/b`",
                r"`\sqrt{x}`",
                "⟦ matrix: 1  2 ; 3  4 ⟧",
                "\u{2063}\u{2060}⟦ bmatrix: 1  2 ; 3  4 ⟧\u{2063}\u{2064}",
            ] {
                assert!(
                    LayoutVersion::for_document(text, &p) == LayoutVersion::current_math(text, &p),
                    "{text}"
                );
            }
        }
        let mut p = Parameters {
            fine_edit: true,
            ..Default::default()
        };
        for (text, previous) in [
            ("(a+b)/(c+d)", LayoutVersion::Fine11),
            ("√((2s)/(a))", LayoutVersion::Fine14),
            (r"\sqrt{x}", LayoutVersion::Fine14),
            (r"\sqrt[3]{x}", LayoutVersion::Fine14),
        ] {
            assert!(LayoutVersion::for_document(text, &p) == LayoutVersion::Fine21);
            let old = layout_key(text, &p, previous.prefix());
            p.fine_edits = Some(Adjustments {
                key: old.clone(),
                glyphs: vec![],
            });
            assert_eq!(document_key(text, &p), old);
            assert!(LayoutVersion::for_document(text, &p) == previous);
            p.fine_edits = None;
        }
    }

    #[test]
    fn written_boxes_use_a_new_key_only_for_rendered_structures() {
        for (style, previous) in [
            (crate::MathWritingStyle::Neat, LayoutVersion::Fine11),
            (crate::MathWritingStyle::Loose, LayoutVersion::Fine19),
        ] {
            let mut p = Parameters {
                math_writing_style: style,
                fine_edit: true,
                ..Parameters::default()
            };
            for text in [
                "⟦ box: 0.25 ⟧",
                "⟦ box[solid]: 2 ⟧",
                "⟦ box[dashed]: x² ⟧",
                "⟦ box[double]: (1)/(2) ⟧",
                r#"⟦ stack: x ; above="\u27e6 box: y \u27e7" ⟧"#,
            ] {
                let edition = LayoutVersion::for_document(text, &p);
                let expected = if style == crate::MathWritingStyle::Neat && text.contains("(1)/(2)")
                {
                    LayoutVersion::Fine21
                } else {
                    LayoutVersion::Fine20
                };
                assert!(edition == expected, "{text}");
                assert!(edition.math_layout(text, &p) == previous);
                let new_key = document_key(text, &p);
                p.fine_edits = Some(Adjustments {
                    key: new_key.clone(),
                    glyphs: vec![],
                });
                assert_eq!(document_key(text, &p), new_key);
                assert_ne!(new_key, layout_key(text, &p, previous.prefix()));
                p.fine_edits = None;
            }
            for text in [
                "box: x",
                "⟦ box[dotted]: x ⟧",
                "\u{2063}\u{2060}⟦ box: x ⟧\u{2063}\u{2064}",
            ] {
                assert!(LayoutVersion::for_document(text, &p) == previous, "{text}");
            }
        }
    }

    #[test]
    fn saved_loose_fractions_replay_their_previous_rule() {
        for (text, old) in [
            ("(a+b)/(c+d)", LayoutVersion::Fine13),
            ("⅝", LayoutVersion::Fine13),
            (r"\frac{x}{\sqrt{y}}", LayoutVersion::Fine14),
            (r"\frac{x}{\sqrt{y}}", LayoutVersion::Fine15),
            (r"\frac{x}{\sqrt{y}}", LayoutVersion::Fine16),
            (r"\frac{x}{\sqrt{y}}", LayoutVersion::Fine17),
        ] {
            let mut p = Parameters {
                fine_edit: true,
                math_writing_style: crate::MathWritingStyle::Loose,
                ..Parameters::default()
            };
            let key = layout_key(text, &p, old.prefix());
            assert!(LayoutVersion::for_document(text, &p) >= LayoutVersion::Fine15);
            assert_ne!(document_key(text, &p), key);
            p.fine_edits = Some(Adjustments {
                key: key.clone(),
                glyphs: vec![],
            });
            assert!(LayoutVersion::for_document(text, &p) == old);
            assert_eq!(document_key(text, &p), key);
        }
    }

    #[test]
    fn saved_loose_edits_replay_their_original_stroke_editions() {
        let p = Parameters {
            math_writing_style: crate::MathWritingStyle::Loose,
            ..Parameters::default()
        };
        for (text, edition) in [
            ("βω", "math-loose-4"),
            ("θπ", "math-loose-5"),
            ("指数 ½，正文 a/b", "math-loose-5"),
            ("单位 kg / m", "math-loose-3"),
            (r"\theta_0", "math-loose-5"),
            (r"\frac{a}{b}", "math-loose-5"),
            ("∃ξ∈A, ϐϖϑΩ", "math-loose-6"),
            ("Σ，∄，∛x", "math-loose-6"),
            (r"\sqrt[3]{x}", "math-loose-6"),
            ("旧稿 ∑ ϐϖϑΩ", "math-loose-3"),
            (r"\vartheta \picture", "math-loose-3"),
        ] {
            let mut expected = Sha256::new();
            expected.update(LayoutVersion::Fine11.prefix());
            expected.update(text.as_bytes());
            expected.update([0, 0, 0]);
            expected.update(edition);
            let old_key = format!("{:x}", expected.finalize());
            let saved = Parameters {
                fine_edit: true,
                fine_edits: Some(Adjustments {
                    key: old_key.clone(),
                    glyphs: vec![],
                }),
                ..p.clone()
            };
            assert_ne!(document_key(text, &p), old_key, "{text}");
            assert_eq!(document_key(text, &saved), old_key, "{text}");
            assert!(LayoutVersion::for_document(text, &saved) == LayoutVersion::Fine11);
        }
    }

    #[test]
    fn saved_greek_edits_use_their_original_stroke_placement() {
        let text = "ξ ζ ν";
        let mut p = Parameters {
            fine_edit: true,
            math_writing_style: crate::MathWritingStyle::Loose,
            ..Default::default()
        };
        let original = layout_key(text, &p, LayoutVersion::Fine18.prefix());
        assert_ne!(document_key(text, &p), original);
        p.fine_edits = Some(Adjustments {
            key: original.clone(),
            glyphs: vec![],
        });
        assert_eq!(document_key(text, &p), original);
        assert!(LayoutVersion::for_document(text, &p) == LayoutVersion::Fine18);
    }

    #[test]
    fn loose_edits_do_not_reuse_neat_layout_keys() {
        let text = "∃ξ∈A";
        let mut params = Parameters {
            fine_edit: true,
            ..Parameters::default()
        };
        let neat = document_key(text, &params);
        params.fine_edits = Some(Adjustments {
            key: layout_key(text, &params, LayoutVersion::Fine6.prefix()),
            glyphs: vec![],
        });
        params.math_writing_style = crate::MathWritingStyle::Loose;
        let loose = document_key(text, &params);
        assert_ne!(loose, neat);
        assert!(LayoutVersion::for_document(text, &params) == LayoutVersion::Fine19);
        assert_eq!(draft_keys(text, &params), (loose.clone(), None));
        params.fine_edits.as_mut().unwrap().key = loose;
        params.math_writing_style = crate::MathWritingStyle::Neat;
        assert_eq!(document_key(text, &params), neat);
    }

    #[test]
    fn layout_stays_legacy_only_with_a_matching_saved_key() {
        let text = "旧表格作业";
        let mut params = Parameters {
            fine_edit: true,
            ..Parameters::default()
        };
        let current = document_key(text, &params);
        let legacy = layout_key(text, &params, b"panache-fine-2\0");
        let fine3 = layout_key(text, &params, LayoutVersion::Fine3.prefix());
        assert_eq!(
            draft_keys(text, &params),
            (current.clone(), Some(fine3.clone()))
        );
        params.fine_edits = Some(Adjustments {
            key: fine3.clone(),
            glyphs: vec![],
        });
        assert_eq!(draft_keys(text, &params), (fine3, None));
        assert_ne!(current, legacy);
        params.fine_edits = Some(Adjustments {
            key: legacy.clone(),
            glyphs: vec![],
        });
        assert!(LayoutVersion::for_document(text, &params) == LayoutVersion::Fine2);
        assert_eq!(document_key(text, &params), legacy);
        assert_eq!(draft_keys(text, &params), (legacy, None));
        assert!(!LayoutVersion::for_document("新内容", &params).legacy_mask());
        params.fine_edits.as_mut().unwrap().key = current.clone();
        assert!(!LayoutVersion::for_document(text, &params).legacy_mask());
        assert_eq!(document_key(text, &params), current);
        let fine4 = layout_key(text, &params, LayoutVersion::Fine4.prefix());
        assert_ne!(current, fine4);
        params.fine_edits.as_mut().unwrap().key = fine4.clone();
        let saved = LayoutVersion::for_document(text, &params);
        assert!(saved == LayoutVersion::Fine4);
        assert!(!saved.legacy_mask());
        assert_eq!(
            draft_keys(text, &params),
            (
                fine4,
                Some(layout_key(text, &params, LayoutVersion::Fine3.prefix()))
            )
        );
        let fine8 = layout_key(text, &params, LayoutVersion::Fine8.prefix());
        params.fine_edits.as_mut().unwrap().key = fine8.clone();
        assert_eq!(document_key(text, &params), fine8);
        assert!(LayoutVersion::for_document("新内容", &params) == LayoutVersion::Fine11);
    }

    #[test]
    fn surrounding_pen_roots_keep_saved_edits_in_both_styles() {
        use crate::MathWritingStyle::{Loose, Neat};
        for (style, previous) in [
            (Neat, LayoutVersion::Fine12),
            (Loose, LayoutVersion::Fine13),
        ] {
            let mut p = Parameters {
                fine_edit: true,
                math_writing_style: style,
                ..Parameters::default()
            };
            let text = "√(x)";
            let old = layout_key(text, &p, previous.prefix());
            let current = document_key(text, &p);
            let expected = if style == Loose {
                LayoutVersion::Fine19
            } else {
                LayoutVersion::Fine21
            };
            assert!(LayoutVersion::for_document(text, &p) == expected);
            assert_ne!(old, current);
            p.fine_edits = Some(Adjustments {
                key: old.clone(),
                glyphs: vec![],
            });
            assert!(LayoutVersion::for_document(text, &p) == previous);
            assert_eq!(document_key(text, &p), old);
            p.fine_edits.as_mut().unwrap().key = current.clone();
            assert_eq!(document_key(text, &p), current);
        }
    }

    #[test]
    fn neat_radical_edits_replay_their_original_roof() {
        for text in ["√(x)", "∛(x)", "∜(x)", r"\sqrt[3]{x}"] {
            let mut params = Parameters {
                fine_edit: true,
                ..Parameters::default()
            };
            let saved = layout_key(text, &params, LayoutVersion::Fine11.prefix());
            assert_ne!(document_key(text, &params), saved);
            params.fine_edits = Some(Adjustments {
                key: saved.clone(),
                glyphs: vec![],
            });
            assert!(LayoutVersion::for_document(text, &params) == LayoutVersion::Fine11);
            assert_eq!(document_key(text, &params), saved);
        }
    }

    #[test]
    fn prime_scripts_select_fine30_and_preserve_saved_keys() {
        use LayoutVersion::*;
        for style in [
            crate::MathWritingStyle::Neat,
            crate::MathWritingStyle::Loose,
        ] {
            let p = Parameters {
                fine_edit: true,
                math_writing_style: style,
                ..Parameters::default()
            };
            for text in [
                "y₀′",
                "fₙ₊₁′(xₙ)",
                "y″₀",
                "f'_(n+1)",
                "′₀",
                r#"⟦ matrix: "y\u2080\u2032" ⟧"#,
                r"\begin{circuitikz}\draw (0,0) to[R, l=u₀′] (2,0);\end{circuitikz}",
            ] {
                assert!(
                    LayoutVersion::for_document(text, &p) == Fine30,
                    "{style:?} {text}"
                );
            }
            for text in ["don't forget x₂", "'x₂'"] {
                assert!(
                    LayoutVersion::for_document(text, &p) != Fine30,
                    "{style:?} {text} should not select Fine30"
                );
            }
            // #226 renders Unicode ′ (U+2032) via pen/primes.rs under Fine30;
            // still assert the prime-script layout detector itself stays false.
            for text in ["f′(x)", "f′²"] {
                let prepared = crate::text::normalize_prepared(
                    text,
                    p.english_spacing,
                    p.first_line_indent || p.monospaced,
                );
                assert!(
                    !contains_prime_script(&crate::text::parse(&prepared)),
                    "{style:?} {text} should not trigger prime_scripts"
                );
            }
            for other in [
                "⇌⇋",
                r"\begin{circuitikz}\draw (0,0) to[voltmeter] (2,0);\end{circuitikz}",
                r"\begin{circuitikz}[flowchart]\draw (0,0) node[ellipse]{Start};\end{circuitikz}",
                "κϰ",
                "∂ℏ∇",
                r"\begin{circuitikz}\draw[domain=-1:1] plot (\x,{\x^2});\end{circuitikz}",
            ] {
                let forward = format!("y₀′\n{other}");
                let backward = format!("{other}\nf'_(n+1)");
                assert!(
                    LayoutVersion::for_document(&forward, &p) == Fine30,
                    "{style:?} {forward}"
                );
                assert!(
                    LayoutVersion::for_document(&backward, &p) == Fine30,
                    "{style:?} {backward}"
                );
            }
            let sample = "y₀′ + fₙ₊₁′(xₙ) + y″₀ + f′_(0)^(2)";
            let old_versions: &[LayoutVersion] = if style == crate::MathWritingStyle::Neat {
                &[
                    Fine11, Fine20, Fine21, Fine22, Fine23, Fine24, Fine25, Fine26, Fine27, Fine28,
                    Fine29,
                ]
            } else {
                &[Fine19, Fine21, Fine22, Fine26, Fine28, Fine29]
            };
            for &old in old_versions {
                let saved = layout_key(sample, &p, old.prefix());
                let with_saved = Parameters {
                    fine_edits: Some(Adjustments {
                        key: saved.clone(),
                        glyphs: vec![],
                    }),
                    ..p.clone()
                };
                assert!(
                    LayoutVersion::for_document(sample, &with_saved) == old,
                    "{style:?} failed to preserve saved key"
                );
                assert_eq!(document_key(sample, &with_saved), saved);
            }
            if style == crate::MathWritingStyle::Neat {
                let radical_sample = "√(x) + y₀′";
                let saved = layout_key(radical_sample, &p, Fine14.prefix());
                let with_saved = Parameters {
                    fine_edits: Some(Adjustments {
                        key: saved.clone(),
                        glyphs: vec![],
                    }),
                    ..p.clone()
                };
                assert!(LayoutVersion::for_document(radical_sample, &with_saved) == Fine14);
                assert_eq!(document_key(radical_sample, &with_saved), saved);
            }
            let fine30_saved = layout_key(sample, &p, Fine30.prefix());
            let with_fine30 = Parameters {
                fine_edits: Some(Adjustments {
                    key: fine30_saved.clone(),
                    glyphs: vec![],
                }),
                ..p.clone()
            };
            assert!(LayoutVersion::for_document(sample, &with_fine30) == Fine30);
            assert_eq!(document_key(sample, &with_fine30), fine30_saved);
            assert!(with_fine30.math_writing_style == style);
        }
    }

    #[test]
    fn integrals_select_fine29_and_preserve_saved_keys() {
        use LayoutVersion::*;
        let fine29_symbols = [
            '∯', '∰', '℘', 'ℶ', 'ℷ', 'ℸ', '∟', '⊿', '⊶', '⊷', '⊸', '⊹', '⋰', '⋱',
        ];
        let promoted_symbols = ['∲', '∳', 'ℜ', 'ℑ'];
        for style in [
            crate::MathWritingStyle::Neat,
            crate::MathWritingStyle::Loose,
        ] {
            let p = Parameters {
                fine_edit: true,
                math_writing_style: style,
                ..Parameters::default()
            };
            for c in fine29_symbols {
                let text = format!("a {c} b");
                assert!(
                    LayoutVersion::for_document(&text, &p) == Fine29,
                    "{style:?} {c}"
                );
            }
            for c in promoted_symbols {
                let text = format!("a {c} b");
                assert!(
                    LayoutVersion::for_document(&text, &p) == Fine30,
                    "{style:?} {c} should now select Fine30"
                );
                let saved_f29 = layout_key(&text, &p, Fine29.prefix());
                let with_saved = Parameters {
                    fine_edits: Some(Adjustments {
                        key: saved_f29.clone(),
                        glyphs: vec![],
                    }),
                    ..p.clone()
                };
                assert!(
                    LayoutVersion::for_document(&text, &with_saved) == Fine29,
                    "{style:?} {c} must still replay saved Fine29 keys"
                );
                assert_eq!(document_key(&text, &with_saved), saved_f29);
            }
            for escaped in [
                r#"⟦ matrix: "\u222F" ; "\u2230" ⟧"#,
                r#"⟦ matrix: "\u2118" ; "\u2136" ⟧"#,
                r#"⟦ matrix: "\u2137" ; "\u2138" ⟧"#,
                r#"⟦ matrix: "\u221F" ; "\u22BF" ⟧"#,
                r#"⟦ matrix: "\u22B6" ; "\u22B7" ⟧"#,
                r#"⟦ matrix: "\u22B8" ; "\u22B9" ⟧"#,
                r#"⟦ matrix: "\u22F0" ; "\u22F1" ⟧"#,
            ] {
                assert!(
                    LayoutVersion::for_document(escaped, &p) == Fine29,
                    "{style:?} {escaped}"
                );
            }
            for escaped in [
                r#"⟦ matrix: "\u2232" ; "\u2233" ⟧"#,
                r#"⟦ matrix: "\u211C" ; "\u2111" ⟧"#,
            ] {
                assert!(
                    LayoutVersion::for_document(escaped, &p) == Fine30,
                    "{style:?} {escaped}"
                );
            }
            let combos = [
                "⇌⇋",
                r"\begin{circuitikz}\draw (0,0) to[voltmeter] (2,0);\end{circuitikz}",
                r"\begin{circuitikz}[flowchart]\draw (0,0) node[ellipse]{Start};\end{circuitikz}",
                "κϰ",
                "∂ℏ∇",
                r"\begin{circuitikz}\draw[domain=-1:1] plot (\x,{\x^2});\end{circuitikz}",
            ];
            for other in combos {
                let forward = format!("∯ S\n{other}");
                let backward = format!("{other}\nA ⊸ B");
                assert!(
                    LayoutVersion::for_document(&forward, &p) == Fine29,
                    "{forward}"
                );
                assert!(
                    LayoutVersion::for_document(&backward, &p) == Fine29,
                    "{backward}"
                );
            }
            let sample = "∯ S + ℘(z) + ℶ₁ + ⊿ABC + A ⊸ B + ⋰";
            let old_versions: &[LayoutVersion] = if style == crate::MathWritingStyle::Neat {
                &[
                    Fine11, Fine20, Fine21, Fine22, Fine23, Fine24, Fine25, Fine26, Fine27, Fine28,
                ]
            } else {
                &[Fine19, Fine21, Fine22, Fine26, Fine28]
            };
            for &old in old_versions {
                let saved = layout_key(sample, &p, old.prefix());
                let with_saved = Parameters {
                    fine_edits: Some(Adjustments {
                        key: saved.clone(),
                        glyphs: vec![],
                    }),
                    ..p.clone()
                };
                assert!(
                    LayoutVersion::for_document(sample, &with_saved) == old,
                    "{style:?} failed to preserve saved key"
                );
                assert_eq!(document_key(sample, &with_saved), saved);
            }
            if style == crate::MathWritingStyle::Neat {
                let radical_sample = "√(x) + ∯ S";
                let saved = layout_key(radical_sample, &p, Fine14.prefix());
                let with_saved = Parameters {
                    fine_edits: Some(Adjustments {
                        key: saved.clone(),
                        glyphs: vec![],
                    }),
                    ..p.clone()
                };
                assert!(LayoutVersion::for_document(radical_sample, &with_saved) == Fine14);
                assert_eq!(document_key(radical_sample, &with_saved), saved);
            }
        }
    }

    #[test]
    fn descender_superscripts_select_fine30_and_preserve_saved_keys() {
        use LayoutVersion::*;
        for style in [
            crate::MathWritingStyle::Neat,
            crate::MathWritingStyle::Loose,
        ] {
            let p = Parameters {
                fine_edit: true,
                math_writing_style: style,
                ..Parameters::default()
            };
            for text in [
                "y²",
                "g^(μν)",
                "p⃗²",
                "φ₁²",
                r#"⟦ matrix: "\u0079\u00b2" ⟧"#,
                r"\begin{circuitikz}\draw (0,0) to[R,l=$\gamma^{2}$] (2,0);\end{circuitikz}",
                "y² + ∯ S",
            ] {
                assert!(
                    LayoutVersion::for_document(text, &p) == Fine30,
                    "{style:?} {text}"
                );
            }
            for non_descender in [
                "x² + r²",
                "(x+1)^{2}",
                "y₁ + g_(μν)",
                "`y²`",
                "\u{2063}\u{2060}y²\u{2063}\u{2064}",
                "https://example.org/y²",
            ] {
                assert!(
                    LayoutVersion::for_document(non_descender, &p) != Fine30,
                    "{style:?} {non_descender}"
                );
            }
            let sample = "y² + ∯ S";
            let old_versions: &[LayoutVersion] = if style == crate::MathWritingStyle::Neat {
                &[Fine11, Fine21, Fine29]
            } else {
                &[Fine19, Fine21, Fine29]
            };
            for &old in old_versions {
                let saved = layout_key(sample, &p, old.prefix());
                let with_saved = Parameters {
                    fine_edits: Some(Adjustments {
                        key: saved.clone(),
                        glyphs: vec![],
                    }),
                    ..p.clone()
                };
                assert!(LayoutVersion::for_document(sample, &with_saved) == old);
                assert_eq!(document_key(sample, &with_saved), saved);
            }
        }
    }

    #[test]
    fn staggered_scripts_select_fine30_and_preserve_saved_keys() {
        use LayoutVersion::*;
        for style in [
            crate::MathWritingStyle::Neat,
            crate::MathWritingStyle::Loose,
        ] {
            let p = Parameters {
                fine_edit: true,
                math_writing_style: style,
                ..Parameters::default()
            };
            for text in [
                "R^(μ)\u{2060}_(νρσ)",
                "Tⁱ\u{2060}ⱼ",
                "R^(a)\u{2060}^(b)",
                "^(μ)\u{2060}_(ν)",
                r#"⟦ matrix: "R^(a)\u2060_(b)" ⟧"#,
                "\\begin{circuitikz}\\draw (0,0) to[R, l=T^(a)\u{2060}_(b)] (2,0);\\end{circuitikz}",
            ] {
                assert!(
                    LayoutVersion::for_document(text, &p) == Fine30,
                    "{style:?} {text}"
                );
            }
            for non_staggered in [
                "\u{2063}\u{2060}code\u{2063}\u{2064}",
                "foo_bar_baz",
                "x₁₂ + y³⁴",
            ] {
                assert!(
                    !may_have_consecutive_scripts(non_staggered, false),
                    "unexpected precheck hit for {non_staggered}"
                );
            }
            for non_staggered in [
                "\u{2063}\u{2060}code\u{2063}\u{2064}",
                "R_(ν)^(μ)",
                "Tⁱⱼ",
                "x₁²",
            ] {
                assert!(
                    LayoutVersion::for_document(non_staggered, &p) != Fine30,
                    "{style:?} {non_staggered}"
                );
            }
            let sample = "R^(μ)\u{2060}_(νρσ) + ∯ S";
            let old_versions: &[LayoutVersion] = if style == crate::MathWritingStyle::Neat {
                &[Fine11, Fine29]
            } else {
                &[Fine19, Fine29]
            };
            for &old in old_versions {
                let saved = layout_key(sample, &p, old.prefix());
                let with_saved = Parameters {
                    fine_edits: Some(Adjustments {
                        key: saved.clone(),
                        glyphs: vec![],
                    }),
                    ..p.clone()
                };
                assert!(LayoutVersion::for_document(sample, &with_saved) == old);
                assert_eq!(document_key(sample, &with_saved), saved);
            }
        }
    }
}

pub(crate) struct Tile {
    pub native: Option<Box<crate::render::glyph::NativeInk>>,
    pub is_grid_table: bool,
    pub is_text: bool,
    pub is_native_diagram: bool,
    pub illustration: Option<u32>,
    pub id: u32,
    pub node_count: u32,
    pub x: i32,
    pub y: i32,
    pub baseline: i32,
    pub mask: GrayImage,
    pub source: Option<[u32; 2]>,
}

/// Transparent editing border on each side of a glyph tile.
pub const PAD: u32 = 4;
pub(crate) const PAGE_TILE_BUDGET: usize = 32_000_000;

#[derive(Debug, Serialize)]
pub struct EncodedFinePage {
    pub key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rollback_key: Option<String>,
    pub atlas: String,
    // 2026-11-18：每项为编号、纸面坐标、蒙版大小、图集坐标、基线。
    pub glyphs: Vec<[i32; 8]>,
    pub source_ranges: Vec<Option<[u32; 2]>>,
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub illustrations: std::collections::BTreeMap<u32, Vec<u32>>,
}

pub(crate) fn encode(
    keys: &(String, Option<String>),
    tiles: &[Tile],
    cancel: &Cancellation,
) -> Result<EncodedFinePage> {
    let area: usize = tiles.iter().map(|t| t.mask.len()).sum();
    let width = (area.isqrt() as u32).max(tiles.iter().map(|t| t.mask.width()).max().unwrap_or(1));
    let (mut x, mut y, mut row) = (0, 0, 0);
    let mut glyphs = Vec::with_capacity(tiles.len());
    for tile in tiles {
        let (w, h) = tile.mask.dimensions();
        if x + w > width {
            (x, y, row) = (0, y + row, 0);
        }
        glyphs.push([
            tile.id as i32,
            tile.x,
            tile.y,
            w as i32,
            h as i32,
            x as i32,
            y as i32,
            tile.baseline,
        ]);
        x += w;
        row = row.max(h);
    }
    if u64::from(width) * u64::from((y + row).max(1)) > 48_000_000 {
        return Err(Error::new("invalid_layout", "字形图集超过内存预算"));
    }
    let mut atlas = RgbaImage::from_pixel(width, (y + row).max(1), Rgba([0, 0, 0, 255]));
    for (tile, slot) in tiles.iter().zip(&glyphs) {
        cancel.check()?;
        for (x, y, pixel) in tile.mask.enumerate_pixels() {
            atlas[(x + slot[5] as u32, y + slot[6] as u32)][0] = pixel[0];
        }
    }
    let mut illustrations = std::collections::BTreeMap::<_, Vec<_>>::new();
    for t in tiles {
        if let Some(id) = t.illustration {
            illustrations.entry(id).or_default().push(t.id);
        }
    }
    Ok(EncodedFinePage {
        illustrations,
        key: keys.0.clone(),
        rollback_key: keys.1.clone(),
        atlas: STANDARD.encode(export::png(&atlas)?),
        glyphs,
        source_ranges: tiles.iter().map(|tile| tile.source).collect(),
    })
}

pub(crate) fn overrides<'a>(key: &str, p: &'a Parameters) -> HashMap<u32, &'a Adjustment> {
    p.fine_edits
        .as_ref()
        .filter(|edits| edits.key == key)
        .into_iter()
        .flat_map(|edits| &edits.glyphs)
        .map(|edit| (edit.id, edit))
        .collect()
}

// 2026-11-19：验证透视面后再逆向采样，避免字迹穿过消失线。
fn projected_geometry(
    [a, b, c, d, e, f, g, h]: [f64; 8],
    width: f64,
    height: f64,
    scale: f64,
    cos: f64,
    sin: f64,
) -> Option<([f64; 4], [f64; 9])> {
    let inverse = [
        e - f * h,
        c * h - b,
        b * f - c * e,
        f * g - d,
        a - c * g,
        c * d - a * f,
        d * h - e * g,
        b * g - a * h,
        a * e - b * d,
    ];
    if (a * inverse[0] + b * inverse[3] + c * inverse[6]).abs() < 1e-12 {
        return None;
    }
    let mut bounds = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    for u in [-width / 2., width / 2.] {
        for v in [-height / 2., height / 2.] {
            let x = scale * (cos * u - sin * v);
            let y = scale * (sin * u + cos * v);
            let z = g * x + h * y + 1.;
            if z < 0.15 {
                return None;
            }
            let px = (a * x + b * y + c) / z;
            let py = (d * x + e * y + f) / z;
            if px.abs().max(py.abs()) > 65_535. {
                return None;
            }
            bounds = [
                bounds[0].min(px),
                bounds[1].min(py),
                bounds[2].max(px),
                bounds[3].max(py),
            ];
        }
    }
    let original_width = scale * (cos.abs() * width + sin.abs() * height);
    let original_height = scale * (sin.abs() * width + cos.abs() * height);
    if (bounds[2] - bounds[0]) * (bounds[3] - bounds[1]) > 32. * original_width * original_height {
        return None;
    }
    Some((bounds, inverse))
}

// Validate a local shape together with its existing scale and rotation.
pub fn usable_shape(edit: &Adjustment, width: i32, height: i32) -> bool {
    let (sin, cos) = f64::from(edit.angle).to_radians().sin_cos();
    edit.warp.is_none_or(|warp| {
        projected_geometry(
            warp,
            f64::from(width),
            f64::from(height),
            f64::from(edit.scale) / 100.,
            cos,
            sin,
        )
        .is_some()
    })
}

pub(crate) fn paint(
    paper: &mut RgbaImage,
    tile: Tile,
    p: &Parameters,
    edit: Option<&Adjustment>,
    for_plotter: bool,
    cancel: &Cancellation,
) -> Result<()> {
    let (base_thickness, base_softness, base_fill, base_opacity) =
        if tile.illustration.is_some() && !p.illustration_uses_pen {
            (0., 0., [20, 20, 25, 255], 100)
        } else {
            (p.ink_thickness, p.ink_softness, p.fill, p.ink_opacity)
        };
    let thickness =
        (base_thickness + edit.map_or(0., |v| f64::from(v.thickness) / 10.)).clamp(-2., 2.);
    let softness = (base_softness + edit.map_or(0., |v| f64::from(v.softness) / 10.)).clamp(0., 2.);
    let mut mask = ink_effects::shape(tile.mask, thickness, softness, cancel)?;
    let (w, h) = (f64::from(mask.width()), f64::from(mask.height()));
    let scale = edit.map_or(1., |v| f64::from(v.scale) / 100.);
    let angle = edit.map_or(0., |v| f64::from(v.angle) * std::f64::consts::PI / 180.);
    let (sin, cos) = angle.sin_cos();
    let x = tile.x + edit.map_or(0, |v| v.dx);
    let y = tile.y + edit.map_or(0, |v| v.dy);
    let cx = f64::from(x) + w / 2.;
    let cy = f64::from(y) + h / 2.;
    let rx = scale * (cos.abs() * w + sin.abs() * h) / 2.;
    let ry = scale * (sin.abs() * w + cos.abs() * h) / 2.;
    let projected = edit
        .and_then(|v| v.warp)
        .and_then(|warp| projected_geometry(warp, w, h, scale, cos, sin));
    // A bilinear filter reaches half a pixel beyond each unfiltered edge.
    let extra = scale * (sin.abs() + cos.abs()) / 2.;
    let [left, top, right, bottom] = match (edit.and_then(|e| e.warp), projected) {
        (Some(warp), Some((bounds, _))) => {
            projected_geometry(warp, w + 1., h + 1., scale, cos, sin)
                .map_or(bounds, |(padded, _)| padded)
        }
        _ => [-rx - extra, -ry - extra, rx + extra, ry + extra],
    };
    let color = edit
        .and_then(|v| v.color)
        .unwrap_or([base_fill[0], base_fill[1], base_fill[2]]);
    let opacity = u32::from(edit.map_or(100, |v| v.opacity));
    let base_alpha = u32::from(base_opacity) * u32::from(base_fill[3]);
    let ramp = edit.and_then(|edit| edit.opacity_ramp);
    if base_alpha != 25_500 || opacity != 100 || ramp.is_some() {
        for (y, row) in mask.rows_mut().enumerate() {
            cancel.check()?;
            let local = ramp.map_or(opacity, |ramp| {
                let position = (y as f64 + 0.5) * 100. / h;
                (f64::from(opacity) * ramp.multiplier(position)).round() as u32
            });
            for sample in row {
                let alpha = u32::from(ink_effects::scaled_alpha(sample[0], base_alpha));
                sample[0] = ((alpha * local + 50) / 100) as u8;
            }
        }
    }
    let boost = if for_plotter && edit.is_some() {
        let strongest = ramp.map_or(opacity, |r| {
            let peak = r.0[0][1].max(r.0[1][1]);
            (opacity * u32::from(peak) + 50) / 100
        });
        crate::render::plotter::lift(base_alpha, base_thickness, thickness, strongest)
    } else {
        None
    };
    let coverage = |alpha| boost.as_ref().map_or(alpha, |lift| lift(alpha));
    if projected.is_none() && scale == 1. && angle == 0. {
        let width = paper.width() as usize;
        for (dx, dy, row) in crate::render::clipped_rows(&mask, paper.dimensions(), x, y) {
            cancel.check()?;
            let start = (dy * width + dx) * 4;
            let pixels = &mut paper.as_mut()[start..start + row.len() * 4];
            for (&alpha, pixel) in row.iter().zip(pixels.chunks_exact_mut(4)) {
                if alpha != 0 {
                    ink_effects::blend_ink(
                        Rgba::from_slice_mut(pixel),
                        Rgba([color[0], color[1], color[2], coverage(alpha)]),
                    );
                }
            }
        }
        return Ok(());
    }
    for y in ((cy + top).floor().max(0.) as u32)
        ..((cy + bottom).ceil().max(0.) as u32).min(paper.height())
    {
        cancel.check()?;
        let dy = f64::from(y) + 0.5 - cy;
        for x in ((cx + left).floor().max(0.) as u32)
            ..((cx + right).ceil().max(0.) as u32).min(paper.width())
        {
            let dx = f64::from(x) + 0.5 - cx;
            let (dx, dy) = if let Some((_, [a, b, c, d, e, f, g, h, i])) = projected {
                let z = g * dx + h * dy + i;
                ((a * dx + b * dy + c) / z, (d * dx + e * dy + f) / z)
            } else {
                (dx, dy)
            };
            // The mask stores samples at pixel centers. Projected corners describe pixel edges.
            let sx = (dx * cos + dy * sin) / scale + w / 2.;
            let sy = (-dx * sin + dy * cos) / scale + h / 2.;
            if !(sx > -0.5 && sy > -0.5 && sx < w + 0.5 && sy < h + 0.5) {
                continue;
            }
            let alpha = crate::render::sample_coverage(&mask, sx - 0.5, sy - 0.5);
            if alpha != 0 {
                ink_effects::blend_ink(
                    &mut paper[(x, y)],
                    Rgba([color[0], color[1], color[2], coverage(alpha)]),
                );
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{Adjustment, Adjustments};

    #[test]
    fn fine_paint_samples_pixel_centers_and_zero_edges_in_tinted_ramp_space() {
        use super::*;
        let tile = || Tile {
            native: None,
            id: 1,
            node_count: 1,
            x: 4,
            y: 4,
            baseline: 6,
            is_grid_table: false,
            is_text: true,
            is_native_diagram: false,
            illustration: None,
            source: None,
            mask: GrayImage::from_raw(2, 2, vec![255, 127, 10, 200]).unwrap(),
        };
        let mut paper = RgbaImage::new(10, 10);
        let mut p = Parameters {
            ink_thickness: 0.,
            ink_softness: 0.,
            ink_opacity: 100,
            fill: [41, 106, 201, 255],
            ..Parameters::default()
        };
        paint(
            &mut paper,
            tile(),
            &p,
            None,
            false,
            &Cancellation::default(),
        )
        .unwrap();
        for (x, y, alpha) in [(4, 4, 255), (5, 4, 127), (4, 5, 10), (5, 5, 200)] {
            assert_eq!(paper[(x, y)].0, [41, 106, 201, alpha]);
        }
        p.ink_opacity = 80;
        p.fill[3] = 200;
        let edit = Adjustment {
            id: 1,
            dx: 0,
            dy: 0,
            scale: 100,
            angle: 0,
            opacity: 80,
            opacity_ramp: Some(OpacityRamp([[0, 0], [100, 100]])),
            thickness: 0,
            softness: 0,
            color: None,
            warp: Some([1., 0., 0.5, 0., 1., 0., 0., 0.]),
        };
        let mut paper = RgbaImage::new(10, 10);
        paint(
            &mut paper,
            tile(),
            &p,
            Some(&edit),
            false,
            &Cancellation::default(),
        )
        .unwrap();
        for (y, row) in [(4, [16, 24, 8]), (5, [2, 40, 38])] {
            for (i, alpha) in row.into_iter().enumerate() {
                assert_eq!(paper[(4 + i as u32, y)].0, [41, 106, 201, alpha]);
            }
            assert_eq!(paper[(7, y)].0, [0; 4]);
        }
    }

    #[test]
    fn parses_perspective_edits_for_ten_thousand_glyphs() {
        let data = Adjustments {
            key: "0".repeat(64),
            glyphs: (0..10_000)
                .map(|id| Adjustment {
                    id,
                    dx: 0,
                    dy: 0,
                    scale: 100,
                    angle: 0,
                    opacity: 100,
                    opacity_ramp: None,
                    color: None,
                    thickness: 0,
                    softness: 0,
                    warp: Some([
                        1.001_234_567_89,
                        0.012_345_6,
                        0.1,
                        0.012_345_6,
                        1.,
                        0.1,
                        0.000_012_345_6,
                        0.000_012_345_6,
                    ]),
                })
                .collect(),
        };
        let raw = serde_json::to_string(&data).unwrap();
        assert!(raw.len() > 1_000_000);
        assert_eq!(
            Adjustments::parse(&raw).unwrap().glyphs.len(),
            data.glyphs.len()
        );
    }
}
