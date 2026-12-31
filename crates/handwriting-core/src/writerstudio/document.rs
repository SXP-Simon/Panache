//! A document is rendered once, in paper coordinates. Only the selected pages
//! are converted. Keep the image of at most one page and bound the vector data.
use super::{Compensation, Pen, Project, Stroke, invalid};
use crate::{Cancellation, Error, RenderRequest, Result, render};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::borrow::Cow;
use std::io::{self, Write};

pub(super) const MAX_FILE: usize = 24 * 1024 * 1024;
const MAX_PAGES: usize = 200;

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "local-fonts", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    #[default]
    Hybrid,
    Centerline,
}

fn default_pen() -> f64 {
    Pen::default().diameter_mm
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Options {
    pub width_mm: f64,
    #[serde(default = "default_pen")]
    pub pen_mm: f64,
    #[serde(default)]
    pub compensation: Compensation,
    #[serde(default)]
    pub mode: Mode,
    /// Expand pinpoint open dot strokes into a subtle tilted rolling micro-orbit
    /// for rollerball/gel/technical pens across all export formats.
    #[serde(default)]
    pub dot_dab: bool,
    /// One-based. None means all pages, including for a one-page document.
    pub page: Option<usize>,
}

impl Options {
    pub fn pen(self) -> Pen {
        Pen {
            diameter_mm: self.pen_mm,
            compensation: self.compensation,
        }
    }

    pub fn validate(self) -> Result<()> {
        if !(10.0..=1000.).contains(&self.width_mm)
            || self.page.is_some_and(|p| !(1..=MAX_PAGES).contains(&p))
        {
            return Err(Error::new(
                "invalid_parameter",
                "写字机纸宽须为 10 到 1000 毫米，页码从 1 开始且不超过 200",
            ));
        }
        self.pen()
            .validate()
            .map_err(|e| Error::new("invalid_parameter", e.message))
    }
}

/// 1-based inclusive stroke-range selection used for mid-page plot resume.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StrokeRange {
    /// 1-based inclusive start stroke index (`>= 1`).
    pub start: usize,
    /// Optional 1-based inclusive end stroke index (`>= start`); `None` selects through the last stroke.
    pub end: Option<usize>,
}

/// Recorded metadata for a page sliced with [`Book::slice_page_strokes`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct StrokeRangeSummary {
    pub start: usize,
    pub end: usize,
    pub selected_strokes: usize,
    pub total_strokes: usize,
    pub color_grouped: bool,
}

impl StrokeRange {
    /// Parse `START..`, `START..END`, `START..=END`, `..END`, or `..=END` with 1-based inclusive indices.
    pub fn parse(raw: &str) -> std::result::Result<Self, String> {
        let Some((lhs, rhs_raw)) = raw.split_once("..") else {
            return Err(format!(
                "--stroke-range 须使用 START..、START..END、START..=END 或 ..END 格式，收到: {raw}"
            ));
        };
        let rhs = match rhs_raw.strip_prefix('=') {
            Some("") => {
                return Err("--stroke-range 使用 ..= 时必须指定结束笔画序号".to_owned());
            }
            Some(rest) => rest,
            None => rhs_raw,
        };
        if lhs.is_empty() && rhs.is_empty() {
            return Err(
                "--stroke-range 至少须指定起始或结束笔画序号（如 451..、100..300 或 ..100）"
                    .to_owned(),
            );
        }
        let parse_idx = |part: &str, label: &str| -> std::result::Result<usize, String> {
            if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
                return Err(format!(
                    "--stroke-range {label}须为正整数（不含空白或符号），实际收到: {part}"
                ));
            }
            let val = part
                .parse::<usize>()
                .map_err(|_| format!("--stroke-range {label}超出有效整数范围: {part}"))?;
            if val == 0 {
                return Err("--stroke-range 笔画序号须从 1 开始".to_owned());
            }
            Ok(val)
        };
        let start = if lhs.is_empty() {
            1
        } else {
            parse_idx(lhs, "起始序号")?
        };
        let end = if rhs.is_empty() {
            None
        } else {
            let e = parse_idx(rhs, "结束序号")?;
            if e < start {
                return Err(format!(
                    "--stroke-range 结束序号（{e}）不能小于起始序号（{start}）"
                ));
            }
            Some(e)
        };
        Ok(Self { start, end })
    }
}

pub struct Book {
    pub(super) options: Options,
    pub(super) pages: Vec<Project>,
    budget: Budget,
}

#[cfg(test)]
impl Book {
    pub(super) fn from_test_project(page: Project, options: Options) -> Self {
        let budget = Budget {
            points: page.strokes.iter().map(|s| s.pts.len()).sum(),
            strokes: page.strokes.len(),
        };
        Self {
            options,
            pages: vec![page],
            budget,
        }
    }
}

#[derive(Default, Clone, Copy)]
struct Budget {
    points: usize,
    strokes: usize,
}

impl Budget {
    fn combine(self, extra: Self, pages: usize) -> Result<Self> {
        let total = Self {
            points: self.points + extra.points,
            strokes: self.strokes + extra.strokes,
        };
        if total.points > 800_000 || total.strokes > 60_000 || pages > MAX_PAGES {
            return Err(super::over_limit("整稿路径过多，请改为单页导出或关闭补偿"));
        }
        Ok(total)
    }
}

pub fn generate(
    request: &RenderRequest,
    options: Options,
    cancel: &Cancellation,
    mut on_page: impl FnMut(usize) -> Result<()>,
) -> Result<Book> {
    options.validate()?;
    if request.params.preview || request.params.pdf_save || request.params.preview_page.is_some() {
        return Err(invalid("写字机需要使用完整稿件的排版"));
    }
    let mut pages = Vec::new();
    let mut budget = Budget::default();
    let selected = options.page.map_or(0..usize::MAX, |n| n - 1..n);
    render::render_with_paths(
        request,
        cancel,
        selected,
        None,
        true,
        Some(options.mode),
        |index, ink, paths| {
            let number = index + 1;
            let (trace_peak, faint_peak) =
                render::plotter::trace_peaks(&request.params, paths.thinnest_script);
            let scale = options.width_mm / f64::from(ink.width().max(1));
            let block_gap_mm = (0.35 * f64::from(request.params.font_size) * scale).max(2.4);
            let mut known_pens = vec![[
                request.params.fill[0],
                request.params.fill[1],
                request.params.fill[2],
            ]];
            if let Some(edits) = &request.params.fine_edits {
                for edit in &edits.glyphs {
                    if let Some(c) = edit.color
                        && !known_pens.contains(&c)
                    {
                        known_pens.push(c);
                    }
                }
            }
            let mut project = super::trace_page(
                &ink,
                options.width_mm,
                options.pen(),
                paths,
                trace_peak,
                faint_peak,
                Some(block_gap_mm),
                &known_pens,
                cancel,
            )
            .map_err(|e| Error::new(e.code, format!("第 {number} 页：{}", e.message)))?;
            project.page_meta = Some(super::page::page_meta(
                &request.params,
                ink.dimensions(),
                project.width_mm,
                project.height_mm,
            ));
            if options.dot_dab {
                project.expand_dot_dabs(options.pen_mm, scale)?;
            }
            budget = budget.combine(
                Budget {
                    points: project.strokes.iter().map(|s| s.pts.len()).sum(),
                    strokes: project.stroke_count(),
                },
                pages.len() + 1,
            )?;
            pages.push(project);
            on_page(pages.len())?;
            cancel.check()
        },
    )?;
    if pages.is_empty() {
        return Err(Error::new(
            "writerstudio_page",
            "指定的页面不存在，请核对预览页码",
        ));
    }
    Ok(Book {
        options,
        pages,
        budget,
    })
}

/// Wrap a deterministic hardware calibration sheet as a single-page `Book`
/// so callers reuse the same `.wsproj`/`.svg`/`.plotter.json`/`.gcode`/`.hpgl` writers.
pub fn calibration_book(spec: super::CalibrationSpec) -> Result<Book> {
    let project = super::calibration_project(spec)?;
    let budget = Budget {
        points: project.strokes.iter().map(|s| s.pts.len()).sum(),
        strokes: project.stroke_count(),
    };
    let options = Options {
        width_mm: super::round_mm(spec.width_mm),
        pen_mm: super::round_mm(spec.pen_mm),
        compensation: Compensation::Off,
        mode: Mode::Hybrid,
        dot_dab: false,
        page: Some(1),
    };
    Ok(Book {
        options,
        pages: vec![project],
        budget,
    })
}

#[derive(Serialize)]
struct Object<'a> {
    name: Cow<'static, str>,
    source: serde_json::Value,
    strokes: &'a [Stroke],
    transform: [i32; 6],
    visible: bool,
    locked: bool,
}

#[derive(Serialize)]
struct Sheet<'a> {
    page: serde_json::Value,
    objects: Vec<Object<'a>>,
}

fn sheet(project: &Project) -> Sheet<'_> {
    let mut page = json!({"width":project.width_mm,"height":project.height_mm,"margin":0});
    if let Some(meta) = &project.page_meta {
        if let Some(name) = meta.preset_name {
            page["preset_name"] = json!(name);
        }
        page["guide"] = serde_json::to_value(&meta.guide).expect("guide is serializable");
    }
    let objects = if project.blocks.len() <= 1 {
        vec![Object {
            name: Cow::Borrowed("Panache"),
            source: json!({"kind":"static","data":{}}),
            strokes: &project.strokes,
            transform: [1, 0, 0, 1, 0, 0],
            visible: true,
            locked: false,
        }]
    } else {
        let mut offset = 0;
        let mut objects = Vec::with_capacity(project.blocks.len());
        for &len in &project.blocks {
            if len == 0 {
                continue;
            }
            let index = objects.len() + 1;
            objects.push(Object {
                name: Cow::Owned(format!("Panache {index}")),
                source: json!({"kind":"static","data":{}}),
                strokes: &project.strokes[offset..offset + len],
                transform: [1, 0, 0, 1, 0, 0],
                visible: true,
                locked: false,
            });
            offset += len;
        }
        objects
    };
    Sheet { page, objects }
}

#[derive(Serialize)]
struct File<T> {
    format: &'static str,
    version: u8,
    doc: T,
    #[serde(skip_serializing_if = "Option::is_none")]
    metadata: Option<serde_json::Value>,
}

fn file<T>(doc: T, metadata: Option<serde_json::Value>) -> File<T> {
    File {
        format: "writerstudio-project",
        version: 1,
        doc,
        metadata,
    }
}

pub(super) fn single(project: &Project, writer: impl Write) -> serde_json::Result<()> {
    serde_json::to_writer(writer, &file(sheet(project), None))
}

#[derive(Serialize)]
struct NamedPage<'a> {
    id: String,
    name: String,
    #[serde(flatten)]
    sheet: Sheet<'a>,
}

#[derive(Serialize)]
struct Pages<'a> {
    pages: Vec<NamedPage<'a>>,
    current_page_index: usize,
}

impl Book {
    /// Join complete sections with identical export settings. Output page
    /// numbers are continuous, even when each section began at page one.
    /// A rejected section leaves the original book unchanged.
    pub fn append(&mut self, other: Self) -> Result<()> {
        if self.options.page.is_some()
            || self.options != other.options
            || self.pages.iter().any(|p| p.stroke_range().is_some())
            || other.pages.iter().any(|p| p.stroke_range().is_some())
        {
            return Err(invalid("仅可合并导出设置相同的完整章节"));
        }
        self.budget = self
            .budget
            .combine(other.budget, self.pages.len() + other.pages.len())?;
        self.pages.extend(other.pages);
        Ok(())
    }

    pub fn pages(&self) -> &[Project] {
        &self.pages
    }

    /// Slice one page to a 1-based inclusive stroke range for mid-page plot resume.
    /// When `color_grouped` is true, indices follow `PauseOnColor` / HP-GL carousel
    /// execution order while retaining the full-page distinct pen palette in `PageMeta`.
    pub fn slice_page_strokes(
        &mut self,
        page_index: usize,
        range: StrokeRange,
        color_grouped: bool,
    ) -> Result<StrokeRangeSummary> {
        if range.start == 0 || range.end.is_some_and(|e| e < range.start) {
            return Err(Error::new(
                "invalid_parameter",
                "笔画范围须满足 1 <= start <= end",
            ));
        }
        let page_no = self.options.page.unwrap_or(page_index + 1);
        let page = self
            .pages
            .get_mut(page_index)
            .ok_or_else(|| Error::new("writerstudio_page", "指定的页面不存在，请核对预览页码"))?;
        if page.stroke_range().is_some() {
            return Err(Error::new(
                "invalid_parameter",
                "同一页面已应用过笔画范围切片，不能重复切片",
            ));
        }
        let mut full_palette: Vec<[u8; 3]> = page
            .page_meta
            .as_ref()
            .map(|m| m.pen_palette.clone())
            .unwrap_or_default();
        for s in &page.strokes {
            if s.pts.len() >= 2 && !full_palette.contains(&s.color) {
                full_palette.push(s.color);
            }
        }
        let has_degenerate = page.strokes.iter().any(|s| s.pts.len() < 2);
        let reordered = color_grouped && (full_palette.len() > 1 || has_degenerate);
        let order: Vec<usize> = if reordered {
            super::gcode::stroke_order(&page.strokes, super::MultiPenMode::PauseOnColor)
        } else {
            (0..page.strokes.len()).collect()
        };
        let total = order.len();
        if total == 0 {
            return Err(Error::new(
                "invalid_parameter",
                format!("第 {page_no} 页没有任何可导出的笔画，无法应用 --stroke-range"),
            ));
        }
        if range.start > total {
            return Err(Error::new(
                "invalid_parameter",
                format!(
                    "第 {page_no} 页共有 {total} 笔，--stroke-range 起始序号 {} 超出范围（1..={total}）",
                    range.start
                ),
            ));
        }
        if let Some(end) = range.end
            && end > total
        {
            return Err(Error::new(
                "invalid_parameter",
                format!(
                    "第 {page_no} 页共有 {total} 笔，--stroke-range 结束序号 {end} 超出范围（1..={total}）"
                ),
            ));
        }
        let s0 = range.start - 1;
        let end_1 = range.end.unwrap_or(total);
        let s1 = end_1;
        let selected = s1 - s0;
        if reordered {
            page.strokes = order[s0..s1]
                .iter()
                .map(|&idx| page.strokes[idx].clone())
                .collect();
            page.blocks = vec![selected];
        } else {
            let new_blocks = if page.blocks.len() <= 1 {
                vec![selected]
            } else {
                let mut offset = 0usize;
                let mut blocks = Vec::with_capacity(page.blocks.len());
                for &len in &page.blocks {
                    if len == 0 {
                        continue;
                    }
                    let b_end = offset.saturating_add(len).min(page.strokes.len());
                    let lo = offset.max(s0);
                    let hi = b_end.min(s1);
                    if hi > lo {
                        blocks.push(hi - lo);
                    }
                    offset = b_end;
                }
                if offset < page.strokes.len() {
                    let lo = offset.max(s0);
                    let hi = page.strokes.len().min(s1);
                    if hi > lo {
                        blocks.push(hi - lo);
                    }
                }
                blocks
            };
            page.strokes = page.strokes[s0..s1].to_vec();
            page.blocks = new_blocks;
        }
        let summary = StrokeRangeSummary {
            start: range.start,
            end: end_1,
            selected_strokes: selected,
            total_strokes: total,
            color_grouped,
        };
        let meta = page
            .page_meta
            .get_or_insert_with(|| super::page::blank_meta(page.width_mm, page.height_mm));
        meta.pen_palette = full_palette;
        meta.stroke_range = Some(summary);
        self.budget = Budget {
            points: self
                .pages
                .iter()
                .flat_map(|p| &p.strokes)
                .map(|s| s.pts.len())
                .sum(),
            strokes: self.pages.iter().map(|p| p.stroke_count()).sum(),
        };
        Ok(summary)
    }

    /// Split one page into single-page `Book` layers grouped by distinct pen color
    /// in first-appearance order, preserving block boundaries, page metadata, and stroke order.
    pub fn split_page_by_pen(&self, page_index: usize) -> Result<Vec<(usize, String, Self)>> {
        let page = self
            .pages
            .get(page_index)
            .ok_or_else(|| Error::new("writerstudio_page", "指定的页面不存在，请核对预览页码"))?;
        let mut colors: Vec<[u8; 3]> = Vec::new();
        for s in &page.strokes {
            if !colors.contains(&s.color) {
                colors.push(s.color);
            }
        }
        let slices: Vec<&[super::Stroke]> = if page.blocks.len() <= 1 {
            if page.strokes.is_empty() {
                Vec::new()
            } else {
                vec![page.strokes.as_slice()]
            }
        } else {
            let mut offset = 0;
            let mut out = Vec::with_capacity(page.blocks.len());
            for &len in &page.blocks {
                if len == 0 {
                    continue;
                }
                out.push(&page.strokes[offset..offset + len]);
                offset += len;
            }
            out
        };
        let mut layers = Vec::with_capacity(colors.len());
        for (idx, color) in colors.into_iter().enumerate() {
            let mut strokes = Vec::new();
            let mut blocks = Vec::new();
            for slice in &slices {
                let before = strokes.len();
                strokes.extend(slice.iter().filter(|s| s.color == color).cloned());
                let added = strokes.len() - before;
                if added > 0 {
                    blocks.push(added);
                }
            }
            if strokes.is_empty() {
                continue;
            }
            let budget = Budget {
                points: strokes.iter().map(|s| s.pts.len()).sum(),
                strokes: strokes.len(),
            };
            let [r, g, b] = color;
            let layer_meta = page.page_meta.clone().map(|mut m| {
                m.stroke_range = None;
                m
            });
            layers.push((
                idx + 1,
                format!("#{r:02x}{g:02x}{b:02x}"),
                Self {
                    options: self.options,
                    pages: vec![Project {
                        width_mm: page.width_mm,
                        height_mm: page.height_mm,
                        strokes,
                        blocks,
                        page_meta: layer_meta,
                    }],
                    budget,
                },
            ));
        }
        Ok(layers)
    }

    fn metadata(&self) -> serde_json::Value {
        let options = self.options;
        let stats: Vec<_> = self
            .pages
            .iter()
            .enumerate()
            .map(|(index, p)| {
                json!({
                    "page": options.page.unwrap_or(index + 1),
                    "stroke_kinds": p.strokes.iter().map(|s| s.kind.code()).collect::<String>(),
                    "native_strokes": p.native_strokes(),
                    "extra_strokes": p.extra_strokes(),
                    "pen_down_mm": p.travel_mm(),
                    "strokes": p.stroke_count()
                })
            })
            .collect();
        json!({
            "panache": {
                "mode": options.mode,
                "pen_mm": options.pen_mm,
                "compensation": options.compensation,
                "pages": stats
            }
        })
    }

    /// No machine calibration, serial settings, font paths or original text.
    pub fn write(&self, writer: impl Write, cancel: &Cancellation) -> Result<()> {
        cancel.check()?;
        let mut output = io::BufWriter::new(Bounded {
            writer,
            remaining: MAX_FILE,
            cancel,
        });
        let metadata = Some(self.metadata());
        let result = if let [one] = self.pages.as_slice() {
            serde_json::to_writer(&mut output, &file(sheet(one), metadata))
        } else {
            let pages = self
                .pages
                .iter()
                .enumerate()
                .map(|(i, p)| NamedPage {
                    id: format!("panache-{}", i + 1),
                    name: format!("Panache {}", i + 1),
                    sheet: sheet(p),
                })
                .collect();
            serde_json::to_writer(
                &mut output,
                &file(
                    Pages {
                        pages,
                        current_page_index: 0,
                    },
                    metadata,
                ),
            )
        };
        let result = result.map_err(io::Error::from).and_then(|_| output.flush());
        cancel.check()?;
        result.map_err(|e| match e.kind() {
            io::ErrorKind::FileTooLarge => super::over_limit(&e.to_string()),
            _ => Error::new("storage_failed", e.to_string()),
        })
    }

    /// Export one page as a 1:1 physical-millimetre single-line SVG (`SvgGrouping::Blocks`).
    pub fn write_svg(
        &self,
        page_index: usize,
        writer: impl Write,
        cancel: &Cancellation,
    ) -> Result<()> {
        self.write_svg_with_grouping(page_index, super::SvgGrouping::Blocks, writer, cancel)
    }

    /// Export one page as a 1:1 physical-millimetre SVG grouped by block, color, stroke kind,
    /// AxiDraw Layer Control (`%0-guide` + `!pause-pen-*`), or diagnostic `Preview`
    /// (`%0-travel` + `%0-direction`).
    pub fn write_svg_with_grouping(
        &self,
        page_index: usize,
        grouping: super::SvgGrouping,
        writer: impl Write,
        cancel: &Cancellation,
    ) -> Result<()> {
        cancel.check()?;
        let page = self
            .pages
            .get(page_index)
            .ok_or_else(|| Error::new("writerstudio_page", "指定的页面不存在，请核对预览页码"))?;
        let mut output = io::BufWriter::new(Bounded {
            writer,
            remaining: MAX_FILE,
            cancel,
        });
        let result =
            super::svg::write_svg_with_grouping(page, self.options.pen_mm, grouping, &mut output)
                .and_then(|_| output.flush());
        cancel.check()?;
        result.map_err(|e| match e.kind() {
            io::ErrorKind::FileTooLarge => super::over_limit(&e.to_string()),
            _ => Error::new("storage_failed", e.to_string()),
        })
    }

    /// Export all pages in this book as open `panache-plotter` v1 trajectory JSON.
    pub fn write_plotter_json(&self, writer: impl Write, cancel: &Cancellation) -> Result<()> {
        self.write_plotter_json_with_max_segment(None, writer, cancel)
    }

    /// Export all pages as `panache-plotter` v1 JSON with optional uniform arc-length subdivision.
    pub fn write_plotter_json_with_max_segment(
        &self,
        max_segment_mm: Option<f64>,
        writer: impl Write,
        cancel: &Cancellation,
    ) -> Result<()> {
        super::plotter_json::write_book(self, max_segment_mm, writer, cancel)
    }

    /// Export one page as offline deterministic GRBL 1.1 G-code.
    pub fn write_gcode(
        &self,
        page_index: usize,
        config: &super::GcodeConfig,
        writer: impl Write,
        cancel: &Cancellation,
    ) -> Result<()> {
        cancel.check()?;
        config.validate()?;
        let page = self
            .pages
            .get(page_index)
            .ok_or_else(|| Error::new("writerstudio_page", "指定的页面不存在，请核对预览页码"))?;
        super::gcode::check_bounds(page, config)?;
        let mut output = io::BufWriter::new(Bounded {
            writer,
            remaining: MAX_FILE,
            cancel,
        });
        let result = super::gcode::write_gcode(page, self.options.pen_mm, config, &mut output)
            .and_then(|_| output.flush());
        cancel.check()?;
        result.map_err(|e| match e.kind() {
            io::ErrorKind::FileTooLarge => super::over_limit(&e.to_string()),
            _ => Error::new("storage_failed", e.to_string()),
        })
    }

    /// Export one page as offline deterministic HP-GL (40 integer units/mm).
    pub fn write_hpgl(
        &self,
        page_index: usize,
        config: &super::HpglConfig,
        writer: impl Write,
        cancel: &Cancellation,
    ) -> Result<()> {
        cancel.check()?;
        config.validate()?;
        let page = self
            .pages
            .get(page_index)
            .ok_or_else(|| Error::new("writerstudio_page", "指定的页面不存在，请核对预览页码"))?;
        super::hpgl::check_bounds(page, config)?;
        let mut output = io::BufWriter::new(Bounded {
            writer,
            remaining: MAX_FILE,
            cancel,
        });
        let result =
            super::hpgl::write_hpgl(page, config, &mut output).and_then(|_| output.flush());
        cancel.check()?;
        result.map_err(|e| match e.kind() {
            io::ErrorKind::FileTooLarge => super::over_limit(&e.to_string()),
            _ => Error::new("storage_failed", e.to_string()),
        })
    }

    /// Export one page as offline deterministic AutoCAD DXF R12 (`AC1009`, 1:1 mm).
    pub fn write_dxf(
        &self,
        page_index: usize,
        config: &super::DxfConfig,
        writer: impl Write,
        cancel: &Cancellation,
    ) -> Result<()> {
        cancel.check()?;
        config.validate()?;
        let page = self
            .pages
            .get(page_index)
            .ok_or_else(|| Error::new("writerstudio_page", "指定的页面不存在，请核对预览页码"))?;
        super::dxf::check_bounds(page, config)?;
        let mut output = io::BufWriter::new(Bounded {
            writer,
            remaining: MAX_FILE,
            cancel,
        });
        super::dxf::write_dxf(page, config, &mut output, cancel)?;
        output.flush().map_err(|e| match e.kind() {
            io::ErrorKind::FileTooLarge => super::over_limit(&e.to_string()),
            _ => Error::new("storage_failed", e.to_string()),
        })?;
        cancel.check()
    }
}

pub(super) struct Bounded<'a, W> {
    pub(super) writer: W,
    pub(super) remaining: usize,
    pub(super) cancel: &'a Cancellation,
}
impl<W: Write> Write for Bounded<'_, W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.cancel.check().map_err(io::Error::other)?;
        if buf.len() > self.remaining {
            return Err(io::Error::new(
                io::ErrorKind::FileTooLarge,
                "写字机工程超过 24 MiB，请单页导出",
            ));
        }
        let n = self.writer.write(buf)?;
        self.remaining -= n;
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.writer.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multiple_sections_share_one_set_of_geometry_limits() {
        let half = Budget {
            points: 400_000,
            strokes: 30_000,
        };
        let full = half.combine(half, MAX_PAGES).unwrap();
        for (extra, pages) in [
            (
                Budget {
                    points: 1,
                    strokes: 0,
                },
                MAX_PAGES,
            ),
            (
                Budget {
                    points: 0,
                    strokes: 1,
                },
                MAX_PAGES,
            ),
            (Budget::default(), MAX_PAGES + 1),
        ] {
            assert_eq!(
                full.combine(extra, pages).err().unwrap().code,
                "writerstudio_limit"
            );
        }
    }

    #[test]
    fn stroke_range_parse_accepts_valid_and_rejects_malformed() {
        assert_eq!(
            StrokeRange::parse("451..").unwrap(),
            StrokeRange {
                start: 451,
                end: None
            }
        );
        assert_eq!(
            StrokeRange::parse("100..300").unwrap(),
            StrokeRange {
                start: 100,
                end: Some(300)
            }
        );
        assert_eq!(
            StrokeRange::parse("100..=300").unwrap(),
            StrokeRange {
                start: 100,
                end: Some(300)
            }
        );
        assert_eq!(
            StrokeRange::parse("..100").unwrap(),
            StrokeRange {
                start: 1,
                end: Some(100)
            }
        );
        assert_eq!(
            StrokeRange::parse("..=100").unwrap(),
            StrokeRange {
                start: 1,
                end: Some(100)
            }
        );
        assert_eq!(
            StrokeRange::parse("7..7").unwrap(),
            StrokeRange {
                start: 7,
                end: Some(7)
            }
        );
        for bad in [
            "", "42", "..", "10..=", "..=", "0..10", "10..0", "20..10", "-1..5", "+1..5",
            "1..2..3", "10 .. 20", "10.. 20", "abc..def",
        ] {
            assert!(
                StrokeRange::parse(bad).is_err(),
                "expected error for {bad:?}"
            );
        }
    }

    #[test]
    fn slice_page_strokes_intersects_blocks_preserves_palette_and_guards_errors() {
        let mk = |x: f64, color: [u8; 3]| Stroke {
            kind: super::super::Kind::Native,
            pressure: vec![200, 200],
            color,
            is_dot_dab: false,
            pts: vec![[x, 10.0], [x + 5.0, 10.0]],
            closed: false,
            widths: None,
        };
        let black = [0, 0, 0];
        let red = [200, 35, 45];
        let make_book = |page: Option<usize>| Book {
            options: Options {
                width_mm: 148.0,
                pen_mm: 0.35,
                compensation: Compensation::Off,
                mode: Mode::Hybrid,
                dot_dab: false,
                page,
            },
            pages: vec![Project {
                width_mm: 148.0,
                height_mm: 210.0,
                strokes: vec![
                    mk(10.0, black),
                    mk(20.0, red),
                    mk(30.0, black),
                    mk(40.0, red),
                    mk(50.0, black),
                ],
                blocks: vec![2, 3],
                page_meta: None,
            }],
            budget: Budget {
                points: 10,
                strokes: 5,
            },
        };

        // Non-color-grouped slice intersects block ranges cleanly.
        let mut b = make_book(Some(1));
        let summary = b
            .slice_page_strokes(
                0,
                StrokeRange {
                    start: 2,
                    end: Some(4),
                },
                false,
            )
            .unwrap();
        assert_eq!(
            summary,
            StrokeRangeSummary {
                start: 2,
                end: 4,
                selected_strokes: 3,
                total_strokes: 5,
                color_grouped: false,
            }
        );
        assert_eq!(b.pages[0].blocks, vec![1, 2]);
        assert_eq!(b.pages[0].blocks.iter().sum::<usize>(), 3);
        assert_eq!(b.pages[0].strokes.len(), 3);
        assert_eq!(b.budget.strokes, 3);
        assert_eq!(b.budget.points, 6);
        assert_eq!(
            b.slice_page_strokes(
                0,
                StrokeRange {
                    start: 1,
                    end: Some(1)
                },
                false
            )
            .err()
            .unwrap()
            .code,
            "invalid_parameter"
        );
        // Append rejects sliced books.
        let mut full = make_book(None);
        assert!(full.append(make_book(None)).is_ok());
        assert!(full.append(b).is_err());

        // Color-grouped slice orders black (3) then red (2) and preserves full palette.
        let mut cb = make_book(Some(1));
        let cs = cb
            .slice_page_strokes(
                0,
                StrokeRange {
                    start: 4,
                    end: None,
                },
                true,
            )
            .unwrap();
        assert_eq!(cs.selected_strokes, 2);
        assert_eq!(cs.end, 5);
        assert!(cb.pages[0].strokes.iter().all(|s| s.color == red));
        assert_eq!(cb.pages[0].blocks, vec![2]);
        assert_eq!(
            cb.pages[0].page_meta.as_ref().unwrap().pen_palette,
            vec![black, red]
        );
        let layers = cb.split_page_by_pen(0).unwrap();
        assert_eq!(layers.len(), 1);
        let lm = layers[0].2.pages[0].page_meta.as_ref().unwrap();
        assert!(lm.stroke_range.is_none());
        assert_eq!(lm.pen_palette, vec![black, red]);

        // Out-of-range bounds fail with invalid_parameter.
        let mut ob = make_book(Some(1));
        assert_eq!(
            ob.slice_page_strokes(
                0,
                StrokeRange {
                    start: 6,
                    end: None
                },
                false
            )
            .err()
            .unwrap()
            .code,
            "invalid_parameter"
        );
        assert_eq!(
            ob.slice_page_strokes(
                0,
                StrokeRange {
                    start: 1,
                    end: Some(6)
                },
                false
            )
            .err()
            .unwrap()
            .code,
            "invalid_parameter"
        );
    }
}
