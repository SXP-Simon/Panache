//! Build the ink for one document unit before measuring it for the current line.
use super::{Glyph, Glyphs, fine, glyph, normal};
use crate::{Parameters, Result, text::Node};
use rand::RngExt;
use rand_chacha::ChaCha8Rng;

pub(super) struct PreparedGlyph {
    pub(super) glyph: Glyph,
    pub(super) compound: bool,
    pub(super) han_offset: i8,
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
        let mut han_offset = 0;
        let (mut glyph, fine_parts, flow_parts) = if glyphs.allow_ligatures
            && (2..=4).contains(&unit.len())
            && unit.iter().all(|node| matches!(node, Node::Char(_)))
            && let Some((len, res)) = {
                let chars: Vec<char> = unit
                    .iter()
                    .filter_map(|n| match *n {
                        Node::Char(c) => Some(c),
                        _ => None,
                    })
                    .collect();
                glyphs
                    .single_line_ligature(&chars, size)
                    .filter(|(len, _)| *len == chars.len())
            } {
            let _ = len;
            (res?, None, None)
        } else if glyph::flow::enabled(p)
            && let [Node::Char(c)] = unit
            && c.is_ascii_alphanumeric()
        {
            let run = self.letters.next(*c, node_index, p.seed);
            let letter = glyphs.write_letter(*c, size, node_index, run, p.latin_flow)?;
            let letter = if glyphs.book.uses_single_line(*c) {
                letter.keep_single_line_bearings(size)
            } else {
                letter.compact(size)
            };
            (letter, None, None)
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
            let flow_parts = (children.len() == unit.len()).then_some(children);
            (glyph, fine_parts, flow_parts)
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
            let (glyph, offset) = glyphs.layout_unit(unit, size, index)?;
            han_offset = offset;
            (glyph, None, None)
        };
        let node = &unit[0];
        if p.han_variation != 0
            && let [Node::Char(c)] = unit
            && !glyphs.book.uses_single_line(*c)
        {
            glyph.vary_han(*c, node_index, p);
        }
        // Proportional text draws the probability for whitespace too, to preserve the seed stream.
        if !p.monospaced
            && rng.random::<f32>() < p.strikethrough_probability
            && !matches!(node, Node::Char(c) if c.is_whitespace())
            && let Some(c) = self.wrong_character(rng)
        {
            let wrong = glyphs.glyph(c, size)?;
            let glyph = Glyphs::adjust_strokes(glyph, han_offset)?;
            return Ok(PreparedGlyph {
                glyph: cross_out(
                    wrong,
                    glyph,
                    p,
                    self.page_size,
                    rng,
                    glyphs.legacy_mask(),
                    glyphs.record_native_paths(),
                )?,
                compound: true,
                han_offset: 0,
                fine_parts: None,
                flow_parts: None,
            });
        }
        let compound = unit.len() > 1
            || !matches!(node, Node::Char(_))
            || matches!(node, Node::Char(c) if glyph::is_circled(*c));
        Ok(PreparedGlyph {
            glyph,
            compound,
            han_offset,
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
}

fn cross_out(
    wrong: Glyph,
    correct: Glyph,
    p: &Parameters,
    (w, h): (u32, u32),
    rng: &mut ChaCha8Rng,
    legacy: bool,
    record_paths: bool,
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
    Glyphs::compose_recorded_paths(
        correct.advance + shift as f32,
        vec![(wrong, 0, 0), (correct, shift, 0)],
        vec![(path, width)],
        legacy,
        record_paths,
    )
}
