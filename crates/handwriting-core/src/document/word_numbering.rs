use super::Element;
use std::{collections::HashMap, sync::Arc};

#[derive(Clone)]
struct Level {
    start: i64,
    format: Arc<str>,
    text: Arc<str>,
    style: Arc<str>,
    suffix: String,
    restart: Option<usize>,
}
impl Level {
    fn parse(node: &Element) -> Self {
        Self {
            start: node.value("start").parse().unwrap_or(1),
            format: node.value("numFmt").into(),
            text: node.value("lvlText").into(),
            style: node.value("pStyle").into(),
            suffix: match node.value("suff") {
                "nothing" => "",
                "space" => " ",
                _ => "\t",
            }
            .into(),
            restart: node.value("lvlRestart").parse().ok(),
        }
    }
}

#[derive(Default)]
struct Style {
    base: String,
    num: Option<String>,
    level: Option<usize>,
}

#[derive(Default)]
pub(super) struct Numbering {
    lists: HashMap<String, HashMap<usize, Arc<Level>>>,
    counters: HashMap<String, [Option<i64>; 9]>,
    styles: HashMap<String, Style>,
}

fn properties(node: Option<&Element>) -> (Option<String>, Option<usize>) {
    let num = node.and_then(|p| p.child("numPr"));
    (
        num.and_then(|p| p.child("numId"))
            .map(|n| n.attr("val").to_owned()),
        num.and_then(|p| p.child("ilvl"))
            .and_then(|n| n.attr("val").parse::<usize>().ok())
            .map(|n| n.min(8)),
    )
}

impl Numbering {
    pub(super) fn new(numbering: Option<&Element>, styles: Option<&Element>) -> Self {
        let mut result = Self::default();
        if let Some(styles) = styles {
            for style in styles.children.iter().filter(|s| s.word("style")) {
                let (num, level) = properties(style.child("pPr"));
                result.styles.insert(
                    style.attr("styleId").to_owned(),
                    Style {
                        base: style.value("basedOn").to_owned(),
                        num,
                        level,
                    },
                );
            }
        }
        if let Some(root) = numbering {
            let definitions: HashMap<_, _> = root
                .children
                .iter()
                .filter(|n| n.word("abstractNum"))
                .map(|n| {
                    (
                        n.attr("abstractNumId"),
                        n.children
                            .iter()
                            .filter(|n| n.word("lvl"))
                            .filter_map(|n| {
                                n.attr("ilvl")
                                    .parse::<usize>()
                                    .ok()
                                    .filter(|v| *v < 9)
                                    .map(|i| (i, Arc::new(Level::parse(n))))
                            })
                            .collect::<HashMap<_, _>>(),
                    )
                })
                .collect();
            for num in root.children.iter().filter(|n| n.word("num")) {
                let Some(mut levels) = definitions.get(num.value("abstractNumId")).cloned() else {
                    continue;
                };
                for override_node in num.children.iter().filter(|n| n.word("lvlOverride")) {
                    let Ok(level) = override_node.attr("ilvl").parse::<usize>() else {
                        continue;
                    };
                    if level >= 9 {
                        continue;
                    }
                    if let Some(node) = override_node.child("lvl") {
                        let mut spec = Level::parse(node);
                        if spec.style.is_empty()
                            && let Some(original) = levels.get(&level)
                        {
                            spec.style = original.style.clone();
                        }
                        levels.insert(level, Arc::new(spec));
                    }
                    if let Some(value) = levels.get_mut(&level)
                        && let Ok(start) = override_node.value("startOverride").parse()
                    {
                        // A restart changes only the counter. Share the potentially
                        // long format strings even when this level is copied.
                        Arc::make_mut(value).start = start;
                    }
                }
                result.lists.insert(num.attr("numId").to_owned(), levels);
            }
        }
        result
    }

    pub(super) fn prefix(&mut self, paragraph: &Element) -> String {
        let props = paragraph.child("pPr");
        let (mut num, explicit_level) = properties(props);
        let mut inherited_level = None;
        let mut style_name = props.map_or("", |p| p.value("pStyle"));
        let mut style_chain = Vec::new();
        for _ in 0..32 {
            if style_name.is_empty() || style_chain.contains(&style_name) {
                break;
            }
            style_chain.push(style_name);
            let Some(style) = self.styles.get(style_name) else {
                break;
            };
            if num.is_none() {
                num.clone_from(&style.num);
            }
            if inherited_level.is_none() {
                inherited_level = style.level;
            }
            style_name = &style.base;
        }
        let Some(num) = num.filter(|n| n != "0") else {
            return String::new();
        };
        let Some(levels) = self.lists.get(&num) else {
            return String::new();
        };
        // Direct paragraph properties win. A style's numbering level instead
        // comes from lvl/pStyle, including a custom style's nearest base.
        let associated_level = style_chain.iter().find_map(|style| {
            levels
                .iter()
                .filter(|(_, spec)| spec.style.as_ref() == *style)
                .map(|(level, _)| *level)
                .min()
        });
        let level = explicit_level
            .or(associated_level)
            .or(inherited_level)
            .unwrap_or(0);
        let Some(spec) = levels.get(&level) else {
            return String::new();
        };
        let values = self.counters.entry(num).or_insert([None; 9]);
        values[level] = Some(values[level].map_or(spec.start, |n| n.saturating_add(1)));
        for (i, value) in values.iter_mut().enumerate().skip(level + 1) {
            if levels
                .get(&i)
                .is_some_and(|l| l.restart.is_none_or(|r| r != 0 && level < r))
            {
                *value = None;
            }
        }
        if spec.format.as_ref() == "none" {
            return String::new();
        }
        let mut prefix = if spec.format.as_ref() == "bullet" {
            "•".to_owned()
        } else {
            spec.text.to_string()
        };
        for i in (0..9).rev() {
            if let Some(l) = levels.get(&i) {
                prefix = prefix.replace(
                    &format!("%{}", i + 1),
                    &format_number(values[i].unwrap_or(l.start), &l.format),
                );
            }
        }
        prefix.push_str(&spec.suffix);
        prefix
    }
}

fn format_number(value: i64, format: &str) -> String {
    if value <= 0 {
        return value.to_string();
    }
    match format {
        "lowerLetter" | "upperLetter" => {
            let mut n = value as u64;
            let mut chars = vec![];
            while n > 0 {
                n -= 1;
                chars.push((b'a' + (n % 26) as u8) as char);
                n /= 26;
            }
            let text: String = chars.into_iter().rev().collect();
            if format == "upperLetter" {
                text.to_uppercase()
            } else {
                text
            }
        }
        "lowerRoman" | "upperRoman" if value < 4000 => {
            let mut n = value;
            let mut text = String::new();
            for (value, digit) in [
                (1000, "M"),
                (900, "CM"),
                (500, "D"),
                (400, "CD"),
                (100, "C"),
                (90, "XC"),
                (50, "L"),
                (40, "XL"),
                (10, "X"),
                (9, "IX"),
                (5, "V"),
                (4, "IV"),
                (1, "I"),
            ] {
                while n >= value {
                    text.push_str(digit);
                    n -= value;
                }
            }
            if format == "lowerRoman" {
                text.to_lowercase()
            } else {
                text
            }
        }
        "decimalZero" => format!("{value:02}"),
        _ => value.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_instances_share_definition_text_even_with_restart_overrides() {
        let root = super::super::parse(br#"<w:numbering xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
            <w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0"><w:numFmt w:val="decimal"/><w:lvlText w:val="shared %1."/></w:lvl></w:abstractNum>
            <w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num>
            <w:num w:numId="2"><w:abstractNumId w:val="0"/></w:num>
            <w:num w:numId="3"><w:abstractNumId w:val="0"/><w:lvlOverride w:ilvl="0"><w:startOverride w:val="8"/></w:lvlOverride></w:num>
        </w:numbering>"#, 100).unwrap();
        let numbering = Numbering::new(Some(&root), None);
        let original = &numbering.lists["1"][&0];
        let shared = &numbering.lists["2"][&0];
        let restarted = &numbering.lists["3"][&0];
        assert!(Arc::ptr_eq(original, shared));
        assert!(!Arc::ptr_eq(original, restarted));
        assert!(Arc::ptr_eq(&original.text, &restarted.text));
        assert!(Arc::ptr_eq(&original.format, &restarted.format));
        assert_eq!((original.start, restarted.start), (1, 8));
    }
}
