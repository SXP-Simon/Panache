//! Circuit symbols and annotations use coordinates relative to the directed branch.
use super::{Drawing, Point};
use crate::{Error, Result, text::circuit::Segment};
use std::f32::consts::PI;

pub(super) fn draw(
    draw: &mut Drawing,
    segment: &Segment,
    american: bool,
    outward: bool,
    labels: &mut Vec<(String, Point, i32, i32)>,
) -> Result<()> {
    let a = segment.start;
    let b = segment.end;
    let frame = BranchFrame::between(a, b);
    match segment.kind.as_str() {
        "short" => {
            if segment.dash.is_dashed() {
                draw.dashed_line(a, b, segment.dash, segment.end_arrow);
            } else {
                draw.line(a, b);
            }
            if segment.end_arrow {
                draw.arrowhead(a, b);
            }
        }
        "open" => (),
        kind => {
            draw.line(a, frame.point(-frame.half, 0.));
            draw.line(frame.point(frame.half, 0.), b);
            frame.symbol(draw, kind, american)?;
        }
    }
    for (point, mark) in [(a, segment.marks.0), (b, segment.marks.1)] {
        if mark == '*' || mark == 'o' {
            draw.dot(point, mark == 'o');
        }
    }
    frame.annotate(draw, segment, outward, labels);
    Ok(())
}

struct BranchFrame {
    mid: Point,
    ux: f32,
    uy: f32,
    half: f32,
    height: f32,
}

pub(super) fn horizontal_clearance(kind: &str, positive_side: bool) -> f32 {
    if positive_side
        && matches!(
            kind,
            "led" | "closing switch" | "opening switch" | "vR" | "vC"
        )
    {
        0.72
    } else if matches!(kind, "cV" | "cI") {
        0.56
    } else if matches!(kind, "V" | "I" | "sV" | "ammeter" | "voltmeter") {
        0.50
    } else {
        0.34
    }
}

impl BranchFrame {
    fn between(a: Point, b: Point) -> Self {
        let dx = b.0 - a.0;
        let dy = b.1 - a.1;
        let length = dx.hypot(dy);
        let half = 0.38f32.min(length * 0.32);
        Self {
            mid: Point((a.0 + b.0) / 2., (a.1 + b.1) / 2.),
            ux: dx / length,
            uy: dy / length,
            half,
            height: 0.15f32.min(half * 0.6),
        }
    }

    fn point(&self, x: f32, y: f32) -> Point {
        Point(
            self.mid.0 + self.ux * x - self.uy * y,
            self.mid.1 + self.uy * x + self.ux * y,
        )
    }

    fn symbol(&self, draw: &mut Drawing, kind: &str, american: bool) -> Result<()> {
        let (half, h) = (self.half, self.height);
        match kind {
            "R" | "vR" => {
                if american {
                    let mut points = vec![self.point(-half, 0.)];
                    for i in 0..7 {
                        let jitter_y = if draw.fine30 {
                            1.0 + (draw.random_unit() * 2.0 - 1.0) * 0.06 * draw.naturalness
                        } else {
                            1.0
                        };
                        let jitter_x = if draw.fine30 {
                            (draw.random_unit() * 2.0 - 1.0) * half * 0.025 * draw.naturalness
                        } else {
                            0.0
                        };
                        points.push(self.point(
                            -half + half * (i as f32 + 0.5) / 3.5 + jitter_x,
                            if i % 2 == 0 { h } else { -h } * jitter_y,
                        ));
                    }
                    points.push(self.point(half, 0.));
                    draw.path(points);
                } else {
                    draw.path(vec![
                        self.point(-half, 0.),
                        self.point(-half, h),
                        self.point(half, h),
                        self.point(half, 0.),
                        self.point(half, -h),
                        self.point(-half, -h),
                        self.point(-half, 0.),
                    ]);
                }
                if kind == "vR" {
                    self.tuning_arrow(draw, half * 0.65, h * 1.70);
                }
            }
            "C" | "vC" => {
                self.plates(draw, [(-0.055, h * 1.5), (0.055, h * 1.5)]);
                if kind == "vC" {
                    self.tuning_arrow(draw, half * 0.58, h * 1.80);
                }
            }
            "L" => self.coil(draw),
            "V" | "I" | "sV" | "ammeter" | "voltmeter" => self.round_symbol(draw, kind),
            "cV" | "cI" => self.diamond_source(draw, kind),
            "battery1" => self.plates(draw, [(0.055, h * 1.5), (-0.055, h * 0.75)]),
            "D" | "led" => {
                draw.line(self.point(-half, 0.), self.point(-h, 0.));
                draw.line(self.point(h, 0.), self.point(half, 0.));
                draw.path(vec![
                    self.point(-h, -h),
                    self.point(h, 0.),
                    self.point(-h, h),
                    self.point(-h, 0.),
                    self.point(-h, -h),
                ]);
                draw.line_through(self.point(h, -h), self.point(h, 0.), self.point(h, h));
                if kind == "led" {
                    draw.arrow(self.point(0., h * 1.7), self.point(h * 0.9, h * 2.6));
                    draw.arrow(self.point(h * 0.9, h * 1.7), self.point(h * 1.8, h * 2.6));
                }
            }
            "switch" | "closing switch" | "opening switch" => {
                draw.dot(self.point(-half, 0.), true);
                draw.dot(self.point(half, 0.), true);
                draw.line(
                    self.point(-half + 0.055, 0.),
                    self.point(half - 0.055, h * 1.7),
                );
                if kind != "switch" {
                    let (a, b) = if kind == "closing switch" {
                        (self.point(0., h * 2.5), self.point(0., h * 0.8))
                    } else {
                        (self.point(0., h * 0.8), self.point(0., h * 2.5))
                    };
                    draw.arrow(a, b);
                }
            }
            _ => return Err(Error::new("invalid_layout", "不支持的电路元件")),
        }
        Ok(())
    }

    fn plates(&self, draw: &mut Drawing, plates: [(f32, f32); 2]) {
        draw.line(self.point(-self.half, 0.), self.point(-0.055, 0.));
        draw.line(self.point(0.055, 0.), self.point(self.half, 0.));
        for (x, height) in plates {
            draw.line_through(
                self.point(x, -height),
                self.point(x, 0.),
                self.point(x, height),
            );
        }
    }

    fn coil(&self, draw: &mut Drawing) {
        let half = self.half;
        let radius = half / 4.;
        let mut points = Vec::new();
        for loop_index in 0..4 {
            for i in 0..=12 {
                let t = PI - i as f32 * PI / 12.;
                points.push(self.point(
                    -half + radius * (2. * loop_index as f32 + 1.) + radius * t.cos(),
                    radius * t.sin() * 1.9,
                ));
            }
        }
        draw.path(points);
    }

    fn round_symbol(&self, draw: &mut Drawing, kind: &str) {
        let (half, h) = (self.half, self.height);
        let radius = 0.32f32.min(half);
        draw.line(self.point(-half, 0.), self.point(-radius, 0.));
        draw.line(self.point(radius, 0.), self.point(half, 0.));
        draw.contact_circle(self.mid, radius, self.uy.atan2(self.ux));
        if matches!(kind, "ammeter" | "voltmeter") {
            // Leads follow the branch. The letter stays upright even on a reversed branch.
            let x = radius * 0.4;
            let y = radius * 0.53 * if kind == "ammeter" { 1. } else { -1. };
            let Point(cx, cy) = self.mid;
            draw.path(vec![
                Point(cx - x, cy - y),
                Point(cx, cy + y),
                Point(cx + x, cy - y),
            ]);
            if kind == "ammeter" {
                let bar = cy - y * 0.2;
                draw.line(Point(cx - x * 0.6, bar), Point(cx + x * 0.6, bar));
            }
        } else if kind == "I" {
            draw.arrow(
                self.point(-radius * 0.55, 0.),
                self.point(radius * 0.55, 0.),
            );
        } else if kind == "V" {
            let plus = self.point(radius * 0.48, 0.);
            let minus = self.point(-radius * 0.48, 0.);
            let mark = h * 0.36;
            draw.line(Point(plus.0 - mark, plus.1), Point(plus.0 + mark, plus.1));
            draw.line(Point(plus.0, plus.1 - mark), Point(plus.0, plus.1 + mark));
            draw.line(
                Point(minus.0 - mark, minus.1),
                Point(minus.0 + mark, minus.1),
            );
        } else {
            draw.path(
                (0..=24)
                    .map(|i| {
                        let x = -radius * 0.6 + i as f32 * radius * 1.2 / 24.;
                        // 2026-10-22：交流波形保持正立，仅支路引线与端子随方向旋转。
                        Point(
                            self.mid.0 + x,
                            self.mid.1 + (i as f32 * 2. * PI / 24.).sin() * h * 0.7,
                        )
                    })
                    .collect(),
            );
        }
    }

    fn tuning_arrow(&self, draw: &mut Drawing, ax: f32, ay: f32) {
        // Pick the diagonal across [-ax, ax] x [-ay, ay] whose world vector points upper-right,
        // so (a -> b) and (b -> a) draw the same upright tuning arrow.
        let mut best = (1f32, 1f32, f32::NEG_INFINITY);
        for sx in [-1f32, 1f32] {
            for sy in [-1f32, 1f32] {
                let vx = self.ux * sx * ax - self.uy * sy * ay;
                let vy = self.uy * sx * ax + self.ux * sy * ay;
                let score = vx * 0.99 + vy * 1.01;
                if score > best.2 {
                    best = (sx, sy, score);
                }
            }
        }
        draw.arrow(
            self.point(-best.0 * ax, -best.1 * ay),
            self.point(best.0 * ax, best.1 * ay),
        );
    }

    fn diamond_source(&self, draw: &mut Drawing, kind: &str) {
        let (half, h) = (self.half, self.height);
        let rx = 0.34f32.min(half);
        let ry = 0.28f32.min(half * 0.82);
        draw.line(self.point(-half, 0.), self.point(-rx, 0.));
        draw.line(self.point(rx, 0.), self.point(half, 0.));
        let (top_x, top_y, bot_x, bot_y) = if draw.fine30 {
            let n = draw.naturalness;
            (
                (draw.random_unit() * 2.0 - 1.0) * rx * 0.04 * n,
                ry * (1.0 + (draw.random_unit() * 2.0 - 1.0) * 0.04 * n),
                (draw.random_unit() * 2.0 - 1.0) * rx * 0.04 * n,
                -ry * (1.0 + (draw.random_unit() * 2.0 - 1.0) * 0.04 * n),
            )
        } else {
            (0., ry, 0., -ry)
        };
        draw.path(vec![
            self.point(-rx, 0.),
            self.point(top_x, top_y),
            self.point(rx, 0.),
            self.point(bot_x, bot_y),
            self.point(-rx, 0.),
        ]);
        if kind == "cI" {
            draw.arrow(self.point(-rx * 0.52, 0.), self.point(rx * 0.52, 0.));
        } else {
            let plus = self.point(rx * 0.44, 0.);
            let minus = self.point(-rx * 0.44, 0.);
            let mark = h * 0.32;
            draw.line(Point(plus.0 - mark, plus.1), Point(plus.0 + mark, plus.1));
            draw.line(Point(plus.0, plus.1 - mark), Point(plus.0, plus.1 + mark));
            draw.line(
                Point(minus.0 - mark, minus.1),
                Point(minus.0 + mark, minus.1),
            );
        }
    }

    fn annotate(
        &self,
        draw: &mut Drawing,
        segment: &Segment,
        outward: bool,
        labels: &mut Vec<(String, Point, i32, i32)>,
    ) {
        let kind = segment.kind.as_str();
        let half = self.half;
        let horizontal = outward && self.uy.abs() <= 0.5;
        let mut lanes = [0usize; 2];
        for label in &segment.labels {
            let side = if label.kind == 'a' {
                -label.side
            } else {
                label.side
            };
            let occupied = &mut lanes[usize::from(side > 0.)];
            let base = if horizontal {
                horizontal_clearance(kind, side > 0.)
            } else if side > 0. && matches!(kind, "led" | "closing switch" | "opening switch") {
                0.85
            } else if matches!(kind, "vR" | "vC" | "cV" | "cI") {
                0.62
            } else if matches!(kind, "ammeter" | "voltmeter") {
                0.60
            } else {
                0.48
            };
            let step = if horizontal { 0.62 } else { 0.55 };
            let offset = base + *occupied as f32 * step;
            *occupied += 1;
            let has_arrow = matches!(label.kind, 'i' | 'v');
            let pos = if has_arrow {
                let arrow_gap = if horizontal { 0.18 } else { 0.34 };
                self.point(0., (offset + arrow_gap) * side)
            } else {
                self.point(0., offset * side)
            };
            let h_anchor = if self.uy.abs() > 0.5 {
                if -self.uy * side < 0. { -1 } else { 1 }
            } else {
                0
            };
            let v_anchor = if horizontal {
                if self.ux * side > 0. { -1 } else { 1 }
            } else {
                0
            };
            labels.push((label.text.clone(), pos, h_anchor, v_anchor));
            if has_arrow {
                draw.arrow(
                    self.point(-half * 1.1 * label.direction, (offset + 0.05) * side),
                    self.point(half * 1.1 * label.direction, (offset + 0.05) * side),
                );
            }
        }
    }
}
