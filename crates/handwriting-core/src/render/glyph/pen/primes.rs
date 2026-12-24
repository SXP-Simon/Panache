//! Handwritten prime/backprime marks, script/cardinal/conductance letters, and
//! composition/wreath/circled binary operators missing from bundled handwriting fonts.
use super::{Glyph, MathPen, is_li_guofu};
use crate::{Result, fonts::visible_glyph};
use fontdue::Font;
use std::f32::consts::{PI, TAU};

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

fn push_quad(out: &mut Vec<(f32, f32)>, p1: (f32, f32), p2: (f32, f32), steps: usize) {
    let p0 = *out.last().expect("curve start");
    out.extend(quad_curve(p0, p1, p2, steps).into_iter().skip(1));
}

fn circle_ring(cx: f32, cy: f32, r: f32, steps: usize) -> Vec<(f32, f32)> {
    let mut pts: Vec<_> = (0..=steps)
        .map(|i| {
            let a = TAU * i as f32 / steps as f32;
            (cx + r * a.cos(), cy + r * a.sin())
        })
        .collect();
    if let Some(&first) = pts.first()
        && let Some(last) = pts.last_mut()
    {
        *last = first;
    }
    pts
}

fn filled_disc(paths: &mut Vec<Vec<(f32, f32)>>, cx: f32, cy: f32, r_outer: f32, nib: f32) {
    let mut r = r_outer.max(0.45);
    let step = (nib * 0.45).max(0.35);
    while r > 0.35 {
        paths.push(circle_ring(cx, cy, r, 20));
        r -= step;
    }
    paths.push(vec![(cx - 0.15, cy), (cx, cy), (cx + 0.15, cy)]);
}

fn hand_lean(variant: Option<u8>) -> f32 {
    variant.map_or(0., |h| [0.09, 0.18, 0.04, 0.13][h as usize])
}

impl MathPen {
    pub(in crate::render::glyph) fn primes_and_operators(
        &self,
        font: &Font,
        c: char,
        size: f32,
        variant: Option<u8>,
    ) -> Result<Option<Glyph>> {
        if !matches!(
            c,
            '′' | '″'
                | '‴'
                | '⁗'
                | '‵'
                | '‶'
                | '‷'
                | 'ℓ'
                | 'ℵ'
                | '℧'
                | '∘'
                | '∙'
                | '⋄'
                | '⋇'
                | '≀'
                | '⊙'
                | '⊚'
                | '⊛'
                | '⊝'
        ) {
            return Ok(None);
        }
        if variant.is_none() && !is_li_guofu(font) && visible_glyph(font, c) {
            return Ok(None);
        }

        let nib = self.thickness(size);
        let axis = self.axis * size;
        let cap_h = (self.cap * size).max(8.);
        let x_h = (self.height * size).max(5.);
        let mut paths: Vec<Vec<(f32, f32)>> = Vec::new();
        let width;
        let mut pad_right = size * 0.08;

        match c {
            '′' | '″' | '‴' | '⁗' | '‵' | '‶' | '‷' => {
                let (count, reversed) = match c {
                    '′' => (1usize, false),
                    '″' => (2, false),
                    '‴' => (3, false),
                    '⁗' => (4, false),
                    '‵' => (1, true),
                    '‶' => (2, true),
                    '‷' => (3, true),
                    _ => unreachable!(),
                };
                let y_top = -cap_h * 1.00;
                let y_bot = -cap_h * 0.56;
                let tick_h = (y_bot - y_top).max(4.);
                let pitch = (nib * 2.1 + size * 0.085).max(3.3);
                // Pre-compensate primary slant and Loose wrist lean so forward and back primes stay symmetric.
                let total_shear = self.slant + hand_lean(variant);
                let target_slope = if reversed { -0.42 } else { 0.42 };
                let raw_dx = tick_h * (target_slope - total_shear);
                let (top_off, bot_off) = if raw_dx >= 0. {
                    (raw_dx, 0.)
                } else {
                    (0., -raw_dx)
                };
                let left_pad = nib * 0.55 + 0.6;
                for i in 0..count {
                    let base_x = left_pad + i as f32 * pitch;
                    let step_y = if i % 2 == 1 { -tick_h * 0.04 } else { 0. };
                    let top_x = base_x + top_off;
                    let bot_x = base_x + bot_off;
                    let mid_x = (top_x + bot_x) * 0.5 + if reversed { -0.14 } else { 0.14 };
                    let mid_y = (y_top + y_bot) * 0.5 + step_y;
                    paths.push(quad_curve(
                        (top_x, y_top + step_y),
                        (mid_x, mid_y),
                        (bot_x, y_bot + step_y),
                        10,
                    ));
                }
                width = left_pad * 2. + (count - 1) as f32 * pitch + raw_dx.abs();
                pad_right = size * 0.05;
            }
            'ℓ' => {
                let h = (cap_h * 0.98).max(10.);
                let w = (h * 0.64).max(nib * 5.2 + 8.5);
                let mut loop_path = quad_curve(
                    (w * 0.04, -h * 0.22),
                    (w * 0.42, -h * 0.44),
                    (w * 0.78, -h * 0.78),
                    12,
                );
                push_quad(
                    &mut loop_path,
                    (w * 0.82, -h * 1.02),
                    (w * 0.56, -h * 1.00),
                    10,
                );
                push_quad(
                    &mut loop_path,
                    (w * 0.28, -h * 0.98),
                    (w * 0.24, -h * 0.68),
                    10,
                );
                push_quad(
                    &mut loop_path,
                    (w * 0.20, -h * 0.34),
                    (w * 0.24, -h * 0.10),
                    10,
                );
                push_quad(&mut loop_path, (w * 0.30, h * 0.04), (w * 0.58, 0.), 10);
                push_quad(
                    &mut loop_path,
                    (w * 0.78, -h * 0.03),
                    (w * 0.92, -h * 0.22),
                    8,
                );
                paths.push(loop_path);
                width = w;
            }
            'ℵ' => {
                let h = (cap_h * 0.96).max(10.);
                let w = (h * 0.88).max(10.);
                // Main diagonal stem from top-left to bottom-right.
                paths.push(quad_curve(
                    (w * 0.12, -h * 0.94),
                    (w * 0.50, -h * 0.49),
                    (w * 0.88, -h * 0.04),
                    14,
                ));
                // Upper-right arm forms a bent vertical shoulder joining the UPPER half of the stem.
                let mut upper_arm = quad_curve(
                    (w * 0.74, -h * 0.95),
                    (w * 0.86, -h * 0.90),
                    (w * 0.84, -h * 0.68),
                    10,
                );
                push_quad(
                    &mut upper_arm,
                    (w * 0.82, -h * 0.58),
                    (w * 0.43, -h * 0.59),
                    10,
                );
                paths.push(upper_arm);
                // Lower-left leg leaves from the LOWER half of the stem so a visible diagonal waist remains.
                let mut lower_leg = quad_curve(
                    (w * 0.57, -h * 0.39),
                    (w * 0.22, -h * 0.36),
                    (w * 0.20, -h * 0.18),
                    10,
                );
                push_quad(
                    &mut lower_leg,
                    (w * 0.19, -h * 0.06),
                    (w * 0.21, -h * 0.02),
                    8,
                );
                lower_leg.push((w * 0.30, -h * 0.02));
                paths.push(lower_leg);
                width = w;
            }
            '℧' => {
                let h = (cap_h * 0.94).max(10.);
                let w = (h * 0.92).max(10.);
                // Inverted uppercase omega: open top center, closed rounded bottom.
                let mut omega = vec![(w * 0.04, -h * 0.94), (w * 0.28, -h * 0.94)];
                push_quad(&mut omega, (w * 0.08, -h * 0.56), (w * 0.14, -h * 0.24), 12);
                push_quad(&mut omega, (w * 0.22, -h * 0.02), (w * 0.50, -h * 0.02), 12);
                push_quad(&mut omega, (w * 0.78, -h * 0.02), (w * 0.86, -h * 0.24), 12);
                push_quad(&mut omega, (w * 0.92, -h * 0.56), (w * 0.72, -h * 0.94), 12);
                omega.push((w * 0.96, -h * 0.94));
                paths.push(omega);
                width = w;
            }
            '∘' => {
                let r = (x_h * 0.24).max(nib * 1.6 + 1.2);
                let cx = r + nib * 0.6;
                paths.push(circle_ring(cx, axis, r, 24));
                width = (r + nib * 0.6) * 2.;
            }
            '∙' => {
                let r_dot = (x_h * 0.17).max(nib * 0.95 + 0.6);
                let cx = r_dot + nib * 0.6;
                filled_disc(&mut paths, cx, axis, r_dot, nib);
                width = (r_dot + nib * 0.6) * 2.;
            }
            '⋄' => {
                let ry = (x_h * 0.37).max(nib * 1.8 + 1.6);
                let rx = (ry * 0.78).max(nib * 1.6 + 1.4);
                let cx = rx + nib * 0.6;
                paths.push(vec![
                    (cx, axis - ry),
                    (cx + rx, axis),
                    (cx, axis + ry),
                    (cx - rx, axis),
                    (cx, axis - ry),
                ]);
                width = (rx + nib * 0.6) * 2.;
            }
            '⋇' => {
                let rx = (x_h * 0.35).max(nib * 1.55 + 1.45);
                let ry = (rx * 0.86).max(nib * 1.25 + 1.15);
                let cx = rx * 1.08 + nib * 0.6;
                paths.push(vec![(cx - rx, axis - ry), (cx + rx, axis + ry)]);
                paths.push(vec![(cx - rx, axis + ry), (cx + rx, axis - ry)]);
                paths.push(vec![(cx - rx * 1.08, axis), (cx + rx * 1.08, axis)]);
                let r_dot = (nib * 0.52).max(0.72);
                let dy_dot = ry + r_dot + nib * 1.25 + 0.6;
                filled_disc(&mut paths, cx, axis - dy_dot, r_dot, nib);
                filled_disc(&mut paths, cx, axis + dy_dot, r_dot, nib);
                width = cx * 2.;
            }
            '≀' => {
                let h_wr = (cap_h * 0.88).max(9.);
                let amp = (h_wr * 0.105).max(nib * 0.60 + 0.45).min(h_wr * 0.135);
                let cx = amp + nib * 0.6;
                let steps = 28usize;
                let total_shear = self.slant + hand_lean(variant);
                // Vertical tilde (+sin: top bends right, bottom bends left) with full slant/lean
                // compensation so the slender wave stays upright instead of reading like capital S.
                paths.push(
                    (0..=steps)
                        .map(|i| {
                            let t = i as f32 / steps as f32;
                            let y = axis - h_wr * 0.5 + t * h_wr;
                            let x = cx + amp * (t * TAU).sin() - (axis - y) * total_shear;
                            (x, y)
                        })
                        .collect(),
                );
                width = cx * 2.;
            }
            '⊙' | '⊚' | '⊛' | '⊝' => {
                let (r_out, cx) = match c {
                    '⊙' => {
                        let r_dot = (nib * 0.62).max(0.90);
                        let r_out = (x_h * 0.44).max(r_dot + nib * 2.0 + 1.45);
                        let cx = r_out + nib * 0.6;
                        filled_disc(&mut paths, cx, axis, r_dot, nib);
                        (r_out, cx)
                    }
                    '⊚' => {
                        let r_in = (x_h * 0.18).max(nib * 1.05 + 1.05);
                        let r_out = (x_h * 0.46).max(r_in + nib * 2.0 + 1.45);
                        let cx = r_out + nib * 0.6;
                        paths.push(circle_ring(cx, axis, r_in, 24));
                        (r_out, cx)
                    }
                    '⊛' => {
                        let r_star = (x_h * 0.19).max(nib * 1.10 + 1.10);
                        let r_out = (x_h * 0.46).max(r_star + nib * 2.0 + 1.45);
                        let cx = r_out + nib * 0.6;
                        for angle_deg in [90f32, 30., 150.] {
                            let a = angle_deg * PI / 180.;
                            let (dx, dy) = (r_star * a.cos(), r_star * a.sin());
                            paths.push(vec![(cx - dx, axis - dy), (cx + dx, axis + dy)]);
                        }
                        (r_out, cx)
                    }
                    '⊝' => {
                        let half_bar = (x_h * 0.19).max(nib * 1.00 + 1.00);
                        let r_out = (x_h * 0.44).max(half_bar + nib * 2.0 + 1.45);
                        let cx = r_out + nib * 0.6;
                        paths.push(vec![(cx - half_bar, axis), (cx + half_bar, axis)]);
                        (r_out, cx)
                    }
                    _ => unreachable!(),
                };
                paths.push(circle_ring(cx, axis, r_out, 32));
                width = cx * 2.;
            }
            _ => unreachable!(),
        }

        self.style_paths(size, width, axis, &mut paths, variant);
        self.draw_shaped(size, width + pad_right, &paths).map(Some)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        MathWritingStyle, Parameters,
        render::glyph::{Glyphs, tests::book},
    };
    use std::collections::{HashSet, VecDeque};

    const ALL: [char; 19] = [
        '′', '″', '‴', '⁗', '‵', '‶', '‷', 'ℓ', 'ℵ', '℧', '∘', '∙', '⋄', '⋇', '≀', '⊙', '⊚', '⊛',
        '⊝',
    ];

    const ALL_FONTS: [&str; 9] = [
        "云烟体",
        "华阳手写体",
        "志莽行书",
        "悠哉手写体",
        "李国夫手写体",
        "神韵英子楷书",
        "霞鹜文楷",
        "霞鹜漫黑",
        "青叶手写体",
    ];

    fn ink_pixels(g: &Glyph) -> usize {
        g.mask.pixels().filter(|p| p[0] > 80).count()
    }

    fn component_boxes(g: &Glyph, threshold: u8) -> Vec<(u32, u32, u32, u32)> {
        let mut unseen: HashSet<_> = g
            .mask
            .enumerate_pixels()
            .filter(|(_, _, p)| p[0] >= threshold)
            .map(|(x, y, _)| (x, y))
            .collect();
        let mut boxes = Vec::new();
        while let Some(&start) = unseen.iter().next() {
            unseen.remove(&start);
            let mut queue = VecDeque::from([start]);
            let (mut x0, mut y0, mut x1, mut y1) = (start.0, start.1, start.0, start.1);
            while let Some((x, y)) = queue.pop_front() {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        if dx == 0 && dy == 0 {
                            continue;
                        }
                        let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                        if nx >= 0 && ny >= 0 && unseen.remove(&(nx as u32, ny as u32)) {
                            queue.push_back((nx as u32, ny as u32));
                        }
                    }
                }
            }
            boxes.push((x0, y0, x1, y1));
        }
        boxes
    }

    fn connected_components(g: &Glyph, threshold: u8) -> usize {
        component_boxes(g, threshold).len()
    }

    fn box_center(b: (u32, u32, u32, u32)) -> (f32, f32) {
        ((b.0 + b.2) as f32 * 0.5, (b.1 + b.3) as f32 * 0.5)
    }

    fn box_area(b: (u32, u32, u32, u32)) -> u32 {
        (b.2 - b.0 + 1) * (b.3 - b.1 + 1)
    }

    fn background_regions(g: &Glyph) -> usize {
        let (w, h) = g.mask.dimensions();
        let mut seen = HashSet::new();
        let mut count = 0;
        for y in 0..h {
            for x in 0..w {
                if g.mask[(x, y)][0] >= 80 || !seen.insert((x, y)) {
                    continue;
                }
                count += 1;
                let mut queue = VecDeque::from([(x, y)]);
                while let Some((cx, cy)) = queue.pop_front() {
                    for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                        let (nx, ny) = (cx as i32 + dx, cy as i32 + dy);
                        if nx >= 0 && ny >= 0 && (nx as u32) < w && (ny as u32) < h {
                            let pt = (nx as u32, ny as u32);
                            if g.mask[pt][0] < 80 && seen.insert(pt) {
                                queue.push_back(pt);
                            }
                        }
                    }
                }
            }
        }
        count
    }

    fn band_centroid_x(g: &Glyph, y0: u32, y1: u32) -> f32 {
        let (mut sum_x, mut sum_w) = (0f32, 0f32);
        for y in y0..y1.min(g.mask.height()) {
            for x in 0..g.mask.width() {
                let v = f32::from(g.mask[(x, y)][0]);
                if v > 40. {
                    sum_x += x as f32 * v;
                    sum_w += v;
                }
            }
        }
        sum_x / sum_w.max(1.)
    }

    fn horizontal_segments(g: &Glyph, y: u32) -> usize {
        let mut inside = false;
        let mut segs = 0;
        for x in 0..g.mask.width() {
            let ink = g.mask[(x, y)][0] > 80;
            if ink && !inside {
                segs += 1;
                inside = true;
            } else if !ink {
                inside = false;
            }
        }
        segs
    }

    #[test]
    fn primes_script_and_circled_operators_geometry_and_separation() {
        let zhimang = book("志莽行书");
        for font_name in ALL_FONTS {
            let b = book(font_name);
            let pen = MathPen::sample(b.primary());
            for size in [18., 36., 72.] {
                let variants: &[Option<u8>] = if size == 36. {
                    &[None, Some(0), Some(1), Some(2), Some(3)]
                } else {
                    &[None, Some(1)]
                };
                for &variant in variants {
                    // Explicitly verify native preservation (Neat non-Li-Guofu visible glyph)
                    // vs forced override (Li-Guofu, Loose variant, or missing native glyph).
                    for c in ALL {
                        let res = pen
                            .primes_and_operators(b.primary(), c, size, variant)
                            .unwrap();
                        let expect_native = variant.is_none()
                            && !is_li_guofu(b.primary())
                            && visible_glyph(b.primary(), c);
                        if expect_native {
                            assert!(
                                res.is_none(),
                                "{font_name} {size} {variant:?} {c}: should preserve native glyph"
                            );
                            let native =
                                Glyphs::rasterize_font_glyph(b.primary(), c, size).unwrap();
                            assert!(
                                native.ink && ink_pixels(&native) > 0,
                                "{font_name} {size} {c}: native glyph should have ink"
                            );
                        } else {
                            let g = res.unwrap_or_else(|| {
                                panic!("{font_name} {size} {variant:?} {c}: expected fallback")
                            });
                            assert!(
                                g.ink && ink_pixels(&g) > 0,
                                "{font_name} {size} {variant:?} {c}: fallback should have ink"
                            );
                        }
                    }

                    // Test fallback geometry directly on pen (force fallback even when native exists).
                    let draw_pen = |c: char| -> Glyph {
                        pen.primes_and_operators(zhimang.primary(), c, size, variant)
                            .unwrap()
                            .unwrap()
                    };

                    let mut fwd_tilt = 0f32;
                    let mut rev_tilt = 0f32;
                    for (c, expected_parts, reversed) in [
                        ('′', 1, false),
                        ('″', 2, false),
                        ('‴', 3, false),
                        ('⁗', 4, false),
                        ('‵', 1, true),
                        ('‶', 2, true),
                        ('‷', 3, true),
                    ] {
                        let g = draw_pen(c);
                        let case = format!("{font_name} {size} {variant:?} {c}");
                        assert!(
                            g.bottom() < 0,
                            "{case}: bottom {} should stay above baseline",
                            g.bottom()
                        );
                        assert_eq!(connected_components(&g, 96), expected_parts, "{case}");
                        let h = g.mask.height().max(1);
                        let top_x = band_centroid_x(&g, 0, (h / 3).max(1));
                        let bot_x = band_centroid_x(&g, h * 2 / 3, h);
                        if reversed {
                            assert!(top_x < bot_x, "{case}: backprime tilt {top_x} >= {bot_x}");
                            if c == '‵' {
                                rev_tilt = bot_x - top_x;
                            }
                        } else {
                            assert!(top_x > bot_x, "{case}: prime tilt {top_x} <= {bot_x}");
                            if c == '′' {
                                fwd_tilt = top_x - bot_x;
                            }
                        }
                    }
                    if size >= 36. {
                        let ratio = fwd_tilt / rev_tilt.max(0.5);
                        assert!(
                            (0.55..=1.85).contains(&ratio),
                            "{font_name} {size} {variant:?}: prime/backprime tilt ratio {ratio:.2} ({fwd_tilt:.2} vs {rev_tilt:.2})"
                        );
                    }

                    // ℓ: 1 component and closed upper loop at 36/72 px.
                    let ell = draw_pen('ℓ');
                    assert_eq!(
                        connected_components(&ell, 96),
                        1,
                        "{font_name} {size} {variant:?} ℓ"
                    );
                    if size >= 36. {
                        assert!(
                            background_regions(&ell) >= 2,
                            "{font_name} {size} {variant:?} ℓ loop closed"
                        );
                    }

                    // ℵ: 1 component with ink in all 4 quadrants, vertical right shoulder and lower-left
                    // foot, and an open middle-left gap separating it from a symmetric X.
                    let aleph = draw_pen('ℵ');
                    assert_eq!(
                        connected_components(&aleph, 96),
                        1,
                        "{font_name} {size} {variant:?} ℵ"
                    );
                    let (aw, ah) = aleph.mask.dimensions();
                    for (qx, qy) in [(0, 0), (aw / 2, 0), (0, ah / 2), (aw / 2, ah / 2)] {
                        let has_q = (qy..(qy + ah / 2).max(qy + 1)).any(|y| {
                            (qx..(qx + aw / 2).max(qx + 1)).any(|x| aleph.mask[(x, y)][0] > 80)
                        });
                        assert!(
                            has_q,
                            "{font_name} {size} {variant:?} ℵ quadrant ({qx},{qy}) empty"
                        );
                    }
                    if size >= 36. {
                        let has_mid_left_gap = ((ah * 38 / 100)..(ah * 54 / 100)).any(|y| {
                            (0..(aw * 22 / 100).max(1)).all(|x| aleph.mask[(x, y)][0] < 80)
                        });
                        assert!(
                            has_mid_left_gap,
                            "{font_name} {size} {variant:?} ℵ should keep middle-left open"
                        );
                        let has_right_shoulder = (0..(ah * 42 / 100).max(1))
                            .any(|y| ((aw * 72 / 100)..aw).any(|x| aleph.mask[(x, y)][0] > 80));
                        let has_left_foot = ((ah * 70 / 100)..ah).any(|y| {
                            (0..(aw * 30 / 100).max(1)).any(|x| aleph.mask[(x, y)][0] > 80)
                        });
                        assert!(
                            has_right_shoulder && has_left_foot,
                            "{font_name} {size} {variant:?} ℵ should have upper-right shoulder and lower-left foot"
                        );
                    }

                    // ℧: 1 component, open top center, closed bottom center.
                    let mho = draw_pen('℧');
                    assert_eq!(
                        connected_components(&mho, 96),
                        1,
                        "{font_name} {size} {variant:?} ℧"
                    );
                    let (mw, mh) = mho.mask.dimensions();
                    assert!(
                        mho.mask[(mw / 2, 0)][0] < 80,
                        "{font_name} {size} {variant:?} ℧ top should be open"
                    );
                    assert!(
                        (mh * 2 / 3..mh).any(|y| mho.mask[(mw / 2, y)][0] > 80),
                        "{font_name} {size} {variant:?} ℧ bottom should be closed"
                    );

                    // ∘ hollow ring; ∙ solid disc; ⋄ hollow diamond; ⋇ 3 stacked parts; ≀ vertical tilde.
                    let circ = draw_pen('∘');
                    let (cw, ch) = circ.mask.dimensions();
                    assert!(
                        circ.mask[(cw / 2, ch / 2)][0] < 80,
                        "{font_name} {size} {variant:?} ∘ hollow"
                    );
                    assert!(
                        background_regions(&circ) >= 2,
                        "{font_name} {size} {variant:?} ∘ hole"
                    );

                    let bull = draw_pen('∙');
                    let (bw, bh) = bull.mask.dimensions();
                    assert_eq!(
                        connected_components(&bull, 96),
                        1,
                        "{font_name} {size} {variant:?} ∙"
                    );
                    assert!(
                        bull.mask[(bw / 2, bh / 2)][0] > 160,
                        "{font_name} {size} {variant:?} ∙ solid"
                    );

                    let diam = draw_pen('⋄');
                    let (dw, dh) = diam.mask.dimensions();
                    assert!(
                        diam.mask[(dw / 2, dh / 2)][0] < 80,
                        "{font_name} {size} {variant:?} ⋄ hollow"
                    );
                    assert!(
                        background_regions(&diam) >= 2,
                        "{font_name} {size} {variant:?} ⋄ hole"
                    );

                    let divt = draw_pen('⋇');
                    let mut div_boxes = component_boxes(&divt, 96);
                    assert_eq!(
                        div_boxes.len(),
                        3,
                        "{font_name} {size} {variant:?} ⋇ components"
                    );
                    div_boxes.sort_by_key(|b| b.1);
                    let (_, top_cy) = box_center(div_boxes[0]);
                    let (_, mid_cy) = box_center(div_boxes[1]);
                    let (_, bot_cy) = box_center(div_boxes[2]);
                    assert!(
                        top_cy < mid_cy && mid_cy < bot_cy,
                        "{font_name} {size} {variant:?} ⋇ dots should straddle cross ({top_cy}, {mid_cy}, {bot_cy})"
                    );

                    let wr = draw_pen('≀');
                    assert_eq!(
                        connected_components(&wr, 96),
                        1,
                        "{font_name} {size} {variant:?} ≀"
                    );
                    let min_ratio = if size >= 36. { 2.0 } else { 1.4 };
                    assert!(
                        wr.mask.height() as f32 >= wr.mask.width() as f32 * min_ratio,
                        "{font_name} {size} {variant:?} ≀ slender ({}x{})",
                        wr.mask.width(),
                        wr.mask.height()
                    );
                    let wh = wr.mask.height().max(1);
                    let wr_top_x = band_centroid_x(&wr, 0, (wh / 2).max(1));
                    let wr_bot_x = band_centroid_x(&wr, wh / 2, wh);
                    assert!(
                        wr_top_x > wr_bot_x,
                        "{font_name} {size} {variant:?} ≀ vertical-tilde phase (top {wr_top_x:.2} <= bot {wr_bot_x:.2})"
                    );

                    // ⊙ ⊚ ⊛ ⊝: concentric outer ring + detached interior mark (2 components).
                    let odot = draw_pen('⊙');
                    let ocirc = draw_pen('⊚');
                    let oast = draw_pen('⊛');
                    let odash = draw_pen('⊝');
                    for (sym, g) in [('⊙', &odot), ('⊚', &ocirc), ('⊛', &oast), ('⊝', &odash)]
                    {
                        let mut boxes = component_boxes(g, 96);
                        assert_eq!(
                            boxes.len(),
                            2,
                            "{font_name} {size} {variant:?} {sym} components"
                        );
                        boxes.sort_by_key(|b| box_area(*b));
                        let (in_cx, in_cy) = box_center(boxes[0]);
                        let (out_cx, out_cy) = box_center(boxes[1]);
                        let tol = if size >= 36. { 2.5 } else { 2.0 };
                        assert!(
                            (in_cx - out_cx).abs() <= tol && (in_cy - out_cy).abs() <= tol,
                            "{font_name} {size} {variant:?} {sym} centered ({in_cx:.1},{in_cy:.1}) vs ({out_cx:.1},{out_cy:.1})"
                        );
                        if sym == '⊝' {
                            let inner_w = boxes[0].2 - boxes[0].0 + 1;
                            let inner_h = boxes[0].3 - boxes[0].1 + 1;
                            assert!(
                                inner_w > inner_h,
                                "{font_name} {size} {variant:?} ⊝ bar should be horizontal ({inner_w}x{inner_h})"
                            );
                        }
                    }
                    let (ow, oh) = ocirc.mask.dimensions();
                    assert!(
                        ocirc.mask[(ow / 2, oh / 2)][0] < 80,
                        "{font_name} {size} {variant:?} ⊚ center hollow"
                    );
                    assert!(
                        (oh / 3..=oh * 2 / 3).any(|y| horizontal_segments(&ocirc, y) == 4),
                        "{font_name} {size} {variant:?} ⊚ should have 4 horizontal segments"
                    );
                    assert!(
                        ink_pixels(&oast) > ink_pixels(&odot),
                        "{font_name} {size} {variant:?} ⊛ should have more ink than ⊙"
                    );
                }
            }
        }
    }

    #[test]
    fn written_fine30_flag_gates_fallback_and_loose_gesture_sequence() {
        let b = book("云烟体");
        let non_primes = ['ℓ', 'ℵ', '℧', '∘', '∙', '⋄', '⋇', '≀', '⊙', '⊚', '⊛', '⊝'];
        let mut neat_masks = Vec::new();
        for style in [MathWritingStyle::Neat, MathWritingStyle::Loose] {
            let p = Parameters {
                math_writing_style: style,
                ..Parameters::default()
            };
            let mut off = Glyphs::with_parameters(&b, &p).unwrap();
            off.written_fine30 = false;
            assert!(
                !off.glyph('⁗', 36.).unwrap().ink,
                "{style:?} written_fine30=false ⁗ should remain blank"
            );
            if style == MathWritingStyle::Loose {
                for c in ['′', '″', '‴', '⁗', '‵', '‶', '‷'] {
                    assert!(
                        off.character_gesture(c).is_none(),
                        "written_fine30=false must not allocate a Loose gesture for {c}"
                    );
                }
                for c in non_primes {
                    assert!(
                        off.character_gesture(c).is_some(),
                        "written_fine30=false must keep existing Loose gesture for {c}"
                    );
                }
            }

            let mut on = Glyphs::with_parameters(&b, &p).unwrap();
            on.written_fine30 = true;
            for c in ALL {
                let g = on.glyph(c, 36.).unwrap();
                assert!(g.ink && ink_pixels(&g) > 0, "{style:?} {c} should have ink");
                if style == MathWritingStyle::Neat && matches!(c, '⁗' | 'ℵ' | '≀' | '⊙') {
                    neat_masks.push((c, g.mask));
                } else if style == MathWritingStyle::Loose
                    && let Some((_, neat_mask)) = neat_masks.iter().find(|(k, _)| *k == c)
                {
                    assert_ne!(
                        &g.mask, neat_mask,
                        "Loose variant for {c} should differ from Neat"
                    );
                }
            }
            for c in ['⁗', 'ℵ', '≀', '⋇', '⊙'] {
                let sub = on.glyph(c, 14.).unwrap();
                assert!(
                    sub.ink && ink_pixels(&sub) > 0,
                    "{style:?} superscript size 14px {c} should have ink"
                );
            }
            for (idx, expr) in ["y⁗", "x‷", "ℵ₀", "2^(ℵ₀)", "G≀H", "a⋇b", "M_(⊙)"]
                .into_iter()
                .enumerate()
            {
                let u = on.unit(&crate::text::parse(expr), 36., idx + 1).unwrap();
                assert!(
                    u.ink && ink_pixels(&u) > 0,
                    "{style:?} compound {expr} should render with ink"
                );
            }
            if style == MathWritingStyle::Loose {
                for c in ['′', '″', '‴', '⁗', '‵', '‶', '‷'] {
                    assert!(
                        on.character_gesture(c).is_some(),
                        "written_fine30=true must allocate a Loose gesture for {c}"
                    );
                }
            }
        }
    }
}
