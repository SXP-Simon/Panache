//! Unified monoline human-handwriting strokes for big operators, slanted contour
//! integrals, aleph, infinity, and circled operators (gated on `written_fine30`,
//! active in both Neat and Loose modes across all fonts).
use super::{Glyph, MathPen, freehand_loop, freehand_loop_point, push_quad, quad_curve};
use crate::{Result, render::glyph::PenGesture};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};

/// Single-stroke human summation / capital sigma:
/// top-right -> top-left -> waist -> bottom-left -> bottom-right.
/// Zero detached floating cap and zero vertical print-serif ticks.
fn single_stroke_sigma(h: f32, w: f32, gesture: Option<PenGesture>) -> Vec<(f32, f32)> {
    let (hand, entry, exit) = match gesture {
        Some(g) => (g.hand, g.entry(), g.exit()),
        None => (0, 0., 0.),
    };
    let (waist_u, waist_v, top_tilt, bot_ext) = match hand {
        0 => (0.58, 0.00, -0.02, 0.00),
        1 => (0.52, 0.03, 0.02, 0.05),
        2 => (0.64, -0.03, -0.03, -0.04),
        _ => (0.55, 0.02, 0.01, 0.02),
    };
    let top_r = (
        w * (0.94 + 0.04 * entry),
        -h * (0.49 - top_tilt - 0.03 * entry),
    );
    let top_l = (w * 0.06, -h * (0.48 + top_tilt * 0.5));
    let waist = (
        w * (waist_u + 0.06 * entry).clamp(0.46, 0.72),
        h * (waist_v + 0.03 * exit),
    );
    let bot_l = (w * 0.04, h * (0.49 - 0.02 * exit));
    let bot_r = (w * (0.95 + bot_ext + 0.05 * exit), h * (0.47 - 0.04 * exit));

    // Subtle soft rounded turns keep the stroke fluid and unmistakably single-stroke.
    let mut pts = quad_curve(
        top_r,
        ((top_r.0 + top_l.0) * 0.5, top_r.1 - h * 0.02),
        (top_l.0 + w * 0.10, top_l.1),
        6,
    );
    push_quad(&mut pts, top_l, (top_l.0 + w * 0.10, top_l.1 + h * 0.09), 4);
    push_quad(
        &mut pts,
        (
            top_l.0 + (waist.0 - top_l.0) * 0.45,
            top_l.1 + (waist.1 - top_l.1) * 0.48,
        ),
        (waist.0 - w * 0.08, waist.1 - h * 0.07),
        5,
    );
    push_quad(&mut pts, waist, (waist.0 - w * 0.08, waist.1 + h * 0.08), 4);
    push_quad(
        &mut pts,
        (
            waist.0 + (bot_l.0 - waist.0) * 0.48,
            waist.1 + (bot_l.1 - waist.1) * 0.50,
        ),
        (bot_l.0 + w * 0.10, bot_l.1 - h * 0.09),
        5,
    );
    push_quad(&mut pts, bot_l, (bot_l.0 + w * 0.12, bot_l.1), 4);
    push_quad(
        &mut pts,
        (
            (bot_l.0 + bot_r.0) * 0.5,
            bot_l.1 + h * 0.01 - h * 0.02 * exit,
        ),
        bot_r,
        6,
    );
    pts
}

/// Shared S-inflected integral stem used across ∫, ∬, ∭, ⨌, ∮, ∯, ∰, ∲, ∳.
/// Keeps intrinsic pre-slant minimal so `style_paths` supplies the natural right lean
/// without double-shearing the stem into a straight '/' slash.
fn slanted_integral_stem(cx: f32, y_mid: f32, h: f32) -> Vec<(f32, f32)> {
    let diag = h * 0.045;
    let hook = h * 0.23;
    let mut pts = quad_curve(
        (cx + hook * 0.96, y_mid - h * 0.36),
        (cx + hook * 1.02, y_mid - h * 0.54),
        (cx + diag * 1.45, y_mid - h * 0.44),
        10,
    );
    push_quad(
        &mut pts,
        (cx + diag * 0.35, y_mid - h * 0.22),
        (cx, y_mid),
        8,
    );
    push_quad(
        &mut pts,
        (cx - diag * 0.35, y_mid + h * 0.22),
        (cx - diag * 1.45, y_mid + h * 0.44),
        8,
    );
    push_quad(
        &mut pts,
        (cx - hook * 1.02, y_mid + h * 0.54),
        (cx - hook * 0.96, y_mid + h * 0.36),
        10,
    );
    pts
}

#[allow(clippy::too_many_arguments)]
fn tilted_ellipse_arc(
    cx: f32,
    cy: f32,
    rx: f32,
    ry: f32,
    tilt: f32,
    a0: f32,
    a1: f32,
    steps: usize,
) -> Vec<(f32, f32)> {
    let (s, c) = tilt.sin_cos();
    (0..=steps)
        .map(|i| {
            let a = a0 + (a1 - a0) * i as f32 / steps as f32;
            let lx = rx * a.cos();
            let ly = ry * a.sin();
            (cx + lx * c - ly * s, cy + lx * s + ly * c)
        })
        .collect()
}

fn tilted_ellipse_tangent(rx: f32, ry: f32, tilt: f32, a: f32, sign: f32) -> (f32, f32) {
    let (s, c) = tilt.sin_cos();
    let dx = -rx * a.sin() * sign;
    let dy = ry * a.cos() * sign;
    let tx = dx * c - dy * s;
    let ty = dx * s + dy * c;
    let len = tx.hypot(ty).max(1e-4);
    (tx / len, ty / len)
}

impl MathPen {
    pub(in crate::render::glyph) fn human_operator(
        &self,
        c: char,
        size: f32,
        gesture: Option<PenGesture>,
    ) -> Result<Option<Glyph>> {
        if !matches!(
            c,
            '∑' | 'Σ'
                | '∏'
                | '∐'
                | '∫'
                | '∬'
                | '∭'
                | '⨌'
                | '∮'
                | '∯'
                | '∰'
                | '∲'
                | '∳'
                | 'ℵ'
                | '∞'
                | '⊕'
                | '⊖'
                | '⊗'
                | '⊘'
                | '⊙'
                | '⨁'
                | '⨂'
                | '⨀'
                | '⦵'
                | '∀'
                | '∃'
                | '∄'
                | '⋀'
                | '⋁'
        ) {
            return Ok(None);
        }

        let thickness = self.thickness(size);
        let axis = self.axis * size;
        let cap_h = (self.cap * size).max(thickness * 4.8 + 5.0);
        let x_h = (self.height * size).max(((thickness + 1.8) / 0.28).min(size));
        let hand = gesture.map(|g| g.hand);
        let seed = self.seed ^ u64::from(c) ^ u64::from(hand.unwrap_or(0)).wrapping_mul(0x9e37);
        let mut paths: Vec<Vec<(f32, f32)>> = Vec::new();
        let width;
        let mut pad_right = size * 0.08;

        match c {
            '∑' | 'Σ' => {
                let is_op = c == '∑';
                let h = if is_op {
                    (cap_h * 1.22).max(thickness * 5.8 + 7.0)
                } else {
                    cap_h.max(thickness * 4.8 + 5.0)
                };
                width = h * if is_op { 0.78 } else { 0.76 };
                let mut stroke = single_stroke_sigma(h, width, gesture);
                let cy = if is_op { axis } else { -h * 0.49 };
                for (_, y) in &mut stroke {
                    *y += cy;
                }
                paths.push(stroke);
            }
            '∏' | '∐' => {
                let h = (cap_h * 1.20).max(thickness * 5.8 + 7.0);
                width = h * 0.88;
                let top_y = axis - h * 0.48;
                let bot_y = axis + h * 0.48;
                let hv = hand.map_or(0f32, |v| [-0.02, 0.025, -0.015, 0.02][v as usize]);
                if c == '∏' {
                    paths.push(quad_curve(
                        (width * 0.04, top_y + h * 0.02),
                        (width * 0.50, top_y - h * (0.02 + hv * 0.6)),
                        (width * 0.96, top_y - h * hv * 0.4),
                        10,
                    ));
                    paths.push(quad_curve(
                        (width * 0.22, top_y + h * 0.01),
                        (width * 0.21, axis + h * 0.04),
                        (width * (0.19 - hv * 0.4), bot_y),
                        8,
                    ));
                    paths.push(quad_curve(
                        (width * 0.78, top_y),
                        (width * 0.77, axis),
                        (width * (0.79 + hv * 0.4), bot_y - h * 0.01),
                        8,
                    ));
                } else {
                    // Compact coproduct with modest balanced foot overhang (never wide Roman column slabs).
                    // Pre-compensate slight slant so the bottom bar stays visually centered under the legs.
                    let shift = self.slant * h * 0.48;
                    let xl = width * 0.21;
                    let xr = width * 0.79;
                    paths.push(quad_curve(
                        (xl - width * 0.05 + shift * 0.35, bot_y - h * 0.01),
                        (width * 0.50 + shift * 0.35, bot_y + h * (0.02 + hv * 0.5)),
                        (xr + width * 0.05 + shift * 0.35, bot_y - h * 0.015),
                        10,
                    ));
                    paths.push(quad_curve(
                        (xl + hv * width * 0.3, top_y + h * 0.01),
                        (xl + width * 0.01, axis),
                        (xl + shift * 0.35, bot_y),
                        8,
                    ));
                    paths.push(quad_curve(
                        (xr - hv * width * 0.3, top_y),
                        (xr - width * 0.01, axis + h * 0.02),
                        (xr + shift * 0.35, bot_y - h * 0.01),
                        8,
                    ));
                }
            }
            '∫' | '∬' | '∭' | '⨌' | '∮' | '∯' | '∰' => {
                let count = match c {
                    '∫' | '∮' => 1,
                    '∬' | '∯' => 2,
                    '⨌' => 4,
                    _ => 3,
                };
                let closed = matches!(c, '∮' | '∯' | '∰');
                let h = (cap_h * 1.40).max(thickness * 6.5 + 8.0);
                let y_mid = axis - cap_h * 0.06;
                let hook = h * 0.23;
                let pitch = (h * (if count == 4 { 0.24 } else { 0.27 })).max(thickness * 2.2 + 3.0);
                let stem_span = (count - 1) as f32 * pitch;
                let rx = if closed {
                    stem_span * 0.5 + (h * 0.165).max(thickness * 1.6 + 2.0)
                } else {
                    0.
                };
                let ry = (h * 0.15).max(thickness * 1.4 + 1.8);
                let half_span = rx.max(stem_span * 0.5 + hook);
                let pad = (size * 0.05).max(1.4);
                width = 2. * (half_span + pad);
                let cx = width * 0.5;
                for i in 0..count {
                    let offset = i as f32 - (count - 1) as f32 * 0.5;
                    paths.push(slanted_integral_stem(
                        cx + offset * pitch,
                        y_mid - h * 0.010 * offset,
                        h,
                    ));
                }
                if closed {
                    paths.push(freehand_loop(cx, y_mid, rx, ry, -0.09, 0.14, seed, 36));
                }
                if let Some(g) = gesture {
                    g.shift_turns(h, &mut paths);
                }
                pad_right = size * 0.05;
            }
            '∲' | '∳' => {
                // Wide tilted open-arc oval loop with generous breathing room around the
                // S-curve integral stem and asymmetric two-wing tangential directional arrow.
                let h = (cap_h * 1.40).max(thickness * 6.5 + 8.0);
                let y_mid = axis - cap_h * 0.06;
                let hook = h * 0.23;
                let rx = (h * 0.30).max(thickness * 3.3 + 4.8);
                let ry = (h * 0.18).max(thickness * 2.1 + 3.0);
                let tilt = -0.11_f32;
                let wing = (h * 0.145).max(thickness * 1.9 + 2.4);
                let half_span = (rx + wing * 0.95).max(hook + wing * 0.40);
                let pad = (size * 0.06).max(1.6);
                width = 2. * (half_span + pad);
                let cx = width * 0.5;
                paths.push(slanted_integral_stem(cx, y_mid, h));

                if c == '∲' {
                    let a_end = PI + TAU - 0.02;
                    let a_start = PI + 0.92;
                    let arc = tilted_ellipse_arc(cx, y_mid, rx, ry, tilt, a_start, a_end, 36);
                    let tip = *arc.last().unwrap();
                    paths.push(arc);
                    let (tx, ty) = tilted_ellipse_tangent(rx, ry, tilt, a_end, 1.);
                    let (nx, ny) = (-ty, tx);
                    paths.push(vec![
                        (
                            tip.0 - tx * wing * 0.96 + nx * wing * 0.72,
                            tip.1 - ty * wing * 0.96 + ny * wing * 0.72,
                        ),
                        tip,
                        (
                            tip.0 - tx * wing * 1.06 - nx * wing * 0.80,
                            tip.1 - ty * wing * 1.06 - ny * wing * 0.80,
                        ),
                    ]);
                } else {
                    let a_end = -TAU + 0.02;
                    let a_start = -0.92;
                    let arc = tilted_ellipse_arc(cx, y_mid, rx, ry, tilt, a_start, a_end, 36);
                    let tip = *arc.last().unwrap();
                    paths.push(arc);
                    let (tx, ty) = tilted_ellipse_tangent(rx, ry, tilt, a_end, -1.);
                    let (nx, ny) = (-ty, tx);
                    paths.push(vec![
                        (
                            tip.0 - tx * wing * 0.96 + nx * wing * 0.72,
                            tip.1 - ty * wing * 0.96 + ny * wing * 0.72,
                        ),
                        tip,
                        (
                            tip.0 - tx * wing * 1.06 - nx * wing * 0.80,
                            tip.1 - ty * wing * 1.06 - ny * wing * 0.80,
                        ),
                    ]);
                }
                if let Some(g) = gesture {
                    g.shift_turns(h * 0.50, &mut paths);
                }
                pad_right = size * 0.05;
            }
            'ℵ' => {
                // Authentic 3-stroke handwritten Hebrew Aleph matching MathWriting-human:
                // bold '\' main diagonal + upper-right vertical-to-curved leg meeting upper-mid spine
                // + lower-left curved-to-vertical leg dropping straight to baseline (no serif foot).
                let h = (cap_h * 0.98).max(thickness * 4.8 + 5.0);
                let w = (h * 0.84).max(thickness * 4.6 + 5.0);
                let hv = hand.map_or(0f32, |v| [-0.02, 0.022, -0.015, 0.018][v as usize]);
                // 1. Main top-left to bottom-right diagonal spine with subtle S-inflection.
                let mut spine = quad_curve(
                    (w * 0.14, -h * (0.96 - hv)),
                    (w * 0.44, -h * 0.62),
                    (w * 0.50, -h * 0.48),
                    8,
                );
                push_quad(&mut spine, (w * 0.56, -h * 0.34), (w * 0.86, -h * 0.02), 8);
                paths.push(spine);
                // 2. Upper-right vertical stroke dropping and curving cleanly into upper-mid spine.
                let mut arm = quad_curve(
                    (w * 0.82, -h * 0.96),
                    (w * 0.86, -h * 0.66),
                    (w * 0.68, -h * 0.56),
                    7,
                );
                push_quad(&mut arm, (w * 0.58, -h * 0.52), (w * 0.48, -h * 0.52), 5);
                paths.push(arm);
                // 3. Lower-left leg curving outward from lower-mid spine and dropping vertically to baseline.
                let mut leg = quad_curve(
                    (w * 0.52, -h * 0.44),
                    (w * 0.24, -h * 0.38),
                    (w * 0.18, -h * 0.16),
                    7,
                );
                push_quad(&mut leg, (w * 0.16, -h * 0.08), (w * 0.18, -h * 0.01), 6);
                paths.push(leg);
                width = w;
            }
            '∞' => {
                // Slightly asymmetric, gently tilted single-stroke figure-eight.
                let h = (x_h * 1.12).max(thickness * 4.4 + 4.0);
                width = h * 1.24;
                let hv = hand.map_or(0f32, |v| [-0.03, 0.035, -0.02, 0.025][v as usize]);
                let cx = width * (0.48 + hv * 0.2);
                let mut fig = quad_curve(
                    (cx, axis + h * 0.02),
                    (width * 0.26, axis - h * 0.38),
                    (width * 0.06, axis - h * 0.12),
                    10,
                );
                push_quad(
                    &mut fig,
                    (width * -0.02, axis + h * 0.14),
                    (width * 0.20, axis + h * 0.30),
                    10,
                );
                push_quad(&mut fig, (width * 0.38, axis + h * 0.28), (cx, axis), 9);
                push_quad(
                    &mut fig,
                    (width * 0.66, axis - h * 0.36),
                    (width * 0.90, axis - h * 0.22),
                    10,
                );
                push_quad(
                    &mut fig,
                    (width * 1.04, axis - h * 0.04),
                    (width * 0.92, axis + h * 0.22),
                    10,
                );
                push_quad(
                    &mut fig,
                    (width * 0.72, axis + h * 0.36),
                    (cx - width * 0.01, axis + h * 0.01),
                    10,
                );
                paths.push(fig);
            }
            '∀' => {
                // Human upside-down A: two quick converging strokes + slightly sloped crossbar.
                let h = (cap_h * 0.96).max(thickness * 4.8 + 5.0);
                width = h * 0.80;
                let (hv, entry, exit) = match gesture {
                    Some(g) => (
                        [-0.02, 0.025, -0.015, 0.02][g.hand as usize],
                        g.entry(),
                        g.exit(),
                    ),
                    None => (0., 0., 0.),
                };
                let apex = (width * (0.50 + hv * 0.3 + 0.03 * exit), -h * 0.02);
                paths.push(quad_curve(
                    (
                        width * (0.06 + 0.03 * entry),
                        -h * (0.96 - hv - 0.03 * entry),
                    ),
                    (width * 0.26, -h * 0.46),
                    apex,
                    8,
                ));
                paths.push(quad_curve(
                    apex,
                    (width * 0.74, -h * 0.48),
                    (
                        width * (0.94 - 0.03 * exit),
                        -h * (0.97 + hv * 0.5 - 0.03 * exit),
                    ),
                    8,
                ));
                paths.push(quad_curve(
                    (width * (0.16 + 0.04 * entry), -h * (0.62 - 0.03 * entry)),
                    (width * 0.50, -h * (0.64 - hv * 0.4)),
                    (width * (0.84 - 0.04 * exit), -h * (0.61 + 0.03 * exit)),
                    8,
                ));
            }
            '∃' | '∄' => {
                // Single-stroke backwards E + clean diagonal cancellation for ∄.
                let h = (cap_h * 0.94).max(thickness * 4.8 + 5.0);
                width = h * 0.72;
                let (hv, entry, exit) = match gesture {
                    Some(g) => (
                        [-0.02, 0.022, -0.015, 0.018][g.hand as usize],
                        g.entry(),
                        g.exit(),
                    ),
                    None => (0., 0., 0.),
                };
                let mut e = quad_curve(
                    (
                        width * (0.10 + 0.08 * entry),
                        -h * (0.94 - hv - 0.04 * entry),
                    ),
                    (width * 0.48, -h * 0.98),
                    (width * 0.84, -h * 0.92),
                    8,
                );
                push_quad(
                    &mut e,
                    (width * 0.88, -h * 0.48),
                    (width * 0.82, -h * 0.04),
                    8,
                );
                push_quad(
                    &mut e,
                    (width * 0.46, -h * 0.01),
                    (
                        width * (0.10 + 0.08 * exit),
                        -h * (0.04 + hv * 0.3 + 0.04 * exit),
                    ),
                    8,
                );
                paths.push(e);
                paths.push(quad_curve(
                    (width * (0.24 - 0.07 * entry), -h * (0.50 - 0.03 * exit)),
                    (width * 0.56, -h * 0.51),
                    (width * 0.84, -h * 0.49),
                    7,
                ));
                if c == '∄' {
                    paths.push(quad_curve(
                        (width * (0.76 + 0.05 * entry), -h * 1.06),
                        (width * 0.48, -h * 0.48),
                        (width * (0.22 - 0.05 * exit), h * 0.08),
                        8,
                    ));
                }
            }
            '⋀' | '⋁' => {
                // Large n-ary logical wedge/vee in a single brisk stroke.
                let h = (cap_h * 1.18).max(thickness * 5.6 + 6.0);
                width = h * 0.82;
                let top_y = axis - h * 0.46;
                let bot_y = axis + h * 0.46;
                let hv = hand.map_or(0f32, |v| [-0.025, 0.025, -0.015, 0.02][v as usize]);
                let (mid_y, leg_y) = if c == '⋀' {
                    (top_y, bot_y)
                } else {
                    (bot_y, top_y)
                };
                let apex = (width * (0.50 + hv * 0.3), mid_y);
                let mut stroke = quad_curve(
                    (width * 0.08, leg_y),
                    (width * 0.28, (leg_y + mid_y) * 0.5),
                    apex,
                    8,
                );
                push_quad(
                    &mut stroke,
                    (width * 0.72, (leg_y + mid_y) * 0.52),
                    (width * 0.92, leg_y + (mid_y - leg_y) * 0.03),
                    8,
                );
                paths.push(stroke);
            }
            '⦵' => {
                // IUPAC Plimsoll standard-state symbol: freehand oval + horizontal bar extending past both sides.
                let h = (x_h * 1.14)
                    .min(cap_h * 0.94)
                    .max(((thickness + 2.0) / 0.26).min(size));
                let rx = h * 0.44;
                let ry = h * 0.42;
                let ext = rx * 1.32;
                let pad = (thickness * 0.55 + 0.6).max(0.8);
                let cx = ext + pad;
                width = (ext + pad) * 2.;
                paths.push(freehand_loop(cx, axis, rx, ry, -0.07, 0.14, seed, 36));
                paths.push(quad_curve(
                    (cx - ext, axis + h * 0.01),
                    (cx, axis - h * 0.015),
                    (cx + ext, axis - h * 0.01),
                    8,
                ));
            }
            '⊕' | '⊖' | '⊗' | '⊘' | '⊙' | '⨁' | '⨂' | '⨀' => {
                let is_big = matches!(c, '⨁' | '⨂' | '⨀');
                let min_h = if is_big {
                    ((thickness + 2.8) / 0.22).min(size)
                } else {
                    ((thickness + 2.0) / 0.24).min(size)
                };
                let h = if is_big {
                    (cap_h * 1.24).max(min_h)
                } else {
                    (x_h * 1.18).min(cap_h * 0.96).max(min_h)
                };
                let rx = h * 0.47;
                let ry = h * 0.45;
                let pad = (thickness * 0.55 + 0.6).max(0.8);
                let cx = rx + pad;
                width = (rx + pad) * 2.;
                let tilt = -0.06;
                let lp = |a: f32| freehand_loop_point(cx, axis, rx, ry, tilt, seed, a);
                paths.push(freehand_loop(cx, axis, rx, ry, tilt, 0.14, seed, 36));
                match c {
                    '⊕' | '⨁' => {
                        paths.push(vec![lp(PI), (cx, axis), lp(0.)]);
                        paths.push(vec![lp(-FRAC_PI_2), (cx, axis), lp(FRAC_PI_2)]);
                    }
                    '⊖' => {
                        paths.push(vec![lp(PI), (cx, axis), lp(0.)]);
                    }
                    '⊗' | '⨂' => {
                        paths.push(vec![lp(-3. * FRAC_PI_4), (cx, axis), lp(FRAC_PI_4)]);
                        paths.push(vec![lp(3. * FRAC_PI_4), (cx, axis), lp(-FRAC_PI_4)]);
                    }
                    '⊘' => {
                        paths.push(vec![lp(3. * FRAC_PI_4), (cx, axis), lp(-FRAC_PI_4)]);
                    }
                    '⊙' | '⨀' => {
                        // Soft round-nib press dot instead of a tiny 4-vertex polygon diamond.
                        let d = (thickness * 0.26).max(0.35);
                        paths.push(vec![(cx - d, axis + d * 0.3), (cx + d, axis - d * 0.3)]);
                    }
                    _ => unreachable!(),
                }
            }
            _ => unreachable!(),
        }

        self.style_paths(size, width, axis, &mut paths, hand);
        self.draw_contact(thickness, width + pad_right, &paths, gesture)
            .map(Some)
    }
}
