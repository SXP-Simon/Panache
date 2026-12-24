//! Literal Markdown frames used by the Dart text preparer. Keep the two delimiters in sync.
use super::Node;
use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
    ops::Range,
};

const SEPARATOR: &str = "\u{2063}";
const OPEN: &str = "\u{2063}\u{2060}";
const CLOSE: &str = "\u{2063}\u{2064}";
const ESCAPE: &str = "\u{2063}\u{2063}";

pub(super) fn spans(text: &str) -> impl Iterator<Item = Range<usize>> + '_ {
    let mut offset = 0;
    std::iter::from_fn(move || {
        loop {
            let start = offset + text[offset..].find(OPEN)?;
            offset = start + OPEN.len();
            while let Some(found) = text[offset..].find(SEPARATOR) {
                offset += found;
                let rest = &text[offset..];
                if rest.starts_with(CLOSE) {
                    offset += CLOSE.len();
                    return Some(start..offset);
                }
                if rest.starts_with(ESCAPE) {
                    offset += ESCAPE.len();
                } else {
                    // A malformed frame does not hide the following text.
                    break;
                }
            }
        }
    })
}

/// Project the stored source onto visible text with its UTF-16 source ranges.
pub(crate) fn source_characters(text: &str) -> Option<Vec<(char, [u32; 2])>> {
    let mut frames = spans(text).peekable();
    frames.peek()?;
    let mut characters = Vec::new();
    let mut offset = 0;
    let mut previous = 0;
    let mut append = |chunk: &str, offset: &mut u32, escaped: bool| {
        let mut chars = chunk.chars();
        while let Some(ch) = chars.next() {
            let start = *offset;
            *offset += ch.len_utf16() as u32;
            if escaped && SEPARATOR.starts_with(ch) {
                // A validated frame can only contain doubled separators.
                chars.next();
                *offset += 1;
            }
            characters.push((ch, [start, *offset]));
        }
    };
    for span in frames {
        append(&text[previous..span.start], &mut offset, false);
        offset += OPEN.encode_utf16().count() as u32;
        append(
            &text[span.start + OPEN.len()..span.end - CLOSE.len()],
            &mut offset,
            true,
        );
        offset += CLOSE.encode_utf16().count() as u32;
        previous = span.end;
    }
    append(&text[previous..], &mut offset, false);
    Some(characters)
}

/// Keep the byte positions of real image payloads without scanning any literal code.
pub(crate) fn mask_for_image_scan(text: &str) -> Cow<'_, str> {
    let mut ranges = spans(text).peekable();
    if ranges.peek().is_none() {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut previous = 0;
    for span in ranges {
        out.push_str(&text[previous..span.start]);
        out.extend(
            text[span.clone()]
                .bytes()
                .map(|b| if b == b'\n' { '\n' } else { 'x' }),
        );
        previous = span.end;
    }
    out.push_str(&text[previous..]);
    Cow::Owned(out)
}

fn mask_frames(text: &str) -> Option<(String, HashMap<char, &str>)> {
    let mut ranges = spans(text).peekable();
    ranges.peek()?;
    // A distinct non-syntax character protects the entire literal from the circuit,
    // page-break and formula passes, including inside parsed table cells.
    let used: HashSet<_> = text.chars().filter(|&c| c as u32 >= 0xf0000).collect();
    let mut markers = (0xf0000..=0xffffd)
        .chain(0x100000..=0x10fffd)
        .filter_map(char::from_u32)
        .filter(|c| !used.contains(c));
    let mut chunks = HashMap::new();
    let mut masked = String::with_capacity(text.len());
    let mut previous = 0;
    for span in ranges {
        let marker = markers.next()?;
        masked.push_str(&text[previous..span.start]);
        masked.push(marker);
        chunks.insert(marker, &text[span.clone()]);
        previous = span.end;
    }
    masked.push_str(&text[previous..]);
    Some((masked, chunks))
}

pub(super) fn normalize(text: &str, normalize: impl FnOnce(&str) -> String) -> String {
    let Some((masked, frames)) = mask_frames(text) else {
        return normalize(text);
    };
    let mut out = String::with_capacity(text.len());
    for ch in normalize(&masked).chars() {
        if let Some(frame) = frames.get(&ch) {
            out.push_str(frame);
        } else {
            out.push(ch);
        }
    }
    out
}

pub(super) fn parse(text: &str, parse_document: impl FnOnce(&str) -> Vec<Node>) -> Vec<Node> {
    match mask_frames(text) {
        Some((masked, frames)) => restore(parse_document(&masked), &frames),
        None => parse_document(text),
    }
}

fn restore(nodes: Vec<Node>, chunks: &HashMap<char, &str>) -> Vec<Node> {
    let mut out = Vec::with_capacity(nodes.len());
    let children = |nodes: &mut Vec<Node>| *nodes = restore(std::mem::take(nodes), chunks);
    for mut node in nodes {
        match &mut node {
            Node::Char(c) => {
                if let Some(frame) = chunks.get(c) {
                    let code = &frame[OPEN.len()..frame.len() - CLOSE.len()];
                    out.extend(code.replace(ESCAPE, SEPARATOR).chars().map(|c| {
                        if c == '\n' {
                            Node::Newline
                        } else {
                            Node::Char(c)
                        }
                    }));
                    continue;
                }
            }
            Node::Fraction(a, b)
            | Node::Radical(a, b)
            | Node::Binomial(a, b)
            | Node::StyledBinomial {
                upper: a, lower: b, ..
            } => {
                children(a);
                children(b);
            }
            Node::InferenceRule(rule) => {
                for p in &mut rule.premises {
                    children(p);
                }
                children(&mut rule.conclusion);
                children(&mut rule.left);
                children(&mut rule.right);
            }
            Node::VerticalArrow(va) => {
                children(&mut va.left);
                children(&mut va.right);
            }
            Node::Scripts { upper, lower } => {
                children(upper);
                children(lower);
            }
            Node::Accent(body, _) | Node::Boxed { body, .. } | Node::Cancel { body, .. } => {
                children(body)
            }
            Node::Arrow(arrow) => {
                children(&mut arrow.above);
                children(&mut arrow.below);
            }
            Node::Stack { base, above, below } | Node::Prescript { base, above, below } => {
                children(base);
                children(above);
                children(below);
            }
            Node::EvalBar {
                body, lower, upper, ..
            } => {
                children(body);
                children(lower);
                children(upper);
            }
            Node::HorizontalBrace { body, label, .. } => {
                children(body);
                children(label);
            }
            Node::Table(table) => {
                for row in &mut table.rows {
                    for cell in row {
                        children(cell);
                    }
                }
            }
            Node::Diagram(diagram) => diagram.formulas_mut().for_each(children),
            _ => {}
        }
        out.push(node);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::{
        BinomSyntax, CancelSyntax, EvalSyntax, RootSyntax, SlashScripts, circuit,
        normalize_prepared, parse, parse_with_circuit_labels,
    };

    fn frame(body: &str) -> String {
        format!("{OPEN}{}{CLOSE}", body.replace(SEPARATOR, ESCAPE))
    }

    #[test]
    fn english_spacing_preserves_columns_next_to_literal_cells() {
        let source = format!("A B\n⟦ matrix: New York  {} ; a  b ⟧", frame("x  y"));
        let normalized = normalize_prepared(&source, true, false);
        assert_eq!(normalized, source.replacen("A B", "A  B", 1));
        assert!(parse(&normalized).iter().any(|n| matches!(n, Node::Table(t)
            if t.rows.len() == 2 && t.rows.iter().all(|row| row.len() == 2))));
    }

    #[test]
    fn literal_frames_keep_formula_images_and_line_markers_as_characters() {
        let code = r"\frac{\sqrt{5}+1}{2} `literal` ![example](data:image/png;base64,AAAA)";
        let source = frame(code);
        assert_eq!(
            parse(&frame(&format!("{code}\n---\n>>> tail"))),
            format!("{code}\n---\n>>> tail")
                .chars()
                .map(|c| if c == '\n' {
                    Node::Newline
                } else {
                    Node::Char(c)
                })
                .collect::<Vec<_>>()
        );
        assert!(crate::inline_document::image_payloads(&source).is_empty());
        let mixed = format!("(√(5)+1)/(2){} (1)/(2)", frame(r"\frac{\sqrt{5}+1}{2}"));
        assert_eq!(
            parse(&mixed)
                .iter()
                .filter(|n| matches!(n, Node::Fraction(..)))
                .count(),
            2
        );
    }

    #[test]
    fn literal_circuits_stay_code_in_either_order_alongside_real_circuits() {
        let circuit = format!(
            r"{}\draw (0,0) to[C,l=$\qty{{100}}{{\micro\farad}}$] (4,0);{}",
            circuit::BEGIN,
            circuit::END,
        );
        let literal = frame(&circuit);
        for source in [
            format!("{circuit}\n{literal}"),
            format!("{literal}\n{circuit}"),
        ] {
            let nodes = parse(&source);
            assert_eq!(
                nodes
                    .iter()
                    .filter(|n| matches!(n, Node::Circuit(_)))
                    .count(),
                1
            );
            assert_eq!(
                nodes
                    .iter()
                    .filter_map(|n| if let Node::Char(c) = n { Some(c) } else { None })
                    .collect::<String>(),
                circuit
            );
            // Old layout modes must retain the original circuit grammar even in fragments
            // visited by circuit::document, where the old recursive pass enabled modern units.
            assert!(
                parse_with_circuit_labels(
                    &source,
                    circuit::LabelSyntax::Legacy,
                    SlashScripts::Legacy,
                    RootSyntax::Legacy,
                    EvalSyntax::Legacy,
                    BinomSyntax::Legacy,
                    CancelSyntax::Legacy,
                ) != nodes
            );
        }
        let old = format!("{circuit}\n```tex\n{circuit}\n```\n{circuit}");
        let legacy = parse_with_circuit_labels(
            &old,
            circuit::LabelSyntax::Legacy,
            SlashScripts::Legacy,
            RootSyntax::Legacy,
            EvalSyntax::Legacy,
            BinomSyntax::Legacy,
            CancelSyntax::Legacy,
        );
        assert!(!legacy.iter().any(|n| matches!(n, Node::Circuit(_))));
    }

    #[test]
    fn only_active_upright_units_change_with_fine11() {
        use crate::text::parse_with_literal_frames;
        let active =
            r"\begin{circuitikz}\draw (0,0) to[C,l={$100\,\mathrm{\mu F}$}] (4,0);\end{circuitikz}";
        let literal = frame(active);
        for source in [
            format!("{active}\n{literal}"),
            format!("{literal}\n{active}"),
        ] {
            let old = parse_with_literal_frames(
                &source,
                circuit::LabelSyntax::ExtendedUnits,
                SlashScripts::Legacy,
                RootSyntax::Legacy,
                EvalSyntax::Legacy,
                BinomSyntax::Legacy,
                CancelSyntax::Legacy,
            );
            let mut new = parse(&source);
            let mut diagrams = new.iter_mut().filter_map(|node| match node {
                Node::Circuit(diagram) => Some(diagram),
                _ => None,
            });
            let diagram = diagrams.next().unwrap();
            assert_eq!(diagram.segments[0].labels[0].text, "100 μF");
            diagram.segments[0].labels[0].text = "100 μ F".into();
            assert!(diagrams.next().is_none());
            assert_eq!(new, old);
        }
    }

    #[test]
    fn a_saved_layout_does_not_enable_literal_frames_when_reentering_the_parser() {
        let actual = format!(
            r"{}\draw (0,0) to[R,l=$R_1$] (4,0);{}",
            circuit::BEGIN,
            circuit::END,
        );
        let code = frame(r"\sqrt{5}");
        for source in [format!("{actual}\n{code}"), format!("{code}\n{actual}")] {
            let old = parse_with_circuit_labels(
                &source,
                circuit::LabelSyntax::Legacy,
                SlashScripts::Legacy,
                RootSyntax::Legacy,
                EvalSyntax::Legacy,
                BinomSyntax::Legacy,
                CancelSyntax::Legacy,
            );
            let new = parse(&source);
            assert!(old.iter().any(|node| matches!(node, Node::Radical(..))));
            assert!(!new.iter().any(|node| matches!(node, Node::Radical(..))));
            assert!(old.iter().any(|node| matches!(node, Node::Circuit(_))));
            assert!(new.iter().any(|node| matches!(node, Node::Circuit(_))));
        }
    }

    #[test]
    fn escapes_markers_and_keeps_normalization_outside_literal_frames() {
        let code = format!("x{OPEN}y{CLOSE}\u{2009}−");
        let framed = frame(&code);
        assert_eq!(
            normalize_prepared(&format!("a b {framed} c d"), true, false),
            format!("a  b {framed} c  d")
        );
        assert_eq!(
            parse(&framed),
            code.chars().map(Node::Char).collect::<Vec<_>>()
        );
        let nested = format!("{OPEN}unfinished {framed}");
        assert_eq!(spans(&nested).count(), 1);
        let original = '\u{f0000}';
        assert_eq!(
            parse(&format!("{original}{}", frame("a"))),
            vec![Node::Char(original), Node::Char('a')]
        );
    }

    #[test]
    fn literal_frames_inside_cancel_are_restored() {
        let code = r"\frac{a}{b}";
        let nodes = parse(&format!("⟦ cancel: {} ⟧", frame(code)));
        assert_eq!(
            nodes,
            vec![Node::Cancel {
                body: code.chars().map(Node::Char).collect(),
                style: crate::text::CancelStyle::Slash,
            }]
        );
    }

    #[test]
    fn literal_frames_inside_binomial_are_restored() {
        let source = format!("⟦ binom: {} ; {} ⟧", frame("N-M"), frame("n-k"));
        assert_eq!(
            parse(&source),
            vec![Node::Binomial(
                vec![Node::Char('N'), Node::Char('-'), Node::Char('M')],
                vec![Node::Char('n'), Node::Char('-'), Node::Char('k')],
            )]
        );
    }

    #[test]
    fn literal_frames_inside_eval_bar_are_restored() {
        let source = format!("⟦ eval: {} ; lower={} ; upper=b ⟧", frame("x²"), frame("0"));
        let nodes = parse(&source);
        assert_eq!(
            nodes,
            vec![Node::EvalBar {
                body: vec![Node::Char('x'), Node::Char('²')],
                lower: vec![Node::Char('0')],
                upper: vec![Node::Char('b')],
                double: false,
            }]
        );
    }
}
