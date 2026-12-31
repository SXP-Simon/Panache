//! Offline deterministic HP-GL (`.hpgl`) exporter for classic pen plotters
//! (HP 7475A / 7550A, Roland, Graphtec, Chiplotle, Inkcut).
//!
//! Uses the standard metric scale of 40 integer plotter units per millimetre
//! (`1016 DPI`), pure ASCII commands terminated by `;`, lines strictly shorter
//! than 72 characters, zero `-0`, and optional 8-slot pen carousel mapping.
use super::{
    GcodeOrigin, MultiPenMode, Project, TwoPointAlign,
    gcode::{Transform, framing_quad_with_transform, stroke_order, validate_rigid_transform},
    invalid, round_mm,
};
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::io::{self, Write};

const UNITS_PER_MM: f64 = 40.0;
const MAX_LINE_LEN: usize = 71;
const MAX_CAROUSEL_PENS: usize = 8;

fn default_true() -> bool {
    true
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "local-fonts", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct HpglConfig {
    #[serde(default)]
    pub origin: GcodeOrigin,
    /// Optional pen velocity in cm/s (`1..=120`), emitted as `VS<n>;`.
    #[serde(default)]
    pub velocity_cm_s: Option<u8>,
    /// Optional HP-GL pen force (`1..=8`), emitted as `FS<n>;` right after optional `VS<n>;`.
    #[serde(default)]
    pub force: Option<u8>,
    /// Map distinct RGB ink colors (grouped in first-seen order) onto `SP1;`..`SP8;`.
    /// When `false`, every stroke uses `SP1;`.
    #[serde(default = "default_true")]
    pub pen_carousel: bool,
    /// Optional machine bed limits `[width_mm, height_mm]` checked before writing any bytes.
    #[serde(default)]
    pub bed_mm: Option<[f64; 2]>,
    /// Optional XY parking coordinate in machine millimetres (`-1000..=2000`, default `None` -> `[0, 0]`)
    /// emitted as `PU<x>,<y>;` before `SP0;`.
    #[serde(default)]
    pub park_mm: Option<[f64; 2]>,
    /// Emit only an inkless pen-up framing pass (`PU` around the oriented ink bounding box)
    /// without any `PD` strokes, matching `GcodeMode::Frame`.
    #[serde(default)]
    pub frame_only: bool,
    /// Maximum endpoint gap in millimetres (`0.0..=1.0`, default `0.0` disabled)
    /// below which consecutive strokes on the same carousel slot continue with `PD`.
    #[serde(default)]
    pub merge_gap_mm: f64,
    #[serde(default)]
    pub offset_mm: [f64; 2],
    #[serde(default)]
    pub angle_deg: f64,
    #[serde(default)]
    pub two_point_align: Option<TwoPointAlign>,
}

impl Default for HpglConfig {
    fn default() -> Self {
        Self {
            origin: GcodeOrigin::BottomLeft,
            velocity_cm_s: None,
            force: None,
            pen_carousel: true,
            bed_mm: None,
            park_mm: None,
            frame_only: false,
            merge_gap_mm: 0.0,
            offset_mm: [0.0, 0.0],
            angle_deg: 0.0,
            two_point_align: None,
        }
    }
}

impl HpglConfig {
    pub fn validate(&self) -> Result<()> {
        if let Some(velocity) = self.velocity_cm_s
            && !(1..=120).contains(&velocity)
        {
            return Err(invalid("HP-GL 笔速 velocity_cm_s 须在 1 到 120 cm/s 之间"));
        }
        if let Some(force) = self.force
            && !(1..=8).contains(&force)
        {
            return Err(invalid("HP-GL 笔压 force 须在 1 到 8 之间"));
        }
        if let Some([bw, bh]) = self.bed_mm
            && (!bw.is_finite()
                || !bh.is_finite()
                || !(10.0..=2000.0).contains(&bw)
                || !(10.0..=2000.0).contains(&bh))
        {
            return Err(invalid("机床行程 bed_mm 须在 10 到 2000 mm 之间"));
        }
        if let Some([px, py]) = self.park_mm {
            if !px.is_finite()
                || !py.is_finite()
                || !(-1000.0..=2000.0).contains(&px)
                || !(-1000.0..=2000.0).contains(&py)
            {
                return Err(invalid("停靠坐标 park_mm 须在 -1000 到 2000 mm 之间"));
            }
            if let Some([bw, bh]) = self.bed_mm
                && (px < -1e-4 || py < -1e-4 || px > bw + 1e-4 || py > bh + 1e-4)
            {
                return Err(invalid("停靠坐标 park_mm 超出机床行程 bed_mm"));
            }
        }
        if !self.merge_gap_mm.is_finite() || !(0.0..=1.0).contains(&self.merge_gap_mm) {
            return Err(invalid("微间隙接笔阈值 merge_gap_mm 须在 0 到 1 mm 之间"));
        }
        validate_rigid_transform(self.offset_mm, self.angle_deg, self.two_point_align)
    }
}

fn transformed_bounds(project: &Project, config: &HpglConfig) -> Option<[f64; 4]> {
    let tf = Transform::from_parts(
        project.width_mm,
        project.height_mm,
        config.offset_mm,
        config.angle_deg,
        config.two_point_align,
    );
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    );
    for stroke in &project.strokes {
        for &pt in &stroke.pts {
            let [x, y] = tf.apply(pt, project.height_mm, config.origin);
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
    }
    min_x.is_finite().then_some([
        round_mm(min_x),
        round_mm(min_y),
        round_mm(max_x),
        round_mm(max_y),
    ])
}

pub(super) fn check_bounds(project: &Project, config: &HpglConfig) -> Result<()> {
    let Some([bw, bh]) = config.bed_mm else {
        return Ok(());
    };
    let Some([mut min_x, mut min_y, mut max_x, mut max_y]) = transformed_bounds(project, config)
    else {
        return Ok(());
    };
    if config.frame_only {
        let tf = Transform::from_parts(
            project.width_mm,
            project.height_mm,
            config.offset_mm,
            config.angle_deg,
            config.two_point_align,
        );
        if let Some(quad) = framing_quad_with_transform(project, &tf, config.origin) {
            for [qx, qy] in quad {
                min_x = min_x.min(qx);
                min_y = min_y.min(qy);
                max_x = max_x.max(qx);
                max_y = max_y.max(qy);
            }
        }
    }
    const EPS: f64 = 1e-4;
    if min_x < -EPS || min_y < -EPS || max_x > bw + EPS || max_y > bh + EPS {
        let label = if config.frame_only {
            "HP-GL 墨迹/框定包围盒"
        } else {
            "HP-GL 墨迹包围盒"
        };
        return Err(Error::new(
            "writerstudio_size",
            format!(
                "{label} ({:.2}..{:.2}, {:.2}..{:.2}) mm 超出机床行程 {} x {} mm",
                min_x, max_x, min_y, max_y, bw, bh
            ),
        ));
    }
    Ok(())
}

fn to_units(mm: f64) -> i64 {
    let u = (mm * UNITS_PER_MM).round() as i64;
    if u == 0 { 0 } else { u }
}

fn format_pair(pt: [f64; 2]) -> String {
    format!("{},{}", to_units(pt[0]), to_units(pt[1]))
}

fn push_pd_pair(out: &mut impl Write, line: &mut String, pair: &str) -> io::Result<()> {
    if line.is_empty() {
        line.push_str("PD");
        line.push_str(pair);
    } else if line.len() + 1 + pair.len() < MAX_LINE_LEN {
        line.push(',');
        line.push_str(pair);
    } else {
        line.push(';');
        writeln!(out, "{line}")?;
        line.clear();
        line.push_str("PD");
        line.push_str(pair);
    }
    Ok(())
}

fn flush_pd_line(out: &mut impl Write, line: &mut String) -> io::Result<()> {
    if !line.is_empty() {
        line.push(';');
        writeln!(out, "{line}")?;
        line.clear();
    }
    Ok(())
}

pub(super) fn write_hpgl(
    project: &Project,
    config: &HpglConfig,
    mut out: impl Write,
) -> io::Result<()> {
    writeln!(out, "IN;")?;
    if let Some(velocity) = config.velocity_cm_s {
        writeln!(out, "VS{velocity};")?;
    }
    if let Some(force) = config.force {
        writeln!(out, "FS{force};")?;
    }
    let tf = Transform::from_parts(
        project.width_mm,
        project.height_mm,
        config.offset_mm,
        config.angle_deg,
        config.two_point_align,
    );
    let park_pair = format_pair(config.park_mm.unwrap_or([0.0, 0.0]));
    if config.frame_only {
        if let Some(quad) = framing_quad_with_transform(project, &tf, config.origin) {
            writeln!(out, "SP1;")?;
            for pt in quad {
                writeln!(out, "PU{};", format_pair(pt))?;
            }
        }
        writeln!(out, "PU{park_pair};")?;
        return writeln!(out, "SP0;");
    }
    let multi_pen = if config.pen_carousel {
        MultiPenMode::PauseOnColor
    } else {
        MultiPenMode::SinglePen
    };
    let mut palette: Vec<[u8; 3]> = project
        .page_meta
        .as_ref()
        .map(|m| m.pen_palette.clone())
        .unwrap_or_default();
    let mut active_slot: Option<usize> = None;
    if !config.pen_carousel {
        writeln!(out, "SP1;")?;
        active_slot = Some(1);
    }

    let mut line = String::new();
    let mut prev_end: Option<[f64; 2]> = None;
    let mut prev_end_pair: Option<String> = None;

    for idx in stroke_order(&project.strokes, multi_pen) {
        let stroke = &project.strokes[idx];
        if stroke.pts.len() < 2 {
            continue;
        }
        let mut slot_changed = false;
        if config.pen_carousel {
            let color_idx = palette
                .iter()
                .position(|&c| c == stroke.color)
                .unwrap_or_else(|| {
                    let pos = palette.len();
                    palette.push(stroke.color);
                    pos
                });
            let slot = (color_idx % MAX_CAROUSEL_PENS) + 1;
            if active_slot != Some(slot) {
                flush_pd_line(&mut out, &mut line)?;
                if active_slot.is_some() {
                    writeln!(out, "PU;")?;
                }
                writeln!(out, "SP{slot};")?;
                active_slot = Some(slot);
                slot_changed = true;
            }
        }
        let start = tf.apply(stroke.pts[0], project.height_mm, config.origin);
        let start_pair = format_pair(start);
        let chained = config.merge_gap_mm > 0.0
            && !slot_changed
            && prev_end.is_some_and(|pe| {
                (start[0] - pe[0]).hypot(start[1] - pe[1]) <= config.merge_gap_mm
            });
        if chained {
            if prev_end_pair.as_deref() != Some(start_pair.as_str()) {
                push_pd_pair(&mut out, &mut line, &start_pair)?;
            }
        } else {
            flush_pd_line(&mut out, &mut line)?;
            writeln!(out, "PU{start_pair};")?;
        }

        let mut last_pt = start;
        let mut last_pair = start_pair;
        for &raw in &stroke.pts[1..] {
            last_pt = tf.apply(raw, project.height_mm, config.origin);
            last_pair = format_pair(last_pt);
            push_pd_pair(&mut out, &mut line, &last_pair)?;
        }
        prev_end = Some(last_pt);
        prev_end_pair = Some(last_pair);
    }

    flush_pd_line(&mut out, &mut line)?;
    writeln!(out, "PU{park_pair};")?;
    writeln!(out, "SP0;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::writerstudio::{Kind, Stroke};

    fn sample_project() -> Project {
        let make = |pts: Vec<[f64; 2]>, color: [u8; 3]| Stroke {
            pts,
            closed: false,
            kind: Kind::Centerline,
            pressure: Vec::new(),
            is_dot_dab: false,
            color,
            widths: None,
        };
        Project {
            width_mm: 100.0,
            height_mm: 150.0,
            strokes: vec![
                make(vec![[10.0, 20.0], [20.5, 20.0]], [0, 0, 0]),
                make(vec![[30.0, 40.0], [35.0, 45.0]], [200, 0, 0]),
                make(vec![[12.0, 22.0], [18.0, 22.0]], [0, 0, 0]),
            ],
            blocks: Vec::new(),
            page_meta: None,
        }
    }

    #[test]
    fn emits_classic_hpgl_with_40_units_per_mm_and_carousel_grouping() {
        let proj = sample_project();
        let cfg = HpglConfig {
            velocity_cm_s: Some(18),
            ..HpglConfig::default()
        };
        let mut buf = Vec::new();
        write_hpgl(&proj, &cfg, &mut buf).unwrap();
        let text = String::from_utf8(buf).unwrap();
        assert!(text.is_ascii());
        assert!(text.lines().all(|l| l.len() < 72));
        assert!(!text.contains("-0"));
        assert!(text.starts_with("IN;\nVS18;\nSP1;\nPU400,800;\nPD820,800;\n"));
        // Second black stroke is grouped before lifting and switching to red SP2.
        assert!(text.contains("PU480,880;\nPD720,880;\nPU;\nSP2;\nPU1200,1600;\nPD1400,1800;\n"));
        assert!(text.ends_with("PU0,0;\nSP0;\n"));
    }

    #[test]
    fn wraps_carousel_slots_to_sp1_through_sp8_and_respects_single_pen_mode() {
        let strokes = (0..10u8)
            .map(|i| Stroke {
                pts: vec![
                    [f64::from(i) * 2.0 + 1.0, 10.0],
                    [f64::from(i) * 2.0 + 2.0, 12.0],
                ],
                closed: false,
                kind: Kind::Centerline,
                pressure: Vec::new(),
                is_dot_dab: false,
                color: [i * 20, 10, 30],
                widths: None,
            })
            .collect();
        let proj = Project {
            width_mm: 100.0,
            height_mm: 100.0,
            strokes,
            blocks: Vec::new(),
            page_meta: None,
        };
        let mut carousel_buf = Vec::new();
        write_hpgl(&proj, &HpglConfig::default(), &mut carousel_buf).unwrap();
        let carousel = String::from_utf8(carousel_buf).unwrap();
        for slot in 1..=8 {
            assert!(
                carousel.contains(&format!("SP{slot};\n")),
                "missing SP{slot}"
            );
        }
        assert!(!carousel.contains("SP9;"));
        assert_eq!(carousel.matches("SP1;").count(), 2);

        let single_cfg = HpglConfig {
            pen_carousel: false,
            ..HpglConfig::default()
        };
        let mut single_buf = Vec::new();
        write_hpgl(&proj, &single_cfg, &mut single_buf).unwrap();
        let single = String::from_utf8(single_buf).unwrap();
        assert_eq!(single.matches("SP1;").count(), 1);
        assert!(!single.contains("SP2;"));
    }

    #[test]
    fn chunks_long_pd_polylines_under_72_chars_and_checks_bed_bounds() {
        let pts: Vec<[f64; 2]> = (0..30)
            .map(|i| [10.0 + f64::from(i) * 2.5, 20.0 + f64::from(i % 5) * 3.0])
            .collect();
        let proj = Project {
            width_mm: 120.0,
            height_mm: 120.0,
            strokes: vec![Stroke {
                pts,
                closed: false,
                kind: Kind::Centerline,
                pressure: Vec::new(),
                is_dot_dab: false,
                color: [0, 0, 0],
                widths: None,
            }],
            blocks: Vec::new(),
            page_meta: None,
        };
        let mut buf = Vec::new();
        write_hpgl(&proj, &HpglConfig::default(), &mut buf).unwrap();
        let text = String::from_utf8(buf).unwrap();
        assert!(text.lines().filter(|l| l.starts_with("PD")).count() >= 3);
        assert!(text.lines().all(|l| l.len() < 72 && l.ends_with(';')));

        let too_small = HpglConfig {
            bed_mm: Some([50.0, 50.0]),
            ..HpglConfig::default()
        };
        let err = check_bounds(&proj, &too_small).unwrap_err();
        assert_eq!(err.code, "writerstudio_size");
        assert!(
            HpglConfig {
                velocity_cm_s: Some(0),
                ..HpglConfig::default()
            }
            .validate()
            .is_err()
        );
        assert!(
            HpglConfig {
                velocity_cm_s: Some(121),
                ..HpglConfig::default()
            }
            .validate()
            .is_err()
        );
        assert!(
            HpglConfig {
                merge_gap_mm: -0.1,
                ..HpglConfig::default()
            }
            .validate()
            .is_err()
        );
        assert!(
            HpglConfig {
                merge_gap_mm: 1.1,
                ..HpglConfig::default()
            }
            .validate()
            .is_err()
        );
        assert!(
            HpglConfig {
                merge_gap_mm: f64::NAN,
                ..HpglConfig::default()
            }
            .validate()
            .is_err()
        );
    }

    #[test]
    fn merge_gap_chains_same_slot_strokes_without_crossing_carousel_slots() {
        let make = |pts: Vec<[f64; 2]>, color: [u8; 3]| Stroke {
            pts,
            closed: false,
            kind: Kind::Centerline,
            pressure: Vec::new(),
            is_dot_dab: false,
            color,
            widths: None,
        };
        let proj = Project {
            width_mm: 100.0,
            height_mm: 100.0,
            strokes: vec![
                // Exact shared corner (gap 0.0 mm)
                make(vec![[10.0, 20.0], [20.0, 20.0]], [0, 0, 0]),
                make(vec![[20.0, 20.0], [20.0, 10.0]], [0, 0, 0]),
                // Small micro-gap (0.15 mm)
                make(vec![[20.15, 10.0], [10.0, 10.0]], [0, 0, 0]),
                // Different color starting right at the previous end must NOT chain.
                make(vec![[10.0, 10.0], [10.0, 20.0]], [200, 0, 0]),
            ],
            blocks: Vec::new(),
            page_meta: None,
        };
        let mut base = Vec::new();
        write_hpgl(&proj, &HpglConfig::default(), &mut base).unwrap();
        let base_text = String::from_utf8(base).unwrap();
        assert_eq!(base_text.matches("PU").count(), 6); // 4 strokes + PU; before SP2 + final PU0,0;

        let cfg = HpglConfig {
            merge_gap_mm: 0.20,
            ..HpglConfig::default()
        };
        let mut merged = Vec::new();
        write_hpgl(&proj, &cfg, &mut merged).unwrap();
        let merged_text = String::from_utf8(merged).unwrap();
        assert_eq!(merged_text.matches("PU").count(), 4); // SP1 start + PU; before SP2 + SP2 start + final PU0,0;
        assert!(
            merged_text.contains("PD800,800,800,400,806,400,400,400;\nPU;\nSP2;\nPU400,400;\n")
        );
        assert!(
            merged_text
                .lines()
                .all(|l| l.len() < 72 && l.ends_with(';'))
        );
        assert!(merged_text.is_ascii() && !merged_text.contains("-0"));
    }

    #[test]
    fn two_point_align_and_rotation_transform_hpgl_units_and_bounds() {
        let make = |pts: Vec<[f64; 2]>| Stroke {
            pts,
            closed: false,
            kind: Kind::Native,
            pressure: Vec::new(),
            is_dot_dab: false,
            color: [0, 0, 0],
            widths: None,
        };
        let proj = Project {
            width_mm: 100.0,
            height_mm: 100.0,
            strokes: vec![make(vec![[10.0, 20.0], [30.0, 20.0]])],
            blocks: Vec::new(),
            page_meta: None,
        };
        // +90 deg rotation around paper (10,20) -> machine (50,50)
        let align = TwoPointAlign {
            paper_a: [10.0, 20.0],
            paper_b: [30.0, 20.0],
            machine_a: [50.0, 50.0],
            machine_b: [50.0, 70.0],
        };
        let cfg = HpglConfig {
            two_point_align: Some(align),
            bed_mm: Some([100.0, 100.0]),
            ..HpglConfig::default()
        };
        assert!(cfg.validate().is_ok());
        assert!(check_bounds(&proj, &cfg).is_ok());
        let mut out = Vec::new();
        write_hpgl(&proj, &cfg, &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(text.contains("PU2000,2000;\nPD2000,2800;\n"), "hpgl={text}");
        assert!(text.lines().all(|l| l.len() < 72 && l.ends_with(';')));

        // Reject bed overflow and validation conflicts / scale drift.
        assert!(
            check_bounds(
                &proj,
                &HpglConfig {
                    bed_mm: Some([60.0, 60.0]),
                    ..cfg
                }
            )
            .is_err()
        );
        assert!(
            HpglConfig {
                offset_mm: [1.0, 0.0],
                ..cfg
            }
            .validate()
            .is_err()
        );
        assert!(
            HpglConfig {
                two_point_align: Some(TwoPointAlign {
                    paper_a: [0.0, 0.0],
                    paper_b: [100.0, 0.0],
                    machine_a: [0.0, 0.0],
                    machine_b: [110.0, 0.0],
                }),
                ..HpglConfig::default()
            }
            .validate()
            .is_err()
        );
        assert!(
            HpglConfig {
                two_point_align: Some(TwoPointAlign {
                    paper_a: [1e50, 0.0],
                    paper_b: [0.0, 0.0],
                    machine_a: [1e50, 0.0],
                    machine_b: [0.0, 0.0],
                }),
                ..HpglConfig::default()
            }
            .validate()
            .is_err()
        );
    }

    #[test]
    fn force_park_mm_and_frame_only_preserve_default_invariance() {
        let proj = sample_project();
        let default_cfg = HpglConfig::default();
        let mut def_buf = Vec::new();
        write_hpgl(&proj, &default_cfg, &mut def_buf).unwrap();
        let def_text = String::from_utf8(def_buf).unwrap();
        assert!(!def_text.contains("FS"));
        assert!(def_text.ends_with("PU0,0;\nSP0;\n"));

        // Force FS1..FS8 valid; 0 and 9 rejected.
        for f in [0u8, 9u8] {
            assert!(
                HpglConfig {
                    force: Some(f),
                    ..default_cfg
                }
                .validate()
                .is_err()
            );
        }
        // Custom park_mm (140, 195) mm -> (5600, 7800) units, plus -0.0 normalization.
        let parked_cfg = HpglConfig {
            velocity_cm_s: Some(15),
            force: Some(4),
            park_mm: Some([140.0, 195.0]),
            bed_mm: Some([210.0, 297.0]),
            ..default_cfg
        };
        assert!(parked_cfg.validate().is_ok());
        assert!(check_bounds(&proj, &parked_cfg).is_ok());
        let mut p_buf = Vec::new();
        write_hpgl(&proj, &parked_cfg, &mut p_buf).unwrap();
        let p_text = String::from_utf8(p_buf).unwrap();
        assert!(p_text.starts_with("IN;\nVS15;\nFS4;\nSP1;\n"));
        assert!(p_text.ends_with("PU5600,7800;\nSP0;\n"));
        assert!(!p_text.contains("-0"));

        // Reject out-of-range / NaN / bed-overflow park_mm.
        for bad in [
            [f64::NAN, 0.0],
            [-1001.0, 0.0],
            [2001.0, 0.0],
            [250.0, 10.0],
        ] {
            assert!(
                HpglConfig {
                    park_mm: Some(bad),
                    bed_mm: Some([210.0, 297.0]),
                    ..default_cfg
                }
                .validate()
                .is_err(),
                "expected error for park_mm={bad:?}"
            );
        }

        // Rotated frame_only emits SP1 + 5 PU corners + PU<park> + SP0 with zero PD strokes.
        let frame_cfg = HpglConfig {
            velocity_cm_s: Some(20),
            force: Some(2),
            angle_deg: 10.0,
            park_mm: Some([-0.0, -0.0001]),
            frame_only: true,
            ..default_cfg
        };
        assert!(frame_cfg.validate().is_ok());
        let mut f_buf = Vec::new();
        write_hpgl(&proj, &frame_cfg, &mut f_buf).unwrap();
        let f_text = String::from_utf8(f_buf).unwrap();
        assert!(!f_text.contains("PD"), "frame_only must emit zero PD");
        assert!(!f_text.contains("-0"), "must never emit -0");
        let lines: Vec<&str> = f_text.lines().collect();
        assert_eq!(lines[0], "IN;");
        assert_eq!(lines[1], "VS20;");
        assert_eq!(lines[2], "FS2;");
        assert_eq!(lines[3], "SP1;");
        assert_eq!(lines.len(), 11, "unexpected framing lines: {lines:?}");
        assert_eq!(lines[4], lines[8], "framing quad must close");
        assert_ne!(
            lines[4], lines[5],
            "framing quad must advance around corners"
        );
        assert_eq!(lines[9], "PU0,0;");
        assert_eq!(lines[10], "SP0;");

        // Empty 0-stroke project in frame_only skips SP1 and quad corners safely.
        let empty = Project {
            width_mm: 100.0,
            height_mm: 100.0,
            strokes: Vec::new(),
            blocks: Vec::new(),
            page_meta: None,
        };
        let mut e_buf = Vec::new();
        write_hpgl(
            &empty,
            &HpglConfig {
                frame_only: true,
                park_mm: Some([10.0, 20.0]),
                ..default_cfg
            },
            &mut e_buf,
        )
        .unwrap();
        assert_eq!(String::from_utf8(e_buf).unwrap(), "IN;\nPU400,800;\nSP0;\n");

        // Tight bed check catches rotated framing quad corner overflow.
        assert!(
            check_bounds(
                &proj,
                &HpglConfig {
                    angle_deg: 30.0,
                    bed_mm: Some([40.0, 50.0]),
                    frame_only: true,
                    ..default_cfg
                }
            )
            .is_err()
        );
    }
}
