//! End-to-end geometry and rendering checks for tall enclosing math delimiters.
use handwriting_core::{
    Cancellation, FontBook, Limits, MathWritingStyle, Parameters, RenderRequest, render,
};
use image::RgbaImage;
use std::{fs, path::PathBuf};

fn font(name: &str) -> FontBook {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/font_assets")
        .join(name);
    FontBook::new(&fs::read(path).unwrap(), &[]).unwrap()
}

fn render_one(source: &str, font: &FontBook, style: MathWritingStyle, size: f32) -> RgbaImage {
    let request = RenderRequest {
        text: source.into(),
        fonts: font.clone(),
        background: None,
        extra_backgrounds: Vec::new(),
        limits: Limits::default(),
        params: Parameters {
            width: Some(1100),
            height: Some(500),
            font_size: size,
            line_spacing: size * 2.8,
            left_margin: 50.,
            right_margin: 50.,
            top_margin: 80.,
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
            seed: 20261223,
            preview: false,
            ..Parameters::default()
        },
    };
    let mut pages = Vec::new();
    render(&request, &Cancellation::default(), |_, img| {
        pages.push(img);
        Ok(())
    })
    .unwrap();
    assert_eq!(pages.len(), 1, "expected single page for {source}");
    pages.remove(0)
}

fn is_ink(img: &RgbaImage, x: u32, y: u32) -> bool {
    img[(x, y)][0] < 200
}

fn ink_bbox(img: &RgbaImage) -> (u32, u32, u32, u32) {
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (img.width(), img.height(), 0, 0);
    for (x, y, p) in img.enumerate_pixels() {
        if p[0] < 200 {
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
    }
    assert!(min_x <= max_x && min_y <= max_y, "no ink found");
    (min_x, min_y, max_x, max_y)
}

fn column_band_ys(img: &RgbaImage, x0: u32, x1: u32) -> (u32, u32) {
    let (mut min_y, mut max_y) = (img.height(), 0);
    for x in x0..=x1.min(img.width() - 1) {
        for y in 0..img.height() {
            if is_ink(img, x, y) {
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
    }
    assert!(min_y <= max_y, "no ink in columns {x0}..={x1}");
    (min_y, max_y)
}

fn ink_runs_on_row(img: &RgbaImage, y: u32, x0: u32, x1: u32) -> usize {
    let mut runs = 0;
    let mut inside = false;
    for x in x0..=x1.min(img.width() - 1) {
        let on = is_ink(img, x, y);
        if on && !inside {
            runs += 1;
        }
        inside = on;
    }
    runs
}

#[test]
fn tall_enclosing_delimiters_cover_fraction_across_fonts_and_styles() {
    let size = 40.;
    let samples = [
        "((a)/(p))",
        "(0,(π)/(2)]",
        "[-½,½)",
        "|(z-a)/(1-āz)|",
        "||(x)/(||x||)||",
        "⌊(n)/(pᵏ)⌋",
        "⌈(m)/(k)⌉",
        "⟨(u)/(||u||),v⟩",
        "{(x)/(y) | y≠0}",
    ];
    for font_name in ["云烟体.ttf", "李国夫手写体.ttf", "霞鹜文楷.ttf"] {
        let book = font(font_name);
        for style in [MathWritingStyle::Neat, MathWritingStyle::Loose] {
            let ref_paren = render_one("(x)", &book, style, size);
            let (_, r_top, _, r_bot) = ink_bbox(&ref_paren);
            let single_h = r_bot - r_top;
            for src in samples {
                let img = render_one(src, &book, style, size);
                let (x0, top, x1, bot) = ink_bbox(&img);
                let edge_w = (size * 0.45) as u32;
                let (l_top, l_bot) = column_band_ys(&img, x0, x0 + edge_w);
                let (rt_top, rt_bot) = column_band_ys(&img, x1.saturating_sub(edge_w), x1);
                let min_tall = (single_h as f32 * 1.35) as u32;
                assert!(
                    l_bot - l_top >= min_tall,
                    "{font_name}/{style:?}/{src}: left delimiter too short ({} vs {single_h})",
                    l_bot - l_top
                );
                assert!(
                    rt_bot - rt_top >= min_tall,
                    "{font_name}/{style:?}/{src}: right delimiter too short ({} vs {single_h})",
                    rt_bot - rt_top
                );
                // Left and right delimiters span practically the whole vertical bounds of the expression.
                assert!(
                    l_top <= top + 4 && l_bot + 4 >= bot,
                    "{font_name}/{style:?}/{src}: left ({l_top}..{l_bot}) misses body ({top}..{bot})"
                );
                assert!(
                    rt_top <= top + 4 && rt_bot + 4 >= bot,
                    "{font_name}/{style:?}/{src}: right ({rt_top}..{rt_bot}) misses body ({top}..{bot})"
                );
            }
        }
    }
}

#[test]
fn double_norm_and_middle_bar_render_distinct_full_height_strokes() {
    let book = font("云烟体.ttf");
    let size = 44.;

    // Outer double norm has two tall vertical strokes on both left and right edges.
    let norm = render_one("||(x)/(||x||)||", &book, MathWritingStyle::Neat, size);
    let (x0, top, x1, bot) = ink_bbox(&norm);
    let mid_y = (top + bot) / 2;
    let check_w = (size * 0.35) as u32;
    let left_runs = ink_runs_on_row(&norm, top + 6, x0, x0 + check_w);
    let right_runs = ink_runs_on_row(&norm, top + 6, x1.saturating_sub(check_w), x1);
    assert_eq!(left_runs, 2, "expected two outer left norm strokes");
    assert_eq!(right_runs, 2, "expected two outer right norm strokes");
    assert_eq!(
        ink_runs_on_row(&norm, mid_y, x0, x0 + check_w),
        2,
        "left norm bars must stay separated across midline"
    );
    assert_eq!(
        ink_runs_on_row(&norm, bot - 6, x0, x0 + check_w),
        2,
        "left norm bars must reach bottom"
    );

    // Conditional expectation middle bar spans full height between the outer brackets.
    let cond = render_one("𝔼[(X-μ)/(σ) | Z]", &book, MathWritingStyle::Neat, size);
    let (cx0, ctop, cx1, cbot) = ink_bbox(&cond);
    let mut found_mid_bar = false;
    for x in (cx0 + (cx1 - cx0) / 2)..cx1.saturating_sub((size * 0.4) as u32) {
        let mut hits = 0;
        for y in ctop..=cbot {
            if is_ink(&cond, x, y) {
                hits += 1;
            }
        }
        if hits >= ((cbot - ctop) as f32 * 0.85) as usize {
            found_mid_bar = true;
            break;
        }
    }
    assert!(
        found_mid_bar,
        "expected a full-height middle vertical bar in conditional expectation"
    );
}

#[test]
fn trailing_scripts_attach_to_tall_delimiter_shoulders() {
    let book = font("云烟体.ttf");
    let size = 44.;

    // ((1+x)/(1-x))ⁿ -> superscript stays in upper half above the midline.
    let pow_base = render_one("((1+x)/(1-x))", &book, MathWritingStyle::Neat, size);
    let (_, _, base_x1, _) = ink_bbox(&pow_base);
    let pow = render_one("((1+x)/(1-x))ⁿ", &book, MathWritingStyle::Neat, size);
    let (_, ptop, px1, pbot) = ink_bbox(&pow);
    let pmid = (ptop + pbot) / 2;
    assert!(
        px1 > base_x1 + 2,
        "superscript missing right of base: base_x1={base_x1}, px1={px1}"
    );
    let (sup_top, sup_bot) = column_band_ys(&pow, base_x1 + 2, px1);
    assert!(
        sup_bot <= pmid && sup_top <= ptop + (size * 0.35) as u32,
        "superscript drifted down: sup=({sup_top}..{sup_bot}) vs body=({ptop}..{pbot})"
    );

    // {(1)/(n)}ₙ₌₁^(∞) -> both upper ∞ and lower n=1 sit near upper/lower brace ends.
    let brace_base = render_one("{(1)/(n)}", &book, MathWritingStyle::Neat, size);
    let (_, _, brace_x1, _) = ink_bbox(&brace_base);
    let seq = render_one("{(1)/(n)}ₙ₌₁^(∞)", &book, MathWritingStyle::Neat, size);
    let (_, stop, sx1, sbot) = ink_bbox(&seq);
    let smid = (stop + sbot) / 2;
    assert!(
        sx1 > brace_x1 + 2,
        "scripts missing right of brace: brace_x1={brace_x1}, sx1={sx1}"
    );
    let (sc_top, sc_bot) = column_band_ys(&seq, brace_x1 + 2, sx1);
    assert!(
        sc_top < smid && sc_bot > smid,
        "expected upper and lower scripts flanking brace height: script=({sc_top}..{sc_bot}) mid={smid}"
    );
}

#[test]
fn mixed_prose_keeps_outer_chinese_parens_single_line() {
    let book = font("云烟体.ttf");
    let size = 40.;
    let img = render_one(
        "(当 x ∈ (0, (π)/(2)] 时)",
        &book,
        MathWritingStyle::Neat,
        size,
    );
    let (x0, top, x1, bot) = ink_bbox(&img);
    let ref_img = render_one("(x)", &book, MathWritingStyle::Neat, size);
    let (_, rtop, _, rbot) = ink_bbox(&ref_img);
    let single_h = rbot - rtop;
    let edge_w = (size * 0.25) as u32;
    let (l_top, l_bot) = column_band_ys(&img, x0, x0 + edge_w);
    let (rt_top, rt_bot) = column_band_ys(&img, x1.saturating_sub(edge_w), x1);
    assert!(
        l_bot - l_top <= single_h + 6,
        "outer prose '(' stretched unexpectedly: {} vs {single_h}",
        l_bot - l_top
    );
    assert!(
        rt_bot - rt_top <= single_h + 6,
        "outer prose ')' stretched unexpectedly: {} vs {single_h}",
        rt_bot - rt_top
    );
    assert!(
        bot - top >= (single_h as f32 * 1.35) as u32,
        "inner (0, π/2] should still stretch inside prose parens"
    );
}

#[test]
fn double_brackets_angles_scalar_norms_and_fallback_render_cleanly() {
    let book = font("云烟体.ttf");
    let size = 40.;
    let ref_img = render_one("(x)", &book, MathWritingStyle::Neat, size);
    let (_, rtop, _, rbot) = ink_bbox(&ref_img);
    let single_h = rbot - rtop;

    for src in [
        "〚(a)/(b)〛",
        "⟪(u)/(v),w⟫",
        "k||(a)/(b)||",
        "c‖(a)/(b)‖",
        "||x|-(1)/(n)| + ||y||",
        "|(a)/(b) ± |c||",
        "{(x)/(y)|x≡|y|}",
    ] {
        let img = render_one(src, &book, MathWritingStyle::Neat, size);
        let (_, top, _, bot) = ink_bbox(&img);
        assert!(
            bot - top >= (single_h as f32 * 1.35) as u32,
            "{src}: expected stretched height, got {} vs {single_h}",
            bot - top
        );
    }

    // Non-stretched fallback inside a tall span (short boxed char whose height stays close to `(`).
    let fallback = render_one("(⟦ box: x ⟧)", &book, MathWritingStyle::Neat, size);
    let (fx0, ftop, fx1, fbot) = ink_bbox(&fallback);
    assert!(fx1 > fx0 && fbot > ftop, "fallback must emit visible ink");
}
