//! Projection-based estimates on unlabelled notes. Groups are not recognized characters.
use super::{Cell, Profile, ink, measure, median};
use crate::{Cancellation, Error, Result};
use image::{Rgba, RgbaImage};

fn insufficient() -> Error {
    Error::new(
        "invalid_sample",
        "Use at least two clear lines and six separated ink groups on light paper",
    )
}

/// Find the common row direction with a fixed-size subsample of the ink.
fn deskew(image: RgbaImage, cancel: &Cancellation) -> Result<(RgbaImage, bool)> {
    let (w, h) = image.dimensions();
    let count = image.pixels().filter(|p| ink(p)).count();
    if count < 80 || count * 2 > (w * h) as usize {
        return Err(insufficient());
    }
    let points: Vec<_> = image
        .enumerate_pixels()
        .filter(|(_, _, p)| ink(p))
        .step_by(count.div_ceil(60000))
        .map(|(x, y, _)| (x as f32, y as f32))
        .collect();
    let mut best = (0u64, 0f32);
    let mut rows = vec![0u32; (h + 2 * w) as usize];
    for half_degree in -24..=24 {
        cancel.check()?;
        let shear = (half_degree as f32 * 0.5).to_radians().tan();
        rows.fill(0);
        let mut score = 0u64;
        for &(x, y) in &points {
            let bin = &mut rows[(w as f32 + y + x * shear).round() as usize];
            score += u64::from(*bin) * 2 + 1;
            *bin += 1;
        }
        if score > best.0 {
            best = (score, shear);
        }
    }
    let shear = best.1;
    if shear == 0. {
        return Ok((image, false));
    }
    let extra = (w as f32 * shear.abs()).ceil() as u32;
    let mut result = RgbaImage::from_pixel(w, h + extra, Rgba([255; 4]));
    for x in 0..w {
        if x % 32 == 0 {
            cancel.check()?;
        }
        let dx = if shear < 0. { w - 1 - x } else { x };
        let shift = (dx as f32 * shear.abs()).round() as u32;
        for y in 0..h {
            result[(x, y + shift)] = image[(x, y)];
        }
    }
    Ok((result, true))
}

fn bands(counts: &[u32], threshold: u32, join: u32) -> Vec<(u32, u32)> {
    let mut groups: Vec<(u32, u32)> = Vec::new();
    for (index, &count) in counts.iter().enumerate() {
        if count < threshold {
            continue;
        }
        let i = index as u32;
        if let Some((_, end)) = groups.last_mut()
            && i - *end <= join
        {
            *end = i + 1;
        } else {
            groups.push((i, i + 1));
        }
    }
    groups
}

pub(super) fn read(image: RgbaImage, cancel: &Cancellation) -> Result<Profile> {
    let (mut image, rectified) = deskew(image, cancel)?;
    let (w, h) = image.dimensions();
    let mut counts = vec![0; h as usize];
    for y in 0..h {
        if y % 32 == 0 {
            cancel.check()?;
        }
        let n = (0..w).filter(|&x| ink(&image[(x, y)])).count() as u32;
        if n > 2 * w / 3 {
            // A continuous ruling should not join its neighbours into one group.
            for x in 0..w {
                image[(x, y)] = Rgba([255; 4]);
            }
        } else {
            counts[y as usize] = n;
        }
    }
    let mut cells = Vec::new();
    let mut baselines = Vec::new();
    let mut pitches = Vec::new();
    let mut gaps = Vec::new();
    let mut deviations = Vec::new();
    for (top, bottom) in bands(&counts, (w / 250).max(2), (h / 350).clamp(2, 5)) {
        cancel.check()?;
        let height = bottom - top;
        if !(10..=384).contains(&height) {
            continue;
        }
        let mut columns = vec![0; w as usize];
        for x in 0..w {
            columns[x as usize] = (top..bottom).filter(|&y| ink(&image[(x, y)])).count() as u32;
        }
        let mut row = Vec::new();
        for (left, right) in bands(&columns, 1, (height / 11).max(1)) {
            let width = right - left;
            if width * 4 < height || width > height * 2 || left == 0 || right == w {
                continue;
            }
            let mut region = RgbaImage::from_pixel(width + 2, height + 2, Rgba([255; 4]));
            for y in top..bottom {
                for x in left..right {
                    region[(1 + x - left, 1 + y - top)] = image[(x, y)];
                }
            }
            if let Ok(mut c) = measure(&region, 0, 0, width + 2, height + 2)
                && c.height >= height as f32 * 0.5
            {
                c.center[0] += left as f32 - 1.;
                c.bottom += top as f32 - 1.;
                row.push(c);
            }
            if row.len() >= 48 {
                break;
            }
        }
        if row.len() < 2 {
            continue;
        }
        let baseline = median(row.iter().map(|c| c.bottom));
        baselines.push(baseline);
        deviations.extend(row.iter().map(|c| (c.bottom - baseline).abs()));
        for pair in row.windows(2) {
            let pitch = pair[1].center[0] - pair[0].center[0];
            if pitch < height as f32 * 3. {
                pitches.push(pitch);
                gaps.push(pitch - (pair[0].width + pair[1].width) * 0.5);
            }
        }
        cells.extend(row);
        if cells.len() >= 192 {
            break;
        }
    }
    if baselines.len() < 2 || cells.len() < 6 || pitches.is_empty() {
        return Err(insufficient());
    }
    let pitch_y = median(baselines.windows(2).map(|p| p[1] - p[0]));
    // Robust estimates avoid treating punctuation and ascenders as large style changes.
    let sigma = |f: fn(&Cell) -> f32| {
        let center = median(cells.iter().map(f));
        1.4826 * median(cells.iter().map(|c| (f(c) - center).abs()))
    };
    let variation = [
        1.4826 * median(deviations.into_iter()),
        sigma(|c| c.height),
        sigma(|c| c.tilt),
    ];
    Ok(Profile::summarize(
        &cells,
        baselines.len(),
        rectified,
        [median(pitches.into_iter()), pitch_y],
        median(gaps.into_iter()),
        variation,
        false,
    ))
}
