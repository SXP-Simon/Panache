use handwriting_core::{Cancellation, FontBook, Limits, Parameters, RenderRequest, render};
use image::{GrayImage, Luma};
use std::{fs, path::Path};

fn crop_ink(mask: &GrayImage) -> GrayImage {
    let mut bounds = (mask.width(), mask.height(), 0, 0);
    for (x, y, _) in mask.enumerate_pixels().filter(|(_, _, p)| p[0] != 0) {
        bounds = (
            bounds.0.min(x),
            bounds.1.min(y),
            bounds.2.max(x + 1),
            bounds.3.max(y + 1),
        );
    }
    let (x, y, right, bottom) = bounds;
    assert!(right > x && bottom > y);
    image::imageops::crop_imm(mask, x, y, right - x, bottom - y).to_image()
}

#[test]
fn transparent_page_preserves_font_coverage_through_each_render_path() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/云烟体.ttf");
    let font = FontBook::load(&fs::read(path).unwrap()).unwrap();
    let (metrics, pixels) = font.rasterize('湖', 40.);
    let raw = GrayImage::from_raw(metrics.width as u32, metrics.height as u32, pixels).unwrap();
    let fonts = FontBook::from_fonts(font, vec![]);
    for (ink_layers, fine_edit) in [(false, false), (true, false), (false, true)] {
        for opacity in [255, 128] {
            let expected = GrayImage::from_fn(raw.width(), raw.height(), |x, y| {
                Luma([((u32::from(raw[(x, y)][0]) * u32::from(opacity) + 127) / 255) as u8])
            });
            let request = RenderRequest {
                text: "湖".into(),
                fonts: fonts.clone(),
                background: None,
                extra_backgrounds: Vec::new(),
                limits: Limits::default(),
                params: Parameters {
                    width: Some(320),
                    height: Some(320),
                    font_size: 40.,
                    line_spacing: 75.,
                    ink_layers,
                    fine_edit,
                    transparent_background: true,
                    fill: [33, 66, 99, opacity],
                    font_size_sigma: 0.,
                    perturb_x_sigma: 0.,
                    perturb_y_sigma: 0.,
                    perturb_theta_sigma: 0.,
                    ink_depth_sigma: 0.,
                    strikethrough_probability: 0.,
                    ..Parameters::default()
                },
            };
            let mut reference = None;
            let pages = render(&request, &Cancellation::default(), |_, page| {
                assert!(
                    page.pixels()
                        .filter(|p| p[3] != 0)
                        .all(|p| p.0[..3] == [33, 66, 99])
                );
                let alpha =
                    GrayImage::from_fn(page.width(), page.height(), |x, y| Luma([page[(x, y)][3]]));
                let actual = crop_ink(&alpha);
                let expected = crop_ink(&expected);
                assert_eq!(actual.dimensions(), expected.dimensions());
                assert!(
                    actual == expected,
                    "font coverage changed: layered={ink_layers}, fine={fine_edit}, alpha={opacity}"
                );
                reference = Some(page);
                Ok(())
            })
            .unwrap();
            assert_eq!(pages, 1);
            let mut white_paper = request;
            white_paper.params.transparent_background = false;
            let transparent = reference.unwrap();
            render(&white_paper, &Cancellation::default(), |_, paper| {
                for (actual, ink) in paper.pixels().zip(transparent.pixels()) {
                    let alpha = u32::from(ink[3]);
                    for (channel, pen) in actual.0[..3].iter().zip([33u32, 66, 99]) {
                        assert_eq!(
                            u32::from(*channel),
                            (255 * (255 - alpha) + pen * alpha + 127) / 255
                        );
                    }
                }
                Ok(())
            })
            .unwrap();
        }
    }
}
