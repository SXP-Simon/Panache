use super::{PenGesture, quadratic_stroke};

pub(super) fn exists(h: f32, hand: u8, legacy: bool) -> Vec<Vec<(f32, f32)>> {
    let (entry, middle, reach, rise, heel) = match hand {
        0 => (3, 3, 26, 3, 4),
        1 => (7, -1, 17, 9, 12),
        2 => (1, 5, 22, 1, 5),
        _ => (0, -4, 15, 5, 9),
    };
    let joint = (64, middle);
    let mut spine = quadratic_stroke(
        &[
            (entry, -40),
            (28, -45),
            (59, -44),
            (63, -45),
            (63, -40),
            (63, -24),
            joint,
        ],
        h,
    );
    // The fast hand takes a narrow out-and-back detour along the middle
    // bar. Both halves of the spine still meet at the same joint.
    if hand == 0 {
        spine.extend(quadratic_stroke(
            &[
                joint,
                (42, middle + 1),
                (reach, middle + rise),
                if legacy {
                    (45, middle + 3)
                } else {
                    (42, middle + 1)
                },
                joint,
            ],
            h,
        ));
    }
    spine.extend(quadratic_stroke(
        &[
            joint,
            (65, 19),
            (67, 36),
            (68, 41),
            (60, 42),
            (39, 41),
            (heel, 35),
        ],
        h,
    ));
    let mut paths = vec![spine];
    if hand != 0 {
        let tip = if hand == 3 { 69 } else { 64 };
        paths.push(quadratic_stroke(
            &[
                (reach, middle + rise),
                (43, middle + rise / 2),
                (tip, middle),
            ],
            h,
        ));
    }
    paths
}

pub(super) fn adjust_arm_reach(h: f32, gesture: PenGesture, paths: &mut [Vec<(f32, f32)>]) {
    for (x, y) in paths.iter_mut().flatten() {
        let u = *x / h;
        let v = *y / h;
        let down = (v + 0.5).clamp(0., 1.);
        // Vary how far the hand sweeps left; the spine stays put.
        let free_arm = (1. - u / 0.60).clamp(0., 1.);
        *x += h * free_arm * 0.10 * ((1. - down) * gesture.entry() + down * gesture.exit());
    }
}

#[cfg(test)]
mod tests {
    use super::exists;
    use crate::{FontBook, MathWritingStyle, Parameters, render::glyph::Glyphs, text::Node};
    use std::path::PathBuf;

    #[test]
    fn folded_quantifiers_keep_the_spine_and_middle_arm() {
        for hand in 0..4 {
            let bars = exists(100., hand, false);
            let points = || bars.iter().flatten().copied();
            // A 3 swings out and back between the arms. The quantifier's
            // downstroke stays close to one line on both sides of its bar.
            for (lo, hi) in [(-32., -11.), (15., 34.)] {
                let side: Vec<_> = points().filter(|p| (lo..hi).contains(&p.1)).collect();
                assert!(side.len() >= 3 && side.iter().all(|p| (60. ..=70.).contains(&p.0)));
            }
            assert!(points().any(|(x, y)| x <= 26. && y.abs() <= 11.));
        }
    }

    #[test]
    fn loose_quantifiers_and_capitals_read_at_text_and_script_sizes() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets");
        for name in ["李国夫手写体", "悠哉手写体", "霞鹜文楷"] {
            let bytes = std::fs::read(root.join(format!("{name}.ttf"))).unwrap();
            let book = FontBook::new(&bytes, &[]).unwrap();
            for seed in 0..8 {
                let mut glyphs = Glyphs::with_parameters(
                    &book,
                    &Parameters {
                        math_writing_style: MathWritingStyle::Loose,
                        seed,
                        ..Parameters::default()
                    },
                )
                .unwrap();
                for size in [18., 44., 72.] {
                    for c in ['∃', 'Σ'] {
                        let mask = glyphs.unit(&[Node::Char(c)], size, 1).unwrap().mask;
                        let ink = || mask.enumerate_pixels().filter(|p| p.2[0] >= 96);
                        let (left, top, right, bottom) = ink()
                            .fold((u32::MAX, u32::MAX, 0, 0), |(l, t, r, b), (x, y, _)| {
                                (l.min(x), t.min(y), r.max(x), b.max(y))
                            });
                        let width = (right - left) as f32;
                        let row = |f: f32| top + (f * (bottom - top) as f32).round() as u32;
                        let band = |lo, hi| {
                            ink()
                                .filter(|p| (row(lo)..=row(hi)).contains(&p.1))
                                .fold((f32::INFINITY, f32::NEG_INFINITY), |(l, r), (x, _, _)| {
                                    (l.min(x as f32), r.max(x as f32))
                                })
                        };
                        let context = format!("{name} {size} {c} seed {seed}");
                        for (l, r) in [band(0., 0.20), band(0.80, 1.)] {
                            assert!(r - l + 1. >= width * 0.51, "{context} lost a bar");
                        }
                        if c == '∃' {
                            let (l, r) = band(0.38, 0.64);
                            assert!(r - l + 1. >= width * 0.42, "{context} lost the middle arm");
                            let upper = band(0.24, 0.29).1;
                            let lower = band(0.70, 0.75).1;
                            let joint = band(0.46, 0.52).1;
                            assert!(
                                (joint - (upper + lower) / 2.).abs() <= 1. + 0.08 * width,
                                "{context} pinched the spine into a 3"
                            );
                        } else {
                            // Follow the left edge of the diagonal. At script
                            // sizes a hooked terminal can share its scanline.
                            let waist = [0.39, 0.45, 0.50, 0.55]
                                .into_iter()
                                .map(|y| band(y, y).0)
                                .fold(f32::NEG_INFINITY, f32::max);
                            let above = band(0.27, 0.27).0;
                            let below = band(0.73, 0.73).0;
                            assert!(
                                waist.is_finite()
                                    && waist + 1. >= (above + below) / 2. + width * 0.13,
                                "{context} lost its diagonal return"
                            );
                        }
                    }
                }
            }
        }
    }
}
