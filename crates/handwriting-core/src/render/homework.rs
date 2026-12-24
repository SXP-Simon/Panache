//! 2026-10-24：作业笔记只派生正文版心和断行单元，不改原文或纸张背景。
use crate::{Parameters, text::Node};

pub(super) fn parameters(source: &Parameters, width: u32, height: u32) -> Parameters {
    let mut p = source.clone();
    if p.guided_rows {
        // The guide endpoints already delimit the intended writing area.
        return p;
    }
    let available = width as f32 - p.left_margin - p.effective_right_margin();
    let inset = (available * 0.03).min(((available - p.font_size * 4.) / 2.).max(0.));
    p.left_margin += inset;
    p.right_margin += inset;
    if height as f32 - p.top_margin - p.bottom_margin >= p.line_spacing * 6. {
        // Only add a phase-preserving breathing row when the page's own margin is tight.
        if p.top_margin < p.line_spacing * 0.75 {
            p.top_margin += p.line_spacing;
        }
        if p.bottom_margin < p.line_spacing * 0.75 {
            p.bottom_margin += p.line_spacing;
        }
    }
    p
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd)]
pub(super) enum BreakPriority {
    #[default]
    None = 0,
    Math = 1,
    Word = 2,
    Clause = 3,
}

fn structural(node: &Node) -> bool {
    matches!(
        node,
        Node::Break
            | Node::Newline
            | Node::Image { .. }
            | Node::Table(_)
            | Node::Circuit(_)
            | Node::Diagram(_)
    )
}

fn is_cjk(c: char) -> bool {
    matches!(c as u32, 0x3400..=0x4dbf | 0x4e00..=0x9fff | 0xf900..=0xfaff | 0x20000..=0x323af)
}

fn is_alnum_unit(unit: &[Node]) -> bool {
    matches!(unit[0], Node::Char(c) if c.is_ascii_alphanumeric())
}

fn is_plain_alnum(unit: &[Node]) -> bool {
    matches!(unit, [Node::Char(c)] if c.is_ascii_alphanumeric())
}

fn is_plain_digit(unit: &[Node]) -> bool {
    matches!(unit, [Node::Char(c)] if c.is_ascii_digit())
}

fn is_digit_unit(unit: &[Node]) -> bool {
    matches!(unit[0], Node::Char(c) if c.is_ascii_digit())
}

fn is_tight_numeric_suffix(unit: &[Node]) -> bool {
    matches!(
        unit[0],
        Node::Char('°' | '′' | '″' | '‴' | '⁗' | '%' | '‰' | '℃' | '℉')
    )
}

fn is_micro_unit_suffix(rest: &str) -> bool {
    matches!(
        rest,
        "m" | "s"
            | "g"
            | "L"
            | "l"
            | "F"
            | "H"
            | "V"
            | "A"
            | "W"
            | "J"
            | "C"
            | "T"
            | "N"
            | "S"
            | "K"
            | "Pa"
            | "Hz"
            | "mol"
            | "rad"
            | "bar"
            | "eV"
            | "Ω"
    )
}

fn has_only_numeric_superscripts(unit: &[Node]) -> bool {
    unit[1..].iter().all(|n| {
        matches!(n, Node::Scripts { upper, lower } if !upper.is_empty() && lower.is_empty() && is_numeric_script_nodes(upper))
    })
}

fn micro_unit_len(units: &[&[Node]], limit: usize) -> Option<usize> {
    if !matches!(units[0], [Node::Char('μ' | 'µ')]) || limit < 2 {
        return None;
    }
    if matches!(units[1][0], Node::Char('Ω'))
        && has_only_numeric_superscripts(units[1])
        && !(limit > 2 && matches!(units[2][0], Node::Char(next) if next.is_ascii_alphabetic()))
    {
        return Some(2);
    }
    let mut s = String::with_capacity(4);
    let mut best = None;
    for len in 2..=limit.min(5) {
        let u = units[len - 1];
        let Node::Char(c) = u[0] else { break };
        if !c.is_ascii_alphabetic() {
            break;
        }
        if !has_only_numeric_superscripts(u) {
            break;
        }
        s.push(c);
        let has_trailing_alpha =
            len < limit && matches!(units[len][0], Node::Char(next) if next.is_ascii_alphabetic());
        if !has_trailing_alpha && is_micro_unit_suffix(&s) {
            best = Some(len);
        }
        if u.len() > 1 {
            break;
        }
    }
    best
}

/// Count base units, keeping scripts, decimals, thousands groups, tight numeric
/// suffixes, and short parenthesized math groups attached throughout the bounded lookahead.
fn cluster_len(units: &[&[Node]]) -> usize {
    let limit = units.len().min(24);
    let leading_decimal =
        matches!(units[0], [Node::Char('.')]) && limit >= 2 && is_digit_unit(units[1]);
    if is_alnum_unit(units[0]) || leading_decimal {
        let mut i = if leading_decimal { 2 } else { 1 };
        let numeric_start = leading_decimal || is_digit_unit(units[0]);
        let mut after_terminal_suffix = false;
        let mut all_plain_digits_before_comma = !leading_decimal && is_plain_digit(units[0]);
        let mut digits_since_sep = usize::from(all_plain_digits_before_comma);
        while i < limit {
            if is_alnum_unit(units[i]) {
                if after_terminal_suffix {
                    if matches!(units[i - 1], [Node::Char('°')])
                        && matches!(units[i], [Node::Char('C' | 'F')])
                        && !units.get(i + 1).is_some_and(|u| is_alnum_unit(u))
                    {
                        i += 1;
                        break;
                    }
                    if !is_digit_unit(units[i]) {
                        break;
                    }
                    after_terminal_suffix = false;
                }
                if all_plain_digits_before_comma {
                    if is_plain_digit(units[i]) {
                        digits_since_sep += 1;
                    } else {
                        all_plain_digits_before_comma = false;
                    }
                }
                i += 1;
                continue;
            }
            // Internal dot for decimals (4.7, 1.2.3) and dotted abbreviations (a.s., i.i.d.).
            if !after_terminal_suffix
                && matches!(units[i], [Node::Char('.')])
                && i + 1 < limit
                && is_plain_alnum(units[i - 1])
                && is_alnum_unit(units[i + 1])
            {
                all_plain_digits_before_comma = false;
                i += 2;
                continue;
            }
            // Strict thousands-grouping comma (1,000, 12,345.67), never 1,2,3 or 1234,567 or 1,2345.
            if all_plain_digits_before_comma
                && (1..=3).contains(&digits_since_sep)
                && matches!(units[i], [Node::Char(',')])
                && i + 3 < limit
                && is_plain_digit(units[i + 1])
                && is_plain_digit(units[i + 2])
                && is_plain_digit(units[i + 3])
                && !units.get(i + 4).is_some_and(|u| is_digit_unit(u))
            {
                digits_since_sep = 3;
                i += 4;
                continue;
            }
            if numeric_start && is_tight_numeric_suffix(units[i]) {
                all_plain_digits_before_comma = false;
                after_terminal_suffix = true;
                i += 1;
                continue;
            }
            if i == 1
                && matches!(units[0], [Node::Char('m' | 'k' | 'M' | 'G')])
                && matches!(units[i][0], Node::Char('Ω'))
                && has_only_numeric_superscripts(units[i])
            {
                return 2;
            }
            break;
        }
        return i;
    }
    if matches!(units[0], [Node::Char('°')])
        && limit >= 2
        && matches!(units[1], [Node::Char('C' | 'F')])
    {
        return 2;
    }
    if let Some(len) = micro_unit_len(units, limit) {
        return len;
    }
    let &[Node::Char(open @ ('(' | '[' | '（'))] = units[0] else {
        return 1;
    };
    let close = match open {
        '(' => ')',
        '[' => ']',
        _ => '）',
    };
    let mut depth = 1;
    let mut cjk_count = 0usize;
    for (i, unit) in units.iter().enumerate().skip(1).take(24) {
        if unit.iter().any(structural) {
            break;
        }
        if let Some(&Node::Char(c)) = unit.first()
            && unit[1..].iter().all(|n| matches!(n, Node::Scripts { .. }))
        {
            if c == open {
                depth += 1;
            } else if c == close {
                depth -= 1;
                if depth == 0 {
                    // Keep CJK prose parentheticals like （瑕点在端点） as individual glyphs so
                    // word spacing, optical kerning, and natural wrapping still apply.
                    return if cjk_count >= 2 { 1 } else { i + 1 };
                }
            } else if is_cjk(c) {
                cjk_count += 1;
            }
        }
    }
    1
}

fn word_groups(mut units: &[&[Node]]) -> impl Iterator<Item = std::ops::Range<usize>> {
    let mut end = 0;
    std::iter::from_fn(move || {
        let first = units.first()?;
        let start = end;
        let (group, remaining) = units.split_at(cluster_len(units));
        end += group.iter().map(|unit| unit.len()).sum::<usize>();
        units = remaining;
        // Closing punctuation attaches to the preceding group, up to 64 source nodes.
        if !structural(&first[0]) {
            while end - start < 64
                && matches!(units.first(), Some(&[Node::Char(c)]) if super::units::closing_punctuation(*c))
            {
                end += 1;
                units = &units[1..];
            }
        }
        Some(start..end)
    })
}

fn is_whitespace_span(nodes: &[Node]) -> bool {
    !nodes.is_empty()
        && nodes
            .iter()
            .all(|n| matches!(n, Node::Char(c) if c.is_whitespace()))
}

fn is_unary_sign(nodes: &[Node]) -> bool {
    matches!(nodes, [Node::Char('-' | '−' | '+')])
}

fn is_word_hyphen(prev: Option<&[Node]>, next: Option<&[Node]>) -> bool {
    let prev_word = prev.is_some_and(|u| {
        u.len() >= 2
            && u.iter()
                .all(|n| matches!(n, Node::Char(c) if c.is_ascii_alphabetic()))
    });
    let next_word = next.is_some_and(|u| {
        u.len() >= 2
            && u.iter()
                .all(|n| matches!(n, Node::Char(c) if c.is_ascii_alphabetic()))
    });
    prev_word && next_word
}

#[cfg(test)]
pub(super) fn units(nodes: &[Node]) -> Vec<&[Node]> {
    units_with_features(nodes, true, false)
}

#[cfg(test)]
pub(super) fn units_with_prime_scripts(nodes: &[Node], prime_scripts: bool) -> Vec<&[Node]> {
    units_with_features(nodes, prime_scripts, false)
}

#[cfg(test)]
pub(super) fn units_with_delimiters(nodes: &[Node], tall_delimiters: bool) -> Vec<&[Node]> {
    units_with_features(nodes, false, tall_delimiters)
}

pub(super) fn units_with_features(
    nodes: &[Node],
    prime_scripts: bool,
    tall_delimiters: bool,
) -> Vec<&[Node]> {
    let bases = super::units::layout_units_with_features(nodes, prime_scripts, tall_delimiters);
    let mut groups = word_groups(&bases).peekable();
    let mut joined: Vec<&[Node]> = Vec::new();
    while let Some(mut span) = groups.next() {
        let slice = &nodes[span.clone()];
        let is_hyphen_join = matches!(slice, [Node::Char('-')])
            && is_word_hyphen(
                joined.last().copied(),
                groups.peek().map(|r| &nodes[r.clone()]),
            );
        if !is_hyphen_join && break_before(slice) {
            // The relation, any spaces, optional unary sign, and its first right-hand group wrap together.
            while let Some(space) = groups.next_if(|r| is_whitespace_span(&nodes[r.clone()])) {
                span.end = space.end;
            }
            if let Some(rhs) = groups.next_if(|r| !structural(&nodes[r.start])) {
                let unary = is_unary_sign(&nodes[rhs.clone()]);
                span.end = rhs.end;
                if unary {
                    while let Some(space) =
                        groups.next_if(|r| is_whitespace_span(&nodes[r.clone()]))
                    {
                        span.end = space.end;
                    }
                    if let Some(operand) = groups.next_if(|r| !structural(&nodes[r.start])) {
                        span.end = operand.end;
                    }
                }
            }
        }
        joined.push(&nodes[span]);
    }
    joined
}
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum ParagraphKind {
    #[default]
    Body,
    Heading,
    SubItem,
    Bullet,
    Solution,
    Derivation,
}

#[derive(Debug, Default)]
pub(super) struct Paragraph {
    pub indent: f32,
    pub prefix_chars: usize,
    pub gap_before: bool,
    pub title: bool,
    pub kind: ParagraphKind,
}

fn solution_prefix_len(text: &[char]) -> usize {
    for prefix in [
        &['解', '：'][..],
        &['解', ':'],
        &['答', '：'],
        &['答', ':'],
        &['证', '明', '：'],
        &['证', '明', ':'],
        &['分', '析', '：'],
        &['分', '析', ':'],
    ] {
        if text.starts_with(prefix) {
            return prefix.len();
        }
    }
    0
}

fn looks_like_math_term_after_minus(rest: &[char]) -> bool {
    let Some(first) = rest.iter().find(|c| !c.is_whitespace()) else {
        return false;
    };
    first.is_ascii_digit()
        || "([{√∫∑∏½⅓⅔¼¾⅕⅖⅗⅘⅙⅚⅛⅜⅝⅞".contains(*first)
        || ('α'..='ω').contains(first)
        || (first.is_ascii_alphabetic()
            && rest
                .iter()
                .skip_while(|c| c.is_whitespace())
                .nth(1)
                .is_none_or(|c| !c.is_ascii_alphabetic()))
}

pub(super) fn paragraph(units: &[&[Node]], font_size: f32) -> Paragraph {
    let chars: Vec<char> = units
        .iter()
        .flat_map(|u| u.iter())
        .take_while(|n| matches!(n, Node::Char(_)))
        .take(80)
        .filter_map(|n| {
            if let Node::Char(c) = n {
                Some(*c)
            } else {
                None
            }
        })
        .collect();
    let leading = chars.iter().take_while(|c| c.is_whitespace()).count();
    let text = &chars[leading..];
    let numeric = |c: &char| c.is_ascii_digit() || "一二三四五六七八九十百".contains(*c);
    let digits = text.iter().take_while(|c| numeric(c)).count();
    let decimal = matches!(text.get(digits), Some('.' | '．'))
        && text.get(digits + 1).is_some_and(char::is_ascii_digit);
    let paired_numeral = digits == 1
        && text[0] == '一'
        && text.get(1) == Some(&'、')
        && matches!(text.get(2), Some('二' | '三'));
    let top = digits > 0
        && matches!(text.get(digits), Some('.' | '、' | '．'))
        && !decimal
        && !paired_numeral;
    let exercise_title = (text.starts_with(&['习', '题']) || text.starts_with(&['练', '习']))
        && text
            .get(2..)
            .and_then(|rest| rest.iter().find(|c| !c.is_whitespace()))
            .is_some_and(numeric);
    let example_title = text.first() == Some(&'例')
        && text
            .get(1..)
            .and_then(|rest| rest.iter().find(|c| !c.is_whitespace()))
            .is_some_and(numeric);
    let title = (text.first() == Some(&'第') && text.iter().take(12).any(|c| *c == '题'))
        || exercise_title
        || example_title;
    let marker_end = text.iter().take(8).position(|c| matches!(c, ')' | '）'));
    let parenthesized = matches!(text.first(), Some('(' | '（'))
        && marker_end.is_some_and(|end| {
            let numeric_marker = end > 1 && text[1..end].iter().all(numeric);
            let alpha_marker = end == 2
                && text[1].is_ascii_alphabetic()
                && text
                    .get(end + 1)
                    .is_some_and(|c| c.is_whitespace() || is_cjk(*c) || "：:、.".contains(*c));
            (numeric_marker || alpha_marker)
                && !text
                    .iter()
                    .skip(end + 1)
                    .find(|c| !c.is_whitespace())
                    .is_some_and(|c| "=＝+-*/∈≤≥≠≈⇒→↔⇔∧∨".contains(*c))
        });
    let next_node_after_minus = units
        .iter()
        .flat_map(|u| u.iter())
        .skip(leading + 1)
        .find(|n| !matches!(n, Node::Char(c) if c.is_whitespace()));
    let math_node_after_minus = matches!(
        next_node_after_minus,
        Some(
            Node::Fraction(..)
                | Node::Radical(..)
                | Node::Binomial(..)
                | Node::StyledBinomial { .. }
                | Node::InferenceRule(_)
                | Node::VerticalArrow(_)
                | Node::Accent(..)
                | Node::Arrow(_)
                | Node::Stack { .. }
                | Node::HorizontalBrace { .. }
                | Node::EvalBar { .. }
                | Node::Cancel { .. }
                | Node::Prescript { .. }
        )
    );
    let bullet = matches!(text.first(), Some('•' | '·' | '*' | '-'))
        && text.get(1).is_some_and(|c| c.is_whitespace())
        && !(text.first() == Some(&'-')
            && (math_node_after_minus || looks_like_math_term_after_minus(&text[1..])));
    let letter = text.first().is_some_and(|c| c.is_ascii_alphabetic()) && text.get(1) == Some(&')');
    let solution = solution_prefix_len(text);
    let derivation = leading == 0
        && !top
        && !title
        && !parenthesized
        && !bullet
        && !letter
        && solution == 0
        && matches!(text.first(), Some('=' | '＝' | '≈' | '⇒' | '⇔'));
    let prefix = if top {
        digits + 1
    } else if parenthesized {
        text.iter().position(|c| matches!(c, ')' | '）')).unwrap() + 1
    } else if bullet {
        1
    } else if letter {
        2
    } else if solution > 0 {
        solution
    } else if derivation {
        1
    } else {
        0
    };
    let trailing = text
        .iter()
        .skip(prefix)
        .take_while(|c| c.is_whitespace())
        .count();
    let kind = if top || title {
        ParagraphKind::Heading
    } else if bullet {
        ParagraphKind::Bullet
    } else if parenthesized || letter {
        ParagraphKind::SubItem
    } else if solution > 0 {
        ParagraphKind::Solution
    } else if derivation {
        ParagraphKind::Derivation
    } else {
        ParagraphKind::Body
    };
    Paragraph {
        indent: if (parenthesized || bullet || letter) && leading == 0 {
            font_size
        } else if derivation {
            font_size * 0.8
        } else {
            0.
        },
        prefix_chars: if prefix > 0 {
            leading + prefix + trailing
        } else {
            0
        },
        gap_before: top || title,
        title,
        kind,
    }
}

fn ascii_word_text(unit: &[Node]) -> Option<String> {
    let has_scripts = unit.iter().any(|n| matches!(n, Node::Scripts { .. }));
    let mut s = String::new();
    for node in unit {
        match node {
            Node::Char(c) if c.is_ascii_alphabetic() => s.push(*c),
            Node::Char(c) if has_scripts && !s.is_empty() && super::units::is_prime_char(*c) => {
                break;
            }
            Node::Scripts { .. } => break,
            _ => return None,
        }
    }
    (!s.is_empty()).then_some(s)
}

fn is_math_operator_unit(unit: &[Node]) -> bool {
    if matches!(unit.first(), Some(Node::Char('∫' | '∑' | '∏' | '∮'))) {
        return true;
    }
    ascii_word_text(unit).is_some_and(|word| {
        matches!(
            word.as_str(),
            "sin"
                | "cos"
                | "tan"
                | "cot"
                | "sec"
                | "csc"
                | "ln"
                | "log"
                | "lg"
                | "exp"
                | "lim"
                | "arcsin"
                | "arccos"
                | "arctan"
                | "sinh"
                | "cosh"
                | "tanh"
                | "max"
                | "min"
                | "det"
        )
    })
}

fn is_differential_unit(unit: &[Node]) -> bool {
    let mut chars = unit.iter().filter_map(|n| match n {
        Node::Char(c) if !super::units::closing_punctuation(*c) => Some(*c),
        _ => None,
    });
    matches!(
        (chars.next(), chars.next(), chars.next()),
        (Some('d'), Some(v), None) if v.is_ascii_alphabetic() || ('α'..='ω').contains(&v)
    )
}

fn is_math_token(unit: &[Node]) -> bool {
    match unit.first() {
        Some(
            Node::Fraction(..)
            | Node::Radical(..)
            | Node::Binomial(..)
            | Node::StyledBinomial { .. }
            | Node::InferenceRule(_)
            | Node::VerticalArrow(_)
            | Node::Accent(..)
            | Node::Arrow(_)
            | Node::Stack { .. }
            | Node::HorizontalBrace { .. }
            | Node::EvalBar { .. }
            | Node::Cancel { .. }
            | Node::Prescript { .. },
        ) => true,
        Some(Node::Char(c)) => {
            c.is_ascii_alphanumeric()
                || "([{+-−√∫∑∏π∞".contains(*c)
                || ('α'..='ω').contains(c)
                || ('Α'..='Ω').contains(c)
        }
        _ => false,
    }
}

pub(super) fn break_before(unit: &[Node]) -> bool {
    matches!(unit.first(), Some(Node::Char(c)) if "=＝≤≥≠≈~∼∈⇒→⇔↔+-−<>".contains(*c))
}

fn is_clause_punct(c: char) -> bool {
    "，。；：！？、,.!?;:".contains(c)
}

fn is_numeric_script_nodes(nodes: &[Node]) -> bool {
    nodes
        .iter()
        .all(|n| matches!(n, Node::Char(c) if c.is_ascii_digit() || "+-−".contains(*c)))
}

fn is_numeric_quantity_value(unit: &[Node]) -> bool {
    let start = unit
        .iter()
        .position(
            |n| !matches!(n, Node::Char(c) if c.is_whitespace() || "=＝≤≥≠≈~∼+-−<>".contains(*c)),
        )
        .unwrap_or(unit.len());
    let body = &unit[start..];
    if body.is_empty() || matches!(body.last(), Some(Node::Char(c)) if is_clause_punct(*c)) {
        return false;
    }
    // Branch A: pure ASCII-digit fraction such as `½ kg` or `= ¾ L`.
    if let [Node::Fraction(num, den)] = body {
        return !num.is_empty()
            && !den.is_empty()
            && num
                .iter()
                .all(|n| matches!(n, Node::Char(c) if c.is_ascii_digit()))
            && den
                .iter()
                .all(|n| matches!(n, Node::Char(c) if c.is_ascii_digit()));
    }
    // Branch B: parenthesized compound numeric value such as `(9.81±0.02)`, `(3.0×10⁸)`, `(1.5e-3)`, `(-40)`.
    if matches!(body.first(), Some(Node::Char('('))) && matches!(body.last(), Some(Node::Char(')')))
    {
        let inner = &body[1..body.len() - 1];
        let mut depth = 0i32;
        let mut has_digit = false;
        let mut has_compound_op = false;
        let mut has_leading_sign = false;
        let mut seen_non_space = false;
        let mut prev_was_digit = false;
        let mut idx = 0;
        while idx < inner.len() {
            match &inner[idx] {
                Node::Char(c) if c.is_ascii_digit() => {
                    has_digit = true;
                    seen_non_space = true;
                    prev_was_digit = true;
                    idx += 1;
                }
                Node::Char(' ' | '\t') => {
                    prev_was_digit = false;
                    idx += 1;
                }
                Node::Char('.') => {
                    seen_non_space = true;
                    prev_was_digit = false;
                    idx += 1;
                }
                Node::Char('(') => {
                    depth += 1;
                    seen_non_space = true;
                    prev_was_digit = false;
                    idx += 1;
                }
                Node::Char(')') => {
                    depth -= 1;
                    if depth < 0 {
                        return false;
                    }
                    seen_non_space = true;
                    prev_was_digit = false;
                    idx += 1;
                }
                Node::Char('±' | '×' | '–' | '+') => {
                    has_compound_op = true;
                    seen_non_space = true;
                    prev_was_digit = false;
                    idx += 1;
                }
                Node::Char('e' | 'E') => {
                    if !prev_was_digit {
                        return false;
                    }
                    if matches!(inner.get(idx + 1), Some(Node::Char(d)) if d.is_ascii_digit()) {
                        has_compound_op = true;
                        prev_was_digit = false;
                        idx += 1;
                    } else if matches!(inner.get(idx + 1), Some(Node::Char('+' | '-' | '−')))
                        && matches!(inner.get(idx + 2), Some(Node::Char(d)) if d.is_ascii_digit())
                    {
                        has_compound_op = true;
                        prev_was_digit = false;
                        idx += 2;
                    } else {
                        return false;
                    }
                }
                Node::Char('-' | '−') => {
                    if !seen_non_space
                        && matches!(inner.get(idx + 1), Some(Node::Char(c)) if c.is_ascii_digit() || *c == '.')
                    {
                        has_leading_sign = true;
                        seen_non_space = true;
                        prev_was_digit = false;
                        idx += 1;
                    } else {
                        return false;
                    }
                }
                Node::Scripts { upper, lower }
                    if prev_was_digit
                        && !upper.is_empty()
                        && lower.is_empty()
                        && is_numeric_script_nodes(upper) =>
                {
                    seen_non_space = true;
                    prev_was_digit = false;
                    idx += 1;
                }
                _ => return false,
            }
        }
        return depth == 0 && has_digit && (has_compound_op || has_leading_sign);
    }
    // Branch C: unparenthesized numeric literal (rejects identifiers like x1, v0, R1, e(-1)).
    let valid_start = matches!(body.first(), Some(Node::Char(c)) if c.is_ascii_digit())
        || (matches!(body.first(), Some(Node::Char('.')))
            && matches!(body.get(1), Some(Node::Char(d)) if d.is_ascii_digit()));
    if !valid_start {
        return false;
    }
    let mut has_digit = false;
    let mut dot_count = 0usize;
    let mut seen_exp = false;
    let mut prev_was_digit = false;
    for (idx, node) in body.iter().enumerate() {
        match node {
            Node::Char(c) if c.is_ascii_digit() => {
                has_digit = true;
                prev_was_digit = true;
            }
            Node::Char('.') => {
                if seen_exp
                    || dot_count > 0
                    || !matches!(body.get(idx + 1), Some(Node::Char(d)) if d.is_ascii_digit())
                {
                    return false;
                }
                dot_count += 1;
                prev_was_digit = false;
            }
            Node::Char(',') => {
                if seen_exp
                    || dot_count > 0
                    || !prev_was_digit
                    || !matches!(body.get(idx + 1), Some(Node::Char(d)) if d.is_ascii_digit())
                {
                    return false;
                }
                prev_was_digit = false;
            }
            Node::Char('e' | 'E') => {
                if seen_exp
                    || !prev_was_digit
                    || !matches!(body.get(idx + 1), Some(Node::Char(d)) if d.is_ascii_digit())
                {
                    return false;
                }
                seen_exp = true;
                prev_was_digit = false;
            }
            Node::Scripts { upper, lower }
                if idx + 1 == body.len()
                    && prev_was_digit
                    && !upper.is_empty()
                    && lower.is_empty()
                    && is_numeric_script_nodes(upper) => {}
            _ => return false,
        }
    }
    has_digit
}

fn is_base_unit_str(s: &str) -> bool {
    if matches!(
        s,
        "°C" | "°F" | "℃" | "℉" | "Ω" | "mΩ" | "kΩ" | "MΩ" | "GΩ" | "μΩ" | "µΩ" | "℧" | "Å"
    ) {
        return true;
    }
    if let Some(rest) = s.strip_prefix(['μ', 'µ']) {
        return is_micro_unit_suffix(rest);
    }
    matches!(
        s,
        "m" | "fm"
            | "pm"
            | "nm"
            | "mm"
            | "cm"
            | "dm"
            | "km"
            | "L"
            | "mL"
            | "cL"
            | "dL"
            | "hL"
            | "s"
            | "fs"
            | "ps"
            | "ns"
            | "ms"
            | "min"
            | "h"
            | "d"
            | "Hz"
            | "mHz"
            | "kHz"
            | "MHz"
            | "GHz"
            | "THz"
            | "rpm"
            | "g"
            | "ng"
            | "mg"
            | "kg"
            | "t"
            | "u"
            | "Da"
            | "kDa"
            | "mol"
            | "nmol"
            | "mmol"
            | "kmol"
            | "N"
            | "mN"
            | "kN"
            | "MN"
            | "Pa"
            | "hPa"
            | "kPa"
            | "MPa"
            | "GPa"
            | "bar"
            | "mbar"
            | "atm"
            | "mmHg"
            | "Torr"
            | "J"
            | "mJ"
            | "kJ"
            | "MJ"
            | "cal"
            | "kcal"
            | "eV"
            | "meV"
            | "keV"
            | "MeV"
            | "GeV"
            | "TeV"
            | "W"
            | "nW"
            | "mW"
            | "kW"
            | "MW"
            | "GW"
            | "Wh"
            | "kWh"
            | "A"
            | "pA"
            | "nA"
            | "mA"
            | "kA"
            | "V"
            | "nV"
            | "mV"
            | "kV"
            | "MV"
            | "F"
            | "fF"
            | "pF"
            | "nF"
            | "mF"
            | "S"
            | "mS"
            | "C"
            | "pC"
            | "nC"
            | "mC"
            | "Wb"
            | "T"
            | "nT"
            | "mT"
            | "G"
            | "H"
            | "nH"
            | "mH"
            | "K"
            | "mK"
            | "cd"
            | "lm"
            | "lx"
            | "Bq"
            | "Gy"
            | "Sv"
            | "kat"
            | "rad"
            | "mrad"
            | "sr"
            | "dB"
            | "dBm"
            | "Np"
            | "bit"
            | "B"
            | "kB"
            | "MB"
            | "GB"
            | "TB"
            | "KiB"
            | "MiB"
            | "GiB"
    )
}

fn is_unit_token_slice(nodes: &[Node], allow_one: bool) -> bool {
    if nodes.is_empty() {
        return false;
    }
    if allow_one && matches!(nodes, [Node::Char('1')]) {
        return true;
    }
    let mut current = String::new();
    let mut seen_unit = false;
    let mut after_script = false;
    let mut depth = 0i32;
    let flush = |current: &mut String, seen_unit: &mut bool| -> bool {
        if current.is_empty() {
            return true;
        }
        if !is_base_unit_str(current) {
            return false;
        }
        current.clear();
        *seen_unit = true;
        true
    };
    for node in nodes {
        match node {
            Node::Char(' ' | '·' | '⋅') => {
                if !flush(&mut current, &mut seen_unit) {
                    return false;
                }
                after_script = false;
            }
            Node::Char('(') => {
                if !flush(&mut current, &mut seen_unit) {
                    return false;
                }
                depth += 1;
                after_script = false;
            }
            Node::Char(')') => {
                if !flush(&mut current, &mut seen_unit) {
                    return false;
                }
                depth -= 1;
                if depth < 0 {
                    return false;
                }
                after_script = false;
            }
            Node::Char(c) if c.is_ascii_alphabetic() || "μµΩ℧Å°℃℉".contains(*c) => {
                if after_script {
                    return false;
                }
                current.push(*c);
            }
            Node::Scripts { upper, lower }
                if (!current.is_empty() || after_script)
                    && !upper.is_empty()
                    && lower.is_empty()
                    && is_numeric_script_nodes(upper) =>
            {
                if !flush(&mut current, &mut seen_unit) {
                    return false;
                }
                after_script = true;
            }
            _ => return false,
        }
    }
    flush(&mut current, &mut seen_unit) && seen_unit && depth == 0
}

fn is_measurement_unit(unit: &[Node]) -> bool {
    let mut end = unit.len();
    while end > 0 {
        match &unit[end - 1] {
            Node::Char(c) if super::units::closing_punctuation(*c) => end -= 1,
            Node::Scripts { upper, lower }
                if !upper.is_empty() && lower.is_empty() && is_numeric_script_nodes(upper) =>
            {
                end -= 1;
            }
            _ => break,
        }
    }
    let core = &unit[..end];
    if let [Node::Fraction(num, den)] = core {
        return is_unit_token_slice(num, true) && is_unit_token_slice(den, false);
    }
    if core.is_empty() || core.len() > 8 {
        return false;
    }
    let mut s = String::with_capacity(core.len() * 2);
    for node in core {
        let Node::Char(c) = node else {
            return false;
        };
        s.push(*c);
    }
    is_base_unit_str(&s)
}

pub(super) fn break_after_priority(units: &[&[Node]], i: usize) -> BreakPriority {
    let unit = units[i];
    let Some(Node::Char(last)) = unit.last() else {
        return BreakPriority::None;
    };
    if is_clause_punct(*last) {
        // Keep short variable range annotations like `x: 0 → 1` together.
        if *last == ':'
            && unit.len() <= 2
            && matches!(unit.first(), Some(Node::Char(c)) if c.is_ascii_alphabetic())
        {
            return BreakPriority::None;
        }
        return BreakPriority::Clause;
    }
    if last.is_whitespace() {
        let prev_idx = units[..i].iter().rposition(|u| !is_whitespace_span(u));
        let prev = prev_idx.map(|p| units[p]);
        let next = units[i + 1..]
            .iter()
            .copied()
            .find(|u| !is_whitespace_span(u));
        if let Some(next) = next {
            if break_before(next) {
                return BreakPriority::Math;
            }
            if prev.is_some_and(is_math_operator_unit) && is_math_token(next) {
                return BreakPriority::None;
            }
            if is_differential_unit(next) && prev.is_some_and(is_math_token) {
                return BreakPriority::None;
            }
            if let Some(p_idx) = prev_idx
                && is_numeric_quantity_value(units[p_idx])
                && is_measurement_unit(next)
            {
                let attached_to_ident = matches!(units[p_idx].first(), Some(Node::Char('(')))
                    && p_idx > 0
                    && matches!(units[p_idx - 1].last(), Some(Node::Char(c)) if c.is_ascii_alphabetic());
                if !attached_to_ident {
                    return BreakPriority::None;
                }
            }
            if prev.is_some_and(|p| {
                p.len() <= 2
                    && matches!(p.first(), Some(Node::Char(c)) if c.is_ascii_alphabetic())
                    && matches!(p.last(), Some(Node::Char(':')))
            }) && is_math_token(next)
            {
                return BreakPriority::None;
            }
        }
        return BreakPriority::Word;
    }
    BreakPriority::None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text;
    #[test]
    fn grouping_preserves_every_node_and_scripts_stay_attached() {
        for source in [
            "1. 测试 abcXYZ + x₁² = (a+b)/(c+d)，结束。",
            "(1) 条目及内容。",
            "⟦a | b; c | d⟧\n---\n最后一页",
            "((((((x)))))) = y + z",
            "value",
        ] {
            let nodes = text::parse(source);
            let grouped = units(&nodes);
            let flattened: Vec<_> = grouped.iter().flat_map(|u| u.iter().cloned()).collect();
            assert_eq!(flattened, nodes);
            assert!(
                grouped
                    .iter()
                    .all(|u| !matches!(u[0], Node::Scripts { .. }))
            );
        }
    }
    #[test]
    fn word_and_punctuation_limits_apply_before_joining_relations() {
        let source = format!("{}{}⇒  a，b\n。", "x".repeat(25), "，".repeat(64));
        let nodes = text::parse(&source);
        let groups = units(&nodes);
        assert_eq!(
            groups.iter().map(|g| g.len()).collect::<Vec<_>>(),
            [24, 64, 1, 5, 1, 1, 1]
        );
        assert_eq!(groups[3], text::parse("⇒  a，"));
    }
    #[test]
    fn paragraphs_identify_questions_and_subitems_without_guessing_equations() {
        for (source, sub, heading) in [
            ("1. 邻域", false, true),
            ("一、图论", false, true),
            ("第7题 DFA", false, true),
            ("(1) 共同近邻", true, false),
            ("a) 解答", true, false),
            ("- 步骤", true, false),
            ("x=1.5", false, false),
            ("(a+b)=c", false, false),
            ("3.5 m/s", false, false),
            ("0.25 = 1/4", false, false),
            ("(x) = 2", false, false),
            ("(1) + (2)", false, false),
            ("（A） ⇒ B", false, false),
        ] {
            let nodes = text::parse(source);
            let grouped = units(&nodes);
            let style = paragraph(&grouped, 30.);
            assert_eq!(style.indent > 0., sub, "{source}");
            assert_eq!(style.gap_before, heading, "{source}");
        }
    }
    #[test]
    fn relation_signs_and_spaced_right_hand_expressions_are_one_wrap_unit() {
        let nodes = text::parse("(8) (A→B)∧(C→D)∧(A∨C) ⇒ (B∨D)");
        let grouped = units(&nodes);
        let arrow = grouped
            .iter()
            .find(|u| matches!(u.first(), Some(Node::Char('⇒'))))
            .unwrap();
        assert!(arrow.iter().any(|n| matches!(n, Node::Char('B'))));
        assert!(arrow.iter().any(|n| matches!(n, Node::Char('D'))));
        let flat: Vec<_> = grouped.iter().flat_map(|u| u.iter().cloned()).collect();
        assert_eq!(flat, nodes);
    }
    #[test]
    fn body_insets_keep_rule_phase_and_leave_tiny_pages_usable() {
        let original = Parameters {
            font_size: 30.,
            line_spacing: 60.,
            left_margin: 50.,
            right_margin: 50.,
            top_margin: 40.,
            bottom_margin: 40.,
            ..Parameters::default()
        };
        let adjusted = parameters(&original, 800, 1000);
        assert!(adjusted.left_margin > original.left_margin);
        assert_eq!(adjusted.top_margin - original.top_margin, 60.);
        assert_eq!(adjusted.bottom_margin - original.bottom_margin, 60.);
        let tiny = parameters(&original, 160, 180);
        assert_eq!(tiny.left_margin, original.left_margin);
        assert_eq!(tiny.top_margin, original.top_margin);
    }

    #[test]
    fn unary_signs_stay_attached_and_math_spaces_rank_below_clause_and_word_breaks() {
        let nodes = text::parse("取 x=-1：B=-¼；cos x = (1-t²)/(1+t²)，x dx");
        let grouped = units(&nodes);
        assert!(
            grouped.iter().any(|u| *u == text::parse("=-¼；")),
            "unary minus and fraction should remain one relation unit: {grouped:?}"
        );
        // Space between `cos` and `x` must not be a word break.
        let cos_idx = grouped
            .iter()
            .position(|u| *u == text::parse("cos"))
            .unwrap();
        assert_eq!(
            break_after_priority(&grouped, cos_idx + 1),
            BreakPriority::None
        );
        // Space before `= ...` must rank below Clause/Word breaks.
        let before_eq = grouped
            .iter()
            .position(|u| {
                matches!(u.first(), Some(Node::Char('=')))
                    && matches!(u.get(1), Some(Node::Char(' ')))
            })
            .unwrap()
            - 1;
        assert_eq!(
            break_after_priority(&grouped, before_eq),
            BreakPriority::Math
        );
        // Space before `dx` must not strand `dx` on a new line.
        let before_dx = grouped.len() - 2;
        assert_eq!(
            break_after_priority(&grouped, before_dx),
            BreakPriority::None
        );
    }

    #[test]
    fn cjk_parenthetical_prose_stays_unfused_while_math_groups_stay_intact() {
        let prose_nodes = text::parse("反常积分（瑕点在端点）：");
        let prose_units = units(&prose_nodes);
        assert!(
            prose_units.iter().any(|u| *u == text::parse("瑕")),
            "CJK prose inside parentheses should remain individual glyphs: {prose_units:?}"
        );
        let math_nodes = text::parse("配方 (x-1)²+4");
        let math_units = units(&math_nodes);
        assert!(
            math_units.iter().any(|u| *u == text::parse("(x-1)²")),
            "short math parentheses should stay grouped: {math_units:?}"
        );
    }

    #[test]
    fn homework_recognizes_exercise_headings_solutions_and_derivations_without_math_false_positives()
     {
        for (source, kind, indent_positive, heading) in [
            ("习题 5-7 反常积分", ParagraphKind::Heading, false, true),
            ("例1 求极限", ParagraphKind::Heading, false, true),
            ("解：先做带余除法：", ParagraphKind::Solution, false, false),
            ("证明：由题设知", ParagraphKind::Solution, false, false),
            ("=exp(-½)", ParagraphKind::Derivation, true, false),
            ("- ½x²", ParagraphKind::Body, false, false),
            ("一、二两式相加", ParagraphKind::Body, false, false),
            ("(x)dx", ParagraphKind::Body, false, false),
        ] {
            let nodes = text::parse(source);
            let grouped = units(&nodes);
            let style = paragraph(&grouped, 30.);
            assert_eq!(style.kind, kind, "{source}");
            assert_eq!(style.indent > 0., indent_positive, "{source}");
            assert_eq!(style.gap_before, heading, "{source}");
        }
        let roomy = Parameters {
            font_size: 66.,
            line_spacing: 110.,
            left_margin: 100.,
            right_margin: 100.,
            top_margin: 140.,
            bottom_margin: 140.,
            ..Parameters::default()
        };
        let adjusted = parameters(&roomy, 1600, 2200);
        assert_eq!(adjusted.top_margin, roomy.top_margin);
        assert_eq!(adjusted.bottom_margin, roomy.bottom_margin);
        assert!(adjusted.left_margin > roomy.left_margin);
        assert!(adjusted.left_margin - roomy.left_margin < 50.);
    }
    #[test]
    fn prime_scripts_keep_trailing_scripts_attached_and_match_operators() {
        for sample in ["f₀′²", "f₀′₂", "f₀′′²", "f₀′_(2)", "y₀′^(2)"] {
            let nodes = text::parse(sample);
            let grouped = units_with_prime_scripts(&nodes, true);
            assert_eq!(
                grouped.len(),
                1,
                "{sample}: expected single unit, got {grouped:?}"
            );
            assert!(
                grouped
                    .iter()
                    .all(|u| !matches!(u[0], Node::Scripts { .. })),
                "{sample}: isolated script unit in {grouped:?}"
            );
        }
        let sin_nodes = text::parse("sin′₂ x");
        let sin_units = units_with_prime_scripts(&sin_nodes, true);
        assert_eq!(ascii_word_text(sin_units[0]).as_deref(), Some("sin"));
        assert!(is_math_operator_unit(sin_units[0]));

        let max_nodes = text::parse("max'₀ x");
        let max_units = units_with_prime_scripts(&max_nodes, true);
        assert_eq!(ascii_word_text(max_units[0]).as_deref(), Some("max"));
        assert!(is_math_operator_unit(max_units[0]));

        let dont_nodes = text::parse("don't");
        let dont_units = units_with_prime_scripts(&dont_nodes, true);
        assert_eq!(ascii_word_text(&dont_nodes), None);
        assert!(!is_math_operator_unit(dont_units[0]));

        let eq_nodes = text::parse("f(x)=′₀");
        let eq_units = units_with_prime_scripts(&eq_nodes, true);
        assert!(
            eq_units
                .iter()
                .all(|u| !matches!(u[0], Node::Scripts { .. })),
            "f(x)=′₀ produced isolated script unit: {eq_units:?}"
        );
    }

    #[test]
    fn decimals_thousands_and_quantity_units_stay_unbroken_without_merging_lists() {
        for intact in [
            "4.7",
            ".5",
            "3.14159",
            "1.2.3",
            "1,024",
            "12,345.67",
            "25°C",
            "30°15′45′′",
            "30°15′45.5″",
            "99.5%",
            "a.s.",
            "i.i.d.",
        ] {
            let nodes = text::parse(intact);
            let grouped = units(&nodes);
            assert_eq!(
                grouped.len(),
                1,
                "{intact} should stay one unit: {grouped:?}"
            );
            let flat: Vec<_> = grouped.iter().flat_map(|u| u.iter().cloned()).collect();
            assert_eq!(flat, nodes);
        }

        // Trailing punctuation attaches to the complete decimal and remains a Clause break.
        for (source, expected_unit) in [("4.7,", "4.7,"), ("1.0，", "1.0，")] {
            let nodes = text::parse(source);
            let grouped = units(&nodes);
            assert_eq!(grouped.len(), 1, "{source}: {grouped:?}");
            assert_eq!(grouped[0], text::parse(expected_unit));
            assert_eq!(break_after_priority(&grouped, 0), BreakPriority::Clause);
        }

        // Do not fuse list numbering, ellipses, ranges, coordinates, malformed commas,
        // non-unit Greek prefixes, subscripted micro units, or trailing prose after suffixes.
        for separate in [
            "1. 邻域",
            "1..10",
            "1...n",
            "1,2,3",
            "0,1",
            "1234,567",
            "1,2345",
            "50%of",
            "30°sin",
            "μx",
            "μx₁",
            "μdx",
            "μs₁",
        ] {
            let nodes = text::parse(separate);
            let grouped = units(&nodes);
            assert!(
                grouped.len() > 1,
                "{separate} should not fuse into one unit: {grouped:?}"
            );
        }

        // Spaces between numeric quantity values and SI/engineering units must not wrap.
        for qty in [
            "4.7 kΩ",
            ".5 μs",
            "25 °C",
            "400–700 nm",
            "3.0×10⁸ m/s",
            "(9.81±0.02) m/s²",
            "R = 4.7 kΩ",
            "10 cm⁻³",
            "50 W/(m·K)",
            "60 1/s",
            "½ kg",
            "(1.5e-3) s",
            "(-40) °C",
        ] {
            let nodes = text::parse(qty);
            let grouped = units(&nodes);
            let space_idx = grouped
                .iter()
                .rposition(|u| is_whitespace_span(u))
                .unwrap_or_else(|| panic!("missing space in {qty}: {grouped:?}"));
            assert_eq!(
                break_after_priority(&grouped, space_idx),
                BreakPriority::None,
                "{qty}: {grouped:?}"
            );
        }

        // Every space in a multi-space gap (such as english_spacing output) must stay unbroken.
        let double_space_nodes = text::parse("10  Hz");
        let double_space_units = units(&double_space_nodes);
        let space_indices: Vec<_> = double_space_units
            .iter()
            .enumerate()
            .filter_map(|(i, u)| is_whitespace_span(u).then_some(i))
            .collect();
        assert_eq!(
            space_indices.len(),
            2,
            "expected two spaces in {double_space_units:?}"
        );
        for idx in space_indices {
            assert_eq!(
                break_after_priority(&double_space_units, idx),
                BreakPriority::None,
                "10  Hz space {idx}: {double_space_units:?}"
            );
        }

        // Non-unit prose/equations/identifiers keep Word or Clause break priorities.
        for (source, target_priority) in [
            ("3 cases", BreakPriority::Word),
            ("由式 (1) m = 2", BreakPriority::Word),
            ("10, Hz", BreakPriority::Clause),
            ("x² m", BreakPriority::Word),
            ("1 a", BreakPriority::Word),
            ("2 μx", BreakPriority::Word),
            ("1 a/b", BreakPriority::Word),
            ("2 x/y", BreakPriority::Word),
            ("3 dx/dt", BreakPriority::Word),
            ("1 yes/no", BreakPriority::Word),
            ("2 sin(x)/cos(x)", BreakPriority::Word),
            ("(1.2) m", BreakPriority::Word),
            ("(1-1) C", BreakPriority::Word),
            ("e(-1) s", BreakPriority::Word),
            ("E(1.5) V", BreakPriority::Word),
            ("x1 m", BreakPriority::Word),
            ("v0 s", BreakPriority::Word),
            ("R1 C", BreakPriority::Word),
            ("10_{max} m", BreakPriority::Word),
            ("2ˣ m", BreakPriority::Word),
            ("1ₙ s", BreakPriority::Word),
            ("2 C₁", BreakPriority::Word),
            ("1.2.3 m", BreakPriority::Word),
        ] {
            let nodes = text::parse(source);
            let grouped = units(&nodes);
            let idx = if target_priority == BreakPriority::Clause {
                grouped
                    .iter()
                    .position(|u| matches!(u.last(), Some(Node::Char(','))))
                    .unwrap()
            } else if source == "由式 (1) m = 2" {
                grouped
                    .iter()
                    .enumerate()
                    .find(|(i, u)| {
                        *i > 0 && is_whitespace_span(u) && grouped[*i - 1] == text::parse("(1)")
                    })
                    .map(|(i, _)| i)
                    .unwrap()
            } else {
                grouped.iter().rposition(|u| is_whitespace_span(u)).unwrap()
            };
            assert_eq!(
                break_after_priority(&grouped, idx),
                target_priority,
                "{source}: {grouped:?}"
            );
        }
    }
}
