use super::*;
use crate::text;
use std::{collections::VecDeque, path::PathBuf, sync::OnceLock};

mod set_symbols;

pub(super) fn book(name: &str) -> FontBook {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../assets/font_assets/{name}.ttf"));
    FontBook::new(&std::fs::read(path).unwrap(), &[]).unwrap()
}

pub(super) fn loose_glyphs(book: &FontBook) -> Glyphs<'_> {
    Glyphs::with_parameters(
        book,
        &Parameters {
            math_writing_style: crate::MathWritingStyle::Loose,
            ..Default::default()
        },
    )
    .unwrap()
}

pub(super) fn books() -> &'static [FontBook] {
    static BOOKS: OnceLock<Vec<FontBook>> = OnceLock::new();
    BOOKS.get_or_init(|| {
        ["云烟体", "李国夫手写体"]
            .iter()
            .map(|name| book(name))
            .collect()
    })
}
#[test]
fn arrow_shaft_stretches_under_longer_labels() {
    let mut gs = Glyphs::new(&books()[0]);
    let ink_span_at_axis = |g: &Glyph, axis: i32| {
        let xs: Vec<_> = (0..g.mask.width())
            .filter(|&x| (axis - 2..=axis + 2).any(|y| g.mask[(x, (y - g.top) as u32)][0] >= 128))
            .collect();
        xs.last().unwrap() - xs.first().unwrap()
    };
    let axis = {
        let x = gs.glyph('x', 40.).unwrap();
        (x.top + x.bottom()) / 2
    };
    let mut arrow = |source: &str| gs.sequence(&text::parse(source), 40.).unwrap();
    let short = arrow("⟦ arrow: -> ; above=Δ ⟧");
    let long = arrow("⟦ arrow: -> ; above=high temperature ⟧");
    assert!(long.mask.width() > short.mask.width());
    assert!(ink_span_at_axis(&long, axis) > ink_span_at_axis(&short, axis));

    let mut loose = loose_glyphs(&books()[0]);
    for kind in ["rev<=>", "|->", "hook->", "<-hook", "=="] {
        let s_src = format!("⟦ arrow: {kind} ; above=Δ ⟧");
        let l_src = format!("⟦ arrow: {kind} ; above=high temperature ⟧");
        let s = arrow(&s_src);
        let l = arrow(&l_src);
        assert!(l.mask.width() > s.mask.width(), "{kind}");
        assert!(s.ink && l.ink, "{kind} must produce ink");
        assert!(
            ink_span_at_axis(&l, axis) > ink_span_at_axis(&s, axis),
            "{kind} shaft did not stretch"
        );
        let lg = loose
            .sequence(
                &text::parse(&format!("⟦ arrow: {kind} ; above=k₁ ; below=k₋₁ ⟧")),
                40.,
            )
            .unwrap();
        assert!(lg.ink && lg.mask.width() > 0, "{kind} loose mode failed");
    }
}

#[test]
fn frames_and_annotations_surround_the_same_baseline_ink() {
    let mut gs = Glyphs::new(&books()[0]);
    let body = gs.sequence(&text::parse("Ag"), 40.).unwrap();
    for (source, boxed) in [
        ("⟦ box: Ag ⟧", true),
        ("⟦ box[dashed]: Ag ⟧", true),
        ("⟦ box[double]: Ag ⟧", true),
        ("⟦ stack: Ag ; above=longer ; below=g ⟧", false),
    ] {
        let g = gs.sequence(&text::parse(source), 40.).unwrap();
        assert!(
            g.top < body.top && g.bottom() > body.bottom(),
            "{source}: {}..{} must surround {}..{}",
            g.top,
            g.bottom(),
            body.top,
            body.bottom()
        );
        let x = (0..=g.mask.width() - body.mask.width())
            .find(|&x| {
                body.mask
                    .enumerate_pixels()
                    .all(|(dx, dy, p)| g.mask[(x + dx, (body.top - g.top) as u32 + dy)] == *p)
            })
            .expect("body ink must remain on its baseline");
        if boxed {
            assert!(x > 0 && x + body.mask.width() < g.mask.width());
        } else {
            assert!(x.abs_diff((g.mask.width() - body.mask.width()) / 2) <= 1);
        }
    }
}

#[test]
fn written_boxes_keep_the_body_and_their_distinct_stroke_patterns() {
    use imageproc::region_labelling::{Connectivity, connected_components};

    for name in ["云烟体", "李国夫手写体", "霞鹜文楷"] {
        let font = book(name);
        let params = Parameters {
            perturb_x_sigma: 1.,
            perturb_y_sigma: 1.,
            perturb_theta_sigma: 0.025,
            ..Parameters::default()
        };
        let mut gs = Glyphs::with_parameters(&font, &params).unwrap();
        gs.written_boxes = true;
        for size in [12., 40., 70., 124.] {
            let body_nodes = text::parse("Ag²");
            let body = gs.unit(&body_nodes, size, 0).unwrap();
            for (source, loops) in [
                ("⟦ box: Ag² ⟧", Some(1)),
                ("⟦ box[dashed]: Ag² ⟧", None),
                ("⟦ box[double]: Ag² ⟧", Some(2)),
            ] {
                let mut frame = gs.unit(&text::parse(source), size, 3).unwrap();
                assert!(frame.advance >= frame.right() as f32);
                assert!(frame.top < body.top && frame.bottom() > body.bottom());
                let y = (body.top - frame.top) as u32;
                let x = (1..frame.mask.width() - body.mask.width())
                    .find(|&x| {
                        body.mask
                            .enumerate_pixels()
                            .all(|(dx, dy, p)| frame.mask[(x + dx, y + dy)] == *p)
                    })
                    .unwrap_or_else(|| panic!("body changed for {name}/{size}/{source}"));
                for dy in 0..body.mask.height() {
                    for dx in 0..body.mask.width() {
                        frame.mask[(x + dx, y + dy)] = Luma([0]);
                    }
                }
                let visible =
                    GrayImage::from_fn(frame.mask.width(), frame.mask.height(), |x, y| {
                        Luma([u8::from(frame.mask[(x, y)][0] >= 64)])
                    });
                let components = connected_components(&visible, Connectivity::Eight, Luma([0]));
                let count = components.pixels().map(|p| p[0]).max().unwrap();
                if let Some(loops) = loops {
                    assert_eq!(count, loops, "{name}/{size}/{source}");
                } else {
                    assert!(count >= 4, "dashes merged for {name}/{size}: {count}");
                }
            }
        }
    }
}

#[test]
fn written_boxes_vary_by_position_and_replay_without_changing_symbol_touches() {
    let font = &books()[0];
    let params = Parameters {
        seed: 23,
        math_writing_style: crate::MathWritingStyle::Loose,
        ..Parameters::default()
    };
    // The digits are position-invariant, so only the border can change the mask.
    let nodes = text::parse("⟦ box: 0.25 ⟧");
    let mut legacy = Glyphs::with_parameters(font, &params).unwrap();
    let mut written = Glyphs::with_parameters(font, &params).unwrap();
    written.written_boxes = true;
    let mut samples = Vec::new();
    for index in [0, 5, 12, 43] {
        let previous = legacy.unit(&nodes, 46., index).unwrap();
        let current = written.unit(&nodes, 46., index).unwrap();
        assert_ne!(previous.mask, current.mask);
        samples.push((index, current));
    }
    assert!(
        samples
            .windows(2)
            .any(|pair| pair[0].1.mask != pair[1].1.mask)
    );
    let mut replay = Glyphs::with_parameters(font, &params).unwrap();
    replay.written_boxes = true;
    for (index, expected) in samples.into_iter().rev() {
        let actual = replay.unit(&nodes, 46., index).unwrap();
        assert_eq!(
            (actual.left, actual.top, actual.advance),
            (expected.left, expected.top, expected.advance)
        );
        assert_eq!(actual.mask, expected.mask);
    }

    let mixed = text::parse("⟦ box: ⟦ box[double]: 0.25 ⟧ ⟧ ⟦ box: √(ξ) ⟧");
    legacy.unit(&mixed, 46., 12).unwrap();
    written.unit(&mixed, 46., 12).unwrap();
    assert_eq!(legacy.symbol_gesture('ξ'), written.symbol_gesture('ξ'));
}

#[test]
fn written_boxes_keep_a_fixed_curve_with_zero_perturbation() {
    let nodes = text::parse("⟦ box: 0.25 ⟧");
    let mut glyphs = Glyphs::new(&books()[0]);
    let legacy = glyphs.unit(&nodes, 70., 0).unwrap();
    glyphs.written_boxes = true;
    let quiet = glyphs.unit(&nodes, 70., 0).unwrap();
    assert_ne!(quiet.mask, legacy.mask);
    glyphs.pen.seed = 23;
    assert_eq!(quiet.mask, glyphs.unit(&nodes, 70., 12).unwrap().mask);
}

#[test]
fn logical_negation_is_a_continuous_bar_and_right_leg_in_handwritten_fonts() {
    for name in ["云烟体", "华阳手写体", "李国夫手写体", "霞鹜文楷"] {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../assets/font_assets/{name}.ttf"));
        let book = FontBook::new(&std::fs::read(path).unwrap(), &[]).unwrap();
        for size in [18., 36., 72., 124.] {
            let mut gs = Glyphs::new(&book);
            let glyph = gs.glyph('¬', size).unwrap();
            let mask = &glyph.mask;
            assert!(glyph.top < 0 && glyph.bottom() < 0);
            assert!((0..mask.height()).any(|y| {
                (0..mask.width()).filter(|x| mask[(*x, y)][0] > 0).count()
                    >= mask.width() as usize * 9 / 10
            }));
            assert!(
                (mask.width() / 2..mask.width())
                    .any(|x| (0..mask.height()).all(|y| mask[(x, y)][0] > 0))
            );
            let ink: Vec<_> = mask
                .enumerate_pixels()
                .filter(|(_, _, p)| p[0] > 0)
                .map(|(x, y, _)| (x, y))
                .collect();
            let mut seen = std::collections::HashSet::from([ink[0]]);
            let mut queue = VecDeque::from([ink[0]]);
            while let Some((x, y)) = queue.pop_front() {
                for (nx, ny) in [
                    (x as i32 - 1, y as i32),
                    (x as i32 + 1, y as i32),
                    (x as i32, y as i32 - 1),
                    (x as i32, y as i32 + 1),
                ] {
                    if nx >= 0
                        && ny >= 0
                        && nx < mask.width() as i32
                        && ny < mask.height() as i32
                        && mask[(nx as u32, ny as u32)][0] > 0
                        && seen.insert((nx as u32, ny as u32))
                    {
                        queue.push_back((nx as u32, ny as u32));
                    }
                }
            }
            assert_eq!(
                seen.len(),
                ink.len(),
                "negation must remain one connected stroke"
            );
            assert_eq!(gs.glyph('¬', size).unwrap().mask, *mask);
            assert!(glyph.advance >= glyph.right() as f32);
        }
    }
}
#[test]
fn distribution_table_has_two_dimensional_handwritten_ink_and_continuous_rules() {
    for book in books() {
        for size in [24., 40., 64.] {
            let mut gs = Glyphs::new(book);
            for source in [
                "⟦ X | 0  1  2  3 ; ── ; P | (8)/(15)  (4)/(15)  (2)/(15)  (1)/(15) ⟧",
                "⟦ Y | 1  2  3 ; ── ; P | ⅓  ⅓  ⅓ ⟧",
            ] {
                let parsed = text::parse(source);
                assert!(matches!(parsed.as_slice(), [Node::Table(_)]));
                let g = gs.sequence(&parsed, size).unwrap();
                assert!(
                    g.mask.height() as f32 > size * 2.,
                    "table must have two actual rows"
                );
                let fullest_row = (0..g.mask.height().saturating_sub(2))
                    .map(|y| {
                        (0..g.mask.width())
                            .filter(|&x| (y..y + 3).any(|yy| g.mask[(x, yy)][0] > 0))
                            .count()
                    })
                    .max()
                    .unwrap();
                assert!(
                    fullest_row as f32 > g.mask.width() as f32 * 0.90,
                    "horizontal rule spans all columns"
                );
                let fullest_col = (0..g.mask.width())
                    .map(|x| {
                        (0..g.mask.height())
                            .filter(|&y| g.mask[(x, y)][0] > 0)
                            .count()
                    })
                    .max()
                    .unwrap();
                assert!(
                    fullest_col as f32 > g.mask.height() as f32 * 0.85,
                    "vertical rule spans both rows"
                );
                // 2026-10-20：外框四边必须存在，不能只画分布律原有的一横一竖。
                for y in [0, g.mask.height() - 1] {
                    let coverage = (0..g.mask.width())
                        .filter(|&x| {
                            (y.saturating_sub(2)..=(y + 2).min(g.mask.height() - 1))
                                .any(|yy| g.mask[(x, yy)][0] > 0)
                        })
                        .count();
                    assert!(
                        coverage as f32 > g.mask.width() as f32 * 0.85,
                        "outer horizontal grid rule"
                    );
                }
                for x in [0, g.mask.width() - 1] {
                    let coverage = (0..g.mask.height())
                        .filter(|&y| {
                            (x.saturating_sub(2)..=(x + 2).min(g.mask.width() - 1))
                                .any(|xx| g.mask[(xx, y)][0] > 0)
                        })
                        .count();
                    assert!(
                        coverage as f32 > g.mask.height() as f32 * 0.85,
                        "outer vertical grid rule"
                    );
                }
                let fit = g.clone().fit(120., 100., false);
                assert!(fit.mask.width() <= 120 && fit.mask.height() <= 100);
                assert!(fit.ink);
            }
        }
    }
}
#[test]
fn a_grid_at_the_raster_height_limit_keeps_its_plain_frame() {
    use crate::text::{Table, TableKind, TableRule};
    // 31 行 × 264 像素，加上笔宽后仍小于 8192；两端再延长就可能越界。
    let table = Table {
        kind: TableKind::Grid,
        rows: vec![vec![Vec::new()]; 31],
        vertical: vec![TableRule::Solid; 2],
        horizontal: vec![TableRule::Solid; 32],
    };
    let book = &books()[0];
    let plain = Glyphs::new(book).table(&table, 205., 0).unwrap();
    assert_eq!(plain.mask.height(), 8189);
    let mut natural = Glyphs::with_parameters(book, &Parameters::default()).unwrap();
    assert_eq!(plain.mask, natural.table(&table, 205., 0).unwrap().mask);
}
#[test]
fn grid_corner_overruns_are_local_bounded_and_repeatable() {
    let book = &books()[0];
    let mut quiet = Glyphs::new(book);
    let mut natural = Glyphs::with_parameters(book, &Parameters::default()).unwrap();
    let grid = text::parse("⟦ A | 1 | 2; B | 3 | 4 ⟧");
    let base = quiet.sequence(&grid, 40.).unwrap();
    for seed in [0, 1, 7, 20261123] {
        natural.pen.seed = seed;
        let g = natural.unit(&grid, 40., 0).unwrap();
        assert_ne!(g.mask, base.mask);
        assert_eq!(g.mask, natural.unit(&grid, 40., 0).unwrap().mask);
        let interior = image::imageops::crop_imm(
            &g.mask,
            (base.left - g.left) as u32,
            (base.top - g.top) as u32,
            base.mask.width(),
            base.mask.height(),
        );
        assert_eq!(interior.to_image(), base.mask);
        let mut axes = [[false; 2]; 4];
        for (x, y, _) in g.mask.enumerate_pixels().filter(|(_, _, p)| p[0] > 0) {
            let (x, y) = (g.left + x as i32, g.top + y as i32);
            if !(base.left..base.right()).contains(&x) || !(base.top..base.bottom()).contains(&y) {
                let col = usize::from(x >= base.right() - 1);
                let row = usize::from(y >= base.bottom() - 1);
                axes[row * 2 + col][usize::from(y < base.top || y >= base.bottom())] = true;
                let dx = (x - base.left).abs().min((x - (base.right() - 1)).abs());
                let dy = (y - base.top).abs().min((y - (base.bottom() - 1)).abs());
                assert!(
                    dx + dy <= 5 && (dx == 0 || dy == 0),
                    "unexpected ink at ({x}, {y})"
                );
            }
        }
        assert!(axes.iter().all(|axes| *axes != [true, true]));
    }
    let first = natural.unit(&grid, 40., 0).unwrap();
    let second = natural.unit(&grid, 40., 1).unwrap();
    assert_ne!(first.mask, second.mask);
    assert_eq!(first.mask, natural.unit(&grid, 40., 0).unwrap().mask);
    let dashed = text::parse("⟦ ╌╌ ; A | 1 ; B | 2 ; ╌╌ ⟧");
    assert!(matches!(&dashed[..], [Node::Table(_)]));
    assert_eq!(
        quiet.sequence(&dashed, 40.).unwrap().mask,
        natural.sequence(&dashed, 40.).unwrap().mask
    );
}
#[test]
fn all_math_bounds_keep_actual_ink_and_native_baseline() {
    for book in books() {
        for size in [24., 40., 64.] {
            let mut glyphs = Glyphs::new(book);
            for input in [
                "(1)/(2)",
                "((a)/(b))/((c)/(d))",
                "√((x+1)/(x-1))",
                "√(1+√(1+√(x)))",
                "¹²√(x³)",
                "aₙ₊₁=x²",
                "xₙ²+y²ₘ",
                "(AB)⃗",
                "x̄",
                "(ab)̂",
                "x̲",
            ] {
                let g = glyphs.sequence(&text::parse(input), size).unwrap();
                assert!(g.ink, "{input}");
                assert!(
                    g.advance >= g.right() as f32,
                    "{input}: {} < {}",
                    g.advance,
                    g.right()
                );
                assert!(g.mask.rows().next().unwrap().any(|p| p[0] > 0));
                assert!(g.mask.rows().next_back().unwrap().any(|p| p[0] > 0));
            }
        }
    }
}
#[test]
fn paired_scripts_share_one_column_and_use_normal_handwritten_letters() {
    for book in books() {
        let mut gs = Glyphs::new(book);
        let a = gs.sequence(&text::parse("xₙ"), 40.).unwrap();
        let b = gs.sequence(&text::parse("x²"), 40.).unwrap();
        let both = gs.sequence(&text::parse("xₙ²"), 40.).unwrap();
        assert_eq!(both.advance, a.advance.max(b.advance));
        assert_eq!(both.top, b.top);
        assert_eq!(both.bottom(), a.bottom());
        let explicit = gs.sequence(&text::parse("x_(n)^(2)"), 40.).unwrap();
        assert_eq!(both.mask, explicit.mask);
    }
}

#[test]
fn matrix_delimiters_are_continuous_equal_weight_and_do_not_add_a_grid() {
    use crate::text::TableKind;
    for kind in [
        TableKind::Parentheses,
        TableKind::Brackets,
        TableKind::Braces,
        TableKind::Determinant,
        TableKind::Norm,
        TableKind::Cases,
    ] {
        let (_, paths) = table::matrix::delimiters(kind, 200, 220, 64.);
        assert!(!paths.is_empty());
        assert!(paths.iter().all(|(_, pen)| *pen == 2));
        for (points, _) in &paths {
            assert_eq!(points.first().unwrap().1, 0);
            assert_eq!(points.last().unwrap().1, 220);
            assert!(points.windows(2).all(|pair| pair[0].1 <= pair[1].1));
        }
        if kind == TableKind::Cases {
            assert_eq!(paths.len(), 1, "piecewise functions only have a left brace");
        }
    }
    for book in books() {
        for size in [24., 40., 70.] {
            let mut gs = Glyphs::new(book);
            let plain = gs
                .sequence(&text::parse("⟦ matrix: 1  0 ; 0  1 ⟧"), size)
                .unwrap();
            assert!(
                plain.mask.height() as f32 > size,
                "two physical rows required"
            );
            // 2026-10-22：裸矩阵不能自动画表格横线；至少有一整行留白分开两行数字。
            assert!((0..plain.mask.height()).any(|y| {
                plain
                    .mask
                    .rows()
                    .nth(y as usize)
                    .unwrap()
                    .all(|pixel| pixel[0] == 0)
            }));
            let bracket = gs
                .sequence(&text::parse("⟦ bmatrix: 1  0 ; 0  1 ⟧"), size)
                .unwrap();
            assert!(bracket.mask.width() > plain.mask.width());
            let column_coverage = (0..bracket.mask.width())
                .map(|x| {
                    (0..bracket.mask.height())
                        .filter(|&y| bracket.mask[(x, y)][0] > 0)
                        .count()
                })
                .max()
                .unwrap();
            assert!(
                column_coverage as f32 > bracket.mask.height() as f32 * 0.9,
                "bracket must span both rows"
            );
            let axis = gs.glyph('x', size).unwrap();
            assert!(
                (bracket.top + bracket.bottom() - axis.top - axis.bottom()).abs() <= 3,
                "matrix must be centered on mathematical axis"
            );
            let cases = gs
                .sequence(&text::parse("⟦ cases: (1)/(2)  x≥0 ; -x²  x<0 ⟧"), size)
                .unwrap();
            assert!(cases.ink);
            let fitted = cases.fit(100., 90., false);
            assert!(fitted.mask.width() <= 100 && fitted.mask.height() <= 90);
        }
    }
}
#[test]
fn unicode_minus_preserves_the_same_handwritten_ink_as_ascii_minus() {
    for book in books() {
        for size in [24., 40., 64.] {
            let mut gs = Glyphs::new(book);
            let unicode = gs
                .sequence(
                    &text::parse(&text::normalize("−b ± √(b² − 4ac)", false)),
                    size,
                )
                .unwrap();
            let ascii = gs.sequence(&text::parse("-b ± √(b² - 4ac)"), size).unwrap();
            assert_eq!(unicode.mask, ascii.mask);
            assert_eq!(unicode.advance, ascii.advance);
            let minus = gs.glyph('-', size).unwrap();
            assert!(minus.ink);
            assert!(minus.mask.pixels().any(|p| p[0] >= 128));
        }
    }
}
#[test]
fn fraction_bar_uses_handwritten_axis_and_clear_ink_gaps() {
    for book in books() {
        for size in [24., 40., 64.] {
            let mut gs = Glyphs::new(book);
            let x = gs.glyph('x', size).unwrap();
            let axis = (x.top + x.bottom()) / 2;
            let g = gs
                .node(
                    &Node::Fraction(text::parse("123"), text::parse("456")),
                    size,
                )
                .unwrap();
            let row = (axis - g.top) as u32;
            let ink_count = |y| {
                g.mask
                    .rows()
                    .nth(y as usize)
                    .unwrap()
                    .filter(|p| p[0] > 0)
                    .count()
            };
            assert!(ink_count(row) > size as usize);
            // 2026-10-24：笔宽来自主字体，包含抗锯齿边缘后仍须与上下数字分离。
            let clear = (gs.pen.thickness(size) / 2.).ceil() as u32 + 2;
            assert_eq!(ink_count(row - clear), 0);
            assert_eq!(ink_count(row + clear), 0);
            assert!(g.top < axis - size as i32 / 3);
            assert!(g.bottom() > axis + size as i32 / 3);
        }
    }
}
#[test]
fn natural_math_paths_do_not_move_numerators_denominators_or_radicands() {
    let pixel = |g: &Glyph, x: i32, y: i32| {
        if x < g.left || y < g.top || x >= g.right() || y >= g.bottom() {
            0
        } else {
            g.mask[((x - g.left) as u32, (y - g.top) as u32)][0]
        }
    };
    for book in books() {
        for size in [24., 40., 72.] {
            let mut quiet = Glyphs::new(book);
            let mut natural = Glyphs::with_parameters(
                book,
                &Parameters {
                    perturb_x_sigma: 100.,
                    perturb_y_sigma: 100.,
                    perturb_theta_sigma: 100.,
                    ..Parameters::default()
                },
            )
            .unwrap();
            let x = quiet.glyph('x', size).unwrap();
            let axis = (x.top + x.bottom()) / 2;
            let fraction = Node::Fraction(text::parse("AB²"), text::parse("CDₙ"));
            let a = quiet.node(&fraction, size).unwrap();
            let b = natural.node(&fraction, size).unwrap();
            let pen_area = (quiet.pen.thickness(size) / 2.).ceil() as i32 + 3;
            for y in a.top.min(b.top)..a.bottom().max(b.bottom()) {
                if (y - axis).abs() <= pen_area {
                    continue;
                }
                for x in a.left.min(b.left)..a.right().max(b.right()) {
                    assert_eq!(
                        pixel(&a, x, y),
                        pixel(&b, x, y),
                        "numerator/denominator moved at {size}"
                    );
                }
            }
            let body = text::parse("a²+b²");
            let body_glyph = quiet.sequence(&body, size).unwrap();
            let radical = Node::Radical(body, vec![]);
            let a = quiet.node(&radical, size).unwrap();
            let b = natural.node(&radical, size).unwrap();
            let body_x =
                (size * 0.46).round().max(10.) as i32 + (size * 0.04).round().max(1.) as i32;
            for y in body_glyph.top..body_glyph.bottom() {
                for x in body_x..body_x + body_glyph.mask.width() as i32 {
                    assert_eq!(pixel(&a, x, y), pixel(&b, x, y), "radicand moved at {size}");
                }
            }
        }
    }
}
#[test]
fn native_root_hook_and_roof_stay_connected_at_all_sizes() {
    for book in books() {
        for size in [24., 40., 64.] {
            let mut gs = Glyphs::new(book);
            let g = gs.node(&text::parse("√(a+b+c+d)")[0], size).unwrap();
            let mut seen = vec![false; g.mask.len()];
            let mut largest = (0, 0);
            for (x, y, p) in g.mask.enumerate_pixels() {
                let index = (y * g.mask.width() + x) as usize;
                if p[0] < 32 || seen[index] {
                    continue;
                }
                let mut queue = VecDeque::from([(x, y)]);
                seen[index] = true;
                let (mut min_x, mut max_x, mut min_y, mut max_y) = (x, x, y, y);
                while let Some((xx, yy)) = queue.pop_front() {
                    min_x = min_x.min(xx);
                    max_x = max_x.max(xx);
                    min_y = min_y.min(yy);
                    max_y = max_y.max(yy);
                    for (nx, ny) in [
                        (xx as i32 - 1, yy as i32),
                        (xx as i32 + 1, yy as i32),
                        (xx as i32, yy as i32 - 1),
                        (xx as i32, yy as i32 + 1),
                        (xx as i32 - 1, yy as i32 - 1),
                        (xx as i32 - 1, yy as i32 + 1),
                        (xx as i32 + 1, yy as i32 - 1),
                        (xx as i32 + 1, yy as i32 + 1),
                    ] {
                        if nx < 0
                            || ny < 0
                            || nx >= g.mask.width() as i32
                            || ny >= g.mask.height() as i32
                        {
                            continue;
                        }
                        let index = ny as usize * g.mask.width() as usize + nx as usize;
                        if !seen[index] && g.mask[(nx as u32, ny as u32)][0] >= 32 {
                            seen[index] = true;
                            queue.push_back((nx as u32, ny as u32));
                        }
                    }
                }
                if max_x - min_x > largest.0 {
                    largest = (max_x - min_x, max_y - min_y);
                }
            }
            assert!(largest.0 > size as u32);
            assert!(largest.1 >= size as u32 / 2, "{size}: {largest:?}");
        }
    }
}
#[test]
fn unicode_and_explicit_root_indices_have_identical_single_scaling() {
    let mut gs = Glyphs::new(&books()[0]);
    for (a, b) in [
        ("³√(x)", "∛(x)"),
        ("⁴√(x)", "∜(x)"),
        ("¹²√(x)", "\\sqrt[12]{x}"),
    ] {
        let a = gs.sequence(&text::parse(a), 40.).unwrap();
        let b = gs.sequence(&text::parse(b), 40.).unwrap();
        assert_eq!(a.mask, b.mask);
        assert_eq!(a.top, b.top);
    }
}
#[test]
fn accents_span_whole_base_and_leave_clear_air() {
    for book in books() {
        let mut gs = Glyphs::new(book);
        let base = gs.sequence(&text::parse("AB"), 40.).unwrap();
        for mark in [
            '\u{0304}', '\u{0305}', '\u{0302}', '\u{20d7}', '\u{20d6}', '\u{20e1}', '\u{0307}',
            '\u{0308}', '\u{030a}', '\u{20db}', '\u{20dc}', '\u{0303}', '\u{0332}',
        ] {
            let g = gs
                .node(&Node::Accent(text::parse("AB"), mark), 40.)
                .unwrap();
            assert!(g.advance >= base.advance);
            if mark == '\u{0332}' {
                assert!(g.bottom() > base.bottom() + 2);
            } else {
                assert!(g.top < base.top - 2);
            }
        }
    }
}

#[test]
fn delimited_bases_and_extended_accent_geometry() {
    assert_eq!(
        text::normalize("5890 Å / Å / å", false),
        "5890 A\u{030a} / A\u{030a} / a\u{030a}"
    );
    let book = &books()[0];
    let mut gs = Glyphs::new(book);

    // Delimited bases keep outer brackets and receive an accent spanning them.
    let plain = gs.sequence(&text::parse("a,b"), 40.).unwrap();
    for expr in [
        "((a,b))\u{0304}",
        "([a,b])\u{0304}",
        "({a,b})\u{0304}",
        "((a,b))\u{0332}",
    ] {
        let g = gs.sequence(&text::parse(expr), 40.).unwrap();
        assert!(g.mask.width() > plain.mask.width() + 8, "{expr}");
        if expr.ends_with('\u{0332}') {
            assert!(g.bottom() > plain.bottom() + 2, "{expr}");
        } else {
            assert!(g.top < plain.top - 2, "{expr}");
        }
    }
    assert_eq!(
        text::parse("(⟨a,b⟩)\u{0304}"),
        vec![Node::Accent(text::parse("⟨a,b⟩"), '\u{0304}')]
    );
    let wenkai = self::book("霞鹜文楷");
    let mut gs_angle = Glyphs::new(&wenkai);
    let plain_angle = gs_angle.sequence(&text::parse("a,b"), 40.).unwrap();
    let angled = gs_angle
        .sequence(&text::parse("(⟨a,b⟩)\u{0304}"), 40.)
        .unwrap();
    assert!(angled.mask.width() > plain_angle.mask.width() + 8);
    assert!(angled.top < plain_angle.top - 2);

    // Ring accent U+030A draws a hollow loop above the base.
    let base_e = gs.node(&Node::Char('E'), 40.).unwrap();
    let ring_e = gs
        .node(&Node::Accent(vec![Node::Char('E')], '\u{030a}'), 40.)
        .unwrap();
    let ring_h = (base_e.top - ring_e.top).max(0) as u32;
    let ring_rows: Vec<(u32, u32)> = (0..ring_h)
        .filter_map(|y| {
            let xs: Vec<u32> = (0..ring_e.mask.width())
                .filter(|&x| ring_e.mask[(x, y)][0] > 0)
                .collect();
            (!xs.is_empty()).then(|| (*xs.first().unwrap(), *xs.last().unwrap()))
        })
        .collect();
    assert!(
        ring_rows.len() >= 5,
        "ring height too small: {}",
        ring_rows.len()
    );
    let mid_row = (0..ring_h)
        .filter(|&y| (0..ring_e.mask.width()).any(|x| ring_e.mask[(x, y)][0] > 0))
        .collect::<Vec<_>>();
    let mid_y = mid_row[mid_row.len() / 2];
    let (lx, rx) = (
        (0..ring_e.mask.width())
            .find(|&x| ring_e.mask[(x, mid_y)][0] > 0)
            .unwrap(),
        (0..ring_e.mask.width())
            .rfind(|&x| ring_e.mask[(x, mid_y)][0] > 0)
            .unwrap(),
    );
    let cx = (lx + rx) / 2;
    assert_eq!(
        ring_e.mask[(cx, mid_y)][0],
        0,
        "ring center should stay hollow"
    );

    // Multidot derivative marks widen monotonically from 2 to 3 to 4 dots.
    let w2 = gs
        .node(&Node::Accent(vec![Node::Char('i')], '\u{0308}'), 40.)
        .unwrap()
        .mask
        .width();
    let w3 = gs
        .node(&Node::Accent(vec![Node::Char('i')], '\u{20db}'), 40.)
        .unwrap()
        .mask
        .width();
    let w4 = gs
        .node(&Node::Accent(vec![Node::Char('i')], '\u{20dc}'), 40.)
        .unwrap()
        .mask
        .width();
    assert!(
        w4 > w3 && w3 > w2,
        "widths: ddot={w2}, dddot={w3}, ddddot={w4}"
    );

    // Left-overhang shifting keeps narrow accented glyph clear of neighbors.
    let base_i = gs.node(&Node::Char('i'), 40.).unwrap();
    for mark in ['\u{030a}', '\u{20db}', '\u{20dc}', '\u{20d6}', '\u{20e1}'] {
        let narrow = gs
            .node(&Node::Accent(vec![Node::Char('i')], mark), 40.)
            .unwrap();
        assert!(
            narrow.left >= 0,
            "{mark:?} left overhang leaked: {}",
            narrow.left
        );
        assert!(
            narrow.top < base_i.top - 2,
            "{mark:?} top={} base_i.top={}",
            narrow.top,
            base_i.top
        );
    }
    let narrow = gs
        .node(&Node::Accent(vec![Node::Char('i')], '\u{20dc}'), 40.)
        .unwrap();
    let plain_seq = gs.sequence(&text::parse("EIi(x)"), 40.).unwrap();
    let seq = gs.sequence(&text::parse("EIi\u{20dc}(x)"), 40.).unwrap();
    assert!(
        seq.mask.width() > plain_seq.mask.width() && seq.top <= narrow.top,
        "seq={}x{} top={} plain_w={} narrow_top={}",
        seq.mask.width(),
        seq.mask.height(),
        seq.top,
        plain_seq.mask.width(),
        narrow.top
    );
}

#[test]
fn inkless_underline_accents_scale_with_space_count() {
    for book in books() {
        let mut gs = Glyphs::new(book);
        let reference = gs.sequence(&text::parse("x\u{0332}"), 40.).unwrap();
        let short = gs.sequence(&text::parse("(    )\u{0332}"), 40.).unwrap();
        let long = gs
            .sequence(&text::parse("(            )\u{0332}"), 40.)
            .unwrap();
        let single = gs.sequence(&text::parse(" \u{0332}"), 40.).unwrap();
        let empty = gs.sequence(&text::parse("()\u{0332}"), 40.).unwrap();
        for g in [&short, &long, &single, &empty] {
            assert!(g.ink);
            assert!(g.mask.width() >= 18);
            assert!((g.top - reference.bottom()).abs() <= 6);
            assert!(g.bottom() <= reference.bottom() + 6);
        }
        for upper in [" \u{0304}", " \u{20d7}"] {
            let g = gs.sequence(&text::parse(upper), 40.).unwrap();
            assert!(g.ink);
            assert!(g.mask.width() >= 18);
        }
        assert!(
            long.mask.width() > short.mask.width() * 2,
            "expected long ({}) > 2 * short ({})",
            long.mask.width(),
            short.mask.width()
        );
    }
}

#[test]
fn scripts_follow_actual_base_height_and_natural_ink_width() {
    for book in books() {
        for size in [24., 40., 70.] {
            let mut glyphs = Glyphs::new(book);
            for letter in ['x', 'H', 'g'] {
                let base = glyphs.unit(&[Node::Char(letter)], size, 0).unwrap();
                let upper = glyphs
                    .scripts(&[Node::Char('2')], &[], size, &base, 0)
                    .unwrap();
                let lower = glyphs
                    .scripts(&[], &[Node::Char('n')], size, &base, 0)
                    .unwrap();
                assert!(
                    upper.bottom() > base.top && upper.bottom() < base.bottom(),
                    "{letter}/{size}: floating superscript"
                );
                assert!(
                    (lower.top - base.bottom()).abs() <= (size * 0.25) as i32,
                    "{letter}/{size}: floating subscript"
                );
                let combined = glyphs
                    .sequence(&text::parse(&format!("{letter}ₙ²")), size)
                    .unwrap();
                assert!(
                    combined.advance < base.mask.width() as f32 + size,
                    "{letter}/{size}: excessive trailing bearing"
                );
                let chinese = glyphs.unit(&[Node::Char('中')], size, 0).unwrap();
                assert_eq!(chinese.advance, glyphs.glyph('中', size).unwrap().advance);
            }
        }
    }
}

#[test]
fn descender_superscripts_anchor_above_baseline_and_preserve_legacy_mode() {
    for book in books() {
        for style in [
            crate::MathWritingStyle::Neat,
            crate::MathWritingStyle::Loose,
        ] {
            let p = Parameters {
                math_writing_style: style,
                seed: 23,
                ..Parameters::default()
            };
            let mut elevated = Glyphs::with_parameters(book, &p).unwrap();
            let mut legacy = Glyphs::with_parameters(book, &p).unwrap();
            legacy.baseline_superscripts = false;
            let size = 48.;
            let x_nodes = text::parse("x²");
            let (_, x_parts) = elevated.sequence_parts(&x_nodes, size, 0, true).unwrap();
            let x_sup_bottom = x_parts[1].0.bottom() + x_parts[1].2;
            let xvec_nodes = text::parse("x⃗²");
            let (_, xvec_parts) = elevated.sequence_parts(&xvec_nodes, size, 0, true).unwrap();
            let xvec_sup_bottom = xvec_parts[1].0.bottom() + xvec_parts[1].2;
            for (sample, ref_bottom) in [
                ("y²", x_sup_bottom),
                ("g²", x_sup_bottom),
                ("p²", x_sup_bottom),
                ("q²", x_sup_bottom),
                ("φ²", x_sup_bottom),
                ("μ²", x_sup_bottom),
                ("p⃗²", xvec_sup_bottom),
            ] {
                let nodes = text::parse(sample);
                let (_, new_parts) = elevated.sequence_parts(&nodes, size, 0, true).unwrap();
                let (_, old_parts) = legacy.sequence_parts(&nodes, size, 0, true).unwrap();
                let base = &new_parts[0].0;
                let new_sup_bottom = new_parts[1].0.bottom() + new_parts[1].2;
                let old_sup_bottom = old_parts[1].0.bottom() + old_parts[1].2;
                if base.top < 0 && base.bottom() > 3 {
                    assert!(
                        new_sup_bottom < old_sup_bottom,
                        "{:?} {style:?} {sample}: expected elevated superscript ({new_sup_bottom} < {old_sup_bottom})",
                        book.primary().name()
                    );
                }
                assert!(
                    (new_sup_bottom - ref_bottom).abs() <= (size * 0.22) as i32,
                    "{:?} {style:?} {sample}: superscript drifted too far from reference ({new_sup_bottom} vs {ref_bottom})",
                    book.primary().name()
                );
            }
            // Subscript placement remains unchanged relative to legacy mode.
            let sub_nodes = text::parse("gₙ");
            let (_, new_sub) = elevated.sequence_parts(&sub_nodes, size, 0, true).unwrap();
            let (_, old_sub) = legacy.sequence_parts(&sub_nodes, size, 0, true).unwrap();
            assert_eq!(new_sub[1].2, old_sub[1].2);
        }
    }
}

#[test]
fn table_grid_has_uniform_strokes_and_visually_centered_cells() {
    for book in books() {
        let mut gs = Glyphs::new(book);
        let g = gs
            .sequence(
                &text::parse("⟦ X | 0  1 ; ── ; P | (8)/(15)  (1)/(3) ⟧"),
                64.,
            )
            .unwrap();
        let cluster = |values: Vec<u32>| {
            let mut groups: Vec<Vec<u32>> = Vec::new();
            for v in values {
                if groups
                    .last()
                    .is_none_or(|group| v > group.last().unwrap() + 1)
                {
                    groups.push(vec![]);
                }
                groups.last_mut().unwrap().push(v);
            }
            groups
        };
        let horizontal = cluster(
            (0..g.mask.height())
                .filter(|&y| {
                    (0..g.mask.width())
                        .filter(|&x| g.mask[(x, y)][0] > 0)
                        .count() as f32
                        > g.mask.width() as f32 * 0.90
                })
                .collect(),
        );
        let vertical = cluster(
            (0..g.mask.width())
                .filter(|&x| {
                    (0..g.mask.height())
                        .filter(|&y| g.mask[(x, y)][0] > 0)
                        .count() as f32
                        > g.mask.height() as f32 * 0.90
                })
                .collect(),
        );
        assert_eq!(horizontal.len(), 3);
        assert_eq!(vertical.len(), 4);
        assert!(
            horizontal
                .iter()
                .chain(&vertical)
                .all(|line| line.len() == horizontal[0].len())
        );
        for row in horizontal.windows(2) {
            for col in vertical.windows(2) {
                let (x0, x1) = (*col[0].last().unwrap() + 3, col[1][0] - 2);
                let (y0, y1) = (*row[0].last().unwrap() + 3, row[1][0] - 2);
                let mut ink = Vec::new();
                for y in y0..y1 {
                    for x in x0..x1 {
                        if g.mask[(x, y)][0] > 0 {
                            ink.push((x, y));
                        }
                    }
                }
                assert!(!ink.is_empty());
                let left = ink.iter().map(|p| p.0).min().unwrap();
                let right = ink.iter().map(|p| p.0).max().unwrap();
                let top = ink.iter().map(|p| p.1).min().unwrap();
                let bottom = ink.iter().map(|p| p.1).max().unwrap();
                assert!((left as i32 + right as i32 - (col[0][0] + col[1][0]) as i32).abs() <= 3);
                assert!((top as i32 + bottom as i32 - (row[0][0] + row[1][0]) as i32).abs() <= 3);
            }
        }
    }
}

#[test]
fn prime_scripts_stack_in_one_column_and_anchor_subscripts_to_baseline() {
    let books = books();
    for style in [
        crate::MathWritingStyle::Neat,
        crate::MathWritingStyle::Loose,
    ] {
        let p = Parameters {
            math_writing_style: style,
            ..Parameters::default()
        };
        for book in books {
            for size in [24., 40., 70.] {
                let mut current = Glyphs::with_parameters(book, &p).unwrap();
                let mut legacy = Glyphs::with_parameters(book, &p).unwrap();
                legacy.prime_scripts = false;

                for sample in ["y₀′", "y₀′′", "y₀′′′′", "fₙ₊₁′", "(u+v)ₓ₌ₐ′"]
                {
                    let nodes = text::parse(sample);
                    let cur = current.sequence(&nodes, size).unwrap();
                    let old = legacy.sequence(&nodes, size).unwrap();
                    assert!(
                        cur.advance < old.advance,
                        "{style:?} {size} {sample}: expected compact advance {} < {}",
                        cur.advance,
                        old.advance
                    );
                }

                // Shared column width should match max(base+prime, base+subscript) within rounding tolerance.
                let y_prime = current.sequence(&text::parse("y′"), size).unwrap();
                let y_sub = current.sequence(&text::parse("y₀"), size).unwrap();
                let y_both = current.sequence(&text::parse("y₀′"), size).unwrap();
                assert!(
                    y_both.advance <= y_prime.advance.max(y_sub.advance) + (size * 0.08).max(3.0),
                    "{style:?} {size}: y₀′ advance {} exceeded max({}, {})",
                    y_both.advance,
                    y_prime.advance,
                    y_sub.advance
                );
                let f_call_cur = current.sequence(&text::parse("fₙ₊₁′(x)"), size).unwrap();
                let f_call_old = legacy.sequence(&text::parse("fₙ₊₁′(x)"), size).unwrap();
                assert!(
                    f_call_cur.advance < f_call_old.advance,
                    "{style:?} {size}: fₙ₊₁′(x) advance {} should be tighter than {}",
                    f_call_cur.advance,
                    f_call_old.advance
                );

                // Vertical separation inside stacked prime+subscript glyph.
                let prime_glyph = current.glyph('′', size).unwrap();
                if prime_glyph.ink {
                    let y_base = current.glyph('y', size).unwrap();
                    let col = current
                        .sequence(
                            &[
                                Node::Char('y'),
                                Node::Scripts {
                                    upper: vec![],
                                    lower: vec![Node::Char('0')],
                                },
                                Node::Char('′'),
                            ],
                            size,
                        )
                        .unwrap();
                    // Verify there is at least one blank row separating the prime ink from subscript ink.
                    let x_start = (y_base.right() - col.left).max(0) as u32;
                    let mut blank_between = false;
                    let mut seen_top = false;
                    let mut seen_gap = false;
                    for y in 0..col.mask.height() {
                        let has_ink = (x_start..col.mask.width()).any(|x| col.mask[(x, y)][0] > 0);
                        if has_ink {
                            if seen_gap {
                                blank_between = true;
                                break;
                            }
                            seen_top = true;
                        } else if seen_top {
                            seen_gap = true;
                        }
                    }
                    assert!(
                        blank_between,
                        "{style:?} {size}: expected blank row between prime and subscript in y₀′"
                    );
                    assert!(col.top <= y_prime.top + 1);
                    assert!(col.bottom() >= y_base.bottom());
                }

                // Order symmetry: post-subscript Unicode prime and pre-subscript prime match identically.
                for (post, pre) in [
                    ("y₀′", "y′₀"),
                    ("y₀′′′′", "y′′′′₀"),
                    ("fₙ₊₁′", "f′ₙ₊₁"),
                    ("fₙ₊₁′", "f′_(n+1)"),
                    ("y₀′′", "y′′₀"),
                ] {
                    current.begin_unit(0);
                    let a = current.sequence(&text::parse(post), size).unwrap();
                    current.begin_unit(0);
                    let b = current.sequence(&text::parse(pre), size).unwrap();
                    assert_eq!(a.advance, b.advance, "{style:?} {size} {post} vs {pre}");
                    assert_eq!(a.mask, b.mask, "{style:?} {size} {post} vs {pre}");
                }

                // Rule B baseline anchor fallback for standalone prime or paired upper+lower scripts.
                for sample in ["′₀", "f′_(0)^(2)"] {
                    let nodes = text::parse(sample);
                    let cur = current.sequence(&nodes, size).unwrap();
                    let old = legacy.sequence(&nodes, size).unwrap();
                    assert!(
                        cur.bottom() > old.bottom() + (size * 0.20) as i32,
                        "{style:?} {size} {sample}: expected subscript anchored lower ({} > {} + {})",
                        cur.bottom(),
                        old.bottom(),
                        (size * 0.20) as i32
                    );
                }

                // Quadruple prime U+2057: never panics and anchors subscript on all books.
                let quad_nodes = text::parse("y⁗₀");
                let quad_cur = current.sequence(&quad_nodes, size).unwrap();
                let quad_old = legacy.sequence(&quad_nodes, size).unwrap();
                if current.glyph('⁗', size).unwrap().ink {
                    assert!(
                        quad_cur.advance < quad_old.advance,
                        "{style:?} {size}: y⁗₀ advance {} < {}",
                        quad_cur.advance,
                        quad_old.advance
                    );
                } else {
                    assert!(quad_cur.ink);
                }

                // Non-interference: prose quotes, contractions, unsubscripted primes, and normal scripts stay identical.
                for unchanged in ["'x₂'", "don't", "f′(x)", "xₙ²", "f₀^(′2)"] {
                    current.begin_unit(0);
                    legacy.begin_unit(0);
                    let nodes = text::parse(unchanged);
                    let cur = current.sequence(&nodes, size).unwrap();
                    let old = legacy.sequence(&nodes, size).unwrap();
                    assert_eq!(
                        cur.advance, old.advance,
                        "{style:?} {size} {unchanged} advance changed"
                    );
                    assert_eq!(
                        cur.mask, old.mask,
                        "{style:?} {size} {unchanged} mask changed"
                    );
                }
            }
        }
    }

    // Smoke-check all 9 bundled fonts at 40 px.
    for name in [
        "云烟体",
        "李国夫手写体",
        "华阳手写体",
        "悠哉手写体",
        "神韵英子楷书",
        "青叶手写体",
        "志莽行书",
        "霞鹜文楷",
        "霞鹜漫黑",
    ] {
        let fb = book(name);
        let mut cur_g = Glyphs::new(&fb);
        let mut old_g = Glyphs::new(&fb);
        old_g.prime_scripts = false;

        let f_nodes = text::parse("fₙ₊₁′");
        let f_cur = cur_g.sequence(&f_nodes, 40.).unwrap();
        let f_old = old_g.sequence(&f_nodes, 40.).unwrap();
        assert!(
            f_cur.advance < f_old.advance,
            "{name}: fₙ₊₁′ advance {} < {}",
            f_cur.advance,
            f_old.advance
        );

        let y_nodes = text::parse("y″₀");
        let y_sub = cur_g.sequence(&text::parse("y₀"), 40.).unwrap();
        let y_cur = cur_g.sequence(&y_nodes, 40.).unwrap();
        let y_old = old_g.sequence(&y_nodes, 40.).unwrap();
        if cur_g.glyph('″', 40.).unwrap().ink {
            assert_eq!(
                y_cur.bottom(),
                y_sub.bottom(),
                "{name}: y″₀ bottom {} should match y₀ bottom {}",
                y_cur.bottom(),
                y_sub.bottom()
            );
            assert!(
                y_cur.bottom() > y_old.bottom(),
                "{name}: y″₀ bottom {} should sit below legacy {}",
                y_cur.bottom(),
                y_old.bottom()
            );
        } else {
            assert!(y_cur.ink, "{name}: y″₀ should stay inked");
        }
    }

    // Verify layout_units keeps closing ASCII quote separate while grouping prime-script units.
    let quoted = text::parse("'x₂'");
    let quoted_units = super::super::units::layout_units_with_prime_scripts(&quoted, true);
    assert_eq!(quoted_units.len(), 3);
    assert_eq!(quoted_units[0], &[Node::Char('\'')]);
    assert_eq!(quoted_units[2], &[Node::Char('\'')]);

    let post_unit = text::parse("fₙ₊₁′");
    assert_eq!(
        super::super::units::layout_units_with_prime_scripts(&post_unit, true).len(),
        1
    );
    let pre_unit = text::parse("f'_(n+1)");
    assert_eq!(
        super::super::units::layout_units_with_prime_scripts(&pre_unit, true).len(),
        1
    );

    // Trailing scripts after post-subscript Unicode prime(s) stay attached to the same unit.
    for sample in ["f₀′²", "f₀′₂", "f₀′′²", "f₀′_(2)", "y₀′^(2)"] {
        let nodes = text::parse(sample);
        let units = super::super::units::layout_units_with_prime_scripts(&nodes, true);
        assert_eq!(units.len(), 1, "{sample}: got {units:?}");
        assert!(units.iter().all(|u| !matches!(u[0], Node::Scripts { .. })));
    }

    // Operators and punctuation are not treated as prime-script bases (matches spaced Rule B fallback).
    let mut g = Glyphs::new(&books[0]);
    let standalone = g.sequence(&text::parse("′₀"), 40.).unwrap();
    for expr in ["f(x)=′₀", "a,′₀", "(′₀)"] {
        let rendered = g.sequence(&text::parse(expr), 40.).unwrap();
        assert_eq!(
            rendered.bottom(),
            standalone.bottom(),
            "{expr}: expected baseline bottom {} matching standalone ′₀ {}",
            rendered.bottom(),
            standalone.bottom()
        );
    }
    // Missing/non-base node resets last_non_prime_base so ′₀ does not borrow across '=' or ' '.
    let cross_eq = g.sequence(&text::parse("y=′₀"), 40.).unwrap();
    let y_sub = g.sequence(&text::parse("y₀"), 40.).unwrap();
    assert_ne!(
        cross_eq.bottom(),
        y_sub.bottom(),
        "y=′₀ must not borrow descender base y across '='"
    );
}
