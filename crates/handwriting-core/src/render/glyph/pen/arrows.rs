//! Handwritten morphism, embedding, harpoon, restriction, parallel, and paired opposite arrows.
use super::{Glyph, MathPen, is_li_guofu, quadratic_stroke};
use crate::{Result, fonts::visible_glyph};
use fontdue::Font;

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

impl MathPen {
    pub(in crate::render::glyph) fn arrow_symbol(
        &self,
        font: &Font,
        c: char,
        size: f32,
        variant: Option<u8>,
    ) -> Result<Option<Glyph>> {
        if !matches!(
            c,
            '↦' | '↪'
                | '↩'
                | '↠'
                | '↞'
                | '↣'
                | '↢'
                | '⇀'
                | '⇁'
                | '↼'
                | '↽'
                | '↾'
                | '↿'
                | '⇉'
                | '⇇'
                | '⇄'
                | '⇆'
        ) {
            return Ok(None);
        }
        if variant.is_none() && !is_li_guofu(font) && visible_glyph(font, c) {
            return Ok(None);
        }

        let thickness = self.thickness(size);
        let stacked = matches!(c, '⇉' | '⇇' | '⇄' | '⇆');
        let height = if stacked {
            (self.height * size * 1.15).max(((thickness + 1.8) / 0.20).min(size))
        } else {
            self.height * size
        };
        let width = match c {
            '↾' | '↿' => height * 0.56,
            '↠' | '↞' => (height * 1.15).max(((thickness + 1.8) / 0.14).min(size * 1.40)),
            _ => height * 1.15,
        };
        let mut paths = Vec::new();
        match c {
            '↦' => {
                paths.push(scale_path(&[(10., -24.), (10., 24.)], width, height));
                paths.push(scale_path(&[(10., 0.), (88., 0.)], width, height));
                paths.push(scale_path(
                    &[(66., -24.), (88., 0.), (66., 24.)],
                    width,
                    height,
                ));
            }
            '↪' | '↩' => {
                let hook =
                    quadratic_stroke(&[(28, -30), (6, -30), (6, -15), (6, 0), (28, 0)], 100.);
                paths.push(scale_path(&hook, width, height));
                paths.push(scale_path(&[(28., 0.), (88., 0.)], width, height));
                paths.push(scale_path(
                    &[(66., -24.), (88., 0.), (66., 24.)],
                    width,
                    height,
                ));
                if c == '↩' {
                    mirror_x(&mut paths, width);
                }
            }
            '↠' | '↞' => {
                paths.push(scale_path(&[(8., 0.), (90., 0.)], width, height));
                paths.push(scale_path(
                    &[(48., -24.), (70., 0.), (48., 24.)],
                    width,
                    height,
                ));
                paths.push(scale_path(
                    &[(68., -24.), (90., 0.), (68., 24.)],
                    width,
                    height,
                ));
                if c == '↞' {
                    mirror_x(&mut paths, width);
                }
            }
            '↣' | '↢' => {
                paths.push(scale_path(
                    &[(6., -22.), (26., 0.), (6., 22.)],
                    width,
                    height,
                ));
                paths.push(scale_path(&[(26., 0.), (90., 0.)], width, height));
                paths.push(scale_path(
                    &[(68., -24.), (90., 0.), (68., 24.)],
                    width,
                    height,
                ));
                if c == '↢' {
                    mirror_x(&mut paths, width);
                }
            }
            '⇀' | '⇁' | '↼' | '↽' => {
                paths.push(scale_path(&[(10., 0.), (88., 0.)], width, height));
                if matches!(c, '⇀' | '↼') {
                    paths.push(scale_path(&[(66., -24.), (88., 0.)], width, height));
                } else {
                    paths.push(scale_path(&[(66., 24.), (88., 0.)], width, height));
                }
                if matches!(c, '↼' | '↽') {
                    mirror_x(&mut paths, width);
                }
            }
            '↾' | '↿' => {
                paths.push(scale_path(&[(50., 48.), (50., -48.)], width, height));
                if c == '↾' {
                    paths.push(scale_path(&[(50., -48.), (84., -22.)], width, height));
                } else {
                    paths.push(scale_path(&[(50., -48.), (16., -22.)], width, height));
                }
            }
            '⇉' | '⇇' | '⇄' | '⇆' => {
                let head_h = height * 0.14;
                // Keep a clean white gap between upper and lower arrowhead inner wings.
                let gap = (height * 0.48).max(2. * head_h + thickness + 1.4);
                let right_arrow = |y: f32| {
                    [
                        vec![(width * 0.10, y), (width * 0.90, y)],
                        vec![
                            (width * 0.72, y - head_h),
                            (width * 0.90, y),
                            (width * 0.72, y + head_h),
                        ],
                    ]
                };
                let left_arrow = |y: f32| {
                    [
                        vec![(width * 0.10, y), (width * 0.90, y)],
                        vec![
                            (width * 0.28, y - head_h),
                            (width * 0.10, y),
                            (width * 0.28, y + head_h),
                        ],
                    ]
                };
                let (top_right, bot_right) = match c {
                    '⇉' => (true, true),
                    '⇇' => (false, false),
                    '⇄' => (true, false),
                    '⇆' => (false, true),
                    _ => unreachable!(),
                };
                paths.extend(if top_right {
                    right_arrow(-gap / 2.)
                } else {
                    left_arrow(-gap / 2.)
                });
                paths.extend(if bot_right {
                    right_arrow(gap / 2.)
                } else {
                    left_arrow(gap / 2.)
                });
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

    const ALL: [char; 17] = [
        '↦', '↪', '↩', '↠', '↞', '↣', '↢', '⇀', '⇁', '↼', '↽', '↾', '↿', '⇉', '⇇', '⇄', '⇆',
    ];

    fn ink_pixels(g: &Glyph) -> usize {
        g.mask.pixels().filter(|p| p[0] > 100).count()
    }

    fn half_ink_x(g: &Glyph) -> (usize, usize) {
        let mid = g.mask.width() / 2;
        let mut left = 0;
        let mut right = 0;
        for (x, _, p) in g.mask.enumerate_pixels() {
            if p[0] > 100 {
                if x < mid {
                    left += 1;
                } else if x >= g.mask.width() - mid {
                    right += 1;
                }
            }
        }
        (left, right)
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
        pen.arrow_symbol(book.primary(), c, size, variant)
            .unwrap()
            .expect("should produce handwritten arrow glyph")
    }

    #[test]
    fn renders_missing_and_loose_arrows_while_preserving_native_neat_faces() {
        let wenkai = book("霞鹜文楷");
        let pen_wk = MathPen::sample(wenkai.primary());
        // 霞鹜文楷.ttf natively includes only ⇄ and ⇆ among these 17 arrows.
        for c in ['⇄', '⇆'] {
            assert!(
                pen_wk
                    .arrow_symbol(wenkai.primary(), c, 40., None)
                    .unwrap()
                    .is_none(),
                "霞鹜文楷 should keep native Neat {c}"
            );
            assert!(
                pen_wk
                    .arrow_symbol(wenkai.primary(), c, 40., Some(0))
                    .unwrap()
                    .is_some(),
                "霞鹜文楷 Loose should draw {c}"
            );
        }
        for c in ALL.into_iter().filter(|c| !matches!(c, '⇄' | '⇆')) {
            assert!(
                pen_wk
                    .arrow_symbol(wenkai.primary(), c, 40., None)
                    .unwrap()
                    .is_some(),
                "霞鹜文楷 Neat should supply fallback for missing {c}"
            );
        }
        let youzai = book("悠哉手写体");
        let pen_yz = MathPen::sample(youzai.primary());
        for c in ALL {
            assert!(
                pen_yz
                    .arrow_symbol(youzai.primary(), c, 40., None)
                    .unwrap()
                    .is_none(),
                "悠哉手写体 should keep native Neat {c}"
            );
            let loose = pen_yz
                .arrow_symbol(youzai.primary(), c, 40., Some(2))
                .unwrap()
                .unwrap();
            assert!(loose.ink && ink_pixels(&loose) > 25, "loose {c}");
        }
        let liguofu = book("李国夫手写体");
        let pen_lg = MathPen::sample(liguofu.primary());
        for c in ALL {
            let g = pen_lg
                .arrow_symbol(liguofu.primary(), c, 40., None)
                .unwrap()
                .unwrap();
            assert!(g.ink && ink_pixels(&g) > 25, "李国夫手写体 {c}");
            assert!(g.advance > 8., "advance {c}");
            let dyn_g = render_pen("李国夫手写体", c, 40., None, true);
            assert!(dyn_g.ink && ink_pixels(&dyn_g) > 25, "dynamics {c}");
            let small = pen_lg
                .arrow_symbol(liguofu.primary(), c, 16., None)
                .unwrap()
                .unwrap();
            assert!(small.ink && ink_pixels(&small) > 8, "16px {c}");
        }
    }

    #[test]
    fn preserves_head_barb_and_parallel_orientation() {
        for (right_sym, left_sym) in [('↠', '↞'), ('⇀', '↼'), ('⇁', '↽'), ('⇉', '⇇')]
        {
            let (rl, rr) = half_ink_x(&render_pen("李国夫手写体", right_sym, 48., None, false));
            let (ll, lr) = half_ink_x(&render_pen("李国夫手写体", left_sym, 48., None, false));
            assert!(
                rr > rl,
                "{right_sym} should have more right ink: {rl} vs {rr}"
            );
            assert!(
                ll > lr,
                "{left_sym} should have more left ink: {ll} vs {lr}"
            );
        }
        for (up_sym, down_sym) in [('⇀', '⇁'), ('↼', '↽')] {
            let up = render_pen("李国夫手写体", up_sym, 48., None, false);
            let down = render_pen("李国夫手写体", down_sym, 48., None, false);
            assert!(
                up.top < down.top,
                "{up_sym} top={} should be higher than {down_sym} top={}",
                up.top,
                down.top
            );
            assert!(
                up.bottom() < down.bottom(),
                "{up_sym} bottom={} should be higher than {down_sym} bottom={}",
                up.bottom(),
                down.bottom()
            );
        }
        // Vertical restriction harpoons ↾ / ↿ point upward with right / left barb.
        let r_harp = render_pen("李国夫手写体", '↾', 48., None, false);
        let l_harp = render_pen("李国夫手写体", '↿', 48., None, false);
        assert!(
            r_harp.left > l_harp.left && r_harp.right() > l_harp.right(),
            "↾ ({}..{}) should sit right of ↿ ({}..{})",
            r_harp.left,
            r_harp.right(),
            l_harp.left,
            l_harp.right()
        );
        for (c, g) in [('↾', &r_harp), ('↿', &l_harp)] {
            assert!(
                g.mask.height() > g.mask.width(),
                "{c} should be taller than wide"
            );
            let mid = g.mask.height() / 2;
            let top = g
                .mask
                .enumerate_pixels()
                .filter(|(_, y, p)| *y < mid && p[0] > 100)
                .count();
            let bottom = g
                .mask
                .enumerate_pixels()
                .filter(|(_, y, p)| *y >= g.mask.height() - mid && p[0] > 100)
                .count();
            assert!(
                top > bottom,
                "{c} barb should sit at upper tip: top={top} vs bottom={bottom}"
            );
        }
        // ⇄ top arrow points right, bottom left; ⇆ is the vertical mirror.
        let rla = render_pen("李国夫手写体", '⇄', 48., None, false);
        let lra = render_pen("李国夫手写体", '⇆', 48., None, false);
        let top_right_ink = |g: &Glyph| {
            let (hw, hh) = (g.mask.width() / 2, g.mask.height() / 2);
            g.mask
                .enumerate_pixels()
                .filter(|(x, y, p)| *x >= hw && *y < hh && p[0] > 100)
                .count()
        };
        assert!(top_right_ink(&rla) > top_right_ink(&lra));
        // Stacked arrows preserve a clean horizontal blank row separating upper and lower wings.
        for size in [24., 48.] {
            for c in ['⇉', '⇇', '⇄', '⇆'] {
                let g = render_pen("李国夫手写体", c, size, None, false);
                let (w, h) = g.mask.dimensions();
                let band = (h / 3)..=(h * 2 / 3);
                let has_blank_row = band
                    .into_iter()
                    .any(|y| (0..w).all(|x| g.mask[(x, y)][0] < 64));
                assert!(
                    has_blank_row,
                    "{c} at {size}px must keep a blank horizontal gap between parallel arrows"
                );
            }
        }
        // ↠ / ↞ keep two separated arrowheads across an upper barb scanline.
        for c in ['↠', '↞'] {
            let g = render_pen("李国夫手写体", c, 48., None, false);
            let y = g.mask.height() / 4;
            let mut spans = 0usize;
            let mut in_ink = false;
            for x in 0..g.mask.width() {
                let on = g.mask[(x, y)][0] > 100;
                if on && !in_ink {
                    spans += 1;
                }
                in_ink = on;
            }
            assert!(
                spans >= 2,
                "{c} should show two separated arrowheads at y={y}, got {spans} spans"
            );
        }
        // ↦ has its vertical bar on the left; ↪ / ↩ have their hook above the shaft on left / right.
        let mapsto = render_pen("李国夫手写体", '↦', 48., None, false);
        let col_ink = |g: &Glyph, x0: u32, x1: u32| {
            g.mask
                .enumerate_pixels()
                .filter(|(x, _, p)| *x >= x0 && *x < x1 && p[0] > 100)
                .count()
        };
        assert!(
            col_ink(&mapsto, 0, mapsto.mask.width() / 5)
                > col_ink(
                    &mapsto,
                    mapsto.mask.width() * 2 / 5,
                    mapsto.mask.width() * 3 / 5
                )
        );
        let hook_r = render_pen("李国夫手写体", '↪', 48., None, false);
        let hook_l = render_pen("李国夫手写体", '↩', 48., None, false);
        let top_half_left_ratio = |g: &Glyph| {
            let (w, h) = g.mask.dimensions();
            let left = g
                .mask
                .enumerate_pixels()
                .filter(|(x, y, p)| *y < h / 2 && *x < w / 2 && p[0] > 100)
                .count();
            let right = g
                .mask
                .enumerate_pixels()
                .filter(|(x, y, p)| *y < h / 2 && *x >= w / 2 && p[0] > 100)
                .count();
            (left, right)
        };
        let (hr_l, hr_r) = top_half_left_ratio(&hook_r);
        let (hl_l, hl_r) = top_half_left_ratio(&hook_l);
        assert!(
            hr_l > hr_r && hl_r > hl_l,
            "↪ ({hr_l} vs {hr_r}) and ↩ ({hl_l} vs {hl_r}) hook sides"
        );
        // ↣ opens leftward at its tail (2 spans near left edge), while ↢ tapers to 1 apex span.
        let col_spans = |g: &Glyph, x: u32| {
            let mut spans = 0usize;
            let mut in_ink = false;
            for y in 0..g.mask.height() {
                let on = g.mask[(x, y)][0] > 100;
                if on && !in_ink {
                    spans += 1;
                }
                in_ink = on;
            }
            spans
        };
        let tail_r = render_pen("李国夫手写体", '↣', 48., None, false);
        let tail_l = render_pen("李国夫手写体", '↢', 48., None, false);
        assert_eq!(
            col_spans(&tail_r, 2),
            2,
            "↣ left edge should show open V-tail"
        );
        assert_eq!(
            col_spans(&tail_l, 2),
            1,
            "↢ left edge should show pointed head"
        );
        assert_eq!(
            col_spans(&tail_r, tail_r.mask.width() - 3),
            1,
            "↣ right edge should show pointed head"
        );
        assert_eq!(
            col_spans(&tail_l, tail_l.mask.width() - 3),
            2,
            "↢ right edge should show open V-tail"
        );
    }

    #[test]
    fn glyphs_dispatch_respects_written_arrows_flag() {
        let book = book("霞鹜文楷");
        let p = Parameters {
            math_writing_style: MathWritingStyle::Neat,
            seed: 7,
            ..Parameters::default()
        };
        let mut enabled = Glyphs::with_parameters(&book, &p).unwrap();
        let mut disabled = Glyphs::with_parameters(&book, &p).unwrap();
        disabled.written_arrows = false;
        for c in ['↦', '↠', '⇀', '↾', '⇉'] {
            let a = enabled.unit(&[crate::text::Node::Char(c)], 40., 0).unwrap();
            let b = disabled
                .unit(&[crate::text::Node::Char(c)], 40., 0)
                .unwrap();
            assert_ne!(a.mask, b.mask, "{c} should toggle with written_arrows");
        }
    }
}
