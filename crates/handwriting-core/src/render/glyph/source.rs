//! Precedence for a Unicode character. The cache and formula layout call this
//! same dispatch for both standalone characters and characters in math nodes.
use super::{Glyph, Glyphs, PenGesture, pen::greek};
use crate::{MathWritingStyle, Result, fine_edit::LayoutVersion};
use fontdue::Font;
use image::GrayImage;

impl Glyphs<'_> {
    pub(super) fn character_gesture(&mut self, c: char) -> Option<PenGesture> {
        let fine30_or_svg = self.written_fine30 || self.book.is_single_line();
        if self.math_writing_style == MathWritingStyle::Loose
            && (matches!(c, '+' | '=' | '<' | '>' | '{' | '}' | '±' | 'µ' | '×' | '÷' | '¬' |
                '\u{0370}'..='\u{03ff}' | '\u{2100}'..='\u{22ff}' | '\u{2a00}'..='\u{2aff}')
                || (self.book.is_single_line()
                    && matches!(c, '(' | ')' | '[' | ']' | '|' | '\\' | '∣'))
                || (fine30_or_svg
                    && (matches!(
                        c,
                        '\u{2032}'..='\u{2037}'
                            | '\u{2057}'
                            | '\u{2308}'..='\u{230b}'
                            | '\u{2329}' | '\u{232a}'
                            | '\u{27e6}'..='\u{27ed}'
                            | '⦇' | '⦈' | '⦉' | '⦊'
                            | '⟮' | '⟯' | '⎰' | '⎱' | '⦵'
                            | '⌜' | '⌝' | '⌞' | '⌟' | '〚' | '〛'
                            | '⌢' | '⌣' | '⟼'
                            | '⟻' | '⟵' | '⟶' | '⟷' | '⟸' | '⟹' | '⟺'
                            | '□' | '■' | '◊' | '▹' | '‖'
                            | '·' | '•' | '◦' | '°' | '‰' | '‱' | '†' | '‡' | '–'
                            | '℃' | '℉'
                    ) || crate::fonts::CALLIGRAPHIC_CAPITALS.contains(c)
                        || crate::fonts::BLACKBOARD_CAPITALS.contains(c)
                        || crate::fonts::FRAKTUR_LETTERS.contains(c))))
        {
            Some(self.symbol_gesture(c))
        } else {
            None
        }
    }

    pub(super) fn draw_character(
        &mut self,
        c: char,
        size: f32,
        uses_latin: bool,
        gesture: Option<PenGesture>,
        stroke_offset: i8,
    ) -> Result<Glyph> {
        if let Some(svg_glyph) = self.book.single_line_or_synthetic(c) {
            return self.draw_single_line_polylines(
                &svg_glyph.polylines,
                svg_glyph.advance_em,
                size,
                stroke_offset,
            );
        }
        let is_svg = self.book.is_single_line();
        let fine30_or_svg = self.written_fine30 || is_svg;
        if self.written_calculus
            && let Some(glyph) = self.pen.calculus(c, size, gesture)?
        {
            return Ok(glyph);
        }
        if fine30_or_svg && let Some(glyph) = self.pen.bracket(c, size, gesture)? {
            return Ok(glyph);
        }
        if fine30_or_svg
            && (is_svg || !crate::fonts::visible_glyph(self.book.primary(), c))
            && let Some(glyph) = self.pen.bare_delimiter(c, size, gesture)?
        {
            return Ok(glyph);
        }
        if fine30_or_svg {
            if let Some(glyph) = self.pen.blackboard(c, size, gesture)? {
                return Ok(glyph);
            }
            if let Some(glyph) = self.pen.fraktur(c, size, gesture)? {
                return Ok(glyph);
            }
            if let Some(glyph) = self.pen.script_letter(c, size, gesture)? {
                return Ok(glyph);
            }
            if let Some(glyph) = self.pen.human_operator(c, size, gesture)? {
                return Ok(glyph);
            }
            if matches!(c, '℃' | '℉')
                && let Some(deg) =
                    self.pen
                        .primes_and_operators(self.book.primary(), '°', size, gesture)?
            {
                let letter = if c == '℃' { 'C' } else { 'F' };
                let body = if self.book.has_single_line(letter) {
                    // Reuse the glyph cache directly; single-line paths never erode
                    // coverage, and keeping thinnest_script untouched avoids cache-order drift.
                    let letter_offset = (self.latin_thickness * 10.).round() as i8;
                    self.glyph_at_size(letter, size, true, letter_offset)?
                } else {
                    let base_font = match self.latin_font {
                        Some(font) if crate::fonts::visible_glyph(font, letter) => font,
                        _ => self.book.for_char(letter),
                    };
                    Self::rasterize_font_glyph(base_font, letter, size)?
                };
                let gap = (size * 0.02).round() as i32;
                let offset_x = deg.advance.round() as i32 + gap;
                let advance = offset_x as f32 + body.advance;
                return Glyphs::compose(advance, vec![(deg, 0, 0), (body, offset_x, 0)], vec![]);
            }
        }
        // Greek fast forms have their own recipes; loose operators match a
        // disjoint set. Neither tier attempts a font fallback.
        if let Some(glyph) = self.pen.quick_greek(c, size, gesture)? {
            return Ok(glyph);
        }
        if let Some(glyph) = self.pen.loose_operator(c, size, gesture)? {
            return Ok(glyph);
        }
        // Single-line SVG fonts commonly omit math operators (`+`, `=`, `<`, `>`, etc.).
        // Draw them with MathPen single-line strokes instead of falling back to the helper
        // TTF outline (`Handlee`), leaving TTF/OTF primary fonts untouched.
        if is_svg
            && gesture.is_none()
            && matches!(
                c,
                '+' | '='
                    | '<'
                    | '>'
                    | '±'
                    | '∓'
                    | '×'
                    | '÷'
                    | '−'
                    | '≠'
                    | '≡'
                    | '≈'
                    | '≤'
                    | '≥'
                    | '¬'
            )
            && let Some(glyph) = self
                .pen
                .loose_operator(c, size, Some(PenGesture::default()))?
        {
            return Ok(glyph);
        }
        // In Neat Fine30 mode (or single-line SVG mode), avoid print-font fallback
        // for Greek letters and operators missing from the handwriting primary face.
        if fine30_or_svg
            && gesture.is_none()
            && (is_svg
                || super::pen::is_li_guofu(self.book.primary())
                || !crate::fonts::visible_glyph(self.book.primary(), c))
        {
            if matches!(
                c,
                'δ' | 'γ'
                    | 'η'
                    | 'ι'
                    | 'ν'
                    | 'υ'
                    | 'χ'
                    | 'ξ'
                    | 'ς'
                    | 'ϖ'
                    | 'ϐ'
                    | 'Γ'
                    | 'Θ'
                    | 'ϴ'
                    | 'Λ'
                    | 'Ξ'
                    | 'Π'
                    | 'Υ'
                    | 'Ψ'
            ) && let Some(glyph) = self.pen.quick_greek(c, size, Some(PenGesture::default()))?
            {
                return Ok(glyph);
            }
            if matches!(c, '⊥' | '⊤' | '∧' | '∨' | '≡' | '≈' | '±' | '∓' | '×' | '÷')
                && let Some(glyph) =
                    self.pen
                        .loose_operator(c, size, Some(PenGesture::default()))?
            {
                return Ok(glyph);
            }
        }

        let variant = gesture.map(|g| g.hand);
        if (self.written_kappas || is_svg)
            && let Some(letter) = greek::neat_kappa(self.book.primary(), c, size, is_svg)
        {
            return self.pen.draw_greek(letter, size, None);
        }
        let font_char = match greek::source(
            self.book.primary(),
            c,
            self.layout_version,
            gesture.is_some(),
            is_svg,
        ) {
            greek::GlyphSource::Pen(letter) => return self.pen.draw_greek(letter, size, gesture),
            greek::GlyphSource::Font(font_char) => font_char,
        };

        if matches!(c, '√' | '∛' | '∜')
            && (gesture.is_some() || self.layout_version >= LayoutVersion::Fine14)
        {
            return self.standalone_radical(c, size, gesture);
        }
        if let Some(glyph) = self.circled(c, size)? {
            return Ok(glyph);
        }
        if let Some(glyph) = self.pen.set_symbol(
            self.book.primary(),
            c,
            size,
            self.layout_version,
            variant,
            is_svg,
        )? {
            return Ok(glyph);
        }
        if self.written_integrals
            && let Some(glyph) =
                self.pen
                    .integrals_symbol(self.book.primary(), c, size, gesture, fine30_or_svg)?
        {
            return Ok(glyph);
        }
        if fine30_or_svg
            && let Some(glyph) = self.pen.operator(self.book.primary(), c, size, gesture)?
        {
            return Ok(glyph);
        }
        if fine30_or_svg
            && let Some(glyph) =
                self.pen
                    .inequality_relation(self.book.primary(), c, size, gesture)?
        {
            return Ok(glyph);
        }
        if fine30_or_svg
            && let Some(glyph) = self
                .pen
                .algebra_symbol(self.book.primary(), c, size, gesture)?
        {
            return Ok(glyph);
        }
        if fine30_or_svg
            && let Some(glyph) = self
                .pen
                .arrow_symbol(self.book.primary(), c, size, gesture)?
        {
            return Ok(glyph);
        }
        if fine30_or_svg
            && let Some(glyph) =
                self.pen
                    .definition_symbol(self.book.primary(), c, size, gesture)?
        {
            return Ok(glyph);
        }
        if fine30_or_svg
            && let Some(glyph) = self
                .pen
                .forcing_symbol(self.book.primary(), c, size, gesture)?
        {
            return Ok(glyph);
        }
        if fine30_or_svg
            && let Some(glyph) = self
                .pen
                .corner_symbol(self.book.primary(), c, size, gesture)?
        {
            return Ok(glyph);
        }
        if fine30_or_svg
            && let Some(glyph) =
                self.pen
                    .divisibility_symbol(self.book.primary(), c, size, gesture)?
        {
            return Ok(glyph);
        }
        if fine30_or_svg
            && let Some(glyph) =
                self.pen
                    .primes_and_operators(self.book.primary(), c, size, gesture)?
        {
            return Ok(glyph);
        }
        if self.written_harpoons && matches!(c, '⇌' | '⇋') {
            return self
                .pen
                .harpoons(size, (size * 0.90).max(8.), c == '⇋', variant);
        }
        if let Some(glyph) = self.pen.symbol(c, size, variant)? {
            return Ok(glyph);
        }

        // uses_latin comes from the original character. A Greek character
        // borrowing the paper font's Latin outline keeps its Greek sizing.
        let font = match self.latin_font {
            Some(font) if uses_latin && crate::fonts::visible_glyph(font, font_char) => font,
            _ => self.book.for_char(font_char),
        };
        let mut glyph = Self::rasterize_font_glyph(font, font_char, size)?;
        if let Some(touch) = gesture
            && self.pen.variable_contact
            && PenGesture::uses_contact(c)
            && font.lookup_glyph_index(font_char) != 0
        {
            touch.adjust_outline(&mut glyph.mask, self.pen.thickness(size));
        }
        Ok(glyph)
    }

    pub(super) fn draw_single_line_polylines(
        &self,
        polylines: &[Vec<(f32, f32)>],
        advance_em: f32,
        size: f32,
        stroke_offset: i8,
    ) -> Result<Glyph> {
        let advance = advance_em * size;
        if polylines.is_empty() {
            return Ok(Glyph::empty(advance));
        }
        let (mut min_px, mut min_py) = (f32::INFINITY, f32::INFINITY);
        let (mut max_px, mut max_py) = (f32::NEG_INFINITY, f32::NEG_INFINITY);
        for poly in polylines {
            for &(x_em, y_em) in poly {
                let (px, py) = (x_em * size, y_em * size);
                if px.is_finite() && py.is_finite() {
                    min_px = min_px.min(px);
                    min_py = min_py.min(py);
                    max_px = max_px.max(px);
                    max_py = max_py.max(py);
                }
            }
        }
        if !min_px.is_finite() || !min_py.is_finite() {
            return Ok(Glyph::empty(advance));
        }
        let diameter = (self.pen.thickness(size) + f32::from(stroke_offset) * 0.2).clamp(1.0, 16.0);
        let pad = (diameter * 0.5 + 1.5).ceil();
        let min_x = (min_px - pad).floor() as i32;
        let min_y = (min_py - pad).floor() as i32;
        let max_x = (max_px + pad).ceil() as i32;
        let max_y = (max_py + pad).ceil() as i32;
        let w = (max_x - min_x + 1).max(1) as u32;
        let h = (max_y - min_y + 1).max(1) as u32;
        Self::check_size(w, h)?;
        let mut mask = GrayImage::new(w, h);
        let mut rec = super::native::Recorder::new(self.pen.record_paths);
        for poly in polylines {
            if poly.len() < 2 {
                continue;
            }
            let local = |p: (f32, f32)| (p.0 * size - min_x as f32, p.1 * size - min_y as f32);
            for pair in poly.windows(2) {
                super::stroke::round_segment(
                    &mut mask,
                    local(pair[0]),
                    local(pair[1]),
                    diameter,
                    0.,
                    false,
                );
            }
            rec.line(poly.iter().copied().map(local));
        }
        let glyph = Glyph {
            native: rec.finish(),
            mask,
            advance,
            left: min_x,
            top: min_y,
            ink: true,
        };
        Ok(Self::trim(glyph))
    }

    pub(in crate::render) fn single_line_ligature(
        &self,
        chars: &[char],
        size: f32,
    ) -> Option<(usize, Result<Glyph>)> {
        let svg = self.book.single_line_font()?;
        let (len, glyph) = svg.match_ligature(chars)?;
        let built = self
            .draw_single_line_polylines(&glyph.polylines, glyph.advance_em, size, 0)
            .map(|g| g.keep_single_line_bearings(size));
        Some((len, built))
    }

    pub(super) fn rasterize_font_glyph(font: &Font, c: char, size: f32) -> Result<Glyph> {
        let (m, data) = font.rasterize(c, size);
        let advance = m.advance_width.max((m.xmin + m.width as i32) as f32);
        let glyph = if m.width == 0 || m.height == 0 {
            Glyph::empty(advance)
        } else {
            Self::check_size(m.width as u32, m.height as u32)?;
            Glyph {
                native: None,
                mask: GrayImage::from_raw(m.width as u32, m.height as u32, data).unwrap(),
                advance,
                left: m.xmin,
                top: -(m.height as i32) - m.ymin,
                ink: true,
            }
        };
        // 2026-10-15：裁去栅格化器的空白外缘，避免间距由透明 padding 决定。
        Ok(if glyph.ink { Self::trim(glyph) } else { glyph })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Parameters, fonts::LatinFont, render::glyph::tests::book};

    #[test]
    fn script_offsets_are_independent_of_font_routing_and_glyph_cache() {
        let book = book("李国夫手写体");
        for latin_digits in [false, true] {
            let mut p = Parameters {
                latin_font: Some(LatinFont::Kalam),
                latin_digits,
                ..Default::default()
            };
            let mut plain = Glyphs::with_parameters(&book, &p).unwrap();
            p.latin_thickness = 0.6;
            p.digit_thickness = -0.4;
            let mut tuned = Glyphs::with_parameters(&book, &p).unwrap();
            let mass = |g: &Glyph| g.mask.iter().map(|a| u64::from(*a)).sum::<u64>();
            for c in ['A', 'z', '8', '0', '中', 'Α', '+', '√'] {
                let a = plain.glyph(c, 48.).unwrap();
                let b = tuned.glyph(c, 48.).unwrap();
                assert_eq!(a.advance, b.advance);
                assert_eq!(b.mask, tuned.glyph(c, 48.).unwrap().mask);
                if c.is_ascii_alphabetic() {
                    assert!(mass(&b) > mass(&a));
                    assert!(b.left < a.left && b.top < a.top);
                } else if c.is_ascii_digit() {
                    assert!(mass(&b) > 0 && mass(&b) < mass(&a));
                } else {
                    assert_eq!(a.mask, b.mask);
                }
            }
        }
    }

    #[test]
    fn greek_font_alias_keeps_the_paper_face_and_size_with_a_latin_override() {
        let book = book("李国夫手写体");
        let mut p = Parameters {
            math_writing_style: MathWritingStyle::Loose,
            seed: 23,
            ..Parameters::default()
        };
        let mut paper = Glyphs::with_parameters(&book, &p).unwrap();
        p.latin_font = Some(LatinFont::ShadowsIntoLight);
        p.latin_font_scale = 135;
        let mut override_latin = Glyphs::with_parameters(&book, &p).unwrap();
        let expected = paper.unit(&[crate::text::Node::Char('Α')], 36., 0).unwrap();
        let actual = override_latin
            .unit(&[crate::text::Node::Char('Α')], 36., 0)
            .unwrap();
        assert_eq!(
            (actual.mask, actual.top, actual.left, actual.advance),
            (expected.mask, expected.top, expected.left, expected.advance)
        );
        assert_ne!(
            override_latin.glyph('A', 36.).unwrap().mask,
            paper.glyph('A', 36.).unwrap().mask
        );
    }
}
