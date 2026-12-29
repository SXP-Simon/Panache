//! Zero-dependency native compiler for `tikzcd` and explicit-coordinate `tikzpicture`.
//!
//! Mirrors Panache's client-side `tikz_diagram.dart` / `tikz_options.dart`
//! protocol and emits compact `⟦ diagram: {...} ⟧` blocks accepted by
//! `handwriting_core::text::diagram`. Any unsupported construct or budget
//! overflow returns `None` so the caller keeps the original TeX source verbatim.

const MAX_ITEMS: usize = 128;
const MAX_CELLS: usize = 32;
const MAX_LABELS: usize = 8;
const MAX_BLOCK_BYTES: usize = 15_000;
const MAX_ENV_DEPTH: usize = 64;
const MAX_GROUP_DEPTH: usize = 64;
const MAX_ENV_BYTES: usize = 256_000;

const ROW_GAPS: &[(&str, f64)] = &[
    ("tiny", 0.45),
    ("small", 0.9),
    ("scriptsize", 1.35),
    ("normal", 1.8),
    ("large", 2.7),
    ("huge", 3.6),
];

const COLUMN_GAPS: &[(&str, f64)] = &[
    ("tiny", 0.6),
    ("small", 1.2),
    ("scriptsize", 1.8),
    ("normal", 2.4),
    ("large", 3.6),
    ("huge", 4.8),
];

const EM_PER_UNIT: &[(&str, f64)] = &[
    ("em", 1.0),
    ("ex", 0.4306),
    ("pt", 0.1),
    ("bp", 0.10037),
    ("pc", 1.2),
    ("mm", 0.28453),
    ("cm", 2.84528),
    ("in", 7.227),
];

const SHORTHANDS: &[(&str, &str)] = &[
    (r"\rar", "r"),
    (r"\lar", "l"),
    (r"\dar", "d"),
    (r"\uar", "u"),
    (r"\drar", "dr"),
    (r"\dlar", "dl"),
    (r"\urar", "ur"),
    (r"\ular", "ul"),
];

const POSITIONS: &[(&str, f64)] = &[
    ("at start", 0.0),
    ("very near start", 0.125),
    ("near start", 0.25),
    ("midway", 0.5),
    ("near end", 0.75),
    ("very near end", 0.875),
    ("at end", 1.0),
];

const COMPASS: &[(&str, (i8, i8))] = &[
    ("above", (0, 1)),
    ("below", (0, -1)),
    ("left", (-1, 0)),
    ("right", (1, 0)),
    ("above left", (-1, 1)),
    ("above right", (1, 1)),
    ("below left", (-1, -1)),
    ("below right", (1, -1)),
];

const SPACING_KEYS: &[&str] = &["inner sep", "outer sep"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Line {
    Solid,
    Dashed,
    Dotted,
    Double,
}

impl Line {
    fn as_str(self) -> &'static str {
        match self {
            Self::Solid => "solid",
            Self::Dashed => "dashed",
            Self::Dotted => "dotted",
            Self::Double => "double",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tail {
    None,
    Arrow,
    Feather,
    Bar,
    HookLeft,
    HookRight,
}

impl Tail {
    fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Arrow => "arrow",
            Self::Feather => "feather",
            Self::Bar => "bar",
            Self::HookLeft => "hook-left",
            Self::HookRight => "hook-right",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Head {
    None,
    Arrow,
    Two,
}

impl Head {
    fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Arrow => "arrow",
            Self::Two => "two",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Left,
    Right,
    Center,
    Toward(i8, i8),
}

#[derive(Clone, Debug)]
struct TikzOption {
    key: String,
    value: Option<String>,
    label: Option<String>,
    options: Vec<TikzOption>,
}

impl TikzOption {
    fn plain(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            value: None,
            label: None,
            options: Vec::new(),
        }
    }

    fn parse(source: &str) -> Option<Vec<Self>> {
        let mut out = Vec::new();
        for raw in split_outside(source, ',')? {
            let entry = raw.trim();
            if !entry.is_empty() {
                out.push(Self::parse_entry(entry)?);
            }
        }
        Some(out)
    }

    fn parse_entry(entry: &str) -> Option<Self> {
        if entry.starts_with('"') {
            let end = tikz_group_end(entry, 0)?;
            let mut rest = entry[end..].trim();
            let swap = if let Some(after) = rest.strip_prefix('\'') {
                rest = after;
                true
            } else {
                false
            };
            let mut options = Vec::new();
            if swap {
                options.push(Self::plain("swap"));
            }
            options.extend(Self::parse(unbraced(rest)?)?);
            return Some(Self {
                key: "\"".to_owned(),
                value: None,
                label: Some(entry[1..end - 1].to_owned()),
                options,
            });
        }
        let parts = split_outside(entry, '=')?;
        let key = collapse_ascii_ws(parts[0].trim());
        let value = if parts.len() == 1 {
            None
        } else {
            let rhs = &entry[parts[0].len() + 1..];
            Some(unbraced(rhs)?.to_owned())
        };
        Some(Self {
            key,
            value,
            label: None,
            options: Vec::new(),
        })
    }

    fn flag(&self) -> Option<()> {
        self.value.is_none().then_some(())
    }

    fn number(&self) -> Option<f64> {
        let s = self.value.as_deref()?.trim();
        let v: f64 = s.parse().ok()?;
        v.is_finite().then_some(v)
    }
}

#[derive(Clone, Debug)]
struct TikzLabel {
    source: String,
    side: Side,
    at: f64,
    sloped: bool,
    placed: bool,
}

impl TikzLabel {
    fn new(source: String, side: Side) -> Self {
        Self {
            source,
            side,
            at: 0.5,
            sloped: false,
            placed: false,
        }
    }

    fn accept(&mut self, option: &TikzOption) -> Option<bool> {
        let key = option.key.as_str();
        if key == "pos" {
            let at = option.number()?;
            if !(0.0..=1.0).contains(&at) {
                return None;
            }
            self.at = at;
            self.placed = true;
            return Some(true);
        }
        if key == "anchor" && option.value.as_deref() == Some("center") {
            self.side = Side::Center;
            return Some(true);
        }
        if key == "fill" && option.value.as_deref() == Some("white") {
            return Some(true);
        }
        if key == "auto"
            && let Some(val) = option.value.as_deref()
        {
            return match val {
                "left" => {
                    self.side = Side::Left;
                    Some(true)
                }
                "right" => {
                    self.side = Side::Right;
                    Some(true)
                }
                _ => Some(false),
            };
        }
        if SPACING_KEYS.contains(&key) {
            return Some(true);
        }
        if let Some(&(_, pos)) = POSITIONS.iter().find(|&&(k, _)| k == key) {
            self.at = pos;
            self.placed = true;
        } else if let Some(&(_, dir)) = COMPASS.iter().find(|&&(k, _)| k == key) {
            self.side = Side::Toward(dir.0, dir.1);
        } else if key == "description" {
            self.side = Side::Center;
        } else if key == "sloped" {
            self.sloped = true;
        } else if key == "auto" {
            self.side = Side::Left;
        } else if key == "swap" {
            self.side = match self.side {
                Side::Left => Side::Right,
                Side::Right => Side::Left,
                other => other,
            };
        } else {
            return Some(false);
        }
        option.flag()?;
        Some(true)
    }

    fn write_json(
        &self,
        out: &mut String,
        formula: &impl Fn(&str) -> Option<String>,
    ) -> Option<()> {
        let text = formula(&self.source)?;
        out.push_str("{\"text\":");
        push_json_str(out, &text)?;
        if self.at != 0.5 {
            out.push_str(",\"at\":");
            push_tikz_number(out, self.at)?;
        }
        match self.side {
            Side::Left => {}
            Side::Right => out.push_str(",\"side\":\"right\""),
            Side::Center => out.push_str(",\"side\":\"center\""),
            Side::Toward(x, y) => {
                out.push_str(",\"side\":{\"toward\":[");
                out.push_str(&x.to_string());
                out.push(',');
                out.push_str(&y.to_string());
                out.push_str("]}");
            }
        }
        if self.sloped {
            out.push_str(",\"sloped\":true");
        }
        out.push('}');
        Some(())
    }
}

#[derive(Clone, Debug)]
struct TikzArrow {
    line: Line,
    tail: Tail,
    head: Head,
    bend: f64,
    shift: f64,
    over: bool,
    hidden: bool,
    labels: Vec<TikzLabel>,
    inherited: Vec<TikzOption>,
}

type QuotedFn<'a> = &'a dyn Fn(&str) -> Option<String>;
type GridArrow = ((usize, usize), (usize, usize), TikzArrow);

impl TikzArrow {
    fn new(
        options: &[TikzOption],
        default_head: Head,
        quoted: Option<QuotedFn<'_>>,
    ) -> Option<Self> {
        let mut arrow = Self {
            line: Line::Solid,
            tail: Tail::None,
            head: default_head,
            bend: 0.0,
            shift: 0.0,
            over: false,
            hidden: false,
            labels: Vec::new(),
            inherited: Vec::new(),
        };
        let mut own = Vec::new();
        for option in options {
            if option.label.is_some() {
                own.push(option);
            } else if !arrow.accept(option)? {
                arrow.inherited.push(option.clone());
            }
        }
        // Validate inherited label options even when the arrow has no labels.
        let mut probe = TikzLabel::new(String::new(), Side::Left);
        arrow.style_label(&mut probe, &[])?;
        for option in own {
            let raw = option.label.as_deref()?;
            let source = match quoted {
                Some(f) => f(raw)?,
                None => raw.to_owned(),
            };
            let mut label = TikzLabel::new(source, Side::Left);
            arrow.style_label(&mut label, &option.options)?;
            arrow.labels.push(label);
        }
        Some(arrow)
    }

    fn add_node(&mut self, source: String, options: &[TikzOption]) -> Option<bool> {
        let mut label = TikzLabel::new(source, Side::Center);
        self.style_label(&mut label, options)?;
        let placed = label.placed;
        self.labels.push(label);
        Some(placed)
    }

    fn style_label(&self, label: &mut TikzLabel, own: &[TikzOption]) -> Option<()> {
        for option in self.inherited.iter().chain(own.iter()) {
            if !label.accept(option)? {
                return None;
            }
        }
        Some(())
    }

    fn accept(&mut self, option: &TikzOption) -> Option<bool> {
        let key = option.key.as_str();
        match key {
            "bend left" | "bend right" => {
                let angle = match option.value.as_deref() {
                    None => 30.0,
                    Some(_) => option.number()?,
                };
                if angle.abs() > 90.0 {
                    return None;
                }
                self.bend = if key == "bend left" { angle } else { -angle };
                return Some(true);
            }
            "shift left" | "shift right" => {
                let distance = match option.value.as_deref() {
                    None => 0.24,
                    Some(v) => {
                        let trimmed = v.trim();
                        if let Ok(steps) = trimmed.parse::<f64>()
                            && steps.is_finite()
                        {
                            steps * 0.24
                        } else {
                            tikz_length(trimmed)?
                        }
                    }
                };
                if distance.abs() > 10.0 {
                    return None;
                }
                self.shift = if key == "shift left" {
                    distance
                } else {
                    -distance
                };
                return Some(true);
            }
            "draw" if option.value.as_deref() == Some("none") => {
                self.hidden = true;
                return Some(true);
            }
            ">" => {
                return Some(true);
            }
            "phantom" => {
                self.hidden = true;
            }
            "crossing over" => {
                self.over = true;
            }
            "double equal sign distance" => {}
            _ => {
                let spec = if is_tip_spec(key) { "->" } else { key };
                let ends = lookup_ends(spec);
                let new_line = lookup_line(spec);
                let new_tail = lookup_tail(spec);
                let new_head = lookup_head(spec);
                if let Some(t) = new_tail.or(ends.map(|e| e.0)) {
                    self.tail = t;
                }
                if let Some(h) = new_head.or(ends.map(|e| e.1)) {
                    self.head = h;
                }
                if let Some(nl) = new_line {
                    if self.line != Line::Solid && self.line != nl {
                        return None;
                    }
                    self.line = nl;
                }
                if ends.is_none() && new_line.is_none() && new_tail.is_none() && new_head.is_none()
                {
                    return Some(false);
                }
            }
        }
        option.flag()?;
        Some(true)
    }

    fn write_json(
        &self,
        out: &mut String,
        from: usize,
        to: usize,
        formula: &impl Fn(&str) -> Option<String>,
    ) -> Option<()> {
        out.push_str("{\"from\":");
        out.push_str(&from.to_string());
        out.push_str(",\"to\":");
        out.push_str(&to.to_string());
        if self.bend != 0.0 {
            out.push_str(",\"bend\":");
            push_tikz_number(out, self.bend)?;
        }
        if self.shift != 0.0 {
            out.push_str(",\"shift\":");
            push_tikz_number(out, self.shift)?;
        }
        if self.hidden || self.line != Line::Solid {
            out.push_str(",\"line\":\"");
            out.push_str(if self.hidden {
                "none"
            } else {
                self.line.as_str()
            });
            out.push('"');
        }
        if self.tail != Tail::None {
            out.push_str(",\"tail\":\"");
            out.push_str(self.tail.as_str());
            out.push('"');
        }
        if self.head != Head::Arrow {
            out.push_str(",\"head\":\"");
            out.push_str(self.head.as_str());
            out.push('"');
        }
        if self.over {
            out.push_str(",\"over\":true");
        }
        if !self.labels.is_empty() {
            out.push_str(",\"labels\":[");
            for (idx, label) in self.labels.iter().enumerate() {
                if idx > 0 {
                    out.push(',');
                }
                label.write_json(out, formula)?;
            }
            out.push(']');
        }
        out.push('}');
        Some(())
    }
}

fn is_tip_spec(s: &str) -> bool {
    let Some(mut rest) = s.strip_prefix('-') else {
        return false;
    };
    if let Some(after) = rest.strip_prefix('{') {
        let Some(inner) = after.strip_suffix('}') else {
            return false;
        };
        rest = inner;
    }
    matches!(
        rest,
        "to" | "To" | "stealth" | "Stealth" | "latex" | "Latex"
    )
}

fn lookup_ends(spec: &str) -> Option<(Tail, Head)> {
    Some(match spec {
        "-" | "dash" | "equal" | "equals" => (Tail::None, Head::None),
        "->" | "rightarrow" | "Rightarrow" | "dashrightarrow" => (Tail::None, Head::Arrow),
        "<-" | "leftarrow" | "Leftarrow" => (Tail::Arrow, Head::None),
        "<->" | "leftrightarrow" | "Leftrightarrow" => (Tail::Arrow, Head::Arrow),
        "->>" | "twoheadrightarrow" => (Tail::None, Head::Two),
        ">->" | "rightarrowtail" => (Tail::Feather, Head::Arrow),
        "|->" | "mapsto" => (Tail::Bar, Head::Arrow),
        "hookrightarrow" => (Tail::HookLeft, Head::Arrow),
        _ => return None,
    })
}

fn lookup_tail(spec: &str) -> Option<Tail> {
    Some(match spec {
        "no tail" => Tail::None,
        "tail" => Tail::Feather,
        "maps to" => Tail::Bar,
        "hook" => Tail::HookLeft,
        "hook'" => Tail::HookRight,
        _ => return None,
    })
}

fn lookup_head(spec: &str) -> Option<Head> {
    Some(match spec {
        "no head" => Head::None,
        "two heads" => Head::Two,
        _ => return None,
    })
}

fn lookup_line(spec: &str) -> Option<Line> {
    Some(match spec {
        "dashed" | "dashrightarrow" => Line::Dashed,
        "dotted" => Line::Dotted,
        "double" | "Rightarrow" | "Leftarrow" | "Leftrightarrow" | "equal" | "equals" => {
            Line::Double
        }
        _ => return None,
    })
}

struct DiagramBuilder {
    nodes: Vec<(f64, f64, String)>,
    edges: Vec<(usize, usize, TikzArrow)>,
    grid: Option<(f64, f64, bool)>,
}

impl DiagramBuilder {
    fn new() -> Self {
        Self {
            nodes: Vec::new(),
            edges: Vec::new(),
            grid: None,
        }
    }

    fn add_node(&mut self, a: f64, b: f64, text: String) -> Option<usize> {
        let ra = round_tikz(a)?;
        let rb = round_tikz(b)?;
        if ra.abs() > 1000.0 || rb.abs() > 1000.0 {
            return None;
        }
        if self.nodes.iter().any(|&(x, y, _)| x == ra && y == rb) {
            return None;
        }
        self.nodes.push((ra, rb, text));
        Some(self.nodes.len() - 1)
    }

    fn add_edge(&mut self, from: usize, to: usize, arrow: TikzArrow) -> Option<()> {
        if from == to || arrow.labels.len() > MAX_LABELS {
            return None;
        }
        self.edges.push((from, to, arrow));
        Some(())
    }

    fn to_json(&self, raw_formula: &impl Fn(&str) -> String) -> Option<String> {
        if self.nodes.is_empty() || self.nodes.len() > MAX_ITEMS || self.edges.len() > MAX_ITEMS {
            return None;
        }
        let formula = |tex: &str| -> Option<String> {
            if tex.trim().is_empty() {
                return Some(String::new());
            }
            let rendered = raw_formula(tex);
            let trimmed = rendered.trim();
            if trimmed
                .chars()
                .any(|c| c.is_control() || matches!(c, '\u{FDD0}'..='\u{FDD2}'))
            {
                return None;
            }
            Some(trimmed.to_owned())
        };
        let mut out = String::with_capacity(256);
        out.push('{');
        if let Some((rg, cg, centers)) = self.grid {
            out.push_str("\"grid\":[");
            push_tikz_number(&mut out, rg)?;
            out.push(',');
            push_tikz_number(&mut out, cg)?;
            out.push_str("],");
            if centers {
                out.push_str("\"centers\":true,");
            }
        }
        out.push_str("\"nodes\":[");
        for (idx, (a, b, text)) in self.nodes.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            let rendered = formula(text)?;
            out.push('[');
            push_tikz_number(&mut out, *a)?;
            out.push(',');
            push_tikz_number(&mut out, *b)?;
            out.push(',');
            push_json_str(&mut out, &rendered)?;
            out.push(']');
        }
        out.push_str("],\"edges\":[");
        for (idx, (from, to, arrow)) in self.edges.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            arrow.write_json(&mut out, *from, *to, &formula)?;
        }
        out.push_str("]}");
        (out.len() <= MAX_BLOCK_BYTES).then_some(out)
    }
}

struct Cursor<'a> {
    s: &'a str,
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn new(s: &'a str) -> Self {
        Self { s, pos: 0 }
    }

    fn at_end(&self) -> bool {
        self.pos >= self.s.len()
    }

    fn rest(&self) -> &'a str {
        &self.s[self.pos..]
    }

    fn skip_spaces(&mut self) {
        let trimmed = self.rest().trim_start();
        self.pos = self.s.len() - trimmed.len();
    }

    fn take_literal(&mut self, lit: &str) -> bool {
        self.skip_spaces();
        if self.rest().starts_with(lit) {
            self.pos += lit.len();
            true
        } else {
            false
        }
    }

    fn take_word(&mut self, word: &str) -> bool {
        self.skip_spaces();
        let rest = self.rest();
        if let Some(after) = rest.strip_prefix(word)
            && !after.starts_with(|c: char| c.is_ascii_alphabetic())
        {
            self.pos += word.len();
            return true;
        }
        false
    }

    fn group(&mut self, open: char) -> Option<Option<&'a str>> {
        self.skip_spaces();
        if !self.rest().starts_with(open) {
            return Some(None);
        }
        let start = self.pos;
        let end = tikz_group_end(self.s, start)?;
        self.pos = end;
        Some(Some(&self.s[start + 1..end - 1]))
    }

    fn options(&mut self) -> Option<Vec<TikzOption>> {
        let mut result = Vec::new();
        while let Some(list) = self.group('[')? {
            result.extend(TikzOption::parse(list)?);
        }
        Some(result)
    }
}

fn compile_grid(source: &str) -> Option<DiagramBuilder> {
    let mut cur = Cursor::new(source);
    let mut row_gap = lookup_gap(ROW_GAPS, "normal")?;
    let mut col_gap = lookup_gap(COLUMN_GAPS, "normal")?;
    let mut row_centered: Option<bool> = None;
    let mut col_centered: Option<bool> = None;
    let mut defaults = Vec::new();

    for opt in cur.options()? {
        match opt.key.as_str() {
            "row sep" => {
                let (g, c) = parse_gap(&opt, ROW_GAPS)?;
                row_gap = g;
                row_centered = Some(c);
            }
            "column sep" => {
                let (g, c) = parse_gap(&opt, COLUMN_GAPS)?;
                col_gap = g;
                col_centered = Some(c);
            }
            "sep" => {
                let (rg, rc) = parse_gap(&opt, ROW_GAPS)?;
                let (cg, cc) = parse_gap(&opt, COLUMN_GAPS)?;
                row_gap = rg;
                col_gap = cg;
                row_centered = Some(rc);
                col_centered = Some(cc);
            }
            "arrows" => {
                defaults.extend(TikzOption::parse(opt.value.as_deref().unwrap_or(""))?);
            }
            "cramped" => opt.flag()?,
            "baseline" => {}
            _ => return None,
        }
    }

    let mut rows: Vec<Vec<String>> = vec![vec![String::new()]];
    let mut arrows: Vec<GridArrow> = Vec::new();
    let mut env_depth: usize = 0;

    while !cur.at_end() {
        let ch = cur.rest().chars().next()?;
        if ch == '{' {
            let start = cur.pos;
            let end = tikz_group_end(cur.s, start)?;
            rows.last_mut()?.last_mut()?.push_str(&cur.s[start..end]);
            cur.pos = end;
            continue;
        }
        if ch == '&' && env_depth == 0 {
            cur.pos += 1;
            rows.last_mut()?.push(String::new());
            continue;
        }
        if let Some(tok) = next_tex_token(cur.rest()) {
            cur.pos += tok.len();
            if tok == r"\begin" {
                env_depth += 1;
            } else if tok == r"\end" {
                env_depth = env_depth.checked_sub(1)?;
            }
            if env_depth > 0 {
                rows.last_mut()?.last_mut()?.push_str(tok);
            } else if tok == r"\\" {
                cur.skip_spaces();
                if cur.rest().starts_with(['[', '*']) {
                    return None;
                }
                rows.push(vec![String::new()]);
            } else if tok == r"\arrow" || tok == r"\ar" {
                cur.skip_spaces();
                if !cur.rest().starts_with('[') {
                    return None;
                }
                read_grid_arrow(&mut cur, &rows, &defaults, None, &mut arrows)?;
            } else if let Some(&(_, dir)) = SHORTHANDS.iter().find(|&&(k, _)| k == tok) {
                read_grid_arrow(&mut cur, &rows, &defaults, Some(dir), &mut arrows)?;
            } else {
                rows.last_mut()?.last_mut()?.push_str(tok);
            }
        } else {
            cur.pos += ch.len_utf8();
            rows.last_mut()?.last_mut()?.push(ch);
        }
    }

    if rows.len() > MAX_CELLS || rows.iter().any(|r| r.len() > MAX_CELLS) {
        return None;
    }
    let centers = match (row_centered, col_centered) {
        (None, None) => false,
        (Some(false), None) | (None, Some(false)) => false,
        (Some(true), None) | (None, Some(true)) => return None,
        (Some(a), Some(b)) if a != b => return None,
        (Some(a), Some(_)) => a,
    };

    let mut builder = DiagramBuilder::new();
    builder.grid = Some((row_gap, col_gap, centers));

    let mut index_map = std::collections::HashMap::<(usize, usize), usize>::new();
    let mut ends = std::collections::HashSet::<(usize, usize)>::new();
    for &(from, to, _) in &arrows {
        ends.insert(from);
        ends.insert(to);
    }

    for (r, row) in rows.iter().enumerate() {
        for (c, raw) in row.iter().enumerate() {
            let text = raw.trim();
            if text.starts_with('|') {
                return None;
            }
            if text.is_empty() && !ends.contains(&(r, c)) {
                continue;
            }
            let idx = builder.add_node(r as f64, c as f64, text.to_owned())?;
            index_map.insert((r, c), idx);
        }
    }

    for (from, to, arrow) in arrows {
        let &a = index_map.get(&from)?;
        let &b = index_map.get(&to)?;
        builder.add_edge(a, b, arrow)?;
    }

    Some(builder)
}

fn read_grid_arrow(
    cur: &mut Cursor<'_>,
    rows: &[Vec<String>],
    defaults: &[TikzOption],
    leading_dir: Option<&str>,
    out: &mut Vec<GridArrow>,
) -> Option<()> {
    let here_r = rows.len() - 1;
    let here_c = rows.last()?.len() - 1;
    let mut from = (here_r, here_c);
    let mut to: Option<(usize, usize)> = None;
    let mut style = defaults.to_vec();

    let list = cur.group('[')?;
    let mut parsed = Vec::new();
    if let Some(dir) = leading_dir {
        parsed.push(TikzOption::plain(dir));
    }
    if let Some(raw) = list {
        parsed.extend(TikzOption::parse(raw)?);
    }

    for opt in parsed {
        if opt.label.is_none() && opt.value.is_none() && is_direction_str(&opt.key) {
            if to.is_some() {
                return None;
            }
            let mut dr: isize = 0;
            let mut dc: isize = 0;
            for ch in opt.key.bytes() {
                match ch {
                    b'd' => dr += 1,
                    b'u' => dr -= 1,
                    b'r' => dc += 1,
                    b'l' => dc -= 1,
                    _ => return None,
                }
            }
            let nr = (here_r as isize).checked_add(dr)?;
            let nc = (here_c as isize).checked_add(dc)?;
            if nr < 0 || nc < 0 {
                return None;
            }
            to = Some((nr as usize, nc as usize));
        } else if opt.key == "from" || opt.key == "to" {
            let named = parse_cell_name(opt.value.as_deref()?)?;
            if opt.key == "from" {
                from = named;
            } else {
                to = Some(named);
            }
        } else {
            style.push(opt);
        }
    }
    let to = to?;
    let arrow = TikzArrow::new(&style, Head::Arrow, None)?;
    out.push((from, to, arrow));
    Some(())
}

fn is_direction_str(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| matches!(b, b'r' | b'l' | b'u' | b'd'))
}

fn parse_cell_name(s: &str) -> Option<(usize, usize)> {
    let (r_str, c_str) = s.trim().split_once('-')?;
    if !r_str.bytes().all(|b| b.is_ascii_digit()) || !c_str.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let r: usize = r_str.parse().ok()?;
    let c: usize = c_str.parse().ok()?;
    Some((r.checked_sub(1)?, c.checked_sub(1)?))
}

fn parse_gap(opt: &TikzOption, table: &[(&str, f64)]) -> Option<(f64, bool)> {
    let value = opt.value.as_deref()?;
    let parts: Vec<&str> = value.split(',').map(str::trim).collect();
    let centered = parts.len() == 2 && parts[1] == "between origins";
    if parts.len() > 2 || (parts.len() == 2 && !centered) {
        return None;
    }
    let gap = match lookup_gap(table, parts[0]) {
        Some(g) => g,
        None => tikz_length(parts[0])?,
    };
    if !(0.0..=40.0).contains(&gap) {
        return None;
    }
    Some((gap, centered))
}

fn lookup_gap(table: &[(&str, f64)], name: &str) -> Option<f64> {
    table.iter().find(|&&(k, _)| k == name).map(|&(_, v)| v)
}

fn compile_picture(source: &str) -> Option<DiagramBuilder> {
    let mut cur = Cursor::new(source);
    let mut unit_x = tikz_length("1cm")?;
    let mut unit_y = tikz_length("1cm")?;
    let mut scale_x = 1.0f64;
    let mut scale_y = 1.0f64;
    let mut defaults = Vec::new();

    for opt in cur.options()? {
        match opt.key.as_str() {
            "scale" => {
                let n = opt.number()?;
                scale_x *= n;
                scale_y *= n;
            }
            "xscale" => scale_x *= opt.number()?,
            "yscale" => scale_y *= opt.number()?,
            "x" => unit_x = tikz_length(opt.value.as_deref()?)?,
            "y" => unit_y = tikz_length(opt.value.as_deref()?)?,
            "baseline" => {}
            "every node/.style" => {
                let inner = TikzOption::parse(opt.value.as_deref().unwrap_or(""))?;
                only_spacing(&inner)?;
            }
            _ => defaults.push(opt),
        }
    }
    // Validate picture-level default arrow options even if no edge uses them.
    TikzArrow::new(&defaults, Head::None, None)?;

    let mut builder = DiagramBuilder::new();
    let mut names = std::collections::HashMap::<String, usize>::new();

    loop {
        while cur.take_literal(";") {}
        cur.skip_spaces();
        if cur.at_end() {
            break;
        }
        if cur.take_word(r"\node") {
            read_picture_node(
                &mut cur,
                &mut builder,
                &mut names,
                unit_x,
                unit_y,
                scale_x,
                scale_y,
            )?;
        } else if cur.take_word(r"\draw") {
            read_picture_path(&mut cur, &mut builder, &names, &defaults, true)?;
        } else if cur.take_word(r"\path") {
            read_picture_path(&mut cur, &mut builder, &names, &defaults, false)?;
        } else {
            return None;
        }
        if !cur.take_literal(";") {
            return None;
        }
    }

    Some(builder)
}

fn only_spacing(options: &[TikzOption]) -> Option<()> {
    options
        .iter()
        .all(|o| SPACING_KEYS.contains(&o.key.as_str()))
        .then_some(())
}

fn coord_value(s: &str, unit: f64, scale: f64) -> Option<f64> {
    let trimmed = s.trim();
    let base = if let Ok(n) = trimmed.parse::<f64>()
        && n.is_finite()
    {
        n * unit
    } else {
        tikz_length(trimmed)?
    };
    let out = base * scale;
    out.is_finite().then_some(out)
}

fn read_picture_node(
    cur: &mut Cursor<'_>,
    builder: &mut DiagramBuilder,
    names: &mut std::collections::HashMap<String, usize>,
    unit_x: f64,
    unit_y: f64,
    scale_x: f64,
    scale_y: f64,
) -> Option<()> {
    let mut name: Option<String> = None;
    let mut at: Option<(f64, f64)> = None;
    loop {
        only_spacing(&cur.options()?)?;
        if cur.take_word("at") {
            let raw = cur.group('(')??;
            let (xs, ys) = raw.split_once(',')?;
            if ys.contains(',') || at.is_some() {
                return None;
            }
            at = Some((
                coord_value(xs, unit_x, scale_x)?,
                coord_value(ys, unit_y, scale_y)?,
            ));
        } else if let Some(raw_name) = cur.group('(')? {
            if name.is_some() {
                return None;
            }
            name = Some(raw_name.trim().to_owned());
        } else {
            break;
        }
    }
    let text = cur.group('{')??;
    let (x, y) = at?;
    if let Some(ref n) = name
        && names.contains_key(n)
    {
        return None;
    }
    let idx = builder.add_node(x, y, node_text(text)?)?;
    if let Some(n) = name {
        names.insert(n, idx);
    }
    Some(())
}

fn is_valid_plain_tikz_text(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '\\' => {
                if !matches!(
                    chars.get(i + 1),
                    Some('_' | '%' | '&' | '#' | '$' | '{' | '}' | '*')
                ) {
                    return false;
                }
                i += 2;
            }
            '$' | '&' | '%' | '#' | '_' | '^' | '{' | '}' | '~' => return false,
            _ => i += 1,
        }
    }
    true
}

fn node_text(source: &str) -> Option<String> {
    let text = source.trim();
    if let Some(inner) = strip_single_dollar_math(text) {
        return Some(inner.to_owned());
    }
    if !is_valid_plain_tikz_text(text) {
        return None;
    }
    Some(if text.is_empty() {
        String::new()
    } else {
        format!("\\text{{{text}}}")
    })
}

fn strip_single_dollar_math(text: &str) -> Option<&str> {
    let bytes = text.as_bytes();
    if bytes.len() < 3 || bytes[0] != b'$' || bytes[bytes.len() - 1] != b'$' {
        return None;
    }
    let inner = &text[1..text.len() - 1];
    let chars: Vec<char> = inner.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '\\' {
            if i + 1 >= chars.len() {
                return None;
            }
            i += 2;
            continue;
        }
        if chars[i] == '$' {
            return None;
        }
        i += 1;
    }
    Some(inner)
}

fn read_ref(
    cur: &mut Cursor<'_>,
    names: &std::collections::HashMap<String, usize>,
) -> Option<usize> {
    let name = cur.group('(')??;
    names.get(name.trim()).copied()
}

fn read_picture_path(
    cur: &mut Cursor<'_>,
    builder: &mut DiagramBuilder,
    names: &std::collections::HashMap<String, usize>,
    defaults: &[TikzOption],
    drawn: bool,
) -> Option<()> {
    let mut shared = defaults.to_vec();
    shared.extend(cur.options()?);
    let mut from = read_ref(cur, names)?;
    let mut path: Vec<(usize, usize, TikzArrow)> = Vec::new();
    let mut edges_here: Vec<(usize, usize, TikzArrow)> = Vec::new();

    while let Some(op) = take_path_op(cur) {
        let own = if op == "--" {
            Vec::new()
        } else {
            cur.options()?
        };
        let mut combined = shared.clone();
        combined.extend(own);
        let mut arrow = TikzArrow::new(&combined, Head::None, Some(&node_text))?;
        read_path_labels(cur, &mut arrow)?;
        let to = read_ref(cur, names)?;
        if op == "edge" {
            edges_here.push((from, to, arrow));
            continue;
        }
        if !drawn || (op == "--" && arrow.bend != 0.0) {
            return None;
        }
        let trailing = read_path_labels(cur, &mut arrow)?;
        if trailing.into_iter().any(|placed| !placed) {
            return None;
        }
        path.push((from, to, arrow));
        from = to;
    }

    if path.is_empty() && edges_here.is_empty() {
        return None;
    }
    let last_idx = path.len().saturating_sub(1);
    for (idx, (_, _, arrow)) in path.iter_mut().enumerate() {
        if idx > 0 {
            arrow.tail = Tail::None;
        }
        if idx < last_idx {
            arrow.head = Head::None;
        }
    }
    for (u, v, arrow) in path.into_iter().chain(edges_here.into_iter()) {
        builder.add_edge(u, v, arrow)?;
    }
    Some(())
}

fn take_path_op<'a>(cur: &mut Cursor<'a>) -> Option<&'a str> {
    if cur.take_literal("--") {
        Some("--")
    } else if cur.take_word("to") {
        Some("to")
    } else if cur.take_word("edge") {
        Some("edge")
    } else {
        None
    }
}

fn read_path_labels(cur: &mut Cursor<'_>, arrow: &mut TikzArrow) -> Option<Vec<bool>> {
    let mut placed_flags = Vec::new();
    while cur.take_word("node") {
        let style = cur.options()?;
        let text = cur.group('{')??;
        placed_flags.push(arrow.add_node(node_text(text)?, &style)?);
    }
    Some(placed_flags)
}

fn next_tex_token(s: &str) -> Option<&str> {
    if !s.starts_with('\\') {
        return None;
    }
    let rest = &s[1..];
    let first = rest.chars().next()?;
    if first.is_ascii_alphabetic() {
        let len = rest.bytes().take_while(|b| b.is_ascii_alphabetic()).count();
        Some(&s[..1 + len])
    } else {
        Some(&s[..1 + first.len_utf8()])
    }
}

fn tikz_group_end(s: &str, start: usize) -> Option<usize> {
    let first = s[start..].chars().next()?;
    if !matches!(first, '{' | '[' | '(' | '"') {
        return None;
    }
    let mut stack = Vec::with_capacity(8);
    stack.push(first);
    let mut i = start + first.len_utf8();
    while i < s.len() {
        let c = s[i..].chars().next()?;
        if c == '\\' {
            i += 1;
            if let Some(esc) = s[i..].chars().next() {
                i += esc.len_utf8();
            } else {
                return None;
            }
            continue;
        }
        let open = *stack.last()?;
        let close = match open {
            '{' => '}',
            '[' => ']',
            '(' => ')',
            '"' => '"',
            _ => return None,
        };
        if c == close {
            stack.pop();
            i += c.len_utf8();
            if stack.is_empty() {
                return Some(i);
            }
            continue;
        }
        if c == '{' || (open == '[' && (c == '[' || c == '"')) {
            if stack.len() >= MAX_GROUP_DEPTH {
                return None;
            }
            stack.push(c);
        }
        i += c.len_utf8();
    }
    None
}

fn split_outside(s: &str, sep: char) -> Option<Vec<&str>> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < s.len() {
        let c = s[i..].chars().next()?;
        if c == '\\' {
            i += 1;
            if let Some(esc) = s[i..].chars().next() {
                i += esc.len_utf8();
            } else {
                return None;
            }
            continue;
        }
        if c == sep {
            parts.push(&s[start..i]);
            i += c.len_utf8();
            start = i;
            continue;
        }
        if matches!(c, '{' | '[' | '"') {
            i = tikz_group_end(s, i)?;
            continue;
        }
        i += c.len_utf8();
    }
    parts.push(&s[start..]);
    Some(parts)
}

fn unbraced(s: &str) -> Option<&str> {
    let value = s.trim();
    if value.starts_with('{') && tikz_group_end(value, 0)? == value.len() {
        Some(value[1..value.len() - 1].trim())
    } else {
        Some(value)
    }
}

fn collapse_ascii_ws(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_ws = false;
    for ch in s.chars() {
        if ch.is_whitespace() {
            if !in_ws {
                out.push(' ');
                in_ws = true;
            }
        } else {
            out.push(ch);
            in_ws = false;
        }
    }
    out
}

fn tikz_length(source: &str) -> Option<f64> {
    let s = source.trim();
    let unit_idx = EM_PER_UNIT
        .iter()
        .find_map(|&(u, factor)| s.strip_suffix(u).map(|num| (num, factor)))?;
    let (raw_num, factor) = unit_idx;
    let num_str = raw_num.strip_suffix(' ').unwrap_or(raw_num);
    if !is_simple_decimal(num_str) {
        return None;
    }
    let val: f64 = num_str.parse().ok()?;
    let out = val * factor;
    out.is_finite().then_some(out)
}

fn is_simple_decimal(s: &str) -> bool {
    let s = s.strip_prefix(['+', '-']).unwrap_or(s);
    if s.is_empty() {
        return false;
    }
    if let Some((a, b)) = s.split_once('.') {
        !b.contains('.')
            && a.bytes().all(|c| c.is_ascii_digit())
            && b.bytes().all(|c| c.is_ascii_digit())
            && !(a.is_empty() && b.is_empty())
    } else {
        s.bytes().all(|c| c.is_ascii_digit())
    }
}

fn round_tikz(value: f64) -> Option<f64> {
    if !value.is_finite() || value.abs() > 1000.0 {
        return None;
    }
    let r = (value * 1000.0).round() / 1000.0;
    Some(if r == 0.0 { 0.0 } else { r })
}

fn push_tikz_number(out: &mut String, value: f64) -> Option<()> {
    let rounded = round_tikz(value)?;
    if rounded == rounded.trunc() {
        out.push_str(&(rounded as i64).to_string());
    } else {
        let mut s = format!("{rounded:.3}");
        while s.ends_with('0') {
            s.pop();
        }
        if s.ends_with('.') {
            s.pop();
        }
        if s == "-0" {
            out.push('0');
        } else {
            out.push_str(&s);
        }
    }
    Some(())
}

fn push_json_str(out: &mut String, s: &str) -> Option<()> {
    out.push('"');
    for ch in s.chars() {
        if ch.is_control() {
            return None;
        }
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '⟦' => out.push_str("\\u27e6"),
            '⟧' => out.push_str("\\u27e7"),
            other => out.push(other),
        }
    }
    out.push('"');
    Some(())
}

fn strip_comments(body: &str) -> String {
    let mut out = String::with_capacity(body.len());
    let mut i = 0;
    while i < body.len() {
        let c = body[i..].chars().next().unwrap();
        if c == '\\' {
            out.push('\\');
            i += 1;
            if let Some(next) = body[i..].chars().next() {
                out.push(next);
                i += next.len_utf8();
            }
            continue;
        }
        if c == '%' {
            while i < body.len() {
                let nc = body[i..].chars().next().unwrap();
                i += nc.len_utf8();
                if nc == '\n' {
                    while i < body.len() && matches!(body.as_bytes()[i], b' ' | b'\t') {
                        i += 1;
                    }
                    break;
                }
            }
            continue;
        }
        out.push(c);
        i += c.len_utf8();
    }
    out
}

fn is_escaped_at(text: &str, byte_idx: usize) -> bool {
    let mut count = 0usize;
    let bytes = text.as_bytes();
    let mut i = byte_idx;
    while i > 0 && bytes[i - 1] == b'\\' {
        count += 1;
        i -= 1;
    }
    count % 2 == 1
}

fn match_env_tag(s: &str) -> Option<(&str, &str, usize)> {
    let rest = s.strip_prefix('\\')?;
    let (kind, after) = if let Some(a) = rest.strip_prefix("begin{") {
        ("begin", a)
    } else if let Some(a) = rest.strip_prefix("end{") {
        ("end", a)
    } else {
        return None;
    };
    let close = after.find('}')?;
    let name = &after[..close];
    if name.is_empty()
        || !name.as_bytes()[0].is_ascii_alphabetic()
        || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'*')
    {
        return None;
    }
    Some((kind, name, 1 + kind.len() + 1 + close + 1))
}

fn tex_environment_end(text: &str, content_start: usize, name: &str) -> Option<usize> {
    let mut stack = vec![name];
    let mut end = content_start;
    while end < text.len() {
        let ch = text[end..].chars().next()?;
        if ch == '%' && !is_escaped_at(text, end) {
            if let Some(nl) = text[end..].find('\n') {
                end += nl + 1;
            } else {
                return None;
            }
            continue;
        }
        if text[end..].starts_with(r"\\") {
            end += 2;
            continue;
        }
        if let Some((kind, env_name, len)) = match_env_tag(&text[end..]) {
            end += len;
            if kind == "begin" {
                stack.push(env_name);
                if stack.len() > MAX_ENV_DEPTH {
                    return None;
                }
            } else {
                if stack.pop()? != env_name {
                    return None;
                }
                if stack.is_empty() {
                    return Some(end);
                }
            }
            continue;
        }
        end += ch.len_utf8();
    }
    None
}

/// Compile a single `tikzcd` or `tikzpicture` environment body into `⟦ diagram: {...} ⟧`.
pub(super) fn compile_env(
    env: &str,
    raw_body: &str,
    formula: &impl Fn(&str) -> String,
) -> Option<String> {
    let body = strip_comments(raw_body);
    let builder = match env {
        "tikzcd" => compile_grid(&body)?,
        "tikzpicture" => compile_picture(&body)?,
        _ => return None,
    };
    let json = builder.to_json(formula)?;
    Some(format!("⟦ diagram: {json} ⟧"))
}

/// Detect whether `trimmed` starts a standalone `\begin{tikzcd}` or `\begin{tikzpicture}`.
pub(super) fn starts_tikz_env(trimmed: &str) -> Option<(&'static str, usize)> {
    for env in ["tikzcd", "tikzpicture"] {
        let prefix = format!("\\begin{{{env}}}");
        if trimmed.starts_with(&prefix) {
            return Some((env, prefix.len()));
        }
    }
    None
}

/// Read lines starting at `start_idx` until the matching `\end{env}` closes.
/// Returns `(body, trailing_text_after_end, next_line_idx)` when balanced.
pub(super) fn collect_env_lines<'a>(
    lines: &[&'a str],
    start_idx: usize,
    env: &str,
) -> Option<(String, &'a str, usize)> {
    let first_line = lines.get(start_idx)?;
    let leading_ws = first_line.len() - first_line.trim_start().len();
    let prefix = format!("\\begin{{{env}}}");
    if !first_line[leading_ws..].starts_with(&prefix) {
        return None;
    }
    let mut stack = vec![env];
    let mut body = String::new();
    for (offset, &line) in lines[start_idx..].iter().enumerate() {
        let mut pos = if offset == 0 {
            leading_ws + prefix.len()
        } else {
            if body.len() >= MAX_ENV_BYTES {
                return None;
            }
            body.push('\n');
            0
        };
        let content_start = pos;
        while pos < line.len() {
            let ch = line[pos..].chars().next()?;
            if ch == '%' && !is_escaped_at(line, pos) {
                break;
            }
            if line[pos..].starts_with(r"\\") {
                pos += 2;
                continue;
            }
            if let Some((kind, env_name, len)) = match_env_tag(&line[pos..]) {
                let tag_start = pos;
                pos += len;
                if kind == "begin" {
                    stack.push(env_name);
                    if stack.len() > MAX_ENV_DEPTH {
                        return None;
                    }
                } else {
                    if stack.pop()? != env_name {
                        return None;
                    }
                    if stack.is_empty() {
                        if body.len() + (tag_start - content_start) > MAX_ENV_BYTES {
                            return None;
                        }
                        body.push_str(&line[content_start..tag_start]);
                        let trailing = line[pos..].trim();
                        return Some((body, trailing, start_idx + offset + 1));
                    }
                }
                continue;
            }
            pos += ch.len_utf8();
        }
        if body.len() + (line.len() - content_start) > MAX_ENV_BYTES {
            return None;
        }
        body.push_str(&line[content_start..]);
    }
    None
}

/// Convert display-math text containing one or more `tikzcd`/`tikzpicture` environments.
/// Returns `Ok(Some(rendered))` when compiled, `Ok(None)` when no TikZ env was present,
/// or `Err(())` when a TikZ env was present but unsupported/malformed (caller keeps verbatim).
pub(super) fn try_convert_display(
    source: &str,
    formula: &impl Fn(&str) -> String,
) -> Result<Option<String>, ()> {
    if !source.contains(r"\begin{tikz") {
        return Ok(None);
    }
    let mut blocks = Vec::new();
    let mut rest = String::new();
    let mut cursor = 0usize;
    let mut i = 0usize;

    while i < source.len() {
        if source[i..].starts_with(r"\\") || source[i..].starts_with(r"\%") {
            i += 2;
            continue;
        }
        let ch = source[i..].chars().next().unwrap();
        if ch == '%' {
            rest.push_str(&source[cursor..i]);
            if let Some(nl) = source[i..].find('\n') {
                i += nl + 1;
            } else {
                i = source.len();
            }
            cursor = i;
            continue;
        }
        if let Some((env, prefix_len)) = starts_tikz_env(&source[i..]) {
            let content_start = i + prefix_len;
            let end_byte = tex_environment_end(source, content_start, env).ok_or(())?;
            let end_tag = format!("\\end{{{env}}}");
            let raw_body = &source[content_start..end_byte - end_tag.len()];
            let block = compile_env(env, raw_body, formula).ok_or(())?;
            rest.push_str(&source[cursor..i]);
            let marker = format!("PNCHDGM{}END", blocks.len());
            rest.push_str("\\text{");
            rest.push_str(&marker);
            rest.push('}');
            blocks.push(block);
            cursor = end_byte;
            i = end_byte;
            continue;
        }
        i += ch.len_utf8();
    }

    if blocks.is_empty() {
        return Ok(None);
    }
    rest.push_str(&source[cursor..]);
    let surroundings = rest.trim();
    if blocks.len() == 1 && surroundings == "\\text{PNCHDGM0END}" {
        return Ok(Some(blocks.pop().unwrap()));
    }
    let mut output = formula(surroundings);
    for (idx, block) in blocks.into_iter().enumerate() {
        let marker = format!("PNCHDGM{idx}END");
        let mut parts = output.split(&marker);
        let before = parts.next().ok_or(())?;
        let after = parts.next().ok_or(())?;
        if parts.next().is_some() {
            return Err(());
        }
        if before.matches('⟦').count() != before.matches('⟧').count()
            || before.matches('\u{FDD0}').count() != before.matches('\u{FDD2}').count()
        {
            return Err(());
        }
        let mut joined = String::with_capacity(before.len() + block.len() + after.len());
        joined.push_str(before);
        joined.push_str(&block);
        joined.push_str(after);
        output = joined;
    }
    Ok(Some(output))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id_formula(s: &str) -> String {
        s.to_owned()
    }

    #[test]
    fn compiles_commutative_square_and_picture_graph() {
        let grid = r#"
[row sep=small, column sep=normal]
A \rar["f"] \dar["g"'] & B \dar["h", two heads] \\
C \rar["k", dashed] & D
"#;
        let out = compile_env("tikzcd", grid, &id_formula).expect("tikzcd compiles");
        assert!(out.starts_with("⟦ diagram: {") && out.ends_with("} ⟧"));
        assert!(out.contains("\"grid\":[0.9,2.4]"), "out={out}");
        assert!(out.contains("\"head\":\"two\""), "out={out}");
        assert!(out.contains("\"line\":\"dashed\""), "out={out}");
        assert!(out.contains("\"side\":\"right\""), "out={out}");

        let pic = r#"
[scale=1.5]
\node (a) at (0,0) {$q_0$};
\node (b) at (2,0) {End};
\draw[->] (a) edge[bend left=25] node[above] {$0$} (b);
"#;
        let pout = compile_env("tikzpicture", pic, &id_formula).expect("tikzpicture compiles");
        assert!(pout.contains("\"bend\":25"), "pout={pout}");
        assert!(pout.contains("\"side\":{\"toward\":[0,1]}"), "pout={pout}");
        assert!(
            pout.contains("\\text{End}") || pout.contains("End"),
            "pout={pout}"
        );

        // Literal ⟦ / ⟧ escaped in JSON so outer block delimiter stays balanced.
        let esc = compile_env("tikzcd", r"A \rar & B", &|s| format!("{s}⟧")).unwrap();
        assert!(esc.contains("\\u27e7"), "esc={esc}");
        assert_eq!(esc.matches('⟦').count(), 1, "esc={esc}");
        assert_eq!(esc.matches('⟧').count(), 1, "esc={esc}");
    }

    #[test]
    fn rejects_unsupported_or_degenerate_tikz_gracefully() {
        assert!(compile_env("tikzcd", r"[bad key] A \rar & B", &id_formula).is_none());
        assert!(compile_env("tikzcd", r"A \arrow[r, l] & B", &id_formula).is_none());
        assert!(compile_env("tikzcd", r"A \arrow[r, from=1-1, to=1-1]", &id_formula).is_none());
        assert!(
            compile_env(
                "tikzpicture",
                r"\node (a) at (0,0) {A}; \draw (0,0) circle (1cm);",
                &id_formula
            )
            .is_none()
        );
        assert!(
            compile_env(
                "tikzpicture",
                r"\node (a) at (0,0) {A}; \node (b) at (0,0) {B};",
                &id_formula
            )
            .is_none()
        );
        assert!(
            compile_env(
                "tikzpicture",
                r"\node[circle, draw] (a) at (0,0) {A};",
                &id_formula
            )
            .is_none()
        );
        // Audit Medium-2: trailing escaped \$ must not be accepted as closed math.
        assert!(compile_env("tikzpicture", r"\node (a) at (0,0) {$a\$};", &id_formula).is_none());
        // Mixed between-origins rejected.
        assert!(
            compile_env(
                "tikzcd",
                r"[row sep=2em, between origins, column sep=2em] A \rar & B",
                &id_formula
            )
            .is_none()
        );
        // Control char in formula output rejected.
        assert!(compile_env("tikzcd", "A \\rar & B", &|_| "A\nB".to_owned()).is_none());
        // Color sentinel char in formula output rejected.
        assert!(
            compile_env("tikzcd", "A \\rar & B", &|_| {
                "\u{FDD0}ff0000\u{FDD1}A\u{FDD2}".to_owned()
            })
            .is_none()
        );
        // Budget limits: MAX_CELLS, MAX_ITEMS, and MAX_BLOCK_BYTES.
        let wide_row = (0..=MAX_CELLS)
            .map(|i| format!("A{i}"))
            .collect::<Vec<_>>()
            .join(" & ");
        assert!(compile_env("tikzcd", &wide_row, &id_formula).is_none());
        let many_nodes = (0..=MAX_ITEMS)
            .map(|i| format!("\\node (n{i}) at ({},0) {{A}};", i))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(compile_env("tikzpicture", &many_nodes, &id_formula).is_none());
        let huge_label = "x".repeat(MAX_BLOCK_BYTES);
        assert!(compile_env("tikzcd", "A \\rar & B", &|_| huge_label.clone()).is_none());
        // Deeply nested unclosed delimiters terminate quickly without stack overflow.
        // Audit Low-5: unclosed delimiters (also verify Round 13 escaped punctuation in node_text).
        assert!(
            compile_env(
                "tikzpicture",
                r"\node (a) at (0,0) {PEN\_3 (98\%)};",
                &id_formula
            )
            .is_some_and(|out| out.contains(r"\\text{PEN\\_3 (98\\%)}"))
        );
        assert!(compile_env("tikzpicture", r"\node (a) at (0,0) {PEN_3};", &id_formula).is_none());
        assert!(compile_env("tikzpicture", r"\node (a) at (0,0) {\alpha};", &id_formula).is_none());
        assert!(
            compile_env(
                "tikzpicture",
                r"\node (a) at (0,0) {\$5 \{A \& B\} \#1 2\*3};",
                &id_formula
            )
            .is_some()
        );
        assert!(compile_env("tikzpicture", r"\node (a) at (0,0) {\$a$};", &id_formula).is_none());
        let t0 = std::time::Instant::now();
        let unclosed_braces = "{".repeat(20_000);
        let unclosed_brackets = "[".repeat(20_000);
        assert!(compile_env("tikzcd", &unclosed_braces, &id_formula).is_none());
        assert!(compile_env("tikzcd", &unclosed_brackets, &id_formula).is_none());
        assert!(
            t0.elapsed().as_millis() < 500,
            "unclosed TikZ delimiter scan too slow: {:?}",
            t0.elapsed()
        );
    }
}
