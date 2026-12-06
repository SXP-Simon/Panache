//! 2026-10-15：测量与绘制共享基线坐标和真实墨迹边界；复合数学结构不依赖私用区字符。
use super::{FontBook, paste_mask};
use crate::{Error, Parameters, Result, text::Node};
use image::{GrayImage, Luma};
use std::collections::HashMap;
mod circled;
mod gesture;
use gesture::PenGesture;
mod pen;
mod radical;
mod stroke;
pub(super) fn is_circled(c: char) -> bool {
    circled::number(c).is_some()
}

#[derive(Clone)]
pub(super) struct Glyph {
    pub mask: GrayImage,
    pub advance: f32,
    pub left: i32,
    pub top: i32,
    pub ink: bool,
}
impl Glyph {
    pub fn right(&self) -> i32 {
        self.left + self.mask.width() as i32
    }
    pub fn bottom(&self) -> i32 {
        self.top + self.mask.height() as i32
    }
    pub fn empty(advance: f32) -> Self {
        Self {
            mask: GrayImage::new(1, 1),
            advance,
            left: 0,
            top: 0,
            ink: false,
        }
    }
    pub(super) fn compact(mut self, size: f32) -> Self {
        self.left = 0;
        self.advance = if self.ink {
            self.mask.width() as f32 + (size * 0.045).round().max(1.)
        } else {
            (size * 0.25).round().max(1.)
        };
        self
    }
    pub(super) fn step(&self, unit: &[Node], p: &Parameters, extra: f32, compound: bool) -> f32 {
        if (p.first_line_indent || p.monospaced) && matches!(unit, [Node::Char('\u{3000}')]) {
            p.font_size
        } else if let Some(cell) = super::units::fixed_cell(unit, p) {
            cell
        } else if p.grid_layout && super::units::keeps_grid_cell(unit) {
            (p.font_size + p.word_spacing).max(1.)
        } else {
            let step = self.advance + p.word_spacing + extra;
            if compound {
                step.max(self.right() as f32).max(1.)
            } else {
                step.max(1.)
            }
        }
    }
    pub(super) fn place_in_cell(self, cell: f32, legacy: bool) -> Self {
        let mut glyph = self.fit(cell, f32::INFINITY, legacy);
        glyph.left = ((cell - glyph.mask.width() as f32) / 2.).round().max(0.) as i32;
        glyph.advance = cell;
        glyph
    }
    pub fn fit(mut self, width: f32, height: f32, legacy: bool) -> Self {
        self.fit_in_place(width, height, legacy);
        self
    }

    pub(super) fn fit_in_place(&mut self, width: f32, height: f32, legacy: bool) {
        let footprint = self.advance.max(self.right() as f32) - self.left.min(0) as f32;
        let ratio = (width / footprint.max(1.))
            .min(height / self.mask.height() as f32)
            .min(1.);
        if ratio < 1. {
            let width = (self.mask.width() as f32 * ratio).floor().max(1.) as u32;
            let height = (self.mask.height() as f32 * ratio).floor().max(1.) as u32;
            self.resize_mask(width, height, legacy);
            self.left = (self.left as f32 * ratio).floor() as i32;
            self.top = (self.top as f32 * ratio).floor() as i32;
            self.advance = (self.advance * ratio).floor().max(1.);
        }
    }

    pub(super) fn resize_mask(&mut self, width: u32, height: u32, legacy: bool) {
        if legacy {
            let mut resized = GrayImage::new(width, height);
            for (x, y, p) in self.mask.enumerate_pixels() {
                let xx = x * width / self.mask.width();
                let yy = y * height / self.mask.height();
                resized[(xx, yy)][0] = resized[(xx, yy)][0].max(p[0]);
            }
            self.mask = resized;
        } else {
            self.mask = stroke::resize_coverage(&self.mask, width, height);
        }
    }
}
pub(super) struct Glyphs<'a> {
    pub book: &'a FontBook,
    latin_font: Option<&'static fontdue::Font>,
    latin_digits: bool,
    latin_scale: f32,
    root_widths: [std::cell::OnceCell<f32>; 2],
    cache: HashMap<(char, u32, Option<PenGesture>), Glyph>,
    unit_index: u64,
    symbol_index: u64,
    cache_bytes: usize,
    pen: pen::MathPen,
    math_writing_style: crate::MathWritingStyle,
    layout_version: crate::fine_edit::LayoutVersion,
    drawing_stream: u64,
}
type Path = (Vec<(i32, i32)>, i32);
pub(super) type PositionedGlyph = (Glyph, i32, i32);
impl<'a> Glyphs<'a> {
    pub fn new(book: &'a FontBook) -> Self {
        Self {
            book,
            latin_font: None,
            latin_digits: false,
            latin_scale: 1.,
            root_widths: Default::default(),
            cache: HashMap::new(),
            unit_index: 0,
            symbol_index: 0,
            cache_bytes: 0,
            pen: pen::MathPen::sample(book.primary()),
            math_writing_style: crate::MathWritingStyle::Neat,
            layout_version: crate::fine_edit::LayoutVersion::CURRENT,
            drawing_stream: 0,
        }
    }
    pub(super) fn legacy_mask(&self) -> bool {
        self.pen.legacy_mask
    }
    pub(super) fn set_layout_version(&mut self, version: crate::fine_edit::LayoutVersion) {
        if self.layout_version != version {
            self.cache.clear();
            self.cache_bytes = 0;
        }
        self.layout_version = version;
        self.pen.legacy_mask = version.legacy_mask();
        self.pen.freehand_turns = version >= crate::fine_edit::LayoutVersion::Fine18;
        self.pen.variable_contact = version >= crate::fine_edit::LayoutVersion::Fine17;
        self.pen.legacy_shaped_strokes = version == crate::fine_edit::LayoutVersion::Fine11
            && self.math_writing_style == crate::MathWritingStyle::Loose;
    }
    pub fn with_parameters(book: &'a FontBook, p: &Parameters) -> Result<Self> {
        let mut glyphs = Self::new(book);
        glyphs.math_writing_style = p.math_writing_style;
        glyphs.latin_font = p
            .latin_font
            .map(crate::fonts::LatinFont::load)
            .transpose()?;
        glyphs.latin_digits = p.latin_digits;
        glyphs.latin_scale = f32::from(p.latin_font_scale) / 100.;
        glyphs.pen.naturalness =
            ((p.perturb_theta_sigma / 0.05 + (p.perturb_x_sigma + p.perturb_y_sigma) / 6.) / 2.)
                .clamp(0., 1.);
        glyphs.pen.seed = p.seed;
        Ok(glyphs)
    }
    pub fn glyph(&mut self, c: char, size: f32) -> Result<Glyph> {
        if c == '\u{3000}' {
            return Ok(Glyph::empty(size));
        }
        let uses_latin = c.is_ascii_alphabetic() || (self.latin_digits && c.is_ascii_digit());
        let size = if uses_latin {
            size * self.latin_scale
        } else {
            size
        };
        let size = size.clamp(1., 2048.).round();
        let gesture = if self.math_writing_style == crate::MathWritingStyle::Loose
            && matches!(c, '+' | '=' | '<' | '>' | '{' | '}' | '±' | 'µ' | '×' | '÷' | '¬' |
                '\u{0370}'..='\u{03ff}' | '\u{2100}'..='\u{22ff}' | '\u{2a00}'..='\u{2aff}')
        {
            Some(self.symbol_gesture(c))
        } else {
            None
        };
        let key = (c, size as u32, gesture);
        let variant = gesture.map(|g| g.hand);
        if let Some(g) = self.cache.get(&key) {
            return Ok(g.clone());
        }
        use pen::greek::GlyphSource;
        let glyph = if let Some(glyph) = self.pen.loose_operator(c, size, gesture)? {
            glyph
        } else if let Some(glyph) = self.pen.quick_greek(c, size, gesture)? {
            glyph
        } else {
            match pen::greek::source(
                self.book.primary(),
                c,
                self.layout_version,
                variant.is_some(),
            ) {
                GlyphSource::Pen(letter) => self.pen.draw_greek(letter, size, gesture)?,
                GlyphSource::Font(font_char) => {
                    if matches!(c, '√' | '∛' | '∜')
                        && (gesture.is_some()
                            || self.layout_version >= crate::fine_edit::LayoutVersion::Fine14)
                    {
                        self.standalone_radical(c, size, gesture)?
                    } else if let Some(glyph) = self.circled(c, size)? {
                        glyph
                    } else if let Some(glyph) = self.pen.set_symbol(
                        self.book.primary(),
                        c,
                        size,
                        self.layout_version,
                        variant,
                    )? {
                        glyph
                    } else if let Some(glyph) = self.pen.symbol(c, size, variant)? {
                        glyph
                    } else {
                        let mut glyph = self.font_glyph(font_char, size, uses_latin)?;
                        if let Some(touch) = gesture
                            && self.pen.variable_contact
                            && PenGesture::uses_contact(c)
                            && self.book.for_char(font_char).lookup_glyph_index(font_char) != 0
                        {
                            touch.adjust_outline(&mut glyph.mask, self.pen.thickness(size));
                        }
                        glyph
                    }
                }
            }
        };
        if self.cache.len() >= 1024 || self.cache_bytes + glyph.mask.len() > 8 * 1024 * 1024 {
            self.cache.clear();
            self.cache_bytes = 0;
        }
        self.cache_bytes += glyph.mask.len();
        self.cache.insert(key, glyph.clone());
        Ok(glyph)
    }
    fn font_glyph(&self, c: char, size: f32, uses_latin: bool) -> Result<Glyph> {
        let selected = match self.latin_font {
            Some(font) if uses_latin && crate::fonts::visible_glyph(font, c) => font,
            _ => self.book.for_char(c),
        };
        let (m, data) = selected.rasterize(c, size);
        let advance = m.advance_width.max((m.xmin + m.width as i32) as f32);
        let glyph = if m.width == 0 || m.height == 0 {
            Glyph::empty(advance)
        } else {
            Self::check_size(m.width as u32, m.height as u32)?;
            Glyph {
                mask: GrayImage::from_raw(m.width as u32, m.height as u32, data).unwrap(),
                advance,
                left: m.xmin,
                top: -(m.height as i32) - m.ymin,
                ink: true,
            }
        };
        // 2026-10-15：裁去栅格化器的空白外缘，避免间距由透明 padding 决定。
        Ok(if glyph.ink { Self::trim(glyph) } else { glyph })
    }

    fn trim(mut g: Glyph) -> Glyph {
        let mut bounds = (g.mask.width(), g.mask.height(), 0, 0);
        for (x, y, p) in g.mask.enumerate_pixels() {
            if p[0] > 0 {
                bounds.0 = bounds.0.min(x);
                bounds.1 = bounds.1.min(y);
                bounds.2 = bounds.2.max(x + 1);
                bounds.3 = bounds.3.max(y + 1);
            }
        }
        if bounds.2 == 0 {
            return Glyph::empty(g.advance);
        }
        g.mask = image::imageops::crop_imm(
            &g.mask,
            bounds.0,
            bounds.1,
            bounds.2 - bounds.0,
            bounds.3 - bounds.1,
        )
        .to_image();
        g.left += bounds.0 as i32;
        g.top += bounds.1 as i32;
        g
    }
    fn check_size(w: u32, h: u32) -> Result<()> {
        if w > 32768 || h > 8192 || u64::from(w) * u64::from(h) > 16_000_000 {
            Err(Error::new("invalid_layout", "数学结构超过安全栅格化预算"))
        } else {
            Ok(())
        }
    }
    pub(super) fn compose(
        advance: f32,
        children: Vec<PositionedGlyph>,
        paths: Vec<Path>,
    ) -> Result<Glyph> {
        Self::compose_paths(advance, children, paths, false)
    }

    pub(super) fn compose_paths(
        advance: f32,
        children: Vec<PositionedGlyph>,
        paths: Vec<Path>,
        legacy: bool,
    ) -> Result<Glyph> {
        let mut bounds: Option<(i32, i32, i32, i32)> = None;
        let mut include = |b: (i32, i32, i32, i32)| {
            bounds = Some(match bounds {
                None => b,
                Some(a) => (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)),
            });
        };
        for (g, x, y) in &children {
            if g.ink {
                include((g.left + x, g.top + y, g.right() + x, g.bottom() + y));
            }
        }
        for (points, thickness) in &paths {
            let pad = thickness / 2;
            for &(x, y) in points {
                include((x - pad, y - pad, x + pad + 1, y + pad + 1));
            }
        }
        let Some((left, top, right, bottom)) = bounds else {
            return Ok(Glyph::empty(advance));
        };
        Self::check_size((right - left) as u32, (bottom - top) as u32)?;
        let mut mask = GrayImage::new((right - left) as u32, (bottom - top) as u32);
        for (g, x, y) in children {
            paste_mask(&mut mask, &g.mask, g.left + x - left, g.top + y - top);
        }
        for (points, thickness) in paths {
            for pair in points.windows(2) {
                let a = (pair[0].0 - left, pair[0].1 - top);
                let b = (pair[1].0 - left, pair[1].1 - top);
                if legacy {
                    Self::legacy_stroke(&mut mask, a, b, thickness);
                } else {
                    stroke::draw(&mut mask, a, b, thickness as f32, 0., false);
                }
            }
        }
        Ok(Self::trim(Glyph {
            mask,
            advance: advance.max(right as f32),
            left,
            top,
            ink: true,
        }))
    }
    // 2026-10-15：对角线使用四连通笔画，根钩和顶线在连通域扰动后仍保持连笔。
    fn legacy_stroke(mask: &mut GrayImage, a: (i32, i32), b: (i32, i32), thickness: i32) {
        let steps = (b.0 - a.0).abs().max((b.1 - a.1).abs()).max(1);
        let radius = thickness / 2;
        let mut previous = a;
        for step in 0..=steps {
            let t = step as f32 / steps as f32;
            let point = (
                (a.0 as f32 + (b.0 - a.0) as f32 * t).round() as i32,
                (a.1 as f32 + (b.1 - a.1) as f32 * t).round() as i32,
            );
            for center in [point, (point.0, previous.1)] {
                for dy in -radius..=radius {
                    for dx in -radius..=radius {
                        if dx * dx + dy * dy <= radius * radius {
                            let x = center.0 + dx;
                            let y = center.1 + dy;
                            if x >= 0
                                && y >= 0
                                && x < mask.width() as i32
                                && y < mask.height() as i32
                            {
                                mask[(x as u32, y as u32)] = Luma([255]);
                            }
                        }
                    }
                }
            }
            previous = point;
        }
    }
    fn next_drawing_rng(&mut self) -> rand_chacha::ChaCha8Rng {
        use rand::SeedableRng;
        let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(self.pen.seed);
        rng.set_stream(self.drawing_stream);
        self.drawing_stream += 1;
        rng
    }

    fn next_symbol_variant(&mut self) -> u8 {
        // Use four cached hands. Re-measuring a unit replays the same strokes
        // independently of cache hits, layout retries and page boundaries.
        let hash = self
            .pen
            .seed
            .wrapping_add(self.symbol_index)
            .wrapping_mul(0x9e37_79b9_7f4a_7c15);
        self.symbol_index = self.symbol_index.wrapping_add(1);
        (hash >> 62) as u8
    }

    pub(super) fn begin_unit(&mut self, index: usize) {
        self.drawing_stream = (index as u64) << 32;
        self.unit_index = index as u64;
        self.symbol_index = index as u64;
    }

    pub fn unit(&mut self, nodes: &[Node], size: f32, index: usize) -> Result<Glyph> {
        self.begin_unit(index);
        if nodes.len() == 1 {
            let mut glyph = self.node(&nodes[0], size)?;
            if matches!(nodes[0], Node::Char(_)) && !super::units::keeps_grid_cell(nodes) {
                glyph = glyph.compact(size);
            }
            Ok(glyph)
        } else {
            self.sequence(nodes, size)
        }
    }
    pub fn node(&mut self, n: &Node, size: f32) -> Result<Glyph> {
        self.node_at(n, size, 0)
    }
    fn node_at(&mut self, n: &Node, size: f32, depth: usize) -> Result<Glyph> {
        if depth > 64 {
            return Err(Error::new("invalid_layout", "数学结构嵌套过深"));
        }
        let small = (size * 0.76).round().max(10.).min(size);
        let gap = (size * 0.08).round().max(2.) as i32;
        let thickness = (size * 0.035).round().max(1.) as i32;
        match n {
            Node::Char(c) => self.glyph(*c, size),
            Node::Arrow(arrow) => self.annotated_arrow(arrow, size, depth),
            Node::Boxed { body, style } => self.boxed(body, *style, size, depth),
            Node::Stack { base, above, below } => self.stack(base, above, below, size, depth),
            Node::Table(table) => self.table(table, size, depth + 1),
            Node::Circuit(circuit) => self.circuit(circuit, size, depth + 1),
            Node::Fraction(num, den) => {
                let thickness = self.pen.thickness(size).ceil() as i32;
                let a = self.math_sequence_at(num, small, depth + 1)?;
                let b = self.math_sequence_at(den, small, depth + 1)?;
                let x = self.glyph('x', size)?;
                let axis = (x.top + x.bottom()) / 2;
                let padding = (size * 0.12).round().max(3.) as i32;
                // In a stack of fractions, the longer rule identifies the
                // outer division regardless of which operand contains a fraction.
                let rule_padding = if self.math_writing_style == crate::MathWritingStyle::Loose
                    && [num, den]
                        .iter()
                        .any(|part| matches!(part.as_slice(), [Node::Fraction(..)]))
                {
                    (size * 0.23).round().max(3.) as i32
                } else {
                    padding
                };
                let width = a.mask.width().max(b.mask.width()) as i32 + rule_padding * 2;
                let ax = (width - a.mask.width() as i32) / 2 - a.left;
                let bx = (width - b.mask.width() as i32) / 2 - b.left;
                let ay = axis - (thickness + 1) / 2 - gap - a.bottom();
                let by = axis + (thickness + 1) / 2 + gap + 1 - b.top;
                let advance = (width + padding) as f32;
                let bar = self.fraction_bar(size, axis, width, advance)?;
                Self::compose(advance, vec![(a, ax, ay), (b, bx, by), (bar, 0, 0)], vec![])
            }
            Node::Radical(body, index) => {
                let root_pen = self.root_pen(body, size);
                let separate_roofs = index.is_empty()
                    && matches!(body.as_slice(), [Node::Radical(..)])
                    && self.layout_version >= crate::fine_edit::LayoutVersion::Fine9;
                // A handwritten roof can drift toward any part of its body,
                // including an accent's long overline or the top of a matrix.
                let swept_roof = self.math_writing_style == crate::MathWritingStyle::Loose
                    && self.layout_version >= crate::fine_edit::LayoutVersion::Fine16;
                let body = self.math_sequence_at(body, size, depth + 1)?;
                let gap = (size * 0.09).round().max(2.) as i32;
                let top = body.top - gap;
                let bottom = body.bottom().max(top + (size * 0.58).round() as i32);
                let height = bottom - top;
                let stem = self.radical_stem(size, height, body.mask.width());
                let (offset, index_glyph) =
                    self.radical_index(index, size, top, height, depth + 1)?;
                let body_x = offset + stem + (size * 0.04).round().max(1.) as i32 - body.left;
                let right = body_x + body.right() + gap;
                let variant = (self.math_writing_style == crate::MathWritingStyle::Loose)
                    .then(|| self.symbol_gesture('√'));
                let mut stroke =
                    self.radical_stroke(root_pen, offset, stem, top..bottom, right, variant)?;
                if separate_roofs || swept_roof {
                    let lift = stroke.roof_lift(&body, body_x);
                    if lift > 0 {
                        stroke = self.radical_stroke(
                            root_pen,
                            offset,
                            stem,
                            top - lift..bottom,
                            right,
                            variant,
                        )?;
                    }
                }
                let mut children: Vec<_> = self
                    .clear_radical_index(&stroke, index_glyph)
                    .into_iter()
                    .collect();
                children.push((body, body_x, 0));
                children.push((stroke, 0, 0));
                Self::compose((right + gap) as f32, children, vec![])
            }
            Node::Scripts { upper, lower } => {
                let base = self.glyph('x', size)?;
                self.scripts(upper, lower, size, &base, depth)
            }
            Node::Accent(nodes, mark) => {
                let body = self.math_sequence_at(nodes, size, depth + 1)?;
                let mut left = body.left;
                let mut right = body.right() - 1;
                let gap = (size * 0.10).round().max(2.) as i32;
                let mut y = if *mark == '\u{0332}' {
                    body.bottom() + gap
                } else {
                    body.top - gap
                };
                let center = (left + right) / 2;
                let mut paths = Vec::new();
                if "\u{0302}\u{0303}\u{20d7}\u{0306}\u{0301}\u{0300}\u{030c}".contains(*mark) {
                    let extra = ((size * 0.34).round() as i32 - (right - left)).max(0);
                    left -= extra / 2;
                    right += extra - extra / 2;
                }
                match mark {
                    '\u{0302}' => paths.push((
                        vec![
                            (left, y),
                            (center, y - (size * 0.12).round().max(3.) as i32),
                            (right, y),
                        ],
                        thickness,
                    )),
                    '\u{20d7}' => {
                        let arrow = (size * 0.12).round().max(3.) as i32;
                        y -= arrow;
                        paths.push((vec![(left, y), (right, y)], thickness));
                        paths.push((
                            vec![
                                (right - arrow, y - arrow),
                                (right, y),
                                (right - arrow, y + arrow),
                            ],
                            thickness,
                        ));
                    }
                    '\u{0307}' | '\u{0308}' => {
                        let separation = if *mark == '\u{0308}' {
                            (size * 0.10).round().max(2.) as i32
                        } else {
                            0
                        };
                        for x in [center - separation, center + separation] {
                            paths.push((vec![(x, y), (x, y)], (thickness + 1).max(2)));
                        }
                    }
                    '\u{0303}' => paths.push((
                        vec![
                            (left, y),
                            (left + (right - left) / 3, y - 2),
                            (left + (right - left) * 2 / 3, y + 1),
                            (right, y - 1),
                        ],
                        thickness,
                    )),
                    '\u{030c}' => {
                        paths.push((vec![(left, y - 3), (center, y), (right, y - 3)], thickness))
                    }
                    '\u{0306}' => paths.push((
                        vec![
                            (left, y - 3),
                            (left + (right - left) / 3, y),
                            (left + (right - left) * 2 / 3, y),
                            (right, y - 3),
                        ],
                        thickness,
                    )),
                    '\u{0301}' => {
                        paths.push((vec![(center - 2, y), (center + 3, y - 5)], thickness))
                    }
                    '\u{0300}' => {
                        paths.push((vec![(center - 2, y - 5), (center + 3, y)], thickness))
                    }
                    _ => paths.push((vec![(left, y), (right, y)], thickness)),
                }
                Self::compose_paths(
                    body.advance,
                    vec![(body, 0, 0)],
                    paths,
                    self.pen.legacy_mask,
                )
            }
            _ => Ok(Glyph::empty(0.)),
        }
    }
}

mod circuit;
mod sequence;
mod structured;
mod table;
#[cfg(test)]
mod tests;
