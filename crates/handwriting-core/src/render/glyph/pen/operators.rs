//! Font-sampled handwritten strokes for circled n-ary operators, coproducts,
//! cup/cap arcs and element mapsto arrows missing from bundled fallback fonts.
use super::{Glyph, MathPen, Stroke, is_li_guofu, quadratic_stroke};
use crate::{Result, fonts::visible_glyph, render::glyph::PenGesture};
use fontdue::Font;

const CIRCLE_RING: Stroke = &[
    (49, -46),
    (92, -45),
    (96, 0),
    (94, 44),
    (49, 46),
    (4, 45),
    (2, 0),
    (3, -44),
    (49, -46),
];

impl MathPen {
    pub(in crate::render::glyph) fn operator(
        &self,
        font: &Font,
        c: char,
        size: f32,
        gesture: Option<PenGesture>,
    ) -> Result<Option<Glyph>> {
        if !matches!(c, '⨁' | '⨂' | '⨀' | '⨿' | '∐' | '⌣' | '⌢' | '↦' | '⟼') {
            return Ok(None);
        }
        let variant = gesture.map(|g| g.hand);
        if variant.is_none() && !is_li_guofu(font) && visible_glyph(font, c) {
            return Ok(None);
        }

        let axis = self.axis * size;
        let (width, mut paths): (f32, Vec<Vec<(f32, f32)>>) = match c {
            '↦' | '⟼' => {
                let base_w = (size * (self.height + 0.18)).max(6.);
                let width = if c == '⟼' { base_w * 1.42 } else { base_w };
                let h = (self.height * size * 0.33).max(2.5);
                let head = base_w * 0.28;
                (
                    width,
                    vec![
                        vec![(0., axis - h * 0.85), (0., axis), (0., axis + h * 0.85)],
                        vec![(0., axis), (width, axis)],
                        vec![
                            (width - head, axis - h),
                            (width, axis),
                            (width - head, axis + h),
                        ],
                    ],
                )
            }
            '⨁' | '⨂' | '⨀' => {
                let min_h = ((self.thickness(size) + 2.8) / 0.22).min(size);
                let height = (size * self.cap * 1.24).max(min_h);
                let width = height * 0.98;
                let mut paths = vec![quadratic_stroke(CIRCLE_RING, height)];
                match c {
                    '⨁' => {
                        paths.push(quadratic_stroke(&[(2, 0), (49, 0), (96, 0)], height));
                        paths.push(quadratic_stroke(&[(49, -46), (49, 0), (49, 46)], height));
                    }
                    '⨂' => {
                        paths.push(quadratic_stroke(&[(14, -34), (49, 0), (83, 34)], height));
                        paths.push(quadratic_stroke(&[(82, -34), (49, 0), (15, 34)], height));
                    }
                    _ => {
                        let cx = height * 0.49;
                        // Keep dot radius below half-thickness so diamond edges stay filled on fine nibs.
                        let dot_r = (self.thickness(size) * 0.45).min(height * 0.08);
                        paths.push(vec![
                            (cx - dot_r, 0.),
                            (cx, -dot_r),
                            (cx + dot_r, 0.),
                            (cx, dot_r),
                            (cx - dot_r, 0.),
                        ]);
                    }
                }
                for (_, y) in paths.iter_mut().flatten() {
                    *y += axis;
                }
                (width, paths)
            }
            '∐' | '⨿' => {
                // In loose mode source.rs delegates '∐' to loose_operator first;
                // neat mode (missing font / Li Guofu) and '⨿' use this branch.
                let scale = if c == '∐' { 1.22 } else { 0.92 };
                let height = (size * self.cap * scale).max(8.);
                let width = height * 0.92;
                let mut paths = vec![
                    quadratic_stroke(&[(21, -45), (21, 0), (21, 43)], height),
                    quadratic_stroke(&[(77, -46), (76, 0), (76, 43)], height),
                    quadratic_stroke(&[(4, 43), (49, 43), (94, 42)], height),
                ];
                for (_, y) in paths.iter_mut().flatten() {
                    *y += axis;
                }
                (width, paths)
            }
            '⌣' | '⌢' => {
                let height = (size * self.height).max(8.);
                let width = height * 1.08;
                let stroke: Stroke = if c == '⌣' {
                    &[(4, -18), (22, 16), (54, 26), (86, 15), (104, -20)]
                } else {
                    &[(4, 20), (22, -15), (54, -26), (86, -16), (104, 18)]
                };
                let mut paths = vec![quadratic_stroke(stroke, height)];
                for (_, y) in paths.iter_mut().flatten() {
                    *y += axis;
                }
                (width, paths)
            }
            _ => unreachable!(),
        };

        self.style_paths(size, width, axis, &mut paths, variant);
        let advance = width + size * 0.08;
        if gesture.is_some() {
            self.draw_contact(self.thickness(size), advance, &paths, gesture)
                .map(Some)
        } else {
            self.draw(size, advance, &paths).map(Some)
        }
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
    use image::{GrayImage, Luma};
    use imageproc::region_labelling::{Connectivity, connected_components};

    fn regions(mask: &GrayImage, ink: bool) -> u32 {
        let padded = GrayImage::from_fn(mask.width() + 2, mask.height() + 2, |x, y| {
            let inside = x > 0 && y > 0 && x <= mask.width() && y <= mask.height();
            Luma([u8::from((inside && mask[(x - 1, y - 1)][0] >= 96) == ink)])
        });
        let adjacent = if ink {
            Connectivity::Eight
        } else {
            Connectivity::Four
        };
        let labels = connected_components(&padded, adjacent, Luma([0]));
        let mut areas = vec![0; 1 + *labels.iter().max().unwrap() as usize];
        for &label in labels.iter() {
            areas[label as usize] += 1;
        }
        areas[1..].iter().filter(|&&area| ink || area > 1).count() as u32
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
    fn operators_have_ink_cavities_proportions_and_arc_orientation() {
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
                        for c in ['⨁', '⨂', '⨀', '⨿', '∐', '⌣', '⌢', '↦', '⟼'] {
                            let g = gs.unit(&[Node::Char(c)], size, 0).unwrap();
                            assert!(g.ink, "{case} {c} missing ink");
                            let gesture = if loose { gs.character_gesture(c) } else { None };
                            if let Some(raw) = gs
                                .pen
                                .operator(font_book.primary(), c, size, gesture)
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
                        if size >= 24. {
                            for c in ['⨁', '⨂'] {
                                let g = gs.unit(&[Node::Char(c)], size, 0).unwrap();
                                assert_eq!(
                                    regions(&g.mask, false),
                                    5,
                                    "{case} {c} should have 1 outer + 4 enclosed cavities"
                                );
                            }
                            let bigodot = gs.unit(&[Node::Char('⨀')], size, 0).unwrap();
                            assert_eq!(
                                regions(&bigodot.mask, true),
                                2,
                                "{case} ⨀ should separate outer ring and center dot"
                            );
                            assert_eq!(
                                regions(&bigodot.mask, false),
                                2,
                                "{case} ⨀ should have 1 outer + 1 ring cavity"
                            );
                        }
                        if !dynamics {
                            let short_m = gs.unit(&[Node::Char('↦')], size, 0).unwrap();
                            let long_m = gs.unit(&[Node::Char('⟼')], size, 0).unwrap();
                            assert!(
                                long_m.mask.width() as f32 > short_m.mask.width() as f32 * 1.25,
                                "{case} mapsto={} longmapsto={}",
                                short_m.mask.width(),
                                long_m.mask.width()
                            );
                            let amalg = gs.unit(&[Node::Char('⨿')], size, 0).unwrap();
                            let coprod = gs.unit(&[Node::Char('∐')], size, 0).unwrap();
                            assert!(
                                coprod.mask.height() > amalg.mask.height(),
                                "{case} amalg_h={} coprod_h={}",
                                amalg.mask.height(),
                                coprod.mask.height()
                            );
                            let smile = gs.unit(&[Node::Char('⌣')], size, 0).unwrap();
                            let sw = smile.mask.width();
                            let mid = avg_ink_y(&smile.mask, sw / 3..sw * 2 / 3);
                            let ends = (avg_ink_y(&smile.mask, 0..sw / 5)
                                + avg_ink_y(&smile.mask, sw * 4 / 5..sw))
                                / 2.;
                            assert!(mid > ends, "{case} smile mid={mid} ends={ends}");

                            let frown = gs.unit(&[Node::Char('⌢')], size, 0).unwrap();
                            let fw = frown.mask.width();
                            let fmid = avg_ink_y(&frown.mask, fw / 3..fw * 2 / 3);
                            let fends = (avg_ink_y(&frown.mask, 0..fw / 5)
                                + avg_ink_y(&frown.mask, fw * 4 / 5..fw))
                                / 2.;
                            assert!(fmid < fends, "{case} frown mid={fmid} ends={fends}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn native_visible_glyphs_are_preserved_in_neat_mode() {
        let youzai_bytes = std::fs::read(
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../assets/font_assets/悠哉手写体.ttf"),
        )
        .unwrap();
        let youzai = FontBook::load(&youzai_bytes).unwrap();
        let pen = MathPen::sample(&youzai);
        for c in ['↦', '∐'] {
            assert!(
                pen.operator(&youzai, c, 36., None).unwrap().is_none(),
                "悠哉手写体 neat {c} should keep native outline"
            );
        }
        for c in ['⨁', '⨂', '⨀', '⨿', '⌣', '⌢', '⟼'] {
            assert!(
                pen.operator(&youzai, c, 36., None).unwrap().is_some(),
                "悠哉手写体 neat {c} should synthesize missing glyph"
            );
        }
        let shenyun_bytes = std::fs::read(
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../assets/font_assets/神韵英子楷书.ttf"),
        )
        .unwrap();
        let shenyun = FontBook::load(&shenyun_bytes).unwrap();
        let shenyun_pen = MathPen::sample(&shenyun);
        assert_eq!(
            shenyun_pen
                .operator(&shenyun, '⟼', 36., None)
                .unwrap()
                .is_none(),
            visible_glyph(&shenyun, '⟼'),
            "神韵英子楷书 neat ⟼ should match visible_glyph check"
        );
    }

    #[test]
    fn legacy_loose_gesture_skips_new_operator_characters() {
        let font_book = book("霞鹜文楷");
        let mut with_ops = loose_glyphs(&font_book);
        let mut without_ops = loose_glyphs(&font_book);
        with_ops.written_operators = false;
        without_ops.written_operators = false;
        for c in ['⌢', '⌣', '⟼'] {
            assert!(
                with_ops.character_gesture(c).is_none(),
                "Fine28 and earlier loose layouts must not allocate gesture for {c}"
            );
        }
        let _ = with_ops
            .unit(&[Node::Char('a'), Node::Char('⌣'), Node::Char('b')], 36., 0)
            .unwrap();
        let _ = with_ops
            .unit(&[Node::Char('x'), Node::Char('⟼'), Node::Char('y')], 36., 0)
            .unwrap();
        let _ = without_ops
            .unit(&[Node::Char('a'), Node::Char('b')], 36., 0)
            .unwrap();
        let _ = without_ops
            .unit(&[Node::Char('x'), Node::Char('y')], 36., 0)
            .unwrap();
        assert_eq!(
            with_ops.character_gesture('=').map(|g| g.hand),
            without_ops.character_gesture('=').map(|g| g.hand),
            "following '=' gesture must stay aligned when written_operators is false"
        );
        assert_eq!(
            with_ops.character_gesture('+').map(|g| g.hand),
            without_ops.character_gesture('+').map(|g| g.hand),
            "following '+' gesture must stay aligned when written_operators is false"
        );
    }
}
