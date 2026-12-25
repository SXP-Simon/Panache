//! Export a plotter page as a 1:1 physical-millimetre single-line SVG.
//! Coordinates use the top-left origin so both WriterStudio's SVG importer
//! and external pen-plotter tools receive exact page dimensions without scaling.
use super::Project;
use std::io::{self, Write};

fn fmt_mm(value: f64) -> String {
    let rounded = super::round_mm(value);
    let clean = if rounded == 0.0 { 0.0 } else { rounded };
    if (clean - clean.round()).abs() < 1e-9 {
        format!("{}", clean.round() as i64)
    } else {
        format!("{clean:.4}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned()
    }
}

pub(super) fn write_svg(project: &Project, pen_mm: f64, mut out: impl Write) -> io::Result<()> {
    let w = fmt_mm(project.width_mm);
    let h = fmt_mm(project.height_mm);
    let pen = fmt_mm(pen_mm);
    writeln!(out, r#"<?xml version="1.0" encoding="UTF-8"?>"#)?;
    writeln!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}mm" height="{h}mm" viewBox="0 0 {w} {h}">"#
    )?;
    writeln!(
        out,
        r##"  <g fill="none" stroke="#162f45" stroke-width="{pen}" stroke-linecap="round" stroke-linejoin="round">"##
    )?;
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
    for (idx, strokes) in slices.into_iter().enumerate() {
        let mut d = String::new();
        for stroke in strokes {
            for (pt_idx, &[x, y]) in stroke.pts.iter().enumerate() {
                if pt_idx == 0 {
                    d.push('M');
                } else {
                    d.push('L');
                }
                d.push_str(&fmt_mm(x));
                d.push(' ');
                d.push_str(&fmt_mm(project.height_mm - y));
            }
        }
        if !d.is_empty() {
            if single {
                writeln!(out, r#"    <path id="panache" d="{d}"/>"#)?;
            } else {
                writeln!(out, r#"    <path id="panache-{}" d="{d}"/>"#, idx + 1)?;
            }
        }
    }
    writeln!(out, "  </g>")?;
    writeln!(out, "</svg>")
}
