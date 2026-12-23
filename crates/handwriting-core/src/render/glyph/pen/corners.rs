//! Handwritten corner quotes, double brackets, angle/transpose/star operators,
//! asymptotic equivalence, and rotation arrows.
use super::{Glyph, MathPen, is_li_guofu};
use crate::{Result, fonts::visible_glyph};
use fontdue::Font;
use std::f32::consts::{PI, TAU};

fn mirror_x(paths: &mut [Vec<(f32, f32)>], width: f32) {
    for (x, _) in paths.iter_mut().flatten() {
        *x = width - *x;
    }
}

fn quad_curve(p0: (f32, f32), p1: (f32, f32), p2: (f32, f32), steps: usize) -> Vec<(f32, f32)> {
    (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let u = 1. - t;
            (
                u * u * p0.0 + 2. * u * t * p1.0 + t * t * p2.0,
                u * u * p0.1 + 2. * u * t * p1.1 + t * t * p2.1,
            )
        })
        .collect()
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
        tip.0 + head_len * (u_back.0 * in_rad.cos() + u_in.0 * in_rad.sin()),
        tip.1 + head_len * (u_back.1 * in_rad.cos() + u_in.1 * in_rad.sin()),
    );
    let w_out = (
        tip.0 + head_len * (u_back.0 * out_rad.cos() - u_in.0 * out_rad.sin()),
        tip.1 + head_len * (u_back.1 * out_rad.cos() - u_in.1 * out_rad.sin()),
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
        font: &Font,
        c: char,
        size: f32,
        variant: Option<u8>,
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
        ) {
            return Ok(None);
        }
        if variant.is_none() && !is_li_guofu(font) && visible_glyph(font, c) {
            return Ok(None);
        }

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
                width = arm + pad * 2.0;
                if matches!(c, '⌜' | '⌝') {
                    paths.push(vec![
                        (pad, -half_span + arm),
                        (pad, -half_span),
                        (pad + arm, -half_span),
                    ]);
                } else {
                    paths.push(vec![
                        (pad, half_span - arm),
                        (pad, half_span),
                        (pad + arm, half_span),
                    ]);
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
                paths.push(vec![
                    (pad + chev_w, -half_span),
                    (pad, 0.),
                    (pad + chev_w, half_span),
                ]);
                paths.push(vec![
                    (pad + sep + chev_w, -half_span),
                    (pad + sep, 0.),
                    (pad + sep + chev_w, half_span),
                ]);
                if c == '⟫' {
                    mirror_x(&mut paths, width);
                }
            }
            '〚' | '〛' => {
                let half_span = (self.cap * size * 0.62).max(size * 0.44);
                let pad = (size * 0.04).max(0.8);
                let stem_gap = (half_span * 0.34).max(thickness * 1.75 + 2.2);
                let serif_ext = (half_span * 0.28).max(thickness * 1.3 + 1.6);
                let x0 = pad;
                let x1 = x0 + stem_gap;
                let x2 = x1 + serif_ext;
                width = x2 + pad;
                paths.push(vec![
                    (x2, -half_span),
                    (x0, -half_span),
                    (x0, half_span),
                    (x2, half_span),
                ]);
                paths.push(vec![(x1, -half_span), (x1, half_span)]);
                if c == '〛' {
                    mirror_x(&mut paths, width);
                }
            }
            '∡' => {
                let sym_h =
                    ((self.height * 1.18).min(self.cap * 0.96) * size).max(thickness * 4.2 + 4.5);
                width = (sym_h * 1.02).max(thickness * 4.2 + 4.5);
                let x_v = width * 0.12;
                let y_bot = baseline - thickness * 0.4;
                let y_top = y_bot - sym_h * 0.88;
                paths.push(vec![
                    (width * 0.78, y_top),
                    (x_v, y_bot),
                    (width * 0.90, y_bot),
                ]);
                let theta_ray = (y_bot - y_top).atan2(width * 0.66);
                let theta_end = theta_ray + 0.10;
                let r = width * 0.46;
                let steps = 12usize;
                paths.push(
                    (0..=steps)
                        .map(|i| {
                            let t = theta_end * (i as f32 / steps as f32);
                            (x_v + r * t.cos(), y_bot - r * t.sin())
                        })
                        .collect(),
                );
            }
            '∢' => {
                let sym_h =
                    ((self.height * 1.18).min(self.cap * 0.96) * size).max(thickness * 4.2 + 4.5);
                width = (sym_h * 1.02).max(thickness * 4.2 + 4.5);
                let x_v = width * 0.12;
                paths.push(vec![
                    (width * 0.88, -sym_h * 0.46),
                    (x_v, 0.),
                    (width * 0.88, sym_h * 0.46),
                ]);
                let theta = (sym_h * 0.46).atan2(width * 0.76) + 0.12;
                let r = width * 0.50;
                let steps = 12usize;
                paths.push(
                    (0..=steps)
                        .map(|i| {
                            let t = -theta + (2. * theta) * (i as f32 / steps as f32);
                            (x_v + r * t.cos(), r * t.sin())
                        })
                        .collect(),
                );
            }
            '⊺' => {
                let sym_h =
                    ((self.height * 1.05).min(self.cap * 0.86) * size).max(thickness * 3.2 + 3.0);
                width = (sym_h * 0.82).max(thickness * 3.2 + 3.0);
                paths.push(vec![
                    (width * 0.12, -sym_h * 0.46),
                    (width * 0.88, -sym_h * 0.46),
                ]);
                paths.push(vec![
                    (width * 0.50, -sym_h * 0.46),
                    (width * 0.50, sym_h * 0.48),
                ]);
            }
            '⋆' => {
                let r = (self.height * size * 0.48).max(thickness * 1.9 + 2.0);
                let pad = (size * 0.05).max(0.8);
                let cx = pad + r;
                width = (pad + r) * 2.0;
                for k in 0..5 {
                    let a = -std::f32::consts::FRAC_PI_2 + k as f32 * (TAU / 5.);
                    paths.push(vec![(cx, 0.), (cx + r * a.cos(), r * a.sin())]);
                }
            }
            '≍' | '≭' => {
                let height = (self.height * size * 1.06).max(thickness * 3.8 + 4.0);
                width = (size * (self.height + 0.18) * 0.84).max(height * 0.92);
                let inner_half = (height * 0.14).max(thickness * 0.65 + 1.2);
                let bow = (height * 0.28).max(thickness * 0.9 + 1.6);
                let y_end = inner_half + bow;
                let y_ctrl = inner_half - bow;
                paths.push(quad_curve(
                    (width * 0.10, -y_end),
                    (width * 0.50, -y_ctrl),
                    (width * 0.90, -y_end),
                    14,
                ));
                paths.push(quad_curve(
                    (width * 0.10, y_end),
                    (width * 0.50, y_ctrl),
                    (width * 0.90, y_end),
                    14,
                ));
                if c == '≭' {
                    paths.push(vec![
                        (width * 0.28, y_end + height * 0.14),
                        (width * 0.72, -y_end - height * 0.14),
                    ]);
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
                            let a = a_start + (a_end - a_start) * (i as f32 / steps as f32);
                            (r * a.cos(), cy + r * a.sin())
                        })
                        .collect(),
                );
                let tip = (r * a_end.cos(), cy + r * a_end.sin());
                let u_tan = (a_end.sin(), -a_end.cos());
                let u_in = (-a_end.cos(), -a_end.sin());
                paths.push(rotated_arrow_head(tip, u_tan, u_in, head_len, 48., 34.));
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
                            let a = a_start + (a_end - a_start) * (i as f32 / steps as f32);
                            (rx * a.cos(), cy + ry * a.sin())
                        })
                        .collect(),
                );
                let tip = (rx * a_end.cos(), cy + ry * a_end.sin());
                let u_tan = normalize_vec((rx * a_end.sin(), -ry * a_end.cos()));
                let u_in = normalize_vec((-a_end.cos(), -a_end.sin()));
                paths.push(rotated_arrow_head(tip, u_tan, u_in, head_len, 48., 38.));
                width = shift_to_pad(&mut paths, pad);
                if c == '↷' {
                    mirror_x(&mut paths, width);
                }
            }
            _ => unreachable!(),
        }

        let axis = self.axis * size;
        for (_, y) in paths.iter_mut().flatten() {
            *y += axis;
        }
        self.style_paths(size, width, axis, &mut paths, variant);
        let advance = width + size * 0.08;
        self.draw_shaped(size, advance, &paths).map(Some)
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
    const YOUZAI_NATIVE: [char; 12] =
        ['〚', '〛', '∡', '∢', '⊺', '⋆', '≍', '≭', '↺', '↻', '↶', '↷'];
    const WENKAI_NATIVE: [char; 6] = ['⟪', '⟫', '〚', '〛', '↶', '↷'];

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
            assert_eq!(
                pen_y
                    .corner_symbol(youzai.primary(), c, 36., None)
                    .unwrap()
                    .is_none(),
                YOUZAI_NATIVE.contains(&c),
                "悠哉手写体 neat {c}"
            );
            assert_eq!(
                pen_w
                    .corner_symbol(wenkai.primary(), c, 36., None)
                    .unwrap()
                    .is_none(),
                WENKAI_NATIVE.contains(&c),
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
                .corner_symbol(youzai.primary(), c, 36., Some(0))
                .unwrap()
                .unwrap();
            assert!(ink_pixels(&loose0) > 10, "悠哉手写体 loose {c} empty");
            let mut masks = HashSet::new();
            for hand in 0..4u8 {
                let g = pen_l
                    .corner_symbol(liguofu.primary(), c, 36., Some(hand))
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
    fn glyphs_dispatch_and_character_gesture_gate_written_corners() {
        let b = book("云烟体");
        let p = Parameters {
            math_writing_style: MathWritingStyle::Loose,
            seed: 19,
            ..Parameters::default()
        };
        let mut enabled = Glyphs::with_parameters(&b, &p).unwrap();
        let mut disabled = Glyphs::with_parameters(&b, &p).unwrap();
        disabled.written_corners = false;

        for c in ['⌜', '⌝', '⌞', '⌟', '⟪', '⟫', '〚', '〛'] {
            let before = disabled.symbol_index;
            assert!(
                disabled.character_gesture(c).is_none(),
                "written_corners=false must not assign gesture to {c}"
            );
            assert_eq!(
                disabled.symbol_index, before,
                "written_corners=false must not advance symbol_index for {c}"
            );
            assert!(
                enabled.character_gesture(c).is_some(),
                "written_corners=true should assign gesture to {c}"
            );
        }

        disabled.written_corners = false;
        enabled.written_corners = true;
        let neat = Parameters::default();
        let mut neat_off = Glyphs::with_parameters(&b, &neat).unwrap();
        neat_off.written_corners = false;
        let mut neat_on = Glyphs::with_parameters(&b, &neat).unwrap();
        let corner_off = neat_off.draw_character('⌜', 36., false, None).unwrap();
        let corner_on = neat_on.draw_character('⌜', 36., false, None).unwrap();
        assert!(!corner_off.ink, "云烟体 lacks native ⌜ when flag is false");
        assert!(
            corner_on.ink,
            "云烟体 draws handwritten ⌜ when flag is true"
        );
    }
}
