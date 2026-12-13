use fontdue::{Font, FontSettings};
use image::{Rgb, RgbImage};
use std::path::Path;

fn main() {
    let dest = std::env::args_os().nth(1).expect("output directory");
    let base = Path::new(&dest);
    let input = image::open(base.join("sheet.png")).unwrap().into_rgb8();
    let mut sheet = RgbImage::from_pixel(840, 1188, Rgb([252, 251, 249]));
    let font = Font::from_bytes(
        std::fs::read("assets/font_assets/霞鹜文楷.ttf").unwrap(),
        FontSettings::default(),
    )
    .unwrap();
    let mut text = |mut x: i32, y: i32, size: f32, s: &str| {
        for c in s.chars() {
            let (metrics, mask) = font.rasterize(c, size);
            for (i, &value) in mask.iter().enumerate() {
                let col = (x + metrics.xmin + (i % metrics.width) as i32) as u32;
                let row =
                    (y - metrics.ymin - metrics.height as i32 + (i / metrics.width) as i32) as u32;
                if col < 840 && row < 1188 {
                    let pixel = &mut sheet[(col, row)];
                    for (c, dark) in pixel.0.iter_mut().zip([32, 56, 58]) {
                        *c = (((255 - value as u32) * u32::from(*c) + value as u32 * dark) / 255)
                            as u8;
                    }
                }
            }
            x += metrics.advance_width.round() as i32;
        }
    };
    text(105, 132, 32., "Panache · 个人笔迹采集表");
    text(
        105,
        188,
        18.,
        "用深色笔按平时的速度书写。每行写同样的六个字，笔画留在格内。",
    );
    for (i, c) in "明月山河天地".chars().enumerate() {
        text(146 + 104 * i as i32, 310, 28., &c.to_string());
    }
    text(
        105,
        848,
        18.,
        "让四个空心方标完整入镜，避免反光、折痕和手指遮挡。",
    );
    for y in 0..416 {
        for x in 0..624 {
            sheet[(108 + x, 350 + y)] = if x % 104 < 2 || y % 104 < 2 {
                Rgb([177, 199, 213])
            } else {
                input[(x * 600 / 624, 25 + y * 404 / 416)]
            };
        }
    }
    for (x, y) in [(92, 334), (748, 334), (92, 782), (748, 782)] {
        for dy in -12i32..12 {
            for dx in -12i32..12 {
                if dx.abs().max(dy.abs()) >= 6 {
                    sheet[((x + dx) as u32, (y + dy) as u32)] = Rgb([17; 3]);
                }
            }
        }
    }
    let photo = RgbImage::from_fn(1024, 1512, |x, y| {
        let d = 1. + 0.00013 * y as f32 - 0.00006 * x as f32;
        let u = ((x as f32 - 85. + 0.045 * y as f32) / d).round() as i32;
        let v = ((y as f32 - 36. - 0.04 * x as f32) / d).round() as i32;
        if (0..840).contains(&u) && (0..1188).contains(&v) {
            let gain = 0.59 + 0.4 * x as f32 / 1024.;
            Rgb(sheet[(u as u32, v as u32)]
                .0
                .map(|c| (c as f32 * gain).round() as u8))
        } else {
            Rgb([152, 145, 136])
        }
    });
    photo.save(base.join("photo.jpg")).unwrap();
}
