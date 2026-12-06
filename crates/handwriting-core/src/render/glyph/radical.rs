//! 2026-10-24：根钩沿主字体的起笔/转折比例绘制，正文、根指数及顶线覆盖坐标保持不变。
use super::{Glyph, Glyphs, PositionedGlyph};
use crate::text::Node;
use crate::{MathWritingStyle, Result};
use image::{GrayImage, imageops::FilterType};

pub(super) struct RootShape {
    start_y: f32,
    lead_y: f32,
    foot_x: f32,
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
        Self {
            start_y: ((start_y - roof_y) / (max_y - roof_y)).clamp(0.45, 0.83),
            lead_y: ((lead_y - roof_y) / (max_y - roof_y)).clamp(0.42, 0.82),
            foot_x: ((foot - min_x) / (roof_x - min_x)).clamp(0.26, 0.60),
        }
    }
}
impl Glyph {
    // The hook is outside the body. Check the roof against the body's first
    // ink row at each column, including diagonal contact with the adjacent columns.
    pub(super) fn roof_lift(&self, body: &Self, body_x: i32) -> i32 {
        let mut lift = 0;
        for x in 0..body.mask.width() {
            let Some(y) = (0..body.mask.height()).find(|&y| body.mask[(x, y)][0] >= 96) else {
                continue;
            };
            let x = body_x + body.left + x as i32 - self.left;
            for sx in (x - 1).max(0)..=(x + 1).min(self.mask.width() as i32 - 1) {
                if let Some(sy) = (0..self.mask.height())
                    .rev()
                    .find(|&sy| self.mask[(sx as u32, sy)][0] >= 96)
                {
                    lift = lift.max(self.top + sy as i32 + 2 - (body.top + y as i32));
                }
            }
        }
        lift
    }
}

impl Glyphs<'_> {
    pub(super) fn standalone_radical(&mut self, c: char, size: f32, variant: u8) -> Result<Glyph> {
        let index: &[Node] = match c {
            '∛' => &[Node::Char('3')],
            '∜' => &[Node::Char('4')],
            _ => &[],
        };
        let height = (self.pen.cap * size).round().max(2.) as i32;
        let stem = (size * 0.48).round().max(4.) as i32;
        let (offset, index_glyph) = self.radical_index(index, size, -height, height, 0)?;
        let right = offset + stem + (0.17 * size).round() as i32;
        let hook = self.radical_stroke(size, offset, stem, -height..0, right, Some(variant))?;
        let Some(index_glyph) = index_glyph else {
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
        let idx = self.math_sequence_at(index, (size * 0.46).round().max(8.).min(size), depth)?;
        let offset = (idx.mask.width() as i32 - (size * 0.16).round() as i32).max(0);
        let x = -idx.left;
        let y = top + (height as f32 * 0.34).round() as i32 - idx.bottom();
        Ok((offset, Some((idx, x, y))))
    }

    pub(super) fn fraction_bar(
        &mut self,
        size: f32,
        axis: i32,
        width: i32,
        advance: f32,
    ) -> Result<Glyph> {
        let start = (1., axis as f32);
        let end = (width - 1) as f32;
        if self.math_writing_style == MathWritingStyle::Loose {
            // Keep the bow inside the clearance already reserved for the fraction bar.
            let rise = (size * 0.052).min((end - start.0) * 0.06);
            let variant = self.next_symbol_variant();
            return self
                .pen
                .draw_shaped(size, advance, &[swept_rule(start, end, rise, variant)]);
        }
        self.pen.draw(size, advance, &[vec![start, (end, start.1)]])
    }

    pub(super) fn radical_stroke(
        &self,
        size: f32,
        offset: i32,
        stem: i32,
        vertical: std::ops::Range<i32>,
        right: i32,
        variant: Option<u8>,
    ) -> Result<Glyph> {
        let (top, bottom) = (vertical.start, vertical.end);
        if let Some(variant) = variant {
            let origin = (offset + 1) as f32;
            let width = (stem - 3) as f32;
            let height = (bottom - top) as f32;
            let shape = &self.pen.root;
            let foot = (origin + width * shape.foot_x, bottom as f32 - 1.);
            let join = (origin + width, top as f32);
            // A short pickup, a narrow descending stroke and a rising arm which
            // turns into the roof before the radicand begins.
            let mut path = vec![(origin, top as f32 + height * shape.start_y)];
            let shoulder = (
                origin + width * 0.20,
                top as f32 + height * (shape.lead_y - 0.12 + f32::from(variant) * 0.025),
            );
            quadratic_to(
                &mut path,
                (origin + width * 0.13, shoulder.1 - size * 0.03),
                shoulder,
            );
            quadratic_to(
                &mut path,
                (shoulder.0 + width * 0.10, shoulder.1 + height * 0.035),
                foot,
            );
            let knee = (join.0 - width * 0.22, join.1 + height * 0.13);
            quadratic_to(
                &mut path,
                (foot.0 + width * 0.07, foot.1 - height * 0.34),
                knee,
            );
            quadratic_to(
                &mut path,
                (join.0 - width * 0.14, join.1 + size * 0.012),
                join,
            );
            let rise = (size * 0.11).min((right as f32 - join.0) * 0.075);
            path.extend(
                swept_rule(join, right as f32, rise, variant)
                    .into_iter()
                    .skip(1),
            );
            return self
                .pen
                .draw_shaped(size, right as f32 + size * 0.08, &[path]);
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
        let mask = image::imageops::resize(
            &source,
            (stem - 3).max(2) as u32,
            (bottom - top).max(2) as u32,
            FilterType::Triangle,
        );
        let contact = mask
            .enumerate_pixels()
            .filter(|(_, _, p)| p[0] >= 32)
            .min_by_key(|(x, y, _)| (*y, std::cmp::Reverse(*x)))
            .map(|(x, y, _)| (x as i32, y as i32));
        let Some((cx, cy)) = contact else {
            return Ok(None);
        };
        let origin = offset + 1;
        let hook = Glyph {
            mask,
            advance: stem as f32,
            left: origin,
            top,
            ink: true,
        };
        let join = (origin + cx, top + cy);
        let bar = if let Some(bar) = self.native_bar(size, join, right) {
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

// A single shallow sweep from the wrist. Its height is bounded by the caller's
// font size even for very long expressions. The varying exit stays above the body.
fn swept_rule(start: (f32, f32), end_x: f32, rise: f32, variant: u8) -> Vec<(f32, f32)> {
    let span = end_x - start.0;
    let exit = 0.10 + f32::from(variant) * 0.18;
    let middle = (start.0 + span * 0.45, start.1 - rise);
    let mut path = vec![start];
    quadratic_to(&mut path, (start.0 + span * 0.18, start.1 - rise), middle);
    quadratic_to(
        &mut path,
        (start.0 + span * 0.77, middle.1),
        (end_x, start.1 - rise * exit),
    );
    path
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
        let control = gs.node(&formula[0], 56.).unwrap();
        gs.set_layout_version(crate::fine_edit::LayoutVersion::Fine8);
        let saved = gs.node(&formula[0], 24.).unwrap();
        let saved_control = gs.node(&formula[0], 56.).unwrap();
        gs.set_layout_version(crate::fine_edit::LayoutVersion::Fine7);
        let original = gs.node(&formula[0], 24.).unwrap();
        assert_eq!(original.mask, saved.mask);
        assert_eq!(original.top, saved.top);

        assert_eq!(roof_profile(&saved), [true, true, true, true]);
        assert_eq!(roof_profile(&current), [true, true, false, true]);
        assert_eq!(current.bottom(), saved.bottom());
        assert_eq!(current.advance, saved.advance);
        assert_eq!(control.mask, saved_control.mask);
        assert_eq!(control.top, saved_control.top);
    }

    #[test]
    fn missing_native_root_keeps_a_natural_fallback_without_replacing_real_font_ink() {
        let book =
            FontBook::new(include_bytes!("../../../assets/PanacheMathScript.ttf"), &[]).unwrap();
        assert_eq!(book.primary().lookup_glyph_index('√'), 0);
        let quiet = Glyphs::new(&book);
        let natural = Glyphs::with_parameters(
            &book,
            &Parameters {
                perturb_x_sigma: 3.,
                perturb_y_sigma: 3.,
                perturb_theta_sigma: 0.05,
                ..Parameters::default()
            },
        )
        .unwrap();
        assert!(quiet.native_stroke('√', 54.).is_none());
        let a = quiet.radical_stroke(54., 0, 25, -50..0, 180, None).unwrap();
        let b = natural
            .radical_stroke(54., 0, 25, -50..0, 180, None)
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
                        let gs = Glyphs::with_parameters(
                            &book,
                            &Parameters {
                                perturb_x_sigma: strength * 3.,
                                perturb_y_sigma: strength * 3.,
                                perturb_theta_sigma: strength * 0.05,
                                ..Parameters::default()
                            },
                        )
                        .unwrap();
                        let g = gs
                            .radical_stroke(size, 4, stem, top..0, stem + size as i32 * 4, None)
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
