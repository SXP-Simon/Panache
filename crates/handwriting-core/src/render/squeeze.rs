//! Natural end-of-line character squeezing to avoid awkward orphans near the
//! right margin without ever overlapping glyphs or disturbing rigid math/tables.
use super::LineUnit;
use crate::{PaperPattern, Parameters};

fn fixed_grid(p: &Parameters) -> bool {
    p.monospaced || p.grid_layout || p.paper_pattern == Some(PaperPattern::Grid)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::ruled_tests::sample_line;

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
                u.x = 40 + i * 24;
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
    fn end_of_line_squeeze_skips_rigid_math_and_grid_modes() {
        let p = Parameters {
            end_of_line_squeeze: 80,
            font_size: 40.,
            left_margin: 40.,
            ..Default::default()
        };
        // Rigid math units at the tail must not be squeezed.
        let mut rigid_line: Vec<LineUnit> = (0..4)
            .map(|i| {
                let mut u = sample_line().pop().unwrap();
                u.x = 40 + i * 24;
                u.rigid = true;
                u
            })
            .collect();
        assert!(try_end_of_line_squeeze(&mut rigid_line, &p, 140., 16., 146., 240.).is_none());

        // Monospaced / grid modes must never squeeze.
        let mono_p = Parameters {
            monospaced: true,
            ..p
        };
        let mut mono_line: Vec<LineUnit> = (0..5)
            .map(|i| {
                let mut u = sample_line().pop().unwrap();
                u.x = 40 + i * 24;
                u
            })
            .collect();
        assert!(try_end_of_line_squeeze(&mut mono_line, &mono_p, 160., 16., 166., 240.).is_none());
    }
}
