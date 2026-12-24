//! Authentic single-pen human handwritten Fraktur (\mathfrak) letters (all 52 A-Z, a-z).
//! Inspired by Sütterlin / simplified angular mathematician handwriting: monoline strokes
//! at the primary font's nib width with crisp roofed gables and diamond-angled bowls—
//! zero Gutenberg broad-nib ribbons, quadrata diamonds, or woodcut split serifs.
use super::{Glyph, MathPen, push_quad, quad_curve};
use crate::{Result, render::glyph::PenGesture};

fn normalize_fraktur(c: char) -> Option<char> {
    Some(match c {
        '𝔄' => 'A',
        '𝔅' => 'B',
        'ℭ' => 'C',
        '𝔇' => 'D',
        '𝔈' => 'E',
        '𝔉' => 'F',
        '𝔊' => 'G',
        'ℌ' => 'H',
        'ℑ' => 'I',
        '𝔍' => 'J',
        '𝔎' => 'K',
        '𝔏' => 'L',
        '𝔐' => 'M',
        '𝔑' => 'N',
        '𝔒' => 'O',
        '𝔓' => 'P',
        '𝔔' => 'Q',
        'ℜ' => 'R',
        '𝔖' => 'S',
        '𝔗' => 'T',
        '𝔘' => 'U',
        '𝔙' => 'V',
        '𝔚' => 'W',
        '𝔛' => 'X',
        '𝔜' => 'Y',
        'ℨ' => 'Z',
        '𝔞' => 'a',
        '𝔟' => 'b',
        '𝔠' => 'c',
        '𝔡' => 'd',
        '𝔢' => 'e',
        '𝔣' => 'f',
        '𝔤' => 'g',
        '𝔥' => 'h',
        '𝔦' => 'i',
        '𝔧' => 'j',
        '𝔨' => 'k',
        '𝔩' => 'l',
        '𝔪' => 'm',
        '𝔫' => 'n',
        '𝔬' => 'o',
        '𝔭' => 'p',
        '𝔮' => 'q',
        '𝔯' => 'r',
        '𝔰' => 's',
        '𝔱' => 't',
        '𝔲' => 'u',
        '𝔳' => 'v',
        '𝔴' => 'w',
        '𝔵' => 'x',
        '𝔶' => 'y',
        '𝔷' => 'z',
        _ => return None,
    })
}

/// Draw a softly-turned polyline through angular landmarks (preserves sharp
/// handwritten Fraktur gables while avoiding razor CAD miter joints).
fn angular(points: &[(f32, f32)]) -> Vec<(f32, f32)> {
    if points.len() <= 2 {
        return points.to_vec();
    }
    let mut out = vec![points[0]];
    for i in 1..points.len() - 1 {
        let prev = points[i - 1];
        let curr = points[i];
        let next = points[i + 1];
        let frac = 0.065_f32;
        let p_in = (
            curr.0 + (prev.0 - curr.0) * frac,
            curr.1 + (prev.1 - curr.1) * frac,
        );
        let p_out = (
            curr.0 + (next.0 - curr.0) * frac,
            curr.1 + (next.1 - curr.1) * frac,
        );
        out.push(p_in);
        push_quad(&mut out, curr, p_out, 3);
    }
    out.push(*points.last().unwrap());
    out
}

impl MathPen {
    pub(in crate::render::glyph) fn fraktur(
        &self,
        c: char,
        size: f32,
        gesture: Option<PenGesture>,
    ) -> Result<Option<Glyph>> {
        let Some(letter) = normalize_fraktur(c) else {
            return Ok(None);
        };
        let thickness = self.thickness(size);
        let cap = (self.cap * size * 1.03).max(thickness * 5.0 + 5.0);
        let xh = (self.height * size * 1.04).max((thickness * 3.6 + 3.6).min(cap * 0.78));
        let desc = (xh * 0.56).max(thickness * 2.0 + 2.5);
        let hand = gesture.map(|g| g.hand);
        let hv = hand.map_or(0f32, |v| [-0.022, 0.026, -0.014, 0.020][v as usize]);
        let pad = (thickness * 0.55 + 0.7).max(1.0);
        let w_unit = match letter {
            'i' | 'j' => xh * 0.42,
            'l' | 't' | 'f' => xh * 0.54,
            's' => xh * 0.56,
            'r' | 'c' | 'e' => xh * 0.64,
            'm' | 'w' => xh * 1.16,
            'I' | 'J' => cap * 0.64,
            'M' | 'W' => cap * 0.94,
            'A'..='Z' => cap * 0.76,
            _ => xh * 0.76,
        }
        .max(thickness * 3.0 + 3.5);
        let x0 = pad;
        let xr = pad + w_unit;
        let w = xr + pad;
        let p = |u: f32, y: f32| (x0 + u * w_unit, y + hv * xh * (u - 0.5));
        let mut paths: Vec<Vec<(f32, f32)>> = Vec::new();

        match letter {
            // === Lowercase: angular roofed gables & lozenge bowls ===
            'a' => {
                // Crisp angular Fraktur a: peaked roof shoulder + straight right stem with flick
                // + faceted diamond left belly (unmistakably distinct from smooth Latin italic a).
                paths.push(angular(&[
                    p(0.14, -xh * 0.72),
                    p(0.46, -xh * 1.01),
                    p(0.84, -xh * 0.74),
                    p(0.82, -xh * 0.14),
                    p(0.99, -xh * 0.02),
                ]));
                paths.push(angular(&[
                    p(0.82, -xh * 0.60),
                    p(0.32, -xh * 0.56),
                    p(0.06, -xh * 0.24),
                    p(0.30, xh * 0.02),
                    p(0.56, -xh * 0.02),
                    p(0.82, -xh * 0.20),
                ]));
            }
            'b' => {
                paths.push(angular(&[
                    p(0.06, -cap * 0.86),
                    p(0.24, -cap),
                    p(0.24, -xh * 0.06),
                    p(0.14, 0.0),
                ]));
                paths.push(angular(&[
                    p(0.24, -xh * 0.78),
                    p(0.62, -xh * 0.98),
                    p(0.94, -xh * 0.56),
                    p(0.80, -xh * 0.12),
                    p(0.44, 0.02 * xh),
                    p(0.22, -xh * 0.18),
                ]));
            }
            'c' => {
                // Faceted gothic c with sharp diamond hood tick.
                paths.push(angular(&[
                    p(0.94, -xh * 0.72),
                    p(0.58, -xh * 1.00),
                    p(0.16, -xh * 0.74),
                    p(0.16, -xh * 0.18),
                    p(0.46, xh * 0.02),
                    p(0.96, -xh * 0.26),
                ]));
                paths.push(angular(&[p(0.94, -xh * 0.72), p(0.76, -xh * 0.60)]));
            }
            'd' => {
                // Angular lower lozenge + tall left-arching ascender hook.
                paths.push(angular(&[
                    p(0.76, -xh * 0.78),
                    p(0.42, -xh * 0.98),
                    p(0.08, -xh * 0.52),
                    p(0.28, xh * 0.01),
                    p(0.72, -xh * 0.12),
                    p(0.88, -xh * 0.56),
                    p(0.70, -cap * 0.86),
                    p(0.32, -cap * 0.99),
                    p(0.10, -cap * 0.80),
                ]));
            }
            'e' => {
                paths.push(angular(&[
                    p(0.88, -xh * 0.78),
                    p(0.52, -xh * 0.99),
                    p(0.10, -xh * 0.68),
                    p(0.14, -xh * 0.16),
                    p(0.48, xh * 0.01),
                    p(0.94, -xh * 0.24),
                ]));
                // Crisp angled Fraktur internal crossbar.
                paths.push(angular(&[p(0.14, -xh * 0.44), p(0.84, -xh * 0.72)]));
            }
            'f' => {
                paths.push(angular(&[
                    p(0.96, -cap * 0.84),
                    p(0.68, -cap),
                    p(0.42, -cap * 0.78),
                    p(0.38, desc * 0.45),
                    p(0.18, desc * 0.55),
                ]));
                paths.push(angular(&[p(0.12, -xh * 0.90), p(0.84, -xh * 0.92)]));
            }
            'g' => {
                // Angular diamond bowl + straight right descender curving into narrow left hook.
                paths.push(angular(&[
                    p(0.86, -xh * 0.78),
                    p(0.48, -xh * 0.99),
                    p(0.10, -xh * 0.54),
                    p(0.28, -xh * 0.06),
                    p(0.64, xh * 0.01),
                    p(0.86, -xh * 0.28),
                ]));
                let mut stem = angular(&[
                    p(0.86, -xh * 0.90),
                    p(0.82, desc * 0.58),
                    p(0.52, desc * 0.86),
                ]);
                push_quad(&mut stem, p(0.18, desc * 0.78), p(0.18, desc * 0.42), 8);
                push_quad(&mut stem, p(0.24, desc * 0.24), p(0.44, desc * 0.30), 6);
                paths.push(stem);
            }
            'h' => {
                // Tall left stem + angular gable + slight descender tail flicking left.
                paths.push(angular(&[
                    p(0.06, -cap * 0.84),
                    p(0.24, -cap),
                    p(0.22, -xh * 0.08),
                    p(0.08, 0.0),
                ]));
                let mut arch = angular(&[
                    p(0.23, -xh * 0.74),
                    p(0.58, -xh * 0.99),
                    p(0.88, -xh * 0.72),
                    p(0.82, desc * 0.38),
                ]);
                push_quad(&mut arch, p(0.68, desc * 0.66), p(0.44, desc * 0.46), 7);
                paths.push(arch);
            }
            'i' => {
                paths.push(angular(&[
                    p(0.18, -xh * 0.74),
                    p(0.48, -xh * 0.98),
                    p(0.48, -xh * 0.14),
                    p(0.84, 0.0),
                ]));
                paths.push(angular(&[p(0.42, -xh * 1.24), p(0.64, -xh * 1.38)]));
            }
            'j' => {
                paths.push(angular(&[
                    p(0.22, -xh * 0.74),
                    p(0.58, -xh * 0.98),
                    p(0.56, desc * 0.62),
                    p(0.22, desc * 0.88),
                    p(0.08, desc * 0.62),
                ]));
                paths.push(angular(&[p(0.48, -xh * 1.24), p(0.70, -xh * 1.38)]));
            }
            'k' => {
                paths.push(angular(&[
                    p(0.06, -cap * 0.84),
                    p(0.24, -cap),
                    p(0.24, -xh * 0.08),
                    p(0.12, 0.0),
                ]));
                paths.push(angular(&[
                    p(0.24, -xh * 0.70),
                    p(0.72, -cap * 0.88),
                    p(0.86, -xh * 0.72),
                    p(0.32, -xh * 0.46),
                    p(0.64, -xh * 0.12),
                    p(0.94, 0.0),
                ]));
            }
            'l' => {
                // Tall slender stem with crisp top-left angular crook and foot tick.
                paths.push(angular(&[
                    p(0.16, -cap * 0.80),
                    p(0.44, -cap),
                    p(0.48, -xh * 0.12),
                    p(0.88, 0.0),
                ]));
            }
            'm' => {
                // Crisp sawtooth angular Fraktur m: entry spike + three vertical pickets + V-cusp gables.
                paths.push(angular(&[
                    p(0.01, -xh * 0.76),
                    p(0.14, -xh * 1.00),
                    p(0.14, -xh * 0.06),
                    p(0.04, 0.02 * xh),
                ]));
                paths.push(angular(&[
                    p(0.14, -xh * 0.72),
                    p(0.36, -xh * 1.00),
                    p(0.50, -xh * 0.74),
                    p(0.49, -xh * 0.06),
                    p(0.40, 0.02 * xh),
                ]));
                paths.push(angular(&[
                    p(0.50, -xh * 0.72),
                    p(0.72, -xh * 1.00),
                    p(0.86, -xh * 0.74),
                    p(0.84, -xh * 0.12),
                    p(1.00, 0.01 * xh),
                ]));
            }
            'n' => {
                paths.push(angular(&[
                    p(0.02, -xh * 0.76),
                    p(0.20, -xh * 1.00),
                    p(0.20, -xh * 0.06),
                    p(0.06, 0.02 * xh),
                ]));
                paths.push(angular(&[
                    p(0.20, -xh * 0.72),
                    p(0.54, -xh * 1.00),
                    p(0.80, -xh * 0.74),
                    p(0.78, -xh * 0.12),
                    p(0.99, 0.01 * xh),
                ]));
            }
            'o' => {
                // Sharp hexagonal/diamond Fraktur o (never a round Latin oval).
                paths.push(angular(&[
                    p(0.49, -xh * 1.01),
                    p(0.90, -xh * 0.70),
                    p(0.86, -xh * 0.24),
                    p(0.49, xh * 0.02),
                    p(0.11, -xh * 0.26),
                    p(0.14, -xh * 0.72),
                    p(0.49, -xh * 1.01),
                ]));
            }
            'p' => {
                // Prime-ideal Fraktur p: sharp diagonal entry tick crossing the straight descender
                // + faceted diamond bowl with tucked bottom angle.
                paths.push(angular(&[
                    p(0.02, -xh * 0.72),
                    p(0.26, -xh * 1.02),
                    p(0.23, desc * 0.88),
                    p(0.06, desc * 0.74),
                ]));
                paths.push(angular(&[
                    p(0.24, -xh * 0.78),
                    p(0.60, -xh * 1.00),
                    p(0.94, -xh * 0.62),
                    p(0.84, -xh * 0.18),
                    p(0.46, xh * 0.02),
                    p(0.23, -xh * 0.18),
                ]));
            }
            'q' => {
                // Faceted angular diamond bowl + straight right descender ending in crisp rightward V-flick.
                paths.push(angular(&[
                    p(0.78, -xh * 0.78),
                    p(0.40, -xh * 1.00),
                    p(0.06, -xh * 0.56),
                    p(0.18, -xh * 0.14),
                    p(0.50, xh * 0.02),
                    p(0.78, -xh * 0.24),
                ]));
                paths.push(angular(&[
                    p(0.78, -xh * 0.98),
                    p(0.76, desc * 0.88),
                    p(0.98, desc * 0.70),
                ]));
            }
            'r' => {
                paths.push(angular(&[
                    p(0.06, -xh * 0.76),
                    p(0.26, -xh * 0.98),
                    p(0.26, -xh * 0.04),
                    p(0.12, 0.0),
                ]));
                paths.push(angular(&[
                    p(0.26, -xh * 0.74),
                    p(0.62, -xh * 0.99),
                    p(0.90, -xh * 0.80),
                    p(0.82, -xh * 0.56),
                ]));
            }
            's' => {
                // Slender angular blackletter s (lower height & tighter belly than capital 𝔖, never '$').
                let mut s = angular(&[
                    p(0.88, -xh * 0.88),
                    p(0.54, -xh * 1.12),
                    p(0.14, -xh * 0.82),
                    p(0.16, -xh * 0.56),
                    p(0.82, -xh * 0.36),
                ]);
                push_quad(&mut s, p(0.88, -xh * 0.12), p(0.44, xh * 0.02), 6);
                push_quad(&mut s, p(0.08, -xh * 0.04), p(0.14, -xh * 0.26), 5);
                paths.push(s);
            }
            't' => {
                paths.push(angular(&[
                    p(0.44, -cap * 0.88),
                    p(0.42, -xh * 0.12),
                    p(0.72, xh * 0.01),
                    p(0.94, -xh * 0.20),
                ]));
                paths.push(angular(&[p(0.10, -xh * 0.88), p(0.88, -xh * 0.92)]));
            }
            'u' => {
                // Angular Fraktur/Sütterlin u: crisp double-V trough + right exit flick + small u-bow.
                paths.push(angular(&[
                    p(0.02, -xh * 0.78),
                    p(0.20, -xh * 0.99),
                    p(0.18, -xh * 0.16),
                    p(0.46, xh * 0.02),
                    p(0.80, -xh * 0.24),
                ]));
                paths.push(angular(&[
                    p(0.80, -xh * 0.98),
                    p(0.78, -xh * 0.12),
                    p(1.00, 0.01 * xh),
                ]));
                // Subtle Sütterlin crescent bow distinguishing 𝔲 immediately from plain italic u in 𝔰𝔲(2).
                paths.push(quad_curve(
                    p(0.26, -xh * 1.24),
                    p(0.50, -xh * 1.06),
                    p(0.76, -xh * 1.24),
                    7,
                ));
            }
            'v' => {
                paths.push(angular(&[
                    p(0.06, -xh * 0.76),
                    p(0.24, -xh * 0.98),
                    p(0.24, -xh * 0.24),
                    p(0.48, xh * 0.01),
                    p(0.86, -xh * 0.34),
                    p(0.84, -xh * 0.78),
                    p(0.56, -xh * 0.96),
                ]));
            }
            'w' => {
                paths.push(angular(&[
                    p(0.02, -xh * 0.76),
                    p(0.14, -xh * 0.98),
                    p(0.14, -xh * 0.20),
                    p(0.32, xh * 0.01),
                    p(0.52, -xh * 0.26),
                ]));
                paths.push(angular(&[
                    p(0.52, -xh * 0.96),
                    p(0.52, -xh * 0.20),
                    p(0.70, xh * 0.01),
                    p(0.92, -xh * 0.30),
                    p(0.90, -xh * 0.78),
                    p(0.70, -xh * 0.95),
                ]));
            }
            'x' => {
                paths.push(angular(&[
                    p(0.10, -xh * 0.78),
                    p(0.32, -xh * 0.96),
                    p(0.78, -xh * 0.08),
                    p(0.96, -xh * 0.22),
                ]));
                let mut cross =
                    angular(&[p(0.88, -xh * 0.88), p(0.24, -xh * 0.14), p(0.10, xh * 0.10)]);
                push_quad(&mut cross, p(0.08, xh * 0.30), p(0.34, xh * 0.20), 6);
                paths.push(cross);
            }
            'y' => {
                paths.push(angular(&[
                    p(0.06, -xh * 0.76),
                    p(0.24, -xh * 0.96),
                    p(0.22, -xh * 0.22),
                    p(0.48, xh * 0.01),
                    p(0.82, -xh * 0.24),
                ]));
                let mut stem = angular(&[
                    p(0.82, -xh * 0.96),
                    p(0.78, desc * 0.62),
                    p(0.48, desc * 0.88),
                ]);
                push_quad(&mut stem, p(0.16, desc * 0.76), p(0.18, desc * 0.40), 8);
                paths.push(stem);
            }
            'z' => {
                paths.push(angular(&[
                    p(0.10, -xh * 0.78),
                    p(0.36, -xh * 0.98),
                    p(0.88, -xh * 0.92),
                    p(0.20, -xh * 0.38),
                    p(0.82, -xh * 0.28),
                    p(0.86, desc * 0.24),
                    p(0.48, desc * 0.60),
                    p(0.10, desc * 0.32),
                ]));
            }

            // === Uppercase: graceful monoline scrolled/angular capitals ===
            // Never use inner vertical doubling lines (reserved for \mathbb).
            'A' => {
                let mut arch = quad_curve(
                    p(0.08, -cap * 0.20),
                    p(-0.04, -cap * 0.74),
                    p(0.38, -cap * 0.96),
                    10,
                );
                arch.extend(angular(&[
                    p(0.38, -cap * 0.96),
                    p(0.76, -cap * 0.84),
                    p(0.78, -cap * 0.08),
                    p(0.96, 0.0),
                ]));
                paths.push(arch);
                paths.push(angular(&[
                    p(0.16, -cap * 0.02),
                    p(0.30, -cap * 0.38),
                    p(0.76, -cap * 0.48),
                ]));
                paths.push(angular(&[p(0.10, -cap * 0.42), p(0.42, -cap * 0.44)]));
            }
            'B' => {
                paths.push(angular(&[
                    p(0.08, -cap * 0.82),
                    p(0.28, -cap),
                    p(0.26, -cap * 0.06),
                    p(0.10, 0.0),
                ]));
                paths.push(angular(&[
                    p(0.26, -cap * 0.92),
                    p(0.72, -cap * 0.99),
                    p(0.84, -cap * 0.72),
                    p(0.30, -cap * 0.52),
                    p(0.92, -cap * 0.30),
                    p(0.72, 0.02 * cap),
                    p(0.22, -cap * 0.04),
                ]));
            }
            'C' => {
                // Crisp angular roof-overhang Fraktur C with short downward hood finial (distinct from 𝔈).
                paths.push(angular(&[
                    p(0.92, -cap * 0.72),
                    p(0.58, -cap * 1.00),
                    p(0.16, -cap * 0.76),
                    p(0.12, -cap * 0.16),
                    p(0.48, cap * 0.01),
                    p(0.96, -cap * 0.24),
                ]));
                paths.push(angular(&[p(0.92, -cap * 0.72), p(0.84, -cap * 0.56)]));
                paths.push(angular(&[p(0.16, -cap * 0.76), p(0.28, -cap * 0.64)]));
            }
            'D' => {
                // Sweeping peaked hood + broad angular bowl + curled bottom-left tail (no inner bar).
                let mut d = quad_curve(
                    p(0.08, -cap * 0.78),
                    p(0.24, -cap * 1.04),
                    p(0.62, -cap * 0.94),
                    10,
                );
                push_quad(&mut d, p(0.98, -cap * 0.76), p(0.92, -cap * 0.30), 10);
                push_quad(&mut d, p(0.84, cap * 0.02), p(0.38, cap * 0.00), 10);
                push_quad(&mut d, p(0.08, -cap * 0.04), p(0.18, -cap * 0.26), 8);
                paths.push(d);
                paths.push(quad_curve(
                    p(0.30, -cap * 0.92),
                    p(0.36, -cap * 0.52),
                    p(0.18, -cap * 0.06),
                    8,
                ));
            }
            'E' => {
                paths.push(angular(&[
                    p(0.90, -cap * 0.76),
                    p(0.58, -cap),
                    p(0.12, -cap * 0.78),
                    p(0.14, -cap * 0.14),
                    p(0.50, cap * 0.01),
                    p(0.94, -cap * 0.20),
                ]));
                paths.push(angular(&[p(0.16, -cap * 0.48), p(0.76, -cap * 0.52)]));
            }
            'F' => {
                // Sweeping wavy canopy + curved spine with curled foot + crisp short crossbar.
                let mut top = quad_curve(
                    p(0.06, -cap * 0.76),
                    p(0.24, -cap * 1.02),
                    p(0.54, -cap * 0.92),
                    8,
                );
                push_quad(&mut top, p(0.82, -cap * 0.84), p(0.98, -cap * 0.98), 8);
                paths.push(top);
                let mut spine = quad_curve(
                    p(0.52, -cap * 0.90),
                    p(0.40, -cap * 0.44),
                    p(0.42, -cap * 0.10),
                    10,
                );
                push_quad(&mut spine, p(0.36, cap * 0.04), p(0.12, -cap * 0.08), 8);
                push_quad(&mut spine, p(0.06, -cap * 0.18), p(0.18, -cap * 0.26), 6);
                paths.push(spine);
                paths.push(angular(&[p(0.22, -cap * 0.50), p(0.80, -cap * 0.54)]));
            }
            'G' => {
                // Peaked Fraktur arch with clean inward-curled right hook (stays crisp on thick nibs).
                let mut g = angular(&[
                    p(0.88, -cap * 0.74),
                    p(0.52, -cap * 1.00),
                    p(0.14, -cap * 0.74),
                    p(0.10, -cap * 0.18),
                    p(0.48, cap * 0.02),
                    p(0.88, -cap * 0.16),
                    p(0.88, -cap * 0.52),
                    p(0.52, -cap * 0.52),
                ]);
                push_quad(&mut g, p(0.46, -cap * 0.46), p(0.54, -cap * 0.36), 5);
                paths.push(g);
            }
            'H' => {
                paths.push(angular(&[
                    p(0.06, -cap * 0.78),
                    p(0.26, -cap),
                    p(0.24, -cap * 0.08),
                    p(0.06, 0.0),
                ]));
                paths.push(angular(&[
                    p(0.68, -cap * 0.86),
                    p(0.88, -cap * 0.98),
                    p(0.80, -cap * 0.10),
                    p(0.96, 0.0),
                ]));
                let mut bar = quad_curve(
                    p(0.18, -cap * 0.48),
                    p(0.50, -cap * 0.60),
                    p(0.84, -cap * 0.44),
                    8,
                );
                bar.push(p(0.88, -cap * 0.42));
                paths.push(bar);
            }
            'I' | 'J' => {
                let mut top = quad_curve(
                    p(0.14, -cap * 0.76),
                    p(0.18, -cap * 1.00),
                    p(0.48, -cap * 0.90),
                    8,
                );
                push_quad(&mut top, p(0.76, -cap * 0.82), p(0.94, -cap * 0.96), 8);
                paths.push(top);
                let bot_y = if letter == 'J' { desc * 0.60 } else { 0.0 };
                let mut spine = quad_curve(
                    p(0.70, -cap * 0.84),
                    p(0.56, -cap * 0.54),
                    p(0.68, -cap * 0.24),
                    10,
                );
                push_quad(&mut spine, p(0.74, bot_y + cap * 0.06), p(0.40, bot_y), 10);
                push_quad(
                    &mut spine,
                    p(0.12, bot_y - cap * 0.02),
                    p(0.14, bot_y - cap * 0.24),
                    8,
                );
                paths.push(spine);
            }
            'K' => {
                paths.push(angular(&[
                    p(0.06, -cap * 0.80),
                    p(0.26, -cap),
                    p(0.24, -cap * 0.08),
                    p(0.08, 0.0),
                ]));
                paths.push(angular(&[
                    p(0.86, -cap * 0.96),
                    p(0.32, -cap * 0.50),
                    p(0.78, -cap * 0.08),
                    p(0.96, 0.0),
                ]));
                paths.push(angular(&[p(0.24, -cap * 0.50), p(0.48, -cap * 0.52)]));
            }
            'L' => {
                paths.push(angular(&[
                    p(0.12, -cap * 0.80),
                    p(0.36, -cap),
                    p(0.28, -cap * 0.06),
                    p(0.10, cap * 0.02),
                    p(0.48, -cap * 0.06),
                    p(0.88, 0.02 * cap),
                    p(0.96, -cap * 0.14),
                ]));
            }
            'M' => {
                paths.push(angular(&[
                    p(0.02, -cap * 0.80),
                    p(0.18, -cap),
                    p(0.16, -cap * 0.04),
                    p(0.04, 0.0),
                ]));
                paths.push(angular(&[
                    p(0.18, -cap * 0.78),
                    p(0.40, -cap * 0.98),
                    p(0.50, -cap * 0.72),
                    p(0.48, -cap * 0.02),
                ]));
                paths.push(angular(&[
                    p(0.50, -cap * 0.76),
                    p(0.74, -cap * 0.98),
                    p(0.86, -cap * 0.74),
                    p(0.84, -cap * 0.08),
                    p(0.98, 0.0),
                ]));
            }
            'N' => {
                paths.push(angular(&[
                    p(0.06, -cap * 0.80),
                    p(0.26, -cap),
                    p(0.22, -cap * 0.06),
                    p(0.08, 0.0),
                ]));
                paths.push(angular(&[
                    p(0.24, -cap * 0.78),
                    p(0.62, -cap * 0.99),
                    p(0.82, -cap * 0.74),
                    p(0.78, -cap * 0.08),
                    p(0.96, 0.0),
                ]));
            }
            'O' | 'Q' => {
                // Angular diamond-lozenge Fraktur O/Q with small curled upper crown lip (no blackboard inner bar!).
                paths.push(angular(&[
                    p(0.49, -cap * 1.00),
                    p(0.90, -cap * 0.70),
                    p(0.86, -cap * 0.22),
                    p(0.47, cap * 0.02),
                    p(0.10, -cap * 0.24),
                    p(0.12, -cap * 0.72),
                    p(0.49, -cap * 1.00),
                ]));
                paths.push(quad_curve(
                    p(0.49, -cap * 0.96),
                    p(0.32, -cap * 0.78),
                    p(0.42, -cap * 0.62),
                    6,
                ));
                if letter == 'Q' {
                    paths.push(angular(&[
                        p(0.52, -cap * 0.14),
                        p(0.88, cap * 0.06),
                        p(1.02, -cap * 0.10),
                    ]));
                }
            }
            'P' => {
                paths.push(angular(&[
                    p(0.08, -cap * 0.80),
                    p(0.28, -cap),
                    p(0.24, desc * 0.36),
                    p(0.10, desc * 0.26),
                ]));
                paths.push(angular(&[
                    p(0.26, -cap * 0.90),
                    p(0.74, -cap * 0.99),
                    p(0.90, -cap * 0.68),
                    p(0.76, -cap * 0.42),
                    p(0.24, -cap * 0.44),
                ]));
            }
            'R' => {
                paths.push(angular(&[
                    p(0.08, -cap * 0.78),
                    p(0.28, -cap),
                    p(0.26, -cap * 0.08),
                    p(0.10, 0.0),
                ]));
                paths.push(angular(&[
                    p(0.26, -cap * 0.90),
                    p(0.74, -cap * 0.99),
                    p(0.88, -cap * 0.72),
                    p(0.72, -cap * 0.48),
                    p(0.26, -cap * 0.48),
                ]));
                paths.push(angular(&[
                    p(0.44, -cap * 0.48),
                    p(0.74, -cap * 0.30),
                    p(0.78, -cap * 0.04),
                    p(0.96, -cap * 0.12),
                ]));
            }
            'S' => {
                // Authentic monoline angled Fraktur capital S (NO $-like diagonal slash!):
                // proud upper-right crest, angular left shoulder, taut waist crease, hooked foot.
                let mut s = angular(&[
                    p(0.92, -cap * 0.76),
                    p(0.62, -cap * 1.00),
                    p(0.22, -cap * 0.80),
                    p(0.24, -cap * 0.56),
                    p(0.80, -cap * 0.40),
                ]);
                push_quad(&mut s, p(0.94, -cap * 0.14), p(0.46, cap * 0.02), 8);
                push_quad(&mut s, p(0.08, -cap * 0.04), p(0.12, -cap * 0.28), 7);
                s.push(p(0.32, -cap * 0.32));
                paths.push(s);
            }
            'T' => {
                let mut top = quad_curve(
                    p(0.06, -cap * 0.78),
                    p(0.24, -cap * 1.02),
                    p(0.52, -cap * 0.92),
                    8,
                );
                push_quad(&mut top, p(0.80, -cap * 0.84), p(0.96, -cap * 0.98), 8);
                paths.push(top);
                paths.push(angular(&[
                    p(0.50, -cap * 0.90),
                    p(0.46, -cap * 0.08),
                    p(0.20, cap * 0.02),
                    p(0.10, -cap * 0.16),
                ]));
            }
            'U' => {
                paths.push(angular(&[
                    p(0.06, -cap * 0.80),
                    p(0.24, -cap),
                    p(0.22, -cap * 0.12),
                    p(0.50, cap * 0.01),
                    p(0.82, -cap * 0.22),
                    p(0.84, -cap * 0.98),
                    p(0.96, -cap * 0.88),
                ]));
            }
            'V' => {
                paths.push(angular(&[
                    p(0.06, -cap * 0.80),
                    p(0.24, -cap),
                    p(0.38, -cap * 0.06),
                    p(0.54, cap * 0.01),
                    p(0.88, -cap * 0.38),
                    p(0.84, -cap * 0.86),
                    p(0.56, -cap * 0.98),
                ]));
            }
            'W' => {
                paths.push(angular(&[
                    p(0.02, -cap * 0.80),
                    p(0.16, -cap),
                    p(0.22, -cap * 0.12),
                    p(0.36, cap * 0.01),
                    p(0.52, -cap * 0.32),
                    p(0.50, -cap * 0.94),
                ]));
                paths.push(angular(&[
                    p(0.52, -cap * 0.32),
                    p(0.68, cap * 0.01),
                    p(0.90, -cap * 0.34),
                    p(0.88, -cap * 0.86),
                    p(0.68, -cap * 0.98),
                ]));
            }
            'X' => {
                paths.push(angular(&[
                    p(0.08, -cap * 0.84),
                    p(0.28, -cap),
                    p(0.76, -cap * 0.02),
                    p(0.96, -cap * 0.16),
                ]));
                paths.push(angular(&[
                    p(0.88, -cap * 0.96),
                    p(0.18, -cap * 0.04),
                    p(0.06, -cap * 0.18),
                ]));
                paths.push(angular(&[p(0.28, -cap * 0.48), p(0.72, -cap * 0.50)]));
            }
            'Y' => {
                paths.push(angular(&[
                    p(0.06, -cap * 0.80),
                    p(0.24, -cap),
                    p(0.22, -cap * 0.16),
                    p(0.50, cap * 0.01),
                    p(0.82, -cap * 0.24),
                ]));
                let mut stem = angular(&[
                    p(0.82, -cap * 0.98),
                    p(0.78, desc * 0.62),
                    p(0.46, desc * 0.88),
                ]);
                push_quad(&mut stem, p(0.16, desc * 0.76), p(0.18, desc * 0.40), 8);
                paths.push(stem);
            }
            'Z' => {
                // Classic German Fraktur Z with smooth sweeping lower bow & crisp crossbar.
                let mut z = angular(&[
                    p(0.10, -cap * 0.80),
                    p(0.36, -cap),
                    p(0.88, -cap * 0.92),
                    p(0.20, -cap * 0.40),
                    p(0.76, -cap * 0.30),
                ]);
                push_quad(&mut z, p(0.96, cap * 0.02), p(0.52, desc * 0.48), 9);
                push_quad(&mut z, p(0.18, desc * 0.60), p(0.10, desc * 0.26), 7);
                paths.push(z);
                paths.push(angular(&[p(0.28, -cap * 0.46), p(0.74, -cap * 0.48)]));
            }
            _ => unreachable!(),
        }

        self.style_paths(size, w, self.axis * size, &mut paths, hand);
        self.draw_contact(thickness, w + size * 0.05, &paths, gesture)
            .map(Some)
    }
}
