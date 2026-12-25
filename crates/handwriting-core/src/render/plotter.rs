//! Carry only the strokes the renderer actually knows through page placement.
//! Keep an independent mask for text and fills. Erasing paths from a finished
//! image would also erase text at a crossing or leave a second, parallel line.
use super::glyph::NativeInk;
use crate::{
    Error, Parameters, Result,
    fine_edit::{Adjustment, Tile},
};
use image::GrayImage;

pub(crate) fn enabled(p: &Parameters) -> bool {
    p.fill[3] != 0
        && (!(p.ink_layers || p.fine_edit) || (p.ink_opacity > 0 && p.ink_thickness >= 0.))
}

/// The regular page paints residual ink immediately. Fine editing must first
/// retain a *full* tile for bounding, line clearance and saved adjustments.
pub(super) enum Capture<'a> {
    Page(&'a mut NativeInk),
    Tile(&'a mut NativeInk, &'a mut Option<GrayImage>),
}

impl Capture<'_> {
    pub(super) fn transform(
        &mut self,
        map: impl Fn((f32, f32)) -> (f32, f32),
        bounds: [f32; 4],
    ) -> bool {
        let ink = match self {
            Self::Page(n) | Self::Tile(n, _) => n,
        };
        let [l, t, r, b] = bounds;
        for point in ink.paths.iter_mut().flatten() {
            *point = map(*point);
            if !(l..=r).contains(&point.0) || !(t..=b).contains(&point.1) {
                // Use all of the original raster on clipping. Dropping only
                // the out-of-bounds points would bridge two disjoint segments.
                ink.paths.clear();
                return false;
            }
        }
        !ink.paths.is_empty()
    }

    pub(super) fn sample(
        &mut self,
        x: u32,
        y: u32,
        full: u8,
        at: impl FnOnce(&GrayImage) -> u8,
    ) -> u8 {
        match self {
            Self::Page(n) => n.residual.as_ref().map_or(0, at),
            Self::Tile(n, target) => {
                if let (Some(mask), Some(output)) = (n.residual.as_ref(), target.as_mut()) {
                    output[(x, y)][0] = at(mask);
                }
                full
            }
        }
    }
}

#[derive(Default)]
pub(crate) struct Lines {
    pub(crate) strokes: Vec<Vec<(f32, f32)>>,
    points: usize,
}

impl Lines {
    pub(super) fn append(&mut self, ink: NativeInk) -> Result<()> {
        self.points += ink.paths.iter().map(Vec::len).sum::<usize>();
        if self.points > 1_000_000 || self.strokes.len() + ink.paths.len() > 25_000 {
            return Err(Error::new(
                "writerstudio_limit",
                "原生笔路过多，请改用中心线模式",
            ));
        }
        self.strokes.extend(ink.paths);
        Ok(())
    }

    // Apply in the same order as fine_edit::paint. Keep a warped, partially
    // erased or clipped tile on its normal raster path instead of guessing.
    pub(super) fn split_tile(
        &mut self,
        tile: &mut Tile,
        edit: Option<&Adjustment>,
        size: (u32, u32),
    ) -> Result<bool> {
        let Some(mut ink) = tile.native.take() else {
            return Ok(false);
        };
        if ink.paths.is_empty()
            || edit.is_some_and(|e| {
                e.warp.is_some()
                    || e.hides_ink()
                    || e.opacity != 100
                    || e.opacity_ramp.is_some()
                    || e.thickness < 0
            })
        {
            return Ok(false);
        }
        let (w, h) = tile.mask.dimensions();
        let (cx, cy) = ((w - 1) as f64 * 0.5, (h - 1) as f64 * 0.5);
        let x = f64::from(tile.x + edit.map_or(0, |e| e.dx));
        let y = f64::from(tile.y + edit.map_or(0, |e| e.dy));
        let scale = edit.map_or(1., |e| f64::from(e.scale) / 100.);
        let (sin, cos) = edit
            .map_or(0., |e| f64::from(e.angle).to_radians())
            .sin_cos();
        let map = |(u, v): (f32, f32)| {
            let (dx, dy) = (f64::from(u) - cx, f64::from(v) - cy);
            (
                (x + cx + scale * (cos * dx - sin * dy)) as f32,
                (y + cy + scale * (sin * dx + cos * dy)) as f32,
            )
        };
        if !Capture::Page(&mut ink).transform(map, [0., 0., size.0 as f32 - 1., size.1 as f32 - 1.])
        {
            return Ok(false);
        }
        let residual = ink.residual.take();
        self.append(*ink)?;
        if let Some(mask) = residual {
            tile.mask = mask;
            Ok(false)
        } else {
            Ok(true)
        }
    }
}
