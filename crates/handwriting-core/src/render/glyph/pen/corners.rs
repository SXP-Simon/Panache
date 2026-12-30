//! Handwritten corner quotes, double brackets, angle/transpose/star/QED operators,
//! asymptotic equivalence, and rotation arrows.
use super::{Glyph, MathPen, push_quad, quad_curve as pen_quad};
use crate::{Result, render::glyph::PenGesture};
use fontdue::Font;
use std::f32::consts::{PI, TAU};

fn mirror_x(paths: &mut [Vec<(f32, f32)>], width: f32) {
    for (x, _) in paths.iter_mut().flatten() {
        *x = width - *x;
    }
}

fn bowed(p0: (f32, f32), p1: (f32, f32), bend: f32) -> Vec<(f32, f32)> {
    let (dx, dy) = (p1.0 - p0.0, p1.1 - p0.1);
    let len = dx.hypot(dy).max(1.);
    let ctrl = (
        (p0.0 + p1.0) * 0.5 - dy / len * bend,
        (p0.1 + p1.1) * 0.5 + dx / len * bend,
    );
    pen_quad(p0, ctrl, p1, 8)
}

fn rotated_arrow_head(
    tip: (f32, f32),
    u_tan: (f32, f32),
    u_in: (f32, f32),
    head_len: f32,
    in_deg: f32,
    out_deg: f32,
) -> Vec<(f32, f32)> {
    let u_back = (-u_tan.0, -u_tan.1);
    let in_rad = in_deg.to_radians();
    let out_rad = out_deg.to_radians();
    let w_in = (
        tip.0 + head_len * 0.94 * (u_back.0 * in_rad.cos() + u_in.0 * in_rad.sin()),
        tip.1 + head_len * 0.94 * (u_back.1 * in_rad.cos() + u_in.1 * in_rad.sin()),
    );
    let w_out = (
        tip.0 + head_len * 1.04 * (u_back.0 * out_rad.cos() - u_in.0 * out_rad.sin()),
        tip.1 + head_len * 1.04 * (u_back.1 * out_rad.cos() - u_in.1 * out_rad.sin()),
    );
    vec![w_out, tip, w_in]
}

fn normalize_vec(v: (f32, f32)) -> (f32, f32) {
    let len = v.0.hypot(v.1).max(1e-4);
    (v.0 / len, v.1 / len)
}

fn shift_to_pad(paths: &mut [Vec<(f32, f32)>], pad: f32) -> f32 {
    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    for &(x, _) in paths.iter().flatten() {
        min_x = min_x.min(x);
        max_x = max_x.max(x);
    }
    let dx = pad - min_x;
    for (x, _) in paths.iter_mut().flatten() {
        *x += dx;
    }
    (max_x - min_x) + pad * 2.0
}

impl MathPen {
    pub(in crate::render::glyph) fn corner_symbol(
        &self,
        _font: &Font,
        c: char,
        size: f32,
        gesture: Option<PenGesture>,
    ) -> Result<Option<Glyph>> {
        if !matches!(
            c,
            '⌜' | '⌝'
                | '⌞'
                | '⌟'
                | '⟪'
                | '⟫'
                | '〚'
                | '〛'
                | '⟦'
                | '⟧'
                | '⟬'
                | '⟭'
                | '⦇'
                | '⦈'
                | '⦉'
                | '⦊'
                | '∠'
                | '∡'
                | '∢'
                | '⊺'
                | '⋆'
                | '≍'
                | '≭'
                | '↺'
                | '↻'
                | '↶'
                | '↷'
                | '□'
                | '■'
                | '◊'
                | '▹'
        ) {
            return Ok(None);
        }

        let variant = gesture.map(|g| g.hand);
        let hv = variant.map_or(0f32, |v| [-0.02, 0.025, -0.015, 0.018][v as usize]);
        let thickness = self.thickness(size);
        let baseline = self.height * size * 0.5;
        let cap_h = (self.cap * size).max(self.height * size * 1.15);
        let width: f32;
        let mut paths: Vec<Vec<(f32, f32)>> = Vec::new();
        match c {
            '⌜' | '⌝' | '⌞' | '⌟' => {
                let half_span = (self.cap * size * 0.60).max(size * 0.44);
                let arm = (half_span * 0.68).max(thickness * 2.4 + 2.0);
                let pad = (size * 0.04).max(0.8);
                let b = arm * (0.04 + hv * 0.4);
                width = arm + pad * 2.0;
                if matches!(c, '⌜' | '⌝') {
                    let mut p = bowed((pad, -half_span + arm), (pad, -half_span), -b);
                    push_quad(
                        &mut p,
                        (pad + arm * 0.5, -half_span - b),
                        (pad + arm, -half_span),
                        6,
                    );
                    paths.push(p);
                } else {
                    let mut p = bowed((pad, half_span - arm), (pad, half_span), b);
                    push_quad(
                        &mut p,
                        (pad + arm * 0.5, half_span + b),
                        (pad + arm, half_span),
                        6,
                    );
                    paths.push(p);
                }
                if matches!(c, '⌝' | '⌟') {
                    mirror_x(&mut paths, width);
                }
            }
            '⟪' | '⟫' => {
                let half_span = (self.cap * size * 0.62).max(size * 0.44);
                let pad = (size * 0.04).max(0.8);
                let chev_w = (half_span * 0.46).max(thickness * 1.6 + 1.8);
                let sep = (half_span * 0.40).max(thickness * 1.85 + 2.4);
                width = pad * 2.0 + sep + chev_w;
                let mut outer = bowed((pad + chev_w, -half_span), (pad, 0.), -chev_w * 0.06);
                outer.extend(
                    bowed((pad, 0.), (pad + chev_w, half_span), -chev_w * 0.06)
                        .into_iter()
                        .skip(1),
                );
                let dy = half_span * 0.03;
                let mut inner = bowed(
                    (pad + sep + chev_w, -half_span + dy),
                    (pad + sep, dy * 0.3),
                    -chev_w * 0.04,
                );
                inner.extend(
                    bowed(
                        (pad + sep, dy * 0.3),
                        (pad + sep + chev_w, half_span - dy * 0.5),
                        -chev_w * 0.05,
                    )
                    .into_iter()
                    .skip(1),
                );
                paths.push(outer);
                paths.push(inner);
                if c == '⟫' {
                    mirror_x(&mut paths, width);
                }
            }
            '〚' | '〛' | '⟦' | '⟧' => {
                let half_span = (self.cap * size * 0.62).max(size * 0.44);
                let pad = (size * 0.04).max(0.8);
                let stem_gap = (half_span * 0.34).max(thickness * 1.75 + 2.2);
                let serif_ext = (half_span * 0.28).max(thickness * 1.3 + 1.6);
                let x0 = pad;
                let x1 = x0 + stem_gap;
                let x2 = x1 + serif_ext;
                let b = half_span * 0.03;
                width = x2 + pad;
                let mut outer = bowed((x2, -half_span), (x0, -half_span), -b * 0.6);
                outer.extend(
                    bowed((x0, -half_span), (x0, half_span), -b)
                        .into_iter()
                        .skip(1),
                );
                outer.extend(
                    bowed((x0, half_span), (x2, half_span), b * 0.6)
                        .into_iter()
                        .skip(1),
                );
                paths.push(outer);
                paths.push(bowed(
                    (x1, -half_span * 0.97),
                    (x1 + b * 0.3, half_span * 0.98),
                    b * 0.8,
                ));
                if matches!(c, '〛' | '⟧') {
                    mirror_x(&mut paths, width);
                }
            }
            '⟬' | '⟭' => {
                let half_span = (self.cap * size * 0.62).max(size * 0.44);
                let pad = (size * 0.04).max(0.8);
                let beak_w = (half_span * 0.30).max(thickness * 1.4 + 1.6);
                let stem_gap = (half_span * 0.32).max(thickness * 1.7 + 2.0);
                let y_knee = half_span * 0.56;
                let x0 = pad;
                let x1 = x0 + beak_w;
                let x2 = x1 + stem_gap;
                let b = half_span * 0.03;
                width = x2 + pad;
                let mut outer = bowed((x2, -half_span), (x0, -y_knee), -b * 0.8);
                outer.extend(
                    bowed((x0, -y_knee), (x0, y_knee), -b * 1.1)
                        .into_iter()
                        .skip(1),
                );
                outer.extend(
                    bowed((x0, y_knee), (x2, half_span), -b * 0.8)
                        .into_iter()
                        .skip(1),
                );
                paths.push(outer);
                paths.push(bowed(
                    (x1 + b * 0.2, -half_span * 0.82),
                    (x1 - b * 0.2, half_span * 0.84),
                    b * 0.9,
                ));
                if c == '⟭' {
                    mirror_x(&mut paths, width);
                }
            }
            '⦇' | '⦈' => {
                let half_span = (self.cap * size * 0.62).max(size * 0.44);
                let pad = (size * 0.04).max(0.8);
                let bow_w = (half_span * 0.56).max(thickness * 2.4 + 2.8);
                let x0 = pad;
                let x1 = x0 + bow_w;
                let b = half_span * 0.032;
                width = x1 + pad;
                let mut outer = pen_quad(
                    (x1, -half_span),
                    (x0 - bow_w * 0.08, -half_span * 0.14),
                    (x0, half_span * 0.02),
                    8,
                );
                push_quad(
                    &mut outer,
                    (x0 + bow_w * 0.04, half_span * 0.54),
                    (x1 - b * 0.25, half_span),
                    8,
                );
                paths.push(outer);
                paths.push(bowed(
                    (x1, -half_span * 0.97),
                    (x1 - b * 0.25, half_span * 0.98),
                    -b * 0.75,
                ));
                if c == '⦈' {
                    mirror_x(&mut paths, width);
                }
            }
            '⦉' | '⦊' => {
                let half_span = (self.cap * size * 0.62).max(size * 0.44);
                let pad = (size * 0.04).max(0.8);
                let chev_w = (half_span * 0.58).max(thickness * 2.4 + 2.8);
                let x0 = pad;
                let x1 = x0 + chev_w;
                let b = half_span * 0.03;
                width = x1 + pad;
                let mut outer = bowed((x1, -half_span), (x0, half_span * 0.01), -b);
                outer.extend(
                    bowed((x0, half_span * 0.01), (x1 - b * 0.25, half_span), -b * 0.9)
                        .into_iter()
                        .skip(1),
                );
                paths.push(outer);
                paths.push(bowed(
                    (x1, -half_span * 0.97),
                    (x1 - b * 0.25, half_span * 0.98),
                    -b * 0.75,
                ));
                if c == '⦊' {
                    mirror_x(&mut paths, width);
                }
            }
            '∠' => {
                let sym_h =
                    ((self.height * 1.18).min(self.cap * 0.96) * size).max(thickness * 4.2 + 4.5);
                width = (sym_h * 1.02).max(thickness * 4.2 + 4.5);
                let x_v = width * 0.12;
                let y_bot = baseline - thickness * 0.4;
                let y_top = y_bot - sym_h * 0.88;
                let mut stroke = bowed((width * 0.82, y_top), (x_v, y_bot), -sym_h * 0.03);
                stroke.extend(
                    bowed(
                        (x_v, y_bot),
                        (width * 0.92, y_bot - sym_h * hv * 0.5),
                        sym_h * 0.025,
                    )
                    .into_iter()
                    .skip(1),
                );
                paths.push(stroke);
            }
            '∡' => {
                let sym_h =
                    ((self.height * 1.18).min(self.cap * 0.96) * size).max(thickness * 4.2 + 4.5);
                width = (sym_h * 1.02).max(thickness * 4.2 + 4.5);
                let x_v = width * 0.12;
                let y_bot = baseline - thickness * 0.4;
                let y_top = y_bot - sym_h * 0.88;
                let mut stroke = bowed((width * 0.78, y_top), (x_v, y_bot), -sym_h * 0.025);
                stroke.extend(
                    bowed((x_v, y_bot), (width * 0.90, y_bot), sym_h * 0.02)
                        .into_iter()
                        .skip(1),
                );
                paths.push(stroke);
                let theta_ray = (y_bot - y_top).atan2(width * 0.66);
                let theta_end = theta_ray + 0.10;
                let r = width * 0.46;
                let steps = 12usize;
                paths.push(
                    (0..=steps)
                        .map(|i| {
                            let u = i as f32 / steps as f32;
                            let t = theta_end * u;
                            let rr = r * (1. + 0.05 * (u - 0.5));
                            (x_v + rr * t.cos(), y_bot - rr * t.sin())
                        })
                        .collect(),
                );
            }
            '∢' => {
                let sym_h =
                    ((self.height * 1.18).min(self.cap * 0.96) * size).max(thickness * 4.2 + 4.5);
                width = (sym_h * 1.02).max(thickness * 4.2 + 4.5);
                let x_v = width * 0.12;
                let mut stroke = bowed((width * 0.88, -sym_h * 0.46), (x_v, 0.), -sym_h * 0.025);
                stroke.extend(
                    bowed((x_v, 0.), (width * 0.88, sym_h * 0.46), sym_h * 0.02)
                        .into_iter()
                        .skip(1),
                );
                paths.push(stroke);
                let theta = (sym_h * 0.46).atan2(width * 0.76) + 0.12;
                let r = width * 0.50;
                let steps = 12usize;
                paths.push(
                    (0..=steps)
                        .map(|i| {
                            let u = i as f32 / steps as f32;
                            let t = -theta + (2. * theta) * u;
                            let rr = r * (1. + 0.04 * (u - 0.5));
                            (x_v + rr * t.cos(), rr * t.sin())
                        })
                        .collect(),
                );
            }
            '⊺' => {
                let sym_h =
                    ((self.height * 1.05).min(self.cap * 0.86) * size).max(thickness * 3.2 + 3.0);
                width = (sym_h * 0.82).max(thickness * 3.2 + 3.0);
                paths.push(bowed(
                    (width * 0.12, -sym_h * 0.46),
                    (width * 0.88, -sym_h * (0.46 + hv * 0.3)),
                    -sym_h * 0.03,
                ));
                paths.push(bowed(
                    (width * 0.50, -sym_h * 0.46),
                    (width * (0.50 - hv * 0.4), sym_h * 0.48),
                    sym_h * 0.03,
                ));
            }
            '⋆' => {
                // Authentic continuous single-stroke human 5-point star (1 -> 3 -> 5 -> 2 -> 4 -> 1).
                let r = (self.height * size * 0.52).max(thickness * 2.1 + 2.4);
                let pad = (size * 0.05).max(0.8);
                let cx = pad + r;
                width = (pad + r) * 2.0;
                let star_pt = |k: usize| {
                    let a = -std::f32::consts::FRAC_PI_2 + (k * 2 % 5) as f32 * (TAU / 5.);
                    let jitter = if k.is_multiple_of(2) { 1.0 } else { 0.96 };
                    (cx + r * jitter * a.cos(), r * jitter * a.sin())
                };
                let mut path = Vec::new();
                for k in 0..5 {
                    let seg = bowed(star_pt(k), star_pt(k + 1), r * 0.03 * hv.signum().max(0.5));
                    if k == 0 {
                        path.extend(seg);
                    } else {
                        path.extend(seg.into_iter().skip(1));
                    }
                }
                paths.push(path);
            }
            '≍' | '≭' => {
                let height = (self.height * size * 1.06).max(thickness * 3.8 + 4.0);
                width = (size * (self.height + 0.18) * 0.84).max(height * 0.92);
                let inner_half = (height * 0.14).max(thickness * 0.65 + 1.2);
                let bow = (height * 0.28).max(thickness * 0.9 + 1.6);
                let y_end = inner_half + bow;
                let y_ctrl = inner_half - bow;
                paths.push(pen_quad(
                    (width * 0.10, -y_end),
                    (width * 0.50, -y_ctrl),
                    (width * 0.92, -y_end + height * hv * 0.4),
                    14,
                ));
                paths.push(pen_quad(
                    (width * 0.12, y_end),
                    (width * 0.48, y_ctrl),
                    (width * 0.90, y_end - height * hv * 0.3),
                    14,
                ));
                if c == '≭' {
                    paths.push(bowed(
                        (width * 0.28, y_end + height * 0.14),
                        (width * 0.72, -y_end - height * 0.14),
                        -height * 0.03,
                    ));
                }
            }
            '↺' | '↻' => {
                let r = (cap_h * 0.48)
                    .max(self.height * size * 0.58)
                    .max(thickness * 2.9 + 3.4);
                let head_len = (r * 0.48).max(thickness * 1.7 + 1.5).min(r * 0.62);
                let pad = (size * 0.05).max(1.0);
                let cy = baseline - r - thickness * 0.75;
                let a_start = 0.72 * PI;
                let a_end = -0.86 * PI;
                let steps = 28usize;
                paths.push(
                    (0..=steps)
                        .map(|i| {
                            let u = i as f32 / steps as f32;
                            let a = a_start + (a_end - a_start) * u;
                            // Subtle spiral radius taper avoids a compass-drawn circle.
                            let rr = r * (1.03 - 0.08 * u);
                            (rr * a.cos(), cy + rr * 0.95 * a.sin())
                        })
                        .collect(),
                );
                let tip = (r * 0.95 * a_end.cos(), cy + r * 0.90 * a_end.sin());
                let u_tan = (a_end.sin(), -a_end.cos());
                let u_in = (-a_end.cos(), -a_end.sin());
                paths.push(rotated_arrow_head(tip, u_tan, u_in, head_len, 46., 32.));
                width = shift_to_pad(&mut paths, pad);
                if c == '↻' {
                    mirror_x(&mut paths, width);
                }
            }
            '↶' | '↷' => {
                let rx = (cap_h * 0.56).max(thickness * 3.0 + 3.4);
                let ry = (cap_h * 0.74)
                    .max(self.height * size * 0.86)
                    .max(thickness * 3.4 + 4.0);
                let head_len = (ry * 0.40).max(thickness * 1.8 + 1.6).min(ry * 0.56);
                let pad = (size * 0.05).max(1.0);
                let a_start = 0.04 * PI;
                let a_end = -1.02 * PI;
                let cy = baseline - ry * a_start.sin() - thickness * 0.75;
                let steps = 20usize;
                paths.push(
                    (0..=steps)
                        .map(|i| {
                            let u = i as f32 / steps as f32;
                            let a = a_start + (a_end - a_start) * u;
                            let scale = 1.02 - 0.05 * u;
                            (rx * scale * a.cos(), cy + ry * scale * a.sin())
                        })
                        .collect(),
                );
                let tip = (rx * 0.97 * a_end.cos(), cy + ry * 0.97 * a_end.sin());
                let u_tan = normalize_vec((rx * a_end.sin(), -ry * a_end.cos()));
                let u_in = normalize_vec((-a_end.cos(), -a_end.sin()));
                paths.push(rotated_arrow_head(tip, u_tan, u_in, head_len, 46., 36.));
                width = shift_to_pad(&mut paths, pad);
                if c == '↷' {
                    mirror_x(&mut paths, width);
                }
            }
            '□' | '■' => {
                // Hand-sketched QED box: two quick L / ┐ strokes with gentle bow and slight corner overlap.
                let side = (self.height * size * 0.98).max(thickness * 3.8 + 4.0);
                let pad = (size * 0.06).max(1.0);
                let x0 = pad;
                let x1 = pad + side;
                let top = baseline - side;
                let bot = baseline;
                let b = side * 0.032;
                let tl = (x0 + side * hv * 0.3, top);
                let bl = (x0, bot + side * 0.02);
                let br = (x1, bot - side * hv * 0.2);
                let tr = (x1 + side * 0.02, top + side * 0.02);
                let mut left_bot = bowed(tl, bl, -b);
                left_bot.extend(bowed(bl, br, b * 0.9).into_iter().skip(1));
                let mut top_right = bowed(tl, tr, -b * 0.8);
                top_right.extend(bowed(tr, br, b * 0.9).into_iter().skip(1));
                paths.push(left_bot);
                paths.push(top_right);
                if c == '■' {
                    // Brisk diagonal zig-zag pen hatch fill rather than a laser-solid rectangle.
                    let n = 4usize;
                    for i in 1..=n {
                        let t = i as f32 / (n + 1) as f32;
                        paths.push(bowed(
                            (x0 + side * 0.06, top + side * t),
                            (x0 + side * t, top + side * 0.06),
                            b * 0.5,
                        ));
                        paths.push(bowed(
                            (x0 + side * t, bot - side * 0.06),
                            (x1 - side * 0.06, top + side * t),
                            -b * 0.5,
                        ));
                    }
                    paths.push(bowed(
                        (x0 + side * 0.08, bot - side * 0.08),
                        (x1 - side * 0.08, top + side * 0.08),
                        b * 0.4,
                    ));
                }
                width = side + pad * 2.0;
            }
            '◊' => {
                let h = (self.height * size * 1.12).max(thickness * 4.2 + 4.5);
                let w = h * 0.72;
                let cx = w * 0.5;
                let b = h * 0.025;
                paths.push(bowed((cx, -h * 0.5), (w * 0.92, 0.), -b));
                paths.push(bowed((w * 0.92, 0.), (cx, h * 0.48), b));
                paths.push(bowed((cx, h * 0.48), (w * 0.08, 0.02 * h), -b));
                paths.push(bowed((w * 0.08, 0.02 * h), (cx, -h * 0.5), b));
                width = w;
            }
            '▹' => {
                let h = (self.height * size * 0.90).max(thickness * 3.4 + 3.5);
                let w = h * 0.88;
                let b = h * 0.03;
                let mut stroke = bowed((w * 0.16, -h * 0.44), (w * 0.88, 0.), -b);
                stroke.extend(
                    bowed((w * 0.88, 0.), (w * 0.16, h * 0.44), b)
                        .into_iter()
                        .skip(1),
                );
                paths.push(stroke);
                paths.push(bowed((w * 0.16, -h * 0.44), (w * 0.16, h * 0.44), -b));
                width = w;
            }
            _ => unreachable!(),
        }

        let axis = self.axis * size;
        for (_, y) in paths.iter_mut().flatten() {
            *y += axis;
        }
        self.style_paths(size, width, axis, &mut paths, variant);
        let advance = width + size * 0.08;
        self.draw_contact(thickness, advance, &paths, gesture)
            .map(Some)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        MathWritingStyle, Parameters,
        render::glyph::{Glyphs, tests::book},
    };
    use std::collections::HashSet;

    const ALL: [char; 18] = [
        '⌜', '⌝', '⌞', '⌟', '⟪', '⟫', '〚', '〛', '∡', '∢', '⊺', '⋆', '≍', '≭', '↺', '↻', '↶', '↷',
    ];

    fn ink_pixels(g: &Glyph) -> usize {
        g.mask.pixels().filter(|p| p[0] > 100).count()
    }

    fn horizontal_segments(g: &Glyph, y: u32) -> usize {
        let mut count = 0;
        let mut inside = false;
        for x in 0..g.mask.width() {
            let on = g.mask[(x, y)][0] >= 64;
            if on && !inside {
                count += 1;
            }
            inside = on;
        }
        count
    }

    fn vertical_segments(g: &Glyph, x: u32) -> usize {
        let mut count = 0;
        let mut inside = false;
        for y in 0..g.mask.height() {
            let on = g.mask[(x, y)][0] >= 64;
            if on && !inside {
                count += 1;
            }
            inside = on;
        }
        count
    }

    fn centroid_x_norm(g: &Glyph) -> f32 {
        let mut sum = 0f32;
        let mut wt = 0f32;
        for (x, _, p) in g.mask.enumerate_pixels() {
            let v = f32::from(p[0]);
            sum += x as f32 * v;
            wt += v;
        }
        sum / (wt.max(1.) * g.mask.width().max(1) as f32)
    }

    #[test]
    fn preserves_native_neat_glyphs_and_draws_missing_and_loose() {
        let youzai = book("悠哉手写体");
        let wenkai = book("霞鹜文楷");
        let yunyan = book("云烟体");
        let liguofu = book("李国夫手写体");
        let manhei = book("霞鹜漫黑");
        let pen_y = MathPen::sample(youzai.primary());
        let pen_w = MathPen::sample(wenkai.primary());
        let pen_c = MathPen::sample(yunyan.primary());
        let pen_l = MathPen::sample(liguofu.primary());
        let pen_m = MathPen::sample(manhei.primary());

        for c in ALL {
            assert!(
                pen_y
                    .corner_symbol(youzai.primary(), c, 36., None)
                    .unwrap()
                    .is_some_and(|g| g.ink),
                "悠哉手写体 neat {c}"
            );
            assert!(
                pen_w
                    .corner_symbol(wenkai.primary(), c, 36., None)
                    .unwrap()
                    .is_some_and(|g| g.ink),
                "霞鹜文楷 neat {c}"
            );
            for (name, b, pen) in [
                ("云烟体", &yunyan, &pen_c),
                ("李国夫手写体", &liguofu, &pen_l),
                ("霞鹜漫黑", &manhei, &pen_m),
            ] {
                let g = pen
                    .corner_symbol(b.primary(), c, 36., None)
                    .unwrap()
                    .unwrap();
                assert!(ink_pixels(&g) > 10, "{name} neat {c} empty");
            }
            let loose0 = pen_y
                .corner_symbol(
                    youzai.primary(),
                    c,
                    36.,
                    Some(PenGesture {
                        hand: 0,
                        ..Default::default()
                    }),
                )
                .unwrap()
                .unwrap();
            assert!(ink_pixels(&loose0) > 10, "悠哉手写体 loose {c} empty");
            let mut masks = HashSet::new();
            for hand in 0..4u8 {
                let g = pen_l
                    .corner_symbol(
                        liguofu.primary(),
                        c,
                        36.,
                        Some(PenGesture {
                            hand,
                            ..Default::default()
                        }),
                    )
                    .unwrap()
                    .unwrap();
                assert!(ink_pixels(&g) > 10);
                masks.insert(g.mask.into_raw());
            }
            assert!(masks.len() >= 2, "loose hands should vary for {c}");
        }

        let mut dyn_pen = MathPen::sample(liguofu.primary());
        dyn_pen.dynamics = true;
        for c in ['⌜', '⟪', '〚', '∡', '≍', '↺', '↶'] {
            let g = dyn_pen
                .corner_symbol(liguofu.primary(), c, 36., None)
                .unwrap()
                .unwrap();
            assert!(ink_pixels(&g) > 10, "dynamics {c}");
        }
    }

    #[test]
    fn preserves_geometry_separation_mirroring_and_open_centers() {
        let yunyan = book("云烟体");
        let liguofu = book("李国夫手写体");
        let manhei = book("霞鹜漫黑");
        let pen_y = MathPen::sample(yunyan.primary());
        let pen_l = MathPen::sample(liguofu.primary());
        let pen_m = MathPen::sample(manhei.primary());

        for (name, b, pen) in [
            ("云烟体", &yunyan, &pen_y),
            ("李国夫手写体", &liguofu, &pen_l),
            ("霞鹜漫黑", &manhei, &pen_m),
        ] {
            for size in [16., 24., 48.] {
                for c in ALL {
                    let g = pen
                        .corner_symbol(b.primary(), c, size, None)
                        .unwrap()
                        .unwrap();
                    assert!(
                        g.advance >= g.right() as f32,
                        "{name} {c} {size}px: advance {} < right {}",
                        g.advance,
                        g.right()
                    );
                }
                for c in ['⟪', '⟫', '〚', '〛'] {
                    let g = pen
                        .corner_symbol(b.primary(), c, size, None)
                        .unwrap()
                        .unwrap();
                    assert_eq!(
                        horizontal_segments(&g, g.mask.height() / 2),
                        2,
                        "{name} {c} {size}px should have 2 horizontal strokes at midline"
                    );
                }
                for c in ['↺', '↻'] {
                    let g = pen
                        .corner_symbol(b.primary(), c, size, None)
                        .unwrap()
                        .unwrap();
                    let cx = g.mask.width() / 2;
                    let cy = g.mask.height() / 2;
                    assert!(
                        g.mask[(cx, cy)][0] < 32,
                        "{name} {c} {size}px center should remain open"
                    );
                    assert_eq!(
                        vertical_segments(&g, cx),
                        2,
                        "{name} {c} {size}px should cross top and bottom arc"
                    );
                }
                let h_loop = pen
                    .corner_symbol(b.primary(), '↺', size, None)
                    .unwrap()
                    .unwrap()
                    .mask
                    .height();
                let h_arch = pen
                    .corner_symbol(b.primary(), '↶', size, None)
                    .unwrap()
                    .unwrap()
                    .mask
                    .height();
                assert!(
                    h_arch * 100 >= h_loop * 65,
                    "{name} {size}px: ↶ height {h_arch} too small vs ↺ {h_loop}"
                );
            }
        }

        let size = 48.;
        let mut distinct = HashSet::new();
        for c in ALL {
            let g = pen_l
                .corner_symbol(liguofu.primary(), c, size, None)
                .unwrap()
                .unwrap();
            distinct.insert(g.mask.into_raw());
        }
        assert_eq!(distinct.len(), ALL.len(), "all 18 glyphs must be distinct");

        let g = |c: char| {
            pen_l
                .corner_symbol(liguofu.primary(), c, size, None)
                .unwrap()
                .unwrap()
        };
        assert!(g('⌜').top < g('⌞').top, "⌜ should sit above ⌞");
        assert!(g('⌝').top < g('⌟').top, "⌝ should sit above ⌟");
        assert!(centroid_x_norm(&g('⌜')) < centroid_x_norm(&g('⌝')));
        assert!(centroid_x_norm(&g('⌞')) < centroid_x_norm(&g('⌟')));
        assert!(centroid_x_norm(&g('↺')) > centroid_x_norm(&g('↻')));
        assert!(centroid_x_norm(&g('↶')) < centroid_x_norm(&g('↷')));
        assert_eq!(
            vertical_segments(&g('≍'), g('≍').mask.width() / 2),
            2,
            "≍ midline column should have 2 separate arcs"
        );
        for c in ['↶', '↷'] {
            let arch = g(c);
            assert_eq!(
                vertical_segments(&arch, arch.mask.width() / 2),
                1,
                "{c} midline column should cross single top arch"
            );
        }
        assert!(
            ink_pixels(&g('≭')) > ink_pixels(&g('≍')),
            "≭ must have more ink than ≍ due to negation slash"
        );
    }

    #[test]
    fn glyphs_dispatch_and_character_gesture_gate_written_fine30() {
        let b = book("云烟体");
        let p = Parameters {
            math_writing_style: MathWritingStyle::Loose,
            seed: 19,
            ..Parameters::default()
        };
        let mut enabled = Glyphs::with_parameters(&b, &p).unwrap();
        let mut disabled = Glyphs::with_parameters(&b, &p).unwrap();
        disabled.written_fine30 = false;

        for c in ['⌜', '⌝', '⌞', '⌟', '⟪', '⟫', '〚', '〛'] {
            let before = disabled.symbol_index;
            assert!(
                disabled.character_gesture(c).is_none(),
                "written_fine30=false must not assign gesture to {c}"
            );
            assert_eq!(
                disabled.symbol_index, before,
                "written_fine30=false must not advance symbol_index for {c}"
            );
            assert!(
                enabled.character_gesture(c).is_some(),
                "written_fine30=true should assign gesture to {c}"
            );
        }

        disabled.written_fine30 = false;
        enabled.written_fine30 = true;
        let neat = Parameters::default();
        let mut neat_off = Glyphs::with_parameters(&b, &neat).unwrap();
        neat_off.written_fine30 = false;
        let mut neat_on = Glyphs::with_parameters(&b, &neat).unwrap();
        let corner_off = neat_off.draw_character('⌜', 36., false, None, 0).unwrap();
        let corner_on = neat_on.draw_character('⌜', 36., false, None, 0).unwrap();
        assert!(!corner_off.ink, "云烟体 lacks native ⌜ when flag is false");
        assert!(
            corner_on.ink,
            "云烟体 draws handwritten ⌜ when flag is true"
        );
    }

    #[test]
    fn extended_double_delimiters_are_mirrored_distinct_and_readable() {
        let yunyan = book("云烟体");
        let pen = MathPen::sample(yunyan.primary());
        let extended = ['⟦', '⟧', '⟬', '⟭', '⦇', '⦈', '⦉', '⦊'];
        for size in [18., 36., 72.] {
            let mut distinct = HashSet::new();
            for c in extended {
                let g = pen
                    .corner_symbol(yunyan.primary(), c, size, None)
                    .unwrap()
                    .unwrap();
                assert!(ink_pixels(&g) > 10, "{c} {size}px must render ink");
                distinct.insert(g.mask.into_raw());
            }
            assert_eq!(distinct.len(), extended.len(), "{size}px distinct");
            for (l, r, left_heavy) in [
                ('⟦', '⟧', true),
                ('⟬', '⟭', true),
                ('⦇', '⦈', false),
                ('⦉', '⦊', false),
            ] {
                let gl = pen
                    .corner_symbol(yunyan.primary(), l, size, None)
                    .unwrap()
                    .unwrap();
                let gr = pen
                    .corner_symbol(yunyan.primary(), r, size, None)
                    .unwrap()
                    .unwrap();
                if left_heavy {
                    assert!(
                        centroid_x_norm(&gl) < centroid_x_norm(&gr),
                        "{size}px {l} vs {r} centroid"
                    );
                } else {
                    assert!(
                        centroid_x_norm(&gl) > centroid_x_norm(&gr),
                        "{size}px {l} vs {r} centroid"
                    );
                }
            }
            if size >= 36. {
                for c in ['⦇', '⦈', '⦉', '⦊'] {
                    let g = pen
                        .corner_symbol(yunyan.primary(), c, size, None)
                        .unwrap()
                        .unwrap();
                    let mid_y = g.mask.height() / 2;
                    let mid_x = g.mask.width() / 2;
                    assert_eq!(
                        horizontal_segments(&g, mid_y),
                        2,
                        "{size}px {c} should have outer wall + mouth chord at midline"
                    );
                    assert!(
                        g.mask[(mid_x, mid_y)][0] < 64,
                        "{size}px {c} interior cavity must remain open"
                    );
                }
            }
        }
        let p = Parameters {
            math_writing_style: MathWritingStyle::Loose,
            seed: 23,
            ..Parameters::default()
        };
        let mut enabled = Glyphs::with_parameters(&yunyan, &p).unwrap();
        let mut disabled = Glyphs::with_parameters(&yunyan, &p).unwrap();
        disabled.written_fine30 = false;
        for c in extended {
            assert!(disabled.character_gesture(c).is_none(), "off {c}");
            assert!(enabled.character_gesture(c).is_some(), "on {c}");
        }
        // Non-Fine30 TTF lacking `∣` (U+2223) must not invoke bare_delimiter.
        let mut neat_off = Glyphs::with_parameters(&yunyan, &Parameters::default()).unwrap();
        neat_off.written_fine30 = false;
        assert!(!crate::fonts::visible_glyph(yunyan.primary(), '∣'));
        let bar_off = neat_off.draw_character('∣', 36., false, None, 0).unwrap();
        assert!(
            !bar_off.ink,
            "non-Fine30 TTF missing U+2223 must stay unchanged"
        );
    }
}
