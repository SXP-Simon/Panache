//! Deterministic, non-personal input shared by the HTTP and mobile boundary tests.
use image::{ImageFormat, Rgba, RgbaImage};
use std::io::Cursor;

pub fn png(image: &RgbaImage) -> Vec<u8> {
    let mut data = Cursor::new(Vec::new());
    image.write_to(&mut data, ImageFormat::Png).unwrap();
    data.into_inner()
}

pub fn sample() -> RgbaImage {
    RgbaImage::from_fn(624, 416, |x, y| {
        let dx = (x % 104).abs_diff(52);
        let dy = (y % 104).abs_diff(52);
        let radius = 23 + x / 104;
        if dx < radius && dy < 34 && (dy < 3 || dx >= radius - 5 || dy >= 29) {
            Rgba([32, 54, 82, 255])
        } else {
            Rgba([255; 4])
        }
    })
}
