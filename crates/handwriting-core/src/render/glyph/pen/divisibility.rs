//! Handwritten divisibility, non-parallel, paired inequality, dot/crowned equality, excess, and independence glyphs.
use super::{Glyph, MathPen, is_li_guofu};
use crate::{Result, fonts::visible_glyph};
use fontdue::Font;
use std::f32::consts::{FRAC_PI_2, TAU};

fn mirror_x(paths: &mut [Vec<(f32, f32)>], width: f32) {
    for (x, _) in paths.iter_mut().flatten() {
        *x = width - *x;
    }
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

fn circle_ring(cx: f32, cy: f32, r: f32) -> Vec<(f32, f32)> {
    const STEPS: usize = 32;
    let mut pts = Vec::with_capacity(STEPS + 1);
    for i in 0..STEPS {
        let a = i as f32 * TAU / STEPS as f32;
        pts.push((cx + r * a.cos(), cy + r * a.sin()));
    }
    pts.push(pts[0]);
    pts
}

impl MathPen {
    pub(in crate::render::glyph) fn divisibility_symbol(
        &self,
        font: &Font,
        c: char,
        size: f32,
        variant: Option<u8>,
    ) -> Result<Option<Glyph>> {
        if !matches!(
            c,
            '≰' | '≱'
                | '∤'
                | '∦'
                | '≶'
                | '≷'
                | '⋚'
                | '⋛'
                | '≑'
                | '≒'
                | '≓'
                | '≗'
                | '≘'
                | '≙'
                | '≚'
                | '≛'
                | '∹'
                | '⫫'
        ) {
            return Ok(None);
        }
        if variant.is_none() && !is_li_guofu(font) && visible_glyph(font, c) {
            return Ok(None);
        }

        let thickness = self.thickness(size);
        let base_h = (self.height * size).max(((thickness + 1.8) / 0.28).min(size));
        let base_w = (size * (self.height + 0.18)).max(base_h * 0.94);
        let width;
        let mut paths = Vec::new();

        match c {
            '≰' | '≱' => {
                let height = (self.height * size * 1.12).max(((thickness + 1.8) / 0.22).min(size));
                width = (base_w * 0.82).max(height * 0.88);
                let bar_gap = (height * 0.22).max(thickness + 1.8);
                let chev_h = height * 0.56;
                let stack_h = chev_h + bar_gap;
                let top = -stack_h * 0.5;
                let chev_mid = top + chev_h * 0.5;
                let chev_bot = top + chev_h;
                let bar_y = stack_h * 0.5;
                paths.push(vec![
                    (width * 0.84, top),
                    (width * 0.14, chev_mid),
                    (width * 0.82, chev_bot),
                ]);
                paths.push(vec![(width * 0.14, bar_y), (width * 0.84, bar_y)]);
                if c == '≱' {
                    mirror_x(&mut paths, width);
                }
                paths.push(vec![
                    (width * 0.28, bar_y + height * 0.14),
                    (width * 0.72, top - height * 0.14),
                ]);
            }
            '∤' => {
                let height = (self.height * 1.24).min(self.cap * 0.98) * size;
                width = (base_w * 0.72).max(thickness * 4.0 + 4.0);
                paths.push(vec![
                    (width * 0.50, -height * 0.48),
                    (width * 0.50, height * 0.48),
                ]);
                paths.push(vec![
                    (width * 0.16, height * 0.22),
                    (width * 0.84, -height * 0.22),
                ]);
            }
            '∦' => {
                let height = (self.height * 1.24).min(self.cap * 0.98) * size;
                let bar_sep = (base_w * 0.28).max(thickness * 1.9 + 2.2);
                let overhang = (base_w * 0.22).max(thickness * 1.4 + 1.8);
                let pad = (base_w * 0.08).max(1.0);
                width = (2. * pad + bar_sep + 2. * overhang).max(base_w * 0.86);
                let cx = width * 0.50;
                let x1 = cx - bar_sep * 0.5;
                let x2 = cx + bar_sep * 0.5;
                paths.push(vec![(x1, -height * 0.48), (x1, height * 0.48)]);
                paths.push(vec![(x2, -height * 0.48), (x2, height * 0.48)]);
                paths.push(vec![
                    (x1 - overhang, height * 0.22),
                    (x2 + overhang, -height * 0.22),
                ]);
            }
            '≶' | '≷' => {
                let mid_gap = (self.height * size * 0.18).max(thickness + 1.6);
                let chev_h = (self.height * size * 0.44).max(thickness * 1.8 + 2.2);
                width = (base_w * 0.84).max(chev_h * 1.5);
                paths.push(vec![
                    (width * 0.86, -mid_gap * 0.5 - chev_h),
                    (width * 0.14, -mid_gap * 0.5 - chev_h * 0.5),
                    (width * 0.86, -mid_gap * 0.5),
                ]);
                paths.push(vec![
                    (width * 0.14, mid_gap * 0.5),
                    (width * 0.86, mid_gap * 0.5 + chev_h * 0.5),
                    (width * 0.14, mid_gap * 0.5 + chev_h),
                ]);
                if c == '≷' {
                    mirror_x(&mut paths, width);
                }
            }
            '⋚' | '⋛' => {
                let gap = (self.height * size * 0.16).max(thickness + 1.6);
                let chev_h = (self.height * size * 0.42).max(thickness * 1.8 + 2.2);
                width = (base_w * 0.84).max(chev_h * 1.5);
                paths.push(vec![
                    (width * 0.86, -gap - chev_h),
                    (width * 0.14, -gap - chev_h * 0.5),
                    (width * 0.86, -gap),
                ]);
                paths.push(vec![(width * 0.14, 0.), (width * 0.86, 0.)]);
                paths.push(vec![
                    (width * 0.14, gap),
                    (width * 0.86, gap + chev_h * 0.5),
                    (width * 0.14, gap + chev_h),
                ]);
                if c == '⋛' {
                    mirror_x(&mut paths, width);
                }
            }
            '≑' | '≒' | '≓' => {
                let height = base_h;
                width = (base_w * 0.84).max(height * 0.92);
                let dot_r = (thickness * 0.24).clamp(0.40, 0.95);
                let eq_gap = (height * 0.32).max(thickness + 1.8);
                let dot_y = eq_gap * 0.5 + (height * 0.26).max(thickness + dot_r + 1.7);
                paths.push(vec![
                    (width * 0.10, -eq_gap * 0.5),
                    (width * 0.90, -eq_gap * 0.5),
                ]);
                paths.push(vec![
                    (width * 0.10, eq_gap * 0.5),
                    (width * 0.90, eq_gap * 0.5),
                ]);
                let (top_x, bot_x) = match c {
                    '≑' => (width * 0.50, width * 0.50),
                    '≒' => (width * 0.24, width * 0.76),
                    '≓' => (width * 0.76, width * 0.24),
                    _ => unreachable!(),
                };
                paths.push(vec![(top_x, -dot_y - dot_r), (top_x, -dot_y + dot_r)]);
                paths.push(vec![(bot_x, dot_y - dot_r), (bot_x, dot_y + dot_r)]);
            }
            '≗' | '≘' | '≙' | '≚' | '≛' => {
                let height = (self.height * size * 1.14).max(((thickness + 2.0) / 0.24).min(size));
                width = (base_w * 0.84).max(height * 0.90);
                let eq_gap = (height * 0.26).max(thickness + 1.8);
                let clear = (height * 0.22).max(thickness + 1.6);
                let bar1_y = height * 0.10;
                let bar2_y = bar1_y + eq_gap;
                paths.push(vec![(width * 0.10, bar1_y), (width * 0.90, bar1_y)]);
                paths.push(vec![(width * 0.10, bar2_y), (width * 0.90, bar2_y)]);
                match c {
                    '≗' => {
                        let ring_r = (height * 0.21).max(thickness * 0.72 + 1.35);
                        paths.push(circle_ring(width * 0.50, bar1_y - clear - ring_r, ring_r));
                    }
                    '≘' => {
                        let arc_bot = bar1_y - clear;
                        let arc_h = (height * 0.24).max(thickness + 1.6);
                        paths.push(quad_curve(
                            (width * 0.18, arc_bot),
                            (width * 0.50, arc_bot - arc_h * 2.0),
                            (width * 0.82, arc_bot),
                            14,
                        ));
                    }
                    '≙' => {
                        let hat_bot = bar1_y - clear;
                        let hat_h = (height * 0.30).max(thickness * 1.4 + 1.8);
                        paths.push(vec![
                            (width * 0.20, hat_bot),
                            (width * 0.50, hat_bot - hat_h),
                            (width * 0.80, hat_bot),
                        ]);
                    }
                    '≚' => {
                        let vee_bot = bar1_y - clear;
                        let vee_top = vee_bot - (height * 0.30).max(thickness * 1.4 + 1.8);
                        paths.push(vec![
                            (width * 0.20, vee_top),
                            (width * 0.50, vee_bot),
                            (width * 0.80, vee_top),
                        ]);
                    }
                    '≛' => {
                        let star_r = (height * 0.23).max(thickness * 1.15 + 1.4);
                        let star_cy = bar1_y - clear - star_r * 0.82;
                        let cx = width * 0.50;
                        for k in 0..5 {
                            let a = -FRAC_PI_2 + k as f32 * TAU / 5.;
                            paths.push(vec![
                                (cx, star_cy),
                                (cx + star_r * a.cos(), star_cy + star_r * a.sin()),
                            ]);
                        }
                    }
                    _ => unreachable!(),
                }
            }
            '∹' => {
                let height = base_h;
                width = (size * (self.height + 0.24)).max(thickness * 5.0 + 4.0);
                let dot_r = (thickness * 0.22).clamp(0.35, 0.85);
                let dot_gap = (height * 0.38).max(thickness + 2. * dot_r + 2.0);
                let x_start = width * 0.06;
                let x_dot = width * 0.88;
                let x_bar_end =
                    (width * 0.60).min(x_dot - thickness - dot_gap * self.slant.abs() - 2.4);
                paths.push(vec![(x_start, 0.), (x_bar_end, 0.)]);
                paths.push(vec![
                    (x_dot, -dot_gap * 0.5 - dot_r),
                    (x_dot, -dot_gap * 0.5 + dot_r),
                ]);
                paths.push(vec![
                    (x_dot, dot_gap * 0.5 - dot_r),
                    (x_dot, dot_gap * 0.5 + dot_r),
                ]);
            }
            '⫫' => {
                let height = (self.height * 1.20).min(self.cap * 0.96) * size;
                let stem_sep = (base_w * 0.28).max(thickness * 1.9 + 2.0);
                width = (base_w * 0.88).max(stem_sep + thickness * 3.0 + 4.0);
                let cx = width * 0.50;
                let x1 = cx - stem_sep * 0.5;
                let x2 = cx + stem_sep * 0.5;
                let top = -height * 0.48;
                let bot = height * 0.46;
                paths.push(vec![(x1, top), (x1, bot)]);
                paths.push(vec![(x2, top), (x2, bot)]);
                paths.push(vec![(width * 0.08, bot), (width * 0.92, bot)]);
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

    const ALL: [char; 18] = [
        '≰', '≱', '∤', '∦', '≶', '≷', '⋚', '⋛', '≑', '≒', '≓', '≗', '≘', '≙', '≚', '≛', '∹', '⫫',
    ];

    fn ink_pixels(g: &Glyph) -> usize {
        g.mask.iter().filter(|&&v| v > 80).count()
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

    fn vertical_segments(g: &Glyph, x: u32) -> usize {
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
    }

    fn top_centroid_x(g: &Glyph) -> f32 {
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
    }

    #[test]
    fn preserves_native_glyphs_and_fills_missing_fonts() {
        let yz = book("悠哉手写体");
        let yz_pen = MathPen::sample(yz.primary());
        for c in ALL {
            let neat = yz_pen
                .divisibility_symbol(yz.primary(), c, 36., None)
                .unwrap();
            if c == '⫫' {
                assert!(neat.is_some(), "悠哉手写体 lacks ⫫ and must synthesize it");
            } else {
                assert!(neat.is_none(), "悠哉手写体 native {c} should be preserved");
            }
            assert!(
                yz_pen
                    .divisibility_symbol(yz.primary(), c, 36., Some(0))
                    .unwrap()
                    .is_some(),
                "loose {c} should synthesize on 悠哉手写体"
            );
        }

        let wk = book("霞鹜文楷");
        let wk_pen = MathPen::sample(wk.primary());
        let wk_native = ['∤', '∦', '≶', '≷', '⋚', '⋛', '≑', '≒', '≓'];
        for c in ALL {
            let neat = wk_pen
                .divisibility_symbol(wk.primary(), c, 36., None)
                .unwrap();
            if wk_native.contains(&c) {
                assert!(neat.is_none(), "霞鹜文楷 native {c} should be preserved");
            } else {
                assert!(neat.is_some(), "霞鹜文楷 missing {c} should synthesize");
            }
        }

        let mh = book("霞鹜漫黑");
        let mh_pen = MathPen::sample(mh.primary());
        let mh_native = ['∤', '∦', '≒', '≓'];
        for c in ALL {
            let neat = mh_pen
                .divisibility_symbol(mh.primary(), c, 36., None)
                .unwrap();
            if mh_native.contains(&c) {
                assert!(neat.is_none(), "霞鹜漫黑 native {c} should be preserved");
            } else {
                assert!(neat.is_some(), "霞鹜漫黑 missing {c} should synthesize");
            }
        }

        for font_name in ["云烟体", "李国夫手写体"] {
            let fb = book(font_name);
            let fpen = MathPen::sample(fb.primary());
            for c in ALL {
                let g = fpen
                    .divisibility_symbol(fb.primary(), c, 36., None)
                    .unwrap()
                    .unwrap_or_else(|| panic!("{font_name} must synthesize {c}"));
                assert!(g.ink && ink_pixels(&g) > 0, "{font_name} {c} must draw ink");
                let h0 = fpen
                    .divisibility_symbol(fb.primary(), c, 36., Some(0))
                    .unwrap()
                    .unwrap();
                let h1 = fpen
                    .divisibility_symbol(fb.primary(), c, 36., Some(1))
                    .unwrap()
                    .unwrap();
                assert_ne!(
                    h0.mask, h1.mask,
                    "{font_name} {c} loose variants must differ"
                );
            }
        }
    }

    #[test]
    fn preserves_advance_bar_counts_ring_cavity_and_mirroring() {
        let yy = book("云烟体");
        let pen = MathPen::sample(yy.primary());
        for size in [16., 24., 48.] {
            for c in ALL {
                let g = pen
                    .divisibility_symbol(yy.primary(), c, size, None)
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

        let horizontal_bands = |g: &Glyph| {
            let mut count = 0;
            let mut inside = false;
            for y in 0..g.mask.height() {
                let has_ink = (0..g.mask.width()).any(|x| g.mask[(x, y)][0] > 80);
                if has_ink && !inside {
                    count += 1;
                }
                inside = has_ink;
            }
            count
        };

        for font_name in ["云烟体", "李国夫手写体", "华阳手写体", "霞鹜漫黑"] {
            let fb = book(font_name);
            let fpen = MathPen::sample(fb.primary());
            for size in [24., 48.] {
                let g = |c| {
                    fpen.divisibility_symbol(fb.primary(), c, size, None)
                        .unwrap()
                        .unwrap()
                };
                if font_name != "霞鹜漫黑" {
                    let nmid = g('∤');
                    assert_eq!(
                        horizontal_segments(&nmid, nmid.mask.height() / 6),
                        1,
                        "{font_name} ∤ {size}"
                    );
                    let npar = g('∦');
                    assert_eq!(
                        horizontal_segments(&npar, npar.mask.height() / 6),
                        2,
                        "{font_name} ∦ {size}"
                    );
                }
                let indep = g('⫫');
                assert_eq!(
                    horizontal_segments(&indep, indep.mask.height() / 6),
                    2,
                    "{font_name} ⫫ {size}"
                );
                let circeq = g('≗');
                assert_eq!(
                    vertical_segments(&circeq, circeq.mask.width() / 2),
                    4,
                    "{font_name} ≗ {size} should keep hollow ring cavity above two bars"
                );
                for c in ['≑', '≒', '≓'] {
                    if font_name == "霞鹜漫黑" && c != '≑' {
                        continue;
                    }
                    assert_eq!(
                        horizontal_bands(&g(c)),
                        4,
                        "{font_name} {c} {size} should separate top dot, two bars, and bottom dot"
                    );
                }
                let excess = g('∹');
                let ew = excess.mask.width();
                assert!(
                    (0..ew / 3).any(|x| vertical_segments(&excess, x) == 1),
                    "{font_name} ∹ {size} left minus bar"
                );
                assert!(
                    (ew * 2 / 3..ew).any(|x| vertical_segments(&excess, x) == 2),
                    "{font_name} ∹ {size} right colon dots"
                );
                let crowns = [g('≘'), g('≙'), g('≚'), g('≛')];
                for (ch, glyph) in ['≘', '≙', '≚', '≛'].into_iter().zip(&crowns) {
                    assert_eq!(
                        horizontal_bands(glyph),
                        3,
                        "{font_name} {ch} {size} should separate crown and two equal bars"
                    );
                }
                for i in 0..crowns.len() {
                    for j in i + 1..crowns.len() {
                        assert_ne!(
                            crowns[i].mask, crowns[j].mask,
                            "{font_name} crowns {i}/{j} {size}"
                        );
                    }
                }
            }
        }

        let g48 = |c| {
            pen.divisibility_symbol(yy.primary(), c, 48., None)
                .unwrap()
                .unwrap()
        };
        assert!(ink_pixels(&g48('⋚')) > ink_pixels(&g48('≶')));
        assert!(ink_pixels(&g48('⋛')) > ink_pixels(&g48('≷')));
        for (l, r) in [('≶', '≷'), ('⋚', '⋛'), ('≰', '≱'), ('≒', '≓')] {
            let a = g48(l);
            let b = g48(r);
            assert_ne!(a.mask, b.mask, "{l} and {r} must differ");
            if matches!(l, '≒' | '≶' | '⋚') {
                assert!(
                    top_centroid_x(&a) + 0.04 < top_centroid_x(&b),
                    "{l} ({:.3}) upper third should sit heavier left than {r} ({:.3})",
                    top_centroid_x(&a),
                    top_centroid_x(&b)
                );
            } else {
                assert!(
                    top_centroid_x(&a) > top_centroid_x(&b) + 0.08,
                    "{l} ({:.3}) upper third should sit heavier right than {r} ({:.3})",
                    top_centroid_x(&a),
                    top_centroid_x(&b)
                );
            }
        }
    }

    #[test]
    fn glyphs_dispatch_respects_written_divisibility_flag() {
        let fb = book("云烟体");
        let p = Parameters {
            math_writing_style: MathWritingStyle::Neat,
            seed: 7,
            ..Parameters::default()
        };
        let mut enabled = Glyphs::with_parameters(&fb, &p).unwrap();
        let mut disabled = Glyphs::with_parameters(&fb, &p).unwrap();
        disabled.written_divisibility = false;
        for c in ALL {
            let a = enabled.unit(&[crate::text::Node::Char(c)], 40., 0).unwrap();
            let b = disabled
                .unit(&[crate::text::Node::Char(c)], 40., 0)
                .unwrap();
            assert_ne!(
                a.mask, b.mask,
                "{c} should toggle with written_divisibility"
            );
        }
    }
}
