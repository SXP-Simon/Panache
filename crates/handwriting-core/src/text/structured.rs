use super::{BinomSyntax, Node, SlashScripts, parse_inline, table::split_top};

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
    DoubleRight,
    DoubleLeft,
    DoubleBoth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoxStyle {
    Solid,
    Dashed,
    Double,
}

pub(super) enum Header {
    Arrow,
    Box(BoxStyle),
    Stack,
    Binom,
}

pub(super) fn header(source: &[char]) -> Option<(Header, &[char])> {
    let source = &source[source.iter().position(|c| !c.is_ascii_whitespace())?..];
    for (name, header) in [
        ("arrow:", Header::Arrow),
        ("box:", Header::Box(BoxStyle::Solid)),
        ("box[solid]:", Header::Box(BoxStyle::Solid)),
        ("box[dashed]:", Header::Box(BoxStyle::Dashed)),
        ("box[double]:", Header::Box(BoxStyle::Double)),
        ("stack:", Header::Stack),
        ("binom:", Header::Binom),
    ] {
        if source
            .get(..name.len())
            .is_some_and(|s| s.iter().copied().eq(name.chars()))
        {
            return Some((header, &source[name.len()..]));
        }
    }
    None
}

fn expression(
    value: &str,
    depth: usize,
    slash_scripts: SlashScripts,
    binom_syntax: BinomSyntax,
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
    Some(parse_inline(value, depth + 1, slash_scripts, binom_syntax))
}

pub(super) fn parse(
    header: Header,
    fields: &[char],
    depth: usize,
    slash_scripts: SlashScripts,
    binom_syntax: BinomSyntax,
) -> Option<Node> {
    if fields.len() > 16_000 || depth >= 24 || fields.iter().any(|c| c.is_control()) {
        return None;
    }
    let parts = split_top(fields, ';')?;
    let (first, labels) = parts.split_first()?;
    if matches!(header, Header::Binom) {
        if binom_syntax != BinomSyntax::General {
            return None;
        }
        let [second] = labels else { return None };
        let upper = expression(first, depth, slash_scripts, binom_syntax)?;
        let lower = expression(second, depth, slash_scripts, binom_syntax)?;
        return (nonblank(&upper) && nonblank(&lower)).then_some(Node::Binomial(upper, lower));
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
        *slot = Some(expression(value, depth, slash_scripts, binom_syntax)?);
    }
    let above = above.unwrap_or_default();
    let below = below.unwrap_or_default();
    match header {
        Header::Arrow => Some(Node::Arrow(Arrow {
            kind: match first.trim() {
                "->" => ArrowKind::Right,
                "<-" => ArrowKind::Left,
                "<->" => ArrowKind::Both,
                "<=>" => ArrowKind::Equilibrium,
                "=>" => ArrowKind::DoubleRight,
                "<=" => ArrowKind::DoubleLeft,
                "<==>" => ArrowKind::DoubleBoth,
                _ => return None,
            },
            above,
            below,
        })),
        Header::Box(style) if labels.is_empty() => {
            let body = expression(first, depth, slash_scripts, binom_syntax)?;
            nonblank(&body).then_some(Node::Boxed { body, style })
        }
        Header::Stack if nonblank(&above) || nonblank(&below) => {
            let base = expression(first, depth, slash_scripts, binom_syntax)?;
            nonblank(&base).then_some(Node::Stack { base, above, below })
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
    use crate::text::{normalize_for_layout, parse};

    #[test]
    fn arrows_decode_kinds_and_optional_labels() {
        for (src, kind) in [
            ("->", ArrowKind::Right),
            ("<-", ArrowKind::Left),
            ("<->", ArrowKind::Both),
            ("<=>", ArrowKind::Equilibrium),
            ("=>", ArrowKind::DoubleRight),
            ("<=", ArrowKind::DoubleLeft),
            ("<==>", ArrowKind::DoubleBoth),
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
        ] {
            assert_eq!(
                parse(source),
                source.chars().map(Node::Char).collect::<Vec<_>>(),
                "{source}"
            );
        }
    }

    #[test]
    fn structured_labels_keep_their_spacing() {
        for block in [
            "⟦ arrow: -> ; above=hot water ⟧",
            "⟦ box: hello world ⟧",
            "⟦ stack: a b ; below=\"not hot\" ⟧",
        ] {
            assert_eq!(
                normalize_for_layout(&format!("a b {block} c d"), true, false),
                format!("a  b {block} c  d")
            );
        }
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
                SlashScripts::Denominator,
                BinomSyntax::Legacy
            ),
            legacy_src.chars().map(Node::Char).collect::<Vec<_>>()
        );
    }
}
