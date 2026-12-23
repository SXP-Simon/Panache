//! 2026-10-15：公式自然字距与基于实际墨迹的上下标贴合，独立于正文整格布局。
use super::*;
impl Glyphs<'_> {
    pub(super) fn sequence(&mut self, nodes: &[Node], size: f32) -> Result<Glyph> {
        self.sequence_at(nodes, size, 0)
    }
    pub(super) fn sequence_at(&mut self, nodes: &[Node], size: f32, depth: usize) -> Result<Glyph> {
        let (advance, children) = self.sequence_parts(nodes, size, depth, false)?;
        Self::compose(advance, children, vec![])
    }
    pub(super) fn math_sequence_at(
        &mut self,
        nodes: &[Node],
        size: f32,
        depth: usize,
    ) -> Result<Glyph> {
        let (advance, children) = self.sequence_parts(nodes, size, depth, true)?;
        Self::compose(advance, children, vec![])
    }
    pub(in crate::render) fn sequence_parts(
        &mut self,
        nodes: &[Node],
        size: f32,
        depth: usize,
        math: bool,
    ) -> Result<(f32, Vec<PositionedGlyph>)> {
        let mut x: f32 = 0.;
        let mut children: Vec<PositionedGlyph> = Vec::new();
        let mut child_bytes = 0usize;
        let mut script_anchor: Option<ScriptBase> = None;
        let mut phantom_anchor: Option<ScriptBase> = None;
        for node in nodes {
            let (glyph, at) = if self.staggered_scripts
                && let Node::Scripts { upper, lower } = node
            {
                let base = if let Some(anchor) = script_anchor {
                    anchor
                } else if let Some(anchor) = phantom_anchor {
                    anchor
                } else {
                    let anchor = ScriptBase::of(&self.glyph('x', size)?);
                    phantom_anchor = Some(anchor);
                    anchor
                };
                let glyph = self.scripts_on(upper, lower, size, base, depth + 1)?;
                let at = if let Some((prev, prev_x, _)) = children.last() {
                    prev_x + prev.right() + (size * 0.035).round().max(1.) as i32 - glyph.left
                } else {
                    x.round() as i32
                };
                (glyph, at)
            } else if !self.staggered_scripts
                && let (Node::Scripts { upper, lower }, Some((base, base_x, _))) =
                    (node, children.last())
            {
                let metrics = ScriptBase::of(base);
                let prev_right = base.right();
                let prev_x = *base_x;
                let glyph = self.scripts_on(upper, lower, size, metrics, depth + 1)?;
                let at = prev_x + prev_right + (size * 0.035).round().max(1.) as i32 - glyph.left;
                (glyph, at)
            } else {
                // Both preparers use ASCII '-' for subtraction. Its meaning is
                // explicit in a radical, fraction or script. Prose keeps its hyphen.
                let mut glyph = if math
                    && self.math_writing_style == crate::MathWritingStyle::Loose
                    && matches!(node, Node::Char('-'))
                {
                    self.glyph('−', size)?
                } else {
                    self.node_at(node, size, depth + 1)?
                };
                if matches!(node, Node::Char(_))
                    && !super::super::units::keeps_grid_cell(std::slice::from_ref(node))
                {
                    glyph = glyph.compact(size);
                }
                script_anchor = Some(ScriptBase::of(&glyph));
                (glyph, x.round() as i32)
            };
            child_bytes = child_bytes.saturating_add(glyph.mask.len());
            if child_bytes > 16_000_000 {
                return Err(Error::new("invalid_layout", "数学子结构超过内存预算"));
            }
            x = at as f32 + glyph.advance;
            children.push((glyph, at, 0));
            if x > 32768. {
                return Err(Error::new("invalid_layout", "数学结构过宽"));
            }
        }
        Ok((x, children))
    }
    pub(in crate::render) fn flow_sequence_parts(
        &mut self,
        nodes: &[Node],
        size: f32,
        node_index: usize,
        letters: &mut flow::Sequence,
        p: &Parameters,
    ) -> Result<(f32, Vec<PositionedGlyph>)> {
        let mut x: f32 = 0.;
        let mut children: Vec<PositionedGlyph> = Vec::new();
        let mut child_bytes = 0usize;
        for (offset, node) in nodes.iter().enumerate() {
            let mut glyph = match *node {
                Node::Char(c) if c.is_ascii_alphanumeric() => {
                    let run = letters.next(c, node_index + offset, p.seed);
                    self.write_letter(c, size, node_index + offset, run, p.latin_flow)?
                }
                _ => self.node_at(node, size, 1)?,
            };
            if matches!(node, Node::Char(_))
                && !super::super::units::keeps_grid_cell(std::slice::from_ref(node))
            {
                glyph = glyph.compact(size);
            }
            let at = x.round() as i32;
            child_bytes = child_bytes.saturating_add(glyph.mask.len());
            if child_bytes > 16_000_000 {
                return Err(Error::new("invalid_layout", "数学子结构超过内存预算"));
            }
            x = at as f32 + glyph.advance;
            children.push((glyph, at, 0));
            if x > 32768. {
                return Err(Error::new("invalid_layout", "数学结构过宽"));
            }
        }
        Ok((x, children))
    }
    pub(super) fn scripts(
        &mut self,
        upper: &[Node],
        lower: &[Node],
        size: f32,
        base: &Glyph,
        depth: usize,
    ) -> Result<Glyph> {
        self.scripts_on(upper, lower, size, ScriptBase::of(base), depth)
    }
    fn scripts_on(
        &mut self,
        upper: &[Node],
        lower: &[Node],
        size: f32,
        base: ScriptBase,
        depth: usize,
    ) -> Result<Glyph> {
        let mut advance: f32 = 0.;
        let mut children = Vec::new();
        for (nodes, is_upper) in [(upper, true), (lower, false)] {
            if nodes.is_empty() {
                continue;
            }
            let glyph =
                self.math_sequence_at(nodes, (size * 0.65).round().max(8.).min(size), depth + 1)?;
            let dy = if is_upper {
                base.top + (base.height as f32 * 0.40).round() as i32 - glyph.bottom()
            } else {
                base.bottom - (base.height as f32 * 0.12).round() as i32 - glyph.top
            };
            advance = advance.max(glyph.advance + (size * 0.025).round().max(1.));
            children.push((glyph, 0, dy));
        }
        Self::compose(advance, children, vec![])
    }
}

#[derive(Clone, Copy)]
struct ScriptBase {
    top: i32,
    bottom: i32,
    height: u32,
}

impl ScriptBase {
    fn of(glyph: &Glyph) -> Self {
        Self {
            top: glyph.top,
            bottom: glyph.bottom(),
            height: glyph.mask.height(),
        }
    }
}
