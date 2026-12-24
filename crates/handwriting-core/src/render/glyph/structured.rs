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

    pub(super) fn prescript(
        &mut self,
        base: &[Node],
        above: &[Node],
        below: &[Node],
        size: f32,
        depth: usize,
    ) -> Result<Glyph> {
        Ok(self.prescript_with_base(base, above, below, size, depth)?.0)
    }

    pub(super) fn prescript_with_base(
        &mut self,
        base: &[Node],
        above: &[Node],
        below: &[Node],
        size: f32,
        depth: usize,
    ) -> Result<(Glyph, i32, i32, u32)> {
        let script_size = (size * 0.65).round().max(8.).min(size);
        let base = self.math_sequence_at(base, size, depth + 1)?;
        let above = (!above.is_empty())
            .then(|| self.math_sequence_at(above, script_size, depth + 1))
            .transpose()?
            .filter(|g| g.ink);
        let below = (!below.is_empty())
            .then(|| self.math_sequence_at(below, script_size, depth + 1))
            .transpose()?
            .filter(|g| g.ink);
        let pre_width = above
            .as_ref()
            .map_or(0, |g| g.mask.width())
            .max(below.as_ref().map_or(0, |g| g.mask.width()));
        let left_pad = if pre_width > 0 {
            (size * 0.03).round().max(1.) as i32
        } else {
            0
        };
        let gap = (size * 0.035).round().max(1.) as i32;
        let pre_right = left_pad + pre_width as i32;
        let base_x = pre_right + gap - base.left;
        let base_top = base.top;
        let base_bottom = base.bottom();
        let base_h = base.mask.height();
        let base_height = base_h as f32;
        let mut children = Vec::with_capacity(3);
        let mut ay = above
            .as_ref()
            .map(|g| base_top + (base_height * 0.40).round() as i32 - g.bottom());
        let mut by = below
            .as_ref()
            .map(|g| base_bottom - (base_height * 0.12).round() as i32 - g.top);
        if let (Some(above_g), Some(below_g), Some(top_y), Some(bot_y)) =
            (above.as_ref(), below.as_ref(), ay.as_mut(), by.as_mut())
        {
            let min_gap = (size * 0.06).round().max(2.) as i32;
            let overlap = (*top_y + above_g.bottom() + min_gap) - (*bot_y + below_g.top);
            if overlap > 0 {
                *top_y -= (overlap + 1) / 2;
                *bot_y += overlap / 2;
            }
        }
        if let (Some(above), Some(y)) = (above, ay) {
            let x = pre_right - above.right();
            children.push((above, x, y));
        }
        if let (Some(below), Some(y)) = (below, by) {
            let x = pre_right - below.right();
            children.push((below, x, y));
        }
        let advance = base_x as f32 + base.advance;
        children.push((base, base_x, 0));
        let glyph = Self::compose_structure(advance, children)?;
        Ok((glyph, base_top, base_bottom, base_h))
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

    pub(super) fn binomial(
        &mut self,
        upper: &[Node],
        lower: &[Node],
        size: f32,
        depth: usize,
    ) -> Result<Glyph> {
        let item_size = (size * 0.72).round().max(10.).min(size);
        let upper = self.math_sequence_at(upper, item_size, depth + 1)?;
        let lower = self.math_sequence_at(lower, item_size, depth + 1)?;
        let x_glyph = self.glyph('x', size)?;
        let axis = (x_glyph.top + x_glyph.bottom()) / 2;
        let v_gap = (size * 0.16).round().max(3.) as i32;
        let uy = axis - v_gap / 2 - upper.bottom();
        let ly = axis + (v_gap - v_gap / 2) - lower.top;
        let pad_y = (size * 0.08).round().max(2.) as i32;
        let raw_top = uy + upper.top - pad_y;
        let raw_bottom = ly + lower.bottom() + pad_y;
        let min_h = (size * 1.12).round() as i32;
        let paren_h = (raw_bottom - raw_top).max(min_h);
        let offset = (raw_top + raw_bottom) / 2 - paren_h / 2;
        let inner_w =
            (upper.mask.width().max(lower.mask.width()) as i32).max((size * 0.34).round() as i32);
        let (inset, delimiters) = self.handwritten_delimiters(
            crate::text::TableKind::Parentheses,
            inner_w,
            paren_h,
            size,
        )?;
        let side_i = (size * 0.06).round().max(1.) as i32;
        let ux = side_i + inset + (inner_w - upper.mask.width() as i32) / 2 - upper.left;
        let lx = side_i + inset + (inner_w - lower.mask.width() as i32) / 2 - lower.left;
        let advance = (side_i * 2 + inner_w + inset * 2) as f32;
        Self::compose_structure(
            advance,
            vec![
                (upper, ux, uy),
                (lower, lx, ly),
                (delimiters, side_i, offset),
            ],
        )
    }

    pub(super) fn eval_bar(
        &mut self,
        body: &[Node],
        lower: &[Node],
        upper: &[Node],
        double: bool,
        size: f32,
        depth: usize,
    ) -> Result<Glyph> {
        let body = self.math_sequence_at(body, size, depth + 1)?;
        let limit_size = (size * 0.58).round().max(8.).min(size);
        let upper = self.math_sequence_at(upper, limit_size, depth + 1)?;
        let lower = self.math_sequence_at(lower, limit_size, depth + 1)?;

        let pad_y = (size * 0.12).max(3.);
        let bar_top = (body.top as f32 - pad_y).min(-size * 0.82);
        let bar_bottom = (body.bottom() as f32 + pad_y)
            .max(size * 0.30)
            .max(bar_top + size * 1.12);
        let height = bar_bottom - bar_top;

        let stroke = self.pen.thickness(size);
        let side = (size * 0.08).round().max(1.);
        let side_i = side as i32;
        let pre_gap = (size * 0.135).max(stroke + 2.0);
        let post_gap = (size * 0.09).round().max(2.) as i32;
        let bar_sep = if double {
            (size * 0.11).max(stroke + 2.0)
        } else {
            0.
        };
        let loose = self.math_writing_style == crate::MathWritingStyle::Loose;
        let ordinal = self.delimiter_index;
        self.delimiter_index += 1;
        let touch = loose.then(|| self.touch_at('|', ordinal));
        let mut motion = if let Some(t) = touch {
            let mut rule = vec![(0., 0.)];
            t.extend_rule(&mut rule, height, size, self.pen.freehand_turns);
            rule
        } else {
            let index = if self.pen.naturalness == 0. {
                (self.pen.seed & 1) as usize
            } else {
                ordinal as usize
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
        let drift = motion.last().map_or(0., |point| point.1);
        for (pos, off) in &mut motion {
            *off -= *pos / height.max(1.) * drift;
        }
        let excursion = motion.iter().map(|p| p.1.abs()).fold(0., f32::max);
        let limit = 2.0_f32.min(size * 0.05);
        let sway_scale = (limit / excursion.max(limit)).min(1.);
        let bar_pad = stroke.ceil() + limit.ceil() + 2.;
        let xs: &[f32] = if double {
            &[bar_pad, bar_pad + bar_sep]
        } else {
            &[bar_pad]
        };
        let paths: Vec<Vec<(f32, f32)>> = xs
            .iter()
            .map(|&bx| {
                (0..=32)
                    .map(|step| {
                        let local_y = height * step as f32 / 32.;
                        let next = motion
                            .partition_point(|pt| pt.0 < local_y)
                            .min(motion.len() - 1);
                        let a = motion[next.saturating_sub(1)];
                        let b = motion[next];
                        let t = ((local_y - a.0) / (b.0 - a.0).max(f32::EPSILON)).clamp(0., 1.);
                        let off = (a.1 + (b.1 - a.1) * t) * sway_scale;
                        (bx + off, bar_top + local_y)
                    })
                    .collect()
            })
            .collect();
        let bar_canvas_w = bar_pad * 2. + bar_sep;
        let bar = self.pen.draw_contact(stroke, bar_canvas_w, &paths, touch)?;

        let body_x = side_i - body.left;
        let bar_x = side_i + body.mask.width() as i32 + pre_gap.round() as i32 - bar.left;
        let bar_right = bar_x + bar.right();
        let limit_x = bar_right + post_gap;
        let ux = limit_x - upper.left;
        let lx = limit_x - lower.left;
        let mut uy = bar_top.round() as i32 + (upper.mask.height() as i32 * 2 / 5) - upper.bottom();
        let mut ly = bar_bottom.round() as i32 - (lower.mask.height() as i32 * 2 / 5) - lower.top;
        if upper.ink && lower.ink {
            let min_gap = (size * 0.16).round().max(3.) as i32;
            let current_gap = (ly + lower.top) - (uy + upper.bottom());
            if current_gap < min_gap {
                let push = (min_gap - current_gap + 1) / 2;
                uy -= push;
                ly += push;
            }
        }
        let limit_w = (if upper.ink { upper.mask.width() } else { 0 }).max(if lower.ink {
            lower.mask.width()
        } else {
            0
        }) as i32;
        let advance = (limit_x + limit_w + side_i) as f32;
        let mut children = vec![(body, body_x, 0), (bar, bar_x, 0)];
        if upper.ink {
            children.push((upper, ux, uy));
        }
        if lower.ink {
            children.push((lower, lx, ly));
        }
        Self::compose_structure(advance, children)
    }

    pub(super) fn horizontal_brace(
        &mut self,
        over: bool,
        body: &[Node],
        label: &[Node],
        size: f32,
        depth: usize,
    ) -> Result<Glyph> {
        let body = self.math_sequence_at(body, size, depth + 1)?;
        let label_size = (size * 0.62).round().max(8.).min(size);
        let label = if label.is_empty() {
            Glyph::empty(0.)
        } else {
            self.math_sequence_at(label, label_size, depth + 1)?
        };
        let span = (body.mask.width() as f32).max((size * 0.72).max(14.));
        let bh = (size * 0.21).clamp(3.5, 14.);
        let stroke = self.pen.thickness(size);
        let loose = self.math_writing_style == crate::MathWritingStyle::Loose;
        // touch_at distinguishes braces from boxes by its '⏞' family key.
        let gesture = (self.pen.naturalness > 0.).then(|| self.touch_at('⏞', self.box_index));
        self.box_index += 1;
        let tilt = gesture.map(|t| bh * 0.10 * t.entry()).unwrap_or(0.);
        let shift = gesture
            .map(|t| (span * 0.025).min(size * 0.14).min(6.) * t.exit())
            .unwrap_or(0.);
        let mut path = horizontal_brace_curve(span, bh, over, shift, tilt);
        path.dedup_by(|a, b| (a.0 - b.0).hypot(a.1 - b.1) < 0.01);
        let brace = self
            .pen
            .draw_contact(stroke, span, &[path], gesture.filter(|_| loose))?;
        let side = (size * 0.10).round().max(1.) as i32;
        let gap = (size * 0.07).round().max(2.) as i32;
        let label_gap = (size * 0.06).round().max(2.) as i32;
        let width = body
            .mask
            .width()
            .max(brace.mask.width())
            .max(label.mask.width());
        let centered = |g: &Glyph| side + ((width - g.mask.width()) / 2) as i32 - g.left;
        let bx = centered(&body);
        let brx = centered(&brace);
        let bry = if over {
            body.top - gap - brace.bottom()
        } else {
            body.bottom() + gap - brace.top
        };
        let brace_top = brace.top;
        let brace_bottom = brace.bottom();
        let mut children = vec![(body, bx, 0), (brace, brx, bry)];
        if label.ink {
            let lx = centered(&label);
            let ly = if over {
                bry + brace_top - label_gap - label.bottom()
            } else {
                bry + brace_bottom + label_gap - label.top
            };
            children.push((label, lx, ly));
        }
        Self::compose_structure(width as f32 + (2 * side) as f32, children)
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

fn horizontal_brace_curve(
    span: f32,
    bh: f32,
    over: bool,
    shift: f32,
    tilt: f32,
) -> Vec<(f32, f32)> {
    let hook = (bh * 1.1).min(span * 0.22);
    let mid = (span * 0.5 + shift).clamp(hook * 1.2, (span - hook * 1.2).max(hook * 1.2));
    let base_y = if over { bh } else { 0. };
    let peak_y = if over { 0. } else { bh };
    let shoulder = bh * 0.46;
    let curves = [
        [
            (0., base_y),
            (0., shoulder),
            (hook * 0.35, shoulder),
            (hook, shoulder),
        ],
        [
            (hook, shoulder),
            ((mid - hook * 0.9).max(hook), shoulder),
            (mid - hook * 0.14, shoulder),
            (mid, peak_y),
        ],
        [
            (mid, peak_y),
            (mid + hook * 0.14, shoulder),
            ((mid + hook * 0.9).min(span - hook), shoulder),
            (span - hook, shoulder),
        ],
        [
            (span - hook, shoulder),
            (span - hook * 0.35, shoulder),
            (span, shoulder),
            (span, base_y),
        ],
    ];
    curves
        .into_iter()
        .flat_map(|curve| {
            (0..=10).map(move |step| {
                let t = step as f32 / 10.;
                let factors = [
                    (1. - t).powi(3),
                    3. * (1. - t).powi(2) * t,
                    3. * (1. - t) * t * t,
                    t.powi(3),
                ];
                let x = curve.iter().zip(factors).map(|(p, f)| p.0 * f).sum::<f32>();
                let y = curve.iter().zip(factors).map(|(p, f)| p.1 * f).sum::<f32>();
                (x, y + tilt * (x / span.max(1.) - 0.5))
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use crate::{
        render::glyph::{
            Glyphs,
            tests::{book, loose_glyphs},
        },
        text,
    };

    #[test]
    fn horizontal_braces_keep_body_baseline_and_label_clearance() {
        let fonts = book("云烟体");
        for mut glyphs in [Glyphs::new(&fonts), loose_glyphs(&fonts)] {
            for (source, over) in [
                ("⟦ brace[over]: x+y ; above=2 ⟧", true),
                ("⟦ brace[over]: x²+2xy+y² ; above=完全平方 ⟧", true),
                ("⟦ brace[under]: a+a+···+a ; below=n 个 ⟧", false),
                ("⟦ brace[under]: \"[0,1)\" ; below=I ⟧", false),
                ("⟦ brace[over]: x ⟧", true),
                ("⟦ brace[over]: y+g ; above=说明文字较宽 ⟧", true),
            ] {
                let nodes = text::parse(source);
                let body_nodes = match &nodes[0] {
                    text::Node::HorizontalBrace { body, .. } => body,
                    other => panic!("expected HorizontalBrace, got {other:?}"),
                };
                let body = glyphs.math_sequence_at(body_nodes, 36., 0).unwrap();
                let full = glyphs.unit(&nodes, 36., 0).unwrap();
                assert!(full.ink, "{source}");
                assert!(full.mask.width() >= body.mask.width(), "{source}");
                assert!(full.mask.height() > body.mask.height(), "{source}");
                if over {
                    assert!(full.top < body.top, "{source}");
                } else {
                    assert!(full.bottom() > body.bottom(), "{source}");
                }
            }
        }
    }
}
