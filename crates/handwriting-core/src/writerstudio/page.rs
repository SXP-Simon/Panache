//! Synchronize WriterStudio page presets and ruling guides with Panache's
//! paper dimensions so opened projects show matching lines instead of a
//! fallback 10 × 10 mm grid.
use super::round_mm;
use crate::{PaperPattern, Parameters};
use serde::Serialize;

const PRESETS: &[(&str, f64, f64)] = &[
    ("A0", 841.0, 1189.0),
    ("A1", 594.0, 841.0),
    ("A2", 420.0, 594.0),
    ("A3", 297.0, 420.0),
    ("A4", 210.0, 297.0),
    ("A5", 148.0, 210.0),
    ("A6", 105.0, 148.0),
    ("B0", 1000.0, 1414.0),
    ("B1", 707.0, 1000.0),
    ("B2", 500.0, 707.0),
    ("B3", 353.0, 500.0),
    ("B4", 250.0, 353.0),
    ("B5", 176.0, 250.0),
    ("Letter", 215.9, 279.4),
    ("Legal", 215.9, 355.6),
    ("Tabloid", 279.4, 431.8),
    ("照片 4×6 英寸", 101.6, 152.4),
    ("明信片 100×148", 100.0, 148.0),
    ("正方形 200", 200.0, 200.0),
];

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(super) struct Guide {
    pub style: &'static str,
    pub grid_x: f64,
    pub grid_y: f64,
    pub line_spacing: f64,
    pub double_gap: f64,
    pub top_margin: f64,
    pub bottom_margin: f64,
    pub left_margin: f64,
    pub right_margin: f64,
    pub baseline_offset: f64,
    pub line_width: f64,
    pub color: &'static str,
    pub rotation: u16,
}

impl Guide {
    fn none() -> Self {
        Self {
            style: "none",
            grid_x: 10.0,
            grid_y: 10.0,
            line_spacing: 8.0,
            double_gap: 2.0,
            top_margin: 20.0,
            bottom_margin: 15.0,
            left_margin: 10.0,
            right_margin: 10.0,
            baseline_offset: 0.0,
            line_width: 1.2,
            color: "",
            rotation: 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct PageMeta {
    pub preset_name: Option<&'static str>,
    pub guide: Guide,
    pub is_grid: bool,
    pub pen_palette: Vec<[u8; 3]>,
    pub stroke_range: Option<super::StrokeRangeSummary>,
}

pub(super) fn preset_for(width_mm: f64, height_mm: f64) -> Option<&'static str> {
    const TOL: f64 = 0.15;
    PRESETS.iter().find_map(|&(name, pw, ph)| {
        let same = (width_mm - pw).abs() <= TOL && (height_mm - ph).abs() <= TOL;
        let turned = (width_mm - ph).abs() <= TOL && (height_mm - pw).abs() <= TOL;
        (same || turned).then_some(name)
    })
}

pub(super) fn page_meta(
    params: &Parameters,
    canvas_px: (u32, u32),
    width_mm: f64,
    height_mm: f64,
) -> PageMeta {
    let guide = build_guide(params, canvas_px, width_mm, height_mm);
    let is_grid = guide.style == "lines" && params.paper_pattern == Some(PaperPattern::Grid);
    PageMeta {
        preset_name: preset_for(width_mm, height_mm),
        guide,
        is_grid,
        pen_palette: Vec::new(),
        stroke_range: None,
    }
}

/// WriterStudio page presets within the valid 10..=1000 mm physical dimension range.
pub const PAPER_PRESETS: &[(&str, f64, f64)] = &[
    ("A2", 420.0, 594.0),
    ("A3", 297.0, 420.0),
    ("A4", 210.0, 297.0),
    ("A5", 148.0, 210.0),
    ("A6", 105.0, 148.0),
    ("B2", 500.0, 707.0),
    ("B3", 353.0, 500.0),
    ("B4", 250.0, 353.0),
    ("B5", 176.0, 250.0),
    ("Letter", 215.9, 279.4),
    ("Legal", 215.9, 355.6),
    ("Tabloid", 279.4, 431.8),
    ("4x6", 101.6, 152.4),
    ("Postcard", 100.0, 148.0),
    ("Square200", 200.0, 200.0),
];

pub fn paper_presets() -> &'static [(&'static str, f64, f64)] {
    PAPER_PRESETS
}

/// Resolve a paper preset name case-insensitively. Appending `-landscape` or
/// `_landscape` swaps `(width_mm, height_mm)`.
pub fn resolve_paper_preset(query: &str) -> Option<(&'static str, f64, f64)> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    let (stem, landscape) = if let Some(base) = lower
        .strip_suffix("-landscape")
        .or_else(|| lower.strip_suffix("_landscape"))
    {
        (base, true)
    } else {
        (lower.as_str(), false)
    };
    let canonical = match stem {
        "照片 4×6 英寸" | "4x6in" => "4x6",
        "明信片 100×148" | "100x148" => "postcard",
        "正方形 200" | "200x200" => "square200",
        other => other,
    };
    let &(name, w, h) = PAPER_PRESETS
        .iter()
        .find(|&&(preset, _, _)| preset.eq_ignore_ascii_case(canonical))?;
    if landscape {
        Some((name, h, w))
    } else {
        Some((name, w, h))
    }
}

pub(super) fn blank_meta(width_mm: f64, height_mm: f64) -> PageMeta {
    PageMeta {
        preset_name: preset_for(width_mm, height_mm),
        guide: Guide::none(),
        is_grid: false,
        pen_palette: Vec::new(),
        stroke_range: None,
    }
}

pub(super) fn grid_columns_top_left_mm(width_mm: f64, meta: &PageMeta) -> Vec<f64> {
    let g = &meta.guide;
    if !meta.is_grid
        || g.style != "lines"
        || !width_mm.is_finite()
        || !g.line_spacing.is_finite()
        || g.line_spacing <= 0.0
        || !g.left_margin.is_finite()
        || !g.right_margin.is_finite()
    {
        return Vec::new();
    }
    let max_x = width_mm - g.right_margin + 1e-6;
    let mut cols = Vec::new();
    for k in 0u32..2000 {
        let x = g.left_margin + f64::from(k) * g.line_spacing;
        if x > max_x {
            break;
        }
        cols.push(round_mm(x));
    }
    if cols.len() >= 2 { cols } else { Vec::new() }
}

fn build_guide(p: &Parameters, (w, h): (u32, u32), width_mm: f64, height_mm: f64) -> Guide {
    let ruled = (p.underlined && p.paper_pattern.is_none())
        || p.background_ruled
        || p.paper_pattern.is_some();
    if !ruled || w == 0 || h == 0 || !p.line_spacing.is_finite() || p.line_spacing <= 0. {
        return Guide::none();
    }
    let scale = width_mm / f64::from(w);
    let top_raw = f64::from(p.top_margin);
    let bottom_raw = f64::from(p.bottom_margin);
    let spacing_raw = f64::from(p.line_spacing);
    let limit_y = f64::from(h) - bottom_raw;

    let mut rows: Vec<f64> = Vec::new();
    if p.paper_pattern == Some(PaperPattern::Grid) && top_raw < limit_y {
        rows.push(top_raw);
    }
    for row in 1u32.. {
        let y = top_raw + f64::from(row) * spacing_raw;
        if y >= limit_y {
            break;
        }
        rows.push(y);
        if rows.len() > 2000 {
            return Guide::none();
        }
    }
    let (Some(&first_px), Some(&_last_px)) = (rows.first(), rows.last()) else {
        return Guide::none();
    };
    let k_last = rows.len() - 1;
    let spacing_mm = round_mm(spacing_raw * scale);
    let top_mm = round_mm(first_px.max(0.) * scale);
    let left_mm = round_mm(f64::from(p.left_margin).max(0.) * scale);
    let right_mm = round_mm(f64::from(p.right_margin).max(0.) * scale);
    let y_last = (height_mm - top_mm) - k_last as f64 * spacing_mm;
    let bot_mm = round_mm((y_last - 0.01).max(0.0));

    let in_margin = |v: f64| (0.0..=200.0).contains(&v);
    if !(2.0..=100.0).contains(&spacing_mm)
        || !in_margin(top_mm)
        || !in_margin(bot_mm)
        || !in_margin(left_mm)
        || !in_margin(right_mm)
        || left_mm + right_mm >= width_mm
        || y_last < 0.0
    {
        return Guide::none();
    }

    Guide {
        style: "lines",
        grid_x: 10.0,
        grid_y: 10.0,
        line_spacing: spacing_mm,
        double_gap: 2.0,
        top_margin: top_mm,
        bottom_margin: bot_mm,
        left_margin: left_mm,
        right_margin: right_mm,
        baseline_offset: 0.0,
        line_width: 1.2,
        color: "",
        rotation: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_standard_presets_in_both_orientations() {
        assert_eq!(preset_for(148.0, 210.0), Some("A5"));
        assert_eq!(preset_for(210.0, 148.0), Some("A5"));
        assert_eq!(preset_for(210.0, 297.0), Some("A4"));
        assert_eq!(preset_for(215.9, 279.4), Some("Letter"));
        assert_eq!(preset_for(100.0, 148.0), Some("明信片 100×148"));
        assert_eq!(preset_for(200.0, 200.0), Some("正方形 200"));
        assert_eq!(preset_for(148.0, 200.0), None);
    }

    #[test]
    fn builds_ruled_guide_matching_line_count_and_none_for_blank() {
        let blank = Parameters {
            underlined: false,
            ..Parameters::default()
        };
        assert_eq!(
            page_meta(&blank, (740, 1050), 148.0, 210.0).guide.style,
            "none"
        );

        let ruled = Parameters {
            underlined: true,
            top_margin: 80.0,
            bottom_margin: 60.0,
            left_margin: 82.0,
            right_margin: 60.0,
            line_spacing: 78.0,
            ..Parameters::default()
        };
        let meta = page_meta(&ruled, (740, 1050), 148.0, 210.0);
        assert_eq!(meta.preset_name, Some("A5"));
        let g = meta.guide;
        assert_eq!(g.style, "lines");
        assert_eq!(g.line_spacing, 15.6);
        assert_eq!(g.top_margin, 31.6);
        assert_eq!(g.left_margin, 16.4);
        assert_eq!(g.right_margin, 12.0);
        assert_eq!(g.bottom_margin, 22.39);
        let y_head = 210.0 - g.top_margin;
        let drawn = (0..20)
            .take_while(|&k| y_head - k as f64 * g.line_spacing >= g.bottom_margin - 1e-6)
            .count();
        assert_eq!(drawn, 11);

        let grid = Parameters {
            paper_pattern: Some(PaperPattern::Grid),
            ..ruled
        };
        let gm = page_meta(&grid, (740, 1050), 148.0, 210.0).guide;
        assert_eq!(gm.style, "lines");
        assert_eq!(gm.top_margin, 16.0);
    }
}
