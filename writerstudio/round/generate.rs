// Generate fine-edited circuit junctions near and away from ring-count boundaries.
use handwriting_core::{
    Cancellation, FontBook, Limits, Parameters, RenderRequest,
    fine_edit::{self, Adjustment, Adjustments},
    render,
    writerstudio::{self, Compensation, Mode, Options},
};
use std::{fs, path::Path};
fn main() {
    let repo = std::env::args().nth(1).unwrap();
    let font =
        fs::read(Path::new(&repo).join("crates/handwriting-core/assets/latin/Handlee-Regular.ttf"))
            .unwrap();
    let cancel = Cancellation::default();
    for (name, w, h, paper, size, angle, scale) in [
        ("a5", 1464, 2077, 148., 46., 30, 100),
        ("a4", 1541, 2179, 210., 46., 17, 121),
        ("small", 984, 1396, 148., 22., 17, 121),
        ("control", 740, 1050, 148., 46., 0, 100),
        ("off-boundary", 740, 1050, 148., 46., 17, 121),
    ] {
        let mut r = RenderRequest {
            text: r"\begin{circuitikz}\draw (0,0) to[short,*-*] (2,0);\end{circuitikz}".into(),
            params: Parameters {
                width: Some(w),
                height: Some(h),
                font_size: size,
                line_spacing: 80.,
                left_margin: 76.,
                top_margin: 108.,
                right_margin: 65.,
                bottom_margin: 84.,
                preview: false,
                seed: 23,
                strikethrough_probability: 0.,
                font_size_sigma: 0.,
                perturb_theta_sigma: 0.04,
                perturb_x_sigma: 2.,
                perturb_y_sigma: 1.,
                ink_layers: true,
                fine_edit: true,
                transparent_background: true,
                ..Parameters::default()
            },
            fonts: FontBook::new(&font, &[]).unwrap(),
            limits: Limits::default(),
            background: None,
            extra_backgrounds: vec![],
        };
        let (key, boxes) = fine_edit::inspect_page(&r, 1, &cancel).unwrap();
        assert_eq!(boxes.len(), 1);
        let id = boxes[0].id;
        r.params.fine_edits = Some(Adjustments {
            key,
            glyphs: vec![Adjustment {
                id,
                dx: 28,
                dy: 36,
                scale,
                angle,
                opacity: 100,
                opacity_ramp: None,
                warp: None,
                color: None,
                thickness: 0,
                softness: 0,
            }],
        });
        render(&r, &cancel, |i, image| {
            assert_eq!(i, 0);
            image.save(format!("{name}.png")).unwrap();
            Ok(())
        })
        .unwrap();
        for (mode, suffix) in [(Mode::Hybrid, "H"), (Mode::Centerline, "C")] {
            let book = writerstudio::generate(
                &r,
                Options {
                    width_mm: paper,
                    pen_mm: 0.35,
                    compensation: Compensation::Off,
                    mode,
                    page: None,
                },
                &cancel,
                |_| Ok(()),
            )
            .unwrap();
            book.write(
                fs::File::create(format!("{name}.{suffix}.wsproj")).unwrap(),
                &cancel,
            )
            .unwrap();
            let page = &book.pages()[0];
            println!(
                "{name} {suffix} {} {} {:.6}",
                page.stroke_count(),
                page.native_strokes(),
                page.travel_mm()
            );
        }
    }
}
