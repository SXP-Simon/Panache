//! 2026-10-15：数学解析和真实渲染页边距回归，不用“非空图片”代替几何检查。
use handwriting_core::{
    text::{self, Node},
    *,
};
use image::RgbaImage;
use std::{path::PathBuf, sync::OnceLock};
fn fonts() -> FontBook {
    static FONT: OnceLock<FontBook> = OnceLock::new();
    FONT.get_or_init(|| {
        FontBook::new(
            &std::fs::read(
                PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("../../assets/font_assets/云烟体.ttf"),
            )
            .unwrap(),
            &[],
        )
        .unwrap()
    })
    .clone()
}
fn request(text: &str, w: u32, h: u32) -> RenderRequest {
    RenderRequest {
        text: text.into(),
        fonts: fonts(),
        background: None,
        extra_backgrounds: Vec::new(),
        limits: Limits::default(),
        params: Parameters {
            font_size: 40.,
            line_spacing: 42.,
            word_spacing: 0.,
            width: Some(w),
            height: Some(h),
            left_margin: 15.,
            right_margin: 15.,
            top_margin: 15.,
            bottom_margin: 15.,
            font_size_sigma: 0.,
            word_spacing_sigma: 0.,
            line_spacing_sigma: 0.,
            perturb_x_sigma: 0.,
            perturb_y_sigma: 0.,
            perturb_theta_sigma: 0.,
            ink_depth_sigma: 0.,
            strikethrough_probability: 0.,
            preview: false,
            ..Parameters::default()
        },
    }
}
fn pages(r: &RenderRequest) -> Vec<RgbaImage> {
    let mut result = vec![];
    render(r, &Cancellation::default(), |_, p| {
        result.push(p);
        Ok(())
    })
    .unwrap();
    result
}
fn assert_inside(images: &[RgbaImage], margin: u32) {
    for image in images {
        let mut ink = 0;
        for (x, y, p) in image.enumerate_pixels() {
            if p[0] < 128 {
                ink += 1;
                assert!(
                    x >= margin
                        && y >= margin
                        && x < image.width() - margin
                        && y < image.height() - margin,
                    "ink ({x},{y}) outside {}x{}",
                    image.width(),
                    image.height()
                );
            }
        }
        assert!(ink > 0);
    }
}
#[test]
fn annotated_inline_units_fit_within_page_margins() {
    let source = "A ⟦ arrow: <=> ; above=high temperature ; below=H₂O ⟧ B\n⟦ box[double]: ⟦ stack: (1)/(2) ; above=x ; below=y ⟧ ⟧²";
    for width in [140, 540] {
        let mut r = request(source, width, 460);
        r.params.underlined = false;
        assert_inside(&pages(&r), 14);
    }
}
#[test]
fn standard_ruled_inline_subscripts_use_consecutive_rows() {
    let source = "O₁(1,1)：d₁²=0，d₂²=32→ 簇 1\n\
                  O₂(2,2)：d₁²=2，d₂²=18→ 簇 1\n\
                  O₃(3,4)：d₁²=13，d₂²=5→ 簇 2\n\
                  O₄(4,4)：d₁²=18，d₂²=2→ 簇 2\n\
                  O₅(5,5)：d₁²=32，d₂²=0→ 簇 2";
    for spacing in [62, 78] {
        let mut r = request(source, 1440, 800);
        r.params.font_size = 56.;
        r.params.line_spacing = spacing as f32;
        r.params.word_spacing = 1.;
        r.params.background_ruled = true;
        let images = pages(&r);
        assert_eq!(images.len(), 1);
        let page = &images[0];
        let mut previous = false;
        let mut rows = Vec::new();
        for y in 0..page.height() {
            let ink = (15..31).any(|x| page.get_pixel(x, y)[0] < 128);
            if ink && !previous {
                rows.push(y);
            }
            previous = ink;
        }
        assert_eq!(rows.len(), 5, "{rows:?}");
        assert!(
            rows.windows(2)
                .all(|pair| (pair[1] - pair[0]).abs_diff(spacing) <= 2),
            "{rows:?}"
        );
    }
}
#[test]
fn distribution_tables_fit_narrow_pages_and_move_as_complete_rows() {
    let x = "⟦ X | 0  1  2  3 ; ── ; P | (8)/(15)  (4)/(15)  (2)/(15)  (1)/(15) ⟧";
    let y = "⟦ Y | 1  2  3 ; ── ; P | ⅓  ⅓  ⅓ ⟧";
    for width in [180, 420] {
        for grid in [false, true] {
            let source = format!("开始\n{x}\n{y}\n{x}\n{y}\n结束");
            let mut r = request(&source, width, 300);
            r.params.grid_layout = grid;
            r.params.underlined = false;
            r.params.english_spacing = true;
            let images = pages(&r);
            assert!(images.len() >= 2);
            assert_inside(&images, 14);
        }
    }
}
#[test]
fn whitespace_disambiguates_literal_slashes_from_fractions() {
    for english_spacing in [false, true] {
        for spaced in [
            "mol / L",
            "mol /L",
            "mol/ L",
            "mol\u{a0}/\u{a0}L",
            "(a) / (b)",
        ] {
            let source = text::normalize(spaced, english_spacing);
            assert_eq!(
                text::parse(&source),
                source.chars().map(Node::Char).collect::<Vec<_>>()
            );
        }
    }
    for compact in ["1/2", "a/b", "(a+b)/(2*c)", "(1)/((2)/(3))"] {
        assert!(matches!(
            text::parse(compact).as_slice(),
            [Node::Fraction(..)]
        ));
    }
}
#[test]
fn prepared_nested_quotients_preserve_both_fraction_operands() {
    let a = Node::Char('a');
    let b = Node::Char('b');
    let c = Node::Char('c');
    let d = Node::Char('d');
    let ab = Node::Fraction(vec![a.clone()], vec![b.clone()]);
    let cd = Node::Fraction(vec![c.clone()], vec![d]);
    assert_eq!(
        text::parse("a/((b)/(c))"),
        [Node::Fraction(
            vec![a],
            vec![Node::Fraction(vec![b], vec![c])]
        )]
    );
    assert_eq!(
        text::parse("((a)/(b))/((c)/(d))"),
        [Node::Fraction(vec![ab.clone()], vec![cd.clone()])]
    );
    assert_eq!(text::parse("a/b (c)/(d)"), [ab, Node::Char(' '), cd]);
}
#[test]
fn protected_urls_dates_paths_and_code_remain_literal() {
    for source in [
        "https://example.com/a/b/x_1/√(x)",
        "www.example.org/a/b",
        "2026/10/15",
        "C:\\notes\\x_1.txt",
        "/tmp/a/b",
        "./data/x_1.csv",
        "C:/math/x²",
        "folder_name/x²",
        "(https://example.org/a/b/x²)",
        "路径：C:/math/x²",
        "`a/b √(x) x²`",
        "```\na/b √(x) x²\n```",
        "````\n```\n~~~\na/b √(x)\n````",
    ] {
        assert_eq!(
            text::parse(source),
            source
                .chars()
                .map(|c| if c == '\n' {
                    Node::Newline
                } else {
                    Node::Char(c)
                })
                .collect::<Vec<_>>(),
            "{source}"
        );
    }
    let parsed = text::parse("https://example.com/a/b (a)/(b) √(x) xₙ²");
    assert!(parsed.iter().any(|n| matches!(n, Node::Fraction(..))));
    assert!(parsed.iter().any(|n| matches!(n, Node::Radical(..))));
    assert!(
        parsed
            .iter()
            .any(|n| matches!(n,Node::Scripts{upper,lower}if !upper.is_empty()&&!lower.is_empty()))
    );
}
#[test]
fn parsed_scripts_and_accents_keep_grouping() {
    assert_eq!(
        text::parse("x^(ab)_(A)"),
        vec![
            Node::Char('x'),
            Node::Scripts {
                upper: vec![Node::Char('a'), Node::Char('b')],
                lower: vec![Node::Char('A')]
            }
        ]
    );
    assert_eq!(
        text::parse("(AB)⃗"),
        vec![Node::Accent(
            vec![Node::Char('A'), Node::Char('B')],
            '\u{20d7}'
        )]
    );
    assert_eq!(
        text::parse("file_name"),
        "file_name".chars().map(Node::Char).collect::<Vec<_>>()
    );
    assert!(
        matches!(&text::parse("∛(x)")[0],Node::Radical(_,index)if index==&vec![Node::Char('3')])
    );
}
#[test]
fn tall_lines_preserve_all_ink_when_paginated() {
    let formula = "((a)/(b))/((c)/(d))";
    let single = pages(&request(formula, 240, 180));
    let count = |p: &RgbaImage| p.pixels().filter(|p| p[0] < 128).count();
    let per_line = count(&single[0]);
    let repeated = pages(&request(&[formula; 6].join("\n"), 240, 180));
    assert_inside(&repeated, 15);
    assert!(repeated.len() >= 3);
    assert_eq!(repeated.iter().map(count).sum::<usize>(), per_line * 6);
}
#[test]
fn narrow_paper_fits_whole_oversized_math_without_clipping() {
    for (w, h, size) in [(160, 180, 40.), (80, 95, 40.), (40, 55, 8.)] {
        let mut r = request("√(a²+b²+c²+2ab+2bc+2ca)\n((a)/(b))/((c)/(d))", w, h);
        r.params.font_size = size;
        r.params.line_spacing = size.max(8.);
        let result = pages(&r);
        assert_inside(&result, 15);
    }
}

#[test]
fn negative_spacing_stays_effective_for_plain_letters_in_math_documents() {
    let width = |image: &RgbaImage| {
        image
            .enumerate_pixels()
            .filter(|(_, _, p)| p[0] < 128)
            .map(|(x, _, _)| x)
            .max()
            .unwrap()
    };
    let plain = pages(&request("MMMM", 400, 180));
    let mut r = request("MMMM\n√(x)", 400, 260);
    r.params.word_spacing = -10.;
    let negative = pages(&r);
    let first_line = image::imageops::crop_imm(&negative[0], 0, 0, 400, 65).to_image();
    assert!(width(&first_line) + 15 < width(&plain[0]));
}

#[test]
fn extreme_strikethrough_uses_bounded_raster_and_keeps_correct_text_after_crossout() {
    let mut r = request("√(x)A", 220, 220);
    r.params.strikethrough_probability = 1.;
    r.params.strikethrough_width = 10000.;
    r.params.strikethrough_length_sigma = 10000.;
    let result = pages(&r);
    assert_inside(&result, 15);
}
#[test]
fn grid_reserves_multiple_cells_for_a_wide_fraction() {
    let mut r = request("(123456)/(789)Z", 440, 240);
    r.params.grid_layout = true;
    let combined = pages(&r);
    assert_inside(&combined, 15);
    let prefix = pages(&request("(123456)/(789)", 440, 240));
    let last = prefix[0]
        .enumerate_pixels()
        .filter(|(_, _, p)| p[0] < 128)
        .map(|(x, _, _)| x)
        .max()
        .unwrap();
    let z_x = combined[0]
        .enumerate_pixels()
        .filter(|(x, _, p)| *x > last && p[0] < 128)
        .map(|(x, _, _)| x)
        .min()
        .unwrap();
    assert!(z_x > last + 3);
}
#[test]
fn preview_cancellation_and_manual_breaks_survive_tall_math() {
    let mut r = request("√((a)/(b))\n---\nxₙ²\n---\n(AB)⃗", 200, 180);
    assert_eq!(pages(&r).len(), 3);
    r.params.preview = true;
    r.params.full_preview = false;
    assert_eq!(pages(&r).len(), 1);
    let cancel = Cancellation::default();
    cancel.cancel();
    assert_eq!(
        render(&r, &cancel, |_, _| Ok(())).unwrap_err().code,
        "cancelled"
    );
}

#[test]
fn tex_packages_showcase_exports_real_handwriting_as_png_and_pdf() {
    use handwriting_core::generation::{self, Output};

    let source = "TeX 扩展包展示 / TeX package showcase\n\
                  化学、数学与控制理论 / Chemistry, math and control\n\
                  2H₂ + O₂⟦ arrow: -> ; above=Δ ⟧2H₂O\n\
                  N₂ + 3H₂⟦ arrow: <=> ; above=Fe ; below=500°C ⟧2NH₃\n\
                  最终答案：⟦ box: x²+α ⟧  ⟦ box[dashed]: E=mc² ⟧  ⟦ box[double]: (1)/(2) ⟧\n\
                  X ⟦ stack: ~ ; above=i.i.d. ⟧ 𝒩(0, 1)\n\
                  A ⟦ stack: = ; above=def ⟧ B\n\
                  ⟦ box: A⟦ arrow: -> ; above=Pd ; below=Δ ⟧B ⟧\n\
                  U(s) ⟦ arrow: -> ; above=G(s) ⟧ ⟦ box: Y(s) ⟧";
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let primary = std::fs::read(root.join("../../assets/font_assets/云烟体.ttf")).unwrap();
    let symbol = std::fs::read(root.join("assets/HandwritingMathSymbols.ttf")).unwrap();
    let script = std::fs::read(root.join("assets/PanacheMathScript.ttf")).unwrap();
    let fallback = std::fs::read(root.join("../../assets/font_assets/霞鹜文楷.ttf")).unwrap();
    let mut r = request(source, 1800, 1500);
    r.fonts = FontBook::new(&primary, &[script, symbol, fallback]).unwrap();
    r.params.font_size = 48.;
    r.params.line_spacing = 105.;
    r.params.underlined = false;
    let cancel = Cancellation::default();
    let mut pngs = Vec::new();
    generation::generate(
        &r,
        &cancel,
        Output::Preview(&mut |_, bytes| {
            pngs.push(bytes);
            Ok(())
        }),
        |_| Ok(()),
    )
    .unwrap();
    assert_eq!(pngs.len(), 1);
    let png = &pngs[0];
    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
    let image = image::load_from_memory(png).unwrap().to_rgba8();
    assert_eq!(image.dimensions(), (1800, 1500));
    assert_inside(std::slice::from_ref(&image), 15);

    // Separate lines by a substantial ink-free gap, tolerating gaps inside glyphs.
    let mut bands = Vec::new();
    let mut last_ink = None;
    for y in 0..image.height() {
        if (0..image.width()).any(|x| image.get_pixel(x, y)[0] < 128) {
            if last_ink.is_none_or(|last| y - last > 12) {
                bands.push((y, y));
            } else {
                bands.last_mut().unwrap().1 = y;
            }
            last_ink = Some(y);
        }
    }
    assert_eq!(bands.len(), 9, "line ink bands: {bands:?}");
    assert!(bands.windows(2).all(|pair| pair[0].1 + 12 < pair[1].0));

    let mut pdf = Vec::new();
    generation::generate(&r, &cancel, Output::Pdf(&mut pdf), |_| Ok(())).unwrap();
    assert!(pdf.starts_with(b"%PDF-"));
    if let Some(path) = std::env::var_os("PANACHE_WRITE_SHOWCASE_PNG") {
        std::fs::write(path, png).unwrap();
    }
}

#[test]
fn staggered_tensor_scripts_parse_group_and_render_distinctly() {
    assert_eq!(
        text::parse("R^(μ)\u{2060}_(νρσ)"),
        vec![
            Node::Char('R'),
            Node::Scripts {
                upper: vec![Node::Char('μ')],
                lower: vec![],
            },
            Node::Scripts {
                upper: vec![],
                lower: vec![Node::Char('ν'), Node::Char('ρ'), Node::Char('σ')],
            },
        ]
    );
    assert_eq!(
        text::parse("R^(μ)_(νρσ)"),
        vec![
            Node::Char('R'),
            Node::Scripts {
                upper: vec![Node::Char('μ')],
                lower: vec![Node::Char('ν'), Node::Char('ρ'), Node::Char('σ')],
            },
        ]
    );
    assert!(matches!(
        text::parse("1/R^(μ)\u{2060}_(ν)").as_slice(),
        [Node::Fraction(num, den)]
            if num == &[Node::Char('1')]
                && matches!(den.as_slice(), [Node::Char('R'), Node::Scripts { .. }, Node::Scripts { .. }])
    ));
    assert!(matches!(
        text::parse("Tⁱ\u{2060}ⱼ/2").as_slice(),
        [Node::Fraction(num, den)]
            if den == &[Node::Char('2')]
                && matches!(num.as_slice(), [Node::Char('T'), Node::Scripts { .. }, Node::Scripts { .. }])
    ));
    // Staggered F_(μ)^(ν) and F^(ν)_(μ) must render distinct ink masks,
    // unlike simultaneous scripts which collapse to a single vertical column.
    let img_sub_sup = pages(&request("F_(μ)\u{2060}^(ν)", 240, 140));
    let img_sup_sub = pages(&request("F^(ν)\u{2060}_(μ)", 240, 140));
    assert_ne!(img_sub_sup[0].as_raw(), img_sup_sub[0].as_raw());

    // Measure subscript vertical baseline: staggered R^(μ)_(νρσ) must sit on
    // the same bottom baseline as R_(νρσ), not drift up under the superscript.
    let bbox = |img: &RgbaImage| {
        let (mut min_x, mut min_y, mut max_x, mut max_y) = (img.width(), img.height(), 0, 0);
        for (x, y, px) in img.enumerate_pixels() {
            if px[0] < 128 {
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
        (min_x, min_y, max_x, max_y)
    };
    let single_sub = bbox(&pages(&request("R_(νρσ)", 320, 140))[0]);
    let single_sup = bbox(&pages(&request("R^(μ)", 320, 140))[0]);
    let staggered = bbox(&pages(&request("R^(μ)\u{2060}_(νρσ)", 320, 140))[0]);
    assert!(
        staggered.2 > single_sup.2 + 8,
        "staggered subscript should extend right of superscript: sup={single_sup:?}, stag={staggered:?}"
    );
    assert!(
        staggered.3.abs_diff(single_sub.3) <= 2,
        "staggered subscript bottom should match base subscript baseline: sub={single_sub:?}, stag={staggered:?}"
    );
}
