use super::{Glyph, Glyphs, gesture::mix, pressure, stroke};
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
        blend: bool,
    ) -> usize {
        let roll = mix(mix(seed ^ u64::from(c)) ^ index as u64);
        if blend {
            // The first capture is the writer's habitual form. Never force an
            // alternation, even when there are only two samples.
            return if count == 1 || roll % 10 < 7 {
                0
            } else {
                1 + (roll / 10 % (count - 1) as u64) as usize
            };
        }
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
    pub(in crate::render) fn write_sample(
        &self,
        g: &mut Glyph,
        form: &Form,
        size: f32,
        blend: bool,
    ) {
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
        let limit = w.min(h) as f32;
        let nib = self.pen.thickness(size).clamp(1., limit);
        let axis = |v: u16, i: usize, extent: u32, diameter: f32| {
            let range = high[i] - low[i];
            let t = if range == 0 {
                0.5
            } else {
                f32::from(v - low[i]) / f32::from(range)
            };
            (diameter - 1.) * 0.5 + t * (extent as f32 - diameter)
        };
        let project = |[x, y]: [u16; 2], d| (axis(x, 0, w, d), axis(y, 1, h, d));
        let diameter = if blend {
            // Estimate ink per unit of pen travel from this exact host glyph,
            // with some allowance for overlaps, corners and the tapered ends.
            let ink = g.mask.iter().map(|&x| u32::from(x)).sum::<u32>() as f32 / 255.;
            let length = form
                .iter()
                .flat_map(|s| s.windows(2))
                .map(|pair| {
                    let a = project(pair[0], nib);
                    let b = project(pair[1], nib);
                    (a.0 - b.0).hypot(a.1 - b.1)
                })
                .sum::<f32>();
            let target = (1.12 * ink / length.max(1.)).clamp(nib * 0.65, nib * 1.55);
            let touch = (mix(self.unit_index ^ self.pen.seed) % 81) as f32 * 0.001 - 0.04;
            (nib * 0.25 + target * (0.75 + touch)).clamp(1., limit)
        } else {
            nib
        };
        let inset = if blend && diameter > pressure::MIN_NIB {
            (diameter * 1.23).min(limit)
        } else {
            diameter
        };
        let local = |p| project(p, inset);
        g.mask.as_mut().fill(0);
        for path in form {
            let mut points: Vec<_> = path.iter().copied().map(local).collect();
            if blend {
                soften(&mut points, diameter);
                if pressure::draw_with_gain(&mut g.mask, &points, |p| p, diameter, None, 0, 0.5) {
                    continue;
                }
            }
            for pair in points.windows(2) {
                stroke::round_segment(&mut g.mask, pair[0], pair[1], diameter, 0., true);
            }
        }
    }
}

/// Remove tablet jitter without rounding deliberate corners or bridging strokes.
fn soften(points: &mut [(f32, f32)], nib: f32) {
    let mut a = points[0];
    for i in 1..points.len() - 1 {
        let b = points[i];
        let c = points[i + 1];
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let (ex, ey) = (c.0 - b.0, c.1 - b.1);
        let before = dx.hypot(dy);
        let after = ex.hypot(ey);
        if dx * ex + dy * ey > 0.5 * before * after {
            let gain = (0.2 * before.min(after)).min(0.35 * nib);
            points[i] = (
                b.0 + gain * (ex / after - dx / before),
                b.1 + gain * (ey / after - dy / before),
            );
        }
        a = b;
    }
}

#[test]
fn distinct_and_reproducible_even_across_other_characters() {
    let sequence = |seed| {
        let mut choices = SampleChoices::default();
        (0..32)
            .map(|i| {
                assert_eq!(choices.pick('田', 1, 2 * i, seed, false), 0);
                choices.pick('的', 5, 2 * i + 1, seed, false)
            })
            .collect::<Vec<_>>()
    };
    let seq = sequence(123);
    assert!(seq.windows(2).all(|p| p[0] != p[1]));
    assert_eq!(seq, sequence(123));
    assert_ne!(seq, sequence(124));
}

#[test]
fn habitual_form_can_repeat_without_losing_the_other_forms() {
    let mut choices = SampleChoices::default();
    let sequence = (0..1000)
        .map(|i| choices.pick('田', 8, i, 23, true))
        .collect::<Vec<_>>();
    assert!((650..750).contains(&sequence.iter().filter(|&&n| n == 0).count()));
    assert!(sequence.windows(2).any(|pair| pair == [0, 0]));
    assert!((1..8).all(|k| sequence.contains(&k)));
    for i in (0..1000).rev() {
        assert_eq!(choices.pick('人', 1, i, 23, true), 0);
        assert_eq!(choices.pick('田', 8, i, 23, true), sequence[i]);
    }
}

#[test]
fn smoothing_keeps_stops_tips_and_duplicate_samples() {
    let mut points = [(0., 0.), (8., 1.), (16., 0.), (16., 8.), (16., 8.)];
    let original = points;
    soften(&mut points, 2.);
    assert_eq!(points[0], original[0]);
    assert_eq!(points[2..], original[2..]);
    assert!(points[1].1 > 0. && points[1].1 < 1.);
}
