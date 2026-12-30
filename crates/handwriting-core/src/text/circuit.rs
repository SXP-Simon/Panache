//! 2026-10-22：有界 CircuiTikZ 子集；未知语法整块保留，绝不猜测电路连接。
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point(pub f32, pub f32);
#[derive(Debug, Clone, PartialEq)]
pub struct Label {
    pub text: String,
    pub side: f32,
    pub kind: char,
    pub direction: f32,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DashStyle {
    #[default]
    Solid,
    Dashed,
    DenselyDashed,
}
impl DashStyle {
    pub fn is_dashed(self) -> bool {
        !matches!(self, Self::Solid)
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct Segment {
    pub start: Point,
    pub end: Point,
    pub kind: String,
    pub labels: Vec<Label>,
    pub marks: (char, char),
    pub end_arrow: bool,
    pub dash: DashStyle,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Decoration {
    pub point: Point,
    pub kind: String,
    pub text: String,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Circuit {
    pub american: bool,
    pub flowchart: bool,
    pub extended_nodes: bool,
    pub positioned_nodes: bool,
    pub segments: Vec<Segment>,
    pub decorations: Vec<Decoration>,
    pub plots: Vec<Vec<Point>>,
    pub plot_dashes: Vec<DashStyle>,
    // Indices of measured polylines. Unlike samples of a continuous curve,
    // each supplied point is an anchor the pen must pass through.
    pub(crate) coordinate_plots: Vec<usize>,
    pub(crate) elementary_plots: bool,
}

pub const BEGIN: &str = "\\begin{circuitikz}";
pub const END: &str = "\\end{circuitikz}";
mod labels;
mod options;
mod plot;
use options::{Component, split_options};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum LabelSyntax {
    Legacy,
    ExtendedUnits,
    UprightUnits,
    Meters,
    Ellipse,
    Plots,
    Combined,
    ExtendedCircuit,
}

enum Route {
    Direct,
    VerticalFirst,
    HorizontalFirst,
}

struct Parser<'a> {
    source: &'a str,
    at: usize,
    names: HashMap<String, Point>,
    circuit: Circuit,
    current: Point,
    relative: Point,
    rp: bool,
    domain_plots: usize,
    label_syntax: LabelSyntax,
}
impl<'a> Parser<'a> {
    fn space(&mut self) {
        loop {
            let before = self.at;
            while self.source[self.at..].starts_with(char::is_whitespace) {
                self.at += self.source[self.at..].chars().next().unwrap().len_utf8();
            }
            if self.source[self.at..].starts_with('%') {
                self.at += self.source[self.at..]
                    .find('\n')
                    .unwrap_or(self.source.len() - self.at);
            }
            if self.at == before {
                break;
            }
        }
    }
    fn eat(&mut self, s: &str) -> bool {
        self.space();
        if self.source[self.at..].starts_with(s) {
            self.at += s.len();
            true
        } else {
            false
        }
    }
    fn group(&mut self, open: char, close: char) -> Option<String> {
        self.space();
        if !self.source[self.at..].starts_with(open) {
            return None;
        }
        self.at += open.len_utf8();
        let start = self.at;
        let mut depth = 1;
        let mut escaped = false;
        while self.at < self.source.len() {
            let c = self.source[self.at..].chars().next()?;
            self.at += c.len_utf8();
            if escaped {
                escaped = false;
                continue;
            }
            if c == '\\' {
                escaped = true;
                continue;
            }
            if c == open {
                depth += 1;
            }
            if c == close {
                depth -= 1;
                if depth == 0 {
                    return Some(self.source[start..self.at - c.len_utf8()].to_owned());
                }
            }
            if depth > 16 {
                return None;
            }
        }
        None
    }
    fn point(&mut self) -> Option<Point> {
        self.space();
        let relative = if self.eat("++") {
            2
        } else if self.eat("+") {
            1
        } else {
            0
        };
        let raw = self.group('(', ')')?;
        let mut p = if let Some((x, y)) = raw.split_once(',') {
            let x = x.trim().parse::<f32>().ok()?;
            let y = y.trim().parse::<f32>().ok()?;
            if !x.is_finite() || !y.is_finite() || x.abs() > 1000. || y.abs() > 1000. {
                return None;
            }
            Point(x, y)
        } else {
            if relative != 0 {
                return None;
            }
            *self.names.get(raw.trim())?
        };
        if relative > 0 {
            p = Point(p.0 + self.relative.0, p.1 + self.relative.1);
        }
        if p.0.abs() > 1000. || p.1.abs() > 1000. {
            return None;
        }
        if relative != 1 {
            self.relative = p;
        }
        Some(p)
    }
    fn node_name(&mut self) -> Option<String> {
        let name = self.group('(', ')')?;
        let name = name.trim();
        if name.is_empty()
            || name.len() > 64
            || !name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
        {
            return None;
        }
        Some(name.to_owned())
    }
    fn push_decoration(
        &mut self,
        options: &str,
        text: &str,
        default_point: Point,
        path_midpoint: Option<Point>,
        name: Option<String>,
    ) -> Option<()> {
        let options = split_options(options)?;
        const ANCHORS: &[&str] = &[
            "above",
            "below",
            "left",
            "right",
            "above left",
            "above right",
            "below left",
            "below right",
        ];
        let (point, kind, is_midway) = match options.as_slice() {
            ["midway"] => (path_midpoint?, "", true),
            ["midway", anchor] | [anchor, "midway"] if ANCHORS.contains(anchor) => {
                (path_midpoint?, *anchor, true)
            }
            ["ellipse"]
                if self.circuit.flowchart
                    && matches!(
                        self.label_syntax,
                        LabelSyntax::Ellipse | LabelSyntax::Combined | LabelSyntax::ExtendedCircuit
                    ) =>
            {
                (default_point, "ellipse", false)
            }
            [kind]
                if ANCHORS.contains(kind)
                    || (self.circuit.flowchart
                        && matches!(*kind, "circle" | "rectangle" | "diamond"))
                    || matches!(*kind, "" | "ground" | "rground" | "circ" | "ocirc") =>
            {
                (default_point, *kind, false)
            }
            _ => return None,
        };
        if let Some(node_name) = name {
            if is_midway || self.names.len() >= 128 || self.names.insert(node_name, point).is_some()
            {
                return None;
            }
            self.circuit.extended_nodes = true;
        }
        if text.chars().count() > 256
            || (matches!(kind, "ground" | "rground" | "circ" | "ocirc") && !text.is_empty())
        {
            return None;
        }
        if self.circuit.decorations.len() >= 128 {
            return None;
        }
        self.circuit.decorations.push(Decoration {
            point,
            kind: kind.to_owned(),
            text: if text.is_empty() {
                String::new()
            } else {
                labels::normalize(text, self.label_syntax)?
            },
        });
        Some(())
    }
    fn node(&mut self, path_midpoint: Option<Point>) -> Option<()> {
        let mut options = None;
        let mut name = None;
        loop {
            self.space();
            let rest = &self.source[self.at..];
            if rest.starts_with('[') && options.is_none() {
                options = Some(self.group('[', ']')?);
            } else if self.label_syntax == LabelSyntax::ExtendedCircuit
                && rest.starts_with('(')
                && name.is_none()
            {
                name = Some(self.node_name()?);
            } else {
                break;
            }
        }
        let text = self.group('{', '}')?;
        self.push_decoration(
            options.as_deref().unwrap_or(""),
            &text,
            self.current,
            path_midpoint,
            name,
        )
    }
    fn standalone_node(&mut self) -> Option<()> {
        let mut options = None;
        let mut name = None;
        let mut point = None;
        loop {
            self.space();
            if self.eat("at") {
                if point.is_some() {
                    return None;
                }
                point = Some(self.point()?);
                continue;
            }
            let rest = &self.source[self.at..];
            if rest.starts_with('[') && options.is_none() {
                options = Some(self.group('[', ']')?);
            } else if rest.starts_with('(') && name.is_none() {
                name = Some(self.node_name()?);
            } else {
                break;
            }
        }
        let point = point?;
        let text = self.group('{', '}')?;
        if !self.eat(";") {
            return None;
        }
        self.push_decoration(options.as_deref().unwrap_or(""), &text, point, None, name)?;
        self.circuit.extended_nodes = true;
        self.circuit.positioned_nodes = true;
        Some(())
    }
    fn segment(&mut self, component: Component, end: Point) -> Option<()> {
        if self.circuit.segments.len() >= 128 || end == self.current {
            return None;
        }
        self.circuit.segments.push(Segment {
            start: self.current,
            end,
            kind: component.kind.into(),
            labels: component.labels,
            marks: component.marks,
            end_arrow: false,
            dash: DashStyle::Solid,
        });
        self.current = end;
        Some(())
    }
    fn path(&mut self) -> Option<()> {
        let start = self.circuit.segments.len();
        let mut end_arrow = false;
        let mut dash = DashStyle::Solid;
        if self.source[self.at..].trim_start().starts_with('[') {
            let styles = self.group('[', ']')?;
            let allow_elementary = self.label_syntax == LabelSyntax::ExtendedCircuit;
            if allow_elementary {
                let options = split_options(&styles)?;
                let mut domain = None;
                let mut plot_dash = DashStyle::Solid;
                for style in &options {
                    if let Some(d) = style.strip_prefix("domain=") {
                        if domain.replace(d).is_some() {
                            return None;
                        }
                    } else if *style == "dashed" {
                        plot_dash = DashStyle::Dashed;
                    } else if *style == "densely dashed" {
                        plot_dash = DashStyle::DenselyDashed;
                    } else if matches!(*style, "thin" | "semithick" | "thick") {
                    } else if *style == "->" {
                        end_arrow = true;
                    } else {
                        return None;
                    }
                }
                if let Some(domain) = domain {
                    if end_arrow
                        || self.circuit.flowchart
                        || self.domain_plots >= 8
                        || self.circuit.plots.len() >= 16
                        || !self.eat("plot")
                    {
                        return None;
                    }
                    let coordinates = self.group('(', ')')?;
                    let (points, is_elementary) = plot::sample(domain, &coordinates)?;
                    self.circuit.plots.push(points);
                    self.circuit.plot_dashes.push(plot_dash);
                    self.domain_plots += 1;
                    if is_elementary || plot_dash.is_dashed() || options.len() > 1 {
                        self.circuit.elementary_plots = true;
                    }
                    return self.eat(";").then_some(());
                }
                dash = plot_dash;
            } else if let Some(domain) = styles.trim().strip_prefix("domain=") {
                if !matches!(
                    self.label_syntax,
                    LabelSyntax::Plots | LabelSyntax::Combined
                ) || self.circuit.flowchart
                    || self.circuit.plots.len() >= 8
                    || !self.eat("plot")
                {
                    return None;
                }
                let coordinates = self.group('(', ')')?;
                self.circuit
                    .plots
                    .push(plot::sample_quadratic(domain, &coordinates)?);
                self.circuit.plot_dashes.push(DashStyle::Solid);
                return self.eat(";").then_some(());
            } else {
                for style in split_options(&styles)? {
                    match style {
                        "->" => end_arrow = true,
                        "thin" | "semithick" | "thick" => {}
                        _ => return None,
                    }
                }
            }
        }
        if self.eat("plot") {
            if self.label_syntax != LabelSyntax::ExtendedCircuit
                || self.circuit.flowchart
                || end_arrow
                || dash.is_dashed()
                || self.circuit.plots.len() >= 16
                || !self.eat("coordinates")
            {
                return None;
            }
            let body = self.group('{', '}')?;
            let points = plot::coordinates(&body)?;
            self.circuit.coordinate_plots.push(self.circuit.plots.len());
            self.circuit.plots.push(points);
            self.circuit.plot_dashes.push(DashStyle::Solid);
            return self.eat(";").then_some(());
        }
        self.current = self.point()?;
        let first = self.current;
        let mut path_midpoint = None;
        loop {
            self.space();
            if self.eat(";") {
                if dash.is_dashed() {
                    let drawn = &mut self.circuit.segments[start..];
                    if drawn.is_empty() || drawn.iter().any(|s| s.kind != "short") {
                        return None;
                    }
                    for segment in drawn {
                        segment.dash = dash;
                    }
                }
                if end_arrow {
                    let last = self.circuit.segments[start..].last_mut()?;
                    if last.kind != "short" {
                        return None;
                    }
                    last.end_arrow = true;
                }
                return Some(());
            }
            if self.eat("node") {
                self.node(path_midpoint)?;
                continue;
            }
            if self.label_syntax == LabelSyntax::ExtendedCircuit && !self.circuit.flowchart {
                if self.eat("rectangle") {
                    if end_arrow || self.circuit.segments.len() + 4 > 128 {
                        return None;
                    }
                    let start_pt = self.current;
                    let end = self.point()?;
                    if (end.0 - start_pt.0).abs() <= 1e-4 || (end.1 - start_pt.1).abs() <= 1e-4 {
                        return None;
                    }
                    let corners = [
                        Point(end.0, start_pt.1),
                        end,
                        Point(start_pt.0, end.1),
                        start_pt,
                    ];
                    for corner in corners {
                        self.segment(Component::wire(), corner)?;
                    }
                    self.current = end;
                    path_midpoint = None;
                    continue;
                }
                if self.eat("circle") {
                    if end_arrow || dash.is_dashed() || self.circuit.plots.len() >= 16 {
                        return None;
                    }
                    self.space();
                    let raw_radius = if self.source[self.at..].starts_with('[') {
                        let options = self.group('[', ']')?;
                        let items = split_options(&options)?;
                        let [item] = items.as_slice() else {
                            return None;
                        };
                        let (key, value) = item.split_once('=')?;
                        if key.trim() != "radius" {
                            return None;
                        }
                        value.trim().to_owned()
                    } else {
                        self.group('(', ')')?
                    };
                    let radius = plot::decimal(raw_radius.trim())?;
                    self.circuit.plots.push(plot::circle(self.current, radius)?);
                    self.circuit.plot_dashes.push(DashStyle::Solid);
                    path_midpoint = None;
                    continue;
                }
            }
            let (component, route) = if self.eat("--") {
                (Component::wire(), Route::Direct)
            } else if self.eat("|-") {
                (Component::wire(), Route::VerticalFirst)
            } else if self.eat("-|") {
                (Component::wire(), Route::HorizontalFirst)
            } else if self.eat("to") {
                let options = self.group('[', ']')?;
                (
                    Component::parse(&options, self.rp, self.label_syntax)?,
                    Route::Direct,
                )
            } else {
                return None;
            };
            let end = if self.eat("cycle") {
                first
            } else {
                self.point()?
            };
            let middle = match route {
                Route::Direct => None,
                Route::VerticalFirst => Some(Point(self.current.0, end.1)),
                Route::HorizontalFirst => Some(Point(end.0, self.current.1)),
            };
            let allow_component_midway = self.label_syntax == LabelSyntax::ExtendedCircuit;
            path_midpoint = (allow_component_midway || component.kind == "short").then(|| {
                middle.unwrap_or(Point(
                    (self.current.0 + end.0) / 2.,
                    (self.current.1 + end.1) / 2.,
                ))
            });
            if let Some(point) = middle
                && point != self.current
            {
                self.segment(Component::wire(), point)?;
            }
            if self.current != end {
                self.segment(component, end)?;
            } else if middle.is_none() {
                return None;
            }
        }
    }
}
pub fn parse(source: &str) -> Option<Circuit> {
    parse_with_label_syntax(source, LabelSyntax::ExtendedCircuit)
}

pub(super) fn parse_with_label_syntax(source: &str, label_syntax: LabelSyntax) -> Option<Circuit> {
    if source.len() > 32768 {
        return None;
    }
    let body = source.strip_prefix(BEGIN)?.strip_suffix(END)?;
    let mut p = Parser {
        source: body,
        at: 0,
        names: HashMap::new(),
        circuit: Circuit {
            american: false,
            flowchart: false,
            extended_nodes: false,
            positioned_nodes: false,
            segments: Vec::new(),
            decorations: Vec::new(),
            plots: Vec::new(),
            plot_dashes: Vec::new(),
            coordinate_plots: Vec::new(),
            elementary_plots: false,
        },
        current: Point(0., 0.),
        relative: Point(0., 0.),
        rp: false,
        domain_plots: 0,
        label_syntax,
    };
    p.space();
    if p.source[p.at..].starts_with('[') {
        let options = p.group('[', ']')?;
        for option in split_options(&options)? {
            match option {
                "flowchart" => p.circuit.flowchart = true,
                "american" | "american resistors" => p.circuit.american = true,
                "RPvoltages" | "voltage dir=RP" => p.rp = true,
                "thin" | "semithick" | "thick" => (),
                "european" | "european resistors" => p.circuit.american = false,
                _ => return None,
            }
        }
    }
    loop {
        p.space();
        if p.at == body.len() {
            break;
        }
        if p.eat("\\coordinate") {
            let name = p.group('(', ')')?;
            if name.is_empty() || name.len() > 64 || p.names.len() >= 128 || !p.eat("at") {
                return None;
            }
            let point = p.point()?;
            if !p.eat(";") || p.names.insert(name, point).is_some() {
                return None;
            }
        } else if p.eat("\\draw") {
            p.path()?;
        } else if label_syntax == LabelSyntax::ExtendedCircuit && p.eat("\\node") {
            p.standalone_node()?;
        } else {
            return None;
        }
    }
    if p.circuit.segments.is_empty()
        && p.circuit.plots.is_empty()
        && (!p.circuit.flowchart || p.circuit.decorations.is_empty())
    {
        None
    } else {
        Some(p.circuit)
    }
}
/// Circuits are extracted before line/image parsing. Fenced examples stay literal.
fn environment_end(source: &str, start: usize) -> usize {
    let mut at = start + BEGIN.len();
    let mut depth = 1usize;
    while at < source.len() {
        if source[at..].starts_with('%')
            && source[..at]
                .bytes()
                .rev()
                .take_while(|c| *c == b'\\')
                .count()
                % 2
                == 0
        {
            at += source[at..].find('\n').unwrap_or(source.len() - at);
            continue;
        }
        if source[at..].starts_with(BEGIN) {
            depth += 1;
            at += BEGIN.len();
            continue;
        }
        if source[at..].starts_with(END) {
            depth -= 1;
            at += END.len();
            if depth == 0 {
                return at;
            }
            continue;
        }
        at += source[at..].chars().next().unwrap().len_utf8();
    }
    source.len()
}
pub(super) fn environment_spans(source: &str) -> Vec<(usize, usize)> {
    if !source.contains(BEGIN) {
        return Vec::new();
    }
    let mut spans = Vec::new();
    let mut at = 0;
    let mut fence: Option<(char, usize)> = None;
    while at < source.len() {
        let end = source[at..].find('\n').map_or(source.len(), |n| at + n + 1);
        let line = &source[at..end];
        let trim = line.trim();
        let mark = trim
            .chars()
            .next()
            .filter(|c| "`~".contains(*c))
            .map(|c| (c, trim.chars().take_while(|x| *x == c).count()))
            .filter(|x| x.1 >= 3);
        if let Some(open) = fence {
            if mark.is_some_and(|close| close.0 == open.0 && close.1 >= open.1) {
                fence = None;
            }
            at = end;
            continue;
        }
        if mark.is_some() {
            fence = mark;
            at = end;
            continue;
        }
        if let Some(offset) = line.find(BEGIN) {
            let start = at + offset;
            let close = environment_end(source, start);
            spans.push((start, close));
            at = close;
        } else {
            at = end;
        }
    }
    spans
}
pub(super) fn document(
    source: &str,
    label_syntax: LabelSyntax,
    slash_scripts: super::SlashScripts,
    root_syntax: super::RootSyntax,
    eval_syntax: super::EvalSyntax,
    binom_syntax: super::BinomSyntax,
    cancel_syntax: super::CancelSyntax,
) -> Option<Vec<super::Node>> {
    let spans = environment_spans(source);
    if spans.is_empty() {
        return None;
    }
    let mut nodes = Vec::new();
    let mut previous = 0;
    // Historical fragment recursion enabled the extended unit grammar even
    // when the outer document replayed the legacy grammar.
    let recursive_syntax = match label_syntax {
        LabelSyntax::Legacy => LabelSyntax::ExtendedUnits,
        syntax => syntax,
    };
    for (start, end) in spans {
        nodes.extend(super::parse_with_circuit_labels(
            &source[previous..start],
            recursive_syntax,
            slash_scripts,
            root_syntax,
            eval_syntax,
            binom_syntax,
            cancel_syntax,
        ));
        if let Some(circuit) = parse_with_label_syntax(&source[start..end], label_syntax) {
            nodes.push(super::Node::Circuit(circuit));
        } else {
            nodes.extend(source[start..end].chars().map(|c| {
                if c == '\n' {
                    super::Node::Newline
                } else {
                    super::Node::Char(c)
                }
            }));
        }
        previous = end;
    }
    nodes.extend(super::parse_with_circuit_labels(
        &source[previous..],
        recursive_syntax,
        slash_scripts,
        root_syntax,
        eval_syntax,
        binom_syntax,
        cancel_syntax,
    ));
    Some(nodes)
}
