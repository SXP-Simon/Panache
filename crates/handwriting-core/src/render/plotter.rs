//! Carry only the strokes the renderer actually knows through page placement.
//! Keep an independent mask for text and fills. Erasing paths from a finished
//! image would also erase text at a crossing or leave a second, parallel line.
use super::glyph::{Dot, NativeInk};
use crate::{
    Error, Parameters, Result,
    fine_edit::{Adjustment, Tile},
    ink_effects,
};
use image::GrayImage;

// ink_effects::shape retains 30 % of the original even after a full
// pixel of thinning, and interpolates the first pixel in tenths.
fn retained(value: u8, thickness: f64) -> u8 {
    let tenths = (-thickness * 10.).round().clamp(0., 10.) as u16;
    let sample = u16::from(value);
    let eroded = (sample * (10 - tenths) + 5) / 10;
    ((eroded * 7 + sample * 3 + 5) / 10) as u8
}

// Even an unthinned pen can be translucent next to an untinted illustration.
// Direct painting uses fill alpha; only the layered pipeline applies opacity.
fn trace_peak(p: &Parameters) -> u8 {
    if p.ink_layers || p.fine_edit {
        ink_effects::layer_alpha(retained(255, p.ink_thickness), p)
    } else {
        p.fill[3]
    }
}

// Estimate a thin stem's surviving coverage, in rendering order. Only
// layout units placed on this page contribute a script offset.
fn script_peak(p: &Parameters, offset: i8) -> u8 {
    if offset >= 0 {
        return 255;
    }
    let glyph = retained(255, f64::from(offset) / 10.);
    if p.ink_layers || p.fine_edit {
        ink_effects::layer_alpha(retained(glyph, p.ink_thickness), p)
    } else {
        ((u16::from(glyph) * u16::from(p.fill[3]) + 127) / 255) as u8
    }
}

// Keep the usual cutoff around dark illustration edges. A lighter pen
// only lowers the candidate cutoff for the connected-component recovery.
// With whole-page erosion even one stroke can mix thin and dense areas.
pub(crate) fn trace_peaks(p: &Parameters, offset: i8) -> (u8, u8) {
    let pen = trace_peak(p);
    let script = script_peak(p, offset);
    if (p.ink_layers || p.fine_edit) && p.ink_thickness < 0. {
        (pen, script)
    } else if pen == 0 {
        (255, 255)
    } else {
        (255, script.min(pen))
    }
}

// Local fading can place an entire character below a dark neighbour's
// cutoff. Lift only its sampled non-zero pixels up to the tracing threshold.
// A ramp keeps its relative fade and erased areas always remain blank.
pub(crate) fn lift(
    base_alpha: u32,
    base_thickness: f64,
    thickness: f64,
    opacity: u32,
) -> Option<impl Fn(u8) -> u8> {
    let base = retained(255, base_thickness);
    let local = retained(255, thickness).min(base);
    // Use the tile's real alpha. An untinted illustration is independent of
    // the writing pen, even when the user makes the pen fully transparent.
    let cap = ink_effects::scaled_alpha(base, base_alpha).div_ceil(3);
    let gain = u32::from(base) * 100;
    let weight = u32::from(local) * opacity;
    (weight > 0 && weight < gain).then_some(move |alpha| {
        if alpha < cap {
            ((u32::from(alpha) * gain + weight / 2) / weight).min(u32::from(cap)) as u8
        } else {
            alpha
        }
    })
}

pub(crate) fn enabled(p: &Parameters) -> bool {
    p.fill[3] != 0
        && (!(p.ink_layers || p.fine_edit)
            || (ink_effects::layer_alpha(255, p) > 0
                && (p.ink_thickness >= 0. || (p.ink_softness == 0. && trace_peak(p) > 0))))
}

/// The regular page paints residual ink immediately. Fine editing must first
/// retain a *full* tile for bounding, line clearance and saved adjustments.
pub(super) enum Capture<'a> {
    Page(&'a mut NativeInk, &'a Parameters),
    Tile(&'a mut NativeInk, &'a mut Option<GrayImage>),
}

impl Capture<'_> {
    pub(super) fn transform(
        &mut self,
        map: impl Fn((f32, f32)) -> (f32, f32),
        bounds: [f32; 4],
    ) -> bool {
        let ink = match self {
            Self::Page(n, _) | Self::Tile(n, _) => n,
        };
        let [l, t, r, b] = bounds;
        ink.map(map);
        let lines_inside = ink
            .paths
            .iter()
            .flatten()
            .all(|&(x, y)| (l..=r).contains(&x) && (t..=b).contains(&y));
        // Check the complete rotated ellipse, not only its two basis points.
        // The fill reaches half a pixel beyond the outermost scanline centre.
        let dots_inside = ink.dots.iter().all(|&[(x, y), u, v]| {
            let dx = (u.0 - x).hypot(v.0 - x);
            let dy = (u.1 - y).hypot(v.1 - y);
            x - dx >= l - 0.5 && x + dx <= r + 0.5 && y - dy >= t - 0.5 && y + dy <= b + 0.5
        });
        if !lines_inside || !dots_inside {
            // On clipping use the whole original raster. Dropping just the
            // missing points would connect disjoint lines or close a gap.
            ink.clear();
            return false;
        }
        !ink.is_empty()
    }

    // A line can be drawn with zero concentration even when the global
    // alpha is positive. Use the actual peak of the transformed full mask.
    pub(super) fn finish(self, shade: u8, peak: u8) {
        if let Self::Page(n, p) = self {
            let alpha = if p.ink_layers {
                let sample = ink_effects::concentration(shade, peak);
                ink_effects::layer_alpha(retained(sample, p.ink_thickness), p)
            } else {
                ((u16::from(p.fill[3]) * u16::from(peak) + 127) / 255) as u8
            };
            if alpha == 0 {
                n.clear();
            }
        }
    }

    pub(super) fn sample(
        &mut self,
        x: u32,
        y: u32,
        full: u8,
        shade: u8,
        at: impl FnOnce(&GrayImage) -> u8,
    ) -> u8 {
        match self {
            Self::Page(n, _) => n.residual.as_ref().map_or(0, at),
            Self::Tile(n, target) => {
                if let (Some(mask), Some(output)) = (n.residual.as_ref(), target.as_mut()) {
                    output[(x, y)][0] = ink_effects::concentration(shade, at(mask));
                }
                full
            }
        }
    }
}

#[derive(Default)]
pub(crate) struct Lines {
    pub(crate) thinnest_script: i8,
    pub(crate) strokes: Vec<Vec<(f32, f32)>>,
    pub(crate) dots: Vec<Dot>,
    points: usize,
}

impl Lines {
    pub(super) fn append(&mut self, ink: NativeInk) -> Result<()> {
        self.points += ink.points();
        if self.points > 1_000_000 || self.strokes.len() + self.dots.len() + ink.len() > 25_000 {
            return Err(Error::new(
                "writerstudio_limit",
                "原生笔路过多，请改用中心线模式",
            ));
        }
        self.strokes.extend(ink.paths);
        self.dots.extend(ink.dots);
        Ok(())
    }

    // Apply in the same order as fine_edit::paint. Keep a warped, partially
    // erased or clipped tile on its normal raster path instead of guessing.
    pub(super) fn split_tile(
        &mut self,
        tile: &mut Tile,
        edit: Option<&Adjustment>,
        size: (u32, u32),
        p: &Parameters,
    ) -> Result<bool> {
        let Some(mut ink) = tile.native.take() else {
            return Ok(false);
        };
        let thickness = p.ink_thickness + edit.map_or(0., |e| f64::from(e.thickness) / 10.);
        let opacity = edit.map_or(100, |e| u16::from(e.opacity));
        let soft = p.ink_softness + edit.map_or(0., |e| f64::from(e.softness) / 10.);
        if ink.is_empty()
            || (soft > 0. && (thickness < 0. || opacity < 100))
            || edit.is_some_and(|e| e.warp.is_some() || e.hides_ink() || e.opacity_ramp.is_some())
            || !tile.mask.as_raw().iter().any(|&a| {
                // Match both integer alpha multipliers in fine_edit::paint.
                let sample = if thickness < 0. {
                    retained(a, thickness)
                } else {
                    a
                };
                u16::from(ink_effects::layer_alpha(sample, p)) * opacity >= 50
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
        if !Capture::Page(&mut ink, p)
            .transform(map, [0., 0., size.0 as f32 - 1., size.1 as f32 - 1.])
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_pages_that_use_thinned_glyphs_get_the_hint() {
        let r = crate::RenderRequest {
            text: "9\n---\nA\n---\n9".into(),
            fonts: crate::FontBook::new(
                include_bytes!("../../assets/latin/Handlee-Regular.ttf"),
                &[],
            )
            .unwrap(),
            params: Parameters {
                width: Some(740),
                height: Some(1050),
                digit_thickness: -2.,
                font_size_sigma: 0.,
                strikethrough_probability: 0.,
                preview: false,
                ..Default::default()
            },
            limits: crate::Limits::default(),
            background: None,
            extra_backgrounds: vec![],
        };
        for start in [0, 1] {
            let mut hints = Vec::new();
            crate::render::render_with_paths(
                &r,
                &crate::Cancellation::default(),
                start..3,
                None,
                true,
                Some(crate::writerstudio::Mode::Centerline),
                |_, _, lines| {
                    hints.push(lines.thinnest_script);
                    Ok(())
                },
            )
            .unwrap();
            assert_eq!(hints, [-20, 0, -20][start..]);
        }
    }

    #[test]
    fn a_thinned_isolated_pixel_keeps_exactly_the_predicted_coverage() {
        let cancel = crate::Cancellation::default();
        let mut mask = GrayImage::new(5, 5);
        for sample in [0, 1, 2, 12, 51, 87, 128, 211, 255] {
            mask[(2, 2)][0] = sample;
            for tenths in -20..=0 {
                let amount = f64::from(tenths) / 10.;
                let rendered = ink_effects::shape(mask.clone(), amount, 0., &cancel).unwrap();
                assert_eq!(rendered[(2, 2)][0], retained(sample, amount));
            }
        }
    }
}
