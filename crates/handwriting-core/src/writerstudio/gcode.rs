//! Offline deterministic GRBL 1.1 / Grbl_Esp32 G-code generator supporting
//! both Z-axis lift (with optional spring-pen pressure & entry/exit taper)
//! and SG90/MG90S servo spindle PWM lift (`M3 S..` + `G4 P..`).
use super::{Project, Stroke, invalid};
use crate::Result;
use serde::{Deserialize, Serialize};
use std::io::{self, Write};

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "local-fonts", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum PlotterFormat {
    #[default]
    Wsproj,
    Svg,
    Json,
    Gcode,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "local-fonts", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum GcodeOrigin {
    #[default]
    BottomLeft,
    TopLeft,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "local-fonts", derive(schemars::JsonSchema))]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum PenLift {
    ZAxis {
        #[serde(default = "default_pen_up_mm")]
        pen_up_mm: f64,
        #[serde(default)]
        pen_down_mm: f64,
        #[serde(default = "default_z_feed")]
        z_feed_mm_min: f64,
        #[serde(default)]
        z_pressure_mm: f64,
        #[serde(default)]
        taper_mm: f64,
    },
    Servo {
        #[serde(default = "default_servo_up")]
        pen_up_pwm: u16,
        #[serde(default = "default_servo_down")]
        pen_down_pwm: u16,
        #[serde(default = "default_servo_dwell")]
        dwell_ms: u16,
    },
}

fn default_pen_up_mm() -> f64 {
    3.0
}
fn default_z_feed() -> f64 {
    600.0
}
fn default_servo_up() -> u16 {
    30
}
fn default_servo_down() -> u16 {
    90
}
fn default_servo_dwell() -> u16 {
    120
}
fn default_draw_feed() -> f64 {
    1800.0
}
fn default_true() -> bool {
    true
}

impl Default for PenLift {
    fn default() -> Self {
        Self::ZAxis {
            pen_up_mm: default_pen_up_mm(),
            pen_down_mm: 0.0,
            z_feed_mm_min: default_z_feed(),
            z_pressure_mm: 0.0,
            taper_mm: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "local-fonts", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct GcodeConfig {
    #[serde(default)]
    pub lift: PenLift,
    #[serde(default)]
    pub origin: GcodeOrigin,
    #[serde(default = "default_draw_feed")]
    pub draw_feed_mm_min: f64,
    #[serde(default)]
    pub travel_feed_mm_min: Option<f64>,
    #[serde(default = "default_true")]
    pub corner_slowdown: bool,
}

impl Default for GcodeConfig {
    fn default() -> Self {
        Self {
            lift: PenLift::default(),
            origin: GcodeOrigin::default(),
            draw_feed_mm_min: default_draw_feed(),
            travel_feed_mm_min: None,
            corner_slowdown: true,
        }
    }
}

impl GcodeConfig {
    pub fn validate(&self) -> Result<()> {
        if !self.draw_feed_mm_min.is_finite() || !(10.0..=30_000.0).contains(&self.draw_feed_mm_min)
        {
            return Err(invalid("落笔进给速度须在 10 到 30000 mm/min 之间"));
        }
        if let Some(travel) = self.travel_feed_mm_min
            && (!travel.is_finite() || !(10.0..=60_000.0).contains(&travel))
        {
            return Err(invalid("空程进给速度须在 10 到 60000 mm/min 之间"));
        }
        match self.lift {
            PenLift::ZAxis {
                pen_up_mm,
                pen_down_mm,
                z_feed_mm_min,
                z_pressure_mm,
                taper_mm,
            } => {
                if !pen_up_mm.is_finite()
                    || !pen_down_mm.is_finite()
                    || !(-50.0..=50.0).contains(&pen_up_mm)
                    || !(-50.0..=50.0).contains(&pen_down_mm)
                    || pen_up_mm <= pen_down_mm + 0.05
                {
                    return Err(invalid(
                        "Z 轴抬笔高度需大于落笔高度 0.05 mm，且在 -50 到 50 mm 内",
                    ));
                }
                if !z_feed_mm_min.is_finite() || !(10.0..=15_000.0).contains(&z_feed_mm_min) {
                    return Err(invalid("Z 轴升降速度须在 10 到 15000 mm/min 之间"));
                }
                if !z_pressure_mm.is_finite() || !(0.0..=3.0).contains(&z_pressure_mm) {
                    return Err(invalid("弹簧笔压感深度须在 0 到 3 mm 之间"));
                }
                if pen_down_mm - z_pressure_mm < -50.0 {
                    return Err(invalid("落笔深度叠加弹簧笔压感后不能低于 -50 mm"));
                }
                if !taper_mm.is_finite() || !(0.0..=10.0).contains(&taper_mm) {
                    return Err(invalid("起收笔渐入渐出长度须在 0 到 10 mm 之间"));
                }
            }
            PenLift::Servo {
                pen_up_pwm,
                pen_down_pwm,
                dwell_ms,
            } => {
                if pen_up_pwm > 1000 || pen_down_pwm > 1000 || pen_up_pwm == pen_down_pwm {
                    return Err(invalid(
                        "舵机 PWM 须在 0 到 1000 之间且抬笔与落笔值不能相同",
                    ));
                }
                if dwell_ms > 5000 {
                    return Err(invalid("舵机延时不能超过 5000 ms"));
                }
            }
        }
        Ok(())
    }
}

fn fmt_num(value: f64) -> String {
    let mut s = format!("{value:.3}");
    if s.contains('.') {
        let trimmed = s.trim_end_matches('0').trim_end_matches('.');
        s.truncate(trimmed.len());
    }
    if s == "-0" || s.is_empty() {
        "0".to_owned()
    } else {
        s
    }
}

fn map_point([x, y]: [f64; 2], height_mm: f64, origin: GcodeOrigin) -> [f64; 2] {
    match origin {
        GcodeOrigin::BottomLeft => [x, y],
        GcodeOrigin::TopLeft => [x, height_mm - y],
    }
}

fn stroke_pressure(stroke: &Stroke, idx: usize) -> f64 {
    stroke
        .pressure
        .get(idx)
        .map_or(0.9, |&v| f64::from(v) / 255.0)
}

fn subdivide_for_taper(
    pts: &[[f64; 2]],
    press: &[f64],
    taper_mm: f64,
) -> (Vec<[f64; 2]>, Vec<f64>, Vec<f64>) {
    let mut cum = vec![0.0; pts.len()];
    for i in 1..pts.len() {
        let d = (pts[i][0] - pts[i - 1][0]).hypot(pts[i][1] - pts[i - 1][1]);
        cum[i] = cum[i - 1] + d;
    }
    let total = *cum.last().unwrap_or(&0.0);
    if taper_mm <= 0.0 || total < 1e-6 {
        return (pts.to_vec(), press.to_vec(), cum);
    }
    let entry_end = taper_mm.min(total * 0.45);
    let exit_start = (total - taper_mm).max(total * 0.55);
    let mut out_pts = Vec::with_capacity(pts.len() + 2);
    let mut out_p = Vec::with_capacity(pts.len() + 2);
    let mut out_s = Vec::with_capacity(pts.len() + 2);
    out_pts.push(pts[0]);
    out_p.push(press[0]);
    out_s.push(0.0);
    for i in 0..pts.len() - 1 {
        let s0 = cum[i];
        let s1 = cum[i + 1];
        let seg = s1 - s0;
        if seg > 1e-6 {
            for target in [entry_end, exit_start] {
                if target > s0 + 1e-4 && target < s1 - 1e-4 {
                    let t = (target - s0) / seg;
                    out_pts.push([
                        pts[i][0] + (pts[i + 1][0] - pts[i][0]) * t,
                        pts[i][1] + (pts[i + 1][1] - pts[i][1]) * t,
                    ]);
                    out_p.push(press[i] + (press[i + 1] - press[i]) * t);
                    out_s.push(target);
                }
            }
        }
        out_pts.push(pts[i + 1]);
        out_p.push(press[i + 1]);
        out_s.push(s1);
    }
    (out_pts, out_p, out_s)
}

fn taper_ramp(s: f64, total: f64, taper_mm: f64) -> f64 {
    if taper_mm <= 0.0 || total < 1e-6 {
        return 1.0;
    }
    let entry = (s / taper_mm.min(total * 0.45).max(1e-6)).clamp(0.0, 1.0);
    let exit = ((total - s) / taper_mm.min(total * 0.45).max(1e-6)).clamp(0.0, 1.0);
    0.25 + 0.75 * entry.min(exit)
}

fn write_pen_up(out: &mut impl Write, lift: PenLift) -> io::Result<()> {
    match lift {
        PenLift::ZAxis { pen_up_mm, .. } => writeln!(out, "G0 Z{}", fmt_num(pen_up_mm)),
        PenLift::Servo {
            pen_up_pwm,
            dwell_ms,
            ..
        } => {
            writeln!(out, "M3 S{pen_up_pwm}")?;
            if dwell_ms > 0 {
                writeln!(out, "G4 P{}", fmt_num(f64::from(dwell_ms) / 1000.0))?;
            }
            Ok(())
        }
    }
}

fn write_pen_down(
    out: &mut impl Write,
    lift: PenLift,
    start_pressure: f64,
    start_ramp: f64,
) -> io::Result<()> {
    match lift {
        PenLift::ZAxis {
            pen_down_mm,
            z_feed_mm_min,
            z_pressure_mm,
            ..
        } => {
            let z = pen_down_mm - z_pressure_mm * start_pressure * start_ramp;
            writeln!(out, "G1 Z{} F{}", fmt_num(z), fmt_num(z_feed_mm_min))
        }
        PenLift::Servo {
            pen_down_pwm,
            dwell_ms,
            ..
        } => {
            writeln!(out, "M3 S{pen_down_pwm}")?;
            if dwell_ms > 0 {
                writeln!(out, "G4 P{}", fmt_num(f64::from(dwell_ms) / 1000.0))?;
            }
            Ok(())
        }
    }
}

pub(super) fn write_gcode(
    project: &Project,
    pen_mm: f64,
    config: &GcodeConfig,
    mut out: impl Write,
) -> io::Result<()> {
    let origin_tag = match config.origin {
        GcodeOrigin::BottomLeft => "bottom_left",
        GcodeOrigin::TopLeft => "top_left",
    };
    let lift_tag = match config.lift {
        PenLift::ZAxis { .. } => "z_axis",
        PenLift::Servo { .. } => "servo_pwm",
    };
    writeln!(out, "; Panache Offline GRBL G-code")?;
    writeln!(
        out,
        "; Sheet: {} x {} mm, pen={} mm, origin={origin_tag}",
        fmt_num(project.width_mm),
        fmt_num(project.height_mm),
        fmt_num(pen_mm)
    )?;
    writeln!(
        out,
        "; Lift: {lift_tag}, strokes={}",
        project.stroke_count()
    )?;
    writeln!(
        out,
        "; Travel: pen_down={} mm, air={} mm",
        fmt_num(project.travel_mm()),
        fmt_num(project.air_travel_mm())
    )?;
    writeln!(out, "; Offline only: verify origin, pen height & travel.")?;
    writeln!(out, "G21")?;
    writeln!(out, "G90")?;
    write_pen_up(&mut out, config.lift)?;

    let dynamic_z = matches!(
        config.lift,
        PenLift::ZAxis { z_pressure_mm, .. } if z_pressure_mm > 0.0
    );

    let mut last_feed: Option<f64> = None;
    for stroke in &project.strokes {
        if stroke.pts.len() < 2 {
            continue;
        }
        let raw_pts: Vec<[f64; 2]> = stroke
            .pts
            .iter()
            .map(|&pt| map_point(pt, project.height_mm, config.origin))
            .collect();
        let raw_press: Vec<f64> = (0..stroke.pts.len())
            .map(|i| stroke_pressure(stroke, i))
            .collect();
        let taper_mm = match config.lift {
            PenLift::ZAxis {
                z_pressure_mm,
                taper_mm,
                ..
            } if z_pressure_mm > 0.0 => taper_mm,
            _ => 0.0,
        };
        let (pts, press, cum) = subdivide_for_taper(&raw_pts, &raw_press, taper_mm);
        let total = *cum.last().unwrap_or(&0.0);

        if let Some(travel_f) = config.travel_feed_mm_min {
            writeln!(
                out,
                "G1 X{} Y{} F{}",
                fmt_num(pts[0][0]),
                fmt_num(pts[0][1]),
                fmt_num(travel_f)
            )?;
            last_feed = Some(travel_f);
        } else {
            writeln!(out, "G0 X{} Y{}", fmt_num(pts[0][0]), fmt_num(pts[0][1]))?;
        }
        let entry_ramp = taper_ramp(0.0, total, taper_mm);
        write_pen_down(&mut out, config.lift, press[0], entry_ramp)?;
        if matches!(config.lift, PenLift::ZAxis { .. }) {
            last_feed = None; // Next XY move re-emits draw feed after Z feed.
        }

        for i in 1..pts.len() {
            let mut feed = config.draw_feed_mm_min;
            if config.corner_slowdown {
                if total < 1.0 {
                    feed *= 0.65;
                } else if i + 1 < pts.len() {
                    let (ax, ay) = (pts[i][0] - pts[i - 1][0], pts[i][1] - pts[i - 1][1]);
                    let (bx, by) = (pts[i + 1][0] - pts[i][0], pts[i + 1][1] - pts[i][1]);
                    let la = ax.hypot(ay);
                    let lb = bx.hypot(by);
                    if la > 1e-5 && lb > 1e-5 {
                        let cos = ((ax * bx + ay * by) / (la * lb)).clamp(-1.0, 1.0);
                        if cos < 0.2588 {
                            let factor = (0.45 + 0.55 * ((cos + 1.0) / 1.2588)).clamp(0.45, 1.0);
                            feed *= factor;
                        }
                    }
                }
            }
            let emit_f = last_feed.is_none_or(|prev| (prev - feed).abs() >= 1.0);
            if dynamic_z
                && let PenLift::ZAxis {
                    pen_down_mm,
                    z_pressure_mm,
                    taper_mm,
                    ..
                } = config.lift
            {
                let ramp = taper_ramp(cum[i], total, taper_mm);
                let z = pen_down_mm - z_pressure_mm * press[i] * ramp;
                if emit_f {
                    writeln!(
                        out,
                        "G1 X{} Y{} Z{} F{}",
                        fmt_num(pts[i][0]),
                        fmt_num(pts[i][1]),
                        fmt_num(z),
                        fmt_num(feed)
                    )?;
                    last_feed = Some(feed);
                } else {
                    writeln!(
                        out,
                        "G1 X{} Y{} Z{}",
                        fmt_num(pts[i][0]),
                        fmt_num(pts[i][1]),
                        fmt_num(z)
                    )?;
                }
            } else if emit_f {
                writeln!(
                    out,
                    "G1 X{} Y{} F{}",
                    fmt_num(pts[i][0]),
                    fmt_num(pts[i][1]),
                    fmt_num(feed)
                )?;
                last_feed = Some(feed);
            } else {
                writeln!(out, "G1 X{} Y{}", fmt_num(pts[i][0]), fmt_num(pts[i][1]))?;
            }
        }
        write_pen_up(&mut out, config.lift)?;
    }

    writeln!(out, "G0 X0 Y0")?;
    if matches!(config.lift, PenLift::Servo { .. }) {
        writeln!(out, "M5")?;
    }
    writeln!(out, "M2")
}
