//! 交换图的真实引擎样张：斜向、跨格、弯曲、长标签、坐标投影与各种线型。
//! Usage: commutative_diagram_gallery OUTPUT_DIR
#[path = "support/diagram_fonts.rs"]
mod diagram_fonts;
use handwriting_core::{
    Cancellation, Limits, MathWritingStyle, Parameters, RenderRequest, export, render,
};
use std::{env, fs, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = PathBuf::from(
        env::args_os()
            .nth(1)
            .ok_or("usage: commutative_diagram_gallery OUTPUT_DIR")?,
    );
    fs::create_dir_all(&output)?;
    let scenes: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../tests/fixtures/commutative-diagrams.json"))?;
    for scene in &scenes {
        let (Some(id), Some(text)) = (scene["id"].as_str(), scene["prepared"].as_str()) else {
            return Err("invalid fixture".into());
        };
        let fonts = diagram_fonts::for_text("云烟体.ttf", text)?;
        for (style, width) in [("neat", 1400), ("loose", 1400), ("narrow", 640)] {
            let request = RenderRequest {
                text: text.into(),
                fonts: fonts.clone(),
                background: None,
                extra_backgrounds: Vec::new(),
                limits: Limits::default(),
                params: Parameters {
                    width: Some(width),
                    height: Some(960),
                    font_size: 52.,
                    line_spacing: 90.,
                    left_margin: 50.,
                    right_margin: 50.,
                    top_margin: 40.,
                    bottom_margin: 40.,
                    background_ruled: true,
                    strikethrough_probability: 0.,
                    math_writing_style: if style == "loose" {
                        MathWritingStyle::Loose
                    } else {
                        MathWritingStyle::Neat
                    },
                    preview: false,
                    seed: 20261223,
                    ..Parameters::default()
                },
            };
            render(&request, &Cancellation::default(), |index, image| {
                fs::write(
                    output.join(format!("{id}-{style}-{}.png", index + 1)),
                    export::png(&image)?,
                )
                .unwrap();
                Ok(())
            })?;
        }
    }
    Ok(())
}
