//! 2026-10-22：电路作为刚性手写结构，统一笔宽、精确端点，不抖动拓扑连接。
use super::*;
use crate::text::circuit::{Circuit, Point};
use rand::RngExt;
use rand_chacha::ChaCha8Rng;
use std::f32::consts::{PI, TAU};

mod branch;
mod flowchart;
mod ports;
pub(super) use flowchart::pen_width as text_pen_width;
use ports::PortRings;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Stroke {
    Pen,
    OpenPort { x: i32, y: i32 },
    DotFill { x: i32, y: i32, radius: i32 },
    ClippedFill,
}
type CircuitPath = (Vec<(i32, i32)>, Stroke);

struct Drawing {
    paths: Vec<CircuitPath>,
    scale: f32,
    arrow_size: f32,
    naturalness: f32,
    fine30: bool,
    rng: ChaCha8Rng,
    holes: Vec<Point>,
    contacts: Vec<Point>,
}
impl Drawing {
    fn random_unit(&mut self) -> f32 {
        self.rng.random::<f32>()
    }
    fn point(&self, p: Point) -> (i32, i32) {
        (
            (p.0 * self.scale).round() as i32,
            (-p.1 * self.scale).round() as i32,
        )
    }
    fn plot(&mut self, circuit: &Circuit, i: usize, sketched: bool) {
        let points = &circuit.plots[i];
        let dash = circuit.plot_dashes.get(i).copied().unwrap_or_default();
        if let [a, b] = points.as_slice() {
            if dash.is_dashed() {
                self.dashed_line(*a, *b, dash, false);
            } else {
                self.line(*a, *b);
            }
        } else if sketched && circuit.coordinate_plots.contains(&i) {
            // Draw between measurements, never perturb the measurements.
            // line() also pins any T contacts along the segment.
            for pair in points.windows(2) {
                self.line(pair[0], pair[1]);
            }
        } else if dash.is_dashed() {
            self.dashed_path(points.clone(), dash);
        } else {
            self.smooth_curve(points.clone());
        }
    }
    fn smooth_curve(&mut self, points: Vec<Point>) {
        if points.len() < 2 {
            return;
        }
        if !self.fine30 || self.naturalness == 0. {
            self.path(points);
            return;
        }
        let raw: Vec<(i32, i32)> = points.iter().map(|&p| self.point(p)).collect();
        let mut arc = Vec::with_capacity(raw.len());
        let mut total = 0.0f32;
        arc.push(0.0);
        for pair in raw.windows(2) {
            total += ((pair[1].0 - pair[0].0) as f32).hypot((pair[1].1 - pair[0].1) as f32);
            arc.push(total);
        }
        if total < 12.0 {
            self.path(points);
            return;
        }
        let max_dev = (self.scale * 0.026).min(1.85);
        let dev = (total * 0.014).min(max_dev) * self.naturalness;
        let phase1 = self.rng.random::<f32>() * TAU;
        let phase2 = self.rng.random::<f32>() * TAU;
        let contact_pts: Vec<(i32, i32)> = self.contacts.iter().map(|&p| self.point(p)).collect();
        let mut screen_points = Vec::with_capacity(raw.len());
        for (i, &p) in raw.iter().enumerate() {
            if i == 0 || i + 1 == raw.len() || contact_pts.contains(&p) {
                screen_points.push(p);
                continue;
            }
            let prev = raw[i - 1];
            let next = raw[i + 1];
            let dx = (next.0 - prev.0) as f32;
            let dy = (next.1 - prev.1) as f32;
            let len = dx.hypot(dy).max(1.0);
            let nx = -dy / len;
            let ny = dx / len;
            let s = arc[i] / total;
            let mut pin = (s * PI).sin();
            if !contact_pts.is_empty() {
                let min_d = contact_pts
                    .iter()
                    .map(|c| ((p.0 - c.0) as f32).hypot((p.1 - c.1) as f32))
                    .fold(f32::INFINITY, f32::min);
                pin *= (min_d / 14.0).clamp(0.0, 1.0);
            }
            let wobble = (0.72 * (s * 2.0 * PI + phase1).sin()
                + 0.28 * (s * 3.0 * PI + phase2).sin())
                * pin
                * dev;
            screen_points.push((
                (p.0 as f32 + nx * wobble).round() as i32,
                (p.1 as f32 + ny * wobble).round() as i32,
            ));
        }
        self.paths.push((screen_points, Stroke::Pen));
    }
    fn path(&mut self, points: Vec<Point>) {
        if points.len() < 2 {
            return;
        }
        let mut screen_points: Vec<(i32, i32)> = Vec::new();
        let max_dev = (self.scale * 0.03).min(2.25);
        for pair in points.windows(2) {
            let (p1, p2) = (self.point(pair[0]), self.point(pair[1]));
            let dx = (p2.0 - p1.0) as f32;
            let dy = (p2.1 - p1.1) as f32;
            let dist = dx.hypot(dy);
            if dist < 16.0 {
                if screen_points.is_empty() {
                    screen_points.push(p1);
                }
                screen_points.push(p2);
                continue;
            }
            let nx = -dy / dist;
            let ny = dx / dist;
            let phase1 = self.rng.random::<f32>() * TAU;
            let phase2 = self.rng.random::<f32>() * TAU;
            let dev = (dist * 0.022).min(max_dev) * self.naturalness;
            let steps = (dist / 9.0).round().max(3.0) as usize;
            if screen_points.is_empty() {
                screen_points.push(p1);
            }
            for i in 1..steps {
                let t = i as f32 / steps as f32;
                let envelope = (t * PI).sin();
                let wobble = (0.75 * (t * 2.0 * PI + phase1).sin()
                    + 0.25 * (t * 3.0 * PI + phase2).sin())
                    * envelope
                    * dev;
                let x = (p1.0 as f32 + dx * t + nx * wobble).round() as i32;
                let y = (p1.1 as f32 + dy * t + ny * wobble).round() as i32;
                screen_points.push((x, y));
            }
            screen_points.push(p2);
        }
        self.paths.push((screen_points, Stroke::Pen));
    }
    fn line(&mut self, a: Point, b: Point) {
        // 2026-10-23：长导线中间的 T 形分支同样固定，避免微扰把接点画离母线。
        let dx = b.0 - a.0;
        let dy = b.1 - a.1;
        let length_squared = dx * dx + dy * dy;
        let mut interior = Vec::new();
        if length_squared > 0. {
            for point in &self.contacts {
                let px = point.0 - a.0;
                let py = point.1 - a.1;
                let t = (px * dx + py * dy) / length_squared;
                let cross = px * dy - py * dx;
                if t > 0. && t < 1. && cross.abs() <= length_squared.sqrt() * 0.00001 {
                    interior.push((t, *point));
                }
            }
        }
        interior.sort_by(|a, b| a.0.total_cmp(&b.0));
        interior.dedup_by(|a, b| a.1 == b.1);
        let points = std::iter::once(a)
            .chain(interior.into_iter().map(|(_, point)| point))
            .chain(std::iter::once(b))
            .collect();
        self.path(points);
    }
    fn line_through(&mut self, a: Point, contact: Point, b: Point) {
        self.line(a, contact);
        self.line(contact, b);
    }
    fn dash_metrics(&self, style: crate::text::circuit::DashStyle) -> (f32, f32) {
        match style {
            crate::text::circuit::DashStyle::DenselyDashed => (
                (self.scale * 0.11).clamp(4.0, 10.0) / self.scale,
                (self.scale * 0.065).clamp(2.8, 6.5) / self.scale,
            ),
            _ => (
                (self.scale * 0.19).clamp(7.5, 19.0) / self.scale,
                (self.scale * 0.12).clamp(5.0, 12.0) / self.scale,
            ),
        }
    }
    fn dash_stroke(&mut self, a: Point, b: Point) {
        if !self.fine30 || self.naturalness == 0. {
            self.path(vec![a, b]);
            return;
        }
        let dx = b.0 - a.0;
        let dy = b.1 - a.1;
        let len = dx.hypot(dy).max(1e-5);
        let nx = -dy / len;
        let ny = dx / len;
        let bow = (self.rng.random::<f32>() * 2.0 - 1.0)
            * (len * 0.045).min(0.9 / self.scale.max(1.))
            * self.naturalness;
        let mid = Point((a.0 + b.0) * 0.5 + nx * bow, (a.1 + b.1) * 0.5 + ny * bow);
        self.path(vec![a, mid, b]);
    }
    fn dashed_line(
        &mut self,
        a: Point,
        b: Point,
        style: crate::text::circuit::DashStyle,
        ensure_end: bool,
    ) {
        let dx = b.0 - a.0;
        let dy = b.1 - a.1;
        let len = dx.hypot(dy);
        if len <= 0. {
            return;
        }
        let (dash, gap) = self.dash_metrics(style);
        let ux = dx / len;
        let uy = dy / len;
        if ensure_end {
            if len <= dash {
                self.dash_stroke(a, b);
                return;
            }
            let count = ((len + gap) / (dash + gap)).round().max(2.0);
            let step = (len - dash) / (count - 1.0);
            let actual_dash = dash.min(step * 0.65);
            let adjusted_step = (len - actual_dash) / (count - 1.0);
            for i in 0..count as usize {
                let jitter = if self.fine30 && i + 1 < count as usize {
                    1.0 + (self.rng.random::<f32>() * 2.0 - 1.0) * 0.08 * self.naturalness
                } else {
                    1.0
                };
                let start = (i as f32 * adjusted_step).min(len);
                let end = (start + actual_dash * jitter).min(len);
                if end > start {
                    self.dash_stroke(
                        Point(a.0 + ux * start, a.1 + uy * start),
                        Point(a.0 + ux * end, a.1 + uy * end),
                    );
                }
            }
            return;
        }
        let mut pos = 0.0f32;
        while pos < len {
            let jitter = if self.fine30 {
                1.0 + (self.rng.random::<f32>() * 2.0 - 1.0) * 0.08 * self.naturalness
            } else {
                1.0
            };
            let end = (pos + dash * jitter).min(len);
            if end > pos {
                self.dash_stroke(
                    Point(a.0 + ux * pos, a.1 + uy * pos),
                    Point(a.0 + ux * end, a.1 + uy * end),
                );
            }
            pos += dash * jitter + gap;
        }
    }
    fn dashed_path(&mut self, points: Vec<Point>, style: crate::text::circuit::DashStyle) {
        if points.len() < 2 {
            return;
        }
        let (dash, gap) = self.dash_metrics(style);
        let mut drawing = true;
        let mut remain = dash;
        let mut current = vec![points[0]];
        for pair in points.windows(2) {
            let (mut p0, p1) = (pair[0], pair[1]);
            let mut seg_len = (p1.0 - p0.0).hypot(p1.1 - p0.1);
            while seg_len > 1e-5 {
                if seg_len <= remain {
                    if drawing {
                        current.push(p1);
                    }
                    remain -= seg_len;
                    break;
                }
                let t = remain / seg_len;
                let mid = Point(p0.0 + (p1.0 - p0.0) * t, p0.1 + (p1.1 - p0.1) * t);
                if drawing {
                    current.push(mid);
                    if current.len() >= 2 {
                        let seg = std::mem::take(&mut current);
                        if seg.len() == 2 {
                            self.dash_stroke(seg[0], seg[1]);
                        } else {
                            self.smooth_curve(seg);
                        }
                    } else {
                        current.clear();
                    }
                    drawing = false;
                    remain = gap;
                } else {
                    current.clear();
                    current.push(mid);
                    drawing = true;
                    let jitter = if self.fine30 {
                        1.0 + (self.rng.random::<f32>() * 2.0 - 1.0) * 0.08 * self.naturalness
                    } else {
                        1.0
                    };
                    remain = dash * jitter;
                }
                p0 = mid;
                seg_len = (p1.0 - p0.0).hypot(p1.1 - p0.1);
            }
        }
        if drawing && current.len() >= 2 {
            if current.len() == 2 {
                self.dash_stroke(current[0], current[1]);
            } else {
                self.smooth_curve(current);
            }
        }
    }
    fn contact_circle(&mut self, c: Point, r: f32, contact_angle: f32) {
        let points = self.circle_points(c, r, contact_angle);
        self.paths.push((points, Stroke::Pen));
    }
    fn circle_points(&mut self, c: Point, r: f32, contact_angle: f32) -> Vec<(i32, i32)> {
        // 2026-10-23：只在端子之间扰动，任意方向的引线端点都与圆周精确重合。
        let radius = (r * self.scale).round().max(1.0);
        let p1 = self.rng.random::<f32>() * TAU;
        let p2 = self.rng.random::<f32>() * TAU;
        let w_dev = (radius * 0.022).clamp(0.4, 1.2) * self.naturalness;
        let steps = 40;
        let mut screen_points = Vec::new();
        for i in 0..steps {
            let local = i as f32 * 2.0 * PI / steps as f32;
            let ang = local + contact_angle;
            let envelope = (local * 2.).sin().powi(2);
            let dr =
                (0.7 * (ang * 2.0 + p1).sin() + 0.3 * (ang * 3.0 + p2).sin()) * w_dev * envelope;
            let rr = r + dr / self.scale;
            screen_points.push(self.point(Point(c.0 + rr * ang.cos(), c.1 + rr * ang.sin())));
        }
        if let Some(&first) = screen_points.first() {
            screen_points.push(first);
        }
        screen_points
    }
    fn dot(&mut self, c: Point, open: bool) {
        if open {
            self.holes.push(c);
        } else {
            let radius = (self.scale * 0.055).round().max(2.) as i32;
            let (x, y) = self.point(c);
            for dy in -radius..=radius {
                let dx = ((radius * radius - dy * dy) as f32).sqrt().round() as i32;
                self.paths.push((
                    vec![(x - dx, y + dy), (x + dx, y + dy)],
                    Stroke::DotFill { x, y, radius },
                ));
            }
        }
    }
    fn finish(mut self, mut ports: Option<&mut PortRings>) -> Vec<CircuitPath> {
        // 2026-10-22：在合成前裁剪空心端口内的导线；保持透明背景与真实拓扑。
        for center in &self.holes {
            let (cx, cy) = self.point(*center);
            let radius = (self.scale * 0.055).max(2.);
            let mut port = ports
                .as_deref_mut()
                .map(|ports| ports.entry((cx, cy)).or_default());
            let mut paths: Vec<CircuitPath> = Vec::new();
            for (points, thickness) in self.paths {
                // For intersecting ports, keep the exact clipped scanlines
                // in residual ink. Recreating a full disk would seal a hole.
                let thickness = match thickness {
                    Stroke::DotFill { x, y, radius: r }
                        if ((x - cx) as f32).hypot((y - cy) as f32) <= r as f32 + radius + 0.5 =>
                    {
                        Stroke::ClippedFill
                    }
                    _ => thickness,
                };
                // Clip this pen movement without lifting at every sample.
                let first = paths.len();
                for pair in points.windows(2) {
                    let (a, b) = (pair[0], pair[1]);
                    let dx = (b.0 - a.0) as f32;
                    let dy = (b.1 - a.1) as f32;
                    let fx = (a.0 - cx) as f32;
                    let fy = (a.1 - cy) as f32;
                    let aa = dx * dx + dy * dy;
                    if aa == 0. {
                        continue;
                    }
                    let bb = 2. * (fx * dx + fy * dy);
                    let cc = fx * fx + fy * fy - radius * radius;
                    let delta = bb * bb - 4. * aa * cc;
                    let intervals = if delta <= 0. {
                        if cc >= 0. { vec![(0., 1.)] } else { Vec::new() }
                    } else {
                        let low = ((-bb - delta.sqrt()) / (2. * aa)).clamp(0., 1.);
                        let high = ((-bb + delta.sqrt()) / (2. * aa)).clamp(0., 1.);
                        let mut intervals = Vec::new();
                        if low > 0. {
                            intervals.push((0., low));
                        }
                        if high < 1. {
                            intervals.push((high, 1.));
                        }
                        intervals
                    };
                    for (low, high) in intervals {
                        let point = |t: f32| {
                            (
                                (a.0 as f32 + dx * t).round() as i32,
                                (a.1 as f32 + dy * t).round() as i32,
                            )
                        };
                        let (a, b) = (point(low), point(high));
                        if let Some(port) = &mut port
                            && thickness == Stroke::Pen
                        {
                            if low > 0. {
                                port.insert(a);
                            }
                            if high < 1. {
                                port.insert(b);
                            }
                        }
                        if let Some((line, _)) = paths[first..].last_mut()
                            && line.last() == Some(&a)
                        {
                            line.push(b);
                        } else {
                            paths.push((vec![a, b], thickness));
                        }
                    }
                }
            }
            self.paths = paths;
        }
        for center in self.holes.clone() {
            let (x, y) = self.point(center);
            let points = self.circle_points(center, 0.055, 0.);
            self.paths.push((points, Stroke::OpenPort { x, y }));
        }
        self.paths
    }
    fn arrow(&mut self, a: Point, b: Point) {
        self.line(a, b);
        self.arrowhead(a, b);
    }
    fn arrowhead(&mut self, a: Point, b: Point) {
        let dx = b.0 - a.0;
        let dy = b.1 - a.1;
        let len = dx.hypot(dy);
        if len > 0. {
            let ux = dx / len;
            let uy = dy / len;
            let back = self.arrow_size.min(len * 0.45);
            let wing = back * 0.47;
            self.path(vec![
                Point(b.0 - ux * back - uy * wing, b.1 - uy * back + ux * wing),
                b,
                Point(b.0 - ux * back + uy * wing, b.1 - uy * back - ux * wing),
            ]);
        }
    }
}
// 2026-11-22：按字体采样的小数笔宽覆盖像素，避免整数笔刷把两像素线扩成三像素。
fn pen_paths(
    paths: Vec<CircuitPath>,
    width: f32,
    pen_offset: f32,
    mut ports: Option<PortRings>,
) -> Result<Option<Glyph>> {
    let record_paths = ports.is_some();
    let mut points = paths.iter().flat_map(|(points, _)| points);
    let Some(&(x, y)) = points.next() else {
        return Ok(None);
    };
    let (x0, y0, x1, y1) = points.fold((x, y, x, y), |b, &(x, y)| {
        (b.0.min(x), b.1.min(y), b.2.max(x), b.3.max(y))
    });
    let pad = (width * 0.5 + 0.5).ceil() as i32;
    let (left, top) = (x0 - pad, y0 - pad);
    let (w, h) = ((x1 - left + pad + 1) as u32, (y1 - top + pad + 1) as u32);
    Glyphs::check_size(w, h)?;
    let mut mask = GrayImage::new(w, h);
    let mut native = super::native::Recorder::new(record_paths);
    // A terminal can be specified on both adjacent branches. Keep every
    // raster pass (including its seeded wobble), but plot that terminal once.
    // The set is local to this circuit. Never coalesce ordinary pen paths.
    let mut terminals = std::collections::BTreeSet::new();
    for (points, pen) in paths {
        let diameter = match pen {
            Stroke::Pen | Stroke::OpenPort { .. } => width,
            Stroke::DotFill { .. } | Stroke::ClippedFill => 1.,
        };
        let offset = if matches!(pen, Stroke::Pen | Stroke::OpenPort { .. }) {
            pen_offset
        } else {
            0.
        };
        // Record the disk once, on its centre row. Keep painting every
        // scanline below so normal rendering and layout are unchanged.
        let mut residual = if let Stroke::DotFill { x, y, radius } = pen {
            if record_paths && points[0].1 == y && terminals.insert(pen) {
                native.dot((x - left) as f32, (y - top) as f32, radius as f32 + 0.5);
            }
            None
        } else if let Stroke::OpenPort { x, y } = pen {
            let ring = ports.as_mut().and_then(|p| p.remove(&(x, y)));
            match ring.map(|contacts| ports::pinned(&points, contacts)) {
                // A detached ring can fit in one pixel. Trace its actual
                // impression and keep the other wires in their native form.
                Some(ring) if ring.windows(2).all(|p| p[0] == p[1]) => native.raster((w, h)),
                Some(ring) => {
                    native.line(
                        ring.into_iter()
                            .map(|(u, v)| (u - left as f32 + offset, v - top as f32 + offset)),
                    );
                    None
                }
                None => None,
            }
        } else if record_paths
            && (matches!(pen, Stroke::ClippedFill)
                || points.windows(2).all(|pair| pair[0] == pair[1]))
        {
            native.raster((w, h))
        } else {
            native.line(
                points
                    .iter()
                    .map(|&(x, y)| ((x - left) as f32 + offset, (y - top) as f32 + offset)),
            );
            None
        };
        for pair in points.windows(2) {
            let a = (pair[0].0 - left, pair[0].1 - top);
            let b = (pair[1].0 - left, pair[1].1 - top);
            super::stroke::draw(&mut mask, a, b, diameter, offset, true);
            if let Some(extra) = residual.as_deref_mut() {
                super::stroke::draw(extra, a, b, diameter, offset, true);
            }
        }
    }
    Ok(Some(Glyphs::trim(Glyph {
        native: native.finish(),
        mask,
        advance: 0.,
        left,
        top,
        ink: true,
    })))
}
impl Glyphs<'_> {
    pub(super) fn circuit(&mut self, circuit: &Circuit, size: f32, depth: usize) -> Result<Glyph> {
        let mut bounds = (
            f32::INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
        );
        for p in circuit
            .segments
            .iter()
            .flat_map(|s| [s.start, s.end])
            .chain(circuit.plots.iter().flatten().copied())
            .chain(
                circuit
                    .decorations
                    .iter()
                    .filter(|_| {
                        circuit.flowchart || !circuit.plots.is_empty() || circuit.positioned_nodes
                    })
                    .map(|d| d.point),
            )
        {
            bounds.0 = bounds.0.min(p.0);
            bounds.1 = bounds.1.min(p.1);
            bounds.2 = bounds.2.max(p.0);
            bounds.3 = bounds.3.max(p.1);
        }
        let span = (bounds.2 - bounds.0).max(bounds.3 - bounds.1).max(1.);
        let scale = (size * 1.75).clamp(10., 160.).min(1800. / span);
        let standard = self.pen.thickness(size);
        let width = if circuit.flowchart {
            flowchart::pen_width(self.book.primary(), size, standard)
        } else {
            standard
        };
        let mut draw = Drawing {
            paths: Vec::new(),
            scale,
            arrow_size: if circuit.flowchart {
                (width * 4. / scale).max(0.20)
            } else {
                0.13
            },
            naturalness: self.pen.naturalness,
            fine30: self.written_fine30,
            rng: self.next_drawing_rng(),
            holes: Vec::new(),
            contacts: circuit
                .segments
                .iter()
                .flat_map(|s| [s.start, s.end])
                .chain(circuit.decorations.iter().map(|d| d.point))
                .collect(),
        };
        let mut children = Vec::new();
        let nodes = if circuit.flowchart {
            flowchart::nodes(self, circuit, &draw, size, depth, &mut children)?
        } else {
            Vec::new()
        };
        let outward = self.outward_circuit_labels;
        let mut labels: Vec<(String, Point, i32, i32)> = Vec::new();
        for i in 0..circuit.plots.len() {
            draw.plot(circuit, i, self.sketched_lines);
        }
        for segment in &circuit.segments {
            if circuit.flowchart && segment.kind == "short" {
                let segment = flowchart::clip(segment, &nodes)?;
                draw.contacts.extend([segment.start, segment.end]);
                branch::draw(&mut draw, &segment, circuit.american, outward, &mut labels)?;
            } else {
                branch::draw(&mut draw, segment, circuit.american, outward, &mut labels)?;
            }
        }
        for node in &nodes {
            node.outline(&mut draw);
        }
        for decoration in &circuit.decorations {
            let p = decoration.point;
            match decoration.kind.as_str() {
                "circle" | "ellipse" | "rectangle" | "diamond" => {}
                "circ" => draw.dot(p, false),
                "ocirc" => draw.dot(p, true),
                "ground" => {
                    draw.line(p, Point(p.0, p.1 - 0.18));
                    for i in 0..3 {
                        let h = 0.2 - i as f32 * 0.06;
                        let y = p.1 - 0.18 - i as f32 * 0.07;
                        draw.line_through(Point(p.0 - h, y), Point(p.0, y), Point(p.0 + h, y));
                    }
                }
                "rground" => {
                    draw.line(p, Point(p.0, p.1 - 0.18));
                    draw.path(vec![
                        Point(p.0 - 0.2, p.1 - 0.18),
                        Point(p.0, p.1 - 0.48),
                        Point(p.0 + 0.2, p.1 - 0.18),
                        Point(p.0, p.1 - 0.18),
                        Point(p.0 - 0.2, p.1 - 0.18),
                    ]);
                }
                _ => {
                    // `open` has no component body so it stays at the wire clearance (0.16).
                    let step = if outward {
                        let vertical_anchor =
                            decoration.kind.contains("above") || decoration.kind.contains("below");
                        let above = decoration.kind.contains("above");
                        circuit
                            .segments
                            .iter()
                            .find_map(|s| {
                                if matches!(s.kind.as_str(), "short" | "open") {
                                    return None;
                                }
                                if ((s.start.0 + s.end.0) / 2. - p.0).abs() > 1e-4
                                    || ((s.start.1 + s.end.1) / 2. - p.1).abs() > 1e-4
                                {
                                    return None;
                                }
                                let dx = s.end.0 - s.start.0;
                                let dy = s.end.1 - s.start.1;
                                let len = dx.hypot(dy);
                                if vertical_anchor && len > 0. && (dy / len).abs() <= 0.5 {
                                    let positive_side = if dx >= 0. { above } else { !above };
                                    Some(branch::horizontal_clearance(&s.kind, positive_side))
                                } else {
                                    Some(0.34)
                                }
                            })
                            .unwrap_or(0.16)
                    } else {
                        0.16
                    };
                    let pos = if outward {
                        match decoration.kind.as_str() {
                            "above" => Point(p.0, p.1 + step),
                            "below" => Point(p.0, p.1 - step),
                            "left" => Point(p.0 - 0.45, p.1),
                            "above left" => Point(p.0 - 0.35, p.1 + step),
                            "above right" => Point(p.0 + 0.35, p.1 + step),
                            "below left" => Point(p.0 - 0.35, p.1 - step),
                            "below right" => Point(p.0 + 0.35, p.1 - step),
                            "right" => Point(p.0 + 0.45, p.1),
                            _ => p,
                        }
                    } else {
                        match decoration.kind.as_str() {
                            "above" => Point(p.0, p.1 + 0.3),
                            "below" => Point(p.0, p.1 - 0.3),
                            "left" => Point(p.0 - 0.45, p.1),
                            "above left" => Point(p.0 - 0.35, p.1 + 0.3),
                            "above right" => Point(p.0 + 0.35, p.1 + 0.3),
                            "below left" => Point(p.0 - 0.35, p.1 - 0.3),
                            "below right" => Point(p.0 + 0.35, p.1 - 0.3),
                            "right" => Point(p.0 + 0.45, p.1),
                            _ => p,
                        }
                    };
                    let h_anchor = if decoration.kind.contains("left") {
                        -1
                    } else if decoration.kind.contains("right") {
                        1
                    } else {
                        0
                    };
                    let v_anchor = if !outward {
                        0
                    } else if decoration.kind.contains("above") {
                        -1
                    } else if decoration.kind.contains("below") {
                        1
                    } else {
                        0
                    };
                    labels.push((decoration.text.clone(), pos, h_anchor, v_anchor));
                }
            }
        }
        let label_size = if circuit.flowchart { size } else { size * 0.69 };
        for (text, p, h_anchor, v_anchor) in labels {
            let nodes = crate::text::parse_with_syntax(
                &text,
                self.slash_scripts,
                self.root_syntax,
                self.eval_syntax,
                self.binom_syntax,
                self.cancel_syntax,
            );
            let g = self.sequence_at(&nodes, label_size, depth + 1)?;
            let (x, y) = draw.point(p);
            let x = match h_anchor {
                -1 => x - g.right(),
                1 => x - g.left,
                _ => x - (g.left + g.right()) / 2,
            };
            let y = match v_anchor {
                -1 => y - g.bottom(),
                1 => y - g.top,
                _ => y - (g.top + g.bottom()) / 2,
            };
            children.push((g, x, y));
        }
        // 偶数笔宽的流程图居于相邻像素之间，保持横竖边框对齐。
        let offset = if circuit.flowchart && (width.round() as u32).is_multiple_of(2) {
            0.5
        } else {
            0.
        };
        let mut ports = self.pen.record_paths.then(PortRings::new);
        let paths = draw.finish(ports.as_mut());
        if let Some(ink) = pen_paths(paths, width, offset, ports)? {
            children.push((ink, 0, 0));
        }
        let mut result = Self::compose(0., children, Vec::new())?;
        result.left = 0;
        result.top = -(result.mask.height() as i32) / 2;
        result.advance = result.mask.width() as f32 + size * 0.2;
        Ok(result)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    pub(super) fn drawing(scale: f32) -> Drawing {
        Drawing {
            paths: Vec::new(),
            scale,
            arrow_size: 0.13,
            naturalness: 1.,
            fine30: true,
            rng: rand::SeedableRng::seed_from_u64(20261123),
            holes: Vec::new(),
            contacts: Vec::new(),
        }
    }
    #[test]
    fn bent_flow_arrow_has_one_small_open_head_on_its_last_leg() {
        let circuit = crate::text::circuit::parse(
            r"\begin{circuitikz}\draw[->] (0,0) -| (2,1); \draw (0,0) -- (1,0);\end{circuitikz}",
        )
        .unwrap();
        assert_eq!(
            circuit
                .segments
                .iter()
                .map(|s| s.end_arrow)
                .collect::<Vec<_>>(),
            [false, true, false]
        );
        let mut d = drawing(60.);
        d.arrowhead(circuit.segments[1].start, circuit.segments[1].end);
        let head = &d.paths[0].0;
        assert_eq!(head.len(), 3);
        assert_eq!(head[1], (120, -60));
        assert!(head[0].0 < 120 && head[2].0 > 120);
        assert!(head.iter().all(|p| (-60..=-51).contains(&p.1)));
    }

    #[test]
    fn horizontal_ink_coverage_tracks_fractional_pen_width() {
        for width in [0.75, 1., 1.4, 2., 2.8] {
            let ink = pen_paths(vec![(vec![(0, 0), (20, 0)], Stroke::Pen)], width, 0., None)
                .unwrap()
                .unwrap();
            let coverage: f32 = (0..ink.mask.height())
                .map(|y| ink.mask[((10 - ink.left) as u32, y)][0] as f32 / 255.)
                .sum();
            assert!((coverage - width).abs() < 0.01, "{coverage} vs {width}");
        }
    }

    #[test]
    fn subpixel_wires_remain_continuous_in_all_directions() {
        use imageproc::region_labelling::{Connectivity, connected_components};
        for end in [(72, 31), (31, -72), (-72, -13), (-17, 72), (72, 0), (0, 72)] {
            let wire = pen_paths(vec![(vec![(0, 0), end], Stroke::Pen)], 0.75, 0., None)
                .unwrap()
                .unwrap();
            let ink = GrayImage::from_fn(wire.mask.width(), wire.mask.height(), |x, y| {
                Luma([u8::from(wire.mask[(x, y)][0] >= 128)])
            });
            let labels = connected_components(&ink, Connectivity::Eight, Luma([0]));
            assert_eq!(labels.pixels().map(|p| p[0]).max(), Some(1), "{end:?}");
            for (x, y) in [(0, 0), end] {
                assert_eq!(ink[((x - wire.left) as u32, (y - wire.top) as u32)][0], 1);
            }
        }
    }

    #[test]
    fn natural_source_circles_pin_exact_contacts_for_rotated_and_fractional_centers() {
        for scale in [10., 24.5, 70., 122.5, 160.] {
            for angle in [0., PI / 2., PI, -PI / 2., PI / 4., -PI / 3.] {
                let mut draw = drawing(scale);
                let c = Point(0.123, -0.247);
                let r = 0.32;
                draw.contact_circle(c, r, angle);
                let points = &draw.paths[0].0;
                for (index, sign) in [(0, 1.), (20, -1.)] {
                    let expected = draw.point(Point(
                        c.0 + sign * r * angle.cos(),
                        c.1 + sign * r * angle.sin(),
                    ));
                    assert_eq!(points[index], expected, "scale={scale}, angle={angle}");
                }
                assert_eq!(points.first(), points.last());
                // 至少保留非端子位置的自然笔画，不能为保证连接退化为规则圆形。
                let ideal: Vec<_> = (0..40)
                    .map(|i| {
                        let a = angle + i as f32 * 2. * PI / 40.;
                        draw.point(Point(c.0 + r * a.cos(), c.1 + r * a.sin()))
                    })
                    .collect();
                if scale >= 70. {
                    assert!(points[..40].iter().zip(ideal).any(|(a, b)| *a != b));
                }
            }
        }
    }
    #[test]
    fn parallel_wires_vary_within_one_drawing_and_replay_with_the_same_seed() {
        let strokes = |naturalness| {
            let mut draw = drawing(80.);
            draw.naturalness = naturalness;
            for y in [0., 1.] {
                draw.line(Point(0., y), Point(6., y));
            }
            draw.paths
                .into_iter()
                .enumerate()
                .map(|(row, (path, _))| {
                    path.into_iter()
                        .map(|(_, y)| y + row as i32 * 80)
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>()
        };
        let lines = strokes(1.);
        assert_eq!(lines, strokes(1.));
        assert_ne!(lines[0], lines[1]);
        assert!(lines.iter().flatten().all(|y| y.abs() <= 3));
        assert!(strokes(0.).iter().flatten().all(|&y| y == 0));
    }

    #[test]
    fn coordinates_are_distinct_from_curve_samples_in_mixed_plots() {
        let src = r"\begin{circuitikz}
        \draw[domain=0:1] plot (\x,{\x^2});
        \draw plot coordinates {(0,0) (2,1) (4,3) (6,2)};
        \draw (1,1) circle (1);
        \end{circuitikz}";
        let circuit = crate::text::circuit::parse(src).unwrap();
        assert_eq!(circuit.coordinate_plots, [1]);
        let mut draw = drawing(80.);
        let data = &circuit.plots[1];
        draw.contacts.push(Point(1., 0.5));
        draw.plot(&circuit, 1, true);
        let mut legacy = drawing(80.);
        legacy.plot(&circuit, 1, false);
        assert_eq!(legacy.paths.len(), 1);
        assert_eq!(draw.paths.len(), data.len() - 1);
        for (pair, (ink, _)) in data.windows(2).zip(&draw.paths) {
            assert_eq!(ink[0], draw.point(pair[0]));
            assert_eq!(*ink.last().unwrap(), draw.point(pair[1]));
            assert!(ink.len() > 3);
        }
        assert!(draw.paths[0].0.contains(&draw.point(Point(1., 0.5))));
    }

    #[test]
    fn natural_wires_keep_every_corner_and_both_endpoints() {
        for scale in [10., 70., 160.] {
            let mut draw = drawing(scale);
            let world = vec![
                Point(-2.3, 0.7),
                Point(-2.3, 3.4),
                Point(4.5, 3.4),
                Point(4.5, -0.1),
            ];
            let pinned: Vec<_> = world.iter().map(|p| draw.point(*p)).collect();
            draw.path(world);
            let points = &draw.paths[0].0;
            assert_eq!(points.first(), pinned.first());
            assert_eq!(points.last(), pinned.last());
            assert!(pinned.iter().all(|p| points.contains(p)));
        }
    }
    #[test]
    fn natural_wires_pin_interior_t_junctions_without_a_junction_dot() {
        for scale in [10., 70., 160.] {
            for (a, b, join) in [
                (Point(0., 3.), Point(6., 3.), Point(3., 3.)),
                (Point(6., 3.), Point(0., 3.), Point(3., 3.)),
                (Point(0., 0.), Point(0., 6.), Point(0., 2.)),
                (Point(-2., -2.), Point(4., 4.), Point(1., 1.)),
            ] {
                let mut draw = drawing(scale);
                // 接近导线但不在其上的标签或另一个端点不能把母线拉歪。
                draw.contacts = vec![join, Point(join.0 + 0.1, join.1 + 0.2), join];
                draw.line(a, b);
                let expected = draw.point(join);
                assert!(draw.paths[0].0.contains(&expected));
                assert_eq!(
                    draw.paths[0].0.iter().filter(|p| **p == expected).count(),
                    1
                );
            }
        }
    }
    fn glyph(kind: &str) -> Glyph {
        glyph_to(kind, "4,0")
    }
    fn glyph_to(kind: &str, end: &str) -> Glyph {
        diagram(&format!(r"\draw (0,0) to[{kind}] ({end});"))
    }
    fn diagram(body: &str) -> Glyph {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/font_assets/霞鹜文楷.ttf");
        static BOOK: std::sync::OnceLock<FontBook> = std::sync::OnceLock::new();
        let book = BOOK.get_or_init(|| FontBook::new(&std::fs::read(dir).unwrap(), &[]).unwrap());
        let source = format!(
            "{}{body}{}",
            crate::text::circuit::BEGIN,
            crate::text::circuit::END
        );
        let circuit = crate::text::circuit::parse(&source).unwrap();
        Glyphs::with_parameters(book, &Parameters::default())
            .unwrap()
            .circuit(&circuit, 40., 0)
            .unwrap()
    }
    #[test]
    fn parabola_ink_follows_the_curve_without_an_endpoint_chord() {
        let ink = diagram(r"\draw[domain=-2:2] plot (\x,{\x^2-1});").mask;
        let (w, h) = ink.dimensions();
        assert!(w >= 280 && h >= 280);
        let near = |x: u32, y: u32| {
            ink.enumerate_pixels()
                .any(|(i, j, p)| i.abs_diff(x) <= 7 && j.abs_diff(y) <= 7 && p[0] > 127)
        };
        assert!(near(0, 0) && near(w, 0));
        assert!(near(w / 4, h * 3 / 4) && near(w * 3 / 4, h * 3 / 4));
        assert!(near(w / 2, h));
        assert!(!near(w / 2, 0));
    }
    #[test]
    fn common_components_have_distinct_actual_ink() {
        let mut fingerprints = std::collections::HashSet::new();
        for kind in [
            "R",
            "vR",
            "C",
            "vC",
            "L",
            "V",
            "I",
            "cV",
            "cI",
            "sV",
            "ammeter",
            "voltmeter",
            "battery1",
            "D",
            "led",
            "short",
            "switch",
            "closing switch",
            "opening switch",
        ] {
            let g = glyph(kind);
            assert!(
                g.ink && g.mask.pixels().filter(|p| p[0] > 127).count() > 30,
                "{kind}"
            );
            assert!(
                fingerprints.insert((g.mask.width(), g.mask.height(), g.mask.into_raw())),
                "same component silhouette {kind}"
            );
        }
    }
    // Covers circular and diamond two-lead sources and meters.
    #[test]
    fn round_components_keep_both_leads_connected_to_the_outline() {
        for kind in ["V", "I", "cV", "cI", "sV", "ammeter", "voltmeter"] {
            for end in ["4,0", "-4,0", "0,4", "0,-4", "4,4", "-4,4", "4,-4"] {
                let g = glyph_to(kind, end);
                let mut mask = g.mask.clone();
                let mut whole = (u32::MAX, u32::MAX, 0, 0);
                for (x, y, p) in mask.enumerate_pixels() {
                    if p[0] > 127 {
                        whole = (
                            whole.0.min(x),
                            whole.1.min(y),
                            whole.2.max(x),
                            whole.3.max(y),
                        );
                    }
                }
                let mut connected_outline = false;
                for y in 0..mask.height() {
                    for x in 0..mask.width() {
                        if mask[(x, y)][0] <= 127 {
                            continue;
                        }
                        let mut stack = vec![(x, y)];
                        let mut bounds = (x, y, x, y);
                        mask[(x, y)][0] = 0;
                        while let Some((x, y)) = stack.pop() {
                            bounds = (
                                bounds.0.min(x),
                                bounds.1.min(y),
                                bounds.2.max(x),
                                bounds.3.max(y),
                            );
                            for dy in -1..=1 {
                                for dx in -1..=1 {
                                    let (xx, yy) = (x as i32 + dx, y as i32 + dy);
                                    if xx >= 0
                                        && yy >= 0
                                        && xx < mask.width() as i32
                                        && yy < mask.height() as i32
                                    {
                                        let pixel = &mut mask[(xx as u32, yy as u32)];
                                        if pixel[0] > 127 {
                                            pixel[0] = 0;
                                            stack.push((xx as u32, yy as u32));
                                        }
                                    }
                                }
                            }
                        }
                        connected_outline |= bounds == whole;
                    }
                }
                assert!(
                    connected_outline,
                    "{kind} {end}: a lead floats off its outline"
                );
            }
        }
    }
    #[test]
    fn controlled_voltage_source_keeps_positive_terminal_at_end_and_upright() {
        let delta = (40f32 * 1.75 * 0.34 * 0.44).round() as i32;
        for (end, dx, dy) in [
            ("4,0", delta, 0),
            ("-4,0", -delta, 0),
            ("0,4", 0, -delta),
            ("0,-4", 0, delta),
        ] {
            let g = glyph_to("cV", end);
            let center_x = g.mask.width() as i32 / 2;
            let center_y = g.mask.height() as i32 / 2;
            let count = |cx: i32, cy: i32| {
                let mut ink = 0;
                for y in cy - 5..=cy + 5 {
                    for x in cx - 5..=cx + 5 {
                        if g.mask[(x as u32, y as u32)][0] > 127 {
                            ink += 1;
                        }
                    }
                }
                ink
            };
            assert!(
                count(center_x + dx, center_y + dy) > count(center_x - dx, center_y - dy),
                "cV {end}: '+' should carry more ink at the path end"
            );
        }
        assert!(glyph_to("cV", "4,4").ink);
    }
    #[test]
    fn variable_components_keep_upper_right_tuning_arrow_when_reversed() {
        let euro = diagram(r"\draw (0,0) to[vR] (4,0);");
        assert!(euro.ink);
        for kind in ["vR", "vC"] {
            for (start, end) in [
                ("0,0", "4,0"),
                ("4,0", "0,0"),
                ("0,0", "0,4"),
                ("0,4", "0,0"),
            ] {
                let g = diagram(&format!(r"\draw ({start}) to[{kind}] ({end});"));
                let (w, h) = g.mask.dimensions();
                let (cx, cy) = (w as i32 / 2, h as i32 / 2);
                let ink_in = |x0: i32, x1: i32, y0: i32, y1: i32| {
                    let mut n = 0;
                    for y in y0.max(0)..y1.min(h as i32) {
                        for x in x0.max(0)..x1.min(w as i32) {
                            if g.mask[(x as u32, y as u32)][0] > 127 {
                                n += 1;
                            }
                        }
                    }
                    n
                };
                // Arrowhead sits strictly in the upper-right quadrant around the component body.
                let ur = ink_in(cx + 2, w as i32, 0, cy - 2);
                let ul = ink_in(0, cx - 2, 0, cy - 2);
                let lr = ink_in(cx + 2, w as i32, cy + 2, h as i32);
                assert!(
                    ur > ul && ur > lr,
                    "{kind} ({start})->({end}): expected upper-right arrowhead, ur={ur} ul={ul} lr={lr}"
                );
            }
        }
    }
    #[test]
    fn standalone_and_named_nodes_register_coordinates_and_reject_invalid_forms() {
        let src = concat!(
            r"\begin{circuitikz}[flowchart]",
            r"\node[ellipse] (start) at (0,0) {开始};",
            r"\node (step) [rectangle] at (0,-2.5) {计算};",
            r"\draw[->] (start) -- (step);",
            r"\end{circuitikz}",
        );
        let c = crate::text::circuit::parse(src).unwrap();
        assert!(c.extended_nodes && c.positioned_nodes);
        assert_eq!(c.decorations.len(), 2);
        assert_eq!(c.segments.len(), 1);
        assert_eq!(c.segments[0].start, Point(0., 0.));
        assert_eq!(c.segments[0].end, Point(0., -2.5));
        let g = diagram(
            r"[flowchart]\node[ellipse] (start) at (0,0) {开始};\node[rectangle] (step) at (0,-2.5) {结束};\draw[->] (start) -- (step);",
        );
        assert!(g.ink);
        // Valid in-path named node reused in a subsequent branch.
        let in_path = crate::text::circuit::parse(
            r"\begin{circuitikz}\draw (0,0) to[R] (2,0) node[ocirc] (tap) {}; \draw (tap) to[C] (2,-2);\end{circuitikz}",
        )
        .unwrap();
        assert!(in_path.extended_nodes && !in_path.positioned_nodes);
        assert_eq!(in_path.segments[1].start, Point(2., 0.));
        // Long component aliases.
        for (alias, expected) in [
            ("variable resistor", "vR"),
            ("variable capacitor", "vC"),
            ("cvsource", "cV"),
            ("controlled voltage source", "cV"),
            ("american controlled voltage source", "cV"),
            ("cisource", "cI"),
            ("controlled current source", "cI"),
            ("american controlled current source", "cI"),
        ] {
            let parsed = crate::text::circuit::parse(&format!(
                r"\begin{{circuitikz}}\draw (0,0) to[{alias}] (3,0);\end{{circuitikz}}"
            ))
            .unwrap();
            assert_eq!(parsed.segments[0].kind, expected, "{alias}");
        }
        // Name length and shared 128-name table bounds.
        let name64 = "a".repeat(64);
        let name65 = "a".repeat(65);
        assert!(
            crate::text::circuit::parse(&format!(
                r"\begin{{circuitikz}}\draw (0,0) to[R] (2,0) node[above] ({name64}) {{A}};\end{{circuitikz}}"
            ))
            .is_some()
        );
        assert!(
            crate::text::circuit::parse(&format!(
                r"\begin{{circuitikz}}\draw (0,0) to[R] (2,0) node[above] ({name65}) {{A}};\end{{circuitikz}}"
            ))
            .is_none()
        );
        let build_n = |n: usize| {
            let mut s = String::from(r"\begin{circuitikz}[flowchart]");
            for i in 0..n {
                s.push_str(&format!(r"\node[rectangle] (n{i}) at ({i},0) {{x}};"));
            }
            s.push_str(r"\end{circuitikz}");
            s
        };
        assert!(crate::text::circuit::parse(&build_n(128)).is_some());
        assert!(crate::text::circuit::parse(&build_n(129)).is_none());
        // Invalid forms stay rejected.
        for bad in [
            r"\begin{circuitikz}\node[midway] at (0,0) {x};\draw (0,0)--(1,0);\end{circuitikz}",
            r"\begin{circuitikz}[flowchart]\node[ellipse] (a) at (0,0) {A};\node[rectangle] (a) at (0,-2) {B};\end{circuitikz}",
            r"\begin{circuitikz}\coordinate (a) at (0,0);\node[above] (a) at (1,0) {B};\draw (0,0)--(1,0);\end{circuitikz}",
            r"\begin{circuitikz}\node[above] at (0,0) {A};\end{circuitikz}",
            r"\begin{circuitikz}\node[above] () at (0,0) {A};\draw (0,0)--(1,0);\end{circuitikz}",
            r"\begin{circuitikz}\node[above] (开始) at (0,0) {A};\draw (0,0)--(1,0);\end{circuitikz}",
            r"\begin{circuitikz}\node[above] (a,b) at (0,0) {A};\draw (0,0)--(1,0);\end{circuitikz}",
            r"\begin{circuitikz}\draw (0,0) -- (2,0) node[midway] (m) {x};\end{circuitikz}",
        ] {
            assert!(crate::text::circuit::parse(bad).is_none(), "{bad}");
        }
    }
    #[test]
    fn meter_letters_stay_upright_inside_the_ring() {
        for kind in ["ammeter", "voltmeter"] {
            for end in ["4,0", "-4,0", "0,4", "0,-4", "4,4", "-4,4"] {
                let g = glyph_to(kind, end);
                let (cx, cy) = (g.mask.width() / 2, g.mask.height() / 2);
                let ink = |y| (cx - 2..=cx + 2).any(|x| g.mask[(x, y)][0] > 127);
                // The A has a top vertex and a crossbar. The V has only a bottom vertex.
                assert_eq!(ink(cy - 10), kind == "ammeter", "{kind} {end}");
                assert_eq!(ink(cy + 10), kind == "voltmeter", "{kind} {end}");
                let crossbar = (cy..cy + 5).any(|y| g.mask[(cx, y)][0] > 127);
                assert_eq!(crossbar, kind == "ammeter", "{kind} {end}");
            }
        }
    }

    #[test]
    fn voltage_positive_terminal_follows_the_path_end_with_upright_signs() {
        let g = glyph("V");
        let center_y = g.mask.height() as i32 / 2;
        let center_x = g.mask.width() as i32 / 2;
        let delta = (40f32 * 1.75 * 0.38 * 0.48).round() as i32;
        let count = |cx| {
            let mut ink = 0;
            for y in center_y - 5..=center_y + 5 {
                for x in cx - 5..=cx + 5 {
                    if g.mask[(x as u32, y as u32)][0] > 127 {
                        ink += 1;
                    }
                }
            }
            ink
        };
        assert!(count(center_x + delta) > count(center_x - delta));
    }
    #[test]
    fn ac_wave_stays_upright_for_all_four_branch_directions() {
        let mut reference = None;
        for end in ["4,0", "-4,0", "0,4", "0,-4"] {
            let g = glyph_to("sV", end);
            let cx = g.mask.width() / 2;
            let cy = g.mask.height() / 2;
            let wave = image::imageops::crop_imm(&g.mask, cx - 15, cy - 10, 31, 21).to_image();
            let mut bounds = (31, 21, 0, 0);
            for (x, y, pixel) in wave.enumerate_pixels() {
                if pixel[0] > 127 {
                    bounds.0 = bounds.0.min(x);
                    bounds.1 = bounds.1.min(y);
                    bounds.2 = bounds.2.max(x);
                    bounds.3 = bounds.3.max(y);
                }
            }
            assert!(
                bounds.2 - bounds.0 > bounds.3 - bounds.1,
                "{end}: wave must be horizontal"
            );
            if let Some(expected) = &reference {
                assert_eq!(&wave, expected, "{end}: internal wave rotated");
            } else {
                reference = Some(wave);
            }
        }
    }
    #[test]
    fn open_terminals_have_transparent_centers_even_on_a_wire() {
        let g = glyph("short,o-o");
        let y = g.mask.height() / 2;
        assert_eq!(g.mask[(4, y)][0], 0);
        assert_eq!(g.mask[(g.mask.width() - 5, y)][0], 0);
        assert!(
            (10..g.mask.width() - 10)
                .all(|x| { (y - 3..=y + 3).any(|row| g.mask[(x, row)][0] > 0) })
        );
    }

    #[test]
    fn shapes_and_coordinates_render_ink_and_stay_rejected_in_combined() {
        let coords = r"\draw plot coordinates { (0,0) (1,2) (2,1) (3,3) };";
        let rect = r"\draw (0,0) rectangle (3,2);";
        let circle = r"\draw (0,0) circle (1.5);";
        for body in [coords, rect, circle] {
            let g = diagram(body);
            assert!(
                g.ink && g.mask.pixels().filter(|p| p[0] > 127).count() > 100,
                "{body}"
            );
            let full = format!(
                "{}{body}{}",
                crate::text::circuit::BEGIN,
                crate::text::circuit::END
            );
            let combined = crate::text::parse_with_literal_frames(
                &full,
                crate::text::circuit::LabelSyntax::Combined,
                crate::text::SlashScripts::Denominator,
                crate::text::RootSyntax::Legacy,
                crate::text::EvalSyntax::Legacy,
                crate::text::BinomSyntax::Legacy,
                crate::text::CancelSyntax::Legacy,
            );
            assert!(
                !combined
                    .iter()
                    .any(|n| matches!(n, crate::text::Node::Circuit(_))),
                "Combined must reject {body}"
            );
        }
        let ring = diagram(circle).mask;
        let (w, h) = ring.dimensions();
        let near = |x: u32, y: u32| {
            ring.enumerate_pixels()
                .any(|(i, j, p)| i.abs_diff(x) <= 8 && j.abs_diff(y) <= 8 && p[0] > 127)
        };
        assert!(near(0, h / 2) && near(w, h / 2) && near(w / 2, 0) && near(w / 2, h));
        assert!(!near(w / 2, h / 2), "circle center should be empty");
    }

    #[test]
    fn component_midway_nodes_and_outward_vertical_anchors_clear_wires() {
        let book = crate::render::glyph::tests::book("霞鹜文楷");
        let render_with = |source: &str, outward: bool| {
            let circuit = crate::text::circuit::parse(source).unwrap();
            let mut glyphs = Glyphs::new(&book);
            glyphs.outward_circuit_labels = outward;
            glyphs.circuit(&circuit, 40., 0).unwrap()
        };
        let open_mid = r"\begin{circuitikz}\draw (0,0) to[V,l=$U_s$] (0,2) -- (2,2) to[open,o-o] (2,0) node[midway]{$u_{oc}$} -- (0,0);\end{circuitikz}";
        let res_mid =
            r"\begin{circuitikz}\draw (0,0) to[R] (3,0) node[midway,above]{$R_1$};\end{circuitikz}";
        let tall_wire =
            r"\begin{circuitikz}\draw (0,0) -- (3,0) node[midway,above]{$1/(sC)$};\end{circuitikz}";
        let tall_cap = r"\begin{circuitikz}\draw (0,0) to[C,l=$1/(sC)$] (3,0);\end{circuitikz}";
        let rev_cap = r"\begin{circuitikz}\draw (3,0) to[C,l=$1/(sC)$] (0,0);\end{circuitikz}";
        let volt_mid =
            r"\begin{circuitikz}\draw (0,0) to[V] (3,0) node[midway,above]{$U_s$};\end{circuitikz}";
        let led_mid =
            r"\begin{circuitikz}\draw (0,0) to[led] (3,0) node[midway,above]{LED};\end{circuitikz}";
        let rev_led_mid =
            r"\begin{circuitikz}\draw (3,0) to[led] (0,0) node[midway,below]{LED};\end{circuitikz}";
        let arrow_horiz = r"\begin{circuitikz}\draw (0,0) to[R,i>^=$i$] (3,0);\end{circuitikz}";
        for src in [
            open_mid,
            res_mid,
            tall_wire,
            tall_cap,
            rev_cap,
            volt_mid,
            led_mid,
            rev_led_mid,
            arrow_horiz,
        ] {
            assert!(render_with(src, true).ink, "should render ink for {src}");
        }
        let wire_old = render_with(tall_wire, false);
        let wire_new = render_with(tall_wire, true);
        let cap_old = render_with(tall_cap, false);
        let cap_new = render_with(tall_cap, true);
        let rev_cap_old = render_with(rev_cap, false);
        let rev_cap_new = render_with(rev_cap, true);
        let volt_old = render_with(volt_mid, false);
        let volt_new = render_with(volt_mid, true);
        let led_old = render_with(led_mid, false);
        let led_new = render_with(led_mid, true);
        let rev_led_old = render_with(rev_led_mid, false);
        let rev_led_new = render_with(rev_led_mid, true);
        assert!(
            wire_new.mask.height() > wire_old.mask.height(),
            "outward above fraction should grow upward instead of overlapping wire: old={} new={}",
            wire_old.mask.height(),
            wire_new.mask.height()
        );
        assert!(
            cap_new.mask.height() > cap_old.mask.height(),
            "outward capacitor fraction should grow upward clear of plates: old={} new={}",
            cap_old.mask.height(),
            cap_new.mask.height()
        );
        assert!(
            rev_cap_new.mask.height() > rev_cap_old.mask.height(),
            "reverse horizontal capacitor label should grow outward clear of plates: old={} new={}",
            rev_cap_old.mask.height(),
            rev_cap_new.mask.height()
        );
        assert!(
            volt_new.mask.height() > volt_old.mask.height(),
            "outward voltage source midway label should clear circle: old={} new={}",
            volt_old.mask.height(),
            volt_new.mask.height()
        );
        assert!(
            led_new.mask.height() > led_old.mask.height()
                && rev_led_new.mask.height() > rev_led_old.mask.height(),
            "outward LED midway labels should clear emission arrows on both orientations"
        );
        assert_eq!(branch::horizontal_clearance("V", true), 0.50);
        assert_eq!(branch::horizontal_clearance("led", true), 0.72);
        assert_eq!(branch::horizontal_clearance("led", false), 0.34);
        assert_eq!(branch::horizontal_clearance("R", true), 0.34);
        let combined_nodes = crate::text::parse_with_literal_frames(
            res_mid,
            crate::text::circuit::LabelSyntax::Combined,
            crate::text::SlashScripts::Denominator,
            crate::text::RootSyntax::Legacy,
            crate::text::EvalSyntax::Legacy,
            crate::text::BinomSyntax::Legacy,
            crate::text::CancelSyntax::Legacy,
        );
        assert!(
            !combined_nodes
                .iter()
                .any(|n| matches!(n, crate::text::Node::Circuit(_))),
            "LabelSyntax::Combined must still reject non-short midway nodes"
        );
    }
}
