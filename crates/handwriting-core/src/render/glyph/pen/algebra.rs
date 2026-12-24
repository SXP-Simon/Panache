//! Handwritten logic turnstiles, precedence, normal subgroup, join, and semidirect product glyphs.
use super::{Glyph, MathPen, quad_curve, quadratic_stroke};
use crate::{Result, render::glyph::PenGesture};
use fontdue::Font;

fn mirror_x(paths: &mut [Vec<(f32, f32)>], width: f32) {
    for (x, _) in paths.iter_mut().flatten() {
        *x = width - *x;
    }
}

fn bowed(p0: (f32, f32), p1: (f32, f32), bend: f32) -> Vec<(f32, f32)> {
    let (dx, dy) = (p1.0 - p0.0, p1.1 - p0.1);
    let len = dx.hypot(dy).max(1.);
    quad_curve(
        p0,
        (
            (p0.0 + p1.0) * 0.5 - dy / len * bend,
            (p0.1 + p1.1) * 0.5 + dx / len * bend,
        ),
        p1,
        8,
    )
}

impl MathPen {
    pub(in crate::render::glyph) fn algebra_symbol(
        &self,
        _font: &Font,
        c: char,
        size: f32,
        gesture: Option<PenGesture>,
    ) -> Result<Option<Glyph>> {
        if !matches!(
            c,
            '⊢' | '⊣'
                | '⊬'
                | '⊨'
                | '⊭'
                | '≺'
                | '≻'
                | '≼'
                | '≽'
                | '⋠'
                | '⋡'
                | '⊲'
                | '⊳'
                | '⊴'
                | '⊵'
                | '⋈'
                | '⋉'
                | '⋊'
        ) {
            return Ok(None);
        }
        let variant = gesture.map(|g| g.hand);
        let hv = variant.map_or(0f32, |v| [-0.02, 0.024, -0.015, 0.018][v as usize]);
        let thickness = self.thickness(size);
        let stacked = matches!(c, '⊨' | '⊭' | '≼' | '≽' | '⋠' | '⋡' | '⊴' | '⊵');
        let height = if stacked {
            (self.height * size).max(((thickness + 2.6) / 0.24).min(size))
        } else {
            self.height * size
        };
        let b = height * 0.030;
        let width = height
            * match c {
                '⊢' | '⊣' | '⊬' | '⊨' | '⊭' => 0.80,
                '⋈' | '⋉' | '⋊' => 0.96,
                _ => 0.90,
            };
        let mut paths = Vec::new();
        match c {
            '⊢' | '⊣' | '⊬' => {
                paths.push(bowed(
                    (width * 0.14, -height * 0.46),
                    (width * (0.14 - hv * 0.4), height * 0.46),
                    b * 0.8,
                ));
                paths.push(bowed(
                    (width * 0.14, 0.),
                    (width * 0.88, -height * 0.015),
                    -b * 0.5,
                ));
                if c == '⊣' {
                    mirror_x(&mut paths, width);
                }
                if c == '⊬' {
                    paths.push(bowed(
                        (width * 0.34, height * 0.48),
                        (width * 0.68, -height * 0.48),
                        -b * 0.5,
                    ));
                }
            }
            '⊨' | '⊭' => {
                let gap = (height * 0.30).max(thickness + 2.2);
                paths.push(bowed(
                    (width * 0.14, -height * 0.46),
                    (width * (0.14 - hv * 0.4), height * 0.46),
                    b * 0.8,
                ));
                paths.push(bowed(
                    (width * 0.14, -gap / 2.),
                    (width * 0.88, -gap / 2. - height * 0.015),
                    -b * 0.4,
                ));
                paths.push(bowed(
                    (width * 0.14, gap / 2.),
                    (width * 0.84, gap / 2. + height * hv * 0.2),
                    b * 0.4,
                ));
                if c == '⊭' {
                    paths.push(bowed(
                        (width * 0.34, height * 0.48),
                        (width * 0.68, -height * 0.48),
                        -b * 0.5,
                    ));
                }
            }
            '≺' | '≻' | '≼' | '≽' | '⋠' | '⋡' => {
                let upper = quadratic_stroke(&[(86, -46), (70, -12), (10, 0)], height);
                let lower = quadratic_stroke(&[(10, 0), (70, 12), (86, 46)], height);
                let x_scale = width / height;
                paths.push(upper.into_iter().map(|(x, y)| (x * x_scale, y)).collect());
                paths.push(lower.into_iter().map(|(x, y)| (x * x_scale, y)).collect());
                if matches!(c, '≻' | '≽' | '⋡') {
                    mirror_x(&mut paths, width);
                }
                if matches!(c, '≼' | '≽' | '⋠' | '⋡') {
                    let clearance = (height * 0.24).max(thickness + 2.);
                    for (_, y) in paths.iter_mut().flatten() {
                        *y = *y * 0.72 - height * 0.14;
                    }
                    let bar_y = height * 0.21 + clearance;
                    paths.push(bowed(
                        (width * 0.12, bar_y),
                        (width * 0.86, bar_y - height * 0.02),
                        -b * 0.4,
                    ));
                    if matches!(c, '⋠' | '⋡') {
                        paths.push(bowed(
                            (width * 0.28, bar_y + height * 0.14),
                            (width * 0.68, -height * 0.52),
                            -b * 0.5,
                        ));
                    }
                }
            }
            '⊲' | '⊳' | '⊴' | '⊵' => {
                // Human 2-stroke triangle: brisk '<' chevron + bowed vertical closing bar.
                let mut chev = bowed((width * 0.88, -height * 0.42), (width * 0.10, 0.), -b * 0.7);
                chev.extend(
                    bowed((width * 0.10, 0.), (width * 0.88, height * 0.42), b * 0.6)
                        .into_iter()
                        .skip(1),
                );
                paths.push(chev);
                paths.push(bowed(
                    (width * 0.88, -height * 0.45),
                    (width * (0.87 - hv * 0.3), height * 0.44),
                    b * 0.6,
                ));
                if matches!(c, '⊳' | '⊵') {
                    mirror_x(&mut paths, width);
                }
                if matches!(c, '⊴' | '⊵') {
                    let clearance = (height * 0.24).max(thickness + 2.);
                    for (_, y) in paths.iter_mut().flatten() {
                        *y = *y * 0.72 - height * 0.14;
                    }
                    let bar_y = height * 0.17 + clearance;
                    paths.push(bowed((width * 0.10, bar_y), (width * 0.88, bar_y), b * 0.4));
                }
            }
            '⋈' | '⋉' | '⋊' => {
                paths.push(bowed(
                    (width * 0.12, -height * 0.38),
                    (width * 0.88, height * 0.38),
                    b * 0.5,
                ));
                paths.push(bowed(
                    (width * 0.12, height * 0.38),
                    (width * 0.88, -height * 0.38),
                    -b * 0.5,
                ));
                if matches!(c, '⋈' | '⋉') {
                    paths.push(bowed(
                        (width * 0.12, -height * 0.40),
                        (width * 0.12, height * 0.40),
                        -b * 0.6,
                    ));
                }
                if matches!(c, '⋈' | '⋊') {
                    paths.push(bowed(
                        (width * 0.88, -height * 0.40),
                        (width * 0.88, height * 0.40),
                        b * 0.6,
                    ));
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
        self.draw_contact(thickness, advance, &paths, gesture)
            .map(Some)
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
        '⊢', '⊣', '⊬', '⊨', '⊭', '≺', '≻', '≼', '≽', '⋠', '⋡', '⊲', '⊳', '⊴', '⊵', '⋈', '⋉', '⋊',
    ];

    fn ink_pixels(g: &Glyph) -> usize {
        g.mask.pixels().filter(|p| p[0] > 100).count()
    }

    fn centroid_x(g: &Glyph) -> f32 {
        let mut sum = 0f32;
        let mut total = 0f32;
        for (x, _, p) in g.mask.enumerate_pixels() {
            let w = f32::from(p[0]);
            sum += x as f32 * w;
            total += w;
        }
        sum / total.max(1.)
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
        let gesture = variant.map(|hand| PenGesture {
            hand,
            ..Default::default()
        });
        pen.algebra_symbol(book.primary(), c, size, gesture)
            .unwrap()
            .expect("should produce handwritten glyph")
    }

    #[test]
    fn renders_unified_math_pen_glyphs_across_fonts_and_modes() {
        let wenkai = book("霞鹜文楷");
        let pen_wk = MathPen::sample(wenkai.primary());
        for c in ALL {
            assert!(
                pen_wk
                    .algebra_symbol(wenkai.primary(), c, 40., None)
                    .unwrap()
                    .is_some_and(|g| g.ink),
                "霞鹜文楷 Neat should draw unified MathPen {c}"
            );
            assert!(
                pen_wk
                    .algebra_symbol(
                        wenkai.primary(),
                        c,
                        40.,
                        Some(PenGesture {
                            hand: 0,
                            ..Default::default()
                        }),
                    )
                    .unwrap()
                    .is_some_and(|g| g.ink),
                "霞鹜文楷 Loose should draw {c}"
            );
        }
        let youzai = book("悠哉手写体");
        let pen_yz = MathPen::sample(youzai.primary());
        for c in ALL {
            assert!(
                pen_yz
                    .algebra_symbol(youzai.primary(), c, 40., None)
                    .unwrap()
                    .is_some_and(|g| g.ink),
                "悠哉手写体 Neat should draw unified MathPen {c}"
            );
            let loose = pen_yz
                .algebra_symbol(
                    youzai.primary(),
                    c,
                    40.,
                    Some(PenGesture {
                        hand: 1,
                        ..Default::default()
                    }),
                )
                .unwrap()
                .unwrap();
            assert!(loose.ink && ink_pixels(&loose) > 30, "loose {c}");
        }
        let liguofu = book("李国夫手写体");
        let pen_lg = MathPen::sample(liguofu.primary());
        for c in ALL {
            let g = pen_lg
                .algebra_symbol(liguofu.primary(), c, 40., None)
                .unwrap()
                .unwrap();
            assert!(g.ink && ink_pixels(&g) > 30, "李国夫手写体 {c}");
            assert!(g.advance > 10., "advance {c}");
            let dyn_g = render_pen("李国夫手写体", c, 40., None, true);
            assert!(dyn_g.ink && ink_pixels(&dyn_g) > 30, "dynamics {c}");
            let small = pen_lg
                .algebra_symbol(liguofu.primary(), c, 16., None)
                .unwrap()
                .unwrap();
            assert!(small.ink && ink_pixels(&small) > 10, "16px {c}");
        }
    }

    #[test]
    fn preserves_orientation_asymmetry_and_cancellation_ink() {
        for (left_sym, right_sym) in [('⊢', '⊣'), ('≺', '≻'), ('⊲', '⊳'), ('⋉', '⋊')]
        {
            let a = render_pen("李国夫手写体", left_sym, 48., None, false);
            let b = render_pen("李国夫手写体", right_sym, 48., None, false);
            let ca = centroid_x(&a) / a.mask.width().saturating_sub(1).max(1) as f32;
            let cb = centroid_x(&b) / b.mask.width().saturating_sub(1).max(1) as f32;
            match (left_sym, right_sym) {
                ('⊢', '⊣') | ('⋉', '⋊') => {
                    assert!(ca < cb - 0.08, "{left_sym}={ca:.3} vs {right_sym}={cb:.3}");
                }
                ('≺', '≻') => {
                    assert!(ca > cb + 0.06, "{left_sym}={ca:.3} vs {right_sym}={cb:.3}");
                }
                ('⊲', '⊳') => {
                    assert!(ca > cb + 0.08, "{left_sym}={ca:.3} vs {right_sym}={cb:.3}");
                }
                _ => unreachable!(),
            }
        }
        for (plain, negated) in [('⊢', '⊬'), ('⊨', '⊭'), ('≼', '⋠'), ('≽', '⋡')] {
            let a = render_pen("李国夫手写体", plain, 48., None, false);
            let b = render_pen("李国夫手写体", negated, 48., None, false);
            assert!(
                ink_pixels(&b) > ink_pixels(&a),
                "{negated} should add cancellation ink over {plain}"
            );
        }
        let join = render_pen("李国夫手写体", '⋈', 48., None, false);
        let ltimes = render_pen("李国夫手写体", '⋉', 48., None, false);
        let rtimes = render_pen("李国夫手写体", '⋊', 48., None, false);
        assert!(ink_pixels(&join) > ink_pixels(&ltimes));
        assert!(ink_pixels(&join) > ink_pixels(&rtimes));
    }

    #[test]
    fn glyphs_dispatch_respects_flag_and_keeps_loose_turnstiles() {
        let book = book("霞鹜文楷");
        let p = Parameters {
            math_writing_style: MathWritingStyle::Loose,
            seed: 42,
            ..Parameters::default()
        };
        let mut enabled = Glyphs::with_parameters(&book, &p).unwrap();
        let mut disabled = Glyphs::with_parameters(&book, &p).unwrap();
        disabled.written_fine30 = false;
        // Loose ⊢ and ⊨ remain owned by pen/loose.rs regardless of written_fine30.
        for c in ['⊢', '⊨'] {
            let a = enabled.unit(&[crate::text::Node::Char(c)], 40., 0).unwrap();
            let b = disabled
                .unit(&[crate::text::Node::Char(c)], 40., 0)
                .unwrap();
            assert_eq!(a.mask, b.mask, "loose {c} should keep pen/loose.rs mask");
        }
        for c in ['≺', '⋈'] {
            let a = enabled.unit(&[crate::text::Node::Char(c)], 40., 0).unwrap();
            let b = disabled
                .unit(&[crate::text::Node::Char(c)], 40., 0)
                .unwrap();
            assert_ne!(
                a.mask, b.mask,
                "loose {c} should change when written_fine30 is toggled"
            );
        }
    }
}
