//! Build the ink for one document unit before measuring it for the current line.
use super::{Glyph, Glyphs, fine, glyph, normal};
use crate::{Parameters, Result, text::Node};
use rand::RngExt;
use rand_chacha::ChaCha8Rng;

pub(super) struct PreparedGlyph {
    pub(super) glyph: Glyph,
    pub(super) compound: bool,
    pub(super) fine_parts: Option<fine::Parts>,
    pub(super) flow_parts: Option<Vec<glyph::PositionedGlyph>>,
}

pub(super) struct UnitComposer<'a> {
    p: &'a Parameters,
    text: &'a str,
    source: Option<&'a [[u32; 2]]>,
    page_size: (u32, u32),
    // Captured on the first simulated mistake; repeated mistakes use the same candidate order.
    candidates: Option<Vec<char>>,
    letters: glyph::flow::Sequence,
}

impl<'a> UnitComposer<'a> {
    pub(super) fn new(
        p: &'a Parameters,
        text: &'a str,
        source: Option<&'a [[u32; 2]]>,
        page_size: (u32, u32),
    ) -> Self {
        Self {
            p,
            text,
            source,
            page_size,
            candidates: None,
            letters: Default::default(),
        }
    }

    pub(super) fn prepare(
        &mut self,
        glyphs: &mut Glyphs<'_>,
        rng: &mut ChaCha8Rng,
        unit: &[Node],
        index: usize,
        node_index: usize,
    ) -> Result<PreparedGlyph> {
        let p = self.p;
        let size = (p.font_size + normal(rng, p.font_size_sigma)).clamp(1., 2048.);
        let (mut glyph, fine_parts, flow_parts) = if glyph::flow::enabled(p)
            && let [Node::Char(c)] = unit
            && c.is_ascii_alphanumeric()
        {
            let run = self.letters.next(*c, node_index, p.seed);
            let letter = glyphs.write_letter(*c, size, node_index, run, p.latin_flow)?;
            (letter.compact(size), None, None)
        } else if glyph::flow::enabled(p)
            && unit.len() > 1
            && unit.iter().all(|node| matches!(node, Node::Char(_)))
            && unit
                .iter()
                .any(|node| matches!(node, Node::Char(c) if c.is_ascii_alphanumeric()))
        {
            glyphs.begin_unit(index);
            let (advance, children) =
                glyphs.flow_sequence_parts(unit, size, node_index, &mut self.letters, p)?;
            let glyph = Glyphs::compose(advance, children.clone(), vec![])?;
            let fine_parts = p
                .fine_edit
                .then(|| fine::Parts::new(&glyph, children.clone(), node_index, self.source));
            (glyph, fine_parts, Some(children))
        } else if p.fine_edit
            && unit.len() > 1
            && unit.iter().all(|node| matches!(node, Node::Char(_)))
        {
            glyphs.begin_unit(index);
            let (advance, children) = glyphs.sequence_parts(unit, size, 0, false)?;
            let glyph = Glyphs::compose(advance, children.clone(), vec![])?;
            let parts = fine::Parts::new(&glyph, children, node_index, self.source);
            (glyph, Some(parts), None)
        } else {
            (glyphs.unit(unit, size, index)?, None, None)
        };
        let node = &unit[0];
        if p.han_variation != 0
            && let [Node::Char(c)] = unit
        {
            glyph.vary_han(*c, node_index, p);
        }
        // Proportional text draws the probability for whitespace too, to preserve the seed stream.
        if !p.monospaced
            && rng.random::<f32>() < p.strikethrough_probability
            && !matches!(node, Node::Char(c) if c.is_whitespace())
        {
            if p.smart_strikethrough {
                if let [Node::Char(target_c)] = unit
                    && target_c.is_alphabetic()
                    && !glyph::is_circled(*target_c)
                    && let Some(c) = self.smart_wrong_character(*target_c, node_index, rng)
                {
                    let wrong = glyphs.glyph(c, size)?;
                    let pen_px = glyphs.pen_thickness(size);
                    return Ok(PreparedGlyph {
                        glyph: smart_cross_out(wrong, glyph, p, pen_px, rng, glyphs.legacy_mask())?,
                        compound: true,
                        fine_parts: None,
                        flow_parts: None,
                    });
                }
            } else if let Some(c) = self.wrong_character(rng) {
                let wrong = glyphs.glyph(c, size)?;
                return Ok(PreparedGlyph {
                    glyph: cross_out(wrong, glyph, p, self.page_size, rng, glyphs.legacy_mask())?,
                    compound: true,
                    fine_parts: None,
                    flow_parts: None,
                });
            }
        }
        let compound = unit.len() > 1
            || !matches!(node, Node::Char(_))
            || matches!(node, Node::Char(c) if glyph::is_circled(*c));
        Ok(PreparedGlyph {
            glyph,
            compound,
            fine_parts,
            flow_parts,
        })
    }

    fn wrong_character(&mut self, rng: &mut ChaCha8Rng) -> Option<char> {
        let candidates = self.candidates.get_or_insert_with(|| {
            self.text
                .chars()
                .filter(|c| !c.is_whitespace() && !"，。！？,.!?".contains(*c))
                .take(1024)
                .collect()
        });
        if candidates.is_empty() {
            return None;
        }
        Some(candidates[rng.random_range(0..candidates.len())])
    }

    fn smart_wrong_character(
        &mut self,
        target: char,
        node_index: usize,
        rng: &mut ChaCha8Rng,
    ) -> Option<char> {
        let is_latin = target.is_ascii_alphabetic();
        let chars: Vec<char> = self.text.chars().collect();
        let center = node_index.min(chars.len());
        let start = center.saturating_sub(32);
        let end = (center + 32).min(chars.len());
        let nearby: Vec<char> = chars[start..end]
            .iter()
            .copied()
            .filter(|&c| {
                c != target
                    && c.is_alphabetic()
                    && !glyph::is_circled(c)
                    && c.is_ascii_alphabetic() == is_latin
            })
            .collect();
        if !nearby.is_empty() {
            return Some(nearby[rng.random_range(0..nearby.len())]);
        }
        let same_script: Vec<char> = chars
            .into_iter()
            .filter(|&c| {
                c != target
                    && c.is_alphabetic()
                    && !glyph::is_circled(c)
                    && c.is_ascii_alphabetic() == is_latin
            })
            .take(256)
            .collect();
        if !same_script.is_empty() {
            return Some(same_script[rng.random_range(0..same_script.len())]);
        }
        None
    }
}

fn smart_cross_out(
    wrong: Glyph,
    correct: Glyph,
    p: &Parameters,
    pen_px: f32,
    rng: &mut ChaCha8Rng,
    legacy: bool,
) -> Result<Glyph> {
    let width = (pen_px * (1.05 + rng.random_range(-0.12..0.18)))
        .round()
        .clamp(2., (p.font_size * 0.09).max(3.)) as i32;
    let pad_x = (p.font_size * 0.08).round().max(2.) as i32;
    let x0 = (wrong.left - pad_x).max(0);
    let x1 = wrong.right() + pad_x;
    let y0 = wrong.top;
    let y1 = wrong.bottom().max(y0 + 4);
    let ym = (y0 + y1) / 2;
    let h = (y1 - y0).max(6);
    let w = (x1 - x0).max(6);
    let jitter = |rng: &mut ChaCha8Rng, scale: f32| -> i32 {
        rng.random_range(-scale..scale).round() as i32
    };
    let mut paths: Vec<(Vec<(i32, i32)>, i32)> = Vec::new();
    match rng.random_range(0u8..3) {
        0 => {
            // Double diagonal slash (//)
            let sep = (w as f32 * 0.24).round().max(3.) as i32;
            for offset in [-sep / 2, sep / 2] {
                let p0 = (
                    (x0 + offset + jitter(rng, 2.)).max(0),
                    y1 - h / 8 + jitter(rng, 2.),
                );
                let mid = (
                    (x0 + x1) / 2 + offset + jitter(rng, 2.5),
                    ym + jitter(rng, 2.5),
                );
                let p1 = (x1 + offset + jitter(rng, 2.), y0 + h / 8 + jitter(rng, 2.));
                paths.push((vec![p0, mid, p1], width));
            }
        }
        1 => {
            // Double slightly slanted horizontal strikethrough (==)
            let dy = (h as f32 * 0.16).round().max(3.) as i32;
            let slope = jitter(rng, 3.);
            for row in [-dy, dy] {
                let p0 = (x0 + jitter(rng, 2.), ym + row + slope + jitter(rng, 1.5));
                let mid = ((x0 + x1) / 2, ym + row + jitter(rng, 2.));
                let p1 = (x1 + jitter(rng, 2.), ym + row - slope + jitter(rng, 1.5));
                paths.push((vec![p0, mid, p1], width));
            }
        }
        _ => {
            // Quick hand-drawn Z-scribble covering the mistaken character
            let p0 = (x0 + jitter(rng, 2.), y0 + h / 4 + jitter(rng, 2.));
            let p1 = (x1 + jitter(rng, 2.), y0 + h / 5 + jitter(rng, 2.));
            let p2 = (x0 + jitter(rng, 2.), y1 - h / 5 + jitter(rng, 2.));
            let p3 = (x1 + jitter(rng, 2.), y1 - h / 4 + jitter(rng, 2.));
            paths.push((vec![p0, p1, p2, p3], width));
        }
    }
    let stroke_right = paths
        .iter()
        .flat_map(|(pts, _)| pts.iter().map(|pt| pt.0))
        .max()
        .unwrap_or(wrong.right())
        + width / 2
        + 2;
    let shift = (wrong.advance + p.word_spacing)
        .max(wrong.right() as f32)
        .max(stroke_right as f32)
        .round() as i32;
    Glyphs::compose_paths(
        correct.advance + shift as f32,
        vec![(wrong, 0, 0), (correct, shift, 0)],
        paths,
        legacy,
    )
}

fn cross_out(
    wrong: Glyph,
    correct: Glyph,
    p: &Parameters,
    (w, h): (u32, u32),
    rng: &mut ChaCha8Rng,
    legacy: bool,
) -> Result<Glyph> {
    let length = (p.font_size * 2f32.sqrt() + normal(rng, p.strikethrough_length_sigma))
        .clamp(0., (w as f32 + h as f32).min(16384.));
    let angle = (45. + normal(rng, p.strikethrough_angle_sigma)).to_radians();
    let width = (p.strikethrough_width + normal(rng, p.strikethrough_width_sigma))
        .clamp(1., (w.min(h) as f32).clamp(1., 256.)) as i32;
    let sy = wrong.top as f32 + length / 7.;
    let path = vec![
        ((length / 7.).round() as i32, sy.round() as i32),
        (
            (length / 7. + length * angle.cos() * 5. / 7.).round() as i32,
            (sy + length * angle.sin() * 5. / 7.).round() as i32,
        ),
    ];
    // 2026-10-15：正确字写在错字和完整删除线之后，不能让较长删除线划到正确内容。
    let stroke_right = path.iter().map(|point| point.0).max().unwrap_or(0) + width / 2 + 2;
    let shift = (wrong.advance + p.word_spacing)
        .max(wrong.right() as f32)
        .max(stroke_right as f32)
        .round() as i32;
    Glyphs::compose_paths(
        correct.advance + shift as f32,
        vec![(wrong, 0, 0), (correct, shift, 0)],
        vec![(path, width)],
        legacy,
    )
}
