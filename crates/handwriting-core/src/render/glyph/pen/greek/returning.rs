//! Quick Greek forms drawn around the math axis, including the profiles
//! required when replaying an older draft.
use super::{Glyph, MathPen, Stroke, quadratic_stroke};
use crate::{Result, render::glyph::PenGesture};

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
impl MathPen {
    pub(super) fn returning_greek(
        &self,
        c: char,
        size: f32,
        gesture: PenGesture,
    ) -> Result<Option<Glyph>> {
        let hand = gesture.hand;
        let joined = hand.is_multiple_of(2);
        let (height, width, strokes): (f32, f32, &[Stroke]) = match c {
            'Σ' => (self.cap * 0.91, 0.76, &[]),
            'σ' if joined => (self.lower * 1.09, 0.91, &[SMALL_SIGMA_LOOP]),
            'σ' => (self.lower * 1.13, 0.84, &[SMALL_SIGMA_KNOT]),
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
            _ => return Ok(None),
        };
        let h = height * size;
        let w = width * h;
        let mut paths = if c == 'Σ' {
            sigma(h, gesture)
        } else {
            strokes
                .iter()
                .map(|stroke| quadratic_stroke(stroke, h))
                .collect()
        };
        if self.freehand_turns && matches!(c, 'ξ' | 'ζ') {
            gesture.shift_turns(h, &mut paths);
        }
        vary_returns(c, h, gesture, &mut paths);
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
}

fn vary_returns(c: char, h: f32, gesture: PenGesture, paths: &mut [Vec<(f32, f32)>]) {
    for (x, y) in paths.iter_mut().flatten() {
        let u = *x / h;
        let v = *y / h;
        match c {
            'Σ' => {
                let down = (v + 0.5).clamp(0., 1.);
                let waist = (1. - v.abs() / 0.4).max(0.);
                *x +=
                    h * u * (0.18 * waist * gesture.entry() + 0.15 * down * down * gesture.exit());
            }
            'ξ' => {
                let tail = (v / 0.50).clamp(0., 1.);
                *x += h * ((u - 0.21) * 0.28 * gesture.entry() + 0.075 * tail * gesture.exit());
                *y += h * tail * 0.055 * gesture.exit();
            }
            _ => {}
        }
    }
}

fn sigma(h: f32, gesture: PenGesture) -> Vec<Vec<(f32, f32)>> {
    let hand = gesture.hand;
    let (cap, waist, waist_y, foot) = match hand {
        0 => (63, 48, -4, 70),
        1 => (59, 44, -1, 74),
        2 => (70, 53, -7, 66),
        _ => (66, 46, -3, 70),
    };
    let corner = (4, -41);
    // The hand can touch down just below the right end of the cap, and
    // flick up independently at release. A shallow turn lies along the bar.
    let entry_depth = ((gesture.entry() + 1.) * 8.).round() as i16;
    let release_lift = ((gesture.exit() + 1.) * 7.).round() as i16;
    let cap_tip = (cap + 1, -46 + entry_depth);
    let cap_turn = (cap - 4, -46);
    // Reverse at the roof, carry the diagonal to the waist, then return
    // all the way to the left before releasing the foot.
    let lifted = hand == 1;
    let mut cap_stroke = if lifted {
        quadratic_stroke(&[corner, (29, -45), cap_turn, (cap, -47), cap_tip], h)
    } else {
        quadratic_stroke(&[cap_tip, (cap, -47), cap_turn, (28, -47), corner], h)
    };
    let fold = quadratic_stroke(
        &[
            if lifted { (9, -33) } else { corner },
            (22, -31),
            (waist - 3, waist_y - 4),
            (waist + 1, waist_y),
            (waist - 4, waist_y + 5),
            (20, 18),
            (3, 37),
            (-1, 42),
            (7, 42),
            (38, 40),
            (foot - 5, 38),
            (foot, 38),
            (foot + 1, 38 - release_lift),
        ],
        h,
    );
    if lifted {
        vec![cap_stroke, fold]
    } else {
        cap_stroke.extend(fold);
        vec![cap_stroke]
    }
}

#[cfg(test)]
mod tests {
    use super::{PenGesture, sigma};

    #[test]
    fn sigma_keeps_its_bars_and_diagonal_return() {
        for hand in 0..4 {
            let sum = sigma(
                100.,
                PenGesture {
                    hand,
                    ..Default::default()
                },
            );
            let span = |y0, y1| {
                sum.iter()
                    .flatten()
                    .filter(|p| (y0..=y1).contains(&p.1))
                    .fold((f32::INFINITY, f32::NEG_INFINITY), |(l, r), p| {
                        (l.min(p.0), r.max(p.0))
                    })
            };
            for (lo, hi) in [span(-48., -39.), span(36., 44.)] {
                assert!(hi - lo >= 53., "hand {hand} lost a horizontal return");
            }
            let waist = span(-8., 1.).1;
            assert!(waist > span(-26., -21.).1 + 8. && waist > span(20., 26.).1 + 8.);
        }
    }

    #[test]
    fn sigma_turns_only_the_ends_of_the_two_bars() {
        for hand in 0..4 {
            let draw = |entry, exit| sigma(100., PenGesture { hand, entry, exit });
            let flat = draw(-7, -7);
            let entry = draw(7, -7);
            let release = draw(-7, 7);
            let top_tip = |p: &[Vec<(f32, f32)>]| {
                if hand == 1 {
                    *p[0].last().unwrap()
                } else {
                    p[0][0]
                }
            };
            let foot_tip = |p: &[Vec<(f32, f32)>]| *p.last().unwrap().last().unwrap();
            assert!(top_tip(&entry).1 - top_tip(&flat).1 >= 12.);
            assert_eq!(foot_tip(&entry), foot_tip(&flat));
            assert!(foot_tip(&flat).1 - foot_tip(&release).1 >= 10.);
            assert_eq!(top_tip(&release), top_tip(&flat));
            let middle = |p: &[Vec<(f32, f32)>]| {
                p.iter()
                    .flatten()
                    .copied()
                    .filter(|(_, y)| y.abs() < 20.)
                    .collect::<Vec<_>>()
            };
            assert_eq!(middle(&flat), middle(&entry));
            assert_eq!(middle(&flat), middle(&release));
        }
    }
}
