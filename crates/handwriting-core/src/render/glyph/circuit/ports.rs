//! Smooth only open terminals sent to the plotter. The screen continues to
//! use the original pixel path and every ordinary wire retains its endpoints.
use std::collections::{BTreeMap, BTreeSet};

type Pixel = (i32, i32);
type Contacts = BTreeSet<Pixel>;
pub(super) type PortRings = BTreeMap<Pixel, Contacts>;

// Each wire must keep its own cut point, even if two branches arrive
// less than one sample apart. Smooth only the parts between those pins.
pub(super) fn pinned(pixels: &[Pixel], contacts: Contacts) -> Vec<(f32, f32)> {
    // circle_points repeats its first point. Work on one open copy.
    let n = pixels.len() - 1;
    debug_assert!(n >= 4 && pixels[0] == pixels[n]);
    let mut smooth = pixels[..n]
        .iter()
        .map(|&(x, y)| (x as f32, y as f32))
        .collect::<Vec<_>>();
    // A circular [1, 2, 1] filter removes pixel corners. Nine passes
    // spread each sample by about two of the forty steps (standard
    // deviation sqrt(9/2)), leaving the slower hand-drawn variation.
    let mut work = smooth.clone();
    for _ in 0..9 {
        for i in 0..n {
            let (a, b) = smooth[(i + n - 1) % n];
            let (c, d) = smooth[(i + 1) % n];
            work[i] = (
                0.25 * (a + c) + 0.5 * smooth[i].0,
                0.25 * (b + d) + 0.5 * smooth[i].1,
            );
        }
        std::mem::swap(&mut smooth, &mut work);
    }

    let mut pins = vec![None; n];
    for (x, y) in contacts {
        let at = (x as f32, y as f32);
        let distance = |i: usize| {
            let (a, b) = smooth[i];
            (a - at.0).hypot(b - at.1)
        };
        let best = (0..n)
            .filter(|&i| pins[i].is_none())
            .min_by(|&i, &j| distance(i).total_cmp(&distance(j)));
        if let Some(i) = best {
            pins[i] = Some(at);
        }
    }
    let mut path = Vec::with_capacity(n + 1);
    for (i, &(x, y)) in smooth.iter().enumerate() {
        if let Some(at) = pins[i] {
            path.push(at);
            continue;
        }
        // Twenty samples suffice for the small loop. Keep every pin
        // above even when it falls between two of these samples.
        if i % 2 == 1 {
            continue;
        }
        // Blend offsets, not absolute positions, over a quarter turn.
        // The smoothed sample itself always has weight one.
        let (mut dx, mut dy, mut sum) = (0., 0., 1.);
        for step in 1..=n / 4 {
            for j in [(i + step) % n, (i + n - step) % n] {
                if let Some((a, b)) = pins[j] {
                    let w = ((n / 4 + 1) as f32 / step as f32 - 1.).powi(2);
                    dx += (a - smooth[j].0) * w;
                    dy += (b - smooth[j].1) * w;
                    sum += w;
                }
            }
        }
        path.push((x + dx / sum, y + dy / sum));
    }
    path.push(path[0]);
    path
}
