use super::{Glyph, Glyphs, gesture::mix, stroke};
use crate::hand_samples::Form;
use std::collections::HashMap;

/// Only committed input units advance the choice, never a look-ahead measurement.
#[derive(Default)]
pub(in crate::render) struct SampleChoices(HashMap<char, usize>);

impl SampleChoices {
    pub(in crate::render) fn pick(
        &mut self,
        c: char,
        count: usize,
        index: usize,
        seed: u64,
    ) -> usize {
        let roll = mix(mix(seed ^ u64::from(c)) ^ index as u64);
        let choice = match self.0.get(&c) {
            Some(&last) if count > 1 => {
                let k = (roll % (count - 1) as u64) as usize;
                k + usize::from(k >= last)
            }
            _ => (roll % count as u64) as usize,
        };
        self.0.insert(c, choice);
        choice
    }
}

impl Glyphs<'_> {
    /// Keep the host font's bearings and advance. Fit the ink, not the blank
    /// margin around a tablet capture. A one-dimensional stroke stays flat.
    pub(in crate::render) fn write_sample(&self, g: &mut Glyph, form: &Form, size: f32) {
        let (w, h) = g.mask.dimensions();
        if !g.ink || w.max(h) < 14 || w.max(h) > 2048 {
            return;
        }
        let mut low = [1000; 2];
        let mut high = [0; 2];
        for point in form.iter().flatten() {
            for i in 0..2 {
                low[i] = low[i].min(point[i]);
                high[i] = high[i].max(point[i]);
            }
        }
        let diameter = self.pen.thickness(size).clamp(1., w.min(h) as f32);
        let axis = |v: u16, i: usize, extent: u32| {
            let range = high[i] - low[i];
            let t = if range == 0 {
                0.5
            } else {
                f32::from(v - low[i]) / f32::from(range)
            };
            (diameter - 1.) * 0.5 + t * (extent as f32 - diameter)
        };
        let local = |[x, y]: [u16; 2]| (axis(x, 0, w), axis(y, 1, h));
        g.mask.as_mut().fill(0);
        for path in form {
            for pair in path.windows(2) {
                stroke::round_segment(
                    &mut g.mask,
                    local(pair[0]),
                    local(pair[1]),
                    diameter,
                    0.,
                    true,
                );
            }
        }
    }
}

#[test]
fn distinct_and_reproducible_even_across_other_characters() {
    let sequence = |seed| {
        let mut choices = SampleChoices::default();
        (0..32)
            .map(|i| {
                assert_eq!(choices.pick('田', 1, 2 * i, seed), 0);
                choices.pick('的', 5, 2 * i + 1, seed)
            })
            .collect::<Vec<_>>()
    };
    let seq = sequence(123);
    assert!(seq.windows(2).all(|p| p[0] != p[1]));
    assert_eq!(seq, sequence(123));
    assert_ne!(seq, sequence(124));
}
