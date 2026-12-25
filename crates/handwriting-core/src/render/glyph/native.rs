//! Optional plotter data carried beside the original raster. Each point is in
//! mask-local pixel-centre coordinates. Only residual ink needs skeletonization.
use super::{Glyph, paste_mask, stroke};
use image::GrayImage;

#[derive(Clone, Default)]
pub(crate) struct NativeInk {
    pub paths: Vec<Vec<(f32, f32)>>,
    pub residual: Option<GrayImage>,
}

impl NativeInk {
    pub(in crate::render) fn memory(&self) -> usize {
        self.paths.len() * size_of::<Vec<(f32, f32)>>()
            + self
                .paths
                .iter()
                .map(|p| p.len() * size_of::<(f32, f32)>())
                .sum::<usize>()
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
        for (x, y) in self.paths.iter_mut().flatten() {
            *x = (*x + 0.5) * sx - 0.5;
            *y = (*y + 0.5) * sy - 0.5;
        }
        if let Some(mask) = &mut self.residual {
            *mask = stroke::resize_coverage(mask, width, height);
        }
    }

    pub(super) fn translate(&mut self, dx: f32, dy: f32) {
        for (x, y) in self.paths.iter_mut().flatten() {
            *x += dx;
            *y += dy;
        }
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
        let len = self.ink.as_ref()?.paths.len();
        if len + paths > 10_000 || self.points + points > 200_000 {
            self.ink = None;
            return None;
        }
        self.points += points;
        self.ink.as_deref_mut()
    }

    pub(super) fn line(&mut self, points: impl ExactSizeIterator<Item = (f32, f32)>) {
        if points.len() < 2 {
            return;
        }
        let Some(ink) = self.reserve(1, points.len()) else {
            return;
        };
        let mut line: Vec<_> = points.collect();
        line.dedup();
        if line.len() < 2 || line.iter().any(|(x, y)| !x.is_finite() || !y.is_finite()) {
            self.ink = None;
            return;
        }
        ink.paths.push(line);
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
            let Some(ink) = self.reserve(layer.paths.len(), layer.paths.iter().map(Vec::len).sum())
            else {
                return;
            };
            layer.translate(x as f32, y as f32);
            ink.paths.extend(layer.paths);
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
        self.ink.filter(|ink| !ink.paths.is_empty())
    }
}

#[cfg(test)]
mod tests;
