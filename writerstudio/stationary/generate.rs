// Render the full transparent page and export a hybrid WriterStudio document.
use handwriting_core::{
    Cancellation, FontBook, Limits, Parameters, RenderRequest, render,
    writerstudio::{self, Compensation, Mode, Options},
};
fn request(text: &str, fine: bool) -> RenderRequest {
    RenderRequest {
        text: text.to_owned(),
        params: Parameters {
            width: Some(2080),
            height: Some(420),
            font_size: 24.,
            line_spacing: 80.,
            left_margin: 76.,
            top_margin: 42.,
            right_margin: 65.,
            bottom_margin: 84.,
            preview: false,
            seed: 23,
            strikethrough_probability: 0.,
            font_size_sigma: 0.,
            hand_drawn_tables: true,
            perturb_theta_sigma: 0.,
            perturb_x_sigma: 0.,
            perturb_y_sigma: 0.,
            ink_layers: true,
            fine_edit: fine,
            transparent_background: true,
            ..Parameters::default()
        },
        fonts: FontBook::new(
            &std::fs::read(
                std::path::Path::new(&std::env::args().nth(1).unwrap())
                    .join("assets/font_assets/神韵英子楷书.ttf"),
            )
            .unwrap(),
            &[],
        )
        .unwrap(),
        limits: Limits::default(),
        background: None,
        extra_backgrounds: vec![],
    }
}

fn main() {
    let mut r = request("", false);
    let cancel = Cancellation::default();
    let options = Options {
        width_mm: 208.,
        pen_mm: 0.35,
        compensation: Compensation::Off,
        mode: Mode::Hybrid,
        page: None,
    };
    for (j, body) in [
        r"\draw (0,0) to[open,o-o] (500,0);\draw (100,30) -- (180,30);",
        r"\draw (0,0) -- (500,0);\draw (250,30) node[ocirc]{};",
        r"\draw (0,0) -- (500,0);\draw (250,30) to[open,o-o] (320,30);",
        r"\draw (0,0) to[short,o-o] (500,0);",
        r"\draw (0,0) to[open,o-o] (4,0);\draw (0,1) -- (4,1);",
    ]
    .iter()
    .enumerate()
    {
        r.text = format!(r"\begin{{circuitikz}}{body}\end{{circuitikz}}");
        let name = format!("case{j}");
        if let Err(e) = render(&r, &cancel, |_, im| {
            im.save(format!("{name}.png")).unwrap();
            Ok(())
        }) {
            println!("{name} render error={e}");
            continue;
        }
        match writerstudio::generate(&r, options, &cancel, |_| Ok(())) {
            Ok(book) => {
                let data = std::fs::File::create(format!("{name}.wsproj")).unwrap();
                book.write(data, &cancel).unwrap();
                let pg = &book.pages()[0];
                println!(
                    "{name} native={} total={}",
                    pg.native_strokes(),
                    pg.stroke_count()
                );
            }
            Err(e) => println!("{name} error={e}"),
        }
    }
}
