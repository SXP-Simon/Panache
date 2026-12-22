//! 2026-10-15：自然公式字距、正文方格节奏与复合墨迹共同扰动的真实像素回归。
use handwriting_core::*;
use image::RgbaImage;
use std::{path::PathBuf, sync::OnceLock};
fn request(text: &str) -> RenderRequest {
    static FONTS: OnceLock<FontBook> = OnceLock::new();
    let fonts = FONTS.get_or_init(|| {
        FontBook::new(
            &std::fs::read(
                PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("../../assets/font_assets/云烟体.ttf"),
            )
            .unwrap(),
            &[],
        )
        .unwrap()
    });
    RenderRequest {
        text: text.into(),
        fonts: fonts.clone(),
        background: None,
        extra_backgrounds: Vec::new(),
        limits: Limits::default(),
        params: Parameters {
            width: Some(440),
            height: Some(320),
            font_size: 40.,
            line_spacing: 70.,
            word_spacing: 0.,
            left_margin: 30.,
            right_margin: 30.,
            top_margin: 30.,
            bottom_margin: 30.,
            font_size_sigma: 0.,
            word_spacing_sigma: 0.,
            line_spacing_sigma: 0.,
            perturb_x_sigma: 0.,
            perturb_y_sigma: 0.,
            perturb_theta_sigma: 0.,
            ink_depth_sigma: 0.,
            strikethrough_probability: 0.,
            preview: false,
            ..Parameters::default()
        },
    }
}
fn page(request: &RenderRequest) -> RgbaImage {
    let mut pages = vec![];
    render(request, &Cancellation::default(), |_, image| {
        pages.push(image);
        Ok(())
    })
    .unwrap();
    assert_eq!(pages.len(), 1);
    pages.remove(0)
}
fn ink_crop(image: &RgbaImage, grid: bool) -> RgbaImage {
    let ink: Vec<_> = image
        .enumerate_pixels()
        .filter(|(_, _, p)| p[0] < 128)
        .map(|(x, y, _)| (x, y))
        .collect();
    let minx = ink.iter().map(|p| p.0).min().unwrap();
    let maxx = ink.iter().map(|p| p.0).max().unwrap();
    let miny = ink.iter().map(|p| p.1).min().unwrap();
    let maxy = ink.iter().map(|p| p.1).max().unwrap();
    let crop =
        image::imageops::crop_imm(image, minx, miny, maxx - minx + 1, maxy - miny + 1).to_image();
    if !grid {
        return crop;
    }
    // 用贯穿表身的外框对齐两次渲染，四角收笔在框外可长短不同。
    let mut vertical = (0..crop.width()).filter(|&x| {
        (0..crop.height())
            .filter(|&y| crop[(x, y)][0] < 128)
            .count() as u32
            > crop.height() * 9 / 10
    });
    let mut horizontal = (0..crop.height()).filter(|&y| {
        (0..crop.width()).filter(|&x| crop[(x, y)][0] < 128).count() as u32 > crop.width() * 9 / 10
    });
    let left = vertical.next().unwrap();
    let right = vertical.next_back().unwrap();
    let top = horizontal.next().unwrap();
    let bottom = horizontal.next_back().unwrap();
    image::imageops::crop_imm(&crop, left, top, right - left + 1, bottom - top + 1).to_image()
}
#[test]
fn grid_keeps_formulas_natural_and_chinese_cell_rhythm() {
    let normal = request("x=ab²+cₙ");
    let mut grid = request("x=ab²+cₙ");
    grid.params.grid_layout = true;
    assert!(
        page(&normal) == page(&grid),
        "formula must not expand into one full cell per symbol"
    );
    let mut chinese = request("中中中");
    chinese.params.grid_layout = true;
    let image = page(&chinese);
    let left = image::imageops::crop_imm(&image, 30, 0, 40, 320).to_image();
    let middle = image::imageops::crop_imm(&image, 70, 0, 40, 320).to_image();
    assert!(
        left == middle,
        "Chinese cells must retain their 40px rhythm"
    );
}
#[test]
fn narrow_grid_paper_uses_actual_width_for_double_digit_circles() {
    let mut normal = request("⑩⑳㉑㊿⑩⑳㉑㊿");
    normal.params.width = Some(220);
    normal.params.height = Some(520);
    let mut grid = request(&normal.text);
    grid.params.width = normal.params.width;
    grid.params.height = normal.params.height;
    grid.params.grid_layout = true;
    assert!(
        page(&normal) == page(&grid),
        "circled digits must wrap with their true advance, including CJK code points"
    );
}
#[test]
fn nonzero_translation_moves_whole_formula_without_detaching_ink_components() {
    for source in [
        "    xₙ²",
        "    √(a²+b²)",
        "    (a)/(b)",
        "    (AB)⃗",
        "⟦ 点对 | SNN ; ── ; (1,2) | 0 ; ── ; (1,4) | 1 ; ── ; (3,4) | 0 ⟧",
        "⟦ X | 0  1 ; ── ; P | (8)/(15)  (7)/(15) ⟧",
        "⟦ a ┆ b ; ╌╌ ; c ┆ d ⟧",
    ] {
        let grid = source.starts_with('⟦');
        let baseline = ink_crop(&page(&request(source)), grid);
        for seed in 1..=8 {
            let mut shifted = request(source);
            shifted.params.perturb_x_sigma = 2.;
            shifted.params.perturb_y_sigma = 3.;
            shifted.params.seed = seed;
            let actual = ink_crop(&page(&shifted), grid);
            // A fractional translation shares coverage between adjacent samples.
            // Only hand-drawn fraction bars and radical roofs may vary by two pixels.
            let radius = if source.contains('√') || source.contains(")/(") {
                2
            } else {
                1
            };
            for (a, b) in [(&baseline, &actual), (&actual, &baseline)] {
                assert!(
                    a.width().abs_diff(b.width()) <= 2 && a.height().abs_diff(b.height()) <= 2,
                    "{source}/{seed}: compound bounds changed"
                );
                for (x, y, _) in a.enumerate_pixels().filter(|(_, _, p)| p[0] < 128) {
                    assert!(
                        (-radius..=radius).any(|dx| (-radius..=radius).any(|dy| {
                            b.get_pixel_checked((x as i32 + dx) as u32, (y as i32 + dy) as u32)
                                .is_some_and(|p| p[0] < 224)
                        })),
                        "{source}/{seed}: unmatched ink at ({x}, {y})"
                    );
                }
            }
        }
    }
}

#[test]
fn monospaced_ink_is_clipped_to_the_physical_page_with_spacing_compensation() {
    let mut req = request("湖湖湖湖湖湖湖");
    req.params.width = Some(120);
    req.params.height = Some(120);
    req.params.left_margin = 0.;
    req.params.right_margin = 0.;
    req.params.top_margin = 0.;
    req.params.bottom_margin = 0.;
    req.params.font_size = 20.;
    req.params.line_spacing = 30.;
    req.params.word_spacing = 10.;
    req.params.monospaced = true;
    let image = page(&req);
    assert_eq!(image.dimensions(), (120, 120));
    assert!(
        image
            .enumerate_pixels()
            .any(|(x, _, p)| x >= 100 && p[0] < 128)
    );
}

#[test]
fn rotated_compound_ink_stays_inside_paper_margins() {
    for source in [
        "xₙ²",
        "√(a²+b²+c²+d²+e²)",
        "(a+b+c)/(x+y+z)",
        "(AB)⃗",
        "⟦ 点对 | SNN ; ── ; (1,2) | 0 ; ── ; (1,4) | 1 ; ── ; (3,4) | 0 ⟧",
        "⟦ X | 0  1 ; ── ; P | (8)/(15)  (7)/(15) ⟧",
        "⟦ a ┆ b ; ╌╌ ; c ┆ d ⟧",
    ] {
        for seed in 1..=8 {
            let mut varied = request(source);
            varied.params.perturb_x_sigma = 2.;
            varied.params.perturb_y_sigma = 3.;
            varied.params.perturb_theta_sigma = 0.05;
            varied.params.seed = seed;
            let image = page(&varied);
            for (x, y, pixel) in image.enumerate_pixels() {
                if pixel[0] < 128 {
                    assert!(
                        x >= 30 && y >= 30 && x < 410 && y < 290,
                        "{source}/{seed}: ink outside paper ({x},{y})"
                    );
                }
            }
        }
    }
}

#[test]
fn subscript_and_superscript_share_one_subpixel_translation() {
    let mut req = request("    xₙ²");
    let base = page(&req);
    let centroid = |img: &RgbaImage| {
        let (mut mass, mut mx, mut my) = (0., 0., 0.);
        for (x, y, p) in img.enumerate_pixels() {
            let ink = f64::from(255 - p[0]);
            mass += ink;
            mx += ink * f64::from(x);
            my += ink * f64::from(y);
        }
        (mx / mass, my / mass)
    };
    let (cx, cy) = centroid(&base);
    let mut fractional = false;
    req.params.perturb_x_sigma = 2.;
    req.params.perturb_y_sigma = 3.;
    for seed in 1..=8 {
        req.params.seed = seed;
        let shifted = page(&req);
        let (nx, ny) = centroid(&shifted);
        let (dx, dy) = (nx - cx, ny - cy);
        fractional |= (dx - dx.round()).abs() > 0.1 || (dy - dy.round()).abs() > 0.1;
        let mut max_error = 0.;
        for (x, y, p) in shifted.enumerate_pixels() {
            let (sx, sy) = (f64::from(x) - dx, f64::from(y) - dy);
            let (ix, iy) = (sx.floor() as i32, sy.floor() as i32);
            let (fx, fy) = (sx - sx.floor(), sy - sy.floor());
            let mut expected = 0.;
            for (xx, wx) in [(ix, 1. - fx), (ix + 1, fx)] {
                for (yy, wy) in [(iy, 1. - fy), (iy + 1, fy)] {
                    let sample = base.get_pixel_checked(xx as u32, yy as u32);
                    expected += sample.map_or(255., |p| f64::from(p[0])) * wx * wy;
                }
            }
            max_error = f64::max(max_error, (expected - f64::from(p[0])).abs());
        }
        assert!(
            max_error <= 5.,
            "seed {seed}, peak coverage error {max_error}"
        );
    }
    assert!(fractional, "translations were rounded to whole pixels");
}
