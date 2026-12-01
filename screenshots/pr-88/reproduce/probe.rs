use handwriting_core::{
    Cancellation, FontBook, Limits, Parameters, RenderRequest, export, fine_edit, render,
};
use std::{env, fs, path::Path, time::Instant};

fn main() {
    let args: Vec<_> = env::args().collect();
    let dir = Path::new(&args[1]);
    fs::create_dir_all(dir).unwrap();
    let font = FontBook::load(&fs::read("assets/font_assets/云烟体.ttf").unwrap()).unwrap();
    let (metrics, raster) = font.rasterize('湖', 40.);
    let mut pgm = format!("P5\n{} {}\n255\n", metrics.width, metrics.height).into_bytes();
    pgm.extend(raster);
    fs::write(dir.join("source.pgm"), pgm).unwrap();
    let fonts = FontBook::from_fonts(font, vec![]);
    let base = Parameters {
        width: Some(320),
        height: Some(320),
        font_size: 40.,
        line_spacing: 75.,
        perturb_theta_sigma: 0.,
        perturb_x_sigma: 0.,
        perturb_y_sigma: 0.,
        ink_depth_sigma: 0.,
        font_size_sigma: 0.,
        word_spacing_sigma: 0.,
        strikethrough_probability: 0.,
        transparent_background: true,
        ..Default::default()
    };
    for profile in ["identity", "rotated", "fine", "page", "fine-page"] {
        if args.get(2).is_some_and(|a| a != profile) {
            continue;
        }
        let mut p = base.clone();
        let mut text = String::from("湖");
        if profile == "rotated" {
            p.perturb_x_sigma = 1.;
            p.perturb_y_sigma = 1.;
            p.perturb_theta_sigma = 0.09;
        }
        if profile == "fine" {
            p.fine_edit = true;
        }
        if profile.ends_with("page") {
            text = "孤山寺北贾亭西，水面初平云脚低。几处早莺争暖树，谁家新燕啄春泥。\n".repeat(30);
            p.width = Some(1654);
            p.height = Some(2339);
            p.font_size = 48.;
            p.line_spacing = 66.;
            p.perturb_x_sigma = 1.;
            p.perturb_y_sigma = 1.;
            p.perturb_theta_sigma = 0.035;
            p.fine_edit = profile == "fine-page";
        }
        let mut r = RenderRequest {
            text,
            params: p,
            background: None,
            limits: Limits::default(),
            fonts: fonts.clone(),
        };
        if profile == "fine" {
            let (key, units) = fine_edit::inspect_page(&r, 1, &Cancellation::default()).unwrap();
            let id = units[0].id;
            r.params.fine_edits = Some(fine_edit::Adjustments {
                key,
                glyphs: vec![fine_edit::Adjustment {
                    id,
                    dx: 8,
                    dy: 4,
                    scale: 150,
                    angle: 17,
                    opacity: 100,
                    opacity_ramp: None,
                    color: None,
                    thickness: 0,
                    softness: 0,
                    warp: None,
                }],
            });
        }
        let mut times = vec![];
        let mut pages = 0;
        for i in 0..if profile.ends_with("page") { 4 } else { 1 } {
            let start = Instant::now();
            pages = render(&r, &Cancellation::default(), |index, img| {
                if i == 0 && index == 0 {
                    fs::write(dir.join(format!("{profile}.png")), export::png(&img)?).unwrap();
                }
                Ok(())
            })
            .unwrap();
            times.push(start.elapsed().as_millis());
        }
        println!("{profile} pages={pages} ms={times:?}");
    }
}
