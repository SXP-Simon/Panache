//! 2026-10-15：测量与绘制共享基线坐标和真实墨迹边界；复合数学结构不依赖私用区字符。
use super::{FontBook, paste_mask};
use crate::{Error, Parameters, Result, text::Node};
use image::{GrayImage, Luma};
use std::collections::HashMap;
mod circled;
pub(crate) mod delimiters;
pub(crate) use delimiters::contains_tall_delimiter_span;
pub(super) mod flow;
mod fraction;
mod gesture;
mod han;
mod lettering;
use gesture::PenGesture;
mod native;
pub(crate) use native::{Dot, NativeInk};
mod pen;
pub(crate) use pen::greek::same_shape as greek_homoglyph;
mod pressure;
mod radical;
mod source;
mod stroke;
pub(super) fn is_circled(c: char) -> bool {
    circled::number(c).is_some()
}

#[derive(Clone)]
pub(super) struct Glyph {
    pub(crate) native: Option<Box<NativeInk>>,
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
            native: None,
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
    pub(super) fn keep_single_line_bearings(mut self, size: f32) -> Self {
        if !self.ink {
            self.left = 0;
            if !self.advance.is_finite() || self.advance <= 0. {
                self.advance = (size * 0.25).round().max(1.);
            }
            return self;
        }
        if self.left < 0 {
            let shift = (-self.left) as f32;
            self.left = 0;
            self.advance += shift;
        }
        let min_gap = (size * 0.05).round().max(1.);
        if !self.advance.is_finite() {
            self.advance = self.right() as f32 + min_gap;
        } else {
            self.advance = self.advance.max(self.right() as f32 + min_gap);
        }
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
            // Legacy pixel binning is not an affine transform.
            self.native = None;
            let mut resized = GrayImage::new(width, height);
            for (x, y, p) in self.mask.enumerate_pixels() {
                let xx = x * width / self.mask.width();
                let yy = y * height / self.mask.height();
                resized[(xx, yy)][0] = resized[(xx, yy)][0].max(p[0]);
            }
            self.mask = resized;
        } else {
            if let Some(layer) = &mut self.native {
                layer.resize(self.mask.dimensions(), width, height);
            }
            self.mask = stroke::resize_coverage(&self.mask, width, height);
        }
    }
}
pub(super) struct Glyphs<'a> {
    pub book: &'a FontBook,
    latin_font: Option<&'static fontdue::Font>,
    latin_digits: bool,
    latin_scale: f32,
    latin_flow_enabled: bool,
    latin_flow_strength: u8,
    node_letters: flow::Sequence,
    node_position: usize,
    han_thickness: f64,
    latin_thickness: f64,
    digit_thickness: f64,
    // Lowest script offset (tenths of a pixel) requested by the current
    // layout unit, including cached characters and labels in diagrams.
    pub(super) thinnest_script: i8,
    root_widths: [std::cell::OnceCell<f32>; 2],
    cache: HashMap<(char, u32, Option<PenGesture>, i8), Glyph>,
    unit_index: u64,
    symbol_index: u64,
    box_index: u64,
    delimiter_index: u64,
    cache_bytes: usize,
    pen: pen::MathPen,
    math_writing_style: crate::MathWritingStyle,
    hand_drawn_tables: bool,
    layout_version: crate::fine_edit::LayoutVersion,
    drawing_stream: u64,
    pub(super) written_boxes: bool,
    pub(super) written_math: bool,
    pub(super) written_harpoons: bool,
    pub(super) written_kappas: bool,
    pub(super) written_calculus: bool,
    pub(super) outward_circuit_labels: bool,
    pub(super) written_integrals: bool,
    pub(super) staggered_scripts: bool,
    pub(super) written_fine30: bool,
    pub(super) sketched_lines: bool,
    pub(super) prime_scripts: bool,
    pub(super) baseline_superscripts: bool,
    pub(super) matrix_row_baselines: bool,
    pub(super) tall_delimiters: bool,
    /// Width and height of the text area. Diagrams tighten their gaps, then write
    /// smaller, to fit it.
    pub(super) page_room: (f32, f32),
    pub(super) slash_scripts: crate::text::SlashScripts,
    pub(super) root_syntax: crate::text::RootSyntax,
    pub(super) eval_syntax: crate::text::EvalSyntax,
    pub(super) binom_syntax: crate::text::BinomSyntax,
    pub(super) cancel_syntax: crate::text::CancelSyntax,
    pub(super) allow_ligatures: bool,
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
            latin_flow_enabled: false,
            latin_flow_strength: 0,
            node_letters: Default::default(),
            node_position: 0,
            han_thickness: 0.,
            latin_thickness: 0.,
            digit_thickness: 0.,
            thinnest_script: 0,
            root_widths: Default::default(),
            cache: HashMap::new(),
            unit_index: 0,
            symbol_index: 0,
            box_index: 0,
            delimiter_index: 0,
            cache_bytes: 0,
            pen: pen::MathPen::sample_book(book),
            math_writing_style: crate::MathWritingStyle::Neat,
            hand_drawn_tables: false,
            layout_version: crate::fine_edit::LayoutVersion::CURRENT,
            drawing_stream: 0,
            written_boxes: false,
            written_math: false,
            written_harpoons: true,
            written_kappas: true,
            written_calculus: true,
            outward_circuit_labels: true,
            written_integrals: true,
            staggered_scripts: true,
            written_fine30: true,
            sketched_lines: true,
            prime_scripts: true,
            baseline_superscripts: true,
            matrix_row_baselines: true,
            tall_delimiters: true,
            page_room: (f32::INFINITY, f32::INFINITY),
            slash_scripts: crate::text::SlashScripts::Symmetric,
            root_syntax: crate::text::RootSyntax::General,
            eval_syntax: crate::text::EvalSyntax::General,
            binom_syntax: crate::text::BinomSyntax::General,
            cancel_syntax: crate::text::CancelSyntax::General,
            allow_ligatures: book.is_single_line(),
        }
    }
    pub(super) fn record_native(&mut self, enabled: bool) {
        if self.pen.record_paths != enabled {
            self.cache.clear();
            self.cache_bytes = 0;
            self.pen.record_paths = enabled;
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
        self.written_fine30 = version >= crate::fine_edit::LayoutVersion::Fine30;
        self.sketched_lines = version >= crate::fine_edit::LayoutVersion::Fine31;
    }
    pub fn with_parameters(book: &'a FontBook, p: &Parameters) -> Result<Self> {
        let mut glyphs = Self::new(book);
        glyphs.math_writing_style = p.math_writing_style;
        glyphs.hand_drawn_tables = p.hand_drawn_tables;
        glyphs.pen.dynamics = p.math_pen_dynamics;
        glyphs.latin_font = p
            .latin_font
            .map(crate::fonts::LatinFont::load)
            .transpose()?;
        glyphs.latin_digits = p.latin_digits;
        glyphs.han_thickness = p.han_thickness;
        glyphs.latin_thickness = p.latin_thickness;
        glyphs.digit_thickness = p.digit_thickness;
        glyphs.latin_scale = f32::from(p.latin_font_scale) / 100.;
        glyphs.latin_flow_enabled = flow::enabled(p);
        glyphs.latin_flow_strength = p.latin_flow;
        glyphs.pen.naturalness =
            ((p.perturb_theta_sigma / 0.05 + (p.perturb_x_sigma + p.perturb_y_sigma) / 6.) / 2.)
                .clamp(0., 1.);
        glyphs.pen.seed = p.seed;
        glyphs.allow_ligatures = book.is_single_line()
            && !p.fine_edit
            && !p.monospaced
            && !p.grid_layout
            && p.paper_pattern != Some(crate::PaperPattern::Grid);
        Ok(glyphs)
    }
    pub fn glyph(&mut self, c: char, size: f32) -> Result<Glyph> {
        if c == '\u{3000}' {
            return Ok(Glyph::empty(size));
        }
        let (size, uses_latin) = self.glyph_size(c, size);
        let offset = self.stroke_offset(c);
        self.glyph_at_size(c, size, uses_latin, offset)
    }
    fn glyph_size(&self, c: char, size: f32) -> (f32, bool) {
        let uses_latin = c.is_ascii_alphabetic() || (self.latin_digits && c.is_ascii_digit());
        let size = if uses_latin {
            size * self.latin_scale
        } else {
            size
        };
        (size.clamp(1., 2048.).round(), uses_latin)
    }
    // Classify the original character, not the font that supplied its outline.
    fn stroke_offset(&mut self, c: char) -> i8 {
        let offset = if c.is_ascii_alphabetic() {
            self.latin_thickness
        } else if c.is_ascii_digit() {
            self.digit_thickness
        } else if self.han_thickness != 0. && han::is_han_letter(c) {
            self.han_thickness
        } else {
            return 0;
        };
        self.record_stroke_offset(offset)
    }
    fn record_stroke_offset(&mut self, offset: f64) -> i8 {
        let offset = (offset * 10.).round() as i8;
        self.thinnest_script = self.thinnest_script.min(offset);
        offset
    }
    fn glyph_at_size(&mut self, c: char, size: f32, uses_latin: bool, offset: i8) -> Result<Glyph> {
        let gesture = self.character_gesture(c);
        let key = (c, size as u32, gesture, offset);
        if let Some(g) = self.cache.get(&key) {
            return Ok(g.clone());
        }
        let mut glyph = self.draw_character(c, size, uses_latin, gesture, offset)?;
        if offset != 0 && !self.book.uses_single_line(c) {
            glyph = Self::adjust_strokes(glyph, offset)?;
        }
        let bytes = glyph.mask.len() + glyph.native.as_ref().map_or(0, |n| n.memory());
        if self.cache.len() >= 1024 || self.cache_bytes + bytes > 8 * 1024 * 1024 {
            self.cache.clear();
            self.cache_bytes = 0;
        }
        self.cache_bytes += bytes;
        self.cache.insert(key, glyph.clone());
        Ok(glyph)
    }
    pub(super) fn adjust_strokes(mut glyph: Glyph, offset: i8) -> Result<Glyph> {
        if offset == 0 || !glyph.ink {
            return Ok(glyph);
        }
        let offset = f64::from(offset) / 10.;
        // Rasterized glyphs are tightly cropped. Include transparent neighbors
        // for erosion as well as dilation, keeping the baseline and advance.
        let pad = offset.abs().ceil() as u32;
        let (w, h) = glyph.mask.dimensions();
        Self::check_size(w + 2 * pad, h + 2 * pad)?;
        let mut mask = GrayImage::new(w + 2 * pad, h + 2 * pad);
        image::imageops::replace(&mut mask, &glyph.mask, pad.into(), pad.into());
        // Erosion can remove a whole stroke. Use the final shaped raster.
        glyph.native = None;
        glyph.left -= pad as i32;
        glyph.top -= pad as i32;
        glyph.mask = crate::ink_effects::shape(mask, offset, 0., &crate::Cancellation::default())?;
        Ok(Self::trim(glyph))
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
        if let Some(layer) = &mut g.native {
            layer.crop(bounds.0, bounds.1, g.mask.width(), g.mask.height());
        }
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
        Self::compose_ink(advance, children, paths, legacy, false)
    }

    pub(super) fn compose_recorded_paths(
        advance: f32,
        children: Vec<PositionedGlyph>,
        paths: Vec<Path>,
        legacy: bool,
        record_paths: bool,
    ) -> Result<Glyph> {
        Self::compose_ink(advance, children, paths, legacy, record_paths)
    }

    pub(super) fn record_native_paths(&self) -> bool {
        self.pen.record_paths
    }

    fn compose_ink(
        advance: f32,
        children: Vec<PositionedGlyph>,
        paths: Vec<Path>,
        legacy: bool,
        record_paths: bool,
    ) -> Result<Glyph> {
        let mut bounds: Option<(i32, i32, i32, i32)> = None;
        let mut include = |b: (i32, i32, i32, i32)| {
            bounds = Some(match bounds {
                None => b,
                Some(a) => (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)),
            });
        };
        let mut record = record_paths && !paths.is_empty();
        for (g, x, y) in &children {
            record |= g.native.is_some();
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
        let mut native = native::Recorder::new(!legacy && record);
        for (g, x, y) in children {
            let (dx, dy) = (g.left + x - left, g.top + y - top);
            paste_mask(&mut mask, &g.mask, dx, dy);
            native.child(mask.dimensions(), g, dx, dy);
        }
        for (points, thickness) in paths {
            native.line(
                points
                    .iter()
                    .map(|&(x, y)| ((x - left) as f32, (y - top) as f32)),
            );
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
            native: native.finish_with_mask(&mask),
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
        self.box_index = 0;
        self.delimiter_index = 0;
        self.node_letters = Default::default();
        self.node_position = 0;
    }

    pub(super) fn flow_state(&self) -> (flow::Sequence, usize) {
        (self.node_letters.clone(), self.node_position)
    }

    pub(super) fn restore_flow_state(&mut self, (letters, position): (flow::Sequence, usize)) {
        self.node_letters = letters;
        self.node_position = position;
    }

    pub fn unit(&mut self, nodes: &[Node], size: f32, index: usize) -> Result<Glyph> {
        // Right alignment and hanging indents measure the unadjusted unit.
        let (glyph, _) = self.layout_unit(nodes, size, index)?;
        Ok(glyph)
    }

    // Keep the original geometry for line fitting, optical spacing and the
    // page's stroke segmentation. Nested math retains its own glyph composition.
    pub(super) fn layout_unit(
        &mut self,
        nodes: &[Node],
        size: f32,
        index: usize,
    ) -> Result<(Glyph, i8)> {
        self.begin_unit(index);
        let [node] = nodes else {
            return Ok((self.sequence(nodes, size)?, 0));
        };
        let mut offset = 0;
        let mut glyph = if let Node::Char(c) = node
            && self.han_thickness != 0.
            && han::is_han_letter(*c)
            && !self.book.uses_single_line(*c)
        {
            // Shape the mask after line fitting, but account for faint strokes
            // on the page that receives this unit, including cached glyphs.
            offset = self.record_stroke_offset(self.han_thickness);
            let (pixels, latin) = self.glyph_size(*c, size);
            self.glyph_at_size(*c, pixels, latin, 0)?
        } else {
            self.node(node, size)?
        };
        if let Node::Char(c) = node
            && !super::units::keeps_grid_cell(nodes)
        {
            glyph = if self.book.uses_single_line(*c) {
                glyph.keep_single_line_bearings(size)
            } else {
                glyph.compact(size)
            };
        }
        Ok((glyph, offset))
    }
    pub fn node(&mut self, n: &Node, size: f32) -> Result<Glyph> {
        self.node_at(n, size, 0)
    }
    fn node_at(&mut self, n: &Node, size: f32, depth: usize) -> Result<Glyph> {
        if depth > 64 {
            return Err(Error::new("invalid_layout", "数学结构嵌套过深"));
        }
        let thickness = (size * 0.035).round().max(1.) as i32;
        if let Node::Char(c) = n {
            return self.write_node_char(*c, size);
        }
        self.node_letters.lift();
        let glyph = match n {
            Node::Char(_) => unreachable!(),
            Node::Arrow(arrow) => self.annotated_arrow(arrow, size, depth),
            Node::Boxed { body, style } => self.boxed(body, *style, size, depth),
            Node::Stack { base, above, below } => self.stack(base, above, below, size, depth),
            Node::Prescript { base, above, below } => {
                self.prescript(base, above, below, size, depth)
            }
            Node::EvalBar {
                body,
                lower,
                upper,
                double,
            } => self.eval_bar(body, lower, upper, *double, size, depth),
            Node::HorizontalBrace { over, body, label } => {
                self.horizontal_brace(*over, body, label, size, depth)
            }
            Node::Cancel { body, style } => self.cancel(body, *style, size, depth),
            Node::Table(table) => self.table(table, size, depth + 1),
            Node::Circuit(circuit) => self.circuit(circuit, size, depth + 1),
            Node::Diagram(diagram) => self.diagram(diagram, size, depth + 1),
            Node::Fraction(num, den) => self.fraction(num, den, size, depth),
            Node::Radical(body, index) => self.radical(body, index, size, depth),
            Node::Binomial(upper, lower) => self.binomial(upper, lower, size, depth),
            Node::StyledBinomial {
                upper,
                lower,
                left,
                right,
            } => self.styled_binomial(upper, lower, *left, *right, size, depth),
            Node::InferenceRule(rule) => self.inference_rule(rule, size, depth),
            Node::VerticalArrow(va) => Ok(self.vertical_arrow_with_shaft(va, size, depth)?.0),
            Node::Scripts { upper, lower } => {
                let base = self.glyph('x', size)?;
                self.scripts(upper, lower, size, &base, depth)
            }
            Node::Accent(nodes, mark) => {
                let body = self.math_sequence_at(nodes, size, depth + 1)?;
                let gap = (size * 0.10).round().max(2.) as i32;
                let (mut left, mut right, mut y) = if body.ink {
                    let y = if *mark == '\u{0332}' {
                        body.bottom() + gap
                    } else {
                        body.top - gap
                    };
                    (body.left, body.right() - 1, y)
                } else {
                    let sample = self.glyph('x', size)?;
                    let span = (body.advance.round() as i32)
                        .max((size * 0.5).round() as i32)
                        .max(2);
                    let y = if *mark == '\u{0332}' {
                        sample.bottom() + gap
                    } else {
                        sample.top - gap
                    };
                    (0, span - 1, y)
                };
                if self.written_fine30 {
                    let stroke = self.pen.thickness(size);
                    let loose = self.math_writing_style == crate::MathWritingStyle::Loose;
                    let gesture = loose.then(|| self.symbol_gesture(*mark));
                    let seed = self.pen.seed
                        ^ u64::from(*mark)
                        ^ u64::from(gesture.map_or(0, |g| g.hand)).wrapping_mul(0x9e37);
                    let mut lf = left as f32;
                    let mut rf = right as f32;
                    if "\u{0302}\u{0303}\u{20d7}\u{20d6}\u{20e1}\u{0306}\u{0301}\u{0300}\u{030c}"
                        .contains(*mark)
                    {
                        let extra = (size * 0.34 - (rf - lf)).max(0.);
                        lf -= extra * 0.5;
                        rf += extra * 0.5;
                    }
                    let cf = (lf + rf) * 0.5;
                    let mut yf = y as f32;
                    let span = (rf - lf).max(4.);
                    let bowed = |p0: (f32, f32), p1: (f32, f32), bend: f32| -> Vec<(f32, f32)> {
                        let (dx, dy) = (p1.0 - p0.0, p1.1 - p0.1);
                        let len = dx.hypot(dy).max(1.);
                        pen::quad_curve(
                            p0,
                            (
                                (p0.0 + p1.0) * 0.5 - dy / len * bend,
                                (p0.1 + p1.1) * 0.5 + dx / len * bend,
                            ),
                            p1,
                            8,
                        )
                    };
                    let dot_shift = if body.ink && *mark != '\u{0332}' {
                        (self.pen.slant() * (body.bottom() - body.top) as f32 * 0.16)
                            .clamp(0., size * 0.12)
                    } else {
                        0.
                    };
                    let mut paths: Vec<Vec<(f32, f32)>> = Vec::new();
                    match mark {
                        '\u{0302}' => {
                            let h = (size * 0.12).max(3.0);
                            let mut hat = bowed((lf, yf), (cf, yf - h), -h * 0.14);
                            hat.extend(
                                bowed((cf, yf - h), (rf, yf + h * 0.06), h * 0.12)
                                    .into_iter()
                                    .skip(1),
                            );
                            paths.push(hat);
                        }
                        '\u{20d7}' => {
                            let arrow = (size * 0.12).max(3.0);
                            yf -= arrow;
                            paths.push(bowed((lf, yf + arrow * 0.06), (rf, yf), -arrow * 0.10));
                            let mut head =
                                bowed((rf - arrow, yf - arrow * 0.85), (rf, yf), arrow * 0.10);
                            head.extend(
                                bowed(
                                    (rf, yf),
                                    (rf - arrow * 0.94, yf + arrow * 0.82),
                                    -arrow * 0.08,
                                )
                                .into_iter()
                                .skip(1),
                            );
                            paths.push(head);
                        }
                        '\u{20d6}' => {
                            let arrow = (size * 0.12).max(3.0);
                            yf -= arrow;
                            paths.push(bowed((lf, yf), (rf, yf + arrow * 0.06), -arrow * 0.10));
                            let mut head =
                                bowed((lf + arrow, yf - arrow * 0.85), (lf, yf), -arrow * 0.10);
                            head.extend(
                                bowed(
                                    (lf, yf),
                                    (lf + arrow * 0.94, yf + arrow * 0.82),
                                    arrow * 0.08,
                                )
                                .into_iter()
                                .skip(1),
                            );
                            paths.push(head);
                        }
                        '\u{20e1}' => {
                            let arrow = (size * 0.12).max(3.0);
                            let extra = (arrow * 3.0 - (rf - lf)).max(0.);
                            lf -= extra * 0.5;
                            rf += extra * 0.5;
                            yf -= arrow;
                            paths.push(bowed(
                                (lf, yf + arrow * 0.04),
                                (rf, yf - arrow * 0.03),
                                -arrow * 0.09,
                            ));
                            let mut lh =
                                bowed((lf + arrow, yf - arrow * 0.82), (lf, yf), -arrow * 0.08);
                            lh.extend(
                                bowed(
                                    (lf, yf),
                                    (lf + arrow * 0.94, yf + arrow * 0.82),
                                    arrow * 0.08,
                                )
                                .into_iter()
                                .skip(1),
                            );
                            paths.push(lh);
                            let mut rh =
                                bowed((rf - arrow, yf - arrow * 0.82), (rf, yf), arrow * 0.08);
                            rh.extend(
                                bowed(
                                    (rf, yf),
                                    (rf - arrow * 0.94, yf + arrow * 0.82),
                                    -arrow * 0.08,
                                )
                                .into_iter()
                                .skip(1),
                            );
                            paths.push(rh);
                        }
                        '\u{0307}' | '\u{0308}' => {
                            let sep = if *mark == '\u{0308}' {
                                (size * 0.10).max(stroke * 1.45 + 1.8)
                            } else {
                                0.
                            };
                            let d = (stroke * 0.42).max(0.45);
                            let xs: &[f32] = if *mark == '\u{0308}' {
                                &[cf + dot_shift - sep, cf + dot_shift + sep]
                            } else {
                                &[cf + dot_shift]
                            };
                            for &x in xs {
                                paths.push(vec![(x - d, yf + d * 0.3), (x + d, yf - d * 0.3)]);
                            }
                        }
                        '\u{20db}' | '\u{20dc}' => {
                            let count = if *mark == '\u{20dc}' { 4 } else { 3 };
                            let step = (size * 0.16).max(stroke + 4.0);
                            let start = cf + dot_shift - ((count - 1) as f32 * step) * 0.5;
                            let d = (stroke * 0.42).max(0.45);
                            for k in 0..count {
                                let x = start + k as f32 * step;
                                let dy = if k % 2 == 0 { 0. } else { -stroke * 0.18 };
                                paths.push(vec![
                                    (x - d, yf + dy + d * 0.3),
                                    (x + d, yf + dy - d * 0.3),
                                ]);
                            }
                        }
                        '\u{030a}' => {
                            let r = (size * 0.095).max(stroke + 2.1);
                            let cy = yf - r;
                            paths.push(pen::freehand_loop(
                                cf + dot_shift * 0.4,
                                cy,
                                r,
                                r * 0.94,
                                -0.05,
                                0.14,
                                seed,
                                20,
                            ));
                        }
                        '\u{0303}' => {
                            let amp = (size * 0.058).clamp(1.6, 3.8);
                            paths.push(
                                (0..=16)
                                    .map(|i| {
                                        let t = i as f32 / 16.;
                                        let x = lf + span * t;
                                        let wave = (t * std::f32::consts::TAU).sin() * amp;
                                        (x, yf - wave - t * amp * 0.18)
                                    })
                                    .collect(),
                            );
                        }
                        '\u{030c}' => {
                            let h = (size * 0.10).max(2.6);
                            let mut caron = bowed((lf, yf - h), (cf, yf), h * 0.14);
                            caron.extend(
                                bowed((cf, yf), (rf, yf - h * 0.96), -h * 0.12)
                                    .into_iter()
                                    .skip(1),
                            );
                            paths.push(caron);
                        }
                        '\u{0306}' => {
                            let h = (size * 0.10).max(2.6);
                            paths.push(pen::quad_curve(
                                (lf, yf - h),
                                (cf, yf + h * 0.8),
                                (rf, yf - h * 0.95),
                                14,
                            ));
                        }
                        '\u{0301}' => {
                            let h = (size * 0.13).max(4.0);
                            paths.push(bowed(
                                (cf - h * 0.4, yf),
                                (cf + h * 0.6, yf - h),
                                -h * 0.12,
                            ));
                        }
                        '\u{0300}' => {
                            let h = (size * 0.13).max(4.0);
                            paths.push(bowed((cf - h * 0.4, yf - h), (cf + h * 0.6, yf), h * 0.12));
                        }
                        _ => {
                            // Overline / underline: keep gentle organic bow without losing leading/trailing space width.
                            let bend = (size * 0.015).clamp(0.3, 1.4);
                            let y_end = if *mark == '\u{0332}' {
                                yf + (span * 0.008).min(1.0)
                            } else {
                                yf - (span * 0.008).min(1.0)
                            };
                            paths.push(bowed((lf, yf), (rf, y_end), -bend));
                        }
                    }
                    let accent_glyph =
                        self.pen
                            .draw_contact(stroke, body.advance, &paths, gesture)?;
                    let shift = if matches!(
                        *mark,
                        '\u{030a}' | '\u{20db}' | '\u{20dc}' | '\u{20d6}' | '\u{20e1}'
                    ) {
                        (-accent_glyph.left).max(0)
                    } else {
                        0
                    };
                    self.node_letters.lift();
                    return Self::compose(
                        body.advance + shift as f32,
                        vec![(body, shift, 0), (accent_glyph, shift, 0)],
                        vec![],
                    );
                }
                let center = (left + right) / 2;
                let mut paths = Vec::new();
                if "\u{0302}\u{0303}\u{20d7}\u{20d6}\u{20e1}\u{0306}\u{0301}\u{0300}\u{030c}"
                    .contains(*mark)
                {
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
                    '\u{20d6}' => {
                        let arrow = (size * 0.12).round().max(3.) as i32;
                        y -= arrow;
                        paths.push((vec![(left, y), (right, y)], thickness));
                        paths.push((
                            vec![
                                (left + arrow, y - arrow),
                                (left, y),
                                (left + arrow, y + arrow),
                            ],
                            thickness,
                        ));
                    }
                    '\u{20e1}' => {
                        let arrow = (size * 0.12).round().max(3.) as i32;
                        let extra = (arrow * 3 - (right - left)).max(0);
                        left -= extra / 2;
                        right += extra - extra / 2;
                        y -= arrow;
                        paths.push((vec![(left, y), (right, y)], thickness));
                        paths.push((
                            vec![
                                (left + arrow, y - arrow),
                                (left, y),
                                (left + arrow, y + arrow),
                            ],
                            thickness,
                        ));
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
                    '\u{20db}' | '\u{20dc}' => {
                        let count = if *mark == '\u{20dc}' { 4 } else { 3 };
                        let dot_size = (thickness + 1).max(2);
                        let step = (size * 0.16).round().max((dot_size + 3) as f32) as i32;
                        let start = center - ((count - 1) * step) / 2;
                        for k in 0..count {
                            let x = start + k * step;
                            paths.push((vec![(x, y), (x, y)], dot_size));
                        }
                    }
                    '\u{030a}' => {
                        let r = (size * 0.095).round().max((thickness + 2) as f32) as i32;
                        let diag = ((r as f32) * std::f32::consts::FRAC_1_SQRT_2)
                            .round()
                            .max(1.) as i32;
                        let cy = y - r;
                        paths.push((
                            vec![
                                (center, cy - r),
                                (center + diag, cy - diag),
                                (center + r, cy),
                                (center + diag, cy + diag),
                                (center, cy + r),
                                (center - diag, cy + diag),
                                (center - r, cy),
                                (center - diag, cy - diag),
                                (center, cy - r),
                            ],
                            thickness,
                        ));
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
                let shift = if matches!(
                    *mark,
                    '\u{030a}' | '\u{20db}' | '\u{20dc}' | '\u{20d6}' | '\u{20e1}'
                ) {
                    let min_x = paths
                        .iter()
                        .flat_map(|(pts, w)| {
                            let pad = w / 2;
                            pts.iter().map(move |&(x, _)| x - pad)
                        })
                        .min()
                        .unwrap_or(0);
                    (-min_x).max(0)
                } else {
                    0
                };
                if shift > 0 {
                    for (pts, _) in &mut paths {
                        for pt in pts {
                            pt.0 += shift;
                        }
                    }
                }
                Self::compose_ink(
                    body.advance + shift as f32,
                    vec![(body, shift, 0)],
                    paths,
                    self.pen.legacy_mask,
                    self.pen.record_paths,
                )
            }
            _ => Ok(Glyph::empty(0.)),
        };
        self.node_letters.lift();
        glyph
    }
}

mod circuit;
mod diagram;
mod sequence;
mod structured;
mod table;
#[cfg(test)]
mod tests;
