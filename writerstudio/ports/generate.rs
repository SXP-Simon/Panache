// Generate paper and plotter samples from the same Panache request.
use handwriting_core::{
    Cancellation, FontBook, Limits, Parameters, RenderRequest, render,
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
    let ink = render(r, &cancel, |i, im| {
        if i == 0 {
            im.save(format!("{name}.png")).unwrap();
        }
        Ok(())
    });
    if let Err(e) = ink {
        println!("{name}: raster error {:?}", e);
        return;
    }
    for (mode, suffix) in [(Mode::Hybrid, "H"), (Mode::Centerline, "C")] {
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
    for (name, el) in [
        (
            "series",
            r"\draw (0,0) to[short,o-o] (2,0) to[short,o-o] (4,0);",
        ),
        (
            "inclined",
            r"\draw (0,0) to[short,o-o] (2,1) to[short,o-o] (3,-1);",
        ),
        (
            "vertical",
            r"\draw (0,0) to[short,o-o] (0,2) to[short,o-o] (0,4);",
        ),
        (
            "mixed",
            r"\draw (0,0) to[short,*-o] (2,0) to[short,o-*] (4,0);",
        ),
        (
            "closed",
            r"\draw (0,0) to[short,*-*] (2,0) to[short,*-*] (4,0);",
        ),
        ("origin", r"\draw (0,0) -- (1,0) node[ocirc]{};"),
    ] {
        let source = format!(r"\begin{{circuitikz}}{el}\end{{circuitikz}}");
        let mut r = request(&source, true);
        for (size, seed) in [(46., 23), (22., 23), (61., 23), (46., 32)] {
            r.params.font_size = size;
            r.params.seed = seed;
            output(&r, &format!("{name}-{size}-{seed}"));
        }
    }
}
