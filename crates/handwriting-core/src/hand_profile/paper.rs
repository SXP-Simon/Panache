//! Low-frequency illumination correction and registration of docs/hand-profile.html.
use super::{COLS, ROWS, ink, invalid};
use crate::{Cancellation, Result};
use image::{Rgba, RgbaImage};

const WHITE: Rgba<u8> = Rgba([255; 4]);

/// Estimate the paper from the lighter part of each tile, ignoring dark strokes.
/// Interpolate gain between tile centers to avoid seams across a character.
pub(super) fn normalize(image: &mut RgbaImage, cancel: &Cancellation) -> Result<()> {
    let (w, h) = image.dimensions();
    let step = (w.min(h) / 16).clamp(24, 80);
    let cols = w.div_ceil(step);
    let rows = h.div_ceil(step);
    let mut gains = vec![1f32; (cols * rows) as usize];
    for row in 0..rows {
        cancel.check()?;
        for col in 0..cols {
            let mut hist = [0u32; 256];
            let mut count = 0;
            for y in row * step..h.min((row + 1) * step) {
                for x in col * step..w.min((col + 1) * step) {
                    let pixel = &mut image[(x, y)];
                    let alpha = u32::from(pixel[3]);
                    if alpha != 255 {
                        for c in &mut pixel.0[..3] {
                            *c = (255 - (255 - u32::from(*c)) * alpha / 255) as u8;
                        }
                        pixel[3] = 255;
                    }
                    let [r, g, b, _] = pixel.0.map(usize::from);
                    hist[(r + 2 * g + b) / 4] += 1;
                    count += 1;
                }
            }
            let mut total = 0;
            for (level, n) in hist.iter().enumerate() {
                total += n;
                if total * 5 >= count * 4 {
                    gains[(row * cols + col) as usize] = (245. / level.max(1) as f32).clamp(1., 3.);
                    break;
                }
            }
        }
    }
    let axis = |n: u32, limit: u32| {
        let p = ((n as f32 + 0.5) / step as f32 - 0.5).max(0.);
        let i = p as u32;
        (i, (i + 1).min(limit - 1), p.fract())
    };
    let xs: Vec<_> = (0..w).map(|x| axis(x, cols)).collect();
    for y in 0..h {
        if y % 32 == 0 {
            cancel.check()?;
        }
        let (a, b, v) = axis(y, rows);
        for (x, &(l, r, u)) in xs.iter().enumerate() {
            let interpolate = |row| {
                gains[(row * cols + l) as usize] * (1. - u) + gains[(row * cols + r) as usize] * u
            };
            let gain = interpolate(a) * (1. - v) + interpolate(b) * v;
            if gain > 1. {
                for c in &mut image[(x as u32, y)].0[..3] {
                    *c = (*c as f32 * gain).round() as u8;
                }
            }
        }
    }
    Ok(())
}

#[derive(Clone, Copy)]
struct Marker {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

/// Find the isolated 6 mm hollow squares. Read components once; never enumerate
/// arbitrary combinations of the strokes on a page.
fn markers(image: &RgbaImage, cancel: &Cancellation) -> Result<Vec<Marker>> {
    let (w, h) = image.dimensions();
    let mut mask: Vec<_> = image.pixels().map(ink).collect();
    let mut stack = Vec::new();
    let mut out = Vec::new();
    for i in 0..mask.len() {
        if i % 32768 == 0 {
            cancel.check()?;
        }
        if !mask[i] {
            continue;
        }
        mask[i] = false;
        stack.push(i as u32);
        let (mut left, mut top, mut right, mut bottom) = (w, h, 0, 0);
        let mut count = 0;
        while let Some(pos) = stack.pop() {
            let (x, y) = (pos % w, pos / w);
            left = left.min(x);
            top = top.min(y);
            right = right.max(x);
            bottom = bottom.max(y);
            count += 1;
            if count % 32768 == 0 {
                cancel.check()?;
            }
            let mut visit = |p: u32| {
                if std::mem::take(&mut mask[p as usize]) {
                    stack.push(p);
                }
            };
            if x > 0 {
                visit(pos - 1);
            }
            if x + 1 < w {
                visit(pos + 1);
            }
            if y > 0 {
                visit(pos - w);
            }
            if y + 1 < h {
                visit(pos + w);
            }
        }
        let (bw, bh) = (right - left + 1, bottom - top + 1);
        if bw.min(bh) < 8
            || bw > w / 9
            || bh > h / 9
            || !(0.55..=1.8).contains(&(bw as f32 / bh as f32))
            || !(0.32..=0.9).contains(&(count as f32 / (bw * bh) as f32))
        {
            continue;
        }
        let (cx, cy) = ((left + right) / 2, (top + bottom) / 2);
        if (cy - bh / 9..=cy + bh / 9)
            .any(|y| (cx - bw / 9..=cx + bw / 9).any(|x| ink(&image[(x, y)])))
        {
            continue;
        }
        out.push(Marker {
            x: (left + right) as f32 / 2.,
            y: (top + bottom) as f32 / 2.,
            w: bw as f32,
            h: bh as f32,
        });
    }
    out.sort_by(|a, b| (b.w * b.h).total_cmp(&(a.w * a.h)));
    out.truncate(32);
    Ok(out)
}

fn corners(markers: &[Marker]) -> Option<[Marker; 4]> {
    // Grid 156 x 104 mm. Registration centers are 4 mm beyond each corner.
    let horizontal = |a: Marker, b: Marker| {
        let dx = b.x - a.x;
        dx > 270.
            && (b.y - a.y).abs() < dx * 0.52
            && (15.0..=38.).contains(&(2. * dx / (a.w + b.w)))
    };
    let vertical = |a: Marker, b: Marker| {
        let dy = b.y - a.y;
        dy > 182.
            && (b.x - a.x).abs() < dy * 0.52
            && (10.0..=27.).contains(&(2. * dy / (a.h + b.h)))
    };
    let mut best = None;
    let mut area = 0.;
    for &a in markers {
        for &b in markers.iter().filter(|&&p| horizontal(a, p)) {
            for &d in markers.iter().filter(|&&p| vertical(a, p)) {
                for &c in markers
                    .iter()
                    .filter(|&&p| vertical(b, p) && horizontal(d, p))
                {
                    let (width, height) = (b.x - a.x + c.x - d.x, d.y - a.y + c.y - b.y);
                    if !(1.03..=2.1).contains(&(width / height))
                        || !(0.6..=1.65).contains(&((b.x - a.x) / (c.x - d.x)))
                        || !(0.6..=1.65).contains(&((d.y - a.y) / (c.y - b.y)))
                    {
                        continue;
                    }
                    if width * height > area {
                        area = width * height;
                        best = Some([a, b, c, d]);
                    }
                }
            }
        }
    }
    best
}

pub(super) fn rectify(image: &RgbaImage, cancel: &Cancellation) -> Result<Option<RgbaImage>> {
    let Some([a, b, c, d]) = corners(&markers(image, cancel)?) else {
        return Ok(None);
    };
    // Inverse map from a unit square to the four observed marker centers.
    let (sx, sy) = (a.x - b.x + c.x - d.x, a.y - b.y + c.y - d.y);
    let det = (b.x - c.x) * (d.y - c.y) - (d.x - c.x) * (b.y - c.y);
    if det.abs() < 1. {
        return Err(invalid());
    }
    let g = (sx * (d.y - c.y) - (d.x - c.x) * sy) / det;
    let h = ((b.x - c.x) * sy - sx * (b.y - c.y)) / det;
    let mut grid = RgbaImage::new(1200, 800);
    for y in 0..800 {
        if y % 16 == 0 {
            cancel.check()?;
        }
        let v = (4. + 104. * (y as f32 + 0.5) / 800.) / 112.;
        for x in 0..1200 {
            let u = (4. + 156. * (x as f32 + 0.5) / 1200.) / 164.;
            let den = 1. + g * u + h * v;
            let map = |a: f32, b: f32, d: f32| {
                (a * (1. - u - v) + b * (1. + g) * u + d * (1. + h) * v) / den
            };
            let (px, py) = (map(a.x, b.x, d.x), map(a.y, b.y, d.y));
            if !(0.0..(image.width() - 1) as f32).contains(&px)
                || !(0.0..(image.height() - 1) as f32).contains(&py)
            {
                return Err(invalid());
            }
            let (i, j) = (px as u32, py as u32);
            let (tx, ty) = (px.fract(), py.fract());
            let [p, q, r, s] = [(i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)]
                .map(|pos| image[pos].0.map(f32::from));
            grid[(x, y)] = Rgba(std::array::from_fn(|k| {
                ((p[k] * (1. - tx) + q[k] * tx) * (1. - ty) + (r[k] * (1. - tx) + s[k] * tx) * ty)
                    .round() as u8
            }));
        }
    }
    Ok(Some(grid))
}

/// On legacy crops erase only long lines at the expected boundaries. A single
/// stroke crossing into an adjacent letter must still fail segmentation.
pub(super) fn remove_grid(image: &mut RgbaImage, registered: bool) {
    let (w, h) = image.dimensions();
    for vertical in [true, false] {
        let (span, across, n) = if vertical {
            (w, h, COLS as u32)
        } else {
            (h, w, ROWS as u32)
        };
        let pos = |x, y| if vertical { (x, y) } else { (y, x) };
        let pad = (span / n / 40).max(1);
        for i in 0..=n {
            let center = i * span / n;
            for x in center.saturating_sub(pad)..=(center + pad).min(span - 1) {
                if registered
                    || (0..across).filter(|&y| ink(&image[pos(x, y)])).count() * 2 > across as usize
                {
                    for y in 0..across {
                        image[pos(x, y)] = WHITE;
                    }
                }
            }
        }
    }
}
