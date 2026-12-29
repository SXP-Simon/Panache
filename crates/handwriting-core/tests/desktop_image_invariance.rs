use handwriting_core::{
    Cancellation, FontBook, LayoutStyle, Limits, Parameters, RenderRequest,
    generation::{self, Output},
    writerstudio::{GcodeConfig, HpglConfig, PenLift, PlotterFormat, ServoDialect, SvgGrouping},
};
use std::{fs, io::Cursor, path::Path};

fn load_wenkai() -> FontBook {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    let bytes = fs::read(&path).expect("read LXGW WenKai font");
    FontBook::new(&bytes, &[]).expect("parse LXGW WenKai font")
}

fn clone_req(req: &RenderRequest) -> RenderRequest {
    RenderRequest {
        text: req.text.clone(),
        fonts: req.fonts.clone(),
        params: req.params.clone(),
        limits: req.limits.clone(),
        background: req.background.clone(),
        extra_backgrounds: req.extra_backgrounds.clone(),
    }
}

fn base_request(fonts: FontBook, layout_style: LayoutStyle) -> RenderRequest {
    let text = "桌面体验零回归测试：∫_0^1 x^2 dx = 1/3\n\
                | 项目 | 数值 |\n\
                | --- | --- |\n\
                | 电阻 | 10 Ω |\n\
                \\begin{circuitikz}\\draw (0,0) to[R] (2,0);\\end{circuitikz}\n\
                气包司可月";
    RenderRequest {
        text: text.into(),
        fonts,
        params: Parameters {
            width: Some(800),
            height: Some(1000),
            left_margin: 48.,
            right_margin: 48.,
            top_margin: 56.,
            bottom_margin: 48.,
            line_spacing: 64.,
            font_size: 32.,
            layout_style,
            seed: 42,
            preview: true,
            full_preview: true,
            strikethrough_probability: 0.0,
            ..Parameters::default()
        },
        limits: Limits::default(),
        background: None,
        extra_backgrounds: vec![],
    }
}

fn render_all(req: &RenderRequest) -> (Vec<Vec<u8>>, Vec<u8>, Vec<u8>) {
    let cancel = Cancellation::default();
    let mut previews = Vec::new();
    let mut preview_req = clone_req(req);
    preview_req.params.preview = true;
    preview_req.params.pdf_save = false;
    generation::generate(
        &preview_req,
        &cancel,
        Output::Preview(&mut |_, png| {
            previews.push(png);
            Ok(())
        }),
        |_| Ok(()),
    )
    .expect("render PNG preview");

    let mut pdf_bytes = Vec::new();
    let mut pdf_req = clone_req(req);
    pdf_req.params.preview = false;
    pdf_req.params.pdf_save = true;
    generation::generate(&pdf_req, &cancel, Output::Pdf(&mut pdf_bytes), |_| Ok(()))
        .expect("render PDF");

    let mut zip_bytes = Vec::new();
    let mut zip_req = clone_req(req);
    zip_req.params.preview = false;
    zip_req.params.pdf_save = false;
    generation::generate(
        &zip_req,
        &cancel,
        Output::Zip(&mut Cursor::new(&mut zip_bytes)),
        |_| Ok(()),
    )
    .expect("render ZIP");

    (previews, pdf_bytes, zip_bytes)
}

#[test]
fn desktop_png_pdf_zip_are_byte_identical_across_unused_plotter_settings() {
    let fonts = load_wenkai();
    for style in [LayoutStyle::Standard, LayoutStyle::Homework] {
        for (fine_edit, ink_layers) in [(false, false), (true, false), (false, true)] {
            let mut clean = base_request(fonts.clone(), style);
            clean.params.fine_edit = fine_edit;
            clean.params.ink_layers = ink_layers;
            let (clean_pngs, clean_pdf, clean_zip) = render_all(&clean);
            assert!(!clean_pngs.is_empty());
            assert!(clean_pdf.starts_with(b"%PDF-"));
            assert!(clean_zip.starts_with(b"PK"));

            let mut tweaked = clone_req(&clean);
            tweaked.params.plotter_format = PlotterFormat::Gcode;
            tweaked.params.plotter_svg_grouping = SvgGrouping::Preview;
            tweaked.params.plotter_max_segment_mm = Some(0.5);
            tweaked.params.plotter_gcode = GcodeConfig {
                lift: PenLift::Servo {
                    dialect: ServoDialect::KlipperSetServo,
                    pen_up_pwm: 35,
                    pen_down_pwm: 95,
                    dwell_ms: 120,
                    servo_pin: 0,
                },
                dot_dwell_ms: 80,
                merge_gap_mm: 0.4,
                ..GcodeConfig::default()
            };
            tweaked.params.plotter_hpgl = HpglConfig {
                velocity_cm_s: Some(30),
                force: Some(4),
                park_mm: Some([10.0, 20.0]),
                merge_gap_mm: 0.3,
                ..HpglConfig::default()
            };

            let (tweaked_pngs, tweaked_pdf, tweaked_zip) = render_all(&tweaked);
            assert_eq!(
                clean_pngs, tweaked_pngs,
                "PNG drifted for {style:?} fine={fine_edit} ink={ink_layers}"
            );
            assert_eq!(
                clean_pdf, tweaked_pdf,
                "PDF drifted for {style:?} fine={fine_edit} ink={ink_layers}"
            );
            assert_eq!(
                clean_zip, tweaked_zip,
                "ZIP drifted for {style:?} fine={fine_edit} ink={ink_layers}"
            );
        }
    }
}
