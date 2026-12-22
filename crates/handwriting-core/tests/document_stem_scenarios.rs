//! Real independently authored STEM documents must survive import and actual rendering.
use handwriting_core::{
    Cancellation, FontBook, LayoutStyle, Limits, Parameters, RenderRequest, document, export,
    render,
    text::{self, Node},
};
use std::{fs, path::PathBuf};

fn render_import(source: &str) -> Vec<image::RgbaImage> {
    let font_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets");
    let primary = FontBook::load(&fs::read(font_dir.join("云烟体.ttf")).unwrap()).unwrap();
    let fonts = FontBook::with_text_fallbacks(primary, source, |name| {
        Ok(Some(FontBook::load(
            &fs::read(font_dir.join(name)).unwrap(),
        )?))
    })
    .unwrap();
    let request = RenderRequest {
        text: source.to_owned(),
        fonts,
        background: None,
        extra_backgrounds: Vec::new(),
        limits: Limits::default(),
        params: Parameters {
            layout_style: LayoutStyle::Homework,
            width: Some(1200),
            height: Some(1697),
            font_size: 33.,
            line_spacing: 58.,
            left_margin: 48.,
            right_margin: 48.,
            top_margin: 40.,
            bottom_margin: 55.,
            fill: [0, 0, 0, 255],
            font_size_sigma: 0.,
            word_spacing_sigma: 0.,
            perturb_x_sigma: 0.,
            perturb_y_sigma: 0.,
            perturb_theta_sigma: 0.,
            ink_depth_sigma: 0.,
            strikethrough_probability: 0.,
            preview: false,
            seed: 20261210,
            ..Parameters::default()
        },
    };
    let mut pages = Vec::new();
    render(&request, &Cancellation::default(), |_, image| {
        // Inspect the exported artifact too, rather than treating a callback as proof.
        let decoded = image::load_from_memory(&export::png(&image)?)
            .unwrap()
            .to_rgba8();
        assert_eq!(decoded.dimensions(), (1200, 1697));
        let dark = decoded
            .pixels()
            .filter(|p| p[0].min(p[1]).min(p[2]) < 100)
            .count();
        assert!(dark > 200, "an imported page must contain visible ink");
        pages.push(decoded);
        Ok(())
    })
    .unwrap();
    assert!(!pages.is_empty() && pages.len() < 8);
    pages
}

#[test]
fn native_homework_keeps_math_numbering_figure_and_renders_them() {
    let bytes = include_bytes!("fixtures/documents/stem/stem-homework.docx");
    let source = document::extract("stem-homework.docx", bytes, &Limits::default()).unwrap();
    for expected in [
        "数学与物理作业",
        "分式化简",
        "矩阵运算",
        "运动学",
        "作业结束",
        "质量 m",
        "外力 F",
    ] {
        assert!(source.contains(expected), "missing {expected}");
    }
    for (number, heading) in [(1, "分式化简"), (2, "矩阵运算"), (3, "运动学")] {
        assert!(
            source.lines().any(|line| line
                .strip_prefix(&format!("{number}."))
                .is_some_and(|tail| tail.trim_start().starts_with(heading))),
            "missing numbered heading {number}: {heading}"
        );
    }
    let nodes = text::parse(&source);
    assert!(nodes.iter().any(|n| matches!(n, Node::Fraction(a, b) if matches!(a.as_slice(), [Node::Fraction(_, _)]) && b == &text::parse("c"))));
    assert!(nodes.iter().any(|n| matches!(n, Node::Table(t) if t.rows == vec![vec![text::parse("1"), text::parse("2")], vec![text::parse("3"), text::parse("4")]])));
    assert!(
        nodes.iter().any(|node| matches!(node,
            Node::Fraction(numerator, denominator)
                if numerator == &[Node::Char('m')]
                    && denominator == &[Node::Char('s'), Node::Scripts {
                        upper: vec![Node::Char('2')], lower: vec![],
                    }]
        )),
        "the acceleration unit must be m/(s squared), not (m/s) squared"
    );
    assert!(
        nodes.iter().any(|n| matches!(n, Node::Image { .. })),
        "题图不能静默丢失"
    );
    let mut without_figure = source.clone();
    for node in &nodes {
        if let Node::Image { alt, data } = node {
            without_figure = without_figure.replace(&format!("![{alt}]({data})"), "");
        }
    }
    assert!(
        !text::parse(&without_figure)
            .iter()
            .any(|node| matches!(node, Node::Image { .. }))
    );
    let with_figure = render_import(&source);
    let without_figure = render_import(&without_figure);
    // Imported illustrations intentionally become handwriting ink. Verify their
    // visible contribution instead of requiring the source bitmap's blue color.
    let changed_pixels = with_figure
        .iter()
        .zip(&without_figure)
        .map(|(a, b)| a.pixels().zip(b.pixels()).filter(|(a, b)| a != b).count())
        .sum::<usize>();
    assert!(
        with_figure.len() != without_figure.len() || changed_pixels > 1000,
        "the figure must visibly change the real output: {changed_pixels} pixels"
    );
}

#[test]
fn two_column_lab_notes_keep_reading_order_units_footnote_and_render() {
    let bytes = include_bytes!("fixtures/documents/stem/stem-lab-notes.pdf");
    let source = document::extract("stem-lab-notes.pdf", bytes, &Limits::default()).unwrap();
    let mut cursor = 0;
    for expected in [
        "弹簧振子实验笔记",
        "一、实验目的",
        "二、操作步骤",
        "三、测量记录",
        "四、误差分析",
        "结论",
        "实验笔记结束",
    ] {
        let at = source[cursor..]
            .find(expected)
            .unwrap_or_else(|| panic!("missing/out-of-order {expected}: {source}"));
        cursor += at + expected.len();
    }
    for expected in ["0.10", "6.30", "10.91", "降低手动计时"] {
        assert!(source.contains(expected), "missing {expected}: {source}");
    }
    render_import(&source);
}
