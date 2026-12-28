use crate::{
    Error, LayoutStyle, Limits, Parameters, Result, fine_edit, imaging, ink_effects,
    text::{self, Node},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use image::{GrayImage, RgbaImage};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

#[derive(Clone, Default, Debug)]
pub struct Cancellation(Arc<AtomicBool>);
impl Cancellation {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }
    pub fn check(&self) -> Result<()> {
        if self.0.load(Ordering::Acquire) {
            Err(Error::new("cancelled", "任务已取消"))
        } else {
            Ok(())
        }
    }
}
pub use crate::fonts::FontBook;
pub struct RenderRequest {
    pub text: String,
    pub params: Parameters,
    pub background: Option<Vec<u8>>,
    pub extra_backgrounds: Vec<Vec<u8>>,
    pub fonts: FontBook,
    pub limits: Limits,
}
mod composition;
mod fine;
pub(crate) mod glyph;
mod homework;
mod illustration;
mod ink;
pub(crate) use ink::coverage::{clipped_rows, sample_coverage};
mod line;
mod optical;
mod paragraph;
pub(crate) mod plotter;
use plotter::Lines;
mod rhythm;
pub(crate) mod units;
use glyph::{Glyph, Glyphs};
use ink::{blank_paper, normal, paint_math_unit, paste_mask};
use units::{fixed_cell, keeps_grid_cell, layout_units_with_features};
// 2026-10-15：先缓存整行，知道最高根式/最低分母后再统一落笔，避免后出现的公式撞进上一行。
struct LineUnit {
    thinnest_script: i8,
    han_offset: i8,
    letter: Option<char>,
    motion: Option<glyph::flow::Gesture>,
    is_grid_table: bool,
    is_text: bool,
    is_native_diagram: bool,
    glyph: Glyph,
    rigid: bool,
    align_to_rulings: bool,
    x: i32,
    dy: i32,
    break_after: homework::BreakPriority,
    id: u32,
    node_count: u32,
    source: Option<[u32; 2]>,
    fine_parts: Option<fine::Parts>,
}
pub(crate) enum PageInk {
    Flat(GrayImage),
    Fine(Vec<fine_edit::Tile>),
}
struct Pages<'a, F>
where
    F: FnMut(usize, RgbaImage, Option<PageInk>, Lines) -> Result<()>,
{
    // Transparent pages keep this empty and start each page with a zeroed canvas.
    // Opaque pages cycle across `backgrounds[count % backgrounds.len()]`.
    backgrounds: Vec<RgbaImage>,
    canvas: RgbaImage,
    ink_layer: Option<RgbaImage>,
    mask: GrayImage,
    cores: ink::StrokeCores,
    motion: glyph::flow::MotionMap,
    tiles: Vec<fine_edit::Tile>,
    tile_area: usize,
    paths: Lines,
    // Layer placement temporarily paints black. Retain the actual pen opacity.
    original_ink: &'a Parameters,
    join_scripts: bool,
    is_single_line: bool,
    p: &'a Parameters,
    rng: ChaCha8Rng,
    cancel: &'a Cancellation,
    x: f32,
    y: f32,
    previous_bottom: f32,
    fine_layout: fine_edit::LayoutVersion,
    table_edge: Vec<i32>,
    written_lines: usize,
    line: Vec<LineUnit>,
    dirty: bool,
    count: usize,
    max_pages: usize,
    pages: std::ops::Range<usize>,
    emit: F,
    stopped: bool,
}
impl<F: FnMut(usize, RgbaImage, Option<PageInk>, Lines) -> Result<()>> Pages<'_, F> {
    fn push_tile(&mut self, tile: fine_edit::Tile) -> Result<()> {
        if self.count < self.pages.start {
            return Ok(());
        }
        self.tile_area += tile.mask.len() + tile.native.as_ref().map_or(0, |n| n.memory());
        if self.tile_area > fine_edit::PAGE_TILE_BUDGET {
            return Err(Error::new("invalid_layout", "当前页的墨迹超过内存预算"));
        }
        self.tiles.push(tile);
        Ok(())
    }
    fn flush_ink(&mut self) -> Result<()> {
        if self.p.fine_edit {
            return Ok(());
        }
        if !glyph::flow::enabled(self.p) && !self.join_scripts && self.cores.is_empty() {
            return ink::perturb(
                &mut self.mask,
                self.ink_layer.as_mut().unwrap_or(&mut self.canvas),
                self.p,
                &mut self.rng,
                self.cancel,
            );
        }
        let motion = std::mem::take(&mut self.motion);
        let cores = std::mem::take(&mut self.cores);
        ink::perturb_with_layout(
            &mut self.mask,
            self.ink_layer.as_mut().unwrap_or(&mut self.canvas),
            self.p,
            &mut self.rng,
            self.cancel,
            ink::StrokeLayout::new((!cores.is_empty()).then_some(&cores), &|center| {
                motion.lookup(center)
            }),
        )
    }

    fn emit_page(&mut self, end_of_document: bool) -> Result<()> {
        let empty_document = end_of_document && self.count == 0;
        if (!self.dirty && !empty_document) || self.stopped {
            return Ok(());
        }
        self.cancel.check()?;
        if self.count >= self.max_pages {
            return Err(Error::new("page_limit", "页数超出限制"));
        }
        self.flush_ink()?;
        let canvas = std::mem::take(&mut self.canvas);
        let (width, height) = canvas.dimensions();
        // Keep the layout, table clearance, and RNG consumption of earlier
        // pages, but do not assemble ink, emit a page or spend path budget.
        let selected = self.count >= self.pages.start;
        let alpha = if self.p.fine_edit {
            self.tile_area = 0;
            Some(PageInk::Fine(std::mem::take(&mut self.tiles)))
        } else {
            self.ink_layer.as_mut().and_then(|ink| {
                let alpha = selected.then(|| PageInk::Flat(ink_effects::coverage(ink)));
                ink.as_mut().fill(0);
                alpha
            })
        };
        if selected {
            (self.emit)(self.count, canvas, alpha, std::mem::take(&mut self.paths))?;
        }
        self.count += 1;
        self.stopped = end_of_document
            || self.count >= self.pages.end
            || (self.p.preview && !self.p.full_preview && !self.p.pdf_save);
        if !self.stopped {
            self.canvas = if self.backgrounds.is_empty() {
                RgbaImage::new(width, height)
            } else {
                self.backgrounds[self.count % self.backgrounds.len()].clone()
            };
        }
        self.x = self.p.left_margin;
        self.y = self.p.top_margin + self.p.line_spacing;
        self.previous_bottom = self.p.top_margin;
        self.table_edge.clear();
        self.dirty = false;
        Ok(())
    }
    fn finish_line(&mut self) -> Result<()> {
        if self.line.is_empty() {
            return Ok(());
        }
        let mut units = std::mem::take(&mut self.line);
        if self.p.writing_rhythm != 0 {
            rhythm::apply(&mut units, self.p);
        }
        if glyph::flow::enabled(self.p) {
            glyph::flow::place_with_single_line(&mut units, self.p, self.is_single_line);
        }
        if self.p.optical_spacing != 0 {
            optical::apply(&mut units, self.p, self.canvas.width());
        }
        let mut layout = line::LineLayout::fit(
            &mut units,
            self.p,
            self.canvas.height(),
            self.fine_layout.legacy_mask(),
        );
        let mut anchor = layout.baseline(self.y, self.dirty.then_some(self.previous_bottom));
        if !self.table_edge.is_empty()
            && line::intrudes_on_table(
                &units,
                anchor,
                &self.table_edge,
                self.fine_layout.legacy_mask(),
            )
        {
            let bottom = self.table_edge.iter().copied().max().unwrap_or_default();
            anchor = layout.baseline(anchor, Some(bottom as f32));
        }
        self.table_edge.clear();
        if layout.overflows(anchor) && self.dirty {
            self.emit_page(false)?;
            if self.stopped {
                return Ok(());
            }
            anchor = layout.baseline(self.y, None);
        }
        if layout.overflows(anchor) {
            anchor = layout.fit_empty_page(&mut units);
        }
        let line_tile_start = self.tiles.len();
        for mut u in units {
            if self.count < self.pages.start {
                u.glyph.native = None;
            } else {
                self.paths.thinnest_script = self.paths.thinnest_script.min(u.thinnest_script);
            }
            let baseline = anchor.round() as i32 + u.dy;
            if self.p.han_thickness != 0.
                && !u.rigid
                && !self.p.fine_edit
                && ink::needs_stroke_owners(self.p)
            {
                self.cores.record(
                    self.mask.dimensions(),
                    &u.glyph.mask,
                    u.x + u.glyph.left,
                    baseline + u.glyph.top,
                );
            }
            if u.han_offset != 0 {
                u.glyph = Glyphs::adjust_strokes(u.glyph, u.han_offset)?;
            }
            let origin = (u.x + u.glyph.left, baseline + u.glyph.top);
            if self.join_scripts
                && !u.rigid
                && u.letter.is_some_and(|c| {
                    (c.is_ascii_digit() && self.p.digit_thickness < 0.)
                        || (c.is_ascii_alphabetic() && self.p.latin_thickness < 0.)
                })
            {
                u.motion.get_or_insert_default().shared = Some((
                    u.id,
                    (
                        f64::from(origin.0) + (u.glyph.mask.width() as f64 - 1.) * 0.5,
                        f64::from(origin.1) + (u.glyph.mask.height() as f64 - 1.) * 0.5,
                    ),
                ));
            }
            if self.fine_layout != fine_edit::LayoutVersion::Fine2 && u.is_grid_table {
                self.table_edge.resize(self.canvas.width() as usize, 0);
            }
            let mut single_line_text_params;
            let unit_params = if self.is_single_line && u.is_text {
                single_line_text_params = self.p.clone();
                single_line_text_params.perturb_x_sigma = self
                    .p
                    .perturb_x_sigma
                    .min((self.p.font_size * 0.015).max(0.25));
                single_line_text_params.perturb_theta_sigma = self.p.perturb_theta_sigma.min(0.018);
                &single_line_text_params
            } else {
                self.p
            };
            if self.p.fine_edit {
                for tile in fine::capture(
                    u,
                    origin,
                    anchor.round() as i32,
                    unit_params,
                    self.fine_layout.legacy_mask(),
                    self.cancel,
                )? {
                    if tile.is_grid_table {
                        let minimum = if self.fine_layout.legacy_mask() {
                            128
                        } else {
                            1
                        };
                        for (x, y, _) in tile
                            .mask
                            .enumerate_pixels()
                            .filter(|(_, _, p)| p[0] >= minimum)
                        {
                            if let Some(edge) =
                                self.table_edge.get_mut((tile.x + x as i32) as usize)
                            {
                                *edge = (*edge).max(tile.y + y as i32 + 1);
                            }
                        }
                    }
                    self.push_tile(tile)?;
                }
            } else if u.rigid {
                let mut native = u.glyph.native;
                paint_math_unit(
                    self.ink_layer.as_mut().unwrap_or(&mut self.canvas),
                    &u.glyph.mask,
                    ink::RigidPlacement {
                        capture: native
                            .as_deref_mut()
                            .map(|n| plotter::Capture::Page(n, self.original_ink)),
                        origin,
                        align_to_rulings: u.align_to_rulings,
                        protect_lines: u.is_native_diagram,
                        table_edge: if u.is_grid_table {
                            &mut self.table_edge
                        } else {
                            &mut []
                        },
                    },
                    unit_params,
                    &mut self.rng,
                    self.cancel,
                )?;
                if let Some(ink) = native {
                    let fill = self.original_ink.fill;
                    self.paths.append(*ink, [fill[0], fill[1], fill[2]])?;
                }
            } else {
                if let Some(motion) = u.motion {
                    self.motion
                        .record(origin, u.glyph.mask.dimensions(), motion);
                }
                paste_mask(&mut self.mask, &u.glyph.mask, origin.0, origin.1);
            }
        }
        layout.settle_tiles(&mut self.tiles[line_tile_start..], anchor);
        self.written_lines += 1;
        self.previous_bottom = layout.ink_bottom(anchor);
        self.y = anchor + self.p.line_spacing;
        self.x = self.p.left_margin;
        self.dirty = true;
        Ok(())
    }
    fn flush(&mut self, end_of_document: bool) -> Result<()> {
        self.finish_line()?;
        self.emit_page(end_of_document)
    }
    fn newline(&mut self) -> Result<()> {
        if self.line.is_empty() {
            self.y += self.p.line_spacing;
            self.x = self.p.left_margin;
            Ok(())
        } else {
            self.finish_line()
        }
    }
}
/// 每次仅交付一页像素；调用方负责编码和释放，进度不携带像素。
pub fn render<F: FnMut(usize, RgbaImage) -> Result<()>>(
    r: &RenderRequest,
    cancel: &Cancellation,
    emit: F,
) -> Result<usize> {
    render_until_page(r, cancel, usize::MAX, emit)
}

/// Render a deterministic prefix and stop immediately after delivering its last page.
pub fn render_until_page<F: FnMut(usize, RgbaImage) -> Result<()>>(
    r: &RenderRequest,
    cancel: &Cancellation,
    stop_after: usize,
    emit: F,
) -> Result<usize> {
    render_output(
        r,
        cancel,
        stop_after,
        None,
        r.params.transparent_background && !r.params.pdf_save,
        emit,
    )
}
/// Unmarked preset stationery for comparison with a rendered page.
pub fn preset_paper(w: u32, h: u32, params: &Parameters, limits: &Limits) -> Result<RgbaImage> {
    params.validate(w, h, limits)?;
    Ok(blank_paper(w, h, params))
}

pub fn render_on_photo<F: FnMut(usize, RgbaImage) -> Result<()>>(
    r: &RenderRequest,
    cancel: &Cancellation,
    stop_after: usize,
    projection: &crate::photo::PaperProjection,
    photo: &RgbaImage,
    emit: F,
) -> Result<usize> {
    if !r.params.fine_edit || r.params.width.is_none() || r.params.height.is_none() {
        return Err(Error::new(
            "invalid_parameter",
            "Photo projection requires a paper-space fine layout",
        ));
    }
    render_output(r, cancel, stop_after, Some((projection, photo)), true, emit)
}
pub(crate) fn render_output<F: FnMut(usize, RgbaImage) -> Result<()>>(
    r: &RenderRequest,
    cancel: &Cancellation,
    stop_after: usize,
    photo: Option<(&crate::photo::PaperProjection, &RgbaImage)>,
    transparent: bool,
    mut emit: F,
) -> Result<usize> {
    render_with_paths(
        r,
        cancel,
        0..stop_after,
        photo,
        transparent,
        None,
        |i, paper, _| emit(i, paper),
    )
}

pub(crate) fn render_with_paths(
    r: &RenderRequest,
    cancel: &Cancellation,
    pages: std::ops::Range<usize>,
    photo: Option<(&crate::photo::PaperProjection, &RgbaImage)>,
    transparent: bool,
    plotter: Option<crate::writerstudio::Mode>,
    mut emit: impl FnMut(usize, RgbaImage, Lines) -> Result<()>,
) -> Result<usize> {
    if pages.is_empty() {
        return Ok(0);
    }
    let key = r
        .params
        .fine_edit
        .then(|| fine_edit::document_key(&r.text, &r.params));
    let edits = key
        .as_deref()
        .map(|key| fine_edit::overrides(key, &r.params))
        .unwrap_or_default();
    render_planes(
        r,
        cancel,
        pages,
        transparent,
        plotter == Some(crate::writerstudio::Mode::Hybrid),
        |i, paper, ink, mut paths| {
            let image = match ink {
                Some(PageInk::Flat(ink)) => ink_effects::composite(paper, ink, &r.params, cancel)?,
                Some(PageInk::Fine(tiles)) => {
                    let mut paper = paper;
                    for mut tile in tiles {
                        let adjustment = edits.get(&tile.id).copied();
                        if tile.native.is_some()
                            && paths.split_tile(
                                &mut tile,
                                adjustment,
                                paper.dimensions(),
                                &r.params,
                            )?
                        {
                            continue;
                        }
                        fine_edit::paint(
                            &mut paper,
                            tile,
                            &r.params,
                            adjustment,
                            plotter.is_some(),
                            cancel,
                        )?;
                    }
                    paper
                }
                None => paper,
            };
            let output = match photo {
                Some((projection, background)) => {
                    projection.finish_ink(background, &image, &r.params, cancel)?
                }
                None => image,
            };
            emit(i, output, paths)
        },
    )
}

/// Run the normal pagination pass, discarding each page before compositing or encoding.
pub fn count_pages(request: &RenderRequest, cancel: &Cancellation) -> Result<usize> {
    render_pages(request, cancel, usize::MAX, |_, _, _| Ok(()))
}

pub(crate) fn render_pages(
    r: &RenderRequest,
    cancel: &Cancellation,
    stop_after: usize,
    mut emit: impl FnMut(usize, RgbaImage, Option<PageInk>) -> Result<()>,
) -> Result<usize> {
    render_planes(
        r,
        cancel,
        0..stop_after,
        r.params.transparent_background && !r.params.pdf_save,
        false,
        |i, paper, ink, _| emit(i, paper, ink),
    )
}
fn render_planes(
    r: &RenderRequest,
    cancel: &Cancellation,
    pages: std::ops::Range<usize>,
    transparent: bool,
    collect: bool,
    emit: impl FnMut(usize, RgbaImage, Option<PageInk>, Lines) -> Result<()>,
) -> Result<usize> {
    cancel.check()?;
    crate::validate_document(&r.text, &r.limits)?;
    let p = &r.params;
    if p.fine_edit && p.fine_edits.as_ref().is_some_and(|edits| !edits.valid()) {
        return Err(Error::new("invalid_parameter", "fine_edits"));
    }
    let mut extra_papers: Vec<RgbaImage> = Vec::new();
    let mut background = match (p.width, p.height) {
        (Some(w), Some(h)) => {
            p.validate(w, h, &r.limits)?;
            if transparent {
                RgbaImage::new(w, h)
            } else {
                blank_paper(w, h, p)
            }
        }
        (None, None) => {
            let mut paper = imaging::decode(
                r.background
                    .as_deref()
                    .ok_or_else(|| Error::new("missing_background", "缺少背景图"))?,
                &r.limits,
            )?
            .to_rgba8();
            if transparent {
                paper.as_mut().fill(0);
            } else if !r.extra_backgrounds.is_empty() {
                if r.extra_backgrounds.len() > 15 {
                    return Err(Error::new("upload_limit", "轮换底纸数量不能超过 16 张"));
                }
                let (pw, ph) = paper.dimensions();
                extra_papers.reserve(r.extra_backgrounds.len());
                for raw in &r.extra_backgrounds {
                    cancel.check()?;
                    let mut extra = imaging::decode(raw, &r.limits)?.to_rgba8();
                    if extra.dimensions() != (pw, ph) {
                        extra = image::imageops::resize(
                            &extra,
                            pw,
                            ph,
                            image::imageops::FilterType::Lanczos3,
                        );
                    }
                    extra_papers.push(extra);
                }
            }
            paper
        }
        _ => {
            return Err(Error::new(
                "invalid_parameter",
                "width 和 height 必须同时提供",
            ));
        }
    };
    let (w, h) = background.dimensions();
    p.validate(w, h, &r.limits)?;
    let homework_mode = p.layout_style == LayoutStyle::Homework;
    let mut layout = if homework_mode {
        homework::parameters(p, w, h)
    } else {
        p.clone()
    };
    if p.ink_layers || p.fine_edit {
        // The generated mask stores concentration, independent of the selected tint.
        layout.fill = [0, 0, 0, 255];
        if !transparent {
            let flatten = |img: &mut RgbaImage| {
                for pixel in img.pixels_mut() {
                    let opacity = u16::from(pixel[3]);
                    for channel in &mut pixel.0[..3] {
                        *channel = ((u16::from(*channel) * opacity + 255 * (255 - opacity) + 127)
                            / 255) as u8;
                    }
                    pixel[3] = 255;
                }
            };
            flatten(&mut background);
            for extra in &mut extra_papers {
                flatten(extra);
            }
        }
    }
    let p = &layout;
    p.validate(w, h, &r.limits)?;
    let edition = fine_edit::LayoutVersion::for_document(&r.text, &r.params);
    let fine_layout = edition.math_layout(&r.text, &r.params);
    let normalize = if fine_layout >= fine_edit::LayoutVersion::Fine10 {
        text::normalize_prepared_with_syntax
    } else {
        text::normalize_for_layout_with_syntax
    };
    let normalized = normalize(
        &r.text,
        p.english_spacing,
        p.first_line_indent || p.monospaced,
        edition.cancel_syntax(),
    );
    use fine_edit::LayoutVersion;
    use text::circuit::LabelSyntax;
    let label_syntax = match edition {
        LayoutVersion::Fine23 => LabelSyntax::Meters,
        LayoutVersion::Fine24 => LabelSyntax::Ellipse,
        LayoutVersion::Fine27 => LabelSyntax::Plots,
        LayoutVersion::Fine28 | LayoutVersion::Fine29 => LabelSyntax::Combined,
        LayoutVersion::Fine30 | LayoutVersion::Fine31 => LabelSyntax::ExtendedCircuit,
        _ if fine_layout >= LayoutVersion::Fine11 => LabelSyntax::UprightUnits,
        _ if fine_layout >= LayoutVersion::Fine8 => LabelSyntax::ExtendedUnits,
        _ => LabelSyntax::Legacy,
    };
    let nodes = if fine_layout >= fine_edit::LayoutVersion::Fine10 {
        text::parse_with_literal_frames(
            &normalized,
            label_syntax,
            edition.slash_scripts(),
            edition.root_syntax(),
            edition.eval_syntax(),
            edition.binom_syntax(),
            edition.cancel_syntax(),
        )
    } else {
        text::parse_with_circuit_labels(
            &normalized,
            label_syntax,
            edition.slash_scripts(),
            edition.root_syntax(),
            edition.eval_syntax(),
            edition.binom_syntax(),
            edition.cancel_syntax(),
        )
    };
    let source = p
        .fine_edit
        .then(|| {
            fine::source_ranges(
                &r.text,
                &normalized,
                &nodes,
                fine_layout >= fine_edit::LayoutVersion::Fine10,
            )
        })
        .flatten();
    let prime_scripts = edition >= LayoutVersion::Fine30;
    let tall_delimiters = edition >= LayoutVersion::Fine30;
    let mut units = if homework_mode {
        homework::units_with_features(&nodes, prime_scripts, tall_delimiters)
    } else {
        layout_units_with_features(&nodes, prime_scripts, tall_delimiters)
    };
    if !homework_mode
        && !p.fine_edit
        && !p.monospaced
        && !p.grid_layout
        && p.paper_pattern != Some(crate::PaperPattern::Grid)
        && let Some(svg) = r.fonts.single_line_font()
        && svg.ligature_count() > 0
    {
        let base_ptr = nodes.as_ptr() as usize;
        let stride = std::mem::size_of::<Node>().max(1);
        let mut merged = Vec::with_capacity(units.len());
        let mut idx = 0usize;
        while idx < units.len() {
            if let [Node::Char(_)] = units[idx] {
                let start_node = (units[idx].as_ptr() as usize - base_ptr) / stride;
                let mut chars = Vec::with_capacity(4);
                let mut j = idx;
                while j < units.len() && chars.len() < 4 {
                    if units[j].len() != 1 {
                        break;
                    }
                    let expected = start_node + chars.len();
                    let cur_start = (units[j].as_ptr() as usize - base_ptr) / stride;
                    if cur_start != expected {
                        break;
                    }
                    match units[j] {
                        [Node::Char(c)] if !c.is_whitespace() => {
                            chars.push(*c);
                            j += 1;
                        }
                        _ => break,
                    }
                }
                if let Some((len, _)) = svg.match_ligature(&chars) {
                    merged.push(&nodes[start_node..start_node + len]);
                    idx += len;
                    continue;
                }
            }
            merged.push(units[idx]);
            idx += 1;
        }
        units = merged;
    }
    let mut composer = composition::UnitComposer::new(p, &r.text, source.as_deref(), (w, h));
    let mut glyphs = Glyphs::with_parameters(&r.fonts, p)?;
    glyphs.set_layout_version(fine_layout);
    glyphs.record_native(collect && plotter::enabled(&r.params) && !fine_layout.legacy_mask());
    glyphs.written_boxes = edition >= LayoutVersion::Fine20;
    glyphs.written_math = edition >= LayoutVersion::Fine21;
    glyphs.written_harpoons = matches!(
        edition,
        LayoutVersion::Fine22
            | LayoutVersion::Fine28
            | LayoutVersion::Fine29
            | LayoutVersion::Fine30
            | LayoutVersion::Fine31
    );
    glyphs.written_kappas = matches!(
        edition,
        LayoutVersion::Fine25
            | LayoutVersion::Fine28
            | LayoutVersion::Fine29
            | LayoutVersion::Fine30
            | LayoutVersion::Fine31
    );
    glyphs.written_calculus = matches!(
        edition,
        LayoutVersion::Fine26
            | LayoutVersion::Fine28
            | LayoutVersion::Fine29
            | LayoutVersion::Fine30
            | LayoutVersion::Fine31
    );
    glyphs.outward_circuit_labels = edition >= LayoutVersion::Fine30;
    glyphs.written_integrals = edition >= LayoutVersion::Fine29;
    glyphs.written_fine30 = edition >= LayoutVersion::Fine30;
    glyphs.sketched_lines = edition >= LayoutVersion::Fine31;
    glyphs.staggered_scripts = edition >= LayoutVersion::Fine30;
    glyphs.prime_scripts = prime_scripts;
    glyphs.baseline_superscripts = edition >= LayoutVersion::Fine30;
    glyphs.matrix_row_baselines = edition >= LayoutVersion::Fine30;
    glyphs.tall_delimiters = tall_delimiters;
    glyphs.slash_scripts = edition.slash_scripts();
    glyphs.root_syntax = edition.root_syntax();
    glyphs.eval_syntax = edition.eval_syntax();
    glyphs.binom_syntax = edition.binom_syntax();
    glyphs.cancel_syntax = edition.cancel_syntax();
    let canvas = if transparent {
        std::mem::take(&mut background)
    } else {
        background.clone()
    };
    let backgrounds = if transparent {
        Vec::new()
    } else {
        let mut list = Vec::with_capacity(1 + extra_papers.len());
        list.push(background);
        list.extend(extra_papers);
        list
    };
    let mut pages = Pages {
        canvas,
        ink_layer: (p.ink_layers && !p.fine_edit).then(|| RgbaImage::new(w, h)),
        backgrounds,
        mask: if p.fine_edit {
            GrayImage::new(0, 0)
        } else {
            GrayImage::new(w, h)
        },
        motion: Default::default(),
        cores: Default::default(),
        tiles: Vec::new(),
        tile_area: 0,
        paths: Lines::default(),
        original_ink: &r.params,
        join_scripts: fine_edit::join_scripts(&r.text, &r.params, edition),
        is_single_line: r.fonts.is_single_line(),
        p,
        rng: ChaCha8Rng::seed_from_u64(p.seed),
        cancel,
        x: p.left_margin,
        y: p.top_margin + p.line_spacing,
        previous_bottom: p.top_margin,
        fine_layout,
        table_edge: Vec::new(),
        written_lines: 0,
        line: Vec::new(),
        dirty: false,
        count: 0,
        max_pages: r.limits.max_pages,
        pages,
        emit,
        stopped: false,
    };
    let right = w as f32 - p.effective_right_margin();
    let mut paragraph = paragraph::ParagraphLayout::new(&nodes, &units, p.left_margin, right);
    let mut next_node_index = 0;
    for (i, &unit) in units.iter().enumerate() {
        if pages.stopped {
            break;
        }
        cancel.check()?;
        let node_index = next_node_index;
        next_node_index += unit.len();
        paragraph.begin_unit(&mut pages, &mut glyphs, i)?;
        match &unit[0] {
            Node::Break => pages.flush(false)?,
            Node::Newline => pages.newline()?,
            Node::RightAlign => {
                let rest = units[i + 1..]
                    .iter()
                    .take_while(|unit| !matches!(unit[0], Node::Newline | Node::Break));
                let mut cursor = 0f32;
                let mut width = 0f32;
                for (offset, unit) in rest.enumerate() {
                    let mut g = glyphs.unit(unit, p.font_size, i + 1 + offset)?;
                    if let Some(cell) = fixed_cell(unit, p) {
                        g = g.place_in_cell(cell, fine_layout.legacy_mask());
                    }
                    width = width.max(cursor + g.right() as f32);
                    cursor += g.step(
                        unit,
                        p,
                        0.,
                        unit.len() > 1 || !matches!(unit[0], Node::Char(_)),
                    );
                }
                pages.x = (right - width).max(p.left_margin);
            }
            Node::Image { alt, data } => {
                pages.finish_line()?;
                if pages.stopped {
                    break;
                }
                pages.flush_ink()?;
                let raw = data.split_once(',').map(|(_, s)| s).unwrap_or(data);
                let compact: String = raw.chars().filter(|c| !c.is_whitespace()).collect();
                if compact.len() > r.limits.max_file_bytes * 4 / 3 + 4 {
                    return Err(Error::new("upload_limit", "插图过大"));
                }
                let bytes = STANDARD
                    .decode(compact)
                    .map_err(|e| Error::new("invalid_image", e.to_string()))?;
                let decoded = imaging::decode(&bytes, &r.limits)?;
                // 2026-10-16：按版心缩小后再运行滤镜，避免大图产生巨型临时缓冲。
                let fitted = imaging::fit(
                    &decoded.to_rgba8(),
                    (w as f32 - p.left_margin - p.right_margin).max(1.) as u32,
                    (h as f32 - p.top_margin - p.bottom_margin).max(1.) as u32,
                    imaging::scale(alt),
                );
                let mut image = imaging::handdrawn(
                    &image::DynamicImage::ImageRgba8(fitted),
                    p.seed.wrapping_add(i as u64),
                    cancel,
                )?;
                let top = if pages.dirty {
                    pages.previous_bottom + p.line_spacing
                } else {
                    p.top_margin
                };
                let mut top = top;
                if top + image.height() as f32 > h as f32 - p.bottom_margin {
                    pages.flush(false)?;
                    if pages.stopped {
                        break;
                    }
                    top = p.top_margin;
                }
                let x = p.left_margin
                    + ((w as f32 - p.left_margin - p.right_margin - image.width() as f32) / 2.)
                        .max(0.);
                if p.fine_edit {
                    for tile in illustration::tiles(
                        &decoded,
                        &image,
                        node_index as u32,
                        x as i32,
                        top as i32,
                        fine_edit::PAGE_TILE_BUDGET - pages.tile_area,
                        cancel,
                    )? {
                        pages.push_tile(tile)?;
                    }
                } else {
                    if p.illustration_uses_pen {
                        let mask = GrayImage::from_fn(image.width(), image.height(), |x, y| {
                            image::Luma([image[(x, y)][3]])
                        });
                        image = ink_effects::composite(
                            RgbaImage::new(image.width(), image.height()),
                            mask,
                            &r.params,
                            cancel,
                        )?;
                    }
                    image::imageops::overlay(&mut pages.canvas, &image, x as i64, top as i64);
                }
                pages.dirty = true;
                pages.x = p.left_margin;
                pages.previous_bottom = top + image.height() as f32;
                pages.table_edge.clear();
                pages.y = pages.previous_bottom + p.line_spacing;
            }
            node => {
                let usable_height = h as f32 - p.top_margin - p.bottom_margin;
                glyphs.page_room = (paragraph.usable_width(), usable_height);
                glyphs.thinnest_script = 0;
                let composition::PreparedGlyph {
                    glyph,
                    compound,
                    han_offset,
                    fine_parts,
                    flow_parts,
                } = composer.prepare(&mut glyphs, &mut pages.rng, unit, i, node_index)?;
                if homework_mode
                    && homework::break_before(unit)
                    && let Some(previous) = pages.line.last_mut()
                {
                    previous.break_after = previous.break_after.max(homework::BreakPriority::Math);
                }
                let cell = fixed_cell(unit, p);
                let unscaled_dims = glyph.mask.dimensions();
                let mut g = glyph.fit(
                    paragraph.usable_width(),
                    usable_height,
                    fine_layout.legacy_mask(),
                );
                if let Some(cell) = cell {
                    g = g.place_in_cell(cell, fine_layout.legacy_mask());
                }
                let jitter_x = if cell.is_none() && p.grid_layout && keeps_grid_cell(unit) {
                    normal(&mut pages.rng, p.word_spacing_sigma)
                } else {
                    0.
                };
                let Some(x) = paragraph.position(&mut pages, i, &g, cell, jitter_x)? else {
                    continue;
                };
                let dy = normal(&mut pages.rng, p.line_spacing_sigma)
                    .round()
                    .clamp(-usable_height * 0.25, usable_height * 0.25)
                    as i32;
                let single_line_char = glyphs.book.is_single_line()
                    && matches!(unit.last(), Some(Node::Char(c)) if !c.is_whitespace() && glyphs.book.uses_single_line(*c))
                    && unit.iter().all(|n| matches!(n, Node::Char(_)));
                let extra = if p.grid_layout && keeps_grid_cell(unit) {
                    0.
                } else {
                    let ws_sigma = if single_line_char {
                        p.word_spacing_sigma.min((p.font_size * 0.015).max(0.2))
                    } else {
                        p.word_spacing_sigma
                    };
                    normal(&mut pages.rng, ws_sigma)
                };
                let mut advance = g.step(unit, p, extra, compound);
                if single_line_char && cell.is_none() && (!p.grid_layout || !keeps_grid_cell(unit))
                {
                    let kern = if !p.monospaced {
                        match (
                            unit.last(),
                            units.get(i + 1).and_then(|u| u.first()),
                            glyphs.book.single_line_font(),
                        ) {
                            (Some(Node::Char(a)), Some(Node::Char(b)), Some(svg))
                                if !b.is_whitespace() =>
                            {
                                svg.kern_em(*a, *b) * p.font_size
                            }
                            _ => 0.0,
                        }
                    } else {
                        0.0
                    };
                    advance = (advance + kern).max(1.);
                    let min_step = (g.right() as f32
                        + (p.font_size * 0.04).max(1.)
                        + p.word_spacing.min(0.)
                        + kern.min(0.))
                    .max(1.);
                    advance = advance.max(min_step);
                }
                pages.x = x + advance;
                if let Some(children) = flow_parts
                    && g.mask.dimensions() == unscaled_dims
                    && cell.is_none()
                {
                    let base_x = x.round() as i32;
                    let last = children.len().saturating_sub(1);
                    for (k, ((child_glyph, child_x, _), child_node)) in
                        children.into_iter().zip(unit.iter()).enumerate()
                    {
                        let Node::Char(c) = *child_node else {
                            continue;
                        };
                        let circled = glyph::is_circled(c);
                        pages.line.push(LineUnit {
                            thinnest_script: glyphs.thinnest_script,
                            han_offset: 0,
                            motion: None,
                            letter: (!circled).then_some(c),
                            is_grid_table: false,
                            is_native_diagram: false,
                            is_text: true,
                            rigid: circled
                                || !c.is_ascii_alphanumeric()
                                || glyphs.book.uses_single_line(c)
                                || (glyphs.book.is_single_line() && child_glyph.native.is_some())
                                || (fine_layout >= fine_edit::LayoutVersion::Fine19
                                    && p.math_writing_style == crate::MathWritingStyle::Loose
                                    && matches!(c, 'ξ' | 'ζ' | 'ν')),
                            glyph: child_glyph,
                            align_to_rulings: false,
                            x: base_x + child_x,
                            dy,
                            break_after: if homework_mode && k == last {
                                homework::break_after_priority(&units, i)
                            } else {
                                homework::BreakPriority::None
                            },
                            id: (node_index + k) as u32,
                            node_count: 1,
                            source: source
                                .as_ref()
                                .and_then(|positions| positions.get(node_index + k).copied()),
                            fine_parts: None,
                        });
                    }
                } else {
                    pages.line.push(LineUnit {
                        thinnest_script: glyphs.thinnest_script,
                        han_offset,
                        motion: None,
                        letter: match unit {
                            [Node::Char(c)] if !compound => Some(*c),
                            _ => None,
                        },
                        is_grid_table: matches!(node, Node::Table(table) if table.kind == text::TableKind::Grid),
                        is_native_diagram: matches!(node, Node::Circuit(_) | Node::Diagram(_)),
                        is_text: unit.iter().all(|node| matches!(node, Node::Char(_))),
                        // The loose forms of these letters are drawn in one stroke.
                        // At small sizes the coverage mask may split that stroke
                        // into separate cores. Move the whole letter like a script.
                        rigid: compound || cell.is_some()
                            || matches!(unit, [Node::Char(c)] if glyphs.book.uses_single_line(*c))
                            || (glyphs.book.is_single_line() && g.native.is_some())
                            || (fine_layout >= fine_edit::LayoutVersion::Fine19
                                && p.math_writing_style == crate::MathWritingStyle::Loose
                                && matches!(unit, [Node::Char('ξ' | 'ζ' | 'ν')])),
                        glyph: g,
                        align_to_rulings: matches!(node, Node::Circuit(_) | Node::Diagram(_) | Node::Table(_))
                            && (p.background_ruled || p.underlined || p.paper_pattern.is_some()),
                        x: x.round() as i32,
                        dy,
                        break_after: if homework_mode {
                            homework::break_after_priority(&units, i)
                        } else {
                            homework::BreakPriority::None
                        },
                        id: node_index as u32,
                        node_count: (next_node_index - node_index) as u32,
                        source: source
                            .as_ref()
                            .and_then(|positions| fine::contiguous_range(&positions[node_index..next_node_index])),
                        fine_parts,
                    });
                }
            }
        }
    }
    if !pages.stopped {
        pages.flush(true)?;
    }
    Ok(pages.count)
}

#[cfg(test)]
mod ruled_tests {
    use super::*;
    use image::Luma;

    pub(super) fn sample_line() -> Vec<LineUnit> {
        vec![LineUnit {
            thinnest_script: 0,
            han_offset: 0,
            letter: None,
            motion: None,
            is_grid_table: false,
            is_text: true,
            is_native_diagram: false,
            glyph: Glyph {
                native: None,
                mask: GrayImage::from_pixel(8, 40, Luma([255])),
                advance: 8.,
                left: 0,
                top: -30,
                ink: true,
            },
            rigid: false,
            align_to_rulings: false,
            x: 10,
            dy: 0,
            break_after: homework::BreakPriority::None,
            id: 0,
            node_count: 1,
            source: None,
            fine_parts: None,
        }]
    }

    #[test]
    fn tilted_table_clearance_preserves_border_grazes_and_uses_a_new_page_only_for_intrusion() {
        let mut units = sample_line();
        let params = Parameters {
            font_size: 32.,
            top_margin: 0.,
            bottom_margin: 0.,
            line_spacing: 45.,
            ..Default::default()
        };
        let layout = line::LineLayout::fit(&mut units, &params, 110, false);
        let baseline = 96.;
        let mut edge = vec![0; 180];
        edge[60..90].fill(102);
        edge[10..18].fill(68);
        assert!(!line::intrudes_on_table(&units, baseline, &edge, false));
        assert!(!layout.overflows(baseline));
        edge[10..18].fill(89);
        assert!(line::intrudes_on_table(&units, baseline, &edge, false));
        assert!(layout.overflows(layout.baseline(baseline, Some(102.))));
    }

    #[test]
    fn tall_lines_keep_the_ruled_phase_across_pages_and_image_offsets() {
        for (spacing, uploaded) in [32., 32.3, 42.]
            .into_iter()
            .flat_map(|spacing| [(spacing, false), (spacing, true)])
        {
            let p = Parameters {
                font_size: 24.,
                line_spacing: spacing,
                top_margin: 10.,
                bottom_margin: 13.,
                left_margin: 10.,
                right_margin: 10.,
                width: if uploaded { None } else { Some(180) },
                height: if uploaded { None } else { Some(193) },
                underlined: !uploaded,
                background_ruled: uploaded,
                preview: false,
                perturb_x_sigma: 0.,
                perturb_y_sigma: 0.,
                perturb_theta_sigma: 0.,
                ink_depth_sigma: 0.,
                ..Parameters::default()
            };
            let cancel = Cancellation::default();
            let bg = blank_paper(180, 193, &p);
            let mut pages = Pages {
                backgrounds: vec![bg.clone()],
                canvas: bg,
                ink_layer: None,
                mask: GrayImage::new(180, 193),
                cores: Default::default(),
                motion: Default::default(),
                tiles: Vec::new(),
                tile_area: 0,
                paths: Lines::default(),
                original_ink: &p,
                join_scripts: false,
                is_single_line: false,
                p: &p,
                rng: ChaCha8Rng::seed_from_u64(42),
                cancel: &cancel,
                x: 10.,
                y: 10. + spacing,
                previous_bottom: 10.,
                fine_layout: fine_edit::LayoutVersion::CURRENT,
                table_edge: Vec::new(),
                written_lines: 0,
                line: vec![],
                dirty: false,
                count: 0,
                max_pages: 100,
                pages: 0..usize::MAX,
                emit: |_, _, _, _| Ok(()),
                stopped: false,
            };
            for n in 0..20 {
                if n == 7 {
                    // 模拟插图占用了非整数行格的高度。
                    pages.previous_bottom += 17.;
                    pages.y = pages.previous_bottom + spacing;
                }
                pages.line = sample_line();
                pages.finish_line().unwrap();
                let baseline = pages.y - spacing;
                let grid = (baseline - p.top_margin) / spacing;
                assert!(
                    (grid - grid.round()).abs() < 0.0001,
                    "baseline {baseline}, spacing {spacing}"
                );
                assert!(pages.previous_bottom <= 180.);
                assert!(baseline - 30. >= p.top_margin);
            }
            assert!(pages.count >= 4);
            pages.flush(false).unwrap();
            let mut giant = sample_line();
            giant[0].glyph.mask = GrayImage::from_pixel(8, 400, Luma([255]));
            giant[0].glyph.top = -220;
            pages.line = giant;
            pages.finish_line().unwrap();
            let grid = (pages.y - spacing - p.top_margin) / spacing;
            assert!((grid - grid.round()).abs() < 0.0001);
            assert!(pages.previous_bottom <= 180.);
            let painted_top = pages
                .mask
                .enumerate_pixels()
                .filter(|(_, _, pixel)| pixel[0] > 128)
                .map(|(_, y, _)| y)
                .min()
                .unwrap();
            assert!(painted_top >= p.top_margin as u32);
        }
    }

    #[test]
    fn extra_backgrounds_cycle_across_pages_and_resize_to_primary() {
        let font_bytes = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/font_assets/霞鹜文楷.ttf"
        ))
        .unwrap();
        let fonts = FontBook::new(&font_bytes, &[]).unwrap();
        let encode_solid = |w: u32, h: u32, rgba: [u8; 4]| {
            let img = RgbaImage::from_pixel(w, h, image::Rgba(rgba));
            crate::export::png(&img).unwrap()
        };
        let sheet0 = encode_solid(240, 220, [250, 220, 220, 255]);
        let sheet1 = encode_solid(200, 180, [220, 250, 220, 255]); // deliberately different dims
        let sheet2 = encode_solid(240, 220, [220, 220, 250, 255]);
        let text = (1..=12)
            .map(|n| format!("第{n}行内容"))
            .collect::<Vec<_>>()
            .join("\n");
        let req = RenderRequest {
            text,
            params: Parameters {
                width: None,
                height: None,
                font_size: 32.,
                line_spacing: 50.,
                top_margin: 30.,
                bottom_margin: 30.,
                left_margin: 30.,
                right_margin: 30.,
                preview: false,
                strikethrough_probability: 0.,
                ..Parameters::default()
            },
            background: Some(sheet0),
            extra_backgrounds: vec![sheet1, sheet2],
            fonts,
            limits: Limits::default(),
        };
        let mut rendered = Vec::new();
        render(&req, &Cancellation::default(), |_, img| {
            rendered.push(img);
            Ok(())
        })
        .unwrap();
        assert!(
            rendered.len() >= 4,
            "expected >=4 pages, got {}",
            rendered.len()
        );
        for page in &rendered {
            assert_eq!(page.dimensions(), (240, 220));
        }
        // Corner (0, 0) is inside the margin so it carries each rotated sheet's exact tone.
        assert_eq!(rendered[0][(0, 0)], image::Rgba([250, 220, 220, 255]));
        assert_eq!(rendered[1][(0, 0)], image::Rgba([220, 250, 220, 255]));
        assert_eq!(rendered[2][(0, 0)], image::Rgba([220, 220, 250, 255]));
        assert_eq!(rendered[3][(0, 0)], image::Rgba([250, 220, 220, 255]));
    }
}
