use super::{Element, Namespace};

// Emit the same editable notation accepted by the text parser. Never turn a
// fraction or script into juxtaposed text (a/b and ab have different meanings).
pub(super) fn extract(node: &Element) -> String {
    if node.ignored() || node.name.ends_with("Pr") || node.name == "ctrlPr" {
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
            "sPre" => return format!("_{{{}}}^{{{}}}{}", part("sub"), part("sup"), part("e")),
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
                result.push_str(&part("e"));
                return result;
            }
            "d" => {
                return format!(
                    "{}{}{}",
                    prop("dPr", "begChr", "("),
                    node.children
                        .iter()
                        .filter(|n| n.name == "e")
                        .map(extract)
                        .collect::<Vec<_>>()
                        .join(&prop("dPr", "sepChr", "|")),
                    prop("dPr", "endChr", ")")
                );
            }
            "m" => {
                let rows = node
                    .children
                    .iter()
                    .filter(|n| n.name == "mr")
                    .map(|r| {
                        r.children
                            .iter()
                            .filter(|n| n.name == "e")
                            .map(extract)
                            .collect::<Vec<_>>()
                            .join("  ")
                    })
                    .collect::<Vec<_>>();
                return format!("⟦ matrix: {} ⟧", rows.join(" ; "));
            }
            "limLow" => return format!("{}_{{{}}}", part("e"), part("lim")),
            "limUpp" => return format!("{}^{{{}}}", part("e"), part("lim")),
            "eqArr" => {
                return node
                    .children
                    .iter()
                    .filter(|n| n.name == "e")
                    .map(extract)
                    .collect::<Vec<_>>()
                    .join(" ; ");
            }
            "acc" => return format!("({}){}", part("e"), prop("accPr", "chr", "\u{0302}")),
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
