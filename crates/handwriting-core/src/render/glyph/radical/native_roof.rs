use super::{Glyph, Glyphs};
use crate::Result;
use image::{GrayImage, Luma};

// The rightmost run is the rising arm, even when the check's entry stroke
// reaches the same row. Its alpha sum is the width of a horizontal cut.
fn arm_row(mask: &GrayImage, y: u32) -> Option<(f32, f32)> {
    let last = (0..mask.width()).rfind(|&x| mask[(x, y)][0] >= 8)?;
    let mut weight = 0.;
    let mut moment = 0.;
    for x in (0..=last).rev() {
        let alpha = f32::from(mask[(x, y)][0]) / 255.;
        if alpha == 0. {
            break;
        }
        weight += alpha;
        moment += x as f32 * alpha;
    }
    Some((moment / weight, weight))
}

pub(super) fn extend(
    hook: &mut GrayImage,
    origin: i32,
    top: i32,
    right: i32,
    record_paths: bool,
) -> Result<Option<Glyph>> {
    let height = hook.height();
    let rows: Vec<_> = (0..9)
        .filter_map(|i| {
            let y = (height - 1) * (8 + i) / 36;
            arm_row(hook, y).map(|(x, width)| (x, y as f32, width))
        })
        .collect();
    if rows.is_empty() {
        return Ok(None);
    }
    let n = rows.len() as f32;
    let mx = rows.iter().map(|r| r.0).sum::<f32>() / n;
    let my = rows.iter().map(|r| r.1).sum::<f32>() / n;
    let yy = rows.iter().map(|r| (r.1 - my).powi(2)).sum::<f32>();
    let slope = rows.iter().map(|r| (r.0 - mx) * (r.1 - my)).sum::<f32>() / yy.max(1.);
    // cos(theta) converts the horizontal cut to the normal width of the
    // stretched stroke. Keep half a pixel of coverage for hairlines.
    let mut widths: Vec<_> = rows.iter().map(|r| r.2).collect();
    widths.sort_by(f32::total_cmp);
    let diameter = (widths[widths.len() / 2] / slope.hypot(1.)).max(0.5);
    let Some(first_y) = (0..height).find(|&y| (0..hook.width()).any(|x| hook[(x, y)][0] >= 32))
    else {
        return Ok(None);
    };
    let band_end = (first_y + (height / 6).max(2)).min(height - 1);
    let end_x = (0..hook.width())
        .rfind(|&x| (first_y..=band_end).any(|y| hook[(x, y)][0] >= 32))
        .unwrap();
    let upper_x = mx + (first_y as f32 - my) * slope;
    let radius = diameter * 0.5;
    let align = |center: f32| {
        if diameter < 1. {
            center.round()
        } else {
            center.max(radius - 0.5)
        }
    };
    let coverage = |y: f32, center: f32| {
        let overlap = (y + 0.5).min(center + radius) - (y - 0.5).max(center - radius);
        (overlap.clamp(0., 1.) * 255.).round() as u8
    };
    let (join_x, center) = if end_x as f32 - upper_x > (diameter * 1.5).max(1.5) {
        // Some faces already carry a short roof. Vertical stretching can
        // broaden it far more than the arm. Keep its local centerline and
        // blend its thickness into the new rule over the turn.
        let begin = (upper_x + radius).ceil().max(0.) as u32;
        let mut center = first_y as f32;
        for x in begin..=end_x {
            let (sum, moment) = (0..=band_end).fold((0., 0.), |(s, m), y| {
                let a = f32::from(hook[(x, y)][0]);
                (s + a, m + a * y as f32)
            });
            if sum > 0. {
                center = align(moment / sum);
            }
            let t = ((x - begin + 1) as f32 / diameter).min(1.);
            for y in 0..=band_end {
                let old = &mut hook[(x, y)][0];
                *old = (f32::from(*old) * (1. - t) + f32::from(coverage(y as f32, center)) * t)
                    .round() as u8;
            }
        }
        (end_x, center)
    } else {
        let center = align(first_y as f32 + (radius - 0.5).max(0.));
        let y = (center.round() as u32).min(height - 1);
        let x = arm_row(hook, y).map_or(end_x, |r| r.0.round() as u32);
        (x, center)
    };
    let left = origin + join_x as i32;
    let first = (center - radius - 1.).floor() as i32;
    let last = (center + radius + 1.).ceil() as i32;
    let width = (right - left + 1).max(1) as u32;
    let thickness = (last - first + 1) as u32;
    Glyphs::check_size(width, thickness)?;
    let mask = GrayImage::from_fn(width, thickness, |_, y| {
        Luma([coverage((first + y as i32) as f32, center)])
    });
    let mut native = super::super::native::Recorder::new(record_paths);
    let y = center - first as f32;
    native.line([(0., y), ((width - 1) as f32, y)].into_iter());
    Ok(Some(Glyph {
        native: native.finish(),
        mask,
        left,
        top: top + first,
        advance: right as f32,
        ink: true,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FontBook, render::glyph::stroke};
    use std::path::PathBuf;

    fn column_width(mask: &GrayImage, x: u32) -> f32 {
        (0..mask.height())
            .map(|y| f32::from(mask[(x, y)][0]) / 255.)
            .sum()
    }

    #[test]
    fn an_inclined_arm_and_its_existing_cap_share_one_normal_width() {
        for diameter in [0.65, 2., 3.7] {
            for has_cap in [false, true] {
                let mut native = GrayImage::new(76, 72);
                stroke::draw(&mut native, (3, 64), (46, 5), diameter, 0., false);
                if has_cap {
                    stroke::draw(&mut native, (46, 5), (70, 5), 7., 0., false);
                }
                let before = native.clone();
                let bar = extend(&mut native, 1, -60, 180, false).unwrap().unwrap();
                let actual = column_width(&bar.mask, 50);
                assert!((actual - diameter).abs() < 0.13, "{diameter} -> {actual}");
                if has_cap {
                    assert!((column_width(&native, 62) - actual).abs() < 0.02);
                }
                let lower = (20 * native.width()) as usize;
                assert_eq!(&native.as_raw()[lower..], &before.as_raw()[lower..]);
            }
        }
    }

    #[test]
    fn paper_fonts_keep_the_resized_arm_weight_across_short_and_tall_roofs() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets");
        for (name, has_cap) in [
            ("李国夫手写体", false),
            ("华阳手写体", false),
            ("悠哉手写体", true),
            ("霞鹜漫黑", true),
        ] {
            let data = std::fs::read(root.join(format!("{name}.ttf"))).unwrap();
            let font = FontBook::new(&data, &[]).unwrap();
            let mut glyphs = Glyphs::new(&font);
            glyphs.set_layout_version(crate::fine_edit::LayoutVersion::Fine12);
            for size in [18., 22., 46., 72.] {
                let source = glyphs.native_stroke('√', size).unwrap();
                for factor in [0.9, 2.3] {
                    let h = (size * factor) as u32;
                    let stem = glyphs.radical_stem(size, h as i32, 120);
                    let w = (stem - 3) as u32;
                    let native = image::imageops::resize(
                        &source,
                        w,
                        h,
                        image::imageops::FilterType::Triangle,
                    );
                    // Independently integrate the upper arm's area and divide
                    // by centerline length. Stop at the gap before the hook.
                    let mut centers = Vec::new();
                    let mut area = 0.;
                    for y in h / 4..=h * 2 / 5 {
                        let arm = (0..w)
                            .rev()
                            .skip_while(|&x| native[(x, y)][0] < 8)
                            .take_while(|&x| native[(x, y)][0] > 0);
                        let (ink, moment) = arm.fold((0., 0.), |(s, m), x| {
                            let a = f32::from(native[(x, y)][0]) / 255.;
                            (s + a, m + a * x as f32)
                        });
                        assert!(ink > 0., "{name} {size}");
                        area += ink;
                        centers.push(moment / ink);
                    }
                    let dy = (centers.len() - 1) as f32;
                    let dx = centers.last().unwrap() - centers[0];
                    let expected = (area / centers.len() as f32 * dy / dy.hypot(dx)).max(0.5);
                    let result = glyphs
                        .radical_stroke(
                            glyphs.root_pen(&[], size),
                            0,
                            stem,
                            -(h as i32)..0,
                            stem + 130,
                            None,
                        )
                        .unwrap();
                    let actual = column_width(&result.mask, (stem + 60 - result.left) as u32);
                    assert!(
                        (actual - expected).abs() < 0.22 + expected * 0.1,
                        "{name} {size}/{h}: arm {expected}, roof {actual}"
                    );
                    if has_cap && size >= 46. {
                        let x = (1 + w as i32 - 3 - result.left) as u32;
                        assert!(
                            (column_width(&result.mask, x) - actual).abs() < 0.1,
                            "{name} {size}/{h} has a step at its native roof"
                        );
                    }
                }
            }
        }
    }
}
