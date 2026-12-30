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
        self.node_letters.lift();
        let mut x: f32 = 0.;
        let mut children: Vec<PositionedGlyph> = Vec::new();
        let mut child_bytes = 0usize;
        let spans = if self.tall_delimiters {
            delimiters::top_level_tall_spans(nodes)
        } else {
            Vec::new()
        };
        let mut span_idx = 0usize;
        let mut last_non_prime_base: Option<usize> = None;
        let mut last_script_bounds: Option<(i32, i32, u32)> = None;
        let mut prev_was_tall_span = false;
        let mut script_anchor: Option<(ScriptBase, bool, bool)> = None;
        let mut phantom_anchor: Option<ScriptBase> = None;
        let mut prev_char_and_at: Option<(char, i32)> = None;
        let mut index = 0usize;
        while index < nodes.len() {
            let node = &nodes[index];
            let mut consumed = 1usize;
            let mut is_script_attachment = false;
            let mut consumed_span = false;
            let mut next_script_bounds = None;
            let (glyph, at) = if let Some(span) = spans.get(span_idx)
                && index == span.open_start
            {
                span_idx += 1;
                consumed_span = true;
                consumed = span.close_start + span.close_len - index;
                let glyph = self.delimited_span(span, nodes, size, depth)?;
                script_anchor = Some((ScriptBase::of(&glyph), false, true));
                (glyph, x.round() as i32)
            } else if !math
                && self.allow_ligatures
                && matches!(node, Node::Char(_))
                && let Some((len, res)) = {
                    let mut chars = Vec::with_capacity(4);
                    for n in nodes[index..].iter().take(4) {
                        match *n {
                            Node::Char(c) if !c.is_whitespace() => chars.push(c),
                            _ => break,
                        }
                    }
                    self.single_line_ligature(&chars, size)
                        .filter(|(len, _)| {
                            !matches!(nodes.get(index + len), Some(Node::Scripts { .. }))
                                && (!self.prime_scripts
                                    || !matches!(nodes.get(index + len), Some(Node::Char(c)) if super::super::units::is_prime_char(*c)))
                        })
                }
            {
                consumed = len;
                let glyph = res?;
                if let (Some((prev_c, prev_at)), Some(svg), Node::Char(first_c)) =
                    (prev_char_and_at, self.book.single_line_font(), node)
                {
                    let kern = svg.kern_em(prev_c, *first_c) * size;
                    if kern != 0.0 {
                        x = (x + kern).max(prev_at as f32 + 1.0);
                    }
                }
                script_anchor = Some((ScriptBase::of(&glyph), false, false));
                (glyph, x.round() as i32)
            } else if self.prime_scripts
                && let Node::Scripts { upper, lower } = node
                && upper.is_empty()
                && !lower.is_empty()
                && index > 0
                && super::super::units::is_prime_script_base(&nodes[index - 1])
                && let Some((base, base_x, _)) = children.last()
                && base.ink
                && let prime_count = nodes[index + 1..]
                    .iter()
                    .take_while(
                        |n| matches!(n, Node::Char(c) if super::super::units::is_unicode_prime(*c)),
                    )
                    .count()
                && prime_count >= 1
            {
                is_script_attachment = true;
                consumed = 1 + prime_count;
                let base_right = base.right();
                let base_x = *base_x;
                let base_clone = base.clone();
                let glyph = self.prime_subscript(
                    &nodes[index + 1..index + 1 + prime_count],
                    lower,
                    size,
                    &base_clone,
                    depth + 1,
                )?;
                let at = base_x + base_right + (size * 0.035).round().max(1.) as i32 - glyph.left;
                (glyph, at)
            } else if self.prime_scripts
                && index > 0
                && super::super::units::is_prime_script_base(&nodes[index - 1])
                && let Some((base, base_x, _)) = children.last()
                && base.ink
                && let prime_count = nodes[index..]
                    .iter()
                    .take_while(
                        |n| matches!(n, Node::Char(c) if super::super::units::is_prime_char(*c)),
                    )
                    .count()
                && prime_count >= 1
                && let Some(Node::Scripts { upper, lower }) = nodes.get(index + prime_count)
                && upper.is_empty()
                && !lower.is_empty()
            {
                is_script_attachment = true;
                consumed = prime_count + 1;
                let base_right = base.right();
                let base_x = *base_x;
                let base_clone = base.clone();
                let glyph = self.prime_subscript(
                    &nodes[index..index + prime_count],
                    lower,
                    size,
                    &base_clone,
                    depth + 1,
                )?;
                let at = base_x + base_right + (size * 0.035).round().max(1.) as i32 - glyph.left;
                (glyph, at)
            } else if self.written_fine30
                && matches!(node, Node::Char('∬'))
                && matches!(nodes.get(index + 1), Some(Node::Char('∬')))
            {
                consumed = 2;
                let glyph = self.glyph('⨌', size)?;
                script_anchor = Some((ScriptBase::of(&glyph), false, true));
                (glyph, x.round() as i32)
            } else if self.staggered_scripts
                && let Node::Scripts { upper, lower } = node
            {
                is_script_attachment = true;
                let (mut anchor, clamp_upper, clamp_tall) = if let Some(anchor) = script_anchor {
                    anchor
                } else if let Some(anchor) = phantom_anchor {
                    (anchor, false, false)
                } else {
                    let anchor = ScriptBase::of(&self.glyph('x', size)?);
                    phantom_anchor = Some(anchor);
                    (anchor, false, false)
                };
                if self.written_fine30 && !clamp_tall {
                    let in_multi_slot_chain =
                        matches!(nodes.get(index + 1), Some(Node::Scripts { .. }))
                            || (index > 0 && matches!(nodes[index - 1], Node::Scripts { .. }));
                    if in_multi_slot_chain {
                        let x_ref = ScriptBase::of(&self.glyph('x', size)?);
                        let top = anchor.top.min(x_ref.top);
                        let bottom = if clamp_upper { 0 } else { 0.max(x_ref.bottom) };
                        anchor = ScriptBase {
                            top,
                            bottom,
                            height: (bottom - top).max(1) as u32,
                        };
                    }
                }
                let glyph = if self.prime_scripts
                    && !lower.is_empty()
                    && index > 0
                    && matches!(nodes[index - 1], Node::Char(c) if super::super::units::is_prime_char(c))
                {
                    let lower_base = match last_non_prime_base {
                        Some(base_idx) => ScriptBase::of(&children[base_idx].0),
                        None => ScriptBase::of(&self.glyph('x', size)?),
                    };
                    self.scripts_with_bases(
                        upper,
                        lower,
                        size,
                        anchor,
                        lower_base,
                        None,
                        clamp_upper,
                        prev_was_tall_span,
                        depth + 1,
                    )?
                } else {
                    self.scripts_with_bases(
                        upper,
                        lower,
                        size,
                        anchor,
                        anchor,
                        None,
                        clamp_upper,
                        clamp_tall,
                        depth + 1,
                    )?
                };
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
                is_script_attachment = true;
                let base_right = base.right();
                let base_x = *base_x;
                let base_metrics = ScriptBase::of(base);
                let clamp_upper =
                    index > 0 && crate::text::is_descender_script_base(&nodes[index - 1]);
                let glyph = if self.prime_scripts
                    && !lower.is_empty()
                    && index > 0
                    && matches!(nodes[index - 1], Node::Char(c) if super::super::units::is_prime_char(c))
                {
                    let lower_base = match last_non_prime_base {
                        Some(base_idx) => ScriptBase::of(&children[base_idx].0),
                        None => ScriptBase::of(&self.glyph('x', size)?),
                    };
                    self.scripts_with_bases(
                        upper,
                        lower,
                        size,
                        base_metrics,
                        lower_base,
                        None,
                        clamp_upper,
                        prev_was_tall_span,
                        depth + 1,
                    )?
                } else {
                    self.scripts_with_bases(
                        upper,
                        lower,
                        size,
                        base_metrics,
                        base_metrics,
                        last_script_bounds,
                        clamp_upper,
                        prev_was_tall_span,
                        depth + 1,
                    )?
                };
                let at = base_x + base_right + (size * 0.035).round().max(1.) as i32 - glyph.left;
                (glyph, at)
            } else if let Node::Prescript { base, above, below } = node {
                let (glyph, top, bottom, height) =
                    self.prescript_with_base(base, above, below, size, depth)?;
                next_script_bounds = Some((top, bottom, height));
                script_anchor = Some((
                    ScriptBase {
                        top,
                        bottom,
                        height,
                    },
                    false,
                    false,
                ));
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
                if let Node::Char(c) = node
                    && !super::super::units::keeps_grid_cell(std::slice::from_ref(node))
                {
                    glyph = if self.book.uses_single_line(*c) {
                        glyph.keep_single_line_bearings(size)
                    } else {
                        glyph.compact(size)
                    };
                }
                let clamp_tall = self.written_fine30
                    && matches!(
                        node,
                        Node::Table(_)
                            | Node::Binomial(..)
                            | Node::StyledBinomial { .. }
                            | Node::InferenceRule(_)
                            | Node::VerticalArrow(_)
                            | Node::Boxed { .. }
                    );
                script_anchor = Some((
                    ScriptBase::of(&glyph),
                    crate::text::is_descender_script_base(node),
                    clamp_tall,
                ));
                if let (Some((prev_c, prev_at)), Some(svg), Node::Char(first_c)) =
                    (prev_char_and_at, self.book.single_line_font(), node)
                    && !super::super::units::keeps_grid_cell(std::slice::from_ref(node))
                {
                    let kern = svg.kern_em(prev_c, *first_c) * size;
                    if kern != 0.0 {
                        x = (x + kern).max(prev_at as f32 + 1.0);
                    }
                }
                (glyph, x.round() as i32)
            };
            last_script_bounds = next_script_bounds;
            child_bytes = child_bytes.saturating_add(glyph.mask.len());
            if child_bytes > 16_000_000 {
                return Err(Error::new("invalid_layout", "数学子结构超过内存预算"));
            }
            x = at as f32 + glyph.advance;
            prev_char_and_at = if !consumed_span
                && !is_script_attachment
                && let Node::Char(last_c) = nodes[index + consumed - 1]
            {
                Some((last_c, at))
            } else {
                None
            };
            let pushed_idx = children.len();
            let has_ink = glyph.ink;
            children.push((glyph, at, 0));
            if consumed_span {
                last_non_prime_base = None;
                prev_was_tall_span = true;
            } else if !is_script_attachment {
                prev_was_tall_span = false;
                if super::super::units::is_prime_script_base(node) && has_ink {
                    last_non_prime_base = Some(pushed_idx);
                } else if !matches!(node, Node::Char(c) if super::super::units::is_prime_char(*c)) {
                    last_non_prime_base = None;
                }
            }
            if x > 32768. {
                return Err(Error::new("invalid_layout", "数学结构过宽"));
            }
            index += consumed;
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
        let mut prev_char_and_at: Option<(char, i32)> = None;
        let mut offset = 0usize;
        while offset < nodes.len() {
            let node = &nodes[offset];
            let mut consumed = 1usize;
            let glyph = if self.allow_ligatures
                && matches!(node, Node::Char(_))
                && let Some((len, res)) = {
                    let mut chars = Vec::with_capacity(4);
                    for n in nodes[offset..].iter().take(4) {
                        match *n {
                            Node::Char(c) if !c.is_whitespace() => chars.push(c),
                            _ => break,
                        }
                    }
                    self.single_line_ligature(&chars, size)
                } {
                consumed = len;
                for k in 0..len {
                    if let Node::Char(c) = nodes[offset + k]
                        && c.is_ascii_alphanumeric()
                    {
                        letters.next(c, node_index + offset + k, p.seed);
                    }
                }
                res?
            } else {
                let mut g = match *node {
                    Node::Char(c) if c.is_ascii_alphanumeric() => {
                        let run = letters.next(c, node_index + offset, p.seed);
                        self.write_letter(c, size, node_index + offset, run, p.latin_flow)?
                    }
                    _ => self.node_at(node, size, 1)?,
                };
                if let Node::Char(c) = node
                    && !super::super::units::keeps_grid_cell(std::slice::from_ref(node))
                {
                    g = if self.book.uses_single_line(*c) {
                        g.keep_single_line_bearings(size)
                    } else {
                        g.compact(size)
                    };
                }
                g
            };
            if let (Some((prev_c, prev_at)), Some(svg), Node::Char(first_c)) =
                (prev_char_and_at, self.book.single_line_font(), node)
                && !super::super::units::keeps_grid_cell(std::slice::from_ref(node))
            {
                let kern = svg.kern_em(prev_c, *first_c) * size;
                if kern != 0.0 {
                    x = (x + kern).max(prev_at as f32 + 1.0);
                }
            }
            let at = x.round() as i32;
            child_bytes = child_bytes.saturating_add(glyph.mask.len());
            if child_bytes > 16_000_000 {
                return Err(Error::new("invalid_layout", "数学子结构超过内存预算"));
            }
            x = at as f32 + glyph.advance;
            prev_char_and_at = match nodes[offset + consumed - 1] {
                Node::Char(last_c) => Some((last_c, at)),
                _ => None,
            };
            children.push((glyph, at, 0));
            if x > 32768. {
                return Err(Error::new("invalid_layout", "数学结构过宽"));
            }
            offset += consumed;
        }
        Ok((x, children))
    }
    fn prime_subscript(
        &mut self,
        primes: &[Node],
        lower: &[Node],
        size: f32,
        base: &Glyph,
        depth: usize,
    ) -> Result<Glyph> {
        let mut prime_x: f32 = 0.;
        let mut prime_bytes = 0usize;
        let mut prime_parts = Vec::with_capacity(primes.len());
        for node in primes {
            let Node::Char(c) = *node else {
                continue;
            };
            let g = self.glyph(c, size)?;
            let g = if self.book.uses_single_line(c) {
                g.keep_single_line_bearings(size)
            } else {
                g.compact(size)
            };
            prime_bytes = prime_bytes.saturating_add(g.mask.len());
            if prime_bytes > 16_000_000 {
                return Err(Error::new("invalid_layout", "数学子结构超过内存预算"));
            }
            let px = prime_x.round() as i32;
            prime_x = px as f32 + g.advance;
            if prime_x > 32768. {
                return Err(Error::new("invalid_layout", "数学结构过宽"));
            }
            prime_parts.push((g, px, 0));
        }
        let prime_glyph = Self::compose(prime_x, prime_parts, vec![])?;
        let lower_size = (size * 0.65).round().max(8.).min(size);
        let lower_glyph = self.math_sequence_at(lower, lower_size, depth + 1)?;
        if prime_glyph
            .mask
            .len()
            .saturating_add(lower_glyph.mask.len())
            > 16_000_000
        {
            return Err(Error::new("invalid_layout", "数学子结构超过内存预算"));
        }
        let lower_dy =
            base.bottom() - (base.mask.height() as f32 * 0.12).round() as i32 - lower_glyph.top;
        let min_gap = (size * 0.06).round().max(1.) as i32;
        let prime_dy = if prime_glyph.ink && lower_glyph.ink {
            (lower_dy + lower_glyph.top - min_gap - prime_glyph.bottom()).min(0)
        } else {
            0
        };
        let slant_shift = if self.written_fine30 {
            ((self.pen.slant() * size * 0.18).round() as i32).max(0)
        } else {
            0
        };
        let prime_shift = -prime_glyph.left + slant_shift;
        let lower_shift = -lower_glyph.left;
        let lower_advance = (lower_glyph.advance + lower_shift as f32)
            .max(lower_glyph.mask.width() as f32)
            + (size * 0.025).round().max(1.);
        let prime_advance =
            (prime_glyph.advance + prime_shift as f32).max(prime_glyph.mask.width() as f32);
        let advance = prime_advance.max(lower_advance);
        Self::compose(
            advance,
            vec![
                (prime_glyph, prime_shift, prime_dy),
                (lower_glyph, lower_shift, lower_dy),
            ],
            vec![],
        )
    }
    pub(super) fn scripts(
        &mut self,
        upper: &[Node],
        lower: &[Node],
        size: f32,
        base: &Glyph,
        depth: usize,
    ) -> Result<Glyph> {
        let metrics = ScriptBase::of(base);
        self.scripts_with_bases(
            upper, lower, size, metrics, metrics, None, false, false, depth,
        )
    }
    #[allow(clippy::too_many_arguments)]
    fn scripts_with_bases(
        &mut self,
        upper: &[Node],
        lower: &[Node],
        size: f32,
        upper_base: ScriptBase,
        lower_base: ScriptBase,
        override_bounds: Option<(i32, i32, u32)>,
        clamp_upper: bool,
        clamp_tall_inset: bool,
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
                let (base_top, base_height) = match override_bounds {
                    Some((top, _, height)) => (top, height),
                    None => {
                        let upper_height =
                            if self.baseline_superscripts && clamp_upper && upper_base.top < 0 {
                                (upper_base.bottom.min(0) - upper_base.top).max(1) as u32
                            } else {
                                upper_base.height
                            };
                        (upper_base.top, upper_height)
                    }
                };
                let inset = if self.tall_delimiters && clamp_tall_inset {
                    (base_height as f32 * 0.40).min(size * 0.32)
                } else {
                    base_height as f32 * 0.40
                };
                base_top + inset.round() as i32 - glyph.bottom()
            } else {
                let (base_bottom, base_height) = match override_bounds {
                    Some((_, bottom, height)) => (bottom, height),
                    None => (lower_base.bottom, lower_base.height),
                };
                let inset = if self.tall_delimiters && clamp_tall_inset {
                    (base_height as f32 * 0.12).min(size * 0.14)
                } else {
                    base_height as f32 * 0.12
                };
                base_bottom - inset.round() as i32 - glyph.top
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
