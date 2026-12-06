use super::*;
use crate::{FontBook, Parameters};
use std::{collections::HashSet, path::PathBuf};

fn book(name: &str) -> FontBook {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../assets/font_assets/{name}.ttf"));
    FontBook::new(&std::fs::read(path).unwrap(), &[]).unwrap()
}

fn loose_glyphs(book: &FontBook) -> Glyphs<'_> {
    Glyphs::with_parameters(
        book,
        &Parameters {
            math_writing_style: MathWritingStyle::Loose,
            ..Default::default()
        },
    )
    .unwrap()
}

#[test]
fn loose_hooks_stay_connected_and_the_swept_roof_covers_short_and_long_bodies() {
    use image::Luma;
    use imageproc::region_labelling::{Connectivity, connected_components};
    for name in ["霞鹜文楷", "李国夫手写体", "青叶手写体"] {
        let book = book(name);
        let gs = Glyphs::new(&book);
        for size in [18_f32, 37., 64.] {
            let stem = (size * 0.46).round().max(10.) as i32;
            for span in [0.75, 3., 8.] {
                let right = stem + (size * span) as i32;
                for height in [0.8, 2.5] {
                    let top = -(size * height) as i32;
                    for variant in [0, 3] {
                        let root = gs
                            .radical_stroke(size, 0, stem, top..0, right, Some(variant))
                            .unwrap();
                        let ink =
                            GrayImage::from_fn(root.mask.width(), root.mask.height(), |x, y| {
                                Luma([u8::from(root.mask[(x, y)][0] >= 96)])
                            });
                        let labels = connected_components(&ink, Connectivity::Eight, Luma([0]));
                        assert_eq!(
                            labels.as_raw().iter().max(),
                            Some(&1),
                            "{name}/{size}/{span}/{height}/{variant}"
                        );
                        // Check the full width, including the turn and the pen lift.
                        let midline: Vec<_> = (stem - 2..=right)
                            .map(|x| {
                                let x = (x - root.left) as u32;
                                let first =
                                    (0..ink.height()).find(|&y| ink[(x, y)][0] > 0).unwrap();
                                let last =
                                    (0..ink.height()).rfind(|&y| ink[(x, y)][0] > 0).unwrap();
                                (first + last) as f32 * 0.5
                            })
                            .collect();
                        let middle = midline[midline.len() / 2];
                        assert!(
                            midline[0] - middle >= 0.5,
                            "{name}/{size}/{span}: flat roof"
                        );
                        assert!(
                            midline[0] - middle <= size * 0.11 + 2.,
                            "{name}/{size}/{span}: excessive bow"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn loose_standalone_root_signs_keep_their_degrees_and_match_after_remeasurement() {
    let book = book("青叶手写体");
    let mut gs = loose_glyphs(&book);
    let mut neat = Glyphs::new(&book);
    for size in [18., 36., 72.] {
        let mut masks = HashSet::new();
        for sign in ['√', '∛', '∜'] {
            let nodes = crate::text::parse(&sign.to_string());
            assert!(matches!(nodes.as_slice(), [Node::Char(c)] if *c == sign));
            let loose = gs.unit(&nodes, size, 5).unwrap();
            assert_ne!(loose.mask, neat.unit(&nodes, size, 5).unwrap().mask);
            assert_eq!(loose.mask, gs.unit(&nodes, size, 5).unwrap().mask);
            assert!(
                masks.insert(loose.mask.into_raw()),
                "degree missing: {sign}/{size}"
            );
        }
    }
}

#[test]
fn loose_fraction_sweep_leaves_clear_rows_on_both_sides() {
    let book = book("霞鹜文楷");
    let mut gs = loose_glyphs(&book);
    for size in [18., 37., 64.] {
        let x = gs.glyph('x', size).unwrap();
        let axis = (x.top + x.bottom()) / 2;
        for formula in ["(1)/(x)", "(abcde1234)/(1234abcde)"] {
            for index in 0..4 {
                let g = gs.unit(&crate::text::parse(formula), size, index).unwrap();
                let row_clear = |world_y: i32| {
                    let y = (world_y - g.top) as u32;
                    (0..g.mask.width()).all(|x| g.mask[(x, y)][0] < 96)
                };
                let pen_and_gap = (gs.pen.thickness(size) / 2.).ceil() as i32
                    + (size * 0.08).round().max(2.) as i32;
                assert!(
                    (axis - pen_and_gap..axis).any(row_clear),
                    "{formula}/{size}: numerator touched"
                );
                assert!(
                    (axis + 1..=axis + pen_and_gap).any(row_clear),
                    "{formula}/{size}: denominator touched"
                );
            }
        }
    }
}

#[test]
fn loose_nested_and_indexed_roots_keep_the_body_ink_below_the_outer_roof() {
    let book = book("李国夫手写体");
    for size in [18_f32, 24., 40., 72.] {
        for expression in ["∛(√((a)/(b)))", "√(√(√(xy)))", "√((dx)/(sin²x))"] {
            let formula = crate::text::parse(expression);
            let [crate::text::Node::Radical(body_nodes, index)] = formula.as_slice() else {
                panic!("missing radical")
            };
            let mut gs = loose_glyphs(&book);
            gs.begin_unit(4);
            let body = gs.sequence(body_nodes, size).unwrap();
            let idx = gs
                .sequence(index, (size * 0.46).round().max(8.).min(size))
                .unwrap();
            let offset = if index.is_empty() {
                0
            } else {
                (idx.mask.width() as i32 - (size * 0.16).round() as i32).max(0)
            };
            let root = gs.unit(&formula, size, 4).unwrap();
            let body_x = offset
                + (size * 0.46).round().max(10.) as i32
                + (size * 0.04).round().max(1.) as i32
                - root.left;
            for x in 0..body.mask.width() {
                let Some(y) = (0..body.mask.height()).find(|&y| body.mask[(x, y)][0] >= 96) else {
                    continue;
                };
                let rx = (body_x + x as i32) as u32;
                let ry = (y as i32 + body.top - root.top) as u32;
                assert!(root.mask[(rx, ry)][0] >= 96, "radicand moved");
                assert!(
                    root.mask[(rx, ry - 1)][0] < 96,
                    "{expression}/{size}: roof touches body"
                );
                assert!(
                    (0..ry - 1).any(|y| root.mask[(rx, y)][0] >= 96),
                    "{expression}/{size}: roof incomplete"
                );
            }
        }
    }
}
