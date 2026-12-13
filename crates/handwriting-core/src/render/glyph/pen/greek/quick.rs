//! Quick Greek letterforms. Points are measured from the baseline in hundredths
//! of the paper face's sampled lowercase or capital height.
use super::{Glyph, MathPen, Stroke, quadratic_stroke};
use crate::Result;

#[rustfmt::skip]
pub(super) const SMALL_SCRIPT_KAPPA: &[Stroke] = &[
    &[(-3, -85), (9, -100), (15, -87), (16, -44), (16, -1)],
    &[(16, -47), (53, -60), (84, -94)],
    &[(16, -47), (47, -55), (62, -26), (78, 2), (99, -8)],
];

const THETA_OVAL: Stroke = &[
    (51, -97),
    (18, -104),
    (9, -62),
    (-2, -13),
    (29, -4),
    (65, 8),
    (78, -37),
    (95, -93),
    (51, -97),
];

pub(super) fn same_shape(c: char) -> Option<char> {
    Some(match c {
        'Α' => 'A',
        'Β' => 'B',
        'Ε' => 'E',
        'Ζ' => 'Z',
        'Η' => 'H',
        'Ι' => 'I',
        'Κ' => 'K',
        'Μ' => 'M',
        'Ν' => 'N',
        'Ο' => 'O',
        'Ρ' => 'P',
        'Τ' => 'T',
        'Χ' => 'X',
        'ο' => 'o',
        _ => return None,
    })
}

impl MathPen {
    pub(in crate::render::glyph) fn quick_greek(
        &self,
        c: char,
        size: f32,
        gesture: Option<crate::render::glyph::PenGesture>,
    ) -> Result<Option<Glyph>> {
        let Some(touch) = gesture else {
            return Ok(None);
        };
        if let Some(glyph) = self.returning_greek(c, size, touch)? {
            return Ok(Some(glyph));
        }
        let hand = touch.hand;
        let Some((scale, width, strokes)) = self.quick_greek_strokes(c, size, hand) else {
            return Ok(None);
        };
        let height = scale * size;
        let width = width * height;
        let mut paths: Vec<_> = strokes
            .iter()
            .map(|stroke| quadratic_stroke(stroke, height))
            .collect();
        self.style_paths(size, width, self.axis * size, &mut paths, Some(hand));
        if self.variable_contact {
            return self
                .draw_contact(self.thickness(size), width + size * 0.08, &paths, gesture)
                .map(Some);
        }
        self.draw_shaped(size, width + size * 0.08, &paths)
            .map(Some)
    }

    #[rustfmt::skip]
    fn quick_greek_strokes(&self, c: char, size: f32, hand: u8) -> Option<(f32, f32, &'static [Stroke])> {
        let joined = hand.is_multiple_of(2);
        Some(match c {
            // Cross the tight eye on the way out instead of lifting the pen.
            'α' if joined => (self.lower, 0.96, &[
                &[(75, -83), (61, -108), (32, -91), (4, -73), (7, -35), (9, 1), (34, -8),
                  (63, -14), (84, -98), (71, -49), (79, -18), (86, 2), (98, -9)]
            ]),
            // Rise along the spine from below the line, then reverse through the
            // narrow upper loop into the fuller lower one. The waist touches the
            // spine in both hands.
            // At superscript sizes a narrow upper eye can become a single dot.
            'β' if size <= 16. => (self.cap, 0.72, &[
                &[(1, 34), (8, -10), (11, -64), (12, -101), (38, -101),
                  (67, -104), (62, -79), (59, -62), (8, -53),
                  (43, -63), (65, -38), (83, -8), (46, -1), (21, 5), (4, -12)]
            ]),
            'β' if joined => (self.cap, 0.72, &[
                &[(1, 34), (10, -13), (11, -66), (12, -98), (35, -100),
                  (58, -105), (56, -82), (54, -66), (8, -57),
                  (38, -65), (61, -40), (85, -8), (44, -1), (20, 4), (5, -13)]
            ]),
            'β' => (self.cap, 0.72, &[
                &[(0, 32), (9, 8), (10, -49), (11, -86), (29, -99),
                  (54, -119), (50, -84), (49, -62), (8, -50),
                  (40, -61), (53, -43), (75, -14), (46, -7), (22, 1), (6, -10)]
            ]),
            'γ' if joined => (self.lower, 0.97, &[
                &[(0, -80), (11, -99), (21, -81), (43, -55), (49, -11), (57, 23), (42, 44),
                  (28, 58), (31, 31), (34, 8), (51, -15), (75, -51), (94, -95)]
            ]),
            'γ' => (self.lower, 0.96, &[
                &[(0, -90), (27, -100), (42, -48), (52, -14), (45, 44), (40, 25), (50, -8),
                  (68, -62), (94, -94)]
            ]),
            // The ascender doubles back into the closed bowl of delta.
            'δ' => (self.cap, 0.67, &[
                &[(59, -90), (19, -114), (20, -94), (21, -83), (41, -67), (67, -48), (58, -23),
                  (51, -2), (29, -1), (4, 0), (6, -26), (9, -49), (38, -52), (62, -52), (58, -26)]
            ]),
            'η' => (self.lower, 0.98, &[
                &[(0, -79), (13, -106), (22, -81), (26, -65), (14, -8), (26, -70), (49, -88),
                  (85, -111), (82, -71), (78, -29), (66, 50)]
            ]),
            'ι' => (self.lower, 0.47, &[
                &[(26, -91), (18, -61), (13, -28), (7, 5), (41, -8)]
            ]),
            'κ' => (self.lower, 0.84, &[
                &[(13, -95), (15, -56), (9, -3)],
                &[(79, -93), (52, -65), (22, -46), (47, -24), (75, -4)]
            ]),
            // At script sizes the eye can fill in. Keep the tall stem and
            // write the two arms to its right, with a short entry and exit.
            'ϰ' if size <= 24. => (self.lower, 1.02, SMALL_SCRIPT_KAPPA),
            'ϰ' => (self.lower, 0.96, &[
                &[(0, -77), (14, -94), (21, -70), (26, -47), (11, -1)],
                // Turn back through a small eye at the joint; a pair of bare
                // diagonal branches reads as Latin x at note-taking sizes.
                &[(92, -92), (75, -101), (62, -78), (42, -39), (19, -43),
                  (14, -62), (34, -71), (57, -80), (55, -59), (55, -45), (30, -42),
                  (48, -42), (57, -21), (67, 4), (92, -7)]
            ]),
            // A pointed reversal for nu, a single rounded bowl for upsilon.
            'ν' => (self.lower, 0.88, &[
                &[(1, -91), (16, -99), (21, -70), (28, -40), (30, -2), (49, -16), (68, -52), (82, -75), (84, -96)]
            ]),
            'υ' => (self.lower, 0.89, &[
                &[(4, -84), (18, -103), (18, -76), (13, -44), (16, -20), (22, 6), (47, -6),
                  (71, -18), (78, -48), (84, -74), (75, -91)]
            ]),
            'χ' => (self.lower, 0.94, &[
                &[(0, -67), (11, -91), (23, -73), (40, -51), (48, -16), (65, 27), (89, 18)],
                &[(91, -96), (53, -48), (4, 28)]
            ]),
            // Foot, two arms and exit of mu can all be written on one down-up pass.
            'μ' | 'µ' if joined => (self.lower, 1.04, &[
                &[(5, 48), (14, -30), (28, -96), (12, -33), (24, -12), (44, 6), (64, -29),
                  (80, -59), (86, -92), (73, -38), (79, -14), (86, 1), (102, -9)]
            ]),
            'λ' if joined => (self.cap, 0.74, &[
                &[(1, -98), (17, -106), (28, -73), (41, -31), (57, -9), (64, 2), (73, -3)],
                &[(37, -57), (22, -26), (2, -1)]
            ]),
            // Sweep the overhanging bar straight into the right downstroke.
            // Return to the bar once for the left leg. Widen the gap in scripts.
            'π' if joined && size <= 16. => (self.lower, 1.06, &[
                &[(0, -82), (12, -96), (29, -91), (61, -85), (91, -94),
                  (79, -45), (82, -19), (84, 0), (104, -8)],
                &[(29, -91), (26, -38), (2, -2)]
            ]),
            'π' if joined => (self.lower, 1.06, &[
                &[(1, -66), (6, -91), (32, -86), (60, -80), (86, -91),
                  (65, -45), (70, -19), (74, 5), (102, -11)],
                &[(32, -86), (34, -59), (24, -32), (19, -17), (10, -10)]
            ]),
            // Write the two legs first, then sweep a single bar across their tops.
            'π' => (self.lower, 1.14, &[
                &[(29, -91), (28, -39), (6, -2)],
                &[(86, -90), (74, -45), (78, -23), (82, -3), (101, -12)],
                &[(0, -79), (12, -94), (29, -91), (59, -86), (86, -90), (98, -92), (110, -97)]
            ]),
            // Start at the right waist. One circuit of the oval returns to the
            // starting point, where the nib turns inward for the crossbar.
            'θ' if joined => (self.cap, 0.66, &[
                &[(60, -53), (50, -9), (31, -4), (6, 4), (8, -43),
                  (9, -87), (31, -97), (72, -112), (60, -53), (32, -46), (8, -43)]
            ]),
            'θ' => (self.cap, 0.66, &[
                &[(27, -96), (8, -92), (7, -52), (3, -12), (20, -2),
                  (44, 10), (58, -42), (75, -99), (42, -100), (33, -101), (26, -95)],
                &[(7, -55), (34, -65), (64, -62)]
            ]),
            // A low, off-centre reversal separates the lobes. One hand lifts
            // the narrower left lobe; the other leaves the right exit shorter.
            'ω' if joined => (self.lower, 1.24, &[
                &[(26, -88), (5, -66), (9, -31), (13, 5), (32, -7),
                  (49, -19), (50, -61), (47, -19), (65, -3),
                  (87, 14), (105, -22), (123, -53), (111, -97)]
            ]),
            'ω' => (self.lower, 1.24, &[
                &[(20, -95), (0, -60), (8, -24), (16, 11), (40, -5),
                  (65, -18), (67, -67), (59, -41), (68, -22),
                  (85, 8), (103, -11), (123, -34), (114, -79)]
            ]),
            'ϖ' => (self.lower, 1.19, &[
                &[(0, -85), (25, -99), (57, -94), (85, -92), (116, -100)],
                &[(25, -86), (1, -43), (12, -16), (24, 7), (45, -10), (61, -21), (60, -60),
                  (56, -26), (70, -11), (89, 8), (104, -16), (123, -49), (100, -87)]
            ]),
            'ϱ' => (self.lower, 0.91, &[
                &[(14, -31), (15, -75), (40, -90), (68, -103), (78, -81),
                  (91, -53), (71, -27), (45, 3), (16, -16)],
                // Run below the bowl before turning the tail out to the right.
                // A tail tucked against the bowl makes a lowercase e instead.
                &[(16, -43), (11, -3), (8, 33), (5, 63), (14, 64), (23, 64), (30, 55)]
            ]),
            // Variant beta has a rounded baseline foot in place of beta's descender.
            'ϐ' => (self.cap, 0.76, &[
                &[(28, -8), (10, -12), (13, -47), (15, -79), (32, -96), (53, -113), (62, -89),
                  (70, -67), (32, -48), (48, -64), (64, -48), (85, -23), (58, -7), (28, 7), (15, -15)]
            ]),
            'Γ' => (self.cap, 0.83, &[
                &[(6, 0), (13, -46), (14, -90), (40, -88), (80, -97)]
            ]),
            'Θ' => (self.cap, 0.86, &[THETA_OVAL, &[(24, -47), (43, -48), (64, -51)]]),
            'ϴ' => (self.cap, 0.86, &[THETA_OVAL, &[(8, -47), (44, -48), (80, -51)]]),
            'Λ' => (self.cap, 0.90, &[
                &[(1, -2), (22, -46), (48, -98), (61, -57), (78, -16), (83, -3), (89, -1)]
            ]),
            'Ξ' => (self.cap, 0.85, &[
                &[(7, -91), (43, -90), (83, -98)], &[(26, -46), (48, -48), (65, -51)],
                &[(1, -2), (38, -3), (82, -8)]
            ]),
            'Π' => (self.cap, 0.91, &[
                &[(12, -88), (12, -46), (3, -1)],
                &[(2, -92), (41, -89), (81, -95), (77, -52), (73, -2)]
            ]),
            'Υ' => (self.cap, 0.88, &[
                &[(0, -88), (15, -109), (26, -80), (40, -41), (38, -1)],
                &[(39, -48), (56, -86), (84, -98)]
            ]),
            'Ψ' => (self.cap, 0.91, &[
                &[(3, -81), (13, -91), (16, -62), (20, -35), (42, -34), (63, -33), (72, -63),
                  (77, -79), (87, -88)],
                &[(50, -101), (45, -49), (40, 0)]
            ]),
            _ => return None
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FontBook, MathWritingStyle, Parameters, render::glyph::Glyphs};
    use image::{GrayImage, Luma};
    use imageproc::region_labelling::{Connectivity, connected_components};
    use std::{fs, path::PathBuf};

    const CAPITALS: &str = "ΑΒΓΔΕΖΗΘΙΚΛΜΝΞΟΠΡΣΤΥΦΧΨΩ";
    const LOWERCASE: &str = "αβγδεζηθικλμνξοπρστυφχψω";

    fn enclosed_spaces(mask: &GrayImage) -> u32 {
        // The added white border joins all exterior pixels into one region.
        let white = GrayImage::from_fn(mask.width() + 2, mask.height() + 2, |x, y| {
            let outside = x == 0 || y == 0 || x > mask.width() || y > mask.height();
            Luma([u8::from(outside || mask[(x - 1, y - 1)][0] < 96)])
        });
        connected_components(&white, Connectivity::Four, Luma([0]))
            .iter()
            .copied()
            .max()
            .unwrap_or(1)
            - 1
    }

    fn max_ink_runs(mask: &GrayImage) -> usize {
        (mask.height() / 2..mask.height() * 3 / 4)
            .map(|y| {
                let mut starts = 0;
                let mut in_ink = false;
                for x in 0..mask.width() {
                    let marked = mask[(x, y)][0] >= 96;
                    starts += usize::from(marked && !in_ink);
                    in_ink = marked;
                }
                starts
            })
            .max()
            .unwrap_or(0)
    }

    #[test]
    fn neat_kappas_keep_their_join_and_preserve_the_paper_face() {
        let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets");
        for name in ["李国夫手写体", "青叶手写体", "云烟体", "霞鹜文楷"] {
            let bytes = fs::read(directory.join(format!("{name}.ttf"))).unwrap();
            let book = FontBook::new(&bytes, &[]).unwrap();
            let mut neat = Glyphs::new(&book);
            for size in [18., 24., 36., 64.] {
                let ordinary = neat.glyph('κ', size).unwrap();
                let script = neat.glyph('ϰ', size).unwrap();
                assert_ne!(ordinary.mask, script.mask, "{name} {size}");
                for (c, glyph) in [('κ', ordinary), ('ϰ', script)] {
                    assert!(
                        glyph.ink && glyph.mask.iter().any(|&a| a >= 128),
                        "{name} {size} {c}"
                    );
                    if name != "李国夫手写体" && crate::fonts::visible_glyph(book.primary(), c)
                    {
                        let raw = Glyphs::rasterize_font_glyph(book.primary(), c, size).unwrap();
                        assert_eq!((glyph.mask, glyph.advance), (raw.mask, raw.advance));
                    } else {
                        let holes = enclosed_spaces(&glyph.mask);
                        if size >= 36. {
                            assert_eq!(holes > 0, c == 'ϰ', "{name} {size} {c}");
                        } else {
                            assert_eq!(holes, 0, "{name} {size} {c}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn greek_alphabet_and_variants_keep_their_marks_without_a_fallback_font() {
        let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets");
        for name in [
            "云烟体",
            "志莽行书",
            "青叶手写体",
            "李国夫手写体",
            "华阳手写体",
            "悠哉手写体",
            "神韵英子楷书",
            "霞鹜文楷",
            "霞鹜漫黑",
        ] {
            let bytes = fs::read(directory.join(format!("{name}.ttf"))).unwrap();
            let book = FontBook::new(&bytes, &[]).unwrap();
            let mut loose = Glyphs::with_parameters(
                &book,
                &Parameters {
                    math_writing_style: MathWritingStyle::Loose,
                    ..Parameters::default()
                },
            )
            .unwrap();
            // Exercise all four hands directly; neighbouring positions in a
            // seeded document need not visit them in numerical order.
            for size in [14., 16., 18., 22., 36., 64.] {
                for hand in 0..4 {
                    let joined = hand % 2 == 0;
                    let (_, _, pi) = loose.pen.quick_greek_strokes('π', size, hand).unwrap();
                    let (_, _, theta) = loose.pen.quick_greek_strokes('θ', size, hand).unwrap();
                    assert_eq!(pi.len(), if joined { 2 } else { 3 }, "{size} {hand} π");
                    assert_eq!(theta.len(), if joined { 1 } else { 2 }, "{size} {hand} θ");
                    if !joined {
                        let [left, right, bar] = pi else {
                            unreachable!()
                        };
                        assert!(left[0].0 < right[0].0);
                        for leg in [left, right] {
                            assert!(leg.last().unwrap().1 > leg[0].1);
                            assert!(bar.iter().step_by(2).any(|point| point == &leg[0]));
                        }
                    }
                    let draw = |c| {
                        loose
                            .pen
                            .quick_greek(
                                c,
                                size,
                                Some(crate::render::glyph::PenGesture {
                                    hand,
                                    ..Default::default()
                                }),
                            )
                            .unwrap()
                            .unwrap()
                            .mask
                    };
                    for c in ['β', 'θ'] {
                        assert!(enclosed_spaces(&draw(c)) >= 2, "{name} {size} {hand} {c}");
                    }
                    assert!(max_ink_runs(&draw('π')) >= 2, "{name} {size} {hand} π");
                    assert!(max_ink_runs(&draw('ω')) >= 3, "{name} {size} {hand} ω");
                }
            }
            for size in [18., 36., 64.] {
                for position in 0..4 {
                    let mut draw = |c| {
                        loose.begin_unit(position);
                        loose.glyph(c, size).unwrap()
                    };
                    let missing = draw('\u{0378}').mask;
                    for c in CAPITALS
                        .chars()
                        .chain(LOWERCASE.chars())
                        .chain("ςϐϴϑϕϵϰϱϖΩµ".chars())
                    {
                        let g = draw(c);
                        assert!(g.mask.iter().any(|&alpha| alpha >= 96), "{name} {size} {c}");
                        assert_ne!(g.mask, missing, "{name} {size} {c} fell back to .notdef");
                        if let Some(latin) = same_shape(c)
                            && crate::fonts::visible_glyph(book.primary(), latin)
                        {
                            let paper = draw(latin);
                            assert_eq!(
                                (g.mask.dimensions(), g.left, g.top, g.advance),
                                (
                                    paper.mask.dimensions(),
                                    paper.left,
                                    paper.top,
                                    paper.advance
                                ),
                                "{name} {size} {c} lost the shape of the paper face"
                            );
                            for (&a, &b) in g.mask.iter().zip(paper.mask.iter()) {
                                assert_eq!(a == 0, b == 0);
                                assert_eq!(a == 255, b == 255);
                                assert!(a.abs_diff(b) <= 54);
                            }
                        }
                    }
                    for (left, right) in [
                        ('β', 'ϐ'),
                        ('Θ', 'ϴ'),
                        ('θ', 'ϑ'),
                        ('φ', 'ϕ'),
                        ('ε', 'ϵ'),
                        ('κ', 'ϰ'),
                        ('ρ', 'ϱ'),
                        ('π', 'ϖ'),
                        ('ς', 'σ'),
                        ('ν', 'υ'),
                        ('η', 'μ'),
                        ('ζ', 'ξ'),
                        ('Ξ', 'ξ'),
                    ] {
                        assert_ne!(
                            draw(left).mask,
                            draw(right).mask,
                            "{name} {size} {left}/{right}"
                        );
                    }
                    assert_eq!(draw('μ').mask, draw('µ').mask);
                    assert_eq!(draw('Ω').mask, draw('Ω').mask);
                    if size >= 36. {
                        assert!(
                            draw('ϱ').bottom() > draw('ρ').bottom(),
                            "{name} {size} script rho tucked its tail against the bowl"
                        );
                    }
                    if size == 64. {
                        assert!(
                            enclosed_spaces(&draw('ϰ').mask) > 0,
                            "{name} {size} script kappa lost its eye"
                        );
                    }
                    assert!(
                        draw('γ').bottom() >= draw('ν').bottom() + 2,
                        "{name} {size} gamma lost its descender"
                    );
                    assert!(
                        draw('η').bottom() >= draw('υ').bottom() + 2,
                        "{name} {size} eta lost its descender"
                    );
                    assert!(
                        draw('β').bottom() >= draw('ϐ').bottom() + 2,
                        "{name} {size} beta lost its descender"
                    );
                }
            }
        }
    }
}
