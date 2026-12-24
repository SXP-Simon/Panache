//! Font-sampled handwritten strokes for slanted, strict, double, and approximate
//! inequality and precedence relations.
use super::{Glyph, MathPen, Stroke, quad_curve, quadratic_stroke};
use crate::{Result, render::glyph::PenGesture};
use fontdue::Font;

// Odd point counts keep quadratic_stroke from dropping the trailing endpoint.
const SHARP_LT: Stroke = &[(83, -46), (43, -24), (8, 0), (44, 24), (80, 45)];
const CURVED_PREC: Stroke = &[(84, -46), (34, -6), (8, 0), (34, 6), (84, 46)];
const WAVE: Stroke = &[(6, 0), (26, -7), (48, 0), (70, 7), (88, 0)];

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

fn is_supported(c: char) -> bool {
    matches!(
        c,
        '⩽' | '⩾'
            | '⪕'
            | '⪖'
            | '⪇'
            | '⪈'
            | '⪅'
            | '⪆'
            | '⪉'
            | '⪊'
            | '⪵'
            | '⪶'
            | '⪷'
            | '⪸'
            | '⪹'
            | '⪺'
            | '⪯'
            | '⪰'
            | '≪'
            | '≫'
    )
}

impl MathPen {
    pub(in crate::render::glyph) fn inequality_relation(
        &self,
        _font: &Font,
        c: char,
        size: f32,
        gesture: Option<PenGesture>,
    ) -> Result<Option<Glyph>> {
        if !is_supported(c) {
            return Ok(None);
        }
        let variant = gesture.map(|g| g.hand);
        let hv = variant.map_or(0f32, |v| [-0.02, 0.025, -0.015, 0.018][v as usize]);
        let height = (size * self.height).max(9.);
        let width = if matches!(c, '≪' | '≫') {
            height * 1.18
        } else {
            height * 0.94
        };
        let stroke = self.thickness(size);
        let b = height * 0.028;
        let right_facing = matches!(c, '⩾' | '⪖' | '⪈' | '⪆' | '⪊' | '⪶' | '⪸' | '⪺' | '⪰' | '≫');
        let curved = matches!(c, '⪵' | '⪶' | '⪷' | '⪸' | '⪹' | '⪺' | '⪯' | '⪰');
        let mut paths = Vec::new();

        match c {
            '≪' | '≫' => {
                let mut left = quadratic_stroke(SHARP_LT, height);
                for (x, y) in &mut left {
                    *x *= 0.72;
                    *y *= 0.90;
                }
                let mut right = quadratic_stroke(SHARP_LT, height);
                for (x, y) in &mut right {
                    *x = *x * 0.72 + width * 0.34;
                    *y = *y * 0.86 + height * 0.03;
                }
                paths.push(left);
                paths.push(right);
                if right_facing {
                    for (x, _) in paths.iter_mut().flatten() {
                        *x = width - *x;
                    }
                }
            }
            '⪯' | '⪰' => {
                let clearance = (height * 0.28).max(stroke + 2.2);
                let mut head = quadratic_stroke(CURVED_PREC, height);
                for (_, y) in &mut head {
                    *y = *y * 0.76 - height * 0.16;
                }
                paths.push(head);
                let bar_y = -height * 0.16 + height * 0.36 + clearance * 0.65;
                paths.push(bowed(
                    (width * 0.08, bar_y + height * 0.015),
                    (width * 0.88, bar_y - height * 0.015),
                    -b * 0.5,
                ));
                if right_facing {
                    for (x, _) in paths.iter_mut().flatten() {
                        *x = width - *x;
                    }
                }
            }
            '⩽' | '⩾' => {
                let clearance = (height * 0.30).max(stroke + 2.4);
                let mut head = quadratic_stroke(SHARP_LT, height);
                for (_, y) in &mut head {
                    *y = *y * 0.78 - height * 0.16;
                }
                paths.push(head);
                let bar_left_y = -height * 0.16 + clearance;
                let bar_right_y = bar_left_y + width * 0.78 * 0.49;
                paths.push(bowed(
                    (width * 0.08, bar_left_y),
                    (width * 0.86, bar_right_y),
                    b * 0.4,
                ));
                if right_facing {
                    for (x, _) in paths.iter_mut().flatten() {
                        *x = width - *x;
                    }
                }
            }
            '⪕' | '⪖' => {
                let clearance = (height * 0.30).max(stroke + 2.4);
                let mut head = quadratic_stroke(SHARP_LT, height);
                for (_, y) in &mut head {
                    *y = *y * 0.78 + height * 0.16;
                }
                paths.push(head);
                let bar_left_y = height * 0.16 - clearance;
                let bar_right_y = bar_left_y - width * 0.78 * 0.48;
                paths.push(bowed(
                    (width * 0.08, bar_left_y),
                    (width * 0.86, bar_right_y),
                    -b * 0.4,
                ));
                if right_facing {
                    for (x, _) in paths.iter_mut().flatten() {
                        *x = width - *x;
                    }
                }
            }
            '⪇' | '⪈' => {
                let clearance = (height * 0.24).max(stroke + 2.0);
                let mut head = quadratic_stroke(SHARP_LT, height);
                for (x, y) in &mut head {
                    *y = *y * 0.72 - height * 0.24;
                    if right_facing {
                        *x = width - *x;
                    }
                }
                paths.push(head);
                let bar_y = height * 0.09 + clearance;
                paths.push(bowed(
                    (width * 0.06, bar_y + height * 0.015),
                    (width * 0.90, bar_y - height * 0.015),
                    -b * 0.4,
                ));
                paths.push(bowed(
                    (width * 0.38, bar_y + height * 0.14),
                    (width * 0.58, bar_y - clearance * 0.52),
                    -b * 0.4,
                ));
            }
            '⪵' | '⪶' => {
                let clearance = (height * 0.24).max(stroke + 2.0);
                let mut head = quadratic_stroke(CURVED_PREC, height);
                for (x, y) in &mut head {
                    *y = *y * 0.72 - height * 0.30;
                    if right_facing {
                        *x = width - *x;
                    }
                }
                paths.push(head);
                let first = height * 0.03 + clearance;
                let second = first + clearance;
                for (i, y) in [first, second].into_iter().enumerate() {
                    let off = if i == 0 { width * 0.03 } else { 0. };
                    paths.push(bowed(
                        (width * 0.06 + off, y + height * 0.015),
                        (width * 0.90 - off * 0.5, y - height * 0.015),
                        if i == 0 { -b * 0.4 } else { b * 0.4 },
                    ));
                }
                paths.push(bowed(
                    (width * 0.37, second + height * 0.14),
                    (width * 0.59, first - clearance * 0.48),
                    -b * 0.4,
                ));
            }
            '⪅' | '⪆' | '⪉' | '⪊' | '⪷' | '⪸' | '⪹' | '⪺' => {
                let clearance = (height * 0.24).max(stroke + 2.0);
                let wave_gap = (height * 0.25).max(stroke + 2.4);
                let head_stroke = if curved { CURVED_PREC } else { SHARP_LT };
                let mut head = quadratic_stroke(head_stroke, height);
                for (x, y) in &mut head {
                    *y = *y * 0.72 - height * 0.30;
                    if right_facing {
                        *x = width - *x;
                    }
                }
                paths.push(head);
                let first = height * 0.03 + clearance + height * 0.06;
                let second = first + wave_gap;
                for (i, y) in [first, second].into_iter().enumerate() {
                    let mut wave = quadratic_stroke(WAVE, height);
                    // Slightly shorten and shift upper wave so the pair never looks stamped.
                    let (sx, dx, sy) = if i == 0 {
                        (0.92, width * 0.04, 1.08)
                    } else {
                        (1.0, 0., 0.94)
                    };
                    for (wx, wy) in &mut wave {
                        *wx = *wx * sx + dx;
                        *wy = *wy * sy + y + if i == 0 { height * hv * 0.3 } else { 0. };
                    }
                    paths.push(wave);
                }
                if matches!(c, '⪉' | '⪊' | '⪹' | '⪺') {
                    paths.push(bowed(
                        (width * 0.37, second + height * 0.15),
                        (width * 0.59, first - clearance * 0.46),
                        -b * 0.4,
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
        self.draw_contact(stroke, advance, &paths, gesture)
            .map(Some)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        fonts::FontBook,
        render::glyph::{
            Glyphs,
            tests::{book, loose_glyphs},
        },
        text::Node,
    };
    use image::GrayImage;

    const ALL_CHARS: [char; 16] = [
        '⩽', '⩾', '⪕', '⪖', '⪇', '⪈', '⪅', '⪆', '⪉', '⪊', '⪵', '⪶', '⪷', '⪸', '⪹', '⪺',
    ];

    fn ink_centroid_x(mask: &GrayImage, y_range: std::ops::Range<u32>) -> f32 {
        let mut sum = 0f32;
        let mut count = 0u32;
        for y in y_range {
            for x in 0..mask.width() {
                if mask[(x, y)][0] >= 96 {
                    sum += x as f32;
                    count += 1;
                }
            }
        }
        sum / count.max(1) as f32
    }

    fn ink_pixels(mask: &GrayImage, y_range: std::ops::Range<u32>) -> u32 {
        let mut count = 0u32;
        for y in y_range {
            for x in 0..mask.width() {
                if mask[(x, y)][0] >= 96 {
                    count += 1;
                }
            }
        }
        count
    }

    fn avg_ink_y(mask: &GrayImage, x_range: std::ops::Range<u32>) -> f32 {
        let mut sum = 0f32;
        let mut count = 0u32;
        for x in x_range {
            for y in 0..mask.height() {
                if mask[(x, y)][0] >= 96 {
                    sum += y as f32;
                    count += 1;
                }
            }
        }
        sum / count.max(1) as f32
    }

    #[test]
    fn inequalities_render_with_ink_advance_orientation_and_topology() {
        for name in ["云烟体", "李国夫手写体", "霞鹜文楷", "悠哉手写体"] {
            let font_book = book(name);
            for loose in [false, true] {
                for dynamics in [false, true] {
                    let mut gs = if loose {
                        loose_glyphs(&font_book)
                    } else {
                        Glyphs::new(&font_book)
                    };
                    gs.pen.dynamics = dynamics;
                    for size in [18.0_f32, 36., 72.] {
                        let case = format!("{name} loose={loose} dynamics={dynamics} size={size}");
                        for c in ALL_CHARS {
                            let g = gs.unit(&[Node::Char(c)], size, 0).unwrap();
                            assert!(g.ink, "{case} {c} missing ink");
                            let gesture = if loose { gs.character_gesture(c) } else { None };
                            if let Some(raw) = gs
                                .pen
                                .inequality_relation(font_book.primary(), c, size, gesture)
                                .unwrap()
                            {
                                assert!(
                                    raw.ink && raw.advance >= raw.right() as f32,
                                    "{case} {c} raw advance overflow: adv={} right={}",
                                    raw.advance,
                                    raw.right()
                                );
                            }
                        }
                        if !dynamics && size >= 36. {
                            // U+2A7D ('⩽') has its head at top and slanted bar below;
                            // U+2A95 ('⪕') has its slanted bar above and head below.
                            // Use neat mode on non-霞鹜文楷 or loose mode everywhere to compare synthesized glyphs.
                            if loose || name != "霞鹜文楷" {
                                let leq_s = gs.unit(&[Node::Char('⩽')], size, 0).unwrap();
                                let geq_s = gs.unit(&[Node::Char('⩾')], size, 0).unwrap();
                                let eqs_l = gs.unit(&[Node::Char('⪕')], size, 0).unwrap();
                                let (w1, h1) = (leq_s.mask.width(), leq_s.mask.height());
                                let (w2, h2) = (eqs_l.mask.width(), eqs_l.mask.height());
                                let hg = geq_s.mask.height();
                                assert_ne!(
                                    leq_s.mask, geq_s.mask,
                                    "{case} ⩽ and ⩾ must have distinct masks"
                                );
                                let leq_top_cx = ink_centroid_x(&leq_s.mask, 0..(h1 / 4).max(1));
                                let geq_top_cx = ink_centroid_x(&geq_s.mask, 0..(hg / 4).max(1));
                                assert!(
                                    leq_top_cx > geq_top_cx,
                                    "{case} ⩽ top tip ({leq_top_cx}) should lie right of ⩾ top tip ({geq_top_cx})"
                                );
                                // In the right third, '⩽' carries two strokes at the bottom and one at top,
                                // while '⪕' flips that vertical mass distribution.
                                let leq_y = avg_ink_y(&leq_s.mask, w1 * 2 / 3..w1) / h1 as f32;
                                let eqs_y = avg_ink_y(&eqs_l.mask, w2 * 2 / 3..w2) / h2 as f32;
                                assert!(
                                    leq_y > eqs_y,
                                    "{case} ⩽ right-third avg y ({leq_y}) should lie below ⪕ ({eqs_y})"
                                );
                            }
                            let gesture = if loose {
                                gs.character_gesture('⪅')
                            } else {
                                None
                            };
                            let la = gs
                                .pen
                                .inequality_relation(font_book.primary(), '⪅', size, gesture)
                                .unwrap()
                                .unwrap();
                            let pa = gs
                                .pen
                                .inequality_relation(font_book.primary(), '⪷', size, gesture)
                                .unwrap()
                                .unwrap();
                            let ln = gs
                                .pen
                                .inequality_relation(font_book.primary(), '⪉', size, gesture)
                                .unwrap()
                                .unwrap();
                            assert_ne!(
                                la.mask, pa.mask,
                                "{case} ⪅ (sharp <) and ⪷ (curved ≺) must differ"
                            );
                            assert!(
                                ink_pixels(&ln.mask, 0..ln.mask.height())
                                    > ink_pixels(&la.mask, 0..la.mask.height()),
                                "{case} ⪉ should add cancellation slash ink over ⪅"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn wenkai_draws_unified_math_pen_inequalities() {
        let bytes = std::fs::read(
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../assets/font_assets/霞鹜文楷.ttf"),
        )
        .unwrap();
        let wenkai = FontBook::load(&bytes).unwrap();
        let pen = MathPen::sample(&wenkai);
        for c in ALL_CHARS {
            assert!(
                pen.inequality_relation(&wenkai, c, 36., None)
                    .unwrap()
                    .is_some_and(|g| g.ink),
                "霞鹜文楷 Fine30 neat {c} should draw with MathPen"
            );
        }
    }
}
