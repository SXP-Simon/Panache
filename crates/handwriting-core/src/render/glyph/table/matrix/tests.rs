use super::*;
use crate::{Parameters, render::glyph::tests::book, text};
use image::{GrayImage, Luma};
use imageproc::region_labelling::{Connectivity, connected_components};
use std::collections::HashSet;

const KINDS: [TableKind; 7] = [
    TableKind::Brackets,
    TableKind::Parentheses,
    TableKind::Braces,
    TableKind::Determinant,
    TableKind::Norm,
    TableKind::Cases,
    TableKind::RightCases,
];

fn components(mask: &GrayImage) -> usize {
    let binary = GrayImage::from_fn(mask.width(), mask.height(), |x, y| {
        Luma([if mask[(x, y)][0] >= 32 { 255 } else { 0 }])
    });
    connected_components(&binary, Connectivity::Eight, Luma([0]))
        .pixels()
        .map(|pixel| pixel[0])
        .filter(|label| *label != 0)
        .collect::<HashSet<_>>()
        .len()
}

#[test]
fn handwritten_delimiters_keep_connected_pairs_and_clear_the_cells() {
    for font in ["云烟体", "李国夫手写体", "霞鹜文楷"] {
        let book = book(font);
        for style in [MathWritingStyle::Neat, MathWritingStyle::Loose] {
            let params = Parameters {
                math_writing_style: style,
                seed: 23,
                ..Parameters::default()
            };
            let mut glyphs = Glyphs::with_parameters(&book, &params).unwrap();
            glyphs.written_math = true;
            for size in [8., 12., 33., 72.] {
                let width = (size * 3.) as i32;
                let height = (size * 3.5) as i32;
                for kind in KINDS {
                    let (inset, glyph) = glyphs
                        .handwritten_delimiters(kind, width, height, size)
                        .unwrap();
                    let expected = match kind {
                        TableKind::Cases | TableKind::RightCases => 1,
                        TableKind::Norm => 4,
                        _ => 2,
                    };
                    assert_eq!(
                        components(&glyph.mask),
                        expected,
                        "{font} {style:?} {kind:?} {size}"
                    );
                    assert!(
                        glyph.mask.height() >= height as u32,
                        "{kind:?}: missing endpoint"
                    );
                    for (x, _, pixel) in glyph.mask.enumerate_pixels() {
                        let x = x as i32 + glyph.left;
                        if pixel[0] > 16 {
                            let outside = match kind {
                                TableKind::Cases => x < inset,
                                TableKind::RightCases => x > width,
                                _ => x < inset || x > inset + width,
                            };
                            assert!(
                                outside,
                                "{font} {kind:?} {size}: delimiter touches a cell at {x}"
                            );
                        }
                    }
                    if kind == TableKind::Brackets {
                        let y = (height / 2 - glyph.top) as u32;
                        let ink: f32 = (0..glyph.mask.width())
                            .filter(|x| *x as i32 + glyph.left < inset)
                            .map(|x| f32::from(glyph.mask[(x, y)][0]) / 255.)
                            .sum();
                        let pen = glyphs.pen.thickness(size);
                        assert!(
                            ink > pen * 0.5 && ink < pen * 1.8,
                            "{font} {style:?} {size}: {ink} vs font nib {pen}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn right_cases_points_right_and_collapses_empty_second_column() {
    let book = book("霞鹜文楷");
    let params = Parameters {
        math_writing_style: MathWritingStyle::Neat,
        seed: 23,
        ..Parameters::default()
    };
    let (width, height, size) = (120, 140, 36.);
    let mut glyphs = Glyphs::with_parameters(&book, &params).unwrap();
    glyphs.written_math = true;
    let (inset, glyph) = glyphs
        .handwritten_delimiters(TableKind::RightCases, width, height, size)
        .unwrap();
    let nib_pad = glyphs.pen.thickness(size) + 4.;
    assert!(
        glyph.advance >= (width + inset) as f32
            && glyph.advance <= (width + inset) as f32 + nib_pad,
        "unexpected RightCases advance {} for width={width} inset={inset} nib_pad={nib_pad}",
        glyph.advance
    );
    assert!(glyph.advance < (width + inset * 2) as f32);
    let max_x_in = |y_min: u32, y_max: u32| -> i32 {
        glyph
            .mask
            .enumerate_pixels()
            .filter(|(_, y, p)| p[0] > 16 && *y >= y_min && *y <= y_max)
            .map(|(x, _, _)| x as i32 + glyph.left)
            .max()
            .expect("expected right brace ink")
    };
    let mid = (height / 2 - glyph.top) as u32;
    let top_curl = (2 - glyph.top).max(0) as u32;
    let bot_curl = (height - 2 - glyph.top).max(0) as u32;
    assert!(max_x_in(mid.saturating_sub(2), mid + 2) > max_x_in(top_curl, top_curl + 4));
    assert!(
        max_x_in(mid.saturating_sub(2), mid + 2) > max_x_in(bot_curl.saturating_sub(4), bot_curl)
    );

    let (plain_inset, strokes) = delimiters(TableKind::RightCases, width, height, size);
    assert_eq!(strokes.len(), 1);
    let points = &strokes[0].0;
    assert!(points.iter().all(|(x, _)| *x > width));
    let (mid_x, mid_y) = *points.iter().max_by_key(|(x, _)| *x).unwrap();
    let end_x = points.first().unwrap().0;
    assert_eq!(mid_y, height / 2);
    assert!(
        mid_x > end_x,
        "plain right brace tip must point right: {mid_x} vs {end_x}"
    );
    assert_eq!(mid_x, width + plain_inset);

    let one_parsed = text::parse("⟦ rcases: x=1  \"\" ; y=2  \"\" ⟧");
    let [crate::text::Node::Table(one_col)] = one_parsed.as_slice() else {
        panic!("expected 1-col rcases table");
    };
    let two_parsed = text::parse("⟦ rcases: x=1  a ; y=2  b ⟧");
    let [crate::text::Node::Table(two_col)] = two_parsed.as_slice() else {
        panic!("expected 2-col rcases table");
    };
    let one = glyphs.table(one_col, size, 0).unwrap();
    let two = glyphs.table(two_col, size, 0).unwrap();
    assert!(one.advance < two.advance);
}

#[test]
fn delimiter_touches_replay_without_consuming_other_mathematical_hands() {
    let book = book("李国夫手写体");
    let params = Parameters {
        math_writing_style: MathWritingStyle::Loose,
        seed: 19,
        ..Parameters::default()
    };
    let mut glyphs = Glyphs::with_parameters(&book, &params).unwrap();
    let mut plain = Glyphs::with_parameters(&book, &params).unwrap();
    glyphs.begin_unit(7);
    plain.begin_unit(7);
    let (_, first) = glyphs
        .handwritten_delimiters(TableKind::Brackets, 100, 130, 40.)
        .unwrap();
    let mut masks = HashSet::from([first.mask.as_raw().clone()]);
    for _ in 0..7 {
        let (_, next) = glyphs
            .handwritten_delimiters(TableKind::Brackets, 100, 130, 40.)
            .unwrap();
        masks.insert(next.mask.into_raw());
    }
    assert!(masks.len() > 1);
    assert_eq!(glyphs.symbol_gesture('∫'), plain.symbol_gesture('∫'));
    assert_eq!(glyphs.box_index, plain.box_index);
    glyphs.begin_unit(7);
    let (_, replay) = glyphs
        .handwritten_delimiters(TableKind::Brackets, 100, 130, 40.)
        .unwrap();
    assert_eq!(first.mask, replay.mask);
    assert_eq!(
        (first.left, first.top, first.advance),
        (replay.left, replay.top, replay.advance)
    );
}

#[test]
fn neat_and_loose_delimiters_have_distinct_ink_and_quiet_neat_shapes_are_stable() {
    let book = book("云烟体");
    let mut neat = Glyphs::new(&book);
    let mut loose = Glyphs::with_parameters(
        &book,
        &Parameters {
            math_writing_style: MathWritingStyle::Loose,
            ..Parameters::default()
        },
    )
    .unwrap();
    for kind in KINDS {
        let (_, a) = neat.handwritten_delimiters(kind, 100, 130, 40.).unwrap();
        let (_, b) = loose.handwritten_delimiters(kind, 100, 130, 40.).unwrap();
        assert_ne!(a.mask, b.mask, "{kind:?}");
        neat.pen.seed = neat.pen.seed.wrapping_add(101);
        let (_, replay) = neat.handwritten_delimiters(kind, 100, 130, 40.).unwrap();
        assert_eq!(a.mask, replay.mask, "quiet {kind:?}");
    }
}

#[test]
fn matrix_content_is_unchanged_when_the_delimiter_pen_is_enabled() {
    let book = book("云烟体");
    for source in [
        "⟦ bmatrix: 1  2 ; 3  4 ⟧",
        "⟦ pmatrix: a  b ; c  d ⟧",
        "⟦ cases: x  x>0 ; -x  x≤0 ⟧",
    ] {
        let nodes = text::parse(source);
        let [text::Node::Table(table)] = nodes.as_slice() else {
            panic!("{source}")
        };
        let mut plain_table = table.clone();
        plain_table.kind = TableKind::Matrix;
        let mut old = Glyphs::new(&book);
        let mut written = Glyphs::new(&book);
        written.written_math = true;
        let expected = old.table(&plain_table, 33., 0).unwrap();
        let actual = written.table(&plain_table, 33., 0).unwrap();
        assert_eq!(
            expected.mask, actual.mask,
            "unbracketed body must keep its ink"
        );
        let bounded = written.table(table, 33., 0).unwrap();
        assert!(bounded.mask.width() > actual.mask.width());
    }
}

#[test]
fn existing_sweeps_preserve_delimiter_endpoints_and_parallel_norm_strokes() {
    for size in [8.0_f32, 33., 72.] {
        let width = (size * 0.25).max(6.);
        for height in [size, size * 8.] {
            for hand in 0..4 {
                let touch = crate::render::glyph::PenGesture {
                    hand,
                    entry: -7,
                    exit: 7,
                };
                let mut motion = vec![(0., 0.)];
                touch.extend_rule(&mut motion, height, size, true);
                let mut paths = written_paths(TableKind::Norm, width, height, size, false);
                follow_shaft(&mut paths, &mut motion, height, width * 0.18);
                for (a, b) in paths[0].iter().zip(&paths[1]) {
                    assert!((b.0 - a.0 - width * 0.5).abs() < 0.001);
                    assert_eq!(a.1, b.1);
                }
                assert_eq!(paths[0].first().unwrap(), &(0., 0.));
                assert_eq!(paths[0].last().unwrap(), &(0., height));
                assert!(paths[0].iter().all(|p| p.0.abs() <= width * 0.181));
            }
        }
    }
}
