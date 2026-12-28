//! 2026-11-18：从仍未合并的墨迹生成字形蒙版，保留纸张与相邻字迹。
use super::{Glyph, LineUnit, glyph::PositionedGlyph, ink};
use crate::{Cancellation, Parameters, Result, fine_edit, ink_effects, text::Node};
use image::{GrayImage, RgbaImage};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

pub(super) fn source_ranges(
    source: &str,
    normalized: &str,
    nodes: &[Node],
    prepared_literals: bool,
) -> Option<Vec<[u32; 2]>> {
    // When normalization rewrites the source, or parsing creates structural
    // nodes, the flat glyph sequence cannot prove source correspondence.
    if source != normalized {
        return None;
    }
    if prepared_literals
        && nodes
            .iter()
            .all(|node| matches!(node, Node::Char(_) | Node::Newline))
        && let Some(characters) = crate::text::literal::source_characters(source)
    {
        let matches = characters.len() == nodes.len()
            && characters
                .iter()
                .zip(nodes)
                .all(|((ch, _), node)| match node {
                    Node::Char(parsed) => ch == parsed,
                    Node::Newline => *ch == '\n',
                    _ => false,
                });
        return matches.then(|| characters.into_iter().map(|(_, range)| range).collect());
    }
    if !source.chars().eq(nodes.iter().map(|node| match node {
        Node::Char(ch) => *ch,
        Node::Newline => '\n',
        _ => '\0',
    })) {
        return None;
    }
    let mut end = 0;
    Some(
        source
            .chars()
            .map(|ch| {
                let start = end;
                end += ch.len_utf16() as u32;
                [start, end]
            })
            .collect(),
    )
}

pub(super) fn contiguous_range(positions: &[[u32; 2]]) -> Option<[u32; 2]> {
    let (first, last) = (positions.first()?, positions.last()?);
    positions
        .windows(2)
        .all(|pair| pair[0][1] == pair[1][0])
        .then_some([first[0], last[1]])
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
            node_count: 1,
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
        source: Option<&[[u32; 2]]>,
    ) -> Self {
        let ranges = source.map_or_else(Vec::new, |positions| {
            positions[start..start + children.len()].to_vec()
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
    let mut native = unit.glyph.native.filter(|_| unit.rigid && !legacy_mask);
    let mut residual = native
        .as_ref()
        .filter(|n| n.residual.is_some())
        .map(|_| GrayImage::new(rendered.width(), rendered.height()));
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
                capture: native
                    .as_deref_mut()
                    .map(|n| super::plotter::Capture::Tile(n, &mut residual)),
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
        if legacy_mask {
            ink::legacy_perturb(&mut raw, &mut rendered, p, &mut rng, cancel)?;
        } else if let Some(mut gesture) = unit.motion {
            // Fine editing uses the padded tile's local coordinates.
            if let Some((_, pivot)) = &mut gesture.shared {
                *pivot = (
                    (f64::from(raw.width()) - 1.) * 0.5,
                    (f64::from(raw.height()) - 1.) * 0.5,
                );
            }
            ink::perturb_with_layout(
                &mut raw,
                &mut rendered,
                p,
                &mut rng,
                cancel,
                ink::StrokeLayout::new(None, &|_| Some(gesture)),
            )?;
        } else {
            ink::perturb(&mut raw, &mut rendered, p, &mut rng, cancel)?;
        }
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
    if let Some(n) = native.as_mut() {
        n.translate(pad as f32 - left as f32, pad as f32 - top as f32);
        n.residual = residual.map(|im| {
            let mut layer = GrayImage::new(mask.width(), mask.height());
            ink::paste_mask(
                &mut layer,
                &im,
                pad as i32 - left as i32,
                pad as i32 - top as i32,
            );
            layer
        });
    }
    Ok(Some(fine_edit::Tile {
        native,
        is_grid_table: unit.is_grid_table,
        is_text: unit.is_text,
        is_native_diagram: unit.is_native_diagram,
        id: unit.id,
        node_count: unit.node_count,
        illustration: None,
        x: origin.0 + left as i32 - radius as i32 - pad as i32,
        y: origin.1 + top as i32 - radius as i32 - pad as i32,
        baseline,
        mask,
        source: unit.source,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text;

    #[test]
    fn prepared_literal_ranges_follow_stored_utf16_without_including_delimiters() {
        let source = "A\u{2063}\u{2060}字𠀀\u{2063}\u{2063}\\\nB\u{2063}\u{2064}Z";
        let nodes = text::parse(source);
        let ranges = source_ranges(source, source, &nodes, true).unwrap();
        assert_eq!(
            ranges,
            [
                [0, 1],
                [3, 4],
                [4, 6],
                [6, 8],
                [8, 9],
                [9, 10],
                [10, 11],
                [13, 14]
            ]
        );
        assert_eq!(contiguous_range(&ranges[..2]), None);
        assert_eq!(contiguous_range(&ranges[1..3]), Some([3, 6]));
        assert_eq!(contiguous_range(&ranges[6..]), None);

        assert!(source_ranges(source, source, &nodes, false).is_none());
        assert!(source_ranges(source, "", &nodes, true).is_none());
        let formula = format!("{source}\n(1)/(2)");
        let nodes = text::parse(&formula);
        assert!(nodes.iter().any(|node| matches!(node, Node::Fraction(..))));
        assert!(source_ranges(&formula, &formula, &nodes, true).is_none());
    }
}
