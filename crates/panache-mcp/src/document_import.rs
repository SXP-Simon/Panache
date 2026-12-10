use crate::{CreationStyle, Panache, Save, State, Style, reply, save};
use anyhow::Result;
use handwriting_core::{Error, Limits, document};
use rmcp::model::{CallToolResult, ContentBlock};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct ImportDocument {
    /// Absolute path to the user's PDF or DOCX on the computer running Panache. A URL or chat attachment alone is not a path.
    document_path: PathBuf,
    /// Draft title. Defaults to the filename without the extension.
    title: Option<String>,
    /// Paper preset, pen, font and other settings for the new draft, as in save_section.style.
    #[schemars(with = "Option<Style>")]
    style: Option<CreationStyle>,
    /// Set true only after the user accepts the reported omissions. Defaults to false.
    #[serde(default)]
    allow_partial: bool,
}

pub(super) async fn run(server: &Panache, input: ImportDocument) -> CallToolResult {
    let result = async {
        let state = server.0.clone();
        let permit = state.prepare_slot.clone().acquire_owned().await?;
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            import(&state, input)
        })
        .await?
    }
    .await;
    result.unwrap_or_else(|error| {
        let Some(error) = error.downcast_ref::<Error>() else {
            return crate::tool_result(Err(error));
        };
        let mut failure = CallToolResult::error(vec![ContentBlock::text(error.message.clone())]);
        failure.structured_content = Some(json!({"code": error.code, "message": error.message}));
        failure
    })
}

fn import(state: &State, input: ImportDocument) -> Result<CallToolResult> {
    let limits = Limits::default();
    let mut extracted = read(&input.document_path, &limits)?;
    // SQLite's text length and substring operations stop at U+0000.
    extracted.text.retain(|c| c != '\0');
    if extracted.text.trim().is_empty() {
        return Err(Error::new("no_document_text", "文档没有可导入的正文。").into());
    }
    let warnings = extracted.warnings;
    let messages: Vec<_> = warnings
        .iter()
        .map(|code| match code.as_str() {
            "pdf_partial_text" => "PDF 的部分页面或区域可能只有扫描图像，导入仅包含可提取的文字。",
            "unsupported_word_image" => "Word 中有无法转换的插图。",
            "unsupported_word_content" => "Word 中有无法读取的附加正文或专用字体符号。",
            _ => code,
        })
        .collect();
    if !warnings.is_empty() && !input.allow_partial {
        let message = format!(
            "{} 尚未创建稿件。请确认是否只导入可用内容，确认后以 allow_partial=true 重试。",
            messages.join("\n")
        );
        return Ok(reply(
            message,
            json!({"status":"confirmation_required", "warnings":warnings, "warning_messages":messages}),
        ));
    }

    let title = input.title.or_else(|| {
        input
            .document_path
            .file_stem()
            .map(|name| name.to_string_lossy().chars().take(150).collect())
    });
    let mut saved = save::import(
        state,
        &Save {
            markdown: extracted.text,
            title,
            style: input.style,
            ..Save::default()
        },
    )?;
    saved["status"] = json!("imported");
    saved["warnings"] = json!(warnings);
    saved["warning_messages"] = json!(messages);
    let mut result = save::saved_reply(saved);
    if !warnings.is_empty() {
        result.content.push(ContentBlock::text(messages.join("\n")));
    }
    Ok(result)
}

fn read(path: &Path, limits: &Limits) -> handwriting_core::Result<document::ImportResult> {
    let inaccessible = || {
        Error::new(
            "invalid_document_path",
            "请提供运行 Panache 的电脑上可读取的 PDF 或 Word 文件绝对路径。",
        )
    };
    if !path.is_absolute() {
        return Err(inaccessible());
    }
    let ext = path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    match ext.as_str() {
        "pdf" | "docx" => {}
        "doc" => {
            return Err(Error::new(
                "unsupported_document",
                "请在 Word、WPS 或 LibreOffice 中将 .doc 另存为 .docx 后再导入。",
            ));
        }
        _ => {
            return Err(Error::new(
                "unsupported_document",
                "请选择 PDF 或 Word .docx 文件。",
            ));
        }
    }

    let limit = limits.max_file_bytes as u64;
    let too_large = || {
        Error::new(
            "upload_limit",
            format!("文件超过 {} MiB，请拆分后再导入。", limit / (1024 * 1024)),
        )
    };
    if !path.is_file() {
        return Err(inaccessible());
    }
    let file = File::open(path).map_err(|_| inaccessible())?;
    let meta = file.metadata().map_err(|_| inaccessible())?;
    if !meta.is_file() {
        return Err(inaccessible());
    }
    if meta.len() > limit {
        return Err(too_large());
    }
    let mut bytes = Vec::new();
    file.take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| inaccessible())?;
    if bytes.len() as u64 > limit {
        return Err(too_large());
    }
    let name = format!("document.{ext}");
    document::extract_with_warnings(&name, &bytes, limits).map_err(|mut error| {
        match error.code {
            "no_document_text" => {
                error.message =
                    "PDF 没有可提取的文字。扫描件请先通过 OCR 生成文字层再导入。".into();
            }
            "page_limit" => {
                error.message = format!("PDF 超过 {} 页，请拆分后再导入。", limits.max_pages);
            }
            "text_limit" => {
                error.message = format!(
                    "提取的正文超过 {} 个字符，请拆分后再导入。",
                    limits.max_text_chars
                );
            }
            _ => {}
        }
        error
    })
}
