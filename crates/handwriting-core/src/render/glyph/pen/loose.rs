//! Loose mathematical hands, expressed as pen movements around the math axis.
//! Reuse the primary face's nib, lowercase and cap measurements at every size.
use super::{Glyph, MathPen, Stroke, quadratic_stroke};
use crate::{Result, render::glyph::PenGesture};

mod folds;
const CANCEL: Stroke = &[(11, 62), (47, 7), (109, -59)];

const SUM_CAP: Stroke = &[(4, -43), (29, -46), (61, -51)];
const SUM_FOLD: Stroke = &[
    (11, -37),
    (22, -24),
    (43, -6),
    (49, -2),
    (41, 4),
    (21, 18),
    (2, 37),
    (-2, 42),
    (13, 41),
    (45, 39),
    (76, 28),
];
const SUM_ROUNDED: Stroke = &[
    (57, -46),
    (43, -36),
    (19, -31),
    (-6, -24),
    (16, -16),
    (62, -3),
    (39, 9),
    (24, 15),
    (7, 24),
    (-11, 38),
    (13, 38),
    (37, 38),
    (68, 25),
];
// Both hands trace two open reversals. The last turn rolls into the
// descending hook, leaving the waist as broad as the upper return.
#[rustfmt::skip]
const XI_KNOT: Stroke = &[
    (4, -51), (18,-42), (46,-42), (20,-35), (9,-21),
    (0,-9), (18,-10), (30,-10), (42,-13), (21,-5), (15,6),
    (9,15), (23,17), (43,19), (49,28), (55,40), (24,53),
];
const XI_ENTRY: Stroke = &[(7, -51), (18, -42), (46, -42)];
#[rustfmt::skip]
const XI_RETURN: Stroke = &[
    (46,-42), (20,-35), (9,-20), (1,-9), (20,-9),
    (34,-10), (41,-14), (22,-4), (15,6), (9,14), (23,17),
    (47,23), (48,34), (49,45), (26,53),
];
const SMALL_SIGMA_LOOP: Stroke = &[
    (93, -41),
    (71, -32),
    (38, -33),
    (17, -34),
    (9, -14),
    (-2, 13),
    (16, 27),
    (35, 40),
    (52, 18),
    (65, -4),
    (53, -17),
    (47, -24),
    (35, -29),
];
const SMALL_SIGMA_KNOT: Stroke = &[
    (83, -35),
    (62, -40),
    (38, -31),
    (9, -23),
    (7, 2),
    (5, 28),
    (25, 28),
    (51, 30),
    (56, 1),
    (60, -21),
    (42, -27),
    (38, -29),
    (34, -27),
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
// These paths describe changes of direction: a short upper return, an
// open waist and a tail written on the same movement. Coordinates are
// authored pen landmarks, in the same units as the other operator strokes.
const WRITTEN_XI: Stroke = &[
    (15, -54),
    (10, -38),
    (37, -41),
    (49, -43),
    (36, -40),
    (13, -31),
    (10, -20),
    (6, -9),
    (23, -7),
    (39, -5),
    (29, -3),
    (6, 4),
    (8, 14),
    (10, 22),
    (31, 24),
    (55, 27),
    (48, 41),
    (44, 48),
    (32, 55),
];
const WRITTEN_ZETA: Stroke = &[
    (10, -49),
    (15, -35),
    (36, -37),
    (50, -40),
    (39, -44),
    (29, -46),
    (16, -24),
    (-2, 3),
    (18, 13),
    (25, 18),
    (40, 19),
    (63, 23),
    (54, 37),
    (51, 46),
    (35, 50),
];
const WRITTEN_INTEGRAL: Stroke = &[
    (58, -42),
    (52, -57),
    (42, -52),
    (30, -49),
    (28, -30),
    (25, -9),
    (20, 15),
    (15, 41),
    (6, 46),
    (-5, 52),
    (-10, 36),
];
const MINUS: Stroke = &[(-1, 4), (25, 2), (74, -6)];
const SHORT_BAR: Stroke = &[(14, 1), (29, 5), (58, -1)];
const PLUS_STEM: Stroke = &[(47, -37), (40, -2), (39, 35)];
const WAVE: Stroke = &[(0, 2), (16, -12), (35, -2), (55, 9), (80, -5)];

impl MathPen {
    pub(in crate::render::glyph) fn loose_operator(
        &self,
        c: char,
        size: f32,
        gesture: Option<PenGesture>,
    ) -> Result<Option<Glyph>> {
        let Some(gesture) = gesture else {
            return Ok(None);
        };
        let hand = gesture.hand;
        let joined = hand.is_multiple_of(2);
        // Coordinates are hundredths of the pen height around the axis.
        let (height, width, strokes): (f32, f32, &[Stroke]) = match c {
            '∃' => (self.cap * 0.94, 0.72, &[]),
            '∄' => (self.cap * 0.94, 0.85, &[]),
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
            'Σ' => (self.cap * 0.91, 0.76, &[]),
            '∑' if joined => (self.cap * 1.20 * 0.93, 0.70, &[SUM_ROUNDED]),
            '∑' => (self.cap * 1.20, 0.78, &[SUM_CAP, SUM_FOLD]),
            'σ' if joined => (self.lower * 1.09, 0.91, &[SMALL_SIGMA_LOOP]),
            'σ' => (self.lower * 1.13, 0.84, &[SMALL_SIGMA_KNOT]),
            '∏' => (
                self.cap * 1.17,
                0.83,
                &[
                    &[
                        (-2, -33),
                        (30, -35),
                        (75, -45),
                        (83, -48),
                        (79, -37),
                        (71, 0),
                        (73, 34),
                    ],
                    &[(18, -39), (21, -8), (9, 46)],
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
            '∫' | '∬' | '∭' | '∮' if self.freehand_turns => {
                (self.cap * 1.42, 0.64, &[WRITTEN_INTEGRAL])
            }
            '∫' | '∬' | '∭' | '∮' => (self.cap * 1.42, 0.51, &[INTEGRAL]),
            'ξ' if self.freehand_turns => (self.cap, 0.58, &[WRITTEN_XI]),
            'ζ' if self.freehand_turns => (self.cap, 0.66, &[WRITTEN_ZETA]),
            'ξ' if joined => (self.cap * 1.05, 0.57, &[XI_KNOT]),
            'ξ' => (self.cap, 0.57, &[XI_ENTRY, XI_RETURN]),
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
            '+' if joined => (
                self.height,
                0.71,
                &[
                    &[(3, 6), (37, 3), (70, -6)],
                    &[(45, -30), (37, -4), (33, 19)],
                ],
            ),
            '+' => (
                self.height,
                0.70,
                &[
                    &[(2, 1), (29, 6), (68, -2)],
                    &[(39, -21), (39, 4), (33, 32)],
                ],
            ),
            '−' => (self.height, 0.82, &[MINUS]),
            '=' | '≡' | '≈' | '≠' | '±' | '∓' | '÷' => (self.height, 0.82, &[]),
            '×' if joined => (
                self.height,
                0.67,
                &[
                    &[(16, -23), (36, -6), (60, 26)],
                    &[(70, -32), (40, -9), (0, 31)],
                ],
            ),
            '×' => (
                self.height,
                0.71,
                &[
                    &[(5, -29), (27, -7), (63, 24)],
                    &[(58, -28), (42, -6), (12, 27)],
                ],
            ),
            '≤' | '≥' => (
                self.height * 0.97,
                0.87,
                &[&[
                    (8, -36),
                    (37, -23),
                    (72, -8),
                    (82, -3),
                    (71, 1),
                    (40, 11),
                    (17, 23),
                ]],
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
            '∃' | '∄' => {
                paths = folds::exists(h, hand, self.legacy_shaped_strokes);
                if c == '∄' {
                    paths.push(quadratic_stroke(CANCEL, h));
                }
            }
            'Σ' => paths = folds::sigma(h, gesture),
            '≤' | '≥' => {
                let clearance = (h * 0.22).max(self.thickness(size) + 3.4);
                let y = h * 0.23 + clearance;
                let (start, end) = if joined { (0.13, 0.66) } else { (0.24, 0.76) };
                paths.push(vec![(start * h, y), (end * h, y - h * 0.16)]);
                if c == '≤' {
                    for (x, _) in paths.iter_mut().flatten() {
                        *x = w - *x;
                    }
                }
            }
            '=' | '≈' | '≠' => {
                let stroke = if c == '≈' { WAVE } else { MINUS };
                let mut top = translated(stroke, 0., -gap / 2.);
                // The faster stroke is shorter and starts farther in. Its bow
                // still runs in the same direction at small sizes (≈/≠).
                let (length, inset) = if joined { (0.53, 0.18) } else { (0.70, 0.03) };
                for (x, y) in &mut top {
                    *y += *x * if joined { 0.05 } else { -0.04 };
                    *x = *x * length + inset * h;
                }
                paths.push(top);
                paths.push(translated(stroke, 0., gap / 2.));
                if c == '≠' {
                    let reach = gap / 2. + (h * 0.20).max(1.5);
                    let (toe, tip) = if joined { (0.24, 0.57) } else { (0.13, 0.70) };
                    paths.push(vec![(h * toe, reach * 1.25), (h * tip, -reach * 1.21)]);
                }
            }
            '≡' => {
                for (i, inset) in [0.05, 0., -0.02].into_iter().enumerate() {
                    let stroke = if i == 1 { SHORT_BAR } else { MINUS };
                    paths.push(translated(stroke, inset * h, (i as f32 - 1.) * gap));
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
                // The wider upper and lower hooks of the written integral need
                // room between neighboring strokes, including in heavy faces.
                let spacing = if self.freehand_turns { 0.43 } else { 0.29 };
                let pitch = h * spacing + (self.thickness(size) + 2.4).max(h * 0.055);
                for i in 1..(if c == '∬' { 2 } else { 3 }) {
                    paths.push(translated(
                        if self.freehand_turns {
                            WRITTEN_INTEGRAL
                        } else {
                            INTEGRAL
                        },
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
        if self.freehand_turns && matches!(c, 'ξ' | 'ζ' | '∫' | '∬' | '∭' | '∮') {
            // Move the upper and lower turns separately in pen coordinates.
            // A contour integral's central ring stays attached to its stem.
            for (x, y) in paths.iter_mut().flatten() {
                let v = *y / h;
                let upper = ((-v - 0.16) / 0.34).clamp(0., 1.);
                let lower = ((v - 0.08) / 0.42).clamp(0., 1.);
                *x += h * (0.09 * upper * gesture.entry() - 0.105 * lower * gesture.exit());
                *y += h * (0.055 * upper * gesture.entry() + 0.09 * lower * gesture.exit());
            }
        }
        gesture.shape_returns(c, h, &mut paths);
        let axis = match c {
            'Σ' => -h * 0.46,
            'σ' => -h * 0.34,
            _ => size * self.axis,
        };
        for (_, y) in paths.iter_mut().flatten() {
            *y += axis;
        }
        self.style_paths(size, w, axis, &mut paths, Some(hand));
        if self.variable_contact && PenGesture::uses_contact(c) {
            return self
                .draw_contact(self.thickness(size), w + size * 0.08, &paths, Some(gesture))
                .map(Some);
        }
        self.draw_shaped(size, w + size * 0.08, &paths).map(Some)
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
        let mut distinct_cap_fonts = 0;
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
                    let mut sum_lifts = HashSet::new();
                    for i in 0..8 {
                        let glyph = loose.unit(&unit, size, i).unwrap();
                        assert!(glyph.mask.iter().any(|&p| p >= 128), "{name} {size} {c}");
                        let expected = match c {
                            '=' | '±' | '∓' | '≈' | '∬' | '≤' | '≥' => Some(2),
                            '≡' | '÷' | '∭' => Some(3),
                            '∃' | '∀' | '∏' | '∐' | '∫' | '∮' => Some(1),
                            '∑' | 'ξ' => {
                                // A writer may lift after the entry stroke.
                                assert!(
                                    matches!(components(&glyph.mask), 1 | 2),
                                    "{name} {size} {c}"
                                );
                                None
                            }
                            _ => None,
                        };
                        if let Some(n) = expected {
                            let observed = components(&glyph.mask);
                            if observed != n {
                                problems.insert(format!("{name} {size} {c} {observed}/{n}"));
                            }
                        }
                        if c == '∑' && size == 72. {
                            sum_lifts.insert(components(&glyph.mask));
                        }
                        if c == '⇒' {
                            let mask = &glyph.mask;
                            let runs_at = |x| {
                                let mut count = 0;
                                let mut previous = false;
                                for y in 0..mask.height() {
                                    let ink = mask[(x, y)][0] >= 96;
                                    count += u32::from(ink && !previous);
                                    previous = ink;
                                }
                                count
                            };
                            let w = mask.width();
                            assert!(
                                (0..w / 4).any(|x| runs_at(x) == 1),
                                "{name} {size} hand {i}: both shaft tails start together"
                            );
                            assert!(
                                (w / 3..2 * w / 3).any(|x| runs_at(x) == 2),
                                "{name} {size} hand {i}: double arrow lost a shaft"
                            );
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
                            let three_bars = (mask.width() / 4..mask.width() * 9 / 10).any(|x| {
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
                    if c == '∑' && size == 72. {
                        // A broad nib may cover a short pen lift, especially
                        // in a low-cap-height face.
                        assert!(sum_lifts.contains(&1), "{name} has no continuous sum");
                        distinct_cap_fonts += usize::from(sum_lifts.contains(&2));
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
        assert!(
            distinct_cap_fonts > 0,
            "the lifted cap should remain visibly separate on thin-nib faces"
        );
    }
}
