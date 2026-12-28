//! Mobile worker lifecycle and publication of completed artifacts.
use super::{Request, Task, fonts, io_error, limits, read};
use handwriting_core::{
    Cancellation, Error, FontBook, Parameters, RenderRequest, Result,
    generation::{self, Event, Output},
};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};

pub(super) fn run(request: Request, worker: &Mutex<Task>) {
    let outcome =
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| generate(request, worker)))
            .unwrap_or_else(|_| Err(Error::new("worker_failed", "引擎任务异常")));
    if let Ok(mut state) = worker.lock() {
        state.running = false;
        match outcome.and_then(|()| state.cancel.check()) {
            Ok(()) => {
                state.task_status = "completed".into();
                state.task_progress = 100;
                state.task_stage = "completed".into();
            }
            Err(error) => {
                state.task_status = if error.code == "cancelled" {
                    "cancelled"
                } else {
                    "failed"
                }
                .into();
                state.task_stage = state.task_status.clone();
                state.error_code = Some(error.code.into());
                state.error_message = Some(error.message);
                state.pages.clear();
                state.result = None;
                let _ = fs::remove_dir_all(&state.directory);
            }
        }
    }
}

fn prepare(request: &Request, cancel: &Cancellation) -> Result<RenderRequest> {
    let mut params = Parameters::from_form(&request.fields)?;
    if !request.fields.contains_key("seed") && !params.fine_edit {
        params.seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(io_error)?
            .as_nanos() as u64;
    }
    let text = match request.fields.get("text") {
        Some(text) => {
            handwriting_core::validate_document(text, &limits())?;
            text.clone()
        }
        None if params.plotter_calibration => String::new(),
        None => return Err(Error::new("invalid_parameter", "缺少 text")),
    };
    let names = fonts(&request.font_dir)?;
    let primary = if let Some(upload) = request.files.get("font_file") {
        FontBook::load_primary(&read(&upload.path)?)?
    } else {
        let name = request.fields.get("font_option").unwrap_or(&names[0]);
        if !names.contains(name) {
            return Err(Error::new("invalid_font", "字体不存在"));
        }
        let path = request.font_dir.join(name);
        let bytes = if name.to_ascii_lowercase().ends_with(".svg") {
            handwriting_core::svg_font::SingleLineSvgFont::read_candidate_bounded(
                &path,
                handwriting_core::svg_font::MAX_BYTES,
            )
            .ok_or_else(|| Error::new("invalid_font", "单线 SVG 字体不可用或超出限制"))?
        } else {
            fs::read(&path).map_err(io_error)?
        };
        FontBook::load_primary(&bytes)?
    };
    let fonts = FontBook::with_primary_request_fallbacks(primary, &text, &params, |name| {
        if name.to_ascii_lowercase().ends_with(".svg") {
            return Ok(None);
        }
        if names.iter().any(|available| available == name) {
            match FontBook::load_primary(&fs::read(request.font_dir.join(name)).map_err(io_error)?)?
            {
                handwriting_core::fonts::PrimaryFont::Outline(font) => Ok(Some(font)),
                handwriting_core::fonts::PrimaryFont::SingleLine(_) => Ok(None),
            }
        } else {
            Ok(None)
        }
    })?;
    cancel.check()?;
    let background = request
        .files
        .get("background_image")
        .map(|upload| read(&upload.path))
        .transpose()?;
    let mut indexed: Vec<(usize, &Path)> = request
        .files
        .iter()
        .filter_map(|(key, upload)| {
            let index = key
                .strip_prefix("background_image_")?
                .parse::<usize>()
                .ok()?;
            (index >= 1).then_some((index, upload.path.as_path()))
        })
        .collect();
    indexed.sort_by_key(|(index, _)| *index);
    if indexed.len() > 15 {
        return Err(Error::new("upload_limit", "轮换底纸数量不能超过 16 张"));
    }
    let mut extra_backgrounds = Vec::with_capacity(indexed.len());
    for (_, path) in indexed {
        cancel.check()?;
        extra_backgrounds.push(read(path)?);
    }
    Ok(RenderRequest {
        text,
        params,
        background,
        extra_backgrounds,
        fonts,
        limits: limits(),
    })
}

fn generate(request: Request, task: &Mutex<Task>) -> Result<()> {
    let state = task.lock().map_err(io_error)?;
    let cancel = state.cancel.clone();
    let directory = state.directory.clone();
    drop(state);
    cancel.check()?;
    let render_request = prepare(&request, &cancel)?;
    let params = &render_request.params;
    let progress = |event| {
        let mut state = task.lock().map_err(io_error)?;
        match event {
            Event::Rendering => state.task_stage = "rendering".into(),
            Event::PageReady(pages) => {
                state.pages_completed = pages;
                state.task_progress = (pages * 5).min(95) as u32;
            }
            Event::Exporting => state.task_stage = "exporting".into(),
        }
        Ok(())
    };
    let result = if params.writerstudio.is_some() || params.pdf_save || !params.preview {
        Some(export(&render_request, &directory, &cancel, progress)?)
    } else if params.preview_ink_layers() {
        generation::generate(
            &render_request,
            &cancel,
            Output::InkLayers(&mut |index, page| {
                let bytes = serde_json::to_vec(&page).map_err(io_error)?;
                publish_page(task, directory.join(format!("{index}.json")), &bytes)
            }),
            progress,
        )?;
        None
    } else {
        generation::generate(
            &render_request,
            &cancel,
            Output::Preview(&mut |index, bytes| {
                publish_page(task, directory.join(format!("{index}.png")), &bytes)
            }),
            progress,
        )?;
        None
    };
    let mut state = task.lock().map_err(io_error)?;
    cancel.check()?;
    if let Some((path, mime)) = result {
        state.result = Some(path);
        state.content_type = mime.into();
    } else {
        state.content_type = if params.preview_ink_layers() {
            "application/json"
        } else {
            "image/png"
        }
        .into();
    }
    Ok(())
}

fn export(
    request: &RenderRequest,
    directory: &Path,
    cancel: &Cancellation,
    progress: impl FnMut(Event) -> Result<()>,
) -> Result<(PathBuf, &'static str)> {
    let partial = directory.join("export.partial");
    let mut file = fs::File::create(&partial).map_err(io_error)?;
    let (name, mime, output) = if request.params.writerstudio.is_some() {
        use handwriting_core::writerstudio::PlotterFormat;
        let (name, mime) = match request.params.plotter_format {
            PlotterFormat::Wsproj => ("panache.wsproj", "application/octet-stream"),
            PlotterFormat::Svg => ("panache.svg", "image/svg+xml"),
            PlotterFormat::Json => ("panache.plotter.json", "application/json"),
            PlotterFormat::Gcode => ("panache.gcode", "text/plain; charset=utf-8"),
            PlotterFormat::Hpgl => ("panache.hpgl", "application/vnd.hp-hpgl; charset=utf-8"),
        };
        (name, mime, Output::WriterStudio(&mut file))
    } else if request.params.pdf_save {
        ("export.pdf", "application/pdf", Output::Pdf(&mut file))
    } else {
        ("export.zip", "application/zip", Output::Zip(&mut file))
    };
    let path = directory.join(name);
    generation::generate(request, cancel, output, progress)?;
    file.sync_all().map_err(io_error)?;
    drop(file);
    cancel.check()?;
    fs::rename(&partial, &path).map_err(io_error)?;
    Ok((path, mime))
}

fn publish_page(task: &Mutex<Task>, path: PathBuf, bytes: &[u8]) -> Result<()> {
    fs::write(&path, bytes).map_err(io_error)?;
    task.lock().map_err(io_error)?.pages.push(path);
    Ok(())
}
