// Generate paper and plotter samples from the same Panache request.
use handwriting_core::{
    Cancellation, FontBook, Limits, Parameters, RenderRequest,
    writerstudio::{self, Compensation, Mode, Options},
};
use std::{fs, path::Path};
fn request(text: &str, fine: bool) -> RenderRequest {
    RenderRequest {
        text: text.to_owned(),
        params: Parameters {
            width: Some(740),
            height: Some(1050),
            font_size: 46.,
            line_spacing: 80.,
            left_margin: 76.,
            top_margin: 108.,
            right_margin: 65.,
            bottom_margin: 84.,
            preview: false,
            seed: 23,
            strikethrough_probability: 0.,
            font_size_sigma: 0.,
            hand_drawn_tables: true,
            perturb_theta_sigma: 0.04,
            perturb_x_sigma: 2.,
            perturb_y_sigma: 1.,
            ink_layers: true,
            fine_edit: fine,
            transparent_background: true,
            ..Parameters::default()
        },
        fonts: FontBook::new(
            &fs::read(
                Path::new(&std::env::args().nth(1).unwrap())
                    .join("crates/handwriting-core/assets/latin/Handlee-Regular.ttf"),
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
fn output(r: &RenderRequest, name: &str) {
    let cancel = Cancellation::default();
    for (mode, suffix) in [(Mode::Hybrid, "H")] {
        let options = Options {
            width_mm: 148.,
            pen_mm: 0.35,
            compensation: Compensation::Off,
            mode,
            page: None,
        };
        let book = writerstudio::generate(r, options, &cancel, |_| Ok(()));
        if let Err(e) = book {
            println!("{name}: trace error {:?}", e);
            continue;
        }
        let book = book.unwrap();
        let data = std::fs::File::create(format!("{name}.{suffix}.wsproj")).unwrap();
        book.write(data, &cancel).unwrap();
        let pg = &book.pages()[0];
        println!(
            "{name} {suffix} {} {} {}",
            pg.native_strokes(),
            pg.stroke_count(),
            pg.travel_mm()
        );
    }
}
fn main() {
    for (name, end) in [
        ("straight", "(2,0)"),
        ("vertical", "(0,2)"),
        ("slope", "(2,1)"),
        ("straight18", "(2.8,0.06)"),
        ("slope2", "(-2,1.6)"),
        ("slope3", "(0.1,-2)"),
    ] {
        let source =
            format!(r"\begin{{circuitikz}}\draw (0,0) to[short,o-o] {end};\end{{circuitikz}}");
        let mut rq = request(&source, true);
        for size in [
            9, 13, 17, 20, 21, 22, 23, 24, 28, 31, 32, 34, 45, 46, 48, 50, 54, 58, 64, 76,
        ] {
            rq.params.font_size = size as f32;
            output(&rq, &format!("{name}-{size}"));
        }
    }
    for d in [0.1, 0.2, 0.4, 0.6, 1., 1.6, 2.2, 4.0] {
        let mut source = String::from(
            r"\begin{circuitikz}\draw (-2,0) to[short,o-o] (0,0) to[short,o-o] (2,0);",
        );
        source += &format!(r"\draw (0,0) to[short,o-o] (2,{d});\end{{circuitikz}}");
        let mut rq = request(&source, true);
        for size in [13, 21, 22, 24, 27, 36, 44, 46, 52, 64] {
            rq.params.font_size = size as f32;
            output(&rq, &format!("three{d}-{size}"));
        }
    }
}
