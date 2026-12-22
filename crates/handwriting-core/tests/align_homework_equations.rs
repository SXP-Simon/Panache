use handwriting_core::{
    Cancellation, FontBook, LayoutStyle, Limits, Parameters, RenderRequest, render,
};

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
fn align_homework_equations_shifts_derivation_lines_under_relation() {
    let text = "解：f(x) = x² + 2x + 1\n= (x + 1)²\n= 4";
    let base = Parameters {
        layout_style: LayoutStyle::Homework,
        font_size: 40.,
        line_spacing: 72.,
        width: Some(760),
        height: Some(360),
        seed: 5,
        strikethrough_probability: 0.,
        ..Parameters::default()
    };
    assert!(!base.align_homework_equations);
    let off = render_one(text, "霞鹜文楷", base.clone());
    let on = render_one(
        text,
        "霞鹜文楷",
        Parameters {
            align_homework_equations: true,
            ..base
        },
    );
    assert_ne!(off, on);
}
