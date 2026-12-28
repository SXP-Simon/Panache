//! Sample the primary font once to choose the geometry of the mathematical pen.
use super::super::radical::RootShape;
use super::{Glyph, Glyphs, GrayImage, MathPen};
use fontdue::Font;

const SAMPLE_SIZE: f32 = 96.;

impl MathPen {
    pub fn sample(font: &Font) -> Self {
        let mut widths: Vec<_> = ['n', 'x', '1', '十', '口']
            .into_iter()
            .filter_map(|c| stroke_width(font, c))
            .collect();
        widths.sort_by(f32::total_cmp);
        let width = widths
            .get(widths.len() / 2)
            .copied()
            .unwrap_or(0.025)
            .clamp(0.009, 0.065);
        let (x, _) = font.rasterize('x', SAMPLE_SIZE);
        let (height, axis) = if x.height > 0 {
            (
                (x.height as f32 / SAMPLE_SIZE).clamp(0.30, 0.70),
                -(x.height as f32 / 2. + x.ymin as f32) / SAMPLE_SIZE,
            )
        } else {
            (0.48, -0.27)
        };
        Self {
            record_paths: false,
            width,
            axis: axis.clamp(-0.4, -0.16),
            height,
            lower: lower_height(font).unwrap_or(height).clamp(0.25, height),
            cap: ['H', '1']
                .into_iter()
                .filter(|c| font.lookup_glyph_index(*c) != 0)
                .map(|c| font.rasterize(c, SAMPLE_SIZE).0.height as f32 / SAMPLE_SIZE)
                .find(|cap| *cap > 0.)
                .unwrap_or(0.68)
                .clamp(height, 0.9),
            slant: slant(font),
            chevrons: ['<', '>'].map(|c| sample_chevron(font, c)),
            root: RootShape::sample(font),
            naturalness: 0.,
            seed: 0,
            legacy_mask: false,
            legacy_shaped_strokes: false,
            variable_contact: true,
            dynamics: false,
            freehand_turns: true,
        }
    }

    pub(crate) fn sample_book(book: &crate::FontBook) -> Self {
        let mut pen = Self::sample(book.primary());
        let Some(svg) = book.single_line_font() else {
            return pen;
        };
        if let Some((min_y, max_y)) = svg_y_bounds(svg, 'x') {
            let h = max_y - min_y;
            if h > 0.05 {
                pen.height = h.clamp(0.30, 0.70);
                pen.axis = (0.5 * (min_y + max_y)).clamp(-0.40, -0.16);
            }
        }
        let mut lower_heights: Vec<f32> = ['n', 'u', 'o', 'c', 'x']
            .into_iter()
            .filter_map(|c| svg_y_bounds(svg, c).map(|(lo, hi)| hi - lo))
            .filter(|h| *h > 0.05)
            .collect();
        if !lower_heights.is_empty() {
            lower_heights.sort_by(f32::total_cmp);
            pen.lower = lower_heights[lower_heights.len() / 2].clamp(0.25, pen.height);
        }
        if let Some(cap) = ['H', '1']
            .into_iter()
            .filter_map(|c| svg_y_bounds(svg, c).map(|(lo, hi)| hi - lo))
            .find(|h| *h > 0.05)
        {
            pen.cap = cap.clamp(pen.height, 0.90);
        }
        if let Some(slant) = svg_slant(svg) {
            pen.slant = slant;
        }
        pen
    }
}

fn svg_y_bounds(svg: &crate::svg_font::SingleLineSvgFont, c: char) -> Option<(f32, f32)> {
    let glyph = svg.glyph(c)?;
    let (mut min_y, mut max_y) = (f32::INFINITY, f32::NEG_INFINITY);
    for poly in &glyph.polylines {
        for &(_, y) in poly {
            if y.is_finite() {
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
    }
    (min_y.is_finite() && max_y.is_finite()).then_some((min_y, max_y))
}

fn svg_slant(svg: &crate::svg_font::SingleLineSvgFont) -> Option<f32> {
    for c in ['1', 'I', 'l'] {
        let Some(glyph) = svg.glyph(c) else {
            continue;
        };
        let Some((min_y, max_y)) = svg_y_bounds(svg, c) else {
            continue;
        };
        let h = max_y - min_y;
        if h <= 0.1 {
            continue;
        }
        let y_lo = min_y + h / 3.0;
        let y_hi = min_y + h * 2.0 / 3.0;
        let mut weighted_dx = 0.0_f32;
        let mut weighted_dy = 0.0_f32;
        for poly in &glyph.polylines {
            for pair in poly.windows(2) {
                let (mut ax, mut ay) = pair[0];
                let (mut bx, mut by) = pair[1];
                if !(ax.is_finite() && ay.is_finite() && bx.is_finite() && by.is_finite()) {
                    continue;
                }
                if ay > by {
                    std::mem::swap(&mut ax, &mut bx);
                    std::mem::swap(&mut ay, &mut by);
                }
                let dy = by - ay;
                if dy < 1e-4 {
                    continue;
                }
                let s_lo = ay.max(y_lo);
                let s_hi = by.min(y_hi);
                if s_hi <= s_lo {
                    continue;
                }
                let t0 = (s_lo - ay) / dy;
                let t1 = (s_hi - ay) / dy;
                let x0 = ax + (bx - ax) * t0;
                let x1 = ax + (bx - ax) * t1;
                let span_y = s_hi - s_lo;
                // Only count stem-like near-vertical segments (skip diagonal flags/serifs).
                if ((x0 - x1) / span_y).abs() <= 0.45 {
                    weighted_dx += x0 - x1;
                    weighted_dy += span_y;
                }
            }
        }
        if weighted_dy > 0.05 {
            return Some((weighted_dx / weighted_dy).clamp(-0.22, 0.22));
        }
    }
    None
}

// 手写字体的 x 常高于其它小写字母；取多个小写字母的中位高度。
fn lower_height(font: &Font) -> Option<f32> {
    let mut heights: Vec<_> = ['n', 'u', 'o', 'c', 'x']
        .into_iter()
        .filter(|c| font.lookup_glyph_index(*c) != 0)
        .map(|c| font.rasterize(c, SAMPLE_SIZE).0.height as f32 / SAMPLE_SIZE)
        .filter(|h| *h > 0.)
        .collect();
    heights.sort_by(f32::total_cmp);
    heights.get(heights.len() / 2).copied()
}

fn stroke_width(font: &Font, c: char) -> Option<f32> {
    if font.lookup_glyph_index(c) == 0 {
        return None;
    }
    let (m, data) = font.rasterize(c, SAMPLE_SIZE);
    let mut area = 0.;
    let mut perimeter = 0.;
    for y in 0..m.height {
        for x in 0..m.width {
            if data[y * m.width + x] < 96 {
                continue;
            }
            area += 1.;
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let (xx, yy) = (x as i32 + dx, y as i32 + dy);
                if xx < 0
                    || yy < 0
                    || xx >= m.width as i32
                    || yy >= m.height as i32
                    || data[yy as usize * m.width + xx as usize] < 96
                {
                    perimeter += 1.;
                }
            }
        }
    }

    (perimeter > 0.).then(|| 2. * area / perimeter / SAMPLE_SIZE)
}

fn slant(font: &Font) -> f32 {
    let (m, data) = font.rasterize('1', SAMPLE_SIZE);
    // The first and last occupied scan lines determine the slope of the digit's middle third.
    let mut centers = (m.height / 3..m.height * 2 / 3).filter_map(|y| {
        let row = &data[y * m.width..(y + 1) * m.width];
        let mut sum = 0;
        let mut count: usize = 0;
        for (x, &alpha) in row.iter().enumerate() {
            if alpha >= 128 {
                sum += x;
                count += 1;
            }
        }
        (count > 0).then(|| (y as f32, sum as f32 / count as f32))
    });
    let Some(first) = centers.next() else {
        return 0.;
    };
    let last = centers.next_back().unwrap_or(first);
    ((first.1 - last.1) / (last.0 - first.0).max(1.)).clamp(-0.12, 0.12)
}

fn sample_chevron(font: &Font, c: char) -> Option<GrayImage> {
    if font.lookup_glyph_index(c) == 0 {
        return None;
    }
    let (m, data) = font.rasterize(c, SAMPLE_SIZE);
    if m.width < 3 || m.height < 3 {
        return None;
    }
    let g = Glyphs::trim(Glyph {
        native: None,
        mask: GrayImage::from_raw(m.width as u32, m.height as u32, data)?,
        advance: m.advance_width,
        left: 0,
        top: 0,
        ink: true,
    });
    let mask = g.mask;
    let mut bands = [(0., 0.); 3];
    for (x, y, p) in mask.enumerate_pixels() {
        if p[0] >= 96 {
            let band = (y * 3 / mask.height()).min(2) as usize;
            bands[band].0 += x as f32;
            bands[band].1 += 1.;
        }
    }
    if bands.iter().any(|b| b.1 == 0.) {
        return None;
    }
    let outer = (bands[0].0 / bands[0].1 + bands[2].0 / bands[2].1) / 2.;
    let middle = bands[1].0 / bands[1].1;
    let direction = if c == '<' {
        outer - middle
    } else {
        middle - outer
    };
    (direction > mask.width() as f32 * 0.12).then_some(mask)
}
