//! Measure the operands, place them around the handwritten axis and draw
//! the rule as one connected stroke.
use super::{Glyph, Glyphs};
use crate::{MathWritingStyle, Result, fine_edit::LayoutVersion, text::Node};

impl Glyphs<'_> {
    pub(super) fn fraction(
        &mut self,
        num: &[Node],
        den: &[Node],
        size: f32,
        depth: usize,
    ) -> Result<Glyph> {
        let small = (size * 0.76).round().max(10.).min(size);
        let gap = (size * 0.08).round().max(2.) as i32;
        let thickness = self.pen.thickness(size).ceil() as i32;
        let a = self.math_sequence_at(num, small, depth + 1)?;
        let b = self.math_sequence_at(den, small, depth + 1)?;
        let x = self.glyph('x', size)?;
        let axis = (x.top + x.bottom()) / 2;
        let padding = (size * 0.12).round().max(3.) as i32;
        // In a stack of fractions, the longer rule identifies the
        // outer division regardless of which operand contains a fraction.
        let rule_padding = if self.math_writing_style == MathWritingStyle::Loose
            && [num, den]
                .iter()
                .any(|part| matches!(part, [Node::Fraction(..)]))
        {
            (size * 0.23).round().max(3.) as i32
        } else {
            padding
        };
        let width = a.mask.width().max(b.mask.width()) as i32 + rule_padding * 2;
        let ax = (width - a.mask.width() as i32) / 2 - a.left;
        let bx = (width - b.mask.width() as i32) / 2 - b.left;
        let ay = axis - (thickness + 1) / 2 - gap - a.bottom();
        let by = axis + (thickness + 1) / 2 + gap + 1 - b.top;
        let advance = (width + padding) as f32;
        let bar = self.fraction_bar(size, axis, width, advance)?;
        Self::compose(advance, vec![(a, ax, ay), (b, bx, by), (bar, 0, 0)], vec![])
    }

    fn fraction_bar(&mut self, size: f32, axis: i32, width: i32, advance: f32) -> Result<Glyph> {
        let start = (1., axis as f32);
        let end = (width - 1) as f32;
        if self.written_math && self.math_writing_style == MathWritingStyle::Neat {
            let mut path = vec![start];
            let touch = self.neat_rule(&mut path, end, size, '―');
            return self
                .pen
                .draw_contact(self.pen.thickness(size), advance, &[path], Some(touch));
        }
        if self.math_writing_style == MathWritingStyle::Loose {
            let ordinal = self.symbol_index - self.unit_index;
            let hand = usize::from(self.next_symbol_variant());
            let inset = size.min(end - start.0) * 0.07;
            let (left, right) = [(0., 0.86), (0.92, 0.), (0.25, 0.50), (0.65, 0.25)][hand];
            let mut path = vec![(start.0 + left * inset, start.1)];
            let end = end - right * inset;
            if self.layout_version >= LayoutVersion::Fine15 {
                let touch = self.touch_at('―', ordinal);
                touch.extend_rule(&mut path, end, size, self.pen.freehand_turns);
                if self.pen.variable_contact {
                    return self.pen.draw_contact(
                        self.pen.thickness(size),
                        advance,
                        &[path],
                        Some(touch),
                    );
                }
            } else {
                path.push((end, start.1));
            }
            return self.pen.draw_shaped(size, advance, &[path]);
        }
        self.pen.draw(size, advance, &[vec![start, (end, start.1)]])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Parameters,
        render::glyph::tests::{book, loose_glyphs},
    };

    #[test]
    fn neat_fraction_rules_keep_continuous_ink_clearance_and_quiet_contact() {
        let font = book("云烟体");
        let mut glyphs = Glyphs::new(&font);
        glyphs.written_math = true;
        let mut changed = false;
        for size in [12_f32, 18., 24., 46., 72.] {
            let nib = glyphs.pen.thickness(size);
            let gap = (size * 0.08).round().max(2.);
            for span in [0.5, 1., 4.] {
                let width = (size * span).round().max(6.) as i32;
                let rule = glyphs
                    .fraction_bar(size, 0, width, width as f32 + 8.)
                    .unwrap();
                let mut previous = None;
                for x in 2..width - 2 {
                    let x = (x - rule.left) as u32;
                    let rows: Vec<_> = (0..rule.mask.height())
                        .filter(|&y| rule.mask[(x, y)][0] >= 32)
                        .collect();
                    let first = *rows.first().expect("continuous fraction rule");
                    let last = *rows.last().unwrap();
                    if let Some((a, b)) = previous {
                        assert!(first <= b + 1 && a <= last + 1);
                    }
                    previous = Some((first, last));
                    let area: f32 = (0..rule.mask.height())
                        .map(|y| f32::from(rule.mask[(x, y)][0]) / 255.)
                        .sum();
                    assert!(
                        (area - nib).abs() < nib * 0.2 + 0.1,
                        "{size}/{span}: contact changed nib weight"
                    );
                    for y in rows {
                        assert!(
                            ((rule.top + y as i32) as f32).abs() < gap + nib.ceil() * 0.5 + 0.5
                        );
                    }
                }
                glyphs.written_math = false;
                let old = glyphs
                    .fraction_bar(size, 0, width, width as f32 + 8.)
                    .unwrap();
                changed |= rule.mask != old.mask;
                assert_eq!(rule.advance, old.advance);
                glyphs.written_math = true;
            }
        }
        assert!(
            changed,
            "quiet fractions must not collapse to the old ruler line"
        );
    }

    #[test]
    fn loose_fraction_sweeps_hold_the_nib_and_clear_the_operands() {
        let book = book("李国夫手写体");
        let p = Parameters {
            seed: 23,
            math_writing_style: MathWritingStyle::Loose,
            ..Parameters::default()
        };
        let mut gs = Glyphs::with_parameters(&book, &p).unwrap();
        let mut old = Glyphs::with_parameters(&book, &p).unwrap();
        old.set_layout_version(LayoutVersion::Fine14);
        let mut varied = false;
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
                let (mut thinnest, mut thickest) = (f32::INFINITY, 0_f32);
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
                    assert!(
                        (ink - pen).abs() < 0.15 + 0.14 * pen,
                        "ink {ink}, nib {pen}"
                    );
                    thinnest = thinnest.min(ink);
                    thickest = thickest.max(ink);
                }
                varied |= thickest - thinnest > 0.15 * pen;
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
        assert!(varied, "no local changes in width");
        assert!(flat && curved, "expected both level and swept rules");
    }

    #[test]
    fn loose_fractions_keep_one_continuous_rule_between_each_pair_of_operands() {
        for name in ["霞鹜文楷", "李国夫手写体"] {
            let book = book(name);
            let mut gs = loose_glyphs(&book);
            for size in [18., 22., 37., 44., 64.] {
                for (formula, bars, outer_index) in [
                    ("(1)/(x)", 1, 0),
                    ("(xxxxxxxx)/(x)", 1, 0),
                    ("a/(b/c)", 2, 0),
                    ("(a/b)/c", 2, 1),
                    ("((x)/(x))/((x)/(x))", 3, 1),
                ] {
                    let nodes = crate::text::parse(formula);
                    for index in 0..8 {
                        let g = gs.unit(&nodes, size, index).unwrap();
                        // Every operand here occupies one band of ink. Blank rows
                        // must separate it from each neighboring fraction rule.
                        let rows: Vec<_> = (0..g.mask.height())
                            .filter(|&y| (0..g.mask.width()).any(|x| g.mask[(x, y)][0] >= 96))
                            .collect();
                        let bands: Vec<_> = rows.chunk_by(|a, b| *b == *a + 1).collect();
                        assert_eq!(bands.len(), bars * 2 + 1, "{name}/{size}: {formula}");
                        let mut spans = Vec::new();
                        for band in bands.iter().skip(1).step_by(2) {
                            let mut columns = (0..g.mask.width())
                                .filter(|&x| band.iter().any(|&y| g.mask[(x, y)][0] >= 96));
                            let left = columns.next().unwrap();
                            let right = columns.next_back().unwrap();
                            spans.push((left, right));
                            // Follow the ink across columns, including when the
                            // centreline moves into a neighboring raster row.
                            let mut previous: Option<(u32, u32)> = None;
                            for x in left..=right {
                                let mut ys =
                                    band.iter().copied().filter(|&y| g.mask[(x, y)][0] >= 96);
                                let first = ys.next().unwrap();
                                let last = ys.next_back().unwrap_or(first);
                                assert!((first..=last).all(|y| g.mask[(x, y)][0] >= 96));
                                if let Some((a, b)) = previous {
                                    assert!(
                                        first <= b + 1 && a <= last + 1,
                                        "broken bar in {formula}"
                                    );
                                }
                                previous = Some((first, last));
                            }
                            if size == 64. && right - left > 2 * size as u32 {
                                let pressure = |x| {
                                    (band[0].saturating_sub(1)
                                        ..=(band[band.len() - 1] + 1).min(g.mask.height() - 1))
                                        .map(|y| u32::from(g.mask[(x, y)][0]))
                                        .sum::<u32>()
                                };
                                assert!(
                                    (pressure(right - 2).abs_diff(pressure((left + right) / 2))
                                        as f32)
                                        < 40. + 0.20 * gs.pen.thickness(size) * 255.,
                                    "{name}/{size}/{index}: excessive change in pen width in {formula}"
                                );
                            }
                        }
                        let (outer_left, outer_right) = spans[outer_index];
                        let overhang = (size * 0.16).floor() as u32;
                        for (i, &(left, right)) in spans.iter().enumerate() {
                            if i != outer_index {
                                assert!(
                                    outer_left + overhang <= left
                                        && right + overhang <= outer_right,
                                    "{name}/{size}/{index}: {formula} has rule spans {spans:?}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn spaced_inline_division_retains_its_slash_in_loose_math() {
        let book = book("霞鹜文楷");
        let mut gs = loose_glyphs(&book);
        let g = gs.unit(&crate::text::parse("x / y"), 48., 0).unwrap();
        let columns: Vec<_> = (0..g.mask.width())
            .filter(|&x| (0..g.mask.height()).any(|y| g.mask[(x, y)][0] >= 96))
            .collect();
        let symbols: Vec<_> = columns.chunk_by(|a, b| *b == *a + 1).collect();
        assert_eq!(symbols.len(), 3);
        let slash = symbols[1];
        let top = |x| {
            (0..g.mask.height())
                .find(|&y| g.mask[(x, y)][0] >= 96)
                .unwrap()
        };
        assert!(top(slash[slash.len() / 3]) > top(slash[slash.len() * 2 / 3]) + 1);
    }
}
