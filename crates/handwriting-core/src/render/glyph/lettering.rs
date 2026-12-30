//! Vary the local proportions inside a letter or digit. Only the copy used for writing is changed.
use super::{Glyph, Glyphs, flow::Run, gesture::mix};
use crate::{Result, render::sample_coverage};
use image::{GrayImage, Luma};

impl Glyphs<'_> {
    pub(super) fn write_node_char(&mut self, c: char, size: f32) -> Result<Glyph> {
        // Only visible characters consume positions. Internal glyph('x') measurements
        // keep using glyph(), so layout branches cannot perturb the writing sequence.
        let position = self.node_position;
        self.node_position += 1;
        if !self.latin_flow_enabled || !c.is_ascii_alphanumeric() {
            return self.glyph(c, size);
        }
        let unit_seed = self.pen.seed ^ mix(self.unit_index);
        let run = self.node_letters.next(c, position, unit_seed);
        self.write_letter(c, size, position, run, self.latin_flow_strength)
    }

    pub(in crate::render) fn write_letter(
        &mut self,
        c: char,
        size: f32,
        index: usize,
        run: Run,
        strength: u8,
    ) -> Result<Glyph> {
        // Apply the paper-space offset once, after resampling the 3x outline.
        let offset = self.stroke_offset(c);
        let (size, uses_latin) = self.glyph_size(c, size);
        if self.book.uses_single_line(c) {
            if strength > 0
                && (11.0..=256.0).contains(&size)
                && let Some(svg_glyph) = self.book.single_line_or_synthetic(c)
                && !svg_glyph.polylines.is_empty()
            {
                return self
                    .write_single_line_letter(c, &svg_glyph, size, index, run, strength, offset);
            }
            return self.glyph_at_size(c, size, uses_latin, offset);
        }
        let mut g = self.glyph_at_size(c, size, uses_latin, 0)?;
        let slot = (index as u64) << 32;
        let (w, h) = g.mask.dimensions();
        if !g.ink || h < 11 || w < 3 || size > 256. {
            return Self::adjust_strokes(g, offset);
        }
        let gain = f64::from(strength) / 100. * ((f64::from(h) - 10.) / 12.).min(1.);
        let geometry_gain = gain * 1.5;
        let shape_gain = geometry_gain * 1.55;
        let bits = mix(slot ^ mix(self.pen.seed ^ u64::from(c)));
        let proportions = mix(bits ^ 0x6d2b_79f5_1f83_4a9c);
        let width_squeeze = f64::from((proportions >> 8) as u8) / 255.;
        let height_squeeze = f64::from(proportions as u8) / 255.;
        let level = |shift: u32| {
            let independent = f64::from((bits >> shift) as u8) / 127.5 - 1.;
            run.blend(shift, independent)
        };
        let (lean, bow, shoulder, waist, foot, balance, tilt, weight) = (
            level(0),
            level(8),
            level(16),
            level(24),
            level(32),
            level(40),
            level(48),
            level(56),
        );
        let (width, height) = (f64::from(w), f64::from(h));
        let stem = width < 0.33 * height;
        let round = "0oOQ6eCcg9".contains(c);
        let crossing = "xXyYkK48Aa".contains(c);
        let looped = "B38bpdqag69".contains(c);
        let tip = "12zZ7tJjeEL".contains(c);
        // Scale the already rounded size so a fractional font scale cannot
        // shift the outline relative to the original baseline.
        let source = self.glyph_at_size(c, size * 3., uses_latin, 0)?;
        // Align the high resolution outline to the original baseline and side bearings.
        let (ox, oy) = (
            f64::from(3 * g.left - source.left),
            f64::from(3 * g.top - source.top),
        );
        let cross_y = if crossing || looped {
            0.182
        } else if tip {
            0.137
        } else {
            0.095
        };
        let cross_x = if crossing { 0.15 } else { 0.092 };
        let mut out = GrayImage::new(w, h);
        let mut coverage = 0.;
        let mut edge = 0.;
        for (x, y, p) in out.enumerate_pixels_mut() {
            let mut alpha = 0.;
            for dx in [0.25, 0.75] {
                for dy in [0.25, 0.75] {
                    let u = 2. * (f64::from(x) + dx) / width - 1.;
                    let v = 2. * (f64::from(y) + dy) / height - 1.;
                    let (inside, middle) = (1. - u * u, 1. - v * v);
                    let slant = lean * v * if stem { 0.24 } else { 0.148 };
                    let bend = bow * middle * if stem { 0.18 } else { 0.088 };
                    let shift = slant + bend;
                    let narrow = if round {
                        0.
                    } else if stem {
                        0.32
                    } else {
                        0.72
                    };
                    let flank = if looped { 0.12 } else { 0.072 };
                    // Contract within the original mask rather than expanding past its
                    // edges. The bottom anchor keeps every variant on the same baseline.
                    let squeeze_x = u * (1. + geometry_gain * 0.36 * width_squeeze);
                    let squeeze_y = v + geometry_gain * 0.24 * height_squeeze * (v - 1.);
                    let margin_x = (shape_gain
                        * ((1. - narrow) * shift.abs() + flank * (shoulder * v).abs())
                        - geometry_gain * 0.36 * width_squeeze)
                        .max(0.);
                    let mut sx = squeeze_x
                        + u * margin_x
                        + shape_gain
                            * (shift
                                + narrow * shift.abs() * u
                                + inside * (balance * cross_x * middle + shoulder * 0.088 * v)
                                + flank * shoulder * v * u);
                    let mut sy = squeeze_y
                        + shape_gain
                            * (middle * (cross_y * waist + tilt * u * 0.102)
                                + (0.6 + 0.4 * v)
                                    * (if tip { 0.095 } else { 0.067 })
                                    * (foot * u + foot.abs() * v)
                                + (if round { 0.08 } else { 0. }) * u * middle * lean);
                    if stem {
                        let stem_margin_x = (shape_gain * 0.55 * shift.abs()
                            - geometry_gain * 0.36 * width_squeeze)
                            .max(0.);
                        sx = squeeze_x
                            + u * stem_margin_x
                            + shape_gain * (shift + 0.45 * shift.abs() * u);
                        sy = squeeze_y + shape_gain * 0.055 * tilt * middle;
                    }
                    let a = f64::from(sample_coverage(
                        &source.mask,
                        ox + (sx + 1.) * width * 1.5 - 0.5,
                        oy + (sy + 1.) * height * 1.5 - 0.5,
                    )) / 255.;
                    alpha += a;
                }
            }
            // Fade in supersampling too, so 1% remains close to the original.
            let base = f64::from(g.mask[(x, y)][0]) / 255.;
            let a = base + (alpha * 0.25 - base) * (gain * 4.).min(1.);
            let adjusted = a + gain * a * (1. - a) * (weight * 0.25 + 0.42 * (2. * a - 1.));
            coverage += adjusted;
            edge += adjusted * (1. - adjusted);
            *p = Luma([(adjusted * 255.).round() as u8]);
        }
        // Keep the local pen weight close to the face even on a narrow stem.
        let original = g
            .mask
            .as_raw()
            .iter()
            .map(|&a| f64::from(a) / 255.)
            .sum::<f64>();
        let target = original * (1. + run.pressure() * gain);
        let correction = ((target - coverage) / edge.max(1.)).clamp(-0.28, 0.35);
        for p in out.pixels_mut() {
            let a = f64::from(p[0]) / 255.;
            p[0] = ((a + correction * a * (1. - a)) * 255.).round() as u8;
        }
        g.native = None;
        g.mask = out;
        Self::adjust_strokes(g, offset)
    }

    #[allow(clippy::too_many_arguments)]
    fn write_single_line_letter(
        &self,
        c: char,
        svg_glyph: &crate::svg_font::SvgGlyph,
        size: f32,
        index: usize,
        run: Run,
        strength: u8,
        offset: i8,
    ) -> Result<Glyph> {
        let (mut min_x, mut min_y, mut max_x, mut max_y) = (
            f32::INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
        );
        for &(x, y) in svg_glyph.polylines.iter().flatten() {
            if x.is_finite() && y.is_finite() {
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
        let w = max_x - min_x;
        let h = max_y - min_y;
        if !min_x.is_finite() || !min_y.is_finite() || w < 1e-3 || h < 1e-3 {
            return self.draw_single_line_polylines(
                &svg_glyph.polylines,
                svg_glyph.advance_em,
                size,
                offset,
            );
        }
        let slot = (index as u64) << 32;
        let bits = mix(slot ^ mix(self.pen.seed ^ u64::from(c)));
        let level = |shift: u32| {
            let independent = f64::from((bits >> shift) as u8) / 127.5 - 1.;
            run.blend(shift, independent)
        };
        let (lean, bow, shoulder, waist, foot, balance, tilt) = (
            level(0),
            level(8),
            level(16),
            level(24),
            level(32),
            level(40),
            level(48),
        );
        let gain = (f64::from(strength.min(100)) / 100.0)
            * ((f64::from(size) - 10.0) / 14.0).clamp(0.15, 1.0)
            * 0.55;
        let stem = w < 0.33 * h;
        let round = "0oOQ6eCcg9".contains(c);
        let crossing = "xXyYkK48Aa".contains(c);
        let looped = "B38bpdqag69".contains(c);
        let tip = "12zZ7tJjeEL".contains(c);
        let cross_y = if crossing || looped {
            0.182
        } else if tip {
            0.137
        } else {
            0.095
        };
        let cross_x = if crossing { 0.15 } else { 0.092 };
        let narrow = if round {
            0.
        } else if stem {
            0.32
        } else {
            0.72
        };
        let flank = if looped { 0.12 } else { 0.072 };
        let half_w = f64::from(w) * 0.5;
        let half_h = f64::from(h) * 0.5;
        let cx = f64::from(min_x) + half_w;
        let cy = f64::from(min_y) + half_h;

        let mut warped = Vec::with_capacity(svg_glyph.polylines.len());
        for poly in &svg_glyph.polylines {
            if poly.len() < 2 {
                continue;
            }
            let mut out = Vec::with_capacity(poly.len() * 2);
            let push_warped = |dst: &mut Vec<(f32, f32)>, x: f32, y: f32| {
                let u = ((f64::from(x) - cx) / half_w).clamp(-1.0, 1.0);
                let v = ((f64::from(y) - cy) / half_h).clamp(-1.0, 1.0);
                let (inside, middle) = (1. - u * u, 1. - v * v);
                let slant = lean * v * if stem { 0.24 } else { 0.148 };
                let bend = bow * middle * if stem { 0.18 } else { 0.088 };
                let shift = slant + bend;
                let (du, dv) = if stem {
                    (
                        -gain * (shift + 0.45 * shift.abs() * u),
                        -gain * 0.055 * tilt * middle,
                    )
                } else {
                    (
                        -gain
                            * (shift
                                + narrow * shift.abs() * u
                                + inside * (balance * cross_x * middle + shoulder * 0.088 * v)
                                + flank * shoulder * v * u),
                        -gain
                            * (middle * (cross_y * waist + tilt * u * 0.102)
                                + (0.6 + 0.4 * v)
                                    * (if tip { 0.095 } else { 0.067 })
                                    * (foot * u + foot.abs() * v)
                                + (if round { 0.08 } else { 0. }) * u * middle * lean),
                    )
                };
                dst.push((
                    (f64::from(x) + du * half_w) as f32,
                    (f64::from(y) + dv * half_h) as f32,
                ));
            };
            push_warped(&mut out, poly[0].0, poly[0].1);
            for pair in poly.windows(2) {
                let (x0, y0) = pair[0];
                let (x1, y1) = pair[1];
                let dist = (x1 - x0).hypot(y1 - y0);
                let steps = if dist > 0.16 {
                    (dist / 0.16).ceil().clamp(1.0, 8.0) as usize
                } else {
                    1
                };
                for k in 1..=steps {
                    let t = k as f32 / steps as f32;
                    push_warped(&mut out, x0 + (x1 - x0) * t, y0 + (y1 - y0) * t);
                }
            }
            warped.push(out);
        }
        self.draw_single_line_polylines(&warped, svg_glyph.advance_em, size, offset)
    }
}
