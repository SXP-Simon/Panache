//! Handwritten prime/backprime marks, script/cardinal/conductance letters,
//! punctuation/degree/dagger/bullet marks, and composition/wreath/circled binary operators.
use super::{Glyph, MathPen, freehand_loop, push_quad, quad_curve};
use crate::{Result, render::glyph::PenGesture};
use fontdue::Font;
use std::f32::consts::{PI, TAU};

fn bowed(p0: (f32, f32), p1: (f32, f32), bend: f32) -> Vec<(f32, f32)> {
    let (dx, dy) = (p1.0 - p0.0, p1.1 - p0.1);
    let len = dx.hypot(dy).max(1.);
    quad_curve(
        p0,
        (
            (p0.0 + p1.0) * 0.5 - dy / len * bend,
            (p0.1 + p1.1) * 0.5 + dx / len * bend,
        ),
        p1,
        8,
    )
}

fn freehand_ring(cx: f32, cy: f32, r: f32, seed: u64, steps: usize) -> Vec<(f32, f32)> {
    freehand_loop(cx, cy, r, r * 0.94, -0.06, 0.14, seed, steps)
}

fn press_dot(paths: &mut Vec<Vec<(f32, f32)>>, cx: f32, cy: f32, r_outer: f32, nib: f32) {
    // Organic short press stroke or tight inward swirl; avoid hollow rings or concentric 0..TAU lathe loops.
    if r_outer <= nib * 0.75 {
        let d = (r_outer * 0.45).max(0.28);
        paths.push(vec![(cx - d, cy + d * 0.25), (cx + d, cy - d * 0.25)]);
        return;
    }
    let max_r = (r_outer - nib * 0.42).max(nib * 0.25);
    let pitch = (nib * 0.48).max(0.35);
    let turns = (max_r / pitch).clamp(1.2, 4.0);
    let steps = (turns * 14.0).ceil() as usize;
    let seed = (cx.to_bits() ^ cy.to_bits().rotate_left(13)) as f32;
    let phase = (seed * 0.0001).sin() * TAU;
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let r = max_r * (1.0 - t);
        let a = phase + t * turns * TAU;
        let wobble = 1.0 + 0.05 * (a * 2.0 + phase).sin();
        pts.push((cx + r * wobble * a.cos(), cy + r * wobble * 0.95 * a.sin()));
    }
    paths.push(pts);
}

impl MathPen {
    pub(in crate::render::glyph) fn primes_and_operators(
        &self,
        _font: &Font,
        c: char,
        size: f32,
        gesture: Option<PenGesture>,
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
                | '·'
                | '•'
                | '◦'
                | '°'
                | '‰'
                | '‱'
                | '†'
                | '‡'
                | '–'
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
        let variant = gesture.map(|g| g.hand);
        let hv = variant.map_or(0f32, |v| [-0.02, 0.025, -0.015, 0.018][v as usize]);
        let nib = self.thickness(size);
        let axis = self.axis * size;
        let cap_h = (self.cap * size).max(8.);
        let x_h = (self.height * size).max(5.);
        let seed = self.seed ^ u64::from(c) ^ u64::from(variant.unwrap_or(0)).wrapping_mul(0x9e37);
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
                let y_bot = -cap_h * 0.54;
                let tick_h = (y_bot - y_top).max(4.);
                let pitch = (nib * 2.2 + size * 0.09).max(3.3);
                // Natural lean follows the primary font and Loose hand — never cancel `self.slant`.
                let base_dx = if reversed {
                    -tick_h * 0.48
                } else {
                    tick_h * 0.22
                };
                let (top_off, bot_off) = if base_dx >= 0. {
                    (base_dx, 0.)
                } else {
                    (0., -base_dx)
                };
                let rev_fan_pad = if reversed {
                    (count.saturating_sub(1) as f32) * tick_h * 0.04
                } else {
                    0.
                };
                let left_pad = nib * 0.55 + 0.6 + rev_fan_pad;
                for i in 0..count {
                    let f = i as f32;
                    let base_x = left_pad + f * pitch * (1. + 0.03 * (i % 2) as f32);
                    let step_y = -tick_h * 0.04 * (i % 2) as f32 + tick_h * 0.02 * f;
                    let shorten = tick_h * 0.04 * (i == count - 1 && count > 1) as u8 as f32;
                    let top_x = if reversed {
                        let fan = (count - 1 - i) as f32 * tick_h * 0.04;
                        base_x + top_off - fan
                    } else {
                        let fan = f * tick_h * 0.05;
                        base_x + top_off + fan
                    };
                    let bot_x = base_x + bot_off;
                    let bend = tick_h * if reversed { -0.08 } else { 0.08 };
                    paths.push(bowed(
                        (top_x, y_top + step_y),
                        (bot_x, y_bot + step_y - shorten),
                        bend,
                    ));
                }
                width = left_pad * 2. + (count - 1) as f32 * pitch + base_dx.abs() + tick_h * 0.08;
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
                // Authentic 3-stroke Aleph matching human_ops.rs (no serif foot).
                let h = (cap_h * 0.98).max(10.);
                let w = (h * 0.84).max(10.);
                let mut spine = quad_curve(
                    (w * 0.14, -h * (0.96 - hv)),
                    (w * 0.44, -h * 0.62),
                    (w * 0.50, -h * 0.48),
                    8,
                );
                push_quad(&mut spine, (w * 0.56, -h * 0.34), (w * 0.86, -h * 0.02), 8);
                paths.push(spine);
                let mut upper_arm = quad_curve(
                    (w * 0.82, -h * 0.96),
                    (w * 0.86, -h * 0.66),
                    (w * 0.68, -h * 0.56),
                    7,
                );
                push_quad(
                    &mut upper_arm,
                    (w * 0.58, -h * 0.52),
                    (w * 0.48, -h * 0.52),
                    5,
                );
                paths.push(upper_arm);
                let mut lower_leg = quad_curve(
                    (w * 0.52, -h * 0.44),
                    (w * 0.24, -h * 0.38),
                    (w * 0.18, -h * 0.16),
                    7,
                );
                push_quad(
                    &mut lower_leg,
                    (w * 0.16, -h * 0.08),
                    (w * 0.18, -h * 0.01),
                    6,
                );
                paths.push(lower_leg);
                width = w;
            }
            '℧' => {
                let h = (cap_h * 0.94).max(10.);
                let w = (h * 0.92).max(10.);
                // Inverted handwritten omega: soft curled feet without horizontal print serif slabs.
                let mut omega = quad_curve(
                    (w * 0.06, -h * 0.84),
                    (w * 0.16, -h * 0.98),
                    (w * 0.26, -h * 0.86),
                    8,
                );
                push_quad(&mut omega, (w * 0.06, -h * 0.50), (w * 0.16, -h * 0.20), 10);
                push_quad(&mut omega, (w * 0.24, h * 0.02), (w * 0.50, -h * 0.01), 10);
                push_quad(&mut omega, (w * 0.78, -h * 0.02), (w * 0.86, -h * 0.24), 10);
                push_quad(&mut omega, (w * 0.94, -h * 0.54), (w * 0.74, -h * 0.86), 10);
                push_quad(&mut omega, (w * 0.84, -h * 0.98), (w * 0.94, -h * 0.86), 7);
                paths.push(omega);
                width = w;
            }
            '∘' => {
                let r = (x_h * 0.24).max(nib * 1.6 + 1.2);
                let cx = r + nib * 0.6;
                paths.push(freehand_ring(cx, axis, r, seed, 24));
                width = (r + nib * 0.6) * 2.;
            }
            '°' => {
                let r = (cap_h * 0.16).max(nib * 1.3 + 1.0);
                let cx = r + nib * 0.6;
                let cy = -cap_h * 0.84;
                paths.push(freehand_ring(cx, cy, r, seed, 20));
                width = (r + nib * 0.6) * 2.;
                pad_right = size * 0.04;
            }
            '◦' => {
                let r = (x_h * 0.20).max(nib * 1.25 + 1.0);
                let cx = r + nib * 0.6;
                paths.push(freehand_ring(cx, axis, r, seed, 20));
                width = (r + nib * 0.6) * 2.;
            }
            '∙' | '·' => {
                let r_dot = if c == '·' {
                    (nib * 0.55).max(0.65)
                } else {
                    (x_h * 0.17).max(nib * 0.95 + 0.6)
                };
                let cx = r_dot + nib * 0.8;
                press_dot(&mut paths, cx, axis, r_dot, nib);
                width = cx * 2.;
            }
            '•' => {
                let r_dot = (x_h * 0.22).max(nib * 1.1 + 0.9);
                let cx = r_dot + nib * 0.8;
                press_dot(&mut paths, cx, axis, r_dot, nib);
                width = cx * 2.;
            }
            '‰' | '‱' => {
                let h = (cap_h * 0.94).max(nib * 5.0 + 6.0);
                let extra = usize::from(c == '‱');
                let r = (h * 0.16).max(nib * 1.15 + 1.0);
                let pad = (nib * 0.6 + 0.8).max(1.0);
                let slash_x0 = pad + r * 0.8;
                let slash_x1 = slash_x0 + h * 0.52;
                paths.push(freehand_ring(
                    slash_x0 - r * 0.2,
                    -h * 0.78,
                    r,
                    seed ^ 11,
                    18,
                ));
                paths.push(bowed(
                    (slash_x0 - r * 0.3, -h * 0.04),
                    (slash_x1, -h * 0.92),
                    -h * 0.025,
                ));
                let step_x = r * 2.35 + nib * 0.6;
                for k in 0..(2 + extra) {
                    let bx = slash_x0 + h * 0.28 + k as f32 * step_x;
                    paths.push(freehand_ring(
                        bx,
                        -h * 0.20 + hv * h * 0.2 * (k % 2) as f32,
                        r,
                        seed ^ (k as u64 * 31 + 7),
                        18,
                    ));
                }
                width = slash_x0 + h * 0.28 + (1 + extra) as f32 * step_x + r + pad;
            }
            '†' | '‡' => {
                let h = (cap_h * 0.96).max(nib * 4.8 + 5.5);
                width = (h * 0.56).max(nib * 3.4 + 4.0);
                let cx = width * 0.5;
                paths.push(bowed(
                    (cx, -h * 0.96),
                    (cx - h * 0.015, -h * 0.04),
                    h * 0.022,
                ));
                paths.push(bowed(
                    (width * 0.14, -h * 0.70),
                    (width * 0.86, -h * (0.71 - hv * 0.4)),
                    -h * 0.02,
                ));
                if c == '‡' {
                    paths.push(bowed(
                        (width * 0.16, -h * 0.32),
                        (width * 0.84, -h * (0.31 + hv * 0.4)),
                        h * 0.02,
                    ));
                }
            }
            '–' => {
                width = (size * 0.56).max(nib * 3.2 + 5.0);
                paths.push(bowed(
                    (width * 0.06, axis + x_h * hv * 0.2),
                    (width * 0.94, axis - x_h * 0.02),
                    -x_h * 0.03,
                ));
            }
            '⋄' => {
                let ry = (x_h * 0.37).max(nib * 1.8 + 1.6);
                let rx = (ry * 0.78).max(nib * 1.6 + 1.4);
                let cx = rx + nib * 0.6;
                let b = ry * 0.04;
                paths.push(bowed((cx, axis - ry), (cx + rx, axis), -b));
                paths.push(bowed((cx + rx, axis), (cx, axis + ry), b));
                paths.push(bowed((cx, axis + ry), (cx - rx, axis), -b));
                paths.push(bowed((cx - rx, axis), (cx, axis - ry), b));
                width = (rx + nib * 0.6) * 2.;
            }
            '⋇' => {
                let rx = (x_h * 0.35).max(nib * 1.55 + 1.45);
                let ry = (rx * 0.86).max(nib * 1.25 + 1.15);
                let cx = rx * 1.08 + nib * 0.6;
                let b = rx * 0.04;
                paths.push(bowed((cx - rx, axis - ry), (cx + rx, axis + ry), -b));
                paths.push(bowed((cx - rx, axis + ry), (cx + rx, axis - ry), b));
                paths.push(bowed((cx - rx * 1.08, axis), (cx + rx * 1.08, axis), -b));
                let r_dot = (nib * 0.52).max(0.72);
                let dy_dot = ry + r_dot + nib * 1.25 + 0.6;
                press_dot(&mut paths, cx, axis - dy_dot, r_dot, nib);
                press_dot(&mut paths, cx, axis + dy_dot, r_dot, nib);
                width = cx * 2.;
            }
            '≀' => {
                // Vertical wreath wave leans naturally with the writer's slant (no anti-slant lock).
                let h_wr = (cap_h * 0.88).max(9.);
                let amp = (h_wr * 0.115).max(nib * 0.65 + 0.50).min(h_wr * 0.15);
                let cx = amp + nib * 0.6;
                let steps = 28usize;
                paths.push(
                    (0..=steps)
                        .map(|i| {
                            let t = i as f32 / steps as f32;
                            let y = axis - h_wr * 0.5 + t * h_wr;
                            let x = cx + amp * (t * TAU).sin();
                            (x, y)
                        })
                        .collect(),
                );
                width = cx * 2.;
            }
            '⊙' | '⊚' | '⊛' | '⊝' => {
                let (r_out, cx) = match c {
                    '⊙' => {
                        let r_dot = (nib * 0.58).max(0.82);
                        let r_out = (x_h * 0.44).max(r_dot + nib * 2.25 + 1.65);
                        let cx = r_out + nib * 0.6;
                        press_dot(&mut paths, cx, axis, r_dot, nib);
                        (r_out, cx)
                    }
                    '⊚' => {
                        let r_in = (x_h * 0.16).max(nib * 0.90 + 0.90);
                        let r_out = (x_h * 0.48).max(r_in + nib * 2.35 + 2.15);
                        let cx = r_out + nib * 0.6;
                        paths.push(freehand_ring(cx, axis, r_in, seed ^ 0x55aa, 24));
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
                        paths.push(bowed(
                            (cx - half_bar, axis),
                            (cx + half_bar, axis),
                            -nib * 0.12,
                        ));
                        (r_out, cx)
                    }
                    _ => unreachable!(),
                };
                paths.push(freehand_ring(cx, axis, r_out, seed, 32));
                width = cx * 2.;
            }
            _ => unreachable!(),
        }

        self.style_paths(size, width, axis, &mut paths, variant);
        let advance = width + pad_right;
        self.draw_contact(nib, advance, &paths, gesture).map(Some)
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
                    for c in ALL {
                        let gesture = variant.map(|hand| PenGesture {
                            hand,
                            ..Default::default()
                        });
                        let g = pen
                            .primes_and_operators(b.primary(), c, size, gesture)
                            .unwrap()
                            .unwrap_or_else(|| {
                                panic!("{font_name} {size} {variant:?} {c}: expected MathPen glyph")
                            });
                        assert!(
                            g.ink && ink_pixels(&g) > 0,
                            "{font_name} {size} {variant:?} {c}: MathPen glyph should have ink"
                        );
                    }

                    // Test geometry directly on pen.
                    let draw_pen = |c: char| -> Glyph {
                        let gesture = variant.map(|hand| PenGesture {
                            hand,
                            ..Default::default()
                        });
                        pen.primes_and_operators(zhimang.primary(), c, size, gesture)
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
                        assert!(
                            fwd_tilt >= 0.8 && rev_tilt >= 0.8,
                            "{font_name} {size} {variant:?}: prime/backprime tilt too faint ({fwd_tilt:.2} vs {rev_tilt:.2})"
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
