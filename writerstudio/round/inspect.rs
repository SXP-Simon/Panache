#[cfg(test)]
mod sample_radii {
    use crate::{
        Cancellation, FontBook, Limits, Parameters, RenderRequest,
        fine_edit::{self, Adjustment, Adjustments},
        render,
        writerstudio::Mode,
    };
    use std::{fs, path::Path};
    #[test]
    fn inspect_prequantization_bases() {
        let repo = env!("CARGO_MANIFEST_DIR");
        let font = fs::read(Path::new(&repo).join("assets/latin/Handlee-Regular.ttf")).unwrap();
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
            render::render_with_paths(
                &r,
                &cancel,
                0..1,
                None,
                true,
                Some(Mode::Hybrid),
                |_, _, lines| {
                    for (i, dot) in lines.dots.iter().enumerate() {
                        let mut values = vec![
                            serde_json::json!(name),
                            serde_json::json!(i),
                            serde_json::json!(w),
                            serde_json::json!(h),
                            serde_json::json!(paper),
                        ];
                        for (x, y) in dot {
                            values.push(serde_json::json!(f64::from(*x)));
                            values.push(serde_json::json!(f64::from(*y)));
                        }
                        println!("RADIUS_SAMPLE {}", serde_json::json!(values));
                    }
                    Ok(())
                },
            )
            .unwrap();
        }
    }
}
