//! Vary the local proportions inside a letter or digit. Only the copy used for writing is changed.
use super::{Glyph, Glyphs, flow::Run, gesture::mix};
use crate::{Result, render::sample_coverage};
use image::{GrayImage, Luma};

impl Glyphs<'_> {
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
        if self.book.has_single_line(c) {
            return self.glyph_at_size(c, size, uses_latin, offset);
        }
        let mut g = self.glyph_at_size(c, size, uses_latin, 0)?;
        let slot = (index as u64) << 32;
        let (w, h) = g.mask.dimensions();
        if !g.ink || h < 11 || w < 3 || size > 256. {
            return Self::adjust_strokes(g, offset);
        }
        let gain = f64::from(strength) / 100. * ((f64::from(h) - 10.) / 12.).min(1.);
        let bits = mix(slot ^ mix(self.pen.seed ^ u64::from(c)));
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
                    let mut sx = u + gain
                        * (shift
                            + narrow * shift.abs() * u
                            + inside * (balance * cross_x * middle + shoulder * 0.088 * v)
                            + flank * shoulder * v * u);
                    let mut sy = v + gain
                        * (middle * (cross_y * waist + tilt * u * 0.102)
                            + (0.6 + 0.4 * v)
                                * (if tip { 0.095 } else { 0.067 })
                                * (foot * u + foot.abs() * v)
                            + (if round { 0.08 } else { 0. }) * u * middle * lean);
                    if stem {
                        sx = u + gain * (shift + 0.45 * shift.abs() * u);
                        sy = v + gain * 0.055 * tilt * middle;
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
}
