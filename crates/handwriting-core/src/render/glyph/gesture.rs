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

    /// Carry one round nib across a fraction or radicand. The points describe
    /// the nib's centre; its diameter and the renderer's end caps stay constant.
    pub(super) fn extend_rule(self, path: &mut Vec<(f32, f32)>, end_x: f32, size: f32) {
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
        let amplitude = (span * 0.033).min(size * 0.058) * reach;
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
            let offset = travel * if joined { settle } else { 1. } + 0.72 * exit * t.powi(6);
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
    fn loose_fraction_sweeps_hold_the_nib_and_clear_the_operands() {
        use crate::fine_edit::LayoutVersion;
        let font =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/李国夫手写体.ttf");
        let book = FontBook::new(&std::fs::read(font).unwrap(), &[]).unwrap();
        let p = Parameters {
            seed: 23,
            math_writing_style: MathWritingStyle::Loose,
            ..Parameters::default()
        };
        let mut gs = Glyphs::with_parameters(&book, &p).unwrap();
        let mut old = Glyphs::with_parameters(&book, &p).unwrap();
        old.set_layout_version(LayoutVersion::Fine14);
        let mut flat = false;
        let mut curved = false;
        for size in [18., 46., 72.] {
            let pen = gs.pen.thickness(size);
            let axis = -8;
            let width = (size * 3.5) as i32;
            let gap = (size * 0.08).round().max(2.);
            for slot in 0..64 {
                gs.begin_unit(slot);
                old.begin_unit(slot);
                let draw = |g: &mut Glyphs<'_>| {
                    g.fraction_bar(size, axis, width, width as f32 + 8.)
                        .unwrap()
                };
                let bar = draw(&mut gs);
                let before = draw(&mut old);
                assert_eq!(bar.advance, before.advance);
                assert_eq!(gs.symbol_gesture('ξ'), old.symbol_gesture('ξ'));
                let mut centers = Vec::new();
                for x in 2..bar.mask.width() - 2 {
                    let (mut ink, mut moment) = (0., 0.);
                    for y in 0..bar.mask.height() {
                        let alpha = f32::from(bar.mask[(x, y)][0]) / 255.;
                        let from_axis = (bar.top + y as i32 - axis) as f32;
                        if alpha > 0. {
                            assert!(from_axis.abs() < gap + pen.ceil() * 0.5 + 0.5);
                        }
                        ink += alpha;
                        moment += from_axis * alpha;
                    }
                    centers.push(moment / ink);
                    assert!((ink - pen).abs() < 0.15, "ink {ink}, nib {pen}");
                }
                let chord = centers.last().unwrap() - centers[0];
                let residual = centers
                    .iter()
                    .enumerate()
                    .map(|(i, y)| {
                        (y - centers[0] - chord * i as f32 / (centers.len() - 1) as f32).abs()
                    })
                    .fold(0_f32, f32::max);
                flat |= residual < 0.01;
                curved |= residual > 0.8;
                gs.begin_unit(slot);
                assert_eq!(bar.mask, draw(&mut gs).mask);
            }
        }
        assert!(flat && curved, "expected both level and swept rules");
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
