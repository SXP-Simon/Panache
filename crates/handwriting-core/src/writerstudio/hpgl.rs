//! Offline deterministic HP-GL (`.hpgl`) exporter for classic pen plotters
//! (HP 7475A / 7550A, Roland, Graphtec, Chiplotle, Inkcut).
//!
//! Uses the standard metric scale of 40 integer plotter units per millimetre
//! (`1016 DPI`), pure ASCII commands terminated by `;`, lines strictly shorter
//! than 72 characters, zero `-0`, and optional 8-slot pen carousel mapping.
use super::{GcodeOrigin, MultiPenMode, Project, gcode::stroke_order, invalid, round_mm};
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
    /// Map distinct RGB ink colors (grouped in first-seen order) onto `SP1;`..`SP8;`.
    /// When `false`, every stroke uses `SP1;`.
    #[serde(default = "default_true")]
    pub pen_carousel: bool,
    /// Optional machine bed limits `[width_mm, height_mm]` checked before writing any bytes.
    #[serde(default)]
    pub bed_mm: Option<[f64; 2]>,
}

impl Default for HpglConfig {
    fn default() -> Self {
        Self {
            origin: GcodeOrigin::BottomLeft,
            velocity_cm_s: None,
            pen_carousel: true,
            bed_mm: None,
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
        if let Some([bw, bh]) = self.bed_mm
            && (!bw.is_finite()
                || !bh.is_finite()
                || !(10.0..=2000.0).contains(&bw)
                || !(10.0..=2000.0).contains(&bh))
        {
            return Err(invalid("机床行程 bed_mm 须在 10 到 2000 mm 之间"));
        }
        Ok(())
    }
}

fn transform_point(project: &Project, [x, y]: [f64; 2], origin: GcodeOrigin) -> [f64; 2] {
    let px = x.clamp(0.0, project.width_mm);
    let py = match origin {
        GcodeOrigin::BottomLeft => y.clamp(0.0, project.height_mm),
        GcodeOrigin::TopLeft => (project.height_mm - y).clamp(0.0, project.height_mm),
    };
    [px, py]
}

fn transformed_bounds(project: &Project, origin: GcodeOrigin) -> Option<[f64; 4]> {
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    );
    for stroke in &project.strokes {
        for &pt in &stroke.pts {
            let [x, y] = transform_point(project, pt, origin);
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
    let Some([min_x, min_y, max_x, max_y]) = transformed_bounds(project, config.origin) else {
        return Ok(());
    };
    const EPS: f64 = 1e-4;
    if min_x < -EPS || min_y < -EPS || max_x > bw + EPS || max_y > bh + EPS {
        return Err(Error::new(
            "writerstudio_size",
            format!(
                "HP-GL 墨迹包围盒 ({:.2}..{:.2}, {:.2}..{:.2}) mm 超出机床行程 {} x {} mm",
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

pub(super) fn write_hpgl(
    project: &Project,
    config: &HpglConfig,
    mut out: impl Write,
) -> io::Result<()> {
    writeln!(out, "IN;")?;
    if let Some(velocity) = config.velocity_cm_s {
        writeln!(out, "VS{velocity};")?;
    }
    let multi_pen = if config.pen_carousel {
        MultiPenMode::PauseOnColor
    } else {
        MultiPenMode::SinglePen
    };
    let mut palette: Vec<[u8; 3]> = Vec::new();
    let mut active_slot: Option<usize> = None;
    if !config.pen_carousel {
        writeln!(out, "SP1;")?;
        active_slot = Some(1);
    }

    for idx in stroke_order(&project.strokes, multi_pen) {
        let stroke = &project.strokes[idx];
        if stroke.pts.len() < 2 {
            continue;
        }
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
                writeln!(out, "SP{slot};")?;
                active_slot = Some(slot);
            }
        }
        let start = transform_point(project, stroke.pts[0], config.origin);
        writeln!(out, "PU{};", format_pair(start))?;

        let mut line = String::new();
        for &raw in &stroke.pts[1..] {
            let pair = format_pair(transform_point(project, raw, config.origin));
            if line.is_empty() {
                line.push_str("PD");
                line.push_str(&pair);
            } else if line.len() + 1 + pair.len() < MAX_LINE_LEN {
                line.push(',');
                line.push_str(&pair);
            } else {
                line.push(';');
                writeln!(out, "{line}")?;
                line.clear();
                line.push_str("PD");
                line.push_str(&pair);
            }
        }
        if !line.is_empty() {
            line.push(';');
            writeln!(out, "{line}")?;
        }
    }

    writeln!(out, "PU0,0;")?;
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
            color,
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
        // Second black stroke is grouped before switching to red SP2.
        assert!(text.contains("PU480,880;\nPD720,880;\nSP2;\nPU1200,1600;\nPD1400,1800;\n"));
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
                color: [i * 20, 10, 30],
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
                color: [0, 0, 0],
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
    }
}
