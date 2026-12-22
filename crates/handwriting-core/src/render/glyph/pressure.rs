//! Width and ink lift on a continuous pen-down trajectory. Distances are in paper pixels.
use super::{PenGesture, stroke::contact_segment_alpha};
use image::GrayImage;

pub(super) const MIN_NIB: f32 = 1.35;
pub(super) const MAX_WEIGHT: f32 = 1.18;
type Point = (f32, f32);

fn interpolate(a: Point, b: Point, t: f32) -> Point {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// Return false for short taps, retaining their original circular footprint.
pub(super) fn draw(
    mask: &mut GrayImage,
    path: &[Point],
    local: impl Fn(Point) -> Point,
    diameter: f32,
    touch: Option<PenGesture>,
    stroke: usize,
) -> bool {
    let mut distances = Vec::with_capacity(path.len());
    let mut length = 0.;
    distances.push(0.);
    for pair in path.windows(2) {
        length += (pair[1].0 - pair[0].0).hypot(pair[1].1 - pair[0].1);
        distances.push(length);
    }
    if length <= diameter * 3. || diameter <= MIN_NIB {
        return false;
    }
    // Two cursors advance monotonically. Sampling either side of the nib by
    // arc length keeps speed independent of the number of Bezier samples.
    let point_at = |i: &mut usize, s: f32| {
        while *i + 1 < path.len() && distances[*i + 1] <= s {
            *i += 1;
        }
        if *i + 1 == path.len() {
            return path[*i];
        }
        let t = (s - distances[*i]) / (distances[*i + 1] - distances[*i]);
        interpolate(path[*i], path[*i + 1], t)
    };
    let (mut back, mut ahead) = (0, 0);
    let reach = (diameter * 2.8).min(length * 0.24);
    let strength = smooth((diameter - MIN_NIB) / 1.2) * smooth((length / diameter - 3.) / 5.);
    let mut sample = |p: Point, s: f32| -> (f32, f32) {
        let a = point_at(&mut back, (s - reach).max(0.));
        let b = point_at(&mut ahead, (s + reach).min(length));
        let (dx, dy) = (p.0 - a.0, p.1 - a.1);
        let (ex, ey) = (b.0 - p.0, b.1 - p.1);
        let norm = dx.hypot(dy) * ex.hypot(ey);
        let turn = if norm > 0.001 {
            (1. - (dx * ex + dy * ey) / norm).clamp(0., 1.)
        } else {
            0.
        };
        let entry = smooth(s / (1.6 * reach));
        let exit = smooth((length - s) / (2.0 * reach));
        let speed = entry * exit * (1. - turn);
        let variation = touch.map_or(0., |g| g.contact(s / length, stroke));
        // Gel/rollerball feel: slight settle on touch-down and corners, modest
        // lightening on straights, and a gentle taper + ink fade on liftoff
        // instead of sharp calligraphy needle spikes.
        let load = 0.07 * (1. - entry) + 0.10 * turn - 0.06 * speed - 0.28 * (1. - exit);
        let weight = (1. + variation + strength * load).clamp(0.72, MAX_WEIGHT);
        let nib = (diameter * weight).clamp(1., diameter * MAX_WEIGHT);
        let lift = 1. - exit;
        let opacity = (1. - strength * 0.45 * lift * lift).clamp(0.52, 1.);
        (nib, opacity)
    };
    let (mut nib, mut op) = sample(path[0], 0.);
    let mut before = local(path[0]);
    for (pair, ends) in path.windows(2).zip(distances.windows(2)) {
        let span = ends[1] - ends[0];
        if span <= 0. {
            continue;
        }
        // Preserve every original corner and subdivide long straight strokes.
        let steps = (span / diameter).ceil() as usize;
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            let p = interpolate(pair[0], pair[1], t);
            let (next_nib, next_op) = sample(p, ends[0] + span * t);
            let after = local(p);
            contact_segment_alpha(
                mask,
                before,
                after,
                [nib, next_nib],
                [op, next_op],
                0.,
                false,
            );
            before = after;
            nib = next_nib;
            op = next_op;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pressure_tracks_travel_corner_and_lift_even_with_duplicate_samples() {
        let render = |path: &[Point]| {
            let mut mask = GrayImage::new(120, 110);
            assert!(draw(&mut mask, path, |p| p, 4., None, 0));
            mask
        };
        let mask = render(&[(8., 10.), (104., 10.), (104., 98.)]);
        let dense = render(&[(8., 10.), (48., 10.), (48., 10.), (104., 10.), (104., 98.)]);
        assert_eq!(mask, dense);
        let across = |x| (0..20).map(|y| u32::from(mask[(x, y)][0])).sum::<u32>();
        let down = |y| (90..120).map(|x| u32::from(mask[(x, y)][0])).sum::<u32>();
        assert!(across(8) > across(52) + 80);
        assert!(across(100) > across(52) + 80);
        assert!(down(54) > down(98) + 255);
        assert!((8..=104).all(|x| mask[(x, 10)][0] == 255));
        assert!((10..=78).all(|y| mask[(104, y)][0] == 255));
        // Liftoff tip gently fades opacity rather than ending in a hard needle spike.
        assert!(mask[(104, 98)][0] < 220 && mask[(104, 98)][0] >= 120);
    }

    #[test]
    fn small_nibs_and_individual_taps_use_the_original_ink() {
        let mut mask = GrayImage::new(40, 20);
        for (length, diameter) in [(25., 1.3), (2., 4.)] {
            assert!(!draw(
                &mut mask,
                &[(1., 2.), (length, 2.)],
                |p| p,
                diameter,
                None,
                0
            ));
        }
        assert!(mask.iter().all(|&a| a == 0));
    }
}
