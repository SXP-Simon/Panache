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
    ) -> Result<Option<Glyph>> {
        if version < LayoutVersion::Fine7 {
            return Ok(None);
        }
        let stroke = match c {
            '∪' | '∩' | '⋃' | '⋂' => CUP,
            '∈' | '∉' | '∋' | '∌' | '⊂' | '⊃' | '⊆' | '⊇' | '⊄' | '⊅' | '⊈' | '⊉' | '⊊' | '⊋' => {
                CONTAINS
            }
            '{' | '}' => BRACE,
            '∅' => EMPTY,
            '∖' => &[(10, -46), (41, -9), (77, 41)],
            _ => return Ok(None),
        };
        if !is_li_guofu(font) && visible_glyph(font, c) {
            return Ok(None);
        }

        let height = size
            * match c {
                '{' | '}' => self.cap * 1.18,
                '⋃' | '⋂' => self.cap * 1.35,
                _ => self.height,
            };
        let width = height
            * match c {
                '{' | '}' => 0.40,
                '∖' => 0.83,
                _ => 0.96,
            };
        let mut paths = vec![quadratic_stroke(stroke, height)];
        if matches!(c, '∈' | '∉' | '∋' | '∌') {
            paths.push(quadratic_stroke(&[(5, -5), (40, -7), (78, -5)], height));
        }
        let underlined = matches!(c, '⊆' | '⊇' | '⊈' | '⊉' | '⊊' | '⊋');
        for (x, y) in paths.iter_mut().flatten() {
            if matches!(c, '∋' | '∌' | '⊃' | '⊅' | '⊇' | '⊉' | '⊋' | '}') {
                *x = width - *x;
            }
            if matches!(c, '∩' | '⋂') {
                *y = -*y;
            }
            if underlined {
                *y = *y * 0.76 - height * 0.12;
            }
        }
        if underlined {
            // Leave a pen lift under the bowl even at small sizes and with broad nibs.
            let clearance = (height * 0.24).max(self.thickness(size) + 2.0);
            let y = height * 0.20 + clearance;
            paths.push(vec![(width * 0.04, y), (width * 0.91, y - height * 0.035)]);
            if matches!(c, '⊊' | '⊋') {
                // Strict inclusion crosses the lower bar alone, unlike ⊈ and ⊉.
                paths.push(vec![
                    (width * 0.40, y + height * 0.14),
                    (width * 0.57, y - clearance * 0.46),
                ]);
            }
        }
        if matches!(c, '∅' | '∉' | '∌' | '⊄' | '⊅' | '⊈' | '⊉') {
            // Keep the cancellation stroke rising in both directions of a relation.
            paths.push(quadratic_stroke(&[(16, 55), (49, 4), (80, -56)], height));
        }

        let axis = self.axis * size;
        for (_, y) in paths.iter_mut().flatten() {
            *y += axis;
        }
        self.slant_paths(axis, &mut paths);
        self.draw(size, width + size * 0.08, &paths).map(Some)
    }
}
