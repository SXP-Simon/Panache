use crate::{
    Cancellation, Engine, Limits, State, WriterStudio, delivery, reply, storage::Artifact,
};
use anyhow::{Context, Result, ensure};
use rmcp::model::CallToolResult;
use serde_json::json;
use std::io::{BufWriter, Write};

pub(super) fn export(
    state: &State,
    engine: &mut Engine,
    cancel: &Cancellation,
    input: WriterStudio,
) -> Result<CallToolResult> {
    let number = input.section.unwrap_or(1);
    let page = input.page.unwrap_or(1);
    ensure!(
        number > 0 && (1..=Limits::default().max_pages).contains(&page),
        "节号和页码从 1 开始，页码不能超过单节限制。"
    );
    ensure!(
        (10.0..=1000.).contains(&input.width_mm),
        "整页纸宽应在 10 到 1000 毫米之间。"
    );
    let draft = state.drafts.snapshot(&input.draft_id, input.revision)?;
    let section = state
        .drafts
        .sections(draft.id, draft.revision, Some(number))?
        .pop()
        .context("找不到指定节")?;
    let ink = engine.plotter_page(&draft, section, page, cancel)?;
    let project = handwriting_core::writerstudio::trace(&ink, input.width_mm, cancel)?;
    drop(ink);
    let file = state.storage.export(
        &state.drafts,
        draft.id,
        draft.revision,
        Artifact::WriterStudio,
        None,
        |out| {
            cancel.check()?;
            let mut writer = BufWriter::new(out);
            project.write(&mut writer)?;
            writer.flush()?;
            cancel.check()?;
            Ok((1, None))
        },
    )?;
    let info = json!({
        "draft_id": draft.id, "revision":draft.revision,"section":number,"page":page,
        "path":file.path,"export_id":file.id,"format":"wsproj",
        "width_mm":project.width_mm,"height_mm":project.height_mm,
        "strokes":project.stroke_count(),"pen_down_mm":project.travel_mm(),
        "mode":"estimated_centerlines",
        "notice":"单页静态笔路，笔顺和粗细为近似效果。未连接设备。请在 WriterStudio 核对纸张尺寸、行程、标点和交点。"
    });
    let mut result = reply(info.to_string(), info);
    if input.include_file {
        delivery::include_file(&mut result, file.file, &file.path, Artifact::WriterStudio);
    }
    Ok(result)
}
