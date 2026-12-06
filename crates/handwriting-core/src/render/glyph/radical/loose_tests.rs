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
fn written_root_enters_low_and_turns_back_into_a_single_rising_arm() {
    let book = book("李国夫手写体");
    let gs = loose_glyphs(&book);
    for size in [22., 44., 64.] {
        let height = (size * 1.1) as i32;
        let stem = gs.radical_stem(size, height, 100);
        let mut min_run = f32::INFINITY;
        let mut max_run = 0_f32;
        for hand in 0..4 {
            for entry in [-7, 1, 7] {
                let touch = PenGesture {
                    hand,
                    entry,
                    exit: -entry,
                };
                let old = gs.pen.root.quick_hook(size, 0, stem, -height..0, touch);
                let new = gs.loose_root_hook(size, 0, stem, -height..0, touch);
                let bottom = new
                    .iter()
                    .enumerate()
                    .max_by(|a, b| a.1.1.total_cmp(&b.1.1))
                    .unwrap()
                    .0;
                let (x, y) = new[bottom];
                assert!(new[..=bottom].windows(2).all(|p| p[0].1 <= p[1].1));
                assert!(new[bottom..].windows(2).all(|p| p[0].1 >= p[1].1));
                let lead = (x - new[0].0).hypot(y - new[0].1);
                let tap = (old[1].0 - old[0].0).hypot(old[1].1 - old[0].1);
                assert!(lead > tap * 1.35 && y - new[0].1 < height as f32 * 0.25);
                let last = new.last().unwrap();
                assert_eq!(last.1, -(height as f32));
                let run = (last.0 - x) / height as f32;
                min_run = min_run.min(run);
                max_run = max_run.max(run);
            }
        }
        assert!(min_run < 0.14 && max_run > 0.28);
    }
}

#[test]
fn shorthand_roots_start_with_one_low_touch_and_allow_a_level_roof() {
    let book = book("李国夫手写体");
    let mut gs = loose_glyphs(&book);
    // Earlier edits retain the original four roof profiles.
    gs.set_layout_version(crate::fine_edit::LayoutVersion::Fine15);
    let size = 48.;
    let stem = gs.radical_stem(size, 72, 144);
    let mut level = 0;
    let mut tilted = 0;
    for hand in 0..4 {
        let hand = PenGesture {
            hand,
            ..Default::default()
        };
        let hook = gs.pen.root.quick_hook(size, 0, stem, -72..0, hand);
        let foot = hook.iter().position(|p| p.1 == -1.).unwrap();
        let tap = hook[foot].1 - hook[0].1;
        assert_eq!(
            foot, 1,
            "a low pen touch has no preliminary rising shoulder"
        );
        assert!(tap <= size * 0.10 + 0.001);
        assert!(hook[foot].0 - hook[0].0 <= tap * 0.55);
        assert!(
            hook[foot..]
                .windows(2)
                .all(|p| p[1].0 >= p[0].0 && p[1].1 <= p[0].1)
        );
        assert!(hook.last().unwrap().0 - hook[foot].0 >= size * 0.27);

        let g = gs
            .radical_stroke(gs.root_pen(&[], size), 0, stem, -72..0, 200, Some(hand))
            .unwrap();
        let center_y = |x: i32| {
            let x = (x - g.left) as u32;
            let ys: Vec<_> = (0..g.mask.height())
                .filter(|&y| g.mask[(x, y)][0] >= 96)
                .collect();
            (*ys.first().unwrap() + *ys.last().unwrap()) as f32 * 0.5
        };
        // Sample the centerline between the joining turn and the round cap.
        let line: Vec<_> = (stem + 3..190).map(center_y).collect();
        let high = line.iter().copied().fold(f32::INFINITY, f32::min);
        let low = line.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        level += usize::from(low - high <= 0.5);
        tilted += usize::from(line[0] - line.last().unwrap() >= size * 0.12);
        // The end can drift gently, but should never curl back into a hook.
        let tail = &line[line.len() * 3 / 4..];
        let tail_high = tail.iter().copied().fold(f32::INFINITY, f32::min);
        assert!(tail.last().unwrap() - tail_high <= size * 0.045 + 0.5);
    }
    assert!(level >= 2);
    assert!(tilted >= 1);

    // The round caps mirror each other. Ink weight holds from start to end.
    let g = gs
        .pen
        .draw_shaped(96., 181., &[vec![(0., 0.), (180., 0.)]])
        .unwrap();
    let column_ink = |x: i32| -> u32 {
        (0..g.mask.height())
            .map(|y| u32::from(g.mask[((x - g.left) as u32, y)][0]))
            .sum()
    };
    for x in 0..=180 {
        assert_eq!(
            column_ink(x),
            column_ink(100),
            "uneven straight stroke at {x}"
        );
    }
    for x in g.left..0 {
        assert_eq!(column_ink(x), column_ink(180 - x));
    }
}

// Normalized alpha centroid in each column of the roof, away from the turn
// and the round cap. A rotated straight segment also has zero chord residual.
fn roof_residual(root: &Glyph, start: i32, end: i32) -> f32 {
    let centers: Vec<_> = (start..=end)
        .map(|x| {
            let x = (x - root.left) as u32;
            let (moment, ink) = (0..root.mask.height()).fold((0., 0.), |(m, a), y| {
                let w = f32::from(root.mask[(x, y)][0]);
                (m + y as f32 * w, a + w)
            });
            assert!(ink > 0., "gap in the roof at {x}");
            moment / ink
        })
        .collect();
    let slope = (centers.last().unwrap() - centers[0]) / (end - start) as f32;
    centers
        .iter()
        .enumerate()
        .map(|(i, y)| (y - (centers[0] + i as f32 * slope)).abs())
        .fold(0., f32::max)
}

#[test]
fn one_writers_long_roofs_can_settle_and_release_while_short_roofs_stay_quiet() {
    let font = book("李国夫手写体");
    let mut gs = Glyphs::with_parameters(
        &font,
        &Parameters {
            seed: 23,
            math_writing_style: MathWritingStyle::Loose,
            ..Default::default()
        },
    )
    .unwrap();
    let size = 46.;
    let stem = 32;
    let nib = gs.root_pen(&[Node::Char('x')], size);
    let mut long = Vec::new();
    let mut short = Vec::new();
    for unit in 0..32 {
        gs.begin_unit(unit);
        let gesture = gs.symbol_gesture('√');
        for (span, samples) in [(150, &mut long), (22, &mut short)] {
            let right = stem + span;
            let root = gs
                .radical_stroke(nib, 0, stem, -48..0, right, Some(gesture))
                .unwrap();
            samples.push(roof_residual(&root, stem + 2, right - 6));
        }
    }
    assert!(long.iter().any(|&v| v > 0.45), "{long:?}");
    assert!(long.iter().any(|&v| v < 0.25), "{long:?}");
    assert!(short.iter().all(|&v| v <= 0.35), "{short:?}");
}

#[test]
fn a_sweeping_roof_clears_a_long_overline_underneath() {
    use image::{GrayImage, Luma};
    use imageproc::region_labelling::{Connectivity, connected_components};
    let parts = |g: &Glyph| {
        let mask = GrayImage::from_fn(g.mask.width(), g.mask.height(), |x, y| {
            Luma([u8::from(g.mask[(x, y)][0] >= 96)])
        });
        *connected_components(&mask, Connectivity::Eight, Luma([0]))
            .iter()
            .max()
            .unwrap()
    };
    let book = book("李国夫手写体");
    let mut gs = loose_glyphs(&book);
    let body = [Node::Accent(vec![Node::Char('x'); 7], '\u{0305}')];
    let root = [Node::Radical(body.to_vec(), Vec::new())];
    for size in [18., 46.] {
        let n = parts(&gs.unit(&body, size, 0).unwrap());
        for i in 0..16 {
            let g = gs.unit(&root, size, i).unwrap();
            assert_eq!(parts(&g), n + 1, "roof touched the overline: {size}/{i}");
        }
    }
}

#[test]
fn loose_hooks_stay_connected_and_the_swept_roof_covers_short_and_long_bodies() {
    use image::Luma;
    use imageproc::region_labelling::{Connectivity, connected_components};
    for name in ["霞鹜文楷", "李国夫手写体", "青叶手写体"] {
        let book = book(name);
        let gs = loose_glyphs(&book);
        for size in [18_f32, 37., 64.] {
            for span in [0.75, 3., 8.] {
                for height in [0.8, 2.5] {
                    let top = -(size * height) as i32;
                    let stem = gs.radical_stem(size, -top, (size * span) as u32);
                    let right = stem + (size * span) as i32;
                    for variant in 0..4 {
                        let root = gs
                            .radical_stroke(
                                gs.root_pen(&[], size),
                                0,
                                stem,
                                top..0,
                                right,
                                Some(PenGesture {
                                    hand: variant,
                                    ..Default::default()
                                }),
                            )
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
                        // The root must span the radicand; its outgoing flick
                        // can lift within the reserved overhang at the right.
                        let body_end = right - (size * 0.09).round().max(2.) as i32;
                        let midline: Vec<_> = (stem..=body_end)
                            .map(|x| {
                                let x = (x - root.left) as u32;
                                let first =
                                    (0..ink.height()).find(|&y| ink[(x, y)][0] > 0).unwrap();
                                let last =
                                    (0..ink.height()).rfind(|&y| ink[(x, y)][0] > 0).unwrap();
                                (first + last) as f32 * 0.5
                            })
                            .collect();
                        let highest = midline.iter().copied().fold(f32::INFINITY, f32::min);
                        let lowest = midline.iter().copied().fold(f32::NEG_INFINITY, f32::max);
                        let swing = lowest - highest;
                        assert!(
                            swing <= size * 0.22 + 2.,
                            "{name}/{size}/{span}: excessive sweep {swing}"
                        );
                        // Measure real alpha coverage on the roof, including
                        // the last part of the stroke inside the radicand.
                        let from = stem + (size * span * 0.35) as i32;
                        let to = body_end - 1;
                        let mut roof_area = 0.;
                        for x in from..=to {
                            let x = (x - root.left) as u32;
                            roof_area += (0..root.mask.height())
                                .map(|y| f32::from(root.mask[(x, y)][0]) / 255.)
                                .sum::<f32>();
                        }
                        let dx = (to - from).max(1) as f32;
                        let dy = midline[(to - stem) as usize] - midline[(from - stem) as usize];
                        let width = roof_area / (to - from + 1) as f32 * dx / dx.hypot(dy);
                        assert!(
                            (width - gs.root_pen(&[], size).diameter).abs() < 0.18,
                            "{name}/{size}/{span}/{height}/{variant}: roof {width}"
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
fn loose_fractions_keep_one_continuous_rule_between_each_pair_of_operands() {
    for name in ["霞鹜文楷", "李国夫手写体"] {
        let book = book(name);
        let mut gs = loose_glyphs(&book);
        for size in [18., 22., 37., 44., 64.] {
            for (formula, bars, outer_index) in [
                ("(1)/(x)", 1, 0),
                ("(xxxxxxxx)/(x)", 1, 0),
                ("a/(b/c)", 2, 0),
                ("(a/b)/c", 2, 1),
                ("((x)/(x))/((x)/(x))", 3, 1),
            ] {
                let nodes = crate::text::parse(formula);
                for index in 0..8 {
                    let g = gs.unit(&nodes, size, index).unwrap();
                    // Every operand here occupies one band of ink. Blank rows
                    // must separate it from each neighboring fraction rule.
                    let rows: Vec<_> = (0..g.mask.height())
                        .filter(|&y| (0..g.mask.width()).any(|x| g.mask[(x, y)][0] >= 96))
                        .collect();
                    let bands: Vec<_> = rows.chunk_by(|a, b| *b == *a + 1).collect();
                    assert_eq!(bands.len(), bars * 2 + 1, "{name}/{size}: {formula}");
                    let mut spans = Vec::new();
                    for band in bands.iter().skip(1).step_by(2) {
                        let mut columns = (0..g.mask.width())
                            .filter(|&x| band.iter().any(|&y| g.mask[(x, y)][0] >= 96));
                        let left = columns.next().unwrap();
                        let right = columns.next_back().unwrap();
                        spans.push((left, right));
                        // Follow the ink across columns, including when the
                        // centreline moves into a neighboring raster row.
                        let mut previous: Option<(u32, u32)> = None;
                        for x in left..=right {
                            let mut ys = band.iter().copied().filter(|&y| g.mask[(x, y)][0] >= 96);
                            let first = ys.next().unwrap();
                            let last = ys.next_back().unwrap_or(first);
                            assert!((first..=last).all(|y| g.mask[(x, y)][0] >= 96));
                            if let Some((a, b)) = previous {
                                assert!(first <= b + 1 && a <= last + 1, "broken bar in {formula}");
                            }
                            previous = Some((first, last));
                        }
                        if size == 64. && right - left > 2 * size as u32 {
                            let pressure = |x| {
                                (band[0].saturating_sub(1)
                                    ..=(band[band.len() - 1] + 1).min(g.mask.height() - 1))
                                    .map(|y| u32::from(g.mask[(x, y)][0]))
                                    .sum::<u32>()
                            };
                            assert!(
                                (pressure(right - 2).abs_diff(pressure((left + right) / 2)) as f32)
                                    < 40. + 0.20 * gs.pen.thickness(size) * 255.,
                                "{name}/{size}/{index}: excessive change in pen width in {formula}"
                            );
                        }
                    }
                    let (outer_left, outer_right) = spans[outer_index];
                    let overhang = (size * 0.16).floor() as u32;
                    for (i, &(left, right)) in spans.iter().enumerate() {
                        if i != outer_index {
                            assert!(
                                outer_left + overhang <= left && right + overhang <= outer_right,
                                "{name}/{size}/{index}: {formula} has rule spans {spans:?}"
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn spaced_inline_division_retains_its_slash_in_loose_math() {
    let book = book("霞鹜文楷");
    let mut gs = loose_glyphs(&book);
    let g = gs.unit(&crate::text::parse("x / y"), 48., 0).unwrap();
    let columns: Vec<_> = (0..g.mask.width())
        .filter(|&x| (0..g.mask.height()).any(|y| g.mask[(x, y)][0] >= 96))
        .collect();
    let symbols: Vec<_> = columns.chunk_by(|a, b| *b == *a + 1).collect();
    assert_eq!(symbols.len(), 3);
    let slash = symbols[1];
    let top = |x| {
        (0..g.mask.height())
            .find(|&y| g.mask[(x, y)][0] >= 96)
            .unwrap()
    };
    assert!(top(slash[slash.len() / 3]) > top(slash[slash.len() * 2 / 3]) + 1);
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
            let top = body.top - (size * 0.09).round().max(2.) as i32;
            let height = (body.bottom() - top).max((size * 0.58).round() as i32);
            let body_x = offset
                + gs.radical_stem(size, height, body.mask.width())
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
