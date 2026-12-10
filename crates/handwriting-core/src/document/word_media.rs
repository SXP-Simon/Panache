use super::invalid_document;
use crate::{Error, Limits, Result, imaging, inline_document};
use base64::{Engine, engine::general_purpose::STANDARD};
use image::{ImageFormat, ImageReader};
use quick_xml::{NsReader, events::Event, name::ResolveResult};
use std::{
    collections::{HashMap, HashSet},
    io::{Cursor, Read},
};

struct EmbeddedImage {
    data: String,
    decoded_bytes: u64,
}

/// Relationships are scoped to the owning XML part; only referenced raster media is decoded.
pub(super) struct Media<'a> {
    archive: zip::ZipArchive<Cursor<&'a [u8]>>,
    relationships: HashMap<(String, String), String>,
    images: HashMap<String, Option<EmbeddedImage>>,
    limits: Limits,
    decoded_bytes: u64,
    unsupported: bool,
}

impl<'a> Media<'a> {
    pub(super) fn new(
        mut archive: zip::ZipArchive<Cursor<&'a [u8]>>,
        limits: &Limits,
    ) -> Result<Self> {
        let mut relationships = HashMap::new();
        for (part, file) in [
            ("document", "document"),
            ("footnote", "footnotes"),
            ("endnote", "endnotes"),
        ] {
            if let Some(xml) = read_part(
                &mut archive,
                &format!("word/_rels/{file}.xml.rels"),
                limits.max_archive_bytes,
            )? {
                for (id, target) in parse_relationships(&xml)? {
                    relationships.insert((part.to_owned(), id), target);
                }
            }
        }
        Ok(Self {
            archive,
            relationships,
            images: HashMap::new(),
            limits: limits.clone(),
            decoded_bytes: 0,
            unsupported: false,
        })
    }

    pub(super) fn output_limit(&self) -> usize {
        let total = usize::try_from(self.limits.max_archive_bytes).unwrap_or(usize::MAX);
        (total.saturating_add(2) / 3)
            .saturating_mul(4)
            .saturating_add(self.limits.max_text_chars.saturating_mul(4))
    }

    pub(super) fn image(&mut self, part: &str, id: &str) -> Result<String> {
        let Some(path) = self
            .relationships
            .get(&(part.to_owned(), id.to_owned()))
            .cloned()
        else {
            self.unsupported = true;
            return Ok(String::new());
        };
        if !self.images.contains_key(&path) {
            let image = self.load(&path)?;
            self.images.insert(path.clone(), image);
        }
        if let Some(image) = &self.images[&path] {
            Ok(format!("\n![插图]({})\n", image.data))
        } else {
            self.unsupported = true;
            Ok(String::new())
        }
    }

    pub(super) fn warnings(&self) -> Vec<String> {
        if self.unsupported {
            vec!["unsupported_word_image".to_owned()]
        } else {
            vec![]
        }
    }

    pub(super) fn omitted(&mut self) {
        self.unsupported = true;
    }

    fn load(&mut self, path: &str) -> Result<Option<EmbeddedImage>> {
        let Some(bytes) = read_part(&mut self.archive, path, self.limits.max_file_bytes as u64)?
        else {
            return Ok(None);
        };
        let mime = match image::guess_format(&bytes) {
            Ok(ImageFormat::Png) => "png",
            Ok(ImageFormat::Jpeg) => "jpeg",
            Ok(ImageFormat::Gif) => "gif",
            Ok(ImageFormat::WebP) => "webp",
            Ok(ImageFormat::Bmp) => "bmp",
            Ok(ImageFormat::Tiff) => "tiff",
            _ => return Ok(None),
        };
        let mut reader = ImageReader::new(Cursor::new(&bytes))
            .with_guessed_format()
            .map_err(|e| Error::new("invalid_image", e.to_string()))?;
        let mut image_limits = image::Limits::default();
        image_limits.max_alloc = Some(self.limits.max_pixels.saturating_mul(8));
        reader.limits(image_limits);
        let (width, height) = reader
            .into_dimensions()
            .map_err(|e| Error::new("invalid_image", e.to_string()))?;
        let decoded_bytes = u64::from(width)
            .saturating_mul(u64::from(height))
            .saturating_mul(4);
        if self.decoded_bytes.saturating_add(decoded_bytes) > self.limits.max_archive_bytes {
            return Err(Error::new("image_limit", "DOCX 插图解码总大小超出限制"));
        }
        // Reuse the render decoder's pixel, allocation and orientation checks before exporting data.
        imaging::decode(&bytes, &self.limits)?;
        self.decoded_bytes += decoded_bytes;
        Ok(Some(EmbeddedImage {
            data: format!("data:image/{mime};base64,{}", STANDARD.encode(bytes)),
            decoded_bytes,
        }))
    }

    pub(super) fn finish_output(&mut self, mut output: String) -> Result<String> {
        // Imported Word text may itself contain Markdown fences or literal frames.
        // Never return the encoded bytes of a picture hidden by that literal syntax.
        let recognized: HashSet<_> = inline_document::image_payloads(&output)
            .into_iter()
            .map(|span| (span.start, span.end))
            .collect();
        let generated: HashSet<&str> = self
            .images
            .values()
            .flatten()
            .map(|image| image.data.as_str())
            .collect();
        let marker = "![插图](";
        let mut removed = vec![];
        let mut markers = output.match_indices(marker).peekable();
        let mut next_close = 0;
        while let Some((start, _)) = markers.next() {
            let payload = start + marker.len();
            if next_close < payload {
                next_close = output[payload..]
                    .find(')')
                    .map_or(output.len(), |offset| payload + offset);
            }
            if next_close == output.len() {
                break;
            }
            let end = next_close;
            // A real base64 marker cannot contain another marker. Skip malformed
            // prefixes without repeatedly scanning or hashing their shared suffix.
            if markers.peek().is_some_and(|(next, _)| *next < end) {
                continue;
            }
            if generated.contains(&output[payload..end]) && !recognized.contains(&(payload, end)) {
                removed.push(start..end + 1);
            }
        }
        if !removed.is_empty() {
            self.unsupported = true;
            let mut filtered = String::with_capacity(
                output.len() - removed.iter().map(|span| span.len()).sum::<usize>(),
            );
            let mut previous = 0;
            for span in removed {
                filtered.push_str(&output[previous..span.start]);
                previous = span.end;
            }
            filtered.push_str(&output[previous..]);
            output = filtered;
        }
        self.validate_output(&output)?;
        Ok(output)
    }

    fn validate_output(&self, output: &str) -> Result<()> {
        inline_document::validate(output, &self.limits)?;
        let sizes: HashMap<&str, u64> = self
            .images
            .values()
            .flatten()
            .map(|image| (image.data.as_str(), image.decoded_bytes))
            .collect();
        let mut total = 0u64;
        for span in inline_document::image_payloads(output) {
            total = total.saturating_add(sizes.get(&output[span]).copied().unwrap_or(0));
            if total > self.limits.max_archive_bytes {
                return Err(Error::new("image_limit", "DOCX 插图解码总大小超出限制"));
            }
        }
        Ok(())
    }
}

fn read_part(
    archive: &mut zip::ZipArchive<Cursor<&[u8]>>,
    path: &str,
    limit: u64,
) -> Result<Option<Vec<u8>>> {
    let entry = match archive.by_name(path) {
        Ok(entry) => entry,
        Err(zip::result::ZipError::FileNotFound) => return Ok(None),
        Err(e) => return Err(invalid_document(e)),
    };
    if entry.size() > limit {
        return Err(Error::new("upload_limit", "DOCX 插图或关系文件过大"));
    }
    let mut bytes = vec![];
    entry
        .take(limit.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(invalid_document)?;
    if bytes.len() as u64 > limit {
        return Err(Error::new("upload_limit", "DOCX 插图或关系文件过大"));
    }
    Ok(Some(bytes))
}

fn parse_relationships(xml: &[u8]) -> Result<HashMap<String, String>> {
    let mut reader = NsReader::from_reader(xml);
    let mut output = HashMap::new();
    let mut count = 0usize;
    let mut depth = 0usize;
    loop {
        let event = reader.read_event().map_err(invalid_document)?;
        match event {
            Event::Start(ref node) | Event::Empty(ref node) => {
                count += 1;
                if matches!(event, Event::Start(_)) {
                    depth += 1;
                }
                if count > 250_000 || depth > 256 {
                    return Err(Error::new("archive_limit", "DOCX 关系文件结构过大"));
                }
                let (ns, _) = reader.resolver().resolve_element(node.name());
                if !matches!(ns, ResolveResult::Bound(ns) if matches!(ns.as_ref(), "http://schemas.openxmlformats.org/package/2006/relationships" | "http://purl.oclc.org/ooxml/package/relationships"))
                    || node.local_name().as_ref() != "Relationship"
                {
                    continue;
                }
                let mut attrs = HashMap::new();
                for attr in node.attributes() {
                    let attr = attr.map_err(invalid_document)?;
                    attrs.insert(
                        attr.key.local_name().as_ref().to_owned(),
                        attr.normalized_value(quick_xml::XmlVersion::Implicit1_0)
                            .map_err(invalid_document)?
                            .into_owned(),
                    );
                }
                let get = |name| attrs.get(name).map_or("", String::as_str);
                if !matches!(get("TargetMode"), "" | "Internal")
                    || !matches!(
                        get("Type"),
                        "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image"
                            | "http://purl.oclc.org/ooxml/officeDocument/relationships/image"
                    )
                    || get("Id").is_empty()
                {
                    continue;
                }
                if let Some(target) = package_target(get("Target")) {
                    output.insert(get("Id").to_owned(), target);
                }
            }
            Event::End(_) => {
                depth = depth
                    .checked_sub(1)
                    .ok_or_else(|| invalid_document("DOCX 关系文件标签无效"))?;
            }
            Event::DocType(_) => return Err(invalid_document("DOCX 不允许 DTD")),
            Event::Eof => break,
            _ => (),
        }
    }
    if depth != 0 {
        return Err(invalid_document("DOCX 关系文件未闭合"));
    }
    Ok(output)
}

fn package_target(target: &str) -> Option<String> {
    let mut decoded = Vec::with_capacity(target.len());
    let mut bytes = target.bytes();
    while let Some(byte) = bytes.next() {
        decoded.push(if byte == b'%' {
            let high = (bytes.next()? as char).to_digit(16)?;
            let low = (bytes.next()? as char).to_digit(16)?;
            (high * 16 + low) as u8
        } else {
            byte
        });
    }
    let target = String::from_utf8(decoded).ok()?;
    if target.is_empty()
        || target.contains(['\\', ':', '?', '#'])
        || target.chars().any(char::is_control)
        || target.starts_with("//")
    {
        return None;
    }
    let mut path = if target.starts_with('/') {
        vec![]
    } else {
        vec!["word"]
    };
    for segment in target.split('/') {
        match segment {
            "" | "." => (),
            ".." => {
                path.pop()?;
            }
            value => path.push(value),
        }
    }
    (!path.is_empty()).then(|| path.join("/"))
}
