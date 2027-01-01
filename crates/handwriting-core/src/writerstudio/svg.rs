//! Export a plotter page as a 1:1 physical-millimetre single-line SVG.
//! Coordinates use the top-left origin so both WriterStudio's SVG importer
//! and external pen-plotter tools receive exact page dimensions without scaling.
//! Default `SvgGrouping::Blocks` output is unchanged for WriterStudio compatibility;
//! `ByColor` and `ByKind` emit Inkscape/AxiDraw/`vpype` `<g inkscape:groupmode="layer">`;
//! `Axidraw` adds non-plotting `%0-guide` overlays and `!pause-pen-*` layers between colors;
//! `Preview` adds non-plotting `%0-travel` air/swap travel and `%0-direction` start-dot/chevron overlays.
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
    Axidraw,
    Preview,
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
        SvgGrouping::Axidraw | SvgGrouping::Preview => {
            writeln!(
                out,
                r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape" width="{w}mm" height="{h}mm" viewBox="0 0 {w} {h}">"#
            )?;
            write_axidraw_guide_layer(&mut out, project, &w, &h)?;
            let groups = collect_color_groups(project);
            if grouping == SvgGrouping::Preview {
                write_preview_overlays(&mut out, project, pen_mm, &groups)?;
            }
            write_axidraw_pen_layers(&mut out, &pen, &groups)?;
            writeln!(out, "</svg>")
        }
    }
}

fn write_axidraw_guide_layer(
    out: &mut impl Write,
    project: &Project,
    w: &str,
    h: &str,
) -> io::Result<()> {
    // AxiDraw Layer Control: leading `%` renders visually in Inkscape/browsers
    // but is skipped during plotting in both `--mode plot` and `--mode layers`.
    writeln!(
        out,
        r#"  <g inkscape:groupmode="layer" id="layer-guide" inkscape:label="%0-guide" fill="none">"#
    )?;
    writeln!(
        out,
        r##"    <rect id="panache-paper-sheet" x="0" y="0" width="{w}" height="{h}" stroke="#94a3b8" stroke-width="0.2"/>"##
    )?;
    if let Some(meta) = &project.page_meta
        && meta.guide.style == "lines"
        && meta.guide.line_spacing.is_finite()
        && meta.guide.line_spacing > 0.0
        && meta.guide.top_margin.is_finite()
        && meta.guide.bottom_margin.is_finite()
        && meta.guide.left_margin.is_finite()
        && meta.guide.right_margin.is_finite()
    {
        let g = &meta.guide;
        let cols = super::page::grid_columns_top_left_mm(project.width_mm, meta);
        let mut row_ys: Vec<f64> = Vec::new();
        for k in 0u32..2000 {
            let y_bl = project.height_mm - g.top_margin - f64::from(k) * g.line_spacing;
            if y_bl < g.bottom_margin - 1e-6 {
                break;
            }
            row_ys.push(g.top_margin + f64::from(k) * g.line_spacing);
        }
        let closed_grid = meta.is_grid && cols.len() >= 2 && row_ys.len() >= 2;
        let (x0, x1) = if closed_grid {
            (cols[0], *cols.last().unwrap())
        } else {
            (g.left_margin, project.width_mm - g.right_margin)
        };
        if x1 > x0 {
            let mut rd = String::new();
            for &y_tl in &row_ys {
                rd.push('M');
                rd.push_str(&fmt_mm(x0));
                rd.push(' ');
                rd.push_str(&fmt_mm(y_tl));
                rd.push('L');
                rd.push_str(&fmt_mm(x1));
                rd.push(' ');
                rd.push_str(&fmt_mm(y_tl));
            }
            if closed_grid {
                let y_first = row_ys[0];
                let y_last = *row_ys.last().unwrap();
                for &x in &cols {
                    rd.push('M');
                    rd.push_str(&fmt_mm(x));
                    rd.push(' ');
                    rd.push_str(&fmt_mm(y_first));
                    rd.push('L');
                    rd.push_str(&fmt_mm(x));
                    rd.push(' ');
                    rd.push_str(&fmt_mm(y_last));
                }
            }
            if !rd.is_empty() {
                writeln!(
                    out,
                    r##"    <path id="panache-ruling-guide" d="{rd}" stroke="#cbd5e1" stroke-width="0.15"/>"##
                )?;
            }
        }
    }
    let (mut min_x, mut min_y_bl, mut max_x, mut max_y_bl) = (
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    );
    for &[x, y] in project
        .strokes
        .iter()
        .filter(|s| s.pts.len() >= 2)
        .flat_map(|s| &s.pts)
    {
        min_x = min_x.min(x);
        min_y_bl = min_y_bl.min(y);
        max_x = max_x.max(x);
        max_y_bl = max_y_bl.max(y);
    }
    if min_x.is_finite() {
        let min_x = super::round_mm(min_x);
        let min_y = super::round_mm(project.height_mm - super::round_mm(max_y_bl));
        let max_x = super::round_mm(max_x);
        let max_y = super::round_mm(project.height_mm - super::round_mm(min_y_bl));
        writeln!(
            out,
            r##"    <rect id="panache-ink-bbox" x="{}" y="{}" width="{}" height="{}" stroke="#38bdf8" stroke-width="0.15" stroke-dasharray="1.5 1"/>"##,
            fmt_mm(min_x),
            fmt_mm(min_y),
            fmt_mm((max_x - min_x).max(0.0)),
            fmt_mm((max_y - min_y).max(0.0))
        )?;
    }
    let inset = 3.0_f64
        .min(project.width_mm * 0.12)
        .min(project.height_mm * 0.12);
    let arm = 4.0_f64
        .min(project.width_mm * 0.18)
        .min(project.height_mm * 0.18);
    let (pw_mm, ph_mm) = (project.width_mm, project.height_mm);
    let marks = format!(
        "M{} {}L{} {}L{} {}M{} {}L{} {}L{} {}M{} {}L{} {}L{} {}M{} {}L{} {}L{} {}",
        fmt_mm(inset),
        fmt_mm(inset + arm),
        fmt_mm(inset),
        fmt_mm(inset),
        fmt_mm(inset + arm),
        fmt_mm(inset),
        fmt_mm(pw_mm - inset - arm),
        fmt_mm(inset),
        fmt_mm(pw_mm - inset),
        fmt_mm(inset),
        fmt_mm(pw_mm - inset),
        fmt_mm(inset + arm),
        fmt_mm(pw_mm - inset),
        fmt_mm(ph_mm - inset - arm),
        fmt_mm(pw_mm - inset),
        fmt_mm(ph_mm - inset),
        fmt_mm(pw_mm - inset - arm),
        fmt_mm(ph_mm - inset),
        fmt_mm(inset + arm),
        fmt_mm(ph_mm - inset),
        fmt_mm(inset),
        fmt_mm(ph_mm - inset),
        fmt_mm(inset),
        fmt_mm(ph_mm - inset - arm),
    );
    writeln!(
        out,
        r##"    <path id="panache-registration-marks" d="{marks}" stroke="#64748b" stroke-width="0.2"/>"##
    )?;
    writeln!(out, "  </g>")
}

fn collect_color_groups(project: &Project) -> Vec<([u8; 3], Vec<&Stroke>, String)> {
    let mut groups: Vec<([u8; 3], Vec<&Stroke>, String)> = Vec::new();
    for stroke in &project.strokes {
        if stroke.pts.len() < 2 {
            continue;
        }
        let pos = groups
            .iter()
            .position(|(c, _, _)| *c == stroke.color)
            .unwrap_or_else(|| {
                groups.push((stroke.color, Vec::new(), String::new()));
                groups.len() - 1
            });
        groups[pos].1.push(stroke);
        stroke_path(stroke, project.height_mm, &mut groups[pos].2);
    }
    groups
}

fn write_preview_overlays(
    out: &mut impl Write,
    project: &Project,
    pen_mm: f64,
    groups: &[([u8; 3], Vec<&Stroke>, String)],
) -> io::Result<()> {
    let mut air_d = String::new();
    let mut swap_d = String::new();
    let mut dots_d = String::new();
    let mut chev_d = String::new();
    let mut cursor = [0.0_f64, 0.0_f64];
    let mut prev_group: Option<usize> = None;
    let cos28 = 28.0_f64.to_radians().cos();
    let sin28 = 28.0_f64.to_radians().sin();

    let push_seg = |buf: &mut String, a: [f64; 2], b: [f64; 2]| {
        buf.push('M');
        buf.push_str(&fmt_mm(a[0]));
        buf.push(' ');
        buf.push_str(&fmt_mm(a[1]));
        buf.push('L');
        buf.push_str(&fmt_mm(b[0]));
        buf.push(' ');
        buf.push_str(&fmt_mm(b[1]));
    };

    for (group_idx, (_, strokes, _)) in groups.iter().enumerate() {
        for stroke in strokes {
            let p0 = [stroke.pts[0][0], project.height_mm - stroke.pts[0][1]];
            let p_end = [
                stroke.pts.last().unwrap()[0],
                project.height_mm - stroke.pts.last().unwrap()[1],
            ];
            if !p0[0].is_finite() || !p0[1].is_finite() {
                continue;
            }
            let jump = (p0[0] - cursor[0]).hypot(p0[1] - cursor[1]);
            if jump.is_finite() && jump > 1e-3 {
                if prev_group.is_some() && prev_group != Some(group_idx) {
                    push_seg(&mut swap_d, cursor, p0);
                } else {
                    push_seg(&mut air_d, cursor, p0);
                }
            }
            if p_end[0].is_finite() && p_end[1].is_finite() {
                cursor = p_end;
            }
            prev_group = Some(group_idx);

            // Start dot marker (round cap turns zero-length M..L into a crisp disk).
            push_seg(&mut dots_d, p0, p0);

            // Forward direction chevron at exact arc-length midpoint for strokes >= 0.8 mm.
            let mut total_len = 0.0_f64;
            for w in stroke.pts.windows(2) {
                let d = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
                total_len += d;
            }
            if total_len.is_finite() && total_len >= 0.8 {
                let target = 0.5 * total_len;
                let mut acc = 0.0_f64;
                for w in stroke.pts.windows(2) {
                    let a = [w[0][0], project.height_mm - w[0][1]];
                    let b = [w[1][0], project.height_mm - w[1][1]];
                    let dx = b[0] - a[0];
                    let dy = b[1] - a[1];
                    let seg = dx.hypot(dy);
                    if seg > 1e-6 && acc + seg >= target {
                        let t = ((target - acc) / seg).clamp(0.0, 1.0);
                        let mx = a[0] + dx * t;
                        let my = a[1] + dy * t;
                        let tx = dx / seg;
                        let ty = dy / seg;
                        let wing = (pen_mm * 1.6).clamp(0.35, 0.85).min(0.38 * total_len);
                        let lx = mx - wing * (tx * cos28 - ty * sin28);
                        let ly = my - wing * (ty * cos28 + tx * sin28);
                        let rx = mx - wing * (tx * cos28 + ty * sin28);
                        let ry = my - wing * (ty * cos28 - tx * sin28);
                        chev_d.push('M');
                        chev_d.push_str(&fmt_mm(lx));
                        chev_d.push(' ');
                        chev_d.push_str(&fmt_mm(ly));
                        chev_d.push('L');
                        chev_d.push_str(&fmt_mm(mx));
                        chev_d.push(' ');
                        chev_d.push_str(&fmt_mm(my));
                        chev_d.push('L');
                        chev_d.push_str(&fmt_mm(rx));
                        chev_d.push(' ');
                        chev_d.push_str(&fmt_mm(ry));
                        break;
                    }
                    acc += seg;
                }
            }
        }
    }

    writeln!(
        out,
        r#"  <g inkscape:groupmode="layer" id="layer-travel" inkscape:label="%0-travel" fill="none">"#
    )?;
    if !air_d.is_empty() {
        writeln!(
            out,
            r##"    <path id="panache-air-travel" d="{air_d}" stroke="#f97316" stroke-width="0.14" stroke-opacity="0.72" stroke-dasharray="1.2 0.9" stroke-linecap="round"/>"##
        )?;
    }
    if !swap_d.is_empty() {
        writeln!(
            out,
            r##"    <path id="panache-pen-swap-travel" d="{swap_d}" stroke="#8b5cf6" stroke-width="0.18" stroke-opacity="0.78" stroke-dasharray="2 1.2" stroke-linecap="round"/>"##
        )?;
    }
    writeln!(out, "  </g>")?;

    let dot_w = fmt_mm((pen_mm * 1.35).clamp(0.28, 0.9));
    writeln!(
        out,
        r#"  <g inkscape:groupmode="layer" id="layer-direction" inkscape:label="%0-direction" fill="none">"#
    )?;
    if !dots_d.is_empty() {
        writeln!(
            out,
            r##"    <path id="panache-start-dots" d="{dots_d}" stroke="#0ea5e9" stroke-width="{dot_w}" stroke-linecap="round"/>"##
        )?;
    }
    if !chev_d.is_empty() {
        writeln!(
            out,
            r##"    <path id="panache-direction-chevrons" d="{chev_d}" stroke="#0284c7" stroke-width="0.14" stroke-linecap="round" stroke-linejoin="round"/>"##
        )?;
    }
    writeln!(out, "  </g>")
}

fn write_axidraw_pen_layers(
    out: &mut impl Write,
    pen: &str,
    groups: &[([u8; 3], Vec<&Stroke>, String)],
) -> io::Result<()> {
    for (idx, (color, _, d)) in groups.iter().enumerate() {
        let n = idx + 1;
        let hex = hex_color(*color);
        // Leading `!` triggers an automatic hardware pause in AxiDraw `--mode plot`
        // while leaving `--mode layers --layer N` able to isolate `N-pen-#...`.
        if n >= 2 {
            writeln!(
                out,
                r#"  <g inkscape:groupmode="layer" id="layer-pause-{n}" inkscape:label="!pause-pen-{n}-{hex}"/>"#
            )?;
        }
        writeln!(
            out,
            r#"  <g inkscape:groupmode="layer" id="layer-{n}" inkscape:label="{n}-pen-{hex}" fill="none" stroke="{hex}" stroke-width="{pen}" stroke-linecap="round" stroke-linejoin="round">"#
        )?;
        writeln!(out, r#"    <path id="panache-{n}" d="{d}"/>"#)?;
        writeln!(out, "  </g>")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::writerstudio::page::{Guide, PageMeta};
    use quick_xml::{Reader, events::Event};

    fn inspect_xml(xml: &str) -> (Vec<String>, Vec<String>) {
        let mut reader = Reader::from_str(xml);
        let mut labels = Vec::new();
        let mut ids = Vec::new();
        loop {
            match reader.read_event().expect("valid XML") {
                Event::Start(e) | Event::Empty(e) => {
                    for attr in e.attributes().flatten() {
                        let key = attr.key.as_ref();
                        let val = attr
                            .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                            .unwrap()
                            .into_owned();
                        if key == "inkscape:label" {
                            labels.push(val);
                        } else if key == "id" {
                            ids.push(val);
                        }
                    }
                }
                Event::Eof => break,
                _ => {}
            }
        }
        (labels, ids)
    }

    fn mk_stroke(pts: Vec<[f64; 2]>, kind: Kind, color: [u8; 3]) -> Stroke {
        Stroke {
            pts,
            closed: false,
            kind,
            pressure: Vec::new(),
            color,
            is_dot_dab: false,
            widths: None,
        }
    }

    #[test]
    fn axidraw_handles_empty_single_point_tricolor_tiny_grid_and_nan_margin() {
        let render = |proj: &Project| {
            let mut buf = Vec::new();
            write_svg_with_grouping(proj, 0.35, SvgGrouping::Axidraw, &mut buf).unwrap();
            String::from_utf8(buf).unwrap()
        };

        // 0-stroke empty project retains paper sheet + corner registration marks.
        let empty = Project {
            width_mm: 148.0,
            height_mm: 210.0,
            strokes: Vec::new(),
            blocks: Vec::new(),
            page_meta: None,
        };
        let (e_labels, e_ids) = inspect_xml(&render(&empty));
        assert_eq!(e_labels, vec!["%0-guide"]);
        assert!(e_ids.contains(&"panache-paper-sheet".to_owned()));
        assert!(e_ids.contains(&"panache-registration-marks".to_owned()));
        assert!(!e_ids.contains(&"panache-ink-bbox".to_owned()));
        assert!(!e_ids.contains(&"panache-ruling-guide".to_owned()));

        // 1-point-only project skips degenerate 0x0 ink bbox and empty pen layer.
        let single_pt = Project {
            width_mm: 148.0,
            height_mm: 210.0,
            strokes: vec![mk_stroke(vec![[10.0, 20.0]], Kind::Centerline, [0, 0, 0])],
            blocks: Vec::new(),
            page_meta: None,
        };
        let (sp_labels, sp_ids) = inspect_xml(&render(&single_pt));
        assert_eq!(sp_labels, vec!["%0-guide"]);
        assert!(!sp_ids.contains(&"panache-ink-bbox".to_owned()));
        assert!(sp_ids.contains(&"panache-registration-marks".to_owned()));

        // Three-color project emits pause layers before pens 2 and 3 in order.
        let tri = Project {
            width_mm: 100.0,
            height_mm: 100.0,
            strokes: vec![
                mk_stroke(vec![[10.0, 10.0], [20.0, 10.0]], Kind::Native, [0, 0, 0]),
                mk_stroke(
                    vec![[10.0, 20.0], [20.0, 20.0]],
                    Kind::Native,
                    [200, 35, 45],
                ),
                mk_stroke(
                    vec![[10.0, 30.0], [20.0, 30.0]],
                    Kind::Native,
                    [29, 78, 216],
                ),
            ],
            blocks: Vec::new(),
            page_meta: None,
        };
        let (tri_labels, _) = inspect_xml(&render(&tri));
        assert_eq!(
            tri_labels,
            vec![
                "%0-guide",
                "1-pen-#000000",
                "!pause-pen-2-#c8232d",
                "2-pen-#c8232d",
                "!pause-pen-3-#1d4ed8",
                "3-pen-#1d4ed8",
            ]
        );

        // Small 10x10 mm page keeps corner registration marks non-overlapping,
        // and non-"lines" guide.style omits panache-ruling-guide.
        let tiny_grid = Project {
            width_mm: 10.0,
            height_mm: 10.0,
            strokes: vec![mk_stroke(
                vec![[2.0, 2.0], [8.0, 8.0]],
                Kind::Native,
                [0, 0, 0],
            )],
            blocks: Vec::new(),
            page_meta: Some(PageMeta {
                preset_name: None,
                is_grid: false,
                pen_palette: Vec::new(),
                stroke_range: None,
                guide: Guide {
                    style: "grid",
                    grid_x: 2.0,
                    grid_y: 2.0,
                    line_spacing: 2.0,
                    double_gap: 0.0,
                    top_margin: 1.0,
                    bottom_margin: 1.0,
                    left_margin: 1.0,
                    right_margin: 1.0,
                    baseline_offset: 0.0,
                    line_width: 0.5,
                    color: "",
                    rotation: 0,
                },
            }),
        };
        let tiny_xml = render(&tiny_grid);
        let (_, tiny_ids) = inspect_xml(&tiny_xml);
        assert!(!tiny_ids.contains(&"panache-ruling-guide".to_owned()));
        assert!(tiny_ids.contains(&"panache-registration-marks".to_owned()));
        assert!(
            tiny_xml.contains(
                r#"d="M1.2 3L1.2 1.2L3 1.2M7 1.2L8.8 1.2L8.8 3M8.8 7L8.8 8.8L7 8.8M3 8.8L1.2 8.8L1.2 7""#
            ),
            "unexpected tiny registration marks:\n{tiny_xml}"
        );

        // Non-finite guide margin safely suppresses ruling guide without emitting NaN.
        let nan_guide = Project {
            width_mm: 100.0,
            height_mm: 100.0,
            strokes: Vec::new(),
            blocks: Vec::new(),
            page_meta: Some(PageMeta {
                preset_name: None,
                is_grid: false,
                pen_palette: Vec::new(),
                stroke_range: None,
                guide: Guide {
                    style: "lines",
                    grid_x: 10.0,
                    grid_y: 10.0,
                    line_spacing: 8.0,
                    double_gap: 0.0,
                    top_margin: f64::NAN,
                    bottom_margin: 10.0,
                    left_margin: 10.0,
                    right_margin: 10.0,
                    baseline_offset: 0.0,
                    line_width: 0.5,
                    color: "",
                    rotation: 0,
                },
            }),
        };
        let nan_xml = render(&nan_guide);
        assert!(!nan_xml.contains("panache-ruling-guide") && !nan_xml.contains("NaN"));
    }

    #[test]
    fn preview_emits_travel_direction_chevrons_and_handles_edge_cases() {
        let render = |proj: &Project| {
            let mut buf = Vec::new();
            write_svg_with_grouping(proj, 0.35, SvgGrouping::Preview, &mut buf).unwrap();
            String::from_utf8(buf).unwrap()
        };

        // 0-stroke empty project stays valid XML with all three non-plotting `%` layers.
        let empty = Project {
            width_mm: 100.0,
            height_mm: 100.0,
            strokes: Vec::new(),
            blocks: Vec::new(),
            page_meta: None,
        };
        let empty_xml = render(&empty);
        let (e_labels, e_ids) = inspect_xml(&empty_xml);
        assert_eq!(e_labels, vec!["%0-guide", "%0-travel", "%0-direction"]);
        assert!(!e_ids.contains(&"panache-air-travel".to_owned()));
        assert!(!e_ids.contains(&"panache-pen-swap-travel".to_owned()));
        assert!(!e_ids.contains(&"panache-start-dots".to_owned()));
        assert!(!e_ids.contains(&"panache-direction-chevrons".to_owned()));

        // Mix: degenerate 1-pt stroke (ignored), short 0.5 mm stroke (dot only),
        // long 10 mm rightward stroke (pen 1), and 10 mm downward stroke (pen 2).
        let proj = Project {
            width_mm: 100.0,
            height_mm: 100.0,
            strokes: vec![
                mk_stroke(vec![[5.0, 90.0]], Kind::Native, [0, 0, 0]),
                mk_stroke(vec![[10.0, 90.0], [10.5, 90.0]], Kind::Native, [0, 0, 0]),
                mk_stroke(
                    vec![[20.0, 90.0], [24.0, 90.0], [30.0, 90.0]],
                    Kind::Centerline,
                    [0, 0, 0],
                ),
                mk_stroke(
                    vec![[50.0, 80.0], [50.0, 70.0]],
                    Kind::Native,
                    [200, 35, 45],
                ),
            ],
            blocks: Vec::new(),
            page_meta: None,
        };
        let xml = render(&proj);
        assert!(!xml.contains("-0 ") && !xml.contains("-0L") && !xml.contains("-0\""));
        let (labels, ids) = inspect_xml(&xml);
        assert_eq!(
            labels,
            vec![
                "%0-guide",
                "%0-travel",
                "%0-direction",
                "1-pen-#000000",
                "!pause-pen-2-#c8232d",
                "2-pen-#c8232d",
            ]
        );
        assert!(ids.contains(&"panache-air-travel".to_owned()));
        assert!(ids.contains(&"panache-pen-swap-travel".to_owned()));
        assert!(ids.contains(&"panache-start-dots".to_owned()));
        assert!(ids.contains(&"panache-direction-chevrons".to_owned()));

        // Extract `d` attribute for an element id and verify exact start dots and chevron direction.
        let path_d = |id: &str| -> String {
            let pat = format!(r#"id="{id}" d=""#);
            let start = xml.find(&pat).expect("path id") + pat.len();
            let end = xml[start..].find('"').unwrap() + start;
            xml[start..end].to_owned()
        };
        // Exactly 3 valid strokes => 3 start dots (1-pt stroke skipped).
        assert_eq!(path_d("panache-start-dots").matches('M').count(), 3);
        // Only the two >= 0.8 mm strokes get chevrons (0.5 mm short stroke excluded).
        let chev = path_d("panache-direction-chevrons");
        assert_eq!(chev.matches('M').count(), 2);
        // Parse `Mlx lyLmx myLrx ry` for both chevrons and verify wings trail behind forward tangent.
        let parse_pair = |s: &str| -> [f64; 2] {
            let mut it = s.split_whitespace();
            [
                it.next().unwrap().parse().unwrap(),
                it.next().unwrap().parse().unwrap(),
            ]
        };
        let segs: Vec<&str> = chev.split('M').filter(|s| !s.is_empty()).collect();
        let parse_chev = |seg: &str| {
            let parts: Vec<[f64; 2]> = seg.split('L').map(parse_pair).collect();
            (parts[0], parts[1], parts[2])
        };
        // Stroke 1: (20, 10) -> (30, 10) in top-left SVG mm => midpoint (25, 10), tangent (+1, 0).
        let (l1, m1, r1) = parse_chev(segs[0]);
        assert!((m1[0] - 25.0).abs() < 1e-4 && (m1[1] - 10.0).abs() < 1e-4);
        assert!(l1[0] < m1[0] && r1[0] < m1[0], "wings must trail behind +X");
        // Stroke 2: (50, 20) -> (50, 30) in top-left SVG mm => midpoint (50, 25), tangent (0, +1).
        let (l2, m2, r2) = parse_chev(segs[1]);
        assert!((m2[0] - 50.0).abs() < 1e-4 && (m2[1] - 25.0).abs() < 1e-4);
        assert!(l2[1] < m2[1] && r2[1] < m2[1], "wings must trail behind +Y");
        // Pen swap jump runs from end of pen 1 (30, 10) to start of pen 2 (50, 20).
        assert_eq!(path_d("panache-pen-swap-travel"), "M30 10L50 20");

        // Asymmetric L-polyline: (10,10)->(12,10) [2mm] + (12,10)->(12,20) [10mm] => total 12mm,
        // arc-length midpoint at 6mm falls on the vertical leg at (12, 14) with tangent (0, +1).
        let asym = Project {
            width_mm: 100.0,
            height_mm: 100.0,
            strokes: vec![
                mk_stroke(
                    vec![[f64::NAN, 90.0], [10.0, 90.0]],
                    Kind::Native,
                    [0, 0, 0],
                ),
                mk_stroke(
                    vec![[10.0, 90.0], [12.0, 90.0], [12.0, 80.0]],
                    Kind::Native,
                    [0, 0, 0],
                ),
            ],
            blocks: Vec::new(),
            page_meta: None,
        };
        for pen_w in [0.1_f64, 2.0_f64] {
            let mut buf = Vec::new();
            write_svg_with_grouping(&asym, pen_w, SvgGrouping::Preview, &mut buf).unwrap();
            let axml = String::from_utf8(buf).unwrap();
            let overlays_start = axml.find(r#"id="layer-travel""#).unwrap();
            let overlays_end = axml.find(r#"id="layer-1""#).unwrap();
            let overlays = &axml[overlays_start..overlays_end];
            assert!(!overlays.contains("NaN") && !overlays.contains("inf"));
            let pat = r#"id="panache-direction-chevrons" d=""#;
            let start = axml.find(pat).unwrap() + pat.len();
            let end = axml[start..].find('"').unwrap() + start;
            let seg = axml[start..end].trim_start_matches('M');
            let (l, m, r) = parse_chev(seg);
            assert!((m[0] - 12.0).abs() < 1e-4 && (m[1] - 14.0).abs() < 1e-4);
            assert!(l[1] < m[1] && r[1] < m[1]);
        }
    }
}
