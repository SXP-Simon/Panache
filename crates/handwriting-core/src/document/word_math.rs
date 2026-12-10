use super::{Element, Namespace};

// Emit the same editable notation accepted by the text parser. Never turn a
// fraction or script into juxtaposed text (a/b and ab have different meanings).
pub(super) fn extract(node: &Element) -> String {
    if node.ignored() || node.name.ends_with("Pr") || node.name == "ctrlPr" {
        return String::new();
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
        return String::new();
    }
    if node.name == "t" && matches!(node.ns, Namespace::Math | Namespace::Word) {
        return node.text.clone();
    }
    let part = |name: &str| node.child(name).map_or(String::new(), extract);
    let base = || {
        let value = part("e");
        if value.chars().count() > 1 {
            format!("({value})")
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
            return matrix("matrix", &rows);
        }
        match node.name.as_str() {
            "f" => return format!("({})/({})", part("num"), part("den")),
            "rad" => {
                let degree = part("deg");
                return if degree.is_empty()
                    || node
                        .child("radPr")
                        .and_then(|p| p.child("degHide"))
                        .is_some_and(Element::enabled)
                {
                    format!("√({})", part("e"))
                } else {
                    format!("\\sqrt[{degree}]{{{}}}", part("e"))
                };
            }
            "sSup" => return format!("{}^{{{}}}", base(), part("sup")),
            "sSub" => return format!("{}_{{{}}}", base(), part("sub")),
            "sSubSup" => return format!("{}_{{{}}}^{{{}}}", base(), part("sub"), part("sup")),
            "sPre" => return format!("_{{{}}}^{{{}}}{}", part("sub"), part("sup"), base()),
            "nary" => {
                let mut result = prop("naryPr", "chr", "∫");
                for (tag, symbol, hide) in [("sub", '_', "subHide"), ("sup", '^', "supHide")] {
                    let value = part(tag);
                    if !value.is_empty()
                        && !node
                            .child("naryPr")
                            .and_then(|p| p.child(hide))
                            .is_some_and(Element::enabled)
                    {
                        result.push_str(&format!("{symbol}{{{value}}}"));
                    }
                }
                result.push_str(&base());
                return result;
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
                        if kind == "cases" && rows.iter().any(|row| row.len() > 2) {
                            return format!("{begin}{}{end}", matrix("matrix", &rows));
                        }
                        return matrix(kind, &rows);
                    }
                }
                return format!(
                    "{}{}{}",
                    begin,
                    node.children
                        .iter()
                        .filter(|n| n.name == "e")
                        .map(extract)
                        .collect::<Vec<_>>()
                        .join(&prop("dPr", "sepChr", "|")),
                    end
                );
            }
            "func" => return format!("{}({})", part("fName"), part("e")),
            "limLow" => return stack(&part("e"), "below", &part("lim")),
            "limUpp" => return stack(&part("e"), "above", &part("lim")),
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
                        String::new()
                    } else {
                        // Preserve a token boundary without exposing the hidden base.
                        " ".to_owned()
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
                return stack(&part("e"), side, &prop("groupChrPr", "chr", "⏟"));
            }
            "acc" => {
                let mark = prop("accPr", "chr", "\u{0302}");
                let mark = match mark.as_str() {
                    "→" => "\u{20d7}",
                    "^" | "ˆ" => "\u{0302}",
                    "~" | "˜" => "\u{0303}",
                    _ => &mark,
                };
                if mark.is_empty() {
                    return part("e");
                }
                if mark.chars().count() == 1 && "\u{0304}\u{0305}\u{0302}\u{20d7}\u{0307}\u{0308}\u{0303}\u{0332}\u{0306}\u{0301}\u{0300}\u{030c}".contains(mark) {
                    return format!("({}){mark}", part("e"));
                }
                return stack(&part("e"), "above", mark);
            }
            "bar" => {
                return format!(
                    "({}){}",
                    part("e"),
                    if prop("barPr", "pos", "top") == "bot" {
                        "\u{0332}"
                    } else {
                        "\u{0305}"
                    }
                );
            }
            _ => (),
        }
    }
    node.selected_children().iter().map(extract).collect()
}

// Quoted fields protect cell separators, empty entries and nested structures.
fn quoted(value: &str) -> String {
    serde_json::to_string(value).expect("strings serialize to JSON")
}

fn matrix(kind: &str, rows: &[Vec<String>]) -> String {
    let rows = rows
        .iter()
        .map(|row| {
            let mut cells = row.iter().map(|cell| quoted(cell)).collect::<Vec<_>>();
            // The editable cases grammar has value and condition columns. An
            // equation system has no conditions, so keep that column empty.
            if kind == "cases" && cells.len() == 1 {
                cells.push(quoted(""));
            }
            cells.join("  ")
        })
        .collect::<Vec<_>>();
    format!("⟦ {kind}: {} ⟧", rows.join(" ; "))
}

fn matrix_rows(node: &Element) -> Option<Vec<Vec<String>>> {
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
                        .map(extract)
                        .collect()
                })
                .collect(),
        ),
        "eqArr" => Some(
            node.children
                .iter()
                .filter(|n| n.is(Namespace::Math, "e"))
                .map(|row| vec![extract(row)])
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
                    .map(|name| vec![node.child(name).map_or(String::new(), extract)])
                    .collect(),
            )
        }
        _ => None,
    }
}

fn stack(base: &str, side: &str, annotation: &str) -> String {
    if annotation.trim().is_empty() {
        return base.to_owned();
    }
    if base.trim().is_empty() {
        return annotation.to_owned();
    }
    format!(
        "⟦ stack: {} ; {side}={} ⟧",
        quoted(base),
        quoted(annotation)
    )
}
