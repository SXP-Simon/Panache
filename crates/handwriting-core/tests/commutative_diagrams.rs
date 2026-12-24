//! End-to-end rendering of commutative diagrams through the production page pipeline.
use handwriting_core::{
    Cancellation, FontBook, Limits, MathWritingStyle, Parameters, RenderRequest, export, render,
    text::{self, Node},
};
use image::RgbaImage;
use std::{fs, path::PathBuf};

fn samples() -> Vec<(String, String)> {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("fixtures/commutative-diagrams.json")).unwrap();
    cases
        .iter()
        .map(|case| {
            let field = |key: &str| case[key].as_str().unwrap().to_owned();
            (field("id"), field("prepared"))
        })
        .collect()
}

fn layout(width: u32, style: MathWritingStyle) -> Parameters {
    Parameters {
        width: Some(width),
        height: Some(900),
        font_size: 40.,
        line_spacing: 72.,
        left_margin: 40.,
        right_margin: 40.,
        top_margin: 30.,
        bottom_margin: 30.,
        strikethrough_probability: 0.,
        math_writing_style: style,
        preview: false,
        seed: 20261223,
        ..Parameters::default()
    }
}

fn pages(text: &str, font: &str, params: Parameters) -> Vec<RgbaImage> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets");
    let load = |name: &str| FontBook::load(&fs::read(dir.join(name)).unwrap());
    let fonts =
        FontBook::with_text_fallbacks(load(font).unwrap(), text, |name| load(name).map(Some))
            .unwrap();
    let request = RenderRequest {
        text: text.into(),
        fonts,
        background: None,
        extra_backgrounds: Vec::new(),
        limits: Limits::default(),
        params,
    };
    let mut pages = Vec::new();
    render(&request, &Cancellation::default(), |_, page| {
        pages.push(page);
        Ok(())
    })
    .unwrap();
    pages
}

fn ink_columns(page: &RgbaImage) -> (u32, u32) {
    let xs = page
        .enumerate_pixels()
        .filter(|(_, _, p)| p[0] < 200)
        .map(|(x, _, _)| x);
    xs.fold((u32::MAX, 0), |(low, high), x| (low.min(x), high.max(x)))
}

#[test]
fn samples_fit_wide_and_narrow_pages_in_both_writing_styles() {
    let samples = samples();
    std::thread::scope(|scope| {
        for (id, text) in &samples {
            scope.spawn(move || {
                for (font, style, width) in [
                    ("云烟体.ttf", MathWritingStyle::Neat, 1200),
                    ("李国夫手写体.ttf", MathWritingStyle::Loose, 480),
                ] {
                    let pages = pages(text, font, layout(width, style));
                    assert_eq!(pages.len(), 1, "{id} {font} {width}");
                    let (left, right) = ink_columns(&pages[0]);
                    assert!(left >= 38 && right <= width - 38, "{id} {font} {width}");
                    assert!(right - left > width / 4, "{id} {font} {width}");
                }
            });
        }
    });
}

#[test]
fn fine_print_on_a_narrow_page_is_still_drawn() {
    let (_, text) = &samples()[0];
    for font_size in [8.1, 8.5, 8.9] {
        let params = Parameters {
            font_size,
            font_size_sigma: 0.,
            line_spacing: 20.,
            ..layout(130, MathWritingStyle::Neat)
        };
        let page = pages(text, "云烟体.ttf", params);
        let (left, right) = ink_columns(&page[0]);
        assert!(left >= 38 && right <= 92, "{font_size}: {left}..{right}");
        assert!(right - left > 25, "{font_size}: {left}..{right}");
    }
}

#[test]
fn an_incomplete_block_is_written_out_instead_of_dropped() {
    let source = r#"⟦ diagram: {"grid":[1,1],"nodes":[[0,0,"A"]],"edges":[{"from":0,"to":3}]} ⟧"#;
    assert!(
        text::parse(source)
            .iter()
            .all(|node| matches!(node, Node::Char(_)))
    );
    let page = pages(source, "云烟体.ttf", layout(1200, MathWritingStyle::Neat));
    let (left, right) = ink_columns(&page[0]);
    assert!(right - left > 600);
}

#[test]
fn diagrams_export_to_pdf_and_png() {
    let page = pages(
        &samples()[0].1,
        "云烟体.ttf",
        layout(1200, MathWritingStyle::Neat),
    )
    .remove(0);
    let mut pdf = export::PdfExport::new();
    pdf.add(&page).unwrap();
    assert!(pdf.finish().starts_with(b"%PDF-"));
    assert!(export::png(&page).unwrap().starts_with(b"\x89PNG"));
}
