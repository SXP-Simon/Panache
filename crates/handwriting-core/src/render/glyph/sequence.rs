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
        let mut last_script_bounds: Option<(i32, i32, u32)> = None;
        for node in nodes {
            let mut next_script_bounds = None;
            let (glyph, at) = if let (Node::Scripts { upper, lower }, Some((base, base_x, _))) =
                (node, children.last())
            {
                let (top, bottom, height) =
                    last_script_bounds.unwrap_or((base.top, base.bottom(), base.mask.height()));
                let glyph =
                    self.scripts_at_bounds(upper, lower, size, top, bottom, height, depth + 1)?;
                let at = base_x + base.right() + (size * 0.035).round().max(1.) as i32 - glyph.left;
                (glyph, at)
            } else if let Node::Prescript { base, above, below } = node {
                let (glyph, top, bottom, height) =
                    self.prescript_with_base(base, above, below, size, depth)?;
                next_script_bounds = Some((top, bottom, height));
                (glyph, x.round() as i32)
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
                (glyph, x.round() as i32)
            };
            last_script_bounds = next_script_bounds;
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
        self.scripts_at_bounds(
            upper,
            lower,
            size,
            base.top,
            base.bottom(),
            base.mask.height(),
            depth,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn scripts_at_bounds(
        &mut self,
        upper: &[Node],
        lower: &[Node],
        size: f32,
        base_top: i32,
        base_bottom: i32,
        base_height: u32,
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
                base_top + (base_height as f32 * 0.40).round() as i32 - glyph.bottom()
            } else {
                base_bottom - (base_height as f32 * 0.12).round() as i32 - glyph.top
            };
            advance = advance.max(glyph.advance + (size * 0.025).round().max(1.));
            children.push((glyph, 0, dy));
        }
        Self::compose(advance, children, vec![])
    }
}
