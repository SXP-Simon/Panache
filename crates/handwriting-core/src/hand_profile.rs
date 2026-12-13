//! Descriptive statistics from a guided grid, a printed sheet or unlabelled notes.
//! Do not retain the sheet, reconstruct characters, or infer a writer's identity.
use crate::{Cancellation, Error, Limits, Result, imaging};
use image::RgbaImage;
use serde::Serialize;

mod analysis;
mod jobs;
mod notes;
mod paper;
pub use analysis::{Analysis, Candidate, Mode, Options};
pub use jobs::Jobs;

pub const LETTERS: [char; 6] = ['明', '月', '山', '河', '天', '地'];
pub const MAX_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_PIXELS: u64 = 16_000_000;
const ROWS: usize = 4;
const COLS: usize = LETTERS.len();

#[derive(Default, Clone, Copy)]
struct Cell {
    width: f32,
    height: f32,
    bottom: f32,
    center: [f32; 2],
    offset: [f32; 2],
    thickness: f32,
    coverage: f32,
    color: [f32; 3],
    tilt: f32,
    rise: f32,
}

#[derive(Serialize)]
pub struct Profile {
    pub samples: usize,
    pub rows: usize,
    pub rectified: bool,
    pub aspect: f32,
    pub ink_fraction: f32,
    pub stroke_px: f32,
    pub center_in_ink_box: [f32; 2],
    pub ink_rgb: [u8; 3],
    pub vertical_tilt_deg: f32,
    pub horizontal_rise_deg: f32,
    pub pitch_x_px: f32,
    pub pitch_y_px: f32,
    pub gap_px: f32,
    pub baseline_sigma_px: f32,
    pub size_sigma_px: f32,
    pub angle_sigma_rad: f32,
    pub median_height_px: f32,
    #[serde(skip)]
    cells: Vec<Cell>,
}

#[derive(Serialize)]
pub struct Fit {
    pub error: f32,
    pub pixels_per_em: f32,
    pub advance_em: f32,
}

fn median(iter: impl Iterator<Item = f32>) -> f32 {
    let mut v: Vec<_> = iter.collect();
    v.sort_by(f32::total_cmp);
    (v[v.len() / 2] + v[(v.len() - 1) / 2]) * 0.5
}

fn ink(pixel: &image::Rgba<u8>) -> bool {
    let [r, g, b, a] = pixel.0.map(u32::from);
    (1020 - r - 2 * g - b) * a > 4 * 85 * 255
}

fn invalid() -> Error {
    Error::new(
        "invalid_sample",
        "Expected four rows of 明月山河天地 on a plain light sheet, one centered character per cell",
    )
}

fn measure(image: &RgbaImage, x0: u32, y0: u32, w: u32, h: u32) -> Result<Cell> {
    let mut points = Vec::new();
    let (mut left, mut right, mut top, mut bottom) = (w, 0, h, 0);
    let mut runs = 0;
    let mut sum = [0f32; 2];
    let mut rgb = [0u64; 3];
    let mut all_rgb = [0u64; 3];
    let mut dark = 0;
    for y in 0..h {
        for x in 0..w {
            let at = |x, y| image.get_pixel(x + x0, y + y0);
            let p = at(x, y);
            if !ink(p) {
                continue;
            }
            if x == 0 || y == 0 || x + 1 == w || y + 1 == h {
                return Err(invalid());
            }
            points.push((x as f32, y as f32));
            left = left.min(x);
            right = right.max(x);
            top = top.min(y);
            bottom = bottom.max(y);
            sum[0] += x as f32;
            sum[1] += y as f32;
            runs += u32::from(!ink(at(x - 1, y))) + u32::from(!ink(at(x, y - 1)));
            // Use darker interior pixels for color to reduce edge antialiasing bias.
            let interior =
                ink(at(x - 1, y)) && ink(at(x + 1, y)) && ink(at(x, y - 1)) && ink(at(x, y + 1));
            for (i, c) in rgb.iter_mut().enumerate() {
                let value = 255 - (255 - u64::from(p[i])) * u64::from(p[3]) / 255;
                all_rgb[i] += value;
                if interior {
                    *c += value;
                }
            }
            dark += usize::from(interior);
        }
    }
    let n = points.len() as f32;
    if n < (w * h) as f32 * 0.008 || n > (w * h) as f32 * 0.55 {
        return Err(invalid());
    }
    if dark == 0 {
        rgb = all_rgb;
        dark = points.len();
    }
    let width = (right - left + 1) as f32;
    let height = (bottom - top + 1) as f32;
    if width < w as f32 * 0.12 || height < h as f32 * 0.18 {
        return Err(invalid());
    }
    // Peak projection energy measures the direction of long, straight strokes.
    let slope = |vertical: bool| {
        let pad = h.max(w) as usize;
        let mut bins = vec![0u32; 3 * pad + 1];
        let mut best = (0u64, 0f32);
        for degree in -12..=12 {
            let angle = (degree as f32).to_radians();
            let shear = angle.tan();
            bins.fill(0);
            let mut score = 0;
            for &(x, y) in &points {
                let i = (pad as f32
                    + if vertical {
                        x + y * shear
                    } else {
                        y + x * shear
                    })
                .round() as usize;
                score += 2 * u64::from(bins[i]) + 1;
                bins[i] += 1;
            }
            if score > best.0 {
                best = (score, angle);
            }
        }
        best.1
    };
    let offset = [
        (sum[0] / n - left as f32 + 0.5) / width,
        (sum[1] / n - top as f32 + 0.5) / height,
    ];
    Ok(Cell {
        width,
        height,
        center: [
            x0 as f32 + (left + right) as f32 / 2.,
            y0 as f32 + (top + bottom) as f32 / 2.,
        ],
        offset,
        bottom: (y0 + bottom) as f32,
        coverage: n / (width * height),
        thickness: n / runs as f32,
        color: rgb.map(|v| v as f32 / dark as f32),
        tilt: slope(true),
        rise: slope(false),
    })
}

impl Profile {
    pub fn read(bytes: &[u8], cancel: &Cancellation) -> Result<Self> {
        Self::read_mode(bytes, Mode::Sheet, &Limits::default(), cancel)
    }

    pub fn read_mode(
        bytes: &[u8],
        mode: Mode,
        limits: &Limits,
        cancel: &Cancellation,
    ) -> Result<Self> {
        cancel.check()?;
        if bytes.len() > MAX_BYTES.min(limits.max_file_bytes) {
            return Err(Error::new("upload_limit", "笔迹图片过大"));
        }
        if !matches!(
            image::guess_format(bytes),
            Ok(image::ImageFormat::Png | image::ImageFormat::Jpeg)
        ) {
            return Err(Error::new("invalid_image", "请选择 PNG 或 JPEG 图片"));
        }
        let image = imaging::decode(
            bytes,
            &Limits {
                max_file_bytes: MAX_BYTES,
                max_pixels: MAX_PIXELS.min(limits.max_pixels),
                ..Limits::default()
            },
        )?;
        cancel.check()?;
        if image.width().min(image.height()) < 96 || image.width().max(image.height()) > 16384 {
            return Err(invalid());
        }
        let image = if image.width().max(image.height()) > 2304 {
            image.thumbnail(2304, 2304)
        } else {
            image
        };
        let mut image = image.into_rgba8();
        let mut rectified = false;
        if mode != Mode::Guided {
            paper::normalize(&mut image, cancel)?;
            if mode == Mode::Notes {
                return notes::read(image, cancel);
            }
            if let Some(warped) = paper::rectify(&image, cancel)? {
                image = warped;
                rectified = true;
            }
            paper::remove_grid(&mut image, rectified);
        }
        let w = image.width() / COLS as u32;
        let h = image.height() / ROWS as u32;
        if !(48..=384).contains(&w)
            || !(48..=384).contains(&h)
            || !(0.65..=1.65).contains(&(h as f32 / w as f32))
        {
            return Err(invalid());
        }
        let mut cells = Vec::new();
        for row in 0..ROWS {
            for col in 0..COLS {
                cancel.check()?;
                cells.push(measure(&image, col as u32 * w, row as u32 * h, w, h)?);
            }
        }
        let step = |stride: usize, axis: usize| {
            median(
                cells
                    .iter()
                    .zip(cells.iter().skip(stride))
                    .filter_map(|(a, b)| {
                        let d = b.center[axis] - a.center[axis];
                        (d > 0.).then_some(d)
                    }),
            )
        };
        let pitch_x_px = step(1, 0);
        let pitch_y_px = step(COLS, 1);
        // Remove the inter-row pitch and each character's own proportions first.
        let sigma = |f: fn(&Cell) -> f32, drift: f32| {
            let mut sum = 0.;
            for col in 0..COLS {
                let values = std::array::from_fn::<_, ROWS, _>(|r| {
                    f(&cells[r * COLS + col]) - r as f32 * drift
                });
                let mean = values.iter().sum::<f32>() / ROWS as f32;
                sum += values.iter().map(|v| (v - mean).powi(2)).sum::<f32>();
            }
            (sum / (COLS * (ROWS - 1)) as f32).sqrt()
        };
        let gap = median(cells.chunks_exact(COLS).flat_map(|row| {
            row.windows(2)
                .map(|p| p[1].center[0] - p[0].center[0] - (p[0].width + p[1].width) / 2.)
        }));
        let variation = [
            sigma(|c| c.bottom, pitch_y_px),
            sigma(|c| c.height, 0.),
            sigma(|c| c.tilt, 0.),
        ];
        Ok(Self::summarize(
            &cells,
            ROWS,
            rectified,
            [pitch_x_px, pitch_y_px],
            gap,
            variation,
            true,
        ))
    }

    fn summarize(
        cells: &[Cell],
        rows: usize,
        rectified: bool,
        pitch: [f32; 2],
        gap: f32,
        variation: [f32; 3],
        labelled: bool,
    ) -> Self {
        let med = |f: fn(&Cell) -> f32| median(cells.iter().map(f));
        Self {
            samples: cells.len(),
            rows,
            rectified,
            aspect: med(|c| c.width / c.height),
            ink_fraction: med(|c| c.coverage),
            stroke_px: med(|c| c.thickness),
            center_in_ink_box: std::array::from_fn(|i| median(cells.iter().map(|c| c.offset[i]))),
            ink_rgb: std::array::from_fn(|i| {
                median(cells.iter().map(|c| c.color[i])).round() as u8
            }),
            vertical_tilt_deg: med(|c| c.tilt).to_degrees(),
            horizontal_rise_deg: med(|c| c.rise).to_degrees(),
            pitch_x_px: pitch[0],
            pitch_y_px: pitch[1],
            gap_px: gap,
            baseline_sigma_px: variation[0],
            size_sigma_px: variation[1],
            angle_sigma_rad: variation[2],
            median_height_px: med(|c| c.height),
            cells: if labelled { cells.to_vec() } else { Vec::new() },
        }
    }

    /// Fit one scale across all six letters, using bounding boxes only.
    pub fn compare_font(&self, bytes: &[u8]) -> Option<Fit> {
        let font = ttf_parser::Face::parse(bytes, 0).ok()?;
        let em = f32::from(font.units_per_em());
        let mut ratios = Vec::new();
        let mut advances = Vec::new();
        for (col, ch) in LETTERS.iter().enumerate() {
            let id = font.glyph_index(*ch)?;
            let bounds = font.glyph_bounding_box(id)?;
            let w = f32::from(bounds.x_max) - f32::from(bounds.x_min);
            let h = f32::from(bounds.y_max) - f32::from(bounds.y_min);
            if w <= 0. || h <= 0. {
                return None;
            }
            advances.push(f32::from(font.glyph_hor_advance(id)?) / em);
            if self.cells.is_empty() {
                // Notes have no assigned characters. Compare aggregate proportions only.
                ratios.extend([
                    self.median_height_px * self.aspect * em / w,
                    self.median_height_px * em / h,
                ]);
            } else {
                for cell in self.cells.iter().skip(col).step_by(COLS) {
                    ratios.extend([cell.width * em / w, cell.height * em / h]);
                }
            }
        }
        let scale = median(ratios.iter().copied());
        let error =
            ratios.iter().map(|r| (r / scale - 1.).abs()).sum::<f32>() / ratios.len() as f32;
        Some(Fit {
            error,
            pixels_per_em: scale,
            advance_em: median(advances.into_iter()),
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageFormat, Rgba};
    use std::io::Cursor;

    fn encode(image: &RgbaImage) -> Vec<u8> {
        let mut data = Cursor::new(Vec::new());
        image.write_to(&mut data, ImageFormat::Png).unwrap();
        data.into_inner()
    }

    #[test]
    fn cell_proportions_dont_inflate_repetition_variance() {
        let mut image = RgbaImage::from_pixel(360, 240, Rgba([245, 250, 255, 255]));
        for row in 0..4 {
            for col in 0..6 {
                let w = 20 + col * 2;
                for y in 0..36 {
                    for x in 0..w {
                        if x < 4 || x >= w - 4 || !(4..32).contains(&y) {
                            image.put_pixel(
                                col * 60 + (60 - w) / 2 + x,
                                row * 60 + 12 + y,
                                Rgba([43, 56, 75, 255]),
                            );
                        }
                    }
                }
            }
        }
        let cancel = Cancellation::default();
        let p = Profile::read(&encode(&image), &cancel).unwrap();
        assert_eq!(p.ink_rgb, [43, 56, 75]);
        assert_eq!((p.pitch_x_px, p.pitch_y_px), (60., 60.));
        assert_eq!((p.size_sigma_px, p.baseline_sigma_px), (0., 0.));
        assert!(p.compare_font(b"invalid").is_none());
        image.put_pixel(60, 20, Rgba([0, 0, 0, 255]));
        assert!(Profile::read(&encode(&image), &cancel).is_err());
        cancel.cancel();
        assert!(Profile::read(&encode(&image), &cancel).is_err());
    }
    #[test]
    fn reject_blank_or_transparent_cells() {
        for color in [[255; 4], [0; 4], [0, 0, 0, 255]] {
            let image = RgbaImage::from_pixel(360, 240, Rgba(color));
            assert!(Profile::read(&encode(&image), &Cancellation::default()).is_err());
        }
    }
}
