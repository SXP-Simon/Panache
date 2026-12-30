//! Handwritten closed/oriented contour integrals, classical analysis and cardinal symbols, geometry, morphisms, and diagonal ellipses.
use super::{Glyph, MathPen, freehand_loop, is_li_guofu, push_quad, quad_curve};
use crate::{Result, fonts::visible_glyph, render::glyph::PenGesture};
use fontdue::Font;
use std::f32::consts::{PI, TAU};

fn ellipse_arc(
    cx: f32,
    cy: f32,
    rx: f32,
    ry: f32,
    a0: f32,
    a1: f32,
    steps: usize,
) -> Vec<(f32, f32)> {
    (0..=steps)
        .map(|i| {
            let a = a0 + (a1 - a0) * i as f32 / steps as f32;
            (cx + rx * a.cos(), cy + ry * a.sin())
        })
        .collect()
}

fn ellipse_ring(cx: f32, cy: f32, rx: f32, ry: f32, steps: usize) -> Vec<(f32, f32)> {
    let mut pts = ellipse_arc(cx, cy, rx, ry, 0., TAU, steps);
    if let Some(&first) = pts.first()
        && let Some(last) = pts.last_mut()
    {
        *last = first;
    }
    pts
}

fn ring_path(
    cx: f32,
    cy: f32,
    rx: f32,
    ry: f32,
    seed: u64,
    steps: usize,
    fine30: bool,
) -> Vec<(f32, f32)> {
    if fine30 {
        freehand_loop(cx, cy, rx, ry, -0.04, 0.12, seed, steps)
    } else {
        ellipse_ring(cx, cy, rx, ry, steps)
    }
}

fn integral_stem(x_mid: f32, y_mid: f32, h: f32, hook_w: f32) -> Vec<(f32, f32)> {
    let mut pts = quad_curve(
        (x_mid + hook_w * 0.92, y_mid - h * 0.41),
        (x_mid + hook_w * 0.52, y_mid - h * 0.55),
        (x_mid + hook_w * 0.14, y_mid - h * 0.40),
        10,
    );
    push_quad(
        &mut pts,
        (x_mid + hook_w * 0.04, y_mid - h * 0.18),
        (x_mid, y_mid),
        8,
    );
    push_quad(
        &mut pts,
        (x_mid - hook_w * 0.04, y_mid + h * 0.18),
        (x_mid - hook_w * 0.14, y_mid + h * 0.40),
        8,
    );
    push_quad(
        &mut pts,
        (x_mid - hook_w * 0.52, y_mid + h * 0.55),
        (x_mid - hook_w * 0.92, y_mid + h * 0.41),
        10,
    );
    pts
}

fn filled_disc(paths: &mut Vec<Vec<(f32, f32)>>, cx: f32, cy: f32, r_outer: f32, thickness: f32) {
    let mut r = r_outer.max(0.45);
    let step = (thickness * 0.45).max(0.35);
    while r > 0.35 {
        paths.push(ellipse_ring(cx, cy, r, r, 24));
        r -= step;
    }
    paths.push(vec![(cx - 0.35, cy), (cx + 0.35, cy)]);
}

fn organic_disc(
    paths: &mut Vec<Vec<(f32, f32)>>,
    cx: f32,
    cy: f32,
    r_outer: f32,
    thickness: f32,
    seed: u64,
    fine30: bool,
) {
    if !fine30 {
        filled_disc(paths, cx, cy, r_outer, thickness);
        return;
    }
    // Small dots use one short soft pen press; larger bulbs spiral inward continuously.
    if r_outer <= thickness * 0.72 {
        let d = (r_outer * 0.28).max(0.24);
        paths.push(vec![(cx - d, cy + d * 0.3), (cx + d, cy - d * 0.3)]);
        return;
    }
    let r = r_outer.max(0.45);
    let step = (thickness * 0.42).max(0.35);
    let mut pts = Vec::new();
    let turns = ((r / step).ceil() as usize).clamp(1, 5);
    let total = turns * 16;
    for i in 0..=total {
        let t = i as f32 / total as f32;
        let angle = -2.0 + t * TAU * turns as f32;
        let cur = r * (1. - t * 0.92);
        let wobble = 1. + 0.04 * (2. * angle + (seed & 0xff) as f32 * 0.02).sin();
        pts.push((
            cx + cur * wobble * angle.cos(),
            cy + cur * wobble * angle.sin(),
        ));
    }
    paths.push(pts);
    paths.push(vec![(cx - 0.25, cy + 0.1), (cx + 0.25, cy - 0.1)]);
}

impl MathPen {
    pub(in crate::render::glyph) fn integrals_symbol(
        &self,
        font: &Font,
        c: char,
        size: f32,
        gesture: Option<PenGesture>,
        fine30: bool,
    ) -> Result<Option<Glyph>> {
        let supported = matches!(
            c,
            '∯' | '∰'
                | '∲'
                | '∳'
                | '℘'
                | 'ℜ'
                | 'ℑ'
                | 'ℶ'
                | 'ℷ'
                | 'ℸ'
                | '∟'
                | '⊿'
                | '⊶'
                | '⊷'
                | '⊸'
                | '⊹'
                | '⋰'
                | '⋱'
        ) || (fine30 && matches!(c, '⋮' | '⋯'));
        if !supported {
            return Ok(None);
        }
        let variant = gesture.map(|g| g.hand);
        if !fine30 && variant.is_none() && !is_li_guofu(font) && visible_glyph(font, c) {
            return Ok(None);
        }

        let thickness = self.thickness(size);
        let axis = self.axis * size;
        let cap_h = (self.cap * size).max(thickness * 4.8 + 5.0);
        let x_h = (self.height * size).max(((thickness + 1.8) / 0.28).min(size));
        let base_w = (size * (self.height + 0.18)).max(x_h * 0.94);
        let seed = self.seed ^ u64::from(c) ^ u64::from(variant.unwrap_or(0)).wrapping_mul(0x9e37);
        let width;
        let mut paths = Vec::new();

        // Work directly in baseline-relative coordinates: y = 0 is the alphabetic
        // baseline, y < 0 is above, y > 0 is descender, and axis is the math axis.
        match c {
            '∯' => {
                let h = (cap_h * 1.36).max(thickness * 6.5 + 8.0);
                let y_mid = axis - cap_h * 0.10;
                let hook_w = (h * 0.18).max(thickness * 1.35 + 1.5);
                let pitch = (h * 0.24).max(thickness * 2.3 + 2.8);
                let rx = pitch * 0.5 + (h * 0.12).max(thickness * 1.3 + 1.6);
                let ry = (h * 0.135).max(thickness * 1.25 + 1.5);
                let half_span = rx.max(pitch * 0.5 + hook_w);
                let pad = (size * 0.05).max(1.4);
                width = 2. * (half_span + pad);
                let cx = width * 0.5;
                paths.push(integral_stem(
                    cx - pitch * 0.5,
                    y_mid + h * 0.006,
                    h,
                    hook_w,
                ));
                paths.push(integral_stem(
                    cx + pitch * 0.5,
                    y_mid - h * 0.006,
                    h,
                    hook_w,
                ));
                paths.push(ring_path(cx, y_mid, rx, ry, seed, 36, fine30));
            }
            '∰' => {
                let h = (cap_h * 1.36).max(thickness * 6.5 + 8.0);
                let y_mid = axis - cap_h * 0.10;
                let hook_w = (h * 0.17).max(thickness * 1.3 + 1.4);
                let pitch = (h * 0.22).max(thickness * 2.2 + 2.6);
                let rx = pitch + (h * 0.115).max(thickness * 1.25 + 1.5);
                let ry = (h * 0.135).max(thickness * 1.25 + 1.5);
                let half_span = rx.max(pitch + hook_w);
                let pad = (size * 0.05).max(1.4);
                width = 2. * (half_span + pad);
                let cx = width * 0.5;
                for i in 0..3 {
                    let offset = i as f32 - 1.;
                    paths.push(integral_stem(
                        cx + offset * pitch,
                        y_mid - h * 0.006 * offset,
                        h,
                        hook_w,
                    ));
                }
                paths.push(ring_path(cx, y_mid, rx, ry, seed, 40, fine30));
            }
            '∲' | '∳' => {
                let h = (cap_h * 1.36).max(thickness * 6.5 + 8.0);
                let y_mid = axis - cap_h * 0.10;
                let hook_w = (h * 0.18).max(thickness * 1.35 + 1.5);
                let rx = (h * 0.19).max(thickness * 2.4 + 3.0);
                let ry = (h * 0.165).max(thickness * 2.0 + 2.5);
                let wing = (h * 0.085).max(thickness * 1.25 + 1.5);
                let half_span = (rx + wing * 0.85).max(hook_w);
                let pad = (size * 0.05).max(1.4);
                width = 2. * (half_span + pad);
                let cx = width * 0.5;
                paths.push(integral_stem(cx, y_mid, h, hook_w));
                if c == '∲' {
                    // Going up on the left flank indicates clockwise orientation.
                    paths.push(ellipse_arc(
                        cx,
                        y_mid,
                        rx,
                        ry,
                        PI + 0.52,
                        PI + TAU - 0.06,
                        32,
                    ));
                    let tip = (cx - rx, y_mid - ry * 0.04);
                    paths.push(vec![
                        (tip.0 - wing * 0.82, tip.1 + wing * 1.05),
                        tip,
                        (tip.0 + wing * 0.60, tip.1 + wing * 1.00),
                    ]);
                } else {
                    // Going up on the right flank indicates counterclockwise orientation.
                    paths.push(ellipse_arc(cx, y_mid, rx, ry, -0.52, -TAU + 0.06, 32));
                    let tip = (cx + rx, y_mid - ry * 0.04);
                    paths.push(vec![
                        (tip.0 - wing * 0.60, tip.1 + wing * 1.00),
                        tip,
                        (tip.0 + wing * 0.82, tip.1 + wing * 1.05),
                    ]);
                }
            }
            '℘' => {
                let desc = (x_h * 0.34).max(thickness * 1.6 + 1.8);
                let h = x_h * 1.02;
                width = (base_w * 0.90).max(h * 0.96);
                let mut stroke = vec![(width * 0.30, -h * 0.86)];
                push_quad(
                    &mut stroke,
                    (width * 0.10, -h * 0.42),
                    (width * 0.16, desc * 0.92),
                    10,
                );
                push_quad(
                    &mut stroke,
                    (width * 0.28, desc * 1.08),
                    (width * 0.38, desc * 0.35),
                    8,
                );
                push_quad(
                    &mut stroke,
                    (width * 0.34, -h * 0.02),
                    (width * 0.26, -h * 0.26),
                    8,
                );
                push_quad(
                    &mut stroke,
                    (width * 0.44, -h * 0.96),
                    (width * 0.72, -h * 0.90),
                    10,
                );
                push_quad(
                    &mut stroke,
                    (width * 0.92, -h * 0.62),
                    (width * 0.78, -h * 0.14),
                    10,
                );
                push_quad(
                    &mut stroke,
                    (width * 0.56, desc * 0.10),
                    (width * 0.52, -h * 0.30),
                    8,
                );
                push_quad(
                    &mut stroke,
                    (width * 0.52, -h * 0.38),
                    (width * 0.64, -h * 0.44),
                    6,
                );
                paths.push(stroke);
            }
            'ℜ' => {
                let h = cap_h * 1.02;
                width = (base_w * 0.96).max(h * 0.88);
                let mut spine = quad_curve(
                    (width * 0.10, -h * 0.68),
                    (width * 0.08, -h * 0.98),
                    (width * 0.32, -h * 0.90),
                    10,
                );
                spine.push((width * 0.32, -h * 0.08));
                spine.push((width * 0.20, 0.));
                spine.push((width * 0.12, -h * 0.08));
                paths.push(spine);

                let mut bowl = quad_curve(
                    (width * 0.32, -h * 0.84),
                    (width * 0.64, -h * 1.02),
                    (width * 0.82, -h * 0.74),
                    10,
                );
                push_quad(
                    &mut bowl,
                    (width * 0.80, -h * 0.48),
                    (width * 0.32, -h * 0.48),
                    10,
                );
                paths.push(bowl);

                let mut leg = quad_curve(
                    (width * 0.48, -h * 0.48),
                    (width * 0.68, -h * 0.36),
                    (width * 0.72, -h * 0.04),
                    8,
                );
                leg.push((width * 0.80, 0.));
                leg.push((width * 0.92, -h * 0.14));
                paths.push(leg);
            }
            'ℑ' => {
                let h = cap_h * 1.02;
                width = (base_w * 0.90).max(h * 0.82);
                let mut canopy = quad_curve(
                    (width * 0.22, -h * 0.70),
                    (width * 0.08, -h * 0.88),
                    (width * 0.30, -h * 0.96),
                    8,
                );
                push_quad(
                    &mut canopy,
                    (width * 0.64, -h * 0.82),
                    (width * 0.86, -h * 0.96),
                    10,
                );
                paths.push(canopy);

                let mut spine = quad_curve(
                    (width * 0.68, -h * 0.82),
                    (width * 0.56, -h * 0.56),
                    (width * 0.72, -h * 0.28),
                    10,
                );
                push_quad(&mut spine, (width * 0.78, h * 0.02), (width * 0.46, 0.), 10);
                push_quad(
                    &mut spine,
                    (width * 0.14, -h * 0.02),
                    (width * 0.16, -h * 0.24),
                    8,
                );
                spine.push((width * 0.30, -h * 0.26));
                paths.push(spine);
            }
            'ℶ' => {
                let h = cap_h * 0.96;
                width = (base_w * 0.86).max(h * 0.84);
                let y_bot = -h * 0.10;
                if fine30 {
                    let mut top = quad_curve(
                        (width * 0.18, -h * 0.95),
                        (width * 0.26, -h * 0.87),
                        (width * 0.66, -h * 0.89),
                        8,
                    );
                    push_quad(
                        &mut top,
                        (width * 0.76, -h * 0.86),
                        (width * 0.72, -h * 0.74),
                        6,
                    );
                    push_quad(
                        &mut top,
                        (width * 0.70, -h * 0.42),
                        (width * 0.72, y_bot),
                        8,
                    );
                    paths.push(top);
                    paths.push(quad_curve(
                        (width * 0.14, y_bot),
                        (width * 0.52, y_bot + h * 0.02),
                        (width * 0.90, y_bot - h * 0.015),
                        8,
                    ));
                } else {
                    paths.push(vec![
                        (width * 0.18, -h * 0.98),
                        (width * 0.22, -h * 0.88),
                        (width * 0.72, -h * 0.88),
                        (width * 0.72, y_bot),
                    ]);
                    paths.push(vec![(width * 0.14, y_bot), (width * 0.90, y_bot)]);
                }
            }
            'ℷ' => {
                let h = cap_h * 0.96;
                width = (base_w * 0.80).max(h * 0.76);
                let mut main = if fine30 {
                    quad_curve(
                        (width * 0.22, -h * 0.95),
                        (width * 0.30, -h * 0.86),
                        (width * 0.64, -h * 0.84),
                        8,
                    )
                } else {
                    vec![
                        (width * 0.22, -h * 0.98),
                        (width * 0.28, -h * 0.88),
                        (width * 0.64, -h * 0.84),
                    ]
                };
                push_quad(&mut main, (width * 0.54, -h * 0.44), (width * 0.78, 0.), 10);
                paths.push(main);
                paths.push(quad_curve(
                    (width * 0.58, -h * 0.40),
                    (width * 0.36, -h * 0.22),
                    (width * 0.18, 0.),
                    8,
                ));
            }
            'ℸ' => {
                let h = cap_h * 0.96;
                width = (base_w * 0.86).max(h * 0.84);
                if fine30 {
                    paths.push(quad_curve(
                        (width * 0.16, -h * 0.94),
                        (width * 0.32, -h * 0.86),
                        (width * 0.90, -h * 0.89),
                        10,
                    ));
                    paths.push(quad_curve(
                        (width * 0.70, -h * 0.88),
                        (width * 0.62, -h * 0.45),
                        (width * 0.58, 0.),
                        8,
                    ));
                } else {
                    paths.push(vec![
                        (width * 0.16, -h * 0.98),
                        (width * 0.20, -h * 0.88),
                        (width * 0.90, -h * 0.88),
                    ]);
                    paths.push(vec![(width * 0.70, -h * 0.88), (width * 0.58, 0.)]);
                }
            }
            '∟' => {
                let h = cap_h * 0.92;
                width = (base_w * 0.86).max(h * 0.86);
                let y_bot = -h * 0.14;
                if fine30 {
                    let mut p = quad_curve(
                        (width * 0.17, -h * 0.96),
                        (width * 0.15, -h * 0.55),
                        (width * 0.16, y_bot),
                        8,
                    );
                    push_quad(
                        &mut p,
                        (width * 0.52, y_bot + h * 0.02),
                        (width * 0.88, y_bot - h * 0.015),
                        8,
                    );
                    paths.push(p);
                } else {
                    paths.push(vec![
                        (width * 0.16, -h * 0.96),
                        (width * 0.16, y_bot),
                        (width * 0.88, y_bot),
                    ]);
                }
            }
            '⊿' => {
                let h = cap_h * 0.92;
                width = (base_w * 0.90).max(h * 0.92);
                let y_bot = -h * 0.14;
                let y_top = -h * 0.96;
                if fine30 {
                    let mut p = quad_curve(
                        (width * 0.12, y_bot),
                        (width * 0.49, y_bot + h * 0.02),
                        (width * 0.86, y_bot - h * 0.01),
                        8,
                    );
                    push_quad(
                        &mut p,
                        (width * 0.87, (y_bot + y_top) * 0.5),
                        (width * 0.86, y_top),
                        8,
                    );
                    push_quad(
                        &mut p,
                        (width * 0.48, (y_bot + y_top) * 0.52),
                        (width * 0.12, y_bot),
                        10,
                    );
                    paths.push(p);
                } else {
                    paths.push(vec![
                        (width * 0.12, y_bot),
                        (width * 0.86, y_bot),
                        (width * 0.86, y_top),
                        (width * 0.12, y_bot),
                    ]);
                }
            }
            '⊶' | '⊷' | '⊸' => {
                let r_open = (x_h * 0.165).max(thickness * 1.10 + 1.35);
                let pad = (size * 0.05).max(1.4);
                width = (base_w * 1.14).max(4. * r_open + 2. * pad + thickness * 2.0 + 4.8);
                let x_left = pad + r_open;
                let x_right = width - pad - r_open;
                match c {
                    '⊶' => {
                        paths.push(ring_path(x_left, axis, r_open, r_open, seed, 28, fine30));
                        paths.push(vec![(x_left + r_open, axis), (x_right - r_open, axis)]);
                        organic_disc(
                            &mut paths,
                            x_right,
                            axis,
                            r_open,
                            thickness,
                            seed ^ 1,
                            fine30,
                        );
                    }
                    '⊷' => {
                        organic_disc(
                            &mut paths,
                            x_left,
                            axis,
                            r_open,
                            thickness,
                            seed ^ 1,
                            fine30,
                        );
                        paths.push(vec![(x_left + r_open, axis), (x_right - r_open, axis)]);
                        paths.push(ring_path(x_right, axis, r_open, r_open, seed, 28, fine30));
                    }
                    '⊸' => {
                        paths.push(vec![
                            (pad + thickness * 0.3, axis),
                            (x_right - r_open, axis),
                        ]);
                        paths.push(ring_path(x_right, axis, r_open, r_open, seed, 28, fine30));
                    }
                    _ => unreachable!(),
                }
            }
            '⊹' => {
                let arm_outer = (x_h * 0.48).max(thickness * 2.6 + 4.6);
                let arm_inner = (arm_outer * 0.42).max(thickness * 1.15 + 2.3);
                width = (base_w * 0.88).max(2. * arm_outer + thickness * 2. + 3.0);
                let cx = width * 0.5;
                paths.push(vec![(cx, axis - arm_outer), (cx, axis - arm_inner)]);
                paths.push(vec![(cx, axis + arm_inner), (cx, axis + arm_outer)]);
                paths.push(vec![(cx - arm_outer, axis), (cx - arm_inner, axis)]);
                paths.push(vec![(cx + arm_inner, axis), (cx + arm_outer, axis)]);
            }
            '⋰' | '⋱' => {
                let dot_r = (size * 0.024).max(thickness * 0.55).max(0.55);
                let step = (x_h * 0.36).max(dot_r * 2.2 + thickness * 1.6 + 2.4);
                width = (base_w * 0.96).max(2. * (step + dot_r) + thickness * 2.0 + 3.0);
                let cx = width * 0.5;
                for (i, k) in [-1f32, 0., 1.].into_iter().enumerate() {
                    let x = cx + k * step;
                    let y = if c == '⋰' {
                        axis - k * step
                    } else {
                        axis + k * step
                    };
                    organic_disc(&mut paths, x, y, dot_r, thickness, seed ^ i as u64, fine30);
                }
            }
            '⋮' => {
                let dot_r = (size * 0.024).max(thickness * 0.55).max(0.55);
                let step = (x_h * 0.42).max(dot_r * 2.2 + thickness * 1.8 + 2.6);
                width = (base_w * 0.44).max(dot_r * 2.4 + thickness * 2.2 + 2.6);
                let cx = width * 0.5;
                for (i, k) in [-1f32, 0., 1.].into_iter().enumerate() {
                    let jitter = [0.06, -0.05, 0.04][i] * thickness;
                    organic_disc(
                        &mut paths,
                        cx + jitter,
                        axis + k * step,
                        dot_r,
                        thickness,
                        seed ^ i as u64,
                        true,
                    );
                }
            }
            '⋯' => {
                let dot_r = (size * 0.024).max(thickness * 0.55).max(0.55);
                let step = (x_h * 0.34).max(dot_r * 2.2 + thickness * 1.6 + 2.4);
                width = (base_w * 1.02).max(2. * (step + dot_r) + thickness * 2.0 + 3.0);
                let cx = width * 0.5;
                for (i, k) in [-1f32, 0., 1.].into_iter().enumerate() {
                    let jy = [0.08, -0.06, 0.05][i] * thickness;
                    organic_disc(
                        &mut paths,
                        cx + k * step,
                        axis + jy,
                        dot_r,
                        thickness,
                        seed ^ i as u64,
                        true,
                    );
                }
            }
            _ => unreachable!(),
        }

        self.style_paths(size, width, axis, &mut paths, variant);
        let advance = width + size * 0.08;
        if fine30 {
            self.draw_contact(thickness, advance, &paths, gesture)
                .map(Some)
        } else if variant.is_some() || self.dynamics || self.naturalness > 0. {
            self.draw_shaped(size, advance, &paths).map(Some)
        } else {
            self.draw(size, advance, &paths).map(Some)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        MathWritingStyle, Parameters,
        render::glyph::{Glyphs, tests::book},
    };
    use std::collections::VecDeque;

    const ALL: [char; 18] = [
        '∯', '∰', '∲', '∳', '℘', 'ℜ', 'ℑ', 'ℶ', 'ℷ', 'ℸ', '∟', '⊿', '⊶', '⊷', '⊸', '⊹', '⋰', '⋱',
    ];

    fn ink_pixels(g: &Glyph) -> usize {
        g.mask.iter().filter(|&&v| v > 80).count()
    }

    fn horizontal_segments(g: &Glyph, y: u32) -> usize {
        let mut count = 0;
        let mut inside = false;
        for x in 0..g.mask.width() {
            let ink = g.mask[(x, y)][0] > 80;
            if ink && !inside {
                count += 1;
            }
            inside = ink;
        }
        count
    }

    fn connected_components(g: &Glyph) -> usize {
        let (w, h) = (g.mask.width(), g.mask.height());
        let mut seen = vec![false; (w * h) as usize];
        let mut count = 0;
        let mut queue = VecDeque::new();
        for y in 0..h {
            for x in 0..w {
                let idx = (y * w + x) as usize;
                if seen[idx] || g.mask[(x, y)][0] <= 80 {
                    continue;
                }
                count += 1;
                seen[idx] = true;
                queue.push_back((x, y));
                while let Some((cx, cy)) = queue.pop_front() {
                    for dy in -1i32..=1 {
                        for dx in -1i32..=1 {
                            let (nx, ny) = (cx as i32 + dx, cy as i32 + dy);
                            if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                                continue;
                            }
                            let nidx = (ny as u32 * w + nx as u32) as usize;
                            if !seen[nidx] && g.mask[(nx as u32, ny as u32)][0] > 80 {
                                seen[nidx] = true;
                                queue.push_back((nx as u32, ny as u32));
                            }
                        }
                    }
                }
            }
        }
        count
    }

    fn band_centroid_x(g: &Glyph, y0: u32, y1: u32) -> f32 {
        let (mut sum, mut total) = (0f32, 0f32);
        for y in y0..y1.min(g.mask.height()) {
            for x in 0..g.mask.width() {
                let w = f32::from(g.mask[(x, y)][0]);
                sum += x as f32 * w;
                total += w;
            }
        }
        (sum / total.max(1.)) / g.mask.width().saturating_sub(1).max(1) as f32
    }

    fn centroid_x(g: &Glyph) -> f32 {
        band_centroid_x(g, 0, g.mask.height())
    }

    fn region_ink(g: &Glyph, y0: u32, y1: u32) -> usize {
        let mut total = 0;
        for y in y0..y1.min(g.mask.height()) {
            for x in 0..g.mask.width() {
                if g.mask[(x, y)][0] > 80 {
                    total += 1;
                }
            }
        }
        total
    }

    #[test]
    fn preserves_native_glyphs_and_fills_missing_fonts() {
        let yz = book("悠哉手写体");
        let yz_pen = MathPen::sample(yz.primary());
        for c in ALL {
            assert!(
                yz_pen
                    .integrals_symbol(yz.primary(), c, 36., None, false)
                    .unwrap()
                    .is_none(),
                "悠哉手写体 native {c} should be preserved"
            );
            let loose = yz_pen
                .integrals_symbol(
                    yz.primary(),
                    c,
                    36.,
                    Some(PenGesture {
                        hand: 0,
                        ..Default::default()
                    }),
                    false,
                )
                .unwrap()
                .expect("loose variant synthesizes glyph");
            assert!(ink_pixels(&loose) > 0, "悠哉手写体 loose {c} has ink");
            assert!(
                loose.advance >= loose.right() as f32,
                "悠哉手写体 loose {c} advance covers right"
            );
        }

        let wk = book("霞鹜文楷");
        let wk_pen = MathPen::sample(wk.primary());
        let wk_native = ['∯', '∰', '∟', '⊿', '⋰', '⋱'];
        for c in ALL {
            let res = wk_pen
                .integrals_symbol(wk.primary(), c, 36., None, false)
                .unwrap();
            if wk_native.contains(&c) {
                assert!(res.is_none(), "霞鹜文楷 native {c} should be preserved");
            } else {
                let g = res.expect("霞鹜文楷 missing glyph synthesized");
                assert!(ink_pixels(&g) > 0, "霞鹜文楷 {c} has ink");
                assert!(g.advance >= g.right() as f32, "霞鹜文楷 {c} advance");
            }
        }

        let mh = book("霞鹜漫黑");
        let mh_pen = MathPen::sample(mh.primary());
        let mh_native = ['∯', '∰', '∟', '⊿'];
        for c in ALL {
            let res = mh_pen
                .integrals_symbol(mh.primary(), c, 36., None, false)
                .unwrap();
            if mh_native.contains(&c) {
                assert!(res.is_none(), "霞鹜漫黑 native {c} should be preserved");
            } else {
                let g = res.expect("霞鹜漫黑 missing glyph synthesized");
                assert!(ink_pixels(&g) > 0, "霞鹜漫黑 {c} has ink");
                assert!(g.advance >= g.right() as f32, "霞鹜漫黑 {c} advance");
            }
        }

        for font_name in ["云烟体", "李国夫手写体", "华阳手写体"] {
            let b = book(font_name);
            let pen = MathPen::sample(b.primary());
            for size in [24., 48.] {
                for variant in [None, Some(0), Some(1), Some(2), Some(3)] {
                    let gesture = variant.map(|hand| PenGesture {
                        hand,
                        ..Default::default()
                    });
                    for c in ALL {
                        let g = pen
                            .integrals_symbol(b.primary(), c, size, gesture, false)
                            .unwrap()
                            .expect("missing or overridden glyph must synthesize");
                        assert!(
                            ink_pixels(&g) > 0,
                            "{font_name} {c} {size} {variant:?} has ink"
                        );
                        assert!(
                            g.advance >= g.right() as f32,
                            "{font_name} {c} {size} {variant:?} advance {} < right {}",
                            g.advance,
                            g.right()
                        );
                    }
                }
            }
            let mut active_pen = MathPen::sample(b.primary());
            active_pen.naturalness = 1.;
            active_pen.dynamics = true;
            for size in [16., 96.] {
                for c in ALL {
                    let g = active_pen
                        .integrals_symbol(b.primary(), c, size, None, false)
                        .unwrap()
                        .expect("active pen synthesizes glyph");
                    assert!(ink_pixels(&g) > 0, "{font_name} active {c} {size}");
                    assert!(
                        g.advance >= g.right() as f32,
                        "{font_name} active {c} {size} advance"
                    );
                }
            }
        }
    }

    #[test]
    fn preserves_topological_separation_and_orientations() {
        for font_name in ["云烟体", "李国夫手写体", "华阳手写体"] {
            let b = book(font_name);
            let pen = MathPen::sample(b.primary());
            for size in [24., 48.] {
                let draw = |c| {
                    pen.integrals_symbol(b.primary(), c, size, None, true)
                        .unwrap()
                        .unwrap()
                };

                // Integral stem counts at upper stem scanline.
                let oiint = draw('∯');
                let oiiint = draw('∰');
                let cw = draw('∲');
                let ccw = draw('∳');
                assert_eq!(
                    horizontal_segments(&cw, (cw.mask.height() as f32 * 0.24) as u32),
                    1,
                    "{font_name} ∲ {size} upper stem"
                );
                assert_eq!(
                    horizontal_segments(&ccw, (ccw.mask.height() as f32 * 0.24) as u32),
                    1,
                    "{font_name} ∳ {size} upper stem"
                );
                assert_eq!(
                    horizontal_segments(&oiint, (oiint.mask.height() as f32 * 0.24) as u32),
                    2,
                    "{font_name} ∯ {size} upper stems"
                );
                assert_eq!(
                    horizontal_segments(&oiiint, (oiiint.mask.height() as f32 * 0.24) as u32),
                    3,
                    "{font_name} ∰ {size} upper stems"
                );
                assert!(
                    oiiint.mask.width() > oiint.mask.width(),
                    "{font_name} {size} ∰ wider than ∯"
                );
                assert!(
                    oiiint.mask.width() > cw.mask.width(),
                    "{font_name} {size} ∰ wider than ∲"
                );
                assert!(
                    oiint.mask.width() as f32 > cw.mask.width() as f32 * 0.75,
                    "{font_name} {size} ∯ wider than ∲ * 0.75"
                );

                // Orientation: ∲ arrowhead protrudes from the left flank of the ring,
                // while ∳ protrudes from the right flank. Measure relative to the stem
                // center so the protruding wing does not invert bbox-normalized centroids.
                let stem_center_x = |g: &Glyph| {
                    let y0 = (g.mask.height() as f32 * 0.16) as u32;
                    let y1 = (g.mask.height() as f32 * 0.30) as u32;
                    let (mut sum, mut total) = (0f32, 0f32);
                    for y in y0..y1.min(g.mask.height()) {
                        for x in 0..g.mask.width() {
                            let w = f32::from(g.mask[(x, y)][0]);
                            sum += x as f32 * w;
                            total += w;
                        }
                    }
                    sum / total.max(1.)
                };
                let ring_asymmetry = |g: &Glyph| {
                    let cx = stem_center_x(g);
                    let y0 = (g.mask.height() as f32 * 0.42) as u32;
                    let y1 = (g.mask.height() as f32 * 0.64) as u32;
                    let (mut min_x, mut max_x) = (g.mask.width() as f32, 0f32);
                    for y in y0..y1.min(g.mask.height()) {
                        for x in 0..g.mask.width() {
                            if g.mask[(x, y)][0] > 80 {
                                min_x = min_x.min(x as f32);
                                max_x = max_x.max(x as f32);
                            }
                        }
                    }
                    (max_x - cx) - (cx - min_x)
                };
                let cw_asym = ring_asymmetry(&cw);
                let ccw_asym = ring_asymmetry(&ccw);
                assert!(
                    cw_asym < ccw_asym,
                    "{font_name} {size} ∲ flank asymmetry {cw_asym} should be left of ∳ {ccw_asym}"
                );

                // Weierstrass p descends below baseline-seated capitals and geometry.
                let wp = draw('℘');
                for c in ['ℜ', 'ℑ', 'ℶ', 'ℷ', 'ℸ', '∟', '⊿'] {
                    let seated = draw(c);
                    assert!(
                        wp.bottom() > seated.bottom(),
                        "{font_name} {size} ℘ bottom {} should exceed {c} bottom {}",
                        wp.bottom(),
                        seated.bottom()
                    );
                }

                // ℶ has a bottom horizontal base bar; ℸ is open at the bottom.
                let beth = draw('ℶ');
                let daleth = draw('ℸ');
                let beth_bot = region_ink(&beth, beth.mask.height() * 5 / 6, beth.mask.height());
                let daleth_bot =
                    region_ink(&daleth, daleth.mask.height() * 5 / 6, daleth.mask.height());
                assert!(
                    beth_bot > daleth_bot,
                    "{font_name} {size} ℶ bottom ink {beth_bot} should exceed ℸ {daleth_bot}"
                );

                // ∟ has 1 vertical stroke at mid-height; ⊿ has hypotenuse + vertical leg.
                let right_angle = draw('∟');
                let right_tri = draw('⊿');
                assert_eq!(
                    horizontal_segments(&right_angle, right_angle.mask.height() / 2),
                    1,
                    "{font_name} ∟ {size} mid-height segments"
                );
                assert_eq!(
                    horizontal_segments(&right_tri, right_tri.mask.height() / 2),
                    2,
                    "{font_name} ⊿ {size} mid-height segments"
                );

                // Morphisms: ⊶ (○──●) heavier right than ⊷ (●──○); hollow/solid bulbs.
                let origof = draw('⊶');
                let imageof = draw('⊷');
                let multimap = draw('⊸');
                assert!(
                    centroid_x(&origof) > centroid_x(&imageof),
                    "{font_name} {size} ⊶ centroid {} should exceed ⊷ {}",
                    centroid_x(&origof),
                    centroid_x(&imageof)
                );
                let has_hollow_in_x_range = |g: &Glyph, x0: u32, x1: u32| {
                    let y = g.mask.height() / 2;
                    let mut saw_ink_left = false;
                    let mut saw_hole = false;
                    for x in x0..x1.min(g.mask.width()) {
                        let ink = g.mask[(x, y)][0] > 80;
                        if ink && !saw_hole {
                            saw_ink_left = true;
                        } else if saw_ink_left && !ink {
                            saw_hole = true;
                        } else if saw_hole && ink {
                            return true;
                        }
                    }
                    false
                };
                assert!(
                    has_hollow_in_x_range(&origof, 0, origof.mask.width() / 2),
                    "{font_name} {size} ⊶ left ring should be hollow"
                );
                assert!(
                    !has_hollow_in_x_range(&origof, origof.mask.width() / 2, origof.mask.width()),
                    "{font_name} {size} ⊶ right bulb should be solid"
                );
                assert!(
                    !has_hollow_in_x_range(&imageof, 0, imageof.mask.width() / 2),
                    "{font_name} {size} ⊷ left bulb should be solid"
                );
                assert!(
                    has_hollow_in_x_range(&imageof, imageof.mask.width() / 2, imageof.mask.width()),
                    "{font_name} {size} ⊷ right ring should be hollow"
                );
                assert!(
                    has_hollow_in_x_range(
                        &multimap,
                        multimap.mask.width() / 2,
                        multimap.mask.width()
                    ),
                    "{font_name} {size} ⊸ right ring should be hollow"
                );
                let multimap_left_ink = (0..multimap.mask.height())
                    .flat_map(|y| (0..multimap.mask.width() / 3).map(move |x| (x, y)))
                    .filter(|&(x, y)| multimap.mask[(x, y)][0] > 80)
                    .count();
                let imageof_left_ink = (0..imageof.mask.height())
                    .flat_map(|y| (0..imageof.mask.width() / 3).map(move |x| (x, y)))
                    .filter(|&(x, y)| imageof.mask[(x, y)][0] > 80)
                    .count();
                assert!(
                    multimap_left_ink < imageof_left_ink,
                    "{font_name} {size} ⊸ left shaft {multimap_left_ink} should be lighter than ⊷ bulb {imageof_left_ink}"
                );

                // ⊹ has a clear open center, 4 separated ticks, 2 horizontal segments in the middle band, and upper/lower ticks.
                let hermitian = draw('⊹');
                let (hw, hh) = (hermitian.mask.width(), hermitian.mask.height());
                assert!(
                    hermitian.mask[(hw / 2, hh / 2)][0] < 80,
                    "{font_name} {size} ⊹ center should be open"
                );
                assert_eq!(
                    connected_components(&hermitian),
                    4,
                    "{font_name} {size} ⊹ should have 4 separated ticks"
                );
                assert!(
                    (hh / 3..=(hh * 2 / 3)).any(|y| horizontal_segments(&hermitian, y) == 2),
                    "{font_name} {size} ⊹ middle band should have 2 horizontal segments"
                );
                assert!(region_ink(&hermitian, 0, hh / 3) > 0, "{font_name} ⊹ upper");
                assert!(
                    region_ink(&hermitian, hh * 2 / 3, hh) > 0,
                    "{font_name} ⊹ lower"
                );

                // Diagonal ellipses: 3 distinct components with opposite diagonal tilt.
                let iddots = draw('⋰');
                let ddots = draw('⋱');
                assert_eq!(
                    connected_components(&iddots),
                    3,
                    "{font_name} ⋰ {size} should have 3 dots"
                );
                assert_eq!(
                    connected_components(&ddots),
                    3,
                    "{font_name} ⋱ {size} should have 3 dots"
                );
                let iddots_top = band_centroid_x(&iddots, 0, (iddots.mask.height() / 3).max(1));
                let ddots_top = band_centroid_x(&ddots, 0, (ddots.mask.height() / 3).max(1));
                assert!(
                    iddots_top > 0.55 && ddots_top < 0.45,
                    "{font_name} {size} diagonal tilts: ⋰={iddots_top}, ⋱={ddots_top}"
                );
            }
        }
    }

    #[test]
    fn written_integrals_flag_gates_fallback_in_glyphs() {
        let b = book("云烟体");
        for style in [MathWritingStyle::Neat, MathWritingStyle::Loose] {
            let p_off = Parameters {
                math_writing_style: style,
                ..Parameters::default()
            };
            let mut glyphs_off = Glyphs::with_parameters(&b, &p_off).unwrap();
            glyphs_off.written_integrals = false;
            glyphs_off.written_fine30 = false;
            for c in ALL {
                let g = glyphs_off.draw_character(c, 36., false, None, 0).unwrap();
                assert!(
                    !g.ink,
                    "{style:?} written_integrals=false {c} should be empty"
                );
            }

            let mut glyphs_on = Glyphs::with_parameters(&b, &p_off).unwrap();
            glyphs_on.written_integrals = true;
            for c in ALL {
                let g = glyphs_on.draw_character(c, 36., false, None, 0).unwrap();
                assert!(
                    g.ink && ink_pixels(&g) > 0,
                    "{style:?} written_integrals=true {c} should draw ink"
                );
            }
        }
    }
}
