//! Choose a primary-font glyph or a sampled pen stroke before applying the font fallback chain.
use super::{Glyph, MathPen};
use crate::{Result, fine_edit::LayoutVersion, fonts::visible_glyph};
use fontdue::Font;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::render::glyph) enum Letter {
    Omega,
    Mu,
    Delta,
    Alpha,
    Beta,
    Pi,
    Theta,
    ScriptTheta,
    Phi,
    StraightPhi,
    Lambda,
    Epsilon,
    LunateEpsilon,
    Rho,
    ScriptRho,
    Sigma,
    CapitalSigma,
    SmallOmega,
    Tau,
    Zeta,
    Psi,
    CapitalPhi,
}

#[derive(Debug, PartialEq, Eq)]
pub(in crate::render::glyph) enum GlyphSource {
    Font(char),
    Pen(Letter),
}

pub(in crate::render::glyph) fn source(
    font: &Font,
    c: char,
    version: LayoutVersion,
) -> GlyphSource {
    use GlyphSource::{Font, Pen};
    let letter = match c {
        'Ω' | 'Ω' => Letter::Omega,
        'μ' | 'µ' => Letter::Mu,
        'Δ' => Letter::Delta,
        'α' => Letter::Alpha,
        'β' => Letter::Beta,
        'π' => Letter::Pi,
        'θ' => Letter::Theta,
        'ϑ' => Letter::ScriptTheta,
        'φ' => Letter::Phi,
        'ϕ' => Letter::StraightPhi,
        'λ' => Letter::Lambda,
        'ε' => Letter::Epsilon,
        'ϵ' => Letter::LunateEpsilon,
        'ρ' => Letter::Rho,
        'ϱ' => Letter::ScriptRho,
        'σ' => Letter::Sigma,
        'Σ' => Letter::CapitalSigma,
        'ω' => Letter::SmallOmega,
        'τ' => Letter::Tau,
        'ζ' => Letter::Zeta,
        'ψ' => Letter::Psi,
        'Φ' => Letter::CapitalPhi,
        _ => return Font(c),
    };
    if version < LayoutVersion::Fine6 {
        return if version == LayoutVersion::Fine5 && matches!(letter, Letter::Omega | Letter::Mu) {
            Pen(letter)
        } else {
            Font(c)
        };
    }

    // fontdue caches this fingerprint when it opens the font. Only the reviewed Li Guofu
    // asset gets an override; renaming it works, and a different font with its name keeps its ink.
    #[cfg(target_pointer_width = "64")]
    const LI_GUOFU: usize = 0xbd51_9b80_bc0b_2e1f;
    #[cfg(target_pointer_width = "32")]
    const LI_GUOFU: usize = 0x1e2c_70eb;
    if font.file_hash() == LI_GUOFU {
        return Pen(letter);
    }
    if visible_glyph(font, c) {
        return Font(c);
    }
    // Reuse the primary face's equivalent unit sign before synthesizing it.
    let alias = match c {
        'Ω' => 'Ω',
        'Ω' => 'Ω',
        'μ' => 'µ',
        'µ' => 'μ',
        _ => return Pen(letter),
    };
    if visible_glyph(font, alias) {
        Font(alias)
    } else {
        Pen(letter)
    }
}

impl MathPen {
    pub(in crate::render::glyph) fn draw_greek(&self, letter: Letter, size: f32) -> Result<Glyph> {
        let mut paths: Vec<Vec<(f32, f32)>> = Vec::new();
        let width;
        match letter {
            Letter::Omega => {
                let cap = self.cap * size;
                width = cap * 0.92;
                let (cx, cy) = (width * 0.5, -cap * 0.56);
                let (rx, ry) = (width * 0.4, cap * 0.44);
                let mut stroke = vec![(0., -cap * 0.015), (width * 0.27, 0.)];
                for i in 0..=24 {
                    let t = (235. - 290. * i as f32 / 24.).to_radians();
                    // 右半弧略收窄，避免镜面对称的印刷轮廓。
                    let r = if t.cos() > 0. { rx * 0.94 } else { rx };
                    stroke.push((cx + r * t.cos(), cy - ry * t.sin()));
                }
                stroke.extend([(width * 0.71, -cap * 0.01), (width * 0.95, -cap * 0.04)]);
                paths.push(stroke);
            }
            Letter::Mu => {
                let x = self.lower * size;
                width = x * 0.95;
                paths.push(vec![(width * 0.07, -x), (0., x * 0.5)]);
                paths.push(vec![
                    (width * 0.04, -x * 0.45),
                    (width * 0.16, -x * 0.08),
                    (width * 0.4, 0.),
                    (width * 0.63, -x * 0.14),
                    (width * 0.8, -x * 0.58),
                    (width * 0.84, -x),
                ]);
                paths.push(vec![
                    (width * 0.84, -x),
                    (width * 0.83, -x * 0.14),
                    (width * 0.9, 0.),
                    (width, -x * 0.07),
                ]);
            }
            _ => {
                let height = if matches!(
                    letter,
                    Letter::Delta
                        | Letter::Beta
                        | Letter::Theta
                        | Letter::ScriptTheta
                        | Letter::Lambda
                        | Letter::CapitalSigma
                        | Letter::CapitalPhi
                        | Letter::Zeta
                ) {
                    self.cap * size
                } else {
                    self.lower * size
                };
                let (advance, strokes) = letter.strokes();
                width = advance * height;
                paths = strokes
                    .iter()
                    .map(|stroke| quadratic_stroke(stroke, height))
                    .collect();
            }
        }
        self.slant_paths(self.axis * size, &mut paths);
        self.draw(size, width + size * 0.08, &paths)
    }
}

// Each stroke starts with its pen-down point, followed by quadratic control/end pairs.
// Coordinates are hundredths of the sampled cap or lowercase height; y=0 is the baseline.
type Stroke = &'static [(i16, i16)];

impl Letter {
    #[rustfmt::skip]
    fn strokes(self) -> (f32, &'static [Stroke]) {
        match self {
            Self::Delta => (0.94, &[
                &[(3, -2), (20, -46), (43, -98), (66, -59), (91, -4), (49, -1), (3, -2)],
            ]),
            Self::Alpha => (1.07, &[
                &[(79, -80), (61, -110), (33, -92), (4, -74), (5, -39),
                  (5, 7), (36, -4), (72, -15), (92, -98)],
                &[(79, -80), (72, -43), (82, -13), (89, 6), (105, -6)],
            ]),
            Self::Beta => (0.72, &[
                &[(5, 31), (9, -38), (17, -77), (22, -106), (44, -101),
                  (73, -97), (62, -71), (54, -49), (27, -50),
                  (63, -60), (68, -30), (75, 2), (44, 0), (22, -1), (15, -17)],
            ]),
            Self::Pi => (1.14, &[
                &[(0, -77), (11, -93), (30, -93), (77, -90), (112, -99)],
                &[(30, -92), (32, -37), (15, 0)],
                &[(83, -93), (73, -59), (76, -15), (77, 6), (101, -4)],
            ]),
            Self::Theta => (0.66, &[
                &[(36, -99), (10, -106), (7, -62), (1, -8), (25, 0),
                  (56, 8), (62, -46), (67, -96), (36, -99)],
                &[(8, -45), (33, -53), (61, -50)],
            ]),
            Self::ScriptTheta => (0.92, &[
                &[(2, -43), (10, 0), (36, -2), (67, 0), (71, -42),
                  (72, -67), (49, -92), (28, -112), (18, -91),
                  (9, -61), (47, -54), (69, -49), (90, -56)],
            ]),
            Self::Phi => (1.00, &[
                &[(21, -85), (1, -64), (8, -34), (15, -3), (48, -4),
                  (83, -1), (92, -39), (102, -83), (80, -96),
                  (55, -103), (51, -60), (46, -11), (42, 42)],
            ]),
            Self::StraightPhi => (0.99, &[
                &[(51, -81), (15, -87), (9, -48), (5, -7), (46, -5),
                  (84, 0), (92, -40), (96, -78), (51, -81)],
                &[(56, -120), (51, -45), (46, 40)],
            ]),
            Self::Lambda => (0.78, &[
                &[(4, -98), (21, -108), (31, -72), (42, -36), (59, -7), (66, 4), (77, -1)],
                &[(36, -57), (22, -24), (4, -1)],
            ]),
            Self::Epsilon => (0.80, &[
                &[(78, -87), (55, -108), (29, -92), (1, -70), (29, -54),
                  (45, -47), (57, -51), (31, -57), (13, -39), (-3, -18), (20, -5),
                  (42, 7), (78, -14)],
            ]),
            Self::LunateEpsilon => (0.81, &[
                &[(78, -92), (49, -103), (29, -86), (2, -64), (7, -32),
                  (13, 11), (72, -6)],
                &[(9, -49), (38, -51), (66, -51)],
            ]),
            Self::Rho | Self::ScriptRho => {
                const BOWL: Stroke = &[(12, -29), (10, -73), (35, -89), (63, -106), (79, -82),
                    (98, -53), (76, -20), (50, 13), (16, -12)];
                if self == Self::Rho {
                    (0.90, &[BOWL, &[(12, -29), (10, 6), (6, 48)]])
                } else {
                    (0.96, &[BOWL, &[(12, -29), (3, 14), (24, 31), (50, 55), (94, 27)]])
                }
            }
            Self::Sigma => (1.03, &[
                &[(97, -96), (70, -91), (41, -92), (12, -88), (8, -53),
                  (0, -18), (26, -5), (58, 10), (74, -23), (93, -62), (48, -90)],
            ]),
            Self::CapitalSigma => (0.84, &[
                &[(80, -96), (50, -99), (9, -96), (26, -72), (48, -49),
                  (32, -26), (6, -1), (40, -3), (81, -4)],
            ]),
            Self::SmallOmega => (1.24, &[
                &[(23, -92), (1, -58), (8, -22), (16, 10), (40, -4),
                  (61, -17), (60, -62), (55, -25), (72, -7), (90, 11), (108, -11),
                  (127, -45), (108, -94)],
            ]),
            Self::Tau => (0.97, &[
                &[(2, -77), (15, -95), (44, -91), (70, -87), (95, -98)],
                &[(51, -91), (38, -51), (39, -20), (40, 6), (66, -5)],
            ]),
            Self::Zeta => (0.68, &[
                &[(14, -101), (36, -92), (64, -97), (25, -68), (12, -40),
                  (-2, -10), (28, -6), (63, -6), (51, 17), (47, 29), (32, 32)],
            ]),
            Self::Psi => (1.13, &[
                &[(1, -86), (14, -99), (17, -67), (17, -14), (49, -11),
                  (87, -7), (94, -55), (99, -82), (111, -96)],
                &[(63, -118), (55, -44), (48, 42)],
            ]),
            Self::CapitalPhi => (0.95, &[
                &[(47, -82), (13, -82), (6, -55), (0, -23), (43, -21),
                  (83, -18), (88, -47), (94, -77), (47, -82)],
                &[(49, -102), (46, -50), (44, 0)],
            ]),
            Self::Omega | Self::Mu => unreachable!("unit strokes retain their Fine5 geometry"),
        }
    }
}

fn quadratic_stroke(stroke: Stroke, height: f32) -> Vec<(f32, f32)> {
    let scale = |(x, y): (i16, i16)| (f32::from(x) * height / 100., f32::from(y) * height / 100.);
    let mut start = scale(stroke[0]);
    let mut path = vec![start];
    for pair in stroke[1..].chunks_exact(2) {
        let control = scale(pair[0]);
        let end = scale(pair[1]);
        for i in 1..=8 {
            let t = i as f32 / 8.;
            let u = 1. - t;
            path.push((
                u * u * start.0 + 2. * u * t * control.0 + t * t * end.0,
                u * u * start.1 + 2. * u * t * control.1 + t * t * end.1,
            ));
        }
        start = end;
    }
    path
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FontBook, render::glyph::Glyphs};
    use std::{fs, path::PathBuf};

    #[test]
    fn a_different_font_with_the_same_internal_name_keeps_its_own_glyphs() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/font_assets/李国夫手写体.ttf");
        let mut bytes = fs::read(path).unwrap();
        // Trailing padding leaves names, cmap entries, metrics and outlines intact.
        bytes.extend_from_slice(&[0; 4]);
        let font = FontBook::load(&bytes).unwrap();
        assert_eq!(
            source(&font, 'α', LayoutVersion::Fine6),
            GlyphSource::Font('α')
        );
    }

    #[test]
    fn greek_sources_and_drawn_forms_across_bundled_fonts() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets");
        let cases = [
            ("云烟体", "", ""),
            ("志莽行书", "", ""),
            ("青叶手写体", "", ""),
            ("李国夫手写体", "", ""),
            ("华阳手写体", "ΩΩμαβΔπθφλερσΣωτζψΦ", "µ"),
            ("悠哉手写体", "ΩΩμµαβΔπθφλερσΣωτζψΦ", ""),
            ("神韵英子楷书", "ΩμµαβΔπθφλερσΣωτζψΦ", "Ω"),
            ("霞鹜文楷", "ΩΩμµαβΔπθϑφϕλεϵρϱσΣωτζψΦ", ""),
            ("霞鹜漫黑", "ΩΩμµαβΔπθϑφϕλερσΣωτζψΦ", ""),
        ];
        for (name, native, aliases) in cases {
            let bytes = fs::read(root.join(format!("{name}.ttf"))).unwrap();
            let book = FontBook::new(&bytes, &[]).unwrap();
            let mut glyphs = Glyphs::new(&book);
            for c in "ΩΩμµΔαβπθϑφϕλεϵρϱσΣωτζψΦ".chars() {
                let choice = source(book.primary(), c, LayoutVersion::Fine6);
                let expected_font = if native.contains(c) {
                    Some(c)
                } else if aliases.contains(c) {
                    Some(if c == 'µ' { 'μ' } else { 'Ω' })
                } else {
                    None
                };
                for size in [18., 36., 72.] {
                    let g = glyphs.glyph(c, size).unwrap();
                    assert!(
                        g.ink && g.mask.iter().any(|a| *a >= 128),
                        "{name} {size} {c}"
                    );
                    if let Some(actual_char) = expected_font {
                        assert_eq!(choice, GlyphSource::Font(actual_char), "{name} {c}");
                        let raw = glyphs.font_glyph(actual_char, size, false).unwrap();
                        assert_eq!(
                            (g.mask, g.advance, g.top, g.left),
                            (raw.mask, raw.advance, raw.top, raw.left)
                        );
                    } else {
                        assert!(matches!(choice, GlyphSource::Pen(_)), "{name} {c}");
                    }
                }
                for version in [LayoutVersion::Fine4, LayoutVersion::Fine5] {
                    let drawn =
                        matches!(c, 'Ω' | 'Ω' | 'μ' | 'µ') && version == LayoutVersion::Fine5;
                    assert_eq!(
                        matches!(source(book.primary(), c, version), GlyphSource::Pen(_)),
                        drawn
                    );
                }
            }
            for size in [18., 36., 72.] {
                for (ordinary, variant) in [('θ', 'ϑ'), ('φ', 'ϕ'), ('ε', 'ϵ'), ('ρ', 'ϱ')]
                {
                    assert_ne!(
                        glyphs.glyph(ordinary, size).unwrap().mask,
                        glyphs.glyph(variant, size).unwrap().mask,
                        "{name} {size} {ordinary}/{variant}"
                    );
                }
            }
        }
    }
}
