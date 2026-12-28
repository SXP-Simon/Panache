mod adjustments;
pub(crate) use handwriting_core::export_blur;
pub(crate) mod font_samples;
use anyhow::{Context, Result, ensure};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use handwriting_core::{
    Cancellation, FontBook, Limits, RenderRequest, export, fonts::PrimaryFont,
    local_fonts::FontDirectory, writerstudio,
};
use std::{
    collections::{BTreeMap, HashMap},
    fs,
    io::Write,
    path::{Path, PathBuf},
};

use crate::{
    Format,
    drafts::{Section, Snapshot},
};

use handwriting_core::fine_edit::{self, Adjustment, Adjustments};
use serde_json::{Value, json};

fn drawing_kind(g: &fine_edit::GlyphBounds) -> Option<&'static str> {
    if g.is_native_diagram {
        Some("native_diagram")
    } else if g.illustration == Some(g.id) {
        Some("illustration")
    } else {
        None
    }
}

fn glyph_source<'a>(text: &'a [u16], glyph: &fine_edit::GlyphBounds) -> Option<&'a [u16]> {
    let [start, end] = glyph.source_utf16?;
    text.get(start as usize..end as usize)
}

// Coordinates relative to the original tile center, transformed in paint order.
fn glyph_point(
    g: &fine_edit::GlyphBounds,
    edit: Option<&Adjustment>,
    mut offset: [f64; 2],
) -> [f32; 2] {
    let [x, y, w, h] = g.bounds;
    let mut center = [x as f64 + w as f64 / 2., y as f64 + h as f64 / 2.];
    if let Some(e) = edit {
        center[0] += f64::from(e.dx);
        center[1] += f64::from(e.dy);
        let (sin, cos) = f64::from(e.angle).to_radians().sin_cos();
        let scale = f64::from(e.scale) / 100.;
        let [u, v] = offset;
        offset = [scale * (cos * u - sin * v), scale * (sin * u + cos * v)];
        if let Some([a, b, c, d, f, k, g, h]) = e.warp {
            let [u, v] = offset;
            let z = g * u + h * v + 1.;
            offset = [(a * u + b * v + c) / z, (d * u + f * v + k) / z];
        }
    }
    [
        (center[0] + offset[0]) as f32,
        (center[1] + offset[1]) as f32,
    ]
}

// 2026-11-27：以同一外框变换预测拆分标签的位置，与各标签实际几何在照片像素中对照。
fn detail_corner_gap(
    draft: &Snapshot<'_>,
    parent: &fine_edit::GlyphBounds,
    edit: Option<&Adjustment>,
    parts: &[&fine_edit::GlyphBounds],
    edits: &HashMap<u32, &Adjustment>,
) -> f32 {
    let mut max_gap = 0.0f32;
    let center = glyph_point(parent, None, [0., 0.]);
    let project = |g, e, uv| crate::review::photo_point(draft, glyph_point(g, e, uv));
    for part in parts {
        let (w, h) = (
            f64::from(part.bounds[2]) / 2.,
            f64::from(part.bounds[3]) / 2.,
        );
        for uv in [[-w, -h], [w, -h], [w, h], [-w, h]] {
            let point = glyph_point(part, None, uv);
            let relative = std::array::from_fn(|i| f64::from(point[i] - center[i]));
            let expected = project(parent, edit, relative);
            let actual = project(part, edits.get(&part.id).copied(), uv);
            max_gap = max_gap.max((actual[0] - expected[0]).hypot(actual[1] - expected[1]));
        }
    }
    max_gap
}

#[derive(Clone)]
pub struct RenderedPreview {
    pub png: String,
    pub fine_edit: bool,
}

struct CachedPage {
    draft: String,
    section: u32,
    version: u32,
    settings: u32,
    edits: u32,
    page: usize,
    preview: RenderedPreview,
}

type PageSink<'a> = dyn FnMut(usize, &image::RgbaImage) -> handwriting_core::Result<()> + 'a;

pub struct Engine {
    pub font_files: BTreeMap<String, PathBuf>,
    fonts: HashMap<String, PrimaryFont>,
    primary_fonts: HashMap<String, PrimaryFont>,
    // The key identifies immutable text AND the draft's immutable style.
    cache: std::collections::VecDeque<CachedPage>,
}

impl Engine {
    pub fn new(font_dir: FontDirectory) -> Result<Self> {
        let mut font_files = font_dir
            .files(|name| {
                Path::new(name).extension().is_some_and(|e| {
                    e.eq_ignore_ascii_case("ttf")
                        || e.eq_ignore_ascii_case("otf")
                        || e.eq_ignore_ascii_case("svg")
                })
            })
            .context("Set PANACHE_FONT_DIR to your font_assets directory")?;
        font_files.retain(|name, path| {
            if !Path::new(name)
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("svg"))
            {
                return true;
            }
            let Ok(meta) = fs::symlink_metadata(&*path) else {
                return false;
            };
            if !meta.is_file() || meta.len() > handwriting_core::svg_font::MAX_BYTES as u64 {
                return false;
            }
            let mut bytes = Vec::new();
            fs::File::open(&*path)
                .and_then(|f| {
                    use std::io::Read;
                    f.take(handwriting_core::svg_font::MAX_BYTES as u64 + 1)
                        .read_to_end(&mut bytes)
                })
                .is_ok()
                && handwriting_core::svg_font::SingleLineSvgFont::looks_like_svg_font(&bytes)
        });
        ensure!(
            !font_files.is_empty(),
            "No fonts in {}",
            font_dir.path().display()
        );
        Ok(Self {
            font_files,
            fonts: HashMap::new(),
            primary_fonts: HashMap::new(),
            cache: Default::default(),
        })
    }
    /// Keep parsed outlines across sections of one export, and only PNGs between calls.
    pub fn release_fonts(&mut self) {
        self.fonts.clear();
        self.primary_fonts.clear();
    }
    fn font(&mut self, name: &str) -> handwriting_core::Result<PrimaryFont> {
        if let Some(font) = self.fonts.get(name) {
            return Ok(font.clone());
        }
        let path = self.font_files.get(name).ok_or_else(|| {
            handwriting_core::Error::new("invalid_font", "Font no longer available")
        })?;
        let bytes = fs::read(path)
            .map_err(|e| handwriting_core::Error::new("invalid_font", e.to_string()))?;
        let font = FontBook::load_primary(&bytes)?;
        if self.fonts.len() >= 4 {
            self.fonts.clear();
        }
        self.fonts.insert(name.to_owned(), font.clone());
        Ok(font)
    }
    fn request(
        &mut self,
        draft: &Snapshot<'_>,
        section: Section,
        background: Option<Vec<u8>>,
        edits: Option<Adjustments>,
    ) -> Result<RenderRequest> {
        let primary = self.draft_font(draft, draft.font_name())?;
        self.request_with_font(draft, section, background, edits, primary)
    }
    fn draft_font(&mut self, draft: &Snapshot<'_>, font_name: &str) -> Result<PrimaryFont> {
        ensure!(
            font_name.starts_with("upload:") || self.font_files.contains_key(font_name),
            "Font no longer available: {}",
            font_name
        );
        Ok(if font_name.starts_with("upload:") {
            let key = format!("{}:{}", draft.id, font_name);
            if let Some(font) = self.primary_fonts.get(&key) {
                font.clone()
            } else {
                let font = FontBook::load_primary(&draft.font_bytes(font_name)?)?;
                if self.primary_fonts.len() >= 4 {
                    self.primary_fonts.clear();
                }
                self.primary_fonts.insert(key, font.clone());
                font
            }
        } else {
            self.font(font_name)?
        })
    }
    fn request_with_font(
        &mut self,
        draft: &Snapshot<'_>,
        section: Section,
        background: Option<Vec<u8>>,
        edits: Option<Adjustments>,
        primary: PrimaryFont,
    ) -> Result<RenderRequest> {
        let mut params = crate::controls::parameters(draft, section.number, &draft.controls)?;
        params.fine_edit = edits.is_some() || section.text.contains("![");
        if let Some(paper) = draft.paper.as_ref().filter(|p| p.projection.is_some()) {
            params.width = Some(paper.width);
            params.height = Some(paper.height);
            params.underlined = false;
            params.paper_pattern = None;
            params.fine_edit = true;
        }
        params.fine_edits = edits;
        let fonts =
            FontBook::with_primary_request_fallbacks(primary, &section.text, &params, |name| {
                if self.font_files.contains_key(name) {
                    match self.font(name)? {
                        PrimaryFont::Outline(font) => Ok(Some(font)),
                        PrimaryFont::SingleLine(_) => Ok(None),
                    }
                } else {
                    Ok(None)
                }
            })?;
        Ok(RenderRequest {
            text: section.text,
            params,
            background,
            extra_backgrounds: Vec::new(),
            fonts,
            limits: Limits::default(),
        })
    }
    pub fn preview(
        &mut self,
        draft: &Snapshot<'_>,
        section: Section,
        page_number: usize,
        cancel: &Cancellation,
    ) -> Result<(RenderedPreview, bool)> {
        self.preview_with_refresh(draft, section, page_number, false, cancel)
    }
    pub fn preview_with_refresh(
        &mut self,
        draft: &Snapshot<'_>,
        section: Section,
        page_number: usize,
        fresh: bool,
        cancel: &Cancellation,
    ) -> Result<(RenderedPreview, bool)> {
        let (n, v) = (section.number, section.version);
        ensure!(
            (1..=Limits::default().max_pages).contains(&page_number),
            "Invalid page number"
        );
        let (edit_revision, edits) = draft.edits(&section)?;
        let cached = self.cache.iter().position(|p| {
            p.draft == draft.id
                && p.settings == draft.settings_revision
                && p.edits == edit_revision
                && (p.section, p.version, p.page) == (n, v, page_number)
        });
        if let Some(index) = cached {
            if !fresh {
                return Ok((self.cache[index].preview.clone(), true));
            }
            // Leave no stale page on failure. A success restores this FIFO slot.
            self.cache.remove(index);
        }
        let mut background = draft.background()?;
        let camera = draft.camera(background.as_deref())?;
        let photo = Self::photo(draft, &mut background)?;
        let request = self.request(draft, section, background, edits)?;
        let image = Self::render_page(draft, n, &request, photo.as_ref(), cancel, page_number)?;
        let png = STANDARD.encode(camera.png(&image)?);
        let preview = RenderedPreview {
            png,
            fine_edit: request.params.fine_edit,
        };
        let entry = CachedPage {
            draft: draft.id.to_owned(),
            section: n,
            version: v,
            settings: draft.settings_revision,
            edits: edit_revision,
            page: page_number,
            preview: preview.clone(),
        };
        if let Some(index) = cached {
            self.cache.insert(index, entry);
        } else {
            if self.cache.len() == 4 {
                self.cache.pop_front();
            }
            self.cache.push_back(entry);
        }
        Ok((preview, false))
    }
    fn photo<'a>(
        draft: &'a Snapshot<'_>,
        background: &mut Option<Vec<u8>>,
    ) -> Result<
        Option<(
            &'a handwriting_core::photo::PaperProjection,
            image::RgbaImage,
        )>,
    > {
        let Some(map) = draft.paper.as_ref().and_then(|p| p.projection.as_ref()) else {
            return Ok(None);
        };
        let bytes = background.take().context("Missing original photograph")?;
        let img = handwriting_core::imaging::decode(&bytes, &Limits::default())?.into_rgba8();
        Ok(Some((map, img)))
    }
    fn render_pages(
        request: &RenderRequest,
        photo: Option<&(&handwriting_core::photo::PaperProjection, image::RgbaImage)>,
        cancel: &Cancellation,
        stop: usize,
        emit: impl FnMut(usize, image::RgbaImage) -> handwriting_core::Result<()>,
    ) -> handwriting_core::Result<usize> {
        match photo {
            Some((map, img)) => {
                handwriting_core::render::render_on_photo(request, cancel, stop, map, img, emit)
            }
            None => handwriting_core::render::render_until_page(request, cancel, stop, emit),
        }
    }
    fn render_page(
        draft: &Snapshot<'_>,
        section: u32,
        request: &RenderRequest,
        photo: Option<&(&handwriting_core::photo::PaperProjection, image::RgbaImage)>,
        cancel: &Cancellation,
        page_number: usize,
    ) -> Result<image::RgbaImage> {
        let mut image = None;
        let pages = Self::render_pages(request, photo, cancel, page_number, |i, page| {
            if i + 1 == page_number {
                image = Some(page);
            }
            Ok(())
        })?;
        image.ok_or_else(|| {
            draft.page_error(
                section,
                handwriting_core::Error::new(
                    "invalid_page",
                    format!("Section has {pages} pages; requested {page_number}"),
                ),
            )
        })
    }
    pub fn plotter_book(
        &mut self,
        draft: &Snapshot<'_>,
        sections: Vec<Section>,
        options: writerstudio::Options,
        cancel: &Cancellation,
        mut on_page: impl FnMut(u32, usize),
    ) -> Result<writerstudio::Book> {
        ensure!(
            draft.paper.as_ref().is_none_or(|p| p.projection.is_none()),
            "请先换成平面纸张，拍照透视不能直接换算为写字机坐标。"
        );
        let mut background = draft.background()?;
        let mut book: Option<writerstudio::Book> = None;
        for section in sections {
            cancel.check()?;
            let number = section.number;
            let (_, edits) = draft.edits(&section)?;
            // Keep the original layout key. Only the plotter renderer hides the paper.
            let mut request = self.request(draft, section, background.take(), edits)?;
            if let Some(previous) = &book {
                request.limits.max_pages -= previous.pages().len();
            }
            let part = writerstudio::generate(&request, options, cancel, |page| {
                on_page(number, options.page.unwrap_or(page));
                Ok(())
            })
            .with_context(|| format!("第 {number} 节"))?;
            if let Some(previous) = &mut book {
                previous.append(part)?;
            } else {
                book = Some(part);
            }
            background = request.background.take();
        }
        book.context("找不到指定节")
    }

    pub fn page_count(
        &mut self,
        draft: &Snapshot<'_>,
        section: Section,
        cancel: &Cancellation,
    ) -> Result<u32> {
        let (_, edits) = draft.edits(&section)?;
        // Projected photos are laid out in rectified paper space. Their final photo composite does not paginate.
        let background = if draft.paper.as_ref().is_some_and(|p| p.projection.is_some()) {
            None
        } else {
            draft.background()?
        };
        let req = self.request(draft, section, background, edits)?;
        Ok(u32::try_from(handwriting_core::render::count_pages(
            &req, cancel,
        )?)?)
    }

    fn fine_request(&mut self, draft: &Snapshot<'_>, section: Section) -> Result<RenderRequest> {
        let (_, edits) = draft.edits(&section)?;
        let projected = draft.paper.as_ref().is_some_and(|p| p.projection.is_some());
        let background = if projected { None } else { draft.background()? };
        let mut req = self.request(draft, section, background, edits)?;
        req.params.fine_edit = true;
        Ok(req)
    }
    pub fn review_baselines(
        &mut self,
        draft: &Snapshot<'_>,
        section: Section,
        page: usize,
        cancel: &Cancellation,
    ) -> Result<crate::review::PageSample> {
        let number = section.number;
        let source_revision = section.version;
        let req = self.fine_request(draft, section)?;
        let (_, glyphs) = fine_edit::inspect_page(&req, page, cancel)
            .map_err(|error| draft.page_error(number, error))?;
        let edits = req
            .params
            .fine_edits
            .as_ref()
            .map(|v| {
                v.glyphs
                    .iter()
                    .map(|e| (e.id, e))
                    .collect::<HashMap<_, _>>()
            })
            .unwrap_or_default();
        let stride = glyphs.len().div_ceil(384).max(1);
        // Bind page membership to the immutable section text and all layout units, not just the measurement sample.
        use sha2::{Digest, Sha256};
        let mut membership = Sha256::new();
        membership.update(source_revision.to_le_bytes());
        for glyph in &glyphs {
            membership.update(glyph.id.to_le_bytes());
            membership.update(
                glyph
                    .source_utf16
                    .unwrap_or([u32::MAX; 2])
                    .map(u32::to_le_bytes)
                    .concat(),
            );
        }
        let baselines = glyphs
            .iter()
            .filter(|g| g.illustration.is_none())
            .step_by(stride)
            .map(|g| {
                let dy = f64::from(g.baseline - g.bounds[1]) - f64::from(g.bounds[3]) / 2.;
                crate::review::photo_point(
                    draft,
                    glyph_point(g, edits.get(&g.id).copied(), [0., dy]),
                )
            })
            .collect();
        let mut text = Vec::new();
        let mut details = HashMap::<u32, Vec<&fine_edit::GlyphBounds>>::new();
        for g in &glyphs {
            if let Some(parent) = g.illustration
                && parent != g.id
                && !edits.get(&g.id).is_some_and(|e| e.hides_ink())
            {
                details.entry(parent).or_default().push(g);
            }
        }
        let mut drawings = Vec::new();
        let mut drawing_count = 0;
        let mut table = None;
        let mut table_candidates = Vec::new();
        for g in &glyphs {
            let edit = edits.get(&g.id).copied();
            let kind = drawing_kind(g);
            let layout_offset = drawing_count;
            drawing_count += usize::from(kind.is_some());
            if !g.is_text {
                table = None;
            }
            if !(g.is_text || g.is_grid_table || kind.is_some())
                || edit.is_some_and(|v| v.hides_ink())
            {
                continue;
            }
            let hw = f64::from(g.bounds[2]) / 2.;
            let hh = f64::from(g.bounds[3]) / 2.;
            let paper_corners =
                [[-hw, -hh], [hw, -hh], [hw, hh], [-hw, hh]].map(|uv| glyph_point(g, edit, uv));
            let corners = paper_corners.map(|p| crate::review::photo_point(draft, p));
            let bounds = crate::review::Bounds::from_corners(corners);
            if g.is_grid_table || table.is_some() {
                let inset = f64::from(fine_edit::PAD);
                let (x, y) = ((hw - inset).max(0.), (hh - inset).max(0.));
                let ink = crate::review::Bounds::from_corners(
                    [[-x, -y], [x, -y], [x, y], [-x, y]]
                        .map(|uv| crate::review::photo_point(draft, glyph_point(g, edit, uv))),
                );
                if g.is_grid_table {
                    table = Some((ink, g.baseline, None));
                    continue;
                }
                if let Some((grid, baseline, row)) = &mut table {
                    if g.baseline != *baseline && g.baseline == *row.get_or_insert(g.baseline) {
                        if let Some(seam) = grid.caption_seam(ink) {
                            table_candidates.push(seam);
                        }
                    } else {
                        table = None;
                    }
                }
            }
            if let Some(kind) = kind {
                drawings.push(crate::review::Drawing {
                    id: g.id,
                    kind,
                    layout_offset,
                    details: details.get(&g.id).map(|parts| {
                        (
                            parts.len(),
                            detail_corner_gap(draft, g, edit, parts, &edits),
                        )
                    }),
                    paper_corners,
                    photo_corners: corners,
                });
            } else {
                let edge = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
                let width = edge(corners[0], corners[1]) + edge(corners[3], corners[2]);
                let height = edge(corners[0], corners[3]) + edge(corners[1], corners[2]);
                let dy = f64::from(g.baseline - g.bounds[1]) - hh;
                let baseline = glyph_point(g, edit, [0., dy])[1];
                let top = glyph_point(g, edit, [0., -hh]);
                let bottom = glyph_point(g, edit, [0., hh]);
                text.push(crate::review::TextSample {
                    source_baseline: g.baseline,
                    bounds,
                    baseline,
                    paper_vertical_scale: edge(top, bottom) / g.bounds[3] as f32,
                    stretch: (width / height) / (hw / hh) as f32,
                });
            }
        }
        Ok(crate::review::PageSample {
            table_candidates,
            text,
            drawings,
            baselines,
            content_sha256: format!("{:x}", membership.finalize()),
        })
    }

    pub fn layout(
        &mut self,
        draft: &Snapshot<'_>,
        section: Section,
        input: &crate::Preview,
        cancel: &Cancellation,
    ) -> Result<Value> {
        let limit = input.limit.unwrap_or(12);
        ensure!((1..=32).contains(&limit), "limit must be 1..32");
        let offset = input.offset.unwrap_or(0);
        let page = input.page.unwrap_or(1);
        let number = section.number;
        let req = self.fine_request(draft, section)?;
        let (_, mut bounds) = fine_edit::inspect_page(&req, page, cancel)
            .map_err(|error| draft.page_error(number, error))?;
        if input.drawings_only == Some(true) {
            bounds.retain(|g| drawing_kind(g).is_some());
        }
        if input.illustrations_only == Some(true) {
            bounds.retain(|g| g.illustration.is_some());
        }
        let edits = req
            .params
            .fine_edits
            .as_ref()
            .map(|v| {
                v.glyphs
                    .iter()
                    .map(|e| (e.id, e))
                    .collect::<HashMap<_, _>>()
            })
            .unwrap_or_default();
        let center = |g: &fine_edit::GlyphBounds| {
            crate::review::photo_point(draft, glyph_point(g, edits.get(&g.id).copied(), [0., 0.]))
        };
        if let Some(poly) = &input.region {
            ensure!(
                (3..=32).contains(&poly.len()),
                "Use 3..32 vertices in image pixels"
            );
            bounds.retain(|g| crate::review::contains(poly, center(g)));
        }
        let utf16: Vec<_> = req.text.encode_utf16().collect();
        let rows: Vec<_> = bounds
            .iter()
            .skip(offset)
            .take(limit)
            .map(|g| {
                let mut row = json!({"id":g.id,"bounds":g.bounds});
                if input.region.is_some() {
                    row["selected_center"] = json!(center(g));
                }
                if let Some(kind) = drawing_kind(g) {
                    row["kind"] = json!(kind);
                }
                if let Some(parent) = g.illustration {
                    row["kind"] = json!(if parent == g.id {
                        "illustration"
                    } else {
                        "illustration_detail"
                    });
                    row["illustration_id"] = json!(parent);
                }
                if let Some(map) = draft.paper.as_ref().and_then(|p| p.projection.as_ref()) {
                    let [x, y, w, h] = g.bounds;
                    let project = |x: i32, y: i32| {
                        map.photo_point(x as f32, y as f32)
                            .map(|n| n.round() as i32)
                    };
                    row["photo_quad"] = json!([
                        project(x, y),
                        project(x + w, y),
                        project(x + w, y + h),
                        project(x, y + h)
                    ]);
                    if g.illustration.is_none() {
                        row["photo_baseline"] =
                            json!([project(x, g.baseline), project(x + w, g.baseline)]);
                    }
                }
                if let Some(chars) = glyph_source(&utf16, g) {
                    row["text"] = json!(
                        String::from_utf16_lossy(chars)
                            .chars()
                            .take(24)
                            .collect::<String>()
                    );
                }
                if let Some(edit) = req
                    .params
                    .fine_edits
                    .as_ref()
                    .and_then(|v| v.glyphs.iter().find(|e| e.id == g.id))
                {
                    row["adjustment"] = json!(edit);
                    let w = f64::from(g.bounds[2]) / 2.;
                    let h = f64::from(g.bounds[3]) / 2.;
                    row["current_photo_quad"] =
                        json!([[-w, -h], [w, -h], [w, h], [-w, h]].map(|uv| {
                            crate::review::photo_point(draft, glyph_point(g, Some(edit), uv))
                        }));
                }
                row
            })
            .collect();
        Ok(
            json!({"draft_id":draft.id,"revision":draft.revision,"section":number,"page":page,
            "glyphs":rows,"total":bounds.len(),"next_offset":offset.checked_add(limit).filter(|n|*n<bounds.len())}),
        )
    }
    pub fn export(
        &mut self,
        writer: &mut crate::storage::BudgetWriter<'_>,
        draft: &Snapshot<'_>,
        sections: Vec<Section>,
        (format, finish): (Format, Option<export_blur::Finish>),
        cancel: &Cancellation,
        mut on_page: impl FnMut(usize, u32, usize, &image::RgbaImage),
    ) -> Result<usize> {
        let mut count = 0;
        let mut background = draft.background()?;
        let camera = draft.camera(background.as_deref())?;
        let photo = Self::photo(draft, &mut background)?;
        let render_sections = |emit: &mut PageSink<'_>| -> Result<()> {
            for section in sections {
                cancel.check()?;
                let (_, edits) = draft.edits(&section)?;
                let number = section.number;
                let mut request = self.request(draft, section, background.take(), edits)?;
                request.params.pdf_save = matches!(format, Format::Pdf);
                request.limits.max_pages -= count;
                Self::render_pages(
                    &request,
                    photo.as_ref(),
                    cancel,
                    usize::MAX,
                    |index, page| {
                        emit(count, &page)?;
                        count += 1;
                        on_page(count, number, index + 1, &page);
                        Ok(())
                    },
                )?;
                background = request.background.take();
            }
            cancel.check()?;
            Ok(())
        };
        match format {
            Format::Pdf => {
                let mut pdf = export::PdfExport::lossless();
                render_sections(&mut |_, page| pdf.add(page))?;
                writer.write_all(&pdf.finish_with_camera(&camera))?;
            }
            Format::Zip => {
                let mut zip = export::ZipExport::new(writer);
                render_sections(&mut |i, page| {
                    if let Some(finish) = finish {
                        let finished = finish.apply(page, cancel)?;
                        zip.add_with_camera(i, &finished, &camera)
                    } else {
                        zip.add_with_camera(i, page, &camera)
                    }
                })?;
                zip.finish()?;
            }
        };
        cancel.check()?;
        Ok(count)
    }
}
