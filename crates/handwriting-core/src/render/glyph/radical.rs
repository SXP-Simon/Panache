//! 2026-10-24：根钩沿主字体的起笔/转折比例绘制，正文、根指数及顶线覆盖坐标保持不变。
use super::{Glyph, Glyphs, PenGesture, PositionedGlyph};
use crate::text::Node;
use crate::{MathWritingStyle, Result};
use image::{GrayImage, imageops::FilterType};

mod native_roof;

#[derive(Clone, Copy)]
pub(super) struct RootPen {
    size: f32,
    diameter: f32,
}

pub(super) struct RootShape {
    start_y: f32,
    lead_y: f32,
    foot_x: f32,
    neat: [(f32, f32); 5],
}
fn mean(values: impl Iterator<Item = f32>) -> f32 {
    let (sum, count) = values.fold((0.0, 0usize), |(sum, count), value| {
        (sum + value, count + 1)
    });
    sum / count as f32
}

impl RootShape {
    pub fn sample(font: &fontdue::Font) -> Self {
        let fallback = Self {
            start_y: 0.66,
            lead_y: 0.57,
            foot_x: 0.40,
            neat: [(0., 0.66), (0.15, 0.52), (0.40, 1.), (0.72, 0.50), (1., 0.)],
        };
        if font.lookup_glyph_index('√') == 0 {
            return fallback;
        }
        let (m, data) = font.rasterize('√', 96.);
        if m.width < 8 || m.height < 12 {
            return fallback;
        }
        let ink: Vec<_> = data
            .iter()
            .enumerate()
            .filter(|(_, p)| **p >= 128)
            .map(|(i, _)| ((i % m.width) as f32, (i / m.width) as f32))
            .collect();
        if ink.len() < 8 {
            return fallback;
        }
        let min_x = ink.iter().map(|p| p.0).fold(f32::INFINITY, f32::min);
        let max_y = ink.iter().map(|p| p.1).fold(0., f32::max);
        // 多数手写字库的√只有钩部，并不自带顶线；从上升臂最高点取得接点。
        let roof_y = ink.iter().map(|p| p.1).fold(f32::INFINITY, f32::min);
        let roof_x = mean(ink.iter().filter(|p| p.1 <= roof_y + 1.).map(|p| p.0));
        if max_y - roof_y < 8. || roof_x - min_x < 4. {
            return fallback;
        }
        let start_y = mean(ink.iter().filter(|p| p.0 <= min_x + 1.).map(|p| p.1));
        let foot = mean(ink.iter().filter(|p| p.1 >= max_y - 1.).map(|p| p.0));
        let lead_x = min_x + (foot - min_x) * 0.45;
        let lead_y = ink
            .iter()
            .filter(|p| (p.0 - lead_x).abs() <= 1.5)
            .map(|p| p.1)
            .fold(start_y, f32::min);
        // Take the middle of the ascending stroke below the roof. A wide
        // horizontal cap in the source font must not push its corner right.
        let arm_x = |fraction: f32| {
            let y = roof_y + (max_y - roof_y) * fraction;
            mean(
                ink.iter()
                    .filter(|p| (p.1 - y).abs() <= 1.)
                    .map(|p| p.0)
                    .filter(|&x| x > foot),
            )
        };
        let upper = arm_x(0.16);
        let middle = arm_x(0.50);
        let corner = upper + (upper - middle) * (0.16 / 0.34);
        let mut neat = fallback.neat;
        if corner.is_finite() && corner > foot && middle > foot {
            let w = corner - min_x;
            let h = max_y - roof_y;
            // At the left shoulder and the bottom, opposite sides of a
            // thick stroke can share a column. Use an interior landmark.
            let shoulder = ink
                .iter()
                .filter(|p| p.0 >= min_x && p.0 < foot)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some(&(sx, sy)) = shoulder {
                neat = [
                    (0., (start_y - roof_y) / h),
                    ((sx - min_x) / w, (sy - roof_y) / h),
                    ((foot - min_x) / w, 1.),
                    ((middle - min_x) / w, 0.50),
                    (1., 0.),
                ];
            }
        }
        Self {
            start_y: ((start_y - roof_y) / (max_y - roof_y)).clamp(0.45, 0.83),
            lead_y: ((lead_y - roof_y) / (max_y - roof_y)).clamp(0.42, 0.82),
            foot_x: ((foot - min_x) / (roof_x - min_x)).clamp(0.26, 0.60),
            neat,
        }
    }

    fn neat_hook(&self, offset: i32, stem: i32, top: i32, bottom: i32) -> Vec<(f32, f32)> {
        self.neat
            .iter()
            .map(|&(x, y)| {
                (
                    (offset + 1) as f32 + x * (stem - 3) as f32,
                    top as f32 + y * (bottom - 1 - top) as f32,
                )
            })
            .collect()
    }

    fn rounded_neat_hook(
        &self,
        size: f32,
        offset: i32,
        stem: i32,
        vertical: std::ops::Range<i32>,
        roof: Option<i32>,
    ) -> Vec<(f32, f32)> {
        let points = self.neat_hook(offset, stem, vertical.start, vertical.end);
        let mut path = vec![points[0]];
        for i in 1..points.len() {
            let corner = points[i];
            let Some(next) = points
                .get(i + 1)
                .copied()
                .or_else(|| roof.map(|x| (x as f32, corner.1)))
            else {
                path.push(corner);
                break;
            };
            let previous = points[i - 1];
            let incoming = (corner.0 - previous.0).hypot(corner.1 - previous.1);
            let outgoing = (next.0 - corner.0).hypot(next.1 - corner.1);
            // Keep the font's shoulder, low reversal and rising arm. Only the
            // short turns are rounded; the long arm is never replaced by a wave.
            let turn = size
                * match i {
                    1 => 0.045,
                    2 => 0.018,
                    4 => 0.075,
                    _ => 0.018,
                };
            let radius = turn.min(incoming * 0.20).min(outgoing * 0.20);
            if radius < 0.01 {
                path.push(corner);
                continue;
            }
            path.push((
                corner.0 + (previous.0 - corner.0) * radius / incoming,
                corner.1 + (previous.1 - corner.1) * radius / incoming,
            ));
            quadratic_to(
                &mut path,
                corner,
                (
                    corner.0 + (next.0 - corner.0) * radius / outgoing,
                    corner.1 + (next.1 - corner.1) * radius / outgoing,
                ),
            );
        }
        path
    }
    fn written_hook(
        &self,
        size: f32,
        offset: i32,
        stem: i32,
        vertical: std::ops::Range<i32>,
        gesture: PenGesture,
    ) -> Vec<(f32, f32)> {
        let hand = usize::from(gesture.hand);
        let width = (stem - 3) as f32;
        let height = (vertical.end - vertical.start - 1).max(1) as f32;
        let x = (offset + 1) as f32;
        let bottom = (vertical.end - 1) as f32;
        let top = vertical.start as f32;
        let corner = x + width;
        // Place the reversal under the shoulder for an upright hand, farther
        // left for an oblique one. Keep the leading stroke low in both cases.
        let stance =
            [0.62, 0.38, 0.78, 0.46][hand] + (self.foot_x - 0.42) * 0.25 + 0.07 * gesture.entry();
        let foot = x + width * stance;
        let drop = (size * (0.155 + 0.034 * gesture.exit())).min(height * 0.23);
        let lead = (drop * (1.04 + 0.24 * gesture.entry())).min(foot - x + 0.5);
        let radius = (drop * 0.18).min((corner - foot) * 0.22);
        let mut path = vec![(foot - lead, bottom - drop)];
        quadratic_to(
            &mut path,
            (foot - 0.82 * lead, bottom - 0.34 * drop),
            (foot - radius, bottom - 0.30 * radius),
        );
        quadratic_to(
            &mut path,
            (foot, bottom + 0.35 * radius),
            (foot + radius * 0.19, bottom - radius),
        );
        // After changing direction the pen accelerates up the long arm. A
        // compact shoulder releases into the horizontal with a level tangent.
        let shoulder = (size * (0.055 + 0.018 * gesture.entry())).min(height * 0.12);
        let rise = corner - foot;
        quadratic_to(
            &mut path,
            (
                foot + rise * (0.35 + 0.13 * gesture.exit()),
                bottom - height * 0.48,
            ),
            (corner - shoulder, top + shoulder * 0.95),
        );
        quadratic_to(&mut path, (corner - shoulder * 0.60, top), (corner, top));
        path
    }

    // A single low touch turns upward almost immediately. Limit it by the
    // size of the writing as well as by the height of a short root.
    fn quick_hook(
        &self,
        size: f32,
        offset: i32,
        stem: i32,
        vertical: std::ops::Range<i32>,
        gesture: PenGesture,
    ) -> Vec<(f32, f32)> {
        let hand = usize::from(gesture.hand);
        let width = (stem - 3) as f32;
        let height = (vertical.end - vertical.start) as f32;
        let foot_ratio =
            [0.18, 0.14, 0.20, 0.16][hand] + (self.foot_x - 0.42) * 0.15 + 0.045 * gesture.entry();
        let foot = (
            (offset + 1) as f32 + width * foot_ratio,
            (vertical.end - 1) as f32,
        );
        let tap = (size
            * ([0.072, 0.048, 0.10, 0.084][hand] + 0.024 * gesture.exit()).clamp(0.03, 0.10))
        .min(height * 0.15);
        let join = ((offset + stem - 2) as f32, vertical.start as f32);
        let run = join.0 - foot.0;
        let turn = (size * 0.095).min(height * 0.10);
        let shoulder = (run * 0.23).min(turn);
        let mut path = vec![
            (foot.0 - (tap * 0.52).min(width * 0.22), foot.1 - tap),
            foot,
            (join.0 - shoulder, join.1 + turn),
        ];
        quadratic_to(&mut path, (join.0 - shoulder * 0.48, join.1), join);
        path
    }
}
impl Glyph {
    // The hook is outside the body. Check the roof against the body's first
    // ink row at each column, including diagonal contact with the adjacent columns.
    pub(super) fn roof_lift(&self, body: &Self, body_x: i32) -> i32 {
        self.lift_above(body, body_x, 0)
    }

    fn lift_above(&self, body: &Self, body_x: i32, y_offset: i32) -> i32 {
        let mut lift = 0;
        let left = (self.left - 1 - body_x - body.left).max(0) as u32;
        let right =
            (self.right() + 1 - body_x - body.left).clamp(0, body.mask.width() as i32) as u32;
        for x in left..right {
            let Some(y) = (0..body.mask.height()).find(|&y| body.mask[(x, y)][0] >= 96) else {
                continue;
            };
            let x = body_x + body.left + x as i32 - self.left;
            for sx in (x - 1).max(0)..=(x + 1).min(self.mask.width() as i32 - 1) {
                if let Some(sy) = (0..self.mask.height())
                    .rev()
                    .find(|&sy| self.mask[(sx as u32, sy)][0] >= 96)
                {
                    lift = lift.max(self.top + y_offset + sy as i32 + 2 - (body.top + y as i32));
                }
            }
        }
        lift
    }
}

impl Glyphs<'_> {
    pub(super) fn neat_rule(
        &self,
        path: &mut Vec<(f32, f32)>,
        end: f32,
        size: f32,
        family: char,
    ) -> PenGesture {
        // Even a quiet hand settles and releases. Variation reuses the existing
        // per-unit gesture without consuming the neighboring symbols' stream.
        let sample = self.touch_at(family, self.symbol_index - self.unit_index);
        let strength = self.pen.naturalness * 0.35;
        let touch = PenGesture {
            // Settle and carriage travel in the same direction. Opposite signs
            // cancel the existing gesture into a nearly ruler-straight line.
            hand: 1,
            entry: (-3. + f32::from(sample.entry) * strength)
                .round()
                .clamp(-5., -1.) as i8,
            exit: (2. + f32::from(sample.exit) * strength)
                .round()
                .clamp(-1., 4.) as i8,
        };
        // Reuse the restrained carriage and its short-span/operand-clearance
        // limits directly; a second attenuation would erase the pen movement.
        touch.extend_rule(path, end, size, false);
        touch
    }

    pub(super) fn clear_radical_index(
        &self,
        root: &Glyph,
        mut index: Option<PositionedGlyph>,
    ) -> Option<PositionedGlyph> {
        if self.layout_version >= crate::fine_edit::LayoutVersion::Fine14
            && let Some((glyph, x, y)) = &mut index
        {
            *y -= glyph.lift_above(root, -*x, *y);
        }
        index
    }
    pub(super) fn root_pen(&self, body: &[Node], size: f32) -> RootPen {
        if self.layout_version < crate::fine_edit::LayoutVersion::Fine14 {
            return RootPen {
                size,
                diameter: self.pen.thickness(size),
            };
        }
        // Use the same writing sample as the diagram pen. Sampling once at
        // 96px avoids rounding script-sized stems to whole-pixel widths.
        let reference = |latin: bool| {
            let selected = if latin { self.latin_font } else { None };
            let factor = self.root_widths[usize::from(selected.is_some())].get_or_init(|| {
                super::circuit::text_pen_width(
                    selected.unwrap_or(self.book.primary()),
                    96.,
                    self.pen.thickness(96.),
                ) / 96.
            });
            let scale = if latin { self.latin_scale } else { 1. };
            factor * (size * scale).round()
        };
        let mut counts = [0u32; 2];
        if self.latin_font.is_some() || self.latin_scale != 1. {
            count_body_faces(body, self.latin_digits, &mut counts);
        }
        let diameter = match counts {
            [_, 0] => reference(false),
            [0, _] => reference(true),
            [paper, latin] => {
                (reference(false) * paper as f32 + reference(true) * latin as f32)
                    / (paper + latin) as f32
            }
        };
        RootPen {
            size,
            diameter: diameter.max(0.75),
        }
    }

    pub(super) fn radical_stem(&self, size: f32, height: i32, body_width: u32) -> i32 {
        if self.math_writing_style == MathWritingStyle::Loose {
            // A taller radicand needs sideways travel for the fast rising arm.
            // Cap it at one em so a stack of fractions never grows unbounded.
            return (size * 0.07 + height as f32 * 0.51 + 3.)
                .min(size)
                .min(size * 0.50 + body_width as f32 * 0.40)
                .round()
                .max(10.) as i32;
        }
        (size * 0.46).round().max(10.) as i32
    }
    fn loose_root_hook(
        &self,
        size: f32,
        offset: i32,
        stem: i32,
        vertical: std::ops::Range<i32>,
        gesture: PenGesture,
    ) -> Vec<(f32, f32)> {
        if self.pen.freehand_turns {
            self.pen
                .root
                .written_hook(size, offset, stem, vertical, gesture)
        } else {
            self.pen
                .root
                .quick_hook(size, offset, stem, vertical, gesture)
        }
    }

    pub(super) fn standalone_radical(
        &mut self,
        c: char,
        size: f32,
        variant: Option<PenGesture>,
    ) -> Result<Glyph> {
        let index: &[Node] = match c {
            '∛' => &[Node::Char('3')],
            '∜' => &[Node::Char('4')],
            _ => &[],
        };
        let height = (self.pen.cap * size).round().max(2.) as i32;
        let stem = (size * 0.48).round().max(4.) as i32;
        let (offset, index_glyph) = self.radical_index(index, size, -height, height, 0)?;
        // Without a radicand the standalone sign ends at the upstroke.
        let written_neat = self.written_math && self.math_writing_style == MathWritingStyle::Neat;
        let hook = if written_neat {
            self.pen
                .root
                .rounded_neat_hook(size, offset, stem, -height..0, None)
        } else if let Some(gesture) = variant {
            self.loose_root_hook(size, offset, stem, -height..0, gesture)
        } else {
            self.pen.root.neat_hook(offset, stem, -height, 0)
        };
        let advance = (offset + stem) as f32 + size * 0.08;
        let hook = if self.pen.freehand_turns && variant.is_some() {
            self.pen
                .draw_contact(self.root_pen(&[], size).diameter, advance, &[hook], variant)?
        } else if self.layout_version >= crate::fine_edit::LayoutVersion::Fine14 {
            self.pen
                .draw_round(self.root_pen(&[], size).diameter, advance, &[hook])?
        } else {
            self.pen.draw_shaped(size, advance, &[hook])?
        };
        let Some(index_glyph) = self.clear_radical_index(&hook, index_glyph) else {
            return Ok(hook);
        };
        Self::compose(hook.advance, vec![index_glyph, (hook, 0, 0)], vec![])
    }

    pub(super) fn radical_index(
        &mut self,
        index: &[Node],
        size: f32,
        top: i32,
        height: i32,
        depth: usize,
    ) -> Result<(i32, Option<PositionedGlyph>)> {
        if index.is_empty() {
            return Ok((0, None));
        }
        let scale = if self.written_fine30 && index.len() > 1 {
            0.50
        } else {
            0.46
        };
        let idx = self.math_sequence_at(index, (size * scale).round().max(8.).min(size), depth)?;
        let offset = (idx.mask.width() as i32 - (size * 0.16).round() as i32).max(0);
        let inset = if self.math_writing_style == MathWritingStyle::Loose {
            (size * 0.12).round() as i32
        } else {
            0
        };
        let x = inset - idx.left;
        let anchor_y = if self.written_fine30 && self.math_writing_style == MathWritingStyle::Loose
        {
            (height as f32 * 0.34).min(size * 0.58)
        } else {
            height as f32 * 0.34
        };
        let y = top + anchor_y.round() as i32 - idx.bottom();
        Ok((offset, Some((idx, x, y))))
    }

    pub(super) fn radical(
        &mut self,
        body: &[Node],
        index: &[Node],
        size: f32,
        depth: usize,
    ) -> Result<Glyph> {
        let root_pen = self.root_pen(body, size);
        let separate_roofs = index.is_empty()
            && matches!(body, [Node::Radical(..)])
            && self.layout_version >= crate::fine_edit::LayoutVersion::Fine9;
        // A handwritten roof can drift toward any part of its body,
        // including an accent's long overline or the top of a matrix.
        let swept_roof = (self.math_writing_style == MathWritingStyle::Loose
            && self.layout_version >= crate::fine_edit::LayoutVersion::Fine16)
            || (self.written_math && self.math_writing_style == MathWritingStyle::Neat);
        let body = self.math_sequence_at(body, size, depth + 1)?;
        let gap = (size * 0.09).round().max(2.) as i32;
        let top = body.top - gap;
        let bottom = body.bottom().max(top + (size * 0.58).round() as i32);
        let height = bottom - top;
        let stem = self.radical_stem(size, height, body.mask.width());
        let (offset, index_glyph) = self.radical_index(index, size, top, height, depth + 1)?;
        let body_x = offset + stem + (size * 0.04).round().max(1.) as i32 - body.left;
        let right = body_x + body.right() + gap;
        let variant =
            (self.math_writing_style == MathWritingStyle::Loose).then(|| self.symbol_gesture('√'));
        let mut stroke =
            self.radical_stroke(root_pen, offset, stem, top..bottom, right, variant)?;
        if separate_roofs || swept_roof {
            let lift = stroke.roof_lift(&body, body_x);
            if lift > 0 {
                stroke = self.radical_stroke(
                    root_pen,
                    offset,
                    stem,
                    top - lift..bottom,
                    right,
                    variant,
                )?;
            }
        }
        let mut children: Vec<_> = self
            .clear_radical_index(&stroke, index_glyph)
            .into_iter()
            .collect();
        children.push((body, body_x, 0));
        children.push((stroke, 0, 0));
        Self::compose((right + gap) as f32, children, vec![])
    }

    pub(super) fn radical_stroke(
        &self,
        pen: RootPen,
        offset: i32,
        stem: i32,
        vertical: std::ops::Range<i32>,
        right: i32,
        variant: Option<PenGesture>,
    ) -> Result<Glyph> {
        let (top, bottom) = (vertical.start, vertical.end);
        let size = pen.size;
        let current = self.layout_version >= crate::fine_edit::LayoutVersion::Fine14;
        if self.written_math && self.math_writing_style == MathWritingStyle::Neat {
            let mut path =
                self.pen
                    .root
                    .rounded_neat_hook(size, offset, stem, vertical, Some(right));
            let touch = self.neat_rule(&mut path, right as f32, size, '√');
            return self.pen.draw_contact(
                pen.diameter,
                right as f32 + size * 0.08,
                &[path],
                Some(touch),
            );
        }
        if let Some(variant) = variant {
            let hand = usize::from(variant.hand);
            let mut path = self.loose_root_hook(size, offset, stem, vertical, variant);
            let join = *path.last().expect("hook has an upstroke");
            // The caller reserves this overhang past the last body pixel. A
            // quick lift may use less of it while still covering the radicand.
            let overhang = (size * 0.09).round().max(2.);
            let end = right as f32 - (overhang * [0.85, 0.25, 0.95, 0.56][hand]).floor();
            if self.layout_version >= crate::fine_edit::LayoutVersion::Fine16 {
                // The rising arm has already turned onto the roof. Carry the
                // same pen through the turn without a second touchdown.
                variant.extend_rule(&mut path, end, size, self.pen.freehand_turns);
            } else {
                let span = end - join.0;
                // Two hands carry the rule level. A third writes a straight incline;
                // the last allows a slight bow.
                let rise = (span * 0.10).min(size * 0.22);
                let bow = (span * 0.028).min(size * 0.07);
                let (mid_y, end_y) = match variant.hand {
                    2 if variant.exit() >= -0.3 => (-rise * 0.5, -rise),
                    3 if variant.exit() >= -0.3 => (-bow, bow * 0.35),
                    _ => (0., 0.),
                };
                quadratic_to(
                    &mut path,
                    (join.0 + span * 0.5, join.1 + mid_y),
                    (end, join.1 + end_y),
                );
            }
            if self.pen.variable_contact {
                return self.pen.draw_contact(
                    pen.diameter,
                    right as f32 + size * 0.08,
                    &[path],
                    Some(variant),
                );
            }
            if current {
                return self
                    .pen
                    .draw_round(pen.diameter, right as f32 + size * 0.08, &[path]);
            }
            return self
                .pen
                .draw_shaped(size, right as f32 + size * 0.08, &[path]);
        }
        if current {
            let mut hook = self.pen.root.neat_hook(offset, stem, top, bottom);
            hook.push((right as f32, top as f32));
            return self
                .pen
                .draw_round(pen.diameter, right as f32 + size * 0.08, &[hook]);
        }
        if let Some(glyph) = self.native_radical(size, offset, stem, top, bottom, right)? {
            return Ok(glyph);
        }
        let h = (bottom - top) as f32;
        let width = (stem - 3) as f32;
        let origin = (offset + 1) as f32;
        let shape = &self.pen.root;
        let start = (origin, top as f32 + h * shape.start_y);
        let foot = (origin + width * shape.foot_x, bottom as f32 - 1.);
        let control = (
            origin + width * shape.foot_x * 0.45,
            top as f32 + h * shape.lead_y,
        );
        let join = ((offset + stem - 2) as f32, top as f32);
        let mut points = Vec::new();
        for i in 0..=24 {
            let t = i as f32 / 24.;
            let u = 1. - t;
            points.push((
                u * u * start.0 + 2. * u * t * control.0 + t * t * foot.0,
                u * u * start.1 + 2. * u * t * control.1 + t * t * foot.1,
            ));
        }
        // 上升臂在原字体比例内柔和展开，两个端点仍固定在根底与顶线接点。
        let a = (foot.0 + width * 0.12, foot.1 - h * 0.18);
        let b = (join.0 - width * 0.13, join.1);
        for i in 1..=32 {
            let t = i as f32 / 32.;
            let u = 1. - t;
            points.push((
                u * u * u * foot.0
                    + 3. * u * u * t * a.0
                    + 3. * u * t * t * b.0
                    + t * t * t * join.0,
                u * u * u * foot.1
                    + 3. * u * u * t * a.1
                    + 3. * u * t * t * b.1
                    + t * t * t * join.1,
            ));
        }
        points.push((right as f32, top as f32));
        self.pen.draw(size, right as f32 + size * 0.08, &[points])
    }

    fn native_radical(
        &self,
        size: f32,
        offset: i32,
        stem: i32,
        top: i32,
        bottom: i32,
        right: i32,
    ) -> Result<Option<Glyph>> {
        let Some(source) = self.native_stroke('√', size) else {
            return Ok(None);
        };
        // 2026-10-24：仅适配根钩占用区域，保留字体原始笔触与粗细变化，不能重新描成细折线。
        let mut mask = image::imageops::resize(
            &source,
            (stem - 3).max(2) as u32,
            (bottom - top).max(2) as u32,
            FilterType::Triangle,
        );
        let origin = offset + 1;
        let bar = if self.layout_version >= crate::fine_edit::LayoutVersion::Fine12 {
            let Some(bar) =
                native_roof::extend(&mut mask, origin, top, right, self.pen.record_paths)?
            else {
                return Ok(None);
            };
            bar
        } else {
            let contact = mask
                .enumerate_pixels()
                .filter(|(_, _, p)| p[0] >= 32)
                .min_by_key(|(x, y, _)| (*y, std::cmp::Reverse(*x)))
                .map(|(x, y, _)| (x as i32, y as i32));
            let Some((cx, cy)) = contact else {
                return Ok(None);
            };
            let join = (origin + cx, top + cy);
            if let Some(bar) = self.native_bar(size, join, right) {
                bar
            } else {
                self.pen.draw(
                    size,
                    right as f32,
                    &[vec![
                        (join.0 as f32, join.1 as f32),
                        (right as f32, top as f32),
                    ]],
                )?
            }
        };
        let hook = Glyph {
            native: None,
            mask,
            advance: stem as f32,
            left: origin,
            top,
            ink: true,
        };
        Self::compose(
            right as f32 + size * 0.08,
            vec![(hook, 0, 0), (bar, 0, 0)],
            vec![],
        )
        .map(Some)
    }

    fn native_bar(&self, size: f32, join: (i32, i32), right: i32) -> Option<Glyph> {
        let source = self.native_stroke('-', size)?;
        let mask = stretch_bar(&source, (right - join.0 + 1).max(2) as u32);
        let (x, y) = mask
            .enumerate_pixels()
            .filter(|(_, _, p)| p[0] >= 128)
            .min_by_key(|(x, y, _)| (*x, *y))
            .map(|(x, y, _)| (x as i32, y as i32))?;
        Some(Glyph {
            native: None,
            mask,
            advance: right as f32,
            left: join.0 - x,
            top: join.1 - y,
            ink: true,
        })
    }

    fn native_stroke(&self, c: char, size: f32) -> Option<GrayImage> {
        let font = self.book.primary();
        if font.lookup_glyph_index(c) == 0 {
            return None;
        }
        let (m, data) = font.rasterize(c, size);
        if !data.iter().any(|alpha| *alpha >= 128) || data == font.rasterize_indexed(0, size).1 {
            return None;
        }
        Some(
            Self::trim(Glyph {
                native: None,
                mask: GrayImage::from_raw(m.width as u32, m.height as u32, data)?,
                advance: m.advance_width,
                left: 0,
                top: 0,
                ink: true,
            })
            .mask,
        )
    }
}

// Operators and indices do not select the text face of a radical. A bounded
// sample of base letters/digits is enough to mix the two weights in a long sum.
fn count_body_faces(nodes: &[Node], latin_digits: bool, counts: &mut [u32; 2]) {
    for node in nodes {
        if counts[0] + counts[1] >= 32 {
            break;
        }
        match node {
            Node::Char(c) if c.is_alphanumeric() => {
                let latin = c.is_ascii_alphabetic() || (latin_digits && c.is_ascii_digit());
                counts[usize::from(latin)] += 1;
            }
            Node::Radical(body, _)
            | Node::Accent(body, _)
            | Node::Boxed { body, .. }
            | Node::Stack { base: body, .. }
            | Node::HorizontalBrace { body, .. }
            | Node::EvalBar { body, .. }
            | Node::Cancel { body, .. }
            | Node::Prescript { base: body, .. } => count_body_faces(body, latin_digits, counts),
            Node::Fraction(a, b)
            | Node::Binomial(a, b)
            | Node::StyledBinomial {
                upper: a, lower: b, ..
            } => {
                count_body_faces(a, latin_digits, counts);
                count_body_faces(b, latin_digits, counts);
            }
            Node::InferenceRule(rule) => {
                for p in &rule.premises {
                    count_body_faces(p, latin_digits, counts);
                }
                count_body_faces(&rule.conclusion, latin_digits, counts);
                count_body_faces(&rule.left, latin_digits, counts);
                count_body_faces(&rule.right, latin_digits, counts);
            }
            Node::VerticalArrow(va) => {
                count_body_faces(&va.left, latin_digits, counts);
                count_body_faces(&va.right, latin_digits, counts);
            }
            Node::Table(table) => {
                for cell in table.rows.iter().flatten() {
                    count_body_faces(cell, latin_digits, counts);
                    if counts[0] + counts[1] >= 32 {
                        break;
                    }
                }
            }
            _ => {}
        }
    }
}

fn quadratic_to(path: &mut Vec<(f32, f32)>, control: (f32, f32), end: (f32, f32)) {
    let start = *path.last().expect("stroke has a pen-down point");
    for i in 1..=8 {
        let t = i as f32 / 8.;
        let u = 1. - t;
        path.push((
            u * u * start.0 + 2. * u * t * control.0 + t * t * end.0,
            u * u * start.1 + 2. * u * t * control.1 + t * t * end.1,
        ));
    }
}

// 2026-10-24：横画仅拉长中段，收笔尖端保持原宽，不能把透明边缘拉长成缺失的顶线。
fn stretch_bar(source: &GrayImage, width: u32) -> GrayImage {
    if width <= source.width() || source.width() < 4 {
        return image::imageops::resize(source, width, source.height(), FilterType::Triangle);
    }
    let cap = (source.width() / 4).clamp(1, 4);
    let center =
        image::imageops::crop_imm(source, cap, 0, source.width() - cap * 2, source.height())
            .to_image();
    let center = image::imageops::resize(
        &center,
        width - cap * 2,
        source.height(),
        FilterType::Triangle,
    );
    GrayImage::from_fn(width, source.height(), |x, y| {
        if x < cap {
            source[(x, y)]
        } else if x >= width - cap {
            source[(source.width() - (width - x), y)]
        } else {
            center[(x - cap, y)]
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FontBook, Parameters};
    use std::{
        collections::{HashSet, VecDeque},
        path::PathBuf,
    };
    #[test]
    fn directly_nested_roofs_leave_a_clear_row_at_small_sizes() {
        let path =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
        let book = FontBook::new(&std::fs::read(path).unwrap(), &[]).unwrap();
        let mut gs = Glyphs::new(&book);
        let formula = crate::text::parse("√(√((a)/(b)))");
        let roof_profile = |glyph: &Glyph| {
            let x = glyph.mask.width() - 7;
            let mut ink = (0..glyph.mask.height()).map(|y| glyph.mask[(x, y)][0] >= 96);
            assert_eq!(ink.find(|&covered| covered), Some(true));
            [
                true,
                ink.next().unwrap(),
                ink.next().unwrap(),
                ink.next().unwrap(),
            ]
        };

        let current = gs.node(&formula[0], 24.).unwrap();
        let ink = GrayImage::from_fn(current.mask.width(), current.mask.height(), |x, y| {
            image::Luma([u8::from(current.mask[(x, y)][0] >= 96)])
        });
        use imageproc::region_labelling::{Connectivity, connected_components};
        let labels = connected_components(&ink, Connectivity::Eight, image::Luma([0]));
        let roof_labels = |x| {
            let mut rows = (0..labels.height()).map(|y| labels[(x, y)][0]);
            let outer = rows.find(|&id| id != 0).unwrap();
            rows.find(|&id| id == 0).expect("white row between roofs");
            let inner = rows.find(|&id| id != 0).unwrap();
            assert_ne!(outer, inner, "nested roofs touch at column {x}");
            (outer, inner)
        };
        let right = ink.width() - 7;
        let roofs = roof_labels(right);
        for x in ink.width() * 2 / 3..right {
            assert_eq!(roof_labels(x), roofs, "discontinuous roof at column {x}");
        }

        gs.set_layout_version(crate::fine_edit::LayoutVersion::Fine11);
        let previous = gs.node(&formula[0], 24.).unwrap();
        let control = gs.node(&formula[0], 56.).unwrap();
        gs.set_layout_version(crate::fine_edit::LayoutVersion::Fine8);
        let saved = gs.node(&formula[0], 24.).unwrap();
        let saved_control = gs.node(&formula[0], 56.).unwrap();
        gs.set_layout_version(crate::fine_edit::LayoutVersion::Fine7);
        let original = gs.node(&formula[0], 24.).unwrap();
        assert_eq!(original.mask, saved.mask);
        assert_eq!(original.top, saved.top);

        assert_eq!(roof_profile(&saved), [true, true, true, true]);
        assert_eq!(roof_profile(&previous), [true, true, false, true]);
        assert_eq!(previous.bottom(), saved.bottom());
        assert_eq!(previous.advance, saved.advance);
        assert_eq!(control.mask, saved_control.mask);
        assert_eq!(control.top, saved_control.top);
    }

    #[test]
    fn missing_native_root_keeps_a_natural_fallback_without_replacing_real_font_ink() {
        let book =
            FontBook::new(include_bytes!("../../../assets/PanacheMathScript.ttf"), &[]).unwrap();
        assert_eq!(book.primary().lookup_glyph_index('√'), 0);
        let mut quiet = Glyphs::new(&book);
        let mut natural = Glyphs::with_parameters(
            &book,
            &Parameters {
                perturb_x_sigma: 3.,
                perturb_y_sigma: 3.,
                perturb_theta_sigma: 0.05,
                ..Parameters::default()
            },
        )
        .unwrap();
        quiet.set_layout_version(crate::fine_edit::LayoutVersion::Fine13);
        natural.set_layout_version(crate::fine_edit::LayoutVersion::Fine13);
        assert!(quiet.native_stroke('√', 54.).is_none());
        let a = quiet
            .radical_stroke(quiet.root_pen(&[], 54.), 0, 25, -50..0, 180, None)
            .unwrap();
        let b = natural
            .radical_stroke(natural.root_pen(&[], 54.), 0, 25, -50..0, 180, None)
            .unwrap();
        assert_ne!(a.mask, b.mask);
        assert_eq!(a.advance, b.advance);
        assert!(a.mask.height().abs_diff(b.mask.height()) <= 2);
    }
    #[test]
    fn sampled_root_hooks_follow_fonts_and_keep_one_connected_roof_at_all_heights() {
        let mut profiles = HashSet::new();
        for name in ["云烟体", "华阳手写体", "李国夫手写体", "霞鹜文楷"] {
            let book = FontBook::new(
                &std::fs::read(
                    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                        .join(format!("../../assets/font_assets/{name}.ttf")),
                )
                .unwrap(),
                &[],
            )
            .unwrap();
            let profile = RootShape::sample(book.primary());
            profiles.insert((
                (profile.start_y * 1000.).round() as i32,
                (profile.foot_x * 1000.).round() as i32,
            ));
            for size in [18_f32, 36., 72., 124.] {
                for factor in [0.8, 1.5, 3.] {
                    let top = -(size * factor) as i32;
                    let stem = (size * 0.46).round().max(10.) as i32;
                    for strength in [0., 1.] {
                        let mut gs = Glyphs::with_parameters(
                            &book,
                            &Parameters {
                                perturb_x_sigma: strength * 3.,
                                perturb_y_sigma: strength * 3.,
                                perturb_theta_sigma: strength * 0.05,
                                ..Parameters::default()
                            },
                        )
                        .unwrap();
                        gs.set_layout_version(crate::fine_edit::LayoutVersion::Fine13);
                        let g = gs
                            .radical_stroke(
                                gs.root_pen(&[], size),
                                4,
                                stem,
                                top..0,
                                stem + size as i32 * 4,
                                None,
                            )
                            .unwrap();
                        let ink: HashSet<_> = g
                            .mask
                            .enumerate_pixels()
                            .filter(|(_, _, p)| p[0] >= 32)
                            .map(|(x, y, _)| (x, y))
                            .collect();
                        let start = *ink.iter().next().unwrap();
                        let mut seen = HashSet::from([start]);
                        let mut queue = VecDeque::from([start]);
                        while let Some((x, y)) = queue.pop_front() {
                            for (dx, dy) in [
                                (-1, 0),
                                (1, 0),
                                (0, -1),
                                (0, 1),
                                (-1, -1),
                                (-1, 1),
                                (1, -1),
                                (1, 1),
                            ] {
                                let (xx, yy) = (x as i32 + dx, y as i32 + dy);
                                if xx >= 0
                                    && yy >= 0
                                    && ink.contains(&(xx as u32, yy as u32))
                                    && seen.insert((xx as u32, yy as u32))
                                {
                                    queue.push_back((xx as u32, yy as u32));
                                }
                            }
                        }
                        assert_eq!(
                            ink.len(),
                            seen.len(),
                            "{name} root disconnect at {size}/{factor}/{strength}"
                        );
                        let source = gs.native_stroke('√', size).unwrap();
                        let native = image::imageops::resize(
                            &source,
                            (stem - 3) as u32,
                            (-top) as u32,
                            FilterType::Triangle,
                        );
                        for (x, y, p) in native
                            .enumerate_pixels()
                            .filter(|(_, y, _)| *y >= native.height() * 2 / 3)
                        {
                            assert_eq!(
                                g.mask[(
                                    (5 + x as i32 - g.left) as u32,
                                    (top + y as i32 - g.top) as u32
                                )],
                                *p,
                                "{name}/{size}: native hook pressure and contour must be preserved"
                            );
                        }
                        assert!(g.advance >= g.right() as f32);
                    }
                }
            }
        }
        assert!(
            profiles.len() >= 2,
            "native root proportions must not collapse to one geometric template"
        );
    }
}

#[cfg(test)]
mod loose_tests;

#[cfg(test)]
mod text_pen_tests;

#[cfg(test)]
mod written_tests;
