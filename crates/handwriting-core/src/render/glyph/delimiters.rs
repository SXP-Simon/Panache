//! Cross-line handwritten enclosing delimiters for 2D mathematical expressions.
use crate::{
    Error, MathWritingStyle, Result,
    render::glyph::{Glyph, Glyphs},
    text::{Node, TableKind},
};

type WrittenPath = Vec<(f32, f32)>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::render) enum DelimSide {
    Paren,
    Bracket,
    Brace,
    Bar,
    DoubleBar,
    Floor,
    Ceiling,
    Angle,
    DoubleBracket,
    DoubleAngle,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::render) struct TallSpan {
    pub open_start: usize,
    pub open_len: usize,
    pub left: DelimSide,
    pub close_start: usize,
    pub close_len: usize,
    pub right: DelimSide,
    pub middle_bars: Vec<usize>,
}

const MAX_SPAN_NODES: usize = 48;

fn is_ws(node: &Node) -> bool {
    matches!(node, Node::Char(c) if c.is_whitespace())
}

fn is_cjk(c: char) -> bool {
    matches!(
        c as u32,
        0x3400..=0x4dbf | 0x4e00..=0x9fff | 0xf900..=0xfaff | 0x20000..=0x323af
    )
}

fn is_fullwidth_punct(c: char) -> bool {
    "，。；：！？、（）【】《》「」『』".contains(c)
}

fn is_math_operator_word(word: &str) -> bool {
    matches!(
        word,
        "sin"
            | "cos"
            | "tan"
            | "cot"
            | "sec"
            | "csc"
            | "arcsin"
            | "arccos"
            | "arctan"
            | "sinh"
            | "cosh"
            | "tanh"
            | "ln"
            | "log"
            | "lg"
            | "exp"
            | "lim"
            | "limsup"
            | "liminf"
            | "sup"
            | "inf"
            | "max"
            | "min"
            | "arg"
            | "det"
            | "dim"
            | "ker"
            | "im"
            | "deg"
            | "gcd"
            | "lcm"
            | "mod"
            | "sgn"
            | "tr"
            | "rk"
            | "rank"
            | "diag"
            | "Var"
            | "Cov"
            | "Pr"
            | "Re"
            | "Im"
            | "Hom"
            | "Ext"
            | "Tor"
            | "Aut"
            | "End"
            | "Gal"
            | "Spec"
            | "dom"
            | "epi"
            | "conv"
            | "prox"
    )
}

fn is_structural_boundary(node: &Node) -> bool {
    matches!(
        node,
        Node::Newline
            | Node::Break
            | Node::RightAlign
            | Node::Image { .. }
            | Node::Circuit(_)
            | Node::Diagram(_)
    ) || matches!(node, Node::Table(t) if t.kind == TableKind::Grid)
}

fn open_asymmetric(c: char) -> Option<DelimSide> {
    match c {
        '(' => Some(DelimSide::Paren),
        '[' => Some(DelimSide::Bracket),
        '{' => Some(DelimSide::Brace),
        '⌊' => Some(DelimSide::Floor),
        '⌈' => Some(DelimSide::Ceiling),
        '⟨' => Some(DelimSide::Angle),
        '〚' => Some(DelimSide::DoubleBracket),
        '⟪' => Some(DelimSide::DoubleAngle),
        _ => None,
    }
}

fn close_asymmetric(c: char) -> Option<DelimSide> {
    match c {
        ')' => Some(DelimSide::Paren),
        ']' => Some(DelimSide::Bracket),
        '}' => Some(DelimSide::Brace),
        '⌋' => Some(DelimSide::Floor),
        '⌉' => Some(DelimSide::Ceiling),
        '⟩' => Some(DelimSide::Angle),
        '〛' => Some(DelimSide::DoubleBracket),
        '⟫' => Some(DelimSide::DoubleAngle),
        _ => None,
    }
}

fn is_prefix_or_binary_op(c: char) -> bool {
    "+-−±∓=＝≠≈~∼<>≤≥≡≢≅≃∝∈∉∋∌⊂⊃⊆⊇≺≻≪≫≔≕≜≙→←↔⇒⇐⇔↦×·÷⊕⊗∘∗⋆,;:∧∨∩∪∖".contains(c)
}

fn can_close_prev(nodes: &[Node], i: usize) -> bool {
    let Some(prev) = i.checked_sub(1).and_then(|j| nodes.get(j)) else {
        return false;
    };
    if is_ws(prev) || is_structural_boundary(prev) {
        return false;
    }
    match prev {
        Node::Char(c) => open_asymmetric(*c).is_none() && !is_prefix_or_binary_op(*c),
        _ => true,
    }
}

fn can_open_bar_next(nodes: &[Node], after: usize) -> bool {
    let Some(next) = nodes.get(after) else {
        return false;
    };
    if is_ws(next) || is_structural_boundary(next) {
        return false;
    }
    match next {
        Node::Char(c) => close_asymmetric(*c).is_none(),
        _ => true,
    }
}

fn is_bar_surrounded_by_ws(nodes: &[Node], i: usize) -> bool {
    matches!(nodes.get(i), Some(Node::Char('|')))
        && i > 0
        && is_ws(&nodes[i - 1])
        && nodes.get(i + 1).is_some_and(is_ws)
}

pub(super) fn has_tall_2d_math(nodes: &[Node]) -> bool {
    nodes.iter().any(|node| match node {
        Node::Fraction(..) | Node::Boxed { .. } => true,
        Node::Table(table) => {
            table.rows.len() > 1
                || !matches!(table.kind, TableKind::Grid | TableKind::Matrix)
                || table
                    .rows
                    .iter()
                    .flatten()
                    .any(|cell| has_tall_2d_math(cell))
        }
        Node::Stack { base, above, below } => {
            !above.is_empty() || !below.is_empty() || has_tall_2d_math(base)
        }
        Node::HorizontalBrace { .. }
        | Node::EvalBar { .. }
        | Node::Binomial(..)
        | Node::StyledBinomial { .. }
        | Node::InferenceRule(_)
        | Node::VerticalArrow(_) => true,
        Node::Arrow(arrow) => !arrow.above.is_empty() || !arrow.below.is_empty(),
        Node::Radical(body, index) => has_tall_2d_math(body) || has_tall_2d_math(index),
        Node::Accent(body, _) | Node::Cancel { body, .. } | Node::Prescript { base: body, .. } => {
            has_tall_2d_math(body)
        }
        Node::Scripts { upper, lower } => has_tall_2d_math(upper) || has_tall_2d_math(lower),
        _ => false,
    })
}

fn is_math_span_body(body: &[Node]) -> bool {
    if body.is_empty() || body.len() > MAX_SPAN_NODES || !has_tall_2d_math(body) {
        return false;
    }
    let mut prev_prose_word = false;
    let mut saw_ws = false;
    let mut i = 0;
    while i < body.len() {
        match &body[i] {
            Node::Char(c) if is_cjk(*c) || is_fullwidth_punct(*c) => return false,
            Node::Char(c) if c.is_whitespace() => {
                saw_ws = true;
                i += 1;
            }
            Node::Char(c) if c.is_ascii_alphabetic() => {
                let start = i;
                while i < body.len()
                    && matches!(body[i], Node::Char(ch) if ch.is_ascii_alphabetic())
                {
                    i += 1;
                }
                let word: String = body[start..i]
                    .iter()
                    .filter_map(|n| match n {
                        Node::Char(ch) => Some(*ch),
                        _ => None,
                    })
                    .collect();
                let prose_word = word.len() >= 2 && !is_math_operator_word(&word);
                if prose_word && saw_ws && prev_prose_word {
                    return false;
                }
                prev_prose_word = prose_word;
                saw_ws = false;
            }
            _ => {
                prev_prose_word = false;
                saw_ws = false;
                i += 1;
            }
        }
    }
    true
}

fn side_slot(side: DelimSide) -> usize {
    match side {
        DelimSide::Paren | DelimSide::Bracket => 0,
        DelimSide::Brace => 1,
        DelimSide::Floor => 2,
        DelimSide::Ceiling => 3,
        DelimSide::Angle => 4,
        DelimSide::DoubleBracket => 5,
        DelimSide::DoubleAngle => 6,
        DelimSide::Bar | DelimSide::DoubleBar => unreachable!("vertical bars use bar stacks"),
    }
}

struct BracketFrame {
    open_start: usize,
    left: DelimSide,
    slot: usize,
    bars: Vec<usize>,
    norm_bars: Vec<usize>,
    middle_bars: Vec<usize>,
}

fn record_valid_span(accepted: &mut Vec<TallSpan>, nodes: &[Node], span: TallSpan) {
    let body = &nodes[span.open_start + span.open_len..span.close_start];
    if !is_math_span_body(body) {
        return;
    }
    // Accepted spans never cross, so any inner span enclosed by `span` sits at the tail.
    // Total pushes and pops across the document are bounded by O(N).
    let final_span = if span.left == DelimSide::Bar
        && span.right == DelimSide::Bar
        && span.open_len == 1
        && span.close_len == 1
        && matches!(
            accepted.last(),
            Some(inner)
                if inner.left == DelimSide::Bar
                    && inner.right == DelimSide::Bar
                    && inner.open_len == 1
                    && inner.close_len == 1
                    && inner.open_start == span.open_start + 1
                    && inner.close_start + 1 == span.close_start
        ) {
        accepted.pop();
        TallSpan {
            open_start: span.open_start,
            open_len: 2,
            left: DelimSide::DoubleBar,
            close_start: span.close_start - 1,
            close_len: 2,
            right: DelimSide::DoubleBar,
            middle_bars: Vec::new(),
        }
    } else {
        span
    };
    while accepted
        .last()
        .is_some_and(|inner| inner.open_start >= final_span.open_start)
    {
        accepted.pop();
    }
    accepted.push(final_span);
}

pub(in crate::render) fn top_level_tall_spans(nodes: &[Node]) -> Vec<TallSpan> {
    if nodes.len() < 3 {
        return Vec::new();
    }
    let mut root_bars: Vec<usize> = Vec::new();
    let mut root_norm_bars: Vec<usize> = Vec::new();
    let mut frames: Vec<BracketFrame> = Vec::new();
    let mut side_stacks: [Vec<usize>; 7] = Default::default();
    let mut accepted: Vec<TallSpan> = Vec::new();

    for (i, node) in nodes.iter().enumerate() {
        if is_structural_boundary(node) {
            frames.clear();
            for s in &mut side_stacks {
                s.clear();
            }
            root_bars.clear();
            root_norm_bars.clear();
            continue;
        }

        if is_bar_surrounded_by_ws(nodes, i) {
            if let Some(frame) = frames.last_mut() {
                frame.middle_bars.push(i);
            }
            continue;
        }

        if matches!(node, Node::Char('‖')) {
            let (bars, norm_bars) = match frames.last_mut() {
                Some(f) => (&mut f.bars, &mut f.norm_bars),
                None => (&mut root_bars, &mut root_norm_bars),
            };
            let close_prev = can_close_prev(nodes, i);
            let touches_top = norm_bars.last().is_some_and(|&start| start + 1 == i);
            if let Some(&open_start) = norm_bars.last()
                && close_prev
                && !touches_top
            {
                norm_bars.pop();
                while bars.last().is_some_and(|&b| b > open_start) {
                    bars.pop();
                }
                record_valid_span(
                    &mut accepted,
                    nodes,
                    TallSpan {
                        open_start,
                        open_len: 1,
                        left: DelimSide::DoubleBar,
                        close_start: i,
                        close_len: 1,
                        right: DelimSide::DoubleBar,
                        middle_bars: Vec::new(),
                    },
                );
            } else if can_open_bar_next(nodes, i + 1) {
                norm_bars.push(i);
            }
            continue;
        }

        if matches!(node, Node::Char('|')) {
            let (bars, norm_bars) = match frames.last_mut() {
                Some(f) => (&mut f.bars, &mut f.norm_bars),
                None => (&mut root_bars, &mut root_norm_bars),
            };
            let close_prev = can_close_prev(nodes, i);
            let touches_top = bars.last().is_some_and(|&start| start + 1 == i);
            if let Some(&open_start) = bars.last()
                && close_prev
                && !touches_top
            {
                bars.pop();
                while norm_bars.last().is_some_and(|&b| b > open_start) {
                    norm_bars.pop();
                }
                record_valid_span(
                    &mut accepted,
                    nodes,
                    TallSpan {
                        open_start,
                        open_len: 1,
                        left: DelimSide::Bar,
                        close_start: i,
                        close_len: 1,
                        right: DelimSide::Bar,
                        middle_bars: Vec::new(),
                    },
                );
            } else if can_open_bar_next(nodes, i + 1) {
                bars.push(i);
            } else if let Some(frame) = frames.last_mut() {
                frame.middle_bars.push(i);
            }
            continue;
        }

        if let Node::Char(c) = *node {
            if let Some(left) = open_asymmetric(c) {
                let slot = side_slot(left);
                side_stacks[slot].push(frames.len());
                frames.push(BracketFrame {
                    open_start: i,
                    left,
                    slot,
                    bars: Vec::new(),
                    norm_bars: Vec::new(),
                    middle_bars: Vec::new(),
                });
            } else if let Some(right) = close_asymmetric(c)
                && let Some(pos) = side_stacks[side_slot(right)].pop()
            {
                while frames.len() > pos + 1 {
                    let discarded = frames.pop().unwrap();
                    side_stacks[discarded.slot].pop();
                }
                let frame = frames.pop().unwrap();
                let mut middle_bars = frame.middle_bars;
                middle_bars.extend(frame.bars);
                middle_bars.sort_unstable();
                record_valid_span(
                    &mut accepted,
                    nodes,
                    TallSpan {
                        open_start: frame.open_start,
                        open_len: 1,
                        left: frame.left,
                        close_start: i,
                        close_len: 1,
                        right,
                        middle_bars,
                    },
                );
            }
        }
    }

    accepted
}

pub(crate) fn contains_tall_delimiter_span(nodes: &[Node]) -> bool {
    if !top_level_tall_spans(nodes).is_empty() {
        return true;
    }
    nodes.iter().any(|node| match node {
        Node::Fraction(a, b) | Node::Radical(a, b) => {
            contains_tall_delimiter_span(a) || contains_tall_delimiter_span(b)
        }
        Node::Accent(body, _) | Node::Boxed { body, .. } | Node::Cancel { body, .. } => {
            contains_tall_delimiter_span(body)
        }
        Node::Scripts { upper, lower } => {
            contains_tall_delimiter_span(upper) || contains_tall_delimiter_span(lower)
        }
        Node::Arrow(arrow) => {
            contains_tall_delimiter_span(&arrow.above) || contains_tall_delimiter_span(&arrow.below)
        }
        Node::Stack { base, above, below } | Node::Prescript { base, above, below } => {
            contains_tall_delimiter_span(base)
                || contains_tall_delimiter_span(above)
                || contains_tall_delimiter_span(below)
        }
        Node::Binomial(a, b)
        | Node::StyledBinomial {
            upper: a, lower: b, ..
        } => contains_tall_delimiter_span(a) || contains_tall_delimiter_span(b),
        Node::InferenceRule(rule) => {
            rule.premises
                .iter()
                .any(|p| contains_tall_delimiter_span(p))
                || contains_tall_delimiter_span(&rule.conclusion)
                || contains_tall_delimiter_span(&rule.left)
                || contains_tall_delimiter_span(&rule.right)
        }
        Node::VerticalArrow(va) => {
            contains_tall_delimiter_span(&va.left) || contains_tall_delimiter_span(&va.right)
        }
        Node::HorizontalBrace { body, label, .. } => {
            contains_tall_delimiter_span(body) || contains_tall_delimiter_span(label)
        }
        Node::EvalBar {
            body, lower, upper, ..
        } => {
            contains_tall_delimiter_span(body)
                || contains_tall_delimiter_span(lower)
                || contains_tall_delimiter_span(upper)
        }
        Node::Table(table) => table
            .rows
            .iter()
            .flatten()
            .any(|cell| contains_tall_delimiter_span(cell)),
        Node::Circuit(circuit) => circuit
            .decorations
            .iter()
            .map(|d| d.text.as_str())
            .chain(
                circuit
                    .segments
                    .iter()
                    .flat_map(|s| &s.labels)
                    .map(|l| l.text.as_str()),
            )
            .any(|label| contains_tall_delimiter_span(&crate::text::parse(label))),
        _ => false,
    })
}

fn brace_curve(w: f32, h: f32, fine30: bool) -> WrittenPath {
    let curves = if fine30 {
        // Gull-wing S-inflected handwritten brace: gentle inward/outward slope and slightly off-center cusp.
        [
            [
                (w * 0.96, 0.),
                (w * 0.56, -h * 0.01),
                (w * 0.54, h * 0.14),
                (w * 0.49, h * 0.27),
            ],
            [
                (w * 0.49, h * 0.27),
                (w * 0.44, h * 0.39),
                (w * 0.34, h * 0.465),
                (0., h * 0.485),
            ],
            [
                (0., h * 0.485),
                (w * 0.36, h * 0.515),
                (w * 0.45, h * 0.59),
                (w * 0.47, h * 0.74),
            ],
            [
                (w * 0.47, h * 0.74),
                (w * 0.49, h * 0.87),
                (w * 0.56, h * 1.005),
                (w * 0.92, h * 0.99),
            ],
        ]
    } else {
        [
            [
                (w, 0.),
                (w * 0.45, 0.),
                (w * 0.45, h * 0.12),
                (w * 0.45, h * 0.25),
            ],
            [
                (w * 0.45, h * 0.25),
                (w * 0.45, h * 0.4),
                (w * 0.45, h * 0.5),
                (0., h * 0.5),
            ],
            [
                (0., h * 0.5),
                (w * 0.45, h * 0.5),
                (w * 0.45, h * 0.6),
                (w * 0.45, h * 0.75),
            ],
            [
                (w * 0.45, h * 0.75),
                (w * 0.45, h * 0.88),
                (w * 0.45, h),
                (w, h),
            ],
        ]
    };
    curves
        .into_iter()
        .flat_map(|curve| {
            (0..=12).map(move |step| {
                let t = step as f32 / 12.;
                let factors = [
                    (1. - t).powi(3),
                    3. * (1. - t).powi(2) * t,
                    3. * (1. - t) * t * t,
                    t.powi(3),
                ];
                let x = curve.iter().zip(factors).map(|(p, f)| p.0 * f).sum::<f32>();
                let y = curve.iter().zip(factors).map(|(p, f)| p.1 * f).sum::<f32>();
                (x, y)
            })
        })
        .collect()
}

fn bowed_arm(p0: (f32, f32), p1: (f32, f32), bend: f32) -> WrittenPath {
    let (dx, dy) = (p1.0 - p0.0, p1.1 - p0.1);
    let len = dx.hypot(dy).max(1.);
    let ctrl = (
        (p0.0 + p1.0) * 0.5 - dy / len * bend,
        (p0.1 + p1.1) * 0.5 + dx / len * bend,
    );
    (0..=10)
        .map(|i| {
            let t = i as f32 / 10.;
            let u = 1. - t;
            (
                u * u * p0.0 + 2. * u * t * ctrl.0 + t * t * p1.0,
                u * u * p0.1 + 2. * u * t * ctrl.1 + t * t * p1.1,
            )
        })
        .collect()
}

fn quadratic(path: &mut WrittenPath, control: (f32, f32), end: (f32, f32)) {
    let start = *path.last().unwrap();
    for step in 1..=8 {
        let t = step as f32 / 8.;
        let u = 1. - t;
        path.push((
            u * u * start.0 + 2. * u * t * control.0 + t * t * end.0,
            u * u * start.1 + 2. * u * t * control.1 + t * t * end.1,
        ));
    }
}

fn delimiter_width(side: DelimSide, height: f32, size: f32, stroke: f32) -> f32 {
    match side {
        DelimSide::Paren | DelimSide::Bracket | DelimSide::Floor | DelimSide::Ceiling => (size
            * 0.25)
            .max(height * 0.08)
            .min(size * 0.42)
            .round()
            .max(6.),
        DelimSide::Brace => (size * 0.28)
            .max(height * 0.09)
            .min(size * 0.44)
            .round()
            .max(7.),
        DelimSide::Angle => (size * 0.28)
            .max(height * 0.09)
            .min(size * 0.46)
            .round()
            .max(7.),
        DelimSide::Bar => (stroke + 2.).max(size * 0.10).round().max(4.),
        DelimSide::DoubleBar => (size * 0.22).max(stroke * 2.4 + 3.).round().max(6.),
        DelimSide::DoubleBracket => (size * 0.28)
            .max(height * 0.08)
            .min(size * 0.44)
            .round()
            .max(stroke * 2.4 + 4.),
        DelimSide::DoubleAngle => (size * 0.34)
            .max(height * 0.10)
            .min(size * 0.54)
            .round()
            .max(stroke * 2.4 + 6.),
    }
}

fn side_paths(
    side: DelimSide,
    width: f32,
    height: f32,
    size: f32,
    fine30: bool,
) -> Vec<WrittenPath> {
    let radius = (size * 0.055).max(0.6).min(width * 0.28).min(height * 0.08);
    let stagger = if fine30 { (size * 0.016).min(1.0) } else { 0. };
    match side {
        DelimSide::Paren => vec![
            (0..=48)
                .map(|step| {
                    let t = step as f32 / 48.;
                    (width * (1. - 4. * t * (1. - t)), height * t)
                })
                .collect(),
        ],
        DelimSide::Bracket => {
            let mut path = vec![(width, 0.), (radius, 0.)];
            quadratic(&mut path, (0., 0.), (0., radius));
            path.extend(
                (1..=32).map(|step| (0., radius + (height - 2. * radius) * step as f32 / 32.)),
            );
            quadratic(&mut path, (0., height), (radius, height));
            path.push((width, height));
            vec![path]
        }
        DelimSide::Floor => {
            let mut path = (0..=32)
                .map(|step| (0., (height - radius) * step as f32 / 32.))
                .collect::<WrittenPath>();
            quadratic(&mut path, (0., height), (radius, height));
            path.push((width, height));
            vec![path]
        }
        DelimSide::Ceiling => {
            let mut path = vec![(width, 0.), (radius, 0.)];
            quadratic(&mut path, (0., 0.), (0., radius));
            path.extend((1..=32).map(|step| (0., radius + (height - radius) * step as f32 / 32.)));
            vec![path]
        }
        DelimSide::Brace => vec![brace_curve(width, height, fine30)],
        DelimSide::Angle => {
            let mid = height * 0.5;
            let k = (width * 0.14).min(height * 0.05).max(0.8);
            if fine30 {
                let bend = (width * 0.08).min(2.2);
                let mut path = bowed_arm((width, 0.), (k, mid - k), -bend);
                quadratic(&mut path, (0., mid), (k, mid + k));
                path.extend(
                    bowed_arm((k, mid + k), (width * 0.96, height), bend * 0.85)
                        .into_iter()
                        .skip(1),
                );
                vec![path]
            } else {
                let mut path = vec![(width, 0.), (k, mid - k)];
                quadratic(&mut path, (0., mid), (k, mid + k));
                path.push((width, height));
                vec![path]
            }
        }
        DelimSide::Bar => vec![
            (0..=32)
                .map(|step| (width * 0.5, height * step as f32 / 32.))
                .collect(),
        ],
        DelimSide::DoubleBar => {
            let y_offs = [(0., height), (stagger, height - stagger)];
            [(width * 0.16, y_offs[0]), (width * 0.84, y_offs[1])]
                .into_iter()
                .map(|(x, (y0, y1))| {
                    (0..=32)
                        .map(|step| (x, y0 + (y1 - y0) * step as f32 / 32.))
                        .collect()
                })
                .collect()
        }
        DelimSide::DoubleBracket => {
            let mut outer = vec![(width, 0.), (radius, 0.)];
            quadratic(&mut outer, (0., 0.), (0., radius));
            outer.extend(
                (1..=32).map(|step| (0., radius + (height - 2. * radius) * step as f32 / 32.)),
            );
            quadratic(&mut outer, (0., height), (radius, height));
            outer.push((width, height));
            let inner = (0..=32)
                .map(|step| {
                    let y0 = stagger;
                    let y1 = height - stagger * 0.5;
                    (width * 0.55, y0 + (y1 - y0) * step as f32 / 32.)
                })
                .collect();
            vec![outer, inner]
        }
        DelimSide::DoubleAngle => {
            let mid = height * 0.5;
            let span = width * 0.68;
            let shift = width - span;
            let k = (span * 0.14).min(height * 0.05).max(0.8);
            if fine30 {
                let bend = (span * 0.08).min(2.0);
                let mut outer = bowed_arm((span, 0.), (k, mid - k), -bend);
                quadratic(&mut outer, (0., mid), (k, mid + k));
                outer.extend(
                    bowed_arm((k, mid + k), (span * 0.96, height), bend * 0.85)
                        .into_iter()
                        .skip(1),
                );
                let mut inner =
                    bowed_arm((shift + span, stagger), (shift + k, mid - k), bend * 0.6);
                quadratic(
                    &mut inner,
                    (shift, mid + stagger * 0.25),
                    (shift + k, mid + k),
                );
                inner.extend(
                    bowed_arm(
                        (shift + k, mid + k),
                        (shift + span * 0.95, height - stagger),
                        -bend * 0.7,
                    )
                    .into_iter()
                    .skip(1),
                );
                vec![outer, inner]
            } else {
                let mut outer = vec![(span, 0.), (k, mid - k)];
                quadratic(&mut outer, (0., mid), (k, mid + k));
                outer.push((span, height));
                let mut inner = vec![(shift + span, 0.), (shift + k, mid - k)];
                quadratic(&mut inner, (shift, mid), (shift + k, mid + k));
                inner.push((shift + span, height));
                vec![outer, inner]
            }
        }
    }
}

fn follow_shaft(paths: &mut [WrittenPath], motion: &mut WrittenPath, height: f32, limit: f32) {
    let drift = motion.last().map_or(0., |point| point.1);
    for (position, offset) in motion.iter_mut() {
        *offset -= *position / height.max(1.) * drift;
    }
    let excursion = motion.iter().map(|point| point.1.abs()).fold(0., f32::max);
    let scale = (limit / excursion.max(limit)).min(1.);
    for (x, y) in paths.iter_mut().flatten() {
        let next = motion
            .partition_point(|point| point.0 < *y)
            .min(motion.len() - 1);
        let a = motion[next.saturating_sub(1)];
        let b = motion[next];
        let t = ((*y - a.0) / (b.0 - a.0).max(f32::EPSILON)).clamp(0., 1.);
        *x += (a.1 + (b.1 - a.1) * t) * scale;
    }
}

fn strip_bar_edge_space(mut seg: &[Node], trim_left: bool, trim_right: bool) -> &[Node] {
    if trim_left {
        while matches!(seg.first(), Some(Node::Char(' '))) {
            seg = &seg[1..];
        }
    }
    if trim_right {
        while matches!(seg.last(), Some(Node::Char(' '))) {
            seg = &seg[..seg.len() - 1];
        }
    }
    seg
}

impl Glyphs<'_> {
    fn shaft_motion(
        &mut self,
        family: char,
        ordinal: u64,
        right: bool,
        height: f32,
        size: f32,
        loose: bool,
    ) -> (Option<super::PenGesture>, WrittenPath) {
        let touch = loose.then(|| self.touch_at(family, ordinal));
        let motion = if let Some(touch) = touch {
            let mut rule = vec![(0., 0.)];
            touch.extend_rule(&mut rule, height, size, self.pen.freehand_turns);
            rule
        } else {
            let index = if self.pen.naturalness == 0. {
                (self.pen.seed & 1) as usize
            } else {
                ordinal as usize + usize::from(right)
            };
            self.pen
                .bowed_segment(
                    size,
                    self.pen.naturalness.max(0.25),
                    index,
                    (0., 0.),
                    (0., height),
                )
                .map(|(x, y)| (y, x))
                .collect()
        };
        (touch, motion)
    }

    pub(super) fn draw_delimiter_side(
        &mut self,
        side: DelimSide,
        height: f32,
        size: f32,
        stroke: f32,
        right: bool,
        ordinal: u64,
    ) -> Result<Glyph> {
        let width = delimiter_width(side, height, size, stroke);
        let loose = self.math_writing_style == MathWritingStyle::Loose;
        let family = if matches!(side, DelimSide::Bar | DelimSide::DoubleBar) {
            '|'
        } else if right {
            ']'
        } else {
            '['
        };
        let fine30 = self.written_fine30;
        let mut paths = side_paths(side, width, height, size, fine30);
        let excursion_limit = if matches!(side, DelimSide::Bar) {
            (size * 0.045).max(0.8)
        } else {
            width * 0.18
        };
        let (touch, mut primary_motion) =
            self.shaft_motion(family, ordinal, right, height, size, loose);
        follow_shaft(&mut paths, &mut primary_motion, height, excursion_limit);
        if fine30 && self.pen.naturalness > 0. && paths.len() > 1 {
            let rail_sep = match side {
                DelimSide::DoubleBar => width * 0.68,
                DelimSide::DoubleBracket => width * 0.55,
                DelimSide::DoubleAngle => width * 0.32,
                _ => width * 0.5,
            };
            let max_diff = ((rail_sep - stroke - 2.2) * 0.30).clamp(0.0, 0.85);
            let sign = if (ordinal & 1) == 0 { 1.0 } else { -1.0 };
            let h = height.max(1.0);
            for (x, y) in &mut paths[1] {
                *x += sign * max_diff * ((*y / h) * std::f32::consts::PI).sin();
            }
        }
        if right {
            for (x, _) in paths.iter_mut().flatten() {
                *x = width - *x;
            }
        }
        self.pen.draw_contact(stroke, width, &paths, touch)
    }

    pub(super) fn delimited_span(
        &mut self,
        span: &TallSpan,
        nodes: &[Node],
        size: f32,
        depth: usize,
    ) -> Result<Glyph> {
        let body_start = span.open_start + span.open_len;
        let body_end = span.close_start;
        let mut segments = Vec::with_capacity(span.middle_bars.len() + 1);
        let mut cursor = body_start;
        for &bar in &span.middle_bars {
            segments.push(strip_bar_edge_space(
                &nodes[cursor..bar],
                cursor > body_start,
                true,
            ));
            cursor = bar + 1;
        }
        segments.push(strip_bar_edge_space(
            &nodes[cursor..body_end],
            cursor > body_start,
            false,
        ));

        let mut seg_glyphs = Vec::with_capacity(segments.len());
        let mut bounds: Option<(i32, i32)> = None;
        let mut child_bytes = 0usize;
        for seg in segments {
            let (adv, parts) = self.sequence_parts(seg, size, depth + 1, true)?;
            let glyph = Self::compose(adv, parts, vec![])?;
            child_bytes = child_bytes.saturating_add(glyph.mask.len());
            if child_bytes > 16_000_000 {
                return Err(Error::new("invalid_layout", "数学子结构超过内存预算"));
            }
            if glyph.ink {
                bounds = Some(match bounds {
                    None => (glyph.top, glyph.bottom()),
                    Some((t, b)) => (t.min(glyph.top), b.max(glyph.bottom())),
                });
            }
            seg_glyphs.push(glyph);
        }

        let ref_paren = self.glyph('(', size)?;
        let ref_box = if ref_paren.ink {
            ref_paren
        } else {
            self.glyph('x', size)?
        };
        let (ref_top, ref_bottom) = (ref_box.top, ref_box.bottom());
        let min_excess = (size * 0.10).round().max(2.) as i32;

        let should_stretch = bounds.is_some_and(|(top, bottom)| {
            top < ref_top - min_excess || bottom > ref_bottom + min_excess
        });
        if !should_stretch {
            let mut x: f32 = 0.;
            let mut children = Vec::new();
            let push_nodes = |glyphs: &mut Glyphs<'_>,
                              slice: &[Node],
                              x: &mut f32,
                              children: &mut Vec<(Glyph, i32, i32)>|
             -> Result<()> {
                for node in slice {
                    let mut g = glyphs.node_at(node, size, depth + 1)?;
                    if matches!(node, Node::Char(_)) {
                        g = g.compact(size);
                    }
                    let at = x.round() as i32;
                    *x = at as f32 + g.advance;
                    children.push((g, at, 0));
                }
                Ok(())
            };
            push_nodes(
                self,
                &nodes[span.open_start..body_start],
                &mut x,
                &mut children,
            )?;
            let bar_space = (size * 0.25).round().max(1.);
            for (idx, seg) in seg_glyphs.into_iter().enumerate() {
                if idx > 0 {
                    let bar_pos = span.middle_bars[idx - 1];
                    if bar_pos > body_start && is_ws(&nodes[bar_pos - 1]) {
                        x += bar_space;
                    }
                    push_nodes(self, &nodes[bar_pos..bar_pos + 1], &mut x, &mut children)?;
                    if bar_pos + 1 < body_end && is_ws(&nodes[bar_pos + 1]) {
                        x += bar_space;
                    }
                }
                let at = x.round() as i32;
                x = at as f32 + seg.advance;
                children.push((seg, at, 0));
            }
            push_nodes(
                self,
                &nodes[body_end..span.close_start + span.close_len],
                &mut x,
                &mut children,
            )?;
            return Self::compose(x, children, vec![]);
        }

        let (body_top, body_bottom) = bounds.unwrap();
        let x_glyph = self.glyph('x', size)?;
        let axis = (x_glyph.top + x_glyph.bottom()) / 2;
        let vpad = (size * 0.06).round().max(2.) as i32;
        let raw_top = body_top.min(ref_top) - vpad;
        let raw_bottom = body_bottom.max(ref_bottom) + vpad;
        let above = (axis - raw_top).max(1);
        let below = (raw_bottom - axis).max(1);
        let max_slack = (size * 0.22).round() as i32;
        let half_above = above.max(below.min(above + max_slack));
        let half_below = below.max(above.min(below + max_slack));
        let delim_top = axis - half_above;
        let delim_bottom = axis + half_below;
        let height = (delim_bottom - delim_top).max(2) as f32;

        let stroke = self.pen.thickness(size);
        let gap = (size * 0.12).max(3.).max(stroke * 0.75 + 1.).ceil() as i32;
        let side_pad = (size * 0.08).round().max(2.);
        let side_pad_i = side_pad as i32;
        let fine30 = self.written_fine30;
        let ordinal = self.delimiter_index;
        let right_ord = if fine30 {
            ordinal.wrapping_add(1)
        } else {
            ordinal
        };
        let bar_base = if fine30 {
            ordinal.wrapping_add(1)
        } else {
            ordinal
        };
        self.delimiter_index += if fine30 { 2 } else { 1 } + span.middle_bars.len() as u64;

        let left_glyph =
            self.draw_delimiter_side(span.left, height, size, stroke, false, ordinal)?;
        let right_glyph =
            self.draw_delimiter_side(span.right, height, size, stroke, true, right_ord)?;

        let mut children = Vec::with_capacity(seg_glyphs.len() + span.middle_bars.len() + 2);
        let left_x = side_pad_i - left_glyph.left;
        let mut cursor_x = left_x + left_glyph.right();
        children.push((left_glyph, left_x, delim_top));

        for (idx, seg) in seg_glyphs.into_iter().enumerate() {
            if idx > 0 {
                cursor_x += gap;
                let bar_glyph = self.draw_delimiter_side(
                    DelimSide::Bar,
                    height,
                    size,
                    stroke,
                    false,
                    bar_base.wrapping_add(idx as u64),
                )?;
                let bar_x = cursor_x - bar_glyph.left;
                cursor_x = bar_x + bar_glyph.right();
                children.push((bar_glyph, bar_x, delim_top));
            }
            if seg.ink {
                cursor_x += gap;
                let seg_x = cursor_x - seg.left;
                cursor_x = seg_x + seg.right();
                children.push((seg, seg_x, 0));
            }
        }

        cursor_x += gap;
        let right_x = cursor_x - right_glyph.left;
        let final_right = right_x + right_glyph.right();
        children.push((right_glyph, right_x, delim_top));

        Self::compose(final_right as f32 + side_pad, children, vec![])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Parameters,
        fine_edit::{Adjustments, LayoutVersion, document_key},
        render::{homework, units},
        text,
    };
    use sha2::{Digest, Sha256};

    fn legacy_key(text: &str, p: &Parameters, version: &str) -> String {
        let mut hash = Sha256::new();
        hash.update(version.as_bytes());
        hash.update([0u8]);
        hash.update(text.as_bytes());
        hash.update([
            u8::from(p.english_spacing),
            u8::from(p.first_line_indent || p.monospaced),
            u8::from(p.layout_style == crate::LayoutStyle::Homework),
        ]);
        if p.math_writing_style == MathWritingStyle::Loose {
            if version == "panache-fine-11" || version == "panache-fine-25" {
                hash.update(b"math-loose-5");
            } else {
                hash.update(b"math-loose-7");
            }
        }
        format!("{:x}", hash.finalize())
    }

    #[test]
    fn pairs_asymmetric_half_open_and_symmetric_bars_without_prose_false_positives() {
        let cases = [
            ("((a)/(p))", DelimSide::Paren, DelimSide::Paren, 0),
            ("(1+(1)/(n))ⁿ", DelimSide::Paren, DelimSide::Paren, 0),
            ("(0,(π)/(2)]", DelimSide::Paren, DelimSide::Bracket, 0),
            ("[-½,½)", DelimSide::Bracket, DelimSide::Paren, 0),
            ("{(1)/(n)}ₙ₌₁^(∞)", DelimSide::Brace, DelimSide::Brace, 0),
            ("{(x)/(y) | y≠0}", DelimSide::Brace, DelimSide::Brace, 1),
            ("|(z-a)/(1-āz)|", DelimSide::Bar, DelimSide::Bar, 0),
            (
                "||(x)/(||x||)||",
                DelimSide::DoubleBar,
                DelimSide::DoubleBar,
                0,
            ),
            ("‖(u)/(v)‖", DelimSide::DoubleBar, DelimSide::DoubleBar, 0),
            ("⌊(n)/(pᵏ)⌋", DelimSide::Floor, DelimSide::Floor, 0),
            ("⌈(m)/(k)⌉", DelimSide::Ceiling, DelimSide::Ceiling, 0),
            ("⟨(u)/(||u||),v⟩", DelimSide::Angle, DelimSide::Angle, 0),
            (
                "𝔼[(X-μ)/(σ) | Z]",
                DelimSide::Bracket,
                DelimSide::Bracket,
                1,
            ),
            (
                "⟦ bmatrix: 1  2 ; 3  4 ⟧",
                DelimSide::Paren,
                DelimSide::Paren,
                0,
            ),
        ];
        for (src, left, right, mid_count) in cases {
            if src.starts_with('⟦') {
                assert!(top_level_tall_spans(&text::parse(src)).is_empty());
                continue;
            }
            let nodes = text::parse(src);
            let spans = top_level_tall_spans(&nodes);
            assert_eq!(spans.len(), 1, "{src}: {spans:?}");
            assert_eq!(spans[0].left, left, "{src}");
            assert_eq!(spans[0].right, right, "{src}");
            assert_eq!(spans[0].middle_bars.len(), mid_count, "{src}: {spans:?}");
        }

        // Disambiguation of nested/adjacent single and double vertical bars.
        let nested_bar = text::parse("||x|-(1)/(n)|");
        let nb_spans = top_level_tall_spans(&nested_bar);
        assert_eq!(nb_spans.len(), 1, "{nb_spans:?}");
        assert_eq!(nb_spans[0].left, DelimSide::Bar);
        assert_eq!(nb_spans[0].right, DelimSide::Bar);
        assert_eq!(nb_spans[0].open_start, 0);
        assert_eq!(nb_spans[0].close_start, nested_bar.len() - 1);

        let adj = text::parse("|(a)/(b)||(c)/(d)|");
        let adj_spans = top_level_tall_spans(&adj);
        assert_eq!(adj_spans.len(), 2, "{adj_spans:?}");
        assert_eq!(adj_spans[0].left, DelimSide::Bar);
        assert_eq!(adj_spans[1].left, DelimSide::Bar);

        let coef = text::parse("2|(a)/(b)|");
        let coef_spans = top_level_tall_spans(&coef);
        assert_eq!(coef_spans.len(), 1);
        assert_eq!(coef_spans[0].open_start, 1);

        let nested_brackets = text::parse("[1+((a)/(b))ⁿ]");
        let nest_spans = top_level_tall_spans(&nested_brackets);
        assert_eq!(nest_spans.len(), 1);
        assert_eq!(nest_spans[0].left, DelimSide::Bracket);
        assert_eq!(nest_spans[0].right, DelimSide::Bracket);

        // Prose and 1D expressions must not trigger tall delimiters.
        for plain in [
            "f(x)=(x+1)²",
            "|x|+||y||",
            "(当 x = 1/2 时成立)",
            "(see section 1/2 for details)",
        ] {
            let nodes = text::parse(plain);
            assert!(
                top_level_tall_spans(&nodes).is_empty(),
                "unexpected span for {plain}"
            );
        }

        // Mixed Chinese prose wrapper keeps only the inner math span.
        let mixed = text::parse("(当 x ∈ (0, (π)/(2)] 时)");
        let mixed_spans = top_level_tall_spans(&mixed);
        assert_eq!(mixed_spans.len(), 1, "{mixed_spans:?}");
        assert_eq!(mixed_spans[0].left, DelimSide::Paren);
        assert_eq!(mixed_spans[0].right, DelimSide::Bracket);
    }

    #[test]
    fn tall_delimiter_spans_stay_unsplit_with_trailing_scripts_in_units_and_homework() {
        let euler = text::parse("lim (1+(1)/(n))ⁿ=e");
        let grid_units = units::layout_units_with_delimiters(&euler, true);
        assert!(
            grid_units.iter().any(|u| {
                matches!(u.first(), Some(Node::Char('(')))
                    && matches!(u.last(), Some(Node::Scripts { .. }))
            }),
            "grid units must keep (1+1/n)^n together"
        );
        let hw_units = homework::units_with_delimiters(&euler, true);
        assert!(
            hw_units.iter().any(|u| {
                u.iter().any(|n| matches!(n, Node::Fraction(..)))
                    && u.iter().any(|n| matches!(n, Node::Scripts { .. }))
            }),
            "homework units must keep tall span and trailing scripts together"
        );

        let seq = text::parse("{(1)/(n)}ₙ₌₁^(∞), x>0");
        let seq_units = homework::units_with_delimiters(&seq, true);
        assert!(
            seq_units.iter().any(|u| {
                matches!(u.first(), Some(Node::Char('{')))
                    && u.iter().any(|n| matches!(n, Node::Scripts { .. }))
            }),
            "homework units must keep brace span and scripts together"
        );
    }

    #[test]
    fn tall_delimiters_select_fine30_and_replay_saved_drafts() {
        let tall_plain = "((a)/(p))";
        let tall_radical = "(√(x)+(1)/(2))";
        let tall_circuit =
            r"\begin{circuitikz}\draw (0,0) to[R,l=$(\frac{R_1}{R_2})$] (3,0);\end{circuitikz}";

        for style in [MathWritingStyle::Neat, MathWritingStyle::Loose] {
            let p = Parameters {
                fine_edit: true,
                math_writing_style: style,
                ..Default::default()
            };
            for src in [tall_plain, tall_radical, tall_circuit] {
                assert!(
                    LayoutVersion::for_document(src, &p) == LayoutVersion::Fine30,
                    "{style:?}: {src}"
                );
                assert_eq!(
                    document_key(src, &p),
                    legacy_key(src, &p, "panache-fine-30"),
                    "{style:?} math-loose-7/key mismatch for {src}"
                );
            }
            for non_tall in [
                "f(x)=(x+1)²",
                "|x|+||y||",
                "(当 x = 1/2 时成立)",
                "(see section 1/2 for details)",
            ] {
                assert!(
                    LayoutVersion::for_document(non_tall, &p) != LayoutVersion::Fine30,
                    "{style:?} should not select Fine30 for {non_tall}"
                );
            }
        }

        // Combined with Fine22/Fine26/Fine29 features stays on Fine30.
        let combined = "((a)/(p)) + ⇌ + ∇ + ∯";
        assert!(
            LayoutVersion::for_document(combined, &Parameters::default()) == LayoutVersion::Fine30
        );

        // Verify saved draft replay for Fine2-Fine29.
        let mut neat = Parameters {
            fine_edit: true,
            math_writing_style: MathWritingStyle::Neat,
            ..Default::default()
        };
        for version in [
            2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29,
        ] {
            let key = legacy_key(tall_plain, &neat, &format!("panache-fine-{version}"));
            neat.fine_edits = Some(Adjustments {
                key: key.clone(),
                glyphs: vec![],
            });
            assert_eq!(document_key(tall_plain, &neat), key, "Neat Fine{version}");
        }
        // Fine14 is only in Neat lookup when the document contains a radical.
        let fine14_key = legacy_key(tall_radical, &neat, "panache-fine-14");
        neat.fine_edits = Some(Adjustments {
            key: fine14_key.clone(),
            glyphs: vec![],
        });
        assert_eq!(
            document_key(tall_radical, &neat),
            fine14_key,
            "Neat Fine14 radical replay"
        );

        let mut loose = Parameters {
            fine_edit: true,
            math_writing_style: MathWritingStyle::Loose,
            ..Default::default()
        };
        for version in [
            11, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29,
        ] {
            let key = legacy_key(tall_plain, &loose, &format!("panache-fine-{version}"));
            loose.fine_edits = Some(Adjustments {
                key: key.clone(),
                glyphs: vec![],
            });
            assert_eq!(document_key(tall_plain, &loose), key, "Loose Fine{version}");
        }
    }

    #[test]
    fn review_regressions_vertical_bars_operators_structures_and_linear_bounds() {
        // Must-fix #1: trailing ||y|| or ||v|| must not steal opening bar from ||x|-(1)/(n)|.
        for src in ["||x|-(1)/(n)| + ||y||", "||x|-(1)/(n)|, ||v||=1"] {
            let nodes = text::parse(src);
            let spans = top_level_tall_spans(&nodes);
            assert_eq!(spans.len(), 1, "{src}: {spans:?}");
            assert_eq!(spans[0].left, DelimSide::Bar, "{src}");
            assert_eq!(spans[0].right, DelimSide::Bar, "{src}");
            assert_eq!(spans[0].open_start, 0, "{src}");
            assert_eq!(spans[0].close_start, 6, "{src}");
        }
        let two_bars = text::parse("||x| + |y||");
        assert_eq!(top_level_tall_spans(&two_bars).len(), 0);
        let nested_abs_outer = text::parse("||(a)/(b)| + |y||");
        let n_spans = top_level_tall_spans(&nested_abs_outer);
        assert_eq!(n_spans.len(), 1, "{n_spans:?}");
        assert_eq!(n_spans[0].left, DelimSide::Bar);
        assert_eq!(n_spans[0].open_start, 0);

        // Symmetric norm_bars cleanup prevents crossed spans from stalling span_idx.
        let crossed_norm = text::parse("|‖(a)/(b)|‖ + ((c)/(d))");
        let cn_spans = top_level_tall_spans(&crossed_norm);
        assert_eq!(cn_spans.len(), 2, "{cn_spans:?}");
        assert_eq!(cn_spans[0].left, DelimSide::Bar);
        assert_eq!(cn_spans[0].open_start, 0);
        assert_eq!(cn_spans[0].close_start, 3);
        assert_eq!(cn_spans[1].left, DelimSide::Paren);
        assert!(cn_spans[1].open_start >= cn_spans[0].close_start + cn_spans[0].close_len);

        // Should-fix #3: scalar/expression prefixes before ||...|| and ‖...‖.
        for src in [
            "k||(a)/(b)||",
            "c‖(a)/(b)‖",
            "∇||(a)/(b)||",
            "(x)||(a)/(b)||",
            "‖|x|-(1)/(n)‖",
        ] {
            let nodes = text::parse(src);
            let spans = top_level_tall_spans(&nodes);
            assert_eq!(spans.len(), 1, "{src}: {spans:?}");
            assert_eq!(spans[0].left, DelimSide::DoubleBar, "{src}: {spans:?}");
            assert_eq!(spans[0].right, DelimSide::DoubleBar, "{src}: {spans:?}");
        }

        // Should-fix #4: extended binary/relation operators keep outer | open.
        let pm = text::parse("|a ± |b||");
        assert_eq!(top_level_tall_spans(&pm).len(), 0);
        let pm_tall = text::parse("|(a)/(b) ± |c||");
        let pm_spans = top_level_tall_spans(&pm_tall);
        assert_eq!(pm_spans.len(), 1, "{pm_spans:?}");
        assert_eq!(pm_spans[0].left, DelimSide::Bar);
        assert_eq!(pm_spans[0].open_start, 0);
        assert_eq!(pm_spans[0].close_start, pm_tall.len() - 1);

        let mod_bar = text::parse("{(x)/(y)|x≡|y|}");
        let mod_spans = top_level_tall_spans(&mod_bar);
        assert_eq!(mod_spans.len(), 1, "{mod_spans:?}");
        assert_eq!(mod_spans[0].left, DelimSide::Brace);
        assert_eq!(mod_spans[0].middle_bars.len(), 1, "{mod_spans:?}");

        let cond_abs = text::parse("{(x)/(y) | |x| > 0}");
        let cond_spans = top_level_tall_spans(&cond_abs);
        assert_eq!(cond_spans.len(), 1, "{cond_spans:?}");
        assert_eq!(cond_spans[0].middle_bars.len(), 1, "{cond_spans:?}");

        // Double brackets & double angles.
        for (src, side) in [
            ("〚(a)/(b)〛", DelimSide::DoubleBracket),
            ("⟪(u)/(v),w⟫", DelimSide::DoubleAngle),
        ] {
            let nodes = text::parse(src);
            let spans = top_level_tall_spans(&nodes);
            assert_eq!(spans.len(), 1, "{src}: {spans:?}");
            assert_eq!(spans[0].left, side);
            assert_eq!(spans[0].right, side);
        }

        // Stack, Boxed, Arrow (annotated), and multi-row matrix inside delimiters.
        for src in [
            "(⟦ stack: A ; above=n ; below=i ⟧)",
            "[⟦ box: x+1 ⟧]",
            "(A⟦ arrow: -> ; above=f ; below=g ⟧B)",
            "(⟦ bmatrix: 1  2 ; 3  4 ⟧)",
        ] {
            let nodes = text::parse(src);
            let spans = top_level_tall_spans(&nodes);
            assert_eq!(spans.len(), 1, "{src}: {spans:?}");
        }

        // Unclosed, newline boundary, and oversized (> MAX_SPAN_NODES) expressions.
        assert!(top_level_tall_spans(&text::parse("((a)/(b)")).is_empty());
        assert!(top_level_tall_spans(&text::parse("(\n(a)/(b))")).is_empty());
        let oversized = format!("({}(a)/(b))", "x+".repeat(MAX_SPAN_NODES));
        assert!(top_level_tall_spans(&text::parse(&oversized)).is_empty());

        // Crossed brackets `{ (a)/(b) } )` still keep brace span clean.
        let crossed = text::parse("{ (a)/(b) } )");
        let crossed_spans = top_level_tall_spans(&crossed);
        assert_eq!(crossed_spans.len(), 1, "{crossed_spans:?}");
        assert_eq!(crossed_spans[0].left, DelimSide::Brace);

        // Must-fix #2: mismatched stacks and deeply nested prose wrappers stay fast & linear.
        let mismatched = format!("{}{}", "(".repeat(2000), "}".repeat(2000));
        assert!(top_level_tall_spans(&text::parse(&mismatched)).is_empty());
        let nested_prose = format!("{}((a)/(b)){}", "(当 ".repeat(200), ")".repeat(200));
        let nested_spans = top_level_tall_spans(&text::parse(&nested_prose));
        assert_eq!(nested_spans.len(), 1, "{nested_spans:?}");
        assert_eq!(nested_spans[0].left, DelimSide::Paren);

        // Should-fix #7: homework cluster_len ignores '(' inside an embedded TallSpan unit
        // even when the outer '(' was not merged (e.g. due to a single CJK char).
        let outer = text::parse("(中 ((b)/(c)) d)");
        let hw = homework::units_with_delimiters(&outer, true);
        assert_eq!(hw.len(), 1, "outer paren should match closing ')': {hw:?}");

        // Fine30 combines with Fine23/Fine24/Fine27 circuit editions.
        let p = Parameters::default();
        for circuit in [
            r"\begin{circuitikz}\draw (0,0) to[voltmeter] (2,0);\end{circuitikz}",
            r"\begin{circuitikz}[flowchart]\draw (0,0) node[ellipse]{Start};\end{circuitikz}",
            r"\begin{circuitikz}\draw[domain=-1:1] plot (\x,{\x^2});\end{circuitikz}",
        ] {
            let mixed = format!("{circuit}\n((a)/(p))");
            assert!(
                LayoutVersion::for_document(&mixed, &p) == LayoutVersion::Fine30,
                "{mixed}"
            );
        }
    }
}
