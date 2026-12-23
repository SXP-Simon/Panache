//! Handwritten negated order/normal-subgroup, forcing, transversality, and squiggle arrow glyphs.
use super::{Glyph, MathPen, is_li_guofu, quadratic_stroke};
use crate::{Result, fonts::visible_glyph};
use fontdue::Font;

fn mirror_x(paths: &mut [Vec<(f32, f32)>], width: f32) {
    for (x, _) in paths.iter_mut().flatten() {
        *x = width - *x;
    }
}

fn tilde_wave(width: f32, y_center: f32, amp: f32) -> Vec<(f32, f32)> {
    let raw = quadratic_stroke(&[(10, 0), (30, -100), (50, 0), (70, 100), (90, 0)], 100.);
    raw.into_iter()
        .map(|(x, y)| (x * width / 100., y_center + y * amp / 100.))
        .collect()
}

fn quad_curve(p0: (f32, f32), p1: (f32, f32), p2: (f32, f32), steps: usize) -> Vec<(f32, f32)> {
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

impl MathPen {
    pub(in crate::render::glyph) fn forcing_symbol(
        &self,
        font: &Font,
        c: char,
        size: f32,
        variant: Option<u8>,
    ) -> Result<Option<Glyph>> {
        if !matches!(
            c,
            '⊀' | '⊁'
                | '⋪'
                | '⋫'
                | '⋬'
                | '⋭'
                | '≁'
                | '≄'
                | '≉'
                | '⊩'
                | '⊪'
                | '⊮'
                | '⊯'
                | '⋔'
                | '≬'
                | '⇜'
                | '⇝'
                | '↭'
        ) {
            return Ok(None);
        }
        if variant.is_none() && !is_li_guofu(font) && visible_glyph(font, c) {
            return Ok(None);
        }

        let thickness = self.thickness(size);
        let height = match c {
            '⋬' | '⋭' => (self.height * size * 1.15).max(((thickness + 1.8) / 0.20).min(size)),
            '≄' | '≉' | '⊯' => {
                (self.height * size * 1.08).max(((thickness + 2.0) / 0.28).min(size))
            }
            '⋔' | '≬' => (self.height * 1.18).min(self.cap * 0.96) * size,
            _ => (self.height * size).max(((thickness + 1.8) / 0.30).min(size)),
        };
        let base_w = (size * (self.height + 0.18)).max(height * 0.94);
        let mut width = match c {
            '⊩' | '⊮' | '⊯' => base_w.max(thickness * 4.0 + 4.0),
            '⊪' => base_w.max(thickness * 5.2 + 5.6),
            '⋔' => (height * 0.98).max(thickness * 4.5 + 5.0),
            '≬' => (height * 0.96).max(thickness * 3.8 + 4.4),
            _ => (base_w * 0.84).max(height * 0.90),
        };

        let mut paths = Vec::new();
        match c {
            '⊀' | '⊁' => {
                let raw =
                    quadratic_stroke(&[(84, -40), (44, -18), (14, 0), (44, 18), (84, 40)], height);
                paths.push(
                    raw.into_iter()
                        .map(|(x, y)| (x * width / height, y))
                        .collect(),
                );
                if c == '⊁' {
                    mirror_x(&mut paths, width);
                }
                paths.push(vec![
                    (width * 0.30, height * 0.48),
                    (width * 0.70, -height * 0.48),
                ]);
            }
            '⋪' | '⋫' => {
                paths.push(vec![
                    (width * 0.84, -height * 0.40),
                    (width * 0.14, 0.),
                    (width * 0.84, height * 0.40),
                    (width * 0.84, -height * 0.40),
                ]);
                if c == '⋫' {
                    mirror_x(&mut paths, width);
                }
                paths.push(vec![
                    (width * 0.30, height * 0.50),
                    (width * 0.70, -height * 0.50),
                ]);
            }
            '⋬' | '⋭' => {
                let bar_gap = (height * 0.20).max(thickness + 1.8);
                let tri_top = -height * 0.50;
                let tri_bot = tri_top + height * 0.56;
                let tri_mid = (tri_top + tri_bot) * 0.5;
                let bar_y = tri_bot + bar_gap;
                paths.push(vec![
                    (width * 0.84, tri_top),
                    (width * 0.14, tri_mid),
                    (width * 0.84, tri_bot),
                    (width * 0.84, tri_top),
                ]);
                paths.push(vec![(width * 0.14, bar_y), (width * 0.84, bar_y)]);
                if c == '⋭' {
                    mirror_x(&mut paths, width);
                }
                paths.push(vec![
                    (width * 0.28, bar_y + height * 0.10),
                    (width * 0.72, tri_top - height * 0.10),
                ]);
            }
            '≁' => {
                // quadratic_stroke hits 50% of control-point height, so 0.48 yields ±0.24h crests.
                paths.push(tilde_wave(width, 0., height * 0.48));
                paths.push(vec![
                    (width * 0.34, height * 0.48),
                    (width * 0.66, -height * 0.48),
                ]);
            }
            '≄' => {
                let amp = height * 0.20;
                let gap = (height * 0.38).max(thickness + amp * 0.5 + 2.0);
                paths.push(tilde_wave(width, -gap * 0.5, amp));
                paths.push(vec![(width * 0.10, gap * 0.5), (width * 0.90, gap * 0.5)]);
                paths.push(vec![
                    (width * 0.30, gap * 0.5 + height * 0.24),
                    (width * 0.70, -gap * 0.5 - height * 0.24),
                ]);
            }
            '≉' => {
                let amp = height * 0.18;
                let gap = (height * 0.38).max(thickness + amp * 0.5 + 2.0);
                paths.push(tilde_wave(width, -gap * 0.5, amp));
                paths.push(tilde_wave(width, gap * 0.5, amp));
                paths.push(vec![
                    (width * 0.30, gap * 0.5 + height * 0.24),
                    (width * 0.70, -gap * 0.5 - height * 0.24),
                ]);
            }
            '⊩' | '⊮' | '⊯' => {
                let bar_gap = (width * 0.26).max(thickness + 1.8);
                let arm = (width * 0.48).max(thickness + 2.8);
                let x1 = width * 0.08;
                let x2 = x1 + bar_gap;
                let x_end = x2 + arm;
                width = width.max(x_end + x1);
                let half = height * 0.46;
                paths.push(vec![(x1, -half), (x1, half)]);
                paths.push(vec![(x2, -half), (x2, half)]);
                if c == '⊯' {
                    let h_gap = (height * 0.34).max(thickness + 1.8);
                    paths.push(vec![(x2, -h_gap * 0.5), (x_end, -h_gap * 0.5)]);
                    paths.push(vec![(x2, h_gap * 0.5), (x_end, h_gap * 0.5)]);
                } else {
                    paths.push(vec![(x2, 0.), (x_end, 0.)]);
                }
                if c == '⊮' {
                    paths.push(vec![
                        (x1 + bar_gap * 0.55, half + height * 0.08),
                        (x_end - arm * 0.15, -half - height * 0.08),
                    ]);
                } else if c == '⊯' {
                    paths.push(vec![
                        (x1 + bar_gap * 0.25, half + height * 0.08),
                        (x_end - arm * 0.22, -half - height * 0.08),
                    ]);
                }
            }
            '⊪' => {
                let bar_gap = (base_w * 0.22).max(thickness + 1.8);
                let arm = (base_w * 0.36).max(thickness + 2.6);
                let pad = (base_w * 0.07).max(1.0);
                let x1 = pad;
                let x2 = x1 + bar_gap;
                let x3 = x2 + bar_gap;
                let x_end = x3 + arm;
                width = width.max(x_end + pad);
                let half = height * 0.46;
                paths.push(vec![(x1, -half), (x1, half)]);
                paths.push(vec![(x2, -half), (x2, half)]);
                paths.push(vec![(x3, -half), (x3, half)]);
                paths.push(vec![(x3, 0.), (x_end, 0.)]);
            }
            '⋔' => {
                // Pitchfork has three prongs pointing downward and one handle pointing upward.
                let x_l = width * 0.14;
                let x_m = width * 0.50;
                let x_r = width * 0.86;
                let top = -height * 0.48;
                let bot = height * 0.46;
                let arch_y = 0.02 * height;
                paths.push(vec![(x_m, top), (x_m, bot)]);
                let mut arch = vec![(x_l, bot), (x_l, arch_y)];
                arch.extend(
                    quad_curve((x_l, arch_y), (x_m, -height * 0.42), (x_r, arch_y), 12)
                        .into_iter()
                        .skip(1),
                );
                arch.push((x_r, bot));
                paths.push(arch);
            }
            '≬' => {
                let top = -height * 0.50;
                let bot = height * 0.50;
                paths.push(quad_curve(
                    (width * 0.74, top),
                    (-width * 0.10, 0.),
                    (width * 0.74, bot),
                    14,
                ));
                paths.push(quad_curve(
                    (width * 0.26, top),
                    (width * 1.10, 0.),
                    (width * 0.26, bot),
                    14,
                ));
            }
            '⇜' | '⇝' | '↭' => {
                let pad = (height * 0.08).max(1.0);
                let head_x = (height * 0.26).max(thickness * 1.8 + 1.8);
                let head_y = (height * 0.32).max(thickness + 2.6);
                let neck_r = head_x + (thickness + 1.6).max(height * 0.12);
                let neck_l = if c == '↭' { neck_r } else { 0. };
                let wave_span = (size * (self.height + 0.16)).max(height * 1.15);
                let left = pad;
                let wave_start = left + neck_l;
                let wave_end = wave_start + wave_span;
                let right = wave_end + neck_r;
                width = right + pad;
                let amp = (height * 0.16).max(1.2).min(head_y * 0.58);
                let steps = 24usize;
                let cycles = 2.0f32;
                let mut shaft = Vec::with_capacity(steps + 3);
                if c == '↭' {
                    shaft.push((left, 0.));
                }
                for i in 0..=steps {
                    let t = i as f32 / steps as f32;
                    let y = -amp * (std::f32::consts::TAU * cycles * t).sin();
                    shaft.push((wave_start + wave_span * t, y));
                }
                shaft.push((right, 0.));
                paths.push(shaft);
                paths.push(vec![
                    (right - head_x, -head_y),
                    (right, 0.),
                    (right - head_x, head_y),
                ]);
                if c == '↭' {
                    paths.push(vec![
                        (left + head_x, -head_y),
                        (left, 0.),
                        (left + head_x, head_y),
                    ]);
                } else if c == '⇜' {
                    mirror_x(&mut paths, width);
                }
            }
            _ => unreachable!(),
        }

        let axis = self.axis * size;
        for (_, y) in paths.iter_mut().flatten() {
            *y += axis;
        }
        self.style_paths(size, width, axis, &mut paths, variant);
        let advance = width + size * 0.08;
        if variant.is_some() || matches!(c, '⇜' | '⇝' | '↭') {
            self.draw_shaped(size, advance, &paths).map(Some)
        } else {
            self.draw(size, advance, &paths).map(Some)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        MathWritingStyle, Parameters,
        render::glyph::{Glyphs, tests::book},
    };

    const ALL: [char; 18] = [
        '⊀', '⊁', '⋪', '⋫', '⋬', '⋭', '≁', '≄', '≉', '⊩', '⊪', '⊮', '⊯', '⋔', '≬', '⇜', '⇝', '↭',
    ];

    fn ink_pixels(g: &Glyph) -> usize {
        g.mask.pixels().filter(|p| p[0] > 100).count()
    }

    fn horizontal_segments(g: &Glyph, y: u32) -> usize {
        let mut count = 0;
        let mut inside = false;
        for x in 0..g.mask.width() {
            let ink = g.mask[(x, y)][0] > 80;
            if ink && !inside {
                count += 1;
            }
            inside = ink;
        }
        count
    }

    fn centroid_x_norm(g: &Glyph) -> f32 {
        let (mut sum, mut total) = (0f32, 0f32);
        for (x, _, p) in g.mask.enumerate_pixels() {
            let w = f32::from(p[0]);
            sum += x as f32 * w;
            total += w;
        }
        (sum / total.max(1.)) / g.mask.width().saturating_sub(1).max(1) as f32
    }

    #[test]
    fn respects_youzai_native_neat_and_draws_missing_and_loose_glyphs() {
        let youzai = book("悠哉手写体");
        let pen_yz = MathPen::sample(youzai.primary());
        for c in ALL {
            assert!(
                pen_yz
                    .forcing_symbol(youzai.primary(), c, 40., None)
                    .unwrap()
                    .is_none(),
                "悠哉手写体 should keep native Neat {c}"
            );
            let loose = pen_yz
                .forcing_symbol(youzai.primary(), c, 40., Some(0))
                .unwrap()
                .unwrap();
            assert!(loose.ink && ink_pixels(&loose) > 25, "loose {c}");
        }

        for font_name in ["霞鹜文楷", "霞鹜漫黑", "云烟体", "李国夫手写体"] {
            let fb = book(font_name);
            let mut pen = MathPen::sample(fb.primary());
            for c in ALL {
                let g = pen
                    .forcing_symbol(fb.primary(), c, 40., None)
                    .unwrap()
                    .unwrap();
                assert!(g.ink && ink_pixels(&g) > 25, "{font_name} {c}");
                assert!(g.advance >= g.right() as f32, "{font_name} advance {c}");
            }
            pen.dynamics = true;
            for c in ['⊩', '⊪', '⋔', '≬', '↭'] {
                let dyn_g = pen
                    .forcing_symbol(fb.primary(), c, 40., None)
                    .unwrap()
                    .unwrap();
                assert!(dyn_g.ink && ink_pixels(&dyn_g) > 25, "{font_name} dyn {c}");
            }
        }
    }

    #[test]
    fn preserves_advance_bar_counts_prongs_cavity_and_mirroring() {
        let lg = book("李国夫手写体");
        let pen = MathPen::sample(lg.primary());
        for size in [16., 24., 48.] {
            for c in ALL {
                let g = pen
                    .forcing_symbol(lg.primary(), c, size, None)
                    .unwrap()
                    .unwrap();
                assert!(
                    g.advance >= g.right() as f32,
                    "{c} {size}: advance {} < right {}",
                    g.advance,
                    g.right()
                );
            }
        }

        for size in [24., 48.] {
            let vdash = pen
                .forcing_symbol(lg.primary(), '⊩', size, None)
                .unwrap()
                .unwrap();
            assert_eq!(
                horizontal_segments(&vdash, vdash.mask.height() / 4),
                2,
                "⊩ should have 2 vertical bars at {size}px"
            );
            let vvdash = pen
                .forcing_symbol(lg.primary(), '⊪', size, None)
                .unwrap()
                .unwrap();
            assert_eq!(
                horizontal_segments(&vvdash, vvdash.mask.height() / 4),
                3,
                "⊪ should have 3 vertical bars at {size}px"
            );
            let fork = pen
                .forcing_symbol(lg.primary(), '⋔', size, None)
                .unwrap()
                .unwrap();
            assert_eq!(
                horizontal_segments(&fork, fork.mask.height() * 4 / 5),
                3,
                "⋔ should have 3 downward prongs at {size}px"
            );
            assert_eq!(
                horizontal_segments(&fork, fork.mask.height() / 6),
                1,
                "⋔ should have 1 upward handle at {size}px"
            );
            let between = pen
                .forcing_symbol(lg.primary(), '≬', size, None)
                .unwrap()
                .unwrap();
            assert_eq!(
                horizontal_segments(&between, between.mask.height() / 2),
                2,
                "≬ should have open middle cavity at {size}px"
            );
        }

        let top_centroid_x = |g: &Glyph| {
            let limit = (g.mask.height() / 3).max(1);
            let (mut sum, mut total) = (0f32, 0f32);
            for (x, y, p) in g.mask.enumerate_pixels() {
                if y < limit {
                    let w = f32::from(p[0]);
                    sum += x as f32 * w;
                    total += w;
                }
            }
            (sum / total.max(1.)) / g.mask.width().saturating_sub(1).max(1) as f32
        };

        for (l, r) in [('⊀', '⊁'), ('⋪', '⋫'), ('⋬', '⋭'), ('⇜', '⇝')] {
            let a = pen
                .forcing_symbol(lg.primary(), l, 48., None)
                .unwrap()
                .unwrap();
            let b = pen
                .forcing_symbol(lg.primary(), r, 48., None)
                .unwrap()
                .unwrap();
            assert_ne!(a.mask, b.mask, "{l} and {r} must differ");
            if matches!(l, '⊀' | '⋪' | '⋬') {
                // In the top third, the unmirrored slash sits identically while open arms/edge sit on opposite sides.
                assert!(
                    top_centroid_x(&a) > top_centroid_x(&b) + 0.08,
                    "{l} ({:.3}) top third should sit heavier right than {r} ({:.3})",
                    top_centroid_x(&a),
                    top_centroid_x(&b)
                );
            } else {
                // ⇜ points left (head on left), ⇝ points right (head on right).
                assert!(
                    centroid_x_norm(&a) + 0.04 < centroid_x_norm(&b),
                    "{l} ({:.3}) should sit heavier left than {r} ({:.3})",
                    centroid_x_norm(&a),
                    centroid_x_norm(&b)
                );
            }
        }
        let vertical_segments = |g: &Glyph, x: u32| {
            let mut count = 0;
            let mut inside = false;
            for y in 0..g.mask.height() {
                let ink = g.mask[(x, y)][0] > 80;
                if ink && !inside {
                    count += 1;
                }
                inside = ink;
            }
            count
        };
        let has_open_head = |g: &Glyph, left_side: bool| {
            let w = g.mask.width();
            let range = if left_side { 0..w / 3 } else { w * 2 / 3..w };
            range.into_iter().any(|x| vertical_segments(g, x) == 3)
        };
        for font_name in ["李国夫手写体", "霞鹜漫黑"] {
            let fb = book(font_name);
            let fpen = MathPen::sample(fb.primary());
            for size in [16., 24., 48.] {
                let left_sq = fpen
                    .forcing_symbol(fb.primary(), '⇜', size, None)
                    .unwrap()
                    .unwrap();
                let right_sq = fpen
                    .forcing_symbol(fb.primary(), '⇝', size, None)
                    .unwrap()
                    .unwrap();
                let both_sq = fpen
                    .forcing_symbol(fb.primary(), '↭', size, None)
                    .unwrap()
                    .unwrap();
                assert!(
                    has_open_head(&left_sq, true),
                    "{font_name} ⇜ {size}px should have open left arrowhead"
                );
                assert!(
                    has_open_head(&right_sq, false),
                    "{font_name} ⇝ {size}px should have open right arrowhead"
                );
                assert!(
                    has_open_head(&both_sq, true) && has_open_head(&both_sq, false),
                    "{font_name} ↭ {size}px should have open arrowheads on both ends"
                );
            }
            for size in [24., 48.] {
                let vdash = fpen
                    .forcing_symbol(fb.primary(), '⊩', size, None)
                    .unwrap()
                    .unwrap();
                assert_eq!(horizontal_segments(&vdash, vdash.mask.height() / 4), 2);
                let vvdash = fpen
                    .forcing_symbol(fb.primary(), '⊪', size, None)
                    .unwrap()
                    .unwrap();
                assert_eq!(horizontal_segments(&vvdash, vvdash.mask.height() / 4), 3);
                let fork = fpen
                    .forcing_symbol(fb.primary(), '⋔', size, None)
                    .unwrap()
                    .unwrap();
                assert_eq!(horizontal_segments(&fork, fork.mask.height() * 4 / 5), 3);
                assert_eq!(horizontal_segments(&fork, fork.mask.height() / 6), 1);
                let between = fpen
                    .forcing_symbol(fb.primary(), '≬', size, None)
                    .unwrap()
                    .unwrap();
                assert_eq!(horizontal_segments(&between, between.mask.height() / 2), 2);
            }
        }
        assert!(
            ink_pixels(
                &pen.forcing_symbol(lg.primary(), '⊯', 48., None)
                    .unwrap()
                    .unwrap()
            ) > ink_pixels(
                &pen.forcing_symbol(lg.primary(), '⊮', 48., None)
                    .unwrap()
                    .unwrap()
            )
        );
    }

    #[test]
    fn glyphs_dispatch_respects_written_forcing_flag() {
        let fb = book("云烟体");
        let p = Parameters {
            math_writing_style: MathWritingStyle::Neat,
            seed: 7,
            ..Parameters::default()
        };
        let mut enabled = Glyphs::with_parameters(&fb, &p).unwrap();
        let mut disabled = Glyphs::with_parameters(&fb, &p).unwrap();
        disabled.written_forcing = false;
        for c in ['⊀', '⋬', '≁', '⊪', '⋔', '≬', '↭'] {
            let a = enabled.unit(&[crate::text::Node::Char(c)], 40., 0).unwrap();
            let b = disabled
                .unit(&[crate::text::Node::Char(c)], 40., 0)
                .unwrap();
            assert_ne!(a.mask, b.mask, "{c} should toggle with written_forcing");
        }
    }
}
