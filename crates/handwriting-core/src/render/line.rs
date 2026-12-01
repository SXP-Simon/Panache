//! Vertical placement of buffered ink, including formulas spanning multiple paper rulings.
use super::LineUnit;
use crate::{LayoutStyle, Parameters, fine_edit};

pub(super) struct LineLayout {
    top: f32,
    bottom: f32,
    gap: f32,
    spacing: f32,
    ruled: bool,
    legacy: bool,
    min_y: i32,
    max_y: i32,
    aligned_ink: bool,
}

impl LineLayout {
    pub(super) fn fit(
        units: &mut [LineUnit],
        p: &Parameters,
        page_height: u32,
        legacy: bool,
    ) -> Self {
        let top = p.top_margin;
        let bottom = page_height as f32 - p.bottom_margin;
        let available = (bottom - top).max(1.);
        let ruled = ((p.underlined || p.paper_pattern.is_some()) && p.width.is_some())
            || p.background_ruled;
        let mut gap = (p.font_size * 0.12).round().max(2.);
        let (mut min_y, mut max_y) = ink_bounds(units);
        if (max_y - min_y) as f32 > available {
            let factor = available / (max_y - min_y) as f32;
            scale_units(units, min_y, factor, f32::floor, legacy);
            (min_y, max_y) = ink_bounds(units);
        }
        let aligned_ink = p.guided_rows
            && (units.iter().all(|unit| unit.is_text)
                || matches!(units, [unit] if unit.is_native_diagram));
        if aligned_ink {
            // Roomy cells can spare a wider gap above a thick photographed rule.
            // Leave most of the unused height above the writing in tighter cells.
            let spare = p.line_spacing - (max_y - min_y) as f32;
            gap = gap.max((p.font_size * 0.18).round().min((spare * 0.25).floor()));
            // A font baseline can run through the visible descenders. Translate the
            // line as a unit so its strokes retain their relative sizes and positions.
            let raise = (max_y + gap as i32).max(0);
            for unit in units {
                unit.dy -= raise;
            }
            min_y -= raise;
            max_y -= raise;
        } else if ruled && p.layout_style == LayoutStyle::Standard {
            gap = gap.min((p.line_spacing - p.font_size).max(2.));
            let height = (p.line_spacing - gap).floor() as i32;
            let descent = (p.font_size * 0.30).round() as i32;
            if fit_standard_ruled_row(units, min_y, max_y, height, descent, legacy) {
                (min_y, max_y) = ink_bounds(units);
            }
        }
        Self {
            top,
            bottom,
            gap,
            spacing: p.line_spacing,
            ruled,
            legacy,
            min_y,
            max_y,
            aligned_ink,
        }
    }

    pub(super) fn baseline(&self, cursor: f32, previous_bottom: Option<f32>) -> f32 {
        let mut anchor = cursor.max(self.top - self.min_y as f32);
        if let Some(bottom) = previous_bottom {
            anchor = anchor.max(bottom + self.gap - self.min_y as f32);
        }
        if self.ruled {
            // A tall formula can span several rows. The following baseline stays on the paper grid.
            self.top
                + (((anchor - self.top) / self.spacing) - 0.00001)
                    .ceil()
                    .max(1.)
                    * self.spacing
        } else {
            anchor
        }
    }

    pub(super) fn ink_bottom(&self, anchor: f32) -> f32 {
        anchor + self.max_y as f32
    }

    pub(super) fn settle_tiles(&self, tiles: &mut [fine_edit::Tile], anchor: f32) {
        if !self.aligned_ink || tiles.is_empty() {
            return;
        }
        // Tile capture includes the actual rotation and displacement of each pen
        // stroke plus fixed transparent padding. Preserve jitter inside the cell.
        let pad = fine_edit::PAD as i32;
        let top = tiles.iter().map(|tile| tile.y + pad).min().unwrap();
        let bottom = tiles
            .iter()
            .map(|tile| tile.y + tile.mask.height() as i32 - pad)
            .max()
            .unwrap();
        let lower_bound = (anchor - self.spacing + self.gap).ceil() as i32 - top;
        let upper_bound = (anchor - self.gap).floor() as i32 - bottom;
        // Large drawings can occupy several cells. Keep their bottom aligned and
        // their aspect ratio intact, even when they do not fit a single cell.
        let dy = 0.clamp(lower_bound.min(upper_bound), upper_bound);
        for tile in tiles {
            tile.y += dy;
        }
    }

    pub(super) fn overflows(&self, anchor: f32) -> bool {
        self.ink_bottom(anchor) > self.bottom
    }

    pub(super) fn fit_empty_page(&mut self, units: &mut [LineUnit]) -> f32 {
        if !self.ruled {
            return self.bottom - self.max_y as f32;
        }
        // Use the first ruling that allows the largest scale on an otherwise empty page.
        let mut best = (0f32, self.top + self.spacing);
        for row in 1usize.. {
            let baseline = self.top + row as f32 * self.spacing;
            if baseline >= self.bottom {
                break;
            }
            let above = if self.min_y < 0 {
                ((baseline - self.top - 1.) / -(self.min_y as f32)).max(0.)
            } else {
                1.
            };
            let below = if self.max_y > 0 {
                ((self.bottom - baseline - 1.) / self.max_y as f32).max(0.)
            } else {
                1.
            };
            let factor = above.min(below).min(1.);
            if factor > best.0 {
                best = (factor, baseline);
            }
        }
        scale_units(units, 0, best.0, f32::round, self.legacy);
        (self.min_y, self.max_y) = ink_bounds(units);
        best.1
    }
}

// 2026-11-28：按栏比较表格落笔边界和下一行字形。笔尖轻触表框可以保留，
// 一个字有三分之一以上的墨迹进入表内才重新安排该行。
pub(super) fn intrudes_on_table(
    units: &[LineUnit],
    anchor: f32,
    edge: &[i32],
    legacy: bool,
) -> bool {
    units.iter().filter(|u| u.glyph.ink).any(|unit| {
        let x = unit.x + unit.glyph.left;
        let y = anchor.round() as i32 + unit.dy + unit.glyph.top;
        let mask = &unit.glyph.mask;
        let left = x.clamp(0, edge.len() as i32) as usize;
        let right = (x + mask.width() as i32).clamp(0, edge.len() as i32) as usize;
        if !edge[left..right].iter().any(|bottom| *bottom > y) {
            return false;
        }
        let mut ink = 0u64;
        let mut inside = 0u64;
        for (dx, dy, pixel) in mask.enumerate_pixels() {
            let weight = if legacy {
                u64::from(pixel[0] >= 128)
            } else {
                u64::from(pixel[0])
            };
            ink += weight;
            if edge
                .get((x + dx as i32) as usize)
                .is_some_and(|bottom| *bottom > 0 && y + (dy as i32) < *bottom)
            {
                inside += weight;
            }
        }
        ink > 0 && inside * 3 >= ink
    })
}

fn ink_bounds(units: &[LineUnit]) -> (i32, i32) {
    units
        .iter()
        .filter(|unit| unit.glyph.ink)
        .map(|unit| (unit.glyph.top + unit.dy, unit.glyph.bottom() + unit.dy))
        .reduce(|(top, bottom), (next_top, next_bottom)| {
            (top.min(next_top), bottom.max(next_bottom))
        })
        .unwrap_or((0, 0))
}

// Page-height fitting starts at the visible top; fitting to a ruling preserves the baseline.
fn scale_units(
    units: &mut [LineUnit],
    origin: i32,
    factor: f32,
    round: fn(f32) -> f32,
    legacy: bool,
) {
    for unit in units {
        let offset = unit.glyph.top + unit.dy - origin;
        let width = unit.glyph.mask.width() as f32 * factor;
        let height = (unit.glyph.mask.height() as f32 * factor).max(1.);
        unit.glyph.fit_in_place(width, height, legacy);
        unit.dy = round(offset as f32 * factor) as i32 - unit.glyph.top;
    }
}

fn fit_standard_ruled_row(
    units: &mut [LineUnit],
    min_y: i32,
    max_y: i32,
    height: i32,
    descent: i32,
    legacy: bool,
) -> bool {
    let ink_height = max_y - min_y;
    let top = descent - height;
    if height <= 0
        || ink_height <= 0
        || ink_height as f32 > height as f32 * 1.2
        || (min_y >= top && max_y <= descent)
    {
        return false;
    }
    // 2026-11-17：轻微越界先在同一行格内纵向适配，保留横向字距和高公式的跨行避让。
    let fit_height = height.min(ink_height);
    let start = min_y.clamp(top, descent - fit_height);
    for unit in units.iter_mut().filter(|unit| unit.glyph.ink) {
        let offset = unit.glyph.top + unit.dy - min_y;
        let end = offset + unit.glyph.mask.height() as i32;
        let first = offset * fit_height / ink_height;
        let last = (end * fit_height + ink_height - 1) / ink_height;
        let new_height = (last - first) as u32;
        if new_height != unit.glyph.mask.height() {
            unit.glyph
                .resize_mask(unit.glyph.mask.width(), new_height, legacy);
        }
        unit.dy = start + first - unit.glyph.top;
    }
    true
}
