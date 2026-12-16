//! Calculus symbols share the primary pen, including at the local script size.
use super::{Glyph, MathPen, Stroke, quadratic_stroke};
use crate::{Result, render::glyph::PenGesture};

impl MathPen {
    pub(in crate::render::glyph) fn calculus(
        &self,
        c: char,
        size: f32,
        gesture: Option<PenGesture>,
    ) -> Result<Option<Glyph>> {
        #[rustfmt::skip]
        let (scale, advance, strokes): (f32, f32, &[Stroke]) = match c {
            // Lead down to a rounded, off-centre turn. A separate shallow sweep
            // spans both shoulders and projects just beyond the right one.
            '∇' => (0.91, 1.02, &[
                &[(8, -89), (22, -64), (40, -13), (44, 0), (49, -11), (71, -51), (90, -94)],
                &[(1, -89), (21, -91), (44, -90), (69, -89), (99, -96)],
            ]),
            // The high left entry rolls over to the right and comes back around
            // a closed bowl, leaving a distinct gap above it even in a fraction.
            '∂' => (0.96, 0.74, &[
                &[(14, -84), (40, -108), (57, -90), (75, -71), (58, -29),
                  (47, 0), (22, -3), (0, -6), (7, -31), (14, -56), (39, -55),
                  (57, -54), (62, -40)],
            ]),
            // The rising crossbar clears the arch instead of cutting it in two.
            'ℏ' => (1.0, 0.81, &[
                &[(33, -101), (21, -51), (12, -2)],
                &[(16, -21), (33, -60), (54, -58), (76, -58), (65, -21), (58, 3), (78, -7)],
                &[(1, -70), (25, -77), (54, -88)],
            ]),
            _ => return Ok(None),
        };
        let h = self.cap * size * scale;
        let width = advance * h;
        let mut paths: Vec<_> = strokes.iter().map(|s| quadratic_stroke(s, h)).collect();
        if let Some(touch) = gesture {
            // Move joined strokes together so the arch, bowl and shoulders survive.
            for (x, y) in paths.iter_mut().flatten() {
                let rise = -*y / h;
                *x += h * (touch.entry() * rise * 0.05 + touch.exit() * (1. - rise) * 0.04);
                *y -= h * touch.exit() * (*x / width - 0.5) * 0.05;
            }
        }
        self.style_paths(
            size,
            width,
            self.axis * size,
            &mut paths,
            gesture.map(|g| g.hand),
        );
        self.draw_contact(self.thickness(size), width + size * 0.08, &paths, gesture)
            .map(Some)
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        render::glyph::{
            Glyphs,
            tests::{book, loose_glyphs},
        },
        text::{self, Node},
    };
    use image::{GrayImage, Luma};
    use imageproc::region_labelling::{Connectivity, connected_components};

    fn regions(mask: &GrayImage, ink: bool) -> u32 {
        let padded = GrayImage::from_fn(mask.width() + 2, mask.height() + 2, |x, y| {
            let inside = x > 0 && y > 0 && x <= mask.width() && y <= mask.height();
            Luma([u8::from((inside && mask[(x - 1, y - 1)][0] >= 96) == ink)])
        });
        let adjacent = if ink {
            Connectivity::Eight
        } else {
            Connectivity::Four
        };
        let labels = connected_components(&padded, adjacent, Luma([0]));
        let mut areas = vec![0; 1 + *labels.iter().max().unwrap() as usize];
        for &label in labels.iter() {
            areas[label as usize] += 1;
        }
        // A single antialiased pixel near the point is not another opening.
        areas[1..].iter().filter(|&&area| ink || area > 1).count() as u32
    }

    #[test]
    fn calculus_keeps_closed_bowls_crossbars_and_script_spacing() {
        for name in ["李国夫手写体", "青叶手写体", "云烟体", "霞鹜文楷"] {
            let fonts = book(name);
            for mut glyphs in [Glyphs::new(&fonts), loose_glyphs(&fonts)] {
                for size in [18., 36., 72.] {
                    for c in ['∇', '∂', 'ℏ'] {
                        for i in 0..6 {
                            let glyph = glyphs.unit(&[Node::Char(c)], size, i).unwrap();
                            let case = format!("{name} {size} {c} {i}");
                            assert_eq!(regions(&glyph.mask, true), 1, "{case}");
                            if c != 'ℏ' {
                                assert_eq!(regions(&glyph.mask, false), 2, "{case}");
                            } else if size >= 36. {
                                // A crossbar extends farther left than the top of the stem.
                                let (w, h) = glyph.mask.dimensions();
                                let left = |rows: std::ops::Range<u32>| {
                                    (0..w)
                                        .find(|&x| {
                                            rows.clone().any(|y| glyph.mask[(x, y)][0] >= 96)
                                        })
                                        .unwrap()
                                };
                                assert!(left(h / 8..h / 2) + w / 6 < left(0..h / 8), "{case}");
                            }
                            assert_eq!(
                                glyph.mask,
                                glyphs.unit(&[Node::Char(c)], size, i).unwrap().mask
                            );
                        }
                    }
                    for source in ["∇²", "∂_(x)", "ℏ²"] {
                        let (_, parts) = glyphs
                            .sequence_parts(&text::parse(source), size, 0, true)
                            .unwrap();
                        let [(base, x, _), (index, at, _)] = &parts[..] else {
                            panic!("{source}")
                        };
                        assert!(x + base.right() < at + index.left, "{name} {size} {source}");
                        assert!(
                            index.ink && index.mask.height() < base.mask.height(),
                            "{name} {size} {source}"
                        );
                    }
                }
            }
        }
    }
}
