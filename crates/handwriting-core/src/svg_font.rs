//! Parser for SVG 1.1 single-line stroke fonts (Hershey / EMS / Inkscape format).
//! Flattens vector glyph strokes directly into baseline-relative Y-down `em`
//! coordinates so Panache can draw anti-aliased previews and record 100% native
//! single-line paths without Guo-Hall skeletonization.
use crate::{Error, Result};
use quick_xml::{Reader, events::Event};
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::Read,
    path::Path,
    sync::Arc,
};

pub const MAX_BYTES: usize = 16 * 1024 * 1024;
const MAX_FAMILY_NAME_CHARS: usize = 256;
const MAX_GLYPHS: usize = 20_000;
const MAX_POINTS_PER_GLYPH: usize = 4_096;
const MAX_TOTAL_POINTS: usize = 500_000;
const MAX_EM_ABS: f64 = 100.0;

const MAX_LIGATURES: usize = 2_000;
const MAX_HKERN_PAIRS: usize = 20_000;

#[derive(Clone, Debug)]
pub(crate) struct SvgGlyph {
    pub(crate) advance_em: f32,
    pub(crate) polylines: Vec<Vec<(f32, f32)>>,
}

#[derive(Clone, Debug)]
pub struct SingleLineSvgFont {
    family_name: Option<String>,
    ascent_em: f32,
    descent_em: f32,
    default_adv_em: f32,
    glyphs: HashMap<char, SvgGlyph>,
    ligatures: HashMap<String, SvgGlyph>,
    hkern: HashMap<(char, char), f32>,
}

impl SingleLineSvgFont {
    /// Read a candidate single-line SVG font file without following symlinks or
    /// exceeding `max_bytes.min(MAX_BYTES)`.
    pub fn read_candidate_bounded(path: &Path, max_bytes: usize) -> Option<Vec<u8>> {
        let limit = max_bytes.min(MAX_BYTES);
        let meta = fs::symlink_metadata(path).ok()?;
        if meta.file_type().is_symlink() || !meta.is_file() || meta.len() > limit as u64 {
            return None;
        }
        let mut bytes = Vec::new();
        fs::File::open(path)
            .ok()?
            .take(limit as u64 + 1)
            .read_to_end(&mut bytes)
            .ok()?;
        if bytes.len() > limit || !Self::looks_like_svg_font(&bytes) {
            return None;
        }
        Some(bytes)
    }

    /// Fast heuristic to distinguish SVG 1.1 `<font>` files from TTF/OTF binaries.
    pub fn looks_like_svg_font(bytes: &[u8]) -> bool {
        if bytes.is_empty() || bytes.len() > MAX_BYTES {
            return false;
        }
        let trimmed = bytes
            .strip_prefix(&[0xEF, 0xBB, 0xBF])
            .unwrap_or(bytes)
            .trim_ascii_start();
        if !trimmed.starts_with(b"<") {
            return false;
        }
        let Ok(text) = std::str::from_utf8(trimmed) else {
            return false;
        };
        (text.contains("<font") || text.contains("<svg:font"))
            && (text.contains("<glyph") || text.contains("<svg:glyph"))
    }

    /// Parse an SVG 1.1 single-line `<font>` document into normalized em-space strokes.
    pub fn parse(bytes: &[u8]) -> Result<Arc<Self>> {
        if bytes.is_empty() || bytes.len() > MAX_BYTES {
            return Err(Error::new(
                "invalid_font",
                "单线 SVG 字体文件大小超出限制（上限 16 MiB）",
            ));
        }
        let body = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
        let text = std::str::from_utf8(body)
            .map_err(|_| Error::new("invalid_font", "SVG 字体须为 UTF-8"))?;

        let mut reader = Reader::from_str(text);
        reader.config_mut().trim_text(true);
        let mut saw_font = false;
        let mut font_id: Option<String> = None;
        let mut font_family: Option<String> = None;
        let mut units_per_em = 1000.0_f64;
        let mut default_adv = 600.0_f64;
        let mut ascent = 800.0_f64;
        let mut descent = -200.0_f64;
        let mut raw_glyphs: Vec<(char, Option<f64>, Option<String>)> = Vec::new();
        let mut raw_ligatures: Vec<(String, Option<f64>, Option<String>)> = Vec::new();
        let mut name_to_char: HashMap<String, char> = HashMap::new();
        type RawHkern = (
            Option<String>,
            Option<String>,
            Option<String>,
            Option<String>,
            f64,
        );
        let mut raw_hkern: Vec<RawHkern> = Vec::new();
        let mut seen_unicode: HashSet<char> = HashSet::new();
        let mut seen_ligatures: HashSet<String> = HashSet::new();
        let mut seen_glyph_tags = 0usize;

        let mut buf = Vec::new();
        loop {
            match reader.read_event_into(&mut buf) {
                Ok(Event::Start(ref e)) | Ok(Event::Empty(ref e)) => {
                    let local = e.local_name();
                    match local.as_ref() {
                        "font" => {
                            saw_font = true;
                            for attr in e.attributes().flatten() {
                                let key = attr.key.as_ref();
                                let val = attr
                                    .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                                    .map_err(|err| Error::new("invalid_font", err.to_string()))?;
                                match key {
                                    "id" => {
                                        let trimmed = val.trim();
                                        if !trimmed.is_empty() && font_id.is_none() {
                                            font_id = Some(
                                                trimmed
                                                    .chars()
                                                    .take(MAX_FAMILY_NAME_CHARS)
                                                    .collect(),
                                            );
                                        }
                                    }
                                    "horiz-adv-x" => {
                                        if let Ok(v) = val.trim().parse::<f64>()
                                            && v.is_finite()
                                            && v >= 0.0
                                        {
                                            default_adv = v;
                                        }
                                    }
                                    _ => {}
                                }
                            }
                        }
                        "font-face" => {
                            for attr in e.attributes().flatten() {
                                let key = attr.key.as_ref();
                                let val = attr
                                    .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                                    .map_err(|err| Error::new("invalid_font", err.to_string()))?;
                                let parsed = val.trim().parse::<f64>().ok();
                                match key {
                                    "font-family" => {
                                        let trimmed = val.trim();
                                        if !trimmed.is_empty() && font_family.is_none() {
                                            font_family = Some(
                                                trimmed
                                                    .chars()
                                                    .take(MAX_FAMILY_NAME_CHARS)
                                                    .collect(),
                                            );
                                        }
                                    }
                                    "units-per-em" => {
                                        units_per_em = parsed.unwrap_or(-1.0);
                                    }
                                    "ascent" => {
                                        if let Some(v) = parsed.filter(|v| v.is_finite()) {
                                            ascent = v;
                                        }
                                    }
                                    "descent" => {
                                        if let Some(v) = parsed.filter(|v| v.is_finite()) {
                                            descent = v;
                                        }
                                    }
                                    _ => {}
                                }
                            }
                        }
                        "glyph" => {
                            seen_glyph_tags += 1;
                            if seen_glyph_tags > MAX_GLYPHS {
                                return Err(Error::new(
                                    "invalid_font",
                                    "单线 SVG 字体字形数量超过上限（20000）",
                                ));
                            }
                            let mut unicode: Option<String> = None;
                            let mut glyph_name: Option<String> = None;
                            let mut adv: Option<f64> = None;
                            let mut d: Option<String> = None;
                            for attr in e.attributes().flatten() {
                                let key = attr.key.as_ref();
                                let val = attr
                                    .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                                    .map_err(|err| Error::new("invalid_font", err.to_string()))?;
                                match key {
                                    "unicode" => unicode = Some(val.into_owned()),
                                    "glyph-name" => glyph_name = Some(val.into_owned()),
                                    "horiz-adv-x" => {
                                        if let Ok(v) = val.trim().parse::<f64>()
                                            && v.is_finite()
                                            && v >= 0.0
                                        {
                                            adv = Some(v);
                                        }
                                    }
                                    "d" => d = Some(val.into_owned()),
                                    _ => {}
                                }
                            }
                            if let Some(u) = unicode {
                                let char_count = u.chars().count();
                                if char_count == 1 {
                                    let ch = u.chars().next().unwrap();
                                    if seen_unicode.insert(ch) {
                                        if let Some(name) = glyph_name
                                            && !name.is_empty()
                                        {
                                            name_to_char.entry(name).or_insert(ch);
                                        }
                                        raw_glyphs.push((ch, adv, d));
                                    }
                                } else if (2..=4).contains(&char_count)
                                    && raw_ligatures.len() < MAX_LIGATURES
                                    && u.chars().all(|c| !c.is_whitespace())
                                    && seen_ligatures.insert(u.clone())
                                {
                                    raw_ligatures.push((u, adv, d));
                                }
                            }
                        }
                        "hkern" => {
                            let mut u1: Option<String> = None;
                            let mut u2: Option<String> = None;
                            let mut g1: Option<String> = None;
                            let mut g2: Option<String> = None;
                            let mut k: Option<f64> = None;
                            for attr in e.attributes().flatten() {
                                let key = attr.key.as_ref();
                                let val = attr
                                    .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                                    .map_err(|err| Error::new("invalid_font", err.to_string()))?;
                                match key {
                                    "u1" => u1 = Some(val.into_owned()),
                                    "u2" => u2 = Some(val.into_owned()),
                                    "g1" => g1 = Some(val.into_owned()),
                                    "g2" => g2 = Some(val.into_owned()),
                                    "k" => {
                                        if let Ok(v) = val.trim().parse::<f64>()
                                            && v.is_finite()
                                        {
                                            k = Some(v);
                                        }
                                    }
                                    _ => {}
                                }
                            }
                            if let Some(kv) = k
                                && kv != 0.0
                                && raw_hkern.len() < MAX_HKERN_PAIRS
                            {
                                raw_hkern.push((u1, u2, g1, g2, kv));
                            }
                        }
                        "missing-glyph" => {}
                        _ => {}
                    }
                }
                Ok(Event::Eof) => break,
                Err(err) => {
                    return Err(Error::new(
                        "invalid_font",
                        format!("单线 SVG 字体 XML 解析失败：{err}"),
                    ));
                }
                _ => {}
            }
            buf.clear();
        }

        if !saw_font {
            return Err(Error::new("invalid_font", "SVG 文件缺少 <font> 定义"));
        }
        if !units_per_em.is_finite() || !(1.0..=100_000.0).contains(&units_per_em) {
            return Err(Error::new(
                "invalid_font",
                "SVG 字体 units-per-em 须在 1 到 100000 之间",
            ));
        }

        let inv_em = 1.0 / units_per_em;
        let mut total_font_pts = 0usize;
        let mut glyphs = HashMap::with_capacity(raw_glyphs.len());
        for (ch, adv, d_opt) in raw_glyphs {
            let polylines = match d_opt {
                Some(ref d) if !d.trim().is_empty() => {
                    parse_path_d(d, inv_em, &mut total_font_pts)?
                }
                _ => Vec::new(),
            };
            // Drop empty non-whitespace glyphs so missing outlines fall back to TTF.
            if !ch.is_whitespace() && polylines.is_empty() {
                continue;
            }
            let advance_em_f64 = adv.unwrap_or(default_adv) * inv_em;
            if !advance_em_f64.is_finite() || !(0.0..=MAX_EM_ABS).contains(&advance_em_f64) {
                return Err(Error::new("invalid_font", "SVG 字体字宽超出有效范围"));
            }
            glyphs.insert(
                ch,
                SvgGlyph {
                    advance_em: advance_em_f64 as f32,
                    polylines,
                },
            );
        }

        if glyphs.is_empty() {
            return Err(Error::new(
                "invalid_font",
                "单线 SVG 字体不包含任何有效的单字符 <glyph>",
            ));
        }

        let mut ligatures = HashMap::with_capacity(raw_ligatures.len());
        for (seq, adv, d_opt) in raw_ligatures {
            let polylines = match d_opt {
                Some(ref d) if !d.trim().is_empty() => {
                    parse_path_d(d, inv_em, &mut total_font_pts)?
                }
                _ => Vec::new(),
            };
            if polylines.is_empty() {
                continue;
            }
            let advance_em_f64 = adv.unwrap_or(default_adv) * inv_em;
            if !advance_em_f64.is_finite() || !(0.0..=MAX_EM_ABS).contains(&advance_em_f64) {
                continue;
            }
            ligatures.insert(
                seq,
                SvgGlyph {
                    advance_em: advance_em_f64 as f32,
                    polylines,
                },
            );
        }

        let mut hkern: HashMap<(char, char), f32> = HashMap::new();
        let resolve_side = |u_opt: Option<&str>, g_opt: Option<&str>| -> Vec<char> {
            let mut out = Vec::new();
            if let Some(u_list) = u_opt {
                for tok in u_list.split(',') {
                    let mut chars = tok.chars();
                    if let Some(c) = chars.next()
                        && chars.next().is_none()
                    {
                        out.push(c);
                    }
                }
            }
            if let Some(g_list) = g_opt {
                for tok in g_list.split(',') {
                    if let Some(&c) = name_to_char.get(tok.trim()) {
                        out.push(c);
                    }
                }
            }
            out
        };
        'hkern: for (u1, u2, g1, g2, kv) in raw_hkern {
            if hkern.len() >= MAX_HKERN_PAIRS {
                break 'hkern;
            }
            // SVG 1.1: `k` is subtracted from the advance between glyph 1 and glyph 2.
            let kern_em = (-(kv * inv_em) as f32).clamp(-0.5, 0.5);
            if !kern_em.is_finite() || kern_em == 0.0 {
                continue;
            }
            let left = resolve_side(u1.as_deref(), g1.as_deref());
            let right = resolve_side(u2.as_deref(), g2.as_deref());
            for l in &left {
                for r in &right {
                    if hkern.len() >= MAX_HKERN_PAIRS {
                        break 'hkern;
                    }
                    hkern.entry((*l, *r)).or_insert(kern_em);
                }
            }
        }

        let norm_metric = |v: f64, fallback: f32| {
            let m = v * inv_em;
            if m.is_finite() && m.abs() <= MAX_EM_ABS {
                m as f32
            } else {
                fallback
            }
        };
        Ok(Arc::new(Self {
            family_name: font_family.or(font_id),
            ascent_em: norm_metric(ascent, 0.8),
            descent_em: norm_metric(descent, -0.2),
            default_adv_em: norm_metric(default_adv, 0.6),
            glyphs,
            ligatures,
            hkern,
        }))
    }

    pub fn family_name(&self) -> Option<&str> {
        self.family_name.as_deref()
    }

    pub(crate) fn glyph(&self, c: char) -> Option<&SvgGlyph> {
        self.glyphs.get(&c)
    }

    pub(crate) fn kern_em(&self, prev: char, next: char) -> f32 {
        self.hkern.get(&(prev, next)).copied().unwrap_or(0.0)
    }

    /// Greedy longest-match SVG 1.1 cursive ligature lookup (`4..=2` chars).
    pub(crate) fn match_ligature(&self, chars: &[char]) -> Option<(usize, &SvgGlyph)> {
        if self.ligatures.is_empty() || chars.len() < 2 {
            return None;
        }
        let max_len = chars.len().min(4);
        let mut buf = String::with_capacity(16);
        for len in (2..=max_len).rev() {
            buf.clear();
            for &ch in &chars[..len] {
                buf.push(ch);
            }
            if let Some(g) = self.ligatures.get(&buf) {
                return Some((len, g));
            }
        }
        None
    }

    /// Synthesize a 100% single-line fallback glyph for NFC accented Latin letters
    /// (when the base ASCII letter exists in this font) or minimal monoline punctuation.
    pub(crate) fn synthesize_glyph(&self, c: char) -> Option<SvgGlyph> {
        if let Some((base, mark)) = decompose_accented_latin(c)
            && let Some(base_glyph) = self.glyphs.get(&base)
            && !base_glyph.polylines.is_empty()
        {
            return Some(attach_diacritic(base, base_glyph, mark));
        }
        fallback_punctuation(c)
    }

    pub fn glyph_count(&self) -> usize {
        self.glyphs.len()
    }

    pub fn ligature_count(&self) -> usize {
        self.ligatures.len()
    }

    pub fn hkern_count(&self) -> usize {
        self.hkern.len()
    }

    pub fn ascent_em(&self) -> f32 {
        self.ascent_em
    }

    pub fn descent_em(&self) -> f32 {
        self.descent_em
    }

    pub fn default_adv_em(&self) -> f32 {
        self.default_adv_em
    }
}

#[derive(Clone, Copy)]
enum Diacritic {
    Acute,
    Grave,
    Circumflex,
    Diaeresis,
    Tilde,
    Macron,
    Caron,
    Ring,
    Cedilla,
    DiaeresisAcute,
    DiaeresisCaron,
    DiaeresisGrave,
}

fn decompose_accented_latin(c: char) -> Option<(char, Diacritic)> {
    use Diacritic::*;
    Some(match c {
        'À' => ('A', Grave),
        'Á' => ('A', Acute),
        'Â' => ('A', Circumflex),
        'Ã' => ('A', Tilde),
        'Ä' => ('A', Diaeresis),
        'Å' => ('A', Ring),
        'Ā' => ('A', Macron),
        'à' => ('a', Grave),
        'á' => ('a', Acute),
        'â' => ('a', Circumflex),
        'ã' => ('a', Tilde),
        'ä' => ('a', Diaeresis),
        'å' => ('a', Ring),
        'ā' => ('a', Macron),
        'Ç' => ('C', Cedilla),
        'Č' => ('C', Caron),
        'ç' => ('c', Cedilla),
        'č' => ('c', Caron),
        'È' => ('E', Grave),
        'É' => ('E', Acute),
        'Ê' => ('E', Circumflex),
        'Ë' => ('E', Diaeresis),
        'Ē' => ('E', Macron),
        'è' => ('e', Grave),
        'é' => ('e', Acute),
        'ê' => ('e', Circumflex),
        'ë' => ('e', Diaeresis),
        'ē' => ('e', Macron),
        'Ì' => ('I', Grave),
        'Í' => ('I', Acute),
        'Î' => ('I', Circumflex),
        'Ï' => ('I', Diaeresis),
        'Ī' => ('I', Macron),
        'ì' => ('i', Grave),
        'í' => ('i', Acute),
        'î' => ('i', Circumflex),
        'ï' => ('i', Diaeresis),
        'ī' => ('i', Macron),
        'Ñ' => ('N', Tilde),
        'ñ' => ('n', Tilde),
        'Ò' => ('O', Grave),
        'Ó' => ('O', Acute),
        'Ô' => ('O', Circumflex),
        'Õ' => ('O', Tilde),
        'Ö' => ('O', Diaeresis),
        'Ō' => ('O', Macron),
        'ò' => ('o', Grave),
        'ó' => ('o', Acute),
        'ô' => ('o', Circumflex),
        'õ' => ('o', Tilde),
        'ö' => ('o', Diaeresis),
        'ō' => ('o', Macron),
        'Š' => ('S', Caron),
        'š' => ('s', Caron),
        'Ù' => ('U', Grave),
        'Ú' => ('U', Acute),
        'Û' => ('U', Circumflex),
        'Ü' => ('U', Diaeresis),
        'Ū' => ('U', Macron),
        'ù' => ('u', Grave),
        'ú' => ('u', Acute),
        'û' => ('u', Circumflex),
        'ü' => ('u', Diaeresis),
        'ū' => ('u', Macron),
        'Ǘ' => ('U', DiaeresisAcute),
        'Ǚ' => ('U', DiaeresisCaron),
        'Ǜ' => ('U', DiaeresisGrave),
        'ǘ' => ('u', DiaeresisAcute),
        'ǚ' => ('u', DiaeresisCaron),
        'ǜ' => ('u', DiaeresisGrave),
        'Ý' => ('Y', Acute),
        'ý' => ('y', Acute),
        'ÿ' => ('y', Diaeresis),
        'Ž' => ('Z', Caron),
        'ž' => ('z', Caron),
        _ => return None,
    })
}

fn push_upper_mark(out: &mut Vec<Vec<(f32, f32)>>, cx: f32, bot_y: f32, mark: Diacritic) {
    match mark {
        Diacritic::Acute => out.push(vec![(cx + 0.065, bot_y - 0.115), (cx - 0.060, bot_y)]),
        Diacritic::Grave => out.push(vec![(cx - 0.065, bot_y - 0.115), (cx + 0.060, bot_y)]),
        Diacritic::Circumflex => out.push(vec![
            (cx - 0.10, bot_y),
            (cx, bot_y - 0.115),
            (cx + 0.10, bot_y),
        ]),
        Diacritic::Diaeresis => {
            out.push(vec![(cx - 0.075, bot_y - 0.065), (cx - 0.075, bot_y)]);
            out.push(vec![(cx + 0.075, bot_y - 0.065), (cx + 0.075, bot_y)]);
        }
        Diacritic::Tilde => out.push(vec![
            (cx - 0.11, bot_y - 0.03),
            (cx - 0.055, bot_y - 0.09),
            (cx, bot_y - 0.055),
            (cx + 0.055, bot_y - 0.02),
            (cx + 0.11, bot_y - 0.08),
        ]),
        Diacritic::Macron => out.push(vec![(cx - 0.10, bot_y - 0.045), (cx + 0.10, bot_y - 0.045)]),
        Diacritic::Caron => out.push(vec![
            (cx - 0.10, bot_y - 0.105),
            (cx, bot_y),
            (cx + 0.10, bot_y - 0.105),
        ]),
        Diacritic::Ring => {
            let cy = bot_y - 0.06;
            let r = 0.052_f32;
            let mut ring = Vec::with_capacity(9);
            for i in 0..=8 {
                let th = -std::f32::consts::FRAC_PI_2 - i as f32 * std::f32::consts::TAU / 8.0;
                ring.push((cx + r * th.cos(), cy + r * th.sin()));
            }
            out.push(ring);
        }
        Diacritic::DiaeresisAcute => {
            push_upper_mark(out, cx, bot_y, Diacritic::Diaeresis);
            push_upper_mark(out, cx, bot_y - 0.105, Diacritic::Acute);
        }
        Diacritic::DiaeresisCaron => {
            push_upper_mark(out, cx, bot_y, Diacritic::Diaeresis);
            push_upper_mark(out, cx, bot_y - 0.105, Diacritic::Caron);
        }
        Diacritic::DiaeresisGrave => {
            push_upper_mark(out, cx, bot_y, Diacritic::Diaeresis);
            push_upper_mark(out, cx, bot_y - 0.105, Diacritic::Grave);
        }
        Diacritic::Cedilla => {}
    }
}

fn attach_diacritic(base_char: char, base: &SvgGlyph, mark: Diacritic) -> SvgGlyph {
    let mut polylines = base.polylines.clone();
    let poly_bbox = |poly: &[(f32, f32)]| -> (f32, f32, f32, f32) {
        poly.iter().fold(
            (
                f32::INFINITY,
                f32::INFINITY,
                f32::NEG_INFINITY,
                f32::NEG_INFINITY,
            ),
            |(l, t, r, b), &(x, y)| (l.min(x), t.min(y), r.max(x), b.max(y)),
        )
    };
    if base_char == 'i' && polylines.len() >= 2 {
        let stem_min_y = polylines
            .iter()
            .filter_map(|poly| {
                let (l, t, r, b) = poly_bbox(poly);
                (b - t > 0.12 || r - l > 0.12).then_some(t)
            })
            .fold(f32::INFINITY, f32::min);
        if stem_min_y.is_finite() {
            polylines.retain(|poly| {
                let (l, t, r, b) = poly_bbox(poly);
                let is_dot = b < stem_min_y - 0.05 && (r - l) <= 0.12 && (b - t) <= 0.12;
                !is_dot
            });
        }
    }
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (
        f32::INFINITY,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NEG_INFINITY,
    );
    for &(x, y) in polylines.iter().flatten() {
        min_x = min_x.min(x);
        min_y = min_y.min(y);
        max_x = max_x.max(x);
        max_y = max_y.max(y);
    }
    if min_x.is_finite() && min_y.is_finite() {
        let cx = 0.5 * (min_x + max_x);
        if matches!(mark, Diacritic::Cedilla) {
            let top = max_y + 0.01;
            polylines.push(vec![
                (cx + 0.01, top),
                (cx + 0.04, top + 0.055),
                (cx + 0.015, top + 0.12),
                (cx - 0.055, top + 0.155),
            ]);
        } else {
            push_upper_mark(&mut polylines, cx, min_y - 0.075, mark);
        }
    }
    SvgGlyph {
        advance_em: base.advance_em,
        polylines,
    }
}

fn fallback_punctuation(c: char) -> Option<SvgGlyph> {
    let (advance_em, polylines) = match c {
        '.' => (0.26, vec![vec![(0.12, -0.055), (0.12, 0.0)]]),
        ',' => (
            0.26,
            vec![vec![(0.145, -0.045), (0.135, 0.035), (0.085, 0.135)]],
        ),
        ':' => (
            0.26,
            vec![
                vec![(0.13, -0.43), (0.13, -0.375)],
                vec![(0.13, -0.055), (0.13, 0.0)],
            ],
        ),
        ';' => (
            0.28,
            vec![
                vec![(0.145, -0.43), (0.145, -0.375)],
                vec![(0.145, -0.045), (0.135, 0.035), (0.085, 0.135)],
            ],
        ),
        '-' => (0.46, vec![vec![(0.08, -0.28), (0.38, -0.28)]]),
        '_' => (0.52, vec![vec![(0.04, 0.09), (0.48, 0.09)]]),
        '/' => (0.44, vec![vec![(0.38, -0.72), (0.08, 0.06)]]),
        '\'' => (0.24, vec![vec![(0.13, -0.70), (0.11, -0.48)]]),
        '"' => (
            0.32,
            vec![
                vec![(0.105, -0.70), (0.09, -0.50)],
                vec![(0.23, -0.70), (0.215, -0.50)],
            ],
        ),
        '!' => (
            0.28,
            vec![
                vec![(0.14, -0.70), (0.14, -0.19)],
                vec![(0.14, -0.055), (0.14, 0.0)],
            ],
        ),
        '?' => (
            0.44,
            vec![
                vec![
                    (0.08, -0.56),
                    (0.12, -0.66),
                    (0.22, -0.70),
                    (0.33, -0.66),
                    (0.37, -0.55),
                    (0.33, -0.43),
                    (0.22, -0.34),
                    (0.20, -0.21),
                ],
                vec![(0.20, -0.055), (0.20, 0.0)],
            ],
        ),
        _ => return None,
    };
    Some(SvgGlyph {
        advance_em,
        polylines,
    })
}

struct PathScanner<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> PathScanner<'a> {
    fn new(s: &'a str) -> Self {
        Self {
            bytes: s.as_bytes(),
            pos: 0,
        }
    }

    fn skip_sep(&mut self) {
        while self.pos < self.bytes.len() {
            match self.bytes[self.pos] {
                b' ' | b'\t' | b'\r' | b'\n' | b',' => self.pos += 1,
                _ => break,
            }
        }
    }

    fn peek_cmd(&mut self) -> Option<u8> {
        self.skip_sep();
        let b = *self.bytes.get(self.pos)?;
        if b.is_ascii_alphabetic() {
            Some(b)
        } else {
            None
        }
    }

    fn take_cmd(&mut self) -> Option<u8> {
        let cmd = self.peek_cmd()?;
        self.pos += 1;
        Some(cmd)
    }

    fn is_done(&mut self) -> bool {
        self.skip_sep();
        self.pos >= self.bytes.len()
    }

    fn take_number(&mut self) -> Result<f64> {
        self.skip_sep();
        let start = self.pos;
        if self.pos < self.bytes.len() && matches!(self.bytes[self.pos], b'+' | b'-') {
            self.pos += 1;
        }
        let mut saw_digit = false;
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
            saw_digit = true;
            self.pos += 1;
        }
        if self.pos < self.bytes.len() && self.bytes[self.pos] == b'.' {
            self.pos += 1;
            while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
                saw_digit = true;
                self.pos += 1;
            }
        }
        if !saw_digit {
            return Err(Error::new("invalid_font", "SVG 字体路径参数无效"));
        }
        if self.pos < self.bytes.len() && matches!(self.bytes[self.pos], b'e' | b'E') {
            self.pos += 1;
            if self.pos < self.bytes.len() && matches!(self.bytes[self.pos], b'+' | b'-') {
                self.pos += 1;
            }
            let mut exp_digits = false;
            while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
                exp_digits = true;
                self.pos += 1;
            }
            if !exp_digits {
                return Err(Error::new("invalid_font", "SVG 字体路径指数格式无效"));
            }
        }
        let token = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| Error::new("invalid_font", "SVG 字体路径编码无效"))?;
        let val = token
            .parse::<f64>()
            .map_err(|_| Error::new("invalid_font", "SVG 字体路径数值解析失败"))?;
        if !val.is_finite() {
            return Err(Error::new("invalid_font", "SVG 字体路径含非有限坐标"));
        }
        Ok(val)
    }
}

fn push_pt(
    polylines: &mut [Vec<(f32, f32)>],
    total: &mut usize,
    total_font: &mut usize,
    x: f64,
    y: f64,
    inv_em: f64,
) -> Result<()> {
    *total += 1;
    if *total > MAX_POINTS_PER_GLYPH {
        return Err(Error::new(
            "invalid_font",
            "单线 SVG 字体单个字形顶点数超过上限（4096）",
        ));
    }
    *total_font += 1;
    if *total_font > MAX_TOTAL_POINTS {
        return Err(Error::new(
            "invalid_font",
            "单线 SVG 字体总顶点数超过上限（500000）",
        ));
    }
    let (nx, ny) = (x * inv_em, -y * inv_em);
    if !nx.is_finite() || !ny.is_finite() || nx.abs() > MAX_EM_ABS || ny.abs() > MAX_EM_ABS {
        return Err(Error::new("invalid_font", "SVG 字体路径坐标超出有效范围"));
    }
    let pt = (nx as f32, ny as f32);
    if let Some(cur) = polylines.last_mut()
        && cur
            .last()
            .is_none_or(|p| (p.0 - pt.0).abs() > 1e-6 || (p.1 - pt.1).abs() > 1e-6)
    {
        cur.push(pt);
    }
    Ok(())
}

fn parse_path_d(d: &str, inv_em: f64, total_font_pts: &mut usize) -> Result<Vec<Vec<(f32, f32)>>> {
    let mut scan = PathScanner::new(d);
    let mut polylines: Vec<Vec<(f32, f32)>> = Vec::new();
    let mut total_pts = 0usize;
    let (mut cx, mut cy) = (0.0_f64, 0.0_f64);
    let (mut sx, mut sy) = (0.0_f64, 0.0_f64);
    let mut last_ctrl_q: Option<(f64, f64)> = None;
    let mut last_ctrl_c: Option<(f64, f64)> = None;
    let mut cmd: Option<u8> = None;

    while !scan.is_done() {
        let active = if let Some(next_cmd) = scan.take_cmd() {
            cmd = Some(next_cmd);
            next_cmd
        } else if let Some(prev) = cmd {
            match prev {
                b'M' => b'L',
                b'm' => b'l',
                other => other,
            }
        } else {
            return Err(Error::new("invalid_font", "SVG 字体路径缺少起始命令"));
        };

        match active {
            b'M' | b'm' => {
                let x = scan.take_number()?;
                let y = scan.take_number()?;
                let (nx, ny) = if active == b'm' {
                    (cx + x, cy + y)
                } else {
                    (x, y)
                };
                cx = nx;
                cy = ny;
                sx = nx;
                sy = ny;
                polylines.push(Vec::new());
                push_pt(
                    &mut polylines,
                    &mut total_pts,
                    total_font_pts,
                    cx,
                    cy,
                    inv_em,
                )?;
                last_ctrl_q = None;
                last_ctrl_c = None;
            }
            b'L' | b'l' => {
                if polylines.is_empty() {
                    polylines.push(Vec::new());
                    push_pt(
                        &mut polylines,
                        &mut total_pts,
                        total_font_pts,
                        cx,
                        cy,
                        inv_em,
                    )?;
                }
                let x = scan.take_number()?;
                let y = scan.take_number()?;
                let (nx, ny) = if active == b'l' {
                    (cx + x, cy + y)
                } else {
                    (x, y)
                };
                cx = nx;
                cy = ny;
                push_pt(
                    &mut polylines,
                    &mut total_pts,
                    total_font_pts,
                    cx,
                    cy,
                    inv_em,
                )?;
                last_ctrl_q = None;
                last_ctrl_c = None;
            }
            b'H' | b'h' => {
                if polylines.is_empty() {
                    polylines.push(Vec::new());
                    push_pt(
                        &mut polylines,
                        &mut total_pts,
                        total_font_pts,
                        cx,
                        cy,
                        inv_em,
                    )?;
                }
                let x = scan.take_number()?;
                cx = if active == b'h' { cx + x } else { x };
                push_pt(
                    &mut polylines,
                    &mut total_pts,
                    total_font_pts,
                    cx,
                    cy,
                    inv_em,
                )?;
                last_ctrl_q = None;
                last_ctrl_c = None;
            }
            b'V' | b'v' => {
                if polylines.is_empty() {
                    polylines.push(Vec::new());
                    push_pt(
                        &mut polylines,
                        &mut total_pts,
                        total_font_pts,
                        cx,
                        cy,
                        inv_em,
                    )?;
                }
                let y = scan.take_number()?;
                cy = if active == b'v' { cy + y } else { y };
                push_pt(
                    &mut polylines,
                    &mut total_pts,
                    total_font_pts,
                    cx,
                    cy,
                    inv_em,
                )?;
                last_ctrl_q = None;
                last_ctrl_c = None;
            }
            b'Q' | b'q' => {
                if polylines.is_empty() {
                    polylines.push(Vec::new());
                    push_pt(
                        &mut polylines,
                        &mut total_pts,
                        total_font_pts,
                        cx,
                        cy,
                        inv_em,
                    )?;
                }
                let (x1, y1) = (scan.take_number()?, scan.take_number()?);
                let (x, y) = (scan.take_number()?, scan.take_number()?);
                let (qx, qy, ex, ey) = if active == b'q' {
                    (cx + x1, cy + y1, cx + x, cy + y)
                } else {
                    (x1, y1, x, y)
                };
                for k in 1..=8 {
                    let t = k as f64 / 8.0;
                    let mt = 1.0 - t;
                    let px = mt * mt * cx + 2.0 * mt * t * qx + t * t * ex;
                    let py = mt * mt * cy + 2.0 * mt * t * qy + t * t * ey;
                    push_pt(
                        &mut polylines,
                        &mut total_pts,
                        total_font_pts,
                        px,
                        py,
                        inv_em,
                    )?;
                }
                last_ctrl_q = Some((qx, qy));
                last_ctrl_c = None;
                cx = ex;
                cy = ey;
            }
            b'T' | b't' => {
                if polylines.is_empty() {
                    polylines.push(Vec::new());
                    push_pt(
                        &mut polylines,
                        &mut total_pts,
                        total_font_pts,
                        cx,
                        cy,
                        inv_em,
                    )?;
                }
                let (x, y) = (scan.take_number()?, scan.take_number()?);
                let (ex, ey) = if active == b't' {
                    (cx + x, cy + y)
                } else {
                    (x, y)
                };
                let (qx, qy) = match last_ctrl_q {
                    Some((px, py)) => (2.0 * cx - px, 2.0 * cy - py),
                    None => (cx, cy),
                };
                for k in 1..=8 {
                    let t = k as f64 / 8.0;
                    let mt = 1.0 - t;
                    let px = mt * mt * cx + 2.0 * mt * t * qx + t * t * ex;
                    let py = mt * mt * cy + 2.0 * mt * t * qy + t * t * ey;
                    push_pt(
                        &mut polylines,
                        &mut total_pts,
                        total_font_pts,
                        px,
                        py,
                        inv_em,
                    )?;
                }
                last_ctrl_q = Some((qx, qy));
                last_ctrl_c = None;
                cx = ex;
                cy = ey;
            }
            b'C' | b'c' => {
                if polylines.is_empty() {
                    polylines.push(Vec::new());
                    push_pt(
                        &mut polylines,
                        &mut total_pts,
                        total_font_pts,
                        cx,
                        cy,
                        inv_em,
                    )?;
                }
                let (x1, y1) = (scan.take_number()?, scan.take_number()?);
                let (x2, y2) = (scan.take_number()?, scan.take_number()?);
                let (x, y) = (scan.take_number()?, scan.take_number()?);
                let (c1x, c1y, c2x, c2y, ex, ey) = if active == b'c' {
                    (cx + x1, cy + y1, cx + x2, cy + y2, cx + x, cy + y)
                } else {
                    (x1, y1, x2, y2, x, y)
                };
                for k in 1..=10 {
                    let t = k as f64 / 10.0;
                    let mt = 1.0 - t;
                    let px = mt * mt * mt * cx
                        + 3.0 * mt * mt * t * c1x
                        + 3.0 * mt * t * t * c2x
                        + t * t * t * ex;
                    let py = mt * mt * mt * cy
                        + 3.0 * mt * mt * t * c1y
                        + 3.0 * mt * t * t * c2y
                        + t * t * t * ey;
                    push_pt(
                        &mut polylines,
                        &mut total_pts,
                        total_font_pts,
                        px,
                        py,
                        inv_em,
                    )?;
                }
                last_ctrl_c = Some((c2x, c2y));
                last_ctrl_q = None;
                cx = ex;
                cy = ey;
            }
            b'S' | b's' => {
                if polylines.is_empty() {
                    polylines.push(Vec::new());
                    push_pt(
                        &mut polylines,
                        &mut total_pts,
                        total_font_pts,
                        cx,
                        cy,
                        inv_em,
                    )?;
                }
                let (x2, y2) = (scan.take_number()?, scan.take_number()?);
                let (x, y) = (scan.take_number()?, scan.take_number()?);
                let (c2x, c2y, ex, ey) = if active == b's' {
                    (cx + x2, cy + y2, cx + x, cy + y)
                } else {
                    (x2, y2, x, y)
                };
                let (c1x, c1y) = match last_ctrl_c {
                    Some((px, py)) => (2.0 * cx - px, 2.0 * cy - py),
                    None => (cx, cy),
                };
                for k in 1..=10 {
                    let t = k as f64 / 10.0;
                    let mt = 1.0 - t;
                    let px = mt * mt * mt * cx
                        + 3.0 * mt * mt * t * c1x
                        + 3.0 * mt * t * t * c2x
                        + t * t * t * ex;
                    let py = mt * mt * mt * cy
                        + 3.0 * mt * mt * t * c1y
                        + 3.0 * mt * t * t * c2y
                        + t * t * t * ey;
                    push_pt(
                        &mut polylines,
                        &mut total_pts,
                        total_font_pts,
                        px,
                        py,
                        inv_em,
                    )?;
                }
                last_ctrl_c = Some((c2x, c2y));
                last_ctrl_q = None;
                cx = ex;
                cy = ey;
            }
            b'Z' | b'z' => {
                if !polylines.is_empty() {
                    push_pt(
                        &mut polylines,
                        &mut total_pts,
                        total_font_pts,
                        sx,
                        sy,
                        inv_em,
                    )?;
                }
                cx = sx;
                cy = sy;
                last_ctrl_q = None;
                last_ctrl_c = None;
                cmd = None;
            }
            _ => {
                return Err(Error::new(
                    "invalid_font",
                    format!("单线 SVG 字体暂不支持路径命令 '{}'", active as char),
                ));
            }
        }
    }

    polylines.retain(|p| p.len() >= 2);
    Ok(polylines)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_SVG_FONT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg">
  <defs>
    <font id="MiniEMS" horiz-adv-x="500">
      <font-face font-family="MiniEMS" units-per-em="1000" ascent="800" descent="-200"/>
      <missing-glyph horiz-adv-x="400"/>
      <glyph unicode=" " horiz-adv-x="280"/>
      <glyph unicode="fi" horiz-adv-x="500" d="M 100 0 L 100 700"/>
      <glyph unicode="A" horiz-adv-x="600" d="M 50 0 L 300 700 L 550 0 M 140 260 H 460"/>
      <glyph unicode="C" horiz-adv-x="560" d="M 500 600 Q 100 700 100 350 T 500 100"/>
      <glyph unicode="O" horiz-adv-x="600" d="M 300 700 C 50 700 50 0 300 0 S 550 700 300 700 Z"/>
      <glyph unicode="&amp;" horiz-adv-x="500" d="M 100 0 l 200 300 v -200 h 100"/>
    </font>
  </defs>
</svg>"#;

    #[test]
    fn parses_svg_single_line_font_commands_entities_ligatures_and_hkern() {
        assert!(SingleLineSvgFont::looks_like_svg_font(
            SAMPLE_SVG_FONT.as_bytes()
        ));
        let font = SingleLineSvgFont::parse(SAMPLE_SVG_FONT.as_bytes()).unwrap();
        assert_eq!(font.glyph_count(), 5);
        assert_eq!(font.ligature_count(), 1);
        assert!(font.match_ligature(&['f', 'i']).is_some());
        assert!(font.glyph(' ').unwrap().polylines.is_empty());
        let a = font.glyph('A').unwrap();
        assert_eq!(a.polylines.len(), 2);
        assert!((a.advance_em - 0.6).abs() < 1e-4);
        // Baseline-relative Y-down: font y=700 becomes -0.7 em.
        assert!((a.polylines[0][1].1 + 0.7).abs() < 1e-4);
        assert!(font.glyph('C').unwrap().polylines[0].len() > 10);
        let o = &font.glyph('O').unwrap().polylines[0];
        assert!((o.first().unwrap().0 - o.last().unwrap().0).abs() < 1e-4);
        assert!((o.first().unwrap().1 - o.last().unwrap().1).abs() < 1e-4);
        assert!(font.glyph('&').is_some());
    }

    #[test]
    fn parses_hkern_by_unicode_and_glyph_name_and_prefers_longest_ligature() {
        let svg = r#"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg">
  <defs>
    <font id="KernLig" horiz-adv-x="500">
      <font-face font-family="KernLig" units-per-em="1000" ascent="800" descent="-200"/>
      <glyph unicode="A" glyph-name="A_cap" horiz-adv-x="600" d="M 50 0 L 300 700 L 550 0"/>
      <glyph unicode="V" glyph-name="V_cap" horiz-adv-x="600" d="M 50 700 L 300 0 L 550 700"/>
      <glyph unicode="T" glyph-name="T_glyph" horiz-adv-x="540" d="M 40 700 H 500 M 270 700 V 0"/>
      <glyph unicode="o" glyph-name="o_glyph" horiz-adv-x="500" d="M 250 440 C 80 440 80 0 250 0 Z"/>
      <glyph unicode="fi" horiz-adv-x="460" d="M 80 0 V 700 H 360 V 0"/>
      <glyph unicode="ffi" horiz-adv-x="620" d="M 60 0 V 700 H 540 V 0"/>
      <hkern u1="A" u2="V" k="80"/>
      <hkern g1="T_glyph" g2="o_glyph" k="60"/>
    </font>
  </defs>
</svg>"#;
        let font = SingleLineSvgFont::parse(svg.as_bytes()).unwrap();
        assert_eq!(font.ligature_count(), 2);
        assert_eq!(font.hkern_count(), 2);
        assert!((font.kern_em('A', 'V') + 0.08).abs() < 1e-4);
        assert!((font.kern_em('T', 'o') + 0.06).abs() < 1e-4);
        assert_eq!(font.kern_em('A', 'T'), 0.0);
        let (len, lig) = font.match_ligature(&['f', 'f', 'i', 'x']).unwrap();
        assert_eq!(len, 3);
        assert!((lig.advance_em - 0.62).abs() < 1e-4);

        let wide: String = ('a'..='z')
            .chain('A'..='Z')
            .map(|c| c.to_string())
            .collect::<Vec<_>>()
            .join(",");
        let mut big = String::from(
            r#"<svg><font><font-face units-per-em="1000"/><glyph unicode="a" d="M0 0L100 100"/>"#,
        );
        for k in 1..=20 {
            big.push_str(&format!(r#"<hkern u1="{wide}" u2="{wide}" k="{k}"/>"#));
        }
        big.push_str("</font></svg>");
        let capped = SingleLineSvgFont::parse(big.as_bytes()).unwrap();
        assert!(capped.hkern_count() <= MAX_HKERN_PAIRS);
    }

    #[test]
    fn rejects_non_font_svg_and_malformed_definitions() {
        assert!(!SingleLineSvgFont::looks_like_svg_font(
            br#"<svg><rect/></svg>"#
        ));
        assert_eq!(
            SingleLineSvgFont::parse(br#"<svg><rect/></svg>"#)
                .err()
                .unwrap()
                .code,
            "invalid_font"
        );
        let bad_em = r#"<svg><font><font-face units-per-em="0"/><glyph unicode="A" d="M0 0L1 1"/></font></svg>"#;
        assert_eq!(
            SingleLineSvgFont::parse(bad_em.as_bytes())
                .err()
                .unwrap()
                .code,
            "invalid_font"
        );
        let bad_xml = r#"<svg><font><glyph unicode="A""#;
        assert_eq!(
            SingleLineSvgFont::parse(bad_xml.as_bytes())
                .err()
                .unwrap()
                .code,
            "invalid_font"
        );
        let tiny_em = r#"<svg><font><font-face units-per-em="0.1"/><glyph unicode="A" d="M0 0L1 1"/></font></svg>"#;
        assert!(SingleLineSvgFont::parse(tiny_em.as_bytes()).is_err());
        let huge_coord = r#"<svg><font><font-face units-per-em="1000"/><glyph unicode="A" d="M0 0L1e300 0"/></font></svg>"#;
        assert!(SingleLineSvgFont::parse(huge_coord.as_bytes()).is_err());
        let empty_non_ws = r#"<svg:svg xmlns:svg="http://www.w3.org/2000/svg"><svg:font><svg:font-face units-per-em="1000"/><svg:glyph unicode="中"/><svg:glyph unicode="A" d="M0 0L100 500"/></svg:font></svg:svg>"#;
        assert!(SingleLineSvgFont::looks_like_svg_font(
            empty_non_ws.as_bytes()
        ));
        let parsed = SingleLineSvgFont::parse(empty_non_ws.as_bytes()).unwrap();
        assert!(parsed.glyph('中').is_none());
        assert!(parsed.glyph('A').is_some());
    }

    #[test]
    fn diacritic_strips_dot_on_lowercase_i_and_keeps_stem() {
        let font = SingleLineSvgFont::parse(
            br#"<svg><font><font-face units-per-em="1000" ascent="800" descent="-200"/>
            <glyph unicode="i" horiz-adv-x="260" d="M 130 420 V 0 M 130 580 L 130 620"/></font></svg>"#,
        )
        .unwrap();
        let i_dia = font.synthesize_glyph('ï').unwrap();
        // Original dot stripped (1 stem remains) + 2 diaeresis ticks = 3 polylines.
        assert_eq!(i_dia.polylines.len(), 3);
        assert_eq!(i_dia.advance_em, 0.26);
        assert!(
            i_dia
                .polylines
                .iter()
                .any(|p| p == &vec![(0.13, -0.42), (0.13, 0.0)])
        );
        assert!(
            !i_dia
                .polylines
                .iter()
                .any(|p| p == &vec![(0.13, -0.58), (0.13, -0.62)])
        );
    }
}
