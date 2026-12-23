//! Handwritten definition, equivalence, covering, circled, and boxed binary operator glyphs.
use super::{Glyph, MathPen, is_li_guofu, quadratic_stroke};
use crate::{Result, fonts::visible_glyph};
use fontdue::Font;
use std::f32::consts::{FRAC_1_SQRT_2, TAU};

fn scale_path(points: &[(f32, f32)], width: f32, height: f32) -> Vec<(f32, f32)> {
    points
        .iter()
        .map(|&(x, y)| (x * width / 100., y * height / 100.))
        .collect()
}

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

fn winged_arch(width: f32, y_wing: f32, peak_delta: f32) -> Vec<(f32, f32)> {
    let mut path = vec![(width * 0.10, y_wing), (width * 0.24, y_wing)];
    let steps = 12;
    for i in 1..steps {
        let t = i as f32 / steps as f32;
        let u = 1. - t;
        let x = u * u * 0.24 + 2. * u * t * 0.50 + t * t * 0.76;
        let y = 2. * u * t * peak_delta;
        path.push((width * x, y_wing + y));
    }
    path.push((width * 0.76, y_wing));
    path.push((width * 0.90, y_wing));
    path
}

fn circle_ring(cx: f32, r: f32) -> Vec<(f32, f32)> {
    const STEPS: usize = 32;
    let mut pts = Vec::with_capacity(STEPS + 1);
    for i in 0..STEPS {
        let a = i as f32 * TAU / STEPS as f32;
        pts.push((cx + r * a.cos(), r * a.sin()));
    }
    pts.push(pts[0]);
    pts
}

impl MathPen {
    pub(in crate::render::glyph) fn definition_symbol(
        &self,
        font: &Font,
        c: char,
        size: f32,
        variant: Option<u8>,
    ) -> Result<Option<Glyph>> {
        if !matches!(
            c,
            '≔' | '≕'
                | '≜'
                | '⋖'
                | '⋗'
                | '≊'
                | '≂'
                | '≎'
                | '≏'
                | '≆'
                | '≇'
                | '⊕'
                | '⊖'
                | '⊗'
                | '⊘'
                | '⊞'
                | '⊟'
                | '⊠'
                | '⊡'
        ) {
            return Ok(None);
        }
        if variant.is_none() && !is_li_guofu(font) && visible_glyph(font, c) {
            return Ok(None);
        }

        let thickness = self.thickness(size);
        let boxed_or_circled = matches!(c, '⊕' | '⊖' | '⊗' | '⊘' | '⊞' | '⊟' | '⊠' | '⊡');
        let stacked3 = matches!(c, '≜' | '≊' | '≆' | '≇');
        let height = if boxed_or_circled {
            (self.height * 1.18).min(self.cap * 0.96) * size
        } else if stacked3 {
            (self.height * size * 1.15).max(((thickness + 2.2) / 0.23).min(size))
        } else {
            (self.height * size).max(((thickness + 2.0) / 0.28).min(size))
        };
        let rel_w = (size * (self.height + 0.18) * 0.80).max(height * 0.92);
        let width = match c {
            '≔' | '≕' => (size * (self.height + 0.24)).max(thickness * 5.0 + 4.0),
            '⊕' | '⊖' | '⊗' | '⊘' => height * 0.96,
            '⊞' | '⊟' | '⊠' | '⊡' => height * 0.94,
            _ => rel_w,
        };
        let mut paths = Vec::new();
        match c {
            '≔' | '≕' => {
                let dot_r = (thickness * 0.22).clamp(0.35, 0.85);
                let gap = (height * 0.38).max(thickness + 2. * dot_r + 2.0);
                let x_dot = width * 0.12;
                let x_eq = (width * 0.40).max(x_dot + thickness + gap * self.slant.abs() + 2.4);
                let x_end = width * 0.94;
                for y in [-gap / 2., gap / 2.] {
                    paths.push(vec![(x_dot, y - dot_r), (x_dot, y + dot_r)]);
                    paths.push(vec![(x_eq, y), (x_end, y)]);
                }
                if c == '≕' {
                    mirror_x(&mut paths, width);
                }
            }
            '≜' => {
                let clearance = (height * 0.25).max(thickness + 1.8);
                let base_y = -height * 0.08;
                paths.push(vec![
                    (width * 0.24, base_y),
                    (width * 0.50, base_y - height * 0.38),
                    (width * 0.76, base_y),
                    (width * 0.24, base_y),
                ]);
                paths.push(vec![
                    (width * 0.10, base_y + clearance),
                    (width * 0.90, base_y + clearance),
                ]);
                paths.push(vec![
                    (width * 0.10, base_y + 2. * clearance),
                    (width * 0.90, base_y + 2. * clearance),
                ]);
            }
            '⋖' | '⋗' => {
                paths.push(scale_path(
                    &[(84., -42.), (12., 0.), (84., 42.)],
                    width,
                    height,
                ));
                let dot_r = (thickness * 0.22).clamp(0.35, 0.85);
                paths.push(vec![(width * 0.64 - dot_r, 0.), (width * 0.64 + dot_r, 0.)]);
                if c == '⋗' {
                    mirror_x(&mut paths, width);
                }
            }
            '≂' => {
                let amp = height * 0.11;
                let gap = (height * 0.40).max(thickness + amp + 2.0);
                paths.push(vec![(width * 0.10, -gap / 2.), (width * 0.90, -gap / 2.)]);
                paths.push(tilde_wave(width, gap / 2., amp));
            }
            '≊' => {
                let amp = height * 0.09;
                let gap = (height * 0.32).max(thickness + amp + 2.0);
                paths.push(tilde_wave(width, -gap, amp));
                paths.push(tilde_wave(width, 0., amp));
                paths.push(vec![(width * 0.10, gap), (width * 0.90, gap)]);
            }
            '≎' | '≏' => {
                let gap = (height * 0.24).max(thickness + 2.0);
                paths.push(winged_arch(width, -gap / 2., -height * 0.34));
                if c == '≎' {
                    paths.push(winged_arch(width, gap / 2., height * 0.34));
                } else {
                    paths.push(vec![(width * 0.10, gap / 2.), (width * 0.90, gap / 2.)]);
                }
            }
            '≆' | '≇' => {
                let amp = height * 0.09;
                let gap = (height * 0.32).max(thickness + amp + 2.0);
                paths.push(tilde_wave(width, -gap, amp));
                paths.push(vec![(width * 0.10, 0.), (width * 0.90, 0.)]);
                paths.push(vec![(width * 0.10, gap), (width * 0.90, gap)]);
                if c == '≆' {
                    // U+2246 negates only the lower equality bars, keeping the upper tilde intact.
                    paths.push(vec![
                        (width * 0.50, -gap * 0.45),
                        (width * 0.50, gap + height * 0.14),
                    ]);
                } else {
                    // U+2247 cancels all three strokes with a rising diagonal slash.
                    paths.push(vec![
                        (width * 0.30, gap + height * 0.16),
                        (width * 0.70, -gap - height * 0.16),
                    ]);
                }
            }
            '⊕' | '⊖' | '⊗' | '⊘' => {
                let cx = width * 0.50;
                let r = width * 0.44;
                let d = r * FRAC_1_SQRT_2;
                paths.push(circle_ring(cx, r));
                match c {
                    '⊕' => {
                        paths.push(vec![(cx - r, 0.), (cx + r, 0.)]);
                        paths.push(vec![(cx, -r), (cx, r)]);
                    }
                    '⊖' => paths.push(vec![(cx - r, 0.), (cx + r, 0.)]),
                    '⊗' => {
                        paths.push(vec![(cx - d, -d), (cx + d, d)]);
                        paths.push(vec![(cx - d, d), (cx + d, -d)]);
                    }
                    '⊘' => paths.push(vec![(cx - d, d), (cx + d, -d)]),
                    _ => unreachable!(),
                }
            }
            '⊞' | '⊟' | '⊠' | '⊡' => {
                let cx = width * 0.50;
                let half = height * 0.42;
                paths.push(vec![
                    (cx - half, -half),
                    (cx + half, -half),
                    (cx + half, half),
                    (cx - half, half),
                    (cx - half, -half),
                ]);
                match c {
                    '⊞' => {
                        paths.push(vec![(cx - half, 0.), (cx + half, 0.)]);
                        paths.push(vec![(cx, -half), (cx, half)]);
                    }
                    '⊟' => paths.push(vec![(cx - half, 0.), (cx + half, 0.)]),
                    '⊠' => {
                        paths.push(vec![(cx - half, -half), (cx + half, half)]);
                        paths.push(vec![(cx - half, half), (cx + half, -half)]);
                    }
                    '⊡' => {
                        let dot_r = (thickness * 0.45).min(height * 0.08).max(0.8);
                        paths.push(vec![(cx - dot_r, 0.), (cx + dot_r, 0.)]);
                    }
                    _ => unreachable!(),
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
        if variant.is_some() {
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

    const ALL: [char; 19] = [
        '≔', '≕', '≜', '⋖', '⋗', '≊', '≂', '≎', '≏', '≆', '≇', '⊕', '⊖', '⊗', '⊘', '⊞', '⊟', '⊠',
        '⊡',
    ];

    fn ink_pixels(g: &Glyph) -> usize {
        g.mask.pixels().filter(|p| p[0] > 100).count()
    }

    fn render_pen(
        font_name: &str,
        c: char,
        size: f32,
        variant: Option<u8>,
        dynamics: bool,
    ) -> Glyph {
        let book = book(font_name);
        let mut pen = MathPen::sample(book.primary());
        pen.dynamics = dynamics;
        pen.definition_symbol(book.primary(), c, size, variant)
            .unwrap()
            .expect("should produce handwritten definition/operator glyph")
    }

    #[test]
    fn renders_missing_and_loose_glyphs_while_respecting_native_neat_faces() {
        let wenkai = book("霞鹜文楷");
        let pen_wk = MathPen::sample(wenkai.primary());
        let wk_native = ['≜', '≂', '⊕', '⊖', '⊗', '⊘', '⊞', '⊠'];
        for c in wk_native {
            assert!(
                pen_wk
                    .definition_symbol(wenkai.primary(), c, 40., None)
                    .unwrap()
                    .is_none(),
                "霞鹜文楷 should keep native Neat {c}"
            );
            assert!(
                pen_wk
                    .definition_symbol(wenkai.primary(), c, 40., Some(0))
                    .unwrap()
                    .is_some(),
                "霞鹜文楷 Loose should draw {c}"
            );
        }
        for c in ALL.into_iter().filter(|c| !wk_native.contains(c)) {
            assert!(
                pen_wk
                    .definition_symbol(wenkai.primary(), c, 40., None)
                    .unwrap()
                    .is_some(),
                "霞鹜文楷 Neat should supply fallback for missing {c}"
            );
        }
        let manhei = book("霞鹜漫黑");
        let pen_mh = MathPen::sample(manhei.primary());
        assert!(
            pen_mh
                .definition_symbol(manhei.primary(), '≜', 40., None)
                .unwrap()
                .is_none()
        );
        let youzai = book("悠哉手写体");
        let pen_yz = MathPen::sample(youzai.primary());
        for c in ALL {
            assert!(
                pen_yz
                    .definition_symbol(youzai.primary(), c, 40., None)
                    .unwrap()
                    .is_none(),
                "悠哉手写体 should keep native Neat {c}"
            );
            let loose = pen_yz
                .definition_symbol(youzai.primary(), c, 40., Some(1))
                .unwrap()
                .unwrap();
            assert!(loose.ink && ink_pixels(&loose) > 30, "loose {c}");
        }
        let liguofu = book("李国夫手写体");
        let pen_lg = MathPen::sample(liguofu.primary());
        for c in ALL {
            let g = pen_lg
                .definition_symbol(liguofu.primary(), c, 40., None)
                .unwrap()
                .unwrap();
            assert!(g.ink && ink_pixels(&g) > 30, "李国夫手写体 {c}");
            assert!(g.advance > 10., "advance {c}");
            let dyn_g = render_pen("李国夫手写体", c, 40., None, true);
            assert!(dyn_g.ink && ink_pixels(&dyn_g) > 30, "dynamics {c}");
            let small = pen_lg
                .definition_symbol(liguofu.primary(), c, 16., None)
                .unwrap()
                .unwrap();
            assert!(small.ink && ink_pixels(&small) > 10, "16px {c}");
        }
    }

    #[test]
    fn preserves_orientation_negation_and_inner_operator_differences() {
        let lg = book("李国夫手写体");
        let pen = MathPen::sample(lg.primary());
        let draw = |c: char| {
            pen.definition_symbol(lg.primary(), c, 48., None)
                .unwrap()
                .expect("should produce handwritten definition/operator glyph")
        };

        let coloneq = draw('≔');
        let eqcolon = draw('≕');
        assert_ne!(coloneq.mask, eqcolon.mask);
        let gap_left = (1..coloneq.mask.width() - 1)
            .find(|&x| (0..coloneq.mask.height()).all(|y| coloneq.mask[(x, y)][0] <= 80))
            .expect("≔ should have clear gap between : and =");
        let gap_right = (1..eqcolon.mask.width() - 1)
            .rfind(|&x| (0..eqcolon.mask.height()).all(|y| eqcolon.mask[(x, y)][0] <= 80))
            .expect("≕ should have clear gap between = and :");
        assert!(
            gap_left < coloneq.mask.width() / 2,
            "≔ gap={gap_left} should sit in left half of width {}",
            coloneq.mask.width()
        );
        assert!(
            gap_right > eqcolon.mask.width() / 2,
            "≕ gap={gap_right} should sit in right half of width {}",
            eqcolon.mask.width()
        );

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
        let a = draw('⋖');
        let b = draw('⋗');
        let ca = top_centroid_x(&a);
        let cb = top_centroid_x(&b);
        assert!(
            ca > cb + 0.15,
            "⋖={ca:.3} upper arms should sit right of ⋗={cb:.3}"
        );
        let ncong_eq = draw('≆');
        let ncong_all = draw('≇');
        assert_ne!(ncong_eq.mask, ncong_all.mask);
        // ≇ crosses the top tilde wave, adding more ink in the upper third than ≆.
        let top_third = |g: &Glyph| {
            let limit = g.mask.height() / 3;
            g.mask
                .enumerate_pixels()
                .filter(|(_, y, p)| *y < limit && p[0] > 100)
                .count()
        };
        assert!(top_third(&ncong_all) > top_third(&ncong_eq));
        assert!(ink_pixels(&draw('⊕')) > ink_pixels(&draw('⊖')));
        assert!(ink_pixels(&draw('⊞')) > ink_pixels(&draw('⊟')));
        assert!(ink_pixels(&draw('⊠')) > ink_pixels(&draw('⊡')));
        // Circled and boxed pairs are all distinct.
        let mut seen = std::collections::HashSet::new();
        for c in ['⊕', '⊖', '⊗', '⊘', '⊞', '⊟', '⊠', '⊡', '≎', '≏', '≂', '≊']
        {
            assert!(
                seen.insert(draw(c).mask.into_raw()),
                "duplicate mask for {c}"
            );
        }
    }

    #[test]
    fn glyphs_dispatch_respects_written_definitions_flag() {
        let book = book("霞鹜文楷");
        let p = Parameters {
            math_writing_style: MathWritingStyle::Neat,
            seed: 11,
            ..Parameters::default()
        };
        let mut enabled = Glyphs::with_parameters(&book, &p).unwrap();
        let mut disabled = Glyphs::with_parameters(&book, &p).unwrap();
        disabled.written_definitions = false;
        for c in ['≔', '≕', '⋖', '≆', '⊟', '⊡'] {
            let a = enabled.unit(&[crate::text::Node::Char(c)], 40., 0).unwrap();
            let b = disabled
                .unit(&[crate::text::Node::Char(c)], 40., 0)
                .unwrap();
            assert_ne!(a.mask, b.mask, "{c} should toggle with written_definitions");
        }
    }

    fn vertical_segments(g: &Glyph, x: u32) -> usize {
        let mut segments = 0;
        let mut in_ink = false;
        for y in 0..g.mask.height() {
            let ink = g.mask[(x, y)][0] > 80;
            if ink && !in_ink {
                segments += 1;
            }
            in_ink = ink;
        }
        segments
    }

    #[test]
    fn preserves_advance_bounds_and_vertical_ink_separation() {
        for (font_name, variant) in [
            ("云烟体", None),
            ("李国夫手写体", None),
            ("霞鹜文楷", Some(0)),
            ("悠哉手写体", Some(0)),
        ] {
            let font_book = book(font_name);
            let pen = MathPen::sample(font_book.primary());
            for size in [16., 24., 48.] {
                for c in ALL {
                    let g = pen
                        .definition_symbol(font_book.primary(), c, size, variant)
                        .unwrap()
                        .expect("should produce handwritten definition/operator glyph");
                    assert!(
                        g.advance >= g.right() as f32,
                        "{font_name} {c} {size}: advance {} < right {}",
                        g.advance,
                        g.right()
                    );
                }
            }
        }

        let lg = book("李国夫手写体");
        let pen = MathPen::sample(lg.primary());
        for size in [24., 48.] {
            let coloneq = pen
                .definition_symbol(lg.primary(), '≔', size, None)
                .unwrap()
                .unwrap();
            let left_w = (coloneq.mask.width() / 2).max(1);
            let colon_x = (0..left_w)
                .max_by_key(|&x| {
                    (0..coloneq.mask.height())
                        .filter(|&y| coloneq.mask[(x, y)][0] > 80)
                        .count()
                })
                .unwrap();
            assert_eq!(
                vertical_segments(&coloneq, colon_x),
                2,
                "≔ colon dots should stay separated at {size}px (x={colon_x})"
            );

            // Hollow triangle ≜ has 4 center-column crossings (apex, base, upper =, lower =).
            for (c, expected) in [('≜', 4), ('≊', 3), ('≂', 2), ('≎', 2), ('≏', 2)] {
                let g = pen
                    .definition_symbol(lg.primary(), c, size, None)
                    .unwrap()
                    .unwrap();
                let mid_x = g.mask.width() / 2;
                assert_eq!(
                    vertical_segments(&g, mid_x),
                    expected,
                    "{c} mid column should have {expected} vertical ink segments at {size}px (x={mid_x})"
                );
            }
        }
    }
}
