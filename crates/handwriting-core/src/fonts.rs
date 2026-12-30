//! 2026-10-15：字体校验、按需备用链与字形选择；不会替换用户选定的主字体。
use crate::{
    Error, Result,
    text::{self, Node},
};
use fontdue::{Font, FontSettings};
use std::{
    collections::HashMap,
    sync::{Arc, OnceLock},
};

pub const FALLBACK_FONT_NAMES: [&str; 4] = [
    "霞鹜文楷.ttf",
    "霞鹜漫黑.ttf",
    "李国夫手写体.ttf",
    "悠哉手写体.ttf",
];
pub(crate) const CALLIGRAPHIC_CAPITALS: &str = "𝒜ℬ𝒞𝒟ℰℱ𝒢ℋℐ𝒥𝒦ℒℳ𝒩𝒪𝒫𝒬ℛ𝒮𝒯𝒰𝒱𝒲𝒳𝒴𝒵";
pub(crate) const BLACKBOARD_CAPITALS: &str = "𝔸𝔹ℂ𝔻𝔼𝔽𝔾ℍ𝕀𝕁𝕂𝕃𝕄ℕ𝕆ℙℚℝ𝕊𝕋𝕌𝕍𝕎𝕏𝕐ℤ";
pub(crate) const FRAKTUR_LETTERS: &str = "𝔄𝔅ℭ𝔇𝔈𝔉𝔊ℌℑ𝔍𝔎𝔏𝔐𝔑𝔒𝔓𝔔ℜ𝔖𝔗𝔘𝔙𝔚𝔛𝔜ℨ𝔞𝔟𝔠𝔡𝔢𝔣𝔤𝔥𝔦𝔧𝔨𝔩𝔪𝔫𝔬𝔭𝔮𝔯𝔰𝔱𝔲𝔳𝔴𝔵𝔶𝔷";

#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "local-fonts", derive(schemars::JsonSchema))]
pub enum LatinFont {
    Handlee,
    PatrickHand,
    IndieFlower,
    Kalam,
    ShadowsIntoLight,
}

impl LatinFont {
    pub(crate) fn from_id(id: &str) -> Result<Self> {
        match id {
            "handlee" => Ok(Self::Handlee),
            "patrick_hand" => Ok(Self::PatrickHand),
            "indie_flower" => Ok(Self::IndieFlower),
            "kalam" => Ok(Self::Kalam),
            "shadows_into_light" => Ok(Self::ShadowsIntoLight),
            _ => Err(Error::new("invalid_parameter", "latin_font_option")),
        }
    }

    pub(crate) fn load(self) -> Result<&'static Font> {
        // 2026-11-18：随共享引擎编译，桌面 HTTP 与 Android/iOS FFI 使用相同字库。
        type Slot = OnceLock<std::result::Result<Arc<Font>, Error>>;
        static HANDLEE: Slot = OnceLock::new();
        static PATRICK_HAND: Slot = OnceLock::new();
        static INDIE_FLOWER: Slot = OnceLock::new();
        static KALAM: Slot = OnceLock::new();
        static SHADOWS_INTO_LIGHT: Slot = OnceLock::new();
        let (slot, bytes): (&Slot, &[u8]) = match self {
            Self::Handlee => (
                &HANDLEE,
                include_bytes!("../assets/latin/Handlee-Regular.ttf"),
            ),
            Self::PatrickHand => (
                &PATRICK_HAND,
                include_bytes!("../assets/latin/PatrickHand-Regular.ttf"),
            ),
            Self::IndieFlower => (
                &INDIE_FLOWER,
                include_bytes!("../assets/latin/IndieFlower-Regular.ttf"),
            ),
            Self::Kalam => (&KALAM, include_bytes!("../assets/latin/Kalam-Regular.ttf")),
            Self::ShadowsIntoLight => (
                &SHADOWS_INTO_LIGHT,
                include_bytes!("../assets/latin/ShadowsIntoLight.ttf"),
            ),
        };
        slot.get_or_init(|| FontBook::load(bytes))
            .as_deref()
            .map_err(|error| Error::new(error.code, &error.message))
    }
}

#[derive(Clone)]
pub enum PrimaryFont {
    Outline(Arc<Font>),
    SingleLine(Arc<crate::svg_font::SingleLineSvgFont>),
}

#[derive(Clone)]
pub struct FontBook {
    fonts: Vec<Arc<Font>>,
    coverage: HashMap<char, usize>,
    single_line: Option<Arc<crate::svg_font::SingleLineSvgFont>>,
}

// 2026-10-15：部分手写字体把数学符号映射到空白轮廓；cmap 存在不等于实际可写。
pub(crate) fn visible_glyph(font: &Font, c: char) -> bool {
    font.lookup_glyph_index(c) != 0
        && (c.is_whitespace() || font.rasterize(c, 36.).1.iter().any(|alpha| *alpha >= 128))
}

// 2026-10-15：根号、分数线和重音由路径绘制，Unicode 脚标已还原；不能为这些结构预载大字体。
fn rendered_characters(source: &str) -> Vec<char> {
    fn collect(nodes: &[Node], chars: &mut Vec<char>) {
        for node in nodes {
            match node {
                Node::Char(c) if !c.is_control() => chars.push(*c),
                Node::Fraction(a, b)
                | Node::Radical(a, b)
                | Node::Binomial(a, b)
                | Node::StyledBinomial {
                    upper: a, lower: b, ..
                } => {
                    chars.push('x');
                    collect(a, chars);
                    collect(b, chars);
                }
                Node::InferenceRule(rule) => {
                    chars.push('x');
                    for p in &rule.premises {
                        collect(p, chars);
                    }
                    collect(&rule.conclusion, chars);
                    collect(&rule.left, chars);
                    collect(&rule.right, chars);
                }
                Node::VerticalArrow(va) => {
                    let shaft = match va.kind {
                        text::VerticalArrowKind::Down => '↓',
                        text::VerticalArrowKind::Up => '↑',
                        text::VerticalArrowKind::UpDown => '↕',
                        text::VerticalArrowKind::DoubleDown => '⇓',
                        text::VerticalArrowKind::DoubleUp => '⇑',
                        text::VerticalArrowKind::DoubleUpDown => '⇕',
                        text::VerticalArrowKind::Equal => '‖',
                    };
                    chars.push(shaft);
                    collect(&va.left, chars);
                    collect(&va.right, chars);
                }
                Node::Scripts { upper, lower } => {
                    chars.push('x');
                    collect(upper, chars);
                    collect(lower, chars);
                }
                Node::Accent(body, _) | Node::Boxed { body, .. } | Node::Cancel { body, .. } => {
                    collect(body, chars)
                }
                Node::Arrow(text::Arrow { above, below, .. }) => {
                    collect(above, chars);
                    collect(below, chars);
                }
                Node::Stack { base, above, below } | Node::Prescript { base, above, below } => {
                    collect(base, chars);
                    collect(above, chars);
                    collect(below, chars);
                }
                Node::EvalBar {
                    body, lower, upper, ..
                } => {
                    collect(body, chars);
                    collect(lower, chars);
                    collect(upper, chars);
                }
                Node::HorizontalBrace { body, label, .. } => {
                    collect(body, chars);
                    collect(label, chars);
                }
                // 2026-10-22：表格也可能独占某个希腊字母或工程符号，递归收集嵌套公式。
                Node::Circuit(circuit) => {
                    for segment in &circuit.segments {
                        for label in &segment.labels {
                            collect(&text::parse(&label.text), chars);
                        }
                    }
                    for decoration in &circuit.decorations {
                        collect(&text::parse(&decoration.text), chars);
                    }
                }
                Node::Diagram(diagram) => {
                    for body in diagram.formulas() {
                        collect(body, chars);
                    }
                }
                Node::Table(table) => {
                    for row in &table.rows {
                        for cell in row {
                            collect(cell, chars);
                        }
                    }
                }
                _ => {}
            }
        }
    }
    let mut chars = Vec::new();
    let normalized = text::normalize(source, false);
    collect(&text::parse(&normalized), &mut chars);
    if normalized.contains(text::circuit::BEGIN) {
        // Saved layouts may still draw newly recognized diagrams as literal source.
        collect(
            &text::parse_with_circuit_labels(
                &normalized,
                text::circuit::LabelSyntax::Legacy,
                text::SlashScripts::Legacy,
                text::RootSyntax::Legacy,
                text::EvalSyntax::Legacy,
                text::BinomSyntax::Legacy,
                text::CancelSyntax::Legacy,
            ),
            &mut chars,
        );
    }
    chars.sort_unstable();
    chars.dedup();
    chars
}
fn cached_math_font(
    slot: &OnceLock<std::result::Result<Arc<Font>, String>>,
    bytes: &[u8],
) -> Result<Arc<Font>> {
    slot.get_or_init(|| FontBook::load(bytes).map_err(|error| error.to_string()))
        .as_ref()
        .map(Arc::clone)
        .map_err(|message| Error::new("invalid_font", message.clone()))
}
fn cached_math_script() -> Result<Arc<Font>> {
    static SCRIPT: OnceLock<std::result::Result<Arc<Font>, String>> = OnceLock::new();
    cached_math_font(&SCRIPT, include_bytes!("../assets/PanacheMathScript.ttf"))
}
fn cached_math_blackboard() -> Result<Arc<Font>> {
    static MATH: OnceLock<std::result::Result<Arc<Font>, String>> = OnceLock::new();
    cached_math_font(
        &MATH,
        include_bytes!("../assets/HandwritingMathSymbols.ttf"),
    )
}
fn cached_math_fraktur() -> Result<Arc<Font>> {
    static FRAKTUR: OnceLock<std::result::Result<Arc<Font>, String>> = OnceLock::new();
    cached_math_font(&FRAKTUR, include_bytes!("../assets/PanacheMathFraktur.ttf"))
}
impl FontBook {
    pub fn new(primary: &[u8], fallbacks: &[Vec<u8>]) -> Result<Self> {
        let primary = Self::load_primary(primary)?;
        let mut fonts = Vec::with_capacity(fallbacks.len() + 1);
        let single_line = match primary {
            PrimaryFont::Outline(font) => {
                fonts.push(font);
                None
            }
            PrimaryFont::SingleLine(svg) => {
                // Keep `self.fonts[0]` deterministically on Handlee for metrics, MathPen
                // chevrons/root fallbacks, and uncovered math symbols regardless of whether
                // a CJK `--fallback-font` is attached.
                fonts.push(Arc::new(LatinFont::Handlee.load()?.clone()));
                Some(svg)
            }
        };
        for bytes in fallbacks {
            fonts.push(Self::load(bytes)?);
        }
        Ok(Self {
            fonts,
            coverage: HashMap::new(),
            single_line,
        })
    }
    /// Load primary and user fallback fonts in priority order, then append
    /// embedded OFL math-alphabet subsets only for characters still uncovered.
    pub fn new_with_math_fallbacks(
        primary: &[u8],
        fallbacks: &[Vec<u8>],
        text: &str,
    ) -> Result<Self> {
        let mut book = Self::new(primary, fallbacks)?;
        let needed = rendered_characters(text);
        let uncovered = |c: char, book: &Self| {
            !book.uses_single_line(c) && !book.fonts.iter().any(|f| visible_glyph(f, c))
        };
        if needed
            .iter()
            .any(|&c| CALLIGRAPHIC_CAPITALS.contains(c) && uncovered(c, &book))
        {
            book.fonts.push(cached_math_script()?);
        }
        if needed.iter().any(|&c| {
            (BLACKBOARD_CAPITALS.contains(c) || ('\u{1d538}'..='\u{1d551}').contains(&c))
                && uncovered(c, &book)
        }) {
            book.fonts.push(cached_math_blackboard()?);
        }
        if needed
            .iter()
            .any(|&c| FRAKTUR_LETTERS.contains(c) && uncovered(c, &book))
        {
            book.fonts.push(cached_math_fraktur()?);
        }
        Ok(book)
    }
    pub fn load_primary(bytes: &[u8]) -> Result<PrimaryFont> {
        if crate::svg_font::SingleLineSvgFont::looks_like_svg_font(bytes) {
            Ok(PrimaryFont::SingleLine(
                crate::svg_font::SingleLineSvgFont::parse(bytes)?,
            ))
        } else {
            Ok(PrimaryFont::Outline(Self::load(bytes)?))
        }
    }
    pub fn load(bytes: &[u8]) -> Result<Arc<Font>> {
        let face = ttf_parser::Face::parse(bytes, 0)
            .map_err(|e| Error::new("invalid_font", e.to_string()))?;
        let sanitized = has_conflicting_non_unicode_cmap(&face)
            .then(|| strip_non_unicode_cmap_records(bytes))
            .flatten();
        let data = sanitized.as_deref().unwrap_or(bytes);
        Font::from_bytes(data, FontSettings::default())
            .map(Arc::new)
            .map_err(|e| Error::new("invalid_font", e))
    }
    // 2026-10-15：服务端与移动端共享同一缺字链；所选字体保留优先级，只为未覆盖字符读取备用。
    pub fn with_text_fallbacks(
        primary: Arc<Font>,
        text: &str,
        load: impl FnMut(&str) -> Result<Option<Arc<Font>>>,
    ) -> Result<Self> {
        Self::with_blackboard_mode(PrimaryFont::Outline(primary), text, true, load)
    }
    pub fn with_request_fallbacks(
        primary: Arc<Font>,
        text: &str,
        params: &crate::Parameters,
        load: impl FnMut(&str) -> Result<Option<Arc<Font>>>,
    ) -> Result<Self> {
        Self::with_primary_request_fallbacks(PrimaryFont::Outline(primary), text, params, load)
    }
    pub fn with_primary_request_fallbacks(
        primary: PrimaryFont,
        text: &str,
        params: &crate::Parameters,
        load: impl FnMut(&str) -> Result<Option<Arc<Font>>>,
    ) -> Result<Self> {
        Self::with_blackboard_mode(
            primary,
            text,
            crate::fine_edit::uses_bmp_blackboard_subset(text, params),
            load,
        )
    }
    fn with_blackboard_mode(
        primary: PrimaryFont,
        text: &str,
        bmp_blackboard: bool,
        mut load: impl FnMut(&str) -> Result<Option<Arc<Font>>>,
    ) -> Result<Self> {
        let (primary, single_line) = match primary {
            PrimaryFont::Outline(font) => (font, None),
            PrimaryFont::SingleLine(svg) => {
                (Arc::new(LatinFont::Handlee.load()?.clone()), Some(svg))
            }
        };
        let mut missing = rendered_characters(text);
        let mut coverage = HashMap::new();
        missing.retain(|c| {
            if single_line.as_ref().is_some_and(|svg| {
                svg.glyph(*c).is_some()
                    || svg.synthesize_glyph(*c).is_some()
                    || crate::render::glyph::greek_homoglyph(*c)
                        .is_some_and(|alias| svg.glyph(alias).is_some())
            }) {
                false
            } else if visible_glyph(&primary, *c) {
                coverage.insert(*c, 0);
                false
            } else {
                true
            }
        });
        let mut fallbacks = Vec::new();
        if missing.iter().any(|c| CALLIGRAPHIC_CAPITALS.contains(*c)) {
            // 2026-10-22：随包字库只覆盖八个花体字母；内部 OFL 子集补全而不依赖系统字体。
            let font = cached_math_script()?;
            missing.retain(|c| {
                if CALLIGRAPHIC_CAPITALS.contains(*c) && visible_glyph(&font, *c) {
                    coverage.insert(*c, fallbacks.len() + 1);
                    false
                } else {
                    true
                }
            });
            fallbacks.push(font);
        }
        let is_blackboard = |c: char| {
            if bmp_blackboard {
                BLACKBOARD_CAPITALS.contains(c)
            } else {
                ('\u{1d538}'..='\u{1d551}').contains(&c)
            }
        };
        if missing.iter().any(|c| is_blackboard(*c)) {
            // 2026-10-15：7 个 BMP 字母样符号（ℂℍℕℙℚℝℤ）与 19 个增补区黑板大写
            // （U+1D538–U+1D550，跳过 6 个未分配空洞）共 26 个均由内部 AMS 子集补字，
            // 避免绕过子集冷加载多个大字体；< Fine29 旧精调稿保留原有回退行为。
            let font = cached_math_blackboard()?;
            missing.retain(|c| {
                if is_blackboard(*c) && visible_glyph(&font, *c) {
                    coverage.insert(*c, fallbacks.len() + 1);
                    false
                } else {
                    true
                }
            });
            fallbacks.push(font);
        }
        if missing.iter().any(|c| FRAKTUR_LETTERS.contains(*c)) {
            // 2026-12-23：随包字库缺少绝大多数哥特体字母；内部 OFL 子集补全大小写而不冷加载大字体。
            let font = cached_math_fraktur()?;
            missing.retain(|c| {
                if FRAKTUR_LETTERS.contains(*c) && visible_glyph(&font, *c) {
                    coverage.insert(*c, fallbacks.len() + 1);
                    false
                } else {
                    true
                }
            });
            fallbacks.push(font);
        }
        for name in FALLBACK_FONT_NAMES {
            if missing.is_empty() {
                break;
            }
            if let Some(font) = load(name)? {
                missing.retain(|c| {
                    if visible_glyph(&font, *c) {
                        coverage.insert(*c, fallbacks.len() + 1);
                        false
                    } else {
                        true
                    }
                });
                fallbacks.push(font);
            }
        }
        let mut book = Self::from_fonts(primary, fallbacks);
        book.coverage = coverage;
        book.single_line = single_line;
        Ok(book)
    }
    pub fn from_fonts(primary: Arc<Font>, fallbacks: Vec<Arc<Font>>) -> Self {
        let mut fonts = vec![primary];
        fonts.extend(fallbacks);
        Self {
            fonts,
            coverage: HashMap::new(),
            single_line: None,
        }
    }
    pub(crate) fn single_line_glyph(&self, c: char) -> Option<&crate::svg_font::SvgGlyph> {
        self.single_line.as_ref()?.glyph(c)
    }
    pub(crate) fn single_line_or_synthetic(
        &self,
        c: char,
    ) -> Option<std::borrow::Cow<'_, crate::svg_font::SvgGlyph>> {
        let font = self.single_line.as_ref()?;
        if let Some(g) = font.glyph(c) {
            Some(std::borrow::Cow::Borrowed(g))
        } else if let Some(g) = font.synthesize_glyph(c) {
            Some(std::borrow::Cow::Owned(g))
        } else {
            crate::render::glyph::greek_homoglyph(c)
                .and_then(|alias| font.glyph(alias).map(std::borrow::Cow::Borrowed))
        }
    }
    pub(crate) fn single_line_font(&self) -> Option<&crate::svg_font::SingleLineSvgFont> {
        self.single_line.as_deref()
    }
    pub(crate) fn is_single_line(&self) -> bool {
        self.single_line.is_some()
    }
    pub(crate) fn has_single_line(&self, c: char) -> bool {
        self.single_line_glyph(c).is_some()
    }
    pub(crate) fn uses_single_line(&self, c: char) -> bool {
        self.has_single_line(c)
            || (c == '℃' && self.has_single_line('C'))
            || (c == '℉' && self.has_single_line('F'))
            || self
                .single_line
                .as_ref()
                .is_some_and(|f| f.synthesize_glyph(c).is_some())
            || crate::render::glyph::greek_homoglyph(c)
                .is_some_and(|alias| self.has_single_line(alias))
    }
    pub(crate) fn for_char(&self, c: char) -> &Font {
        if let Some(index) = self.coverage.get(&c) {
            return &self.fonts[*index];
        }
        self.fonts
            .iter()
            .find(|f| visible_glyph(f, c))
            .unwrap_or(&self.fonts[0])
    }
    pub(crate) fn primary(&self) -> &Font {
        &self.fonts[0]
    }
}

// 2026-12-23：fontdue 遍历全部 cmap 子表；混入 MacRoman（pid=1, eid=0）记录的字体会把
// 未覆盖的 U+0080..U+00FF 码位误映射到同字节字形（如 Å→≈、¬→¨）并绕过缺字回退。
// 仅当非 Unicode 子表与 Unicode 子表存在非零映射冲突时剔除，保留无冲突字体（如李国夫手写体）的 file_hash。
fn has_conflicting_non_unicode_cmap(face: &ttf_parser::Face<'_>) -> bool {
    let Some(cmap) = face.tables().cmap else {
        return false;
    };
    let mut unicode_subtables = Vec::new();
    let mut non_unicode_subtables = Vec::new();
    for sub in cmap.subtables {
        if sub.is_unicode() {
            unicode_subtables.push(sub);
        } else {
            non_unicode_subtables.push(sub);
        }
    }
    if unicode_subtables.is_empty() || non_unicode_subtables.is_empty() {
        return false;
    }
    let unicode_glyph = |cp: u32| -> Option<u16> {
        let mut gid = None;
        for sub in &unicode_subtables {
            if let Some(id) = sub.glyph_index(cp).filter(|g| g.0 != 0) {
                gid = Some(id.0);
            }
        }
        gid
    };
    for sub in non_unicode_subtables {
        if !matches!(
            sub.format,
            ttf_parser::cmap::Format::ByteEncodingTable(..)
                | ttf_parser::cmap::Format::TrimmedTableMapping(..)
        ) {
            return true;
        }
        let mut conflict = false;
        sub.codepoints(|cp| {
            if conflict || char::from_u32(cp).is_none() {
                return;
            }
            if let Some(gid) = sub.glyph_index(cp).filter(|g| g.0 != 0)
                && unicode_glyph(cp) != Some(gid.0)
            {
                conflict = true;
            }
        });
        if conflict {
            return true;
        }
    }
    false
}

// 按 ttf-parser 的 Subtable::is_unicode() 规则原地剔除非 Unicode 记录，保留全部子表偏移。
fn strip_non_unicode_cmap_records(bytes: &[u8]) -> Option<Vec<u8>> {
    fn read_u16(bytes: &[u8], off: usize) -> Option<u16> {
        Some(u16::from_be_bytes(
            bytes.get(off..off.checked_add(2)?)?.try_into().ok()?,
        ))
    }
    fn read_u32(bytes: &[u8], off: usize) -> Option<u32> {
        Some(u32::from_be_bytes(
            bytes.get(off..off.checked_add(4)?)?.try_into().ok()?,
        ))
    }

    let face_off = if bytes.starts_with(b"ttcf") {
        let num_fonts = usize::try_from(read_u32(bytes, 8)?).ok()?;
        if num_fonts == 0 {
            return None;
        }
        let min_face_off = 12usize.checked_add(num_fonts.checked_mul(4)?)?;
        let offset = usize::try_from(read_u32(bytes, 12)?).ok()?;
        if offset < min_face_off {
            return None;
        }
        offset
    } else {
        0
    };
    let num_tables = usize::from(read_u16(bytes, face_off.checked_add(4)?)?);
    let dir_off = face_off.checked_add(12)?;
    let dir_len = num_tables.checked_mul(16)?;
    let dir_end = dir_off.checked_add(dir_len)?;
    if dir_end > bytes.len() {
        return None;
    }

    let mut cmap_span = None;
    for i in 0..num_tables {
        let entry = dir_off + i * 16;
        if bytes.get(entry..entry + 4) == Some(b"cmap") {
            if cmap_span.is_some() {
                return None;
            }
            let offset = usize::try_from(read_u32(bytes, entry + 8)?).ok()?;
            let length = usize::try_from(read_u32(bytes, entry + 12)?).ok()?;
            let end = offset.checked_add(length)?;
            if end > bytes.len() || length < 4 || (offset < dir_end && dir_off < end) {
                return None;
            }
            cmap_span = Some((offset, length));
        }
    }
    let (cmap_off, cmap_len) = cmap_span?;
    let num_records = usize::from(read_u16(bytes, cmap_off + 2)?);
    let records_end = 4usize.checked_add(num_records.checked_mul(8)?)?;
    if records_end > cmap_len {
        return None;
    }

    let mut kept: Vec<[u8; 8]> = Vec::with_capacity(num_records);
    for i in 0..num_records {
        let rec_off = cmap_off + 4 + i * 8;
        let pid = read_u16(bytes, rec_off)?;
        let eid = read_u16(bytes, rec_off + 2)?;
        let sub_rel = usize::try_from(read_u32(bytes, rec_off + 4)?).ok()?;
        let sub_format = sub_rel
            .checked_add(2)
            .filter(|&end| end <= cmap_len)
            .and_then(|_| read_u16(bytes, cmap_off.checked_add(sub_rel)?));
        let is_unicode = pid == 0
            || (pid == 3 && eid == 1)
            || (pid == 3 && eid == 10 && matches!(sub_format, Some(12 | 13)));
        if is_unicode {
            if sub_rel < records_end {
                return None;
            }
            kept.push(bytes.get(rec_off..rec_off + 8)?.try_into().ok()?);
        }
    }
    if kept.is_empty() || kept.len() == num_records {
        return None;
    }

    let mut sanitized = bytes.to_vec();
    sanitized[cmap_off + 2..cmap_off + 4].copy_from_slice(&(kept.len() as u16).to_be_bytes());
    let mut write_at = cmap_off + 4;
    for rec in kept {
        sanitized[write_at..write_at + 8].copy_from_slice(&rec);
        write_at += 8;
    }
    sanitized[write_at..cmap_off + records_end].fill(0);
    ttf_parser::Face::parse(&sanitized, 0).ok()?;
    Some(sanitized)
}

#[cfg(test)]
mod tests;
