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
    // Pure digits/math should never get struck out when smart_strikethrough is enabled.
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

    // Chinese prose triggers smart hand-drawn strikethrough and differs from legacy single slash.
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
