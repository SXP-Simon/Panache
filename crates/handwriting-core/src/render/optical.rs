//! Balance visible whitespace after wrapping, without remeasuring words or formulas.
use super::LineUnit;
use crate::{PaperPattern, Parameters};
use icu_properties::{CodePointMapData, props::Script};

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Han,
    Latin,
    Mark,
    Open,
    Close,
}

fn kind(u: &LineUnit) -> Option<Kind> {
    if u.rigid || !u.glyph.ink {
        return None;
    }
    let c = u.letter?;
    match CodePointMapData::<Script>::new().get(c) {
        Script::Han => Some(Kind::Han),
        Script::Latin => Some(Kind::Latin),
        _ if "，。；：！？、,.!?;:".contains(c) => Some(Kind::Mark),
        _ if "（“‘《【〔〈「『([{".contains(c) => Some(Kind::Open),
        _ if "）”’》】〕〉」』)]}".contains(c) => Some(Kind::Close),
        _ => None,
    }
}

fn row(u: &LineUnit, y: i32, top: i32) -> &[u8] {
    let width = u.glyph.mask.width() as usize;
    let start = (y - top) as usize * width;
    &u.glyph.mask.as_raw()[start..start + width]
}

// Mean uninked depth inside the two bounding boxes. Missing rows count
// toward airy pairs such as 一二, even if their strokes never share a row.
fn inset(a: &LineUnit, b: &LineUnit, em: f32, both_han: bool) -> f32 {
    let top_a = a.dy + a.glyph.top;
    let top_b = b.dy + b.glyph.top;
    let bottom = (a.dy + a.glyph.bottom()).min(b.dy + b.glyph.bottom());
    let mut depth = 0.;
    let mut shared = 0.;
    let limit = em * 0.38;
    for y in top_a.max(top_b)..bottom {
        let Some(da) = row(a, y, top_a).iter().rev().position(|&v| v >= 16) else {
            continue;
        };
        let Some(db) = row(b, y, top_b).iter().position(|&v| v >= 16) else {
            continue;
        };
        depth += ((da + db) as f32).min(limit);
        shared += 1.;
    }
    let missing = if both_han {
        (0.72 * em - shared).max(0.)
    } else {
        0.
    };
    (depth + missing * limit) / (shared + missing).max(1.)
}

fn adjustment(a: &LineUnit, b: &LineUnit, p: &Parameters) -> f32 {
    let em = p.font_size;
    let (both_han, target, compression) = match (kind(a), kind(b)) {
        (Some(Kind::Han), Some(Kind::Han)) => (true, 0.34, 0.115),
        (Some(Kind::Mark | Kind::Close), Some(Kind::Open)) => (false, 0.22, 0.78),
        (Some(Kind::Mark), Some(Kind::Close)) => (false, 0.10, 0.56),
        (Some(Kind::Close), Some(Kind::Mark | Kind::Close)) => (false, 0.075, 0.56),
        (Some(Kind::Open), Some(Kind::Open)) => (false, 0.075, 0.56),
        (_, Some(Kind::Open)) => (false, 0.20, 0.56),
        (Some(Kind::Open), _) => (false, 0.075, 0.22),
        (_, Some(Kind::Mark | Kind::Close)) => (false, 0.075, 0.22),
        (Some(Kind::Mark | Kind::Close), _) => (false, 0.25, 0.56),
        (Some(Kind::Latin), Some(Kind::Han)) | (Some(Kind::Han), Some(Kind::Latin)) => {
            (false, 0.19, 0.13)
        }
        _ => return 0.,
    };
    let gap = (b.x + b.glyph.left - a.x - a.glyph.right()) as f32;
    let desired = p.word_spacing + target * em - gap - inset(a, b, em, both_han);
    // Ink-only previews must never move the letters. Allow for two pixels
    // of dilation on each side and one clear column, even with a thin pen.
    // If the original gap is smaller, don't tighten it further.
    let gutter = (em * 0.055).ceil().max(5.);
    let lower = (gutter - gap).min(0.).max(-compression * em);
    desired.clamp(lower, 0.10 * em) * f32::from(p.optical_spacing) / 100.
}

pub(super) fn apply(line: &mut [LineUnit], p: &Parameters, width: u32) {
    if p.monospaced || p.grid_layout || p.paper_pattern == Some(PaperPattern::Grid) {
        return;
    }
    let last = line.last().map(|u| u.id);
    for run in line.split_mut(|u| kind(u).is_none()) {
        if run.len() < 2 || !run.iter().any(|u| kind(u) == Some(Kind::Han)) {
            continue;
        }
        let end = run.last().unwrap();
        let room = if Some(end.id) == last {
            (width as f32 - p.effective_right_margin().max(0.) - (end.x + end.glyph.right()) as f32)
                .floor()
                .max(0.)
        } else {
            0.
        };
        let changes: Vec<_> = run
            .windows(2)
            .map(|pair| adjustment(&pair[0], &pair[1], p))
            .collect();
        let spread: f32 = changes.iter().map(|d| d.max(0.)).sum();
        let tighten: f32 = changes.iter().map(|d| (-d).max(0.)).sum();
        // A full line can only distribute space released by other pairs.
        let scale = if spread > room + tighten {
            (room + tighten) / spread
        } else {
            1.
        };
        let mut offset = 0f32;
        for (u, change) in run[1..].iter_mut().zip(changes) {
            offset += if change > 0. { change * scale } else { change };
            u.x += offset.round() as i32;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::ruled_tests::sample_line;
    use image::{GrayImage, Luma};

    fn units(text: &str) -> Vec<LineUnit> {
        text.chars()
            .enumerate()
            .map(|(i, c)| {
                let mut u = sample_line().pop().unwrap();
                u.letter = Some(c);
                u.id = i as u32;
                u.x = 40 * i as i32;
                u.glyph.mask = GrayImage::from_fn(32, 32, |_, y| {
                    let ink = match c {
                        '一' => (14..17).contains(&y),
                        '二' => (6..9).contains(&y) || (23..26).contains(&y),
                        _ => true,
                    };
                    Luma([if ink { 255 } else { 0 }])
                });
                u
            })
            .collect()
    }

    #[test]
    fn optical_spacing_distinguishes_contours_with_identical_bounding_widths() {
        let p = Parameters {
            font_size: 40.,
            optical_spacing: 100,
            ..Default::default()
        };
        let mut line = units("一二国田，甲ABC乙");
        apply(&mut line, &p, 640);
        let step = |i: usize| line[i].x - line[i - 1].x;
        assert_eq!(line[0].x, 0);
        assert!(step(1) < 40 && step(3) > 40 && step(4) < 40);
        assert_eq!((step(7), step(8)), (40, 40));
        for i in 1..line.len() {
            assert!(step(i) >= 35);
        }
    }

    #[test]
    fn optical_spacing_is_independent_of_ink_only_edits() {
        for ink_thickness in [-2., 0., 2.] {
            let p = Parameters {
                font_size: 40.,
                optical_spacing: 100,
                ink_thickness,
                ..Default::default()
            };
            let mut line = units("一二");
            apply(&mut line, &p, 300);
            assert_eq!(line[1].x, 37);
            assert_eq!(line[1].x - line[0].glyph.right(), 5);
        }
    }

    #[test]
    fn optical_spacing_cannot_spend_margin_compensation_beyond_the_canvas() {
        let p = Parameters {
            font_size: 40.,
            optical_spacing: 100,
            right_margin: 0.,
            word_spacing: 9.,
            ..Default::default()
        };
        assert!(p.effective_right_margin() < 0.);
        let mut line = units("国田国田");
        apply(&mut line, &p, 154);
        let last = line.last().unwrap();
        assert_eq!(last.x + last.glyph.right(), 154);
    }

    #[test]
    fn optical_spacing_keeps_fixed_cells_and_respects_available_room() {
        let mut p = Parameters {
            font_size: 40.,
            optical_spacing: 100,
            right_margin: 0.,
            word_spacing: 0.,
            ..Default::default()
        };
        let mut line = units("国田国田");
        apply(&mut line, &p, 152);
        assert_eq!(line.last().unwrap().x, 120);
        for (mono, grid, paper) in [
            (true, false, None),
            (false, true, None),
            (false, false, Some(PaperPattern::Grid)),
        ] {
            p.monospaced = mono;
            p.grid_layout = grid;
            p.paper_pattern = paper;
            let mut line = units("一二三");
            apply(&mut line, &p, 512);
            assert_eq!(line[1].x, 40);
        }
    }

    #[test]
    fn optical_spacing_tightens_opening_and_closing_brackets() {
        let p = Parameters {
            font_size: 40.,
            optical_spacing: 100,
            ..Default::default()
        };
        let mut line: Vec<LineUnit> = "无。（事）宇"
            .chars()
            .enumerate()
            .map(|(i, c)| {
                let mut u = sample_line().pop().unwrap();
                u.letter = Some(c);
                u.id = i as u32;
                u.x = 40 * i as i32;
                let (left, width) = match c {
                    '。' | '）' => (2, 10),
                    '（' => (28, 10),
                    _ => (4, 32),
                };
                u.glyph.left = left;
                u.glyph.mask = GrayImage::from_pixel(width, 32, Luma([255]));
                u
            })
            .collect();
        let gap = |line: &[LineUnit], i: usize| {
            line[i].x + line[i].glyph.left - (line[i - 1].x + line[i - 1].glyph.right())
        };
        let before_period_open = gap(&line, 2);
        let before_close_han = gap(&line, 5);
        apply(&mut line, &p, 640);
        assert!(gap(&line, 2) < before_period_open - 20);
        assert!(gap(&line, 5) < before_close_han - 10);
        for i in 1..line.len() {
            assert!(gap(&line, i) >= 5);
        }
    }
}
