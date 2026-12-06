//! Precedence for a Unicode character. The cache and formula layout call this
//! same dispatch for both standalone characters and characters in math nodes.
use super::{Glyph, Glyphs, PenGesture, pen::greek};
use crate::{MathWritingStyle, Result, fine_edit::LayoutVersion};
use image::GrayImage;

impl Glyphs<'_> {
    pub(super) fn character_gesture(&mut self, c: char) -> Option<PenGesture> {
        if self.math_writing_style == MathWritingStyle::Loose
            && matches!(c, '+' | '=' | '<' | '>' | '{' | '}' | '±' | 'µ' | '×' | '÷' | '¬' |
                '\u{0370}'..='\u{03ff}' | '\u{2100}'..='\u{22ff}' | '\u{2a00}'..='\u{2aff}')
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
    ) -> Result<Glyph> {
        // Greek fast forms have their own recipes; loose operators match a
        // disjoint set. Neither tier attempts a font fallback.
        if let Some(glyph) = self.pen.quick_greek(c, size, gesture)? {
            return Ok(glyph);
        }
        if let Some(glyph) = self.pen.loose_operator(c, size, gesture)? {
            return Ok(glyph);
        }

        let variant = gesture.map(|g| g.hand);
        let font_char = match greek::source(
            self.book.primary(),
            c,
            self.layout_version,
            gesture.is_some(),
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
        if let Some(glyph) =
            self.pen
                .set_symbol(self.book.primary(), c, size, self.layout_version, variant)?
        {
            return Ok(glyph);
        }
        if let Some(glyph) = self.pen.symbol(c, size, variant)? {
            return Ok(glyph);
        }

        let mut glyph = self.font_glyph(font_char, size, uses_latin)?;
        if let Some(touch) = gesture
            && self.pen.variable_contact
            && PenGesture::uses_contact(c)
            && self.book.for_char(font_char).lookup_glyph_index(font_char) != 0
        {
            touch.adjust_outline(&mut glyph.mask, self.pen.thickness(size));
        }
        Ok(glyph)
    }

    pub(super) fn font_glyph(&self, c: char, size: f32, uses_latin: bool) -> Result<Glyph> {
        let selected = match self.latin_font {
            Some(font) if uses_latin && crate::fonts::visible_glyph(font, c) => font,
            _ => self.book.for_char(c),
        };
        let (m, data) = selected.rasterize(c, size);
        let advance = m.advance_width.max((m.xmin + m.width as i32) as f32);
        let glyph = if m.width == 0 || m.height == 0 {
            Glyph::empty(advance)
        } else {
            Self::check_size(m.width as u32, m.height as u32)?;
            Glyph {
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
