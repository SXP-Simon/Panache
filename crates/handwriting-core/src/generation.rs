//! 2026-10-31：共享渲染与导出编排；路径、任务提交和失败清理由平台入口管理。
use crate::{
    Cancellation, Error, RenderRequest, Result, export, fine_edit,
    render::{self, PageInk},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use std::io::{Seek, Write};

pub trait WriteSeek: Write + Seek {}
impl<T: Write + Seek> WriteSeek for T {}

pub enum Output<'a> {
    Preview(&'a mut dyn FnMut(usize, Vec<u8>) -> Result<()>),
    InkLayers(&'a mut dyn FnMut(usize, EncodedInkPage) -> Result<()>),
    Pdf(&'a mut dyn Write),
    Zip(&'a mut dyn WriteSeek),
    WriterStudio(&'a mut dyn Write),
}

/// Rust callers constructing legacy page packets can set `camera_exif: None`.
#[derive(serde::Serialize)]
pub struct EncodedInkPage {
    pub paper: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub camera_exif: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ink: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fine: Option<fine_edit::EncodedFinePage>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Rendering,
    PageReady(usize),
    Exporting,
}

/// 2026-10-31：每页编码后报告真实页数，结束前后检查取消，不推算总完成百分比。
pub fn generate(
    request: &RenderRequest,
    cancel: &Cancellation,
    output: Output<'_>,
    mut progress: impl FnMut(Event) -> Result<()>,
) -> Result<()> {
    cancel.check()?;
    progress(Event::Rendering)?;
    cancel.check()?;
    if let Output::WriterStudio(writer) = output {
        let options = request
            .params
            .writerstudio
            .ok_or_else(|| Error::new("invalid_parameter", "缺少写字机参数"))?;
        let book = if request.params.plotter_calibration {
            if options.page.is_some_and(|p| p != 1) {
                return Err(Error::new("invalid_parameter", "硬件标定样张仅包含第 1 页"));
            }
            let (pw, ph) = match (request.params.width, request.params.height) {
                (Some(w), Some(h)) => (w, h),
                _ => {
                    if let Some(bg) = &request.background {
                        image::ImageReader::new(std::io::Cursor::new(bg))
                            .with_guessed_format()
                            .ok()
                            .and_then(|r| r.into_dimensions().ok())
                            .unwrap_or((
                                request.params.width.unwrap_or(2481),
                                request.params.height.unwrap_or(3507),
                            ))
                    } else {
                        (
                            request.params.width.unwrap_or(2481),
                            request.params.height.unwrap_or(3507),
                        )
                    }
                }
            };
            let height_mm =
                (options.width_mm * f64::from(ph.max(1)) / f64::from(pw.max(1)) * 10_000.0).round()
                    / 10_000.0;
            let book =
                crate::writerstudio::calibration_book(crate::writerstudio::CalibrationSpec {
                    width_mm: options.width_mm,
                    height_mm,
                    pen_mm: options.pen_mm,
                })?;
            progress(Event::PageReady(1))?;
            book
        } else {
            crate::writerstudio::generate(request, options, cancel, |n| {
                progress(Event::PageReady(n))
            })?
        };
        progress(Event::Exporting)?;
        match request.params.plotter_format {
            crate::writerstudio::PlotterFormat::Wsproj => book.write(writer, cancel)?,
            crate::writerstudio::PlotterFormat::Svg => book.write_svg_with_grouping(
                0,
                request.params.plotter_svg_grouping,
                writer,
                cancel,
            )?,
            crate::writerstudio::PlotterFormat::Json => book.write_plotter_json_with_max_segment(
                request.params.plotter_max_segment_mm,
                writer,
                cancel,
            )?,
            crate::writerstudio::PlotterFormat::Gcode => {
                book.write_gcode(0, &request.params.plotter_gcode, writer, cancel)?
            }
            crate::writerstudio::PlotterFormat::Hpgl => {
                book.write_hpgl(0, &request.params.plotter_hpgl, writer, cancel)?
            }
        }
        return cancel.check();
    }
    let mut cameras = Vec::with_capacity(1 + request.extra_backgrounds.len());
    cameras.push(export::CameraMetadata::from_paper(
        request.background.as_deref(),
        &request.params.camera,
    )?);
    if request.params.width.is_none() && request.params.height.is_none() {
        for extra in &request.extra_backgrounds {
            cameras.push(export::CameraMetadata::from_paper(
                Some(extra.as_slice()),
                &request.params.camera,
            )?);
        }
    }
    let camera_for = |index: usize| &cameras[index % cameras.len()];
    let finish_png = |image: image::RgbaImage| match request.params.png_finish {
        Some(finish) if finish.active() => finish.apply(&image, cancel),
        _ => Ok(image),
    };
    let target = request.params.preview_page;
    let stop_after = target.unwrap_or(usize::MAX);
    match output {
        Output::WriterStudio(_) => unreachable!(),
        Output::Preview(emit) => {
            render::render_until_page(request, cancel, stop_after, |index, image| {
                if target.is_some_and(|page| page != index + 1) {
                    return Ok(());
                }
                cancel.check()?;
                let bytes = camera_for(index).png(&finish_png(image)?)?;
                cancel.check()?;
                emit(if target.is_some() { 0 } else { index }, bytes)?;
                progress(Event::PageReady(index + 1))?;
                cancel.check()
            })?;
        }
        Output::InkLayers(emit) => {
            let keys = request
                .params
                .fine_edit
                .then(|| fine_edit::draft_keys(&request.text, &request.params));
            crate::render::render_pages(request, cancel, stop_after, |index, paper, alpha| {
                if target.is_some_and(|page| page != index + 1) {
                    return Ok(());
                }
                let alpha = alpha.ok_or_else(|| Error::new("invalid_parameter", "ink_layers"))?;
                cancel.check()?;
                let paper = STANDARD.encode(export::png(&paper)?);
                cancel.check()?;
                let (ink, fine) =
                    match alpha {
                        PageInk::Flat(alpha) => (
                            Some(STANDARD.encode(export::png(
                                &crate::ink_effects::transparent_mask(&alpha),
                            )?)),
                            None,
                        ),
                        PageInk::Fine(tiles) => (
                            None,
                            Some(fine_edit::encode(
                                keys.as_ref().expect("fine pages require fine edit mode"),
                                &tiles,
                                cancel,
                            )?),
                        ),
                    };
                let camera = camera_for(index);
                emit(
                    if target.is_some() { 0 } else { index },
                    EncodedInkPage {
                        paper,
                        ink,
                        fine,
                        camera_exif: (!camera.exif().is_empty())
                            .then(|| STANDARD.encode(camera.exif())),
                    },
                )?;
                progress(Event::PageReady(index + 1))?;
                cancel.check()
            })?;
        }
        Output::Pdf(writer) => {
            let mut pdf = if request.params.ink_layers || request.params.fine_edit {
                export::PdfExport::lossless()
            } else {
                export::PdfExport::new()
            };
            render::render_output(request, cancel, usize::MAX, None, false, |index, image| {
                cancel.check()?;
                pdf.add(&image)?;
                progress(Event::PageReady(index + 1))?;
                cancel.check()
            })?;
            progress(Event::Exporting)?;
            cancel.check()?;
            writer
                .write_all(&pdf.finish_with_camera(&cameras[0]))
                .map_err(|e| Error::new("storage_failed", e.to_string()))?;
        }
        Output::Zip(writer) => {
            let mut zip = export::ZipExport::new(writer);
            render::render(request, cancel, |index, image| {
                cancel.check()?;
                zip.add_with_camera(index, &finish_png(image)?, camera_for(index))?;
                progress(Event::PageReady(index + 1))?;
                cancel.check()
            })?;
            progress(Event::Exporting)?;
            cancel.check()?;
            zip.finish()?;
        }
    }
    cancel.check()
}
