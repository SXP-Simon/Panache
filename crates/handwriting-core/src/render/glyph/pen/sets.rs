//! Handwritten set notation for missing glyphs and the reviewed Li Guofu print outlines.
use super::{Glyph, MathPen, Stroke, is_li_guofu, quadratic_stroke};
use crate::{Result, fine_edit::LayoutVersion, fonts::visible_glyph};
use fontdue::Font;

const CUP: Stroke = &[
    (5, -52),
    (1, -32),
    (4, 6),
    (5, 47),
    (38, 45),
    (71, 46),
    (80, 14),
    (91, -22),
    (89, -44),
];
const CONTAINS: Stroke = &[
    (88, -42),
    (65, -48),
    (36, -43),
    (7, -40),
    (5, -6),
    (1, 31),
    (33, 39),
    (53, 45),
    (90, 33),
];
// A brisk membership sign is a single open bowl and a separate dash.
// One hand clips its entrance; the other lets the bar run across the turn.
const OPEN_MEMBER: Stroke = &[
    (65, -44),
    (29, -32),
    (15, -9),
    (-3, 22),
    (24, 34),
    (45, 44),
    (77, 31),
];
const HOOKED_MEMBER: Stroke = &[
    (73, -30),
    (49, -48),
    (23, -25),
    (-5, 3),
    (8, 25),
    (21, 44),
    (64, 28),
];
const SQUARE_CUP: Stroke = &[
    (6, -49),
    (4, -10),
    (5, 32),
    (4, 41),
    (11, 41),
    (50, 43),
    (80, 38),
    (86, 38),
    (86, 32),
    (86, -7),
    (90, -46),
];
const SQUARE_SIDE: Stroke = &[
    (90, -44),
    (49, -42),
    (12, -42),
    (4, -42),
    (5, -36),
    (4, 1),
    (5, 33),
    (5, 40),
    (11, 40),
    (49, 41),
    (91, 34),
];
const COMPLEMENT: Stroke = &[
    (72, -44),
    (46, -63),
    (25, -35),
    (9, -14),
    (10, 10),
    (9, 46),
    (34, 48),
    (54, 51),
    (72, 35),
];
const BRACE: Stroke = &[
    (35, -51),
    (17, -50),
    (17, -29),
    (19, -8),
    (4, -1),
    (18, 3),
    (16, 23),
    (13, 48),
    (33, 51),
];
const EMPTY: Stroke = &[
    (50, -43),
    (20, -45),
    (11, -13),
    (-1, 29),
    (29, 42),
    (61, 58),
    (81, 23),
    (104, -24),
    (72, -39),
    (63, -45),
    (50, -43),
];

impl MathPen {
    pub(in crate::render::glyph) fn set_symbol(
        &self,
        font: &Font,
        c: char,
        size: f32,
        version: LayoutVersion,
        variant: Option<u8>,
        prefer_pen: bool,
    ) -> Result<Option<Glyph>> {
        if !prefer_pen && version < LayoutVersion::Fine7 {
            return Ok(None);
        }
        let stroke = match c {
            '∪' | '∩' | '⋃' | '⋂' | '⊎' | '⨄' | '⋒' | '⋓' => CUP,
            '⊔' | '⊓' | '⨆' | '⨅' => SQUARE_CUP,
            '⊏' | '⊐' | '⊑' | '⊒' | '⋢' | '⋣' => SQUARE_SIDE,
            '∈' | '∉' | '∋' | '∌' | '⊂' | '⊃' | '⊆' | '⊇' | '⊄' | '⊅' | '⊈' | '⊉' | '⊊' | '⊋'
            | '⫅' | '⫆' | '⫋' | '⫌' | '⋐' | '⋑' => CONTAINS,
            '{' | '}' => BRACE,
            '∅' => EMPTY,
            '∁' => COMPLEMENT,
            '∖' => &[(10, -46), (41, -9), (77, 41)],
            _ => return Ok(None),
        };
        let member = matches!(c, '∈' | '∋' | '∉' | '∌');
        let stroke = match (member, variant) {
            (true, Some(0 | 2)) => OPEN_MEMBER,
            (true, Some(_)) => HOOKED_MEMBER,
            _ => stroke,
        };
        if !prefer_pen && variant.is_none() && !is_li_guofu(font) && visible_glyph(font, c) {
            return Ok(None);
        }

        // In the compound bowls the closest center lines are about 0.24 of the
        // outline height apart. Reserve a pixel gap after stroking and rounding.
        let compound_height =
            (self.height * size).max(((self.thickness(size) + 2.8) / 0.24).min(size));
        let height = match c {
            '{' | '}' => size * self.cap * 1.18,
            '⋃' | '⋂' | '⨅' | '⨆' => size * self.cap * 1.35,
            '⨄' => (size * self.cap * 1.35).max(compound_height * 1.18),
            '⊎' | '⋒' | '⋓' | '⋐' | '⋑' => compound_height,
            '∁' => size * self.cap,
            _ => size * self.height,
        };
        let width = height
            * match c {
                '{' | '}' => 0.40,
                '∖' | '∁' => 0.83,
                _ => 0.96,
            };
        let mut paths = vec![quadratic_stroke(stroke, height)];
        match c {
            '∈' | '∉' | '∋' | '∌' => {
                let bar = match variant {
                    Some(0 | 2) => &[(-3, 7), (30, 4), (73, -2)],
                    Some(_) => &[(4, 5), (26, 2), (48, -3)],
                    None => &[(5, -5), (40, -7), (78, -5)],
                };
                paths.push(quadratic_stroke(bar, height))
            }
            '⊎' | '⨄' => {
                paths.push(quadratic_stroke(&[(28, -8), (44, -9), (59, -8)], height));
                paths.push(quadratic_stroke(&[(44, -25), (44, -9), (43, 9)], height));
            }
            '⋒' | '⋓' => {
                let inner = paths[0]
                    .iter()
                    .map(|&(x, y)| (height * 0.27 + x * 0.41, y * 0.58 - height * 0.20))
                    .collect();
                paths.push(inner);
            }
            '⋐' | '⋑' => {
                let inner = paths[0]
                    .iter()
                    .map(|&(x, y)| (height * 0.29 + x * 0.62, y * 0.34 - height * 0.04))
                    .collect();
                paths.push(inner);
            }
            _ => {}
        }
        let bars = match c {
            '⫅' | '⫆' | '⫋' | '⫌' => 2,
            '⊆' | '⊇' | '⊈' | '⊉' | '⊊' | '⊋' | '⊑' | '⊒' | '⋢' | '⋣' => 1,
            _ => 0,
        };
        let bar_shift = if bars == 2 { height * 0.12 } else { 0. };
        for (x, y) in paths.iter_mut().flatten() {
            if matches!(
                c,
                '∋' | '∌'
                    | '⊃'
                    | '⊅'
                    | '⊇'
                    | '⊉'
                    | '⊋'
                    | '⊐'
                    | '⊒'
                    | '⋣'
                    | '⫆'
                    | '⫌'
                    | '⋑'
                    | '}'
            ) {
                *x = width - *x;
            }
            if matches!(c, '∩' | '⋂' | '⊓' | '⨅' | '⋒') {
                *y = -*y;
            }
            if bars > 0 {
                *y = *y * 0.76 - height * 0.12 - bar_shift;
            }
        }
        if bars > 0 {
            // Separate the bowl and all comparison bars even with broad nibs.
            let clearance = (height * 0.24).max(self.thickness(size) + 2.);
            let first = height * 0.20 + clearance - bar_shift;
            let mut y = first;
            for _ in 0..bars {
                paths.push(vec![(width * 0.04, y), (width * 0.91, y - height * 0.035)]);
                y += clearance;
            }
            if matches!(c, '⊊' | '⊋' | '⫋' | '⫌') {
                // Strict inclusion crosses the comparison bar(s) alone.
                let last = y - clearance;
                paths.push(vec![
                    (width * 0.40, last + height * 0.14),
                    (width * 0.57, first - clearance * 0.46),
                ]);
            }
        }
        if matches!(c, '∅' | '∉' | '∌' | '⊄' | '⊅' | '⊈' | '⊉' | '⋢' | '⋣') {
            // Keep the cancellation stroke rising in both directions of a relation.
            paths.push(quadratic_stroke(&[(16, 55), (49, 4), (80, -56)], height));
        }

        let axis = self.axis * size;
        for (_, y) in paths.iter_mut().flatten() {
            *y += axis;
        }
        self.style_paths(size, width, axis, &mut paths, variant);
        let advance = width + size * 0.08;
        if variant.is_some() {
            self.draw_shaped(size, advance, &paths).map(Some)
        } else {
            self.draw(size, advance, &paths).map(Some)
        }
    }
}
