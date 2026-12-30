//! 2026-10-24：数学连接笔画采样所选主字体；轻微曲线固定端点，不改变公式拓扑。
use super::{Glyph, Glyphs};
use crate::Result;
use crate::text::ArrowKind;
use image::GrayImage;

mod algebra;
mod arrows;
mod blackboard;
mod brackets;
mod calculus;
mod corners;
mod definitions;
mod divisibility;
mod forcing;
mod fraktur;
pub(super) mod greek;
mod human_ops;
mod inequalities;
mod integrals;
mod loose;
mod operators;
mod plotter;
mod primes;
mod sample;
mod script;
mod sets;

pub(super) fn is_li_guofu(font: &fontdue::Font) -> bool {
    // fontdue caches this fingerprint when it opens the font. Only the reviewed Li Guofu
    // asset gets an override; renaming it works, and a different font with its name keeps its ink.
    #[cfg(target_pointer_width = "64")]
    const LI_GUOFU: usize = 0xbd51_9b80_bc0b_2e1f;
    #[cfg(target_pointer_width = "32")]
    const LI_GUOFU: usize = 0x1e2c_70eb;
    font.file_hash() == LI_GUOFU
}

// Each stroke starts with its pen-down point, followed by quadratic control/end pairs.
// Coordinates are hundredths of the requested scale.
type Stroke = &'static [(i16, i16)];

fn quadratic_stroke(stroke: &[(i16, i16)], height: f32) -> Vec<(f32, f32)> {
    let scale = |(x, y): (i16, i16)| (f32::from(x) * height / 100., f32::from(y) * height / 100.);
    let mut start = scale(stroke[0]);
    let mut path = vec![start];
    for pair in stroke[1..].chunks_exact(2) {
        let control = scale(pair[0]);
        let end = scale(pair[1]);
        for i in 1..=8 {
            let t = i as f32 / 8.;
            let u = 1. - t;
            path.push((
                u * u * start.0 + 2. * u * t * control.0 + t * t * end.0,
                u * u * start.1 + 2. * u * t * control.1 + t * t * end.1,
            ));
        }
        start = end;
    }
    path
}

pub(super) fn quad_curve(
    p0: (f32, f32),
    p1: (f32, f32),
    p2: (f32, f32),
    steps: usize,
) -> Vec<(f32, f32)> {
    (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let u = 1. - t;
            (
                u * u * p0.0 + 2. * u * t * p1.0 + t * t * p2.0,
                u * u * p0.1 + 2. * u * t * p1.1 + t * t * p2.1,
            )
        })
        .collect()
}

pub(super) fn push_quad(out: &mut Vec<(f32, f32)>, p1: (f32, f32), p2: (f32, f32), steps: usize) {
    let p0 = *out.last().expect("curve start");
    out.extend(quad_curve(p0, p1, p2, steps).into_iter().skip(1));
}

pub(super) fn freehand_loop_point(
    cx: f32,
    cy: f32,
    rx: f32,
    ry: f32,
    tilt: f32,
    seed: u64,
    theta: f32,
) -> (f32, f32) {
    let h = super::gesture::mix(seed);
    let p1 = ((h & 0xffff) as f32 / 65535.) * std::f32::consts::TAU;
    let p2 = (((h >> 16) & 0xffff) as f32 / 65535.) * std::f32::consts::TAU;
    let wobble = 1. + 0.030 * (2. * theta + p1).sin() + 0.016 * (3. * theta + p2).sin();
    let lx = rx * wobble * theta.cos();
    let ly = ry * wobble * theta.sin();
    let (s, c) = tilt.sin_cos();
    (cx + lx * c - ly * s, cy + lx * s + ly * c)
}

/// Draw an organic closed loop starting near 11 o'clock with gentle radial wobble
/// and slight closure overshoot instead of a mechanical 0..TAU CAD circle.
#[allow(clippy::too_many_arguments)]
pub(super) fn freehand_loop(
    cx: f32,
    cy: f32,
    rx: f32,
    ry: f32,
    tilt: f32,
    overshoot: f32,
    seed: u64,
    steps: usize,
) -> Vec<(f32, f32)> {
    let start = -2.08_f32;
    let sweep = std::f32::consts::TAU + overshoot.max(0.);
    (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let theta = start + sweep * t;
            // Ease radius slightly inward at tail overshoot so closure meets naturally.
            let tail = ((t - 0.92) / 0.08).max(0.);
            let shrink = 1. - 0.015 * tail * (overshoot.signum().max(0.));
            freehand_loop_point(cx, cy, rx * shrink, ry * shrink, tilt, seed, theta)
        })
        .collect()
}

pub(super) struct MathPen {
    pub(super) record_paths: bool,
    width: f32,
    axis: f32,
    height: f32,
    lower: f32,
    pub(super) cap: f32,
    slant: f32,
    chevrons: [Option<GrayImage>; 2],
    pub(super) root: super::radical::RootShape,
    pub naturalness: f32,
    pub seed: u64,
    pub(super) variable_contact: bool,
    pub(super) dynamics: bool,
    pub(super) freehand_turns: bool,
    pub(super) legacy_mask: bool,
    pub(super) legacy_shaped_strokes: bool,
}

impl MathPen {
    pub fn thickness(&self, size: f32) -> f32 {
        (self.width * size).max(0.75)
    }
    pub(in crate::render::glyph) fn slant(&self) -> f32 {
        self.slant
    }
    fn inequality(&self, c: char, size: f32) -> Result<Option<Glyph>> {
        let Some(source) = &self.chevrons[usize::from(c == '≥')] else {
            return Ok(None);
        };
        let width = (source.width() as f32 * size / 96.).round().max(3.) as u32;
        let height = (source.height() as f32 * size / 96.).round().max(3.) as u32;
        let mut mask = if size < 96. && !self.legacy_mask {
            super::stroke::resize_coverage(source, width, height)
        } else {
            image::imageops::resize(source, width, height, image::imageops::FilterType::Triangle)
        };
        // Recreate the original chevron width and tile bounds in saved layouts.
        if size < 96. && self.legacy_mask {
            for (x, y, p) in source.enumerate_pixels() {
                let xx = x * width / source.width();
                let yy = y * height / source.height();
                mask[(xx, yy)][0] = mask[(xx, yy)][0].max(p[0]);
            }
        }
        let gap = (size * 0.06).max(3.);
        let stroke = self.thickness(size);
        let total = height as f32 + gap + stroke;
        let top = (self.axis * size - total / 2.).round() as i32;
        let native = Glyph {
            native: None,
            mask,
            advance: width as f32,
            left: 0,
            top,
            ink: true,
        };
        let y = top as f32 + height as f32 + gap + stroke / 2.;
        let advance = width as f32 + size * 0.08;
        let line = self.draw(
            size,
            advance,
            &[vec![
                (0., y),
                (width as f32 - 1., y - self.slant * size * 0.08),
            ]],
        )?;
        Ok(Some(Glyphs::compose(
            advance,
            vec![(native, 0, 0), (line, 0, 0)],
            vec![],
        )?))
    }

    pub fn symbol(&self, c: char, size: f32, variant: Option<u8>) -> Result<Option<Glyph>> {
        if !"¬→←↔⇒⇐⇔≤≥≠".contains(c) {
            return Ok(None);
        }
        if variant.is_none()
            && matches!(c, '≤' | '≥')
            && let Some(glyph) = self.inequality(c, size)?
        {
            return Ok(Some(glyph));
        }
        let axis = self.axis * size;
        let h = (self.height * size * 0.33).max(2.5);
        let w = (size * (self.height + 0.18)).max(6.);
        let mut paths: Vec<Vec<(f32, f32)>> = Vec::new();
        let width;
        match c {
            '¬' => {
                width = w * 0.76;
                paths.push(vec![(0., axis), (width, axis), (width, axis + h * 0.8)]);
            }
            '→' => return self.arrow(ArrowKind::Right, size, w, variant).map(Some),
            '←' => return self.arrow(ArrowKind::Left, size, w, variant).map(Some),
            '↔' => return self.arrow(ArrowKind::Both, size, w, variant).map(Some),
            '⇒' => {
                return self
                    .arrow(ArrowKind::DoubleRight, size, w, variant)
                    .map(Some);
            }
            '⇐' => {
                return self
                    .arrow(ArrowKind::DoubleLeft, size, w, variant)
                    .map(Some);
            }
            '⇔' => {
                return self
                    .arrow(ArrowKind::DoubleBoth, size, w, variant)
                    .map(Some);
            }
            '≤' | '≥' => {
                width = w * 0.74;
                let center = axis - h * 0.35;
                let tip = if c == '≤' { 0. } else { width };
                let end = width - tip;
                // 2026-10-24：缺字回退也保留不对称收笔，避免理想镜面对称的印刷折角。
                paths.push(vec![
                    (end, center - h * 0.92),
                    (tip, center + h * 0.08),
                    (end - width * 0.04, center + h),
                ]);
                let bar = center + h + (h * 0.85).max(self.thickness(size) + 2.5);
                paths.push(vec![(0., bar), (width, bar)]);
            }
            '≠' => {
                width = w * 0.78;
                for y in [axis - h * 0.45, axis + h * 0.45] {
                    paths.push(vec![(0., y), (width, y)]);
                }
                paths.push(vec![
                    (width * 0.2, axis + h * 1.25),
                    (width * 0.8, axis - h * 1.25),
                ]);
            }
            _ => unreachable!(),
        }
        self.style_paths(size, width, axis, &mut paths, variant);
        Ok(Some(self.draw_variant(
            size,
            width + size * 0.08,
            &paths,
            variant,
        )?))
    }

    pub(super) fn harpoons(
        &self,
        size: f32,
        w: f32,
        upper_left: bool,
        variant: Option<u8>,
    ) -> Result<Glyph> {
        let axis = self.axis * size;
        let h = (self.height * size * 0.33).max(2.5);
        let head = (size * (self.height + 0.18)).max(6.) * 0.28;
        let sep = (h * 0.42).max(self.thickness(size) + 1.2);
        let mut paths = [
            vec![
                (0., axis - sep),
                (w, axis - sep),
                (w - head, axis - sep - h),
            ],
            vec![(w, axis + sep), (0., axis + sep), (head, axis + sep + h)],
        ];
        // Reverse the pen trajectories before adding slant and wrist lift.
        if upper_left {
            for (x, _) in paths.iter_mut().flatten() {
                *x = w - *x;
            }
        }
        self.style_paths(size, w, axis, &mut paths, variant);
        self.draw_variant(size, w + size * 0.08, &paths, variant)
    }

    pub(super) fn arrow(
        &self,
        kind: ArrowKind,
        size: f32,
        w: f32,
        variant: Option<u8>,
    ) -> Result<Glyph> {
        use ArrowKind::*;
        if kind == Equilibrium {
            return self.harpoons(size, w, false, variant);
        }
        if kind == ReverseEquilibrium {
            return self.harpoons(size, w, true, variant);
        }
        let axis = self.axis * size;
        let h = (self.height * size * 0.33).max(2.5);
        let head = (size * (self.height + 0.18)).max(6.) * 0.28;
        let sep = (h * 0.42).max(self.thickness(size) + 1.2);
        let mut paths = Vec::new();
        if let Some(hand) = variant
            && matches!(kind, DoubleRight | DoubleLeft)
        {
            // One wrist movement follows the upper dash into the arrowhead
            // and back down. The second dash enters earlier and stops at
            // the lower wing; the two exposed tails need not line up.
            let wing = h.max(sep + self.thickness(size));
            let inset = head * sep / wing;
            let tail = w.min(size) * if hand.is_multiple_of(2) { 0.24 } else { 0.15 };
            paths.push(vec![
                (tail, axis - sep * 0.87),
                (w - inset, axis - sep),
                (w - head * 0.78, axis - wing * 0.78),
                (w, axis),
                (w - head, axis + wing),
            ]);
            paths.push(vec![(0., axis + sep * 1.18), (w - inset, axis + sep)]);
            if kind == DoubleLeft {
                for (x, _) in paths.iter_mut().flatten() {
                    *x = w - *x;
                }
            }
        } else if kind == LongEqual {
            for y in [axis - sep, axis + sep] {
                paths.push(vec![(0., y), (w, y)]);
            }
        } else if kind == Mapsto {
            paths.push(vec![
                (0., axis - h * 0.85),
                (0., axis),
                (0., axis + h * 0.85),
            ]);
            paths.push(vec![(0., axis), (w, axis)]);
            paths.push(vec![(w - head, axis - h), (w, axis), (w - head, axis + h)]);
        } else if matches!(kind, HookRight | HookLeft) {
            let r = (h * 0.48).clamp(1.25, h * 0.5);
            if kind == HookRight {
                paths.push(vec![
                    (r * 1.15, axis - 2. * r),
                    (r * 0.3, axis - 1.85 * r),
                    (0., axis - r),
                    (r * 0.3, axis - 0.15 * r),
                    (r * 1.15, axis),
                    (w, axis),
                ]);
                paths.push(vec![(w - head, axis - h), (w, axis), (w - head, axis + h)]);
            } else {
                paths.push(vec![(head, axis - h), (0., axis), (head, axis + h)]);
                paths.push(vec![
                    (0., axis),
                    (w - r * 1.15, axis),
                    (w - r * 0.3, axis - 0.15 * r),
                    (w, axis - r),
                    (w - r * 0.3, axis - 1.85 * r),
                    (w - r * 1.15, axis - 2. * r),
                ]);
            }
        } else {
            let left = matches!(kind, Left | Both | DoubleLeft | DoubleBoth);
            let right = matches!(kind, Right | Both | DoubleRight | DoubleBoth);
            let double = matches!(kind, DoubleRight | DoubleLeft | DoubleBoth);
            if double {
                let inset = head * sep / h;
                for y in [axis - sep, axis + sep] {
                    paths.push(vec![
                        (if left { inset } else { 0. }, y),
                        (w - if right { inset } else { 0. }, y),
                    ]);
                }
            } else {
                paths.push(vec![(0., axis), (w, axis)]);
            }
            if left {
                paths.push(vec![(head, axis - h), (0., axis), (head, axis + h)]);
            }
            if right {
                paths.push(vec![(w - head, axis - h), (w, axis), (w - head, axis + h)]);
            }
        }
        self.style_paths(size, w, axis, &mut paths, variant);
        self.draw_variant(size, w + size * 0.08, &paths, variant)
    }

    /// Height of the mathematical axis relative to the baseline, and the length
    /// and half-width of an open arrowhead.
    pub(super) fn arrow_metrics(&self, size: f32) -> (f32, f32, f32) {
        (
            self.axis * size,
            (size * (self.height + 0.18)).max(6.) * 0.28,
            (self.height * size * 0.33).max(2.5),
        )
    }

    fn slant_paths(&self, axis: f32, paths: &mut [Vec<(f32, f32)>]) {
        for path in paths {
            for p in path {
                p.0 += (axis - p.1) * self.slant;
            }
        }
    }

    pub(super) fn style_paths(
        &self,
        size: f32,
        width: f32,
        axis: f32,
        paths: &mut [Vec<(f32, f32)>],
        variant: Option<u8>,
    ) {
        self.slant_paths(axis, paths);
        if let Some(hand) = variant {
            let lean = [0.09, 0.18, 0.04, 0.13][hand as usize];
            let lift = [0.055, 0.035, 0.075, 0.050][hand as usize] * size;
            // A quicker wrist narrows or opens the upper part of a turn and
            // lifts near the exit. Joined strokes undergo the same continuous
            // transformation, so intersections and distinguishing bars survive.
            for (x, y) in paths.iter_mut().flatten() {
                let t = (*x / width.max(1.)).clamp(0., 1.);
                let rise = axis - *y;
                *x += rise * (lean + (0.5 - t) * 0.14);
                *y -= lift * t * t;
            }
        }
    }

    pub(super) fn draw(&self, size: f32, advance: f32, paths: &[Vec<(f32, f32)>]) -> Result<Glyph> {
        if self.dynamics && self.thickness(size) > super::pressure::MIN_NIB {
            return self.draw_bowed(size, advance, paths);
        }
        self.draw_with_bow(size, advance, paths, self.naturalness, false)
    }

    fn draw_variant(
        &self,
        size: f32,
        advance: f32,
        paths: &[Vec<(f32, f32)>],
        variant: Option<u8>,
    ) -> Result<Glyph> {
        if variant.is_none() || self.legacy_shaped_strokes {
            return self.draw(size, advance, paths);
        }
        self.draw_bowed(size, advance, paths)
    }

    fn draw_bowed(&self, size: f32, advance: f32, paths: &[Vec<(f32, f32)>]) -> Result<Glyph> {
        if self.naturalness == 0. {
            return self.draw_shaped(size, advance, paths);
        }
        let bowed: Vec<_> = paths
            .iter()
            .enumerate()
            .map(|(index, path)| {
                path.windows(2)
                    .flat_map(|pair| {
                        self.bowed_segment(size, self.naturalness, index, pair[0], pair[1])
                    })
                    .collect()
            })
            .collect();
        self.draw_shaped(size, advance, &bowed)
    }

    // Already-sampled curves carry their own shape. Bending each sample segment
    // separately would add a row of ripples to long radical roofs and fractions.
    pub(super) fn draw_shaped(
        &self,
        size: f32,
        advance: f32,
        paths: &[Vec<(f32, f32)>],
    ) -> Result<Glyph> {
        if self.legacy_shaped_strokes {
            return self.draw_with_bow(size, advance, paths, 0., true);
        }
        self.draw_round(self.thickness(size), advance, paths)
    }

    pub(super) fn draw_round(
        &self,
        diameter: f32,
        advance: f32,
        paths: &[Vec<(f32, f32)>],
    ) -> Result<Glyph> {
        self.draw_contact(diameter, advance, paths, None)
    }

    pub(super) fn draw_contact(
        &self,
        diameter: f32,
        advance: f32,
        paths: &[Vec<(f32, f32)>],
        touch: Option<super::PenGesture>,
    ) -> Result<Glyph> {
        // Subpixel writing has little room for modulation. Keep the reference
        // nib (including its font-dependent weight) as the centre of the range.
        let depth = diameter * ((diameter - 0.7) / 0.9).clamp(0., 1.);
        let dynamics = self.dynamics && diameter > super::pressure::MIN_NIB;
        let max_nib = if dynamics {
            diameter * super::pressure::MAX_WEIGHT
        } else {
            diameter + touch.map_or(0., |_| depth * 0.14)
        };
        let radius = (max_nib + 1.) * 0.5;
        let mut points = paths.iter().flatten();
        let Some(first) = points.next() else {
            return Ok(Glyph::empty(advance));
        };
        let (x0, y0, x1, y1) = points.fold((first.0, first.1, first.0, first.1), |b, p| {
            (b.0.min(p.0), b.1.min(p.1), b.2.max(p.0), b.3.max(p.1))
        });
        let left = (x0 - radius).floor() as i32;
        let top = (y0 - radius).floor() as i32;
        let width = (x1 + radius).ceil() as i32 - left + 1;
        let height = (y1 + radius).ceil() as i32 - top + 1;
        Glyphs::check_size(width as u32, height as u32)?;
        let mut mask = GrayImage::new(width as u32, height as u32);
        let mut native = super::native::Recorder::new(self.record_paths);
        for (stroke, path) in paths.iter().enumerate() {
            // A subpixel tap (the dots in ÷) can fall between four pixels.
            // Center only that isolated mark, retaining the same round nib.
            let (tx, ty) = if let [a, b] = path.as_slice()
                && diameter < 1.5
                && (b.0 - a.0).hypot(b.1 - a.1) < 1.
            {
                let (x, y) = ((a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5);
                (x.round() - x, y.round() - y)
            } else {
                (0., 0.)
            };
            let local = |(x, y): (f32, f32)| (x - left as f32 + tx, y - top as f32 + ty);
            // A contact pen skips zero spans. Testing the combined mask
            // would mistake a crossing rule for a tap. A round nib really
            // paints that tap, so leave it for finish_with_mask below.
            let stationary_contact = touch.is_some()
                && path.first().is_some_and(|&(x, y)| {
                    x.is_finite() && y.is_finite() && path.iter().all(|&p| p == (x, y))
                });
            if !stationary_contact {
                native.line(path.iter().copied().map(local));
            }
            if dynamics && super::pressure::draw(&mut mask, path, local, diameter, touch, stroke) {
                continue;
            }
            if let Some(touch) = touch {
                super::stroke::draw_contact_path(
                    &mut mask, path, local, diameter, depth, touch, stroke,
                );
                continue;
            }
            for pair in path.windows(2) {
                super::stroke::round_segment(
                    &mut mask,
                    local(pair[0]),
                    local(pair[1]),
                    diameter,
                    0.,
                    false,
                );
            }
        }
        let mut glyph = Glyphs::trim(Glyph {
            native: native.finish_with_mask(&mask),
            mask,
            advance,
            left,
            top,
            ink: true,
        });
        glyph.advance = advance.max(glyph.right() as f32);
        Ok(glyph)
    }

    pub(in crate::render::glyph) fn bowed_segment(
        &self,
        size: f32,
        naturalness: f32,
        index: usize,
        a: (f32, f32),
        b: (f32, f32),
    ) -> impl Iterator<Item = (f32, f32)> {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let length = dx.hypot(dy).max(1.);
        let steps = (length * 2.).ceil() as usize;
        let polarity = if (self.seed.wrapping_add(index as u64)) & 1 == 0 {
            1.
        } else {
            -1.
        };
        let bow = (size * 0.018).min(1.4).min(length * 0.035) * naturalness * polarity;
        (0..=steps).map(move |i| {
            let t = i as f32 / steps as f32;
            let bend = (std::f32::consts::PI * t).sin() * bow;
            (
                a.0 + dx * t - dy / length * bend,
                a.1 + dy * t + dx / length * bend,
            )
        })
    }

    fn draw_with_bow(
        &self,
        size: f32,
        advance: f32,
        paths: &[Vec<(f32, f32)>],
        naturalness: f32,
        taper_exit: bool,
    ) -> Result<Glyph> {
        // 2026-10-24：超长公式仍遵守原栅格预算，不因抗锯齿四倍采样提前拒绝。
        let bounds = paths
            .iter()
            .flatten()
            .fold((0f32, 0f32, 0f32, 0f32), |b, p| {
                (b.0.min(p.0), b.1.min(p.1), b.2.max(p.0), b.3.max(p.1))
            });
        let span = (
            bounds.2 - bounds.0 + size * 0.15 + 8.,
            bounds.3 - bounds.1 + size * 0.15 + 8.,
        );
        let scale = if span.0 * 4. <= 32768.
            && span.1 * 4. <= 8192.
            && span.0 * span.1 * 16. <= 16_000_000.
        {
            4
        } else {
            1
        };
        let stroke = self.thickness(size);
        let mut native = super::native::Recorder::new(self.record_paths);
        let mut dense = Vec::new();
        for (index, path) in paths.iter().enumerate() {
            let mut points = Vec::new();
            for pair in path.windows(2) {
                for (x, y) in self.bowed_segment(size, naturalness, index, pair[0], pair[1]) {
                    points.push((
                        (x * scale as f32).round() as i32,
                        (y * scale as f32).round() as i32,
                    ));
                }
            }
            // The pressure taper below partitions this one pen movement into
            // separate raster passes. Record it before that split.
            let centre = |v: i32| (v as f32 + 0.5) / scale as f32 - 0.5;
            native.line(points.iter().map(|&(x, y)| (centre(x), centre(y))));
            let nib = stroke * scale as f32;
            if taper_exit && points.len() >= 8 {
                // Samples are half a pixel apart. Lift gradually over at most
                // a quarter em, including on very long roofs and rules.
                let lift = ((size * 0.50).round() as usize).clamp(2, points.len() / 3);
                let start = points.len() - 1 - lift;
                let tail = points.split_off(start);
                points.push(tail[0]);
                dense.push((points, nib.round().max(1.) as i32));
                for (i, pressure) in [0.76_f32, 0.48, 0.29].into_iter().enumerate() {
                    let from = lift * i / 3;
                    let to = lift * (i + 1) / 3;
                    if from < to {
                        dense.push((
                            tail[from..=to].to_vec(),
                            (nib * pressure).round().max(1.) as i32,
                        ));
                    }
                }
            } else {
                dense.push((points, nib.round().max(1.) as i32));
            }
        }
        let centers: Vec<Vec<_>> = dense
            .iter()
            .map(|(path, _)| {
                path.iter()
                    .map(|(x, y)| {
                        (
                            (*x as f32 / scale as f32).round() as i32,
                            (*y as f32 / scale as f32).round() as i32,
                        )
                    })
                    .collect()
            })
            .collect();
        let high = Glyphs::compose_paths(advance * scale as f32, vec![], dense, self.legacy_mask)?;
        let left = (high.left as f32 / scale as f32).floor() as i32;
        let top = (high.top as f32 / scale as f32).floor() as i32;
        let right = (high.right() as f32 / scale as f32).ceil() as i32;
        let bottom = (high.bottom() as f32 / scale as f32).ceil() as i32;
        let mut padded = GrayImage::new(
            ((right - left) * scale) as u32,
            ((bottom - top) * scale) as u32,
        );
        super::paste_mask(
            &mut padded,
            &high.mask,
            high.left - left * scale,
            high.top - top * scale,
        );
        let mut mask = image::imageops::resize(
            &padded,
            (right - left) as u32,
            (bottom - top) as u32,
            image::imageops::FilterType::Triangle,
        );
        // 2026-10-24：小字号抗锯齿不能把箭头尖和根钩断开；仅补四连通中心，不膨胀外缘。
        for path in centers {
            for pair in path.windows(2) {
                for (x, y) in [pair[0], (pair[1].0, pair[0].1), pair[1]] {
                    let (x, y) = (x - left, y - top);
                    if x >= 0 && y >= 0 && x < mask.width() as i32 && y < mask.height() as i32 {
                        mask[(x as u32, y as u32)][0] = mask[(x as u32, y as u32)][0].max(160);
                    }
                }
            }
        }
        // Undo centre() before rounding, as the four-connected repair above
        // does. At negative half pixels even translating before rounding can
        // move the tap off its actual ink.
        let painted = |v: f32| (v + 0.5 - 0.5 / scale as f32).round() as i32;
        let mut native = native.finish_at(&mask, |x, y| {
            let (u, v) = (painted(x), painted(y));
            if (left..right).contains(&u) && (top..bottom).contains(&v) {
                (u - left, v - top)
            } else {
                // Outside the repair grid only the filtered sample exists.
                (x.round() as i32 - left, y.round() as i32 - top)
            }
        });
        if let Some(layer) = &mut native {
            plotter::compact(&mut layer.paths, paths, scale);
            layer.translate(-(left as f32), -(top as f32));
        }
        Ok(Glyphs::trim(Glyph {
            native,
            mask,
            advance: advance.max(right as f32),
            left,
            top,
            ink: true,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FontBook;
    use std::{
        collections::{HashSet, VecDeque},
        path::PathBuf,
    };
    fn components(g: &Glyph) -> usize {
        let mut unseen: HashSet<_> = g
            .mask
            .enumerate_pixels()
            .filter(|(_, _, p)| p[0] >= 128)
            .map(|(x, y, _)| (x, y))
            .collect();
        let mut count = 0;
        while let Some(&start) = unseen.iter().next() {
            count += 1;
            unseen.remove(&start);
            let mut queue = VecDeque::from([start]);
            while let Some((x, y)) = queue.pop_front() {
                for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                    let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                    if nx >= 0 && ny >= 0 && unseen.remove(&(nx as u32, ny as u32)) {
                        queue.push_back((nx as u32, ny as u32));
                    }
                }
            }
        }
        count
    }
    #[test]
    fn stationary_bowed_strokes_use_the_painted_pixel_at_subpixel_offsets() {
        let font = FontBook::load(include_bytes!(
            "../../../../../assets/font_assets/李国夫手写体.ttf"
        ))
        .unwrap();
        let mut pen = MathPen::sample(&font);
        pen.record_paths = true;
        for i in -8..8 {
            let v = i as f32 / 4.;
            let paths = [vec![(-12., -8.), (12., -8.)], vec![(v, v); 2]];
            let glyph = pen.draw_with_bow(1., 25., &paths, 0., false).unwrap();
            let ink = glyph.native.unwrap();
            assert_eq!(ink.paths.len(), 1);
            // At 0.5 and 1.5 the repaired centre falls just outside the
            // bottom edge. Only the filtered pixel survives there.
            let mask = ink.residual.unwrap();
            let (x, y, peak) = glyph
                .mask
                .enumerate_pixels()
                .filter(|(_, y, _)| *y as i32 + glyph.top > -5)
                .max_by_key(|(_, _, p)| p[0])
                .unwrap();
            assert!(peak[0] > 0);
            assert_eq!(mask[(x, y)], *peak, "stationary stroke at {v}");
        }
    }

    #[test]
    fn round_nib_keeps_its_normal_width_in_every_direction() {
        let font = FontBook::load(include_bytes!(
            "../../../../../assets/font_assets/李国夫手写体.ttf"
        ))
        .unwrap();
        let mut pen = MathPen::sample(&font);
        for diameter in [1.25, 3.5, 7.] {
            let size = 100.;
            pen.width = diameter / size;
            for (dx, dy) in [(80., 0.), (0., 80.), (64., 48.), (-48., 64.)] {
                let a = (2.25, 3.375);
                let b = (a.0 + dx, a.1 + dy);
                let g = pen.draw_shaped(size, 120., &[vec![a, b]]).unwrap();
                let length = dx.hypot(dy);
                let expected = length * diameter + std::f32::consts::PI * diameter.powi(2) / 4.;
                let area: f32 = g.mask.iter().map(|&p| f32::from(p) / 255.).sum();
                assert!(
                    (area - expected).abs() / length < 0.09,
                    "{diameter}/{dx}/{dy}: {area} covered pixels, expected {expected}"
                );
                let reverse = pen.draw_shaped(size, 120., &[vec![b, a]]).unwrap();
                assert_eq!((g.left, g.top), (reverse.left, reverse.top));
                assert!(
                    g.mask
                        .iter()
                        .zip(reverse.mask.iter())
                        .all(|(a, b)| a.abs_diff(*b) <= 1)
                );
            }
        }
    }

    #[test]
    fn loose_exists_draws_its_three_arms_and_spine_with_the_same_nib() {
        let font = FontBook::load(include_bytes!(
            "../../../../../assets/font_assets/李国夫手写体.ttf"
        ))
        .unwrap();
        let pen = MathPen::sample(&font);
        for size in [46., 96.] {
            for hand in 0..4 {
                let g = pen
                    .loose_operator(
                        '∃',
                        size,
                        Some(super::super::PenGesture {
                            hand,
                            ..Default::default()
                        }),
                    )
                    .unwrap()
                    .unwrap();
                // At the center of the sign, this column crosses each left
                // arm once. A row between arms measures the isolated spine.
                let x = g.mask.width() * 3 / 5;
                let rows: Vec<_> = (0..g.mask.height())
                    .filter(|&y| g.mask[(x, y)][0] > 0)
                    .collect();
                let bars: Vec<_> = rows
                    .chunk_by(|a, b| *b == *a + 1)
                    .map(|rows| {
                        rows.iter()
                            .map(|&y| f32::from(g.mask[(x, y)][0]) / 255.)
                            .sum::<f32>()
                    })
                    .collect();
                assert_eq!(bars.len(), 3, "{size} {hand}");
                let y = g.mask.height() / 3;
                let spine = g
                    .mask
                    .rows()
                    .nth(y as usize)
                    .unwrap()
                    .map(|p| f32::from(p[0]) / 255.)
                    .sum::<f32>();
                for width in bars.into_iter().chain([spine]) {
                    assert!(
                        (width - pen.thickness(size)).abs() < 0.2 + pen.thickness(size) * 0.10,
                        "{size} hand {hand}: width {width}, nib {}",
                        pen.thickness(size)
                    );
                }
            }
        }
    }

    #[test]
    fn font_sampled_math_keeps_connectivity_and_separate_inequality_bars() {
        let mut widths = Vec::new();
        for name in ["云烟体", "华阳手写体", "李国夫手写体", "霞鹜文楷"] {
            let bytes = std::fs::read(
                PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join(format!("../../assets/font_assets/{name}.ttf")),
            )
            .unwrap();
            let font = FontBook::load(&bytes).unwrap();
            let mut pen = MathPen::sample(&font);
            widths.push((pen.width * 10000.).round() as i32);
            for naturalness in [0., 0.35, 1.] {
                pen.naturalness = naturalness;
                for size in [18., 36., 72., 124.] {
                    for c in "¬→←↔⇒⇐⇔≤≥≠".chars() {
                        let g = pen.symbol(c, size, None).unwrap().unwrap();
                        assert_eq!(
                            components(&g),
                            if "≤≥".contains(c) { 2 } else { 1 },
                            "{name} {c} {size} {naturalness}"
                        );
                        assert!(g.advance >= g.right() as f32);
                        assert!((g.mask.width() as f32) < size * 1.2);
                        assert!((g.mask.height() as f32) < size);
                        assert_eq!(g.mask, pen.symbol(c, size, None).unwrap().unwrap().mask);
                        if "→←↔⇒⇐⇔".contains(c) {
                            let x = g.mask.width() / 2;
                            let mut runs = 0;
                            let mut previous = false;
                            for y in 0..g.mask.height() {
                                let ink = g.mask[(x, y)][0] >= 128;
                                if ink && !previous {
                                    runs += 1;
                                }
                                previous = ink;
                            }
                            assert_eq!(
                                runs,
                                if "⇒⇐⇔".contains(c) { 2 } else { 1 },
                                "{name} {c} must preserve shaft count at {size}"
                            );
                        }
                    }
                }
            }
        }
        widths.sort_unstable();
        widths.dedup();
        assert!(
            widths.len() >= 3,
            "font sampling must not collapse to a fixed pen width"
        );
    }
    #[test]
    fn paired_harpoons_keep_two_shafts_and_opposite_hooks_in_both_styles() {
        for name in ["李国夫手写体", "霞鹜文楷", "青叶手写体"] {
            let font = FontBook::load(
                &std::fs::read(
                    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                        .join(format!("../../assets/font_assets/{name}.ttf")),
                )
                .unwrap(),
            )
            .unwrap();
            let mut pen = MathPen::sample(&font);
            for size in [18., 36., 72.] {
                for variant in [None, Some(0), Some(1), Some(2), Some(3)] {
                    for upper_left in [false, true] {
                        for naturalness in [0., 1.] {
                            pen.naturalness = naturalness;
                            let g = pen
                                .harpoons(size, size * 0.90, upper_left, variant)
                                .unwrap();
                            let case =
                                format!("{name} {size} {variant:?} {upper_left} {naturalness}");
                            let (w, h) = g.mask.dimensions();
                            let rows: Vec<_> =
                                (0..h).filter(|&y| g.mask[(w / 2, y)][0] >= 64).collect();
                            assert_eq!(rows.chunk_by(|a, b| *b == *a + 1).count(), 2, "{case}");
                            // A sloping tail can reach the same row as a hook. Only the
                            // hooked end spans both the shaft and its return in one column.
                            for (top, left) in [(true, upper_left), (false, !upper_left)] {
                                let mut span = [0u32; 2];
                                for x in 0..w {
                                    let mut ys = (0..h)
                                        .filter(|&y| (y < h / 2) == top && g.mask[(x, y)][0] >= 48);
                                    if let (Some(first), Some(last)) = (ys.next(), ys.next_back()) {
                                        let side = usize::from(x >= w / 2);
                                        span[side] = span[side].max(last - first);
                                    }
                                }
                                assert!(
                                    span[usize::from(!left)] > span[usize::from(left)],
                                    "{case} {top} {span:?}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn greek_units_have_connected_ink_and_distinct_vertical_metrics() {
        for name in ["云烟体", "李国夫手写体", "霞鹜文楷"] {
            let font = FontBook::load(
                &std::fs::read(
                    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                        .join(format!("../../assets/font_assets/{name}.ttf")),
                )
                .unwrap(),
            )
            .unwrap();
            let mut pen = MathPen::sample(&font);
            pen.naturalness = 1.;
            for size in [18., 36., 72.] {
                for c in [greek::Letter::Omega, greek::Letter::Mu] {
                    let g = pen.draw_greek(c, size, None).unwrap();
                    assert_eq!(components(&g), 1, "{name} {c:?} {size}");
                    assert!(g.advance >= g.right() as f32);
                    assert!((g.mask.height() as f32) < size);
                }
                let omega = pen.draw_greek(greek::Letter::Omega, size, None).unwrap();
                let mu = pen.draw_greek(greek::Letter::Mu, size, None).unwrap();
                assert!(omega.top < mu.top, "{name}: Ω reaches cap height");
                assert!(mu.bottom() > omega.bottom(), "{name}: μ descends");
            }
        }
    }
    #[test]
    fn plotter_skips_redundant_samples_without_changing_the_math_raster() {
        let font = FontBook::load(include_bytes!(
            "../../../../../assets/font_assets/李国夫手写体.ttf"
        ))
        .unwrap();
        let mut pen = MathPen::sample(&font);
        let draw = |pen: &MathPen| {
            [
                pen.symbol('⇒', 62., None).unwrap().unwrap(),
                pen.draw_greek(greek::Letter::Omega, 62., None).unwrap(),
            ]
        };
        let normal = draw(&pen);
        pen.record_paths = true;
        let recorded = draw(&pen);
        for (a, b) in normal.iter().zip(&recorded) {
            assert!(a.native.is_none());
            assert_eq!((a.left, a.top, a.advance), (b.left, b.top, b.advance));
            assert_eq!(a.mask, b.mask);
        }
        let arrow = &recorded[0].native.as_ref().unwrap().paths;
        assert_eq!(arrow.len(), 3);
        for shaft in &arrow[..2] {
            assert_eq!(shaft.len(), 2);
            assert!(shaft[0].0 < shaft[1].0);
        }
        let omega = &recorded[1].native.as_ref().unwrap().paths;
        assert_eq!(omega.len(), 1);
        assert!(omega[0].len() >= 29);
    }

    #[test]
    fn zero_naturalness_ignores_seed_and_curves_keep_fixed_endpoints() {
        let font = FontBook::load(include_bytes!(
            "../../../../../assets/font_assets/云烟体.ttf"
        ))
        .unwrap();
        let mut pen = MathPen::sample(&font);
        let straight = pen.symbol('→', 72., None).unwrap().unwrap();
        pen.seed = 5;
        assert_eq!(
            straight.mask,
            pen.symbol('→', 72., None).unwrap().unwrap().mask
        );
        pen.naturalness = 1.;
        let curved = pen.symbol('→', 72., None).unwrap().unwrap();
        assert_ne!(straight.mask, curved.mask);
        assert_eq!(components(&curved), 1);
        assert!((straight.left - curved.left).abs() <= 2);
        assert!((straight.right() - curved.right()).abs() <= 2);
    }
    #[test]
    fn inequalities_reuse_the_font_chevron_and_never_warp_its_outline() {
        for name in ["云烟体", "华阳手写体", "李国夫手写体", "霞鹜文楷"] {
            let font = FontBook::load(
                &std::fs::read(
                    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                        .join(format!("../../assets/font_assets/{name}.ttf")),
                )
                .unwrap(),
            )
            .unwrap();
            let mut pen = MathPen::sample(&font);
            for c in ['≤', '≥'] {
                assert!(
                    pen.chevrons[usize::from(c == '≥')].is_some(),
                    "{name} {c} must reuse its native chevron"
                );
                let straight = pen.symbol(c, 72., None).unwrap().unwrap();
                pen.naturalness = 1.;
                let curved = pen.symbol(c, 72., None).unwrap().unwrap();
                // 上部字体原笔画保持逐像素相同；仅下方独立横线接受有界自然度。
                let source = pen.chevrons[usize::from(c == '≥')].as_ref().unwrap();
                let height = (source.height() as f32 * 72. / 96.).round() as i32;
                for y in straight.top..straight.top + height {
                    for x in 0..(source.width() as f32 * 72. / 96.).round() as i32 {
                        assert_eq!(
                            straight.mask[((x - straight.left) as u32, (y - straight.top) as u32)],
                            curved.mask[((x - curved.left) as u32, (y - curved.top) as u32)]
                        );
                    }
                }
                pen.naturalness = 0.;
            }
        }
    }
    #[test]
    fn long_fraction_paths_fit_the_existing_budget_and_matrix_frames_stay_rigid() {
        let font = FontBook::load(
            &std::fs::read(
                PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("../../assets/font_assets/云烟体.ttf"),
            )
            .unwrap(),
        )
        .unwrap();
        let book = FontBook::from_fonts(font.clone(), vec![]);
        let pen = MathPen::sample(&font);
        let long = pen
            .draw(64., 12000., &[vec![(0., -20.), (11999., -20.)]])
            .unwrap();
        assert!(long.mask.width() >= 12000);
        let mut quiet = Glyphs::new(&book);
        let mut natural = Glyphs::with_parameters(
            &book,
            &crate::Parameters {
                perturb_x_sigma: 100.,
                perturb_y_sigma: 100.,
                perturb_theta_sigma: 100.,
                ..crate::Parameters::default()
            },
        )
        .unwrap();
        for source in ["⟦ bmatrix: 1  0 ; 0  1 ⟧", "⟦ matrix: 1  0 ; 0  1 ⟧"] {
            let nodes = crate::text::parse(source);
            assert_eq!(
                quiet.sequence(&nodes, 40.).unwrap().mask,
                natural.sequence(&nodes, 40.).unwrap().mask
            );
        }
    }

    #[test]
    fn extensible_arrow_kinds_preserve_components_shafts_and_direction() {
        for name in ["李国夫手写体", "霞鹜文楷", "青叶手写体"] {
            let font = FontBook::load(
                &std::fs::read(
                    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                        .join(format!("../../assets/font_assets/{name}.ttf")),
                )
                .unwrap(),
            )
            .unwrap();
            let pen = MathPen::sample(&font);
            for size in [12.0_f32, 18., 36.] {
                let w = (size * 1.4).max(20.);
                for variant in [None, Some(0), Some(2)] {
                    let case = format!("{name} size={size} variant={variant:?}");
                    for kind in [ArrowKind::Mapsto, ArrowKind::HookRight, ArrowKind::HookLeft] {
                        let g = pen.arrow(kind, size, w, variant).unwrap();
                        assert!(
                            g.ink && g.mask.width() > 0 && (g.mask.height() as f32) <= size * 1.2,
                            "{case} {kind:?}"
                        );
                        if size >= 18. && variant.is_none() {
                            assert_eq!(components(&g), 1, "{case} {kind:?}");
                        }
                    }
                    if variant.is_none() {
                        let hr = pen.arrow(ArrowKind::HookRight, size, w, None).unwrap();
                        let hl = pen.arrow(ArrowKind::HookLeft, size, w, None).unwrap();
                        assert!(
                            hr.mask.height().abs_diff(hl.mask.height()) <= 2,
                            "{case} hook symmetry hr={} hl={}",
                            hr.mask.height(),
                            hl.mask.height()
                        );
                    }
                    for kind in [ArrowKind::LongEqual, ArrowKind::ReverseEquilibrium] {
                        let g = pen.arrow(kind, size, w, variant).unwrap();
                        assert!(
                            g.ink && g.mask.width() > 0 && (g.mask.height() as f32) <= size * 1.2,
                            "{case} {kind:?}"
                        );
                        if size >= 18. {
                            if variant.is_none() {
                                assert_eq!(components(&g), 2, "{case} {kind:?}");
                            }
                            let (gw, gh) = g.mask.dimensions();
                            let rows: Vec<_> =
                                (0..gh).filter(|&y| g.mask[(gw / 2, y)][0] >= 64).collect();
                            assert_eq!(
                                rows.chunk_by(|a, b| *b == *a + 1).count(),
                                2,
                                "{case} {kind:?} shaft count"
                            );
                        }
                    }
                    if size == 36. && variant.is_none() {
                        let g = pen
                            .arrow(ArrowKind::ReverseEquilibrium, size, w, None)
                            .unwrap();
                        let (gw, gh) = g.mask.dimensions();
                        for (top, expect_left) in [(true, true), (false, false)] {
                            let mut span = [0u32; 2];
                            for x in 0..gw {
                                let mut ys = (0..gh)
                                    .filter(|&y| (y < gh / 2) == top && g.mask[(x, y)][0] >= 48);
                                if let (Some(first), Some(last)) = (ys.next(), ys.next_back()) {
                                    let side = usize::from(x >= gw / 2);
                                    span[side] = span[side].max(last - first);
                                }
                            }
                            if expect_left {
                                assert!(
                                    span[0] > span[1],
                                    "{case} top hook should be on left: {span:?}"
                                );
                            } else {
                                assert!(
                                    span[1] > span[0],
                                    "{case} bottom hook should be on right: {span:?}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }
}
