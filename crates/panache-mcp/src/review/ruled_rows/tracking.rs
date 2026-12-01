//! Trace both edges of a printed stroke on the original photograph.
use crate::paper::{PaperLayout, focus::luma};
use anyhow::Result;
use handwriting_core::Cancellation;
use image::RgbaImage;

struct Guide<'a> {
    layout: &'a PaperLayout,
    paper_y: f32,
    center: [f32; 2],
    photo_width: f32,
    paper_width: f32,
}

impl<'a> Guide<'a> {
    fn new(layout: &'a PaperLayout, row: i32) -> Self {
        let left = layout.left as f32;
        let paper_width = (layout.width - layout.right) as f32 - left;
        let paper_y = layout.top as f32 + (row as f32 + 1.) * layout.line_spacing;
        let project = |x| {
            layout
                .projection
                .as_ref()
                .map_or([x, paper_y], |p| p.photo_point(x, paper_y))
        };
        Self {
            layout,
            paper_y,
            center: project(left + paper_width / 2.),
            photo_width: project(left + paper_width)[0] - project(left)[0],
            paper_width,
        }
    }

    fn y(&self, x: f32) -> f32 {
        // At a fixed paper y, photo x is affine for both rotation and ruled projections.
        // Evaluate the same curve as the renderer, including off-grid measurements.
        self.layout.projection.as_ref().map_or(self.paper_y, |p| {
            let fraction = 0.5 + (x - self.center[0]) / self.photo_width;
            p.photo_point(
                self.layout.left as f32 + fraction * self.paper_width,
                self.paper_y,
            )[1]
        })
    }
}

#[derive(Clone, Copy)]
struct Band {
    x: i32,
    top: f32,
    bottom: f32,
}

impl Band {
    fn center(self) -> f32 {
        (self.top + self.bottom) / 2.
    }
}

// Pick a thin dark stroke with brighter paper on both sides. Its half-contrast band
// includes the visible width of a thick ruling; a one-sided paper edge has no support.
fn find_band(
    paper: &RgbaImage,
    x: i32,
    y: f32,
    radius: i32,
    probe: i32,
    contrast: i16,
) -> Option<Band> {
    let height = paper.height() as i32;
    let gray = |yy: i32| luma(paper[(x as u32, yy as u32)]);
    let center = y.round() as i32;
    let (score, _, best) = (center.saturating_sub(radius).max(probe)
        ..=center.saturating_add(radius).min(height - 1 - probe))
        .map(|yy| {
            (
                gray(yy - probe).min(gray(yy + probe)) - gray(yy),
                -(yy - center).abs(),
                yy,
            )
        })
        .max()?;
    if score < contrast {
        return None;
    }
    let half = gray(best) + score / 2;
    let mut top = best;
    let mut bottom = best;
    while top > best - probe && gray(top - 1) <= half {
        top -= 1;
    }
    while bottom < best + probe && gray(bottom + 1) <= half {
        bottom += 1;
    }
    Some(Band {
        x,
        top: top as f32,
        bottom: bottom as f32,
    })
}

// An earlier draft may use virtual baselines between two dark strokes. Infer
// the shared offset at page center before tracking individual lines; otherwise
// a darker neighboring header can be mistaken for the first text ruling.
pub(super) fn median_guide_offset(
    layout: &PaperLayout,
    paper: &RgbaImage,
    rows: impl Iterator<Item = i32>,
) -> Option<f32> {
    let mut offsets = Vec::new();
    for row in rows {
        let guide = Guide::new(layout, row);
        let [x, y] = guide.center;
        let spacing = Guide::new(layout, row.saturating_add(1)).y(x) - y;
        if !(5. ..=1024.).contains(&spacing) || !(0. ..paper.width() as f32).contains(&x) {
            continue;
        }
        if let Some(band) = find_band(
            paper,
            x.round().clamp(0., paper.width() as f32 - 1.) as i32,
            y,
            (spacing * 0.48).round().min(96.) as i32,
            (spacing * 0.17).round().clamp(3., 16.) as i32,
            12,
        ) {
            offsets.push((band.center() - y) / spacing);
        }
    }
    offsets.sort_unstable_by(f32::total_cmp);
    (offsets.len() >= 3).then(|| offsets[offsets.len() / 2])
}

pub(super) struct Track {
    bands: Vec<Band>,
    stride: i32,
    pub(super) guide_offset: f32,
}

impl Track {
    pub(super) fn left_x(&self) -> i32 {
        self.bands[0].x
    }

    pub(super) fn left_is_clipped(&self) -> bool {
        self.left_x() < self.stride
    }

    pub(super) fn trace(
        paper: &RgbaImage,
        layout: &PaperLayout,
        row: i32,
        offset: Option<f32>,
        cancel: &Cancellation,
    ) -> Result<Option<Self>> {
        let guide = Guide::new(layout, row);
        let neighbor = Guide::new(layout, row.saturating_add(1));
        let [cx, cy] = guide.center;
        let width = paper.width() as i32;
        let mid = cx.round() as i32;
        if !(0..width).contains(&mid) {
            return Ok(None);
        }
        let spacing = (neighbor.y(cx) - cy).abs();
        if !spacing.is_finite() || spacing < 5. {
            return Ok(None);
        }
        let probe = (spacing * 0.17).round().clamp(3., 16.) as i32;
        let search = (spacing * if offset.is_some() { 0.34 } else { 0.48 })
            .round()
            .clamp(2., 96.) as i32;
        let Some(seed) = find_band(
            paper,
            mid,
            cy + offset.unwrap_or(0.) * spacing,
            search,
            probe,
            12,
        ) else {
            return Ok(None);
        };
        let stride = (width / 360).clamp(1, 8);
        let mut bands = vec![seed];
        for direction in [-1, 1] {
            let mut last = seed;
            let mut x = mid + direction * stride;
            while (0..width).contains(&x) {
                cancel.check()?;
                let expected = last.center() + guide.y(x as f32) - guide.y(last.x as f32);
                if let Some(next) = find_band(paper, x, expected, (probe / 2).max(2), probe, 8)
                    && (next.center() - guide.y(x as f32) - (seed.center() - cy)).abs()
                        <= (0.48 * spacing).max(8.)
                {
                    bands.push(next);
                    last = next;
                } else if (x - last.x).abs() >= 3 * stride {
                    break;
                }
                x += direction * stride;
            }
        }
        let guide_width = guide.photo_width;
        if bands.len() < 5 || ((bands.len() * stride as usize) as f32) < guide_width * 0.40 {
            return Ok(None);
        }
        bands.sort_unstable_by_key(|b| b.x);
        Ok(Some(Self {
            bands,
            stride,
            guide_offset: seed.center() - cy,
        }))
    }

    pub(super) fn at(&self, x: i32) -> Option<(f32, f32)> {
        let i = self.bands.partition_point(|p| p.x < x);
        let next = self.bands.get(i)?;
        if next.x == x {
            return Some((next.top, next.bottom));
        }
        let prev = self.bands.get(i.checked_sub(1)?)?;
        if next.x - prev.x > 2 * self.stride {
            return None;
        }
        let t = (x - prev.x) as f32 / (next.x - prev.x) as f32;
        Some((
            prev.top + t * (next.top - prev.top),
            prev.bottom + t * (next.bottom - prev.bottom),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Guide as PaperGuide;

    #[test]
    fn tracker_uses_the_measured_bend_between_sampling_columns() {
        let guides = [100, 160].map(|y| PaperGuide {
            row: u16::from(y != 100),
            left: [0, y],
            right: [400, y],
            via: vec![[155, y], [163, y + 20], [170, y]],
        });
        let layout = PaperLayout::from_guides(401, 240, &guides).unwrap();
        let guide = Guide::new(&layout, 0);
        assert!((guide.y(163.) - 120.).abs() < 1e-4);
    }
}
