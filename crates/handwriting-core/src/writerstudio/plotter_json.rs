//! Open, vendor-neutral trajectory JSON format (`panache-plotter` v1) with
//! top-left millimetre coordinates, precomputed ruling guides, layout blocks,
//! and per-vertex sampled ink pressure (`0.0..=1.0`).
use super::{Book, Kind, Project, round_mm};
use crate::{Cancellation, Error, Result};
use serde::Serialize;
use std::io::{self, Write};

fn round_pressure(v: u8) -> f64 {
    ((f64::from(v) / 255.0) * 1000.0).round() / 1000.0
}

#[derive(Serialize)]
struct PlotterFile<'a> {
    format: &'static str,
    version: u8,
    units: &'static str,
    origin: &'static str,
    pen_mm: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    mode: Option<super::Mode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    compensation: Option<super::Compensation>,
    pages: Vec<PlotterPage<'a>>,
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
    pts: Vec<[f64; 2]>,
    pressure: Vec<f64>,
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
            reference_only: true,
        };
    };
    let g = &meta.guide;
    let mut ruling_y_mm = Vec::new();
    if g.style == "lines" && g.line_spacing > 0.0 {
        let max_y = project.height_mm - g.bottom_margin + 1e-6;
        let mut y = g.top_margin;
        while y <= max_y && ruling_y_mm.len() < 2000 {
            ruling_y_mm.push(round_mm(y));
            y += g.line_spacing;
        }
    }
    PlotterGuide {
        style: g.style,
        line_spacing_mm: g.line_spacing,
        top_margin_mm: g.top_margin,
        bottom_margin_mm: g.bottom_margin,
        left_margin_mm: g.left_margin,
        right_margin_mm: g.right_margin,
        ruling_y_mm,
        reference_only: true,
    }
}

fn build_page(project: &Project, page_number: usize) -> PlotterPage<'_> {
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
    let single = slices.len() == 1;
    let mut blocks = Vec::with_capacity(slices.len());
    for (idx, slice) in slices.into_iter().enumerate() {
        let (mut min_x, mut min_y, mut max_x, mut max_y) = (
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        );
        let mut strokes = Vec::with_capacity(slice.len());
        for s in slice {
            let pts: Vec<[f64; 2]> = s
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
            let pressure: Vec<f64> = if s.pressure.len() == pts.len() {
                s.pressure.iter().copied().map(round_pressure).collect()
            } else {
                vec![0.9; pts.len()]
            };
            strokes.push(PlotterStroke {
                kind: kind_name(s.kind),
                pts,
                pressure,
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
    let native_strokes = project.native_strokes();
    let extra_strokes = project.extra_strokes();
    let total = project.stroke_count();
    let centerline_strokes = total.saturating_sub(native_strokes + extra_strokes);
    let ink_bbox_mm = project
        .ink_bbox_top_left_mm()
        .unwrap_or([0.0, 0.0, 0.0, 0.0]);
    let est_secs =
        (project.estimate_duration_seconds(&super::GcodeConfig::default()) * 10.0).round() / 10.0;
    PlotterPage {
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
        blocks,
    }
}

pub(super) fn write_single(project: &Project, pen_mm: f64, writer: impl Write) -> Result<()> {
    let payload = PlotterFile {
        format: "panache-plotter",
        version: 1,
        units: "mm",
        origin: "top_left",
        pen_mm: round_mm(pen_mm),
        mode: None,
        compensation: None,
        pages: vec![build_page(project, 1)],
    };
    serde_json::to_writer(writer, &payload).map_err(|e| Error::new("storage_failed", e.to_string()))
}

pub(super) fn write_book(book: &Book, writer: impl Write, cancel: &Cancellation) -> Result<()> {
    cancel.check()?;
    let options = book.options;
    let pages = book
        .pages
        .iter()
        .enumerate()
        .map(|(i, p)| build_page(p, options.page.unwrap_or(i + 1)))
        .collect();
    let payload = PlotterFile {
        format: "panache-plotter",
        version: 1,
        units: "mm",
        origin: "top_left",
        pen_mm: round_mm(options.pen_mm),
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
