//! Handwritten definition, equivalence, covering, circled, boxed, proportionality, and logic-dot operator glyphs.
use super::{Glyph, MathPen, freehand_loop, freehand_loop_point, quad_curve, quadratic_stroke};
use crate::{Result, render::glyph::PenGesture};
use fontdue::Font;
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI};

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

impl MathPen {
    pub(in crate::render::glyph) fn definition_symbol(
        &self,
        _font: &Font,
        c: char,
        size: f32,
        gesture: Option<PenGesture>,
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
                | '≢'
                | '∷'
                | '∴'
                | '∵'
                | '∝'
                | '∼'
                | '≃'
                | '≅'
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
        let variant = gesture.map(|g| g.hand);
        let hv = variant.map_or(0f32, |v| [-0.02, 0.024, -0.015, 0.018][v as usize]);
        let thickness = self.thickness(size);
        let boxed_or_circled = matches!(c, '⊕' | '⊖' | '⊗' | '⊘' | '⊞' | '⊟' | '⊠' | '⊡');
        let stacked3 = matches!(c, '≜' | '≊' | '≆' | '≇' | '≢' | '≅');
        let height = if boxed_or_circled {
            (self.height * 1.18).min(self.cap * 0.96) * size
        } else if stacked3 {
            (self.height * size * 1.15).max(((thickness + 2.2) / 0.23).min(size))
        } else {
            (self.height * size).max(((thickness + 2.0) / 0.28).min(size))
        };
        let b = height * 0.028;
        let rel_w = (size * (self.height + 0.18) * 0.80).max(height * 0.92);
        let width = match c {
            '≔' | '≕' => (size * (self.height + 0.24)).max(thickness * 5.0 + 4.0),
            '∷' => (height * 0.72).max(thickness * 3.4 + 3.6),
            '∴' | '∵' => (height * 0.86).max(thickness * 4.0 + 4.0),
            '∝' => (height * 1.06).max(thickness * 4.4 + 4.0),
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
                for (idx, y) in [-gap / 2., gap / 2.].into_iter().enumerate() {
                    let dx = if idx == 0 { width * 0.02 } else { 0. };
                    paths.push(vec![(x_dot + dx, y - dot_r), (x_dot + dx, y + dot_r)]);
                    paths.push(bowed(
                        (x_eq + dx, y),
                        (x_end, y - height * hv * 0.3),
                        b * 0.4,
                    ));
                }
                if c == '≕' {
                    mirror_x(&mut paths, width);
                }
            }
            '∷' => {
                let dot_r = (thickness * 0.28).clamp(0.45, 1.05);
                let dx = (width * 0.28).max(thickness + dot_r + 1.8);
                let dy = (height * 0.24).max(thickness + dot_r + 1.8);
                let cx = width * 0.50;
                for (ox, oy) in [
                    (-dx, -dy),
                    (dx * 0.96, -dy * 1.04),
                    (-dx * 1.04, dy * 0.96),
                    (dx, dy),
                ] {
                    paths.push(vec![(cx + ox - dot_r, oy), (cx + ox + dot_r, oy)]);
                }
            }
            '∴' | '∵' => {
                let dot_r = (thickness * 0.30).clamp(0.50, 1.15);
                let spread = (width * 0.32).max(thickness * 1.2 + dot_r + 1.8);
                let dy = (height * 0.26).max(thickness * 1.2 + dot_r + 1.8);
                let cx = width * 0.50;
                let s = if c == '∴' { 1. } else { -1. };
                let pts = [
                    (cx + width * hv * 0.4, -s * dy),
                    (cx - spread, s * dy),
                    (cx + spread * 0.96, s * dy * 0.96),
                ];
                for (x, y) in pts {
                    paths.push(vec![(x - dot_r, y), (x + dot_r, y)]);
                }
            }
            '∝' => {
                // Single-stroke human proportional-to ribbon loop (open on right).
                let h = height * 0.80;
                let mut stroke = quad_curve(
                    (width * 0.92, -h * 0.34),
                    (width * 0.62, -h * 0.28),
                    (width * 0.46, 0.),
                    10,
                );
                super::push_quad(
                    &mut stroke,
                    (width * 0.28, h * 0.34),
                    (width * 0.12, h * 0.24),
                    8,
                );
                super::push_quad(
                    &mut stroke,
                    (width * -0.02, 0.),
                    (width * 0.14, -h * 0.26),
                    8,
                );
                super::push_quad(
                    &mut stroke,
                    (width * 0.32, -h * 0.34),
                    (width * 0.48, 0.02 * h),
                    8,
                );
                super::push_quad(
                    &mut stroke,
                    (width * 0.66, h * 0.30),
                    (width * 0.94, h * 0.32),
                    10,
                );
                paths.push(stroke);
            }
            '∼' => {
                paths.push(tilde_wave(width, 0., height * 0.44));
            }
            '≃' => {
                let amp = height * 0.16;
                let gap = (height * 0.38).max(thickness + amp * 0.5 + 2.0);
                paths.push(tilde_wave(width, -gap * 0.5, amp));
                paths.push(bowed(
                    (width * 0.10, gap * 0.5),
                    (width * 0.90, gap * 0.5 - height * 0.015),
                    b * 0.4,
                ));
            }
            '≅' => {
                let amp = height * 0.12;
                let gap = (height * 0.32).max(thickness + amp + 2.0);
                paths.push(tilde_wave(width, -gap, amp));
                paths.push(bowed(
                    (width * 0.12, 0.),
                    (width * 0.88, -height * 0.015),
                    -b * 0.4,
                ));
                paths.push(bowed(
                    (width * 0.09, gap),
                    (width * 0.91, gap + height * hv * 0.3),
                    b * 0.4,
                ));
            }
            '≢' => {
                let gap = (height * 0.32).max(thickness + 1.9);
                paths.push(bowed(
                    (width * 0.12, -gap),
                    (width * 0.88, -gap - height * 0.01),
                    -b * 0.4,
                ));
                paths.push(bowed(
                    (width * 0.09, 0.),
                    (width * 0.86, height * hv * 0.3),
                    b * 0.3,
                ));
                paths.push(bowed(
                    (width * 0.11, gap),
                    (width * 0.91, gap - height * 0.015),
                    -b * 0.4,
                ));
                paths.push(bowed(
                    (width * 0.28, gap + height * 0.16),
                    (width * 0.72, -gap - height * 0.16),
                    -b * 0.5,
                ));
            }
            '≜' => {
                // Handwritten rounded-turn Δ over slightly staggered equal bars.
                let clearance = (height * 0.25).max(thickness + 1.8);
                let base_y = -height * 0.08;
                let mut tri = bowed(
                    (width * 0.24, base_y),
                    (width * 0.50, base_y - height * 0.38),
                    -b * 0.5,
                );
                tri.extend(
                    bowed(
                        (width * 0.50, base_y - height * 0.38),
                        (width * 0.77, base_y + height * 0.01),
                        b * 0.5,
                    )
                    .into_iter()
                    .skip(1),
                );
                tri.extend(
                    bowed(
                        (width * 0.77, base_y + height * 0.01),
                        (width * 0.22, base_y),
                        b * 0.4,
                    )
                    .into_iter()
                    .skip(1),
                );
                paths.push(tri);
                paths.push(bowed(
                    (width * 0.11, base_y + clearance),
                    (width * 0.89, base_y + clearance - height * 0.015),
                    -b * 0.4,
                ));
                paths.push(bowed(
                    (width * 0.09, base_y + 2. * clearance),
                    (width * 0.92, base_y + 2. * clearance + height * hv * 0.3),
                    b * 0.4,
                ));
            }
            '⋖' | '⋗' => {
                let mut chev = bowed((width * 0.84, -height * 0.42), (width * 0.12, 0.), -b * 0.6);
                chev.extend(
                    bowed((width * 0.12, 0.), (width * 0.84, height * 0.42), b * 0.5)
                        .into_iter()
                        .skip(1),
                );
                paths.push(chev);
                let dot_r = (thickness * 0.22).clamp(0.35, 0.85);
                paths.push(vec![(width * 0.64 - dot_r, 0.), (width * 0.64 + dot_r, 0.)]);
                if c == '⋗' {
                    mirror_x(&mut paths, width);
                }
            }
            '≂' => {
                let amp = height * 0.11;
                let gap = (height * 0.40).max(thickness + amp + 2.0);
                paths.push(bowed(
                    (width * 0.10, -gap / 2.),
                    (width * 0.90, -gap / 2. - height * 0.015),
                    -b * 0.4,
                ));
                paths.push(tilde_wave(width, gap / 2., amp));
            }
            '≊' => {
                let amp = height * 0.09;
                let gap = (height * 0.32).max(thickness + amp + 2.0);
                paths.push(tilde_wave(width * 0.96, -gap, amp));
                let mut w2 = tilde_wave(width, 0., amp * 1.1);
                for (x, _) in &mut w2 {
                    *x += width * 0.02;
                }
                paths.push(w2);
                paths.push(bowed((width * 0.10, gap), (width * 0.90, gap), b * 0.4));
            }
            '≎' | '≏' => {
                let gap = (height * 0.24).max(thickness + 2.0);
                paths.push(winged_arch(width, -gap / 2., -height * 0.34));
                if c == '≎' {
                    paths.push(winged_arch(width, gap / 2., height * 0.34));
                } else {
                    paths.push(bowed(
                        (width * 0.10, gap / 2.),
                        (width * 0.90, gap / 2.),
                        b * 0.4,
                    ));
                }
            }
            '≆' | '≇' => {
                let amp = height * 0.09;
                let gap = (height * 0.32).max(thickness + amp + 2.0);
                paths.push(tilde_wave(width, -gap, amp));
                paths.push(bowed((width * 0.10, 0.), (width * 0.90, 0.), -b * 0.4));
                paths.push(bowed((width * 0.10, gap), (width * 0.90, gap), b * 0.4));
                if c == '≆' {
                    // Angled diagonal slash over the lower equality bars (more human than a vertical chop).
                    paths.push(bowed(
                        (width * 0.34, gap + height * 0.15),
                        (width * 0.66, -gap * 0.45),
                        -b * 0.4,
                    ));
                } else {
                    paths.push(bowed(
                        (width * 0.30, gap + height * 0.16),
                        (width * 0.70, -gap - height * 0.16),
                        -b * 0.5,
                    ));
                }
            }
            '⊕' | '⊖' | '⊗' | '⊘' => {
                let cx = width * 0.50;
                let rx = width * 0.44;
                let ry = width * 0.43;
                let tilt = -0.05;
                let seed =
                    self.seed ^ u64::from(c) ^ u64::from(variant.unwrap_or(0)).wrapping_mul(0x9e37);
                let lp = |a: f32| freehand_loop_point(cx, 0., rx, ry, tilt, seed, a);
                paths.push(freehand_loop(cx, 0., rx, ry, tilt, 0.14, seed, 36));
                match c {
                    '⊕' => {
                        paths.push(vec![lp(PI), (cx, 0.), lp(0.)]);
                        paths.push(vec![lp(-FRAC_PI_2), (cx, 0.), lp(FRAC_PI_2)]);
                    }
                    '⊖' => paths.push(vec![lp(PI), (cx, 0.), lp(0.)]),
                    '⊗' => {
                        paths.push(vec![lp(-3. * FRAC_PI_4), (cx, 0.), lp(FRAC_PI_4)]);
                        paths.push(vec![lp(3. * FRAC_PI_4), (cx, 0.), lp(-FRAC_PI_4)]);
                    }
                    '⊘' => paths.push(vec![lp(3. * FRAC_PI_4), (cx, 0.), lp(-FRAC_PI_4)]),
                    _ => unreachable!(),
                }
            }
            '⊞' | '⊟' | '⊠' | '⊡' => {
                // Two-stroke hand-drawn square (L + ┐) instead of a rigid 5-vertex CAD box.
                let cx = width * 0.50;
                let half = height * 0.42;
                let tl = (cx - half, -half + height * hv * 0.3);
                let bl = (cx - half, half);
                let br = (cx + half, half - height * hv * 0.2);
                let tr = (cx + half + height * 0.015, -half);
                let mut lb = bowed(tl, bl, -b * 0.6);
                lb.extend(bowed(bl, br, b * 0.6).into_iter().skip(1));
                let mut trp = bowed(tl, tr, -b * 0.5);
                trp.extend(bowed(tr, br, b * 0.6).into_iter().skip(1));
                paths.push(lb);
                paths.push(trp);
                match c {
                    '⊞' => {
                        paths.push(bowed((cx - half, 0.), (cx + half, 0.), -b * 0.4));
                        paths.push(bowed((cx, -half), (cx, half), b * 0.4));
                    }
                    '⊟' => paths.push(bowed((cx - half, 0.), (cx + half, 0.), -b * 0.4)),
                    '⊠' => {
                        paths.push(bowed(tl, br, -b * 0.4));
                        paths.push(bowed(bl, tr, b * 0.4));
                    }
                    '⊡' => {
                        let d = (thickness * 0.28).max(0.40);
                        paths.push(vec![(cx - d, d * 0.25), (cx + d, -d * 0.25)]);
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
        let gesture = variant.map(|hand| PenGesture {
            hand,
            ..Default::default()
        });
        pen.definition_symbol(book.primary(), c, size, gesture)
            .unwrap()
            .expect("should produce handwritten definition/operator glyph")
    }

    #[test]
    fn renders_unified_math_pen_definitions_across_fonts_and_modes() {
        let wenkai = book("霞鹜文楷");
        let pen_wk = MathPen::sample(wenkai.primary());
        for c in ALL {
            assert!(
                pen_wk
                    .definition_symbol(wenkai.primary(), c, 40., None)
                    .unwrap()
                    .is_some_and(|g| g.ink),
                "霞鹜文楷 Neat should draw unified MathPen {c}"
            );
            assert!(
                pen_wk
                    .definition_symbol(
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
        let manhei = book("霞鹜漫黑");
        let pen_mh = MathPen::sample(manhei.primary());
        assert!(
            pen_mh
                .definition_symbol(manhei.primary(), '≜', 40., None)
                .unwrap()
                .is_some_and(|g| g.ink)
        );
        let youzai = book("悠哉手写体");
        let pen_yz = MathPen::sample(youzai.primary());
        for c in ALL {
            assert!(
                pen_yz
                    .definition_symbol(youzai.primary(), c, 40., None)
                    .unwrap()
                    .is_some_and(|g| g.ink),
                "悠哉手写体 Neat should draw unified MathPen {c}"
            );
            let loose = pen_yz
                .definition_symbol(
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
    fn glyphs_dispatch_respects_written_fine30_flag() {
        let book = book("霞鹜文楷");
        let p = Parameters {
            math_writing_style: MathWritingStyle::Neat,
            seed: 11,
            ..Parameters::default()
        };
        let mut enabled = Glyphs::with_parameters(&book, &p).unwrap();
        let mut disabled = Glyphs::with_parameters(&book, &p).unwrap();
        disabled.written_fine30 = false;
        for c in ['≔', '≕', '⋖', '≆', '⊟', '⊡'] {
            let a = enabled.unit(&[crate::text::Node::Char(c)], 40., 0).unwrap();
            let b = disabled
                .unit(&[crate::text::Node::Char(c)], 40., 0)
                .unwrap();
            assert_ne!(a.mask, b.mask, "{c} should toggle with written_fine30");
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
                    let gesture = variant.map(|hand| PenGesture {
                        hand,
                        ..Default::default()
                    });
                    let g = pen
                        .definition_symbol(font_book.primary(), c, size, gesture)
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
