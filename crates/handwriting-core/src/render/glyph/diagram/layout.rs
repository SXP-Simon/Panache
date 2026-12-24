//! 交换图的几何布局：对象定位、态射路径、标签落点，以及按冲突放宽间距。坐标 y 轴向下。
use super::{Glyph, Head, Morphism, Tail};
use crate::text::diagram::{Diagram, Label, Line, Placement, Side};

pub(super) type Point = (f32, f32);

/// TikZ's default Bezier handle length for `bend`, as a fraction of the chord.
const LOOSENESS: f32 = 0.3915;
/// Each round opens the crowded gaps by a few percent.
const ROUNDS: usize = 48;

pub(super) struct Extent {
    half_width: f32,
    top: f32,
    bottom: f32,
}

impl Extent {
    pub(super) fn of(glyph: &Glyph) -> Self {
        Self {
            half_width: if glyph.ink {
                glyph.mask.width() as f32 / 2.
            } else {
                0.
            },
            top: glyph.top.min(0) as f32,
            bottom: glyph.bottom().max(0) as f32,
        }
    }
}

/// Everything the layout needs to know about the writing, in pixels.
pub(super) struct Measures {
    pub(super) size: f32,
    pub(super) label_size: f32,
    /// Height of the mathematical axis relative to the baseline (negative is up).
    pub(super) axis: f32,
    pub(super) barb: f32,
    pub(super) wing: f32,
    pub(super) stroke: f32,
    pub(super) objects: Vec<Extent>,
    pub(super) labels: Vec<Vec<(f32, f32)>>,
}

impl Measures {
    pub(super) fn dash(&self) -> f32 {
        (self.size * 0.30).max(5.).max(4.25 * (self.stroke + 1.))
    }
    fn pad(&self) -> (f32, f32) {
        (self.size * 0.24, self.size * 0.20)
    }
    pub(super) fn separation(&self, line: Line) -> f32 {
        if line == Line::Double {
            (self.wing * 0.42).max(self.stroke + 1.2)
        } else {
            0.
        }
    }
    /// Space between a label and its own arrow.
    fn label_gap(&self) -> f32 {
        self.size * 0.16 + self.stroke / 2.
    }
}

#[derive(Clone, Copy)]
pub(super) struct Rect {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
}

impl Rect {
    fn grown(self, x: f32, y: f32) -> Self {
        Self {
            left: self.left - x,
            top: self.top - y,
            right: self.right + x,
            bottom: self.bottom + y,
        }
    }
    fn corners(self) -> [Point; 4] {
        [
            (self.left, self.top),
            (self.right, self.top),
            (self.right, self.bottom),
            (self.left, self.bottom),
        ]
    }
}

#[derive(Clone, Copy)]
pub(super) struct Frame {
    /// Arrows aim at the mathematical axis, so a row stays level with its formulas.
    pub(super) center: Point,
    ink: Rect,
    border: Rect,
}

impl Frame {
    fn new(center: Point, extent: &Extent, m: &Measures) -> Self {
        let baseline = center.1 - m.axis;
        let ink = Rect {
            left: center.0 - extent.half_width,
            right: center.0 + extent.half_width,
            top: (baseline + extent.top).min(center.1),
            bottom: (baseline + extent.bottom).max(center.1),
        };
        let (x, y) = m.pad();
        Self {
            center,
            ink,
            border: ink.grown(x, y),
        }
    }

    /// Leave a point outside the padded ink alone. For a shifted anchor
    /// inside it, follow the outgoing tangent back to the border.
    fn clip(&self, p: Point, heading: Point) -> Point {
        if !(self.border.left..=self.border.right).contains(&p.0)
            || !(self.border.top..=self.border.bottom).contains(&p.1)
        {
            return p;
        }
        self.exit_from(p, heading)
    }

    /// The point where a ray from the center crosses the border.
    fn exit(&self, heading: Point) -> Point {
        self.exit_from(self.center, heading)
    }

    fn exit_from(&self, (x, y): Point, heading: Point) -> Point {
        let reach = |v: f32, low: f32, high: f32| {
            if v > 1e-6 {
                high / v
            } else if v < -1e-6 {
                low / v
            } else {
                f32::INFINITY
            }
        };
        let t = reach(heading.0, self.border.left - x, self.border.right - x).min(reach(
            heading.1,
            self.border.top - y,
            self.border.bottom - y,
        ));
        offset((x, y), heading, t)
    }
}

pub(super) struct Route {
    pub(super) points: Vec<Point>,
}

impl Route {
    fn between(a: &Frame, b: &Frame, bend: f32, shift: f32, clear: f32) -> Self {
        let chord = unit(a.center, b.center);
        // Turning left on paper is counterclockwise, with y pointing down.
        let turned = |(x, y): Point, degrees: f32| {
            let (sin, cos) = degrees.to_radians().sin_cos();
            (x * cos + y * sin, y * cos - x * sin)
        };
        let left = (chord.1, -chord.0);
        let leave = turned(chord, bend);
        let arrive = turned((-chord.0, -chord.1), -bend);
        // A gentle bend would meet the straight arrow at a small object. Slide
        // its end along the border until both arrowheads can be told apart.
        let anchor = |frame: &Frame, straight: Point, bend: f32| {
            let level = frame.exit(straight);
            (0..=18)
                .map(|i| bend + (90f32.copysign(bend) - bend) * i as f32 / 18.)
                .map(|angle| frame.exit(turned(straight, angle)))
                .find(|p| bend == 0. || length(*p, level) >= clear)
                .unwrap_or_else(|| frame.exit(turned(straight, bend)))
        };
        let start = offset(anchor(a, chord, bend), left, shift);
        let end = offset(anchor(b, (-chord.0, -chord.1), -bend), left, shift);
        let (start, end) = if shift != 0. {
            (a.clip(start, leave), b.clip(end, arrive))
        } else {
            (start, end)
        };
        if bend == 0. {
            return Self {
                points: vec![start, end],
            };
        }
        let handle = LOOSENESS * length(start, end);
        let (c1, c2) = (offset(start, leave, handle), offset(end, arrive, handle));
        let points = (0..=32)
            .map(|i| {
                let t = i as f32 / 32.;
                let u = 1. - t;
                let mix = |a: f32, b: f32, c: f32, d: f32| {
                    u * u * u * a + 3. * u * u * t * b + 3. * u * t * t * c + t * t * t * d
                };
                (
                    mix(start.0, c1.0, c2.0, end.0),
                    mix(start.1, c1.1, c2.1, end.1),
                )
            })
            .collect();
        Self { points }
    }

    pub(super) fn length(&self) -> f32 {
        self.points.windows(2).map(|p| length(p[0], p[1])).sum()
    }

    pub(super) fn at_distance(&self, distance: f32) -> Point {
        let mut left = distance.max(0.);
        for pair in self.points.windows(2) {
            let span = length(pair[0], pair[1]);
            if left <= span && span > 0. {
                return offset(pair[0], unit(pair[0], pair[1]), left);
            }
            left -= span;
        }
        *self.points.last().expect("a route has two ends")
    }

    /// Point and direction of travel at a fraction of the shaft.
    fn station(&self, t: f32) -> (Point, Point) {
        let total = self.length();
        let near = total * 0.02 + 0.5;
        let at = total * t;
        (
            self.at_distance(at),
            unit(
                self.at_distance((at - near).max(0.)),
                self.at_distance((at + near).min(total)),
            ),
        )
    }

    pub(super) fn dense(&self, step: f32) -> Vec<Point> {
        let mut points = vec![self.points[0]];
        for pair in self.points.windows(2) {
            let parts = (length(pair[0], pair[1]) / step).ceil().max(1.);
            points.extend((1..=parts as usize).map(|i| {
                let t = i as f32 / parts;
                (
                    pair[0].0 + (pair[1].0 - pair[0].0) * t,
                    pair[0].1 + (pair[1].1 - pair[0].1) * t,
                )
            }));
        }
        points
    }

    pub(super) fn trimmed(&self, start: f32, end: f32) -> Self {
        let total = self.length();
        // Leave a visible shaft even between two objects that almost touch.
        let ratio = (total * 0.8 / (start + end).max(f32::MIN_POSITIVE)).min(1.);
        let (start, stop) = (start * ratio, total - end * ratio);
        let mut points = vec![self.at_distance(start)];
        let mut traveled = 0.;
        for pair in self.points.windows(2) {
            traveled += length(pair[0], pair[1]);
            if traveled > start && traveled < stop {
                points.push(pair[1]);
            }
        }
        points.push(self.at_distance(stop));
        Self { points }
    }

    /// A parallel copy, `distance` to the left of the direction of travel.
    pub(super) fn shifted(&self, distance: f32) -> Self {
        let last = self.points.len() - 1;
        Self {
            points: (0..=last)
                .map(|i| {
                    let heading = unit(
                        self.points[i.saturating_sub(2)],
                        self.points[(i + 2).min(last)],
                    );
                    offset(self.points[i], (heading.1, -heading.0), distance)
                })
                .collect(),
        }
    }

    /// The parts of the path that are not covered.
    pub(super) fn runs(&self, covered: impl Fn(Point) -> bool) -> Vec<Self> {
        let mut runs = Vec::new();
        let mut run = Vec::new();
        for point in self.dense(1.) {
            if !covered(point) {
                run.push(point);
            } else if run.len() > 1 {
                runs.push(Self {
                    points: std::mem::take(&mut run),
                });
            } else {
                run.clear();
            }
        }
        if run.len() > 1 {
            runs.push(Self { points: run });
        }
        runs
    }

    pub(super) fn dashes(&self, period: f32, ink: f32, strokes: &mut Vec<Vec<Point>>) {
        let total = self.length();
        // Whole dashes at both ends keep the arrowhead attached to its shaft.
        let count = ((total / period - ink).round()).max(1.);
        let period = total / (count + ink);
        for i in 0..=count as usize {
            let start = i as f32 * period;
            strokes.push(self.trimmed_exact(start, start + period * ink));
        }
    }

    fn trimmed_exact(&self, start: f32, stop: f32) -> Vec<Point> {
        let steps = ((stop - start) / 2.).ceil().max(1.) as usize;
        (0..=steps)
            .map(|i| self.at_distance(start + (stop - start) * i as f32 / steps as f32))
            .collect()
    }
}

#[derive(Clone, Copy)]
pub(super) struct Tag {
    pub(super) center: Point,
    /// Counterclockwise turn of the writing in radians.
    pub(super) angle: f32,
    half: Point,
}

impl Tag {
    fn new(
        route: &Route,
        arrow: &Morphism,
        label: &Label,
        at: f32,
        (w, h): (f32, f32),
        m: &Measures,
    ) -> Self {
        let line = arrow.line;
        let half = (w / 2., h / 2.);
        // At pos=0 or 1, growing the grid alone can never uncover a tip.
        // Slide only as far as needed, keeping room for a second chevron.
        let at = if label.side == Side::Center && line != Line::None {
            let length = route.length();
            let reserve = half.0.hypot(half.1) + m.label_gap();
            let start = reserve + if arrow.tail == Tail::None { 0. } else { m.barb };
            let end = reserve
                + match arrow.head {
                    Head::None => 0.,
                    Head::Arrow => m.barb,
                    Head::Two => m.barb * 1.62,
                };
            if length > start + end {
                (at * length).max(start).min(length - end) / length
            } else {
                0.5
            }
        } else {
            at
        };
        let (point, heading) = route.station(at);
        let gap = m.label_gap() + m.separation(line);
        let left = (heading.1, -heading.0);
        if label.sloped {
            // Writing along the arrow always reads from left to right.
            let along = if heading.0 < -1e-3 || (heading.0.abs() <= 1e-3 && heading.1 > 0.) {
                (-heading.0, -heading.1)
            } else {
                heading
            };
            let tag = Self {
                center: point,
                angle: (-along.1).atan2(along.0),
                half,
            };
            let (above, below) = ((along.1, -along.0), (-along.1, along.0));
            let (normal, ahead) = match label.side {
                Side::Center => return tag,
                Side::Left => (left, 0.),
                Side::Right => ((-left.0, -left.1), 0.),
                // `left` and `right` alone would write on the shaft itself.
                Side::Toward(x, y) => (if y < 0 { below } else { above }, f32::from(x)),
            };
            let center = offset(point, along, ahead * (half.0 + gap));
            return Self {
                center: offset(center, normal, half.1 + gap),
                ..tag
            }
            .clear_of(route, point, normal, m, line);
        }
        let reach = |n: Point| half.0 * n.0.abs() + half.1 * n.1.abs() + gap;
        let (center, normal) = match label.side {
            Side::Center => {
                return Self {
                    center: point,
                    angle: 0.,
                    half,
                };
            }
            Side::Left | Side::Right => {
                let side = if label.side == Side::Left { 1. } else { -1. };
                let normal = (left.0 * side, left.1 * side);
                // Beside a level shaft the label is centered on its station. On a
                // slope its near corner moves there, as TikZ's `auto` anchors do.
                let corner = (half.0 * normal.0.signum(), half.1 * normal.1.signum());
                let slide = (corner.0 * heading.0 + corner.1 * heading.1)
                    * (2. * heading.0 * heading.1).abs();
                (
                    offset(offset(point, normal, reach(normal)), heading, slide),
                    normal,
                )
            }
            Side::Toward(x, y) => {
                let (x, y) = (f32::from(x), -f32::from(y));
                let facing = x * left.0 + y * left.1;
                let normal = if facing < 0. {
                    (-left.0, -left.1)
                } else {
                    left
                };
                let center = (point.0 + x * (half.0 + gap), point.1 + y * (half.1 + gap));
                // An anchor such as `above` on a slope may still touch the shaft.
                let clear = (center.0 - point.0) * normal.0 + (center.1 - point.1) * normal.1;
                (
                    offset(center, normal, (reach(normal) - clear).max(0.)),
                    normal,
                )
            }
        };
        Self {
            center,
            angle: 0.,
            half,
        }
        .clear_of(route, point, normal, m, line)
    }

    /// The inside of a bend curves toward the label, so move it off its own arrow.
    /// A label that would drift far from its station needs a longer arrow instead.
    fn clear_of(
        mut self,
        route: &Route,
        station: Point,
        normal: Point,
        m: &Measures,
        line: Line,
    ) -> Self {
        let span = (self.corners().into_iter())
            .map(|corner| length(station, corner))
            .fold(0., f32::max);
        let step = m.size * 0.05;
        for _ in 0..(span * 0.2 / step).ceil() as usize {
            if !self.touches(&route.points, m.label_gap() * 0.8 + m.separation(line)) {
                break;
            }
            self.center = offset(self.center, normal, step);
        }
        self
    }

    pub(super) fn corners(&self) -> [Point; 4] {
        let (sin, cos) = self.angle.sin_cos();
        [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)].map(|(x, y)| {
            let (x, y) = (x * self.half.0, y * self.half.1);
            (
                self.center.0 + x * cos + y * sin,
                self.center.1 - x * sin + y * cos,
            )
        })
    }

    pub(super) fn covers(&self, p: Point, margin: f32) -> bool {
        let (sin, cos) = self.angle.sin_cos();
        let (dx, dy) = (p.0 - self.center.0, p.1 - self.center.1);
        (dx * cos - dy * sin).abs() < self.half.0 + margin
            && (dx * sin + dy * cos).abs() < self.half.1 + margin
    }

    pub(super) fn touches(&self, path: &[Point], clearance: f32) -> bool {
        let corners = self.corners();
        let reach = self.half.0.hypot(self.half.1) + clearance;
        let near = |a: f32, b: f32, c: f32| a.min(b) - reach < c && c < a.max(b) + reach;
        path.windows(2).any(|pair| {
            near(pair[0].0, pair[1].0, self.center.0)
                && near(pair[0].1, pair[1].1, self.center.1)
                && closer_than(&corners, pair, clearance)
        })
    }
}

#[derive(Clone)]
enum Gaps {
    Grid {
        rows: Vec<f32>,
        columns: Vec<f32>,
        centers: bool,
    },
    Plane(f32),
}

/// Something that does not fit, and the space that would relieve it.
pub(super) enum Crowded {
    /// The arrow itself needs more room between its two objects.
    Along(usize),
    /// A label needs room on its own side of the arrow.
    Beside(usize, Point),
    /// Two explicitly placed objects overlap.
    Objects,
}

impl Gaps {
    fn new(diagram: &Diagram, m: &Measures, tightness: f32) -> Self {
        match diagram.placement {
            Placement::Plane => Self::Plane(m.size * tightness),
            Placement::Grid {
                row_gap,
                column_gap,
                centers,
            } => {
                let count = |f: fn(Point) -> f32| {
                    diagram
                        .objects
                        .iter()
                        .map(|o| f(o.at) as usize)
                        .max()
                        .unwrap_or(0)
                };
                Self::Grid {
                    rows: vec![row_gap * m.size * tightness; count(|at| at.0)],
                    columns: vec![column_gap * m.size * tightness; count(|at| at.1)],
                    centers,
                }
            }
        }
    }

    fn widen(&mut self, diagram: &Diagram, crowded: &[Crowded], m: &Measures) {
        let (rows, columns) = match self {
            Self::Plane(unit) => {
                *unit *= 1.04;
                return;
            }
            Self::Grid { rows, columns, .. } => (rows, columns),
        };
        let mut wider = (vec![false; rows.len()], vec![false; columns.len()]);
        for item in crowded {
            let (index, side) = match item {
                Crowded::Along(index) => (*index, None),
                Crowded::Beside(index, side) => (*index, Some(*side)),
                Crowded::Objects => continue,
            };
            let arrow = &diagram.arrows[index];
            let cell = |i: usize| {
                let (r, c) = diagram.objects[i].at;
                (r as usize, c as usize)
            };
            let (a, b) = (cell(arrow.from), cell(arrow.to));
            // A label beside a level or upright arrow needs its neighbor to move away.
            if let Some(side) = side {
                let neighbor = |forward: bool, at: usize, gaps: &mut Vec<bool>| {
                    let gap = if forward { Some(at) } else { at.checked_sub(1) };
                    gap.and_then(|i| gaps.get_mut(i)).map(|g| *g = true)
                };
                let moved = if a.0 == b.0 {
                    neighbor(side.1 > 0., a.0, &mut wider.0)
                } else if a.1 == b.1 {
                    neighbor(side.0 > 0., a.1, &mut wider.1)
                } else {
                    None
                };
                if moved.is_some() {
                    continue;
                }
            }
            wider.0[a.0.min(b.0)..a.0.max(b.0)].fill(true);
            wider.1[a.1.min(b.1)..a.1.max(b.1)].fill(true);
        }
        for (gap, grow) in rows
            .iter_mut()
            .zip(wider.0)
            .chain(columns.iter_mut().zip(wider.1))
        {
            if grow {
                *gap = (*gap * 1.06).max(*gap + m.size * 0.06);
            }
        }
    }

    fn centers(&self, diagram: &Diagram, m: &Measures) -> Vec<Point> {
        let (rows, columns, fixed) = match self {
            Self::Plane(unit) => {
                return diagram
                    .objects
                    .iter()
                    .map(|o| (o.at.0 * unit, -o.at.1 * unit))
                    .collect();
            }
            Self::Grid {
                rows,
                columns,
                centers,
            } => (rows, columns, *centers),
        };
        let (pad_x, pad_y) = m.pad();
        // Room above and below each row's axis, and to either side of each column.
        let mut above = vec![m.size * 0.35; rows.len() + 1];
        let mut below = vec![m.size * 0.35; rows.len() + 1];
        let mut half = vec![m.size * 0.2; columns.len() + 1];
        for (object, extent) in diagram.objects.iter().zip(&m.objects) {
            let (row, column) = (object.at.0 as usize, object.at.1 as usize);
            above[row] = above[row].max(m.axis - extent.top + pad_y);
            below[row] = below[row].max(extent.bottom - m.axis + pad_y);
            half[column] = half[column].max(extent.half_width + pad_x);
        }
        let positions = |gaps: &[f32], before: &[f32], after: &[f32]| {
            let mut at = vec![0.];
            for (i, gap) in gaps.iter().enumerate() {
                let solid = after[i] + before[i + 1];
                at.push(at[i] + if fixed { gap.max(solid) } else { gap + solid });
            }
            at
        };
        let y = positions(rows, &above, &below);
        let x = positions(columns, &half, &half);
        diagram
            .objects
            .iter()
            .map(|o| (x[o.at.1 as usize], y[o.at.0 as usize] + m.axis))
            .collect()
    }
}

pub(super) struct Arrangement {
    pub(super) frames: Vec<Frame>,
    pub(super) routes: Vec<Route>,
    pub(super) tags: Vec<Vec<Tag>>,
    pub(super) single_row: bool,
}

impl Arrangement {
    /// Place everything, then open the gaps that cause collisions until none remain.
    /// A collision no gap can resolve keeps the smallest of the best arrangements.
    /// Explicit coordinates keep their scale while moving a label is enough.
    pub(super) fn settle(diagram: &Diagram, m: &Measures, tightness: f32) -> Self {
        let mut gaps = Gaps::new(diagram, m, tightness);
        let explicit = matches!(diagram.placement, Placement::Plane);
        let mut best = None::<(usize, Self)>;
        for _ in 0..ROUNDS {
            let mut plan = Self::place(diagram, m, &gaps);
            if explicit {
                plan.slide_labels(diagram, m);
            }
            let crowded = plan.crowded(diagram, m);
            if best
                .as_ref()
                .is_none_or(|(least, _)| crowded.len() < *least)
            {
                best = Some((crowded.len(), plan));
            }
            if crowded.is_empty() {
                break;
            }
            gaps.widen(diagram, &crowded, m);
        }
        let (left, mut plan) = best.expect("at least one round");
        if left > 0 && !explicit {
            plan.slide_labels(diagram, m);
        }
        plan
    }

    fn place(diagram: &Diagram, m: &Measures, gaps: &Gaps) -> Self {
        let frames: Vec<_> = gaps
            .centers(diagram, m)
            .into_iter()
            .zip(&m.objects)
            .map(|(center, extent)| Frame::new(center, extent, m))
            .collect();
        let routes: Vec<_> = diagram
            .arrows
            .iter()
            .map(|a| {
                let (from, to) = (&frames[a.from], &frames[a.to]);
                Route::between(from, to, a.bend, a.shift * m.size, m.wing * 2.6)
            })
            .collect();
        let tags = diagram
            .arrows
            .iter()
            .zip(&routes)
            .zip(&m.labels)
            .map(|((arrow, route), sizes)| {
                arrow
                    .labels
                    .iter()
                    .zip(sizes)
                    .map(|(label, size)| Tag::new(route, arrow, label, label.at, *size, m))
                    .collect()
            })
            .collect();
        Self {
            frames,
            routes,
            tags,
            single_row: matches!(gaps, Gaps::Grid { rows, .. } if rows.is_empty()),
        }
    }

    /// Width and height of the whole picture.
    pub(super) fn extent(&self) -> Point {
        let points = (self.frames.iter().flat_map(|f| f.ink.corners()))
            .chain(self.routes.iter().flat_map(|r| r.points.iter().copied()))
            .chain(self.tags.iter().flatten().flat_map(Tag::corners));
        let (low, high) = points.fold(
            ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN)),
            |(low, high), p| {
                (
                    (low.0.min(p.0), low.1.min(p.1)),
                    (high.0.max(p.0), high.1.max(p.1)),
                )
            },
        );
        (high.0 - low.0, high.1 - low.1)
    }

    pub(super) fn crowded(&self, diagram: &Diagram, m: &Measures) -> Vec<Crowded> {
        let mut found = Vec::new();
        for (i, a) in self.frames.iter().enumerate() {
            for b in &self.frames[..i] {
                if matches!(diagram.placement, Placement::Plane)
                    && closer_than(&a.border.corners(), &b.border.corners(), 0.)
                {
                    found.push(Crowded::Objects);
                }
            }
        }
        for (index, arrow) in diagram.arrows.iter().enumerate() {
            if arrow.line != Line::None {
                let route = &self.routes[index];
                let chord = unit(self.frames[arrow.from].center, self.frames[arrow.to].center);
                let heading = unit(route.points[0], *route.points.last().expect("two ends"));
                let forward = chord.0 * heading.0 + chord.1 * heading.1 > 0.;
                let struck = arrow.bend != 0.
                    && self.frames.iter().enumerate().any(|(i, frame)| {
                        i != arrow.from
                            && i != arrow.to
                            && route
                                .points
                                .windows(2)
                                .any(|pair| closer_than(&frame.ink.corners(), pair, m.size * 0.08))
                    });
                if !forward || route.length() < m.barb + m.size * 0.55 || struck {
                    found.push(Crowded::Along(index));
                }
            }
            for k in 0..self.tags[index].len() {
                self.crowded_label(diagram, m, index, k, &mut found);
            }
        }
        found
    }

    fn crowded_label(
        &self,
        diagram: &Diagram,
        m: &Measures,
        index: usize,
        k: usize,
        found: &mut Vec<Crowded>,
    ) {
        let arrow = &diagram.arrows[index];
        let label = &arrow.labels[k];
        let tag = &self.tags[index][k];
        let corners = tag.corners();
        let (point, _) = self.routes[index].station(label.at);
        let side = (tag.center.0 - point.0, tag.center.1 - point.1);
        for (i, frame) in self.frames.iter().enumerate() {
            if closer_than(&corners, &frame.ink.corners(), m.size * 0.10) {
                found.push(if i == arrow.from || i == arrow.to {
                    Crowded::Along(index)
                } else {
                    Crowded::Beside(index, side)
                });
            }
        }
        // A description masks the shaft only. Never hide the direction of travel.
        if label.side == Side::Center && arrow.line != Line::None {
            let mut marks = Vec::new();
            super::endpoints(arrow, &self.routes[index], m, &mut marks);
            if marks.iter().any(|mark| tag.touches(mark, m.label_gap())) {
                found.push(Crowded::Along(index));
            }
        }
        for (other, route) in self.routes.iter().enumerate() {
            let rival = &diagram.arrows[other];
            // Only a label centered on its own arrow interrupts it.
            if (other != index || label.side != Side::Center)
                && rival.line != Line::None
                && tag.touches(
                    &route.points,
                    m.size * 0.07 + m.separation(rival.line) + m.stroke / 2.,
                )
            {
                let parallel = [rival.from, rival.to].contains(&arrow.from)
                    && [rival.from, rival.to].contains(&arrow.to);
                found.push(if parallel || self.overhangs(index, k) {
                    Crowded::Along(index)
                } else {
                    Crowded::Beside(index, side)
                });
            }
        }
        for (other, tags) in self.tags.iter().enumerate() {
            for (n, neighbor) in tags.iter().enumerate() {
                if (other, n) != (index, k)
                    && closer_than(&corners, &neighbor.corners(), m.size * 0.12)
                {
                    // The label that outgrows its own arrow is the one to relieve.
                    if self.overhangs(index, k) {
                        found.push(Crowded::Along(index));
                    } else if !self.overhangs(other, n) {
                        found.push(Crowded::Beside(index, side));
                    }
                }
            }
        }
    }

    /// Whether a label is longer than the shaft it belongs to.
    fn overhangs(&self, index: usize, k: usize) -> bool {
        let points = &self.routes[index].points;
        let (a, b) = (points[0], points[points.len() - 1]);
        let (heading, half) = (unit(a, b), self.tags[index][k].half);
        2. * (half.0 * heading.0.abs() + half.1 * heading.1.abs()) > length(a, b)
    }

    /// Labels that collide may move a little along their own arrow.
    fn slide_labels(&mut self, diagram: &Diagram, m: &Measures) {
        for (index, arrow) in diagram.arrows.iter().enumerate() {
            for (k, label) in arrow.labels.iter().enumerate() {
                let collisions = |plan: &Self| {
                    let mut found = Vec::new();
                    plan.crowded_label(diagram, m, index, k, &mut found);
                    found.len()
                };
                let original = self.tags[index][k];
                let mut best = (collisions(self), original);
                for step in [-0.07, 0.07, -0.14, 0.14, -0.21, 0.21] {
                    if best.0 == 0 {
                        break;
                    }
                    let at = (label.at + step).clamp(0.08, 0.92);
                    let size = m.labels[index][k];
                    self.tags[index][k] = Tag::new(&self.routes[index], arrow, label, at, size, m);
                    let count = collisions(self);
                    if count < best.0 {
                        best = (count, self.tags[index][k]);
                    }
                }
                self.tags[index][k] = best.1;
            }
        }
    }
}

pub(super) fn offset(p: Point, heading: Point, distance: f32) -> Point {
    (p.0 + heading.0 * distance, p.1 + heading.1 * distance)
}

fn length(a: Point, b: Point) -> f32 {
    (b.0 - a.0).hypot(b.1 - a.1)
}

pub(super) fn unit(a: Point, b: Point) -> Point {
    let span = length(a, b);
    if span < 1e-6 {
        (1., 0.)
    } else {
        ((b.0 - a.0) / span, (b.1 - a.1) / span)
    }
}

pub(super) fn distance_to_segment(p: Point, a: Point, b: Point) -> f32 {
    let heading = unit(a, b);
    let along = (p.0 - a.0) * heading.0 + (p.1 - a.1) * heading.1;
    length(p, offset(a, heading, along.clamp(0., length(a, b))))
}

/// Separating-axis test for convex outlines; a segment is an outline with two points.
pub(super) fn closer_than(a: &[Point], b: &[Point], clearance: f32) -> bool {
    let span = |shape: &[Point], axis: Point| {
        shape
            .iter()
            .map(|p| p.0 * axis.0 + p.1 * axis.1)
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), v| {
                (low.min(v), high.max(v))
            })
    };
    ![a, b].into_iter().any(|shape| {
        shape
            .iter()
            .zip(shape.iter().cycle().skip(1))
            .take(shape.len())
            .any(|(p, q)| {
                let edge = unit(*p, *q);
                let axis = (edge.1, -edge.0);
                let ((a0, a1), (b0, b1)) = (span(a, axis), span(b, axis));
                (b0 - a1).max(a0 - b1) >= clearance
            })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shifted_diagonals_leave_tall_nodes_at_the_padded_border() {
        let frame = |x: f32| {
            let ink = Rect {
                left: x - 20.,
                right: x + 20.,
                top: x - 70.,
                bottom: x + 70.,
            };
            Frame {
                center: (x, x),
                ink,
                border: ink.grown(11., 10.),
            }
        };
        for shift in [-23., 23.] {
            let route = Route::between(&frame(0.), &frame(220.), 0., shift, 12.);
            let (start, end) = (route.points[0], route.points[1]);
            assert!(start.0 >= 31. - 0.001 && end.0 <= 189. + 0.001);
            assert!((start.0 - start.1 - shift * 2_f32.sqrt()).abs() < 0.001);
        }
    }
}
