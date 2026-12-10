use super::*;
use crate::{Parameters, render::glyph::tests::book};
use image::{GrayImage, Luma};
use imageproc::region_labelling::{Connectivity, connected_components};

fn components(glyph: &Glyph) -> GrayImage {
    GrayImage::from_fn(glyph.mask.width(), glyph.mask.height(), |x, y| {
        Luma([u8::from(glyph.mask[(x, y)][0] >= 32)])
    })
}

#[test]
fn quiet_rules_carry_one_coherent_long_stroke_but_leave_short_rules_level() {
    let font = book("云烟体");
    let mut glyphs = Glyphs::new(&font);
    glyphs.written_math = true;
    for size in [18_f32, 32., 48., 72.] {
        for joined in [false, true] {
            let initial = if joined {
                vec![(-1., 1.), (0., 0.)]
            } else {
                vec![(0., 0.)]
            };
            let start = initial.len() - 1;
            let mut short = initial.clone();
            glyphs.neat_rule(&mut short, size * 0.5, size, '√');
            assert!(short[start..].iter().all(|point| point.1 == 0.));
            assert_eq!(short.last().unwrap().0, size * 0.5);

            let mut long = initial.clone();
            glyphs.neat_rule(&mut long, size * 4., size, '√');
            let carriage = &long[start..];
            assert!(carriage.windows(2).all(|pair| pair[0].0 < pair[1].0));
            let low = carriage
                .iter()
                .enumerate()
                .min_by(|a, b| a.1.1.total_cmp(&b.1.1))
                .unwrap()
                .0;
            // One broad settling/release trajectory, without oscillations or a
            // succession of tiny waves inserted along a straight rule.
            assert!(
                carriage[..=low]
                    .windows(2)
                    .all(|pair| pair[0].1 >= pair[1].1)
            );
            assert!(
                carriage[low..]
                    .windows(2)
                    .all(|pair| pair[0].1 <= pair[1].1)
            );
            let end = *carriage.last().unwrap();
            let residual = carriage
                .iter()
                .map(|&(x, y)| (y - end.1 * x / end.0).abs())
                .fold(0_f32, f32::max);
            assert!(
                residual > size * 0.01,
                "{size}/{joined}: the gesture collapsed into a straight chord"
            );
            assert!(
                residual < size * 0.06,
                "{size}/{joined}: neat writing became exaggerated"
            );
            if !joined {
                let clearance = (size * 0.08).round().max(2.) - 1.5;
                assert!(
                    carriage
                        .iter()
                        .all(|point| point.1.abs() <= clearance + 0.001)
                );
            }
            glyphs.begin_unit(37);
            let mut replay = initial;
            glyphs.neat_rule(&mut replay, size * 4., size, '√');
            assert_eq!(
                long, replay,
                "zero-perturb writing must keep its fixed gesture"
            );
        }
    }
}

#[test]
fn neat_roots_keep_the_sampled_hook_and_one_connected_pen_at_small_and_tall_sizes() {
    for name in ["云烟体", "李国夫手写体", "霞鹜文楷", "霞鹜漫黑"] {
        let font = book(name);
        let mut glyphs = Glyphs::with_parameters(
            &font,
            &Parameters {
                perturb_x_sigma: 0.,
                perturb_y_sigma: 0.,
                perturb_theta_sigma: 0.,
                ..Parameters::default()
            },
        )
        .unwrap();
        glyphs.written_math = true;
        let mut changed = false;
        for size in [12_f32, 18., 24., 46., 72.] {
            for factor in [0.8, 2.4] {
                let height = (size * factor).round() as i32;
                let stem = glyphs.radical_stem(size, height, 120);
                let right = stem + (size * 3.).round() as i32;
                let pen = glyphs.root_pen(&[Node::Char('x')], size);
                let root = glyphs
                    .radical_stroke(pen, 0, stem, -height..0, right, None)
                    .unwrap();
                let labels =
                    connected_components(&components(&root), Connectivity::Eight, Luma([0]));
                assert_eq!(
                    labels.iter().max(),
                    Some(&1),
                    "{name}/{size}/{height}: disconnected root"
                );
                assert!(root.right() as f32 <= root.advance.ceil() + 1.);
                assert!(root.mask.height() < (height as f32 + size * 0.2 + 8.) as u32);
                let sampled = glyphs.pen.root.neat_hook(0, stem, -height, 0);
                let path =
                    glyphs
                        .pen
                        .root
                        .rounded_neat_hook(size, 0, stem, -height..0, Some(right));
                assert_eq!(path[0], sampled[0], "retain the font's entry point");
                assert!(path.iter().all(|p| p.0 >= sampled[0].0 - 0.01));
                let foot = path.iter().map(|p| p.1).fold(f32::NEG_INFINITY, f32::max);
                assert!(
                    (-1. - foot).abs() <= size * 0.02 + 0.01,
                    "retain the low reversal"
                );
                glyphs.written_math = false;
                let old = glyphs
                    .radical_stroke(pen, 0, stem, -height..0, right, None)
                    .unwrap();
                changed |= root.mask != old.mask;
                assert_eq!(root.advance, old.advance);
                glyphs.written_math = true;
            }
        }
        assert!(changed, "{name}: quiet writing still uses the old polygon");
    }
}

#[test]
fn new_neat_roofs_and_fraction_bodies_replay_without_touching_other_hands() {
    let font = book("云烟体");
    for style in [MathWritingStyle::Neat, MathWritingStyle::Loose] {
        let params = Parameters {
            math_writing_style: style,
            seed: 23,
            ..Parameters::default()
        };
        let mut current = Glyphs::with_parameters(&font, &params).unwrap();
        let mut old = Glyphs::with_parameters(&font, &params).unwrap();
        current.written_math = true;
        for size in [18., 24., 46.] {
            for formula in [
                "√((2s)/(a))",
                "√(√((a)/(b)))",
                "∛(√(x^{2}+y^{2}))",
                "x^{√((1)/(x))}",
                "√(abcdefghijklmnop)",
            ] {
                let nodes = crate::text::parse(formula);
                for slot in [0, 1, 17] {
                    let glyph = current.unit(&nodes, size, slot).unwrap();
                    let legacy = old.unit(&nodes, size, slot).unwrap();
                    assert_eq!(
                        current.symbol_gesture('ξ'),
                        old.symbol_gesture('ξ'),
                        "{style:?}/{formula}: consumed another symbol's stream"
                    );
                    if style == MathWritingStyle::Loose {
                        assert_eq!(glyph.mask, legacy.mask);
                    }
                    assert!(glyph.mask.width() > 0 && glyph.mask.height() > 0);
                    assert!(glyph.advance >= glyph.right() as f32);
                    let replay = current.unit(&nodes, size, slot).unwrap();
                    assert_eq!(
                        (glyph.left, glyph.top, glyph.advance, glyph.mask),
                        (replay.left, replay.top, replay.advance, replay.mask)
                    );
                }
            }
        }
    }
}

#[test]
fn quiet_nested_roofs_have_separate_continuous_ink() {
    let font = book("霞鹜文楷");
    let mut glyphs = Glyphs::new(&font);
    glyphs.written_math = true;
    for size in [18., 24., 46.] {
        let inner = glyphs
            .unit(&crate::text::parse("√((a)/(b))"), size, 0)
            .unwrap();
        let root = glyphs
            .unit(&crate::text::parse("√(√((a)/(b)))"), size, 0)
            .unwrap();
        let ink = GrayImage::from_fn(root.mask.width(), root.mask.height(), |x, y| {
            Luma([u8::from(root.mask[(x, y)][0] >= 96)])
        });
        let labels = connected_components(&ink, Connectivity::Eight, Luma([0]));
        let nib = glyphs.root_pen(&[Node::Char('x')], size).diameter;
        let gap = (size * 0.09).round().max(2.) as i32;
        let outer_stem =
            glyphs.radical_stem(size, inner.mask.height() as i32 + gap, inner.mask.width());
        let body_x = outer_stem + (size * 0.04).round().max(1.) as i32 - inner.left;
        let inner_stem = glyphs.radical_stem(size, inner.mask.height() as i32, inner.mask.width());
        // Locate the inner roof independently. Its round terminal can have
        // nonzero ink below the separation threshold; it is not carriage ink.
        let inner_right = inner
            .mask
            .enumerate_pixels()
            .filter(|(_, _, pixel)| pixel[0] >= 96)
            .map(|(x, _, _)| inner.left + x as i32)
            .max()
            .unwrap();
        let cap = (nib * 0.5).ceil() as i32 + 1;
        let start = inner_stem + (size * 0.12).ceil() as i32;
        let end = inner_right - cap;
        assert!(
            end - start >= (size * 0.3).ceil() as i32,
            "{size}: insufficient common roof carriage, {start}..{end}"
        );
        let mut pair = None;
        for x in start..end {
            let inner_x = (x - inner.left) as u32;
            let inner_y = (0..inner.mask.height())
                .find(|&y| inner.mask[(inner_x, y)][0] >= 96)
                .expect("inner roof must cover every carriage column");
            let column = (body_x + x - root.left) as u32;
            let inner_row = (inner.top + inner_y as i32 - root.top) as u32;
            let inner_label = labels[(column, inner_row)][0];
            assert_ne!(inner_label, 0, "{size}: inner roof disappeared at {x}");
            let outer_row = (0..inner_row)
                .find(|&y| labels[(column, y)][0] != 0)
                .expect("outer roof must cover the same carriage column");
            let outer = labels[(column, outer_row)][0];
            assert_ne!(outer, inner_label, "{size}: nested roofs touch at {x}");
            assert!(
                (outer_row + 1..inner_row).any(|y| labels[(column, y)][0] == 0),
                "{size}: no clear row between roofs at {x}"
            );
            if let Some(previous) = pair {
                assert_eq!(previous, (outer, inner_label));
            }
            pair = Some((outer, inner_label));
        }
        assert!(pair.is_some());
    }
}
