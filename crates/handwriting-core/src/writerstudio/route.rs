//! WriterStudio's document exporter uses reading order. It merges nearby
//! endpoints within one object, then visits the resulting chains in file order.
use super::{Project, Stroke};
use crate::{Cancellation, Result};
use std::collections::HashMap;

type Point = [f64; 2];
fn distance(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn root(parents: &mut [usize], mut i: usize) -> usize {
    while parents[i] != i {
        parents[i] = parents[parents[i]];
        i = parents[i];
    }
    i
}

// Preserve input order for every pair WriterStudio 0.4.5 might merge (0.2 mm).
// Include neighbouring cells conservatively. This can group more strokes than
// necessary, but never joins their coordinates and avoids all-pairs distances.
fn groups(strokes: &[Stroke], cancel: &Cancellation) -> Result<Vec<Vec<usize>>> {
    const CELL: f64 = 0.21;
    let mut parents: Vec<_> = (0..strokes.len()).collect();
    let mut cells = HashMap::new();
    let mut last_primary: Option<usize> = None;
    for (i, s) in strokes.iter().enumerate() {
        if i % 512 == 0 {
            cancel.check()?;
        }
        if s.kind == super::Kind::Extra {
            if let Some(parent_idx) = last_primary
                && strokes[parent_idx].color == s.color
            {
                let p = root(&mut parents, parent_idx);
                let q = root(&mut parents, i);
                parents[p.max(q)] = p.min(q);
            }
        } else {
            last_primary = Some(i);
        }
        for [x, y] in [s.pts[0], *s.pts.last().unwrap()] {
            let (u, v) = ((x / CELL).floor() as i32, (y / CELL).floor() as i32);
            for a in u - 1..=u + 1 {
                for b in v - 1..=v + 1 {
                    if let Some(&other) = cells.get(&(a, b)) {
                        let p = root(&mut parents, other);
                        let q = root(&mut parents, i);
                        parents[p.max(q)] = p.min(q);
                    }
                }
            }
            cells.insert((u, v), i);
        }
    }
    let mut groups = vec![Vec::new(); strokes.len()];
    for i in 0..parents.len() {
        groups[root(&mut parents, i)].push(i);
    }
    groups.retain(|g| !g.is_empty());
    Ok(groups)
}

fn travel(strokes: &[Stroke], order: &[usize]) -> f64 {
    order
        .windows(2)
        .map(|s| distance(*strokes[s[0]].pts.last().unwrap(), strokes[s[1]].pts[0]))
        .sum()
}

struct BatchBox {
    indices: Vec<usize>,
    left: f64,
    right: f64,
    top: f64,
    bottom: f64,
}

impl BatchBox {
    fn from_group(indices: Vec<usize>, strokes: &[Stroke], width_mm: f64, height_mm: f64) -> Self {
        let (mut l, mut t, mut r, mut b) = (width_mm, height_mm, 0.0_f64, 0.0_f64);
        for &[x, y] in indices.iter().flat_map(|&i| &strokes[i].pts) {
            let y_down = height_mm - y;
            l = l.min(x);
            r = r.max(x);
            t = t.min(y_down);
            b = b.max(y_down);
        }
        Self {
            indices,
            left: l,
            right: r,
            top: t,
            bottom: b,
        }
    }

    fn w(&self) -> f64 {
        (self.right - self.left).max(0.0)
    }

    fn h(&self) -> f64 {
        (self.bottom - self.top).max(0.0)
    }

    fn cy(&self) -> f64 {
        0.5 * (self.top + self.bottom)
    }
}

struct RowGroup {
    top: f64,
    bottom: f64,
    batches: Vec<BatchBox>,
}

impl RowGroup {
    fn height(&self) -> f64 {
        (self.bottom - self.top).max(0.0)
    }

    fn cy(&self) -> f64 {
        0.5 * (self.top + self.bottom)
    }
}

struct CharCell {
    left: f64,
    right: f64,
    batches: Vec<BatchBox>,
}

fn emit_cell_order(
    cell: Vec<BatchBox>,
    strokes: &[Stroke],
    cursor: &mut Point,
    order: &mut Vec<usize>,
) {
    emit_cell_recursive(cell, strokes, cursor, order, 0);
}

fn emit_cell_recursive(
    mut cell: Vec<BatchBox>,
    strokes: &[Stroke],
    cursor: &mut Point,
    order: &mut Vec<usize>,
    depth: usize,
) {
    if depth < 4 && cell.len() >= 3 {
        let mut c_left = f64::INFINITY;
        let mut c_top = f64::INFINITY;
        let mut c_right = f64::NEG_INFINITY;
        let mut c_bottom = f64::NEG_INFINITY;
        for b in &cell {
            c_left = c_left.min(b.left);
            c_top = c_top.min(b.top);
            c_right = c_right.max(b.right);
            c_bottom = c_bottom.max(b.bottom);
        }
        let cw = (c_right - c_left).max(0.0);
        let ch = (c_bottom - c_top).max(0.0);

        // 1. Left-Right radical split (左右结构): finish left component completely first.
        cell.sort_by(|a, b| {
            a.left
                .total_cmp(&b.left)
                .then_with(|| a.top.total_cmp(&b.top))
        });
        let gap_tol = 0.08 * cw.max(1.0);
        let mut prefix_max_right = cell[0].right;
        let mut split_at = None;
        for (k, b) in cell.iter().enumerate().skip(1) {
            if prefix_max_right <= b.left + gap_tol {
                split_at = Some(k);
                break;
            }
            prefix_max_right = prefix_max_right.max(b.right);
        }
        if let Some(k) = split_at {
            let right = cell.split_off(k);
            emit_cell_recursive(cell, strokes, cursor, order, depth + 1);
            emit_cell_recursive(right, strokes, cursor, order, depth + 1);
            return;
        }

        // 2. Top-canopy / bottom-base wrap around an inner core (上下包左右).
        if cw >= 2.0 && ch >= 2.0 {
            let mut top_canopy = Vec::new();
            let mut bottom_base = Vec::new();
            let mut middle = Vec::new();
            for b in cell {
                if b.w() >= 0.62 * cw && b.bottom <= c_top + 0.36 * ch {
                    top_canopy.push(b);
                } else if b.w() >= 0.62 * cw && b.top >= c_top + 0.66 * ch {
                    bottom_base.push(b);
                } else {
                    middle.push(b);
                }
            }
            if (!top_canopy.is_empty() || !bottom_base.is_empty()) && !middle.is_empty() {
                emit_cell_flat(top_canopy, strokes, cursor, order);
                emit_cell_recursive(middle, strokes, cursor, order, depth + 1);
                emit_cell_flat(bottom_base, strokes, cursor, order);
                return;
            }
            // Restore cell when partition didn't isolate a core.
            top_canopy.extend(middle);
            top_canopy.extend(bottom_base);
            cell = top_canopy;
        }
    }
    emit_cell_flat(cell, strokes, cursor, order);
}

fn emit_cell_flat(
    cell: Vec<BatchBox>,
    strokes: &[Stroke],
    cursor: &mut Point,
    order: &mut Vec<usize>,
) {
    let mut remaining = cell;
    while !remaining.is_empty() {
        let min_top = remaining
            .iter()
            .map(|b| b.top)
            .fold(f64::INFINITY, f64::min);
        let min_left = remaining
            .iter()
            .map(|b| b.left)
            .fold(f64::INFINITY, f64::min);
        let (pick, _) = remaining
            .iter()
            .enumerate()
            .map(|(i, b)| {
                let start = strokes[b.indices[0]].pts[0];
                let d = distance(*cursor, start);
                let dy_pen = (b.top - min_top).max(0.0) * 1.45;
                let dx_pen = (b.left - min_left).max(0.0) * 0.35;
                let is_vert = b.h() > b.w() * 1.8 && b.h() >= 1.0;
                let cross_pen = if is_vert
                    && remaining.iter().enumerate().any(|(j, other)| {
                        j != i
                            && other.w() > other.h() * 1.8
                            && other.w() >= 1.0
                            && other.left <= b.right + 0.2
                            && other.right >= b.left - 0.2
                            && other.cy() >= b.top - 0.15 * b.h()
                            && other.cy() <= b.bottom - 0.18 * b.h()
                    }) {
                    b.h() * 2.5
                } else {
                    0.0
                };
                (i, d + dy_pen + dx_pen + cross_pen)
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap();
        let batch = remaining.remove(pick);
        *cursor = *strokes[*batch.indices.last().unwrap()].pts.last().unwrap();
        order.extend(batch.indices);
    }
}

fn emit_rules_nearest(
    mut rules: Vec<BatchBox>,
    strokes: &[Stroke],
    cursor: &mut Point,
    order: &mut Vec<usize>,
) {
    rules.sort_by(|a, b| {
        a.top
            .total_cmp(&b.top)
            .then_with(|| a.left.total_cmp(&b.left))
    });
    while !rules.is_empty() {
        let (pick, _) = rules
            .iter()
            .enumerate()
            .map(|(i, b)| (i, distance(*cursor, strokes[b.indices[0]].pts[0])))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap();
        let batch = rules.remove(pick);
        *cursor = *strokes[*batch.indices.last().unwrap()].pts.last().unwrap();
        order.extend(batch.indices);
    }
}

fn arrange_slice(
    strokes: &mut Vec<Stroke>,
    width_mm: f64,
    height_mm: f64,
    start_at: Point,
    cancel: &Cancellation,
) -> Result<Point> {
    if strokes.is_empty() {
        return Ok(start_at);
    }
    let boxes: Vec<BatchBox> = groups(strokes, cancel)?
        .into_iter()
        .map(|g| BatchBox::from_group(g, strokes, width_mm, height_mm))
        .collect();
    // Estimate a characteristic glyph height from the 90th percentile of
    // non-rule batches so fragmented handwriting strokes (e.g. 李国夫手写体)
    // never shrink row_cap below a single text line height.
    let mut sizes: Vec<f64> = boxes
        .iter()
        .filter(|b| b.w() <= 15.0 || b.w() <= b.h() * 3.0)
        .map(|b| b.h().max(b.w().min(18.0) * 0.85).clamp(1.2, 40.0))
        .collect();
    if sizes.is_empty() {
        sizes.push(6.0);
    }
    sizes.sort_by(f64::total_cmp);
    let unit_h = sizes[(sizes.len() - 1) * 9 / 10];
    let row_cap = (unit_h * 1.9).max(5.0);

    // Keep very tall vertical strokes (table borders, circuit leads) from
    // bridging distinct text rows into one giant band.
    let mut normal = Vec::with_capacity(boxes.len());
    let mut tall = Vec::new();
    for b in boxes {
        if b.h() > row_cap * 1.25 {
            tall.push(b);
        } else {
            normal.push(b);
        }
    }
    normal.sort_by(|a, b| {
        a.top
            .total_cmp(&b.top)
            .then_with(|| a.left.total_cmp(&b.left))
    });

    let mut rows: Vec<RowGroup> = Vec::new();
    for (idx, b) in normal.into_iter().enumerate() {
        if idx % 512 == 0 {
            cancel.check()?;
        }
        let fits = rows.last().is_some_and(|row| {
            let new_h = row.bottom.max(b.bottom) - row.top.min(b.top);
            if new_h > row_cap {
                return false;
            }
            let min_h = b.h().min(row.height()).max(0.4);
            let overlaps = b.top <= row.bottom - 0.18 * min_h;
            let small_gap = b.top <= row.bottom + 0.55 * unit_h;
            overlaps || small_gap
        });
        if fits {
            let row = rows.last_mut().unwrap();
            row.top = row.top.min(b.top);
            row.bottom = row.bottom.max(b.bottom);
            row.batches.push(b);
        } else {
            rows.push(RowGroup {
                top: b.top,
                bottom: b.bottom,
                batches: vec![b],
            });
        }
    }

    // Reorder rows top-to-bottom after grouping.
    rows.sort_by(|a, b| {
        a.top
            .total_cmp(&b.top)
            .then_with(|| a.cy().total_cmp(&b.cy()))
    });

    let mut order = Vec::with_capacity(strokes.len());
    let mut cursor = start_at;
    for row in rows {
        cancel.check()?;
        let rh = row.height().clamp(2.5, 35.0);
        let rule_thresh = (width_mm * 0.38).max(rh * 4.2).max(36.0);
        let mut upper_rules = Vec::new();
        let mut lower_rules = Vec::new();
        let mut local = Vec::with_capacity(row.batches.len());
        for b in row.batches {
            if b.w() > rule_thresh {
                if b.cy() < row.top + 0.35 * rh {
                    upper_rules.push(b);
                } else {
                    lower_rules.push(b);
                }
            } else {
                local.push(b);
            }
        }
        emit_rules_nearest(upper_rules, strokes, &mut cursor, &mut order);

        local.sort_by(|a, b| {
            a.left
                .total_cmp(&b.left)
                .then_with(|| a.top.total_cmp(&b.top))
        });
        let mut cells: Vec<CharCell> = Vec::new();
        for b in local {
            let join = cells.last().is_some_and(|cell| {
                b.left <= cell.right + 0.06 * rh
                    && (cell.right.max(b.right) - cell.left) <= rh * 1.18
            });
            if join {
                let cell = cells.last_mut().unwrap();
                cell.right = cell.right.max(b.right);
                cell.batches.push(b);
            } else {
                cells.push(CharCell {
                    left: b.left,
                    right: b.right,
                    batches: vec![b],
                });
            }
        }
        for cell in cells {
            emit_cell_order(cell.batches, strokes, &mut cursor, &mut order);
        }
        emit_rules_nearest(lower_rules, strokes, &mut cursor, &mut order);
    }

    emit_rules_nearest(tall, strokes, &mut cursor, &mut order);

    let original: Vec<_> = (0..strokes.len()).collect();
    if travel(strokes, &order) < travel(strokes, &original) {
        let mut items: Vec<_> = strokes.drain(..).map(Some).collect();
        strokes.extend(order.into_iter().map(|i| items[i].take().unwrap()));
    }
    Ok(strokes
        .last()
        .and_then(|s| s.pts.last().copied())
        .unwrap_or(start_at))
}

struct Band {
    ymin: f64,
    ymax: f64,
    indices: Vec<usize>,
}

const MAX_BLOCKS: usize = 128;
const MIN_BLOCK_GAP_MM: f64 = 2.4;

impl Project {
    #[cfg(test)]
    pub(super) fn arrange(&mut self, cancel: &Cancellation) -> Result<()> {
        self.arrange_with_blocks(None, cancel)
    }

    pub(super) fn arrange_with_blocks(
        &mut self,
        block_gap_mm: Option<f64>,
        cancel: &Cancellation,
    ) -> Result<()> {
        if self.strokes.is_empty() {
            self.blocks.clear();
            return Ok(());
        }
        let Some(requested_gap) = block_gap_mm else {
            arrange_slice(
                &mut self.strokes,
                self.width_mm,
                self.height_mm,
                [0., self.height_mm],
                cancel,
            )?;
            self.blocks = vec![self.strokes.len()];
            return Ok(());
        };
        let gap = requested_gap.max(MIN_BLOCK_GAP_MM);
        let mut spans: Vec<(usize, f64, f64)> = self
            .strokes
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let (mut ymin, mut ymax) = (f64::INFINITY, f64::NEG_INFINITY);
                for &[_x, y] in &s.pts {
                    ymin = ymin.min(y);
                    ymax = ymax.max(y);
                }
                (i, ymin, ymax)
            })
            .collect();
        spans.sort_by(|a, b| b.2.total_cmp(&a.2).then_with(|| a.0.cmp(&b.0)));
        let mut bands: Vec<Band> = Vec::new();
        for (i, ymin, ymax) in spans {
            if let Some(band) = bands.last_mut()
                && ymax >= band.ymin - gap
            {
                band.ymin = band.ymin.min(ymin);
                band.indices.push(i);
            } else {
                bands.push(Band {
                    ymin,
                    ymax,
                    indices: vec![i],
                });
            }
        }
        while bands.len() > MAX_BLOCKS {
            let merge_at = (0..bands.len() - 1)
                .min_by(|&a, &b| {
                    let ga = bands[a].ymin - bands[a + 1].ymax;
                    let gb = bands[b].ymin - bands[b + 1].ymax;
                    ga.total_cmp(&gb).then_with(|| a.cmp(&b))
                })
                .unwrap();
            let lower = bands.remove(merge_at + 1);
            let upper = &mut bands[merge_at];
            upper.ymin = upper.ymin.min(lower.ymin);
            upper.ymax = upper.ymax.max(lower.ymax);
            upper.indices.extend(lower.indices);
        }
        let mut pool: Vec<Option<Stroke>> = self.strokes.drain(..).map(Some).collect();
        let mut cursor = [0., self.height_mm];
        self.blocks.clear();
        self.blocks.reserve(bands.len());
        for mut band in bands {
            cancel.check()?;
            band.indices.sort_unstable();
            let mut slice: Vec<Stroke> = band
                .indices
                .into_iter()
                .map(|i| pool[i].take().unwrap())
                .collect();
            cursor = arrange_slice(&mut slice, self.width_mm, self.height_mm, cursor, cancel)?;
            self.blocks.push(slice.len());
            self.strokes.extend(slice);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::writerstudio::Kind;

    #[test]
    fn source_tags_follow_geometry_after_reordering() {
        let mut page = Project {
            width_mm: 100.,
            height_mm: 50.,
            strokes: [
                (80., Kind::Centerline),
                (10., Kind::Native),
                (40., Kind::Extra),
            ]
            .map(|(x, kind)| Stroke {
                pts: vec![[x, 45.], [x + 1., 45.]],
                closed: false,
                kind,
                pressure: Vec::new(),
                color: [0, 0, 0],
            })
            .into(),
            blocks: vec![],
            page_meta: None,
        };
        page.arrange(&Cancellation::default()).unwrap();
        assert_eq!(
            page.strokes
                .iter()
                .map(|s| (s.pts[0][0], s.kind.code()))
                .collect::<Vec<_>>(),
            [(10., 'N'), (40., 'E'), (80., 'C')]
        );
        assert_eq!(page.blocks, vec![3]);
    }

    #[test]
    fn nearby_endpoints_stay_in_relative_order_across_bins_and_chains() {
        let strokes =
            [(1., 1.2), (60., 61.), (1.51, 5.), (1.39, 1.4), (2., 3.)].map(|(a, b)| Stroke {
                pts: vec![[a, 1.], [b, 1.]],
                closed: false,
                kind: Kind::Centerline,
                pressure: Vec::new(),
                color: [0, 0, 0],
            });
        let sets = groups(&strokes, &Cancellation::default()).unwrap();
        assert_eq!(sets, vec![vec![0, 2, 3], vec![1], vec![4]]);
    }

    #[test]
    fn bands_keep_vertical_separation_tags_and_block_cap() {
        let mut strokes = Vec::new();
        for band in 0..135 {
            let y = 900. - band as f64 * 5.;
            let kind = match band % 3 {
                0 => Kind::Native,
                1 => Kind::Centerline,
                _ => Kind::Extra,
            };
            strokes.push(Stroke {
                pts: vec![[60., y], [65., y]],
                closed: false,
                kind,
                pressure: Vec::new(),
                color: [0, 0, 0],
            });
            strokes.push(Stroke {
                pts: vec![[10., y], [15., y]],
                closed: false,
                kind,
                pressure: Vec::new(),
                color: [0, 0, 0],
            });
        }
        let mut page = Project {
            width_mm: 100.,
            height_mm: 950.,
            strokes,
            blocks: vec![],
            page_meta: None,
        };
        page.arrange_with_blocks(Some(2.4), &Cancellation::default())
            .unwrap();
        assert_eq!(page.blocks.len(), 128);
        assert_eq!(page.blocks.iter().sum::<usize>(), page.strokes.len());
        let mut offset = 0;
        let mut prev_ymin = f64::INFINITY;
        for &len in &page.blocks {
            let slice = &page.strokes[offset..offset + len];
            offset += len;
            let ymin = slice
                .iter()
                .flat_map(|s| &s.pts)
                .map(|p| p[1])
                .fold(f64::INFINITY, f64::min);
            let ymax = slice
                .iter()
                .flat_map(|s| &s.pts)
                .map(|p| p[1])
                .fold(f64::NEG_INFINITY, f64::max);
            assert!(prev_ymin > ymax + 2.4, "{prev_ymin} vs {ymax}");
            prev_ymin = ymin;
            if len == 2 {
                let mut xs = [slice[0].pts[0][0], slice[1].pts[0][0]];
                if offset == len {
                    assert!(xs[0] < xs[1]);
                }
                xs.sort_by(f64::total_cmp);
                assert_eq!(xs, [10., 60.]);
                assert_eq!(slice[0].kind, slice[1].kind);
            }
        }
    }

    #[test]
    fn adaptive_rows_keep_straddling_characters_together() {
        // Place 4 "三"-like characters straddling the legacy 18 mm row boundary
        // (top-down y = 14.0, 17.5, 21.0 mm) with an intentional bottom bar taller on char 2.
        let height_mm = 60.0;
        let mut strokes = Vec::new();
        for c in 0..4 {
            let x0 = 10.0 + c as f64 * 16.0;
            for bar_y_down in [14.0, 17.5, 21.0] {
                let y = height_mm - bar_y_down;
                strokes.push(Stroke {
                    pts: vec![[x0, y], [x0 + 8.0, y]],
                    closed: false,
                    kind: Kind::Centerline,
                    pressure: Vec::new(),
                    color: [0, 0, 0],
                });
            }
        }
        // Scramble input order to simulate row-major scanning across the page.
        strokes.sort_by(|a, b| {
            b.pts[0][1]
                .total_cmp(&a.pts[0][1])
                .then_with(|| a.pts[0][0].total_cmp(&b.pts[0][0]))
        });
        let mut page = Project {
            width_mm: 100.0,
            height_mm,
            strokes,
            blocks: vec![],
            page_meta: None,
        };
        page.arrange(&Cancellation::default()).unwrap();
        let cells: Vec<usize> = page
            .strokes
            .iter()
            .map(|s| ((s.pts[0][0] - 10.0) / 16.0).round() as usize)
            .collect();
        // Every character must finish all 3 bars consecutively before starting the next.
        assert_eq!(cells, [0, 0, 0, 1, 1, 1, 2, 2, 2, 3, 3, 3]);
        for chunk in page.strokes.chunks_exact(3) {
            let ys: Vec<f64> = chunk.iter().map(|s| height_mm - s.pts[0][1]).collect();
            assert!(
                ys[0] < ys[1] && ys[1] < ys[2],
                "expected top-to-bottom within cell, got {ys:?}"
            );
        }
    }

    #[test]
    fn crossing_horizontal_precedes_vertical_within_cell() {
        // Place a vertical stem whose top starts slightly higher than the horizontal bar
        // (like `十` or `+`). Without the crossing penalty, top-down ordering would pick
        // the vertical stroke first.
        let height_mm = 40.0;
        let vertical = Stroke {
            pts: vec![[20.0, height_mm - 10.0], [20.0, height_mm - 20.0]],
            closed: false,
            kind: Kind::Centerline,
            pressure: Vec::new(),
            color: [0, 0, 0],
        };
        let horizontal = Stroke {
            pts: vec![[15.0, height_mm - 14.5], [25.0, height_mm - 14.5]],
            closed: false,
            kind: Kind::Centerline,
            pressure: Vec::new(),
            color: [0, 0, 0],
        };
        let mut page = Project {
            width_mm: 50.0,
            height_mm,
            strokes: vec![vertical, horizontal],
            blocks: vec![],
            page_meta: None,
        };
        page.arrange(&Cancellation::default()).unwrap();
        let first_dx = (page.strokes[0].pts[1][0] - page.strokes[0].pts[0][0]).abs();
        let first_dy = (page.strokes[0].pts[1][1] - page.strokes[0].pts[0][1]).abs();
        assert!(
            first_dx > first_dy,
            "expected horizontal bar before crossing vertical, got {:?}",
            page.strokes[0].pts
        );
    }

    #[test]
    fn left_right_radicals_finish_left_component_before_right() {
        // Two vertically overlapping radicals inside one 6.7 x 6.0 mm character cell (like `明`/`林`):
        // Left component spans x = 10.0..13.2, right component spans x = 13.5..16.7 (0.3 mm gap <= 0.06*rh).
        // Without left-right splitting, top-down sorting interleaves left and right strokes.
        let h = 40.0;
        let mk = |x0: f64, y0: f64, x1: f64, y1: f64| Stroke {
            pts: vec![[x0, h - y0], [x1, h - y1]],
            closed: false,
            kind: Kind::Centerline,
            pressure: Vec::new(),
            color: [0, 0, 0],
        };
        let strokes = vec![
            mk(13.5, 10.2, 16.7, 10.2), // R1
            mk(10.0, 10.8, 13.2, 10.8), // L1
            mk(13.5, 12.6, 16.7, 12.6), // R2
            mk(10.0, 13.2, 13.2, 13.2), // L2
            mk(13.5, 15.0, 16.7, 15.0), // R3
            mk(10.0, 15.6, 13.2, 15.6), // L3
            mk(10.0, 10.8, 10.0, 16.2), // L vertical stem
            mk(13.5, 10.2, 13.5, 16.2), // R vertical stem
        ];
        let mut page = Project {
            width_mm: 50.0,
            height_mm: h,
            strokes,
            blocks: vec![],
            page_meta: None,
        };
        page.arrange(&Cancellation::default()).unwrap();
        let sides: Vec<char> = page
            .strokes
            .iter()
            .map(|s| if s.pts[0][0] < 13.35 { 'L' } else { 'R' })
            .collect();
        assert_eq!(sides, ['L', 'L', 'L', 'L', 'R', 'R', 'R', 'R']);
    }

    #[test]
    fn canopy_and_base_radicals_wrap_left_right_core_in_human_order() {
        // Character cell (10..18, 10..18) with top canopy, left-right inner core, and bottom base.
        let h = 40.0;
        let mk = |x0: f64, y0: f64, x1: f64, y1: f64| Stroke {
            pts: vec![[x0, h - y0], [x1, h - y1]],
            closed: false,
            kind: Kind::Centerline,
            pressure: Vec::new(),
            color: [0, 0, 0],
        };
        let strokes = vec![
            mk(10.0, 17.8, 18.0, 17.8), // base
            mk(15.0, 13.2, 17.0, 13.2), // core R1
            mk(11.0, 13.6, 13.0, 13.6), // core L1
            mk(15.0, 15.0, 17.0, 15.0), // core R2
            mk(11.0, 15.4, 13.0, 15.4), // core L2
            mk(10.0, 10.2, 18.0, 10.2), // canopy
        ];
        let mut page = Project {
            width_mm: 50.0,
            height_mm: h,
            strokes,
            blocks: vec![],
            page_meta: None,
        };
        page.arrange(&Cancellation::default()).unwrap();
        let tags: Vec<&str> = page
            .strokes
            .iter()
            .map(|s| {
                let y = h - s.pts[0][1];
                if y < 11.0 {
                    "T"
                } else if y > 17.0 {
                    "B"
                } else if s.pts[0][0] < 14.0 {
                    "L"
                } else {
                    "R"
                }
            })
            .collect();
        assert_eq!(tags, ["T", "L", "L", "R", "R", "B"]);
    }

    #[test]
    fn inline_fraction_bar_stays_in_reading_order_within_row() {
        // A 20 mm inline fraction bar between left text (x=10) and right text (x=60)
        // on a 148 mm A5 sheet must NOT be hoisted before the left text as an upper_rule.
        let h = 60.0;
        let mk = |x0: f64, y0: f64, x1: f64, y1: f64| Stroke {
            pts: vec![[x0, h - y0], [x1, h - y1]],
            closed: false,
            kind: Kind::Native,
            pressure: Vec::new(),
            color: [0, 0, 0],
        };
        let strokes = vec![
            mk(60.0, 20.0, 62.0, 22.0), // right glyph
            mk(25.0, 20.0, 45.0, 20.0), // 20 mm inline fraction bar
            mk(10.0, 20.0, 12.0, 22.0), // left glyph
        ];
        let mut page = Project {
            width_mm: 148.0,
            height_mm: h,
            strokes,
            blocks: vec![],
            page_meta: None,
        };
        page.arrange(&Cancellation::default()).unwrap();
        let xs: Vec<f64> = page.strokes.iter().map(|s| s.pts[0][0]).collect();
        assert_eq!(xs, [10.0, 25.0, 60.0]);
    }
}
