//! Choose a primary-font glyph or a sampled pen stroke before applying the font fallback chain.
mod quick;
mod returning;

use super::{Glyph, MathPen, Stroke, is_li_guofu, quadratic_stroke};
use crate::{Result, fine_edit::LayoutVersion, fonts::visible_glyph};
use fontdue::Font;
pub(crate) use quick::same_shape;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::render::glyph) enum Letter {
    Omega,
    Mu,
    Delta,
    Alpha,
    Kappa,
    ScriptKappa,
    SmallScriptKappa,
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

pub(in crate::render::glyph) fn neat_kappa(
    font: &Font,
    c: char,
    size: f32,
    prefer_pen: bool,
) -> Option<Letter> {
    let letter = match c {
        'κ' => Letter::Kappa,
        'ϰ' if size <= 24. => Letter::SmallScriptKappa,
        'ϰ' => Letter::ScriptKappa,
        _ => return None,
    };
    (prefer_pen || is_li_guofu(font) || !visible_glyph(font, c)).then_some(letter)
}

pub(in crate::render::glyph) fn source(
    font: &Font,
    c: char,
    version: LayoutVersion,
    loose: bool,
    prefer_pen: bool,
) -> GlyphSource {
    use GlyphSource::{Font, Pen};
    // Use the paper face for capitals with the same handwritten skeleton as a
    // Latin letter, even if its Greek cmap is missing. Source text stays Greek.
    if (loose || prefer_pen)
        && let Some(alias) = quick::same_shape(c)
        && visible_glyph(font, alias)
    {
        return Font(alias);
    }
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
    if !prefer_pen && version < LayoutVersion::Fine6 {
        return if version == LayoutVersion::Fine5 && matches!(letter, Letter::Omega | Letter::Mu) {
            Pen(letter)
        } else {
            Font(c)
        };
    }

    if loose || prefer_pen || is_li_guofu(font) {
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
    pub(in crate::render::glyph) fn draw_greek(
        &self,
        letter: Letter,
        size: f32,
        gesture: Option<super::super::PenGesture>,
    ) -> Result<Glyph> {
        let variant = gesture.map(|g| g.hand);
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
        self.style_paths(size, width, self.axis * size, &mut paths, variant);
        if self.variable_contact && gesture.is_some() {
            return self.draw_contact(self.thickness(size), width + size * 0.08, &paths, gesture);
        }
        self.draw_variant(size, width + size * 0.08, &paths, variant)
    }
}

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
            Self::Kappa => (0.89, &[
                &[(10, -96), (11, -56), (7, -2)],
                &[(82, -94), (50, -62), (9, -42)],
                &[(27, -52), (48, -20), (80, -3)],
            ]),
            // Return through a rounded eye where the two arms meet the stem.
            Self::ScriptKappa => (1.08, &[
                &[(1, -82), (20, -102), (21, -77), (23, -42), (10, -1)],
                &[(103, -91), (87, -105), (72, -82), (47, -39), (20, -41),
                  (14, -67), (42, -74), (67, -78), (58, -56), (49, -38), (22, -41),
                  (47, -45), (61, -21), (77, 6), (101, -8)],
            ]),
            // Below text size, use the quick form's open joint to avoid a solid dot.
            Self::SmallScriptKappa => (1.02, quick::SMALL_SCRIPT_KAPPA),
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
            source(&font, 'α', LayoutVersion::Fine6, false, false),
            GlyphSource::Font('α')
        );
    }

    #[test]
    fn prefer_pen_forces_mathpen_even_when_helper_ttf_has_greek_or_micro() {
        let handlee = FontBook::load(include_bytes!(
            "../../../../assets/latin/Handlee-Regular.ttf"
        ))
        .unwrap();
        assert_eq!(
            source(&handlee, 'µ', LayoutVersion::Fine6, false, true),
            GlyphSource::Pen(Letter::Mu)
        );
        assert_eq!(
            source(&handlee, 'μ', LayoutVersion::Fine6, false, true),
            GlyphSource::Pen(Letter::Mu)
        );
        assert_eq!(
            source(&handlee, 'Α', LayoutVersion::Fine6, false, true),
            GlyphSource::Font('A')
        );
        assert_eq!(
            source(&handlee, 'μ', LayoutVersion::Fine4, false, true),
            GlyphSource::Pen(Letter::Mu)
        );
        let wenkai_path =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
        let wenkai = FontBook::load(&fs::read(wenkai_path).unwrap()).unwrap();
        assert!(visible_glyph(&wenkai, 'κ'));
        assert_eq!(neat_kappa(&wenkai, 'κ', 36., false), None);
        assert_eq!(neat_kappa(&wenkai, 'κ', 36., true), Some(Letter::Kappa));
        assert_eq!(
            neat_kappa(&wenkai, 'ϰ', 20., true),
            Some(Letter::SmallScriptKappa)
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
            glyphs.written_fine30 = false;
            for c in "ΩΩμµΔαβπθϑφϕλεϵρϱσΣωτζψΦ".chars() {
                let choice = source(book.primary(), c, LayoutVersion::Fine6, false, false);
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
                        let raw = Glyphs::rasterize_font_glyph(book.primary(), actual_char, size)
                            .unwrap();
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
                        matches!(
                            source(book.primary(), c, version, false, false),
                            GlyphSource::Pen(_)
                        ),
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
