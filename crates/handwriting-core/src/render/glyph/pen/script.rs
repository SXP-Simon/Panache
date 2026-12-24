//! Flowing monoline looped cursive capitals for \mathcal / \mathscr (all 26 A-Z).
//! Uses primary font nib weight and a graceful cursive right slant—zero copperplate
//! thick-thin shading or print serif pedestals.
use super::{Glyph, MathPen, push_quad, quad_curve};
use crate::{Result, render::glyph::PenGesture};

fn normalize_script(c: char) -> Option<char> {
    Some(match c {
        '𝒜' => 'A',
        'ℬ' => 'B',
        '𝒞' => 'C',
        '𝒟' => 'D',
        'ℰ' => 'E',
        'ℱ' => 'F',
        '𝒢' => 'G',
        'ℋ' => 'H',
        'ℐ' => 'I',
        '𝒥' => 'J',
        '𝒦' => 'K',
        'ℒ' => 'L',
        'ℳ' => 'M',
        '𝒩' => 'N',
        '𝒪' => 'O',
        '𝒫' => 'P',
        '𝒬' => 'Q',
        'ℛ' => 'R',
        '𝒮' => 'S',
        '𝒯' => 'T',
        '𝒰' => 'U',
        '𝒱' => 'V',
        '𝒲' => 'W',
        '𝒳' => 'X',
        '𝒴' => 'Y',
        '𝒵' => 'Z',
        _ => return None,
    })
}

impl MathPen {
    pub(in crate::render::glyph) fn script_letter(
        &self,
        c: char,
        size: f32,
        gesture: Option<PenGesture>,
    ) -> Result<Option<Glyph>> {
        let Some(letter) = normalize_script(c) else {
            return Ok(None);
        };
        let thickness = self.thickness(size);
        let h = (self.cap * size * 1.06).max(thickness * 5.0 + 5.0);
        let hand = gesture.map(|g| g.hand);
        let hv = hand.map_or(0f32, |v| [-0.02, 0.025, -0.015, 0.018][v as usize]);
        let pad = (thickness * 0.55 + 0.8).max(1.2);
        let w_unit = match letter {
            'I' | 'J' => h * 0.58,
            'M' | 'W' => h * 1.04,
            'H' | 'N' | 'A' | 'K' | 'R' => h * 0.88,
            'L' | 'F' | 'T' => h * 0.78,
            _ => h * 0.80,
        };
        let x0 = pad;
        let w = w_unit + pad * 2.;
        // Cursive right slant added cleanly before style_paths (slightly softer in Loose
        // mode so hand lean never tilts past ~22°).
        let extra_slant = if hand.is_some() { 0.07 } else { 0.13 };
        let axis = self.axis * size;
        let p = |u: f32, v: f32| {
            let y = -h * v + hv * h * (u - 0.5);
            let x = x0 + u * w_unit + (axis - y) * extra_slant;
            (x, y)
        };
        let mut paths: Vec<Vec<(f32, f32)>> = Vec::new();

        match letter {
            'A' => {
                let mut stroke = quad_curve(p(0.06, 0.08), p(0.26, 0.02), p(0.46, 0.62), 10);
                push_quad(&mut stroke, p(0.56, 0.96), p(0.64, 1.00), 8);
                push_quad(&mut stroke, p(0.72, 0.62), p(0.74, 0.12), 10);
                push_quad(&mut stroke, p(0.76, -0.02), p(0.96, 0.08), 6);
                paths.push(stroke);
                paths.push(quad_curve(p(0.26, 0.34), p(0.52, 0.42), p(0.84, 0.36), 8));
            }
            'B' => {
                let mut stem = quad_curve(p(0.16, 0.90), p(0.28, 1.02), p(0.32, 0.78), 8);
                push_quad(&mut stem, p(0.22, 0.34), p(0.10, 0.00), 10);
                paths.push(stem);
                let mut loops = quad_curve(p(0.22, 0.88), p(0.58, 1.04), p(0.82, 0.82), 10);
                push_quad(&mut loops, p(0.82, 0.58), p(0.38, 0.52), 10);
                push_quad(&mut loops, p(0.92, 0.48), p(0.86, 0.18), 10);
                push_quad(&mut loops, p(0.66, -0.03), p(0.20, 0.06), 10);
                paths.push(loops);
            }
            'C' => {
                let mut s = quad_curve(p(0.88, 0.78), p(0.86, 1.04), p(0.48, 0.96), 10);
                push_quad(&mut s, p(0.06, 0.82), p(0.10, 0.38), 12);
                push_quad(&mut s, p(0.14, -0.04), p(0.56, 0.00), 10);
                push_quad(&mut s, p(0.82, 0.04), p(0.94, 0.22), 8);
                paths.push(s);
            }
            'D' => {
                let mut stem = quad_curve(p(0.26, 0.92), p(0.28, 0.46), p(0.18, 0.02), 10);
                push_quad(&mut stem, p(0.04, 0.00), p(0.12, 0.12), 6);
                paths.push(stem);
                let mut bowl = quad_curve(p(0.06, 0.82), p(0.34, 1.06), p(0.76, 0.86), 10);
                push_quad(&mut bowl, p(1.02, 0.58), p(0.82, 0.18), 12);
                push_quad(&mut bowl, p(0.60, -0.04), p(0.10, 0.04), 10);
                paths.push(bowl);
            }
            'E' => {
                // Classic looped cursive backwards-3 E.
                let mut s = quad_curve(p(0.86, 0.84), p(0.82, 1.04), p(0.46, 0.96), 10);
                push_quad(&mut s, p(0.14, 0.86), p(0.28, 0.58), 10);
                push_quad(&mut s, p(0.48, 0.46), p(0.66, 0.54), 8);
                push_quad(&mut s, p(0.44, 0.62), p(0.18, 0.42), 8);
                push_quad(&mut s, p(0.02, 0.18), p(0.28, 0.02), 10);
                push_quad(&mut s, p(0.64, -0.04), p(0.92, 0.18), 8);
                paths.push(s);
            }
            'F' => {
                // Flowing wavy canopy + curved spine + lively middle crossbar.
                let mut top = quad_curve(p(0.08, 0.78), p(0.24, 1.04), p(0.56, 0.92), 10);
                push_quad(&mut top, p(0.82, 0.84), p(0.98, 0.98), 8);
                paths.push(top);
                let mut stem = quad_curve(p(0.48, 0.90), p(0.40, 0.44), p(0.30, 0.08), 10);
                push_quad(&mut stem, p(0.22, -0.04), p(0.08, 0.10), 7);
                paths.push(stem);
                paths.push(quad_curve(p(0.24, 0.50), p(0.48, 0.56), p(0.76, 0.48), 8));
            }
            'G' => {
                let mut g = quad_curve(p(0.86, 0.82), p(0.80, 1.06), p(0.44, 0.96), 10);
                push_quad(&mut g, p(0.04, 0.78), p(0.12, 0.30), 12);
                push_quad(&mut g, p(0.20, -0.04), p(0.62, 0.04), 10);
                push_quad(&mut g, p(0.86, 0.18), p(0.78, 0.44), 8);
                push_quad(&mut g, p(0.66, 0.52), p(0.48, 0.44), 6);
                push_quad(&mut g, p(0.60, 0.20), p(0.62, -0.22), 10);
                push_quad(&mut g, p(0.48, -0.44), p(0.22, -0.26), 8);
                paths.push(g);
            }
            'H' => {
                let mut left = quad_curve(p(0.04, 0.80), p(0.16, 1.02), p(0.32, 0.90), 8);
                push_quad(&mut left, p(0.28, 0.46), p(0.14, 0.06), 10);
                push_quad(&mut left, p(0.08, -0.02), p(0.26, 0.02), 6);
                paths.push(left);
                let mut right = quad_curve(p(0.62, 0.88), p(0.76, 1.02), p(0.82, 0.84), 8);
                push_quad(&mut right, p(0.74, 0.42), p(0.68, 0.06), 10);
                push_quad(&mut right, p(0.74, -0.02), p(0.94, 0.08), 6);
                paths.push(right);
                // Airy looped crossbar tying both stems together.
                let mut bar = quad_curve(p(0.16, 0.44), p(0.34, 0.62), p(0.56, 0.48), 8);
                push_quad(&mut bar, p(0.76, 0.36), p(0.92, 0.48), 8);
                paths.push(bar);
            }
            'I' => {
                let mut i_s = quad_curve(p(0.14, 0.82), p(0.38, 1.04), p(0.76, 0.94), 10);
                push_quad(&mut i_s, p(0.54, 0.54), p(0.42, 0.14), 10);
                push_quad(&mut i_s, p(0.34, -0.04), p(0.12, 0.12), 8);
                push_quad(&mut i_s, p(0.34, -0.02), p(0.78, 0.04), 8);
                paths.push(i_s);
            }
            'J' => {
                let mut j = quad_curve(p(0.18, 0.82), p(0.46, 1.04), p(0.82, 0.94), 10);
                push_quad(&mut j, p(0.66, 0.48), p(0.52, -0.14), 12);
                push_quad(&mut j, p(0.42, -0.44), p(0.18, -0.30), 8);
                push_quad(&mut j, p(0.08, -0.16), p(0.36, -0.02), 8);
                paths.push(j);
            }
            'K' => {
                let mut left = quad_curve(p(0.06, 0.82), p(0.18, 1.02), p(0.30, 0.88), 8);
                push_quad(&mut left, p(0.24, 0.44), p(0.14, 0.02), 10);
                paths.push(left);
                let mut right = quad_curve(p(0.86, 0.94), p(0.56, 0.66), p(0.28, 0.48), 10);
                push_quad(&mut right, p(0.58, 0.42), p(0.74, 0.10), 10);
                push_quad(&mut right, p(0.82, -0.02), p(0.98, 0.12), 6);
                paths.push(right);
            }
            'L' => {
                // Iconic physicist's monoline cursive Lagrangian/Laplace L:
                // steep entry rising to a narrow right-leaning upper eye (never a wide '2' hook),
                // straight flowing down-left spine -> crisp small heel loop -> low wavy base tail.
                let mut l = quad_curve(p(0.32, 0.70), p(0.48, 0.86), p(0.60, 0.99), 8);
                push_quad(&mut l, p(0.58, 1.06), p(0.44, 1.02), 7);
                push_quad(&mut l, p(0.35, 0.92), p(0.31, 0.56), 9);
                push_quad(&mut l, p(0.28, 0.28), p(0.20, 0.04), 8);
                push_quad(&mut l, p(0.14, -0.04), p(0.06, 0.06), 6);
                push_quad(&mut l, p(0.08, 0.20), p(0.26, 0.14), 7);
                push_quad(&mut l, p(0.50, 0.04), p(0.76, -0.01), 8);
                push_quad(&mut l, p(0.90, 0.02), p(0.98, 0.14), 6);
                paths.push(l);
            }
            'M' => {
                let mut m = quad_curve(p(0.02, 0.78), p(0.12, 1.02), p(0.24, 0.86), 8);
                push_quad(&mut m, p(0.16, 0.44), p(0.08, 0.02), 10);
                push_quad(&mut m, p(0.22, 0.62), p(0.44, 0.94), 10);
                push_quad(&mut m, p(0.56, 0.82), p(0.48, 0.18), 10);
                push_quad(&mut m, p(0.62, 0.68), p(0.80, 0.96), 10);
                push_quad(&mut m, p(0.88, 0.72), p(0.84, 0.12), 10);
                push_quad(&mut m, p(0.86, 0.00), p(0.99, 0.10), 6);
                paths.push(m);
            }
            'N' => {
                let mut n = quad_curve(p(0.04, 0.76), p(0.16, 1.02), p(0.28, 0.84), 8);
                push_quad(&mut n, p(0.20, 0.40), p(0.12, 0.02), 10);
                push_quad(&mut n, p(0.28, 0.70), p(0.44, 0.96), 10);
                push_quad(&mut n, p(0.56, 0.44), p(0.66, 0.04), 10);
                push_quad(&mut n, p(0.76, 0.02), p(0.88, 0.94), 10);
                paths.push(n);
            }
            'O' => {
                // Slightly open cursive swirl O with subtle inner top-right curl.
                let mut o = quad_curve(p(0.64, 0.92), p(0.28, 1.06), p(0.12, 0.66), 10);
                push_quad(&mut o, p(0.00, 0.18), p(0.38, 0.00), 12);
                push_quad(&mut o, p(0.82, -0.02), p(0.88, 0.48), 12);
                push_quad(&mut o, p(0.90, 0.92), p(0.58, 0.98), 10);
                push_quad(&mut o, p(0.42, 0.94), p(0.48, 0.76), 7);
                paths.push(o);
            }
            'P' => {
                let mut stem = quad_curve(p(0.12, 0.82), p(0.24, 1.02), p(0.32, 0.84), 8);
                push_quad(&mut stem, p(0.26, 0.40), p(0.16, 0.02), 10);
                push_quad(&mut stem, p(0.12, -0.02), p(0.06, 0.08), 5);
                paths.push(stem);
                let mut bowl = quad_curve(p(0.16, 0.84), p(0.54, 1.06), p(0.84, 0.86), 10);
                push_quad(&mut bowl, p(0.96, 0.60), p(0.72, 0.44), 10);
                push_quad(&mut bowl, p(0.48, 0.36), p(0.26, 0.46), 8);
                paths.push(bowl);
            }
            'Q' => {
                let mut o = quad_curve(p(0.62, 0.92), p(0.26, 1.06), p(0.12, 0.66), 10);
                push_quad(&mut o, p(0.02, 0.18), p(0.38, 0.00), 12);
                push_quad(&mut o, p(0.82, -0.02), p(0.86, 0.48), 12);
                push_quad(&mut o, p(0.88, 0.92), p(0.56, 0.96), 10);
                paths.push(o);
                let mut tail = quad_curve(p(0.38, 0.16), p(0.62, -0.08), p(0.86, -0.06), 8);
                push_quad(&mut tail, p(0.94, -0.04), p(1.00, 0.10), 6);
                paths.push(tail);
            }
            'R' => {
                let mut stem = quad_curve(p(0.10, 0.82), p(0.22, 1.02), p(0.30, 0.84), 8);
                push_quad(&mut stem, p(0.22, 0.40), p(0.12, 0.00), 10);
                paths.push(stem);
                let mut right = quad_curve(p(0.16, 0.84), p(0.54, 1.06), p(0.84, 0.84), 10);
                push_quad(&mut right, p(0.92, 0.58), p(0.50, 0.48), 10);
                push_quad(&mut right, p(0.26, 0.46), p(0.58, 0.34), 8);
                push_quad(&mut right, p(0.76, 0.16), p(0.80, 0.02), 8);
                push_quad(&mut right, p(0.86, -0.02), p(0.98, 0.10), 6);
                paths.push(right);
            }
            'S' => {
                let mut s = quad_curve(p(0.84, 0.82), p(0.80, 1.06), p(0.46, 0.94), 10);
                push_quad(&mut s, p(0.20, 0.78), p(0.38, 0.54), 10);
                push_quad(&mut s, p(0.78, 0.36), p(0.76, 0.10), 10);
                push_quad(&mut s, p(0.56, -0.04), p(0.16, 0.04), 10);
                push_quad(&mut s, p(0.06, 0.14), p(0.16, 0.28), 6);
                paths.push(s);
            }
            'T' => {
                let mut top = quad_curve(p(0.06, 0.78), p(0.22, 1.04), p(0.54, 0.92), 10);
                push_quad(&mut top, p(0.84, 0.84), p(0.98, 0.98), 8);
                paths.push(top);
                let mut stem = quad_curve(p(0.52, 0.90), p(0.42, 0.44), p(0.32, 0.08), 10);
                push_quad(&mut stem, p(0.24, -0.04), p(0.10, 0.10), 7);
                paths.push(stem);
            }
            'U' => {
                let mut u = quad_curve(p(0.06, 0.80), p(0.18, 1.02), p(0.30, 0.84), 8);
                push_quad(&mut u, p(0.16, 0.34), p(0.24, 0.04), 10);
                push_quad(&mut u, p(0.42, -0.04), p(0.74, 0.26), 10);
                push_quad(&mut u, p(0.84, 0.62), p(0.88, 0.96), 8);
                push_quad(&mut u, p(0.78, 0.44), p(0.76, 0.06), 8);
                push_quad(&mut u, p(0.80, -0.02), p(0.96, 0.08), 6);
                paths.push(u);
            }
            'V' => {
                let mut v = quad_curve(p(0.04, 0.78), p(0.16, 1.02), p(0.26, 0.82), 8);
                push_quad(&mut v, p(0.34, 0.34), p(0.42, 0.00), 10);
                push_quad(&mut v, p(0.68, 0.40), p(0.84, 0.92), 10);
                push_quad(&mut v, p(0.92, 1.02), p(0.98, 0.86), 6);
                paths.push(v);
            }
            'W' => {
                let mut ww = quad_curve(p(0.02, 0.78), p(0.12, 1.02), p(0.20, 0.82), 7);
                push_quad(&mut ww, p(0.22, 0.34), p(0.28, 0.00), 9);
                push_quad(&mut ww, p(0.44, 0.40), p(0.54, 0.78), 9);
                push_quad(&mut ww, p(0.58, 0.36), p(0.66, 0.00), 9);
                push_quad(&mut ww, p(0.82, 0.42), p(0.92, 0.92), 9);
                push_quad(&mut ww, p(0.96, 1.02), p(1.00, 0.84), 6);
                paths.push(ww);
            }
            'X' => {
                let mut d1 = quad_curve(p(0.10, 0.82), p(0.26, 1.02), p(0.42, 0.82), 8);
                push_quad(&mut d1, p(0.54, 0.44), p(0.68, 0.06), 10);
                push_quad(&mut d1, p(0.76, -0.02), p(0.94, 0.12), 6);
                paths.push(d1);
                let mut d2 = quad_curve(p(0.88, 0.94), p(0.52, 0.50), p(0.12, 0.04), 12);
                push_quad(&mut d2, p(0.04, 0.00), p(0.14, 0.14), 6);
                paths.push(d2);
            }
            'Y' => {
                let mut y = quad_curve(p(0.06, 0.78), p(0.18, 1.02), p(0.28, 0.82), 8);
                push_quad(&mut y, p(0.20, 0.28), p(0.38, 0.04), 10);
                push_quad(&mut y, p(0.62, 0.02), p(0.82, 0.96), 12);
                push_quad(&mut y, p(0.70, 0.36), p(0.56, -0.26), 12);
                push_quad(&mut y, p(0.46, -0.46), p(0.22, -0.32), 8);
                push_quad(&mut y, p(0.14, -0.18), p(0.48, -0.02), 8);
                paths.push(y);
            }
            'Z' => {
                let mut z = quad_curve(p(0.10, 0.80), p(0.34, 1.04), p(0.60, 0.90), 8);
                push_quad(&mut z, p(0.82, 0.82), p(0.90, 0.96), 8);
                push_quad(&mut z, p(0.54, 0.52), p(0.14, 0.04), 12);
                push_quad(&mut z, p(0.42, 0.12), p(0.72, 0.00), 8);
                push_quad(&mut z, p(0.88, -0.02), p(0.96, 0.16), 6);
                paths.push(z);
                paths.push(quad_curve(p(0.28, 0.48), p(0.50, 0.52), p(0.72, 0.48), 6));
            }
            _ => unreachable!(),
        }

        self.style_paths(size, w, axis, &mut paths, hand);
        self.draw_contact(thickness, w + size * 0.06, &paths, gesture)
            .map(Some)
    }
}
