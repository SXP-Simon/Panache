use crate::{Error, Limits, Result};
use std::fmt::Display;
use std::io::{Cursor, Read};

mod pdf;
mod word_media;
mod word_xml;

#[derive(Debug)]
pub struct ImportResult {
    pub text: String,
    pub warnings: Vec<String>,
}

pub fn extract(name: &str, bytes: &[u8], limits: &Limits) -> Result<String> {
    extract_with_warnings(name, bytes, limits).map(|result| result.text)
}

pub fn extract_with_warnings(name: &str, bytes: &[u8], limits: &Limits) -> Result<ImportResult> {
    if bytes.len() > limits.max_file_bytes {
        return Err(Error::new("upload_limit", "文档文件过大"));
    }
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    if ext == "docx" {
        return docx(bytes, limits);
    }
    if ext == "pdf" {
        return pdf::extract(bytes, limits);
    }
    let text = match ext.as_str() {
        "txt" | "rtf" => String::from_utf8_lossy(bytes)
            .trim_start_matches('\u{feff}')
            .to_owned(),
        "doc" => {
            return Err(Error::new(
                "unsupported_document",
                "doc 暂不支持，请转换为 docx",
            ));
        }
        _ => return Err(Error::new("unsupported_document", "不支持的文档格式")),
    };
    if text.chars().count() > limits.max_text_chars {
        return Err(Error::new("text_limit", "提取文本过长"));
    }
    Ok(ImportResult {
        text,
        warnings: vec![],
    })
}

fn invalid_document(error: impl Display) -> Error {
    Error::new("invalid_document", error.to_string())
}

fn docx(bytes: &[u8], limits: &Limits) -> Result<ImportResult> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(invalid_document)?;
    if archive.len() > 4096 {
        return Err(Error::new("archive_limit", "DOCX 文件条目过多"));
    }
    let mut size = 0u64;
    for i in 0..archive.len() {
        size = size.saturating_add(archive.by_index(i).map_err(invalid_document)?.size());
    }
    if size > limits.max_archive_bytes {
        return Err(Error::new("archive_limit", "DOCX 解压大小超出限制"));
    }
    let mut read_part = |name: &str| -> Result<Option<Vec<u8>>> {
        let entry = match archive.by_name(name) {
            Ok(entry) => entry,
            Err(zip::result::ZipError::FileNotFound) => return Ok(None),
            Err(error) => return Err(invalid_document(error)),
        };
        let mut xml = Vec::new();
        entry
            .take(limits.max_archive_bytes.saturating_add(1))
            .read_to_end(&mut xml)
            .map_err(invalid_document)?;
        if xml.len() as u64 > limits.max_archive_bytes {
            return Err(Error::new("archive_limit", "XML 过大"));
        }
        Ok(Some(xml))
    };
    let xml = read_part("word/document.xml")?.ok_or_else(|| invalid_document("DOCX 缺少主文档"))?;
    let numbering = read_part("word/numbering.xml")?;
    let styles = read_part("word/styles.xml")?;
    let footnotes = read_part("word/footnotes.xml")?;
    let endnotes = read_part("word/endnotes.xml")?;
    let mut media = word_media::Media::new(archive, limits)?;
    let (text, unsupported_content) = word_xml::extract(
        &xml,
        limits.max_text_chars,
        word_xml::Parts {
            numbering: numbering.as_deref(),
            styles: styles.as_deref(),
            footnotes: footnotes.as_deref(),
            endnotes: endnotes.as_deref(),
        },
        &mut media,
    )?;
    let mut warnings = media.warnings();
    if unsupported_content {
        warnings.push("unsupported_word_content".into());
    }
    Ok(ImportResult { text, warnings })
}
