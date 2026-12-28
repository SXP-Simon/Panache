//! Floor, ceiling, and angle brackets share the primary pen across neat and loose styles.
use super::{Glyph, MathPen, Stroke, quadratic_stroke};
use crate::{Result, render::glyph::PenGesture};

impl MathPen {
    pub(in crate::render::glyph) fn bracket(
        &self,
        c: char,
        size: f32,
        gesture: Option<PenGesture>,
    ) -> Result<Option<Glyph>> {
        // Coordinates are hundredths of the full bracket span around y = 0 (math axis).
        // Each delimiter is a single continuous stroke with odd point count (1 + 2k)
        // so `quadratic_stroke` consumes every control/endpoint pair cleanly.
        #[rustfmt::skip]
        let (width_ratio, stroke): (f32, Stroke) = match c {
            '⌊' => (0.31, &[(5, -50), (1, 0), (1, 49), (16, 49), (30, 48)]),
            '⌋' => (0.31, &[(25, -50), (29, 0), (29, 49), (14, 49), (0, 48)]),
            '⌈' => (0.31, &[(30, -48), (16, -49), (1, -49), (1, 0), (5, 50)]),
            '⌉' => (0.31, &[(0, -48), (14, -49), (29, -49), (29, 0), (25, 50)]),
            '⟨' | '〈' => (0.30, &[(29, -50), (13, -24), (1, 1), (13, 25), (27, 50)]),
            '⟩' | '〉' => (0.30, &[(0, -50), (16, -24), (28, 1), (16, 25), (2, 50)]),
            '⟮' => (0.29, &[(27, -49), (5, -26), (2, 0), (6, 26), (26, 49)]),
            '⟯' => (0.29, &[(3, -49), (25, -26), (28, 0), (24, 26), (4, 49)]),
            '⎰' => (0.28, &[(26, -48), (12, -46), (11, -24), (11, 20), (4, 49)]),
            '⎱' => (0.28, &[(4, -48), (18, -46), (19, -24), (19, 20), (26, 49)]),
            _ => return Ok(None),
        };
        debug_assert_eq!(stroke.len() % 2, 1);
        let axis = self.axis * size;
        let half_h = (self.cap * size * 0.62).max(size * 0.44);
        let span = half_h * 2.;
        let thickness = self.thickness(size);
        let min_w = thickness * 2.4 + 2.0;
        let w = (span * width_ratio).max(min_w);
        let scale_x = w / 30.;
        let pad = size * 0.045;
        let advance = w + pad * 2.;
        let mut path = quadratic_stroke(stroke, span);
        for (x, y) in &mut path {
            *x = pad + *x * (scale_x * 100. / span);
            *y += axis;
        }
        if let Some(touch) = gesture {
            // Keep corner/vertex continuity by applying one smooth drift across the stroke.
            for (x, y) in &mut path {
                let orig_x = *x;
                let rise = (axis - *y) / span;
                *x += span * (touch.entry() * rise * 0.024 + touch.exit() * -rise * 0.020);
                *y -= span * touch.exit() * ((orig_x - pad) / w.max(1.) - 0.5) * 0.025;
            }
        }
        let mut paths = [path];
        self.style_paths(size, advance, axis, &mut paths, gesture.map(|g| g.hand));
        self.draw_contact(thickness, advance, &paths, gesture)
            .map(Some)
    }

    pub(in crate::render::glyph) fn bare_delimiter(
        &self,
        c: char,
        size: f32,
        gesture: Option<PenGesture>,
    ) -> Result<Option<Glyph>> {
        // Human-curved monoline strokes for bare delimiters missing from single-line
        // SVG fonts or primary handwriting faces. Every glyph uses quadratic curves
        // with subtle asymmetry instead of 2-point CAD lines or ideal circular arcs.
        #[rustfmt::skip]
        let (width_ratio, min_w_mul, min_w_add, stroke): (f32, f32, f32, Stroke) = match c {
            '(' => (0.28, 2.2, 1.8, &[(25, -49), (5, -24), (2, 1), (6, 27), (27, 50)]),
            ')' => (0.28, 2.2, 1.8, &[(4, -49), (24, -23), (28, 1), (23, 27), (3, 50)]),
            '[' => (
                0.30,
                2.4,
                2.0,
                &[
                    (28, -48), (16, -49), (4, -48), (1, -48), (1, -39), (0, 1),
                    (2, 39), (2, 48), (5, 49), (17, 50), (29, 48),
                ],
            ),
            ']' => (
                0.30,
                2.4,
                2.0,
                &[
                    (2, -48), (14, -49), (26, -48), (29, -48), (29, -39), (30, 1),
                    (28, 39), (28, 48), (25, 49), (13, 50), (1, 48),
                ],
            ),
            '|' | '∣' => (0.14, 1.4, 1.2, &[(16, -50), (14, -2), (15, 50)]),
            '\\' => (0.30, 2.4, 2.0, &[(3, -48), (12, -26), (18, 1), (20, 27), (28, 49)]),
            _ => return Ok(None),
        };
        debug_assert_eq!(stroke.len() % 2, 1);
        let axis = self.axis * size;
        let half_h = (self.cap * size * 0.62).max(size * 0.44);
        let span = half_h * 2.;
        let thickness = self.thickness(size);
        let min_w = thickness * min_w_mul + min_w_add;
        let w = (span * width_ratio).max(min_w);
        let scale_x = w / 30.;
        let pad = if matches!(c, '|' | '∣') {
            size * 0.035
        } else {
            size * 0.045
        };
        let advance = w + pad * 2.;
        let mut path = quadratic_stroke(stroke, span);
        for (x, y) in &mut path {
            *x = pad + *x * (scale_x * 100. / span.max(1.));
            *y += axis;
        }
        if let Some(touch) = gesture {
            for (x, y) in &mut path {
                let orig_x = *x;
                let rise = (axis - *y) / span;
                *x += span * (touch.entry() * rise * 0.022 + touch.exit() * -rise * 0.018);
                *y -= span * touch.exit() * ((orig_x - pad) / w.max(1.) - 0.5) * 0.022;
            }
        }
        let mut paths = [path];
        self.style_paths(size, advance, axis, &mut paths, gesture.map(|g| g.hand));
        self.draw_contact(thickness, advance, &paths, gesture)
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

    fn ink_regions(mask: &GrayImage) -> u32 {
        let padded = GrayImage::from_fn(mask.width() + 2, mask.height() + 2, |x, y| {
            let inside = x > 0 && y > 0 && x <= mask.width() && y <= mask.height();
            Luma([u8::from(inside && mask[(x - 1, y - 1)][0] >= 96)])
        });
        let labels = connected_components(&padded, Connectivity::Eight, Luma([0]));
        labels.iter().copied().max().unwrap_or(0)
    }

    fn center_of_mass(mask: &GrayImage) -> (f32, f32) {
        center_of_mass_rows(mask, 0..mask.height())
    }

    fn center_of_mass_rows(mask: &GrayImage, rows: std::ops::Range<u32>) -> (f32, f32) {
        let (mut sx, mut sy, mut total) = (0f32, 0f32, 0f32);
        for y in rows {
            for x in 0..mask.width() {
                let w = mask[(x, y)][0] as f32;
                sx += x as f32 * w;
                sy += y as f32 * w;
                total += w;
            }
        }
        assert!(total > 0.);
        (
            sx / total / mask.width() as f32,
            sy / total / mask.height() as f32,
        )
    }

    #[test]
    fn math_brackets_stay_single_stroke_distinct_and_clear_scripts() {
        let brackets = ['⌊', '⌋', '⌈', '⌉', '⟨', '⟩'];
        for name in [
            "李国夫手写体",
            "华阳手写体",
            "青叶手写体",
            "云烟体",
            "霞鹜文楷",
        ] {
            let fonts = book(name);
            for (is_loose, mut glyphs) in
                [(false, Glyphs::new(&fonts)), (true, loose_glyphs(&fonts))]
            {
                for size in [18., 36., 72.] {
                    for c in brackets {
                        let mut seen = std::collections::HashSet::new();
                        for i in 0..6 {
                            let glyph = glyphs.unit(&[Node::Char(c)], size, i).unwrap();
                            let case = format!("{name} loose={is_loose} {size} {c} {i}");
                            assert!(glyph.ink, "{case}");
                            assert_eq!(ink_regions(&glyph.mask), 1, "{case}");
                            assert_eq!(
                                glyph.mask,
                                glyphs.unit(&[Node::Char(c)], size, i).unwrap().mask,
                                "{case}: must replay deterministically"
                            );
                            seen.insert(glyph.mask.into_raw());
                        }
                        if is_loose && size >= 36. {
                            assert!(
                                seen.len() > 1,
                                "{name} {size} {c}: loose must vary across occurrences"
                            );
                        }
                    }
                    let floor_l = glyphs.unit(&[Node::Char('⌊')], size, 0).unwrap();
                    let floor_r = glyphs.unit(&[Node::Char('⌋')], size, 0).unwrap();
                    let ceil_l = glyphs.unit(&[Node::Char('⌈')], size, 0).unwrap();
                    let ceil_r = glyphs.unit(&[Node::Char('⌉')], size, 0).unwrap();
                    let angle_l = glyphs.unit(&[Node::Char('⟨')], size, 0).unwrap();
                    let angle_r = glyphs.unit(&[Node::Char('⟩')], size, 0).unwrap();
                    // Floor and ceiling must share full height and matching foot/roof width.
                    let min_h = (size * 0.72).round() as u32;
                    for (label, g) in [
                        ('⌊', &floor_l),
                        ('⌋', &floor_r),
                        ('⌈', &ceil_l),
                        ('⌉', &ceil_r),
                    ] {
                        assert!(
                            g.mask.height() >= min_h,
                            "{name} loose={is_loose} {size} {label}: truncated height {} < {min_h}",
                            g.mask.height()
                        );
                    }
                    let max_h_diff = (size * 0.10).ceil() as u32;
                    assert!(
                        floor_l.mask.height().abs_diff(ceil_l.mask.height()) <= max_h_diff,
                        "{name} loose={is_loose} {size}: ⌊ h={} vs ⌈ h={}",
                        floor_l.mask.height(),
                        ceil_l.mask.height()
                    );
                    assert!(
                        floor_r.mask.height().abs_diff(ceil_r.mask.height()) <= max_h_diff,
                        "{name} loose={is_loose} {size}: ⌋ h={} vs ⌉ h={}",
                        floor_r.mask.height(),
                        ceil_r.mask.height()
                    );
                    let min_w = (floor_l.mask.height() as f32 * 0.24).round() as u32;
                    for (label, g) in [
                        ('⌊', &floor_l),
                        ('⌋', &floor_r),
                        ('⌈', &ceil_l),
                        ('⌉', &ceil_r),
                    ] {
                        assert!(
                            g.mask.width() >= min_w,
                            "{name} loose={is_loose} {size} {label}: truncated width {} < {min_w}",
                            g.mask.width()
                        );
                    }
                    // Verify `⌈` descends well below its midline and `⌊` draws a full bottom foot.
                    let ceil_lower_ink = (ceil_l.mask.height() * 3 / 4..ceil_l.mask.height())
                        .any(|y| (0..ceil_l.mask.width()).any(|x| ceil_l.mask[(x, y)][0] >= 96));
                    assert!(
                        ceil_lower_ink,
                        "{name} loose={is_loose} {size}: ⌈ missing lower stem"
                    );
                    let floor_foot_right = (floor_l.mask.height() * 3 / 4..floor_l.mask.height())
                        .any(|y| {
                            (floor_l.mask.width() * 3 / 4..floor_l.mask.width())
                                .any(|x| floor_l.mask[(x, y)][0] >= 96)
                        });
                    assert!(
                        floor_foot_right,
                        "{name} loose={is_loose} {size}: ⌊ foot does not reach right side"
                    );
                    let (_, fl_y) = center_of_mass(&floor_l.mask);
                    let (_, cl_y) = center_of_mass(&ceil_l.mask);
                    let (fl_x, _) = center_of_mass(&floor_l.mask);
                    let (fr_x, _) = center_of_mass(&floor_r.mask);
                    let mid_l = angle_l.mask.height() / 3..(angle_l.mask.height() * 2 / 3).max(1);
                    let mid_r = angle_r.mask.height() / 3..(angle_r.mask.height() * 2 / 3).max(1);
                    let (al_x, _) = center_of_mass_rows(&angle_l.mask, mid_l);
                    let (ar_x, _) = center_of_mass_rows(&angle_r.mask, mid_r);
                    assert!(
                        fl_y > cl_y,
                        "{name} {size}: floor must be bottom-heavy vs ceil"
                    );
                    assert!(fl_x < fr_x, "{name} {size}: ⌊ vs ⌋ horizontal mass");
                    assert!(center_of_mass(&ceil_l.mask).0 < center_of_mass(&ceil_r.mask).0);
                    assert!(
                        al_x < ar_x,
                        "{name} {size}: ⟨ vs ⟩ middle vertex side ({al_x} vs {ar_x})"
                    );
                    assert_ne!(angle_l.mask, angle_r.mask, "{name} {size}: ⟨ vs ⟩ distinct");
                    let lt = glyphs.unit(&[Node::Char('<')], size, 0).unwrap();
                    assert!(
                        angle_l.mask.height() > lt.mask.height(),
                        "{name} {size}: ⟨ should be taller than '<'"
                    );
                    for source in ["⌊x⌋²", "⌈n/2⌉²", "⟨ψ|φ⟩²", "⟨ψ|φ⟩_(H)"] {
                        let (_, parts) = glyphs
                            .sequence_parts(&text::parse(source), size, 0, true)
                            .unwrap();
                        assert!(parts.len() >= 2, "{name} {size} {source}");
                        let (prev, px, _) = &parts[parts.len() - 2];
                        let (script, sx, _) = &parts[parts.len() - 1];
                        assert!(
                            px + prev.right() <= sx + script.left + 1,
                            "{name} {size} {source}: trailing script overlaps bracket"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn bare_delimiters_and_angle_aliases_are_curved_and_readable() {
        let fonts = book("霞鹜文楷");
        let pen = crate::render::glyph::pen::MathPen::sample(fonts.primary());
        for size in [18., 36., 72.] {
            let mut left_right = Vec::new();
            for c in ['(', ')', '[', ']', '|', '∣', '\\'] {
                let g = pen.bare_delimiter(c, size, None).unwrap().unwrap();
                assert!(g.ink, "{c} {size}px must emit ink");
                assert_eq!(ink_regions(&g.mask), 1, "{c} {size}px must be one stroke");
                left_right.push((c, g));
            }
            let by_char = |ch: char| &left_right.iter().find(|(c, _)| *c == ch).unwrap().1;
            assert!(
                center_of_mass(&by_char('(').mask).0 < center_of_mass(&by_char(')').mask).0,
                "{size}px: ( vs ) centroid"
            );
            assert!(
                center_of_mass(&by_char('[').mask).0 < center_of_mass(&by_char(']').mask).0,
                "{size}px: [ vs ] centroid"
            );
            assert_ne!(by_char('|').mask, by_char('\\').mask);
            let a_l = pen.bracket('⟨', size, None).unwrap().unwrap();
            let b_l = pen.bracket('〈', size, None).unwrap().unwrap();
            let a_r = pen.bracket('⟩', size, None).unwrap().unwrap();
            let b_r = pen.bracket('〉', size, None).unwrap().unwrap();
            assert_eq!(a_l.mask, b_l.mask, "{size}px: U+2329 matches U+27E8");
            assert_eq!(a_r.mask, b_r.mask, "{size}px: U+232A matches U+27E9");
        }
    }
}
