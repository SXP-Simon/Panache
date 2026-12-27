//! Parser for SVG 1.1 single-line stroke fonts (Hershey / EMS / Inkscape format).
//! Flattens vector glyph strokes directly into baseline-relative Y-down `em`
//! coordinates so Panache can draw anti-aliased previews and record 100% native
//! single-line paths without Guo-Hall skeletonization.
use crate::{Error, Result};
use quick_xml::{Reader, events::Event};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

const MAX_BYTES: usize = 16 * 1024 * 1024;
const MAX_GLYPHS: usize = 20_000;
const MAX_POINTS_PER_GLYPH: usize = 4_096;
const MAX_TOTAL_POINTS: usize = 500_000;
const MAX_EM_ABS: f64 = 100.0;

#[derive(Clone, Debug)]
pub(crate) struct SvgGlyph {
    pub(crate) advance_em: f32,
    pub(crate) polylines: Vec<Vec<(f32, f32)>>,
}

#[derive(Clone, Debug)]
pub struct SingleLineSvgFont {
    ascent_em: f32,
    descent_em: f32,
    default_adv_em: f32,
    glyphs: HashMap<char, SvgGlyph>,
}

impl SingleLineSvgFont {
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
        let mut units_per_em = 1000.0_f64;
        let mut default_adv = 600.0_f64;
        let mut ascent = 800.0_f64;
        let mut descent = -200.0_f64;
        let mut raw_glyphs: Vec<(char, Option<f64>, Option<String>)> = Vec::new();
        let mut seen_unicode: HashSet<char> = HashSet::new();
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
                                if attr.key.as_ref() == "horiz-adv-x" {
                                    let val = attr
                                        .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                                        .map_err(|err| {
                                            Error::new("invalid_font", err.to_string())
                                        })?;
                                    if let Ok(v) = val.trim().parse::<f64>()
                                        && v.is_finite()
                                        && v >= 0.0
                                    {
                                        default_adv = v;
                                    }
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
                            let mut adv: Option<f64> = None;
                            let mut d: Option<String> = None;
                            for attr in e.attributes().flatten() {
                                let key = attr.key.as_ref();
                                let val = attr
                                    .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                                    .map_err(|err| Error::new("invalid_font", err.to_string()))?;
                                match key {
                                    "unicode" => unicode = Some(val.into_owned()),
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
                                let mut chars = u.chars();
                                // Skip multi-codepoint ligatures such as "fi"/"fl" and duplicates.
                                if let Some(ch) = chars.next()
                                    && chars.next().is_none()
                                    && seen_unicode.insert(ch)
                                {
                                    raw_glyphs.push((ch, adv, d));
                                }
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

        let norm_metric = |v: f64, fallback: f32| {
            let m = v * inv_em;
            if m.is_finite() && m.abs() <= MAX_EM_ABS {
                m as f32
            } else {
                fallback
            }
        };
        Ok(Arc::new(Self {
            ascent_em: norm_metric(ascent, 0.8),
            descent_em: norm_metric(descent, -0.2),
            default_adv_em: norm_metric(default_adv, 0.6),
            glyphs,
        }))
    }

    pub(crate) fn glyph(&self, c: char) -> Option<&SvgGlyph> {
        self.glyphs.get(&c)
    }

    pub fn glyph_count(&self) -> usize {
        self.glyphs.len()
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
    fn parses_svg_single_line_font_commands_entities_and_ignores_ligatures() {
        assert!(SingleLineSvgFont::looks_like_svg_font(
            SAMPLE_SVG_FONT.as_bytes()
        ));
        let font = SingleLineSvgFont::parse(SAMPLE_SVG_FONT.as_bytes()).unwrap();
        assert_eq!(font.glyph_count(), 5);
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
}
