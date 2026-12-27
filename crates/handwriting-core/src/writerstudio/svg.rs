//! Export a plotter page as a 1:1 physical-millimetre single-line SVG.
//! Coordinates use the top-left origin so both WriterStudio's SVG importer
//! and external pen-plotter tools receive exact page dimensions without scaling.
//! Default `SvgGrouping::Blocks` output is unchanged for WriterStudio compatibility;
//! `ByColor` and `ByKind` emit Inkscape/AxiDraw/`vpype` `<g inkscape:groupmode="layer">`.
use super::{Kind, Project, Stroke};
use serde::{Deserialize, Serialize};
use std::io::{self, Write};

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "local-fonts", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum SvgGrouping {
    #[default]
    Blocks,
    ByColor,
    ByKind,
}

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

fn hex_color([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn stroke_path(stroke: &Stroke, height_mm: f64, d: &mut String) {
    for (pt_idx, &[x, y]) in stroke.pts.iter().enumerate() {
        d.push(if pt_idx == 0 { 'M' } else { 'L' });
        d.push_str(&fmt_mm(x));
        d.push(' ');
        d.push_str(&fmt_mm(height_mm - y));
    }
}

pub(super) fn write_svg_with_grouping(
    project: &Project,
    pen_mm: f64,
    grouping: SvgGrouping,
    mut out: impl Write,
) -> io::Result<()> {
    let w = fmt_mm(project.width_mm);
    let h = fmt_mm(project.height_mm);
    let pen = fmt_mm(pen_mm);
    writeln!(out, r#"<?xml version="1.0" encoding="UTF-8"?>"#)?;
    match grouping {
        SvgGrouping::Blocks => {
            writeln!(
                out,
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}mm" height="{h}mm" viewBox="0 0 {w} {h}">"#
            )?;
            writeln!(
                out,
                r##"  <g fill="none" stroke="#162f45" stroke-width="{pen}" stroke-linecap="round" stroke-linejoin="round">"##
            )?;
            let slices: Vec<&[Stroke]> = if project.blocks.len() <= 1 {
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
                    stroke_path(stroke, project.height_mm, &mut d);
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
        SvgGrouping::ByColor => {
            writeln!(
                out,
                r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape" width="{w}mm" height="{h}mm" viewBox="0 0 {w} {h}">"#
            )?;
            let mut groups: Vec<([u8; 3], String)> = Vec::new();
            for stroke in &project.strokes {
                if stroke.pts.len() < 2 {
                    continue;
                }
                let pos = groups
                    .iter()
                    .position(|(c, _)| *c == stroke.color)
                    .unwrap_or_else(|| {
                        groups.push((stroke.color, String::new()));
                        groups.len() - 1
                    });
                stroke_path(stroke, project.height_mm, &mut groups[pos].1);
            }
            for (idx, (color, d)) in groups.into_iter().enumerate() {
                let n = idx + 1;
                let hex = hex_color(color);
                writeln!(
                    out,
                    r#"  <g inkscape:groupmode="layer" id="layer-{n}" inkscape:label="{n}-{hex}" fill="none" stroke="{hex}" stroke-width="{pen}" stroke-linecap="round" stroke-linejoin="round">"#
                )?;
                writeln!(out, r#"    <path id="panache-{n}" d="{d}"/>"#)?;
                writeln!(out, "  </g>")?;
            }
            writeln!(out, "</svg>")
        }
        SvgGrouping::ByKind => {
            writeln!(
                out,
                r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape" width="{w}mm" height="{h}mm" viewBox="0 0 {w} {h}">"#
            )?;
            let defs = [
                (Kind::Native, "native", "#00745d"),
                (Kind::Centerline, "centerline", "#2549a0"),
                (Kind::Extra, "extra", "#bc1d65"),
            ];
            let mut layer_num = 0usize;
            for (kind, name, hex) in defs {
                let mut d = String::new();
                for stroke in project.strokes.iter().filter(|s| s.kind == kind) {
                    if stroke.pts.len() >= 2 {
                        stroke_path(stroke, project.height_mm, &mut d);
                    }
                }
                if d.is_empty() {
                    continue;
                }
                layer_num += 1;
                writeln!(
                    out,
                    r#"  <g inkscape:groupmode="layer" id="layer-{layer_num}" inkscape:label="{layer_num}-{name}" fill="none" stroke="{hex}" stroke-width="{pen}" stroke-linecap="round" stroke-linejoin="round">"#
                )?;
                writeln!(out, r#"    <path id="panache-{name}" d="{d}"/>"#)?;
                writeln!(out, "  </g>")?;
            }
            writeln!(out, "</svg>")
        }
    }
}
