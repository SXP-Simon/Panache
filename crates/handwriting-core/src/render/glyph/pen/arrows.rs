//! Handwritten morphism, embedding, harpoon, restriction, vertical, long, parallel, and paired opposite arrows.
use super::{Glyph, MathPen, quad_curve, quadratic_stroke};
use crate::{Result, render::glyph::PenGesture};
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
    pub(in crate::render::glyph) fn arrow_symbol(
        &self,
        _font: &Font,
        c: char,
        size: f32,
        gesture: Option<PenGesture>,
    ) -> Result<Option<Glyph>> {
        if !matches!(
            c,
            '↪' | '↩'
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
                | '↑'
                | '↓'
                | '↕'
                | '⇑'
                | '⇓'
                | '⇕'
                | '↤'
                | '⟻'
                | '⟵'
                | '⟶'
                | '⟷'
                | '⟸'
                | '⟹'
                | '⟺'
        ) {
            return Ok(None);
        }
        let variant = gesture.map(|g| g.hand);
        let hv = variant.map_or(0f32, |v| [-0.02, 0.025, -0.015, 0.02][v as usize]);
        let thickness = self.thickness(size);
        let vertical = matches!(c, '↑' | '↓' | '↕' | '⇑' | '⇓' | '⇕');
        let stacked = matches!(c, '⇉' | '⇇' | '⇄' | '⇆');
        let is_long = matches!(c, '⟻' | '⟵' | '⟶' | '⟷' | '⟸' | '⟹' | '⟺');
        let height = if vertical {
            (self.cap * size * 1.06).max(thickness * 4.8 + 6.0)
        } else if stacked {
            (self.height * size * 1.15).max(((thickness + 1.8) / 0.20).min(size))
        } else {
            self.height * size
        };
        let b = height * 0.030;
        let width = match c {
            '↾' | '↿' => height * 0.56,
            '↑' | '↓' | '↕' => height * 0.62,
            '⇑' | '⇓' | '⇕' => height * 0.72,
            '↠' | '↞' => (height * 1.15).max(((thickness + 1.8) / 0.14).min(size * 1.40)),
            _ if is_long => (size * (self.height + 0.18) * 1.42).max(height * 1.60),
            _ => height * 1.15,
        };
        let mut paths = Vec::new();
        match c {
            '↪' | '↩' => {
                let hook =
                    quadratic_stroke(&[(28, -30), (6, -30), (6, -15), (6, 0), (28, 0)], 100.);
                paths.push(scale_path(&hook, width, height));
                paths.push(bowed(
                    (width * 0.28, 0.),
                    (width * 0.88, -height * hv * 0.3),
                    -b * 0.6,
                ));
                paths.push(vec![
                    (width * 0.67, -height * 0.23),
                    (width * 0.88, 0.),
                    (width * 0.65, height * 0.25),
                ]);
                if c == '↩' {
                    mirror_x(&mut paths, width);
                }
            }
            '↦' | '↤' | '⟻' => {
                let head = (height * 0.34).max(thickness * 1.8 + 2.0);
                paths.push(bowed(
                    (width * 0.08, -height * 0.32),
                    (width * 0.08, height * 0.32),
                    b * 0.5,
                ));
                paths.push(bowed((width * 0.08, 0.), (width * 0.92, 0.), -b * 0.5));
                paths.push(vec![
                    (width * 0.92 - head * 0.94, -height * 0.26),
                    (width * 0.92, 0.),
                    (width * 0.92 - head * 1.04, height * 0.28),
                ]);
                if matches!(c, '↤' | '⟻') {
                    mirror_x(&mut paths, width);
                }
            }
            '⟶' | '⟵' | '⟷' => {
                let head = (height * 0.34).max(thickness * 1.8 + 2.0);
                paths.push(bowed((width * 0.06, 0.), (width * 0.94, 0.), -b * 0.6));
                if matches!(c, '⟶' | '⟷') {
                    paths.push(vec![
                        (width * 0.94 - head * 0.94, -height * 0.26),
                        (width * 0.94, 0.),
                        (width * 0.94 - head * 1.04, height * 0.28),
                    ]);
                }
                if matches!(c, '⟵' | '⟷') {
                    paths.push(vec![
                        (width * 0.06 + head * 0.94, -height * 0.26),
                        (width * 0.06, 0.),
                        (width * 0.06 + head * 1.04, height * 0.28),
                    ]);
                }
            }
            '⟹' | '⟸' | '⟺' => {
                let sep = (height * 0.16).max(thickness + 1.4);
                let head_x = (height * 0.36).max(thickness * 1.8 + 2.0);
                let head_y = (height * 0.32).max(sep + thickness + 1.2);
                let x_l = width * 0.06;
                let x_r = width * 0.94;
                let s_l = if matches!(c, '⟸' | '⟺') {
                    x_l + head_x * 0.45
                } else {
                    x_l
                };
                let s_r = if matches!(c, '⟹' | '⟺') {
                    x_r - head_x * 0.45
                } else {
                    x_r
                };
                paths.push(bowed((s_l + width * 0.02, -sep), (s_r, -sep), -b * 0.5));
                paths.push(bowed((s_l, sep), (s_r - width * 0.015, sep), b * 0.5));
                if matches!(c, '⟹' | '⟺') {
                    paths.push(vec![
                        (x_r - head_x * 0.94, -head_y * 0.94),
                        (x_r, 0.),
                        (x_r - head_x * 1.04, head_y * 1.02),
                    ]);
                }
                if matches!(c, '⟸' | '⟺') {
                    paths.push(vec![
                        (x_l + head_x * 0.94, -head_y * 0.94),
                        (x_l, 0.),
                        (x_l + head_x * 1.04, head_y * 1.02),
                    ]);
                }
            }
            '↑' | '↓' | '↕' => {
                let cx = width * 0.5;
                let top = -height * 0.48;
                let bot = height * 0.46;
                let head_y = (height * 0.22).max(thickness * 1.8 + 2.0);
                let head_x = (width * 0.30).max(thickness * 1.5 + 1.8);
                paths.push(bowed((cx, top), (cx - height * 0.01, bot), b * 0.7));
                if matches!(c, '↑' | '↕') {
                    paths.push(vec![
                        (cx - head_x * 0.94, top + head_y * 0.94),
                        (cx, top),
                        (cx + head_x * 1.04, top + head_y * 1.04),
                    ]);
                }
                if matches!(c, '↓' | '↕') {
                    paths.push(vec![
                        (cx - head_x * 0.94, bot - head_y * 0.94),
                        (cx - height * 0.01, bot),
                        (cx + head_x * 1.04, bot - head_y * 1.04),
                    ]);
                }
            }
            '⇑' | '⇓' | '⇕' => {
                let cx = width * 0.5;
                let top = -height * 0.48;
                let bot = height * 0.46;
                let sep = (width * 0.16).max(thickness * 0.9 + 1.2);
                let head_y = (height * 0.24).max(thickness * 1.9 + 2.2);
                let head_x = (width * 0.34).max(sep + thickness + 1.5);
                let s_top = if matches!(c, '⇑' | '⇕') {
                    top + head_y * 0.45
                } else {
                    top
                };
                let s_bot = if matches!(c, '⇓' | '⇕') {
                    bot - head_y * 0.45
                } else {
                    bot
                };
                paths.push(bowed(
                    (cx - sep, s_top),
                    (cx - sep, s_bot - height * 0.02),
                    -b * 0.5,
                ));
                paths.push(bowed(
                    (cx + sep, s_top + height * 0.02),
                    (cx + sep, s_bot),
                    b * 0.5,
                ));
                if matches!(c, '⇑' | '⇕') {
                    paths.push(vec![
                        (cx - head_x * 0.94, top + head_y * 0.94),
                        (cx, top),
                        (cx + head_x * 1.04, top + head_y * 1.04),
                    ]);
                }
                if matches!(c, '⇓' | '⇕') {
                    paths.push(vec![
                        (cx - head_x * 0.94, bot - head_y * 0.94),
                        (cx, bot),
                        (cx + head_x * 1.04, bot - head_y * 1.04),
                    ]);
                }
            }
            '↠' | '↞' => {
                paths.push(bowed((width * 0.08, 0.), (width * 0.90, 0.), -b * 0.5));
                paths.push(vec![
                    (width * 0.49, -height * 0.23),
                    (width * 0.70, 0.),
                    (width * 0.47, height * 0.25),
                ]);
                paths.push(vec![
                    (width * 0.69, -height * 0.24),
                    (width * 0.90, 0.),
                    (width * 0.67, height * 0.24),
                ]);
                if c == '↞' {
                    mirror_x(&mut paths, width);
                }
            }
            '↣' | '↢' => {
                paths.push(vec![
                    (width * 0.06, -height * 0.22),
                    (width * 0.26, 0.),
                    (width * 0.07, height * 0.23),
                ]);
                paths.push(bowed((width * 0.26, 0.), (width * 0.90, 0.), -b * 0.5));
                paths.push(vec![
                    (width * 0.69, -height * 0.23),
                    (width * 0.90, 0.),
                    (width * 0.67, height * 0.25),
                ]);
                if c == '↢' {
                    mirror_x(&mut paths, width);
                }
            }
            '⇀' | '⇁' | '↼' | '↽' => {
                paths.push(bowed((width * 0.10, 0.), (width * 0.88, 0.), -b * 0.5));
                if matches!(c, '⇀' | '↼') {
                    paths.push(bowed(
                        (width * 0.66, -height * 0.24),
                        (width * 0.88, 0.),
                        b * 0.4,
                    ));
                } else {
                    paths.push(bowed(
                        (width * 0.66, height * 0.24),
                        (width * 0.88, 0.),
                        -b * 0.4,
                    ));
                }
                if matches!(c, '↼' | '↽') {
                    mirror_x(&mut paths, width);
                }
            }
            '↾' | '↿' => {
                paths.push(bowed(
                    (width * 0.50, height * 0.48),
                    (width * 0.50, -height * 0.48),
                    b * 0.6,
                ));
                if c == '↾' {
                    paths.push(bowed(
                        (width * 0.50, -height * 0.48),
                        (width * 0.84, -height * 0.22),
                        -b * 0.3,
                    ));
                } else {
                    paths.push(bowed(
                        (width * 0.50, -height * 0.48),
                        (width * 0.16, -height * 0.22),
                        b * 0.3,
                    ));
                }
            }
            '⇉' | '⇇' | '⇄' | '⇆' => {
                let head_h = height * 0.14;
                let gap = (height * 0.48).max(2. * head_h + thickness + 1.4);
                let right_arrow = |y: f32, dx: f32| {
                    let x0 = width * 0.10 + dx;
                    let x1 = width * 0.90 + dx * 0.4;
                    [
                        bowed((x0, y), (x1, y - height * hv * 0.2), -b * 0.4),
                        vec![
                            (x1 - width * 0.18, y - head_h * 0.94),
                            (x1, y),
                            (x1 - width * 0.19, y + head_h * 1.04),
                        ],
                    ]
                };
                let left_arrow = |y: f32, dx: f32| {
                    let x0 = width * 0.10 + dx * 0.4;
                    let x1 = width * 0.90 + dx;
                    [
                        bowed((x0, y), (x1, y + height * hv * 0.2), b * 0.4),
                        vec![
                            (x0 + width * 0.18, y - head_h * 0.94),
                            (x0, y),
                            (x0 + width * 0.19, y + head_h * 1.04),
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
                    right_arrow(-gap / 2., -width * 0.04)
                } else {
                    left_arrow(-gap / 2., -width * 0.04)
                });
                paths.extend(if bot_right {
                    right_arrow(gap / 2., width * 0.04)
                } else {
                    left_arrow(gap / 2., width * 0.04)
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

    const ALL: [char; 16] = [
        '↪', '↩', '↠', '↞', '↣', '↢', '⇀', '⇁', '↼', '↽', '↾', '↿', '⇉', '⇇', '⇄', '⇆',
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
        let gesture = variant.map(|hand| PenGesture {
            hand,
            ..Default::default()
        });
        pen.arrow_symbol(book.primary(), c, size, gesture)
            .unwrap()
            .expect("should produce handwritten arrow glyph")
    }

    #[test]
    fn renders_unified_math_pen_arrows_across_fonts_and_modes() {
        let wenkai = book("霞鹜文楷");
        let pen_wk = MathPen::sample(wenkai.primary());
        for c in ALL {
            assert!(
                pen_wk
                    .arrow_symbol(wenkai.primary(), c, 40., None)
                    .unwrap()
                    .is_some_and(|g| g.ink),
                "霞鹜文楷 Neat should draw unified MathPen {c}"
            );
            assert!(
                pen_wk
                    .arrow_symbol(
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
                    .arrow_symbol(youzai.primary(), c, 40., None)
                    .unwrap()
                    .is_some_and(|g| g.ink),
                "悠哉手写体 Neat should draw unified MathPen {c}"
            );
            let loose = pen_yz
                .arrow_symbol(
                    youzai.primary(),
                    c,
                    40.,
                    Some(PenGesture {
                        hand: 2,
                        ..Default::default()
                    }),
                )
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
        // ↦ is owned by pen/operators.rs (#205); verify it through Glyphs dispatch alongside ↪ / ↩.
        let li_book = book("李国夫手写体");
        let mapsto = Glyphs::with_parameters(&li_book, &Parameters::default())
            .unwrap()
            .glyph('↦', 48.)
            .unwrap();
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
    fn glyphs_dispatch_respects_written_fine30_flag() {
        let book = book("霞鹜文楷");
        let p = Parameters {
            math_writing_style: MathWritingStyle::Neat,
            seed: 7,
            ..Parameters::default()
        };
        let mut enabled = Glyphs::with_parameters(&book, &p).unwrap();
        let mut disabled = Glyphs::with_parameters(&book, &p).unwrap();
        disabled.written_fine30 = false;
        for c in ['↦', '↠', '⇀', '↾', '⇉'] {
            let a = enabled.unit(&[crate::text::Node::Char(c)], 40., 0).unwrap();
            let b = disabled
                .unit(&[crate::text::Node::Char(c)], 40., 0)
                .unwrap();
            assert_ne!(a.mask, b.mask, "{c} should toggle with written_fine30");
        }
    }
}
