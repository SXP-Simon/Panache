// Render the full transparent page and export a hybrid WriterStudio document.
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
            width: Some(640),
            height: Some(540),
            font_size: 46.,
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

fn edit(r: &mut RenderRequest, scale: u8, opacity: u8) {
    r.params.fine_edits = None;
    if r.params.fine_edit && (scale != 100 || opacity != 100) {
        let (key, boxes) = fine_edit::inspect_page(r, 1, &Cancellation::default()).unwrap();
        r.params.fine_edits = Some(Adjustments {
            key,
            glyphs: boxes
                .iter()
                .map(|b| Adjustment {
                    id: b.id,
                    dx: 0,
                    dy: 0,
                    scale,
                    angle: 0,
                    opacity,
                    opacity_ramp: None,
                    warp: None,
                    color: None,
                    thickness: 0,
                    softness: 0,
                })
                .collect(),
        });
    }
}

fn main() {
    use handwriting_core::MathWritingStyle;
    let mut r = request("⟦ ÷ | ÷ ; ── ; ÷ | ÷ ⟧", true);
    r.params.math_writing_style = MathWritingStyle::Loose;
    r.params.perturb_x_sigma = 0.;
    r.params.perturb_y_sigma = 0.;
    r.params.perturb_theta_sigma = 0.;
    let cancel = Cancellation::default();
    for (width, fine, scale, opacity, size, mm) in [
        (2000, false, 100, 100, 1., 10.),
        (2000, true, 100, 100, 1., 10.),
        (1256, true, 50, 100, 1., 10.),
        (1256, true, 50, 1, 1., 10.),
        (344, false, 100, 100, 1., 10.),
        (344, true, 50, 100, 1., 10.),
        (640, true, 100, 100, 24., 148.),
        (640, true, 100, 100, 1., 148.),
        (640, true, 50, 100, 1., 148.),
        (640, false, 100, 100, 1., 148.),
    ] {
        r.params.width = Some(width);
        r.params.height = Some(width);
        r.params.font_size = size;
        r.params.fine_edit = fine;
        edit(&mut r, scale, opacity);
        let name = format!("page{width}-{fine}-{scale}-{opacity}-{size}-{mm}");
        render(&r, &cancel, |_, im| {
            im.save(format!("{name}.png")).unwrap();
            Ok(())
        })
        .unwrap();
        let options = Options {
            width_mm: mm,
            pen_mm: 0.35,
            compensation: Compensation::Off,
            mode: Mode::Hybrid,
            page: None,
        };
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
