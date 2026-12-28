//! A repeated mathematical letter keeps the writer's stroke order. Touchdown
//! and release can vary separately inside that outline each time it is written.
use super::Glyphs;

#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub(super) struct PenGesture {
    pub(super) hand: u8,
    pub(super) entry: i8,
    pub(super) exit: i8,
}

impl PenGesture {
    pub(super) fn uses_contact(c: char) -> bool {
        matches!(
            c,
            'µ' | 'Ω' | '\u{0370}'..='\u{03ff}' | '∫' | '∬' | '∭' | '∮' | '∑' | '∏'
        )
    }

    // Signed diameter offsets at touchdown, during travel, and at release.
    // Smooth interpolation keeps a round tip even on a purely horizontal line.
    pub(super) fn contact(self, t: f32, stroke: usize) -> f32 {
        let (a, b) = if stroke.is_multiple_of(2) {
            (self.entry(), self.exit())
        } else {
            (self.exit(), -self.entry())
        };
        let shoulder = 0.18 + 0.06 * b;
        let (start, end, u) = if t < shoulder {
            (0.035 * a, 0.14 * a, t / shoulder)
        } else if t < 0.76 {
            (0.14 * a, 0.13 * b, (t - shoulder) / (0.76 - shoulder))
        } else {
            (0.13 * b, 0.035 * b, (t - 0.76) / 0.24)
        };
        start + (end - start) * u * u * (3. - 2. * u)
    }

    pub(super) fn adjust_outline(self, mask: &mut image::GrayImage, nib: f32) {
        // A font outline has no pen order. Move only its antialiased edge,
        // preserving the footprint, solid ink, and open counters.
        let height = mask.height().max(1) as f32;
        for (y, row) in mask.rows_mut().enumerate() {
            let shift = self.contact((y as f32 + 0.5) / height, 0) * nib.min(3.) * 0.5;
            for pixel in row {
                if (1..255).contains(&pixel[0]) {
                    let a = f32::from(pixel[0]) / 255.;
                    pixel[0] = ((a + 4. * a * (1. - a) * shift) * 255.)
                        .round()
                        .clamp(1., 254.) as u8;
                }
            }
        }
    }

    pub(super) fn entry(self) -> f32 {
        f32::from(self.entry) / 7.
    }

    pub(super) fn exit(self) -> f32 {
        f32::from(self.exit) / 7.
    }

    /// Carry one round nib across a fraction or radicand. The points describe
    /// the nib's centre independently of the contact width.
    pub(super) fn extend_rule(
        self,
        path: &mut Vec<(f32, f32)>,
        end_x: f32,
        size: f32,
        freehand: bool,
    ) {
        let &(x, y) = path.last().expect("a rule has a pen-down point");
        let span = end_x - x;
        let entry = self.entry();
        let exit = self.exit();
        let effort = entry.abs().max(exit.abs());
        // A short divisor needs no arm travel. Some touches also carry a long
        // line level; a bow in every rule would be just as repetitive.
        let reach = ((span / size - 0.60) / 0.9).clamp(0., 1.);
        if reach == 0. || effort < 0.15 {
            path.push((end_x, y));
            return;
        }
        // Keep the centreline inside the existing clearance around the axis.
        let amplitude = if freehand {
            (span * 0.056).min(size * 0.108)
        } else {
            (span * 0.033).min(size * 0.058)
        } * reach;
        let sweep = [0.85, -0.85, 0.45, -0.45][usize::from(self.hand)] * effort;
        let joined = path.len() > 1;
        let begin = path.len();
        for i in 1..=32 {
            let t = i as f32 / 32.;
            let u = 1. - t;
            // The tip settles soon after contact. A broad arm sweep carries
            // the middle and an independent wrist movement finishes the line.
            let settle = 1. - u.powi(7);
            // Once the nib settles it carries that height into the middle;
            // releasing the hand does not undo the initial displacement.
            let travel = 0.62 * entry * settle + 2.65 * sweep * t * u;
            // A root already turned onto the horizontal. Match its tangent
            // at the junction instead of adding a second touchdown.
            let offset = if freehand {
                // A short settling arc, a longer nearly straight carriage,
                // then a separate wrist release. Roofs enter from an upstroke.
                let landing = if joined { settle * settle } else { settle };
                let release = ((t - (0.76 + 0.06 * entry)) / (0.24 - 0.06 * entry)).clamp(0., 1.);
                0.72 * entry * landing
                    + 3.8 * sweep * t * u * landing
                    + exit * release * release * (2. - release)
            } else {
                travel * if joined { settle } else { 1. } + 0.72 * exit * t.powi(6)
            };
            path.push((x + span * t, y + amplitude * offset));
        }
        if !joined {
            // Preserve a blank row next to each operand even when touchdown
            // and release drift to the same side of the fraction axis.
            let clearance = (size * 0.08).round().max(2.) - 1.5;
            let excursion = path[begin..]
                .iter()
                .map(|p| (p.1 - y).abs())
                .fold(0., f32::max);
            if excursion > clearance {
                for point in &mut path[begin..] {
                    point.1 = y + (point.1 - y) * clearance / excursion;
                }
            }
        }
    }

    // Move the upper and lower turns independently in pen coordinates.
    pub(super) fn shift_turns(self, h: f32, paths: &mut [Vec<(f32, f32)>]) {
        for (x, y) in paths.iter_mut().flatten() {
            let v = *y / h;
            let upper = ((-v - 0.16) / 0.34).clamp(0., 1.);
            let lower = ((v - 0.08) / 0.42).clamp(0., 1.);
            *x += h * (0.09 * upper * self.entry() - 0.105 * lower * self.exit());
            *y += h * (0.055 * upper * self.entry() + 0.09 * lower * self.exit());
        }
    }
}

// SplitMix64's output permutation disperses adjacent positions. A regular
// stride (e.g. a letter followed by a space) must not impose a shape cycle.
pub(super) fn mix(mut bits: u64) -> u64 {
    bits = (bits ^ (bits >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    bits = (bits ^ (bits >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    bits ^ (bits >> 31)
}

impl Glyphs<'_> {
    pub(super) fn symbol_gesture(&mut self, c: char) -> PenGesture {
        let ordinal = self.symbol_index - self.unit_index;
        // Consume the existing stream slot even on a cache hit, so neighboring
        // symbols outside these families keep their original hands.
        let previous = self.next_symbol_variant();
        let family = match c {
            '∂' | '∇' | 'ℏ' if self.written_calculus => {
                return PenGesture {
                    hand: previous,
                    ..self.touch_at(c, ordinal)
                };
            }
            '⌊' | '⌋' | '⌈' | '⌉' | '⟨' | '⟩' | '〈' | '〉' | '⟮' | '⟯' | '⎰' | '⎱'
                if self.written_fine30 || self.book.is_single_line() =>
            {
                return PenGesture {
                    hand: previous,
                    ..self.touch_at(c, ordinal)
                };
            }
            '(' | ')' | '[' | ']' | '|' | '\\' | '∣' if self.book.is_single_line() => {
                return PenGesture {
                    hand: previous,
                    ..self.touch_at(c, ordinal)
                };
            }
            '∃' | '∄' => '∃',
            '∛' | '∜' | '√' => '√',
            'Σ' | 'ξ' => c,
            _ if (self.written_fine30 || self.book.is_single_line())
                && matches!(
                    c,
                    '\u{2032}'..='\u{2037}'
                        | '\u{2057}'
                        | '\u{2308}'..='\u{230b}'
                        | '\u{2329}' | '\u{232a}'
                        | '\u{27e6}'..='\u{27ed}'
                        | '⦇' | '⦈' | '⦉' | '⦊'
                        | '⌜' | '⌝' | '⌞' | '⌟' | '〚' | '〛'
                        | '⌢' | '⌣' | '⨌' | '⦵'
                        | '□' | '■' | '◊' | '▹'
                        | '‖' | '↑' | '↓' | '↕' | '⇑' | '⇓' | '⇕'
                        | '⟻' | '⟵' | '⟶' | '⟷' | '⟸' | '⟹' | '⟺'
                        | '·' | '•' | '◦' | '°' | '‰' | '‱' | '†' | '‡' | '–'
                        | '℃' | '℉'
                        | '\u{2200}'..='\u{22ff}'
                        | '\u{2a00}'..='\u{2aff}'
                ) =>
            {
                return PenGesture {
                    hand: previous,
                    ..self.touch_at(c, ordinal)
                };
            }
            _ if self.pen.variable_contact && PenGesture::uses_contact(c) => {
                let family = match c {
                    'µ' => 'μ',
                    'Ω' => 'Ω',
                    _ => c,
                };
                let touch = self.touch_at(family, ordinal);
                return PenGesture {
                    hand: previous,
                    ..touch
                };
            }
            _ => {
                return PenGesture {
                    hand: previous,
                    ..Default::default()
                };
            }
        };
        self.touch_at(family, ordinal)
    }

    pub(super) fn touch_at(&self, family: char, ordinal: u64) -> PenGesture {
        let writer = mix(self.pen.seed ^ u64::from(family));
        let position = (self.unit_index << 32) | ordinal;
        let sample = mix(writer ^ position);
        // Eight samples per coordinate limit cached masks while retaining
        // independent changes in the entry and exit strokes.
        let signed_level = |v: u64| ((v & 7) as i8) * 2 - 7;
        PenGesture {
            hand: (writer >> 62) as u8,
            entry: signed_level(sample),
            exit: signed_level(sample >> 3),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FontBook, MathWritingStyle, Parameters, text::Node};
    use std::{collections::HashSet, path::Path};

    #[test]
    fn integrals_and_greek_change_contact_within_one_hand_and_replay_out_of_order() {
        use crate::fine_edit::LayoutVersion;
        let file =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/李国夫手写体.ttf");
        let book = FontBook::new(&std::fs::read(file).unwrap(), &[]).unwrap();
        let params = Parameters {
            seed: 23,
            math_writing_style: MathWritingStyle::Loose,
            ..Default::default()
        };
        let mut gs = Glyphs::with_parameters(&book, &params).unwrap();
        let mut old = Glyphs::with_parameters(&book, &params).unwrap();
        old.set_layout_version(LayoutVersion::Fine16);
        for c in ['∫', '∬', '∭', '∮', 'β', 'Ω', 'Α'] {
            let mut current = HashSet::new();
            let mut previous = HashSet::new();
            let mut samples = Vec::new();
            for slot in 0..80 {
                gs.begin_unit(slot);
                if gs.symbol_gesture(c).hand != 0 {
                    continue;
                }
                gs.begin_unit(slot);
                old.begin_unit(slot);
                let mask = gs.glyph(c, 46.).unwrap().mask;
                current.insert(mask.as_raw().clone());
                previous.insert(old.glyph(c, 46.).unwrap().mask.into_raw());
                samples.push((slot, mask));
            }
            assert_eq!(previous.len(), 1, "{c}");
            assert!(current.len() >= 4, "{c} repeated identical ink");
            for (slot, expected) in samples.into_iter().rev() {
                gs.begin_unit(slot);
                assert_eq!(gs.glyph(c, 46.).unwrap().mask, expected, "{c}/{slot}");
            }
        }
    }

    #[test]
    fn repeated_symbols_keep_the_writers_ductus_and_replay_each_touch() {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/李国夫手写体.ttf");
        let book = FontBook::new(&std::fs::read(path).unwrap(), &[]).unwrap();
        let p = Parameters {
            seed: 23,
            math_writing_style: MathWritingStyle::Loose,
            perturb_theta_sigma: 0.,
            perturb_x_sigma: 0.,
            perturb_y_sigma: 0.,
            ..Default::default()
        };
        let mut gs = Glyphs::with_parameters(&book, &p).unwrap();
        let mut sequences = HashSet::new();
        for c in ['∃', 'Σ', 'ξ', '√'] {
            let nodes = if c == '√' {
                vec![Node::Radical(vec![Node::Char('x')], vec![])]
            } else {
                vec![Node::Char(c)]
            };
            let mut hands = HashSet::new();
            let mut touches = Vec::new();
            let mut masks = Vec::new();
            for slot in (0..24).step_by(2) {
                gs.begin_unit(slot);
                let touch = gs.symbol_gesture(c);
                hands.insert(touch.hand);
                touches.push((touch.entry, touch.exit));
                masks.push(gs.unit(&nodes, 46., slot).unwrap().mask);
            }
            assert_eq!(hands.len(), 1, "{c} changed stroke order within one draft");
            assert!(
                sequences.insert(touches),
                "{c} copied another symbol's sequence"
            );
            let unique: HashSet<_> = masks.iter().map(|m| (m.dimensions(), m.as_raw())).collect();
            assert!(unique.len() >= 5, "{c} repeatedly stamped the same outline");
            // A fresh renderer visits the units in reverse (as can happen on a
            // layout retry or when a caller requests only one page).
            let mut replay = Glyphs::with_parameters(&book, &p).unwrap();
            for i in (0..masks.len()).rev() {
                assert_eq!(replay.unit(&nodes, 46., i * 2).unwrap().mask, masks[i]);
            }
        }
        gs.begin_unit(8);
        let first = gs.symbol_gesture('ξ');
        let second = gs.symbol_gesture('ξ');
        assert_ne!(
            first, second,
            "two letters in one formula need separate touches"
        );
        gs.begin_unit(8);
        assert_eq!(gs.symbol_gesture('ξ'), first);
        assert_eq!(gs.symbol_gesture('ξ'), second);
    }
}
