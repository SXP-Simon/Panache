//! A solid circuit junction carries information even with text compensation
//! switched off. Thinning the disk to a dash hides it inside a crossing wire.
use super::{Kind, Stroke, invalid, over_limit, round_mm};
use crate::{Cancellation, Result};
use std::f64::consts::{PI, TAU};

pub(super) fn fill(
    [[x, y], u, v]: [[f64; 2]; 3],
    pen: f64,
    remaining: usize,
    color: [u8; 3],
    cancel: &Cancellation,
) -> Result<Stroke> {
    let (a, b) = (u[0] - x, u[1] - y);
    let (c, d) = (v[0] - x, v[1] - y);
    // Longest radius of the transformed disk (largest singular value).
    let radius = ((a + d).hypot(b - c) + (a - d).hypot(b + c)) / 2.;
    if !radius.is_finite() || radius <= 0. {
        return Err(invalid("电路接点过小，请调大纸宽"));
    }
    // Inset by just under a pen radius. With a thick nib retain a small
    // loop inside the source disk rather than collapsing it to a point.
    let outer = (radius - 0.48 * pen).max((0.38 * pen).min(0.75 * radius));
    let rings = (outer / (0.82 * pen)).ceil() as usize;
    // Polygon sagitta <= min(0.01 mm, 4% of pen diameter).
    let error = 0.01_f64.min(0.04 * pen);
    let steps = (PI * (outer / (2. * error)).sqrt()).ceil().max(16.) as usize;
    if remaining < 2 || rings > (remaining - 1) / (steps + 1) {
        return Err(over_limit("电路接点笔路过密，请减小纸宽或改用中心线模式"));
    }
    // A single pen-down movement from the centre through overlapping rings.
    let mut pts = Vec::with_capacity(1 + rings * (steps + 1));
    pts.push([round_mm(x), round_mm(y)]);
    for ring in 1..=rings {
        cancel.check()?;
        let scale = (outer / radius) * (ring as f64 / rings as f64);
        for i in 0..=steps {
            let (sin, cos) = (TAU * i as f64 / steps as f64).sin_cos();
            pts.push([
                round_mm(x + scale * (cos * a + sin * c)),
                round_mm(y + scale * (cos * b + sin * d)),
            ]);
        }
    }
    pts.dedup();
    if pts.len() < 2 {
        return Err(invalid("电路接点过小，请调大纸宽"));
    }
    Ok(Stroke {
        pts,
        closed: false,
        kind: Kind::Native,
        pressure: Vec::new(),
        color,
        is_dot_dab: false,
        widths: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dense_fills_obey_the_page_point_budget_and_stay_in_their_ellipse() {
        let cancel = Cancellation::default();
        let ellipse = [[8., 9.], [8., 12.], [6., 9.]];
        let stroke = fill(ellipse, 0.1, 100_000, [0, 0, 0], &cancel).unwrap();
        assert_eq!(stroke.pts[0], ellipse[0]);
        assert!(
            stroke
                .pts
                .iter()
                .all(|&[x, y]| { ((x - 8.) / 2.).powi(2) + ((y - 9.) / 3.).powi(2) <= 1. })
        );
        let err = fill(ellipse, 0.1, stroke.pts.len() - 1, [0, 0, 0], &cancel)
            .err()
            .expect("budget must be checked before allocating rings");
        assert_eq!(err.code, "writerstudio_limit");
    }

    #[test]
    fn rotated_junction_is_quantized_after_choosing_its_rings() {
        // On 148 mm / 1464 px paper, 4.5 px is 0.454918 mm. Rounding the
        // three basis points first inflates the radius past the 0.455 mm
        // threshold for two rings with a 0.35 mm nib.
        let (sin, cos) = 17_f32.to_radians().sin_cos();
        let (x, y) = (17., 56.);
        let mut native = crate::render::plotter::Lines::default();
        native.dots.push([
            (x, y),
            (x + 4.5 * cos, y + 4.5 * sin),
            (x - 4.5 * sin, y + 4.5 * cos),
        ]);
        let project = super::super::trace_page(
            &image::RgbaImage::new(1464, 200),
            148.,
            super::super::Pen::default(),
            native,
            255,
            255,
            None,
            &[],
            &Cancellation::default(),
        )
        .unwrap();
        let pts = &project.strokes[0].pts;
        assert_eq!(pts[0], [1.7691, 14.5069]);
        assert_eq!(pts.len(), 1 + 17); // Start at the centre, then one closed ring.
        assert_eq!(pts[1], *pts.last().unwrap());
        assert!(pts.iter().flatten().all(|&p| p == round_mm(p)));
    }
}
