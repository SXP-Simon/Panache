//! 2026-10-15：复合公式统一变换，不能把上下标、分数线、向量箭头作为独立连通域随机漂移。
use super::*;
use crate::render::plotter::Capture;
use image::Pixel;
pub(in crate::render) struct RigidPlacement<'a> {
    pub capture: Option<Capture<'a>>,
    pub origin: (i32, i32),
    pub align_to_rulings: bool,
    pub protect_lines: bool,
    pub table_edge: &'a mut [i32],
}

struct RigidInk {
    cx: f32,
    cy: f32,
    dx: f32,
    dy: f32,
    angle: f32,
    bounds: (f32, f32, f32, f32),
    fill: Rgba<u8>,
}

fn place(
    canvas: &RgbaImage,
    mask: &GrayImage,
    origin: (i32, i32),
    align_to_rulings: bool,
    p: &Parameters,
    rng: &mut ChaCha8Rng,
) -> RigidInk {
    let cx = (mask.width() - 1) as f32 / 2.;
    let cy = (mask.height() - 1) as f32 / 2.;
    let sampled_angle = normal(rng, p.perturb_theta_sigma);
    // 2026-11-22：横线纸上的整表或整图先与纸面平行，随后随纸面投影；保留字迹自身的扰动。
    let mut angle = if align_to_rulings { 0. } else { sampled_angle };
    let bounds = |angle: f32| {
        let mut bounds = (
            f32::INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
        );
        for (x, y) in [(-cx, -cy), (cx, -cy), (-cx, cy), (cx, cy)] {
            let xx = x * angle.cos() + y * angle.sin() + cx;
            let yy = y * angle.cos() - x * angle.sin() + cy;
            bounds = (
                bounds.0.min(xx),
                bounds.1.min(yy),
                bounds.2.max(xx),
                bounds.3.max(yy),
            );
        }
        bounds
    };
    let mut b = bounds(angle);
    let (right, bottom) = (
        canvas.width() as f32 - p.effective_right_margin() - 1.,
        canvas.height() as f32 - p.bottom_margin - 1.,
    );
    if b.2 - b.0 > right - p.left_margin || b.3 - b.1 > bottom - p.top_margin {
        angle = 0.;
        b = bounds(angle);
    }
    let dx = normal(rng, p.perturb_x_sigma).clamp(
        p.left_margin - origin.0 as f32 - b.0,
        right - origin.0 as f32 - b.2,
    );
    let dy = normal(rng, p.perturb_y_sigma).clamp(
        p.top_margin - origin.1 as f32 - b.1,
        bottom - origin.1 as f32 - b.3,
    );
    let ink = normal(rng, p.ink_depth_sigma);
    let fill = Rgba([
        (p.fill[0] as f32 + ink).clamp(0., 255.) as u8,
        (p.fill[1] as f32 + ink).clamp(0., 255.) as u8,
        (p.fill[2] as f32 + ink).clamp(0., 255.) as u8,
        p.fill[3],
    ]);
    RigidInk {
        cx,
        cy,
        dx,
        dy,
        angle,
        bounds: b,
        fill,
    }
}

pub(in crate::render) fn paint_math_unit(
    canvas: &mut RgbaImage,
    mask: &GrayImage,
    placement: RigidPlacement<'_>,
    p: &Parameters,
    rng: &mut ChaCha8Rng,
    cancel: &Cancellation,
) -> Result<()> {
    let RigidPlacement {
        capture,
        origin,
        align_to_rulings,
        protect_lines,
        table_edge,
    } = placement;
    let ink = place(canvas, mask, origin, align_to_rulings, p, rng);
    let (sin, cos) = ink.angle.sin_cos();
    let offset_x = origin.0 as f32 + ink.dx;
    let offset_y = origin.1 as f32 + ink.dy;
    // A bilinear tap reaches one source pixel beyond its center on each axis.
    let fringe = cos.abs() + sin.abs();
    let (x0, y0, x1, y1) = ink.bounds;
    let left = (offset_x + x0 - fringe).max(p.left_margin).max(0.).ceil() as u32;
    let top = (offset_y + y0 - fringe).max(p.top_margin).max(0.).ceil() as u32;
    let right = (offset_x + x1 + fringe)
        .min(canvas.width() as f32 - 1. - p.effective_right_margin().max(0.))
        .floor() as u32;
    let bottom = (offset_y + y1 + fringe)
        .min(canvas.height() as f32 - 1. - p.bottom_margin.max(0.))
        .floor() as u32;
    let mut capture = capture;
    let mut peak = 0;
    if let Some(rec) = capture.as_mut()
        && (!rec.transform(
            |(x, y)| {
                let (u, v) = (x - ink.cx, y - ink.cy);
                (
                    u * cos + v * sin + ink.cx + offset_x,
                    v * cos - u * sin + ink.cy + offset_y,
                )
            },
            // Allow up to 1 px to cancel ceil/floor rounding on fractional margins
            // while remaining clamped to the actual paper margins.
            [
                p.left_margin.max(0.).max(left as f32 - 1.),
                p.top_margin.max(0.).max(top as f32 - 1.),
                (canvas.width() as f32 - 1. - p.effective_right_margin().max(0.))
                    .min(right as f32 + 1.),
                (canvas.height() as f32 - 1. - p.bottom_margin.max(0.)).min(bottom as f32 + 1.),
            ],
        ) || !rec.check_taps(ink.fill[0], |x, y| {
            let (rx, ry) = (x - offset_x - ink.cx, y - offset_y - ink.cy);
            let sx = rx * cos - ry * sin + ink.cx;
            let sy = rx * sin + ry * cos + ink.cy;
            coverage::sample_coverage(mask, sx.into(), sy.into())
        }))
    {
        capture = None;
    }
    for y in top..=bottom {
        if (y - top).is_multiple_of(32) {
            cancel.check()?;
        }
        let ry = y as f32 - offset_y - ink.cy;
        for x in left..=right {
            let rx = x as f32 - offset_x - ink.cx;
            let sx = rx * cos - ry * sin + ink.cx;
            let sy = rx * sin + ry * cos + ink.cy;
            let mut alpha = coverage::sample_coverage(mask, sx.into(), sy.into());
            if protect_lines && (1..128).contains(&alpha) {
                alpha = alpha.max(wire_center(mask, sx, sy));
            }
            if alpha == 0 {
                continue;
            }
            if let Some(record) = &mut capture {
                peak = peak.max(alpha);
                alpha = record.sample(x, y, alpha, ink.fill[0], |remaining| {
                    let a = coverage::sample_coverage(remaining, sx.into(), sy.into());
                    if protect_lines && (1..128).contains(&a) {
                        a.max(wire_center(remaining, sx, sy))
                    } else {
                        a
                    }
                });
            }
            coverage::blend_coverage(&mut canvas[(x, y)], ink.fill, alpha);
            // Table clearance follows the transformed mask even when the pen is transparent.
            if let Some(edge) = table_edge.get_mut(x as usize) {
                *edge = (*edge).max(y as i32 + 1);
            }
        }
    }
    if let Some(record) = capture {
        record.finish(ink.fill[0], peak);
    }
    Ok(())
}

// A subpixel wire can cross a pixel between adjacent raster centers. Restore
// the coverage of that line segment only within its one-pixel-wide core.
fn wire_center(mask: &GrayImage, x: f32, y: f32) -> u8 {
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - ix as f32, y - iy as f32);
    let core = |dx: i32, dy: i32| {
        mask.get_pixel_checked((ix + dx) as u32, (iy + dy) as u32)
            .is_some_and(|p| p[0] >= 128)
    };
    let (a, b, c, d) = (core(0, 0), core(1, 0), core(0, 1), core(1, 1));
    let diagonal = 0.5 * std::f32::consts::SQRT_2;
    let inside = (a && b && fy <= 0.5)
        || (c && d && fy >= 0.5)
        || (a && c && fx <= 0.5)
        || (b && d && fx >= 0.5)
        || (a && d && (fx - fy).abs() <= diagonal)
        || (b && c && (fx + fy - 1.).abs() <= diagonal);
    let near = |dx: f32, dy: f32| dx * dx + dy * dy <= 0.25;
    let cap = (a && near(fx, fy))
        || (b && near(1. - fx, fy))
        || (c && near(fx, 1. - fy))
        || (d && near(1. - fx, 1. - fy));
    if inside || cap { 128 } else { 0 }
}

// Preserve tile coordinates of saved fine-edit documents.
pub(in crate::render) fn legacy_paint_math_unit(
    canvas: &mut RgbaImage,
    mask: &GrayImage,
    placement: RigidPlacement<'_>,
    p: &Parameters,
    rng: &mut ChaCha8Rng,
    cancel: &Cancellation,
) -> Result<()> {
    let RigidPlacement {
        origin,
        align_to_rulings,
        table_edge,
        ..
    } = placement;
    let RigidInk {
        cx,
        cy,
        dx,
        dy,
        angle,
        fill,
        ..
    } = place(canvas, mask, origin, align_to_rulings, p, rng);
    let (sin, cos) = angle.sin_cos();
    let project = |x: u32, y: u32| {
        let (rx, ry) = (x as f32 - cx, y as f32 - cy);
        (
            (rx * cos + ry * sin + cx + origin.0 as f32 + dx).round() as u32,
            (ry * cos - rx * sin + cy + origin.1 as f32 + dy).round() as u32,
        )
    };
    let mut paint = |x, y| {
        if let Some(p) = canvas.get_pixel_mut_checked(x, y) {
            p.blend(&fill);
            if let Some(edge) = table_edge.get_mut(x as usize) {
                *edge = (*edge).max(y as i32 + 1);
            }
        }
    };
    for (x, y, pixel) in mask.enumerate_pixels() {
        if x == 0 && y % 32 == 0 {
            cancel.check()?;
        }
        if pixel[0] < 128 {
            continue;
        }
        let (nx, ny) = project(x, y);
        paint(nx, ny);
        // 横竖相邻像素转动后仍八连通；纯对角相接的细笔可能因取整隔开一个像素。
        if angle != 0. && y > 0 && mask[(x, y - 1)][0] < 128 {
            for adj_x in [x.checked_sub(1), Some(x + 1)].into_iter().flatten() {
                if adj_x < mask.width()
                    && mask[(adj_x, y - 1)][0] >= 128
                    && mask[(adj_x, y)][0] < 128
                {
                    let (px, py) = project(adj_x, y - 1);
                    if px.abs_diff(nx) > 1 || py.abs_diff(ny) > 1 {
                        paint(px.midpoint(nx), py.midpoint(ny));
                    }
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand_chacha::rand_core::SeedableRng;

    #[test]
    fn rotations_keep_separate_diagonal_strokes_continuous() {
        use imageproc::region_labelling::{Connectivity, connected_components};
        let mut mask = GrayImage::new(121, 101);
        for i in 0..=100 {
            for x in [i, i + 20] {
                mask[(x, i)] = Luma([255]);
            }
        }
        let p = Parameters {
            left_margin: 0.,
            right_margin: 0.,
            top_margin: 0.,
            bottom_margin: 0.,
            word_spacing: 0.,
            perturb_theta_sigma: 0.12,
            perturb_x_sigma: 0.,
            perturb_y_sigma: 0.,
            ..Parameters::default()
        };
        for seed in 0..8 {
            let mut canvas = RgbaImage::new(210, 190);
            let mut table_edge = vec![0; canvas.width() as usize];
            paint_math_unit(
                &mut canvas,
                &mask,
                RigidPlacement {
                    capture: None,
                    origin: (42, 44),
                    align_to_rulings: false,
                    protect_lines: true,
                    table_edge: &mut table_edge,
                },
                &p,
                &mut ChaCha8Rng::seed_from_u64(seed),
                &Cancellation::default(),
            )
            .unwrap();
            let ink = GrayImage::from_fn(canvas.width(), canvas.height(), |x, y| {
                Luma([canvas[(x, y)][3]])
            });
            for (x, bottom) in table_edge.into_iter().enumerate() {
                let last = (0..ink.height()).rfind(|&y| ink[(x as u32, y)][0] > 0);
                assert_eq!(bottom, last.map_or(0, |y| y as i32 + 1));
            }
            assert!(ink.pixels().any(|p| (1..=127).contains(&p[0])));
            let visible = GrayImage::from_fn(ink.width(), ink.height(), |x, y| {
                Luma([u8::from(ink[(x, y)][0] >= 40)])
            });
            let labels = connected_components(&visible, Connectivity::Eight, Luma([0]));
            assert_eq!(labels.pixels().map(|p| p[0]).max(), Some(2), "seed {seed}");
        }
    }

    #[test]
    fn unrotated_mask_scales_partial_coverage_by_pen_opacity() {
        let mask = GrayImage::from_raw(5, 1, vec![0, 64, 127, 192, 255]).unwrap();
        let mut p = Parameters {
            left_margin: 0.,
            right_margin: 0.,
            top_margin: 0.,
            bottom_margin: 0.,
            word_spacing: 0.,
            fill: [10, 20, 30, 128],
            perturb_theta_sigma: 0.,
            perturb_x_sigma: 0.,
            perturb_y_sigma: 0.,
            ink_depth_sigma: 0.,
            ..Default::default()
        };
        for (opacity, expected) in [
            (255, [0, 64, 127, 192, 255]),
            (128, [0, 32, 64, 96, 128]),
            (1, [0, 0, 0, 1, 1]),
            (0, [0; 5]),
        ] {
            p.fill[3] = opacity;
            let mut canvas = RgbaImage::new(5, 1);
            let mut edge = [0; 5];
            paint_math_unit(
                &mut canvas,
                &mask,
                RigidPlacement {
                    capture: None,
                    origin: (0, 0),
                    align_to_rulings: false,
                    protect_lines: false,
                    table_edge: &mut edge,
                },
                &p,
                &mut ChaCha8Rng::seed_from_u64(0),
                &Cancellation::default(),
            )
            .unwrap();
            assert_eq!(canvas.pixels().map(|p| p[3]).collect::<Vec<_>>(), expected);
            assert_eq!(edge, [0, 1, 1, 1, 1]);
        }
    }

    #[test]
    fn locked_table_rules_stay_on_the_paper_axis_across_seeds() {
        let mut mask = GrayImage::new(201, 21);
        for y in [0, 20] {
            for x in 0..201 {
                mask[(x, y)] = Luma([255]);
            }
        }
        let p = Parameters {
            left_margin: 0.,
            right_margin: 0.,
            top_margin: 0.,
            bottom_margin: 0.,
            word_spacing: 0.,
            perturb_theta_sigma: 0.12,
            perturb_x_sigma: 0.,
            perturb_y_sigma: 0.,
            ..Default::default()
        };
        for seed in 0..8 {
            let mut canvas = RgbaImage::new(360, 180);
            paint_math_unit(
                &mut canvas,
                &mask,
                RigidPlacement {
                    capture: None,
                    origin: (60, 70),
                    align_to_rulings: true,
                    protect_lines: false,
                    table_edge: &mut [],
                },
                &p,
                &mut ChaCha8Rng::seed_from_u64(seed),
                &Cancellation::default(),
            )
            .unwrap();
            for y in [70, 90] {
                assert!((60..=260).all(|x| canvas[(x, y)][3] > 0));
            }
        }
    }
}
