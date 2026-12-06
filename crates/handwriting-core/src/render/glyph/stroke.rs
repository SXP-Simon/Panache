use image::{GrayImage, Luma};

/// Integrate coverage over each destination pixel. Integer coordinates use units
/// of 1/destination_size on each source axis, so shared edges agree exactly.
pub(super) fn resize_coverage(source: &GrayImage, width: u32, height: u32) -> GrayImage {
    let (sw, sh) = source.dimensions();
    let area = u64::from(sw) * u64::from(sh);
    let mut result = GrayImage::from_fn(width, height, |x, y| {
        let (left, right) = (x * sw, (x + 1) * sw);
        let (top, bottom) = (y * sh, (y + 1) * sh);
        let mut sum = 0u64;
        for sy in top / height..bottom.div_ceil(height) {
            let dy = bottom.min((sy + 1) * height) - top.max(sy * height);
            for sx in left / width..right.div_ceil(width) {
                let dx = right.min((sx + 1) * width) - left.max(sx * width);
                sum += u64::from(source[(sx, sy)][0]) * u64::from(dx) * u64::from(dy);
            }
        }
        // Even an isolated fine stroke retains one coverage level at extreme reductions.
        Luma([((sum + area / 2) / area).max(u64::from(sum > 0)) as u8])
    });
    // Optical minimum for compressed strokes: keep a projected center at half
    // opacity. Other samples retain their measured coverage, including fringes.
    if width < sw || height < sh {
        for (x, y, _) in source.enumerate_pixels().filter(|(_, _, p)| p[0] >= 128) {
            let xx = (2 * x + 1) * width / (2 * sw);
            let yy = (2 * y + 1) * height / (2 * sh);
            let center = &mut result[(xx, yy)][0];
            *center = (*center).max(128);
        }
    }
    result
}

/// Coverage of a round-ended pen, sampled within a narrow band along its major axis.
pub(super) fn draw(
    mask: &mut GrayImage,
    a: (i32, i32),
    b: (i32, i32),
    diameter: f32,
    offset: f32,
    thin_wire: bool,
) {
    round_segment(
        mask,
        (a.0 as f32, a.1 as f32),
        (b.0 as f32, b.1 as f32),
        diameter,
        offset,
        thin_wire,
    );
}

pub(super) fn round_segment(
    mask: &mut GrayImage,
    a: (f32, f32),
    b: (f32, f32),
    diameter: f32,
    offset: f32,
    thin_wire: bool,
) {
    let steep = (b.1 - a.1).abs() > (b.0 - a.0).abs();
    let axes = |(x, y)| if steep { (y, x) } else { (x, y) };
    let (ax, ay) = axes(a);
    let (bx, by) = axes(b);
    let (dx, dy) = (bx - ax, by - ay);
    let length_sq = (dx * dx + dy * dy).max(f32::MIN_POSITIVE);
    let reach = (diameter + 1.) * 0.5;
    let slope = if dx == 0. { 0. } else { dy / dx };
    let band = reach * (1. + slope * slope).sqrt();
    let (w, h) = if steep {
        (mask.height(), mask.width())
    } else {
        (mask.width(), mask.height())
    };
    let first = (ax.min(bx) + offset - reach).ceil() as i32;
    let last = (ax.max(bx) + offset + reach).floor() as i32;
    for x in first.max(0)..=last.min(w as i32 - 1) {
        let px = x as f32 - ax - offset;
        let center = ay + offset + (px * slope).clamp(0f32.min(dy), 0f32.max(dy));
        let low = ((center - band).floor() as i32).max(0);
        let high = ((center + band).ceil() as i32).min(h as i32 - 1);
        for y in low..=high {
            let py = y as f32 - ay - offset;
            let t = ((px * dx + py * dy) / length_sq).clamp(0., 1.);
            let distance = (px - t * dx).hypot(py - t * dy);
            let alpha = ((reach - distance).clamp(0., diameter.min(1.)) * 255.).round() as u8;
            let alpha = if thin_wire && diameter < 1. && distance <= 0.5 {
                alpha.max(128)
            } else {
                alpha
            };
            let (mx, my) = if steep { (y, x) } else { (x, y) };
            let dest = &mut mask[(mx as u32, my as u32)][0];
            *dest = (*dest).max(alpha);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reduction_integrates_fractional_pixel_footprints_and_protects_thin_rules() {
        let ramp = GrayImage::from_raw(3, 1, vec![15, 75, 105]).unwrap();
        assert_eq!(resize_coverage(&ramp, 2, 1).as_raw(), &[35, 95]);

        let grid = GrayImage::from_fn(24, 24, |x, y| {
            Luma([if x == 6 || y == 10 { 255 } else { 0 }])
        });
        let reduced = resize_coverage(&grid, 6, 6);
        for (x, y, p) in reduced.enumerate_pixels() {
            if x == 1 || y == 2 {
                assert!(
                    (128..255).contains(&p[0]),
                    "missing or oversaturated rule at {x}, {y}"
                );
            } else {
                assert_eq!(p[0], 0);
            }
        }
    }

    #[test]
    fn round_pen_weights_even_rules_and_diagonals_without_broadening_them() {
        let mut rule = GrayImage::new(30, 15);
        draw(&mut rule, (2, 7), (27, 7), 2., 0., false);
        assert_eq!(
            [rule[(10, 6)][0], rule[(10, 7)][0], rule[(10, 8)][0]],
            [128, 255, 128]
        );
        let mut slope = GrayImage::new(30, 15);
        draw(&mut slope, (2, 2), (27, 12), 1., 0., false);
        assert!(slope.pixels().any(|p| (1..128).contains(&p[0])));
        for x in 2..=27 {
            assert!((0..15).any(|y| slope[(x, y)][0] >= 128));
        }
    }
}
