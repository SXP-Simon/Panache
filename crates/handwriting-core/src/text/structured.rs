use super::{
    BinomSyntax, CancelSyntax, EvalSyntax, Node, RootSyntax, SlashScripts, parse_inline,
    table::split_top,
};

#[derive(Debug, Clone, PartialEq)]
pub struct Arrow {
    pub kind: ArrowKind,
    pub above: Vec<Node>,
    pub below: Vec<Node>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArrowKind {
    Right,
    Left,
    Both,
    Equilibrium,
    ReverseEquilibrium,
    DoubleRight,
    DoubleLeft,
    DoubleBoth,
    Mapsto,
    HookRight,
    HookLeft,
    LongEqual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoxStyle {
    Solid,
    Dashed,
    Double,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CancelStyle {
    Slash,
    Backslash,
    Cross,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InferBarStyle {
    Single,
    Double,
    None,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InferenceRule {
    pub premises: Vec<Vec<Node>>,
    pub conclusion: Vec<Node>,
    pub left: Vec<Node>,
    pub right: Vec<Node>,
    pub bar: InferBarStyle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerticalArrowKind {
    Down,
    Up,
    UpDown,
    DoubleDown,
    DoubleUp,
    DoubleUpDown,
    Equal,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VerticalArrow {
    pub kind: VerticalArrowKind,
    pub left: Vec<Node>,
    pub right: Vec<Node>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinomDelimiter {
    None,
    Paren,
    Bracket,
    Brace,
    Bar,
    DoubleBar,
    Angle,
    Floor,
    Ceiling,
}

fn parse_binom_delim(token: &str) -> Option<BinomDelimiter> {
    match token.trim() {
        "none" => Some(BinomDelimiter::None),
        "paren" => Some(BinomDelimiter::Paren),
        "bracket" => Some(BinomDelimiter::Bracket),
        "brace" => Some(BinomDelimiter::Brace),
        "bar" => Some(BinomDelimiter::Bar),
        "dbar" => Some(BinomDelimiter::DoubleBar),
        "angle" => Some(BinomDelimiter::Angle),
        "floor" => Some(BinomDelimiter::Floor),
        "ceil" => Some(BinomDelimiter::Ceiling),
        _ => None,
    }
}

fn parse_binom_header(source: &[char]) -> Option<(BinomDelimiter, BinomDelimiter, &[char])> {
    let prefix = "binom[";
    if !source
        .get(..prefix.len())
        .is_some_and(|s| s.iter().copied().eq(prefix.chars()))
    {
        return None;
    }
    let rest = &source[prefix.len()..];
    let close = rest.iter().position(|&c| c == ']')?;
    if rest.get(close + 1) != Some(&':') {
        return None;
    }
    let spec: String = rest[..close].iter().collect();
    let (left, right) = if let Some((l, r)) = spec.split_once(',') {
        (parse_binom_delim(l)?, parse_binom_delim(r)?)
    } else {
        let d = parse_binom_delim(&spec)?;
        (d, d)
    };
    Some((left, right, &rest[close + 2..]))
}

pub(super) enum Header {
    Arrow,
    Box(BoxStyle),
    Stack,
    Brace(bool),
    Root,
    Eval { double: bool },
    Binom,
    StyledBinom(BinomDelimiter, BinomDelimiter),
    Cancel(CancelStyle),
    Prescript,
    Inference(InferBarStyle),
    VerticalArrow,
}

pub(super) fn header_with_syntax(
    source: &[char],
    cancel_syntax: CancelSyntax,
) -> Option<(Header, &[char])> {
    let source = &source[source.iter().position(|c| !c.is_ascii_whitespace())?..];
    for (name, header) in [
        ("arrow:", Header::Arrow),
        ("box:", Header::Box(BoxStyle::Solid)),
        ("box[solid]:", Header::Box(BoxStyle::Solid)),
        ("box[dashed]:", Header::Box(BoxStyle::Dashed)),
        ("box[double]:", Header::Box(BoxStyle::Double)),
        ("stack:", Header::Stack),
        ("brace[over]:", Header::Brace(true)),
        ("brace[under]:", Header::Brace(false)),
        ("root:", Header::Root),
        ("eval:", Header::Eval { double: false }),
        ("eval[double]:", Header::Eval { double: true }),
        ("binom:", Header::Binom),
        ("prescript:", Header::Prescript),
    ] {
        if source
            .get(..name.len())
            .is_some_and(|s| s.iter().copied().eq(name.chars()))
        {
            return Some((header, &source[name.len()..]));
        }
    }
    if let Some((left, right, tail)) = parse_binom_header(source) {
        return Some((Header::StyledBinom(left, right), tail));
    }
    if cancel_syntax == CancelSyntax::General {
        for (name, header) in [
            ("cancel:", Header::Cancel(CancelStyle::Slash)),
            ("cancel[back]:", Header::Cancel(CancelStyle::Backslash)),
            ("cancel[cross]:", Header::Cancel(CancelStyle::Cross)),
            ("infer:", Header::Inference(InferBarStyle::Single)),
            ("infer[double]:", Header::Inference(InferBarStyle::Double)),
            ("infer[none]:", Header::Inference(InferBarStyle::None)),
            ("varrow:", Header::VerticalArrow),
        ] {
            if source
                .get(..name.len())
                .is_some_and(|s| s.iter().copied().eq(name.chars()))
            {
                return Some((header, &source[name.len()..]));
            }
        }
    }
    None
}

fn expression(
    value: &str,
    depth: usize,
    slash_scripts: SlashScripts,
    root_syntax: RootSyntax,
    eval_syntax: EvalSyntax,
    binom_syntax: BinomSyntax,
    cancel_syntax: CancelSyntax,
) -> Option<Vec<Node>> {
    let value = value.trim();
    let decoded;
    let value = if value.starts_with('"') {
        decoded = serde_json::from_str::<String>(value).ok()?;
        &decoded
    } else {
        value
    };
    if value.chars().any(char::is_control) {
        return None;
    }
    Some(parse_inline(
        value,
        depth + 1,
        slash_scripts,
        root_syntax,
        eval_syntax,
        binom_syntax,
        cancel_syntax,
    ))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn parse(
    header: Header,
    fields: &[char],
    depth: usize,
    slash_scripts: SlashScripts,
    root_syntax: RootSyntax,
    eval_syntax: EvalSyntax,
    binom_syntax: BinomSyntax,
    cancel_syntax: CancelSyntax,
) -> Option<Node> {
    if fields.len() > 16_000
        || depth > 24
        || (matches!(header, Header::Cancel(_)) && depth >= 24)
        || fields.iter().any(|c| c.is_control())
    {
        return None;
    }
    let parts = split_top(fields, ';')?;
    let (first, labels) = parts.split_first()?;
    if let Header::StyledBinom(left, right) = header {
        if binom_syntax != BinomSyntax::General {
            return None;
        }
        let [second] = labels else { return None };
        let upper = expression(
            first,
            depth,
            slash_scripts,
            root_syntax,
            eval_syntax,
            binom_syntax,
            cancel_syntax,
        )?;
        let lower = expression(
            second,
            depth,
            slash_scripts,
            root_syntax,
            eval_syntax,
            binom_syntax,
            cancel_syntax,
        )?;
        return (nonblank(&upper) && nonblank(&lower)).then_some(Node::StyledBinomial {
            upper,
            lower,
            left,
            right,
        });
    }
    if let Header::Inference(bar) = header {
        if cancel_syntax != CancelSyntax::General {
            return None;
        }
        let conclusion = expression(
            first,
            depth,
            slash_scripts,
            root_syntax,
            eval_syntax,
            binom_syntax,
            cancel_syntax,
        )?;
        if !nonblank(&conclusion) {
            return None;
        }
        let mut premises = Vec::new();
        let mut left = None;
        let mut right = None;
        for label in labels {
            let (key, value) = label.split_once('=')?;
            match key.trim() {
                "p" => {
                    if premises.len() >= 16 {
                        return None;
                    }
                    let prem = expression(
                        value,
                        depth,
                        slash_scripts,
                        root_syntax,
                        eval_syntax,
                        binom_syntax,
                        cancel_syntax,
                    )?;
                    if !nonblank(&prem) {
                        return None;
                    }
                    premises.push(prem);
                }
                "left" if left.is_none() => {
                    left = Some(expression(
                        value,
                        depth,
                        slash_scripts,
                        root_syntax,
                        eval_syntax,
                        binom_syntax,
                        cancel_syntax,
                    )?);
                }
                "right" if right.is_none() => {
                    right = Some(expression(
                        value,
                        depth,
                        slash_scripts,
                        root_syntax,
                        eval_syntax,
                        binom_syntax,
                        cancel_syntax,
                    )?);
                }
                _ => return None,
            }
        }
        return Some(Node::InferenceRule(InferenceRule {
            premises,
            conclusion,
            left: left.unwrap_or_default(),
            right: right.unwrap_or_default(),
            bar,
        }));
    }
    if matches!(header, Header::VerticalArrow) {
        if cancel_syntax != CancelSyntax::General {
            return None;
        }
        let kind = match first.trim() {
            "down" => VerticalArrowKind::Down,
            "up" => VerticalArrowKind::Up,
            "updown" => VerticalArrowKind::UpDown,
            "ddown" => VerticalArrowKind::DoubleDown,
            "dup" => VerticalArrowKind::DoubleUp,
            "dupdown" => VerticalArrowKind::DoubleUpDown,
            "eq" => VerticalArrowKind::Equal,
            _ => return None,
        };
        let mut left = None;
        let mut right = None;
        for label in labels {
            let (key, value) = label.split_once('=')?;
            match key.trim() {
                "left" if left.is_none() => {
                    left = Some(expression(
                        value,
                        depth,
                        slash_scripts,
                        root_syntax,
                        eval_syntax,
                        binom_syntax,
                        cancel_syntax,
                    )?);
                }
                "right" if right.is_none() => {
                    right = Some(expression(
                        value,
                        depth,
                        slash_scripts,
                        root_syntax,
                        eval_syntax,
                        binom_syntax,
                        cancel_syntax,
                    )?);
                }
                _ => return None,
            }
        }
        return Some(Node::VerticalArrow(VerticalArrow {
            kind,
            left: left.unwrap_or_default(),
            right: right.unwrap_or_default(),
        }));
    }
    if matches!(header, Header::Binom) {
        if binom_syntax != BinomSyntax::General {
            return None;
        }
        let [second] = labels else { return None };
        let upper = expression(
            first,
            depth,
            slash_scripts,
            root_syntax,
            eval_syntax,
            binom_syntax,
            cancel_syntax,
        )?;
        let lower = expression(
            second,
            depth,
            slash_scripts,
            root_syntax,
            eval_syntax,
            binom_syntax,
            cancel_syntax,
        )?;
        return (nonblank(&upper) && nonblank(&lower)).then_some(Node::Binomial(upper, lower));
    }
    if let Header::Eval { double } = header {
        if eval_syntax != EvalSyntax::General {
            return None;
        }
        let mut lower = None;
        let mut upper = None;
        for label in labels {
            let (key, value) = label.split_once('=')?;
            let slot = match key.trim() {
                "lower" if lower.is_none() => &mut lower,
                "upper" if upper.is_none() => &mut upper,
                _ => return None,
            };
            *slot = Some(expression(
                value,
                depth,
                slash_scripts,
                root_syntax,
                eval_syntax,
                binom_syntax,
                cancel_syntax,
            )?);
        }
        let body = expression(
            first,
            depth,
            slash_scripts,
            root_syntax,
            eval_syntax,
            binom_syntax,
            cancel_syntax,
        )?;
        let lower = lower.unwrap_or_default();
        let upper = upper.unwrap_or_default();
        return (nonblank(&body) && (nonblank(&lower) || nonblank(&upper))).then_some(
            Node::EvalBar {
                body,
                lower,
                upper,
                double,
            },
        );
    }
    if matches!(header, Header::Root) {
        if root_syntax != RootSyntax::General {
            return None;
        }
        let [label] = labels else { return None };
        let (key, value) = label.split_once('=')?;
        if key.trim() != "index" {
            return None;
        }
        let body = expression(
            first,
            depth,
            slash_scripts,
            root_syntax,
            eval_syntax,
            binom_syntax,
            cancel_syntax,
        )?;
        let index = expression(
            value,
            depth,
            slash_scripts,
            root_syntax,
            eval_syntax,
            binom_syntax,
            cancel_syntax,
        )?;
        return (nonblank(&body) && nonblank(&index)).then_some(Node::Radical(body, index));
    }
    let mut above = None;
    let mut below = None;
    for label in labels {
        let (key, value) = label.split_once('=')?;
        let slot = match key.trim() {
            "above" if above.is_none() => &mut above,
            "below" if below.is_none() => &mut below,
            _ => return None,
        };
        *slot = Some(expression(
            value,
            depth,
            slash_scripts,
            root_syntax,
            eval_syntax,
            binom_syntax,
            cancel_syntax,
        )?);
    }
    let has_above = above.is_some();
    let has_below = below.is_some();
    let above = above.unwrap_or_default();
    let below = below.unwrap_or_default();
    match header {
        Header::Arrow => Some(Node::Arrow(Arrow {
            kind: match first.trim() {
                "->" => ArrowKind::Right,
                "<-" => ArrowKind::Left,
                "<->" => ArrowKind::Both,
                "<=>" => ArrowKind::Equilibrium,
                "rev<=>" => ArrowKind::ReverseEquilibrium,
                "=>" => ArrowKind::DoubleRight,
                "<=" => ArrowKind::DoubleLeft,
                "<==>" => ArrowKind::DoubleBoth,
                "|->" => ArrowKind::Mapsto,
                "hook->" => ArrowKind::HookRight,
                "<-hook" => ArrowKind::HookLeft,
                "==" => ArrowKind::LongEqual,
                _ => return None,
            },
            above,
            below,
        })),
        Header::Box(style) if labels.is_empty() => {
            let body = expression(
                first,
                depth,
                slash_scripts,
                root_syntax,
                eval_syntax,
                binom_syntax,
                cancel_syntax,
            )?;
            nonblank(&body).then_some(Node::Boxed { body, style })
        }
        Header::Stack if nonblank(&above) || nonblank(&below) => {
            let base = expression(
                first,
                depth,
                slash_scripts,
                root_syntax,
                eval_syntax,
                binom_syntax,
                cancel_syntax,
            )?;
            nonblank(&base).then_some(Node::Stack { base, above, below })
        }
        Header::Brace(true) if !has_below && (!has_above || nonblank(&above)) => {
            let body = expression(
                first,
                depth,
                slash_scripts,
                root_syntax,
                eval_syntax,
                binom_syntax,
                cancel_syntax,
            )?;
            nonblank(&body).then_some(Node::HorizontalBrace {
                over: true,
                body,
                label: above,
            })
        }
        Header::Brace(false) if !has_above && (!has_below || nonblank(&below)) => {
            let body = expression(
                first,
                depth,
                slash_scripts,
                root_syntax,
                eval_syntax,
                binom_syntax,
                cancel_syntax,
            )?;
            nonblank(&body).then_some(Node::HorizontalBrace {
                over: false,
                body,
                label: below,
            })
        }
        Header::Cancel(style) if labels.is_empty() => {
            let body = expression(
                first,
                depth,
                slash_scripts,
                root_syntax,
                eval_syntax,
                binom_syntax,
                cancel_syntax,
            )?;
            nonblank(&body).then_some(Node::Cancel { body, style })
        }
        Header::Prescript if nonblank(&above) || nonblank(&below) => {
            let base = expression(
                first,
                depth,
                slash_scripts,
                root_syntax,
                eval_syntax,
                binom_syntax,
                cancel_syntax,
            )?;
            nonblank(&base).then_some(Node::Prescript { base, above, below })
        }
        _ => None,
    }
}

fn nonblank(nodes: &[Node]) -> bool {
    nodes
        .iter()
        .any(|n| !matches!(n, Node::Char(c) if c.is_whitespace()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::{normalize_for_layout, parse, parse_with_syntax};

    #[test]
    fn arrows_decode_kinds_and_optional_labels() {
        for (src, kind) in [
            ("->", ArrowKind::Right),
            ("<-", ArrowKind::Left),
            ("<->", ArrowKind::Both),
            ("<=>", ArrowKind::Equilibrium),
            ("rev<=>", ArrowKind::ReverseEquilibrium),
            ("=>", ArrowKind::DoubleRight),
            ("<=", ArrowKind::DoubleLeft),
            ("<==>", ArrowKind::DoubleBoth),
            ("|->", ArrowKind::Mapsto),
            ("hook->", ArrowKind::HookRight),
            ("<-hook", ArrowKind::HookLeft),
            ("==", ArrowKind::LongEqual),
        ] {
            for (labels, above, below) in [
                ("", "", ""),
                (" ; above=Δ", "Δ", ""),
                (" ; below=H₂O", "", "H₂O"),
                (
                    r#" ; below="⟧;\""; above="(a)/(b); heat""#,
                    "(a)/(b); heat",
                    "⟧;\"",
                ),
            ] {
                assert_eq!(
                    parse(&format!("⟦ arrow: {src}{labels} ⟧")),
                    [Node::Arrow(Arrow {
                        kind,
                        above: parse(above),
                        below: parse(below),
                    })]
                );
            }
        }
    }

    #[test]
    fn nested_boxes_and_stacks_accept_quoted_or_bare_children() {
        let body = "⟦ arrow: -> ; above=\"a;b\" ⟧";
        for (head, style) in [
            ("box", BoxStyle::Solid),
            ("box[solid]", BoxStyle::Solid),
            ("box[dashed]", BoxStyle::Dashed),
            ("box[double]", BoxStyle::Double),
        ] {
            for field in [body.to_owned(), serde_json::to_string(body).unwrap()] {
                assert_eq!(
                    parse(&format!("⟦ {head}: {field} ⟧")),
                    [Node::Boxed {
                        body: parse(body),
                        style
                    }]
                );
            }
        }
        for (fields, above, below) in [
            ("above=x", "x", ""),
            ("below=y", "", "y"),
            ("below=y; above=x", "x", "y"),
        ] {
            assert_eq!(
                parse(&format!("⟦ stack: {body}; {fields} ⟧")),
                [Node::Stack {
                    base: parse(body),
                    above: parse(above),
                    below: parse(below)
                }]
            );
        }
    }

    #[test]
    fn malformed_structures_are_entirely_literal() {
        for source in [
            "⟦ arrow: --> ; above=½ ⟧",
            "⟦ arrow: -> ; above=½ ; above=x ⟧",
            "⟦ arrow: -> ; other=x² ⟧",
            "⟦ arrow: -> ; above=\"½ ⟧",
            r#"⟦ stack: A ; below="b" junk ⟧"#,
            "⟦ stack: ; below=½ ⟧",
            r#"⟦ stack: A ; below="" ⟧"#,
            "⟦ stack: A ⟧",
            "⟦ box: ⟧",
            "⟦ box[dotted]: x² ⟧",
            r#"⟦ box: " " ⟧"#,
            "⟦ cancel: ⟧",
            r#"⟦ cancel: " " ⟧"#,
            "⟦ cancel[horizontal]: x ⟧",
            "⟦ cancel: x ; above=y ⟧",
        ] {
            assert_eq!(
                parse(source),
                source.chars().map(Node::Char).collect::<Vec<_>>(),
                "{source}"
            );
        }
    }

    #[test]
    fn cancel_variants_decode_nested_and_quoted_children_and_respect_legacy() {
        for (head, style) in [
            ("cancel", CancelStyle::Slash),
            ("cancel[back]", CancelStyle::Backslash),
            ("cancel[cross]", CancelStyle::Cross),
        ] {
            assert_eq!(
                parse(&format!("⟦ {head}: (x-1) ⟧")),
                [Node::Cancel {
                    body: parse("(x-1)"),
                    style,
                }]
            );
            let nested = "⟦ cancel[back]: Na⁺ ⟧";
            assert_eq!(
                parse(&format!("⟦ {head}: {nested} ⟧")),
                [Node::Cancel {
                    body: parse(nested),
                    style,
                }]
            );
            assert_eq!(
                parse(&format!(r#"⟦ {head}: "a;b" ⟧"#)),
                [Node::Cancel {
                    body: parse("a;b"),
                    style,
                }]
            );
        }
        for legacy_src in ["⟦ cancel: x ⟧", "⟦ cancel[back]: x ⟧"] {
            assert_eq!(
                parse_with_syntax(
                    legacy_src,
                    SlashScripts::Symmetric,
                    RootSyntax::General,
                    EvalSyntax::General,
                    BinomSyntax::General,
                    CancelSyntax::Legacy,
                ),
                legacy_src.chars().map(Node::Char).collect::<Vec<_>>(),
                "{legacy_src}"
            );
        }
        let unclosed_legacy = parse_with_syntax(
            "⟦ cancel: x/y",
            SlashScripts::Symmetric,
            RootSyntax::General,
            EvalSyntax::General,
            BinomSyntax::General,
            CancelSyntax::Legacy,
        );
        assert!(unclosed_legacy.iter().any(|n| matches!(n, Node::Char('⟦'))));
        assert!(
            unclosed_legacy
                .iter()
                .any(|n| matches!(n, Node::Fraction(..)))
        );
        assert!(
            !unclosed_legacy
                .iter()
                .any(|n| matches!(n, Node::Cancel { .. }))
        );
    }

    #[test]
    fn structured_labels_keep_their_spacing() {
        for block in [
            "⟦ arrow: -> ; above=hot water ⟧",
            "⟦ box: hello world ⟧",
            "⟦ stack: a b ; below=\"not hot\" ⟧",
            "⟦ cancel: a b ⟧",
            "⟦ cancel[back]: a b ⟧",
            "⟦ cancel[cross]: a b ⟧",
        ] {
            assert_eq!(
                normalize_for_layout(&format!("a b {block} c d"), true, false),
                format!("a  b {block} c  d")
            );
        }
        assert_eq!(
            crate::text::normalize_for_layout_with_syntax(
                "a b ⟦ cancel: c d ⟧ e f",
                true,
                false,
                CancelSyntax::Legacy,
            ),
            "a  b ⟦ cancel:  c  d ⟧ e  f"
        );
        assert_eq!(
            crate::text::normalize_for_layout_with_syntax(
                "a b ⟦ cancel: c d",
                true,
                false,
                CancelSyntax::Legacy,
            ),
            "a  b ⟦ cancel:  c  d"
        );
    }

    #[test]
    fn nested_images_get_the_original_payload_back() {
        let data = "data:image/png;base64,QQ==";
        let nodes = parse(&format!(
            "⟦ box: ⟦ stack: x ; above=⟦ arrow: -> ; below=![i]({data}) ⟧ ⟧ ⟧"
        ));
        let [Node::Boxed { body, .. }] = nodes.as_slice() else {
            panic!("{nodes:?}")
        };
        let [Node::Stack { above, .. }] = body.as_slice() else {
            panic!()
        };
        let [Node::Arrow(arrow)] = above.as_slice() else {
            panic!()
        };
        assert!(matches!(arrow.below.as_slice(), [Node::Image {data: src, ..}] if src == data));
    }

    #[test]
    fn prescript_supports_nuclear_scripts_and_rejects_malformed() {
        assert_eq!(
            parse("⟦ prescript: U ; above=235 ; below=92 ⟧"),
            [Node::Prescript {
                base: parse("U"),
                above: parse("235"),
                below: parse("92"),
            }]
        );
        assert_eq!(
            parse("⟦ prescript: C ; above=14 ⟧"),
            [Node::Prescript {
                base: parse("C"),
                above: parse("14"),
                below: vec![],
            }]
        );
        for bad in [
            "⟦ prescript: U ⟧",
            "⟦ prescript: ; above=14 ⟧",
            r#"⟦ prescript: U ; above="" ⟧"#,
        ] {
            assert_eq!(
                parse(bad),
                bad.chars().map(Node::Char).collect::<Vec<_>>(),
                "{bad}"
            );
        }
    }

    #[test]
    fn binomial_protocol_parses_pairs_and_rejects_legacy_or_malformed() {
        assert_eq!(
            parse("⟦ binom: n ; k ⟧"),
            [Node::Binomial(parse("n"), parse("k"))]
        );
        assert_eq!(
            parse("⟦ binom: N-M ; n-k ⟧"),
            [Node::Binomial(parse("N-M"), parse("n-k"))]
        );
        assert_eq!(
            parse("⟦ binom: ⟦ binom: n ; r ⟧ ; k ⟧"),
            [Node::Binomial(
                vec![Node::Binomial(parse("n"), parse("r"))],
                parse("k"),
            )]
        );
        assert_eq!(
            parse("⟦ binom: a=1 ; b=2 ⟧"),
            [Node::Binomial(parse("a=1"), parse("b=2"))]
        );
        for invalid in [
            "⟦ binom: n ⟧",
            "⟦ binom: n ; k ; m ⟧",
            "⟦ binom: ; k ⟧",
            "⟦ binom: n ; \"\" ⟧",
            "⟦ binom: \" \" ; k ⟧",
        ] {
            assert_eq!(
                parse(invalid),
                invalid.chars().map(Node::Char).collect::<Vec<_>>(),
                "{invalid}"
            );
        }
        let legacy_src = "⟦ binom: n ; k ⟧";
        assert_eq!(
            crate::text::parse_with_syntax(
                legacy_src,
                SlashScripts::Symmetric,
                RootSyntax::General,
                EvalSyntax::General,
                BinomSyntax::Legacy,
                CancelSyntax::General,
            ),
            legacy_src.chars().map(Node::Char).collect::<Vec<_>>()
        );
    }

    #[test]
    fn eval_bar_protocol_parses_single_double_and_rejects_legacy_or_malformed() {
        assert_eq!(
            parse("⟦ eval: (x³)/(3) ; lower=0 ; upper=1 ⟧"),
            [Node::EvalBar {
                body: parse("(x³)/(3)"),
                lower: parse("0"),
                upper: parse("1"),
                double: false,
            }]
        );
        assert_eq!(
            parse("⟦ eval[double]: (u²+1)/(u) ; lower=1 ; upper=e ⟧"),
            [Node::EvalBar {
                body: parse("(u²+1)/(u)"),
                lower: parse("1"),
                upper: parse("e"),
                double: true,
            }]
        );
        assert_eq!(
            parse("⟦ eval: (df)/(dx) ; lower=x=0 ⟧"),
            [Node::EvalBar {
                body: parse("(df)/(dx)"),
                lower: parse("x=0"),
                upper: vec![],
                double: false,
            }]
        );
        assert_eq!(
            parse("⟦ eval: F(x) ; upper=b ⟧"),
            [Node::EvalBar {
                body: parse("F(x)"),
                lower: vec![],
                upper: parse("b"),
                double: false,
            }]
        );
        for invalid in [
            "⟦ eval: F(x) ⟧",
            "⟦ eval: ; lower=0 ; upper=1 ⟧",
            "⟦ eval: F(x) ; lower=0 ; lower=1 ⟧",
            "⟦ eval: F(x) ; above=1 ⟧",
            "⟦ eval: F(x) ; lower=\"\" ⟧",
            "⟦ eval[triple]: F(x) ; lower=0 ⟧",
        ] {
            assert_eq!(
                parse(invalid),
                invalid.chars().map(Node::Char).collect::<Vec<_>>(),
                "{invalid}"
            );
        }
        let legacy_src = "⟦ eval: F(x) ; lower=a ; upper=b ⟧";
        assert_eq!(
            crate::text::parse_with_syntax(
                legacy_src,
                SlashScripts::Symmetric,
                RootSyntax::General,
                EvalSyntax::Legacy,
                BinomSyntax::General,
                CancelSyntax::General,
            ),
            legacy_src.chars().map(Node::Char).collect::<Vec<_>>()
        );
    }

    #[test]
    fn horizontal_braces_parse_optional_labels_and_reject_mismatched_sides() {
        assert_eq!(
            parse("⟦ brace[over]: x+y ; above=2 ⟧"),
            [Node::HorizontalBrace {
                over: true,
                body: parse("x+y"),
                label: parse("2"),
            }]
        );
        assert_eq!(
            parse("⟦ brace[under]: a+a+···+a ; below=\"n 个\" ⟧"),
            [Node::HorizontalBrace {
                over: false,
                body: parse("a+a+···+a"),
                label: parse("n 个"),
            }]
        );
        assert_eq!(
            parse("⟦ brace[over]: x+y ⟧"),
            [Node::HorizontalBrace {
                over: true,
                body: parse("x+y"),
                label: vec![],
            }]
        );
        for invalid in [
            "⟦ brace[over]: x+y ; below=2 ⟧",
            "⟦ brace[under]: x+y ; above=2 ⟧",
            "⟦ brace[over]: ; above=2 ⟧",
            "⟦ brace[over]: x+y ; above=\"\" ⟧",
            "⟦ brace[mid]: x+y ⟧",
        ] {
            assert_eq!(
                parse(invalid),
                invalid.chars().map(Node::Char).collect::<Vec<_>>(),
                "{invalid}"
            );
        }
    }

    #[test]
    fn root_protocol_parses_general_indices_and_preserves_preceding_powers() {
        assert_eq!(
            parse("⟦ root: |aₖ| ; index=k ⟧"),
            [Node::Radical(parse("|aₖ|"), parse("k"))]
        );
        assert_eq!(
            parse("⟦ root: xₙ ; index=n+1 ⟧"),
            [Node::Radical(parse("xₙ"), parse("n+1"))]
        );
        for invalid in [
            "⟦ root: x ⟧",
            "⟦ root: ; index=k ⟧",
            "⟦ root: x ; index=\"\" ⟧",
            "⟦ root: x ; above=k ⟧",
        ] {
            assert_eq!(
                parse(invalid),
                invalid.chars().map(Node::Char).collect::<Vec<_>>(),
                "{invalid}"
            );
        }
        assert_eq!(
            parse("x³√(x)"),
            [
                Node::Char('x'),
                Node::Scripts {
                    upper: vec![Node::Char('3')],
                    lower: vec![],
                },
                Node::Radical(vec![Node::Char('x')], vec![]),
            ]
        );
        assert_eq!(
            parse("x ³√(x)"),
            [
                Node::Char('x'),
                Node::Char(' '),
                Node::Radical(vec![Node::Char('x')], vec![Node::Char('3')]),
            ]
        );
        assert_eq!(
            parse("a² ³√(b)"),
            [
                Node::Char('a'),
                Node::Scripts {
                    upper: vec![Node::Char('2')],
                    lower: vec![],
                },
                Node::Char(' '),
                Node::Radical(vec![Node::Char('b')], vec![Node::Char('3')]),
            ]
        );
        assert_eq!(
            parse("ᵏ√(x)"),
            [Node::Radical(vec![Node::Char('x')], vec![Node::Char('k')])]
        );
        let legacy = |s| {
            crate::text::parse_with_syntax(
                s,
                SlashScripts::Symmetric,
                RootSyntax::Legacy,
                EvalSyntax::Legacy,
                BinomSyntax::Legacy,
                CancelSyntax::Legacy,
            )
        };
        let legacy_root = "⟦ root: |aₖ| ; index=k ⟧";
        assert_eq!(
            legacy(legacy_root),
            legacy_root.chars().map(Node::Char).collect::<Vec<_>>()
        );
        assert_eq!(
            legacy("x³√(x)"),
            [
                Node::Char('x'),
                Node::Radical(vec![Node::Char('x')], vec![Node::Char('3')]),
            ]
        );
        assert_eq!(
            legacy("ᵏ√(x)"),
            [
                Node::Scripts {
                    upper: vec![Node::Char('k')],
                    lower: vec![],
                },
                Node::Radical(vec![Node::Char('x')], vec![]),
            ]
        );
    }

    #[test]
    fn parses_inference_rules_vertical_arrows_and_styled_binomials() {
        let single = parse("⟦ infer: Q ; p=P ; p=P → Q ; left=MP ; right=1 ⟧");
        match &single[0] {
            Node::InferenceRule(rule) => {
                assert_eq!(rule.bar, InferBarStyle::Single);
                assert_eq!(rule.premises.len(), 2);
                assert!(!rule.conclusion.is_empty());
                assert!(!rule.left.is_empty());
                assert!(!rule.right.is_empty());
            }
            other => panic!("expected InferenceRule, got {other:?}"),
        }

        let double = parse("⟦ infer[double]: B ; p=A ⟧");
        assert!(matches!(
            &double[0],
            Node::InferenceRule(r) if r.bar == InferBarStyle::Double && r.premises.len() == 1
        ));

        let none = parse("⟦ infer[none]: B ; p=⟦ infer: A ; p=P ⟧ ⟧");
        match &none[0] {
            Node::InferenceRule(r) => {
                assert_eq!(r.bar, InferBarStyle::None);
                assert!(matches!(r.premises[0][0], Node::InferenceRule(_)));
            }
            other => panic!("expected nested InferenceRule, got {other:?}"),
        }

        let varrow = parse("⟦ varrow: ddown ; left=f ; right=g ⟧");
        assert!(matches!(
            &varrow[0],
            Node::VerticalArrow(v)
                if v.kind == VerticalArrowKind::DoubleDown
                    && !v.left.is_empty()
                    && !v.right.is_empty()
        ));

        for (spec, left, right) in [
            ("brace", BinomDelimiter::Brace, BinomDelimiter::Brace),
            ("bracket", BinomDelimiter::Bracket, BinomDelimiter::Bracket),
            ("bar", BinomDelimiter::Bar, BinomDelimiter::Bar),
            ("dbar", BinomDelimiter::DoubleBar, BinomDelimiter::DoubleBar),
            ("angle", BinomDelimiter::Angle, BinomDelimiter::Angle),
            ("floor", BinomDelimiter::Floor, BinomDelimiter::Floor),
            ("ceil", BinomDelimiter::Ceiling, BinomDelimiter::Ceiling),
            ("none", BinomDelimiter::None, BinomDelimiter::None),
            ("floor,ceil", BinomDelimiter::Floor, BinomDelimiter::Ceiling),
        ] {
            let parsed = parse(&format!("⟦ binom[{spec}]: n ; k ⟧"));
            assert!(
                matches!(
                    &parsed[0],
                    Node::StyledBinomial { left: l, right: r, .. } if *l == left && *r == right
                ),
                "spec={spec}: {parsed:?}"
            );
        }

        let legacy = |s| {
            crate::text::parse_with_syntax(
                s,
                SlashScripts::Symmetric,
                RootSyntax::General,
                EvalSyntax::General,
                BinomSyntax::Legacy,
                CancelSyntax::Legacy,
            )
        };
        for raw in [
            "⟦ infer: Q ; p=P ⟧",
            "⟦ varrow: down ; right=f ⟧",
            "⟦ binom[brace]: n ; k ⟧",
        ] {
            assert_eq!(
                legacy(raw),
                raw.chars().map(Node::Char).collect::<Vec<_>>(),
                "{raw}"
            );
        }
    }
}
