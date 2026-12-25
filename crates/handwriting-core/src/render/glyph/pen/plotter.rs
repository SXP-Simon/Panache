//! Trim only the auxiliary samples inserted by MathPen::bowed_segment.
use std::collections::HashMap;

type Point = (f32, f32);

pub(super) fn compact(lines: &mut [Vec<Point>], source: &[Vec<Point>], scale: i32) {
    // Invert draw_with_bow's pixel-centre offset before any translation.
    // Both sampling scales (1 and 4) are exact binary fractions. Integer
    // products fit in i64 within the raster bounds checked by compose_paths.
    let scale = scale as f32;
    let grid = |(x, y): Point| {
        (
            ((x + 0.5) * scale - 0.5) as i64,
            ((y + 0.5) * scale - 0.5) as i64,
        )
    };
    // Keep every original vertex, and all coordinates visited more than once,
    // even if the other stroke only meets this one halfway along a straight.
    let mut pinned = HashMap::new();
    for &(x, y) in source.iter().flatten() {
        pinned.insert(
            ((x * scale).round() as i64, (y * scale).round() as i64),
            true,
        );
    }
    for &p in lines.iter().flatten() {
        pinned
            .entry(grid(p))
            .and_modify(|keep| *keep = true)
            .or_insert(false);
    }

    for line in lines {
        if line.len() < 3 || line.first() == line.last() {
            continue;
        }
        let mut kept = 0;
        for i in 0..line.len() {
            let p = line[i];
            if kept >= 2 {
                let a = grid(line[kept - 2]);
                let b = grid(line[kept - 1]);
                let c = grid(p);
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let (ex, ey) = (c.0 - b.0, c.1 - b.1);
                if dx * ey == dy * ex && dx * ex + dy * ey > 0 && !pinned[&b] {
                    kept -= 1;
                }
            }
            line[kept] = p;
            kept += 1;
        }
        line.truncate(kept);
        line.shrink_to_fit();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knots_crossings_and_arrowheads_survive_both_sampling_scales() {
        let source = [
            vec![(-4., 0.), (-2., 0.), (4., 0.)],
            vec![(1., -2.), (1., 2.)],
            vec![(2., -2.), (4., 0.), (2., 2.)],
        ];
        for scale in [1, 4] {
            let offset = 0.5 / scale as f32 - 0.5;
            let point = |x: i32, y: i32| (x as f32 + offset, y as f32 + offset);
            let mut paths = [
                (-4..=4).map(|x| point(x, 0)).collect(),
                (-2..=2).map(|y| point(1, y)).collect(),
                (-2_i32..=2).map(|y| point(4 - y.abs(), y)).collect(),
            ];
            compact(&mut paths, &source, scale);
            assert_eq!(paths[0], [-4, -2, 1, 4].map(|x| point(x, 0)));
            assert_eq!(paths[1], [-2, 0, 2].map(|y| point(1, y)));
            assert_eq!(paths[2], [point(2, -2), point(4, 0), point(2, 2)]);
        }
    }

    #[test]
    fn loops_reversals_and_one_grid_step_bends_are_never_shortcut() {
        let original = [
            vec![(0., 0.), (1., 0.), (2., 0.), (1., 1.), (0., 0.)],
            vec![(0., -1.), (3., -1.), (1., -1.)],
            vec![(-1000., 5.), (0., 5.), (1000., 6.)],
        ];
        let mut lines = original.clone();
        compact(&mut lines, &[], 1);
        assert_eq!(lines, original);
    }
}
