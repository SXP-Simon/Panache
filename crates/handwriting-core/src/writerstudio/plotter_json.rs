//! Open, vendor-neutral trajectory JSON format (`panache-plotter` v1) with
//! top-left millimetre coordinates, precomputed ruling guides, layout blocks,
//! per-vertex sampled ink pressure (`0.0..=1.0`), per-stroke pen colors, and
//! optional uniform arc-length subdivision for SCARA/BrachioGraph kinematics.
use super::{Book, Kind, Project, invalid, round_mm};
use crate::{Cancellation, Error, Result};
use serde::Serialize;
use std::io::{self, Write};

fn round_pressure(v: u8) -> f64 {
    ((f64::from(v) / 255.0) * 1000.0).round() / 1000.0
}

fn hex_color([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

pub(super) fn validate_max_segment(max_segment_mm: Option<f64>) -> Result<()> {
    if let Some(m) = max_segment_mm
        && (!m.is_finite() || !(0.1..=50.0).contains(&m))
    {
        return Err(invalid(
            "弧长细分步长 max_segment_mm 须在 0.1 到 50 mm 之间",
        ));
    }
    Ok(())
}

#[derive(Serialize)]
struct PlotterFile<'a> {
    format: &'static str,
    version: u8,
    units: &'static str,
    origin: &'static str,
    pen_mm: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_segment_mm: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    mode: Option<super::Mode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    compensation: Option<super::Compensation>,
    pages: Vec<PlotterPage<'a>>,
}

#[derive(Serialize)]
struct PlotterPen {
    index: usize,
    color: String,
    strokes: usize,
}

#[derive(Serialize)]
struct PlotterPage<'a> {
    page: usize,
    width_mm: f64,
    height_mm: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    preset_name: Option<&'static str>,
    guide: PlotterGuide,
    stats: PlotterStats,
    pens: Vec<PlotterPen>,
    blocks: Vec<PlotterBlock<'a>>,
}

#[derive(Serialize)]
struct PlotterGuide {
    style: &'static str,
    line_spacing_mm: f64,
    top_margin_mm: f64,
    bottom_margin_mm: f64,
    left_margin_mm: f64,
    right_margin_mm: f64,
    ruling_y_mm: Vec<f64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    ruling_x_mm: Vec<f64>,
    reference_only: bool,
}

#[derive(Serialize)]
struct PlotterStats {
    strokes: usize,
    native_strokes: usize,
    centerline_strokes: usize,
    extra_strokes: usize,
    pen_down_mm: f64,
    air_travel_mm: f64,
    ink_bbox_mm: [f64; 4],
    estimated_seconds: f64,
}

#[derive(Serialize)]
struct PlotterBlock<'a> {
    id: String,
    name: String,
    bbox_mm: [f64; 4],
    strokes: Vec<PlotterStroke<'a>>,
}

#[derive(Serialize)]
struct PlotterStroke<'a> {
    kind: &'static str,
    color: String,
    pen_index: usize,
    pts: Vec<[f64; 2]>,
    pressure: Vec<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    widths_mm: Option<Vec<f64>>,
    #[serde(skip)]
    _marker: std::marker::PhantomData<&'a ()>,
}

fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Native => "native",
        Kind::Centerline => "centerline",
        Kind::Extra => "extra",
    }
}

fn build_guide(project: &Project) -> PlotterGuide {
    let Some(meta) = &project.page_meta else {
        return PlotterGuide {
            style: "none",
            line_spacing_mm: 0.0,
            top_margin_mm: 0.0,
            bottom_margin_mm: 0.0,
            left_margin_mm: 0.0,
            right_margin_mm: 0.0,
            ruling_y_mm: vec![],
            ruling_x_mm: vec![],
            reference_only: true,
        };
    };
    let g = &meta.guide;
    let mut ruling_y_mm = Vec::new();
    if g.style == "lines" && g.line_spacing > 0.0 {
        let max_y = project.height_mm - g.bottom_margin + 1e-6;
        for k in 0u32..2000 {
            let y = g.top_margin + f64::from(k) * g.line_spacing;
            if y > max_y {
                break;
            }
            ruling_y_mm.push(round_mm(y));
        }
    }
    let cols = if ruling_y_mm.len() >= 2 {
        super::page::grid_columns_top_left_mm(project.width_mm, meta)
    } else {
        Vec::new()
    };
    let (style, ruling_x_mm) = if meta.is_grid && cols.len() >= 2 {
        ("grid", cols)
    } else {
        (g.style, Vec::new())
    };
    PlotterGuide {
        style,
        line_spacing_mm: g.line_spacing,
        top_margin_mm: g.top_margin,
        bottom_margin_mm: g.bottom_margin,
        left_margin_mm: g.left_margin,
        right_margin_mm: g.right_margin,
        ruling_y_mm,
        ruling_x_mm,
        reference_only: true,
    }
}

pub(super) const MAX_SUBDIVIDED_POINTS: usize = 2_000_000;

fn quantile_sorted(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let pos = (sorted.len() - 1) as f64 * q.clamp(0.0, 1.0);
    let lo = pos.floor() as usize;
    let hi = (lo + 1).min(sorted.len() - 1);
    let frac = pos - lo as f64;
    sorted[lo] + (sorted[hi] - sorted[lo]) * frac
}

pub(super) fn page_width_range(strokes: &[super::Stroke]) -> Option<(f64, f64)> {
    let mut all_ws: Vec<f64> = Vec::new();
    for s in strokes {
        if s.kind == Kind::Centerline
            && s.pts.len() >= 2
            && let Some(ws) = s.widths.as_deref()
            && ws.len() == s.pts.len()
        {
            for &w in ws {
                if w.is_finite() && w > 0.0 {
                    all_ws.push(round_mm(w.clamp(0.05, 10.0)));
                }
            }
        }
    }
    if all_ws.is_empty() {
        return None;
    }
    all_ws.sort_by(f64::total_cmp);
    Some((
        quantile_sorted(&all_ws, 0.05),
        quantile_sorted(&all_ws, 0.95),
    ))
}

pub(super) fn subdivide_stroke(
    raw_pts: Vec<[f64; 2]>,
    raw_press: Vec<f64>,
    max_segment_mm: Option<f64>,
    remaining_pts: &mut usize,
    cancel: &Cancellation,
) -> Result<(Vec<[f64; 2]>, Vec<f64>)> {
    let (pts, press, _) = subdivide_stroke_with_widths(
        raw_pts,
        raw_press,
        None,
        max_segment_mm,
        remaining_pts,
        cancel,
    )?;
    Ok((pts, press))
}

pub(super) type SubdividedStroke = (Vec<[f64; 2]>, Vec<f64>, Option<Vec<f64>>);

fn norm_width_mm(w: f64) -> f64 {
    if w.is_finite() {
        round_mm(w.clamp(0.05, 10.0))
    } else {
        0.05
    }
}

pub(super) fn subdivide_stroke_with_widths(
    raw_pts: Vec<[f64; 2]>,
    raw_press: Vec<f64>,
    raw_widths: Option<&[f64]>,
    max_segment_mm: Option<f64>,
    remaining_pts: &mut usize,
    cancel: &Cancellation,
) -> Result<SubdividedStroke> {
    let raw_w = raw_widths.filter(|ws| ws.len() == raw_pts.len());
    let Some(step) = max_segment_mm else {
        if raw_pts.len() > *remaining_pts {
            return Err(super::over_limit("笔路顶点数超过安全上限"));
        }
        *remaining_pts -= raw_pts.len();
        return Ok((
            raw_pts,
            raw_press,
            raw_w.map(|ws| ws.iter().copied().map(norm_width_mm).collect()),
        ));
    };
    if raw_pts.len() < 2 {
        if raw_pts.len() > *remaining_pts {
            return Err(super::over_limit("笔路顶点数超过安全上限"));
        }
        *remaining_pts -= raw_pts.len();
        return Ok((
            raw_pts,
            raw_press,
            raw_w.map(|ws| ws.iter().copied().map(norm_width_mm).collect()),
        ));
    }
    if 1 > *remaining_pts {
        return Err(super::over_limit("细分后笔路顶点数超过安全上限"));
    }
    *remaining_pts -= 1;
    let mut pts = Vec::with_capacity(raw_pts.len());
    let mut press = Vec::with_capacity(raw_press.len());
    let mut widths = raw_w.map(|ws| {
        let mut out = Vec::with_capacity(ws.len());
        out.push(norm_width_mm(ws[0]));
        out
    });
    pts.push(raw_pts[0]);
    press.push(raw_press[0]);
    for i in 0..raw_pts.len() - 1 {
        if i.is_multiple_of(256) {
            cancel.check()?;
        }
        let a = raw_pts[i];
        let b = raw_pts[i + 1];
        let pa = raw_press[i];
        let pb = raw_press[i + 1];
        let dist = (b[0] - a[0]).hypot(b[1] - a[1]);
        if !dist.is_finite() {
            return Err(Error::new("writerstudio_limit", "轨迹坐标超出有效范围"));
        }
        if dist > step {
            let n_f = (dist / step).ceil();
            if !n_f.is_finite() || n_f > *remaining_pts as f64 {
                return Err(super::over_limit(
                    "细分后笔路顶点数超过安全上限，请增大 max_segment_mm",
                ));
            }
            let n = n_f as usize;
            *remaining_pts -= n;
            for k in 1..n {
                let t = k as f64 / n as f64;
                pts.push([
                    round_mm(a[0] + (b[0] - a[0]) * t),
                    round_mm(a[1] + (b[1] - a[1]) * t),
                ]);
                press.push(((pa + (pb - pa) * t) * 1000.0).round() / 1000.0);
                if let (Some(ws_out), Some(ws_in)) = (widths.as_mut(), raw_w) {
                    let wa = ws_in[i];
                    let wb = ws_in[i + 1];
                    ws_out.push(round_mm((wa + (wb - wa) * t).clamp(0.05, 10.0)));
                }
            }
        } else if 1 > *remaining_pts {
            return Err(super::over_limit(
                "细分后笔路顶点数超过安全上限，请增大 max_segment_mm",
            ));
        } else {
            *remaining_pts -= 1;
        }
        pts.push(b);
        press.push(pb);
        if let (Some(ws_out), Some(ws_in)) = (widths.as_mut(), raw_w) {
            ws_out.push(round_mm(ws_in[i + 1].clamp(0.05, 10.0)));
        }
    }
    Ok((pts, press, widths))
}

fn build_page<'a>(
    project: &'a Project,
    page_number: usize,
    max_segment_mm: Option<f64>,
    remaining_pts: &mut usize,
    cancel: &Cancellation,
) -> Result<PlotterPage<'a>> {
    cancel.check()?;
    let slices: Vec<&[super::Stroke]> = if project.blocks.len() <= 1 {
        if project.strokes.is_empty() {
            vec![]
        } else {
            vec![project.strokes.as_slice()]
        }
    } else {
        let mut offset = 0;
        let mut parts = Vec::with_capacity(project.blocks.len());
        for &len in &project.blocks {
            if len == 0 {
                continue;
            }
            parts.push(&project.strokes[offset..offset + len]);
            offset += len;
        }
        parts
    };
    let width_range = page_width_range(&project.strokes);
    let single = slices.len() == 1;
    let mut pens: Vec<([u8; 3], usize)> = Vec::new();
    let mut blocks = Vec::with_capacity(slices.len());
    for (idx, slice) in slices.into_iter().enumerate() {
        let (mut min_x, mut min_y, mut max_x, mut max_y) = (
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        );
        let mut strokes = Vec::with_capacity(slice.len());
        for (si, s) in slice.iter().enumerate() {
            if si.is_multiple_of(256) {
                cancel.check()?;
            }
            let raw_pts: Vec<[f64; 2]> = s
                .pts
                .iter()
                .map(|&[x, y]| {
                    let yt = round_mm(project.height_mm - y);
                    let xt = round_mm(x);
                    min_x = min_x.min(xt);
                    min_y = min_y.min(yt);
                    max_x = max_x.max(xt);
                    max_y = max_y.max(yt);
                    [xt, yt]
                })
                .collect();
            let raw_widths = s.widths.as_deref().filter(|ws| {
                s.kind == Kind::Centerline && raw_pts.len() >= 2 && ws.len() == raw_pts.len()
            });
            let raw_press: Vec<f64> =
                if let (Some(ws), Some((w_lo, w_hi))) = (raw_widths, width_range) {
                    let span = w_hi - w_lo;
                    ws.iter()
                        .map(|&w| {
                            let wn = norm_width_mm(w);
                            let t = if span < 1e-6 {
                                0.5
                            } else {
                                ((wn - w_lo) / span).clamp(0.0, 1.0)
                            };
                            let p = 0.35 + 0.65 * t.powf(0.85);
                            (p * 1000.0).round() / 1000.0
                        })
                        .collect()
                } else if s.pressure.len() == raw_pts.len() {
                    s.pressure.iter().copied().map(round_pressure).collect()
                } else {
                    vec![0.9; raw_pts.len()]
                };
            let (pts, pressure, widths_mm) = subdivide_stroke_with_widths(
                raw_pts,
                raw_press,
                raw_widths,
                max_segment_mm,
                remaining_pts,
                cancel,
            )?;
            let pen_pos = pens
                .iter()
                .position(|(c, _)| *c == s.color)
                .unwrap_or_else(|| {
                    pens.push((s.color, 0));
                    pens.len() - 1
                });
            pens[pen_pos].1 += 1;
            strokes.push(PlotterStroke {
                kind: kind_name(s.kind),
                color: hex_color(s.color),
                pen_index: pen_pos + 1,
                pts,
                pressure,
                widths_mm,
                _marker: std::marker::PhantomData,
            });
        }
        let bbox_mm = if min_x.is_finite() {
            [min_x, min_y, max_x, max_y]
        } else {
            [0.0, 0.0, 0.0, 0.0]
        };
        blocks.push(PlotterBlock {
            id: if single {
                "panache".to_owned()
            } else {
                format!("panache-{}", idx + 1)
            },
            name: if single {
                "Panache".to_owned()
            } else {
                format!("Panache {}", idx + 1)
            },
            bbox_mm,
            strokes,
        });
    }
    let pen_summaries = pens
        .into_iter()
        .enumerate()
        .map(|(i, (c, count))| PlotterPen {
            index: i + 1,
            color: hex_color(c),
            strokes: count,
        })
        .collect();
    let native_strokes = project.native_strokes();
    let extra_strokes = project.extra_strokes();
    let total = project.stroke_count();
    let centerline_strokes = total.saturating_sub(native_strokes + extra_strokes);
    let ink_bbox_mm = project
        .ink_bbox_top_left_mm()
        .unwrap_or([0.0, 0.0, 0.0, 0.0]);
    let est_secs =
        (project.estimate_duration_seconds(&super::GcodeConfig::default()) * 10.0).round() / 10.0;
    Ok(PlotterPage {
        page: page_number,
        width_mm: round_mm(project.width_mm),
        height_mm: round_mm(project.height_mm),
        preset_name: project.page_meta.as_ref().and_then(|m| m.preset_name),
        guide: build_guide(project),
        stats: PlotterStats {
            strokes: total,
            native_strokes,
            centerline_strokes,
            extra_strokes,
            pen_down_mm: round_mm(project.travel_mm()),
            air_travel_mm: round_mm(project.air_travel_mm()),
            ink_bbox_mm,
            estimated_seconds: est_secs,
        },
        pens: pen_summaries,
        blocks,
    })
}

pub(super) fn write_single(
    project: &Project,
    pen_mm: f64,
    max_segment_mm: Option<f64>,
    writer: impl Write,
) -> Result<()> {
    validate_max_segment(max_segment_mm)?;
    let cancel = Cancellation::default();
    let mut remaining_pts = MAX_SUBDIVIDED_POINTS;
    let payload = PlotterFile {
        format: "panache-plotter",
        version: 1,
        units: "mm",
        origin: "top_left",
        pen_mm: round_mm(pen_mm),
        max_segment_mm: max_segment_mm.map(round_mm),
        mode: None,
        compensation: None,
        pages: vec![build_page(
            project,
            1,
            max_segment_mm,
            &mut remaining_pts,
            &cancel,
        )?],
    };
    serde_json::to_writer(writer, &payload).map_err(|e| Error::new("storage_failed", e.to_string()))
}

pub(super) fn write_book(
    book: &Book,
    max_segment_mm: Option<f64>,
    writer: impl Write,
    cancel: &Cancellation,
) -> Result<()> {
    cancel.check()?;
    validate_max_segment(max_segment_mm)?;
    let options = book.options;
    let mut remaining_pts = MAX_SUBDIVIDED_POINTS;
    let mut pages = Vec::with_capacity(book.pages.len());
    for (i, p) in book.pages.iter().enumerate() {
        pages.push(build_page(
            p,
            options.page.unwrap_or(i + 1),
            max_segment_mm,
            &mut remaining_pts,
            cancel,
        )?);
    }
    let payload = PlotterFile {
        format: "panache-plotter",
        version: 1,
        units: "mm",
        origin: "top_left",
        pen_mm: round_mm(options.pen_mm),
        max_segment_mm: max_segment_mm.map(round_mm),
        mode: Some(options.mode),
        compensation: Some(options.compensation),
        pages,
    };
    let mut output = io::BufWriter::new(super::document::Bounded {
        writer,
        remaining: super::document::MAX_FILE,
        cancel,
    });
    let result = serde_json::to_writer(&mut output, &payload)
        .map_err(io::Error::from)
        .and_then(|_| output.flush());
    cancel.check()?;
    result.map_err(|e| match e.kind() {
        io::ErrorKind::FileTooLarge => super::over_limit(&e.to_string()),
        _ => Error::new("storage_failed", e.to_string()),
    })
}
