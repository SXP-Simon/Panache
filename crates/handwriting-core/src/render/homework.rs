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
        Node::Break | Node::Newline | Node::Image { .. } | Node::Table(_) | Node::Circuit(_)
    )
}

fn is_cjk(c: char) -> bool {
    matches!(c as u32, 0x3400..=0x4dbf | 0x4e00..=0x9fff | 0xf900..=0xfaff | 0x20000..=0x323af)
}

/// Count base units, keeping scripts attached to their base throughout the bounded lookahead.
fn cluster_len(units: &[&[Node]]) -> usize {
    let ascii_word = |unit: &[Node]| matches!(unit[0], Node::Char(c) if c.is_ascii_alphanumeric());
    if ascii_word(units[0]) {
        return units.iter().take(24).take_while(|u| ascii_word(u)).count();
    }
    let Node::Char(open @ ('(' | '[' | '（')) = units[0][0] else {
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
        match &unit[0] {
            node if structural(node) => break,
            Node::Char(c) if *c == open => depth += 1,
            Node::Char(c) if *c == close => {
                depth -= 1;
                if depth == 0 {
                    // Keep CJK prose parentheticals like （瑕点在端点） as individual glyphs so
                    // word spacing, optical kerning, and natural wrapping still apply.
                    return if cjk_count >= 2 { 1 } else { i + 1 };
                }
            }
            Node::Char(c) if is_cjk(*c) => cjk_count += 1,
            _ => (),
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
    units_with_prime_scripts(nodes, true)
}

pub(super) fn units_with_prime_scripts(nodes: &[Node], prime_scripts: bool) -> Vec<&[Node]> {
    let bases = super::units::layout_units_with_prime_scripts(nodes, prime_scripts);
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
                | Node::Accent(..)
                | Node::Arrow(_)
                | Node::Stack { .. }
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
            | Node::Accent(..)
            | Node::Arrow(_)
            | Node::Stack { .. },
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

pub(super) fn break_after_priority(units: &[&[Node]], i: usize) -> BreakPriority {
    let unit = units[i];
    let Some(Node::Char(last)) = unit.last() else {
        return BreakPriority::None;
    };
    if "，。；：！？、,.!?;:".contains(*last) {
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
        let prev = i.checked_sub(1).and_then(|p| units.get(p).copied());
        let next = units.get(i + 1).copied();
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
}
