//! 交换图：先量出对象与标签的真实墨迹，再沿态射落笔；拥挤时放宽间距，连接关系与标签所在侧保持不变。
use super::{Glyph, Glyphs, PositionedGlyph};
use crate::{
    Error, Result,
    render::sample_coverage,
    text::diagram::{Diagram, Head, Line, Morphism, Side, Tail},
};
use image::{GrayImage, Luma};

mod layout;
use layout::{Arrangement, Extent, Measures, Point, Route, distance_to_segment, offset, unit};

/// tikz-cd writes arrow labels in script style; explicit pictures use text style.
const GRID_LABEL: f32 = 0.72;
const PLANE_LABEL: f32 = 0.86;
/// Space after a diagram, in em.
const SIDE_BEARING: f32 = 0.12;
/// Oversampling of labels that are turned along a slanted arrow.
const TURN_SAMPLES: u32 = 3;

type Stroke = Vec<Point>;

struct Written {
    objects: Vec<Glyph>,
    labels: Vec<Vec<(Glyph, (super::flow::Sequence, usize))>>,
    measures: Measures,
}

impl Glyphs<'_> {
    pub(super) fn diagram(&mut self, diagram: &Diagram, size: f32, depth: usize) -> Result<Glyph> {
        let start_flow = self.flow_state();
        let mut written = self.write_formulas(diagram, size, depth)?;
        let mut plan = Arrangement::settle(diagram, &written.measures, 1.);
        if !self.holds(&plan, &written.measures) {
            plan = Arrangement::settle(diagram, &written.measures, 0.55);
        }
        // Write smaller instead of resampling finished ink, so the pen keeps its
        // weight. Handwriting does not scale exactly, hence more than one attempt.
        for _ in 0..4 {
            let current = written.measures.size;
            if self.holds(&plan, &written.measures) || current <= 8. {
                break;
            }
            let (width, height) = plan.extent();
            let ratio = (self.page_room.0 / width).min(self.page_room.1 / height);
            let smaller = (current * ratio).floor();
            // Reset flow state so discarded sizing passes cannot shift positions.
            self.restore_flow_state(start_flow.clone());
            written = self.write_formulas(diagram, smaller.min(current - 1.).max(8.), depth)?;
            plan = Arrangement::settle(diagram, &written.measures, 0.55);
        }
        let measures = &written.measures;
        let mut children: Vec<PositionedGlyph> = Vec::new();
        for (glyph, frame) in written.objects.into_iter().zip(&plan.frames) {
            let x = frame.center.0 - (glyph.left + glyph.right()) as f32 / 2.;
            let y = frame.center.1 - measures.axis;
            children.push((glyph, x.round() as i32, y.round() as i32));
        }
        for (index, (arrow, glyphs)) in diagram.arrows.iter().zip(written.labels).enumerate() {
            for ((label, (upright, label_state)), tag) in
                arrow.labels.iter().zip(glyphs).zip(&plan.tags[index])
            {
                let glyph = if tag.angle == 0. {
                    upright
                } else {
                    let after_diagram = self.flow_state();
                    self.restore_flow_state(label_state);
                    let large = measures.label_size * TURN_SAMPLES as f32;
                    let rendered = self.math_sequence_at(&label.body, large, depth + 1);
                    self.restore_flow_state(after_diagram);
                    turned(rendered?, tag.angle)?
                };
                let x = tag.center.0 - (glyph.left + glyph.right()) as f32 / 2.;
                let y = tag.center.1 - (glyph.top + glyph.bottom()) as f32 / 2.;
                children.push((glyph, x.round() as i32, y.round() as i32));
            }
        }
        let strokes = self.arrow_strokes(diagram, &plan, measures);
        if !strokes.is_empty() {
            let loose = self.math_writing_style == crate::MathWritingStyle::Loose;
            let touch = loose.then(|| self.touch_at('→', self.symbol_index));
            let ink = self
                .pen
                .draw_contact(measures.stroke, 0., &strokes, touch)?;
            children.push((ink, 0, 0));
        }
        if children.iter().map(|(g, _, _)| g.mask.len()).sum::<usize>() > 32_000_000 {
            return Err(Error::new("invalid_layout", "交换图超过内存预算"));
        }
        let mut result = Self::compose(0., children, vec![])?;
        result.left = 0;
        // One row reads on with the text around it. Taller diagrams, like TikZ,
        // are centered on the mathematical axis of the line.
        if !plan.single_row {
            result.top = (measures.axis - result.mask.height() as f32 / 2.).round() as i32;
        }
        result.advance = result.mask.width() as f32 + measures.size * SIDE_BEARING;
        Ok(result)
    }

    /// Whether the finished ink fits the page without resampling.
    fn holds(&self, plan: &Arrangement, m: &Measures) -> bool {
        let (width, height) = plan.extent();
        let nib = 2. * m.stroke + 2.;
        width + nib + m.size * SIDE_BEARING <= self.page_room.0 && height + nib <= self.page_room.1
    }

    fn write_formulas(&mut self, diagram: &Diagram, size: f32, depth: usize) -> Result<Written> {
        use crate::text::diagram::Placement;
        let scale = match diagram.placement {
            Placement::Grid { .. } => GRID_LABEL,
            Placement::Plane => PLANE_LABEL,
        };
        let label_size = (size * scale).round().max(8.).min(size);
        let objects = diagram
            .objects
            .iter()
            .map(|object| self.math_sequence_at(&object.body, size, depth + 1))
            .collect::<Result<Vec<_>>>()?;
        let labels = diagram
            .arrows
            .iter()
            .map(|arrow| {
                arrow
                    .labels
                    .iter()
                    .map(|label| {
                        let state = self.flow_state();
                        let glyph = self.math_sequence_at(&label.body, label_size, depth + 1)?;
                        Ok((glyph, state))
                    })
                    .collect::<Result<Vec<_>>>()
            })
            .collect::<Result<Vec<_>>>()?;
        let (axis, barb, wing) = self.pen.arrow_metrics(size);
        let measures = Measures {
            size,
            label_size,
            axis,
            barb,
            wing,
            stroke: self.pen.thickness(size),
            objects: objects.iter().map(Extent::of).collect(),
            labels: labels
                .iter()
                .map(|row| {
                    row.iter()
                        .map(|(g, _)| (g.mask.width() as f32, g.mask.height() as f32))
                        .collect()
                })
                .collect(),
        };
        Ok(Written {
            objects,
            labels,
            measures,
        })
    }

    /// Move only the centreline, before separating double shafts, clipping
    /// labels or cutting dashes. A short collar protects both end tangents.
    fn ink_route(&self, route: &Route, m: &Measures, index: usize) -> Stroke {
        let naturalness = self.pen.naturalness;
        if !self.sketched_lines || naturalness == 0. {
            return match route.points.as_slice() {
                [a, b] => self
                    .pen
                    .bowed_segment(m.size, naturalness, index, *a, *b)
                    .collect(),
                _ => route.dense(1.),
            };
        }
        let path = route.dense(0.8);
        let collar = 1.75 * m.barb;
        let free = route.length() - 2. * collar;
        if free < 8. {
            return path;
        }
        let hand = self.touch_at('→', index as u64);
        let reach = (m.size * 0.038).min(2.1).min(free * 0.023) * naturalness;
        let mut ink = path.clone();
        let mut along = 0.;
        for (offset, triple) in path.windows(3).enumerate() {
            let (a, p, b) = (triple[0], triple[1], triple[2]);
            along += (p.0 - a.0).hypot(p.1 - a.1);
            let t = (along - collar) / free;
            if !(0.0..1.0).contains(&t) {
                continue;
            }
            let u = std::f32::consts::PI * t;
            // Slow wrist drift plus one smaller correction. No independent
            // point noise: denser sampling must not make the shaft rougher.
            let sway = 0.68 * hand.entry() + 0.32 * hand.exit() * (2. * u).sin();
            let drift = reach * u.sin().powi(2) * sway;
            let (dx, dy) = unit(a, b);
            ink[offset + 1] = (p.0 - dy * drift, p.1 + dx * drift);
        }
        ink
    }

    fn arrow_strokes(&self, diagram: &Diagram, plan: &Arrangement, m: &Measures) -> Vec<Stroke> {
        let mut strokes = Vec::new();
        for (index, arrow) in diagram.arrows.iter().enumerate() {
            if arrow.line == Line::None {
                continue;
            }
            let route = &plan.routes[index];
            let path = self.ink_route(route, m, index);
            let path = Route { points: path };
            let separation = m.separation(arrow.line);
            let double = arrow.line == Line::Double;
            // Parallel shafts end where they meet the wings, not at the tip.
            let inset = if double {
                m.barb * separation / m.wing
            } else {
                0.
            };
            let start = match arrow.tail {
                Tail::HookLeft | Tail::HookRight => m.wing * 0.62,
                Tail::Feather => m.barb,
                Tail::Arrow => inset,
                Tail::None | Tail::Bar => 0.,
            };
            let end = if arrow.head == Head::None { 0. } else { inset };
            let shaft = path.trimmed(start, end);
            let shafts = if double {
                vec![shaft.shifted(separation), shaft.shifted(-separation)]
            } else {
                vec![shaft]
            };
            let covered = |p: Point| {
                let behind_label = arrow
                    .labels
                    .iter()
                    .zip(&plan.tags[index])
                    .any(|(l, tag)| l.side == Side::Center && tag.covers(p, m.size * 0.09));
                behind_label
                    || diagram.arrows.iter().zip(&plan.routes).skip(index + 1).any(
                        |(later, crossing)| {
                            later.over
                                && ![later.from, later.to]
                                    .iter()
                                    .any(|end| [arrow.from, arrow.to].contains(end))
                                && crossing.points.windows(2).any(|pair| {
                                    distance_to_segment(p, pair[0], pair[1]) < m.size * 0.17
                                })
                        },
                    )
            };
            for shaft in shafts {
                for run in shaft.runs(covered) {
                    match arrow.line {
                        Line::Dashed => run.dashes(m.dash(), 0.56, &mut strokes),
                        Line::Dotted => run.dashes(m.dash() * 0.62, 0.02, &mut strokes),
                        _ => strokes.push(run.points),
                    }
                }
            }
            endpoints(arrow, &path, m, &mut strokes);
        }
        strokes
    }
}

fn endpoints(arrow: &Morphism, path: &Route, m: &Measures, strokes: &mut Vec<Stroke>) {
    tail_strokes(arrow.tail, path, m, strokes);
    let tips = match arrow.head {
        Head::None => 0,
        Head::Arrow => 1,
        Head::Two => 2,
    };
    for tip in 0..tips {
        strokes.push(chevron(path, tip as f32 * m.barb * 0.62, m));
    }
}

/// An open arrowhead pointing along the path, `back` before its end.
fn chevron(path: &Route, back: f32, m: &Measures) -> Stroke {
    let length = path.length();
    let tip = path.at_distance(length - back);
    let from = path.at_distance((length - back - m.barb).max(0.));
    let heading = unit(from, tip);
    let base = offset(tip, heading, -m.barb);
    let normal = (heading.1, -heading.0);
    vec![
        offset(base, normal, m.wing),
        tip,
        offset(base, normal, -m.wing),
    ]
}

fn tail_strokes(tail: Tail, path: &Route, m: &Measures, strokes: &mut Vec<Stroke>) {
    let start = path.points[0];
    let heading = unit(start, path.at_distance(m.barb));
    let normal = (heading.1, -heading.0);
    match tail {
        Tail::None => {}
        Tail::Bar => strokes.push(vec![
            offset(start, normal, m.wing * 0.9),
            offset(start, normal, -m.wing * 0.9),
        ]),
        Tail::Arrow | Tail::Feather => {
            let ahead = offset(start, heading, m.barb);
            let (wings, tip) = if tail == Tail::Arrow {
                (ahead, start)
            } else {
                (start, ahead)
            };
            strokes.push(vec![
                offset(wings, normal, m.wing),
                tip,
                offset(wings, normal, -m.wing),
            ]);
        }
        Tail::HookLeft | Tail::HookRight => {
            let radius = m.wing * 0.62;
            let side = if tail == Tail::HookLeft { 1. } else { -1. };
            let root = offset(start, heading, radius);
            let mut curl: Stroke = (0..=12)
                .map(|i| {
                    let turn = std::f32::consts::PI * i as f32 / 12.;
                    let back = offset(root, heading, -radius * turn.sin());
                    offset(back, normal, side * radius * (1. - turn.cos()))
                })
                .collect();
            let end = offset(root, normal, side * radius * 2.);
            curl.push(offset(end, heading, radius * 0.45));
            strokes.push(curl);
        }
    }
}

/// Turn oversampled writing counterclockwise by `angle` and return it at its final size.
fn turned(large: Glyph, angle: f32) -> Result<Glyph> {
    let samples = TURN_SAMPLES as f32;
    let (sin, cos) = angle.sin_cos();
    let (w, h) = (
        large.mask.width() as f32 / samples,
        large.mask.height() as f32 / samples,
    );
    let width = (w * cos.abs() + h * sin.abs()).ceil() as u32 + 2;
    let height = (w * sin.abs() + h * cos.abs()).ceil() as u32 + 2;
    Glyphs::check_size(width, height)?;
    let middle = (width as f32 / 2., height as f32 / 2.);
    let turn = |source: &GrayImage| {
        GrayImage::from_fn(width, height, |x, y| {
            let mut sum = 0u32;
            for j in 0..TURN_SAMPLES {
                for i in 0..TURN_SAMPLES {
                    let dx = x as f32 + (i as f32 + 0.5) / samples - middle.0;
                    let dy = y as f32 + (j as f32 + 0.5) / samples - middle.1;
                    let sx = (dx * cos - dy * sin + w / 2.) * samples - 0.5;
                    let sy = (dx * sin + dy * cos + h / 2.) * samples - 0.5;
                    sum += u32::from(sample_coverage(source, sx.into(), sy.into()));
                }
            }
            Luma([(sum / (TURN_SAMPLES * TURN_SAMPLES)) as u8])
        })
    };
    let mut native = large.native;
    if let Some(layer) = &mut native {
        // Forward map of the exact inverse raster transform above. Keep
        // slanted labels attached to the same shaft and on the same side.
        layer.map(|(x, y)| {
            let dx = (x + 0.5) / samples - w / 2.;
            let dy = (y + 0.5) / samples - h / 2.;
            (
                dx * cos + dy * sin + middle.0 - 0.5,
                dy * cos - dx * sin + middle.1 - 0.5,
            )
        });
        layer.residual = layer.residual.as_ref().map(turn);
    }
    Ok(Glyphs::trim(Glyph {
        native,
        mask: turn(&large.mask),
        advance: width as f32,
        left: 0,
        top: 0,
        ink: large.ink,
    }))
}

#[cfg(test)]
mod tests;
