//! 2026-10-15：基底及其脚标是同一个换行单元，防止窄纸把化学价态/积分上下限单独放到下一行。
use crate::Parameters;
use crate::text::Node;
use icu_properties::{CodePointMapData, props::Script};
pub(super) fn closing_punctuation(c: char) -> bool {
    "，。；：！？、,.!?;:)]}）】〕〉》」』”’…".contains(c)
}

fn latin_word_unit(unit: &[Node]) -> bool {
    match unit {
        [Node::Char(c)] => {
            c.is_ascii_alphanumeric()
                || (c.is_alphabetic() && CodePointMapData::<Script>::new().get(*c) == Script::Latin)
        }
        [Node::Accent(base, _)] => latin_word_unit(base),
        _ => false,
    }
}

// Join an apostrophe or hyphen only between word characters.
fn word_part(units: &[&[Node]], i: usize) -> bool {
    latin_word_unit(units[i])
        || (matches!(units[i], [Node::Char('\'' | '’' | '-')])
            && i > 0
            && i + 1 < units.len()
            && latin_word_unit(units[i - 1])
            && latin_word_unit(units[i + 1]))
}

pub(super) fn starts_wrap_group(units: &[&[Node]], i: usize) -> bool {
    if matches!(units[i], [Node::Char(c)] if c.is_whitespace() || closing_punctuation(*c)) {
        return false;
    }
    i == 0 || !word_part(units, i - 1) || !word_part(units, i)
}

pub(crate) fn is_unicode_prime(c: char) -> bool {
    matches!(c, '′' | '″' | '‴' | '⁗')
}

pub(crate) fn is_prime_char(c: char) -> bool {
    c == '\'' || is_unicode_prime(c)
}

pub(crate) fn is_prime_script_base(node: &Node) -> bool {
    matches!(node, Node::Char(c) if !c.is_whitespace() && !is_prime_char(*c) && !matches!(c,
        '(' | '[' | '{' | '（' | '【' | '〔'
            | '=' | '+' | '-' | '−' | '±' | '×' | '÷' | '·' | '<' | '>'
            | ',' | ';' | ':' | '，' | '。' | '；' | '：' | '、' | '！' | '？' | '!' | '?'
    )) || matches!(
        node,
        Node::Fraction(..)
            | Node::Radical(..)
            | Node::Accent(..)
            | Node::Arrow(_)
            | Node::Boxed { .. }
            | Node::Stack { .. }
    )
}

pub(super) fn layout_units_with_prime_scripts(nodes: &[Node], prime_scripts: bool) -> Vec<&[Node]> {
    let mut units = Vec::new();
    let mut index = 0;
    while index < nodes.len() {
        let start = index;
        index += 1;
        let prime_base = is_prime_script_base(&nodes[start]);
        let base = prime_base || matches!(&nodes[start], Node::Char(c) if !c.is_whitespace());
        if base {
            let mut prime_run = 0;
            if prime_scripts && prime_base {
                let run = nodes[index..]
                    .iter()
                    .take_while(|n| matches!(n, Node::Char(c) if is_prime_char(*c)))
                    .count();
                if run > 0
                    && matches!(
                        nodes.get(index + run),
                        Some(Node::Scripts { lower, .. }) if !lower.is_empty()
                    )
                {
                    prime_run = run;
                    index += run;
                }
            }
            let scripts_start = index;
            while matches!(nodes.get(index), Some(Node::Scripts { .. })) {
                index += 1;
            }
            if prime_scripts
                && prime_base
                && prime_run == 0
                && index == scripts_start + 1
                && matches!(
                    nodes.get(scripts_start),
                    Some(Node::Scripts { upper, lower }) if upper.is_empty() && !lower.is_empty()
                )
            {
                let before_primes = index;
                while matches!(nodes.get(index), Some(Node::Char(c)) if is_unicode_prime(*c)) {
                    index += 1;
                }
                if index > before_primes {
                    // Keep any scripts immediately following the absorbed Unicode prime(s)
                    // attached so inputs like f₀′² or f₀′₂ never split off an orphaned script unit.
                    while matches!(nodes.get(index), Some(Node::Scripts { .. })) {
                        index += 1;
                    }
                }
            }
        }
        units.push(&nodes[start..index]);
    }
    units
}

// 2026-10-15：汉字、假名、韩文与全角标点维持正文整格；拉丁/希腊字母、数字和公式符号自然行进。
pub(super) fn keeps_grid_cell(nodes: &[Node]) -> bool {
    matches!(nodes, [Node::Char(c)] if !super::glyph::is_circled(*c) && matches!(*c as u32,
        0x2e80..=0xa4cf | 0xac00..=0xd7af | 0xf900..=0xfaff | 0xff00..=0xffef | 0x20000..=0x323af))
}

pub(super) fn fixed_cell(nodes: &[Node], p: &Parameters) -> Option<f32> {
    if !p.monospaced {
        return None;
    }
    match nodes {
        [Node::Char(c)] if c.is_ascii() => Some((p.font_size / 2.).max(1.)),
        _ if keeps_grid_cell(nodes) => Some(p.font_size),
        _ => None,
    }
}
