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

fn edit(id: u32, opacity: u8) -> Adjustment {
    Adjustment {
        id,
        dx: 9,
        dy: 5,
        scale: 108,
        angle: 13,
        opacity,
        opacity_ramp: None,
        warp: None,
        color: None,
        thickness: 0,
        softness: 0,
    }
}

fn main() {
    use handwriting_core::fonts::LatinFont;
    use std::fs;
    let prior = std::env::args().nth(2);
    let mut r = request("0123456789\nABCDEF\n端点中文测量", true);
    r.params.latin_font = Some(LatinFont::Handlee);
    r.params.latin_digits = true;
    let cancel = Cancellation::default();
    for (name, text, flow, digit, latin) in [
        ("both", "0123456789\nABCDEF\n端点中文测量", 0, -1., -1.),
        ("digit", "0123456789\nABCDEF\n端点中文测量", 0, -1., 0.),
        ("latin", "0123456789\nABCDEF\n端点中文测量", 0, 0., -1.),
        ("flow", "0123456789\nABCDEF\n端点中文测量", 70, -1., -1.),
        ("plain", "0123456789\nABCDEF\n端点中文测量", 0, 0., 0.),
        ("positive", "0123456789\nABCDEF\n端点中文测量", 0, 0.5, 1.),
        ("none", "端点中文测量", 0, -1., -1.),
        ("math", "AB 198\n∫ √x θ  ∑ 端点", 0, -1., -1.),
        ("grid", "AB 198\n⟦ 10 | AB ; ── ; 88 | xy ⟧", 0, -1., -1.),
    ] {
        r.text = text.to_owned();
        r.params.latin_flow = flow;
        r.params.digit_thickness = digit;
        r.params.latin_thickness = latin;
        r.params.fine_edits = None;
        let (key, boxes) = fine_edit::inspect_page(&r, 1, &cancel).unwrap();
        let old_key = prior
            .as_ref()
            .map(|dir| fs::read_to_string(format!("{dir}/{name}.key")).unwrap())
            .unwrap_or_else(|| key.clone());
        fs::write(format!("{name}.key"), &key).unwrap();
        println!(
            "{} key unchanged: {} count {}",
            name,
            key == old_key,
            boxes.len()
        );
        for (stage, k) in [("local", key), ("replay", old_key)] {
            r.params.fine_edits = Some(Adjustments {
                key: k.clone(),
                glyphs: vec![edit(boxes[0].id, 75), edit(boxes[1].id, 0)],
            });
            let (used, stored) = fine_edit::inspect_page(&r, 1, &cancel).unwrap();
            assert_eq!(used, k);
            let dims = stored
                .iter()
                .map(|b| {
                    format!(
                        "{} {:?} {} {:?}",
                        b.id, b.bounds, b.baseline, b.source_utf16
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            fs::write(format!("{name}-{stage}.geometry"), dims).unwrap();
            output(&r, &format!("{name}-{stage}"));
        }
    }
}
