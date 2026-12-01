//! Trace both edges of a printed stroke on the original photograph.
use crate::paper::{PaperLayout, focus::luma};
use anyhow::Result;
use handwriting_core::Cancellation;
use image::RgbaImage;

struct Guide {
    // Sampling paper space also handles a rotated page and piecewise curved rulings.
    points: [[f32; 2]; 17],
}

impl Guide {
    fn new(layout: &PaperLayout, row: i32) -> Self {
        let left = layout.left as f32;
        let width = (layout.width - layout.right) as f32 - left;
        let y = layout.top as f32 + (row as f32 + 1.) * layout.line_spacing;
        Self {
            points: std::array::from_fn(|i| {
                let x = left + width * i as f32 / 16.;
                layout
                    .projection
                    .as_ref()
                    .map_or([x, y], |p| p.photo_point(x, y))
            }),
        }
    }

    fn y(&self, x: f32) -> f32 {
        let i = self
            .points
            .partition_point(|p| p[0] < x)
            .saturating_sub(1)
            .min(15);
        let ([ax, ay], [bx, by]) = (self.points[i], self.points[i + 1]);
        ay + (by - ay) * ((x - ax) / (bx - ax))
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
        let [x, y] = guide.points[8];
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
        let [cx, cy] = guide.points[8];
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
        let guide_width = guide.points[16][0] - guide.points[0][0];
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
