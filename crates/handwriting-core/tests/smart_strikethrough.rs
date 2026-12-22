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
fn smart_strikethrough_skips_digits_and_math_and_draws_on_prose() {
    let base = Parameters {
        font_size: 44.,
        line_spacing: 80.,
        width: Some(720),
        height: Some(260),
        seed: 11,
        strikethrough_probability: 1.0,
        ..Parameters::default()
    };
    assert!(!base.smart_strikethrough);
    let math_only_no_strike = render_one(
        "123 + 456 = 579",
        "霞鹜文楷",
        Parameters {
            strikethrough_probability: 0.,
            smart_strikethrough: true,
            ..base.clone()
        },
    );
    let math_only_smart = render_one(
        "123 + 456 = 579",
        "霞鹜文楷",
        Parameters {
            smart_strikethrough: true,
            ..base.clone()
        },
    );
    assert_eq!(math_only_no_strike, math_only_smart);

    let legacy = render_one("今天天气真好适合写作业", "霞鹜文楷", base.clone());
    let smart = render_one(
        "今天天气真好适合写作业",
        "霞鹜文楷",
        Parameters {
            smart_strikethrough: true,
            ..base
        },
    );
    assert_ne!(legacy, smart);
}
