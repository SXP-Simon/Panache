// Render the same transparent page and both plotter paths.
use handwriting_core::{
    Cancellation, FontBook, Limits, Parameters, RenderRequest,
    fine_edit::{self, Adjustment, Adjustments},
    render,
    writerstudio::{self, Compensation, Mode, Options},
};
const WIRE: &str = r"\begin{circuitikz}\draw (0,0) -- (3,0);\end{circuitikz}";
const CIRC: &str = r"\begin{circuitikz}\draw (0,0) -- (3,0); \draw (1.5,-1) -- (1.5,1); \draw (1.5,0) node[circ]{}; \end{circuitikz}";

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
fn main() {
    let cancel = Cancellation::default();
    let mut r = request(&format!("AB\n{}\n{}", WIRE, CIRC), true);
    let (key, boxes) = fine_edit::inspect_page(&r, 1, &cancel).unwrap();

    let id = boxes.iter().find(|b| b.is_native_diagram).unwrap().id;
    for opacity in [0, 20, 35, 55, 100] {
        r.params.fine_edits = Some(Adjustments {
            key: key.clone(),
            glyphs: vec![Adjustment {
                id,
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
        output(&r, &format!("opacity{opacity}"));
    }
}
