//! Check visible writing against dark rulings traced on the unmarked photograph.
mod tracking;

use super::{Bounds, PageSample, contains, rgb_delta};
use crate::paper::PaperLayout;
use anyhow::Result;
use handwriting_core::Cancellation;
use image::RgbaImage;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use tracking::{Track, median_guide_offset};

fn rounded(v: f32) -> f64 {
    (f64::from(v) * 100.).round() / 100.
}

fn minimum(value: &mut Option<f32>, n: f32) {
    *value = Some(value.map_or(n, |v| v.min(n)));
}

fn crop(point: [u32; 2], spacing: f32, size: (u32, u32)) -> [[u32; 2]; 4] {
    let width = (spacing * 8.).round().clamp(160., 640.) as u32;
    let height = (spacing * 3.).round().clamp(96., 400.) as u32;
    let (w, h) = (width.min(size.0), height.min(size.1));
    let l = point[0].saturating_sub(w / 2).min(size.0 - w);
    let t = point[1].saturating_sub(h / 2).min(size.1 - h);
    [[l, t], [l + w, t], [l + w, t + h], [l, t + h]]
}

pub(super) fn measure(
    layout: &PaperLayout,
    sample: &PageSample,
    paper: &RgbaImage,
    finished: &RgbaImage,
    cancel: &Cancellation,
) -> Result<Value> {
    let first = layout.top as f32 + layout.line_spacing;
    let mut rows = BTreeMap::<i32, Vec<_>>::new();
    for g in &sample.text {
        if g.baseline.is_finite() {
            let row = ((g.baseline - first) / layout.line_spacing).round() as i32;
            rows.entry(row).or_default().push(g);
        }
    }
    let row_bounds: Vec<_> = rows
        .iter()
        .map(|(&row, glyphs)| {
            (
                row,
                glyphs
                    .iter()
                    .map(|g| g.bounds)
                    .reduce(Bounds::union)
                    .unwrap(),
            )
        })
        .collect();
    let offset = median_guide_offset(layout, paper, rows.keys().copied());
    let mut tracks = BTreeMap::new();
    let mut metrics = Vec::new();
    let size = paper.dimensions();
    let mut budget = u64::from(size.0) * u64::from(size.1) * 4;
    for (&row, glyphs) in &rows {
        cancel.check()?;
        for index in [row.saturating_sub(1), row] {
            if let std::collections::btree_map::Entry::Vacant(entry) = tracks.entry(index) {
                entry.insert(Track::trace(paper, layout, index, offset, cancel)?);
            }
        }
        let upper = tracks[&row.saturating_sub(1)].as_ref();
        let lower = tracks[&row].as_ref();
        let mut upper_gap = None;
        let mut lower_gap = None;
        let mut start = None::<[u32; 2]>;
        let mut problem = None;
        let mut worst_gap = f32::INFINITY;
        let mut heights = Vec::new();
        let mut missing = false;
        let mut skipped = 0;
        let mut unknown_start = u32::MAX;
        let extent = glyphs
            .iter()
            .map(|g| g.bounds)
            .reduce(Bounds::union)
            .unwrap();
        let neighbors: Vec<_> = row_bounds
            .iter()
            .filter(|(other, _)| *other != row)
            .filter(|(_, bounds)| bounds.intersects(extent))
            .flat_map(|(other, _)| &rows[other])
            .collect();
        for g in glyphs {
            cancel.check()?;
            let Some([[l, t], _, [r, b], _]) = g.bounds.region(0., size) else {
                skipped += 1;
                unknown_start = 0;
                continue;
            };
            let area = u64::from(r - l) * u64::from(b - t);
            if area > budget || !g.bounds.on_page(size) {
                skipped += 1;
                unknown_start = unknown_start.min(l);
                continue;
            }
            budget -= area;
            // Overlapping rows cannot claim the same visible pixels.
            let ambiguous: Vec<_> = neighbors
                .iter()
                .filter(|other| other.bounds.intersects(g.bounds))
                .filter_map(|other| other.bounds.region(0., size))
                .collect();
            let illustrations: Vec<_> = sample
                .drawings
                .iter()
                .filter(|d| d.bounds().intersects(g.bounds))
                .map(|d| d.photo_corners.map(|p| p.map(|v| v.round() as i32)))
                .collect();
            let mut glyph_top = f32::INFINITY;
            let mut glyph_bottom = f32::NEG_INFINITY;
            let mut visible = false;
            for x in l..r {
                let mut ys = (t..b).filter(|&y| {
                    if rgb_delta(paper[(x, y)], finished[(x, y)]) < 8 {
                        return false;
                    }
                    let overlap = ambiguous.iter().any(|a| {
                        (a[0][0]..a[2][0]).contains(&x) && (a[0][1]..a[2][1]).contains(&y)
                    });
                    let overlap = overlap
                        || illustrations
                            .iter()
                            .any(|q| contains(q, [x as f32 + 0.5, y as f32 + 0.5]));
                    if overlap {
                        unknown_start = unknown_start.min(x);
                    }
                    missing |= overlap;
                    !overlap
                });
                let Some(y0) = ys.next() else { continue };
                let y1 = ys.next_back().unwrap_or(y0);
                visible = true;
                if start.is_none_or(|p| x < p[0]) {
                    start = Some([x, y0]);
                }
                let high = upper
                    .and_then(|track| track.at(x as i32))
                    .map(|(_, bottom)| bottom);
                let low = lower
                    .and_then(|track| track.at(x as i32))
                    .map(|(top, _)| top);
                if let Some((high, low)) = high.zip(low) {
                    let space = low - high - 1.;
                    if space <= 0. {
                        missing = true;
                        continue;
                    }
                    // Express the first and last ink-pixel edges in local cell coordinates.
                    glyph_top = glyph_top.min((y0 as f32 - high - 1.) / space);
                    glyph_bottom = glyph_bottom.max((y1 as f32 - high) / space);
                }
                let hi = high.map(|bottom| y0 as f32 - bottom - 1.);
                let lo = low.map(|top| top - y1 as f32 - 1.);
                missing |= hi.is_none() || lo.is_none();
                for (gap, y) in [(hi, y0), (lo, y1)] {
                    if let Some(gap) = gap
                        && gap <= 0.
                        && gap < worst_gap
                    {
                        worst_gap = gap;
                        problem = Some([x, y]);
                    }
                }
                if let Some(gap) = hi {
                    minimum(&mut upper_gap, gap);
                }
                if let Some(gap) = lo {
                    minimum(&mut lower_gap, gap);
                }
            }
            missing |= !visible;
            if glyph_top <= glyph_bottom {
                heights.push(glyph_bottom - glyph_top);
            }
        }
        heights.sort_unstable_by(f32::total_cmp);
        let source_rows = glyphs
            .iter()
            .map(|g| g.source_baseline)
            .collect::<BTreeSet<_>>()
            .len();
        let left = lower.map(Track::left_x);
        let endpoint_clipped = lower.map(Track::left_is_clipped);
        let first_ink = start.filter(|p| p[0] <= unknown_start);
        let offset = left.zip(first_ink).map(|(x, p)| p[0] as i32 - x);
        let status = if problem.is_some() {
            "ink_near_or_across_ruling"
        } else if source_rows > 1 {
            "multiple_layout_rows_in_cell"
        } else if start.is_none() || missing || skipped > 0 {
            "insufficient_evidence"
        } else {
            "sampled_clearance"
        };
        let anchor = problem
            .or(start)
            .unwrap_or_else(|| glyphs[0].bounds.center().map(|p| p as u32));
        metrics.push(json!({"row":row,"status":status,"min_upper_clearance_px":upper_gap.map(rounded),
            "min_lower_clearance_px":lower_gap.map(rounded),"first_ink":first_ink,"ruling_left_x":left,"start_offset_px":offset,
            "left_endpoint_at_image_edge":endpoint_clipped, "guide_to_paper_center_dy_px":lower.map(|v|rounded(v.guide_offset)),
            "median_glyph_height_in_cells":heights.get(heights.len()/2).copied().map(rounded),
            "measured_glyphs":heights.len(), "layout_rows_in_cell":source_rows,
            "partial":start.is_none() || missing || skipped>0,"region":crop(anchor,layout.line_spacing,size)}));
        tracks.retain(|&index, _| index == row);
    }
    Ok(
        json!({"status":if metrics.is_empty() {"no_body_text"} else {"inspect_rows"},"rows":metrics}),
    )
}

pub(super) fn report(
    evidence: &Value,
    draft: &str,
    revision: u32,
    section: u32,
    page: usize,
) -> Value {
    let rows = evidence["rows"].as_array().unwrap();
    let worst_gap = |r: &Value| {
        ["min_upper_clearance_px", "min_lower_clearance_px"]
            .iter()
            .filter_map(|key| r[key].as_f64())
            .min_by(f64::total_cmp)
    };
    let first = rows
        .iter()
        .filter(|r| r["status"] == "ink_near_or_across_ruling")
        .min_by(|a, b| worst_gap(a).unwrap().total_cmp(&worst_gap(b).unwrap()))
        .or_else(|| {
            rows.iter()
                .find(|r| r["layout_rows_in_cell"].as_u64().is_some_and(|n| n > 1))
        })
        .or_else(|| rows.iter().max_by_key(|r| r["start_offset_px"].as_i64()))
        .or_else(|| rows.first());
    let contacts = rows
        .iter()
        .filter(|r| r["status"] == "ink_near_or_across_ruling")
        .count();
    let partial = rows.iter().filter(|r| r["partial"] == true).count();
    let mut data = json!({"status":evidence["status"],"occupied_cells":rows.len(),"possible_contact_cells":contacts,"partial_cells":partial, "inspect":"按 rows 核对每个正文行，row 从首个可写格起按 0 编号。余量是新增可见像素与原纸暗线半对比度边缘间的空白像素数，零表示紧邻，负数表示进入或越过印线边缘。start_offset_px 比较首笔与下方实测线的可见左端；核对题号缩进。按格高归一的字高用于比较同类字。数字来自字框内成图与原纸单个 RGB 通道至少 8 级的可见差分，叠字、标点、线端裁切和纸上装饰需看原尺寸。null 或 partial 表示证据不全。layout_rows_in_cell 大于 1 时，查看是否把多个原文行移进了同一格。先核对底纸上的横线及左右端，再决定是否修订 paper_guides。用任一行的 region 查看同版局部。"});
    for (key, metric) in [
        ("start_offset_range", "start_offset_px"),
        ("glyph_height_range", "median_glyph_height_in_cells"),
    ] {
        let mut ranked: Vec<_> = rows
            .iter()
            .filter_map(|r| Some((r[metric].as_f64()?, &r["row"])))
            .collect();
        ranked.sort_by(|a, b| a.0.total_cmp(&b.0));
        if let (Some((min, a)), Some((max, b))) = (ranked.first(), ranked.last()) {
            data[key] = json!({"min":min,"min_row":a,"max":max,"max_row":b});
        }
    }
    if let Some(row) = first {
        data["inspect_row"] = json!({"row":row["row"],"min_upper_clearance_px":row["min_upper_clearance_px"],
            "min_lower_clearance_px":row["min_lower_clearance_px"],"start_offset_px":row["start_offset_px"]});
        data["preview_arguments"] = json!({"draft_id":draft,"revision":revision,"section":section,"page":page,"view":"review","region":row["region"]});
    }
    data
}

#[cfg(test)]
mod tests;
