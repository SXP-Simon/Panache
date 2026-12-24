//! 2026-10-22：二维矩阵括号跟随内容伸缩，所有曲线共用端点和笔宽。
use crate::text::TableKind;
use crate::{
    MathWritingStyle, Result,
    render::glyph::{Glyph, Glyphs},
};

type Point = (i32, i32);
type Stroke = (Vec<Point>, i32);
type WrittenPath = Vec<(f32, f32)>;

#[cfg(test)]
mod tests;

fn brace(width: i32, height: i32) -> Vec<Point> {
    brace_curve(width as f32, height as f32, false)
        .into_iter()
        .map(|(x, y)| (x.round() as i32, y.round() as i32))
        .collect()
}

fn brace_curve(w: f32, h: f32, fine30: bool) -> WrittenPath {
    let curves = if fine30 {
        [
            [
                (w * 0.96, 0.),
                (w * 0.56, -h * 0.01),
                (w * 0.54, h * 0.14),
                (w * 0.49, h * 0.27),
            ],
            [
                (w * 0.49, h * 0.27),
                (w * 0.44, h * 0.39),
                (w * 0.34, h * 0.465),
                (0., h * 0.485),
            ],
            [
                (0., h * 0.485),
                (w * 0.36, h * 0.515),
                (w * 0.45, h * 0.59),
                (w * 0.47, h * 0.74),
            ],
            [
                (w * 0.47, h * 0.74),
                (w * 0.49, h * 0.87),
                (w * 0.56, h * 1.005),
                (w * 0.92, h * 0.99),
            ],
        ]
    } else {
        [
            [
                (w, 0.),
                (w * 0.45, 0.),
                (w * 0.45, h * 0.12),
                (w * 0.45, h * 0.25),
            ],
            [
                (w * 0.45, h * 0.25),
                (w * 0.45, h * 0.4),
                (w * 0.45, h * 0.5),
                (0., h * 0.5),
            ],
            [
                (0., h * 0.5),
                (w * 0.45, h * 0.5),
                (w * 0.45, h * 0.6),
                (w * 0.45, h * 0.75),
            ],
            [
                (w * 0.45, h * 0.75),
                (w * 0.45, h * 0.88),
                (w * 0.45, h),
                (w, h),
            ],
        ]
    };
    curves
        .into_iter()
        .flat_map(|curve| {
            (0..=12).map(move |step| {
                let t = step as f32 / 12.;
                let factors = [
                    (1. - t).powi(3),
                    3. * (1. - t).powi(2) * t,
                    3. * (1. - t) * t * t,
                    t.powi(3),
                ];
                let x = curve.iter().zip(factors).map(|(p, f)| p.0 * f).sum::<f32>();
                let y = curve.iter().zip(factors).map(|(p, f)| p.1 * f).sum::<f32>();
                (x, y)
            })
        })
        .collect()
}

fn quadratic(path: &mut WrittenPath, control: (f32, f32), end: (f32, f32)) {
    let start = *path.last().unwrap();
    for step in 1..=8 {
        let t = step as f32 / 8.;
        let u = 1. - t;
        path.push((
            u * u * start.0 + 2. * u * t * control.0 + t * t * end.0,
            u * u * start.1 + 2. * u * t * control.1 + t * t * end.1,
        ));
    }
}

fn written_paths(
    kind: TableKind,
    width: f32,
    height: f32,
    size: f32,
    fine30: bool,
) -> Vec<WrittenPath> {
    let stagger = if fine30 { (size * 0.016).min(1.0) } else { 0. };
    match kind {
        TableKind::Braces | TableKind::Cases | TableKind::RightCases => {
            vec![brace_curve(width, height, fine30)]
        }
        TableKind::Parentheses => vec![
            (0..=48)
                .map(|step| {
                    let t = step as f32 / 48.;
                    (width * (1. - 4. * t * (1. - t)), height * t)
                })
                .collect(),
        ],
        TableKind::Brackets => {
            // A continuous pen turn keeps small hooks attached to the shaft.
            let radius = (size * 0.055).max(0.6).min(width * 0.28).min(height * 0.08);
            let mut path = vec![(width, 0.), (radius, 0.)];
            quadratic(&mut path, (0., 0.), (0., radius));
            path.extend(
                (1..=32).map(|step| (0., radius + (height - 2. * radius) * step as f32 / 32.)),
            );
            quadratic(&mut path, (0., height), (radius, height));
            path.push((width, height));
            vec![path]
        }
        TableKind::Norm => [(0., 0., height), (width * 0.5, stagger, height - stagger)]
            .into_iter()
            .map(|(x, y0, y1)| {
                (0..=32)
                    .map(|step| (x, y0 + (y1 - y0) * step as f32 / 32.))
                    .collect()
            })
            .collect(),
        _ => vec![
            (0..=32)
                .map(|step| (width * 0.5, height * step as f32 / 32.))
                .collect(),
        ],
    }
}

// Reorient an existing pen trajectory around the delimiter shaft. Anchor the
// endpoints and cap travel by the bracket width, keeping tall matrices upright.
fn follow_shaft(paths: &mut [WrittenPath], motion: &mut WrittenPath, height: f32, limit: f32) {
    let drift = motion.last().map_or(0., |point| point.1);
    for (position, offset) in motion.iter_mut() {
        *offset -= *position / height.max(1.) * drift;
    }
    let excursion = motion.iter().map(|point| point.1.abs()).fold(0., f32::max);
    let scale = (limit / excursion.max(limit)).min(1.);
    for (x, y) in paths.iter_mut().flatten() {
        let next = motion
            .partition_point(|point| point.0 < *y)
            .min(motion.len() - 1);
        let a = motion[next.saturating_sub(1)];
        let b = motion[next];
        let t = ((*y - a.0) / (b.0 - a.0).max(f32::EPSILON)).clamp(0., 1.);
        *x += (a.1 + (b.1 - a.1) * t) * scale;
    }
}

impl Glyphs<'_> {
    fn matrix_shaft_motion(
        &mut self,
        family: char,
        ordinal: u64,
        right: bool,
        height: f32,
        size: f32,
        loose: bool,
    ) -> (Option<crate::render::glyph::PenGesture>, WrittenPath) {
        let touch = loose.then(|| self.touch_at(family, ordinal));
        let motion = if let Some(touch) = touch {
            let mut rule = vec![(0., 0.)];
            touch.extend_rule(&mut rule, height, size, self.pen.freehand_turns);
            rule
        } else {
            let index = if self.pen.naturalness == 0. {
                // bowed_segment uses (seed + index) parity: cancel the seed
                // so a quiet neat pen keeps the same shallow curve.
                (self.pen.seed & 1) as usize
            } else {
                ordinal as usize + usize::from(right)
            };
            self.pen
                .bowed_segment(
                    size,
                    self.pen.naturalness.max(0.25),
                    index,
                    (0., 0.),
                    (0., height),
                )
                .map(|(x, y)| (y, x))
                .collect()
        };
        (touch, motion)
    }

    pub(in crate::render::glyph) fn handwritten_delimiters(
        &mut self,
        kind: TableKind,
        width: i32,
        height: i32,
        size: f32,
    ) -> Result<(i32, Glyph)> {
        if matches!(kind, TableKind::Grid | TableKind::Matrix) {
            return Ok((0, Glyph::empty(0.)));
        }
        let bracket = (size * 0.25).round().max(6.);
        let stroke = self.pen.thickness(size);
        let gap = (size * 0.12).max(3.).max(stroke * 0.75 + 1.).ceil();
        let inset = (bracket + gap) as i32;
        let edge = if kind == TableKind::RightCases {
            (width + inset) as f32
        } else {
            (width + inset * 2) as f32
        };
        let loose = self.math_writing_style == MathWritingStyle::Loose;
        let fine30 = self.written_fine30;
        let ordinal = self.delimiter_index;
        self.delimiter_index += 1;
        let mut children = Vec::new();
        for (right, family) in [(false, '['), (true, ']')] {
            if right && kind == TableKind::Cases {
                break;
            }
            if !right && kind == TableKind::RightCases {
                continue;
            }
            let side_ord = if fine30 && right {
                ordinal.wrapping_add(1)
            } else {
                ordinal
            };
            let mut paths = written_paths(kind, bracket, height as f32, size, fine30);
            let (touch, mut motion) =
                self.matrix_shaft_motion(family, side_ord, right, height as f32, size, loose);
            follow_shaft(&mut paths, &mut motion, height as f32, bracket * 0.18);
            if fine30 && self.pen.naturalness > 0. && paths.len() > 1 {
                let rail_sep = bracket * 0.5;
                let max_diff = ((rail_sep - stroke - 2.2) * 0.30).clamp(0.0, 0.85);
                let sign = if (ordinal & 1) == 0 { 1.0 } else { -1.0 };
                let h = (height as f32).max(1.0);
                for (x, y) in &mut paths[1] {
                    *x += sign * max_diff * ((*y / h) * std::f32::consts::PI).sin();
                }
            }
            if right {
                for (x, _) in paths.iter_mut().flatten() {
                    *x = edge - *x;
                }
            }
            let glyph = self.pen.draw_contact(stroke, edge, &paths, touch)?;
            children.push((glyph, 0, 0));
        }
        Ok((inset, Self::compose(edge, children, vec![])?))
    }
}

pub(in crate::render::glyph) fn delimiters(
    kind: TableKind,
    width: i32,
    height: i32,
    size: f32,
) -> (i32, Vec<Stroke>) {
    if matches!(kind, TableKind::Grid | TableKind::Matrix) {
        return (0, vec![]);
    }
    let bracket = (size * 0.25).round().max(6.) as i32;
    let gap = (size * 0.12).round().max(3.) as i32;
    let inset = bracket + gap;
    let thickness = (size * 0.025).round().max(1.) as i32;
    let left = match kind {
        TableKind::Braces | TableKind::Cases | TableKind::RightCases => {
            vec![brace(bracket, height)]
        }
        TableKind::Parentheses => vec![
            (0..=32)
                .map(|i| {
                    let t = i as f32 / 32.;
                    (
                        (bracket as f32 * (1. - 4. * t * (1. - t))).round() as i32,
                        (height as f32 * t).round() as i32,
                    )
                })
                .collect(),
        ],
        TableKind::Brackets => vec![vec![(bracket, 0), (0, 0), (0, height), (bracket, height)]],
        TableKind::Norm => vec![
            vec![(0, 0), (0, height)],
            vec![(bracket / 2, 0), (bracket / 2, height)],
        ],
        _ => vec![vec![(bracket / 2, 0), (bracket / 2, height)]],
    };
    let mut strokes = Vec::new();
    if kind != TableKind::RightCases {
        strokes.extend(left.iter().cloned().map(|path| (path, thickness)));
    }
    if kind != TableKind::Cases {
        let edge = if kind == TableKind::RightCases {
            width + inset
        } else {
            width + inset * 2
        };
        strokes.extend(left.into_iter().map(|path| {
            (
                path.into_iter().map(|(x, y)| (edge - x, y)).collect(),
                thickness,
            )
        }));
    }
    (inset, strokes)
}
