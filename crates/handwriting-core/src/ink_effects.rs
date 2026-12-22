use image::{GrayImage, Luma, Rgba, RgbaImage};

use crate::{Cancellation, Parameters, Result};

pub fn coverage(ink: &RgbaImage) -> GrayImage {
    let samples = ink
        .pixels()
        .map(|pixel| ((u16::from(255 - pixel[0]) * u16::from(pixel[3]) + 127) / 255) as u8)
        .collect();
    GrayImage::from_raw(ink.width(), ink.height(), samples).unwrap()
}

pub fn transparent_mask(alpha: &GrayImage) -> RgbaImage {
    RgbaImage::from_fn(alpha.width(), alpha.height(), |x, y| {
        Rgba([0, 0, 0, alpha[(x, y)][0]])
    })
}

/// Source-over on straight RGBA. Transparent paper keeps the exact pen RGB,
/// including on edges with only one level of coverage.
#[inline]
pub(crate) fn blend_ink(pixel: &mut Rgba<u8>, ink: Rgba<u8>) {
    if ink[3] == 0 {
        return;
    }
    if ink[3] == 255 || pixel[3] == 0 {
        *pixel = ink;
        return;
    }
    let alpha = u32::from(ink[3]);
    if pixel[3] == 255 {
        for (ch, value) in pixel.0[..3].iter_mut().zip(ink.0) {
            *ch = ((u32::from(*ch) * (255 - alpha) + u32::from(value) * alpha + 127) / 255) as u8;
        }
        return;
    }
    let dest = u32::from(pixel[3]) * (255 - alpha);
    let source = alpha * 255;
    let total = source + dest;
    for (ch, value) in pixel.0[..3].iter_mut().zip(ink.0) {
        *ch = ((u32::from(*ch) * dest + u32::from(value) * source + total / 2) / total) as u8;
    }
    pixel[3] = ((total + 127) / 255) as u8;
}

enum Kernel {
    Max,
    Min,
    Mean,
}

fn pass(
    input: &GrayImage,
    radius: i32,
    kernel: &Kernel,
    vertical: bool,
    cancel: &Cancellation,
) -> Result<GrayImage> {
    let (w, h) = input.dimensions();
    let mut output = GrayImage::new(w, h);
    for y in 0..h {
        cancel.check()?;
        for x in 0..w {
            let mut value = if matches!(kernel, Kernel::Min) {
                255
            } else {
                0
            };
            for offset in -radius..=radius {
                let xx = if vertical {
                    x
                } else {
                    (x as i32 + offset).clamp(0, w as i32 - 1) as u32
                };
                let yy = if vertical {
                    (y as i32 + offset).clamp(0, h as i32 - 1) as u32
                } else {
                    y
                };
                let sample = i32::from(input[(xx, yy)][0]);
                value = match kernel {
                    Kernel::Max => value.max(sample),
                    Kernel::Min => value.min(sample),
                    Kernel::Mean => value + sample,
                };
            }
            if matches!(kernel, Kernel::Mean) {
                value = (value + radius) / (2 * radius + 1);
            }
            output[(x, y)] = Luma([value as u8]);
        }
    }
    Ok(output)
}

// 2026-11-16：遮罩插值使用整数权重，和 Flutter 预览的舍入一致。
fn blend_radius(
    mask: &GrayImage,
    radius: f64,
    kernel: &Kernel,
    cancel: &Cancellation,
) -> Result<GrayImage> {
    let tenths = (radius * 10.).round() as u16;
    let whole = i32::from(tenths / 10);
    let weight = tenths % 10;
    let at = |r| {
        pass(
            &pass(mask, r, kernel, false, cancel)?,
            r,
            kernel,
            true,
            cancel,
        )
    };
    let mut lower = if whole == 0 { mask.clone() } else { at(whole)? };
    if weight != 0 {
        let upper = at(whole + 1)?;
        cancel.check()?;
        for (a, b) in lower.pixels_mut().zip(upper.pixels()) {
            a[0] = ((u16::from(a[0]) * (10 - weight) + u16::from(b[0]) * weight + 5) / 10) as u8;
        }
    }
    Ok(lower)
}

pub(crate) fn shape(
    mut mask: GrayImage,
    thickness: f64,
    softness: f64,
    cancel: &Cancellation,
) -> Result<GrayImage> {
    if thickness != 0. {
        let thin = thickness < 0.;
        let kernel = if thin { Kernel::Min } else { Kernel::Max };
        let mut changed = blend_radius(&mask, thickness.abs(), &kernel, cancel)?;
        if thin {
            for (after, before) in changed.pixels_mut().zip(mask.pixels()) {
                after[0] = ((u16::from(after[0]) * 7 + u16::from(before[0]) * 3 + 5) / 10) as u8;
            }
        }
        mask = changed;
    }
    if softness != 0. {
        mask = blend_radius(&mask, softness, &Kernel::Mean, cancel)?;
    }
    Ok(mask)
}

/// Physically-inspired single-pass blend of dried pen ink onto an opaque paper
/// substrate: combines reflectance multiply (for colored ink and shadows),
/// ambient illuminant lift (so black ink tracks warm/cool lighting gradients
/// instead of staying flat #000000), and subtle fiber/ruling absorption.
/// Falls back to exact `blend_ink` when disabled or on transparent pixels.
#[inline]
pub(crate) fn blend_ink_onto_paper(
    pixel: &mut Rgba<u8>,
    ink: Rgba<u8>,
    paper_ink_blend: u8,
    photo_ink_light: u8,
) {
    if ink[3] == 0 {
        return;
    }
    if pixel[3] == 0 || (paper_ink_blend == 0 && photo_ink_light == 0) {
        blend_ink(pixel, ink);
        return;
    }
    let blend = f32::from(paper_ink_blend) / 100.;
    let light = f32::from(photo_ink_light.max(paper_ink_blend)) / 100.;
    let paper_alpha = f32::from(pixel[3]) / 255.;
    let mut rgb = [0u8; 3];
    for c in 0..3 {
        let p = f32::from(pixel[c]);
        let mult = f32::from(ink[c]) * (1. - light * paper_alpha * (1. - p / 255.));
        let lift = 0.16 * blend * paper_alpha * p * (1. - mult / 255.);
        rgb[c] = (mult + lift).clamp(0., 255.).round() as u8;
    }
    let lum =
        (0.299 * f32::from(pixel[0]) + 0.587 * f32::from(pixel[1]) + 0.114 * f32::from(pixel[2]))
            / 255.;
    let absorb = 1. - blend * (0.14 - 0.04 * (1. - lum)) * paper_alpha;
    let alpha = (f32::from(ink[3]) * absorb).clamp(0., 255.).round() as u8;
    blend_ink(pixel, Rgba([rgb[0], rgb[1], rgb[2], alpha]));
}

pub fn composite_layer(
    paper: &mut RgbaImage,
    layer: &RgbaImage,
    p: &Parameters,
    cancel: &Cancellation,
) -> Result<()> {
    for y in 0..paper.height() {
        cancel.check()?;
        for x in 0..paper.width() {
            let ink = layer[(x, y)];
            if ink[3] != 0 {
                blend_ink_onto_paper(
                    &mut paper[(x, y)],
                    ink,
                    p.paper_ink_blend,
                    p.photo_ink_light,
                );
            }
        }
    }
    Ok(())
}

pub fn composite(
    mut paper: RgbaImage,
    mask: GrayImage,
    p: &Parameters,
    cancel: &Cancellation,
) -> Result<RgbaImage> {
    let mask = shape(mask, p.ink_thickness, p.ink_softness, cancel)?;
    let blend_paper = p.paper_ink_blend > 0 || p.photo_ink_light > 0;
    for y in 0..paper.height() {
        cancel.check()?;
        for x in 0..paper.width() {
            let alpha =
                (u32::from(mask[(x, y)][0]) * u32::from(p.ink_opacity) * u32::from(p.fill[3])
                    + 12_750)
                    / 25_500;
            let ink = Rgba([p.fill[0], p.fill[1], p.fill[2], alpha as u8]);
            if blend_paper {
                blend_ink_onto_paper(
                    &mut paper[(x, y)],
                    ink,
                    p.paper_ink_blend,
                    p.photo_ink_light,
                );
            } else {
                blend_ink(&mut paper[(x, y)], ink);
            }
        }
    }
    Ok(paper)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paper_ink_blend_off_matches_source_over_and_keeps_transparent_exact() {
        let mut a = Rgba([220, 210, 195, 255]);
        let mut b = a;
        let ink = Rgba([15, 30, 80, 210]);
        blend_ink(&mut a, ink);
        blend_ink_onto_paper(&mut b, ink, 0, 0);
        assert_eq!(a, b);

        let mut clear_a = Rgba([0, 0, 0, 0]);
        let mut clear_b = clear_a;
        blend_ink(&mut clear_a, ink);
        blend_ink_onto_paper(&mut clear_b, ink, 85, 85);
        assert_eq!(clear_a, clear_b);
    }

    #[test]
    fn paper_ink_blend_adapts_black_and_blue_ink_to_paper_lighting() {
        let mut bright_paper = Rgba([238, 230, 212, 255]);
        let mut shadow_paper = Rgba([115, 108, 98, 255]);
        let black = Rgba([0, 0, 0, 255]);
        blend_ink_onto_paper(&mut bright_paper, black, 70, 0);
        blend_ink_onto_paper(&mut shadow_paper, black, 70, 0);
        // Black ink reflects more ambient light in bright areas and stays deeper in shadows,
        // while keeping warm paper tint (R > B).
        assert!(bright_paper[0] > shadow_paper[0] + 15);
        assert!(bright_paper[0] > bright_paper[2]);
        assert!(bright_paper[0] < 80);

        let mut blue_on_bright = Rgba([240, 240, 240, 255]);
        let mut blue_on_shadow = Rgba([120, 115, 110, 255]);
        let blue = Rgba([25, 70, 200, 255]);
        blend_ink_onto_paper(&mut blue_on_bright, blue, 70, 0);
        blend_ink_onto_paper(&mut blue_on_shadow, blue, 70, 0);
        assert!(blue_on_shadow[2] + 30 < blue_on_bright[2]);
    }
}
