//! Font-sampled handwritten strokes for circled n-ary operators, coproducts,
//! cup/cap arcs and element mapsto arrows.
use super::{
    Glyph, MathPen, Stroke, freehand_loop, freehand_loop_point, quad_curve, quadratic_stroke,
};
use crate::{Result, render::glyph::PenGesture};
use fontdue::Font;
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI};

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
    pub(in crate::render::glyph) fn operator(
        &self,
        _font: &Font,
        c: char,
        size: f32,
        gesture: Option<PenGesture>,
    ) -> Result<Option<Glyph>> {
        if !matches!(c, '⨁' | '⨂' | '⨀' | '⨿' | '∐' | '⌣' | '⌢' | '↦' | '⟼') {
            return Ok(None);
        }
        let variant = gesture.map(|g| g.hand);
        let axis = self.axis * size;
        let thickness = self.thickness(size);
        let (width, mut paths): (f32, Vec<Vec<(f32, f32)>>) = match c {
            '↦' | '⟼' => {
                let base_w = (size * (self.height + 0.18)).max(6.);
                let width = if c == '⟼' { base_w * 1.42 } else { base_w };
                let h = (self.height * size * 0.33).max(2.5);
                let head = base_w * 0.28;
                let b = h * 0.08;
                (
                    width,
                    vec![
                        bowed((0., axis - h * 0.85), (0., axis + h * 0.85), b),
                        bowed((0., axis), (width, axis), -b),
                        vec![
                            (width - head * 0.96, axis - h * 0.94),
                            (width, axis),
                            (width - head * 1.04, axis + h * 1.02),
                        ],
                    ],
                )
            }
            '⨁' | '⨂' | '⨀' => {
                let min_h = ((thickness + 2.8) / 0.22).min(size);
                let height = (size * self.cap * 1.24).max(min_h);
                let width = height * 0.98;
                let cx = height * 0.49;
                let rx = height * 0.47;
                let ry = height * 0.46;
                let tilt = -0.05;
                let seed =
                    self.seed ^ u64::from(c) ^ u64::from(variant.unwrap_or(0)).wrapping_mul(0x9e37);
                let lp = |a: f32| freehand_loop_point(cx, 0., rx, ry, tilt, seed, a);
                let mut paths = vec![freehand_loop(cx, 0., rx, ry, tilt, 0.14, seed, 36)];
                match c {
                    '⨁' => {
                        paths.push(vec![lp(PI), (cx, 0.), lp(0.)]);
                        paths.push(vec![lp(-FRAC_PI_2), (cx, 0.), lp(FRAC_PI_2)]);
                    }
                    '⨂' => {
                        paths.push(vec![lp(-3. * FRAC_PI_4), (cx, 0.), lp(FRAC_PI_4)]);
                        paths.push(vec![lp(3. * FRAC_PI_4), (cx, 0.), lp(-FRAC_PI_4)]);
                    }
                    _ => {
                        let d = (thickness * 0.28).max(0.35);
                        paths.push(vec![(cx - d, d * 0.25), (cx + d, -d * 0.25)]);
                    }
                }
                for (_, y) in paths.iter_mut().flatten() {
                    *y += axis;
                }
                (width, paths)
            }
            '∐' | '⨿' => {
                let scale = if c == '∐' { 1.22 } else { 0.92 };
                let height = (size * self.cap * scale).max(8.);
                let width = height * 0.90;
                // Modest foot overhang under the legs instead of wide Roman column pedestals.
                let mut paths = vec![
                    quadratic_stroke(&[(21, -45), (22, 0), (21, 43)], height),
                    quadratic_stroke(&[(77, -46), (75, 0), (76, 43)], height),
                    quadratic_stroke(&[(16, 43), (49, 44), (82, 42)], height),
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
        self.draw_contact(thickness, advance, &paths, gesture)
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
    fn fine30_operators_draw_with_unified_math_pen() {
        let youzai_bytes = std::fs::read(
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../assets/font_assets/悠哉手写体.ttf"),
        )
        .unwrap();
        let youzai = FontBook::load(&youzai_bytes).unwrap();
        let pen = MathPen::sample(&youzai);
        for c in ['↦', '∐', '⨁', '⨂', '⨀', '⨿', '⌣', '⌢', '⟼'] {
            let g = pen.operator(&youzai, c, 36., None).unwrap();
            assert!(
                g.is_some_and(|g| g.ink),
                "悠哉手写体 Fine30 {c} should draw with MathPen"
            );
        }
        let shenyun_bytes = std::fs::read(
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../assets/font_assets/神韵英子楷书.ttf"),
        )
        .unwrap();
        let shenyun = FontBook::load(&shenyun_bytes).unwrap();
        let shenyun_pen = MathPen::sample(&shenyun);
        assert!(
            shenyun_pen
                .operator(&shenyun, '⟼', 36., None)
                .unwrap()
                .is_some_and(|g| g.ink),
            "神韵英子楷书 Fine30 ⟼ should draw with MathPen"
        );
    }

    #[test]
    fn legacy_loose_gesture_skips_new_operator_characters() {
        let font_book = book("霞鹜文楷");
        let mut with_ops = loose_glyphs(&font_book);
        let mut without_ops = loose_glyphs(&font_book);
        with_ops.written_fine30 = false;
        without_ops.written_fine30 = false;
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
