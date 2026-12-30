//! Optional plotter data carried beside the original raster. Each point is in
//! mask-local pixel-centre coordinates. Only residual ink needs skeletonization.
use super::{Glyph, paste_mask, stroke};
use image::GrayImage;

/// Centre and two points on the rim. The basis follows the same affine
/// placement as the wires, including non-uniform resizing and rotation.
pub(crate) type Dot = [(f32, f32); 3];

#[derive(Clone, Default)]
pub(crate) struct NativeInk {
    pub paths: Vec<Vec<(f32, f32)>>,
    pub dots: Vec<Dot>,
    pub residual: Option<GrayImage>,
}

impl NativeInk {
    pub(in crate::render) fn len(&self) -> usize {
        self.paths.len() + self.dots.len()
    }

    pub(in crate::render) fn is_empty(&self) -> bool {
        self.paths.is_empty() && self.dots.is_empty()
    }

    pub(in crate::render) fn points(&self) -> usize {
        self.paths.iter().map(Vec::len).sum::<usize>() + self.dots.len() * 3
    }

    pub(in crate::render) fn clear(&mut self) {
        self.paths.clear();
        self.dots.clear();
    }

    pub(in crate::render) fn map(&mut self, f: impl Fn((f32, f32)) -> (f32, f32)) {
        for p in self
            .paths
            .iter_mut()
            .flatten()
            .chain(self.dots.iter_mut().flatten())
        {
            *p = f(*p);
        }
    }

    pub(in crate::render) fn memory(&self) -> usize {
        self.paths.len() * size_of::<Vec<(f32, f32)>>()
            + self.points() * size_of::<(f32, f32)>()
            + self.residual.as_ref().map_or(0, |mask| mask.len())
    }

    pub(super) fn crop(&mut self, left: u32, top: u32, width: u32, height: u32) {
        self.translate(-(left as f32), -(top as f32));
        if let Some(mask) = &mut self.residual
            && mask.dimensions() != (width, height)
        {
            *mask = image::imageops::crop_imm(mask, left, top, width, height).to_image();
        }
    }

    pub(super) fn resize(&mut self, (w, h): (u32, u32), width: u32, height: u32) {
        let (sx, sy) = (width as f32 / w as f32, height as f32 / h as f32);
        self.map(|(x, y)| ((x + 0.5) * sx - 0.5, (y + 0.5) * sy - 0.5));
        if let Some(mask) = &mut self.residual {
            *mask = stroke::resize_coverage(mask, width, height);
        }
    }

    pub(in crate::render) fn translate(&mut self, dx: f32, dy: f32) {
        self.map(|(x, y)| (x + dx, y + dy));
    }
}

/// Build a disjoint pair of representations without ever altering the mask
/// used for layout. When a source is too large or incomplete, discard the
/// entire recording so the parent will trace the original glyph instead.
pub(super) struct Recorder {
    ink: Option<Box<NativeInk>>,
    points: usize,
}

impl Recorder {
    pub(super) fn new(enabled: bool) -> Self {
        Self {
            ink: enabled.then(Box::default),
            points: 0,
        }
    }

    fn reserve(&mut self, paths: usize, points: usize) -> Option<&mut NativeInk> {
        let len = self.ink.as_ref()?.len();
        if len + paths > 10_000 || self.points + points > 200_000 {
            self.ink = None;
            return None;
        }
        self.points += points;
        self.ink.as_deref_mut()
    }

    pub(super) fn line(&mut self, mut points: impl ExactSizeIterator<Item = (f32, f32)>) {
        let invalid = |(x, y): (f32, f32)| !x.is_finite() || !y.is_finite();
        if points.len() < 2 {
            if points.any(invalid) {
                self.ink = None;
            }
            return;
        }
        let Some(ink) = self.reserve(1, points.len()) else {
            return;
        };
        let mut line: Vec<_> = points.collect();
        line.dedup();
        if line.iter().copied().any(invalid) {
            self.ink = None;
            return;
        }
        // A repeated finite point may still be a round pen impression.
        // Defer that decision to the actual mask, in the same pixel frame.
        ink.paths.push(line);
    }

    pub(super) fn dot(&mut self, x: f32, y: f32, radius: f32) {
        if let Some(ink) = self.reserve(1, 3) {
            ink.dots.push([(x, y), (x + radius, y), (x, y + radius)]);
        }
    }

    pub(super) fn raster(&mut self, (w, h): (u32, u32)) -> Option<&mut GrayImage> {
        Some(
            self.ink
                .as_mut()?
                .residual
                .get_or_insert_with(|| GrayImage::new(w, h)),
        )
    }

    pub(super) fn child(&mut self, size: (u32, u32), mut child: Glyph, x: i32, y: i32) {
        if !child.ink || self.ink.is_none() {
            return;
        }
        let residual = if let Some(mut layer) = child.native.take() {
            let Some(ink) = self.reserve(layer.len(), layer.points()) else {
                return;
            };
            layer.translate(x as f32, y as f32);
            ink.paths.extend(layer.paths);
            ink.dots.extend(layer.dots);
            layer.residual
        } else {
            Some(child.mask)
        };
        if let Some(src) = residual
            && let Some(mask) = self.raster(size)
        {
            paste_mask(mask, &src, x, y);
        }
    }

    pub(super) fn finish(self) -> Option<Box<NativeInk>> {
        // With no brush mask, a stationary path may still be real ink.
        // For example, a small open terminal can collapse to one pixel.
        // Keep the complete raster instead of silently losing that terminal.
        self.ink
            .filter(|ink| !ink.is_empty() && ink.paths.iter().all(|line| line.len() >= 2))
    }

    pub(super) fn finish_with_mask(self, mask: &GrayImage) -> Option<Box<NativeInk>> {
        self.finish_at(mask, |x, y| (x.round() as i32, y.round() as i32))
    }

    pub(super) fn finish_at(
        self,
        mask: &GrayImage,
        pixel_at: impl Fn(f32, f32) -> (i32, i32),
    ) -> Option<Box<NativeInk>> {
        let mut ink = self.ink?;
        // If only taps remain, the caller uses the original raster anyway.
        if ink.dots.is_empty() && !ink.paths.iter().any(|line| line.len() >= 2) {
            return None;
        }
        ink.paths.retain(|line| {
            let &[(x, y)] = line.as_slice() else {
                return true;
            };
            let (x, y) = pixel_at(x, y);
            let (x, y) = (x as u32, y as u32);
            if let Some(&pixel) = mask.get_pixel_checked(x, y)
                && pixel[0] != 0
            {
                let residual = ink
                    .residual
                    .get_or_insert_with(|| GrayImage::new(mask.width(), mask.height()));
                residual[(x, y)] = pixel;
            }
            false
        });
        Some(ink)
    }
}

#[cfg(test)]
mod tests;
