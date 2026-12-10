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
    legal: bool,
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
            legal: node.child("isLgl").is_some_and(Element::enabled),
        }
    }
}

#[derive(Default)]
struct Style {
    base: String,
    numbering: bool,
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

type Levels = HashMap<usize, Arc<Level>>;

struct Definition<'a> {
    link: &'a str,
    levels: Levels,
}

// Links alternate between abstract definitions, named numbering styles and
// concrete list instances. Bound both link and basedOn traversal and reject
// cycles; counters always belong to the originally requested concrete numId.
fn resolve_list(
    id: &str,
    instances: &HashMap<&str, &Element>,
    definitions: &HashMap<&str, Definition<'_>>,
    styles: &HashMap<String, Style>,
    path: &mut Vec<String>,
) -> Option<Levels> {
    if path.len() >= 32 || path.iter().any(|seen| seen == id) {
        return None;
    }
    path.push(id.to_owned());
    let num = instances.get(id)?;
    let definition = definitions.get(num.value("abstractNumId"))?;
    let mut levels = if definition.link.is_empty() {
        definition.levels.clone()
    } else {
        let target = numbering_style_num(definition.link, styles)?;
        let mut levels = resolve_list(target, instances, definitions, styles, path)?;
        levels.extend(definition.levels.clone());
        levels
    };
    apply_overrides(&mut levels, num);
    path.pop();
    Some(levels)
}

fn numbering_style_num<'a>(
    mut name: &'a str,
    styles: &'a HashMap<String, Style>,
) -> Option<&'a str> {
    let mut seen = Vec::new();
    for _ in 0..32 {
        if name.is_empty() || seen.contains(&name) {
            return None;
        }
        seen.push(name);
        let style = styles.get(name).filter(|s| s.numbering)?;
        if let Some(num) = &style.num {
            return Some(num);
        }
        name = &style.base;
    }
    None
}

fn apply_overrides(levels: &mut Levels, num: &Element) {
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
            // Restart only the counter and share definition text.
            Arc::make_mut(value).start = start;
        }
    }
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
                        numbering: style.attr("type") == "numbering",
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
                        Definition {
                            link: n.value("numStyleLink"),
                            levels: n
                                .children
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
                        },
                    )
                })
                .collect();
            let instances: HashMap<_, _> = root
                .children
                .iter()
                .filter(|n| n.word("num"))
                .map(|n| (n.attr("numId"), n))
                .collect();
            for id in instances.keys() {
                if let Some(levels) = resolve_list(
                    id,
                    &instances,
                    &definitions,
                    &result.styles,
                    &mut Vec::new(),
                ) {
                    result.lists.insert((*id).to_owned(), levels);
                }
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
                    &format_number(
                        values[i].unwrap_or(l.start),
                        if spec.legal { "decimal" } else { &l.format },
                    ),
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
    fn legal_numbering_uses_decimal_for_every_placeholder_at_that_level() {
        for (flag, expected) in [
            ("<w:isLgl/>", "2.3.4 "),
            ("<w:isLgl w:val=\"true\"/>", "2.3.4 "),
            ("<w:isLgl w:val=\"0\"/>", "II.c.04 "),
            ("<w:isLgl w:val=\"false\"/>", "II.c.04 "),
            ("", "II.c.04 "),
        ] {
            let root = xml(
                "numbering",
                &format!(
                    r#"
                <w:abstractNum w:abstractNumId="1">
                    <w:lvl w:ilvl="0"><w:start w:val="2"/><w:numFmt w:val="upperRoman"/><w:lvlText w:val="%1"/><w:suff w:val="space"/></w:lvl>
                    <w:lvl w:ilvl="1"><w:start w:val="3"/><w:numFmt w:val="lowerLetter"/><w:lvlText w:val="%1.%2"/><w:suff w:val="space"/></w:lvl>
                    <w:lvl w:ilvl="2"><w:start w:val="4"/><w:numFmt w:val="decimalZero"/><w:lvlText w:val="%1.%2.%3"/><w:suff w:val="space"/>{flag}</w:lvl>
                </w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="1"/></w:num>
            "#
                ),
            );
            let mut numbering = Numbering::new(Some(&root), None);
            assert_eq!(numbering.prefix(&item("1", 0)), "II ");
            assert_eq!(numbering.prefix(&item("1", 1)), "II.c ");
            assert_eq!(numbering.prefix(&item("1", 2)), expected);
        }
    }

    fn xml(name: &str, body: &str) -> Element {
        super::super::parse(format!("<w:{name} xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">{body}</w:{name}>").as_bytes(), 1024).unwrap()
    }

    fn item(num: &str, level: usize) -> Element {
        xml(
            "p",
            &format!(
                "<w:pPr><w:numPr><w:numId w:val=\"{num}\"/><w:ilvl w:val=\"{level}\"/></w:numPr></w:pPr>"
            ),
        )
    }

    #[test]
    fn numbering_style_links_resolve_and_keep_instance_overrides_and_counters() {
        let root = xml(
            "numbering",
            r#"
            <w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0"><w:numFmt w:val="decimal"/><w:lvlText w:val="%1."/><w:suff w:val="space"/></w:lvl></w:abstractNum>
            <w:abstractNum w:abstractNumId="1"><w:numStyleLink w:val="Named"/></w:abstractNum>
            <w:abstractNum w:abstractNumId="2"><w:numStyleLink w:val="Alias"/></w:abstractNum>
            <w:num w:numId="10"><w:abstractNumId w:val="0"/><w:lvlOverride w:ilvl="0"><w:startOverride w:val="3"/></w:lvlOverride></w:num>
            <w:num w:numId="11"><w:abstractNumId w:val="1"/></w:num>
            <w:num w:numId="12"><w:abstractNumId w:val="2"/><w:lvlOverride w:ilvl="0"><w:startOverride w:val="8"/></w:lvlOverride></w:num>
            <w:num w:numId="13"><w:abstractNumId w:val="2"/><w:lvlOverride w:ilvl="0"><w:lvl w:ilvl="0"><w:numFmt w:val="upperLetter"/><w:lvlText w:val="%1)"/><w:suff w:val="space"/></w:lvl></w:lvlOverride></w:num>
        "#,
        );
        let styles = xml(
            "styles",
            r#"
            <w:style w:type="numbering" w:styleId="Named"><w:pPr><w:numPr><w:numId w:val="10"/></w:numPr></w:pPr></w:style>
            <w:style w:type="numbering" w:styleId="Alias"><w:basedOn w:val="AliasBase"/></w:style>
            <w:style w:type="numbering" w:styleId="AliasBase"><w:pPr><w:numPr><w:numId w:val="11"/></w:numPr></w:pPr></w:style>
        "#,
        );
        let mut numbering = Numbering::new(Some(&root), Some(&styles));
        assert_eq!(numbering.prefix(&item("11", 0)), "3. ");
        assert_eq!(numbering.prefix(&item("12", 0)), "8. ");
        assert_eq!(numbering.prefix(&item("11", 0)), "4. ");
        assert_eq!(numbering.prefix(&item("10", 0)), "3. ");
        assert_eq!(numbering.prefix(&item("12", 0)), "9. ");
        assert_eq!(numbering.prefix(&item("13", 0)), "A) ");
        assert!(Arc::ptr_eq(
            &numbering.lists["11"][&0].text,
            &numbering.lists["12"][&0].text
        ));
    }

    #[test]
    fn numbering_style_links_reject_missing_targets_and_cycles() {
        let root = xml(
            "numbering",
            r#"
            <w:abstractNum w:abstractNumId="0"><w:numStyleLink w:val="Loop"/></w:abstractNum>
            <w:abstractNum w:abstractNumId="1"><w:numStyleLink w:val="Missing"/></w:abstractNum>
            <w:abstractNum w:abstractNumId="2"><w:numStyleLink w:val="StyleLoop"/></w:abstractNum>
            <w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num>
            <w:num w:numId="2"><w:abstractNumId w:val="1"/></w:num>
            <w:num w:numId="3"><w:abstractNumId w:val="2"/></w:num>
        "#,
        );
        let styles = xml(
            "styles",
            r#"
            <w:style w:type="numbering" w:styleId="Loop"><w:pPr><w:numPr><w:numId w:val="1"/></w:numPr></w:pPr></w:style>
            <w:style w:type="numbering" w:styleId="StyleLoop"><w:basedOn w:val="Other"/></w:style>
            <w:style w:type="numbering" w:styleId="Other"><w:basedOn w:val="StyleLoop"/></w:style>
        "#,
        );
        let mut numbering = Numbering::new(Some(&root), Some(&styles));
        for num in ["1", "2", "3"] {
            assert_eq!(numbering.prefix(&item(num, 0)), "");
        }
    }

    #[test]
    fn numbering_style_link_traversal_has_a_depth_bound() {
        let mut definitions = String::new();
        let mut styles = String::new();
        for i in 0..33 {
            definitions.push_str(&format!("<w:abstractNum w:abstractNumId=\"{i}\"><w:numStyleLink w:val=\"s{i}\"/></w:abstractNum><w:num w:numId=\"{i}\"><w:abstractNumId w:val=\"{i}\"/></w:num>"));
            styles.push_str(&format!("<w:style w:type=\"numbering\" w:styleId=\"s{i}\"><w:pPr><w:numPr><w:numId w:val=\"{}\"/></w:numPr></w:pPr></w:style>", i + 1));
        }
        definitions.push_str(r#"<w:abstractNum w:abstractNumId="33"><w:lvl w:ilvl="0"><w:numFmt w:val="decimal"/><w:lvlText w:val="%1"/></w:lvl></w:abstractNum><w:num w:numId="33"><w:abstractNumId w:val="33"/></w:num>"#);
        let mut numbering = Numbering::new(
            Some(&xml("numbering", &definitions)),
            Some(&xml("styles", &styles)),
        );
        assert_eq!(numbering.prefix(&item("1", 0)), "");
        assert_eq!(numbering.prefix(&item("2", 0)), "1\t");
    }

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
