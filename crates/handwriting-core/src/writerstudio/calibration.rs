//! Offline deterministic hardware calibration sheet generator for DIY pen plotters.
//!
//! Emits a 4-block pure-vector (`Kind::Native`) sheet with strictly disjoint Y bands:
//! 1. Corner fiducial `A` (top-left) + orthogonal `5 mm` / `10 mm` scale ruler (`steps/mm`).
//! 2. Nib line-width overlap gauge (`0.15..0.50 mm` parallel horizontal & vertical pairs).
//! 3. Lift timing & `dot_dwell_ms` ladder (`4.0, 2.0, 1.0, 0.45, 0.20, 0.05 mm` marks).
//! 4. Backlash & corner-slowdown gauge (CCW 11-o'clock circles, `90°/60°/30°` chevrons,
//!    3-stroke `口` square) + diagonal fiducial `B` (bottom-right) for `two_point_align`.
use super::{Kind, Pen, Project, Stroke, page, round_mm};
use crate::{Error, Result};
use std::f64::consts::PI;

const INK_RGB: [u8; 3] = [22, 47, 69];
const NATIVE_PRESSURE: u8 = 230;
const OVERLAP_GAPS_MM: [f64; 7] = [0.15, 0.20, 0.25, 0.30, 0.35, 0.40, 0.50];
const DWELL_MARKS_MM: [f64; 6] = [4.0, 2.0, 1.0, 0.45, 0.20, 0.05];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CalibrationSpec {
    pub width_mm: f64,
    pub height_mm: f64,
    pub pen_mm: f64,
}

impl Default for CalibrationSpec {
    fn default() -> Self {
        Self {
            width_mm: 148.0,
            height_mm: 210.0,
            pen_mm: 0.35,
        }
    }
}

impl CalibrationSpec {
    pub fn validate(self) -> Result<()> {
        if !self.width_mm.is_finite()
            || !self.height_mm.is_finite()
            || !(80.0..=1000.0).contains(&self.width_mm)
            || !(80.0..=1000.0).contains(&self.height_mm)
        {
            return Err(Error::new(
                "writerstudio_size",
                "标定样张宽高须在 80 到 1000 mm 之间",
            ));
        }
        Pen {
            diameter_mm: self.pen_mm,
            ..Pen::default()
        }
        .validate()
    }

    /// Paper coordinates `(fiducial_a, fiducial_b)` in bottom-left origin mm.
    pub fn fiducials_bottom_left_mm(self) -> ([f64; 2], [f64; 2]) {
        let margin = (self.width_mm.min(self.height_mm) * 0.08).clamp(8.0, 15.0);
        (
            [round_mm(margin), round_mm(self.height_mm - margin)],
            [round_mm(self.width_mm - margin), round_mm(margin)],
        )
    }

    /// Paper coordinates `(fiducial_a, fiducial_b)` in top-left origin mm.
    pub fn fiducials_top_left_mm(self) -> ([f64; 2], [f64; 2]) {
        let margin = (self.width_mm.min(self.height_mm) * 0.08).clamp(8.0, 15.0);
        (
            [round_mm(margin), round_mm(margin)],
            [
                round_mm(self.width_mm - margin),
                round_mm(self.height_mm - margin),
            ],
        )
    }
}

fn push_stroke(strokes: &mut Vec<Stroke>, raw: &[[f64; 2]]) {
    if raw.len() < 2 {
        return;
    }
    let pts: Vec<[f64; 2]> = raw
        .iter()
        .map(|p| [round_mm(p[0]), round_mm(p[1])])
        .collect();
    let pressure = vec![NATIVE_PRESSURE; pts.len()];
    strokes.push(Stroke {
        kind: Kind::Native,
        pressure,
        color: INK_RGB,
        is_dot_dab: false,
        pts,
        closed: false,
        widths: None,
    });
}

fn push_crosshair(strokes: &mut Vec<Stroke>, cx: f64, cy: f64, arm: f64) {
    push_stroke(strokes, &[[cx - arm, cy], [cx + arm, cy]]);
    push_stroke(strokes, &[[cx, cy - arm], [cx, cy + arm]]);
}

fn push_ccw_circle_11(strokes: &mut Vec<Stroke>, cx: f64, cy: f64, r: f64, segs: usize) {
    // 11 o'clock in standard bottom-left (+Y up) coordinates is 120° = 2π/3.
    let start = 2.0 * PI / 3.0;
    let pts: Vec<[f64; 2]> = (0..=segs)
        .map(|i| {
            let theta = start + 2.0 * PI * (i as f64) / (segs as f64);
            [cx + r * theta.cos(), cy + r * theta.sin()]
        })
        .collect();
    push_stroke(strokes, &pts);
}

fn push_chevron(strokes: &mut Vec<Stroke>, apex_x: f64, apex_y: f64, leg: f64, angle_deg: f64) {
    let half = (angle_deg * 0.5).to_radians();
    let left = [apex_x - leg * half.sin(), apex_y + leg * half.cos()];
    let apex = [apex_x, apex_y];
    let right = [apex_x + leg * half.sin(), apex_y + leg * half.cos()];
    push_stroke(strokes, &[left, apex, right]);
}

/// Build a deterministic 4-block hardware calibration sheet (`Kind::Native`).
pub fn calibration_project(spec: CalibrationSpec) -> Result<Project> {
    spec.validate()?;
    let w = spec.width_mm;
    let h = spec.height_mm;
    let margin = (w.min(h) * 0.08).clamp(8.0, 15.0);
    let usable_w = w - 2.0 * margin;
    let usable_h = h - 2.0 * margin;
    let top = h - margin;
    let bot = margin;
    let arm = (usable_h * 0.025).clamp(2.2, 3.8);

    let mut strokes = Vec::new();
    let mut blocks = Vec::with_capacity(4);

    // Block 1 (top band): fiducial A (top-left) + orthogonal 5 mm / 10 mm ruler.
    let b1_start = strokes.len();
    let ax = margin;
    let ay = top;
    push_crosshair(&mut strokes, ax, ay, arm);
    let rule_x0 = (ax + arm + 3.0).min(w - margin - 10.0);
    let rule_x1 = w - margin;
    let rule_y = top - arm * 0.2;
    push_stroke(&mut strokes, &[[rule_x0, rule_y], [rule_x1, rule_y]]);
    let span_x = (rule_x1 - rule_x0).max(0.0);
    let mut step = 0.0;
    let mut tick_idx = 0usize;
    while step <= span_x + 1e-6 {
        let tx = rule_x0 + step.min(span_x);
        let len = if tick_idx.is_multiple_of(2) {
            (usable_h * 0.032).clamp(2.5, 5.5)
        } else {
            (usable_h * 0.018).clamp(1.4, 3.2)
        };
        push_stroke(&mut strokes, &[[tx, rule_y], [tx, rule_y - len]]);
        step += 5.0;
        tick_idx += 1;
    }
    let vrule_y0 = top - arm - 3.0;
    let vrule_y1 = (top - usable_h * 0.17).max(vrule_y0 - 20.0);
    push_stroke(&mut strokes, &[[ax, vrule_y0], [ax, vrule_y1]]);
    let span_y = (vrule_y0 - vrule_y1).max(0.0);
    let mut ystep = 0.0;
    let mut vtick = 0usize;
    while ystep <= span_y + 1e-6 {
        let ty = vrule_y0 - ystep.min(span_y);
        let len = if vtick.is_multiple_of(2) { 4.5 } else { 2.5 };
        push_stroke(&mut strokes, &[[ax, ty], [ax + len, ty]]);
        ystep += 5.0;
        vtick += 1;
    }
    blocks.push(strokes.len() - b1_start);

    // Block 2 (second band): nib overlap gauge (0.15..0.50 mm parallel H & V pairs).
    let b2_start = strokes.len();
    let b2_top = top - usable_h * 0.25;
    let b2_bot = top - usable_h * 0.44;
    let b2_h = b2_top - b2_bot;
    let h_len = (usable_w * 0.40).clamp(14.0, 26.0);
    let h_x0 = margin + 4.0;
    for (idx, &gap) in OVERLAP_GAPS_MM.iter().enumerate() {
        let frac = (idx as f64) / ((OVERLAP_GAPS_MM.len() - 1) as f64);
        let yc = b2_top - frac * b2_h;
        push_stroke(
            &mut strokes,
            &[[h_x0, yc + gap * 0.5], [h_x0 + h_len, yc + gap * 0.5]],
        );
        push_stroke(
            &mut strokes,
            &[[h_x0, yc - gap * 0.5], [h_x0 + h_len, yc - gap * 0.5]],
        );
    }
    let v_x0 = margin + usable_w * 0.56;
    let v_span = usable_w * 0.40;
    for (idx, &gap) in OVERLAP_GAPS_MM.iter().enumerate() {
        let frac = (idx as f64) / ((OVERLAP_GAPS_MM.len() - 1) as f64);
        let xc = v_x0 + frac * v_span;
        push_stroke(
            &mut strokes,
            &[[xc - gap * 0.5, b2_top], [xc - gap * 0.5, b2_bot]],
        );
        push_stroke(
            &mut strokes,
            &[[xc + gap * 0.5, b2_top], [xc + gap * 0.5, b2_bot]],
        );
    }
    blocks.push(strokes.len() - b2_start);

    // Block 3 (third band): lift timing & dot_dwell_ms ladder (4.0..0.05 mm marks).
    let b3_start = strokes.len();
    let b3_top = top - usable_h * 0.51;
    let b3_bot = top - usable_h * 0.70;
    let b3_h = b3_top - b3_bot;
    let cols = 5usize;
    let col_step = usable_w / (cols as f64);
    for (row, &mark_len) in DWELL_MARKS_MM.iter().enumerate() {
        let frac = (row as f64) / ((DWELL_MARKS_MM.len() - 1) as f64);
        let y = b3_top - frac * b3_h;
        for col in 0..cols {
            let xc = margin + (col as f64 + 0.5) * col_step;
            push_stroke(
                &mut strokes,
                &[[xc - mark_len * 0.5, y], [xc + mark_len * 0.5, y]],
            );
        }
    }
    blocks.push(strokes.len() - b3_start);

    // Block 4 (bottom band): CCW circles, 90°/60°/30° chevrons, 3-stroke `口`, and fiducial B.
    let b4_start = strokes.len();
    let b4_top = top - usable_h * 0.78;
    let b4_bot = bot;
    let b4_h = b4_top - b4_bot;
    let b4_mid = 0.5 * (b4_top + b4_bot);
    let max_r = (b4_h * 0.34).min(usable_w * 0.055).clamp(1.2, 4.0);
    let radii = [1.0_f64.min(max_r * 0.25), 2.0_f64.min(max_r * 0.55), max_r];
    let circle_gap = usable_w * 0.025;
    let mut cx = margin + usable_w * 0.02;
    for r in radii {
        cx += r;
        push_ccw_circle_11(&mut strokes, cx, b4_mid, r, 24);
        cx += r + circle_gap;
    }
    let leg = (b4_h * 0.62).min(usable_w * 0.075).clamp(3.6, 11.0);
    for (k, &deg) in [90.0_f64, 60.0, 30.0].iter().enumerate() {
        let apex_x = margin + usable_w * (0.42 + k as f64 * 0.12);
        push_chevron(&mut strokes, apex_x, b4_mid - leg * 0.42, leg, deg);
    }
    // 3-stroke human `口` square (left vert down, top+right connected, bottom left->right).
    let sq = (b4_h * 0.45).min(usable_w * 0.09).clamp(3.2, 5.5);
    let sx = margin + usable_w * 0.74;
    let sy = b4_mid - sq * 0.5;
    push_stroke(&mut strokes, &[[sx, sy + sq], [sx, sy]]);
    push_stroke(
        &mut strokes,
        &[[sx, sy + sq], [sx + sq, sy + sq], [sx + sq, sy]],
    );
    push_stroke(&mut strokes, &[[sx, sy], [sx + sq, sy]]);
    // Diagonal fiducial B (bottom-right) for two_point_align.
    push_crosshair(&mut strokes, w - margin, bot, arm);
    blocks.push(strokes.len() - b4_start);

    Ok(Project {
        width_mm: round_mm(w),
        height_mm: round_mm(h),
        strokes,
        blocks,
        page_meta: Some(page::blank_meta(round_mm(w), round_mm(h))),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_four_disjoint_vector_blocks_and_validates_bounds() {
        for (w, h, preset) in [
            (148.0, 210.0, Some("A5")),
            (80.0, 80.0, None),
            (80.0, 1000.0, None),
            (100.0, 148.0, Some("明信片 100×148")),
            (1000.0, 80.0, None),
            (1000.0, 1000.0, None),
        ] {
            let proj = calibration_project(CalibrationSpec {
                width_mm: w,
                height_mm: h,
                pen_mm: 0.35,
            })
            .unwrap();
            assert_eq!(proj.object_count(), 4);
            assert_eq!(proj.native_strokes(), proj.stroke_count());
            assert_eq!(proj.extra_strokes(), 0);
            assert_eq!(proj.page_meta.as_ref().unwrap().preset_name, preset);

            let mut offset = 0usize;
            let mut ranges = Vec::new();
            let mut b4_slice: &[Stroke] = &[];
            for (bi, &count) in proj.blocks.iter().enumerate() {
                assert!(count > 0);
                let mut min_y = f64::INFINITY;
                let mut max_y = f64::NEG_INFINITY;
                let slice = &proj.strokes[offset..offset + count];
                for s in slice {
                    for &[x, y] in &s.pts {
                        assert!(
                            (0.0..=proj.width_mm).contains(&x),
                            "{w}x{h}: x out of sheet: {x}"
                        );
                        assert!(
                            (0.0..=proj.height_mm).contains(&y),
                            "{w}x{h}: y out of sheet: {y}"
                        );
                        min_y = min_y.min(y);
                        max_y = max_y.max(y);
                    }
                }
                if bi == 3 {
                    b4_slice = slice;
                }
                ranges.push((min_y, max_y));
                offset += count;
            }
            assert_eq!(offset, proj.strokes.len());
            // Strict descending vertical separation between consecutive bands.
            for pair in ranges.windows(2) {
                assert!(
                    pair[0].0 > pair[1].1,
                    "{w}x{h}: calibration bands overlapped: {:?} vs {:?}",
                    pair[0],
                    pair[1]
                );
            }
            // Block 4 contains: 3 circles (0..3), 3 chevrons (3..6), 3-stroke `口` (6..9), fiducial B (9..11).
            assert_eq!(b4_slice.len(), 11);
            let x_span = |slice: &[Stroke]| {
                slice
                    .iter()
                    .flat_map(|s| s.pts.iter().map(|p| p[0]))
                    .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), x| {
                        (lo.min(x), hi.max(x))
                    })
            };
            let b4_spans = [
                x_span(&b4_slice[0..1]),
                x_span(&b4_slice[1..2]),
                x_span(&b4_slice[2..3]),
                x_span(&b4_slice[3..4]),
                x_span(&b4_slice[4..5]),
                x_span(&b4_slice[5..6]),
                x_span(&b4_slice[6..9]),
                x_span(&b4_slice[9..11]),
            ];
            for pair in b4_spans.windows(2) {
                assert!(
                    pair[0].1 < pair[1].0,
                    "{w}x{h}: Block 4 horizontal overlap: {:?} vs {:?}",
                    pair[0],
                    pair[1]
                );
            }
        }

        assert_eq!(
            calibration_project(CalibrationSpec {
                width_mm: 50.0,
                ..Default::default()
            })
            .err()
            .unwrap()
            .code,
            "writerstudio_size"
        );
        assert_eq!(
            calibration_project(CalibrationSpec {
                pen_mm: 2.5,
                ..Default::default()
            })
            .err()
            .unwrap()
            .code,
            "writerstudio"
        );
    }
}
