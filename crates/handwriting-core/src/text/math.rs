//! 行内根式与分式。识别失败时由调用方按原位置继续匹配。
use super::{
    BinomSyntax, CancelSyntax, EvalSyntax, Node, RootSyntax, SlashScripts, nodes, script_char,
    token,
};

#[allow(clippy::too_many_arguments)]
pub(super) fn radical(
    chars: &[char],
    pairs: &[Option<usize>],
    start: usize,
    depth: usize,
    slash_scripts: SlashScripts,
    root_syntax: RootSyntax,
    eval_syntax: EvalSyntax,
    binom_syntax: BinomSyntax,
    cancel_syntax: CancelSyntax,
) -> Option<(Node, usize)> {
    let (index, after_sign) = radical_prefix(
        chars,
        pairs,
        start,
        depth,
        slash_scripts,
        root_syntax,
        eval_syntax,
        binom_syntax,
        cancel_syntax,
    )?;
    let body = skip_spaces(chars, after_sign);
    if matches!(chars.get(body), Some('(' | '{'))
        && let Some(close) = pairs[body]
    {
        return Some((
            Node::Radical(
                nodes(
                    &chars[body + 1..close],
                    depth,
                    slash_scripts,
                    root_syntax,
                    eval_syntax,
                    binom_syntax,
                    cancel_syntax,
                ),
                index,
            ),
            close + 1,
        ));
    }
    let count = chars[body..]
        .iter()
        .take_while(|&&c| token(c) || ('α'..='ω').contains(&c))
        .count();
    if count == 0 {
        return None;
    }
    let end = body + count;
    Some((
        Node::Radical(
            nodes(
                &chars[body..end],
                depth,
                slash_scripts,
                root_syntax,
                eval_syntax,
                binom_syntax,
                cancel_syntax,
            ),
            index,
        ),
        end,
    ))
}

#[allow(clippy::too_many_arguments)]
fn radical_prefix(
    chars: &[char],
    pairs: &[Option<usize>],
    start: usize,
    depth: usize,
    slash_scripts: SlashScripts,
    root_syntax: RootSyntax,
    eval_syntax: EvalSyntax,
    binom_syntax: BinomSyntax,
    cancel_syntax: CancelSyntax,
) -> Option<(Vec<Node>, usize)> {
    let root_digits = match root_syntax {
        RootSyntax::Legacy => "⁰¹²³⁴⁵⁶⁷⁸⁹ⁿ",
        RootSyntax::General => "⁰¹²³⁴⁵⁶⁷⁸⁹ⁿⁱˣʸᵏᵐ",
    };
    match chars[start] {
        '√' => Some((vec![], start + 1)),
        '∛' => Some((vec![Node::Char('3')], start + 1)),
        '∜' => Some((vec![Node::Char('4')], start + 1)),
        '\\' if chars[start..].starts_with(&['\\', 's', 'q', 'r', 't'])
            && chars
                .get(start + 5)
                .is_none_or(|c| !c.is_ascii_alphabetic()) =>
        {
            let index_start = skip_spaces(chars, start + 5);
            if chars.get(index_start) == Some(&'[')
                && let Some(close) = pairs[index_start]
            {
                return Some((
                    nodes(
                        &chars[index_start + 1..close],
                        depth,
                        slash_scripts,
                        root_syntax,
                        eval_syntax,
                        binom_syntax,
                        cancel_syntax,
                    ),
                    close + 1,
                ));
            }
            Some((vec![], index_start))
        }
        c if root_digits.contains(c) => {
            // Preserve x³ in x³√(x) and a²³ in a²³√(b) as superscripts on their own base.
            if root_syntax == RootSyntax::General
                && start > 0
                && matches!(chars[start - 1], prev if prev.is_alphanumeric() || ")]}|".contains(prev) || script_char(prev).is_some())
            {
                return None;
            }
            let end = start
                + chars[start..]
                    .iter()
                    .take_while(|&&c| root_digits.contains(c))
                    .count();
            if chars.get(end) != Some(&'√') {
                return None;
            }
            let index = chars[start..end]
                .iter()
                .map(|&c| Node::Char(script_char(c).map_or(c, |(v, _)| v)))
                .collect();
            Some((index, end + 1))
        }
        _ => None,
    }
}

fn skip_spaces(chars: &[char], start: usize) -> usize {
    start + chars[start..].iter().take_while(|&&c| c == ' ').count()
}

pub(super) fn vulgar_fraction(ch: char) -> Option<Node> {
    let (numerator, denominator) = match ch {
        '½' => ('1', '2'),
        '⅓' => ('1', '3'),
        '⅔' => ('2', '3'),
        '¼' => ('1', '4'),
        '¾' => ('3', '4'),
        '⅕' => ('1', '5'),
        '⅖' => ('2', '5'),
        '⅗' => ('3', '5'),
        '⅘' => ('4', '5'),
        '⅙' => ('1', '6'),
        '⅚' => ('5', '6'),
        '⅛' => ('1', '8'),
        '⅜' => ('3', '8'),
        '⅝' => ('5', '8'),
        '⅞' => ('7', '8'),
        _ => return None,
    };
    Some(Node::Fraction(
        vec![Node::Char(numerator)],
        vec![Node::Char(denominator)],
    ))
}

/// 斜线必须紧邻两侧操作数，分母可以是函数调用，例如 a/f(x)；
/// `SlashScripts::Symmetric` 额外对称识别分子函数调用、括号后缀、重音、撇号、阶乘及偏导符号。
#[allow(clippy::too_many_arguments)]
pub(super) fn slash_fraction(
    chars: &[char],
    pairs: &[Option<usize>],
    start: usize,
    depth: usize,
    slash_scripts: SlashScripts,
    root_syntax: RootSyntax,
    eval_syntax: EvalSyntax,
    binom_syntax: BinomSyntax,
    cancel_syntax: CancelSyntax,
) -> Option<(Node, usize)> {
    if slash_scripts == SlashScripts::Symmetric {
        return symmetric_slash_fraction(chars, pairs, start, depth);
    }
    if token(chars[start]) && start > 0 && token(chars[start - 1]) {
        return None;
    }
    let (numerator, slash) = operand(chars, pairs, start, slash_scripts)?;
    if chars.get(slash) != Some(&'/') {
        return None;
    }
    let denominator_start = slash + 1;
    let (mut denominator, mut end) = operand(chars, pairs, denominator_start, slash_scripts)?;
    if chars[denominator_start] != '('
        && chars.get(end) == Some(&'(')
        && let Some(close) = pairs[end]
    {
        end = close + 1;
        denominator = &chars[denominator_start..end];
    }
    if slash_scripts == SlashScripts::Denominator {
        let operand_end = end;
        let mut saw_script =
            operand_end > denominator_start && script_char(chars[operand_end - 1]).is_some();
        loop {
            if chars.get(end).is_some_and(|&c| script_char(c).is_some()) {
                end += 1;
                saw_script = true;
            } else if matches!(chars.get(end), Some('^' | '_'))
                && matches!(chars.get(end + 1), Some('(' | '{'))
                && let Some(close) = pairs.get(end + 1).copied().flatten()
            {
                end = close + 1;
                saw_script = true;
            } else if saw_script
                && chars.get(end) == Some(&super::STAGGERED_SCRIPT_SEPARATOR)
                && super::has_script_at(chars, pairs, end + 1)
            {
                end += 1;
            } else {
                break;
            }
        }
        if end != operand_end {
            // Keep the parentheses so (b+c)^{2} applies to the whole denominator.
            denominator = &chars[denominator_start..end];
        }
    }
    Some((
        Node::Fraction(
            nodes(
                numerator,
                depth,
                slash_scripts,
                root_syntax,
                eval_syntax,
                binom_syntax,
                cancel_syntax,
            ),
            nodes(
                denominator,
                depth,
                slash_scripts,
                root_syntax,
                eval_syntax,
                binom_syntax,
                cancel_syntax,
            ),
        ),
        end,
    ))
}

fn is_cjk_ideograph(c: char) -> bool {
    super::is_cjk_prose_char(c)
}

fn is_math_symbol_atom(c: char) -> bool {
    matches!(c, '∂' | '∇' | '∆' | '℘' | '∞')
}

fn atom_token(c: char) -> bool {
    (token(c) && !is_cjk_ideograph(c)) || is_math_symbol_atom(c)
}

fn is_math_letter(c: char) -> bool {
    (c.is_alphabetic() && !is_cjk_ideograph(c) && script_char(c).is_none())
        || matches!(c, '∂' | '∇' | '∆' | '℘')
}

fn is_prime(c: char) -> bool {
    matches!(c, '′' | '″' | '‴' | '⁗' | '‵' | '‶' | '‷')
}

fn consume_factorial(chars: &[char], start: usize) -> Option<usize> {
    let mut end = start;
    while chars.get(end) == Some(&'!') {
        end += 1;
    }
    if end == start || matches!(chars.get(end), Some('=' | '[')) {
        None
    } else {
        Some(end)
    }
}

fn consume_postfixes(
    chars: &[char],
    pairs: &[Option<usize>],
    start: usize,
    mut allow_factorial: bool,
) -> usize {
    let mut pos = start;
    let mut saw_script = start > 0 && script_char(chars[start - 1]).is_some();
    loop {
        if chars
            .get(pos)
            .is_some_and(|&c| super::accent(c) || is_prime(c))
        {
            pos += 1;
            allow_factorial = false;
            saw_script = false;
        } else if chars.get(pos).is_some_and(|&c| script_char(c).is_some()) {
            pos += 1;
            saw_script = true;
        } else if matches!(chars.get(pos), Some('^' | '_'))
            && matches!(chars.get(pos + 1), Some('(' | '{'))
            && let Some(close) = pairs.get(pos + 1).copied().flatten()
        {
            pos = close + 1;
            saw_script = true;
        } else if saw_script
            && chars.get(pos) == Some(&super::STAGGERED_SCRIPT_SEPARATOR)
            && super::has_script_at(chars, pairs, pos + 1)
        {
            pos += 1;
        } else if allow_factorial && let Some(after_bangs) = consume_factorial(chars, pos) {
            pos = after_bangs;
            allow_factorial = false;
            saw_script = false;
        } else {
            break;
        }
    }
    pos
}

fn can_take_factorial(segment: &[char]) -> bool {
    let digits_end = segment.iter().take_while(|c| c.is_ascii_digit()).count();
    let rest = &segment[digits_end..];
    if rest.is_empty() {
        digits_end > 0
    } else if digits_end > 0 && rest.iter().all(|&c| script_char(c).is_some()) {
        true
    } else {
        is_math_letter(rest[0]) && rest[1..].iter().all(|&c| script_char(c).is_some())
    }
}

fn is_callable_head(head: &[char]) -> bool {
    !head.is_empty()
        && !head.iter().any(|&c| is_cjk_ideograph(c))
        && head.iter().any(|&c| is_math_letter(c))
        && !matches!(head.last(), Some('!' | '.' | '%'))
}

fn symmetric_slash_fraction(
    chars: &[char],
    pairs: &[Option<usize>],
    start: usize,
    depth: usize,
) -> Option<(Node, usize)> {
    if atom_token(chars[start]) && start > 0 && atom_token(chars[start - 1]) {
        let cjk_to_math = is_cjk_ideograph(chars[start - 1])
            && !is_cjk_ideograph(chars[start])
            && script_char(chars[start]).is_none();
        if !cjk_to_math {
            return None;
        }
    }
    let (numerator, slash) = symmetric_operand(chars, pairs, start)?;
    if chars.get(slash) != Some(&'/') {
        return None;
    }
    let (denominator, end) = symmetric_operand(chars, pairs, slash + 1)?;
    if (chars.get(start) != Some(&'(') && numerator.iter().any(|&c| is_cjk_ideograph(c)))
        || (chars.get(slash + 1) != Some(&'(') && denominator.iter().any(|&c| is_cjk_ideograph(c)))
    {
        return None;
    }
    Some((
        Node::Fraction(
            nodes(
                numerator,
                depth,
                SlashScripts::Symmetric,
                RootSyntax::General,
                EvalSyntax::General,
                BinomSyntax::General,
                CancelSyntax::General,
            ),
            nodes(
                denominator,
                depth,
                SlashScripts::Symmetric,
                RootSyntax::General,
                EvalSyntax::General,
                BinomSyntax::General,
                CancelSyntax::General,
            ),
        ),
        end,
    ))
}

fn symmetric_operand<'a>(
    chars: &'a [char],
    pairs: &[Option<usize>],
    start: usize,
) -> Option<(&'a [char], usize)> {
    if chars.get(start) == Some(&'(') {
        let close = pairs[start]?;
        let after_paren = close + 1;
        let end = consume_postfixes(chars, pairs, after_paren, true);
        return if end == after_paren {
            Some((&chars[start + 1..close], after_paren))
        } else {
            // Keep outer parentheses when scripts, accents, or factorials wrap the group.
            Some((&chars[start..end], end))
        };
    }
    let non_cjk_only =
        start > 0 && is_cjk_ideograph(chars[start - 1]) && !is_cjk_ideograph(chars[start]);
    let mut pos = start;
    loop {
        let seg_start = pos;
        while pos < chars.len()
            && atom_token(chars[pos])
            && !(non_cjk_only && is_cjk_ideograph(chars[pos]))
        {
            pos += 1;
        }
        if pos == seg_start {
            break;
        }
        let allow_fact = can_take_factorial(&chars[seg_start..pos]);
        let after_post = consume_postfixes(chars, pairs, pos, allow_fact);
        if after_post == pos {
            break;
        }
        pos = after_post;
    }
    if pos == start {
        return None;
    }
    if is_callable_head(&chars[start..pos])
        && chars.get(pos) == Some(&'(')
        && let Some(close) = pairs[pos]
    {
        pos = consume_postfixes(chars, pairs, close + 1, true);
    }
    Some((&chars[start..pos], pos))
}

fn operand<'a>(
    chars: &'a [char],
    pairs: &[Option<usize>],
    start: usize,
    _slash_scripts: SlashScripts,
) -> Option<(&'a [char], usize)> {
    if chars.get(start) == Some(&'(') {
        let close = pairs[start]?;
        return Some((&chars[start + 1..close], close + 1));
    }
    let mut pos = start;
    while pos < chars.len()
        && (token(chars[pos])
            || (pos > start
                && script_char(chars[pos - 1]).is_some()
                && chars[pos] == super::STAGGERED_SCRIPT_SEPARATOR
                && chars
                    .get(pos + 1)
                    .is_some_and(|&c| script_char(c).is_some())))
    {
        pos += 1;
    }
    (pos > start).then_some((&chars[start..pos], pos))
}
