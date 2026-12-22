use super::{Glyph, Glyphs, PenGesture, PositionedGlyph};
use crate::{
    Error, Result,
    text::{Arrow, BoxStyle, CancelStyle, Node},
};

impl Glyphs<'_> {
    pub(super) fn annotated_arrow(
        &mut self,
        arrow: &Arrow,
        size: f32,
        depth: usize,
    ) -> Result<Glyph> {
        let label_size = (size * 0.62).round().max(8.).min(size);
        let above = self.math_sequence_at(&arrow.above, label_size, depth + 1)?;
        let below = self.math_sequence_at(&arrow.below, label_size, depth + 1)?;
        let pad = (size * 0.24).max(4.);
        let width = (size * 1.15)
            .max(16.)
            .max(above.mask.width().max(below.mask.width()) as f32 + 2. * pad);
        let variant = (self.math_writing_style == crate::MathWritingStyle::Loose)
            .then(|| self.next_symbol_variant());
        let shaft = self.pen.arrow(arrow.kind, size, width, variant)?;
        Self::annotate(shaft, above, below, size)
    }

    pub(super) fn stack(
        &mut self,
        base: &[Node],
        above: &[Node],
        below: &[Node],
        size: f32,
        depth: usize,
    ) -> Result<Glyph> {
        let label_size = (size * 0.60).round().max(8.).min(size);
        let base = self.math_sequence_at(base, size, depth + 1)?;
        let above = self.math_sequence_at(above, label_size, depth + 1)?;
        let below = self.math_sequence_at(below, label_size, depth + 1)?;
        Self::annotate(base, above, below, size)
    }

    fn annotate(base: Glyph, above: Glyph, below: Glyph, size: f32) -> Result<Glyph> {
        let gap = (size * 0.09).round().max(2.) as i32;
        let side = (size * 0.08).round().max(1.) as i32;
        let width = base
            .mask
            .width()
            .max(above.mask.width())
            .max(below.mask.width());
        let centered = |g: &Glyph| side + ((width - g.mask.width()) / 2) as i32 - g.left;
        let ax = centered(&above);
        let bx = centered(&below);
        let x = centered(&base);
        let ay = base.top - gap - above.bottom();
        let by = base.bottom() + gap - below.top;
        Self::compose_structure(
            width as f32 + (2 * side) as f32,
            vec![(base, x, 0), (above, ax, ay), (below, bx, by)],
        )
    }

    pub(super) fn boxed(
        &mut self,
        nodes: &[Node],
        style: BoxStyle,
        size: f32,
        depth: usize,
    ) -> Result<Glyph> {
        let body = self.sequence_at(nodes, size, depth + 1)?;
        let stroke = self.pen.thickness(size);
        let px = (size * 0.18).max(3.);
        let py = (size * 0.14).max(3.);
        let gap = if style == BoxStyle::Double {
            (size * 0.10).max(stroke + 2.)
        } else {
            0.
        };
        let side = stroke.ceil() + 1.;
        let right = side + body.mask.width() as f32 + 2. * (px + gap);
        let top = body.top as f32 - py - gap;
        let bottom = body.bottom() as f32 + py + gap;
        let advance = right + side;
        let bounds = [side, top, right, bottom];
        let loose = self.math_writing_style == crate::MathWritingStyle::Loose;
        let travel = size * if loose { 0.13 } else { 0.10 };
        // Leave room for the whole pen and its antialiased edge inside the padding.
        let clearance = px.min(py) - (stroke + 1.) * 0.5 - 1.;
        let naturalness = self.pen.naturalness;
        let reach = (travel * naturalness.max(0.25)).min(0.75 * clearance);
        let frame = if self.written_boxes && reach > 0. {
            // A quiet pen still writes a shallow curve, with no per-box variation.
            let gesture = (naturalness > 0.).then(|| self.touch_at('□', self.box_index));
            let touch = gesture.unwrap_or_default();
            self.box_index += 1;
            let mut paths = written_border(bounds, size, stroke, reach, touch, style);
            if style == BoxStyle::Double {
                // The two strokes follow the same turns, preserving the space in between.
                paths.extend(written_border(
                    [side + gap, top + gap, right - gap, bottom - gap],
                    size,
                    stroke,
                    reach,
                    touch,
                    style,
                ));
            }
            self.pen
                .draw_contact(stroke, advance, &paths, gesture.filter(|_| loose))?
        } else {
            // Retain the old path for saved drafts and when the padding leaves no room to bend.
            self.pen
                .draw(size, advance, &legacy_borders(bounds, size, gap, style))?
        };
        let x = (side + gap + px).round() as i32 - body.left;
        Self::compose_structure(advance, vec![(body, x, 0), (frame, 0, 0)])
    }

    pub(super) fn cancel(
        &mut self,
        nodes: &[Node],
        style: CancelStyle,
        size: f32,
        depth: usize,
    ) -> Result<Glyph> {
        let body = self.math_sequence_at(nodes, size, depth + 1)?;
        if !body.ink {
            return Ok(body);
        }
        let stroke = (self.pen.thickness(size) * 0.80).max(0.95);
        let ox = (size * 0.08).max(2.0);
        let oy = (size * 0.05).max(1.2);
        let ink_w = body.mask.width() as f32;
        let min_span = (size * 0.28).max(6.0);
        let pad_x = ox + ((min_span - (ink_w + 2.0 * ox)).max(0.0)) * 0.5;
        let side = (stroke * 0.5 + 1.0).ceil();
        let body_left = (side + pad_x).round();
        let body_x = body_left as i32 - body.left;
        let x0 = side;
        let x1 = body_left + ink_w + pad_x;
        let y0 = body.top as f32 - oy;
        let raw_bottom = body.bottom() as f32;
        let effective_bottom = if raw_bottom > 0. && raw_bottom <= size * 0.38 {
            raw_bottom * 0.55
        } else {
            raw_bottom
        };
        let y1 = effective_bottom + oy;
        let advance = x1 + side;
        let loose = self.math_writing_style == crate::MathWritingStyle::Loose;
        let naturalness = self.pen.naturalness.max(if loose { 0.45 } else { 0.22 });
        let gesture = loose.then(|| self.touch_at('/', self.box_index));
        let bow_index = self.box_index as usize;
        self.box_index += if style == CancelStyle::Cross { 2 } else { 1 };
        let mut paths = Vec::with_capacity(2);
        if matches!(style, CancelStyle::Slash | CancelStyle::Cross) {
            paths.push(
                self.pen
                    .bowed_segment(size, naturalness, bow_index, (x0, y1), (x1, y0))
                    .collect(),
            );
        }
        if matches!(style, CancelStyle::Backslash | CancelStyle::Cross) {
            paths.push(
                self.pen
                    .bowed_segment(size, naturalness, bow_index + 1, (x0, y0), (x1, y1))
                    .collect(),
            );
        }
        let strike = self.pen.draw_contact(stroke, advance, &paths, gesture)?;
        Self::compose_structure(advance, vec![(body, body_x, 0), (strike, 0, 0)])
    }

    fn compose_structure(advance: f32, children: Vec<PositionedGlyph>) -> Result<Glyph> {
        if children.iter().map(|(g, _, _)| g.mask.len()).sum::<usize>() > 16_000_000 {
            return Err(Error::new("invalid_layout", "数学子结构超过内存预算"));
        }
        Self::compose(advance, children, vec![])
    }
}

fn corners([left, top, right, bottom]: [f32; 4]) -> [(f32, f32); 4] {
    [(left, top), (right, top), (right, bottom), (left, bottom)]
}

fn legacy_borders(
    [left, top, right, bottom]: [f32; 4],
    size: f32,
    gap: f32,
    style: BoxStyle,
) -> Vec<Vec<(f32, f32)>> {
    let mut paths = Vec::new();
    let mut border = |inset: f32| {
        let points = corners([left + inset, top + inset, right - inset, bottom - inset]);
        for (a, z) in points.into_iter().zip(points.into_iter().cycle().skip(1)) {
            if style == BoxStyle::Dashed {
                let length = (z.0 - a.0).hypot(z.1 - a.1);
                let n = (length / (size * 0.30).max(5.)).round().max(2.) as usize;
                let point = |t: f32| (a.0 + (z.0 - a.0) * t, a.1 + (z.1 - a.1) * t);
                for i in 0..n {
                    paths.push(vec![
                        point(i as f32 / n as f32),
                        point((i as f32 + 0.60) / n as f32),
                    ]);
                }
            } else {
                paths.push(vec![a, z]);
            }
        }
    };
    border(0.);
    if style == BoxStyle::Double {
        border(gap);
    }
    paths
}

fn written_border(
    bounds: [f32; 4],
    size: f32,
    stroke: f32,
    reach: f32,
    touch: PenGesture,
    style: BoxStyle,
) -> Vec<Vec<(f32, f32)>> {
    let [mut a, mut b, mut c, mut d] = corners(bounds);
    let entry = touch.entry();
    let exit = touch.exit();
    let direction = if touch.hand.is_multiple_of(2) {
        1.
    } else {
        -1.
    };
    let tilt = reach * (0.35 + 0.23 * entry) * direction;
    let swing = reach * 0.35 * exit;
    a.1 += tilt;
    b.0 += swing;
    b.1 -= 0.72 * tilt;
    c.0 -= 0.35 * swing;
    c.1 += 0.42 * tilt;
    d.0 += 0.50 * swing;
    d.1 -= 0.18 * tilt;
    let edges = [
        (a, b, 0.57 + 0.20 * entry),
        (b, c, -0.36 + 0.20 * exit),
        (c, d, -0.48 + 0.22 * exit),
        (d, a, 0.32 - 0.18 * entry),
    ];
    let mut paths = Vec::new();
    let mut outline = Vec::new();
    for (side, (a, b, bend)) in edges.into_iter().enumerate() {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let length = dx.hypot(dy);
        let bow = reach.min(length * 0.16) * bend;
        let skew = (0.34 + 0.16 * exit)
            * if side.is_multiple_of(2) {
                direction
            } else {
                -direction
            };
        let point = |t: f32| {
            let offset = bow * 4. * t * (1. - t) * (1. + skew * (2. * t - 1.));
            (
                a.0 + dx * t - dy / length * offset,
                a.1 + dy * t + dx / length * offset,
            )
        };
        if style == BoxStyle::Dashed {
            // Center each dash in its interval. The blank ends leave room for both
            // round caps at a corner, even where two strokes meet at an angle.
            let period = (size * 0.30).max(5.).max(4.25 * (stroke + 1.));
            let count = (length / period).floor().max(1.) as usize;
            for dash in 0..count {
                let accent = if (dash + side).is_multiple_of(2) {
                    entry
                } else {
                    exit
                };
                let half = 0.275 + 0.035 * accent;
                let center = dash as f32 + 0.5;
                paths.push(
                    (0..=4)
                        .map(|i| point((center - half + 2. * half * i as f32 / 4.) / count as f32))
                        .collect(),
                );
            }
        } else {
            outline.extend((0..12).map(|i| point(i as f32 / 12.)));
        }
    }
    if !outline.is_empty() {
        outline.push(outline[0]);
        paths.push(outline);
    }
    paths
}
