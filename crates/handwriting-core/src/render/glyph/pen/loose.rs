//! Loose mathematical hands, expressed as pen movements around the math axis.
//! Reuse the primary face's nib, lowercase and cap measurements at every size.
use super::{Glyph, MathPen, Stroke, quadratic_stroke};
use crate::Result;

const EXISTS: Stroke = &[
    (2, -46),
    (30, -43),
    (67, -52),
    (75, -54),
    (74, -41),
    (69, -5),
    (66, 36),
    (66, 44),
    (56, 43),
    (29, 40),
    (0, 47),
];
const EXISTS_BAR: Stroke = &[(12, -2), (33, 1), (70, -7)];
// Cross the spine well below its top corner and exit beyond the top bar.
const CANCEL: Stroke = &[(0, 60), (46, 9), (107, -61)];
const SIGMA: Stroke = &[
    (79, -46),
    (50, -48),
    (9, -42),
    (22, -25),
    (50, -4),
    (36, 13),
    (3, 44),
    (29, 40),
    (55, 39),
    (71, 39),
    (85, 31),
];
const INTEGRAL: Stroke = &[
    (49, -46),
    (25, -62),
    (22, -22),
    (19, 6),
    (16, 29),
    (13, 57),
    (0, 43),
];
const MINUS: Stroke = &[(2, 2), (38, 4), (80, -5)];
const PLUS_STEM: Stroke = &[(47, -37), (40, -2), (39, 35)];
const WAVE: Stroke = &[(0, 2), (16, -12), (35, -2), (55, 9), (80, -5)];

impl MathPen {
    pub(in crate::render::glyph) fn loose_operator(
        &self,
        c: char,
        size: f32,
        variant: Option<u8>,
    ) -> Result<Option<Glyph>> {
        let Some(hand) = variant else { return Ok(None) };
        // Coordinates are hundredths of the pen height around the axis.
        let (height, width, strokes): (f32, f32, &[Stroke]) = match c {
            '∃' => (self.cap, 0.77, &[EXISTS, EXISTS_BAR]),
            '∄' => (self.cap, 0.77, &[EXISTS, EXISTS_BAR, CANCEL]),
            '∀' => (
                self.cap,
                0.96,
                &[
                    &[
                        (-5, -48),
                        (14, -18),
                        (37, 41),
                        (41, 50),
                        (45, 37),
                        (68, -10),
                        (94, -52),
                    ],
                    &[(10, -14), (36, -10), (71, -7)],
                ],
            ),
            '∑' => (self.cap * 1.25, 0.88, &[SIGMA]),
            '∏' => (
                self.cap * 1.23,
                0.97,
                &[
                    &[(0, -38), (39, -41), (96, -49)],
                    &[(19, -41), (19, -1), (12, 46)],
                    &[(77, -46), (71, -4), (71, 46)],
                ],
            ),
            '∐' => (
                self.cap * 1.23,
                0.97,
                &[
                    &[(0, 46), (39, 38), (96, 41)],
                    &[(23, -41), (21, 0), (17, 43)],
                    &[(81, -49), (73, -4), (71, 40)],
                ],
            ),
            '∫' | '∬' | '∭' | '∮' => (self.cap * 1.42, 0.51, &[INTEGRAL]),
            'ξ' => (
                self.cap,
                0.55,
                &[&[
                    (21, -49),
                    (32, -37),
                    (50, -41),
                    (22, -42),
                    (11, -28),
                    (1, -14),
                    (30, -12),
                    (41, -12),
                    (42, -15),
                    (13, -14),
                    (5, 4),
                    (-3, 23),
                    (24, 27),
                    (49, 28),
                    (45, 42),
                    (41, 53),
                    (27, 54),
                ]],
            ),
            'ς' => (
                self.lower * 1.36,
                0.79,
                &[&[
                    (76, -28),
                    (66, -53),
                    (41, -46),
                    (13, -40),
                    (6, -16),
                    (0, 8),
                    (18, 17),
                    (32, 25),
                    (52, 18),
                    (66, 14),
                    (62, 26),
                    (61, 40),
                    (45, 55),
                ]],
            ),
            '∧' => (
                self.height,
                0.86,
                &[&[(0, 42), (19, 14), (43, -43), (59, -8), (84, 34)]],
            ),
            '∨' => (
                self.height,
                0.86,
                &[&[(0, -36), (16, -4), (34, 41), (56, 12), (85, -46)]],
            ),
            '∇' => (
                self.cap,
                0.9,
                &[&[
                    (2, -40),
                    (40, -40),
                    (87, -48),
                    (58, 1),
                    (35, 45),
                    (23, 8),
                    (2, -40),
                ]],
            ),
            '∞' => (
                self.height * 1.16,
                1.3,
                &[&[
                    (66, 0),
                    (38, -35),
                    (19, -25),
                    (-4, -15),
                    (5, 8),
                    (19, 37),
                    (51, 13),
                    (72, -8),
                    (86, -23),
                    (106, -41),
                    (122, -22),
                    (140, 0),
                    (116, 18),
                    (94, 35),
                    (66, 0),
                ]],
            ),
            '+' => (self.height, 0.82, &[MINUS, PLUS_STEM]),
            '−' => (self.height, 0.82, &[MINUS]),
            '=' | '≡' | '≈' | '≠' | '±' | '∓' | '÷' => (self.height, 0.82, &[]),
            '×' => (
                self.height,
                0.77,
                &[
                    &[(5, -34), (32, -6), (72, 32)],
                    &[(73, -40), (40, -1), (2, 34)],
                ],
            ),
            '<' => (
                self.height,
                0.80,
                &[&[(77, -43), (42, -25), (3, -2), (31, 19), (71, 36)]],
            ),
            '>' => (
                self.height,
                0.80,
                &[&[(6, -38), (42, -22), (76, -3), (46, 17), (2, 41)]],
            ),
            '⊢' => (
                self.height,
                0.90,
                &[
                    &[(12, -46), (8, -7), (8, 45)],
                    &[(11, -3), (41, 0), (87, -6)],
                ],
            ),
            '⊨' => (
                self.height,
                0.90,
                &[
                    &[(12, -48), (8, -7), (8, 47)],
                    &[(11, -18), (45, -17), (87, -23)],
                    &[(9, 19), (46, 18), (86, 14)],
                ],
            ),
            '⊥' => (
                self.height,
                0.90,
                &[
                    &[(50, -47), (44, -6), (43, 38)],
                    &[(2, 42), (41, 37), (88, 33)],
                ],
            ),
            '⊤' => (
                self.height,
                0.90,
                &[
                    &[(1, -35), (39, -36), (87, -43)],
                    &[(46, -38), (43, 4), (38, 46)],
                ],
            ),
            _ => return Ok(None),
        };
        let h = height * size;
        let mut w = width * h;
        let mut paths: Vec<_> = strokes.iter().map(|s| quadratic_stroke(s, h)).collect();
        let translated = |stroke, dx, dy| {
            quadratic_stroke(stroke, h)
                .into_iter()
                .map(|(x, y)| (x + dx, y + dy))
                .collect::<Vec<_>>()
        };
        // Keep comparison bars separated at script sizes, including thick nibs.
        let gap = (h * 0.32).max(self.thickness(size) + 4.5);
        match c {
            '=' | '≈' | '≠' => {
                let stroke = if c == '≈' { WAVE } else { MINUS };
                paths.push(translated(stroke, h * 0.04, -gap / 2.));
                paths.push(translated(stroke, 0., gap / 2.));
                if c == '≠' {
                    let reach = gap / 2. + (h * 0.20).max(1.5);
                    paths.push(vec![(h * 0.19, reach), (h * 0.66, -reach)]);
                }
            }
            '≡' => {
                for (i, inset) in [0.05, 0., -0.02].into_iter().enumerate() {
                    paths.push(translated(MINUS, inset * h, (i as f32 - 1.) * gap));
                }
            }
            '±' | '∓' => {
                let sign = if c == '±' { 1. } else { -1. };
                let cross = -sign * gap * 0.78;
                paths.push(translated(MINUS, 0., cross));
                paths.push(translated(PLUS_STEM, 0., cross));
                paths.push(translated(MINUS, h * 0.03, cross + sign * (gap + h * 0.35)));
            }
            '÷' => {
                paths.push(translated(MINUS, 0., 0.));
                for (dx, dy) in [(0.45, -gap), (0.36, gap)] {
                    paths.push(vec![(dx * h, dy), (dx * h + h * 0.035, dy + h * 0.035)]);
                }
            }
            '∬' | '∭' => {
                let pitch = h * 0.29 + (self.thickness(size) + 2.4).max(h * 0.055);
                for i in 1..(if c == '∬' { 2 } else { 3 }) {
                    paths.push(translated(
                        INTEGRAL,
                        pitch * i as f32,
                        -h * 0.024 * i as f32,
                    ));
                    w += pitch;
                }
            }
            '∮' => paths.push(quadratic_stroke(
                &[
                    (22, -12),
                    (6, -13),
                    (5, -1),
                    (3, 11),
                    (19, 11),
                    (35, 10),
                    (37, -2),
                    (39, -14),
                    (22, -12),
                ],
                h,
            )),
            _ => {}
        }
        let axis = size * self.axis;
        for (_, y) in paths.iter_mut().flatten() {
            *y += axis;
        }
        self.style_paths(size, w, axis, &mut paths, Some(hand));
        self.draw(size, w + size * 0.08, &paths).map(Some)
    }

    pub(super) fn style_paths(
        &self,
        size: f32,
        width: f32,
        axis: f32,
        paths: &mut [Vec<(f32, f32)>],
        variant: Option<u8>,
    ) {
        self.slant_paths(axis, paths);
        if let Some(hand) = variant {
            let lean = [0.09, 0.18, 0.04, 0.13][hand as usize];
            let lift = [0.055, 0.035, 0.075, 0.050][hand as usize] * size;
            // A quicker wrist narrows or opens the upper part of a turn and
            // lifts near the exit. Joined strokes undergo the same continuous
            // transformation, so intersections and distinguishing bars survive.
            for (x, y) in paths.iter_mut().flatten() {
                let t = (*x / width.max(1.)).clamp(0., 1.);
                let rise = axis - *y;
                *x += rise * (lean + (0.5 - t) * 0.14);
                *y -= lift * t * t;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{FontBook, MathWritingStyle, Parameters, render::glyph::Glyphs, text::Node};
    use image::{GrayImage, Luma};
    use imageproc::region_labelling::{Connectivity, connected_components};
    use std::{collections::HashSet, path::PathBuf};

    fn components(mask: &GrayImage) -> u32 {
        let ink = GrayImage::from_fn(mask.width(), mask.height(), |x, y| {
            Luma([u8::from(mask[(x, y)][0] >= 96)])
        });
        *connected_components(&ink, Connectivity::Eight, Luma([0]))
            .iter()
            .max()
            .unwrap()
    }

    #[test]
    fn loose_operators_preserve_their_marks_and_repeat_deterministically() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets");
        let filenames = [
            "云烟体",
            "志莽行书",
            "青叶手写体",
            "李国夫手写体",
            "华阳手写体",
            "悠哉手写体",
            "神韵英子楷书",
            "霞鹜文楷",
            "霞鹜漫黑",
        ];
        let mut problems = std::collections::BTreeSet::new();
        for name in filenames {
            let font = std::fs::read(root.join(format!("{name}.ttf"))).unwrap();
            let book = FontBook::new(&font, &[]).unwrap();
            let mut neat = Glyphs::new(&book);
            let mut loose = Glyphs::with_parameters(
                &book,
                &Parameters {
                    math_writing_style: MathWritingStyle::Loose,
                    perturb_x_sigma: 0.,
                    perturb_y_sigma: 0.,
                    perturb_theta_sigma: 0.,
                    ..Parameters::default()
                },
            )
            .unwrap();
            for size in [18., 37., 72.] {
                for c in "∃∄∀ξςσΣ∑∏∐∫∬∭∮∧∨¬⇒∈∉∇∞+−×÷=≠≡≈±∓<>≤≥⊢⊨⊥⊤".chars()
                {
                    let unit = [Node::Char(c)];
                    let regular = neat.unit(&unit, size, 0).unwrap();
                    let mut samples = HashSet::new();
                    for i in 0..8 {
                        let glyph = loose.unit(&unit, size, i).unwrap();
                        assert!(glyph.mask.iter().any(|&p| p >= 128), "{name} {size} {c}");
                        let expected = match c {
                            '=' | '±' | '∓' | '≈' | '∬' | '≤' | '≥' => Some(2),
                            '≡' | '÷' | '∭' => Some(3),
                            '∃' | '∀' | '∑' | '∏' | '∐' | '∫' | '∮' | 'ξ' => Some(1),
                            _ => None,
                        };
                        if let Some(n) = expected {
                            let observed = components(&glyph.mask);
                            if observed != n {
                                problems.insert(format!("{name} {size} {c} {observed}/{n}"));
                            }
                        }
                        if c == '∀' && size >= 37. {
                            // Across the upper half, the horizontal crossbar remains long
                            // enough to distinguish the quantifier from a tick or V.
                            let w = glyph.mask.width();
                            let h = glyph.mask.height();
                            let bar = (h / 6..h * 3 / 5).any(|y| {
                                let mut run = 0;
                                (0..w).any(|x| {
                                    if glyph.mask[(x, y)][0].max(glyph.mask[(x, y + 1)][0]) >= 96 {
                                        run += 1;
                                    } else {
                                        run = 0;
                                    }
                                    run * 10 >= w * 4
                                })
                            });
                            assert!(bar, "{name} {size} {c} hand {i} lost its crossbar");
                        }
                        if c == '∄' {
                            let uncancelled = loose.unit(&[Node::Char('∃')], size, i).unwrap();
                            assert!(
                                glyph.mask.width() > uncancelled.mask.width() + 1,
                                "{name} {size} hand {i}: cancellation stroke ended on spine"
                            );
                        }
                        if c == '∃' {
                            let mask = &glyph.mask;
                            let three_bars = (mask.width() / 5..mask.width() * 3 / 5).any(|x| {
                                let mut prev = false;
                                let mut runs = 0;
                                for y in 0..mask.height() {
                                    let ink = mask[(x, y)][0] >= 96;
                                    runs += u8::from(ink && !prev);
                                    prev = ink;
                                }
                                runs == 3
                            });
                            assert!(three_bars, "{name} {size} {c} hand {i} lost a bar");
                        }
                        assert_ne!(regular.mask, glyph.mask, "{name} {size} {c} matches neat");
                        assert_eq!(loose.unit(&unit, size, i).unwrap().mask, glyph.mask);
                        samples.insert((glyph.mask.dimensions(), glyph.mask.into_raw()));
                    }
                    if size >= 37. {
                        assert!(
                            samples.len() >= 2,
                            "{name} {size} {c} drew a repeated stamp"
                        );
                    }
                }
                for (a, b) in [('Σ', '∑'), ('σ', 'ς'), ('ξ', 'ζ'), ('∃', '∄'), ('∏', '∐')]
                {
                    let glyph =
                        |s: &mut Glyphs<'_>, c| s.unit(&[Node::Char(c)], size, 1).unwrap().mask;
                    assert_ne!(
                        glyph(&mut loose, a),
                        glyph(&mut loose, b),
                        "{name} {size} {a}/{b}"
                    );
                }
                // ASCII subtraction is what reaches the renderer from the TeX worker.
                let radical = |minus| {
                    Node::Radical(
                        vec![Node::Char('1'), Node::Char(minus), Node::Char('x')],
                        vec![],
                    )
                };
                assert_eq!(
                    loose.unit(&[radical('-')], size, 0).unwrap().mask,
                    loose.unit(&[radical('−')], size, 0).unwrap().mask
                );
                for c in "Page-1，正文123".chars() {
                    let unit = [Node::Char(c)];
                    let a = neat.unit(&unit, size, 0).unwrap();
                    let b = loose.unit(&unit, size, 0).unwrap();
                    assert_eq!(
                        (a.mask, a.left, a.top, a.advance),
                        (b.mask, b.left, b.top, b.advance),
                        "{name} {size} {c}"
                    );
                }
            }
        }
        assert!(problems.is_empty(), "{problems:?}");
    }
}
