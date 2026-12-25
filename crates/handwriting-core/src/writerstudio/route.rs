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

impl Project {
    pub(super) fn arrange(&mut self, cancel: &Cancellation) -> Result<()> {
        let mut batches = groups(&self.strokes, cancel)?;
        // Sort by approximate rows first, so that a far-away table frame or
        // the next paragraph does not compete with every letter on the page.
        batches.sort_by_cached_key(|g| {
            let (mut l, mut t, mut r, mut b) = (self.width_mm, self.height_mm, 0.0_f64, 0.0_f64);
            for &[x, y] in g.iter().flat_map(|&i| &self.strokes[i].pts) {
                l = l.min(x);
                r = r.max(x);
                t = t.min(y);
                b = b.max(y);
            }
            (
                ((self.height_mm - 0.5 * (t + b)) / 9.) as i32,
                ((l + r) * 5000.).round() as i32,
            )
        });
        let mut queue = VecDeque::from(batches);
        let mut order = Vec::with_capacity(self.strokes.len());
        let mut last = [0., self.height_mm];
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
                    let d = distance(last, self.strokes[g[0]].pts[0]);
                    (i, d + 0.05 * i as f64)
                })
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .unwrap();
            let batch = queue.remove(index).unwrap();
            last = *self.strokes[*batch.last().unwrap()].pts.last().unwrap();
            order.extend(batch);
        }
        let original: Vec<_> = (0..self.strokes.len()).collect();
        if travel(&self.strokes, &order) < travel(&self.strokes, &original) {
            let mut items: Vec<_> = self.strokes.drain(..).map(Some).collect();
            self.strokes
                .extend(order.into_iter().map(|i| items[i].take().unwrap()));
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
}
