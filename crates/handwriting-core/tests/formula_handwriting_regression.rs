//! Geometry and reproducibility checks for handwritten formula enclosures.
use handwriting_core::{
    Cancellation, FontBook, Limits, MathWritingStyle, Parameters, RenderRequest, render,
    text::{self, Node, TableKind},
};
use image::RgbaImage;
use std::{collections::VecDeque, fs, path::PathBuf};

fn font(name: &str) -> FontBook {
    FontBook::new(
        &fs::read(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../assets/font_assets")
                .join(name),
        )
        .unwrap(),
        &[],
    )
    .unwrap()
}

fn page(source: &str, font: &FontBook, style: MathWritingStyle, size: f32) -> RgbaImage {
    let request = RenderRequest {
        text: source.into(),
        fonts: font.clone(),
        background: None,
        extra_backgrounds: Vec::new(),
        limits: Limits::default(),
        params: Parameters {
            width: Some(900),
            height: Some(650),
            font_size: size,
            line_spacing: size * 2.5,
            left_margin: 50.,
            right_margin: 50.,
            top_margin: 50.,
            bottom_margin: 50.,
            font_size_sigma: 0.,
            line_spacing_sigma: 0.,
            word_spacing_sigma: 0.,
            perturb_x_sigma: 0.,
            perturb_y_sigma: 0.,
            perturb_theta_sigma: 0.,
            ink_depth_sigma: 0.,
            strikethrough_probability: 0.,
            math_writing_style: style,
            seed: 20261210,
            preview: false,
            ..Parameters::default()
        },
    };
    let mut pages = Vec::new();
    render(&request, &Cancellation::default(), |_, image| {
        pages.push(image);
        Ok(())
    })
    .unwrap();
    assert_eq!(
        pages.len(),
        1,
        "isolated formula must fit one roomy page: {source}"
    );
    pages.remove(0)
}

fn components(image: &RgbaImage) -> Vec<[u32; 4]> {
    let (width, height) = image.dimensions();
    let mut seen = vec![false; (width * height) as usize];
    let mut result = Vec::new();
    for (x, y, pixel) in image.enumerate_pixels() {
        if pixel[0] >= 128 || seen[(y * width + x) as usize] {
            continue;
        }
        let mut queue = VecDeque::from([(x, y)]);
        seen[(y * width + x) as usize] = true;
        let mut bounds = [x, y, x, y];
        while let Some((cx, cy)) = queue.pop_front() {
            bounds = [
                bounds[0].min(cx),
                bounds[1].min(cy),
                bounds[2].max(cx),
                bounds[3].max(cy),
            ];
            for ny in cy.saturating_sub(1)..=(cy + 1).min(height - 1) {
                for nx in cx.saturating_sub(1)..=(cx + 1).min(width - 1) {
                    let index = (ny * width + nx) as usize;
                    if !seen[index] && image[(nx, ny)][0] < 128 {
                        seen[index] = true;
                        queue.push_back((nx, ny));
                    }
                }
            }
        }
        result.push(bounds);
    }
    result
}

#[test]
fn matrix_delimiters_remain_connected_and_enclose_both_rows() {
    for (font_name, style, size) in [
        ("云烟体.ttf", MathWritingStyle::Neat, 32.),
        ("云烟体.ttf", MathWritingStyle::Loose, 48.),
        ("李国夫手写体.ttf", MathWritingStyle::Loose, 32.),
        ("霞鹜文楷.ttf", MathWritingStyle::Neat, 48.),
    ] {
        let font = font(font_name);
        for (kind, expected, strokes) in [
            ("pmatrix", TableKind::Parentheses, 2),
            ("bmatrix", TableKind::Brackets, 2),
            ("Bmatrix", TableKind::Braces, 2),
            ("vmatrix", TableKind::Determinant, 2),
            ("Vmatrix", TableKind::Norm, 4),
            ("cases", TableKind::Cases, 1),
            ("rcases", TableKind::RightCases, 1),
        ] {
            let source = format!("⟦ {kind}: a  b ; c  d ⟧");
            assert!(
                matches!(text::parse(&source).as_slice(), [Node::Table(t)] if t.kind == expected)
            );
            let image = page(&source, &font, style, size);
            let parts = components(&image);
            let top = parts.iter().map(|b| b[1]).min().unwrap();
            let bottom = parts.iter().map(|b| b[3]).max().unwrap();
            let tall = parts
                .iter()
                .filter(|b| b[3] - b[1] >= (bottom - top) * 4 / 5 && b[2] - b[0] <= size as u32)
                .count();
            assert_eq!(
                tall, strokes,
                "{font_name}/{style:?}/{size}/{kind}: complete separate delimiter strokes required: {parts:?}"
            );
            for bounds in parts {
                assert!(
                    bounds[0] >= 45 && bounds[1] >= 45 && bounds[2] < 855 && bounds[3] < 605,
                    "{font_name}/{kind}: ink clipped into page margin: {bounds:?}"
                );
            }
        }
    }
}

#[test]
fn formula_handwriting_is_repeatable_and_style_reaches_matrix_delimiters() {
    let font = font("云烟体.ttf");
    let source = "⟦ bmatrix: a  b ; c  d ⟧";
    let neat = page(source, &font, MathWritingStyle::Neat, 48.);
    let loose = page(source, &font, MathWritingStyle::Loose, 48.);
    assert!(
        loose == page(source, &font, MathWritingStyle::Loose, 48.),
        "same seed must reproduce handwritten matrix strokes exactly"
    );
    let changed = neat
        .pixels()
        .zip(loose.pixels())
        .filter(|(a, b)| a != b)
        .count();
    assert!(
        changed > 12,
        "math writing style must affect enclosure strokes, not just glyph labels"
    );
}

#[test]
fn high_matrix_cells_and_nested_math_keep_their_structure_and_margins() {
    type TableShape = (TableKind, Vec<usize>, usize);
    fn inspect(nodes: &[Node], tables: &mut Vec<TableShape>, math: &mut [usize; 3]) {
        for node in nodes {
            match node {
                Node::Table(table) => {
                    tables.push((
                        table.kind,
                        table.rows.iter().map(Vec::len).collect(),
                        table
                            .rows
                            .iter()
                            .flatten()
                            .filter(|cell| cell.is_empty())
                            .count(),
                    ));
                    for cell in table.rows.iter().flatten() {
                        inspect(cell, tables, math);
                    }
                }
                Node::Fraction(a, b) => {
                    math[0] += 1;
                    inspect(a, tables, math);
                    inspect(b, tables, math);
                }
                Node::Radical(body, index) => {
                    math[1] += 1;
                    inspect(body, tables, math);
                    inspect(index, tables, math);
                }
                Node::Scripts { upper, lower } => {
                    math[2] += 1;
                    inspect(upper, tables, math);
                    inspect(lower, tables, math);
                }
                _ => (),
            }
        }
    }
    let font = font("云烟体.ttf");
    // Counts are fraction/radical/script nodes, including children of cells.
    // Table descriptors are in document order and include empty-cell counts.
    for (source, expected_tables, expected_math) in [
        (
            "⟦ bmatrix: (a)/(b)  √(x²+1) ; x_{i}^{2}  (1)/(1+x) ⟧",
            vec![(TableKind::Brackets, vec![2, 2], 0)],
            [2, 1, 2],
        ),
        (
            "⟦ bmatrix: ⟦ pmatrix: a  0 ; 0  b ⟧  0 ; 0  I ⟧",
            vec![
                (TableKind::Brackets, vec![2, 2], 0),
                (TableKind::Parentheses, vec![2, 2], 0),
            ],
            [0, 0, 0],
        ),
        (
            "⟦ pmatrix: n ; k ⟧=(n!)/(k!(n-k)!)",
            vec![(TableKind::Parentheses, vec![1, 1], 0)],
            [1, 0, 0],
        ),
        (
            "⟦ cases: (1)/(1+x²)  \"x≥0\" ; √(-x)  \"x<0\" ⟧",
            vec![(TableKind::Cases, vec![2, 2], 0)],
            [1, 1, 1],
        ),
        (
            "⟦ bmatrix: a  \"\" ; \"\"  d ⟧",
            vec![(TableKind::Brackets, vec![2, 2], 2)],
            [0, 0, 0],
        ),
    ] {
        let mut actual_tables = vec![];
        let mut actual_math = [0; 3];
        inspect(&text::parse(source), &mut actual_tables, &mut actual_math);
        assert_eq!(actual_tables, expected_tables, "table structure: {source}");
        assert_eq!(
            actual_math, expected_math,
            "nested math semantics: {source}"
        );
        let image = page(source, &font, MathWritingStyle::Loose, 48.);
        for bounds in components(&image) {
            assert!(
                bounds[0] >= 45 && bounds[1] >= 45 && bounds[2] < 855 && bounds[3] < 605,
                "compound formula ink clipped: {source}: {bounds:?}"
            );
        }
    }
}
