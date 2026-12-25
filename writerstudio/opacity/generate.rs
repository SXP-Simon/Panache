// Render the same transparent page and both plotter paths.
use handwriting_core::{
    Cancellation, FontBook, Limits, Parameters, RenderRequest,
    fine_edit::{self, Adjustment, Adjustments},
    render,
    writerstudio::{self, Compensation, Mode, Options},
};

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
            &std::fs::read(
                std::path::Path::new(&std::env::args().nth(1).unwrap())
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

fn output(r: &RenderRequest, name: &str, local: bool) {
    let cancel = Cancellation::default();
    render(r, &cancel, |i, im| {
        assert_eq!(i, 0);
        im.save(format!("{name}.png")).unwrap();
        Ok(())
    })
    .unwrap();
    for (mode, suffix) in [(Mode::Hybrid, "H"), (Mode::Centerline, "C")] {
        if local && suffix == "C" {
            continue;
        }
        for (compensation, c) in [
            (Compensation::Off, "off"),
            (Compensation::Light, "light"),
            (Compensation::Full, "full"),
        ] {
            if !local && c != "off" {
                continue;
            }
            let options = Options {
                width_mm: 148.,
                pen_mm: 0.35,
                compensation,
                mode,
                page: None,
            };
            let file = format!("{name}.{suffix}.{c}");
            match writerstudio::generate(r, options, &cancel, |_| Ok(())) {
                Ok(book) => {
                    let pg = &book.pages()[0];
                    println!(
                        "{file} {} {} {:.3}",
                        pg.native_strokes(),
                        pg.stroke_count(),
                        pg.travel_mm()
                    );
                    book.write(
                        std::fs::File::create(format!("{file}.wsproj")).unwrap(),
                        &cancel,
                    )
                    .unwrap();
                }
                Err(e) => println!("{file} {}", e.code),
            }
        }
    }
}
fn main() {
    let cancel = Cancellation::default();
    let chart = include_str!("chart.txt").trim_end();
    for (model, fine, layers) in [
        ("flat", false, true),
        ("fine", true, true),
        ("direct", false, false),
    ] {
        for (test, opacity, alpha, weight, pen) in [
            ("base", 100, 255, 0., false),
            ("low", 22, 255, 0., false),
            ("tint", 100, 56, 0., false),
            ("mix", 60, 100, 0., false),
            ("plus", 22, 255, 0.6, false),
            ("minus", 22, 255, -1., false),
            ("none", 0, 255, 0., false),
            ("hidden", 100, 0, 0., false),
            ("tinted", 22, 255, 0., true),
            ("only", 22, 255, 0., false),
        ] {
            if !layers && (opacity != 100 || pen) {
                continue;
            }
            let body = if test == "only" {
                chart.to_string()
            } else {
                format!("A B  6.09\n⟦ A | B ; ── ; 3 | 9 ⟧\n{chart}")
            };
            let mut r = request(&body, fine);
            r.params.ink_layers = layers;
            r.params.fill[3] = alpha;
            r.params.ink_opacity = opacity;
            r.params.ink_thickness = weight;
            r.params.illustration_uses_pen = pen;
            output(&r, &format!("{model}-{test}"), false);
        }
    }
    for (global, tint) in [
        (100, 255),
        (40, 255),
        (25, 255),
        (100, 102),
        (8, 255),
        (1, 255),
    ] {
        let mut r = request("B\nB", true);
        r.params.ink_opacity = global;
        r.params.fill[3] = tint;
        r.params.font_size = 122.;
        r.params.line_spacing = 170.;
        r.params.perturb_x_sigma = 0.;
        r.params.perturb_y_sigma = 0.;
        r.params.perturb_theta_sigma = 0.;
        r.params.ink_depth_sigma = 0.;
        let (key, boxes) = fine_edit::inspect_page(&r, 1, &cancel).unwrap();
        for opacity in [0, 25, 30, 100] {
            r.params.fine_edits = Some(Adjustments {
                key: key.clone(),
                glyphs: vec![Adjustment {
                    id: boxes[1].id,
                    dx: 0,
                    dy: 0,
                    scale: 100,
                    angle: 0,
                    opacity,
                    opacity_ramp: None,
                    warp: None,
                    color: None,
                    thickness: 0,
                    softness: 0,
                }],
            });
            output(&r, &format!("pair-{global}-{tint}-{opacity}"), true);
        }
    }
}
