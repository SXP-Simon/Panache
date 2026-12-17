//! The paper font's 一 supplies the relative widths of a horizontal stroke.
//! Keep the writer's gesture, borrowing a little of the font's upward sweep.
use super::{Glyph, Glyphs, PenGesture};
use crate::{Result, fine_edit::LayoutVersion};
use fontdue::Font;

pub(super) const MAX_CHANGE: f32 = 0.24;

pub(super) struct RuleProfile {
    weight: [f32; 9],
    rise: f32,
    legacy_blend: bool,
}

impl RuleProfile {
    fn sample(font: &Font, edition: LayoutVersion) -> Option<Self> {
        if font.lookup_glyph_index('一') == 0 {
            return None;
        }
        let (m, mask) = font.rasterize('一', 128.);
        if m.width < 40 || m.height == 0 || m.height > m.width / 2 {
            return None;
        }
        // Exclude both round caps. Average across a narrow band so an
        // individual edge pixel cannot set the weight of the whole line.
        let mut samples = [0.; 9];
        let mut centres = [0.; 9];
        for (i, sample) in samples.iter_mut().enumerate() {
            let x = (i + 1) * m.width / 10;
            let mut ink = 0.;
            for (y, row) in mask.chunks_exact(m.width).enumerate() {
                let alpha = row[x - 2..=x + 2]
                    .iter()
                    .map(|&v| f32::from(v))
                    .sum::<f32>();
                ink += alpha;
                centres[i] += alpha * y as f32;
            }
            *sample = ink / (255. * 5.);
            centres[i] /= ink.max(1.);
        }
        let mean = samples.iter().sum::<f32>() / samples.len() as f32;
        if mean < 1. || samples.iter().any(|&v| v < 0.35 * mean || v > 2. * mean) {
            return None;
        }
        for v in &mut samples {
            *v = (*v / mean - 1.).clamp(-MAX_CHANGE, MAX_CHANGE);
        }
        let rise = ((centres[0] - centres[8]) / (0.8 * m.width as f32)).clamp(0., 0.2);
        samples.iter().any(|v| v.abs() > 0.08).then_some(Self {
            weight: samples,
            rise,
            legacy_blend: edition == LayoutVersion::Fine29,
        })
    }
}

pub(super) struct RuleStroke<'a> {
    profile: &'a RuleProfile,
    start: f32,
    span: f32,
    strength: f32,
}

impl RuleStroke<'_> {
    fn tilt(&self, points: &mut [(f32, f32)], size: f32, roof: bool) {
        let axis = points[0].1;
        let clearance = (size * 0.08).round().max(2.) - 1.5;
        let limit = if roof { size * 0.12 } else { 2. * clearance };
        let pivot = if roof { 0. } else { 0.5 };
        let rise = (self.span * self.profile.rise).min(limit);
        let blend = 0.68 * self.strength * (self.profile.rise / 0.10).min(1.);
        let offset = |x: f32| (x - self.start) / self.span - pivot;
        if self.profile.legacy_blend {
            // Fine29 pulled every point towards the chord, reducing the bow.
            for (x, y) in points {
                *y += blend * (axis - rise * offset(*x) - *y);
            }
            return;
        }

        // Add one slope to the whole stroke. Its deviation from the chord
        // then stays intact, including the writer's landing and release.
        let mut lift = blend * rise;
        if roof {
            let end = points.last().unwrap().1;
            lift = lift.min((limit + end - axis).max(0.));
        } else {
            // Limit the slope, never individual points. Even a swept bar
            // must stay inside the gap reserved by extend_rule.
            for &(x, y) in points.iter() {
                let t = offset(x);
                if t != 0. {
                    let room = clearance + (y - axis) * t.signum();
                    lift = lift.min(room.max(0.) / t.abs());
                }
            }
        }
        for (x, y) in points {
            *y -= lift * offset(*x);
        }
    }

    pub(super) fn change(&self, x: f32) -> f32 {
        let t = ((x - self.start) / self.span).clamp(0., 1.);
        let pos = t * 8.;
        let i = (pos as usize).min(7);
        let w = &self.profile.weight;
        // Keep the original nib through the hook and at lift-off. The outer
        // radical measures the inner roof's actual ink, including its cap.
        let envelope = (t.min(1. - t) * 10.).min(1.);
        self.strength * envelope * (w[i] + (w[i + 1] - w[i]) * (pos - i as f32))
    }
}

impl Glyphs<'_> {
    pub(crate) fn sample_math_rules(&mut self, edition: LayoutVersion) {
        self.rule = RuleProfile::sample(self.book.primary(), edition);
    }

    pub(super) fn draw_rule(
        &self,
        diameter: f32,
        advance: f32,
        mut path: Vec<(f32, f32)>,
        touch: PenGesture,
        join: usize,
        size: f32,
    ) -> Result<Glyph> {
        let start = path[join].0;
        let span = path.last().expect("rule has an endpoint").0 - start;
        let rule = self
            .rule
            .as_ref()
            .filter(|_| diameter > 1.5 && span > diameter * 6.)
            .map(|profile| RuleStroke {
                profile,
                start,
                span,
                strength: (diameter - 1.5).min(1.),
            });
        if let Some(r) = &rule {
            r.tilt(&mut path[join..], size, join != 0);
        }
        self.pen
            .draw_paths(diameter, advance, &[path], Some(touch), rule)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        FontBook,
        render::glyph::tests::{book, loose_glyphs},
    };

    #[test]
    fn tilt_preserves_the_deviation_of_each_gesture_from_its_chord() {
        let profile = RuleProfile {
            weight: [0.; 9],
            rise: 0.16,
            legacy_blend: false,
        };
        let rule = RuleStroke {
            profile: &profile,
            start: 4.,
            span: 108.,
            strength: 1.,
        };
        for roof in [false, true] {
            let mut tilted = false;
            let mut curved = false;
            for hand in 0..4 {
                for entry in [-7, -3, 1, 5] {
                    for exit in [-5, 1, 7] {
                        let touch = PenGesture { hand, entry, exit };
                        let mut path = if roof {
                            vec![(2., 15.), (4., 12.)]
                        } else {
                            vec![(4., 12.)]
                        };
                        touch.extend_rule(&mut path, 112., 48., true);
                        let points = &mut path[usize::from(roof)..];
                        let original = points.to_vec();
                        rule.tilt(points, 48., roof);
                        let last = points.len() - 1;
                        if roof {
                            assert_eq!(points[0], original[0]);
                        }
                        tilted |= points[last].1 < original[last].1 - 0.5;
                        for (i, &(x, y)) in points.iter().enumerate() {
                            if !roof {
                                assert!((y - 12.).abs() <= 2.50001);
                            }
                            let t = (x - rule.start) / rule.span;
                            let bow =
                                |p: &[(f32, f32)]| p[i].1 - (p[0].1 * (1. - t) + p[last].1 * t);
                            curved |= bow(&original).abs() > 0.8;
                            assert!((bow(points) - bow(&original)).abs() < 0.00001);
                        }
                    }
                }
            }
            assert!(tilted && curved);
        }
    }

    #[test]
    fn sample_respects_the_primary_font_and_ignores_flat_or_missing_strokes() {
        let kai =
            RuleProfile::sample(book("神韵英子楷书").primary(), LayoutVersion::Fine30).unwrap();
        assert!(kai.rise > 0.1 && kai.weight[0] < -0.15 && kai.weight[8] > 0.15);
        let running =
            RuleProfile::sample(book("志莽行书").primary(), LayoutVersion::Fine30).unwrap();
        assert!(running.weight[1] > running.weight[5] && running.weight[8] > running.weight[5]);
        let latin = FontBook::new(
            include_bytes!("../../../assets/latin/Handlee-Regular.ttf"),
            &[],
        )
        .unwrap();
        for font in [latin, book("霞鹜漫黑"), book("霞鹜文楷")] {
            assert!(RuleProfile::sample(font.primary(), LayoutVersion::Fine30).is_none());
        }
    }

    #[test]
    fn nested_roofs_and_fraction_bars_stay_connected_and_clear_of_operands() {
        use image::{GrayImage, Luma};
        use imageproc::region_labelling::{Connectivity, connected_components};
        for name in ["志莽行书", "神韵英子楷书"] {
            let font = book(name);
            for mut gs in [Glyphs::new(&font), loose_glyphs(&font)] {
                gs.written_math = true;
                gs.sample_math_rules(LayoutVersion::Fine30);
                for source in ["√(√(1))", "(1)/(1)"] {
                    let nodes = crate::text::parse(source);
                    for size in [24., 36., 48., 72.] {
                        for index in 0..8 {
                            let g = gs.unit(&nodes, size, index).unwrap();
                            let ink =
                                GrayImage::from_fn(g.mask.width(), g.mask.height(), |x, y| {
                                    Luma([u8::from(g.mask[(x, y)][0] >= 96)])
                                });
                            let labels = connected_components(&ink, Connectivity::Eight, Luma([0]));
                            assert_eq!(
                                labels.as_raw().iter().max(),
                                Some(&3),
                                "{name} {source} {size} {index}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn bars_and_roofs_follow_the_font_without_changing_advance_or_tiny_strokes() {
        let font = book("神韵英子楷书");
        for loose in [false, true] {
            for source in ["(x+y)/(z)", "√(a²+b²)", "√(1+√(x))", "∫"] {
                let node = &crate::text::parse(source)[0];
                let draw = |enabled, size| {
                    let mut gs = if loose {
                        loose_glyphs(&font)
                    } else {
                        Glyphs::new(&font)
                    };
                    gs.written_math = true;
                    if enabled {
                        gs.sample_math_rules(LayoutVersion::Fine30);
                    }
                    gs.node(node, size).unwrap()
                };
                for size in [10., 64.] {
                    let original = draw(false, size);
                    let styled = draw(true, size);
                    assert_eq!(original.advance, styled.advance, "{source} {size} {loose}");
                    assert_eq!(styled.mask, draw(true, size).mask);
                    assert_eq!(
                        original.mask != styled.mask,
                        size == 64. && source != "∫",
                        "{source} {size} {loose}"
                    );
                }
            }
        }
    }
}
