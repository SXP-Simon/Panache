use handwriting_core::{Cancellation, FontBook, Limits, Parameters, RenderRequest, render};

fn book(name: &str) -> FontBook {
    let bytes = std::fs::read(format!(
        "{}/../../assets/font_assets/{name}.ttf",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    FontBook::new(&bytes, &[]).unwrap()
}

fn render_one(text: &str, font: &str, params: Parameters) -> image::RgbaImage {
    let req = RenderRequest {
        text: text.to_owned(),
        params,
        background: None,
        extra_backgrounds: Vec::new(),
        fonts: book(font),
        limits: Limits::default(),
    };
    let mut pages = Vec::new();
    render(&req, &Cancellation::default(), |_, img| {
        pages.push(img);
        Ok(())
    })
    .unwrap();
    pages.into_iter().next().unwrap()
}

#[test]
fn auto_math_stroke_weight_changes_drawn_math_and_defaults_off() {
    let base = Parameters {
        font_size: 56.,
        line_spacing: 110.,
        width: Some(640),
        height: Some(260),
        seed: 7,
        strikethrough_probability: 0.,
        ..Parameters::default()
    };
    assert!(!base.auto_math_stroke_weight);
    let off = render_one("√(a² + b²) = (x + y)/2", "霞鹜漫黑", base.clone());
    let on = render_one(
        "√(a² + b²) = (x + y)/2",
        "霞鹜漫黑",
        Parameters {
            auto_math_stroke_weight: true,
            ..base
        },
    );
    assert_ne!(off, on);
}
