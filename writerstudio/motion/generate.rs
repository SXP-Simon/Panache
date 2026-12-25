// Render transparent ink and the corresponding hybrid plotter project.
use handwriting_core::{
    Cancellation, FontBook, Limits, Parameters, RenderRequest, render,
    writerstudio::{self, Compensation, Mode, Options},
};
fn request(text: &str, fine: bool) -> RenderRequest {
    RenderRequest {
        text: text.to_owned(),
        params: Parameters {
            width: Some(840),
            height: Some(460),
            font_size: 46.,
            line_spacing: 104.,
            left_margin: 76.,
            top_margin: 42.,
            right_margin: 65.,
            bottom_margin: 46.,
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

fn output(r: &RenderRequest, name: &str) {
    let cancel = Cancellation::default();
    let ink = render(r, &cancel, |i, im| {
        if i == 0 {
            im.save(format!("{name}.png")).unwrap();
        }
        Ok(())
    });
    ink.unwrap();
    for (mode, suffix) in [(Mode::Hybrid, "H")] {
        let options = Options {
            width_mm: 148.,
            pen_mm: 0.35,
            compensation: Compensation::Off,
            mode,
            page: None,
        };
        let book = writerstudio::generate(r, options, &cancel, |_| Ok(()));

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
    use handwriting_core::fonts::LatinFont::*;
    let mut r = request("0123456789\nABCDEF\n端点中文测量", true);
    r.params.latin_digits = true;
    for font in [Handlee, PatrickHand, IndieFlower, Kalam, ShadowsIntoLight] {
        r.params.latin_font = Some(font);
        for size in [30, 46, 59] {
            r.params.font_size = size as f32;
            for fine in [true, false] {
                r.params.fine_edit = fine;
                for seed in [23, 912] {
                    r.params.seed = seed;
                    for thin in [0, 1, 2] {
                        r.params.latin_thickness = -(thin as f64);
                        r.params.digit_thickness = -(thin as f64);
                        output(&r, &format!("{font:?}-{size}-{fine}-{seed}-{thin}"));
                    }
                }
            }
        }
    }
}
