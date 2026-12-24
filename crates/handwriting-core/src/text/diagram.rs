//! 交换图协议：客户端把 TikZ 源码解析为对象、态射与标签；此处只接受结构完整的图，其余整块保留原文。
use super::Node;
use serde::Deserialize;

const MAX_OBJECTS: usize = 128;
const MAX_ARROWS: usize = 128;
const MAX_LABELS: usize = 8;
const MAX_CELLS: f32 = 32.;

#[derive(Debug, Clone, PartialEq)]
pub struct Diagram {
    pub placement: Placement,
    pub objects: Vec<Object>,
    pub arrows: Vec<Morphism>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Placement {
    /// Objects sit in (row, column) cells. Gaps are in em, measured between cell
    /// borders, or between cell centers when `centers` is set.
    Grid {
        row_gap: f32,
        column_gap: f32,
        centers: bool,
    },
    /// Objects sit at explicit (x, y) points in em, with y pointing up.
    Plane,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Object {
    pub at: (f32, f32),
    pub body: Vec<Node>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Morphism {
    pub from: usize,
    pub to: usize,
    /// Departure angle in degrees, positive to the left of the direction of travel.
    pub bend: f32,
    /// Parallel displacement in em, positive to the left.
    pub shift: f32,
    pub line: Line,
    pub tail: Tail,
    pub head: Head,
    pub over: bool,
    pub labels: Vec<Label>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Label {
    pub body: Vec<Node>,
    /// Position along the visible shaft, from 0 at the tail to 1 at the head.
    pub at: f32,
    pub side: Side,
    pub sloped: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Line {
    #[default]
    Solid,
    Dashed,
    Dotted,
    Double,
    None,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Tail {
    #[default]
    None,
    Arrow,
    Feather,
    Bar,
    HookLeft,
    HookRight,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Head {
    None,
    #[default]
    Arrow,
    Two,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Side {
    #[default]
    Left,
    Right,
    Center,
    /// Fixed compass direction (x right, y up) instead of a side of the shaft.
    Toward(i8, i8),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Wire {
    grid: Option<(f32, f32)>,
    #[serde(default)]
    centers: bool,
    nodes: Vec<(f32, f32, String)>,
    edges: Vec<WireEdge>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireEdge {
    from: usize,
    to: usize,
    #[serde(default)]
    bend: f32,
    #[serde(default)]
    shift: f32,
    #[serde(default)]
    line: Line,
    #[serde(default)]
    tail: Tail,
    #[serde(default)]
    head: Head,
    #[serde(default)]
    over: bool,
    #[serde(default)]
    labels: Vec<WireLabel>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireLabel {
    text: String,
    #[serde(default = "midpoint")]
    at: f32,
    #[serde(default)]
    side: Side,
    #[serde(default)]
    sloped: bool,
}

fn midpoint() -> f32 {
    0.5
}

impl Diagram {
    /// Every formula written in the diagram: objects first, then arrow labels.
    pub fn formulas(&self) -> impl Iterator<Item = &Vec<Node>> {
        self.objects.iter().map(|object| &object.body).chain(
            self.arrows
                .iter()
                .flat_map(|arrow| &arrow.labels)
                .map(|label| &label.body),
        )
    }

    pub(crate) fn formulas_mut(&mut self) -> impl Iterator<Item = &mut Vec<Node>> {
        self.objects
            .iter_mut()
            .map(|object| &mut object.body)
            .chain(
                self.arrows
                    .iter_mut()
                    .flat_map(|arrow| &mut arrow.labels)
                    .map(|label| &mut label.body),
            )
    }
}

/// Reads a drawing block. `formula` parses objects and labels like the text around it.
pub(super) fn parse(source: &[char], formula: impl Fn(&str) -> Vec<Node>) -> Option<Diagram> {
    let wire: Wire = serde_json::from_str(&source.iter().collect::<String>()).ok()?;
    let within = |value: f32, limit: f32| value.is_finite() && value.abs() <= limit;
    let placement = match wire.grid {
        Some((row_gap, column_gap)) => {
            if ![row_gap, column_gap]
                .into_iter()
                .all(|gap| within(gap, 40.) && gap >= 0.)
            {
                return None;
            }
            Placement::Grid {
                row_gap,
                column_gap,
                centers: wire.centers,
            }
        }
        None if wire.centers => return None,
        None => Placement::Plane,
    };
    if wire.nodes.is_empty() || wire.nodes.len() > MAX_OBJECTS || wire.edges.len() > MAX_ARROWS {
        return None;
    }
    let formula = |text: &str| (!text.chars().any(char::is_control)).then(|| formula(text));
    let mut objects: Vec<Object> = Vec::with_capacity(wire.nodes.len());
    for (a, b, text) in wire.nodes {
        let valid = match placement {
            Placement::Grid { .. } => [a, b]
                .into_iter()
                .all(|v| (0. ..MAX_CELLS).contains(&v) && v.fract() == 0.),
            Placement::Plane => within(a, 1000.) && within(b, 1000.),
        };
        // Two objects at one place cannot be told apart on paper.
        if !valid || objects.iter().any(|object| object.at == (a, b)) {
            return None;
        }
        objects.push(Object {
            at: (a, b),
            body: formula(&text)?,
        });
    }
    let mut arrows = Vec::with_capacity(wire.edges.len());
    for edge in wire.edges {
        if edge.from == edge.to
            || edge.from.max(edge.to) >= objects.len()
            || !within(edge.bend, 90.)
            || !within(edge.shift, 10.)
            || edge.labels.len() > MAX_LABELS
        {
            return None;
        }
        let mut labels = Vec::with_capacity(edge.labels.len());
        for label in edge.labels {
            let compass = match label.side {
                Side::Toward(x, y) => {
                    (x, y) != (0, 0) && (-1..=1).contains(&x) && (-1..=1).contains(&y)
                }
                _ => true,
            };
            if !compass || !(0. ..=1.).contains(&label.at) {
                return None;
            }
            labels.push(Label {
                body: formula(&label.text)?,
                at: label.at,
                side: label.side,
                sloped: label.sloped,
            });
        }
        arrows.push(Morphism {
            from: edge.from,
            to: edge.to,
            bend: edge.bend,
            shift: edge.shift,
            line: edge.line,
            tail: edge.tail,
            head: edge.head,
            over: edge.over,
            labels,
        });
    }
    Some(Diagram {
        placement,
        objects,
        arrows,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::{
        BinomSyntax, CancelSyntax, EvalSyntax, RootSyntax, SlashScripts, normalize, parse,
        parse_with_syntax,
    };

    fn diagram(json: &str) -> Option<Diagram> {
        match parse(&format!("⟦ diagram: {json} ⟧")).as_slice() {
            [Node::Diagram(diagram)] => Some(diagram.clone()),
            _ => None,
        }
    }

    #[test]
    fn grid_arrows_keep_their_ends_styles_and_formula_labels() {
        let d = diagram(
            r#"{"grid":[1.8,2.4],"nodes":[[0,0,"𝒜(U)"],[0,2,"B"],[1,1,"C"]],"edges":[
            {"from":0,"to":1,"bend":-35,"labels":[{"text":"⟨σ₁, σ₂⟩","side":"right"}]},
            {"from":0,"to":2,"line":"dashed","tail":"hook-left","head":"two","shift":0.2,
             "labels":[{"text":"x²/y","at":0.25,"side":{"toward":[1,-1]},"sloped":true}]}]}"#
                .replace('\n', "")
                .as_str(),
        )
        .unwrap();
        assert_eq!(d.objects[0].body, parse("𝒜(U)"));
        assert_eq!(d.objects[1].at, (0., 2.));
        let [curve, dashed] = d.arrows.as_slice() else {
            panic!()
        };
        assert_eq!((curve.from, curve.to, curve.bend), (0, 1, -35.));
        assert_eq!(curve.labels[0].body, parse("⟨σ₁, σ₂⟩"));
        assert_eq!(
            (curve.labels[0].at, curve.labels[0].side),
            (0.5, Side::Right)
        );
        assert_eq!(
            (dashed.line, dashed.tail, dashed.head, dashed.shift),
            (Line::Dashed, Tail::HookLeft, Head::Two, 0.2)
        );
        assert_eq!(dashed.labels[0].body, parse("x²/y"));
        assert_eq!(dashed.labels[0].side, Side::Toward(1, -1));
        assert!(dashed.labels[0].sloped);
        assert_eq!(d.formulas().count(), 5);
    }

    #[test]
    fn formulas_follow_the_syntax_edition_of_their_document() {
        let texts = [
            "⟦ root: x ; index=n+1 ⟧",
            "⟦ binom: n ; k ⟧",
            "⟦ eval: F(x) ; lower=a ; upper=b ⟧",
            "x³√(x)",
            "⟦ cancel: x ⟧",
        ];
        let [a, b, first, second, third] = texts;
        let source = format!(
            r#"⟦ diagram: {{"nodes":[[0,0,"{a}"],[3,0,"{b}"]],"edges":[{{"from":0,"to":1,"labels":[{{"text":"{first}"}},{{"text":"{second}"}},{{"text":"{third}"}}]}}]}} ⟧"#
        );
        type Edition = (RootSyntax, EvalSyntax, BinomSyntax, CancelSyntax);
        let read = |text: &str, (root, eval, binom, cancel): Edition| {
            parse_with_syntax(text, SlashScripts::Symmetric, root, eval, binom, cancel)
        };
        let general = (
            RootSyntax::General,
            EvalSyntax::General,
            BinomSyntax::General,
            CancelSyntax::General,
        );
        for edition in [
            general,
            (RootSyntax::Legacy, general.1, general.2, general.3),
            (general.0, EvalSyntax::Legacy, general.2, general.3),
            (general.0, general.1, BinomSyntax::Legacy, general.3),
            (general.0, general.1, general.2, CancelSyntax::Legacy),
        ] {
            let nodes = read(&source, edition);
            let [Node::Diagram(d)] = nodes.as_slice() else {
                panic!("{nodes:?}")
            };
            let formulas: Vec<_> = d.formulas().cloned().collect();
            assert_eq!(formulas, texts.map(|text| read(text, edition)));
            assert_eq!(
                formulas == texts.map(|text| read(text, general)),
                edition == general
            );
        }
    }

    #[test]
    fn incomplete_or_unknown_structures_stay_literal() {
        for json in [
            "",
            "{}",
            r#"{"nodes":[],"edges":[]}"#,
            r#"{"nodes":[[0,0,"A"]],"edges":[{"from":0,"to":1}]}"#,
            r#"{"nodes":[[0,0,"A"]],"edges":[{"from":0,"to":0}]}"#,
            r#"{"nodes":[[0,0,"A"],[0,0,"B"]],"edges":[]}"#,
            r#"{"grid":[1,1],"nodes":[[0,0.5,"A"]],"edges":[]}"#,
            r#"{"grid":[1,1],"nodes":[[0,32,"A"]],"edges":[]}"#,
            r#"{"grid":[-1,1],"nodes":[[0,0,"A"]],"edges":[]}"#,
            r#"{"centers":true,"nodes":[[0,0,"A"]],"edges":[]}"#,
            r#"{"nodes":[[0,0,"A"],[1,0,"B"]],"edges":[{"from":0,"to":1,"colour":"red"}]}"#,
            r#"{"nodes":[[0,0,"A"],[1,0,"B"]],"edges":[{"from":0,"to":1,"line":"wavy"}]}"#,
            r#"{"nodes":[[0,0,"A"],[1,0,"B"]],"edges":[{"from":0,"to":1,"bend":91}]}"#,
            r#"{"nodes":[[0,0,"A"],[1,0,"B"]],"edges":[{"from":0,"to":1,"labels":[{"text":"f","at":1.5}]}]}"#,
            r#"{"nodes":[[0,0,"A"],[1,0,"B"]],"edges":[{"from":0,"to":1,"labels":[{"text":"f","side":{"toward":[0,0]}}]}]}"#,
            r#"{"nodes":[[0,0,"A"],[1,0,"B"]],"edges":[{"from":0,"to":1,"labels":[{"text":"f","side":{"toward":[-128,0]}}]}]}"#,
            r#"{"nodes":[[0,0,"A"],[1,0,"B"]],"edges":[{"from":0,"to":1,"labels":[{"text":"f","side":{"toward":[0,-128]}}]}]}"#,
            r#"{"nodes":[[0,0,"a\u0007"]],"edges":[]}"#,
        ] {
            let source = format!("⟦ diagram: {json} ⟧");
            assert_eq!(
                parse(&source),
                source.chars().map(Node::Char).collect::<Vec<_>>(),
                "{json}"
            );
        }
    }

    #[test]
    fn labels_may_hold_closing_marks_and_survive_layout_normalization() {
        let source = r#"⟦ diagram: {"nodes":[[0,0,"a ⟧ \"b\" ; c  d"],[3,0,"x − y"]],"edges":[{"from":0,"to":1}]} ⟧"#;
        let nodes = parse(&normalize(source, true));
        let [Node::Diagram(d)] = nodes.as_slice() else {
            panic!("{nodes:?}")
        };
        assert_eq!(d.objects[0].body, parse("a ⟧ \"b\" ; c  d"));
        assert_eq!(d.objects[1].body, parse("x - y"));
    }
}
