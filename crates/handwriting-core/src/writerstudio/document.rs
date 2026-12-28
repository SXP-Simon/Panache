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

pub struct Book {
    pub(super) options: Options,
    pub(super) pages: Vec<Project>,
    budget: Budget,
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
        if self.options.page.is_some() || self.options != other.options {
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
                        page_meta: page.page_meta.clone(),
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
}
