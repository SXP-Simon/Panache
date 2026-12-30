//! 2026-10-20：整表按真实手写墨迹测量列宽与基线，作为单个刚性结构缩放和分页。
use super::*;
use crate::text::{Table, TableKind, TableRule};
use rand::RngExt;
pub(super) mod matrix;

/// Every row has the same height, while columns follow the widest ink in each column.
struct TableCells {
    rows: Vec<Vec<Glyph>>,
    cell_centers: Vec<Vec<Option<i32>>>,
    column_edges: Vec<i32>,
    row_extents: Vec<Option<(i32, i32)>>,
    row_height: i32,
    pad: i32,
}

impl TableCells {
    fn measure(glyphs: &mut Glyphs<'_>, table: &Table, size: f32, depth: usize) -> Result<Self> {
        let columns = table.vertical.len().saturating_sub(1);
        if !(1..=32).contains(&columns)
            || table.rows.is_empty()
            || table.rows.len() > 32
            || table.horizontal.len() != table.rows.len() + 1
            || table.rows.iter().any(|row| row.len() != columns)
        {
            return Err(Error::new("invalid_layout", "表格行列结构无效"));
        }
        let pad = (size * 0.26).round().max(3.) as i32;
        let align_baselines = glyphs.matrix_row_baselines && table.kind != TableKind::Grid;

        let mut widths = vec![(size * 0.35).round() as i32; columns];
        let mut row_height = (size * 0.77).round() as i32;
        let mut rendered = Vec::new();
        let mut cell_centers = Vec::with_capacity(table.rows.len());
        let mut row_extents = Vec::with_capacity(table.rows.len());
        let mut bytes = 0usize;
        for row in &table.rows {
            let mut cells = Vec::new();
            let mut centers = Vec::with_capacity(row.len());
            let mut extent: Option<(i32, i32)> = None;
            for (column, cell) in row.iter().enumerate() {
                let (g, center) = if let [crate::text::Node::VerticalArrow(va)] = cell.as_slice() {
                    let (g, cx) = glyphs.vertical_arrow_with_shaft(va, size, depth + 1)?;
                    (g, Some(cx))
                } else {
                    (glyphs.sequence_at(cell, size, depth + 1)?, None)
                };
                bytes = bytes.saturating_add(g.mask.len());
                if bytes > 16_000_000 {
                    return Err(Error::new("invalid_layout", "表格子结构超过内存预算"));
                }
                let needed_w = if let Some(cx) = center {
                    2 * cx.max(g.mask.width() as i32 - cx)
                } else {
                    g.mask.width() as i32
                };
                widths[column] = widths[column].max(needed_w);
                if align_baselines {
                    if g.ink {
                        extent = Some(match extent {
                            None => (g.top, g.bottom()),
                            Some((lo, hi)) => (lo.min(g.top), hi.max(g.bottom())),
                        });
                    }
                } else {
                    row_height = row_height.max(g.mask.height() as i32);
                }
                cells.push(g);
                centers.push(center);
            }
            if let Some((lo, hi)) = extent {
                row_height = row_height.max(hi - lo);
            }
            row_extents.push(extent);
            rendered.push(cells);
            cell_centers.push(centers);
        }
        let empty_right_condition = table.kind == TableKind::RightCases
            && columns == 2
            && table.rows.iter().all(|row| row[1].is_empty());
        let mut column_edges = vec![0];
        for (column, width) in widths.into_iter().enumerate() {
            let last = *column_edges.last().unwrap();
            if empty_right_condition && column == 1 {
                column_edges.push(last);
            } else {
                column_edges.push(last + width + pad * 2);
            }
        }
        Ok(Self {
            rows: rendered,
            cell_centers,
            column_edges,
            row_extents,
            row_height: row_height + pad * 2,
            pad,
        })
    }

    fn width(&self) -> i32 {
        *self.column_edges.last().unwrap()
    }

    fn height(&self) -> i32 {
        self.rows.len() as i32 * self.row_height
    }

    fn positioned(self, kind: TableKind, inset: i32, offset: i32) -> Vec<PositionedGlyph> {
        let mut children = Vec::new();
        for (row, ((cells, centers), extent)) in self
            .rows
            .into_iter()
            .zip(self.cell_centers)
            .zip(self.row_extents)
            .enumerate()
        {
            let row_origin = row as i32 * self.row_height;
            let shared_baseline =
                extent.map(|(lo, hi)| offset + row_origin + (self.row_height - (hi - lo)) / 2 - lo);
            for ((g, center), edges) in cells
                .into_iter()
                .zip(centers)
                .zip(self.column_edges.windows(2))
            {
                let x = if matches!(kind, TableKind::Cases | TableKind::RightCases) {
                    edges[0] + self.pad
                } else if let Some(cx) = center {
                    (edges[0] + edges[1]) / 2 - cx
                } else {
                    (edges[0] + edges[1] - g.mask.width() as i32) / 2
                };
                let top = shared_baseline.unwrap_or_else(|| {
                    offset + row_origin + (self.row_height - g.mask.height() as i32) / 2 - g.top
                });
                let left = inset + x - g.left;
                children.push((g, left, top));
            }
        }
        children
    }

    fn rules(
        &self,
        glyphs: &Glyphs<'_>,
        table: &Table,
        inset: i32,
        offset: i32,
        size: f32,
        thickness: i32,
    ) -> (Vec<Path>, Vec<PositionedGlyph>) {
        let dash = (size * 0.12).round().max(3.) as i32;
        let mut paths = Vec::new();
        let mut written = Vec::new();
        let rows: Vec<_> = (0..=self.rows.len())
            .map(|i| i as i32 * self.row_height)
            .collect();
        for (horizontal, edges, crossings, rules) in [
            (false, &self.column_edges, &rows, &table.vertical),
            (true, &rows, &self.column_edges, &table.horizontal),
        ] {
            let length = *crossings.last().unwrap();
            for (index, (&at, &rule)) in edges.iter().zip(rules).enumerate() {
                let point = |v| {
                    if horizontal {
                        (inset + v, offset + at)
                    } else {
                        (inset + at, offset + v)
                    }
                };
                match rule {
                    TableRule::None if table.kind != TableKind::Grid => (),
                    TableRule::Dashed
                        if table.kind != TableKind::Grid
                            || !glyphs.hand_drawn_tables
                            || !glyphs.sketched_lines =>
                    {
                        for v in (0..length).step_by((dash * 2) as usize) {
                            paths.push((vec![point(v), point((v + dash).min(length))], thickness));
                        }
                    }
                    _ if table.kind == TableKind::Grid && glyphs.hand_drawn_tables => {
                        let (x, y) = point(0);
                        let rule = glyphs
                            .written_rule(horizontal, index, rules, crossings, size, thickness);
                        written.push((rule, x, y));
                    }
                    _ => paths.push((vec![point(0), point(length)], thickness)),
                }
            }
        }
        (paths, written)
    }
}

impl Glyphs<'_> {
    // A pressure profile spans each pen-down stroke. Between crossings the
    // wrist can drift, but the nib must return to the exact grid coordinate.
    fn written_rule(
        &self,
        horizontal: bool,
        index: usize,
        rules: &[TableRule],
        crossings: &[i32],
        size: f32,
        thickness: i32,
    ) -> Glyph {
        let family = if horizontal { '─' } else { '│' };
        let touch = |n| self.touch_at(family, ((index as u64) << 8) | n);
        let reach = (size * 0.055).min(5.);
        let count = rules.len();
        let dashed = rules[index] == TableRule::Dashed;
        // Allocate only the narrow strip swept by the pen, not a second table.
        let cap = thickness / 2;
        let nib = self
            .pen
            .thickness(size)
            .clamp(thickness as f32, thickness as f32 + 1.25);
        let band = (reach * 1.2 + nib * 0.5).ceil() as i32 + 1;
        let before = if index == 0 { cap } else { band };
        let after = if index + 1 == count { cap } else { band };
        let axes = |a, b| if horizontal { (a, b) } else { (b, a) };
        let (left, top) = axes(-cap, -before);
        let (width, height) = axes(crossings.last().unwrap() + 2 * cap + 1, before + after + 1);
        let mut mask = GrayImage::new(width as u32, height as u32);
        let local = |(x, y): (f32, f32)| {
            let (a, b) = (x + cap as f32, y + before as f32);
            if horizontal { (a, b) } else { (b, a) }
        };
        let mut native = super::native::Recorder::new(self.pen.record_paths);
        let mut path = vec![(0., 0.)];
        for (i, pair) in crossings.windows(2).enumerate() {
            let span = (pair[1] - pair[0]) as f32;
            let hand = touch(i as u64 + 1);
            // The two outside edges turn toward the cells to keep the
            // original crop and rotation pivot even when the nib bends.
            let bow = match index {
                0 => 0.75 * hand.entry().abs(),
                _ if index + 1 == count => -0.75 * hand.entry().abs(),
                _ => hand.entry(),
            };
            let point_at = |t: f32| {
                let turn = bow * (1. + 0.85 * hand.exit() * (2. * t - 1.));
                // Ease through the crossing so adjacent short cells don't
                // produce a sharp scallop when the two bows share a sign.
                let envelope = 4. * t * (1. - t);
                let drift = reach.min(0.029 * span) * envelope * (0.4 + 0.6 * envelope) * turn;
                (pair[0] as f32 + t * span, drift)
            };
            if !dashed {
                path.extend((1..=16).map(|step| point_at(step as f32 / 16.)));
                continue;
            }
            // Fit whole marks between crossings. Leave both ends inked and
            // vary only the interior lifts, so the gaps cannot accumulate.
            let nominal = (size * 0.12).round().max(3.);
            let gaps = ((span / nominal - 1.) * 0.5).round().max(1.) as usize;
            let unit = 1. / (2 * gaps + 1) as f32;
            let width = nib.min(span * unit * 0.60);
            for j in 0..=gaps {
                let pulse = self.touch_at(
                    if horizontal { '╌' } else { '┆' },
                    ((index as u64) << 24) | ((i as u64) << 16) | j as u64,
                );
                let start = if j == 0 {
                    0.
                } else {
                    (2. * j as f32 + 0.13 * pulse.entry()) * unit
                };
                let end = if j == gaps {
                    1.
                } else {
                    (2. * j as f32 + 1. + 0.13 * pulse.exit()) * unit
                };
                let segment = [
                    point_at(start),
                    point_at((start + end) * 0.5),
                    point_at(end),
                ];
                native.line(segment.into_iter().map(local));
                stroke::draw_contact_path(
                    &mut mask,
                    &segment,
                    local,
                    width,
                    width.min(3.),
                    pulse,
                    j,
                );
            }
        }
        if !dashed {
            native.line(path.iter().copied().map(local));
            stroke::draw_contact_path(&mut mask, &path, local, nib, nib.min(3.), touch(0), index);
        }
        Glyph {
            native: native.finish(),
            mask,
            advance: 0.,
            left,
            top,
            ink: true,
        }
    }

    pub(super) fn table(&mut self, table: &Table, size: f32, depth: usize) -> Result<Glyph> {
        let cells = TableCells::measure(self, table, size, depth)?;
        let (width, height) = (cells.width(), cells.height());
        Self::check_size(width as u32 + 4, height as u32 + 4)?;
        let offset = if table.kind == TableKind::Grid {
            -height / 2
        } else {
            let x = self.glyph('x', size)?;
            (x.top + x.bottom()) / 2 - height / 2
        };
        let (inset, delimiters, written_delimiters) = if self.written_math {
            let (inset, glyph) = self.handwritten_delimiters(table.kind, width, height, size)?;
            (inset, vec![], Some(glyph))
        } else {
            let (inset, paths) = matrix::delimiters(table.kind, width, height, size);
            (inset, paths, None)
        };
        let left_inset = if table.kind == TableKind::RightCases {
            0
        } else {
            inset
        };
        let right_inset = if table.kind == TableKind::Cases {
            0
        } else {
            inset
        };
        let thickness = (size * 0.025).round().max(1.) as i32;
        let (mut paths, rules) = cells.rules(self, table, left_inset, offset, size, thickness);
        let reach = (size * 0.105).min(5.) * self.pen.naturalness;
        if table.kind == TableKind::Grid && corner_tails_fit(width, height, thickness, reach) {
            // Draw corner extensions in row order so the pen consumes the same random sequence.
            let mut rng = self.next_drawing_rng();
            let rows = [
                (0, -1, table.horizontal[0]),
                (height, 1, *table.horizontal.last().unwrap()),
            ];
            let columns = [
                (0, -1, table.vertical[0]),
                (width, 1, *table.vertical.last().unwrap()),
            ];
            for (y, dy, horizontal) in rows {
                for (x, dx, vertical) in columns {
                    if horizontal == TableRule::Dashed || vertical == TableRule::Dashed {
                        continue;
                    }
                    let tail = (rng.random_range(-1.0f32..1.) * reach).round() as i32;
                    if tail == 0 {
                        continue;
                    }
                    let corner = (left_inset + x, offset + y);
                    let tip = if tail > 0 {
                        (corner.0 + dx * tail, corner.1)
                    } else {
                        (corner.0, corner.1 + dy * tail.abs())
                    };
                    paths.push((vec![corner, tip], thickness));
                }
            }
        }
        paths.extend(delimiters.into_iter().map(|(points, thickness)| {
            (
                points.into_iter().map(|(x, y)| (x, y + offset)).collect(),
                thickness,
            )
        }));
        let advance = (width + left_inset + right_inset + cells.pad) as f32;
        let mut children = cells.positioned(table.kind, left_inset, offset);
        children.extend(rules);
        if let Some(delimiters) = written_delimiters {
            children.push((delimiters, 0, offset));
        }
        let mut result = Self::compose_ink(
            advance,
            children,
            paths,
            self.pen.legacy_mask,
            self.pen.record_paths,
        )?;
        if table.kind == TableKind::Matrix {
            let axis = self.glyph('x', size)?;
            result.top += (axis.top + axis.bottom() - result.top - result.bottom()) / 2;
        }
        Ok(result)
    }
}

// 与 compose 的圆笔边界一致；接近栅格上限时保留原有表框。
fn corner_tails_fit(width: i32, height: i32, thickness: i32, reach: f32) -> bool {
    let tail = reach.round() as i32;
    let padding = 2 * (thickness / 2 + tail) + 1;
    tail > 0 && Glyphs::check_size((width + padding) as u32, (height + padding) as u32).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{render::glyph::tests::book, text};

    #[test]
    fn freehand_grid_preserves_crossings_cell_ink_and_bounds() {
        check_grid("⟦ 时间 | 10 | 20 ; ── ; 温度 | 26 | 28 ⟧");
    }

    const DASHED: &str = "⟦ ╌╌ ; ┆ a ┆ b ┆ ; ╌╌ ; ┆ c ┆ d ┆ ; ╌╌ ⟧";

    #[test]
    fn freehand_grid_dashes_keep_ink_at_every_crossing() {
        check_grid(DASHED);
    }

    #[test]
    fn freehand_grid_switch_keeps_new_and_saved_layout_keys() {
        use crate::fine_edit::{Adjustments, LayoutVersion, key_for_version};
        let mut p = crate::Parameters {
            fine_edit: true,
            ..Default::default()
        };
        let key = key_for_version(DASHED, &p, LayoutVersion::Fine31);
        assert!(LayoutVersion::for_document(DASHED, &p) == LayoutVersion::Fine31);
        p.hand_drawn_tables = true;
        assert!(LayoutVersion::for_document(DASHED, &p) == LayoutVersion::Fine31);
        assert_eq!(key_for_version(DASHED, &p, LayoutVersion::Fine31), key);
        p.fine_edits = Some(Adjustments {
            key: key_for_version(DASHED, &p, LayoutVersion::Fine30),
            glyphs: vec![],
        });
        assert!(LayoutVersion::for_document(DASHED, &p) == LayoutVersion::Fine30);
    }

    fn check_grid(source: &str) {
        let book = book("李国夫手写体");
        let nodes = text::parse(source);
        let [Node::Table(table)] = nodes.as_slice() else {
            panic!()
        };
        let bounds = |g: &Glyph| (g.left, g.top, g.right(), g.bottom(), g.advance);
        for size in [12., 32., 72., 124.] {
            let mut glyphs = Glyphs::new(&book);
            glyphs.pen.naturalness = 1.;
            let cells = TableCells::measure(&mut glyphs, table, size, 0).unwrap();
            let straight = glyphs.unit(&nodes, size, 7).unwrap();
            glyphs.hand_drawn_tables = true;
            let drawn = glyphs.unit(&nodes, size, 7).unwrap();
            assert_eq!(bounds(&straight), bounds(&drawn));
            assert_ne!(straight.mask, drawn.mask);
            assert_ne!(drawn.mask, glyphs.unit(&nodes, size, 8).unwrap().mask);
            assert_eq!(drawn.mask, glyphs.unit(&nodes, size, 7).unwrap().mask);

            let top = -cells.height() / 2;
            if source == DASHED {
                // Even the shortest cell must leave a visible lift between
                // round nib marks, not just a thinner line at the centre.
                let edge = glyphs.written_rule(
                    true,
                    0,
                    &table.horizontal,
                    &cells.column_edges,
                    size,
                    (size * 0.025).round().max(1.) as i32,
                );
                for pair in cells.column_edges.windows(2) {
                    assert!(
                        (pair[0]..pair[1]).any(|x| {
                            (0..edge.mask.height())
                                .all(|y| edge.mask[((x - edge.left) as u32, y)][0] < 80)
                        }),
                        "missing pen lift at {size}px"
                    );
                }
            }
            for row in 0..=cells.rows.len() {
                for &x in &cells.column_edges {
                    let y = top + row as i32 * cells.row_height;
                    let point = ((x - drawn.left) as u32, (y - drawn.top) as u32);
                    assert!(drawn.mask[point][0] >= 210, "missing crossing {x}, {y}");
                }
            }
            for (x, y, pixel) in drawn.mask.enumerate_pixels() {
                let dx = cells
                    .column_edges
                    .iter()
                    .map(|v| (x as i32 + drawn.left - v).abs())
                    .min()
                    .unwrap();
                let dy = (y as i32 + drawn.top - top).rem_euclid(cells.row_height);
                if dx >= cells.pad && dy.min(cells.row_height - dy) >= cells.pad {
                    assert_eq!(*pixel, straight.mask[(x, y)]);
                }
            }
        }
    }

    #[test]
    fn freehand_grid_leaves_legacy_dashes_and_matrices_unchanged() {
        let book = book("李国夫手写体");
        let mut glyphs = Glyphs::new(&book);
        for source in [DASHED, "⟦ bmatrix: 1  0 | a ; 0  1 | b ⟧"] {
            let nodes = text::parse(source);
            assert!(matches!(nodes.as_slice(), [Node::Table(_)]));
            glyphs.sketched_lines = source != DASHED;
            glyphs.hand_drawn_tables = false;
            let straight = glyphs.unit(&nodes, 40., 0).unwrap();
            glyphs.hand_drawn_tables = true;
            assert_eq!(straight.mask, glyphs.unit(&nodes, 40., 0).unwrap().mask);
        }
    }

    #[test]
    fn optional_tails_respect_dimension_and_area_budgets() {
        for (w, h) in [(32760, 20), (20, 8184), (3995, 3995)] {
            assert!(Glyphs::check_size(w as u32 + 4, h as u32 + 4).is_ok());
            assert!(!corner_tails_fit(w, h, 3, 5.));
        }
        assert!(corner_tails_fit(500, 300, 3, 5.));
    }

    #[test]
    fn matrix_and_cases_rows_share_common_baseline_and_arrow_axis() {
        use crate::{MathWritingStyle, render::glyph::tests::books};
        for book in books() {
            for style in [MathWritingStyle::Neat, MathWritingStyle::Loose] {
                let make = |align: bool| {
                    let mut gs = Glyphs::new(book);
                    gs.math_writing_style = style;
                    gs.matrix_row_baselines = align;
                    gs
                };
                for source in [
                    "⟦ bmatrix: p  a  b  x² ; g  x₁  q  y³ ⟧",
                    "⟦ cases: x²-p  x≥0 ; (1+x³)/(p+q)  x<0 ⟧",
                ] {
                    let nodes = text::parse(source);
                    let [Node::Table(table)] = nodes.as_slice() else {
                        panic!("{source}")
                    };
                    let mut aligned_gs = make(true);
                    let aligned_cells =
                        TableCells::measure(&mut aligned_gs, table, 48., 0).unwrap();
                    let aligned_pad = aligned_cells.pad;
                    let aligned_rh = aligned_cells.row_height;
                    for extent in aligned_cells.row_extents.iter().flatten() {
                        assert!(
                            aligned_rh >= (extent.1 - extent.0) + 2 * aligned_pad,
                            "{} {style:?} {source}: row_height {aligned_rh} too small for {extent:?}",
                            book.primary().name().unwrap_or("unknown")
                        );
                    }
                    let cols = table.rows[0].len();
                    let aligned_pos = aligned_cells.positioned(table.kind, 0, 0);
                    let mut legacy_gs = make(false);
                    let legacy_pos = TableCells::measure(&mut legacy_gs, table, 48., 0)
                        .unwrap()
                        .positioned(table.kind, 0, 0);
                    let mut saw_legacy_drift = false;
                    for row in 0..table.rows.len() {
                        let tops: Vec<_> = aligned_pos[row * cols..(row + 1) * cols]
                            .iter()
                            .map(|(_, _, top)| *top)
                            .collect();
                        assert!(
                            tops.windows(2).all(|w| w[0] == w[1]),
                            "{} {style:?} {source} row {row}: misaligned baselines {tops:?}",
                            book.primary().name().unwrap_or("unknown")
                        );
                        let legacy_tops: Vec<_> = legacy_pos[row * cols..(row + 1) * cols]
                            .iter()
                            .map(|(_, _, top)| *top)
                            .collect();
                        if legacy_tops.windows(2).any(|w| w[0] != w[1]) {
                            saw_legacy_drift = true;
                        }
                    }
                    assert!(
                        saw_legacy_drift,
                        "{} {style:?} {source}: expected legacy path to exhibit drift",
                        book.primary().name().unwrap_or("unknown")
                    );
                }
                let seq_source =
                    "⟦ matrix: 0  →  A  ⟦ arrow: -> ; above=f ⟧  B  ⟦ arrow: -> ; below=g ⟧  C ⟧";
                let nodes = text::parse(seq_source);
                let [Node::Table(table)] = nodes.as_slice() else {
                    panic!()
                };
                let mut gs = make(true);
                let pos = TableCells::measure(&mut gs, table, 48., 0)
                    .unwrap()
                    .positioned(table.kind, 0, 0);
                let tops: Vec<_> = pos.iter().map(|(_, _, top)| *top).collect();
                assert!(
                    tops.windows(2).all(|w| w[0] == w[1]),
                    "{} {style:?}: exact-sequence arrows misaligned {tops:?}",
                    book.primary().name().unwrap_or("unknown")
                );

                let grid_nodes = text::parse("⟦ X | 0  1 ; ── ; P | (8)/(15)  (1)/(3) ⟧");
                let aligned_grid = make(true).unit(&grid_nodes, 48., 7).unwrap();
                let legacy_grid = make(false).unit(&grid_nodes, 48., 7).unwrap();
                assert_eq!(aligned_grid.mask, legacy_grid.mask);
                assert_eq!(
                    (aligned_grid.left, aligned_grid.top, aligned_grid.advance),
                    (legacy_grid.left, legacy_grid.top, legacy_grid.advance)
                );
            }
        }
    }
}
