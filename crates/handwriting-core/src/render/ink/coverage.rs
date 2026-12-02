use image::{GrayImage, Rgba};

/// Contiguous source rows and their destination coordinates after clipping to the page.
pub(crate) fn clipped_rows(
    mask: &GrayImage,
    (width, height): (u32, u32),
    x: i32,
    y: i32,
) -> impl Iterator<Item = (usize, usize, &[u8])> {
    let dx = (x.max(0) as u32).min(width);
    let dy = (y.max(0) as u32).min(height);
    let sx = x.min(0).unsigned_abs().min(mask.width());
    let sy = y.min(0).unsigned_abs().min(mask.height());
    let count = (width - dx).min(mask.width() - sx) as usize;
    let rows = (height - dy).min(mask.height() - sy);
    (0..rows).map(move |row| {
        let start = (sy + row) as usize * mask.width() as usize + sx as usize;
        (
            dx as usize,
            (dy + row) as usize,
            &mask.as_raw()[start..start + count],
        )
    })
}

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
    interpolate(taps, fx, fy)
}

/// The stamp has a one-pixel zero border, so all four taps can be read together.
/// Coordinates still refer to the unpadded stroke.
#[inline]
pub(super) fn sample_padded(stamp: &GrayImage, x: f64, y: f64) -> u8 {
    // Truncation is floor for positive coordinates. In the interval (-1, 0)
    // the left/top tap is the padding itself. More negative indices clip out.
    let px = (x as i32).saturating_add(i32::from(x >= 0.)) as u32;
    let py = (y as i32).saturating_add(i32::from(y >= 0.)) as u32;
    if px >= stamp.width() - 1 || py >= stamp.height() - 1 {
        return 0;
    }
    let stride = stamp.width() as usize;
    let start = py as usize * stride + px as usize;
    let samples = &stamp.as_raw()[start..start + stride + 2];
    let taps = [samples[0], samples[1], samples[stride], samples[stride + 1]];
    interpolate(
        taps,
        x - f64::from(px as i32 - 1),
        y - f64::from(py as i32 - 1),
    )
}

#[inline]
fn interpolate(taps: [u8; 4], fx: f64, fy: f64) -> u8 {
    if taps == [0; 4] {
        return 0;
    }
    let [a, b, c, d] = taps.map(f64::from);
    let top = a * (1. - fx) + b * fx;
    let bottom = c * (1. - fx) + d * fx;
    (top * (1. - fy) + bottom * fy + 0.5) as u8
}

/// Apply the pen opacity and mask coverage once.
#[inline]
pub(super) fn blend_coverage(pixel: &mut Rgba<u8>, mut fill: Rgba<u8>, coverage: u8) {
    fill[3] = ((u16::from(fill[3]) * u16::from(coverage) + 127) / 255) as u8;
    crate::ink_effects::blend_ink(pixel, fill);
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Luma;

    #[test]
    fn padded_stroke_sampling_matches_the_unpadded_kernel() {
        for (w, h) in [(1, 1), (1, 9), (7, 1), (13, 11)] {
            let mask =
                GrayImage::from_fn(w, h, |x, y| Luma([((173 * x + 119 * y + 33) % 256) as u8]));
            let mut stamp = GrayImage::new(w + 2, h + 2);
            image::imageops::replace(&mut stamp, &mask, 1, 1);
            for y in -16..=(h as i32 + 1) * 8 {
                for x in -16..=(w as i32 + 1) * 8 {
                    let (x, y) = (f64::from(x) / 8., f64::from(y) / 8.);
                    assert_eq!(sample_padded(&stamp, x, y), sample_coverage(&mask, x, y));
                }
            }
        }
    }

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
