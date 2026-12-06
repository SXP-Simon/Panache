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
    pub(super) fn entry(self) -> f32 {
        f32::from(self.entry) / 7.
    }

    pub(super) fn exit(self) -> f32 {
        f32::from(self.exit) / 7.
    }

    // Work in pen coordinates before the font's slant is applied. Adjacent
    // strokes sharing a point undergo the same movement and stay joined.
    pub(super) fn shape_returns(self, c: char, h: f32, paths: &mut [Vec<(f32, f32)>]) {
        if !matches!(c, '∃' | '∄' | 'Σ' | 'ξ') {
            return;
        }
        let entry = self.entry();
        let exit = self.exit();
        for (x, y) in paths.iter_mut().flatten() {
            let u = *x / h;
            let v = *y / h;
            let down = (v + 0.5).clamp(0., 1.);
            match c {
                '∃' | '∄' => {
                    // Vary how far the hand sweeps left; the spine stays put.
                    let free_arm = (1. - u / 0.60).clamp(0., 1.);
                    *x += h * free_arm * 0.10 * ((1. - down) * entry + down * exit);
                }
                'Σ' => {
                    let waist = (1. - v.abs() / 0.4).max(0.);
                    // Depth of the reversal and length of the bottom stroke.
                    *x += h * u * (0.18 * waist * entry + 0.15 * down * down * exit);
                }
                _ => {
                    // Open the two reversals slightly, then vary the reach of
                    // the lower hook without moving the top of the letter.
                    let tail = (v / 0.50).clamp(0., 1.);
                    *x += h * ((u - 0.21) * 0.28 * entry + 0.075 * tail * exit);
                    *y += h * tail * 0.055 * exit;
                }
            }
        }
    }
}

// SplitMix64's output permutation disperses adjacent positions. A regular
// stride (e.g. a letter followed by a space) must not impose a shape cycle.
fn mix(mut bits: u64) -> u64 {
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
            '∃' | '∄' => '∃',
            '∛' | '∜' | '√' => '√',
            'Σ' | 'ξ' => c,
            _ => {
                return PenGesture {
                    hand: previous,
                    ..Default::default()
                };
            }
        };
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
