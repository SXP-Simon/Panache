//! A round pen can cover a wider patch by overlapping a second pass.
//! Never replace or move the original skeleton. Test each side independently.
use super::{MAX_POINTS, MAX_STROKES, Project, Stroke, invalid, over_limit, round_mm, simplify_at};
use crate::{Cancellation, Result, render::sample_coverage};
use image::{GrayImage, RgbaImage};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[cfg_attr(feature = "local-fonts", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Compensation {
    #[default]
    Off,
    Light,
    Full,
    // 不额外补线，改为沿法线测量中心线逐点墨迹宽度写入可选 `widths`（毫米），
    // 供 WriterStudio 的步进 Z 轴动态笔压使用。
    Pressure,
}

#[derive(Clone, Copy, Debug)]
pub struct Pen {
    pub diameter_mm: f64,
    pub compensation: Compensation,
}

impl Default for Pen {
    fn default() -> Self {
        Self {
            diameter_mm: 0.35,
            compensation: Compensation::Off,
        }
    }
}

impl Pen {
    pub fn validate(self) -> Result<()> {
        if !(0.1..=2.).contains(&self.diameter_mm) {
            return Err(invalid("笔宽应为 0.1 到 2 毫米"));
        }
        Ok(())
    }
}

type Point = [f64; 2];

fn distance(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

struct Brush {
    mask: GrayImage,
    threshold: u8,
    scale: f64,
    height: f64,
    width: f64,
    diameter: f64,
    gain: f64,
}

impl Brush {
    // Look outwards along the normal until the first gap. Even the outside edge
    // of the proposed pen pass must be in ink. Never jump to a neighbouring stem.
    fn offset(&self, [x, y]: Point, [nx, ny]: Point) -> Option<Point> {
        let pixel = |d: f64| {
            let px = (x + nx * d) / self.scale - 0.5;
            let py = (self.height - y - ny * d) / self.scale - 0.5;
            sample_coverage(&self.mask, px, py)
        };
        let step = (self.scale * 0.5).min(self.diameter / 8.);
        let mut reach = 0.;
        while reach < self.diameter * 1.25 && pixel(reach) >= self.threshold {
            reach += step;
        }
        let delta =
            ((reach - 0.5 * step - self.diameter * 0.5) * self.gain).min(self.diameter * 0.72);
        if delta < self.diameter * 0.115 {
            return None;
        }
        let q = [round_mm(x + nx * delta), round_mm(y + ny * delta)];
        let r = self.diameter * 0.5;
        ((r..=self.width - r).contains(&q[0]) && (r..=self.height - r).contains(&q[1])).then_some(q)
    }
}

fn resample(
    stroke: &Stroke,
    step: f64,
    budget: &mut usize,
    cancel: &Cancellation,
) -> Result<Vec<Point>> {
    let mut samples = vec![stroke.pts[0]];
    for pair in stroke.pts.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let count = (distance(a, b) / step).ceil() as usize;
        *budget = budget
            .checked_sub(count)
            .ok_or_else(|| over_limit("补偿采样过多，请关闭粗细补偿"))?;
        for i in 1..=count {
            if samples.len().is_multiple_of(4096) {
                cancel.check()?;
            }
            let t = i as f64 / count as f64;
            samples.push(std::array::from_fn(|axis| {
                a[axis] + t * (b[axis] - a[axis])
            }));
        }
    }

    Ok(samples)
}

fn smooth_pass(span: &mut [Point], diameter: f64) -> Vec<Point> {
    let mut pts = Vec::new();
    // Smooth width fluctuations from pixel quantization, keeping both endpoints.
    let mut prev = span[0];
    for j in 1..span.len() - 1 {
        let q = span[j];
        span[j] = std::array::from_fn(|axis| {
            round_mm((prev[axis] + 2. * q[axis] + span[j + 1][axis]) * 0.25)
        });
        prev = q;
    }
    simplify_at(span, &mut pts, diameter * 0.09);
    pts.push(*span.last().unwrap());

    pts
}

impl Project {
    /// 沿法线测量所有中心线笔画的逐点墨迹宽度（毫米），写入 `widths`。
    ///
    /// 原生几何线条（`Kind::Native`：表格线、电路导线、实心接点）保留
    /// `widths: None`，以便 WriterStudio 按基准 `pen_down_z` 均匀落笔。
    fn measure_widths(&mut self, ink: &RgbaImage, pen: Pen, cancel: &Cancellation) -> Result<()> {
        let mask = GrayImage::from_fn(ink.width(), ink.height(), |x, y| {
            image::Luma([ink[(x, y)][3]])
        });
        let peak = mask.iter().copied().max().unwrap_or(0);
        if peak == 0 {
            return Ok(());
        }
        let min_center = f64::from(peak.min(24).div_ceil(3).max(4));
        let scale = self.width_mm / ink.width() as f64;
        // 与 compensate 对齐：微页跳过法向长射线探测，防止异常比例耗尽 CPU。
        if pen.diameter_mm > scale * 128. {
            return Ok(());
        }
        let height = self.height_mm;
        const MAX_PROBE_STEPS: usize = 48;
        let max_reach = (pen.diameter_mm * 4.0).max(scale * 24.0).min(scale * 64.0);
        let step = (scale * 0.5)
            .min(pen.diameter_mm / 8.)
            .max(max_reach / MAX_PROBE_STEPS as f64)
            .max(1e-4);

        let probe = |[x, y]: Point, [nx, ny]: Point| -> f64 {
            let cov = |d: f64| {
                let px = (x + nx * d) / scale - 0.5;
                let py = (height - y - ny * d) / scale - 0.5;
                f64::from(sample_coverage(&mask, px, py))
            };
            let mut prev = cov(0.0);
            if prev < min_center {
                return 0.0;
            }
            let local_thr = (prev * 0.5).max(min_center * 0.5);
            for step_idx in 1..=MAX_PROBE_STEPS {
                let d = step_idx as f64 * step;
                let cur = cov(d);
                if cur < local_thr {
                    let t = (prev - local_thr) / (prev - cur).max(1e-6);
                    return (d - step) + t * step;
                }
                prev = cur;
            }
            max_reach
        };

        for stroke in &mut self.strokes {
            cancel.check()?;
            if stroke.kind != super::Kind::Centerline {
                continue;
            }
            let n = stroke.pts.len();
            if n == 0 {
                continue;
            }
            let closed_loop = n >= 4
                && (stroke.pts[0][0] - stroke.pts[n - 1][0])
                    .hypot(stroke.pts[0][1] - stroke.pts[n - 1][1])
                    <= 1e-3;
            let mut dl = Vec::with_capacity(n);
            let mut dr = Vec::with_capacity(n);
            let mut raw = Vec::with_capacity(n);
            for i in 0..n {
                if i.is_multiple_of(64) {
                    cancel.check()?;
                }
                let (tx, ty) = if n == 1 {
                    (1.0, 0.0)
                } else if closed_loop && (i == 0 || i + 1 == n) {
                    (
                        stroke.pts[1][0] - stroke.pts[n - 2][0],
                        stroke.pts[1][1] - stroke.pts[n - 2][1],
                    )
                } else if i == 0 {
                    (
                        stroke.pts[1][0] - stroke.pts[0][0],
                        stroke.pts[1][1] - stroke.pts[0][1],
                    )
                } else if i + 1 == n {
                    (
                        stroke.pts[n - 1][0] - stroke.pts[n - 2][0],
                        stroke.pts[n - 1][1] - stroke.pts[n - 2][1],
                    )
                } else {
                    (
                        stroke.pts[i + 1][0] - stroke.pts[i - 1][0],
                        stroke.pts[i + 1][1] - stroke.pts[i - 1][1],
                    )
                };
                let len = tx.hypot(ty);
                let (nx, ny) = if len > 1e-9 {
                    (-ty / len, tx / len)
                } else {
                    (0.0, 1.0)
                };
                let l = probe(stroke.pts[i], [nx, ny]);
                let r = probe(stroke.pts[i], [-nx, -ny]);
                dl.push(l);
                dr.push(r);
                raw.push(l + r);
            }

            // 计算本笔画中位宽度作为交叉口防鼓包基准
            let mut valid: Vec<f64> = raw
                .iter()
                .copied()
                .filter(|&w| w.is_finite() && w > 1e-3)
                .collect();
            let med = if valid.is_empty() {
                pen.diameter_mm
            } else {
                valid.sort_by(f64::total_cmp);
                valid[valid.len() / 2]
            }
            .max(pen.diameter_mm * 0.5);

            // 标记明显穿越交叉笔画的鼓包点，后续用邻近正常点线性插值替换
            let bad: Vec<bool> = (0..n)
                .map(|i| {
                    !raw[i].is_finite()
                        || raw[i] < 1e-3
                        || raw[i] > med * 1.55
                        || dl[i].max(dr[i]) > med * 0.95
                })
                .collect();
            let good_idx: Vec<usize> = (0..n).filter(|&i| !bad[i]).collect();
            let mut widths = raw.clone();
            if good_idx.is_empty() {
                widths.fill(med);
            } else {
                for i in 0..n {
                    if !bad[i] {
                        continue;
                    }
                    let pos = good_idx.partition_point(|&g| g < i);
                    widths[i] = if closed_loop && (pos == 0 || pos == good_idx.len()) {
                        let a = *good_idx.last().unwrap();
                        let b = good_idx[0];
                        let span = (n - 1 - a) + b;
                        if span == 0 {
                            raw[b]
                        } else {
                            let step = if i >= a { i - a } else { (n - 1 - a) + i };
                            let t = step as f64 / span as f64;
                            raw[a] + (raw[b] - raw[a]) * t
                        }
                    } else if pos == 0 {
                        raw[good_idx[0]]
                    } else if pos == good_idx.len() {
                        raw[*good_idx.last().unwrap()]
                    } else {
                        let a = good_idx[pos - 1];
                        let b = good_idx[pos];
                        let t = (i - a) as f64 / (b - a) as f64;
                        raw[a] + (raw[b] - raw[a]) * t
                    };
                }
            }

            // 轻度三点平滑，闭环首尾保持对称接缝，开放笔画保留收尖端头避免磨钝入出锋
            if n >= 3 {
                let mut sm = widths.clone();
                for i in 1..n - 1 {
                    sm[i] = 0.20 * widths[i - 1] + 0.60 * widths[i] + 0.20 * widths[i + 1];
                }
                if closed_loop {
                    let seam = 0.20 * widths[n - 2]
                        + 0.60 * 0.5 * (widths[0] + widths[n - 1])
                        + 0.20 * widths[1];
                    sm[0] = seam;
                    sm[n - 1] = seam;
                } else {
                    if raw[0] >= 1e-3 && !bad[0] && raw[0] < sm[1] * 0.88 {
                        sm[0] = sm[0].min(raw[0]);
                    }
                    if raw[n - 1] >= 1e-3 && !bad[n - 1] && raw[n - 1] < sm[n - 2] * 0.88 {
                        sm[n - 1] = sm[n - 1].min(raw[n - 1]);
                    }
                }
                widths = sm;
            }

            for w in &mut widths {
                *w = round_mm(w.clamp(0.05, 10.0));
            }
            stroke.widths = Some(widths);
        }
        Ok(())
    }

    pub(super) fn compensate(
        &mut self,
        ink: &RgbaImage,
        pen: Pen,
        cancel: &Cancellation,
    ) -> Result<()> {
        let (gain, min_run) = match pen.compensation {
            Compensation::Off => return Ok(()),
            Compensation::Pressure => return self.measure_widths(ink, pen, cancel),
            // A light pass only follows long, sustained downstrokes.
            Compensation::Light => (0.62, 3.5),
            Compensation::Full => (1., 2.35),
        };
        let mask = GrayImage::from_fn(ink.width(), ink.height(), |x, y| {
            image::Luma([ink[(x, y)][3]])
        });
        let peak = mask.iter().copied().max().unwrap_or(0);
        let brush = Brush {
            threshold: peak.div_ceil(2).max(1),
            mask,
            scale: self.width_mm / ink.width() as f64,
            height: self.height_mm,
            width: self.width_mm,
            diameter: pen.diameter_mm,
            gain,
        };
        // A page requiring more than 64 thinning passes is rejected before
        // this stage. Don't cast very long rays on a microscopic page.
        if brush.diameter > brush.scale * 128. {
            return Ok(());
        }
        let mut budget = 2_000_000usize;
        let mut points: usize = self.strokes.iter().map(|s| s.pts.len()).sum();
        let mut stroke_total = self.strokes.len();
        let mut rebuilt = Vec::with_capacity(stroke_total.saturating_mul(2));
        let step = (pen.diameter_mm * 0.32).max(brush.scale * 0.5);
        for stroke in std::mem::take(&mut self.strokes) {
            cancel.check()?;
            let samples = resample(&stroke, step, &mut budget, cancel)?;
            let mut paired = Vec::new();
            for sign in [-1., 1.] {
                let mut span = Vec::new();
                let mut length = 0.;
                for i in 0..=samples.len() {
                    if i % 2048 == 0 {
                        cancel.check()?;
                    }
                    let candidate = samples.get(i).and_then(|&p| {
                        let a = samples[i.saturating_sub(2)];
                        let b = samples[(i + 2).min(samples.len() - 1)];
                        let size = distance(a, b);
                        if size < 1e-6 {
                            return None;
                        }
                        brush.offset(
                            p,
                            [sign * (a[1] - b[1]) / size, sign * (b[0] - a[0]) / size],
                        )
                    });
                    let segment = span.last().zip(candidate).map(|(&a, b)| distance(a, b));
                    if candidate.is_none() || segment.is_some_and(|len| len > step * 2.) {
                        // Isolated spikes at intersections would turn into dark dots.
                        if length >= pen.diameter_mm * min_run && span.len() >= 3 {
                            let pts = smooth_pass(&mut span, pen.diameter_mm);
                            points += pts.len();
                            if points > MAX_POINTS || stroke_total >= MAX_STROKES {
                                return Err(over_limit("补偿后笔路过多，请关闭粗细补偿"));
                            }
                            stroke_total += 1;
                            paired.push(Stroke {
                                pts,
                                closed: false,
                                kind: super::Kind::Extra,
                                pressure: Vec::new(),
                                color: stroke.color,
                                is_dot_dab: false,
                                widths: None,
                            });
                        }
                        span.clear();
                        length = 0.;
                    } else {
                        length += segment.unwrap_or_default();
                    }
                    if let Some(q) = candidate {
                        span.push(q);
                    }
                }
            }
            rebuilt.push(stroke);
            rebuilt.extend(paired);
        }
        self.strokes = rebuilt;
        Ok(())
    }
}
