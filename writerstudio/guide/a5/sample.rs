//! A5 试笔。三份工程与透明原稿共用同一份排版请求。
use handwriting_core::{
    Cancellation, Error, FontBook, Limits, Parameters, RenderRequest, export,
    fonts::LatinFont,
    render,
    writerstudio::{self, Compensation, Mode, Options},
};
use std::{env, fs, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args_os().skip(1);
    let fonts =
        PathBuf::from(args.next().ok_or("请给出 Panache 源码目录")?).join("assets/font_assets");
    let out = PathBuf::from(args.next().ok_or("请给出新目录")?);
    fs::create_dir(&out)?;
    let text = include_str!("input.txt").trim_end();
    let primary = FontBook::load(&fs::read(fonts.join("神韵英子楷书.ttf"))?)?;
    let request = RenderRequest {
        text: text.to_owned(),
        fonts: FontBook::with_text_fallbacks(primary, text, |name| {
            let bytes =
                fs::read(fonts.join(name)).map_err(|e| Error::new("read_font", e.to_string()))?;
            FontBook::load(&bytes).map(Some)
        })?,
        background: None,
        extra_backgrounds: vec![],
        limits: Limits::default(),
        params: Parameters {
            width: Some(1480),
            height: Some(2100),
            font_size: 70.,
            line_spacing: 124.,
            left_margin: 330.,
            right_margin: 155.,
            top_margin: 260.,
            bottom_margin: 160.,
            strikethrough_probability: 0.,
            font_size_sigma: 0.,
            word_spacing_sigma: 1.,
            perturb_x_sigma: 1.,
            perturb_y_sigma: 1.,
            perturb_theta_sigma: 0.009,
            ink_layers: true,
            hand_drawn_tables: true,
            latin_font: Some(LatinFont::PatrickHand),
            latin_digits: true,
            latin_font_scale: 107,
            seed: 0,
            preview: false,
            transparent_background: true,
            ..Parameters::default()
        },
    };
    let cancel = Cancellation::default();
    render(&request, &cancel, |index, image| {
        assert_eq!(index, 0);
        fs::write(out.join("paper.png"), export::png(&image)?)
            .map_err(|e| Error::new("write_png", e.to_string()))
    })?;
    for (name, compensation) in [
        ("off", Compensation::Off),
        ("light", Compensation::Light),
        ("full", Compensation::Full),
    ] {
        let options = Options {
            width_mm: 148.,
            pen_mm: 0.35,
            mode: Mode::Hybrid,
            compensation,
            page: None,
        };
        let book = writerstudio::generate(&request, options, &cancel, |_| Ok(()))?;
        assert_eq!(book.pages().len(), 1);
        book.write(
            fs::File::create_new(out.join(format!("{name}.wsproj")))?,
            &cancel,
        )?;
    }
    Ok(())
}
