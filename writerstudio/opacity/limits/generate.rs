// Compare twenty levels of pen opacity with an untinted original illustration.
use handwriting_core::{
    Cancellation, FontBook, Limits, Parameters, RenderRequest,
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

fn main() {
    let source = format!(
        "A B  6.09\n⟦ A | B ; ── ; 3 | 9 ⟧\n{}",
        include_str!("chart.txt").trim_end()
    );
    let mut r = request(&source, false);
    r.params.height = Some(550);
    r.params.bottom_margin = 32.;
    for a in [
        0, 1, 5, 20, 31, 33, 34, 35, 39, 40, 43, 50, 55, 60, 66, 75, 80, 85, 90, 100,
    ] {
        r.params.ink_opacity = a;
        let cancel = Cancellation::default();
        for (mode, s) in [(Mode::Hybrid, "H"), (Mode::Centerline, "C")] {
            let opt = Options {
                width_mm: 148.,
                pen_mm: 0.35,
                compensation: Compensation::Off,
                mode,
                page: None,
            };
            let b = writerstudio::generate(&r, opt, &cancel, |_| Ok(())).unwrap();
            assert_eq!(b.pages().len(), 1);
            b.write(
                std::fs::File::create(format!("o{a}.{s}.wsproj")).unwrap(),
                &cancel,
            )
            .unwrap();
        }
    }
}
