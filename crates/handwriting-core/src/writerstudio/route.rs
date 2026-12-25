//! WriterStudio's document exporter uses reading order. It merges nearby
//! endpoints within one object, then visits the resulting chains in file order.
use super::{Project, Stroke};
use crate::{Cancellation, Result};
use std::collections::{HashMap, VecDeque};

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
    for (i, s) in strokes.iter().enumerate() {
        if i % 512 == 0 {
            cancel.check()?;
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
    let mut batches = groups(strokes, cancel)?;
    // Sort by approximate rows first, so that a far-away table frame or
    // the next paragraph does not compete with every letter on the page.
    batches.sort_by_cached_key(|g| {
        let (mut l, mut t, mut r, mut b) = (width_mm, height_mm, 0.0_f64, 0.0_f64);
        for &[x, y] in g.iter().flat_map(|&i| &strokes[i].pts) {
            l = l.min(x);
            r = r.max(x);
            t = t.min(y);
            b = b.max(y);
        }
        (
            ((height_mm - 0.5 * (t + b)) / 9.) as i32,
            ((l + r) * 5000.).round() as i32,
        )
    });
    let mut queue = VecDeque::from(batches);
    let mut order = Vec::with_capacity(strokes.len());
    let mut last = start_at;
    while !queue.is_empty() {
        if queue.len() % 256 == 0 {
            cancel.check()?;
        }
        // A bounded lookahead with a small penalty for skipping a group.
        // An entire path keeps its direction, even if its end is nearer.
        let (index, _) = queue
            .iter()
            .take(96)
            .enumerate()
            .map(|(i, g)| {
                let d = distance(last, strokes[g[0]].pts[0]);
                (i, d + 0.05 * i as f64)
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap();
        let batch = queue.remove(index).unwrap();
        last = *strokes[*batch.last().unwrap()].pts.last().unwrap();
        order.extend(batch);
    }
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
            });
            strokes.push(Stroke {
                pts: vec![[10., y], [15., y]],
                closed: false,
                kind,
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
}
