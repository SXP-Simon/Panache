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

fn output(r: &RenderRequest, name: &str) {
    let cancel = Cancellation::default();
    let ink = render(r, &cancel, |i, im| {
        if i == 0 {
            im.save(format!("{name}.png")).unwrap();
        }
        Ok(())
    });
    ink.unwrap();
    for (mode, suffix) in [(Mode::Hybrid, "H"), (Mode::Centerline, "C")] {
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
fn body() {
    use handwriting_core::fonts::LatinFont;
    let mut r = request("0123456789\nABCDEF\n端点中文测量", true);
    for (key, font, digit) in [
        ("split", Some(LatinFont::Handlee), true),
        ("main", None, false),
        ("latin", Some(LatinFont::PatrickHand), false),
    ] {
        r.params.latin_font = font;
        r.params.latin_digits = digit;
        for fine in [true, false] {
            r.params.fine_edit = fine;
            for (name, d, l, g, op) in [
                ("off", 0., 0., 0., 100),
                ("digit", -2., 0., 0., 100),
                ("latin", 0., -2., 0., 100),
                ("both", -2., -2., 0., 100),
                ("faded", -2., -2., -2., 45),
                ("control", 0., 0., -2., 45),
                ("both1", -1., -1., 0., 100),
            ] {
                r.params.digit_thickness = d;
                r.params.latin_thickness = l;
                r.params.ink_thickness = g;
                r.params.ink_opacity = op;
                output(&r, &format!("{key}-{fine}-{name}"));
            }
        }
    }
}

fn grouped() {
    use handwriting_core::fonts::LatinFont;
    let mut r = request("", true);
    r.params.latin_font = Some(LatinFont::Handlee);
    r.params.latin_digits = true;
    for (key, source) in [
        ("table", "⟦ 10 | AB ; ── ; 88 | xy ⟧\n端点中文测量"),
        ("flow", "0123456789\nABCDEF\n端点中文测量"),
        ("hidden", "0123456789\nABCDEF\n端点中文测量"),
    ] {
        r.text = source.into();
        r.params.latin_flow = if key == "flow" { 70 } else { 0 };
        r.params.hand_drawn_tables = true;
        r.params.ink_opacity = if key == "hidden" { 1 } else { 100 };
        r.params.fill[3] = if key == "hidden" { 117 } else { 255 };
        for t in [0., -2.] {
            r.params.digit_thickness = t;
            r.params.latin_thickness = t;
            output(
                &r,
                &format!("{key}-{}", if t < 0. { "thin" } else { "normal" }),
            );
        }
    }
}
fn hidden_by_local_opacity() {
    use handwriting_core::fonts::LatinFont;
    let mut r = request("0123456789\n端点中文测量", true);
    r.params.latin_font = Some(LatinFont::Handlee);
    r.params.latin_digits = true;
    r.params.digit_thickness = -2.;
    r.params.ink_opacity = 40;
    let (key, boxes) = fine_edit::inspect_page(&r, 1, &Cancellation::default()).unwrap();
    for opacity in [0, 1, 2] {
        r.params.fine_edits = Some(Adjustments {
            key: key.clone(),
            glyphs: boxes
                .iter()
                .take(10)
                .map(|b| Adjustment {
                    id: b.id,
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
                })
                .collect(),
        });
        output(&r, &format!("fade-{opacity}"));
    }
}

fn main() {
    body();
    grouped();
    hidden_by_local_opacity();
}
