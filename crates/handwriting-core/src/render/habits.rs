//! Macro-level handwriting habits: gentle left-margin drift across lines,
//! natural end-of-line character squeezing to avoid awkward orphans, and
//! smooth per-line ink flow variation. All three are opt-in (default 0).
use super::LineUnit;
use crate::{PaperPattern, Parameters};

fn mix(mut x: u64) -> u64 {
    x ^= x >> 30;
    x = x.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

fn signed_noise(seed: u64, channel: u64, step: usize) -> f32 {
    let bits = mix(seed ^ mix(channel.wrapping_add((step as u64).wrapping_mul(0x9e37_79b9))));
    ((bits >> 40) as f32 / ((1u32 << 24) as f32)) * 2. - 1.
}

/// Smooth AR(1)-like correlated drift in `[-1.0, 1.0]` for `(page_index, line_on_page)`.
fn correlated_wave(seed: u64, channel: u64, page_index: usize, line_on_page: usize) -> f32 {
    let page_salt = mix(seed ^ ((page_index as u64) << 32) ^ channel);
    let mut state = signed_noise(page_salt, 1, 0) * 0.35;
    let steps = line_on_page.min(256);
    for step in 1..=steps {
        let impulse = signed_noise(page_salt, 7, step);
        state = (state * 0.72 + impulse * 0.45).clamp(-1., 1.);
    }
    state
}

fn fixed_grid(p: &Parameters) -> bool {
    p.monospaced || p.grid_layout || p.paper_pattern == Some(PaperPattern::Grid)
}

/// Shift all units on a finished line horizontally by a smooth, organic margin
/// drift, strictly clamped inside `[left_margin, right_bound]`.
pub(super) fn apply_line_start_drift(
    units: &mut [LineUnit],
    p: &Parameters,
    page_width: u32,
    page_index: usize,
    line_on_page: usize,
) {
    if p.line_start_drift == 0 || fixed_grid(p) || units.is_empty() {
        return;
    }
    if units.iter().any(|u| u.is_grid_table || u.is_native_diagram) {
        return;
    }
    let strength = f32::from(p.line_start_drift) / 100.;
    let wave = correlated_wave(p.seed, 0x41a7_9b23_u64, page_index, line_on_page);
    // Combine subtle smooth horizontal wave with a very gentle downward drift tendency.
    let slope_bias = signed_noise(p.seed ^ (page_index as u64), 0x89cd, 0)
        * ((line_on_page as f32) / 18.).min(1.)
        * 0.35;
    let raw_dx = ((wave * 0.75 + slope_bias) * p.font_size * 0.48 * strength).round() as i32;
    if raw_dx == 0 {
        return;
    }
    let min_left = units
        .iter()
        .filter(|u| u.glyph.ink)
        .map(|u| u.x + u.glyph.left)
        .min();
    let max_right = units
        .iter()
        .filter(|u| u.glyph.ink)
        .map(|u| u.x + u.glyph.right())
        .max();
    let (Some(min_left), Some(max_right)) = (min_left, max_right) else {
        return;
    };
    let left_bound = (p.left_margin * 0.5).floor() as i32;
    let right_bound = (page_width as f32 - p.effective_right_margin()).floor() as i32;
    let min_dx = (left_bound - min_left).min(0);
    let max_dx = (right_bound - max_right).max(0);
    let dx = raw_dx.clamp(min_dx, max_dx);
    if dx == 0 {
        return;
    }
    for u in units {
        u.x += dx;
    }
}

/// When an incoming text unit slightly overflows `right`, gently tighten the
/// spacing of the last few non-rigid text units on the line (never overlapping
/// ink) so the character fits naturally like human end-of-line squeezing.
pub(super) fn try_end_of_line_squeeze(
    line: &mut [LineUnit],
    p: &Parameters,
    x: f32,
    footprint: f32,
    right: f32,
    body_width: f32,
) -> Option<f32> {
    if p.end_of_line_squeeze == 0 || fixed_grid(p) || line.len() < 2 {
        return None;
    }
    if footprint > p.font_size * 1.45 {
        return None;
    }
    let over = x + footprint - right;
    if over <= 0. {
        return None;
    }
    let strength = f32::from(p.end_of_line_squeeze) / 100.;
    let max_over = (p.font_size * 0.65 * strength).min(body_width * 0.10);
    if over > max_over {
        return None;
    }

    // Collect the tail run of up to 7 non-rigid text units.
    let mut start = line.len();
    let limit = line.len().saturating_sub(7);
    while start > limit {
        let u = &line[start - 1];
        if !u.is_text || u.rigid || u.is_grid_table || u.is_native_diagram {
            break;
        }
        start -= 1;
    }
    let tail_len = line.len() - start;
    if tail_len < 2 {
        return None;
    }

    let min_gap = (p.font_size * 0.04).max(2.);
    let mut slack = Vec::with_capacity(tail_len);
    let mut total_slack = 0f32;
    for idx in (start + 1)..line.len() {
        let prev = &line[idx - 1];
        let curr = &line[idx];
        let gap = if prev.glyph.ink && curr.glyph.ink {
            (curr.x + curr.glyph.left) as f32 - (prev.x + prev.glyph.right()) as f32
        } else {
            (curr.x - prev.x) as f32 - prev.glyph.advance * 0.65
        };
        let avail = (gap - min_gap).max(0.);
        slack.push(avail);
        total_slack += avail;
    }
    // Also include slack between the last unit on the line and the incoming unit.
    let last = line.last().unwrap();
    let tail_gap = if last.glyph.ink {
        x - (last.x + last.glyph.right()) as f32
    } else {
        x - (last.x as f32 + last.glyph.advance * 0.65)
    };
    let tail_avail = (tail_gap - min_gap).max(0.);
    total_slack += tail_avail;

    if total_slack < over {
        return None;
    }

    // Distribute compression smoothly across gaps, weighted slightly stronger near the edge.
    let ratio = (over / total_slack).clamp(0., 1.);
    let mut shift = 0f32;
    for (offset, avail) in slack.into_iter().enumerate() {
        let idx = start + 1 + offset;
        shift += avail * ratio;
        line[idx].x -= shift.round() as i32;
    }
    let final_shift = shift + tail_avail * ratio;
    let squeezed_x = (x - final_shift).max(p.left_margin);
    if squeezed_x + footprint <= right + 0.5 {
        Some(squeezed_x.min(right - footprint))
    } else {
        None
    }
}

/// Smooth per-line ink flow density multiplier in `[1.0 - 0.24 * strength, 1.0]`.
pub(super) fn line_ink_factor(p: &Parameters, page_index: usize, line_on_page: usize) -> f32 {
    if p.line_ink_variation == 0 {
        return 1.;
    }
    let strength = f32::from(p.line_ink_variation) / 100.;
    let wave = correlated_wave(p.seed, 0x3b8c_5a1d_u64, page_index, line_on_page);
    // Map [-1, 1] -> [0, 1] so ink fluctuates smoothly down from full density.
    let drop = ((1. - wave) * 0.5).clamp(0., 1.);
    (1. - 0.24 * strength * drop).clamp(0.70, 1.)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::ruled_tests::sample_line;

    #[test]
    fn line_start_drift_respects_margins_and_skips_grid_modes() {
        let p = Parameters {
            line_start_drift: 100,
            font_size: 40.,
            left_margin: 60.,
            right_margin: 60.,
            seed: 7,
            ..Default::default()
        };
        let mut saw_shift = false;
        for line_idx in 0..20 {
            let mut units = sample_line();
            units[0].x = 60;
            apply_line_start_drift(&mut units, &p, 400, 0, line_idx);
            if units[0].x != 60 {
                saw_shift = true;
            }
            assert!(units[0].x + units[0].glyph.left >= 30);
            assert!(units[0].x + units[0].glyph.right() <= 340);
        }
        assert!(saw_shift);

        let grid_p = Parameters {
            grid_layout: true,
            ..p
        };
        let mut grid_units = sample_line();
        grid_units[0].x = 60;
        apply_line_start_drift(&mut grid_units, &grid_p, 400, 0, 3);
        assert_eq!(grid_units[0].x, 60);
    }

    #[test]
    fn end_of_line_squeeze_reclaims_tail_spacing_without_overlap() {
        let p = Parameters {
            end_of_line_squeeze: 80,
            font_size: 40.,
            left_margin: 40.,
            ..Default::default()
        };
        let mut line: Vec<LineUnit> = (0..5)
            .map(|i| {
                let mut u = sample_line().pop().unwrap();
                u.x = 40 + i * 24; // glyph width is 8 -> 16px gaps
                u
            })
            .collect();
        let squeezed = try_end_of_line_squeeze(&mut line, &p, 160., 16., 166., 240.);
        assert!(squeezed.is_some());
        assert!(squeezed.unwrap() + 16. <= 166.5);
        assert!(
            line.windows(2)
                .all(|pair| pair[0].x + pair[0].glyph.right() <= pair[1].x)
        );
    }

    #[test]
    fn line_ink_factor_stays_bounded_and_opt_in() {
        let off = Parameters::default();
        assert_eq!(line_ink_factor(&off, 0, 5), 1.);
        let on = Parameters {
            line_ink_variation: 100,
            seed: 13,
            ..Default::default()
        };
        let vals: Vec<f32> = (0..12).map(|i| line_ink_factor(&on, 0, i)).collect();
        assert!(vals.iter().all(|&v| (0.70..=1.0).contains(&v)));
        assert!(vals.iter().any(|&v| v < 0.95));
    }
}
