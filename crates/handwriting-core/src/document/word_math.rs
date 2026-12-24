use super::{Element, Namespace, text_limit};
use crate::Result;
use std::sync::Arc;

macro_rules! sequence {
    ($($part:expr),* $(,)?) => { Output::Sequence(vec![$(Output::from($part)),*]) };
}

// Emit the same editable notation accepted by the text parser. Never turn a
// fraction or script into juxtaposed text (a/b and ab have different meanings).
pub(super) fn extract(node: &Element, max_bytes: usize) -> Result<String> {
    let mut output = String::new();
    notation(node).emit(&mut output, max_bytes, 0)?;
    Ok(output)
}

fn notation(node: &Element) -> Output {
    if node.ignored() || node.name.ends_with("Pr") || node.name == "ctrlPr" {
        return Output::default();
    }
    if node.is(Namespace::Math, "r")
        && node.children.iter().any(|properties| {
            properties.word("rPr")
                && properties.children.iter().any(|property| {
                    property.ns == Namespace::Word
                        && matches!(
                            property.name.as_str(),
                            "vanish" | "webHidden" | "specVanish"
                        )
                        && property.enabled()
                })
        })
    {
        return Output::default();
    }
    if node.name == "t" && matches!(node.ns, Namespace::Math | Namespace::Word) {
        return Output::from(node.text.as_str());
    }
    let part = |name: &str| node.child(name).map_or(Output::default(), notation);
    let base = || {
        let value = part("e");
        if value.char_count() > 1 {
            sequence!["(", value, ")"]
        } else {
            value
        }
    };
    let prop = |name: &str, key: &str, default: &str| {
        node.child(name)
            .and_then(|p| p.child(key))
            .map_or_else(|| default.to_owned(), |n| n.attr("val").to_owned())
    };
    if node.ns == Namespace::Math {
        if let Some(rows) = matrix_rows(node) {
            return matrix("matrix", rows);
        }
        match node.name.as_str() {
            "f" => return sequence!["(", part("num"), ")/(", part("den"), ")"],
            "rad" => {
                let degree = part("deg");
                return if degree.is_empty()
                    || node
                        .child("radPr")
                        .and_then(|p| p.child("degHide"))
                        .is_some_and(Element::enabled)
                {
                    sequence!["√(", part("e"), ")"]
                } else {
                    sequence!["\\sqrt[", degree, "]{", part("e"), "}"]
                };
            }
            "sSup" => return sequence![base(), "^{", part("sup"), "}"],
            "sSub" => return sequence![base(), "_{", part("sub"), "}"],
            "sSubSup" => return sequence![base(), "_{", part("sub"), "}^{", part("sup"), "}"],
            "sPre" => return sequence!["_{", part("sub"), "}^{", part("sup"), "}", base()],
            "nary" => {
                let mut result = vec![Output::from(prop("naryPr", "chr", "∫"))];
                for (tag, symbol, hide) in [("sub", '_', "subHide"), ("sup", '^', "supHide")] {
                    let value = part(tag);
                    if !value.is_empty()
                        && !node
                            .child("naryPr")
                            .and_then(|p| p.child(hide))
                            .is_some_and(Element::enabled)
                    {
                        result.push(sequence![symbol.to_string(), "{", value, "}"]);
                    }
                }
                result.push(base());
                return Output::Sequence(result);
            }
            "d" => {
                let begin = prop("dPr", "begChr", "(");
                let end = prop("dPr", "endChr", ")");
                let kind = match (begin.as_str(), end.as_str()) {
                    ("(", ")") => Some("pmatrix"),
                    ("[", "]") => Some("bmatrix"),
                    ("{", "}") => Some("Bmatrix"),
                    ("|", "|") => Some("vmatrix"),
                    ("‖", "‖") | ("∥", "∥") | ("||", "||") => Some("Vmatrix"),
                    ("{", "") => Some("cases"),
                    ("", "}") => Some("rcases"),
                    ("", "") => Some("matrix"),
                    _ => None,
                };
                let arguments: Vec<_> = node
                    .children
                    .iter()
                    .filter(|n| n.is(Namespace::Math, "e"))
                    .collect();
                if let (Some(kind), [argument]) = (kind, arguments.as_slice()) {
                    let content: Vec<_> = argument
                        .children
                        .iter()
                        .filter(|n| !n.ignored() && !n.name.ends_with("Pr"))
                        .collect();
                    if let [inner] = content.as_slice()
                        && let Some(rows) = matrix_rows(inner)
                    {
                        if matches!(kind, "cases" | "rcases")
                            && rows.iter().any(|row| row.len() > 2)
                        {
                            return sequence![begin, matrix("matrix", rows), end];
                        }
                        return matrix(kind, rows);
                    }
                }
                return sequence![
                    begin,
                    join(
                        node.children.iter().filter(|n| n.name == "e").map(notation),
                        &prop("dPr", "sepChr", "|"),
                    ),
                    end
                ];
            }
            "func" => return sequence![part("fName"), "(", part("e"), ")"],
            "limLow" => return stack(part("e"), "below", part("lim")),
            "limUpp" => return stack(part("e"), "above", part("lim")),
            "phant" => {
                return if node
                    .child("phantPr")
                    .and_then(|p| p.child("show"))
                    .is_some_and(|show| !show.enabled())
                {
                    if node
                        .child("phantPr")
                        .and_then(|p| p.child("zeroWid"))
                        .is_some_and(Element::enabled)
                    {
                        Output::default()
                    } else {
                        // Preserve a token boundary without exposing the hidden base.
                        Output::from(" ")
                    }
                } else {
                    part("e")
                };
            }
            "groupChr" => {
                let side = if prop("groupChrPr", "pos", "bot") == "top" {
                    "above"
                } else {
                    "below"
                };
                return stack(part("e"), side, prop("groupChrPr", "chr", "⏟").into());
            }
            "acc" => {
                let mark = prop("accPr", "chr", "\u{0302}");
                let mark = match mark.as_str() {
                    "→" => "\u{20d7}",
                    "←" => "\u{20d6}",
                    "↔" => "\u{20e1}",
                    "˚" | "°" => "\u{030a}",
                    "^" | "ˆ" => "\u{0302}",
                    "~" | "˜" => "\u{0303}",
                    _ => &mark,
                };
                if mark.is_empty() {
                    return part("e");
                }
                if mark.chars().count() == 1 && "\u{0304}\u{0305}\u{0302}\u{20d7}\u{20d6}\u{20e1}\u{0307}\u{0308}\u{030a}\u{20db}\u{20dc}\u{0303}\u{0332}\u{0306}\u{0301}\u{0300}\u{030c}".contains(mark) {
                    return sequence!["(", part("e"), ")", mark];
                }
                return stack(part("e"), "above", mark.into());
            }
            "bar" => {
                return sequence![
                    "(",
                    part("e"),
                    ")",
                    if prop("barPr", "pos", "top") == "bot" {
                        "\u{0332}"
                    } else {
                        "\u{0305}"
                    }
                ];
            }
            _ => (),
        }
    }
    Output::Sequence(node.selected_children().iter().map(notation).collect())
}

// Quoting remains structural until bounded emission; nested fields never create
// intermediate JSON strings whose size can grow exponentially with nesting.
fn matrix(kind: &str, rows: Vec<Vec<Output>>) -> Output {
    let rows = rows.into_iter().map(|row| {
        let mut cells = row.into_iter().map(Output::quoted).collect::<Vec<_>>();
        if matches!(kind, "cases" | "rcases") && cells.len() == 1 {
            cells.push(Output::default().quoted());
        }
        join(cells, "  ")
    });
    sequence!["⟦ ", kind, ": ", join(rows, " ; "), " ⟧"]
}

fn join(parts: impl IntoIterator<Item = Output>, separator: &str) -> Output {
    let mut result = Vec::new();
    let separator: Arc<str> = separator.into();
    for part in parts {
        if !result.is_empty() {
            result.push(Output::Text(separator.clone()));
        }
        result.push(part);
    }
    Output::Sequence(result)
}

fn matrix_rows(node: &Element) -> Option<Vec<Vec<Output>>> {
    if node.ns != Namespace::Math {
        return None;
    }
    match node.name.as_str() {
        "m" => Some(
            node.children
                .iter()
                .filter(|n| n.is(Namespace::Math, "mr"))
                .map(|row| {
                    row.children
                        .iter()
                        .filter(|n| n.is(Namespace::Math, "e"))
                        .map(notation)
                        .collect()
                })
                .collect(),
        ),
        "eqArr" => Some(
            node.children
                .iter()
                .filter(|n| n.is(Namespace::Math, "e"))
                .map(|row| vec![notation(row)])
                .collect(),
        ),
        // A noBar fraction is a vertical stack, including the stack in a binomial.
        // It must never acquire a division bar during import.
        "f" if node
            .child("fPr")
            .is_some_and(|p| p.value("type") == "noBar") =>
        {
            Some(
                ["num", "den"]
                    .iter()
                    .map(|name| vec![node.child(name).map_or(Output::default(), notation)])
                    .collect(),
            )
        }
        _ => None,
    }
}

fn stack(base: Output, side: &str, annotation: Output) -> Output {
    if annotation.is_whitespace() {
        return base;
    }
    if base.is_whitespace() {
        return annotation;
    }
    sequence![
        "⟦ stack: ",
        base.quoted(),
        " ; ",
        side,
        "=",
        annotation.quoted(),
        " ⟧"
    ]
}

#[derive(Default)]
enum Output {
    #[default]
    Empty,
    Text(Arc<str>),
    Sequence(Vec<Self>),
    Quoted(Box<Self>),
}

impl From<String> for Output {
    fn from(value: String) -> Self {
        Self::Text(value.into())
    }
}
impl From<&str> for Output {
    fn from(value: &str) -> Self {
        Self::Text(value.into())
    }
}

impl Output {
    fn quoted(self) -> Self {
        Self::Quoted(Box::new(self))
    }

    // Only distinguish zero, one and multiple characters for script grouping.
    fn char_count(&self) -> usize {
        match self {
            Self::Empty => 0,
            Self::Text(text) => text.chars().take(2).count(),
            Self::Quoted(_) => 2,
            Self::Sequence(parts) => parts
                .iter()
                .fold(0usize, |n, p| (n + p.char_count()).min(2)),
        }
    }
    fn is_empty(&self) -> bool {
        self.char_count() == 0
    }
    fn is_whitespace(&self) -> bool {
        match self {
            Self::Empty => true,
            Self::Text(text) => text.trim().is_empty(),
            Self::Sequence(parts) => parts.iter().all(Self::is_whitespace),
            Self::Quoted(_) => false,
        }
    }

    fn emit(&self, output: &mut String, limit: usize, quotes: usize) -> Result<()> {
        match self {
            Self::Empty => (),
            Self::Text(text) => {
                for c in text.chars() {
                    emit_char(c, output, limit, quotes)?;
                }
            }
            Self::Sequence(parts) => {
                for part in parts {
                    part.emit(output, limit, quotes)?;
                }
            }
            Self::Quoted(part) => {
                emit_char('"', output, limit, quotes)?;
                part.emit(output, limit, quotes + 1)?;
                emit_char('"', output, limit, quotes)?;
            }
        }
        Ok(())
    }
}

// Apply each surrounding JSON string's escaping directly to the bounded sink.
fn emit_char(c: char, output: &mut String, limit: usize, quotes: usize) -> Result<()> {
    if quotes == 0 {
        if c.len_utf8() > limit.saturating_sub(output.len()) {
            return Err(text_limit());
        }
        output.push(c);
        return Ok(());
    }
    let escaped = match c {
        '"' => Some(r#"\""#),
        '\\' => Some("\\\\"),
        '\u{08}' => Some("\\b"),
        '\u{0c}' => Some("\\f"),
        '\n' => Some("\\n"),
        '\r' => Some("\\r"),
        '\t' => Some("\\t"),
        _ => None,
    };
    if let Some(escaped) = escaped {
        for c in escaped.chars() {
            emit_char(c, output, limit, quotes - 1)?;
        }
    } else if c <= '\u{1f}' {
        for c in format!("\\u{:04x}", c as u32).chars() {
            emit_char(c, output, limit, quotes - 1)?;
        }
    } else {
        // Ordinary Unicode characters are unchanged by any number of quotes.
        emit_char(c, output, limit, 0)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_math_emits_with_a_shared_budget() {
        let mut xml = "<m:r><m:t>x</m:t></m:r>".to_owned();
        let mut expected = "x".to_owned();
        // A small ordinary expression exercises both quoting boundaries.
        for _ in 0..3 {
            xml = format!(
                "<m:m><m:mr><m:e><m:limLow><m:e>{xml}</m:e><m:lim><m:r><m:t>n</m:t></m:r></m:lim></m:limLow></m:e></m:mr></m:m>"
            );
            expected = format!(
                "⟦ stack: {} ; below=\"n\" ⟧",
                serde_json::to_string(&expected).unwrap()
            );
            expected = format!("⟦ matrix: {} ⟧", serde_json::to_string(&expected).unwrap());
        }
        let xml = format!(
            "<m:oMath xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\">{xml}</m:oMath>"
        );
        let node = super::super::parse(xml.as_bytes(), 1024).unwrap();
        assert_eq!(extract(&node, expected.len()).unwrap(), expected);
        assert_eq!(
            extract(&node, expected.len() - 1).unwrap_err().code,
            "text_limit"
        );
        let mut partial = String::new();
        assert_eq!(
            notation(&node).emit(&mut partial, 64, 0).unwrap_err().code,
            "text_limit"
        );
        assert!(partial.len() <= 64);
        assert!(expected.starts_with(&partial));
    }

    #[test]
    fn streaming_quotes_match_json_and_count_utf8_bytes() {
        let text = "汉\"\\\n\r\t\u{08}\u{0c}\u{01}";
        let expected = serde_json::to_string(&serde_json::to_string(text).unwrap()).unwrap();
        let output = Output::from(text).quoted().quoted();
        let mut actual = String::new();
        output.emit(&mut actual, expected.len(), 0).unwrap();
        assert_eq!(actual, expected);
        let mut partial = String::new();
        assert_eq!(
            Output::from("汉")
                .emit(&mut partial, 2, 0)
                .unwrap_err()
                .code,
            "text_limit"
        );
        assert!(partial.is_empty());
    }

    #[test]
    fn extended_accents_map_to_combining_marks() {
        for (input, expected) in [
            ("←", "(x)\u{20d6}"),
            ("↔", "(x)\u{20e1}"),
            ("˚", "(x)\u{030a}"),
            ("°", "(x)\u{030a}"),
            ("\u{20db}", "(x)\u{20db}"),
            ("\u{20dc}", "(x)\u{20dc}"),
        ] {
            let xml = format!(
                r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:acc><m:accPr><m:chr m:val="{input}"/></m:accPr><m:e><m:r><m:t>x</m:t></m:r></m:e></m:acc></m:oMath>"#
            );
            let node = super::super::parse(xml.as_bytes(), 1024).unwrap();
            assert_eq!(extract(&node, 128).unwrap(), expected, "{input:?}");
        }
    }
}
