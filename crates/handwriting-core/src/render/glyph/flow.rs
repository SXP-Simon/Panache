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
#[derive(Default)]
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
            Cancellation, RenderRequest,
            glyph::{Glyphs, tests::book},
            render,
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
}
