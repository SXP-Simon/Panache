//! 2026-11-18：从仍未合并的墨迹生成字形蒙版，保留纸张与相邻字迹。
use super::{Glyph, LineUnit, glyph::PositionedGlyph, ink};
use crate::{Cancellation, Parameters, Result, fine_edit, ink_effects, text::Node};
use image::{GrayImage, RgbaImage};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

pub(super) fn source_ranges(source: &str, normalized: &str, nodes: &[Node]) -> Option<Vec<u32>> {
    // 2026-11-18：解析器改写内容时保守地只提供画布选择，避免关联到错误原文。
    if source != normalized
        || !source.chars().eq(nodes.iter().map(|node| match node {
            Node::Char(ch) => *ch,
            Node::Newline => '\n',
            _ => '\0',
        }))
    {
        return None;
    }
    let mut index = 0;
    Some(
        std::iter::once(0)
            .chain(source.chars().map(|ch| {
                index += ch.len_utf16() as u32;
                index
            }))
            .collect(),
    )
}

pub(super) fn capture(
    unit: LineUnit,
    origin: (i32, i32),
    baseline: i32,
    p: &Parameters,
    legacy_mask: bool,
    cancel: &Cancellation,
) -> Result<Vec<fine_edit::Tile>> {
    let Some(parts) = unit.fine_parts else {
        return Ok(capture_one(unit, origin, baseline, p, legacy_mask, cancel)?
            .into_iter()
            .collect());
    };
    let (width, height) = unit.glyph.mask.dimensions();
    let (old_width, old_height) = parts.size;
    let mut tiles = Vec::new();
    for (index, (mut glyph, x, y)) in parts.children.into_iter().enumerate() {
        if !glyph.ink {
            continue;
        }
        let x = i64::from(x + glyph.left - parts.left) * i64::from(width) / i64::from(old_width);
        let y = i64::from(y + glyph.top - parts.top) * i64::from(height) / i64::from(old_height);
        if width != old_width || height != old_height {
            let (w, h) = glyph.mask.dimensions();
            let w = (u64::from(w) * u64::from(width) / u64::from(old_width)).max(1) as u32;
            let h = (u64::from(h) * u64::from(height) / u64::from(old_height)).max(1) as u32;
            glyph.resize_mask(w, h, legacy_mask);
        }
        let child = LineUnit {
            glyph,
            id: unit.id + index as u32,
            source: parts.ranges.get(index).copied(),
            fine_parts: None,
            ..unit
        };
        if let Some(tile) = capture_one(
            child,
            (origin.0 + x as i32, origin.1 + y as i32),
            baseline,
            p,
            legacy_mask,
            cancel,
        )? {
            tiles.push(tile);
        }
    }
    Ok(tiles)
}

pub(super) struct Parts {
    children: Vec<PositionedGlyph>,
    size: (u32, u32),
    left: i32,
    top: i32,
    ranges: Vec<[u32; 2]>,
}

impl Parts {
    pub(super) fn new(
        glyph: &Glyph,
        children: Vec<PositionedGlyph>,
        start: usize,
        source: Option<&[u32]>,
    ) -> Self {
        let ranges = source.map_or_else(Vec::new, |positions| {
            positions[start..=start + children.len()]
                .windows(2)
                .map(|pair| [pair[0], pair[1]])
                .collect()
        });
        Self {
            children,
            size: glyph.mask.dimensions(),
            left: glyph.left,
            top: glyph.top,
            ranges,
        }
    }
}

fn capture_one(
    unit: LineUnit,
    origin: (i32, i32),
    baseline: i32,
    p: &Parameters,
    legacy_mask: bool,
    cancel: &Cancellation,
) -> Result<Option<fine_edit::Tile>> {
    if !unit.glyph.ink {
        return Ok(None);
    }
    let w = unit.glyph.mask.width();
    let h = unit.glyph.mask.height();
    let radius = (p.perturb_x_sigma.max(p.perturb_y_sigma) * 3.
        + (w.max(h) as f32 * p.perturb_theta_sigma * 2.))
        .ceil()
        .clamp(0., 96.) as u32;
    let mut rendered = RgbaImage::new(w + radius * 2, h + radius * 2);
    let mut rng =
        ChaCha8Rng::seed_from_u64(p.seed ^ u64::from(unit.id).wrapping_mul(0x9e3779b97f4a7c15));
    let mut raw = unit.glyph.mask;
    if unit.rigid {
        let tile_params = Parameters {
            left_margin: 0.,
            top_margin: 0.,
            right_margin: 0.,
            bottom_margin: 0.,
            word_spacing: 0.,
            fill: p.fill,
            perturb_x_sigma: p.perturb_x_sigma,
            perturb_y_sigma: p.perturb_y_sigma,
            perturb_theta_sigma: p.perturb_theta_sigma,
            ink_depth_sigma: p.ink_depth_sigma,
            ..Parameters::default()
        };
        let paint = if legacy_mask {
            ink::legacy_paint_math_unit
        } else {
            ink::paint_math_unit
        };
        paint(
            &mut rendered,
            &raw,
            ink::RigidPlacement {
                origin: (radius as i32, radius as i32),
                align_to_rulings: unit.align_to_rulings,
                protect_lines: unit.is_native_diagram,
                table_edge: &mut [],
            },
            &tile_params,
            &mut rng,
            cancel,
        )?;
    } else {
        if radius > 0 {
            let mut padded = GrayImage::new(rendered.width(), rendered.height());
            ink::paste_mask(&mut padded, &raw, radius as i32, radius as i32);
            raw = padded;
        }
        let perturb = if legacy_mask {
            ink::legacy_perturb
        } else {
            ink::perturb
        };
        perturb(&mut raw, &mut rendered, p, &mut rng, cancel)?;
    }
    let raw = ink_effects::coverage(&rendered);
    if raw.is_empty() {
        return Ok(None);
    }
    let (mut left, mut top, mut right, mut bottom) = (raw.width(), raw.height(), 0, 0);
    for (y, row) in raw.as_raw().chunks_exact(raw.width() as usize).enumerate() {
        if let Some(first) = row.iter().position(|&sample| sample != 0) {
            left = left.min(first as u32);
            right = right.max(row.iter().rposition(|&sample| sample != 0).unwrap() as u32 + 1);
            top = top.min(y as u32);
            bottom = y as u32 + 1;
        }
    }
    if right == 0 {
        return Ok(None);
    }
    let pad = fine_edit::PAD;
    let mut mask = GrayImage::new(right - left + pad * 2, bottom - top + pad * 2);
    let stride = mask.width() as usize;
    for (y, row) in (top..bottom).zip(mask.as_mut().chunks_exact_mut(stride).skip(pad as usize)) {
        let start = y as usize * raw.width() as usize + left as usize;
        let width = (right - left) as usize;
        row[pad as usize..pad as usize + width]
            .copy_from_slice(&raw.as_raw()[start..start + width]);
    }
    Ok(Some(fine_edit::Tile {
        is_grid_table: unit.is_grid_table,
        is_text: unit.is_text,
        is_native_diagram: unit.is_native_diagram,
        id: unit.id,
        illustration: None,
        x: origin.0 + left as i32 - radius as i32 - pad as i32,
        y: origin.1 + top as i32 - radius as i32 - pad as i32,
        baseline,
        mask,
        source: unit.source,
    }))
}
