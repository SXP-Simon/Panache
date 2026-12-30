//! Shift the balance inside a cached character's footprint, on its working copy.
use super::{Glyph, gesture::mix};
use crate::{Parameters, render::sample_coverage};
use icu_properties::{CodePointMapData, props::Script};
use image::{GrayImage, Luma};

pub(super) fn is_han_letter(c: char) -> bool {
    c.is_alphabetic() && CodePointMapData::<Script>::new().get(c) == Script::Han
}

impl Glyph {
    pub(in crate::render) fn vary_han(&mut self, c: char, index: usize, p: &Parameters) {
        let (w, h) = self.mask.dimensions();
        let short = w.min(h);
        if short <= 14 || !is_han_letter(c) {
            return;
        }
        // Independent of measurements, cache hits, and the page's spacing RNG.
        let bits = mix(mix(p.seed ^ u64::from(c)) ^ index as u64);
        let level = |shift: u32| f64::from((bits >> shift) as u8) / 127.5 - 1.;
        let amount = f64::from(p.han_variation) / 100. * (f64::from(short - 14) / 14.).min(1.);
        let (width, height) = (f64::from(w - 1), f64::from(h - 1));
        // Inverse map in [-1,1]. The quadratic envelopes pin both sides of
        // each axis. Top and bottom can lean differently without tearing a
        // crossing. Even at full strength each axis remains monotone.
        let (balance, lean) = (level(0) * 0.075, level(8) * 0.060);
        let (waist, rise) = (level(16) * 0.065, level(24) * 0.045);
        self.native = None;
        self.mask = GrayImage::from_fn(w, h, |x, y| {
            let (x, y) = (f64::from(x), f64::from(y));
            let (u, v) = (2. * x / width - 1., 2. * y / height - 1.);
            let sx = x + amount * width * (1. - u * u) * (balance + lean * v);
            let sy = y + amount * height * (1. - v * v) * (waist + rise * u);
            let coverage = sample_coverage(&self.mask, sx, sy);
            // The font was already antialiased. Restore some edge contrast
            // lost to interpolation while keeping solid ink and gaps intact.
            let a = f64::from(coverage) / 255.;
            let contrast = (amount * 2.).min(1.);
            let adjusted = a + contrast * a * (1. - a) * (2. * a - 1.);
            Luma([(adjusted * 255.).round() as u8])
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Limits,
        render::glyph::{Glyphs, tests::book},
    };

    #[test]
    fn stroke_offset_follows_han_letters_including_extensions_only() {
        let fonts =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets");
        let read = |name| std::fs::read(fonts.join(name)).unwrap();
        let book =
            crate::FontBook::new(&read("李国夫手写体.ttf"), &[read("霞鹜文楷.ttf")]).unwrap();
        let mut glyphs = Glyphs::with_parameters(
            &book,
            &Parameters {
                han_thickness: 0.6,
                ..Default::default()
            },
        )
        .unwrap();
        for c in ['中', '體', '㐀', '𠮷'] {
            assert_eq!(glyphs.stroke_offset(c), 6, "{c}");
        }
        for c in [
            '，', '。', '「', 'A', '2', '９', 'Ω', '∑', '√', 'あ', '한', '⼀',
        ] {
            assert_eq!(glyphs.stroke_offset(c), 0, "{c}");
        }
        let mut plain = Glyphs::new(&book);
        for c in ['田', '𠮷'] {
            let a = plain.glyph(c, 48.).unwrap();
            let b = glyphs.glyph(c, 48.).unwrap();
            assert_eq!(a.advance, b.advance);
            assert_ne!(a.mask, b.mask, "{c}");
            assert_eq!(glyphs.glyph(c, 48.).unwrap().mask, b.mask);
        }
    }

    #[test]
    fn interior_moves_without_rewriting_cached_ink_or_changing_advance() {
        let book = book("霞鹜文楷");
        let mut glyphs = Glyphs::new(&book);
        let original = glyphs.glyph('田', 64.).unwrap();
        let variant = |index, seed| {
            let mut glyph = original.clone();
            glyph.vary_han(
                '田',
                index,
                &Parameters {
                    seed,
                    han_variation: 100,
                    ..Default::default()
                },
            );
            assert_eq!(
                (
                    glyph.left,
                    glyph.top,
                    glyph.advance,
                    glyph.mask.dimensions()
                ),
                (
                    original.left,
                    original.top,
                    original.advance,
                    original.mask.dimensions()
                )
            );
            glyph.mask
        };
        let a = variant(3, 23);
        assert_ne!(a, original.mask);
        assert_ne!(a, variant(4, 23));
        assert_ne!(a, variant(3, 24));
        assert_eq!(a, variant(3, 23));
        assert_eq!(glyphs.glyph('田', 64.).unwrap().mask, original.mask);
        for (c, size) in [('田', 12.), ('一', 48.), ('A', 64.), ('β', 64.), ('8', 64.)] {
            let mut glyph = glyphs.glyph(c, size).unwrap();
            let before = glyph.mask.clone();
            glyph.vary_han(
                c,
                7,
                &Parameters {
                    han_variation: 100,
                    ..Default::default()
                },
            );
            assert_eq!(glyph.mask, before, "{c}");
        }
    }

    #[test]
    fn form_accepts_only_integer_percentages() {
        for value in ["0", "60", "100", "101", "-1", "3.5"] {
            let params =
                Parameters::from_form(&[("han_variation".to_owned(), value.to_owned())].into());
            let valid = params
                .and_then(|p| p.validate(1000, 1000, &Limits::default()))
                .is_ok();
            assert_eq!(valid, matches!(value, "0" | "60" | "100"), "{value}");
        }
    }
}
