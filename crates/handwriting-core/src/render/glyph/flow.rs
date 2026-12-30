//! Short correlated gestures for consecutive Latin letters and numeral runs.
use super::gesture::mix;
use crate::{PaperPattern, Parameters, render::LineUnit};

#[derive(Clone, Copy)]
pub(in crate::render) struct Run {
    key: u64,
    position: u32,
    digit: bool,
}
impl Run {
    // Recompute from the source position, never from the preceding render call.
    // Each component has a different phase and duration.
    fn shared(self, channel: u32) -> f64 {
        let key = mix(self.key ^ (0xb582_471a + u64::from(channel)));
        let span = 3.0 + f64::from((key >> 12) as u8) / 120.;
        let t = f64::from(self.position) / span + f64::from(key as u8) / 255.;
        let anchor = t.floor() as u64;
        let value = |i| f64::from((mix(key.wrapping_add(i)) >> 32) as u32) / 2147483647.5 - 1.;
        let u = t.fract();
        let blend = u * u * (3. - 2. * u);
        let sweep = value(anchor) * (1. - blend) + value(anchor + 1) * blend;
        (0.33 * value(0x4321) + 1.18 * sweep).clamp(-1., 1.)
    }
    pub(super) fn blend(self, channel: u32, original: f64) -> f64 {
        // Lean, shoulder and pressure stay together; junctions and terminals
        // retain more of their own character to avoid repeating identical loops.
        let share = match channel {
            0 | 56 => 0.91,
            16 | 48 => 0.74,
            8 | 24 => 0.54,
            _ => 0.30,
        } * if self.digit { 0.75 } else { 0.90 };
        (original * (1. - share) + self.shared(channel) * share * 1.14).clamp(-1., 1.)
    }
    pub(super) fn pressure(self) -> f64 {
        self.shared(56) * 0.052
    }
}

pub(in crate::render) fn enabled(p: &Parameters) -> bool {
    p.latin_flow > 0
        && !p.monospaced
        && !p.grid_layout
        && p.paper_pattern != Some(PaperPattern::Grid)
}

// Only the previous source position is needed. Measurements and cache hits
// never advance this sequence. A skipped node is a pen lift.
#[derive(Clone, Default)]
pub(in crate::render) struct Sequence(Option<(usize, Run)>);

impl Sequence {
    pub(in crate::render) fn next(&mut self, c: char, index: usize, seed: u64) -> Run {
        let digit = c.is_ascii_digit();
        let run = match self.0 {
            Some((prev, run)) if prev + 1 == index && run.digit == digit => Run {
                position: run.position + 1,
                ..run
            },
            _ => Run::start(seed, index as u64, digit),
        };
        self.0 = Some((index, run));
        run
    }

    pub(in crate::render) fn lift(&mut self) {
        self.0 = None;
    }
}

impl Run {
    fn start(seed: u64, id: u64, digit: bool) -> Self {
        Self {
            key: mix(seed ^ mix(id + 0x143a124)),
            position: 0,
            digit,
        }
    }
}

// Shared motion reaches its limit before the stronger shape variations do.
pub(in crate::render) fn movement(p: &Parameters) -> f64 {
    (f64::from(p.latin_flow) / 76.).min(1.)
}

#[cfg(test)]
pub(in crate::render) fn place(line: &mut [LineUnit], p: &Parameters) {
    place_with_single_line(line, p, false);
}

pub(in crate::render) fn place_with_single_line(
    line: &mut [LineUnit],
    p: &Parameters,
    single_line_font: bool,
) {
    let gain = f64::from(p.font_size.min(90.)) * movement(p);
    let kind = |n: &LineUnit| {
        n.letter
            .filter(|c| (!n.rigid || single_line_font) && n.glyph.ink && c.is_ascii_alphanumeric())
            .map(|c| c.is_ascii_digit())
    };
    let mut start = 0;
    while start < line.len() {
        let Some(k) = kind(&line[start]) else {
            start += 1;
            continue;
        };
        let mut end = start + 1;
        while end < line.len() && kind(&line[end]) == Some(k) {
            end += 1;
        }
        let word = &mut line[start..end];
        if word.len() >= 2 {
            let first = Run::start(p.seed, u64::from(word[0].id), k);
            let last = word.len() - 1;
            let gain = if k { gain * 0.7 } else { gain };
            for i in 0..=last {
                let run = Run {
                    position: i as u32,
                    ..first
                };
                if !word[i].rigid
                    && (p.perturb_x_sigma != 0.
                        || p.perturb_y_sigma != 0.
                        || p.perturb_theta_sigma != 0.)
                {
                    word[i].motion = Some(Gesture {
                        shared: None,
                        flow: Some([
                            run.shared(125) * f64::from(p.perturb_x_sigma) * 0.32,
                            run.shared(129) * f64::from(p.perturb_y_sigma) * 0.46,
                            run.shared(0) * f64::from(p.perturb_theta_sigma) * 0.80,
                        ]),
                    });
                }
                let rise = run.shared(117);
                word[i].dy += (gain * 0.063 * rise).round() as i32;
                if i > 0 && i < last {
                    let x = word[i].x;
                    let left =
                        word[i - 1].x + word[i - 1].glyph.right() + 1 - x - word[i].glyph.left;
                    let right =
                        word[i + 1].x + word[i + 1].glyph.left - 1 - x - word[i].glyph.right();
                    let shift = (gain * 0.046 * run.shared(121)).round() as i32;
                    word[i].x += shift.clamp(left.min(0), right.max(0));
                }
            }
        }
        start = end;
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub(in crate::render) struct Gesture {
    pub flow: Option<[f64; 3]>,
    // Source id and the centre about which all fragments move together.
    pub shared: Option<(u32, (f64, f64))>,
}

// One shared motion for the parts of a glyph (e.g. the dot and stem of i).
// Tile the placement map so strokes only look at nearby candidates.
#[derive(Default)]
pub(in crate::render) struct MotionMap(std::collections::HashMap<(i32, i32), Vec<Zone>>);
#[derive(Clone, Copy)]
struct Zone {
    left: i32,
    right: i32,
    top: i32,
    bottom: i32,
    motion: Gesture,
}
impl MotionMap {
    pub(in crate::render) fn record(
        &mut self,
        (left, top): (i32, i32),
        (w, h): (u32, u32),
        motion: Gesture,
    ) {
        let zone = Zone {
            left,
            top,
            right: left + w as i32,
            bottom: top + h as i32,
            motion,
        };
        for y in zone.top.div_euclid(64)..=(zone.bottom - 1).div_euclid(64) {
            for x in zone.left.div_euclid(64)..=(zone.right - 1).div_euclid(64) {
                self.0.entry((x, y)).or_default().push(zone);
            }
        }
    }
    pub(in crate::render) fn lookup(&self, center: (f64, f64)) -> Option<Gesture> {
        let (x, y) = (center.0 as i32, center.1 as i32);
        self.0
            .get(&(x.div_euclid(64), y.div_euclid(64)))?
            .iter()
            .find(|b| x >= b.left && x < b.right && y >= b.top && y < b.bottom)
            .map(|b| b.motion)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Limits,
        render::{
            Cancellation, RenderRequest, count_pages,
            glyph::{Glyphs, tests::book},
            render, render_until_page,
            ruled_tests::sample_line,
        },
    };

    #[test]
    fn opt_in_integer_percentages_only() {
        assert_eq!(
            Parameters::from_form(&Default::default())
                .unwrap()
                .latin_flow,
            0
        );
        for value in ["0", "65", "100", "101", "-1", "2.5"] {
            let result =
                Parameters::from_form(&[("latin_flow".to_owned(), value.to_owned())].into())
                    .and_then(|p| p.validate(1000, 1000, &Limits::default()));
            assert_eq!(result.is_ok(), matches!(value, "0" | "65" | "100"));
        }
    }

    #[test]
    fn run_restarts_on_skipped_characters_and_changes_of_script() {
        let mut seq = Sequence::default();
        let a = seq.next('i', 0, 42);
        let b = seq.next('t', 1, 42);
        assert_eq!((b.key, b.position), (a.key, 1));
        let digit = seq.next('1', 2, 42);
        assert_ne!(digit.key, b.key);
        let next = seq.next('1', 4, 42);
        assert_ne!(next.key, digit.key);
        assert_eq!(next.position, 0);
        assert_eq!(next.key, Sequence::default().next('1', 4, 42).key);
    }

    #[test]
    fn repeated_shapes_replay_without_changing_metrics_or_cache() {
        let fonts = book("霞鹜文楷");
        let mut glyphs = Glyphs::new(&fonts);
        for c in ['i', 'm', '2', '8'] {
            let original = glyphs.glyph(c, 60.).unwrap();
            let mut seq = Sequence::default();
            let mut write = |i| {
                let run = seq.next(c, i, 0);
                let g = glyphs.write_letter(c, 60., i, run, 65).unwrap();
                assert_eq!(
                    (g.advance, g.left, g.top, g.mask.dimensions()),
                    (
                        original.advance,
                        original.left,
                        original.top,
                        original.mask.dimensions()
                    )
                );
                g.mask
            };
            let a = write(0);
            assert_ne!(a, write(1));
            assert_eq!(a, write(0));
            assert_eq!(original.mask, glyphs.glyph(c, 60.).unwrap().mask);
        }
    }

    #[test]
    fn visible_proportions_vary_without_changing_glyph_metrics() {
        fn ink_dimensions(g: &super::super::Glyph) -> (u32, u32) {
            let mut left = g.mask.width();
            let mut top = g.mask.height();
            let mut right = 0;
            let mut bottom = 0;
            for (x, y, p) in g.mask.enumerate_pixels() {
                if p[0] >= 64 {
                    left = left.min(x);
                    top = top.min(y);
                    right = right.max(x + 1);
                    bottom = bottom.max(y + 1);
                }
            }
            (right - left, bottom - top)
        }

        let fonts = book("霞鹜文楷");
        let p = Parameters {
            latin_flow: 65,
            seed: 20261230,
            ..Parameters::default()
        };
        let mut glyphs = Glyphs::with_parameters(&fonts, &p).unwrap();
        for size in [26., 42.] {
            for c in ['0', '1', '7', 'R', 'x'] {
                let nodes = crate::text::parse(&c.to_string());
                let base = glyphs.glyph(c, size).unwrap();
                glyphs.begin_unit(0);
                let mut dimensions = Vec::new();
                for _ in 0..16 {
                    let g = glyphs.node(&nodes[0], size).unwrap();
                    assert_eq!(
                        (g.advance, g.left, g.top, g.mask.dimensions()),
                        (base.advance, base.left, base.top, base.mask.dimensions())
                    );
                    dimensions.push(ink_dimensions(&g));
                }
                let range = |dimension: fn((u32, u32)) -> u32| {
                    let values = dimensions.iter().copied().map(dimension);
                    values.clone().max().unwrap() - values.min().unwrap()
                };
                let visible = range(|d| d.0).max(range(|d| d.1));
                let required = match (c.is_ascii_digit(), size < 30.) {
                    (true, true) => 2,
                    (true, false) => 4,
                    (false, true) => 1,
                    (false, false) => 2,
                };
                assert!(
                    visible >= required,
                    "insufficient visible variation for {c} at {size}: {dimensions:?}"
                );
            }
        }
    }

    #[test]
    fn motion_is_local_to_the_word_and_its_ink() {
        let p = Parameters {
            latin_flow: 100,
            seed: 42,
            ..Parameters::default()
        };
        let mut units: Vec<_> = "iitt11,中x"
            .chars()
            .enumerate()
            .map(|(i, c)| {
                let mut u = sample_line().pop().unwrap();
                u.letter = Some(c);
                u.id = i as u32;
                u.x = i as i32 * 10;
                u
            })
            .collect();
        place(&mut units, &p);
        assert!(units[..6].iter().all(|u| u.motion.is_some()));
        assert!(units[6..].iter().all(|u| u.motion.is_none() && u.dy == 0));
        for i in [0, 3, 4, 5, 6, 7, 8] {
            assert_eq!(units[i].x, 10 * i as i32);
        }
        assert!(
            units
                .windows(2)
                .all(|pair| pair[0].x + pair[0].glyph.right() < pair[1].x)
        );
        let mut map = MotionMap::default();
        let motion = units[0].motion.unwrap();
        map.record((60, 60), (8, 40), motion);
        assert_eq!(map.lookup((61., 61.)), Some(motion));
        assert_eq!(map.lookup((67., 99.)), Some(motion));
        assert_eq!(map.lookup((68., 99.)), None);
        assert_eq!(map.lookup((67., 100.)), None);
    }

    #[test]
    fn render_replays_in_fine_and_flat_modes_and_preserves_fixed_layouts() {
        let fonts = book("霞鹜文楷");
        let draw = |text: &str, p: Parameters, strength| {
            let req = RenderRequest {
                text: text.to_owned(),
                fonts: fonts.clone(),
                background: None,
                extra_backgrounds: Vec::new(),
                limits: Limits::default(),
                params: Parameters {
                    latin_flow: strength,
                    font_size: 36.,
                    line_spacing: 65.,
                    width: Some(560),
                    height: Some(240),
                    seed: 23,
                    strikethrough_probability: 0.,
                    writing_rhythm: 65,
                    optical_spacing: 60,
                    ..p
                },
            };
            let mut pages = Vec::new();
            render(&req, &Cancellation::default(), |_, img| {
                pages.push(img);
                Ok(())
            })
            .unwrap();
            assert!(!pages.is_empty());
            pages
        };
        let text = "同一行 little 2222";
        for fine_edit in [false, true] {
            let p = Parameters {
                fine_edit,
                ..Default::default()
            };
            let a = draw(text, p.clone(), 65);
            assert_eq!(a, draw(text, p.clone(), 65));
            assert_ne!(a, draw(text, p.clone(), 0));
            for fixed in [
                Parameters {
                    monospaced: true,
                    ..p.clone()
                },
                Parameters {
                    grid_layout: true,
                    ..p.clone()
                },
                Parameters {
                    paper_pattern: Some(PaperPattern::Grid),
                    ..p.clone()
                },
            ] {
                assert_eq!(draw(text, fixed.clone(), 0), draw(text, fixed, 100));
            }
            let other = "中文 αβ，。";
            assert_eq!(draw(other, p.clone(), 0), draw(other, p, 100));
        }
    }

    #[test]
    fn homework_layout_applies_latin_flow_deterministically() {
        let fonts = book("霞鹜文楷");
        let draw = |fine_edit: bool, strength: u8| {
            let req = RenderRequest {
                text: "1. Solve little = 2026 and Building 1111.".to_owned(),
                fonts: fonts.clone(),
                background: None,
                extra_backgrounds: Vec::new(),
                limits: Limits::default(),
                params: Parameters {
                    layout_style: crate::LayoutStyle::Homework,
                    latin_flow: strength,
                    fine_edit,
                    font_size: 36.,
                    line_spacing: 65.,
                    width: Some(640),
                    height: Some(280),
                    seed: 23,
                    strikethrough_probability: 0.,
                    writing_rhythm: 50,
                    optical_spacing: 50,
                    ..Default::default()
                },
            };
            let mut pages = Vec::new();
            render(&req, &Cancellation::default(), |_, img| {
                pages.push(img);
                Ok(())
            })
            .unwrap();
            assert!(!pages.is_empty());
            pages
        };
        for fine_edit in [false, true] {
            let off = draw(fine_edit, 0);
            let on = draw(fine_edit, 65);
            assert_eq!(on, draw(fine_edit, 65));
            assert_ne!(off, on);
        }
    }

    #[test]
    fn compound_characters_vary_by_position_and_replay_out_of_order() {
        let fonts = book("霞鹜文楷");
        let latin =
            Parameters::from_form(&[("latin_font_option".to_owned(), "handlee".to_owned())].into())
                .unwrap();
        for latin_digits in [false, true] {
            let p = Parameters {
                latin_flow: 65,
                latin_digits,
                latin_font: latin.latin_font,
                latin_font_scale: 100,
                seed: 23,
                ..Parameters::default()
            };
            let mut glyphs = Glyphs::with_parameters(&fonts, &p).unwrap();
            for c in ['R', 'x', '0', '1', '2', 'i', 'j'] {
                let nodes = crate::text::parse(&c.to_string());
                let base = glyphs.glyph(c, 60.).unwrap();
                let mut samples = Vec::new();
                for unit in [0, 5, 12, 43] {
                    glyphs.begin_unit(unit);
                    let first = glyphs.node(&nodes[0], 60.).unwrap();
                    let second = glyphs.node(&nodes[0], 60.).unwrap();
                    for g in [&first, &second] {
                        assert_eq!(
                            (g.advance, g.left, g.top, g.mask.dimensions()),
                            (base.advance, base.left, base.top, base.mask.dimensions()),
                            "metrics changed for {c}/{latin_digits}/{unit}"
                        );
                    }
                    assert_ne!(
                        first.mask, second.mask,
                        "different compound positions produced identical {c}/{latin_digits}/{unit}"
                    );
                    samples.push((unit, first, second));
                }
                assert!(
                    samples
                        .windows(2)
                        .any(|pair| pair[0].1.mask != pair[1].1.mask),
                    "unit index did not affect {c}/{latin_digits}"
                );
                for (unit, first, second) in samples.into_iter().rev() {
                    glyphs.begin_unit(unit);
                    assert_eq!(glyphs.node(&nodes[0], 60.).unwrap().mask, first.mask);
                    assert_eq!(glyphs.node(&nodes[0], 60.).unwrap().mask, second.mask);
                }
            }
        }
    }

    #[test]
    fn compound_layouts_apply_latin_flow_deterministically() {
        let fonts = book("霞鹜文楷");
        let draw = |text: &str, p: Parameters, strength| {
            let req = RenderRequest {
                text: text.to_owned(),
                fonts: fonts.clone(),
                background: None,
                extra_backgrounds: Vec::new(),
                limits: Limits::default(),
                params: Parameters {
                    latin_flow: strength,
                    font_size: 36.,
                    line_spacing: 65.,
                    width: Some(800),
                    height: Some(480),
                    seed: 23,
                    strikethrough_probability: 0.,
                    ..p
                },
            };
            let mut pages = Vec::new();
            render(&req, &Cancellation::default(), |_, img| {
                pages.push(img);
                Ok(())
            })
            .unwrap();
            assert!(!pages.is_empty());
            pages
        };
        let samples = [
            "⟦ bmatrix: R  x  x ; x  R  x ; x  x  R ⟧",
            "⟦ bmatrix: 1  0  2 ; 1  0  2 ⟧",
            "(1)/(1)+(1)/(1)",
            "√(1+1)",
            "x_{1}^{1}+x_{1}^{1}",
            "(1)/(1+(1)/(1))",
            "⟦ A | 1 | 2; B | 3 | 4 ⟧",
            r"\begin{circuitikz}\draw (0,0) -- (2,0) node[right]{R1};\end{circuitikz}",
        ];
        for fine_edit in [false, true] {
            let p = Parameters {
                fine_edit,
                ..Parameters::default()
            };
            for text in samples {
                let off = draw(text, p.clone(), 0);
                let on = draw(text, p.clone(), 65);
                assert_eq!(on, draw(text, p.clone(), 65), "replay: {text}");
                assert_ne!(off, on, "compound text did not vary: {text}");
            }
            for text in [samples[0], samples[1], samples[6]] {
                for fixed in [
                    Parameters {
                        monospaced: true,
                        ..p.clone()
                    },
                    Parameters {
                        grid_layout: true,
                        ..p.clone()
                    },
                    Parameters {
                        paper_pattern: Some(PaperPattern::Grid),
                        ..p.clone()
                    },
                ] {
                    assert_eq!(
                        draw(text, fixed.clone(), 0),
                        draw(text, fixed, 100),
                        "disabled compound layout changed: {text}"
                    );
                }
            }
            let non_ascii = "(α)/(β)+√(γ)";
            assert_eq!(draw(non_ascii, p.clone(), 0), draw(non_ascii, p, 100));
        }
    }

    #[test]
    fn compound_flow_replays_after_measurement_and_inspection() {
        let fonts = book("霞鹜文楷");
        for fine_edit in [false, true] {
            let request = RenderRequest {
                text: ">>> ⟦ bmatrix: 1  0  2 ; 1  0  2 ⟧".to_owned(),
                fonts: fonts.clone(),
                background: None,
                extra_backgrounds: Vec::new(),
                limits: Limits::default(),
                params: Parameters {
                    fine_edit,
                    latin_flow: 65,
                    font_size: 36.,
                    line_spacing: 65.,
                    width: Some(800),
                    height: Some(480),
                    preview: false,
                    full_preview: true,
                    seed: 23,
                    strikethrough_probability: 0.,
                    ..Parameters::default()
                },
            };
            let cancel = Cancellation::default();
            let draw = || {
                let mut pages = Vec::new();
                render(&request, &cancel, |_, image| {
                    pages.push(image);
                    Ok(())
                })
                .unwrap();
                pages
            };
            let expected = draw();
            assert_eq!(count_pages(&request, &cancel).unwrap(), expected.len());
            assert_eq!(draw(), expected, "count_pages changed the replay");
            let mut first = Vec::new();
            render_until_page(&request, &cancel, 1, |_, image| {
                first.push(image);
                Ok(())
            })
            .unwrap();
            assert_eq!(first.len(), 1);
            assert_eq!(first[0], expected[0]);
            if fine_edit {
                crate::fine_edit::inspect_page(&request, 1, &cancel).unwrap();
                assert_eq!(draw(), expected, "inspect_page changed the replay");
            }
        }
    }

    #[test]
    fn diagram_sizing_retries_and_slanted_labels_keep_node_positions_stable() {
        let fonts = book("霞鹜文楷");
        let p = Parameters {
            latin_flow: 65,
            seed: 23,
            ..Parameters::default()
        };
        let wide = crate::text::parse(
            r#"⟦ diagram: {"grid":[1.8,3.6],"nodes":[[0,0,"A"],[0,1,"B"],[0,2,"C"],[0,3,"D"]],"edges":[{"from":0,"to":1,"labels":[{"text":"f1"}]},{"from":1,"to":2,"labels":[{"text":"g2"}]},{"from":2,"to":3,"labels":[{"text":"h3"}]}]} ⟧"#,
        );
        assert!(matches!(wide[0], crate::text::Node::Diagram(_)));
        let mut retry_glyphs = Glyphs::with_parameters(&fonts, &p).unwrap();
        retry_glyphs.page_room = (240., 240.);
        retry_glyphs.begin_unit(5);
        let d_retry = retry_glyphs.node(&wide[0], 48.).unwrap();
        let retry_pos = retry_glyphs.node_position;
        let after_retry = retry_glyphs
            .node(&crate::text::Node::Char('x'), 48.)
            .unwrap();

        let mut direct_glyphs = Glyphs::with_parameters(&fonts, &p).unwrap();
        direct_glyphs.page_room = (2000., 2000.);
        direct_glyphs.begin_unit(5);
        let d_direct = direct_glyphs.node(&wide[0], 48.).unwrap();
        let direct_pos = direct_glyphs.node_position;
        let after_direct = direct_glyphs
            .node(&crate::text::Node::Char('x'), 48.)
            .unwrap();

        assert!(
            d_retry.mask.width() < d_direct.mask.width(),
            "tight page_room did not trigger sizing retry"
        );
        assert_eq!(retry_pos, 10, "sizing retries shifted node_position");
        assert_eq!(retry_pos, direct_pos);
        assert_eq!(after_retry.mask, after_direct.mask);

        let slanted = crate::text::parse(
            r#"⟦ diagram: {"grid":[2.2,2.4],"nodes":[[0,0,"A"],[0,1,"B"],[1,0,"C"],[1,1,"D"]],"edges":[{"from":0,"to":3,"labels":[{"text":"f1","sloped":true}]}]} ⟧"#,
        );
        let upright = crate::text::parse(
            r#"⟦ diagram: {"grid":[2.2,2.4],"nodes":[[0,0,"A"],[0,1,"B"],[1,0,"C"],[1,1,"D"]],"edges":[{"from":0,"to":3,"labels":[{"text":"f1","sloped":false}]}]} ⟧"#,
        );
        assert!(matches!(slanted[0], crate::text::Node::Diagram(_)));
        assert!(matches!(upright[0], crate::text::Node::Diagram(_)));
        let mut g_slanted = Glyphs::with_parameters(&fonts, &p).unwrap();
        g_slanted.page_room = (2000., 2000.);
        g_slanted.begin_unit(9);
        let d_slanted = g_slanted.node(&slanted[0], 36.).unwrap();
        let slanted_pos = g_slanted.node_position;
        let after_slanted = g_slanted.node(&crate::text::Node::Char('x'), 36.).unwrap();

        let mut g_upright = Glyphs::with_parameters(&fonts, &p).unwrap();
        g_upright.page_room = (2000., 2000.);
        g_upright.begin_unit(9);
        let d_upright = g_upright.node(&upright[0], 36.).unwrap();
        let upright_pos = g_upright.node_position;
        let after_upright = g_upright.node(&crate::text::Node::Char('x'), 36.).unwrap();

        assert_ne!(
            d_slanted.mask, d_upright.mask,
            "sloped label did not take the 3x oversampled rotation path"
        );
        assert_eq!(
            slanted_pos, 6,
            "slanted label oversampling shifted node_position"
        );
        assert_eq!(slanted_pos, upright_pos);
        assert_eq!(after_slanted.mask, after_upright.mask);
    }

    #[test]
    fn matrix_cells_lift_pen_between_columns_while_keeping_intracell_runs() {
        let fonts = book("霞鹜文楷");
        let p = Parameters {
            latin_flow: 65,
            seed: 23,
            ..Parameters::default()
        };
        let mut g = Glyphs::with_parameters(&fonts, &p).unwrap();
        let r_nodes = crate::text::parse("R");
        let x_nodes = crate::text::parse("x");
        g.begin_unit(7);
        let _ = g.math_sequence_at(&r_nodes, 40., 0).unwrap();
        let _ = g.math_sequence_at(&x_nodes, 40., 0).unwrap();
        let (_, run_after_second_cell) = g.node_letters.0.expect("run recorded for second cell");
        assert_eq!(
            run_after_second_cell.position, 0,
            "separate cell sequence must start a fresh run after lift()"
        );

        let num_nodes = crate::text::parse("07");
        g.begin_unit(7);
        let _ = g.math_sequence_at(&num_nodes, 40., 0).unwrap();
        let (_, run_after_digits) = g.node_letters.0.expect("run recorded for digit sequence");
        assert_eq!(
            run_after_digits.position, 1,
            "consecutive digits inside one cell must share a run"
        );
        assert!(run_after_digits.digit);

        // Also ensure a full matrix renders cleanly and varies deterministically with lift().
        let mat = crate::text::parse("⟦ bmatrix: R  x  x ; x  R  x ⟧");
        g.begin_unit(7);
        let _ = g.node(&mat[0], 36.).unwrap();
        assert_eq!(g.node_position, 6);
        assert!(
            g.node_letters.0.is_none(),
            "leaving a non-Char node must lift the active run"
        );
    }
}
