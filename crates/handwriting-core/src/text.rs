//! 2026-10-12：有限公式节点，避免动态私用区字符和全局注册表。
#![forbid(clippy::too_many_arguments)]

#[derive(Debug, Clone, PartialEq)]
pub enum Node {
    Char(char),
    Fraction(Vec<Node>, Vec<Node>),
    Radical(Vec<Node>, Vec<Node>),
    Binomial(Vec<Node>, Vec<Node>),
    StyledBinomial {
        upper: Vec<Node>,
        lower: Vec<Node>,
        left: BinomDelimiter,
        right: BinomDelimiter,
    },
    InferenceRule(InferenceRule),
    VerticalArrow(VerticalArrow),
    Scripts {
        upper: Vec<Node>,
        lower: Vec<Node>,
    },
    Accent(Vec<Node>, char),
    Arrow(Arrow),
    Boxed {
        body: Vec<Node>,
        style: BoxStyle,
    },
    Stack {
        base: Vec<Node>,
        above: Vec<Node>,
        below: Vec<Node>,
    },
    EvalBar {
        body: Vec<Node>,
        lower: Vec<Node>,
        upper: Vec<Node>,
        double: bool,
    },
    HorizontalBrace {
        over: bool,
        body: Vec<Node>,
        label: Vec<Node>,
    },
    Cancel {
        body: Vec<Node>,
        style: CancelStyle,
    },
    Prescript {
        base: Vec<Node>,
        above: Vec<Node>,
        below: Vec<Node>,
    },
    Table(Table),
    Circuit(circuit::Circuit),
    Diagram(diagram::Diagram),
    Image {
        alt: String,
        data: String,
    },
    Break,
    Newline,
    RightAlign,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableRule {
    None,
    Solid,
    Dashed,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    pub kind: TableKind,
    pub rows: Vec<Vec<Vec<Node>>>,
    pub vertical: Vec<TableRule>,
    pub horizontal: Vec<TableRule>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableKind {
    Grid,
    Matrix,
    Parentheses,
    Brackets,
    Braces,
    Determinant,
    Norm,
    Cases,
    RightCases,
}
pub mod circuit;
pub mod diagram;
pub(crate) mod literal;
mod math;
mod structured;
mod table;
pub use structured::{
    Arrow, ArrowKind, BinomDelimiter, BoxStyle, CancelStyle, InferBarStyle, InferenceRule,
    VerticalArrow, VerticalArrowKind,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum SlashScripts {
    Legacy,
    Denominator,
    Symmetric,
}

pub(crate) fn is_cjk_prose_char(c: char) -> bool {
    matches!(
        c as u32,
        0x2e80..=0xa4cf
            | 0xac00..=0xd7af
            | 0xf900..=0xfaff
            | 0xff00..=0xffef
            | 0x20000..=0x323af
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum RootSyntax {
    Legacy,
    General,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum EvalSyntax {
    Legacy,
    General,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum BinomSyntax {
    Legacy,
    General,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum CancelSyntax {
    Legacy,
    General,
}

/// 同一版式的行内语法选项随子表达式递归传递。
#[derive(Clone, Copy)]
pub(crate) struct InlineSyntax {
    pub(crate) slash_scripts: SlashScripts,
    pub(crate) root: RootSyntax,
    pub(crate) eval: EvalSyntax,
    pub(crate) binom: BinomSyntax,
    pub(crate) cancel: CancelSyntax,
}

impl InlineSyntax {
    const CURRENT: Self = Self {
        slash_scripts: SlashScripts::Symmetric,
        root: RootSyntax::General,
        eval: EvalSyntax::General,
        binom: BinomSyntax::General,
        cancel: CancelSyntax::General,
    };
}

fn normalize_with_utf16_spans(text: &str, preserve_indent: bool) -> (String, Vec<[u32; 2]>) {
    let mut out = String::with_capacity(text.len());
    let mut spans = Vec::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    let mut utf16 = 0u32;
    while let Some(c) = chars.next() {
        let (start, end) = if c == '\r' && chars.peek() == Some(&'\n') {
            chars.next();
            let s = utf16;
            utf16 = utf16.saturating_add(2);
            (s, utf16)
        } else {
            let s = utf16;
            utf16 = utf16.saturating_add(c.len_utf16() as u32);
            (s, utf16)
        };
        let span = [start, end];
        match c {
            '\r' => {
                out.push('\n');
                spans.push(span);
            }
            '\u{200b}' | '\u{200c}' | '\u{200d}' | '\u{feff}' => (),
            '\u{a0}' | '\u{2002}' | '\u{2003}' | '\u{2009}' | '\u{202f}' => {
                out.push(' ');
                spans.push(span);
            }
            '\u{3000}' if !preserve_indent => {
                out.push_str("  ");
                spans.push(span);
                spans.push(span);
            }
            '∣' => {
                out.push('|');
                spans.push(span);
            }
            '∥' => {
                out.push_str("||");
                spans.push(span);
                spans.push(span);
            }
            '∶' => {
                out.push(':');
                spans.push(span);
            }
            // 2026-10-15：部分手写字体的 U+2212 无墨迹；使用实际手写连字符保住减法语义。
            '−' => {
                out.push('-');
                spans.push(span);
            }
            '\u{212b}' | '\u{00c5}' => {
                out.push_str("A\u{030a}");
                spans.push(span);
                spans.push(span);
            }
            '\u{00e5}' => {
                out.push_str("a\u{030a}");
                spans.push(span);
                spans.push(span);
            }
            _ => {
                out.push(c);
                spans.push(span);
            }
        }
    }
    debug_assert_eq!(out.chars().count(), spans.len());
    (out, spans)
}

pub(crate) fn parse_node_utf16_ranges(
    text: &str,
    english_spacing: bool,
    preserve_indent: bool,
    label_syntax: circuit::LabelSyntax,
    syntax: InlineSyntax,
) -> Option<Vec<[u32; 2]>> {
    if english_spacing || literal::spans(text).next().is_some() {
        return None;
    }
    let (norm, char_spans) = normalize_with_utf16_spans(text, preserve_indent);
    if !crate::inline_document::image_payloads_legacy(&norm).is_empty() {
        return None;
    }
    let env_spans = circuit::environment_spans(&norm);
    if env_spans.is_empty() {
        let (nodes, out_spans) = parse_document_spanned(&norm, Some(&char_spans), syntax);
        debug_assert_eq!(nodes.len(), out_spans.len());
        return Some(out_spans);
    }
    let byte_to_char = |target: usize| norm[..target].chars().count();
    let mut out_spans = Vec::new();
    let mut previous = 0usize;
    for (start, end) in env_spans {
        let prev_c = byte_to_char(previous);
        let start_c = byte_to_char(start);
        let end_c = byte_to_char(end);
        out_spans.extend(
            parse_document_spanned(
                &norm[previous..start],
                Some(&char_spans[prev_c..start_c]),
                syntax,
            )
            .1,
        );
        if circuit::parse_with_label_syntax(&norm[start..end], label_syntax).is_some() {
            if start_c < end_c {
                out_spans.push([char_spans[start_c][0], char_spans[end_c - 1][1]]);
            }
        } else {
            out_spans.extend_from_slice(&char_spans[start_c..end_c]);
        }
        previous = end;
    }
    let prev_c = byte_to_char(previous);
    out_spans
        .extend(parse_document_spanned(&norm[previous..], Some(&char_spans[prev_c..]), syntax).1);
    Some(out_spans)
}

pub fn normalize(text: &str, english_spacing: bool) -> String {
    normalize_prepared(text, english_spacing, false)
}

pub(crate) fn normalize_prepared(text: &str, english: bool, preserve_indent: bool) -> String {
    normalize_prepared_with_syntax(text, english, preserve_indent, CancelSyntax::General)
}

pub(crate) fn normalize_prepared_with_syntax(
    text: &str,
    english: bool,
    preserve_indent: bool,
    cancel_syntax: CancelSyntax,
) -> String {
    literal::normalize(text, |masked| {
        normalize_for_layout_with_syntax(masked, english, preserve_indent, cancel_syntax)
    })
}

#[cfg(test)]
pub(crate) fn normalize_for_layout(
    text: &str,
    english_spacing: bool,
    preserve_indent: bool,
) -> String {
    normalize_for_layout_with_syntax(
        text,
        english_spacing,
        preserve_indent,
        CancelSyntax::General,
    )
}

pub(crate) fn normalize_for_layout_with_syntax(
    text: &str,
    english_spacing: bool,
    preserve_indent: bool,
    cancel_syntax: CancelSyntax,
) -> String {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut s = String::new();
    for c in text.chars() {
        match c {
            '\u{200b}' | '\u{200c}' | '\u{200d}' | '\u{feff}' => (),
            '\u{a0}' | '\u{2002}' | '\u{2003}' | '\u{2009}' | '\u{202f}' => s.push(' '),
            '\u{3000}' if !preserve_indent => s.push_str("  "),
            '∣' => s.push('|'),
            '∥' => s.push_str("||"),
            '∶' => s.push(':'),
            // 2026-10-15：部分手写字体的 U+2212 无墨迹；使用实际手写连字符保住减法语义。
            '−' => s.push('-'),
            '\u{212b}' | '\u{00c5}' => s.push_str("A\u{030a}"),
            '\u{00e5}' => s.push_str("a\u{030a}"),
            _ => s.push(c),
        }
    }
    if !english_spacing {
        return s;
    }
    fn english(s: &str) -> bool {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || ".,!?;:'\"()-_".contains(c))
    }
    fn spaced(s: &str, out: &mut String) {
        let mut words = s.split(' ').peekable();
        while let Some(word) = words.next() {
            out.push_str(word);
            if let Some(next) = words.peek() {
                out.push_str(if english(word) && english(next) {
                    "  "
                } else {
                    " "
                });
            }
        }
    }
    s.split('\n')
        .map(|line| {
            // 2026-10-20：双空格是表格列边界，不能被英文词距选项再次翻倍。
            let chars: Vec<_> = line.chars().collect();
            let pairs = bracket_matches(&chars);
            let mut index = 0;
            let mut start = 0;
            let mut out = String::new();
            while index < chars.len() {
                if chars[index] == '⟦' {
                    let end = pairs[index].unwrap_or(chars.len());
                    let content = &chars[index + 1..end];
                    if structured::header_with_syntax(content, cancel_syntax).is_some() {
                        spaced(&chars[start..index].iter().collect::<String>(), &mut out);
                        let next = (end + 1).min(chars.len());
                        out.extend(&chars[index..next]);
                        index = next;
                        start = index;
                        continue;
                    }
                    if end < chars.len()
                        && table::parse(
                            content,
                            0,
                            InlineSyntax {
                                cancel: cancel_syntax,
                                ..InlineSyntax::CURRENT
                            },
                        )
                        .is_some()
                    {
                        return line.to_owned();
                    }
                    if end < chars.len() {
                        index = end;
                    }
                }
                index += 1;
            }
            if start == 0 {
                spaced(line, &mut out);
            } else {
                spaced(&chars[start..].iter().collect::<String>(), &mut out);
            }
            out
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn parse(text: &str) -> Vec<Node> {
    parse_with_syntax(
        text,
        SlashScripts::Symmetric,
        RootSyntax::General,
        EvalSyntax::General,
        BinomSyntax::General,
        CancelSyntax::General,
    )
}

pub(crate) fn parse_with_slash_scripts(text: &str, slash_scripts: SlashScripts) -> Vec<Node> {
    parse_with_syntax(
        text,
        slash_scripts,
        RootSyntax::General,
        EvalSyntax::General,
        BinomSyntax::General,
        CancelSyntax::General,
    )
}

pub(crate) fn parse_with_syntax(
    text: &str,
    slash_scripts: SlashScripts,
    root_syntax: RootSyntax,
    eval_syntax: EvalSyntax,
    binom_syntax: BinomSyntax,
    cancel_syntax: CancelSyntax,
) -> Vec<Node> {
    parse_with_literal_frames(
        text,
        circuit::LabelSyntax::ExtendedCircuit,
        slash_scripts,
        root_syntax,
        eval_syntax,
        binom_syntax,
        cancel_syntax,
    )
}

pub(crate) fn contains_box(nodes: &[Node]) -> bool {
    nodes.iter().any(|node| match node {
        Node::Boxed { .. } => true,
        Node::Accent(body, _) | Node::Cancel { body, .. } => contains_box(body),
        Node::Fraction(a, b)
        | Node::Radical(a, b)
        | Node::Binomial(a, b)
        | Node::StyledBinomial {
            upper: a, lower: b, ..
        } => contains_box(a) || contains_box(b),
        Node::InferenceRule(rule) => {
            rule.premises.iter().any(|p| contains_box(p))
                || contains_box(&rule.conclusion)
                || contains_box(&rule.left)
                || contains_box(&rule.right)
        }
        Node::VerticalArrow(va) => contains_box(&va.left) || contains_box(&va.right),
        Node::Scripts { upper, lower } => contains_box(upper) || contains_box(lower),
        Node::Arrow(arrow) => contains_box(&arrow.above) || contains_box(&arrow.below),
        Node::Stack { base, above, below } | Node::Prescript { base, above, below } => {
            contains_box(base) || contains_box(above) || contains_box(below)
        }
        Node::EvalBar {
            body, lower, upper, ..
        } => contains_box(body) || contains_box(lower) || contains_box(upper),
        Node::HorizontalBrace { body, label, .. } => contains_box(body) || contains_box(label),
        Node::Table(table) => table.rows.iter().flatten().any(|cell| contains_box(cell)),
        Node::Circuit(circuit) => circuit
            .decorations
            .iter()
            .map(|node| &node.text)
            .chain(
                circuit
                    .segments
                    .iter()
                    .flat_map(|segment| &segment.labels)
                    .map(|label| &label.text),
            )
            .any(|label| label.contains('⟦') && contains_box(&parse(label))),
        _ => false,
    })
}

pub(crate) fn contains_prescript(nodes: &[Node]) -> bool {
    nodes.iter().any(|node| match node {
        Node::Prescript { .. } => true,
        Node::Accent(body, _) | Node::Boxed { body, .. } | Node::Cancel { body, .. } => {
            contains_prescript(body)
        }
        Node::Fraction(a, b) | Node::Radical(a, b) => {
            contains_prescript(a) || contains_prescript(b)
        }
        Node::Scripts { upper, lower } => contains_prescript(upper) || contains_prescript(lower),
        Node::Arrow(arrow) => contains_prescript(&arrow.above) || contains_prescript(&arrow.below),
        Node::Stack { base, above, below } => {
            contains_prescript(base) || contains_prescript(above) || contains_prescript(below)
        }
        Node::EvalBar {
            body, lower, upper, ..
        } => contains_prescript(body) || contains_prescript(lower) || contains_prescript(upper),
        Node::HorizontalBrace { body, label, .. } => {
            contains_prescript(body) || contains_prescript(label)
        }
        Node::Binomial(a, b)
        | Node::StyledBinomial {
            upper: a, lower: b, ..
        } => contains_prescript(a) || contains_prescript(b),
        Node::InferenceRule(rule) => {
            rule.premises.iter().any(|p| contains_prescript(p))
                || contains_prescript(&rule.conclusion)
                || contains_prescript(&rule.left)
                || contains_prescript(&rule.right)
        }
        Node::VerticalArrow(va) => contains_prescript(&va.left) || contains_prescript(&va.right),
        Node::Table(table) => table
            .rows
            .iter()
            .flatten()
            .any(|cell| contains_prescript(cell)),
        Node::Circuit(circuit) => circuit
            .decorations
            .iter()
            .map(|node| &node.text)
            .chain(
                circuit
                    .segments
                    .iter()
                    .flat_map(|segment| &segment.labels)
                    .map(|label| &label.text),
            )
            .any(|label| label.contains('⟦') && contains_prescript(&parse(label))),
        _ => false,
    })
}

pub(crate) const DESCENDER_SCRIPT_BASES: &[char] = &[
    'f', 'g', 'j', 'p', 'q', 'y', 'µ', 'β', 'γ', 'ζ', 'η', 'μ', 'ξ', 'ρ', 'ς', 'φ', 'χ', 'ψ', 'ϕ',
    'ϱ', '℘', '𝒢', '𝒥', '𝒬', '𝒴', '𝔤', '𝔥', '𝔧', '𝔭', '𝔮', '𝔰', '𝔷', '𝑦',
];

pub(crate) fn is_descender_base_char(c: char) -> bool {
    DESCENDER_SCRIPT_BASES.contains(&c)
}

pub(crate) fn is_descender_script_base(node: &Node) -> bool {
    match node {
        Node::Char(c) => is_descender_base_char(*c),
        Node::Accent(inner, _) => inner.iter().any(is_descender_script_base),
        _ => false,
    }
}

pub(crate) fn parse_with_literal_frames(
    text: &str,
    syntax: circuit::LabelSyntax,
    slash_scripts: SlashScripts,
    root_syntax: RootSyntax,
    eval_syntax: EvalSyntax,
    binom_syntax: BinomSyntax,
    cancel_syntax: CancelSyntax,
) -> Vec<Node> {
    literal::parse(text, |masked| {
        parse_with_circuit_labels(
            masked,
            syntax,
            slash_scripts,
            root_syntax,
            eval_syntax,
            binom_syntax,
            cancel_syntax,
        )
    })
}

pub(crate) fn parse_with_circuit_labels(
    text: &str,
    label_syntax: circuit::LabelSyntax,
    slash_scripts: SlashScripts,
    root_syntax: RootSyntax,
    eval_syntax: EvalSyntax,
    binom_syntax: BinomSyntax,
    cancel_syntax: CancelSyntax,
) -> Vec<Node> {
    if let Some(nodes) = circuit::document(
        text,
        label_syntax,
        slash_scripts,
        root_syntax,
        eval_syntax,
        binom_syntax,
        cancel_syntax,
    ) {
        return nodes;
    }
    let syntax = InlineSyntax {
        slash_scripts,
        root: root_syntax,
        eval: eval_syntax,
        binom: binom_syntax,
        cancel: cancel_syntax,
    };
    let spans = crate::inline_document::image_payloads_legacy(text);
    if spans.is_empty() {
        return parse_document(text, syntax);
    }
    // 2026-10-16：先用短标记替换图片，避免 base64 进入公式字符和括号索引数组。
    let mut compact = String::new();
    let mut prefix = "data:image/handwriting-inline".to_owned();
    while text.contains(&prefix) {
        prefix.push('x');
    }
    let mut images = std::collections::HashMap::new();
    let mut previous = 0;
    for (index, span) in spans.into_iter().enumerate() {
        compact.push_str(&text[previous..span.start]);
        let key = format!("{prefix};base64,{index}");
        compact.push_str(&key);
        images.insert(key, &text[span.clone()]);
        previous = span.end;
    }
    compact.push_str(&text[previous..]);
    fn restore(nodes: &mut [Node], images: &std::collections::HashMap<String, &str>) {
        for node in nodes {
            match node {
                Node::Image { data, .. } => {
                    if let Some(original) = images.get(data) {
                        *data = (*original).to_owned();
                    }
                }
                Node::Fraction(a, b)
                | Node::Radical(a, b)
                | Node::Binomial(a, b)
                | Node::StyledBinomial {
                    upper: a, lower: b, ..
                } => {
                    restore(a, images);
                    restore(b, images);
                }
                Node::InferenceRule(rule) => {
                    for prem in &mut rule.premises {
                        restore(prem, images);
                    }
                    restore(&mut rule.conclusion, images);
                    restore(&mut rule.left, images);
                    restore(&mut rule.right, images);
                }
                Node::VerticalArrow(va) => {
                    restore(&mut va.left, images);
                    restore(&mut va.right, images);
                }
                Node::Scripts { upper, lower } => {
                    restore(upper, images);
                    restore(lower, images);
                }
                Node::Accent(a, _) | Node::Boxed { body: a, .. } | Node::Cancel { body: a, .. } => {
                    restore(a, images)
                }
                Node::Arrow(Arrow { above, below, .. }) => {
                    restore(above, images);
                    restore(below, images);
                }
                Node::Stack { base, above, below } | Node::Prescript { base, above, below } => {
                    restore(base, images);
                    restore(above, images);
                    restore(below, images);
                }
                Node::EvalBar {
                    body, lower, upper, ..
                } => {
                    restore(body, images);
                    restore(lower, images);
                    restore(upper, images);
                }
                Node::HorizontalBrace { body, label, .. } => {
                    restore(body, images);
                    restore(label, images);
                }
                Node::Table(table) => {
                    for row in &mut table.rows {
                        for cell in row {
                            restore(cell, images);
                        }
                    }
                }
                Node::Diagram(diagram) => {
                    for body in diagram.formulas_mut() {
                        restore(body, images);
                    }
                }
                _ => (),
            }
        }
    }
    let mut nodes = parse_document(&compact, syntax);
    restore(&mut nodes, &images);
    nodes
}
fn parse_document(text: &str, syntax: InlineSyntax) -> Vec<Node> {
    parse_document_spanned(text, None, syntax).0
}

fn parse_document_spanned(
    text: &str,
    char_spans: Option<&[[u32; 2]]>,
    syntax: InlineSyntax,
) -> (Vec<Node>, Vec<[u32; 2]>) {
    let mut out = Vec::new();
    let mut out_spans = Vec::new();
    let mut fenced: Option<(char, usize)> = None;
    let mut char_offset = 0usize;
    for (i, line) in text.split('\n').enumerate() {
        let line_len = line.chars().count();
        let line_spans = char_spans.map(|all| &all[char_offset..char_offset + line_len]);
        let prev_nl = char_spans.filter(|_| i > 0).map(|all| all[char_offset - 1]);
        char_offset += line_len + 1;
        let trimmed = line.trim();
        // 2026-10-15：代码围栏内保留字面内容，数学启发式不能改写示例源码。
        let fence = trimmed
            .chars()
            .next()
            .filter(|c| "`~".contains(*c))
            .map(|c| (c, trimmed.chars().take_while(|&v| v == c).count()))
            .filter(|&(_, count)| count >= 3);
        if fenced.is_some() || fence.is_some() {
            if i > 0 {
                out.push(Node::Newline);
                if let Some(sp) = prev_nl {
                    out_spans.push(sp);
                }
            }
            out.extend(line.chars().map(Node::Char));
            if let Some(ls) = line_spans {
                out_spans.extend_from_slice(ls);
            }
            if let Some(open) = fenced {
                if fence.is_some_and(|close| close.0 == open.0 && close.1 >= open.1) {
                    fenced = None;
                }
            } else {
                fenced = fence;
            }
            continue;
        }
        if trimmed.len() >= 3 && trimmed.bytes().all(|b| b == b'-') {
            if !out.is_empty() && matches!(out.last(), Some(Node::Newline)) {
                out.pop();
                if char_spans.is_some() {
                    out_spans.pop();
                }
            }
            out.push(Node::Break);
            if let Some(ls) = line_spans {
                out_spans.push([ls[0][0], ls[ls.len() - 1][1]]);
            }
            continue;
        }
        if i > 0 && !matches!(out.last(), Some(Node::Break)) {
            out.push(Node::Newline);
            if let Some(sp) = prev_nl {
                out_spans.push(sp);
            }
        }
        if let Some(rest) = line.trim_start().strip_prefix(">>>") {
            let stripped = rest.strip_prefix([' ', '\t']).unwrap_or(rest);
            let prefix_chars = line_len - stripped.chars().count();
            out.push(Node::RightAlign);
            if let Some(ls) = line_spans {
                out_spans.push([ls[0][0], ls[prefix_chars - 1][1]]);
            }
            let (child_nodes, child_spans) = parse_inline_spanned(
                stripped,
                line_spans.map(|ls| &ls[prefix_chars..]),
                0,
                syntax,
            );
            out.extend(child_nodes);
            out_spans.extend(child_spans);
        } else {
            let (child_nodes, child_spans) = parse_inline_spanned(line, line_spans, 0, syntax);
            out.extend(child_nodes);
            out_spans.extend(child_spans);
        }
    }
    // 边界分页标记不产生空白页。
    let first = out
        .iter()
        .position(|n| !matches!(n, Node::Break))
        .unwrap_or(out.len());
    out.drain(..first);
    if char_spans.is_some() {
        out_spans.drain(..first);
    }
    while matches!(out.last(), Some(Node::Break)) {
        out.pop();
        if char_spans.is_some() {
            out_spans.pop();
        }
    }
    debug_assert_eq!(
        out.len(),
        if char_spans.is_some() {
            out_spans.len()
        } else {
            out.len()
        }
    );
    (out, out_spans)
}
// 2026-10-12：预计算各类括号配对，未闭合输入也只扫描一次。
fn bracket_matches(cs: &[char]) -> Vec<Option<usize>> {
    let mut result = vec![None; cs.len()];
    for (open, close) in [('(', ')'), ('[', ']'), ('{', '}'), ('⟦', '⟧')] {
        let mut stack = Vec::new();
        let mut quoted = false;
        let mut escaped = false;
        for (i, c) in cs.iter().enumerate() {
            if open == '⟦' && !stack.is_empty() {
                if quoted {
                    if escaped {
                        escaped = false;
                    } else if *c == '\\' {
                        escaped = true;
                    } else if *c == '"' {
                        quoted = false;
                    }
                    continue;
                }
                if *c == '"' {
                    quoted = true;
                    continue;
                }
            }
            if *c == open {
                stack.push(i);
            }
            if *c == close
                && let Some(start) = stack.pop()
            {
                result[start] = Some(i);
            }
        }
    }
    result
}
fn token(c: char) -> bool {
    c.is_alphanumeric() || ".%".contains(c) || script_char(c).is_some()
}
// 2026-10-15：脚标先还原普通字符，交给所选手写字体缩小定位，避开字体中缺失/错误的 Unicode 脚标。
pub(crate) fn script_char(c: char) -> Option<(char, bool)> {
    for (source, target, upper) in [
        ("⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻⁼⁽⁾ⁿⁱˣʸᵏᵐ", "0123456789+-=()nixykm", true),
        (
            "₀₁₂₃₄₅₆₇₈₉₊₋₌₍₎ₐₑₕᵢⱼₖₗₘₙₒₚᵣₛₜᵤᵥₓᵧ",
            "0123456789+-=()aehijklmnoprstuvxy",
            false,
        ),
    ] {
        if let Some(index) = source.chars().position(|x| x == c) {
            return Some((target.chars().nth(index)?, upper));
        }
    }
    None
}
fn accent(c: char) -> bool {
    "\u{0304}\u{0305}\u{0302}\u{20d7}\u{20d6}\u{20e1}\u{0307}\u{0308}\u{030a}\u{20db}\u{20dc}\u{0303}\u{0332}\u{0306}\u{0301}\u{0300}\u{030c}".contains(c)
}
fn protected_end(cs: &[char], pairs: &[Option<usize>], start: usize) -> Option<usize> {
    if cs[start] == '`' {
        let count = cs[start..].iter().take_while(|&&c| c == '`').count();
        let mut end = start + count;
        while end < cs.len() {
            if cs[end..].iter().take(count).filter(|&&c| c == '`').count() == count {
                return Some((end + count).min(cs.len()));
            }
            end += 1;
        }
        return Some(cs.len());
    }
    if start > 0 && !cs[start - 1].is_whitespace() && !"([{\"'=:：，；".contains(cs[start - 1]) {
        return None;
    }
    // 2026-10-15：普通 token 在括号处停止，避免未闭合括号长输入反复扫描整个余串。
    let direct = cs[start..].starts_with(&['h', 't', 't', 'p', ':', '/', '/'])
        || cs[start..].starts_with(&['h', 't', 't', 'p', 's', ':', '/', '/'])
        || cs[start..].starts_with(&['w', 'w', 'w', '.'])
        || cs[start] == '/'
        || cs[start] == '\\'
        || (cs.get(start + 1) == Some(&':')
            && cs.get(start + 2).is_some_and(|c| *c == '/' || *c == '\\'));
    let end = start
        + cs[start..]
            .iter()
            .take_while(|c| !c.is_whitespace() && (direct || !"()[]{}\"'=:：，；".contains(**c)))
            .count();
    let word: String = cs[start..end].iter().collect();
    let bare = word.trim_end_matches(|c: char| ")]},;。；，".contains(c));
    let date = bare
        .chars()
        .all(|c| c.is_ascii_digit() || "/-.".contains(c))
        && bare.matches('/').count() >= 2;
    // The underscore in a/b_{i} starts an explicit script, not a filename.
    // Other underscores (folder_name/b_{i}) still identify literal paths.
    let path_word =
        if matches!(cs.get(end), Some('(' | '{')) && pairs.get(end).copied().flatten().is_some() {
            word.strip_suffix('_').unwrap_or(&word)
        } else {
            &word
        };
    let path = word.starts_with('/')
        || word.starts_with("./")
        || word.starts_with("../")
        || word.contains(":\\")
        || (word.as_bytes().get(1) == Some(&b':') && word.as_bytes().get(2) == Some(&b'/'))
        || word.starts_with("\\\\")
        || (word.contains('/')
            && (path_word.contains('_')
                || word.rsplit('/').next().is_some_and(|s| s.contains('.'))));
    (date || path || word.contains("://") || word.starts_with("www.")).then_some(end)
}
pub(crate) const STAGGERED_SCRIPT_SEPARATOR: char = '\u{2060}';

pub(super) fn has_script_at(cs: &[char], pairs: &[Option<usize>], idx: usize) -> bool {
    let Some(&ch) = cs.get(idx) else {
        return false;
    };
    script_char(ch).is_some()
        || ("^_".contains(ch)
            && matches!(cs.get(idx + 1), Some('(' | '{'))
            && pairs.get(idx + 1).copied().flatten().is_some())
}

fn nodes(cs: &[char], depth: usize, syntax: InlineSyntax) -> Vec<Node> {
    parse_inline(&cs.iter().collect::<String>(), depth + 1, syntax)
}
fn slash_possible_starts(cs: &[char], pairs: &[Option<usize>]) -> Vec<bool> {
    let mut possible = vec![false; cs.len()];
    let mut frames = vec![(0usize, cs.len())];
    while let Some((lo, hi)) = frames.pop() {
        let mut run_indices = Vec::new();
        let mut run_has_slash = false;
        let mut i = lo;
        while i < hi {
            if let Some(close) = pairs[i]
                && close < hi
                && matches!(cs[i], '(' | '{')
            {
                run_indices.push(i);
                if i + 1 < close {
                    frames.push((i + 1, close));
                }
                i = close + 1;
                continue;
            }
            if cs[i] == '/' {
                run_has_slash = true;
            } else if cs[i].is_whitespace()
                || matches!(
                    cs[i],
                    '+' | '-' | '=' | ',' | ';' | '，' | '；' | '。' | '：'
                )
            {
                if run_has_slash {
                    for idx in run_indices.drain(..) {
                        possible[idx] = true;
                    }
                } else {
                    run_indices.clear();
                }
                run_has_slash = false;
                i += 1;
                continue;
            }
            run_indices.push(i);
            i += 1;
        }
        if run_has_slash {
            for idx in run_indices {
                possible[idx] = true;
            }
        }
    }
    possible
}
fn parse_inline(s: &str, depth: usize, syntax: InlineSyntax) -> Vec<Node> {
    parse_inline_spanned(s, None, depth, syntax).0
}

fn parse_inline_spanned(
    s: &str,
    spans: Option<&[[u32; 2]]>,
    depth: usize,
    syntax: InlineSyntax,
) -> (Vec<Node>, Vec<[u32; 2]>) {
    if s.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let cs: Vec<_> = s.chars().collect();
    if depth > 24 {
        let out_spans = spans.map(<[_]>::to_vec).unwrap_or_default();
        return (cs.into_iter().map(Node::Char).collect(), out_spans);
    }
    let pairs = bracket_matches(&cs);
    let slash_possible = (syntax.slash_scripts == SlashScripts::Symmetric)
        .then(|| slash_possible_starts(&cs, &pairs));
    let mut next_square = vec![None; cs.len() + 1];
    let mut next_round = vec![None; cs.len() + 1];
    for j in (0..cs.len()).rev() {
        next_square[j] = if cs[j] == ']' {
            Some(j)
        } else {
            next_square[j + 1]
        };
        next_round[j] = if cs[j] == ')' {
            Some(j)
        } else {
            next_round[j + 1]
        };
    }
    let mut out = Vec::new();
    let mut out_spans = Vec::new();
    let push_span = |out_spans: &mut Vec<[u32; 2]>, start: usize, end: usize| {
        if let Some(all) = spans {
            out_spans.push([all[start][0], all[end - 1][1]]);
        }
    };
    let mut stagger_next_script = false;
    let mut i = 0;
    while i < cs.len() {
        let staggered = std::mem::take(&mut stagger_next_script);
        if let Some(end) = protected_end(&cs, &pairs, i) {
            out.extend(cs[i..end].iter().copied().map(Node::Char));
            if let Some(all) = spans {
                out_spans.extend_from_slice(&all[i..end]);
            }
            i = end;
            continue;
        }
        if cs[i] == '⟦' {
            if let Some(end) = pairs[i] {
                let content = &cs[i + 1..end];
                let node = match structured::header_with_syntax(content, syntax.cancel) {
                    Some((header, fields)) => structured::parse(header, fields, depth, syntax),
                    None => table::parse(content, depth, syntax).map(Node::Table),
                };
                if let Some(node) = node {
                    out.push(node);
                    push_span(&mut out_spans, i, end + 1);
                } else {
                    out.extend(cs[i..=end].iter().copied().map(Node::Char));
                    if let Some(all) = spans {
                        out_spans.extend_from_slice(&all[i..=end]);
                    }
                }
                i = end + 1;
                continue;
            }
            if structured::header_with_syntax(&cs[i + 1..], syntax.cancel).is_some() {
                out.extend(cs[i..].iter().copied().map(Node::Char));
                if let Some(all) = spans {
                    out_spans.extend_from_slice(&all[i..]);
                }
                break;
            }
        }
        if cs[i] == '!'
            && cs.get(i + 1) == Some(&'[')
            && let Some(end) = next_square.get(i + 2).copied().flatten()
            && cs.get(end + 1) == Some(&'(')
            && let Some(close) = next_round.get(end + 2).copied().flatten()
        {
            let data: String = cs[end + 2..close].iter().collect();
            if data.starts_with("data:image/")
                || data
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "+/= \t".contains(c))
            {
                out.push(Node::Image {
                    alt: cs[i + 2..end].iter().collect(),
                    data,
                });
                push_span(&mut out_spans, i, close + 1);
                i = close + 1;
                continue;
            }
        }
        if let Some((radical, end)) = math::radical(&cs, &pairs, i, depth, syntax) {
            out.push(radical);
            push_span(&mut out_spans, i, end);
            i = end;
            continue;
        }
        if let Some(fraction) = math::vulgar_fraction(cs[i]) {
            out.push(fraction);
            push_span(&mut out_spans, i, i + 1);
            i += 1;
            continue;
        }
        if cs[i] == '('
            && let Some(end) = pairs[i]
            && cs.get(end + 1).is_some_and(|&c| accent(c))
        {
            if slash_possible.as_ref().is_some_and(|p| p[i])
                && let Some((fraction, next)) = math::slash_fraction(&cs, &pairs, i, depth, syntax)
            {
                out.push(fraction);
                push_span(&mut out_spans, i, next);
                i = next;
                continue;
            }
            out.push(Node::Accent(
                nodes(&cs[i + 1..end], depth, syntax),
                cs[end + 1],
            ));
            push_span(&mut out_spans, i, end + 2);
            i = end + 2;
            continue;
        }
        if accent(cs[i])
            && let Some(base) = out.pop()
        {
            let base_span = if spans.is_some() {
                out_spans.pop()
            } else {
                None
            };
            out.push(Node::Accent(vec![base], cs[i]));
            if let (Some(all), Some(bs)) = (spans, base_span) {
                out_spans.push([bs[0], all[i][1]]);
            }
            i += 1;
            continue;
        }
        if !staggered
            && cs[i] == STAGGERED_SCRIPT_SEPARATOR
            && matches!(out.last(), Some(Node::Scripts { .. }))
            && has_script_at(&cs, &pairs, i + 1)
        {
            stagger_next_script = true;
            i += 1;
            continue;
        }
        let explicit = "^_".contains(cs[i])
            && cs.get(i + 1).is_some_and(|c| *c == '(' || *c == '{')
            && pairs.get(i + 1).copied().flatten().is_some();
        if script_char(cs[i]).is_some() || explicit {
            let (part, upper, end) = if explicit {
                let end = pairs[i + 1].unwrap();
                (nodes(&cs[i + 2..end], depth, syntax), cs[i] == '^', end + 1)
            } else {
                let upper = script_char(cs[i]).unwrap().1;
                let mut end = i;
                let mut part = Vec::new();
                while end < cs.len()
                    && let Some((normal, is_upper)) = script_char(cs[end])
                    && is_upper == upper
                {
                    part.push(Node::Char(normal));
                    end += 1;
                }
                (part, upper, end)
            };
            if !staggered
                && let Some(Node::Scripts {
                    upper: sup,
                    lower: sub,
                }) = out.last_mut()
            {
                let slot = if upper { sup } else { sub };
                if slot.is_empty() {
                    *slot = part;
                    if let Some(all) = spans
                        && let Some(last) = out_spans.last_mut()
                    {
                        last[1] = all[end - 1][1];
                    }
                    i = end;
                    continue;
                }
            }
            out.push(if upper {
                Node::Scripts {
                    upper: part,
                    lower: vec![],
                }
            } else {
                Node::Scripts {
                    upper: vec![],
                    lower: part,
                }
            });
            push_span(&mut out_spans, i, end);
            i = end;
            continue;
        }
        if slash_possible.as_ref().is_none_or(|p| p[i])
            && let Some((fraction, end)) = math::slash_fraction(&cs, &pairs, i, depth, syntax)
        {
            out.push(fraction);
            push_span(&mut out_spans, i, end);
            i = end;
            continue;
        }
        out.push(Node::Char(cs[i]));
        push_span(&mut out_spans, i, i + 1);
        i += 1;
    }
    debug_assert!(spans.is_none() || out.len() == out_spans.len());
    (out, out_spans)
}

#[cfg(test)]
mod utf16_range_tests {
    use super::*;

    #[test]
    fn node_utf16_ranges_align_across_breaks_right_align_crlf_fullwidth_and_circuit() {
        let doc = "\u{3000}甲\r\n---\r\n>>> 乙\r\n\\begin{circuitikz}\\draw (0,0) to[R] (2,0);\\end{circuitikz}\r\n丙";
        let nodes = parse_with_literal_frames(
            &normalize_for_layout_with_syntax(doc, false, false, CancelSyntax::General),
            circuit::LabelSyntax::ExtendedCircuit,
            SlashScripts::Symmetric,
            RootSyntax::General,
            EvalSyntax::General,
            BinomSyntax::General,
            CancelSyntax::General,
        );
        let ranges = parse_node_utf16_ranges(
            doc,
            false,
            false,
            circuit::LabelSyntax::ExtendedCircuit,
            InlineSyntax::CURRENT,
        )
        .unwrap();
        assert_eq!(nodes.len(), ranges.len());
        let slice_utf16 = |r: [u32; 2]| -> String {
            let units: Vec<u16> = doc.encode_utf16().collect();
            String::from_utf16(&units[r[0] as usize..r[1] as usize]).unwrap()
        };
        assert_eq!(slice_utf16(ranges[0]), "\u{3000}");
        assert_eq!(slice_utf16(ranges[1]), "\u{3000}");
        assert_eq!(slice_utf16(ranges[2]), "甲");
        assert!(matches!(nodes[3], Node::Break));
        assert!(matches!(nodes[4], Node::RightAlign));
        assert_eq!(slice_utf16(ranges[4]), ">>> ");
        assert!(nodes.iter().any(|n| matches!(n, Node::Circuit(_))));
        assert_eq!(slice_utf16(*ranges.last().unwrap()), "丙");
        // Trailing `---` immediately before `\begin{circuitikz}` is stripped identically by both paths.
        let adj = "甲\r\n---\r\n\\begin{circuitikz}\\draw (0,0) to[R] (2,0);\\end{circuitikz}";
        let adj_nodes = parse_with_literal_frames(
            &normalize_for_layout_with_syntax(adj, false, false, CancelSyntax::General),
            circuit::LabelSyntax::ExtendedCircuit,
            SlashScripts::Symmetric,
            RootSyntax::General,
            EvalSyntax::General,
            BinomSyntax::General,
            CancelSyntax::General,
        );
        let adj_ranges = parse_node_utf16_ranges(
            adj,
            false,
            false,
            circuit::LabelSyntax::ExtendedCircuit,
            InlineSyntax::CURRENT,
        )
        .unwrap();
        assert_eq!(adj_nodes.len(), adj_ranges.len());
        assert!(
            parse_node_utf16_ranges(
                "a b",
                true,
                false,
                circuit::LabelSyntax::ExtendedCircuit,
                InlineSyntax::CURRENT
            )
            .is_none()
        );
    }
}
