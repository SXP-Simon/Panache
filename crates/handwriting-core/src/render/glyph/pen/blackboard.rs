//! Authentic single-pen human handwritten blackboard bold (\mathbb) capitals.
//! Uses one monoline handwritten skeleton at the primary font's nib width, cap height,
//! and slant plus a single parallel doubling stroke along the primary structural spine—
//! never hollow print outlines or horizontal slab serifs.
use super::{Glyph, MathPen, freehand_loop, push_quad, quad_curve};
use crate::{Result, render::glyph::PenGesture};

fn normalize_blackboard(c: char) -> Option<char> {
    Some(match c {
        '𝔸' => 'A',
        '𝔹' => 'B',
        'ℂ' => 'C',
        '𝔻' => 'D',
        '𝔼' => 'E',
        '𝔽' => 'F',
        '𝔾' => 'G',
        'ℍ' => 'H',
        '𝕀' => 'I',
        '𝕁' => 'J',
        '𝕂' => 'K',
        '𝕃' => 'L',
        '𝕄' => 'M',
        'ℕ' => 'N',
        '𝕆' => 'O',
        'ℙ' => 'P',
        'ℚ' => 'Q',
        'ℝ' => 'R',
        '𝕊' => 'S',
        '𝕋' => 'T',
        '𝕌' => 'U',
        '𝕍' => 'V',
        '𝕎' => 'W',
        '𝕏' => 'X',
        '𝕐' => 'Y',
        'ℤ' => 'Z',
        _ => return None,
    })
}

fn line(a: (f32, f32), b: (f32, f32), bend: f32) -> Vec<(f32, f32)> {
    let mid = ((a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5);
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = dx.hypot(dy).max(1.);
    let ctrl = (mid.0 - dy / len * bend, mid.1 + dx / len * bend);
    quad_curve(a, ctrl, b, 8)
}

impl MathPen {
    pub(in crate::render::glyph) fn blackboard(
        &self,
        c: char,
        size: f32,
        gesture: Option<PenGesture>,
    ) -> Result<Option<Glyph>> {
        let Some(letter) = normalize_blackboard(c) else {
            return Ok(None);
        };
        let thickness = self.thickness(size);
        let h = (self.cap * size * 0.98).max(thickness * 4.8 + 5.0);
        // Wide enough channel so the doubling stroke stays crisp even on thick nibs.
        let gap = (thickness * 1.95).max(h * 0.135).max(2.1).min(h * 0.25);
        let hand = gesture.map(|g| g.hand);
        let hv = hand.map_or(0f32, |v| [-0.018, 0.022, -0.010, 0.016][v as usize]);
        let wobble = h * hv;
        let base_w = match letter {
            'I' => (gap * 2.1 + h * 0.22).max(thickness * 3.8 + 4.0),
            'J' => (h * 0.56).max(gap * 2.2 + 3.0),
            'L' | 'F' | 'E' | 'P' | 'T' => (h * 0.68).max(gap * 2.3 + 4.0),
            'M' => (h * 0.88).max(gap * 3.2 + 6.0),
            'W' => (h * 0.96).max(gap * 3.2 + 6.0),
            'N' | 'H' | 'O' | 'Q' | 'G' | 'D' | 'U' => (h * 0.78).max(gap * 2.7 + 5.0),
            _ => (h * 0.74).max(gap * 2.5 + 4.5),
        };
        let pad = (thickness * 0.6 + 0.8).max(1.2);
        let x0 = pad;
        let xr = pad + base_w;
        let w = xr + pad;
        let cx = (x0 + xr) * 0.5;
        let b = h * 0.018;
        let mut paths: Vec<Vec<(f32, f32)>> = Vec::new();
        let seed = self.seed ^ u64::from(c) ^ u64::from(hand.unwrap_or(0)).wrapping_mul(0x9e37);

        match letter {
            'A' => {
                let apex = (cx + wobble * 0.6, -h);
                let left_foot = (x0, 0.);
                let right_foot = (xr, -wobble * 0.4);
                let left_leg = line(apex, left_foot, b);
                let right_leg = line(apex, right_foot, -b);
                // Parallel doubling stroke just inside the left '/' leg.
                let slope_x = (left_foot.0 - apex.0) / h;
                let inner_top_y = -h * 0.85;
                let dx_in = gap * 1.12;
                let d_top = (apex.0 + slope_x * (h + inner_top_y) + dx_in, inner_top_y);
                let d_bot = (left_foot.0 + dx_in, 0.);
                let bar_y = -h * (0.34 - hv * 0.5);
                let t = -bar_y / h;
                let bar_l = left_foot.0 + (apex.0 - left_foot.0) * t;
                let bar_r = right_foot.0 + (apex.0 - right_foot.0) * t;
                paths.push(left_leg);
                paths.push(right_leg);
                paths.push(line(d_top, d_bot, b * 0.6));
                paths.push(line((bar_l, bar_y), (bar_r, bar_y - h * 0.012), -b * 0.5));
            }
            'B' => {
                let x1 = x0 + gap;
                paths.push(line((x0, -h), (x0, 0.), -b * 0.7));
                paths.push(line((x1, -h * 0.99), (x1, -h * 0.01), -b * 0.5));
                let mut upper =
                    quad_curve((x0, -h), (xr * 0.96, -h * 1.02), (xr * 0.92, -h * 0.76), 10);
                push_quad(&mut upper, (xr * 0.88, -h * 0.52), (x0, -h * 0.51), 10);
                paths.push(upper);
                let mut lower = quad_curve(
                    (x0, -h * 0.51),
                    (xr * 1.04, -h * 0.50),
                    (xr * 0.98, -h * 0.24),
                    10,
                );
                push_quad(&mut lower, (xr * 0.92, 0.02 * h), (x0, 0.), 10);
                paths.push(lower);
            }
            'C' => {
                let mut arc = quad_curve(
                    (xr * 0.97, -h * 0.84),
                    (cx * 0.92, -h * 1.09),
                    (x0 + base_w * 0.10, -h * 0.72),
                    10,
                );
                push_quad(
                    &mut arc,
                    (x0 - base_w * 0.02, -h * 0.48),
                    (x0 + base_w * 0.08, -h * 0.24),
                    10,
                );
                push_quad(&mut arc, (cx * 0.94, h * 0.09), (xr * 0.98, -h * 0.17), 10);
                paths.push(arc);
                // Quick inner chord tucked cleanly inside the left belly.
                let chord_x = x0 + base_w * 0.06 + gap;
                paths.push(line((chord_x, -h * 0.78), (chord_x, -h * 0.22), b * 0.5));
            }
            'D' => {
                let x1 = x0 + gap;
                paths.push(line((x0, -h), (x0, 0.), -b * 0.6));
                paths.push(line((x1, -h * 0.99), (x1, -h * 0.01), -b * 0.5));
                let mut bowl = quad_curve((x0, -h), (xr * 0.96, -h * 0.98), (xr, -h * 0.50), 12);
                push_quad(&mut bowl, (xr * 0.96, -h * 0.01), (x0, 0.), 12);
                paths.push(bowl);
            }
            'E' => {
                let x1 = x0 + gap;
                paths.push(line((x0, -h), (x0, 0.), -b * 0.5));
                paths.push(line((x1, -h), (x1, 0.), -b * 0.4));
                paths.push(line((x0, -h), (xr, -h * 1.01 + wobble * 0.3), -b * 0.5));
                paths.push(line(
                    (x0, -h * 0.51),
                    (xr * 0.86, -h * 0.51 - wobble * 0.2),
                    b * 0.4,
                ));
                paths.push(line((x0, 0.), (xr * 1.01, -h * 0.01), b * 0.5));
            }
            'F' => {
                let x1 = x0 + gap;
                paths.push(line((x0, -h), (x0, 0.), -b * 0.5));
                paths.push(line((x1, -h), (x1, -h * 0.02), -b * 0.4));
                paths.push(line((x0, -h), (xr, -h * 1.01), -b * 0.5));
                paths.push(line((x0, -h * 0.49), (xr * 0.82, -h * 0.50), b * 0.4));
            }
            'G' => {
                let mut arc = quad_curve(
                    (xr * 0.93, -h * 0.84),
                    (cx * 0.90, -h * 1.09),
                    (x0 + base_w * 0.09, -h * 0.72),
                    10,
                );
                push_quad(
                    &mut arc,
                    (x0 - base_w * 0.02, -h * 0.48),
                    (x0 + base_w * 0.08, -h * 0.22),
                    10,
                );
                push_quad(&mut arc, (cx * 0.94, h * 0.09), (xr * 0.94, -h * 0.16), 10);
                push_quad(&mut arc, (xr * 0.98, -h * 0.30), (xr * 0.96, -h * 0.43), 6);
                paths.push(arc);
                paths.push(line(
                    (cx + gap * 0.2, -h * 0.43),
                    (xr * 1.02, -h * 0.43),
                    -b * 0.4,
                ));
                let chord_x = x0 + base_w * 0.06 + gap;
                paths.push(line((chord_x, -h * 0.78), (chord_x, -h * 0.22), b * 0.5));
            }
            'H' => {
                let x1 = x0 + gap;
                paths.push(line((x0, -h), (x0, 0.), -b * 0.6));
                paths.push(line((x1, -h * 0.99), (x1, -h * 0.01), -b * 0.5));
                paths.push(line(
                    (x1, -h * 0.50 + wobble * 0.2),
                    (xr, -h * 0.51),
                    -b * 0.4,
                ));
                paths.push(line((xr, -h * 0.99), (xr, 0.), b * 0.6));
            }
            'I' => {
                let ix0 = cx - gap * 0.5;
                let ix1 = cx + gap * 0.5;
                let tick = (gap * 0.82).max(thickness * 1.2 + 1.0);
                paths.push(line((ix0, -h), (ix0, 0.), -b * 0.4));
                paths.push(line((ix1, -h), (ix1, 0.), b * 0.4));
                // Short casual top/bottom cross-ticks, never heavy print slabs.
                paths.push(line(
                    (ix0 - tick * 0.7, -h),
                    (ix1 + tick * 0.7, -h),
                    -b * 0.3,
                ));
                paths.push(line(
                    (ix0 - tick * 0.7, 0.),
                    (ix1 + tick * 0.7, 0.),
                    b * 0.3,
                ));
            }
            'J' => {
                let stem_r = xr - base_w * 0.14;
                let stem_l = stem_r - gap;
                let mut main = line((stem_r, -h), (stem_r, -h * 0.32), b * 0.4);
                push_quad(
                    &mut main,
                    (stem_r, h * 0.06),
                    (x0 + base_w * 0.30, -h * 0.01),
                    10,
                );
                push_quad(
                    &mut main,
                    (x0 + base_w * 0.04, -h * 0.06),
                    (x0 + base_w * 0.02, -h * 0.24),
                    8,
                );
                paths.push(main);
                let mut dbl = line((stem_l, -h), (stem_l, -h * 0.30), b * 0.3);
                push_quad(
                    &mut dbl,
                    (stem_l, -h * 0.06),
                    (x0 + base_w * 0.24, -h * 0.04),
                    8,
                );
                paths.push(dbl);
                // Casual light top bar centered over the doubled stem.
                paths.push(line(
                    (stem_l - gap * 0.65, -h),
                    (stem_r + gap * 0.55, -h * 1.01),
                    -b * 0.3,
                ));
            }
            'K' => {
                let x1 = x0 + gap;
                paths.push(line((x0, -h), (x0, 0.), -b * 0.5));
                paths.push(line((x1, -h * 0.99), (x1, -h * 0.01), -b * 0.4));
                let waist = (x1 + base_w * 0.02, -h * 0.47);
                paths.push(line((xr * 0.97, -h * 0.98), waist, b * 0.5));
                paths.push(line(
                    (x1 + base_w * 0.16, -h * 0.55),
                    (xr, -h * 0.01),
                    -b * 0.5,
                ));
            }
            'L' => {
                let x1 = x0 + gap;
                paths.push(line((x0, -h), (x0, 0.), -b * 0.5));
                paths.push(line((x1, -h), (x1, -h * 0.01), -b * 0.4));
                paths.push(line((x0, 0.), (xr, -h * 0.02 + wobble * 0.3), b * 0.6));
            }
            'M' => {
                let dx_in = gap * 1.02;
                let valley_y = -h * 0.26;
                let valley_x = cx - dx_in * 0.22;
                paths.push(line((x0, 0.), (x0, -h), -b * 0.5));
                // Doubled upper-left '\' diagonal meeting cleanly in the valley.
                paths.push(line((x0, -h), (valley_x, valley_y), b * 0.4));
                paths.push(line(
                    (x0 + dx_in, -h),
                    (valley_x + dx_in * 0.52, valley_y - h * 0.03),
                    b * 0.4,
                ));
                paths.push(line((valley_x, valley_y), (xr, -h), -b * 0.4));
                paths.push(line((xr, -h), (xr, 0.), b * 0.5));
            }
            'N' => {
                let d_off = (gap * 1.18).min(base_w * 0.30);
                paths.push(line((x0, 0.), (x0, -h), -b * 0.5));
                // Classic chalkboard doubled '\' diagonal band.
                paths.push(line((x0, -h), (xr - d_off, 0.), b * 0.4));
                paths.push(line((x0 + d_off, -h), (xr, 0.), b * 0.4));
                paths.push(line((xr, 0.), (xr, -h), b * 0.5));
            }
            'O' | 'Q' => {
                let rx = base_w * 0.49;
                let ry = h * 0.50;
                let cy = -h * 0.50;
                paths.push(freehand_loop(cx, cy, rx, ry, -0.05, 0.14, seed, 36));
                let chord_x = cx - rx + (gap * 1.08).min(rx * 0.62);
                let dy = (ry * ry - (chord_x - cx).powi(2)).max(0.).sqrt() * 0.78;
                paths.push(line((chord_x, cy - dy), (chord_x, cy + dy), b * 0.4));
                if letter == 'Q' {
                    let mut tail = quad_curve(
                        (cx + rx * 0.22, cy + ry * 0.46),
                        (cx + rx * 0.66, cy + ry * 0.88),
                        (cx + rx * 1.02, h * 0.08),
                        10,
                    );
                    tail.push((cx + rx * 1.08, h * 0.04));
                    paths.push(tail);
                }
            }
            'P' => {
                let x1 = x0 + gap;
                paths.push(line((x0, -h), (x0, 0.), -b * 0.5));
                paths.push(line((x1, -h * 0.99), (x1, -h * 0.01), -b * 0.4));
                let mut bowl =
                    quad_curve((x0, -h), (xr * 1.01, -h * 1.02), (xr * 0.96, -h * 0.72), 10);
                push_quad(&mut bowl, (xr * 0.91, -h * 0.45), (x0, -h * 0.46), 10);
                paths.push(bowl);
            }
            'R' => {
                let x1 = x0 + gap;
                paths.push(line((x0, -h), (x0, 0.), -b * 0.5));
                paths.push(line((x1, -h * 0.99), (x1, -h * 0.01), -b * 0.4));
                let mut bowl =
                    quad_curve((x0, -h), (xr * 0.98, -h * 1.02), (xr * 0.94, -h * 0.73), 10);
                push_quad(&mut bowl, (xr * 0.90, -h * 0.47), (x0, -h * 0.48), 10);
                paths.push(bowl);
                let kick_x = x1 + (xr - x1) * 0.24;
                paths.push(line((kick_x, -h * 0.48), (xr, 0.), -b * 0.6));
            }
            'S' => {
                let mut s = quad_curve(
                    (xr * 0.94, -h * 0.85),
                    (cx * 0.96, -h * 1.12),
                    (x0 + base_w * 0.12, -h * 0.82),
                    10,
                );
                push_quad(&mut s, (x0 + base_w * 0.02, -h * 0.58), (cx, -h * 0.49), 10);
                push_quad(&mut s, (xr * 1.02, -h * 0.39), (xr * 0.90, -h * 0.15), 10);
                push_quad(
                    &mut s,
                    (cx * 0.95, h * 0.10),
                    (x0 + base_w * 0.06, -h * 0.16),
                    10,
                );
                paths.push(s);
                // Parallel inner S doubling curve along the waist (never shoots outside like a $).
                let off = gap * 0.92;
                let mut s2 = quad_curve(
                    (x0 + base_w * 0.14 + off, -h * 0.78),
                    (x0 + base_w * 0.04 + off, -h * 0.59),
                    (cx + off * 0.62, -h * 0.48),
                    8,
                );
                push_quad(&mut s2, (xr * 0.92, -h * 0.36), (xr * 0.80, -h * 0.18), 8);
                paths.push(s2);
            }
            'T' => {
                let tx0 = cx - gap * 0.5;
                let tx1 = cx + gap * 0.5;
                paths.push(line((x0, -h), (xr, -h * 1.01 + wobble * 0.3), -b * 0.5));
                paths.push(line((tx0, -h), (tx0, 0.), -b * 0.4));
                paths.push(line((tx1, -h), (tx1, 0.), b * 0.4));
            }
            'U' => {
                let mut u = line((x0, -h), (x0, -h * 0.36), -b * 0.5);
                push_quad(&mut u, (x0, h * 0.06), (cx, 0.), 10);
                push_quad(&mut u, (xr, h * 0.04), (xr, -h * 0.36), 10);
                u.extend(line((xr, -h * 0.36), (xr, -h), b * 0.5).into_iter().skip(1));
                paths.push(u);
                let x1 = x0 + gap;
                let mut dbl = line((x1, -h * 0.99), (x1, -h * 0.38), -b * 0.4);
                push_quad(&mut dbl, (x1, -h * 0.06), (cx + gap * 0.08, -h * 0.02), 8);
                paths.push(dbl);
            }
            'V' => {
                let foot = (cx, 0.);
                let dx_in = (gap * 1.12).min(base_w * 0.28);
                paths.push(line((x0, -h), foot, b * 0.5));
                paths.push(line(
                    (x0 + dx_in, -h),
                    (foot.0 + dx_in * 0.48, -gap * 0.92),
                    b * 0.4,
                ));
                paths.push(line(foot, (xr, -h), -b * 0.5));
            }
            'W' => {
                let p1 = (x0 + base_w * 0.24, 0.);
                let peak = (cx, -h * 0.56);
                let p2 = (x0 + base_w * 0.76, 0.);
                let dx_in = (gap * 1.05).min(base_w * 0.20);
                paths.push(line((x0, -h), p1, b * 0.4));
                paths.push(line(
                    (x0 + dx_in, -h),
                    (p1.0 + dx_in * 0.38, -gap * 0.85),
                    b * 0.3,
                ));
                paths.push(line(p1, peak, -b * 0.3));
                paths.push(line(peak, p2, b * 0.3));
                paths.push(line(p2, (xr, -h), -b * 0.4));
            }
            'X' => {
                let d_off = (gap * 1.18).min(base_w * 0.30);
                paths.push(line((x0, -h), (xr - d_off, 0.), b * 0.4));
                paths.push(line((x0 + d_off, -h), (xr, 0.), b * 0.4));
                paths.push(line(
                    (x0 + base_w * 0.04, 0.),
                    (xr - base_w * 0.04, -h),
                    -b * 0.5,
                ));
            }
            'Y' => {
                let fork = (cx, -h * 0.46);
                let dx_in = (gap * 1.10).min(base_w * 0.28);
                paths.push(line((x0, -h), fork, b * 0.4));
                paths.push(line(
                    (x0 + dx_in, -h),
                    (fork.0 + dx_in * 0.46, fork.1 - h * 0.07),
                    b * 0.3,
                ));
                paths.push(line((xr, -h), fork, -b * 0.4));
                paths.push(line(fork, (cx, 0.), b * 0.4));
            }
            'Z' => {
                let d_off = (gap * 1.24).min(base_w * 0.32);
                paths.push(line((x0 + base_w * 0.03, -h), (xr, -h * 1.01), -b * 0.4));
                // Classic chalkboard doubled '/' diagonal band.
                paths.push(line((xr - d_off, -h), (x0, 0.), b * 0.4));
                paths.push(line((xr, -h), (x0 + d_off, 0.), b * 0.4));
                paths.push(line((x0, 0.), (xr * 0.98, -h * 0.01), b * 0.4));
            }
            _ => unreachable!(),
        }

        self.style_paths(size, w, self.axis * size, &mut paths, hand);
        self.draw_contact(thickness, w + size * 0.06, &paths, gesture)
            .map(Some)
    }
}
