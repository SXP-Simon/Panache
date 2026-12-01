use image::{GrayImage, Pixel, Rgba};

/// Bilinear coverage at pixel-center coordinates. Samples outside the mask are transparent.
#[inline]
pub(crate) fn sample_coverage(mask: &GrayImage, x: f64, y: f64) -> u8 {
    if x <= -1. || y <= -1. || x >= f64::from(mask.width()) || y >= f64::from(mask.height()) {
        return 0;
    }
    let ix = if x < 0. { -1 } else { x as i32 };
    let iy = if y < 0. { -1 } else { y as i32 };
    let (fx, fy) = (x - f64::from(ix), y - f64::from(iy));
    let taps =
        if ix >= 0 && iy >= 0 && ix as u32 + 1 < mask.width() && iy as u32 + 1 < mask.height() {
            let stride = mask.width() as usize;
            let row = iy as usize * stride + ix as usize;
            let raw = mask.as_raw();
            [
                raw[row],
                raw[row + 1],
                raw[row + stride],
                raw[row + stride + 1],
            ]
        } else {
            let tap = |x: i32, y: i32| {
                mask.get_pixel_checked(x as u32, y as u32)
                    .map_or(0, |p| p[0])
            };
            [
                tap(ix, iy),
                tap(ix + 1, iy),
                tap(ix, iy + 1),
                tap(ix + 1, iy + 1),
            ]
        };
    let [a, b, c, d] = taps.map(f64::from);
    let top = a * (1. - fx) + b * fx;
    let bottom = c * (1. - fx) + d * fx;
    (top * (1. - fy) + bottom * fy + 0.5) as u8
}

/// Apply both the pen opacity and mask coverage once. Report whether the pen left ink.
#[inline]
pub(super) fn blend_coverage(pixel: &mut Rgba<u8>, mut fill: Rgba<u8>, coverage: u8) -> bool {
    if coverage == 0 {
        return false;
    }
    fill[3] = ((u16::from(fill[3]) * u16::from(coverage) + 127) / 255) as u8;
    if fill[3] == 0 {
        return false;
    }
    if pixel[3] == 0 {
        *pixel = fill;
    } else {
        pixel.blend(&fill);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Luma;

    #[test]
    fn interpolation_uses_transparent_neighbors_at_all_four_edges() {
        let mask = GrayImage::from_pixel(1, 1, Luma([240]));
        for (x, y, expected) in [
            (0., 0., 240),
            (-0.5, 0., 120),
            (0.5, 0., 120),
            (0., -0.5, 120),
            (0., 0.5, 120),
            (0.5, -0.5, 60),
            (-1., 0., 0),
        ] {
            assert_eq!(sample_coverage(&mask, x, y), expected);
        }
    }
}
