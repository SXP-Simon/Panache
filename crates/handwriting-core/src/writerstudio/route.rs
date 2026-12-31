//! WriterStudio's document exporter uses reading order. It merges nearby
//! endpoints within one object, then visits the resulting chains in file order.
use super::{Kind, Project, Stroke};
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
// Bucket endpoints on a 0.21 mm grid and check exact Euclidean distance <= 0.205 mm
// so adjacent radicals separated by 0.22..0.59 mm are not falsely bundled together.
fn groups(strokes: &[Stroke], cancel: &Cancellation) -> Result<Vec<Vec<usize>>> {
    const CELL: f64 = 0.21;
    const MERGE_TOL_MM: f64 = 0.205;
    let mut parents: Vec<_> = (0..strokes.len()).collect();
    let mut cells: HashMap<(i32, i32), Vec<(usize, Point)>> = HashMap::new();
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
        for pt @ [x, y] in [s.pts[0], *s.pts.last().unwrap()] {
            let (u, v) = ((x / CELL).floor() as i32, (y / CELL).floor() as i32);
            for a in u.saturating_sub(1)..=u.saturating_add(1) {
                for b in v.saturating_sub(1)..=v.saturating_add(1) {
                    if let Some(bucket) = cells.get(&(a, b)) {
                        for &(other, other_pt) in bucket {
                            let p = root(&mut parents, other);
                            let q = root(&mut parents, i);
                            if p != q && distance(pt, other_pt) <= MERGE_TOL_MM {
                                parents[p.max(q)] = p.min(q);
                            }
                        }
                    }
                }
            }
            cells.entry((u, v)).or_default().push((i, pt));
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

    fn cx(&self) -> f64 {
        0.5 * (self.left + self.right)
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

fn mark_canonical(slices: &[&[BatchBox]], strokes: &[Stroke], flag: &mut bool) {
    if !*flag
        && slices
            .iter()
            .flat_map(|s| s.iter())
            .flat_map(|b| &b.indices)
            .any(|&i| strokes[i].kind == Kind::Centerline)
    {
        *flag = true;
    }
}

fn find_symmetric_middle(
    slice: &[BatchBox],
    c_left: f64,
    c_top: f64,
    cw: f64,
    ch: f64,
) -> Option<(usize, Vec<usize>, Vec<usize>)> {
    let mut m_candidates = slice.iter().enumerate().filter(|(_, m)| {
        let mcx = 0.5 * (m.left + m.right);
        m.h() >= 0.68 * ch
            && m.w() <= 0.36 * cw
            && m.top <= c_top + 0.22 * ch
            && (c_left + 0.34 * cw..=c_left + 0.66 * cw).contains(&mcx)
    });
    let (Some((m_idx, _)), None) = (m_candidates.next(), m_candidates.next()) else {
        return None;
    };
    let m_left = slice[m_idx].left;
    let m_right = slice[m_idx].right;
    let m_top = slice[m_idx].top;
    let mut left_wing = Vec::new();
    let mut right_wing = Vec::new();
    for (i, b) in slice.iter().enumerate() {
        if i == m_idx {
            continue;
        }
        if b.top < m_top + 0.08 * ch || b.h() > 0.78 * ch {
            return None;
        }
        if b.right <= m_left + 0.14 * cw {
            left_wing.push(i);
        } else if b.left >= m_right - 0.14 * cw {
            right_wing.push(i);
        } else {
            return None;
        }
    }
    if !left_wing.is_empty()
        && !right_wing.is_empty()
        && left_wing.len() <= 2
        && right_wing.len() <= 2
    {
        let lw_top = left_wing
            .iter()
            .map(|&i| slice[i].top)
            .fold(f64::INFINITY, f64::min);
        let lw_bot = left_wing
            .iter()
            .map(|&i| slice[i].bottom)
            .fold(f64::NEG_INFINITY, f64::max);
        let lw_max_right = left_wing
            .iter()
            .map(|&i| slice[i].right)
            .fold(f64::NEG_INFINITY, f64::max);
        let rw_top = right_wing
            .iter()
            .map(|&i| slice[i].top)
            .fold(f64::INFINITY, f64::min);
        let rw_bot = right_wing
            .iter()
            .map(|&i| slice[i].bottom)
            .fold(f64::NEG_INFINITY, f64::max);
        let rw_min_left = right_wing
            .iter()
            .map(|&i| slice[i].left)
            .fold(f64::INFINITY, f64::min);
        if lw_bot - lw_top <= 0.78 * ch
            && rw_bot - rw_top <= 0.78 * ch
            && m_left - lw_max_right <= 0.28 * cw
            && rw_min_left - m_right <= 0.28 * cw
        {
            Some((m_idx, left_wing, right_wing))
        } else {
            None
        }
    } else {
        None
    }
}

fn emit_cell_order(
    cell: Vec<BatchBox>,
    strokes: &[Stroke],
    height_mm: f64,
    cursor: &mut Point,
    order: &mut Vec<usize>,
    cell_canonical: &mut bool,
) {
    emit_cell_recursive(cell, strokes, height_mm, cursor, order, 0, cell_canonical);
}

fn stroke_box_down(s: &Stroke, height_mm: f64) -> (f64, f64, f64, f64) {
    let (mut l, mut t, mut r, mut b) = (
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    );
    for &[x, y] in &s.pts {
        let yd = height_mm - y;
        l = l.min(x);
        r = r.max(x);
        t = t.min(yd);
        b = b.max(yd);
    }
    (l, t, r, b)
}

fn insert_stub_after_nearest_core(cell: &[BatchBox], seq: &mut Vec<usize>, st_id: usize) {
    if seq.is_empty() {
        seq.push(st_id);
        return;
    }
    let sb = &cell[st_id];
    let (sx, sy) = (sb.cx(), sb.cy());
    let best_pos = seq
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| {
            let dist2 = |ci: usize| {
                let cb = &cell[ci];
                let px = sx.clamp(cb.left, cb.right);
                let py = sy.clamp(cb.top, cb.bottom);
                (sx - px).powi(2) + (sy - py).powi(2)
            };
            dist2(**a).total_cmp(&dist2(**b))
        })
        .map(|(pos, _)| pos)
        .unwrap_or(seq.len() - 1);
    seq.insert(best_pos + 1, st_id);
}

fn emit_cell_recursive(
    mut cell: Vec<BatchBox>,
    strokes: &[Stroke],
    height_mm: f64,
    cursor: &mut Point,
    order: &mut Vec<usize>,
    depth: usize,
    cell_canonical: &mut bool,
) {
    // 0a. Single-body crossing hook characters (`力`: 先横折钩后撇; `九`: 先撇后横折弯钩).
    // Handles both 2-batch and split 3-batch (`力` split `撇` / `九` split `横左段`) forms.
    if depth < 6 && (2..=3).contains(&cell.len()) {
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
        if cw >= 2.0 && ch >= 2.0 {
            let b_start = |b: &BatchBox| -> [f64; 2] {
                let p = strokes[b.indices[0]].pts[0];
                [p[0], height_mm - p[1]]
            };
            let b_end = |b: &BatchBox| -> [f64; 2] {
                let p = *strokes[*b.indices.last().unwrap()].pts.last().unwrap();
                [p[0], height_mm - p[1]]
            };

            // 0a-1. `力`: `横折钩` (top-left -> top-right turn -> down-left hook) before `撇`.
            let mut li_hooks = cell.iter().enumerate().filter(|(_, b)| {
                let p0 = b_start(b);
                let p1 = b_end(b);
                let visits_ur =
                    b.indices.iter().flat_map(|&i| &strokes[i].pts).any(|p| {
                        p[0] >= c_right - 0.08 * cw && height_mm - p[1] <= b.top + 0.20 * ch
                    });
                b.left <= c_left + 0.24 * cw
                    && b.right >= c_right - 0.06 * cw
                    && b.w() >= 0.72 * cw
                    && b.top >= c_top + 0.14 * ch
                    && b.top <= c_top + 0.42 * ch
                    && b.bottom >= c_top + 0.74 * ch
                    && b.h() >= 0.52 * ch
                    && p0[0] <= b.left + 0.12 * cw
                    && p0[1] <= b.top + 0.12 * ch
                    && visits_ur
                    && p1[0] <= c_right - 0.18 * cw
                    && p1[1] >= c_top + 0.68 * ch
            });
            if let (Some((hook_idx, _)), None) = (li_hooks.next(), li_hooks.next()) {
                let hook_top = cell[hook_idx].top;
                let mut pie_ok = true;
                let mut p_left = f64::INFINITY;
                let mut p_top = f64::INFINITY;
                let mut p_right = f64::NEG_INFINITY;
                let mut p_bottom = f64::NEG_INFINITY;
                for (i, b) in cell.iter().enumerate() {
                    if i == hook_idx {
                        continue;
                    }
                    let p0 = b_start(b);
                    let p1 = b_end(b);
                    if p1[1] <= p0[1] + 0.15 * ch || p1[0] > p0[0] + 0.06 * cw {
                        pie_ok = false;
                        break;
                    }
                    p_left = p_left.min(b.left);
                    p_top = p_top.min(b.top);
                    p_right = p_right.max(b.right);
                    p_bottom = p_bottom.max(b.bottom);
                }
                if pie_ok
                    && p_top <= c_top + 0.05 * ch
                    && p_top + 0.12 * ch <= hook_top
                    && p_left <= c_left + 0.08 * ch.min(cw)
                    && p_bottom >= c_top + 0.85 * ch
                    && p_right <= c_left + 0.72 * cw
                {
                    mark_canonical(&[&cell], strokes, cell_canonical);
                    let mut slots: Vec<Option<BatchBox>> = cell.into_iter().map(Some).collect();
                    let hook = slots[hook_idx].take().unwrap();
                    let mut pies: Vec<BatchBox> = slots.into_iter().flatten().collect();
                    pies.sort_by(|a, b| a.top.total_cmp(&b.top));
                    emit_cell_flat(vec![hook], strokes, cursor, order);
                    for pie in pies {
                        emit_cell_flat(vec![pie], strokes, cursor, order);
                    }
                    return;
                }
            }

            // 0a-1b. `力` with `横折钩` split across `撇` into `h_left` + `right_hook`.
            let mut li_pies = cell.iter().enumerate().filter(|(_, b)| {
                let p0 = b_start(b);
                let p1 = b_end(b);
                b.left <= c_left + 0.08 * cw
                    && b.top <= c_top + 0.06 * ch
                    && b.bottom >= c_top + 0.85 * ch
                    && b.right <= c_left + 0.65 * cw
                    && p0[0] >= c_left + 0.25 * cw
                    && p0[1] <= c_top + 0.10 * ch
                    && p1[0] <= c_left + 0.12 * cw
                    && p1[1] >= c_top + 0.85 * ch
            });
            if let (Some((pie_idx, _)), None) = (li_pies.next(), li_pies.next()) {
                let pie_left = cell[pie_idx].left;
                let pie_top = cell[pie_idx].top;
                let pie_right = cell[pie_idx].right;
                let diag = cw.hypot(ch);
                let is_li_h_left = |l: f64, t: f64, r: f64, b: f64, p0: [f64; 2], p1: [f64; 2]| {
                    l <= c_left + 0.24 * cw
                        && r <= pie_right + 0.08 * cw
                        && (b - t) <= 0.14 * ch
                        && t >= c_top + 0.14 * ch
                        && b <= c_top + 0.50 * ch
                        && pie_top + 0.10 * ch <= t
                        && p1[0] > p0[0] + 0.15 * cw
                };
                let is_li_right_hook = |l: f64,
                                        t: f64,
                                        r: f64,
                                        b: f64,
                                        p0: [f64; 2],
                                        p1: [f64; 2],
                                        visits_ur: bool| {
                    l >= pie_left
                        && l >= pie_right - 0.25 * cw
                        && r >= c_right - 0.06 * cw
                        && t >= c_top + 0.14 * ch
                        && b >= c_top + 0.72 * ch
                        && p0[1] <= c_top + 0.55 * ch
                        && visits_ur
                        && p1[0] <= c_right - 0.18 * cw
                        && p1[1] >= c_top + 0.68 * ch
                };
                #[allow(clippy::too_many_arguments)]
                let is_li_pair = |hl_box: (f64, f64, f64, f64),
                                  hl_p0: [f64; 2],
                                  hl_p1: [f64; 2],
                                  hk_box: (f64, f64, f64, f64),
                                  hk_p0: [f64; 2],
                                  hk_p1: [f64; 2],
                                  visits_ur: bool| {
                    is_li_h_left(hl_box.0, hl_box.1, hl_box.2, hl_box.3, hl_p0, hl_p1)
                        && is_li_right_hook(
                            hk_box.0, hk_box.1, hk_box.2, hk_box.3, hk_p0, hk_p1, visits_ur,
                        )
                        && (hk_p0[0] - hl_p1[0]).hypot(hk_p0[1] - hl_p1[1]) <= 0.18 * diag
                };
                let others: Vec<usize> = (0..cell.len()).filter(|&i| i != pie_idx).collect();
                if others.len() == 2 {
                    let (a, b) = (others[0], others[1]);
                    let all_centerline = cell[a]
                        .indices
                        .iter()
                        .chain(&cell[b].indices)
                        .chain(&cell[pie_idx].indices)
                        .all(|&i| strokes[i].kind == Kind::Centerline);
                    let check_pair = |hl_i: usize, hk_i: usize| -> bool {
                        if !all_centerline {
                            return false;
                        }
                        let hl = &cell[hl_i];
                        let hk = &cell[hk_i];
                        let visits_ur = hk
                            .indices
                            .iter()
                            .flat_map(|&i| strokes[i].pts.iter().copied())
                            .map(|p| [p[0], height_mm - p[1]])
                            .any(|p| p[0] >= c_right - 0.08 * cw && p[1] <= hk.top + 0.22 * ch);
                        is_li_pair(
                            (hl.left, hl.top, hl.right, hl.bottom),
                            b_start(hl),
                            b_end(hl),
                            (hk.left, hk.top, hk.right, hk.bottom),
                            b_start(hk),
                            b_end(hk),
                            visits_ur,
                        )
                    };
                    let pair = if check_pair(a, b) {
                        Some((a, b))
                    } else if check_pair(b, a) {
                        Some((b, a))
                    } else {
                        None
                    };
                    if let Some((hl_idx, hk_idx)) = pair {
                        mark_canonical(&[&cell], strokes, cell_canonical);
                        let mut slots: Vec<Option<BatchBox>> = cell.into_iter().map(Some).collect();
                        let hl = slots[hl_idx].take().unwrap();
                        let hk = slots[hk_idx].take().unwrap();
                        let pie = slots[pie_idx].take().unwrap();
                        emit_cell_flat(vec![hl], strokes, cursor, order);
                        emit_cell_flat(vec![hk], strokes, cursor, order);
                        emit_cell_flat(vec![pie], strokes, cursor, order);
                        return;
                    }
                } else if others.len() == 1 && cell[others[0]].indices.len() == 2 {
                    let [i0, i1] = [cell[others[0]].indices[0], cell[others[0]].indices[1]];
                    let s0 = &strokes[i0];
                    let s1 = &strokes[i1];
                    let safe_gap = s0.kind == Kind::Centerline
                        && s1.kind == Kind::Centerline
                        && cell[pie_idx]
                            .indices
                            .iter()
                            .all(|&i| strokes[i].kind == Kind::Centerline)
                        && [s0.pts[0], *s0.pts.last().unwrap()].iter().all(|&a| {
                            [s1.pts[0], *s1.pts.last().unwrap()]
                                .iter()
                                .all(|&b| distance(a, b) > 0.205)
                        });
                    if safe_gap {
                        let check_s = |hl_i: usize, hk_i: usize| -> bool {
                            let hl = &strokes[hl_i];
                            let hk = &strokes[hk_i];
                            let (l0, t0, r0, b0) = stroke_box_down(hl, height_mm);
                            let (l1, t1, r1, b1) = stroke_box_down(hk, height_mm);
                            let hl_p0 = [hl.pts[0][0], height_mm - hl.pts[0][1]];
                            let hl_p1 = [
                                hl.pts.last().unwrap()[0],
                                height_mm - hl.pts.last().unwrap()[1],
                            ];
                            let hk_p0 = [hk.pts[0][0], height_mm - hk.pts[0][1]];
                            let hk_p1 = [
                                hk.pts.last().unwrap()[0],
                                height_mm - hk.pts.last().unwrap()[1],
                            ];
                            let visits_ur = hk
                                .pts
                                .iter()
                                .map(|p| [p[0], height_mm - p[1]])
                                .any(|p| p[0] >= c_right - 0.08 * cw && p[1] <= t1 + 0.22 * ch);
                            is_li_pair(
                                (l0, t0, r0, b0),
                                hl_p0,
                                hl_p1,
                                (l1, t1, r1, b1),
                                hk_p0,
                                hk_p1,
                                visits_ur,
                            )
                        };
                        let pair = if check_s(i0, i1) {
                            Some((i0, i1))
                        } else if check_s(i1, i0) {
                            Some((i1, i0))
                        } else {
                            None
                        };
                        if let Some((hl_s, hk_s)) = pair {
                            mark_canonical(&[&cell], strokes, cell_canonical);
                            let mut slots: Vec<Option<BatchBox>> =
                                cell.into_iter().map(Some).collect();
                            let pie = slots[pie_idx].take().unwrap();
                            order.push(hl_s);
                            order.push(hk_s);
                            *cursor = *strokes[hk_s].pts.last().unwrap();
                            emit_cell_flat(vec![pie], strokes, cursor, order);
                            return;
                        }
                    }
                }
            }

            // 0a-2. `九`: tall `撇` before `横折弯钩` (handles 2-batch and 3-batch split `横左段`).
            let mut jiu_pies = cell.iter().enumerate().filter(|(_, b)| {
                let p0 = b_start(b);
                let p1 = b_end(b);
                b.left <= c_left + 0.08 * cw
                    && b.top <= c_top + 0.06 * ch
                    && b.bottom >= c_top + 0.88 * ch
                    && b.right <= c_left + 0.60 * cw
                    && p0[0] >= c_left + 0.25 * cw
                    && p0[1] <= c_top + 0.10 * ch
                    && p1[0] <= c_left + 0.12 * cw
                    && p1[1] >= c_top + 0.88 * ch
            });
            if let (Some((pie_idx, _)), None) = (jiu_pies.next(), jiu_pies.next()) {
                let pie_right = cell[pie_idx].right;
                let others: Vec<usize> = (0..cell.len()).filter(|&i| i != pie_idx).collect();
                if others.len() == 1 {
                    let cb = &cell[others[0]];
                    if cb.indices.len() == 2 {
                        let [i0, i1] = [cb.indices[0], cb.indices[1]];
                        let s0 = &strokes[i0];
                        let s1 = &strokes[i1];
                        let safe_gap = s0.kind == Kind::Centerline
                            && s1.kind == Kind::Centerline
                            && [s0.pts[0], *s0.pts.last().unwrap()].iter().all(|&a| {
                                [s1.pts[0], *s1.pts.last().unwrap()]
                                    .iter()
                                    .all(|&b| distance(a, b) > 0.205)
                            });
                        if safe_gap {
                            let (l0, t0, r0, b0) = stroke_box_down(s0, height_mm);
                            let (l1, t1, r1, b1) = stroke_box_down(s1, height_mm);
                            let s0_start = [s0.pts[0][0], height_mm - s0.pts[0][1]];
                            let s0_end = [
                                s0.pts.last().unwrap()[0],
                                height_mm - s0.pts.last().unwrap()[1],
                            ];
                            let s1_start = [s1.pts[0][0], height_mm - s1.pts[0][1]];
                            let s1_end = [
                                s1.pts.last().unwrap()[0],
                                height_mm - s1.pts.last().unwrap()[1],
                            ];
                            let i1_is_h_left = l1 <= c_left + 0.20 * cw
                                && r1 <= pie_right + 0.08 * cw
                                && (b1 - t1) <= 0.12 * ch
                                && t1 >= c_top + 0.20 * ch
                                && b1 <= c_top + 0.50 * ch
                                && s1_end[0] > s1_start[0] + 0.18 * cw;
                            let i0_is_curve = l0 >= pie_right - 0.12 * cw
                                && r0 >= c_right - 0.06 * cw
                                && t0 >= c_top + 0.20 * ch
                                && b0 >= c_top + 0.82 * ch
                                && s0_end[0] >= c_right - 0.10 * cw;
                            if i1_is_h_left
                                && i0_is_curve
                                && (s0_start[0] - s1_end[0]).hypot(s0_start[1] - s1_end[1])
                                    <= 0.16 * cw.hypot(ch)
                            {
                                mark_canonical(&[&cell], strokes, cell_canonical);
                                let mut slots: Vec<Option<BatchBox>> =
                                    cell.into_iter().map(Some).collect();
                                let pie = slots[pie_idx].take().unwrap();
                                emit_cell_flat(vec![pie], strokes, cursor, order);
                                order.push(i1);
                                order.push(i0);
                                *cursor = *strokes[i0].pts.last().unwrap();
                                return;
                            }
                        }
                    }
                    let p1 = b_end(cb);
                    if cb.left <= c_left + 0.20 * cw
                        && cb.right >= c_right - 0.06 * cw
                        && cb.top >= c_top + 0.18 * ch
                        && cb.bottom >= c_top + 0.82 * ch
                        && p1[0] >= c_right - 0.10 * cw
                    {
                        mark_canonical(&[&cell], strokes, cell_canonical);
                        let mut slots: Vec<Option<BatchBox>> = cell.into_iter().map(Some).collect();
                        let pie = slots[pie_idx].take().unwrap();
                        let curve = slots[others[0]].take().unwrap();
                        emit_cell_flat(vec![pie], strokes, cursor, order);
                        emit_cell_flat(vec![curve], strokes, cursor, order);
                        return;
                    }
                } else if others.len() == 2 {
                    let diag = cw.hypot(ch);
                    let is_h_left = |b: &BatchBox| {
                        let p0 = b_start(b);
                        let p1 = b_end(b);
                        b.left <= c_left + 0.20 * cw
                            && b.right <= pie_right + 0.08 * cw
                            && b.h() <= 0.12 * ch
                            && b.top >= c_top + 0.20 * ch
                            && b.bottom <= c_top + 0.50 * ch
                            && p1[0] > p0[0] + 0.18 * cw
                    };
                    let is_curve = |b: &BatchBox| {
                        let p1 = b_end(b);
                        b.left >= pie_right - 0.12 * cw
                            && b.right >= c_right - 0.06 * cw
                            && b.top >= c_top + 0.20 * ch
                            && b.bottom >= c_top + 0.82 * ch
                            && p1[0] >= c_right - 0.10 * cw
                    };
                    let (a, b) = (others[0], others[1]);
                    let pair = if is_h_left(&cell[a]) && is_curve(&cell[b]) {
                        Some((a, b))
                    } else if is_h_left(&cell[b]) && is_curve(&cell[a]) {
                        Some((b, a))
                    } else {
                        None
                    };
                    if let Some((hl_idx, cv_idx)) = pair {
                        let hl_end = b_end(&cell[hl_idx]);
                        let cv_start = b_start(&cell[cv_idx]);
                        if (cv_start[0] - hl_end[0]).hypot(cv_start[1] - hl_end[1]) <= 0.16 * diag {
                            mark_canonical(&[&cell], strokes, cell_canonical);
                            let mut slots: Vec<Option<BatchBox>> =
                                cell.into_iter().map(Some).collect();
                            let pie = slots[pie_idx].take().unwrap();
                            let hl = slots[hl_idx].take().unwrap();
                            let curve = slots[cv_idx].take().unwrap();
                            emit_cell_flat(vec![pie], strokes, cursor, order);
                            emit_cell_flat(vec![hl], strokes, cursor, order);
                            emit_cell_flat(vec![curve], strokes, cursor, order);
                            return;
                        }
                    }
                }
            }
        }
    }

    // 0a-3 (`女`/`女字旁`/`女字底`: 撇点 ㄑ -> 撇 丿 -> [微碎笔] -> 横/提 一) and
    // 0a-4 (`子`/`子字旁`/`子字底`: 横撇 乛 -> 弯钩 亅 -> [微碎笔] -> 横/提 一).
    // Both write their crossing waist horizontal bar or upward `提` LAST, overriding
    // `emit_cell_flat`'s "先横后竖" heuristic and setting `cell_canonical` so narrow
    // sub-cells (e.g. `好` split by `CharCell`) never fall back to raster interleaving.
    if depth < 6 && (2..=9).contains(&cell.len()) {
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
        let all_centerline = cell.iter().all(|b| {
            b.indices
                .iter()
                .any(|&i| strokes[i].kind == Kind::Centerline)
        });
        if cw >= 1.4 && ch >= 1.8 && ch >= 0.38 * cw && all_centerline {
            let p_start = |b: &BatchBox| -> [f64; 2] {
                let idx = b
                    .indices
                    .iter()
                    .copied()
                    .find(|&i| strokes[i].kind != Kind::Extra)
                    .unwrap_or(b.indices[0]);
                let p = strokes[idx].pts[0];
                [p[0], height_mm - p[1]]
            };
            let p_end = |b: &BatchBox| -> [f64; 2] {
                let idx = b
                    .indices
                    .iter()
                    .copied()
                    .rfind(|&i| strokes[i].kind != Kind::Extra)
                    .unwrap_or(*b.indices.last().unwrap());
                let p = *strokes[idx].pts.last().unwrap();
                [p[0], height_mm - p[1]]
            };

            // 0a-3. `女` / `女字旁` / `女字底`: `撇点 ㄑ -> 撇 丿 -> [微碎笔] -> 横/提 一`.
            if (3..=7).contains(&cell.len()) {
                let stub_ids: Vec<usize> = cell
                    .iter()
                    .enumerate()
                    .filter(|&(_, b)| {
                        b.w() <= 0.10 * cw
                            && b.h() <= 0.10 * ch
                            && b.top >= c_top + 0.18 * ch
                            && b.bottom <= c_top + 0.72 * ch
                    })
                    .map(|(i, _)| i)
                    .collect();
                if stub_ids.len() <= 1 {
                    let mut bar_ids: Vec<usize> = cell
                        .iter()
                        .enumerate()
                        .filter(|&(i, b)| {
                            if stub_ids.contains(&i) {
                                return false;
                            }
                            let p0 = p_start(b);
                            let p1 = p_end(b);
                            b.top >= c_top + 0.12 * ch
                                && b.bottom <= c_top + 0.64 * ch
                                && b.h() <= 0.28 * ch
                                && b.w() >= 0.14 * cw
                                && b.w() >= b.h() * 1.4
                                && p1[0] >= p0[0] + 0.12 * cw
                                && p1[1] <= p0[1] + 0.18 * ch
                                && p0[1] - p1[1] <= 0.26 * ch
                        })
                        .map(|(i, _)| i)
                        .collect();
                    bar_ids.sort_by(|&a, &b| cell[a].left.total_cmp(&cell[b].left));
                    let bar_ok = if (1..=2).contains(&bar_ids.len()) {
                        let b_min_l = bar_ids
                            .iter()
                            .map(|&i| cell[i].left)
                            .fold(f64::INFINITY, f64::min);
                        let b_max_r = bar_ids
                            .iter()
                            .map(|&i| cell[i].right)
                            .fold(f64::NEG_INFINITY, f64::max);
                        let b_min_t = bar_ids
                            .iter()
                            .map(|&i| cell[i].top)
                            .fold(f64::INFINITY, f64::min);
                        let b_max_b = bar_ids
                            .iter()
                            .map(|&i| cell[i].bottom)
                            .fold(f64::NEG_INFINITY, f64::max);
                        let split_ok = bar_ids.len() == 1
                            || cell[bar_ids[1]].left >= cell[bar_ids[0]].right - 0.08 * cw;
                        b_min_l <= c_left + 0.08 * cw
                            && b_max_r >= c_right - 0.14 * cw
                            && b_max_r - b_min_l >= 0.76 * cw
                            && b_max_b - b_min_t <= 0.28 * ch
                            && split_ok
                    } else {
                        false
                    };
                    if bar_ok {
                        let mut pie_ids: Vec<usize> = cell
                            .iter()
                            .enumerate()
                            .filter(|&(i, b)| {
                                if stub_ids.contains(&i) || bar_ids.contains(&i) {
                                    return false;
                                }
                                let p0 = p_start(b);
                                let p1 = p_end(b);
                                b.top >= c_top + 0.14 * ch
                                    && p1[0] <= p0[0] - 0.06 * cw
                                    && p1[1] >= p0[1] + 0.12 * ch
                                    && p1[0] <= b.left + 0.12 * cw
                            })
                            .map(|(i, _)| i)
                            .collect();
                        pie_ids.sort_by(|&a, &b| cell[a].top.total_cmp(&cell[b].top));
                        let (pie_ok, pie_min_top) = if (1..=2).contains(&pie_ids.len()) {
                            let p_min_t = pie_ids
                                .iter()
                                .map(|&i| cell[i].top)
                                .fold(f64::INFINITY, f64::min);
                            let p_max_b = pie_ids
                                .iter()
                                .map(|&i| cell[i].bottom)
                                .fold(f64::NEG_INFINITY, f64::max);
                            let p_min_l = pie_ids
                                .iter()
                                .map(|&i| cell[i].left)
                                .fold(f64::INFINITY, f64::min);
                            let p_max_r = pie_ids
                                .iter()
                                .map(|&i| cell[i].right)
                                .fold(f64::NEG_INFINITY, f64::max);
                            let ok = p_min_t >= c_top + 0.14 * ch
                                && p_min_t <= c_top + 0.56 * ch
                                && p_max_b >= c_top + 0.85 * ch
                                && p_min_l <= c_left + 0.18 * cw
                                && p_max_r >= c_left + 0.52 * cw;
                            (ok, p_min_t)
                        } else {
                            (false, f64::INFINITY)
                        };
                        if pie_ok {
                            let mut pd_ids: Vec<usize> = (0..cell.len())
                                .filter(|i| {
                                    !stub_ids.contains(i)
                                        && !bar_ids.contains(i)
                                        && !pie_ids.contains(i)
                                })
                                .collect();
                            pd_ids.sort_by(|&a, &b| cell[a].top.total_cmp(&cell[b].top));
                            let pd_ok = if (1..=3).contains(&pd_ids.len()) {
                                let pd_min_t = pd_ids
                                    .iter()
                                    .map(|&i| cell[i].top)
                                    .fold(f64::INFINITY, f64::min);
                                let pd_max_b = pd_ids
                                    .iter()
                                    .map(|&i| cell[i].bottom)
                                    .fold(f64::NEG_INFINITY, f64::max);
                                let pd_max_r = pd_ids
                                    .iter()
                                    .map(|&i| cell[i].right)
                                    .fold(f64::NEG_INFINITY, f64::max);
                                let base_ok = pd_min_t <= c_top + 0.08 * ch
                                    && pd_min_t + 0.10 * ch <= pie_min_top
                                    && pd_max_b >= c_top + 0.76 * ch
                                    && pd_max_r >= c_left + 0.56 * cw
                                    && pd_ids.iter().all(|&i| cell[i].h() >= 0.12 * ch);
                                if !base_ok {
                                    false
                                } else if pd_ids.len() == 1 {
                                    let b = &cell[pd_ids[0]];
                                    let p0 = p_start(b);
                                    let p1 = p_end(b);
                                    let min_pt_x = b
                                        .indices
                                        .iter()
                                        .filter(|&&idx| strokes[idx].kind != Kind::Extra)
                                        .flat_map(|&idx| &strokes[idx].pts)
                                        .map(|p| p[0])
                                        .fold(f64::INFINITY, f64::min);
                                    p0[1] <= c_top + 0.10 * ch
                                        && (c_left + 0.12 * cw..=c_left + 0.68 * cw)
                                            .contains(&p0[0])
                                        && p1[1] >= c_top + 0.74 * ch
                                        && min_pt_x <= p0[0] + 0.02 * cw
                                        && p1[0] >= min_pt_x + 0.14 * cw
                                } else if pd_ids.len() == 2 {
                                    let bu = &cell[pd_ids[0]];
                                    let bl = &cell[pd_ids[1]];
                                    let pu0 = p_start(bu);
                                    let pu1 = p_end(bu);
                                    let pl0 = p_start(bl);
                                    let pl1 = p_end(bl);
                                    bu.top <= c_top + 0.08 * ch
                                        && bu.bottom >= c_top + 0.22 * ch
                                        && bu.bottom <= c_top + 0.88 * ch
                                        && pu1[1] >= pu0[1] + 0.18 * ch
                                        && bl.top >= c_top + 0.24 * ch
                                        && bl.top >= bu.bottom - 0.08 * ch
                                        && bl.bottom >= c_top + 0.76 * ch
                                        && pl1[0] >= pl0[0] + 0.12 * cw
                                        && pl1[1] >= pl0[1] + 0.08 * ch
                                } else {
                                    let bu = &cell[pd_ids[0]];
                                    let bm = &cell[pd_ids[1]];
                                    let bl = &cell[pd_ids[2]];
                                    let pu0 = p_start(bu);
                                    let pu1 = p_end(bu);
                                    let pm0 = p_start(bm);
                                    let pm1 = p_end(bm);
                                    let pl0 = p_start(bl);
                                    let pl1 = p_end(bl);
                                    bu.top <= c_top + 0.08 * ch
                                        && bu.bottom <= c_top + 0.66 * ch
                                        && pu1[1] >= pu0[1] + 0.10 * ch
                                        && bm.top >= bu.bottom - 0.10 * ch
                                        && bm.bottom <= c_top + 0.90 * ch
                                        && pm1[1] >= pm0[1] + 0.08 * ch
                                        && bl.top >= bm.bottom - 0.10 * ch
                                        && bl.bottom >= c_top + 0.76 * ch
                                        && pl1[0] >= pl0[0] + 0.12 * cw
                                        && pl1[1] >= pl0[1] + 0.08 * ch
                                }
                            } else {
                                false
                            };
                            if pd_ok {
                                let mut ordered_stubs = stub_ids;
                                ordered_stubs.sort_by(|&a, &b| cell[a].top.total_cmp(&cell[b].top));
                                let mut slots: Vec<Option<BatchBox>> =
                                    cell.into_iter().map(Some).collect();
                                let pd_boxes: Vec<BatchBox> = pd_ids
                                    .into_iter()
                                    .map(|i| slots[i].take().unwrap())
                                    .collect();
                                let pie_boxes: Vec<BatchBox> = pie_ids
                                    .into_iter()
                                    .map(|i| slots[i].take().unwrap())
                                    .collect();
                                let stub_boxes: Vec<BatchBox> = ordered_stubs
                                    .into_iter()
                                    .map(|i| slots[i].take().unwrap())
                                    .collect();
                                let bar_boxes: Vec<BatchBox> = bar_ids
                                    .into_iter()
                                    .map(|i| slots[i].take().unwrap())
                                    .collect();
                                mark_canonical(
                                    &[&pd_boxes, &pie_boxes, &stub_boxes, &bar_boxes],
                                    strokes,
                                    cell_canonical,
                                );
                                for batch in pd_boxes
                                    .into_iter()
                                    .chain(pie_boxes)
                                    .chain(stub_boxes)
                                    .chain(bar_boxes)
                                {
                                    *cursor = *strokes[*batch.indices.last().unwrap()]
                                        .pts
                                        .last()
                                        .unwrap();
                                    order.extend(batch.indices);
                                }
                                return;
                            }
                        }
                    }
                }
            }

            // 0a-4. `子` / `子字旁` / `子字底`: `横撇 乛 -> 弯钩 亅 -> [微碎笔] -> 横/提 一`.
            // Supports `cell.len() >= 2` so fused 2-batch `子` sub-cells (e.g. `好 80px` right half)
            // still emit `横撇弯钩` before the crossing waist bar, while excluding `于`/`干`/`七`/`十`/`寸`/`才`.
            let z_stub_ids: Vec<usize> = cell
                .iter()
                .enumerate()
                .filter(|&(_, b)| {
                    b.w() <= 0.12 * cw
                        && b.h() <= 0.10 * ch
                        && b.top >= c_top + 0.15 * ch
                        && b.bottom <= c_top + 0.72 * ch
                })
                .map(|(i, _)| i)
                .collect();
            if cell.len() <= 6 && ch >= 2.0 && ch >= 0.48 * cw && z_stub_ids.len() <= 1 {
                let mut z_bar_ids: Vec<usize> = cell
                    .iter()
                    .enumerate()
                    .filter(|&(i, b)| {
                        if z_stub_ids.contains(&i) {
                            return false;
                        }
                        let p0 = p_start(b);
                        let p1 = p_end(b);
                        b.top >= c_top + 0.24 * ch
                            && b.bottom <= c_top + 0.74 * ch
                            && b.h() <= 0.34 * ch
                            && b.w() >= 0.16 * cw
                            && b.w() >= b.h() * 1.25
                            && p1[0] >= p0[0] + 0.14 * cw
                            && p1[1] <= p0[1] + 0.05 * ch
                            && p0[1] - p1[1] <= 0.32 * ch
                    })
                    .map(|(i, _)| i)
                    .collect();
                z_bar_ids.sort_by(|&a, &b| cell[a].left.total_cmp(&cell[b].left));
                let (z_bar_ok, bar_max_b) = if (1..=2).contains(&z_bar_ids.len()) {
                    let b_min_l = z_bar_ids
                        .iter()
                        .map(|&i| cell[i].left)
                        .fold(f64::INFINITY, f64::min);
                    let b_max_r = z_bar_ids
                        .iter()
                        .map(|&i| cell[i].right)
                        .fold(f64::NEG_INFINITY, f64::max);
                    let b_min_t = z_bar_ids
                        .iter()
                        .map(|&i| cell[i].top)
                        .fold(f64::INFINITY, f64::min);
                    let b_max_b = z_bar_ids
                        .iter()
                        .map(|&i| cell[i].bottom)
                        .fold(f64::NEG_INFINITY, f64::max);
                    let split_ok = z_bar_ids.len() == 1
                        || cell[z_bar_ids[1]].left >= cell[z_bar_ids[0]].right - 0.08 * cw;
                    let ok = b_min_l <= c_left + 0.08 * cw
                        && b_max_r >= c_right - 0.14 * cw
                        && b_max_r - b_min_l >= 0.76 * cw
                        && b_max_b - b_min_t <= 0.34 * ch
                        && split_ok;
                    (ok, b_max_b)
                } else {
                    (false, f64::NEG_INFINITY)
                };
                if z_bar_ok {
                    let mut core_ids: Vec<usize> = (0..cell.len())
                        .filter(|i| !z_stub_ids.contains(i) && !z_bar_ids.contains(i))
                        .collect();
                    if (1..=3).contains(&core_ids.len()) {
                        let core_min_t = core_ids
                            .iter()
                            .map(|&i| cell[i].top)
                            .fold(f64::INFINITY, f64::min);
                        let core_max_b = core_ids
                            .iter()
                            .map(|&i| cell[i].bottom)
                            .fold(f64::NEG_INFINITY, f64::max);
                        let bot_reach: Vec<usize> = core_ids
                            .iter()
                            .copied()
                            .filter(|&i| cell[i].bottom >= c_top + 0.84 * ch)
                            .collect();
                        if core_min_t <= c_top + 0.12 * ch
                            && core_max_b >= c_top + 0.88 * ch
                            && bot_reach.len() == 1
                        {
                            let hook_id = bot_reach[0];
                            let hb = &cell[hook_id];
                            let hp1 = p_end(hb);
                            let no_right_lower_foot = !hb
                                .indices
                                .iter()
                                .filter(|&&idx| strokes[idx].kind != Kind::Extra)
                                .flat_map(|&idx| &strokes[idx].pts)
                                .any(|p| {
                                    p[0] >= c_right - 0.08 * cw && height_mm - p[1] >= bar_max_b
                                });
                            let hook_ok = hp1[1] >= c_top + 0.82 * ch
                                && hp1[0] <= c_left + 0.68 * cw
                                && no_right_lower_foot;
                            let top_id = *core_ids
                                .iter()
                                .min_by(|&&a, &&b| cell[a].top.total_cmp(&cell[b].top))
                                .unwrap();
                            let tb = &cell[top_id];
                            let tp0 = p_start(tb);
                            let (mut ut_min_x, mut ut_max_x) = (f64::INFINITY, f64::NEG_INFINITY);
                            for p in tb
                                .indices
                                .iter()
                                .filter(|&&idx| strokes[idx].kind != Kind::Extra)
                                .flat_map(|&idx| &strokes[idx].pts)
                            {
                                if height_mm - p[1] <= c_top + 0.22 * ch {
                                    ut_min_x = ut_min_x.min(p[0]);
                                    ut_max_x = ut_max_x.max(p[0]);
                                }
                            }
                            let top_ok = tb.top <= c_top + 0.12 * ch
                                && ut_min_x.is_finite()
                                && ut_max_x - ut_min_x >= 0.26 * cw
                                && ut_max_x >= c_left + 0.58 * cw
                                && tp0[0] <= ut_max_x - 0.20 * cw
                                && tp0[1] <= c_top + 0.16 * ch;
                            let no_inner_mid_bar = core_ids.iter().all(|&ci| {
                                let b = &cell[ci];
                                !(ci != top_id
                                    && b.w() >= 0.30 * cw
                                    && b.h() <= 0.12 * ch
                                    && b.top >= c_top + 0.14 * ch
                                    && b.bottom <= bar_max_b)
                            });
                            let no_opposing_upper_dots = {
                                let upper_other: Vec<usize> = core_ids
                                    .iter()
                                    .copied()
                                    .filter(|&ci| {
                                        ci != top_id
                                            && ci != hook_id
                                            && cell[ci].bottom <= bar_max_b + 0.04 * ch
                                    })
                                    .collect();
                                if upper_other.len() >= 2 {
                                    let has_left = upper_other
                                        .iter()
                                        .any(|&ci| cell[ci].right <= c_left + 0.48 * cw);
                                    let has_right = upper_other
                                        .iter()
                                        .any(|&ci| cell[ci].left >= c_left + 0.52 * cw);
                                    !(has_left && has_right)
                                } else {
                                    true
                                }
                            };
                            let is_steep_ti = z_bar_ids.len() == 1
                                && p_start(&cell[z_bar_ids[0]])[1] - p_end(&cell[z_bar_ids[0]])[1]
                                    >= 0.15 * ch;
                            let has_hengpie_turn = {
                                // Inspect only points strictly below the top bar (`yd >= 0.075 * ch`)
                                // so fused `横撇+弯钩` batches (e.g. `好 80px`) do not pollute
                                // `s_min_x` with the top bar's left start, while `平`'s left dot and
                                // `早`'s `日` left wall stay cleanly rejected.
                                let (mut s_min_x, mut s_max_x) = (f64::INFINITY, f64::NEG_INFINITY);
                                let mut has_corner_link = false;
                                let mut has_left_wall_drop = false;
                                for &ci in &core_ids {
                                    for p in cell[ci]
                                        .indices
                                        .iter()
                                        .filter(|&&idx| strokes[idx].kind != Kind::Extra)
                                        .flat_map(|&idx| &strokes[idx].pts)
                                    {
                                        let yd = height_mm - p[1];
                                        if yd >= c_top + 0.08 * ch
                                            && yd <= c_top + 0.16 * ch
                                            && p[0] >= ut_max_x - 0.14 * cw
                                        {
                                            has_corner_link = true;
                                        }
                                        if yd >= c_top + 0.075 * ch && yd <= bar_max_b - 0.02 * ch {
                                            if p[0] < c_left + 0.24 * cw {
                                                has_left_wall_drop = true;
                                            }
                                            s_min_x = s_min_x.min(p[0]);
                                            s_max_x = s_max_x.max(p[0]);
                                        }
                                    }
                                }
                                has_corner_link
                                    && !has_left_wall_drop
                                    && s_min_x.is_finite()
                                    && s_max_x >= ut_max_x - 0.10 * cw
                                    && s_max_x - s_min_x >= 0.16 * cw
                                    && s_max_x <= c_right - 0.04 * cw
                            };
                            if hook_ok
                                && top_ok
                                && no_inner_mid_bar
                                && no_opposing_upper_dots
                                && (is_steep_ti || has_hengpie_turn)
                            {
                                core_ids.sort_by(|&a, &b| {
                                    (a == hook_id)
                                        .cmp(&(b == hook_id))
                                        .then_with(|| cell[a].top.total_cmp(&cell[b].top))
                                        .then_with(|| cell[a].bottom.total_cmp(&cell[b].bottom))
                                        .then_with(|| cell[a].left.total_cmp(&cell[b].left))
                                });
                                let mut ordered_stubs = z_stub_ids;
                                ordered_stubs.sort_by(|&a, &b| cell[a].top.total_cmp(&cell[b].top));
                                let mut slots: Vec<Option<BatchBox>> =
                                    cell.into_iter().map(Some).collect();
                                let core_boxes: Vec<BatchBox> = core_ids
                                    .into_iter()
                                    .map(|i| slots[i].take().unwrap())
                                    .collect();
                                let stub_boxes: Vec<BatchBox> = ordered_stubs
                                    .into_iter()
                                    .map(|i| slots[i].take().unwrap())
                                    .collect();
                                let bar_boxes: Vec<BatchBox> = z_bar_ids
                                    .into_iter()
                                    .map(|i| slots[i].take().unwrap())
                                    .collect();
                                mark_canonical(
                                    &[&core_boxes, &stub_boxes, &bar_boxes],
                                    strokes,
                                    cell_canonical,
                                );
                                for batch in
                                    core_boxes.into_iter().chain(stub_boxes).chain(bar_boxes)
                                {
                                    *cursor = *strokes[*batch.indices.last().unwrap()]
                                        .pts
                                        .last()
                                        .unwrap();
                                    order.extend(batch.indices);
                                }
                                return;
                            }
                        }
                    }
                }
            }

            // 0a-5. `竖弯钩 乚` final-stroke ductus (`七`/`匕`/`儿`/`毛`/`屯` and split right sub-cells
            // of `比`/`北`/`化`): emit all crossing/left/inner strokes before the `乚` hook stroke.
            // Excludes `尤`/`龙`/`山`/`出`/`凶`/`十`/`土`/`士`/`干`/`于`/`寸`/`才`/`九`/`力`/`弋`/`戈`/`心`/`乙`.
            if (2..=5).contains(&cell.len()) {
                // Case A: intact 1-batch `乚`.
                let hook_candidates: Vec<(usize, f64, f64)> = cell
                    .iter()
                    .enumerate()
                    .filter_map(|(i, hb)| {
                        let p0 = p_start(hb);
                        let p1 = p_end(hb);
                        let hh = hb.h();
                        let hw = hb.w();
                        if hb.top > c_top + 0.24 * ch
                            || hb.bottom < c_top + 0.88 * ch
                            || hb.right < c_right - 0.05 * cw
                            || hw < 0.36 * cw
                            || hh < 0.68 * ch
                            || p0[1] > hb.top + 0.14 * ch
                            || p0[0] > hb.left + 0.32 * hw
                            || p1[0] < hb.right - 0.14 * cw
                            || p1[1] < c_top + 0.48 * ch
                            || p1[1] < p0[1] + 0.45 * ch
                        {
                            return None;
                        }
                        let (mut stem_min_x, mut stem_max_x) = (f64::INFINITY, f64::NEG_INFINITY);
                        let (mut bot_min_x, mut bot_max_x) = (f64::INFINITY, f64::NEG_INFINITY);
                        let mut pts_y_down: Vec<[f64; 2]> = Vec::new();
                        for p in hb
                            .indices
                            .iter()
                            .filter(|&&idx| strokes[idx].kind != Kind::Extra)
                            .flat_map(|&idx| &strokes[idx].pts)
                        {
                            let yd = height_mm - p[1];
                            pts_y_down.push([p[0], yd]);
                            if yd <= hb.top + 0.42 * hh {
                                stem_min_x = stem_min_x.min(p[0]);
                                stem_max_x = stem_max_x.max(p[0]);
                            }
                            if yd >= hb.bottom - 0.22 * ch {
                                bot_min_x = bot_min_x.min(p[0]);
                                bot_max_x = bot_max_x.max(p[0]);
                            }
                        }
                        if !stem_min_x.is_finite()
                            || stem_max_x - stem_min_x > 0.26 * cw
                            || stem_max_x > hb.right - 0.22 * cw
                            || !bot_min_x.is_finite()
                            || bot_max_x - bot_min_x < 0.26 * cw
                        {
                            return None;
                        }
                        let has_knee = pts_y_down
                            .iter()
                            .any(|p| p[1] >= hb.top + 0.60 * hh && p[0] <= stem_max_x + 0.10 * cw);
                        if !has_knee {
                            return None;
                        }
                        Some((i, stem_min_x, stem_max_x))
                    })
                    .collect();
                if hook_candidates.len() == 1 {
                    let (hook_id, stem_min_x, stem_max_x) = hook_candidates[0];
                    let hb = &cell[hook_id];
                    let is_er_pair = |other: &BatchBox| -> bool {
                        let op0 = p_start(other);
                        let op1 = p_end(other);
                        other.right <= hb.left + 0.04 * cw
                            && other.top <= c_top + 0.16 * ch
                            && other.bottom >= c_top + 0.78 * ch
                            && op0[1] < op1[1]
                            && op1[0] < op0[0]
                    };
                    // Defer multi-batch left-right compounds (`比`/`北`/`化`/`切`/`礼`/`乱`/`札`/`孔`)
                    // to Rule 1 so their right sub-cell triggers Rule 0a-5 on recursion; handle 2-batch `儿` directly.
                    let lr_ok = hb.left < c_left + 0.46 * cw
                        || (cell.len() == 2
                            && cell
                                .iter()
                                .enumerate()
                                .filter(|&(i, _)| i != hook_id)
                                .all(|(_, b)| is_er_pair(b)));
                    let others_ok = lr_ok && {
                        let mut has_expected_relation = false;
                        let mut reject = false;
                        for (i, b) in cell.iter().enumerate() {
                            if i == hook_id {
                                continue;
                            }
                            if b.left >= stem_max_x + 0.05 * cw
                                && b.bottom <= c_top + 0.52 * ch
                                && b.w() <= 0.36 * cw
                            {
                                reject = true;
                                break;
                            }
                            if b.left >= stem_max_x + 0.12 * cw
                                && b.h() >= 0.32 * ch
                                && b.h() >= b.w() * 1.3
                                && (b.bottom >= c_top + 0.80 * ch || b.right >= c_right - 0.14 * cw)
                            {
                                reject = true;
                                break;
                            }
                            let bp0 = p_start(b);
                            let bp1 = p_end(b);
                            let crosses_stem = b.left <= stem_max_x + 0.02 * cw
                                && b.right >= stem_min_x - 0.02 * cw;
                            let enters_stem = bp0[0] > bp1[0] && bp1[0] <= stem_max_x + 0.16 * cw;
                            if crosses_stem || enters_stem || (cell.len() == 2 && is_er_pair(b)) {
                                has_expected_relation = true;
                            }
                        }
                        !reject && has_expected_relation
                    };
                    if others_ok {
                        let mut slots: Vec<Option<BatchBox>> = cell.into_iter().map(Some).collect();
                        let hook_box = slots[hook_id].take().unwrap();
                        let other_boxes: Vec<BatchBox> = slots.into_iter().flatten().collect();
                        let mut sub_canonical = false;
                        // Refinement B: if the 2 remaining batches are a single diagonal `撇` split
                        // across `乚`'s vertical stem (e.g. `化 64px`), emit top-right -> bottom-left.
                        let mut fallback_boxes: Option<Vec<BatchBox>> = None;
                        if other_boxes.len() == 2 {
                            let (hi_idx, lo_idx) = if other_boxes[0].top <= other_boxes[1].top {
                                (0, 1)
                            } else {
                                (1, 0)
                            };
                            let (hp0, hp1) =
                                (p_start(&other_boxes[hi_idx]), p_end(&other_boxes[hi_idx]));
                            let (lp0, lp1) =
                                (p_start(&other_boxes[lo_idx]), p_end(&other_boxes[lo_idx]));
                            let is_split_pie = other_boxes[hi_idx].top < other_boxes[lo_idx].top
                                && other_boxes[hi_idx].bottom
                                    <= other_boxes[lo_idx].top + 0.18 * ch
                                && other_boxes[hi_idx].left >= stem_min_x - 0.04 * cw
                                && other_boxes[lo_idx].right <= stem_max_x + 0.10 * cw
                                && other_boxes[lo_idx].left < stem_min_x - 0.04 * cw
                                && other_boxes[lo_idx].h() <= 0.30 * ch
                                && hp1[0] < hp0[0]
                                && hp1[1] > hp0[1]
                                && ((lp1[0] < lp0[0] && lp1[1] >= lp0[1])
                                    || (lp1[0] > lp0[0] && lp1[1] <= lp0[1]));
                            if is_split_pie {
                                let mut oslots: Vec<Option<BatchBox>> =
                                    other_boxes.into_iter().map(Some).collect();
                                let hi_box = oslots[hi_idx].take().unwrap();
                                let lo_box = oslots[lo_idx].take().unwrap();
                                for batch in [hi_box, lo_box] {
                                    *cursor = *strokes[*batch.indices.last().unwrap()]
                                        .pts
                                        .last()
                                        .unwrap();
                                    order.extend(batch.indices);
                                }
                            } else {
                                fallback_boxes = Some(other_boxes);
                            }
                        } else {
                            fallback_boxes = Some(other_boxes);
                        }
                        if let Some(boxes) = fallback_boxes {
                            emit_cell_recursive(
                                boxes,
                                strokes,
                                height_mm,
                                cursor,
                                order,
                                depth + 1,
                                &mut sub_canonical,
                            );
                        }
                        mark_canonical(&[std::slice::from_ref(&hook_box)], strokes, cell_canonical);
                        *cursor = *strokes[*hook_box.indices.last().unwrap()]
                            .pts
                            .last()
                            .unwrap();
                        order.extend(hook_box.indices);
                        return;
                    }
                }

                // Case B: 2-piece split `乚` across a wide crossing horizontal (`七` at larger px)
                // or across a stem-crossing diagonal `撇` (`匕`/`化` at 80px).
                if cell.len() == 3 {
                    let cross_ids: Vec<(usize, bool)> = cell
                        .iter()
                        .enumerate()
                        .filter_map(|(i, cb)| {
                            let p0 = p_start(cb);
                            let p1 = p_end(cb);
                            let is_bar = cb.left <= c_left + 0.10 * cw
                                && cb.right >= c_right - 0.10 * cw
                                && cb.w() >= 0.78 * cw
                                && cb.h() <= 0.34 * ch
                                && cb.top >= c_top + 0.22 * ch
                                && cb.bottom <= c_top + 0.72 * ch
                                && p1[0] > p0[0];
                            let is_pie = cb.left <= c_left + 0.08 * cw
                                && cb.w() >= 0.56 * cw
                                && cb.h() >= 0.24 * ch
                                && cb.h() <= 0.68 * ch
                                && cb.top >= c_top + 0.08 * ch
                                && cb.bottom <= c_top + 0.78 * ch
                                && p0[0] > p1[0] + 0.45 * cw
                                && p1[1] > p0[1] + 0.18 * ch;
                            if is_bar {
                                Some((i, false))
                            } else if is_pie {
                                Some((i, true))
                            } else {
                                None
                            }
                        })
                        .collect();
                    if cross_ids.len() == 1 {
                        let (cross_id, is_pie_cross) = cross_ids[0];
                        let cb = &cell[cross_id];
                        let cp0 = p_start(cb);
                        let cp1 = p_end(cb);
                        let rem: Vec<usize> = (0..3).filter(|&i| i != cross_id).collect();
                        let (up_id, lo_id) = if cell[rem[0]].top <= cell[rem[1]].top {
                            (rem[0], rem[1])
                        } else {
                            (rem[1], rem[0])
                        };
                        let up = &cell[up_id];
                        let lo = &cell[lo_id];
                        let up0 = p_start(up);
                        let up1 = p_end(up);
                        let lo0 = p_start(lo);
                        let lo1 = p_end(lo);
                        let cross_stem_ok = !is_pie_cross
                            || (cp0[0] >= up.right + 0.08 * cw && cp1[0] <= up.left - 0.05 * cw);
                        let up_ok = up.top <= c_top + 0.10 * ch
                            && up.bottom >= cb.top - 0.04 * ch
                            && up.bottom <= cb.bottom + 0.08 * ch
                            && up.w() <= 0.22 * cw
                            && up1[1] > up0[1];
                        let lo_ok = lo.top >= cb.top - 0.04 * ch
                            && lo.top <= cb.bottom + 0.10 * ch
                            && lo.bottom >= c_top + 0.88 * ch
                            && lo.right >= c_right - 0.05 * cw
                            && lo.w() >= 0.42 * cw
                            && (lo0[0] - up1[0]).abs() <= 0.16 * cw
                            && (lo0[1] - up1[1]).abs() <= 0.18 * ch
                            && lo1[0] >= lo.right - 0.14 * cw;
                        if cross_stem_ok && up_ok && lo_ok {
                            let mut slots: Vec<Option<BatchBox>> =
                                cell.into_iter().map(Some).collect();
                            let cross_box = slots[cross_id].take().unwrap();
                            let up_box = slots[up_id].take().unwrap();
                            let lo_box = slots[lo_id].take().unwrap();
                            mark_canonical(
                                &[
                                    std::slice::from_ref(&cross_box),
                                    std::slice::from_ref(&up_box),
                                    std::slice::from_ref(&lo_box),
                                ],
                                strokes,
                                cell_canonical,
                            );
                            for batch in [cross_box, up_box, lo_box] {
                                *cursor =
                                    *strokes[*batch.indices.last().unwrap()].pts.last().unwrap();
                                order.extend(batch.indices);
                            }
                            return;
                        }
                    }
                }
            }

            // 0a-6. `方`/`方字旁`/`万` tucked `横折钩` before full-height left `撇` (`先横折钩后撇`):
            // handles intact 1-batch `横折钩` (`方 64px`, `万 80px`, `放`/`防`/`访`/`施`/`旅`/`迈`/`厉`)
            // and 2-piece corner-split `横 + 竖钩` (`万 64px`, `方 80px`).
            // Excludes `勹` (`勺`/`勿`/`包`/`勾`/`句`), `夕`/`久`/`欠`, `九`/`几`/`凡`, `及`, `乃`, `力`, `刀`.
            if (2..=3).contains(&cell.len()) {
                let pie_ids: Vec<usize> = cell
                    .iter()
                    .enumerate()
                    .filter_map(|(i, pb)| {
                        let pp0 = p_start(pb);
                        let pp1 = p_end(pb);
                        let ok = pb.left <= c_left + 0.06 * cw
                            && pb.top <= c_top + 0.06 * ch
                            && pb.bottom >= c_top + 0.88 * ch
                            && pb.right >= c_left + 0.34 * cw
                            && pb.right <= c_left + 0.76 * cw
                            && pp0[0] >= pb.right - 0.16 * cw
                            && pp0[1] <= pb.top + 0.12 * ch
                            && pp1[0] <= pb.left + 0.16 * cw
                            && pp1[1] >= pb.bottom - 0.12 * ch;
                        ok.then_some(i)
                    })
                    .collect();
                if pie_ids.len() == 1 {
                    let pie_id = pie_ids[0];
                    let pb = &cell[pie_id];
                    let rem: Vec<usize> = (0..cell.len()).filter(|&i| i != pie_id).collect();
                    let hk_min_l = rem
                        .iter()
                        .map(|&i| cell[i].left)
                        .fold(f64::INFINITY, f64::min);
                    let hk_max_r = rem
                        .iter()
                        .map(|&i| cell[i].right)
                        .fold(f64::NEG_INFINITY, f64::max);
                    let hk_min_t = rem
                        .iter()
                        .map(|&i| cell[i].top)
                        .fold(f64::INFINITY, f64::min);
                    let hk_max_b = rem
                        .iter()
                        .map(|&i| cell[i].bottom)
                        .fold(f64::NEG_INFINITY, f64::max);
                    let hook_box_ok = hk_min_l >= pb.right - 0.38 * cw
                        && hk_min_l <= pb.right + 0.12 * cw
                        && hk_max_r >= c_right - 0.05 * cw
                        && hk_min_t >= c_top + 0.18 * ch
                        && hk_min_t <= c_top + 0.58 * ch
                        && hk_max_b >= c_top + 0.88 * ch;
                    if hook_box_ok {
                        if rem.len() == 1 {
                            let hb_id = rem[0];
                            let hb = &cell[hb_id];
                            let hp0 = p_start(hb);
                            let hp1 = p_end(hb);
                            let hh = hb.h();
                            let hw = hb.w();
                            let top_max_x = hb
                                .indices
                                .iter()
                                .filter(|&&idx| strokes[idx].kind != Kind::Extra)
                                .flat_map(|&idx| &strokes[idx].pts)
                                .filter(|p| height_mm - p[1] <= hb.top + 0.30 * hh)
                                .map(|p| p[0])
                                .fold(f64::NEG_INFINITY, f64::max);
                            let intact_ok = hw >= 0.24 * cw
                                && hh >= 0.50 * ch
                                && hp0[0] <= hb.left + 0.48 * hw
                                && hp0[1] <= hb.top + 0.20 * ch
                                && top_max_x >= hb.right - 0.10 * cw
                                && hp1[1] >= hb.top + 0.45 * hh
                                && hp1[0] <= hp0[0] + 0.15 * hw
                                && hp1[0] <= hb.left + 0.18 * hw
                                && hp1[0] >= c_left + 0.20 * cw
                                && hp1[0] <= hk_max_r - 0.20 * cw;
                            if intact_ok {
                                let mut slots: Vec<Option<BatchBox>> =
                                    cell.into_iter().map(Some).collect();
                                let hook_box = slots[hb_id].take().unwrap();
                                let pie_box = slots[pie_id].take().unwrap();
                                mark_canonical(
                                    &[
                                        std::slice::from_ref(&hook_box),
                                        std::slice::from_ref(&pie_box),
                                    ],
                                    strokes,
                                    cell_canonical,
                                );
                                for batch in [hook_box, pie_box] {
                                    *cursor = *strokes[*batch.indices.last().unwrap()]
                                        .pts
                                        .last()
                                        .unwrap();
                                    order.extend(batch.indices);
                                }
                                return;
                            }
                        } else if rem.len() == 2 {
                            let (arm_id, leg_id) = if cell[rem[0]].h() <= cell[rem[1]].h() {
                                (rem[0], rem[1])
                            } else {
                                (rem[1], rem[0])
                            };
                            let arm = &cell[arm_id];
                            let leg = &cell[leg_id];
                            let ap0 = p_start(arm);
                            let ap1 = p_end(arm);
                            let lp0 = p_start(leg);
                            let lp1 = p_end(leg);
                            let hook_w = hk_max_r - hk_min_l;
                            let arm_ok = arm.h() <= 0.24 * ch
                                && arm.w() >= 0.25 * cw
                                && ap1[0] > ap0[0]
                                && (arm.top - hk_min_t).abs() <= 0.08 * ch;
                            let leg_ok = leg.h() >= 0.34 * ch
                                && (lp0[0] - ap1[0]).abs() <= 0.16 * cw
                                && (lp0[1] - ap1[1]).abs() <= 0.18 * ch
                                && lp1[1] >= lp0[1] + 0.30 * ch
                                && lp1[0] <= ap0[0] + 0.15 * hook_w
                                && lp1[0] <= hk_min_l + 0.18 * hook_w
                                && lp1[0] >= c_left + 0.20 * cw
                                && lp1[0] <= hk_max_r - 0.20 * cw;
                            if arm_ok && leg_ok {
                                let mut slots: Vec<Option<BatchBox>> =
                                    cell.into_iter().map(Some).collect();
                                let arm_box = slots[arm_id].take().unwrap();
                                let leg_box = slots[leg_id].take().unwrap();
                                let pie_box = slots[pie_id].take().unwrap();
                                mark_canonical(
                                    &[
                                        std::slice::from_ref(&arm_box),
                                        std::slice::from_ref(&leg_box),
                                        std::slice::from_ref(&pie_box),
                                    ],
                                    strokes,
                                    cell_canonical,
                                );
                                for batch in [arm_box, leg_box, pie_box] {
                                    *cursor = *strokes[*batch.indices.last().unwrap()]
                                        .pts
                                        .last()
                                        .unwrap();
                                    order.extend(batch.indices);
                                }
                                return;
                            }
                        }
                    }
                }
            }

            // 0a-7. `长` and right-side `长` (`张`/`账`/`胀`/`怅`):
            // canonical order `右上短撇 -> 中横 -> 左竖(+提) -> 右下捺`.
            // Handles 4-batch (fused `竖提`) and 5-batch (separate `竖 + 提`, incl. right-to-left
            // traced `提` in `账`), strictly bypassing `Kind::Native`.
            // Requiring `ur_pie.bottom <= bar.top + 0.05*ch` and `stem.top <= bar.top - 0.22*ch`
            // excludes `衣`/`表`/`展`/`农`/`旅`/`良`/`食` bottom-half sub-cells.
            if (4..=5).contains(&cell.len()) {
                let ur_ids: Vec<usize> = cell
                    .iter()
                    .enumerate()
                    .filter_map(|(i, ub)| {
                        let up0 = p_start(ub);
                        let up1 = p_end(ub);
                        let ok = ub.left >= c_left + 0.22 * cw
                            && ub.right >= c_left + 0.62 * cw
                            && ub.top <= c_top + 0.14 * ch
                            && ub.bottom <= c_top + 0.42 * ch
                            && ub.w() >= 0.20 * cw
                            && up0[0] > up1[0] + 0.14 * cw
                            && up1[1] > up0[1] + 0.08 * ch;
                        ok.then_some(i)
                    })
                    .collect();
                let bar_ids: Vec<usize> = cell
                    .iter()
                    .enumerate()
                    .filter_map(|(i, bb)| {
                        let bp0 = p_start(bb);
                        let bp1 = p_end(bb);
                        let ok = bb.left <= c_left + 0.12 * cw
                            && bb.right >= c_right - 0.10 * cw
                            && bb.w() >= 0.78 * cw
                            && bb.h() <= 0.18 * ch
                            && bb.top >= c_top + 0.32 * ch
                            && bb.bottom <= c_top + 0.60 * ch
                            && bp1[0] > bp0[0];
                        ok.then_some(i)
                    })
                    .collect();
                if ur_ids.len() == 1 && bar_ids.len() == 1 && ur_ids[0] != bar_ids[0] {
                    let ur_id = ur_ids[0];
                    let bar_id = bar_ids[0];
                    let ub = &cell[ur_id];
                    let bb = &cell[bar_id];
                    if ub.bottom <= bb.top + 0.05 * ch {
                        let na_ids: Vec<usize> = cell
                            .iter()
                            .enumerate()
                            .filter_map(|(i, nb)| {
                                if i == ur_id || i == bar_id {
                                    return None;
                                }
                                let np0 = p_start(nb);
                                let np1 = p_end(nb);
                                let ok = nb.left >= c_left + 0.38 * cw
                                    && nb.right >= c_right - 0.10 * cw
                                    && nb.top >= bb.top - 0.06 * ch
                                    && nb.top <= bb.bottom + 0.14 * ch
                                    && nb.bottom >= c_top + 0.84 * ch
                                    && nb.w() >= 0.34 * cw
                                    && nb.h() >= 0.32 * ch
                                    && np1[0] > np0[0] + 0.26 * cw
                                    && np1[1] > np0[1] + 0.24 * ch;
                                ok.then_some(i)
                            })
                            .collect();
                        if na_ids.len() == 1 {
                            let na_id = na_ids[0];
                            let rem: Vec<usize> = (0..cell.len())
                                .filter(|&i| i != ur_id && i != bar_id && i != na_id)
                                .collect();
                            let emit_seq: Option<Vec<usize>> = if rem.len() == 1 {
                                let st_id = rem[0];
                                let sb = &cell[st_id];
                                let sp0 = p_start(sb);
                                let sp1 = p_end(sb);
                                let fused_ok = sb.top <= c_top + 0.10 * ch
                                    && sb.top <= bb.top - 0.22 * ch
                                    && sb.bottom >= c_top + 0.82 * ch
                                    && sb.left <= c_left + 0.38 * cw
                                    && sb.right <= c_left + 0.68 * cw
                                    && sp0[1] <= sb.top + 0.12 * ch
                                    && sp1[0] >= sb.left + 0.18 * cw
                                    && sp1[1] >= c_top + 0.65 * ch;
                                fused_ok.then(|| vec![ur_id, bar_id, st_id, na_id])
                            } else if rem.len() == 2 {
                                let (stem_id, ti_id) = if cell[rem[0]].h() >= cell[rem[1]].h() {
                                    (rem[0], rem[1])
                                } else {
                                    (rem[1], rem[0])
                                };
                                let sb = &cell[stem_id];
                                let tb = &cell[ti_id];
                                let sp0 = p_start(sb);
                                let sp1 = p_end(sb);
                                let tp0 = p_start(tb);
                                let tp1 = p_end(tb);
                                let stem_ok = sb.top <= c_top + 0.10 * ch
                                    && sb.top <= bb.top - 0.22 * ch
                                    && sb.bottom >= c_top + 0.82 * ch
                                    && sb.right <= c_left + 0.42 * cw
                                    && sb.w() <= 0.32 * cw
                                    && sp1[1] > sp0[1];
                                let ti_slash = (tp1[0] > tp0[0] + 0.12 * cw
                                    && tp0[1] > tp1[1] + 0.06 * ch)
                                    || (tp0[0] > tp1[0] + 0.12 * cw && tp1[1] > tp0[1] + 0.06 * ch);
                                let ti_ok = tb.top >= c_top + 0.68 * ch
                                    && tb.bottom >= c_top + 0.90 * ch
                                    && tb.left <= sb.right + 0.08 * cw
                                    && tb.right >= sb.right + 0.14 * cw
                                    && tb.right <= c_left + 0.68 * cw
                                    && ti_slash;
                                (stem_ok && ti_ok)
                                    .then(|| vec![ur_id, bar_id, stem_id, ti_id, na_id])
                            } else {
                                None
                            };
                            if let Some(seq) = emit_seq {
                                let mut slots: Vec<Option<BatchBox>> =
                                    cell.into_iter().map(Some).collect();
                                let batches: Vec<BatchBox> =
                                    seq.into_iter().map(|i| slots[i].take().unwrap()).collect();
                                let refs: Vec<&[BatchBox]> =
                                    batches.iter().map(std::slice::from_ref).collect();
                                mark_canonical(&refs, strokes, cell_canonical);
                                for batch in batches {
                                    *cursor = *strokes[*batch.indices.last().unwrap()]
                                        .pts
                                        .last()
                                        .unwrap();
                                    order.extend(batch.indices);
                                }
                                return;
                            }
                        }
                    }
                }
            }

            // 0a-8. `火` and `火字旁` (`火`/`灭`/`灯`/`烧`/`炒`/`煤`/`灿`/`烤`/`燥`):
            // canonical order `左点 -> [微碎笔] -> 右短撇 -> 中竖撇 -> 右下捺/点`.
            // Strictly bypassed for `Kind::Native`. Requiring a sweeping `竖撇` (`cp0[0] >= cp1[0] + 0.28*cw`)
            // and a downward/down-right `左点` (`lp1[0] >= lp0[0] - 0.03*cw`) excludes `木`/`禾`/`米`/`水`/`永`/`少`/`小`/`示`.
            if (4..=5).contains(&cell.len()) {
                let mut stub_ids = Vec::new();
                let mut core_ids = Vec::new();
                for (i, b) in cell.iter().enumerate() {
                    if b.w() <= 0.10 * cw && b.h() <= 0.08 * ch {
                        stub_ids.push(i);
                    } else {
                        core_ids.push(i);
                    }
                }
                let stub_ok = stub_ids.is_empty()
                    || (stub_ids.len() == 1
                        && cell[stub_ids[0]].right <= c_left + 0.60 * cw
                        && cell[stub_ids[0]].bottom <= c_top + 0.68 * ch);
                if core_ids.len() == 4 && stub_ok {
                    let cp_cands: Vec<usize> = core_ids
                        .iter()
                        .copied()
                        .filter(|&i| {
                            let cp = &cell[i];
                            let cp0 = p_start(cp);
                            let cp1 = p_end(cp);
                            cp.left <= c_left + 0.08 * cw
                                && cp.right >= c_left + 0.44 * cw
                                && cp.right <= c_left + 0.78 * cw
                                && cp.top <= c_top + 0.08 * ch
                                && cp.bottom >= c_top + 0.88 * ch
                                && cp0[0] >= c_left + 0.30 * cw
                                && cp0[1] <= c_top + 0.12 * ch
                                && cp1[0] <= c_left + 0.10 * cw
                                && cp1[1] >= c_top + 0.88 * ch
                                && cp0[0] >= cp1[0] + 0.28 * cw
                        })
                        .collect();
                    if cp_cands.len() == 1 {
                        let cp_id = cp_cands[0];
                        let cp0 = p_start(&cell[cp_id]);
                        let ld_cands: Vec<usize> = core_ids
                            .iter()
                            .copied()
                            .filter(|&i| {
                                if i == cp_id {
                                    return false;
                                }
                                let ld = &cell[i];
                                let lp0 = p_start(ld);
                                let lp1 = p_end(ld);
                                ld.left <= cp0[0] - 0.10 * cw
                                    && ld.right <= cp0[0] + 0.06 * cw
                                    && ld.right <= c_left + 0.56 * cw
                                    && ld.top >= c_top + 0.14 * ch
                                    && ld.top <= c_top + 0.42 * ch
                                    && ld.bottom <= c_top + 0.64 * ch
                                    && ld.w() <= 0.28 * cw
                                    && ld.h() >= 0.10 * ch
                                    && ld.h() <= 0.36 * ch
                                    && lp1[0] >= lp0[0] - 0.03 * cw
                                    && lp1[1] >= lp0[1] + 0.12 * ch
                            })
                            .collect();
                        if ld_cands.len() == 1 {
                            let ld_id = ld_cands[0];
                            let up_cands: Vec<usize> = core_ids
                                .iter()
                                .copied()
                                .filter(|&i| {
                                    if i == cp_id || i == ld_id {
                                        return false;
                                    }
                                    let up = &cell[i];
                                    let up0 = p_start(up);
                                    let up1 = p_end(up);
                                    up.left >= c_left + 0.56 * cw
                                        && up.left >= cp0[0] + 0.01 * cw
                                        && up.right >= c_right - 0.18 * cw
                                        && up.top >= c_top
                                        && up.top <= c_top + 0.46 * ch
                                        && up.bottom <= c_top + 0.72 * ch
                                        && up.w() >= 0.14 * cw
                                        && up.h() >= 0.10 * ch
                                        && up.h() <= 0.36 * ch
                                        && up0[0] >= up1[0] + 0.12 * cw
                                        && up1[1] >= up0[1] + 0.08 * ch
                                })
                                .collect();
                            if up_cands.len() == 1 {
                                let up_id = up_cands[0];
                                let up = &cell[up_id];
                                if let Some(&na_id) = core_ids
                                    .iter()
                                    .find(|&&i| i != cp_id && i != ld_id && i != up_id)
                                {
                                    let na = &cell[na_id];
                                    let np0 = p_start(na);
                                    let np1 = p_end(na);
                                    let na_ok = na.left >= c_left + 0.44 * cw
                                        && na.right >= c_right - 0.20 * cw
                                        && na.top >= c_top + 0.45 * ch
                                        && na.top >= up.top + 0.06 * ch
                                        && na.bottom >= c_top + 0.75 * ch
                                        && na.bottom > up.bottom + 0.08 * ch
                                        && np1[0] >= np0[0] + 0.07 * cw
                                        && np1[1] >= np0[1] + 0.12 * ch;
                                    if na_ok {
                                        let mut seq = vec![ld_id];
                                        if let Some(&st_id) = stub_ids.first() {
                                            seq.push(st_id);
                                        }
                                        seq.extend([up_id, cp_id, na_id]);
                                        let mut slots: Vec<Option<BatchBox>> =
                                            cell.into_iter().map(Some).collect();
                                        let batches: Vec<BatchBox> = seq
                                            .into_iter()
                                            .map(|i| slots[i].take().unwrap())
                                            .collect();
                                        let refs: Vec<&[BatchBox]> =
                                            batches.iter().map(std::slice::from_ref).collect();
                                        mark_canonical(&refs, strokes, cell_canonical);
                                        for batch in batches {
                                            *cursor = *strokes[*batch.indices.last().unwrap()]
                                                .pts
                                                .last()
                                                .unwrap();
                                            order.extend(batch.indices);
                                        }
                                        return;
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // 0a-9. `马` and `马字旁` (`马`/`驱`/`驰`/`骑`/`验`/`驻`/`驶`/`骗`/`骆`/`骏`/`驼` etc.):
            // canonical order `横折 -> 竖折折钩 -> [微碎笔] -> 底横/提`.
            // Strictly bypassed for `Kind::Native` via `all_centerline`. Requiring a real upper-right
            // corner on `横折` (`hz.h() >= 0.22*ch`, max-x vertex well above `hp1[1]`) excludes
            // `弓`/`与`/`亏`; requiring `core_ids.len() == 3` and `hz.top <= c_top + 0.14*ch`
            // excludes `鸟`/`乌`. Supports both left-to-right and right-to-left traced `底提`
            // (matching `Rule 0a-7` without altering immutable stroke geometry in `route.rs`).
            if (3..=4).contains(&cell.len()) {
                let mut stub_ids = Vec::new();
                let mut core_ids = Vec::new();
                for (i, b) in cell.iter().enumerate() {
                    if b.w() <= 0.12 * cw && b.h() <= 0.10 * ch {
                        stub_ids.push(i);
                    } else {
                        core_ids.push(i);
                    }
                }
                let stub_ok = stub_ids.is_empty()
                    || (stub_ids.len() == 1 && cell[stub_ids[0]].bottom <= c_top + 0.92 * ch);
                if core_ids.len() == 3 && stub_ok {
                    let hz_cands: Vec<usize> = core_ids
                        .iter()
                        .copied()
                        .filter(|&i| {
                            let hz = &cell[i];
                            let hp0 = p_start(hz);
                            let hp1 = p_end(hz);
                            let bbox_ok = hz.top <= c_top + 0.14 * ch
                                && hz.bottom >= c_top + 0.28 * ch
                                && hz.bottom <= c_top + 0.68 * ch
                                && hz.w() >= 0.42 * cw
                                && hz.h() >= 0.22 * ch
                                && hz.right >= c_left + 0.62 * cw
                                && hp0[0] <= c_left + 0.36 * cw
                                && hp0[1] <= c_top + 0.24 * ch
                                && hp1[0] >= hp0[0] + 0.22 * cw
                                && hp1[1] >= hp0[1] + 0.18 * ch
                                && hp1[1] <= c_top + 0.68 * ch;
                            if !bbox_ok {
                                return false;
                            }
                            let mut max_pt: Option<[f64; 2]> = None;
                            for &si in &hz.indices {
                                if strokes[si].kind == Kind::Extra {
                                    continue;
                                }
                                for &[x, y] in &strokes[si].pts {
                                    let p = [x, height_mm - y];
                                    if max_pt.is_none_or(|m| p[0] > m[0]) {
                                        max_pt = Some(p);
                                    }
                                }
                            }
                            max_pt.is_some_and(|m| {
                                m[0] >= hp1[0] - 1e-6 && m[1] <= hp1[1] - 0.10 * ch
                            })
                        })
                        .collect();
                    if hz_cands.len() == 1 {
                        let hz_id = hz_cands[0];
                        let hz = &cell[hz_id];
                        let hp1 = p_end(hz);
                        let szzg_cands: Vec<usize> = core_ids
                            .iter()
                            .copied()
                            .filter(|&i| {
                                if i == hz_id {
                                    return false;
                                }
                                let sz = &cell[i];
                                let sp0 = p_start(sz);
                                let sp1 = p_end(sz);
                                sp0[0] <= c_left + 0.44 * cw
                                    && sp0[1] >= c_top + 0.06 * ch
                                    && sp0[1] <= c_top + 0.42 * ch
                                    && sp0[0] <= hp1[0] - 0.08 * cw
                                    && sz.top >= hz.top + 0.04 * ch
                                    && sp0[0] >= hz.left - 0.06 * cw
                                    && sz.bottom >= c_top + 0.84 * ch
                                    && sz.h() >= 0.56 * ch
                                    && sz.w() >= 0.35 * cw
                                    && sz.right >= c_left + 0.58 * cw
                                    && sz.right >= hp1[0] - 0.10 * cw
                                    && sp1[1] >= c_top + 0.68 * ch
                            })
                            .collect();
                        if szzg_cands.len() == 1 {
                            let szzg_id = szzg_cands[0];
                            if let Some(&ti_id) =
                                core_ids.iter().find(|&&i| i != hz_id && i != szzg_id)
                            {
                                let ti = &cell[ti_id];
                                let tp0 = p_start(ti);
                                let tp1 = p_end(ti);
                                let ti_lr = tp0[0] <= c_left + 0.20 * cw
                                    && tp1[0] >= c_left + 0.58 * cw
                                    && tp1[0] - tp0[0] >= 0.55 * cw
                                    && tp1[1] <= tp0[1] + 0.08 * ch
                                    && tp0[1] - tp1[1] <= 0.36 * ch;
                                let ti_rl = tp1[0] <= c_left + 0.20 * cw
                                    && tp0[0] >= c_left + 0.58 * cw
                                    && tp0[0] - tp1[0] >= 0.55 * cw
                                    && tp0[1] <= tp1[1] + 0.08 * ch
                                    && tp1[1] - tp0[1] <= 0.36 * ch;
                                let ti_ok = ti.left <= c_left + 0.18 * cw
                                    && ti.right >= c_left + 0.58 * cw
                                    && ti.w() >= 0.58 * cw
                                    && ti.h() <= 0.36 * ch
                                    && ti.top >= c_top + 0.52 * ch
                                    && ti.top >= hz.top + 0.45 * ch
                                    && (ti_lr || ti_rl);
                                if ti_ok {
                                    let mut seq = vec![hz_id, szzg_id];
                                    if let Some(&st_id) = stub_ids.first() {
                                        seq.push(st_id);
                                    }
                                    seq.push(ti_id);
                                    let mut slots: Vec<Option<BatchBox>> =
                                        cell.into_iter().map(Some).collect();
                                    let batches: Vec<BatchBox> =
                                        seq.into_iter().map(|i| slots[i].take().unwrap()).collect();
                                    let refs: Vec<&[BatchBox]> =
                                        batches.iter().map(std::slice::from_ref).collect();
                                    mark_canonical(&refs, strokes, cell_canonical);
                                    for batch in batches {
                                        *cursor = *strokes[*batch.indices.last().unwrap()]
                                            .pts
                                            .last()
                                            .unwrap();
                                        order.extend(batch.indices);
                                    }
                                    return;
                                }
                            }
                        }
                    }

                    // Case B: fused upper `横折+竖折` pocket `uhz` + lower-right `折钩` `lhk` + `底提` `ti`
                    // (e.g. `驰`/`骚`/`骆`/`驴`/`验`/`驻` where `竖折` merges into `上横折`).
                    let batch_arc_len = |b: &BatchBox| -> f64 {
                        let mut sum = 0.0;
                        for &si in &b.indices {
                            if strokes[si].kind == Kind::Extra {
                                continue;
                            }
                            let pts = &strokes[si].pts;
                            for w in pts.windows(2) {
                                sum += (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
                            }
                        }
                        sum
                    };
                    let uhz_cands: Vec<usize> = core_ids
                        .iter()
                        .copied()
                        .filter(|&i| {
                            let u = &cell[i];
                            u.top <= c_top + 0.06 * ch
                                && u.bottom >= c_top + 0.44 * ch
                                && u.bottom <= c_top + 0.64 * ch
                                && u.left <= c_left + 0.34 * cw
                                && u.right >= c_left + 0.68 * cw
                                && u.w() >= 0.54 * cw
                                && u.h() >= 0.42 * ch
                                && batch_arc_len(u) >= 1.35 * cw + 0.70 * ch
                        })
                        .collect();
                    if uhz_cands.len() == 1 {
                        let uhz_id = uhz_cands[0];
                        let uhz = &cell[uhz_id];
                        let lhk_cands: Vec<usize> = core_ids
                            .iter()
                            .copied()
                            .filter(|&i| {
                                if i == uhz_id {
                                    return false;
                                }
                                let l = &cell[i];
                                let lp0 = p_start(l);
                                let lp1 = p_end(l);
                                l.top >= uhz.bottom - 0.12 * ch
                                    && l.top <= uhz.bottom + 0.10 * ch
                                    && l.bottom >= c_top + 0.94 * ch
                                    && l.h() >= 0.36 * ch
                                    && l.left >= c_left + 0.34 * cw
                                    && l.right >= c_right - 0.08 * cw
                                    && lp0[0] >= c_left + 0.58 * cw
                                    && lp0[1] <= l.top + 0.16 * ch
                                    && lp1[1] >= c_top + 0.84 * ch
                                    && (lp1[0] <= l.right - 0.08 * cw || l.w() >= 0.24 * cw)
                            })
                            .collect();
                        if lhk_cands.len() == 1 {
                            let lhk_id = lhk_cands[0];
                            let lhk = &cell[lhk_id];
                            if let Some(&ti_id) =
                                core_ids.iter().find(|&&i| i != uhz_id && i != lhk_id)
                            {
                                let ti = &cell[ti_id];
                                let tp0 = p_start(ti);
                                let tp1 = p_end(ti);
                                let ti_lr = tp0[0] <= c_left + 0.26 * cw
                                    && tp1[0] >= c_left + 0.54 * cw
                                    && tp1[0] - tp0[0] >= 0.50 * cw
                                    && tp1[1] <= tp0[1] + 0.08 * ch
                                    && tp0[1] - tp1[1] <= 0.36 * ch;
                                let ti_rl = tp1[0] <= c_left + 0.26 * cw
                                    && tp0[0] >= c_left + 0.54 * cw
                                    && tp0[0] - tp1[0] >= 0.50 * cw
                                    && tp0[1] <= tp1[1] + 0.08 * ch
                                    && tp1[1] - tp0[1] <= 0.36 * ch;
                                let ti_ok = ti.left <= c_left + 0.26 * cw
                                    && ti.right >= c_left + 0.54 * cw
                                    && ti.w() >= 0.52 * cw
                                    && ti.h() <= 0.36 * ch
                                    && ti.top >= c_top + 0.54 * ch
                                    && ti.bottom <= lhk.bottom - 0.06 * ch
                                    && (ti_lr || ti_rl);
                                if ti_ok {
                                    let mut seq = vec![uhz_id, lhk_id];
                                    if let Some(&st_id) = stub_ids.first() {
                                        seq.push(st_id);
                                    }
                                    seq.push(ti_id);
                                    let mut slots: Vec<Option<BatchBox>> =
                                        cell.into_iter().map(Some).collect();
                                    let batches: Vec<BatchBox> =
                                        seq.into_iter().map(|i| slots[i].take().unwrap()).collect();
                                    let refs: Vec<&[BatchBox]> =
                                        batches.iter().map(std::slice::from_ref).collect();
                                    mark_canonical(&refs, strokes, cell_canonical);
                                    for batch in batches {
                                        *cursor = *strokes[*batch.indices.last().unwrap()]
                                            .pts
                                            .last()
                                            .unwrap();
                                        order.extend(batch.indices);
                                    }
                                    return;
                                }
                            }
                        }
                    }
                }
            }

            // 0a-10. `斤` and right-side/enclosed `斤` (`斤`/`斯`/`新`/`祈`/`断`/`斧`/`斩`/`折`/`听`/`近`/`欣`/`所`/`匠`):
            // canonical order `顶平撇 -> 左竖撇 -> [微碎笔] -> 中横 -> 右竖`.
            // Strictly bypassed for `Kind::Native` via `all_centerline`. Supports both normal R->L
            // and reversed L->R traced `顶平撇` (matching `Rule 0a-7`/`0a-9` without mutating
            // immutable `strokes`). Requiring `right_stem.top >= mid_bar.top - 0.08*ch` (T-junction
            // hanging strictly below `mid_bar`) excludes `千`/`升`/`牛`/`生`/`手`/`毛`, while the
            // straight vertical `right_stem` excludes `反`/`后`/`盾`/`户`/`尺`/`尸`/`失`/`矢`.
            if (4..=5).contains(&cell.len()) {
                let mut stub_ids = Vec::new();
                let mut core_ids = Vec::new();
                for (i, b) in cell.iter().enumerate() {
                    if b.w() <= 0.12 * cw && b.h() <= 0.10 * ch {
                        stub_ids.push(i);
                    } else {
                        core_ids.push(i);
                    }
                }
                let stub_ok = stub_ids.is_empty()
                    || (stub_ids.len() == 1
                        && cell[stub_ids[0]].left <= c_left + 0.45 * cw
                        && cell[stub_ids[0]].bottom <= c_top + 0.55 * ch);
                if core_ids.len() == 4 && stub_ok {
                    let tp_cands: Vec<usize> = core_ids
                        .iter()
                        .copied()
                        .filter(|&i| {
                            let tp = &cell[i];
                            let p0 = p_start(tp);
                            let p1 = p_end(tp);
                            let rl = p0[0] > p1[0] + 0.24 * cw && p1[1] >= p0[1] + 0.04 * ch;
                            let lr = p1[0] > p0[0] + 0.24 * cw && p0[1] >= p1[1] + 0.04 * ch;
                            tp.top <= c_top + 0.12 * ch
                                && tp.bottom <= c_top + 0.36 * ch
                                && tp.w() >= 0.32 * cw
                                && tp.h() <= 0.30 * ch
                                && (rl || lr)
                        })
                        .collect();
                    if tp_cands.len() == 1 {
                        let tp_id = tp_cands[0];
                        let tp = &cell[tp_id];
                        let ls_cands: Vec<usize> = core_ids
                            .iter()
                            .copied()
                            .filter(|&i| {
                                if i == tp_id {
                                    return false;
                                }
                                let ls = &cell[i];
                                let p0 = p_start(ls);
                                let p1 = p_end(ls);
                                ls.left <= c_left + 0.24 * cw
                                    && ls.right <= c_left + 0.56 * cw
                                    && ls.top >= tp.top + 0.06 * ch
                                    && ls.top <= c_top + 0.38 * ch
                                    && ls.bottom >= c_top + 0.78 * ch
                                    && ls.h() >= 0.55 * ch
                                    && p1[1] > p0[1] + 0.45 * ch
                                    && p1[0] <= p0[0] + 0.05 * cw
                            })
                            .collect();
                        if ls_cands.len() == 1 {
                            let ls_id = ls_cands[0];
                            let ls = &cell[ls_id];
                            let mb_cands: Vec<usize> = core_ids
                                .iter()
                                .copied()
                                .filter(|&i| {
                                    if i == tp_id || i == ls_id {
                                        return false;
                                    }
                                    let mb = &cell[i];
                                    let p0 = p_start(mb);
                                    let p1 = p_end(mb);
                                    mb.left >= c_left + 0.12 * cw
                                        && mb.left <= ls.right + 0.12 * cw
                                        && mb.right >= c_right - 0.12 * cw
                                        && mb.w() >= 0.42 * cw
                                        && mb.h() <= 0.18 * ch
                                        && mb.top >= c_top + 0.26 * ch
                                        && mb.bottom <= c_top + 0.62 * ch
                                        && p1[0] > p0[0] + 0.36 * cw
                                })
                                .collect();
                            if mb_cands.len() == 1 {
                                let mb_id = mb_cands[0];
                                let mb = &cell[mb_id];
                                if let Some(&rs_id) = core_ids
                                    .iter()
                                    .find(|&&i| i != tp_id && i != ls_id && i != mb_id)
                                {
                                    let rs = &cell[rs_id];
                                    let p0 = p_start(rs);
                                    let p1 = p_end(rs);
                                    let rs_ok = rs.top >= mb.top - 0.08 * ch
                                        && rs.top <= mb.bottom + 0.10 * ch
                                        && rs.bottom >= c_top + 0.86 * ch
                                        && rs.h() >= 0.42 * ch
                                        && rs.w() <= 0.24 * cw
                                        && rs.cx() >= c_left + 0.45 * cw
                                        && rs.cx() >= ls.right + 0.08 * cw
                                        && p1[1] > p0[1] + 0.36 * ch;
                                    if rs_ok {
                                        let mut seq = vec![tp_id, ls_id];
                                        if let Some(&st_id) = stub_ids.first() {
                                            seq.push(st_id);
                                        }
                                        seq.extend([mb_id, rs_id]);
                                        let mut slots: Vec<Option<BatchBox>> =
                                            cell.into_iter().map(Some).collect();
                                        let batches: Vec<BatchBox> = seq
                                            .into_iter()
                                            .map(|i| slots[i].take().unwrap())
                                            .collect();
                                        let refs: Vec<&[BatchBox]> =
                                            batches.iter().map(std::slice::from_ref).collect();
                                        mark_canonical(&refs, strokes, cell_canonical);
                                        for batch in batches {
                                            *cursor = *strokes[*batch.indices.last().unwrap()]
                                                .pts
                                                .last()
                                                .unwrap();
                                            order.extend(batch.indices);
                                        }
                                        return;
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // 0a-11. `牛` (`左短撇 -> 上短横 -> 下长横 -> 中竖`), `牜` (`牛字旁`:
            // `左短撇 -> 上短横 -> 竖 -> 提`, covering intact stem+ti, split ti tip, and split
            // upper/lower stem), and `生` (`左短撇 -> 上横 -> 中横 -> 中竖 -> 底长横`).
            // Strictly bypassed for `Kind::Native` via `all_centerline`, never mutates immutable
            // `strokes`, and validates optional micro-stub proximity against core strokes.
            if (4..=6).contains(&cell.len()) {
                let mut stub_ids = Vec::new();
                let mut core_ids = Vec::new();
                for (i, b) in cell.iter().enumerate() {
                    if b.w() <= 0.12 * cw && b.h() <= 0.10 * ch {
                        stub_ids.push(i);
                    } else {
                        core_ids.push(i);
                    }
                }
                let stub_ok = stub_ids.is_empty()
                    || (stub_ids.len() == 1 && {
                        let sb = &cell[stub_ids[0]];
                        core_ids.iter().any(|&ci| {
                            let cb = &cell[ci];
                            sb.left <= cb.right + 0.10 * cw
                                && sb.right >= cb.left - 0.10 * cw
                                && sb.top <= cb.bottom + 0.10 * ch
                                && sb.bottom >= cb.top - 0.10 * ch
                        })
                    });
                if stub_ok && (4..=5).contains(&core_ids.len()) {
                    let mut matched: Option<Vec<usize>> = None;

                    // Branch A: `牛` (standalone & subcells such as `件`/`解`/`犁`/`牟`/`牢`).
                    if core_ids.len() == 4 {
                        let pie_cands: Vec<usize> = core_ids
                            .iter()
                            .copied()
                            .filter(|&i| {
                                let pie = &cell[i];
                                let p0 = p_start(pie);
                                let p1 = p_end(pie);
                                pie.left <= c_left + 0.20 * cw
                                    && pie.right <= c_left + 0.42 * cw
                                    && pie.top <= c_top + 0.30 * ch
                                    && pie.bottom >= c_top + 0.34 * ch
                                    && pie.bottom <= c_top + 0.72 * ch
                                    && pie.h() >= 0.24 * ch
                                    && pie.w() <= 0.38 * cw
                                    && p0[0] >= p1[0] + 0.08 * cw
                                    && p1[1] >= p0[1] + 0.22 * ch
                            })
                            .collect();
                        if pie_cands.len() == 1 {
                            let pie_id = pie_cands[0];
                            let pie = &cell[pie_id];
                            let ub_cands: Vec<usize> = core_ids
                                .iter()
                                .copied()
                                .filter(|&i| {
                                    if i == pie_id {
                                        return false;
                                    }
                                    let ub = &cell[i];
                                    let p0 = p_start(ub);
                                    let p1 = p_end(ub);
                                    ub.left >= pie.left + 0.06 * cw
                                        && ub.left <= pie.right + 0.10 * cw
                                        && ub.right >= c_left + 0.68 * cw
                                        && ub.right <= c_right - 0.03 * cw
                                        && ub.w() >= 0.42 * cw
                                        && ub.h() <= 0.16 * ch
                                        && ub.top >= c_top + 0.14 * ch
                                        && ub.bottom <= c_top + 0.48 * ch
                                        && ub.cy() >= pie.top + 0.04 * ch
                                        && ub.cy() <= pie.bottom + 0.04 * ch
                                        && p1[0] >= p0[0] + 0.38 * cw
                                })
                                .collect();
                            if ub_cands.len() == 1 {
                                let ub_id = ub_cands[0];
                                let ub = &cell[ub_id];
                                let lb_cands: Vec<usize> = core_ids
                                    .iter()
                                    .copied()
                                    .filter(|&i| {
                                        if i == pie_id || i == ub_id {
                                            return false;
                                        }
                                        let lb = &cell[i];
                                        let p0 = p_start(lb);
                                        let p1 = p_end(lb);
                                        lb.left <= c_left + 0.14 * cw
                                            && lb.right >= c_right - 0.05 * cw
                                            && lb.w() >= 0.80 * cw
                                            && lb.w() >= ub.w() + 0.08 * cw
                                            && lb.left <= ub.left - 0.08 * cw
                                            && lb.h() <= 0.16 * ch
                                            && lb.top >= ub.bottom + 0.10 * ch
                                            && lb.bottom <= c_top + 0.74 * ch
                                            && p1[0] >= p0[0] + 0.70 * cw
                                    })
                                    .collect();
                                if lb_cands.len() == 1 {
                                    let lb_id = lb_cands[0];
                                    let lb = &cell[lb_id];
                                    if let Some(&stem_id) = core_ids
                                        .iter()
                                        .find(|&&i| i != pie_id && i != ub_id && i != lb_id)
                                    {
                                        let stem = &cell[stem_id];
                                        let p0 = p_start(stem);
                                        let p1 = p_end(stem);
                                        if stem.top <= c_top + 0.10 * ch
                                            && stem.top <= ub.top - 0.10 * ch
                                            && stem.bottom >= c_bottom - 0.05 * ch
                                            && stem.bottom >= lb.bottom + 0.22 * ch
                                            && stem.cx() >= c_left + 0.34 * cw
                                            && stem.cx() <= c_left + 0.64 * cw
                                            && stem.cx() >= pie.right - 0.04 * cw
                                            && stem.w() <= 0.20 * cw
                                            && stem.h() >= 0.82 * ch
                                            && p1[1] >= p0[1] + 0.76 * ch
                                        {
                                            matched = Some(vec![pie_id, ub_id, lb_id, stem_id]);
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // Branch B: `牜` (`牛字旁`: `左短撇 -> 上短横 -> 竖 -> 提`).
                    if matched.is_none() && ch >= 1.30 * cw {
                        let pie_cands: Vec<usize> = core_ids
                            .iter()
                            .copied()
                            .filter(|&i| {
                                let pie = &cell[i];
                                let p0 = p_start(pie);
                                let p1 = p_end(pie);
                                pie.left <= c_left + 0.20 * cw
                                    && pie.right <= c_left + 0.45 * cw
                                    && pie.top <= c_top + 0.26 * ch
                                    && pie.bottom >= c_top + 0.36 * ch
                                    && pie.bottom <= c_top + 0.65 * ch
                                    && pie.h() >= 0.24 * ch
                                    && p0[0] >= p1[0] + 0.08 * cw
                                    && p1[1] >= p0[1] + 0.22 * ch
                            })
                            .collect();
                        if pie_cands.len() == 1 {
                            let pie_id = pie_cands[0];
                            let pie = &cell[pie_id];
                            let ub_cands: Vec<usize> = core_ids
                                .iter()
                                .copied()
                                .filter(|&i| {
                                    if i == pie_id {
                                        return false;
                                    }
                                    let ub = &cell[i];
                                    let p0 = p_start(ub);
                                    let p1 = p_end(ub);
                                    ub.left >= pie.left + 0.08 * cw
                                        && ub.left <= pie.right + 0.14 * cw
                                        && ub.right >= c_right - 0.16 * cw
                                        && ub.w() >= 0.50 * cw
                                        && ub.h() <= 0.14 * ch
                                        && ub.top >= c_top + 0.20 * ch
                                        && ub.bottom <= c_top + 0.44 * ch
                                        && ub.cy() >= pie.top + 0.04 * ch
                                        && ub.cy() <= pie.bottom + 0.04 * ch
                                        && p1[0] >= p0[0] + 0.45 * cw
                                })
                                .collect();
                            if ub_cands.len() == 1 {
                                let ub_id = ub_cands[0];
                                let ub = &cell[ub_id];
                                let rem: Vec<usize> = core_ids
                                    .iter()
                                    .copied()
                                    .filter(|&i| i != pie_id && i != ub_id)
                                    .collect();
                                let is_full_stem = |i: usize| -> bool {
                                    let stem = &cell[i];
                                    let p0 = p_start(stem);
                                    let p1 = p_end(stem);
                                    stem.top <= c_top + 0.08 * ch
                                        && stem.top <= ub.top - 0.12 * ch
                                        && stem.bottom >= c_bottom - 0.05 * ch
                                        && stem.h() >= 0.85 * ch
                                        && stem.w() <= 0.28 * cw
                                        && stem.cx() >= c_left + 0.40 * cw
                                        && stem.cx() <= c_left + 0.78 * cw
                                        && p1[1] >= p0[1] + 0.80 * ch
                                };
                                if rem.len() == 2 {
                                    // B1: intact `stem` + `ti`.
                                    let stem_cands: Vec<usize> =
                                        rem.iter().copied().filter(|&i| is_full_stem(i)).collect();
                                    if stem_cands.len() == 1 {
                                        let stem_id = stem_cands[0];
                                        let stem = &cell[stem_id];
                                        let ti_id =
                                            rem.iter().copied().find(|&i| i != stem_id).unwrap();
                                        let ti = &cell[ti_id];
                                        let tp0 = p_start(ti);
                                        let tp1 = p_end(ti);
                                        let lr = tp1[0] > tp0[0] + 0.32 * cw
                                            && tp0[1] >= tp1[1] + 0.01 * ch;
                                        let rl = tp0[0] > tp1[0] + 0.32 * cw
                                            && tp1[1] >= tp0[1] + 0.01 * ch;
                                        if ti.left <= c_left + 0.14 * cw
                                            && ti.right >= stem.left - 0.06 * cw
                                            && ti.w() >= 0.40 * cw
                                            && ti.h() <= 0.30 * ch
                                            && ti.top >= ub.bottom + 0.12 * ch
                                            && ti.bottom <= c_top + 0.82 * ch
                                            && (lr || rl)
                                        {
                                            matched = Some(vec![pie_id, ub_id, stem_id, ti_id]);
                                        }
                                    }
                                } else if rem.len() == 3 {
                                    // B2: intact `stem` + split `left_ti` + `right_ti_tip`.
                                    let stem_cands: Vec<usize> =
                                        rem.iter().copied().filter(|&i| is_full_stem(i)).collect();
                                    if stem_cands.len() == 1 {
                                        let stem_id = stem_cands[0];
                                        let stem = &cell[stem_id];
                                        let others: Vec<usize> =
                                            rem.iter().copied().filter(|&i| i != stem_id).collect();
                                        let check_b2 = |lti_id: usize, rti_id: usize| -> bool {
                                            let lti = &cell[lti_id];
                                            let rti = &cell[rti_id];
                                            let ltp0 = p_start(lti);
                                            let ltp1 = p_end(lti);
                                            lti.left <= c_left + 0.10 * cw
                                                && lti.right >= stem.left - 0.06 * cw
                                                && lti.right <= stem.right + 0.08 * cw
                                                && lti.w() >= 0.35 * cw
                                                && lti.h() <= 0.24 * ch
                                                && lti.top >= ub.bottom + 0.16 * ch
                                                && lti.bottom <= c_top + 0.84 * ch
                                                && ltp1[0] > ltp0[0] + 0.30 * cw
                                                && ltp0[1] >= ltp1[1] + 0.01 * ch
                                                && rti.left >= stem.left - 0.04 * cw
                                                && rti.right >= stem.right + 0.12 * cw
                                                && rti.w() >= 0.15 * cw
                                                && rti.h() <= 0.16 * ch
                                                && rti.top >= ub.bottom + 0.10 * ch
                                                && rti.bottom <= lti.bottom + 0.04 * ch
                                                && rti.top <= lti.top + 0.04 * ch
                                        };
                                        if check_b2(others[0], others[1]) {
                                            matched = Some(vec![
                                                pie_id, ub_id, stem_id, others[0], others[1],
                                            ]);
                                        } else if check_b2(others[1], others[0]) {
                                            matched = Some(vec![
                                                pie_id, ub_id, stem_id, others[1], others[0],
                                            ]);
                                        }
                                    } else {
                                        // B3: split `upper_stem` + `lower_stem` + intact `full_ti`.
                                        let ti_cands: Vec<usize> = rem
                                            .iter()
                                            .copied()
                                            .filter(|&i| {
                                                let ti = &cell[i];
                                                let tp0 = p_start(ti);
                                                let tp1 = p_end(ti);
                                                let lr = tp1[0] > tp0[0] + 0.72 * cw
                                                    && tp0[1] >= tp1[1] + 0.10 * ch;
                                                let rl = tp0[0] > tp1[0] + 0.72 * cw
                                                    && tp1[1] >= tp0[1] + 0.10 * ch;
                                                ti.left <= c_left + 0.12 * cw
                                                    && ti.right >= c_right - 0.08 * cw
                                                    && ti.w() >= 0.82 * cw
                                                    && ti.h() >= 0.14 * ch
                                                    && ti.h() <= 0.36 * ch
                                                    && ti.top >= ub.bottom + 0.08 * ch
                                                    && ti.bottom <= c_top + 0.84 * ch
                                                    && (lr || rl)
                                            })
                                            .collect();
                                        if ti_cands.len() == 1 {
                                            let ti_id = ti_cands[0];
                                            let ti = &cell[ti_id];
                                            let mut stems: Vec<usize> = rem
                                                .iter()
                                                .copied()
                                                .filter(|&i| i != ti_id)
                                                .collect();
                                            stems.sort_by(|&a, &b| {
                                                cell[a].top.total_cmp(&cell[b].top)
                                            });
                                            let (us_id, ls_id) = (stems[0], stems[1]);
                                            let us = &cell[us_id];
                                            let ls = &cell[ls_id];
                                            let usp0 = p_start(us);
                                            let usp1 = p_end(us);
                                            let lsp0 = p_start(ls);
                                            let lsp1 = p_end(ls);
                                            if us.top <= c_top + 0.08 * ch
                                                && us.top <= ub.top - 0.12 * ch
                                                && us.bottom >= ub.bottom + 0.12 * ch
                                                && us.bottom <= ti.bottom + 0.06 * ch
                                                && us.w() <= 0.30 * cw
                                                && us.cx() >= c_left + 0.38 * cw
                                                && us.cx() <= c_left + 0.78 * cw
                                                && usp1[1] >= usp0[1] + 0.36 * ch
                                                && ls.top >= ti.top - 0.06 * ch
                                                && ls.top <= us.bottom + 0.16 * ch
                                                && ls.bottom >= c_bottom - 0.05 * ch
                                                && ls.w() <= 0.28 * cw
                                                && (ls.cx() - us.cx()).abs() <= 0.16 * cw
                                                && lsp1[1] >= lsp0[1] + 0.24 * ch
                                            {
                                                matched =
                                                    Some(vec![pie_id, ub_id, us_id, ls_id, ti_id]);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // Branch C: `生` (standalone & right-side `生` such as `牲`/`胜`/`姓`).
                    if matched.is_none() && core_ids.len() == 5 {
                        let pie_cands: Vec<usize> = core_ids
                            .iter()
                            .copied()
                            .filter(|&i| {
                                let pie = &cell[i];
                                let p0 = p_start(pie);
                                let p1 = p_end(pie);
                                pie.left <= c_left + 0.20 * cw
                                    && pie.right <= c_left + 0.38 * cw
                                    && pie.top >= c_top + 0.06 * ch
                                    && pie.top <= c_top + 0.30 * ch
                                    && pie.bottom >= c_top + 0.42 * ch
                                    && pie.bottom <= c_top + 0.72 * ch
                                    && pie.h() >= 0.24 * ch
                                    && p0[0] >= p1[0] + 0.08 * cw
                                    && p1[1] >= p0[1] + 0.22 * ch
                            })
                            .collect();
                        if pie_cands.len() == 1 {
                            let pie_id = pie_cands[0];
                            let pie = &cell[pie_id];
                            let stem_cands: Vec<usize> = core_ids
                                .iter()
                                .copied()
                                .filter(|&i| {
                                    if i == pie_id {
                                        return false;
                                    }
                                    let stem = &cell[i];
                                    let p0 = p_start(stem);
                                    let p1 = p_end(stem);
                                    stem.top <= c_top + 0.08 * ch
                                        && stem.top <= pie.top - 0.04 * ch
                                        && stem.bottom >= c_bottom - 0.12 * ch
                                        && stem.cx() >= c_left + 0.38 * cw
                                        && stem.cx() <= c_left + 0.64 * cw
                                        && stem.w() <= 0.18 * cw
                                        && stem.h() >= 0.80 * ch
                                        && p1[1] >= p0[1] + 0.76 * ch
                                })
                                .collect();
                            if stem_cands.len() == 1 {
                                let stem_id = stem_cands[0];
                                let stem = &cell[stem_id];
                                let mut bars: Vec<usize> = core_ids
                                    .iter()
                                    .copied()
                                    .filter(|&i| i != pie_id && i != stem_id)
                                    .collect();
                                bars.sort_by(|&a, &b| cell[a].cy().total_cmp(&cell[b].cy()));
                                let (ub_id, mb_id, bb_id) = (bars[0], bars[1], bars[2]);
                                let ub = &cell[ub_id];
                                let mb = &cell[mb_id];
                                let bb = &cell[bb_id];
                                let is_lr_bar = |b: &BatchBox| {
                                    let p0 = p_start(b);
                                    let p1 = p_end(b);
                                    b.h() <= 0.14 * ch && p1[0] >= p0[0] + 0.42 * cw
                                };
                                if is_lr_bar(ub)
                                    && is_lr_bar(mb)
                                    && is_lr_bar(bb)
                                    && ub.left >= pie.left + 0.06 * cw
                                    && ub.left <= pie.right + 0.08 * cw
                                    && ub.right >= c_left + 0.74 * cw
                                    && ub.right <= c_right - 0.04 * cw
                                    && ub.top >= stem.top + 0.16 * ch
                                    && ub.bottom <= c_top + 0.46 * ch
                                    && ub.cy() >= pie.top + 0.04 * ch
                                    && ub.cy() <= pie.bottom + 0.04 * ch
                                    && stem.top <= ub.top - 0.12 * ch
                                    && mb.left >= c_left + 0.12 * cw
                                    && mb.right >= c_left + 0.70 * cw
                                    && mb.right <= c_right - 0.04 * cw
                                    && mb.top >= ub.bottom + 0.14 * ch
                                    && mb.bottom <= c_top + 0.76 * ch
                                    && bb.left <= c_left + 0.06 * cw
                                    && bb.right >= c_right - 0.04 * cw
                                    && bb.w() >= 0.90 * cw
                                    && bb.w() >= ub.w() + 0.08 * cw
                                    && bb.w() >= mb.w() + 0.08 * cw
                                    && bb.top >= c_bottom - 0.14 * ch
                                    && bb.top >= mb.bottom + 0.16 * ch
                                {
                                    matched = Some(vec![pie_id, ub_id, mb_id, stem_id, bb_id]);
                                }
                            }
                        }
                    }

                    if let Some(mut seq) = matched {
                        if let Some(&st_id) = stub_ids.first() {
                            let sb = &cell[st_id];
                            let (sx, sy) = (sb.cx(), sb.cy());
                            let best_pos = seq
                                .iter()
                                .enumerate()
                                .min_by(|(_, a), (_, b)| {
                                    let dist2 = |ci: usize| {
                                        let cb = &cell[ci];
                                        let px = sx.clamp(cb.left, cb.right);
                                        let py = sy.clamp(cb.top, cb.bottom);
                                        (sx - px).powi(2) + (sy - py).powi(2)
                                    };
                                    dist2(**a).total_cmp(&dist2(**b))
                                })
                                .map(|(pos, _)| pos)
                                .unwrap_or(seq.len() - 1);
                            seq.insert(best_pos + 1, st_id);
                        }
                        let mut slots: Vec<Option<BatchBox>> = cell.into_iter().map(Some).collect();
                        let batches: Vec<BatchBox> =
                            seq.into_iter().map(|i| slots[i].take().unwrap()).collect();
                        let refs: Vec<&[BatchBox]> =
                            batches.iter().map(std::slice::from_ref).collect();
                        mark_canonical(&refs, strokes, cell_canonical);
                        for batch in batches {
                            *cursor = *strokes[*batch.indices.last().unwrap()].pts.last().unwrap();
                            order.extend(batch.indices);
                        }
                        return;
                    }
                }
            }

            // 0a-12. `石` & `石字旁` (`横 -> 撇 -> 口左竖 -> 口横折 (or 口上横 -> 口右竖) -> 口底横`).
            // Covers standard 3-stroke `口` (K1), corner-split 4-stroke `口` (K2), and fused 3-wall
            // `コ` + optional bottom-right tail (K3). Strictly bypassed for `Kind::Native` via
            // `all_centerline`, never mutates immutable `strokes`, and validates optional micro-stub
            // proximity against core strokes.
            if (4..=7).contains(&cell.len()) {
                let mut stub_ids = Vec::new();
                let mut core_ids = Vec::new();
                for (i, b) in cell.iter().enumerate() {
                    if b.w() <= 0.12 * cw && b.h() <= 0.10 * ch {
                        stub_ids.push(i);
                    } else {
                        core_ids.push(i);
                    }
                }
                let stub_ok = stub_ids.is_empty()
                    || (stub_ids.len() == 1 && {
                        let sb = &cell[stub_ids[0]];
                        core_ids.iter().any(|&ci| {
                            let cb = &cell[ci];
                            sb.left <= cb.right + 0.10 * cw
                                && sb.right >= cb.left - 0.10 * cw
                                && sb.top <= cb.bottom + 0.10 * ch
                                && sb.bottom >= cb.top - 0.10 * ch
                        })
                    });
                if stub_ok && (4..=6).contains(&core_ids.len()) {
                    let tb_cands: Vec<usize> = core_ids
                        .iter()
                        .copied()
                        .filter(|&i| {
                            let tb = &cell[i];
                            let p0 = p_start(tb);
                            let p1 = p_end(tb);
                            tb.top <= c_top + 0.05 * ch
                                && tb.bottom <= c_top + 0.16 * ch
                                && tb.h() <= 0.14 * ch
                                && tb.left <= c_left + 0.20 * cw
                                && tb.right >= c_right - 0.15 * cw
                                && tb.w() >= 0.68 * cw
                                && p1[0] >= p0[0] + 0.60 * cw
                        })
                        .collect();
                    if tb_cands.len() == 1 {
                        let tb_id = tb_cands[0];
                        let tb = &cell[tb_id];
                        let pie_cands: Vec<usize> = core_ids
                            .iter()
                            .copied()
                            .filter(|&i| {
                                if i == tb_id {
                                    return false;
                                }
                                let pie = &cell[i];
                                let p0 = p_start(pie);
                                let p1 = p_end(pie);
                                pie.top >= tb.top + 0.01 * ch
                                    && pie.top <= tb.bottom + 0.08 * ch
                                    && p0[0] >= c_left + 0.34 * cw
                                    && p0[0] <= c_left + 0.72 * cw
                                    && p0[0] >= tb.left + 0.20 * cw
                                    && pie.left <= c_left + 0.10 * cw
                                    && p1[0] <= c_left + 0.12 * cw
                                    && pie.bottom >= c_top + 0.62 * ch
                                    && pie.bottom <= c_top + 0.90 * ch
                                    && pie.h() >= 0.52 * ch
                                    && p0[0] >= p1[0] + 0.26 * cw
                                    && p1[1] >= p0[1] + 0.48 * ch
                            })
                            .collect();
                        if pie_cands.len() == 1 {
                            let pie_id = pie_cands[0];
                            let pie = &cell[pie_id];
                            let rem: Vec<usize> = core_ids
                                .iter()
                                .copied()
                                .filter(|&i| i != tb_id && i != pie_id)
                                .collect();
                            if (2..=4).contains(&rem.len()) {
                                let (mut kl, mut kt, mut kr, mut kb) = (
                                    f64::INFINITY,
                                    f64::INFINITY,
                                    f64::NEG_INFINITY,
                                    f64::NEG_INFINITY,
                                );
                                for &i in &rem {
                                    let b = &cell[i];
                                    kl = kl.min(b.left);
                                    kt = kt.min(b.top);
                                    kr = kr.max(b.right);
                                    kb = kb.max(b.bottom);
                                }
                                let kou_bounds_ok = kl >= c_left + 0.18 * cw
                                    && kl <= pie.right + 0.08 * cw
                                    && kr >= c_right - 0.14 * cw
                                    && kt >= c_top + 0.36 * ch
                                    && kt <= c_top + 0.58 * ch
                                    && pie.bottom >= kt + 0.10 * ch
                                    && kb >= c_bottom - 0.04 * ch;
                                if kou_bounds_ok {
                                    let is_kou_lv = |i: usize| -> bool {
                                        let lv = &cell[i];
                                        let p0 = p_start(lv);
                                        let p1 = p_end(lv);
                                        lv.left <= kl + 0.10 * cw
                                            && lv.w() <= 0.26 * cw
                                            && lv.right <= kl + 0.30 * cw
                                            && lv.top >= kt - 0.02 * ch
                                            && lv.top <= kt + 0.20 * ch
                                            && lv.bottom >= kb - 0.15 * ch
                                            && lv.h() >= 0.34 * ch
                                            && p1[1] >= p0[1] + 0.28 * ch
                                    };
                                    let is_kou_bb = |b: &BatchBox, lv: &BatchBox| -> bool {
                                        let bbp0 = p_start(b);
                                        let bbp1 = p_end(b);
                                        b.left >= lv.left - 0.02 * cw
                                            && b.left <= lv.right + 0.16 * cw
                                            && b.right >= kr - 0.22 * cw
                                            && b.w() >= 0.24 * cw
                                            && b.h() <= 0.14 * ch
                                            && b.top >= kb - 0.20 * ch
                                            && b.top >= kt + 0.24 * ch
                                            && bbp1[0] >= bbp0[0] + 0.20 * cw
                                    };
                                    let lv_cands: Vec<usize> =
                                        rem.iter().copied().filter(|&i| is_kou_lv(i)).collect();
                                    let mut matched: Option<Vec<usize>> = None;
                                    if lv_cands.len() == 1 {
                                        let lv_id = lv_cands[0];
                                        let lv = &cell[lv_id];
                                        let others: Vec<usize> =
                                            rem.iter().copied().filter(|&i| i != lv_id).collect();

                                        // K1: standard 3-stroke `口` (`lv -> hz -> bb`).
                                        if others.len() == 2 {
                                            let check_k1 = |hz_id: usize, bb_id: usize| -> bool {
                                                let hz = &cell[hz_id];
                                                let bb = &cell[bb_id];
                                                let hzp0 = p_start(hz);
                                                let hzp1 = p_end(hz);
                                                hz.left >= lv.left - 0.02 * cw
                                                    && hz.left <= lv.right + 0.14 * cw
                                                    && hz.right >= kr - 0.12 * cw
                                                    && hz.top <= kt + 0.06 * ch
                                                    && hz.bottom >= kt + 0.12 * ch
                                                    && hz.w() >= 0.30 * cw
                                                    && hz.h() >= 0.12 * ch
                                                    && hzp0[0] <= hz.left + 0.16 * cw
                                                    && hzp0[1] <= hz.top + 0.14 * ch
                                                    && hzp1[0] >= hz.right - 0.24 * cw
                                                    && hzp1[1] >= hz.bottom - 0.14 * ch
                                                    && is_kou_bb(bb, lv)
                                            };
                                            if check_k1(others[0], others[1]) {
                                                matched = Some(vec![
                                                    tb_id, pie_id, lv_id, others[0], others[1],
                                                ]);
                                            } else if check_k1(others[1], others[0]) {
                                                matched = Some(vec![
                                                    tb_id, pie_id, lv_id, others[1], others[0],
                                                ]);
                                            }
                                        }

                                        // K2: corner-split 4-stroke `口` (`lv -> ktb -> rv -> bb`).
                                        if matched.is_none() && others.len() == 3 {
                                            let ktb_cands: Vec<usize> = others
                                                .iter()
                                                .copied()
                                                .filter(|&i| {
                                                    let ktb = &cell[i];
                                                    let p0 = p_start(ktb);
                                                    let p1 = p_end(ktb);
                                                    ktb.left >= lv.left - 0.02 * cw
                                                        && ktb.left <= lv.right + 0.14 * cw
                                                        && ktb.right >= kr - 0.14 * cw
                                                        && ktb.w() >= 0.30 * cw
                                                        && ktb.h() <= 0.14 * ch
                                                        && ktb.top <= kt + 0.06 * ch
                                                        && p1[0] >= p0[0] + 0.24 * cw
                                                })
                                                .collect();
                                            if ktb_cands.len() == 1 {
                                                let ktb_id = ktb_cands[0];
                                                let ktb = &cell[ktb_id];
                                                let rest: Vec<usize> = others
                                                    .iter()
                                                    .copied()
                                                    .filter(|&i| i != ktb_id)
                                                    .collect();
                                                let check_k2 =
                                                    |rv_id: usize, bb_id: usize| -> bool {
                                                        let rv = &cell[rv_id];
                                                        let bb = &cell[bb_id];
                                                        let rvp0 = p_start(rv);
                                                        let rvp1 = p_end(rv);
                                                        rv.left >= kr - 0.24 * cw
                                                            && rv.w() <= 0.22 * cw
                                                            && rv.top >= kt - 0.02 * ch
                                                            && rv.top <= ktb.bottom + 0.12 * ch
                                                            && rv.bottom >= kb - 0.24 * ch
                                                            && rv.h() >= 0.26 * ch
                                                            && rvp1[1] >= rvp0[1] + 0.22 * ch
                                                            && is_kou_bb(bb, lv)
                                                            && bb.top >= ktb.bottom + 0.18 * ch
                                                    };
                                                if check_k2(rest[0], rest[1]) {
                                                    matched = Some(vec![
                                                        tb_id, pie_id, lv_id, ktb_id, rest[0],
                                                        rest[1],
                                                    ]);
                                                } else if check_k2(rest[1], rest[0]) {
                                                    matched = Some(vec![
                                                        tb_id, pie_id, lv_id, ktb_id, rest[1],
                                                        rest[0],
                                                    ]);
                                                }
                                            }
                                        }

                                        // K3: `lv` + fused 3-wall `コ` (+ optional bottom-right tail).
                                        if matched.is_none() && (1..=2).contains(&others.len()) {
                                            let cf_cands: Vec<usize> = others
                                                .iter()
                                                .copied()
                                                .filter(|&i| {
                                                    let cf = &cell[i];
                                                    let p0 = p_start(cf);
                                                    let p1 = p_end(cf);
                                                    cf.left >= lv.left - 0.02 * cw
                                                        && cf.left <= lv.right + 0.14 * cw
                                                        && cf.right >= kr - 0.24 * cw
                                                        && cf.w() >= 0.30 * cw
                                                        && cf.h() >= 0.36 * ch
                                                        && cf.top <= kt + 0.06 * ch
                                                        && cf.bottom >= kb - 0.16 * ch
                                                        && p0[0] <= cf.left + 0.16 * cw
                                                        && p0[1] <= cf.top + 0.14 * ch
                                                        && p1[1] >= cf.bottom - 0.14 * ch
                                                        && p1[0] <= cf.left + 0.26 * cw
                                                })
                                                .collect();
                                            if cf_cands.len() == 1 {
                                                let cf_id = cf_cands[0];
                                                let cf = &cell[cf_id];
                                                if others.len() == 1 {
                                                    matched =
                                                        Some(vec![tb_id, pie_id, lv_id, cf_id]);
                                                } else {
                                                    let bt_id = others
                                                        .iter()
                                                        .copied()
                                                        .find(|&i| i != cf_id)
                                                        .unwrap();
                                                    let bt = &cell[bt_id];
                                                    if bt.left >= cf.right - 0.08 * cw
                                                        && bt.w() <= 0.26 * cw
                                                        && bt.h() <= 0.12 * ch
                                                        && bt.top >= kb - 0.18 * ch
                                                    {
                                                        matched = Some(vec![
                                                            tb_id, pie_id, lv_id, cf_id, bt_id,
                                                        ]);
                                                    }
                                                }
                                            }
                                        }
                                    }

                                    if let Some(mut seq) = matched {
                                        if let Some(&st_id) = stub_ids.first() {
                                            let sb = &cell[st_id];
                                            let (sx, sy) = (sb.cx(), sb.cy());
                                            let best_pos = seq
                                                .iter()
                                                .enumerate()
                                                .min_by(|(_, a), (_, b)| {
                                                    let dist2 = |ci: usize| {
                                                        let cb = &cell[ci];
                                                        let px = sx.clamp(cb.left, cb.right);
                                                        let py = sy.clamp(cb.top, cb.bottom);
                                                        (sx - px).powi(2) + (sy - py).powi(2)
                                                    };
                                                    dist2(**a).total_cmp(&dist2(**b))
                                                })
                                                .map(|(pos, _)| pos)
                                                .unwrap_or(seq.len() - 1);
                                            seq.insert(best_pos + 1, st_id);
                                        }
                                        let mut slots: Vec<Option<BatchBox>> =
                                            cell.into_iter().map(Some).collect();
                                        let batches: Vec<BatchBox> = seq
                                            .into_iter()
                                            .map(|i| slots[i].take().unwrap())
                                            .collect();
                                        let refs: Vec<&[BatchBox]> =
                                            batches.iter().map(std::slice::from_ref).collect();
                                        mark_canonical(&refs, strokes, cell_canonical);
                                        for batch in batches {
                                            *cursor = *strokes[*batch.indices.last().unwrap()]
                                                .pts
                                                .last()
                                                .unwrap();
                                            order.extend(batch.indices);
                                        }
                                        return;
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // 0a-13. `虫` & `虫字旁` (`口 -> 中竖 -> 提 -> 点`).
            // Covers closed-loop `口` (C0), `lv` + 3-wall `横折横` (C1), standard 3-stroke `口` (C2),
            // and corner-split 4-stroke `口` (C3). Strictly bypassed for `Kind::Native` via
            // `all_centerline`, never mutates immutable `strokes`, and validates optional micro-stub
            // proximity against core strokes.
            if (4..=8).contains(&cell.len()) && ch >= 0.48 * cw {
                let mut stub_ids = Vec::new();
                let mut core_ids = Vec::new();
                for (i, b) in cell.iter().enumerate() {
                    if b.w() <= 0.16 * cw && b.h() <= 0.08 * ch {
                        stub_ids.push(i);
                    } else {
                        core_ids.push(i);
                    }
                }
                let stub_ok = stub_ids.is_empty()
                    || (stub_ids.len() == 1 && {
                        let sb = &cell[stub_ids[0]];
                        core_ids.iter().any(|&ci| {
                            let cb = &cell[ci];
                            sb.left <= cb.right + 0.10 * cw
                                && sb.right >= cb.left - 0.10 * cw
                                && sb.top <= cb.bottom + 0.10 * ch
                                && sb.bottom >= cb.top - 0.10 * ch
                        })
                    });
                if stub_ok && (4..=7).contains(&core_ids.len()) {
                    let cv_cands: Vec<usize> = core_ids
                        .iter()
                        .copied()
                        .filter(|&i| {
                            let cv = &cell[i];
                            let p0 = p_start(cv);
                            let p1 = p_end(cv);
                            cv.top <= c_top + 0.08 * ch
                                && cv.bottom >= c_top + 0.82 * ch
                                && cv.bottom <= c_bottom - 0.01 * ch
                                && cv.h() >= 0.78 * ch
                                && cv.w() <= 0.26 * cw
                                && cv.cx() >= c_left + 0.26 * cw
                                && cv.cx() <= c_left + 0.65 * cw
                                && p1[1] >= p0[1] + 0.74 * ch
                        })
                        .collect();
                    if cv_cands.len() == 1 {
                        let cv_id = cv_cands[0];
                        let cv = &cell[cv_id];
                        let ti_cands: Vec<usize> = core_ids
                            .iter()
                            .copied()
                            .filter(|&i| {
                                if i == cv_id {
                                    return false;
                                }
                                let ti = &cell[i];
                                let tp0 = p_start(ti);
                                let tp1 = p_end(ti);
                                let lr =
                                    tp1[0] >= tp0[0] + 0.48 * cw && tp0[1] >= tp1[1] + 0.01 * ch;
                                let rl =
                                    tp0[0] >= tp1[0] + 0.48 * cw && tp1[1] >= tp0[1] + 0.01 * ch;
                                ti.left <= c_left + 0.10 * cw
                                    && ti.right >= cv.right + 0.12 * cw
                                    && ti.w() >= 0.54 * cw
                                    && ti.h() <= 0.25 * ch
                                    && ti.w() >= 2.2 * ti.h()
                                    && ti.top >= c_top + 0.74 * ch
                                    && ti.bottom >= c_bottom - 0.08 * ch
                                    && cv.bottom >= ti.top - 0.05 * ch
                                    && cv.bottom <= ti.bottom + 0.03 * ch
                                    && (lr || rl)
                            })
                            .collect();
                        if ti_cands.len() == 1 {
                            let ti_id = ti_cands[0];
                            let ti = &cell[ti_id];
                            let dot_cands: Vec<usize> = core_ids
                                .iter()
                                .copied()
                                .filter(|&i| {
                                    if i == cv_id || i == ti_id {
                                        return false;
                                    }
                                    let dot = &cell[i];
                                    let dp0 = p_start(dot);
                                    let dp1 = p_end(dot);
                                    dot.left >= cv.right + 0.08 * cw
                                        && dot.left >= c_left + 0.52 * cw
                                        && dot.right >= ti.right - 0.12 * cw
                                        && dot.top >= c_top + 0.55 * ch
                                        && dot.top <= ti.bottom - 0.02 * ch
                                        && dot.bottom >= ti.top - 0.04 * ch
                                        && dot.w() <= 0.34 * cw
                                        && dot.h() >= 0.11 * ch
                                        && dot.h() <= 0.45 * ch
                                        && dp1[1] >= dp0[1] + 0.08 * ch
                                        && dp1[0] >= dp0[0] - 0.06 * cw
                                })
                                .collect();
                            if dot_cands.len() == 1 {
                                let dot_id = dot_cands[0];
                                let kou_ids: Vec<usize> = core_ids
                                    .iter()
                                    .copied()
                                    .filter(|&i| i != cv_id && i != ti_id && i != dot_id)
                                    .collect();
                                if (1..=4).contains(&kou_ids.len()) {
                                    let (mut kl, mut kt, mut kr, mut kb) = (
                                        f64::INFINITY,
                                        f64::INFINITY,
                                        f64::NEG_INFINITY,
                                        f64::NEG_INFINITY,
                                    );
                                    for &i in &kou_ids {
                                        let b = &cell[i];
                                        kl = kl.min(b.left);
                                        kt = kt.min(b.top);
                                        kr = kr.max(b.right);
                                        kb = kb.max(b.bottom);
                                    }
                                    let kou_bounds_ok = kt >= cv.top + 0.10 * ch
                                        && kt <= c_top + 0.42 * ch
                                        && kb <= ti.top - 0.06 * ch
                                        && kb >= kt + 0.22 * ch
                                        && kb <= c_top + 0.76 * ch
                                        && kl <= cv.left - 0.12 * cw
                                        && kr >= cv.right + 0.12 * cw;
                                    if kou_bounds_ok {
                                        let is_kou_lv = |i: usize| -> bool {
                                            let lv = &cell[i];
                                            let p0 = p_start(lv);
                                            let p1 = p_end(lv);
                                            lv.left <= kl + 0.14 * cw
                                                && lv.right <= cv.left + 0.02 * cw
                                                && lv.w() <= 0.26 * cw
                                                && lv.top >= kt - 0.02 * ch
                                                && lv.top <= kt + 0.18 * ch
                                                && lv.bottom >= kb - 0.16 * ch
                                                && lv.h() >= 0.22 * ch
                                                && p1[1] >= p0[1] + 0.18 * ch
                                        };
                                        let is_kou_bb = |b: &BatchBox, lv: &BatchBox| -> bool {
                                            let kbp0 = p_start(b);
                                            let kbp1 = p_end(b);
                                            b.left >= lv.left - 0.04 * cw
                                                && b.left <= lv.right + 0.16 * cw
                                                && b.right >= kr - 0.20 * cw
                                                && b.w() >= 0.40 * cw
                                                && b.h() <= 0.14 * ch
                                                && b.top >= kt + 0.18 * ch
                                                && kbp1[0] >= kbp0[0] + 0.34 * cw
                                        };
                                        let mut matched: Option<Vec<usize>> = None;
                                        match kou_ids.len() {
                                            // C0: closed 4-wall `口` loop.
                                            1 => {
                                                let lp_id = kou_ids[0];
                                                let lp = &cell[lp_id];
                                                let p0 = p_start(lp);
                                                let p1 = p_end(lp);
                                                if lp.w() >= 0.58 * cw
                                                    && lp.h() >= 0.22 * ch
                                                    && (p0[0] - p1[0]).hypot(p0[1] - p1[1])
                                                        <= 0.30 * cw.max(ch)
                                                {
                                                    matched =
                                                        Some(vec![lp_id, cv_id, ti_id, dot_id]);
                                                }
                                            }
                                            // C1: `lv` + 3-wall `横折横`.
                                            2 => {
                                                let lv_cands: Vec<usize> = kou_ids
                                                    .iter()
                                                    .copied()
                                                    .filter(|&i| is_kou_lv(i))
                                                    .collect();
                                                if lv_cands.len() == 1 {
                                                    let lv_id = lv_cands[0];
                                                    let lv = &cell[lv_id];
                                                    let klp_id = kou_ids
                                                        .iter()
                                                        .copied()
                                                        .find(|&i| i != lv_id)
                                                        .unwrap();
                                                    let klp = &cell[klp_id];
                                                    if klp.left <= lv.right + 0.14 * cw
                                                        && klp.right >= kr - 0.10 * cw
                                                        && klp.top <= kt + 0.08 * ch
                                                        && klp.bottom >= kb - 0.12 * ch
                                                        && klp.w() >= 0.48 * cw
                                                        && klp.h() >= 0.22 * ch
                                                    {
                                                        matched = Some(vec![
                                                            lv_id, klp_id, cv_id, ti_id, dot_id,
                                                        ]);
                                                    }
                                                }
                                            }
                                            // C2: standard 3-stroke `口` (`lv -> hz -> kb`).
                                            3 => {
                                                let lv_cands: Vec<usize> = kou_ids
                                                    .iter()
                                                    .copied()
                                                    .filter(|&i| is_kou_lv(i))
                                                    .collect();
                                                if lv_cands.len() == 1 {
                                                    let lv_id = lv_cands[0];
                                                    let lv = &cell[lv_id];
                                                    let others: Vec<usize> = kou_ids
                                                        .iter()
                                                        .copied()
                                                        .filter(|&i| i != lv_id)
                                                        .collect();
                                                    let check_c2 =
                                                        |hz_id: usize, bb_id: usize| -> bool {
                                                            let hz = &cell[hz_id];
                                                            let bb = &cell[bb_id];
                                                            let hzp0 = p_start(hz);
                                                            let hzp1 = p_end(hz);
                                                            hz.left >= lv.left - 0.06 * cw
                                                                && hz.left <= lv.right + 0.16 * cw
                                                                && hz.right >= kr - 0.16 * cw
                                                                && hz.top <= kt + 0.08 * ch
                                                                && hz.bottom >= kb - 0.16 * ch
                                                                && hz.w() >= 0.46 * cw
                                                                && hz.h() >= 0.20 * ch
                                                                && hzp0[0] <= hz.left + 0.16 * cw
                                                                && hzp0[1] <= hz.top + 0.14 * ch
                                                                && hzp1[0] >= hz.right - 0.24 * cw
                                                                && hzp1[1] >= hz.bottom - 0.14 * ch
                                                                && is_kou_bb(bb, lv)
                                                        };
                                                    if check_c2(others[0], others[1]) {
                                                        matched = Some(vec![
                                                            lv_id, others[0], others[1], cv_id,
                                                            ti_id, dot_id,
                                                        ]);
                                                    } else if check_c2(others[1], others[0]) {
                                                        matched = Some(vec![
                                                            lv_id, others[1], others[0], cv_id,
                                                            ti_id, dot_id,
                                                        ]);
                                                    }
                                                }
                                            }
                                            // C3: corner-split 4-stroke `口` (`lv -> ktb -> rv -> kb`).
                                            4 => {
                                                let lv_cands: Vec<usize> = kou_ids
                                                    .iter()
                                                    .copied()
                                                    .filter(|&i| is_kou_lv(i))
                                                    .collect();
                                                if lv_cands.len() == 1 {
                                                    let lv_id = lv_cands[0];
                                                    let lv = &cell[lv_id];
                                                    let others: Vec<usize> = kou_ids
                                                        .iter()
                                                        .copied()
                                                        .filter(|&i| i != lv_id)
                                                        .collect();
                                                    let ktb_cands: Vec<usize> = others
                                                        .iter()
                                                        .copied()
                                                        .filter(|&i| {
                                                            let ktb = &cell[i];
                                                            let ktbp0 = p_start(ktb);
                                                            let ktbp1 = p_end(ktb);
                                                            ktb.left >= lv.left - 0.04 * cw
                                                                && ktb.left <= lv.right + 0.16 * cw
                                                                && ktb.right >= kr - 0.16 * cw
                                                                && ktb.w() >= 0.42 * cw
                                                                && ktb.h() <= 0.14 * ch
                                                                && ktb.top <= kt + 0.08 * ch
                                                                && ktbp1[0] >= ktbp0[0] + 0.34 * cw
                                                        })
                                                        .collect();
                                                    if ktb_cands.len() == 1 {
                                                        let ktb_id = ktb_cands[0];
                                                        let ktb = &cell[ktb_id];
                                                        let rest: Vec<usize> = others
                                                            .iter()
                                                            .copied()
                                                            .filter(|&i| i != ktb_id)
                                                            .collect();
                                                        let check_c3 =
                                                            |rv_id: usize, bb_id: usize| -> bool {
                                                                let rv = &cell[rv_id];
                                                                let bb = &cell[bb_id];
                                                                let rvp0 = p_start(rv);
                                                                let rvp1 = p_end(rv);
                                                                rv.left >= kr - 0.24 * cw
                                                                    && rv.left
                                                                        >= cv.right + 0.08 * cw
                                                                    && rv.w() <= 0.22 * cw
                                                                    && rv.top
                                                                        <= ktb.bottom + 0.08 * ch
                                                                    && rv.bottom >= kb - 0.16 * ch
                                                                    && rv.h() >= 0.20 * ch
                                                                    && rvp1[1]
                                                                        >= rvp0[1] + 0.18 * ch
                                                                    && is_kou_bb(bb, lv)
                                                                    && bb.top
                                                                        >= ktb.bottom + 0.16 * ch
                                                            };
                                                        if check_c3(rest[0], rest[1]) {
                                                            matched = Some(vec![
                                                                lv_id, ktb_id, rest[0], rest[1],
                                                                cv_id, ti_id, dot_id,
                                                            ]);
                                                        } else if check_c3(rest[1], rest[0]) {
                                                            matched = Some(vec![
                                                                lv_id, ktb_id, rest[1], rest[0],
                                                                cv_id, ti_id, dot_id,
                                                            ]);
                                                        }
                                                    }
                                                }
                                            }
                                            _ => {}
                                        }

                                        if let Some(mut seq) = matched {
                                            if let Some(&st_id) = stub_ids.first() {
                                                let sb = &cell[st_id];
                                                let (sx, sy) = (sb.cx(), sb.cy());
                                                let best_pos = seq
                                                    .iter()
                                                    .enumerate()
                                                    .min_by(|(_, a), (_, b)| {
                                                        let dist2 = |ci: usize| {
                                                            let cb = &cell[ci];
                                                            let px = sx.clamp(cb.left, cb.right);
                                                            let py = sy.clamp(cb.top, cb.bottom);
                                                            (sx - px).powi(2) + (sy - py).powi(2)
                                                        };
                                                        dist2(**a).total_cmp(&dist2(**b))
                                                    })
                                                    .map(|(pos, _)| pos)
                                                    .unwrap_or(seq.len() - 1);
                                                seq.insert(best_pos + 1, st_id);
                                            }
                                            let mut slots: Vec<Option<BatchBox>> =
                                                cell.into_iter().map(Some).collect();
                                            let batches: Vec<BatchBox> = seq
                                                .into_iter()
                                                .map(|i| slots[i].take().unwrap())
                                                .collect();
                                            let refs: Vec<&[BatchBox]> =
                                                batches.iter().map(std::slice::from_ref).collect();
                                            mark_canonical(&refs, strokes, cell_canonical);
                                            for batch in batches {
                                                *cursor = *strokes[*batch.indices.last().unwrap()]
                                                    .pts
                                                    .last()
                                                    .unwrap();
                                                order.extend(batch.indices);
                                            }
                                            return;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // 0a-14. `贝`, `见`, and `页` families.
            // Canonical orders:
            //   - `贝`: `lv -> hz | (ktb -> rv) -> pie -> dot`
            //   - `见`: `lv -> hz | (ktb -> rv) -> pie -> swg`
            //   - `页`: `tb -> sp -> lv -> hz | (ktb -> rv) -> pie -> dot`
            // Strictly bypassed for `Kind::Native` via `all_centerline`, never mutates immutable
            // `strokes`, and validates optional micro-stub proximity against core strokes.
            if (4..=8).contains(&cell.len()) && ch >= 0.50 * cw {
                let mut stub_ids = Vec::new();
                let mut core_ids = Vec::new();
                for (i, b) in cell.iter().enumerate() {
                    if b.w() <= 0.14 * cw && b.h() <= 0.10 * ch {
                        stub_ids.push(i);
                    } else {
                        core_ids.push(i);
                    }
                }
                let stub_ok = stub_ids.is_empty()
                    || (stub_ids.len() == 1 && {
                        let sb = &cell[stub_ids[0]];
                        core_ids.iter().any(|&ci| {
                            let cb = &cell[ci];
                            sb.left <= cb.right + 0.10 * cw
                                && sb.right >= cb.left - 0.10 * cw
                                && sb.top <= cb.bottom + 0.10 * ch
                                && sb.bottom >= cb.top - 0.10 * ch
                        })
                    });
                if stub_ok && (4..=7).contains(&core_ids.len()) {
                    let match_bei_jian_body =
                        |b_ids: &[usize], allow_swg: bool| -> Option<Vec<usize>> {
                            if !(4..=5).contains(&b_ids.len()) {
                                return None;
                            }
                            let mut bl = f64::INFINITY;
                            let mut bt = f64::INFINITY;
                            let mut br = f64::NEG_INFINITY;
                            let mut bb = f64::NEG_INFINITY;
                            for &i in b_ids {
                                let b = &cell[i];
                                bl = bl.min(b.left);
                                bt = bt.min(b.top);
                                br = br.max(b.right);
                                bb = bb.max(b.bottom);
                            }
                            let bw = (br - bl).max(0.0);
                            let bh = (bb - bt).max(0.0);
                            if bw < 1.2 || bh < 1.4 || bh < 0.48 * bw {
                                return None;
                            }
                            let lv_cands: Vec<usize> = b_ids
                                .iter()
                                .copied()
                                .filter(|&i| {
                                    let lv = &cell[i];
                                    let p0 = p_start(lv);
                                    let p1 = p_end(lv);
                                    lv.left <= bl + 0.36 * bw
                                        && lv.right <= bl + 0.42 * bw
                                        && lv.w() <= 0.24 * bw
                                        && lv.top <= bt + 0.14 * bh
                                        && (bt + 0.48 * bh..=bt + 0.80 * bh).contains(&lv.bottom)
                                        && lv.h() >= 0.40 * bh
                                        && p1[1] >= p0[1] + 0.36 * bh
                                })
                                .collect();
                            if lv_cands.len() != 1 {
                                return None;
                            }
                            let lv_id = lv_cands[0];
                            let lv = &cell[lv_id];
                            let rem: Vec<usize> =
                                b_ids.iter().copied().filter(|&i| i != lv_id).collect();
                            let (wall_seq, rwall_right, rwall_bottom, wall_top, legs) =
                                match rem.len() {
                                    3 => {
                                        let hz_cands: Vec<usize> = rem
                                            .iter()
                                            .copied()
                                            .filter(|&i| {
                                                let hz = &cell[i];
                                                let p0 = p_start(hz);
                                                let p1 = p_end(hz);
                                                (lv.left - 0.08 * bw..=lv.right + 0.14 * bw)
                                                    .contains(&hz.left)
                                                    && hz.right >= bl + 0.68 * bw
                                                    && hz.w() >= 0.44 * bw
                                                    && hz.top <= bt + 0.10 * bh
                                                    && (bt + 0.44 * bh..=bt + 0.78 * bh)
                                                        .contains(&hz.bottom)
                                                    && hz.h() >= 0.38 * bh
                                                    && p0[0] <= hz.left + 0.18 * bw
                                                    && p0[1] <= hz.top + 0.16 * bh
                                                    && p1[0] >= hz.right - 0.24 * bw
                                                    && p1[1] >= hz.bottom - 0.16 * bh
                                            })
                                            .collect();
                                        if hz_cands.len() != 1 {
                                            return None;
                                        }
                                        let hz_id = hz_cands[0];
                                        let hz = &cell[hz_id];
                                        let legs: Vec<usize> =
                                            rem.into_iter().filter(|&i| i != hz_id).collect();
                                        (
                                            vec![lv_id, hz_id],
                                            hz.right,
                                            hz.bottom,
                                            lv.top.min(hz.top),
                                            legs,
                                        )
                                    }
                                    4 => {
                                        let ktb_cands: Vec<usize> = rem
                                            .iter()
                                            .copied()
                                            .filter(|&i| {
                                                let ktb = &cell[i];
                                                let p0 = p_start(ktb);
                                                let p1 = p_end(ktb);
                                                (lv.left - 0.06 * bw..=lv.right + 0.14 * bw)
                                                    .contains(&ktb.left)
                                                    && ktb.right >= bl + 0.68 * bw
                                                    && ktb.w() >= 0.42 * bw
                                                    && ktb.h() <= 0.14 * bh
                                                    && ktb.top <= bt + 0.10 * bh
                                                    && p1[0] >= p0[0] + 0.36 * bw
                                            })
                                            .collect();
                                        if ktb_cands.len() != 1 {
                                            return None;
                                        }
                                        let ktb_id = ktb_cands[0];
                                        let ktb = &cell[ktb_id];
                                        let rv_cands: Vec<usize> = rem
                                            .iter()
                                            .copied()
                                            .filter(|&i| {
                                                if i == ktb_id {
                                                    return false;
                                                }
                                                let rv = &cell[i];
                                                let p0 = p_start(rv);
                                                let p1 = p_end(rv);
                                                rv.left >= ktb.right - 0.16 * bw
                                                    && rv.left >= bl + 0.64 * bw
                                                    && rv.w() <= 0.22 * bw
                                                    && rv.top <= ktb.bottom + 0.08 * bh
                                                    && (bt + 0.44 * bh..=bt + 0.78 * bh)
                                                        .contains(&rv.bottom)
                                                    && rv.h() >= 0.36 * bh
                                                    && p1[1] >= p0[1] + 0.32 * bh
                                            })
                                            .collect();
                                        if rv_cands.len() != 1 {
                                            return None;
                                        }
                                        let rv_id = rv_cands[0];
                                        let rv = &cell[rv_id];
                                        let legs: Vec<usize> = rem
                                            .into_iter()
                                            .filter(|&i| i != ktb_id && i != rv_id)
                                            .collect();
                                        (
                                            vec![lv_id, ktb_id, rv_id],
                                            rv.right.max(ktb.right),
                                            rv.bottom,
                                            lv.top.min(ktb.top),
                                            legs,
                                        )
                                    }
                                    _ => return None,
                                };
                            if legs.len() != 2 {
                                return None;
                            }
                            let check_legs = |pie_id: usize, tail_id: usize| -> bool {
                                let pie = &cell[pie_id];
                                let pp0 = p_start(pie);
                                let pp1 = p_end(pie);
                                let tail = &cell[tail_id];
                                let tp0 = p_start(tail);
                                let tp1 = p_end(tail);
                                let pie_ok = (lv.left + 0.10 * bw..=rwall_right - 0.10 * bw)
                                    .contains(&pp0[0])
                                    && pie.top >= wall_top + 0.03 * bh
                                    && pie.top >= bt + 0.04 * bh
                                    && pie.top <= lv.bottom - 0.12 * bh
                                    && pie.top <= rwall_bottom - 0.12 * bh
                                    && pie.left <= bl + 0.16 * bw
                                    && pie.left <= lv.left + 0.04 * bw
                                    && pie.bottom >= bb - 0.08 * bh
                                    && pie.bottom >= lv.bottom + 0.16 * bh
                                    && pie.w() >= 0.28 * bw
                                    && pie.h() >= 0.48 * bh
                                    && pp0[0] >= pp1[0] + 0.24 * bw
                                    && pp1[1] >= pp0[1] + 0.42 * bh;
                                if !pie_ok {
                                    return false;
                                }
                                let is_dot = tail.left >= bl + 0.46 * bw
                                    && tail.left >= pp1[0] + 0.36 * bw
                                    && tail.right >= br - 0.12 * bw
                                    && tail.top >= pie.top + 0.22 * bh
                                    && tail.top >= bt + 0.54 * bh
                                    && tail.bottom >= bb - 0.24 * bh
                                    && tail.bottom >= rwall_bottom + 0.12 * bh
                                    && (0.16 * bw..=0.50 * bw).contains(&tail.w())
                                    && (0.10 * bh..=0.38 * bh).contains(&tail.h())
                                    && tp1[0] >= tp0[0] + 0.12 * bw
                                    && tp1[1] >= tp0[1] + 0.08 * bh;
                                let is_swg = allow_swg
                                    && tail.left >= bl + 0.42 * bw
                                    && tail.right >= br - 0.06 * bw
                                    && tail.top >= pie.top + 0.16 * bh
                                    && tail.top >= bt + 0.38 * bh
                                    && tail.bottom >= bb - 0.22 * bh
                                    && tail.bottom >= rwall_bottom + 0.16 * bh
                                    && tail.w() >= 0.38 * bw
                                    && tail.h() >= 0.28 * bh
                                    && tp0[0] <= tail.left + 0.12 * bw
                                    && tp1[0] >= tail.right - 0.10 * bw
                                    && tail.bottom >= tp1[1] + 0.12 * bh;
                                is_dot || is_swg
                            };
                            let mut seq = wall_seq;
                            if check_legs(legs[0], legs[1]) {
                                seq.push(legs[0]);
                                seq.push(legs[1]);
                                Some(seq)
                            } else if check_legs(legs[1], legs[0]) {
                                seq.push(legs[1]);
                                seq.push(legs[0]);
                                Some(seq)
                            } else {
                                None
                            }
                        };

                    let matched = if (6..=7).contains(&core_ids.len()) {
                        let tb_cands: Vec<usize> = core_ids
                            .iter()
                            .copied()
                            .filter(|&i| {
                                let tb = &cell[i];
                                let p0 = p_start(tb);
                                let p1 = p_end(tb);
                                tb.top <= c_top + 0.05 * ch
                                    && tb.bottom <= c_top + 0.14 * ch
                                    && tb.h() <= 0.12 * ch
                                    && tb.left <= c_left + 0.20 * cw
                                    && tb.right >= c_right - 0.14 * cw
                                    && tb.w() >= 0.72 * cw
                                    && p1[0] >= p0[0] + 0.64 * cw
                            })
                            .collect();
                        if tb_cands.len() == 1 {
                            let tb_id = tb_cands[0];
                            let tb = &cell[tb_id];
                            let sp_cands: Vec<usize> = core_ids
                                .iter()
                                .copied()
                                .filter(|&i| {
                                    if i == tb_id {
                                        return false;
                                    }
                                    let sp = &cell[i];
                                    let p0 = p_start(sp);
                                    let p1 = p_end(sp);
                                    (tb.top + 0.01 * ch..=tb.bottom + 0.06 * ch).contains(&sp.top)
                                        && (tb.bottom + 0.08 * ch..=c_top + 0.28 * ch)
                                            .contains(&sp.bottom)
                                        && (0.09 * ch..=0.24 * ch).contains(&sp.h())
                                        && sp.w() <= 0.26 * cw
                                        && (c_left + 0.30 * cw..=c_left + 0.64 * cw)
                                            .contains(&sp.cx())
                                        && p1[1] >= p0[1] + 0.08 * ch
                                        && p1[0] <= p0[0] + 0.03 * cw
                                })
                                .collect();
                            if sp_cands.len() == 1 {
                                let sp_id = sp_cands[0];
                                let sp = &cell[sp_id];
                                let body_ids: Vec<usize> = core_ids
                                    .iter()
                                    .copied()
                                    .filter(|&i| i != tb_id && i != sp_id)
                                    .collect();
                                let body_top = body_ids
                                    .iter()
                                    .map(|&i| cell[i].top)
                                    .fold(f64::INFINITY, f64::min);
                                if body_top >= tb.bottom + 0.05 * ch
                                    && sp.bottom <= body_top + 0.08 * ch
                                {
                                    match_bei_jian_body(&body_ids, false).map(|mut body_seq| {
                                        let mut seq = Vec::with_capacity(body_seq.len() + 2);
                                        seq.push(tb_id);
                                        seq.push(sp_id);
                                        seq.append(&mut body_seq);
                                        seq
                                    })
                                } else {
                                    None
                                }
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    } else if (4..=5).contains(&core_ids.len()) {
                        match_bei_jian_body(&core_ids, true)
                    } else {
                        None
                    };

                    if let Some(mut seq) = matched {
                        if let Some(&st_id) = stub_ids.first() {
                            insert_stub_after_nearest_core(&cell, &mut seq, st_id);
                        }
                        let mut slots: Vec<Option<BatchBox>> = cell.into_iter().map(Some).collect();
                        let batches: Vec<BatchBox> =
                            seq.into_iter().map(|i| slots[i].take().unwrap()).collect();
                        let refs: Vec<&[BatchBox]> =
                            batches.iter().map(std::slice::from_ref).collect();
                        mark_canonical(&refs, strokes, cell_canonical);
                        for batch in batches {
                            *cursor = *strokes[*batch.indices.last().unwrap()].pts.last().unwrap();
                            order.extend(batch.indices);
                        }
                        return;
                    }
                }
            }

            // 0a-15. `车` (`che_full`: `上横 -> 撇折 -> 下长横 -> 中竖`) and `车字旁`
            // (`che_radical`: `上横 -> 撇折 -> 中竖 -> 提`).
            // Supports 1–2 piece upper horizontal bars, optional severed `撇折` upper tip, intact `ㄥ`
            // or 2-piece `撇 + 中横`, 1–2 piece central vertical stem, 1–2 piece lower cross/`提`,
            // and 1 adjacent micro-stub placed via `insert_stub_after_nearest_core`. Strictly
            // bypassed for `Kind::Native` via `all_centerline`, never mutates immutable `strokes`.
            if (4..=8).contains(&cell.len()) && ch >= 0.48 * cw {
                let mut stub_ids = Vec::new();
                let mut core_ids = Vec::new();
                for (i, b) in cell.iter().enumerate() {
                    if b.w() <= 0.14 * cw && b.h() <= 0.08 * ch {
                        stub_ids.push(i);
                    } else {
                        core_ids.push(i);
                    }
                }
                let stub_ok = stub_ids.is_empty()
                    || (stub_ids.len() == 1 && {
                        let sb = &cell[stub_ids[0]];
                        core_ids.iter().any(|&ci| {
                            let cb = &cell[ci];
                            sb.left <= cb.right + 0.10 * cw
                                && sb.right >= cb.left - 0.10 * cw
                                && sb.top <= cb.bottom + 0.10 * ch
                                && sb.bottom >= cb.top - 0.10 * ch
                        })
                    });
                if stub_ok && (4..=7).contains(&core_ids.len()) {
                    let match_che = || -> Option<Vec<usize>> {
                        // 1a. Upper horizontal bar: 1 intact or 2 split collinear pieces.
                        let intact_ubs: Vec<usize> = core_ids
                            .iter()
                            .copied()
                            .filter(|&i| {
                                let b = &cell[i];
                                let p0 = p_start(b);
                                let p1 = p_end(b);
                                b.left <= c_left + 0.24 * cw
                                    && b.right >= c_left + 0.70 * cw
                                    && b.w() >= 0.55 * cw
                                    && b.top <= c_top + 0.26 * ch
                                    && b.bottom <= c_top + 0.30 * ch
                                    && b.h() <= 0.16 * ch
                                    && p1[0] >= p0[0] + 0.48 * cw
                            })
                            .collect();
                        let ub_seq = if intact_ubs.len() == 1 {
                            vec![intact_ubs[0]]
                        } else if intact_ubs.is_empty() {
                            let ub_ls: Vec<usize> = core_ids
                                .iter()
                                .copied()
                                .filter(|&i| {
                                    let b = &cell[i];
                                    let p0 = p_start(b);
                                    let p1 = p_end(b);
                                    b.left <= c_left + 0.20 * cw
                                        && (c_left + 0.28 * cw..=c_left + 0.52 * cw)
                                            .contains(&b.right)
                                        && b.w() >= 0.18 * cw
                                        && b.h() <= 0.10 * ch
                                        && b.top <= c_top + 0.26 * ch
                                        && b.bottom <= c_top + 0.30 * ch
                                        && p1[0] >= p0[0] + 0.14 * cw
                                })
                                .collect();
                            if ub_ls.len() != 1 {
                                return None;
                            }
                            let ul = ub_ls[0];
                            let ul_b = &cell[ul];
                            let ub_rs: Vec<usize> = core_ids
                                .iter()
                                .copied()
                                .filter(|&i| {
                                    if i == ul {
                                        return false;
                                    }
                                    let b = &cell[i];
                                    let p0 = p_start(b);
                                    let p1 = p_end(b);
                                    (ul_b.right + 0.01 * cw..=ul_b.right + 0.18 * cw)
                                        .contains(&b.left)
                                        && b.right >= c_left + 0.78 * cw
                                        && b.w() >= 0.34 * cw
                                        && b.h() <= 0.11 * ch
                                        && b.top <= c_top + 0.24 * ch
                                        && b.bottom <= c_top + 0.28 * ch
                                        && (b.cy() - ul_b.cy()).abs() <= 0.09 * ch
                                        && p1[0] >= p0[0] + 0.30 * cw
                                        && (b.right - ul_b.left) >= 0.72 * cw
                                })
                                .collect();
                            if ub_rs.len() != 1 {
                                return None;
                            }
                            vec![ul, ub_rs[0]]
                        } else {
                            return None;
                        };
                        let ub_top = ub_seq
                            .iter()
                            .map(|&i| cell[i].top)
                            .fold(f64::INFINITY, f64::min);
                        let ub_bot = ub_seq
                            .iter()
                            .map(|&i| cell[i].bottom)
                            .fold(f64::NEG_INFINITY, f64::max);
                        let mut rem: Vec<usize> = core_ids
                            .iter()
                            .copied()
                            .filter(|i| !ub_seq.contains(i))
                            .collect();

                        // 1b. Optional severed `撇折` upper tip + `撇折` body.
                        let pz_top_cands: Vec<usize> = rem
                            .iter()
                            .copied()
                            .filter(|&i| {
                                let b = &cell[i];
                                let p0 = p_start(b);
                                let p1 = p_end(b);
                                b.top <= c_top + 0.04 * ch
                                    && (ub_top - 0.04 * ch..=ub_bot + 0.04 * ch).contains(&b.bottom)
                                    && (0.08 * ch..=0.22 * ch).contains(&b.h())
                                    && b.w() <= 0.14 * cw
                                    && (c_left + 0.30 * cw..=c_left + 0.56 * cw).contains(&b.cx())
                                    && p1[1] >= p0[1] + 0.07 * ch
                            })
                            .collect();
                        if pz_top_cands.len() > 1 {
                            return None;
                        }
                        let pz_top = if pz_top_cands.len() == 1 {
                            let tid = pz_top_cands[0];
                            rem.retain(|&i| i != tid);
                            vec![tid]
                        } else {
                            Vec::new()
                        };
                        let has_pz_top = !pz_top.is_empty();
                        let max_pz_top = if has_pz_top {
                            ub_bot + 0.08 * ch
                        } else {
                            c_top + 0.18 * ch
                        };
                        let pz1_cands: Vec<usize> = rem
                            .iter()
                            .copied()
                            .filter(|&i| {
                                let b = &cell[i];
                                let p0 = p_start(b);
                                let p1 = p_end(b);
                                b.top <= max_pz_top
                                    && (c_top + 0.40 * ch..=c_top + 0.60 * ch).contains(&b.bottom)
                                    && (c_left + 0.10 * cw..=c_left + 0.34 * cw).contains(&b.left)
                                    && b.right >= c_left + 0.70 * cw
                                    && b.w() >= 0.50 * cw
                                    && b.h() >= if has_pz_top { 0.26 * ch } else { 0.32 * ch }
                                    && p0[0] >= b.left + 0.07 * cw
                                    && p0[1] <= b.top + 0.08 * ch
                                    && p1[0] >= b.right - 0.12 * cw
                                    && p1[1] >= p0[1] + 0.20 * ch
                            })
                            .collect();
                        let pz_body = if pz1_cands.len() == 1 {
                            vec![pz1_cands[0]]
                        } else {
                            let pie_cands: Vec<usize> = rem
                                .iter()
                                .copied()
                                .filter(|&i| {
                                    let b = &cell[i];
                                    let p0 = p_start(b);
                                    let p1 = p_end(b);
                                    b.top <= max_pz_top
                                        && (c_top + 0.38 * ch..=c_top + 0.65 * ch)
                                            .contains(&b.bottom)
                                        && (c_left + 0.08 * cw..=c_left + 0.32 * cw)
                                            .contains(&b.left)
                                        && b.right <= c_left + 0.66 * cw
                                        && (0.08 * cw..=0.52 * cw).contains(&b.w())
                                        && b.h() >= if has_pz_top { 0.22 * ch } else { 0.30 * ch }
                                        && p0[0] >= p1[0] + 0.08 * cw
                                        && p1[1]
                                            >= p0[1]
                                                + if has_pz_top { 0.20 * ch } else { 0.28 * ch }
                                })
                                .collect();
                            if pie_cands.len() != 1 {
                                return None;
                            }
                            let pi = pie_cands[0];
                            let pb = &cell[pi];
                            let bar_cands: Vec<usize> = rem
                                .iter()
                                .copied()
                                .filter(|&i| {
                                    if i == pi {
                                        return false;
                                    }
                                    let b = &cell[i];
                                    let p0 = p_start(b);
                                    let p1 = p_end(b);
                                    (pb.left - 0.06 * cw..=pb.left + 0.16 * cw).contains(&b.left)
                                        && b.right >= c_left + 0.72 * cw
                                        && b.w() >= 0.46 * cw
                                        && b.h() <= 0.16 * ch
                                        && (pb.bottom - 0.15 * ch..=pb.bottom + 0.04 * ch)
                                            .contains(&b.top)
                                        && (pb.bottom - 0.08 * ch..=pb.bottom + 0.08 * ch)
                                            .contains(&b.bottom)
                                        && (p1[0] - p0[0]).abs() >= 0.42 * cw
                                })
                                .collect();
                            if bar_cands.len() != 1 {
                                return None;
                            }
                            vec![pi, bar_cands[0]]
                        };
                        let pz_bot = pz_body
                            .iter()
                            .map(|&i| cell[i].bottom)
                            .fold(f64::NEG_INFINITY, f64::max);
                        rem.retain(|i| !pz_body.contains(i));
                        if !(2..=3).contains(&rem.len()) {
                            return None;
                        }

                        // 1c. Central vertical stem (1 intact or 2 split `st_u -> st_l`).
                        let stem_intact: Vec<usize> = rem
                            .iter()
                            .copied()
                            .filter(|&i| {
                                let b = &cell[i];
                                let p0 = p_start(b);
                                let p1 = p_end(b);
                                b.w() <= 0.28 * cw
                                    && (c_left + 0.34 * cw..=c_left + 0.72 * cw).contains(&b.cx())
                                    && (ub_top + 0.02 * ch..=pz_bot - 0.06 * ch).contains(&b.top)
                                    && b.bottom >= c_bottom - 0.06 * ch
                                    && b.h() >= 0.60 * ch
                                    && p1[1] >= p0[1] + 0.54 * ch
                            })
                            .collect();
                        let stem_seq = if stem_intact.len() == 1 {
                            vec![stem_intact[0]]
                        } else if rem.len() == 3 {
                            let st_u_cands: Vec<usize> = rem
                                .iter()
                                .copied()
                                .filter(|&i| {
                                    let b = &cell[i];
                                    let p0 = p_start(b);
                                    let p1 = p_end(b);
                                    b.w() <= 0.30 * cw
                                        && (c_left + 0.36 * cw..=c_left + 0.72 * cw)
                                            .contains(&b.cx())
                                        && (ub_top + 0.02 * ch..=pz_bot - 0.06 * ch)
                                            .contains(&b.top)
                                        && (c_top + 0.62 * ch..=c_top + 0.86 * ch)
                                            .contains(&b.bottom)
                                        && b.h() >= 0.28 * ch
                                        && p1[1] >= p0[1] + 0.24 * ch
                                })
                                .collect();
                            if st_u_cands.len() != 1 {
                                return None;
                            }
                            let su = st_u_cands[0];
                            let su_b = &cell[su];
                            let st_l_cands: Vec<usize> = rem
                                .iter()
                                .copied()
                                .filter(|&i| {
                                    if i == su {
                                        return false;
                                    }
                                    let b = &cell[i];
                                    let p0 = p_start(b);
                                    let p1 = p_end(b);
                                    b.w() <= 0.24 * cw
                                        && (b.cx() - su_b.cx()).abs() <= 0.12 * cw
                                        && (su_b.bottom..=su_b.bottom + 0.14 * ch).contains(&b.top)
                                        && b.bottom >= c_bottom - 0.06 * ch
                                        && b.h() >= 0.10 * ch
                                        && p1[1] >= p0[1] + 0.08 * ch
                                })
                                .collect();
                            if st_l_cands.len() != 1 {
                                return None;
                            }
                            vec![su, st_l_cands[0]]
                        } else {
                            return None;
                        };
                        let cross_ids: Vec<usize> =
                            rem.into_iter().filter(|i| !stem_seq.contains(i)).collect();
                        let st_left = stem_seq
                            .iter()
                            .map(|&i| cell[i].left)
                            .fold(f64::INFINITY, f64::min);
                        let st_right = stem_seq
                            .iter()
                            .map(|&i| cell[i].right)
                            .fold(f64::NEG_INFINITY, f64::max);
                        let st_bot = stem_seq
                            .iter()
                            .map(|&i| cell[i].bottom)
                            .fold(f64::NEG_INFINITY, f64::max);

                        // Lower cross bar or upward `提` (1 intact or 2 split left/right).
                        let (cross_seq, y_left, y_right, x_span) = match cross_ids.len() {
                            1 => {
                                let ci = cross_ids[0];
                                let cbx = &cell[ci];
                                let cp0 = p_start(cbx);
                                let cp1 = p_end(cbx);
                                if !(cbx.left <= c_left + 0.14 * cw
                                    && cbx.right >= c_left + 0.80 * cw
                                    && cbx.w() >= 0.74 * cw
                                    && cbx.top >= pz_bot + 0.04 * ch
                                    && cbx.bottom <= st_bot - 0.03 * ch
                                    && cbx.h() <= 0.28 * ch
                                    && (cp1[0] - cp0[0]).abs() >= 0.66 * cw)
                                {
                                    return None;
                                }
                                let (yl, yr) = if cp1[0] >= cp0[0] {
                                    (cp0[1], cp1[1])
                                } else {
                                    (cp1[1], cp0[1])
                                };
                                (vec![ci], yl, yr, cbx.w().max(1e-6))
                            }
                            2 => {
                                let (c0, c1) = if cell[cross_ids[0]].left <= cell[cross_ids[1]].left
                                {
                                    (cross_ids[0], cross_ids[1])
                                } else {
                                    (cross_ids[1], cross_ids[0])
                                };
                                let b0 = &cell[c0];
                                let b1 = &cell[c1];
                                if !(b0.left <= c_left + 0.10 * cw
                                    && (st_left - 0.08 * cw..=st_right + 0.06 * cw)
                                        .contains(&b0.right)
                                    && (st_left - 0.02 * cw..=st_right + 0.16 * cw)
                                        .contains(&b1.left)
                                    && b1.right >= c_left + 0.84 * cw
                                    && (b1.right - b0.left) >= 0.82 * cw
                                    && b0.top >= pz_bot + 0.06 * ch
                                    && b1.top >= pz_bot + 0.04 * ch
                                    && b0.bottom <= st_bot - 0.04 * ch
                                    && b1.bottom <= st_bot - 0.08 * ch
                                    && b0.h() <= 0.16 * ch
                                    && b1.h() <= 0.16 * ch
                                    && b0.top >= b1.top + 0.03 * ch)
                                {
                                    return None;
                                }
                                let b0p0 = p_start(b0);
                                let b0p1 = p_end(b0);
                                let b1p0 = p_start(b1);
                                let b1p1 = p_end(b1);
                                let yl = if b0p1[0] >= b0p0[0] { b0p0[1] } else { b0p1[1] };
                                let yr = if b1p1[0] >= b1p0[0] { b1p1[1] } else { b1p0[1] };
                                (vec![c0, c1], yl, yr, (b1.right - b0.left).max(1e-6))
                            }
                            _ => return None,
                        };

                        // 1d. Branch A (`che_full`) vs Branch B (`che_radical`).
                        let up_slope = (y_left - y_right) / x_span;
                        let is_ti_radical = cross_seq.len() == 2
                            || (ch >= 1.58 * cw && up_slope >= 0.12)
                            || (ch >= 1.28 * cw && up_slope >= 0.20);
                        let mut seq = Vec::with_capacity(core_ids.len());
                        seq.extend(ub_seq);
                        seq.extend(pz_top);
                        seq.extend(pz_body);
                        if is_ti_radical {
                            seq.extend(stem_seq);
                            seq.extend(cross_seq);
                        } else {
                            seq.extend(cross_seq);
                            seq.extend(stem_seq);
                        }
                        Some(seq)
                    };

                    if let Some(mut seq) = match_che() {
                        if let Some(&st_id) = stub_ids.first() {
                            insert_stub_after_nearest_core(&cell, &mut seq, st_id);
                        }
                        let mut slots: Vec<Option<BatchBox>> = cell.into_iter().map(Some).collect();
                        let batches: Vec<BatchBox> =
                            seq.into_iter().map(|i| slots[i].take().unwrap()).collect();
                        let refs: Vec<&[BatchBox]> =
                            batches.iter().map(std::slice::from_ref).collect();
                        mark_canonical(&refs, strokes, cell_canonical);
                        for batch in batches {
                            *cursor = *strokes[*batch.indices.last().unwrap()].pts.last().unwrap();
                            order.extend(batch.indices);
                        }
                        return;
                    }
                }
            }

            // 0a-16. `礻` (`示字旁`: `点 -> 横撇 -> 竖 -> 右点`) and `衤` (`衣字旁`:
            // `点 -> 横撇 -> 竖 -> 右短撇 -> 右点`).
            // Supports intact `横撇` (`A1a`), fused `横+竖` (`A1b`), split `横+撇+竖` (`A2`),
            // split `横+撇竖+下撇` (`A3`), fused `点+撇` (`B1`), fused `点+竖` (`B2`),
            // inverted-V fused `下撇+右点` (`^`), bidirectional `下撇`, and 1 adjacent micro-stub
            // placed via `insert_stub_after_nearest_core`. Strictly bypassed for `Kind::Native`
            // via `all_centerline`, never mutates immutable `strokes`.
            if (3..=7).contains(&cell.len()) && ch >= 2.5 && ch >= 1.68 * cw {
                let mut stub_ids = Vec::new();
                let mut core_ids = Vec::new();
                for (i, b) in cell.iter().enumerate() {
                    if b.w() <= 0.14 * cw && b.h() <= 0.08 * ch {
                        stub_ids.push(i);
                    } else {
                        core_ids.push(i);
                    }
                }
                let stub_ok = stub_ids.is_empty()
                    || (stub_ids.len() == 1 && {
                        let sb = &cell[stub_ids[0]];
                        core_ids.iter().any(|&ci| {
                            let cb = &cell[ci];
                            sb.left <= cb.right + 0.10 * cw
                                && sb.right >= cb.left - 0.10 * cw
                                && sb.top <= cb.bottom + 0.10 * ch
                                && sb.bottom >= cb.top - 0.10 * ch
                        })
                    });
                if stub_ok && (3..=6).contains(&core_ids.len()) {
                    let nbox = |i: usize| -> (f64, f64, f64, f64) {
                        let b = &cell[i];
                        (
                            (b.left - c_left) / cw,
                            (b.top - c_top) / ch,
                            (b.right - c_left) / cw,
                            (b.bottom - c_top) / ch,
                        )
                    };
                    let np0 = |i: usize| -> [f64; 2] {
                        let p = p_start(&cell[i]);
                        [(p[0] - c_left) / cw, (p[1] - c_top) / ch]
                    };
                    let np1 = |i: usize| -> [f64; 2] {
                        let p = p_end(&cell[i]);
                        [(p[0] - c_left) / cw, (p[1] - c_top) / ch]
                    };
                    let norm_pts = |i: usize| -> Vec<(f64, f64)> {
                        let has_primary = cell[i]
                            .indices
                            .iter()
                            .any(|&idx| strokes[idx].kind != Kind::Extra);
                        cell[i]
                            .indices
                            .iter()
                            .copied()
                            .filter(|&idx| !has_primary || strokes[idx].kind != Kind::Extra)
                            .flat_map(|idx| strokes[idx].pts.iter())
                            .map(|p| ((p[0] - c_left) / cw, ((height_mm - p[1]) - c_top) / ch))
                            .collect()
                    };
                    let max_nx_pt = |i: usize| -> (f64, f64) {
                        norm_pts(i)
                            .into_iter()
                            .max_by(|a, b| a.0.total_cmp(&b.0))
                            .unwrap_or((0.0, 0.0))
                    };
                    let min_ny_pt = |i: usize| -> (f64, f64) {
                        norm_pts(i)
                            .into_iter()
                            .min_by(|a, b| a.1.total_cmp(&b.1))
                            .unwrap_or((0.0, 0.0))
                    };

                    let is_right_dot = |i: usize, stem_x: f64, bar_bot: f64| -> bool {
                        let (l, t, r, b) = nbox(i);
                        let (p0, p1) = (np0(i), np1(i));
                        let (w, h) = (r - l, b - t);
                        l >= 0.44f64.max(stem_x - 0.06)
                            && r >= 0.74
                            && (0.40f64.max(bar_bot + 0.10)..=0.66).contains(&t)
                            && (0.50..=0.78).contains(&b)
                            && (0.12..=0.58).contains(&w)
                            && (0.03..=0.22).contains(&h)
                            && p1[0] >= p0[0] + 0.10
                            && p1[1] >= p0[1] + 0.02
                    };
                    let is_short_pie = |i: usize, stem_x: f64, bar_bot: f64| -> bool {
                        let (l, t, r, b) = nbox(i);
                        let (p0, p1) = (np0(i), np1(i));
                        let (w, h) = (r - l, b - t);
                        l >= 0.46f64.max(stem_x - 0.08)
                            && r >= 0.74
                            && (0.28f64.max(bar_bot + 0.02)..=0.56).contains(&t)
                            && (0.44..=0.70).contains(&b)
                            && (0.10..=0.46).contains(&w)
                            && (0.08..=0.28).contains(&h)
                            && p0[0] >= p1[0] + 0.02
                            && p1[1] >= p0[1] + 0.07
                    };
                    let is_fused_low_wings = |i: usize, stem_x: f64, bar_bot: f64| -> bool {
                        let (l, t, r, b) = nbox(i);
                        let (p0, p1) = (np0(i), np1(i));
                        let (w, h) = (r - l, b - t);
                        let (ap_x, ap_y) = min_ny_pt(i);
                        l <= 0.06
                            && r >= 0.90
                            && w >= 0.86
                            && (0.46f64.max(bar_bot + 0.14)..=0.62).contains(&t)
                            && (0.68..=0.82).contains(&b)
                            && (0.12..=0.26).contains(&h)
                            && (p1[0] - p0[0]).abs() >= 0.86
                            && p0[1] >= ap_y + 0.05
                            && p1[1] >= ap_y + 0.05
                            && (ap_x - stem_x).abs() <= 0.22
                    };
                    let match_tail =
                        |rem_ids: &[usize], stem_x: f64, bar_bot: f64| -> Option<Vec<usize>> {
                            match *rem_ids {
                                [r0] if is_right_dot(r0, stem_x, bar_bot) => Some(vec![r0]),
                                [u, v] => {
                                    for (a, b_id) in [(u, v), (v, u)] {
                                        if is_short_pie(a, stem_x, bar_bot)
                                            && is_right_dot(b_id, stem_x, bar_bot)
                                            && nbox(a).1 <= nbox(b_id).1 + 0.04
                                        {
                                            return Some(vec![a, b_id]);
                                        }
                                    }
                                    None
                                }
                                _ => None,
                            }
                        };
                    let match_wings_tail =
                        |rem_ids: &[usize], stem_x: f64, bar_bot: f64| -> Option<Vec<usize>> {
                            match *rem_ids {
                                [r0] if is_fused_low_wings(r0, stem_x, bar_bot) => Some(vec![r0]),
                                [u, v] => {
                                    for (fw, sp) in [(u, v), (v, u)] {
                                        if is_fused_low_wings(fw, stem_x, bar_bot)
                                            && is_short_pie(sp, stem_x, bar_bot)
                                        {
                                            return Some(vec![fw, sp]);
                                        }
                                    }
                                    None
                                }
                                _ => None,
                            }
                        };
                    let is_top_bar = |i: usize, max_top: f64| -> bool {
                        let (l, t, r, b) = nbox(i);
                        let (p0, p1) = (np0(i), np1(i));
                        let (w, h) = (r - l, b - t);
                        l <= 0.28
                            && r >= 0.52
                            && w >= 0.42
                            && h <= 0.12
                            && (0.04..=max_top).contains(&t)
                            && b <= max_top + 0.06
                            && p1[0] >= p0[0] + 0.36
                            && (p1[1] - p0[1]).abs() <= 0.08
                    };
                    let is_low_stem = |i: usize, min_top: f64| -> bool {
                        let (l, t, r, b) = nbox(i);
                        let (p0, p1) = (np0(i), np1(i));
                        let (w, h) = (r - l, b - t);
                        let cx = 0.5 * (l + r);
                        w <= 0.24
                            && (0.36..=0.78).contains(&cx)
                            && (min_top..=0.66).contains(&t)
                            && b >= 0.94
                            && h >= 0.34
                            && p1[1] >= p0[1] + 0.30
                    };
                    let is_low_pie = |i: usize, bar_bot: f64| -> bool {
                        let (l, t, r, b) = nbox(i);
                        let (p0, p1) = (np0(i), np1(i));
                        let (w, h) = (r - l, b - t);
                        let diag_ok = (p0[0] >= p1[0] + 0.34 && p1[1] >= p0[1] + 0.10)
                            || (p1[0] >= p0[0] + 0.34 && p0[1] >= p1[1] + 0.08);
                        l <= 0.15
                            && (0.44..=1.00).contains(&r)
                            && w >= 0.40
                            && (0.22f64.max(bar_bot - 0.03)..=0.63).contains(&t)
                            && (0.62..=0.85).contains(&b)
                            && (0.12..=0.54).contains(&h)
                            && diag_ok
                    };

                    let match_shi_yi = || -> Option<Vec<usize>> {
                        // Family A: distinct `top_dot`.
                        let td_cands: Vec<usize> = core_ids
                            .iter()
                            .copied()
                            .filter(|&i| {
                                let (l, t, r, b) = nbox(i);
                                let (p0, p1) = (np0(i), np1(i));
                                let (w, h) = (r - l, b - t);
                                t <= 0.05
                                    && b <= 0.27
                                    && (0.06..=0.26).contains(&h)
                                    && (0.14..=0.62).contains(&w)
                                    && l >= 0.10
                                    && r >= 0.28
                                    && p1[0] >= p0[0] + 0.12
                                    && p1[1] >= p0[1] + 0.06
                            })
                            .collect();
                        if td_cands.len() == 1 {
                            let td = td_cands[0];
                            let td_b = nbox(td).3;
                            let rem0: Vec<usize> =
                                core_ids.iter().copied().filter(|&i| i != td).collect();

                            // A1a: intact `横撇` + `low_stem`.
                            for &hp in &rem0 {
                                let (l, t, r, b) = nbox(hp);
                                let (p0, p1) = (np0(hp), np1(hp));
                                let (pk_x, pk_y) = max_nx_pt(hp);
                                if l <= 0.08
                                    && r >= 0.72
                                    && (r - l) >= 0.70
                                    && (0.14f64.max(td_b - 0.04)..=0.36).contains(&t)
                                    && (0.66..=0.84).contains(&b)
                                    && p0[0] <= 0.32
                                    && p0[1] <= t + 0.10
                                    && pk_x >= 0.72
                                    && pk_x >= p0[0] + 0.45
                                    && pk_y <= t + 0.14
                                    && p1[0] <= 0.12
                                    && p1[1] >= b - 0.06
                                {
                                    for &st in &rem0 {
                                        if st != hp && is_low_stem(st, t + 0.16) {
                                            let st_b = nbox(st);
                                            let st_cx = 0.5 * (st_b.0 + st_b.2);
                                            let tail_ids: Vec<usize> = rem0
                                                .iter()
                                                .copied()
                                                .filter(|&x| x != hp && x != st)
                                                .collect();
                                            if let Some(tail) = match_tail(&tail_ids, st_cx, pk_y) {
                                                let mut seq = vec![td, hp, st];
                                                seq.extend(tail);
                                                return Some(seq);
                                            }
                                        }
                                    }
                                }
                            }

                            // A1b: fused `横+竖` + (`fused_low_wings` | `low_pie`).
                            for &hzs in &rem0 {
                                let (l, t, r, b) = nbox(hzs);
                                let (p0, p1) = (np0(hzs), np1(hzs));
                                let (pk_x, pk_y) = max_nx_pt(hzs);
                                if l <= 0.30
                                    && r >= 0.66
                                    && (r - l) >= 0.52
                                    && (0.14f64.max(td_b - 0.04)..=0.38).contains(&t)
                                    && b >= 0.94
                                    && p0[0] <= 0.32
                                    && p0[1] <= t + 0.10
                                    && pk_x >= 0.66
                                    && pk_x >= p0[0] + 0.42
                                    && pk_y <= t + 0.14
                                    && (0.42..=0.74).contains(&p1[0])
                                    && p1[1] >= 0.94
                                {
                                    let fw_rem: Vec<usize> =
                                        rem0.iter().copied().filter(|&x| x != hzs).collect();
                                    if let Some(fw_tail) = match_wings_tail(&fw_rem, p1[0], pk_y) {
                                        let mut seq = vec![td, hzs];
                                        seq.extend(fw_tail);
                                        return Some(seq);
                                    }
                                    for &lp in &rem0 {
                                        if lp != hzs && is_low_pie(lp, pk_y) {
                                            let tail_ids: Vec<usize> = rem0
                                                .iter()
                                                .copied()
                                                .filter(|&x| x != hzs && x != lp)
                                                .collect();
                                            if let Some(tail) = match_tail(&tail_ids, p1[0], pk_y) {
                                                let mut seq = vec![td, hzs, lp];
                                                seq.extend(tail);
                                                return Some(seq);
                                            }
                                        }
                                    }
                                }
                            }

                            // A2 / A3: separate `top_bar`.
                            let bars: Vec<usize> = rem0
                                .iter()
                                .copied()
                                .filter(|&i| is_top_bar(i, 0.38))
                                .collect();
                            if bars.len() == 1 {
                                let br = bars[0];
                                let (_, br_t, _, br_b) = nbox(br);
                                let rem1: Vec<usize> =
                                    rem0.iter().copied().filter(|&i| i != br).collect();

                                // A2: `full_pie` + `low_stem`.
                                for &fp in &rem1 {
                                    let (l, t, r, b) = nbox(fp);
                                    let (p0, p1) = (np0(fp), np1(fp));
                                    if l <= 0.10
                                        && r >= 0.68
                                        && (r - l) >= 0.65
                                        && (br_t - 0.04..=br_b + 0.08).contains(&t)
                                        && (0.66..=0.84).contains(&b)
                                        && p0[0] >= 0.65
                                        && p1[0] <= 0.12
                                        && p1[1] >= p0[1] + 0.34
                                    {
                                        for &st in &rem1 {
                                            if st != fp && is_low_stem(st, br_b + 0.12) {
                                                let st_b = nbox(st);
                                                let st_cx = 0.5 * (st_b.0 + st_b.2);
                                                let tail_ids: Vec<usize> = rem1
                                                    .iter()
                                                    .copied()
                                                    .filter(|&x| x != fp && x != st)
                                                    .collect();
                                                if let Some(tail) =
                                                    match_tail(&tail_ids, st_cx, br_b)
                                                {
                                                    let mut seq = vec![td, br, fp, st];
                                                    seq.extend(tail);
                                                    return Some(seq);
                                                }
                                            }
                                        }
                                    }
                                }

                                // A3: `pie_stem` + (`fused_low_wings` | `low_pie`).
                                for &ps in &rem1 {
                                    let (l, t, r, b) = nbox(ps);
                                    let (p0, p1) = (np0(ps), np1(ps));
                                    if (0.42..=0.66).contains(&l)
                                        && r >= 0.72
                                        && (r - l) <= 0.42
                                        && (br_t - 0.04..=br_b + 0.08).contains(&t)
                                        && b >= 0.94
                                        && p0[0] >= 0.70
                                        && p0[1] <= t + 0.08
                                        && (0.44..=0.70).contains(&p1[0])
                                        && p1[1] >= 0.94
                                        && p0[0] >= p1[0] + 0.10
                                    {
                                        let fw_rem: Vec<usize> =
                                            rem1.iter().copied().filter(|&x| x != ps).collect();
                                        if let Some(fw_tail) =
                                            match_wings_tail(&fw_rem, p1[0], br_b)
                                        {
                                            let mut seq = vec![td, br, ps];
                                            seq.extend(fw_tail);
                                            return Some(seq);
                                        }
                                        for &lp in &rem1 {
                                            if lp != ps
                                                && is_low_pie(lp, br_b)
                                                && nbox(lp).1 >= br_b + 0.08
                                            {
                                                let tail_ids: Vec<usize> = rem1
                                                    .iter()
                                                    .copied()
                                                    .filter(|&x| x != ps && x != lp)
                                                    .collect();
                                                if let Some(tail) =
                                                    match_tail(&tail_ids, p1[0], br_b)
                                                {
                                                    let mut seq = vec![td, br, ps, lp];
                                                    seq.extend(tail);
                                                    return Some(seq);
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        // Family B: `top_dot` fused via upper-right elbow (`B1` `dot_pie` / `B2` `dot_stem`).
                        let bars_b: Vec<usize> = core_ids
                            .iter()
                            .copied()
                            .filter(|&i| is_top_bar(i, 0.30))
                            .collect();
                        if bars_b.len() == 1 {
                            let br = bars_b[0];
                            let br_b = nbox(br).3;
                            let rem_b: Vec<usize> =
                                core_ids.iter().copied().filter(|&i| i != br).collect();

                            // B1: `dot_pie` + `top_bar` + `low_stem`.
                            for &dp in &rem_b {
                                let (l, t, r, b) = nbox(dp);
                                let (p0, p1) = (np0(dp), np1(dp));
                                let (pk_x, pk_y) = max_nx_pt(dp);
                                if t <= 0.04
                                    && (0.66..=0.82).contains(&b)
                                    && l <= 0.15
                                    && r >= 0.72
                                    && (0.28..=0.72).contains(&p0[0])
                                    && p0[1] <= 0.05
                                    && pk_x >= 0.72f64.max(p0[0] + 0.18)
                                    && (0.08..=0.34).contains(&pk_y)
                                    && (pk_y - br_b).abs() <= 0.14
                                    && p1[0] <= 0.16
                                    && p1[1] >= 0.66
                                {
                                    for &st in &rem_b {
                                        if st != dp && is_low_stem(st, br_b + 0.14) {
                                            let st_b = nbox(st);
                                            let st_cx = 0.5 * (st_b.0 + st_b.2);
                                            let tail_ids: Vec<usize> = rem_b
                                                .iter()
                                                .copied()
                                                .filter(|&x| x != dp && x != st)
                                                .collect();
                                            if let Some(tail) = match_tail(&tail_ids, st_cx, br_b) {
                                                let mut seq = vec![dp, br, st];
                                                seq.extend(tail);
                                                return Some(seq);
                                            }
                                        }
                                    }
                                }
                            }

                            // B2: `dot_stem` (upper-right elbow rejects straight-stem `木字旁`) + `top_bar`.
                            for &ds in &rem_b {
                                let (l, t, r, b) = nbox(ds);
                                let (p0, p1) = (np0(ds), np1(ds));
                                let (pk_x, pk_y) = max_nx_pt(ds);
                                if t <= 0.04
                                    && b >= 0.94
                                    && (0.22..=0.56).contains(&(r - l))
                                    && (0.24..=0.72).contains(&p0[0])
                                    && p0[1] <= 0.05
                                    && pk_x >= 0.72f64.max(p0[0] + 0.18)
                                    && pk_x >= p1[0] + 0.10
                                    && (0.08..=0.34).contains(&pk_y)
                                    && (pk_y - br_b).abs() <= 0.14
                                    && (0.44..=0.74).contains(&p1[0])
                                    && p1[1] >= 0.94
                                {
                                    let fw_rem: Vec<usize> =
                                        rem_b.iter().copied().filter(|&x| x != ds).collect();
                                    if let Some(fw_tail) = match_wings_tail(&fw_rem, p1[0], br_b) {
                                        let mut seq = vec![ds, br];
                                        seq.extend(fw_tail);
                                        return Some(seq);
                                    }
                                    for &lp in &rem_b {
                                        if lp != ds && is_low_pie(lp, br_b) {
                                            let tail_ids: Vec<usize> = rem_b
                                                .iter()
                                                .copied()
                                                .filter(|&x| x != ds && x != lp)
                                                .collect();
                                            if let Some(tail) = match_tail(&tail_ids, p1[0], br_b) {
                                                let mut seq = vec![ds, br, lp];
                                                seq.extend(tail);
                                                return Some(seq);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        None
                    };

                    if let Some(mut seq) = match_shi_yi() {
                        if let Some(&st_id) = stub_ids.first() {
                            insert_stub_after_nearest_core(&cell, &mut seq, st_id);
                        }
                        let mut slots: Vec<Option<BatchBox>> = cell.into_iter().map(Some).collect();
                        let batches: Vec<BatchBox> =
                            seq.into_iter().map(|i| slots[i].take().unwrap()).collect();
                        let refs: Vec<&[BatchBox]> =
                            batches.iter().map(std::slice::from_ref).collect();
                        mark_canonical(&refs, strokes, cell_canonical);
                        for batch in batches {
                            *cursor = *strokes[*batch.indices.last().unwrap()].pts.last().unwrap();
                            order.extend(batch.indices);
                        }
                        return;
                    }
                }
            }

            // 0a-17. `钅` (`金字旁`: `左斜撇 -> 上短横 -> 中短横 -> 下横 -> 竖 -> 提` or fused `竖提`).
            // Handles 3 distinct horizontal rungs ordered top-to-bottom, hanging vertical stem
            // (split bidirectional `提` or intact `竖提`), and up to 1 adjacent micro-stub placed
            // via `insert_stub_after_nearest_core`. Strictly bypassed for `Kind::Native` via
            // `all_centerline`, never splits `BatchBox`es, and never mutates immutable `strokes`.
            if (5..=7).contains(&cell.len()) && ch >= 2.5 && ch >= 1.35 * cw {
                let mut stub_ids = Vec::new();
                let mut core_ids = Vec::new();
                for (i, b) in cell.iter().enumerate() {
                    if b.w() <= 0.14 * cw && b.h() <= 0.08 * ch {
                        stub_ids.push(i);
                    } else {
                        core_ids.push(i);
                    }
                }
                let stub_ok = stub_ids.is_empty()
                    || (stub_ids.len() == 1 && {
                        let sb = &cell[stub_ids[0]];
                        core_ids.iter().any(|&ci| {
                            let cb = &cell[ci];
                            sb.left <= cb.right + 0.10 * cw
                                && sb.right >= cb.left - 0.10 * cw
                                && sb.top <= cb.bottom + 0.10 * ch
                                && sb.bottom >= cb.top - 0.10 * ch
                        })
                    });
                if stub_ok && (5..=6).contains(&core_ids.len()) {
                    let nbox = |i: usize| -> (f64, f64, f64, f64) {
                        let b = &cell[i];
                        (
                            (b.left - c_left) / cw,
                            (b.top - c_top) / ch,
                            (b.right - c_left) / cw,
                            (b.bottom - c_top) / ch,
                        )
                    };
                    let np0 = |i: usize| -> [f64; 2] {
                        let p = p_start(&cell[i]);
                        [(p[0] - c_left) / cw, (p[1] - c_top) / ch]
                    };
                    let np1 = |i: usize| -> [f64; 2] {
                        let p = p_end(&cell[i]);
                        [(p[0] - c_left) / cw, (p[1] - c_top) / ch]
                    };

                    let is_pie = |i: usize| -> bool {
                        let (l, t, r, b) = nbox(i);
                        let (p0, p1) = (np0(i), np1(i));
                        t <= 0.06
                            && l <= 0.12
                            && (0.28..=0.56).contains(&b)
                            && (0.24..=0.68).contains(&(r - l))
                            && (0.24..=0.52).contains(&(b - t))
                            && p0[0] >= p1[0] + 0.20
                            && p1[1] >= p0[1] + 0.20
                            && p1[0] <= 0.16
                    };
                    let is_hbar = |i: usize| -> bool {
                        let (l, t, r, b) = nbox(i);
                        let (p0, p1) = (np0(i), np1(i));
                        (b - t) <= 0.12
                            && (r - l) >= 0.30
                            && t >= 0.08
                            && b <= 0.74
                            && (p1[0] - p0[0]).abs() >= 0.24
                            && (p1[1] - p0[1]).abs() <= 0.10
                    };
                    let is_stem = |i: usize| -> bool {
                        let (l, t, r, b) = nbox(i);
                        let (p0, p1) = (np0(i), np1(i));
                        let cx = 0.5 * (l + r);
                        (r - l) <= 0.42
                            && (0.24..=0.80).contains(&cx)
                            && (0.26..=0.55).contains(&t)
                            && b >= 0.86
                            && (b - t) >= 0.38
                            && p1[1] >= p0[1] + 0.32
                            && (p1[0] - p0[0]).abs() <= 0.38
                    };
                    let is_ti = |i: usize| -> bool {
                        let (l, t, r, b) = nbox(i);
                        let (p0, p1) = (np0(i), np1(i));
                        let diag_ok = (p1[0] >= p0[0] + 0.20 && p0[1] >= p1[1] + 0.05)
                            || (p0[0] >= p1[0] + 0.20 && p1[1] >= p0[1] + 0.05);
                        t >= 0.72
                            && b >= 0.92
                            && r >= 0.80
                            && (0.24..=0.76).contains(&(r - l))
                            && (0.06..=0.24).contains(&(b - t))
                            && diag_ok
                    };
                    let is_stem_ti = |i: usize| -> bool {
                        let (l, t, r, b) = nbox(i);
                        let (p0, p1) = (np0(i), np1(i));
                        (0.28..=0.72).contains(&(r - l))
                            && r >= 0.80
                            && (0.26..=0.55).contains(&t)
                            && b >= 0.92
                            && (0.24..=0.72).contains(&p0[0])
                            && p0[1] <= t + 0.08
                            && p1[0] >= p0[0] + 0.18
                            && (0.76..=0.96).contains(&p1[1])
                            && p1[1] <= b - 0.05
                    };

                    let match_jin = || -> Option<Vec<usize>> {
                        let pies: Vec<usize> =
                            core_ids.iter().copied().filter(|&i| is_pie(i)).collect();
                        if pies.len() != 1 {
                            return None;
                        }
                        let pie = pies[0];
                        let rem: Vec<usize> =
                            core_ids.iter().copied().filter(|&i| i != pie).collect();

                        let (mut bars, tail): (Vec<usize>, Vec<usize>) = if rem.len() == 5 {
                            let stems: Vec<usize> =
                                rem.iter().copied().filter(|&i| is_stem(i)).collect();
                            let tis: Vec<usize> =
                                rem.iter().copied().filter(|&i| is_ti(i)).collect();
                            if stems.len() != 1 || tis.len() != 1 || stems[0] == tis[0] {
                                return None;
                            }
                            let (st, ti) = (stems[0], tis[0]);
                            let bars: Vec<usize> = rem
                                .iter()
                                .copied()
                                .filter(|&i| i != st && i != ti)
                                .collect();
                            (bars, vec![st, ti])
                        } else {
                            let sts: Vec<usize> =
                                rem.iter().copied().filter(|&i| is_stem_ti(i)).collect();
                            if sts.len() != 1 {
                                return None;
                            }
                            let st = sts[0];
                            let bars: Vec<usize> =
                                rem.iter().copied().filter(|&i| i != st).collect();
                            (bars, vec![st])
                        };

                        if bars.len() != 3 || !bars.iter().all(|&i| is_hbar(i)) {
                            return None;
                        }
                        bars.sort_by(|&a, &b| {
                            let ba = nbox(a);
                            let bb = nbox(b);
                            (0.5 * (ba.1 + ba.3)).total_cmp(&(0.5 * (bb.1 + bb.3)))
                        });
                        let top_b = nbox(bars[0]);
                        let mid_b = nbox(bars[1]);
                        let low_b = nbox(bars[2]);
                        let st_b = nbox(tail[0]);
                        let st_x = np0(tail[0])[0];
                        if top_b.0 < 0.16
                            || !(0.10..=0.30).contains(&top_b.1)
                            || low_b.1 < 0.50
                            || mid_b.1 - top_b.1 < 0.08
                            || low_b.1 - mid_b.1 < 0.08
                            || st_b.1 < top_b.3 - 0.04
                            || st_b.1 > mid_b.3 + 0.06
                            || st_b.3 < low_b.3 + 0.18
                            || !(low_b.0 - 0.04..=low_b.2 + 0.04).contains(&st_x)
                        {
                            return None;
                        }
                        let mut seq = Vec::with_capacity(core_ids.len());
                        seq.push(pie);
                        seq.extend(bars);
                        seq.extend(tail);
                        Some(seq)
                    };

                    if let Some(mut seq) = match_jin() {
                        if let Some(&st_id) = stub_ids.first() {
                            insert_stub_after_nearest_core(&cell, &mut seq, st_id);
                        }
                        let mut slots: Vec<Option<BatchBox>> = cell.into_iter().map(Some).collect();
                        let batches: Vec<BatchBox> =
                            seq.into_iter().map(|i| slots[i].take().unwrap()).collect();
                        let refs: Vec<&[BatchBox]> =
                            batches.iter().map(std::slice::from_ref).collect();
                        mark_canonical(&refs, strokes, cell_canonical);
                        for batch in batches {
                            *cursor = *strokes[*batch.indices.last().unwrap()].pts.last().unwrap();
                            order.extend(batch.indices);
                        }
                        return;
                    }
                }
            }

            // 0a-18. `耳` / `耳字旁` (`上横 -> 左竖 -> 内上横 -> 内下横 -> 底横/提 -> 右长竖`).
            // Requires a dual-overhanging top bar, two tucked inner horizontal rungs, a left-
            // overhanging bottom bar/ti stopping above the tall right stem, and a left stem ending
            // near the bottom bar/ti (plus at most 1 adjacent micro-stub placed via
            // `insert_stub_after_nearest_core`). Strictly bypassed for `Kind::Native` via
            // `all_centerline`, never splits `BatchBox`es, and never mutates immutable `strokes`.
            if (6..=7).contains(&cell.len()) && ch >= 2.2 && ch >= 0.48 * cw {
                let mut stub_ids = Vec::new();
                let mut core_ids = Vec::new();
                for (i, b) in cell.iter().enumerate() {
                    if b.w() <= 0.14 * cw && b.h() <= 0.08 * ch {
                        stub_ids.push(i);
                    } else {
                        core_ids.push(i);
                    }
                }
                let stub_ok = stub_ids.is_empty()
                    || (stub_ids.len() == 1 && {
                        let sb = &cell[stub_ids[0]];
                        core_ids.iter().any(|&ci| {
                            let cb = &cell[ci];
                            sb.left <= cb.right + 0.10 * cw
                                && sb.right >= cb.left - 0.10 * cw
                                && sb.top <= cb.bottom + 0.10 * ch
                                && sb.bottom >= cb.top - 0.10 * ch
                        })
                    });
                if stub_ok && core_ids.len() == 6 {
                    let nbox = |i: usize| -> (f64, f64, f64, f64) {
                        let b = &cell[i];
                        (
                            (b.left - c_left) / cw,
                            (b.top - c_top) / ch,
                            (b.right - c_left) / cw,
                            (b.bottom - c_top) / ch,
                        )
                    };
                    let np0 = |i: usize| -> [f64; 2] {
                        let p = p_start(&cell[i]);
                        [(p[0] - c_left) / cw, (p[1] - c_top) / ch]
                    };
                    let np1 = |i: usize| -> [f64; 2] {
                        let p = p_end(&cell[i]);
                        [(p[0] - c_left) / cw, (p[1] - c_top) / ch]
                    };
                    let is_hbar = |i: usize| -> bool {
                        let (_, t, _, b) = nbox(i);
                        let (p0, p1) = (np0(i), np1(i));
                        (b - t) <= 0.18
                            && (p1[0] - p0[0]).abs() >= 0.14
                            && (p1[1] - p0[1]).abs() <= 0.18
                    };
                    let is_vstem = |i: usize| -> bool {
                        let (l, t, r, b) = nbox(i);
                        let (p0, p1) = (np0(i), np1(i));
                        (r - l) <= 0.24 && (b - t) >= 0.45 && p1[1] >= p0[1] + 0.40
                    };

                    let match_er = || -> Option<Vec<usize>> {
                        let tops: Vec<usize> = core_ids
                            .iter()
                            .copied()
                            .filter(|&i| {
                                let (l, t, r, _) = nbox(i);
                                is_hbar(i) && t <= 0.08 && (r - l) >= 0.62 && l <= 0.16 && r >= 0.78
                            })
                            .collect();
                        if tops.len() != 1 {
                            return None;
                        }
                        let tb = tops[0];
                        let tbb = nbox(tb);
                        let rem: Vec<usize> =
                            core_ids.iter().copied().filter(|&i| i != tb).collect();

                        let rstems: Vec<usize> = rem
                            .iter()
                            .copied()
                            .filter(|&i| {
                                let (l, t, r, b) = nbox(i);
                                is_vstem(i)
                                    && t <= tbb.3 + 0.08
                                    && b >= 0.92
                                    && (0.50..=0.90).contains(&(0.5 * (l + r)))
                            })
                            .collect();
                        if rstems.len() != 1 {
                            return None;
                        }
                        let rs = rstems[0];
                        let rsb = nbox(rs);
                        let rs_cx = 0.5 * (rsb.0 + rsb.2);

                        let lstems: Vec<usize> = rem
                            .iter()
                            .copied()
                            .filter(|&i| {
                                if i == rs {
                                    return false;
                                }
                                let (l, t, r, b) = nbox(i);
                                is_vstem(i)
                                    && t <= tbb.3 + 0.08
                                    && (0.52..=rsb.3 - 0.12).contains(&b)
                                    && (0.12..=0.48).contains(&(0.5 * (l + r)))
                            })
                            .collect();
                        if lstems.len() != 1 {
                            return None;
                        }
                        let ls = lstems[0];
                        let lsb = nbox(ls);
                        let ls_cx = 0.5 * (lsb.0 + lsb.2);

                        if ls_cx >= rs_cx - 0.22 || tbb.0 > ls_cx - 0.10 || tbb.2 < rs_cx + 0.06 {
                            return None;
                        }

                        let mut rem_bars: Vec<usize> = rem
                            .iter()
                            .copied()
                            .filter(|&i| i != rs && i != ls)
                            .collect();
                        if rem_bars.len() != 3 || !rem_bars.iter().all(|&i| is_hbar(i)) {
                            return None;
                        }
                        rem_bars.sort_by(|&a, &b| {
                            let ba = nbox(a);
                            let bb = nbox(b);
                            (0.5 * (ba.1 + ba.3)).total_cmp(&(0.5 * (bb.1 + bb.3)))
                        });
                        let (r1, r2, bot) = (rem_bars[0], rem_bars[1], rem_bars[2]);
                        let (b1, b2, bb) = (nbox(r1), nbox(r2), nbox(bot));
                        if b1.1 <= tbb.3 + 0.04 || b2.1 <= b1.1 + 0.08 || bb.1 <= b2.1 + 0.06 {
                            return None;
                        }
                        for ib in [b1, b2] {
                            if ib.0 < ls_cx - 0.10
                                || ib.2 > rs_cx + 0.10
                                || (ib.2 - ib.0) < 0.45 * (rs_cx - ls_cx)
                                || (ib.2 - ib.0) > (rs_cx - ls_cx) + 0.20
                            {
                                return None;
                            }
                        }
                        if bb.0 > ls_cx - 0.08
                            || bb.0 > 0.14
                            || bb.2 < rs_cx - 0.06
                            || bb.3 > rsb.3 - 0.10
                            || lsb.3 < b2.3 + 0.04
                            || lsb.3 > bb.3 + 0.08
                        {
                            return None;
                        }
                        Some(vec![tb, ls, r1, r2, bot, rs])
                    };

                    if let Some(mut seq) = match_er() {
                        if let Some(&st_id) = stub_ids.first() {
                            insert_stub_after_nearest_core(&cell, &mut seq, st_id);
                        }
                        let mut slots: Vec<Option<BatchBox>> = cell.into_iter().map(Some).collect();
                        let batches: Vec<BatchBox> =
                            seq.into_iter().map(|i| slots[i].take().unwrap()).collect();
                        let refs: Vec<&[BatchBox]> =
                            batches.iter().map(std::slice::from_ref).collect();
                        mark_canonical(&refs, strokes, cell_canonical);
                        for batch in batches {
                            *cursor = *strokes[*batch.indices.last().unwrap()].pts.last().unwrap();
                            order.extend(batch.indices);
                        }
                        return;
                    }
                }
            }

            // 0a-19. `矢` / `矢字旁` (`左上短撇 -> 上短横 -> 下横 -> 中撇 -> 右下捺/点`).
            // Supports intact X-pair (`shi_intact`: `mp` + `dr`) and tracer X-turn splits
            // (`shi_xsplit`: upper `中撇` fused into `右下捺/点` `xdr` + lower `中撇` `lmp`).
            // Guarded against `失`/`牛`/`生`/`朱`/`天` via `sp.top <= 0.06` and `ub.top >= sp.top + 0.08`
            // so no central stem or top bar rises above the upper-left short `撇`. Strictly bypassed
            // for `Kind::Native` via `all_centerline`, never splits `BatchBox`es, and never mutates
            // immutable `strokes`.
            if (5..=6).contains(&cell.len()) && ch >= 2.2 && ch >= 0.65 * cw {
                let mut stub_ids = Vec::new();
                let mut core_ids = Vec::new();
                for (i, b) in cell.iter().enumerate() {
                    if b.w() <= 0.14 * cw && b.h() <= 0.08 * ch {
                        stub_ids.push(i);
                    } else {
                        core_ids.push(i);
                    }
                }
                let stub_ok = stub_ids.is_empty()
                    || (stub_ids.len() == 1 && {
                        let sb = &cell[stub_ids[0]];
                        core_ids.iter().any(|&ci| {
                            let cb = &cell[ci];
                            sb.left <= cb.right + 0.10 * cw
                                && sb.right >= cb.left - 0.10 * cw
                                && sb.top <= cb.bottom + 0.10 * ch
                                && sb.bottom >= cb.top - 0.10 * ch
                        })
                    });
                if stub_ok && core_ids.len() == 5 {
                    let nbox = |i: usize| -> (f64, f64, f64, f64) {
                        let b = &cell[i];
                        (
                            (b.left - c_left) / cw,
                            (b.top - c_top) / ch,
                            (b.right - c_left) / cw,
                            (b.bottom - c_top) / ch,
                        )
                    };
                    let npt =
                        |p: [f64; 2]| -> [f64; 2] { [(p[0] - c_left) / cw, (p[1] - c_top) / ch] };
                    let endpoints = |i: usize| -> ([f64; 2], [f64; 2]) {
                        let p0 = npt(p_start(&cell[i]));
                        let p1 = npt(p_end(&cell[i]));
                        if p0[1] <= p1[1] { (p0, p1) } else { (p1, p0) }
                    };
                    let is_hbar = |i: usize| -> bool {
                        let (_, t, _, b) = nbox(i);
                        let p0 = npt(p_start(&cell[i]));
                        let p1 = npt(p_end(&cell[i]));
                        let dx = (p1[0] - p0[0]).abs();
                        let dy = (p1[1] - p0[1]).abs();
                        dx >= 0.22 && dy <= 0.26 * dx && (b - t) <= 0.22
                    };

                    let match_shi_arrow = || -> Option<Vec<usize>> {
                        let mut hbars: Vec<usize> =
                            core_ids.iter().copied().filter(|&i| is_hbar(i)).collect();
                        if hbars.len() != 2 {
                            return None;
                        }
                        hbars.sort_by(|&a, &b| {
                            let ba = nbox(a);
                            let bb = nbox(b);
                            (0.5 * (ba.1 + ba.3)).total_cmp(&(0.5 * (bb.1 + bb.3)))
                        });
                        let (ub, lb) = (hbars[0], hbars[1]);
                        let (ubb, lbb) = (nbox(ub), nbox(lb));
                        if ubb.1 < 0.08
                            || ubb.3 > 0.46
                            || lbb.1 < ubb.3 + 0.10
                            || lbb.1 > 0.68
                            || (ubb.2 - ubb.0) > (lbb.2 - lbb.0) + 0.06
                            || lbb.0 > 0.22
                            || lbb.2 < 0.72
                        {
                            return None;
                        }

                        let rem: Vec<usize> = core_ids
                            .iter()
                            .copied()
                            .filter(|&i| i != ub && i != lb)
                            .collect();
                        if rem.len() != 3 {
                            return None;
                        }

                        let sps: Vec<usize> = rem
                            .iter()
                            .copied()
                            .filter(|&i| {
                                let (t, bot) = endpoints(i);
                                let b = nbox(i);
                                b.1 <= 0.06
                                    && ubb.1 >= b.1 + 0.08
                                    && b.3 >= ubb.1 + 0.06
                                    && b.3 <= lbb.3 + 0.08
                                    && t[0] >= bot[0] + 0.07
                                    && b.0 <= ubb.0 + 0.14
                                    && b.2 <= 0.72
                                    && b.2 <= ubb.2 - 0.10
                                    && ubb.0 >= b.0 + 0.08
                                    && ubb.0 <= b.2 + 0.14
                            })
                            .collect();
                        if sps.len() != 1 {
                            return None;
                        }
                        let sp = sps[0];
                        let spb = nbox(sp);
                        let r2: Vec<usize> = rem.into_iter().filter(|&i| i != sp).collect();
                        if r2.len() != 2
                            || r2
                                .iter()
                                .any(|&j| nbox(j).1 < ubb.1 - 0.04 || nbox(j).1 < spb.1 + 0.06)
                        {
                            return None;
                        }

                        // Branch A (`shi_intact`): intact central falling pie + lower-right dot/na.
                        let mps: Vec<usize> = r2
                            .iter()
                            .copied()
                            .filter(|&i| {
                                let (t, bot) = endpoints(i);
                                let b = nbox(i);
                                b.1 >= ubb.1 - 0.04
                                    && b.1 <= lbb.1 + 0.03
                                    && b.3 >= 0.80
                                    && b.3 >= lbb.3 + 0.20
                                    && t[0] >= bot[0] + 0.16
                                    && b.0 <= 0.36
                            })
                            .collect();
                        let drs: Vec<usize> = r2
                            .iter()
                            .copied()
                            .filter(|&i| {
                                let (t, bot) = endpoints(i);
                                let b = nbox(i);
                                b.1 >= lbb.1 - 0.06
                                    && b.3 >= 0.70
                                    && bot[0] >= t[0] + 0.12
                                    && t[0] >= 0.30
                                    && b.2 >= 0.68
                            })
                            .collect();
                        if mps.len() == 1 && drs.len() == 1 && mps[0] != drs[0] {
                            return Some(vec![sp, ub, lb, mps[0], drs[0]]);
                        }

                        // Branch B (`shi_xsplit`): tracer X-turn (upper pie + dot/na) + lower pie.
                        let xdrs: Vec<usize> = r2
                            .iter()
                            .copied()
                            .filter(|&i| {
                                let (t, bot) = endpoints(i);
                                let b = nbox(i);
                                b.1 >= ubb.1 - 0.04
                                    && b.1 <= ubb.3 + 0.08
                                    && b.3 >= 0.70
                                    && b.3 >= lbb.3 + 0.16
                                    && bot[0] >= t[0] + 0.12
                                    && (0.30..=0.68).contains(&t[0])
                                    && b.2 >= 0.68
                            })
                            .collect();
                        let lmps: Vec<usize> = r2
                            .iter()
                            .copied()
                            .filter(|&i| {
                                let (t, bot) = endpoints(i);
                                let b = nbox(i);
                                b.1 >= lbb.1 - 0.04
                                    && b.1 <= lbb.3 + 0.24
                                    && b.3 >= 0.80
                                    && b.3 >= lbb.3 + 0.20
                                    && t[0] >= bot[0] + 0.15
                                    && b.0 <= 0.36
                            })
                            .collect();
                        if xdrs.len() == 1 && lmps.len() == 1 && xdrs[0] != lmps[0] {
                            let (xdr, lmp) = (xdrs[0], lmps[0]);
                            let (_, xdr_bot) = endpoints(xdr);
                            let (lmp_top, _) = endpoints(lmp);
                            if lmp_top[0] <= xdr_bot[0] - 0.08 {
                                return Some(vec![sp, ub, lb, xdr, lmp]);
                            }
                        }

                        None
                    };

                    if let Some(mut seq) = match_shi_arrow() {
                        if let Some(&st_id) = stub_ids.first() {
                            insert_stub_after_nearest_core(&cell, &mut seq, st_id);
                        }
                        let mut slots: Vec<Option<BatchBox>> = cell.into_iter().map(Some).collect();
                        let batches: Vec<BatchBox> =
                            seq.into_iter().map(|i| slots[i].take().unwrap()).collect();
                        let refs: Vec<&[BatchBox]> =
                            batches.iter().map(std::slice::from_ref).collect();
                        mark_canonical(&refs, strokes, cell_canonical);
                        for batch in batches {
                            *cursor = *strokes[*batch.indices.last().unwrap()].pts.last().unwrap();
                            order.extend(batch.indices);
                        }
                        return;
                    }
                }
            }

            // 0a-21. `舟` / `舟字旁` (`顶短撇 -> 左竖撇 -> 横折钩 -> 上点 -> 中横/提 -> 下点`).
            // Supports both horizontal crossbars (`舟`) and left-to-right rising `提` (`舟字旁`),
            // keeps micro-stub bounds tight (`<= 0.12 * cw && <= 0.06 * ch`) so interior dots
            // `d1`/`d2` stay core strokes, converts `Stroke.pts` bottom-up `y` to top-down `y_down`
            // for `hzg`'s upper shoulder check, reuses `insert_stub_after_nearest_core`, strictly
            // bypasses `Kind::Native` via `all_centerline`, never splits `BatchBox`es, and never
            // mutates immutable `strokes`.
            if (6..=7).contains(&cell.len()) && ch >= 2.2 && ch >= 0.72 * cw {
                let mut stub_ids = Vec::new();
                let mut core_ids = Vec::new();
                for (i, b) in cell.iter().enumerate() {
                    if b.w() <= 0.12 * cw && b.h() <= 0.06 * ch {
                        stub_ids.push(i);
                    } else {
                        core_ids.push(i);
                    }
                }
                let stub_ok = stub_ids.is_empty()
                    || (stub_ids.len() == 1 && {
                        let sb = &cell[stub_ids[0]];
                        core_ids.iter().any(|&ci| {
                            let cb = &cell[ci];
                            sb.left <= cb.right + 0.10 * cw
                                && sb.right >= cb.left - 0.10 * cw
                                && sb.top <= cb.bottom + 0.10 * ch
                                && sb.bottom >= cb.top - 0.10 * ch
                        })
                    });
                if stub_ok && core_ids.len() == 6 {
                    let nbox = |i: usize| -> (f64, f64, f64, f64) {
                        let b = &cell[i];
                        (
                            (b.left - c_left) / cw,
                            (b.top - c_top) / ch,
                            (b.right - c_left) / cw,
                            (b.bottom - c_top) / ch,
                        )
                    };
                    let npt =
                        |p: [f64; 2]| -> [f64; 2] { [(p[0] - c_left) / cw, (p[1] - c_top) / ch] };
                    let endpoints = |i: usize| -> ([f64; 2], [f64; 2]) {
                        let p0 = npt(p_start(&cell[i]));
                        let p1 = npt(p_end(&cell[i]));
                        if p0[1] <= p1[1] { (p0, p1) } else { (p1, p0) }
                    };
                    let match_zhou = || -> Option<Vec<usize>> {
                        let bars: Vec<usize> = core_ids
                            .iter()
                            .copied()
                            .filter(|&i| {
                                let p0 = npt(p_start(&cell[i]));
                                let p1 = npt(p_end(&cell[i]));
                                let (pl, pr) = if p0[0] <= p1[0] { (p0, p1) } else { (p1, p0) };
                                let dx = (p1[0] - p0[0]).abs();
                                let dy = (p1[1] - p0[1]).abs();
                                let b = nbox(i);
                                let bh = b.3 - b.1;
                                let cy = 0.5 * (b.1 + b.3);
                                let shape_ok = dx >= 0.58
                                    && ((dy <= 0.24 * dx && bh <= 0.20)
                                        || (pl[1] >= pr[1] + 0.04
                                            && dy <= 0.44 * dx
                                            && bh <= 0.30));
                                shape_ok
                                    && b.0 <= 0.16
                                    && b.2 >= 0.84
                                    && (0.36..=0.68).contains(&cy)
                            })
                            .collect();
                        if bars.len() != 1 {
                            return None;
                        }
                        let bar = bars[0];
                        let bb = nbox(bar);

                        let tps: Vec<usize> = core_ids
                            .iter()
                            .copied()
                            .filter(|&i| {
                                if i == bar {
                                    return false;
                                }
                                let (t, bot) = endpoints(i);
                                let b = nbox(i);
                                b.1 <= 0.08
                                    && (0.14..=0.34).contains(&b.3)
                                    && b.0 >= 0.18
                                    && b.2 <= 0.78
                                    && (b.2 - b.0) <= 0.48
                                    && bot[1] >= t[1] + 0.10
                            })
                            .collect();
                        if tps.len() != 1 {
                            return None;
                        }
                        let tp = tps[0];
                        let tpb = nbox(tp);

                        let rem: Vec<usize> = core_ids
                            .iter()
                            .copied()
                            .filter(|&i| i != bar && i != tp)
                            .collect();
                        let lvs: Vec<usize> = rem
                            .iter()
                            .copied()
                            .filter(|&i| {
                                let (t, bot) = endpoints(i);
                                let b = nbox(i);
                                (0.12..=0.36).contains(&b.1)
                                    && b.3 >= 0.88
                                    && b.0 <= 0.28
                                    && b.2 <= 0.62
                                    && t[0] >= bot[0] - 0.06
                            })
                            .collect();
                        let hzgs: Vec<usize> = rem
                            .iter()
                            .copied()
                            .filter(|&i| {
                                let b = nbox(i);
                                (0.12..=0.36).contains(&b.1)
                                    && b.3 >= 0.82
                                    && b.2 >= 0.70
                                    && (b.2 - b.0) >= 0.25
                            })
                            .collect();
                        if lvs.len() != 1 || hzgs.len() != 1 || lvs[0] == hzgs[0] {
                            return None;
                        }
                        let (lv, hzg) = (lvs[0], hzgs[0]);
                        let (lvb, hzgb) = (nbox(lv), nbox(hzg));
                        if lvb.0 >= hzgb.0 + 0.08 || hzgb.2 <= lvb.2 + 0.08 {
                            return None;
                        }
                        let mut top_min_x = f64::INFINITY;
                        let mut top_max_x = f64::NEG_INFINITY;
                        for &idx in &cell[hzg].indices {
                            if strokes[idx].kind == Kind::Extra {
                                continue;
                            }
                            for p in &strokes[idx].pts {
                                let np = npt([p[0], height_mm - p[1]]);
                                if np[1] <= hzgb.1 + 0.16 {
                                    top_min_x = top_min_x.min(np[0]);
                                    top_max_x = top_max_x.max(np[0]);
                                }
                            }
                        }
                        if !top_min_x.is_finite() || top_max_x - top_min_x < 0.20 {
                            return None;
                        }

                        let mut r2: Vec<usize> =
                            rem.into_iter().filter(|&i| i != lv && i != hzg).collect();
                        if r2.len() != 2 {
                            return None;
                        }
                        r2.sort_by(|&a, &b| {
                            let ba = nbox(a);
                            let bb = nbox(b);
                            (0.5 * (ba.1 + ba.3)).total_cmp(&(0.5 * (bb.1 + bb.3)))
                        });
                        let (d1, d2) = (r2[0], r2[1]);
                        let (d1b, d2b) = (nbox(d1), nbox(d2));
                        let d1_cy = 0.5 * (d1b.1 + d1b.3);
                        let d2_cy = 0.5 * (d2b.1 + d2b.3);
                        let bar_cy = 0.5 * (bb.1 + bb.3);
                        for db in [d1b, d2b] {
                            if (db.3 - db.1) > 0.26
                                || (db.2 - db.0) > 0.36
                                || db.0 < lvb.0 + 0.06
                                || db.2 > hzgb.2 - 0.04
                            {
                                return None;
                            }
                        }
                        if !(tpb.3 - 0.04..=bar_cy - 0.06).contains(&d1_cy)
                            || !(bar_cy + 0.08..=lvb.3.min(hzgb.3) + 0.04).contains(&d2_cy)
                        {
                            return None;
                        }
                        Some(vec![tp, lv, hzg, d1, bar, d2])
                    };

                    if let Some(mut seq) = match_zhou() {
                        if let Some(&st_id) = stub_ids.first() {
                            insert_stub_after_nearest_core(&cell, &mut seq, st_id);
                        }
                        let mut slots: Vec<Option<BatchBox>> = cell.into_iter().map(Some).collect();
                        let batches: Vec<BatchBox> =
                            seq.into_iter().map(|i| slots[i].take().unwrap()).collect();
                        let refs: Vec<&[BatchBox]> =
                            batches.iter().map(std::slice::from_ref).collect();
                        mark_canonical(&refs, strokes, cell_canonical);
                        for batch in batches {
                            *cursor = *strokes[*batch.indices.last().unwrap()].pts.last().unwrap();
                            order.extend(batch.indices);
                        }
                        return;
                    }
                }
            }

            // 0a-22. `月` / `肉字旁` (`左竖撇 -> 横折钩 -> 内上横 -> 内下横`).
            // Guards against `用`/`同` wide ratios (`ch >= 1.24 * cw`), `目`/`日` straight `lv`
            // and bottom-sealing 3-sided `⊐` frames (`bot_min_x >= 0.34`), fused full-width `冂`
            // arches (`hzgb.0 >= lvb.0 + 0.12`), and `丹` overhanging crossbars. Converts
            // `Stroke.pts` bottom-up `y` to top-down `y_down` for `hzg` point checks, reuses
            // `insert_stub_after_nearest_core`, strictly bypasses `Kind::Native` via
            // `all_centerline`, never splits `BatchBox`es, and never mutates immutable `strokes`.
            if (4..=5).contains(&cell.len()) && ch >= 2.4 && ch >= 1.24 * cw {
                let mut stub_ids = Vec::new();
                let mut core_ids = Vec::new();
                for (i, b) in cell.iter().enumerate() {
                    if b.w() <= 0.14 * cw && b.h() <= 0.07 * ch {
                        stub_ids.push(i);
                    } else {
                        core_ids.push(i);
                    }
                }
                let stub_ok = stub_ids.is_empty()
                    || (stub_ids.len() == 1 && {
                        let sb = &cell[stub_ids[0]];
                        core_ids.iter().any(|&ci| {
                            let cb = &cell[ci];
                            sb.left <= cb.right + 0.10 * cw
                                && sb.right >= cb.left - 0.10 * cw
                                && sb.top <= cb.bottom + 0.10 * ch
                                && sb.bottom >= cb.top - 0.10 * ch
                        })
                    });
                if stub_ok && core_ids.len() == 4 {
                    let nbox = |i: usize| -> (f64, f64, f64, f64) {
                        let b = &cell[i];
                        (
                            (b.left - c_left) / cw,
                            (b.top - c_top) / ch,
                            (b.right - c_left) / cw,
                            (b.bottom - c_top) / ch,
                        )
                    };
                    let npt =
                        |p: [f64; 2]| -> [f64; 2] { [(p[0] - c_left) / cw, (p[1] - c_top) / ch] };
                    let endpoints = |i: usize| -> ([f64; 2], [f64; 2]) {
                        let p0 = npt(p_start(&cell[i]));
                        let p1 = npt(p_end(&cell[i]));
                        if p0[1] <= p1[1] { (p0, p1) } else { (p1, p0) }
                    };
                    let match_yue = || -> Option<Vec<usize>> {
                        let lvs: Vec<usize> = core_ids
                            .iter()
                            .copied()
                            .filter(|&i| {
                                let (t, bot) = endpoints(i);
                                let b = nbox(i);
                                b.1 <= 0.12
                                    && b.3 >= 0.86
                                    && b.0 <= 0.08
                                    && (0.18..=0.56).contains(&(b.2 - b.0))
                                    && bot[1] >= t[1] + 0.72
                                    && t[0] >= bot[0] + 0.14
                            })
                            .collect();
                        if lvs.len() != 1 {
                            return None;
                        }
                        let lv = lvs[0];
                        let lvb = nbox(lv);

                        let rem: Vec<usize> =
                            core_ids.iter().copied().filter(|&i| i != lv).collect();
                        let hzgs: Vec<usize> = rem
                            .iter()
                            .copied()
                            .filter(|&i| {
                                let b = nbox(i);
                                if b.0 < lvb.0 + 0.12
                                    || b.1 > 0.14
                                    || b.3 < 0.86
                                    || b.2 < 0.88
                                    || (b.2 - b.0) < 0.34
                                {
                                    return false;
                                }
                                let mut top_min_x = f64::INFINITY;
                                let mut top_max_x = f64::NEG_INFINITY;
                                let mut rw_min_y = f64::INFINITY;
                                let mut rw_max_y = f64::NEG_INFINITY;
                                let mut bot_min_x = f64::INFINITY;
                                for &idx in &cell[i].indices {
                                    if strokes[idx].kind == Kind::Extra {
                                        continue;
                                    }
                                    for p in &strokes[idx].pts {
                                        let np = npt([p[0], height_mm - p[1]]);
                                        if np[1] <= b.1 + 0.14 {
                                            top_min_x = top_min_x.min(np[0]);
                                            top_max_x = top_max_x.max(np[0]);
                                        }
                                        if np[0] >= b.2 - 0.22 {
                                            rw_min_y = rw_min_y.min(np[1]);
                                            rw_max_y = rw_max_y.max(np[1]);
                                        }
                                        if np[1] >= b.3 - 0.10 {
                                            bot_min_x = bot_min_x.min(np[0]);
                                        }
                                    }
                                }
                                top_min_x.is_finite()
                                    && top_max_x - top_min_x >= 0.26
                                    && rw_min_y.is_finite()
                                    && rw_max_y - rw_min_y >= 0.65
                                    && bot_min_x.is_finite()
                                    && bot_min_x >= 0.34
                            })
                            .collect();
                        if hzgs.len() != 1 {
                            return None;
                        }
                        let hzg = hzgs[0];
                        let hzgb = nbox(hzg);

                        let mut rungs: Vec<usize> = rem.into_iter().filter(|&i| i != hzg).collect();
                        if rungs.len() != 2 {
                            return None;
                        }
                        rungs.sort_by(|&a, &b| {
                            let ba = nbox(a);
                            let bb = nbox(b);
                            (0.5 * (ba.1 + ba.3)).total_cmp(&(0.5 * (bb.1 + bb.3)))
                        });
                        let (ih1, ih2) = (rungs[0], rungs[1]);
                        let (b1, b2) = (nbox(ih1), nbox(ih2));
                        for (idx, b) in [(ih1, b1), (ih2, b2)] {
                            let p0 = npt(p_start(&cell[idx]));
                            let p1 = npt(p_end(&cell[idx]));
                            let dx = (p1[0] - p0[0]).abs();
                            let dy = (p1[1] - p0[1]).abs();
                            if (b.3 - b.1) > 0.11
                                || !(0.24..=0.78).contains(&(b.2 - b.0))
                                || dx < 0.22
                                || dy > 0.26 * dx
                                || b.0 < lvb.0 + 0.12
                                || b.2 > hzgb.2 - 0.03
                            {
                                return None;
                            }
                        }
                        let c1 = 0.5 * (b1.1 + b1.3);
                        let c2 = 0.5 * (b2.1 + b2.3);
                        if !(0.20..=0.42).contains(&c1)
                            || !(0.45..=0.68).contains(&c2)
                            || c2 < c1 + 0.16
                        {
                            return None;
                        }
                        Some(vec![lv, hzg, ih1, ih2])
                    };

                    if let Some(mut seq) = match_yue() {
                        if let Some(&st_id) = stub_ids.first() {
                            insert_stub_after_nearest_core(&cell, &mut seq, st_id);
                        }
                        let mut slots: Vec<Option<BatchBox>> = cell.into_iter().map(Some).collect();
                        let batches: Vec<BatchBox> =
                            seq.into_iter().map(|i| slots[i].take().unwrap()).collect();
                        let refs: Vec<&[BatchBox]> =
                            batches.iter().map(std::slice::from_ref).collect();
                        mark_canonical(&refs, strokes, cell_canonical);
                        for batch in batches {
                            *cursor = *strokes[*batch.indices.last().unwrap()].pts.last().unwrap();
                            order.extend(batch.indices);
                        }
                        return;
                    }
                }
            }

            // 0a-23. `非` / `非字构件` (`左竖/竖撇 -> 左上短横 -> 左中短横 -> 左下短横/提 ->
            // 右竖 -> 右上短横 -> 右中短横 -> 右下短横`).
            // Fits inside the widened `2..=9` `all_centerline` block (`8` cores + `<= 1`
            // adjacent micro-stub), allowing Kai leftward-flaring `竖撇` on the left spine
            // (`-0.10..=0.30`) and rising `提` on the lower-left rung, while rejecting
            // full-width crossing bars (`丰`/`井`) and wide outer frames (`耳`/`门`). Strictly
            // bypasses `Kind::Native` via `all_centerline`, reuses
            // `insert_stub_after_nearest_core`, never splits `BatchBox`es, and never mutates
            // immutable `strokes`.
            if (8..=9).contains(&cell.len()) && cw >= 2.2 && ch >= 2.2 && ch <= 2.2 * cw {
                let mut stub_ids = Vec::new();
                let mut core_ids = Vec::new();
                for (i, b) in cell.iter().enumerate() {
                    if b.w() <= 0.10 * cw && b.h() <= 0.08 * ch {
                        stub_ids.push(i);
                    } else {
                        core_ids.push(i);
                    }
                }
                let stub_ok = stub_ids.is_empty()
                    || (stub_ids.len() == 1 && {
                        let sb = &cell[stub_ids[0]];
                        core_ids.iter().any(|&ci| {
                            let cb = &cell[ci];
                            sb.left <= cb.right + 0.10 * cw
                                && sb.right >= cb.left - 0.10 * cw
                                && sb.top <= cb.bottom + 0.10 * ch
                                && sb.bottom >= cb.top - 0.10 * ch
                        })
                    });
                if stub_ok && core_ids.len() == 8 {
                    let nbox = |i: usize| -> (f64, f64, f64, f64) {
                        let b = &cell[i];
                        (
                            (b.left - c_left) / cw,
                            (b.top - c_top) / ch,
                            (b.right - c_left) / cw,
                            (b.bottom - c_top) / ch,
                        )
                    };
                    let npt =
                        |p: [f64; 2]| -> [f64; 2] { [(p[0] - c_left) / cw, (p[1] - c_top) / ch] };
                    let endpoints = |i: usize| -> ([f64; 2], [f64; 2]) {
                        let p0 = npt(p_start(&cell[i]));
                        let p1 = npt(p_end(&cell[i]));
                        if p0[1] <= p1[1] { (p0, p1) } else { (p1, p0) }
                    };
                    let match_fei = || -> Option<Vec<usize>> {
                        let mut ls_cands = Vec::new();
                        let mut rs_cands = Vec::new();
                        for &i in &core_ids {
                            let (t, bot) = endpoints(i);
                            let b = nbox(i);
                            if (b.3 - b.1) < 0.74 || bot[1] < t[1] + 0.68 {
                                continue;
                            }
                            if (b.2 - b.0) <= 0.30
                                && (0.22..=0.48).contains(&t[0])
                                && (-0.10..=0.30).contains(&(t[0] - bot[0]))
                            {
                                ls_cands.push(i);
                            }
                            let cx = 0.5 * (b.0 + b.2);
                            if (b.2 - b.0) <= 0.16
                                && (0.50..=0.78).contains(&cx)
                                && (t[0] - bot[0]).abs() <= 0.12
                            {
                                rs_cands.push(i);
                            }
                        }
                        if ls_cands.len() != 1 || rs_cands.len() != 1 || ls_cands[0] == rs_cands[0]
                        {
                            return None;
                        }
                        let (ls, rs) = (ls_cands[0], rs_cands[0]);
                        let (lsb, rsb) = (nbox(ls), nbox(rs));
                        let ls_top_x = endpoints(ls).0[0];
                        let rs_cx = 0.5 * (rsb.0 + rsb.2);
                        if rs_cx - ls_top_x < 0.14 {
                            return None;
                        }

                        let rem: Vec<usize> = core_ids
                            .iter()
                            .copied()
                            .filter(|&i| i != ls && i != rs)
                            .collect();
                        let mut left_bars: Vec<usize> = rem
                            .iter()
                            .copied()
                            .filter(|&i| {
                                let b = nbox(i);
                                b.0 <= 0.20 && b.2 >= lsb.0 - 0.10 && b.2 <= lsb.2 + 0.08
                            })
                            .collect();
                        let mut right_bars: Vec<usize> = rem
                            .iter()
                            .copied()
                            .filter(|&i| {
                                let b = nbox(i);
                                b.2 >= 0.80 && b.0 >= rsb.0 - 0.08 && b.0 <= rsb.2 + 0.10
                            })
                            .collect();
                        if left_bars.len() != 3
                            || right_bars.len() != 3
                            || left_bars.iter().any(|x| right_bars.contains(x))
                        {
                            return None;
                        }
                        for side_bars in [&mut left_bars, &mut right_bars] {
                            for &idx in side_bars.iter() {
                                let b = nbox(idx);
                                let p0 = npt(p_start(&cell[idx]));
                                let p1 = npt(p_end(&cell[idx]));
                                let dx = (p1[0] - p0[0]).abs();
                                let dy = (p1[1] - p0[1]).abs();
                                if (b.3 - b.1) > 0.16 || dx < 0.14 || dy > 0.34 * dx {
                                    return None;
                                }
                            }
                            side_bars.sort_by(|&a, &b| {
                                let ba = nbox(a);
                                let bb = nbox(b);
                                (0.5 * (ba.1 + ba.3)).total_cmp(&(0.5 * (bb.1 + bb.3)))
                            });
                            let y0 = 0.5 * (nbox(side_bars[0]).1 + nbox(side_bars[0]).3);
                            let y1 = 0.5 * (nbox(side_bars[1]).1 + nbox(side_bars[1]).3);
                            let y2 = 0.5 * (nbox(side_bars[2]).1 + nbox(side_bars[2]).3);
                            if y0 > 0.44 || y1 - y0 < 0.11 || y2 - y1 < 0.11 || y2 < 0.54 {
                                return None;
                            }
                        }
                        Some(vec![
                            ls,
                            left_bars[0],
                            left_bars[1],
                            left_bars[2],
                            rs,
                            right_bars[0],
                            right_bars[1],
                            right_bars[2],
                        ])
                    };

                    if let Some(mut seq) = match_fei() {
                        if let Some(&st_id) = stub_ids.first() {
                            insert_stub_after_nearest_core(&cell, &mut seq, st_id);
                        }
                        let mut slots: Vec<Option<BatchBox>> = cell.into_iter().map(Some).collect();
                        let batches: Vec<BatchBox> =
                            seq.into_iter().map(|i| slots[i].take().unwrap()).collect();
                        let refs: Vec<&[BatchBox]> =
                            batches.iter().map(std::slice::from_ref).collect();
                        mark_canonical(&refs, strokes, cell_canonical);
                        for batch in batches {
                            *cursor = *strokes[*batch.indices.last().unwrap()].pts.last().unwrap();
                            order.extend(batch.indices);
                        }
                        return;
                    }
                }
            }

            // 0a-24. `目` / `目字旁` / `且` (closed rectangular frame with 2 interior rungs
            // and a closing bottom bar or wide `且` base/`提`):
            // - Form A (`5` cores): `[lv, hz, ih1, ih2, bot]`
            // - Form B (`6` cores): `[lv, tb, rv, ih1, ih2, bot]`
            // - Form C (`4` cores, fused `冂` arch): `[arch, ih1, ih2, bot]`
            // - Form D (`4` cores, single-stroke fused `⊐`): `[lv, hz_bot, ih1, ih2]`
            // Keeps explicit `(4..=7)` cap so `8..=9` remains exclusive to `Rule 0a-23`,
            // strictly bypasses `Kind::Native`, skips `Kind::Extra` in polyline scans with
            // Y-down conversion, leaves 2-stroke `groups()`-merged `[hz, bot]` batches for
            // `Rule 0b`, never splits `BatchBox`es, and never mutates immutable `strokes`.
            if (4..=7).contains(&cell.len()) && cw >= 1.4 && ch >= 2.2 && ch >= 0.95 * cw {
                let mut stub_ids = Vec::new();
                let mut core_ids = Vec::new();
                for (i, b) in cell.iter().enumerate() {
                    if b.w() <= 0.22 * cw && b.h() <= 0.09 * ch {
                        stub_ids.push(i);
                    } else {
                        core_ids.push(i);
                    }
                }
                let stub_ok = stub_ids.is_empty()
                    || (stub_ids.len() == 1 && {
                        let sb = &cell[stub_ids[0]];
                        core_ids.iter().any(|&ci| {
                            let cb = &cell[ci];
                            sb.left <= cb.right + 0.12 * cw
                                && sb.right >= cb.left - 0.12 * cw
                                && sb.top <= cb.bottom + 0.10 * ch
                                && sb.bottom >= cb.top - 0.10 * ch
                        })
                    });
                if stub_ok && (4..=6).contains(&core_ids.len()) {
                    let nbox = |i: usize| -> (f64, f64, f64, f64) {
                        let b = &cell[i];
                        (
                            (b.left - c_left) / cw,
                            (b.top - c_top) / ch,
                            (b.right - c_left) / cw,
                            (b.bottom - c_top) / ch,
                        )
                    };
                    let npt =
                        |p: [f64; 2]| -> [f64; 2] { [(p[0] - c_left) / cw, (p[1] - c_top) / ch] };
                    let endpoints = |i: usize| -> ([f64; 2], [f64; 2]) {
                        let p0 = npt(p_start(&cell[i]));
                        let p1 = npt(p_end(&cell[i]));
                        if p0[1] <= p1[1] { (p0, p1) } else { (p1, p0) }
                    };
                    let check_two_rungs = |rungs: &[usize],
                                           x_lo: f64,
                                           x_hi: f64|
                     -> Option<(usize, usize, f64)> {
                        if rungs.len() != 2 {
                            return None;
                        }
                        for &idx in rungs {
                            let b = nbox(idx);
                            let p0 = npt(p_start(&cell[idx]));
                            let p1 = npt(p_end(&cell[idx]));
                            let dx = (p1[0] - p0[0]).abs();
                            let dy = (p1[1] - p0[1]).abs();
                            if (b.3 - b.1) > 0.15 || dx < 0.24 || dy > 0.30 * dx {
                                return None;
                            }
                        }
                        let mut s = [rungs[0], rungs[1]];
                        s.sort_by(|&a, &b| {
                            let ba = nbox(a);
                            let bb = nbox(b);
                            (0.5 * (ba.1 + ba.3)).total_cmp(&(0.5 * (bb.1 + bb.3)))
                        });
                        let (ih1, ih2) = (s[0], s[1]);
                        let (b1, b2) = (nbox(ih1), nbox(ih2));
                        let c1 = 0.5 * (b1.1 + b1.3);
                        let c2 = 0.5 * (b2.1 + b2.3);
                        if !(0.18..=0.48).contains(&c1)
                            || !(0.40..=0.76).contains(&c2)
                            || c2 < c1 + 0.12
                        {
                            return None;
                        }
                        let w_box = (x_hi - x_lo).max(0.25);
                        for b in [b1, b2] {
                            if b.0 < x_lo - 0.10 || b.2 > x_hi + 0.10 || (b.2 - b.0) < 0.30 * w_box
                            {
                                return None;
                            }
                        }
                        Some((ih1, ih2, c2))
                    };
                    let check_three_bars = |mut bars: Vec<usize>,
                                            x_lo: f64,
                                            x_hi: f64|
                     -> Option<(usize, usize, usize)> {
                        if bars.len() != 3 {
                            return None;
                        }
                        bars.sort_by(|&a, &b| {
                            let ba = nbox(a);
                            let bb = nbox(b);
                            (0.5 * (ba.1 + ba.3)).total_cmp(&(0.5 * (bb.1 + bb.3)))
                        });
                        let (ih1, ih2, c2) = check_two_rungs(&bars[..2], x_lo, x_hi)?;
                        let bot = bars[2];
                        let bb = nbox(bot);
                        let p0 = npt(p_start(&cell[bot]));
                        let p1 = npt(p_end(&cell[bot]));
                        let dx = (p1[0] - p0[0]).abs();
                        let dy = (p1[1] - p0[1]).abs();
                        let c3 = 0.5 * (bb.1 + bb.3);
                        if !(0.72..=1.00).contains(&c3)
                            || bb.3 < 0.75
                            || c3 < c2 + 0.12
                            || dx < 0.24
                        {
                            return None;
                        }
                        let w_box = (x_hi - x_lo).max(0.25);
                        let in_box = (bb.3 - bb.1) <= 0.15
                            && dy <= 0.30 * dx
                            && bb.0 >= x_lo - 0.14
                            && bb.2 <= x_hi + 0.22
                            && (bb.2 - bb.0) >= 0.35 * w_box;
                        let wide_qie = (bb.3 - bb.1) <= 0.28
                            && dy <= 0.42 * dx
                            && bb.0 <= 0.08
                            && bb.2 >= 0.88
                            && x_lo >= 0.05
                            && x_hi <= 0.95;
                        (in_box || wide_qie).then_some((ih1, ih2, bot))
                    };
                    let match_mu = || -> Option<Vec<usize>> {
                        if core_ids.len() == 5 {
                            let lvs: Vec<usize> = core_ids
                                .iter()
                                .copied()
                                .filter(|&i| {
                                    let (t, botp) = endpoints(i);
                                    let b = nbox(i);
                                    b.1 <= 0.22
                                        && b.3 >= 0.78
                                        && b.0 <= 0.34
                                        && (b.2 - b.0) <= 0.32
                                        && botp[1] >= t[1] + 0.62
                                        && (t[0] - botp[0]).abs() <= 0.20
                                })
                                .collect();
                            if lvs.len() != 1 {
                                return None;
                            }
                            let lv = lvs[0];
                            let lvb = nbox(lv);
                            let rem: Vec<usize> =
                                core_ids.iter().copied().filter(|&i| i != lv).collect();
                            let hzs: Vec<usize> = rem
                                .iter()
                                .copied()
                                .filter(|&i| {
                                    let b = nbox(i);
                                    if b.0 < lvb.0 - 0.20
                                        || b.0 > lvb.2 + 0.22
                                        || b.1 > 0.16
                                        || b.2 < 0.66
                                        || b.3 < 0.68
                                        || (b.2 - b.0) < 0.36
                                    {
                                        return false;
                                    }
                                    let mut top_min_x = f64::INFINITY;
                                    let mut top_max_x = f64::NEG_INFINITY;
                                    let mut rw_min_y = f64::INFINITY;
                                    let mut rw_max_y = f64::NEG_INFINITY;
                                    let mut bot_min_x = f64::INFINITY;
                                    for &idx in &cell[i].indices {
                                        if strokes[idx].kind == Kind::Extra {
                                            continue;
                                        }
                                        for p in &strokes[idx].pts {
                                            let np = npt([p[0], height_mm - p[1]]);
                                            if np[1] <= b.1 + 0.16 {
                                                top_min_x = top_min_x.min(np[0]);
                                                top_max_x = top_max_x.max(np[0]);
                                            }
                                            if np[0] >= b.2 - 0.24 {
                                                rw_min_y = rw_min_y.min(np[1]);
                                                rw_max_y = rw_max_y.max(np[1]);
                                            }
                                            if np[1] >= b.3 - 0.12 {
                                                bot_min_x = bot_min_x.min(np[0]);
                                            }
                                        }
                                    }
                                    top_min_x.is_finite()
                                        && top_max_x - top_min_x >= 0.26
                                        && rw_min_y.is_finite()
                                        && rw_max_y - rw_min_y >= 0.56
                                        && bot_min_x.is_finite()
                                        && bot_min_x >= b.0 + 0.32 * (b.2 - b.0)
                                })
                                .collect();
                            if hzs.len() != 1 {
                                return None;
                            }
                            let hz = hzs[0];
                            let hzb = nbox(hz);
                            let bars: Vec<usize> = rem.into_iter().filter(|&i| i != hz).collect();
                            let (ih1, ih2, bot) = check_three_bars(bars, lvb.0.min(hzb.0), hzb.2)?;
                            return Some(vec![lv, hz, ih1, ih2, bot]);
                        }
                        if core_ids.len() == 6 {
                            let mut lvs = Vec::new();
                            let mut rvs = Vec::new();
                            for &i in &core_ids {
                                let (t, botp) = endpoints(i);
                                let b = nbox(i);
                                if b.1 <= 0.24
                                    && b.3 >= 0.76
                                    && (b.2 - b.0) <= 0.28
                                    && botp[1] >= t[1] + 0.58
                                    && (t[0] - botp[0]).abs() <= 0.20
                                {
                                    if b.0 <= 0.34 {
                                        lvs.push(i);
                                    }
                                    if b.2 >= 0.66 && b.0 >= 0.54 {
                                        rvs.push(i);
                                    }
                                }
                            }
                            if lvs.len() != 1 || rvs.len() != 1 || lvs[0] == rvs[0] {
                                return None;
                            }
                            let (lv, rv) = (lvs[0], rvs[0]);
                            let (lvb, rvb) = (nbox(lv), nbox(rv));
                            if rvb.0 < lvb.2 + 0.16 {
                                return None;
                            }
                            let rem: Vec<usize> = core_ids
                                .iter()
                                .copied()
                                .filter(|&i| i != lv && i != rv)
                                .collect();
                            let tbs: Vec<usize> = rem
                                .iter()
                                .copied()
                                .filter(|&i| {
                                    let b = nbox(i);
                                    let p0 = npt(p_start(&cell[i]));
                                    let p1 = npt(p_end(&cell[i]));
                                    let dx = (p1[0] - p0[0]).abs();
                                    let dy = (p1[1] - p0[1]).abs();
                                    b.1 <= 0.12
                                        && b.3 <= 0.20
                                        && (b.3 - b.1) <= 0.14
                                        && dx >= 0.28
                                        && dy <= 0.28 * dx
                                        && (lvb.0 - 0.14..=lvb.2 + 0.20).contains(&b.0)
                                        && (rvb.0 - 0.20..=rvb.2 + 0.14).contains(&b.2)
                                })
                                .collect();
                            if tbs.len() != 1 {
                                return None;
                            }
                            let tb = tbs[0];
                            let bars: Vec<usize> = rem.into_iter().filter(|&i| i != tb).collect();
                            let (ih1, ih2, bot) = check_three_bars(bars, lvb.0, rvb.2)?;
                            return Some(vec![lv, tb, rv, ih1, ih2, bot]);
                        }
                        if core_ids.len() == 4 {
                            // Form C: fused `冂` arch (`[arch, ih1, ih2, bot]`).
                            let archs: Vec<usize> = core_ids
                                .iter()
                                .copied()
                                .filter(|&i| {
                                    let b = nbox(i);
                                    if b.0 > 0.30
                                        || b.2 < 0.70
                                        || b.1 > 0.14
                                        || b.3 < 0.72
                                        || (b.2 - b.0) < 0.48
                                    {
                                        return false;
                                    }
                                    let p0 = npt(p_start(&cell[i]));
                                    let p1 = npt(p_end(&cell[i]));
                                    if p0[1] < 0.64 || p1[1] < 0.64 || (p0[0] - p1[0]).abs() < 0.34
                                    {
                                        return false;
                                    }
                                    let bw = b.2 - b.0;
                                    let mut l_min_y = f64::INFINITY;
                                    let mut l_max_y = f64::NEG_INFINITY;
                                    let mut r_min_y = f64::INFINITY;
                                    let mut r_max_y = f64::NEG_INFINITY;
                                    let mut t_min_x = f64::INFINITY;
                                    let mut t_max_x = f64::NEG_INFINITY;
                                    let mut has_mid_bot = false;
                                    for &idx in &cell[i].indices {
                                        if strokes[idx].kind == Kind::Extra {
                                            continue;
                                        }
                                        for p in &strokes[idx].pts {
                                            let np = npt([p[0], height_mm - p[1]]);
                                            if np[0] <= b.0 + 0.24 * bw {
                                                l_min_y = l_min_y.min(np[1]);
                                                l_max_y = l_max_y.max(np[1]);
                                            }
                                            if np[0] >= b.2 - 0.24 * bw {
                                                r_min_y = r_min_y.min(np[1]);
                                                r_max_y = r_max_y.max(np[1]);
                                            }
                                            if np[1] <= b.1 + 0.16 {
                                                t_min_x = t_min_x.min(np[0]);
                                                t_max_x = t_max_x.max(np[0]);
                                            }
                                            if np[1] >= b.3 - 0.08
                                                && np[0] >= b.0 + 0.30 * bw
                                                && np[0] <= b.2 - 0.30 * bw
                                            {
                                                has_mid_bot = true;
                                            }
                                        }
                                    }
                                    !has_mid_bot
                                        && l_min_y.is_finite()
                                        && l_max_y - l_min_y >= 0.56
                                        && r_min_y.is_finite()
                                        && r_max_y - r_min_y >= 0.52
                                        && t_min_x.is_finite()
                                        && t_max_x - t_min_x >= 0.34
                                })
                                .collect();
                            if archs.len() == 1 {
                                let ar = archs[0];
                                let arb = nbox(ar);
                                let bars: Vec<usize> =
                                    core_ids.iter().copied().filter(|&i| i != ar).collect();
                                if let Some((ih1, ih2, bot)) = check_three_bars(bars, arb.0, arb.2)
                                {
                                    return Some(vec![ar, ih1, ih2, bot]);
                                }
                            }
                            // Form D: single-stroke fused `⊐` (`[lv, hz_bot, ih1, ih2]`).
                            let lvs: Vec<usize> = core_ids
                                .iter()
                                .copied()
                                .filter(|&i| {
                                    let (t, botp) = endpoints(i);
                                    let b = nbox(i);
                                    b.1 <= 0.26
                                        && b.3 >= 0.78
                                        && b.0 <= 0.26
                                        && (b.2 - b.0) <= 0.28
                                        && botp[1] >= t[1] + 0.58
                                        && (t[0] - botp[0]).abs() <= 0.20
                                })
                                .collect();
                            if lvs.len() != 1 {
                                return None;
                            }
                            let lv = lvs[0];
                            let lvb = nbox(lv);
                            let rem: Vec<usize> =
                                core_ids.iter().copied().filter(|&i| i != lv).collect();
                            let hzbs: Vec<usize> = rem
                                .iter()
                                .copied()
                                .filter(|&i| {
                                    let primary_cnt = cell[i]
                                        .indices
                                        .iter()
                                        .filter(|&&idx| strokes[idx].kind != Kind::Extra)
                                        .count();
                                    if primary_cnt != 1 {
                                        return false;
                                    }
                                    let b = nbox(i);
                                    let bw = b.2 - b.0;
                                    if b.0 > lvb.2 + 0.16
                                        || b.1 > 0.20
                                        || b.2 < 0.82
                                        || b.3 < 0.80
                                        || bw < 0.52
                                    {
                                        return false;
                                    }
                                    let p0 = npt(p_start(&cell[i]));
                                    let p1 = npt(p_end(&cell[i]));
                                    if p0[0] > b.0 + 0.28 * bw
                                        || p0[1] > b.1 + 0.22
                                        || p1[0] > b.0 + 0.36 * bw
                                        || p1[1] < b.3 - 0.18
                                    {
                                        return false;
                                    }
                                    let mut t_min_x = f64::INFINITY;
                                    let mut t_max_x = f64::NEG_INFINITY;
                                    let mut r_min_y = f64::INFINITY;
                                    let mut r_max_y = f64::NEG_INFINITY;
                                    let mut b_min_x = f64::INFINITY;
                                    let mut b_max_x = f64::NEG_INFINITY;
                                    for &idx in &cell[i].indices {
                                        if strokes[idx].kind == Kind::Extra {
                                            continue;
                                        }
                                        for p in &strokes[idx].pts {
                                            let np = npt([p[0], height_mm - p[1]]);
                                            if np[1] <= b.1 + 0.18 {
                                                t_min_x = t_min_x.min(np[0]);
                                                t_max_x = t_max_x.max(np[0]);
                                            }
                                            if np[0] >= b.2 - 0.22 * bw {
                                                r_min_y = r_min_y.min(np[1]);
                                                r_max_y = r_max_y.max(np[1]);
                                            }
                                            if np[1] >= b.3 - 0.14 {
                                                b_min_x = b_min_x.min(np[0]);
                                                b_max_x = b_max_x.max(np[0]);
                                            }
                                        }
                                    }
                                    t_min_x.is_finite()
                                        && t_max_x - t_min_x >= 0.36
                                        && r_min_y.is_finite()
                                        && r_max_y - r_min_y >= 0.58
                                        && b_min_x.is_finite()
                                        && b_max_x - b_min_x >= 0.36
                                })
                                .collect();
                            if hzbs.len() != 1 {
                                return None;
                            }
                            let hzb_id = hzbs[0];
                            let hzb = nbox(hzb_id);
                            let rungs: Vec<usize> =
                                rem.into_iter().filter(|&i| i != hzb_id).collect();
                            let (ih1, ih2, _) = check_two_rungs(&rungs, lvb.0.min(hzb.0), hzb.2)?;
                            return Some(vec![lv, hzb_id, ih1, ih2]);
                        }
                        None
                    };

                    if let Some(mut seq) = match_mu() {
                        if let Some(&st_id) = stub_ids.first() {
                            insert_stub_after_nearest_core(&cell, &mut seq, st_id);
                        }
                        let mut slots: Vec<Option<BatchBox>> = cell.into_iter().map(Some).collect();
                        let batches: Vec<BatchBox> =
                            seq.into_iter().map(|i| slots[i].take().unwrap()).collect();
                        let refs: Vec<&[BatchBox]> =
                            batches.iter().map(std::slice::from_ref).collect();
                        mark_canonical(&refs, strokes, cell_canonical);
                        for batch in batches {
                            *cursor = *strokes[*batch.indices.last().unwrap()].pts.last().unwrap();
                            order.extend(batch.indices);
                        }
                        return;
                    }
                }
            }
        }
    }

    // 0a-20. `立` / `立字旁` / `立字头` (`上点 -> 上横 -> 左点 -> 右短撇 -> 底长横/提`).
    // Placed in its own `all_centerline` block so flattened `立字头` subcells match without
    // relaxing line 716's `0.38 * cw` guard for Rules `0a-3..0a-19`.
    if let Some(seq) = try_rule_0a20_li(&cell, strokes, height_mm, depth, cursor) {
        let mut slots: Vec<Option<BatchBox>> = cell.into_iter().map(Some).collect();
        let batches: Vec<BatchBox> = seq.into_iter().map(|i| slots[i].take().unwrap()).collect();
        let refs: Vec<&[BatchBox]> = batches.iter().map(std::slice::from_ref).collect();
        mark_canonical(&refs, strokes, cell_canonical);
        for batch in batches {
            *cursor = *strokes[*batch.indices.last().unwrap()].pts.last().unwrap();
            order.extend(batch.indices);
        }
        return;
    }

    // 0a-25. `日` / `日字旁` / `日字头` / `日字底` / `白` / `白字旁` / `百` (1-rung closed box,
    // optionally with top short `撇` or fused `pie_lv`). Placed outside line 716's guard so narrow
    // `日字旁` and squat `日字头`/`日字底` match without relaxing Rules `0a-3..0a-24`.
    if let Some(seq) = try_rule_0a25_ri_bai(&cell, strokes, height_mm, depth) {
        let mut slots: Vec<Option<BatchBox>> = cell.into_iter().map(Some).collect();
        let batches: Vec<BatchBox> = seq.into_iter().map(|i| slots[i].take().unwrap()).collect();
        let refs: Vec<&[BatchBox]> = batches.iter().map(std::slice::from_ref).collect();
        mark_canonical(&refs, strokes, cell_canonical);
        for batch in batches {
            *cursor = *strokes[*batch.indices.last().unwrap()].pts.last().unwrap();
            order.extend(batch.indices);
        }
        return;
    }

    // 0a-26. `止` / `止字旁` / `正` / `正字旁` / `龰` / `疋` / `足` 下半构件 (`[tb?, stem, rb, lv, bot]`).
    // Placed outside line 716's `0.38 * cw` guard so flattened `止`/`龰`/`疋` subcells match
    // without relaxing Rules `0a-3..0a-24`.
    if let Some(seq) = try_rule_0a26_zhi(&cell, strokes, height_mm, depth) {
        let mut slots: Vec<Option<BatchBox>> = cell.into_iter().map(Some).collect();
        let batches: Vec<BatchBox> = seq.into_iter().map(|i| slots[i].take().unwrap()).collect();
        let refs: Vec<&[BatchBox]> = batches.iter().map(std::slice::from_ref).collect();
        mark_canonical(&refs, strokes, cell_canonical);
        for batch in batches {
            *cursor = *strokes[*batch.indices.last().unwrap()].pts.last().unwrap();
            order.extend(batch.indices);
        }
        return;
    }

    // 0a-27. `田` / `由` / `甲` / `申` (`田`/`由`: `[lv, hz, ih, iv, bot]`; `甲`/`申`: `[lv, hz, ih, bot, iv]`).
    // Placed outside line 716's `0.38 * cw` guard and before `Rule 0b` so cross-divided closed boxes
    // follow GF0023-2020 order (putting protruding-bottom `iv` last for `甲`/`申`).
    if let Some(seq) = try_rule_0a27_tian(&cell, strokes, height_mm, depth) {
        let mut slots: Vec<Option<BatchBox>> = cell.into_iter().map(Some).collect();
        let batches: Vec<BatchBox> = seq.into_iter().map(|i| slots[i].take().unwrap()).collect();
        let refs: Vec<&[BatchBox]> = batches.iter().map(std::slice::from_ref).collect();
        mark_canonical(&refs, strokes, cell_canonical);
        for batch in batches {
            *cursor = *strokes[*batch.indices.last().unwrap()].pts.last().unwrap();
            order.extend(batch.indices);
        }
        return;
    }

    // 0a-28. `隹` / `隹字构件` (`[lp, lv, td?, h1, h2, h3, cv, h4]` or fused `亻` `[ren, td?, h1, h2, h3, cv, h4]`).
    // Placed outside line 716's guard and before recursive splits / `emit_cell_flat` so `左竖` is not
    // pushed last by `emit_cell_flat`'s horizontal-crossing penalty.
    if let Some(seq) = try_rule_0a28_zhui(&cell, strokes, height_mm, depth) {
        let mut slots: Vec<Option<BatchBox>> = cell.into_iter().map(Some).collect();
        let batches: Vec<BatchBox> = seq.into_iter().map(|i| slots[i].take().unwrap()).collect();
        let refs: Vec<&[BatchBox]> = batches.iter().map(std::slice::from_ref).collect();
        mark_canonical(&refs, strokes, cell_canonical);
        for batch in batches {
            *cursor = *strokes[*batch.indices.last().unwrap()].pts.last().unwrap();
            order.extend(batch.indices);
        }
        return;
    }

    // 0a-29. `艮` / `良` / left-form `良`/`即` (`GF0023-2020`: `[td?, hz|tb+rv, ih1, ih2?, lv, ti, pie+na | dot]`).
    // Placed outside line 716's guard and before recursive splits / `emit_cell_flat` so `竖提`'s
    // `提` is not deferred past `撇`/`捺` and `捺` is not emitted ahead of `撇`.
    if let Some(seq) = try_rule_0a29_gen_liang(&cell, strokes, height_mm, depth) {
        let mut slots: Vec<Option<BatchBox>> = cell.into_iter().map(Some).collect();
        let batches: Vec<BatchBox> = seq.into_iter().map(|i| slots[i].take().unwrap()).collect();
        let refs: Vec<&[BatchBox]> = batches.iter().map(std::slice::from_ref).collect();
        mark_canonical(&refs, strokes, cell_canonical);
        for batch in batches {
            *cursor = *strokes[*batch.indices.last().unwrap()].pts.last().unwrap();
            order.extend(batch.indices);
        }
        return;
    }

    if depth < 6 && cell.len() >= 3 {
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
        let is_tiny_foot = |b: &BatchBox| b.w() <= 0.16 * cw && b.h() <= 0.16 * ch;
        let is_upper_foot = |b: &BatchBox| {
            is_tiny_foot(b)
                && b.bottom <= c_top + 0.20 * ch
                && (b.right <= c_left + 0.20 * cw || b.left >= c_right - 0.20 * cw)
        };
        let is_lower_foot = |b: &BatchBox| {
            is_tiny_foot(b)
                && b.top >= c_bottom - 0.20 * ch
                && (b.right <= c_left + 0.20 * cw || b.left >= c_right - 0.20 * cw)
        };

        // 0. Symmetric middle-first (`小`/`少`/`水`/`办`): center vertical/hooked stem
        // precedes left and right wings (plus optional bottom-wide sweep in `少`).
        // Must run before Left-Right radical splitting.
        if cw >= 2.0 && ch >= 2.0 {
            if let Some((m_idx, left_wing, right_wing)) =
                find_symmetric_middle(&cell, c_left, c_top, cw, ch)
            {
                mark_canonical(&[&cell], strokes, cell_canonical);
                let mut slots: Vec<Option<BatchBox>> = cell.into_iter().map(Some).collect();
                let mid_box = slots[m_idx].take().unwrap();
                let lw: Vec<BatchBox> = left_wing
                    .into_iter()
                    .map(|i| slots[i].take().unwrap())
                    .collect();
                let rw: Vec<BatchBox> = right_wing
                    .into_iter()
                    .map(|i| slots[i].take().unwrap())
                    .collect();
                emit_cell_flat(vec![mid_box], strokes, cursor, order);
                emit_cell_recursive(
                    lw,
                    strokes,
                    height_mm,
                    cursor,
                    order,
                    depth + 1,
                    cell_canonical,
                );
                emit_cell_recursive(
                    rw,
                    strokes,
                    height_mm,
                    cursor,
                    order,
                    depth + 1,
                    cell_canonical,
                );
                return;
            }
            if cell.len() >= 4 {
                let mut sweeps = cell.iter().enumerate().filter(|(_, b)| {
                    b.w() >= 0.65 * cw
                        && b.top >= c_top + 0.46 * ch
                        && b.bottom >= c_top + 0.88 * ch
                });
                if let (Some((s_idx, _)), None) = (sweeps.next(), sweeps.next()) {
                    let sweep_top = cell[s_idx].top;
                    let upper_indices: Vec<usize> =
                        (0..cell.len()).filter(|&i| i != s_idx).collect();
                    let upper: Vec<BatchBox> = upper_indices
                        .iter()
                        .map(|&i| BatchBox {
                            left: cell[i].left,
                            top: cell[i].top,
                            right: cell[i].right,
                            bottom: cell[i].bottom,
                            indices: cell[i].indices.clone(),
                        })
                        .collect();
                    let (mut ul, mut ut, mut ur, mut ub) = (
                        f64::INFINITY,
                        f64::INFINITY,
                        f64::NEG_INFINITY,
                        f64::NEG_INFINITY,
                    );
                    for b in &upper {
                        ul = ul.min(b.left);
                        ut = ut.min(b.top);
                        ur = ur.max(b.right);
                        ub = ub.max(b.bottom);
                    }
                    let (uw, uh) = ((ur - ul).max(0.0), (ub - ut).max(0.0));
                    if uw >= 1.5
                        && uh >= 1.5
                        && let Some((m_idx, left_wing, right_wing)) =
                            find_symmetric_middle(&upper, ul, ut, uw, uh)
                        && upper[m_idx].bottom <= sweep_top + 0.18 * ch
                    {
                        mark_canonical(&[&cell], strokes, cell_canonical);
                        let mut slots: Vec<Option<BatchBox>> = cell.into_iter().map(Some).collect();
                        let sweep_box = slots[s_idx].take().unwrap();
                        let mid_box = slots[upper_indices[m_idx]].take().unwrap();
                        let lw: Vec<BatchBox> = left_wing
                            .into_iter()
                            .map(|i| slots[upper_indices[i]].take().unwrap())
                            .collect();
                        let rw: Vec<BatchBox> = right_wing
                            .into_iter()
                            .map(|i| slots[upper_indices[i]].take().unwrap())
                            .collect();
                        emit_cell_flat(vec![mid_box], strokes, cursor, order);
                        emit_cell_recursive(
                            lw,
                            strokes,
                            height_mm,
                            cursor,
                            order,
                            depth + 1,
                            cell_canonical,
                        );
                        emit_cell_recursive(
                            rw,
                            strokes,
                            height_mm,
                            cursor,
                            order,
                            depth + 1,
                            cell_canonical,
                        );
                        emit_cell_flat(vec![sweep_box], strokes, cursor, order);
                        return;
                    }
                }
            }
        }

        // 0j-1. `皿字底` (and separated multi-batch `皿`, e.g. synthetic fixtures; real-font
        // standalone `皿` currently fuses into 1 batch during `groups()`):
        // runs ahead of full-enclosure `Rule 0b` so a multi-batch `皿` cell does not recurse onto
        // 2 inner stems and emit them right-to-left. Canonical order:
        // `[upper] -> 左竖 -> 横折 (or 上横 -> 右竖) -> 内左竖 -> 内右竖 -> 底长横` (or `冂` form).
        if cw >= 2.0 && ch >= 2.0 && cell.len() >= 4 {
            let b_start = |b: &BatchBox| -> [f64; 2] {
                let idx = b
                    .indices
                    .iter()
                    .copied()
                    .find(|&i| strokes[i].kind != Kind::Extra)
                    .unwrap_or(b.indices[0]);
                let p = strokes[idx].pts[0];
                [p[0], height_mm - p[1]]
            };
            let b_end = |b: &BatchBox| -> [f64; 2] {
                let idx = b
                    .indices
                    .iter()
                    .copied()
                    .rfind(|&i| strokes[i].kind != Kind::Extra)
                    .unwrap_or(*b.indices.last().unwrap());
                let p = *strokes[idx].pts.last().unwrap();
                [p[0], height_mm - p[1]]
            };
            let emit_raw = |items: Vec<BatchBox>, cursor: &mut Point, order: &mut Vec<usize>| {
                for batch in items {
                    *cursor = *strokes[*batch.indices.last().unwrap()].pts.last().unwrap();
                    order.extend(batch.indices);
                }
            };
            let bar_cands: Vec<usize> = cell
                .iter()
                .enumerate()
                .filter(|(_, b)| {
                    let p0 = b_start(b);
                    let p1 = b_end(b);
                    b.w() >= 0.72 * cw
                        && b.h() <= 0.17 * ch
                        && b.top >= c_top + 0.84 * ch
                        && b.bottom >= c_top + 0.93 * ch
                        && p1[0] > p0[0] + 0.50 * cw
                })
                .map(|(i, _)| i)
                .collect();
            if bar_cands.len() == 1 {
                let bar_i = bar_cands[0];
                let bar = &cell[bar_i];
                let frames_a: Vec<usize> = cell
                    .iter()
                    .enumerate()
                    .filter(|&(i, b)| {
                        if i == bar_i {
                            return false;
                        }
                        let p1 = b_end(b);
                        b.w() >= 0.38 * cw
                            && b.h() >= 0.16 * ch
                            && b.left >= c_left + 0.04 * cw
                            && b.left <= c_left + 0.44 * cw
                            && b.right <= bar.right - 0.08 * cw
                            && b.right >= c_left + 0.68 * cw
                            && b.bottom >= bar.top - 0.06 * ch
                            && b.bottom <= bar.bottom + 0.03 * ch
                            && p1[0] >= b.right - 0.12 * cw
                            && p1[1] >= b.bottom - 0.12 * ch
                    })
                    .map(|(i, _)| i)
                    .collect();
                let frame_spec: Option<(Vec<usize>, f64, f64, f64, bool)> = if frames_a.len() == 1 {
                    let fi = frames_a[0];
                    let fr = &cell[fi];
                    let p0 = b_start(fr);
                    let is_jiong = p0[1] >= fr.bottom - 0.12 * ch && p0[0] <= fr.left + 0.12 * cw;
                    Some((vec![fi], fr.left, fr.top, fr.right, is_jiong))
                } else {
                    let tops: Vec<usize> = cell
                        .iter()
                        .enumerate()
                        .filter(|&(i, b)| {
                            i != bar_i
                                && b.w() >= 0.38 * cw
                                && b.h() <= 0.12 * ch
                                && b.right <= bar.right - 0.08 * cw
                                && b.right >= c_left + 0.68 * cw
                        })
                        .map(|(i, _)| i)
                        .collect();
                    let mut pairs = Vec::new();
                    for ti in tops {
                        let tb = &cell[ti];
                        let rws: Vec<usize> = cell
                            .iter()
                            .enumerate()
                            .filter(|&(i, b)| {
                                i != bar_i
                                    && i != ti
                                    && b.w() <= 0.12 * cw
                                    && b.cx() >= tb.right - 0.08 * cw
                                    && b.cx() <= tb.right + 0.05 * cw
                                    && b.top >= tb.top - 0.05 * ch
                                    && b.top <= tb.bottom + 0.05 * ch
                                    && b.bottom >= bar.top - 0.06 * ch
                                    && b.bottom <= bar.bottom + 0.03 * ch
                            })
                            .map(|(i, _)| i)
                            .collect();
                        if rws.len() == 1 {
                            let ri = rws[0];
                            let rw = &cell[ri];
                            pairs.push((
                                vec![ti, ri],
                                tb.left,
                                tb.top,
                                tb.right.max(rw.right),
                                false,
                            ));
                        }
                    }
                    if pairs.len() == 1 { pairs.pop() } else { None }
                };
                if let Some((fr_ids, min_left, min_top, min_right, is_jiong)) = frame_spec {
                    let fh = (bar.bottom - min_top).max(0.01);
                    let mut stem_ids: Vec<usize> = cell
                        .iter()
                        .enumerate()
                        .filter(|&(i, b)| {
                            if i == bar_i || fr_ids.contains(&i) {
                                return false;
                            }
                            let p0 = b_start(b);
                            let p1 = b_end(b);
                            b.w() <= 0.14 * cw
                                && b.h() >= 0.55 * fh
                                && b.top >= min_top - 0.08 * ch
                                && b.top <= min_top + 0.42 * fh
                                && b.bottom >= bar.top - 0.06 * ch
                                && b.bottom <= bar.bottom + 0.03 * ch
                                && b.cx() >= min_left - 0.10 * cw
                                && b.cx() <= min_right - 0.08 * cw
                                && p1[1] > p0[1]
                        })
                        .map(|(i, _)| i)
                        .collect();
                    stem_ids.sort_by(|&a, &b| cell[a].cx().total_cmp(&cell[b].cx()));
                    let corner_stubs: Vec<usize> = cell
                        .iter()
                        .enumerate()
                        .filter(|&(i, b)| {
                            i != bar_i
                                && !fr_ids.contains(&i)
                                && !stem_ids.contains(&i)
                                && b.w() <= 0.10 * cw
                                && b.h() <= 0.10 * ch
                                && b.right >= min_left - 0.08 * cw
                                && b.left <= min_left + 0.08 * cw
                                && b.bottom >= min_top - 0.05 * ch
                                && b.top <= min_top + 0.15 * ch
                        })
                        .map(|(i, _)| i)
                        .collect();
                    let stems_spaced = stem_ids
                        .windows(2)
                        .all(|w| cell[w[1]].cx() - cell[w[0]].cx() >= 0.08 * cw);
                    let used_count = 1 + fr_ids.len() + stem_ids.len() + corner_stubs.len();
                    let has_upper = used_count < cell.len();
                    let stem_pattern_ok = stems_spaced
                        && if is_jiong {
                            stem_ids.len() == 2 && cell[stem_ids[0]].cx() > min_left + 0.06 * cw
                        } else {
                            (stem_ids.len() == 3
                                && cell[stem_ids[0]].cx() <= min_left + 0.10 * cw
                                && cell[stem_ids[1]].cx() > min_left + 0.08 * cw)
                                || (stem_ids.len() == 2
                                    && cell[stem_ids[0]].cx() > min_left + 0.06 * cw
                                    && (has_upper || cell[fr_ids[0]].indices.len() >= 2))
                        };
                    let upper_ok = if !has_upper {
                        min_top <= c_top + 0.18 * ch
                    } else {
                        min_top >= c_top + 0.30 * ch
                            && cell.iter().enumerate().all(|(i, b)| {
                                i == bar_i
                                    || fr_ids.contains(&i)
                                    || stem_ids.contains(&i)
                                    || corner_stubs.contains(&i)
                                    || b.bottom <= min_top + 0.14 * ch
                                    || (b.right <= min_left + 0.12 * cw && b.bottom <= bar.bottom)
                            })
                    };
                    if stem_pattern_ok && upper_ok {
                        let mut slots: Vec<Option<BatchBox>> = cell.into_iter().map(Some).collect();
                        let bar_box = slots[bar_i].take().unwrap();
                        let fr_boxes: Vec<BatchBox> = fr_ids
                            .into_iter()
                            .map(|i| slots[i].take().unwrap())
                            .collect();
                        let stub_boxes: Vec<BatchBox> = corner_stubs
                            .into_iter()
                            .map(|i| slots[i].take().unwrap())
                            .collect();
                        let mut stem_boxes: Vec<BatchBox> = stem_ids
                            .into_iter()
                            .map(|i| slots[i].take().unwrap())
                            .collect();
                        let upper_boxes: Vec<BatchBox> = slots.into_iter().flatten().collect();
                        let (mut left_stem, inner_stems) = if !is_jiong && stem_boxes.len() == 3 {
                            let inner = stem_boxes.split_off(1);
                            (stem_boxes, inner)
                        } else {
                            (Vec::new(), stem_boxes)
                        };
                        let mut stub_prefix = stub_boxes;
                        stub_prefix.append(&mut left_stem);
                        let left_stem = stub_prefix;
                        let bar_vec = vec![bar_box];
                        mark_canonical(
                            &[&upper_boxes, &left_stem, &fr_boxes, &inner_stems, &bar_vec],
                            strokes,
                            cell_canonical,
                        );
                        if !upper_boxes.is_empty() {
                            emit_cell_recursive(
                                upper_boxes,
                                strokes,
                                height_mm,
                                cursor,
                                order,
                                depth + 1,
                                cell_canonical,
                            );
                        }
                        emit_raw(left_stem, cursor, order);
                        emit_raw(fr_boxes, cursor, order);
                        emit_raw(inner_stems, cursor, order);
                        emit_raw(bar_vec, cursor, order);
                        return;
                    }
                }
            }
        }

        // 0b. Full enclosure `囗` (`回`/`国`/`围`/`圆`): outer open frame -> inner core -> bottom seal last.
        if cw >= 2.0 && ch >= 2.0 {
            let is_wei_inner = |b: &BatchBox| {
                b.left >= c_left + 0.06 * cw
                    && b.right <= c_right - 0.06 * cw
                    && b.top >= c_top + 0.06 * ch
                    && b.bottom <= c_bottom - 0.05 * ch
                    && b.w() <= 0.82 * cw
                    && b.h() <= 0.84 * ch
            };
            // Form A: outer frame containing the bottom seal merged with at least one wall
            // (partitioning out the bottom seal and tiny lower corner feet even if Rule K2
            // emitted `bottom_seal` ahead of `top_right`, or if `┐` sits in its own batch).
            let form_a = cell.iter().enumerate().find_map(|(pos, fb)| {
                if fb.w() < 0.72 * cw || fb.h() < 0.72 * ch || fb.indices.len() < 2 {
                    return None;
                }
                let is_fb_seal = |idx: usize| {
                    let (sl, st, sr, sb) = stroke_box_down(&strokes[idx], height_mm);
                    sr - sl >= 0.55 * cw && sb - st <= 0.25 * ch && st >= c_top + 0.72 * ch
                };
                let is_fb_lower_foot = |idx: usize| {
                    let (sl, st, sr, sb) = stroke_box_down(&strokes[idx], height_mm);
                    sr - sl <= 0.16 * cw && sb - st <= 0.16 * ch && st >= c_bottom - 0.20 * ch
                };
                let mut open_idx = Vec::new();
                let mut seal_idx = Vec::new();
                let mut saw_seal = false;
                for &idx in &fb.indices {
                    if is_fb_seal(idx) {
                        saw_seal = true;
                        seal_idx.push(idx);
                    } else if is_fb_lower_foot(idx) {
                        seal_idx.push(idx);
                    } else {
                        open_idx.push(idx);
                    }
                }
                (saw_seal && !open_idx.is_empty()).then_some((pos, open_idx, seal_idx))
            });
            if let Some((fb_pos, open_idx, seal_idx)) = form_a {
                let is_outer_wall = |b: &BatchBox| {
                    let is_left = b.left <= c_left + 0.18 * cw
                        && b.right <= c_left + 0.30 * cw
                        && b.h() >= 0.35 * ch;
                    let is_tr = b.right >= c_right - 0.18 * cw
                        && b.top <= c_top + 0.22 * ch
                        && b.h() >= 0.45 * ch
                        && b.w() >= 0.50 * cw;
                    let is_top = b.w() >= 0.55 * cw && b.bottom <= c_top + 0.26 * ch;
                    let is_right_wall =
                        b.left >= c_right - 0.18 * cw && b.w() <= 0.20 * cw && b.h() >= 0.20 * ch;
                    is_left || is_tr || is_top || is_right_wall
                };
                let mut open_extra = Vec::new();
                let mut seal_feet = Vec::new();
                let mut inner_a = Vec::new();
                let mut inner_ok = true;
                for (i, b) in cell.iter().enumerate() {
                    if i == fb_pos {
                        continue;
                    }
                    if is_upper_foot(b) || is_outer_wall(b) {
                        open_extra.push(i);
                    } else if is_lower_foot(b) {
                        seal_feet.push(i);
                    } else if is_wei_inner(b) {
                        inner_a.push(i);
                    } else {
                        inner_ok = false;
                        break;
                    }
                }
                if inner_ok && !inner_a.is_empty() {
                    let width_bound = c_right.max(1.0);
                    let open_box = BatchBox::from_group(open_idx, strokes, width_bound, height_mm);
                    let (mut ol, mut ot, mut or, mut ob) =
                        (open_box.left, open_box.top, open_box.right, open_box.bottom);
                    for &i in &open_extra {
                        ol = ol.min(cell[i].left);
                        ot = ot.min(cell[i].top);
                        or = or.max(cell[i].right);
                        ob = ob.max(cell[i].bottom);
                    }
                    if (or - ol) >= 0.65 * cw && (ob - ot) >= 0.65 * ch {
                        mark_canonical(&[&cell], strokes, cell_canonical);
                        let mut slots: Vec<Option<BatchBox>> = cell.into_iter().map(Some).collect();
                        let _ = slots[fb_pos].take();
                        let seal_box =
                            BatchBox::from_group(seal_idx, strokes, width_bound, height_mm);
                        let mut open_batch = vec![open_box];
                        open_batch.extend(open_extra.into_iter().map(|i| slots[i].take().unwrap()));
                        let inner_batch: Vec<BatchBox> = inner_a
                            .into_iter()
                            .map(|i| slots[i].take().unwrap())
                            .collect();
                        let mut seal_batch = vec![seal_box];
                        seal_batch.extend(seal_feet.into_iter().map(|i| slots[i].take().unwrap()));
                        // Emit the open frame (`left_vert -> top_right`) first without
                        // reordering its internal human sequence.
                        *cursor = *strokes[*open_batch[0].indices.last().unwrap()]
                            .pts
                            .last()
                            .unwrap();
                        order.extend(open_batch[0].indices.iter().copied());
                        if open_batch.len() > 1 {
                            let extra_walls = open_batch.split_off(1);
                            emit_cell_flat(extra_walls, strokes, cursor, order);
                        }
                        emit_cell_recursive(
                            inner_batch,
                            strokes,
                            height_mm,
                            cursor,
                            order,
                            depth + 1,
                            cell_canonical,
                        );
                        emit_cell_flat(seal_batch, strokes, cursor, order);
                        return;
                    }
                }
            }
            // Form B: outer walls separated into distinct batches (e.g. Kai footed corners in `国`).
            let mut outer_left = Vec::new();
            let mut outer_tr = Vec::new();
            let mut outer_seal = Vec::new();
            let mut inner = Vec::new();
            let mut has_left = false;
            let mut has_tr = false;
            let mut has_top = false;
            let mut has_right_wall = false;
            let mut has_seal = false;
            for b in cell {
                let is_seal =
                    b.w() >= 0.58 * cw && b.top >= c_top + 0.72 * ch && b.h() <= 0.25 * ch;
                let is_left = b.left <= c_left + 0.18 * cw
                    && b.right <= c_left + 0.30 * cw
                    && b.h() >= 0.35 * ch;
                let is_tr = b.right >= c_right - 0.18 * cw
                    && b.top <= c_top + 0.22 * ch
                    && b.h() >= 0.45 * ch
                    && b.w() >= 0.50 * cw;
                let is_top = b.w() >= 0.55 * cw && b.bottom <= c_top + 0.26 * ch;
                let is_right_wall =
                    b.left >= c_right - 0.18 * cw && b.w() <= 0.20 * cw && b.h() >= 0.20 * ch;
                if is_seal {
                    has_seal = true;
                    outer_seal.push(b);
                } else if is_left {
                    has_left = true;
                    outer_left.push(b);
                } else if is_tr {
                    has_tr = true;
                    outer_tr.push(b);
                } else if is_top {
                    has_top = true;
                    outer_tr.push(b);
                } else if is_right_wall {
                    has_right_wall = true;
                    outer_tr.push(b);
                } else if is_upper_foot(&b) {
                    if b.right <= c_left + 0.20 * cw {
                        outer_left.push(b);
                    } else {
                        outer_tr.push(b);
                    }
                } else if is_lower_foot(&b) {
                    outer_seal.push(b);
                } else {
                    inner.push(b);
                }
            }
            if has_left
                && (has_tr || (has_top && has_right_wall))
                && has_seal
                && !inner.is_empty()
                && inner.iter().all(is_wei_inner)
            {
                mark_canonical(
                    &[&outer_left, &outer_tr, &inner, &outer_seal],
                    strokes,
                    cell_canonical,
                );
                emit_cell_flat(outer_left, strokes, cursor, order);
                emit_cell_flat(outer_tr, strokes, cursor, order);
                emit_cell_recursive(
                    inner,
                    strokes,
                    height_mm,
                    cursor,
                    order,
                    depth + 1,
                    cell_canonical,
                );
                emit_cell_flat(outer_seal, strokes, cursor, order);
                return;
            }
            outer_left.extend(outer_tr);
            outer_left.extend(inner);
            outer_left.extend(outer_seal);
            cell = outer_left;
        }

        // 0c. Lower three-sided enclosure `凵` (`凶`/`幽`/`画`): inner core before cradle.
        // Runs before Left-Right splitting so a right vertical wall touching `└` at its
        // corner (`凶`) is never cleaved off as a separate right radical.
        if cw >= 2.0 && ch >= 2.0 {
            let mut outer_u_fold = Vec::new();
            let mut outer_u_right = Vec::new();
            let mut inner_u = Vec::new();
            let mut has_u_full = false;
            let mut has_u_fold = false;
            let mut has_u_right = false;
            for b in cell {
                let is_u_full = b.left <= c_left + 0.22 * cw
                    && b.right >= c_right - 0.22 * cw
                    && b.bottom >= c_top + 0.78 * ch
                    && b.h() >= 0.35 * ch
                    && b.indices.iter().flat_map(|&i| &strokes[i].pts).any(|p| {
                        height_mm - p[1] >= c_top + 0.65 * ch && p[0] <= c_left + 0.36 * cw
                    })
                    && {
                        let mut saw_left = false;
                        let mut saw_right = false;
                        let clean = b
                            .indices
                            .iter()
                            .flat_map(|&i| &strokes[i].pts)
                            .filter(|p| height_mm - p[1] < c_top + 0.65 * ch)
                            .all(|p| {
                                if p[0] <= c_left + 0.34 * cw {
                                    saw_left = true;
                                    true
                                } else if p[0] >= c_right - 0.34 * cw {
                                    saw_right = true;
                                    true
                                } else {
                                    false
                                }
                            });
                        saw_left && saw_right && clean
                    };
                let is_u_fold = b.left <= c_left + 0.22 * cw
                    && b.bottom >= c_top + 0.78 * ch
                    && b.w() >= 0.65 * cw
                    && b.right >= c_right - 0.24 * cw
                    && b.h() >= 0.35 * ch
                    && b.indices
                        .iter()
                        .flat_map(|&i| &strokes[i].pts)
                        .filter(|p| height_mm - p[1] < c_top + 0.55 * ch)
                        .all(|p| p[0] <= c_left + 0.34 * cw);
                let is_u_right = b.left >= c_right - 0.28 * cw
                    && b.bottom >= c_top + 0.75 * ch
                    && b.h() >= 0.35 * ch
                    && b.w() <= 0.28 * cw;
                if is_u_full {
                    has_u_full = true;
                    outer_u_fold.push(b);
                } else if is_u_fold {
                    has_u_fold = true;
                    outer_u_fold.push(b);
                } else if is_u_right {
                    has_u_right = true;
                    outer_u_right.push(b);
                } else if is_lower_foot(&b) {
                    if b.right <= c_left + 0.20 * cw {
                        outer_u_fold.push(b);
                    } else {
                        outer_u_right.push(b);
                    }
                } else {
                    inner_u.push(b);
                }
            }
            if (has_u_full || (has_u_fold && has_u_right))
                && !inner_u.is_empty()
                && inner_u.iter().all(|b| {
                    b.bottom <= c_top + 0.24 * ch
                        || (b.left >= c_left + 0.02 * cw
                            && b.right <= c_right - 0.06 * cw
                            && b.bottom <= c_bottom - 0.04 * ch)
                })
            {
                mark_canonical(
                    &[&inner_u, &outer_u_fold, &outer_u_right],
                    strokes,
                    cell_canonical,
                );
                emit_cell_recursive(
                    inner_u,
                    strokes,
                    height_mm,
                    cursor,
                    order,
                    depth + 1,
                    cell_canonical,
                );
                emit_cell_flat(outer_u_fold, strokes, cursor, order);
                emit_cell_flat(outer_u_right, strokes, cursor, order);
                return;
            }
            outer_u_fold.extend(outer_u_right);
            outer_u_fold.extend(inner_u);
            cell = outer_u_fold;
        }

        let b_start = |b: &BatchBox| -> [f64; 2] {
            let p = strokes[b.indices[0]].pts[0];
            [p[0], height_mm - p[1]]
        };
        let b_end = |b: &BatchBox| -> [f64; 2] {
            let p = *strokes[*b.indices.last().unwrap()].pts.last().unwrap();
            [p[0], height_mm - p[1]]
        };
        let is_sloped_sweep_batch = |sb: &BatchBox| -> bool {
            let first_idx = sb
                .indices
                .iter()
                .copied()
                .find(|&idx| strokes[idx].kind != Kind::Extra)
                .unwrap_or(sb.indices[0]);
            let last_idx = sb
                .indices
                .iter()
                .copied()
                .rfind(|&idx| strokes[idx].kind != Kind::Extra)
                .unwrap_or(*sb.indices.last().unwrap());
            let p0 = strokes[first_idx].pts[0];
            let p1 = *strokes[last_idx].pts.last().unwrap();
            let (p0_yd, p1_yd) = (height_mm - p0[1], height_mm - p1[1]);
            let is_ur_fold = sb.h() >= 0.24 * ch
                && sb
                    .indices
                    .iter()
                    .flat_map(|&idx| &strokes[idx].pts)
                    .any(|p| {
                        p[0] >= sb.right - 0.16 * sb.w()
                            && height_mm - p[1] <= sb.top + 0.28 * sb.h()
                    });
            !is_ur_fold
                && sb.left <= c_left + 0.28 * cw
                && sb.w() >= 0.70 * cw
                && sb.top >= c_top + 0.64 * ch
                && sb.bottom >= c_top + 0.78 * ch
                && sb.h() >= 0.10 * ch
                && p1[0] > p0[0] + 0.40 * cw
                && p1_yd >= p0_yd + 0.06 * ch
        };
        let has_cell_sloped_sweep =
            cw >= 2.0 && ch >= 2.0 && cell.iter().any(is_sloped_sweep_batch);

        // 0d. Upper three-sided enclosures `冂` & `门` (`同`/`周`/`冈`/`网`/`用`/`内`/`肉`/`向`,
        // `问`/`间`/`闻`/`阅`/`闭`/`闲`): outer frame before inner core, ahead of Left-Right split.
        if cw >= 2.0 && ch >= 2.0 && !has_cell_sloped_sweep {
            let mut men_dot = Vec::new();
            let mut top_pie = Vec::new();
            let mut ul_foot = Vec::new();
            let mut outer_left = Vec::new();
            let mut fused_arch = Vec::new();
            let mut top_left_bar = Vec::new();
            let mut outer_tr = Vec::new();
            let mut br_hook = Vec::new();
            let mut inner = Vec::new();
            for b in cell {
                let p0 = b_start(&b);
                let p1 = b_end(&b);
                let is_fused_arch = b.indices.len() >= 2
                    && b.left <= c_left + 0.12 * cw
                    && b.right >= c_right - 0.08 * cw
                    && b.top <= c_top + 0.28 * ch
                    && b.bottom >= c_top + 0.78 * ch
                    && b.h() >= 0.62 * ch
                    && b.indices.iter().any(|&idx| {
                        let (sl, st, sr, sb) = stroke_box_down(&strokes[idx], height_mm);
                        sl <= c_left + 0.12 * cw && sr <= c_left + 0.38 * cw && sb - st >= 0.50 * ch
                    })
                    && b.indices.iter().any(|&idx| {
                        let (_sl, st, sr, sb) = stroke_box_down(&strokes[idx], height_mm);
                        sr >= c_right - 0.08 * cw && sb - st >= 0.55 * ch
                    })
                    && !b.indices.iter().any(|&idx| {
                        let (sl, st, sr, sb) = stroke_box_down(&strokes[idx], height_mm);
                        sr - sl >= 0.55 * cw && sb - st <= 0.25 * ch && st >= c_top + 0.72 * ch
                    });
                let is_men_dot = b.left <= c_left + 0.30 * cw
                    && b.right <= c_left + 0.38 * cw
                    && b.top <= c_top + 0.08 * ch
                    && b.bottom <= c_top + 0.22 * ch
                    && b.w() <= 0.26 * cw
                    && b.h() <= 0.22 * ch
                    && (b.w() >= 0.08 * cw || b.h() >= 0.08 * ch)
                    && p1[1] >= p0[1];
                let is_top_pie = b.top <= c_top + 0.06 * ch
                    && b.bottom <= c_top + 0.33 * ch
                    && b.left >= c_left + 0.04 * cw
                    && b.right <= c_left + 0.58 * cw
                    && p0[0] > p1[0] + 0.08 * cw
                    && p1[1] > p0[1] + 0.10 * ch;
                let is_outer_left = b.left <= c_left + 0.12 * cw
                    && b.right <= c_left + 0.28 * cw
                    && b.top <= c_top + 0.36 * ch
                    && b.bottom >= c_top + 0.70 * ch
                    && b.h() >= 0.50 * ch
                    && p1[1] >= p0[1] + 0.35 * ch;
                let visits_ur = b.indices.iter().flat_map(|&i| &strokes[i].pts).any(|p| {
                    p[0] >= c_right - 0.16 * cw && height_mm - p[1] <= b.top + 0.28 * b.h()
                });
                let returns_bottom_left =
                    b.indices.iter().flat_map(|&i| &strokes[i].pts).any(|p| {
                        height_mm - p[1] >= c_bottom - 0.18 * ch && p[0] <= c_left + 0.35 * cw
                    });
                let is_outer_tr = b.left <= c_left + 0.58 * cw
                    && b.right >= c_right - 0.08 * cw
                    && b.w() >= 0.40 * cw
                    && b.top <= c_top + 0.28 * ch
                    && b.bottom >= c_top + 0.78 * ch
                    && b.h() >= 0.62 * ch
                    && visits_ur
                    && !returns_bottom_left;
                let is_top_left_bar = b.left <= c_left + 0.16 * cw
                    && b.right <= c_left + 0.56 * cw
                    && b.w() >= 0.25 * cw
                    && b.h() <= 0.12 * ch
                    && b.top <= c_top + 0.28 * ch
                    && b.bottom <= c_top + 0.32 * ch;
                let is_ul_foot = (is_upper_foot(&b)
                    || (b.w() <= 0.14 * cw && b.h() <= 0.10 * ch && b.bottom <= c_top + 0.32 * ch))
                    && b.right <= c_left + 0.30 * cw;
                let is_br_hook = b.left >= c_right - 0.30 * cw
                    && b.top >= c_bottom - 0.18 * ch
                    && b.h() <= 0.16 * ch
                    && b.w() <= 0.28 * cw;
                if is_fused_arch {
                    fused_arch.push(b);
                } else if is_men_dot {
                    men_dot.push(b);
                } else if is_ul_foot {
                    ul_foot.push(b);
                } else if is_top_pie {
                    top_pie.push(b);
                } else if is_outer_left {
                    outer_left.push(b);
                } else if is_outer_tr {
                    outer_tr.push(b);
                } else if is_top_left_bar {
                    top_left_bar.push(b);
                } else if is_br_hook {
                    br_hook.push(b);
                } else {
                    inner.push(b);
                }
            }
            let arch_top = fused_arch
                .iter()
                .chain(outer_left.iter())
                .chain(outer_tr.iter())
                .map(|b| b.top)
                .fold(f64::INFINITY, f64::min);
            if arch_top < c_top + 0.16 * ch {
                inner.append(&mut top_pie);
            }
            let mut kept_tl_bar = Vec::new();
            for b in top_left_bar.drain(..) {
                if outer_tr.len() == 1
                    && (b.top - outer_tr[0].top).abs() <= 0.10 * ch
                    && outer_tr[0].left >= b.right - 0.08 * cw
                {
                    kept_tl_bar.push(b);
                } else {
                    inner.push(b);
                }
            }
            top_left_bar = kept_tl_bar;
            let eff_tr_left = top_left_bar
                .iter()
                .map(|b| b.left)
                .chain(outer_tr.iter().map(|b| b.left))
                .fold(f64::INFINITY, f64::min);
            let inner_min_left = inner.iter().map(|b| b.left).fold(f64::INFINITY, f64::min);
            let inner_ok = !inner.is_empty()
                && !inner.iter().any(|b| {
                    b.w() >= 0.55 * cw && b.h() <= 0.25 * ch && b.top >= c_top + 0.72 * ch
                })
                && !inner
                    .iter()
                    .any(|b| b.right <= c_left + 0.22 * cw && b.h() >= 0.25 * ch)
                && inner.iter().all(|b| {
                    b.left >= c_left + 0.03 * cw
                        && b.right <= c_right - 0.02 * cw
                        && b.w() <= 0.90 * cw
                        && b.h() <= 0.94 * ch
                });
            let is_fused_frame = fused_arch.len() == 1
                && outer_left.is_empty()
                && outer_tr.is_empty()
                && men_dot.is_empty();
            let is_jiong_frame = fused_arch.is_empty()
                && outer_left.len() == 1
                && outer_tr.len() == 1
                && men_dot.is_empty()
                && eff_tr_left <= outer_left[0].right + 0.12 * cw;
            let is_men_frame = fused_arch.is_empty()
                && outer_left.len() == 1
                && outer_tr.len() == 1
                && outer_tr[0].left > outer_left[0].right + 0.06 * cw
                && (!men_dot.is_empty() || outer_left[0].top <= c_top + 0.06 * ch)
                && inner_min_left <= outer_tr[0].left - 0.02 * cw;
            if inner_ok && (is_fused_frame || is_jiong_frame || is_men_frame) {
                mark_canonical(
                    &[
                        &men_dot,
                        &top_pie,
                        &ul_foot,
                        &outer_left,
                        &fused_arch,
                        &top_left_bar,
                        &outer_tr,
                        &br_hook,
                        &inner,
                    ],
                    strokes,
                    cell_canonical,
                );
                let emit_ordered =
                    |items: Vec<BatchBox>, cursor: &mut Point, order: &mut Vec<usize>| {
                        for batch in items {
                            *cursor = *strokes[*batch.indices.last().unwrap()].pts.last().unwrap();
                            order.extend(batch.indices);
                        }
                    };
                emit_ordered(men_dot, cursor, order);
                emit_ordered(top_pie, cursor, order);
                emit_ordered(ul_foot, cursor, order);
                emit_ordered(outer_left, cursor, order);
                emit_ordered(fused_arch, cursor, order);
                emit_ordered(top_left_bar, cursor, order);
                emit_ordered(outer_tr, cursor, order);
                emit_ordered(br_hook, cursor, order);
                emit_cell_recursive(
                    inner,
                    strokes,
                    height_mm,
                    cursor,
                    order,
                    depth + 1,
                    cell_canonical,
                );
                return;
            }
            men_dot.extend(top_pie);
            men_dot.extend(ul_foot);
            men_dot.extend(outer_left);
            men_dot.extend(fused_arch);
            men_dot.extend(top_left_bar);
            men_dot.extend(outer_tr);
            men_dot.extend(br_hook);
            men_dot.extend(inner);
            cell = men_dot;
        }

        // 0e. Upper-left enclosures (`广`/`厂`/`疒`/`尸`/`户`): canonical outer sequence
        // (`丶 -> 一 -> 横折 -> 尸右短竖 -> 尸封横 -> 丿 -> 疒左翼`) before inner core.
        // Runs ahead of Left-Right splitting so detached `撇`/`疒` wings are never cleaved off.
        if cw >= 2.0 && ch >= 2.0 && !has_cell_sloped_sweep {
            let mut canopy_dot = Vec::new();
            let mut ul_foot = Vec::new();
            let mut l_frame = Vec::new();
            let mut top_bar_cands = Vec::new();
            let mut cap_fold = Vec::new();
            let mut cap_right_v = Vec::new();
            let mut cap_seal = Vec::new();
            let mut left_pie = Vec::new();
            let mut left_pie_tails = Vec::new();
            let mut bing_wing_cands = Vec::new();
            let mut inner_lr = Vec::new();
            for b in cell {
                let p0 = b_start(&b);
                let p1 = b_end(&b);
                let is_canopy_dot = b.top <= c_top + 0.06 * ch
                    && b.bottom <= c_top + 0.22 * ch
                    && b.w() <= 0.30 * cw
                    && b.h() <= 0.22 * ch
                    && b.left >= c_left + 0.28 * cw
                    && b.right <= c_left + 0.84 * cw
                    && p1[1] >= p0[1];
                let is_l_frame = b.left <= c_left + 0.22 * cw
                    && b.top <= c_top + 0.24 * ch
                    && b.w() >= 0.55 * cw
                    && b.h() >= 0.55 * ch
                    && b.indices.iter().flat_map(|&i| &strokes[i].pts).all(|p| {
                        let yd = height_mm - p[1];
                        (yd <= c_top + 0.40 * ch || p[0] <= c_left + 0.38 * cw)
                            && !(yd >= c_top + 0.70 * ch && p[0] >= c_left + 0.42 * cw)
                    });
                let is_cap_fold = b.left >= c_left + 0.14 * cw
                    && b.left <= c_left + 0.36 * cw
                    && b.right >= c_right - 0.22 * cw
                    && b.w() >= 0.48 * cw
                    && b.top <= c_top + 0.14 * ch
                    && b.bottom <= c_top + 0.36 * ch
                    && b.h() >= 0.14 * ch;
                let is_top_bar_cand = b.left <= c_left + 0.68 * cw
                    && b.bottom <= c_top + 0.26 * ch
                    && b.h() <= 0.16 * ch
                    && b.w() >= 0.16 * cw
                    && b.w() >= b.h() * 1.3;
                let is_cap_right_v = b.left >= c_left + 0.65 * cw
                    && b.right <= c_right - 0.10 * cw
                    && b.top >= c_top + 0.06 * ch
                    && b.bottom <= c_top + 0.32 * ch
                    && b.w() <= 0.12 * cw
                    && b.h() <= 0.22 * ch;
                let is_cap_seal = b.left >= c_left + 0.14 * cw
                    && b.left <= c_left + 0.36 * cw
                    && b.right >= c_right - 0.22 * cw
                    && b.w() >= 0.48 * cw
                    && b.top >= c_top + 0.14 * ch
                    && b.bottom <= c_top + 0.34 * ch
                    && b.h() <= 0.12 * ch;
                let is_left_pie = b.left <= c_left + 0.10 * cw
                    && b.right <= c_left + 0.36 * cw
                    && b.top <= c_top + 0.28 * ch
                    && b.bottom >= c_top + 0.62 * ch
                    && b.h() >= 0.46 * ch
                    && p1[1] >= p0[1] + 0.32 * ch
                    && p1[0] <= p0[0] + 0.04 * cw;
                let is_left_pie_tail = b.left <= c_left + 0.12 * cw
                    && b.right <= c_left + 0.28 * cw
                    && b.top >= c_top + 0.48 * ch
                    && b.bottom >= c_top + 0.88 * ch
                    && p1[1] > p0[1]
                    && p1[0] <= p0[0] + 0.02 * cw;
                let is_ul_foot = is_upper_foot(&b) && b.right <= c_left + 0.28 * cw;
                let is_bing_wing = b.right <= c_left + 0.25 * cw
                    && b.top >= c_top + 0.24 * ch
                    && b.bottom <= c_top + 0.68 * ch
                    && b.w() <= 0.25 * cw
                    && b.h() <= 0.26 * ch;
                if is_canopy_dot {
                    canopy_dot.push(b);
                } else if is_l_frame {
                    l_frame.push(b);
                } else if is_cap_fold {
                    cap_fold.push(b);
                } else if is_top_bar_cand {
                    top_bar_cands.push(b);
                } else if is_cap_right_v {
                    cap_right_v.push(b);
                } else if is_cap_seal {
                    cap_seal.push(b);
                } else if is_left_pie {
                    left_pie.push(b);
                } else if is_left_pie_tail {
                    left_pie_tails.push(b);
                } else if is_ul_foot {
                    ul_foot.push(b);
                } else if is_bing_wing {
                    bing_wing_cands.push(b);
                } else {
                    inner_lr.push(b);
                }
            }
            let mut top_bar = Vec::new();
            if let Some(top_cy) = top_bar_cands.iter().map(BatchBox::cy).reduce(f64::min) {
                let mut aligned = Vec::new();
                let mut rejected = Vec::new();
                for b in top_bar_cands.drain(..) {
                    if (b.cy() - top_cy).abs() <= 0.08 * ch {
                        aligned.push(b);
                    } else {
                        rejected.push(b);
                    }
                }
                let tb_min_l = aligned.iter().map(|b| b.left).fold(f64::INFINITY, f64::min);
                let tb_max_r = aligned
                    .iter()
                    .map(|b| b.right)
                    .fold(f64::NEG_INFINITY, f64::max);
                if tb_min_l <= c_left + 0.34 * cw
                    && tb_max_r >= c_right - 0.18 * cw
                    && tb_max_r - tb_min_l >= 0.52 * cw
                {
                    top_bar = aligned;
                } else {
                    rejected.extend(aligned);
                }
                for b in rejected {
                    let is_cap_seal = b.left >= c_left + 0.14 * cw
                        && b.left <= c_left + 0.36 * cw
                        && b.right >= c_right - 0.22 * cw
                        && b.w() >= 0.48 * cw
                        && b.top >= c_top + 0.14 * ch
                        && b.bottom <= c_top + 0.34 * ch
                        && b.h() <= 0.12 * ch;
                    if is_cap_seal {
                        cap_seal.push(b);
                    } else {
                        inner_lr.push(b);
                    }
                }
            }
            if cap_fold.is_empty() && (top_bar.is_empty() || cap_right_v.is_empty()) {
                inner_lr.append(&mut cap_seal);
            }
            if top_bar.is_empty() && cap_seal.is_empty() {
                inner_lr.append(&mut cap_right_v);
            }
            if !left_pie.is_empty() {
                left_pie.append(&mut left_pie_tails);
            } else {
                inner_lr.append(&mut left_pie_tails);
            }
            let bing_wing = if !canopy_dot.is_empty() {
                bing_wing_cands
            } else {
                inner_lr.append(&mut bing_wing_cands);
                Vec::new()
            };
            let has_sep_frame =
                !left_pie.is_empty() && (!top_bar.is_empty() || !cap_fold.is_empty());
            let mut sep_ok = true;
            if has_sep_frame && l_frame.is_empty() {
                let bar_or_cap_min_left = top_bar
                    .iter()
                    .chain(cap_fold.iter())
                    .map(|b| b.left)
                    .fold(f64::INFINITY, f64::min);
                let pie_max_right = left_pie
                    .iter()
                    .map(|b| b.right)
                    .fold(f64::NEG_INFINITY, f64::max);
                let top_pie = left_pie
                    .iter()
                    .min_by(|a, b| a.top.total_cmp(&b.top))
                    .unwrap();
                let bot_pie = left_pie
                    .iter()
                    .max_by(|a, b| a.bottom.total_cmp(&b.bottom))
                    .unwrap();
                let corner_ok = bar_or_cap_min_left <= pie_max_right + 0.08 * cw;
                let sweep_ok = !canopy_dot.is_empty()
                    || !cap_fold.is_empty()
                    || (b_start(top_pie)[0] - b_end(bot_pie)[0] >= 0.05 * cw);
                sep_ok = corner_ok && sweep_ok;
            }
            let is_fang_like = if canopy_dot.is_empty() && cap_fold.is_empty() {
                let left_bottom_x = left_pie
                    .iter()
                    .max_by(|a, b| a.bottom.total_cmp(&b.bottom))
                    .or_else(|| l_frame.iter().max_by(|a, b| a.bottom.total_cmp(&b.bottom)))
                    .map_or(c_left, |b| b_end(b)[0]);
                inner_lr.iter().any(|b| {
                    b.w() >= 0.55 * cw
                        && b.top >= c_top + 0.74 * ch
                        && b.h() <= 0.28 * ch
                        && b.left <= left_bottom_x + 0.12 * cw
                })
            } else {
                false
            };
            let inner_ok = !inner_lr.is_empty()
                && inner_lr.iter().all(|b| {
                    b.left >= c_left + 0.11 * cw
                        && (b.top >= c_top + 0.11 * ch
                            || (b.left >= c_left + 0.30 * cw && b.top >= c_top + 0.03 * ch))
                });
            if (!l_frame.is_empty() || (has_sep_frame && sep_ok)) && !is_fang_like && inner_ok {
                canopy_dot.sort_by(|a, b| a.top.total_cmp(&b.top));
                top_bar.sort_by(|a, b| a.left.total_cmp(&b.left));
                left_pie.sort_by(|a, b| a.top.total_cmp(&b.top));
                let primary_start = |b: &BatchBox| -> [f64; 2] {
                    let idx = b
                        .indices
                        .iter()
                        .copied()
                        .find(|&i| strokes[i].kind != Kind::Extra)
                        .unwrap_or(b.indices[0]);
                    let p = strokes[idx].pts[0];
                    [p[0], height_mm - p[1]]
                };
                let primary_end = |b: &BatchBox| -> [f64; 2] {
                    let idx = b
                        .indices
                        .iter()
                        .copied()
                        .rfind(|&i| strokes[i].kind != Kind::Extra)
                        .unwrap_or(*b.indices.last().unwrap());
                    let p = *strokes[idx].pts.last().unwrap();
                    [p[0], height_mm - p[1]]
                };
                let mut bing_wing = bing_wing;
                bing_wing.sort_by(|a, b| {
                    let a_ti = primary_end(a)[1] < primary_start(a)[1];
                    let b_ti = primary_end(b)[1] < primary_start(b)[1];
                    a_ti.cmp(&b_ti).then_with(|| a.top.total_cmp(&b.top))
                });
                for b in &mut cap_fold {
                    let primary_count = b
                        .indices
                        .iter()
                        .filter(|&&i| strokes[i].kind != Kind::Extra)
                        .count();
                    if primary_count >= 2 {
                        let mut runs: Vec<Vec<usize>> = Vec::new();
                        for &i in &b.indices {
                            if strokes[i].kind == Kind::Extra {
                                if let Some(last) = runs.last_mut() {
                                    last.push(i);
                                } else {
                                    runs.push(vec![i]);
                                }
                            } else {
                                runs.push(vec![i]);
                            }
                        }
                        runs.sort_by(|ra, rc| {
                            let pa = ra
                                .iter()
                                .copied()
                                .find(|&i| strokes[i].kind != Kind::Extra)
                                .unwrap_or(ra[0]);
                            let pc = rc
                                .iter()
                                .copied()
                                .find(|&i| strokes[i].kind != Kind::Extra)
                                .unwrap_or(rc[0]);
                            let (_, at, _, _) = stroke_box_down(&strokes[pa], height_mm);
                            let (_, ct, _, _) = stroke_box_down(&strokes[pc], height_mm);
                            at.total_cmp(&ct)
                        });
                        b.indices = runs.into_iter().flatten().collect();
                    }
                }
                mark_canonical(
                    &[
                        &canopy_dot,
                        &ul_foot,
                        &l_frame,
                        &top_bar,
                        &cap_fold,
                        &cap_right_v,
                        &cap_seal,
                        &left_pie,
                        &bing_wing,
                        &inner_lr,
                    ],
                    strokes,
                    cell_canonical,
                );
                let emit_ordered =
                    |items: Vec<BatchBox>, cursor: &mut Point, order: &mut Vec<usize>| {
                        for batch in items {
                            *cursor = *strokes[*batch.indices.last().unwrap()].pts.last().unwrap();
                            order.extend(batch.indices);
                        }
                    };
                emit_ordered(canopy_dot, cursor, order);
                emit_ordered(ul_foot, cursor, order);
                emit_ordered(l_frame, cursor, order);
                emit_ordered(top_bar, cursor, order);
                emit_ordered(cap_fold, cursor, order);
                emit_ordered(cap_right_v, cursor, order);
                emit_ordered(cap_seal, cursor, order);
                emit_ordered(left_pie, cursor, order);
                emit_ordered(bing_wing, cursor, order);
                emit_cell_recursive(
                    inner_lr,
                    strokes,
                    height_mm,
                    cursor,
                    order,
                    depth + 1,
                    cell_canonical,
                );
                return;
            }
            canopy_dot.extend(ul_foot);
            canopy_dot.extend(l_frame);
            canopy_dot.extend(top_bar);
            canopy_dot.extend(cap_fold);
            canopy_dot.extend(cap_right_v);
            canopy_dot.extend(cap_seal);
            canopy_dot.extend(left_pie);
            canopy_dot.extend(bing_wing);
            canopy_dot.extend(inner_lr);
            cell = canopy_dot;
        }

        // 0f. Bilateral crown radicals (`艹` & `⺮`): emit the full crown before the lower
        // component so Left-Right `Rule 1` never cleaves `箱`/`篮`/`筷`/`答`/`笑`/`药` vertically.
        if cw >= 2.0 && ch >= 2.0 && !has_cell_sloped_sweep {
            // 0f-cao: `艹` (`一 -> 左丨 -> 右丿 -> 下部`).
            let mut cao_bar_cands = Vec::new();
            let mut cao_rest = Vec::new();
            for b in cell {
                let is_bar = b.top <= c_top + 0.24 * ch
                    && b.bottom <= c_top + 0.28 * ch
                    && b.h() <= 0.14 * ch
                    && b.w() >= 0.22 * cw
                    && b.w() >= b.h() * 1.6;
                if is_bar {
                    cao_bar_cands.push(b);
                } else {
                    cao_rest.push(b);
                }
            }
            let mut cao_bars = Vec::new();
            if let Some(bar_cy) = cao_bar_cands.iter().map(BatchBox::cy).reduce(f64::min) {
                for b in cao_bar_cands.drain(..) {
                    if (b.cy() - bar_cy).abs() <= 0.07 * ch {
                        cao_bars.push(b);
                    } else {
                        cao_rest.push(b);
                    }
                }
                let bar_min_l = cao_bars
                    .iter()
                    .map(|b| b.left)
                    .fold(f64::INFINITY, f64::min);
                let bar_max_r = cao_bars
                    .iter()
                    .map(|b| b.right)
                    .fold(f64::NEG_INFINITY, f64::max);
                let bar_span_ok = bar_min_l <= c_left + 0.16 * cw
                    && bar_max_r >= c_right - 0.16 * cw
                    && bar_max_r - bar_min_l >= 0.72 * cw;
                if bar_span_ok {
                    let mut cao_ticks = Vec::new();
                    let mut cao_feet = Vec::new();
                    let mut below = Vec::new();
                    for b in cao_rest {
                        let is_tick = b.top <= bar_cy + 0.02 * ch
                            && b.bottom >= bar_cy - 0.02 * ch
                            && b.bottom <= c_top + 0.36 * ch
                            && b.w() <= 0.22 * cw
                            && b.h() >= 0.10 * ch
                            && b.left >= c_left + 0.14 * cw
                            && b.right <= c_right - 0.14 * cw;
                        let is_foot = is_upper_foot(&b) && b.bottom <= c_top + 0.32 * ch;
                        if is_tick {
                            cao_ticks.push(b);
                        } else if is_foot {
                            cao_feet.push(b);
                        } else {
                            below.push(b);
                        }
                    }
                    let has_piercing_stem = below.iter().any(|b| {
                        b.top <= bar_cy - 0.03 * ch
                            && b.bottom >= c_top + 0.72 * ch
                            && b.left >= c_left + 0.22 * cw
                            && b.right <= c_right - 0.22 * cw
                    });
                    let below_max_bottom = below
                        .iter()
                        .map(|b| b.bottom)
                        .fold(f64::NEG_INFINITY, f64::max);
                    let mid_x = c_left + 0.48 * cw;
                    let has_l_tick = cao_ticks.iter().any(|t| t.cx() < mid_x);
                    let has_r_tick = cao_ticks.iter().any(|t| t.cx() >= mid_x);
                    let has_opp_upper_cross = (has_l_tick
                        && below.iter().any(|b| {
                            b.cx() >= mid_x && b.top <= bar_cy && b.bottom <= c_top + 0.68 * ch
                        }))
                        || (has_r_tick
                            && below.iter().any(|b| {
                                b.cx() < mid_x && b.top <= bar_cy && b.bottom <= c_top + 0.68 * ch
                            }));
                    if !has_piercing_stem
                        && !below.is_empty()
                        && below_max_bottom >= c_top + 0.75 * ch
                        && ((has_l_tick && has_r_tick)
                            || (!cao_ticks.is_empty() && has_opp_upper_cross))
                    {
                        cao_bars.sort_by(|a, b| a.left.total_cmp(&b.left));
                        cao_ticks.sort_by(|a, b| a.cx().total_cmp(&b.cx()));
                        cao_feet.sort_by(|a, b| a.left.total_cmp(&b.left));
                        mark_canonical(
                            &[&cao_bars, &cao_ticks, &cao_feet, &below],
                            strokes,
                            cell_canonical,
                        );
                        let emit_ordered =
                            |items: Vec<BatchBox>, cursor: &mut Point, order: &mut Vec<usize>| {
                                for batch in items {
                                    *cursor = *strokes[*batch.indices.last().unwrap()]
                                        .pts
                                        .last()
                                        .unwrap();
                                    order.extend(batch.indices);
                                }
                            };
                        emit_ordered(cao_bars, cursor, order);
                        emit_ordered(cao_ticks, cursor, order);
                        emit_ordered(cao_feet, cursor, order);
                        emit_cell_recursive(
                            below,
                            strokes,
                            height_mm,
                            cursor,
                            order,
                            depth + 1,
                            cell_canonical,
                        );
                        return;
                    }
                    cao_bars.extend(cao_ticks);
                    cao_bars.extend(cao_feet);
                    cao_bars.extend(below);
                    cell = cao_bars;
                } else {
                    cao_bars.extend(cao_rest);
                    cell = cao_bars;
                }
            } else {
                cell = cao_rest;
            }

            // 0f-zhu: `⺮` (`左⺮ -> 右⺮ -> 下部`).
            let mut crown = Vec::new();
            let mut below = Vec::new();
            for b in cell {
                if b.bottom <= c_top + 0.44 * ch && b.top <= c_top + 0.34 * ch {
                    crown.push(b);
                } else {
                    below.push(b);
                }
            }
            let below_ok = !below.is_empty()
                && below.iter().all(|b| b.top >= c_top + 0.20 * ch)
                && below.iter().any(|b| b.top >= c_top + 0.30 * ch)
                && below
                    .iter()
                    .map(|b| b.bottom)
                    .fold(f64::NEG_INFINITY, f64::max)
                    >= c_top + 0.85 * ch;
            if !crown.is_empty() && below_ok {
                let mid_x = c_left + 0.48 * cw;
                let mut crown_left = Vec::new();
                let mut crown_right = Vec::new();
                for b in crown {
                    if b.cx() < mid_x {
                        crown_left.push(b);
                    } else {
                        crown_right.push(b);
                    }
                }
                let primary_count = |items: &[BatchBox]| -> usize {
                    items
                        .iter()
                        .flat_map(|b| &b.indices)
                        .filter(|&&i| strokes[i].kind != Kind::Extra)
                        .count()
                };
                let is_fused_half = |items: &[BatchBox]| -> bool {
                    items.len() == 1
                        && items[0].w() >= 0.22 * cw
                        && items[0].h() >= 0.16 * ch
                        && items[0]
                            .indices
                            .iter()
                            .filter(|&&i| strokes[i].kind != Kind::Extra)
                            .count()
                            >= 2
                };
                let l_cnt = primary_count(&crown_left);
                let r_cnt = primary_count(&crown_right);
                let counts_ok = l_cnt + r_cnt >= 4
                    && (((is_fused_half(&crown_left) || l_cnt >= 2) && r_cnt >= 2)
                        || (is_fused_half(&crown_right) && l_cnt >= 2));
                let span_stats = |items: &[BatchBox]| -> (f64, f64, f64) {
                    let min_l = items.iter().map(|b| b.left).fold(f64::INFINITY, f64::min);
                    let max_r = items
                        .iter()
                        .map(|b| b.right)
                        .fold(f64::NEG_INFINITY, f64::max);
                    let min_t = items.iter().map(|b| b.top).fold(f64::INFINITY, f64::min);
                    (min_l, max_r, min_t)
                };
                let (ll, lr, lt) = span_stats(&crown_left);
                let (rl, rr, rt) = span_stats(&crown_right);
                let no_wide_bar = !crown_left
                    .iter()
                    .chain(crown_right.iter())
                    .any(|b| b.w() >= 0.68 * cw);
                let no_wide_bend = !crown_left
                    .iter()
                    .chain(crown_right.iter())
                    .flat_map(|b| &b.indices)
                    .filter(|&&i| strokes[i].kind != Kind::Extra)
                    .any(|&i| {
                        let (sl, st, sr, sb) = stroke_box_down(&strokes[i], height_mm);
                        sr - sl >= 0.48 * cw && sb - st >= 0.24 * ch
                    });
                if !crown_left.is_empty()
                    && !crown_right.is_empty()
                    && counts_ok
                    && no_wide_bar
                    && no_wide_bend
                    && ll <= c_left + 0.16 * cw
                    && rr >= c_right - 0.16 * cw
                    && lt <= c_top + 0.16 * ch
                    && rt <= c_top + 0.16 * ch
                    && lr - ll >= 0.22 * cw
                    && rr - rl >= 0.22 * cw
                {
                    let sort_half = |items: &mut [BatchBox], half_min_l: f64| {
                        items.sort_by(|a, b| {
                            let role = |x: &BatchBox| -> u8 {
                                let p0_idx = x
                                    .indices
                                    .iter()
                                    .copied()
                                    .find(|&i| strokes[i].kind != Kind::Extra)
                                    .unwrap_or(x.indices[0]);
                                let p1_idx = x
                                    .indices
                                    .iter()
                                    .copied()
                                    .rfind(|&i| strokes[i].kind != Kind::Extra)
                                    .unwrap_or(*x.indices.last().unwrap());
                                let p0 = strokes[p0_idx].pts[0];
                                let p1 = *strokes[p1_idx].pts.last().unwrap();
                                let (p0_yd, p1_yd) = (height_mm - p0[1], height_mm - p1[1]);
                                if x.left <= half_min_l + 0.10 * cw
                                    && x.h() >= 0.14 * ch
                                    && p1_yd > p0_yd
                                    && p1[0] <= p0[0] + 0.04 * cw
                                {
                                    0
                                } else if x.w() >= x.h() * 1.4 {
                                    1
                                } else {
                                    2
                                }
                            };
                            role(a)
                                .cmp(&role(b))
                                .then_with(|| a.top.total_cmp(&b.top))
                                .then_with(|| a.left.total_cmp(&b.left))
                        });
                    };
                    sort_half(&mut crown_left, ll);
                    sort_half(&mut crown_right, rl);
                    mark_canonical(
                        &[&crown_left, &crown_right, &below],
                        strokes,
                        cell_canonical,
                    );
                    let emit_ordered =
                        |items: Vec<BatchBox>, cursor: &mut Point, order: &mut Vec<usize>| {
                            for batch in items {
                                *cursor =
                                    *strokes[*batch.indices.last().unwrap()].pts.last().unwrap();
                                order.extend(batch.indices);
                            }
                        };
                    emit_ordered(crown_left, cursor, order);
                    emit_ordered(crown_right, cursor, order);
                    emit_cell_recursive(
                        below,
                        strokes,
                        height_mm,
                        cursor,
                        order,
                        depth + 1,
                        cell_canonical,
                    );
                    return;
                }
                crown_left.extend(crown_right);
                crown_left.extend(below);
                cell = crown_left;
            } else {
                crown.extend(below);
                cell = crown;
            }
        }

        // Shared primary-stroke start/end helpers (screen Y-down) for Rules 0g & 2c.
        let p_start = |b: &BatchBox| -> [f64; 2] {
            let idx = b
                .indices
                .iter()
                .copied()
                .find(|&i| strokes[i].kind != Kind::Extra)
                .unwrap_or(b.indices[0]);
            let p = strokes[idx].pts[0];
            [p[0], height_mm - p[1]]
        };
        let p_end = |b: &BatchBox| -> [f64; 2] {
            let idx = b
                .indices
                .iter()
                .copied()
                .rfind(|&i| strokes[i].kind != Kind::Extra)
                .unwrap_or(*b.indices.last().unwrap());
            let p = *strokes[idx].pts.last().unwrap();
            [p[0], height_mm - p[1]]
        };

        // 0g. Upper-right `气字头` enclosure (`气`/`氧`/`氢`/`氮`/`氛`/`氯`/`氦`/`氖`/`氩`):
        // emit `丿 -> 上横 -> 内部短横架 -> 横斜钩 ⺄ -> 内芯` before Left-Right `Rule 1`
        // so corner-split `⺄` hooks are never cleaved off as an independent right column.
        if cw >= 2.0 && ch >= 2.0 && !has_cell_sloped_sweep {
            let mut qi_pie = Vec::new();
            let mut qi_pie_tips = Vec::new();
            let mut qi_hook = Vec::new();
            let mut qi_right_hook = Vec::new();
            let mut qi_bars = Vec::new();
            let mut qi_bar_ticks = Vec::new();
            let mut qi_rest = Vec::new();
            for b in cell {
                let p0 = p_start(&b);
                let p1 = p_end(&b);
                let is_pie = b.left <= c_left + 0.14 * cw
                    && b.right <= c_left + 0.40 * cw
                    && b.top <= c_top + 0.08 * ch
                    && b.bottom >= c_top + 0.15 * ch
                    && b.bottom <= c_top + 0.48 * ch
                    && b.h() >= 0.15 * ch
                    && p1[1] >= p0[1] + 0.12 * ch
                    && p1[0] <= p0[0] + 0.02 * cw;
                let is_pie_tip = b.right <= c_left + 0.20 * cw
                    && b.bottom <= c_top + 0.26 * ch
                    && b.h() <= 0.08 * ch;
                let is_wide_hook = b.left <= c_left + 0.56 * cw
                    && b.right >= c_right - 0.06 * cw
                    && b.top >= c_top + 0.18 * ch
                    && b.top <= c_top + 0.52 * ch
                    && b.bottom >= c_top + 0.85 * ch
                    && b.w() >= 0.42 * cw
                    && b.h() >= 0.48 * ch
                    && p1[0] >= c_right - 0.12 * cw
                    && p1[1] >= p0[1] + 0.22 * ch
                    && b.indices
                        .iter()
                        .filter(|&&i| strokes[i].kind != Kind::Extra)
                        .flat_map(|&i| &strokes[i].pts)
                        .any(|p| {
                            p[0] >= c_right - 0.08 * cw && height_mm - p[1] >= c_top + 0.55 * ch
                        })
                    && !b
                        .indices
                        .iter()
                        .filter(|&&i| strokes[i].kind != Kind::Extra)
                        .flat_map(|&i| &strokes[i].pts)
                        .any(|p| {
                            height_mm - p[1] >= c_top + 0.72 * ch && p[0] <= c_left + 0.35 * cw
                        });
                let is_right_hook = b.left >= c_left + 0.62 * cw
                    && b.right >= c_right - 0.20 * cw
                    && b.top >= c_top + 0.18 * ch
                    && b.top <= c_top + 0.46 * ch
                    && b.bottom >= c_top + 0.88 * ch
                    && b.h() >= 0.50 * ch
                    && p1[0] >= b.left + 0.04 * cw
                    && p1[1] >= p0[1] + 0.32 * ch;
                let is_bar = b.left >= c_left + 0.10 * cw
                    && b.left <= c_left + 0.56 * cw
                    && b.right >= c_left + 0.42 * cw
                    && b.top <= c_top + 0.31 * ch
                    && b.bottom <= c_top + 0.35 * ch
                    && b.h() <= 0.16 * ch
                    && b.w() >= 0.16 * cw
                    && b.w() >= b.h() * 1.4;
                let is_bar_tick = b.top >= c_top + 0.10 * ch
                    && b.bottom <= c_top + 0.32 * ch
                    && b.left >= c_left + 0.48 * cw
                    && b.w() <= 0.08 * cw
                    && b.h() <= 0.10 * ch;
                if is_pie {
                    qi_pie.push(b);
                } else if is_pie_tip {
                    qi_pie_tips.push(b);
                } else if is_wide_hook {
                    qi_hook.push(b);
                } else if is_right_hook {
                    qi_right_hook.push(b);
                } else if is_bar {
                    qi_bars.push(b);
                } else if is_bar_tick {
                    qi_bar_ticks.push(b);
                } else {
                    qi_rest.push(b);
                }
            }
            let mut qi_shelf = Vec::new();
            let mut qi_inner = Vec::new();
            let mut used_hook = Vec::new();
            let mut hook_ok = false;
            if qi_hook.len() == 1 {
                used_hook = std::mem::take(&mut qi_hook);
                qi_inner.append(&mut qi_right_hook);
                qi_inner.append(&mut qi_rest);
                hook_ok = true;
            } else if qi_hook.is_empty() && qi_right_hook.len() == 1 {
                let rh_left = qi_right_hook[0].left;
                let rh_top = qi_right_hook[0].top;
                for b in qi_rest.drain(..) {
                    let is_shelf = b.left <= c_left + 0.36 * cw
                        && b.right >= rh_left - 0.08 * cw
                        && b.top >= c_top + 0.26 * ch
                        && b.bottom <= c_top + 0.46 * ch
                        && b.h() <= 0.14 * ch
                        && b.w() >= 0.42 * cw;
                    if is_shelf {
                        qi_shelf.push(b);
                    } else {
                        qi_inner.push(b);
                    }
                }
                let bars_max_bot = qi_bars
                    .iter()
                    .map(|b| b.bottom)
                    .fold(f64::NEG_INFINITY, f64::max);
                if !qi_shelf.is_empty() || rh_top <= bars_max_bot + 0.06 * ch {
                    used_hook = std::mem::take(&mut qi_right_hook);
                    hook_ok = true;
                }
            } else {
                qi_inner.append(&mut qi_hook);
                qi_inner.append(&mut qi_right_hook);
                qi_inner.append(&mut qi_rest);
            }
            let hook_top = used_hook
                .iter()
                .chain(qi_shelf.iter())
                .map(|b| b.top)
                .fold(f64::INFINITY, f64::min);
            if !qi_bars.is_empty() {
                qi_bars.append(&mut qi_bar_ticks);
            } else {
                qi_inner.append(&mut qi_bar_ticks);
            }
            // Record single-pie match BEFORE appending any tiny corner stub.
            let pie_ok = qi_pie.len() == 1;
            if pie_ok {
                qi_pie.append(&mut qi_pie_tips);
            } else {
                qi_inner.append(&mut qi_pie_tips);
            }
            // Keep any bars sitting below the hook start inside `inner` instead of hoisting them.
            let mut kept_bars = Vec::with_capacity(qi_bars.len());
            for b in qi_bars.drain(..) {
                if hook_ok && b.cy() <= hook_top + 0.04 * ch {
                    kept_bars.push(b);
                } else {
                    qi_inner.push(b);
                }
            }
            qi_bars = kept_bars;
            // Compute upper-bar span/height AFTER `qi_bar_ticks` append and `kept_bars` demotion.
            let bars_max_right = qi_bars
                .iter()
                .map(|b| b.right)
                .fold(f64::NEG_INFINITY, f64::max);
            let bars_min_top = qi_bars.iter().map(|b| b.top).fold(f64::INFINITY, f64::min);
            let inner_ok = qi_inner.iter().all(|b| {
                b.top >= c_top + 0.24 * ch
                    && b.left <= c_left + 0.68 * cw
                    && !(b.right <= c_left + 0.34 * cw
                        && b.bottom >= c_top + 0.80 * ch
                        && b.h() >= 0.45 * ch)
            });
            if hook_ok
                && pie_ok
                && !qi_bars.is_empty()
                && bars_max_right >= c_left + 0.72 * cw
                && bars_min_top < hook_top - 0.05 * ch
                && inner_ok
            {
                qi_bars.sort_by(|a, b| {
                    a.top
                        .total_cmp(&b.top)
                        .then_with(|| a.left.total_cmp(&b.left))
                });
                qi_shelf.sort_by(|a, b| a.left.total_cmp(&b.left));
                mark_canonical(
                    &[&qi_pie, &qi_bars, &qi_shelf, &used_hook, &qi_inner],
                    strokes,
                    cell_canonical,
                );
                let emit_ordered =
                    |items: Vec<BatchBox>, cursor: &mut Point, order: &mut Vec<usize>| {
                        for batch in items {
                            *cursor = *strokes[*batch.indices.last().unwrap()].pts.last().unwrap();
                            order.extend(batch.indices);
                        }
                    };
                emit_ordered(qi_pie, cursor, order);
                emit_ordered(qi_bars, cursor, order);
                emit_ordered(qi_shelf, cursor, order);
                emit_ordered(used_hook, cursor, order);
                if !qi_inner.is_empty() {
                    emit_cell_recursive(
                        qi_inner,
                        strokes,
                        height_mm,
                        cursor,
                        order,
                        depth + 1,
                        cell_canonical,
                    );
                }
                return;
            }
            qi_pie.extend(qi_pie_tips);
            qi_pie.extend(qi_bars);
            qi_pie.extend(qi_bar_ticks);
            qi_pie.extend(qi_shelf);
            qi_pie.extend(used_hook);
            qi_pie.extend(qi_hook);
            qi_pie.extend(qi_right_hook);
            qi_pie.extend(qi_rest);
            qi_pie.extend(qi_inner);
            cell = qi_pie;
        }

        // 0h. Roof enclosures ahead of Left-Right `Rule 1`:
        // - 0h-1 (`雨字头` compounds `雪`/`雷`/`雾`/`需`/`霜`/`露`/`震`/`霞`; standalone `雨`
        //   already finishes its full-height left wall before inner drops):
        //   `上横 -> 左垂点 -> 横钩 -> [右短钩] -> 中竖 -> 左点 -> 右点 -> 下部内芯`.
        // - 0h-2 (`宀`/`冖`/`穴`: `宝`/`家`/`安`/`定`/`字`/`宇`/`宙`/`写`/`军`/`冠`/`空`/`究`):
        //   `[顶中点] -> 左垂点 -> 横钩 -> [右短钩] -> [穴字头撇捺] -> 下部内芯`.
        if cw >= 2.0 && ch >= 2.0 {
            let emit_ordered =
                |items: Vec<BatchBox>, cursor: &mut Point, order: &mut Vec<usize>| {
                    for batch in items {
                        *cursor = *strokes[*batch.indices.last().unwrap()].pts.last().unwrap();
                        order.extend(batch.indices);
                    }
                };
            let has_primary_pt = |b: &BatchBox, pred: &dyn Fn(&Point) -> bool| -> bool {
                let mut saw_primary = false;
                for &idx in &b.indices {
                    if strokes[idx].kind != Kind::Extra {
                        saw_primary = true;
                        if strokes[idx].pts.iter().any(pred) {
                            return true;
                        }
                    }
                }
                if saw_primary {
                    return false;
                }
                b.indices
                    .iter()
                    .flat_map(|&idx| &strokes[idx].pts)
                    .any(pred)
            };

            // 0h-1: `雨字头` compound canopy.
            let yu_top_candidates: Vec<usize> = cell
                .iter()
                .enumerate()
                .filter(|(_, b)| {
                    b.top <= c_top + 0.06 * ch
                        && b.bottom <= c_top + 0.12 * ch
                        && b.h() <= 0.10 * ch
                        && b.left >= c_left + 0.10 * cw
                        && b.left <= c_left + 0.36 * cw
                        && b.right >= c_left + 0.72 * cw
                        && b.w() >= 0.48 * cw
                        && b.w() >= 3.0 * b.h().max(0.01)
                })
                .map(|(idx, _)| idx)
                .collect();
            if yu_top_candidates.len() == 1 {
                let yt_idx = yu_top_candidates[0];
                let yt_top = cell[yt_idx].top;
                let yt_bot = cell[yt_idx].bottom;
                let no_above_top = cell.iter().all(|b| b.top >= yt_top - 0.02 * ch);
                if no_above_top {
                    let mut yu_top = Vec::new();
                    let mut yu_left_primary = Vec::new();
                    let mut yu_left_stubs = Vec::new();
                    let mut yu_bar = Vec::new();
                    let mut yu_rest = Vec::new();
                    for (idx, b) in cell.into_iter().enumerate() {
                        if idx == yt_idx {
                            yu_top.push(b);
                            continue;
                        }
                        let is_left_zone = b.left <= c_left + 0.20 * cw
                            && b.right <= c_left + 0.28 * cw
                            && b.top >= yt_top + 0.04 * ch
                            && b.top <= c_top + 0.24 * ch
                            && b.bottom <= c_top + 0.49 * ch
                            && b.w() <= 0.18 * cw;
                        let is_bar = b.top >= yt_bot + 0.03 * ch
                            && b.top <= c_top + 0.24 * ch
                            && b.bottom <= c_top + 0.49 * ch
                            && b.left <= c_left + 0.38 * cw
                            && b.right >= c_left + 0.86 * cw
                            && b.w() >= 0.52 * cw;
                        if is_left_zone && b.bottom >= b.top + 0.12 * ch {
                            yu_left_primary.push(b);
                        } else if is_left_zone && b.h() <= 0.08 * ch {
                            yu_left_stubs.push(b);
                        } else if is_bar {
                            yu_bar.push(b);
                        } else {
                            yu_rest.push(b);
                        }
                    }
                    let mut yu_hook = Vec::new();
                    let mut yu_stem = Vec::new();
                    let mut yu_left_dots = Vec::new();
                    let mut yu_right_dots = Vec::new();
                    let mut yu_lower = Vec::new();
                    let mut matched_yu = false;
                    if yu_left_primary.len() == 1 && yu_bar.len() == 1 {
                        let yb_top = yu_bar[0].top;
                        let yb_bot = yu_bar[0].bottom;
                        let yb_right = yu_bar[0].right;
                        let yl_bot = yu_left_primary[0].bottom;
                        let mut after_hook = Vec::new();
                        for b in yu_rest.drain(..) {
                            let p0 = p_start(&b);
                            let p1 = p_end(&b);
                            let hook_dir_ok = (p1[1] > p0[1] && p1[0] <= p0[0] + 0.02 * cw)
                                || (p0[1] > p1[1]
                                    && p1[0] >= p0[0] - 0.01 * cw
                                    && p1[1] <= yb_bot + 0.05 * ch);
                            let is_hook = b.left >= c_left + 0.78 * cw
                                && b.right >= yb_right - 0.08 * cw
                                && b.top >= yb_top - 0.03 * ch
                                && b.top <= yb_bot + 0.05 * ch
                                && b.bottom >= yb_bot + 0.05 * ch
                                && b.bottom <= c_top + 0.49 * ch
                                && b.w() <= 0.20 * cw
                                && b.h() >= 0.08 * ch
                                && b.h() <= 0.28 * ch
                                && hook_dir_ok;
                            if is_hook {
                                yu_hook.push(b);
                            } else {
                                after_hook.push(b);
                            }
                        }
                        let mut after_stem = Vec::new();
                        for b in after_hook {
                            let is_stem = b.cx() >= c_left + 0.38 * cw
                                && b.cx() <= c_left + 0.64 * cw
                                && b.w() <= 0.26 * cw
                                && b.h() >= 0.07 * ch
                                && b.h() >= 1.4 * b.w().max(0.01)
                                && b.top <= yb_bot + 0.03 * ch;
                            if is_stem {
                                yu_stem.push(b);
                            } else {
                                after_stem.push(b);
                            }
                        }
                        let stem_top_ok = yu_stem.iter().any(|b| b.top <= yt_bot + 0.06 * ch);
                        let stem_max_bot = yu_stem
                            .iter()
                            .map(|b| b.bottom)
                            .fold(f64::NEG_INFINITY, f64::max);
                        let stem_cx = if yu_stem.is_empty() {
                            c_left + 0.50 * cw
                        } else {
                            yu_stem.iter().map(|b| b.cx()).sum::<f64>() / yu_stem.len() as f64
                        };
                        let canopy_bot = (yl_bot.max(yb_bot) + 0.12 * ch).min(c_top + 0.50 * ch);
                        for b in after_stem {
                            let is_dot = b.top >= yb_top - 0.02 * ch
                                && b.bottom <= canopy_bot
                                && b.w() <= 0.30 * cw
                                && b.h() <= 0.18 * ch;
                            if is_dot {
                                if b.cx() < stem_cx {
                                    yu_left_dots.push(b);
                                } else {
                                    yu_right_dots.push(b);
                                }
                            } else {
                                yu_lower.push(b);
                            }
                        }
                        let lower_max_bot = yu_lower
                            .iter()
                            .map(|b| b.bottom)
                            .fold(f64::NEG_INFINITY, f64::max);
                        let lower_min_top =
                            yu_lower.iter().map(|b| b.top).fold(f64::INFINITY, f64::min);
                        matched_yu = yu_hook.len() <= 1
                            && (1..=2).contains(&yu_stem.len())
                            && stem_top_ok
                            && stem_max_bot >= yb_bot
                            && yu_left_dots.len() + yu_right_dots.len() >= 2
                            && !yu_lower.is_empty()
                            && lower_max_bot >= c_top + 0.70 * ch
                            && lower_min_top >= yt_bot + 0.02 * ch;
                    }
                    if matched_yu {
                        yu_left_primary.append(&mut yu_left_stubs);
                        yu_stem.sort_by(|a, b| a.top.total_cmp(&b.top));
                        let cmp_drop = |a: &BatchBox, b: &BatchBox| {
                            a.top
                                .total_cmp(&b.top)
                                .then_with(|| a.left.total_cmp(&b.left))
                        };
                        yu_left_dots.sort_by(cmp_drop);
                        yu_right_dots.sort_by(cmp_drop);
                        mark_canonical(
                            &[
                                &yu_top,
                                &yu_left_primary,
                                &yu_bar,
                                &yu_hook,
                                &yu_stem,
                                &yu_left_dots,
                                &yu_right_dots,
                                &yu_lower,
                            ],
                            strokes,
                            cell_canonical,
                        );
                        emit_ordered(yu_top, cursor, order);
                        emit_ordered(yu_left_primary, cursor, order);
                        emit_ordered(yu_bar, cursor, order);
                        emit_ordered(yu_hook, cursor, order);
                        emit_ordered(yu_stem, cursor, order);
                        emit_ordered(yu_left_dots, cursor, order);
                        emit_ordered(yu_right_dots, cursor, order);
                        emit_cell_recursive(
                            yu_lower,
                            strokes,
                            height_mm,
                            cursor,
                            order,
                            depth + 1,
                            cell_canonical,
                        );
                        return;
                    }
                    let mut restored = yu_top;
                    restored.extend(yu_left_primary);
                    restored.extend(yu_left_stubs);
                    restored.extend(yu_bar);
                    restored.extend(yu_hook);
                    restored.extend(yu_stem);
                    restored.extend(yu_left_dots);
                    restored.extend(yu_right_dots);
                    restored.extend(yu_rest);
                    restored.extend(yu_lower);
                    cell = restored;
                }
            }

            // 0h-2: `宀`/`冖`/`穴` roof canopy.
            let mut roof_dot = Vec::new();
            let mut roof_non_dot = Vec::new();
            for b in cell {
                let p0 = p_start(&b);
                let p1 = p_end(&b);
                let is_crown = b.top <= c_top + 0.05 * ch
                    && b.bottom <= c_top + 0.22 * ch
                    && b.w() <= 0.20 * cw
                    && b.h() <= 0.22 * ch
                    && b.cx() >= c_left + 0.36 * cw
                    && b.cx() <= c_left + 0.64 * cw
                    && p1[1] >= p0[1] + 0.05 * ch;
                if is_crown {
                    roof_dot.push(b);
                } else {
                    roof_non_dot.push(b);
                }
            }
            let has_crown = roof_dot.len() == 1;
            let crown_top = roof_dot.first().map(|b| b.top);
            let mut roof_left = Vec::new();
            let mut roof_left_stubs = Vec::new();
            let mut roof_after_left = Vec::new();
            if roof_dot.len() <= 1 {
                for b in roof_non_dot.drain(..) {
                    let p0 = p_start(&b);
                    let p1 = p_end(&b);
                    let in_left_x = b.left <= c_left + 0.19 * cw
                        && b.right <= c_left + 0.28 * cw
                        && b.w() <= 0.20 * cw;
                    let in_left_y = if has_crown {
                        b.top >= c_top + 0.05 * ch
                            && b.top <= c_top + 0.25 * ch
                            && b.bottom <= c_top + 0.50 * ch
                    } else {
                        b.top <= c_top + 0.22 * ch && b.bottom <= c_top + 0.35 * ch
                    };
                    let is_drop = in_left_x
                        && in_left_y
                        && b.h() >= 0.06 * ch
                        && b.h() <= 0.32 * ch
                        && p1[1] >= p0[1] + 0.04 * ch
                        && p1[0] <= p0[0] + 0.02 * cw;
                    let is_stub = in_left_x && in_left_y && b.h() <= 0.07 * ch;
                    if is_drop {
                        roof_left.push(b);
                    } else if is_stub {
                        roof_left_stubs.push(b);
                    } else {
                        roof_after_left.push(b);
                    }
                }
            } else {
                roof_after_left = std::mem::take(&mut roof_non_dot);
            }
            let mut roof_bar = Vec::new();
            let mut roof_after_bar = Vec::new();
            if roof_dot.len() <= 1 && roof_left.len() == 1 {
                let rl_left = roof_left[0].left;
                for b in roof_after_left.drain(..) {
                    let p0 = p_start(&b);
                    let above_ok = crown_top.is_none_or(|ct| b.top >= ct + 0.04 * ch);
                    let bar_start_ok = {
                        let mut saw_primary = false;
                        let mut ok = false;
                        for &idx in &b.indices {
                            if strokes[idx].kind != Kind::Extra {
                                saw_primary = true;
                                if strokes[idx].pts[0][0] <= c_left + 0.34 * cw {
                                    ok = true;
                                    break;
                                }
                            }
                        }
                        if saw_primary {
                            ok
                        } else {
                            p0[0] <= c_left + 0.34 * cw
                        }
                    };
                    let is_bar = b.left >= rl_left + 0.03 * cw
                        && b.left <= c_left + 0.30 * cw
                        && b.right >= c_left + 0.78 * cw
                        && b.w() >= 0.58 * cw
                        && b.top <= c_top + 0.23 * ch
                        && above_ok
                        && b.bottom <= c_top + 0.49 * ch
                        && bar_start_ok;
                    if is_bar {
                        roof_bar.push(b);
                    } else {
                        roof_after_bar.push(b);
                    }
                }
            } else {
                roof_after_bar = std::mem::take(&mut roof_after_left);
            }
            let mut roof_hook = Vec::new();
            let mut xue_pie = Vec::new();
            let mut xue_na = Vec::new();
            let mut roof_inner = Vec::new();
            let mut matched_roof = false;
            if roof_dot.len() <= 1 && roof_left.len() == 1 && roof_bar.len() == 1 {
                let rb_top = roof_bar[0].top;
                let rb_bot = roof_bar[0].bottom;
                let rb_right = roof_bar[0].right;
                let mut rest = Vec::new();
                for b in roof_after_bar.drain(..) {
                    let p0 = p_start(&b);
                    let p1 = p_end(&b);
                    let hook_dir_ok = (p1[1] > p0[1] && p1[0] <= p0[0] + 0.01 * cw)
                        || (p0[1] > p1[1]
                            && p1[0] >= p0[0] - 0.01 * cw
                            && p1[1] <= rb_bot + 0.06 * ch);
                    let is_hook = b.left >= c_left + 0.68 * cw
                        && b.right >= rb_right - 0.07 * cw
                        && b.top >= rb_top - 0.02 * ch
                        && b.top <= rb_bot + 0.06 * ch
                        && b.bottom >= rb_bot + 0.07 * ch
                        && b.bottom <= c_top + 0.49 * ch
                        && b.w() <= 0.22 * cw
                        && b.h() >= 0.08 * ch
                        && b.h() <= 0.28 * ch
                        && hook_dir_ok;
                    if is_hook {
                        roof_hook.push(b);
                    } else {
                        rest.push(b);
                    }
                }
                let rb_p0 = p_start(&roof_bar[0]);
                let rb_p1 = p_end(&roof_bar[0]);
                let hook_witness = !roof_hook.is_empty()
                    || (roof_bar[0].h() >= 0.12 * ch
                        && (rb_p1[1] >= rb_p0[1] + 0.08 * ch
                            || has_primary_pt(&roof_bar[0], &|p| {
                                p[0] >= c_left + 0.74 * cw
                                    && (height_mm - p[1]) >= rb_p0[1] + 0.08 * ch
                            })));
                if roof_hook.len() <= 1 && hook_witness {
                    if has_crown {
                        for b in rest {
                            let p0 = p_start(&b);
                            let p1 = p_end(&b);
                            let is_xp = b.left <= c_left + 0.22 * cw
                                && b.right <= c_left + 0.46 * cw
                                && b.top >= rb_top + 0.02 * ch
                                && b.top <= c_top + 0.46 * ch
                                && b.bottom <= c_top + 0.66 * ch
                                && p1[0] <= p0[0] - 0.10 * cw
                                && p1[1] >= p0[1] + 0.12 * ch;
                            let is_xn = b.left >= c_left + 0.56 * cw
                                && b.top >= rb_top + 0.02 * ch
                                && b.top <= c_top + 0.44 * ch
                                && b.bottom <= c_top + 0.56 * ch
                                && b.h() <= 0.24 * ch
                                && p1[0] >= p0[0] + 0.10 * cw
                                && p1[1] >= p0[1] + 0.07 * ch;
                            if is_xp {
                                xue_pie.push(b);
                            } else if is_xn {
                                xue_na.push(b);
                            } else {
                                roof_inner.push(b);
                            }
                        }
                        let inner_bot_xue = roof_inner
                            .iter()
                            .map(|b| b.bottom)
                            .fold(f64::NEG_INFINITY, f64::max);
                        if !(xue_pie.len() == 1
                            && xue_na.len() == 1
                            && !roof_inner.is_empty()
                            && inner_bot_xue >= c_top + 0.75 * ch)
                        {
                            roof_inner.append(&mut xue_pie);
                            roof_inner.append(&mut xue_na);
                        }
                    } else {
                        roof_inner = rest;
                    }
                    let inner_max_bot = roof_inner
                        .iter()
                        .map(|b| b.bottom)
                        .fold(f64::NEG_INFINITY, f64::max);
                    let inner_min_top = roof_inner
                        .iter()
                        .map(|b| b.top)
                        .fold(f64::INFINITY, f64::min);
                    matched_roof = !roof_inner.is_empty()
                        && inner_max_bot >= c_top + 0.72 * ch
                        && inner_min_top >= rb_top - 0.03 * ch;
                } else {
                    roof_inner = rest;
                }
            }
            if matched_roof {
                roof_left.append(&mut roof_left_stubs);
                mark_canonical(
                    &[
                        &roof_dot,
                        &roof_left,
                        &roof_bar,
                        &roof_hook,
                        &xue_pie,
                        &xue_na,
                        &roof_inner,
                    ],
                    strokes,
                    cell_canonical,
                );
                emit_ordered(roof_dot, cursor, order);
                emit_ordered(roof_left, cursor, order);
                emit_ordered(roof_bar, cursor, order);
                emit_ordered(roof_hook, cursor, order);
                emit_ordered(xue_pie, cursor, order);
                emit_ordered(xue_na, cursor, order);
                emit_cell_recursive(
                    roof_inner,
                    strokes,
                    height_mm,
                    cursor,
                    order,
                    depth + 1,
                    cell_canonical,
                );
                return;
            }
            let mut restored = roof_dot;
            restored.extend(roof_non_dot);
            restored.extend(roof_left);
            restored.extend(roof_left_stubs);
            restored.extend(roof_after_left);
            restored.extend(roof_bar);
            restored.extend(roof_after_bar);
            restored.extend(roof_hook);
            restored.extend(xue_pie);
            restored.extend(xue_na);
            restored.extend(roof_inner);
            cell = restored;
        }

        // 0i. `弋`/`戈`/`氐` diagonal-hook (`斜钩`) and final dot (`丶`) ahead of Left-Right
        // `Rule 1`: `式`/`武`/`贰`/`弋` emit `[core] -> 斜钩 -> 右上末点`; `戈`/`戊`/`戌`/`戍`/`成`/
        // `我`/`戒`/`战`/`或`/`栽`/`载`/`找`/`浅`/`线`/`残` emit `[core] -> 斜钩 -> [斜撇] -> [右上末点]`;
        // `氏`/`纸`/`低`/`底` emit `[core] -> 斜钩 -> [底点]`.
        if cw >= 2.0 && ch >= 2.0 {
            let emit_ordered =
                |items: Vec<BatchBox>, cursor: &mut Point, order: &mut Vec<usize>| {
                    for batch in items {
                        *cursor = *strokes[*batch.indices.last().unwrap()].pts.last().unwrap();
                        order.extend(batch.indices);
                    }
                };
            let hook_candidates: Vec<usize> = cell
                .iter()
                .enumerate()
                .filter(|(_, b)| {
                    let p0 = p_start(b);
                    let p1 = p_end(b);
                    let (mut v_sum, mut v_cnt) = (0.0, 0usize);
                    let mut up_max_x = b.left;
                    let any_primary = b
                        .indices
                        .iter()
                        .any(|&idx| strokes[idx].kind != Kind::Extra);
                    for &idx in &b.indices {
                        if any_primary && strokes[idx].kind == Kind::Extra {
                            continue;
                        }
                        for p in &strokes[idx].pts {
                            let yd = height_mm - p[1];
                            if yd >= b.bottom - 0.06 * ch {
                                v_sum += p[0];
                                v_cnt += 1;
                            }
                            if yd <= b.top + 0.18 * ch && p[0] > up_max_x {
                                up_max_x = p[0];
                            }
                        }
                    }
                    let valley_ok = v_cnt > 0 && (v_sum / v_cnt as f64) >= c_left + 0.86 * cw;
                    let no_top_shelf = up_max_x <= b.left + 0.22 * cw;
                    b.top <= c_top + 0.18 * ch
                        && b.bottom >= c_top + 0.85 * ch
                        && b.right >= c_left + 0.90 * cw
                        && b.left >= c_left + 0.24 * cw
                        && b.left <= c_left + 0.68 * cw
                        && p0[0] <= b.left + 0.12 * cw
                        && p0[1] <= c_top + 0.18 * ch
                        && p1[0] >= c_left + 0.88 * cw
                        && p1[1] < b.bottom - 0.10 * ch
                        && valley_ok
                        && no_top_shelf
                })
                .map(|(i, _)| i)
                .collect();
            if hook_candidates.len() == 1 {
                let h_idx = hook_candidates[0];
                let hook_left = cell[h_idx].left;
                let mut ge_hook = Vec::new();
                let mut ge_dot = Vec::new();
                let mut ge_pie = Vec::new();
                let mut ge_before = Vec::new();
                for (i, b) in cell.into_iter().enumerate() {
                    if i == h_idx {
                        ge_hook.push(b);
                        continue;
                    }
                    let p0 = p_start(&b);
                    let p1 = p_end(&b);
                    let is_dot = b.left >= c_left + 0.46 * cw
                        && b.left >= hook_left - 0.05 * cw
                        && b.right >= hook_left + 0.06 * cw
                        && b.top <= c_top + 0.25 * ch
                        && b.bottom <= c_top + 0.38 * ch
                        && b.w() <= 0.36 * cw
                        && b.h() <= 0.25 * ch
                        && p1[1] >= p0[1] + 0.03 * ch
                        && p1[0] >= p0[0] - 0.02 * cw;
                    let is_pie = p0[0] >= c_left + 0.50 * cw
                        && p0[0] >= hook_left + 0.08 * cw
                        && b.top >= c_top + 0.28 * ch
                        && b.top <= c_top + 0.72 * ch
                        && p1[0] < p0[0] - 0.10 * cw
                        && p1[1] > p0[1] + 0.15 * ch;
                    if is_dot {
                        ge_dot.push(b);
                    } else if is_pie {
                        ge_pie.push(b);
                    } else {
                        ge_before.push(b);
                    }
                }
                let has_xbar = ge_before.iter().any(|b| {
                    b.left <= hook_left - 0.06 * cw
                        && b.right >= hook_left + 0.10 * cw
                        && b.w() >= 0.24 * cw
                        && b.w() >= 1.8 * b.h().max(0.01)
                        && b.top <= c_top + 0.58 * ch
                });
                let has_ge_witness = !ge_dot.is_empty() || !ge_pie.is_empty() || has_xbar;
                if ge_dot.is_empty() && ge_pie.is_empty() && has_xbar {
                    let mut di_dots = Vec::new();
                    let mut kept = Vec::new();
                    for b in ge_before {
                        let p0 = p_start(&b);
                        let p1 = p_end(&b);
                        let is_di_dot = b.top >= c_top + 0.68 * ch
                            && b.left >= hook_left - 0.12 * cw
                            && b.right <= c_left + 0.86 * cw
                            && b.w() <= 0.26 * cw
                            && b.h() <= 0.24 * ch
                            && p1[1] >= p0[1] + 0.03 * ch
                            && p1[0] >= p0[0] - 0.02 * cw;
                        if is_di_dot {
                            di_dots.push(b);
                        } else {
                            kept.push(b);
                        }
                    }
                    if di_dots.len() == 1 && !kept.is_empty() {
                        ge_dot = di_dots;
                        ge_before = kept;
                    } else {
                        kept.extend(di_dots);
                        ge_before = kept;
                    }
                }
                let has_cross_or_left = ge_before
                    .iter()
                    .any(|b| b.left <= hook_left - 0.08 * cw && b.top <= c_top + 0.55 * ch);
                if ge_dot.len() <= 1 && !ge_before.is_empty() && has_cross_or_left && has_ge_witness
                {
                    ge_pie.sort_by(|a, b| {
                        a.top
                            .total_cmp(&b.top)
                            .then_with(|| a.left.total_cmp(&b.left))
                    });
                    mark_canonical(
                        &[&ge_before, &ge_hook, &ge_pie, &ge_dot],
                        strokes,
                        cell_canonical,
                    );
                    emit_cell_recursive(
                        ge_before,
                        strokes,
                        height_mm,
                        cursor,
                        order,
                        depth + 1,
                        cell_canonical,
                    );
                    emit_ordered(ge_hook, cursor, order);
                    emit_ordered(ge_pie, cursor, order);
                    emit_ordered(ge_dot, cursor, order);
                    return;
                }
                let mut restored = ge_before;
                restored.extend(ge_hook);
                restored.extend(ge_pie);
                restored.extend(ge_dot);
                cell = restored;
            }
        }

        // 0j-2. `心` / `心字底` (`心`/`想`/`思`/`意`/`念`/`忘`/`志`/`感`/`怨`/`忠`):
        // canonical order `[upper] -> 左点 -> 卧钩 -> [hook_tip] -> [中点] -> [右点]`.
        if cw >= 2.0 && ch >= 2.0 && cell.len() >= 3 {
            let emit_ordered =
                |items: Vec<BatchBox>, cursor: &mut Point, order: &mut Vec<usize>| {
                    for batch in items {
                        *cursor = *strokes[*batch.indices.last().unwrap()].pts.last().unwrap();
                        order.extend(batch.indices);
                    }
                };
            let hook_cands: Vec<usize> = cell
                .iter()
                .enumerate()
                .filter(|(_, b)| {
                    let p0 = p_start(b);
                    let p1 = p_end(b);
                    b.bottom >= c_top + 0.90 * ch
                        && b.w() >= 0.44 * cw
                        && b.w() <= 0.82 * cw
                        && b.h() >= 0.16 * ch
                        && b.left <= c_left + 0.42 * cw
                        && b.right >= c_left + 0.64 * cw
                        && p1[0] > p0[0] + 0.22 * cw
                        && p0[0] <= b.left + 0.22 * cw
                        && p0[1] <= b.bottom - 0.10 * ch
                        && p1[1] <= b.bottom - 0.02 * ch
                })
                .map(|(i, _)| i)
                .collect();
            if hook_cands.len() == 1 {
                let hi = hook_cands[0];
                let h = &cell[hi];
                let hp0 = p_start(h);
                let hp1 = p_end(h);
                let tip_ids: Vec<usize> = cell
                    .iter()
                    .enumerate()
                    .filter(|&(i, b)| {
                        i != hi
                            && b.left >= h.right - 0.15 * cw
                            && b.right <= h.right + 0.04 * cw
                            && b.top >= h.top
                            && b.bottom >= h.bottom - 0.08 * ch
                            && b.w() <= 0.14 * cw
                    })
                    .map(|(i, _)| i)
                    .collect();
                let is_curved_hook =
                    h.bottom - hp0[1].max(hp1[1]) >= 0.03 * ch || !tip_ids.is_empty();
                let ld_ids: Vec<usize> = cell
                    .iter()
                    .enumerate()
                    .filter(|&(i, b)| {
                        if i == hi || tip_ids.contains(&i) {
                            return false;
                        }
                        let p0 = p_start(b);
                        let p1 = p_end(b);
                        b.left <= c_left + 0.16 * cw
                            && b.right <= h.left + 0.08 * cw
                            && b.w() <= 0.20 * cw
                            && b.h() >= 0.06 * ch
                            && b.h() <= 0.56 * ch
                            && b.top >= h.top - 0.26 * ch
                            && b.bottom >= h.top + 0.02 * ch
                            && p1[1] >= p0[1] + 0.04 * ch
                            && p1[0] <= p0[0] + 0.02 * cw
                    })
                    .map(|(i, _)| i)
                    .collect();
                if is_curved_hook && tip_ids.len() <= 1 && ld_ids.len() <= 1 {
                    let ld_opt = ld_ids.first().copied();
                    let is_xin_dot = |b: &BatchBox| {
                        let p0 = p_start(b);
                        let p1 = p_end(b);
                        b.w() <= 0.36 * cw
                            && b.h() <= 0.34 * ch
                            && b.top >= h.top - 0.36 * ch
                            && b.bottom <= h.bottom - 0.03 * ch
                            && p1[1] >= p0[1] + 0.02 * ch
                            && p1[0] >= p0[0] - 0.03 * cw
                    };
                    let mid_ids: Vec<usize> = cell
                        .iter()
                        .enumerate()
                        .filter(|&(i, b)| {
                            i != hi
                                && Some(i) != ld_opt
                                && !tip_ids.contains(&i)
                                && is_xin_dot(b)
                                && b.cx() >= h.left + 0.02 * cw
                                && b.cx() <= h.right - 0.10 * cw
                        })
                        .map(|(i, _)| i)
                        .collect();
                    let rt_ids: Vec<usize> = cell
                        .iter()
                        .enumerate()
                        .filter(|&(i, b)| {
                            i != hi
                                && Some(i) != ld_opt
                                && !tip_ids.contains(&i)
                                && !mid_ids.contains(&i)
                                && is_xin_dot(b)
                                && b.left >= h.right - 0.16 * cw
                                && b.right >= h.right + 0.04 * cw
                        })
                        .map(|(i, _)| i)
                        .collect();
                    let used_count =
                        1 + ld_ids.len() + tip_ids.len() + mid_ids.len() + rt_ids.len();
                    let has_upper = used_count < cell.len();
                    let matched = if let Some(ld_i) = ld_opt {
                        let hook_band_ok = h.left >= c_left + 0.08 * cw
                            && if has_upper {
                                h.top >= c_top + 0.56 * ch && h.h() <= 0.44 * ch
                            } else {
                                h.top <= c_top + 0.62 * ch
                            };
                        let upper_ok = !has_upper
                            || cell.iter().enumerate().all(|(i, b)| {
                                i == hi
                                    || i == ld_i
                                    || tip_ids.contains(&i)
                                    || mid_ids.contains(&i)
                                    || rt_ids.contains(&i)
                                    || b.bottom <= h.top + 0.10 * ch
                                    || (b.top <= c_top + 0.12 * ch
                                        && b.w() <= 0.14 * cw
                                        && b.bottom <= h.bottom - 0.15 * ch)
                            });
                        hook_band_ok
                            && mid_ids.len() <= 1
                            && rt_ids.len() <= 1
                            && (!mid_ids.is_empty() || !rt_ids.is_empty())
                            && upper_ok
                    } else {
                        // Standalone `心` right subcell after `CharCell` split the left dot off:
                        // `[mid_dot, 卧钩(+tip), right_dot]` -> `卧钩 -> [tip] -> mid_dot -> right_dot`.
                        !has_upper
                            && mid_ids.len() == 1
                            && rt_ids.len() == 1
                            && h.top >= c_top + 0.22 * ch
                            && h.right <= c_right - 0.16 * cw
                            && cell[mid_ids[0]].top <= c_top + 0.06 * ch
                            && cell[mid_ids[0]].bottom <= h.top + 0.06 * ch
                            && cell[rt_ids[0]].right >= c_right - 0.04 * cw
                    };
                    if matched {
                        let mut slots: Vec<Option<BatchBox>> = cell.into_iter().map(Some).collect();
                        let h_box = vec![slots[hi].take().unwrap()];
                        let ld_box: Vec<BatchBox> = ld_ids
                            .into_iter()
                            .map(|i| slots[i].take().unwrap())
                            .collect();
                        let tip_boxes: Vec<BatchBox> = tip_ids
                            .into_iter()
                            .map(|i| slots[i].take().unwrap())
                            .collect();
                        let mid_boxes: Vec<BatchBox> = mid_ids
                            .into_iter()
                            .map(|i| slots[i].take().unwrap())
                            .collect();
                        let rt_boxes: Vec<BatchBox> = rt_ids
                            .into_iter()
                            .map(|i| slots[i].take().unwrap())
                            .collect();
                        let upper_boxes: Vec<BatchBox> = slots.into_iter().flatten().collect();
                        mark_canonical(
                            &[
                                &upper_boxes,
                                &ld_box,
                                &h_box,
                                &tip_boxes,
                                &mid_boxes,
                                &rt_boxes,
                            ],
                            strokes,
                            cell_canonical,
                        );
                        if !upper_boxes.is_empty() {
                            emit_cell_recursive(
                                upper_boxes,
                                strokes,
                                height_mm,
                                cursor,
                                order,
                                depth + 1,
                                cell_canonical,
                            );
                        }
                        emit_ordered(ld_box, cursor, order);
                        emit_ordered(h_box, cursor, order);
                        emit_ordered(tip_boxes, cursor, order);
                        emit_ordered(mid_boxes, cursor, order);
                        emit_ordered(rt_boxes, cursor, order);
                        return;
                    }
                }
            }
        }

        // 0k. Bottom four-dot fire radical (`四点底 灬`, e.g. `点`/`热`/`然`/`照`/`焦`/`熟`/`熊`/`烈`/`燕`/`黑`):
        // Placed after `Rule 0j-2` (`心字底`) and ahead of `Rule 1` so scattered bottom fire dots are
        // never interleaved with the upper component or hijacked by a left-right split. Emit the
        // entire upper component first, then the bottom fire dots (including adjacent micro-stubs)
        // strictly left-to-right. Tolerates an upper stem fusing into the leftmost dot (e.g. `焦` at
        // 64px), while excluding `心字底` wide `卧钩` bases and `⺗` (`恭`/`慕`) central hooks.
        if cw >= 2.0 && ch >= 2.0 && cell.len() >= 5 {
            let has_wide_bottom = cell.iter().any(|b| {
                b.bottom >= c_top + 0.85 * ch && b.w() >= 0.42 * cw && b.top >= c_top + 0.55 * ch
            });
            if !has_wide_bottom {
                let mut dot_ids: Vec<usize> = cell
                    .iter()
                    .enumerate()
                    .filter(|&(_, b)| {
                        let p0 = p_start(b);
                        let p1 = p_end(b);
                        let downward_dot = p1[1] >= p0[1] + 0.03 * ch;
                        let fused_left_pair = b.left <= c_left + 0.05 * cw
                            && b.w() >= 0.22 * cw
                            && b.top >= c_top + 0.76 * ch
                            && b.bottom >= c_top + 0.94 * ch;
                        b.top >= c_top + 0.66 * ch
                            && b.bottom >= c_top + 0.80 * ch
                            && b.w() <= 0.30 * cw
                            && b.h() >= 0.08 * ch
                            && b.h() <= 0.25 * ch
                            && (downward_dot || fused_left_pair)
                    })
                    .map(|(i, _)| i)
                    .collect();
                dot_ids.sort_by(|&a, &b| cell[a].cx().total_cmp(&cell[b].cx()));
                if (3..=4).contains(&dot_ids.len()) {
                    let first = &cell[dot_ids[0]];
                    let last = &cell[*dot_ids.last().unwrap()];
                    let first_ok = if first.left <= c_left + 0.12 * cw && first.w() <= 0.20 * cw {
                        p_end(first)[0] <= p_start(first)[0] - 0.02 * cw
                    } else {
                        true
                    };
                    let spacing_ok = dot_ids
                        .windows(2)
                        .all(|w| cell[w[1]].cx() - cell[w[0]].cx() >= 0.10 * cw);
                    let max_bottom = dot_ids
                        .iter()
                        .map(|&i| cell[i].bottom)
                        .fold(f64::NEG_INFINITY, f64::max);
                    if first.left <= c_left + 0.38 * cw
                        && last.right >= c_left + 0.84 * cw
                        && last.right - first.left >= 0.56 * cw
                        && p_end(last)[0] >= p_start(last)[0] + 0.05 * cw
                        && first_ok
                        && spacing_ok
                        && max_bottom >= c_top + 0.94 * ch
                    {
                        let stub_ids: Vec<usize> = cell
                            .iter()
                            .enumerate()
                            .filter(|&(i, b)| {
                                !dot_ids.contains(&i)
                                    && b.top >= c_top + 0.76 * ch
                                    && b.w() <= 0.09 * cw
                                    && b.h() <= 0.09 * ch
                                    && dot_ids.iter().any(|&di| {
                                        let db = &cell[di];
                                        b.right >= db.left - 0.06 * cw
                                            && b.left <= db.right + 0.06 * cw
                                    })
                            })
                            .map(|(i, _)| i)
                            .collect();
                        let used_len = dot_ids.len() + stub_ids.len();
                        let upper_ok = cell.len() >= used_len + 2
                            && cell.iter().enumerate().all(|(i, b)| {
                                if dot_ids.contains(&i) || stub_ids.contains(&i) {
                                    return true;
                                }
                                let p1 = p_end(b);
                                let is_center_hook = b.left > c_left + 0.08 * cw
                                    && b.right < c_left + 0.92 * cw
                                    && b.bottom >= c_top + 0.92 * ch;
                                let is_upper_fused_left_dot = dot_ids.len() == 3
                                    && b.top <= c_top + 0.20 * ch
                                    && b.left <= c_left + 0.14 * cw
                                    && p1[0] <= c_left + 0.14 * cw
                                    && p1[1] >= c_top + 0.90 * ch;
                                (!is_center_hook || is_upper_fused_left_dot)
                                    && b.top < c_top + 0.78 * ch
                            });
                        if upper_ok {
                            let mut fire_ids = dot_ids;
                            fire_ids.extend(stub_ids);
                            fire_ids.sort_by(|&a, &b| cell[a].cx().total_cmp(&cell[b].cx()));
                            let mut slots: Vec<Option<BatchBox>> =
                                cell.into_iter().map(Some).collect();
                            let fire_boxes: Vec<BatchBox> = fire_ids
                                .into_iter()
                                .map(|i| slots[i].take().unwrap())
                                .collect();
                            let upper_boxes: Vec<BatchBox> = slots.into_iter().flatten().collect();
                            mark_canonical(&[&upper_boxes, &fire_boxes], strokes, cell_canonical);
                            emit_cell_recursive(
                                upper_boxes,
                                strokes,
                                height_mm,
                                cursor,
                                order,
                                depth + 1,
                                cell_canonical,
                            );
                            for batch in fire_boxes {
                                *cursor =
                                    *strokes[*batch.indices.last().unwrap()].pts.last().unwrap();
                                order.extend(batch.indices);
                            }
                            return;
                        }
                    }
                }
            }
        }

        // 1. Left-Right radical split (左右结构): finish left component completely first.
        // Use the upper-body left edge for right-radical `竖撇` and overhanging diagonal `撇`
        // strokes (including multi-stroke batches such as `月` in `明`) whose bottom-left tail
        // tucks beneath a shorter left radical (e.g. `明`/`朋`/`新`/`喝`/`秘`/`秒`).
        let stroke_eff_left = |idx: usize| -> f64 {
            let s = &strokes[idx];
            let (sl, st, sr, sb) = stroke_box_down(s, height_mm);
            let sw = (sr - sl).max(0.0);
            let sh = (sb - st).max(0.0);
            if cw >= 2.0 && ch >= 2.0 && !s.pts.is_empty() {
                let p0 = s.pts[0];
                let p1 = *s.pts.last().unwrap();
                let (p0_yd, p1_yd) = (height_mm - p0[1], height_mm - p1[1]);
                let is_shupie = sh >= 0.45 * ch
                    && sw <= 0.55 * cw
                    && p0[0] >= c_left + 0.36 * cw
                    && p1_yd >= p0_yd + 0.40 * ch
                    && p0[0] - p1[0] >= 0.06 * cw;
                let is_xiepie = sh >= 0.16 * ch
                    && sw <= 0.70 * cw
                    && p0[0] >= c_left + 0.36 * cw
                    && p1_yd >= p0_yd + 0.14 * ch
                    && p0[0] - p1[0] >= 0.12 * cw;
                if is_shupie || is_xiepie {
                    let frac = if is_shupie { 0.60 } else { 0.55 };
                    let y_cut = st + frac * sh;
                    let upper_min = s
                        .pts
                        .iter()
                        .filter(|p| height_mm - p[1] <= y_cut)
                        .map(|p| p[0])
                        .fold(f64::INFINITY, f64::min);
                    if upper_min.is_finite() {
                        return upper_min;
                    }
                }
            }
            sl
        };
        let eff_left = |b: &BatchBox| -> f64 {
            b.indices
                .iter()
                .map(|&idx| stroke_eff_left(idx))
                .fold(f64::INFINITY, f64::min)
        };
        cell.sort_by(|a, b| {
            eff_left(a)
                .total_cmp(&eff_left(b))
                .then_with(|| a.top.total_cmp(&b.top))
        });
        let gap_tol = 0.08 * cw.max(1.0);
        let mut suffix_min_top = vec![f64::INFINITY; cell.len()];
        for i in (0..cell.len()).rev() {
            suffix_min_top[i] = cell[i]
                .top
                .min(suffix_min_top.get(i + 1).copied().unwrap_or(f64::INFINITY));
        }
        let mut prefix_max_right = cell[0].right;
        let mut prefix_min_top = cell[0].top;
        let mut split_at: Option<usize> = None;
        let mut best_score = f64::INFINITY;
        if !has_cell_sloped_sweep {
            for (k, b) in cell.iter().enumerate().skip(1) {
                let el = eff_left(b);
                let ov = prefix_max_right - el;
                let left_span = prefix_max_right - c_left;
                let right_span = c_right - el;
                let both_upper =
                    prefix_min_top <= c_top + 0.55 * ch && suffix_min_top[k] <= c_top + 0.55 * ch;
                let valid_sides = both_upper
                    && (((left_span >= 0.18 * cw || ov <= -0.08 * cw) && right_span >= 0.18 * cw)
                        || (ov <= -0.08 * cw && left_span >= 0.18 * cw && right_span >= 0.12 * cw));
                if ov <= gap_tol && valid_sides {
                    let mid_bias = 0.08
                        * cw
                        * (((0.5 * (prefix_max_right + el) - c_left) / cw.max(1.0)) - 0.45).abs();
                    let score = ov + mid_bias;
                    if score < best_score {
                        best_score = score;
                        split_at = Some(k);
                    }
                }
                prefix_max_right = prefix_max_right.max(b.right);
                prefix_min_top = prefix_min_top.min(b.top);
            }
        }
        if let Some(k) = split_at {
            let right = cell.split_off(k);
            mark_canonical(&[&cell, &right], strokes, cell_canonical);
            emit_cell_recursive(
                cell,
                strokes,
                height_mm,
                cursor,
                order,
                depth + 1,
                cell_canonical,
            );
            emit_cell_recursive(
                right,
                strokes,
                height_mm,
                cursor,
                order,
                depth + 1,
                cell_canonical,
            );
            return;
        }

        // 2. Semi-enclosed radicals precede top/bottom wrap so `辶`'s bottom sweep
        // is not peeled off as a plain `bottom_base`, and lower-left `辶` runs before
        // left-three-sided `匚` so wide core bars (e.g. `运`/`达`) are never split out.
        if cw >= 2.0 && ch >= 2.0 {
            // 2a-zou. Lower-left `走` semi-enclosure (`赵`/`起`/`超`/`越`): outer `走` before inner core.
            let mut zou_sweep = Vec::new();
            let mut zou_l_stem = Vec::new();
            let mut zou_left = Vec::new();
            let mut zou_inner = Vec::new();
            for b in cell {
                let p0 = b_start(&b);
                let p1 = b_end(&b);
                let is_sweep = b.left <= c_left + 0.36 * cw
                    && b.right >= c_right - 0.15 * cw
                    && b.w() >= 0.60 * cw
                    && b.top >= c_top + 0.50 * ch
                    && b.bottom >= c_top + 0.85 * ch
                    && b.h() >= 0.12 * ch
                    && p1[0] > p0[0] + 0.40 * cw
                    && p1[1] > p0[1] + 0.08 * ch;
                let is_l_stem = b.left <= c_left + 0.34 * cw
                    && b.right >= c_right - 0.15 * cw
                    && b.w() >= 0.65 * cw
                    && b.top <= c_top + 0.25 * ch
                    && b.bottom >= c_top + 0.88 * ch
                    && p1[0] >= c_right - 0.15 * cw
                    && p1[1] >= c_top + 0.85 * ch
                    && {
                        let mut saw_upper = false;
                        let all_left = b
                            .indices
                            .iter()
                            .flat_map(|&i| &strokes[i].pts)
                            .filter(|p| height_mm - p[1] < c_top + 0.50 * ch)
                            .all(|p| {
                                saw_upper = true;
                                p[0] <= c_left + 0.55 * cw
                            });
                        saw_upper && all_left
                    };
                let is_zou_left = b.left <= c_left + 0.36 * cw && b.right <= c_left + 0.56 * cw;
                if is_sweep {
                    zou_sweep.push(b);
                } else if is_l_stem {
                    zou_l_stem.push(b);
                } else if is_zou_left {
                    zou_left.push(b);
                } else {
                    zou_inner.push(b);
                }
            }
            let has_tu_bar = zou_left.iter().any(|b| {
                b.left <= c_left + 0.18 * cw
                    && b.right >= c_left + 0.42 * cw
                    && b.w() >= 0.28 * cw
                    && b.h() <= 0.12 * ch
                    && b.top <= c_top + 0.46 * ch
            });
            let has_zhi_foot = zou_left.iter().any(|b| {
                b.left <= c_left + 0.18 * cw
                    && b.bottom >= c_top + 0.68 * ch
                    && b.top >= c_top + 0.48 * ch
            });
            if (!zou_sweep.is_empty() || !zou_l_stem.is_empty())
                && !zou_left.is_empty()
                && !zou_inner.is_empty()
                && has_tu_bar
                && has_zhi_foot
                && zou_inner
                    .iter()
                    .all(|b| b.left >= c_left + 0.44 * cw && b.bottom <= c_top + 0.89 * ch)
            {
                mark_canonical(
                    &[&zou_left, &zou_l_stem, &zou_sweep, &zou_inner],
                    strokes,
                    cell_canonical,
                );
                emit_cell_recursive(
                    zou_left,
                    strokes,
                    height_mm,
                    cursor,
                    order,
                    depth + 1,
                    cell_canonical,
                );
                emit_cell_flat(zou_l_stem, strokes, cursor, order);
                emit_cell_flat(zou_sweep, strokes, cursor, order);
                emit_cell_recursive(
                    zou_inner,
                    strokes,
                    height_mm,
                    cursor,
                    order,
                    depth + 1,
                    cell_canonical,
                );
                return;
            }
            zou_left.extend(zou_l_stem);
            zou_left.extend(zou_sweep);
            zou_left.extend(zou_inner);
            cell = zou_left;

            // 2a. Lower-left enclosure (左下包围：辶/廴) — inner core before outer cradle.
            // Require a genuinely sloped bottom `平捺` sweep before allowing tall folded `廴`
            // wings so flat bottom bars in `但`/`仁` never swallow `亻`.
            let cell_has_sloped_sweep = cell.iter().any(is_sloped_sweep_batch);
            let mut outer_ll = Vec::new();
            let mut inner_ur = Vec::new();
            let mut has_l_cradle = false;
            let mut has_bottom_sweep = false;
            let mut has_left_wing = false;
            let mut has_jian_wing = false;
            for b in cell {
                let is_l_cradle = b.left <= c_left + 0.28 * cw
                    && b.bottom >= c_top + 0.78 * ch
                    && b.w() >= 0.58 * cw
                    && b.h() >= 0.42 * ch
                    && {
                        let mut saw_upper = false;
                        let all_left = b
                            .indices
                            .iter()
                            .flat_map(|&i| &strokes[i].pts)
                            .filter(|p| height_mm - p[1] < c_top + 0.60 * ch)
                            .all(|p| {
                                saw_upper = true;
                                p[0] <= c_left + 0.40 * cw
                            });
                        saw_upper && all_left
                    };
                let is_bottom_sweep = {
                    let p0 = b_start(&b);
                    let p1 = b_end(&b);
                    b.left <= c_left + 0.34 * cw
                        && b.w() >= 0.58 * cw
                        && b.top >= c_top + 0.58 * ch
                        && b.bottom >= c_top + 0.78 * ch
                        && p1[0] > p0[0] + 0.40 * cw
                        && p1[1] >= p0[1] + 0.025 * ch
                };
                // Keep tall vertical stems (e.g. `亻` in `但`) from matching `辶` wings,
                // while allowing real Kai `横折折撇` segments ending near the sweep (~0.89 h).
                let is_left_wing = b.right <= c_left + 0.38 * cw
                    && b.bottom <= c_top + 0.92 * ch
                    && b.h() <= 0.65 * ch;
                let is_jian_wing = cell_has_sloped_sweep
                    && b.right <= c_left + 0.38 * cw
                    && b.top >= c_top + 0.06 * ch
                    && b.w() >= 0.18 * cw
                    && b.h() >= 0.45 * ch;
                if is_l_cradle {
                    has_l_cradle = true;
                    outer_ll.push(b);
                } else if is_bottom_sweep {
                    has_bottom_sweep = true;
                    outer_ll.push(b);
                } else if is_left_wing {
                    has_left_wing = true;
                    outer_ll.push(b);
                } else if is_jian_wing {
                    has_jian_wing = true;
                    outer_ll.push(b);
                } else {
                    inner_ur.push(b);
                }
            }
            if (has_l_cradle
                || (has_bottom_sweep && has_left_wing)
                || (cell_has_sloped_sweep && has_jian_wing))
                && !inner_ur.is_empty()
                && inner_ur
                    .iter()
                    .all(|b| b.left >= c_left + 0.20 * cw && b.bottom <= c_top + 0.90 * ch)
            {
                mark_canonical(&[&inner_ur, &outer_ll], strokes, cell_canonical);
                emit_cell_recursive(
                    inner_ur,
                    strokes,
                    height_mm,
                    cursor,
                    order,
                    depth + 1,
                    cell_canonical,
                );
                emit_cell_flat(outer_ll, strokes, cursor, order);
                return;
            }
            outer_ll.extend(inner_ur);
            cell = outer_ll;

            // 2a-fang. Left three-sided enclosure `匚` (`区`/`医`/`匠`/`匹`):
            // top bar (or fused upper-left `┌`) -> inner core -> left stem -> bottom fold/seal bar last.
            // Runs after `辶` so wide inner top bars (e.g. `运`/`达`) are not misclassified.
            let mut fang_top = Vec::new();
            let mut fang_left_stem = Vec::new();
            let mut fang_bot_bar = Vec::new();
            let mut fang_inner = Vec::new();
            let mut has_fang_top = false;
            let mut has_fang_ul = false;
            let mut has_fang_left = false;
            let mut has_fang_fold = false;
            let mut has_fang_bot = false;
            for b in cell {
                let is_top_bar = b.left <= c_left + 0.25 * cw
                    && b.w() >= 0.55 * cw
                    && b.bottom <= c_top + 0.28 * ch;
                let is_bot_fold = b.left <= c_left + 0.24 * cw
                    && b.bottom >= c_top + 0.74 * ch
                    && b.w() >= 0.58 * cw
                    && b.h() >= 0.50 * ch
                    && b.indices
                        .iter()
                        .flat_map(|&i| &strokes[i].pts)
                        .filter(|p| height_mm - p[1] <= c_top + 0.45 * ch)
                        .all(|p| p[0] <= c_left + 0.38 * cw);
                let is_bot_bar = b.left <= c_left + 0.28 * cw
                    && b.w() >= 0.58 * cw
                    && b.top >= c_top + 0.74 * ch
                    && b.h() <= 0.28 * ch;
                let is_left_stem = b.left <= c_left + 0.24 * cw
                    && b.right <= c_left + 0.38 * cw
                    && b.h() >= 0.48 * ch;
                let is_ul_fused = b.left <= c_left + 0.22 * cw
                    && b.top <= c_top + 0.24 * ch
                    && b.w() >= 0.55 * cw
                    && b.h() >= 0.55 * ch
                    && b.indices.iter().flat_map(|&i| &strokes[i].pts).all(|p| {
                        height_mm - p[1] <= c_top + 0.26 * ch || p[0] <= c_left + 0.26 * cw
                    });
                let is_top_foot = is_tiny_foot(&b)
                    && b.right <= c_left + 0.18 * cw
                    && b.bottom <= c_top + 0.18 * ch;
                let is_bot_foot = is_tiny_foot(&b)
                    && b.right <= c_left + 0.18 * cw
                    && b.top >= c_bottom - 0.18 * ch;
                if is_top_bar {
                    has_fang_top = true;
                    fang_top.push(b);
                } else if is_bot_fold {
                    has_fang_fold = true;
                    fang_bot_bar.push(b);
                } else if is_bot_bar {
                    has_fang_bot = true;
                    fang_bot_bar.push(b);
                } else if is_ul_fused {
                    has_fang_ul = true;
                    fang_top.push(b);
                } else if is_left_stem {
                    has_fang_left = true;
                    fang_left_stem.push(b);
                } else if is_top_foot {
                    fang_top.push(b);
                } else if is_bot_foot {
                    fang_bot_bar.push(b);
                } else {
                    fang_inner.push(b);
                }
            }
            let valid_sep_fang = has_fang_top && (has_fang_fold || (has_fang_left && has_fang_bot));
            let valid_fused_fang = has_fang_ul && has_fang_bot;
            if (valid_sep_fang || valid_fused_fang)
                && !fang_inner.is_empty()
                && fang_inner.iter().all(|b| {
                    b.left >= c_left + 0.02 * cw
                        && b.top >= c_top + 0.03 * ch
                        && b.bottom <= c_bottom - 0.05 * ch
                        && b.w() <= 0.86 * cw
                        && b.h() <= 0.86 * ch
                })
            {
                mark_canonical(
                    &[&fang_top, &fang_inner, &fang_left_stem, &fang_bot_bar],
                    strokes,
                    cell_canonical,
                );
                emit_cell_flat(fang_top, strokes, cursor, order);
                emit_cell_recursive(
                    fang_inner,
                    strokes,
                    height_mm,
                    cursor,
                    order,
                    depth + 1,
                    cell_canonical,
                );
                emit_cell_flat(fang_left_stem, strokes, cursor, order);
                emit_cell_flat(fang_bot_bar, strokes, cursor, order);
                return;
            }
            fang_top.extend(fang_inner);
            fang_top.extend(fang_left_stem);
            fang_top.extend(fang_bot_bar);
            cell = fang_top;

            // 2c. Upper-right enclosures (`勹`: `句`/`包`/`勺`/`匀`/`勾`/`勿`/`匆`/`旬`/`匍`,
            // and full-width `𠃌`: `司`/`习`): emit the outer frame before the inner core.

            // 2c-1. `勹` (`丿 -> [corner stub] -> [top bar] -> 横折钩 𠃌 -> 内芯`).
            let bao_pie_indices: Vec<usize> = cell
                .iter()
                .enumerate()
                .filter(|(_, b)| {
                    let p0 = p_start(b);
                    let p1 = p_end(b);
                    b.left <= c_left + 0.08 * cw
                        && b.right >= c_left + 0.22 * cw
                        && b.right <= c_left + 0.46 * cw
                        && b.top <= c_top + 0.08 * ch
                        && b.bottom >= c_top + 0.34 * ch
                        && b.bottom <= c_top + 0.66 * ch
                        && b.h() >= 0.32 * ch
                        && p0[1] <= c_top + 0.10 * ch
                        && p1[1] >= p0[1] + 0.28 * ch
                        && p0[0] >= p1[0] + 0.12 * cw
                })
                .map(|(i, _)| i)
                .collect();
            if bao_pie_indices.len() == 1 {
                let pie_idx = bao_pie_indices[0];
                let pie_top = cell[pie_idx].top;
                let pie_right = cell[pie_idx].right;
                let pie_bot = cell[pie_idx].bottom;
                let hook_cand = cell
                    .iter()
                    .enumerate()
                    .filter(|&(i, b)| {
                        i != pie_idx
                            && b.left >= c_left + 0.18 * cw
                            && b.left <= pie_right + 0.08 * cw
                            && b.right >= c_right - 0.16 * cw
                            && b.top >= pie_top + 0.08 * ch
                            && b.top <= pie_bot - 0.04 * ch
                            && b.top <= c_top + 0.32 * ch
                            && b.bottom >= c_top + 0.78 * ch
                            && b.w() >= 0.50 * cw
                            && b.h() >= 0.58 * ch
                            && b.indices
                                .iter()
                                .filter(|&&idx| strokes[idx].kind != Kind::Extra)
                                .flat_map(|&idx| &strokes[idx].pts)
                                .any(|p| {
                                    p[0] >= b.right - 0.12 * cw
                                        && height_mm - p[1] <= b.top + 0.22 * ch
                                })
                            && !b
                                .indices
                                .iter()
                                .filter(|&&idx| strokes[idx].kind != Kind::Extra)
                                .flat_map(|&idx| &strokes[idx].pts)
                                .any(|p| {
                                    let yd = height_mm - p[1];
                                    yd >= b.top + 0.22 * ch
                                        && yd <= c_top + 0.72 * ch
                                        && p[0] < b.left - 0.03 * cw
                                })
                    })
                    .min_by(|a, b| a.1.top.total_cmp(&b.1.top))
                    .map(|(i, _)| i);
                let split_pair = if hook_cand.is_none() {
                    let tb_idx = cell
                        .iter()
                        .enumerate()
                        .filter(|&(i, b)| {
                            i != pie_idx
                                && b.left >= c_left + 0.18 * cw
                                && b.left <= pie_right + 0.08 * cw
                                && b.right >= c_right - 0.12 * cw
                                && b.top >= pie_top + 0.08 * ch
                                && b.top <= pie_bot - 0.04 * ch
                                && b.top <= c_top + 0.32 * ch
                                && b.h() <= 0.16 * ch
                                && b.w() >= 0.45 * cw
                        })
                        .min_by(|a, b| a.1.top.total_cmp(&b.1.top))
                        .map(|(i, _)| i);
                    tb_idx.and_then(|ti| {
                        let tb = &cell[ti];
                        let rh_idx = cell
                            .iter()
                            .enumerate()
                            .filter(|&(i, b)| {
                                i != pie_idx
                                    && i != ti
                                    && b.left >= c_left + 0.45 * cw
                                    && b.right >= c_right - 0.12 * cw
                                    && b.top >= tb.top - 0.04 * ch
                                    && b.top <= tb.bottom + 0.08 * ch
                                    && b.bottom >= c_top + 0.78 * ch
                                    && b.h() >= 0.56 * ch
                            })
                            .min_by(|a, b| a.1.top.total_cmp(&b.1.top))
                            .map(|(i, _)| i);
                        rh_idx.map(|ri| (ti, ri))
                    })
                } else {
                    None
                };
                if hook_cand.is_some() || split_pair.is_some() {
                    let (hook_left, hook_top, tb_i, hk_i) = if let Some(hi) = hook_cand {
                        (cell[hi].left, cell[hi].top, None, hi)
                    } else {
                        let (ti, ri) = split_pair.unwrap();
                        (cell[ti].left, cell[ti].top, Some(ti), ri)
                    };
                    let mut bao_pie = Vec::new();
                    let mut bao_stub = Vec::new();
                    let mut bao_top_bar = Vec::new();
                    let mut bao_hook = Vec::new();
                    let mut bao_inner = Vec::new();
                    for (i, b) in cell.into_iter().enumerate() {
                        if i == pie_idx {
                            bao_pie.push(b);
                        } else if Some(i) == tb_i {
                            bao_top_bar.push(b);
                        } else if i == hk_i {
                            bao_hook.push(b);
                        } else if b.w() <= 0.12 * cw
                            && b.h() <= 0.12 * ch
                            && (b.left - hook_left).abs() <= 0.08 * cw
                            && (b.top - hook_top).abs() <= 0.08 * ch
                        {
                            bao_stub.push(b);
                        } else {
                            bao_inner.push(b);
                        }
                    }
                    let inner_ok = !bao_inner.is_empty()
                        && bao_inner.iter().all(|b| {
                            b.top >= pie_top + 0.12 * ch
                                && b.top >= hook_top - 0.02 * ch
                                && !(b.left <= c_left + 0.10 * cw
                                    && b.right <= c_left + 0.28 * cw
                                    && b.bottom >= c_top + 0.85 * ch
                                    && b.h() >= 0.50 * ch)
                        });
                    if inner_ok {
                        mark_canonical(
                            &[&bao_pie, &bao_stub, &bao_top_bar, &bao_hook, &bao_inner],
                            strokes,
                            cell_canonical,
                        );
                        let emit_ordered =
                            |items: Vec<BatchBox>, cursor: &mut Point, order: &mut Vec<usize>| {
                                for batch in items {
                                    *cursor = *strokes[*batch.indices.last().unwrap()]
                                        .pts
                                        .last()
                                        .unwrap();
                                    order.extend(batch.indices);
                                }
                            };
                        emit_ordered(bao_pie, cursor, order);
                        emit_ordered(bao_stub, cursor, order);
                        emit_ordered(bao_top_bar, cursor, order);
                        emit_ordered(bao_hook, cursor, order);
                        emit_cell_recursive(
                            bao_inner,
                            strokes,
                            height_mm,
                            cursor,
                            order,
                            depth + 1,
                            cell_canonical,
                        );
                        return;
                    }
                    bao_pie.extend(bao_stub);
                    bao_pie.extend(bao_top_bar);
                    bao_pie.extend(bao_hook);
                    bao_pie.extend(bao_inner);
                    cell = bao_pie;
                }
            }

            // 2c-2. Full-width upper-right `𠃌` frame (`司`/`习`): outer hook before inner core.
            let si_indices: Vec<usize> = cell
                .iter()
                .enumerate()
                .filter(|(_, b)| {
                    let p0 = p_start(b);
                    let p1 = p_end(b);
                    b.left <= c_left + 0.10 * cw
                        && b.right >= c_right - 0.05 * cw
                        && b.top <= c_top + 0.06 * ch
                        && b.bottom >= c_top + 0.85 * ch
                        && b.w() >= 0.85 * cw
                        && b.h() >= 0.85 * ch
                        && p0[0] <= c_left + 0.14 * cw
                        && p0[1] <= c_top + 0.14 * ch
                        && b.indices
                            .iter()
                            .filter(|&&idx| strokes[idx].kind != Kind::Extra)
                            .flat_map(|&idx| &strokes[idx].pts)
                            .any(|p| {
                                p[0] >= c_right - 0.08 * cw && height_mm - p[1] <= c_top + 0.20 * ch
                            })
                        && p1[0] >= c_left + 0.38 * cw
                        && p1[1] >= c_top + 0.72 * ch
                        && !b
                            .indices
                            .iter()
                            .filter(|&&idx| strokes[idx].kind != Kind::Extra)
                            .flat_map(|&idx| &strokes[idx].pts)
                            .any(|p| {
                                height_mm - p[1] >= c_top + 0.25 * ch && p[0] <= c_left + 0.35 * cw
                            })
                })
                .map(|(i, _)| i)
                .collect();
            if si_indices.len() == 1 {
                let si_idx = si_indices[0];
                let mut si_frame = Vec::new();
                let mut si_inner = Vec::new();
                for (i, b) in cell.into_iter().enumerate() {
                    if i == si_idx {
                        si_frame.push(b);
                    } else {
                        si_inner.push(b);
                    }
                }
                let inner_ok = !si_inner.is_empty()
                    && si_inner.iter().all(|b| {
                        b.top >= c_top + 0.14 * ch
                            && b.right <= c_right - 0.04 * cw
                            && b.bottom <= c_bottom - 0.06 * ch
                    });
                if inner_ok {
                    mark_canonical(&[&si_frame, &si_inner], strokes, cell_canonical);
                    emit_cell_flat(si_frame, strokes, cursor, order);
                    emit_cell_recursive(
                        si_inner,
                        strokes,
                        height_mm,
                        cursor,
                        order,
                        depth + 1,
                        cell_canonical,
                    );
                    return;
                }
                si_frame.extend(si_inner);
                cell = si_frame;
            }

            // 2d. `可` overhanging T-hook frame (`一 -> 左中口 -> 右竖钩/竖 亅`).
            let mut ke_top_cands = Vec::new();
            let mut ke_rest = Vec::new();
            for b in cell {
                if b.top <= c_top + 0.14 * ch
                    && b.bottom <= c_top + 0.26 * ch
                    && b.h() <= 0.18 * ch
                    && b.w() >= b.h() * 2.2
                {
                    ke_top_cands.push(b);
                } else {
                    ke_rest.push(b);
                }
            }
            let mut ke_top = Vec::new();
            if let Some(min_cy) = ke_top_cands.iter().map(BatchBox::cy).reduce(f64::min) {
                for b in ke_top_cands {
                    if (b.cy() - min_cy).abs() <= 0.06 * ch {
                        ke_top.push(b);
                    } else {
                        ke_rest.push(b);
                    }
                }
            } else {
                ke_rest.extend(ke_top_cands);
            }
            let top_min_l = ke_top.iter().map(|b| b.left).fold(f64::INFINITY, f64::min);
            let top_max_r = ke_top
                .iter()
                .map(|b| b.right)
                .fold(f64::NEG_INFINITY, f64::max);
            let top_min_top = ke_top.iter().map(|b| b.top).fold(f64::INFINITY, f64::min);
            let top_max_bot = ke_top
                .iter()
                .map(|b| b.bottom)
                .fold(f64::NEG_INFINITY, f64::max);
            let ke_top_ok = !ke_top.is_empty()
                && top_min_l <= c_left + 0.24 * cw
                && top_max_r >= c_right - 0.12 * cw
                && top_max_r - top_min_l >= 0.65 * cw;
            let mut ke_hook_cands: Vec<(usize, f64)> = Vec::new();
            if ke_top_ok {
                for (i, b) in ke_rest.iter().enumerate() {
                    if b.top >= top_min_top - 0.03 * ch
                        && b.top <= top_max_bot + 0.12 * ch
                        && b.bottom >= c_top + 0.80 * ch
                        && b.h() >= 0.65 * ch
                        && b.right <= top_max_r - 0.02 * cw
                    {
                        let y_cut = b.top + 0.60 * b.h();
                        let mut s_min_x = f64::INFINITY;
                        let mut s_max_x = f64::NEG_INFINITY;
                        for p in b
                            .indices
                            .iter()
                            .filter(|&&idx| strokes[idx].kind != Kind::Extra)
                            .flat_map(|&idx| &strokes[idx].pts)
                        {
                            if height_mm - p[1] <= y_cut {
                                s_min_x = s_min_x.min(p[0]);
                                s_max_x = s_max_x.max(p[0]);
                            }
                        }
                        if s_min_x.is_finite()
                            && s_min_x >= c_left + 0.50 * cw
                            && s_max_x - s_min_x <= 0.24 * cw
                        {
                            ke_hook_cands.push((i, s_min_x));
                        }
                    }
                }
            }
            if ke_top_ok && ke_hook_cands.len() == 1 {
                let (hook_idx, shaft_min_x) = ke_hook_cands[0];
                let hook_bot = ke_rest[hook_idx].bottom;
                let mut ke_hook = Vec::new();
                let mut ke_inner = Vec::new();
                for (i, b) in ke_rest.into_iter().enumerate() {
                    if i == hook_idx {
                        ke_hook.push(b);
                    } else {
                        ke_inner.push(b);
                    }
                }
                let inner_primary_cnt: usize = ke_inner
                    .iter()
                    .flat_map(|b| b.indices.iter())
                    .filter(|&&idx| strokes[idx].kind != Kind::Extra)
                    .count();
                let inner_l = ke_inner
                    .iter()
                    .map(|b| b.left)
                    .fold(f64::INFINITY, f64::min);
                let inner_r = ke_inner
                    .iter()
                    .map(|b| b.right)
                    .fold(f64::NEG_INFINITY, f64::max);
                let inner_t = ke_inner.iter().map(|b| b.top).fold(f64::INFINITY, f64::min);
                let inner_b = ke_inner
                    .iter()
                    .map(|b| b.bottom)
                    .fold(f64::NEG_INFINITY, f64::max);
                let inner_w = inner_r - inner_l;
                let inner_h = inner_b - inner_t;
                let inner_ok = !ke_inner.is_empty()
                    && (2..=5).contains(&inner_primary_cnt)
                    && ke_inner.iter().all(|b| {
                        b.top >= top_min_top + 0.05 * ch
                            && b.bottom <= hook_bot - 0.04 * ch
                            && b.right <= shaft_min_x + 0.04 * cw
                    })
                    && inner_l <= c_left + 0.36 * cw
                    && inner_w >= 0.16 * cw
                    && inner_w <= 0.56 * cw
                    && inner_h >= 0.16 * ch
                    && inner_h <= 0.68 * ch;
                if inner_ok {
                    ke_top.sort_by(|a, b| a.left.total_cmp(&b.left));
                    mark_canonical(&[&ke_top, &ke_inner, &ke_hook], strokes, cell_canonical);
                    for batch in ke_top {
                        *cursor = *strokes[*batch.indices.last().unwrap()].pts.last().unwrap();
                        order.extend(batch.indices);
                    }
                    emit_cell_recursive(
                        ke_inner,
                        strokes,
                        height_mm,
                        cursor,
                        order,
                        depth + 1,
                        cell_canonical,
                    );
                    emit_cell_flat(ke_hook, strokes, cursor, order);
                    return;
                }
                ke_top.extend(ke_inner);
                ke_top.extend(ke_hook);
                cell = ke_top;
            } else {
                ke_top.extend(ke_rest);
                cell = ke_top;
            }

            // 3a. Guarded top-canopy / bottom-base wrap around an inner core (上下包左右).
            // Runs ahead of general top-bottom band splitting so `[T] + [L | R] + [B]` glyphs
            // peel both outer bars before splitting the Left-Right core. Absorbs centered `亠`
            // dots sitting at or above the canopy bar, and rejects canopies/bases crossed by core
            // strokes (e.g. `雨`, `求`, `木`).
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
            if !top_canopy.is_empty() {
                let canopy_bot = top_canopy
                    .iter()
                    .map(|b| b.bottom)
                    .fold(f64::NEG_INFINITY, f64::max);
                let mut top_dots = Vec::new();
                let mut kept_middle = Vec::with_capacity(middle.len());
                for b in middle {
                    if b.bottom <= canopy_bot + 0.045 * ch
                        && b.w() <= 0.36 * cw
                        && (c_left + 0.32 * cw..=c_left + 0.66 * cw).contains(&b.cx())
                    {
                        top_dots.push(b);
                    } else {
                        kept_middle.push(b);
                    }
                }
                let has_crossing_core = kept_middle.iter().any(|m| m.top < canopy_bot - 0.08 * ch);
                let is_fused_dual_trees = top_dots.is_empty()
                    && kept_middle.iter().any(|m| {
                        m.top < canopy_bot - 0.08 * ch
                            && m.bottom >= c_top + 0.75 * ch
                            && m.cx() < c_left + 0.45 * cw
                    })
                    && kept_middle.iter().any(|m| {
                        m.top < canopy_bot - 0.08 * ch
                            && m.bottom >= c_top + 0.75 * ch
                            && m.cx() > c_left + 0.50 * cw
                    });
                if has_crossing_core && !is_fused_dual_trees {
                    kept_middle.append(&mut top_canopy);
                    kept_middle.append(&mut top_dots);
                } else {
                    top_canopy.extend(top_dots);
                }
                middle = kept_middle;
            }
            if !bottom_base.is_empty() {
                let base_min_top = bottom_base
                    .iter()
                    .map(|b| b.top)
                    .fold(f64::INFINITY, f64::min);
                let base_max_bot = bottom_base
                    .iter()
                    .map(|b| b.bottom)
                    .fold(f64::NEG_INFINITY, f64::max);
                if base_max_bot < c_bottom - 0.08 * ch
                    || middle.iter().any(|m| m.bottom > base_min_top + 0.08 * ch)
                {
                    middle.append(&mut bottom_base);
                }
            }
            if (!top_canopy.is_empty() || !bottom_base.is_empty()) && !middle.is_empty() {
                mark_canonical(
                    &[&top_canopy, &middle, &bottom_base],
                    strokes,
                    cell_canonical,
                );
                if let Some(seq) = try_rule_0a20_li(&top_canopy, strokes, height_mm, 0, cursor) {
                    let mut slots: Vec<Option<BatchBox>> =
                        top_canopy.into_iter().map(Some).collect();
                    let batches: Vec<BatchBox> =
                        seq.into_iter().map(|i| slots[i].take().unwrap()).collect();
                    let refs: Vec<&[BatchBox]> = batches.iter().map(std::slice::from_ref).collect();
                    mark_canonical(&refs, strokes, cell_canonical);
                    for batch in batches {
                        *cursor = *strokes[*batch.indices.last().unwrap()].pts.last().unwrap();
                        order.extend(batch.indices);
                    }
                } else {
                    top_canopy.sort_by(|a, b| {
                        (a.w() >= 0.55 * cw)
                            .cmp(&(b.w() >= 0.55 * cw))
                            .then_with(|| a.top.total_cmp(&b.top))
                            .then_with(|| a.left.total_cmp(&b.left))
                    });
                    for batch in top_canopy {
                        *cursor = *strokes[*batch.indices.last().unwrap()].pts.last().unwrap();
                        order.extend(batch.indices);
                    }
                }
                emit_cell_recursive(
                    middle,
                    strokes,
                    height_mm,
                    cursor,
                    order,
                    depth + 1,
                    cell_canonical,
                );
                if bottom_base.len() > 1 {
                    emit_cell_recursive(
                        bottom_base,
                        strokes,
                        height_mm,
                        cursor,
                        order,
                        depth + 1,
                        cell_canonical,
                    );
                } else {
                    emit_cell_flat(bottom_base, strokes, cursor, order);
                }
                return;
            }
            // Restore cell when partition didn't isolate a core.
            top_canopy.extend(middle);
            top_canopy.extend(bottom_base);
            cell = top_canopy;

            // 3b. General recursive Top-Bottom band split (上下结构 / 品字结构 / 亠 居中点横头).
            // Runs after Left-Right `Rule 1`, semi-enclosures `Rule 2`, and guarded canopy/base
            // wrap `Rule 3a`, prioritizing centered `亠` dot headers ahead of clean horizontal
            // band splits and inverted-V triangular stacks.
            cell.sort_by(|a, b| {
                a.top
                    .total_cmp(&b.top)
                    .then_with(|| a.bottom.total_cmp(&b.bottom))
                    .then_with(|| a.left.total_cmp(&b.left))
            });
            let n = cell.len();
            if n >= 2 {
                let mut suf_min_top = vec![f64::INFINITY; n];
                let mut suf_max_bot = vec![f64::NEG_INFINITY; n];
                let mut suf_min_left = vec![f64::INFINITY; n];
                let mut suf_max_right = vec![f64::NEG_INFINITY; n];
                let mut suf_min_cy = vec![f64::INFINITY; n];
                for i in (0..n).rev() {
                    let b = &cell[i];
                    suf_min_top[i] = b
                        .top
                        .min(suf_min_top.get(i + 1).copied().unwrap_or(f64::INFINITY));
                    suf_max_bot[i] = b
                        .bottom
                        .max(suf_max_bot.get(i + 1).copied().unwrap_or(f64::NEG_INFINITY));
                    suf_min_left[i] = b
                        .left
                        .min(suf_min_left.get(i + 1).copied().unwrap_or(f64::INFINITY));
                    suf_max_right[i] = b.right.max(
                        suf_max_right
                            .get(i + 1)
                            .copied()
                            .unwrap_or(f64::NEG_INFINITY),
                    );
                    suf_min_cy[i] = b
                        .cy()
                        .min(suf_min_cy.get(i + 1).copied().unwrap_or(f64::INFINITY));
                }
                let mut pre_max_bot = f64::NEG_INFINITY;
                let mut pre_min_left = f64::INFINITY;
                let mut pre_max_right = f64::NEG_INFINITY;
                let mut pre_max_cy = f64::NEG_INFINITY;
                let has_lr_cleft = |band: &[BatchBox]| -> bool {
                    if band.len() < 2 {
                        return false;
                    }
                    let mut pairs: Vec<(f64, f64)> =
                        band.iter().map(|b| (eff_left(b), b.right)).collect();
                    pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
                    let band_min_l = pairs.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
                    let band_max_r = pairs.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
                    let mut pre_r = pairs[0].1;
                    for &(nxt_l, r) in &pairs[1..] {
                        let ov_x = pre_r - nxt_l;
                        let mid_x = 0.5 * (pre_r + nxt_l);
                        if ov_x <= 0.10 * cw
                            && pre_r - band_min_l >= 0.16 * cw
                            && band_max_r - nxt_l >= 0.16 * cw
                            && (c_left + 0.25 * cw..=c_left + 0.75 * cw).contains(&mid_x)
                        {
                            return true;
                        }
                        pre_r = pre_r.max(r);
                    }
                    false
                };
                let mut best_tb: Option<(u8, f64, usize)> = None;
                for k in 1..n {
                    let prev = &cell[k - 1];
                    pre_max_bot = pre_max_bot.max(prev.bottom);
                    pre_min_left = pre_min_left.min(prev.left);
                    pre_max_right = pre_max_right.max(prev.right);
                    pre_max_cy = pre_max_cy.max(prev.cy());
                    let ov_y = pre_max_bot - suf_min_top[k];
                    let top_w = pre_max_right - pre_min_left;
                    let bot_w = suf_max_right[k] - suf_min_left[k];
                    let top_h = pre_max_bot - c_top;
                    let bot_h = c_bottom - suf_min_top[k];
                    let is_centered_dot_header = k == 1
                        && ov_y <= 0.11 * ch
                        && suf_min_top[1] >= c_top + 0.07 * ch
                        && cell[0].top <= c_top + 0.06 * ch
                        && cell[0].bottom <= c_top + 0.26 * ch
                        && cell[0].w() <= 0.34 * cw
                        && cell[0].h() <= 0.26 * ch
                        && cell[0].cx() >= c_left + 0.32 * cw
                        && cell[0].cx() <= c_left + 0.66 * cw
                        && {
                            let single_bar = cell[1..].iter().any(|b| {
                                b.w() >= 0.55 * cw
                                    && b.h() <= 0.20 * ch
                                    && b.top <= c_top + 0.34 * ch
                            });
                            let (ul, ur) = cell[1..]
                                .iter()
                                .filter(|b| b.top <= c_top + 0.34 * ch)
                                .fold((f64::INFINITY, f64::NEG_INFINITY), |(ml, mr), b| {
                                    (ml.min(b.left), mr.max(b.right))
                                });
                            single_bar || (ul <= c_left + 0.22 * cw && ur >= c_right - 0.16 * cw)
                        };
                    let dual_lr = || has_lr_cleft(&cell[..k]) && has_lr_cleft(&cell[k..]);
                    let is_band_split = ov_y <= 0.08 * ch
                        && (top_h >= 0.10 * ch || top_w >= 0.55 * cw)
                        && (bot_h >= 0.10 * ch || bot_w >= 0.55 * cw)
                        && top_w >= 0.36 * cw
                        && pre_min_left <= c_left + 0.38 * cw
                        && pre_max_right >= c_left + 0.55 * cw
                        && !dual_lr();
                    let is_tri_canopy_split = ov_y <= 0.22 * ch
                        && pre_min_left <= c_left + 0.20 * cw
                        && pre_max_right >= c_right - 0.20 * cw
                        && pre_max_bot <= c_top + 0.58 * ch
                        && pre_max_cy <= c_top + 0.36 * ch
                        && suf_min_top[k] >= c_top + 0.33 * ch
                        && suf_min_cy[k] >= c_top + 0.52 * ch
                        && bot_w >= 0.72 * cw
                        && suf_max_bot[k] >= c_top + 0.88 * ch
                        && !dual_lr();
                    let priority = if is_centered_dot_header {
                        Some(0u8)
                    } else if is_band_split {
                        Some(1u8)
                    } else if is_tri_canopy_split {
                        Some(2u8)
                    } else {
                        None
                    };
                    if let Some(prio) = priority {
                        let score = ov_y
                            + 0.06
                                * ch
                                * (((0.5 * (pre_max_bot + suf_min_top[k]) - c_top) / ch.max(1.0))
                                    - 0.42)
                                    .abs();
                        if best_tb.is_none_or(|(bp, bs, _)| (prio, score) < (bp, bs)) {
                            best_tb = Some((prio, score, k));
                        }
                    }
                }
                if let Some((_, _, k)) = best_tb {
                    let bottom = cell.split_off(k);
                    mark_canonical(&[&cell, &bottom], strokes, cell_canonical);
                    emit_cell_recursive(
                        cell,
                        strokes,
                        height_mm,
                        cursor,
                        order,
                        depth + 1,
                        cell_canonical,
                    );
                    emit_cell_recursive(
                        bottom,
                        strokes,
                        height_mm,
                        cursor,
                        order,
                        depth + 1,
                        cell_canonical,
                    );
                    return;
                }
            }
        }
    }
    emit_cell_flat(cell, strokes, cursor, order);
}

// 0a-20. `立` / `立字旁` / `立字头` (`上点 -> 上横 -> 左点 -> 右短撇 -> 底长横/提`).
// Shared by `emit_cell_recursive`'s standalone `all_centerline` block (allowing flattened
// `Rule 3b`-isolated `立字头` crowns without relaxing line 716's `0.38 * cw` guard) and
// `Rule 3a` when `top_canopy` absorbs a full 5-stroke `立字头` crown (`章`/`意`/`童`).
// - Branch A (`core_ids.len() == 5`, `ch >= 1.6 && ch >= 0.32 * cw`): full `[td, ub, ld, rp, bb]`.
// - Branch B (`depth >= 1 && core_ids.len() == 4`, `ch >= 1.1 && ch >= 0.22 * cw`): headless
//   `[ub, ld, rp, bb]` immediately following a `Rule 3b`-peeled centered top dot `td`, gated
//   on `*cursor` sitting centered above `ub` and tucked `丷` inner strokes (`>= 0.08` from
//   `bb` edges) to exclude 4-stroke `口`/`日`/`工` boxes under a dot header.
fn try_rule_0a20_li(
    cell: &[BatchBox],
    strokes: &[Stroke],
    height_mm: f64,
    depth: usize,
    cursor: &Point,
) -> Option<Vec<usize>> {
    if depth >= 6 || !(4..=6).contains(&cell.len()) {
        return None;
    }
    let mut c_left = f64::INFINITY;
    let mut c_top = f64::INFINITY;
    let mut c_right = f64::NEG_INFINITY;
    let mut c_bottom = f64::NEG_INFINITY;
    for b in cell {
        c_left = c_left.min(b.left);
        c_top = c_top.min(b.top);
        c_right = c_right.max(b.right);
        c_bottom = c_bottom.max(b.bottom);
    }
    let cw = (c_right - c_left).max(0.0);
    let ch = (c_bottom - c_top).max(0.0);
    let all_centerline = cell.iter().all(|b| {
        b.indices
            .iter()
            .any(|&i| strokes[i].kind == Kind::Centerline)
    });
    if cw < 1.4 || ch < 1.1 || ch < 0.22 * cw || !all_centerline {
        return None;
    }
    let p_start = |b: &BatchBox| -> [f64; 2] {
        let idx = b
            .indices
            .iter()
            .copied()
            .find(|&i| strokes[i].kind != Kind::Extra)
            .unwrap_or(b.indices[0]);
        let p = strokes[idx].pts[0];
        [p[0], height_mm - p[1]]
    };
    let p_end = |b: &BatchBox| -> [f64; 2] {
        let idx = b
            .indices
            .iter()
            .copied()
            .rfind(|&i| strokes[i].kind != Kind::Extra)
            .unwrap_or(*b.indices.last().unwrap());
        let p = *strokes[idx].pts.last().unwrap();
        [p[0], height_mm - p[1]]
    };
    let mut stub_ids = Vec::new();
    let mut core_ids = Vec::new();
    for (i, b) in cell.iter().enumerate() {
        if b.w() <= 0.12 * cw && b.h() <= 0.06 * ch {
            stub_ids.push(i);
        } else {
            core_ids.push(i);
        }
    }
    let stub_ok = stub_ids.is_empty()
        || (stub_ids.len() == 1 && {
            let sb = &cell[stub_ids[0]];
            core_ids.iter().any(|&ci| {
                let cb = &cell[ci];
                sb.left <= cb.right + 0.10 * cw
                    && sb.right >= cb.left - 0.10 * cw
                    && sb.top <= cb.bottom + 0.10 * ch
                    && sb.bottom >= cb.top - 0.10 * ch
            })
        });
    if !stub_ok || !(core_ids.len() == 5 || (depth >= 1 && core_ids.len() == 4)) {
        return None;
    }
    let nbox = |i: usize| -> (f64, f64, f64, f64) {
        let b = &cell[i];
        (
            (b.left - c_left) / cw,
            (b.top - c_top) / ch,
            (b.right - c_left) / cw,
            (b.bottom - c_top) / ch,
        )
    };
    let npt = |p: [f64; 2]| -> [f64; 2] { [(p[0] - c_left) / cw, (p[1] - c_top) / ch] };
    let endpoints = |i: usize| -> ([f64; 2], [f64; 2]) {
        let p0 = npt(p_start(&cell[i]));
        let p1 = npt(p_end(&cell[i]));
        if p0[1] <= p1[1] { (p0, p1) } else { (p1, p0) }
    };
    let is_hbar_or_ti = |i: usize| -> bool {
        let (_, t, _, b) = nbox(i);
        let p0 = npt(p_start(&cell[i]));
        let p1 = npt(p_end(&cell[i]));
        let dx = (p1[0] - p0[0]).abs();
        let dy = (p1[1] - p0[1]).abs();
        let bh = b - t;
        if dx < 0.42 || bh > 0.30 {
            return false;
        }
        (dy <= 0.26 * dx && bh <= 0.24) || (t >= 0.52 && dy <= 0.42 * dx)
    };
    let is_hbar_or_ti_4 = |i: usize| -> bool {
        let (_, t, _, b) = nbox(i);
        let p0 = npt(p_start(&cell[i]));
        let p1 = npt(p_end(&cell[i]));
        let dx = (p1[0] - p0[0]).abs();
        let dy = (p1[1] - p0[1]).abs();
        let bh = b - t;
        if dx < 0.42 || bh > 0.34 {
            return false;
        }
        (dy <= 0.26 * dx && bh <= 0.28) || (t >= 0.52 && dy <= 0.42 * dx)
    };

    let mut seq = if core_ids.len() == 5 && ch >= 1.6 && ch >= 0.32 * cw {
        let mut bars: Vec<usize> = core_ids
            .iter()
            .copied()
            .filter(|&i| is_hbar_or_ti(i))
            .collect();
        if bars.len() != 2 {
            return None;
        }
        bars.sort_by(|&a, &b| {
            let ba = nbox(a);
            let bb = nbox(b);
            (0.5 * (ba.1 + ba.3)).total_cmp(&(0.5 * (bb.1 + bb.3)))
        });
        let (ub, bb) = (bars[0], bars[1]);
        let (ubb, bbb) = (nbox(ub), nbox(bb));
        let ub_w = ubb.2 - ubb.0;
        if (ubb.3 - ubb.1) > 0.25
            || ubb.1 < 0.12
            || ubb.3 > 0.56
            || ub_w < 0.45
            || bbb.1 < ubb.3 + 0.18
            || bbb.3 < 0.86
            || bbb.0 > ubb.0 + 0.08
            || bbb.2 < ubb.2 - 0.08
            || (bbb.2 - bbb.0) < ub_w - 0.06
        {
            return None;
        }
        let rem: Vec<usize> = core_ids
            .iter()
            .copied()
            .filter(|&i| i != ub && i != bb)
            .collect();
        if rem.len() != 3 {
            return None;
        }
        let tds: Vec<usize> = rem
            .iter()
            .copied()
            .filter(|&i| {
                let b = nbox(i);
                let cx = 0.5 * (b.0 + b.2);
                b.1 <= 0.06
                    && ubb.1 >= b.1 + 0.10
                    && b.3 <= ubb.3 + 0.08
                    && (b.2 - b.0) <= 0.28
                    && (ubb.0 + 0.15 * ub_w..=ubb.2 - 0.15 * ub_w).contains(&cx)
                    && (0.26..=0.74).contains(&cx)
            })
            .collect();
        if tds.len() != 1 {
            return None;
        }
        let td = tds[0];
        let mut r2: Vec<usize> = rem.into_iter().filter(|&i| i != td).collect();
        if r2.len() != 2 {
            return None;
        }
        r2.sort_by(|&a, &b| {
            let ba = nbox(a);
            let bb = nbox(b);
            (0.5 * (ba.0 + ba.2)).total_cmp(&(0.5 * (bb.0 + bb.2)))
        });
        let (ld, rp) = (r2[0], r2[1]);
        let (ldb, rpb) = (nbox(ld), nbox(rp));
        let ld_cx = 0.5 * (ldb.0 + ldb.2);
        let rp_cx = 0.5 * (rpb.0 + rpb.2);
        if ld_cx + 0.10 > rp_cx
            || ldb.0 < bbb.0 + 0.03
            || ldb.0 < ubb.0 - 0.04
            || rpb.2 > bbb.2 - 0.03
            || rpb.2 > ubb.2 + 0.04
        {
            return None;
        }
        for b in [ldb, rpb] {
            let cy = 0.5 * (b.1 + b.3);
            if b.1 < ubb.1 - 0.03
                || cy <= ubb.3 - 0.02
                || b.3 > bbb.3 + 0.05
                || cy >= bbb.1 + 0.06
                || (b.2 - b.0) > 0.36
            {
                return None;
            }
        }
        let (ld_t, ld_b) = endpoints(ld);
        let (rp_t, rp_b) = endpoints(rp);
        if ld_b[0] < ld_t[0] - 0.06 || rp_t[0] < rp_b[0] - 0.04 {
            return None;
        }
        vec![td, ub, ld, rp, bb]
    } else if depth >= 1 && core_ids.len() == 4 {
        let cur_x = cursor[0];
        let cur_yd = height_mm - cursor[1];
        if !(c_left + 0.25 * cw..=c_left + 0.75 * cw).contains(&cur_x)
            || !(c_top - 0.95 * ch..=c_top + 0.30 * ch).contains(&cur_yd)
        {
            return None;
        }
        let mut bars: Vec<usize> = core_ids
            .iter()
            .copied()
            .filter(|&i| is_hbar_or_ti_4(i))
            .collect();
        if bars.len() != 2 {
            return None;
        }
        bars.sort_by(|&a, &b| {
            let ba = nbox(a);
            let bb = nbox(b);
            (0.5 * (ba.1 + ba.3)).total_cmp(&(0.5 * (bb.1 + bb.3)))
        });
        let (ub, bb) = (bars[0], bars[1]);
        let (ubb, bbb) = (nbox(ub), nbox(bb));
        let ub_w = ubb.2 - ubb.0;
        if ubb.1 > 0.14
            || ubb.3 > 0.42
            || (ubb.3 - ubb.1) > 0.30
            || ub_w < 0.45
            || !(c_left + (ubb.0 + 0.12 * ub_w) * cw..=c_left + (ubb.2 - 0.12 * ub_w) * cw)
                .contains(&cur_x)
            || bbb.1 < ubb.3 + 0.18
            || bbb.3 < 0.85
            || bbb.0 > ubb.0 + 0.08
            || bbb.2 < ubb.2 - 0.08
            || (bbb.2 - bbb.0) < ub_w - 0.06
        {
            return None;
        }
        let mut r2: Vec<usize> = core_ids
            .iter()
            .copied()
            .filter(|&i| i != ub && i != bb)
            .collect();
        if r2.len() != 2 {
            return None;
        }
        r2.sort_by(|&a, &b| {
            let ba = nbox(a);
            let bb = nbox(b);
            (0.5 * (ba.0 + ba.2)).total_cmp(&(0.5 * (bb.0 + bb.2)))
        });
        let (ld, rp) = (r2[0], r2[1]);
        let (ldb, rpb) = (nbox(ld), nbox(rp));
        let ld_cx = 0.5 * (ldb.0 + ldb.2);
        let rp_cx = 0.5 * (rpb.0 + rpb.2);
        if ld_cx + 0.10 > rp_cx
            || ldb.0 < bbb.0 + 0.08
            || ldb.0 < ubb.0 - 0.04
            || rpb.2 > bbb.2 - 0.08
            || rpb.2 > ubb.2 + 0.04
        {
            return None;
        }
        for b in [ldb, rpb] {
            let cy = 0.5 * (b.1 + b.3);
            if b.1 < ubb.1 - 0.05
                || cy <= ubb.3 - 0.04
                || b.3 > bbb.3 + 0.06
                || cy >= bbb.1 + 0.08
                || (b.2 - b.0) > 0.36
                || (b.3 - b.1) > 0.82
            {
                return None;
            }
        }
        let (ld_t, ld_b) = endpoints(ld);
        let (rp_t, rp_b) = endpoints(rp);
        if ld_b[0] < ld_t[0] - 0.06 || rp_t[0] < rp_b[0] - 0.04 {
            return None;
        }
        vec![ub, ld, rp, bb]
    } else {
        return None;
    };
    if let Some(&st_id) = stub_ids.first() {
        insert_stub_after_nearest_core(cell, &mut seq, st_id);
    }
    Some(seq)
}

// 0a-25. `日` / `日字旁` / `日字头` / `日字底` / `白` / `白字旁` / `百`:
// - Form A (`4` box cores): `[lv, hz, ih, bot]`
// - Form B (`5` box cores): `[lv, tb, rv, ih, bot]`
// - Form C (`3` box cores, fused `冂` arch): `[arch, ih, bot]`
// - Form D (`3` box cores, fused `⊐`): `[lv, hz_bot, ih]` (cooperates with `Rule 0b` Form A)
// Supports optional separate `白` short top `撇` cap or fused `pie_lv`, plus up to 2 tight
// adjacent micro-stubs (`<= 0.17*cw × 0.09*ch`). All comparisons use positive `&&` finite guards.
fn try_rule_0a25_ri_bai(
    cell: &[BatchBox],
    strokes: &[Stroke],
    height_mm: f64,
    depth: usize,
) -> Option<Vec<usize>> {
    if depth >= 6 || !(3..=7).contains(&cell.len()) {
        return None;
    }
    let mut c_left = f64::INFINITY;
    let mut c_top = f64::INFINITY;
    let mut c_right = f64::NEG_INFINITY;
    let mut c_bottom = f64::NEG_INFINITY;
    for b in cell {
        c_left = c_left.min(b.left);
        c_top = c_top.min(b.top);
        c_right = c_right.max(b.right);
        c_bottom = c_bottom.max(b.bottom);
    }
    let cw = c_right - c_left;
    let ch = c_bottom - c_top;
    let all_centerline = cell.iter().all(|b| {
        b.indices
            .iter()
            .any(|&i| strokes[i].kind == Kind::Centerline)
    });
    if !(all_centerline
        && cw.is_finite()
        && ch.is_finite()
        && cw >= 1.15
        && ch >= 1.40
        && ch >= 0.52 * cw)
    {
        return None;
    }
    let p_start = |b: &BatchBox| -> [f64; 2] {
        let idx = b
            .indices
            .iter()
            .copied()
            .find(|&i| strokes[i].kind != Kind::Extra)
            .unwrap_or(b.indices[0]);
        let p = strokes[idx].pts[0];
        [p[0], height_mm - p[1]]
    };
    let p_end = |b: &BatchBox| -> [f64; 2] {
        let idx = b
            .indices
            .iter()
            .copied()
            .rfind(|&i| strokes[i].kind != Kind::Extra)
            .unwrap_or(*b.indices.last().unwrap());
        let p = *strokes[idx].pts.last().unwrap();
        [p[0], height_mm - p[1]]
    };
    let mut stub_ids = Vec::new();
    let mut core_ids = Vec::new();
    for (i, b) in cell.iter().enumerate() {
        if b.w() <= 0.17 * cw && b.h() <= 0.09 * ch {
            stub_ids.push(i);
        } else {
            core_ids.push(i);
        }
    }
    let stub_ok = stub_ids.len() <= 2
        && (3..=6).contains(&core_ids.len())
        && stub_ids.iter().all(|&st| {
            let sb = &cell[st];
            core_ids.iter().any(|&ci| {
                let cb = &cell[ci];
                sb.left <= cb.right + 0.10 * cw
                    && sb.right >= cb.left - 0.10 * cw
                    && sb.top <= cb.bottom + 0.09 * ch
                    && sb.bottom >= cb.top - 0.09 * ch
            })
        });
    if !stub_ok {
        return None;
    }

    let match_ri_box = |box_ids: &[usize],
                        allow_fused_pie_lv: bool,
                        has_top_pie: bool|
     -> Option<Vec<usize>> {
        if !(3..=5).contains(&box_ids.len()) {
            return None;
        }
        let mut bl = f64::INFINITY;
        let mut bt = f64::INFINITY;
        let mut br = f64::NEG_INFINITY;
        let mut bb = f64::NEG_INFINITY;
        for &i in box_ids {
            let b = &cell[i];
            bl = bl.min(b.left);
            bt = bt.min(b.top);
            br = br.max(b.right);
            bb = bb.max(b.bottom);
        }
        let bw = br - bl;
        let bh = bb - bt;
        if !(bw.is_finite() && bh.is_finite() && bw >= 1.15 && bh >= 1.35 && bh >= 0.50 * bw) {
            return None;
        }
        let b_nbox = |i: usize| -> (f64, f64, f64, f64) {
            let b = &cell[i];
            (
                (b.left - bl) / bw,
                (b.top - bt) / bh,
                (b.right - bl) / bw,
                (b.bottom - bt) / bh,
            )
        };
        let b_npt = |p: [f64; 2]| -> [f64; 2] { [(p[0] - bl) / bw, (p[1] - bt) / bh] };
        let b_endpts = |i: usize| -> ([f64; 2], [f64; 2]) {
            let p0 = b_npt(p_start(&cell[i]));
            let p1 = b_npt(p_end(&cell[i]));
            if p0[1] <= p1[1] { (p0, p1) } else { (p1, p0) }
        };
        let check_one_rung =
            |ih: usize, x_lo: f64, x_hi: f64, y_lo: f64, y_hi: f64| -> Option<f64> {
                let b = b_nbox(ih);
                let p0 = b_npt(p_start(&cell[ih]));
                let p1 = b_npt(p_end(&cell[ih]));
                let dx = (p1[0] - p0[0]).abs();
                let dy = (p1[1] - p0[1]).abs();
                let cy = 0.5 * (b.1 + b.3);
                let w_box = (x_hi - x_lo).max(0.25);
                ((b.3 - b.1) <= 0.15
                    && dx >= 0.24
                    && dy <= 0.30 * dx
                    && (y_lo..=y_hi).contains(&cy)
                    && b.0 >= x_lo - 0.10
                    && b.2 <= x_hi + 0.12
                    && (b.2 - b.0) >= 0.30 * w_box)
                    .then_some(cy)
            };
        let check_rung_and_bot = |mut bars: Vec<usize>,
                                  x_lo: f64,
                                  x_hi: f64,
                                  y_lo: f64,
                                  y_hi: f64|
         -> Option<(usize, usize)> {
            if bars.len() != 2 {
                return None;
            }
            bars.sort_by(|&a, &b| {
                let ba = b_nbox(a);
                let bb = b_nbox(b);
                (0.5 * (ba.1 + ba.3)).total_cmp(&(0.5 * (bb.1 + bb.3)))
            });
            let cy1 = check_one_rung(bars[0], x_lo, x_hi, y_lo, y_hi)?;
            let bot = bars[1];
            let botb = b_nbox(bot);
            let p0 = b_npt(p_start(&cell[bot]));
            let p1 = b_npt(p_end(&cell[bot]));
            let dx = (p1[0] - p0[0]).abs();
            let dy = (p1[1] - p0[1]).abs();
            let cy2 = 0.5 * (botb.1 + botb.3);
            let w_box = (x_hi - x_lo).max(0.25);
            ((0.76..=1.00).contains(&cy2)
                && botb.3 >= 0.78
                && cy2 >= cy1 + 0.18
                && (botb.3 - botb.1) <= 0.16
                && dx >= 0.24
                && dy <= 0.30 * dx
                && botb.0 >= x_lo - 0.12
                && botb.2 <= x_hi + 0.20
                && (botb.2 - botb.0) >= 0.35 * w_box)
                .then_some((bars[0], bot))
        };
        let classify_lv = |i: usize| -> Option<bool> {
            let (t, botp) = b_endpts(i);
            let b = b_nbox(i);
            if b.1 <= 0.22
                && b.3 >= 0.76
                && b.0 <= 0.32
                && (b.2 - b.0) <= 0.30
                && botp[1] >= t[1] + 0.58
                && (t[0] - botp[0]).abs() <= 0.20
            {
                return Some(false);
            }
            if allow_fused_pie_lv
                && bh >= 0.95 * bw
                && b.0 <= 0.25
                && b.2 <= 0.66
                && (b.2 - b.0) >= 0.22
                && b.1 <= 0.08
                && b.3 >= 0.84
                && t[1] <= 0.10
                && (0.28..=0.68).contains(&t[0])
                && botp[1] >= 0.82
                && botp[0] <= 0.36
                && t[0] >= botp[0] + 0.15
            {
                let mut mid_min_x = f64::INFINITY;
                let mut mid_max_x = f64::NEG_INFINITY;
                for &idx in &cell[i].indices {
                    if strokes[idx].kind == Kind::Extra {
                        continue;
                    }
                    for p in &strokes[idx].pts {
                        let np = b_npt([p[0], height_mm - p[1]]);
                        if (0.36..=0.76).contains(&np[1]) {
                            mid_min_x = mid_min_x.min(np[0]);
                            mid_max_x = mid_max_x.max(np[0]);
                        }
                    }
                }
                if mid_min_x.is_finite()
                    && mid_max_x.is_finite()
                    && mid_min_x <= 0.26
                    && mid_max_x <= 0.38
                {
                    return Some(true);
                }
            }
            None
        };

        if box_ids.len() == 4 {
            // Form A: `[lv, hz, ih, bot]`.
            let lvs: Vec<(usize, bool)> = box_ids
                .iter()
                .copied()
                .filter_map(|i| classify_lv(i).map(|is_pie| (i, is_pie)))
                .collect();
            if lvs.len() != 1 {
                return None;
            }
            let (lv, is_pie_lv) = lvs[0];
            let lvb = b_nbox(lv);
            let rem: Vec<usize> = box_ids.iter().copied().filter(|&i| i != lv).collect();
            let rung_y = if is_pie_lv {
                (0.44, 0.74)
            } else {
                (0.32, 0.68)
            };
            let rw_min_span = if is_pie_lv { 0.46 } else { 0.56 };
            let hz_max_x0 = if is_pie_lv { 0.46 } else { lvb.2 + 0.22 };
            let hzs: Vec<usize> = rem
                .iter()
                .copied()
                .filter(|&i| {
                    let b = b_nbox(i);
                    let top_ok = if is_pie_lv {
                        (0.14..=0.42).contains(&b.1)
                    } else {
                        b.1 <= 0.18
                    };
                    if !(top_ok
                        && b.0 >= lvb.0 - 0.18
                        && b.0 <= hz_max_x0
                        && b.2 >= 0.68
                        && b.3 >= 0.68
                        && (b.2 - b.0) >= 0.36)
                    {
                        return false;
                    }
                    let mut top_min_x = f64::INFINITY;
                    let mut top_max_x = f64::NEG_INFINITY;
                    let mut rw_min_y = f64::INFINITY;
                    let mut rw_max_y = f64::NEG_INFINITY;
                    let mut bot_min_x = f64::INFINITY;
                    for &idx in &cell[i].indices {
                        if strokes[idx].kind == Kind::Extra {
                            continue;
                        }
                        for p in &strokes[idx].pts {
                            let np = b_npt([p[0], height_mm - p[1]]);
                            if np[1] <= b.1 + 0.16 {
                                top_min_x = top_min_x.min(np[0]);
                                top_max_x = top_max_x.max(np[0]);
                            }
                            if np[0] >= b.2 - 0.24 {
                                rw_min_y = rw_min_y.min(np[1]);
                                rw_max_y = rw_max_y.max(np[1]);
                            }
                            if np[1] >= b.3 - 0.12 {
                                bot_min_x = bot_min_x.min(np[0]);
                            }
                        }
                    }
                    top_min_x.is_finite()
                        && top_max_x - top_min_x >= 0.26
                        && rw_min_y.is_finite()
                        && rw_max_y - rw_min_y >= rw_min_span
                        && bot_min_x.is_finite()
                        && bot_min_x >= b.0 + 0.32 * (b.2 - b.0)
                })
                .collect();
            if hzs.len() != 1 {
                return None;
            }
            let hz = hzs[0];
            let hzb = b_nbox(hz);
            let bars: Vec<usize> = rem.into_iter().filter(|&i| i != hz).collect();
            let (ih, bot) = check_rung_and_bot(bars, lvb.0.min(hzb.0), hzb.2, rung_y.0, rung_y.1)?;
            return Some(vec![lv, hz, ih, bot]);
        }

        if box_ids.len() == 5 {
            // Form B: `[lv, tb, rv, ih, bot]` (split `横折`).
            let mut lvs = Vec::new();
            let mut rvs = Vec::new();
            for &i in box_ids {
                let (t, botp) = b_endpts(i);
                let b = b_nbox(i);
                if b.1 <= 0.24
                    && b.3 >= 0.74
                    && (b.2 - b.0) <= 0.28
                    && botp[1] >= t[1] + 0.54
                    && (t[0] - botp[0]).abs() <= 0.20
                {
                    if b.0 <= 0.32 {
                        lvs.push(i);
                    }
                    if b.2 >= 0.66 && b.0 >= 0.54 {
                        rvs.push(i);
                    }
                }
            }
            if lvs.len() != 1 || rvs.len() != 1 || lvs[0] == rvs[0] {
                return None;
            }
            let (lv, rv) = (lvs[0], rvs[0]);
            let (lvb, rvb) = (b_nbox(lv), b_nbox(rv));
            if rvb.0.total_cmp(&(lvb.2 + 0.16)).is_lt() {
                return None;
            }
            let rem: Vec<usize> = box_ids
                .iter()
                .copied()
                .filter(|&i| i != lv && i != rv)
                .collect();
            let tbs: Vec<usize> = rem
                .iter()
                .copied()
                .filter(|&i| {
                    let b = b_nbox(i);
                    let p0 = b_npt(p_start(&cell[i]));
                    let p1 = b_npt(p_end(&cell[i]));
                    let dx = (p1[0] - p0[0]).abs();
                    let dy = (p1[1] - p0[1]).abs();
                    b.1 <= 0.12
                        && b.3 <= 0.22
                        && (b.3 - b.1) <= 0.14
                        && dx >= 0.28
                        && dy <= 0.28 * dx
                        && (lvb.0 - 0.14..=lvb.2 + 0.24).contains(&b.0)
                        && (rvb.0 - 0.22..=rvb.2 + 0.14).contains(&b.2)
                })
                .collect();
            if tbs.len() != 1 {
                return None;
            }
            let tb = tbs[0];
            let bars: Vec<usize> = rem.into_iter().filter(|&i| i != tb).collect();
            let (ih, bot) = check_rung_and_bot(bars, lvb.0, rvb.2, 0.32, 0.68)?;
            return Some(vec![lv, tb, rv, ih, bot]);
        }

        if box_ids.len() == 3 {
            // Form C: fused `冂` arch `[arch, ih, bot]`.
            let arches: Vec<usize> = box_ids
                .iter()
                .copied()
                .filter(|&i| {
                    let b = b_nbox(i);
                    let p0 = b_npt(p_start(&cell[i]));
                    let p1 = b_npt(p_end(&cell[i]));
                    if !(b.0 <= 0.22
                        && b.1 <= 0.14
                        && b.2 >= 0.78
                        && b.3 >= 0.72
                        && p0[1] >= 0.68
                        && p1[1] >= 0.68
                        && (p0[0] - p1[0]).abs() >= 0.42)
                    {
                        return false;
                    }
                    let mut lw_min = f64::INFINITY;
                    let mut lw_max = f64::NEG_INFINITY;
                    let mut top_min = f64::INFINITY;
                    let mut top_max = f64::NEG_INFINITY;
                    let mut rw_min = f64::INFINITY;
                    let mut rw_max = f64::NEG_INFINITY;
                    for &idx in &cell[i].indices {
                        if strokes[idx].kind == Kind::Extra {
                            continue;
                        }
                        for p in &strokes[idx].pts {
                            let np = b_npt([p[0], height_mm - p[1]]);
                            if np[0] <= b.0 + 0.24 {
                                lw_min = lw_min.min(np[1]);
                                lw_max = lw_max.max(np[1]);
                            }
                            if np[1] <= b.1 + 0.16 {
                                top_min = top_min.min(np[0]);
                                top_max = top_max.max(np[0]);
                            }
                            if np[0] >= b.2 - 0.24 {
                                rw_min = rw_min.min(np[1]);
                                rw_max = rw_max.max(np[1]);
                            }
                        }
                    }
                    lw_min.is_finite()
                        && lw_max - lw_min >= 0.56
                        && top_min.is_finite()
                        && top_max - top_min >= 0.42
                        && rw_min.is_finite()
                        && rw_max - rw_min >= 0.56
                })
                .collect();
            if arches.len() == 1 {
                let arch = arches[0];
                let ab = b_nbox(arch);
                let bars: Vec<usize> = box_ids.iter().copied().filter(|&i| i != arch).collect();
                if let Some((ih, bot)) = check_rung_and_bot(bars, ab.0, ab.2, 0.32, 0.68) {
                    return Some(vec![arch, ih, bot]);
                }
            }

            // Form D: fused `⊐` `[lv, hz_bot, ih]` (leaves 2-stroke `[hz, bot]` batches
            // with flat bottom seal to `Rule 0b` Form A on standard `>= 2.0` `日` cells).
            let lvs: Vec<(usize, bool)> = box_ids
                .iter()
                .copied()
                .filter_map(|i| classify_lv(i).map(|is_pie| (i, is_pie)))
                .collect();
            if lvs.len() != 1 {
                return None;
            }
            let (lv, is_pie_lv) = lvs[0];
            let lvb = b_nbox(lv);
            let rem: Vec<usize> = box_ids.iter().copied().filter(|&i| i != lv).collect();
            let rung_y = if is_pie_lv {
                (0.44, 0.74)
            } else {
                (0.32, 0.68)
            };
            let rw_min_span = if is_pie_lv { 0.48 } else { 0.58 };
            let hz_max_x0 = if is_pie_lv { 0.46 } else { lvb.2 + 0.24 };
            let hzbs: Vec<usize> = rem
                .iter()
                .copied()
                .filter(|&i| {
                    let primary_cnt = cell[i]
                        .indices
                        .iter()
                        .filter(|&&idx| strokes[idx].kind != Kind::Extra)
                        .count();
                    if !has_top_pie && !is_pie_lv && bw >= 2.0 && bh >= 2.0 && primary_cnt >= 2 {
                        let has_flat_seal = cell[i].indices.iter().any(|&idx| {
                            if strokes[idx].kind == Kind::Extra {
                                return false;
                            }
                            let (sl, st, sr, sb) = stroke_box_down(&strokes[idx], height_mm);
                            (sr - sl) >= 0.55 * bw && (sb - st) <= 0.25 * bh && st >= bt + 0.72 * bh
                        });
                        if has_flat_seal {
                            return false;
                        }
                    }
                    let b = b_nbox(i);
                    let top_ok = if is_pie_lv {
                        (0.14..=0.42).contains(&b.1)
                    } else {
                        b.1 <= 0.18
                    };
                    let p1 = b_npt(p_end(&cell[i]));
                    let box_w = b.2 - b.0;
                    if !(top_ok
                        && b.0 >= lvb.0 - 0.18
                        && b.0 <= hz_max_x0
                        && b.2 >= 0.72
                        && b.3 >= 0.80
                        && box_w >= 0.42
                        && p1[0] <= b.0 + 0.42 * box_w
                        && p1[1] >= 0.74)
                    {
                        return false;
                    }
                    let mut t_min_x = f64::INFINITY;
                    let mut t_max_x = f64::NEG_INFINITY;
                    let mut r_min_y = f64::INFINITY;
                    let mut r_max_y = f64::NEG_INFINITY;
                    let mut b_min_x = f64::INFINITY;
                    let mut b_max_x = f64::NEG_INFINITY;
                    for &idx in &cell[i].indices {
                        if strokes[idx].kind == Kind::Extra {
                            continue;
                        }
                        for p in &strokes[idx].pts {
                            let np = b_npt([p[0], height_mm - p[1]]);
                            if np[1] <= b.1 + 0.18 {
                                t_min_x = t_min_x.min(np[0]);
                                t_max_x = t_max_x.max(np[0]);
                            }
                            if np[0] >= b.2 - 0.22 * box_w {
                                r_min_y = r_min_y.min(np[1]);
                                r_max_y = r_max_y.max(np[1]);
                            }
                            if np[1] >= b.3 - 0.14 {
                                b_min_x = b_min_x.min(np[0]);
                                b_max_x = b_max_x.max(np[0]);
                            }
                        }
                    }
                    t_min_x.is_finite()
                        && t_max_x - t_min_x >= 0.34
                        && r_min_y.is_finite()
                        && r_max_y - r_min_y >= rw_min_span
                        && b_min_x.is_finite()
                        && b_max_x - b_min_x >= 0.34
                })
                .collect();
            if hzbs.len() != 1 {
                return None;
            }
            let hzb_id = hzbs[0];
            let hzb = b_nbox(hzb_id);
            let ih_ids: Vec<usize> = rem.into_iter().filter(|&i| i != hzb_id).collect();
            if ih_ids.len() == 1
                && check_one_rung(ih_ids[0], lvb.0.min(hzb.0), hzb.2, rung_y.0, rung_y.1).is_some()
            {
                return Some(vec![lv, hzb_id, ih_ids[0]]);
            }
        }
        None
    };

    let mut seq = if (3..=5).contains(&core_ids.len()) {
        match_ri_box(&core_ids, true, false)
    } else {
        None
    };

    if seq.is_none() && (4..=6).contains(&core_ids.len()) && ch >= 0.85 * cw {
        let nbox = |i: usize| -> (f64, f64, f64, f64) {
            let b = &cell[i];
            (
                (b.left - c_left) / cw,
                (b.top - c_top) / ch,
                (b.right - c_left) / cw,
                (b.bottom - c_top) / ch,
            )
        };
        let npt = |p: [f64; 2]| -> [f64; 2] { [(p[0] - c_left) / cw, (p[1] - c_top) / ch] };
        let endpoints = |i: usize| -> ([f64; 2], [f64; 2]) {
            let p0 = npt(p_start(&cell[i]));
            let p1 = npt(p_end(&cell[i]));
            if p0[1] <= p1[1] { (p0, p1) } else { (p1, p0) }
        };
        let mut matches = Vec::new();
        for &tp in &core_ids {
            let tb = nbox(tp);
            let (t, botp) = endpoints(tp);
            if !(tb.1 <= 0.08
                && (0.12..=0.40).contains(&(tb.3 - tb.1))
                && (tb.2 - tb.0) <= 0.50
                && tb.0 >= 0.04
                && tb.2 <= 0.72
                && botp[1] >= t[1] + 0.10
                && t[0] >= botp[0] + 0.04)
            {
                continue;
            }
            let rem_box: Vec<usize> = core_ids.iter().copied().filter(|&i| i != tp).collect();
            let box_top_norm = rem_box
                .iter()
                .map(|&i| nbox(i).1)
                .fold(f64::INFINITY, f64::min);
            if !(box_top_norm.is_finite()
                && (0.14..=0.42).contains(&box_top_norm)
                && tb.3 <= box_top_norm + 0.14)
            {
                continue;
            }
            if let Some(box_seq) = match_ri_box(&rem_box, false, true) {
                let mut full = Vec::with_capacity(1 + box_seq.len());
                full.push(tp);
                full.extend(box_seq);
                matches.push(full);
            }
        }
        if matches.len() == 1 {
            seq = matches.pop();
        }
    }

    let mut seq = seq?;
    for &st_id in &stub_ids {
        insert_stub_after_nearest_core(cell, &mut seq, st_id);
    }
    Some(seq)
}

// 0a-26. `止` / `止字旁` / `正` / `正字旁` / `龰` / `疋` / `足` 下半构件笔顺。
// - Form A (`4` core strokes): `[stem, rb, lv, bot]` (`止` / `止字旁` / `足` 下半 / `足字旁` 下半 / `龰`)
// - Form B (`5` core strokes): `[tb, stem, rb, lv, bot]` (`正` / `正字旁` / `疋` / `是` 下部 / `定` 内芯 / `歪` 下部 / `整` 下部)
// Supports at most 1 tight adjacent micro-stub (`<= 0.14*cw × 0.08*ch`). All comparisons use positive `&&` finite guards.
fn try_rule_0a26_zhi(
    cell: &[BatchBox],
    strokes: &[Stroke],
    height_mm: f64,
    depth: usize,
) -> Option<Vec<usize>> {
    if !(depth < 6 && (4..=6).contains(&cell.len())) {
        return None;
    }
    let mut c_left = f64::INFINITY;
    let mut c_top = f64::INFINITY;
    let mut c_right = f64::NEG_INFINITY;
    let mut c_bottom = f64::NEG_INFINITY;
    for b in cell {
        c_left = c_left.min(b.left);
        c_top = c_top.min(b.top);
        c_right = c_right.max(b.right);
        c_bottom = c_bottom.max(b.bottom);
    }
    let cw = c_right - c_left;
    let ch = c_bottom - c_top;
    let all_centerline = cell.iter().all(|b| {
        b.indices
            .iter()
            .any(|&i| strokes[i].kind == Kind::Centerline)
    });
    if !(all_centerline
        && c_left.is_finite()
        && c_top.is_finite()
        && c_right.is_finite()
        && c_bottom.is_finite()
        && cw.is_finite()
        && ch.is_finite()
        && cw >= 1.30
        && ch >= 1.30
        && ch >= 0.30 * cw
        && ch <= 2.40 * cw)
    {
        return None;
    }
    let p_start = |b: &BatchBox| -> [f64; 2] {
        let idx = b
            .indices
            .iter()
            .copied()
            .find(|&i| strokes[i].kind != Kind::Extra)
            .unwrap_or(b.indices[0]);
        let p = strokes[idx].pts[0];
        [p[0], height_mm - p[1]]
    };
    let p_end = |b: &BatchBox| -> [f64; 2] {
        let idx = b
            .indices
            .iter()
            .copied()
            .rfind(|&i| strokes[i].kind != Kind::Extra)
            .unwrap_or(*b.indices.last().unwrap());
        let p = *strokes[idx].pts.last().unwrap();
        [p[0], height_mm - p[1]]
    };
    let mut stub_ids = Vec::new();
    let mut core_ids = Vec::new();
    for (i, b) in cell.iter().enumerate() {
        if b.w() <= 0.14 * cw && b.h() <= 0.08 * ch {
            stub_ids.push(i);
        } else {
            core_ids.push(i);
        }
    }
    let stub_ok = stub_ids.len() <= 1
        && (4..=5).contains(&core_ids.len())
        && stub_ids.iter().all(|&st| {
            let sb = &cell[st];
            core_ids.iter().any(|&ci| {
                let cb = &cell[ci];
                sb.left <= cb.right + 0.10 * cw
                    && sb.right >= cb.left - 0.10 * cw
                    && sb.top <= cb.bottom + 0.09 * ch
                    && sb.bottom >= cb.top - 0.09 * ch
            })
        });
    if !stub_ok {
        return None;
    }

    let nbox = |i: usize| -> (f64, f64, f64, f64) {
        let b = &cell[i];
        (
            (b.left - c_left) / cw,
            (b.top - c_top) / ch,
            (b.right - c_left) / cw,
            (b.bottom - c_top) / ch,
        )
    };
    let npt = |p: [f64; 2]| -> [f64; 2] { [(p[0] - c_left) / cw, (p[1] - c_top) / ch] };
    let is_finite_box = |b: (f64, f64, f64, f64)| {
        b.0.is_finite() && b.1.is_finite() && b.2.is_finite() && b.3.is_finite()
    };
    let is_finite_pt = |p: [f64; 2]| p[0].is_finite() && p[1].is_finite();

    let is_form_b = core_ids.len() == 5;
    let tb_cands: Vec<Option<usize>> = if is_form_b {
        core_ids.iter().copied().map(Some).collect()
    } else {
        vec![None]
    };
    let mut matches: Vec<Vec<usize>> = Vec::new();
    for tb_opt in tb_cands {
        let tbb_opt = if let Some(tb) = tb_opt {
            let tbb = nbox(tb);
            let tb_w = tbb.2 - tbb.0;
            let tb_h = tbb.3 - tbb.1;
            let tb_p0 = npt(p_start(&cell[tb]));
            let tb_p1 = npt(p_end(&cell[tb]));
            if !(is_finite_box(tbb)
                && is_finite_pt(tb_p0)
                && is_finite_pt(tb_p1)
                && tbb.1 <= 0.10
                && tbb.3 <= 0.22
                && tb_w >= 0.42
                && tb_h <= 0.16
                && tb_p1[0] >= tb_p0[0] + 0.36
                && (tb_p1[1] - tb_p0[1]).abs() <= 0.32 * (tb_p1[0] - tb_p0[0]))
            {
                continue;
            }
            Some(tbb)
        } else {
            None
        };

        for &st in &core_ids {
            if Some(st) == tb_opt {
                continue;
            }
            let sb = nbox(st);
            let sw = sb.2 - sb.0;
            let sh = sb.3 - sb.1;
            let scx = 0.5 * (sb.0 + sb.2);
            let st_p0 = npt(p_start(&cell[st]));
            let st_p1 = npt(p_end(&cell[st]));
            let st_anchor_ok = if let Some(tbb) = tbb_opt {
                sb.1 >= tbb.1 - 0.03
                    && sb.1 <= tbb.3 + 0.12
                    && tbb.0 <= sb.0 - 0.04
                    && tbb.2 >= sb.2 + 0.16
            } else {
                sb.1 <= 0.14
            };
            if !(is_finite_box(sb)
                && is_finite_pt(st_p0)
                && is_finite_pt(st_p1)
                && sh >= 0.48
                && sw <= 0.20
                && sw <= 0.36 * sh
                && (0.28..=0.72).contains(&scx)
                && st_p1[1] >= st_p0[1] + 0.42
                && (st_p1[0] - st_p0[0]).abs() <= 0.35 * (st_p1[1] - st_p0[1])
                && st_anchor_ok)
            {
                continue;
            }

            for &rb in &core_ids {
                if rb == st || Some(rb) == tb_opt {
                    continue;
                }
                let rbb = nbox(rb);
                let rb_w = rbb.2 - rbb.0;
                let rb_h = rbb.3 - rbb.1;
                let rb_cy = 0.5 * (rbb.1 + rbb.3);
                let rb_p0 = npt(p_start(&cell[rb]));
                let rb_p1 = npt(p_end(&cell[rb]));
                let rb_below_tb = tbb_opt.is_none_or(|tbb| rbb.1 >= tbb.3 + 0.08);
                if !(is_finite_box(rbb)
                    && is_finite_pt(rb_p0)
                    && is_finite_pt(rb_p1)
                    && (0.14..=0.56).contains(&rb_w)
                    && rb_h <= 0.16
                    && rb_h <= 0.48 * rb_w
                    && rbb.0 >= sb.0 - 0.05
                    && rbb.0 <= sb.2 + 0.14
                    && rbb.2 >= sb.2 + 0.12
                    && rb_cy >= sb.1 + 0.16 * sh
                    && rb_cy <= sb.3 - 0.14 * sh
                    && rb_p1[0] >= rb_p0[0] + 0.12
                    && (rb_p1[1] - rb_p0[1]).abs() <= 0.38 * (rb_p1[0] - rb_p0[0])
                    && rb_below_tb)
                {
                    continue;
                }

                for &lv in &core_ids {
                    if lv == st || lv == rb || Some(lv) == tb_opt {
                        continue;
                    }
                    let lvb = nbox(lv);
                    let lw = lvb.2 - lvb.0;
                    let lh = lvb.3 - lvb.1;
                    let lv_p0 = npt(p_start(&cell[lv]));
                    let lv_p1 = npt(p_end(&cell[lv]));
                    if !(is_finite_box(lvb) && is_finite_pt(lv_p0) && is_finite_pt(lv_p1)) {
                        continue;
                    }

                    let mut bot_iter = core_ids
                        .iter()
                        .copied()
                        .filter(|&i| i != st && i != rb && i != lv && Some(i) != tb_opt);
                    let (Some(bot), None) = (bot_iter.next(), bot_iter.next()) else {
                        continue;
                    };
                    let botb = nbox(bot);
                    let bw = botb.2 - botb.0;
                    let bh = botb.3 - botb.1;
                    let bot_p0 = npt(p_start(&cell[bot]));
                    let bot_p1 = npt(p_end(&cell[bot]));
                    if !(is_finite_box(botb) && is_finite_pt(bot_p0) && is_finite_pt(bot_p1)) {
                        continue;
                    }

                    let is_bar_family = lvb.2 <= sb.0 + 0.05
                        && lvb.0 <= scx - 0.14
                        && lw <= 0.22
                        && lh >= 0.24
                        && lvb.1 >= sb.1 + 0.08 * sh
                        && lvb.1 <= sb.3 - 0.12 * sh
                        && lvb.3 >= sb.3 - 0.12
                        && lv_p1[1] >= lv_p0[1] + 0.20
                        && (lv_p1[0] - lv_p0[0]).abs() <= 0.55 * (lv_p1[1] - lv_p0[1])
                        && botb.0 <= lvb.0 + 0.06
                        && botb.2 >= sb.2 + 0.12
                        && bw >= 0.62
                        && botb.3 >= 0.88
                        && botb.1 >= sb.1 + 0.45 * sh
                        && rbb.3 <= botb.1 + 0.06
                        && sb.3 <= botb.3 + 0.04
                        && lvb.3 <= botb.3 + 0.05
                        && bot_p1[0] >= bot_p0[0] + 0.52
                        && ((bh <= 0.18
                            && (bot_p1[1] - bot_p0[1]).abs() <= 0.24 * (bot_p1[0] - bot_p0[0]))
                            || (bh <= 0.36 && bot_p1[1] <= bot_p0[1] - 0.05));

                    let is_na_family = lvb.0 <= 0.14
                        && lvb.2 <= sb.0 + 0.06
                        && (0.12..=0.46).contains(&lw)
                        && lh >= 0.28
                        && lvb.1 >= sb.1 + 0.08 * sh
                        && lvb.1 <= sb.3 - 0.08 * sh
                        && lvb.3 >= 0.82
                        && lv_p1[1] >= lv_p0[1] + 0.24
                        && lv_p0[0] >= lv_p1[0] + 0.10
                        && botb.0 >= lvb.0 + 0.04
                        && botb.0 <= lvb.2 + 0.12
                        && botb.0 <= sb.0 - 0.03
                        && botb.2 >= 0.88
                        && bw >= 0.55
                        && bh <= 0.52
                        && botb.3 >= 0.86
                        && rbb.3 <= botb.3 - 0.08
                        && sb.3 >= botb.1 - 0.06
                        && sb.3 <= botb.3 + 0.04
                        && bot_p1[0] >= bot_p0[0] + 0.48
                        && bot_p1[1] >= bot_p0[1] + 0.12;

                    if is_bar_family || is_na_family {
                        let mut cand = Vec::with_capacity(core_ids.len());
                        if let Some(tb) = tb_opt {
                            cand.push(tb);
                        }
                        cand.extend([st, rb, lv, bot]);
                        matches.push(cand);
                    }
                }
            }
        }
    }

    if matches.len() != 1 {
        return None;
    }
    let mut seq = matches.pop()?;
    for &st_id in &stub_ids {
        insert_stub_after_nearest_core(cell, &mut seq, st_id);
    }
    Some(seq)
}

// 0a-27. `田` / `由` / `甲` / `申` (`GF0023-2020`).
// - Form A (`5` core strokes: `lv, hz, bot, ih, iv`): `[lv, hz, ih, iv, bot]` (`田`/`由`) or `[lv, hz, ih, bot, iv]` (`甲`/`申`, protruding-bottom `iv`).
// - Form B (`4` core strokes, fused `hz_bot`): `[lv, hz_bot, ih, iv]` (never places `bot` ahead of `hz`).
// - Form C (`4` core strokes, fused `arch` = `lv+hz`): `[arch, ih, iv, bot]` (`田`/`由`) or `[arch, ih, bot, iv]` (`甲`/`申`).
// - Form E (`3` core strokes, fused closed `frame`): `[frame, ih, iv]`.
// Supports at most `1` tight adjacent micro-stub (`<= 0.14*cw × 0.08*ch`).
// All comparisons use positive `&&` finite guards and `Kind::Extra`-filtered Y-down scans.
fn try_rule_0a27_tian(
    cell: &[BatchBox],
    strokes: &[Stroke],
    height_mm: f64,
    depth: usize,
) -> Option<Vec<usize>> {
    if !(depth < 6 && (3..=6).contains(&cell.len())) {
        return None;
    }
    let mut c_left = f64::INFINITY;
    let mut c_top = f64::INFINITY;
    let mut c_right = f64::NEG_INFINITY;
    let mut c_bottom = f64::NEG_INFINITY;
    for b in cell {
        c_left = c_left.min(b.left);
        c_top = c_top.min(b.top);
        c_right = c_right.max(b.right);
        c_bottom = c_bottom.max(b.bottom);
    }
    let cw = c_right - c_left;
    let ch = c_bottom - c_top;
    let all_centerline = cell.iter().all(|b| {
        b.indices
            .iter()
            .any(|&i| strokes[i].kind == Kind::Centerline)
    });
    if !(all_centerline
        && c_left.is_finite()
        && c_top.is_finite()
        && c_right.is_finite()
        && c_bottom.is_finite()
        && cw.is_finite()
        && ch.is_finite()
        && cw >= 1.30
        && ch >= 1.30
        && ch >= 0.35 * cw
        && ch <= 2.40 * cw)
    {
        return None;
    }
    let mut stub_ids = Vec::new();
    let mut core_ids = Vec::new();
    for (i, b) in cell.iter().enumerate() {
        if b.w() <= 0.14 * cw && b.h() <= 0.08 * ch {
            stub_ids.push(i);
        } else {
            core_ids.push(i);
        }
    }
    let stub_ok = stub_ids.len() <= 1
        && (3..=5).contains(&core_ids.len())
        && stub_ids.iter().all(|&st| {
            let sb = &cell[st];
            core_ids.iter().any(|&ci| {
                let cb = &cell[ci];
                sb.left <= cb.right + 0.10 * cw
                    && sb.right >= cb.left - 0.10 * cw
                    && sb.top <= cb.bottom + 0.09 * ch
                    && sb.bottom >= cb.top - 0.09 * ch
            })
        });
    if !stub_ok {
        return None;
    }

    let nbox = |i: usize| -> (f64, f64, f64, f64) {
        let b = &cell[i];
        (
            (b.left - c_left) / cw,
            (b.top - c_top) / ch,
            (b.right - c_left) / cw,
            (b.bottom - c_top) / ch,
        )
    };
    let is_finite_box = |b: (f64, f64, f64, f64)| {
        b.0.is_finite() && b.1.is_finite() && b.2.is_finite() && b.3.is_finite()
    };
    let scan_frame = |fi: usize, fb: (f64, f64, f64, f64)| -> Option<(bool, bool, bool)> {
        let mut saw_pt = false;
        let mut has_ur = false;
        let mut has_lw = false;
        let mut has_bot_mid = false;
        for &si in &cell[fi].indices {
            if strokes[si].kind == Kind::Extra {
                continue;
            }
            for p in &strokes[si].pts {
                let nx = (p[0] - c_left) / cw;
                let ny = (height_mm - p[1] - c_top) / ch;
                if !(nx.is_finite() && ny.is_finite()) {
                    return None;
                }
                saw_pt = true;
                if nx >= fb.2 - 0.18 && ny <= fb.1 + 0.24 {
                    has_ur = true;
                }
                if ny >= fb.1 + 0.22 && ny <= fb.3 - 0.14 && nx <= fb.0 + 0.16 {
                    has_lw = true;
                }
                if ny >= fb.3 - 0.14 && nx >= fb.0 + 0.30 && nx <= fb.2 - 0.30 {
                    has_bot_mid = true;
                }
            }
        }
        if saw_pt {
            Some((has_ur, has_lw, has_bot_mid))
        } else {
            None
        }
    };

    let mut matches: Vec<Vec<usize>> = Vec::new();
    for &iv in &core_ids {
        let ivb = nbox(iv);
        let ivw = ivb.2 - ivb.0;
        let ivh = ivb.3 - ivb.1;
        let ivcx = 0.5 * (ivb.0 + ivb.2);
        if !(is_finite_box(ivb) && ivw <= 0.16 && ivh >= 0.48 && (0.34..=0.66).contains(&ivcx)) {
            continue;
        }
        for &ih in &core_ids {
            if ih == iv {
                continue;
            }
            let ihb = nbox(ih);
            let ihw = ihb.2 - ihb.0;
            let ihh = ihb.3 - ihb.1;
            let ihcy = 0.5 * (ihb.1 + ihb.3);
            if !(is_finite_box(ihb)
                && ihw >= 0.45
                && ihh <= 0.16
                && ihb.0 <= ivcx - 0.12
                && ihb.2 >= ivcx + 0.12
                && ihcy >= ivb.1 + 0.15 * ivh
                && ihcy <= ivb.3 - 0.15 * ivh)
            {
                continue;
            }
            let rem: Vec<usize> = core_ids
                .iter()
                .copied()
                .filter(|&i| i != iv && i != ih)
                .collect();
            match rem.len() {
                3 => {
                    // Form A: `lv` + `hz` + `bot`.
                    for &bot in &rem {
                        let botb = nbox(bot);
                        let botw = botb.2 - botb.0;
                        let both = botb.3 - botb.1;
                        if !(is_finite_box(botb)
                            && botw >= 0.50
                            && both <= 0.18
                            && botb.1 >= ihb.3 + 0.08
                            && botb.0 <= ivcx - 0.12
                            && botb.2 >= ivcx + 0.12)
                        {
                            continue;
                        }
                        for &lv in &rem {
                            if lv == bot {
                                continue;
                            }
                            let lvb = nbox(lv);
                            let lvw = lvb.2 - lvb.0;
                            let lvh = lvb.3 - lvb.1;
                            let Some(&hz) = rem.iter().find(|&&i| i != bot && i != lv) else {
                                continue;
                            };
                            let hzb = nbox(hz);
                            if !(is_finite_box(lvb)
                                && is_finite_box(hzb)
                                && lvw <= 0.22
                                && lvh >= 0.40
                                && lvb.0 <= 0.22
                                && lvb.3 >= botb.1 - 0.12
                                && lvb.1 <= ihb.1 - 0.06
                                && hzb.2 >= 0.78
                                && hzb.0 <= lvb.2 + 0.14
                                && hzb.3 - hzb.1 >= 0.40
                                && hzb.1 <= ihb.1 - 0.06
                                && hzb.3 >= botb.1 - 0.16
                                && hzb.3 <= botb.3 + 0.14
                                && botb.3 >= hzb.3 - 0.08
                                && botb.2 >= hzb.2 - 0.24
                                && ihb.0 >= lvb.0 - 0.06
                                && ihb.2 <= hzb.2 + 0.06
                                && ivcx >= lvb.2 + 0.12
                                && ivcx <= hzb.2 - 0.12
                                && ivb.1 <= hzb.1 + 0.16
                                && ivb.3 >= botb.1 - 0.12)
                            {
                                continue;
                            }
                            if !scan_frame(hz, hzb)
                                .is_some_and(|(has_ur, has_lw, _)| has_ur && !has_lw)
                            {
                                continue;
                            }
                            let prot_bot = ivb.3 >= botb.3 + 0.12;
                            let seq = if prot_bot {
                                vec![lv, hz, ih, bot, iv]
                            } else {
                                vec![lv, hz, ih, iv, bot]
                            };
                            matches.push(seq);
                        }
                    }
                }
                2 => {
                    // Form B (`lv` + fused `hz_bot`) or Form C (fused `arch` + `bot`).
                    for &first in &rem {
                        let Some(&second) = rem.iter().find(|&&i| i != first) else {
                            continue;
                        };
                        let fb = nbox(first);
                        let sb = nbox(second);
                        if !(is_finite_box(fb) && is_finite_box(sb)) {
                            continue;
                        }
                        // Form B: `first = lv`, `second = hz_bot`.
                        if fb.2 - fb.0 <= 0.22
                            && fb.3 - fb.1 >= 0.40
                            && fb.0 <= 0.22
                            && fb.1 <= ihb.1 - 0.06
                            && fb.3 >= sb.3 - 0.14
                            && sb.2 >= 0.78
                            && sb.0 <= fb.2 + 0.14
                            && sb.3 - sb.1 >= 0.48
                            && sb.1 <= ihb.1 - 0.06
                            && sb.3 >= ihb.3 + 0.08
                            && ihb.0 >= fb.0 - 0.06
                            && ihb.2 <= sb.2 + 0.06
                            && ivcx >= fb.2 + 0.12
                            && ivcx <= sb.2 - 0.12
                            && ivb.1 <= sb.1 + 0.16
                            && ivb.3 >= sb.3 - 0.16
                            && scan_frame(second, sb) == Some((true, false, true))
                        {
                            matches.push(vec![first, second, ih, iv]);
                        }
                        // Form C: `first = arch (lv+hz)`, `second = bot`.
                        if fb.0 <= 0.22
                            && fb.2 >= 0.78
                            && fb.3 - fb.1 >= 0.45
                            && fb.1 <= ihb.1 - 0.06
                            && sb.2 - sb.0 >= 0.50
                            && sb.3 - sb.1 <= 0.18
                            && sb.1 >= ihb.3 + 0.08
                            && sb.0 <= ivcx - 0.12
                            && sb.2 >= ivcx + 0.12
                            && sb.3 >= fb.3 - 0.08
                            && fb.3 >= sb.1 - 0.16
                            && fb.3 <= sb.3 + 0.14
                            && ihb.0 >= fb.0 - 0.06
                            && ihb.2 <= fb.2 + 0.06
                            && ivcx >= fb.0 + 0.22
                            && ivcx <= fb.2 - 0.12
                            && ivb.1 <= fb.1 + 0.16
                            && ivb.3 >= sb.1 - 0.12
                            && scan_frame(first, fb) == Some((true, true, false))
                        {
                            let prot_bot = ivb.3 >= sb.3 + 0.12;
                            let seq = if prot_bot {
                                vec![first, ih, second, iv]
                            } else {
                                vec![first, ih, iv, second]
                            };
                            matches.push(seq);
                        }
                    }
                }
                1 => {
                    // Form E: single fused closed `frame` (`lv+hz+bot`).
                    let frame = rem[0];
                    let fb = nbox(frame);
                    if is_finite_box(fb)
                        && fb.0 <= 0.22
                        && fb.2 >= 0.78
                        && fb.3 - fb.1 >= 0.48
                        && fb.1 <= ihb.1 - 0.06
                        && fb.3 >= ihb.3 + 0.08
                        && ihb.0 >= fb.0 - 0.06
                        && ihb.2 <= fb.2 + 0.06
                        && ivcx >= fb.0 + 0.22
                        && ivcx <= fb.2 - 0.12
                        && ivb.1 <= fb.1 + 0.16
                        && ivb.3 >= fb.3 - 0.16
                        && scan_frame(frame, fb) == Some((true, true, true))
                    {
                        matches.push(vec![frame, ih, iv]);
                    }
                }
                _ => {}
            }
        }
    }

    if matches.len() != 1 {
        return None;
    }
    let mut seq = matches.pop()?;
    for &st_id in &stub_ids {
        insert_stub_after_nearest_core(cell, &mut seq, st_id);
    }
    Some(seq)
}

// 0a-28. `隹` / `隹字构件` (`GF0023-2020`: `撇 -> 左竖 -> 点 -> 横 -> 横 -> 横 -> 中竖 -> 底横`, `32411121`).
// - Form A (`7` core strokes, `td` fused into top of `cv`): `[lp, lv, h1, h2, h3, cv, h4]`.
// - Form B (`8` core strokes, separate `td`): `[lp, lv, td, h1, h2, h3, cv, h4]`.
// - Form C (`6` core strokes, fused `ren` = `lp+lv` and `td` fused into `cv`): `[ren, h1, h2, h3, cv, h4]`.
// - Form D (`7` core strokes, fused `ren` and separate `td`): `[ren, td, h1, h2, h3, cv, h4]`.
// Form E (`groups()`-fused `lv_h2`) leaves only 3 separate rungs and is deterministically bypassed
// so `h2` is never emitted ahead of `h1`. Supports at most `1` tight adjacent micro-stub
// (`<= 0.12*cw × 0.06*ch`). All comparisons use positive `&&` finite guards and `Kind::Extra`-filtered Y-down scans.
fn try_rule_0a28_zhui(
    cell: &[BatchBox],
    strokes: &[Stroke],
    height_mm: f64,
    depth: usize,
) -> Option<Vec<usize>> {
    if !(depth < 6 && (6..=9).contains(&cell.len())) {
        return None;
    }
    let mut c_left = f64::INFINITY;
    let mut c_top = f64::INFINITY;
    let mut c_right = f64::NEG_INFINITY;
    let mut c_bottom = f64::NEG_INFINITY;
    for b in cell {
        c_left = c_left.min(b.left);
        c_top = c_top.min(b.top);
        c_right = c_right.max(b.right);
        c_bottom = c_bottom.max(b.bottom);
    }
    let cw = c_right - c_left;
    let ch = c_bottom - c_top;
    let all_centerline = cell.iter().all(|b| {
        b.indices
            .iter()
            .any(|&i| strokes[i].kind == Kind::Centerline)
    });
    if !(all_centerline
        && c_left.is_finite()
        && c_top.is_finite()
        && c_right.is_finite()
        && c_bottom.is_finite()
        && cw.is_finite()
        && ch.is_finite()
        && cw >= 1.50
        && ch >= 1.50
        && ch >= 0.40 * cw
        && ch <= 2.40 * cw)
    {
        return None;
    }
    let mut stub_ids = Vec::new();
    let mut core_ids = Vec::new();
    for (i, b) in cell.iter().enumerate() {
        if b.w() <= 0.12 * cw && b.h() <= 0.06 * ch {
            stub_ids.push(i);
        } else {
            core_ids.push(i);
        }
    }
    let stub_ok = stub_ids.len() <= 1
        && (6..=8).contains(&core_ids.len())
        && stub_ids.iter().all(|&st| {
            let sb = &cell[st];
            core_ids.iter().any(|&ci| {
                let cb = &cell[ci];
                sb.left <= cb.right + 0.10 * cw
                    && sb.right >= cb.left - 0.10 * cw
                    && sb.top <= cb.bottom + 0.09 * ch
                    && sb.bottom >= cb.top - 0.09 * ch
            })
        });
    if !stub_ok {
        return None;
    }

    let nbox = |i: usize| -> (f64, f64, f64, f64) {
        let b = &cell[i];
        (
            (b.left - c_left) / cw,
            (b.top - c_top) / ch,
            (b.right - c_left) / cw,
            (b.bottom - c_top) / ch,
        )
    };
    let is_finite_box = |b: (f64, f64, f64, f64)| {
        b.0.is_finite() && b.1.is_finite() && b.2.is_finite() && b.3.is_finite()
    };
    let nends = |i: usize| -> Option<([f64; 2], [f64; 2])> {
        let first_si = cell[i]
            .indices
            .iter()
            .copied()
            .find(|&si| strokes[si].kind != Kind::Extra)?;
        let last_si = cell[i]
            .indices
            .iter()
            .copied()
            .rfind(|&si| strokes[si].kind != Kind::Extra)?;
        let p0 = *strokes[first_si].pts.first()?;
        let p1 = *strokes[last_si].pts.last()?;
        let n0 = [(p0[0] - c_left) / cw, (height_mm - p0[1] - c_top) / ch];
        let n1 = [(p1[0] - c_left) / cw, (height_mm - p1[1] - c_top) / ch];
        if n0[0].is_finite() && n0[1].is_finite() && n1[0].is_finite() && n1[1].is_finite() {
            Some((n0, n1))
        } else {
            None
        }
    };
    let has_low_stem_near = |i: usize, min_ny: f64, target_nx: f64| -> bool {
        let mut found = false;
        for &si in &cell[i].indices {
            if strokes[si].kind == Kind::Extra {
                continue;
            }
            for p in &strokes[si].pts {
                let nx = (p[0] - c_left) / cw;
                let ny = (height_mm - p[1] - c_top) / ch;
                if !(nx.is_finite() && ny.is_finite()) {
                    return false;
                }
                if ny >= min_ny && (nx - target_nx).abs() <= 0.14 {
                    found = true;
                }
            }
        }
        found
    };

    let mut matches: Vec<Vec<usize>> = Vec::new();
    for &cv in &core_ids {
        let cvb = nbox(cv);
        let Some((cv0, cv1)) = nends(cv) else {
            continue;
        };
        let cvw = cvb.2 - cvb.0;
        let cvh = cvb.3 - cvb.1;
        let cvcx = 0.5 * (cvb.0 + cvb.2);
        let cv_dy = cv1[1] - cv0[1];
        let cv_dx = (cv1[0] - cv0[0]).abs();
        if !(is_finite_box(cvb)
            && cvw <= 0.25
            && cvh >= 0.42
            && (0.36..=0.84).contains(&cvcx)
            && cv_dy >= 0.38
            && cv_dx <= 0.36 * cv_dy)
        {
            continue;
        }
        let mut rungs: Vec<usize> = core_ids
            .iter()
            .copied()
            .filter(|&hi| {
                if hi == cv {
                    return false;
                }
                let hb = nbox(hi);
                let Some((h0, h1p)) = nends(hi) else {
                    return false;
                };
                let hw = hb.2 - hb.0;
                let hh = hb.3 - hb.1;
                is_finite_box(hb)
                    && hw >= 0.32
                    && hh <= 0.25
                    && hw >= 1.7 * hh
                    && h1p[0] >= h0[0] + 0.26
                    && hb.0 <= cvcx - 0.08
                    && hb.2 >= cvcx + 0.08
                    && hb.2 >= 0.72
            })
            .collect();
        if rungs.len() != 4 {
            continue;
        }
        rungs.sort_by(|&a, &b| {
            let ba = nbox(a);
            let bb = nbox(b);
            (0.5 * (ba.1 + ba.3)).total_cmp(&(0.5 * (bb.1 + bb.3)))
        });
        let (h1, h2, h3, h4) = (rungs[0], rungs[1], rungs[2], rungs[3]);
        let (b1, b2, b3, b4) = (nbox(h1), nbox(h2), nbox(h3), nbox(h4));
        let y1 = 0.5 * (b1.1 + b1.3);
        let y2 = 0.5 * (b2.1 + b2.3);
        let y3 = 0.5 * (b3.1 + b3.3);
        let y4 = 0.5 * (b4.1 + b4.3);
        if !(b1.3 - b1.1 <= 0.16
            && b3.3 - b3.1 <= 0.16
            && b4.3 - b4.1 <= 0.16
            && b1.1 <= 0.34
            && (0.12..=0.36).contains(&y1)
            && y2 >= y1 + 0.09
            && y3 >= y2 + 0.09
            && y4 >= y3 + 0.09
            && y4 >= 0.72
            && cvb.1 <= b1.3 + 0.05
            && cvb.3 >= b4.1 - 0.08
            && cvb.3 <= b4.3 + 0.08
            && b4.2 >= 0.86
            && b4.2 >= b2.2 - 0.05
            && b4.2 >= b3.2 - 0.05)
        {
            continue;
        }

        let rem: Vec<usize> = core_ids
            .iter()
            .copied()
            .filter(|&i| i != cv && !rungs.contains(&i))
            .collect();
        let is_td = |ti: usize| -> bool {
            let tb = nbox(ti);
            let tw = tb.2 - tb.0;
            let th = tb.3 - tb.1;
            let tcx = 0.5 * (tb.0 + tb.2);
            is_finite_box(tb)
                && nends(ti).is_some()
                && tw <= 0.24
                && th <= 0.30
                && tb.1 <= b1.1 - 0.04
                && tb.3 <= b1.3 + 0.06
                && (tcx - cvcx).abs() <= 0.18
                && cvb.1 >= b1.1 - 0.06
        };
        let is_lp_lv = |lp: usize, lv: usize| -> bool {
            let lpb = nbox(lp);
            let lvb = nbox(lv);
            let (Some((lp0, lp1)), Some((lv0, lv1))) = (nends(lp), nends(lv)) else {
                return false;
            };
            let (lpt, lpbot) = if lp0[1] <= lp1[1] {
                (lp0, lp1)
            } else {
                (lp1, lp0)
            };
            let lvw = lvb.2 - lvb.0;
            let lvh = lvb.3 - lvb.1;
            let lv_dy = lv1[1] - lv0[1];
            let lv_dx = (lv1[0] - lv0[0]).abs();
            is_finite_box(lpb)
                && is_finite_box(lvb)
                && lpb.0 <= 0.12
                && lpb.1 <= b1.1 - 0.04
                && lpb.3 >= b1.1 + 0.04
                && lpb.3 <= 0.84
                && lpb.2 >= lvb.0 - 0.04
                && lpb.2 <= cvcx + 0.08
                && lpt[0] >= lpbot[0] + 0.10
                && lvw <= 0.20
                && lvh >= 0.38
                && lvb.0 >= 0.04
                && lvb.2 <= cvcx - 0.10
                && lvb.1 >= lpb.1 + 0.12
                && lvb.1 <= b2.3 + 0.06
                && lvb.3 >= b4.1 - 0.05
                && lv_dy >= 0.34
                && lv_dx <= 0.35 * lv_dy
                && [b1, b2, b3, b4]
                    .iter()
                    .all(|b| b.0 >= lvb.0 - 0.10 && b.0 <= lvb.2 + 0.16)
        };
        let is_ren = |ren: usize| -> bool {
            let rb = nbox(ren);
            let Some((r0, r1)) = nends(ren) else {
                return false;
            };
            let (rt, rbot) = if r0[1] <= r1[1] { (r0, r1) } else { (r1, r0) };
            let rw = rb.2 - rb.0;
            let rh = rb.3 - rb.1;
            is_finite_box(rb)
                && rb.0 <= 0.16
                && rb.1 <= b1.1 - 0.06
                && rb.3 >= b4.1 - 0.05
                && (0.12..=0.42).contains(&rw)
                && rh >= 0.72
                && rb.2 <= cvcx - 0.08
                && b4.0 <= rb.0 + 0.28
                && rt[0] >= rbot[0] + 0.06
                && has_low_stem_near(ren, b3.3, b4.0)
                && [b1, b2, b3, b4]
                    .iter()
                    .all(|b| b.0 >= rb.0 + 0.02 && b.0 <= rb.2 + 0.14)
        };

        match rem.len() {
            1 => {
                // Form C: fused `ren` (`lp+lv`), `td` fused into `cv`.
                let ren = rem[0];
                if is_ren(ren) {
                    matches.push(vec![ren, h1, h2, h3, cv, h4]);
                }
            }
            2 => {
                // Form A: separate `lp` + `lv`; Form D: fused `ren` + separate `td`.
                for (lp, lv) in [(rem[0], rem[1]), (rem[1], rem[0])] {
                    if is_lp_lv(lp, lv) {
                        matches.push(vec![lp, lv, h1, h2, h3, cv, h4]);
                    }
                }
                for (ren, td) in [(rem[0], rem[1]), (rem[1], rem[0])] {
                    if is_ren(ren) && is_td(td) {
                        matches.push(vec![ren, td, h1, h2, h3, cv, h4]);
                    }
                }
            }
            3 => {
                // Form B: separate `lp` + `lv` + `td`.
                for &td in &rem {
                    if !is_td(td) {
                        continue;
                    }
                    let others: Vec<usize> = rem.iter().copied().filter(|&i| i != td).collect();
                    for (lp, lv) in [(others[0], others[1]), (others[1], others[0])] {
                        if is_lp_lv(lp, lv) {
                            matches.push(vec![lp, lv, td, h1, h2, h3, cv, h4]);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    if matches.len() != 1 {
        return None;
    }
    let mut seq = matches.pop()?;
    for &st_id in &stub_ids {
        insert_stub_after_nearest_core(cell, &mut seq, st_id);
    }
    Some(seq)
}

// 0a-29. `艮` / `良` / left-form `良`/`即` (`GF0023-2020`: `[td?, hz|tb+rv, ih1, ih2?, lv, ti, pie+na | dot]`).
// - Full `艮`/`良`: `横折(或横+右竖) -> 内横1 -> [内横2] -> 左竖 -> 提 -> 撇 -> 捺` (with leading `上点` for `良`).
// - Left-form `朗`/`郎`/`即`: drops `撇` and turns `捺` into a downward-right short `点` (`[td?, hz|tb+rv, ih1, ih2?, lv, ti, dot]`).
// Supports `ih2` fused into the bottom of `hz` or `rv` (verified via Y-down `bot_ok`), both L->R and R->L
// traced `提`, and at most `1` tight adjacent micro-stub (`<= 0.12*cw × 0.06*ch`).
fn try_rule_0a29_gen_liang(
    cell: &[BatchBox],
    strokes: &[Stroke],
    height_mm: f64,
    depth: usize,
) -> Option<Vec<usize>> {
    if !(depth < 6 && (5..=10).contains(&cell.len())) {
        return None;
    }
    let mut c_left = f64::INFINITY;
    let mut c_top = f64::INFINITY;
    let mut c_right = f64::NEG_INFINITY;
    let mut c_bottom = f64::NEG_INFINITY;
    for b in cell {
        c_left = c_left.min(b.left);
        c_top = c_top.min(b.top);
        c_right = c_right.max(b.right);
        c_bottom = c_bottom.max(b.bottom);
    }
    let cw = c_right - c_left;
    let ch = c_bottom - c_top;
    let all_centerline = cell.iter().all(|b| {
        b.indices
            .iter()
            .any(|&i| strokes[i].kind == Kind::Centerline)
    });
    if !(all_centerline
        && c_left.is_finite()
        && c_top.is_finite()
        && c_right.is_finite()
        && c_bottom.is_finite()
        && cw.is_finite()
        && ch.is_finite()
        && cw >= 1.50
        && ch >= 1.50
        && ch >= 0.55 * cw
        && ch <= 2.60 * cw)
    {
        return None;
    }

    let mut stub_ids = Vec::new();
    let mut core_ids = Vec::new();
    for (i, b) in cell.iter().enumerate() {
        if b.w() <= 0.12 * cw && b.h() <= 0.06 * ch {
            stub_ids.push(i);
        } else {
            core_ids.push(i);
        }
    }
    let stub_ok = stub_ids.len() <= 1
        && (5..=9).contains(&core_ids.len())
        && stub_ids.iter().all(|&st| {
            let sb = &cell[st];
            core_ids.iter().any(|&ci| {
                let cb = &cell[ci];
                sb.left <= cb.right + 0.10 * cw
                    && sb.right >= cb.left - 0.10 * cw
                    && sb.top <= cb.bottom + 0.09 * ch
                    && sb.bottom >= cb.top - 0.09 * ch
            })
        });
    if !stub_ok {
        return None;
    }

    let nbox = |i: usize| -> (f64, f64, f64, f64) {
        let b = &cell[i];
        (
            (b.left - c_left) / cw,
            (b.top - c_top) / ch,
            (b.right - c_left) / cw,
            (b.bottom - c_top) / ch,
        )
    };
    let is_finite_box = |b: (f64, f64, f64, f64)| {
        b.0.is_finite() && b.1.is_finite() && b.2.is_finite() && b.3.is_finite()
    };
    let nends = |i: usize| -> Option<([f64; 2], [f64; 2])> {
        let first_si = cell[i]
            .indices
            .iter()
            .copied()
            .find(|&si| strokes[si].kind != Kind::Extra)?;
        let last_si = cell[i]
            .indices
            .iter()
            .copied()
            .rfind(|&si| strokes[si].kind != Kind::Extra)?;
        let p0 = *strokes[first_si].pts.first()?;
        let p1 = *strokes[last_si].pts.last()?;
        let n0 = [(p0[0] - c_left) / cw, (height_mm - p0[1] - c_top) / ch];
        let n1 = [(p1[0] - c_left) / cw, (height_mm - p1[1] - c_top) / ch];
        if n0[0].is_finite() && n0[1].is_finite() && n1[0].is_finite() && n1[1].is_finite() {
            Some((n0, n1))
        } else {
            None
        }
    };
    let scan_walls = |i: usize, b: (f64, f64, f64, f64)| -> Option<(bool, bool, bool)> {
        let bw = b.2 - b.0;
        let bh = b.3 - b.1;
        if !(is_finite_box(b) && bw > 0.0 && bh > 0.0) {
            return None;
        }
        let (mut top_min_x, mut top_max_x) = (f64::INFINITY, f64::NEG_INFINITY);
        let (mut rt_min_y, mut rt_max_y) = (f64::INFINITY, f64::NEG_INFINITY);
        let (mut bot_min_x, mut bot_max_x) = (f64::INFINITY, f64::NEG_INFINITY);
        let mut saw = false;
        for &si in &cell[i].indices {
            if strokes[si].kind == Kind::Extra {
                continue;
            }
            for p in &strokes[si].pts {
                let nx = (p[0] - c_left) / cw;
                let ny = (height_mm - p[1] - c_top) / ch;
                if !(nx.is_finite() && ny.is_finite()) {
                    return None;
                }
                saw = true;
                if ny <= b.1 + 0.25 * bh {
                    top_min_x = top_min_x.min(nx);
                    top_max_x = top_max_x.max(nx);
                }
                if nx >= b.2 - 0.25 * bw {
                    rt_min_y = rt_min_y.min(ny);
                    rt_max_y = rt_max_y.max(ny);
                }
                if ny >= b.3 - 0.24 * bh {
                    bot_min_x = bot_min_x.min(nx);
                    bot_max_x = bot_max_x.max(nx);
                }
            }
        }
        if !saw {
            return None;
        }
        let top_ok =
            top_min_x.is_finite() && top_max_x.is_finite() && top_max_x - top_min_x >= 0.55 * bw;
        let rt_ok =
            rt_min_y.is_finite() && rt_max_y.is_finite() && rt_max_y - rt_min_y >= 0.50 * bh;
        let bot_ok =
            bot_min_x.is_finite() && bot_max_x.is_finite() && bot_max_x - bot_min_x >= 0.52 * bw;
        Some((top_ok, rt_ok, bot_ok))
    };

    let mut matches: Vec<Vec<usize>> = Vec::new();
    for &ti in &core_ids {
        let tib = nbox(ti);
        let Some((t0, t1)) = nends(ti) else {
            continue;
        };
        let (tl, tr) = if t0[0] <= t1[0] { (t0, t1) } else { (t1, t0) };
        if !(is_finite_box(tib)
            && tib.0 <= 0.26
            && tib.2 <= 0.85
            && tib.1 >= 0.65
            && tib.3 >= 0.78
            && (tib.3 - tib.1) <= 0.32
            && tr[0] >= tl[0] + 0.26
            && tl[1] >= tr[1] + 0.05
            && tl[1] - tr[1] <= 0.34)
        {
            continue;
        }

        for &lv in &core_ids {
            if lv == ti {
                continue;
            }
            let lvb = nbox(lv);
            let Some((lv0, lv1)) = nends(lv) else {
                continue;
            };
            let (lvt, lvbot) = if lv0[1] <= lv1[1] {
                (lv0, lv1)
            } else {
                (lv1, lv0)
            };
            let lvw = lvb.2 - lvb.0;
            let lvh = lvb.3 - lvb.1;
            let lv_dy = lvbot[1] - lvt[1];
            let lv_dx = (lvbot[0] - lvt[0]).abs();
            if !(is_finite_box(lvb)
                && lvw <= 0.28
                && lvh >= 0.46
                && lvb.0 <= 0.34
                && lvb.2 <= 0.46
                && lvb.1 <= 0.36
                && lvb.3 >= tib.1 - 0.14
                && lvb.3 <= tib.3 + 0.14
                && lv_dy >= 0.42
                && lv_dx <= 0.36 * lv_dy
                && tib.0 <= lvb.2 + 0.18
                && lvb.0 <= tib.0 + 0.38
                && (tl[0] - lvbot[0]).abs() <= 0.28
                && (tl[1] - lvbot[1]).abs() <= 0.16)
            {
                continue;
            }

            let rest_after_stem: Vec<usize> = core_ids
                .iter()
                .copied()
                .filter(|&i| i != ti && i != lv)
                .collect();

            let mut td_choices: Vec<Option<usize>> = vec![None];
            for &cand in &rest_after_stem {
                let tb = nbox(cand);
                let tw = tb.2 - tb.0;
                let th = tb.3 - tb.1;
                let tcx = 0.5 * (tb.0 + tb.2);
                if is_finite_box(tb)
                    && nends(cand).is_some()
                    && tw <= 0.28
                    && th <= 0.25
                    && tb.1 <= 0.08
                    && tb.3 <= 0.30
                    && (0.20..=0.80).contains(&tcx)
                    && lvb.1 >= tb.3 - 0.12
                {
                    td_choices.push(Some(cand));
                }
            }

            for td_opt in td_choices {
                let td_bot = td_opt.map(|tdi| nbox(tdi).3);
                let rem_box: Vec<usize> = rest_after_stem
                    .iter()
                    .copied()
                    .filter(|&i| Some(i) != td_opt)
                    .collect();

                let mut box_cands: Vec<(Vec<usize>, f64, f64, f64, bool)> = Vec::new();
                // Form HZ: intact `横折` (optionally fused with `ih2`).
                for &hz in &rem_box {
                    let hb = nbox(hz);
                    let hw = hb.2 - hb.0;
                    let hh = hb.3 - hb.1;
                    let top_pos_ok = match td_bot {
                        Some(tb3) => hb.1 >= tb3 - 0.08 && hb.1 <= tb3 + 0.14,
                        None => hb.1 <= 0.14,
                    };
                    if !(is_finite_box(hb)
                        && top_pos_ok
                        && hw >= 0.36
                        && (0.20..=0.58).contains(&hh)
                        && hb.0 <= lvb.2 + 0.16
                        && hb.2 >= lvb.2 + 0.24
                        && hb.2 <= 1.00
                        && hb.3 <= 0.68
                        && hb.3 <= tib.1 - 0.08)
                    {
                        continue;
                    }
                    let Some((top_ok, rt_ok, bot_ok)) = scan_walls(hz, hb) else {
                        continue;
                    };
                    if top_ok && rt_ok {
                        box_cands.push((vec![hz], hb.1, hb.2, hb.3, bot_ok));
                    }
                }
                // Form TB+RV: split `横` + `右竖` (where `rv` may also carry fused `ih2`).
                for &tbi in &rem_box {
                    let tbb = nbox(tbi);
                    let tbw = tbb.2 - tbb.0;
                    let tbh = tbb.3 - tbb.1;
                    let top_pos_ok = match td_bot {
                        Some(tb3) => tbb.1 >= tb3 - 0.08 && tbb.1 <= tb3 + 0.14,
                        None => tbb.1 <= 0.14,
                    };
                    if !(is_finite_box(tbb)
                        && top_pos_ok
                        && tbh <= 0.16
                        && tbw >= 0.30
                        && tbw >= 1.9 * tbh
                        && tbb.0 <= lvb.2 + 0.16
                        && tbb.2 <= 1.00)
                    {
                        continue;
                    }
                    for &rvi in &rem_box {
                        if rvi == tbi {
                            continue;
                        }
                        let rvb = nbox(rvi);
                        let rvw = rvb.2 - rvb.0;
                        let rvh = rvb.3 - rvb.1;
                        if !(is_finite_box(rvb)
                            && (0.18..=0.62).contains(&rvh)
                            && rvb.3 <= 0.72
                            && rvb.3 <= tib.1 - 0.08
                            && rvb.1 >= tbb.1 - 0.02
                            && tbb.3 <= rvb.1 + 0.10
                            && rvb.2 >= tbb.2 - 0.14
                            && rvb.2 <= 1.00
                            && rvb.0 >= tbb.2 - 0.26)
                        {
                            continue;
                        }
                        if rvw <= 0.24 {
                            box_cands.push((vec![tbi, rvi], tbb.1, rvb.2, rvb.3, false));
                        } else if rvw >= 0.28
                            && rvb.0 >= lvb.0 - 0.05
                            && let Some((top_ok, rt_ok, bot_ok)) = scan_walls(rvi, rvb)
                            && !top_ok
                            && rt_ok
                            && bot_ok
                        {
                            box_cands.push((vec![tbi, rvi], tbb.1, rvb.2, rvb.3, true));
                        }
                    }
                }

                for (box_seq, box_top, box_right, box_bot, has_bot_in_box) in box_cands {
                    let rem2: Vec<usize> = rem_box
                        .iter()
                        .copied()
                        .filter(|i| !box_seq.contains(i))
                        .collect();
                    let check_ihs = |mut ihs: Vec<usize>| -> Option<Vec<usize>> {
                        if !(1..=2).contains(&ihs.len()) {
                            return None;
                        }
                        for &hi in &ihs {
                            let hb = nbox(hi);
                            let hw = hb.2 - hb.0;
                            let hh = hb.3 - hb.1;
                            let (h0, h1p) = nends(hi)?;
                            let hdx = (h1p[0] - h0[0]).abs();
                            let hdy = (h1p[1] - h0[1]).abs();
                            if !(is_finite_box(hb)
                                && hh <= 0.14
                                && hw >= 0.24
                                && hw >= 2.0 * hh
                                && hdx >= 0.22
                                && hdy <= 0.30 * hdx
                                && hb.0 >= lvb.0 - 0.08
                                && hb.0 <= lvb.2 + 0.18
                                && hb.2 >= box_right - 0.22
                                && hb.2 <= box_right + 0.12
                                && hb.1 >= box_top + 0.04
                                && hb.3 <= box_bot + 0.14)
                            {
                                return None;
                            }
                        }
                        ihs.sort_by(|&a, &b| {
                            let ba = nbox(a);
                            let bb = nbox(b);
                            (0.5 * (ba.1 + ba.3)).total_cmp(&(0.5 * (bb.1 + bb.3)))
                        });
                        if ihs.len() == 2 {
                            let b1 = nbox(ihs[0]);
                            let b2 = nbox(ihs[1]);
                            let cy1 = 0.5 * (b1.1 + b1.3);
                            let cy2 = 0.5 * (b2.1 + b2.3);
                            if !(cy2 >= cy1 + 0.10
                                && cy1 <= box_top + 0.34
                                && cy2 >= box_bot - 0.18)
                            {
                                return None;
                            }
                        } else {
                            let b1 = nbox(ihs[0]);
                            let cy1 = 0.5 * (b1.1 + b1.3);
                            if !(has_bot_in_box && cy1 >= box_top + 0.08 && cy1 <= box_bot - 0.06) {
                                return None;
                            }
                        }
                        Some(ihs)
                    };

                    // Full `艮`/`良` tail: `pie` + `na`.
                    if (3..=4).contains(&rem2.len()) && box_right <= 0.94 {
                        for &pi in &rem2 {
                            let pb = nbox(pi);
                            let Some((p0, p1)) = nends(pi) else {
                                continue;
                            };
                            let (pt, pbot) = if p0[1] <= p1[1] { (p0, p1) } else { (p1, p0) };
                            if !(is_finite_box(pb)
                                && pt[0] >= pbot[0] + 0.10
                                && pt[1] <= 0.76
                                && pbot[1] >= pt[1] + 0.08
                                && pbot[1] <= 0.90
                                && pb.0 >= lvb.2 - 0.05
                                && pb.2 >= 0.62
                                && pb.1 >= box_bot - 0.16)
                            {
                                continue;
                            }
                            for &ni in &rem2 {
                                if ni == pi {
                                    continue;
                                }
                                let nb = nbox(ni);
                                let Some((n0, n1)) = nends(ni) else {
                                    continue;
                                };
                                let (nt, nbot) = if n0[1] <= n1[1] { (n0, n1) } else { (n1, n0) };
                                if !(is_finite_box(nb)
                                    && nbot[0] >= nt[0] + 0.25
                                    && nbot[1] >= nt[1] + 0.16
                                    && nb.2 >= 0.85
                                    && nb.2 >= box_right + 0.05
                                    && nb.3 >= 0.80
                                    && nb.1 >= box_bot - 0.18
                                    && nb.0 >= lvb.0 + 0.06)
                                {
                                    continue;
                                }
                                let ih_raw: Vec<usize> = rem2
                                    .iter()
                                    .copied()
                                    .filter(|&i| i != pi && i != ni)
                                    .collect();
                                if let Some(ihs) = check_ihs(ih_raw) {
                                    let mut seq = Vec::with_capacity(core_ids.len());
                                    if let Some(tdi) = td_opt {
                                        seq.push(tdi);
                                    }
                                    seq.extend(box_seq.iter().copied());
                                    seq.extend(ihs);
                                    seq.push(lv);
                                    seq.push(ti);
                                    seq.push(pi);
                                    seq.push(ni);
                                    matches.push(seq);
                                }
                            }
                        }
                    }

                    // Left-form `朗`/`郎`/`即` tail: single downward-right `dot` (no `pie`).
                    if (2..=3).contains(&rem2.len()) {
                        for &di in &rem2 {
                            let db = nbox(di);
                            let dw = db.2 - db.0;
                            let dh = db.3 - db.1;
                            let Some((d0, d1)) = nends(di) else {
                                continue;
                            };
                            let (dt, dbot) = if d0[1] <= d1[1] { (d0, d1) } else { (d1, d0) };
                            if !(is_finite_box(db)
                                && dw <= 0.48
                                && dh <= 0.32
                                && db.2 >= 0.72
                                && db.3 >= 0.65
                                && db.1 >= box_bot - 0.12
                                && db.0 >= lvb.2 - 0.02
                                && dbot[0] >= dt[0] + 0.06
                                && dbot[1] >= dt[1] + 0.08)
                            {
                                continue;
                            }
                            let ih_raw: Vec<usize> =
                                rem2.iter().copied().filter(|&i| i != di).collect();
                            if let Some(ihs) = check_ihs(ih_raw) {
                                let mut seq = Vec::with_capacity(core_ids.len());
                                if let Some(tdi) = td_opt {
                                    seq.push(tdi);
                                }
                                seq.extend(box_seq.iter().copied());
                                seq.extend(ihs);
                                seq.push(lv);
                                seq.push(ti);
                                seq.push(di);
                                matches.push(seq);
                            }
                        }
                    }
                }
            }
        }
    }

    if matches.len() != 1 {
        return None;
    }
    let mut seq = matches.pop()?;
    for &st_id in &stub_ids {
        insert_stub_after_nearest_core(cell, &mut seq, st_id);
    }
    Some(seq)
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
    let unit_h = sizes[((sizes.len() - 1) * 9).div_ceil(10)];
    let row_cap = (unit_h * 1.9).max(5.0);
    let overlap_row_cap = (unit_h * 2.45).max(5.0);

    // Keep very tall vertical strokes (table borders, circuit leads) from
    // bridging distinct text rows into one giant band.
    let mut normal = Vec::with_capacity(boxes.len());
    let mut tall = Vec::new();
    for b in boxes {
        if b.h() > row_cap * 1.25 && (b.w() < b.h() * 0.45 || b.h() > row_cap * 2.0) {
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
            let row_h = row.height();
            let new_h = row.bottom.max(b.bottom) - row.top.min(b.top);
            let min_h = b.h().min(row_h).max(0.4);
            let overlaps = b.top <= row.bottom - 0.18 * min_h;
            let small_gap = b.top <= row.bottom + 0.55 * unit_h;
            if new_h <= row_cap || new_h <= row_h + 1e-6 {
                overlaps || small_gap
            } else if new_h <= overlap_row_cap {
                let same_col = row.batches.iter().any(|rb| {
                    rb.left <= b.right + 0.45 * unit_h && b.left <= rb.right + 0.45 * unit_h
                });
                let split_gap = b.top <= row.bottom + 0.12 * unit_h
                    && (row_h < 0.75 * unit_h || b.h() < 0.75 * unit_h);
                same_col && (overlaps || split_gap)
            } else {
                false
            }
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
    let mut canonical_cells = 0usize;
    let mut canonical_rh = unit_h;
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
        let mut local_slots: Vec<Option<BatchBox>> = local.into_iter().map(Some).collect();
        for idx in 0..local_slots.len() {
            let join = cells.last().is_some_and(|cell| {
                let b = local_slots[idx].as_ref().unwrap();
                let cell_w = cell.right - cell.left;
                let comb_w = cell.right.max(b.right) - cell.left;
                if b.left <= cell.right - 0.04 * rh {
                    comb_w <= rh * 1.42
                } else if b.left <= cell.right + 0.06 * rh {
                    comb_w <= rh * 1.18
                } else if (b.left <= cell.right + 0.14 * rh
                    && cell_w >= 0.18 * rh
                    && comb_w <= rh * 1.18)
                    || (b.left <= cell.right + 0.34 * rh
                        && comb_w <= rh * 1.18
                        && cell.batches.len() == 1
                        && cell.batches[0]
                            .indices
                            .iter()
                            .any(|&i| strokes[i].kind == Kind::Centerline)
                        && b.indices
                            .iter()
                            .any(|&i| strokes[i].kind == Kind::Centerline)
                        && cell.batches[0].h() >= 0.70 * rh
                        && cell.batches[0].w() <= 0.42 * rh
                        && b.h() >= 0.70 * rh
                        && b.w() >= 0.34 * rh
                        && {
                            let first_pt = |bx: &BatchBox| {
                                let i = bx
                                    .indices
                                    .iter()
                                    .copied()
                                    .find(|&k| strokes[k].kind != Kind::Extra)
                                    .unwrap_or(bx.indices[0]);
                                let p = strokes[i].pts[0];
                                [p[0], height_mm - p[1]]
                            };
                            let last_pt = |bx: &BatchBox| {
                                let i = bx
                                    .indices
                                    .iter()
                                    .copied()
                                    .rfind(|&k| strokes[k].kind != Kind::Extra)
                                    .unwrap_or(*bx.indices.last().unwrap());
                                let p = *strokes[i].pts.last().unwrap();
                                [p[0], height_mm - p[1]]
                            };
                            let (l0, l1) = (first_pt(&cell.batches[0]), last_pt(&cell.batches[0]));
                            let (b0, b1) = (first_pt(b), last_pt(b));
                            l1[0] < l0[0]
                                && l1[1] > l0[1] + 0.50 * rh
                                && b0[0] <= b.left + 0.35 * b.w()
                                && b0[1] <= b.top + 0.18 * rh
                                && b1[0] >= b.right - 0.16 * rh
                                && b1[1] > b0[1] + 0.40 * rh
                        })
                {
                    true
                } else if b.left <= cell.right + 0.20 * rh
                    && comb_w <= rh * 1.18
                    && cell.batches.len() == 1
                    && cell_w < 0.18 * rh
                    && cell.batches[0].h() >= 0.45 * rh
                {
                    let window: Vec<&BatchBox> = local_slots[idx..]
                        .iter()
                        .flatten()
                        .take_while(|w| w.left - cell.left <= rh * 1.18)
                        .filter(|w| w.right - cell.left <= rh * 1.18)
                        .collect();
                    window.iter().any(|&cand| {
                        let visits_ur =
                            cand.indices.iter().flat_map(|&i| &strokes[i].pts).any(|p| {
                                p[0] >= cand.right - 0.18 * cand.w()
                                    && height_mm - p[1] <= cand.top + 0.28 * cand.h()
                            });
                        let seals_bl =
                            cand.indices.iter().flat_map(|&i| &strokes[i].pts).any(|p| {
                                height_mm - p[1] >= cand.bottom - 0.18 * cand.h()
                                    && p[0] <= cell.left + 0.35 * (cand.right - cell.left)
                            });
                        let has_dot = cell.batches[0].top <= row.top + 0.08 * rh
                            || window.iter().any(|&d| {
                                !std::ptr::eq(d, cand)
                                    && d.right <= cell.left + 0.44 * rh
                                    && d.bottom <= row.top + 0.30 * rh
                                    && d.w() <= 0.30 * rh
                                    && d.h() <= 0.25 * rh
                            });
                        let has_inner = window.iter().any(|&in_b| {
                            !std::ptr::eq(in_b, cand)
                                && in_b.bottom > row.top + 0.26 * rh
                                && in_b.left <= cand.left - 0.02 * rh
                                && in_b.right <= cand.right
                        });
                        let has_other_left_wall = window.iter().any(|&w_b| {
                            !std::ptr::eq(w_b, cand)
                                && w_b.left > cell.right + 0.04 * rh
                                && w_b.right < cand.left
                                && w_b.bottom >= row.top + 0.70 * rh
                                && w_b.h() >= 0.50 * rh
                                && w_b.w() <= 0.28 * rh
                        });
                        cand.left >= cell.right + 0.08 * rh
                            && cand.w() >= 0.34 * rh
                            && cand.h() >= 0.56 * rh
                            && visits_ur
                            && !seals_bl
                            && has_dot
                            && has_inner
                            && !has_other_left_wall
                    })
                } else {
                    false
                }
            });
            let b = local_slots[idx].take().unwrap();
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
            let mut cell_canonical = false;
            emit_cell_order(
                cell.batches,
                strokes,
                height_mm,
                &mut cursor,
                &mut order,
                &mut cell_canonical,
            );
            if cell_canonical {
                canonical_cells += 1;
                canonical_rh = canonical_rh.max(rh);
            }
        }
        emit_rules_nearest(lower_rules, strokes, &mut cursor, &mut order);
    }

    emit_rules_nearest(tall, strokes, &mut cursor, &mut order);

    let original: Vec<_> = (0..strokes.len()).collect();
    let orig_travel = travel(strokes, &original);
    let allowance = if canonical_cells == 0 {
        0.0
    } else {
        let step = canonical_rh * 2.5;
        (canonical_cells as f64 * step).min(step.max(orig_travel * 0.25))
    };
    if travel(strokes, &order) < orig_travel + allowance {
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
                is_dot_dab: false,
                color: [0, 0, 0],
                widths: None,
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
                is_dot_dab: false,
                color: [0, 0, 0],
                widths: None,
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
                is_dot_dab: false,
                color: [0, 0, 0],
                widths: None,
            });
            strokes.push(Stroke {
                pts: vec![[10., y], [15., y]],
                closed: false,
                kind,
                pressure: Vec::new(),
                is_dot_dab: false,
                color: [0, 0, 0],
                widths: None,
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
                    is_dot_dab: false,
                    color: [0, 0, 0],
                    widths: None,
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
            is_dot_dab: false,
            color: [0, 0, 0],
            widths: None,
        };
        let horizontal = Stroke {
            pts: vec![[15.0, height_mm - 14.5], [25.0, height_mm - 14.5]],
            closed: false,
            kind: Kind::Centerline,
            pressure: Vec::new(),
            is_dot_dab: false,
            color: [0, 0, 0],
            widths: None,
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
            is_dot_dab: false,
            color: [0, 0, 0],
            widths: None,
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
            is_dot_dab: false,
            color: [0, 0, 0],
            widths: None,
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
            is_dot_dab: false,
            color: [0, 0, 0],
            widths: None,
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

    #[test]
    fn lower_left_zouzhidi_writes_enclosed_core_before_outer_cradle() {
        let h = 40.0;
        let mk = |pts: Vec<[f64; 2]>| Stroke {
            pts: pts.into_iter().map(|[x, y]| [x, h - y]).collect(),
            closed: false,
            kind: Kind::Centerline,
            pressure: Vec::new(),
            is_dot_dab: false,
            color: [0, 0, 0],
            widths: None,
        };
        // Variant A: separated 3-stroke `辶` (dot, zhe, flat sweep) around `元`-like core.
        let strokes_sep = vec![
            mk(vec![[10.2, 10.6], [11.2, 11.4]]), // dot (outer)
            mk(vec![[10.0, 13.0], [11.4, 13.6], [10.6, 15.2]]), // zhe (outer)
            mk(vec![[10.0, 17.5], [14.0, 17.8], [18.0, 17.8]]), // sweep (outer)
            mk(vec![[13.0, 10.5], [16.8, 10.5]]), // core top bar
            mk(vec![[12.6, 12.6], [17.4, 12.6]]), // core mid bar
            mk(vec![[13.6, 12.6], [13.2, 15.8]]), // core left leg
            mk(vec![[15.6, 12.6], [15.8, 15.8], [17.2, 15.8]]), // core right bend
        ];
        let mut page_sep = Project {
            width_mm: 50.0,
            height_mm: h,
            strokes: strokes_sep,
            blocks: vec![],
            page_meta: None,
        };
        page_sep.arrange(&Cancellation::default()).unwrap();
        let tags_sep: Vec<char> = page_sep
            .strokes
            .iter()
            .map(|s| {
                let x0 = s.pts[0][0];
                let y0 = h - s.pts[0][1];
                if x0 < 11.5 {
                    if y0 < 12.0 {
                        'D'
                    } else if y0 < 16.0 {
                        'Z'
                    } else {
                        'S'
                    }
                } else {
                    'C'
                }
            })
            .collect();
        assert_eq!(tags_sep, ['C', 'C', 'C', 'C', 'D', 'Z', 'S']);

        // Variant B: merged L-shaped cradle (`辶` zhe + sweep fused into one batch).
        let strokes_merged = vec![
            mk(vec![[10.2, 10.6], [11.2, 11.4]]), // dot (outer)
            mk(vec![[10.4, 13.0], [11.0, 15.2], [11.0, 17.6], [18.0, 17.8]]), // L cradle (outer)
            mk(vec![[13.0, 10.5], [16.8, 10.5]]), // core top
            mk(vec![[12.6, 12.8], [17.4, 12.8]]), // core mid
            mk(vec![[14.2, 13.2], [14.2, 15.8]]), // core stem
        ];
        let mut page_merged = Project {
            width_mm: 50.0,
            height_mm: h,
            strokes: strokes_merged,
            blocks: vec![],
            page_meta: None,
        };
        page_merged.arrange(&Cancellation::default()).unwrap();
        let tags_merged: Vec<char> = page_merged
            .strokes
            .iter()
            .map(|s| if s.pts[0][0] < 11.5 { 'O' } else { 'C' })
            .collect();
        assert_eq!(tags_merged, ['C', 'C', 'C', 'O', 'O']);
    }

    #[test]
    fn upper_left_enclosure_writes_frame_before_inner_core() {
        let h = 40.0;
        let mk = |pts: Vec<[f64; 2]>| Stroke {
            pts: pts.into_iter().map(|[x, y]| [x, h - y]).collect(),
            closed: false,
            kind: Kind::Centerline,
            pressure: Vec::new(),
            is_dot_dab: false,
            color: [0, 0, 0],
            widths: None,
        };
        // Feed inner core before outer `广` frame (dot + top bar + left stem) so scan order fails.
        let strokes = vec![
            mk(vec![[13.0, 13.2], [17.0, 13.2]]), // inner top
            mk(vec![[13.0, 15.2], [17.0, 15.2]]), // inner mid
            mk(vec![[15.0, 13.2], [15.0, 17.6]]), // inner vert
            mk(vec![[10.2, 11.6], [17.8, 11.6]]), // outer top bar
            mk(vec![[10.2, 11.9], [10.0, 18.0]]), // outer left stem
            mk(vec![[13.8, 10.0], [14.2, 10.8]]), // outer canopy dot
        ];
        let mut page = Project {
            width_mm: 50.0,
            height_mm: h,
            strokes,
            blocks: vec![],
            page_meta: None,
        };
        page.arrange(&Cancellation::default()).unwrap();
        let tags: Vec<char> = page
            .strokes
            .iter()
            .map(|s| {
                let (l, t, r, b) = stroke_box_down(s, h);
                if b <= 11.0 {
                    'D' // canopy dot
                } else if r - l >= 6.0 && t <= 12.0 {
                    'T' // top bar
                } else if l < 11.5 && b - t >= 4.0 {
                    'P' // left stem/pie
                } else {
                    'I'
                }
            })
            .collect();
        assert_eq!(tags, ['D', 'T', 'P', 'I', 'I', 'I']);
    }

    #[test]
    fn shangsan_men_and_guang_bing_shi_follow_canonical_order() {
        let h = 40.0;
        let mk = |pts: Vec<[f64; 2]>| Stroke {
            pts: pts.into_iter().map(|[x, y]| [x, h - y]).collect(),
            closed: false,
            kind: Kind::Centerline,
            pressure: Vec::new(),
            is_dot_dab: false,
            color: [0, 0, 0],
            widths: None,
        };
        let run = |strokes: Vec<Stroke>| {
            let mut page = Project {
                width_mm: 50.0,
                height_mm: h,
                strokes,
                blocks: vec![],
                page_meta: None,
            };
            page.arrange(&Cancellation::default()).unwrap();
            page.strokes
        };

        // `同`-like (`冂`): inner bar fed early must follow left `丨` and right `横折钩`.
        let tong = run(vec![
            mk(vec![[11.4, 12.2], [16.4, 12.2]]), // B inner bar
            mk(vec![[10.0, 10.0], [10.0, 18.0]]), // L left vertical
            mk(vec![[10.4, 10.2], [18.0, 10.2], [18.0, 18.0]]), // R outer `┐`
            mk(vec![[12.4, 14.0], [15.6, 14.0], [15.6, 16.0]]), // I inner `口`
            mk(vec![[12.4, 14.4], [12.4, 16.2]]), // I inner `口` left
        ]);
        let tong_tags: Vec<char> = tong
            .iter()
            .map(|s| {
                let (_l, t, r, b) = stroke_box_down(s, h);
                if r <= 11.0 && b - t >= 6.0 {
                    'L'
                } else if r >= 17.5 && b - t >= 6.0 {
                    'R'
                } else {
                    'I'
                }
            })
            .collect();
        assert_eq!(tong_tags, ['L', 'R', 'I', 'I', 'I']);

        // `问`-like (`门`): scrambled `口` -> `┐` -> `丨` -> `丶` reorders to `丶 -> 丨 -> ┐ -> inner`.
        let wen = run(vec![
            mk(vec![[12.6, 13.0], [15.4, 13.0]]), // I inner bar
            mk(vec![[13.4, 10.6], [18.0, 10.6], [18.0, 18.0]]), // R right `𠃌`
            mk(vec![[10.0, 11.8], [10.0, 18.0]]), // L left `丨`
            mk(vec![[11.4, 10.0], [12.2, 11.0]]), // D top-left dot
            mk(vec![[12.6, 13.6], [12.6, 15.8]]), // I inner vert
        ]);
        let wen_tags: Vec<char> = wen
            .iter()
            .map(|s| {
                let (_l, t, r, b) = stroke_box_down(s, h);
                if b <= 11.5 && r <= 12.6 {
                    'D'
                } else if r <= 11.0 && b - t >= 4.0 {
                    'L'
                } else if r >= 17.5 && b - t >= 6.0 {
                    'R'
                } else {
                    'I'
                }
            })
            .collect();
        assert_eq!(wen_tags, ['D', 'L', 'R', 'I', 'I']);

        // `病`-like (`疒`): scrambled order reorders to `丶 -> 一 -> 丿 -> 左丶 -> 左㇀ -> 内芯`.
        let bing = run(vec![
            mk(vec![[10.0, 14.6], [11.6, 14.0]]), // T left lower tick `㇀`
            mk(vec![[10.1, 12.6], [10.9, 13.6]]), // W left upper dot `丶`
            mk(vec![[12.0, 11.6], [10.4, 18.0]]), // P left pie `丿`
            mk(vec![[13.4, 13.2], [17.4, 13.2]]), // I inner top bar
            mk(vec![[15.4, 13.8], [15.4, 17.6]]), // I inner stem
            mk(vec![[12.2, 11.2], [18.0, 11.2]]), // H canopy bar `一`
            mk(vec![[14.8, 10.0], [15.1, 10.9]]), // D canopy dot `丶`
        ]);
        let bing_tags: Vec<char> = bing
            .iter()
            .map(|s| {
                let (l, t, r, b) = stroke_box_down(s, h);
                if b <= 11.0 && t <= 10.3 {
                    'D'
                } else if r - l >= 5.0 && b <= 11.6 {
                    'H'
                } else if l <= 10.8 && b >= 17.5 {
                    'P'
                } else if r <= 11.8 && b <= 13.8 {
                    'W'
                } else if r <= 11.8 && b <= 14.9 {
                    'T'
                } else {
                    'I'
                }
            })
            .collect();
        assert_eq!(bing_tags, ['D', 'H', 'P', 'W', 'T', 'I', 'I']);

        // `居`-like (`尸`): cap fold -> cap seal -> left pie -> inner core.
        let ju = run(vec![
            mk(vec![[12.8, 14.0], [17.8, 14.0]]), // I inner bar
            mk(vec![[12.2, 11.6], [10.0, 18.0]]), // P left pie
            mk(vec![[12.6, 12.2], [17.4, 12.2]]), // S cap seal
            mk(vec![[12.6, 10.2], [17.4, 10.2], [17.4, 12.0]]), // F cap fold
            mk(vec![[15.0, 13.0], [15.0, 17.6]]), // I inner vert
        ]);
        let ju_tags: Vec<char> = ju
            .iter()
            .map(|s| {
                let (l, t, r, b) = stroke_box_down(s, h);
                if t <= 10.6 && r >= 17.0 && b <= 12.4 {
                    'F'
                } else if r - l >= 4.0 && b <= 12.6 {
                    'S'
                } else if l <= 10.5 && b >= 17.5 {
                    'P'
                } else {
                    'I'
                }
            })
            .collect();
        assert_eq!(ju_tags, ['F', 'S', 'P', 'I', 'I']);

        // Negative control `旧`-like: left `丨` + right `日` (no `门` dot, inner strokes stay right of `日`'s left wall).
        let jiu = run(vec![
            mk(vec![[10.2, 11.2], [10.2, 17.6]]), // L left `丨`
            mk(vec![[13.4, 10.2], [17.8, 10.2], [17.8, 17.8]]), // R right `┐`
            mk(vec![[13.4, 10.6], [13.4, 17.8]]), // R `日` left wall
            mk(vec![[13.8, 14.0], [17.4, 14.0]]), // R `日` mid bar
            mk(vec![[13.8, 17.6], [17.4, 17.6]]), // R `日` bottom bar
        ]);
        // Must remain left-then-right (`丨` first, then `日`), never treating `日`'s left wall as inner inside `门`.
        assert!(jiu[0].pts[0][0] <= 11.0);
        assert!(jiu.iter().skip(1).all(|s| s.pts[0][0] >= 13.0));

        // Negative control `1问`-like: preceding narrow `1` (x=8.8, gap=0.15*rh) before `wen` (x=10.0..18.0)
        // must NOT be joined into `wen` as a `门` left wall (`has_other_left_wall` blocks it).
        let one_wen = run(vec![
            mk(vec![[8.8, 10.0], [8.8, 18.0]]), // `1` placed inside 0.20*rh window
            mk(vec![[10.0, 11.8], [10.0, 18.0]]), // `门` left `丨`
            mk(vec![[11.4, 10.0], [12.2, 11.0]]), // `门` dot
            mk(vec![[13.4, 10.6], [18.0, 10.6], [18.0, 18.0]]), // `门` right `𠃌`
            mk(vec![[12.6, 13.0], [15.4, 13.0]]), // inner bar
            mk(vec![[12.6, 13.6], [12.6, 15.8]]), // inner vert
        ]);
        // `1` stays its own leading cell ahead of `wen`, and `wen` still keeps `丶 -> 丨 -> 𠃌`.
        assert!(
            (one_wen[0].pts[0][0] - 8.8).abs() < 1e-6,
            "preceding `1` must remain separate before `问`, got xs={:?}",
            one_wen.iter().map(|s| s.pts[0][0]).collect::<Vec<_>>()
        );
        assert!(
            one_wen[1].pts[0][0] > 11.0 && h - one_wen[1].pts[0][1] < 10.5,
            "expected `问` dot first in second cell, got {:?}",
            one_wen
                .iter()
                .map(|s| [s.pts[0][0], h - s.pts[0][1]])
                .collect::<Vec<_>>()
        );

        // Negative control: `1` before a short-legged `门` (`bottom=0.80*rh, h=0.56*rh`) must still stay separate.
        let one_short_wen = run(vec![
            mk(vec![[8.8, 10.0], [8.8, 18.0]]),
            mk(vec![[10.0, 11.9], [10.0, 16.4]]), // h=4.5 = 0.56*rh, bottom=16.4 = 0.80*rh
            mk(vec![[11.4, 10.0], [12.2, 11.0]]),
            mk(vec![[13.4, 10.6], [18.0, 10.6], [18.0, 18.0]]),
            mk(vec![[12.6, 13.0], [15.4, 13.0]]),
            mk(vec![[12.6, 13.6], [12.6, 15.8]]),
        ]);
        assert!(
            (one_short_wen[0].pts[0][0] - 8.8).abs() < 1e-6,
            "preceding `1` must stay separate before short-legged `门`, got xs={:?}",
            one_short_wen
                .iter()
                .map(|s| s.pts[0][0])
                .collect::<Vec<_>>()
        );

        // `cap_fold` + upward-offset `Kind::Extra` compensation pass keeps `[primary, extra]` paired.
        let mk_extra = |pts: Vec<[f64; 2]>| Stroke {
            pts: pts.into_iter().map(|[x, y]| [x, h - y]).collect(),
            closed: false,
            kind: Kind::Extra,
            pressure: Vec::new(),
            is_dot_dab: false,
            color: [0, 0, 0],
            widths: None,
        };
        let ju_extra = run(vec![
            mk(vec![[12.8, 14.0], [17.8, 14.0]]),       // I inner bar
            mk(vec![[12.2, 11.6], [10.0, 18.0]]),       // P left pie
            mk(vec![[12.6, 12.2], [17.4, 12.2]]),       // S cap seal
            mk_extra(vec![[12.6, 12.1], [17.4, 12.1]]), // S extra offset slightly upward
            mk(vec![[12.6, 10.2], [17.4, 10.2], [17.4, 12.0]]), // F cap fold
            mk(vec![[15.0, 13.0], [15.0, 17.6]]),       // I inner vert
        ]);
        let seal_pos = ju_extra
            .iter()
            .position(|s| s.kind == Kind::Centerline && (h - s.pts[0][1] - 12.2).abs() < 0.05)
            .unwrap();
        assert_eq!(
            ju_extra.get(seal_pos + 1).map(|s| s.kind),
            Some(Kind::Extra),
            "cap_fold Kind::Extra pass must stay immediately after its parent stroke"
        );
    }

    #[test]
    fn wide_core_zouzhidi_and_tall_left_radical_do_not_misclassify() {
        let h = 40.0;
        let mk = |pts: Vec<[f64; 2]>| Stroke {
            pts: pts.into_iter().map(|[x, y]| [x, h - y]).collect(),
            closed: false,
            kind: Kind::Centerline,
            pressure: Vec::new(),
            is_dot_dab: false,
            color: [0, 0, 0],
            widths: None,
        };
        // `运`/`达`-like in top-to-bottom raster scan order: straight tall zhe + wide inner top bar + bottom sweep.
        let wide_yun = vec![
            mk(vec![[10.2, 10.6], [11.2, 11.4]]),               // D dot
            mk(vec![[13.0, 11.4], [17.6, 11.4]]),               // C wide top bar
            mk(vec![[10.2, 12.6], [10.8, 16.4]]),               // Z straight tall zhe
            mk(vec![[12.8, 13.6], [17.6, 13.6]]),               // C mid bar
            mk(vec![[14.8, 13.6], [16.8, 16.2]]),               // C lower stroke
            mk(vec![[10.0, 17.6], [14.0, 17.9], [18.0, 17.9]]), // S sweep
        ];
        let mut page_yun = Project {
            width_mm: 50.0,
            height_mm: h,
            strokes: wide_yun,
            blocks: vec![],
            page_meta: None,
        };
        page_yun.arrange(&Cancellation::default()).unwrap();
        let tags_yun: Vec<char> = page_yun
            .strokes
            .iter()
            .map(|s| if s.pts[0][0] < 11.5 { 'O' } else { 'C' })
            .collect();
        assert_eq!(tags_yun, ['C', 'C', 'C', 'O', 'O', 'O']);

        // `但`-like: tall `亻` stem descending to bottom (`18.0`) + wide right bottom bar intruding left.
        let dan_like = vec![
            mk(vec![[10.6, 10.4], [10.6, 18.0]]), // L tall stem (bottom == c_bottom)
            mk(vec![[12.2, 17.6], [18.0, 17.6]]), // R wide bottom bar (left=12.2 <= 10+0.34*8)
            mk(vec![[13.0, 11.0], [17.2, 11.0]]), // R top bar
            mk(vec![[13.0, 13.8], [17.2, 13.8]]), // R mid bar
            mk(vec![[13.0, 11.0], [13.0, 15.8]]), // R left stem
        ];
        let mut page_dan = Project {
            width_mm: 50.0,
            height_mm: h,
            strokes: dan_like,
            blocks: vec![],
            page_meta: None,
        };
        page_dan.arrange(&Cancellation::default()).unwrap();
        // Tall `亻` stem must NOT be deferred behind the upper-right strokes as a `辶` wing.
        let first_is_left_stem = page_dan.strokes[0].pts[0][0] < 11.5;
        assert!(
            first_is_left_stem,
            "expected tall left radical before right bottom bar, got {:?}",
            page_dan
                .strokes
                .iter()
                .map(|s| s.pts[0])
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn symmetric_middle_first_writes_center_stem_before_wings() {
        let h = 40.0;
        let mk = |pts: Vec<[f64; 2]>| Stroke {
            pts: pts.into_iter().map(|[x, y]| [x, h - y]).collect(),
            closed: false,
            kind: Kind::Centerline,
            pressure: Vec::new(),
            is_dot_dab: false,
            color: [0, 0, 0],
            widths: None,
        };
        // `小`-like: left dot first in input, center vertical+hook, right dot (<= 0.40 mm gaps).
        let xiao = vec![
            mk(vec![[11.2, 13.0], [12.6, 15.6]]),               // L dot
            mk(vec![[14.0, 10.0], [14.0, 17.8], [13.0, 17.0]]), // M stem
            mk(vec![[14.4, 13.0], [15.8, 15.4]]),               // R dot
        ];
        let mut p_xiao = Project {
            width_mm: 50.0,
            height_mm: h,
            strokes: xiao,
            blocks: vec![],
            page_meta: None,
        };
        p_xiao.arrange(&Cancellation::default()).unwrap();
        let tags_xiao: Vec<char> = p_xiao
            .strokes
            .iter()
            .map(|s| {
                let x = s.pts[0][0];
                if x < 13.0 {
                    'L'
                } else if x > 14.2 {
                    'R'
                } else {
                    'M'
                }
            })
            .collect();
        assert_eq!(tags_xiao, ['M', 'L', 'R']);

        // `少`-like with wide bottom sweep (`撇`).
        let shao = vec![
            mk(vec![[11.8, 12.2], [13.6, 14.2]]), // L dot
            mk(vec![[14.0, 10.0], [14.0, 14.6]]), // M stem
            mk(vec![[14.4, 12.2], [16.2, 13.8]]), // R dot
            mk(vec![[16.8, 14.8], [10.0, 18.2]]), // bottom sweep
        ];
        let mut p_shao = Project {
            width_mm: 50.0,
            height_mm: h,
            strokes: shao,
            blocks: vec![],
            page_meta: None,
        };
        p_shao.arrange(&Cancellation::default()).unwrap();
        let tags_shao: Vec<char> = p_shao
            .strokes
            .iter()
            .map(|s| {
                let y = h - s.pts[0][1];
                let x = s.pts[0][0];
                if y > 14.5 {
                    'S'
                } else if x < 13.0 {
                    'L'
                } else if x > 14.2 {
                    'R'
                } else {
                    'M'
                }
            })
            .collect();
        assert_eq!(tags_shao, ['M', 'L', 'R', 'S']);

        // Negative guard: `川`-like (3 tall stems) must stay left-to-right, NOT middle-first.
        let chuan = vec![
            mk(vec![[14.0, 10.2], [14.0, 17.6]]), // M
            mk(vec![[17.2, 10.0], [17.2, 18.0]]), // R
            mk(vec![[10.8, 10.2], [10.8, 17.8]]), // L
        ];
        let mut p_chuan = Project {
            width_mm: 50.0,
            height_mm: h,
            strokes: chuan,
            blocks: vec![],
            page_meta: None,
        };
        p_chuan.arrange(&Cancellation::default()).unwrap();
        let xs: Vec<f64> = p_chuan.strokes.iter().map(|s| s.pts[0][0]).collect();
        assert_eq!(xs, [10.8, 14.0, 17.2]);

        // Negative guard: `树`-like 3-radical left-to-right (tall left, middle, tall right).
        let shu = vec![
            mk(vec![[14.0, 10.0], [14.0, 17.8]]), // M
            mk(vec![[17.0, 10.2], [17.0, 17.8]]), // R (too tall for wing)
            mk(vec![[11.0, 10.2], [11.0, 17.8]]), // L (too tall for wing)
        ];
        let mut p_shu = Project {
            width_mm: 50.0,
            height_mm: h,
            strokes: shu,
            blocks: vec![],
            page_meta: None,
        };
        p_shu.arrange(&Cancellation::default()).unwrap();
        let xs_shu: Vec<f64> = p_shu.strokes.iter().map(|s| s.pts[0][0]).collect();
        assert_eq!(xs_shu, [11.0, 14.0, 17.0]);
    }

    #[test]
    fn full_enclosure_wei_seals_bottom_bar_last() {
        let h = 40.0;
        let mk = |pts: Vec<[f64; 2]>| Stroke {
            pts: pts.into_iter().map(|[x, y]| [x, h - y]).collect(),
            closed: false,
            kind: Kind::Centerline,
            pressure: Vec::new(),
            is_dot_dab: false,
            color: [0, 0, 0],
            widths: None,
        };
        // Form A: 3-stroke outer box grouped into one BatchBox (consecutive touching corners)
        // on a single-character page where original travel is shorter than canonical order.
        let form_a = vec![
            mk(vec![[10.0, 10.0], [10.0, 18.0]]),               // L wall
            mk(vec![[10.0, 10.0], [18.0, 10.0], [18.0, 18.0]]), // TR fold
            mk(vec![[10.0, 18.0], [18.0, 18.0]]),               // B seal
            mk(vec![[12.6, 12.6], [15.4, 12.6]]),               // inner top
            mk(vec![[12.6, 15.0], [15.4, 15.0]]),               // inner bot
        ];
        let mut p_a = Project {
            width_mm: 50.0,
            height_mm: h,
            strokes: form_a,
            blocks: vec![],
            page_meta: None,
        };
        p_a.arrange(&Cancellation::default()).unwrap();
        let tags_a: Vec<char> = p_a
            .strokes
            .iter()
            .map(|s| {
                let (l, t, r, b) = stroke_box_down(s, h);
                if r - l >= 6.0 && t >= 17.5 {
                    'S'
                } else if r - l <= 0.5 && b - t >= 6.0 {
                    'L'
                } else if r - l >= 6.0 && b - t >= 6.0 {
                    'T'
                } else {
                    'I'
                }
            })
            .collect();
        assert_eq!(tags_a, ['L', 'T', 'I', 'I', 'S']);

        // Form B: separated outer walls with a lower right-wall continuation (like real Kai `国`).
        let form_b = vec![
            mk(vec![[10.45, 10.0], [18.0, 10.0], [18.0, 14.5]]), // TR upper fold
            mk(vec![[10.0, 10.6], [10.0, 17.5]]),                // L wall
            mk(vec![[12.8, 12.4], [15.4, 12.4]]),                // inner top
            mk(vec![[12.8, 14.8], [15.4, 14.8]]),                // inner bot
            mk(vec![[18.0, 15.1], [18.0, 17.4]]),                // right wall continuation
            mk(vec![[10.6, 18.0], [18.0, 18.0]]),                // B seal
        ];
        let mut p_b = Project {
            width_mm: 50.0,
            height_mm: h,
            strokes: form_b,
            blocks: vec![],
            page_meta: None,
        };
        p_b.arrange(&Cancellation::default()).unwrap();
        let tags_b: Vec<char> = p_b
            .strokes
            .iter()
            .map(|s| {
                let (l, t, r, b) = stroke_box_down(s, h);
                if r - l >= 6.0 && t >= 17.5 {
                    'S'
                } else if r <= 11.0 && b - t >= 6.0 {
                    'L'
                } else if r >= 17.5 && (b - t >= 2.0 || r - l >= 6.0) {
                    'T'
                } else {
                    'I'
                }
            })
            .collect();
        assert_eq!(tags_b, ['L', 'T', 'T', 'I', 'I', 'S']);
    }

    #[test]
    fn three_sided_fang_and_kan_enclosures_follow_human_order() {
        let h = 40.0;
        let mk = |pts: Vec<[f64; 2]>| Stroke {
            pts: pts.into_iter().map(|[x, y]| [x, h - y]).collect(),
            closed: false,
            kind: Kind::Centerline,
            pressure: Vec::new(),
            is_dot_dab: false,
            color: [0, 0, 0],
            widths: None,
        };
        // `凵` (`画`-like): wide top bar + inner `田` before `└` cradle + right stem.
        let hua = vec![
            mk(vec![[10.0, 10.2], [17.8, 10.2]]), // wide top bar
            mk(vec![[10.6, 13.0], [10.6, 17.6], [17.6, 17.6]]), // `└` cradle (fed early!)
            mk(vec![[17.6, 12.6], [17.6, 18.0]]), // right stem
            mk(vec![[12.4, 12.6], [15.6, 12.6]]), // inner top
            mk(vec![[12.4, 15.2], [15.6, 15.2]]), // inner mid
        ];
        let mut p_hua = Project {
            width_mm: 50.0,
            height_mm: h,
            strokes: hua,
            blocks: vec![],
            page_meta: None,
        };
        p_hua.arrange(&Cancellation::default()).unwrap();
        let tags_hua: Vec<char> = p_hua
            .strokes
            .iter()
            .map(|s| {
                let (l, _t, r, b) = stroke_box_down(s, h);
                if b <= 11.0 {
                    'T'
                } else if r - l >= 6.0 && b >= 17.0 {
                    'U'
                } else if l >= 17.0 {
                    'R'
                } else {
                    'I'
                }
            })
            .collect();
        assert_eq!(tags_hua, ['T', 'I', 'I', 'U', 'R']);

        // `匚` Form 1: separate `top_bar` + inner `×` + `竖折` (`└`).
        let fang_sep = vec![
            mk(vec![[10.0, 10.0], [17.4, 10.0]]),               // top bar
            mk(vec![[10.2, 10.7], [10.2, 17.6], [18.0, 17.6]]), // `└` fold (fed before inner!)
            mk(vec![[12.0, 11.6], [16.2, 16.0]]),               // inner `\`
            mk(vec![[16.0, 11.6], [11.8, 16.0]]),               // inner `/`
        ];
        let mut p_f1 = Project {
            width_mm: 50.0,
            height_mm: h,
            strokes: fang_sep,
            blocks: vec![],
            page_meta: None,
        };
        p_f1.arrange(&Cancellation::default()).unwrap();
        let tags_f1: Vec<char> = p_f1
            .strokes
            .iter()
            .map(|s| {
                let (l, _t, r, b) = stroke_box_down(s, h);
                if b <= 11.0 {
                    'T'
                } else if r - l >= 6.0 && b >= 17.0 {
                    'B'
                } else {
                    'I'
                }
            })
            .collect();
        assert_eq!(tags_f1, ['T', 'I', 'I', 'B']);

        // `匚` Form 2: fused `┌` + inner + separate `bottom_bar`.
        let fang_fused = vec![
            mk(vec![[10.0, 17.6], [10.0, 10.2], [17.6, 10.2]]), // fused `┌`
            mk(vec![[10.4, 17.6], [18.0, 17.6]]),               // bottom bar (fed before inner!)
            mk(vec![[12.0, 12.2], [16.0, 15.8]]),               // inner `\`
            mk(vec![[16.0, 12.2], [12.0, 15.8]]),               // inner `/`
        ];
        let mut p_f2 = Project {
            width_mm: 50.0,
            height_mm: h,
            strokes: fang_fused,
            blocks: vec![],
            page_meta: None,
        };
        p_f2.arrange(&Cancellation::default()).unwrap();
        let tags_f2: Vec<char> = p_f2
            .strokes
            .iter()
            .map(|s| {
                let (l, t, r, _b) = stroke_box_down(s, h);
                if r - l >= 6.0 && t >= 17.0 {
                    'B'
                } else if t <= 10.8 && r - l >= 6.0 {
                    'U'
                } else {
                    'I'
                }
            })
            .collect();
        assert_eq!(tags_f2, ['U', 'I', 'I', 'B']);
    }

    #[test]
    fn native_only_enclosure_keeps_zero_travel_allowance() {
        let h = 40.0;
        let mk_native = |pts: Vec<[f64; 2]>| Stroke {
            pts: pts.into_iter().map(|[x, y]| [x, h - y]).collect(),
            closed: false,
            kind: Kind::Native,
            pressure: Vec::new(),
            is_dot_dab: false,
            color: [0, 0, 0],
            widths: None,
        };
        // Feed a `囗`-like box in a tighter travel order (seal before inner core).
        // Because all strokes are `Kind::Native`, `canonical_cells` must stay 0 so
        // `allowance == 0.0` rejects the longer canonical outer-inner-seal detour.
        let strokes = vec![
            mk_native(vec![[10.0, 10.0], [10.0, 18.0]]), // left wall
            mk_native(vec![[10.6, 18.0], [18.0, 18.0]]), // bottom seal (kept early to minimize travel)
            mk_native(vec![[18.0, 18.0], [18.0, 10.0], [10.6, 10.0]]), // right/top fold
            mk_native(vec![[12.5, 13.0], [15.5, 13.0]]), // inner top
            mk_native(vec![[14.0, 13.5], [14.0, 16.0]]), // inner stem
        ];
        let orig_order: Vec<Vec<[f64; 2]>> = strokes.iter().map(|s| s.pts.clone()).collect();
        let mut page = Project {
            width_mm: 50.0,
            height_mm: h,
            strokes,
            blocks: vec![],
            page_meta: None,
        };
        page.arrange(&Cancellation::default()).unwrap();
        let got_order: Vec<Vec<[f64; 2]>> = page.strokes.iter().map(|s| s.pts.clone()).collect();
        assert_eq!(
            got_order, orig_order,
            "all-Native enclosure must not take a canonical travel detour"
        );
    }

    #[test]
    fn zou_jian_li_and_jiu_follow_canonical_stroke_order() {
        let h = 40.0;
        let mk = |pts: Vec<[f64; 2]>| Stroke {
            pts: pts.into_iter().map(|[x, y]| [x, h - y]).collect(),
            closed: false,
            kind: Kind::Centerline,
            pressure: Vec::new(),
            is_dot_dab: false,
            color: [0, 0, 0],
            widths: None,
        };

        // 1. `走`-like (`先外后内`): inner strokes fed first must move after `走` + sweep.
        let zou_strokes = vec![
            mk(vec![[14.6, 10.0], [17.4, 10.0], [16.5, 12.8]]), // I inner top
            mk(vec![[14.6, 13.5], [17.4, 13.5], [16.8, 16.0]]), // I inner lower
            mk(vec![[10.8, 11.4], [13.8, 11.4]]),               // Z upper bar
            mk(vec![[10.4, 13.2], [13.9, 13.2]]),               // Z mid bar
            mk(vec![[10.2, 14.6], [10.0, 18.0]]),               // Z left foot
            mk(vec![[11.6, 15.6], [14.8, 17.2], [17.6, 17.6]]), // Z sloped sweep
        ];
        let mut page_zou = Project {
            width_mm: 50.0,
            height_mm: h,
            strokes: zou_strokes,
            blocks: vec![],
            page_meta: None,
        };
        page_zou.arrange(&Cancellation::default()).unwrap();
        let zou_tags: Vec<char> = page_zou
            .strokes
            .iter()
            .map(|s| if s.pts[0][0] >= 14.3 { 'I' } else { 'Z' })
            .collect();
        assert_eq!(zou_tags, ['Z', 'Z', 'Z', 'Z', 'I', 'I']);

        // 2. `廴`-like (`先内后外`): tall folded left wing reaching c_bottom + sloped sweep.
        let jian_strokes = vec![
            mk(vec![[10.5, 11.2], [12.5, 11.2], [11.5, 14.2], [10.0, 18.0]]), // J tall folded wing
            mk(vec![[14.0, 11.0], [17.5, 11.0]]),                             // I core 1
            mk(vec![[14.0, 13.2], [17.5, 13.2]]),                             // I core 2
            mk(vec![[15.8, 10.2], [15.8, 15.5]]),                             // I core 3
            mk(vec![[11.8, 15.8], [15.5, 17.3], [18.6, 17.7]]),               // J sloped sweep
        ];
        let mut page_jian = Project {
            width_mm: 50.0,
            height_mm: h,
            strokes: jian_strokes,
            blocks: vec![],
            page_meta: None,
        };
        page_jian.arrange(&Cancellation::default()).unwrap();
        let jian_tags: Vec<char> = page_jian
            .strokes
            .iter()
            .map(|s| if s.pts[0][0] >= 13.5 { 'I' } else { 'J' })
            .collect();
        assert_eq!(jian_tags, ['I', 'I', 'I', 'J', 'J']);

        // 3. `力` (`先横折钩后撇`): 2-batch form where `撇` was fed first.
        let li_strokes = vec![
            mk(vec![[14.5, 10.0], [13.5, 14.0], [10.0, 18.0]]), // pie (fed first)
            mk(vec![[10.8, 12.2], [18.0, 12.4], [14.5, 16.5]]), // 横折钩
        ];
        let mut page_li = Project {
            width_mm: 50.0,
            height_mm: h,
            strokes: li_strokes,
            blocks: vec![],
            page_meta: None,
        };
        page_li.arrange(&Cancellation::default()).unwrap();
        assert!(
            page_li.strokes[0].pts[0][0] < 11.5,
            "力 must emit 横折钩 before 撇"
        );

        // 4. `九` (`先撇后横折弯钩`): 3-batch split `横左段` form fed out of order.
        let jiu_strokes = vec![
            mk(vec![[13.8, 12.8], [14.8, 17.2], [18.5, 16.0]]), // right curve
            mk(vec![[10.6, 12.9], [13.3, 12.9]]),               // split left horizontal entry
            mk(vec![[13.4, 10.0], [13.2, 14.5], [10.0, 18.0]]), // tall pie
        ];
        let mut page_jiu = Project {
            width_mm: 50.0,
            height_mm: h,
            strokes: jiu_strokes,
            blocks: vec![],
            page_meta: None,
        };
        page_jiu.arrange(&Cancellation::default()).unwrap();
        let jiu_x0: Vec<f64> = page_jiu.strokes.iter().map(|s| s.pts[0][0]).collect();
        assert!(
            jiu_x0[0] > 13.0 && jiu_x0[1] < 11.5 && jiu_x0[2] > 13.5,
            "expected 九 order [pie, h_left, curve], got start x={jiu_x0:?}"
        );

        // 5. True 3-batch `力` (`others.len() == 2`, gap 0.51 mm across >= 2 `0.21 mm` cells):
        //    input order [pie, right_hook, h_left] has longer raw travel (~13.18 mm) than [h_left, right_hook, pie] (~8.02 mm).
        let li_split_strokes = vec![
            mk(vec![[14.2, 10.0], [13.5, 14.0], [10.0, 18.0]]), // pie
            mk(vec![[14.4, 12.5], [17.8, 12.5], [14.5, 17.5]]), // right_hook
            mk(vec![[10.8, 12.6], [13.9, 12.6]]),               // h_left
        ];
        let mut page_li_split = Project {
            width_mm: 50.0,
            height_mm: h,
            strokes: li_split_strokes,
            blocks: vec![],
            page_meta: None,
        };
        page_li_split.arrange(&Cancellation::default()).unwrap();
        let li_x0: Vec<f64> = page_li_split.strokes.iter().map(|s| s.pts[0][0]).collect();
        assert!(
            li_x0[0] < 11.5 && li_x0[1] > 14.3 && (li_x0[2] - 14.2).abs() < 0.05,
            "expected 3-batch split 力 order [h_left, right_hook, pie], got start x={li_x0:?}"
        );

        // 6. Conservatively grouped 2-batch `力` (`others.len() == 1`, gap 0.316 mm > 0.205 mm)
        //    reorders cleanly; true 3-batch Kind::Native, native-pie, <= 0.205 mm tight gap,
        //    and low-start right_hook stay untouched.
        let mk_native = |pts: Vec<[f64; 2]>| Stroke {
            kind: Kind::Native,
            pts: pts.into_iter().map(|[x, y]| [x, h - y]).collect(),
            closed: false,
            color: [0, 0, 0],
            pressure: vec![],
            is_dot_dab: false,
            widths: None,
        };
        let li_grouped = vec![
            mk(vec![[14.2, 10.0], [13.5, 14.0], [10.0, 18.0]]), // pie first
            mk(vec![[14.4, 12.5], [17.8, 12.5], [14.5, 17.5]]), // right_hook (0.316 mm from h_left end)
            mk(vec![[10.8, 12.6], [14.1, 12.6]]),               // h_left
        ];
        let mut page_li_g = Project {
            width_mm: 50.0,
            height_mm: h,
            strokes: li_grouped,
            blocks: vec![],
            page_meta: None,
        };
        page_li_g.arrange(&Cancellation::default()).unwrap();
        let gx0: Vec<f64> = page_li_g.strokes.iter().map(|s| s.pts[0][0]).collect();
        assert!(
            gx0[0] < 11.5 && gx0[1] > 14.3 && (gx0[2] - 14.2).abs() < 0.05,
            "expected grouped 2-batch split 力 [h_left, right_hook, pie], got {gx0:?}"
        );

        // True 3-batch Kind::Native negative case: input [pie, right_hook, h_left] has longer
        // raw travel than [h_left, right_hook, pie], so zero allowance preserves original order.
        let li_native = vec![
            mk_native(vec![[14.2, 10.0], [13.5, 14.0], [10.0, 18.0]]),
            mk_native(vec![[14.4, 12.5], [17.8, 12.5], [14.5, 17.5]]),
            mk_native(vec![[10.8, 12.6], [13.9, 12.6]]),
        ];
        let mut page_li_n = Project {
            width_mm: 50.0,
            height_mm: h,
            strokes: li_native,
            blocks: vec![],
            page_meta: None,
        };
        page_li_n.arrange(&Cancellation::default()).unwrap();
        let nx0: Vec<f64> = page_li_n.strokes.iter().map(|s| s.pts[0][0]).collect();
        // Rule 1 splits [h_left, pie] | [right_hook] at 14.2 <= 14.4 + gap_tol with shorter travel
        // (~9.66 < 13.18 mm), so it legitimately emits [h_left, pie, right_hook] (10.8, 14.2, 14.4),
        // never Rule 0a-1b's [h_left, right_hook, pie] (10.8, 14.4, 14.2).
        assert!(
            !(nx0[0] < 11.5 && nx0[1] > 14.3 && (nx0[2] - 14.2).abs() < 0.05),
            "Kind::Native 3-batch 力-like shapes must skip Rule 0a-1b, got {nx0:?}"
        );
        assert!(
            nx0[0] < 11.5 && (nx0[1] - 14.2).abs() < 0.05 && nx0[2] > 14.3,
            "expected Rule 1 fallback [h_left, pie, right_hook] on Kind::Native, got {nx0:?}"
        );

        // 2-batch Centerline hook pair with Kind::Native pie also skips Rule 0a-1b split.
        let li_native_pie = vec![
            mk_native(vec![[14.2, 10.0], [13.5, 14.0], [10.0, 18.0]]),
            mk(vec![[14.4, 12.5], [17.8, 12.5], [14.5, 17.5]]),
            mk(vec![[10.8, 12.6], [14.1, 12.6]]),
        ];
        let mut page_li_np = Project {
            width_mm: 50.0,
            height_mm: h,
            strokes: li_native_pie,
            blocks: vec![],
            page_meta: None,
        };
        page_li_np.arrange(&Cancellation::default()).unwrap();
        let npx0: Vec<f64> = page_li_np.strokes.iter().map(|s| s.pts[0][0]).collect();
        assert!(
            !(npx0[0] < 11.5 && npx0[1] > 14.3 && (npx0[2] - 14.2).abs() < 0.05),
            "2-batch 力 with Kind::Native pie must skip Rule 0a-1b split, got {npx0:?}"
        );

        // Tight gap (0.10 mm <= 0.205 mm) keeps [pie, right_hook, h_left] unsplit.
        let li_tight = vec![
            mk(vec![[14.2, 10.0], [13.5, 14.0], [10.0, 18.0]]),
            mk(vec![[14.2, 12.6], [17.8, 12.6], [14.5, 17.5]]),
            mk(vec![[10.8, 12.6], [14.1, 12.6]]),
        ];
        let mut page_li_t = Project {
            width_mm: 50.0,
            height_mm: h,
            strokes: li_tight,
            blocks: vec![],
            page_meta: None,
        };
        page_li_t.arrange(&Cancellation::default()).unwrap();
        let tx0: Vec<f64> = page_li_t.strokes.iter().map(|s| s.pts[0][0]).collect();
        assert_eq!(page_li_t.strokes.len(), 3);
        assert!(
            (tx0[0] - 14.2).abs() < 0.05 && (tx0[1] - 14.2).abs() < 0.05 && tx0[2] < 11.5,
            "tight gap <= 0.205 mm must preserve original order [pie, right_hook, h_left], got {tx0:?}"
        );

        // Hook starting below `c_top + 0.55 * ch` (14.6 > 14.4) must not trigger Rule 0a-1b.
        let li_low_hook = vec![
            mk(vec![[14.2, 10.0], [13.5, 14.0], [10.0, 18.0]]),
            mk(vec![[14.4, 14.6], [17.8, 12.5], [14.5, 17.5]]),
            mk(vec![[10.8, 13.8], [13.9, 13.8]]),
        ];
        let mut page_li_low = Project {
            width_mm: 50.0,
            height_mm: h,
            strokes: li_low_hook,
            blocks: vec![],
            page_meta: None,
        };
        page_li_low.arrange(&Cancellation::default()).unwrap();
        let mid_max_x = page_li_low.strokes[1]
            .pts
            .iter()
            .map(|p| p[0])
            .fold(f64::NEG_INFINITY, f64::max);
        assert!(
            mid_max_x < 17.0,
            "low-start right_hook must not be placed between h_left and pie by Rule 0a-1b; strokes[1] max_x={mid_max_x:.2}"
        );

        // Tightly overlapping narrow glyph (`1` next to `力`-like stem) stays non-degenerate.
        let narrow_overlap = vec![
            mk(vec![[10.2, 10.0], [10.1, 18.0]]),               // narrow `1`
            mk(vec![[10.5, 12.6], [14.0, 12.6]]),               // h_left
            mk(vec![[14.1, 10.0], [13.4, 14.0], [10.0, 18.0]]), // pie overlapping `1`
            mk(vec![[14.4, 12.5], [17.8, 12.5], [14.5, 17.5]]), // right_hook
        ];
        let mut page_ov = Project {
            width_mm: 50.0,
            height_mm: h,
            strokes: narrow_overlap,
            blocks: vec![],
            page_meta: None,
        };
        page_ov.arrange(&Cancellation::default()).unwrap();
        assert_eq!(page_ov.strokes.len(), 4);
        assert!(page_ov.strokes.iter().all(|s| s.pts.len() >= 2));
    }

    #[test]
    fn left_right_rule1_marks_canonical_only_for_centerline() {
        let h = 40.0;
        let mk = |kind: Kind, pts: Vec<[f64; 2]>| Stroke {
            kind,
            pts: pts.into_iter().map(|[x, y]| [x, h - y]).collect(),
            closed: false,
            color: [0, 0, 0],
            pressure: vec![],
            is_dot_dab: false,
            widths: None,
        };
        // Raw order [R1, R2, L1, L2] travels 0.50 + 0.40 + 0.50 = 1.40 mm;
        // Rule 1 left-first [L2, L1, R1, R2] travels 7.50 + 3.20 + 0.50 = 11.20 mm
        // (accepted with Centerline allowance = 20.0 mm, rejected with Native allowance = 0.0 mm).
        let build = |kind: Kind| {
            vec![
                mk(kind, vec![[13.2, 10.0], [16.2, 10.0]]), // R1
                mk(kind, vec![[16.2, 10.5], [13.2, 18.0]]), // R2
                mk(kind, vec![[12.8, 18.0], [10.0, 10.0]]), // L1
                mk(kind, vec![[10.0, 10.5], [12.8, 10.5]]), // L2
            ]
        };

        let mut center = Project {
            width_mm: 50.0,
            height_mm: h,
            strokes: build(Kind::Centerline),
            blocks: vec![],
            page_meta: None,
        };
        center.arrange(&Cancellation::default()).unwrap();
        assert!(
            center.strokes[0].pts[0][0] < 13.0
                && center.strokes[1].pts[0][0] < 13.0
                && center.strokes[2].pts[0][0] >= 13.2
                && center.strokes[3].pts[0][0] >= 13.2,
            "Centerline LR cell must reorder left-before-right via Rule 1 mark_canonical, got x0={:?}",
            center
                .strokes
                .iter()
                .map(|s| s.pts[0][0])
                .collect::<Vec<_>>()
        );

        let mut native = Project {
            width_mm: 50.0,
            height_mm: h,
            strokes: build(Kind::Native),
            blocks: vec![],
            page_meta: None,
        };
        native.arrange(&Cancellation::default()).unwrap();
        assert!(
            native.strokes[0].pts[0][0] >= 13.2 && native.strokes[1].pts[0][0] >= 13.2,
            "Kind::Native LR cell must keep zero travel allowance and original shorter order, got x0={:?}",
            native
                .strokes
                .iter()
                .map(|s| s.pts[0][0])
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn tucked_right_radical_shupie_splits_cleanly_after_left_component() {
        let h = 40.0;
        let mk = |pts: Vec<[f64; 2]>| Stroke {
            pts: pts.into_iter().map(|[x, y]| [x, h - y]).collect(),
            closed: false,
            kind: Kind::Centerline,
            pressure: Vec::new(),
            is_dot_dab: false,
            color: [0, 0, 0],
            widths: None,
        };
        let strokes = vec![
            // Left `日` (x = 10.0..13.6, y = 11.2..16.8)
            mk(vec![[10.0, 11.2], [10.0, 16.8]]),
            mk(vec![[10.0, 11.2], [13.6, 11.2], [13.6, 16.8]]),
            mk(vec![[10.0, 14.0], [13.6, 14.0]]),
            mk(vec![[10.0, 16.8], [13.6, 16.8]]),
            // Right `月` whose `竖撇` sweeps down-left under `日` to x=12.2
            mk(vec![[14.6, 10.0], [14.6, 14.0], [14.5, 15.6], [12.2, 18.0]]),
            mk(vec![[15.0, 10.0], [17.6, 10.0], [17.6, 18.0]]),
            mk(vec![[15.0, 12.6], [17.6, 12.6]]),
            mk(vec![[15.0, 15.2], [17.6, 15.2]]),
        ];
        // Put the tucked `竖撇` early in input to prove sorting uses `eff_left`.
        let mut reordered = strokes;
        reordered.swap(3, 4);
        let mut page = Project {
            width_mm: 50.0,
            height_mm: h,
            strokes: reordered,
            blocks: vec![],
            page_meta: None,
        };
        page.arrange(&Cancellation::default()).unwrap();
        let sides: Vec<char> = page
            .strokes
            .iter()
            .map(|s| if s.pts[0][0] < 14.0 { 'L' } else { 'R' })
            .collect();
        assert_eq!(sides, ['L', 'L', 'L', 'L', 'R', 'R', 'R', 'R']);
    }

    #[test]
    fn groups_uses_exact_distance_and_retains_same_bucket_endpoints() {
        let mk = |x0: f64, y0: f64, x1: f64, y1: f64| Stroke {
            pts: vec![[x0, y0], [x1, y1]],
            closed: false,
            kind: Kind::Centerline,
            pressure: Vec::new(),
            is_dot_dab: false,
            color: [0, 0, 0],
            widths: None,
        };
        // Endpoints 0.19 mm apart in the same 0.21 mm cell must merge;
        // stroke 2 sits in an adjacent cell 0.28 mm from stroke 0 (> 0.205 mm) and must stay separate;
        // stroke 3 shares stroke 0's bucket (overwriting under the old single-slot map) and is 0.07 mm
        // from stroke 0 so stroke 4 (0.05 mm from stroke 0, 0.11 mm from stroke 3) must still join both.
        let strokes = vec![
            mk(1.00, 1.00, 1.00, 5.00), // #0: (1.00, 1.00)
            mk(1.00, 1.19, 1.00, 5.19), // #1: 0.19 mm from #0 -> merges
            mk(1.28, 1.00, 3.00, 1.00), // #2: adjacent bucket, 0.28 mm from #0 -> stays separate
            mk(1.05, 1.05, 5.00, 5.00), // #3: same bucket as #0, 0.07 mm -> merges
            mk(0.95, 1.00, 0.20, 4.00), // #4: 0.05 mm from #0, 0.11 mm from #3 -> merges
        ];
        let sets = groups(&strokes, &Cancellation::default()).unwrap();
        assert_eq!(sets, vec![vec![0, 1, 3, 4], vec![2]]);
    }

    #[test]
    fn row_group_keeps_split_single_glyph_together_without_merging_two_rows() {
        let h = 40.0;
        let mk = |x0: f64, y0: f64, x1: f64, y1: f64| Stroke {
            pts: vec![[x0, h - y0], [x1, h - y1]],
            closed: false,
            kind: Kind::Centerline,
            pressure: Vec::new(),
            is_dot_dab: false,
            color: [0, 0, 0],
            widths: None,
        };
        // Split single glyph (~8.0 mm tall, max stroke height ~3.6 mm -> unit_h=3.6, row_cap=6.84 < 8.0,
        // overlap_row_cap=8.82 >= 8.0) keeps top and bottom in the same row so left radical finishes first.
        let split_glyph = vec![
            mk(10.0, 11.0, 10.0, 14.6), // L1 (h=3.6)
            mk(10.0, 11.0, 12.6, 11.0), // L2
            mk(10.0, 14.6, 12.6, 14.6), // L3
            mk(14.0, 10.0, 17.6, 10.0), // R1 top
            mk(14.0, 10.2, 17.6, 13.6), // R2 upper (h=3.4)
            mk(14.0, 15.0, 17.6, 15.0), // R3 lower
            mk(14.0, 15.2, 17.6, 18.0), // R4 bottom (y_bot=18.0 -> total glyph h=8.0 > 6.84)
        ];
        let mut p1 = Project {
            width_mm: 50.0,
            height_mm: h,
            strokes: split_glyph,
            blocks: vec![],
            page_meta: None,
        };
        p1.arrange(&Cancellation::default()).unwrap();
        let sides: Vec<char> = p1
            .strokes
            .iter()
            .map(|s| if s.pts[0][0] < 13.2 { 'L' } else { 'R' })
            .collect();
        assert_eq!(sides, ['L', 'L', 'L', 'R', 'R', 'R', 'R']);

        // Two distinct rows (top y=10..13.6, bottom y=17..20.6, gap=3.4 > 0.12*3.6) stay strictly row 1 then row 2.
        let two_rows = vec![
            mk(10.0, 17.0, 10.0, 20.6), // row 2 L
            mk(15.0, 10.0, 15.0, 13.6), // row 1 R
            mk(15.0, 17.0, 15.0, 20.6), // row 2 R
            mk(10.0, 10.0, 10.0, 13.6), // row 1 L
        ];
        let mut p2 = Project {
            width_mm: 50.0,
            height_mm: h,
            strokes: two_rows,
            blocks: vec![],
            page_meta: None,
        };
        p2.arrange(&Cancellation::default()).unwrap();
        let rows: Vec<u8> = p2
            .strokes
            .iter()
            .map(|s| if h - s.pts[0][1] < 15.0 { 1 } else { 2 })
            .collect();
        assert_eq!(rows, [1, 1, 2, 2]);

        // Tight 1.10x full-height lines (unit_h=6.0, row_cap=11.4, overlap_row_cap=14.7, new_h=12.6,
        // gap=0.6 <= 0.12*6.0) stay separate because both rows are full height.
        // Using x=10/15 makes [1,1,2,2] (20.66 mm) beat input [2,1,2,1] (27.72 mm),
        // while a false merge would emit column-interleaved [1,2,1,2] (14.76 mm).
        let tight_rows = vec![
            mk(10.0, 16.6, 10.0, 22.6), // row 2 L
            mk(15.0, 10.0, 15.0, 16.0), // row 1 R
            mk(15.0, 16.6, 15.0, 22.6), // row 2 R
            mk(10.0, 10.0, 10.0, 16.0), // row 1 L
        ];
        let mut p3 = Project {
            width_mm: 50.0,
            height_mm: h,
            strokes: tight_rows,
            blocks: vec![],
            page_meta: None,
        };
        p3.arrange(&Cancellation::default()).unwrap();
        let rows3: Vec<u8> = p3
            .strokes
            .iter()
            .map(|s| if h - s.pts[0][1] < 16.3 { 1 } else { 2 })
            .collect();
        assert_eq!(rows3, [1, 1, 2, 2]);

        // Cross-column vertical overlap (row 1 descender at x=40 overlapping row 2 at x=20/30)
        // hits row_cap (7.6) < new_h (8.5) <= overlap_row_cap (9.8) and overlaps (14.5 <= 15.28),
        // yet must NOT merge both rows when same_col is false.
        let xcol = vec![
            mk(20.0, 14.5, 20.0, 18.5), // row 2 L (h=4.0)
            mk(40.0, 12.0, 40.0, 16.0), // row 1 R descender (h=4.0, row.bottom=16.0)
            mk(10.0, 10.0, 10.0, 13.8), // row 1 L (h=3.8)
            mk(30.0, 14.5, 30.0, 18.5), // row 2 R (h=4.0)
        ];
        let mut p4 = Project {
            width_mm: 50.0,
            height_mm: h,
            strokes: xcol,
            blocks: vec![],
            page_meta: None,
        };
        p4.arrange(&Cancellation::default()).unwrap();
        let y0s: Vec<f64> = p4.strokes.iter().map(|s| h - s.pts[0][1]).collect();
        assert!(
            y0s[0] < 13.0 && y0s[1] < 13.0 && y0s[2] > 14.0 && y0s[3] > 14.0,
            "expected row 1 before row 2 without cross-column merge, got {y0s:?}"
        );
    }

    #[test]
    fn rule1_avoids_sliver_split_and_handles_overhanging_xiepie_and_wide_gap_cell() {
        let h = 40.0;
        let mk = |pts: Vec<[f64; 2]>| Stroke {
            pts: pts.into_iter().map(|[x, y]| [x, h - y]).collect(),
            closed: false,
            kind: Kind::Centerline,
            pressure: Vec::new(),
            is_dot_dab: false,
            color: [0, 0, 0],
            widths: None,
        };
        // `喝`-like: left `口` (x=10..12.8) has left vertical sliver (10.0..10.4) separated slightly from
        // `口` top/bottom (10.9..12.8); right `曷` has an overhanging diagonal `撇` (15.0,13.0 -> 11.2,15.5)
        // whose lower tail sweeps under `口`. Even with wider 0.12*rh radical gap, `口` must finish before `曷`.
        let he_like = [
            mk(vec![[10.0, 11.2], [10.4, 15.0]]), // L sliver stem (must NOT be cleaved alone)
            mk(vec![[10.9, 11.2], [12.8, 11.2], [12.6, 14.8]]), // L right/top fold
            mk(vec![[10.9, 14.8], [12.6, 14.8]]), // L bottom bar
            mk(vec![[13.8, 10.0], [17.4, 10.0], [17.4, 12.6]]), // R upper box
            mk(vec![[13.8, 12.6], [17.4, 12.6]]), // R upper bottom
            mk(vec![[15.2, 13.0], [11.2, 15.8]]), // R overhanging diagonal `撇`
            mk(vec![[14.2, 15.4], [17.8, 15.4], [17.2, 18.0]]), // R lower frame
        ];
        // Scramble input to force Rule 1 canonical sorting and check travel allowance on wide-gap cell.
        let mut p_he = Project {
            width_mm: 50.0,
            height_mm: h,
            strokes: vec![
                he_like[3].clone(),
                he_like[5].clone(),
                he_like[4].clone(),
                he_like[6].clone(),
                he_like[2].clone(),
                he_like[1].clone(),
                he_like[0].clone(),
            ],
            blocks: vec![],
            page_meta: None,
        };
        p_he.arrange(&Cancellation::default()).unwrap();
        let tags: Vec<char> = p_he
            .strokes
            .iter()
            .map(|s| if s.pts[0][0] < 13.2 { 'L' } else { 'R' })
            .collect();
        assert_eq!(tags, ['L', 'L', 'L', 'R', 'R', 'R', 'R']);

        // Negative guard: adjacent narrow `11` at 0.10*rh gap (cell_w = 0.0 < 0.18*rh) must stay
        // two separate cells so canonical_cells == 0 (equal travel keeps original input order [10.8, 10.0]).
        let ones = vec![
            mk(vec![[10.8, 10.0], [10.8, 18.0]]),
            mk(vec![[10.0, 10.0], [10.0, 18.0]]),
        ];
        let mut p_ones = Project {
            width_mm: 50.0,
            height_mm: h,
            strokes: ones,
            blocks: vec![],
            page_meta: None,
        };
        p_ones.arrange(&Cancellation::default()).unwrap();
        assert_eq!(
            p_ones
                .strokes
                .iter()
                .map(|s| s.pts[0][0])
                .collect::<Vec<_>>(),
            [10.8, 10.0]
        );

        // `唱`-like: lower-right `横折` (`┐`) inside `x = 10.0..18.0, y = 10.0..18.0` has
        // `p1_x > p0_x + 0.40 * cw` and `p1_yd > p0_yd + 0.06 * ch`; `has_cell_sloped_sweep`
        // must exclude upper-right corner folds so `口` finishes completely before `昌`.
        let chang_like = vec![
            mk(vec![[13.8, 10.0], [17.6, 10.0], [17.6, 13.0]]), // R upper 日 fold
            mk(vec![[13.8, 11.5], [17.4, 11.5]]),               // R upper 日 mid
            mk(vec![[13.8, 10.4], [13.8, 13.2]]),               // R upper 日 left
            mk(vec![[13.8, 13.0], [17.4, 13.0]]),               // R upper 日 bottom
            mk(vec![[10.0, 12.2], [12.4, 12.2], [12.4, 15.2]]), // L 口 fold
            mk(vec![[13.4, 14.4], [18.0, 14.2], [18.0, 17.6]]), // R lower 日 横折 (`┐`)
            mk(vec![[13.6, 14.8], [13.6, 18.0]]),               // R lower 日 left
            mk(vec![[13.8, 16.0], [17.8, 15.9]]),               // R lower 日 mid
            mk(vec![[13.8, 17.8], [18.0, 17.8]]),               // R lower 日 bottom
            mk(vec![[10.2, 12.4], [10.2, 15.6]]),               // L 口 left
            mk(vec![[10.4, 15.2], [12.4, 15.2]]),               // L 口 bottom
        ];
        let mut p_chang = Project {
            width_mm: 50.0,
            height_mm: h,
            strokes: chang_like,
            blocks: vec![],
            page_meta: None,
        };
        p_chang.arrange(&Cancellation::default()).unwrap();
        let chang_sides: Vec<char> = p_chang
            .strokes
            .iter()
            .map(|s| if s.pts[0][0] < 13.0 { 'L' } else { 'R' })
            .collect();
        assert_eq!(
            chang_sides,
            ['L', 'L', 'L', 'R', 'R', 'R', 'R', 'R', 'R', 'R', 'R']
        );
    }

    #[test]
    fn top_bottom_crown_tri_stack_and_dot_header_follow_canonical_order() {
        let h = 30.0;
        let mk = |pts: Vec<[f64; 2]>| Stroke {
            kind: Kind::Centerline,
            pressure: vec![200; pts.len()],
            color: [0, 0, 0],
            is_dot_dab: false,
            pts: pts.into_iter().map(|[x, y]| [x, h - y]).collect(),
            closed: false,
            widths: None,
        };
        let run = |strokes: Vec<Stroke>| -> Vec<Stroke> {
            let mut p = Project {
                width_mm: 50.0,
                height_mm: h,
                strokes,
                blocks: vec![],
                page_meta: None,
            };
            p.arrange(&Cancellation::default()).unwrap();
            p.strokes
        };
        let top_y = |s: &Stroke| s.pts.iter().map(|p| h - p[1]).fold(f64::INFINITY, f64::min);
        let cx_of = |s: &Stroke| {
            let mn = s.pts.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min);
            let mx = s.pts.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max);
            0.5 * (mn + mx)
        };

        // 1. `箱`: `左⺮ (丿->一->丶) -> 右⺮ (丿->一->丶) -> 木 -> 目`.
        let xiang = run(vec![
            mk(vec![[15.2, 13.8], [15.2, 18.0]]),               // R 目 left
            mk(vec![[15.4, 13.8], [18.0, 13.8], [18.0, 18.0]]), // R 目 top-right
            mk(vec![[15.4, 15.8], [17.8, 15.8]]),               // R 目 mid
            mk(vec![[15.4, 17.8], [17.8, 17.8]]),               // R 目 bottom
            mk(vec![[15.0, 10.0], [14.2, 12.2]]),               // 右⺮ 丿
            mk(vec![[15.0, 10.9], [18.0, 10.9]]),               // 右⺮ 一
            mk(vec![[16.2, 11.4], [17.0, 12.4]]),               // 右⺮ 丶
            mk(vec![[10.0, 14.6], [13.2, 14.6]]),               // L 木 一
            mk(vec![[11.6, 13.2], [11.6, 18.0]]),               // L 木 丨
            mk(vec![[10.2, 10.0], [9.5, 12.2]]),                // 左⺮ 丿
            mk(vec![[10.2, 10.9], [13.2, 10.9]]),               // 左⺮ 一
            mk(vec![[11.6, 11.4], [12.3, 12.4]]),               // 左⺮ 丶
        ]);
        let tags_xiang: Vec<char> = xiang
            .iter()
            .map(|s| {
                let is_top = top_y(s) < 12.8;
                let is_left = cx_of(s) < 13.6;
                match (is_top, is_left) {
                    (true, true) => 'a',
                    (true, false) => 'b',
                    (false, true) => 'c',
                    (false, false) => 'd',
                }
            })
            .collect();
        assert_eq!(
            tags_xiang,
            ['a', 'a', 'a', 'b', 'b', 'b', 'c', 'c', 'd', 'd', 'd', 'd'],
            "箱 order drifted: {tags_xiang:?}"
        );

        // 2. `花`: `艹 (一 -> 左丨 -> 右丿) -> 亻 -> 匕`.
        let hua = run(vec![
            mk(vec![[14.2, 13.5], [14.2, 17.8]]), // 匕 竖弯钩
            mk(vec![[14.4, 15.2], [17.6, 14.0]]), // 匕 撇
            mk(vec![[15.8, 10.0], [15.6, 12.6]]), // 艹 右竖
            mk(vec![[10.0, 11.2], [18.0, 11.2]]), // 艹 一
            mk(vec![[11.4, 14.0], [9.8, 16.4]]),  // 亻 撇
            mk(vec![[11.2, 15.4], [11.2, 18.0]]), // 亻 竖
            mk(vec![[12.0, 10.0], [12.0, 12.6]]), // 艹 左竖
        ]);
        let tags_hua: Vec<char> = hua
            .iter()
            .map(|s| {
                if top_y(s) < 13.0 {
                    if s.pts.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max)
                        - s.pts.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min)
                        > 5.0
                    {
                        'H'
                    } else if cx_of(s) < 14.0 {
                        'l'
                    } else {
                        'r'
                    }
                } else if cx_of(s) < 13.0 {
                    'L'
                } else {
                    'R'
                }
            })
            .collect();
        assert_eq!(
            tags_hua,
            ['H', 'l', 'r', 'L', 'L', 'R', 'R'],
            "花 order drifted: {tags_hua:?}"
        );

        // 3. `品`: `上口 -> 左下口 -> 右下口`.
        let pin = run(vec![
            mk(vec![[14.8, 14.8], [14.8, 18.0]]), // 右下口 left
            mk(vec![[15.0, 14.8], [18.0, 14.8], [18.0, 18.0]]), // 右下口 tr
            mk(vec![[15.0, 17.8], [17.8, 17.8]]), // 右下口 bot
            mk(vec![[10.0, 14.8], [10.0, 18.0]]), // 左下口 left
            mk(vec![[10.2, 14.8], [13.2, 14.8], [13.2, 18.0]]), // 左下口 tr
            mk(vec![[10.2, 17.8], [13.0, 17.8]]), // 左下口 bot
            mk(vec![[12.4, 10.0], [12.4, 13.2]]), // 上口 left
            mk(vec![[12.6, 10.0], [15.6, 10.0], [15.6, 13.2]]), // 上口 tr
            mk(vec![[12.6, 13.0], [15.4, 13.0]]), // 上口 bot
        ]);
        let tags_pin: Vec<char> = pin
            .iter()
            .map(|s| {
                if top_y(s) < 13.8 {
                    'T'
                } else if cx_of(s) < 14.0 {
                    'L'
                } else {
                    'R'
                }
            })
            .collect();
        assert_eq!(
            tags_pin,
            ['T', 'T', 'T', 'L', 'L', 'L', 'R', 'R', 'R'],
            "品 order drifted: {tags_pin:?}"
        );

        // 4. `立`: centered dot `丶` emits strictly before wide bar `一`.
        let li = run(vec![
            mk(vec![[10.0, 17.8], [18.0, 17.8]]), // 底横
            mk(vec![[15.8, 13.0], [15.0, 16.8]]), // 右撇
            mk(vec![[12.0, 13.0], [12.6, 16.6]]), // 左点
            mk(vec![[10.8, 12.0], [17.2, 12.0]]), // 上横
            mk(vec![[13.6, 10.0], [14.1, 11.4]]), // 居中点 丶
        ]);
        assert!(
            top_y(&li[0]) < 10.5 && cx_of(&li[0]) > 13.0 && cx_of(&li[0]) < 15.0,
            "expected centered dot first in 立, got y={:.2} cx={:.2}",
            top_y(&li[0]),
            cx_of(&li[0])
        );
        assert!(
            top_y(&li[1]) > 11.5 && top_y(&li[1]) < 12.5,
            "expected top bar second in 立, got y={:.2}",
            top_y(&li[1])
        );

        // 5. Negative controls: `能` (L before R), `竹` (L before R), `求` (top-right dot NOT first).
        let zhu = run(vec![
            mk(vec![[15.6, 12.0], [15.6, 18.0]]), // R 丨
            mk(vec![[14.8, 11.8], [18.0, 11.8]]), // R 一
            mk(vec![[15.2, 10.0], [14.3, 13.8]]), // R 丿
            mk(vec![[11.8, 12.2], [11.8, 18.0]]), // L 丨
            mk(vec![[10.8, 11.8], [13.4, 11.8]]), // L 一
            mk(vec![[11.2, 10.0], [9.8, 14.0]]),  // L 丿
        ]);
        assert!(
            zhu.iter().take(3).all(|s| cx_of(s) < 13.8)
                && zhu.iter().skip(3).all(|s| cx_of(s) > 14.0),
            "竹 negative control failed"
        );

        let neng = run(vec![
            mk(vec![[15.0, 10.0], [15.0, 13.8], [18.0, 13.8]]), // R upper 匕
            mk(vec![[15.2, 14.8], [15.2, 18.0], [18.0, 18.0]]), // R lower 匕
            mk(vec![[10.0, 13.0], [10.0, 18.0]]),               // L 月 left
            mk(vec![[10.2, 13.0], [13.0, 13.0], [13.0, 18.0]]), // L 月 tr
            mk(vec![[10.6, 10.2], [13.2, 12.2]]),               // L 厶
        ]);
        assert!(
            neng.iter().take(3).all(|s| cx_of(s) < 14.0)
                && neng.iter().skip(3).all(|s| cx_of(s) > 14.5),
            "能 negative control failed"
        );

        let qiu = run(vec![
            mk(vec![[16.0, 10.0], [17.4, 11.4]]), // top-right dot (cx=16.7 > 15.28)
            mk(vec![[10.0, 11.9], [18.0, 11.9]]), // main horizontal bar
            mk(vec![[13.6, 10.2], [13.6, 18.0]]), // piercing vertical stem
            mk(vec![[10.2, 13.4], [13.0, 14.6]]), // left dot
            mk(vec![[14.2, 13.6], [17.8, 17.6]]), // right na
        ]);
        assert!(
            !(top_y(&qiu[0]) < 10.5 && cx_of(&qiu[0]) > 15.5),
            "求 top-right dot must NOT be hoisted before horizontal bar"
        );
    }

    #[test]
    fn audit_pr42_guards_cover_extra_wing_flat_sweep_dual_trees_and_lr_cleft() {
        let h = 40.0;
        let mk_k = |pts: Vec<[f64; 2]>, kind: Kind| Stroke {
            pts: pts.into_iter().map(|[x, y]| [x, h - y]).collect(),
            closed: false,
            kind,
            pressure: Vec::new(),
            is_dot_dab: false,
            color: [0, 0, 0],
            widths: None,
        };
        let mk = |pts: Vec<[f64; 2]>| mk_k(pts, Kind::Centerline);
        let run = |strokes: Vec<Stroke>| -> Vec<Stroke> {
            let mut p = Project {
                width_mm: 50.0,
                height_mm: h,
                strokes,
                blocks: vec![],
                page_meta: None,
            };
            p.arrange(&Cancellation::default()).unwrap();
            p.strokes
        };
        let cx_of = |s: &Stroke| {
            let mn = s.pts.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min);
            let mx = s.pts.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max);
            0.5 * (mn + mx)
        };
        let top_y = |s: &Stroke| s.pts.iter().map(|p| h - p[1]).fold(f64::INFINITY, f64::min);

        // 1. `find_symmetric_middle` rejects `化`-like (`亻|匕`) where left wing spans > 0.78 * ch.
        let hua_body = run(vec![
            mk(vec![[14.2, 13.5], [14.2, 17.8]]), // R 匕 stem (x=14.2, inside 0.34..0.66)
            mk(vec![[14.4, 15.2], [17.6, 14.0]]), // R 匕 pie
            mk(vec![[11.4, 14.0], [9.8, 16.4]]),  // L 亻 pie
            mk(vec![[11.2, 15.4], [11.2, 18.0]]), // L 亻 stem (combined h=4.0 > 0.78*4.5)
        ]);
        assert!(
            hua_body.iter().take(2).all(|s| cx_of(s) < 13.0)
                && hua_body.iter().skip(2).all(|s| cx_of(s) > 13.5),
            "化 must emit 亻 before 匕"
        );

        // 2. `Rule 3a` `is_fused_dual_trees` peels a fused wide top bar before splitting L/R `木`.
        let lin_fused = run(vec![
            mk(vec![[10.2, 12.2], [17.6, 12.2]]), // fused dual-tree horizontal bar
            mk(vec![[15.6, 10.0], [15.6, 18.0]]), // R stem
            mk(vec![[14.4, 13.2], [15.4, 16.2]]), // R pie
            mk(vec![[15.8, 13.2], [17.8, 16.4]]), // R na
            mk(vec![[11.8, 10.0], [11.8, 18.0]]), // L stem
            mk(vec![[10.0, 13.2], [11.6, 16.2]]), // L pie
            mk(vec![[12.0, 13.2], [13.2, 15.2]]), // L dot
        ]);
        assert!(
            top_y(&lin_fused[0]) > 11.8 && top_y(&lin_fused[0]) < 12.6,
            "fused 林 bar must peel first"
        );
        assert!(
            lin_fused[1..4].iter().all(|s| cx_of(s) < 13.6)
                && lin_fused[4..].iter().all(|s| cx_of(s) > 14.0),
            "left 木 must finish before right 木 after fused bar peels"
        );

        // 3. `Rule 2a` rejects a flat horizontal base bar so it is never treated as a `辶` sweep.
        let flat_base = run(vec![
            mk(vec![[10.0, 17.8], [18.0, 17.8]]), // flat base (dy == 0)
            mk(vec![[15.0, 10.8], [17.0, 14.2]]), // R1
            mk(vec![[11.0, 11.2], [13.0, 14.2]]), // L1
            mk(vec![[15.0, 14.8], [17.0, 16.0]]), // R2
            mk(vec![[11.0, 15.0], [13.0, 16.2]]), // L2
        ]);
        let fb_sum: Vec<(f64, f64)> = flat_base.iter().map(|s| (cx_of(s), top_y(s))).collect();
        assert!(
            flat_base[..2].iter().all(|s| cx_of(s) < 14.0)
                && flat_base[2..4].iter().all(|s| cx_of(s) > 14.5)
                && top_y(&flat_base[4]) > 17.5,
            "flat base must not trigger 辶 wrap before Left-Right core: {fb_sum:?}"
        );

        // 4. `Rule 3a` rejects a `bottom_base` bar crossed by vertical stems descending below it.
        let crossed_base = run(vec![
            mk(vec![[10.0, 16.0], [18.0, 16.0]]), // bar at y=16.0 (c_bottom=18.0)
            mk(vec![[12.0, 10.0], [12.0, 18.0]]), // L stem descending past bar
            mk(vec![[16.0, 10.0], [16.0, 18.0]]), // R stem descending past bar
            mk(vec![[12.0, 13.0], [16.0, 13.0]]), // mid bar
        ]);
        assert!(
            top_y(&crossed_base[3]) < 16.5,
            "crossed base bar must stay grouped with crossing stems"
        );
        assert!(
            cx_of(&crossed_base[0]) < 15.0 || top_y(&crossed_base[0]) < 15.0,
            "crossed base bar must not blindly defer after stems"
        );

        // 5. `Rule 0f-zhu` `is_fused_half` ignores `Kind::Extra` compensation passes.
        let fused_extra = run(vec![
            mk(vec![[10.0, 10.2], [12.2, 12.2]]), // single left primary stroke (w=2.2, h=2.0)
            mk_k(vec![[10.1, 10.25], [12.3, 12.25]], Kind::Extra), // Extra pass only!
            mk(vec![[14.8, 10.2], [17.8, 10.2]]), // right crown 1
            mk(vec![[15.4, 10.0], [15.0, 12.2]]), // right crown 2
            mk(vec![[16.2, 11.0], [17.0, 12.0]]), // right crown 3
            mk(vec![[10.2, 13.8], [13.2, 13.8]]), // below L
            mk(vec![[11.6, 13.2], [11.6, 18.0]]), // below L stem
            mk(vec![[14.8, 13.6], [17.8, 13.6]]), // below R
            mk(vec![[16.2, 13.2], [16.2, 18.0]]), // below R stem
        ]);
        // Without Rule 0f-zhu firing, left side (crown+below L) stays grouped before right side.
        let primary_cx: Vec<f64> = fused_extra
            .iter()
            .filter(|s| s.kind != Kind::Extra)
            .map(cx_of)
            .collect();
        assert!(
            primary_cx.iter().take(3).all(|&x| x < 14.0),
            "left half with only 1 primary + 1 Extra must not trigger Rule 0f-zhu; got {primary_cx:?}"
        );

        // 6. `Rule 3b` `has_lr_cleft` rejects overlapping 4-quadrant split (`能`-like).
        let neng_overlap = run(vec![
            mk(vec![[10.2, 10.0], [13.6, 13.0]]), // top-left 厶 (x=10.2..13.6)
            mk(vec![[13.4, 10.4], [17.8, 13.2]]), // top-right 匕 (overlaps L at 13.4..13.6)
            mk(vec![[10.6, 13.1], [13.4, 18.0]]), // bot-left 月
            mk(vec![[14.8, 14.0], [18.0, 18.0]]), // bot-right 匕
        ]);
        assert!(
            neng_overlap.iter().take(2).any(|s| top_y(s) > 12.8) || cx_of(&neng_overlap[1]) < 14.0,
            "overlapping 4-quadrant 能-like cell must not split horizontally before 月"
        );
    }

    #[test]
    fn upper_right_qi_bao_si_and_ke_follow_canonical_order() {
        let cancel = Cancellation::default();
        let height_mm = 40.0;
        let mk = |pts: Vec<[f64; 2]>| Stroke {
            kind: Kind::Centerline,
            pressure: vec![128; pts.len()],
            color: [0, 0, 0],
            is_dot_dab: false,
            pts: pts.into_iter().map(|[x, y]| [x, height_mm - y]).collect(),
            closed: false,
            widths: None,
        };
        let run = |strokes: Vec<Stroke>| -> Vec<Stroke> {
            let mut proj = Project {
                width_mm: 40.0,
                height_mm,
                strokes,
                blocks: Vec::new(),
                page_meta: None,
            };
            proj.arrange(&cancel).unwrap();
            proj.strokes
        };
        let top_y = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| height_mm - p[1])
                .fold(f64::INFINITY, f64::min)
        };
        let bot_y = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| height_mm - p[1])
                .fold(f64::NEG_INFINITY, f64::max)
        };
        let right_x = |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max);

        // 1. `气` (`Rule 0g`): pie -> upper bar -> inner shelf -> wide curved hook `⺄`.
        let qi = run(vec![
            mk(vec![[11.4, 13.5], [16.8, 13.5], [17.8, 17.8], [18.5, 17.4]]), // ⺄ hook (scrambled first)
            mk(vec![[12.0, 12.2], [16.2, 12.2]]),                             // lower upper bar
            mk(vec![[12.2, 10.9], [17.2, 10.9]]),                             // top upper bar
            mk(vec![[12.1, 10.0], [10.2, 13.1]]),                             // pie
        ]);
        assert!(top_y(&qi[0]) <= 10.2 && qi[0].pts[0][0] > qi[0].pts.last().unwrap()[0]);
        assert!(top_y(&qi[1]) < top_y(&qi[2]));
        assert!(right_x(&qi[3]) >= 18.0 && bot_y(&qi[3]) >= 17.5);

        // 2. Corner-split `氧`/`氢`-style `气字头` emits `⺄` right hook BEFORE lower-left core.
        let qi_split = run(vec![
            mk(vec![[11.5, 15.0], [14.5, 15.0]]), // inner core bar 1
            mk(vec![[11.5, 16.5], [14.5, 16.5]]), // inner core bar 2
            mk(vec![[12.2, 11.0], [17.0, 11.0]]), // upper bar
            mk(vec![[12.0, 10.0], [10.2, 13.0]]), // pie
            mk(vec![[11.2, 13.3], [16.8, 13.3]]), // shelf
            mk(vec![[17.0, 13.3], [17.6, 17.8], [18.4, 17.4]]), // split right hook
        ]);
        assert!(qi_split[0].pts[0][0] > qi_split[0].pts.last().unwrap()[0]);
        assert!(top_y(&qi_split[1]) <= 11.2);
        assert!(top_y(&qi_split[2]) <= 13.5 && right_x(&qi_split[2]) >= 16.5);
        assert!(right_x(&qi_split[3]) >= 18.0 && bot_y(&qi_split[3]) >= 17.5);
        assert!(top_y(&qi_split[4]) >= 14.8 && top_y(&qi_split[5]) >= 16.3);

        // 3. `句`/`包`-style `勹` (`Rule 2c-1`): pie -> outer hook `𠃌` -> inner core.
        let bao = run(vec![
            mk(vec![[12.6, 14.6], [12.6, 16.8]]), // inner 口 left
            mk(vec![[12.6, 14.6], [15.4, 14.6], [15.4, 16.8]]), // inner 口 tr
            mk(vec![[12.6, 16.8], [15.4, 16.8]]), // inner 口 bot
            mk(vec![[12.4, 12.2], [18.2, 12.2], [17.6, 18.0], [15.6, 17.2]]), // outer 𠃌
            mk(vec![[13.0, 10.0], [10.0, 14.2]]), // pie
        ]);
        assert!(top_y(&bao[0]) <= 10.2 && bao[0].pts[0][0] > bao[0].pts.last().unwrap()[0]);
        assert!(right_x(&bao[1]) >= 18.0 && bot_y(&bao[1]) >= 17.8);
        assert!(top_y(&bao[2]) >= 14.4);

        // 4. `司`/`习`-style full-width `𠃌` (`Rule 2c-2`): outer hook first, inner core after.
        let si = run(vec![
            mk(vec![[11.8, 12.2], [16.5, 12.2]]),
            mk(vec![[12.2, 14.2], [15.2, 14.2], [15.2, 16.4]]),
            mk(vec![[10.2, 10.3], [18.2, 10.3], [17.8, 18.0], [15.4, 17.2]]),
        ]);
        assert!(
            right_x(&si[0]) >= 18.0 && bot_y(&si[0]) >= 17.8,
            "si order boxes={:?}",
            si.iter()
                .map(|s| (top_y(s), bot_y(s), right_x(s), s.pts.len()))
                .collect::<Vec<_>>()
        );
        assert!(top_y(&si[1]) >= 12.0 && right_x(&si[1]) <= 16.6);

        // 5. `可` (`Rule 2d`): top bar -> inner `口` -> right vertical hook `亅` last.
        let ke = run(vec![
            mk(vec![[16.0, 10.5], [16.0, 17.8], [14.5, 17.0]]), // right 亅 (scrambled first)
            mk(vec![[12.0, 13.0], [12.0, 15.6]]),               // inner 口 left
            mk(vec![[12.0, 13.0], [14.6, 13.0], [14.6, 15.6]]), // inner 口 tr
            mk(vec![[12.0, 15.6], [14.6, 15.6]]),               // inner 口 bot
            mk(vec![[10.0, 10.4], [18.2, 10.4]]),               // top bar
        ]);
        assert!(top_y(&ke[0]) <= 10.6 && right_x(&ke[0]) >= 18.0);
        assert!(right_x(&ke[1]) <= 14.8 && right_x(&ke[2]) <= 14.8 && right_x(&ke[3]) <= 14.8);
        assert!(bot_y(&ke[4]) >= 17.5);

        // 6. Negative controls: `寸`-like (single inner dot) & `何`-like left `亻` must NOT misfire.
        let cun_like = run(vec![
            mk(vec![[10.0, 12.0], [18.0, 12.0]]),
            mk(vec![[16.0, 10.0], [16.0, 18.0], [14.5, 17.2]]),
            mk(vec![[12.2, 14.0], [13.2, 15.2]]), // only 1 primary inner stroke -> rejected by Rule 2d
        ]);
        assert_eq!(cun_like.len(), 3);
        assert!(
            top_y(&cun_like[0]) >= 11.8 && right_x(&cun_like[0]) >= 17.8,
            "cun top bar should remain first"
        );
        assert!(
            bot_y(&cun_like[1]) >= 17.5,
            "cun-like cell must not trigger Rule 2d to push the hook behind the single dot; got {:?}",
            cun_like
                .iter()
                .map(|s| (top_y(s), bot_y(s), right_x(s)))
                .collect::<Vec<_>>()
        );
        let lr_with_extra = run(vec![
            mk(vec![[12.0, 10.0], [10.0, 13.5]]), // left 亻 pie
            mk(vec![[11.2, 12.8], [11.2, 17.8]]), // tall left stem prevents Rule 0g/2c
            Stroke {
                kind: Kind::Extra,
                pressure: vec![128, 128],
                color: [0, 0, 0],
                is_dot_dab: false,
                pts: vec![[11.4, height_mm - 12.8], [11.4, height_mm - 17.8]],
                closed: false,
                widths: None,
            },
            mk(vec![[13.4, 11.2], [18.0, 11.2], [17.8, 17.8], [15.5, 17.0]]),
            mk(vec![[14.2, 13.6], [16.8, 13.6]]),
        ]);
        // Left radical `亻` finishes completely before right component starts, and `Extra` stays paired.
        let primary_r: Vec<f64> = lr_with_extra
            .iter()
            .filter(|s| s.kind != Kind::Extra)
            .map(right_x)
            .collect();
        assert!(
            primary_r[0] <= 12.2 && primary_r[1] <= 12.2,
            "{primary_r:?}"
        );
        let extra_pos = lr_with_extra
            .iter()
            .position(|s| s.kind == Kind::Extra)
            .expect("Kind::Extra preserved");
        assert!(
            extra_pos == 2
                && right_x(&lr_with_extra[extra_pos - 1]) <= 12.2
                && bot_y(&lr_with_extra[extra_pos - 1]) >= 17.5,
            "Kind::Extra must stay immediately paired after left stem; extra_pos={extra_pos}"
        );

        // 7. `Rule 0g` with a tiny `qi_pie_tips` stub still matches (pie_ok captured before append).
        let qi_with_tip = run(vec![
            mk(vec![[11.4, 13.5], [16.8, 13.5], [17.8, 17.8], [18.5, 17.4]]), // ⺄ hook (scrambled first)
            mk(vec![[12.0, 12.2], [16.2, 12.2]]),                             // lower upper bar
            mk(vec![[12.2, 10.9], [17.2, 10.9]]),                             // top upper bar
            mk(vec![[10.2, 11.4], [10.6, 11.7]]), // pie corner stub (qi_pie_tips)
            mk(vec![[12.1, 10.0], [10.2, 13.1]]), // pie
        ]);
        assert!(
            top_y(&qi_with_tip[0]) <= 10.2
                && qi_with_tip[0].pts[0][0] > qi_with_tip[0].pts.last().unwrap()[0],
            "qi_with_tip pie must remain first"
        );
        assert!(
            right_x(&qi_with_tip[4]) >= 18.0 && bot_y(&qi_with_tip[4]) >= 17.5,
            "qi_with_tip hook must remain last; got {:?}",
            qi_with_tip
                .iter()
                .map(|s| (top_y(s), bot_y(s), right_x(s)))
                .collect::<Vec<_>>()
        );

        // 8. `Rule 0g` ignores demoted lower bars when computing upper-bar span (`bars_max_right`).
        let qi_demoted_bar = run(vec![
            mk(vec![[12.1, 10.0], [10.2, 13.1]]),   // pie
            mk(vec![[12.0, 10.9], [14.8, 10.9]]),   // narrow top bar (right < 0.72 * cw)
            mk(vec![[12.2, 12.45], [17.5, 12.55]]), // wide bar below hook_top+0.04*ch -> demoted
            mk(vec![[11.4, 11.9], [16.8, 11.9], [17.8, 17.8], [18.5, 17.4]]), // hook starting at 11.9
            mk(vec![[11.8, 15.6], [14.6, 15.6]]),                             // inner stroke
        ]);
        let hook_pos = qi_demoted_bar
            .iter()
            .position(|s| right_x(s) >= 18.0 && bot_y(s) >= 17.5)
            .unwrap();
        let demoted_pos = qi_demoted_bar
            .iter()
            .position(|s| (top_y(s) - 12.45).abs() < 0.1 && right_x(s) >= 17.0)
            .unwrap();
        assert!(
            demoted_pos < hook_pos,
            "demoted lower bar must not falsely satisfy Rule 0g bars_max_right to jump behind hook; demoted={demoted_pos}, hook={hook_pos}"
        );
    }

    #[test]
    fn rule_0h_roof_enclosures_order_and_guards() {
        let cancel = Cancellation::default();
        let h_mm = 30.0;
        let mk = |pts: Vec<[f64; 2]>| Stroke {
            kind: Kind::Centerline,
            pressure: vec![128; pts.len()],
            color: [0, 0, 0],
            is_dot_dab: false,
            pts: pts.into_iter().map(|[x, y]| [x, h_mm - y]).collect(),
            closed: false,
            widths: None,
        };
        let mk_extra = |pts: Vec<[f64; 2]>| Stroke {
            kind: Kind::Extra,
            pressure: vec![128; pts.len()],
            color: [0, 0, 0],
            is_dot_dab: false,
            pts: pts.into_iter().map(|[x, y]| [x, h_mm - y]).collect(),
            closed: false,
            widths: None,
        };
        let run = |strokes: Vec<Stroke>| -> Vec<Stroke> {
            let n = strokes.len();
            let mut proj = Project {
                width_mm: 40.0,
                height_mm: h_mm,
                strokes,
                blocks: Vec::new(),
                page_meta: None,
            };
            proj.arrange(&cancel).unwrap();
            assert_eq!(proj.strokes.len(), n, "stroke conservation violated");
            proj.strokes
        };
        let top_y = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| h_mm - p[1])
                .fold(f64::INFINITY, f64::min)
        };
        let bot_y = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| h_mm - p[1])
                .fold(f64::NEG_INFINITY, f64::max)
        };
        let left_x = |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min);
        let right_x = |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max);

        // 1. `宀` (`定`/`宝`-like scrambled): crown dot -> left drop -> bar -> hook -> inner.
        let bao = run(vec![
            mk(vec![[11.4, 11.4], [18.8, 11.4]]), // roof bar (scrambled #0)
            mk(vec![[18.8, 11.4], [18.1, 13.0]]), // split right hook
            mk(vec![[12.0, 14.5], [17.8, 14.5]]), // inner top bar
            mk(vec![[14.9, 14.5], [14.9, 19.6]]), // inner vertical
            mk(vec![[11.2, 11.3], [10.0, 13.2]]), // left drop (scrambled late)
            mk(vec![[14.8, 10.0], [15.1, 11.2]]), // crown dot
        ]);
        assert!(
            top_y(&bao[0]) <= 10.2 && left_x(&bao[0]) >= 14.5,
            "bao crown must be #0; got {:?}",
            bao.iter()
                .map(|s| (left_x(s), right_x(s), top_y(s), bot_y(s)))
                .collect::<Vec<_>>()
        );
        assert!(
            right_x(&bao[1]) <= 11.3 && top_y(&bao[1]) >= 11.0,
            "bao left drop must be #1"
        );
        assert!(
            left_x(&bao[2]) >= 11.0 && right_x(&bao[2]) >= 18.5,
            "bao bar must be #2"
        );
        assert!(
            right_x(&bao[3]) >= 18.0 && bot_y(&bao[3]) <= 13.2,
            "bao hook must be #3"
        );

        // 2. `冖` (`军`-like, no crown dot) with Kind::Extra on bar: left drop -> bar+Extra -> inner.
        let mi = run(vec![
            mk(vec![[11.4, 10.5], [18.6, 10.5], [18.0, 12.6]]), // fused 横钩
            mk_extra(vec![[11.5, 10.6], [18.5, 10.6]]),         // Extra pass
            mk(vec![[12.0, 14.0], [17.8, 14.0]]),               // inner
            mk(vec![[14.9, 14.0], [14.9, 19.8]]),               // inner stem
            mk(vec![[11.2, 10.3], [10.0, 12.3]]),               // left drop
        ]);
        assert_eq!(mi.len(), 5, "Kind::Extra must be conserved");
        assert!(
            right_x(&mi[0]) <= 11.3,
            "mi left drop must precede roof bar"
        );
        assert!(
            right_x(&mi[1]) >= 18.4 && mi[2].kind == Kind::Extra,
            "mi roof bar must be #1 followed immediately by its Kind::Extra pass"
        );

        // 3. `穴` (`空`-like): crown -> left drop -> bar -> hook -> 八 pie -> 八 na -> inner.
        let xue = run(vec![
            mk(vec![[16.0, 12.8], [18.2, 14.4]]), // 八 na (scrambled #0)
            mk(vec![[12.0, 12.6], [10.0, 15.2]]), // 八 pie
            mk(vec![[14.8, 16.5], [14.8, 19.8]]), // inner 工 stem
            mk(vec![[11.6, 19.8], [18.4, 19.8]]), // inner 工 base
            mk(vec![[11.4, 11.4], [18.8, 11.4], [18.0, 13.4]]), // 横钩
            mk(vec![[11.2, 11.3], [10.1, 13.3]]), // left drop
            mk(vec![[14.8, 10.0], [15.1, 11.2]]), // crown dot
        ]);
        assert!(top_y(&xue[0]) <= 10.2, "xue crown must be #0");
        assert!(right_x(&xue[1]) <= 11.3, "xue left drop must be #1");
        assert!(
            right_x(&xue[2]) >= 18.4 && bot_y(&xue[2]) <= 13.6,
            "xue 横钩 must be #2"
        );
        assert!(
            left_x(&xue[3]) <= 10.2 && bot_y(&xue[3]) >= 14.8,
            "xue 八 pie must be #3"
        );
        assert!(
            left_x(&xue[4]) >= 15.8 && right_x(&xue[4]) >= 18.0,
            "xue 八 na must be #4"
        );

        // 4. `雨字头` (`雷`-like scrambled): top -> left -> bar -> hook -> stem -> left dots -> right dots -> lower.
        let yu = run(vec![
            mk(vec![[16.0, 12.6], [17.4, 13.4]]), // right dot (scrambled #0)
            mk(vec![[12.0, 12.6], [13.5, 13.4]]), // left dot
            mk(vec![[14.9, 10.3], [14.9, 14.2]]), // center stem
            mk(vec![[11.2, 11.6], [19.0, 11.6]]), // canopy bar
            mk(vec![[19.0, 11.85], [18.4, 13.4]]), // canopy hook
            mk(vec![[11.5, 15.2], [18.5, 15.2]]), // lower top bar
            mk(vec![[11.5, 15.2], [11.5, 19.6]]), // lower stem
            mk(vec![[11.0, 11.5], [9.8, 13.6]]),  // left drop
            mk(vec![[11.8, 10.0], [18.2, 10.0]]), // yu top bar
        ]);
        assert!(
            top_y(&yu[0]) <= 10.2 && right_x(&yu[0]) - left_x(&yu[0]) >= 6.0,
            "yu top #0"
        );
        assert!(right_x(&yu[1]) <= 11.2, "yu left drop #1");
        assert!(
            right_x(&yu[2]) >= 18.8 && (top_y(&yu[2]) - 11.6).abs() < 0.2,
            "yu bar #2"
        );
        assert!(
            left_x(&yu[3]) >= 18.2 && bot_y(&yu[3]) <= 13.6,
            "yu hook #3"
        );
        assert!((left_x(&yu[4]) - 14.9).abs() < 0.3, "yu stem #4");
        assert!(right_x(&yu[5]) <= 14.0, "yu left dot #5");
        assert!(left_x(&yu[6]) >= 15.5, "yu right dot #6");

        // 5. Negative `亠` (`立`/`主`-like, no hook witness & no left drop) must not match Rule 0h-2.
        let tou = run(vec![
            mk(vec![[14.8, 10.0], [15.1, 11.5]]), // top dot
            mk(vec![[10.6, 12.2], [19.0, 12.2]]), // flat wide bar (no hook!)
            mk(vec![[14.9, 12.2], [14.9, 19.2]]), // center stem
            mk(vec![[10.0, 19.2], [19.6, 19.2]]), // base bar
        ]);
        assert_eq!(tou.len(), 4);
        assert!(top_y(&tou[0]) <= 10.2, "tou keeps dot first");
        assert!(
            (top_y(&tou[1]) - 12.2).abs() < 0.2,
            "tou keeps flat bar second"
        );

        // 6. Negative `艹` (`花`-like, stems protrude above horizontal bar) must not match Rule 0h.
        let cao = run(vec![
            mk(vec![[12.8, 10.0], [13.0, 13.0]]), // left stem above bar
            mk(vec![[16.8, 10.0], [16.5, 13.0]]), // right stem above bar
            mk(vec![[10.0, 11.5], [19.6, 11.5]]), // horizontal bar
            mk(vec![[10.4, 14.0], [10.4, 19.6]]), // lower stroke
            mk(vec![[18.8, 14.0], [18.8, 19.6]]), // lower stroke
        ]);
        assert_eq!(cao.len(), 5);
        assert!(
            bot_y(&cao[0]) <= 13.5 && bot_y(&cao[1]) <= 13.5,
            "cao keeps grass head intact"
        );

        // 7. `宀` with merged upward-traced right hook ordered before bar (`[upward_hook, bar]`,
        //    0.05 mm from bar end `[18.8, 11.4]`): bar_start_ok & hook_witness must still match.
        let bao_rev_hook = run(vec![
            mk(vec![[18.1, 13.0], [18.8, 11.45]]), // upward-traced short hook merged first
            mk(vec![[11.4, 11.4], [18.8, 11.4]]),  // roof bar
            mk(vec![[12.0, 14.5], [17.8, 14.5]]),  // inner top bar
            mk(vec![[14.9, 14.5], [14.9, 19.6]]),  // inner stem
            mk(vec![[11.2, 11.3], [10.0, 13.2]]),  // left drop (scrambled late)
            mk(vec![[14.8, 10.0], [15.1, 11.2]]),  // crown dot
        ]);
        assert!(
            top_y(&bao_rev_hook[0]) <= 10.2 && left_x(&bao_rev_hook[0]) >= 14.5,
            "bao_rev_hook crown must be #0"
        );
        assert!(
            right_x(&bao_rev_hook[1]) <= 11.3 && top_y(&bao_rev_hook[1]) >= 11.0,
            "bao_rev_hook left drop must be #1"
        );
        assert!(
            left_x(&bao_rev_hook[2]) >= 11.0 && right_x(&bao_rev_hook[2]) >= 18.5,
            "bao_rev_hook roof bar must be #2"
        );

        // 8. `雨字头` with upward-traced split hook and 4 drops (left pair before right pair).
        let yu_up_hook = run(vec![
            mk(vec![[16.0, 13.4], [17.4, 14.1]]), // right lower dot (scrambled #0)
            mk(vec![[16.0, 12.2], [17.3, 12.8]]), // right upper dot
            mk(vec![[12.0, 13.4], [13.5, 14.1]]), // left lower dot
            mk(vec![[12.0, 12.2], [13.4, 12.8]]), // left upper dot
            mk(vec![[14.9, 10.3], [14.9, 14.2]]), // center stem
            mk(vec![[11.2, 11.6], [19.0, 11.6]]), // canopy bar
            mk(vec![[18.4, 13.4], [19.0, 11.85]]), // upward-traced split hook
            mk(vec![[11.5, 15.2], [18.5, 15.2]]), // lower bar
            mk(vec![[11.5, 15.2], [11.5, 19.6]]), // lower stem
            mk(vec![[11.0, 11.5], [9.8, 13.6]]),  // left drop
            mk(vec![[11.8, 10.0], [18.2, 10.0]]), // yu top bar
        ]);
        assert!(top_y(&yu_up_hook[0]) <= 10.2, "yu_up_hook top #0");
        assert!(right_x(&yu_up_hook[1]) <= 11.2, "yu_up_hook left drop #1");
        assert!(
            right_x(&yu_up_hook[2]) >= 18.8 && (top_y(&yu_up_hook[2]) - 11.6).abs() < 0.2,
            "yu_up_hook bar #2"
        );
        assert!(
            left_x(&yu_up_hook[3]) >= 18.2 && bot_y(&yu_up_hook[3]) <= 13.6,
            "yu_up_hook upward hook #3"
        );
        assert!(
            (left_x(&yu_up_hook[4]) - 14.9).abs() < 0.3,
            "yu_up_hook stem #4"
        );
        assert!(
            right_x(&yu_up_hook[5]) <= 14.0 && right_x(&yu_up_hook[6]) <= 14.0,
            "yu_up_hook left dots #5/#6"
        );
        assert!(
            left_x(&yu_up_hook[7]) >= 15.5 && left_x(&yu_up_hook[8]) >= 15.5,
            "yu_up_hook right dots #7/#8"
        );

        // 9. Negative: `亠` + left drop with a flat wide bar (NO hook witness) must not match Rule 0h-2.
        let tou_drop = run(vec![
            mk(vec![[14.8, 10.0], [15.1, 11.2]]), // top dot
            mk(vec![[11.4, 11.4], [18.8, 11.4]]), // flat wide bar (no hook)
            mk(vec![[12.0, 14.5], [17.8, 14.5]]), // inner top bar
            mk(vec![[14.9, 14.5], [14.9, 19.6]]), // inner stem
            mk(vec![[11.2, 11.3], [10.0, 13.2]]), // left drop (last)
        ]);
        assert_eq!(tou_drop.len(), 5);
        assert!(
            top_y(&tou_drop[0]) <= 10.2 && (top_y(&tou_drop[1]) - 11.4).abs() < 0.2,
            "hookless 亠+drop must not hoist left drop ahead of bar via Rule 0h-2"
        );

        // 10. All-`Kind::Native` roof keeps zero travel allowance (no canonical detour).
        let mk_native = |pts: Vec<[f64; 2]>| Stroke {
            kind: Kind::Native,
            pressure: vec![128; pts.len()],
            color: [0, 0, 0],
            is_dot_dab: false,
            pts: pts.into_iter().map(|[x, y]| [x, h_mm - y]).collect(),
            closed: false,
            widths: None,
        };
        // Raw order [bar_hook, crown, drop, inner_bar, inner_stem] travels ~13.64 mm
        // vs canonical [crown, drop, bar_hook, inner_bar, inner_stem] ~15.36 mm.
        let native_bao = run(vec![
            mk_native(vec![[11.4, 11.4], [18.8, 11.4], [18.1, 13.0]]),
            mk_native(vec![[14.8, 10.0], [15.1, 11.2]]),
            mk_native(vec![[11.2, 11.3], [10.0, 13.2]]),
            mk_native(vec![[12.0, 14.5], [17.8, 14.5]]),
            mk_native(vec![[14.9, 14.5], [14.9, 19.6]]),
        ]);
        assert!(
            left_x(&native_bao[0]) >= 11.0 && right_x(&native_bao[0]) >= 18.5,
            "all-Native roof must keep shorter raw travel order [bar_hook, crown, ...] rather than hoisting crown"
        );
    }

    #[test]
    fn rule_0i_ge_diagonal_hook_and_dot_order_and_guards() {
        let cancel = Cancellation::default();
        let h_mm = 30.0;
        let mk = |pts: Vec<[f64; 2]>| Stroke {
            kind: Kind::Centerline,
            pressure: vec![128; pts.len()],
            color: [0, 0, 0],
            is_dot_dab: false,
            pts: pts.into_iter().map(|[x, y]| [x, h_mm - y]).collect(),
            closed: false,
            widths: None,
        };
        let mk_extra = |pts: Vec<[f64; 2]>| Stroke {
            kind: Kind::Extra,
            pressure: vec![128; pts.len()],
            color: [0, 0, 0],
            is_dot_dab: false,
            pts: pts.into_iter().map(|[x, y]| [x, h_mm - y]).collect(),
            closed: false,
            widths: None,
        };
        let mk_native = |pts: Vec<[f64; 2]>| Stroke {
            kind: Kind::Native,
            pressure: vec![128; pts.len()],
            color: [0, 0, 0],
            is_dot_dab: false,
            pts: pts.into_iter().map(|[x, y]| [x, h_mm - y]).collect(),
            closed: false,
            widths: None,
        };
        let run = |strokes: Vec<Stroke>| -> Vec<Stroke> {
            let n = strokes.len();
            let mut proj = Project {
                width_mm: 40.0,
                height_mm: h_mm,
                strokes,
                blocks: Vec::new(),
                page_meta: None,
            };
            proj.arrange(&cancel).unwrap();
            assert_eq!(proj.strokes.len(), n, "stroke conservation violated");
            proj.strokes
        };
        let top_y = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| h_mm - p[1])
                .fold(f64::INFINITY, f64::min)
        };
        let bot_y = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| h_mm - p[1])
                .fold(f64::NEG_INFINITY, f64::max)
        };
        let left_x = |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min);
        let right_x = |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max);

        // 1. `戈` scrambled: [斜钩, 撇, 横, 点] -> [横, 斜钩, 撇, 点].
        let ge = run(vec![
            mk(vec![[13.0, 10.0], [16.5, 17.5], [19.0, 19.6], [19.8, 16.8]]), // 斜钩
            mk(vec![[17.6, 14.0], [14.0, 17.0], [10.4, 19.4]]),               // 撇
            mk(vec![[10.0, 13.6], [18.2, 13.0]]),                             // 横
            mk(vec![[15.2, 10.8], [16.6, 12.0]]),                             // 右上末点
        ]);
        assert!(left_x(&ge[0]) <= 10.2 && bot_y(&ge[0]) <= 14.0, "ge bar #0");
        assert!(
            right_x(&ge[1]) >= 19.5 && bot_y(&ge[1]) >= 19.2,
            "ge hook #1"
        );
        assert!(
            left_x(&ge[2]) <= 10.6 && bot_y(&ge[2]) >= 19.0 && top_y(&ge[2]) >= 13.8,
            "ge pie #2"
        );
        assert!(
            top_y(&ge[3]) <= 11.0 && bot_y(&ge[3]) <= 12.5 && left_x(&ge[3]) >= 15.0,
            "ge final dot #3"
        );

        // 2. `弋` with `Kind::Extra` on bar and dot fed first: [横, Extra, 斜钩, 点].
        let yi = run(vec![
            mk(vec![[15.8, 10.8], [17.4, 12.4]]),
            mk(vec![[13.2, 10.0], [16.8, 17.5], [19.2, 19.6], [19.8, 16.8]]),
            mk(vec![[10.0, 13.8], [18.2, 13.0]]),
            mk_extra(vec![[10.1, 13.9], [18.1, 13.1]]),
        ]);
        assert_eq!(yi.len(), 4);
        assert!(left_x(&yi[0]) <= 10.2, "yi bar #0");
        assert_eq!(yi[1].kind, Kind::Extra, "yi Extra stays paired after bar");
        assert!(right_x(&yi[2]) >= 19.5, "yi hook #2");
        assert!(top_y(&yi[3]) <= 11.0 && bot_y(&yi[3]) <= 12.8, "yi dot #3");

        // 3. `戊`-like split `斜撇` sorted top-to-bottom between `斜钩` and `右上末点`.
        let wu_split = run(vec![
            mk(vec![[16.0, 10.6], [17.2, 11.8]]), // dot
            mk(vec![[15.8, 16.6], [12.4, 19.0]]), // lower pie
            mk(vec![[18.0, 13.8], [16.2, 16.0]]), // upper pie
            mk(vec![[14.2, 10.0], [17.2, 17.5], [19.4, 19.6], [19.8, 16.8]]), // 斜钩
            mk(vec![[10.0, 13.2], [18.2, 12.8]]), // 横
        ]);
        assert!(left_x(&wu_split[0]) <= 10.2, "wu bar #0");
        assert!(right_x(&wu_split[1]) >= 19.5, "wu hook #1");
        assert!(top_y(&wu_split[2]) <= 14.2, "wu upper pie #2");
        assert!(top_y(&wu_split[3]) >= 16.2, "wu lower pie #3");
        assert!(
            top_y(&wu_split[4]) <= 11.0 && bot_y(&wu_split[4]) <= 12.2,
            "wu dot #4"
        );

        // 4. Negative `犬`-like (`捺` does not curl upward: p1.y == b.bottom) must not match.
        let quan = run(vec![
            mk(vec![[16.2, 10.4], [17.4, 11.6]]),               // dot
            mk(vec![[14.0, 13.6], [19.6, 19.6]]),               // flat 捺 (no upward hook curl)
            mk(vec![[10.0, 13.6], [18.8, 13.4]]),               // bar
            mk(vec![[14.0, 10.0], [13.2, 15.0], [10.2, 19.6]]), // pie
        ]);
        assert_eq!(quan.len(), 4);
        assert!(
            top_y(&quan[0]) <= 10.6 && bot_y(&quan[0]) <= 12.0,
            "犬-like dot must not be moved to end by Rule 0i"
        );

        // 5. All-`Kind::Native` `戈` keeps shorter raw travel order (zero canonical allowance).
        // Raw [hook, dot, bar, pie]:
        //   (19.8,16.8)->(15.2,10.8)=7.57 + (16.6,12.0)->(10.0,13.6)=6.79 + (18.2,13.0)->(17.6,14.0)=1.17 = 15.53 mm
        // Canonical [bar, hook, pie, dot]:
        //   (18.2,13.0)->(13.0,10.0)=6.00 + (19.8,16.8)->(17.6,14.0)=3.56 + (10.4,19.4)->(15.2,10.8)=9.85 = 19.41 mm
        let native_ge = run(vec![
            mk_native(vec![[13.0, 10.0], [16.5, 17.5], [19.0, 19.6], [19.8, 16.8]]),
            mk_native(vec![[15.2, 10.8], [16.6, 12.0]]),
            mk_native(vec![[10.0, 13.6], [18.2, 13.0]]),
            mk_native(vec![[17.6, 14.0], [14.0, 17.0], [10.4, 19.4]]),
        ]);
        assert!(
            right_x(&native_ge[0]) >= 19.5 && bot_y(&native_ge[0]) >= 19.2,
            "all-Native 戈 must keep shorter raw travel order [hook, dot, bar, pie]"
        );

        // 6. Negative `电`/`屯`-like `竖弯钩`: bottom valley sits near `16.8` (< `c_left + 0.86*cw = 18.43`),
        //    so `Rule 0i` must not treat it as `斜钩` or push a top-right dot past it.
        let dian_like = run(vec![
            mk(vec![
                [14.0, 10.0],
                [14.0, 19.2],
                [17.0, 19.6],
                [19.6, 19.2],
                [19.8, 16.8],
            ]), // 竖弯钩 (valley avg x ≈ 16.87 < 18.43)
            mk(vec![[16.0, 10.8], [17.4, 12.2]]), // top-right dot
            mk(vec![[10.0, 13.2], [17.6, 13.2]]), // inner bar
            mk(vec![[10.0, 13.2], [10.0, 16.6]]), // inner left stem
        ]);
        assert_eq!(dian_like.len(), 4);
        assert!(
            bot_y(&dian_like[0]) >= 19.2 && right_x(&dian_like[0]) >= 19.5,
            "竖弯钩 must not be delayed behind inner bar by Rule 0i"
        );

        // 7. Negative `凤`-like `横斜钩` (`⺄`): upper shelf reaches far right (`up_max_x - b.left ≈ 0.53*cw > 0.22*cw`),
        //    so `Rule 0i` must keep `横斜钩` ahead of inner `又`.
        let feng_like = run(vec![
            mk(vec![[10.0, 10.0], [9.6, 19.6]]),
            mk(vec![[12.5, 10.4], [17.8, 10.4], [18.6, 19.4], [19.8, 17.0]]),
            mk(vec![[12.6, 13.5], [16.2, 13.5], [13.0, 19.0]]),
        ]);
        assert_eq!(feng_like.len(), 3);
        assert!(
            right_x(&feng_like[1]) >= 19.5 && top_y(&feng_like[1]) <= 10.6,
            "凤-like 横斜钩 must stay #1 ahead of inner 又"
        );

        // 8. Positive `低`-like `氐` with bottom dot fed before `斜钩` -> `[core+bar] -> 斜钩 -> 底点`.
        let di_like = run(vec![
            mk(vec![[15.4, 17.8], [16.8, 19.4]]), // bottom dot (scrambled #0)
            mk(vec![[15.2, 10.8], [17.8, 17.8], [19.2, 19.6], [19.8, 17.0]]), // 斜钩
            mk(vec![[10.0, 10.6], [9.6, 19.2]]),  // left 亻
            mk(vec![[12.2, 13.6], [18.6, 13.2]]), // crossing horizontal bar
        ]);
        assert_eq!(di_like.len(), 4);
        assert!(
            right_x(&di_like[0]) <= 10.5,
            "低-like left 亻 must stay #0 before crossing bar"
        );
        assert!(
            left_x(&di_like[1]) >= 11.8 && right_x(&di_like[1]) >= 18.0,
            "低-like crossing bar must be #1 before 斜钩"
        );
        assert!(
            right_x(&di_like[2]) >= 19.5 && bot_y(&di_like[2]) >= 19.2,
            "低-like 斜钩 must be #2 (second-to-last)"
        );
        assert!(
            top_y(&di_like[3]) >= 17.5
                && left_x(&di_like[3]) >= 15.0
                && right_x(&di_like[3]) <= 17.2,
            "低-like bottom dot must be #3 (last)"
        );

        // 9. `Kind::Extra` directly inside the `斜钩` batch stays conserved in place.
        let mut hook_extra_in = vec![
            mk(vec![[15.4, 10.4], [17.0, 12.2]]), // top-right dot
            mk(vec![[12.8, 10.2], [17.6, 17.8], [19.0, 19.6], [19.6, 17.2]]), // 斜钩
            mk(vec![[10.0, 13.0], [18.8, 12.4]]), // long cross bar
        ];
        let mut hook_extra = mk(vec![[17.6, 17.8], [19.0, 19.6]]);
        hook_extra.kind = Kind::Extra;
        hook_extra_in.push(hook_extra);
        let hook_extra_out = run(hook_extra_in);
        assert_eq!(hook_extra_out.len(), 4);
        assert_eq!(
            hook_extra_out
                .iter()
                .filter(|s| s.kind == Kind::Extra)
                .count(),
            1,
            "Kind::Extra attached to 斜钩 batch must be conserved"
        );

        // 10. Two bottom dots (`di_dots.len() > 1`) must NOT fire the `氐` single-dot rule.
        let two_di_dots = run(vec![
            mk(vec![[15.0, 17.8], [16.0, 19.2]]), // bottom dot #1 (scrambled)
            mk(vec![[16.8, 17.8], [17.8, 19.2]]), // bottom dot #2 (scrambled)
            mk(vec![[15.2, 10.8], [17.8, 17.8], [19.2, 19.6], [19.8, 17.0]]), // 斜钩
            mk(vec![[10.0, 10.6], [9.6, 19.2]]),  // left 亻
            mk(vec![[12.2, 13.6], [18.6, 13.2]]), // crossing bar
        ]);
        assert_eq!(two_di_dots.len(), 5);
        assert!(
            !(top_y(&two_di_dots[4]) >= 17.5
                && right_x(&two_di_dots[3]) >= 19.5
                && bot_y(&two_di_dots[3]) >= 19.2),
            "two bottom dots must not trigger single-dot 氐 reordering"
        );
    }

    #[test]
    fn rule_0j_min_and_xin_bottom_radicals_order_and_guards() {
        let height_mm = 40.0;
        let mk = |pts_down: Vec<[f64; 2]>| Stroke {
            pts: pts_down
                .into_iter()
                .map(|[x, y]| [x, height_mm - y])
                .collect(),
            closed: false,
            kind: Kind::Centerline,
            pressure: Vec::new(),
            is_dot_dab: false,
            color: [0, 0, 0],
            widths: None,
        };
        let run = |strokes: Vec<Stroke>| -> Vec<Stroke> {
            let mut page = Project {
                width_mm: 40.0,
                height_mm,
                strokes,
                blocks: vec![],
                page_meta: None,
            };
            page.arrange(&Cancellation::default()).unwrap();
            page.strokes
        };
        let left_x = |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min);
        let right_x = |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max);
        let top_y = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| height_mm - p[1])
                .fold(f64::INFINITY, f64::min)
        };
        let bot_y = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| height_mm - p[1])
                .fold(f64::NEG_INFINITY, f64::max)
        };
        let cx = |s: &Stroke| 0.5 * (left_x(s) + right_x(s));

        // 1. Standalone `皿` scrambled (`[bottom bar, mid-R, ┐, mid-L, left]`) with > 0.21mm gaps
        //    so each stroke forms its own batch -> `[left, ┐, mid-L, mid-R, bottom bar]`.
        let min_solo = run(vec![
            mk(vec![[10.0, 19.6], [20.0, 19.6]]),
            mk(vec![[15.8, 11.4], [15.8, 19.2]]),
            mk(vec![[12.0, 10.2], [17.9, 10.2], [17.9, 19.2]]),
            mk(vec![[13.8, 11.4], [13.8, 19.2]]),
            mk(vec![[11.4, 11.4], [11.4, 19.2]]),
        ]);
        assert_eq!(min_solo.len(), 5);
        assert!(cx(&min_solo[0]) < 12.0, "left stem must be #0");
        assert!(
            right_x(&min_solo[1]) >= 17.5 && top_y(&min_solo[1]) <= 10.6,
            "┐ must be #1"
        );
        assert!(
            cx(&min_solo[2]) < cx(&min_solo[3]),
            "mid-L must precede mid-R"
        );
        assert!(
            top_y(&min_solo[4]) >= 19.2 && right_x(&min_solo[4]) >= 19.5,
            "base bar must be last"
        );

        // 2. Compound `皿字底` (`盖`-like) with `Kind::Extra` on bottom bar conserved.
        let mut extra_bar = mk(vec![[10.0, 19.0], [20.0, 19.0]]);
        extra_bar.kind = Kind::Extra;
        let min_comp = run(vec![
            extra_bar,
            mk(vec![[15.8, 15.8], [15.8, 18.6]]),
            mk(vec![[12.0, 15.2], [17.9, 15.2], [17.9, 18.6]]),
            mk(vec![[13.8, 15.8], [13.8, 18.6]]),
            mk(vec![[11.4, 15.8], [11.4, 18.6]]),
            mk(vec![[15.0, 10.0], [15.0, 14.8]]), // upper `土` stem
            mk(vec![[12.0, 12.4], [18.0, 12.4]]), // upper `土` crossbar
        ]);
        assert_eq!(min_comp.len(), 7);
        assert_eq!(
            min_comp.iter().filter(|s| s.kind == Kind::Extra).count(),
            1,
            "Kind::Extra on 皿 base bar must be conserved"
        );
        assert!(
            bot_y(&min_comp[0]) <= 14.9 && bot_y(&min_comp[1]) <= 14.9,
            "upper component first"
        );
        assert!(
            cx(&min_comp[2]) < 12.0 && top_y(&min_comp[2]) >= 15.5,
            "left stem after upper"
        );
        assert!(
            cx(&min_comp[4]) < cx(&min_comp[5]),
            "mid-L before mid-R in compound 皿"
        );
        assert!(top_y(&min_comp[6]) >= 18.8, "base bar emitted last");
        assert_eq!(
            min_comp[6].kind,
            Kind::Extra,
            "Kind::Extra must remain attached to final 皿 base bar"
        );

        // 3. Split-corner `盐`-like `皿字底` (`上横 + 右竖`) with an upper horizontal bar.
        let min_split = run(vec![
            mk(vec![[10.0, 19.0], [20.0, 19.0]]),
            mk(vec![[15.8, 15.8], [15.8, 18.6]]),
            mk(vec![[12.0, 15.2], [17.6, 15.2]]), // top bar
            mk(vec![[17.9, 15.5], [17.9, 18.6]]), // right wall
            mk(vec![[13.8, 15.8], [13.8, 18.6]]),
            mk(vec![[11.4, 15.8], [11.4, 18.6]]),
            mk(vec![[15.0, 10.0], [15.0, 14.8]]), // upper `土` stem
            mk(vec![[12.0, 12.4], [18.0, 12.4]]), // upper `土` crossbar (also matches `tops`)
        ]);
        assert_eq!(min_split.len(), 8);
        assert!(
            bot_y(&min_split[0]) <= 14.9 && bot_y(&min_split[1]) <= 14.9,
            "upper component first"
        );
        assert!(cx(&min_split[2]) < 12.0, "left stem before split ┐");
        assert!(
            bot_y(&min_split[3]) <= 15.4 && right_x(&min_split[3]) >= 17.4,
            "split top bar #3"
        );
        assert!(left_x(&min_split[4]) >= 17.7, "split right wall #4");
        assert!(cx(&min_split[5]) < cx(&min_split[6]), "mid-L before mid-R");
        assert!(top_y(&min_split[7]) >= 18.8, "base bar last");

        // 4. Standalone `心` (full 4-stroke cell) -> `[left dot, 卧钩, mid dot, right dot]`.
        let xin_solo = run(vec![
            mk(vec![[18.2, 13.8], [19.8, 16.6]]), // right dot (scrambled #0)
            mk(vec![[13.6, 10.4], [15.2, 12.4]]), // mid dot
            mk(vec![[12.4, 13.6], [14.2, 19.6], [17.2, 19.2], [17.6, 16.4]]), // 卧钩
            mk(vec![[11.3, 14.2], [10.0, 18.6]]), // left dot
        ]);
        assert_eq!(xin_solo.len(), 4);
        assert!(right_x(&xin_solo[0]) <= 11.5, "left dot must be #0");
        assert!(
            bot_y(&xin_solo[1]) >= 19.4 && right_x(&xin_solo[1]) >= 17.4,
            "卧钩 must be #1"
        );
        assert!(top_y(&xin_solo[2]) <= 10.5, "mid dot must be #2");
        assert!(left_x(&xin_solo[3]) >= 18.0, "right dot must be #3");

        // 4b. Standalone `心` with `Kind::Extra` pass on 卧钩 and detached hook tip (`tip_ids`).
        let hook = mk(vec![[12.4, 13.6], [14.2, 19.6], [17.2, 19.2]]);
        let mut extra_hook = mk(vec![[12.5, 13.8], [14.3, 19.55], [17.1, 19.1]]);
        extra_hook.kind = Kind::Extra;
        let xin_tip = run(vec![
            mk(vec![[18.2, 13.8], [19.8, 16.6]]),    // right dot
            mk(vec![[13.6, 10.4], [15.2, 12.4]]),    // mid dot
            mk(vec![[17.42, 16.2], [17.40, 19.05]]), // detached hook tip (>0.21mm gap from hook end)
            hook,
            extra_hook,
            mk(vec![[11.7, 14.2], [10.0, 18.6]]), // left dot (width 1.7mm >= 0.18*rh keeps single cell)
        ]);
        assert_eq!(xin_tip.len(), 6);
        assert!(right_x(&xin_tip[0]) <= 11.8, "left dot must lead xin_tip");
        assert!(
            bot_y(&xin_tip[1]) >= 19.4 && xin_tip[1].kind == Kind::Centerline,
            "primary 卧钩 at #1"
        );
        assert_eq!(
            xin_tip[2].kind,
            Kind::Extra,
            "卧钩 Kind::Extra compensation pass must stay paired at #2"
        );
        assert!(
            left_x(&xin_tip[3]) >= 17.0 && right_x(&xin_tip[3]) <= 17.8,
            "hook tip must follow 卧钩 batch at #3"
        );
        assert!(
            top_y(&xin_tip[4]) <= 10.5,
            "mid dot must follow hook tip at #4"
        );
        assert!(
            left_x(&xin_tip[5]) >= 18.0,
            "right dot must end xin_tip at #5"
        );

        // 5. Standalone `心` right subcell (`[mid, 卧钩, right]`) -> `[卧钩, mid, right]`.
        let xin_sub = run(vec![
            mk(vec![[12.4, 10.0], [14.2, 12.2]]), // mid dot
            mk(vec![[17.8, 13.8], [19.6, 16.8]]), // right dot
            mk(vec![[10.2, 13.2], [12.4, 19.6], [16.2, 19.2], [16.8, 16.2]]), // 卧钩
        ]);
        assert_eq!(xin_sub.len(), 3);
        assert!(bot_y(&xin_sub[0]) >= 19.4, "卧钩 must lead right subcell");
        assert!(top_y(&xin_sub[1]) <= 10.4, "mid dot must follow 卧钩");
        assert!(left_x(&xin_sub[2]) >= 17.4, "right dot must be last");

        // 6. Compound `想`/`忠`-like `心字底` with central vertical stem ending above hook basin.
        let xin_comp = run(vec![
            mk(vec![[10.8, 17.2], [10.0, 19.6]]), // left dot (scrambled #0)
            mk(vec![[18.2, 16.6], [19.8, 18.2]]), // right dot
            mk(vec![[14.4, 16.6], [15.6, 17.6]]), // mid dot
            mk(vec![[12.2, 16.8], [14.0, 19.8], [17.0, 19.5], [17.4, 17.6]]), // 卧钩
            mk(vec![[11.2, 11.4], [18.2, 11.4]]), // upper 口 top
            mk(vec![[14.8, 10.0], [14.8, 17.6]]), // upper `中` stem ending well above basin
        ]);
        assert_eq!(xin_comp.len(), 6);
        assert!(
            top_y(&xin_comp[0]) <= 12.0 && top_y(&xin_comp[1]) <= 12.0,
            "upper component first"
        );
        assert!(right_x(&xin_comp[2]) <= 11.2, "left dot #2");
        assert!(
            bot_y(&xin_comp[3]) >= 19.6 && right_x(&xin_comp[3]) >= 17.2,
            "卧钩 #3"
        );
        assert!(
            cx(&xin_comp[4]) < cx(&xin_comp[5]),
            "mid dot before right dot"
        );

        // 7. All-`Kind::Native` `皿` and `心` subcell keep raw travel order (zero canonical allowance).
        let mut native_min = vec![
            mk(vec![[11.4, 11.4], [11.4, 19.2]]),
            mk(vec![[12.0, 10.2], [17.9, 10.2], [17.9, 19.2]]),
            mk(vec![[15.8, 11.4], [15.8, 19.2]]),
            mk(vec![[13.8, 11.4], [13.8, 19.2]]),
            mk(vec![[10.0, 19.6], [20.0, 19.6]]),
        ];
        for s in &mut native_min {
            s.kind = Kind::Native;
        }
        let native_out = run(native_min);
        assert_eq!(native_out.len(), 5);
        assert!(
            cx(&native_out[2]) > cx(&native_out[3]),
            "native-only 皿 must not force canonical order"
        );
        let mut native_xin = vec![
            mk(vec![[12.4, 10.0], [14.2, 12.2]]),
            mk(vec![[10.2, 13.2], [12.4, 19.6], [16.2, 19.2], [16.8, 16.2]]),
            mk(vec![[17.8, 13.8], [19.6, 16.8]]),
        ];
        for s in &mut native_xin {
            s.kind = Kind::Native;
        }
        let native_xin_out = run(native_xin);
        assert_eq!(native_xin_out.len(), 3);
        assert!(
            top_y(&native_xin_out[0]) <= 10.4,
            "native-only 心 subcell must keep raw mid-dot-first travel order"
        );

        // 8. Negative controls: `四`-like (no right bar overhang) & `必`-like (piercing pie).
        let si_like = run(vec![
            mk(vec![[10.0, 19.6], [18.0, 19.6]]), // bar.right == frame.right (no overhang)
            mk(vec![[15.8, 11.4], [15.8, 19.2]]),
            mk(vec![[12.0, 10.2], [17.9, 10.2], [17.9, 19.2]]),
            mk(vec![[13.8, 11.4], [13.8, 19.2]]),
            mk(vec![[11.4, 11.4], [11.4, 19.2]]),
        ]);
        assert_eq!(si_like.len(), 5);
        assert!(
            !(cx(&si_like[0]) < 12.0
                && cx(&si_like[2]) < cx(&si_like[3])
                && top_y(&si_like[4]) >= 19.2),
            "enclosed 四 without bottom-bar overhang must not trigger Rule 0j-1"
        );

        let bi_like = run(vec![
            mk(vec![[10.8, 14.2], [10.0, 18.6]]), // left dot
            mk(vec![[13.6, 10.2], [15.2, 12.4]]), // mid dot
            mk(vec![[12.4, 13.6], [14.2, 19.6], [17.2, 19.2], [17.6, 16.4]]), // 卧钩
            mk(vec![[18.2, 13.8], [19.8, 16.6]]), // right dot
            mk(vec![[17.6, 10.0], [10.8, 19.8]]), // piercing pie reaching bottom
        ]);
        assert_eq!(bi_like.len(), 5);
        assert!(
            !(top_y(&bi_like[0]) <= 10.4
                && bot_y(&bi_like[0]) >= 19.6
                && right_x(&bi_like[1]) <= 11.2),
            "必-like piercing pie must not trigger Rule 0j-2"
        );
    }

    #[test]
    fn rule_0k_fire_four_dots_bottom_order_and_guards() {
        let height_mm = 40.0;
        let mk = |pts_down: Vec<[f64; 2]>| Stroke {
            pts: pts_down
                .into_iter()
                .map(|[x, y]| [x, height_mm - y])
                .collect(),
            closed: false,
            kind: Kind::Centerline,
            pressure: Vec::new(),
            is_dot_dab: false,
            color: [0, 0, 0],
            widths: None,
        };
        let run = |strokes: Vec<Stroke>| -> Vec<Stroke> {
            let mut page = Project {
                width_mm: 40.0,
                height_mm,
                strokes,
                blocks: vec![],
                page_meta: None,
            };
            page.arrange(&Cancellation::default()).unwrap();
            page.strokes
        };
        let left_x = |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min);
        let right_x = |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max);
        let top_y = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| height_mm - p[1])
                .fold(f64::INFINITY, f64::min)
        };
        let bot_y = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| height_mm - p[1])
                .fold(f64::NEG_INFINITY, f64::max)
        };
        let cx = |s: &Stroke| 0.5 * (left_x(s) + right_x(s));

        // 1. Standard 4-dot `照`-like compound with scrambled input order.
        let zhao_like = run(vec![
            mk(vec![[11.4, 17.6], [10.0, 19.4]]), // d1 (left dot, slanting down-left)
            mk(vec![[18.2, 18.0], [20.0, 19.8]]), // d4 (right dot)
            mk(vec![[15.8, 17.8], [17.0, 19.2]]), // d3
            mk(vec![[13.6, 18.0], [14.7, 19.3]]), // d2
            mk(vec![[11.5, 10.0], [18.5, 10.0]]), // upper bar
            mk(vec![[15.0, 10.2], [15.0, 15.8]]), // upper stem
        ]);
        assert_eq!(zhao_like.len(), 6);
        assert!(
            bot_y(&zhao_like[0]) <= 16.0 && bot_y(&zhao_like[1]) <= 16.0,
            "upper component must precede all four fire dots"
        );
        for w in zhao_like[2..6].windows(2) {
            assert!(
                cx(&w[0]) < cx(&w[1]),
                "four fire dots must emit strictly left-to-right"
            );
        }
        assert!(right_x(&zhao_like[2]) <= 11.6, "d1 must be #2");
        assert!(left_x(&zhao_like[5]) >= 18.0, "d4 must be #5");

        // 2. Fused left-pair (`熊`-64px-like 3 bottom batches) + `Kind::Extra` pass on d4.
        let d4 = mk(vec![[17.6, 18.2], [19.8, 19.8]]);
        let mut d4_extra = mk(vec![[17.7, 18.3], [19.7, 19.7]]);
        d4_extra.kind = Kind::Extra;
        let xiong_like = run(vec![
            d4,
            d4_extra,
            mk(vec![[10.0, 19.4], [12.8, 18.0]]), // fused left pair (w=2.8>=2.2, upward end ok)
            mk(vec![[14.8, 18.2], [16.4, 19.6]]), // d3
            mk(vec![[11.8, 10.0], [18.2, 10.0]]), // upper bar
            mk(vec![[15.0, 10.2], [15.0, 15.8]]), // upper stem
        ]);
        assert_eq!(xiong_like.len(), 6);
        assert!(
            bot_y(&xiong_like[0]) <= 16.0 && bot_y(&xiong_like[1]) <= 16.0,
            "upper component first for fused-left-pair 四点底"
        );
        assert!(left_x(&xiong_like[2]) <= 10.2, "fused left pair at #2");
        assert!(
            cx(&xiong_like[2]) < cx(&xiong_like[3]) && cx(&xiong_like[3]) < cx(&xiong_like[4]),
            "bottom fire batches must proceed left-to-right"
        );
        assert_eq!(xiong_like[4].kind, Kind::Centerline, "d4 primary at #4");
        assert_eq!(
            xiong_like[5].kind,
            Kind::Extra,
            "d4 Kind::Extra compensation pass must stay paired at #5"
        );

        // 3. All-`Kind::Native` input keeps raw travel order (zero canonical allowance):
        //    upper stem ends directly above `d4`, so `[bar, stem, d4, d3, d2, d1]` is strictly
        //    shorter than jumping back to `d1`.
        let mut native_fire = vec![
            mk(vec![[11.5, 10.0], [18.5, 10.0]]),
            mk(vec![[18.5, 10.2], [18.5, 15.8]]),
            mk(vec![[18.2, 18.0], [20.0, 19.8]]), // d4
            mk(vec![[15.8, 17.8], [17.0, 19.2]]), // d3
            mk(vec![[13.6, 18.0], [14.7, 19.3]]), // d2
            mk(vec![[11.4, 17.6], [10.0, 19.4]]), // d1
        ];
        for s in &mut native_fire {
            s.kind = Kind::Native;
        }
        let native_out = run(native_fire);
        assert_eq!(native_out.len(), 6);
        assert!(
            cx(&native_out[2]) > cx(&native_out[5]),
            "native-only fire-dot geometry must keep shorter right-to-left travel order"
        );

        // 4. Negative control: `⺗` (`慕`/`恭`-like) central vertical hook reaching bottom must be rejected.
        let gong_like = run(vec![
            mk(vec![[11.5, 10.0], [18.5, 10.0]]), // upper bar
            mk(vec![[15.0, 10.2], [15.0, 19.8]]), // central vertical stem reaching bottom
            mk(vec![[11.4, 17.6], [10.0, 19.4]]), // left dot
            mk(vec![[13.6, 18.0], [14.2, 19.2]]), // inner-left dot
            mk(vec![[18.2, 18.0], [20.0, 19.8]]), // right dot
        ]);
        assert_eq!(gong_like.len(), 5);
        assert!(
            !(top_y(&gong_like[0]) <= 10.4
                && bot_y(&gong_like[1]) >= 19.6
                && gong_like[2..5].windows(2).all(|w| cx(&w[0]) < cx(&w[1]))),
            "⺗ central vertical hook reaching bottom must not trigger Rule 0k"
        );

        // 5. Upper-to-bottom-left stem fused with leftmost dot (`焦`-64px-like):
        //    upper bar spans `[10.0, 18.5]` (`c_left = 10.0`, `cw = 10.0`) while the fused stem
        //    sits at `x = 11.0` (`0.10 * cw`), genuinely exercising both `is_center_hook == true`
        //    and the `is_upper_fused_left_dot == true` exemption.
        let jiao_fused = run(vec![
            mk(vec![[18.2, 18.0], [20.0, 19.8]]), // d4 (scrambled #0)
            mk(vec![[15.8, 17.8], [17.0, 19.2]]), // d3
            mk(vec![[13.6, 18.0], [14.7, 19.3]]), // d2
            mk(vec![[10.0, 10.0], [18.5, 10.0]]), // upper bar establishing c_left = 10.0
            mk(vec![[15.0, 10.2], [11.0, 19.4]]), // upper stem fused into d1 (left/p1.x = 11.0)
        ]);
        assert_eq!(jiao_fused.len(), 5);
        assert!(
            bot_y(&jiao_fused[0]) <= 19.6 && bot_y(&jiao_fused[1]) <= 19.6,
            "upper bar and fused upper+d1 stem must precede remaining fire dots"
        );
        for w in jiao_fused[2..5].windows(2) {
            assert!(
                cx(&w[0]) < cx(&w[1]),
                "remaining fire dots d2/d3/d4 must emit strictly left-to-right"
            );
        }
        assert!(left_x(&jiao_fused[4]) >= 18.0, "d4 must be emitted last");
    }

    #[test]
    fn rule_0a_nv_and_zi_waist_bar_last_and_guards() {
        let height_mm = 40.0;
        let mk = |pts_down: Vec<[f64; 2]>| Stroke {
            pts: pts_down
                .into_iter()
                .map(|[x, y]| [x, height_mm - y])
                .collect(),
            closed: false,
            kind: Kind::Centerline,
            pressure: Vec::new(),
            is_dot_dab: false,
            color: [0, 0, 0],
            widths: None,
        };
        let run = |strokes: Vec<Stroke>| -> Vec<Stroke> {
            let mut page = Project {
                width_mm: 40.0,
                height_mm,
                strokes,
                blocks: vec![],
                page_meta: None,
            };
            page.arrange(&Cancellation::default()).unwrap();
            page.strokes
        };
        let left_x = |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min);
        let right_x = |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max);
        let top_y = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| height_mm - p[1])
                .fold(f64::INFINITY, f64::min)
        };
        let bot_y = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| height_mm - p[1])
                .fold(f64::NEG_INFINITY, f64::max)
        };

        // 1. 3-batch standalone `女` fed as [waist_bar, pie, piedian] -> [piedian, pie, waist_bar].
        let nv3 = run(vec![
            mk(vec![[10.0, 14.0], [20.0, 13.6]]),               // waist bar
            mk(vec![[17.6, 12.6], [11.2, 20.0]]),               // pie
            mk(vec![[14.2, 10.0], [12.0, 16.0], [18.4, 19.2]]), // piedian ㄑ
        ]);
        assert_eq!(nv3.len(), 3);
        assert!(top_y(&nv3[0]) <= 10.2, "piedian ㄑ must emit first");
        assert!(
            top_y(&nv3[1]) >= 12.4 && bot_y(&nv3[1]) >= 19.8,
            "pie 丿 must emit second"
        );
        assert!(
            left_x(&nv3[2]) <= 10.2 && right_x(&nv3[2]) >= 19.8,
            "waist bar must emit last in 女"
        );

        // 2. 5-batch split `女`: [bar_l, pd_u, pd_l, pie, bar_r] -> [pd_u, pd_l, pie, bar_l, bar_r].
        let nv5 = run(vec![
            mk(vec![[10.0, 14.0], [13.2, 13.8]]), // bar_l
            mk(vec![[14.2, 10.0], [12.2, 15.8]]), // pd_u
            mk(vec![[13.4, 16.4], [18.2, 19.2]]), // pd_l
            mk(vec![[17.4, 12.4], [11.0, 20.0]]), // pie
            mk(vec![[14.6, 13.7], [20.0, 13.4]]), // bar_r
        ]);
        assert_eq!(nv5.len(), 5);
        assert!(top_y(&nv5[0]) <= 10.2, "pd_u first");
        assert!(top_y(&nv5[1]) >= 16.0, "pd_l second");
        assert!(bot_y(&nv5[2]) >= 19.8, "pie third");
        assert!(
            left_x(&nv5[3]) <= 10.2 && right_x(&nv5[3]) <= 13.4,
            "bar_l fourth"
        );
        assert!(
            left_x(&nv5[4]) >= 14.4 && right_x(&nv5[4]) >= 19.8,
            "bar_r last"
        );

        // 3. 4-batch standalone `子`: [top_bar, slant, waist_bar, hook] -> [top_bar, slant, hook, waist_bar].
        let zi4 = run(vec![
            mk(vec![[12.0, 10.2], [17.6, 10.0]]),               // top_bar
            mk(vec![[17.2, 10.9], [16.4, 11.4], [14.8, 12.8]]), // slant (yd >= 0.075*ch)
            mk(vec![[10.0, 14.5], [20.0, 14.2]]),               // waist_bar
            mk(vec![[14.4, 13.4], [15.0, 17.5], [14.6, 20.0], [12.4, 19.0]]), // 弯钩 亅
        ]);
        assert_eq!(zi4.len(), 4);
        assert!(top_y(&zi4[0]) <= 10.4, "top_bar first");
        assert!(bot_y(&zi4[1]) <= 13.2, "slant second");
        assert!(bot_y(&zi4[2]) >= 19.8, "弯钩 亅 third");
        assert!(
            left_x(&zi4[3]) <= 10.2 && right_x(&zi4[3]) >= 19.8,
            "waist bar must emit last in 子"
        );

        // 4. 2-batch fused `子` (`好 80px`-style right sub-cell).
        let zi2 = run(vec![
            mk(vec![[10.0, 14.6], [20.0, 14.2]]), // waist_bar
            mk(vec![
                [11.0, 10.4],
                [17.6, 10.1],
                [16.8, 11.0],
                [14.8, 12.6],
                [15.2, 16.5],
                [14.8, 20.0],
                [12.4, 19.2],
            ]),
        ]);
        assert_eq!(zi2.len(), 2);
        assert!(bot_y(&zi2[0]) >= 19.8, "fused 横撇弯钩 must emit first");
        assert!(
            left_x(&zi2[1]) <= 10.2 && right_x(&zi2[1]) >= 19.8,
            "waist bar must emit last in fused 子"
        );

        // 5. Negative controls: `于`, `平`, `七`, and all-`Kind::Native` `女`-like strokes.
        let yu_like = run(vec![
            mk(vec![[11.8, 10.2], [18.2, 10.0]]),               // top bar
            mk(vec![[10.0, 14.4], [20.0, 14.2]]), // waist bar (written BEFORE stem in 于)
            mk(vec![[15.0, 10.6], [15.0, 19.8], [13.2, 19.0]]), // center vertical hook
        ]);
        assert_eq!(yu_like.len(), 3);
        assert!(
            !(bot_y(&yu_like[1]) >= 19.5 && left_x(&yu_like[2]) <= 10.2),
            "于 must NOT move waist bar after center vertical hook"
        );

        let ping_like = run(vec![
            mk(vec![[11.2, 10.2], [18.4, 10.0]]), // top bar
            mk(vec![[17.2, 11.8], [16.0, 13.6]]), // right detached dot
            mk(vec![[12.0, 11.9], [13.2, 13.4]]), // left detached dot
            mk(vec![[10.0, 15.0], [20.0, 14.8]]), // waist bar
            mk(vec![[15.0, 10.8], [15.0, 20.0]]), // center vertical stem
        ]);
        assert_eq!(ping_like.len(), 5);
        assert!(
            !(bot_y(&ping_like[3]) >= 19.8 && left_x(&ping_like[4]) <= 10.2),
            "平-like opposing upper dots must NOT trigger Rule 0a-4"
        );

        let qi_like = run(vec![
            mk(vec![[10.0, 14.4], [20.0, 13.8]]), // horizontal bar FIRST in 七
            mk(vec![[14.2, 10.0], [14.2, 19.4], [19.4, 19.6], [19.8, 17.6]]), // 竖弯钩
        ]);
        assert_eq!(qi_like.len(), 2);
        assert!(
            left_x(&qi_like[0]) <= 10.2 && right_x(&qi_like[0]) >= 19.8,
            "七 must NOT move its first horizontal bar after 竖弯钩"
        );

        // Feeding `[piedian, waist_bar, pie]` has strictly shorter raw travel (12.48 mm) than
        // Rule 0a-3's `[piedian, pie, waist_bar]` (12.77 mm), so `Kind::Native` keeps `waist_bar` at #1.
        let mut native_nv = vec![
            mk(vec![[14.2, 10.0], [12.0, 16.0], [18.4, 19.2]]),
            mk(vec![[10.0, 14.0], [20.0, 13.6]]),
            mk(vec![[17.6, 12.6], [11.2, 20.0]]),
        ];
        for s in &mut native_nv {
            s.kind = Kind::Native;
        }
        let native_out = run(native_nv);
        assert_eq!(native_out.len(), 3);
        assert!(
            left_x(&native_out[1]) <= 10.2 && right_x(&native_out[1]) >= 19.8,
            "all-Kind::Native geometry must bypass Rule 0a-3 and keep shorter raw travel"
        );

        // 6. Split 2-piece `z_bar` (`子` with waist bar split across `弯钩`):
        // [bar_l, top_bar, slant, hook, bar_r] -> [top_bar, slant, hook, bar_l, bar_r].
        let zi_split = run(vec![
            mk(vec![[10.0, 14.5], [13.6, 14.4]]),               // bar_l
            mk(vec![[12.0, 10.2], [17.6, 10.0]]),               // top_bar
            mk(vec![[17.2, 10.9], [16.4, 11.4], [14.8, 12.8]]), // slant
            mk(vec![[14.4, 13.4], [15.0, 17.5], [14.6, 20.0], [12.4, 19.0]]), // 弯钩 亅
            mk(vec![[15.4, 14.3], [20.0, 14.2]]),               // bar_r
        ]);
        assert_eq!(zi_split.len(), 5);
        assert!(top_y(&zi_split[0]) <= 10.4, "split zi: top_bar first");
        assert!(bot_y(&zi_split[1]) <= 13.2, "split zi: slant second");
        assert!(bot_y(&zi_split[2]) >= 19.8, "split zi: 弯钩 亅 third");
        assert!(
            left_x(&zi_split[3]) <= 10.2 && right_x(&zi_split[3]) <= 13.8,
            "split zi: bar_l fourth"
        );
        assert!(
            left_x(&zi_split[4]) >= 15.2 && right_x(&zi_split[4]) >= 19.8,
            "split zi: bar_r last"
        );

        // 7. `is_steep_ti` (`子字旁`): steep upward `提` bypasses `has_hengpie_turn` yet emits last.
        let zi_ti = run(vec![
            mk(vec![[10.0, 16.0], [19.8, 13.8]]), // steep upward 提 (dy = 2.2 >= 0.15*10)
            mk(vec![[11.8, 10.2], [17.6, 10.0], [14.6, 12.8]]), // flat top + abrupt drop
            mk(vec![[14.6, 13.4], [15.0, 17.6], [14.6, 20.0], [12.4, 19.0]]), // 弯钩 亅
        ]);
        assert_eq!(zi_ti.len(), 3);
        assert!(top_y(&zi_ti[0]) <= 10.4, "steep ti: top stroke first");
        assert!(bot_y(&zi_ti[1]) >= 19.8, "steep ti: 弯钩 亅 second");
        assert!(
            left_x(&zi_ti[2]) <= 10.2 && right_x(&zi_ti[2]) >= 19.6,
            "steep ti: upward 提 must emit last"
        );

        // 8. `Kind::Extra` secondary stroke touching the waist bar must travel with it at the end.
        let mut extra_bar = mk(vec![[10.4, 14.0], [19.6, 13.6]]);
        extra_bar.kind = Kind::Extra;
        let nv_extra = run(vec![
            mk(vec![[10.0, 14.0], [20.0, 13.6]]), // waist bar
            extra_bar,
            mk(vec![[17.6, 12.6], [11.2, 20.0]]), // pie
            mk(vec![[14.2, 10.0], [12.0, 16.0], [18.4, 19.2]]), // piedian ㄑ
        ]);
        assert_eq!(nv_extra.len(), 4);
        assert!(top_y(&nv_extra[0]) <= 10.2, "extra: piedian first");
        assert!(bot_y(&nv_extra[1]) >= 19.8, "extra: pie second");
        assert_eq!(
            nv_extra[2].kind,
            Kind::Centerline,
            "extra: waist bar centerline third"
        );
        assert_eq!(
            nv_extra[3].kind,
            Kind::Extra,
            "extra: secondary stroke stays paired with waist bar at end"
        );
        assert!(left_x(&nv_extra[2]) <= 10.2 && right_x(&nv_extra[2]) >= 19.8);

        // 9. All-`Kind::Native` fused `子`-like geometry gets zero canonical travel allowance
        // (`orig_travel = 27.75 mm < order_travel = 31.10 mm`), keeping `[waist_bar, fused, suffix]`,
        // whereas `Kind::Centerline` grants canonical allowance and emits `[fused, waist_bar, suffix]`.
        let zi_pair = || {
            vec![
                mk(vec![[10.0, 14.6], [20.0, 14.2]]),
                mk(vec![
                    [11.0, 10.4],
                    [17.6, 10.1],
                    [16.8, 11.0],
                    [14.8, 12.6],
                    [15.2, 16.5],
                    [14.8, 20.0],
                    [12.4, 19.2],
                ]),
                mk(vec![[6.0, 36.0], [16.0, 36.0]]),
            ]
        };
        let zi_pair_cl = run(zi_pair());
        assert_eq!(zi_pair_cl.len(), 3);
        assert!(
            bot_y(&zi_pair_cl[0]) >= 19.8
                && left_x(&zi_pair_cl[1]) <= 10.2
                && right_x(&zi_pair_cl[1]) >= 19.8,
            "Centerline control for native_zi must emit [fused, waist_bar, suffix]"
        );
        let mut native_zi = zi_pair();
        for s in &mut native_zi {
            s.kind = Kind::Native;
        }
        let native_zi_out = run(native_zi);
        assert_eq!(native_zi_out.len(), 3);
        assert!(
            left_x(&native_zi_out[0]) <= 10.2
                && right_x(&native_zi_out[0]) >= 19.8
                && bot_y(&native_zi_out[1]) >= 19.8,
            "all-Kind::Native 子-like geometry must get zero canonical allowance and keep shorter raw travel"
        );
    }

    #[test]
    fn rule_0a3_flattened_nv_bottom_defers_arched_waist_bar_after_three_piece_piedian() {
        let cancel = Cancellation::default();
        let mk = |pts: Vec<[f64; 2]>| Stroke {
            pts,
            closed: false,
            kind: Kind::Centerline,
            pressure: Vec::new(),
            color: [0, 0, 0],
            is_dot_dab: false,
            widths: None,
        };
        let left_x = |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min);
        let right_x = |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max);
        let top_y = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| 60.0 - p[1])
                .fold(f64::INFINITY, f64::min)
        };

        // Flattened `女字底` sub-cell beneath an upper radical stroke:
        // full glyph `rh = 7.4 mm` (`rh * 1.42 = 10.51 mm >= 10.0 mm`, row gap `3.0 mm <= 0.55 * 5.95`)
        // keeps the glyph in one `CharCell` while `Rule 3b` splits off `upper_bar` and recurses into
        // `Rule 0a-3` on the `cw = 10.0 mm`, `ch = 4.4 mm` (`ch / cw = 0.44 < 0.48`) sub-cell with
        // 3-piece `撇点`, 1-piece forward `撇`, and 2-piece slightly downward-arched `覆仰横`.
        let mut p = Project {
            width_mm: 60.0,
            height_mm: 60.0,
            strokes: vec![
                mk(vec![[11.5, 53.0], [18.5, 53.0]]), // upper_bar (yd: 7.0)
                mk(vec![[10.0, 48.0], [13.4, 48.3]]), // bar_l     (yd: 12.0 -> 11.7)
                mk(vec![[14.2, 48.3], [20.0, 47.6]]), // bar_r slightly arched down (yd: 11.7 -> 12.4)
                mk(vec![[14.4, 50.0], [14.0, 48.5]]), // pd_upper  (yd: 10.0 -> 11.5)
                mk(vec![[13.7, 48.0], [13.9, 47.1]]), // pd_mid    (yd: 12.0 -> 12.9, leans slightly right like `姿`)
                mk(vec![[14.1, 46.7], [18.4, 45.6]]), // pd_lower  (yd: 13.3 -> 14.4, > 0.25 mm from pd_mid)
                mk(vec![[17.0, 47.6], [10.4, 45.6]]), // pie       (yd: 12.4 -> 14.4)
            ],
            blocks: Vec::new(),
            page_meta: None,
        };
        p.arrange(&cancel).unwrap();
        assert_eq!(p.strokes.len(), 7);
        assert!(top_y(&p.strokes[0]) <= 7.1, "upper_bar first");
        assert!(
            top_y(&p.strokes[1]) >= 9.8 && top_y(&p.strokes[1]) <= 10.2,
            "pd_upper second"
        );
        assert!(
            top_y(&p.strokes[2]) >= 11.8 && top_y(&p.strokes[2]) <= 12.2,
            "pd_mid third"
        );
        assert!(top_y(&p.strokes[3]) >= 13.1, "pd_lower fourth");
        assert!(
            left_x(&p.strokes[4]) <= 10.6 && right_x(&p.strokes[4]) >= 16.8,
            "pie fifth"
        );
        assert!(
            left_x(&p.strokes[5]) <= 10.2 && right_x(&p.strokes[5]) <= 13.6,
            "bar_l sixth"
        );
        assert!(
            left_x(&p.strokes[6]) >= 14.0 && right_x(&p.strokes[6]) >= 19.8,
            "bar_r last"
        );
    }

    #[test]
    fn rule_0a5_shuwangou_final_order_and_guards() {
        let cancel = Cancellation::default();
        let mk = |pts: Vec<[f64; 2]>| Stroke {
            pts,
            closed: false,
            kind: Kind::Centerline,
            pressure: Vec::new(),
            color: [0, 0, 0],
            is_dot_dab: false,
            widths: None,
        };
        let run = |strokes: Vec<Stroke>| {
            let mut p = Project {
                width_mm: 60.0,
                height_mm: 60.0,
                strokes,
                blocks: Vec::new(),
                page_meta: None,
            };
            p.arrange(&cancel).unwrap();
            p.strokes
        };
        let left_x = |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min);
        let right_x = |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max);
        let top_y = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| 60.0 - p[1])
                .fold(f64::INFINITY, f64::min)
        };
        let bot_y = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| 60.0 - p[1])
                .fold(f64::NEG_INFINITY, f64::max)
        };

        // 1. Case A: intact `七` (`乚` emitted first in raw order must move after `一`).
        let qi = run(vec![
            mk(vec![[13.6, 50.0], [13.8, 42.0], [14.2, 40.4], [19.8, 40.4]]), // 乚 (yd: 10..19.6)
            mk(vec![[10.0, 44.2], [20.0, 45.8]]),                             // 一 (yd: 14.2..15.8)
        ]);
        assert_eq!(qi.len(), 2);
        assert!(left_x(&qi[0]) <= 10.2 && right_x(&qi[1]) >= 19.6 && bot_y(&qi[1]) >= 19.4);

        // 2. Case A: wide-gap `儿` (`CharCell` join + `Rule 0a-5` -> `[left 撇, right 乚]`).
        let er = run(vec![
            mk(vec![
                [15.8, 50.0],
                [16.0, 42.0],
                [16.4, 40.8],
                [20.0, 41.2],
                [19.9, 44.2],
            ]), // right 乚 (gap = 2.7 mm = 0.27 * rh)
            mk(vec![[13.1, 49.6], [10.0, 40.0]]), // left 撇
        ]);
        assert_eq!(er.len(), 2);
        assert!(right_x(&er[0]) <= 13.3 && left_x(&er[1]) >= 15.6);

        // 3. Case A Refinement B: 2-piece split diagonal `撇` across `乚`'s stem (`化 64px` right half).
        let bi_split_pie = run(vec![
            mk(vec![
                [12.0, 50.0],
                [12.1, 42.0],
                [12.8, 40.4],
                [19.8, 40.6],
                [19.6, 43.2],
            ]), // 乚 (stem x ~ 12.0..12.1)
            mk(vec![[11.6, 44.4], [10.0, 43.6]]), // lower-left tail of `撇` (0.4 mm from stem x=12.0)
            mk(vec![[17.6, 48.2], [13.0, 45.2]]), // upper-right head of `撇`
        ]);
        assert_eq!(bi_split_pie.len(), 3);
        assert!(
            top_y(&bi_split_pie[0]) <= 12.0 && left_x(&bi_split_pie[0]) >= 12.8,
            "upper-right pie head first"
        );
        assert!(
            left_x(&bi_split_pie[1]) <= 10.2 && right_x(&bi_split_pie[1]) <= 11.8,
            "lower-left pie tail second"
        );
        assert!(bot_y(&bi_split_pie[2]) >= 19.4 && right_x(&bi_split_pie[2]) >= 19.6);

        // 3b. Same split `撇` with lower-left tail traced bottom-left -> top-right (junction-anchored `化 80px`).
        let bi_split_pie_rev = run(vec![
            mk(vec![
                [12.0, 50.0],
                [12.1, 42.0],
                [12.8, 40.4],
                [19.8, 40.6],
                [19.6, 43.2],
            ]),
            mk(vec![[10.0, 43.6], [11.6, 44.4]]),
            mk(vec![[17.6, 48.2], [13.0, 45.2]]),
        ]);
        assert_eq!(bi_split_pie_rev.len(), 3);
        assert!(
            top_y(&bi_split_pie_rev[0]) <= 12.0 && left_x(&bi_split_pie_rev[0]) >= 12.8,
            "reversed tail must still emit upper-right pie head first"
        );
        assert!(
            left_x(&bi_split_pie_rev[1]) <= 10.2 && right_x(&bi_split_pie_rev[1]) <= 11.8,
            "reversed lower-left pie tail second"
        );
        assert!(bot_y(&bi_split_pie_rev[2]) >= 19.4 && right_x(&bi_split_pie_rev[2]) >= 19.6);

        // 4. Case B: 2-piece split `乚` across crossing horizontal (`七 80px`).
        let qi_split = run(vec![
            mk(vec![[13.6, 50.0], [13.8, 45.2]]), // upper stem
            mk(vec![[10.0, 44.6], [20.0, 45.6]]), // crossing horizontal
            mk(vec![[13.9, 44.3], [14.2, 40.4], [19.8, 40.5], [19.8, 42.6]]), // lower hook
        ]);
        assert_eq!(qi_split.len(), 3);
        assert!(
            left_x(&qi_split[0]) <= 10.2 && right_x(&qi_split[0]) >= 19.8,
            "crossing bar first"
        );
        assert!(top_y(&qi_split[1]) <= 10.2, "upper stem second");
        assert!(bot_y(&qi_split[2]) >= 19.4, "lower hook last");

        // 5. Case B Refinement C: 2-piece split `乚` across stem-crossing diagonal `撇` (`匕`/`化 80px`).
        let bi_split_hook = run(vec![
            mk(vec![[13.4, 50.0], [13.6, 45.8]]), // upper stem
            mk(vec![[17.4, 48.0], [10.0, 43.2]]), // crossing diagonal `撇`
            mk(vec![[13.8, 44.6], [14.2, 40.4], [19.8, 40.6], [19.8, 43.0]]), // lower hook
        ]);
        assert_eq!(bi_split_hook.len(), 3);
        assert!(
            left_x(&bi_split_hook[0]) <= 10.2 && right_x(&bi_split_hook[0]) >= 17.2,
            "crossing pie first"
        );
        assert!(top_y(&bi_split_hook[1]) <= 10.2, "upper stem second");
        assert!(bot_y(&bi_split_hook[2]) >= 19.4, "lower hook last");

        // 6. Negative guard: all-`Kind::Native` gets zero canonical travel allowance and keeps raw travel.
        let mut qi_native = vec![
            mk(vec![[13.6, 50.0], [13.8, 42.0], [14.2, 40.4], [19.8, 40.4]]),
            mk(vec![[10.0, 44.2], [20.0, 45.8]]),
            mk(vec![[26.0, 42.0], [34.0, 42.0]]),
        ];
        for s in &mut qi_native {
            s.kind = Kind::Native;
        }
        let qi_native_out = run(qi_native);
        assert!(
            bot_y(&qi_native_out[0]) >= 19.4,
            "Kind::Native must bypass Rule 0a-5 and keep shorter raw travel"
        );

        // 7. Negative guard: upper-right dot (`尤`-like) is rejected.
        let you_like = run(vec![
            mk(vec![[13.6, 50.0], [13.8, 42.0], [14.2, 40.4], [19.8, 40.4]]),
            mk(vec![[10.0, 45.0], [19.0, 45.4]]),
            mk(vec![[15.6, 49.0], [17.2, 47.6]]), // isolated upper-right dot
        ]);
        assert!(
            bot_y(&you_like[0]) >= 19.4,
            "尤-like upper-right dot must block Rule 0a-5"
        );

        // 8. Negative guard: right closing vertical (`山`-like) is rejected.
        let shan_like = run(vec![
            mk(vec![[13.6, 50.0], [13.8, 42.0], [14.2, 40.4], [19.8, 40.4]]),
            mk(vec![[10.0, 45.0], [19.0, 45.4]]),
            mk(vec![[19.2, 47.5], [19.4, 40.0]]), // full-height right vertical
        ]);
        assert!(
            bot_y(&shan_like[0]) >= 19.4,
            "山-like right vertical must block Rule 0a-5"
        );
    }

    #[test]
    fn rule_0a6_fang_wan_tucked_hook_before_pie_and_guards() {
        let cancel = Cancellation::default();
        let mk = |pts: Vec<[f64; 2]>| Stroke {
            pts,
            closed: false,
            kind: Kind::Centerline,
            pressure: Vec::new(),
            color: [0, 0, 0],
            is_dot_dab: false,
            widths: None,
        };
        let run = |strokes: Vec<Stroke>| {
            let mut p = Project {
                width_mm: 60.0,
                height_mm: 60.0,
                strokes,
                blocks: Vec::new(),
                page_meta: None,
            };
            p.arrange(&cancel).unwrap();
            p.strokes
        };
        let left_x = |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min);
        let right_x = |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max);

        // 1. Intact 2-batch `方`/`万` lower sub-cell (fed [pie, hb] -> [hb, pie]).
        let fang = run(vec![
            mk(vec![[15.0, 50.0], [10.0, 40.0]]), // full-height left 撇 (yd: 10..20)
            mk(vec![[14.8, 46.8], [19.8, 46.6], [19.2, 40.2], [14.4, 41.8]]), // tucked 横折钩 (yd: 13.2..19.8)
        ]);
        assert_eq!(fang.len(), 2);
        assert!(
            right_x(&fang[0]) >= 19.5 && left_x(&fang[1]) <= 10.2,
            "intact 方/万 must emit 横折钩 before 撇"
        );

        // 2. Corner-split 3-batch `万 64px`/`方 80px` lower sub-cell (fed [pie, arm, leg] -> [arm, leg, pie]).
        let wan_split = run(vec![
            mk(vec![[15.0, 50.0], [10.0, 40.0]]),               // 撇
            mk(vec![[14.6, 46.8], [20.0, 46.8]]),               // arm
            mk(vec![[19.8, 46.8], [19.0, 40.2], [14.5, 41.8]]), // leg
        ]);
        assert_eq!(wan_split.len(), 3);
        assert!(
            left_x(&wan_split[0]) >= 14.4 && right_x(&wan_split[0]) >= 19.6,
            "split arm first"
        );
        assert!(
            left_x(&wan_split[1]) >= 14.2 && right_x(&wan_split[1]) >= 19.5,
            "split leg second"
        );
        assert!(left_x(&wan_split[2]) <= 10.2, "full-height 撇 last");

        // 3. Inward-extended hook tip (`放 64px`/`施 64px`: hb.left < hp0[0] with (hp0-left)/hw ~ 0.40).
        let fang_inward = run(vec![
            mk(vec![[15.2, 50.0], [10.0, 40.0]]), // 撇 (right = 15.2)
            mk(vec![[15.4, 46.8], [20.0, 46.6], [19.2, 40.2], [13.0, 41.6]]), // hook tip extends left to 13.0 -> (15.4-13.0)/7.0 = 0.34
        ]);
        assert_eq!(fang_inward.len(), 2);
        assert!(
            right_x(&fang_inward[0]) >= 19.5 && left_x(&fang_inward[1]) <= 10.2,
            "inward-extended hook tip must emit 横折钩 before 撇"
        );

        // 4. Negative guard: all-`Kind::Native` bypasses Rule 0a-6 (raw travel stays [pie, hb]).
        let mut fang_native = vec![
            mk(vec![[15.0, 50.0], [10.0, 40.0]]),
            mk(vec![[14.8, 46.8], [19.8, 46.6], [19.2, 40.2], [14.4, 41.8]]),
        ];
        for s in &mut fang_native {
            s.kind = Kind::Native;
        }
        let native_out = run(fang_native);
        assert!(
            left_x(&native_out[0]) <= 10.2,
            "Kind::Native must bypass Rule 0a-6"
        );

        // 5. Negative guard: `勹`-like full-width top hook (`hk_min_t <= 0.08 * ch`) rejected.
        let bao_like = run(vec![
            mk(vec![[13.4, 50.0], [10.0, 44.0]]), // short upper 撇
            mk(vec![[13.2, 49.6], [20.0, 49.2], [19.2, 40.0], [15.0, 41.4]]), // top hook starting near y=0
        ]);
        assert!(
            left_x(&bao_like[0]) <= 10.2,
            "勹-like top hook must keep 撇 first"
        );

        // 6. Negative guard: `饣`-like shallow `横钩` (`饮`: hh ~ 0.45 * ch, hp1[0] = hb.left + 0.47 * hw).
        let shi_rad = run(vec![
            mk(vec![[14.2, 50.0], [10.0, 40.8]]), // 撇 (yd: 10..19.2)
            mk(vec![[13.8, 46.2], [18.0, 46.0], [15.8, 42.0]]), // shallow 横钩 ending at +0.47 * hw
        ]);
        assert!(
            left_x(&shi_rad[0]) <= 10.2 && right_x(&shi_rad[1]) >= 17.8,
            "饣-like shallow 横钩 must keep 撇 before 横钩"
        );
    }

    #[test]
    fn rule_0a7_chang_order_and_guards() {
        let cancel = Cancellation::default();
        let mk = |pts: Vec<[f64; 2]>| Stroke {
            pts,
            closed: false,
            kind: Kind::Centerline,
            pressure: Vec::new(),
            color: [0, 0, 0],
            is_dot_dab: false,
            widths: None,
        };
        let run = |strokes: Vec<Stroke>| {
            let mut p = Project {
                width_mm: 60.0,
                height_mm: 60.0,
                strokes,
                blocks: Vec::new(),
                page_meta: None,
            };
            p.arrange(&cancel).unwrap();
            p.strokes
        };
        // Convert y-down normalized [0..1]x[0..1] into project y-up coords in [10..20]x[40..50].
        let pt = |x: f64, yd: f64| [10.0 + x * 10.0, 50.0 - yd * 10.0];
        let min_y_down = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| 50.0 - p[1])
                .fold(f64::INFINITY, f64::min)
        };
        let max_x = |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max);
        let min_x = |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min);

        // 1. Standard 5-stroke `长` (fed [ur_pie, na, bar, stem, ti] -> [ur_pie, bar, stem, ti, na]).
        let chang = run(vec![
            mk(vec![pt(0.77, 0.03), pt(0.39, 0.35)]), // ur_pie
            mk(vec![pt(0.46, 0.47), pt(1.00, 0.91)]), // na (wrongly 2nd)
            mk(vec![pt(0.00, 0.48), pt(0.96, 0.39)]), // bar
            mk(vec![pt(0.20, 0.00), pt(0.31, 0.92)]), // stem
            mk(vec![pt(0.17, 1.00), pt(0.54, 0.77)]), // ti
        ]);
        assert_eq!(chang.len(), 5);
        assert!(
            min_y_down(&chang[0]) <= 0.6 && min_x(&chang[0]) >= 13.5,
            "ur_pie first"
        );
        assert!(
            min_x(&chang[1]) <= 10.2 && max_x(&chang[1]) >= 19.4,
            "bar second"
        );
        assert!(
            min_y_down(&chang[2]) <= 0.2 && max_x(&chang[2]) <= 13.5,
            "stem third"
        );
        assert!(
            min_y_down(&chang[3]) >= 7.0 && max_x(&chang[3]) <= 16.0,
            "ti fourth"
        );
        assert!(
            min_x(&chang[4]) >= 14.2 && max_x(&chang[4]) >= 19.8,
            "na last"
        );

        // 2. Fused 4-stroke `长` (`竖提` as one batch).
        let chang_fused = run(vec![
            mk(vec![pt(0.77, 0.03), pt(0.39, 0.35)]),
            mk(vec![pt(0.46, 0.47), pt(1.00, 0.91)]),
            mk(vec![pt(0.00, 0.48), pt(0.96, 0.39)]),
            mk(vec![pt(0.22, 0.00), pt(0.24, 0.96), pt(0.54, 0.78)]), // fused 竖提
        ]);
        assert_eq!(chang_fused.len(), 4);
        assert!(min_x(&chang_fused[1]) <= 10.2 && max_x(&chang_fused[1]) >= 19.4);
        assert!(min_y_down(&chang_fused[2]) <= 0.2 && max_x(&chang_fused[2]) <= 15.6);
        assert!(min_x(&chang_fused[3]) >= 14.2 && max_x(&chang_fused[3]) >= 19.8);

        // 3. `账`-like right-to-left traced `提` with `stem.left` at `c_left`.
        let zhang = run(vec![
            mk(vec![pt(0.00, 0.46), pt(1.00, 0.48)]), // bar
            mk(vec![pt(0.85, 0.06), pt(0.45, 0.30)]), // ur_pie
            mk(vec![pt(0.15, 0.00), pt(0.18, 0.94)]), // stem
            mk(vec![pt(0.45, 0.49), pt(0.92, 1.00)]), // na (right=0.92)
            mk(vec![pt(0.50, 0.83), pt(0.05, 0.95)]), // right-to-left ti
        ]);
        assert_eq!(zhang.len(), 5);
        assert!(
            min_y_down(&zhang[0]) <= 0.8 && min_x(&zhang[0]) >= 14.0,
            "账 ur_pie first"
        );
        assert!(
            min_x(&zhang[1]) <= 10.2 && max_x(&zhang[1]) >= 19.8,
            "账 bar second"
        );
        assert!(
            min_x(&zhang[4]) >= 14.2 && max_x(&zhang[4]) >= 19.0,
            "账 na last"
        );

        // 4. Negative guard: all-`Kind::Native` bypasses Rule 0a-7.
        let mut native_chang = vec![
            mk(vec![pt(0.00, 0.48), pt(0.96, 0.39)]),
            mk(vec![pt(0.77, 0.03), pt(0.39, 0.35)]),
            mk(vec![pt(0.46, 0.47), pt(1.00, 0.91)]),
            mk(vec![pt(0.20, 0.00), pt(0.31, 0.92)]),
            mk(vec![pt(0.17, 1.00), pt(0.54, 0.77)]),
        ];
        for s in &mut native_chang {
            s.kind = Kind::Native;
        }
        let native_out = run(native_chang);
        assert!(
            min_y_down(&native_out[0]) >= 3.5 && max_x(&native_out[0]) >= 19.4,
            "Kind::Native must bypass Rule 0a-7 (bar stays first)"
        );

        // 5. Negative guard: `衣`/`表`-like layout where `ur_pie` starts below `bar` is rejected.
        let yi_like = run(vec![
            mk(vec![pt(0.00, 0.38), pt(0.96, 0.40)]), // top bar
            mk(vec![pt(0.80, 0.40), pt(0.50, 0.65)]), // pie below bar (violates ur_pie.bottom <= bar.top + 0.05)
            mk(vec![pt(0.48, 0.42), pt(1.00, 0.96)]), // na
            mk(vec![pt(0.20, 0.42), pt(0.24, 0.94)]), // stem starting below bar
            mk(vec![pt(0.14, 0.98), pt(0.52, 0.80)]), // ti
        ]);
        assert!(
            min_x(&yi_like[0]) <= 10.2 && max_x(&yi_like[0]) >= 19.4,
            "衣/表-like sub-cell must not trigger Rule 0a-7"
        );
    }

    #[test]
    fn rule_0a8_huo_and_fire_radical_order_and_guards() {
        let cancel = Cancellation::default();
        let mk = |pts: Vec<[f64; 2]>| Stroke {
            pts,
            closed: false,
            kind: Kind::Centerline,
            pressure: Vec::new(),
            color: [0, 0, 0],
            is_dot_dab: false,
            widths: None,
        };
        let run = |strokes: Vec<Stroke>| {
            let mut p = Project {
                width_mm: 60.0,
                height_mm: 60.0,
                strokes,
                blocks: Vec::new(),
                page_meta: None,
            };
            p.arrange(&cancel).unwrap();
            p.strokes
        };
        let pt = |x: f64, yd: f64| [10.0 + x * 10.0, 50.0 - yd * 10.0];
        let min_x = |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min);
        let max_x = |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max);
        let min_yd = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| 50.0 - p[1])
                .fold(f64::INFINITY, f64::min)
        };

        // 1. Standalone `火` (fed [center_pie, left_dot, lr_na, ur_pie] -> [left_dot, ur_pie, center_pie, lr_na]).
        let huo = run(vec![
            mk(vec![pt(0.41, 0.00), pt(0.49, 0.40), pt(0.00, 1.00)]), // center_pie (real 火 64px spans x[0.00..0.49])
            mk(vec![pt(0.24, 0.33), pt(0.44, 0.55)]),                 // left_dot
            mk(vec![pt(0.48, 0.52), pt(1.00, 0.91)]),                 // lr_na
            mk(vec![pt(0.87, 0.24), pt(0.65, 0.52)]),                 // ur_pie
        ]);
        assert_eq!(huo.len(), 4);
        assert!(
            min_x(&huo[0]) >= 12.0 && max_x(&huo[0]) <= 15.0,
            "left_dot first"
        );
        assert!(
            min_x(&huo[1]) >= 16.0 && max_x(&huo[1]) >= 18.5,
            "ur_pie second"
        );
        assert!(
            min_yd(&huo[2]) <= 0.2 && min_x(&huo[2]) <= 10.2,
            "center_pie third"
        );
        assert!(
            min_x(&huo[3]) >= 14.5 && max_x(&huo[3]) >= 19.8,
            "lr_na last"
        );

        // 2. `灯 80px` 5-batch `火字旁` with adjacent micro-stub (`#1` stays right after `left_dot`).
        let deng = run(vec![
            mk(vec![pt(0.30, 0.30), pt(0.52, 0.56)]), // left_dot
            mk(vec![pt(0.47, 0.55), pt(0.50, 0.56)]), // micro-stub
            mk(vec![pt(0.55, 0.00), pt(0.00, 1.00)]), // center_pie
            mk(vec![pt(1.00, 0.21), pt(0.68, 0.38)]), // ur_pie
            mk(vec![pt(0.57, 0.61), pt(0.92, 0.82)]), // lr_na
        ]);
        assert_eq!(deng.len(), 5);
        assert!(
            min_x(&deng[0]) >= 12.8 && max_x(&deng[0]) <= 15.4,
            "left_dot first"
        );
        assert!(
            min_x(&deng[1]) >= 14.6 && max_x(&deng[1]) <= 15.1,
            "stub follows left_dot"
        );
        assert!(
            min_x(&deng[2]) >= 16.5 && max_x(&deng[2]) >= 19.8,
            "ur_pie third"
        );
        assert!(
            min_yd(&deng[3]) <= 0.2 && min_x(&deng[3]) <= 10.2,
            "center_pie fourth"
        );
        assert!(
            min_x(&deng[4]) >= 15.5 && max_x(&deng[4]) >= 19.0,
            "lr_na last"
        );

        // 3. `灭`-style lower `火` (fed [left_dot, center_pie, lr_na, ur_pie] -> [left_dot, ur_pie, center_pie, lr_na]).
        let mie = run(vec![
            mk(vec![pt(0.22, 0.19), pt(0.34, 0.50)]),
            mk(vec![pt(0.59, 0.00), pt(0.00, 0.93)]),
            mk(vec![pt(0.54, 0.48), pt(1.00, 1.00)]),
            mk(vec![pt(0.86, 0.41), pt(0.71, 0.69)]),
        ]);
        assert_eq!(mie.len(), 4);
        assert!(
            min_x(&mie[1]) >= 17.0 && min_yd(&mie[1]) >= 3.8,
            "ur_pie before center_pie"
        );
        assert!(
            min_yd(&mie[2]) <= 0.2 && min_x(&mie[2]) <= 10.2,
            "center_pie third"
        );
        assert!(
            min_x(&mie[3]) >= 15.0 && max_x(&mie[3]) >= 19.8,
            "lr_na last"
        );

        // 4. Negative guard: all-`Kind::Native` bypasses Rule 0a-8.
        let mut native_huo = vec![
            mk(vec![pt(0.41, 0.00), pt(0.49, 0.40), pt(0.00, 1.00)]),
            mk(vec![pt(0.24, 0.33), pt(0.44, 0.55)]),
            mk(vec![pt(0.48, 0.52), pt(1.00, 0.91)]),
            mk(vec![pt(0.87, 0.24), pt(0.65, 0.52)]),
        ];
        for s in &mut native_huo {
            s.kind = Kind::Native;
        }
        let native_out = run(native_huo);
        assert!(
            min_yd(&native_out[0]) <= 0.2 && min_x(&native_out[0]) <= 10.2,
            "Kind::Native must bypass Rule 0a-8"
        );

        // 5. Negative guard: `水`-like left `横撇` sweeping down-left is rejected.
        let shui_like = run(vec![
            mk(vec![pt(0.49, 0.00), pt(0.19, 0.88)]), // center stem
            mk(vec![pt(0.07, 0.31), pt(0.00, 0.91)]), // left 横撇 (down-left)
            mk(vec![pt(0.88, 0.22), pt(0.61, 0.45)]),
            mk(vec![pt(0.54, 0.39), pt(1.00, 0.89)]),
        ]);
        assert!(
            min_x(&shui_like[0]) <= 10.8 || min_yd(&shui_like[0]) <= 0.2,
            "水-like strokes must not trigger Rule 0a-8"
        );

        // 6. Negative guard: `少`-like straight center vertical stem (`|p0[0]-p1[0]| <= 0.10*cw`) rejected.
        let shao_like = run(vec![
            mk(vec![pt(0.48, 0.00), pt(0.46, 0.95)]), // straight vertical stem
            mk(vec![pt(0.22, 0.24), pt(0.36, 0.48)]),
            mk(vec![pt(0.86, 0.22), pt(0.64, 0.46)]),
            mk(vec![pt(0.56, 0.54), pt(0.98, 0.92)]),
        ]);
        assert!(
            min_yd(&shao_like[0]) <= 0.2,
            "straight-stem glyph must not trigger Rule 0a-8"
        );
    }

    #[test]
    fn rule_0a9_ma_and_horse_radical_order_and_guards() {
        let cancel = Cancellation::default();
        let mk = |pts: Vec<Point>| Stroke {
            pts,
            closed: false,
            kind: Kind::Centerline,
            pressure: Vec::new(),
            color: [0, 0, 0],
            is_dot_dab: false,
            widths: None,
        };
        let run = |strokes: Vec<Stroke>| {
            let mut p = Project {
                width_mm: 60.0,
                height_mm: 60.0,
                strokes,
                blocks: Vec::new(),
                page_meta: None,
            };
            p.arrange(&cancel).unwrap();
            p.strokes
        };
        let pt = |x: f64, yd: f64| [10.0 + x * 6.0, 50.0 - yd * 10.0];
        let min_yd = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| 50.0 - p[1])
                .fold(f64::INFINITY, f64::min)
        };
        let max_yd = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| 50.0 - p[1])
                .fold(f64::NEG_INFINITY, f64::max)
        };

        // 1. Standalone `马` (fed [hz, ti, szzg] -> [hz, szzg, ti]).
        let ma = run(vec![
            mk(vec![pt(0.09, 0.02), pt(0.76, 0.06), pt(0.69, 0.46)]), // hz
            mk(vec![pt(0.00, 0.75), pt(0.78, 0.75)]),                 // ti
            mk(vec![
                pt(0.24, 0.17),
                pt(0.27, 0.50),
                pt(1.00, 0.54),
                pt(0.89, 1.00),
                pt(0.64, 0.90),
            ]), // szzg
        ]);
        assert_eq!(ma.len(), 3);
        assert!(min_yd(&ma[0]) <= 0.3, "hz first");
        assert!(max_yd(&ma[1]) >= 9.5, "szzg second");
        assert!(min_yd(&ma[2]) >= 7.0 && max_yd(&ma[2]) <= 8.0, "ti last");

        // 2. Narrow `马字旁` with right-to-left traced `底提` (reproducing `驰`/`骗` 80px).
        let chi = run(vec![
            mk(vec![pt(0.08, 0.00), pt(0.95, 0.03), pt(0.80, 0.48)]), // hz
            mk(vec![pt(0.93, 0.64), pt(0.00, 0.81)]),                 // ti (R->L)
            mk(vec![
                pt(0.25, 0.12),
                pt(0.22, 0.48),
                pt(1.00, 0.57),
                pt(0.67, 1.00),
                pt(0.42, 0.92),
            ]), // szzg
        ]);
        assert_eq!(chi.len(), 3);
        assert!(min_yd(&chi[0]) <= 0.2, "hz first");
        assert!(max_yd(&chi[1]) >= 9.5, "szzg second");
        assert!(min_yd(&chi[2]) >= 6.0 && max_yd(&chi[2]) <= 8.5, "ti last");

        // 3. `马字旁` + 1 micro-stub -> [hz, szzg, stub, ti].
        let zhu = run(vec![
            mk(vec![pt(0.04, 0.00), pt(0.84, 0.10), pt(0.76, 0.48)]), // hz
            mk(vec![pt(0.48, 0.54), pt(0.54, 0.56)]),                 // micro-stub
            mk(vec![pt(0.00, 0.76), pt(0.80, 0.59)]),                 // ti
            mk(vec![
                pt(0.28, 0.17),
                pt(0.24, 0.50),
                pt(1.00, 0.55),
                pt(0.81, 1.00),
                pt(0.48, 0.93),
            ]), // szzg
        ]);
        assert_eq!(zhu.len(), 4);
        assert!(min_yd(&zhu[0]) <= 0.2, "hz first");
        assert!(max_yd(&zhu[1]) >= 9.5, "szzg second");
        assert!(
            max_yd(&zhu[2]) - min_yd(&zhu[2]) <= 0.5,
            "stub third before ti"
        );
        assert!(min_yd(&zhu[3]) >= 5.5 && max_yd(&zhu[3]) <= 8.0, "ti last");

        // 4. Negative guard: all-`Kind::Native` bypasses Rule 0a-9 (keeps [hz, ti, szzg]).
        let mut native_ma = vec![
            mk(vec![pt(0.09, 0.02), pt(0.76, 0.06), pt(0.69, 0.46)]),
            mk(vec![pt(0.00, 0.75), pt(0.78, 0.75)]),
            mk(vec![
                pt(0.24, 0.17),
                pt(0.27, 0.50),
                pt(1.00, 0.54),
                pt(0.89, 1.00),
                pt(0.64, 0.90),
            ]),
        ];
        for s in &mut native_ma {
            s.kind = Kind::Native;
        }
        let native_out = run(native_ma);
        assert!(
            max_yd(&native_out[1]) <= 8.5,
            "Kind::Native must bypass Rule 0a-9, got max_yd={}",
            max_yd(&native_out[1])
        );

        // 5. Negative guard: `与`-like flat top bar (`hz.h() < 0.22*ch`) rejected.
        let flat_top = run(vec![
            mk(vec![pt(0.10, 0.06), pt(0.78, 0.08)]), // flat bar, no downward fold
            mk(vec![pt(0.00, 0.75), pt(0.78, 0.75)]),
            mk(vec![
                pt(0.24, 0.17),
                pt(0.27, 0.50),
                pt(1.00, 0.54),
                pt(0.89, 1.00),
                pt(0.64, 0.90),
            ]),
        ]);
        assert!(
            max_yd(&flat_top[1]) <= 8.5,
            "flat top bar must not trigger Rule 0a-9"
        );

        // 6. Case B: fused upper `横折+竖折` pocket `uhz` + lower-right `折钩` `lhk` + `底提` `ti`
        // (reproducing `驰 80px` / `驴 64px` -> [uhz, lhk, ti]).
        let case_b = run(vec![
            mk(vec![
                pt(0.00, 0.02),
                pt(0.86, 0.05),
                pt(0.76, 0.48),
                pt(0.18, 0.46),
                pt(0.24, 0.14),
            ]), // fused uhz pocket (arc_len >> 1.35*cw + 0.70*ch)
            mk(vec![pt(0.00, 0.84), pt(0.70, 0.67)]), // ti
            mk(vec![pt(0.73, 0.48), pt(1.00, 0.56), pt(0.50, 0.96)]), // lhk
        ]);
        assert_eq!(case_b.len(), 3);
        assert!(min_yd(&case_b[0]) <= 0.3, "Case B uhz first");
        assert!(max_yd(&case_b[1]) >= 9.4, "Case B lhk second");
        assert!(
            min_yd(&case_b[2]) >= 6.5 && max_yd(&case_b[2]) <= 8.6,
            "Case B ti last"
        );

        // 7. Negative guard: 4-core-stroke cell (no separable top pie) must not trigger Rule 0a-9.
        let four_core = run(vec![
            mk(vec![pt(0.09, 0.02), pt(0.76, 0.06), pt(0.69, 0.46)]), // hz
            mk(vec![pt(0.28, 0.54), pt(0.76, 0.56)]),                 // inner bar
            mk(vec![pt(0.78, 0.74), pt(0.00, 0.77)]),                 // ti (R->L)
            mk(vec![
                pt(0.24, 0.17),
                pt(0.27, 0.50),
                pt(1.00, 0.54),
                pt(0.89, 1.00),
                pt(0.64, 0.90),
            ]), // szzg
        ]);
        assert!(
            four_core.len() == 4 && max_yd(&four_core[2]) <= 8.5,
            "4-core-stroke cell must not trigger Rule 0a-9"
        );
    }

    #[test]
    fn rule_0a10_jin_order_and_guards() {
        let cancel = Cancellation::default();
        let mk = |pts: Vec<Point>| Stroke {
            pts,
            closed: false,
            kind: Kind::Centerline,
            pressure: Vec::new(),
            color: [0, 0, 0],
            is_dot_dab: false,
            widths: None,
        };
        let run = |strokes: Vec<Stroke>| {
            let mut p = Project {
                width_mm: 60.0,
                height_mm: 60.0,
                strokes,
                blocks: Vec::new(),
                page_meta: None,
            };
            p.arrange(&cancel).unwrap();
            p.strokes
        };
        let pt = |x: f64, yd: f64| [10.0 + x * 8.0, 50.0 - yd * 10.0];
        let min_yd = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| 50.0 - p[1])
                .fold(f64::INFINITY, f64::min)
        };
        let max_yd = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| 50.0 - p[1])
                .fold(f64::NEG_INFINITY, f64::max)
        };
        let max_x = |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max);

        // 1. Standalone `斤` fed `[left_shupie, top_pie, mid_bar, right_stem]` -> `[tp, ls, mb, rs]`.
        let jin = run(vec![
            mk(vec![pt(0.16, 0.14), pt(0.00, 0.98)]), // left_shupie
            mk(vec![pt(0.86, 0.00), pt(0.22, 0.17)]), // top_pie (R->L)
            mk(vec![pt(0.24, 0.40), pt(1.00, 0.34)]), // mid_bar
            mk(vec![pt(0.61, 0.40), pt(0.67, 1.00)]), // right_stem
        ]);
        assert_eq!(jin.len(), 4);
        assert!(
            min_yd(&jin[0]) <= 0.2 && max_yd(&jin[0]) <= 2.0,
            "top_pie first"
        );
        assert!(
            max_yd(&jin[1]) >= 9.5 && max_x(&jin[1]) <= 12.2,
            "left_shupie second"
        );
        assert!(
            min_yd(&jin[2]) >= 3.2 && max_x(&jin[2]) >= 17.8,
            "mid_bar third"
        );
        assert!(
            max_yd(&jin[3]) >= 9.8 && max_x(&jin[3]) >= 15.0,
            "right_stem last"
        );

        // 2. Reversed L->R `顶平撇` + corner micro-stub (> 0.205 mm apart) -> `[tp, ls, stub, mb, rs]`.
        let xin = run(vec![
            mk(vec![pt(0.27, 0.19), pt(0.00, 1.00)]), // left_shupie
            mk(vec![pt(0.32, 0.14), pt(0.76, 0.00)]), // top_pie (L->R)
            mk(vec![pt(0.14, 0.10), pt(0.22, 0.14)]), // corner stub
            mk(vec![pt(0.32, 0.38), pt(1.00, 0.36)]), // mid_bar
            mk(vec![pt(0.63, 0.41), pt(0.66, 1.00)]), // right_stem
        ]);
        assert_eq!(xin.len(), 5);
        assert!(
            min_yd(&xin[0]) <= 0.2 && max_yd(&xin[0]) <= 2.0,
            "top_pie first"
        );
        assert!(
            max_yd(&xin[1]) >= 9.8 && max_x(&xin[1]) <= 12.6,
            "left_shupie second"
        );
        assert!(max_yd(&xin[2]) - min_yd(&xin[2]) <= 0.6, "stub third");
        assert!(
            min_yd(&xin[3]) >= 3.4 && max_x(&xin[3]) >= 17.8,
            "mid_bar fourth"
        );
        assert!(
            max_yd(&xin[4]) >= 9.8 && max_x(&xin[4]) >= 15.0,
            "right_stem last"
        );

        // 3. Out-of-order `mid_bar` before `left_shupie` (`断 80px m14` style) -> `[tp, ls, mb, rs]`.
        let duan = run(vec![
            mk(vec![pt(0.74, 0.00), pt(0.00, 0.30)]), // top_pie
            mk(vec![pt(0.37, 0.37), pt(1.00, 0.31)]), // mid_bar (early)
            mk(vec![pt(0.26, 0.16), pt(0.18, 1.00)]), // left_shupie (late)
            mk(vec![pt(0.68, 0.37), pt(0.82, 0.96)]), // right_stem
        ]);
        assert_eq!(duan.len(), 4);
        assert!(
            min_yd(&duan[0]) <= 0.2 && max_yd(&duan[0]) <= 3.2,
            "top_pie first"
        );
        assert!(
            max_yd(&duan[1]) >= 9.8 && max_x(&duan[1]) <= 13.2,
            "left_shupie second"
        );
        assert!(
            min_yd(&duan[2]) >= 3.0 && max_x(&duan[2]) >= 17.8,
            "mid_bar third"
        );
        assert!(
            max_yd(&duan[3]) >= 9.4 && max_x(&duan[3]) >= 16.0,
            "right_stem last"
        );

        // 4. Negative guard: all-`Kind::Native` bypasses Rule 0a-10 on identical geometry.
        let base_jin = vec![
            mk(vec![pt(0.74, 0.00), pt(0.14, 0.29)]), // top_pie (overlaps left_shupie in x & y; h = 2.9 <= 3.0)
            mk(vec![pt(0.24, 0.34), pt(1.00, 0.32)]), // mid_bar (0.94 mm from top_pie end; within ls.right + 0.12*cw)
            mk(vec![pt(0.22, 0.15), pt(0.10, 1.00)]), // left_shupie (1.54 mm from top_pie end)
            mk(vec![pt(0.68, 0.37), pt(0.82, 0.96)]), // right_stem
        ];
        let center_out = run(base_jin.clone());
        let mut native_jin = base_jin;
        for s in &mut native_jin {
            s.kind = Kind::Native;
        }
        let native_out = run(native_jin);
        assert!(
            max_yd(&center_out[1]) >= 9.8,
            "Centerline must apply Rule 0a-10 (left_shupie at #1)"
        );
        assert!(
            max_yd(&native_out[1]) <= 4.0,
            "Kind::Native must bypass Rule 0a-10 (mid_bar stays at #1), got max_yd={}",
            max_yd(&native_out[1])
        );

        // 5. Negative guard: `升`-style piercing vertical stem (`rs.top < mb.top - 0.08*ch`) rejected.
        let sheng_like = run(vec![
            mk(vec![pt(0.74, 0.00), pt(0.14, 0.29)]), // top_pie
            mk(vec![pt(0.24, 0.34), pt(1.00, 0.32)]), // mid_bar
            mk(vec![pt(0.22, 0.15), pt(0.10, 1.00)]), // left_shupie
            mk(vec![pt(0.62, 0.08), pt(0.65, 1.00)]), // piercing vertical stem
        ]);
        assert!(
            max_yd(&sheng_like[1]) <= 4.0,
            "piercing vertical stem must not trigger Rule 0a-10"
        );
    }

    #[test]
    fn rule_0a11_niu_radical_and_sheng_order_and_guards() {
        let cancel = Cancellation::default();
        let mk = |pts: Vec<Point>| Stroke {
            pts,
            closed: false,
            kind: Kind::Centerline,
            pressure: Vec::new(),
            color: [0, 0, 0],
            is_dot_dab: false,
            widths: None,
        };
        let run = |strokes: Vec<Stroke>| {
            let mut p = Project {
                width_mm: 60.0,
                height_mm: 60.0,
                strokes,
                blocks: Vec::new(),
                page_meta: None,
            };
            p.arrange(&cancel).unwrap();
            p.strokes
        };
        let pt_s = |cw: f64, ch: f64, x: f64, yd: f64| [10.0 + x * cw, 50.0 - yd * ch];
        let min_yd = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| 50.0 - p[1])
                .fold(f64::INFINITY, f64::min)
        };
        let max_yd = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| 50.0 - p[1])
                .fold(f64::NEG_INFINITY, f64::max)
        };
        let min_x = |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min);
        let max_x = |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max);

        // 1. Branch A: standalone `牛` with neighbor stub -> `[pie, ub, stub, lb, stem]` (or stub next to nearest core stroke).
        let pt = |x: f64, yd: f64| pt_s(10.0, 10.0, x, yd);
        let niu = run(vec![
            mk(vec![pt(0.34, 0.27), pt(0.83, 0.25)]), // ub
            mk(vec![pt(0.27, 0.17), pt(0.08, 0.54)]), // pie
            mk(vec![pt(0.00, 0.60), pt(1.00, 0.56)]), // lb
            mk(vec![pt(0.48, 0.00), pt(0.51, 1.00)]), // stem
            mk(vec![pt(0.31, 0.21), pt(0.35, 0.22)]), // stub near pie & ub
        ]);
        assert_eq!(niu.len(), 5);
        assert!(
            max_x(&niu[0]) <= 13.0 && max_yd(&niu[0]) >= 5.0,
            "pie first in 牛"
        );
        // Check core strokes appear in order [pie, ub, lb, stem] ignoring stub slot.
        let niu_core: Vec<&Stroke> = niu
            .iter()
            .filter(|s| max_x(s) - min_x(s) > 1.2 || max_yd(s) - min_yd(s) > 1.0)
            .collect();
        assert_eq!(niu_core.len(), 4);
        assert!(max_x(niu_core[0]) <= 13.0, "core 0 is pie");
        assert!(
            min_x(niu_core[1]) >= 13.0 && max_yd(niu_core[1]) <= 3.0,
            "core 1 is ub"
        );
        assert!(
            min_x(niu_core[2]) <= 10.2 && max_x(niu_core[2]) >= 19.8,
            "core 2 is lb"
        );
        assert!(
            min_yd(niu_core[3]) <= 0.2 && max_yd(niu_core[3]) >= 9.8,
            "core 3 is stem"
        );

        // 2. Branch B1: tall `牜` intact `stem` + `ti` -> `[pie, ub, stem, ti]`.
        let ptn = |x: f64, yd: f64| pt_s(6.0, 10.0, x, yd);
        let b1 = run(vec![
            mk(vec![ptn(0.38, 0.30), ptn(0.96, 0.28)]), // ub
            mk(vec![ptn(0.30, 0.16), ptn(0.06, 0.52)]), // pie
            mk(vec![ptn(0.00, 0.70), ptn(0.92, 0.54)]), // ti
            mk(vec![ptn(0.52, 0.00), ptn(0.58, 1.00)]), // stem
        ]);
        assert_eq!(b1.len(), 4);
        assert!(max_x(&b1[0]) <= 12.0, "B1 pie first");
        assert!(
            min_x(&b1[1]) >= 12.0 && max_yd(&b1[1]) <= 3.2,
            "B1 ub second"
        );
        assert!(
            min_yd(&b1[2]) <= 0.2 && max_yd(&b1[2]) >= 9.8,
            "B1 stem third"
        );
        assert!(
            min_x(&b1[3]) <= 10.2 && max_yd(&b1[3]) >= 6.8,
            "B1 ti fourth"
        );

        // 3. Branch B2: tall `牜` intact `stem` + split `lti` + `rti` -> `[pie, ub, stem, lti, rti]`.
        let b2 = run(vec![
            mk(vec![ptn(0.38, 0.30), ptn(0.96, 0.28)]), // ub
            mk(vec![ptn(0.30, 0.16), ptn(0.06, 0.52)]), // pie
            mk(vec![ptn(0.00, 0.69), ptn(0.48, 0.62)]), // lti
            mk(vec![ptn(0.52, 0.00), ptn(0.58, 1.00)]), // stem
            mk(vec![ptn(0.58, 0.59), ptn(0.96, 0.52)]), // rti
        ]);
        assert_eq!(b2.len(), 5);
        assert!(max_x(&b2[0]) <= 12.0, "B2 pie first");
        assert!(
            min_x(&b2[1]) >= 12.0 && max_yd(&b2[1]) <= 3.2,
            "B2 ub second"
        );
        assert!(
            min_yd(&b2[2]) <= 0.2 && max_yd(&b2[2]) >= 9.8,
            "B2 stem third"
        );
        assert!(min_x(&b2[3]) <= 10.2, "B2 lti fourth");
        assert!(min_x(&b2[4]) >= 13.0, "B2 rti fifth");

        // 4. Branch B3: tall `牜` split `us` + `ls` + intact `full_ti` -> `[pie, ub, us, ls, full_ti]`.
        let b3 = run(vec![
            mk(vec![ptn(0.38, 0.30), ptn(0.96, 0.28)]), // ub
            mk(vec![ptn(0.55, 0.00), ptn(0.62, 0.54)]), // us
            mk(vec![ptn(0.30, 0.16), ptn(0.06, 0.52)]), // pie
            mk(vec![ptn(0.00, 0.71), ptn(1.00, 0.46)]), // full_ti
            mk(vec![ptn(0.52, 0.65), ptn(0.58, 1.00)]), // ls
        ]);
        assert_eq!(b3.len(), 5);
        assert!(max_x(&b3[0]) <= 12.0, "B3 pie first");
        assert!(
            min_x(&b3[1]) >= 12.0 && max_yd(&b3[1]) <= 3.2,
            "B3 ub second"
        );
        assert!(
            min_yd(&b3[2]) <= 0.2 && max_yd(&b3[2]) <= 5.6,
            "B3 us third"
        );
        assert!(
            min_yd(&b3[3]) >= 6.4 && max_yd(&b3[3]) >= 9.8,
            "B3 ls fourth"
        );
        assert!(
            min_x(&b3[4]) <= 10.2 && max_x(&b3[4]) >= 15.8,
            "B3 full_ti fifth"
        );

        // 5. Branch C: `生` -> `[pie, ub, mb, stem, bb]`.
        let sheng = run(vec![
            mk(vec![pt(0.34, 0.32), pt(0.86, 0.30)]), // ub
            mk(vec![pt(0.28, 0.14), pt(0.10, 0.57)]), // pie
            mk(vec![pt(0.24, 0.63), pt(0.82, 0.61)]), // mb
            mk(vec![pt(0.50, 0.00), pt(0.53, 0.96)]), // stem
            mk(vec![pt(0.00, 1.00), pt(1.00, 0.95)]), // bb
        ]);
        assert_eq!(sheng.len(), 5);
        assert!(max_x(&sheng[0]) <= 13.0, "生 pie first");
        assert!(
            min_x(&sheng[1]) >= 13.0 && max_yd(&sheng[1]) <= 3.4,
            "生 ub second"
        );
        assert!(
            min_yd(&sheng[2]) >= 6.0 && max_yd(&sheng[2]) <= 6.5,
            "生 mb third"
        );
        assert!(
            min_yd(&sheng[3]) <= 0.2 && max_yd(&sheng[3]) >= 9.4,
            "生 stem fourth"
        );
        assert!(
            min_x(&sheng[4]) <= 10.2 && max_x(&sheng[4]) >= 19.8,
            "生 bb fifth"
        );

        // 6. Negative guard: `Kind::Native` bypasses Rule 0a-11 on identical `牛` geometry.
        let base_niu = vec![
            mk(vec![pt(0.34, 0.27), pt(0.83, 0.25)]), // ub
            mk(vec![pt(0.27, 0.17), pt(0.08, 0.54)]), // pie
            mk(vec![pt(0.00, 0.60), pt(1.00, 0.56)]), // lb
            mk(vec![pt(0.48, 0.00), pt(0.51, 1.00)]), // stem
        ];
        let c_out = run(base_niu.clone());
        let mut n_niu = base_niu;
        for s in &mut n_niu {
            s.kind = Kind::Native;
        }
        let n_out = run(n_niu);
        assert!(
            max_x(&c_out[0]) <= 13.0,
            "Centerline must reorder 牛 pie first"
        );
        assert!(
            min_x(&n_out[0]) >= 13.0,
            "Kind::Native must bypass Rule 0a-11 (ub stays first)"
        );

        // 7. Negative guard: `午`-style non-piercing stem (`stem.top >= ub.top`) rejected.
        let wu_like = run(vec![
            mk(vec![pt(0.34, 0.25), pt(0.83, 0.23)]), // ub
            mk(vec![pt(0.27, 0.05), pt(0.08, 0.45)]), // pie (starts higher)
            mk(vec![pt(0.00, 0.56), pt(1.00, 0.54)]), // lb
            mk(vec![pt(0.50, 0.24), pt(0.51, 1.00)]), // non-piercing stem
        ]);
        assert!(
            min_x(&wu_like[0]) >= 13.0,
            "午-like non-piercing stem must not trigger Rule 0a-11"
        );

        // 8. Negative guard: `告`-style non-protruding stem (`lb.bottom == c_bottom`) bypasses Rule 0a-11.
        // Compare Centerline vs Kind::Native so unrelated Rule 3a bottom-bar peeling doesn't mask the check.
        let gao_base = vec![
            mk(vec![pt(0.34, 0.27), pt(0.83, 0.25)]), // ub
            mk(vec![pt(0.27, 0.17), pt(0.08, 0.54)]), // pie
            mk(vec![pt(0.00, 0.98), pt(1.00, 0.94)]), // bottom bar (no stem protrusion)
            mk(vec![pt(0.48, 0.00), pt(0.51, 0.94)]), // stem stopping at bar
        ];
        let gao_c = run(gao_base.clone());
        let mut gao_n_in = gao_base;
        for s in &mut gao_n_in {
            s.kind = Kind::Native;
        }
        let gao_n = run(gao_n_in);
        let gao_c_pts: Vec<&[Point]> = gao_c.iter().map(|s| s.pts.as_slice()).collect();
        let gao_n_pts: Vec<&[Point]> = gao_n.iter().map(|s| s.pts.as_slice()).collect();
        assert_eq!(
            gao_c_pts, gao_n_pts,
            "告-top non-protruding stem must not trigger Rule 0a-11"
        );

        // 9. Negative guard: distant unassociated stub (> 0.10*cw/ch from core strokes) bypasses Rule 0a-11.
        let far_base = vec![
            mk(vec![pt(0.34, 0.27), pt(0.83, 0.25)]), // ub
            mk(vec![pt(0.27, 0.17), pt(0.08, 0.54)]), // pie
            mk(vec![pt(0.00, 0.60), pt(1.00, 0.56)]), // lb
            mk(vec![pt(0.48, 0.00), pt(0.51, 1.00)]), // stem
            mk(vec![pt(0.88, 0.90), pt(0.95, 0.94)]), // far stub in bottom-right corner
        ];
        let far_c = run(far_base.clone());
        let mut far_n_in = far_base;
        for s in &mut far_n_in {
            s.kind = Kind::Native;
        }
        let far_n = run(far_n_in);
        let far_c_pts: Vec<&[Point]> = far_c.iter().map(|s| s.pts.as_slice()).collect();
        let far_n_pts: Vec<&[Point]> = far_n.iter().map(|s| s.pts.as_slice()).collect();
        assert_eq!(
            far_c_pts, far_n_pts,
            "distant stub must fail proximity guard and bypass Rule 0a-11"
        );
    }

    #[test]
    fn rule_0a12_shi_and_stone_radical_order_and_guards() {
        let cancel = Cancellation::default();
        let mk = |pts: Vec<Point>| Stroke {
            pts,
            closed: false,
            kind: Kind::Centerline,
            pressure: Vec::new(),
            color: [0, 0, 0],
            is_dot_dab: false,
            widths: None,
        };
        let run = |strokes: Vec<Stroke>| {
            let mut p = Project {
                width_mm: 60.0,
                height_mm: 60.0,
                strokes,
                blocks: Vec::new(),
                page_meta: None,
            };
            p.arrange(&cancel).unwrap();
            p.strokes
        };
        let pt = |x: f64, yd: f64| [10.0 + x * 8.0, 50.0 - yd * 10.0];
        let min_yd = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| 50.0 - p[1])
                .fold(f64::INFINITY, f64::min)
        };
        let max_yd = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| 50.0 - p[1])
                .fold(f64::NEG_INFINITY, f64::max)
        };
        let min_x = |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min);
        let max_x = |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max);
        let assert_same_as_native = |base: Vec<Stroke>, msg: &str| {
            let c_out = run(base.clone());
            let mut n_in = base;
            for s in &mut n_in {
                s.kind = Kind::Native;
            }
            let n_out = run(n_in);
            let c_pts: Vec<&[Point]> = c_out.iter().map(|s| s.pts.as_slice()).collect();
            let n_pts: Vec<&[Point]> = n_out.iter().map(|s| s.pts.as_slice()).collect();
            assert_eq!(c_pts, n_pts, "{msg}");
        };

        // 1. K1: standard 3-stroke `口` fed `[tb, pie, hz, bb, lv]` + corner stub -> `[tb, pie, lv, hz, bb]` (+ stub).
        let k1 = run(vec![
            mk(vec![pt(0.04, 0.02), pt(1.00, 0.00)]), // tb
            mk(vec![pt(0.48, 0.10), pt(0.00, 0.80)]), // pie
            mk(vec![pt(0.42, 0.44), pt(0.84, 0.44), pt(0.84, 0.84)]), // hz
            mk(vec![pt(0.44, 0.90), pt(0.90, 0.88)]), // bb
            mk(vec![pt(0.31, 0.50), pt(0.37, 1.00)]), // lv (last)
            mk(vec![pt(0.39, 0.54), pt(0.44, 0.57)]), // stub near lv & hz
        ]);
        assert_eq!(k1.len(), 6);
        let k1_core: Vec<&Stroke> = k1
            .iter()
            .filter(|s| max_x(s) - min_x(s) > 0.6 || max_yd(s) - min_yd(s) > 0.6)
            .collect();
        assert_eq!(k1_core.len(), 5);
        assert!(max_yd(k1_core[0]) <= 0.4, "K1 tb first");
        assert!(
            min_x(k1_core[1]) <= 10.2 && max_yd(k1_core[1]) >= 7.8,
            "K1 pie second"
        );
        assert!(
            max_x(k1_core[2]) <= 13.2 && max_yd(k1_core[2]) >= 9.8,
            "K1 lv third"
        );
        assert!(
            min_yd(k1_core[3]) <= 4.6 && max_x(k1_core[3]) >= 16.5,
            "K1 hz fourth"
        );
        assert!(min_yd(k1_core[4]) >= 8.6, "K1 bb fifth");

        // 2. K2: corner-split 4-stroke `口` fed `[tb, lv, pie, ktb, rv, bb]` -> `[tb, pie, lv, ktb, rv, bb]`.
        let k2 = run(vec![
            mk(vec![pt(0.04, 0.02), pt(1.00, 0.00)]), // tb
            mk(vec![pt(0.31, 0.50), pt(0.37, 1.00)]), // lv (early)
            mk(vec![pt(0.48, 0.10), pt(0.00, 0.80)]), // pie
            mk(vec![pt(0.42, 0.44), pt(0.86, 0.44)]), // ktb
            mk(vec![pt(0.86, 0.50), pt(0.84, 0.82)]), // rv
            mk(vec![pt(0.44, 0.90), pt(0.90, 0.88)]), // bb
        ]);
        assert_eq!(k2.len(), 6);
        assert!(max_yd(&k2[0]) <= 0.4, "K2 tb first");
        assert!(min_x(&k2[1]) <= 10.2, "K2 pie second");
        assert!(
            max_x(&k2[2]) <= 13.2 && max_yd(&k2[2]) >= 9.8,
            "K2 lv third"
        );
        assert!(max_yd(&k2[3]) <= 4.6, "K2 ktb fourth");
        assert!(
            min_x(&k2[4]) >= 16.5 && max_yd(&k2[4]) <= 8.4,
            "K2 rv fifth"
        );
        assert!(min_yd(&k2[5]) >= 8.6, "K2 bb sixth");

        // 3. K3: `lv` + fused 3-wall `コ` -> `[tb, pie, lv, cf]` (and with `br_tail`).
        let k3 = run(vec![
            mk(vec![pt(0.04, 0.02), pt(1.00, 0.00)]), // tb
            mk(vec![pt(0.48, 0.10), pt(0.00, 0.80)]), // pie
            mk(vec![
                pt(0.42, 0.44),
                pt(0.84, 0.44),
                pt(0.84, 0.86),
                pt(0.44, 0.88),
            ]), // cf
            mk(vec![pt(0.31, 0.50), pt(0.37, 1.00)]), // lv
        ]);
        assert_eq!(k3.len(), 4);
        assert!(max_yd(&k3[0]) <= 0.4, "K3 tb first");
        assert!(min_x(&k3[1]) <= 10.2, "K3 pie second");
        assert!(
            max_x(&k3[2]) <= 13.2 && max_yd(&k3[2]) >= 9.8,
            "K3 lv third"
        );
        assert!(max_x(&k3[3]) >= 16.5, "K3 cf fourth");

        let k3t = run(vec![
            mk(vec![pt(0.04, 0.02), pt(1.00, 0.00)]), // tb
            mk(vec![pt(0.48, 0.10), pt(0.00, 0.80)]), // pie
            mk(vec![
                pt(0.42, 0.44),
                pt(0.84, 0.44),
                pt(0.84, 0.86),
                pt(0.44, 0.88),
            ]), // cf
            mk(vec![pt(0.86, 0.88), pt(1.00, 0.89)]), // br_tail
            mk(vec![pt(0.31, 0.50), pt(0.37, 1.00)]), // lv
        ]);
        assert_eq!(k3t.len(), 5);
        assert!(
            max_x(&k3t[2]) <= 13.2 && max_yd(&k3t[2]) >= 9.8,
            "K3t lv third"
        );
        assert!(min_x(&k3t[4]) >= 16.7, "K3t br_tail fifth");

        // 4. Negative guard: `Kind::Native` bypasses Rule 0a-12 on identical K1 geometry.
        let base_k1 = vec![
            mk(vec![pt(0.04, 0.02), pt(1.00, 0.00)]), // tb
            mk(vec![pt(0.48, 0.10), pt(0.00, 0.80)]), // pie
            mk(vec![pt(0.42, 0.44), pt(0.84, 0.44), pt(0.84, 0.84)]), // hz
            mk(vec![pt(0.44, 0.90), pt(0.90, 0.88)]), // bb
            mk(vec![pt(0.31, 0.50), pt(0.37, 1.00)]), // lv
        ];
        let c_out = run(base_k1.clone());
        let mut n_in = base_k1;
        for s in &mut n_in {
            s.kind = Kind::Native;
        }
        let n_out = run(n_in);
        assert!(max_x(&c_out[2]) <= 13.2, "Centerline puts lv at #2");
        assert!(
            max_x(&n_out[2]) >= 16.5,
            "Kind::Native keeps hz ahead of lv"
        );

        // 5. Negative guards: `右`-like piercing `pie`, `厂`/`后`-like left-edge `pie`,
        // `百`-like short `pie`, and distant unassociated `stub`.
        assert_same_as_native(
            vec![
                mk(vec![pt(0.04, 0.22), pt(1.00, 0.20)]), // bar below pie top
                mk(vec![pt(0.48, 0.00), pt(0.00, 0.80)]), // piercing pie
                mk(vec![pt(0.42, 0.44), pt(0.84, 0.44), pt(0.84, 0.84)]),
                mk(vec![pt(0.44, 0.90), pt(0.90, 0.88)]),
                mk(vec![pt(0.31, 0.50), pt(0.37, 1.00)]),
            ],
            "右-like piercing pie must bypass Rule 0a-12",
        );
        assert_same_as_native(
            vec![
                mk(vec![pt(0.04, 0.02), pt(1.00, 0.00)]),
                mk(vec![pt(0.10, 0.10), pt(0.00, 0.80)]), // corner-hung pie
                mk(vec![pt(0.42, 0.44), pt(0.84, 0.44), pt(0.84, 0.84)]),
                mk(vec![pt(0.44, 0.90), pt(0.90, 0.88)]),
                mk(vec![pt(0.31, 0.50), pt(0.37, 1.00)]),
            ],
            "厂-like corner-hung pie must bypass Rule 0a-12",
        );
        assert_same_as_native(
            vec![
                mk(vec![pt(0.04, 0.02), pt(1.00, 0.00)]),
                mk(vec![pt(0.48, 0.10), pt(0.34, 0.34)]), // short top tick (百-like)
                mk(vec![pt(0.42, 0.44), pt(0.84, 0.44), pt(0.84, 0.84)]),
                mk(vec![pt(0.44, 0.90), pt(0.90, 0.88)]),
                mk(vec![pt(0.31, 0.50), pt(0.37, 1.00)]),
            ],
            "百-like short pie must bypass Rule 0a-12",
        );
        // Distant stub in bottom-left (> 0.10*cw/ch from core strokes) fails stub proximity guard.
        // Assert Rule 0a-12's canonical [tb, pie, lv, hz, bb] sequence is not emitted (unrelated
        // Rule 1/Rule 3a canonical travel gating can still reorder a 6-stroke cell vs Kind::Native).
        let far_out = run(vec![
            mk(vec![pt(0.04, 0.02), pt(1.00, 0.00)]),
            mk(vec![pt(0.48, 0.10), pt(0.00, 0.80)]),
            mk(vec![pt(0.42, 0.44), pt(0.84, 0.44), pt(0.84, 0.84)]),
            mk(vec![pt(0.44, 0.90), pt(0.90, 0.88)]),
            mk(vec![pt(0.31, 0.50), pt(0.37, 1.00)]),
            mk(vec![pt(0.00, 0.92), pt(0.07, 0.96)]), // far stub (> 0.12*ch below pie, > 0.24*cw left of lv)
        ]);
        let far_core: Vec<&Stroke> = far_out
            .iter()
            .filter(|s| max_x(s) - min_x(s) > 0.6 || max_yd(s) - min_yd(s) > 0.6)
            .collect();
        assert_eq!(far_core.len(), 5);
        let fired_0a12 = max_yd(far_core[0]) <= 0.4
            && min_x(far_core[1]) <= 10.2
            && max_yd(far_core[1]) >= 7.8
            && max_x(far_core[2]) <= 13.2
            && max_yd(far_core[2]) >= 9.8
            && min_yd(far_core[3]) <= 4.6
            && max_x(far_core[3]) >= 16.5
            && min_yd(far_core[4]) >= 8.6;
        assert!(
            !fired_0a12,
            "distant stub must fail proximity guard and bypass Rule 0a-12"
        );
    }

    #[test]
    fn rule_0a13_chong_and_insect_radical_order_and_guards() {
        let cancel = Cancellation::default();
        let mk = |pts: Vec<Point>| Stroke {
            pts,
            closed: false,
            kind: Kind::Centerline,
            pressure: Vec::new(),
            color: [0, 0, 0],
            is_dot_dab: false,
            widths: None,
        };
        let run = |strokes: Vec<Stroke>| {
            let mut p = Project {
                width_mm: 60.0,
                height_mm: 60.0,
                strokes,
                blocks: Vec::new(),
                page_meta: None,
            };
            p.arrange(&cancel).unwrap();
            p.strokes
        };
        let pt = |x: f64, yd: f64| [10.0 + x * 8.0, 50.0 - yd * 10.0];
        let min_yd = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| 50.0 - p[1])
                .fold(f64::INFINITY, f64::min)
        };
        let max_yd = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| 50.0 - p[1])
                .fold(f64::NEG_INFINITY, f64::max)
        };
        let min_x = |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min);
        let max_x = |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max);
        let is_cv = |s: &Stroke| min_yd(s) <= 0.2 && max_yd(s) >= 8.8 && max_x(s) - min_x(s) <= 1.0;
        let is_ti = |s: &Stroke| min_x(s) <= 10.2 && min_yd(s) >= 8.4 && max_x(s) - min_x(s) >= 4.8;
        let is_dot = |s: &Stroke| min_x(s) >= 15.8 && min_yd(s) >= 7.0 && max_x(s) >= 17.8;
        let is_lv = |s: &Stroke| max_x(s) <= 11.4 && min_yd(s) >= 2.6 && max_yd(s) <= 6.6;
        let assert_same_as_native = |base: Vec<Stroke>, msg: &str| {
            let c_out = run(base.clone());
            let mut n_in = base;
            for s in &mut n_in {
                s.kind = Kind::Native;
            }
            let n_out = run(n_in);
            let c_pts: Vec<&[Point]> = c_out.iter().map(|s| s.pts.as_slice()).collect();
            let n_pts: Vec<&[Point]> = n_out.iter().map(|s| s.pts.as_slice()).collect();
            assert_eq!(c_pts, n_pts, "{msg}");
        };

        // 1. C2: standard 3-stroke `口` fed scrambled `[cv, hz, dot, lv, kb, ti]`.
        let base_c2 = vec![
            mk(vec![pt(0.44, 0.00), pt(0.46, 0.90)]), // cv
            mk(vec![pt(0.20, 0.28), pt(0.84, 0.28), pt(0.82, 0.56)]), // hz
            mk(vec![pt(0.76, 0.74), pt(1.00, 0.96)]), // dot
            mk(vec![pt(0.10, 0.30), pt(0.14, 0.62)]), // lv
            mk(vec![pt(0.20, 0.64), pt(0.76, 0.62)]), // kb
            mk(vec![pt(0.00, 0.98), pt(0.84, 0.88)]), // ti
        ];
        let c2 = run(base_c2.clone());
        assert_eq!(c2.len(), 6);
        assert!(is_lv(&c2[0]), "C2 lv first");
        assert!(
            min_yd(&c2[1]) <= 3.0 && max_x(&c2[1]) >= 16.5,
            "C2 hz second"
        );
        assert!(
            min_yd(&c2[2]) >= 6.0 && max_yd(&c2[2]) <= 6.6,
            "C2 kb third"
        );
        assert!(is_cv(&c2[3]), "C2 cv fourth");
        assert!(is_ti(&c2[4]), "C2 ti fifth");
        assert!(is_dot(&c2[5]), "C2 dot sixth");

        // `Kind::Native` must strictly bypass Rule 0a-13 on identical C2 geometry.
        let mut n_in = base_c2;
        for s in &mut n_in {
            s.kind = Kind::Native;
        }
        let n_out = run(n_in);
        assert!(
            !is_lv(&n_out[0]) || !is_cv(&n_out[3]) || !is_ti(&n_out[4]),
            "Kind::Native bypasses Rule 0a-13"
        );
        let n_pts: Vec<&[Point]> = n_out.iter().map(|s| s.pts.as_slice()).collect();
        let c_pts: Vec<&[Point]> = c2.iter().map(|s| s.pts.as_slice()).collect();
        assert_ne!(
            c_pts, n_pts,
            "Centerline C2 differs from Kind::Native greedy order"
        );

        // 2. C3: corner-split 4-stroke `口`, reversed R->L `ti` (`蜡`-style), and nearby stub.
        let c3 = run(vec![
            mk(vec![pt(0.44, 0.00), pt(0.46, 0.90)]), // cv
            mk(vec![pt(0.20, 0.28), pt(0.84, 0.28)]), // ktb
            mk(vec![pt(0.84, 0.35), pt(0.82, 0.56)]), // rv
            mk(vec![pt(0.20, 0.64), pt(0.76, 0.62)]), // kb
            mk(vec![pt(0.10, 0.30), pt(0.14, 0.62)]), // lv
            mk(vec![pt(0.76, 0.74), pt(1.00, 0.96)]), // dot
            mk(vec![pt(0.84, 0.88), pt(0.00, 0.98)]), // reversed ti
            mk(vec![pt(0.08, 0.22), pt(0.15, 0.25)]), // nearby micro-stub
        ]);
        assert_eq!(c3.len(), 8);
        let c3_core: Vec<&Stroke> = c3
            .iter()
            .filter(|s| max_x(s) - min_x(s) > 0.8 || max_yd(s) - min_yd(s) > 0.8)
            .collect();
        assert_eq!(c3_core.len(), 7);
        let dump = |v: &[&Stroke]| -> Vec<(f64, f64, f64, f64)> {
            v.iter()
                .map(|s| (min_x(s), min_yd(s), max_x(s), max_yd(s)))
                .collect()
        };
        assert!(is_lv(c3_core[0]), "C3 lv first: {:?}", dump(&c3_core));
        assert!(
            max_yd(c3_core[1]) <= 3.0,
            "C3 ktb second: {:?}",
            dump(&c3_core)
        );
        assert!(
            min_x(c3_core[2]) >= 16.4 && max_yd(c3_core[2]) <= 5.8,
            "C3 rv third: {:?}",
            dump(&c3_core)
        );
        assert!(
            min_yd(c3_core[3]) >= 6.0 && max_yd(c3_core[3]) <= 6.6,
            "C3 kb fourth: {:?}",
            dump(&c3_core)
        );
        assert!(is_cv(c3_core[4]), "C3 cv fifth: {:?}", dump(&c3_core));
        assert!(
            is_ti(c3_core[5]),
            "C3 reversed ti sixth: {:?}",
            dump(&c3_core)
        );
        assert!(is_dot(c3_core[6]), "C3 dot seventh: {:?}", dump(&c3_core));

        // 3. C1 (`lv` + 3-wall `横折横`) and C0 (closed 4-wall loop).
        let c1 = run(vec![
            mk(vec![pt(0.44, 0.00), pt(0.46, 0.90)]), // cv
            mk(vec![pt(0.76, 0.74), pt(1.00, 0.96)]), // dot
            mk(vec![
                pt(0.20, 0.28),
                pt(0.84, 0.28),
                pt(0.84, 0.62),
                pt(0.20, 0.64),
            ]), // klp
            mk(vec![pt(0.10, 0.30), pt(0.14, 0.62)]), // lv
            mk(vec![pt(0.00, 0.98), pt(0.84, 0.88)]), // ti
        ]);
        assert_eq!(c1.len(), 5);
        assert!(is_lv(&c1[0]), "C1 lv first");
        assert!(
            max_x(&c1[1]) >= 16.5 && min_yd(&c1[1]) <= 3.0,
            "C1 klp second"
        );
        assert!(is_cv(&c1[2]), "C1 cv third");
        assert!(is_ti(&c1[3]), "C1 ti fourth");
        assert!(is_dot(&c1[4]), "C1 dot fifth");

        let c0 = run(vec![
            mk(vec![pt(0.44, 0.00), pt(0.46, 0.90)]), // cv
            mk(vec![pt(0.00, 0.98), pt(0.84, 0.88)]), // ti
            mk(vec![pt(0.76, 0.74), pt(1.00, 0.96)]), // dot
            mk(vec![
                pt(0.10, 0.30),
                pt(0.84, 0.28),
                pt(0.84, 0.62),
                pt(0.14, 0.64),
                pt(0.10, 0.36),
            ]), // closed loop
        ]);
        assert_eq!(c0.len(), 4);
        assert!(
            min_x(&c0[0]) <= 11.0 && max_x(&c0[0]) >= 16.5,
            "C0 loop first"
        );
        assert!(is_cv(&c0[1]), "C0 cv second");
        assert!(is_ti(&c0[2]), "C0 ti third");
        assert!(is_dot(&c0[3]), "C0 dot fourth");

        // 4. Negative guards: `中`/`申` (cv runs to bottom, no ti/dot), `束` (left pie doesn't cross cv),
        // internal bar inside `口` (`日`/`田`-style), and distant micro-stub.
        assert_same_as_native(
            vec![
                mk(vec![pt(0.44, 0.00), pt(0.46, 1.00)]), // cv to bottom
                mk(vec![pt(0.10, 0.30), pt(0.14, 0.62)]),
                mk(vec![pt(0.20, 0.28), pt(0.84, 0.28), pt(0.82, 0.56)]),
                mk(vec![pt(0.20, 0.64), pt(0.76, 0.62)]),
            ],
            "中-like glyph must bypass Rule 0a-13",
        );
        assert_same_as_native(
            vec![
                mk(vec![pt(0.44, 0.00), pt(0.46, 0.90)]), // cv
                mk(vec![pt(0.10, 0.30), pt(0.14, 0.62)]),
                mk(vec![pt(0.20, 0.28), pt(0.84, 0.28), pt(0.82, 0.56)]),
                mk(vec![pt(0.20, 0.64), pt(0.76, 0.62)]),
                mk(vec![pt(0.00, 0.98), pt(0.42, 0.88)]), // left-only pie (doesn't cross cv)
                mk(vec![pt(0.76, 0.74), pt(1.00, 0.96)]),
            ],
            "束-like bottom-left pie must bypass Rule 0a-13",
        );
        assert_same_as_native(
            vec![
                mk(vec![pt(0.44, 0.00), pt(0.46, 0.90)]), // cv
                mk(vec![pt(0.10, 0.30), pt(0.14, 0.62)]),
                mk(vec![pt(0.20, 0.28), pt(0.84, 0.28), pt(0.82, 0.56)]),
                mk(vec![pt(0.20, 0.45), pt(0.76, 0.45)]), // extra inner bar
                mk(vec![pt(0.20, 0.64), pt(0.76, 0.62)]),
                mk(vec![pt(0.00, 0.98), pt(0.84, 0.88)]),
                mk(vec![pt(0.76, 0.74), pt(1.00, 0.96)]),
            ],
            "inner horizontal bar inside 口 must bypass Rule 0a-13",
        );
        let far_out = run(vec![
            mk(vec![pt(0.44, 0.00), pt(0.46, 0.90)]),
            mk(vec![pt(0.20, 0.28), pt(0.84, 0.28), pt(0.82, 0.56)]),
            mk(vec![pt(0.76, 0.74), pt(1.00, 0.96)]),
            mk(vec![pt(0.10, 0.30), pt(0.14, 0.62)]),
            mk(vec![pt(0.20, 0.64), pt(0.76, 0.62)]),
            mk(vec![pt(0.00, 0.98), pt(0.84, 0.88)]),
            mk(vec![pt(0.00, 0.00), pt(0.07, 0.03)]), // distant top-left stub
        ]);
        let far_core: Vec<&Stroke> = far_out
            .iter()
            .filter(|s| max_x(s) - min_x(s) > 0.8 || max_yd(s) - min_yd(s) > 0.8)
            .collect();
        assert_eq!(far_core.len(), 6);
        let fired_0a13 = is_lv(far_core[0])
            && min_yd(far_core[1]) <= 3.0
            && max_x(far_core[1]) >= 16.5
            && min_yd(far_core[2]) >= 6.0
            && max_yd(far_core[2]) <= 6.6
            && is_cv(far_core[3])
            && is_ti(far_core[4])
            && is_dot(far_core[5]);
        assert!(
            !fired_0a13,
            "distant stub must fail proximity guard and bypass Rule 0a-13"
        );
    }

    #[test]
    fn rule_0a14_bei_jian_ye_order_and_guards() {
        let cancel = Cancellation::default();
        let mk = |pts: Vec<Point>| Stroke {
            pts,
            closed: false,
            kind: Kind::Centerline,
            pressure: Vec::new(),
            color: [0, 0, 0],
            is_dot_dab: false,
            widths: None,
        };
        let run = |strokes: Vec<Stroke>| {
            let mut p = Project {
                width_mm: 60.0,
                height_mm: 60.0,
                strokes,
                blocks: Vec::new(),
                page_meta: None,
            };
            p.arrange(&cancel).unwrap();
            p.strokes
        };
        let pt = |x: f64, yd: f64| [10.0 + x * 8.0, 50.0 - yd * 10.0];
        let min_yd = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| 50.0 - p[1])
                .fold(f64::INFINITY, f64::min)
        };
        let max_yd = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| 50.0 - p[1])
                .fold(f64::NEG_INFINITY, f64::max)
        };
        let min_x = |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min);
        let max_x = |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max);
        let is_lv = |s: &Stroke, top_max: f64| {
            max_x(s) <= 12.2 && min_yd(s) <= top_max && max_yd(s) >= 5.8 && max_yd(s) <= 7.8
        };
        let is_hz = |s: &Stroke, top_max: f64| {
            min_x(s) >= 11.4 && max_x(s) >= 16.0 && min_yd(s) <= top_max && max_yd(s) >= 5.6
        };
        let is_ktb = |s: &Stroke, top_max: f64| {
            min_x(s) >= 11.4
                && max_x(s) >= 15.6
                && min_yd(s) <= top_max
                && max_yd(s) - min_yd(s) <= 0.8
        };
        let is_rv = |s: &Stroke| {
            min_x(s) >= 15.8 && max_x(s) - min_x(s) <= 1.0 && max_yd(s) >= 5.6 && max_yd(s) <= 7.8
        };
        let is_pie = |s: &Stroke| {
            min_x(s) <= 11.2 && max_x(s) >= 13.4 && max_yd(s) >= 9.2 && max_yd(s) - min_yd(s) >= 4.5
        };
        let is_dot = |s: &Stroke| {
            min_x(s) >= 14.4 && max_x(s) >= 17.4 && min_yd(s) >= 7.2 && max_yd(s) - min_yd(s) <= 3.0
        };
        let is_swg = |s: &Stroke| {
            min_x(s) >= 14.2 && max_x(s) >= 17.6 && max_yd(s) >= 9.2 && max_yd(s) - min_yd(s) >= 4.0
        };
        let assert_same_as_native = |base: Vec<Stroke>, msg: &str| {
            let c_out = run(base.clone());
            let mut n_in = base;
            for s in &mut n_in {
                s.kind = Kind::Native;
            }
            let n_out = run(n_in);
            let c_pts: Vec<&[Point]> = c_out.iter().map(|s| s.pts.as_slice()).collect();
            let n_pts: Vec<&[Point]> = n_out.iter().map(|s| s.pts.as_slice()).collect();
            assert_eq!(c_pts, n_pts, "{msg}");
        };

        // 1. `贝` B1 (`lv -> hz -> pie -> dot`) scrambled + `Kind::Native` bypass.
        let bei_b1 = vec![
            mk(vec![pt(0.48, 0.24), pt(0.28, 0.58), pt(0.04, 0.96)]), // pie
            mk(vec![pt(0.18, 0.04), pt(0.82, 0.04), pt(0.82, 0.64)]), // hz (higher than lv)
            mk(vec![pt(0.62, 0.78), pt(0.96, 0.98)]),                 // dot
            mk(vec![pt(0.14, 0.12), pt(0.14, 0.66)]),                 // lv
        ];
        let b1 = run(bei_b1.clone());
        assert_eq!(b1.len(), 4);
        assert!(is_lv(&b1[0], 1.4), "B1 lv first");
        assert!(is_hz(&b1[1], 1.0), "B1 hz second");
        assert!(is_pie(&b1[2]), "B1 pie third");
        assert!(is_dot(&b1[3]), "B1 dot fourth");

        let mut native_b1 = bei_b1;
        for s in &mut native_b1 {
            s.kind = Kind::Native;
        }
        let native_out = run(native_b1);
        assert_eq!(native_out.len(), 4);
        let c_pts: Vec<&[Point]> = b1.iter().map(|s| s.pts.as_slice()).collect();
        let n_pts: Vec<&[Point]> = native_out.iter().map(|s| s.pts.as_slice()).collect();
        assert!(
            is_hz(&native_out[0], 1.0),
            "Kind::Native must bypass Rule 0a-14 (emit_cell_flat picks higher hz first)"
        );
        assert_ne!(
            c_pts, n_pts,
            "Centerline B1 differs from Kind::Native order"
        );

        // 2. `贝` B2 (`lv -> ktb -> rv -> pie -> dot`) + adjacent micro-stub.
        let b2 = run(vec![
            mk(vec![pt(0.62, 0.78), pt(0.96, 0.98)]), // dot
            mk(vec![pt(0.88, 0.16), pt(0.94, 0.20)]), // adjacent stub near rv
            mk(vec![pt(0.48, 0.24), pt(0.04, 0.96)]), // pie
            mk(vec![pt(0.82, 0.12), pt(0.82, 0.64)]), // rv
            mk(vec![pt(0.24, 0.06), pt(0.76, 0.06)]), // ktb
            mk(vec![pt(0.14, 0.08), pt(0.14, 0.66)]), // lv
        ]);
        assert_eq!(b2.len(), 6);
        let b2_core: Vec<&Stroke> = b2
            .iter()
            .filter(|s| max_x(s) - min_x(s) > 0.8 || max_yd(s) - min_yd(s) > 0.8)
            .collect();
        assert_eq!(b2_core.len(), 5);
        assert!(is_lv(b2_core[0], 1.2), "B2 lv first");
        assert!(is_ktb(b2_core[1], 1.0), "B2 ktb second");
        assert!(is_rv(b2_core[2]), "B2 rv third");
        assert!(is_pie(b2_core[3]), "B2 pie fourth");
        assert!(is_dot(b2_core[4]), "B2 dot fifth");

        // 3. `见` J1 (`lv -> hz -> pie -> swg`) & J2 (`lv -> ktb -> rv -> pie -> swg`).
        let j1 = run(vec![
            mk(vec![
                pt(0.58, 0.46),
                pt(0.58, 0.96),
                pt(0.98, 0.96),
                pt(0.98, 0.78),
            ]), // swg
            mk(vec![pt(0.46, 0.24), pt(0.04, 0.96)]), // pie
            mk(vec![pt(0.24, 0.06), pt(0.78, 0.06), pt(0.78, 0.60)]), // hz
            mk(vec![pt(0.14, 0.08), pt(0.14, 0.62)]), // lv
        ]);
        assert_eq!(j1.len(), 4);
        assert!(is_lv(&j1[0], 1.2), "J1 lv first");
        assert!(is_hz(&j1[1], 1.0), "J1 hz second");
        assert!(is_pie(&j1[2]), "J1 pie third");
        assert!(is_swg(&j1[3]), "J1 swg fourth");

        let j2 = run(vec![
            mk(vec![pt(0.46, 0.24), pt(0.04, 0.96)]), // pie
            mk(vec![
                pt(0.58, 0.46),
                pt(0.58, 0.96),
                pt(0.98, 0.96),
                pt(0.98, 0.78),
            ]), // swg
            mk(vec![pt(0.78, 0.12), pt(0.78, 0.60)]), // rv
            mk(vec![pt(0.14, 0.08), pt(0.14, 0.62)]), // lv
            mk(vec![pt(0.24, 0.06), pt(0.72, 0.06)]), // ktb
        ]);
        assert_eq!(j2.len(), 5);
        assert!(is_lv(&j2[0], 1.2), "J2 lv first");
        assert!(is_ktb(&j2[1], 1.0), "J2 ktb second");
        assert!(is_rv(&j2[2]), "J2 rv third");
        assert!(is_pie(&j2[3]), "J2 pie fourth");
        assert!(is_swg(&j2[4]), "J2 swg fifth");

        // 4. `页` Y1 (`tb -> sp -> lv -> hz -> pie -> dot`) & Y2 (`tb -> sp -> lv -> ktb -> rv -> pie -> dot`).
        let is_tb = |s: &Stroke| min_yd(s) <= 0.6 && max_yd(s) <= 0.8 && max_x(s) - min_x(s) >= 6.0;
        let is_sp = |s: &Stroke| {
            min_yd(s) >= 0.4 && max_yd(s) <= 2.6 && min_x(s) >= 12.8 && max_x(s) <= 14.8
        };
        let y1 = run(vec![
            mk(vec![pt(0.62, 0.80), pt(0.96, 0.98)]), // dot
            mk(vec![pt(0.48, 0.38), pt(0.04, 0.96)]), // pie
            mk(vec![pt(0.50, 0.07), pt(0.44, 0.22)]), // sp
            mk(vec![pt(0.24, 0.26), pt(0.82, 0.26), pt(0.82, 0.70)]), // hz
            mk(vec![pt(0.14, 0.28), pt(0.14, 0.72)]), // lv
            mk(vec![pt(0.04, 0.02), pt(0.98, 0.02)]), // tb
        ]);
        assert_eq!(y1.len(), 6);
        assert!(is_tb(&y1[0]), "Y1 tb first");
        assert!(is_sp(&y1[1]), "Y1 sp second");
        assert!(is_lv(&y1[2], 3.2), "Y1 lv third");
        assert!(is_hz(&y1[3], 3.0), "Y1 hz fourth");
        assert!(is_pie(&y1[4]), "Y1 pie fifth");
        assert!(is_dot(&y1[5]), "Y1 dot sixth");

        let y2 = run(vec![
            mk(vec![pt(0.82, 0.31), pt(0.82, 0.70)]), // rv
            mk(vec![pt(0.62, 0.80), pt(0.96, 0.98)]), // dot
            mk(vec![pt(0.04, 0.02), pt(0.98, 0.02)]), // tb
            mk(vec![pt(0.24, 0.26), pt(0.76, 0.26)]), // ktb
            mk(vec![pt(0.48, 0.38), pt(0.04, 0.96)]), // pie
            mk(vec![pt(0.14, 0.28), pt(0.14, 0.72)]), // lv
            mk(vec![pt(0.50, 0.07), pt(0.44, 0.22)]), // sp
        ]);
        assert_eq!(y2.len(), 7);
        assert!(is_tb(&y2[0]), "Y2 tb first");
        assert!(is_sp(&y2[1]), "Y2 sp second");
        assert!(is_lv(&y2[2], 3.2), "Y2 lv third");
        assert!(is_ktb(&y2[3], 3.0), "Y2 ktb fourth");
        assert!(is_rv(&y2[4]), "Y2 rv fifth");
        assert!(is_pie(&y2[5]), "Y2 pie sixth");
        assert!(is_dot(&y2[6]), "Y2 dot seventh");

        // 5. Negative guards: `兄`-like (bottom-closed `口`), `目`/`同`-like, `内`/`央`-like, and distant stub.
        assert_same_as_native(
            vec![
                mk(vec![pt(0.14, 0.08), pt(0.14, 0.44)]),
                mk(vec![pt(0.24, 0.06), pt(0.80, 0.06), pt(0.80, 0.42)]),
                mk(vec![pt(0.24, 0.44), pt(0.74, 0.44)]), // closes `口`
                mk(vec![pt(0.40, 0.50), pt(0.04, 0.96)]),
                mk(vec![
                    pt(0.60, 0.50),
                    pt(0.60, 0.96),
                    pt(0.98, 0.96),
                    pt(0.98, 0.78),
                ]),
            ],
            "兄-like glyph must bypass Rule 0a-14",
        );
        assert_same_as_native(
            vec![
                mk(vec![pt(0.14, 0.06), pt(0.14, 0.96)]),
                mk(vec![pt(0.24, 0.06), pt(0.86, 0.06), pt(0.86, 0.96)]),
                mk(vec![pt(0.24, 0.36), pt(0.76, 0.36)]),
                mk(vec![pt(0.24, 0.66), pt(0.76, 0.66)]),
            ],
            "目/同-like glyph must bypass Rule 0a-14",
        );
        assert_same_as_native(
            vec![
                mk(vec![pt(0.14, 0.24), pt(0.14, 0.96)]),
                mk(vec![pt(0.24, 0.24), pt(0.86, 0.24), pt(0.86, 0.96)]),
                mk(vec![pt(0.50, 0.04), pt(0.26, 0.80)]),
                mk(vec![pt(0.54, 0.48), pt(0.76, 0.80)]),
            ],
            "内/央-like glyph must bypass Rule 0a-14",
        );
        let far_out = run(vec![
            mk(vec![pt(0.46, 0.24), pt(0.26, 0.58), pt(0.04, 0.96)]), // pie
            mk(vec![pt(0.18, 0.04), pt(0.76, 0.04), pt(0.76, 0.64)]), // hz (higher than lv)
            mk(vec![pt(0.62, 0.78), pt(0.98, 0.98)]),                 // dot
            mk(vec![pt(0.14, 0.12), pt(0.14, 0.66)]),                 // lv
            mk(vec![pt(0.92, 0.14), pt(0.98, 0.18)]),                 // distant upper-right stub
        ]);
        let far_core: Vec<&Stroke> = far_out
            .iter()
            .filter(|s| max_x(s) - min_x(s) > 0.8 || max_yd(s) - min_yd(s) > 0.8)
            .collect();
        assert_eq!(far_core.len(), 4);
        let fired_0a14 = is_lv(far_core[0], 1.4)
            && is_hz(far_core[1], 1.0)
            && is_pie(far_core[2])
            && is_dot(far_core[3]);
        assert!(
            !fired_0a14,
            "distant stub must fail proximity guard and bypass Rule 0a-14"
        );
    }

    #[test]
    fn rule_0a15_che_and_cart_radical_order_and_guards() {
        let cancel = Cancellation::default();
        let mk = |pts: Vec<Point>| Stroke {
            pts,
            closed: false,
            kind: Kind::Centerline,
            pressure: Vec::new(),
            color: [0, 0, 0],
            is_dot_dab: false,
            widths: None,
        };
        let run = |strokes: Vec<Stroke>| {
            let mut p = Project {
                width_mm: 60.0,
                height_mm: 60.0,
                strokes,
                blocks: Vec::new(),
                page_meta: None,
            };
            p.arrange(&cancel).unwrap();
            p.strokes
        };
        let pt_full = |x: f64, yd: f64| [10.0 + x * 8.0, 50.0 - yd * 10.0];
        let pt_rad = |x: f64, yd: f64| [10.0 + x * 4.5, 50.0 - yd * 10.0];
        let min_yd = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| 50.0 - p[1])
                .fold(f64::INFINITY, f64::min)
        };
        let max_yd = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| 50.0 - p[1])
                .fold(f64::NEG_INFINITY, f64::max)
        };
        let min_x = |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min);
        let max_x = |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max);
        let assert_same_as_native = |base: Vec<Stroke>, msg: &str| {
            let c_out = run(base.clone());
            let mut n_in = base;
            for s in &mut n_in {
                s.kind = Kind::Native;
            }
            let n_out = run(n_in);
            let c_pts: Vec<&[Point]> = c_out.iter().map(|s| s.pts.as_slice()).collect();
            let n_pts: Vec<&[Point]> = n_out.iter().map(|s| s.pts.as_slice()).collect();
            assert_eq!(c_pts, n_pts, "{msg}");
        };

        // 1. Standalone `车` (`che_full`) with severed `pz_top` + `Kind::Native` bypass.
        let che_full = vec![
            mk(vec![pt_full(0.42, 0.00), pt_full(0.40, 0.14)]), // pz_top
            mk(vec![pt_full(0.08, 0.19), pt_full(0.86, 0.17)]), // ub
            mk(vec![pt_full(0.36, 0.24), pt_full(0.20, 0.50)]), // pz_pie
            mk(vec![pt_full(0.26, 0.48), pt_full(0.84, 0.48)]), // pz_bar
            mk(vec![pt_full(0.50, 0.30), pt_full(0.50, 1.00)]), // stem
            mk(vec![pt_full(0.00, 0.72), pt_full(1.00, 0.70)]), // cross
        ];
        let c1 = run(che_full.clone());
        assert_eq!(c1.len(), 6);
        assert_eq!(c1[0].pts, che_full[1].pts, "che_full ub first");
        assert_eq!(c1[1].pts, che_full[0].pts, "che_full pz_top second");
        assert_eq!(c1[2].pts, che_full[2].pts, "che_full pz_pie third");
        assert_eq!(c1[3].pts, che_full[3].pts, "che_full pz_bar fourth");
        assert_eq!(c1[4].pts, che_full[5].pts, "che_full cross fifth");
        assert_eq!(c1[5].pts, che_full[4].pts, "che_full stem sixth");

        let mut n_in = che_full;
        for s in &mut n_in {
            s.kind = Kind::Native;
        }
        let n_out = run(n_in);
        assert!(min_yd(&n_out[0]) <= 0.2, "Kind::Native keeps pz_top first");
        let c_pts: Vec<&[Point]> = c1.iter().map(|s| s.pts.as_slice()).collect();
        let n_pts: Vec<&[Point]> = n_out.iter().map(|s| s.pts.as_slice()).collect();
        assert_ne!(
            c_pts, n_pts,
            "Centerline che_full differs from Kind::Native"
        );

        // 2. Split-`上横` `车` + adjacent micro-stub near `pz1.end` (exact stub slot check).
        let ub_l = mk(vec![pt_full(0.06, 0.18), pt_full(0.38, 0.18)]);
        let ub_r = mk(vec![pt_full(0.46, 0.16), pt_full(0.86, 0.16)]);
        let pz1 = mk(vec![
            pt_full(0.36, 0.00),
            pt_full(0.20, 0.48),
            pt_full(0.82, 0.48),
        ]);
        let stub = mk(vec![pt_full(0.88, 0.47), pt_full(0.94, 0.50)]);
        let cross = mk(vec![pt_full(0.00, 0.72), pt_full(1.00, 0.70)]);
        let stem = mk(vec![pt_full(0.50, 0.30), pt_full(0.50, 1.00)]);
        let c2 = run(vec![
            pz1.clone(),
            stub.clone(),
            stem.clone(),
            ub_r.clone(),
            cross.clone(),
            ub_l.clone(),
        ]);
        assert_eq!(c2.len(), 6);
        assert_eq!(c2[0].pts, ub_l.pts, "split ub_l first");
        assert_eq!(c2[1].pts, ub_r.pts, "split ub_r second");
        assert_eq!(c2[2].pts, pz1.pts, "pz1 third");
        assert_eq!(c2[3].pts, stub.pts, "adjacent stub right after pz1");
        assert_eq!(c2[4].pts, cross.pts, "cross fifth");
        assert_eq!(c2[5].pts, stem.pts, "stem sixth");

        // 3. Left-radical `车字旁` (`che_radical`) with reversed R->L `提` and split `竖`.
        let r_ub = mk(vec![pt_rad(0.06, 0.18), pt_rad(0.96, 0.16)]);
        let r_pz1 = mk(vec![
            pt_rad(0.42, 0.00),
            pt_rad(0.20, 0.50),
            pt_rad(0.88, 0.50),
        ]);
        let r_stu = mk(vec![pt_rad(0.54, 0.32), pt_rad(0.54, 0.68)]);
        let r_stl = mk(vec![pt_rad(0.54, 0.76), pt_rad(0.54, 1.00)]);
        let r_ti = mk(vec![pt_rad(0.98, 0.64), pt_rad(0.00, 0.79)]);
        let c3 = run(vec![
            r_pz1.clone(),
            r_ub.clone(),
            r_stu.clone(),
            r_ti.clone(),
            r_stl.clone(),
        ]);
        assert_eq!(c3.len(), 5);
        assert_eq!(c3[0].pts, r_ub.pts, "rad ub first");
        assert_eq!(c3[1].pts, r_pz1.pts, "rad pz1 second");
        assert_eq!(c3[2].pts, r_stu.pts, "rad st_u third");
        assert_eq!(c3[3].pts, r_stl.pts, "rad st_l fourth");
        assert_eq!(c3[4].pts, r_ti.pts, "rad reversed ti fifth");

        // 4. Left-radical `车字旁` with 2-piece split `提`.
        let s_ub = mk(vec![pt_rad(0.06, 0.18), pt_rad(0.96, 0.16)]);
        let s_pie = mk(vec![pt_rad(0.48, 0.00), pt_rad(0.18, 0.50)]);
        let s_bar = mk(vec![pt_rad(0.30, 0.49), pt_rad(0.88, 0.49)]);
        let s_stem = mk(vec![pt_rad(0.54, 0.30), pt_rad(0.54, 1.00)]);
        let s_til = mk(vec![pt_rad(0.00, 0.80), pt_rad(0.48, 0.74)]);
        let s_tir = mk(vec![pt_rad(0.62, 0.70), pt_rad(1.00, 0.65)]);
        let c4 = run(vec![
            s_pie.clone(),
            s_bar.clone(),
            s_ub.clone(),
            s_tir.clone(),
            s_til.clone(),
            s_stem.clone(),
        ]);
        assert_eq!(c4.len(), 6);
        assert_eq!(c4[0].pts, s_ub.pts, "2-ti ub first");
        assert_eq!(c4[1].pts, s_pie.pts, "2-ti pz_pie second");
        assert_eq!(c4[2].pts, s_bar.pts, "2-ti pz_bar third");
        assert_eq!(c4[3].pts, s_stem.pts, "2-ti stem fourth");
        assert_eq!(c4[4].pts, s_til.pts, "2-ti ti_l fifth");
        assert_eq!(c4[5].pts, s_tir.pts, "2-ti ti_r sixth");

        // 5. Negative guards: `东`-like, `丰`/`王`-like, and distant upper-right stub.
        assert_same_as_native(
            vec![
                mk(vec![pt_full(0.10, 0.18), pt_full(0.86, 0.16)]),
                mk(vec![
                    pt_full(0.46, 0.00),
                    pt_full(0.18, 0.50),
                    pt_full(0.82, 0.48),
                ]),
                mk(vec![
                    pt_full(0.52, 0.28),
                    pt_full(0.52, 0.96),
                    pt_full(0.40, 0.88),
                ]),
                mk(vec![pt_full(0.28, 0.68), pt_full(0.08, 0.90)]),
                mk(vec![pt_full(0.72, 0.68), pt_full(0.94, 0.90)]),
            ],
            "东-like glyph must bypass Rule 0a-15",
        );
        assert_same_as_native(
            vec![
                mk(vec![pt_full(0.14, 0.16), pt_full(0.86, 0.14)]),
                mk(vec![pt_full(0.18, 0.44), pt_full(0.82, 0.42)]),
                mk(vec![pt_full(0.04, 0.74), pt_full(0.96, 0.72)]),
                mk(vec![pt_full(0.50, 0.02), pt_full(0.50, 1.00)]),
            ],
            "丰/王-like glyph must bypass Rule 0a-15",
        );
        let far_out = run(vec![
            mk(vec![
                pt_full(0.36, 0.00),
                pt_full(0.20, 0.48),
                pt_full(0.82, 0.48),
            ]), // pz1 (higher than ub)
            mk(vec![pt_full(0.06, 0.18), pt_full(0.86, 0.16)]), // ub
            mk(vec![pt_full(0.00, 0.72), pt_full(1.00, 0.70)]), // cross
            mk(vec![pt_full(0.50, 0.30), pt_full(0.50, 1.00)]), // stem
            mk(vec![pt_full(0.94, 0.00), pt_full(1.00, 0.03)]), // distant upper-right stub
        ]);
        let far_core: Vec<&Stroke> = far_out
            .iter()
            .filter(|s| max_x(s) - min_x(s) > 0.8 || max_yd(s) - min_yd(s) > 0.8)
            .collect();
        assert_eq!(far_core.len(), 4);
        let fired_0a15 = min_yd(far_core[0]) >= 1.2
            && max_yd(far_core[0]) <= 2.4
            && min_yd(far_core[1]) <= 0.2
            && min_yd(far_core[2]) >= 6.4
            && max_yd(far_core[3]) >= 9.6;
        assert!(
            !fired_0a15,
            "distant stub must fail proximity guard and bypass Rule 0a-15"
        );
    }

    #[test]
    fn rule_0a16_shi_and_yi_radicals_order_and_guards() {
        let cancel = Cancellation::default();
        let mk_kind = |pts: Vec<Point>, kind: Kind| Stroke {
            pts,
            closed: false,
            kind,
            pressure: Vec::new(),
            color: [0, 0, 0],
            is_dot_dab: false,
            widths: None,
        };
        let mk = |pts: Vec<Point>| mk_kind(pts, Kind::Centerline);
        let run = |strokes: Vec<Stroke>| {
            let mut p = Project {
                width_mm: 60.0,
                height_mm: 60.0,
                strokes,
                blocks: Vec::new(),
                page_meta: None,
            };
            p.arrange(&cancel).unwrap();
            p.strokes
        };
        let pt_tall = |nx: f64, ny: f64| [10.0 + nx * 4.0, 50.0 - ny * 10.0];
        let pt_sq = |nx: f64, ny: f64| [10.0 + nx * 10.0, 50.0 - ny * 10.0];
        let pts_of =
            |ss: &[Stroke]| -> Vec<Vec<Point>> { ss.iter().map(|s| s.pts.clone()).collect() };
        let min_yd = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| 50.0 - p[1])
                .fold(f64::INFINITY, f64::min)
        };
        let max_yd = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| 50.0 - p[1])
                .fold(f64::NEG_INFINITY, f64::max)
        };
        let min_x = |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - 10.0;
        let max_x =
            |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) - 10.0;

        let assert_same_as_native = |ss: Vec<Stroke>, msg: &str| {
            let native: Vec<Stroke> = ss
                .iter()
                .map(|s| mk_kind(s.pts.clone(), Kind::Native))
                .collect();
            assert_eq!(pts_of(&run(ss)), pts_of(&run(native)), "{msg}");
        };

        // 1. `礻` A1a scrambled + strict `Kind::Native` bypass check.
        // Place `right_dot` slightly higher than `low_stem.top` so non-rule flat ordering diverges.
        let a1a = vec![
            mk(vec![pt_tall(0.64, 0.52), pt_tall(0.96, 0.64)]), // right_dot (top=5.2)
            mk(vec![pt_tall(0.58, 0.56), pt_tall(0.60, 1.00)]), // low_stem (top=5.6)
            mk(vec![
                pt_tall(0.14, 0.24),
                pt_tall(0.82, 0.26),
                pt_tall(0.42, 0.50),
                pt_tall(0.04, 0.74),
            ]), // intact 横撇
            mk(vec![pt_tall(0.32, 0.00), pt_tall(0.58, 0.13)]), // top_dot
        ];
        let a1a_native: Vec<Stroke> = a1a
            .iter()
            .map(|s| mk_kind(s.pts.clone(), Kind::Native))
            .collect();
        let a1a_out = run(a1a);
        let a1a_nat = run(a1a_native);
        assert_eq!(a1a_out.len(), 4);
        assert!(max_yd(&a1a_out[0]) <= 1.5, "A1a[0] must be top_dot");
        assert!(
            max_x(&a1a_out[1]) >= 3.2 && min_x(&a1a_out[1]) <= 0.2,
            "A1a[1] must be 横撇"
        );
        assert!(
            max_yd(&a1a_out[2]) >= 9.8 && min_yd(&a1a_out[2]) >= 4.2,
            "A1a[2] must be low_stem"
        );
        assert!(
            min_x(&a1a_out[3]) >= 2.4 && max_x(&a1a_out[3]) >= 3.7,
            "A1a[3] must be right_dot"
        );
        assert_ne!(
            pts_of(&a1a_out),
            pts_of(&a1a_nat),
            "Kind::Native must bypass Rule 0a-16"
        );

        // 2. `衤` A2 scrambled + proximate micro-stub exact slot check (immediately after right_dot).
        // Separate `full_pie` start from `top_bar` end by > 0.205mm so `groups()` keeps them distinct.
        let a2_out = run(vec![
            mk(vec![pt_tall(0.66, 0.54), pt_tall(0.98, 0.66)]), // right_dot
            mk(vec![pt_tall(0.92, 0.40), pt_tall(0.74, 0.56)]), // short_pie
            mk(vec![pt_tall(0.58, 0.42), pt_tall(0.60, 1.00)]), // low_stem
            mk(vec![
                pt_tall(0.80, 0.28),
                pt_tall(0.42, 0.50),
                pt_tall(0.00, 0.74),
            ]), // full_pie
            mk(vec![pt_tall(0.86, 0.69), pt_tall(0.94, 0.71)]), // stub closest to right_dot
            mk(vec![pt_tall(0.10, 0.24), pt_tall(0.82, 0.24)]), // top_bar
            mk(vec![pt_tall(0.36, 0.00), pt_tall(0.60, 0.12)]), // top_dot
        ]);
        assert_eq!(a2_out.len(), 7);
        assert!(max_yd(&a2_out[0]) <= 1.4, "A2[0] top_dot");
        assert!(
            max_yd(&a2_out[1]) - min_yd(&a2_out[1]) <= 0.3 && max_x(&a2_out[1]) >= 3.2,
            "A2[1] top_bar"
        );
        assert!(
            min_x(&a2_out[2]) <= 0.1 && max_x(&a2_out[2]) >= 3.1 && max_yd(&a2_out[2]) >= 7.2,
            "A2[2] full_pie"
        );
        assert!(max_yd(&a2_out[3]) >= 9.8, "A2[3] low_stem");
        assert!(
            min_yd(&a2_out[4]) <= 4.1 && max_yd(&a2_out[4]) <= 5.8,
            "A2[4] short_pie"
        );
        assert!(
            min_yd(&a2_out[5]) >= 5.2 && max_x(&a2_out[5]) >= 3.8,
            "A2[5] right_dot"
        );
        assert!(
            max_x(&a2_out[6]) - min_x(&a2_out[6]) <= 0.4 && min_yd(&a2_out[6]) >= 6.7,
            "A2[6] stub after right_dot"
        );

        // 3. `衤` A3 with L->R reversed `low_pie`.
        let a3_out = run(vec![
            mk(vec![pt_tall(0.64, 0.55), pt_tall(1.00, 0.65)]), // right_dot
            mk(vec![pt_tall(0.00, 0.72), pt_tall(0.58, 0.54)]), // low_pie (L->R)
            mk(vec![pt_tall(0.92, 0.40), pt_tall(0.72, 0.55)]), // short_pie
            mk(vec![pt_tall(0.80, 0.28), pt_tall(0.60, 1.00)]), // pie_stem
            mk(vec![pt_tall(0.10, 0.24), pt_tall(0.82, 0.24)]), // top_bar
            mk(vec![pt_tall(0.36, 0.00), pt_tall(0.60, 0.12)]), // top_dot
        ]);
        assert_eq!(a3_out.len(), 6);
        assert!(max_yd(&a3_out[0]) <= 1.4, "A3[0] top_dot");
        assert!(
            max_yd(&a3_out[1]) - min_yd(&a3_out[1]) <= 0.3,
            "A3[1] top_bar"
        );
        assert!(max_yd(&a3_out[2]) >= 9.8, "A3[2] pie_stem");
        assert!(
            min_x(&a3_out[3]) <= 0.1 && max_yd(&a3_out[3]) <= 7.4,
            "A3[3] low_pie"
        );
        assert!(
            min_yd(&a3_out[4]) <= 4.1 && max_yd(&a3_out[4]) <= 5.6,
            "A3[4] short_pie"
        );
        assert!(
            min_yd(&a3_out[5]) >= 5.4 && max_x(&a3_out[5]) >= 3.9,
            "A3[5] right_dot"
        );

        // 4. `礻` A1b with inverted-V `fused_low_wings` (`^`).
        let a1b_out = run(vec![
            mk(vec![
                pt_tall(0.00, 0.75),
                pt_tall(0.56, 0.56),
                pt_tall(1.00, 0.72),
            ]), // fused_low_wings
            mk(vec![
                pt_tall(0.12, 0.24),
                pt_tall(0.80, 0.26),
                pt_tall(0.56, 1.00),
            ]), // fused 横+竖
            mk(vec![pt_tall(0.34, 0.00), pt_tall(0.58, 0.12)]), // top_dot
        ]);
        assert_eq!(a1b_out.len(), 3);
        assert!(max_yd(&a1b_out[0]) <= 1.4, "A1b[0] top_dot");
        assert!(max_yd(&a1b_out[1]) >= 9.8, "A1b[1] hzs");
        assert!(
            min_x(&a1b_out[2]) <= 0.1 && max_x(&a1b_out[2]) >= 3.9,
            "A1b[2] fused_low_wings"
        );

        // 5. `礻` B1 (`dot_pie` fused via upper-right elbow).
        let b1_out = run(vec![
            mk(vec![pt_tall(0.64, 0.56), pt_tall(1.00, 0.66)]), // right_dot
            mk(vec![pt_tall(0.58, 0.44), pt_tall(0.60, 1.00)]), // low_stem
            mk(vec![pt_tall(0.10, 0.24), pt_tall(0.80, 0.25)]), // top_bar
            mk(vec![
                pt_tall(0.48, 0.00),
                pt_tall(0.82, 0.26),
                pt_tall(0.40, 0.50),
                pt_tall(0.00, 0.74),
            ]), // dot_pie
        ]);
        assert_eq!(b1_out.len(), 4);
        assert!(
            min_yd(&b1_out[0]) <= 0.1 && min_x(&b1_out[0]) <= 0.1,
            "B1[0] dot_pie"
        );
        assert!(
            max_yd(&b1_out[1]) - min_yd(&b1_out[1]) <= 0.3,
            "B1[1] top_bar"
        );
        assert!(max_yd(&b1_out[2]) >= 9.8, "B1[2] low_stem");
        assert!(
            min_x(&b1_out[3]) >= 2.4 && max_x(&b1_out[3]) >= 3.9,
            "B1[3] right_dot"
        );

        // 6. `衤` B2 (`dot_stem` fused via upper-right elbow).
        let b2_out = run(vec![
            mk(vec![pt_tall(0.64, 0.55), pt_tall(1.00, 0.66)]), // right_dot
            mk(vec![pt_tall(0.62, 0.34), pt_tall(0.00, 0.74)]), // low_pie
            mk(vec![pt_tall(0.92, 0.40), pt_tall(0.72, 0.56)]), // short_pie
            mk(vec![pt_tall(0.08, 0.24), pt_tall(0.76, 0.25)]), // top_bar
            mk(vec![
                pt_tall(0.46, 0.00),
                pt_tall(0.80, 0.26),
                pt_tall(0.58, 1.00),
            ]), // dot_stem
        ]);
        assert_eq!(b2_out.len(), 5);
        assert!(
            min_yd(&b2_out[0]) <= 0.1 && max_yd(&b2_out[0]) >= 9.8,
            "B2[0] dot_stem"
        );
        assert!(
            max_yd(&b2_out[1]) - min_yd(&b2_out[1]) <= 0.3,
            "B2[1] top_bar"
        );
        assert!(
            min_x(&b2_out[2]) <= 0.1 && max_yd(&b2_out[2]) <= 7.5,
            "B2[2] low_pie"
        );
        assert!(
            min_yd(&b2_out[3]) <= 4.1 && max_yd(&b2_out[3]) <= 5.7,
            "B2[3] short_pie"
        );
        assert!(
            min_yd(&b2_out[4]) >= 5.4 && max_x(&b2_out[4]) >= 3.9,
            "B2[4] right_dot"
        );

        // 7. Negatives: `木字旁`, `禾字旁`, wide square `礻`, distant micro-stub.
        assert_same_as_native(
            vec![
                mk(vec![pt_tall(0.06, 0.24), pt_tall(0.82, 0.24)]),
                mk(vec![pt_tall(0.58, 0.00), pt_tall(0.58, 1.00)]), // straight stem (no elbow)
                mk(vec![pt_tall(0.56, 0.32), pt_tall(0.00, 0.74)]),
                mk(vec![pt_tall(0.62, 0.54), pt_tall(0.96, 0.66)]),
            ],
            "木字旁 straight stem must bypass Rule 0a-16",
        );
        assert_same_as_native(
            vec![
                mk(vec![pt_tall(0.76, 0.00), pt_tall(0.24, 0.12)]), // R->L top flat pie
                mk(vec![pt_tall(0.06, 0.26), pt_tall(0.84, 0.26)]),
                mk(vec![pt_tall(0.56, 0.12), pt_tall(0.56, 1.00)]),
                mk(vec![pt_tall(0.54, 0.34), pt_tall(0.00, 0.74)]),
                mk(vec![pt_tall(0.62, 0.54), pt_tall(0.96, 0.66)]),
            ],
            "禾字旁 R->L top flat pie must bypass Rule 0a-16",
        );
        assert_same_as_native(
            vec![
                mk(vec![pt_sq(0.64, 0.56), pt_sq(0.96, 0.66)]),
                mk(vec![pt_sq(0.58, 0.44), pt_sq(0.60, 1.00)]),
                mk(vec![
                    pt_sq(0.14, 0.24),
                    pt_sq(0.82, 0.26),
                    pt_sq(0.04, 0.74),
                ]),
                mk(vec![pt_sq(0.32, 0.00), pt_sq(0.58, 0.13)]),
            ],
            "square glyph (ch < 1.68 * cw) must bypass Rule 0a-16",
        );
        let far_out = run(vec![
            mk(vec![pt_tall(0.54, 0.52), pt_tall(0.80, 0.64)]), // right_dot (top=5.2)
            mk(vec![pt_tall(0.48, 0.56), pt_tall(0.50, 1.00)]), // low_stem (top=5.6)
            mk(vec![
                pt_tall(0.12, 0.24),
                pt_tall(0.72, 0.26),
                pt_tall(0.04, 0.74),
            ]), // 横撇
            mk(vec![pt_tall(0.28, 0.00), pt_tall(0.50, 0.13)]), // top_dot
            mk(vec![pt_tall(0.95, 0.00), pt_tall(1.00, 0.03)]), // distant stub (>0.10*cw away)
        ]);
        let far_core: Vec<&Stroke> = far_out
            .iter()
            .filter(|s| max_x(s) - min_x(s) > 0.35 || max_yd(s) - min_yd(s) > 0.5)
            .collect();
        assert_eq!(far_core.len(), 4);
        let fired_0a16 = max_yd(far_core[0]) <= 1.5
            && max_x(far_core[1]) >= 2.8
            && min_x(far_core[1]) <= 0.2
            && max_yd(far_core[2]) >= 9.8
            && min_x(far_core[3]) >= 2.1;
        assert!(
            !fired_0a16,
            "distant stub must fail proximity guard and bypass Rule 0a-16"
        );
    }

    #[test]
    fn rule_0a17_jin_metal_radical_order_and_guards() {
        let cancel = Cancellation::default();
        let mk_kind = |pts: Vec<Point>, kind: Kind| Stroke {
            pts,
            closed: false,
            kind,
            pressure: Vec::new(),
            color: [0, 0, 0],
            is_dot_dab: false,
            widths: None,
        };
        let mk = |pts: Vec<Point>| mk_kind(pts, Kind::Centerline);
        let run = |strokes: Vec<Stroke>| {
            let mut p = Project {
                width_mm: 60.0,
                height_mm: 60.0,
                strokes,
                blocks: Vec::new(),
                page_meta: None,
            };
            p.arrange(&cancel).unwrap();
            p.strokes
        };
        // Cell width = 4.0mm, height = 8.0mm (ar = 2.0 >= 1.35).
        let pt_tall = |nx: f64, ny: f64| [10.0 + nx * 4.0, 50.0 - ny * 8.0];
        let pt_sq = |nx: f64, ny: f64| [10.0 + nx * 8.0, 50.0 - ny * 8.0];
        let pts_of =
            |ss: &[Stroke]| -> Vec<Vec<Point>> { ss.iter().map(|s| s.pts.clone()).collect() };
        let min_yd = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| 50.0 - p[1])
                .fold(f64::INFINITY, f64::min)
        };
        let max_yd = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| 50.0 - p[1])
                .fold(f64::NEG_INFINITY, f64::max)
        };
        let min_x = |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - 10.0;
        let max_x =
            |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) - 10.0;

        let assert_same_as_native = |ss: Vec<Stroke>, msg: &str| {
            let native: Vec<Stroke> = ss
                .iter()
                .map(|s| mk_kind(s.pts.clone(), Kind::Native))
                .collect();
            assert_eq!(pts_of(&run(ss)), pts_of(&run(native)), "{msg}");
        };

        // 1. Scrambled 6-stroke `钅` (all endpoints > 0.205mm apart) + `Kind::Native` bypass check.
        // Put `top_bar` & `mid_bar` swapped and `ti` before `stem`.
        let jin6 = vec![
            mk(vec![pt_tall(0.24, 0.42), pt_tall(0.86, 0.43)]), // mid_bar (index 0)
            mk(vec![pt_tall(0.28, 0.18), pt_tall(0.84, 0.19)]), // top_bar (index 1)
            mk(vec![pt_tall(0.46, 0.99), pt_tall(0.98, 0.85)]), // ti L->R (index 2)
            mk(vec![pt_tall(0.52, 0.40), pt_tall(0.54, 0.94)]), // stem (index 3)
            mk(vec![pt_tall(0.08, 0.65), pt_tall(0.82, 0.64)]), // low_bar (index 4)
            mk(vec![pt_tall(0.40, 0.00), pt_tall(0.00, 0.44)]), // pie (index 5)
        ];
        let jin6_nat_in: Vec<Stroke> = jin6
            .iter()
            .map(|s| mk_kind(s.pts.clone(), Kind::Native))
            .collect();
        let out = run(jin6);
        let nat = run(jin6_nat_in);
        assert_eq!(out.len(), 6);
        assert!(min_yd(&out[0]) <= 0.1 && min_x(&out[0]) <= 0.1, "[0] pie");
        assert!(
            (1.3..=1.7).contains(&min_yd(&out[1])) && min_x(&out[1]) >= 1.0,
            "[1] top_bar"
        );
        assert!((3.2..=3.6).contains(&min_yd(&out[2])), "[2] mid_bar");
        assert!((5.0..=5.4).contains(&min_yd(&out[3])), "[3] low_bar");
        assert!(
            min_yd(&out[4]) >= 3.0
                && max_yd(&out[4]) >= 7.3
                && max_x(&out[4]) - min_x(&out[4]) <= 0.4,
            "[4] stem"
        );
        assert!(min_yd(&out[5]) >= 6.6 && max_x(&out[5]) >= 3.8, "[5] ti");
        assert_ne!(
            pts_of(&out),
            pts_of(&nat),
            "Kind::Native must bypass Rule 0a-17"
        );

        // 2. R->L `ti` + adjacent micro-stub closest to `pie` (must sit at slot 1 right after pie).
        let out_stub = run(vec![
            mk(vec![pt_tall(0.24, 0.42), pt_tall(0.86, 0.43)]), // mid_bar
            mk(vec![pt_tall(0.28, 0.18), pt_tall(0.84, 0.19)]), // top_bar
            mk(vec![pt_tall(0.98, 0.85), pt_tall(0.46, 0.99)]), // ti R->L
            mk(vec![pt_tall(0.52, 0.40), pt_tall(0.54, 0.94)]), // stem
            mk(vec![pt_tall(0.08, 0.65), pt_tall(0.82, 0.64)]), // low_bar
            mk(vec![pt_tall(0.40, 0.00), pt_tall(0.00, 0.44)]), // pie
            mk(vec![pt_tall(0.04, 0.49), pt_tall(0.10, 0.50)]), // stub near pie tip
        ]);
        assert_eq!(out_stub.len(), 7);
        assert!(min_yd(&out_stub[0]) <= 0.1, "stub[0] pie");
        assert!(
            max_x(&out_stub[1]) - min_x(&out_stub[1]) <= 0.4 && min_yd(&out_stub[1]) >= 3.7,
            "stub[1] micro-stub right after pie"
        );
        assert!(
            (1.3..=1.7).contains(&min_yd(&out_stub[2])),
            "stub[2] top_bar"
        );
        assert!(
            (3.2..=3.6).contains(&min_yd(&out_stub[3])),
            "stub[3] mid_bar"
        );
        assert!(
            (5.0..=5.4).contains(&min_yd(&out_stub[4])),
            "stub[4] low_bar"
        );
        assert!(
            max_yd(&out_stub[5]) >= 7.3 && min_yd(&out_stub[5]) >= 3.0,
            "stub[5] stem"
        );
        assert!(
            max_x(&out_stub[6]) >= 3.8 && min_yd(&out_stub[6]) >= 6.6,
            "stub[6] ti"
        );

        // 3. 5-stroke fused `stem_ti`.
        let out_st = run(vec![
            mk(vec![pt_tall(0.08, 0.65), pt_tall(0.82, 0.64)]), // low_bar
            mk(vec![pt_tall(0.24, 0.42), pt_tall(0.86, 0.43)]), // mid_bar
            mk(vec![
                pt_tall(0.52, 0.40),
                pt_tall(0.52, 0.99),
                pt_tall(0.98, 0.85),
            ]), // fused stem_ti
            mk(vec![pt_tall(0.28, 0.18), pt_tall(0.84, 0.19)]), // top_bar
            mk(vec![pt_tall(0.40, 0.00), pt_tall(0.00, 0.44)]), // pie
        ]);
        assert_eq!(out_st.len(), 5);
        assert!(min_yd(&out_st[0]) <= 0.1, "st[0] pie");
        assert!((1.3..=1.7).contains(&min_yd(&out_st[1])), "st[1] top_bar");
        assert!((3.2..=3.6).contains(&min_yd(&out_st[2])), "st[2] mid_bar");
        assert!((5.0..=5.4).contains(&min_yd(&out_st[3])), "st[3] low_bar");
        assert!(
            min_yd(&out_st[4]) >= 3.0 && max_yd(&out_st[4]) >= 7.8 && max_x(&out_st[4]) >= 3.8,
            "st[4] stem_ti"
        );

        // 4. Negatives: 2-rung `牜`, square aspect ratio, stem rising above top_bar, distant stub.
        assert_same_as_native(
            vec![
                mk(vec![pt_tall(0.40, 0.00), pt_tall(0.00, 0.44)]),
                mk(vec![pt_tall(0.28, 0.24), pt_tall(0.84, 0.25)]),
                mk(vec![pt_tall(0.08, 0.65), pt_tall(0.82, 0.64)]),
                mk(vec![pt_tall(0.52, 0.40), pt_tall(0.54, 0.94)]),
                mk(vec![pt_tall(0.46, 0.99), pt_tall(0.98, 0.85)]),
            ],
            "2-rung 牛/牜-like shape must bypass Rule 0a-17",
        );
        assert_same_as_native(
            vec![
                mk(vec![pt_sq(0.24, 0.42), pt_sq(0.86, 0.43)]),
                mk(vec![pt_sq(0.28, 0.18), pt_sq(0.84, 0.19)]),
                mk(vec![pt_sq(0.46, 0.99), pt_sq(0.98, 0.85)]),
                mk(vec![pt_sq(0.52, 0.40), pt_sq(0.54, 0.94)]),
                mk(vec![pt_sq(0.08, 0.65), pt_sq(0.82, 0.64)]),
                mk(vec![pt_sq(0.40, 0.00), pt_sq(0.00, 0.44)]),
            ],
            "square glyph (ch < 1.35 * cw) must bypass Rule 0a-17",
        );
        assert_same_as_native(
            vec![
                mk(vec![pt_tall(0.24, 0.42), pt_tall(0.86, 0.43)]),
                mk(vec![pt_tall(0.28, 0.18), pt_tall(0.84, 0.19)]),
                mk(vec![pt_tall(0.46, 0.99), pt_tall(0.98, 0.85)]),
                mk(vec![pt_tall(0.52, 0.10), pt_tall(0.54, 0.94)]), // stem starts above top_bar
                mk(vec![pt_tall(0.08, 0.65), pt_tall(0.82, 0.64)]),
                mk(vec![pt_tall(0.40, 0.00), pt_tall(0.00, 0.44)]),
            ],
            "stem piercing above top_bar must bypass Rule 0a-17",
        );
        let far_out = run(vec![
            mk(vec![pt_tall(0.20, 0.42), pt_tall(0.76, 0.43)]),
            mk(vec![pt_tall(0.24, 0.18), pt_tall(0.74, 0.19)]),
            mk(vec![pt_tall(0.40, 0.99), pt_tall(0.84, 0.85)]),
            mk(vec![pt_tall(0.46, 0.40), pt_tall(0.48, 0.94)]),
            mk(vec![pt_tall(0.06, 0.65), pt_tall(0.72, 0.64)]),
            mk(vec![pt_tall(0.36, 0.00), pt_tall(0.00, 0.44)]),
            mk(vec![pt_tall(0.95, 0.00), pt_tall(1.00, 0.03)]), // distant stub
        ]);
        let far_core: Vec<&Stroke> = far_out
            .iter()
            .filter(|s| max_x(s) - min_x(s) > 0.35 || max_yd(s) - min_yd(s) > 0.4)
            .collect();
        assert_eq!(far_core.len(), 6);
        // Rule 0a-17 must not fire (ti would end up strictly at far_core[5] after stem at far_core[4]).
        let fired = min_yd(far_core[0]) <= 0.1
            && (1.3..=1.7).contains(&min_yd(far_core[1]))
            && (3.2..=3.6).contains(&min_yd(far_core[2]))
            && (5.0..=5.4).contains(&min_yd(far_core[3]))
            && max_yd(far_core[4]) >= 7.3
            && max_x(far_core[5]) >= 3.2;
        assert!(
            !fired,
            "distant stub must fail proximity guard and bypass Rule 0a-17"
        );
    }

    #[test]
    fn rule_0a18_er_ear_radical_order_and_guards() {
        let cancel = Cancellation::default();
        let mk_kind = |pts: Vec<Point>, kind: Kind| Stroke {
            pts,
            closed: false,
            kind,
            pressure: Vec::new(),
            color: [0, 0, 0],
            is_dot_dab: false,
            widths: None,
        };
        let mk = |pts: Vec<Point>| mk_kind(pts, Kind::Centerline);
        let run = |strokes: Vec<Stroke>| {
            let mut p = Project {
                width_mm: 60.0,
                height_mm: 60.0,
                strokes,
                blocks: Vec::new(),
                page_meta: None,
            };
            p.arrange(&cancel).unwrap();
            p.strokes
        };
        let pt_sq = |nx: f64, ny: f64| [10.0 + nx * 10.0, 50.0 - ny * 9.5];
        let pt_tall = |nx: f64, ny: f64| [10.0 + nx * 4.5, 50.0 - ny * 9.0];
        let pt_flat = |nx: f64, ny: f64| [10.0 + nx * 12.0, 50.0 - ny * 4.0];
        let pts_of =
            |ss: &[Stroke]| -> Vec<Vec<Point>> { ss.iter().map(|s| s.pts.clone()).collect() };
        let min_yd = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| 50.0 - p[1])
                .fold(f64::INFINITY, f64::min)
        };
        let max_yd = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| 50.0 - p[1])
                .fold(f64::NEG_INFINITY, f64::max)
        };
        let min_x = |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - 10.0;
        let max_x =
            |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) - 10.0;

        let assert_same_as_native = |ss: Vec<Stroke>, msg: &str| {
            let native: Vec<Stroke> = ss
                .iter()
                .map(|s| mk_kind(s.pts.clone(), Kind::Native))
                .collect();
            assert_eq!(pts_of(&run(ss)), pts_of(&run(native)), "{msg}");
        };

        // 1. Standalone `耳` scrambled (all endpoints > 0.205mm apart) + `Kind::Native` bypass.
        let er = vec![
            mk(vec![pt_sq(0.27, 0.28), pt_sq(0.64, 0.27)]), // inner_1
            mk(vec![pt_sq(0.27, 0.50), pt_sq(0.64, 0.49)]), // inner_2
            mk(vec![pt_sq(0.24, 0.08), pt_sq(0.28, 0.72)]), // left_stem (overlaps inner_1/2 x)
            mk(vec![pt_sq(0.04, 0.02), pt_sq(0.90, 0.00)]), // top_bar
            mk(vec![pt_sq(0.00, 0.76), pt_sq(1.00, 0.70)]), // bottom_bar
            mk(vec![pt_sq(0.69, 0.06), pt_sq(0.71, 1.00)]), // right_stem
        ];
        let er_nat_in: Vec<Stroke> = er
            .iter()
            .map(|s| mk_kind(s.pts.clone(), Kind::Native))
            .collect();
        let out = run(er);
        let nat = run(er_nat_in);
        assert_eq!(out.len(), 6);
        assert!(
            max_yd(&out[0]) <= 0.4 && max_x(&out[0]) >= 8.9,
            "[0] top_bar"
        );
        assert!(
            min_x(&out[1]) <= 2.6 && max_yd(&out[1]) <= 7.0 && max_yd(&out[1]) >= 6.5,
            "[1] left_stem"
        );
        assert!(
            (2.4..=2.9).contains(&min_yd(&out[2])) && min_x(&out[2]) >= 2.6,
            "[2] inner_1"
        );
        assert!(
            (4.5..=5.0).contains(&min_yd(&out[3])) && min_x(&out[3]) >= 2.6,
            "[3] inner_2"
        );
        assert!(
            min_x(&out[4]) <= 0.1 && max_x(&out[4]) >= 9.9,
            "[4] bottom_bar"
        );
        assert!(
            max_yd(&out[5]) >= 9.3 && min_x(&out[5]) >= 6.8,
            "[5] right_stem"
        );
        assert_ne!(
            pts_of(&out),
            pts_of(&nat),
            "Kind::Native must bypass Rule 0a-18"
        );

        // 2. Narrow `耳字旁` with slanted `底提` + adjacent micro-stub closest to `right_stem` bottom.
        let out_stub = run(vec![
            mk(vec![pt_tall(0.36, 0.28), pt_tall(0.64, 0.27)]), // inner_1
            mk(vec![pt_tall(0.36, 0.48), pt_tall(0.64, 0.47)]), // inner_2
            mk(vec![pt_tall(0.28, 0.08), pt_tall(0.29, 0.72)]), // left_stem
            mk(vec![pt_tall(0.04, 0.02), pt_tall(0.96, 0.00)]), // top_bar
            mk(vec![pt_tall(0.00, 0.79), pt_tall(0.76, 0.68)]), // slanted ti
            mk(vec![pt_tall(0.72, 0.06), pt_tall(0.74, 1.00)]), // right_stem
            mk(vec![pt_tall(0.80, 0.94), pt_tall(0.86, 0.96)]), // stub closest to right_stem
        ]);
        assert_eq!(out_stub.len(), 7);
        assert!(max_yd(&out_stub[0]) <= 0.4, "stub[0] top_bar");
        assert!(
            min_x(&out_stub[1]) <= 1.4 && max_yd(&out_stub[1]) <= 6.7,
            "stub[1] left_stem"
        );
        assert!(
            (2.3..=2.7).contains(&min_yd(&out_stub[2])),
            "stub[2] inner_1"
        );
        assert!(
            (4.1..=4.5).contains(&min_yd(&out_stub[3])),
            "stub[3] inner_2"
        );
        assert!(
            min_x(&out_stub[4]) <= 0.1 && max_x(&out_stub[4]) <= 3.6,
            "stub[4] ti"
        );
        assert!(
            max_yd(&out_stub[5]) >= 8.9 && min_x(&out_stub[5]) >= 3.1,
            "stub[5] right_stem"
        );
        assert!(
            max_x(&out_stub[6]) - min_x(&out_stub[6]) <= 0.4 && min_yd(&out_stub[6]) >= 8.3,
            "stub[6] micro-stub right after right_stem"
        );

        // 3. Negatives: equal-bottom `目`/`且`-like box, no right_stem overhang (`甘`-like),
        // flat `ch < 0.48 * cw`, distant micro-stub.
        assert_same_as_native(
            vec![
                mk(vec![pt_sq(0.18, 0.28), pt_sq(0.74, 0.27)]),
                mk(vec![pt_sq(0.18, 0.54), pt_sq(0.74, 0.53)]),
                mk(vec![pt_sq(0.14, 0.08), pt_sq(0.15, 0.96)]), // left stem extends to bottom
                mk(vec![pt_sq(0.12, 0.02), pt_sq(0.80, 0.00)]), // no overhang
                mk(vec![pt_sq(0.00, 0.96), pt_sq(1.00, 0.95)]),
                mk(vec![pt_sq(0.78, 0.06), pt_sq(0.79, 0.96)]),
            ],
            "equal-bottom 目/且-like box must bypass Rule 0a-18",
        );
        assert_same_as_native(
            vec![
                mk(vec![pt_sq(0.30, 0.30), pt_sq(0.64, 0.29)]),
                mk(vec![pt_sq(0.30, 0.56), pt_sq(0.64, 0.55)]),
                mk(vec![pt_sq(0.25, 0.08), pt_sq(0.26, 0.92)]),
                mk(vec![pt_sq(0.04, 0.02), pt_sq(0.90, 0.00)]),
                mk(vec![pt_sq(0.00, 0.96), pt_sq(1.00, 0.92)]), // bottom_bar at very bottom
                mk(vec![pt_sq(0.69, 0.06), pt_sq(0.71, 0.92)]), // right_stem stops at bottom_bar
            ],
            "甘-like shape without right_stem overhang must bypass Rule 0a-18",
        );
        assert_same_as_native(
            vec![
                mk(vec![pt_flat(0.30, 0.28), pt_flat(0.64, 0.27)]),
                mk(vec![pt_flat(0.30, 0.50), pt_flat(0.64, 0.49)]),
                mk(vec![pt_flat(0.25, 0.08), pt_flat(0.26, 0.72)]),
                mk(vec![pt_flat(0.04, 0.02), pt_flat(0.90, 0.00)]),
                mk(vec![pt_flat(0.00, 0.76), pt_flat(1.00, 0.70)]),
                mk(vec![pt_flat(0.69, 0.06), pt_flat(0.71, 1.00)]),
            ],
            "overly flat shape (ch < 0.48 * cw) must bypass Rule 0a-18",
        );
        let far_out = run(vec![
            mk(vec![pt_sq(0.21, 0.28), pt_sq(0.54, 0.27)]),
            mk(vec![pt_sq(0.21, 0.50), pt_sq(0.54, 0.49)]),
            mk(vec![pt_sq(0.19, 0.08), pt_sq(0.23, 0.72)]),
            mk(vec![pt_sq(0.04, 0.02), pt_sq(0.76, 0.00)]),
            mk(vec![pt_sq(0.00, 0.76), pt_sq(0.84, 0.70)]),
            mk(vec![pt_sq(0.58, 0.06), pt_sq(0.60, 1.00)]),
            mk(vec![pt_sq(0.97, 0.00), pt_sq(1.00, 0.04)]), // distant stub
        ]);
        let far_core: Vec<&Stroke> = far_out
            .iter()
            .filter(|s| max_x(s) - min_x(s) > 0.5 || max_yd(s) - min_yd(s) > 0.6)
            .collect();
        assert_eq!(far_core.len(), 6);
        // Rule 0a-18 would place left_stem at far_core[1] before inner_1 at far_core[2].
        let fired = max_yd(far_core[0]) <= 0.4
            && max_yd(far_core[1]) >= 6.5
            && (2.4..=2.9).contains(&min_yd(far_core[2]));
        assert!(
            !fired,
            "distant stub must fail proximity guard and bypass Rule 0a-18"
        );
    }

    #[test]
    fn rule_0a19_shi_arrow_radical_order_and_guards() {
        let cancel = Cancellation::default();
        let mk_kind = |pts: Vec<Point>, kind: Kind| Stroke {
            pts,
            closed: false,
            kind,
            pressure: Vec::new(),
            color: [0, 0, 0],
            is_dot_dab: false,
            widths: None,
        };
        let mk = |pts: Vec<Point>| mk_kind(pts, Kind::Centerline);
        let run = |strokes: Vec<Stroke>| {
            let mut p = Project {
                width_mm: 60.0,
                height_mm: 60.0,
                strokes,
                blocks: Vec::new(),
                page_meta: None,
            };
            p.arrange(&cancel).unwrap();
            p.strokes
        };
        let pt_sq = |nx: f64, ny: f64| [10.0 + nx * 10.0, 50.0 - ny * 9.5];
        let pt_tall = |nx: f64, ny: f64| [10.0 + nx * 5.0, 50.0 - ny * 9.5];
        let pt_flat = |nx: f64, ny: f64| [10.0 + nx * 12.0, 50.0 - ny * 4.5];
        let pts_of =
            |ss: &[Stroke]| -> Vec<Vec<Point>> { ss.iter().map(|s| s.pts.clone()).collect() };
        let min_yd = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| 50.0 - p[1])
                .fold(f64::INFINITY, f64::min)
        };
        let max_yd = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| 50.0 - p[1])
                .fold(f64::NEG_INFINITY, f64::max)
        };
        let min_x = |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - 10.0;
        let max_x =
            |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) - 10.0;

        let assert_same_as_native = |ss: Vec<Stroke>, msg: &str| {
            let native: Vec<Stroke> = ss
                .iter()
                .map(|s| mk_kind(s.pts.clone(), Kind::Native))
                .collect();
            assert_eq!(pts_of(&run(ss)), pts_of(&run(native)), "{msg}");
        };

        // 1. Standalone `矢` (`shi_intact`, scrambled `[dr, ub, mp, lb, sp]`, all endpoints > 0.205mm apart) + `Kind::Native` bypass.
        let shi = vec![
            mk(vec![pt_sq(0.50, 0.54), pt_sq(0.95, 0.96)]), // dr (右下捺)
            mk(vec![pt_sq(0.30, 0.21), pt_sq(0.82, 0.19)]), // ub (上短横)
            mk(vec![pt_sq(0.49, 0.24), pt_sq(0.06, 0.99)]), // mp (中撇)
            mk(vec![pt_sq(0.02, 0.49), pt_sq(0.98, 0.47)]), // lb (下长横)
            mk(vec![pt_sq(0.28, 0.00), pt_sq(0.14, 0.39)]), // sp (左上短撇)
        ];
        let shi_nat_in: Vec<Stroke> = shi
            .iter()
            .map(|s| mk_kind(s.pts.clone(), Kind::Native))
            .collect();
        let out = run(shi);
        let nat = run(shi_nat_in);
        assert_eq!(out.len(), 5);
        assert!(
            min_yd(&out[0]) <= 0.1 && max_yd(&out[0]) <= 4.0,
            "[0] sp (左上短撇)"
        );
        assert!(
            (1.6..=2.2).contains(&min_yd(&out[1])) && max_yd(&out[1]) <= 2.2,
            "[1] ub (上短横)"
        );
        assert!(
            (4.3..=4.8).contains(&min_yd(&out[2])) && max_x(&out[2]) >= 9.6,
            "[2] lb (下长横)"
        );
        assert!(
            min_x(&out[3]) <= 0.8 && max_yd(&out[3]) >= 9.2,
            "[3] mp (中撇)"
        );
        assert!(
            min_x(&out[4]) >= 4.8 && max_x(&out[4]) >= 9.3,
            "[4] dr (右下捺)"
        );
        assert_ne!(
            pts_of(&out),
            pts_of(&nat),
            "Rule 0a-19 must strictly bypass Kind::Native"
        );

        // 2. Narrow `矢字旁` (`shi_xsplit` + adjacent micro-stub placed immediately after `xdr`).
        let shi_stub = vec![
            mk(vec![pt_tall(0.24, 0.22), pt_tall(0.76, 0.20)]), // ub
            mk(vec![pt_tall(0.06, 0.49), pt_tall(0.92, 0.47)]), // lb
            mk(vec![pt_tall(0.45, 0.62), pt_tall(0.05, 0.98)]), // lmp (中撇下段)
            mk(vec![pt_tall(0.24, 0.00), pt_tall(0.10, 0.40)]), // sp
            mk(vec![pt_tall(0.46, 0.25), pt_tall(0.90, 0.88)]), // xdr (中撇上段+右下点)
            mk(vec![pt_tall(0.95, 0.91), pt_tall(1.00, 0.94)]), // micro-stub nearest to xdr
        ];
        let out_stub = run(shi_stub);
        assert_eq!(out_stub.len(), 6);
        assert!(min_yd(&out_stub[0]) <= 0.1, "stub[0] sp");
        assert!(
            (1.7..=2.2).contains(&min_yd(&out_stub[1])) && max_yd(&out_stub[1]) <= 2.3,
            "stub[1] ub"
        );
        assert!(
            (4.3..=4.8).contains(&min_yd(&out_stub[2])) && max_x(&out_stub[2]) >= 4.4,
            "stub[2] lb"
        );
        assert!(
            min_yd(&out_stub[3]) <= 2.6 && max_x(&out_stub[3]) >= 4.3,
            "stub[3] xdr"
        );
        assert!(
            max_x(&out_stub[4]) - min_x(&out_stub[4]) <= 0.4 && min_yd(&out_stub[4]) >= 8.5,
            "stub[4] micro-stub right after xdr"
        );
        assert!(
            min_x(&out_stub[5]) <= 0.4 && max_yd(&out_stub[5]) >= 9.1,
            "stub[5] lmp"
        );

        // 3. Negatives: `失`-like central pie rising above `sp`, `天`-like top bar, flat cell, distant stub.
        assert_same_as_native(
            vec![
                mk(vec![pt_sq(0.30, 0.24), pt_sq(0.80, 0.22)]),
                mk(vec![pt_sq(0.26, 0.10), pt_sq(0.14, 0.42)]), // sp lower than mp
                mk(vec![pt_sq(0.02, 0.50), pt_sq(0.96, 0.48)]),
                mk(vec![pt_sq(0.52, 0.00), pt_sq(0.06, 0.99)]), // protruding mp like `失`
                mk(vec![pt_sq(0.54, 0.54), pt_sq(0.95, 0.96)]),
            ],
            "失-like protruding central pie must bypass Rule 0a-19",
        );
        assert_same_as_native(
            vec![
                mk(vec![pt_sq(0.10, 0.04), pt_sq(0.88, 0.02)]), // top bar like `天`
                mk(vec![pt_sq(0.04, 0.44), pt_sq(0.94, 0.42)]),
                mk(vec![pt_sq(0.22, 0.16), pt_sq(0.14, 0.36)]),
                mk(vec![pt_sq(0.49, 0.12), pt_sq(0.06, 0.99)]),
                mk(vec![pt_sq(0.52, 0.50), pt_sq(0.95, 0.96)]),
            ],
            "天-like top horizontal bar must bypass Rule 0a-19",
        );
        assert_same_as_native(
            vec![
                mk(vec![pt_flat(0.30, 0.21), pt_flat(0.82, 0.19)]),
                mk(vec![pt_flat(0.02, 0.49), pt_flat(0.98, 0.47)]),
                mk(vec![pt_flat(0.49, 0.24), pt_flat(0.06, 0.99)]),
                mk(vec![pt_flat(0.50, 0.54), pt_flat(0.95, 0.96)]),
                mk(vec![pt_flat(0.28, 0.00), pt_flat(0.14, 0.39)]),
            ],
            "overly flat shape (ch < 0.65 * cw) must bypass Rule 0a-19",
        );
        // Distant micro-stub positioned within core x-span (so Rule 1 cannot isolate it)
        // yet > 0.10*cw from `sp` and > 0.10*ch above `ub`/`mp`/`lb`/`dr`.
        assert_same_as_native(
            vec![
                mk(vec![pt_sq(0.50, 0.54), pt_sq(0.95, 0.96)]), // dr
                mk(vec![pt_sq(0.30, 0.21), pt_sq(0.82, 0.19)]), // ub
                mk(vec![pt_sq(0.49, 0.24), pt_sq(0.06, 0.99)]), // mp
                mk(vec![pt_sq(0.02, 0.49), pt_sq(0.98, 0.47)]), // lb
                mk(vec![pt_sq(0.28, 0.00), pt_sq(0.14, 0.39)]), // sp
                mk(vec![pt_sq(0.58, 0.00), pt_sq(0.62, 0.03)]), // distant interior stub
            ],
            "distant stub must fail proximity guard and bypass Rule 0a-19",
        );
    }

    #[test]
    fn rule_0a20_li_standing_radical_order_and_guards() {
        let cancel = Cancellation::default();
        let mk_kind = |pts: Vec<Point>, kind: Kind| Stroke {
            pts,
            closed: false,
            kind,
            pressure: Vec::new(),
            color: [0, 0, 0],
            is_dot_dab: false,
            widths: None,
        };
        let mk = |pts: Vec<Point>| mk_kind(pts, Kind::Centerline);
        let run = |strokes: Vec<Stroke>| {
            let mut p = Project {
                width_mm: 60.0,
                height_mm: 60.0,
                strokes,
                blocks: Vec::new(),
                page_meta: None,
            };
            p.arrange(&cancel).unwrap();
            p.strokes
        };
        let pt_crown = |nx: f64, ny: f64| [10.0 + nx * 10.0, 50.0 - ny * 3.75];
        let pt_tall = |nx: f64, ny: f64| [10.0 + nx * 5.0, 50.0 - ny * 9.0];
        let pt_sq = |nx: f64, ny: f64| [10.0 + nx * 8.0, 50.0 - ny * 8.0];
        let pts_of =
            |ss: &[Stroke]| -> Vec<Vec<Point>> { ss.iter().map(|s| s.pts.clone()).collect() };
        let min_yd = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| 50.0 - p[1])
                .fold(f64::INFINITY, f64::min)
        };
        let max_yd = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| 50.0 - p[1])
                .fold(f64::NEG_INFINITY, f64::max)
        };
        let min_x = |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - 10.0;
        let max_x =
            |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) - 10.0;

        let assert_same_as_native = |ss: Vec<Stroke>, msg: &str| {
            let native: Vec<Stroke> = ss
                .iter()
                .map(|s| mk_kind(s.pts.clone(), Kind::Native))
                .collect();
            assert_eq!(pts_of(&run(ss)), pts_of(&run(native)), "{msg}");
        };

        // 1. Flattened wide crown `立字头` (`10x3.6 mm`, ratio `0.36 < 0.38`, `ub` span `0.22..0.78`
        // below `Rule 3a` 0.62*cw so `Rule 3b` splits off the crown above `lower_legs`; all endpoints
        // > 0.205mm apart, scrambled `[rp, ub, bb, ld, td]`) + strict `Kind::Native` bypass.
        let li_crown = vec![
            mk(vec![pt_crown(0.70, 0.29), pt_crown(0.60, 0.78)]), // rp (右短撇)
            mk(vec![pt_crown(0.22, 0.28), pt_crown(0.78, 0.25)]), // ub (上横)
            mk(vec![pt_crown(0.00, 0.96), pt_crown(1.00, 0.92)]), // bb (底长横)
            mk(vec![pt_crown(0.28, 0.30), pt_crown(0.34, 0.78)]), // ld (左点)
            mk(vec![pt_crown(0.48, 0.00), pt_crown(0.52, 0.16)]), // td (上点)
            mk(vec![[13.0, 45.4], [12.0, 41.0]]),                 // lower left leg (yd: 4.6..9.0)
            mk(vec![[17.0, 45.4], [18.0, 41.0]]),                 // lower right leg (yd: 4.6..9.0)
        ];
        let li_nat_in: Vec<Stroke> = li_crown
            .iter()
            .map(|s| mk_kind(s.pts.clone(), Kind::Native))
            .collect();
        let out = run(li_crown);
        let nat = run(li_nat_in);
        assert_eq!(out.len(), 7);
        assert!(
            min_yd(&out[0]) <= 0.1 && max_yd(&out[0]) <= 0.8,
            "[0] td (上点)"
        );
        assert!(
            (0.9..=1.2).contains(&min_yd(&out[1])) && max_x(&out[1]) >= 7.7,
            "[1] ub (上横)"
        );
        assert!(
            min_x(&out[2]) <= 3.0 && max_x(&out[2]) <= 3.6 && min_yd(&out[2]) >= 1.0,
            "[2] ld (左点)"
        );
        assert!(
            min_x(&out[3]) >= 5.8 && max_x(&out[3]) <= 7.2 && min_yd(&out[3]) >= 1.0,
            "[3] rp (右短撇)"
        );
        assert!(
            (3.4..=3.7).contains(&min_yd(&out[4])) && max_x(&out[4]) >= 9.9,
            "[4] bb (底长横)"
        );
        assert!(
            min_yd(&out[5]) >= 4.4 && min_yd(&out[6]) >= 4.4,
            "[5..7] lower legs"
        );
        assert_ne!(
            pts_of(&out),
            pts_of(&nat),
            "Rule 0a-20 must strictly bypass Kind::Native"
        );

        // 2. Narrow left-radical `立字旁` with rising bottom `提` + adjacent micro-stub
        // placed immediately after `bb` at index 5.
        let li_stub = vec![
            mk(vec![pt_tall(0.72, 0.36), pt_tall(0.58, 0.70)]), // rp
            mk(vec![pt_tall(0.14, 0.25), pt_tall(0.84, 0.22)]), // ub
            mk(vec![pt_tall(0.28, 0.38), pt_tall(0.36, 0.72)]), // ld
            mk(vec![pt_tall(0.48, 0.00), pt_tall(0.52, 0.13)]), // td
            mk(vec![pt_tall(0.02, 0.98), pt_tall(0.98, 0.78)]), // bb (底提)
            mk(vec![pt_tall(0.95, 0.72), pt_tall(1.00, 0.75)]), // micro-stub nearest to bb
        ];
        let out_stub = run(li_stub);
        assert_eq!(out_stub.len(), 6);
        assert!(min_yd(&out_stub[0]) <= 0.1, "stub[0] td");
        assert!(
            (1.9..=2.4).contains(&min_yd(&out_stub[1])) && max_x(&out_stub[1]) >= 4.1,
            "stub[1] ub"
        );
        assert!(
            min_x(&out_stub[2]) <= 1.5 && max_x(&out_stub[2]) <= 2.0,
            "stub[2] ld"
        );
        assert!(
            min_x(&out_stub[3]) >= 2.8 && max_x(&out_stub[3]) <= 3.7,
            "stub[3] rp"
        );
        assert!(
            min_yd(&out_stub[4]) >= 6.9 && max_yd(&out_stub[4]) >= 8.7,
            "stub[4] bb (底提)"
        );
        assert!(
            max_x(&out_stub[5]) - min_x(&out_stub[5]) <= 0.4 && min_yd(&out_stub[5]) >= 6.4,
            "stub[5] micro-stub right after bb"
        );

        // 3. Negatives (`8x8 mm` single `CharCell` at depth 0, no lower legs):
        // `宇`-like `宀` far-left drop, `示`-like top bar without `上点`,
        // `六`-like missing `底横`, and interior distant micro-stub.
        assert_same_as_native(
            vec![
                mk(vec![pt_sq(0.48, 0.00), pt_sq(0.52, 0.16)]), // td
                mk(vec![pt_sq(0.18, 0.28), pt_sq(0.86, 0.25)]), // ub
                mk(vec![pt_sq(0.00, 0.40), pt_sq(0.04, 0.78)]), // far-left drop like `宀`
                mk(vec![pt_sq(0.70, 0.40), pt_sq(0.60, 0.78)]), // rp
                mk(vec![pt_sq(0.00, 0.96), pt_sq(1.00, 0.92)]), // bb
            ],
            "宇-like far-left drop must bypass Rule 0a-20",
        );
        assert_same_as_native(
            vec![
                mk(vec![pt_sq(0.24, 0.04), pt_sq(0.76, 0.02)]), // top bar like `示`
                mk(vec![pt_sq(0.14, 0.30), pt_sq(0.86, 0.28)]),
                mk(vec![pt_sq(0.28, 0.44), pt_sq(0.34, 0.78)]),
                mk(vec![pt_sq(0.70, 0.42), pt_sq(0.60, 0.78)]),
                mk(vec![pt_sq(0.00, 0.96), pt_sq(1.00, 0.92)]),
            ],
            "示-like top bar without centered dot must bypass Rule 0a-20",
        );
        assert_same_as_native(
            vec![
                mk(vec![pt_sq(0.48, 0.00), pt_sq(0.52, 0.16)]),
                mk(vec![pt_sq(0.14, 0.28), pt_sq(0.86, 0.25)]),
                mk(vec![pt_sq(0.28, 0.44), pt_sq(0.22, 0.80)]),
                mk(vec![pt_sq(0.68, 0.44), pt_sq(0.78, 0.82)]),
                mk(vec![pt_sq(0.72, 0.65), pt_sq(0.95, 0.96)]), // no bottom horizontal bar
            ],
            "六-like missing bottom bar must bypass Rule 0a-20",
        );
        assert_same_as_native(
            vec![
                mk(vec![pt_sq(0.70, 0.40), pt_sq(0.60, 0.78)]), // rp
                mk(vec![pt_sq(0.14, 0.28), pt_sq(0.86, 0.25)]), // ub
                mk(vec![pt_sq(0.00, 0.96), pt_sq(1.00, 0.92)]), // bb
                mk(vec![pt_sq(0.28, 0.42), pt_sq(0.34, 0.78)]), // ld
                mk(vec![pt_sq(0.48, 0.00), pt_sq(0.52, 0.16)]), // td
                mk(vec![pt_sq(0.10, 0.00), pt_sq(0.16, 0.03)]), // distant interior stub
            ],
            "distant interior stub must fail proximity guard and bypass Rule 0a-20",
        );
        // Corner-split 4-stroke `口` under a `Rule 3b`-peeled top dot (outer walls flush with
        // `kbb` edges) must fail Branch B's tucked-`丷` guard (`>= 0.08` inset from `bb`).
        assert_same_as_native(
            vec![
                mk(vec![pt_crown(0.48, 0.00), pt_crown(0.52, 0.16)]), // td
                mk(vec![pt_crown(0.22, 0.28), pt_crown(0.78, 0.26)]), // ktb (< 0.62*cw)
                mk(vec![pt_crown(0.22, 0.34), pt_crown(0.24, 0.88)]), // lv flush with kbb left
                mk(vec![pt_crown(0.78, 0.32), pt_crown(0.76, 0.88)]), // rv flush with kbb right
                mk(vec![pt_crown(0.20, 0.96), pt_crown(0.80, 0.92)]), // kbb
                mk(vec![[13.0, 45.4], [12.0, 41.0]]),                 // lower left leg
                mk(vec![[17.0, 45.4], [18.0, 41.0]]),                 // lower right leg
            ],
            "corner-split 4-stroke 口 under top dot must bypass Rule 0a-20 Branch B",
        );
    }

    #[test]
    fn rule_0a21_zhou_boat_radical_order_and_guards() {
        let cancel = Cancellation::default();
        let mk_kind = |pts: Vec<Point>, kind: Kind| Stroke {
            pts,
            closed: false,
            kind,
            pressure: Vec::new(),
            color: [0, 0, 0],
            is_dot_dab: false,
            widths: None,
        };
        let mk = |pts: Vec<Point>| mk_kind(pts, Kind::Centerline);
        let run = |strokes: Vec<Stroke>| {
            let mut p = Project {
                width_mm: 60.0,
                height_mm: 60.0,
                strokes,
                blocks: Vec::new(),
                page_meta: None,
            };
            p.arrange(&cancel).unwrap();
            p.strokes
        };
        let pt_sq = |nx: f64, ny: f64| [10.0 + nx * 8.0, 50.0 - ny * 10.0];
        let pt_tall = |nx: f64, ny: f64| [10.0 + nx * 5.0, 50.0 - ny * 10.0];
        let pts_of =
            |ss: &[Stroke]| -> Vec<Vec<Point>> { ss.iter().map(|s| s.pts.clone()).collect() };
        let min_yd = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| 50.0 - p[1])
                .fold(f64::INFINITY, f64::min)
        };
        let max_yd = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| 50.0 - p[1])
                .fold(f64::NEG_INFINITY, f64::max)
        };
        let min_x = |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - 10.0;
        let max_x =
            |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) - 10.0;

        let assert_same_as_native = |ss: Vec<Stroke>, msg: &str| {
            let native: Vec<Stroke> = ss
                .iter()
                .map(|s| mk_kind(s.pts.clone(), Kind::Native))
                .collect();
            assert_eq!(pts_of(&run(ss)), pts_of(&run(native)), "{msg}");
        };

        // 1. Standalone `舟` (scrambled `[d2, bar, hzg, d1, lv, tp]`, endpoints > 0.205mm apart)
        // + strict `Kind::Native` bypass.
        let zhou_in = vec![
            mk(vec![pt_sq(0.42, 0.68), pt_sq(0.56, 0.84)]), // d2
            mk(vec![pt_sq(0.02, 0.52), pt_sq(0.98, 0.49)]), // bar
            mk(vec![
                pt_sq(0.32, 0.22),
                pt_sq(0.84, 0.20),
                pt_sq(0.82, 0.96),
            ]), // hzg
            mk(vec![pt_sq(0.44, 0.29), pt_sq(0.56, 0.43)]), // d1
            mk(vec![pt_sq(0.24, 0.24), pt_sq(0.16, 0.98)]), // lv
            mk(vec![pt_sq(0.52, 0.00), pt_sq(0.38, 0.19)]), // tp
        ];
        let zhou_nat_in: Vec<Stroke> = zhou_in
            .iter()
            .map(|s| mk_kind(s.pts.clone(), Kind::Native))
            .collect();
        let out = run(zhou_in);
        let nat = run(zhou_nat_in);
        assert_eq!(out.len(), 6);
        assert!(min_yd(&out[0]) <= 0.1 && max_yd(&out[0]) <= 2.2, "[0] tp");
        assert!(min_x(&out[1]) <= 1.5 && max_yd(&out[1]) >= 9.6, "[1] lv");
        assert!(
            max_x(&out[2]) >= 6.5 && max_yd(&out[2]) >= 9.4 && min_yd(&out[2]) >= 1.8,
            "[2] hzg"
        );
        assert!(
            (2.7..=3.2).contains(&min_yd(&out[3])) && max_yd(&out[3]) <= 4.5,
            "[3] d1"
        );
        assert!(
            max_x(&out[4]) - min_x(&out[4]) >= 7.0 && (4.6..=5.4).contains(&min_yd(&out[4])),
            "[4] bar"
        );
        assert!(min_yd(&out[5]) >= 6.5 && max_yd(&out[5]) <= 8.6, "[5] d2");
        assert_ne!(
            pts_of(&out),
            pts_of(&nat),
            "Rule 0a-21 must strictly bypass Kind::Native"
        );

        // 2. Narrow `舟字旁` with rising `提` + adjacent micro-stub near `bar` right end.
        let zhou_stub = vec![
            mk(vec![pt_tall(0.42, 0.68), pt_tall(0.58, 0.82)]), // d2
            mk(vec![pt_tall(0.02, 0.60), pt_tall(0.96, 0.42)]), // bar (rising 提)
            mk(vec![
                pt_tall(0.32, 0.23),
                pt_tall(0.84, 0.21),
                pt_tall(0.82, 0.96),
            ]), // hzg
            mk(vec![pt_tall(0.44, 0.30), pt_tall(0.58, 0.43)]), // d1
            mk(vec![pt_tall(0.24, 0.25), pt_tall(0.14, 0.98)]), // lv
            mk(vec![pt_tall(0.52, 0.00), pt_tall(0.38, 0.19)]), // tp
            mk(vec![pt_tall(0.95, 0.36), pt_tall(1.00, 0.39)]), // micro-stub near bar/hzg
        ];
        let out_stub = run(zhou_stub);
        assert_eq!(out_stub.len(), 7);
        assert!(min_yd(&out_stub[0]) <= 0.1, "stub[0] tp");
        assert!(
            max_yd(&out_stub[1]) >= 9.6 && min_x(&out_stub[1]) <= 0.9,
            "stub[1] lv"
        );
        assert!(
            max_x(&out_stub[2]) >= 4.0 && max_yd(&out_stub[2]) >= 9.4,
            "stub[2] hzg"
        );
        let stub_pos = out_stub
            .iter()
            .position(|s| max_x(s) - min_x(s) <= 0.4 && min_yd(s) >= 3.4 && max_yd(s) <= 4.1)
            .expect("micro-stub must remain intact");
        assert_eq!(
            stub_pos, 5,
            "micro-stub nearest to bar right tip inserts right after bar"
        );

        // 3. Negatives: `丹`/`月`-like missing `tp`, `同`-like missing cross `bar`,
        // `母`-like missing centered `tp`, and distant interior stub.
        assert_same_as_native(
            vec![
                mk(vec![pt_sq(0.18, 0.04), pt_sq(0.84, 0.02)]), // top bar instead of tp
                mk(vec![pt_sq(0.20, 0.24), pt_sq(0.14, 0.98)]),
                mk(vec![
                    pt_sq(0.32, 0.22),
                    pt_sq(0.84, 0.20),
                    pt_sq(0.82, 0.96),
                ]),
                mk(vec![pt_sq(0.44, 0.29), pt_sq(0.56, 0.43)]),
                mk(vec![pt_sq(0.02, 0.52), pt_sq(0.98, 0.49)]),
                mk(vec![pt_sq(0.42, 0.68), pt_sq(0.56, 0.84)]),
            ],
            "月/丹-like top bar instead of short pie must bypass Rule 0a-21",
        );
        assert_same_as_native(
            vec![
                mk(vec![pt_sq(0.52, 0.00), pt_sq(0.38, 0.19)]),
                mk(vec![pt_sq(0.24, 0.24), pt_sq(0.16, 0.98)]),
                mk(vec![
                    pt_sq(0.32, 0.22),
                    pt_sq(0.84, 0.20),
                    pt_sq(0.82, 0.96),
                ]),
                mk(vec![pt_sq(0.44, 0.29), pt_sq(0.56, 0.43)]),
                mk(vec![pt_sq(0.34, 0.52), pt_sq(0.68, 0.49)]), // tucked short bar, not full-width
                mk(vec![pt_sq(0.42, 0.68), pt_sq(0.56, 0.84)]),
            ],
            "同/周-like short inner bar must bypass Rule 0a-21",
        );
        assert_same_as_native(
            vec![
                mk(vec![pt_sq(0.04, 0.00), pt_sq(0.14, 0.18)]), // far-left stroke like non-centered dot
                mk(vec![pt_sq(0.24, 0.24), pt_sq(0.16, 0.98)]),
                mk(vec![
                    pt_sq(0.32, 0.22),
                    pt_sq(0.84, 0.20),
                    pt_sq(0.82, 0.96),
                ]),
                mk(vec![pt_sq(0.44, 0.29), pt_sq(0.56, 0.43)]),
                mk(vec![pt_sq(0.02, 0.52), pt_sq(0.98, 0.49)]),
                mk(vec![pt_sq(0.42, 0.68), pt_sq(0.56, 0.84)]),
            ],
            "off-center top stroke must bypass Rule 0a-21",
        );
        assert_same_as_native(
            vec![
                mk(vec![pt_sq(0.42, 0.68), pt_sq(0.56, 0.84)]), // d2
                mk(vec![pt_sq(0.02, 0.52), pt_sq(0.98, 0.49)]), // bar
                mk(vec![
                    pt_sq(0.32, 0.22),
                    pt_sq(0.84, 0.20),
                    pt_sq(0.82, 0.96),
                ]), // hzg
                mk(vec![pt_sq(0.44, 0.29), pt_sq(0.56, 0.43)]), // d1
                mk(vec![pt_sq(0.24, 0.24), pt_sq(0.16, 0.98)]), // lv
                mk(vec![pt_sq(0.52, 0.00), pt_sq(0.38, 0.19)]), // tp
                mk(vec![pt_sq(0.04, 0.00), pt_sq(0.10, 0.03)]), // distant interior stub
            ],
            "distant interior stub must fail proximity guard and bypass Rule 0a-21",
        );
    }

    #[test]
    fn rule_0a22_yue_moon_meat_radical_order_and_guards() {
        let cancel = Cancellation::default();
        let mk_kind = |pts: Vec<Point>, kind: Kind| Stroke {
            pts,
            closed: false,
            kind,
            pressure: Vec::new(),
            color: [0, 0, 0],
            is_dot_dab: false,
            widths: None,
        };
        let mk = |pts: Vec<Point>| mk_kind(pts, Kind::Centerline);
        let run = |strokes: Vec<Stroke>| {
            let mut p = Project {
                width_mm: 60.0,
                height_mm: 60.0,
                strokes,
                blocks: Vec::new(),
                page_meta: None,
            };
            p.arrange(&cancel).unwrap();
            p.strokes
        };
        let pt_tall = |nx: f64, ny: f64| [10.0 + nx * 5.0, 50.0 - ny * 10.0];
        let pt_wide = |nx: f64, ny: f64| [10.0 + nx * 8.5, 50.0 - ny * 9.5];
        let pts_of =
            |ss: &[Stroke]| -> Vec<Vec<Point>> { ss.iter().map(|s| s.pts.clone()).collect() };
        let min_yd = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| 50.0 - p[1])
                .fold(f64::INFINITY, f64::min)
        };
        let max_yd = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| 50.0 - p[1])
                .fold(f64::NEG_INFINITY, f64::max)
        };
        let min_x = |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - 10.0;
        let max_x =
            |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) - 10.0;

        let assert_same_as_native = |ss: Vec<Stroke>, msg: &str| {
            let native: Vec<Stroke> = ss
                .iter()
                .map(|s| mk_kind(s.pts.clone(), Kind::Native))
                .collect();
            assert_eq!(pts_of(&run(ss)), pts_of(&run(native)), "{msg}");
        };

        // 1. Standalone `月` (scrambled `[ih2, ih1, hzg, lv]`, endpoints > 0.205 mm apart)
        // + strict `Kind::Native` bypass. Use overlapping `lv`/`hzg` x-ranges (`lv.right > 0.28 * cw`,
        // `hzg.left <= lv.right`) so both `Kind::Centerline` and `Kind::Native` merge into the
        // same `CharCell` while avoiding `Rule 0d` (`冂`).
        let yue_in = vec![
            mk(vec![pt_tall(0.38, 0.56), pt_tall(0.86, 0.54)]), // ih2
            mk(vec![pt_tall(0.40, 0.31), pt_tall(0.86, 0.29)]), // ih1
            mk(vec![
                pt_tall(0.32, 0.03),
                pt_tall(0.96, 0.02),
                pt_tall(0.94, 0.94),
                pt_tall(0.68, 0.86),
            ]), // hzg
            mk(vec![pt_tall(0.36, 0.09), pt_tall(0.02, 0.98)]), // lv (leftward-flaring)
        ];
        let yue_nat_in: Vec<Stroke> = yue_in
            .iter()
            .map(|s| mk_kind(s.pts.clone(), Kind::Native))
            .collect();
        let out = run(yue_in);
        let nat = run(yue_nat_in);
        assert_eq!(out.len(), 4);
        assert!(min_x(&out[0]) <= 0.2 && max_yd(&out[0]) >= 9.6, "[0] lv");
        assert!(
            max_x(&out[1]) >= 4.6 && min_yd(&out[1]) <= 0.4 && max_yd(&out[1]) >= 9.2,
            "[1] hzg"
        );
        assert!(
            (2.8..=3.3).contains(&min_yd(&out[2])) && max_yd(&out[2]) <= 3.3,
            "[2] ih1"
        );
        assert!(
            (5.3..=5.8).contains(&min_yd(&out[3])) && max_yd(&out[3]) <= 5.8,
            "[3] ih2"
        );
        assert_ne!(
            pts_of(&out),
            pts_of(&nat),
            "Rule 0a-22 must strictly bypass Kind::Native"
        );

        // 2. 5-stroke `肉字旁` with adjacent micro-stub near `hzg` upper-right shoulder.
        let yue_stub = vec![
            mk(vec![pt_tall(0.38, 0.56), pt_tall(0.86, 0.54)]), // ih2
            mk(vec![pt_tall(0.40, 0.31), pt_tall(0.86, 0.29)]), // ih1
            mk(vec![
                pt_tall(0.32, 0.03),
                pt_tall(0.96, 0.02),
                pt_tall(0.94, 0.94),
                pt_tall(0.68, 0.86),
            ]), // hzg
            mk(vec![pt_tall(0.36, 0.09), pt_tall(0.02, 0.98)]), // lv
            mk(vec![pt_tall(0.98, 0.00), pt_tall(1.00, 0.03)]), // micro-stub near hzg
        ];
        let out_stub = run(yue_stub);
        assert_eq!(out_stub.len(), 5);
        assert!(min_x(&out_stub[0]) <= 0.2, "stub[0] lv");
        assert!(
            max_x(&out_stub[1]) >= 4.6 && max_yd(&out_stub[1]) >= 9.2,
            "stub[1] hzg"
        );
        let stub_pos = out_stub
            .iter()
            .position(|s| max_x(s) - min_x(s) <= 0.3 && max_yd(s) <= 0.4)
            .expect("micro-stub must remain intact");
        assert_eq!(
            stub_pos, 2,
            "micro-stub nearest to hzg upper-right shoulder inserts right after hzg"
        );

        // 3. Negatives: non-left-flaring `lv` with open-bottom `hzg`,
        // flared `lv` + bottom-sealing frame (isolating `bot_min_x >= 0.34`),
        // `丹`-like overhanging crossbar, `用`/`同`-like wide aspect, and distant interior stub.
        assert_same_as_native(
            vec![
                mk(vec![pt_tall(0.32, 0.56), pt_tall(0.86, 0.54)]),
                mk(vec![pt_tall(0.32, 0.31), pt_tall(0.86, 0.29)]),
                mk(vec![
                    pt_tall(0.26, 0.03),
                    pt_tall(0.96, 0.02),
                    pt_tall(0.94, 0.94),
                    pt_tall(0.68, 0.86),
                ]),
                mk(vec![pt_tall(0.02, 0.09), pt_tall(0.42, 0.98)]), // right-leaning lv overlaps hzg/rungs (skips Rule 1/0d)
            ],
            "non-left-flaring lv with open-bottom hzg must bypass Rule 0a-22",
        );
        assert_same_as_native(
            vec![
                mk(vec![pt_tall(0.38, 0.56), pt_tall(0.86, 0.54)]),
                mk(vec![pt_tall(0.40, 0.31), pt_tall(0.86, 0.29)]),
                mk(vec![
                    pt_tall(0.34, 0.04),
                    pt_tall(0.96, 0.02),
                    pt_tall(0.94, 0.96),
                    pt_tall(0.14, 0.94), // bottom seal bar -> bot_min_x < 0.34
                ]),
                mk(vec![pt_tall(0.24, 0.06), pt_tall(0.04, 0.98)]), // flared lv; only bot_min_x rejects
            ],
            "flared lv with bottom-sealing frame must fail bot_min_x guard and bypass Rule 0a-22",
        );
        assert_same_as_native(
            vec![
                mk(vec![pt_tall(0.02, 0.55), pt_tall(0.98, 0.53)]), // overhanging bar like 丹
                mk(vec![pt_tall(0.40, 0.31), pt_tall(0.86, 0.29)]),
                mk(vec![
                    pt_tall(0.32, 0.03),
                    pt_tall(0.96, 0.02),
                    pt_tall(0.94, 0.94),
                    pt_tall(0.68, 0.86),
                ]),
                mk(vec![pt_tall(0.36, 0.09), pt_tall(0.02, 0.98)]),
            ],
            "丹-like overhanging horizontal bar must bypass Rule 0a-22",
        );
        assert_same_as_native(
            vec![
                mk(vec![pt_wide(0.38, 0.56), pt_wide(0.86, 0.54)]),
                mk(vec![pt_wide(0.40, 0.31), pt_wide(0.86, 0.29)]),
                mk(vec![
                    pt_wide(0.32, 0.03),
                    pt_wide(0.96, 0.02),
                    pt_wide(0.94, 0.94),
                    pt_wide(0.68, 0.86),
                ]),
                mk(vec![pt_wide(0.36, 0.09), pt_wide(0.02, 0.98)]),
            ],
            "用/同-like wide aspect (ch < 1.24 * cw) must bypass Rule 0a-22",
        );
        assert_same_as_native(
            vec![
                mk(vec![pt_tall(0.38, 0.56), pt_tall(0.86, 0.54)]),
                mk(vec![pt_tall(0.40, 0.31), pt_tall(0.86, 0.29)]),
                mk(vec![
                    pt_tall(0.32, 0.01),
                    pt_tall(0.96, 0.00),
                    pt_tall(0.94, 0.94),
                    pt_tall(0.68, 0.86),
                ]),
                mk(vec![pt_tall(0.36, 0.12), pt_tall(0.02, 0.98)]),
                mk(vec![pt_tall(0.00, 0.00), pt_tall(0.06, 0.01)]), // distant interior stub (no Rule 3b cut)
            ],
            "distant interior stub must fail proximity guard and bypass Rule 0a-22",
        );
    }

    #[test]
    fn rule_0a23_fei_order_and_guards() {
        let cancel = Cancellation::default();
        let mk_kind = |pts: Vec<Point>, kind: Kind| Stroke {
            pts,
            closed: false,
            kind,
            pressure: Vec::new(),
            color: [0, 0, 0],
            is_dot_dab: false,
            widths: None,
        };
        let mk = |pts: Vec<Point>| mk_kind(pts, Kind::Centerline);
        let run = |strokes: Vec<Stroke>| {
            let mut p = Project {
                width_mm: 60.0,
                height_mm: 60.0,
                strokes,
                blocks: Vec::new(),
                page_meta: None,
            };
            p.arrange(&cancel).unwrap();
            p.strokes
        };
        let pt = |nx: f64, ny: f64| [10.0 + nx * 8.0, 50.0 - ny * 10.0];
        let pts_of =
            |ss: &[Stroke]| -> Vec<Vec<Point>> { ss.iter().map(|s| s.pts.clone()).collect() };
        let min_yd = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| 50.0 - p[1])
                .fold(f64::INFINITY, f64::min)
        };
        let max_yd = |s: &Stroke| {
            s.pts
                .iter()
                .map(|p| 50.0 - p[1])
                .fold(f64::NEG_INFINITY, f64::max)
        };
        let min_x = |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - 10.0;
        let max_x =
            |s: &Stroke| s.pts.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) - 10.0;

        let assert_same_as_native = |ss: Vec<Stroke>, msg: &str| {
            let native: Vec<Stroke> = ss
                .iter()
                .map(|s| mk_kind(s.pts.clone(), Kind::Native))
                .collect();
            assert_eq!(pts_of(&run(ss)), pts_of(&run(native)), "{msg}");
        };

        // 1. Scrambled 8-stroke `非` (`[l1, l2, l3, ls, r1, r2, r3, rs]`, with rising `提` on `l3`
        // and slight leftward-flaring `竖撇` on `ls`; horizontal gaps stay `<= 0.14 * rh` so both
        // `Kind::Centerline` and `Kind::Native` merge into one `CharCell`, endpoints `> 0.205 mm`).
        let fei_in = vec![
            mk(vec![pt(0.02, 0.24), pt(0.33, 0.22)]), // l1
            mk(vec![pt(0.05, 0.48), pt(0.33, 0.46)]), // l2
            mk(vec![pt(0.00, 0.76), pt(0.33, 0.70)]), // l3 (rising 提)
            mk(vec![pt(0.40, 0.02), pt(0.36, 0.98)]), // ls
            mk(vec![pt(0.60, 0.26), pt(0.95, 0.24)]), // r1
            mk(vec![pt(0.60, 0.50), pt(0.95, 0.48)]), // r2
            mk(vec![pt(0.60, 0.74), pt(0.98, 0.72)]), // r3
            mk(vec![pt(0.54, 0.00), pt(0.56, 0.98)]), // rs
        ];
        let fei_nat_in: Vec<Stroke> = fei_in
            .iter()
            .map(|s| mk_kind(s.pts.clone(), Kind::Native))
            .collect();
        let out = run(fei_in);
        let nat = run(fei_nat_in);
        assert_eq!(out.len(), 8);
        assert!(
            max_yd(&out[0]) - min_yd(&out[0]) >= 9.0 && max_x(&out[0]) <= 3.3,
            "[0] ls"
        );
        assert!(
            max_x(&out[1]) <= 2.8 && (2.1..=2.5).contains(&min_yd(&out[1])),
            "[1] l1"
        );
        assert!(
            max_x(&out[2]) <= 2.8 && (4.5..=4.9).contains(&min_yd(&out[2])),
            "[2] l2"
        );
        assert!(
            max_x(&out[3]) <= 2.8 && (6.9..=7.3).contains(&min_yd(&out[3])),
            "[3] l3"
        );
        assert!(
            max_yd(&out[4]) - min_yd(&out[4]) >= 9.0 && min_x(&out[4]) >= 4.2,
            "[4] rs"
        );
        assert!(
            min_x(&out[5]) >= 4.7 && (2.3..=2.7).contains(&min_yd(&out[5])),
            "[5] r1"
        );
        assert!(
            min_x(&out[6]) >= 4.7 && (4.7..=5.1).contains(&min_yd(&out[6])),
            "[6] r2"
        );
        assert!(
            min_x(&out[7]) >= 4.7 && (7.1..=7.5).contains(&min_yd(&out[7])),
            "[7] r3"
        );
        assert_ne!(
            pts_of(&out),
            pts_of(&nat),
            "Rule 0a-23 must strictly bypass Kind::Native"
        );

        // 2. 9-stroke `非` with adjacent micro-stub near `rs` top (`stub_pos == 5`).
        let fei_stub = vec![
            mk(vec![pt(0.02, 0.24), pt(0.33, 0.22)]),
            mk(vec![pt(0.05, 0.48), pt(0.33, 0.46)]),
            mk(vec![pt(0.00, 0.76), pt(0.33, 0.70)]),
            mk(vec![pt(0.40, 0.02), pt(0.36, 0.98)]),
            mk(vec![pt(0.60, 0.26), pt(0.95, 0.24)]),
            mk(vec![pt(0.60, 0.50), pt(0.95, 0.48)]),
            mk(vec![pt(0.60, 0.74), pt(0.98, 0.72)]),
            mk(vec![pt(0.54, 0.00), pt(0.56, 0.98)]),
            mk(vec![pt(0.59, 0.00), pt(0.63, 0.02)]), // adjacent micro-stub near rs top
        ];
        let out_stub = run(fei_stub);
        assert_eq!(out_stub.len(), 9);
        assert!(
            max_yd(&out_stub[4]) - min_yd(&out_stub[4]) >= 9.0,
            "stub[4] rs"
        );
        let stub_pos = out_stub
            .iter()
            .position(|s| max_x(s) - min_x(s) <= 0.4 && max_yd(s) <= 0.3)
            .expect("micro-stub must remain intact");
        assert_eq!(
            stub_pos, 5,
            "micro-stub nearest to rs top inserts right after rs"
        );

        // 3. Negatives: full-width crossing bar (`丰`/`井`), missing 3rd right rung,
        // wide outer spines (`耳`/`门`), and distant upper-right stub (no `Rule 3b` cut).
        assert_same_as_native(
            vec![
                mk(vec![pt(0.02, 0.24), pt(0.33, 0.22)]),
                mk(vec![pt(0.02, 0.48), pt(0.98, 0.47)]), // full-width crossing bar
                mk(vec![pt(0.00, 0.76), pt(0.33, 0.70)]),
                mk(vec![pt(0.40, 0.02), pt(0.36, 0.98)]),
                mk(vec![pt(0.60, 0.26), pt(0.95, 0.24)]),
                mk(vec![pt(0.60, 0.50), pt(0.95, 0.48)]),
                mk(vec![pt(0.60, 0.74), pt(0.98, 0.72)]),
                mk(vec![pt(0.54, 0.00), pt(0.56, 0.98)]),
            ],
            "full-width crossing bar must bypass Rule 0a-23",
        );
        assert_same_as_native(
            vec![
                mk(vec![pt(0.02, 0.24), pt(0.33, 0.22)]),
                mk(vec![pt(0.05, 0.48), pt(0.33, 0.46)]),
                mk(vec![pt(0.00, 0.76), pt(0.33, 0.70)]),
                mk(vec![pt(0.40, 0.02), pt(0.36, 0.98)]),
                mk(vec![pt(0.60, 0.26), pt(0.95, 0.24)]),
                mk(vec![pt(0.60, 0.50), pt(0.95, 0.48)]),
                mk(vec![pt(0.84, 0.64), pt(0.86, 0.88)]), // vertical tick instead of 3rd right rung
                mk(vec![pt(0.54, 0.00), pt(0.56, 0.98)]),
            ],
            "missing 3rd right rung must bypass Rule 0a-23",
        );
        assert_same_as_native(
            vec![
                mk(vec![pt(0.08, 0.24), pt(0.33, 0.22)]),
                mk(vec![pt(0.08, 0.48), pt(0.33, 0.46)]),
                mk(vec![pt(0.08, 0.74), pt(0.33, 0.72)]),
                mk(vec![pt(0.04, 0.02), pt(0.04, 0.98)]), // outer-left spine like 门/耳
                mk(vec![pt(0.60, 0.26), pt(0.92, 0.24)]),
                mk(vec![pt(0.60, 0.50), pt(0.92, 0.48)]),
                mk(vec![pt(0.60, 0.74), pt(0.92, 0.72)]),
                mk(vec![pt(0.96, 0.00), pt(0.96, 0.98)]), // outer-right spine like 门/耳
            ],
            "wide outer spines must bypass Rule 0a-23",
        );
        assert_same_as_native(
            vec![
                mk(vec![pt(0.02, 0.24), pt(0.33, 0.22)]),
                mk(vec![pt(0.05, 0.48), pt(0.33, 0.46)]),
                mk(vec![pt(0.00, 0.74), pt(0.33, 0.70)]),
                mk(vec![pt(0.40, 0.00), pt(0.36, 0.98)]), // spans ny=0.00..0.98 -> blocks Rule 3b cut
                mk(vec![pt(0.60, 0.26), pt(0.95, 0.25)]),
                mk(vec![pt(0.60, 0.50), pt(0.95, 0.48)]),
                mk(vec![pt(0.60, 0.74), pt(0.98, 0.72)]),
                mk(vec![pt(0.54, 0.14), pt(0.56, 0.98)]),
                mk(vec![pt(0.94, 0.00), pt(0.98, 0.01)]), // distant stub (>0.10*cw from rs, >0.10*ch from r1)
            ],
            "distant upper-right stub must fail proximity guard and bypass Rule 0a-23",
        );
    }

    #[test]
    fn rule_0a24_mu_and_qie_radical_order_and_guards() {
        let cancel = Cancellation::default();
        let mk_kind = |pts: Vec<Point>, kind: Kind| Stroke {
            pts,
            closed: false,
            kind,
            pressure: Vec::new(),
            color: [0, 0, 0],
            is_dot_dab: false,
            widths: None,
        };
        let mk = |pts: Vec<Point>| mk_kind(pts, Kind::Centerline);
        let run = |strokes: Vec<Stroke>| {
            let mut p = Project {
                width_mm: 60.0,
                height_mm: 60.0,
                strokes,
                blocks: Vec::new(),
                page_meta: None,
            };
            p.arrange(&cancel).unwrap();
            p.strokes
        };
        let pt = |nx: f64, ny: f64| [10.0 + nx * 8.0, 50.0 - ny * 10.0];
        let pts_of =
            |ss: &[Stroke]| -> Vec<Vec<Point>> { ss.iter().map(|s| s.pts.clone()).collect() };
        let assert_same_as_native = |ss: Vec<Stroke>, msg: &str| {
            let native: Vec<Stroke> = ss
                .iter()
                .map(|s| mk_kind(s.pts.clone(), Kind::Native))
                .collect();
            assert_eq!(pts_of(&run(ss)), pts_of(&run(native)), "{msg}");
        };

        // 1. Form A (5-core `目`): scrambled `[ih1, ih2, hz, lv, bot]` -> `[lv, hz, ih1, ih2, bot]`.
        let s_lv = vec![pt(0.14, 0.04), pt(0.14, 0.96)];
        let s_hz = vec![pt(0.20, 0.02), pt(0.86, 0.02), pt(0.86, 0.94)];
        let s_ih1 = vec![pt(0.22, 0.34), pt(0.78, 0.32)];
        let s_ih2 = vec![pt(0.22, 0.64), pt(0.78, 0.62)];
        let s_bot = vec![pt(0.22, 0.95), pt(0.80, 0.93)];
        let mu_in = vec![
            mk(s_ih1.clone()),
            mk(s_ih2.clone()),
            mk(s_hz.clone()),
            mk(s_lv.clone()),
            mk(s_bot.clone()),
        ];
        let mu_nat: Vec<Stroke> = mu_in
            .iter()
            .map(|s| mk_kind(s.pts.clone(), Kind::Native))
            .collect();
        let out_mu = run(mu_in);
        let nat_mu = run(mu_nat);
        assert_eq!(
            pts_of(&out_mu),
            vec![s_lv, s_hz, s_ih1, s_ih2, s_bot],
            "Form A 5-core 目 order"
        );
        assert_ne!(
            pts_of(&out_mu),
            pts_of(&nat_mu),
            "Rule 0a-24 must strictly bypass Kind::Native"
        );

        // 2. Form A (6-stroke `且` with wide base + adjacent micro-stub near `q_bot` left overhang -> `stub_pos == 5`).
        let q_lv = vec![pt(0.22, 0.02), pt(0.22, 0.92)];
        let q_hz = vec![pt(0.26, 0.02), pt(0.80, 0.02), pt(0.80, 0.90)];
        let q_ih1 = vec![pt(0.28, 0.34), pt(0.74, 0.32)];
        let q_ih2 = vec![pt(0.28, 0.62), pt(0.74, 0.60)];
        let q_bot = vec![pt(0.00, 0.98), pt(1.00, 0.96)];
        let q_stub = vec![pt(0.04, 0.92), pt(0.10, 0.94)];
        let qie_out = run(vec![
            mk(q_ih2.clone()),
            mk(q_hz.clone()),
            mk(q_ih1.clone()),
            mk(q_bot.clone()),
            mk(q_stub.clone()),
            mk(q_lv.clone()),
        ]);
        assert_eq!(
            pts_of(&qie_out),
            vec![q_lv, q_hz, q_ih1, q_ih2, q_bot, q_stub],
            "Form A 6-stroke 且 with micro-stub nearest to q_bot inserts at slot 5"
        );

        // 3. Form B (6-core split `横折`): `[lv, tb, rv, ih1, ih2, bot]`.
        let b_lv = vec![pt(0.14, 0.06), pt(0.14, 0.98)];
        let b_tb = vec![pt(0.20, 0.02), pt(0.82, 0.02)];
        let b_rv = vec![pt(0.86, 0.06), pt(0.86, 0.98)];
        let b_ih1 = vec![pt(0.20, 0.34), pt(0.78, 0.33)];
        let b_ih2 = vec![pt(0.20, 0.64), pt(0.78, 0.63)];
        let b_bot = vec![pt(0.20, 0.94), pt(0.78, 0.93)];
        let b_out = run(vec![
            mk(b_tb.clone()),
            mk(b_ih1.clone()),
            mk(b_ih2.clone()),
            mk(b_rv.clone()),
            mk(b_bot.clone()),
            mk(b_lv.clone()),
        ]);
        assert_eq!(
            pts_of(&b_out),
            vec![b_lv, b_tb, b_rv, b_ih1, b_ih2, b_bot],
            "Form B 6-core split 横折 order"
        );

        // 4. Form C (4-core fused `冂` arch): `[arch, ih1, ih2, bot]`.
        let c_arch = vec![
            pt(0.12, 0.94),
            pt(0.12, 0.02),
            pt(0.88, 0.02),
            pt(0.88, 0.94),
        ];
        let c_ih1 = vec![pt(0.20, 0.34), pt(0.78, 0.32)];
        let c_ih2 = vec![pt(0.20, 0.64), pt(0.78, 0.62)];
        let c_bot = vec![pt(0.20, 0.96), pt(0.80, 0.94)];
        let c_out = run(vec![
            mk(c_ih1.clone()),
            mk(c_ih2.clone()),
            mk(c_arch.clone()),
            mk(c_bot.clone()),
        ]);
        assert_eq!(
            pts_of(&c_out),
            vec![c_arch, c_ih1, c_ih2, c_bot],
            "Form C 4-core fused arch order"
        );

        // 5. Form D (4-core single-stroke fused `⊐` `hz_bot`): `[lv, hz_bot, ih1, ih2]`.
        let d_lv = vec![pt(0.10, 0.02), pt(0.10, 0.96)];
        let d_hzb = vec![
            pt(0.16, 0.02),
            pt(0.92, 0.02),
            pt(0.92, 0.94),
            pt(0.18, 0.94),
        ];
        let d_ih1 = vec![pt(0.18, 0.34), pt(0.82, 0.32)];
        let d_ih2 = vec![pt(0.18, 0.64), pt(0.82, 0.62)];
        let d_out = run(vec![
            mk(d_ih1.clone()),
            mk(d_ih2.clone()),
            mk(d_hzb.clone()),
            mk(d_lv.clone()),
        ]);
        assert_eq!(
            pts_of(&d_out),
            vec![d_lv, d_hzb, d_ih1, d_ih2],
            "Form D 4-core single-stroke fused ⊐ order"
        );

        // 6. Negatives: 1-rung `日`-like box, open-bottom 4-core `月`-like lookalike,
        // and distant micro-stub (with `lv` spanning full `y` so `Rule 3b` cannot peel it off).
        assert_same_as_native(
            vec![
                mk(vec![pt(0.00, 0.50), pt(0.86, 0.48)]), // only 1 inner rung (protruding left so lv.left > 0.18*cw skips Rule 0b/0d)
                mk(vec![pt(0.20, 0.02), pt(0.96, 0.02), pt(0.96, 0.96)]),
                mk(vec![pt(0.22, 0.00), pt(0.22, 0.98)]),
                mk(vec![pt(0.18, 0.97), pt(0.90, 0.95)]),
            ],
            "1-rung box must bypass Rule 0a-24",
        );
        assert_same_as_native(
            vec![
                mk(vec![pt(0.18, 0.34), pt(0.82, 0.32)]),
                mk(vec![pt(0.18, 0.64), pt(0.82, 0.62)]),
                mk(vec![pt(0.16, 0.02), pt(0.92, 0.02), pt(0.92, 0.94)]), // open bottom, no return bar
                mk(vec![pt(0.10, 0.04), pt(0.10, 0.96)]),
            ],
            "open-bottom 4-core lookalike must bypass Rule 0a-24",
        );
        assert_same_as_native(
            vec![
                mk(vec![pt(0.18, 0.34), pt(0.68, 0.32)]),
                mk(vec![pt(0.18, 0.64), pt(0.68, 0.62)]),
                mk(vec![pt(0.16, 0.02), pt(0.72, 0.02), pt(0.72, 0.90)]),
                mk(vec![pt(0.10, 0.00), pt(0.10, 0.92)]), // tall left bar blocks Rule 3b cut
                mk(vec![pt(0.00, 0.98), pt(1.00, 0.96)]), // full-width 且 base blocks Rule 1 split
                mk(vec![pt(0.94, 0.00), pt(0.98, 0.01)]), // distant stub (>0.12*cw from hz, >0.10*ch above base)
            ],
            "distant upper-right stub must fail proximity guard and bypass Rule 0a-24",
        );
    }

    #[test]
    fn rule_0a25_ri_and_bai_radical_order_and_guards() {
        let cancel = Cancellation::default();
        let mk_kind = |pts: Vec<Point>, kind: Kind| Stroke {
            pts,
            closed: false,
            kind,
            pressure: Vec::new(),
            color: [0, 0, 0],
            is_dot_dab: false,
            widths: None,
        };
        let mk = |pts: Vec<Point>| mk_kind(pts, Kind::Centerline);
        let run = |strokes: Vec<Stroke>| {
            let mut p = Project {
                width_mm: 60.0,
                height_mm: 60.0,
                strokes,
                blocks: Vec::new(),
                page_meta: None,
            };
            p.arrange(&cancel).unwrap();
            p.strokes
        };
        let pt = |nx: f64, ny: f64| [10.0 + nx * 8.0, 50.0 - ny * 10.0];
        let pt_narrow = |nx: f64, ny: f64| [10.0 + nx * 2.4, 50.0 - ny * 5.4];
        let pt_squat = |nx: f64, ny: f64| [10.0 + nx * 8.0, 50.0 - ny * 5.2];
        let pts_of =
            |ss: &[Stroke]| -> Vec<Vec<Point>> { ss.iter().map(|s| s.pts.clone()).collect() };
        let assert_same_as_native = |ss: Vec<Stroke>, msg: &str| {
            let native: Vec<Stroke> = ss
                .iter()
                .map(|s| mk_kind(s.pts.clone(), Kind::Native))
                .collect();
            assert_eq!(pts_of(&run(ss)), pts_of(&run(native)), "{msg}");
        };

        // 1. Form A (narrow 4-core `日字旁`, cw=1.968 < 2.0 so Rule 0b skips Native,
        // horizontal gap=0.24mm stays in (0.205, 0.3046) so groups() keeps 4 batches
        // while CharCell joins them into 1 cell):
        // `[ih, bot, hz, lv]` -> `[lv, hz, ih, bot]` + strict Native bypass.
        let s_lv = vec![pt_narrow(0.10, 0.05), pt_narrow(0.10, 0.93)];
        let s_hz = vec![
            pt_narrow(0.20, 0.02),
            pt_narrow(0.92, 0.02),
            pt_narrow(0.92, 0.92),
        ];
        let s_ih = vec![pt_narrow(0.22, 0.50), pt_narrow(0.78, 0.48)];
        let s_bot = vec![pt_narrow(0.22, 0.96), pt_narrow(0.78, 0.94)];
        let ri_in = vec![
            mk(s_ih.clone()),
            mk(s_bot.clone()),
            mk(s_hz.clone()),
            mk(s_lv.clone()),
        ];
        let ri_nat: Vec<Stroke> = ri_in
            .iter()
            .map(|s| mk_kind(s.pts.clone(), Kind::Native))
            .collect();
        let out_ri = run(ri_in);
        let nat_ri = run(ri_nat);
        assert_eq!(
            pts_of(&out_ri),
            vec![s_lv, s_hz, s_ih, s_bot],
            "Form A 4-core 日 order"
        );
        assert_ne!(
            pts_of(&out_ri),
            pts_of(&nat_ri),
            "Rule 0a-25 must strictly bypass Kind::Native"
        );

        // 2. Form B (5-core split `横折`): `[tb, ih, rv, bot, lv]` -> `[lv, tb, rv, ih, bot]`.
        let b_lv = vec![pt(0.14, 0.06), pt(0.14, 0.98)];
        let b_tb = vec![pt(0.20, 0.02), pt(0.82, 0.02)];
        let b_rv = vec![pt(0.86, 0.06), pt(0.86, 0.98)];
        let b_ih = vec![pt(0.20, 0.50), pt(0.78, 0.49)];
        let b_bot = vec![pt(0.20, 0.94), pt(0.78, 0.93)];
        let b_out = run(vec![
            mk(b_tb.clone()),
            mk(b_ih.clone()),
            mk(b_rv.clone()),
            mk(b_bot.clone()),
            mk(b_lv.clone()),
        ]);
        assert_eq!(
            pts_of(&b_out),
            vec![b_lv, b_tb, b_rv, b_ih, b_bot],
            "Form B 5-core split 横折 order"
        );

        // 3. Form C (3-core fused `冂` arch): `[ih, arch, bot]` -> `[arch, ih, bot]`.
        let c_arch = vec![
            pt(0.12, 0.94),
            pt(0.12, 0.02),
            pt(0.88, 0.02),
            pt(0.88, 0.94),
        ];
        let c_ih = vec![pt(0.20, 0.50), pt(0.78, 0.48)];
        let c_bot = vec![pt(0.20, 0.96), pt(0.80, 0.94)];
        let c_out = run(vec![
            mk(c_ih.clone()),
            mk(c_arch.clone()),
            mk(c_bot.clone()),
        ]);
        assert_eq!(
            pts_of(&c_out),
            vec![c_arch, c_ih, c_bot],
            "Form C 3-core fused arch order"
        );

        // 4. Form D (3-core single-stroke fused `⊐` + adjacent micro-stub): `[ih, hzb, stub, lv]` -> `[lv, hzb, stub, ih]`.
        let d_lv = vec![pt(0.13, 0.04), pt(0.13, 0.94)];
        let d_hzb = vec![
            pt(0.18, 0.02),
            pt(0.90, 0.02),
            pt(0.90, 0.94),
            pt(0.20, 0.94),
        ];
        let d_ih = vec![pt(0.20, 0.50), pt(0.82, 0.48)];
        let d_stub = vec![pt(0.94, 0.92), pt(1.00, 0.96)];
        let d_out = run(vec![
            mk(d_ih.clone()),
            mk(d_hzb.clone()),
            mk(d_stub.clone()),
            mk(d_lv.clone()),
        ]);
        assert_eq!(
            pts_of(&d_out),
            vec![d_lv, d_hzb, d_stub, d_ih],
            "Form D 3-core fused ⊐ with adjacent micro-stub inserts stub after hzb"
        );

        // 5. `白` with separate short top `撇` + Form A `日` box.
        let w_tp = vec![pt(0.48, 0.00), pt(0.28, 0.24)];
        let w_lv = vec![pt(0.12, 0.28), pt(0.12, 0.98)];
        let w_hz = vec![pt(0.18, 0.26), pt(0.88, 0.26), pt(0.88, 0.95)];
        let w_ih = vec![pt(0.20, 0.61), pt(0.82, 0.59)];
        let w_bot = vec![pt(0.20, 0.96), pt(0.82, 0.94)];
        let w_out = run(vec![
            mk(w_hz.clone()),
            mk(w_ih.clone()),
            mk(w_tp.clone()),
            mk(w_lv.clone()),
            mk(w_bot.clone()),
        ]);
        assert_eq!(
            pts_of(&w_out),
            vec![w_tp, w_lv, w_hz, w_ih, w_bot],
            "白 with separate top_pie + Form A box order"
        );

        // 6. `白` with fused `pie_lv` + Form D `⊐`.
        let p_lv = vec![pt(0.46, 0.00), pt(0.14, 0.52), pt(0.18, 0.96)];
        let p_hzb = vec![
            pt(0.24, 0.26),
            pt(0.90, 0.26),
            pt(0.90, 0.94),
            pt(0.24, 0.94),
        ];
        let p_ih = vec![pt(0.24, 0.60), pt(0.82, 0.58)];
        let p_out = run(vec![mk(p_ih.clone()), mk(p_hzb.clone()), mk(p_lv.clone())]);
        assert_eq!(
            pts_of(&p_out),
            vec![p_lv, p_hzb, p_ih],
            "白 with fused pie_lv + Form D ⊐ order"
        );

        // 7. Squat `日字头` (ch / cw ≈ 0.88: cw=5.560, ch=4.888).
        let q_lv = vec![pt_squat(0.165, 0.04), pt_squat(0.165, 0.96)];
        let q_hz = vec![
            pt_squat(0.20, 0.02),
            pt_squat(0.86, 0.02),
            pt_squat(0.86, 0.94),
        ];
        let q_ih = vec![pt_squat(0.22, 0.50), pt_squat(0.78, 0.48)];
        let q_bot = vec![pt_squat(0.22, 0.95), pt_squat(0.80, 0.93)];
        let q_out = run(vec![
            mk(q_ih.clone()),
            mk(q_bot.clone()),
            mk(q_hz.clone()),
            mk(q_lv.clone()),
        ]);
        assert_eq!(
            pts_of(&q_out),
            vec![q_lv, q_hz, q_ih, q_bot],
            "Squat 日字头 (ch/cw ≈ 0.88) Form A order"
        );

        // 8. Negatives: 2-rung `目`-like box (protruding left rung blocks Rule 0a-24/0b/0d),
        // `田`-like box with interior vertical stem, open-bottom 3-stroke lookalike,
        // and distant micro-stub (full-span `lv`/`bot` prevent Rule 1/3b splits).
        assert_same_as_native(
            vec![
                mk(vec![pt(0.00, 0.36), pt(0.82, 0.34)]),
                mk(vec![pt(0.02, 0.64), pt(0.82, 0.62)]),
                mk(vec![pt(0.20, 0.02), pt(0.94, 0.02), pt(0.94, 0.96)]),
                mk(vec![pt(0.22, 0.00), pt(0.22, 0.98)]),
                mk(vec![pt(0.20, 0.96), pt(0.88, 0.94)]),
            ],
            "2-rung box must bypass Rule 0a-25",
        );
        assert_same_as_native(
            vec![
                mk(vec![pt(0.50, 0.08), pt(0.50, 0.90)]), // interior vertical stem (田-like)
                mk(vec![pt(0.02, 0.50), pt(0.88, 0.48)]),
                mk(vec![pt(0.20, 0.02), pt(0.94, 0.02), pt(0.94, 0.96)]),
                mk(vec![pt(0.18, 0.00), pt(0.18, 0.98)]),
                mk(vec![pt(0.18, 0.96), pt(0.88, 0.94)]),
            ],
            "田-like box with interior vertical stem must bypass Rule 0a-25",
        );
        assert_same_as_native(
            vec![
                mk(vec![pt(0.04, 0.50), pt(0.84, 0.48)]),
                mk(vec![pt(0.20, 0.02), pt(0.94, 0.02), pt(0.94, 0.94)]), // open bottom
                mk(vec![pt(0.18, 0.00), pt(0.18, 0.98)]),
            ],
            "open-bottom 3-stroke lookalike must bypass Rule 0a-25",
        );
        // Distant vs near micro-stub directly isolates Rule 0a-25's `stub_ok` proximity guard
        // without interference from Rule 3a peeling a wide bottom bar or Rule 1 splitting side dots.
        let base_ri_with_stub = |st_pts: Vec<Point>| {
            let ss = vec![
                mk(vec![pt(0.18, 0.50), pt(0.68, 0.48)]),
                mk(vec![pt(0.16, 0.02), pt(0.72, 0.02), pt(0.72, 0.90)]),
                mk(vec![pt(0.10, 0.04), pt(0.10, 0.94)]),
                mk(vec![pt(0.18, 0.95), pt(0.68, 0.93)]),
                mk(st_pts),
            ];
            let batches: Vec<BatchBox> = (0..ss.len())
                .map(|i| BatchBox::from_group(vec![i], &ss, 60.0, 60.0))
                .collect();
            (ss, batches)
        };
        let (near_ss, near_batches) = base_ri_with_stub(vec![pt(0.78, 0.00), pt(0.84, 0.02)]);
        assert!(
            try_rule_0a25_ri_bai(&near_batches, &near_ss, 60.0, 0).is_some(),
            "near upper-right stub (dx=0.06 <= 0.10*cw) must match Rule 0a-25"
        );
        let (far_ss, far_batches) = base_ri_with_stub(vec![pt(0.94, 0.00), pt(0.98, 0.01)]);
        assert!(
            try_rule_0a25_ri_bai(&far_batches, &far_ss, 60.0, 0).is_none(),
            "distant upper-right stub (dx=0.22 > 0.10*cw) must fail proximity guard and bypass Rule 0a-25"
        );
    }

    #[test]
    fn rule_0a26_zhi_radical_order_and_guards() {
        let cancel = Cancellation::default();
        let mk_kind = |pts: Vec<Point>, kind: Kind| Stroke {
            pts,
            closed: false,
            kind,
            pressure: Vec::new(),
            color: [0, 0, 0],
            is_dot_dab: false,
            widths: None,
        };
        let mk = |pts: Vec<Point>| mk_kind(pts, Kind::Centerline);
        let run = |strokes: Vec<Stroke>| {
            let mut p = Project {
                width_mm: 60.0,
                height_mm: 60.0,
                strokes,
                blocks: Vec::new(),
                page_meta: None,
            };
            p.arrange(&cancel).unwrap();
            p.strokes
        };
        let pt = |nx: f64, ny: f64| [10.0 + nx * 8.0, 50.0 - ny * 8.0];
        let pts_of =
            |ss: &[Stroke]| -> Vec<Vec<Point>> { ss.iter().map(|s| s.pts.clone()).collect() };
        let assert_same_as_native = |ss: Vec<Stroke>, msg: &str| {
            let native: Vec<Stroke> = ss
                .iter()
                .map(|s| mk_kind(s.pts.clone(), Kind::Native))
                .collect();
            assert_eq!(pts_of(&run(ss)), pts_of(&run(native)), "{msg}");
        };

        // 1. Form A `止` (`[stem, rb, lv, bot]`) + strict `Kind::Native` bypass on identical geometry.
        let z_stem = vec![pt(0.50, 0.04), pt(0.50, 0.94)];
        let z_rb = vec![pt(0.52, 0.44), pt(0.84, 0.44)];
        let z_lv = vec![pt(0.20, 0.36), pt(0.20, 0.94)];
        let z_bot = vec![pt(0.06, 0.95), pt(0.96, 0.95)];
        let z_raw = vec![z_lv.clone(), z_rb.clone(), z_stem.clone(), z_bot.clone()];
        let z_out = run(z_raw.iter().cloned().map(mk).collect());
        let z_nat = run(z_raw
            .into_iter()
            .map(|p| mk_kind(p, Kind::Native))
            .collect());
        assert_eq!(
            pts_of(&z_out),
            vec![z_stem, z_rb, z_lv, z_bot],
            "Form A 止 must emit [stem, rb, lv, bot]"
        );
        assert_ne!(
            pts_of(&z_out),
            pts_of(&z_nat),
            "Kind::Native must bypass Rule 0a-26 on identical 止 geometry"
        );

        // 2. Form A `止字旁` with upward-right `提` + adjacent micro-stub (`5` batches).
        let t_stem = vec![pt(0.46, 0.04), pt(0.46, 0.80)];
        let t_rb = vec![pt(0.48, 0.42), pt(0.78, 0.42)];
        let t_lv = vec![pt(0.18, 0.34), pt(0.18, 0.88)];
        let t_bot = vec![pt(0.04, 0.96), pt(0.94, 0.78)];
        let t_stub = vec![pt(0.50, 0.02), pt(0.56, 0.05)];
        let t_out = run(vec![
            mk(t_lv.clone()),
            mk(t_rb.clone()),
            mk(t_stub.clone()),
            mk(t_stem.clone()),
            mk(t_bot.clone()),
        ]);
        let t_pts = pts_of(&t_out);
        assert_eq!(
            t_pts.iter().position(|p| p == &t_stub),
            Some(1),
            "Form A 止字旁 micro-stub must be inserted immediately after nearest core t_stem (slot 1)"
        );
        let t_core: Vec<Vec<Point>> = t_pts.into_iter().filter(|p| p != &t_stub).collect();
        assert_eq!(
            t_core,
            vec![t_stem, t_rb, t_lv, t_bot],
            "Form A 止字旁 with 提 and micro-stub must keep [stem, rb, lv, bot]"
        );

        // 3. Form A `龰` (`足` lower component: `[stem, rb, pie, na]`).
        let a_stem = vec![pt(0.52, 0.04), pt(0.52, 0.80)];
        let a_rb = vec![pt(0.54, 0.40), pt(0.84, 0.40)];
        let a_pie = vec![pt(0.32, 0.34), pt(0.06, 0.96)];
        let a_na = vec![pt(0.26, 0.72), pt(0.96, 0.94)];
        let a_out = run(vec![
            mk(a_pie.clone()),
            mk(a_rb.clone()),
            mk(a_stem.clone()),
            mk(a_na.clone()),
        ]);
        assert_eq!(
            pts_of(&a_out),
            vec![a_stem, a_rb, a_pie, a_na],
            "Form A 龰 must emit [stem, rb, pie, na]"
        );

        // 4. Form B `正` (`[tb, stem, rb, lv, bot]`).
        let p_tb = vec![pt(0.10, 0.06), pt(0.90, 0.06)];
        let p_stem = vec![pt(0.50, 0.08), pt(0.50, 0.92)];
        let p_rb = vec![pt(0.52, 0.48), pt(0.84, 0.48)];
        let p_lv = vec![pt(0.20, 0.38), pt(0.20, 0.92)];
        let p_bot = vec![pt(0.06, 0.95), pt(0.96, 0.95)];
        let p_out = run(vec![
            mk(p_tb.clone()),
            mk(p_lv.clone()),
            mk(p_rb.clone()),
            mk(p_stem.clone()),
            mk(p_bot.clone()),
        ]);
        assert_eq!(
            pts_of(&p_out),
            vec![p_tb, p_stem, p_rb, p_lv, p_bot],
            "Form B 正 must emit [tb, stem, rb, lv, bot]"
        );

        // 5. Form B `疋` (`是`/`定` lower component: `[tb, stem, rb, pie, na]`).
        let s_tb = vec![pt(0.10, 0.06), pt(0.90, 0.06)];
        let s_stem = vec![pt(0.52, 0.08), pt(0.52, 0.78)];
        let s_rb = vec![pt(0.54, 0.40), pt(0.84, 0.40)];
        let s_pie = vec![pt(0.32, 0.34), pt(0.06, 0.96)];
        let s_na = vec![pt(0.24, 0.70), pt(0.96, 0.94)];
        let s_out = run(vec![
            mk(s_tb.clone()),
            mk(s_pie.clone()),
            mk(s_rb.clone()),
            mk(s_stem.clone()),
            mk(s_na.clone()),
        ]);
        assert_eq!(
            pts_of(&s_out),
            vec![s_tb, s_stem, s_rb, s_pie, s_na],
            "Form B 疋 must emit [tb, stem, rb, pie, na]"
        );

        // 6. Negatives: `王`-like crossing middle bar, `占`-like `卜` above lower `lv`,
        // and `木`-like stem piercing below `捺`.
        assert_same_as_native(
            vec![
                mk(vec![pt(0.16, 0.06), pt(0.84, 0.06)]),
                mk(vec![pt(0.18, 0.48), pt(0.82, 0.48)]),
                mk(vec![pt(0.50, 0.06), pt(0.50, 0.94)]),
                mk(vec![pt(0.06, 0.95), pt(0.94, 0.95)]),
            ],
            "王-like crossing middle bar must bypass Rule 0a-26",
        );
        let zhan_ss = vec![
            mk(vec![pt(0.50, 0.04), pt(0.50, 0.46)]),
            mk(vec![pt(0.52, 0.24), pt(0.84, 0.24)]),
            mk(vec![pt(0.18, 0.58), pt(0.18, 0.94)]),
            mk(vec![pt(0.08, 0.95), pt(0.92, 0.95)]),
        ];
        let zhan_batches: Vec<BatchBox> = (0..zhan_ss.len())
            .map(|i| BatchBox::from_group(vec![i], &zhan_ss, 60.0, 60.0))
            .collect();
        assert!(
            try_rule_0a26_zhi(&zhan_batches, &zhan_ss, 60.0, 0).is_none(),
            "占-like 卜 above lower lv must bypass Rule 0a-26"
        );
        assert_same_as_native(
            vec![
                mk(vec![pt(0.50, 0.04), pt(0.50, 0.98)]),
                mk(vec![pt(0.52, 0.42), pt(0.84, 0.42)]),
                mk(vec![pt(0.32, 0.34), pt(0.06, 0.94)]),
                mk(vec![pt(0.24, 0.62), pt(0.96, 0.84)]),
            ],
            "stem piercing below 捺 must bypass Rule 0a-26",
        );

        // 7. Direct isolated near/far stub proximity pair next to `rb` right tip (0.76, 0.44).
        let base_zhi_with_stub = |st_pts: Vec<Point>| {
            let ss = vec![
                mk(vec![pt(0.20, 0.36), pt(0.20, 0.94)]),
                mk(vec![pt(0.52, 0.44), pt(0.76, 0.44)]),
                mk(vec![pt(0.50, 0.04), pt(0.50, 0.94)]),
                mk(vec![pt(0.06, 0.95), pt(0.78, 0.95)]),
                mk(st_pts),
            ];
            let batches: Vec<BatchBox> = (0..ss.len())
                .map(|i| BatchBox::from_group(vec![i], &ss, 60.0, 60.0))
                .collect();
            (ss, batches)
        };
        let (near_ss, near_batches) = base_zhi_with_stub(vec![pt(0.81, 0.43), pt(0.86, 0.46)]);
        assert!(
            try_rule_0a26_zhi(&near_batches, &near_ss, 60.0, 0).is_some(),
            "near stub next to rb tip (dx=0.0625*cw <= 0.10*cw) must match Rule 0a-26"
        );
        let (far_ss, far_batches) = base_zhi_with_stub(vec![pt(0.92, 0.43), pt(0.97, 0.46)]);
        assert!(
            try_rule_0a26_zhi(&far_batches, &far_ss, 60.0, 0).is_none(),
            "distant stub past rb tip (dx=0.1758*cw > 0.10*cw) must fail proximity guard and bypass Rule 0a-26"
        );
    }

    #[test]
    fn rule_0a27_tian_radical_order_and_guards() {
        let cancel = Cancellation::default();
        let mk_kind = |pts: Vec<Point>, kind: Kind| Stroke {
            pts,
            closed: false,
            kind,
            pressure: Vec::new(),
            color: [0, 0, 0],
            is_dot_dab: false,
            widths: None,
        };
        let mk = |pts: Vec<Point>| mk_kind(pts, Kind::Centerline);
        let run = |strokes: Vec<Stroke>| {
            let mut p = Project {
                width_mm: 60.0,
                height_mm: 60.0,
                strokes,
                blocks: Vec::new(),
                page_meta: None,
            };
            p.arrange(&cancel).unwrap();
            p.strokes
        };
        let pt = |nx: f64, ny: f64| [10.0 + nx * 8.0, 50.0 - ny * 8.0];
        let pts_of =
            |ss: &[Stroke]| -> Vec<Vec<Point>> { ss.iter().map(|s| s.pts.clone()).collect() };
        let to_batches = |ss: &[Stroke]| -> Vec<BatchBox> {
            (0..ss.len())
                .map(|i| BatchBox::from_group(vec![i], ss, 60.0, 60.0))
                .collect()
        };

        // 1. Form A `田` / `由` (`!prot_bot`): `[lv, hz, ih, iv, bot]` + strict `Kind::Native` bypass.
        // Keep stroke endpoints >= 0.04 apart (`0.32 mm > 0.205 mm`) so `groups()` leaves 5 separate batches.
        let t_lv = vec![pt(0.06, 0.14), pt(0.06, 0.90)];
        let t_hz = vec![pt(0.12, 0.08), pt(0.92, 0.08), pt(0.92, 0.86)];
        let t_ih = vec![pt(0.16, 0.50), pt(0.84, 0.50)];
        let t_iv = vec![pt(0.50, 0.16), pt(0.50, 0.82)];
        let t_bot = vec![pt(0.14, 0.94), pt(0.86, 0.94)];
        let t_raw = vec![
            t_hz.clone(),
            t_bot.clone(),
            t_ih.clone(),
            t_iv.clone(),
            t_lv.clone(),
        ];
        let t_out = run(t_raw.iter().cloned().map(mk).collect());
        let t_nat_ss: Vec<Stroke> = t_raw
            .into_iter()
            .map(|p| mk_kind(p, Kind::Native))
            .collect();
        assert_eq!(
            pts_of(&t_out),
            vec![t_lv, t_hz, t_ih, t_iv, t_bot],
            "Form A 田/由 must emit [lv, hz, ih, iv, bot]"
        );
        assert!(
            try_rule_0a27_tian(&to_batches(&t_nat_ss), &t_nat_ss, 60.0, 0).is_none(),
            "Kind::Native must bypass try_rule_0a27_tian on identical 田 geometry"
        );

        // 2. Form A `甲` / `申` (`prot_bot`) + direct `Kind::Native` bypass + adjacent micro-stub near `hz` upper-right corner.
        let j_lv = vec![pt(0.06, 0.12), pt(0.06, 0.56)];
        let j_hz = vec![pt(0.12, 0.06), pt(0.90, 0.06), pt(0.90, 0.54)];
        let j_ih = vec![pt(0.16, 0.31), pt(0.82, 0.31)];
        let j_bot = vec![pt(0.12, 0.60), pt(0.86, 0.60)];
        let j_iv = vec![pt(0.50, 0.12), pt(0.50, 0.98)];
        let j_core_raw = vec![
            j_hz.clone(),
            j_bot.clone(),
            j_iv.clone(),
            j_ih.clone(),
            j_lv.clone(),
        ];
        let j_core_out = run(j_core_raw.iter().cloned().map(mk).collect());
        let j_nat_ss: Vec<Stroke> = j_core_raw
            .into_iter()
            .map(|p| mk_kind(p, Kind::Native))
            .collect();
        assert_eq!(
            pts_of(&j_core_out),
            vec![
                j_lv.clone(),
                j_hz.clone(),
                j_ih.clone(),
                j_bot.clone(),
                j_iv.clone()
            ],
            "Form A 甲/申 (protruding iv) must emit [lv, hz, ih, bot, iv]"
        );
        assert!(
            try_rule_0a27_tian(&to_batches(&j_nat_ss), &j_nat_ss, 60.0, 0).is_none(),
            "Kind::Native must bypass try_rule_0a27_tian on identical 甲 geometry"
        );
        let j_stub = vec![pt(0.95, 0.04), pt(1.00, 0.07)];
        let j_out = run(vec![
            mk(j_hz.clone()),
            mk(j_bot.clone()),
            mk(j_stub.clone()),
            mk(j_iv.clone()),
            mk(j_ih.clone()),
            mk(j_lv.clone()),
        ]);
        let j_pts = pts_of(&j_out);
        assert_eq!(
            j_pts.iter().position(|p| p == &j_stub),
            Some(2),
            "Form A 甲 micro-stub near hz upper-right corner must be inserted at slot 2 (right after hz)"
        );
        let j_core: Vec<Vec<Point>> = j_pts.into_iter().filter(|p| p != &j_stub).collect();
        assert_eq!(
            j_core,
            vec![j_lv, j_hz, j_ih, j_bot, j_iv],
            "Form A 甲/申 (with micro-stub) must keep [lv, hz, ih, bot, iv]"
        );

        // 3. Form B (`lv` + fused `hz_bot`): `[lv, hz_bot, ih, iv]` + end-to-end `Kind::Native` bypass.
        // `b_ih` starts at x=0.07 so `emit_cell_flat` penalizes `b_lv` with `cross_pen` on Native while
        // `Rule 0a-27` emits `b_lv` first on Centerline.
        let b_lv = vec![pt(0.06, 0.14), pt(0.06, 0.90)];
        let b_hzb = vec![
            pt(0.12, 0.08),
            pt(0.94, 0.08),
            pt(0.94, 0.92),
            pt(0.50, 0.92),
            pt(0.14, 0.92),
        ];
        let b_ih = vec![pt(0.07, 0.50), pt(0.84, 0.50)];
        let b_iv = vec![pt(0.50, 0.16), pt(0.50, 0.84)];
        let b_raw = vec![b_hzb.clone(), b_ih.clone(), b_iv.clone(), b_lv.clone()];
        let b_out = run(b_raw.iter().cloned().map(mk).collect());
        let b_nat = run(b_raw
            .into_iter()
            .map(|p| mk_kind(p, Kind::Native))
            .collect());
        assert_eq!(
            pts_of(&b_out),
            vec![b_lv, b_hzb, b_ih, b_iv],
            "Form B (fused hz_bot) must emit [lv, hz_bot, ih, iv]"
        );
        assert_ne!(
            pts_of(&b_out),
            pts_of(&b_nat),
            "Kind::Native must bypass Rule 0a-27 end-to-end on identical Form B geometry"
        );

        // 4. Form C (fused `arch` = `lv+hz` + `bot`): both `!prot_bot` and `prot_bot`.
        let c1_arch = vec![
            pt(0.08, 0.88),
            pt(0.08, 0.50),
            pt(0.08, 0.08),
            pt(0.92, 0.08),
            pt(0.92, 0.86),
        ];
        let c1_bot = vec![pt(0.16, 0.94), pt(0.84, 0.94)];
        let c1_ih = vec![pt(0.18, 0.50), pt(0.82, 0.50)];
        let c1_iv = vec![pt(0.50, 0.16), pt(0.50, 0.88)];
        let c1_out = run(vec![
            mk(c1_bot.clone()),
            mk(c1_iv.clone()),
            mk(c1_ih.clone()),
            mk(c1_arch.clone()),
        ]);
        assert_eq!(
            pts_of(&c1_out),
            vec![c1_arch, c1_ih, c1_iv, c1_bot],
            "Form C (!prot_bot) must emit [arch, ih, iv, bot]"
        );

        let c2_arch = vec![
            pt(0.08, 0.54),
            pt(0.08, 0.30),
            pt(0.08, 0.06),
            pt(0.92, 0.06),
            pt(0.92, 0.54),
        ];
        let c2_bot = vec![pt(0.14, 0.60), pt(0.86, 0.60)];
        let c2_ih = vec![pt(0.18, 0.31), pt(0.82, 0.31)];
        let c2_iv = vec![pt(0.50, 0.12), pt(0.50, 0.98)];
        let c2_out = run(vec![
            mk(c2_iv.clone()),
            mk(c2_bot.clone()),
            mk(c2_ih.clone()),
            mk(c2_arch.clone()),
        ]);
        assert_eq!(
            pts_of(&c2_out),
            vec![c2_arch, c2_ih, c2_bot, c2_iv],
            "Form C (prot_bot) must emit [arch, ih, bot, iv]"
        );

        // 5. Form E (single fused closed `frame`): `[frame, ih, iv]`.
        let e_frame = vec![
            pt(0.08, 0.08),
            pt(0.92, 0.08),
            pt(0.92, 0.92),
            pt(0.50, 0.92),
            pt(0.08, 0.92),
            pt(0.08, 0.50),
            pt(0.08, 0.10),
        ];
        let e_ih = vec![pt(0.18, 0.50), pt(0.82, 0.50)];
        let e_iv = vec![pt(0.50, 0.16), pt(0.50, 0.84)];
        let e_out = run(vec![
            mk(e_iv.clone()),
            mk(e_ih.clone()),
            mk(e_frame.clone()),
        ]);
        assert_eq!(
            pts_of(&e_out),
            vec![e_frame, e_ih, e_iv],
            "Form E (closed frame) must emit [frame, ih, iv]"
        );

        // 6. Negatives isolated directly on `try_rule_0a27_tian`.
        let ri_ss = vec![
            mk(vec![pt(0.10, 0.08), pt(0.10, 0.92)]),
            mk(vec![pt(0.16, 0.08), pt(0.90, 0.08), pt(0.90, 0.88)]),
            mk(vec![pt(0.18, 0.50), pt(0.82, 0.50)]),
            mk(vec![pt(0.16, 0.94), pt(0.86, 0.94)]),
        ];
        assert!(
            try_rule_0a27_tian(&to_batches(&ri_ss), &ri_ss, 60.0, 0).is_none(),
            "日-like 1-rung box without iv must bypass Rule 0a-27"
        );

        let mu_ss = vec![
            mk(vec![pt(0.10, 0.08), pt(0.10, 0.92)]),
            mk(vec![pt(0.16, 0.08), pt(0.90, 0.08), pt(0.90, 0.88)]),
            mk(vec![pt(0.18, 0.36), pt(0.82, 0.36)]),
            mk(vec![pt(0.18, 0.64), pt(0.82, 0.64)]),
            mk(vec![pt(0.16, 0.94), pt(0.86, 0.94)]),
        ];
        assert!(
            try_rule_0a27_tian(&to_batches(&mu_ss), &mu_ss, 60.0, 0).is_none(),
            "目-like 2-rung box without iv must bypass Rule 0a-27"
        );

        let wang_ss = vec![
            mk(vec![pt(0.14, 0.08), pt(0.86, 0.08)]),
            mk(vec![pt(0.18, 0.50), pt(0.82, 0.50)]),
            mk(vec![pt(0.50, 0.10), pt(0.50, 0.92)]),
            mk(vec![pt(0.06, 0.94), pt(0.94, 0.94)]),
        ];
        assert!(
            try_rule_0a27_tian(&to_batches(&wang_ss), &wang_ss, 60.0, 0).is_none(),
            "王-like open cross must bypass Rule 0a-27"
        );

        // Form D (`lv_bot` fused + separate `hz`): intentionally rejected so `bot` never precedes `hz`.
        let form_d_ss = vec![
            mk(vec![
                pt(0.08, 0.12),
                pt(0.08, 0.50),
                pt(0.08, 0.92),
                pt(0.50, 0.92),
                pt(0.88, 0.92),
            ]),
            mk(vec![pt(0.14, 0.08), pt(0.92, 0.08), pt(0.92, 0.86)]),
            mk(vec![pt(0.16, 0.50), pt(0.84, 0.50)]),
            mk(vec![pt(0.50, 0.16), pt(0.50, 0.84)]),
        ];
        assert!(
            try_rule_0a27_tian(&to_batches(&form_d_ss), &form_d_ss, 60.0, 0).is_none(),
            "Form D (fused lv_bot + hz) must bypass Rule 0a-27 so bot never precedes hz"
        );

        // 7. Isolated near vs far micro-stub proximity pair next to `hz` right edge (x = 0.78).
        let base_tian_with_stub = |st_pts: Vec<Point>| {
            let ss = vec![
                mk(vec![pt(0.06, 0.14), pt(0.06, 0.90)]),
                mk(vec![pt(0.12, 0.08), pt(0.78, 0.08), pt(0.78, 0.86)]),
                mk(vec![pt(0.16, 0.50), pt(0.72, 0.50)]),
                mk(vec![pt(0.42, 0.16), pt(0.42, 0.88)]),
                mk(vec![pt(0.14, 0.94), pt(0.76, 0.94)]),
                mk(st_pts),
            ];
            let bs = to_batches(&ss);
            (ss, bs)
        };
        let (near_ss, near_bs) = base_tian_with_stub(vec![pt(0.84, 0.06), pt(0.89, 0.09)]);
        assert!(
            try_rule_0a27_tian(&near_bs, &near_ss, 60.0, 0).is_some(),
            "near upper-right stub (dx <= 0.10*cw) must match Rule 0a-27"
        );
        let (far_ss, far_bs) = base_tian_with_stub(vec![pt(0.91, 0.06), pt(0.96, 0.09)]);
        assert!(
            try_rule_0a27_tian(&far_bs, &far_ss, 60.0, 0).is_none(),
            "distant upper-right stub (dx > 0.10*cw) must fail proximity guard and bypass Rule 0a-27"
        );
    }

    #[test]
    fn rule_0a28_zhui_radical_order_and_guards() {
        let cancel = Cancellation::default();
        let mk_kind = |pts: Vec<Point>, kind: Kind| Stroke {
            pts,
            closed: false,
            kind,
            pressure: Vec::new(),
            color: [0, 0, 0],
            is_dot_dab: false,
            widths: None,
        };
        let mk = |pts: Vec<Point>| mk_kind(pts, Kind::Centerline);
        let run = |strokes: Vec<Stroke>| {
            let mut p = Project {
                width_mm: 60.0,
                height_mm: 60.0,
                strokes,
                blocks: Vec::new(),
                page_meta: None,
            };
            p.arrange(&cancel).unwrap();
            p.strokes
        };
        let pt = |nx: f64, ny: f64| [10.0 + nx * 8.0, 50.0 - ny * 8.0];
        let pts_of =
            |ss: &[Stroke]| -> Vec<Vec<Point>> { ss.iter().map(|s| s.pts.clone()).collect() };
        let to_batches = |ss: &[Stroke]| -> Vec<BatchBox> {
            (0..ss.len())
                .map(|i| BatchBox::from_group(vec![i], ss, 60.0, 60.0))
                .collect()
        };

        // 1. Form A (7 cores, `td` fused into top of `cv`): `[lp, lv, h1, h2, h3, cv, h4]`
        // + strict end-to-end `Kind::Native` bypass (`h1..h4` start at x=0.16 left of `lv` at 0.20,
        // preventing `Rule 1` L/R splitting so `emit_cell_flat` applies `cross_pen` and defers `lv` on Native).
        let a_lp = vec![pt(0.28, 0.02), pt(0.00, 0.56)];
        let a_lv = vec![pt(0.20, 0.34), pt(0.20, 1.00)];
        let a_h1 = vec![pt(0.16, 0.22), pt(0.88, 0.22)];
        let a_h2 = vec![pt(0.16, 0.44), pt(0.86, 0.44)];
        let a_h3 = vec![pt(0.16, 0.64), pt(0.88, 0.64)];
        let a_cv = vec![pt(0.56, 0.00), pt(0.56, 0.82)];
        let a_h4 = vec![pt(0.16, 0.86), pt(1.00, 0.86)];
        let a_raw = vec![
            a_h1.clone(),
            a_lp.clone(),
            a_h2.clone(),
            a_h3.clone(),
            a_cv.clone(),
            a_h4.clone(),
            a_lv.clone(),
        ];
        let a_out = run(a_raw.iter().cloned().map(mk).collect());
        let a_nat_ss: Vec<Stroke> = a_raw
            .into_iter()
            .map(|p| mk_kind(p, Kind::Native))
            .collect();
        let a_nat = run(a_nat_ss.clone());
        assert_eq!(
            pts_of(&a_out),
            vec![a_lp, a_lv, a_h1, a_h2, a_h3, a_cv, a_h4],
            "Form A 隹 must emit [lp, lv, h1, h2, h3, cv, h4]"
        );
        assert!(
            try_rule_0a28_zhui(&to_batches(&a_nat_ss), &a_nat_ss, 60.0, 0).is_none(),
            "Kind::Native must bypass try_rule_0a28_zhui directly"
        );
        assert_ne!(
            pts_of(&a_out),
            pts_of(&a_nat),
            "Kind::Native must bypass Rule 0a-28 end-to-end on identical Form A geometry"
        );

        // 2. Form B (8 cores, separate `td`) + 1 adjacent micro-stub near `td`.
        let b_lp = vec![pt(0.28, 0.02), pt(0.00, 0.56)];
        let b_lv = vec![pt(0.20, 0.34), pt(0.20, 1.00)];
        let b_td = vec![pt(0.52, 0.00), pt(0.60, 0.16)];
        let b_h1 = vec![pt(0.22, 0.22), pt(0.88, 0.22)];
        let b_h2 = vec![pt(0.22, 0.44), pt(0.86, 0.44)];
        let b_h3 = vec![pt(0.22, 0.64), pt(0.88, 0.64)];
        let b_cv = vec![pt(0.56, 0.26), pt(0.56, 0.82)];
        let b_h4 = vec![pt(0.22, 0.86), pt(1.00, 0.86)];
        let b_stub = vec![pt(0.64, 0.02), pt(0.68, 0.05)];
        let b_out = run(vec![
            mk(b_h1.clone()),
            mk(b_cv.clone()),
            mk(b_stub.clone()),
            mk(b_h3.clone()),
            mk(b_lp.clone()),
            mk(b_h4.clone()),
            mk(b_td.clone()),
            mk(b_h2.clone()),
            mk(b_lv.clone()),
        ]);
        let b_pts = pts_of(&b_out);
        assert_eq!(
            b_pts.iter().position(|p| p == &b_stub),
            Some(3),
            "Form B micro-stub adjacent to td must be inserted at slot 3 (right after td)"
        );
        let b_core: Vec<Vec<Point>> = b_pts.into_iter().filter(|p| p != &b_stub).collect();
        assert_eq!(
            b_core,
            vec![b_lp, b_lv, b_td, b_h1, b_h2, b_h3, b_cv, b_h4],
            "Form B 隹 (with micro-stub) must keep [lp, lv, td, h1, h2, h3, cv, h4]"
        );

        // 3. Form C (6 cores, fused `ren` = `lp+lv`, `td` fused into `cv`).
        let c_ren = vec![
            pt(0.26, 0.02),
            pt(0.00, 0.54),
            pt(0.18, 0.36),
            pt(0.18, 0.70),
            pt(0.18, 1.00),
        ];
        let c_h1 = vec![pt(0.22, 0.22), pt(0.88, 0.22)];
        let c_h2 = vec![pt(0.22, 0.44), pt(0.86, 0.44)];
        let c_h3 = vec![pt(0.22, 0.64), pt(0.88, 0.64)];
        let c_cv = vec![pt(0.56, 0.00), pt(0.56, 0.82)];
        let c_h4 = vec![pt(0.22, 0.86), pt(1.00, 0.86)];
        let c_out = run(vec![
            mk(c_h1.clone()),
            mk(c_h2.clone()),
            mk(c_h3.clone()),
            mk(c_cv.clone()),
            mk(c_h4.clone()),
            mk(c_ren.clone()),
        ]);
        assert_eq!(
            pts_of(&c_out),
            vec![c_ren.clone(), c_h1, c_h2, c_h3, c_cv, c_h4],
            "Form C 隹 (fused ren) must emit [ren, h1, h2, h3, cv, h4]"
        );

        // 4. Form D (7 cores, fused `ren` + separate `td`).
        let d_td = vec![pt(0.52, 0.00), pt(0.60, 0.16)];
        let d_h1 = vec![pt(0.22, 0.22), pt(0.88, 0.22)];
        let d_h2 = vec![pt(0.22, 0.44), pt(0.86, 0.44)];
        let d_h3 = vec![pt(0.22, 0.64), pt(0.88, 0.64)];
        let d_cv = vec![pt(0.56, 0.26), pt(0.56, 0.82)];
        let d_h4 = vec![pt(0.22, 0.86), pt(1.00, 0.86)];
        let d_out = run(vec![
            mk(d_h1.clone()),
            mk(d_cv.clone()),
            mk(d_h2.clone()),
            mk(d_h3.clone()),
            mk(d_h4.clone()),
            mk(d_td.clone()),
            mk(c_ren.clone()),
        ]);
        assert_eq!(
            pts_of(&d_out),
            vec![c_ren, d_td, d_h1, d_h2, d_h3, d_cv, d_h4],
            "Form D 隹 (fused ren + separate td) must emit [ren, td, h1, h2, h3, cv, h4]"
        );

        // 5. Negative guards isolated directly on `try_rule_0a28_zhui`.
        // 5a. Form E (`groups()`-fused `lv_h2`): only 3 separate rungs -> must bypass.
        let form_e_ss = vec![
            mk(vec![pt(0.28, 0.02), pt(0.00, 0.56)]),
            mk(vec![pt(0.20, 0.34), pt(0.20, 0.44), pt(0.86, 0.44)]),
            mk(vec![pt(0.22, 0.22), pt(0.88, 0.22)]),
            mk(vec![pt(0.22, 0.64), pt(0.88, 0.64)]),
            mk(vec![pt(0.56, 0.00), pt(0.56, 0.82)]),
            mk(vec![pt(0.22, 0.86), pt(1.00, 0.86)]),
        ];
        assert!(
            try_rule_0a28_zhui(&to_batches(&form_e_ss), &form_e_ss, 60.0, 0).is_none(),
            "Form E (fused lv_h2) leaves 3 rungs and must bypass Rule 0a-28"
        );

        // 5b. `王`/`丰`-like symmetric 4-bar cross without left `亻` column -> must bypass.
        let wang_ss = vec![
            mk(vec![pt(0.14, 0.16), pt(0.86, 0.16)]),
            mk(vec![pt(0.16, 0.38), pt(0.84, 0.38)]),
            mk(vec![pt(0.16, 0.60), pt(0.84, 0.60)]),
            mk(vec![pt(0.06, 0.86), pt(0.94, 0.86)]),
            mk(vec![pt(0.50, 0.02), pt(0.50, 0.86)]),
            mk(vec![pt(0.02, 0.02), pt(0.08, 0.44)]),
        ];
        assert!(
            try_rule_0a28_zhui(&to_batches(&wang_ss), &wang_ss, 60.0, 0).is_none(),
            "symmetric 4-bar cross without 亻 stem must bypass Rule 0a-28"
        );

        // 5c. Pure long diagonal `撇` without lower vertical stem near `b4.0` -> must bypass.
        let diag_pie_ss = vec![
            mk(vec![pt(0.28, 0.02), pt(0.00, 0.96)]),
            mk(vec![pt(0.22, 0.22), pt(0.88, 0.22)]),
            mk(vec![pt(0.22, 0.44), pt(0.86, 0.44)]),
            mk(vec![pt(0.22, 0.64), pt(0.88, 0.64)]),
            mk(vec![pt(0.56, 0.00), pt(0.56, 0.82)]),
            mk(vec![pt(0.22, 0.86), pt(1.00, 0.86)]),
        ];
        assert!(
            try_rule_0a28_zhui(&to_batches(&diag_pie_ss), &diag_pie_ss, 60.0, 0).is_none(),
            "pure diagonal 撇 without lower vertical stem near b4.0 must bypass Rule 0a-28"
        );

        // 6. Single-condition isolated near vs far micro-stub pair below `lv` bottom (y=0.90),
        // keeping `x` inside `[0.00..1.00]` and all core ratios valid even under `far` (`ch=1.06`).
        let base_zhui_with_stub = |st_pts: Vec<Point>| {
            let ss = vec![
                mk(vec![pt(0.28, 0.00), pt(0.00, 0.52)]),
                mk(vec![pt(0.20, 0.30), pt(0.20, 0.90)]),
                mk(vec![pt(0.22, 0.20), pt(0.88, 0.20)]),
                mk(vec![pt(0.22, 0.42), pt(0.86, 0.42)]),
                mk(vec![pt(0.22, 0.62), pt(0.88, 0.62)]),
                mk(vec![pt(0.56, 0.00), pt(0.56, 0.80)]),
                mk(vec![pt(0.22, 0.84), pt(1.00, 0.84)]),
                mk(st_pts),
            ];
            let bs = to_batches(&ss);
            (ss, bs)
        };
        let (near_ss, near_bs) = base_zhui_with_stub(vec![pt(0.18, 0.93), pt(0.22, 0.97)]);
        assert!(
            try_rule_0a28_zhui(&near_bs, &near_ss, 60.0, 0).is_some(),
            "near stub below lv (dy=0.031 <= 0.09*ch) must match Rule 0a-28"
        );
        let (far_ss, far_bs) = base_zhui_with_stub(vec![pt(0.18, 1.02), pt(0.22, 1.06)]);
        assert!(
            try_rule_0a28_zhui(&far_bs, &far_ss, 60.0, 0).is_none(),
            "far stub below lv (dy=0.113 > 0.09*ch) must fail stub_ok and bypass Rule 0a-28"
        );
    }

    #[test]
    fn rule_0a29_gen_liang_order_and_guards() {
        let cancel = Cancellation::default();
        let mk_kind = |pts: Vec<Point>, kind: Kind| Stroke {
            pts,
            closed: false,
            kind,
            pressure: Vec::new(),
            color: [0, 0, 0],
            is_dot_dab: false,
            widths: None,
        };
        let mk = |pts: Vec<Point>| mk_kind(pts, Kind::Centerline);
        let run = |strokes: Vec<Stroke>| {
            let mut p = Project {
                width_mm: 60.0,
                height_mm: 60.0,
                strokes,
                blocks: Vec::new(),
                page_meta: None,
            };
            p.arrange(&cancel).unwrap();
            p.strokes
        };
        let pt = |nx: f64, ny: f64| [10.0 + nx * 8.0, 50.0 - ny * 8.0];
        let pts_of =
            |ss: &[Stroke]| -> Vec<Vec<Point>> { ss.iter().map(|s| s.pts.clone()).collect() };
        let to_batches = |ss: &[Stroke]| -> Vec<BatchBox> {
            (0..ss.len())
                .map(|i| BatchBox::from_group(vec![i], ss, 60.0, 60.0))
                .collect()
        };

        // 1. Form A: Full `艮` (7 cores: `[hz, ih1, ih2, lv, ti, pie, na]`)
        // + strict direct and end-to-end `Kind::Native` bypass.
        let a_hz = vec![pt(0.18, 0.04), pt(0.68, 0.04), pt(0.68, 0.44)];
        let a_ih1 = vec![pt(0.20, 0.22), pt(0.64, 0.22)];
        let a_ih2 = vec![pt(0.20, 0.42), pt(0.64, 0.42)];
        let a_lv = vec![pt(0.14, 0.04), pt(0.14, 0.86)];
        let a_ti = vec![pt(0.00, 0.96), pt(0.48, 0.82)];
        let a_pie = vec![pt(0.84, 0.46), pt(0.60, 0.68)];
        let a_na = vec![pt(0.32, 0.48), pt(1.00, 0.94)];
        let a_raw = vec![
            a_na.clone(),
            a_pie.clone(),
            a_ti.clone(),
            a_ih2.clone(),
            a_lv.clone(),
            a_ih1.clone(),
            a_hz.clone(),
        ];
        let a_out = run(a_raw.iter().cloned().map(mk).collect());
        let a_nat_ss: Vec<Stroke> = a_raw
            .into_iter()
            .map(|p| mk_kind(p, Kind::Native))
            .collect();
        let a_nat = run(a_nat_ss.clone());
        assert_eq!(
            pts_of(&a_out),
            vec![a_hz, a_ih1, a_ih2, a_lv, a_ti, a_pie, a_na],
            "Form A 艮 must emit [hz, ih1, ih2, lv, ti, pie, na]"
        );
        assert!(
            try_rule_0a29_gen_liang(&to_batches(&a_nat_ss), &a_nat_ss, 60.0, 0).is_none(),
            "Kind::Native must bypass try_rule_0a29_gen_liang directly"
        );
        assert_ne!(
            pts_of(&a_out),
            pts_of(&a_nat),
            "Kind::Native must bypass Rule 0a-29 end-to-end on identical Form A geometry"
        );

        // 2. Form B: Full `艮` with `ih2` fused into bottom of `hz` (6 cores: `[hz_bot, ih1, lv, ti, pie, na]`).
        let b_hz = vec![
            pt(0.18, 0.04),
            pt(0.68, 0.04),
            pt(0.68, 0.44),
            pt(0.18, 0.44),
        ];
        let b_ih1 = vec![pt(0.20, 0.24), pt(0.64, 0.24)];
        let b_lv = vec![pt(0.14, 0.04), pt(0.14, 0.86)];
        let b_ti = vec![pt(0.00, 0.96), pt(0.48, 0.82)];
        let b_pie = vec![pt(0.84, 0.46), pt(0.60, 0.68)];
        let b_na = vec![pt(0.32, 0.48), pt(1.00, 0.94)];
        let b_out = run(vec![
            mk(b_na.clone()),
            mk(b_lv.clone()),
            mk(b_ti.clone()),
            mk(b_pie.clone()),
            mk(b_ih1.clone()),
            mk(b_hz.clone()),
        ]);
        assert_eq!(
            pts_of(&b_out),
            vec![b_hz, b_ih1, b_lv, b_ti, b_pie, b_na],
            "Form B 艮 (ih2 fused into hz) must emit [hz_bot, ih1, lv, ti, pie, na]"
        );

        // 3. Form C: Full `良` with leading `td`, split `tb + rv`, R->L traced `ti`,
        // and 1 adjacent micro-stub near `td` (exact slot `Some(1)` right after `td`).
        let c_td = vec![pt(0.44, 0.00), pt(0.48, 0.10)];
        let c_stub = vec![pt(0.52, 0.02), pt(0.56, 0.05)];
        let c_tb = vec![pt(0.18, 0.16), pt(0.68, 0.16)];
        let c_rv = vec![pt(0.68, 0.20), pt(0.68, 0.50)];
        let c_ih1 = vec![pt(0.20, 0.32), pt(0.64, 0.32)];
        let c_ih2 = vec![pt(0.20, 0.48), pt(0.64, 0.48)];
        let c_lv = vec![pt(0.14, 0.16), pt(0.14, 0.86)];
        let c_ti = vec![pt(0.48, 0.82), pt(0.00, 0.96)];
        let c_pie = vec![pt(0.84, 0.52), pt(0.60, 0.72)];
        let c_na = vec![pt(0.32, 0.54), pt(1.00, 0.96)];
        let c_out = run(vec![
            mk(c_ih2.clone()),
            mk(c_na.clone()),
            mk(c_stub.clone()),
            mk(c_rv.clone()),
            mk(c_ti.clone()),
            mk(c_tb.clone()),
            mk(c_lv.clone()),
            mk(c_pie.clone()),
            mk(c_td.clone()),
            mk(c_ih1.clone()),
        ]);
        let c_pts = pts_of(&c_out);
        assert_eq!(
            c_pts.iter().position(|p| p == &c_stub),
            Some(1),
            "Form C micro-stub adjacent to td must be inserted at slot 1 (right after td)"
        );
        let c_core: Vec<Vec<Point>> = c_pts.into_iter().filter(|p| p != &c_stub).collect();
        assert_eq!(
            c_core,
            vec![c_td, c_tb, c_rv, c_ih1, c_ih2, c_lv, c_ti, c_pie, c_na],
            "Form C 良 (split tb+rv, R->L ti) must emit [td, tb, rv, ih1, ih2, lv, ti, pie, na]"
        );

        // 4. Form D: Left-form `郎` (`[td, hz, ih1, ih2, lv, ti, dot]`) and `即` (`[hz, ih1, ih2, lv, ti, dot]`).
        let d_td = vec![pt(0.44, 0.00), pt(0.48, 0.10)];
        let d_hz = vec![pt(0.18, 0.16), pt(0.94, 0.16), pt(0.94, 0.50)];
        let d_ih1 = vec![pt(0.20, 0.32), pt(0.90, 0.32)];
        let d_ih2 = vec![pt(0.20, 0.48), pt(0.90, 0.48)];
        let d_lv = vec![pt(0.14, 0.16), pt(0.14, 0.86)];
        let d_ti = vec![pt(0.00, 0.96), pt(0.68, 0.82)];
        let d_dot = vec![pt(0.62, 0.66), pt(1.00, 0.90)];
        let d_out = run(vec![
            mk(d_dot.clone()),
            mk(d_ti.clone()),
            mk(d_ih2.clone()),
            mk(d_ih1.clone()),
            mk(d_lv.clone()),
            mk(d_hz.clone()),
            mk(d_td.clone()),
        ]);
        assert_eq!(
            pts_of(&d_out),
            vec![d_td, d_hz, d_ih1, d_ih2, d_lv, d_ti, d_dot],
            "Form D 郎 (left-form 良) must emit [td, hz, ih1, ih2, lv, ti, dot]"
        );
        let ji_hz = vec![pt(0.18, 0.04), pt(0.94, 0.04), pt(0.94, 0.44)];
        let ji_ih1 = vec![pt(0.20, 0.22), pt(0.90, 0.22)];
        let ji_ih2 = vec![pt(0.20, 0.42), pt(0.90, 0.42)];
        let ji_lv = vec![pt(0.14, 0.04), pt(0.14, 0.86)];
        let ji_ti = vec![pt(0.00, 0.96), pt(0.68, 0.82)];
        let ji_dot = vec![pt(0.62, 0.66), pt(1.00, 0.90)];
        let ji_out = run(vec![
            mk(ji_dot.clone()),
            mk(ji_ih1.clone()),
            mk(ji_ti.clone()),
            mk(ji_lv.clone()),
            mk(ji_ih2.clone()),
            mk(ji_hz.clone()),
        ]);
        assert_eq!(
            pts_of(&ji_out),
            vec![ji_hz, ji_ih1, ji_ih2, ji_lv, ji_ti, ji_dot],
            "Form D 即 (left-form 艮) must emit [hz, ih1, ih2, lv, ti, dot]"
        );

        // 5. Negative guards isolated directly on `try_rule_0a29_gen_liang`.
        // 5a. `民`-like (`wide mid bar` + `long xg`).
        let min_ss = vec![
            mk(vec![pt(0.18, 0.04), pt(0.76, 0.04), pt(0.76, 0.28)]),
            mk(vec![pt(0.20, 0.26), pt(0.72, 0.26)]),
            mk(vec![pt(0.20, 0.46), pt(0.96, 0.46)]),
            mk(vec![pt(0.14, 0.04), pt(0.14, 0.86)]),
            mk(vec![pt(0.00, 0.96), pt(0.48, 0.82)]),
            mk(vec![pt(0.46, 0.30), pt(1.00, 0.96)]),
        ];
        assert!(
            try_rule_0a29_gen_liang(&to_batches(&min_ss), &min_ss, 60.0, 0).is_none(),
            "民-like glyph with protruding middle bar and long 斜钩 must bypass Rule 0a-29"
        );

        // 5b. `目`/`日`-like closed box without `ti`/`na`.
        let mu_ss = vec![
            mk(vec![pt(0.14, 0.04), pt(0.14, 0.92)]),
            mk(vec![pt(0.18, 0.04), pt(0.84, 0.04), pt(0.84, 0.92)]),
            mk(vec![pt(0.20, 0.32), pt(0.80, 0.32)]),
            mk(vec![pt(0.20, 0.60), pt(0.80, 0.60)]),
            mk(vec![pt(0.18, 0.92), pt(0.84, 0.92)]),
        ];
        assert!(
            try_rule_0a29_gen_liang(&to_batches(&mu_ss), &mu_ss, 60.0, 0).is_none(),
            "closed 目/日 box without 提/捺 must bypass Rule 0a-29"
        );

        // 5c. `hz` WITHOUT bottom bar (`bot_ok == false`) with only 1 inner bar.
        let nobot_ss = vec![
            mk(vec![pt(0.18, 0.04), pt(0.68, 0.04), pt(0.68, 0.44)]),
            mk(vec![pt(0.20, 0.24), pt(0.64, 0.24)]),
            mk(vec![pt(0.14, 0.04), pt(0.14, 0.86)]),
            mk(vec![pt(0.00, 0.96), pt(0.48, 0.82)]),
            mk(vec![pt(0.84, 0.46), pt(0.60, 0.68)]),
            mk(vec![pt(0.32, 0.48), pt(1.00, 0.94)]),
        ];
        assert!(
            try_rule_0a29_gen_liang(&to_batches(&nobot_ss), &nobot_ss, 60.0, 0).is_none(),
            "1-rung hz missing bottom bar (bot_ok == false) must bypass Rule 0a-29"
        );

        // 6. Single-condition isolated near vs far micro-stub pair strictly inside `[0.00..1.00] × [0.00..1.00]`.
        let base_gen_with_stub = |st_pts: Vec<Point>| {
            let ss = vec![
                mk(vec![pt(0.18, 0.00), pt(0.68, 0.00), pt(0.68, 0.44)]),
                mk(vec![pt(0.20, 0.22), pt(0.64, 0.22)]),
                mk(vec![pt(0.20, 0.42), pt(0.64, 0.42)]),
                mk(vec![pt(0.14, 0.00), pt(0.14, 0.86)]),
                mk(vec![pt(0.00, 1.00), pt(0.48, 0.82)]),
                mk(vec![pt(0.84, 0.46), pt(0.60, 0.68)]),
                mk(vec![pt(0.32, 0.48), pt(1.00, 0.94)]),
                mk(st_pts),
            ];
            let bs = to_batches(&ss);
            (ss, bs)
        };
        let (near_ss, near_bs) = base_gen_with_stub(vec![pt(0.74, 0.02), pt(0.79, 0.05)]);
        assert!(
            try_rule_0a29_gen_liang(&near_bs, &near_ss, 60.0, 0).is_some(),
            "near upper-right stub (dx=0.06 <= 0.10*cw) must match Rule 0a-29"
        );
        let (far_ss, far_bs) = base_gen_with_stub(vec![pt(0.82, 0.02), pt(0.87, 0.05)]);
        assert!(
            try_rule_0a29_gen_liang(&far_bs, &far_ss, 60.0, 0).is_none(),
            "far upper-right stub (dx=0.14 > 0.10*cw) must fail stub_ok and bypass Rule 0a-29"
        );
    }
}
