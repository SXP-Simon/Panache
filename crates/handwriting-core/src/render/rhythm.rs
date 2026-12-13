//! Drift within an already wrapped phrase. Never feed offsets back into the cursor.
use super::LineUnit;
use crate::{PaperPattern, Parameters};
use icu_properties::{CodePointMapData, props::Script};
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

pub(super) fn apply(line: &mut [LineUnit], p: &Parameters) {
    if p.monospaced || p.grid_layout || p.paper_pattern == Some(PaperPattern::Grid) {
        return;
    }
    let han = CodePointMapData::<Script>::new();
    let strength = f32::from(p.writing_rhythm) / 100.;
    let reach = (p.font_size * 0.13).min(12.) * strength;
    let clearance = (p.font_size * 0.035).round().max(1.) as i32;
    let mut rng = ChaCha8Rng::seed_from_u64(p.seed);
    for phrase in line.split_mut(|u| {
        u.rigid || !u.glyph.ink || !u.letter.is_some_and(|c| han.get(c) == Script::Han)
    }) {
        if phrase.len() < 3 {
            continue;
        }
        // Use a separate stream per phrase, away from the page and pen RNGs.
        rng.set_stream((1 << 63) | u64::from(phrase[0].id));
        rng.set_word_pos(0);
        let last = phrase.len() - 1;
        let mut start = 0;
        let mut from = (0., 0.);
        while start < last {
            // Vary the length and direction of each sweep. End at the
            // original position, even on very short runs.
            let end = if last - start <= 5 && start > 0 {
                last
            } else {
                (start + rng.random_range(2..=4)).min(last - 1)
            };
            let to = if end == last {
                (0., 0.)
            } else {
                (rng.random_range(-1.0..1.), rng.random_range(-1.0..1.))
            };
            for i in start + 1..=end.min(last - 1) {
                let t = (i - start) as f32 / (end - start) as f32;
                let blend = t * t * (3. - 2. * t);
                let shift = |a: f32, b: f32| ((a + (b - a) * blend) * reach).round() as i32;
                let prev = &phrase[i - 1];
                let next = &phrase[i + 1];
                let left = prev.x + prev.glyph.right() + clearance;
                let right = next.x + next.glyph.left - clearance;
                let u = &mut phrase[i];
                let min = (left - u.glyph.left - u.x).min(0);
                let max = (right - u.glyph.right() - u.x).max(0);
                u.x += shift(from.0, to.0).clamp(min, max);
                // Trade part of the independent line-spacing jitter for
                // shared motion instead of stacking both at full strength.
                u.dy += shift(from.1, to.1) - (u.dy as f32 * 0.8 * strength).round() as i32;
            }
            start = end;
            from = to;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::ruled_tests::sample_line;

    fn offsets(p: &Parameters, text: &str) -> Vec<(i32, i32)> {
        let mut units: Vec<_> = text
            .chars()
            .enumerate()
            .map(|(i, c)| {
                let mut u = sample_line().pop().unwrap();
                u.letter = Some(c);
                u.rigid = c == '图';
                u.id = i as u32;
                u.x = 30 * i as i32;
                u.dy = if i % 2 == 0 { 5 } else { -5 };
                u
            })
            .collect();
        apply(&mut units, p);
        units
            .iter()
            .map(|u| (u.x - u.id as i32 * 30, u.dy))
            .collect()
    }

    #[test]
    fn writing_rhythm_smooths_neighbors_and_resets_at_boundaries() {
        let mut p = Parameters {
            font_size: 48.,
            seed: 42,
            ..Default::default()
        };
        let text = "沿着河堤慢慢往前走，柳枝垂在水面上图一个ABC";
        let fixed = offsets(&p, text);
        p.writing_rhythm = 100;
        let moved = offsets(&p, text);
        assert_eq!(moved, offsets(&p, text));
        for i in [0, 8, 9, 10, 16, 17, 18, 19, 20, 21, 22] {
            assert_eq!(moved[i], fixed[i]);
        }
        assert!(moved.iter().any(|(x, _)| *x != 0));
        assert!(moved.iter().all(|(x, y)| x.abs() <= 7 && y.abs() <= 8));
        let variation = |v: &[(i32, i32)]| {
            v[..9]
                .windows(2)
                .map(|pair| (pair[1].1 - pair[0].1).abs())
                .sum::<i32>()
        };
        assert!(variation(&moved) < variation(&fixed) / 2);
        p.seed += 1;
        assert_ne!(moved, offsets(&p, text));
        p.monospaced = true;
        assert_eq!(fixed, offsets(&p, text));
        p.monospaced = false;
        p.paper_pattern = Some(PaperPattern::Grid);
        assert_eq!(fixed, offsets(&p, text));
    }
}
