//! Experimental, offline WriterStudio v1 projects from a transparent ink plane.
//! Centre lines approximate the final page. They do not recover font stroke order.
use crate::{Cancellation, Error, Result};
use image::RgbaImage;
use serde::Serialize;
use std::io::Write;

mod calibration;
pub use calibration::{CalibrationSpec, calibration_project};
mod document;
pub use document::{
    Book, Mode, Options, StrokeRange, StrokeRangeSummary, calibration_book, generate,
};
mod dxf;
pub use dxf::DxfConfig;
mod gcode;
pub use gcode::{
    GcodeConfig, GcodeMode, GcodeOrigin, GcodeProgress, MultiPenMode, PenLift, PlotterFormat,
    ServoDialect, TwoPointAlign,
};
mod hpgl;
pub use hpgl::HpglConfig;
mod junction;
mod page;
pub use page::{paper_presets, resolve_paper_preset};
mod plotter_json;
mod route;
mod svg;
pub use svg::SvgGrouping;
mod weight;
pub use weight::{Compensation, Pen};

const MAX_POINTS: usize = 500_000;
const MAX_STROKES: usize = 25_000;

fn over_limit(message: &str) -> Error {
    Error::new("writerstudio_limit", message)
}

fn invalid(message: &str) -> Error {
    Error::new("writerstudio", message)
}

// Kept on the stroke while route optimization reorders it. WriterStudio's
// geometry schema stays unchanged, and Panache can colour the final route.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Kind {
    Centerline,
    Extra,
    Native,
}

impl Kind {
    fn code(self) -> char {
        match self {
            Self::Centerline => 'C',
            Self::Extra => 'E',
            Self::Native => 'N',
        }
    }
}

#[derive(Clone, Serialize)]
struct Stroke {
    #[serde(skip)]
    kind: Kind,
    #[serde(skip)]
    pressure: Vec<u8>,
    #[serde(skip)]
    color: [u8; 3],
    #[serde(skip)]
    is_dot_dab: bool,
    pts: Vec<[f64; 2]>,
    closed: bool,
    /// 可选的逐点笔宽（毫米），仅在 `Compensation::Pressure` 模式下输出，
    /// 供 WriterStudio 开启步进 Z 轴「动态笔压」时按粗细联动下压。
    #[serde(skip_serializing_if = "Option::is_none")]
    widths: Option<Vec<f64>>,
}

pub struct Project {
    pub width_mm: f64,
    pub height_mm: f64,
    strokes: Vec<Stroke>,
    blocks: Vec<usize>,
    page_meta: Option<page::PageMeta>,
}

impl Project {
    pub fn stroke_count(&self) -> usize {
        self.strokes.len()
    }

    pub fn object_count(&self) -> usize {
        self.blocks.len().max(usize::from(!self.strokes.is_empty()))
    }

    pub fn centerline_strokes(&self) -> usize {
        self.strokes
            .iter()
            .filter(|s| s.kind == Kind::Centerline)
            .count()
    }

    /// Additional pen-down paths, before any WriterStudio optimization.
    pub fn extra_strokes(&self) -> usize {
        self.strokes
            .iter()
            .filter(|s| s.kind == Kind::Extra)
            .count()
    }

    pub fn native_strokes(&self) -> usize {
        self.strokes
            .iter()
            .filter(|s| s.kind == Kind::Native)
            .count()
    }

    pub fn preset_name(&self) -> Option<&'static str> {
        self.page_meta.as_ref().and_then(|meta| meta.preset_name)
    }

    /// Distinct pen colors in first-appearance order as `(1-based index, "#rrggbb", strokes)`.
    pub fn pens(&self) -> Vec<(usize, String, usize)> {
        let mut out: Vec<([u8; 3], usize)> = Vec::new();
        for s in &self.strokes {
            if let Some((_, count)) = out.iter_mut().find(|(c, _)| *c == s.color) {
                *count += 1;
            } else {
                out.push((s.color, 1));
            }
        }
        out.into_iter()
            .enumerate()
            .map(|(i, ([r, g, b], count))| (i + 1, format!("#{r:02x}{g:02x}{b:02x}"), count))
            .collect()
    }

    /// Expand pinpoint open dot strokes into a subtle tilted 405-degree micro-orbit
    /// starting at 11 o'clock so gel/rollerball pens roll ink reliably in every format.
    pub(super) fn expand_dot_dabs(&mut self, pen_mm: f64, scale_mm: f64) -> Result<()> {
        let max_len = (0.45 * pen_mm).max(1.45 * scale_mm).clamp(0.06, 0.32);
        let rx = (0.20 * pen_mm).clamp(0.035, 0.16);
        let ry = (0.16 * pen_mm).clamp(0.03, 0.13);
        let tilt = 28.0_f64.to_radians();
        let (cos_t, sin_t) = (tilt.cos(), tilt.sin());
        let start_ang = 120.0_f64.to_radians();
        let sweep = 405.0_f64.to_radians();
        const STEPS: usize = 6;

        let ext_x = (rx * cos_t).hypot(ry * sin_t);
        let ext_y = (rx * sin_t).hypot(ry * cos_t);
        let x_lo = (ext_x + 0.001).min(self.width_mm * 0.5);
        let x_hi = (self.width_mm - ext_x - 0.001).max(x_lo);
        let y_lo = (ext_y + 0.001).min(self.height_mm * 0.5);
        let y_hi = (self.height_mm - ext_y - 0.001).max(y_lo);
        let mut total_points = 0usize;

        for stroke in &mut self.strokes {
            if !stroke.closed && stroke.kind != Kind::Extra && !stroke.pts.is_empty() {
                let len: f64 = stroke
                    .pts
                    .windows(2)
                    .map(|p| (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1]))
                    .sum();
                let (mut min_x, mut max_x) = (stroke.pts[0][0], stroke.pts[0][0]);
                let (mut min_y, mut max_y) = (stroke.pts[0][1], stroke.pts[0][1]);
                for &[x, y] in &stroke.pts[1..] {
                    min_x = min_x.min(x);
                    max_x = max_x.max(x);
                    min_y = min_y.min(y);
                    max_y = max_y.max(y);
                }
                let diag = (max_x - min_x).hypot(max_y - min_y);
                if len.is_finite() && len <= max_len && diag <= max_len {
                    let cx = ((min_x + max_x) * 0.5).clamp(x_lo, x_hi);
                    let cy = ((min_y + max_y) * 0.5).clamp(y_lo, y_hi);
                    let mut pts = Vec::with_capacity(STEPS + 1);
                    let bound_x = (self.width_mm - 0.001).max(0.001);
                    let bound_y = (self.height_mm - 0.001).max(0.001);
                    for k in 0..=STEPS {
                        let theta = start_ang + sweep * (k as f64 / STEPS as f64);
                        let lx = rx * theta.cos();
                        let ly = ry * theta.sin();
                        let px = (cx + lx * cos_t - ly * sin_t).clamp(0.001, bound_x);
                        let py = (cy + lx * sin_t + ly * cos_t).clamp(0.001, bound_y);
                        pts.push([round_mm(px), round_mm(py)]);
                    }
                    pts.dedup();
                    stroke.pts = pts;
                    stroke.pressure = vec![228; stroke.pts.len()];
                    if let Some(ws) = &mut stroke.widths {
                        // 使用中位数作为展开后微椭圆的统一笔宽，确保与原始笔画方向无关。
                        let mut valid: Vec<f64> = ws
                            .iter()
                            .copied()
                            .filter(|v| v.is_finite() && *v > 0.0)
                            .collect();
                        let w = if valid.is_empty() {
                            round_mm(pen_mm.clamp(0.05, 10.0))
                        } else {
                            valid.sort_by(f64::total_cmp);
                            let mid = valid.len() / 2;
                            let med = if !valid.len().is_multiple_of(2) {
                                valid[mid]
                            } else {
                                0.5 * (valid[mid - 1] + valid[mid])
                            };
                            round_mm(med.clamp(0.05, 10.0))
                        };
                        *ws = vec![w; stroke.pts.len()];
                    }
                    stroke.is_dot_dab = true;
                }
            }
            total_points = total_points.saturating_add(stroke.pts.len());
            if total_points > MAX_POINTS {
                return Err(over_limit("单页笔路过多，请减小文稿或关闭滚珠润墨点画"));
            }
        }
        Ok(())
    }

    pub fn travel_mm(&self) -> f64 {
        self.strokes
            .iter()
            .flat_map(|s| s.pts.windows(2))
            .map(|p| (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1]))
            .sum()
    }

    /// Pen-up travel distance between consecutive strokes, before optimizer reordering.
    pub fn air_travel_mm(&self) -> f64 {
        self.strokes
            .windows(2)
            .filter_map(|pair| {
                let a = pair[0].pts.last()?;
                let b = pair[1].pts.first()?;
                Some((b[0] - a[0]).hypot(b[1] - a[1]))
            })
            .sum()
    }

    /// Tight ink bounding box `[min_x, min_y, max_x, max_y]` in bottom-left mm coordinates.
    pub fn ink_bbox_bottom_left_mm(&self) -> Option<[f64; 4]> {
        let (mut min_x, mut min_y, mut max_x, mut max_y) = (
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        );
        for &[x, y] in self.strokes.iter().flat_map(|s| &s.pts) {
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
        min_x.is_finite().then_some([
            round_mm(min_x),
            round_mm(min_y),
            round_mm(max_x),
            round_mm(max_y),
        ])
    }

    /// Tight ink bounding box `[min_x, min_y, max_x, max_y]` in top-left mm coordinates.
    pub fn ink_bbox_top_left_mm(&self) -> Option<[f64; 4]> {
        let [min_x, min_y_bl, max_x, max_y_bl] = self.ink_bbox_bottom_left_mm()?;
        Some([
            min_x,
            round_mm(self.height_mm - max_y_bl),
            max_x,
            round_mm(self.height_mm - min_y_bl),
        ])
    }

    /// Summary of an applied 1-based stroke-range slice, if this page was sliced for resume.
    pub fn stroke_range(&self) -> Option<StrokeRangeSummary> {
        self.page_meta.as_ref().and_then(|meta| meta.stroke_range)
    }

    /// Ruled sheet guide `(first_line_y_mm, line_spacing_mm, line_count)` in top-left mm coordinates.
    pub fn ruling_guide_top_left_mm(&self) -> Option<(f64, f64, usize)> {
        let g = &self.page_meta.as_ref()?.guide;
        if g.style != "lines"
            || !self.width_mm.is_finite()
            || !self.height_mm.is_finite()
            || !g.line_spacing.is_finite()
            || g.line_spacing <= 0.0
            || !g.top_margin.is_finite()
            || !g.bottom_margin.is_finite()
            || !g.left_margin.is_finite()
            || !g.right_margin.is_finite()
            || self.width_mm - g.right_margin <= g.left_margin
        {
            return None;
        }
        let max_y = self.height_mm - g.bottom_margin + 1e-6;
        let mut count = 0usize;
        for k in 0u32..2000 {
            let y = g.top_margin + f64::from(k) * g.line_spacing;
            if y > max_y {
                break;
            }
            count += 1;
        }
        (count > 0).then_some((round_mm(g.top_margin), round_mm(g.line_spacing), count))
    }

    /// Vertical squared-grid column X positions in top-left mm coordinates.
    /// Returns an empty vector for non-grid sheets or when fewer than 2 rows/columns fit.
    pub fn grid_columns_top_left_mm(&self) -> Vec<f64> {
        let Some(meta) = &self.page_meta else {
            return Vec::new();
        };
        if self
            .ruling_guide_top_left_mm()
            .is_none_or(|(_, _, n)| n < 2)
        {
            return Vec::new();
        }
        page::grid_columns_top_left_mm(self.width_mm, meta)
    }

    /// Compute effective `[pen_down_mm, air_travel_mm]` matching G-code emission
    /// (zero pen-down for framing, merged travel for `merge_gap_mm`, etc.).
    pub fn effective_travel_mm(&self, config: &GcodeConfig) -> [f64; 2] {
        gcode::effective_travel_mm(self, config)
    }

    /// Estimate total plotting duration in seconds under a trapezoidal velocity profile.
    pub fn estimate_duration_seconds(&self, config: &GcodeConfig) -> f64 {
        gcode::estimate_duration_seconds(self, config)
    }

    /// Write geometry only. No local file references, serial settings or device commands.
    pub fn write(&self, writer: impl Write) -> serde_json::Result<()> {
        document::single(self, writer)
    }

    /// Export geometry as a 1:1 physical-millimetre single-line SVG (`SvgGrouping::Blocks`).
    pub fn write_svg(&self, pen_mm: f64, writer: impl Write) -> Result<()> {
        self.write_svg_with_grouping(pen_mm, SvgGrouping::Blocks, writer)
    }

    /// Export geometry as a 1:1 physical-millimetre single-line SVG grouped by block,
    /// ink color, stroke kind, AxiDraw Layer Control (`%0-guide` + `!pause-pen-*`),
    /// or AxiDraw-safe diagnostic `Preview` (`%0-travel` + `%0-direction`).
    pub fn write_svg_with_grouping(
        &self,
        pen_mm: f64,
        grouping: SvgGrouping,
        writer: impl Write,
    ) -> Result<()> {
        Pen {
            diameter_mm: pen_mm,
            ..Pen::default()
        }
        .validate()?;
        svg::write_svg_with_grouping(self, pen_mm, grouping, writer)
            .map_err(|e| Error::new("storage_failed", e.to_string()))
    }

    /// Export open `panache-plotter` v1 trajectory JSON with top-left mm coordinates and sampled pressure.
    pub fn write_plotter_json(&self, pen_mm: f64, writer: impl Write) -> Result<()> {
        self.write_plotter_json_with_max_segment(pen_mm, None, writer)
    }

    /// Export open `panache-plotter` v1 trajectory JSON with optional uniform arc-length subdivision.
    pub fn write_plotter_json_with_max_segment(
        &self,
        pen_mm: f64,
        max_segment_mm: Option<f64>,
        writer: impl Write,
    ) -> Result<()> {
        Pen {
            diameter_mm: pen_mm,
            ..Pen::default()
        }
        .validate()?;
        plotter_json::validate_max_segment(max_segment_mm)?;
        plotter_json::write_single(self, pen_mm, max_segment_mm, writer)
    }

    /// Export offline deterministic GRBL/Marlin G-code for Z-axis or servo lift.
    pub fn write_gcode(&self, pen_mm: f64, config: &GcodeConfig, writer: impl Write) -> Result<()> {
        Pen {
            diameter_mm: pen_mm,
            ..Pen::default()
        }
        .validate()?;
        config.validate()?;
        gcode::check_bounds(self, config)?;
        gcode::write_gcode(self, pen_mm, config, writer)
            .map_err(|e| Error::new("storage_failed", e.to_string()))
    }

    /// Export offline deterministic classic HP-GL (40 integer units/mm).
    pub fn write_hpgl(&self, config: &HpglConfig, writer: impl Write) -> Result<()> {
        config.validate()?;
        hpgl::check_bounds(self, config)?;
        hpgl::write_hpgl(self, config, writer)
            .map_err(|e| Error::new("storage_failed", e.to_string()))
    }

    /// Export offline deterministic AutoCAD DXF R12 (`AC1009`, 1:1 mm).
    pub fn write_dxf(&self, config: &DxfConfig, writer: impl Write) -> Result<()> {
        config.validate()?;
        dxf::check_bounds(self, config)?;
        dxf::write_dxf(self, config, writer, &Cancellation::default())
    }
}

fn round_mm(value: f64) -> f64 {
    (value * 10000.).round() / 10000.
}

/// Fit the *whole canvas* to width_mm, retaining its margins and aspect ratio.
pub fn trace(ink: &RgbaImage, width_mm: f64, cancel: &Cancellation) -> Result<Project> {
    trace_with_pen(ink, width_mm, Pen::default(), cancel)
}

pub fn trace_with_pen(
    ink: &RgbaImage,
    width_mm: f64,
    pen: Pen,
    cancel: &Cancellation,
) -> Result<Project> {
    trace_page(
        ink,
        width_mm,
        pen,
        Default::default(),
        255,
        255,
        None,
        &[],
        cancel,
    )
}

// WriterStudio's default G-code formats machine coordinates to three
// decimals, after flipping Y. Formatting also handles half-way IEEE values
// that multiplying by 1000 and rounding would treat differently.
fn collapses(pts: &[[f64; 2]], height_mm: f64) -> bool {
    let [x, y] = pts[0];
    pts[1..].iter().all(|&[u, v]| {
        (x - u).abs().max((y - v).abs()) <= 0.0011
            && format!("{x:.3}") == format!("{u:.3}")
            && format!("{:.3}", height_mm - y) == format!("{:.3}", height_mm - v)
    })
}

// Native pen strokes never enter the skeleton mask. This keeps printed labels
// independent even when they touch the grid. Width passes apply to residual ink.
#[allow(clippy::too_many_arguments)]
fn trace_page(
    ink: &RgbaImage,
    width_mm: f64,
    pen: Pen,
    native: crate::render::plotter::Lines,
    trace_peak: u8,
    faint_peak: u8,
    block_gap_mm: Option<f64>,
    known_pens: &[[u8; 3]],
    cancel: &Cancellation,
) -> Result<Project> {
    cancel.check()?;
    pen.validate()?;
    let (w, h) = (ink.width() as usize, ink.height() as usize);
    if w == 0 || h == 0 || w.max(h) > 12000 || w * h > 20_000_000 {
        return Err(over_limit("单页最多 2000 万像素，长边最多 12000 像素"));
    }
    let scale = width_mm / w as f64;
    let height_mm = round_mm(h as f64 * scale);
    if !(10.0..=1000.).contains(&width_mm) || !(10.0..=1000.).contains(&height_mm) {
        return Err(Error::new(
            "writerstudio_size",
            "请按整页提供实际纸宽，宽和高均需在 10 到 1000 毫米之间",
        ));
    }
    let mut project = Project {
        width_mm,
        height_mm,
        strokes: vec![],
        blocks: vec![],
        page_meta: None,
    };
    if (native.strokes.is_empty() && native.dots.is_empty()) || ink.pixels().any(|p| p[3] > 0) {
        let mut grid = Grid::new(ink, trace_peak, faint_peak, cancel)?;
        grid.thin(cancel)?;
        grid.paths(ink, scale, &mut project, cancel)?;
        drop(grid);
        let max_spur_mm = (pen.diameter_mm * 0.85)
            .max(1.05 * scale)
            .min(0.45_f64.max(1.05 * scale));
        project.prune_spurs(max_spur_mm);
        project.reconnect_collinear_crossings(ink, scale, pen.diameter_mm, cancel)?;
        project.canonicalize_kai_frames(cancel)?;
        project.compensate(ink, pen, cancel)?;
    }
    let mut points: usize = project.strokes.iter().map(|s| s.pts.len()).sum();
    // A dot is a centre and two points on its rim. Keep the whole basis
    // until fill() has computed its radius and how many rings it needs.
    let to_mm = |(x, y): (f32, f32)| {
        [
            (f64::from(x) + 0.5) * scale,
            height_mm - (f64::from(y) + 0.5) * scale,
        ]
    };
    for (idx, path) in native.strokes.into_iter().enumerate() {
        cancel.check()?;
        let Some(&(x, y)) = path.first() else {
            continue;
        };
        let mut pts: Vec<_> = path.into_iter().map(|p| to_mm(p).map(round_mm)).collect();
        pts.dedup();
        if collapses(&pts, height_mm) {
            // Capture verified the source pixel. Its half-width is >1.11 µm,
            // so two adjacent whole microns fit strictly inside it, including
            // on the first and last rows and columns of the sheet.
            let [x, y] = to_mm((x.round(), y.round())).map(round_mm);
            let left = (x * 1000.).floor();
            pts = vec![[left / 1000., y], [(left + 1.) / 1000., y]];
        }
        points += pts.len();
        if points > MAX_POINTS || project.strokes.len() >= MAX_STROKES {
            return Err(over_limit("单页笔路过多，请减小文稿或改用中心线模式"));
        }
        let color = native.stroke_colors.get(idx).copied().unwrap_or([0, 0, 0]);
        project.strokes.push(Stroke {
            pts,
            closed: false,
            kind: Kind::Native,
            pressure: Vec::new(),
            is_dot_dab: false,
            color,
            widths: None,
        });
    }
    for (idx, dot) in native.dots.into_iter().enumerate() {
        cancel.check()?;
        if project.strokes.len() >= MAX_STROKES {
            return Err(over_limit("单页笔路过多，请减小文稿或改用中心线模式"));
        }
        let color = native.dot_colors.get(idx).copied().unwrap_or([0, 0, 0]);
        let stroke = junction::fill(
            dot.map(to_mm),
            pen.diameter_mm,
            MAX_POINTS - points,
            color,
            cancel,
        )?;
        points += stroke.pts.len();
        project.strokes.push(stroke);
    }
    coalesce_pen_colors(&mut project.strokes, known_pens);
    project.arrange_with_blocks(block_gap_mm, cancel)?;
    sample_pressures(ink, scale, &mut project, pen.diameter_mm);
    Ok(project)
}

fn sample_pressures(ink: &RgbaImage, scale: f64, project: &mut Project, pen_mm: f64) {
    let peak = ink.pixels().map(|p| p[3]).max().unwrap_or(255).max(1) as f64;
    let pen_mm = pen_mm.max(0.1);
    let height = project.height_mm;
    let mask_alpha = |x_mm: f64, y_mm: f64| -> f64 {
        let px = x_mm / scale - 0.5;
        let py = (height - y_mm) / scale - 0.5;
        let (ix, iy) = (px.round() as i32, py.round() as i32);
        if ix >= 0 && iy >= 0 && ix < ink.width() as i32 && iy < ink.height() as i32 {
            f64::from(ink[(ix as u32, iy as u32)][3]) / peak
        } else {
            0.0
        }
    };
    let step_mm = (scale * 0.5).max(0.05);
    for stroke in &mut project.strokes {
        let n = stroke.pts.len();
        if n == 0 {
            continue;
        }
        if stroke.kind == Kind::Native {
            stroke.pressure = native_stroke_pressure(&stroke.pts, stroke.closed);
            continue;
        }
        let mut raw = Vec::with_capacity(n);
        for i in 0..n {
            let cur = stroke.pts[i];
            let prev = stroke.pts[i.saturating_sub(1)];
            let next = stroke.pts[(i + 1).min(n - 1)];
            let (tx, ty) = (next[0] - prev[0], next[1] - prev[1]);
            let tlen = tx.hypot(ty);
            let a_here = mask_alpha(cur[0], cur[1]);
            let width_mm = if tlen > 1e-6 {
                let (nx, ny) = (-ty / tlen, tx / tlen);
                let mut span = a_here * step_mm;
                for sign in [-1.0_f64, 1.0] {
                    for k in 1..=24 {
                        let d = k as f64 * step_mm;
                        let a = mask_alpha(cur[0] + nx * d * sign, cur[1] + ny * d * sign);
                        if a < 0.15 {
                            break;
                        }
                        span += a * step_mm;
                    }
                }
                span
            } else {
                pen_mm * 0.85
            };
            let width_ratio = (width_mm / pen_mm).clamp(0.35, 1.45);
            let p = (0.35 + 0.30 * a_here + 0.35 * (width_ratio / 1.45)).clamp(0.25, 1.0);
            raw.push(p);
        }
        let mut smooth = Vec::with_capacity(n);
        for i in 0..n {
            let v = if i == 0 || i + 1 == n {
                raw[i]
            } else {
                0.25 * raw[i - 1] + 0.50 * raw[i] + 0.25 * raw[i + 1]
            };
            smooth.push((v * 255.0).round().clamp(64.0, 255.0) as u8);
        }
        stroke.pressure = smooth;
    }
}

// One transparent pixel around the sheet makes all eight neighbours addressable.
struct Grid {
    stride: usize,
    pixels: Vec<u8>,
    active: Vec<usize>,
    steps: [isize; 8],
}

impl Grid {
    fn new(ink: &RgbaImage, trace_peak: u8, faint_peak: u8, cancel: &Cancellation) -> Result<Self> {
        let stride = ink.width() as usize + 2;
        let s = stride as isize;
        let peak = ink.pixels().map(|p| p[3]).max().unwrap_or(0);
        if peak == 0 {
            return Err(Error::new("writerstudio_blank", "本页没有可书写的墨迹"));
        }
        // Erosion leaves a lighter copy of thin branches next to dark joins.
        // A pale pen beside a dark picture uses local recovery instead.
        // Neither tracing cutoff is used to probe the width of a stroke.
        let threshold = peak.min(trace_peak).div_ceil(3).max(1);
        let lower = faint_peak.div_ceil(3).max(1).min(threshold);
        let mut grid = Self {
            stride,
            pixels: vec![0; stride * (ink.height() as usize + 2)],
            active: Vec::new(),
            steps: [-s, 1 - s, 1, 1 + s, s, s - 1, -1, -s - 1],
        };
        let adaptive = lower < threshold;
        for (y, row) in ink.rows().enumerate() {
            cancel.check()?;
            for (x, pixel) in row.enumerate() {
                if pixel[3] >= lower {
                    let i = (y + 1) * stride + x + 1;
                    grid.pixels[i] = u8::from(pixel[3] >= threshold);
                    if adaptive {
                        grid.pixels[i] |= Self::PENDING;
                    } else {
                        grid.visit(i)?;
                    }
                }
            }
        }
        if adaptive {
            grid.recover_faint(cancel)?;
        }
        if grid.active.len() * 2 >= ink.width() as usize * ink.height() as usize {
            return Err(invalid("请使用透明背景的墨迹图，不要传入整张底纸"));
        }
        Ok(grid)
    }

    fn visit(&mut self, i: usize) -> Result<()> {
        if self.active.len() >= 2_000_000 {
            return Err(invalid("墨迹过密，请使用透明背景的单页文字稿"));
        }
        self.active.push(i);
        Ok(())
    }

    // Bit zero marks normal coverage. Bit one means the candidate has not
    // yet been visited. The transparent border never has either bit set.
    const PENDING: u8 = 2;

    fn recover_faint(&mut self, cancel: &Cancellation) -> Result<()> {
        // Reuse the bounded work list for each 8-connected component.
        for seed in 0..self.pixels.len() {
            if seed.is_multiple_of(16384) {
                cancel.check()?;
            }
            if self.pixels[seed] & Self::PENDING == 0 {
                continue;
            }
            self.pixels[seed] &= !Self::PENDING;
            self.visit(seed)?;
            let mut strong = 0;
            let mut faint_interior = false;
            let mut head = 0usize;
            while head < self.active.len() {
                if head.is_multiple_of(16384) {
                    cancel.check()?;
                }
                let i = self.active[head];
                head += 1;
                strong += usize::from(self.pixels[i]);
                let mut touches_strong = self.pixels[i] != 0;
                for offset in self.steps {
                    let j = i.wrapping_add_signed(offset);
                    touches_strong |= self.pixels[j] & 1 != 0;
                    if self.pixels[j] & Self::PENDING != 0 {
                        self.pixels[j] &= !Self::PENDING;
                        self.visit(j)?;
                    }
                }
                faint_interior |= !touches_strong;
            }
            // A normal anti-aliased edge touches a strong pixel. Rescue
            // substantial loss (over a third) only when it reaches beyond
            // that one-pixel fringe. Never bridge a truly empty gap.
            if faint_interior && strong * 3 < self.active.len() * 2 {
                for &i in &self.active {
                    self.pixels[i] = 1;
                }
            }
            self.active.clear();
        }
        // Traversal must retain the same row order as ordinary tracing.
        for i in 0..self.pixels.len() {
            if i.is_multiple_of(16384) {
                cancel.check()?;
            }
            if self.pixels[i] != 0 {
                self.visit(i)?;
            }
        }
        Ok(())
    }

    fn neighbors(&self, index: usize) -> [bool; 8] {
        self.steps
            .map(|offset| self.pixels[index.wrapping_add_signed(offset)] != 0)
    }

    // Guo–Hall parallel thinning. Erase only after each sub-iteration so that
    // a one-pixel diagonal, a dot or a closed counter survives the scan.
    fn thin(&mut self, cancel: &Cancellation) -> Result<()> {
        let mut erase = Vec::new();
        for _ in 0..64 {
            let before = self.active.len();
            for odd in [false, true] {
                for (n, &i) in self.active.iter().enumerate() {
                    if n % 16384 == 0 {
                        cancel.check()?;
                    }
                    let [a, b, c, d, e, f, g, h] = self.neighbors(i);
                    let transitions = [
                        !a && (b || c),
                        !c && (d || e),
                        !e && (f || g),
                        !g && (h || a),
                    ];
                    if transitions.into_iter().filter(|x| *x).count() != 1 {
                        continue;
                    }
                    let pairs = |p: [bool; 4]| p.into_iter().filter(|x| *x).count();
                    let degree = pairs([h || a, b || c, d || e, f || g]).min(pairs([
                        a || b,
                        c || d,
                        e || f,
                        g || h,
                    ]));
                    let protected = if odd {
                        (a || b || !d) && c
                    } else {
                        (e || f || !h) && g
                    };
                    if (2..=3).contains(&degree) && !protected {
                        erase.push(i);
                    }
                }
                for i in erase.drain(..) {
                    self.pixels[i] = 0;
                }
                self.active.retain(|i| self.pixels[*i] != 0);
            }
            if before == self.active.len() {
                return Ok(());
            }
        }
        Err(invalid("墨块过厚，无法可靠提取单线"))
    }

    fn paths(
        &self,
        ink: &RgbaImage,
        scale: f64,
        project: &mut Project,
        cancel: &Cancellation,
    ) -> Result<()> {
        let mut edges = vec![0u8; self.pixels.len()];
        let mut junction = vec![false; self.pixels.len()];
        for &i in &self.active {
            let n = self.neighbors(i);
            for d in 0..8 {
                // A diagonal shortcut across a right angle would add a spurious loop.
                if n[d] && (d % 2 == 0 || !(n[(d + 7) % 8] || n[(d + 1) % 8])) {
                    edges[i] |= 1 << d;
                }
            }
            junction[i] = edges[i].count_ones() > 2;
        }
        let init_edges = edges.clone();
        let xy = |i: usize| {
            [
                (i % self.stride) as f64 - 0.5,
                (i / self.stride) as f64 - 0.5,
            ]
        };
        let paper =
            |[x, y]: [f64; 2]| [round_mm(x * scale), round_mm(project.height_mm - y * scale)];
        let mut points = 0;
        let mut push_stroke = |pts: Vec<[f64; 2]>| -> Result<()> {
            if pts.len() < 2 {
                return Ok(());
            }
            points += pts.len();
            if points > MAX_POINTS || project.strokes.len() >= MAX_STROKES {
                return Err(over_limit("单页笔路过多，请减小稿件或分开导出"));
            }
            let color = sample_stroke_color(ink, &pts, scale, project.height_mm);
            project.strokes.push(Stroke {
                pts,
                closed: false,
                kind: Kind::Centerline,
                pressure: Vec::new(),
                is_dot_dab: false,
                color,
                widths: None,
            });
            Ok(())
        };
        let mut trace_one = |start: usize, dot: bool, edges: &mut [u8]| -> Result<Vec<usize>> {
            let mut line = vec![start];
            let mut i = start;
            let mut direction: usize = 0;
            while edges[i] != 0 {
                // Choose a natural forward/downward heading on the very first step
                // instead of biasing every remaining loop wall upward (direction = 0).
                let d = if line.len() == 1 {
                    [2, 3, 4, 1, 5, 6, 7, 0]
                        .into_iter()
                        .find(|&d| edges[i] & (1 << d) != 0)
                        .unwrap()
                } else if line.len() >= 2 && junction[i] {
                    // Continue as straight as possible through a crossing. Use pre-trace
                    // `init_edges` so previously consumed arms never hide a T-junction,
                    // ignore 1-2 px corner spurs, and refuse sudden upward hijacks.
                    let near = line[line.len().saturating_sub(5)];
                    let far = line[line.len().saturating_sub(12)];
                    let [nx, ny] = xy(near);
                    let [fx, fy] = xy(far);
                    let [ix, iy] = xy(i);
                    let near_v = [ix - nx, iy - ny];
                    let pre_v = [nx - fx, ny - fy];
                    let in_vec = if pre_v[0] * near_v[0] + pre_v[1] * near_v[1] > 0.0 {
                        [ix - fx, iy - fy]
                    } else {
                        near_v
                    };
                    let in_len = in_vec[0].hypot(in_vec[1]);
                    let back_dir = (direction + 4) % 8;
                    let is_real_junction = (0..8usize)
                        .filter(|&d| {
                            init_edges[i] & (1 << d) != 0
                                && branch_reaches(&init_edges, &self.steps, i, d, 3)
                        })
                        .count()
                        >= 3;
                    let is_upward_hijack = |cand: usize| -> bool {
                        if !is_real_junction || line.len() < 4 || in_len <= 1e-6 {
                            return false;
                        }
                        let ov = upward_check_vector(
                            edges,
                            &self.steps,
                            &junction,
                            self.stride,
                            i,
                            cand,
                            12,
                            in_vec,
                        );
                        let out_len = ov[0].hypot(ov[1]);
                        if out_len <= 1e-6 {
                            return false;
                        }
                        let cos = (in_vec[0] * ov[0] + in_vec[1] * ov[1]) / (in_len * out_len);
                        let in_dy = in_vec[1] / in_len;
                        let out_dy = ov[1] / out_len;
                        in_dy >= -0.45
                            && out_dy <= -0.48
                            && ov[1] <= -1.8
                            && (out_dy - in_dy) <= -0.38
                            && cos < 0.85
                    };
                    let has_live_through_pair = || -> bool {
                        (0..8usize).any(|d1| {
                            edges[i] & (1 << d1) != 0
                                && ((d1 + 1)..8usize).any(|d2| {
                                    edges[i] & (1 << d2) != 0
                                        && (3..=5).contains(&(d2 - d1))
                                        && branch_reaches(edges, &self.steps, i, d1, 3)
                                        && branch_reaches(edges, &self.steps, i, d2, 3)
                                })
                        })
                    };
                    let has_init_shelf_pair = || -> bool {
                        if !is_real_junction {
                            return false;
                        }
                        let neck_free_arm_vec = |d: usize| -> [f64; 2] {
                            let mut cur = i.wrapping_add_signed(self.steps[d]);
                            let mut dir = d;
                            let mut p2 = xy(cur);
                            for step in 1..8usize {
                                if step == 2 {
                                    p2 = xy(cur);
                                }
                                if junction[cur] {
                                    break;
                                }
                                let back = (dir + 4) % 8;
                                let Some(nd) = [0, 1, 7, 2, 6, 3, 5]
                                    .into_iter()
                                    .map(|k| (dir + k) % 8)
                                    .find(|&cand| {
                                        cand != back && init_edges[cur] & (1 << cand) != 0
                                    })
                                else {
                                    break;
                                };
                                cur = cur.wrapping_add_signed(self.steps[nd]);
                                dir = nd;
                            }
                            let p8 = xy(cur);
                            [p8[0] - p2[0], p8[1] - p2[1]]
                        };
                        (0..8usize).any(|d1| {
                            d1 != back_dir
                                && init_edges[i] & (1 << d1) != 0
                                && branch_reaches(&init_edges, &self.steps, i, d1, 8)
                                && ((d1 + 1)..8usize).any(|d2| {
                                    d2 != back_dir
                                        && init_edges[i] & (1 << d2) != 0
                                        && branch_reaches(&init_edges, &self.steps, i, d2, 8)
                                        && {
                                            let v1 = neck_free_arm_vec(d1);
                                            let v2 = neck_free_arm_vec(d2);
                                            let l1 = v1[0].hypot(v1[1]);
                                            let l2 = v2[0].hypot(v2[1]);
                                            l1 > 2.5
                                                && l2 > 2.5
                                                && (v1[0] * v2[0] + v1[1] * v2[1]) / (l1 * l2)
                                                    <= -0.90
                                        }
                                })
                        })
                    };
                    let is_hengpie_turn = |ov: [f64; 2]| -> bool {
                        in_len > 1e-6
                            && in_vec[0] >= 0.80 * in_len
                            && in_vec[1].abs() <= 0.35 * in_len
                            && ov[0] < 0.0
                            && ov[1] > 0.0
                    };
                    let closes_box_loop = |cand: usize, ov: [f64; 2], out_len: f64| -> bool {
                        if line.len() < 8 || out_len <= 1e-6 {
                            return false;
                        }
                        let [sx, sy] = xy(line[0]);
                        if sy >= iy - 4.0 {
                            return false;
                        }
                        let to_start = [sx - ix, sy - iy];
                        let to_start_len = to_start[0].hypot(to_start[1]);
                        if to_start_len <= 1e-6
                            || (ov[0] * to_start[0] + ov[1] * to_start[1])
                                / (out_len * to_start_len)
                                < 0.70
                        {
                            return false;
                        }
                        let (mut min_lx, mut max_lx, mut min_ly, mut max_ly) = (
                            f64::INFINITY,
                            f64::NEG_INFINITY,
                            f64::INFINITY,
                            f64::NEG_INFINITY,
                        );
                        for &idx in &line {
                            let [lx, ly] = xy(idx);
                            min_lx = min_lx.min(lx);
                            max_lx = max_lx.max(lx);
                            min_ly = min_ly.min(ly);
                            max_ly = max_ly.max(ly);
                        }
                        let min_side = (max_lx - min_lx).min(max_ly - min_ly);
                        if min_side < 4.0 {
                            return false;
                        }
                        let max_gap = 5.5_f64.min(0.22 * min_side);
                        let mut trail = vec![i];
                        let mut cur = i.wrapping_add_signed(self.steps[cand]);
                        let mut dir = cand;
                        for _ in 0..256 {
                            let [cx, cy] = xy(cur);
                            if (cx - sx).hypot(cy - sy) <= max_gap {
                                let mut cand_ring: Vec<[f64; 2]> = line
                                    .iter()
                                    .copied()
                                    .chain(trail.iter().copied().skip(1))
                                    .map(xy)
                                    .collect();
                                if cur != line[0] {
                                    cand_ring.push([cx, cy]);
                                }
                                let m = cand_ring.len();
                                let area2: f64 = (0..m)
                                    .map(|k| {
                                        let a = cand_ring[k];
                                        let b = cand_ring[(k + 1) % m];
                                        a[0] * b[1] - b[0] * a[1]
                                    })
                                    .sum();
                                return decompose_rect_box(&cand_ring, area2, scale).is_some();
                            }
                            if cur == i || trail.contains(&cur) {
                                return false;
                            }
                            let back = (dir + 4) % 8;
                            if edges[cur] & !(1 << back) == 0 {
                                return false;
                            }
                            let next_dir = if junction[cur] {
                                let [px, py] = xy(trail[trail.len().saturating_sub(6)]);
                                let step_in = [cx - px, cy - py];
                                let slen = step_in[0].hypot(step_in[1]);
                                if slen <= 1e-6 {
                                    return false;
                                }
                                (0..8usize)
                                    .filter(|&nd| nd != back && edges[cur] & (1 << nd) != 0)
                                    .filter_map(|nd| {
                                        let bv = branch_vector(
                                            edges,
                                            &self.steps,
                                            &junction,
                                            self.stride,
                                            cur,
                                            nd,
                                            6,
                                            step_in,
                                        );
                                        let blen = bv[0].hypot(bv[1]);
                                        if blen <= 1e-6 {
                                            return None;
                                        }
                                        let bcos = (step_in[0] * bv[0] + step_in[1] * bv[1])
                                            / (slen * blen);
                                        (bcos >= 0.65).then_some((nd, bcos))
                                    })
                                    .max_by(|a, b| a.1.total_cmp(&b.1))
                                    .map(|(nd, _)| nd)
                            } else {
                                [0, 1, 7, 2, 6, 3, 5]
                                    .into_iter()
                                    .map(|k| (dir + k) % 8)
                                    .find(|&nd| nd != back && edges[cur] & (1 << nd) != 0)
                            };
                            let Some(nd) = next_dir else {
                                return false;
                            };
                            trail.push(cur);
                            cur = cur.wrapping_add_signed(self.steps[nd]);
                            dir = nd;
                        }
                        false
                    };
                    type CandEntry = (usize, [f64; 2], f64, bool, Option<bool>);
                    let valid: Vec<CandEntry> = (0..8usize)
                        .filter(|&cand| edges[i] & (1 << cand) != 0)
                        .filter_map(|cand| {
                            let ov = branch_vector(
                                edges,
                                &self.steps,
                                &junction,
                                self.stride,
                                i,
                                cand,
                                6,
                                in_vec,
                            );
                            let out_len = ov[0].hypot(ov[1]);
                            let cos = if in_len <= 1e-6 || out_len <= 1e-6 {
                                -1.0
                            } else {
                                (in_vec[0] * ov[0] + in_vec[1] * ov[1]) / (in_len * out_len)
                            };
                            let closes_known = if is_upward_hijack(cand) {
                                let cl = closes_box_loop(cand, ov, out_len);
                                if !cl {
                                    return None;
                                }
                                Some(true)
                            } else {
                                None
                            };
                            let reaches3 = branch_reaches(edges, &self.steps, i, cand, 3);
                            Some((cand, ov, cos, reaches3, closes_known))
                        })
                        .collect();
                    let is_closing = |cand: usize, ov: [f64; 2], known: Option<bool>| -> bool {
                        known.unwrap_or_else(|| closes_box_loop(cand, ov, ov[0].hypot(ov[1])))
                    };
                    if valid.is_empty() {
                        break;
                    }
                    let orig_entry = [0, 1, 7]
                        .into_iter()
                        .map(|k| (direction + k) % 8)
                        .find_map(|d| valid.iter().copied().find(|e| e.0 == d));
                    let picked = if let Some((d0, _, orig_cos, _, _)) = orig_entry
                        && orig_cos >= 0.75
                    {
                        Some(d0)
                    } else {
                        valid
                            .iter()
                            .copied()
                            .filter(|&(cand, _, cos, reaches3, _)| {
                                reaches3
                                    && Some(cand) != orig_entry.map(|e| e.0)
                                    && cos >= 0.70
                                    && orig_entry.is_none_or(|e| cos >= e.2 + 0.12)
                            })
                            .max_by(|a, b| a.2.total_cmp(&b.2))
                            .map(|(best, _, _, _, _)| best)
                    };
                    if let Some(d) = picked {
                        d
                    } else if let Some((d0, ov0, orig_cos, _, closes_known)) = orig_entry {
                        if line.len() >= 4
                            && ((orig_cos < 0.35 && has_live_through_pair())
                                || (orig_cos < 0.62 && has_init_shelf_pair()))
                            && !is_closing(d0, ov0, closes_known)
                        {
                            break;
                        }
                        if line.len() >= 4
                            && is_real_junction
                            && orig_cos < -0.35
                            && !is_hengpie_turn(ov0)
                            && !is_closing(d0, ov0, closes_known)
                        {
                            break;
                        }
                        d0
                    } else {
                        if line.len() >= 4 && has_live_through_pair() {
                            break;
                        }
                        let (cand, ov, cos, _, closes_known) = [2, 6, 3, 5, 4, 1, 7, 0]
                            .into_iter()
                            .map(|k| (direction + k) % 8)
                            .find_map(|d| valid.iter().copied().find(|e| e.0 == d))
                            .unwrap();
                        if line.len() >= 4
                            && cos < 0.62
                            && has_init_shelf_pair()
                            && !is_closing(cand, ov, closes_known)
                        {
                            break;
                        }
                        if line.len() >= 4
                            && is_real_junction
                            && cos < -0.35
                            && !is_hengpie_turn(ov)
                            && !is_closing(cand, ov, closes_known)
                        {
                            break;
                        }
                        cand
                    }
                } else {
                    [0, 1, 7, 2, 6, 3, 5, 4]
                        .into_iter()
                        .map(|k| (direction + k) % 8)
                        .find(|d| edges[i] & (1 << d) != 0)
                        .unwrap()
                };
                edges[i] &= !(1 << d);
                i = i.wrapping_add_signed(self.steps[d]);
                edges[i] &= !(1 << ((d + 4) % 8));
                line.push(i);
                direction = d;
                if line.len() > 500_000 {
                    return Err(over_limit("单笔路径过长"));
                }
            }
            let mut pts = Vec::new();
            if dot {
                // WriterStudio ignores singletons. Keep each dot inside its pixel.
                let [x, y] = xy(start);
                pts.extend([paper([x - 0.25, y]), paper([x + 0.25, y])]);
            } else if line.len() >= 5 && line.first() == line.last() {
                let mut ring: Vec<[f64; 2]> =
                    line[..line.len() - 1].iter().map(|&idx| xy(idx)).collect();
                let m = ring.len();
                let area2: f64 = (0..m)
                    .map(|k| {
                        let a = ring[k];
                        let b = ring[(k + 1) % m];
                        a[0] * b[1] - b[0] * a[1]
                    })
                    .sum();
                if let Some([s1, s2, s3]) = decompose_rect_box(&ring, area2, scale) {
                    for mut span in [s1, s2, s3] {
                        if span.len() < 2 {
                            continue;
                        }
                        let mut simplified = Vec::new();
                        simplify(&span, &mut simplified);
                        simplified.push(*span.last().unwrap());
                        span = simplified;
                        span.iter_mut().for_each(|p| *p = paper(*p));
                        push_stroke(span)?;
                    }
                    return Ok(line);
                }
                if !line.iter().any(|&idx| junction[idx]) {
                    // Pure round/oval closed loop: smooth cyclically, sweep CCW,
                    // and begin near the 11-o'clock human entry point.
                    if area2 > 0.0 {
                        ring.reverse();
                    }
                    let smoothed: Vec<[f64; 2]> = (0..m)
                        .map(|k| {
                            let a = ring[(k + m - 1) % m];
                            let b = ring[k];
                            let c = ring[(k + 1) % m];
                            std::array::from_fn(|j| (a[j] + 2. * b[j] + c[j]) * 0.25)
                        })
                        .collect();
                    let cx = smoothed.iter().map(|p| p[0]).sum::<f64>() / m as f64;
                    let cy = smoothed.iter().map(|p| p[1]).sum::<f64>() / m as f64;
                    let radius_px = smoothed
                        .iter()
                        .map(|p| (p[0] - cx).hypot(p[1] - cy))
                        .sum::<f64>()
                        / m as f64;
                    let loop_tol = (0.12 * radius_px).clamp(0.06, 0.45);
                    let entry = (0..m)
                        .min_by(|&a, &b| {
                            let sa = (smoothed[a][1] - cy) + 0.45 * (smoothed[a][0] - cx);
                            let sb = (smoothed[b][1] - cy) + 0.45 * (smoothed[b][0] - cx);
                            sa.total_cmp(&sb).then_with(|| a.cmp(&b))
                        })
                        .unwrap_or(0);
                    let mut span = Vec::with_capacity(m + 1);
                    for offset in 0..m {
                        span.push(smoothed[(entry + offset) % m]);
                    }
                    span.push(span[0]);
                    simplify_at(&span, &mut pts, loop_tol);
                    pts.push(span[0]);
                    pts.iter_mut().for_each(|p| *p = paper(*p));
                } else {
                    // Closed loop touching a serif foot junction: keep junction vertices pinned.
                    let mut span = vec![xy(start)];
                    for triple in line.windows(3) {
                        let [a, b, c] = [xy(triple[0]), xy(triple[1]), xy(triple[2])];
                        if junction[triple[1]] {
                            span.push(b);
                            simplify(&span, &mut pts);
                            span.clear();
                            span.push(b);
                        } else {
                            span.push(std::array::from_fn(|j| (a[j] + 2. * b[j] + c[j]) * 0.25));
                        }
                    }
                    span.push(xy(i));
                    simplify(&span, &mut pts);
                    pts.push(xy(i));
                    pts.iter_mut().for_each(|p| *p = paper(*p));
                }
            } else {
                if line.len() >= 12 {
                    let ring: Vec<[f64; 2]> = line.iter().map(|&idx| xy(idx)).collect();
                    let (mut min_x, mut min_y, mut max_x, mut max_y) = (
                        f64::INFINITY,
                        f64::INFINITY,
                        f64::NEG_INFINITY,
                        f64::NEG_INFINITY,
                    );
                    for &[x, y] in &ring {
                        min_x = min_x.min(x);
                        min_y = min_y.min(y);
                        max_x = max_x.max(x);
                        max_y = max_y.max(y);
                    }
                    let w_px = max_x - min_x;
                    let h_px = max_y - min_y;
                    let min_side = w_px.min(h_px);
                    let m = ring.len();
                    let gap_px = (ring[0][0] - ring[m - 1][0]).hypot(ring[0][1] - ring[m - 1][1]);
                    if min_side >= 4.0 && gap_px <= 5.5 && gap_px <= 0.22 * min_side {
                        let area2: f64 = (0..m)
                            .map(|k| {
                                let a = ring[k];
                                let b = ring[(k + 1) % m];
                                a[0] * b[1] - b[0] * a[1]
                            })
                            .sum();
                        if let Some([s1, s2, s3]) = decompose_rect_box(&ring, area2, scale) {
                            for mut span in [s1, s2, s3] {
                                if span.len() < 2 {
                                    continue;
                                }
                                let mut simplified = Vec::new();
                                simplify(&span, &mut simplified);
                                simplified.push(*span.last().unwrap());
                                span = simplified;
                                span.iter_mut().for_each(|p| *p = paper(*p));
                                push_stroke(span)?;
                            }
                            return Ok(line);
                        }
                    }
                }
                let mut span = vec![xy(start)];
                for triple in line.windows(3) {
                    let [a, b, c] = [xy(triple[0]), xy(triple[1]), xy(triple[2])];
                    // Smooth the pixel staircase without pulling a branch off a junction.
                    if junction[triple[1]] {
                        span.push(b);
                        simplify(&span, &mut pts);
                        span.clear();
                        span.push(b);
                    } else {
                        span.push(std::array::from_fn(|j| (a[j] + 2. * b[j] + c[j]) * 0.25));
                    }
                }
                span.push(xy(i));
                simplify(&span, &mut pts);
                pts.push(xy(i));
                pts.iter_mut().for_each(|p| *p = paper(*p));
                // Row-major scanning hits the right tip of upward-slanting bars
                // (扛肩横) and rising flicks (提画) first, traces nearly-closed
                // rings clockwise, and can walk internal vertical stems upward.
                if line.first() != line.last()
                    && let (Some(&[x0, y0]), Some(&[x1, y1])) = (pts.first(), pts.last())
                {
                    let start_junc = junction[line[0]];
                    let end_junc = junction[*line.last().unwrap()];
                    let arc_len: f64 = pts
                        .windows(2)
                        .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
                        .sum();
                    let chord = (x1 - x0).hypot(y1 - y0);
                    if !start_junc
                        && !end_junc
                        && pts.len() >= 6
                        && arc_len >= 4.0 * scale
                        && chord <= 0.18 * arc_len
                    {
                        let cx = pts.iter().map(|p| p[0]).sum::<f64>() / pts.len() as f64;
                        let cy = pts.iter().map(|p| p[1]).sum::<f64>() / pts.len() as f64;
                        let area2: f64 = pts
                            .windows(2)
                            .map(|w| {
                                (w[0][0] - cx) * (w[1][1] - cy) - (w[1][0] - cx) * (w[0][1] - cy)
                            })
                            .sum();
                        if area2 < 0.0 {
                            pts.reverse();
                        }
                    } else if y1 > y0
                        && (y1 - y0) >= 0.45_f64.max(3.0 * scale)
                        && chord >= 0.65 * arc_len
                        && ((x1 - x0).abs() <= (y1 - y0) * 0.45
                            || (end_junc
                                && !start_junc
                                && ((x1 - x0).abs() <= (y1 - y0) * 0.62
                                    || (x1 > x0 && (x1 - x0) <= (y1 - y0) * 1.32 && {
                                        let n_line = line.len();
                                        let q = (n_line / 4).clamp(1, 12);
                                        let neck_end = if n_line >= 6 {
                                            n_line - (n_line / 8).clamp(1, 3)
                                        } else {
                                            n_line
                                        };
                                        let start_mass =
                                            endpoint_ink_width(ink, self.stride, &line, q, false);
                                        let end_mass = avg_ink_width(
                                            ink,
                                            self.stride,
                                            &line,
                                            neck_end.saturating_sub(q),
                                            neck_end,
                                        );
                                        let mid_mass = mid_ink_width(ink, self.stride, &line);
                                        mid_mass > 0.0
                                            && end_mass > 0.0
                                            && !(start_mass > mid_mass * 1.25
                                                && start_mass > end_mass * 1.35)
                                    }))))
                    {
                        // Vertical stem or junction-hanging `撇` traced bottom-to-top in Y-up paper
                        // space; guards against flipping a heavy-entry rising `提`.
                        pts.reverse();
                    } else if x0 - x1 >= 0.45_f64.max(2.5 * scale)
                        && y1 - y0 >= 0.45_f64.max(2.5 * scale)
                        && chord >= 0.50 * arc_len
                    {
                        // No human non-loop stroke travels bottom-right -> top-left
                        // (covers junction-anchored `捺` `\`, `横折` `┐`, `竖折` `└`, and `乚`).
                        pts.reverse();
                    } else if is_reversed_hooked_stem(&pts, start_junc, end_junc, scale) {
                        // Hooked vertical stem (`亅`) traced from free hook tip down
                        // through the bottom valley and up into an upper bar junction.
                        pts.reverse();
                    } else if x1 < x0 {
                        let adx = x0 - x1;
                        let ady = (y0 - y1).abs();
                        if adx.hypot(ady) >= 1.5 * scale {
                            let q = (line.len() / 4).clamp(1, 12);
                            let start_mass = endpoint_ink_width(ink, self.stride, &line, q, false);
                            let end_mass = endpoint_ink_width(ink, self.stride, &line, q, true);
                            let mid_mass = mid_ink_width(ink, self.stride, &line);
                            let is_tapered_pie = !start_junc
                                && (!end_junc || ady > adx * 0.08)
                                && line.len() >= 6
                                && start_mass > mid_mass * 1.12
                                && end_mass < mid_mass * 0.72
                                && start_mass > end_mass * 1.55;
                            let tilted_bar = (ady <= adx * 0.25 && !is_tapered_pie)
                                || (start_junc && !end_junc && ady <= adx * 0.45);
                            let rising_flick = ady > adx * 0.25
                                && ady <= adx * 0.80
                                && !end_junc
                                && line.len() >= 6
                                && end_mass > start_mass * 1.30;
                            if tilted_bar || rising_flick {
                                pts.reverse();
                            }
                        }
                    }
                }
            }
            push_stroke(pts)?;
            Ok(line)
        };
        // Pass 1: isolated dots and degree-1 endpoints.
        for (index, &start) in self.active.iter().enumerate() {
            if index % 8192 == 0 {
                cancel.check()?;
            }
            if edges[start].count_ones() > 1 {
                continue;
            }
            let dot = edges[start] == 0 && !self.neighbors(start).contains(&true);
            if !dot && edges[start] == 0 {
                continue;
            }
            trace_one(start, dot, &mut edges)?;
        }
        // Pass 2: remaining junctions and closed loops. Immediately drain any
        // newly exposed degree-1 endpoints in row-major order so inner box walls
        // are traced cleanly from a corner instead of shattered mid-wall.
        let mut pending_ends = std::collections::BinaryHeap::new();
        for &v in &self.active {
            if edges[v].count_ones() == 1 {
                pending_ends.push(std::cmp::Reverse(v));
            }
        }
        let enqueue_ends =
            |line: &[usize],
             edges: &[u8],
             heap: &mut std::collections::BinaryHeap<std::cmp::Reverse<usize>>| {
                for &v in line {
                    if edges[v].count_ones() == 1 {
                        heap.push(std::cmp::Reverse(v));
                    }
                }
            };
        for (index, &start) in self.active.iter().enumerate() {
            if index % 8192 == 0 {
                cancel.check()?;
            }
            while let Some(std::cmp::Reverse(ep)) = pending_ends.pop() {
                if edges[ep].count_ones() == 1 {
                    let line = trace_one(ep, false, &mut edges)?;
                    enqueue_ends(&line, &edges, &mut pending_ends);
                }
            }
            while edges[start] != 0 {
                let line = trace_one(start, false, &mut edges)?;
                enqueue_ends(&line, &edges, &mut pending_ends);
                while let Some(std::cmp::Reverse(ep)) = pending_ends.pop() {
                    if edges[ep].count_ones() == 1 {
                        let line = trace_one(ep, false, &mut edges)?;
                        enqueue_ends(&line, &edges, &mut pending_ends);
                    }
                }
            }
        }
        Ok(())
    }
}

fn branch_reaches(
    edges: &[u8],
    steps: &[isize; 8],
    mut cur: usize,
    mut dir: usize,
    depth: usize,
) -> bool {
    for step in 0..depth {
        if edges[cur] & (1 << dir) == 0 {
            return false;
        }
        cur = cur.wrapping_add_signed(steps[dir]);
        if step + 1 < depth {
            let Some(next_dir) = [0, 1, 7, 2, 6]
                .into_iter()
                .map(|k| (dir + k) % 8)
                .find(|&nd| nd != (dir + 4) % 8 && edges[cur] & (1 << nd) != 0)
            else {
                return false;
            };
            dir = next_dir;
        }
    }
    true
}

#[allow(clippy::too_many_arguments)]
fn branch_vector(
    edges: &[u8],
    steps: &[isize; 8],
    junction: &[bool],
    stride: usize,
    start: usize,
    mut dir: usize,
    depth: usize,
    in_vec: [f64; 2],
) -> [f64; 2] {
    let pt = |idx: usize| [(idx % stride) as f64, (idx / stride) as f64];
    let p0 = pt(start);
    let in_len = in_vec[0].hypot(in_vec[1]);
    let mut cur = start;
    for step in 0..depth {
        if edges[cur] & (1 << dir) == 0 {
            break;
        }
        cur = cur.wrapping_add_signed(steps[dir]);
        if step + 1 < depth {
            let next_dir = if !junction[cur] {
                [0, 1, 7, 2, 6]
                    .into_iter()
                    .map(|k| (dir + k) % 8)
                    .find(|&nd| nd != (dir + 4) % 8 && edges[cur] & (1 << nd) != 0)
            } else if step == 0 && in_len > 1e-6 {
                // Allow stepping across a 1-px twin junction of a thinned 4-way `+` crossing
                // only along the single outgoing arm most aligned with the incoming stroke.
                let pc = pt(cur);
                (0..8usize)
                    .filter(|&nd| {
                        nd != (dir + 4) % 8
                            && edges[cur] & (1 << nd) != 0
                            && branch_reaches(edges, steps, cur, nd, 2)
                    })
                    .filter_map(|nd| {
                        let np = pt(cur.wrapping_add_signed(steps[nd]));
                        let (sdx, sdy) = (np[0] - pc[0], np[1] - pc[1]);
                        let sl = sdx.hypot(sdy);
                        if sl <= 1e-6 {
                            return None;
                        }
                        let cos = (in_vec[0] * sdx + in_vec[1] * sdy) / (in_len * sl);
                        (cos >= 0.60).then_some((nd, cos))
                    })
                    .max_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(nd, _)| nd)
            } else {
                None
            };
            let Some(nd) = next_dir else {
                break;
            };
            dir = nd;
        }
    }
    let p1 = pt(cur);
    [p1[0] - p0[0], p1[1] - p0[1]]
}

// Longer 12-step lookahead used solely by `is_upward_hijack` so a short waist
// bridge between two nearby junctions (`方` 96px top bar) sees the continuing bar.
#[allow(clippy::too_many_arguments)]
fn upward_check_vector(
    edges: &[u8],
    steps: &[isize; 8],
    junction: &[bool],
    stride: usize,
    start: usize,
    mut dir: usize,
    depth: usize,
    in_vec: [f64; 2],
) -> [f64; 2] {
    let pt = |idx: usize| [(idx % stride) as f64, (idx / stride) as f64];
    let p0 = pt(start);
    let in_len = in_vec[0].hypot(in_vec[1]);
    let mut cur = start;
    let mut crossed_junction = false;
    for step in 0..depth {
        if edges[cur] & (1 << dir) == 0 {
            break;
        }
        cur = cur.wrapping_add_signed(steps[dir]);
        if step + 1 < depth {
            let next_dir = if !junction[cur] {
                [0, 1, 7, 2, 6]
                    .into_iter()
                    .map(|k| (dir + k) % 8)
                    .find(|&nd| nd != (dir + 4) % 8 && edges[cur] & (1 << nd) != 0)
            } else if !crossed_junction && step < 6 && in_len > 1e-6 {
                crossed_junction = true;
                let pc = pt(cur);
                (0..8usize)
                    .filter(|&nd| {
                        nd != (dir + 4) % 8
                            && edges[cur] & (1 << nd) != 0
                            && branch_reaches(edges, steps, cur, nd, 2)
                    })
                    .filter_map(|nd| {
                        let np = pt(cur.wrapping_add_signed(steps[nd]));
                        let (sdx, sdy) = (np[0] - pc[0], np[1] - pc[1]);
                        let sl = sdx.hypot(sdy);
                        if sl <= 1e-6 {
                            return None;
                        }
                        let cos = (in_vec[0] * sdx + in_vec[1] * sdy) / (in_len * sl);
                        (cos >= 0.60).then_some((nd, cos))
                    })
                    .max_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(nd, _)| nd)
            } else {
                None
            };
            let Some(nd) = next_dir else {
                break;
            };
            dir = nd;
        }
    }
    let p1 = pt(cur);
    [p1[0] - p0[0], p1[1] - p0[1]]
}

fn is_reversed_hooked_stem(pts: &[[f64; 2]], start_junc: bool, end_junc: bool, scale: f64) -> bool {
    if !end_junc || start_junc || pts.len() < 3 {
        return false;
    }
    let ([x0, y0], [x1, y1]) = (pts[0], *pts.last().unwrap());
    if y1 - y0 < 0.45_f64.max(3.0 * scale) {
        return false;
    }
    let [vx, min_y] = pts
        .iter()
        .copied()
        .min_by(|a, b| a[1].total_cmp(&b[1]))
        .unwrap();
    let has_hook_valley = y0 - min_y >= 1.2 * scale
        && y1 - min_y >= 4.0 * scale
        && (x1 - vx).abs() <= (y1 - min_y) * 0.45;
    let max_x = pts.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max);
    let arc_len: f64 = pts
        .windows(2)
        .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
        .sum();
    let chord = (x1 - x0).hypot(y1 - y0);
    let has_right_belly = y1 - y0 >= 0.45_f64.max(4.0 * scale)
        && max_x - x0.max(x1) >= 1.5 * scale
        && chord <= 0.86 * arc_len;
    has_hook_valley || has_right_belly
}

impl Project {
    // Remove short dangling skeleton barbs attached to another stroke's vertex or
    // interior without altering pixel thinning topology or touching isolated dots.
    fn prune_spurs(&mut self, max_spur_mm: f64) {
        if self.strokes.len() < 2 || max_spur_mm <= 0.0 {
            return;
        }
        const CELL: f64 = 1.0;
        const TOL: f64 = 0.02;
        const TOL2: f64 = TOL * TOL;
        let near = |a: [f64; 2], b: [f64; 2]| -> bool {
            let dx = a[0] - b[0];
            let dy = a[1] - b[1];
            dx * dx + dy * dy <= TOL2
        };
        let point_on_seg = |p: [f64; 2], a: [f64; 2], b: [f64; 2]| -> bool {
            let abx = b[0] - a[0];
            let aby = b[1] - a[1];
            let len2 = abx * abx + aby * aby;
            if len2 < 1e-12 {
                return near(p, a);
            }
            let t = (((p[0] - a[0]) * abx + (p[1] - a[1]) * aby) / len2).clamp(0.0, 1.0);
            let proj = [a[0] + abx * t, a[1] + aby * t];
            near(p, proj)
        };
        let mut grid: std::collections::HashMap<(i32, i32), Vec<usize>> =
            std::collections::HashMap::new();
        for (i, s) in self.strokes.iter().enumerate() {
            if s.pts.len() < 2 {
                continue;
            }
            for w in s.pts.windows(2) {
                let x0 = ((w[0][0].min(w[1][0]) - TOL) / CELL).floor() as i32;
                let x1 = ((w[0][0].max(w[1][0]) + TOL) / CELL).floor() as i32;
                let y0 = ((w[0][1].min(w[1][1]) - TOL) / CELL).floor() as i32;
                let y1 = ((w[0][1].max(w[1][1]) + TOL) / CELL).floor() as i32;
                for gx in x0..=x1 {
                    for gy in y0..=y1 {
                        let bucket = grid.entry((gx, gy)).or_default();
                        if bucket.last() != Some(&i) {
                            bucket.push(i);
                        }
                    }
                }
            }
        }
        let is_attached = |idx: usize, pt: [f64; 2], strokes: &[Stroke], drop: &[bool]| -> bool {
            let cell = ((pt[0] / CELL).floor() as i32, (pt[1] / CELL).floor() as i32);
            let Some(candidates) = grid.get(&cell) else {
                return false;
            };
            candidates.iter().copied().any(|j| {
                j != idx
                    && !drop[j]
                    && strokes[j]
                        .pts
                        .windows(2)
                        .any(|w| point_on_seg(pt, w[0], w[1]))
            })
        };
        let mut drop = vec![false; self.strokes.len()];
        for i in 0..self.strokes.len() {
            let s = &self.strokes[i];
            if s.kind != Kind::Centerline || s.closed || s.pts.len() < 2 {
                continue;
            }
            let len: f64 = s
                .pts
                .windows(2)
                .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
                .sum();
            if len > max_spur_mm {
                continue;
            }
            let a_att = is_attached(i, s.pts[0], &self.strokes, &drop);
            let b_att = is_attached(i, *s.pts.last().unwrap(), &self.strokes, &drop);
            if a_att ^ b_att {
                drop[i] = true;
            }
        }
        if drop.iter().any(|&d| d) {
            let mut idx = 0;
            self.strokes.retain(|_| {
                let keep = !drop[idx];
                idx += 1;
                keep
            });
        }
    }

    // Reconnect collinear stroke halves severed across a transverse crossing
    // (`十`, `王`, `丰`, `井`, `表`). Strictly requires a transverse witness stroke
    // near the midpoint so parallel bars (`=`), dashed lines, and `口` corners
    // are never merged.
    fn reconnect_collinear_crossings(
        &mut self,
        ink: &RgbaImage,
        scale: f64,
        pen_mm: f64,
        cancel: &Cancellation,
    ) -> Result<()> {
        if self.strokes.len() < 3 {
            return Ok(());
        }
        let max_gap = (4.5 * scale).max(pen_mm.min(0.8) * 1.35);
        let pie_max_gap = (8.2 * scale).max(max_gap);
        let witness_tol = (1.6 * scale).max(0.04);
        let witness_tol2 = witness_tol * witness_tol;
        let window_mm = (3.5 * scale).max(0.25);
        let min_half_len = 1.5 * scale;
        let min_merged_len = 4.0 * scale;
        let cell_size = max_gap.max(witness_tol).max(1.0);
        let height_mm = self.height_mm;

        let arc_len = |pts: &[[f64; 2]]| -> f64 {
            pts.windows(2)
                .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
                .sum()
        };
        let point_to_seg_dist2 = |p: [f64; 2], a: [f64; 2], b: [f64; 2]| -> (f64, [f64; 2]) {
            let abx = b[0] - a[0];
            let aby = b[1] - a[1];
            let len2 = abx * abx + aby * aby;
            if len2 < 1e-12 {
                let dx = p[0] - a[0];
                let dy = p[1] - a[1];
                return (dx * dx + dy * dy, [0.0, 0.0]);
            }
            let t = (((p[0] - a[0]) * abx + (p[1] - a[1]) * aby) / len2).clamp(0.0, 1.0);
            let dx = p[0] - (a[0] + abx * t);
            let dy = p[1] - (a[1] + aby * t);
            let len = len2.sqrt();
            (dx * dx + dy * dy, [abx / len, aby / len])
        };
        let local_alpha_mass = |pt: [f64; 2]| -> f64 {
            let px = (pt[0] / scale - 0.5).round() as i32;
            let py = ((height_mm - pt[1]) / scale - 0.5).round() as i32;
            let (w, h) = (ink.width() as i32, ink.height() as i32);
            let mut sum = 0.0_f64;
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let (ix, iy) = (px + dx, py + dy);
                    if ix >= 0 && iy >= 0 && ix < w && iy < h {
                        sum += f64::from(ink[(ix as u32, iy as u32)][3]);
                    }
                }
            }
            sum / 9.0
        };
        let is_tapered_pie_mm = |pts: &[[f64; 2]]| -> bool {
            let n = pts.len();
            if n < 3 {
                return false;
            }
            let sample_band = |from: usize, to: usize| -> f64 {
                let end = to.max(from + 1).min(n);
                let sum: f64 = pts[from..end].iter().map(|&p| local_alpha_mass(p)).sum();
                sum / (end - from) as f64
            };
            let q = (n / 4).clamp(1, 4);
            let start_mass = sample_band(0, q);
            let end_mass = sample_band(n.saturating_sub(q), n);
            let mid_mass = sample_band(n / 3, (2 * n / 3).max(n / 3 + 1));
            start_mass > mid_mass * 1.12
                && end_mass < mid_mass * 0.72
                && start_mass > end_mass * 1.55
        };
        // Returns unit tangent pointing outward from endpoint (`is_end == true` -> last pt,
        // `false` -> first pt) only when the local window is straight (chord/arc >= 0.88).
        let outward_tangent = |pts: &[[f64; 2]], is_end: bool| -> Option<[f64; 2]> {
            if pts.len() < 2 {
                return None;
            }
            let p0 = if is_end { *pts.last()? } else { pts[0] };
            let mut walked = 0.0_f64;
            let mut q = p0;
            if is_end {
                for w in pts.windows(2).rev() {
                    let seg = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
                    walked += seg;
                    q = w[0];
                    if walked >= window_mm {
                        break;
                    }
                }
            } else {
                for w in pts.windows(2) {
                    let seg = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
                    walked += seg;
                    q = w[1];
                    if walked >= window_mm {
                        break;
                    }
                }
            }
            let vx = p0[0] - q[0];
            let vy = p0[1] - q[1];
            let chord = vx.hypot(vy);
            if chord < 1e-6 || walked < 1e-6 || chord / walked < 0.88 {
                return None;
            }
            Some([vx / chord, vy / chord])
        };
        let color_close = |a: [u8; 3], b: [u8; 3]| -> bool {
            a[0].abs_diff(b[0]) <= 32 && a[1].abs_diff(b[1]) <= 32 && a[2].abs_diff(b[2]) <= 32
        };

        for _round in 0..4 {
            cancel.check()?;
            let n = self.strokes.len();
            if n < 3 {
                break;
            }
            // Spatial grid keyed by `(stroke_idx, seg_idx)` using segment stepping so a
            // single long diagonal never fills a giant AABB of HashMap buckets.
            let mut seg_grid: std::collections::HashMap<(i32, i32), Vec<(usize, usize)>> =
                std::collections::HashMap::new();
            let mut visited_segs = 0usize;
            for (i, s) in self.strokes.iter().enumerate() {
                if s.pts.len() < 2 {
                    continue;
                }
                for (seg_idx, w) in s.pts.windows(2).enumerate() {
                    if visited_segs.is_multiple_of(2048) {
                        cancel.check()?;
                    }
                    visited_segs += 1;
                    let dx = w[1][0] - w[0][0];
                    let dy = w[1][1] - w[0][1];
                    let seg_len = dx.hypot(dy);
                    let steps = ((seg_len / (0.5 * cell_size)).ceil().max(1.0) as usize).min(4096);
                    let mut last_cell: Option<(i32, i32)> = None;
                    for k in 0..=steps {
                        let t = k as f64 / steps as f64;
                        let gx = ((w[0][0] + dx * t) / cell_size).floor() as i32;
                        let gy = ((w[0][1] + dy * t) / cell_size).floor() as i32;
                        if last_cell != Some((gx, gy)) {
                            seg_grid.entry((gx, gy)).or_default().push((i, seg_idx));
                            last_cell = Some((gx, gy));
                        }
                    }
                }
            }
            // Endpoint grid over eligible Centerline open strokes.
            let lens: Vec<f64> = self.strokes.iter().map(|s| arc_len(&s.pts)).collect();
            let eligible: Vec<bool> = self
                .strokes
                .iter()
                .enumerate()
                .map(|(i, s)| {
                    s.kind == Kind::Centerline
                        && !s.closed
                        && s.pts.len() >= 2
                        && lens[i] >= min_half_len
                })
                .collect();
            let mut end_grid: std::collections::HashMap<(i32, i32), Vec<(usize, bool)>> =
                std::collections::HashMap::new();
            for (i, s) in self.strokes.iter().enumerate() {
                if !eligible[i] {
                    continue;
                }
                for (is_end, pt) in [(false, s.pts[0]), (true, *s.pts.last().unwrap())] {
                    let cx = (pt[0] / cell_size).floor() as i32;
                    let cy = (pt[1] / cell_size).floor() as i32;
                    end_grid.entry((cx, cy)).or_default().push((i, is_end));
                }
            }

            let has_transverse_witness =
                |idx_a: usize, idx_b: usize, mid: [f64; 2], axis: [f64; 2]| -> bool {
                    let cx = (mid[0] / cell_size).floor() as i32;
                    let cy = (mid[1] / cell_size).floor() as i32;
                    for gx in (cx - 1)..=(cx + 1) {
                        for gy in (cy - 1)..=(cy + 1) {
                            let Some(cands) = seg_grid.get(&(gx, gy)) else {
                                continue;
                            };
                            for &(c, seg_idx) in cands {
                                if c == idx_a || c == idx_b {
                                    continue;
                                }
                                let pts = &self.strokes[c].pts;
                                let (a, b) = (pts[seg_idx], pts[seg_idx + 1]);
                                if mid[0] < a[0].min(b[0]) - witness_tol
                                    || mid[0] > a[0].max(b[0]) + witness_tol
                                    || mid[1] < a[1].min(b[1]) - witness_tol
                                    || mid[1] > a[1].max(b[1]) + witness_tol
                                {
                                    continue;
                                }
                                let (d2, u_c) = point_to_seg_dist2(mid, a, b);
                                if d2 <= witness_tol2 && u_c != [0.0, 0.0] {
                                    let dot = (axis[0] * u_c[0] + axis[1] * u_c[1]).abs();
                                    if dot <= 0.80 {
                                        return true;
                                    }
                                }
                            }
                        }
                    }
                    false
                };
            let has_oblique_backslash_witness =
                |idx_u: usize, idx_l: usize, mid: [f64; 2], axis: [f64; 2]| -> bool {
                    let cx = (mid[0] / cell_size).floor() as i32;
                    let cy = (mid[1] / cell_size).floor() as i32;
                    for gx in (cx - 1)..=(cx + 1) {
                        for gy in (cy - 1)..=(cy + 1) {
                            let Some(cands) = seg_grid.get(&(gx, gy)) else {
                                continue;
                            };
                            for &(c, seg_idx) in cands {
                                if c == idx_u || c == idx_l {
                                    continue;
                                }
                                let pts = &self.strokes[c].pts;
                                let (a, b) = (pts[seg_idx], pts[seg_idx + 1]);
                                if mid[0] < a[0].min(b[0]) - witness_tol
                                    || mid[0] > a[0].max(b[0]) + witness_tol
                                    || mid[1] < a[1].min(b[1]) - witness_tol
                                    || mid[1] > a[1].max(b[1]) + witness_tol
                                {
                                    continue;
                                }
                                let (d2, _) = point_to_seg_dist2(mid, a, b);
                                if d2 <= witness_tol2 {
                                    let k0 = seg_idx.saturating_sub(2);
                                    let k1 = (seg_idx + 3).min(pts.len() - 1);
                                    let mut wx = pts[k1][0] - pts[k0][0];
                                    let mut wy = pts[k1][1] - pts[k0][1];
                                    let wl = wx.hypot(wy);
                                    if wl > 1e-6 {
                                        wx /= wl;
                                        wy /= wl;
                                        if wx < 0.0 {
                                            wx = -wx;
                                            wy = -wy;
                                        }
                                        if wx >= 0.65
                                            && wy <= -0.12
                                            && (axis[0] * wx + axis[1] * wy).abs() <= 0.75
                                        {
                                            return true;
                                        }
                                    }
                                }
                            }
                        }
                    }
                    false
                };

            let mut candidates: Vec<(f64, usize, bool, usize, bool, f64, bool)> = Vec::new();
            for (i, si) in self.strokes.iter().enumerate() {
                if i.is_multiple_of(512) {
                    cancel.check()?;
                }
                if !eligible[i] {
                    continue;
                }
                for is_end_a in [true, false] {
                    let pa = if is_end_a {
                        *si.pts.last().unwrap()
                    } else {
                        si.pts[0]
                    };
                    let Some(ta) = outward_tangent(&si.pts, is_end_a) else {
                        continue;
                    };
                    let gx0 = ((pa[0] - max_gap) / cell_size).floor() as i32;
                    let gx1 = ((pa[0] + max_gap) / cell_size).floor() as i32;
                    let gy0 = ((pa[1] - max_gap) / cell_size).floor() as i32;
                    let gy1 = ((pa[1] + max_gap) / cell_size).floor() as i32;
                    for gx in gx0..=gx1 {
                        for gy in gy0..=gy1 {
                            let Some(bucket) = end_grid.get(&(gx, gy)) else {
                                continue;
                            };
                            for &(j, is_end_b) in bucket {
                                if j <= i || !eligible[j] {
                                    continue;
                                }
                                let sj = &self.strokes[j];
                                if !color_close(si.color, sj.color) {
                                    continue;
                                }
                                let pb = if is_end_b {
                                    *sj.pts.last().unwrap()
                                } else {
                                    sj.pts[0]
                                };
                                let dx = pb[0] - pa[0];
                                let dy = pb[1] - pa[1];
                                let gap = dx.hypot(dy);
                                if gap > max_gap {
                                    continue;
                                }
                                if lens[i] + lens[j] + gap < min_merged_len {
                                    continue;
                                }
                                // `outward_tangent` points out from B toward the gap, so negate
                                // it to get `t_b` pointing away from the gap into B.
                                let Some(tb_out) = outward_tangent(&sj.pts, is_end_b) else {
                                    continue;
                                };
                                let tb = [-tb_out[0], -tb_out[1]];
                                let dot_tt = ta[0] * tb[0] + ta[1] * tb[1];
                                if dot_tt < 0.88 {
                                    continue;
                                }
                                if gap > 0.5 * scale {
                                    let along = ta[0] * dx + ta[1] * dy;
                                    let lateral = (ta[0] * dy - ta[1] * dx).abs();
                                    let lateral_lim = if dot_tt >= 0.94 {
                                        (2.2 * scale).max(0.35 * gap)
                                    } else {
                                        (1.6 * scale).max(0.30 * gap)
                                    };
                                    if along < -1.2 * scale || lateral > lateral_lim {
                                        continue;
                                    }
                                }
                                let ax = ta[0] + tb[0];
                                let ay = ta[1] + tb[1];
                                let al = ax.hypot(ay);
                                let axis = if al < 1e-6 { ta } else { [ax / al, ay / al] };
                                let mid = [0.5 * (pa[0] + pb[0]), 0.5 * (pa[1] + pb[1])];
                                if !has_transverse_witness(i, j, mid, axis) {
                                    continue;
                                }
                                let score = gap + 4.0 * scale * (1.0 - dot_tt);
                                candidates.push((score, i, is_end_a, j, is_end_b, gap, false));
                            }
                        }
                    }
                }

                // Oblique curved-`撇` crossing reconnection (e.g. `女字底` split across `撇点`'s
                // lower-right `长点`, where the lower-left tail may be traced either forward
                // junction-to-tip (`is_end_b == false`) or reversed tip-to-junction (`is_end_b == true`)).
                let p0_u = si.pts[0];
                let pa = *si.pts.last().unwrap();
                if lens[i] >= 7.0 * scale
                    && p0_u[0] - pa[0] >= 2.5 * scale
                    && p0_u[1] - pa[1] >= 5.5 * scale
                    && let Some(tu) = outward_tangent(&si.pts, true)
                    && (-0.88..=-0.28).contains(&tu[0])
                    && tu[1] <= -0.48
                {
                    let gx0 = ((pa[0] - pie_max_gap) / cell_size).floor() as i32;
                    let gx1 = ((pa[0] + pie_max_gap) / cell_size).floor() as i32;
                    let gy0 = ((pa[1] - pie_max_gap) / cell_size).floor() as i32;
                    let gy1 = ((pa[1] + pie_max_gap) / cell_size).floor() as i32;
                    for gx in gx0..=gx1 {
                        for gy in gy0..=gy1 {
                            let Some(bucket) = end_grid.get(&(gx, gy)) else {
                                continue;
                            };
                            for &(j, is_end_b) in bucket {
                                if j == i || !eligible[j] || lens[j] < 10.0 * scale {
                                    continue;
                                }
                                let sj = &self.strokes[j];
                                if !color_close(si.color, sj.color) {
                                    continue;
                                }
                                let (pb, pfar) = if is_end_b {
                                    (*sj.pts.last().unwrap(), sj.pts[0])
                                } else {
                                    (sj.pts[0], *sj.pts.last().unwrap())
                                };
                                let dx = pb[0] - pa[0];
                                let dy = pb[1] - pa[1];
                                let gap = dx.hypot(dy);
                                if !(gap.is_finite()
                                    && gap <= pie_max_gap
                                    && (-8.2 * scale..=-2.0 * scale).contains(&dx)
                                    && (-4.0 * scale..=1.2 * scale).contains(&dy)
                                    && pfar[0].is_finite()
                                    && pfar[1].is_finite()
                                    && pfar[0] - pb[0] <= -9.0 * scale
                                    && pfar[1] - pb[1] <= -3.5 * scale)
                                {
                                    continue;
                                }
                                let Some(tl_out) = outward_tangent(&sj.pts, is_end_b) else {
                                    continue;
                                };
                                let tl = [-tl_out[0], -tl_out[1]];
                                if tl[0] > -0.45 || !(-0.88..=-0.20).contains(&tl[1]) {
                                    continue;
                                }
                                let dot_tt = tu[0] * tl[0] + tu[1] * tl[1];
                                let cross = tu[0] * tl[1] - tu[1] * tl[0];
                                let along = tu[0] * dx + tu[1] * dy;
                                if dot_tt < 0.90 || cross > 0.08 || along < 1.5 * scale {
                                    continue;
                                }
                                let ax = tu[0] + tl[0];
                                let ay = tu[1] + tl[1];
                                let al = ax.hypot(ay);
                                let axis = if al < 1e-6 { tu } else { [ax / al, ay / al] };
                                let mid = [0.5 * (pa[0] + pb[0]), 0.5 * (pa[1] + pb[1])];
                                if !has_oblique_backslash_witness(i, j, mid, axis) {
                                    continue;
                                }
                                let score = gap + 4.0 * scale * (1.0 - dot_tt);
                                candidates.push((score, i, true, j, is_end_b, gap, true));
                            }
                        }
                    }
                }
            }
            if candidates.is_empty() {
                break;
            }
            candidates.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut used = vec![false; n];
            let mut drop = vec![false; n];
            let mut merged_any = false;
            for (_, i, is_end_a, j, is_end_b, gap, is_curved_pie) in candidates {
                if used[i] || used[j] {
                    continue;
                }
                used[i] = true;
                used[j] = true;
                let mut a_pts = std::mem::take(&mut self.strokes[i].pts);
                let mut b_pts = std::mem::take(&mut self.strokes[j].pts);
                if !is_end_a {
                    a_pts.reverse();
                }
                if is_end_b {
                    b_pts.reverse();
                }
                if gap <= 1e-4 && !b_pts.is_empty() {
                    a_pts.extend_from_slice(&b_pts[1..]);
                } else {
                    a_pts.extend(b_pts);
                }
                if !is_curved_pie
                    && let (Some(&[x0, y0]), Some(&[x1, y1])) = (a_pts.first(), a_pts.last())
                {
                    let adx = (x0 - x1).abs();
                    let ady = (y0 - y1).abs();
                    let is_pie = y1 < y0 && x1 < x0 && is_tapered_pie_mm(&a_pts);
                    let flip_h = ady <= adx * 0.25 && x1 < x0 && !is_pie;
                    let flip_v = (x1 - x0).abs() <= (y1 - y0) * 0.35 && y1 > y0;
                    let flip_br_tl = x0 - x1 >= 2.5 * scale && y1 - y0 >= 2.5 * scale;
                    if flip_h || flip_v || flip_br_tl {
                        a_pts.reverse();
                    }
                }
                self.strokes[i].pts = a_pts;
                drop[j] = true;
                merged_any = true;
            }
            if !merged_any {
                break;
            }
            let mut idx = 0;
            self.strokes.retain(|_| {
                let keep = !drop[idx];
                idx += 1;
                keep
            });
        }
        Ok(())
    }

    // Split fused upper-left `┌` strokes (`区`/`医`/`匹`, never a single calligraphic
    // stroke) into left-to-right `top_bar` + top-to-bottom `left_stem`, and split
    // `└` strokes into `left_vert` + `bottom_seal` ONLY when paired with a matching
    // `┐` stroke in the same 4-wall `口`/`囗` box (`回`/`圆`). Unpaired `竖折` strokes
    // in `匚` (`区`/`匠`/`匹`) and `凵` (`凶`/`画`) remain intact.
    fn canonicalize_kai_frames(&mut self, cancel: &Cancellation) -> Result<()> {
        let height_mm = self.height_mm;
        let bbox_down = |pts: &[[f64; 2]]| -> (f64, f64, f64, f64) {
            let (mut l, mut t, mut r, mut b) = (
                f64::INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
            );
            for &[x, y] in pts {
                let yd = height_mm - y;
                l = l.min(x);
                t = t.min(yd);
                r = r.max(x);
                b = b.max(yd);
            }
            (l, t, r, b)
        };
        let eligible_box =
            |w: f64, h: f64| -> bool { w >= 1.6 && h >= 1.6 && (0.38..=2.2).contains(&(w / h)) };
        let nearest_interior = |pts: &[[f64; 2]], tx: f64, ty: f64| -> Option<(usize, f64)> {
            if pts.len() < 3 {
                return None;
            }
            pts[1..pts.len() - 1]
                .iter()
                .enumerate()
                .map(|(off, &[x, y])| {
                    let yd = height_mm - y;
                    (off + 1, (x - tx).hypot(yd - ty))
                })
                .min_by(|a, b| a.1.total_cmp(&b.1))
        };

        // Pass A: split fused 3-wall rectangular polylines (`⊐`, `冂`, `⊏`, `凵`)
        // into their canonical 2-stroke human forms before collecting `┐` boxes.
        let mut total_points: usize = self.strokes.iter().map(|s| s.pts.len()).sum();
        let total_a = self.strokes.len();
        let old_a = std::mem::take(&mut self.strokes);
        let mut mid = Vec::with_capacity(total_a);
        for (idx, s) in old_a.into_iter().enumerate() {
            if idx % 1024 == 0 {
                cancel.check()?;
            }
            let remaining = total_a - idx;
            let can_split = s.kind == Kind::Centerline
                && !s.closed
                && s.pts.len() >= 4
                && mid.len() + remaining < MAX_STROKES
                && total_points < MAX_POINTS;
            if !can_split {
                mid.push(s);
                continue;
            }
            let (l, t, r, b) = bbox_down(&s.pts);
            let (w, h) = (r - l, b - t);
            if !eligible_box(w, h) {
                mid.push(s);
                continue;
            }
            let tol = 0.24 * w.min(h);
            let ctol = 0.14 * w.min(h);
            let p0 = [s.pts[0][0], height_mm - s.pts[0][1]];
            let p1 = [
                s.pts.last().unwrap()[0],
                height_mm - s.pts.last().unwrap()[1],
            ];
            let near = |p: [f64; 2], tx: f64, ty: f64| (p[0] - tx).hypot(p[1] - ty) <= tol;
            let on_top = |_x: f64, yd: f64| yd <= t + 0.26 * h;
            let on_bot = |_x: f64, yd: f64| yd >= b - 0.26 * h;
            let on_left = |x: f64, _yd: f64| x <= l + 0.26 * w;
            let on_right = |x: f64, _yd: f64| x >= r - 0.26 * w;
            type Polyline = Vec<[f64; 2]>;
            let split_oriented = |pts: &[[f64; 2]],
                                  start_target: [f64; 2],
                                  corner: [f64; 2],
                                  other_corner: [f64; 2],
                                  other_before: bool|
             -> Option<(Polyline, Polyline)> {
                let first_d = (p0[0] - start_target[0]).hypot(p0[1] - start_target[1]);
                let last_d = (p1[0] - start_target[0]).hypot(p1[1] - start_target[1]);
                let mut ordered = pts.to_vec();
                if last_d < first_d {
                    ordered.reverse();
                }
                let (k_c, d_c) = nearest_interior(&ordered, corner[0], corner[1])?;
                let (k_o, d_o) = nearest_interior(&ordered, other_corner[0], other_corner[1])?;
                let ordered_ok = if other_before { k_o < k_c } else { k_c < k_o };
                if d_c > ctol || d_o > ctol || !ordered_ok || k_c == 0 || k_c + 1 >= ordered.len() {
                    return None;
                }
                let first = ordered[..=k_c].to_vec();
                let second = ordered[k_c..].to_vec();
                Some((first, second))
            };
            let pts_all = |pts: &[[f64; 2]], pred: &dyn Fn(f64, f64) -> bool| -> bool {
                pts.iter().all(|&[x, y]| pred(x, height_mm - y))
            };
            let emit_pair = |mid: &mut Vec<Stroke>,
                             first: Vec<[f64; 2]>,
                             second: Vec<[f64; 2]>,
                             color: [u8; 3]| {
                mid.push(Stroke {
                    pts: first,
                    closed: false,
                    kind: Kind::Centerline,
                    pressure: Vec::new(),
                    is_dot_dab: false,
                    color,
                    widths: None,
                });
                mid.push(Stroke {
                    pts: second,
                    closed: false,
                    kind: Kind::Centerline,
                    pressure: Vec::new(),
                    is_dot_dab: false,
                    color,
                    widths: None,
                });
            };

            // `⊐` (endpoints TL & BL, interior TR -> BR) -> `┐` (TL->TR->BR) + `一` (BL->BR).
            if ((near(p0, l, t) && near(p1, l, b)) || (near(p0, l, b) && near(p1, l, t)))
                && pts_all(&s.pts, &|x, yd| {
                    on_top(x, yd) || on_right(x, yd) || on_bot(x, yd)
                })
                && let Some((tr_fold, mut bot)) =
                    split_oriented(&s.pts, [l, t], [r, b], [r, t], true)
            {
                if bot.last().unwrap()[0] < bot[0][0] {
                    bot.reverse();
                }
                emit_pair(&mut mid, tr_fold, bot, s.color);
                total_points += 1;
                continue;
            }
            // `冂` (endpoints BL & BR, mid-right leg e.g. `眼`, or inward bottom-right hook tip
            // like `周`/`内`) -> `丨`/`竖撇` (TL->BL) + `┐`/`横折钩` (TL->TR->BR/Hook).
            let near_bl = |p: [f64; 2]| p[0] <= l + 0.26 * w && p[1] >= b - 0.22 * h;
            let near_right_or_hook = |p: [f64; 2]| {
                (p[0] >= r - 0.26 * w && p[1] >= t + 0.30 * h)
                    || (p[0] >= l + 0.52 * w && p[1] >= b - 0.26 * h)
            };
            if (near_bl(p0) && near_right_or_hook(p1)) || (near_right_or_hook(p0) && near_bl(p1)) {
                let mut ordered = s.pts.clone();
                if near_bl(p1) && !near_bl(p0) {
                    ordered.reverse();
                }
                if ordered.len() >= 4
                    && let Some((k_tl, xc_tl, yc_tl)) = ordered[1..ordered.len() - 1]
                        .iter()
                        .enumerate()
                        .filter_map(|(off, &[x, y])| {
                            let yd = height_mm - y;
                            (x <= l + 0.38 * w && yd <= t + 0.24 * h).then_some((off + 1, x, yd))
                        })
                        .min_by(|a, b| {
                            let sa = (a.2 - t) + 0.35 * (a.1 - l);
                            let sb = (b.2 - t) + 0.35 * (b.1 - l);
                            sa.total_cmp(&sb)
                        })
                    && k_tl + 2 < ordered.len()
                    && let Some((k_tr, xc_tr, _)) = ordered[k_tl + 1..ordered.len() - 1]
                        .iter()
                        .enumerate()
                        .filter_map(|(off, &[x, y])| {
                            let yd = height_mm - y;
                            (x >= r - 0.24 * w && yd <= t + 0.26 * h).then_some((
                                k_tl + 1 + off,
                                x,
                                yd,
                            ))
                        })
                        .min_by(|a, b| {
                            let sa = (a.2 - t) + 0.35 * (r - a.1);
                            let sb = (b.2 - t) + 0.35 * (r - b.1);
                            sa.total_cmp(&sb)
                        })
                    && xc_tr - xc_tl >= 0.45 * w
                    && b - yc_tl >= 0.68 * h
                {
                    let left_ok = ordered[..=k_tl].iter().all(|&[x, _]| x <= xc_tl + 0.08 * w);
                    let top_ok = ordered[k_tl..=k_tr].iter().all(|&[x, y]| {
                        let yd = height_mm - y;
                        yd <= t + 0.28 * h && x >= xc_tl - 0.06 * w
                    });
                    let right_pts = &ordered[k_tr..];
                    let has_right_wall = right_pts
                        .iter()
                        .any(|&[x, y]| x >= r - 0.22 * w && height_mm - y >= t + 0.30 * h);
                    let right_ok = has_right_wall
                        && right_pts.iter().all(|&[x, y]| {
                            let yd = height_mm - y;
                            x >= r - 0.26 * w || (x >= l + 0.50 * w && yd >= b - 0.26 * h)
                        });
                    if left_ok && top_ok && right_ok {
                        let mut left_v = ordered[..=k_tl].to_vec();
                        let tr_fold = ordered[k_tl..].to_vec();
                        if left_v.last().unwrap()[1] > left_v[0][1] {
                            left_v.reverse();
                        }
                        emit_pair(&mut mid, left_v, tr_fold, s.color);
                        total_points += 1;
                        continue;
                    }
                }
            }
            // `⊏` (endpoints TR & BR, interior TL -> BL) -> `一` (TL->TR) + `∟` (TL->BL->BR).
            if ((near(p0, r, t) && near(p1, r, b)) || (near(p0, r, b) && near(p1, r, t)))
                && pts_all(&s.pts, &|x, yd| {
                    on_top(x, yd) || on_left(x, yd) || on_bot(x, yd)
                })
                && let Some((mut top_b, bot_fold)) =
                    split_oriented(&s.pts, [r, t], [l, t], [l, b], false)
            {
                if top_b.last().unwrap()[0] < top_b[0][0] {
                    top_b.reverse();
                }
                emit_pair(&mut mid, top_b, bot_fold, s.color);
                total_points += 1;
                continue;
            }
            // `凵`-fused (endpoints TL & TR, interior BL -> BR) -> `∟` (TL->BL->BR) + `丨` (TR->BR).
            if ((near(p0, l, t) && near(p1, r, t)) || (near(p0, r, t) && near(p1, l, t)))
                && pts_all(&s.pts, &|x, yd| {
                    on_left(x, yd) || on_bot(x, yd) || on_right(x, yd)
                })
                && let Some((u_fold, mut right_v)) =
                    split_oriented(&s.pts, [l, t], [r, b], [l, b], true)
            {
                if right_v.last().unwrap()[1] > right_v[0][1] {
                    right_v.reverse();
                }
                emit_pair(&mut mid, u_fold, right_v, s.color);
                total_points += 1;
                continue;
            }
            // Open-right 4-wall C-frame (`追` inner box: BR -> BL -> TL -> TR -> MR) ->
            // `丨` (TL->BL) + `┐` (TL->TR->MR) + `一` (BL->BR).
            let is_mid_right =
                |p: [f64; 2]| p[0] >= r - 0.26 * w && p[1] >= t + 0.18 * h && p[1] <= b - 0.20 * h;
            if mid.len() + remaining + 1 < MAX_STROKES
                && total_points + 1 < MAX_POINTS
                && ((near(p0, r, b) && is_mid_right(p1)) || (is_mid_right(p0) && near(p1, r, b)))
                && pts_all(&s.pts, &|x, yd| {
                    on_bot(x, yd) || on_left(x, yd) || on_top(x, yd) || on_right(x, yd)
                })
            {
                let mut ordered = s.pts.clone();
                if near(p1, r, b) && !near(p0, r, b) {
                    ordered.reverse();
                }
                if let (Some((k_bl, d_bl)), Some((k_tl, d_tl)), Some((k_tr, d_tr))) = (
                    nearest_interior(&ordered, l, b),
                    nearest_interior(&ordered, l, t),
                    nearest_interior(&ordered, r, t),
                ) && d_bl.max(d_tl).max(d_tr) <= 0.25 * w.min(h)
                    && 0 < k_bl
                    && k_bl < k_tl
                    && k_tl < k_tr
                    && k_tr + 1 < ordered.len()
                {
                    let mut bottom_bar = ordered[..=k_bl].to_vec();
                    let mut left_v = ordered[k_bl..=k_tl].to_vec();
                    let tr_fold = ordered[k_tl..].to_vec();
                    if bottom_bar.last().unwrap()[0] < bottom_bar[0][0] {
                        bottom_bar.reverse();
                    }
                    if left_v.last().unwrap()[1] > left_v[0][1] {
                        left_v.reverse();
                    }
                    emit_pair(&mut mid, left_v, tr_fold, s.color);
                    mid.push(Stroke {
                        pts: bottom_bar,
                        closed: false,
                        kind: Kind::Centerline,
                        pressure: Vec::new(),
                        is_dot_dab: false,
                        color: s.color,
                        widths: None,
                    });
                    total_points += 2;
                    continue;
                }
            }
            mid.push(s);
        }
        self.strokes = mid;

        let mut tr_boxes: Vec<([f64; 4], [u8; 3])> = Vec::new();
        for (idx, s) in self.strokes.iter().enumerate() {
            if idx % 1024 == 0 {
                cancel.check()?;
            }
            if s.kind != Kind::Centerline || s.closed || s.pts.len() < 3 {
                continue;
            }
            let (l, t, r, b) = bbox_down(&s.pts);
            let (w, h) = (r - l, b - t);
            if !eligible_box(w, h) {
                continue;
            }
            let on_tr = s.pts.iter().all(|&[x, y]| {
                let yd = height_mm - y;
                yd <= t + 0.26 * h || x >= r - 0.26 * w
            });
            if !on_tr {
                continue;
            }
            let Some((_, corner_d)) = nearest_interior(&s.pts, r, t) else {
                continue;
            };
            if corner_d > 0.24 * w.min(h) {
                continue;
            }
            let p0 = [s.pts[0][0], height_mm - s.pts[0][1]];
            let p1 = [
                s.pts.last().unwrap()[0],
                height_mm - s.pts.last().unwrap()[1],
            ];
            let near_tl = |p: [f64; 2]| p[0] <= l + 0.24 * w && p[1] <= t + 0.24 * h;
            let near_br = |p: [f64; 2]| p[0] >= r - 0.24 * w && p[1] >= b - 0.24 * h;
            if (near_tl(p0) && near_br(p1)) || (near_br(p0) && near_tl(p1)) {
                tr_boxes.push(([l, t, r, b], s.color));
            }
        }

        let total = self.strokes.len();
        let old = std::mem::take(&mut self.strokes);
        let mut out = Vec::with_capacity(total);
        for (idx, s) in old.into_iter().enumerate() {
            if idx % 1024 == 0 {
                cancel.check()?;
            }
            let remaining = total - idx;
            let can_split = s.kind == Kind::Centerline
                && !s.closed
                && s.pts.len() >= 3
                && out.len() + remaining < MAX_STROKES
                && total_points < MAX_POINTS;
            if !can_split {
                out.push(s);
                continue;
            }
            let (l, t, r, b) = bbox_down(&s.pts);
            let (w, h) = (r - l, b - t);
            if !eligible_box(w, h) {
                out.push(s);
                continue;
            }
            let p0 = [s.pts[0][0], height_mm - s.pts[0][1]];
            let p1 = [
                s.pts.last().unwrap()[0],
                height_mm - s.pts.last().unwrap()[1],
            ];
            let arm_span = |arm: &[[f64; 2]]| -> (f64, f64) {
                let a = arm[0];
                let z = *arm.last().unwrap();
                ((z[0] - a[0]).abs(), (z[1] - a[1]).abs())
            };

            // Rule K1: upper-left `┌` (vertical `匚` and leftward-flaring `竖撇` frames
            // like `厂`/`广`/`疒`/`斤`) -> `top_bar` (TL->TR) + `left_stem` (TL->BL).
            let near_tr = |p: [f64; 2]| p[0] >= r - 0.18 * w && p[1] <= t + 0.26 * h;
            let near_bl = |p: [f64; 2]| p[0] <= l + 0.24 * w && p[1] >= b - 0.18 * h;
            if ((near_tr(p0) && near_bl(p1)) || (near_bl(p0) && near_tr(p1)))
                && let Some((k, xc, yc)) = s.pts[1..s.pts.len() - 1]
                    .iter()
                    .enumerate()
                    .filter_map(|(off, &[x, y])| {
                        let yd = height_mm - y;
                        (x <= l + 0.42 * w && yd <= t + 0.22 * h).then_some((off + 1, x, yd))
                    })
                    .min_by(|a, b| {
                        let sa = (a.2 - t) + 0.35 * (a.1 - l);
                        let sb = (b.2 - t) + 0.35 * (b.1 - l);
                        sa.total_cmp(&sb)
                    })
            {
                let a = s.pts[..=k].to_vec();
                let z = s.pts[k..].to_vec();
                let (mut top_bar, mut left_stem) = if near_tr(p0) { (a, z) } else { (z, a) };
                let corridors_ok = r - xc >= 0.48 * w
                    && b - yc >= 0.72 * h
                    && top_bar
                        .iter()
                        .all(|&[x, y]| height_mm - y <= t + 0.28 * h && x >= xc - 0.06 * w)
                    && left_stem.iter().all(|&[x, _]| x <= xc + 0.08 * w);
                if corridors_ok {
                    if top_bar.last().unwrap()[0] < top_bar[0][0] {
                        top_bar.reverse();
                    }
                    if left_stem.last().unwrap()[1] > left_stem[0][1] {
                        left_stem.reverse();
                    }
                    out.push(Stroke {
                        pts: top_bar,
                        closed: false,
                        kind: Kind::Centerline,
                        pressure: Vec::new(),
                        is_dot_dab: false,
                        color: s.color,
                        widths: None,
                    });
                    out.push(Stroke {
                        pts: left_stem,
                        closed: false,
                        kind: Kind::Centerline,
                        pressure: Vec::new(),
                        is_dot_dab: false,
                        color: s.color,
                        widths: None,
                    });
                    total_points += 1;
                    continue;
                }
            }

            // Rule K2: lower-left `└` paired with a matching `┐` -> `left_vert` (TL->BL) + `bottom_seal` (BL->BR).
            let on_bl = s.pts.iter().all(|&[x, y]| {
                let yd = height_mm - y;
                x <= l + 0.26 * w || yd >= b - 0.26 * h
            });
            if on_bl
                && let Some((k, corner_d)) = nearest_interior(&s.pts, l, b)
                && corner_d <= 0.24 * w.min(h)
            {
                let near_tl = |p: [f64; 2]| p[0] <= l + 0.24 * w && p[1] <= t + 0.24 * h;
                let near_br = |p: [f64; 2]| p[0] >= r - 0.24 * w && p[1] >= b - 0.24 * h;
                let paired = tr_boxes.iter().any(|&([tx0, ty0, tx1, ty1], color)| {
                    color == s.color
                        && (tx0 - l).abs() <= 0.25 * w
                        && (ty0 - t).abs() <= 0.25 * h
                        && (tx1 - r).abs() <= 0.25 * w
                        && (ty1 - b).abs() <= 0.25 * h
                });
                if paired && ((near_tl(p0) && near_br(p1)) || (near_br(p0) && near_tl(p1))) {
                    let mut a = s.pts[..=k].to_vec();
                    let mut z = s.pts[k..].to_vec();
                    let (ax, ay) = arm_span(&a);
                    let (zx, zy) = arm_span(&z);
                    let (mut left_vert, mut bottom_seal) = if ay * zx >= ax * zy {
                        (a, z)
                    } else {
                        std::mem::swap(&mut a, &mut z);
                        (a, z)
                    };
                    if left_vert.last().unwrap()[1] > left_vert[0][1] {
                        left_vert.reverse();
                    }
                    if bottom_seal.last().unwrap()[0] < bottom_seal[0][0] {
                        bottom_seal.reverse();
                    }
                    out.push(Stroke {
                        pts: left_vert,
                        closed: false,
                        kind: Kind::Centerline,
                        pressure: Vec::new(),
                        is_dot_dab: false,
                        color: s.color,
                        widths: None,
                    });
                    out.push(Stroke {
                        pts: bottom_seal,
                        closed: false,
                        kind: Kind::Centerline,
                        pressure: Vec::new(),
                        is_dot_dab: false,
                        color: s.color,
                        widths: None,
                    });
                    total_points += 1;
                    continue;
                }
            }

            out.push(s);
        }
        self.strokes = out;
        Ok(())
    }
}

fn native_stroke_pressure(pts: &[[f64; 2]], closed: bool) -> Vec<u8> {
    let n = pts.len();
    if n == 0 {
        return Vec::new();
    }
    let to_u8 = |p: f64| (p * 255.0).round().clamp(64.0, 255.0) as u8;
    if closed || (pts.first() == pts.last() && n >= 4) {
        return vec![to_u8(0.90); n];
    }
    let mut cum = Vec::with_capacity(n);
    cum.push(0.0_f64);
    for w in pts.windows(2) {
        let seg = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        cum.push(cum.last().copied().unwrap_or(0.0) + seg);
    }
    let total = *cum.last().unwrap_or(&0.0);
    if n == 1 || !total.is_finite() || total < 0.35 {
        return vec![to_u8(0.86); n];
    }
    if n == 2 {
        return if total < 1.5 {
            vec![to_u8(0.90), to_u8(0.88)]
        } else {
            vec![to_u8(0.88), to_u8(0.82)]
        };
    }
    let entry_mm = 1.2_f64.min(0.28 * total);
    let exit_mm = 1.6_f64.min(0.34 * total);
    let p_mid = if total < 1.5 {
        0.88 + 0.07 * (total / 1.5)
    } else {
        0.95
    };
    let smooth = |t: f64| {
        let u = t.clamp(0.0, 1.0);
        u * u * (3.0 - 2.0 * u)
    };
    let mut raw = Vec::with_capacity(n);
    for &s in &cum {
        let p = if s < entry_mm && entry_mm > 1e-6 {
            0.68 + (p_mid - 0.68) * smooth(s / entry_mm)
        } else if total - s < exit_mm && exit_mm > 1e-6 {
            0.58 + (p_mid - 0.58) * smooth((total - s) / exit_mm)
        } else {
            p_mid
        };
        raw.push(to_u8(p));
    }
    raw
}

// Recognize an axis-aligned rectangular closed loop (e.g. 汉字 `口` / `囗`)
// and decompose it into three human strokes: left vertical (top->bottom),
// top-right fold (left->right->bottom), and bottom closing bar (left->right).
// Round/oval loops (`0`, `o`, `。`) have fill ratio ~pi/4 (~0.785) and are rejected.
fn decompose_rect_box(ring: &[[f64; 2]], area2: f64, scale: f64) -> Option<[Vec<[f64; 2]>; 3]> {
    let m = ring.len();
    if m < 12 {
        return None;
    }
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    );
    for &[x, y] in ring {
        min_x = min_x.min(x);
        min_y = min_y.min(y);
        max_x = max_x.max(x);
        max_y = max_y.max(y);
    }
    let w = max_x - min_x;
    let h = max_y - min_y;
    if w * scale < 1.6 || h * scale < 1.6 || h < 1e-6 || !(0.45..=2.2).contains(&(w / h)) {
        return None;
    }
    let fill = (0.5 * area2.abs()) / (w * h);
    if fill < 0.845 {
        return None;
    }
    // Orient clockwise in Y-down pixel coordinates: TL -> TR -> BR -> BL -> TL.
    let mut cw = ring.to_vec();
    if area2 < 0.0 {
        cw.reverse();
    }
    let nearest = |tx: f64, ty: f64| -> (usize, f64) {
        cw.iter()
            .enumerate()
            .map(|(i, p)| (i, (p[0] - tx).hypot(p[1] - ty)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap()
    };
    let (tl, d_tl) = nearest(min_x, min_y);
    let (tr, d_tr) = nearest(max_x, min_y);
    let (br, d_br) = nearest(max_x, max_y);
    let (bl, d_bl) = nearest(min_x, max_y);
    let max_corner = 0.22 * w.min(h);
    if d_tl.max(d_tr).max(d_br).max(d_bl) > max_corner {
        return None;
    }
    if tl == tr || tr == br || br == bl || bl == tl {
        return None;
    }
    if (tr + m - tl) % m >= (br + m - tl) % m || (br + m - tl) % m >= (bl + m - tl) % m {
        return None;
    }
    let slice_cw = |from: usize, to: usize| -> Vec<[f64; 2]> {
        let mut out = Vec::new();
        let mut idx = from;
        for _ in 0..=m {
            out.push(cw[idx]);
            if idx == to {
                break;
            }
            idx = (idx + 1) % m;
        }
        out
    };
    // 1. Left vertical (TL -> BL downward = reverse of CW BL -> TL).
    let mut left_vert = slice_cw(bl, tl);
    left_vert.reverse();
    // 2. Top-right fold (CW TL -> TR -> BR).
    let top_right = slice_cw(tl, br);
    // 3. Bottom closing bar (BL -> BR left-to-right = reverse of CW BR -> BL).
    let mut bottom_bar = slice_cw(br, bl);
    bottom_bar.reverse();
    Some([left_vert, top_right, bottom_bar])
}

fn sample_stroke_color(ink: &RgbaImage, pts: &[[f64; 2]], scale: f64, height_mm: f64) -> [u8; 3] {
    let (w, h) = (ink.width() as i32, ink.height() as i32);
    let mut best_a = 0u8;
    let mut best_rgb = [0u8, 0, 0];
    let mut sample = |x_mm: f64, y_mm: f64| {
        let px = (x_mm / scale).round() as i32;
        let py = ((height_mm - y_mm) / scale).round() as i32;
        for dy in -1..=1 {
            for dx in -1..=1 {
                let (nx, ny) = (px + dx, py + dy);
                if (0..w).contains(&nx) && (0..h).contains(&ny) {
                    let p = ink[(nx as u32, ny as u32)];
                    if p[3] > best_a {
                        best_a = p[3];
                        best_rgb = [p[0], p[1], p[2]];
                    }
                }
            }
        }
    };
    for p in pts {
        sample(p[0], p[1]);
    }
    for pair in pts.windows(2) {
        sample(
            0.5 * (pair[0][0] + pair[1][0]),
            0.5 * (pair[0][1] + pair[1][1]),
        );
    }
    best_rgb
}

fn pen_jitter_distance(pen: [u8; 3], sample: [u8; 3]) -> Option<u32> {
    let [pr, pg, pb] = pen.map(i32::from);
    let [r, g, b] = sample.map(i32::from);
    let (dr, dg, db) = (r - pr, g - pg, b - pb);
    let candidates = [
        dr,
        dg,
        db,
        (dr + dg + db) / 3,
        (dr.min(dg).min(db) + dr.max(dg).max(db)) / 2,
    ];
    candidates
        .into_iter()
        .map(|d| d.clamp(-96, 96))
        .filter_map(|delta| {
            let pred = [
                (pr + delta).clamp(0, 255),
                (pg + delta).clamp(0, 255),
                (pb + delta).clamp(0, 255),
            ];
            let err = (r - pred[0])
                .abs()
                .max((g - pred[1]).abs())
                .max((b - pred[2]).abs());
            (err <= 10).then_some((err as u32) * 256 + delta.unsigned_abs())
        })
        .min()
}

fn coalesce_pen_colors(strokes: &mut [Stroke], known_pens: &[[u8; 3]]) {
    let mut palette: Vec<[u8; 3]> = Vec::new();
    for &c in known_pens {
        if !palette.contains(&c) {
            palette.push(c);
        }
    }
    for stroke in strokes.iter() {
        if stroke.kind == Kind::Native && !palette.contains(&stroke.color) {
            palette.push(stroke.color);
        }
    }
    let mut freq: std::collections::HashMap<[u8; 3], usize> = std::collections::HashMap::new();
    for stroke in strokes.iter().filter(|s| s.kind != Kind::Native) {
        *freq.entry(stroke.color).or_default() += 1;
    }
    let mut ranked: Vec<([u8; 3], usize)> = freq.into_iter().collect();
    ranked.sort_by_key(|&(rgb, count)| (std::cmp::Reverse(count), rgb));
    for (rgb, _) in ranked {
        if !palette
            .iter()
            .any(|&pen| pen_jitter_distance(pen, rgb).is_some())
        {
            palette.push(rgb);
        }
    }
    for stroke in strokes.iter_mut().filter(|s| s.kind != Kind::Native) {
        if let Some(best) = palette
            .iter()
            .copied()
            .filter_map(|pen| pen_jitter_distance(pen, stroke.color).map(|score| (score, pen)))
            .min_by_key(|&(score, pen)| (score, pen))
            .map(|(_, pen)| pen)
        {
            stroke.color = best;
        }
    }
}

fn avg_ink_width(ink: &RgbaImage, stride: usize, line: &[usize], start: usize, end: usize) -> f64 {
    let n = line.len();
    if n < 2 || start >= end || end > n {
        return 0.0;
    }
    let (w, h) = (ink.width() as i32, ink.height() as i32);
    let pos = |idx: usize| ((idx % stride) as f64 - 1.0, (idx / stride) as f64 - 1.0);
    let t0 = pos(line[start.saturating_sub(1)]);
    let t1 = pos(line[end.min(n - 1)]);
    let len = (t1.0 - t0.0).hypot(t1.1 - t0.1);
    if len < 1e-6 {
        return 0.0;
    }
    let (nx, ny) = (-(t1.1 - t0.1) / len, (t1.0 - t0.0) / len);
    let alpha_at = |x: f64, y: f64| -> u8 {
        let px = x.round() as i32;
        let py = y.round() as i32;
        if px >= 0 && px < w && py >= 0 && py < h {
            ink[(px as u32, py as u32)][3]
        } else {
            0
        }
    };
    let slice = &line[start..end];
    let mut total = 0.0;
    for &idx in slice {
        let (cx, cy) = pos(idx);
        let center_a = alpha_at(cx, cy);
        if center_a == 0 {
            continue;
        }
        let mut span = f64::from(center_a) / 255.0;
        for sign in [-1.0_f64, 1.0] {
            for step in 1..=32 {
                let d = step as f64 * 0.5 * sign;
                let a = alpha_at(cx + nx * d, cy + ny * d);
                if a < 32 {
                    break;
                }
                span += f64::from(a) / 255.0 * 0.5;
            }
        }
        total += span;
    }
    total / slice.len() as f64
}

fn endpoint_ink_width(
    ink: &RgbaImage,
    stride: usize,
    line: &[usize],
    window: usize,
    from_end: bool,
) -> f64 {
    let n = line.len();
    if from_end {
        avg_ink_width(ink, stride, line, n.saturating_sub(window), n)
    } else {
        avg_ink_width(ink, stride, line, 0, window.min(n))
    }
}

fn mid_ink_width(ink: &RgbaImage, stride: usize, line: &[usize]) -> f64 {
    let n = line.len();
    let start = n / 3;
    let end = (2 * n / 3).max(start + 1).min(n);
    avg_ink_width(ink, stride, line, start, end)
}

// Emit all but the final vertex. Limit each Douglas–Peucker pass to 64 edges
// so a noisy, very long stroke cannot cause unbounded recursion or quadratic work.
fn simplify(points: &[[f64; 2]], output: &mut Vec<[f64; 2]>) {
    simplify_at(points, output, 0.45)
}

fn simplify_at(points: &[[f64; 2]], output: &mut Vec<[f64; 2]>, tolerance: f64) {
    if points.len() > 65 {
        for start in (0..points.len() - 1).step_by(64) {
            simplify_at(
                &points[start..=(start + 64).min(points.len() - 1)],
                output,
                tolerance,
            );
        }
        return;
    }
    let [x, y] = points[0];
    let [u, v] = points[points.len() - 1];
    let (dx, dy) = (u - x, v - y);
    let mut furthest = 0;
    let mut max = tolerance.powi(2);
    for (i, &[a, b]) in points.iter().enumerate().skip(1).take(points.len() - 2) {
        let t =
            (((a - x) * dx + (b - y) * dy) / (dx * dx + dy * dy).max(f64::EPSILON)).clamp(0., 1.);
        let dist = (a - x - t * dx).powi(2) + (b - y - t * dy).powi(2);
        if dist > max {
            max = dist;
            furthest = i;
        }
    }
    if furthest == 0 {
        output.push(points[0]);
    } else {
        simplify_at(&points[..=furthest], output, tolerance);
        simplify_at(&points[furthest..], output, tolerance);
    }
}

#[cfg(test)]
mod contrast_tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn rounded_taps_survive_writerstudio_at_the_pixel_edges() {
        // 5.0025 and 5.0035 both format to 5.003 on the default machine.
        assert!(collapses(&[[5.0025, 5.], [5.0035, 5.]], 10.));
        assert!(!collapses(&[[5., 5.], [5.0006, 5.]], 10.));
        assert!(!collapses(&[[5., 5.], [5., 5.002], [5., 5.]], 10.));
        let ink = RgbaImage::new(1000, 1000);
        let mut lines = crate::render::plotter::Lines::default();
        // One vanishes in the project, the other only in G-code.
        lines.strokes.push(vec![(0., 0.), (0.001, 0.001)]);
        lines.strokes.push(vec![(999., 999.), (998.96, 999.)]);
        let page = trace_page(
            &ink,
            10.,
            Pen::default(),
            lines,
            255,
            255,
            None,
            &[],
            &Cancellation::default(),
        )
        .unwrap();
        assert_eq!(page.native_strokes(), 2);
        for s in &page.strokes {
            assert_eq!(s.pts.len(), 2);
            let [x, y] = s.pts[0];
            let [u, v] = s.pts[1];
            assert!(((u - x).abs() - 0.001).abs() < 1e-9);
            assert_eq!(y, v);
            assert!(!collapses(&s.pts, page.height_mm));
            let cell = |x: f64| (x * 100.).floor();
            assert_eq!(cell(x), cell(u));
            assert_eq!(cell(x), cell(10. - y));
            assert!(matches!(cell(x) as i32, 0 | 999));
        }
    }

    #[test]
    fn local_recovery_retains_gaps_and_dark_edges_in_scan_order() {
        let mut ink = RgbaImage::new(11, 4);
        for (x, y, a) in [
            (1, 1, 65),
            (2, 1, 60),
            (3, 1, 118),
            (5, 1, 60),
            (6, 1, 200),
            (7, 1, 255),
            (8, 2, 64),
            (9, 2, 1),
        ] {
            ink[(x, y)] = Rgba([0, 0, 0, a]);
        }
        let points = |limit| {
            let g = Grid::new(&ink, 255, limit, &Cancellation::default()).unwrap();
            assert!(g.pixels.iter().all(|&v| v <= 1));
            g.active
                .iter()
                .map(|i| (i % g.stride - 1, i / g.stride - 1))
                .collect::<Vec<_>>()
        };
        assert_eq!(points(255), [(3, 1), (6, 1), (7, 1)]);
        // The diagonal faint pixel touches the dark core. Only a one-pixel
        // fringe would be lost, so its normal boundary is left alone.
        assert_eq!(points(77), [(1, 1), (2, 1), (3, 1), (6, 1), (7, 1)]);
    }

    #[test]
    fn a_faint_span_inside_a_stroke_is_not_a_one_pixel_fringe() {
        let mut ink = RgbaImage::new(12, 4);
        for (x, a) in [255, 184, 210, 39, 65, 42, 131, 133]
            .into_iter()
            .enumerate()
        {
            ink[(x as u32 + 1, 2)] = Rgba([0, 0, 0, a]);
        }
        let grid = Grid::new(&ink, 255, 77, &Cancellation::default()).unwrap();
        assert_eq!(grid.active.len(), 8);
    }

    #[test]
    fn hooked_stem_detector_skips_monotonic_rising_ti() {
        let hooked = [[4.0, 2.2], [5.8, 0.8], [6.0, 8.2]];
        assert!(is_reversed_hooked_stem(&hooked, false, true, 0.1));
        assert!(!is_reversed_hooked_stem(&hooked, true, true, 0.1));

        let rising_ti = [[2.0, 4.0], [4.0, 5.2], [6.0, 6.4]];
        assert!(!is_reversed_hooked_stem(&rising_ti, false, true, 0.1));
    }

    #[test]
    fn native_stroke_pressure_handles_all_edge_cases() {
        assert!(native_stroke_pressure(&[], false).is_empty());
        assert_eq!(native_stroke_pressure(&[[0.0, 0.0]], false), vec![219]);
        assert_eq!(
            native_stroke_pressure(&[[0.0, 0.0], [0.2, 0.0]], false),
            vec![219, 219]
        );
        assert_eq!(
            native_stroke_pressure(&[[0.0, 0.0], [1.0, 0.0]], false),
            vec![230, 224]
        );
        assert_eq!(
            native_stroke_pressure(&[[0.0, 0.0], [5.0, 0.0]], false),
            vec![224, 209]
        );
        assert_eq!(
            native_stroke_pressure(&[[0.0, 0.0], [0.0, 0.0], [0.0, 0.0]], false),
            vec![219, 219, 219]
        );
        assert_eq!(
            native_stroke_pressure(&[[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 0.0]], false),
            vec![230; 4]
        );
        assert_eq!(
            native_stroke_pressure(&[[0.0, 0.0], [f64::NAN, 1.0], [3.0, 0.0]], false),
            vec![219; 3]
        );
        assert_eq!(
            native_stroke_pressure(&[[0.0, 0.0], [f64::INFINITY, 0.0], [3.0, 0.0]], false),
            vec![219; 3]
        );
        let curve: Vec<[f64; 2]> = (0..=12).map(|i| [i as f64 * 0.5, 0.0]).collect();
        let p = native_stroke_pressure(&curve, false);
        assert_eq!(p.len(), curve.len());
        assert_eq!(p[0], 173);
        assert_eq!(*p.last().unwrap(), 148);
        assert!(p.iter().all(|&v| (64..=255).contains(&v)));
        assert!(p[1] > p[0] && p[1] < p[4] && p[4] == 242);
    }

    #[test]
    fn branch_vector_peeks_across_split_twin_junction_without_hijack() {
        let stride = 20usize;
        let idx = |x: usize, y: usize| y * stride + x;
        let mut edges = vec![0u8; stride * 20];
        let mut junction = vec![false; stride * 20];
        let steps: [isize; 8] = [
            -(stride as isize),
            1 - stride as isize,
            1,
            1 + stride as isize,
            stride as isize,
            stride as isize - 1,
            -1,
            -(stride as isize) - 1,
        ];
        let mut connect = |x: usize, y: usize, dir: usize| {
            let a = idx(x, y);
            let b = a.wrapping_add_signed(steps[dir]);
            edges[a] |= 1 << dir;
            edges[b] |= 1 << ((dir + 4) % 8);
        };
        // Twin junctions J1=(10,10) and J2=(11,11) joined diagonally (SE=3).
        let j1 = idx(10, 10);
        let j2 = idx(11, 11);
        junction[j1] = true;
        junction[j2] = true;
        connect(10, 10, 3); // J1 -> J2 (SE)
        connect(10, 10, 2); // J1 -> (11,10) (E)
        connect(11, 10, 2);
        connect(12, 10, 2);
        connect(13, 10, 2);
        connect(11, 11, 2); // J2 -> (12,11) (E)
        connect(12, 11, 2);
        connect(13, 11, 2);
        connect(11, 11, 4); // J2 -> (11,12)..(11,14) (S continuation)
        connect(11, 12, 4);
        connect(11, 13, 4);
        connect(11, 14, 4);

        let down = [0.0, 6.0];
        let ov_se = branch_vector(&edges, &steps, &junction, stride, j1, 3, 6, down);
        assert_eq!(ov_se, [1.0, 5.0], "must peek past J2 along S arm");
        let ov_e = branch_vector(&edges, &steps, &junction, stride, j1, 2, 6, down);
        assert_eq!(ov_e, [4.0, 0.0]);

        // A 1-px aligned S stub on J2 (without reaching depth 2) must NOT be chased.
        let s1 = idx(11, 12);
        edges[s1] &= !(1 << 4);
        edges[idx(11, 13)] &= !(1 << 0);
        let ov_spur = branch_vector(&edges, &steps, &junction, stride, j1, 3, 6, down);
        assert_eq!(ov_spur, [1.0, 1.0], "1-px spur must stop at J2");

        // Without any aligned S continuation on J2, lookahead must stop at J2 (not bend East).
        edges[j2] &= !(1 << 4);
        let ov_stop = branch_vector(&edges, &steps, &junction, stride, j1, 3, 6, down);
        assert_eq!(ov_stop, [1.0, 1.0]);
    }

    #[test]
    fn reconnect_collinear_crossings_lateral_tolerance_and_parallel_guard() {
        let scale = 0.148_f64;
        let ink = RgbaImage::from_pixel(120, 120, Rgba([0, 0, 0, 255]));
        let mk = |pts: Vec<[f64; 2]>| Stroke {
            pts,
            closed: false,
            kind: Kind::Centerline,
            pressure: Vec::new(),
            is_dot_dab: false,
            color: [0, 0, 0],
            widths: None,
        };
        // Positive: collinear LTR halves (`dot_tt == 1.0 >= 0.94`) with lateral offset
        // `2.0 * scale` (`0.296 mm`, between old 1.6x and new 2.2x) across a vertical witness.
        let mut pos = Project {
            width_mm: 120.0 * scale,
            height_mm: 120.0 * scale,
            strokes: vec![
                mk(vec![[2.0, 8.0], [5.8, 8.0]]),
                mk(vec![[6.1, 8.0 + 2.0 * scale], [9.8, 8.0 + 2.0 * scale]]),
                mk(vec![[5.95, 5.0], [5.95, 11.0]]),
            ],
            blocks: Vec::new(),
            page_meta: None,
        };
        pos.reconnect_collinear_crossings(&ink, scale, 0.35, &Cancellation::default())
            .unwrap();
        assert_eq!(
            pos.strokes.len(),
            2,
            "collinear 2.0*scale offset with witness should reconnect: {:?}",
            pos.strokes.iter().map(|s| &s.pts).collect::<Vec<_>>()
        );

        // Negative: parallel slightly tilted bars separated by `2.0 * scale` touching a vertical
        // witness must remain separate (both go LTR so `dot_tt = -1.0` at the shared vertical).
        let mut neg = Project {
            width_mm: 120.0 * scale,
            height_mm: 120.0 * scale,
            strokes: vec![
                mk(vec![[2.0, 8.0], [6.0, 8.0 + 0.35]]),
                mk(vec![
                    [2.0, 8.0 + 2.0 * scale],
                    [6.0, 8.0 + 2.0 * scale + 0.35],
                ]),
                mk(vec![[6.0, 5.0], [6.0, 11.0]]),
            ],
            blocks: Vec::new(),
            page_meta: None,
        };
        neg.reconnect_collinear_crossings(&ink, scale, 0.35, &Cancellation::default())
            .unwrap();
        assert_eq!(
            neg.strokes.len(),
            3,
            "parallel bars sharing a witness must never merge: {:?}",
            neg.strokes.iter().map(|s| &s.pts).collect::<Vec<_>>()
        );
    }

    #[test]
    fn junction_guards_prevent_upward_and_shelf_hijack_while_preserving_ti_crossing() {
        let scale = 0.15_f64;
        let mk_img = |w: u32, h: u32, draw: &dyn Fn(&mut RgbaImage)| -> RgbaImage {
            let mut img = RgbaImage::from_pixel(w, h, Rgba([0, 0, 0, 0]));
            draw(&mut img);
            img
        };
        let put = |img: &mut RgbaImage, x: i32, y: i32| {
            if x >= 0 && y >= 0 && x < img.width() as i32 && y < img.height() as i32 {
                img.put_pixel(x as u32, y as u32, Rgba([0, 0, 0, 255]));
            }
        };
        let line = |img: &mut RgbaImage, x0: f64, y0: f64, x1: f64, y1: f64| {
            let steps = ((x1 - x0).abs().max((y1 - y0).abs()) * 2.0).ceil() as i32;
            for s in 0..=steps {
                let t = s as f64 / steps.max(1) as f64;
                let x = (x0 + (x1 - x0) * t).round() as i32;
                let y = (y0 + (y1 - y0) * t).round() as i32;
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        put(img, x + dx, y + dy);
                    }
                }
            }
        };

        // 1. Horizontal bar meeting an upper diagonal `撇` at a 3-way junction must not climb upward.
        let img_up = mk_img(96, 96, &|img| {
            line(img, 16.0, 56.0, 56.0, 56.0);
            line(img, 56.0, 56.0, 74.0, 28.0);
            line(img, 56.0, 56.0, 56.0, 82.0);
        });
        let p_up = trace(&img_up, 96.0 * scale, &Cancellation::default()).unwrap();
        for s in &p_up.strokes {
            let dy_down =
                (p_up.height_mm - s.pts.last().unwrap()[1]) - (p_up.height_mm - s.pts[0][1]);
            let dx = s.pts.last().unwrap()[0] - s.pts[0][0];
            assert!(
                !(dy_down < -1.2 && dx > 0.2),
                "horizontal bar must not hijack upward along upper stroke: {:?}",
                s.pts
            );
        }

        // 2. Genuine rising `提` (~30 deg up-right) crossing a vertical stem remains intact.
        let img_ti = mk_img(96, 96, &|img| {
            line(img, 18.0, 62.0, 76.0, 30.0);
            line(img, 46.0, 18.0, 46.0, 78.0);
        });
        let p_ti = trace(&img_ti, 96.0 * scale, &Cancellation::default()).unwrap();
        let has_full_ti = p_ti.strokes.iter().any(|s| {
            let dx = (s.pts.last().unwrap()[0] - s.pts[0][0]).abs();
            dx >= 5.5
        });
        assert!(
            has_full_ti,
            "rising `提` crossing vertical must stay unbroken: {:?}",
            p_ti.strokes.iter().map(|s| &s.pts).collect::<Vec<_>>()
        );

        // 3. Inward-slanted (~20 deg down-left) leg landing on a horizontal through-shelf must stop.
        let img_shelf = mk_img(96, 96, &|img| {
            line(img, 26.0, 20.0, 72.0, 20.0);
            line(img, 72.0, 20.0, 60.0, 52.0);
            line(img, 18.0, 52.0, 78.0, 52.0);
        });
        let p_shelf = trace(&img_shelf, 96.0 * scale, &Cancellation::default()).unwrap();
        let eats_shelf_left = p_shelf.strokes.iter().any(|s| {
            let min_y_down = s
                .pts
                .iter()
                .map(|p| p_shelf.height_mm - p[1])
                .fold(f64::INFINITY, f64::min);
            let end_x = s.pts.last().unwrap()[0];
            let end_y_down = p_shelf.height_mm - s.pts.last().unwrap()[1];
            min_y_down < 4.5 && end_y_down > 6.5 && end_x < 6.0
        });
        assert!(
            !eats_shelf_left,
            "slanted 横折 must stop at horizontal shelf T-junction: {:?}",
            p_shelf.strokes.iter().map(|s| &s.pts).collect::<Vec<_>>()
        );

        // 4. `is_reversed_hooked_stem`: right-bulging `母`-style hook flips; straight `提` does not.
        let mu_hook = vec![[3.0, 1.0], [5.5, 0.8], [7.2, 2.0], [7.0, 6.0], [5.0, 8.8]];
        assert!(is_reversed_hooked_stem(&mu_hook, false, true, scale));
        let straight_ti = vec![[1.0, 1.0], [3.0, 2.2], [5.0, 3.4], [7.0, 4.6]];
        assert!(!is_reversed_hooked_stem(&straight_ti, false, true, scale));
    }

    #[test]
    fn oblique_curved_pie_reconnection_and_junction_hanging_pie_orientation() {
        let scale = 0.148_f64;
        let ink = RgbaImage::from_pixel(120, 120, Rgba([0, 0, 0, 255]));
        let mk_kind = |pts: Vec<[f64; 2]>, kind: Kind| Stroke {
            pts,
            closed: false,
            kind,
            pressure: Vec::new(),
            is_dot_dab: false,
            color: [0, 0, 0],
            widths: None,
        };
        let mk = |pts: Vec<[f64; 2]>| mk_kind(pts, Kind::Centerline);
        let upper = vec![[6.0, 9.0], [5.5, 8.2], [5.0, 7.4]];
        let tail_rev = vec![[2.8, 5.1], [3.65, 6.1], [4.5, 7.1]];
        let tail_fwd: Vec<[f64; 2]> = tail_rev.iter().copied().rev().collect();
        let witness = vec![[4.1, 7.65], [4.55, 7.37], [5.0, 7.10], [5.4, 6.85]];
        let run_rc = |strokes: Vec<Stroke>| {
            let mut p = Project {
                width_mm: 120.0 * scale,
                height_mm: 120.0 * scale,
                strokes,
                blocks: Vec::new(),
                page_meta: None,
            };
            p.reconnect_collinear_crossings(&ink, scale, 0.35, &Cancellation::default())
                .unwrap();
            p.strokes
        };
        let merged_rev = run_rc(vec![
            mk(upper.clone()),
            mk(tail_rev.clone()),
            mk(witness.clone()),
        ]);
        let merged_fwd = run_rc(vec![
            mk(upper.clone()),
            mk(tail_fwd.clone()),
            mk(witness.clone()),
        ]);
        assert_eq!(
            merged_rev.len(),
            2,
            "reversed curved-pie tail must reconnect across backslash witness"
        );
        assert_eq!(
            merged_fwd.len(),
            2,
            "forward curved-pie tail must reconnect across backslash witness"
        );
        assert_eq!(
            merged_rev[0].pts, merged_fwd[0].pts,
            "forward and reversed curved-pie tails must yield identical top-right -> bottom-left polyline"
        );
        assert_eq!(
            run_rc(vec![mk(upper.clone()), mk(tail_fwd.clone())]).len(),
            2,
            "curved-pie segments without backslash witness must stay separate"
        );
        assert_eq!(
            run_rc(vec![
                mk_kind(upper, Kind::Native),
                mk_kind(tail_fwd, Kind::Native),
                mk_kind(witness, Kind::Native),
            ])
            .len(),
            3,
            "Kind::Native strokes must bypass oblique curved-pie reconnection"
        );

        let put = |img: &mut RgbaImage, x: i32, y: i32| {
            if x >= 0 && y >= 0 && x < img.width() as i32 && y < img.height() as i32 {
                img.put_pixel(x as u32, y as u32, Rgba([0, 0, 0, 255]));
            }
        };
        let draw_taper =
            |img: &mut RgbaImage, x0: f64, y0: f64, x1: f64, y1: f64, r0: f64, r1: f64| {
                let steps = ((x1 - x0).abs().max((y1 - y0).abs()) * 2.0).ceil() as i32;
                for s in 0..=steps {
                    let t = s as f64 / steps.max(1) as f64;
                    let x = x0 + (x1 - x0) * t;
                    let y = y0 + (y1 - y0) * t;
                    let r = r0 + (r1 - r0) * t;
                    let ri = r.ceil() as i32;
                    for dy in -ri..=ri {
                        for dx in -ri..=ri {
                            if (dx * dx + dy * dy) as f64 <= r * r + 0.25 {
                                put(img, x.round() as i32 + dx, y.round() as i32 + dy);
                            }
                        }
                    }
                }
            };
        let draw_diamond = |img: &mut RgbaImage| {
            draw_taper(img, 34.0, 28.0, 62.0, 56.0, 1.2, 1.2);
            draw_taper(img, 62.0, 56.0, 78.0, 40.0, 1.2, 1.2);
            draw_taper(img, 78.0, 40.0, 50.0, 12.0, 1.2, 1.2);
            draw_taper(img, 50.0, 12.0, 34.0, 28.0, 1.2, 1.2);
        };
        // Junction-hanging oblique `撇` (`dx/dy = 26/24 ≈ 1.083`, light tip -> slightly heavier junction):
        // perpendicular closed diamond ensures Pass 1 starts at sole free tip (22, 66), stops at (48, 42),
        // and flips to top-right -> bottom-left.
        let mut img_pie = RgbaImage::from_pixel(96, 96, Rgba([0, 0, 0, 0]));
        draw_diamond(&mut img_pie);
        draw_taper(&mut img_pie, 22.0, 66.0, 48.0, 42.0, 0.9, 1.3);
        let p_pie = trace(&img_pie, 96.0 * 0.15, &Cancellation::default()).unwrap();
        let pie_stroke = p_pie
            .strokes
            .iter()
            .find(|s| s.pts.iter().any(|p| p[0] < 4.2 && p[1] < 5.2))
            .expect("oblique pie stroke");
        assert!(
            pie_stroke.pts.last().unwrap()[0] < pie_stroke.pts[0][0]
                && pie_stroke.pts.last().unwrap()[1] < pie_stroke.pts[0][1],
            "junction-hanging oblique 撇 must be oriented top-right -> bottom-left in Y-up: {:?}",
            pie_stroke.pts
        );

        // Heavy-entry rising `提` (`dx/dy = 26/24 ≈ 1.083`, thick at free tip, thin at junction):
        // must stay bottom-left -> top-right in Y-up.
        let mut img_ti = RgbaImage::from_pixel(96, 96, Rgba([0, 0, 0, 0]));
        draw_diamond(&mut img_ti);
        draw_taper(&mut img_ti, 22.0, 66.0, 48.0, 42.0, 4.2, 1.0);
        let p_ti = trace(&img_ti, 96.0 * 0.15, &Cancellation::default()).unwrap();
        let ti_stroke = p_ti
            .strokes
            .iter()
            .find(|s| s.pts.iter().any(|p| p[0] < 4.2 && p[1] < 5.2))
            .expect("heavy-entry rising ti stroke");
        assert!(
            ti_stroke.pts.last().unwrap()[0] > ti_stroke.pts[0][0]
                && ti_stroke.pts.last().unwrap()[1] > ti_stroke.pts[0][1],
            "heavy-entry rising 提 must keep bottom-left -> top-right in Y-up: {:?}",
            ti_stroke.pts
        );
    }

    #[test]
    fn expand_dot_dabs_preserves_widths_length() {
        for sample_widths in [vec![0.30, 0.54], vec![0.54, 0.30]] {
            let mut project = Project {
                width_mm: 24.0,
                height_mm: 14.0,
                strokes: vec![Stroke {
                    kind: Kind::Centerline,
                    pressure: Vec::new(),
                    color: [0, 0, 0],
                    is_dot_dab: false,
                    pts: vec![[5.0, 5.0], [5.05, 5.05]],
                    closed: false,
                    widths: Some(sample_widths),
                }],
                blocks: Vec::new(),
                page_meta: None,
            };
            project.expand_dot_dabs(0.35, 0.1).unwrap();
            let s = &project.strokes[0];
            assert!(s.is_dot_dab && s.pts.len() >= 6);
            let ws = s.widths.as_ref().expect("widths must stay present");
            assert_eq!(ws.len(), s.pts.len());
            assert!(ws.iter().all(|&w| (w - 0.42).abs() < 1e-9));
        }
    }
}
