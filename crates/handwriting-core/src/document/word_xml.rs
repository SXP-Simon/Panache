use super::{invalid_document, word_media::Media};
use crate::{Error, Result};
use quick_xml::{
    NsReader,
    escape::resolve_xml_entity,
    events::Event,
    name::{QName, ResolveResult},
};
use std::collections::HashMap;

#[path = "word_math.rs"]
mod math;
#[path = "word_numbering.rs"]
mod numbering;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Namespace {
    Word,
    Math,
    Compatibility,
    Drawing,
    Vml,
    Other,
}

fn namespace(value: ResolveResult<'_>) -> Namespace {
    match value {
        ResolveResult::Bound(ns) => match ns.as_ref() {
            "http://schemas.openxmlformats.org/wordprocessingml/2006/main"
            | "http://purl.oclc.org/ooxml/wordprocessingml/main" => Namespace::Word,
            "http://schemas.openxmlformats.org/officeDocument/2006/math"
            | "http://purl.oclc.org/ooxml/officeDocument/math" => Namespace::Math,
            "http://schemas.openxmlformats.org/markup-compatibility/2006" => {
                Namespace::Compatibility
            }
            "http://schemas.openxmlformats.org/drawingml/2006/main"
            | "http://purl.oclc.org/ooxml/drawingml/main"
            | "http://schemas.microsoft.com/office/word/2010/wordprocessingShape"
            | "http://schemas.microsoft.com/office/word/2010/wordprocessingGroup" => {
                Namespace::Drawing
            }
            "urn:schemas-microsoft-com:vml" => Namespace::Vml,
            _ => Namespace::Other,
        },
        _ => Namespace::Other,
    }
}

struct Element {
    ns: Namespace,
    name: String,
    attrs: HashMap<String, String>,
    children: Vec<Element>,
    text: String,
    supported: bool,
}

impl Element {
    fn is(&self, ns: Namespace, name: &str) -> bool {
        self.ns == ns && self.name == name
    }
    fn word(&self, name: &str) -> bool {
        self.is(Namespace::Word, name)
    }
    fn child(&self, name: &str) -> Option<&Self> {
        self.children
            .iter()
            .find(|n| n.ns == self.ns && n.name == name)
    }
    fn attr(&self, name: &str) -> &str {
        self.attrs.get(name).map_or("", String::as_str)
    }
    fn value(&self, name: &str) -> &str {
        self.child(name).map_or("", |n| n.attr("val"))
    }
    fn enabled(&self) -> bool {
        !matches!(self.attr("val"), "0" | "false" | "off")
    }
    fn ignored(&self) -> bool {
        self.ns == Namespace::Word
            && (matches!(
                self.name.as_str(),
                "del"
                    | "moveFrom"
                    | "instrText"
                    | "delText"
                    | "pPr"
                    | "rPr"
                    | "tcPr"
                    | "trPr"
                    | "tblPr"
                    | "sdtPr"
            ) || (self.name == "r"
                && self.child("rPr").is_some_and(|p| {
                    p.children.iter().any(|n| {
                        matches!(n.name.as_str(), "vanish" | "webHidden" | "specVanish")
                            && n.enabled()
                    })
                })))
    }
    fn selected_children(&self) -> &[Self] {
        if self.is(Namespace::Compatibility, "AlternateContent") {
            self.children
                .iter()
                .find(|n| n.is(Namespace::Compatibility, "Choice") && n.supported)
                .or_else(|| {
                    self.children
                        .iter()
                        .find(|n| n.is(Namespace::Compatibility, "Fallback"))
                })
                .map_or(&[], |n| n.children.as_slice())
        } else {
            &self.children
        }
    }
}

fn text_limit() -> Error {
    Error::new("text_limit", "提取文本过长")
}

// A bounded tree isolates nested tables and text boxes from surrounding paragraphs.
fn parse(xml: &[u8], max_chars: usize) -> Result<Element> {
    let mut reader = NsReader::from_reader(xml);
    let mut stack: Vec<Element> = Vec::new();
    let mut root = None;
    let mut count = 0usize;
    loop {
        let event = reader.read_event().map_err(invalid_document)?;
        match event {
            Event::Start(ref e) | Event::Empty(ref e) => {
                count += 1;
                if stack.len() >= 256 || count > 250_000 {
                    return Err(Error::new("archive_limit", "XML 结构过大或嵌套过深"));
                }
                let ns = namespace(reader.resolver().resolve_element(e.name()).0);
                let mut attrs = HashMap::new();
                for attr in e.attributes() {
                    let attr = attr.map_err(invalid_document)?;
                    attrs.insert(
                        attr.key.local_name().as_ref().to_owned(),
                        attr.normalized_value(quick_xml::XmlVersion::Implicit1_0)
                            .map_err(invalid_document)?
                            .into_owned(),
                    );
                }
                let supported = attrs.get("Requires").is_some_and(|required: &String| {
                    !required.is_empty()
                        && required.split_whitespace().all(|p| {
                            namespace(
                                reader
                                    .resolver()
                                    .resolve_element(QName(&format!("{p}:_")))
                                    .0,
                            ) != Namespace::Other
                        })
                });
                let node = Element {
                    ns,
                    name: e.local_name().as_ref().to_owned(),
                    attrs,
                    children: vec![],
                    text: String::new(),
                    supported,
                };
                if matches!(event, Event::Start(_)) {
                    stack.push(node);
                } else {
                    attach(node, &mut stack, &mut root)?;
                }
            }
            Event::End(_) => {
                let node = stack
                    .pop()
                    .ok_or_else(|| invalid_document("XML 结束标签无效"))?;
                if node.word("tc") {
                    let span = node
                        .child("tcPr")
                        .and_then(|p| p.child("gridSpan"))
                        .or_else(|| node.child("gridSpan"))
                        .map_or(1, |n| {
                            n.attr("val").parse::<usize>().unwrap_or(1).clamp(1, 1024)
                        });
                    let added = visible_bytes(&node)
                        .saturating_mul(span)
                        .saturating_add(span - 1);
                    if added > max_chars.saturating_mul(4) {
                        return Err(Error::new("text_limit", "表格文本过长"));
                    }
                }
                attach(node, &mut stack, &mut root)?;
            }
            Event::Text(e) => {
                if let Some(n) = stack.last_mut().filter(|n| {
                    matches!(n.ns, Namespace::Word | Namespace::Math | Namespace::Drawing)
                        && n.name == "t"
                }) {
                    n.text
                        .push_str(&e.xml_content(quick_xml::XmlVersion::Implicit1_0));
                    if n.text.len() > max_chars.saturating_mul(4) {
                        return Err(text_limit());
                    }
                } else if stack.is_empty() && !e.as_ref().trim().is_empty() {
                    return Err(invalid_document("XML 根节点之外存在文本"));
                }
            }
            Event::CData(e) => {
                if let Some(n) = stack.last_mut().filter(|n| n.name == "t") {
                    n.text
                        .push_str(&e.xml_content(quick_xml::XmlVersion::Implicit1_0));
                }
            }
            Event::GeneralRef(e) => {
                let value = if let Some(c) = e.resolve_char_ref().map_err(invalid_document)? {
                    c.to_string()
                } else {
                    resolve_xml_entity(&e)
                        .ok_or_else(|| invalid_document("不支持 XML 实体"))?
                        .to_owned()
                };
                if let Some(n) = stack.last_mut().filter(|n| n.name == "t") {
                    n.text.push_str(&value);
                }
            }
            Event::DocType(_) => return Err(invalid_document("DOCX 不允许 DTD")),
            Event::Eof => break,
            _ => (),
        }
    }
    if !stack.is_empty() {
        return Err(invalid_document("XML 未闭合"));
    }
    root.ok_or_else(|| invalid_document("XML 缺少根节点"))
}

fn attach(node: Element, stack: &mut [Element], root: &mut Option<Element>) -> Result<()> {
    if let Some(parent) = stack.last_mut() {
        parent.children.push(node);
    } else if root.replace(node).is_some() {
        return Err(invalid_document("XML 存在多个根节点"));
    }
    Ok(())
}

fn visible_bytes(node: &Element) -> usize {
    if node.ignored() {
        return 0;
    }
    node.selected_children()
        .iter()
        .fold(node.text.len(), |n, c| n.saturating_add(visible_bytes(c)))
}

#[derive(Default)]
pub(super) struct Parts<'a> {
    pub numbering: Option<&'a [u8]>,
    pub styles: Option<&'a [u8]>,
    pub footnotes: Option<&'a [u8]>,
    pub endnotes: Option<&'a [u8]>,
}

pub(super) fn extract(
    xml: &[u8],
    max_chars: usize,
    parts: Parts<'_>,
    media: &mut Media<'_>,
) -> Result<(String, bool)> {
    let root = parse(xml, max_chars)?;
    if !root.word("document") {
        return Err(invalid_document("DOCX 主文档根节点无效"));
    }
    let numbering = parts.numbering.map(|v| parse(v, max_chars)).transpose()?;
    let styles = parts.styles.map(|v| parse(v, max_chars)).transpose()?;
    let mut context = Context {
        max_bytes: media.output_limit(),
        math_chars_remaining: max_chars,
        media,
        current_part: "document".to_owned(),
        numbering: numbering::Numbering::new(numbering.as_ref(), styles.as_ref()),
        notes: HashMap::new(),
        referenced: vec![],
        fields: vec![],
        unsupported_content: false,
    };
    for (kind, data) in [("footnote", parts.footnotes), ("endnote", parts.endnotes)] {
        if let Some(data) = data {
            let root = parse(data, max_chars)?;
            for note in root.children.into_iter().filter(|n| {
                n.word(kind)
                    && matches!(n.attr("type"), "" | "normal")
                    && n.attr("id").parse::<i32>().is_ok_and(|v| v >= 0)
            }) {
                context
                    .notes
                    .insert((kind.to_owned(), note.attr("id").to_owned()), note);
            }
        }
    }
    let mut blocks = context.blocks(&root)?;
    let mut output_bytes = blocks
        .iter()
        .map(String::len)
        .sum::<usize>()
        .saturating_add(blocks.len().saturating_sub(1));
    let mut index = 0;
    while index < context.referenced.len() {
        let key = context.referenced[index].clone();
        if let Some(note) = context.notes.remove(&key) {
            context.current_part.clone_from(&key.0);
            let text = context.blocks(&note)?.join("\n");
            context.push_block(
                &mut blocks,
                &mut output_bytes,
                format!("[{}] {}", index + 1, text.trim()),
            )?;
        }
        index += 1;
    }
    let output = blocks.join("\n");
    Ok((
        context.media.finish_output(output)?,
        context.unsupported_content,
    ))
}

struct Context<'a, 'b> {
    max_bytes: usize,
    math_chars_remaining: usize,
    media: &'a mut Media<'b>,
    current_part: String,
    numbering: numbering::Numbering,
    notes: HashMap<(String, String), Element>,
    referenced: Vec<(String, String)>,
    fields: Vec<bool>,
    unsupported_content: bool,
}

impl Context<'_, '_> {
    fn math(&mut self, node: &Element, remaining_bytes: usize) -> Result<String> {
        // Formula notation contains no media payload. Its cumulative text
        // budget must not inherit the separate base64 image allowance.
        let limit = remaining_bytes.min(self.math_chars_remaining.saturating_mul(4));
        let text = math::extract(node, limit)?;
        self.math_chars_remaining = self
            .math_chars_remaining
            .checked_sub(text.chars().count())
            .ok_or_else(text_limit)?;
        Ok(text)
    }

    fn account(&self, value: &str) -> Result<()> {
        if value.len() > self.max_bytes {
            return Err(text_limit());
        }
        Ok(())
    }

    fn push_block(&self, blocks: &mut Vec<String>, bytes: &mut usize, value: String) -> Result<()> {
        *bytes = bytes
            .saturating_add(value.len())
            .saturating_add(usize::from(!blocks.is_empty()));
        if *bytes > self.max_bytes {
            return Err(text_limit());
        }
        blocks.push(value);
        Ok(())
    }

    fn blocks(&mut self, parent: &Element) -> Result<Vec<String>> {
        let mut blocks = vec![];
        let mut bytes = 0;
        for node in parent.selected_children() {
            if node.ignored() {
                continue;
            }
            if node.word("p") {
                let mut text = self.inline(node)?;
                let prefix = self.numbering.prefix(node);
                if !prefix.is_empty() {
                    text.insert_str(0, &prefix);
                }
                self.account(&text)?;
                self.push_block(&mut blocks, &mut bytes, text)?;
            } else if node.word("altChunk") {
                self.unsupported_content = true;
            } else if node.word("tbl") {
                for row in self.table(node)? {
                    self.push_block(&mut blocks, &mut bytes, row)?;
                }
            } else if node.is(Namespace::Math, "oMathPara") || node.is(Namespace::Math, "oMath") {
                let text = self.math(node, self.max_bytes.saturating_sub(bytes))?;
                self.account(&text)?;
                self.push_block(&mut blocks, &mut bytes, text)?;
            } else {
                for block in self.blocks(node)? {
                    self.push_block(&mut blocks, &mut bytes, block)?;
                }
            }
        }
        Ok(blocks)
    }

    fn inline(&mut self, parent: &Element) -> Result<String> {
        let mut text = String::new();
        for node in parent.selected_children() {
            if node.ignored() {
                continue;
            }
            if node.word("fldChar") {
                match node.attr("fldCharType") {
                    "begin" => self.fields.push(false),
                    "separate" => {
                        if let Some(v) = self.fields.last_mut() {
                            *v = true;
                        }
                    }
                    "end" => {
                        self.fields.pop();
                    }
                    _ => (),
                }
                continue;
            }
            let visible = self.fields.iter().all(|v| *v);
            if node.word("r")
                && visible
                && node
                    .child("rPr")
                    .is_some_and(|p| matches!(p.value("vertAlign"), "superscript" | "subscript"))
            {
                let content = self.inline(node)?;
                let symbol = if node.child("rPr").unwrap().value("vertAlign") == "superscript" {
                    '^'
                } else {
                    '_'
                };
                text.push_str(&format!("{symbol}{{{content}}}"));
            } else if node.is(Namespace::Drawing, "blip") && visible {
                text.push_str(&self.media.image(&self.current_part, node.attr("embed"))?);
            } else if node.is(Namespace::Vml, "imagedata") && visible {
                text.push_str(&self.media.image(&self.current_part, node.attr("id"))?);
            } else if node.ns == Namespace::Word
                && matches!(node.name.as_str(), "drawing" | "pict" | "object")
                && visible
            {
                let content = self.inline(node)?;
                if content.trim().is_empty() {
                    self.media.omitted();
                }
                text.push_str(&content);
            } else if node.ns == Namespace::Math && visible {
                text.push_str(&self.math(node, self.max_bytes.saturating_sub(text.len()))?);
            } else if node.word("t") && visible {
                text.push_str(&node.text);
            } else if node.word("sym") && visible {
                if let Some(symbol) = unicode_symbol(node) {
                    text.push(symbol);
                } else {
                    self.unsupported_content = true;
                }
            } else if node.word("altChunk") && visible {
                self.unsupported_content = true;
            } else if node.word("tab") && visible {
                text.push('\t');
            } else if (node.word("br") || node.word("cr")) && visible {
                text.push('\n');
            } else if node.word("noBreakHyphen") && visible {
                text.push('‑');
            } else if node.word("softHyphen") && visible {
                text.push('\u{ad}');
            } else if node.ns == Namespace::Word
                && matches!(node.name.as_str(), "footnoteReference" | "endnoteReference")
                && visible
            {
                let key = (
                    node.name.trim_end_matches("Reference").to_owned(),
                    node.attr("id").to_owned(),
                );
                if self.notes.contains_key(&key) {
                    let index = self
                        .referenced
                        .iter()
                        .position(|v| *v == key)
                        .unwrap_or_else(|| {
                            self.referenced.push(key);
                            self.referenced.len() - 1
                        });
                    text.push_str(&format!("[{}]", index + 1));
                }
            } else if node.word("txbxContent") && visible {
                let contents = self.blocks(node)?.join("\n");
                if !text.is_empty() && !text.ends_with('\n') {
                    text.push('\n');
                }
                text.push_str(&contents);
                if !contents.is_empty() {
                    text.push('\n');
                }
            } else {
                text.push_str(&self.inline(node)?);
            }
            if text.len() > self.max_bytes {
                return Err(text_limit());
            }
        }
        Ok(text)
    }

    fn table(&mut self, table: &Element) -> Result<Vec<String>> {
        let mut rows = vec![];
        let mut row_bytes = 0;
        let mut previous: Vec<String> = vec![];
        let mut row_nodes = vec![];
        descendants(table, "tr", &mut row_nodes);
        for row in row_nodes {
            let mut cells = vec![];
            let before = row.child("trPr").map_or(0, |p| {
                p.value("gridBefore")
                    .parse::<usize>()
                    .unwrap_or(0)
                    .min(1024)
            });
            cells.resize(before, String::new());
            let mut cell_bytes = before.saturating_sub(1);
            let mut cell_nodes = vec![];
            descendants(row, "tc", &mut cell_nodes);
            for cell in cell_nodes {
                let props = cell.child("tcPr").unwrap_or(cell);
                let span = props
                    .value("gridSpan")
                    .parse::<usize>()
                    .unwrap_or(1)
                    .clamp(1, 1024);
                let continued = props
                    .child("vMerge")
                    .is_some_and(|n| n.attr("val") != "restart");
                let value = if continued {
                    previous.get(cells.len()).cloned().unwrap_or_default()
                } else {
                    self.blocks(cell)?.join("\n").trim().to_owned()
                };
                for _ in 0..span {
                    self.push_block(&mut cells, &mut cell_bytes, value.clone())?;
                }
            }
            self.push_block(&mut rows, &mut row_bytes, cells.join("\t"))?;
            previous = cells;
        }
        Ok(rows)
    }
}

// Symbol/Wingdings and private-use values encode font glyphs, not portable
// Unicode. Only retain scalar values from known Unicode text faces; otherwise
// report the omission instead of guessing a visually different character.
fn unicode_symbol(node: &Element) -> Option<char> {
    if !matches!(
        node.attr("font").to_ascii_lowercase().as_str(),
        "arial"
            | "times new roman"
            | "calibri"
            | "cambria"
            | "cambria math"
            | "courier new"
            | "aptos"
            | "segoe ui"
    ) {
        return None;
    }
    let value = node.attr("char");
    if value.len() != 4 {
        return None;
    }
    let code = u16::from_str_radix(value, 16).ok()?;
    if matches!(code, 0xe000..=0xf8ff | 0xfdd0..=0xfdef | 0xfffe..=0xffff) {
        return None;
    }
    char::from_u32(u32::from(code)).filter(|c| !c.is_control())
}

fn descendants<'a>(parent: &'a Element, name: &str, out: &mut Vec<&'a Element>) {
    for child in parent.selected_children() {
        if child.ignored() {
            continue;
        }
        if child.word(name) {
            out.push(child);
        } else if !matches!(child.name.as_str(), "tbl" | "tr" | "tc") {
            descendants(child, name, out);
        }
    }
}
