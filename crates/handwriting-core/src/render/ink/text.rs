//! Carry font rasterizer coverage with each independently perturbed four-connected stroke.
use super::coverage::{blend_coverage, sample_padded};
use super::normal;
use crate::render::glyph::flow::Gesture;
use crate::{Cancellation, Parameters, Result};
use image::{GrayImage, Pixel, Rgba, RgbaImage};
use rand_chacha::ChaCha8Rng;
use std::collections::VecDeque;

#[derive(Clone, Copy)]
struct Bounds {
    left: u32,
    right: u32,
    top: u32,
    bottom: u32,
}

impl Bounds {
    fn full(mask: &GrayImage) -> Self {
        Self {
            left: 0,
            right: mask.width() - 1,
            top: 0,
            bottom: mask.height() - 1,
        }
    }

    fn at(x: u32, y: u32) -> Self {
        Self {
            left: x,
            right: x,
            top: y,
            bottom: y,
        }
    }

    fn include(&mut self, x: u32, y: u32) {
        self.left = self.left.min(x);
        self.right = self.right.max(x);
        self.top = self.top.min(y);
        self.bottom = self.bottom.max(y);
    }

    fn center(self) -> (f64, f64) {
        (
            (f64::from(self.left) + f64::from(self.right)) / 2.,
            (f64::from(self.top) + f64::from(self.bottom)) / 2.,
        )
    }
}

struct Stroke {
    center: (f64, f64),
    bounds: Bounds,
}

// The transparent border lets both floods visit neighboring cells with fixed offsets.
// Keep newly covered pixels distinct from original coverage (0..=255) and stroke IDs.
const ADDED: u32 = 256;
const FIRST_STROKE: u32 = ADDED + 1;

struct Owners {
    cells: Vec<u32>,
    stride: usize,
}

impl Owners {
    fn row(&self, y: u32) -> &[u32] {
        let start = (y as usize + 1) * self.stride + 1;
        &self.cells[start..start + self.stride - 2]
    }
}

// A wider Han stroke can join two cores, or a thinner one can fall below
// 128. Number components from the original cores so changing this setting
// cannot shift the sequence of random samples for the rest of the document.
// Two bits per pixel distinguish empty, weak and solid. OR mirrors the
// max-coverage paste even when multiple glyphs overlap.
#[derive(Default)]
pub(in crate::render) struct StrokeCores(Vec<u64>);

impl StrokeCores {
    pub(in crate::render) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(in crate::render) fn record(&mut self, page: (u32, u32), mask: &GrayImage, x: i32, y: i32) {
        let width = page.0 as usize;
        if self.0.is_empty() {
            self.0.resize((width * page.1 as usize).div_ceil(32), 0);
        }
        for (dx, dy, row) in super::coverage::clipped_rows(mask, page, x, y) {
            let start = dy * width + dx;
            for (i, &alpha) in row.iter().enumerate() {
                if alpha != 0 {
                    let pos = start + i;
                    let class = if alpha >= 128 { 2 } else { 1 };
                    self.0[pos / 32] |= class << (2 * (pos % 32));
                }
            }
        }
    }

    fn classify(&self, pos: usize, adjusted: u8) -> u32 {
        match (self.0[pos / 32] >> (2 * (pos % 32))) & 3 {
            0 if adjusted == 0 => 0,
            0 => ADDED,
            1 => 1,
            _ => 128,
        }
    }
}

// Grow the original fringes first. Widening a Han stroke must not let it
// take over the antialiased edge of an adjacent letter or digit.
#[derive(Default)]
struct Fringes {
    original: VecDeque<usize>,
    added: VecDeque<usize>,
    expanding: bool,
}

impl Fringes {
    fn claim(&mut self, cells: &mut [u32], pos: usize, id: u32) {
        let queue = match cells[pos] {
            1..=127 if !self.expanding => &mut self.original,
            ADDED => &mut self.added,
            _ => return,
        };
        cells[pos] = id;
        queue.push_back(pos);
    }

    fn pop(&mut self) -> Option<usize> {
        self.original.pop_front().or_else(|| {
            self.expanding = true;
            self.added.pop_front()
        })
    }
}

pub(in crate::render) struct StrokeLayout<'a> {
    cores: Option<&'a StrokeCores>,
    motion: &'a dyn Fn((f64, f64)) -> Option<Gesture>,
    first: std::collections::HashMap<u32, (f64, f64, f64)>,
}

impl<'a> StrokeLayout<'a> {
    pub(in crate::render) fn new(
        cores: Option<&'a StrokeCores>,
        motion: &'a dyn Fn((f64, f64)) -> Option<Gesture>,
    ) -> Self {
        Self {
            cores,
            motion,
            first: Default::default(),
        }
    }

    // Erosion can split a letter into many dark cores. Reuse the first
    // shift and angle about the glyph centre. Still draw every random
    // sample to preserve the motion of later letters and pages.
    fn place(&mut self, p: &Parameters, center: (f64, f64), sample: &mut Motion) -> (f64, f64) {
        let Some(gesture) = (self.motion)(center) else {
            return center;
        };
        if let Some([dx, dy, angle]) = gesture.flow {
            let k = crate::render::glyph::flow::movement(p);
            sample.dx += k * (dx - sample.dx * 0.78);
            sample.dy += k * (dy - sample.dy * 0.72);
            sample.angle += k * (angle - sample.angle * 0.68);
        }
        if let Some((id, pivot)) = gesture.shared {
            let (dx, dy, theta) =
                *self
                    .first
                    .entry(id)
                    .or_insert((sample.dx, sample.dy, sample.angle));
            sample.dx = dx;
            sample.dy = dy;
            sample.angle = theta;
            pivot
        } else {
            center
        }
    }
}

// Number solid cores in the original scan order. Grow all their weak fringes together so
// neighboring strokes keep separate transforms even when their antialiasing touches.
fn stroke_owners(
    mask: &GrayImage,
    band: Bounds,
    cores: Option<&StrokeCores>,
    cancel: &Cancellation,
) -> Result<(Owners, Vec<Stroke>)> {
    let width = (band.right - band.left + 1) as usize;
    let height = (band.bottom - band.top + 1) as usize;
    let stride = width + 2;
    let mut cells = vec![0; stride * (height + 2)];
    for (y, row) in cells
        .chunks_exact_mut(stride)
        .skip(1)
        .take(height)
        .enumerate()
    {
        cancel.check()?;
        let offset = (band.top as usize + y) * mask.width() as usize + band.left as usize;
        let source = &mask.as_raw()[offset..offset + width];
        let target = &mut row[1..width + 1];
        if let Some(cores) = cores {
            // New coverage belongs to a fringe, never to a new solid core.
            // The renderer still paints the actual alpha from the adjusted mask.
            for (pos, (dst, &src)) in (offset..).zip(target.iter_mut().zip(source)) {
                *dst = cores.classify(pos, src);
            }
        } else {
            for (dst, &src) in target.iter_mut().zip(source) {
                *dst = u32::from(src);
            }
        }
    }
    let mut strokes = Vec::new();
    let mut core = Vec::new();
    let mut fringe = Fringes::default();
    let mut visited = 0usize;
    for y in 0..height {
        cancel.check()?;
        let start = (y + 1) * stride + 1;
        for seed in start..start + width {
            if !(128..=255).contains(&cells[seed]) {
                continue;
            }
            let id = FIRST_STROKE + strokes.len() as u32;
            let mut bounds = Bounds::at((seed - start) as u32, y as u32);
            cells[seed] = id;
            core.push(seed);
            while let Some(pos) = core.pop() {
                bounds.include((pos % stride - 1) as u32, (pos / stride - 1) as u32);
                let up = pos - stride;
                let down = pos + stride;
                for adj in [up, down, pos - 1, pos + 1] {
                    match cells[adj] {
                        128..=255 => {
                            cells[adj] = id;
                            core.push(adj);
                        }
                        _ => fringe.claim(&mut cells, adj, id),
                    }
                }
                for adj in [up - 1, up + 1, down - 1, down + 1] {
                    fringe.claim(&mut cells, adj, id);
                }
                visited += 1;
                if visited.is_multiple_of(8192) {
                    cancel.check()?;
                }
            }
            strokes.push(Stroke {
                center: bounds.center(),
                bounds,
            });
        }
    }
    while let Some(pos) = fringe.pop() {
        let id = cells[pos];
        strokes[(id - FIRST_STROKE) as usize]
            .bounds
            .include((pos % stride - 1) as u32, (pos / stride - 1) as u32);
        let up = pos - stride;
        let down = pos + stride;
        for adj in [
            up - 1,
            up,
            up + 1,
            pos - 1,
            pos + 1,
            down - 1,
            down,
            down + 1,
        ] {
            fringe.claim(&mut cells, adj, id);
        }
        visited += 1;
        if visited.is_multiple_of(8192) {
            cancel.check()?;
        }
    }
    Ok((Owners { cells, stride }, strokes))
}

struct Motion {
    dx: f64,
    dy: f64,
    angle: f64,
    fill: Rgba<u8>,
}

impl Motion {
    fn sample(p: &Parameters, rng: &mut ChaCha8Rng) -> Self {
        let dx = normal(rng, p.perturb_x_sigma).into();
        let dy = normal(rng, p.perturb_y_sigma).into();
        let angle = normal(rng, p.perturb_theta_sigma).into();
        let ink = normal(rng, p.ink_depth_sigma);
        let mut fill = Rgba(p.fill);
        for channel in &mut fill.0[..3] {
            *channel = (f32::from(*channel) + ink).clamp(0., 255.) as u8;
        }
        Self {
            dx,
            dy,
            angle,
            fill,
        }
    }
}

fn paint_stroke(
    canvas: &mut RgbaImage,
    stamp: &GrayImage, // one transparent pixel of padding on every side
    origin: (u32, u32),
    pivot: (f64, f64),
    motion: Motion,
    cancel: &Cancellation,
) -> Result<()> {
    let (ox, oy) = (f64::from(origin.0), f64::from(origin.1));
    let (cx, cy) = (pivot.0 - ox, pivot.1 - oy);
    let (tx, ty) = (pivot.0 + motion.dx, pivot.1 + motion.dy);
    let (sin, cos) = motion.angle.sin_cos();
    // The bilinear kernel has support one source pixel beyond each edge center.
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for x in [-1., f64::from(stamp.width() - 2)] {
        for y in [-1., f64::from(stamp.height() - 2)] {
            let xx = (x - cx) * cos + (y - cy) * sin + tx;
            let yy = (y - cy) * cos - (x - cx) * sin + ty;
            min_x = min_x.min(xx);
            min_y = min_y.min(yy);
            max_x = max_x.max(xx);
            max_y = max_y.max(yy);
        }
    }
    let left = min_x.ceil() as usize;
    let right = (max_x.floor() as usize)
        .saturating_add(1)
        .min(canvas.width() as usize);
    if left >= right {
        return Ok(());
    }
    let width = canvas.width() as usize;
    for y in min_y.ceil() as u32..=(max_y.floor() as u32).min(canvas.height() - 1) {
        cancel.check()?;
        let start = (y as usize * width + left) * 4;
        let row = &mut canvas.as_mut()[start..start + (right - left) * 4];
        let (rx, ry) = (left as f64 - tx, f64::from(y) - ty);
        let mut sx = rx * cos - ry * sin + cx;
        let mut sy = rx * sin + ry * cos + cy;
        for pixel in row.chunks_exact_mut(4) {
            let coverage = sample_padded(stamp, sx, sy);
            if coverage != 0 {
                blend_coverage(Rgba::from_slice_mut(pixel), motion.fill, coverage);
            }
            sx += cos;
            sy += sin;
        }
    }
    Ok(())
}

fn paint_band(
    mask: &mut GrayImage,
    canvas: &mut RgbaImage,
    band: Bounds,
    p: &Parameters,
    rng: &mut ChaCha8Rng,
    cancel: &Cancellation,
    layout: &mut StrokeLayout<'_>,
) -> Result<()> {
    let (owners, strokes) = stroke_owners(mask, band, layout.cores, cancel)?;
    if p.perturb_x_sigma == 0. && p.perturb_y_sigma == 0. && p.perturb_theta_sigma == 0. {
        let colors: Vec<_> = strokes
            .iter()
            .map(|_| Motion::sample(p, rng).fill)
            .collect();
        return paint_in_place(
            mask,
            canvas,
            band,
            |x, y| {
                let owner = owners.row(y - band.top)[(x - band.left) as usize];
                if owner < FIRST_STROKE {
                    Rgba(p.fill)
                } else {
                    colors[(owner - FIRST_STROKE) as usize]
                }
            },
            cancel,
        );
    }
    let width = mask.width() as usize;
    let mut scratch = Vec::new();
    for (index, stroke) in strokes.into_iter().enumerate() {
        let b = stroke.bounds;
        let id = FIRST_STROKE + index as u32;
        let stamp_width = (b.right - b.left + 1) as usize;
        let stamp_height = (b.bottom - b.top + 1) as usize;
        let stride = stamp_width + 2;
        scratch.resize(stride * (stamp_height + 2), 0);
        scratch[..stride].fill(0);
        scratch[(stamp_height + 1) * stride..].fill(0);
        for (y, dst) in (b.top..=b.bottom).zip(scratch.chunks_exact_mut(stride).skip(1)) {
            cancel.check()?;
            let offset = (band.top + y) as usize * width + (band.left + b.left) as usize;
            let row = &mut mask.as_mut()[offset..offset + stamp_width];
            let labels = &owners.row(y)[b.left as usize..=b.right as usize];
            dst[0] = 0;
            dst[stride - 1] = 0;
            for ((sample, &owner), coverage) in dst[1..stride - 1].iter_mut().zip(labels).zip(row) {
                *sample = if owner == id {
                    std::mem::take(coverage)
                } else {
                    0
                };
            }
        }
        let stamp = GrayImage::from_raw(stride as u32, stamp_height as u32 + 2, scratch).unwrap();
        let center = (
            stroke.center.0 + f64::from(band.left),
            stroke.center.1 + f64::from(band.top),
        );
        let mut sample = Motion::sample(p, rng);
        let center = layout.place(p, center, &mut sample);
        paint_stroke(
            canvas,
            &stamp,
            (band.left + b.left, band.top + b.top),
            center,
            sample,
            cancel,
        )?;
        scratch = stamp.into_raw();
    }
    // Entirely faint marks have no historical perturbation draw. Preserve them in place
    // without advancing the shared page RNG or leaving them in the next page's mask.
    paint_in_place(mask, canvas, band, |_, _| Rgba(p.fill), cancel)
}

fn paint_in_place(
    mask: &mut GrayImage,
    canvas: &mut RgbaImage,
    band: Bounds,
    fill: impl Fn(u32, u32) -> Rgba<u8>,
    cancel: &Cancellation,
) -> Result<()> {
    let width = mask.width() as usize;
    for y in band.top..=band.bottom {
        cancel.check()?;
        let offset = y as usize * width;
        let row = &mut mask.as_mut()[offset + band.left as usize..=offset + band.right as usize];
        for (x, sample) in (band.left..=band.right).zip(row) {
            if *sample != 0 {
                blend_coverage(&mut canvas[(x, y)], fill(x, y), std::mem::take(sample));
            }
        }
    }
    Ok(())
}

pub(in crate::render) fn perturb(
    mask: &mut GrayImage,
    canvas: &mut RgbaImage,
    p: &Parameters,
    rng: &mut ChaCha8Rng,
    cancel: &Cancellation,
) -> Result<()> {
    perturb_with_layout(
        mask,
        canvas,
        p,
        rng,
        cancel,
        StrokeLayout::new(None, &|_| None),
    )
}

pub(in crate::render) fn needs_stroke_owners(p: &Parameters) -> bool {
    p.perturb_x_sigma != 0.
        || p.perturb_y_sigma != 0.
        || p.perturb_theta_sigma != 0.
        || p.ink_depth_sigma != 0.
}

pub(in crate::render) fn perturb_with_layout(
    mask: &mut GrayImage,
    canvas: &mut RgbaImage,
    p: &Parameters,
    rng: &mut ChaCha8Rng,
    cancel: &Cancellation,
    mut layout: StrokeLayout<'_>,
) -> Result<()> {
    if mask.is_empty() {
        return Ok(());
    }
    if !needs_stroke_owners(p) {
        return paint_in_place(
            mask,
            canvas,
            Bounds::full(mask),
            |_, _| Rgba(p.fill),
            cancel,
        );
    }
    // Empty rows separate independent ink. Allocate labels only for the currently
    // occupied band, and release them before continuing to the next lines of text.
    let mut band = None;
    for y in 0..mask.height() {
        cancel.check()?;
        let row_start = y as usize * mask.width() as usize;
        let row = &mask.as_raw()[row_start..row_start + mask.width() as usize];
        if let Some(left) = row.iter().position(|&v| v != 0) {
            let right = row.iter().rposition(|&v| v != 0).unwrap();
            let bounds = band.get_or_insert(Bounds::at(left as u32, y));
            bounds.left = bounds.left.min(left as u32);
            bounds.right = bounds.right.max(right as u32);
            bounds.bottom = y;
        } else if let Some(bounds) = band.take() {
            paint_band(mask, canvas, bounds, p, rng, cancel, &mut layout)?;
        }
    }
    if let Some(bounds) = band {
        paint_band(mask, canvas, bounds, p, rng, cancel, &mut layout)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Luma;
    use rand::{Rng, SeedableRng};

    #[test]
    fn identity_keeps_all_coverages_and_clears_the_reusable_page_mask() {
        for depth in [0., 2.] {
            let mut mask =
                GrayImage::from_fn(256, 2, |x, y| Luma([if y == 1 { x as u8 } else { 0 }]));
            let mut canvas = RgbaImage::new(256, 2);
            let params = Parameters {
                fill: [30, 80, 70, 153],
                perturb_x_sigma: 0.,
                perturb_y_sigma: 0.,
                perturb_theta_sigma: 0.,
                ink_depth_sigma: depth,
                ..Parameters::default()
            };
            perturb(
                &mut mask,
                &mut canvas,
                &params,
                &mut ChaCha8Rng::seed_from_u64(1),
                &Cancellation::default(),
            )
            .unwrap();
            for x in 0..256 {
                assert_eq!(
                    canvas[(x, 1)][3],
                    ((x * 153 + 127) / 255) as u8,
                    "coverage {x}"
                );
                assert_eq!(canvas[(x, 0)][3], 0);
            }
            assert!(mask.as_raw().iter().all(|&v| v == 0));
        }
    }

    #[test]
    fn shared_letter_motion_preserves_later_cores_and_rng() {
        let p = Parameters {
            perturb_x_sigma: 2.,
            perturb_y_sigma: 1.,
            perturb_theta_sigma: 0.04,
            ink_depth_sigma: 2.,
            ..Parameters::default()
        };
        let draw = |shared: bool| {
            let mut mask = GrayImage::new(124, 40);
            for x in 20..=44 {
                mask[(x, 20)] = Luma([if (25..40).contains(&x) { 70 } else { 190 }]);
            }
            for x in 91..97 {
                mask[(x, 20)] = Luma([198]);
            }
            let mut canvas = RgbaImage::new(124, 40);
            let mut rng = ChaCha8Rng::seed_from_u64(12);
            perturb_with_layout(
                &mut mask,
                &mut canvas,
                &p,
                &mut rng,
                &Cancellation::default(),
                StrokeLayout::new(None, &|(x, _)| {
                    (shared && x < 60.).then_some(Gesture {
                        flow: None,
                        shared: Some((4, (32., 20.))),
                    })
                }),
            )
            .unwrap();
            (canvas, rng.next_u64())
        };
        let (free, a) = draw(false);
        let (together, b) = draw(true);
        assert_eq!(a, b);
        assert_ne!(free, together);
        assert_eq!(
            image::imageops::crop_imm(&free, 70, 0, 54, 40).to_image(),
            image::imageops::crop_imm(&together, 70, 0, 54, 40).to_image()
        );
    }

    #[test]
    fn fringe_uses_nearest_core_with_stable_ties_and_core_pivots() {
        let mask = GrayImage::from_raw(
            9,
            3,
            vec![
                0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 200, 20, 20, 20, 200, 0, 0, 0, 0, 200, 0, 0, 0, 0,
                200, 0, 9,
            ],
        )
        .unwrap();
        let (owners, strokes) =
            stroke_owners(&mask, Bounds::full(&mask), None, &Cancellation::default()).unwrap();
        assert_eq!(strokes.len(), 3);
        assert_eq!(owners.row(1)[2], FIRST_STROKE);
        assert_eq!(owners.row(1)[3], FIRST_STROKE);
        assert_eq!(owners.row(1)[4], FIRST_STROKE + 1);
        assert_eq!(owners.row(2)[6], FIRST_STROKE + 2);
        assert_eq!(owners.row(2)[8], 9);
        assert_eq!(strokes[0].center, (1., 1.5));
        assert_eq!(strokes[1].center, (5., 1.));
    }

    #[test]
    fn wider_stroke_does_not_steal_existing_fringes() {
        let original = GrayImage::from_raw(8, 1, vec![200, 0, 0, 30, 30, 30, 30, 200]).unwrap();
        let mut cores = StrokeCores::default();
        cores.record(original.dimensions(), &original, 0, 0);
        let mut wider = original.clone();
        wider[(1, 0)][0] = 200;
        wider[(2, 0)][0] = 200;
        let (owners, strokes) = stroke_owners(
            &wider,
            Bounds::full(&wider),
            Some(&cores),
            &Cancellation::default(),
        )
        .unwrap();
        assert_eq!(strokes.len(), 2);
        assert_eq!(owners.row(0)[0], FIRST_STROKE);
        assert!(owners.row(0)[1..3].iter().all(|&id| id >= FIRST_STROKE));
        assert_eq!(&owners.row(0)[3..], &[FIRST_STROKE + 1; 5]);
    }

    #[test]
    fn adjusted_coverage_keeps_clipped_core_order_without_repainting_the_original_ink() {
        let (w, h) = (67, 4);
        let mark = GrayImage::from_raw(5, 1, vec![255, 0, 128, 127, 255]).unwrap();
        let mut cores = StrokeCores::default();
        let mut mask = GrayImage::new(w, h);
        for (x, y) in [(-2, 0), (62, 0), (64, 3)] {
            cores.record((w, h), &mark, x, y);
            super::super::paste_mask(&mut mask, &mark, x, y);
        }
        let params = Parameters {
            perturb_x_sigma: 0.,
            perturb_y_sigma: 0.,
            perturb_theta_sigma: 0.,
            ink_depth_sigma: 20.,
            ..Parameters::default()
        };
        let cancel = Cancellation::default();
        let mut rng = ChaCha8Rng::seed_from_u64(42);
        let mut control = rng.clone();
        let mut original = RgbaImage::new(w, h);
        perturb(
            &mut mask.clone(),
            &mut original,
            &params,
            &mut control,
            &cancel,
        )
        .unwrap();

        // Join two cores, and fade another one below the solid threshold.
        mask[(63, 0)][0] = 255;
        mask[(0, 0)][0] = 40;
        let mut adjusted = RgbaImage::new(w, h);
        perturb_with_layout(
            &mut mask,
            &mut adjusted,
            &params,
            &mut rng,
            &cancel,
            StrokeLayout::new(Some(&cores), &|_| None),
        )
        .unwrap();
        assert_eq!(control.next_u64(), rng.next_u64());
        assert_eq!(adjusted[(63, 0)][3], 255);
        assert_eq!(adjusted[(0, 0)][3], 40);
        assert!((0..w).all(|x| original[(x, 3)] == adjusted[(x, 3)]));
        assert!(mask.as_raw().iter().all(|&v| v == 0));
    }

    #[test]
    fn faint_only_marks_survive_without_changing_the_seeded_core_draws() {
        let p = Parameters::default();
        let mut mask = GrayImage::new(50, 50);
        mask[(20, 10)][0] = 200;
        mask[(15, 10)][0] = 33;
        mask[(21, 11)][0] = 250; // diagonal solid neighbors are distinct cores
        mask[(5, 40)][0] = 101; // disconnected, entirely faint row
        let mut old_rng = ChaCha8Rng::seed_from_u64(42);
        let mut rng = old_rng.clone();
        super::super::legacy_perturb(
            &mut mask.clone(),
            &mut RgbaImage::new(50, 50),
            &p,
            &mut old_rng,
            &Cancellation::default(),
        )
        .unwrap();
        let mut canvas = RgbaImage::new(50, 50);
        perturb(
            &mut mask,
            &mut canvas,
            &p,
            &mut rng,
            &Cancellation::default(),
        )
        .unwrap();
        assert_eq!(rng.next_u64(), old_rng.next_u64());
        assert_eq!(canvas[(5, 40)][3], 101);
        assert!(mask.as_raw().iter().all(|&v| v == 0));
    }

    #[test]
    fn rotated_stroke_samples_subpixel_coverage_once_per_destination() {
        let stamp =
            GrayImage::from_raw(5, 3, vec![0, 0, 0, 0, 0, 0, 64, 240, 128, 0, 0, 0, 0, 0, 0])
                .unwrap();
        let mut canvas = RgbaImage::new(8, 8);
        let motion = Motion {
            dx: 0.5,
            dy: 0.,
            angle: std::f64::consts::FRAC_PI_2,
            fill: Rgba([0, 0, 0, 255]),
        };
        paint_stroke(
            &mut canvas,
            &stamp,
            (2, 3),
            (3., 3.),
            motion,
            &Cancellation::default(),
        )
        .unwrap();
        for (x, y, pixel) in canvas.enumerate_pixels() {
            let expected = match (x, y) {
                (3 | 4, 2) => 64,
                (3 | 4, 3) => 120,
                (3 | 4, 4) => 32,
                _ => 0,
            };
            assert_eq!(pixel[3], expected, "at {x}, {y}");
        }
    }
}
